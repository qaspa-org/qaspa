#!/usr/bin/env bash
# Clean-install rehearsal (G9.5) with measurements (G9.8). Runs the `<!-- step: NAME -->` blocks of RUNBOOK.md
# literally, each in a fresh `bash -euo pipefail`, and times them. Between steps it only observes (RSS samples,
# disk, /ready lag polling) or exercises a failure (abrupt node kill) and a direct wallet-CLI check; every command an
# operator needs is in RUNBOOK.md, not here.
#
# usage: rehearse.sh RUNBOOK.md
# env:   the RUNBOOK inputs (QASPA_HOME, QASPA_BUNDLE_TAR, QASPA_EXPECT_COMMIT, QASPA_EXPECT_SEAL, QASPA_DATABASE_URL,
#        QASPA_RESTORE_DATABASE_URL, MINER_PAYOUT_ADDRESS), EVIDENCE_DIR (output), optional PG_CONTAINER (docker id of
#        the PostgreSQL server, for its memory), MINE_SECONDS (first mining period, default 60).
# Prints `== REHEARSAL PASS` only when every step ran and every check held.
set -euo pipefail
runbook=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
: "${QASPA_HOME:?}" "${EVIDENCE_DIR:?}" "${MINER_PAYOUT_ADDRESS:?}"
mkdir -p "$EVIDENCE_DIR"
ev=$(cd "$EVIDENCE_DIR" && pwd)
: >"$ev/steps.tsv"
: >"$ev/samples.tsv"
: >"$ev/lag.tsv"
declare -A took
ops=

step() { # name [label]: extract the exact block from RUNBOOK.md and run it
    local name=$1 file="$ev/step-$1.sh" t0 status
    awk -v marker="<!-- step: $name -->" '
        $0 == marker { found++; armed = 1; next }
        armed && /^```bash$/ { inside = 1; armed = 0; next }
        inside && /^```$/ { inside = 0; next }
        inside { print }
        END { if (found != 1) exit 3 }' "$runbook" >"$file" || { echo "RUNBOOK has no single step $name" >&2; exit 1; }
    [ -s "$file" ] || { echo "RUNBOOK step $name is empty" >&2; exit 1; }
    echo "== runbook step: $name"
    t0=$(date +%s.%N)
    if bash -euo pipefail "$file" 2>&1 | sed 's/^/   /'; then status=ok; else status=FAILED; fi
    took[$name]=$(awk -v a="$t0" -v b="$(date +%s.%N)" 'BEGIN { printf "%.1f", b - a }')
    printf '%s\trunbook\t%s\t%s\n' "$name" "${took[$name]}" "$status" | tee -a "$ev/steps.tsv"
    [ "$status" = ok ] || exit 1
}
harness() { printf '%s\tharness\t%s\t%s\n' "$1" "$2" "$3" | tee -a "$ev/steps.tsv"; }
now() { date +%s.%N; }
since() { awk -v a="$1" -v b="$(now)" 'BEGIN { printf "%.1f", b - a }'; }

sampler() { # every 2 s: RSS (kB) of each started service's process tree, and of the PostgreSQL container
    set +e +o pipefail
    while :; do
        local ts; ts=$(date +%s)
        ps -e -o pid=,ppid=,rss= >"$ev/.ps" 2>/dev/null || true
        for f in "$QASPA_HOME"/run/*.pid; do
            [ -f "$f" ] || continue
            awk -v root="$(cat "$f" 2>/dev/null)" -v name="$(basename "$f" .pid)" -v ts="$ts" '
                { parent[$1] = $2; rss[$1] = $3 }
                END { total = 0
                      for (p in rss) { q = p; while (q != "" && q != 0 && q != root) q = parent[q]; if (q == root) total += rss[p] }
                      if (total > 0) printf "%s\t%s\t%d\n", ts, name, total }' "$ev/.ps" >>"$ev/samples.tsv"
        done
        if [ -n "${PG_CONTAINER:-}" ]; then
            docker stats --no-stream --format '{{.MemUsage}}' "$PG_CONTAINER" 2>/dev/null | awk -v ts="$ts" '
                { v = $1; u = v; gsub(/[0-9.]/, "", u); gsub(/[A-Za-z]/, "", v)
                  m = (u == "GiB") ? 1048576 : (u == "MiB") ? 1024 : (u == "KiB") ? 1 : 0
                  if (m) printf "%s\tpostgresql\t%d\n", ts, v * m }' >>"$ev/samples.tsv"
        fi
        sleep 2
    done
}

cleanup() {
    local status=$?
    [ -n "${sampler_pid:-}" ] && kill "$sampler_pid" 2>/dev/null
    [ -n "${lag_pid:-}" ] && kill "$lag_pid" 2>/dev/null
    if [[ -n "$ops" ]]; then
        (. "$ops" || exit 1
         for s in explorer socket api indexer indexer-restored companion kaspad; do
             if [[ -f "$RUN/$s.pid" ]]; then stop_service "$s" 60 || true; fi
         done) || true
    fi
    mkdir -p "$ev/logs"
    # service logs only; services.env (credentials) is never copied; URLs are redacted
    for f in "$QASPA_HOME"/logs/*; do
        [ -f "$f" ] && sed -E 's#://[^/@ ]*@#://<credentials>@#g' "$f" >"$ev/logs/$(basename "$f")"
    done
    [ $status = 0 ] || echo "== REHEARSAL FAILED (exit $status)"
}
trap cleanup EXIT

sampler &
sampler_pid=$!

step prerequisites
step fetch
step verify
ops="$QASPA_HOME/bundle/services/release-bundle/ops.sh"
# The harness itself came from the same artifact; it must be the copy the verifier just accepted.
cmp "$0" "$QASPA_HOME/bundle/services/release-bundle/rehearse.sh"
cmp "$runbook" "$QASPA_HOME/bundle/services/release-bundle/RUNBOOK.md"
step install
step configure
. "$ops"
step start-node
step preflight
unset MINE_STOP_DAA
export MINE_SECONDS=${MINE_SECONDS:-60}
step mine
blocks_backfill=$(. "$ops"; node_dag | awk '{print $2}')
step migrate
step start-indexer
step wait-indexed
backfill_seconds=$(awk -v a="${took[start-indexer]}" -v b="${took[wait-indexed]}" 'BEGIN { printf "%.1f", a + b }')
step start-api
step check
readiness_seconds=$(awk -v a="${took[start-api]}" -v b="${took[check]}" 'BEGIN { printf "%.1f", a + b }')
step start-socket
step start-explorer

echo "== harness: steady state, all services idle for 30 s"
sleep 30
steady_from=$(date +%s)
sleep 30
steady_to=$(date +%s)
harness steady-window 60 ok

echo "== harness: live mining with every service running; /ready lag polled every second"
(
    set +e
    . "$ops"
    while :; do
        curl -sS "$API_URL/ready" 2>/dev/null | "$PY_INDEXER" -c 'import json, sys, time
c = json.load(sys.stdin)["coverage"]
n, i = c.get("node_virtual_daa_score"), c.get("cursor_daa_score")
if n is not None and i is not None: print(f"{time.time():.0f}\t{n}\t{i}\t{n - i}")' >>"$ev/lag.tsv" 2>/dev/null || true
        sleep 1
    done
) &
lag_pid=$!
MINE_SECONDS=30
step mine
step wait-indexed
catchup_seconds=${took[wait-indexed]}
kill "$lag_pid"; wait "$lag_pid" 2>/dev/null || true; lag_pid=
step check

echo "== harness: abrupt node termination (SIGKILL), restart on the same appdir"
t0=$(now)
[[ "$(service_state kaspad)" == running ]]
read -r name pid boot start <"$RUN/kaspad.id"
[[ "$name" == kaspad ]]
pidfd_signal "$pid" "$boot" "$start" KILL 30
[[ "$(service_state kaspad)" == stopped ]]
step start-node
# new blocks after the outage: the running indexer and API must follow them without a restart
MINE_SECONDS=10
step mine
step wait-indexed
step check
node_recovery_seconds=$(since "$t0")
(. "$ops"; for s in indexer api socket explorer; do kill -0 "$(cat "$RUN/$s.pid")"; done) \
    || { echo "a service exited during the node outage" >&2; exit 1; }
(. "$ops"; load_services_env
 cd "$B/services/indexer" && INDEXER_LIVE_RPC=$NODE_RPC "$PY_INDEXER" - "$API_URL" "$MINER_PAYOUT_ADDRESS" <<'PY'
import json, sys, urllib.request
from tests.live_check import rpc
api, address = sys.argv[1:]
# Selected-chain acceptance lags the virtual by its own mergeset: outputs created at the virtual DAA score are not
# accepted by a chain block yet (CHAIN_ACCOUNTING.md; the same rule as tests/test_live_node.py).
virtual = int(rpc("getBlockDagInfoRequest")["getBlockDagInfoResponse"]["virtualDaaScore"])
entries = rpc("getUtxosByAddressesRequest", {"addresses": [address]})["getUtxosByAddressesResponse"]["entries"]
node = int(rpc("getBalanceByAddressRequest", {"address": address})["getBalanceByAddressResponse"]["balance"])
tail = sum(int(e["utxoEntry"]["amount"]) for e in entries if int(e["utxoEntry"]["blockDaaScore"]) == virtual)
assert sum(int(e["utxoEntry"]["amount"]) for e in entries) == node
rest = json.load(urllib.request.urlopen(f"{api}/addresses/{address}/balance"))["balance"]
assert str(node - tail) == rest and node - tail > 0, (node, tail, rest)
print(f"   payout balance after the node kill: node {node} - virtual tail {tail} == REST {rest}")
PY
)
harness node-sigkill-recovery "$node_recovery_seconds" ok

echo "== harness: G9.6 demo on the installed bundle (bundled kaspa-cli pq, node direct; services running)"
wallet_pq=$(python3 -c 'import json, sys; print(json.load(open(sys.argv[1])).get("wallet_pq", False))' \
    "$QASPA_HOME/bundle/release-manifest.json")
if [ "$wallet_pq" = True ]; then
    t0=$(now)
    demo_state=$(mktemp -d)   # wallet homes and backups: never under QASPA_HOME (not service state)
    demo() {
        (. "$ops"; load_services_env
         KASPA_CLI="$B/built-cli/kaspa-cli" NODE_RPC=$NODE_RPC NODE_BORSH=$NODE_BORSH API_URL=$API_URL \
             PYTHONPATH="$B/services/indexer" "$PY_INDEXER" -B "$B/services/release-bundle/wallet_demo.py" "$demo_state" "$@") \
            2>&1 | tee -a "$ev/wallet-demo.txt" | sed 's/^/   /'
    }
    confirm_mined() { # name: mine (runbook step) until the wallet, node, SQL and REST agree that it is accepted
        local i
        for i in 1 2 3 4; do
            step mine
            step wait-indexed
            demo confirm "$1" && return 0
            echo "   $1 not yet accepted everywhere (round $i)"
        done
        return 1
    }
    original_payout=$MINER_PAYOUT_ADDRESS
    demo keys
    export MINER_PAYOUT_ADDRESS; MINER_PAYOUT_ADDRESS=$(sed -n 's/^PAYOUT=//p' "$ev/wallet-demo.txt")
    MINE_SECONDS=40
    if [[ "$BUNDLE_PROFILE" == pq-testnet-3 ]]; then
        # Fresh-chain difficulty can keep real PoW below the nominal 10 BPS for this entire window.
        # Stop at the template DAA target, with a wall-clock cap for a stalled miner.
        MINE_SECONDS=3600
        export MINE_THREADS=4
        read -r _ _ before _ < <(node_dag)
        export MINE_STOP_DAA=$((before + 1020))
    fi
    step mine
    if [[ "$BUNDLE_PROFILE" == pq-testnet-3 ]]; then
        read -r _ _ after _ < <(node_dag)
        if ((after < MINE_STOP_DAA - 1)); then
            echo "Testnet3 funding ended after DAA $after (started at $before, target $MINE_STOP_DAA)" >&2
            exit 1
        fi
        unset MINE_THREADS
    fi
    unset MINE_STOP_DAA
    step wait-indexed
    demo refuse-and-pay
    MINE_SECONDS=10
    confirm_mined p1
    demo pay-back
    confirm_mined p2
    demo restore-and-pay
    confirm_mined p3
    step check
    MINER_PAYOUT_ADDRESS=$original_payout
    cp "$demo_state/demo.json" "$ev/wallet-demo.json"
    sed 's/^/ /' "$demo_state/transcripts.log" >"$ev/wallet-demo-transcripts.log"
    rm -rf "$demo_state"
    harness stage-b-demo-on-bundle "$(since "$t0")" ok
else
    harness stage-b-demo-on-bundle 0 "NOT_RUN (kaspa-cli of this commit has no pq wallet)"
fi

pg_bytes=$(. "$ops"; load_services_env; QASPA_PG_URL_ENV=DATABASE_URL pg psql -tAc 'SELECT pg_database_size(current_database())')
step backup
backup_bytes=$(stat -L -c %s "$QASPA_HOME/backups/latest.dump")
step restore
step resume-restored

echo "== harness: services down, the bundled wallet CLI talks to the node directly"
(. "$ops"; stop_service explorer 15 kill; for s in socket api indexer; do stop_service "$s" 120; done)
t0=$(now)
(. "$ops"; node_dag) >"$ev/node-dag.txt"
read -r _ node_blocks _ node_pruning <"$ev/node-dag.txt"
genesis=$(. "$ops"; load_services_env; echo "$EXPECTED_GENESIS_HASH")
wallet_home=$(mktemp -d)
wallet_pq=$(python3 -c 'import json, sys; print(json.load(open(sys.argv[1])).get("wallet_pq", False))' \
    "$QASPA_HOME/bundle/release-manifest.json")
python3 - "$QASPA_HOME/bundle/built-cli/kaspa-cli" "$wallet_home" "$genesis" "$node_blocks" "$node_pruning" "$wallet_pq" "$NODE_NETWORK" "$NODE_BORSH" \
    >"$ev/wallet-cli.txt" <<'PY'
import os, pty, re, select, sys, time
cli, home, genesis, blocks, pruning, wallet_pq, network, borsh = sys.argv[1:]
ansi = re.compile(r"\x1b\[[0-9;?]*[ -/]*[@-~]|\x1b[()][0-9A-Za-z]|\r")
pid, fd = pty.fork()
if pid == 0:
    os.environ.update(HOME=home, TERM="dumb")
    os.execv(cli, [cli])
out = ""
def send(command, pattern):
    """Types one command at the prompt; returns its output (after the echoed line) once `pattern` matched."""
    global out
    out += f"\n>>> {command}\n"
    mark = len(out)
    os.write(fd, command.encode())
    time.sleep(0.1)
    os.write(fd, b"\r")
    wait_for(mark, pattern)
    segment = out[mark:]
    return segment.split("\n", 1)[1] if "\n" in segment else ""
def wait_for(mark, pattern, timeout=60):
    global out
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        tail = out[mark:]
        if re.search(pattern, tail, re.M | re.S):
            return
        if re.search(r"^(ERROR|Error)", tail, re.M):
            sys.exit(f"CLI error after {out[mark - 80:mark]!r}\n{tail[-3000:]}")
        if select.select([fd], [], [], 0.2)[0]:
            try:
                out += ansi.sub("", os.read(fd, 65536).decode(errors="replace"))
            except OSError:
                break
    sys.exit(f"timeout waiting for {pattern!r}\n{out[-3000:]}")
wait_for(0, r"\$ ")
send(f"network {network}", r"Setting network id")
send(f"connect ws://{borsh}", r"Connected to")
dag = send("rpc get-block-dag-info", r"sink: .*?^\}")
block = send(f"rpc get-block {genesis} false", r"GetBlockResponse.*?^\}")
if wallet_pq == "True":  # the manifest says this CLI carries the PQ wallet: its commands must be present
    send("help", r"^\s*pq\b")
os.write(fd, b"exit\r")
print(out)
m = re.search(r"block_count: (\d+)", dag)
assert m and m.group(1) == blocks, ("block_count", m and m.group(1), blocks)
assert pruning in dag, ("pruning point", pruning)
assert genesis in block, "the node did not return the Genesis block to the wallet CLI"
print(f"WALLET_CLI=OK pq={wallet_pq} block_count {blocks} pruning point {pruning} genesis {genesis} (indexer/API/Explorer stopped)")
PY
grep '^WALLET_CLI=OK' "$ev/wallet-cli.txt" | sed 's/^/   /'
rm -rf "$wallet_home"
harness wallet-cli-direct "$(since "$t0")" ok

node_bytes=$(du -sb "$QASPA_HOME/node" | cut -f1)
step stop
step verify
harness bundle-unchanged-after-run 0 ok
kill "$sampler_pid" 2>/dev/null; wait "$sampler_pid" 2>/dev/null || true; sampler_pid=

python3 - "$ev" "$steady_from" "$steady_to" <<PY >"$ev/measurements.json"
import json, os, statistics, sys
ev, s0, s1 = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
rows = [l.split("\t") for l in open(f"{ev}/samples.tsv") if l.strip()]
procs = {}
for ts, name, kb in rows:
    procs.setdefault(name, []).append((int(ts), int(kb)))
rss = {n: {"peak_mib": round(max(k for _, k in v) / 1024, 1),
           "steady_median_mib": round(statistics.median([k for t, k in v if s0 <= t <= s1] or [0]) / 1024, 1),
           "samples": len(v)} for n, v in sorted(procs.items())}
lag = [l.split("\t") for l in open(f"{ev}/lag.tsv") if l.strip()]
mem = next(int(l.split()[1]) for l in open("/proc/meminfo") if l.startswith("MemTotal"))
cpu = next((l.split(":", 1)[1].strip() for l in open("/proc/cpuinfo") if l.startswith("model name")), "?")
print(json.dumps({
    "source_commit": os.environ.get("QASPA_EXPECT_COMMIT"), "seal_sha256": os.environ.get("QASPA_EXPECT_SEAL"),
    "runner": {"cpus": os.cpu_count(), "cpu_model": cpu, "mem_total_mib": mem // 1024,
               "kernel": os.uname().release},
    "rss_mib": rss, "rss_note": "process-tree RSS sampled every 2 s; PostgreSQL from docker stats of its container",
    "disk_bytes": {"node_appdir": int("$node_bytes"), "postgresql_database": int("$pg_bytes")},
    "backfill": {"blocks": int("$blocks_backfill"), "seconds": float("$backfill_seconds"),
                 "blocks_per_second": round(int("$blocks_backfill") / float("$backfill_seconds"), 1),
                 "note": "start-indexer + wait-indexed, from an empty migrated database to the node sink"},
    "catch_up": {"seconds_after_mining_stopped": float("$catchup_seconds"),
                 "max_daa_lag_during_mining": max((int(r[3]) for r in lag), default=None),
                 "lag_samples": len(lag)},
    "readiness_seconds_after_api_start": float("$readiness_seconds"),
    "node_sigkill_recovery_seconds": float("$node_recovery_seconds"),
    "backup": {"dump_bytes": int("$backup_bytes"), "pg_dump_seconds": float("${took[backup]}"),
               "restore_seconds": float("${took[restore]}"), "resume_seconds": float("${took[resume-restored]}")},
    "not_measured": ["network bandwidth (single host, loopback only)", "index growth per history range beyond this run",
                     "public-network latency/TPS (not applicable to a short loopback run)"],
}, indent=2))
PY
cat "$ev/measurements.json"
echo "== REHEARSAL PASS"

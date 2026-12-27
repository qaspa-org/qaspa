#!/usr/bin/env bash
# Integrated Stage B qualification (G7.5 + G8, NETWORK_RECOVERY_RELEASE_GOAL.md): three PQ nodes (LIVE_PROFILE, default pq-devnet-1) with
# separate appdirs, real PoW mining to a covered PQ payout, maturity and a refused premature spend, PQ payments through
# the real wallet CLI (`kaspa-cli pq`), receive/change/spend in a second wallet, the indexer (all three nodes as
# endpoints), PostgreSQL, REST, Socket.IO and the explorer running throughout. One node is stopped while a payment is
# made and restarts on its persisted data; another is partitioned and mines a heavier branch, so a payment leaves the
# selected chain and is accepted again. Recovery in the same run: indexer SIGKILL, API and socket restarts, pg_dump ->
# pg_restore into a separate database that the indexer resumes on, a wrong-chain RPC endpoint, wallet backup restored
# into a clean profile whose recovered output pays the final payment.
#
# Each checkpoint (tests/test_live_integrated.py) builds the expected state from node RPC with tests/oracle.py and the
# controlled payment plan, and compares the nodes, PostgreSQL, REST and Socket.IO with it; the explorer is checked with
# the existing Playwright live-chain suite. Every deadline is declared below before anything starts.
#
# Required: KASPAD_BIN, MINER_BIN (host builds of this checkout), CLI_LINUX_BIN (linux/amd64 kaspa-cli with `pq`),
#           WALLET_E2E (directory with the Wallet-owned lib.sh, cli_session.py and observe.py of the CLI's source),
#           DATABASE_URL (disposable, name ends in _test; it and <name>_restored_test are wiped), PYTHON (indexer
#           requirements + pytest + grpcio-tools), EVIDENCE_DIR, Docker (CLI container and socket server), Go, npm deps
#           and Playwright Chromium in services/explorer.
#           INDEXER_BIN (built Rust indexer, services/indexer/rust): the only indexer writer (the Python writer is
#           deleted, I6.5); the Python code under services/indexer is read-only probes.
# Native Linux amd64: WALLET_CLI_NATIVE=1 LIVE_NATIVE_SOCKET_BIN=/absolute/path/to/socket-venv/bin/gunicorn
# (services/socket/requirements.txt with --require-hashes). Leave PG_TOOLS unset for matching-major pg_dump/pg_restore
# in PATH. Use only disposable PostgreSQL and fresh CLI homes. Docker remains the default.
# Optional: PG_TOOLS (command prefix for pg_dump/pg_restore, e.g. "docker exec -i <postgres container>") with
#           PG_TOOLS_URL (the same database as those tools see it); SOURCE_SHA, WALLET_SOURCE_SHA (provenance);
#           INTEGRATED_PORT_BASE (default 27000).
set -euo pipefail

live=$(cd "$(dirname "$0")" && pwd)
services=$(cd "$live/../.." && pwd)
repo=$(cd "$services/.." && pwd)
: "${KASPAD_BIN:?}" "${MINER_BIN:?}" "${CLI_LINUX_BIN:?}" "${WALLET_E2E:?}" "${DATABASE_URL:?}" "${PYTHON:?}" "${EVIDENCE_DIR:?}"
[[ -n "${INDEXER_BIN:-}" && -x "$INDEXER_BIN" ]] || { echo "INDEXER_BIN must name the built Rust indexer executable" \
    "(services/indexer/rust, simply-kaspa-indexer); the Python writer is retired from this harness" >&2; exit 2; }
# shellcheck source=profile.sh
source "$live/profile.sh"
if [[ "$LIVE_PROFILE" == pq-testnet-3 ]]; then
    SOURCE_SHA=${SOURCE_SHA:-$(git -C "$repo" rev-parse HEAD)}
    WALLET_SOURCE_SHA=${WALLET_SOURCE_SHA:-$(git -C "$WALLET_E2E" rev-parse HEAD)}
    [[ "$SOURCE_SHA" == "$WALLET_SOURCE_SHA" ]] || { echo "wallet source differs from candidate" >&2; exit 2; }
fi
DATABASE_URL=${DATABASE_URL%%\?*}
[[ "$DATABASE_URL" =~ ^postgres(ql)?://[^/]+/[A-Za-z0-9_]+_test$ ]] \
    || { echo "DATABASE_URL must be postgresql://host/<name>_test without a query string" >&2; exit 2; }
RESTORED_URL="${DATABASE_URL%_test}_restored_test"
PG_TOOLS_URL=${PG_TOOLS_URL:-$DATABASE_URL}
read -r -a pg_tools <<<"${PG_TOOLS:-}"
# a new or empty directory only: nothing in EVIDENCE_DIR is ever deleted (e.g. `.` or an earlier receipt)
if [ -e "$EVIDENCE_DIR" ] && { [ ! -d "$EVIDENCE_DIR" ] || [ -n "$(ls -A "$EVIDENCE_DIR")" ]; }; then
    echo "EVIDENCE_DIR $EVIDENCE_DIR exists and is not an empty directory; use a new one (nothing deleted)" >&2
    exit 2
fi
mkdir -p "$EVIDENCE_DIR"
evidence=$(cd "$EVIDENCE_DIR" && pwd)
[ -z "$(find "$evidence" -mindepth 1 -maxdepth 1 -print -quit)" ] \
    || { echo "EVIDENCE_DIR must be empty; refusing to remove previous evidence" >&2; exit 2; }

# --- deadlines, declared before the run (seconds) ---
NODE_START_DEADLINE=60
SYNC_DEADLINE=180
FUND_DEADLINE=240
ACCEPT_DEADLINE=180
BRANCH_DEADLINE=240
CONVERGENCE_DEADLINE=300
INDEX_DEADLINE=300
READY_DEADLINE=90
REFUSAL_DEADLINE=60
REORG_MARGIN=40        # the partitioned branch ends this many DAA scores above node A's virtual

MINING_THREADS=2
if [[ "$LIVE_PROFILE" == pq-testnet-3 ]]; then
    # At the initial difficulty, 600k trials / (4 x 160k trials/s) plus a 100ms
    # pacing delay is about 1s per block before template and submission overhead.
    # Fund from genesis to three mature rewards with headroom for slower CPUs.
    # C must catch up with A and then exceed it by the full REORG_MARGIN.
    MINING_THREADS=4
    FUND_DEADLINE=3600
    BRANCH_DEADLINE=360
fi

BASE=${INTEGRATED_PORT_BASE:-27000}
A_RPC=$((BASE + 10)); A_P2P=$((BASE + 11)); A_BORSH=$((BASE + 12))
B_RPC=$((BASE + 20)); B_P2P=$((BASE + 21))
C_RPC=$((BASE + 30)); C_P2P=$((BASE + 31)); C_P2P_ALONE=$((BASE + 33))
WRONG_RPC=$((BASE + 40))
API_PORT=$((BASE + 100)); WRONG_API_PORT=$((BASE + 101)); SOCKET_PORT=$((BASE + 102)); WRONG_NODE_API_PORT=$((BASE + 103))
BROWSER_PORT=$((BASE + 184)); WRONG_BROWSER_PORT=$((BASE + 185))
NODES="A=127.0.0.1:$A_RPC,B=127.0.0.1:$B_RPC,C=127.0.0.1:$C_RPC"
ports=($A_RPC $A_P2P $A_BORSH $B_RPC $B_P2P $C_RPC $C_P2P $C_P2P_ALONE $WRONG_RPC $((WRONG_RPC + 1)) $API_PORT
    $WRONG_API_PORT $SOCKET_PORT $WRONG_NODE_API_PORT $BROWSER_PORT $WRONG_BROWSER_PORT)
# a free port here is not ownership of its next listener: cleanup signals only the process groups this run spawned
for port in "${ports[@]}"; do
    if lsof -ti "tcp:$port" -sTCP:LISTEN >/dev/null 2>&1; then echo "port $port is already in use" >&2; exit 2; fi
done

work=$(mktemp -d)
pids=()
socket_container=""
current_step="setup"
steps_passed=0
tests_executed=0; tests_passed=0; tests_failed=0; tests_skipped=0

# Wallet-owned CLI helpers (session, grab, op_state, balance_matches_node) from the same source as CLI_LINUX_BIN.
here=$(cd "$WALLET_E2E" && pwd)
ctr="qaspa-integrated-cli-$$"
PW=${WALLET_E2E_PASSWORD:-disposable-e2e-password}
OBSERVER_PYTHON=$PYTHON
NODE_GRPC="127.0.0.1:$A_RPC"
# shellcheck source=/dev/null
source "$here/lib.sh"
wallet_select_profile "$LIVE_PROFILE"
[[ "$WALLET_NODE_FLAG" == "$NODE_FLAG" && "$WALLET_ADDRESS_PREFIX" == "$ADDRESS_HRP" ]] || fail "wallet profile mismatch"
# shellcheck source=procs.sh
source "$live/procs.sh"
# shellcheck source=browser.sh
source "$live/browser.sh"

sanitize() { sed -e "s/$PW/<redacted>/g" -e 's#://[^/@]*@#://<credentials>@#g'; }

finish() {
    local status=$?
    set +e
    trap - EXIT
    if [ "$status" -ne 0 ]; then
        printf '%s\tFAIL\n' "$current_step" >>"$evidence/steps.tsv"
        echo "== FAIL in step: $current_step (exit $status); diagnostics:"
        for f in indexer nodeA nodeB nodeC; do [ -f "$work/$f.log" ] && { echo "-- $f.log"; tail -n 40 "$work/$f.log" | sanitize; }; done
    fi
    # every started process leads its own group (spawn): its descendants, e.g. react-router-serve's server, go with it
    [ ${#pids[@]} -gt 0 ] && stop_pids "${pids[@]}"
    [ -n "$socket_container" ] && docker logs "$socket_container" >"$work/socket-server.log" 2>&1
    [ -n "$socket_container" ] && docker rm -f "$socket_container" >/dev/null 2>&1
    stop_cli_container
    mkdir -p "$evidence/logs"
    for f in "$work"/*.log "$work"/*.out "$work"/*.jsonl "$work"/browser-*.json; do
        [ -f "$f" ] && sanitize <"$f" >"$evidence/logs/$(basename "$f")"
    done
    "$PYTHON" - "$evidence" "$status" "$steps_passed" "$tests_executed" "$tests_passed" "$tests_failed" "$tests_skipped" \
        "$current_step" <<'PY'
import json, sys
ev, status, steps, executed, passed, failed, skipped, step = sys.argv[1:]
summary = {"status": "PASS" if status == "0" else "FAIL", "exit_code": int(status), "steps_passed": int(steps),
           "failed_step": None if status == "0" else step, "tests": {"executed": int(executed), "passed": int(passed),
           "failed": int(failed), "skipped": int(skipped)}}
json.dump(summary, open(f"{ev}/summary.json", "w"), indent=1)
print(f"Integrated qualification: {summary['status']}; steps passed={steps}; tests executed={executed} "
      f"passed={passed} failed={failed} skipped={skipped}")
PY
    if ! (cd "$evidence" && find . -type f ! -name MANIFEST.sha256 | LC_ALL=C sort | while read -r f; do
        if command -v sha256sum >/dev/null; then sha256sum "$f"; else shasum -a 256 "$f"; fi || exit 1; done \
        >MANIFEST.sha256); then
        # no usable receipt: never a success, and the scratch evidence stays for diagnosis
        echo "== cannot write $evidence/MANIFEST.sha256; scratch evidence kept in $work" >&2
        [ "$status" -ne 0 ] || status=1
        exit "$status"
    fi
    rm -rf "$work"
    exit "$status"
}
trap finish EXIT

step() { # name command...: a failing command ends the run (set -e); the EXIT trap records this step as failed
    current_step=$1; shift
    echo "== $current_step"
    local t0; t0=$(date +%s)
    "$@"
    steps_passed=$((steps_passed + 1))
    printf '%s\tPASS\t%ss\n' "$current_step" "$(($(date +%s) - t0))" >>"$evidence/steps.tsv"
}

# Bound external probes, including the RPC/index waits inside shell functions,
# by the same absolute deadline. Outside wait_for, preserve their ordinary behavior.
within_wait_deadline() {
    if [ -z "${wait_deadline:-}" ]; then "$@"; return; fi
    local remaining=$((wait_deadline - SECONDS))
    [ "$remaining" -gt 0 ] || return 1
    timeout --kill-after=1s "${remaining}s" "$@"
}

wait_for() { # deadline_seconds description command...
    local t=$1 d=$2 started=$SECONDS wait_deadline
    shift 2
    wait_deadline=$((started + t))
    while [ "$SECONDS" -lt "$wait_deadline" ]; do
        if { if declare -F "$1" >/dev/null; then "$@"; else within_wait_deadline "$@"; fi; } >/dev/null 2>&1; then
            if [ "$SECONDS" -le "$wait_deadline" ]; then
                printf '%s\t%ss\t(deadline %ss)\n' "$d" "$((SECONDS - started))" "$t" >>"$evidence/durations.tsv"
                return 0
            fi
            break
        fi
        [ "$SECONDS" -lt "$wait_deadline" ] && sleep 1
    done
    echo "timeout after ${t}s waiting for $d" >&2
    return 1
}

lc() { (cd "$services/indexer" && within_wait_deadline "$PYTHON" -m tests.live_check "$@"); }
sha() { if command -v sha256sum >/dev/null; then sha256sum "$1" | cut -d' ' -f1; else shasum -a 256 "$1" | cut -d' ' -f1; fi; }

# --- nodes ---
node_rpc() { case $1 in A) echo "$A_RPC" ;; B) echo "$B_RPC" ;; C) echo "$C_RPC" ;; esac; }
start_node() { # name p2p_port [kaspad args]: same profile, its own appdir; data persists across restarts
    local n=$1 p2p=$2 extra=(); shift 2
    [ "$n" = A ] && extra=(--rpclisten-borsh=127.0.0.1:$A_BORSH)
    spawn "$KASPAD_BIN" "$NODE_FLAG" --utxoindex --enable-unsynced-mining --nologfiles --disable-upnp --nodnsseed \
        --appdir="$work/node$n" --rpclisten=127.0.0.1:"$(node_rpc "$n")" --listen=127.0.0.1:"$p2p" \
        ${extra[@]+"${extra[@]}"} "$@" >>"$work/node$n.log" 2>&1
    eval "pid_$n=$!"
    pids+=($!)
    wait_for "$NODE_START_DEADLINE" "node $n rpc" lc dag "127.0.0.1:$(node_rpc "$n")"
}
stop_node() { # name: normal shutdown with persisted data
    local p; eval "p=\$pid_$1"
    kill -INT "$p"
    wait_for 60 "node $1 shut down" bash -c "! kill -0 $p" || true
    stop_pids "$p"
}
same_dag() { # names...: identical block count, virtual DAA score and tips
    local first="" s n
    for n in "$@"; do
        s=$(lc dag "127.0.0.1:$(node_rpc "$n")") || return 1
        [ -z "$first" ] && first=$s
        [ -n "$s" ] && [ "$s" = "$first" ] || return 1
    done
}
virtual_daa() { lc dag "127.0.0.1:$(node_rpc "$1")" | cut -d' ' -f2; }

# --- mining ---
start_miner() { # node
    spawn "$MINER_BIN" --node-url "grpc://127.0.0.1:$(node_rpc "$1")" --payout-address "$PAYOUT" --threads "$MINING_THREADS" --target-bps "$MINER_BPS" \
        --stats-port 0 >>"$work/miner.log" 2>&1
    miner=$!
    pids+=($miner)
}
stop_miner() { stop_pids "$miner"; }
mine_until() { # node deadline description command...: real PoW until the condition holds, then the miner stops
    local n=$1 t=$2 d=$3; shift 3
    start_miner "$n"
    if ! wait_for "$t" "$d" "$@"; then stop_miner; return 1; fi
    stop_miner
}
funded() { lc rewards "$NODE_GRPC" "$PAYOUT" "$COINBASE_MATURITY" | "$PYTHON" -c \
    'import json,sys; d=json.load(sys.stdin); sys.exit(0 if d["mature"] >= 3 and d["immature"] >= 1 else 1)'; }
accepted_on() { lc accepted "127.0.0.1:$(node_rpc "$1")" "${@:2}"; }
not_accepted_on() { ! lc accepted "127.0.0.1:$(node_rpc "$1")" "${@:2}"; }
ahead_of_a() { [ "$(virtual_daa C)" -ge $(($(virtual_daa A) + REORG_MARGIN)) ]; }
advanced() { [ "$(lc dag "$NODE_GRPC" | cut -d' ' -f1)" -ge "$1" ]; }

# --- services ---
use_db() { # url: the database the indexer, checks and browser phase use from now on
    db_url=$1
    indexer_env=(env KASPAD_HOST_1="127.0.0.1:$A_RPC" KASPAD_HOST_2="127.0.0.1:$B_RPC" KASPAD_HOST_3="127.0.0.1:$C_RPC"
        ENABLE_STEALTH_INDEXING=false ADDRESS_PROFILE=$LIVE_PROFILE EXPECTED_GENESIS_HASH=$EXPECTED_GENESIS_HASH
        SQL_URI="$db_url")
}
use_db "$DATABASE_URL"
# the writer under test (see INDEXER_BIN above); it requires ADDRESS_PROFILE
indexer_cmd=("$INDEXER_BIN" --log-no-color)
# its readiness marker (services/indexer/rust/indexer/src/markers.rs READY), matched as a whole fixed string
ready_marker='Indexer writer ready: chain identity verified, indexing started.'
echo "== indexer writer: ${indexer_cmd[*]}"
start_indexer() {
    spawn in_dir "$services/indexer" "${indexer_env[@]}" "${indexer_cmd[@]}" >>"$work/indexer.log" 2>&1
    indexer=$!
    pids+=($indexer)
}
indexed() { # the durable acceptance cursor equals node A's sink
    (cd "$services/indexer" && SQL_URI="$db_url" INDEXER_LIVE_RPC="$NODE_GRPC" within_wait_deadline "$PYTHON" -c \
        "from tests import live_check; live_check.wait_caught_up(timeout=$INDEX_DEADLINE)")
}
api_env=(env HOST=127.0.0.1 KASPAD_ENABLED=true RATE_LIMIT_ENABLED=false LOG_LEVEL=warn ADDRESS_PROFILE=$LIVE_PROFILE)
start_api() { # port db genesis node_rpc [address_profile]; blank is only for the generic wrong-chain fixture
    spawn "${api_env[@]}" ADDRESS_PROFILE="${5-$LIVE_PROFILE}" DATABASE_URL="$2" PORT="$1" \
        EXPECTED_GENESIS_HASH="$3" KASPAD_RPC_ADDRESS="127.0.0.1:$4" \
        "$work/api" >>"$work/api-$1.log" 2>&1
    eval "api_$1=$!"
    pids+=($!)
    wait_for 30 "api $1 up" curl -fsS "http://127.0.0.1:$1/ping"
}
stop_api() { local p; eval "p=\$api_$1"; stop_pids "$p"; }
ready() { within_wait_deadline curl -fsS "http://127.0.0.1:$API_PORT/ready"; }
start_recorder() {
    spawn node "$live/socket-recorder.mjs" "http://127.0.0.1:$SOCKET_PORT" "$work/socket.jsonl" >>"$work/socket-recorder.log" 2>&1
    pids+=($!)
}
connects() { local c; c=$(grep -c '"type":"connect"' "$work/socket.jsonl" 2>/dev/null) || true; echo "${c:-0}"; }
socket_connected() { [ "$(connects)" -ge "$1" ]; }

# --- plan, checkpoints ---
plan_add() { # name session operation_id: the wallet CLI's own record of a payment
    "$PYTHON" - "$1" "$work/$2.out" "$3" >>"$evidence/plan.jsonl" <<'PY'
import json, re, sys
name, path, op = sys.argv[1:]
out = "\n".join(json.loads(l)["output"] for l in open(path))
m = re.search(rf"^operation {re.escape(op)} [^:]*: txid=(\w+) to=(\S+) amount=(\d+) fee=(\d+) change=(\d+) "
              r"inputs=([0-9a-f:,]+) attempts=\d+ full_hash=([0-9a-f]{64}) witness_sha256=([0-9a-f]{64})", out, re.M)
txid, to, amount, fee, change, inputs, full_hash, witness = m.groups()
print(json.dumps({"name": name, "operation": op, "txid": txid, "to": to, "amount": int(amount), "fee": int(fee),
                  "change": int(change), "inputs": inputs.split(","), "full_hash": full_hash, "witness_sha256": witness}))
PY
}
plan_txid() { "$PYTHON" -c 'import json,sys
for l in open(sys.argv[1]):
    p = json.loads(l)
    if p["name"] == sys.argv[2]: print(p["txid"])' "$evidence/plan.jsonl" "$1"; }

junit_counts() { # junit.xml expected_tests: adds to the totals; every expected test must have run and passed
    read -r t f e s < <("$PYTHON" - "$1" <<'PY'
import sys, xml.etree.ElementTree as ET
root = ET.parse(sys.argv[1]).getroot()
suite = root if root.tag == "testsuite" else root.find("testsuite")
print(*(int(suite.get(k, 0)) for k in ("tests", "failures", "errors", "skipped")))
PY
    )
    tests_executed=$((tests_executed + t - s)); tests_passed=$((tests_passed + t - f - e - s))
    tests_failed=$((tests_failed + f + e)); tests_skipped=$((tests_skipped + s))
    [ "$t" -eq "$2" ] && [ "$f" -eq 0 ] && [ "$e" -eq 0 ] && [ "$s" -eq 0 ] \
        || { echo "checkpoint tests: $t run, $f failed, $e errors, $s skipped (expected $2 passing)" >&2; return 1; }
}
checkpoint() { # stage expect compare [lagging]
    wait_for "$INDEX_DEADLINE" "indexer at node A's sink ($1)" indexed
    wait_for "$READY_DEADLINE" "API ready ($1)" ready || { curl -sS "http://127.0.0.1:$API_PORT/ready"; return 1; }
    mkdir -p "$evidence/junit"
    local rc=0
    (cd "$services/indexer" && SQL_URI="$db_url" LIVE_STAGE="$1" LIVE_EXPECT="$2" LIVE_COMPARE="$3" LIVE_LAGGING="${4:-}" \
        LIVE_NODES="$NODES" LIVE_PLAN="$evidence/plan.jsonl" LIVE_ADDRESSES="$PAYOUT" \
        LIVE_API_URL="http://127.0.0.1:$API_PORT" LIVE_SOCKET_LOG="$work/socket.jsonl" LIVE_EVIDENCE="$evidence" \
        "$PYTHON" -m pytest -q -rs -s -p no:cacheprovider tests/test_live_integrated.py \
        --junitxml="$evidence/junit/$1.xml") >"$work/checkpoint-$1.log" 2>&1 || rc=$?
    sanitize <"$work/checkpoint-$1.log" | grep -E '^(socket|checkpoint)|passed|failed|Error|assert' | tail -n 20 || true
    junit_counts "$evidence/junit/$1.xml" 6
    return "$rc"
}
browser_state() { # stage txid accepted|removed: the explorer's transaction page at a closed checkpoint
    export LIVE_TX_STATE="$2=$3"
    if ! browser_tests "state-$1" --grep "selected-chain state"; then
        tests_executed=$((tests_executed + 1)); tests_failed=$((tests_failed + 1))
        return 1
    fi
    unset LIVE_TX_STATE
    "$PYTHON" - "$work/browser-state-$1.json" <<'PY'
import json, sys
stats = json.load(open(sys.argv[1]))["stats"]
assert stats["expected"] == 1 and not any(stats[k] for k in ("unexpected", "skipped", "flaky")), stats
PY
    tests_executed=$((tests_executed + 1)); tests_passed=$((tests_passed + 1))
}

# ======================================================================================================================
provenance() {
    "$PYTHON" - "$evidence/provenance.json" <<PY
import json, platform, subprocess, sys
def sh(*a):
    try: return subprocess.run(a, capture_output=True, text=True).stdout.strip()
    except OSError: return None
json.dump({"source_sha": "${SOURCE_SHA:-$(git -C "$repo" rev-parse HEAD 2>/dev/null || echo unknown)}",
           "socket_runtime": "native" if "${LIVE_NATIVE_SOCKET_BIN:-}" else "docker",
           "wallet_runtime": "native" if "${WALLET_CLI_NATIVE:-0}" == "1" else "docker",
           "wallet_source_sha": "${WALLET_SOURCE_SHA:-unknown}",
           "binaries": {"kaspad": {"path": "$KASPAD_BIN", "sha256": "$(sha "$KASPAD_BIN")"},
                        "miner-agent": {"path": "$MINER_BIN", "sha256": "$(sha "$MINER_BIN")"},
                        "kaspa-cli (linux/amd64)": {"path": "$CLI_LINUX_BIN", "sha256": "$(sha "$CLI_LINUX_BIN")"}},
           "indexer_writer": {"rust": {"path": "$INDEXER_BIN", "sha256": "$(sha "$INDEXER_BIN")"}},
           "profile_vector_sha256": "$(sha "$PROFILE_FIXTURE")", "payment_vector_sha256": "$(sha "$PAYMENT_CORPUS")",
           "chain_id": "$EXPECTED_CHAIN_ID", "admission_version": $EXPECTED_ADMISSION,
           "profile": "$LIVE_PROFILE ($NODE_FLAG --utxoindex --enable-unsynced-mining --nodnsseed --disable-upnp)",
           "expected_genesis": "$EXPECTED_GENESIS_HASH", "coinbase_maturity_daa": $COINBASE_MATURITY,
           "deadlines_s": {"node_start": $NODE_START_DEADLINE, "sync": $SYNC_DEADLINE, "fund": $FUND_DEADLINE,
                           "accept": $ACCEPT_DEADLINE, "branch": $BRANCH_DEADLINE,
                           "convergence": $CONVERGENCE_DEADLINE, "index": $INDEX_DEADLINE, "ready": $READY_DEADLINE,
                           "refusal": $REFUSAL_DEADLINE},
           "mining_threads": $MINING_THREADS, "target_bps": $MINER_BPS,
           "reorg_margin_daa": $REORG_MARGIN, "platform": platform.platform(), "python": sys.version.split()[0],
           "go": sh("go", "version"), "node": sh("node", "--version")}, open(sys.argv[1], "w"), indent=1)
PY
    echo "   mining: threads=$MINING_THREADS target-bps=$MINER_BPS reorg-margin-daa=$REORG_MARGIN"
    echo "   deadlines (s): start=$NODE_START_DEADLINE sync=$SYNC_DEADLINE fund=$FUND_DEADLINE accept=$ACCEPT_DEADLINE" \
        "branch=$BRANCH_DEADLINE convergence=$CONVERGENCE_DEADLINE index=$INDEX_DEADLINE ready=$READY_DEADLINE"
}
node_identities() { # file: every node's identity as its own RPC reports it
    for n in A B C; do lc identity "127.0.0.1:$(node_rpc "$n")"; done | "$PYTHON" -c '
import json, os, sys
nodes = [json.loads(l) for l in sys.stdin]
for n in nodes:
    assert n["network"] == os.environ["EXPECTED_NETWORK_NAME"], n
    assert n["genesis_served"] and n["genesis_parentless"] and n["utxo_indexed"], n
assert len({n["p2p_id"] for n in nodes}) == 3, "three independent nodes"
json.dump(dict(zip("ABC", nodes)), open(sys.argv[1], "w"), indent=1)
for k, n in zip("ABC", nodes):
    print("   node", k, n["endpoint"], "p2p", n["p2p_id"], n["network"], "blocks", n["blocks"])' "$1"
}

setup_network() {
    start_node A "$A_P2P"
    start_node B "$B_P2P" --connect=127.0.0.1:$A_P2P
    start_node C "$C_P2P" --connect=127.0.0.1:$A_P2P
    wait_for "$SYNC_DEADLINE" "A, B and C share one DAG" same_dag A B C
    node_identities "$evidence/nodes-initial.json"
}

setup_services() {
    (cd "$services/indexer" && SQL_URI="$DATABASE_URL" "$PYTHON" -c \
        "from dbsession import engine; from sqlalchemy import text
with engine.begin() as c: c.execute(text('DROP SCHEMA public CASCADE; CREATE SCHEMA public'))")
    (cd "$services/api" && DATABASE_URL="$DATABASE_URL" MIGRATIONS_DIR=db/migrations go run ./cmd/api migrate) \
        >"$work/migrate.log" 2>&1 || { cat "$work/migrate.log"; return 1; }
    (cd "$services/api" && go build -o "$work/api" ./cmd/api)
    start_indexer
    start_api "$API_PORT" "$DATABASE_URL" "$EXPECTED_GENESIS_HASH" "$A_RPC"
    # A named profile and contradictory genesis must fail before listening.
    # The separate blank-profile instance preserves the wrong-chain /ready and browser 503 scenario.
    local wrong_genesis profile_status=0
    wrong_genesis=$(printf '0%.0s' {1..64})
    timeout 10 "${api_env[@]}" DATABASE_URL="$DATABASE_URL" PORT="$WRONG_API_PORT" \
        EXPECTED_GENESIS_HASH="$wrong_genesis" KASPAD_RPC_ADDRESS="127.0.0.1:$A_RPC" \
        "$work/api" >"$work/api-wrong-profile.log" 2>&1 || profile_status=$?
    [[ "$profile_status" -eq 1 ]] || { cat "$work/api-wrong-profile.log"; echo "wrong profile tuple did not refuse startup"; return 1; }
    grep -Fq 'requires its exact EXPECTED_GENESIS_HASH' "$work/api-wrong-profile.log"
    echo "PQ_API_PROFILE_GENESIS_REFUSAL=PASS"
    start_api "$WRONG_API_PORT" "$DATABASE_URL" "$wrong_genesis" "$A_RPC" ""
    start_socket_server "$A_RPC"
    wait_for "$READY_DEADLINE" "socket server" curl -fsS "http://127.0.0.1:$SOCKET_PORT/docs"
    start_recorder
    wait_for 60 "socket recorder connected" socket_connected 1
    start_explorer "$BROWSER_PORT" "$API_PORT"
    start_explorer "$WRONG_BROWSER_PORT" "$WRONG_API_PORT"
    wait_for 120 "explorer" curl -fsS "http://127.0.0.1:$BROWSER_PORT/"
    wait_for 120 "wrong-chain explorer" curl -fsS "http://127.0.0.1:$WRONG_BROWSER_PORT/"
}

alice_keys() {
    start_cli_container
    NODE_URL="ws://host.docker.internal:$A_BORSH"
    session a1 alice "$NODE_URL" \
        "pq create alice" "created wallet" \
        "pq keys generate 2 2 1" "batch 0 generated" \
        "pq backup export /work/alice-b0.wallet" "sha256 [0-9a-f]{64}"
    SHA_A=$(grab a1 'sha256 ([0-9a-f]{64})')
    cp "$work/alice-b0.wallet" "$work/offline/alice-b0.wallet"
    session a2 alice "$NODE_URL" \
        "pq open alice" "opened alice" \
        "pq backup verify 0 /work/offline/alice-b0.wallet" "restores exactly" \
        "pq backup custody 0 $SHA_A test: disposable copy in a separate offline directory" "batch 0 covered" \
        "pq payout" "^(${ADDRESS_HRP}[0-9a-z]+)"
    PAYOUT=$(grab a2 "^(${ADDRESS_HRP}[0-9a-z]+)")
    PAYOUT_ADDRESS=$PAYOUT  # the browser suite's live address
    echo "   alice covered payout $PAYOUT"
}

bob_keys() {
    session b1 bob "$NODE_URL" \
        "pq create bob" "created wallet" \
        "pq keys generate 2 1 0" "batch 0 generated" \
        "pq backup export /work/bob-b0.wallet" "sha256 [0-9a-f]{64}"
    SHA_B=$(grab b1 'sha256 ([0-9a-f]{64})')
    session b2 bob "$NODE_URL" \
        "pq open bob" "opened bob" \
        "pq backup verify 0 /work/bob-b0.wallet" "restores exactly" \
        "pq backup custody 0 $SHA_B test: disposable" "batch 0 covered" \
        "pq receive r1" "^(${ADDRESS_HRP}[0-9a-z]+)"
    BOB=$(grab b2 "^(${ADDRESS_HRP}[0-9a-z]+)")
}

maturity_refusal() {
    session a3 alice "$NODE_URL" "pq open alice" "opened alice" "pq keys list" "batch 0" "pq balance" "^balance total="
    balance_matches_node a3
    "$PYTHON" - "$work/a3.out" "$(lc dag "$NODE_GRPC" | cut -d' ' -f2)" "$COINBASE_MATURITY" >"$work/over" <<'PY'
import json, re, sys
out = "\n".join(json.loads(l)["output"] for l in open(sys.argv[1]))
virtual, maturity = int(sys.argv[2]), int(sys.argv[3])
utxos = re.findall(r"^utxo \w+:\d+ (\d+) \S+ daa=(\d+) ?(\S*)", out, re.M)
assert any("immature" in f for _, _, f in utxos), "expected rewards still inside the maturity window"
for amount, daa, flags in utxos:  # every output here is a coinbase reward
    assert ("immature" in flags) == (int(daa) + maturity > virtual), (amount, daa, flags, virtual)
total, spendable = map(int, re.search(r"^balance total=(\d+) spendable=(\d+)", out, re.M).groups())
assert spendable == sum(int(a) for a, _, f in utxos if "immature" not in f) and spendable < total
print(spendable + 1)
PY
    session a3c alice "$NODE_URL" "pq open alice" "opened alice" "pq send $BOB $(cat "$work/over") 1000000" "Insufficient funds"
    session a3d alice "$NODE_URL" "pq open alice" "opened alice" "pq status" "opened|operation|\\$"
    if grep -q 'operation ' "$work/a3d.out"; then fail "a refused send left an operation behind"; fi
    echo "   a send of spendable+1 ($(cat "$work/over") sompi) needing immature rewards was refused"
}

pay() { # name session wallet_home wallet_name destination amount [extra]: one real payment through the CLI
    session "$2" "$3" "$NODE_URL" "pq open $4" "opened $4" "pq send $5 $6 1000000${7:+ $7}" "^operation $ID [a-z]"
    eval "op_$1=\$(grab \"$2\" \"^operation (\$ID) submitted\")"
}
confirm() { # name wallet_home wallet_name: mine until the node's selected chain accepts it, then the wallet's record
    local op txid; eval "op=\$op_$1"
    session "$1-s" "$2" "$NODE_URL" "pq open $3" "opened $3" "pq status $op" "^operation $ID [a-z]"
    txid=$(grab "$1-s" 'txid=(\w+)')
    accepted_on A "$txid" || mine_until A "$ACCEPT_DEADLINE" "$1 $txid accepted on A's selected chain" accepted_on A "$txid"
    session "$1-a" "$2" "$NODE_URL" "pq open $3" "opened $3" "pq status $op" "^operation $ID [a-z]"
    [ "$(op_state "$1-a" "$op")" = accepted ] || fail "$1 not accepted by the wallet"
    plan_add "$1" "$1-a" "$op"
    echo "   $1 $txid: $(tail -n 1 "$evidence/plan.jsonl")"
}

bob_spends() {
    session a5 alice "$NODE_URL" "pq open alice" "opened alice" "pq receive from-bob" "^(${ADDRESS_HRP}[0-9a-z]+)"
    ALICE_R=$(grab a5 "^(${ADDRESS_HRP}[0-9a-z]+)")
    session b3 bob "$NODE_URL" "pq open bob" "opened bob" "pq keys list" "batch 0" "pq balance" "^balance total="
    balance_matches_node b3
    pay p2 b4 bob bob "$ALICE_R" 1000000000
    confirm p2 bob bob
}

partition_c() { # C leaves: it restarts on a port A cannot dial, with no peers of its own
    wait_for "$SYNC_DEADLINE" "C has A's DAG before the partition" same_dag A B C
    stop_node C
    start_node C "$C_P2P_ALONE"
}

c_mines_heavier_branch() {
    mine_until C "$BRANCH_DEADLINE" "C's isolated branch exceeds A by $REORG_MARGIN DAA" ahead_of_a
    stop_node C
    start_node C "$C_P2P_ALONE" --connect=127.0.0.1:$A_P2P
    wait_for "$CONVERGENCE_DEADLINE" "A, B and C converge after the reconnect" same_dag A B C
    not_accepted_on A "$PR" || fail "C's branch did not remove pr from A's selected chain"
    echo "   pr $PR left the selected chain on A, B and C"
}

wallet_after_reorg() {
    session g3 alice "$NODE_URL" "pq open alice" "opened alice" "pq status $op_pr" "^operation $ID [a-z]" \
        "pq keys list" "batch 0" "pq balance" "^balance total="
    balance_matches_node g3
    # the wallet's acceptance bit must equal A's selected chain (the node the wallet uses); no particular
    # non-accepted state is required, but a stale "accepted" while pr is off the selected chain fails
    local state on_chain=false; state=$(op_state g3 "$op_pr")
    accepted_on A "$PR" && on_chain=true
    [ "$([ "$state" = accepted ] && echo true || echo false)" = "$on_chain" ] \
        || fail "wallet reports pr $state, but pr accepted on A's selected chain is $on_chain"
    echo "   wallet reports pr $state (selected chain accepted: $on_chain); its balance equals the node's view"
}

reaccept_pr() {
    mine_until A "$ACCEPT_DEADLINE" "pr accepted again on A's selected chain" accepted_on A "$PR"
    wait_for "$SYNC_DEADLINE" "A, B and C share one DAG" same_dag A B C
    session g4 alice "$NODE_URL" "pq open alice" "opened alice" "pq status $op_pr" "^operation $ID [a-z]"
    [ "$(op_state g4 "$op_pr")" = accepted ] || fail "the wallet does not report pr accepted again"
    [ "$(grab g4 'txid=(\w+)')" = "$PR" ] || fail "the reorg changed pr's transaction"
}

mine_blocks() { # node count: real PoW until node A has `count` more blocks
    local target=$(($(lc dag "$NODE_GRPC" | cut -d' ' -f1) + $2))
    mine_until "$1" "$ACCEPT_DEADLINE" "$2 more blocks" advanced "$target"
}

indexer_crash() {
    start_miner A
    wait_for "$ACCEPT_DEADLINE" "blocks while the indexer runs" advanced $(($(lc dag "$NODE_GRPC" | cut -d' ' -f1) + 5))
    kill -KILL "$indexer"; reap "$indexer"
    echo "   indexer SIGKILLed during mining"
    wait_for "$ACCEPT_DEADLINE" "blocks while the indexer is down" advanced $(($(lc dag "$NODE_GRPC" | cut -d' ' -f1) + 5))
    stop_miner
    local t0; t0=$(date +%s)
    start_indexer
    wait_for "$INDEX_DEADLINE" "indexer resumes to the sink after SIGKILL" indexed
    echo "   resumed to the sink in $(($(date +%s) - t0))s"
}

restart_api_and_socket() {
    local t0; t0=$(date +%s)
    stop_api "$API_PORT"
    start_api "$API_PORT" "$db_url" "$EXPECTED_GENESIS_HASH" "$A_RPC"
    wait_for "$READY_DEADLINE" "API ready after restart" ready
    echo "   API restarted and ready in $(($(date +%s) - t0))s"
    t0=$(date +%s)
    local before; before=$(connects)
    stop_socket_server
    ready >/dev/null || fail "the API must stay ready while the socket server is down"
    start_socket_server "$A_RPC"
    wait_for "$READY_DEADLINE" "socket server after restart" curl -fsS "http://127.0.0.1:$SOCKET_PORT/docs"
    wait_for 60 "socket recorder reconnected" socket_connected $((before + 1))
    echo "   socket server restarted, recorder reconnected in $(($(date +%s) - t0))s"
    mine_blocks A 5
}

backup_restore() {
    local t0 dump
    dump="$work/index.dump"
    t0=$(date +%s)
    ${pg_tools[@]+"${pg_tools[@]}"} pg_dump --format=custom --no-owner --dbname="$PG_TOOLS_URL" >"$dump"
    local dump_s=$(($(date +%s) - t0))
    (cd "$services/indexer" && SQL_URI="$DATABASE_URL" "$PYTHON" -c "
from dbsession import engine; from sqlalchemy import text
name = '\"' + '$RESTORED_URL'.rsplit('/', 1)[1] + '\"'  # quoted: keeps the case pg_restore connects with
with engine.connect().execution_options(isolation_level='AUTOCOMMIT') as c:
    c.execute(text(f'DROP DATABASE IF EXISTS {name} WITH (FORCE)')); c.execute(text(f'CREATE DATABASE {name}'))")
    t0=$(date +%s)
    ${pg_tools[@]+"${pg_tools[@]}"} pg_restore --no-owner --exit-on-error --dbname="${PG_TOOLS_URL%_test}_restored_test" <"$dump"
    local restore_s=$(($(date +%s) - t0))
    printf 'pg_dump --format=custom --no-owner\t%ss\t%s bytes\npg_restore --no-owner --exit-on-error (separate database)\t%ss\n' \
        "$dump_s" "$(wc -c <"$dump" | tr -d ' ')" "$restore_s" >>"$evidence/durations.tsv"
    # what an operator checks before starting the indexer on the copy: schema, identity, cursor
    (cd "$services/indexer" && SQL_URI="$RESTORED_URL" "$PYTHON" - "$evidence/restored-before-start.json" <<'PY'
import json, sys
import dbsession
from helper import KeyValueStore
from tests.live_check import durable_cursor
version = dbsession.require_schema()
assert version >= dbsession.REQUIRED_SCHEMA_VERSION
state = {"schema_version": version, "identity": KeyValueStore.chain_identity(), "cursor": durable_cursor(),
         "history_start": KeyValueStore.get("history_start_hash"), "from_genesis": KeyValueStore.get("history_from_genesis"),
         "incomplete": KeyValueStore.get(KeyValueStore.INCOMPLETE_KEY)}
assert state["from_genesis"] == "true" and not state["incomplete"], state
json.dump(state, open(sys.argv[1], "w"), indent=1, default=str)
print(f"   restored copy: schema {version}, cursor {state['cursor']}")
PY
    )
    echo "   pg_dump ${dump_s}s, pg_restore ${restore_s}s"
}

db_fingerprint() { # url: cursor and row counts, to prove a refused source wrote nothing
    (cd "$services/indexer" && SQL_URI="$1" "$PYTHON" -c "
from sqlalchemy import text
from dbsession import engine
with engine.connect() as c:
    print([c.execute(text(q)).scalar() for q in ('select value from vars where key = \'vspc_last_start_hash\'',
          'select count(*) from blocks', 'select count(*) from transactions', 'select count(*) from utxos',
          'select count(*) from address_tx')])")
}

wrong_chain_refused() {
    spawn "$KASPAD_BIN" --simnet --utxoindex --enable-unsynced-mining --nologfiles --disable-upnp --nodnsseed \
        --appdir="$work/wrong-node" --rpclisten=127.0.0.1:$WRONG_RPC --listen=127.0.0.1:$((WRONG_RPC + 1)) \
        >"$work/wrong-node.log" 2>&1
    local wrong=$!
    pids+=($wrong)
    wait_for "$NODE_START_DEADLINE" "wrong-chain node rpc" lc dag "127.0.0.1:$WRONG_RPC"
    local before after
    before=$(db_fingerprint "$RESTORED_URL")
    spawn in_dir "$services/indexer" env KASPAD_HOST_1="127.0.0.1:$WRONG_RPC" ENABLE_STEALTH_INDEXING=false \
        ADDRESS_PROFILE=$LIVE_PROFILE EXPECTED_GENESIS_HASH=$EXPECTED_GENESIS_HASH SQL_URI="$RESTORED_URL" "${indexer_cmd[@]}" \
        >"$work/indexer-wrong.log" 2>&1
    local p=$!
    pids+=($p)
    wait_for "$REFUSAL_DEADLINE" "indexer refuses the wrong-chain endpoint" \
        grep -Eq 'not on the (indexed|expected) chain|wrong_chain' "$work/indexer-wrong.log" \
        || { tail -n 30 "$work/indexer-wrong.log"; return 1; }
    kill -KILL "$p" 2>/dev/null || true; reap "$p"
    after=$(db_fingerprint "$RESTORED_URL")
    [ "$before" = "$after" ] || fail "the refused endpoint changed the restored database: $before -> $after"
    start_api "$WRONG_NODE_API_PORT" "$RESTORED_URL" "$EXPECTED_GENESIS_HASH" "$WRONG_RPC"
    local code; code=$(curl -s -o "$work/wrong-node-ready.json" -w '%{http_code}' "http://127.0.0.1:$WRONG_NODE_API_PORT/ready")
    [ "$code" = 503 ] || fail "an API on the restored copy reports ready against a wrong-chain node ($code)"
    stop_api "$WRONG_NODE_API_PORT"
    stop_pids "$wrong"
    echo "   refused; restored copy unchanged $after; /ready 503 $(cat "$work/wrong-node-ready.json")"
}

source_fingerprint() { # cursor and the rows only the block/acceptance processors write (not the address mapper)
    (cd "$services/indexer" && SQL_URI="$db_url" "$PYTHON" -c "
from sqlalchemy import text
from dbsession import engine
with engine.connect() as c:
    print([c.execute(text(q)).scalar() for q in ('select value from vars where key = \'vspc_last_start_hash\'',
          'select count(*) from blocks', 'select count(*) from transactions', 'select count(*) from utxos')])")
}
cursor_daa() { # DAA score of the durable acceptance cursor's block
    (cd "$services/indexer" && SQL_URI="$db_url" "$PYTHON" -c "
from sqlalchemy import text
from dbsession import engine
with engine.connect() as c:
    print(c.execute(text('select b.daa_score from vars v join blocks b on b.hash = v.value '
                         'where v.key = \'vspc_last_start_hash\'')).scalar())")
}
start_indexer_on() { # log endpoint...: an indexer on the current database with only these endpoints, in this order
    local log=$1 i=1 e hosts=(); shift
    for e in "$@"; do hosts+=("KASPAD_HOST_$i=$e"); i=$((i + 1)); done
    spawn in_dir "$services/indexer" env "${hosts[@]}" ENABLE_STEALTH_INDEXING=false \
        ADDRESS_PROFILE=$LIVE_PROFILE EXPECTED_GENESIS_HASH=$EXPECTED_GENESIS_HASH SQL_URI="$db_url" "${indexer_cmd[@]}" \
        >>"$work/$log" 2>&1
    indexer=$!
    pids+=($indexer)
}
browser_index_state() { # stage state: the explorer's index status while the index is visibly not current
    export LIVE_EXPECT_INDEX_STATE="$2"
    if ! browser_tests "index-$1" --grep "only source is lagging"; then
        tests_executed=$((tests_executed + 1)); tests_failed=$((tests_failed + 1))
        return 1
    fi
    unset LIVE_EXPECT_INDEX_STATE
    "$PYTHON" - "$work/browser-index-$1.json" <<'PY'
import json, sys
stats = json.load(open(sys.argv[1]))["stats"]
assert stats["expected"] == 1 and not any(stats[k] for k in ("unexpected", "skipped", "flaky")), stats
PY
    tests_executed=$((tests_executed + 1)); tests_passed=$((tests_passed + 1))
}
lagging_ready() { # /ready is 503 and names the lagging source as the acceptance gap
    local code
    code=$(within_wait_deadline curl -s -o "$work/lagging-ready.json" -w '%{http_code}' "http://127.0.0.1:$API_PORT/ready") || true
    [ "$code" = 503 ] && "$PYTHON" - "$work/lagging-ready.json" <<'PY'
import json, sys
r = json.load(open(sys.argv[1]))
assert r["status"] == "not_ready" and r["checks"]["index_progress"] == "incomplete_history", r
assert r["checks"]["capabilities"] == "incomplete" and r["checks"]["chain"] == "ok", r
assert r["coverage"]["views"]["acceptance"] == "source_lagging", r
assert "source_lagging" in r["coverage"]["incomplete_reason"].split(","), r
caps = r["coverage"]["history_capabilities"]
assert caps["accepted_transactions"] == "incomplete" and caps["current_funds"] == "unavailable", caps
PY
}

# G7.3/G9.7 lagging source: B (stopped while A mined) restarts isolated, so it is the same chain but behind the
# verified cursor. As the only endpoint it is never used: the index stays unchanged and visibly incomplete (live
# incomplete-source boundary: /ready 503, capabilities incomplete, explorer "Not verified"). Listed before A, it is
# skipped: the indexer uses A and continues from the verified cursor, never from B's tip.
lagging_source_failover() {
    mine_blocks A 20  # B, stopped, falls further behind than the virtual/sink DAA gap
    wait_for "$INDEX_DEADLINE" "indexer at A's sink before the lagging source" indexed
    start_node B "$B_P2P"  # no --connect, and neither A nor C dials B: isolated on its old data
    local cursor b_daa before after
    cursor=$(cursor_daa)
    b_daa=$(virtual_daa B)
    [ "$b_daa" -lt "$cursor" ] || fail "B (virtual DAA $b_daa) is not behind the cursor (DAA $cursor)"
    stop_pids "$indexer"
    before=$(source_fingerprint)
    start_indexer_on indexer-lagging.log "127.0.0.1:$B_RPC"
    wait_for "$REFUSAL_DEADLINE" "the lagging-only source is not used" \
        awk -v m="No usable kaspad: 127.0.0.1:$B_RPC lagging" 'substr($0, length($0) - length(m) + 1) == m { f = 1 } END { exit !f }' \
            "$work/indexer-lagging.log" \
        || { tail -n 30 "$work/indexer-lagging.log"; return 1; }
    wait_for "$READY_DEADLINE" "/ready 503 naming source_lagging" lagging_ready \
        || { cat "$work/lagging-ready.json"; return 1; }
    browser_index_state lagging incomplete_history
    if grep -qF -e 'Start hash:' -e "$ready_marker" "$work/indexer-lagging.log"; then
        fail "the indexer entered its loop with only a lagging source"
    fi
    stop_pids "$indexer"
    after=$(source_fingerprint)
    [ "$before" = "$after" ] || fail "the lagging source changed the index: $before -> $after"
    echo "   lagging-only: B virtual DAA $b_daa < cursor DAA $cursor; never used; index unchanged $after; /ready 503"
    start_indexer_on indexer-failover.log "127.0.0.1:$B_RPC" "127.0.0.1:$A_RPC"
    mine_blocks A 5
    wait_for "$INDEX_DEADLINE" "indexer (lagging B first, A second) at A's sink" indexed \
        || { tail -n 30 "$work/indexer-failover.log"; return 1; }
    grep -qF "$ready_marker" "$work/indexer-failover.log" || fail "the failover indexer did not start its loop"
    if grep -q 'No usable kaspad' "$work/indexer-failover.log"; then fail "a synced A was not used"; fi
    after=$(cursor_daa)
    [ "$after" -gt "$cursor" ] || fail "the cursor did not continue from the verified one ($cursor -> $after)"
    wait_for "$READY_DEADLINE" "API ready after the failover" ready
    echo "   lagging B listed first: indexer used A; cursor DAA $cursor -> $after, never B's tip ($b_daa)"
    stop_pids "$indexer"
    start_indexer
    stop_node B  # it rejoins A in the next step
}

# G7.3/G9.7 same-chain node replacement: the indexer's active source (C, its first endpoint) stops while the
# indexer runs; the same process continues on A (same chain, verified on failover) without a restart or cursor reset.
same_chain_replacement() {
    wait_for "$SYNC_DEADLINE" "A, B and C share one DAG" same_dag A B C
    stop_pids "$indexer"
    start_indexer_on indexer-replace.log "127.0.0.1:$C_RPC" "127.0.0.1:$A_RPC"
    local p=$indexer before after mark
    local using_c="Using kaspad 127.0.0.1:$C_RPC (" using_a="Using kaspad 127.0.0.1:$A_RPC ("
    wait_for "$INDEX_DEADLINE" "indexer on C (first endpoint) at the sink" indexed
    wait_for 60 "indexer loop on C" grep -qF "$ready_marker" "$work/indexer-replace.log"
    # C is the active source: the last endpoint that served a verified operation (the writer's "Using kaspad" line) is C, not A
    wait_for 60 "a verified operation served by C" grep -Fq "$using_c" "$work/indexer-replace.log"
    [ "$(grep -o 'Using kaspad [^ ]* (' "$work/indexer-replace.log" | tail -n 1)" = "$using_c" ] \
        || fail "C was not the indexer's active source before it stopped: $(grep 'Using kaspad' "$work/indexer-replace.log")"
    mark=$(wc -l <"$work/indexer-replace.log")
    before=$(cursor_daa)
    stop_node C
    mine_blocks A 5
    wait_for "$INDEX_DEADLINE" "the same indexer continues on A after C stopped" indexed \
        || { tail -n 30 "$work/indexer-replace.log"; return 1; }
    kill -0 "$p" 2>/dev/null || fail "the indexer exited when its source stopped"
    if grep -Eq 'No usable kaspad|script crashed' "$work/indexer-replace.log"; then
        fail "the replacement source was not used"
    fi
    [ "$(grep -cF "$ready_marker" "$work/indexer-replace.log")" = 1 ] || fail "the indexer restarted"
    grep -Fq "$using_a" < <(tail -n "+$((mark + 1))" "$work/indexer-replace.log") \
        || fail "the indexer did not switch its active source from C to A"
    after=$(cursor_daa)
    [ "$after" -gt "$before" ] || fail "the cursor did not advance on the replacement ($before -> $after)"
    echo "   C stopped under the running indexer (pid $p); continued on A, cursor DAA $before -> $after"
    start_node C "$C_P2P" --connect=127.0.0.1:$A_P2P
    wait_for "$SYNC_DEADLINE" "C rejoins A and B" same_dag A B C
    stop_pids "$indexer"
    start_indexer
}

resume_on_restored() {
    mine_blocks A 5   # the chain moves on while the copy is prepared
    stop_pids "$indexer"
    use_db "$RESTORED_URL"
    local t0; t0=$(date +%s)
    start_indexer
    stop_api "$API_PORT"
    start_api "$API_PORT" "$RESTORED_URL" "$EXPECTED_GENESIS_HASH" "$A_RPC"
    wait_for "$INDEX_DEADLINE" "indexer resumes on the restored copy" indexed
    echo "   indexer and API on the restored database; caught up in $(($(date +%s) - t0))s"
}

wallet_restore_and_final_payment() {
    rm -rf "$work/alice"
    session r1 alice2 "$NODE_URL" \
        "pq restore /work/offline/alice-b0.wallet" "restored alice" \
        "pq keys list" "batch 0" \
        "pq balance" "^balance total=" \
        "pq send $BOB 300000000 1000000" "No covered Change payment key"
    balance_matches_node r1
    session r2 alice2 "$NODE_URL" "pq open alice" "opened alice" "pq keys generate 1 2 0" "batch 1 generated" \
        "pq backup export /work/alice-b1.wallet" "sha256 [0-9a-f]{64}"
    SHA_A1=$(grab r2 'sha256 ([0-9a-f]{64})')
    cp "$work/alice-b1.wallet" "$work/offline/"
    session r3 alice2 "$NODE_URL" "pq open alice" "opened alice" \
        "pq backup verify 1 /work/offline/alice-b1.wallet" "restores exactly" \
        "pq backup custody 1 $SHA_A1 test: disposable copy in a separate offline directory" "batch 1 covered"
    session b5 bob "$NODE_URL" "pq open bob" "opened bob" "pq receive final" "^(${ADDRESS_HRP}[0-9a-z]+)"
    BOB_FINAL=$(grab b5 "^(${ADDRESS_HRP}[0-9a-z]+)")
    pay p3 r4 alice2 alice "$BOB_FINAL" 300000000
    confirm p3 alice2 alice
    "$PYTHON" - "$work/r1.out" "$evidence/plan.jsonl" <<'PY' || fail "p3 must spend outputs the restored wallet recovered"
import json, re, sys
out = "\n".join(json.loads(l)["output"] for l in open(sys.argv[1]))
recovered = {m for m in re.findall(r"^utxo (\w+:\d+) ", out, re.M)}
p3 = [json.loads(l) for l in open(sys.argv[2]) if json.loads(l)["name"] == "p3"][0]
assert recovered and set(p3["inputs"]) <= recovered, (p3["inputs"], len(recovered))
print(f"   p3 spends recovered outputs {p3['inputs']}")
PY
    session b6 bob "$NODE_URL" "pq open bob" "opened bob" "pq keys list" "batch 0" "pq balance" "^balance total="
    balance_matches_node b6
}

browser_suite() {
    live_money="$work/money.jsonl"
    "$PYTHON" - "$evidence/plan.jsonl" >"$live_money" <<'PY'
import json, sys
plan = {p["name"]: p for p in map(json.loads, open(sys.argv[1]))}
for name in ("p1", "p3"):  # the last recipient (bob's "final" address) received exactly one payment
    print(json.dumps({k: str(plan[name][k]) for k in ("txid", "to", "amount", "fee")}))
PY
    browser_qualification "$A_RPC" || { tests_failed=$((tests_failed + 1)); return 1; }
    # browser_qualification (browser.sh) passes only with exactly 4 live and 6 checkpoint tests, all expected
    tests_executed=$((tests_executed + 10)); tests_passed=$((tests_passed + 10))
}

# ======================================================================================================================
echo "== integrated Stage B qualification: work $work, evidence $evidence"
step "provenance and declared deadlines" provenance
step "three nodes, separate appdirs, same $LIVE_PROFILE profile" setup_network
step "PostgreSQL migrate, indexer on A/B/C, API, socket server, explorers" setup_services
step "alice: keys, verified backup, custody, covered payout" alice_keys
step "real PoW to the payout until rewards mature (some still immature)" \
    mine_until A "$FUND_DEADLINE" "mature and immature rewards" funded
step "B and C follow A" wait_for "$SYNC_DEADLINE" "A, B and C share one DAG" same_dag A B C
step "indexer verified the genesis of a synced node" \
    wait_for "$INDEX_DEADLINE" "indexer genesis check" grep -q 'Node has the expected genesis' "$work/indexer.log"
touch "$evidence/plan.jsonl"
step "checkpoint funded" checkpoint funded "" A,B,C
step "bob: keys, verified backup, covered receive address" bob_keys
step "maturity: wallet = node, premature spend refused" maturity_refusal
step "delay: node B stops (data kept)" stop_node B
step "p1: alice pays bob 1234567891 with change" pay p1 a4 alice alice "$BOB" 1234567891
step "p1 accepted" confirm p1 alice alice
step "recovery: lagging source never used, incomplete visible; failover to A from the verified cursor" \
    lagging_source_failover
step "node B restarts on its data and catches up" start_node B "$B_P2P" --connect=127.0.0.1:$A_P2P
step "B and C hold p1" wait_for "$SYNC_DEADLINE" "A, B and C share one DAG" same_dag A B C
step "checkpoint p1" checkpoint p1 "p1=accepted" A,B,C
step "p2: bob spends the received output to alice with change" bob_spends
step "checkpoint p2" checkpoint p2 "p1=accepted,p2=accepted" A,B,C
step "recovery: active source C stops under the indexer; same-chain replacement A" same_chain_replacement
step "checkpoint replaced" checkpoint replaced "p1=accepted,p2=accepted" A,B,C
step "partition: node C isolated" partition_c
step "pr: alice pays bob 400000000 while C is away" pay pr g1 alice alice "$BOB" 400000000
step "pr accepted on A" confirm pr alice alice
PR=$(plan_txid pr)
step "checkpoint partition (C lacks pr)" checkpoint partition "p1=accepted,p2=accepted,pr=accepted" A,B "C:pr"
step "explorer: pr accepted" browser_state partition "$PR" accepted
step "C mines a heavier branch alone, reconnects; selected chain reorganizes" c_mines_heavier_branch
step "checkpoint removed (pr off the selected chain, raw kept)" \
    checkpoint removed "p1=accepted,p2=accepted,pr=removed" A,B,C
step "explorer: pr not accepted" browser_state removed "$PR" removed
step "wallet after the reorg equals the node" wallet_after_reorg
step "pr accepted again by a new chain block" reaccept_pr
step "checkpoint reaccepted (counted once)" \
    checkpoint reaccepted "p1=accepted,p2=accepted,pr=reaccepted:partition" A,B,C
step "explorer: pr accepted again" browser_state reaccepted "$PR" accepted
step "recovery: indexer SIGKILL during mining, restart" indexer_crash
step "checkpoint after indexer crash" checkpoint indexer-killed "p1=accepted,p2=accepted,pr=accepted" A,B,C
step "recovery: API restart, socket server restart and reconnect" restart_api_and_socket
step "checkpoint after service restarts (socket reconnect refetches)" \
    checkpoint services-restarted "p1=accepted,p2=accepted,pr=accepted" A,B,C
step "recovery: pg_dump -> pg_restore into a separate database" backup_restore
step "recovery: wrong-chain RPC endpoint refused, restored copy intact" wrong_chain_refused
step "recovery: indexer and API resume on the restored database" resume_on_restored
step "checkpoint restored" checkpoint restored "p1=accepted,p2=accepted,pr=accepted" A,B,C
step "recovery: wallet backup -> clean profile -> recovered output pays bob (p3)" wallet_restore_and_final_payment
step "B and C hold p3" wait_for "$SYNC_DEADLINE" "A, B and C share one DAG" same_dag A B C
step "checkpoint final" checkpoint final "p1=accepted,p2=accepted,pr=accepted,p3=accepted" A,B,C
step "explorer: Playwright live-chain suite (socket hints while mining, exact money)" browser_suite
step "B and C follow the browser-phase blocks" wait_for "$SYNC_DEADLINE" "A, B and C share one DAG" same_dag A B C
step "checkpoint closing" checkpoint closing "p1=accepted,p2=accepted,pr=accepted,p3=accepted" A,B,C
node_identities "$evidence/nodes-final.json"
current_step="done"
echo "== INTEGRATED PASS"

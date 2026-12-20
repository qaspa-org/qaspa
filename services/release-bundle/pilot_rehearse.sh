#!/usr/bin/env bash
# Closed shared pilot rehearsal (PILOT.md), CI only. Installs the verified bundle with the RUNBOOK.md steps
# (literally, as rehearse.sh does), places the node binaries outside the bundle with the PILOT.md `node-bin` step
# (literally), starts three nodes and one paced miner from there with the TEST HARNESS (pilot_harness.sh, to be
# replaced by the C/N launcher), runs the services with pilot.sh, and proves on real PoW:
#   mining (cadence recorded) -> maturity -> owner(node 1) -> Artem(node 2) payment and back, with the bundled
#   kaspa-cli pq -> `pilot.sh stop`/`start` keeps cursor, rows and balances -> simulated host restart (SIGKILL of
#   everything, PostgreSQL restarted) keeps them too -> wallet restore from backup -> another real payment ->
#   the PILOT.md compatible update (literally; to a fresh verified extraction of the same release) with the nodes
#   running: the same node processes, the same cursor and rows ->
#   `pilot.sh reset` on a copy of the instance: refusals (also of a start while a reset waits), a forced DDL failure
#   rolled back, pg_dump first, wallet backups untouched, re-index from Genesis to the same state.
#
# usage: pilot_rehearse.sh
# env:   QASPA_HOME, QASPA_BUNDLE_TAR, QASPA_EXPECT_COMMIT, QASPA_EXPECT_SEAL, QASPA_DATABASE_URL (role may CREATEDB),
#        EVIDENCE_DIR, MINER_PAYOUT_ADDRESS (warm-up mining before the wallets exist); optional PG_CONTAINER
#        (docker id of PostgreSQL, restarted in the host-restart phase),
#        PILOT_MINE_SECONDS (first mining window, default 180).
# `pilot.sh status` must never report a process that runs from inside the Services bundle.
# Prints `== PILOT REHEARSAL PASS` only when every phase held.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
runbook=$here/RUNBOOK.md
NODE_BIN=$QASPA_HOME/node-bin/${QASPA_EXPECT_COMMIT:?}   # where the PILOT.md node-bin step places this release
: "${QASPA_HOME:?}" "${EVIDENCE_DIR:?}" "${QASPA_DATABASE_URL:?}"
mkdir -p "$EVIDENCE_DIR"
ev=$(cd "$EVIDENCE_DIR" && pwd)
: >"$ev/steps.tsv"
: >"$ev/cadence.tsv"
COPY=$QASPA_HOME-copy
WS=$(mktemp -d)   # wallet homes and backups: participants' own state, never under QASPA_HOME
t_start=$(date +%s)

step() { # name [document]: the exact block of RUNBOOK.md (or PILOT.md), in a fresh bash -euo pipefail (as rehearse.sh)
    local name=$1 doc=${2:-$runbook} file="$ev/step-$1.sh"
    awk -v marker="<!-- step: $name -->" '
        $0 == marker { found++; armed = 1; next }
        armed && /^```bash$/ { inside = 1; armed = 0; next }
        inside && /^```$/ { inside = 0; next }
        inside { print }
        END { if (found != 1) exit 3 }' "$doc" >"$file" || { echo "$(basename "$doc") has no single step $name" >&2; exit 1; }
    echo "== $(basename "$doc" .md) step: $name"
    bash -euo pipefail "$file" 2>&1 | sed 's/^/   /'
}
phase() { printf '%s\t%s\n' "$1" "$(($(date +%s) - t_start))" | tee -a "$ev/steps.tsv"; }
env_of() { QASPA_HOME=$1; . "$1/bundle/services/release-bundle/ops.sh"; . "$1/pilot.env"; }  # call in a subshell
P() { QASPA_HOME=${HOME_OF:-$QASPA_HOME} bash "$QASPA_HOME/bundle/services/release-bundle/pilot.sh" "$@" 2>&1 | sed 's/^/   /'; }
H() { bash "$QASPA_HOME/bundle/services/release-bundle/pilot_harness.sh" "$@" 2>&1 | sed 's/^/   /'; }
D() { # EXPECTED LABEL: `pilot.sh doctor --json` at a known state must give that verdict (doctor plan §6)
    local out code verdict
    set +e; out=$(bash "$QASPA_HOME/bundle/services/release-bundle/pilot.sh" doctor --json); code=$?; set -e
    printf '%s\n' "$out" >"$ev/doctor-$2.json"
    verdict=$(python3 -c 'import json, sys; print(json.loads(sys.stdin.read())["verdict"])' <<<"$out")
    echo "   doctor $2: $verdict (exit $code)"
    [ "$verdict" = "$1" ] && return 0
    python3 -c 'import json, sys
for c in json.loads(sys.stdin.read())["checks"]:
    if c["status"] != "ok": print("   ", c["id"], c["status"], c["reason"])' <<<"$out" >&2
    echo "doctor $2: expected $1, got $verdict" >&2
    return 1
}
blocks() { (env_of "$QASPA_HOME"; NODE_RPC=$PILOT_NODE1_RPC; node_dag | awk '{print $2}'); }
wallet() {
    (env_of "$QASPA_HOME"; load_services_env
     KASPA_CLI="$NODE_BIN/kaspa-cli" NODE_RPC=$PILOT_NODE1_RPC NODE_BORSH=$PILOT_NODE1_BORSH \
         OWNER_BORSH=$PILOT_NODE1_BORSH ARTEM_BORSH=$PILOT_NODE2_BORSH API_URL=$API_URL \
         PYTHONPATH="$B/services/indexer" "$PY_INDEXER" -B "$B/services/release-bundle/pilot_wallet.py" "$WS" "$@") \
        2>&1 | tee -a "$ev/wallet.txt" | sed 's/^/   /'
}
wait_sink() { # home: with the miner stopped, that instance's cursor is node 1's sink
    (env_of "$1"; load_services_env
     cd "$B/services/indexer" && INDEXER_LIVE_RPC=$PILOT_NODE1_RPC "$PY_INDEXER" -c \
         'from tests import live_check; live_check.wait_caught_up(timeout=900)')
}
status_clean() { # pilot.sh status of the live instance names no process that runs from inside the Services bundle
    local out
    out=$(bash "$QASPA_HOME/bundle/services/release-bundle/pilot.sh" status 2>&1) || true
    sed 's/^/   /' <<<"$out" | tee -a "$ev/status.txt"
    grep -q '^instance ' <<<"$out" || { echo "pilot.sh status printed no process table" >&2; return 1; }
    if grep -F 'from inside the Services bundle' <<<"$out" >&2; then
        echo "pilot.sh status reports a process running from inside the Services bundle" >&2; return 1
    fi
    echo "   STATUS: no process runs from inside the Services bundle"
}
on_node_bin() { # harness process names: each runs its binary from the node-bin directory, outside the bundle
    (env_of "$QASPA_HOME"; bin=$(realpath -e "$NODE_BIN"); for s in "$@"; do
         pid=$(cat "$RUN/$s.pid"); exe=$(readlink "/proc/$pid/exe")
         case $exe in "$bin"/*) echo "   $s pid $pid runs $exe" ;;
             *) echo "$s pid $pid runs $exe, not from $bin" >&2; exit 1 ;; esac
     done)
}
node_ids() { # "name pid boot start" of each running node; empty for a node that is not running
    (env_of "$QASPA_HOME"; for n in node1 node2 node3; do
         [ "$(service_state "$n")" = running ] && cat "$RUN/$n.id"; done)
}
settle() { H miner-stop; H wait-synced 300; wait_sink "${HOME_OF:-$QASPA_HOME}"; }
mine_for() { # seconds: one paced mining window to the owner's payout; records the cadence
    local b0 b1 t0 t1
    b0=$(blocks)
    t0=$(date +%s.%N)
    H miner-start "$payout"
    sleep "$1"
    H miner-stop
    t1=$(date +%s.%N)
    H wait-synced 300
    b1=$(blocks)
    printf '%s\t%s\t%s\n' "$(awk -v a="$t0" -v b="$t1" 'BEGIN { printf "%.1f", b - a }')" "$b0" "$b1" >>"$ev/cadence.tsv"
    echo "   mined $((b1 - b0)) blocks in $(tail -1 "$ev/cadence.tsv" | cut -f1) s"
    [ "$services_up" = 0 ] || wait_sink "${HOME_OF:-$QASPA_HOME}"
}
confirm_mined() { # name: mine until wallet, node, SQL and REST agree that the payment is accepted
    local i
    for i in 1 2 3 4 5 6; do
        mine_for 30
        wallet confirm "$1" && return 0
        echo "   $1 not yet accepted everywhere (round $i)"
    done
    return 1
}
fingerprint() { # database URL: the index state that must survive restarts and be rebuilt identically by a reset
    psql "$1" -v ON_ERROR_STOP=1 -tA <<'SQL'
SELECT 'cursor ' || value FROM vars WHERE key = 'vspc_last_start_hash';
SELECT 'history ' || string_agg(key || '=' || value, ' ' ORDER BY key) FROM vars
    WHERE key IN ('network_name', 'history_start_hash', 'history_from_genesis');
SELECT 'blocks ' || count(*) || ' ' || md5(coalesce(string_agg(hash, ',' ORDER BY hash), '')) FROM blocks;
SELECT 'transactions ' || count(*) || ' accepted ' || count(*) FILTER (WHERE is_accepted) || ' ' ||
    md5(coalesce(string_agg(transaction_id || ':' || is_accepted || ':' || coalesce(encode(payload, 'hex'), '<null>'),
                             ',' ORDER BY transaction_id), '')) FROM transactions;  -- payload: NULL, empty, bytes distinct
SELECT 'outputs ' || count(*) || ' ' || coalesce(sum(amount), 0) FROM tx_outputs;
SELECT 'utxos ' || count(*) || ' ' || coalesce(sum(amount), 0) || ' ' ||
    md5(coalesce(string_agg(transaction_id || ':' || output_index, ',' ORDER BY transaction_id, output_index), '')) FROM utxos;
SQL
}
backup_hashes() { (cd "$WS" && find . -name '*.wallet' -type f | sort | xargs sha256sum); }
pg_ready() { PGCONNECT_TIMEOUT=3 psql "$QASPA_DATABASE_URL" -tAc 'SELECT 1' >/dev/null 2>&1; }

cleanup() {
    local status=$? h f
    for h in "$COPY" "$QASPA_HOME"; do
        [ -d "$h/run" ] || continue
        for f in "$h"/run/*.pid; do [ -f "$f" ] && kill -TERM -- "-$(cat "$f")" 2>/dev/null; done
    done
    sleep 2
    for h in "$QASPA_HOME" "$COPY"; do
        mkdir -p "$ev/logs/$(basename "$h")"
        for f in "$h"/logs/*; do  # service logs only; never services.env; URLs redacted
            [ -f "$f" ] && sed -E 's#://[^/@ ]*@#://<credentials>@#g' "$f" >"$ev/logs/$(basename "$h")/$(basename "$f")"
        done
    done
    [ -f "$WS/transcripts.log" ] && cp "$WS/transcripts.log" "$ev/wallet-transcripts.log"
    [ -f "$WS/demo.json" ] && cp "$WS/demo.json" "$ev/wallet-demo.json"
    rm -rf "$WS"
    [ $status = 0 ] || echo "== PILOT REHEARSAL FAILED (exit $status)"
}
trap cleanup EXIT

echo "== install from the verified bundle (RUNBOOK.md, literally)"
python3 -c 'import json, sys; sys.exit(0 if json.load(open(sys.argv[1])).get("wallet_pq") is True else
    "the kaspa-cli of this bundle has no pq wallet; the pilot rehearsal needs it")' "$here/../../release-manifest.json"
step prerequisites
step fetch
step verify
cmp "$0" "$QASPA_HOME/bundle/services/release-bundle/pilot_rehearse.sh"  # this harness is the verified copy
step install
step configure
sed 's/^PILOT_INSTANCE=.*/PILOT_INSTANCE=pilot-ci/' "$QASPA_HOME/bundle/services/release-bundle/pilot.env.example" \
    >"$QASPA_HOME/pilot.env"
P configure
phase installed

echo "== node binaries outside the bundle (PILOT.md node-bin, literally); the harness runs them as binary_dir"
step node-bin "$here/PILOT.md"
(cd "$NODE_BIN" && sha256sum --strict -c SHA256SUMS) | sed 's/^/   /'
test ! -w "$NODE_BIN" && test ! -w "$NODE_BIN/kaspad"
phase node-bin-placed

echo "== test harness (replaced by the C/N launcher): three nodes"
H nodes-start
H wait-synced 120
on_node_bin node1 node2 node3
phase nodes-started

services_up=0
payout=${MINER_PAYOUT_ADDRESS:?}   # warm-up only: a fresh chain has only an old Genesis, so no node is synced yet
echo "== warm-up mining to the fixture address (nodes become synced)"
mine_for 20
echo "== wallets (node direct, no services needed): owner (node 1) and Artem (node 2), backups recorded"
wallet keys
payout=$(sed -n 's/^PAYOUT=//p' "$ev/wallet.txt")
echo "== real PoW to the owner's covered payout ($(env_of "$QASPA_HOME"; echo "threads $PILOT_MINER_THREADS target-bps $PILOT_MINER_TARGET_BPS"))"
mine_for "${PILOT_MINE_SECONDS:-180}"   # also makes the nodes synced (recent sink): the indexer needs that
phase mined

echo "== pilot.sh start on an empty database"
P start
services_up=1
status_clean
phase services-started
MAIN_URL=$(env_of "$QASPA_HOME"; load_services_env; echo "$DATABASE_URL")
echo "== maturity, then owner -> Artem (p1) and Artem -> owner (p2) through different nodes"
wallet refuse-and-pay
confirm_mined p1
wallet pay-back
confirm_mined p2
phase paid

echo "== ordinary stop/start keeps cursor, rows and balances"
fingerprint "$MAIN_URL" | tee "$ev/fingerprint-before.txt" | sed 's/^/   /'
wallet snapshot "$ev/balances-before.json"
P stop
(env_of "$QASPA_HOME"; for s in indexer api socket explorer; do
     if [ -f "$RUN/$s.pid" ] && kill -0 "$(cat "$RUN/$s.pid")" 2>/dev/null; then echo "$s still runs" >&2; exit 1; fi
 done)
# a full start/stop cycle leaves the installed bundle exactly its release: no file appeared in it (upgrade plan 3.1)
(env_of "$QASPA_HOME"; verify_installed) | sed 's/^/   /'
P start
D ok after-start   # every check of a started pilot passes (services.db_disk and services.miners not_applicable)
fingerprint "$MAIN_URL" | diff "$ev/fingerprint-before.txt" -
wallet snapshot "$ev/balances-after-stop-start.json"
diff "$ev/balances-before.json" "$ev/balances-after-stop-start.json"
echo "   PRESERVED across stop/start: $(head -1 "$ev/fingerprint-before.txt")"
phase stop-start-preserved

echo "== simulated host restart: SIGKILL every node and service, restart PostgreSQL, start again"
H kill-all
D fail everything-killed   # nodes and Services gone: services.processes and services.nodes fail
if [ -n "${PG_CONTAINER:-}" ]; then
    docker restart "$PG_CONTAINER" >/dev/null
    echo "   PostgreSQL container restarted"
fi
(. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"; wait_until 120 PostgreSQL pg_ready)
H nodes-start
H wait-synced 300
on_node_bin node1 node2 node3
P start
status_clean
D ok after-host-restart
fingerprint "$MAIN_URL" | diff "$ev/fingerprint-before.txt" -
wallet snapshot "$ev/balances-after-host-restart.json"
diff "$ev/balances-before.json" "$ev/balances-after-host-restart.json"
echo "   PRESERVED across the simulated host restart"
phase host-restart-preserved

echo "== owner restores her wallet from the offline backup into a clean profile; another real payment (p3)"
mine_for 20   # a recent sink again: nodes relay transactions only while nearly synced (sink < ~10 min old)
wallet restore-and-pay
confirm_mined p3
phase restored-and-paid

echo "== compatible bundle update (PILOT.md update, literally) with the nodes running"
H miner-start "$payout"
sleep 5
on_node_bin miner
status_clean   # nodes and the miner run, none of them from the bundle
settle
fingerprint "$MAIN_URL" >"$ev/fingerprint-before-update.txt"
node_ids >"$ev/nodes-before-update.txt"
test "$(wc -l <"$ev/nodes-before-update.txt")" = 3
# A' = a fresh verified extraction of this job's own build (same commit and seal): a compatible update by definition
NEW_BUNDLE_TAR=${QASPA_BUNDLE_TAR:?} NEW_SEAL=$QASPA_EXPECT_SEAL NEW_COMMIT=$QASPA_EXPECT_COMMIT step update "$here/PILOT.md"
test "$(ls -d "$QASPA_HOME"/bundle.prev-*/ | wc -l)" = 1 && test ! -e "$QASPA_HOME/bundle.next"
# bundle.installed names the new release; the previous one's record went with its bundle
grep -qx "seal=$QASPA_EXPECT_SEAL" "$QASPA_HOME/bundle.installed"
test "$(ls "$QASPA_HOME"/bundle.prev-*.installed | wc -l)" = 1
(env_of "$QASPA_HOME"; verify_installed) | sed 's/^/   /'
node_ids | diff "$ev/nodes-before-update.txt" -
on_node_bin node1 node2 node3
wait_sink "$QASPA_HOME"
fingerprint "$MAIN_URL" | diff "$ev/fingerprint-before-update.txt" -
status_clean
echo "   UPDATED with the nodes running: the same node processes ($(cut -d' ' -f1,2 "$ev/nodes-before-update.txt" | tr '\n' ' '))," \
    "the same cursor and rows: $(head -1 "$ev/fingerprint-before-update.txt")"
phase update-nodes-kept

echo "== reset, on a copy of the instance (same nodes; a restored copy of the service database)"
settle
fingerprint "$MAIN_URL" >"$ev/fingerprint-final.txt"
wallet snapshot "$ev/balances-final.json"
backup_hashes >"$ev/wallet-backups.sha256"
sed 's/^/   /' "$ev/wallet-backups.sha256"
P stop
copy_url=${MAIN_URL%/*}/qaspa_pilot_copy
(. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"; pg_tools_match "$MAIN_URL")
psql "$MAIN_URL" -v ON_ERROR_STOP=1 -qc 'CREATE DATABASE qaspa_pilot_copy'
pg_dump --format=custom "$MAIN_URL" | pg_restore --exit-on-error --no-owner --dbname="$copy_url"
mkdir -p "$COPY/run" "$COPY/logs" "$COPY/backups"
for d in bundle venv-indexer venv-socket explorer; do ln -s "$QASPA_HOME/$d" "$COPY/$d"; done
(umask 077; sed -e "s|^DATABASE_URL=.*|DATABASE_URL=$copy_url|" -e "s|^SQL_URI=.*|SQL_URI=$copy_url|" \
    "$QASPA_HOME/services.env" >"$COPY/services.env")
sed -e "s|\$QASPA_HOME|$QASPA_HOME|g" -e 's/^PILOT_INSTANCE=.*/PILOT_INSTANCE=pilot-ci-copy/' \
    -e "s|^PILOT_LOGS=.*|PILOT_LOGS=$COPY/logs|" "$QASPA_HOME/pilot.env" >"$COPY/pilot.env"
export HOME_OF=$COPY
P start
fingerprint "$copy_url" | diff "$ev/fingerprint-final.txt" -
echo "   the copy resumed from its restored cursor"
refused() { # expected-message, then pilot.sh reset arguments; typed confirmation on stdin
    local expect=$1 out; shift
    if out=$(QASPA_HOME=$COPY bash "$QASPA_HOME/bundle/services/release-bundle/pilot.sh" reset "$@" 2>&1); then
        echo "$out"; echo "reset was not refused: $*" >&2; return 1
    fi
    grep -qF "$expect" <<<"$out" || { echo "$out"; return 1; }
    echo "   REFUSED as expected: $expect"
}
refused 'reset refuses while services run' pilot-ci-copy <<<pilot-ci-copy
P stop
refused 'confirmation did not match' pilot-ci-copy <<<pilot-ci
refused 'usage: pilot.sh reset pilot-ci-copy' pilot-ci <<<pilot-ci
fingerprint "$copy_url" | diff "$ev/fingerprint-final.txt" -
echo "   refused resets changed nothing"
echo "== a reset waiting for its confirmation holds the lifecycle lock: a concurrent start of the copy is refused"
mkfifo "$WS/confirm"
QASPA_HOME=$COPY bash "$QASPA_HOME/bundle/services/release-bundle/pilot.sh" reset pilot-ci-copy \
    <"$WS/confirm" >"$ev/reset-held.txt" 2>&1 &
held=$!
exec 8>"$WS/confirm"
(. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"
 wait_until 60 "the reset prompt" grep -q 'Type the instance name' "$ev/reset-held.txt")
if out=$(QASPA_HOME=$COPY bash "$QASPA_HOME/bundle/services/release-bundle/pilot.sh" start 2>&1); then
    echo "$out"; echo "start ran during a reset" >&2; exit 1
fi
grep -qF 'another pilot.sh configure/start/stop/reset of pilot-ci-copy is running; nothing changed' <<<"$out" \
    || { echo "$out"; exit 1; }
echo pilot-ci >&8
exec 8>&-
if wait "$held"; then echo "the held reset was not refused" >&2; exit 1; fi
grep -qF 'confirmation did not match' "$ev/reset-held.txt"
(env_of "$COPY"; for s in indexer api socket explorer; do [ "$(service_state "$s")" = stopped ]; done)
fingerprint "$copy_url" | diff "$ev/fingerprint-final.txt" -
echo "   REFUSED: start during a reset; the reset then refused its wrong confirmation; nothing changed"
echo "== a failing reset DDL rolls back (CREATE SCHEMA refused by an event trigger on the disposable copy)"
psql "$copy_url" -v ON_ERROR_STOP=1 -q <<'SQL'
CREATE SCHEMA rehearsal_hooks;
CREATE FUNCTION rehearsal_hooks.refuse_create_schema() RETURNS event_trigger LANGUAGE plpgsql
    AS $$ BEGIN RAISE EXCEPTION 'rehearsal: CREATE SCHEMA refused'; END $$;
CREATE EVENT TRIGGER rehearsal_refuse_create_schema ON ddl_command_start WHEN TAG IN ('CREATE SCHEMA')
    EXECUTE FUNCTION rehearsal_hooks.refuse_create_schema();
SQL
refused 'the reset DDL failed and was rolled back' pilot-ci-copy <<<pilot-ci-copy
test "$(psql "$copy_url" -tAc "SELECT to_regclass('public.vars') IS NOT NULL")" = t
fingerprint "$copy_url" | diff "$ev/fingerprint-final.txt" -
psql "$copy_url" -v ON_ERROR_STOP=1 -q -c 'DROP EVENT TRIGGER rehearsal_refuse_create_schema' \
    -c 'DROP SCHEMA rehearsal_hooks CASCADE'
# the failed attempt's dump and diagnostics (with services.env: not evidence), kept apart from the real reset's
mkdir -p "$COPY/failed-reset"
mv "$COPY"/backups/qaspa-pilot-ci-copy-pre-reset-*.dump "$COPY"/reset-pilot-ci-copy-* "$COPY/failed-reset/"
echo "   ROLLED BACK: the schema, cursor and rows of the copy are intact after the failed DROP+CREATE"
QASPA_HOME=$COPY bash "$QASPA_HOME/bundle/services/release-bundle/pilot.sh" reset pilot-ci-copy <<<pilot-ci-copy \
    2>&1 | tee "$ev/reset.txt" | sed 's/^/   /'
grep -q '^RESET=DONE pilot-ci-copy' "$ev/reset.txt"
dump=$(ls "$COPY"/backups/qaspa-pilot-ci-copy-pre-reset-*.dump)
pg_restore --list "$dump" >"$ev/reset-dump.list"
grep -q 'TABLE DATA public vars' "$ev/reset-dump.list"
keep=$(ls -d "$COPY"/reset-pilot-ci-copy-*)
test -s "$keep/logs/indexer.log" && test -s "$keep/vars.txt" && test -s "$keep/nodes.txt"
test "$(psql "$copy_url" -tAc "SELECT to_regclass('public.vars') IS NULL")" = t
fingerprint "$MAIN_URL" | diff "$ev/fingerprint-final.txt" -
backup_hashes | diff "$ev/wallet-backups.sha256" -
echo "   reset: pre-reset dump $(basename "$dump"), diagnostics $(basename "$keep"); copy database empty;" \
    "the live instance and every wallet backup unchanged"
t0=$(date +%s)
P start
reindex_seconds=$(($(date +%s) - t0))
wait_sink "$COPY"
fingerprint "$copy_url" | diff "$ev/fingerprint-final.txt" -
(env_of "$COPY"; python3 - "$ev/balances-final.json" "$API_URL" <<'PY2'
import json, sys, urllib.request
final, api = json.load(open(sys.argv[1])), sys.argv[2]
for wallet, snap in sorted(final.items()):
    for address, balance in sorted(snap["rest_balances"].items()):
        with urllib.request.urlopen(f"{api}/addresses/{address}/balance") as r:
            now = json.load(r)["balance"]
        assert now == balance, (wallet, address, balance, now)
    print(f"   {wallet}: REST balances of {len(snap['rest_balances'])} addresses from the re-indexed copy are unchanged")
PY2
)
backup_hashes | diff "$ev/wallet-backups.sha256" -
echo "   RE-INDEXED from Genesis in ${reindex_seconds}s to the same cursor, rows and balances"
P stop
unset HOME_OF
phase reset-on-copy

echo "== the live instance again"
P start
(env_of "$QASPA_HOME"; curl -fsS "$API_URL/ready") >"$ev/ready.json"
P logs indexer 5
step verify   # the bundle is unchanged after the whole run
phase done

python3 - "$ev" "$reindex_seconds" <<'PY' | tee "$ev/pilot-measurements.json"
import json, os, sys
ev, reindex = sys.argv[1], int(sys.argv[2])
rows = [l.split("\t") for l in open(f"{ev}/cadence.tsv") if l.strip()]
seconds = sum(float(r[0]) for r in rows)
blocks = sum(int(r[2]) - int(r[1]) for r in rows)
env = dict(l.strip().split("=", 1) for l in open(os.path.join(os.environ["QASPA_HOME"], "pilot.env"))
           if "=" in l and not l.startswith("#"))
ready = json.load(open(f"{ev}/ready.json"))
c = ready["coverage"]
print(json.dumps({
    "source_commit": os.environ.get("QASPA_EXPECT_COMMIT"), "seal_sha256": os.environ.get("QASPA_EXPECT_SEAL"),
    "miner": {"threads": env["PILOT_MINER_THREADS"], "target_bps": env["PILOT_MINER_TARGET_BPS"],
              "windows": len(rows), "seconds": round(seconds, 1), "blocks": blocks,
              "blocks_per_minute": round(blocks / seconds * 60, 1),
              "note": "node 1 block count delta over the miner's running time (start to SIGTERM); one solo miner"},
    "history_coverage": {k: c.get(k) for k in ("history_from_genesis", "history_start_hash", "network_name",
                                               "cursor", "cursor_daa_score", "node_virtual_daa_score", "views",
                                               "history_capabilities")},
    "ready": ready["status"], "reset_reindex_seconds": reindex,
    "runner_cpus": os.cpu_count(),
}, indent=2))
PY
echo "== PILOT REHEARSAL PASS"

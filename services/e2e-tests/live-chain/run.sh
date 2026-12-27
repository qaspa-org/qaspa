#!/usr/bin/env bash
# LIVE_PROFILE=pq-testnet-3 selects private qualification. The default is pq-devnet-1.
# Real-chain service check: a fresh PQ node mined with real PoW -> `api migrate` -> indexer -> compare
# PostgreSQL with the node at a paused checkpoint, then restart the indexer and compare again.
#
# Required:
#   KASPAD_BIN, MINER_BIN     built `kaspad` and `miner-agent` binaries
#   DATABASE_URL              disposable PostgreSQL database; its name must end in _test (it is wiped)
#   PYTHON                    python with services/indexer/requirements.txt and pytest installed (probes and oracle)
#   INDEXER_BIN               built Rust indexer (cargo build --release --locked -p simply-kaspa-indexer in
#                             services/indexer/rust): the only indexer writer (the Python writer is deleted,
#                             I6.5); the Python code under services/indexer is read-only probes.
# On Linux LIVE_NATIVE_SOCKET_BIN=/absolute/path/to/socket-venv/bin/gunicorn runs the same loopback Socket.IO
# worker without Docker (services/socket/requirements.txt with --require-hashes). PostgreSQL may be host-local.
# Optional: MINE_SECONDS (default 40), RPC_PORT (default 26610), API_PORT (default 28080),
#           PAYOUT_ADDRESS (default: corpus r1 key 0 address)
#           PQ_PAY_BIN: built `pq_pay` example (cargo build --release -p kaspa-testing-integration --example pq_pay):
#                       money phase, real PQ payment with change and a spend of the received output, signed by the
#                       Core signer with public corpus test seeds (keys 0 -> 1 -> 2); needs the default PAYOUT_ADDRESS
#           LIVE_H4_ARTIFACT: verified wallet-h4 artifact root (resume a COPY, use receipt-specific checks).
#           RUN_BROWSER=1: also run the explorer in Chromium (needs Docker or LIVE_NATIVE_SOCKET_BIN for the socket server, npm deps and
#                          `npx playwright install chromium` in services/explorer, or PW_CHANNEL=chrome); then the
#                          node restart also checks Socket.IO, and one open explorer page goes through a node, an API
#                          and a socket server restart (LIVE_OUTAGE_SHOTS_DIR: keep its screenshots there)
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
services=$(cd "$here/../.." && pwd)
repo=$(cd "$services/.." && pwd)
# LIVE_SCENARIO=integrated: the three-node wallet-CLI scenario with recovery (G7.5/G8); see integrated.sh for its inputs
if [[ "${LIVE_SCENARIO:-}" == integrated ]]; then exec "$here/integrated.sh"; fi
: "${KASPAD_BIN:?}" "${MINER_BIN:?}" "${DATABASE_URL:?}" "${PYTHON:?}"
[[ -n "${INDEXER_BIN:-}" && -x "$INDEXER_BIN" ]] || { echo "INDEXER_BIN must name the built Rust indexer executable" \
    "(services/indexer/rust, simply-kaspa-indexer); the Python writer is retired from this harness" >&2; exit 2; }
MINE_SECONDS=${MINE_SECONDS:-40}
RPC_PORT=${RPC_PORT:-26610}
P2P_PORT=$((RPC_PORT + 1))
API_PORT=${API_PORT:-28080}
# shellcheck source=profile.sh
source "$here/profile.sh"
MINING_THREADS=2
if [[ "$LIVE_PROFILE" == pq-testnet-3 ]]; then
    # One miner uses four workers. The simultaneous busy/outage pair still uses two each.
    # 600k trials / (4 x 160k trials/s) + 100ms pacing is ~1s/block before RPC overhead.
    # Keep the original samples and load checks, then wait for actual consensus progress.
    MINING_THREADS=4
    FUND_DEADLINE=3600
    ACCEPT_DEADLINE=180
    BRANCH_DEADLINE=360
    REORG_MARGIN=40
    echo "== Testnet3 PoW: threads=$MINING_THREADS target-bps=$MINER_BPS initial=${MINE_SECONDS}s"
    if [[ -z "${LIVE_H4_ARTIFACT:-}" && -n "${PQ_PAY_BIN:-}" ]]; then
        echo "== additional waits (s): fund=$FUND_DEADLINE accept=$ACCEPT_DEADLINE branch=$BRANCH_DEADLINE margin-daa=$REORG_MARGIN"
    fi
fi
# public test vector, not a wallet: testing/fixtures/pq_payment_v1.json keys[0].address
PAYOUT_ADDRESS=${PAYOUT_ADDRESS:-$(python3 -c "import json;print(json.load(open('$PAYMENT_CORPUS'))['keys'][0]['address'])")}

# the query string is dropped first and every step uses the same URL, so the name checked is the database wiped
DATABASE_URL=${DATABASE_URL%%\?*}
[[ "$DATABASE_URL" =~ ^postgres(ql)?://[^/]+/[A-Za-z0-9_]+_test$ ]] \
    || { echo "DATABASE_URL must be postgresql://host/<name>_test without a query string" >&2; exit 2; }
export DATABASE_URL

work=$(mktemp -d)
pids=()
h4_receipt=""
node_bin="$KASPAD_BIN"
# spawn, stop_pids: every started process leads its own process group; cleanup signals only those groups
# shellcheck source=procs.sh
source "$here/procs.sh"
socket_container=""
SOCKET_PORT=$((API_PORT + 2))
cleanup() {
    local status=$?
    set +e   # best effort: a failed docker rm must not skip the rest of the cleanup or lose the exit status
    [ -n "$socket_container" ] && docker rm -f "$socket_container" >/dev/null 2>&1
    [ ${#pids[@]} -gt 0 ] && stop_pids "${pids[@]}"
    rm -rf "$work"
    exit "$status"
}
trap cleanup EXIT

# shellcheck source=browser.sh
source "$here/browser.sh"

wait_for() { # timeout_seconds description command...
    local t=$1 d=$2; shift 2
    for _ in $(seq 1 "$t"); do "$@" >/dev/null 2>&1 && return 0; sleep 1; done
    echo "timeout waiting for $d" >&2; return 1
}

if [[ -n "${LIVE_H4_ARTIFACT:-}" ]]; then
    if [[ "$LIVE_PROFILE" == pq-testnet-3 ]]; then
        export SOURCE_SHA=${SOURCE_SHA:-$(git -C "$repo" rev-parse HEAD)}
    fi
    artifact="$(cd "$LIVE_H4_ARTIFACT" && pwd)"
    if [[ "$LIVE_PROFILE" == pq-testnet-3 ]]; then
        python3 -B "$here/verify_qualification.py" h4 "$artifact"
    fi
    # Require the Wallet-owned closed snapshot and original producer metadata, not a corpus rehearsal.
    (cd "$artifact" && shasum -a 256 -c h4-artifact.sha256 >/dev/null)
    h4_receipt="$artifact/h4-receipt.json"
    PAYOUT_ADDRESS=$("$PYTHON" - "$h4_receipt" <<'PY'
import hashlib, json, os, sys
from pathlib import Path
if not __debug__: raise SystemExit("H5 requires enabled assertions")
receipt=json.load(open(sys.argv[1]))
assert receipt["label"] == "H4", "stand-in is not H5"
h3=receipt["h3_receipt"]
assert h3["identity"]["genesis"] == os.environ["EXPECTED_GENESIS_HASH"]
assert h3["identity"]["chain_id"] == os.environ["EXPECTED_CHAIN_ID"]
assert h3["maturity"]["coinbase_maturity_daa"] == int(os.environ["COINBASE_MATURITY"])
assert h3["payout_address"].startswith(os.environ["ADDRESS_HRP"]+"1")
original = Path(sys.argv[1]).with_name("h3-receipt.original.json").read_bytes()
assert hashlib.sha256(original).hexdigest() == h3["source"]["h3_receipt_sha256"]
if os.environ["LIVE_PROFILE"] == "pq-testnet-3":
    assert receipt["wallet_commit"] == h3["source"]["mining_commit"] == os.environ["SOURCE_SHA"]
print(h3["payout_address"])
PY
    )
    if [[ "$LIVE_PROFILE" == pq-testnet-3 ]]; then
        cmp "$KASPAD_BIN" "$artifact/kaspad"
    fi
    cp -a "$artifact/appdir" "$work/node"
    cp "$artifact/kaspad" "$work/kaspad"
    chmod +x "$work/kaspad"
    node_bin="$work/kaspad"
    echo "== H5: resume a copy of the Wallet-retained H3/H4 node"
fi

echo "== node: $LIVE_PROFILE, rpc 127.0.0.1:$RPC_PORT, appdir $work/node"
start_node() { # (re)starts the node on its own appdir
    spawn "$node_bin" "$NODE_FLAG" --utxoindex --enable-unsynced-mining --nologfiles --disable-upnp --nodnsseed \
        --appdir="$work/node" --rpclisten=127.0.0.1:$RPC_PORT --listen=127.0.0.1:$P2P_PORT \
        >>"$work/node.log" 2>&1
    node_pid=$!
    pids+=($node_pid)
    wait_for 60 "node rpc" bash -c "exec 3<>/dev/tcp/127.0.0.1/$RPC_PORT"
}
start_node
if [[ "$LIVE_PROFILE" == pq-testnet-3 ]]; then
    # Testnet readiness requires a connected peer. Keep it in the same process ownership boundary.
    spawn "$node_bin" "$NODE_FLAG" --nologfiles --disable-upnp --nodnsseed --appdir="$work/companion" \
        --rpclisten="127.0.0.1:$((RPC_PORT + 2))" --listen="127.0.0.1:$((P2P_PORT + 2))" \
        --connect="127.0.0.1:$P2P_PORT" >>"$work/companion.log" 2>&1
    pids+=($!)
fi

echo "== mining ${MINE_SECONDS}s to $PAYOUT_ADDRESS"
spawn "$MINER_BIN" --node-url "grpc://127.0.0.1:$RPC_PORT" --payout-address "$PAYOUT_ADDRESS" --threads "$MINING_THREADS" \
    --target-bps "$MINER_BPS" --stats-port 0 >"$work/miner.log" 2>&1
miner=$!
pids+=($miner)
sleep "$MINE_SECONDS"
kill "$miner"; reap "$miner"
echo "   miner stopped: $(grep -ci 'block found\|found block\|submitted' "$work/miner.log" || true) block log lines"

echo "== schema: wipe the disposable database, then api migrate"
(cd "$services/indexer" && SQL_URI="$DATABASE_URL" "$PYTHON" -c \
    "from dbsession import engine; from sqlalchemy import text
with engine.begin() as c: c.execute(text('DROP SCHEMA public CASCADE; CREATE SCHEMA public'))")
(cd "$services/api" && MIGRATIONS_DIR=db/migrations go run ./cmd/api migrate) >"$work/migrate.log" 2>&1 \
    || { cat "$work/migrate.log"; exit 1; }

indexer_env=(env KASPAD_HOST_1="127.0.0.1:$RPC_PORT" SQL_URI="$DATABASE_URL" ENABLE_STEALTH_INDEXING=false
    ADDRESS_PROFILE=$LIVE_PROFILE EXPECTED_GENESIS_HASH=$EXPECTED_GENESIS_HASH)
# the writer under test (see INDEXER_BIN above); it requires ADDRESS_PROFILE
indexer_cmd=("$INDEXER_BIN" --log-no-color)
# its operator markers (services/indexer/rust/indexer/src/markers.rs READY, STOPPED), matched as whole fixed strings
ready_marker='Indexer writer ready: chain identity verified, indexing started.'
stopped_marker='Indexer writer stopped cleanly.'
echo "== indexer writer: ${indexer_cmd[*]}"
run_indexer_until_caught_up() { # stop signal: TERM (graceful, must exit in 30s) or KILL (crash)
    local stop=$1 log_start
    log_start=$(($( { wc -c <"$work/indexer.log"; } 2>/dev/null || echo 0) + 1)) # this run's part of the appended log
    spawn in_dir "$services/indexer" "${indexer_env[@]}" "${indexer_cmd[@]}" >>"$work/indexer.log" 2>&1
    local p=$!
    pids+=($p)
    (cd "$services/indexer" && "${indexer_env[@]}" INDEXER_LIVE_RPC="127.0.0.1:$RPC_PORT" \
        "$PYTHON" -c "from tests import live_check; live_check.wait_caught_up(timeout=300)") \
        || { tail -40 "$work/indexer.log"; exit 1; }
    # An existing cursor can already equal the sink before the replacement process has installed signal handlers.
    # Require a fresh startup marker from this process, not a previous run's log or DB state.
    for _ in $(seq 60); do
        tail -c +"$log_start" "$work/indexer.log" | grep -qF "$ready_marker" && break
        kill -0 "$p" 2>/dev/null || { tail -40 "$work/indexer.log"; exit 1; }
        sleep 1
    done
    tail -c +"$log_start" "$work/indexer.log" | grep -qF "$ready_marker" || { tail -40 "$work/indexer.log"; exit 1; }
    kill -"$stop" "$p"
    if [[ $stop == TERM ]]; then
        wait_for 30 "graceful indexer exit" bash -c "! kill -0 $p"
        tail -c +"$log_start" "$work/indexer.log" | grep -qF "$stopped_marker" \
            || { echo "no graceful shutdown" >&2; exit 1; }
    fi
    reap "$p"
}

echo "== indexer: clean backfill, then graceful stop"
run_indexer_until_caught_up TERM
if [[ -z "$h4_receipt" ]]; then
    (cd "$services/indexer" && "${indexer_env[@]}" INDEXER_LIVE_RPC="127.0.0.1:$RPC_PORT" PAYOUT_ADDRESS="$PAYOUT_ADDRESS" \
        LIVE_SNAPSHOT="$work/first.json" "$PYTHON" -m pytest -q -rs -s tests/test_live_node.py)
fi

echo "== api: /ready, balance, UTXOs, transaction, wrong configured genesis and wrong live node"
# The wrong-node API must use the correct indexed DB and expected genesis, but a separate real simnet node.
wrong_rpc=$((RPC_PORT + 20))
spawn "$KASPAD_BIN" --simnet --utxoindex --enable-unsynced-mining --nologfiles --disable-upnp --nodnsseed \
    --appdir="$work/wrong-node" --rpclisten=127.0.0.1:$wrong_rpc --listen=127.0.0.1:$((wrong_rpc + 1)) \
    >"$work/wrong-node.log" 2>&1
wrong_node=$!
pids+=($wrong_node)
wait_for 60 "wrong node rpc" bash -c "exec 3<>/dev/tcp/127.0.0.1/$wrong_rpc"
(cd "$services/indexer" && INDEXER_LIVE_RPC="127.0.0.1:$wrong_rpc" "$PYTHON" -c '
from tests.live_check import rpc
d = rpc("getBlockDagInfoRequest")["getBlockDagInfoResponse"]
assert not d.get("error") and "simnet" in d["networkName"], d
')
(cd "$services/api" && go build -o "$work/api" ./cmd/api)
api_env=(env DATABASE_URL="$DATABASE_URL" HOST=127.0.0.1 KASPAD_ENABLED=true KASPAD_RPC_ADDRESS="127.0.0.1:$RPC_PORT"
    RATE_LIMIT_ENABLED=false LOG_LEVEL=warn ADDRESS_PROFILE=$LIVE_PROFILE)
start_api() { # the API under test, on API_PORT; its log is appended across restarts
    spawn "${api_env[@]}" PORT=$API_PORT EXPECTED_GENESIS_HASH=$EXPECTED_GENESIS_HASH "$work/api" >>"$work/api.log" 2>&1
    api_pid=$!
    pids+=($api_pid)
}
start_api
# A named compact profile must refuse a contradictory trusted genesis before
# opening a listener. Keep the generic wrong-chain /ready and browser fixture
# separately: it has no asserted compact address profile.
profile_status=0
timeout 10 "${api_env[@]}" PORT=$((API_PORT + 1)) EXPECTED_GENESIS_HASH=$(printf '0%.0s' {1..64}) \
    "$work/api" >"$work/api-wrong-profile.log" 2>&1 || profile_status=$?
[[ "$profile_status" -eq 1 ]] || { cat "$work/api-wrong-profile.log"; echo "wrong profile tuple did not refuse startup"; exit 1; }
grep -Fq 'requires its exact EXPECTED_GENESIS_HASH' "$work/api-wrong-profile.log"
echo "PQ_API_PROFILE_GENESIS_REFUSAL=PASS"
spawn "${api_env[@]}" ADDRESS_PROFILE= PORT=$((API_PORT + 1)) EXPECTED_GENESIS_HASH=$(printf '0%.0s' {1..64}) \
    "$work/api" >"$work/api-wrong.log" 2>&1
pids+=($!)
wait_for 30 "api" curl -fsS "http://127.0.0.1:$API_PORT/ping"
wait_for 30 "wrong-chain api" curl -fsS "http://127.0.0.1:$((API_PORT + 1))/ping"
spawn "${api_env[@]}" PORT=$((API_PORT + 3)) EXPECTED_GENESIS_HASH=$EXPECTED_GENESIS_HASH \
    KASPAD_RPC_ADDRESS="127.0.0.1:$wrong_rpc" "$work/api" >"$work/api-wrong-node.log" 2>&1
wrong_api=$!
pids+=($wrong_api)
wait_for 30 "wrong-node api" curl -fsS "http://127.0.0.1:$((API_PORT + 3))/ping"
api_tests=(tests/test_live_api.py)
if [[ -n "$h4_receipt" ]]; then
    # Reward-only history assumptions do not apply to a chain with actual spent wallet outputs.
    api_tests+=(-k 'ready_reports_expected_chain or wrong_chain_instance or connected_to_other_node')
fi
(cd "$services/indexer" && "${indexer_env[@]}" PAYOUT_ADDRESS="$PAYOUT_ADDRESS" INDEXER_LIVE_RPC="127.0.0.1:$RPC_PORT" LIVE_API_URL="http://127.0.0.1:$API_PORT" \
    LIVE_WRONG_CHAIN_API_URL="http://127.0.0.1:$((API_PORT + 1))" \
    LIVE_WRONG_NODE_API_URL="http://127.0.0.1:$((API_PORT + 3))" "$PYTHON" -m pytest -q -rs "${api_tests[@]}") \
    || { tail -20 "$work/api.log"; tail -20 "$work/api-wrong-node.log"; exit 1; }
echo "== maintained Explorer info contract against the same real API"
(cd "$services/e2e-tests/explorer" && API_URL="http://127.0.0.1:$API_PORT" "$PYTHON" -m pytest -q -rs \
    tests/test_info.py \
    tests/test_api_endpoints.py::test_blockdag_info \
    tests/test_api_endpoints.py::test_coin_supply \
    tests/test_api_endpoints.py::test_halving \
    --junitxml="$work/explorer-info-contract.xml") | tee "$work/explorer-info-contract.log"
"$PYTHON" - "$work/explorer-info-contract.xml" <<'PY_INFO_CONTRACT'
import sys
import xml.etree.ElementTree as ET
root = ET.parse(sys.argv[1]).getroot()
suites = [root] if root.tag == "testsuite" else list(root.iter("testsuite"))
assert sum(int(s.get("tests", 0)) for s in suites) == 21
assert all(int(s.get(key, 0)) == 0 for s in suites for key in ("errors", "failures", "skipped"))
PY_INFO_CONTRACT
kill "$wrong_api" "$wrong_node"; reap "$wrong_api" "$wrong_node"

h5_check() {
    (cd "$services/indexer" && "${indexer_env[@]}" INDEXER_LIVE_RPC="127.0.0.1:$RPC_PORT" \
        PAYOUT_ADDRESS="$PAYOUT_ADDRESS" LIVE_API_URL="http://127.0.0.1:$API_PORT" \
        LIVE_H4_RECEIPT="$h4_receipt" "$PYTHON" -m pytest -q -rs -s tests/test_live_h4.py) | tee "$work/h5-check.log"
    grep -E '1 passed' "$work/h5-check.log"
}
if [[ -n "$h4_receipt" ]]; then
    h5_check
fi

echo "== indexer: restart over the same database, then crash (SIGKILL), restart again"
run_indexer_until_caught_up KILL
run_indexer_until_caught_up TERM
if [[ -n "$h4_receipt" ]]; then
    h5_check
else
    (cd "$services/indexer" && "${indexer_env[@]}" INDEXER_LIVE_RPC="127.0.0.1:$RPC_PORT" PAYOUT_ADDRESS="$PAYOUT_ADDRESS" \
        LIVE_SNAPSHOT="$work/first.json" LIVE_EXPECT_SAME=1 "$PYTHON" -m pytest -q -rs -s tests/test_live_node.py)
fi

db_fingerprint() { # cursor and row counts: a refused source must not change them
    (cd "$services/indexer" && SQL_URI="$DATABASE_URL" "$PYTHON" -c "
from sqlalchemy import text
from dbsession import engine
with engine.connect() as c:
    print([c.execute(text(q)).scalar() for q in ('select value from vars where key = \'vspc_last_start_hash\'',
          'select count(*) from blocks', 'select count(*) from transactions', 'select count(*) from utxos')])")
}
db_state() { # db_fingerprint plus every stored identity/coverage/cursor variable, byte for byte
    db_fingerprint
    (cd "$services/indexer" && SQL_URI="$DATABASE_URL" "$PYTHON" -c "
import hashlib
from sqlalchemy import text
from dbsession import engine
with engine.connect() as c:
    rows = c.execute(text('select key, value from vars order by key')).all()
print(len(rows), hashlib.sha256(repr([tuple(r) for r in rows]).encode()).hexdigest())")
}

# The index is already bound to the trusted genesis. A different EXPECTED_GENESIS_HASH must be refused (by the writer's
# trusted profile, before it reads the index) before any node request or state mutation: nonzero exit,
# that exact refusal, no endpoint verification and an unchanged DB/cursor. Any other failure is not this refusal.
echo "== indexer: refuses a configured genesis that differs from the index's stored genesis"
wrong_genesis=$(printf '0%.0s' {1..64})
before=$(db_state)
status=0
(cd "$services/indexer" && exec "${indexer_env[@]}" EXPECTED_GENESIS_HASH=$wrong_genesis "${indexer_cmd[@]}") \
    >"$work/indexer-genesis.log" 2>&1 || status=$?
[ "$status" != 0 ] || { echo "indexer accepted a configured genesis other than the stored one" >&2; exit 1; }
# The Rust writer refuses this configuration before it reads the index: EXPECTED_GENESIS_HASH must be the genesis of
# the trusted ADDRESS_PROFILE (settings.rs). Its stored-binding refusal (vars.rs verify_expected_genesis) is covered
# by its PostgreSQL tests (startup.rs test_a_refused_start_mutates_nothing_before_the_binding_is_checked).
genesis_refusal="Refusing to start: EXPECTED_GENESIS_HASH $wrong_genesis is not the genesis of profile $LIVE_PROFILE ($EXPECTED_GENESIS_HASH)"
# the whole message ends an ERROR line (literal match: it contains parentheses)
awk -v m="ERROR] $genesis_refusal" 'substr($0, length($0) - length(m) + 1) == m { found = 1 } END { exit !found }' \
    "$work/indexer-genesis.log" \
    || { echo "expected exactly: $genesis_refusal" >&2; tail -20 "$work/indexer-genesis.log"; exit 1; }
if grep -F -e 'Node has the expected genesis' -e 'Refusing kaspad' -e 'Start hash:' -e "$ready_marker" "$work/indexer-genesis.log"; then
    echo "the refused configuration reached a node or the indexing loop" >&2; exit 1
fi
[ "$(db_state)" = "$before" ] || { echo "the refused configuration changed the index: $before" >&2; exit 1; }
# the actual node's genesis was verified when the index was bound (bootstrap on the real node)
grep -q "Node has the expected genesis $EXPECTED_GENESIS_HASH" "$work/indexer.log" \
    || { echo "real genesis was not checked" >&2; exit 1; }
echo "   refused (exit $status); DB and cursor unchanged"

# The stored identity names another network than every endpoint. No network name is configured, so the stored data
# cannot be refused at startup (unlike a stored genesis that differs from EXPECTED_GENESIS_HASH, above): each endpoint
# is refused as wrong_chain, named once in the log, nothing is indexed and /ready stays 503 while it lasts.
echo "== indexer: refuses the node once the stored identity names another network"
grep -q 'not on the indexed chain' "$work/indexer.log" && { echo "the real node was refused" >&2; exit 1; }
set_network() {
    (cd "$services/indexer" && SQL_URI="$DATABASE_URL" "$PYTHON" -c \
        "import sys; from helper import KeyValueStore; v = KeyValueStore.get('network_name'); KeyValueStore.set('network_name', sys.argv[1]); print(v)" "$1")
}
network=$(set_network kaspa-othernet)
before=$(db_fingerprint)
spawn in_dir "$services/indexer" "${indexer_env[@]}" "${indexer_cmd[@]}" >"$work/indexer-other.log" 2>&1
other=$!
pids+=($other)
wait_for 60 "refusal" grep -q "Refusing kaspad 127.0.0.1:$RPC_PORT: not on the indexed chain" "$work/indexer-other.log" \
    || { tail -20 "$work/indexer-other.log"; exit 1; }
[ "$(grep -c 'Refusing kaspad' "$work/indexer-other.log")" = 1 ] || { echo "refusal not logged exactly once" >&2; exit 1; }
not_ready() { [ "$(curl -s -o "$work/other-ready.json" -w '%{http_code}' "http://127.0.0.1:$API_PORT/ready")" = 503 ]; }
wait_for 30 "/ready 503 while every endpoint is refused" not_ready || { cat "$work/other-ready.json"; exit 1; }
# SIGTERM while no endpoint is usable ends the process (no indexing loop was entered)
kill -TERM "$other"
wait_for 15 "refused indexer exits on SIGTERM" bash -c "! kill -0 $other" || { tail -20 "$work/indexer-other.log"; exit 1; }
[ "$(db_fingerprint)" = "$before" ] || { echo "the refused node changed the index: $before" >&2; exit 1; }
kill -KILL "$other" 2>/dev/null || true; reap "$other"
set_network "$network" >/dev/null
echo "   refused; network_name restored to $network"

# Busy chain (the pilot's default pacing, target_bps 10, two miners) and a node restart under the running indexer and
# API. Regressions: /ready stayed not_ready (missing_accepting_block) while mining ran faster than ~0.4 bps, and a
# node stop ended the indexer (NoAvailableKaspadError) and left the API unverified until both were restarted.
# The reconnect must resume from the stored cursor: the re-fetched stored blocks are counted from the indexer's log
# and bounded by those at or after the cursor. With RUN_BROWSER=1 the Socket.IO server runs too: /ready 503 while the
# node is down, 200 again after it returns, and one subscribed client gets new-block events again without reconnecting.
if [[ -z "$h4_receipt" ]]; then
    BUSY_BPS=${BUSY_BPS:-10}
    echo "== busy chain: two miners at target-bps $BUSY_BPS; /ready while mining; node restart under indexer and API"
    busy_start=$(($(wc -c <"$work/indexer.log") + 1))
    spawn in_dir "$services/indexer" "${indexer_env[@]}" "${indexer_cmd[@]}" >>"$work/indexer.log" 2>&1
    busy_indexer=$!
    pids+=($busy_indexer)
    wait_for 120 "/ready before busy mining" curl -fsS "http://127.0.0.1:$API_PORT/ready" \
        || { curl -sS "http://127.0.0.1:$API_PORT/ready"; tail -20 "$work/indexer.log"; exit 1; }
    busy_miners=()
    start_busy_miners() {
        local i
        busy_miners=()
        for i in 1 2; do
            spawn "$MINER_BIN" --node-url "grpc://127.0.0.1:$RPC_PORT" --payout-address "$PAYOUT_ADDRESS" --threads 2 \
                --target-bps "$BUSY_BPS" --stats-port 0 >>"$work/miner.log" 2>&1
            busy_miners+=($!)
            pids+=($!)
        done
    }
    blocks_now() { (cd "$services/indexer" && "$PYTHON" -m tests.live_check dag "127.0.0.1:$RPC_PORT" | cut -d' ' -f1); }
    ready_watch() { # seconds label: sample /ready, append the summary to the evidence log, print it
        (cd "$services/indexer" && "$PYTHON" -m tests.live_check ready-watch "http://127.0.0.1:$API_PORT" "$1") \
            | sed "s/^/$2 /" | tee -a "$work/busy-ready.log"
    }
    busy_assert() { # summary-line min-ready: ready often enough while mining, never a missing accepting block
        "$PYTHON" - "$1" "$2" <<'PY'
import json, sys
label, _, raw = sys.argv[1].partition(" ")
s, need = json.loads(raw), int(sys.argv[2])
assert "missing_accepting_block" not in s["reasons"], (label, s)
assert s["ready"] >= need, (label, f"ready in {s['ready']} of {s['samples']} samples, need {need}", s)
print(f"   {label}: ready in {s['ready']}/{s['samples']} samples (first after {s['first_ready_s']}s); "
      f"not-ready checks {s['checks']}, reasons {s['reasons']}")
PY
    }
    # Socket.IO (Docker, as in the browser phase) with a subscribed client through the node restart
    if [[ "${RUN_BROWSER:-}" == 1 ]]; then
        start_socket_server "$RPC_PORT"
        wait_for 60 "socket server subscribed to the node" curl -fsS "http://127.0.0.1:$SOCKET_PORT/ready"
        spawn node "$here/socket-recorder.mjs" "http://127.0.0.1:$SOCKET_PORT" "$work/socket-busy.jsonl" \
            >>"$work/socket-recorder.log" 2>&1
        busy_recorder=$!
        pids+=($busy_recorder)
        wait_for 30 "socket client connected" grep -q '"type":"connect"' "$work/socket-busy.jsonl"
    fi
    socket_events() { grep -c '"type":"new-block"' "$work/socket-busy.jsonl" 2>/dev/null || true; }
    socket_not_ready() { [ "$(curl -s -o "$work/socket-ready.json" -w '%{http_code}' "http://127.0.0.1:$SOCKET_PORT/ready")" = 503 ]; }
    socket_events_reach() { [ "$(socket_events)" -ge "$1" ]; }
    # the durable cursor, its DAA score, the stored blocks and those at or after the cursor's DAA score
    cursor_state() {
        (cd "$services/indexer" && SQL_URI="$DATABASE_URL" "$PYTHON" -c "
from sqlalchemy import text
from dbsession import engine
with engine.connect() as c:
    cursor = c.execute(text(\"select value from vars where key = 'vspc_last_start_hash'\")).scalar()
    daa = c.execute(text('select daa_score from blocks where hash = :h'), {'h': cursor}).scalar()
    total = c.execute(text('select count(*) from blocks')).scalar()
    after = c.execute(text('select count(*) from blocks where daa_score >= :d'), {'d': daa}).scalar()
print(cursor, daa, total, after)")
    }
    b0=$(blocks_now)
    start_busy_miners
    mining=$(ready_watch 90 mining)
    b1=$(blocks_now)
    echo "   mined $((b1 - b0)) blocks in ~90s ($(awk -v n=$((b1 - b0)) 'BEGIN { printf "%.1f", n / 90 }') blocks/s)"
    [ "$((b1 - b0))" -ge 20 ] || { echo "busy readiness window produced fewer than 20 blocks" >&2; exit 1; }
    busy_assert "$mining" 40 || { tail -30 "$work/indexer.log"; exit 1; }

    echo "== node stop while mining and indexing: /ready not_ready, indexer and API keep running"
    stop_pids "$node_pid"
    node_down() { [ "$(curl -s -o /dev/null -w '%{http_code}' "http://127.0.0.1:$API_PORT/ready")" = 503 ]; }
    wait_for 30 "/ready 503 while the node is down" node_down
    down=$(ready_watch 15 node-down)
    "$PYTHON" - "$down" <<'PY'
import json, sys
label, _, raw = sys.argv[1].partition(" ")
s = json.loads(raw)
assert s["ready"] == 0 and s["samples"] > 0, s
assert s["reasons"].get("source_unavailable"), s  # the index names the lost source
print(f"   node down: not ready in {s['samples']}/{s['samples']} samples; checks {s['checks']}, reasons {s['reasons']}")
PY
    kill -0 "$busy_indexer" || { tail -30 "$work/indexer.log"; echo "the indexer exited when the node stopped" >&2; exit 1; }
    stop_pids "${busy_miners[@]}"
    # the index cannot move while its only node is down: this is the state the reconnect must resume from
    read -r cursor0 cursor0_daa blocks0 after0 < <(cursor_state)
    restart_log=$(($(wc -c <"$work/indexer.log") + 1))
    echo "   stored: cursor $cursor0 (DAA $cursor0_daa), $blocks0 blocks, $after0 at or after the cursor's DAA score"
    if [[ "${RUN_BROWSER:-}" == 1 ]]; then
        wait_for 30 "socket /ready 503 while the node is down" socket_not_ready \
            || { cat "$work/socket-ready.json" 2>/dev/null; exit 1; }
        echo "   socket server: not ready while the node is down: $(cat "$work/socket-ready.json")"
        socket_down_events=$(socket_events)
    fi

    echo "== node restarts on its appdir; indexer and API reconnect by themselves and resume from the cursor"
    t0=$(date +%s)
    start_node
    start_busy_miners
    wait_for 180 "/ready again after the node restart" curl -fsS "http://127.0.0.1:$API_PORT/ready" \
        || { curl -sS "http://127.0.0.1:$API_PORT/ready"; tail -30 "$work/indexer.log"; tail -20 "$work/api.log"; exit 1; }
    echo "   ready again $(($(date +%s) - t0))s after the node restart"
    kill -0 "$busy_indexer" || { echo "the indexer was not the same process" >&2; exit 1; }
    # /ready follows acceptance; the raw loop re-verifies on its own wait interval (Rust: 5 s), so its marker may follow
    wait_for 30 "the indexer's reconnect marker" \
        bash -c "tail -c +$busy_start '$work/indexer.log' | grep -q 'Verified kaspad source available again'" \
        || { echo "the indexer did not log its reconnect" >&2; exit 1; }
    [ "$(tail -c +"$busy_start" "$work/indexer.log" | grep -cF "$ready_marker")" = 1 ] \
        || { echo "the indexer restarted instead of reconnecting" >&2; exit 1; }
    if [[ "${RUN_BROWSER:-}" == 1 ]]; then
        wait_for 120 "socket /ready after the node restart" curl -fsS "http://127.0.0.1:$SOCKET_PORT/ready" \
            || { socket_diagnostics; exit 1; }
        wait_for 60 "new-block events to the subscribed client after the node restart" \
            socket_events_reach $((socket_down_events + 20)) || { socket_diagnostics; exit 1; }
        [ "$(grep -c '"type":"connect"' "$work/socket-busy.jsonl")" = 1 ] \
            || { echo "the socket client had to reconnect: the server dropped it" >&2; exit 1; }
        echo "   socket server: subscribed again ($(curl -s "http://127.0.0.1:$SOCKET_PORT/ready")); the same client" \
            "got $(($(socket_events) - socket_down_events)) new-block events after the restart"
    fi
    b0=$(blocks_now)
    after=$(ready_watch 45 after-restart)
    b1=$(blocks_now)
    [ "$((b1 - b0))" -ge 20 ] || { echo "post-restart readiness window produced fewer than 20 blocks" >&2; exit 1; }
    busy_assert "$after" 20 || { tail -30 "$work/indexer.log"; exit 1; }
    stop_pids "${busy_miners[@]}"
    (cd "$services/indexer" && "${indexer_env[@]}" INDEXER_LIVE_RPC="127.0.0.1:$RPC_PORT" \
        "$PYTHON" -c "from tests import live_check; live_check.wait_caught_up(timeout=300)") \
        || { tail -40 "$work/indexer.log"; exit 1; }
    # No re-indexing: the reconnect resumed from the stored cursor, re-fetched only blocks at or after it, kept every
    # stored block and moved the cursor forward.
    read -r _ cursor1_daa blocks1 _ < <(cursor_state)
    since_restart() { tail -c +"$restart_log" "$work/indexer.log" | { grep -o "$1" || true; }; }
    resumed=$(since_restart 'resuming from cursor [0-9a-f]*' | sed -n '1s/.* //p')
    refetched=$(since_restart 'Re-fetched [0-9]* already stored' | awk '{n += $2} END {print n + 0}')
    echo "   resumed from $resumed; re-fetched $refetched stored blocks (stored at or after the cursor: $after0," \
        "total before $blocks0); cursor DAA $cursor0_daa -> $cursor1_daa; blocks $blocks0 -> $blocks1"
    [ "$resumed" = "$cursor0" ] || { echo "resumed from $resumed, not the stored cursor $cursor0" >&2; exit 1; }
    [ "$refetched" -le $((after0 + 50)) ] && [ $((refetched * 10)) -lt "$blocks0" ] \
        || { echo "re-fetched $refetched stored blocks: more than the blocks after the cursor ($after0)" >&2; exit 1; }
    [ "$cursor1_daa" -gt "$cursor0_daa" ] && [ "$blocks1" -gt "$blocks0" ] \
        || { echo "the cursor or the stored blocks went back" >&2; exit 1; }
    if [[ "${RUN_BROWSER:-}" == 1 ]]; then stop_pids "$busy_recorder"; fi
    stop_pids "$busy_indexer"
    tail -c +"$busy_start" "$work/indexer.log" | grep -qF "$stopped_marker" || { echo "no graceful shutdown" >&2; exit 1; }
    # the index after the busy chain and the restart equals the node: every block, the payout's UTXOs and balance
    (cd "$services/indexer" && "${indexer_env[@]}" INDEXER_LIVE_RPC="127.0.0.1:$RPC_PORT" PAYOUT_ADDRESS="$PAYOUT_ADDRESS" \
        "$PYTHON" -m pytest -q -rs -s tests/test_live_node.py)
fi

money_json="$work/money.jsonl"
live_money=""
if [[ -z "$h4_receipt" && -n "${PQ_PAY_BIN:-}" ]]; then
    live_money="$money_json"
    echo "== money: PQ payment key0 -> key1 with change, key1 spends it -> key2; miner and indexer running"
    corpus() { python3 -c "import json,sys;print(json.load(open('$PAYMENT_CORPUS'))['keys'][$1]['$2'])"; }
    [[ "$PAYOUT_ADDRESS" == "$(corpus 0 address)" ]] || { echo "money phase needs the corpus key-0 payout" >&2; exit 1; }
    spawn in_dir "$services/indexer" "${indexer_env[@]}" "${indexer_cmd[@]}" >>"$work/indexer.log" 2>&1
    live_indexer=$!
    pids+=($live_indexer)
    spawn "$MINER_BIN" --node-url "grpc://127.0.0.1:$RPC_PORT" --payout-address "$PAYOUT_ADDRESS" --threads "$MINING_THREADS" \
        --target-bps "$MINER_BPS" --stats-port 0 >>"$work/miner.log" 2>&1
    miner=$!
    pids+=($miner)
    pay() { # seed_key to_key amount: retried until the funding output is spendable in the node's UTXO view
        for _ in $(seq 1 "$((60 + 2 * COINBASE_MATURITY / MINER_BPS))"); do
            "$PQ_PAY_BIN" --profile "$LIVE_PROFILE" --rpc "grpc://127.0.0.1:$RPC_PORT" --seed "$(corpus "$1" test_only_seed_hex)" \
                --to "$(corpus "$2" address)" --amount "$3" 2>>"$work/pay.log" && return 0
            sleep 1
        done
        tail -5 "$work/pay.log" >&2; return 1
    }
    # Only the Testnet3 corpus starts at genesis with 1,000 DAA maturity. Target BPS is
    # a pacing ceiling, never a clock for funding, selected-chain acceptance or fork weight.
    wait_pow() { # condition endpoint-port deadline-seconds
        echo "   waiting for $1 on port $2 (deadline ${3}s)"
        (cd "$services/indexer" && timeout --kill-after=2s "${3}s" "$PYTHON" - \
            "$1" "127.0.0.1:$2" "127.0.0.1:$RPC_PORT" "$PAYOUT_ADDRESS" "$money_json" "$REORG_MARGIN" <<'PY_POW'
import json, os, sys, time
from tests.live_check import dag_state, selected_chain, utxos_at
condition, endpoint, primary, payout, payments, margin = sys.argv[1:]
if condition == "funding":
    maturity = int(os.environ["COINBASE_MATURITY"])
    while True:
        score = dag_state(endpoint)[1]
        if score >= maturity and any(cb and daa + maturity <= score
                                     for _, daa, cb in utxos_at(endpoint, payout).values()):
            print("PQ_CORPUS_FUNDING=PASS")
            break
        time.sleep(2)
elif condition == "accepted":
    with open(payments) as f:
        wanted = {json.loads(line)["txid"] for line in f}
    if not wanted:
        raise ValueError("no submitted payments")
    while True:
        chain = selected_chain(endpoint, os.environ["EXPECTED_GENESIS_HASH"])
        if wanted <= {txid for _, ids in chain for txid in ids}:
            break
        time.sleep(1)
elif condition == "branch":
    target = dag_state(primary)[1] + int(margin)
    while dag_state(endpoint)[1] < target:
        time.sleep(1)
    print("PQ_CORPUS_BRANCH_LEAD=PASS")
else:
    raise ValueError(condition)
PY_POW
        )
    }
    if [[ "$LIVE_PROFILE" == pq-testnet-3 ]]; then wait_pow funding "$RPC_PORT" "$FUND_DEADLINE"; fi
    pay 0 1 1234567891 >>"$money_json"
    pay 1 2 1000000000 >>"$money_json"
    sed 's/^/   /' "$money_json"
    sleep 15 # more blocks, so both payments are accepted on the selected chain, not only by the virtual
    if [[ "$LIVE_PROFILE" == pq-testnet-3 ]]; then wait_pow accepted "$RPC_PORT" "$ACCEPT_DEADLINE"; fi
    kill "$miner"; reap "$miner"
    stop_pids "$live_indexer"
    money_check() {
        (cd "$services/indexer" && "${indexer_env[@]}" INDEXER_LIVE_RPC="127.0.0.1:$RPC_PORT" PAYOUT_ADDRESS="$PAYOUT_ADDRESS" \
            LIVE_API_URL="http://127.0.0.1:$API_PORT" LIVE_MONEY="$money_json" "$PYTHON" -m pytest -q -rs -s tests/test_live_money.py)
    }
    echo "== money: node = PostgreSQL = REST at the paused checkpoint"
    run_indexer_until_caught_up TERM
    money_check
    echo "== money: indexer crash (SIGKILL) and restart, same result"
    run_indexer_until_caught_up KILL
    run_indexer_until_caught_up TERM
    money_check

    echo "== reorg: node B forks from A before a spend, mines a heavier branch while disconnected, reconnects"
    b_rpc=$((RPC_PORT + 10))
    start_b() { # p2p_port [kaspad args]
        spawn "$KASPAD_BIN" "$NODE_FLAG" --utxoindex --enable-unsynced-mining --nologfiles --disable-upnp --nodnsseed \
            --appdir="$work/nodeB" --rpclisten=127.0.0.1:$b_rpc --listen=127.0.0.1:$1 "${@:2}" >>"$work/nodeB.log" 2>&1
        node_b=$!
        pids+=($node_b)
        wait_for 60 "node B rpc" bash -c "exec 3<>/dev/tcp/127.0.0.1/$b_rpc"
    }
    stop_b() { stop_pids "$node_b"; }
    mine_on() { # rpc_port minimum_seconds condition
        spawn "$MINER_BIN" --node-url "grpc://127.0.0.1:$1" --payout-address "$PAYOUT_ADDRESS" --threads "$MINING_THREADS" --target-bps "$MINER_BPS" \
            --stats-port 0 >>"$work/miner.log" 2>&1
        local m=$!
        pids+=($m)
        sleep "$2"
        if [[ "$LIVE_PROFILE" == pq-testnet-3 ]]; then
            case "$3" in
                branch) wait_pow branch "$1" "$BRANCH_DEADLINE" ;;
                accepted) wait_pow accepted "$1" "$ACCEPT_DEADLINE" ;;
                *) return 1 ;;
            esac
        fi
        kill "$m"; reap "$m"
    }
    dag() { (cd "$services/indexer" && INDEXER_LIVE_RPC="127.0.0.1:$1" "$PYTHON" -c "from tests.live_check import rpc
d = rpc('getBlockDagInfoRequest')['getBlockDagInfoResponse']; print(d['blockCount'], d['virtualDaaScore'], sorted(d['tipHashes']))"); }
    same_dag() { local a b; a=$(dag "$RPC_PORT") && b=$(dag "$b_rpc") && [[ -n "$a" && "$a" == "$b" ]]; }
    reorg_check() {
        (cd "$services/indexer" && "${indexer_env[@]}" INDEXER_LIVE_RPC="127.0.0.1:$RPC_PORT" PAYOUT_ADDRESS="$PAYOUT_ADDRESS" \
            LIVE_API_URL="http://127.0.0.1:$API_PORT" LIVE_MONEY="$money_json" LIVE_REORG_STAGE="$1" \
            LIVE_REORG_BLOCKS="$work/reorg-blocks.json" "$PYTHON" -m pytest -q -rs -s tests/test_live_reorg.py)
    }
    start_b $((RPC_PORT + 11)) --connect=127.0.0.1:$P2P_PORT
    wait_for 120 "node B synced with A" same_dag
    stop_b
    spawn "$MINER_BIN" --node-url "grpc://127.0.0.1:$RPC_PORT" --payout-address "$PAYOUT_ADDRESS" --threads "$MINING_THREADS" --target-bps "$MINER_BPS" \
        --stats-port 0 >>"$work/miner.log" 2>&1
    miner=$!
    pids+=($miner)
    pay 2 3 400000000 >>"$money_json"
    tail -1 "$money_json" | sed 's/^/   /'
    sleep 8
    if [[ "$LIVE_PROFILE" == pq-testnet-3 ]]; then wait_pow accepted "$RPC_PORT" "$ACCEPT_DEADLINE"; fi
    kill "$miner"; reap "$miner"
    run_indexer_until_caught_up TERM
    reorg_check accepted
    # B restarts on another p2p port (A cannot dial it) and mines a heavier branch without pay3
    start_b $((RPC_PORT + 12))
    mine_on "$b_rpc" 40 branch
    stop_b
    start_b $((RPC_PORT + 12)) --connect=127.0.0.1:$P2P_PORT
    wait_for 180 "A reorganized onto B's branch" same_dag
    run_indexer_until_caught_up TERM
    reorg_check removed
    mine_on "$RPC_PORT" 10 accepted
    run_indexer_until_caught_up TERM
    reorg_check reaccepted
    stop_b
fi

if [[ "${RUN_BROWSER:-}" == 1 ]]; then
    echo "== browser: socket server, two explorers, Chromium; mining resumes while the page is open"
    spawn in_dir "$services/indexer" "${indexer_env[@]}" "${indexer_cmd[@]}" >>"$work/indexer.log" 2>&1
    pids+=($!)
    [[ -n "$socket_container" || -n "$socket_pid" ]] || start_socket_server "$RPC_PORT"
    start_explorer 5174 "$API_PORT"
    start_explorer 5175 $((API_PORT + 1))
    wait_for 120 "explorer" curl -fsS http://127.0.0.1:5174/ || { cat "$work/explorer-5174.log"; exit 1; }
    wait_for 120 "wrong-chain explorer" curl -fsS http://127.0.0.1:5175/
    wait_for 60 "socket server" curl -fsS "http://127.0.0.1:$SOCKET_PORT/docs"
    # Live hints and exact money verification have different observation checkpoints.
    # During mining /ready must remain free to report an incomplete index; never relax it to satisfy a test.
    wait_for 60 "initial verified index" curl -fsS "http://127.0.0.1:$API_PORT/ready"
    browser_qualification "$RPC_PORT"
    if [[ -n "$h4_receipt" && -n "${LIVE_H5_BROWSER_RESULTS:-}" ]]; then
        cp "$work"/browser-{live,checkpoint}.json "$work/explorer-info-contract.xml" "$LIVE_H5_BROWSER_RESULTS/"
    fi
    if [[ -z "$h4_receipt" ]]; then
        # One open page through a node restart, an API restart and a socket server restart, with two miners at the
        # pilot's pacing. They pay another public test address, so the watched balance is exact while blocks flow.
        BUSY_BPS=${BUSY_BPS:-10}
        echo "== browser: node, API and socket restarts under one open explorer page; two miners at target-bps $BUSY_BPS"
        outage_payout=$(python3 -c "import json;print(json.load(open('$PAYMENT_CORPUS'))['keys'][1]['address'])")
        outage_miners=()
        start_outage_miners() {
            local i
            outage_miners=()
            for i in 1 2; do
                spawn "$MINER_BIN" --node-url "grpc://127.0.0.1:$RPC_PORT" --payout-address "$outage_payout" --threads 2 \
                    --target-bps "$BUSY_BPS" --stats-port 0 >>"$work/miner.log" 2>&1
                outage_miners+=($!)
                pids+=($!)
            done
        }
        outage_node_stop() { stop_pids "${outage_miners[@]}" "$node_pid"; }
        outage_node_start() { start_node && start_outage_miners; }
        outage_api_stop() { stop_pids "$api_pid"; }
        outage_api_start() { start_api && wait_for 30 "api after its restart" curl -fsS "http://127.0.0.1:$API_PORT/ping"; }
        outage_socket_restart() {
            stop_socket_server
            start_socket_server "$RPC_PORT"
            wait_for 60 "socket server after its restart" curl -fsS "http://127.0.0.1:$SOCKET_PORT/ready"
        }
        start_outage_miners
        browser_outage || { tail -20 "$work/api.log"; tail -20 "$work/indexer.log"; exit 1; }
        stop_pids "${outage_miners[@]}"
    fi
    # Reuse the actual isolated node/index/API, not a new cluster or mock source.
    # H5's money-checkpoint contract is unchanged; run this application check once.
    if [[ "${RUN_LANDING_DAG:-}" == 1 && -z "$h4_receipt" ]]; then
        echo "== landing: real node/index/API -> production static graph; start mining after browser baseline"
        # The outage phase has just stopped two miners. /ready alone allows bounded lag.
        # Wait for both the acceptance cursor and raw block table to match the paused node
        # before opening either document; keep the exact two-document graph assertion.
        landing_checkpoint() {
            (cd "$services/indexer" && "${indexer_env[@]}" INDEXER_LIVE_RPC="127.0.0.1:$RPC_PORT" "$PYTHON" - <<'PY_LANDING_CHECKPOINT'
from sqlalchemy import func, select
from dbsession import session_maker
from helper import KeyValueStore
from models import Block
from tests.live_check import rpc, cursor_is_sink
dag = rpc("getBlockDagInfoRequest")["getBlockDagInfoResponse"]
assert not dag.get("error"), dag
assert cursor_is_sink(KeyValueStore.get("vspc_last_start_hash"))
with session_maker() as session:
    count = session.execute(select(func.count()).select_from(Block)).scalar_one()
    genesis = session.execute(select(Block.hash).where(Block.hash == dag["pruningPointHash"])).scalar_one()
assert genesis == dag["pruningPointHash"]
assert count == int(dag["blockCount"]) + 1, (count, dag["blockCount"])
PY_LANDING_CHECKPOINT
            )
        }
        wait_for 300 "landing frozen raw and accepted checkpoints" landing_checkpoint \
            || { tail -40 "$work/indexer.log"; exit 1; }
        wait_for 60 "landing verified API" curl -fsS "http://127.0.0.1:$API_PORT/ready"
        landing_miner() {
            wait_for 180 "landing browser baseline" test -s "$work/start-landing-miner" || exit 1
            exec "$MINER_BIN" --node-url "grpc://127.0.0.1:$RPC_PORT" --payout-address "$PAYOUT_ADDRESS" \
                --threads "$MINING_THREADS" --target-bps "$MINER_BPS" --stats-port 0
        }
        spawn landing_miner >>"$work/miner.log" 2>&1
        landing_miner=$!
        pids+=($landing_miner)
        (cd "$repo/ladning" && LIVE_DAG_API="http://127.0.0.1:$API_PORT" LIVE_DAG_SOCKET="http://127.0.0.1:$SOCKET_PORT" \
            LIVE_DAG_START_MINING="$work/start-landing-miner" node scripts/dag-browser-e2e.mjs)
        kill -TERM "$landing_miner"; reap "$landing_miner"
        echo "== Landing live BlockDAG browser PASS"
    fi
fi

if [[ -n "$h4_receipt" ]]; then
    echo "== H5 money checkpoint and restart PASS (browser run only if RUN_BROWSER=1)"
fi
echo "== PASS"

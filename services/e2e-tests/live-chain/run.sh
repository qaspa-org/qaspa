#!/usr/bin/env bash
# Real-chain service check: a fresh pq-devnet-1 node mined with real PoW -> `api migrate` -> indexer -> compare
# PostgreSQL with the node at a paused checkpoint, then restart the indexer and compare again.
#
# Required:
#   KASPAD_BIN, MINER_BIN     built `kaspad` and `miner-agent` binaries
#   DATABASE_URL              disposable PostgreSQL database; its name must end in _test (it is wiped)
#   PYTHON                    python with services/indexer/requirements.txt and pytest installed
# Optional: MINE_SECONDS (default 40), RPC_PORT (default 26610), API_PORT (default 28080),
#           PAYOUT_ADDRESS (default: corpus r1 key 0 address)
#           PQ_PAY_BIN: built `pq_pay` example (cargo build --release -p kaspa-testing-integration --example pq_pay):
#                       money phase, real PQ payment with change and a spend of the received output, signed by the
#                       Core signer with public corpus test seeds (keys 0 -> 1 -> 2); needs the default PAYOUT_ADDRESS
#           LIVE_H4_ARTIFACT: verified wallet-h4 artifact root (resume a COPY, use receipt-specific checks).
#           RUN_BROWSER=1: also run the explorer in Chromium (needs Docker for the socket server, npm deps and
#                          `npx playwright install chromium` in services/explorer, or PW_CHANNEL=chrome)
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
services=$(cd "$here/../.." && pwd)
repo=$(cd "$services/.." && pwd)
# LIVE_SCENARIO=integrated: the three-node wallet-CLI scenario with recovery (G7.5/G8); see integrated.sh for its inputs
if [[ "${LIVE_SCENARIO:-}" == integrated ]]; then exec "$here/integrated.sh"; fi
: "${KASPAD_BIN:?}" "${MINER_BIN:?}" "${DATABASE_URL:?}" "${PYTHON:?}"
MINE_SECONDS=${MINE_SECONDS:-40}
RPC_PORT=${RPC_PORT:-26610}
P2P_PORT=$((RPC_PORT + 1))
API_PORT=${API_PORT:-28080}
# trusted pq-devnet-1 genesis, pinned by Core (consensus/core/src/config/genesis.rs test, docs/protocol/PQ_PAYMENT_V1.md)
EXPECTED_GENESIS_HASH=1975a83480fb493e8dc0af0a3aea4d9855e59c3269910c9faef6db1d08986cf8
# public test vector, not a wallet: testing/fixtures/pq_payment_v1.json keys[0].address
PAYOUT_ADDRESS=${PAYOUT_ADDRESS:-$(python3 -c "import json;print(json.load(open('$repo/testing/fixtures/pq_payment_v1.json'))['keys'][0]['address'])")}

# the query string is dropped first and every step uses the same URL, so the name checked is the database wiped
DATABASE_URL=${DATABASE_URL%%\?*}
[[ "$DATABASE_URL" =~ ^postgres(ql)?://[^/]+/[A-Za-z0-9_]+_test$ ]] \
    || { echo "DATABASE_URL must be postgresql://host/<name>_test without a query string" >&2; exit 2; }
export DATABASE_URL

work=$(mktemp -d)
pids=()
h4_receipt=""
node_bin="$KASPAD_BIN"
# stop_pids pid...: TERM, at most 15s to exit, then KILL; never waits unbounded on a process that ignores TERM
stop_pids() {
    local p alive
    for p in "$@"; do kill -TERM "$p" 2>/dev/null || true; done
    for _ in $(seq 30); do
        alive=0
        for p in "$@"; do kill -0 "$p" 2>/dev/null && alive=1; done
        [ "$alive" = 0 ] && break
        sleep 0.5
    done
    for p in "$@"; do kill -KILL "$p" 2>/dev/null || true; wait "$p" 2>/dev/null || true; done
}
cleanup() { local status=$?; [ ${#pids[@]} -gt 0 ] && stop_pids "${pids[@]}"; rm -rf "$work"; exit "$status"; }
trap cleanup EXIT

wait_for() { # timeout_seconds description command...
    local t=$1 d=$2; shift 2
    for _ in $(seq 1 "$t"); do "$@" >/dev/null 2>&1 && return 0; sleep 1; done
    echo "timeout waiting for $d" >&2; return 1
}

if [[ -n "${LIVE_H4_ARTIFACT:-}" ]]; then
    artifact="$(cd "$LIVE_H4_ARTIFACT" && pwd)"
    # Require the Wallet-owned closed snapshot and original producer metadata, not a corpus rehearsal.
    (cd "$artifact" && shasum -a 256 -c h4-artifact.sha256 >/dev/null)
    h4_receipt="$artifact/h4-receipt.json"
    PAYOUT_ADDRESS=$("$PYTHON" - "$h4_receipt" <<'PY'
import json,sys
receipt=json.load(open(sys.argv[1]))
assert receipt["label"] == "H4", "stand-in is not H5"
print(receipt["h3_receipt"]["payout_address"])
PY
    )
    cp -a "$artifact/appdir" "$work/node"
    cp "$artifact/kaspad" "$work/kaspad"
    chmod +x "$work/kaspad"
    node_bin="$work/kaspad"
    echo "== H5: resume a copy of the Wallet-retained H3/H4 node"
fi

echo "== node: pq-devnet-1, rpc 127.0.0.1:$RPC_PORT, appdir $work/node"
start_node() { # (re)starts the node on its own appdir
    "$node_bin" --pq-devnet --utxoindex --enable-unsynced-mining --nologfiles --disable-upnp --nodnsseed \
        --appdir="$work/node" --rpclisten=127.0.0.1:$RPC_PORT --listen=127.0.0.1:$P2P_PORT \
        >>"$work/node.log" 2>&1 &
    node_pid=$!
    pids+=($node_pid)
    wait_for 60 "node rpc" bash -c "exec 3<>/dev/tcp/127.0.0.1/$RPC_PORT"
}
start_node

echo "== mining ${MINE_SECONDS}s to $PAYOUT_ADDRESS"
"$MINER_BIN" --node-url "grpc://127.0.0.1:$RPC_PORT" --payout-address "$PAYOUT_ADDRESS" --threads 2 \
    --target-bps 1 --stats-port 0 >"$work/miner.log" 2>&1 &
miner=$!
pids+=($miner)
sleep "$MINE_SECONDS"
kill "$miner"; wait "$miner" 2>/dev/null || true
echo "   miner stopped: $(grep -ci 'block found\|found block\|submitted' "$work/miner.log" || true) block log lines"

echo "== schema: wipe the disposable database, then api migrate"
(cd "$services/indexer" && SQL_URI="$DATABASE_URL" "$PYTHON" -c \
    "from dbsession import engine; from sqlalchemy import text
with engine.begin() as c: c.execute(text('DROP SCHEMA public CASCADE; CREATE SCHEMA public'))")
(cd "$services/api" && MIGRATIONS_DIR=db/migrations go run ./cmd/api migrate) >"$work/migrate.log" 2>&1 \
    || { cat "$work/migrate.log"; exit 1; }

indexer_env=(env KASPAD_HOST_1="127.0.0.1:$RPC_PORT" SQL_URI="$DATABASE_URL" ENABLE_STEALTH_INDEXING=false
    EXPECTED_GENESIS_HASH=$EXPECTED_GENESIS_HASH)
run_indexer_until_caught_up() { # stop signal: TERM (graceful, must exit in 30s) or KILL (crash)
    local stop=$1 log_start
    log_start=$(($(wc -c <"$work/indexer.log" 2>/dev/null || echo 0) + 1)) # this run's part of the appended log
    (cd "$services/indexer" && exec "${indexer_env[@]}" "$PYTHON" main.py) >>"$work/indexer.log" 2>&1 &
    local p=$!
    pids+=($p)
    (cd "$services/indexer" && "${indexer_env[@]}" INDEXER_LIVE_RPC="127.0.0.1:$RPC_PORT" \
        "$PYTHON" -c "from tests import live_check; live_check.wait_caught_up(timeout=300)") \
        || { tail -40 "$work/indexer.log"; exit 1; }
    # An existing cursor can already equal the sink before the replacement process has installed signal handlers.
    # Require a fresh startup marker from this process, not a previous run's log or DB state.
    for _ in $(seq 60); do
        tail -c +"$log_start" "$work/indexer.log" | grep -q 'Indexer loop ready' && break
        kill -0 "$p" 2>/dev/null || { tail -40 "$work/indexer.log"; exit 1; }
        sleep 1
    done
    tail -c +"$log_start" "$work/indexer.log" | grep -q 'Indexer loop ready' || { tail -40 "$work/indexer.log"; exit 1; }
    kill -"$stop" "$p"
    if [[ $stop == TERM ]]; then
        wait_for 30 "graceful indexer exit" bash -c "! kill -0 $p"
        tail -c +"$log_start" "$work/indexer.log" | grep -q 'Shutdown complete' \
            || { echo "no graceful shutdown" >&2; exit 1; }
    fi
    wait "$p" 2>/dev/null || true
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
"$KASPAD_BIN" --simnet --utxoindex --enable-unsynced-mining --nologfiles --disable-upnp --nodnsseed \
    --appdir="$work/wrong-node" --rpclisten=127.0.0.1:$wrong_rpc --listen=127.0.0.1:$((wrong_rpc + 1)) \
    >"$work/wrong-node.log" 2>&1 &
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
    RATE_LIMIT_ENABLED=false LOG_LEVEL=warn ADDRESS_PROFILE=pq-devnet-1)
"${api_env[@]}" PORT=$API_PORT EXPECTED_GENESIS_HASH=$EXPECTED_GENESIS_HASH "$work/api" >"$work/api.log" 2>&1 &
pids+=($!)
"${api_env[@]}" PORT=$((API_PORT + 1)) EXPECTED_GENESIS_HASH=$(printf '0%.0s' {1..64}) "$work/api" >"$work/api-wrong.log" 2>&1 &
pids+=($!)
wait_for 30 "api" curl -fsS "http://127.0.0.1:$API_PORT/ping"
wait_for 30 "wrong-chain api" curl -fsS "http://127.0.0.1:$((API_PORT + 1))/ping"
"${api_env[@]}" PORT=$((API_PORT + 3)) EXPECTED_GENESIS_HASH=$EXPECTED_GENESIS_HASH \
    KASPAD_RPC_ADDRESS="127.0.0.1:$wrong_rpc" "$work/api" >"$work/api-wrong-node.log" 2>&1 &
wrong_api=$!
pids+=($wrong_api)
wait_for 30 "wrong-node api" curl -fsS "http://127.0.0.1:$((API_PORT + 3))/ping"
api_tests=(tests/test_live_api.py)
if [[ -n "$h4_receipt" ]]; then
    # Reward-only history assumptions do not apply to a chain with actual spent wallet outputs.
    api_tests+=(-k 'ready_reports_expected_chain or wrong_chain_instance or connected_to_other_node')
fi
(cd "$services/indexer" && "${indexer_env[@]}" PAYOUT_ADDRESS="$PAYOUT_ADDRESS" LIVE_API_URL="http://127.0.0.1:$API_PORT" \
    LIVE_WRONG_CHAIN_API_URL="http://127.0.0.1:$((API_PORT + 1))" \
    LIVE_WRONG_NODE_API_URL="http://127.0.0.1:$((API_PORT + 3))" "$PYTHON" -m pytest -q -rs "${api_tests[@]}") \
    || { tail -20 "$work/api.log"; tail -20 "$work/api-wrong-node.log"; exit 1; }
kill "$wrong_api" "$wrong_node"; wait "$wrong_api" "$wrong_node" 2>/dev/null || true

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

# The index is already bound to the trusted genesis. A different EXPECTED_GENESIS_HASH must be refused by the
# durable binding (KeyValueStore.verify_expected_genesis) before any node request or state mutation: nonzero exit,
# that exact refusal, no endpoint verification and an unchanged DB/cursor. Any other failure is not this refusal.
echo "== indexer: refuses a configured genesis that differs from the index's stored genesis"
wrong_genesis=$(printf '0%.0s' {1..64})
before=$(db_state)
status=0
(cd "$services/indexer" && exec "${indexer_env[@]}" EXPECTED_GENESIS_HASH=$wrong_genesis "$PYTHON" main.py) \
    >"$work/indexer-genesis.log" 2>&1 || status=$?
[ "$status" != 0 ] || { echo "indexer accepted a configured genesis other than the stored one" >&2; exit 1; }
genesis_refusal="RuntimeError: The index is bound to expected Genesis $EXPECTED_GENESIS_HASH, EXPECTED_GENESIS_HASH is $wrong_genesis"
grep -qxF "$genesis_refusal" "$work/indexer-genesis.log" \
    || { echo "expected exactly: $genesis_refusal" >&2; tail -20 "$work/indexer-genesis.log"; exit 1; }
grep -q 'in verify_expected_genesis' "$work/indexer-genesis.log" \
    || { echo "refusal did not come from KeyValueStore.verify_expected_genesis" >&2; exit 1; }
if grep -E 'Node has the expected genesis|Refusing kaspad|Indexer loop ready|Start hash:' "$work/indexer-genesis.log"; then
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
(cd "$services/indexer" && exec "${indexer_env[@]}" "$PYTHON" main.py) >"$work/indexer-other.log" 2>&1 &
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
kill -KILL "$other" 2>/dev/null || true; wait "$other" 2>/dev/null || true
set_network "$network" >/dev/null
echo "   refused; network_name restored to $network"

# Busy chain (the pilot's default pacing, target_bps 10, two miners) and a node restart under the running indexer and
# API. Regressions: /ready stayed not_ready (missing_accepting_block) while mining ran faster than ~0.4 bps, and a
# node stop ended the indexer (NoAvailableKaspadError) and left the API unverified until both were restarted.
if [[ -z "$h4_receipt" ]]; then
    BUSY_BPS=${BUSY_BPS:-10}
    echo "== busy chain: two miners at target-bps $BUSY_BPS; /ready while mining; node restart under indexer and API"
    busy_start=$(($(wc -c <"$work/indexer.log") + 1))
    (cd "$services/indexer" && exec "${indexer_env[@]}" "$PYTHON" main.py) >>"$work/indexer.log" 2>&1 &
    busy_indexer=$!
    pids+=($busy_indexer)
    wait_for 120 "/ready before busy mining" curl -fsS "http://127.0.0.1:$API_PORT/ready" \
        || { curl -sS "http://127.0.0.1:$API_PORT/ready"; tail -20 "$work/indexer.log"; exit 1; }
    busy_miners=()
    start_busy_miners() {
        local i
        busy_miners=()
        for i in 1 2; do
            "$MINER_BIN" --node-url "grpc://127.0.0.1:$RPC_PORT" --payout-address "$PAYOUT_ADDRESS" --threads 2 \
                --target-bps "$BUSY_BPS" --stats-port 0 >>"$work/miner.log" 2>&1 &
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
    b0=$(blocks_now)
    start_busy_miners
    mining=$(ready_watch 90 mining)
    b1=$(blocks_now)
    echo "   mined $((b1 - b0)) blocks in ~90s ($(awk -v n=$((b1 - b0)) 'BEGIN { printf "%.1f", n / 90 }') blocks/s)"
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

    echo "== node restarts on its appdir; indexer and API reconnect by themselves and resume from the cursor"
    t0=$(date +%s)
    start_node
    start_busy_miners
    wait_for 180 "/ready again after the node restart" curl -fsS "http://127.0.0.1:$API_PORT/ready" \
        || { curl -sS "http://127.0.0.1:$API_PORT/ready"; tail -30 "$work/indexer.log"; tail -20 "$work/api.log"; exit 1; }
    echo "   ready again $(($(date +%s) - t0))s after the node restart"
    kill -0 "$busy_indexer" || { echo "the indexer was not the same process" >&2; exit 1; }
    tail -c +"$busy_start" "$work/indexer.log" | grep -q 'Verified kaspad source available again' \
        || { echo "the indexer did not log its reconnect" >&2; exit 1; }
    [ "$(tail -c +"$busy_start" "$work/indexer.log" | grep -c 'Indexer loop ready')" = 1 ] \
        || { echo "the indexer restarted instead of reconnecting" >&2; exit 1; }
    after=$(ready_watch 45 after-restart)
    busy_assert "$after" 20 || { tail -30 "$work/indexer.log"; exit 1; }
    stop_pids "${busy_miners[@]}"
    (cd "$services/indexer" && "${indexer_env[@]}" INDEXER_LIVE_RPC="127.0.0.1:$RPC_PORT" \
        "$PYTHON" -c "from tests import live_check; live_check.wait_caught_up(timeout=300)") \
        || { tail -40 "$work/indexer.log"; exit 1; }
    stop_pids "$busy_indexer"
    tail -c +"$busy_start" "$work/indexer.log" | grep -q 'Shutdown complete' || { echo "no graceful shutdown" >&2; exit 1; }
    # the index after the busy chain and the restart equals the node: every block, the payout's UTXOs and balance
    (cd "$services/indexer" && "${indexer_env[@]}" INDEXER_LIVE_RPC="127.0.0.1:$RPC_PORT" PAYOUT_ADDRESS="$PAYOUT_ADDRESS" \
        "$PYTHON" -m pytest -q -rs -s tests/test_live_node.py)
fi

money_json="$work/money.jsonl"
live_money=""
if [[ -z "$h4_receipt" && -n "${PQ_PAY_BIN:-}" ]]; then
    live_money="$money_json"
    echo "== money: PQ payment key0 -> key1 with change, key1 spends it -> key2; miner and indexer running"
    corpus() { python3 -c "import json,sys;print(json.load(open('$repo/testing/fixtures/pq_payment_v1.json'))['keys'][$1]['$2'])"; }
    [[ "$PAYOUT_ADDRESS" == "$(corpus 0 address)" ]] || { echo "money phase needs the corpus key-0 payout" >&2; exit 1; }
    (cd "$services/indexer" && exec "${indexer_env[@]}" "$PYTHON" main.py) >>"$work/indexer.log" 2>&1 &
    live_indexer=$!
    pids+=($live_indexer)
    "$MINER_BIN" --node-url "grpc://127.0.0.1:$RPC_PORT" --payout-address "$PAYOUT_ADDRESS" --threads 2 \
        --target-bps 1 --stats-port 0 >>"$work/miner.log" 2>&1 &
    miner=$!
    pids+=($miner)
    pay() { # seed_key to_key amount: retried until the funding output is spendable in the node's UTXO view
        for _ in $(seq 1 60); do
            "$PQ_PAY_BIN" --rpc "grpc://127.0.0.1:$RPC_PORT" --seed "$(corpus "$1" test_only_seed_hex)" \
                --to "$(corpus "$2" address)" --amount "$3" 2>>"$work/pay.log" && return 0
            sleep 1
        done
        tail -5 "$work/pay.log" >&2; return 1
    }
    pay 0 1 1234567891 >>"$money_json"
    pay 1 2 1000000000 >>"$money_json"
    sed 's/^/   /' "$money_json"
    sleep 15 # more blocks, so both payments are accepted on the selected chain, not only by the virtual
    kill "$miner"; wait "$miner" 2>/dev/null || true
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
        "$KASPAD_BIN" --pq-devnet --utxoindex --enable-unsynced-mining --nologfiles --disable-upnp --nodnsseed \
            --appdir="$work/nodeB" --rpclisten=127.0.0.1:$b_rpc --listen=127.0.0.1:$1 "${@:2}" >>"$work/nodeB.log" 2>&1 &
        node_b=$!
        pids+=($node_b)
        wait_for 60 "node B rpc" bash -c "exec 3<>/dev/tcp/127.0.0.1/$b_rpc"
    }
    stop_b() { stop_pids "$node_b"; }
    mine_on() { # rpc_port seconds
        "$MINER_BIN" --node-url "grpc://127.0.0.1:$1" --payout-address "$PAYOUT_ADDRESS" --threads 2 --target-bps 1 \
            --stats-port 0 >>"$work/miner.log" 2>&1 &
        local m=$!
        pids+=($m)
        sleep "$2"
        kill "$m"; wait "$m" 2>/dev/null || true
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
    "$MINER_BIN" --node-url "grpc://127.0.0.1:$RPC_PORT" --payout-address "$PAYOUT_ADDRESS" --threads 2 --target-bps 1 \
        --stats-port 0 >>"$work/miner.log" 2>&1 &
    miner=$!
    pids+=($miner)
    pay 2 3 400000000 >>"$money_json"
    tail -1 "$money_json" | sed 's/^/   /'
    sleep 8
    kill "$miner"; wait "$miner" 2>/dev/null || true
    run_indexer_until_caught_up TERM
    reorg_check accepted
    # B restarts on another p2p port (A cannot dial it) and mines a heavier branch without pay3
    start_b $((RPC_PORT + 12))
    mine_on "$b_rpc" 40
    stop_b
    start_b $((RPC_PORT + 12)) --connect=127.0.0.1:$P2P_PORT
    wait_for 180 "A reorganized onto B's branch" same_dag
    run_indexer_until_caught_up TERM
    reorg_check removed
    mine_on "$RPC_PORT" 10
    run_indexer_until_caught_up TERM
    reorg_check reaccepted
    stop_b
fi

if [[ "${RUN_BROWSER:-}" == 1 ]]; then
    echo "== browser: socket server, two explorers, Chromium; mining resumes while the page is open"
    (cd "$services/indexer" && exec "${indexer_env[@]}" "$PYTHON" main.py) >>"$work/indexer.log" 2>&1 &
    pids+=($!)
    SOCKET_PORT=$((API_PORT + 2))
    # shellcheck source=browser.sh
    source "$here/browser.sh"
    start_socket_server "$RPC_PORT"
    trap 'docker rm -f "$socket_container" >/dev/null 2>&1 || true; cleanup' EXIT
    start_explorer 5174 "$API_PORT"
    start_explorer 5175 $((API_PORT + 1))
    wait_for 120 "explorer" curl -fsS http://127.0.0.1:5174/ || { cat "$work/explorer-5174.log"; exit 1; }
    wait_for 120 "wrong-chain explorer" curl -fsS http://127.0.0.1:5175/
    wait_for 60 "socket server" curl -fsS "http://127.0.0.1:$SOCKET_PORT/docs"
    # Live hints and exact money verification have different observation checkpoints.
    # During mining /ready must remain free to report an incomplete index; never relax it to satisfy a test.
    wait_for 60 "initial verified index" curl -fsS "http://127.0.0.1:$API_PORT/ready"
    browser_qualification "$RPC_PORT"
fi

if [[ -n "$h4_receipt" ]]; then
    echo "== H5 money checkpoint and restart PASS (browser run only if RUN_BROWSER=1)"
fi
echo "== PASS"

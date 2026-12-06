#!/usr/bin/env bash
# Real-chain service check: a fresh pq-devnet-1 node mined with real PoW -> `api migrate` -> indexer -> compare
# PostgreSQL with the node at a paused checkpoint, then restart the indexer and compare again.
#
# Required:
#   KASPAD_BIN, MINER_BIN     built `kaspad` and `miner-agent` binaries
#   DATABASE_URL              disposable PostgreSQL database; its name must end in _test (it is wiped)
#   PYTHON                    python with services/indexer/requirements.txt and pytest installed
# Optional: MINE_SECONDS (default 40), RPC_PORT (default 26610), PAYOUT_ADDRESS (default: corpus r1 key 0 address)
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
services=$(cd "$here/../.." && pwd)
repo=$(cd "$services/.." && pwd)
: "${KASPAD_BIN:?}" "${MINER_BIN:?}" "${DATABASE_URL:?}" "${PYTHON:?}"
MINE_SECONDS=${MINE_SECONDS:-40}
RPC_PORT=${RPC_PORT:-26610}
P2P_PORT=$((RPC_PORT + 1))
# public test vector, not a wallet: testing/fixtures/pq_payment_v1.json keys[0].address
PAYOUT_ADDRESS=${PAYOUT_ADDRESS:-$(python3 -c "import json;print(json.load(open('$repo/testing/fixtures/pq_payment_v1.json'))['keys'][0]['address'])")}

[[ "$DATABASE_URL" =~ /[A-Za-z0-9_]+_test(\?|$) ]] || { echo "DATABASE_URL database name must end in _test" >&2; exit 2; }

work=$(mktemp -d)
pids=()
cleanup() { for p in "${pids[@]:-}"; do kill "$p" 2>/dev/null || true; done; wait 2>/dev/null || true; rm -rf "$work"; }
trap cleanup EXIT

wait_for() { # timeout_seconds description command...
    local t=$1 d=$2; shift 2
    for _ in $(seq 1 "$t"); do "$@" >/dev/null 2>&1 && return 0; sleep 1; done
    echo "timeout waiting for $d" >&2; return 1
}

echo "== node: pq-devnet-1, rpc 127.0.0.1:$RPC_PORT, appdir $work/node"
"$KASPAD_BIN" --pq-devnet --utxoindex --enable-unsynced-mining --nologfiles --disable-upnp --nodnsseed \
    --appdir="$work/node" --rpclisten=127.0.0.1:$RPC_PORT --listen=127.0.0.1:$P2P_PORT \
    >"$work/node.log" 2>&1 &
pids+=($!)
wait_for 60 "node rpc" bash -c "exec 3<>/dev/tcp/127.0.0.1/$RPC_PORT"

echo "== mining ${MINE_SECONDS}s to $PAYOUT_ADDRESS"
"$MINER_BIN" --node-url "grpc://127.0.0.1:$RPC_PORT" --payout-address "$PAYOUT_ADDRESS" --threads 2 \
    --target-bps 1 --stats-port 0 >"$work/miner.log" 2>&1 &
miner=$!
pids+=($miner)
sleep "$MINE_SECONDS"
kill "$miner"; wait "$miner" 2>/dev/null || true
echo "   miner stopped: $(grep -ci 'block found\|found block\|submitted' "$work/miner.log" || true) block log lines"

echo "== schema: wipe the disposable database, then api migrate"
(cd "$services/indexer" && SQL_URI="${DATABASE_URL%%\?*}" "$PYTHON" -c \
    "from dbsession import engine; from sqlalchemy import text
with engine.begin() as c: c.execute(text('DROP SCHEMA public CASCADE; CREATE SCHEMA public'))")
(cd "$services/api" && MIGRATIONS_DIR=db/migrations go run ./cmd/api migrate) >"$work/migrate.log" 2>&1 \
    || { cat "$work/migrate.log"; exit 1; }

indexer_env=(env KASPAD_HOST_1="127.0.0.1:$RPC_PORT" SQL_URI="${DATABASE_URL%%\?*}" ENABLE_STEALTH_INDEXING=false)
run_indexer_until_caught_up() { # stop signal: TERM (graceful, must exit in 30s) or KILL (crash)
    local stop=$1
    (cd "$services/indexer" && exec "${indexer_env[@]}" "$PYTHON" main.py) >>"$work/indexer.log" 2>&1 &
    local p=$!
    pids+=($p)
    (cd "$services/indexer" && "${indexer_env[@]}" INDEXER_LIVE_RPC="127.0.0.1:$RPC_PORT" \
        "$PYTHON" -c "from tests import live_check; live_check.wait_caught_up(timeout=300)") \
        || { tail -40 "$work/indexer.log"; exit 1; }
    kill -"$stop" "$p"
    if [[ $stop == TERM ]]; then
        wait_for 30 "graceful indexer exit" bash -c "! kill -0 $p"
        grep -q 'Shutdown complete' "$work/indexer.log" || { echo "no graceful shutdown" >&2; exit 1; }
    fi
    wait "$p" 2>/dev/null || true
}

echo "== indexer: clean backfill, then graceful stop"
run_indexer_until_caught_up TERM
(cd "$services/indexer" && "${indexer_env[@]}" INDEXER_LIVE_RPC="127.0.0.1:$RPC_PORT" PAYOUT_ADDRESS="$PAYOUT_ADDRESS" \
    LIVE_SNAPSHOT="$work/first.json" "$PYTHON" -m pytest -q -rs -s tests/test_live_node.py)

echo "== indexer: restart over the same database, then crash (SIGKILL), restart again"
run_indexer_until_caught_up KILL
run_indexer_until_caught_up TERM
(cd "$services/indexer" && "${indexer_env[@]}" INDEXER_LIVE_RPC="127.0.0.1:$RPC_PORT" PAYOUT_ADDRESS="$PAYOUT_ADDRESS" \
    LIVE_SNAPSHOT="$work/first.json" LIVE_EXPECT_SAME=1 "$PYTHON" -m pytest -q -rs -s tests/test_live_node.py)

echo "== PASS"

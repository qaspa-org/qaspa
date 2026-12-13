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
cleanup() { for p in "${pids[@]:-}"; do kill "$p" 2>/dev/null || true; done; wait 2>/dev/null || true; rm -rf "$work"; }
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
"$node_bin" --pq-devnet --utxoindex --enable-unsynced-mining --nologfiles --disable-upnp --nodnsseed \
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
(cd "$services/indexer" && "${indexer_env[@]}" PAYOUT_ADDRESS="$PAYOUT_ADDRESS" INDEXER_LIVE_RPC="127.0.0.1:$RPC_PORT" LIVE_API_URL="http://127.0.0.1:$API_PORT" \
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

echo "== indexer: refuses a node without the configured genesis"
(cd "$services/indexer" && exec "${indexer_env[@]}" EXPECTED_GENESIS_HASH=$(printf '0%.0s' {1..64}) "$PYTHON" main.py) \
    >"$work/indexer-genesis.log" 2>&1 && { echo "indexer accepted a wrong genesis" >&2; exit 1; }
grep -q 'not on the expected chain' "$work/indexer-genesis.log" || { tail -20 "$work/indexer-genesis.log"; exit 1; }
grep -q 'Node has the expected genesis' "$work/indexer.log" || { echo "real genesis was not checked" >&2; exit 1; }
echo "   refused"

echo "== indexer: refuses the node once the stored identity names another network"
grep -q 'not on the indexed chain' "$work/indexer.log" && { echo "the real node was refused" >&2; exit 1; }
set_network() {
    (cd "$services/indexer" && SQL_URI="$DATABASE_URL" "$PYTHON" -c \
        "import sys; from helper import KeyValueStore; v = KeyValueStore.get('network_name'); KeyValueStore.set('network_name', sys.argv[1]); print(v)" "$1")
}
network=$(set_network kaspa-othernet)
(cd "$services/indexer" && exec "${indexer_env[@]}" "$PYTHON" main.py) >"$work/indexer-other.log" 2>&1 &
other=$!
pids+=($other)
wait_for 60 "refusal" grep -q 'not on the indexed chain' "$work/indexer-other.log" || { tail -20 "$work/indexer-other.log"; exit 1; }
kill -KILL "$other" 2>/dev/null || true; wait "$other" 2>/dev/null || true
set_network "$network" >/dev/null
echo "   refused; network_name restored to $network"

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
    kill -TERM "$live_indexer"; wait "$live_indexer" 2>/dev/null || true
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
    stop_b() { kill "$node_b"; wait "$node_b" 2>/dev/null || true; }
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
    docker build -q -t qaspa-socket-live:dev "$services/socket" >/dev/null
    # On Linux Docker's bridge cannot reach a node bound to host loopback. Keep both services on
    # loopback using host networking and the existing gunicorn entrypoint; Docker Desktop uses its host alias.
    if [[ "$(uname -s)" == Linux ]]; then
        socket_container=$(docker run -d --rm --network host --no-healthcheck \
            -e KASPAD_HOST_1="127.0.0.1:$RPC_PORT" -e EXPECTED_GENESIS_HASH="$EXPECTED_GENESIS_HASH" qaspa-socket-live:dev \
            gunicorn -b "127.0.0.1:$SOCKET_PORT" -w 1 -k uvicorn.workers.UvicornWorker main:app --timeout 120)
    else
        socket_container=$(docker run -d --rm -p "127.0.0.1:$SOCKET_PORT:8081" \
            -e KASPAD_HOST_1="host.docker.internal:$RPC_PORT" -e EXPECTED_GENESIS_HASH="$EXPECTED_GENESIS_HASH" qaspa-socket-live:dev)
    fi
    trap 'docker rm -f "$socket_container" >/dev/null 2>&1 || true; cleanup' EXIT
    explorer() { # port api_port: production build (the API URL is baked in at build time), then react-router-serve
        (cd "$services/explorer" && VITE_API_BASE="http://127.0.0.1:$2" VITE_SOCKET_URL="http://127.0.0.1:$SOCKET_PORT" \
            npm run build) >"$work/explorer-$1-build.log" 2>&1 || { tail -20 "$work/explorer-$1-build.log"; exit 1; }
        # copied under node_modules so the server bundle still resolves its dependencies; react-router-serve
        # finds build/client relative to its working directory
        local out="$services/explorer/node_modules/.live-explorer-$1"
        rm -rf "$out" && mkdir -p "$out" && cp -R "$services/explorer/build" "$out/build"
        (cd "$out" && HOST=127.0.0.1 PORT=$1 \
            exec "$services/explorer/node_modules/.bin/react-router-serve" build/server/index.js) >"$work/explorer-$1.log" 2>&1 &
        pids+=($!)
    }
    explorer 5174 "$API_PORT"
    explorer 5175 $((API_PORT + 1))
    wait_for 120 "explorer" curl -fsS http://127.0.0.1:5174/ || { cat "$work/explorer-5174.log"; exit 1; }
    wait_for 120 "wrong-chain explorer" curl -fsS http://127.0.0.1:5175/
    wait_for 60 "socket server" curl -fsS "http://127.0.0.1:$SOCKET_PORT/docs"
    # Live hints and exact money verification have different observation checkpoints.
    # During mining /ready must remain free to report an incomplete index; never relax it to satisfy a test.
    wait_for 60 "initial verified index" curl -fsS "http://127.0.0.1:$API_PORT/ready"
    browser_tests() {
        local phase=$1; shift
        (cd "$services/explorer" && CI=1 TEST_BASE_URL=http://127.0.0.1:5174 LIVE_PAYOUT_ADDRESS="$PAYOUT_ADDRESS" \
            LIVE_API_URL="http://127.0.0.1:$API_PORT" LIVE_WRONG_CHAIN_BASE_URL=http://127.0.0.1:5175 LIVE_MONEY="$live_money" LIVE_H4_RECEIPT="$h4_receipt" \
            LIVE_START_MINING="$work/start-browser-miner" PLAYWRIGHT_JSON_OUTPUT_FILE="$work/browser-$phase.json" \
            npx playwright test tests/e2e/live-chain.spec.ts --workers=1 --retries=0 --forbid-only --reporter=line,json "$@") \
            || { docker logs "$socket_container" 2>&1 | tail -20; tail -20 "$work/indexer.log"; curl -sS "http://127.0.0.1:$API_PORT/ready" || true; return 1; }
    }

    # Start real mining only when a live browser has captured its initial balance.
    (
        wait_for 120 "browser baseline" test -s "$work/start-browser-miner"
        exec "$MINER_BIN" --node-url "grpc://127.0.0.1:$RPC_PORT" --payout-address "$PAYOUT_ADDRESS" \
            --threads 2 --target-bps 1 --stats-port 0
    ) >>"$work/miner.log" 2>&1 &
    browser_miner=$!
    pids+=($browser_miner)
    live_pattern='socket block hints refresh|missed real socket hints recover'
    browser_tests live --grep "$live_pattern"
    kill -TERM "$browser_miner"; wait "$browser_miner" 2>/dev/null || true

    # The prior CI failure occurred because the exact money test raced the live miner and /ready correctly returned 503.
    # Stop funding, require the actual selected-chain cursor and a successful readiness response, then verify the UI.
    (cd "$services/indexer" && "${indexer_env[@]}" INDEXER_LIVE_RPC="127.0.0.1:$RPC_PORT" \
        "$PYTHON" -c "from tests import live_check; live_check.wait_caught_up(timeout=300)") \
        || { tail -40 "$work/indexer.log"; exit 1; }
    wait_for 60 "verified index after live events" curl -fsS "http://127.0.0.1:$API_PORT/ready" \
        || { curl -sS "http://127.0.0.1:$API_PORT/ready"; tail -40 "$work/indexer.log"; exit 1; }
    browser_tests checkpoint --grep-invert "$live_pattern"
    "$PYTHON" - "$work/browser-live.json" "$work/browser-checkpoint.json" <<'PY'
import json,sys
total=0
for filename, expected in zip(sys.argv[1:], (2, 5)):
    stats=json.load(open(filename))["stats"]
    assert stats["expected"] == expected and not any(stats[k] for k in ("unexpected", "skipped", "flaky")), stats
    total += stats["expected"]
print(f"Browser qualification: {total} passed, 0 skipped, 0 failed, 0 flaky")
PY
    # Reuse the actual isolated node/index/API, not a new cluster or mock source.
    # H5's money-checkpoint contract is unchanged; run this application check once.
    if [[ "${RUN_LANDING_DAG:-}" == 1 && -z "$h4_receipt" ]]; then
        echo "== landing: real node/index/API -> production static graph; start mining after browser baseline"
        (
            wait_for 180 "landing browser baseline" test -s "$work/start-landing-miner"
            exec "$MINER_BIN" --node-url "grpc://127.0.0.1:$RPC_PORT" --payout-address "$PAYOUT_ADDRESS" \
                --threads 2 --target-bps 1 --stats-port 0
        ) >>"$work/miner.log" 2>&1 &
        landing_miner=$!
        pids+=($landing_miner)
        (cd "$repo/ladning" && LIVE_DAG_API="http://127.0.0.1:$API_PORT" LIVE_DAG_SOCKET="http://127.0.0.1:$SOCKET_PORT" \
            LIVE_DAG_START_MINING="$work/start-landing-miner" node scripts/dag-browser-e2e.mjs)
        kill -TERM "$landing_miner"; wait "$landing_miner" 2>/dev/null || true
        echo "== Landing live BlockDAG browser PASS"
    fi
fi

if [[ -n "$h4_receipt" ]]; then
    echo "== H5 money checkpoint and restart PASS (browser run only if RUN_BROWSER=1)"
fi
echo "== PASS"

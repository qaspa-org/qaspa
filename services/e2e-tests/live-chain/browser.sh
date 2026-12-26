# Socket server, explorer builds and the Playwright live-chain suite, shared by run.sh and integrated.sh.
# Source after procs.sh (spawn, stop_pids) and after setting: services, work, pids (array), PYTHON, MINER_BIN, API_PORT, SOCKET_PORT, indexer_env (array).

# Optional native Linux path. Use the hash-locked socket venv's gunicorn, the same workers and explicit
# identity as Docker. Retain the process-group token; keep unrelated database, wallet and RPC env out.
socket_pid=""
if [[ -n "${LIVE_NATIVE_SOCKET_BIN:-}" ]]; then
    [[ "$(uname -s)" == Linux && "$LIVE_NATIVE_SOCKET_BIN" == /* && -f "$LIVE_NATIVE_SOCKET_BIN" && -x "$LIVE_NATIVE_SOCKET_BIN" ]] ||
        { echo "LIVE_NATIVE_SOCKET_BIN requires an absolute Linux socket venv gunicorn path" >&2; exit 2; }
fi

native_socket() {
    cd "$services/socket" || return 1
    exec env -i PATH="$PATH" LIVE_CHAIN_OWNER="$LIVE_CHAIN_OWNER" PYTHONDONTWRITEBYTECODE=1 \
        KASPAD_HOST_1="127.0.0.1:$1" EXPECTED_GENESIS_HASH="$EXPECTED_GENESIS_HASH" \
        ADDRESS_PROFILE="$LIVE_PROFILE" EXPECTED_NETWORK_NAME="$EXPECTED_NETWORK_NAME" \
        "$LIVE_NATIVE_SOCKET_BIN" -b "127.0.0.1:$SOCKET_PORT" -w 1 -k uvicorn.workers.UvicornWorker main:app --timeout 120
}

# start_socket_server <node rpc port>: loopback only. The native server is owned by procs.sh for cleanup.
start_socket_server() {
    if [[ -n "${LIVE_NATIVE_SOCKET_BIN:-}" ]]; then
        spawn native_socket "$1" >>"$work/socket-server.log" 2>&1
        socket_pid=$!
        pids+=("$socket_pid")
        return
    fi
    docker build -q -t qaspa-socket-live:dev "$services/socket" >/dev/null
    socket_container=$(docker run -d --rm --network host --no-healthcheck \
        -e KASPAD_HOST_1="127.0.0.1:$1" -e EXPECTED_GENESIS_HASH="$EXPECTED_GENESIS_HASH" \
        -e ADDRESS_PROFILE="$LIVE_PROFILE" -e EXPECTED_NETWORK_NAME="$EXPECTED_NETWORK_NAME" qaspa-socket-live:dev \
        gunicorn -b "127.0.0.1:$SOCKET_PORT" -w 1 -k uvicorn.workers.UvicornWorker main:app --timeout 120)
}

stop_socket_server() {
    if [[ -n "$socket_pid" ]]; then
        stop_pids "$socket_pid"
        socket_pid=""
    else
        docker rm -f "$socket_container" >/dev/null
        socket_container=""
    fi
}

socket_diagnostics() {
    if [[ -n "$socket_container" ]]; then
        docker logs "$socket_container" 2>&1 | tail -20
    else
        tail -20 "$work/socket-server.log"
    fi
}

# start_explorer <port> <api_port>: production build (the API URL is baked in at build time), then react-router-serve
start_explorer() {
    (cd "$services/explorer" && VITE_API_BASE="http://127.0.0.1:$2" VITE_SOCKET_URL="http://127.0.0.1:$SOCKET_PORT" \
        npm run build) >"$work/explorer-$1-build.log" 2>&1 || { tail -20 "$work/explorer-$1-build.log"; exit 1; }
    # copied under node_modules so the server bundle still resolves its dependencies; react-router-serve
    # finds build/client relative to its working directory
    local out="$services/explorer/node_modules/.live-explorer-$1"
    rm -rf "$out" && mkdir -p "$out" && cp -R "$services/explorer/build" "$out/build"
    spawn in_dir "$out" env HOST=127.0.0.1 PORT="$1" \
        "$services/explorer/node_modules/.bin/react-router-serve" build/server/index.js >"$work/explorer-$1.log" 2>&1
    pids+=($!)
}

# browser_tests <phase> [playwright args]: the live-chain spec against the explorer on 5174 (BROWSER_PORT)
# Uses PAYOUT_ADDRESS, live_money and h4_receipt; results in $work/browser-<phase>.json.
browser_tests() {
    local phase=$1; shift
    (cd "$services/explorer" && CI=1 TEST_BASE_URL="http://127.0.0.1:${BROWSER_PORT:-5174}" \
        LIVE_PAYOUT_ADDRESS="$PAYOUT_ADDRESS" LIVE_API_URL="http://127.0.0.1:$API_PORT" \
        LIVE_WRONG_CHAIN_BASE_URL="http://127.0.0.1:${WRONG_BROWSER_PORT:-5175}" LIVE_MONEY="${live_money:-}" \
        LIVE_H4_RECEIPT="${h4_receipt:-}" LIVE_START_MINING="$work/start-browser-miner" \
        LIVE_SHOTS_DIR="${LIVE_SHOTS_DIR:-}" LIVE_PHASE="$phase" LIVE_OUTAGE_DIR="${LIVE_OUTAGE_DIR:-}" \
        LIVE_OUTAGE_SHOTS_DIR="${LIVE_OUTAGE_SHOTS_DIR:-}" \
        PLAYWRIGHT_JSON_OUTPUT_FILE="$work/browser-$phase.json" \
        npx playwright test tests/e2e/live-chain.spec.ts --workers=1 --retries=0 --forbid-only --reporter=line,json "$@") \
        || { socket_diagnostics; tail -20 "$work/indexer.log"; curl -sS "http://127.0.0.1:$API_PORT/ready" || true; return 1; }
}

# miner_after_baseline <node rpc port>: (spawned) waits for the live browser's initial balance, then mines
miner_after_baseline() {
    wait_for 120 "browser baseline" test -s "$work/start-browser-miner" || exit 1
    exec "$MINER_BIN" --node-url "grpc://127.0.0.1:$1" --payout-address "$PAYOUT_ADDRESS" \
        --threads 2 --target-bps 1 --stats-port 0
}

# browser_qualification <node rpc port>: live socket-hint tests while real mining resumes, then the money/UI tests at
# a closed, verified checkpoint. The indexer must already be running. Prints the executed browser test counts.
browser_qualification() {
    local rpc_port=$1
    # Start real mining only when a live browser has captured its initial balance.
    rm -f "$work/start-browser-miner"
    spawn miner_after_baseline "$rpc_port" >>"$work/miner.log" 2>&1
    local browser_miner=$!
    pids+=($browser_miner)
    local live_pattern='socket block hints refresh|missed real socket hints recover|explicit reload after missed socket hints|dashboard indexed supply follows'
    browser_tests live --grep "$live_pattern"
    stop_pids "$browser_miner"

    # The prior CI failure occurred because the exact money test raced the live miner and /ready correctly returned 503.
    # Stop funding, require the actual selected-chain cursor and a successful readiness response, then verify the UI.
    (cd "$services/indexer" && "${indexer_env[@]}" INDEXER_LIVE_RPC="127.0.0.1:$rpc_port" \
        "$PYTHON" -c "from tests import live_check; live_check.wait_caught_up(timeout=300)") \
        || { tail -40 "$work/indexer.log"; exit 1; }
    wait_for 60 "verified index after live events" curl -fsS "http://127.0.0.1:$API_PORT/ready" \
        || { curl -sS "http://127.0.0.1:$API_PORT/ready"; tail -40 "$work/indexer.log"; exit 1; }
    browser_tests checkpoint --grep-invert "$live_pattern|selected-chain state|only source is lagging|restarts under an open page"
    "$PYTHON" - "$work/browser-live.json" "$work/browser-checkpoint.json" <<'PY'
import json,sys
total=0
for filename, expected in zip(sys.argv[1:], (4, 6)):
    stats=json.load(open(filename))["stats"]
    assert stats["expected"] == expected and not any(stats[k] for k in ("unexpected", "skipped", "flaky")), stats
    total += stats["expected"]
print(f"Browser qualification: {total} passed, 0 skipped, 0 failed, 0 flaky")
PY
}

# browser_outage: one open explorer page through a node restart, an API restart and a socket server restart (the
# Playwright test "restarts under an open page"). The test asks for each step through files in LIVE_OUTAGE_DIR; the
# caller defines outage_node_stop, outage_node_start, outage_api_stop, outage_api_start and outage_socket_restart.
browser_outage() {
    local dir="$work/outage" step pw status
    rm -rf "$dir" && mkdir -p "$dir"
    LIVE_OUTAGE_DIR="$dir" browser_tests outage --grep "restarts under an open page" &
    pw=$!
    while kill -0 "$pw" 2>/dev/null; do
        for step in node-stop node-start api-stop api-start socket-restart; do
            if [ -e "$dir/$step.request" ] && [ ! -e "$dir/$step.done" ]; then
                echo "   outage step: $step"
                "outage_${step//-/_}" || { kill "$pw" 2>/dev/null; wait "$pw" 2>/dev/null; return 1; }
                touch "$dir/$step.done"
            fi
        done
        sleep 0.5
    done
    status=0
    wait "$pw" || status=$?
    [ "$status" = 0 ] || return "$status"
    "$PYTHON" - "$work/browser-outage.json" <<'PY'
import json,sys
stats=json.load(open(sys.argv[1]))["stats"]
assert stats["expected"] == 1 and not any(stats[k] for k in ("unexpected", "skipped", "flaky")), stats
print("Browser outage: 1 passed, 0 skipped, 0 failed, 0 flaky")
PY
}

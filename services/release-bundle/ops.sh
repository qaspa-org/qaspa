# Sourced by the RUNBOOK.md steps: the documented single-host layout, the loopback topology and three helpers.
# Non-secret. Requires QASPA_HOME (the operator state directory; never inside the bundle).
: "${QASPA_HOME:?set QASPA_HOME to the operator state directory}"
B=$QASPA_HOME/bundle                 # the verified, read-only release bundle
RUN=$QASPA_HOME/run                  # pid files
LOGS=$QASPA_HOME/logs                # every service log; preserve on incident
BACKUPS=$QASPA_HOME/backups          # PostgreSQL dumps and service configuration copies (never wallet files)
NODE_RPC=127.0.0.1:16610             # gRPC: indexer, API, Socket.IO, miner, preflight
NODE_BORSH=127.0.0.1:17610           # wRPC Borsh: the wallet CLI
NODE_P2P=127.0.0.1:16611             # P2P; may be public in a multi-node topology, loopback in the single-host demo
API_URL=http://127.0.0.1:8080        # must match HOST/PORT in services.env and the Explorer build (release-manifest.json)
SOCKET_HOST=127.0.0.1
SOCKET_PORT=8081
EXPLORER_HOST=127.0.0.1
EXPLORER_PORT=3000
PY_INDEXER=$QASPA_HOME/venv-indexer/bin/python
export PYTHONDONTWRITEBYTECODE=1     # the bundle is read-only; Python must not try to write caches into it
# --enable-unsynced-mining: a lone controlled devnet node has no synced peer to follow (preflight override
# `unsynced-mining`). Omit it once the node follows other synced nodes.
NODE_ARGS=(--pq-devnet --utxoindex --enable-unsynced-mining --disable-upnp --nodnsseed --appdir="$QASPA_HOME/node"
    --rpclisten="$NODE_RPC" --rpclisten-borsh="$NODE_BORSH" --listen="$NODE_P2P")

# load_services_env: export services.env (mode 600; holds the database credentials) into this shell only
load_services_env() { set -a; . "$QASPA_HOME/services.env"; set +a; }

# start_service <name> <workdir> <command...>: detached, logs appended to $LOGS/<name>.log, pid in $RUN/<name>.pid
start_service() {
    local name=$1 dir=$2
    shift 2
    if [ -f "$RUN/$name.pid" ] && kill -0 "$(cat "$RUN/$name.pid")" 2>/dev/null; then
        echo "$name is already running (pid $(cat "$RUN/$name.pid"))" >&2
        return 1
    fi
    (cd "$dir" && exec setsid nohup "$@" >>"$LOGS/$name.log" 2>&1 </dev/null) &
    echo $! >"$RUN/$name.pid"
    echo "started $name pid $!"
}

# stop_service <name> [seconds] [kill]: SIGTERM, wait; refuses to report success while the process still runs.
# `kill` escalates to SIGKILL after the wait; only for the stateless Explorer server (see RUNBOOK.md §4.5).
stop_service() {
    local name=$1 t=${2:-60} escalate=${3:-} pid
    [ -f "$RUN/$name.pid" ] || { echo "$name: no pid file" >&2; return 0; }
    pid=$(cat "$RUN/$name.pid")
    kill -TERM "$pid" 2>/dev/null || true
    for _ in $(seq "$t"); do
        kill -0 "$pid" 2>/dev/null || { rm -f "$RUN/$name.pid"; echo "stopped $name"; return 0; }
        sleep 1
    done
    if [ "$escalate" = kill ]; then
        kill -KILL "$pid" 2>/dev/null || true
        rm -f "$RUN/$name.pid"
        echo "stopped $name with SIGKILL after ${t}s (stateless)"
        return 0
    fi
    echo "$name (pid $pid) did not stop within ${t}s; inspect $LOGS/$name.log before kill -KILL $pid" >&2
    return 1
}

# wait_until <seconds> <description> <command...>
wait_until() {
    local t=$1 d=$2
    shift 2
    for _ in $(seq "$t"); do "$@" >/dev/null 2>&1 && return 0; sleep 1; done
    echo "timeout after ${t}s waiting for $d" >&2
    return 1
}

# node_dag: "<network> <blockCount> <virtualDaaScore> <pruningPointHash>" from the node itself (not from the index)
node_dag() {
    (cd "$B/services/indexer" && INDEXER_LIVE_RPC=$NODE_RPC "$PY_INDEXER" -c 'from tests.live_check import rpc
d = rpc("getBlockDagInfoRequest")["getBlockDagInfoResponse"]
assert not d.get("error"), d
print(d["networkName"], d["blockCount"], d["virtualDaaScore"], d["pruningPointHash"])')
}

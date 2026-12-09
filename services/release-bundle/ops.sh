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

# proc_identity <pid>: "<boot id> <start time in clock ticks>" of that live process (Linux /proc), else fails.
# Within one boot a pid and its start time name exactly one process, so a reused pid has another start time.
proc_identity() {
    local stat boot
    case $1 in '' | *[!0-9]*) return 1 ;; esac
    stat=$(cat "/proc/$1/stat" 2>/dev/null) && boot=$(cat /proc/sys/kernel/random/boot_id) || return 1
    set -- ${stat##*") "}   # the fields after "(comm)"; comm may contain spaces
    echo "$boot ${20}"    # field 22, starttime
}

# service_state <name>: whether $RUN/<name>.pid names the process start_service started (identity in <name>.id).
#   running     the same process: same boot, same pid, same start time
#   stopped     no pid file, or a stale one: the process is gone, the host rebooted, or the pid now names another process
#   unverified  a live pid without a matching identity record (e.g. written by hand or an older ops.sh); never signalled
service_state() {
    local name=$1 pid now
    [ -f "$RUN/$name.pid" ] || { echo stopped; return 0; }
    [ -r /proc/sys/kernel/random/boot_id ] || { echo unverified; return 0; }
    pid=$(cat "$RUN/$name.pid")
    now=$(proc_identity "$pid") || { echo stopped; return 0; }
    # shellcheck disable=SC2046  # split on purpose: name pid boot start
    set -- $(cat "$RUN/$name.id" 2>/dev/null)
    if [ "$#" != 4 ] || [ "$1" != "$name" ] || [ "$2" != "$pid" ]; then
        echo unverified
    elif [ "$3 $4" = "$now" ]; then
        echo running
    else
        echo stopped
    fi
}

# start_service <name> <workdir> <command...>: detached, logs appended to $LOGS/<name>.log, pid in $RUN/<name>.pid and
# its identity in $RUN/<name>.id. A stale pid file is replaced; a running or unverified one is refused.
start_service() {
    local name=$1 dir=$2 pid id
    shift 2
    case $(service_state "$name") in
        running) echo "$name is already running (pid $(cat "$RUN/$name.pid"))" >&2; return 1 ;;
        unverified)
            echo "$name: $RUN/$name.pid names live pid $(cat "$RUN/$name.pid") that this instance cannot verify as its" \
                "$name; refusing to start a second copy (check it with ps -fp; remove the pid file only once it is not $name)" >&2
            return 1 ;;
    esac
    rm -f "$RUN/$name.pid" "$RUN/$name.id"
    # fd 9 is pilot.sh's lifecycle lock: a service must not inherit (and so hold) it
    (cd "$dir" && exec setsid nohup "$@" >>"$LOGS/$name.log" 2>&1 </dev/null 9>&-) &
    pid=$!
    if id=$(proc_identity "$pid"); then echo "$name $pid $id" >"$RUN/$name.id"; fi
    echo "$pid" >"$RUN/$name.pid"
    echo "started $name pid $pid"
}

# stop_service <name> [seconds] [kill]: SIGTERM, wait; refuses to report success while the process still runs.
# `kill` escalates to SIGKILL after the wait; only for the stateless Explorer server (see RUNBOOK.md §4.5).
# Only a verified process (service_state running) is ever signalled; a stale pid file is removed, an unverified one kept.
stop_service() {
    local name=$1 t=${2:-60} escalate=${3:-} pid
    [ -f "$RUN/$name.pid" ] || { echo "$name: no pid file" >&2; return 0; }
    pid=$(cat "$RUN/$name.pid")
    case $(service_state "$name") in
        stopped)
            rm -f "$RUN/$name.pid" "$RUN/$name.id"
            echo "$name: not running (stale pid $pid: process gone, host restarted or pid reused); nothing signalled"
            return 0 ;;
        unverified)
            echo "$name: pid $pid is alive but not verifiably the $name this instance started; nothing signalled" \
                "(check it with ps -fp $pid)" >&2
            return 1 ;;
    esac
    kill -TERM "$pid" 2>/dev/null || true
    for _ in $(seq "$t"); do
        [ "$(service_state "$name")" = running ] || { rm -f "$RUN/$name.pid" "$RUN/$name.id"; echo "stopped $name"; return 0; }
        sleep 1
    done
    if [ "$escalate" = kill ]; then
        [ "$(service_state "$name")" = running ] && kill -KILL "$pid" 2>/dev/null || true
        rm -f "$RUN/$name.pid" "$RUN/$name.id"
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

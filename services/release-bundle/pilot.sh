#!/usr/bin/env bash
# Persistent services launcher for the closed shared pilot (PILOT.md): PostgreSQL check, migrations, indexer, API,
# Socket.IO and Explorer against node endpoints taken from $QASPA_HOME/pilot.env. It never starts, stops or writes
# to a node, a miner or a wallet; the node/miner lifecycle belongs to the C/N launcher (pilot_harness.sh is only the
# CI stand-in).
#
#   pilot.sh configure           write the pilot node endpoints into services.env (previous copy kept), static preflight
#   pilot.sh start               preflight -> migrate -> indexer -> caught up -> API -> /ready -> Socket.IO -> Explorer
#   pilot.sh stop                Explorer, Socket.IO, API, indexer (reverse order); state is kept
#   pilot.sh status              processes, nodes, /ready checks and coverage, cursor vs sink, socket, Explorer
#                                (exit 0 only when every service runs and /ready is ready)
#   pilot.sh logs [NAME] [LINES] the tail of one service log, or of every log
#   pilot.sh reset INSTANCE      services only: typed confirmation, pg_dump + diagnostics, then an empty service
#                                database (schema and cursor gone). Never touches nodes, wallets or backups.
#
# Requires QASPA_HOME (RUNBOOK.md layout: verified bundle, venvs, services.env) and $QASPA_HOME/pilot.env.
set -euo pipefail
. "$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/ops.sh"
PILOT_ENV=$QASPA_HOME/pilot.env
[ -f "$PILOT_ENV" ] || { echo "missing $PILOT_ENV (copy $B/services/release-bundle/pilot.env.example)" >&2; exit 2; }
. "$PILOT_ENV"
: "${PILOT_INSTANCE:?}" "${PILOT_NODE1_RPC:?}" "${PILOT_NODE1_BORSH:?}" "${PILOT_NODE2_RPC:?}" "${PILOT_NODE3_RPC:?}" \
    "${PILOT_NODE1_APPDIR:?}"
LOGS=${PILOT_LOGS:-$LOGS}
NODE_RPC=$PILOT_NODE1_RPC
NODE_BORSH=$PILOT_NODE1_BORSH
SERVICES=(indexer api socket explorer)
# What preflight checks statically for node 1: profile flag, its dedicated appdir and loopback RPC. The node's full
# command line is the C/N launcher's; preflight checks every configured node's identity live.
PREFLIGHT_NODE=(--pq-devnet --appdir="$PILOT_NODE1_APPDIR" --rpclisten="$PILOT_NODE1_RPC"
    --rpclisten-borsh="$PILOT_NODE1_BORSH")
mkdir -p "$RUN" "$LOGS" "$BACKUPS"

die() { echo "pilot: $*" >&2; exit 1; }
running() { [ -f "$RUN/$1.pid" ] && kill -0 "$(cat "$RUN/$1.pid")" 2>/dev/null; }
stamp() { date -u +%Y%m%dT%H%M%SZ; }
indexer_py() { (cd "$B/services/indexer" && INDEXER_LIVE_RPC=$NODE_RPC "$PY_INDEXER" "$@"); }
preflight() {
    "$PY_INDEXER" -B "$B/services/release-bundle/preflight.py" --bundle "$B" --env "$QASPA_HOME/services.env" "$@" \
        -- "${PREFLIGHT_NODE[@]}"
}
node_lines() {
    printf 'KASPAD_HOST_1=%s\nKASPAD_HOST_2=%s\nKASPAD_HOST_3=%s\nKASPAD_RPC_ADDRESS=%s\n' \
        "$PILOT_NODE1_RPC" "$PILOT_NODE2_RPC" "$PILOT_NODE3_RPC" "$PILOT_NODE1_RPC"
}
configured() { diff <(grep -E '^(KASPAD_HOST_[0-9]+|KASPAD_RPC_ADDRESS)=' "$QASPA_HOME/services.env" | sort) \
    <(node_lines | sort) >/dev/null; }

cmd_configure() {
    local tmp
    umask 077
    tmp=$(mktemp "$QASPA_HOME/.services.env.XXXXXX")
    { grep -vE '^(KASPAD_HOST_[0-9]+|KASPAD_RPC_ADDRESS)=' "$QASPA_HOME/services.env"; node_lines; } >"$tmp"
    if cmp -s "$tmp" "$QASPA_HOME/services.env"; then
        rm -f "$tmp"
        echo "services.env already uses the pilot node endpoints"
    else
        cp -p "$QASPA_HOME/services.env" "$BACKUPS/services-$(stamp).env"
        mv "$tmp" "$QASPA_HOME/services.env"
        echo "services.env now uses the pilot node endpoints (previous copy in $BACKUPS)"
    fi
    preflight --static-only
}

# caught_up SECONDS: the indexer stored a cursor on node 1's chain within the /ready lag bound of node 1's virtual
caught_up() {
    indexer_py - "$1" "${READY_MAX_DAA_LAG:-600}" <<'PY'
import sys, time
from helper import KeyValueStore
from tests.live_check import rpc
timeout, bound = int(sys.argv[1]), int(sys.argv[2])
deadline, last = time.monotonic() + timeout, None
while time.monotonic() < deadline:
    try:
        cursor = KeyValueStore.get("vspc_last_start_hash")
        if cursor:
            block = rpc("getBlockRequest", {"hash": cursor, "includeTransactions": False})["getBlockResponse"]
            virtual = int(rpc("getBlockDagInfoRequest")["getBlockDagInfoResponse"]["virtualDaaScore"])
            if not block.get("error"):
                last = virtual - int(block["block"]["header"]["daaScore"])
                if 0 <= last <= bound:
                    print(f"indexer cursor {cursor} is {last} DAA behind node 1's virtual (bound {bound})")
                    sys.exit(0)
    except Exception:  # tables appear with the first batch; the node may be busy
        pass
    time.sleep(2)
sys.exit(f"indexer not caught up within {timeout}s (last lag {last})")
PY
}

cmd_start() {
    local offset
    load_services_env
    configured || die "services.env does not use the pilot node endpoints: run \`pilot.sh configure\`"
    echo "== PostgreSQL"
    PGCONNECT_TIMEOUT=5 psql "$DATABASE_URL" -tAc 'SELECT 1' >/dev/null || die "PostgreSQL is unreachable"
    echo "== nodes (C/N launcher): every configured node serves the bundle Genesis; preflight"
    wait_until 120 "node 1 gRPC on $NODE_RPC" node_dag
    preflight
    echo "== schema"
    MIGRATIONS_DIR="$B/services/migrations" "$B/services/bin/api" migrate >>"$LOGS/migrate.log" 2>&1 \
        || { tail -20 "$LOGS/migrate.log" >&2; die "migration failed"; }
    echo "schema $(psql "$DATABASE_URL" -tAc 'SELECT max(version_id) FROM goose_db_version WHERE is_applied')"
    echo "== indexer"
    if running indexer; then
        echo "indexer already running (pid $(cat "$RUN/indexer.pid"))"
    else
        offset=$(stat -c %s "$LOGS/indexer.log" 2>/dev/null || echo 0)
        start_service indexer "$B/services/indexer" "$PY_INDEXER" main.py
        # The indexer uses only a synced node: its newest block (sink) must be recent (< ~10 min). On a pilot whose
        # miner has been stopped longer than that it waits ("lagging") until mining resumes.
        # "Indexer loop ready." follows the identity check: Genesis on a fresh index, the stored chain on resume.
        wait_until "${PILOT_INDEXER_START_SECONDS:-300}" "indexer identity check on a synced node" bash -c \
            "tail -c +$((offset + 1)) '$LOGS/indexer.log' | grep -q 'Indexer loop ready\.'" || {
            tail -c +$((offset + 1)) "$LOGS/indexer.log" | grep 'No usable kaspad' | tail -1 >&2
            die "the indexer found no synced node; is the miner running? (the indexer keeps waiting; \`pilot.sh stop\` ends it)"
        }
    fi
    caught_up "${PILOT_CATCHUP_SECONDS:-1800}"
    echo "== API and readiness"
    running api && echo "api already running (pid $(cat "$RUN/api.pid"))" || start_service api "$QASPA_HOME" "$B/services/bin/api"
    wait_until 60 "API /ping" curl -fsS "$API_URL/ping"
    wait_until 300 "API /ready" curl -fsS "$API_URL/ready"
    echo "== Socket.IO and Explorer"
    running socket && echo "socket already running (pid $(cat "$RUN/socket.pid"))" ||
        start_service socket "$B/services/socket" env -u SQL_URI -u DATABASE_URL KASPAD_HOST_1="$NODE_RPC" \
            "$QASPA_HOME/venv-socket/bin/gunicorn" -b "$SOCKET_HOST:$SOCKET_PORT" -w 1 \
            -k uvicorn.workers.UvicornWorker main:app --timeout 120
    wait_until 60 "Socket.IO server" curl -fsS "http://$SOCKET_HOST:$SOCKET_PORT/docs"
    running explorer && echo "explorer already running (pid $(cat "$RUN/explorer.pid"))" ||
        start_service explorer "$QASPA_HOME/explorer" env HOST="$EXPLORER_HOST" PORT="$EXPLORER_PORT" \
            "$QASPA_HOME/explorer/node_modules/.bin/react-router-serve" build/server/index.js
    wait_until 60 "Explorer" curl -fsS "http://$EXPLORER_HOST:$EXPLORER_PORT/"
    echo "== started $PILOT_INSTANCE"
    cmd_status
}

cmd_stop() {
    stop_service explorer 15 kill   # stateless; see RUNBOOK.md 4.5
    local s
    for s in socket api indexer; do stop_service "$s" 120; done
    echo "services of $PILOT_INSTANCE stopped; nodes, the service database, wallets and backups are untouched"
}

cmd_status() {
    local s pid rc=0
    echo "instance $PILOT_INSTANCE (QASPA_HOME $QASPA_HOME)"
    printf '  %-16s %-8s %-8s %s\n' process pid state rss_mib
    for s in "${SERVICES[@]}" $(cd "$RUN" && ls -- *.pid 2>/dev/null | sed 's/\.pid$//' | grep -vxE 'indexer|api|socket|explorer'); do
        pid=$(cat "$RUN/$s.pid" 2>/dev/null || echo -)
        if running "$s"; then
            printf '  %-16s %-8s %-8s %s\n' "$s" "$pid" running "$(ps -o rss= -p "$pid" | awk '{printf "%.0f", $1 / 1024}')"
        else
            printf '  %-16s %-8s %-8s\n' "$s" "$pid" stopped
            case " ${SERVICES[*]} " in *" $s "*) rc=1 ;; esac
        fi
    done
    load_services_env
    indexer_py - "$API_URL" "http://$SOCKET_HOST:$SOCKET_PORT" "http://$EXPLORER_HOST:$EXPLORER_PORT" \
        "$PILOT_NODE1_RPC" "$PILOT_NODE2_RPC" "$PILOT_NODE3_RPC" <<'PY' || rc=1
import json, sys, urllib.error, urllib.request
from tests.live_check import dag_at, rpc_at
api, socket_url, explorer, *nodes = sys.argv[1:]
ok = True
def get(url):
    try:
        with urllib.request.urlopen(url, timeout=10) as r:
            return r.status, r.read().decode(errors="replace")
    except urllib.error.HTTPError as e:
        return e.code, e.read().decode(errors="replace")
    except Exception as e:
        return None, f"{type(e).__name__}: {e}"
virtual = {}
for i, node in enumerate(nodes, 1):
    try:
        d = dag_at(node)
        virtual[i] = int(d["virtualDaaScore"])
        print(f"  node {i} {node}: {d['networkName']} blocks {d['blockCount']} virtual_daa {d['virtualDaaScore']} "
              f"pruning_point {d['pruningPointHash'][:16]}")
    except Exception as e:
        ok = False
        print(f"  node {i} {node}: UNREACHABLE ({type(e).__name__})")
code, body = get(f"{api}/ready")
try:
    ready = json.loads(body)
except ValueError:
    ready = None
if not ready:
    ok = False
    print(f"  /ready: no answer ({code} {body[:120]})")
else:
    c = ready.get("coverage", {})
    ok &= ready.get("status") == "ready"
    print(f"  /ready: {ready.get('status')} checks {json.dumps(ready.get('checks'), sort_keys=True)}")
    print(f"  coverage: history_from_genesis {c.get('history_from_genesis')} start {c.get('history_start_hash')} "
          f"network {c.get('network_name')} views {json.dumps(c.get('views'), sort_keys=True)}")
    cursor = c.get("cursor")
    if cursor and 1 in virtual:
        r = rpc_at(nodes[0], "getVirtualSelectedParentChainFromBlockRequest",
                   {"startHash": cursor, "includeAcceptedTransactionIds": False})["getVirtualSelectedParentChainFromBlockResponse"]
        behind = "error " + str(r["error"]) if r.get("error") else len(r.get("addedChainBlockHashes") or [])
        print(f"  cursor {cursor} daa {c.get('cursor_daa_score')}; node 1 virtual daa {virtual[1]}; "
              f"chain blocks between cursor and node 1 sink: {behind}" + (" (cursor is the sink)" if behind == 0 else ""))
code, body = get(f"{socket_url}/ws/socket.io/?EIO=4&transport=polling")
alive = code == 200 and '"sid"' in body
ok &= alive
print(f"  socket.io: {'handshake ok' if alive else f'NO HANDSHAKE ({code})'}")
code, _ = get(f"{explorer}/")
ok &= code == 200
print(f"  explorer: HTTP {code}")
sys.exit(0 if ok else 1)
PY
    [ $rc = 0 ] && echo "STATUS=OK $PILOT_INSTANCE" || echo "STATUS=DEGRADED $PILOT_INSTANCE"
    return $rc
}

cmd_logs() {
    local name=${1:-} lines=${2:-100} f
    if [ -n "$name" ]; then
        tail -n "$lines" "$LOGS/$name.log"
        return
    fi
    for f in "$LOGS"/*.log; do
        [ -f "$f" ] || continue
        echo "==> $f ($(du -h "$f" | cut -f1))"
        tail -n 20 "$f"
    done
}

cmd_reset() {
    local name=${1:-} typed s keep server client dump
    [ "$name" = "$PILOT_INSTANCE" ] || die "usage: pilot.sh reset $PILOT_INSTANCE (the instance in $PILOT_ENV)"
    for s in "${SERVICES[@]}" indexer-restored; do
        running "$s" && die "$s is running; run \`pilot.sh stop\` first (reset refuses while services run)"
    done
    cat <<EOF
Reset of the SERVICES side of instance $PILOT_INSTANCE:
  - first a pg_dump of its service database into $BACKUPS, logs and diagnostics into $QASPA_HOME/reset-*;
  - then its service database is emptied (schema, index rows and cursor); \`pilot.sh start\` re-indexes from Genesis.
Untouched: node data directories, wallets and wallet backups, $BACKUPS.
This is not a chain reset. A chain reset is the owner's coordinated step (C/N launcher, every pilot node); after it,
every wallet must reconcile its operations and history against the new chain before any further payment.
EOF
    printf 'Type the instance name to confirm: '
    read -r typed || true
    [ "$typed" = "$PILOT_INSTANCE" ] || die "confirmation did not match; nothing changed"
    load_services_env
    umask 077
    keep=$QASPA_HOME/reset-$PILOT_INSTANCE-$(stamp)
    mkdir -p "$keep"
    cp -a "$LOGS" "$keep/logs"
    cp -a "$RUN" "$keep/run"
    cp -p "$QASPA_HOME/services.env" "$PILOT_ENV" "$keep/"
    for s in 1 2 3; do
        eval "echo node $s \$PILOT_NODE${s}_RPC"
        (eval "NODE_RPC=\$PILOT_NODE${s}_RPC"; node_dag) 2>&1 || true
    done >"$keep/nodes.txt"
    psql "$DATABASE_URL" -tAc "SELECT key || '=' || value FROM vars ORDER BY key" >"$keep/vars.txt" 2>&1 || true
    psql "$DATABASE_URL" -tAc "SELECT max(version_id) FROM goose_db_version WHERE is_applied" >"$keep/schema.txt" 2>&1 || true
    server=$(psql "$DATABASE_URL" -tAc 'SHOW server_version_num')
    client=$(pg_dump --version | sed -E 's/.* ([0-9]+)\..*/\1/')
    [ "$client" -ge "$((server / 10000))" ] || die "pg_dump $client is older than server $server; nothing changed"
    dump=$BACKUPS/qaspa-$PILOT_INSTANCE-pre-reset-$(stamp).dump
    pg_dump --format=custom --file="$dump" "$DATABASE_URL"
    pg_restore --list "$dump" >/dev/null || die "the pre-reset dump is unreadable; nothing changed"
    echo "pre-reset dump $dump ($(stat -c %s "$dump") bytes); diagnostics in $keep"
    psql "$DATABASE_URL" -v ON_ERROR_STOP=1 -q -c 'DROP SCHEMA public CASCADE' -c 'CREATE SCHEMA public'
    printf 'reset of %s services at %s; pre-reset dump %s\n' "$PILOT_INSTANCE" "$(stamp)" "$dump" >"$keep/RESET.txt"
    echo "RESET=DONE $PILOT_INSTANCE: service database emptied; run \`pilot.sh start\` to re-index from Genesis"
}

case "${1:-}" in
    configure) cmd_configure ;;
    start) cmd_start ;;
    stop) cmd_stop ;;
    status) cmd_status ;;
    logs) shift; cmd_logs "$@" ;;
    reset) shift; cmd_reset "$@" ;;
    *) sed -n '2,16p' "$0" >&2; exit 2 ;;
esac

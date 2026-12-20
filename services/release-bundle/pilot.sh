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
#                                database (schema and cursor gone), only while no indexer of any installation holds
#                                its writer lock and no other session is connected when checked (a sample, not an
#                                admission lock; PILOT.md §4). Never touches nodes, wallets or backups.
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
# a service runs only when its pid file names the very process start_service started (ops.sh service_state)
running() { [ "$(service_state "$1")" = running ]; }
# lifecycle_lock: configure, start, stop and reset of this instance are serialized (one lock per QASPA_HOME); a second
# command is refused, never queued. The lock is held on fd 9 until this command exits; services never inherit it.
lifecycle_lock() {
    command -v flock >/dev/null || die "flock (util-linux) is required"
    local open
    # Only start and stop run for the upgrade operation itself, under its lock holder (upgrade plan 4.8): the holder
    # keeps pilot.lock, so they skip flock; configure and reset never do.
    if [ -n "${QASPA_UPGRADE_OP:-}" ] && { [ "${1:-}" = start ] || [ "${1:-}" = stop ]; }; then
        if ! open=$(upgrade_open) && [ -f "$QASPA_HOME/upgrades/$QASPA_UPGRADE_OP/state.json" ]; then
            if [ -z "$(python3.11 -I -c 'import json, sys; print(json.load(open(sys.argv[1])).get("state") == "RETURNED" or "")' \
                "$QASPA_HOME/upgrades/$QASPA_UPGRADE_OP/state.json")" ]; then
                return 0   # the holder of this operation is alive and holds pilot.lock
            fi
        fi
    fi
    exec 9>>"$QASPA_HOME/pilot.lock"
    flock -n 9 || die "another pilot.sh configure/start/stop/reset of $PILOT_INSTANCE is running; nothing changed"
    # an unfinished upgrade operation owns the instance until it is recovered (upgrade plan 4.8)
    if open=$(upgrade_open); then
        die "upgrade operation ${open% *} is ${open#* }, not finished; nothing changed. Close it first:" \
            "python3.11 -I -B $QASPA_HOME/upgrades/${open% *}/tool/upgrade.py recover --home $QASPA_HOME ${open% *}"
    fi
}
# require_stopped: every service of this instance is verifiably stopped (an unverified pid file also refuses)
require_stopped() {
    local s state
    for s in "${SERVICES[@]}" indexer-restored; do
        state=$(service_state "$s")
        [ "$state" = stopped ] || die "$s is $state; run \`pilot.sh stop\` first (reset refuses while services run)"
    done
}
stamp() { date -u +%Y%m%dT%H%M%SZ; }
# The database a reset would empty, as the server names it: name, oid, server address and port. A reset dumps and
# empties only the database it showed in its confirmation.
DB_TARGET_SQL="current_database() || ' (oid ' || (SELECT oid FROM pg_database WHERE datname = current_database())
    || ') on ' || coalesce(host(inet_server_addr()), 'local socket') || ':' || coalesce(inet_server_port()::text, '-')"
# services/indexer/rust/database/src/client.rs WRITER_LOCK_ID (0x7161737061_00): every running indexer holds it on its database
WRITER_LOCK_ID=124663362511104
# Goose lock.DefaultLockID, acquired by each api migrate session (services/api/cmd/api/migrate.go).
MIGRATION_LOCK_ID=4097083626
# db_exclusive_sql: SQL that fails ("reset refused: ...") unless the database is still the confirmed :'target',
# neither an indexer nor a migration holds its lock, and no other session uses it. The reset transaction holds
# both locks from before the dump until DDL commit/rollback, excluding cooperating writers for the whole window.
db_exclusive_sql() {
    cat <<SQL
SELECT set_config('qaspa.reset_target', :'target', true);
DO \$\$
DECLARE other text;
BEGIN
    IF $DB_TARGET_SQL IS DISTINCT FROM current_setting('qaspa.reset_target') THEN
        RAISE EXCEPTION 'reset refused: the database is now %, not the confirmed %', $DB_TARGET_SQL,
            current_setting('qaspa.reset_target');
    END IF;
    IF NOT pg_try_advisory_xact_lock($WRITER_LOCK_ID) THEN
        RAISE EXCEPTION 'reset refused: an indexer holds the writer lock of this database (another installation or a separately started indexer)';
    END IF;
    IF NOT pg_try_advisory_xact_lock($MIGRATION_LOCK_ID) THEN
        RAISE EXCEPTION 'reset refused: a migration holds the migration lock of this database';
    END IF;
    FOR attempt IN 1..50 LOOP  -- up to 5 s: a session that just closed (this reset's own dump) may still be listed
        PERFORM pg_stat_clear_snapshot();
        SELECT string_agg(format('pid %s %s from %s %s', pid, usename, coalesce(host(client_addr), 'local socket'),
                                 coalesce(nullif(application_name, ''), '-')), '; ' ORDER BY pid) INTO other
            FROM pg_stat_activity
            WHERE datname = current_database() AND pid <> pg_backend_pid() AND backend_type = 'client backend';
        EXIT WHEN other IS NULL;
        PERFORM pg_sleep(0.1);
    END LOOP;
    IF other IS NOT NULL THEN
        RAISE EXCEPTION 'reset refused: other sessions use this database (another installation?): %', other;
    END IF;
END
\$\$;
SQL
}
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
    lifecycle_lock configure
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

# caught_up SECONDS PID: the indexer stored a cursor on node 1's chain within the /ready lag bound of node 1's virtual;
# fails at once when the indexer process PID exits. SECONDS is a hard deadline for the whole probe: a database read
# blocked on a lock or a stuck RPC is ended by SIGALRM (default action), so start never holds the lifecycle lock longer.
caught_up() {
    indexer_py - "$1" "${READY_MAX_DAA_LAG:-600}" "$2" <<'PY'
import os, signal, sys, time
timeout, bound, pid = int(sys.argv[1]), int(sys.argv[2]), sys.argv[3]
signal.signal(signal.SIGALRM, signal.SIG_DFL)
signal.alarm(max(timeout, 1))
from helper import KeyValueStore
from tests.live_check import rpc
deadline, last = time.monotonic() + timeout, None
while time.monotonic() < deadline:
    if not os.path.exists(f"/proc/{pid}"):
        sys.exit(f"indexer process {pid} exited while catching up (last lag {last})")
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

# indexer_failed LOG-OFFSET REASON: the process state, why it is not ready, the log of this start; then exit
indexer_failed() {
    local log
    log=$(tail -c +$(($1 + 1)) "$LOGS/indexer.log" 2>/dev/null || true)
    {
        echo "pilot: indexer $2; process: $(service_state indexer) (pid $(cat "$RUN/indexer.pid" 2>/dev/null || echo -))"
        grep -E 'No usable kaspad|No verified synced indexed node yet|Refusing kaspad' <<<"$log" | tail -2 || true
        echo "-- last lines of $LOGS/indexer.log since this start:"
        tail -n 40 <<<"$log"
    } >&2
    if grep -q 'No verified synced indexed node yet (lagging)' <<<"$log" && running indexer; then
        die "the indexer found no synced node; is the miner running? (the indexer keeps waiting; \`pilot.sh stop\` ends it)"
    fi
    running indexer && die "indexer $2 (it still runs; \`pilot.sh stop\` ends it)"
    die "indexer $2: the process exited; see the log above (database, schema or node identity)"
}

# indexer_ready LOG-OFFSET SECONDS: the identity check passed (the writer's READY marker,
# services/indexer/rust/indexer/src/markers.rs), or fail at once on process exit
indexer_ready() {
    local i
    for i in $(seq "$2"); do
        grep -qF 'Indexer writer ready: chain identity verified, indexing started.' < <(tail -c +$(($1 + 1)) "$LOGS/indexer.log") && return 0
        running indexer || indexer_failed "$1" "exited during startup"
        sleep 1
    done
    indexer_failed "$1" "passed no identity check within ${2}s"
}

cmd_start() {
    local offset
    lifecycle_lock start
    load_services_env
    configured || die "services.env does not use the pilot node endpoints: run \`pilot.sh configure\`"
    echo "== PostgreSQL"
    PGCONNECT_TIMEOUT=5 pg psql -tAc 'SELECT 1' >/dev/null || die "PostgreSQL is unreachable"
    echo "== nodes (C/N launcher): every configured node serves the bundle Genesis; preflight"
    wait_until 120 "node 1 gRPC on $NODE_RPC" node_dag
    preflight
    echo "== schema"
    MIGRATIONS_DIR="$B/services/migrations" "$B/services/bin/api" migrate >>"$LOGS/migrate.log" 2>&1 \
        || { tail -20 "$LOGS/migrate.log" >&2; die "migration failed"; }
    echo "schema $(pg psql -tAc 'SELECT max(version_id) FROM goose_db_version WHERE is_applied')"
    echo "== indexer"
    if running indexer; then
        echo "indexer already running (pid $(cat "$RUN/indexer.pid"))"
    else
        offset=$(stat -c %s "$LOGS/indexer.log" 2>/dev/null || echo 0)
        start_service indexer "$B/services/indexer" "$B/services/bin/qaspa-indexer" --log-no-color
        # The indexer uses only a synced node: its newest block (sink) must be recent (< ~10 min). On a pilot whose
        # miner has been stopped longer than that it waits ("lagging") until mining resumes.
        # The READY marker follows the identity check: Genesis on a fresh index, the stored chain on resume.
        indexer_ready "$offset" "${PILOT_INDEXER_START_SECONDS:-300}"
    fi
    caught_up "${PILOT_CATCHUP_SECONDS:-1800}" "$(cat "$RUN/indexer.pid")" || indexer_failed "${offset:-0}" "not caught up"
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
    lifecycle_lock stop
    stop_service explorer 15 kill   # stateless; see RUNBOOK.md 4.5
    local s
    for s in socket api indexer; do stop_service "$s" 120; done
    echo "services of $PILOT_INSTANCE stopped; nodes, the service database, wallets and backups are untouched"
}

cmd_status() {
    local s pid state rc=0
    echo "instance $PILOT_INSTANCE (QASPA_HOME $QASPA_HOME)"
    printf '  %-16s %-8s %-8s %s\n' process pid state rss_mib
    for s in "${SERVICES[@]}" $(cd "$RUN" && ls -- *.pid 2>/dev/null | sed 's/\.pid$//' | grep -vxE 'indexer|api|socket|explorer'); do
        pid=$(cat "$RUN/$s.pid" 2>/dev/null || echo -)
        state=$(service_state "$s")
        if [ "$state" = running ]; then
            printf '  %-16s %-8s %-8s %s\n' "$s" "$pid" running "$(ps -o rss= -p "$pid" | awk '{printf "%.0f", $1 / 1024}')"
        else
            printf '  %-16s %-8s %-8s\n' "$s" "$pid" "$state"
            case " ${SERVICES[*]} " in *" $s "*) rc=1 ;; esac
        fi
    done
    # a warning only: nodes and miners must run from outside the bundle, or a bundle update is refused (PILOT.md §3)
    bundle_processes | while read -r pid s; do
        echo "  WARNING: pid $pid runs $s from inside the Services bundle; move the pilot's binary_dir outside $B"
    done || true
    upgrade_notes || true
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
code, body = get(f"{socket_url}/ready")  # the node's block subscription behind the "blocks" room
ok &= code == 200
print(f"  socket.io node subscription: {'ready' if code == 200 else f'NOT READY ({code} {body[:160]})'}")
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
    local name=${1:-} typed s keep server client dump target err reset_rc=0
    [ "$name" = "$PILOT_INSTANCE" ] || die "usage: pilot.sh reset $PILOT_INSTANCE (the instance in $PILOT_ENV)"
    # held through the confirmation, the dump and the DDL: no start/configure/stop of this instance can interleave
    lifecycle_lock reset
    require_stopped
    load_services_env
    # The per-home lock and pid checks cover this installation only: the database itself must be unused by anyone else
    target=$(pg psql -v ON_ERROR_STOP=1 -tAc "SELECT $DB_TARGET_SQL") && [ -n "$target" ] \
        || die "the service database is unreachable; nothing changed"
    db_exclusive_sql | pg psql --single-transaction -v ON_ERROR_STOP=1 -q -v target="$target" -f - \
        >/dev/null || die "database $target is not exclusively this instance's; nothing changed"
    cat <<EOF
Reset of the SERVICES side of instance $PILOT_INSTANCE:
  - service database: $target
  - first a pg_dump of that database into $BACKUPS, logs and diagnostics into $QASPA_HOME/reset-*;
  - then that database is emptied (schema, index rows and cursor); \`pilot.sh start\` re-indexes from Genesis.
    Refused if it is then another database, an indexer or migration holds its lock, or another session uses it.
    Stop all other installations, including older migration binaries and manual SQL writers, for the whole reset.
Untouched: node data directories, wallets and wallet backups, $BACKUPS.
This is not a chain reset. A chain reset is the owner's coordinated step (C/N launcher, every pilot node); after it,
every wallet must reconcile its operations and history against the new chain before any further payment.
EOF
    printf 'Type the instance name to confirm: '
    read -r typed || true
    [ "$typed" = "$PILOT_INSTANCE" ] || die "confirmation did not match; nothing changed"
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
    pg psql -tAc "SELECT key || '=' || value FROM vars ORDER BY key" >"$keep/vars.txt" 2>&1 || true
    pg psql -tAc "SELECT max(version_id) FROM goose_db_version WHERE is_applied" >"$keep/schema.txt" 2>&1 || true
    pg_tools_match "$DATABASE_URL" || die "the PostgreSQL client tools do not match the server; nothing changed"
    dump=$BACKUPS/qaspa-$PILOT_INSTANCE-pre-reset-$(stamp).dump
    require_stopped
    # Keep the same database's writer and migration locks from before the backup through the destructive DDL.
    # psql's backquoted \set captures only the explicit success token; stderr stays diagnostic.
    # Any failed dump/list or failed exclusivity check aborts the entire transaction.
    err=$({
        db_exclusive_sql
        cat <<'PSQL'
\set dump_ok false
\set dump_ok `if pg_dump --format=custom --file="$QASPA_RESET_DUMP" && pg_restore --list "$QASPA_RESET_DUMP" >/dev/null; then printf true; else printf false; fi`
SELECT set_config('qaspa.reset_dump_ok', :'dump_ok', true);
DO $$
BEGIN
    IF current_setting('qaspa.reset_dump_ok') IS DISTINCT FROM 'true' THEN
        RAISE EXCEPTION 'pre-reset dump failed or unreadable; nothing changed';
    END IF;
END
$$;
PSQL
        db_exclusive_sql
        printf 'DROP SCHEMA public CASCADE;\nCREATE SCHEMA public;\n'
    } | QASPA_RESET_DUMP="$dump" \
        pg psql --single-transaction -v ON_ERROR_STOP=1 -q -v target="$target" -f - 2>&1 >/dev/null) || reset_rc=$?
    if [ "$reset_rc" != 0 ]; then
        echo "$err" >&2
        [ ! -e "$dump" ] || echo "pre-reset dump retained at $dump (may be incomplete)" >&2
        # psql 3 is ON_ERROR_STOP's script failure: this single transaction did not commit.
        # A connection/client failure can instead lose the response after COMMIT; never infer rollback from it.
        if [ "$reset_rc" = 3 ]; then
            grep -q 'reset refused' <<<"$err" && die "database $target is not exclusively this instance's; nothing changed"
            die "reset failed before commit; the service database is unchanged"
        fi
        printf 'reset outcome unconfirmed for database %s; pre-reset dump %s; psql exit %s\n' \
            "$target" "$dump" "$reset_rc" >"$keep/RESET_UNCONFIRMED.txt"
        die "reset outcome is unconfirmed; Services remain stopped. Do not retry reset, restore, or start Services" \
            "until the confirmed database target, schema and data have been inspected; preserve $dump and $keep"
    fi
    echo "pre-reset dump $dump ($(stat -c %s "$dump") bytes); diagnostics in $keep"
    printf 'reset of %s services (database %s) at %s; pre-reset dump %s\n' "$PILOT_INSTANCE" "$target" "$(stamp)" "$dump" \
        >"$keep/RESET.txt"
    echo "RESET=DONE $PILOT_INSTANCE: service database emptied; run \`pilot.sh start\` to re-index from Genesis"
}

case "${1:-}" in
    configure) cmd_configure ;;
    start) cmd_start ;;
    stop) cmd_stop ;;
    status) cmd_status ;;
    logs) shift; cmd_logs "$@" ;;
    reset) shift; cmd_reset "$@" ;;
    *) sed -n '2,17p' "$0" >&2; exit 2 ;;
esac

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
# Only sealed local profiles can select arguments. The helper-only shell used during extraction has no node.
NODE_FLAG=
BUNDLE_PROFILE=
NODE_ARGS=()
if [[ -f "$B/genesis.json" ]]; then
    BUNDLE_PROFILE=$(python3 -I -c 'import json, sys; print(json.load(open(sys.argv[1]))["profile"])' "$B/genesis.json") || return 1
    case "$BUNDLE_PROFILE" in
        pq-devnet-1)
            NODE_FLAG=--pq-devnet; NODE_NETWORK=devnet; MINER_BPS=1
            ENV_TEMPLATE=services.env.example ;;
        pq-testnet-3)
            NODE_FLAG=--pq-testnet-3; NODE_NETWORK=testnet-3; MINER_BPS=10
            NODE_RPC=127.0.0.1:26213; NODE_BORSH=127.0.0.1:27213; NODE_P2P=127.0.0.1:26413
            ENV_TEMPLATE=qualification.env.example ;;
        *) echo "unsupported bundle profile" >&2; return 1 ;;
    esac
    NODE_ARGS=("$NODE_FLAG" --utxoindex --enable-unsynced-mining --disable-upnp --nodnsseed --appdir="$QASPA_HOME/node"
        --rpclisten="$NODE_RPC" --rpclisten-borsh="$NODE_BORSH" --listen="$NODE_P2P")
fi

# load_services_env: export services.env (mode 600; holds the database credentials) into this shell only. The database
# URLs come from the file alone: an inherited SQL_URI or DATABASE_URL is dropped first, so the indexer (SQL_URI before
# DATABASE_URL) and the API (DATABASE_URL) open the database that file-only preflight checked.
load_services_env() { unset SQL_URI DATABASE_URL ADDRESS_PROFILE EXPECTED_GENESIS_HASH EXPECTED_NETWORK_NAME; set -a; . "$QASPA_HOME/services.env"; set +a; }

# with_database_url <env file> <url>: that env file with DATABASE_URL and SQL_URI set to the url, written literally
# inside double quotes, so that `load_services_env` (bash) and preflight.py both read exactly the url (`&`, `|`, `;`,
# `?` and spaces included). Refuses, writing nothing, an empty url and one with a character that double quotes do not
# keep literally (" $ ` \ or a newline): percent-encode those in the url.
with_database_url() {
    case $2 in
        '' | *[\"\$\`\\]* | *$'\n'*)
            echo "database URL is empty or contains \" \$ \` \\ or a newline; percent-encode them; nothing written" >&2
            return 1 ;;
    esac
    QASPA_URL=$2 awk '/^(DATABASE_URL|SQL_URI)=/ { sub(/=.*/, ""); print $0 "=\"" ENVIRON["QASPA_URL"] "\""; next }
        { print }' "$1"
}

# upgrade_open: "<op> <state>" of the first upgrade operation of $QASPA_HOME that is not in a final state (upgrade plan
# 4.8 marker); exit 1 when there is none. An unreadable state file counts as open. The operation that runs this very
# command does not count: QASPA_UPGRADE_OP names it, and its lock holder is alive (the same pid, start time and boot)
# or the operation has RETURNED the previous release and starts it (4.6 step 7).
upgrade_open() {
    python3.11 -I - "$QASPA_HOME" "${QASPA_UPGRADE_OP:-}" <<'PY'
import json, sys
from pathlib import Path
home, own = sys.argv[1:]
def alive(h):
    try:
        boot = Path("/proc/sys/kernel/random/boot_id").read_text().strip()
        fields = Path(f"/proc/{h['pid']}/stat").read_text().rsplit(")", 1)[1].split()
        return fields[0] != "Z" and h.get("boot") == boot and h.get("start") == fields[19]
    except (OSError, KeyError, IndexError, TypeError):
        return False
for path in sorted(Path(home, "upgrades").glob("*/state.json")):
    try:
        record = json.loads(path.read_text())
        state = record.get("state")
    except (OSError, ValueError):
        record, state = {}, "unreadable"
    if state in ("DONE", "ABORTED", "RESTORED", "RESTORED_STOPPED"):
        continue
    if own and path.parent.name == own and (state == "RETURNED" or alive(record.get("holder") or {})):
        continue
    print(path.parent.name, state)
    sys.exit(0)
sys.exit(1)
PY
}

# upgrade_notes: one line per upgrade operation that still keeps something (upgrade plan 4.3, 4.11): a DONE operation's
# rollback window and __prev_ copy, a returned one's __failed_ database, an unfinished one. Information only; pilot.sh
# status prints it. Operations already cleaned up, ABORTED ones and unreadable journals print nothing more than a line.
upgrade_notes() {
    [ -d "$QASPA_HOME/upgrades" ] || return 0
    python3.11 -I - "$QASPA_HOME" <<'PY'
import json, sys, time
from pathlib import Path
home = Path(sys.argv[1])
utc = lambda t: time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(t))
for path in sorted((home / "upgrades").glob("*/state.json")):
    op = path.parent.name
    tool = f"python3.11 -I -B {home}/upgrades/{op}/tool/upgrade.py"
    try:
        r = json.loads(path.read_text())
        state = r["state"]
    except (OSError, ValueError, KeyError):
        print(f"  WARNING: upgrade {op}: unreadable journal {path}")
        continue
    if r.get("cleaned") or state == "ABORTED":
        continue
    if state == "DONE":
        end = r.get("window_end") or r.get("done_at", 0) + 24 * 3600
        if time.time() < end:
            print(f"  upgrade {op} DONE: rollback possible until {utc(end)}; then only forward "
                  f"({tool} rollback|cleanup --home {home} {op})")
        else:
            print(f"  WARNING: upgrade {op}: the rollback window ended at {utc(end)}, its __prev_ copy and *.prev-{op} "
                  f"files still use space: {tool} cleanup --home {home} {op}")
    elif state in ("RESTORED", "RESTORED_STOPPED"):
        print(f"  upgrade {op} {state}: __failed_{op} and *.failed-{op} kept for inspection, if the operation got far enough to "
              f"make them; remove them with {tool} cleanup --home {home} {op}")
    else:
        print(f"  WARNING: upgrade {op} is {state}, not finished: {tool} recover --home {home} {op}")
PY
}

# pg <program> [args]: a PostgreSQL client (psql, pg_dump, pg_restore) with the connection from DATABASE_URL (or the
# variable QASPA_PG_URL_ENV names) in libpq's environment variables, never in argv, where the password would show in
# /proc/<pid>/cmdline. pgconn.py parses the URL with libpq and refuses one that a client cannot take from the
# environment (sslpassword); upgrade plan §6.
# pgconn.py is the one next to this ops.sh, so a command uses the tool of its own bundle.
PGCONN=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/pgconn.py
pg() { python3.11 -I -B "$PGCONN" exec --url-env "${QASPA_PG_URL_ENV:-DATABASE_URL}" -- "$@"; }
# pg_dbname: the database that URL names, as libpq reads it (empty if none); the URL stays out of argv too.
pg_dbname() { python3.11 -I -B "$PGCONN" dbname --url-env "${QASPA_PG_URL_ENV:-DATABASE_URL}"; }

# pg_tools_match <database url>: pg_dump and pg_restore on PATH are of that server's major version. PostgreSQL does
# not promise that a newer client's dump restores into an older server (a PostgreSQL 17 dump sets
# transaction_timeout, which 15 and 16 reject) nor that an older client reads a newer server. Fails closed.
pg_tools_match() {
    local server tool client
    server=$(QASPA_PG_URL=$1 QASPA_PG_URL_ENV=QASPA_PG_URL pg psql -X -tAc 'SHOW server_version_num') \
        || { echo "cannot read the PostgreSQL server version" >&2; return 1; }
    server=$((server / 10000))
    for tool in pg_dump pg_restore; do
        client=$("$tool" --version | sed -nE 's/^[^0-9]* ([0-9]+).*/\1/p')
        [ "$client" = "$server" ] && continue
        echo "$tool major version ${client:-unknown} differs from the server's major version $server; put the" \
            "PostgreSQL $server client tools first on PATH (e.g. /usr/lib/postgresql/$server/bin)" >&2
        return 1
    done
}

# verify_tree <directory> <expected seal> <expected commit>: the checks of an extracted bundle tree, shared by
# verify_bundle and verify_installed (one text with RUNBOOK.md `fetch` and the CI jobs, test_runbook_steps.py): the
# seal against the out-of-band value, every file against the seal, no file the seal does not list (before any bundle
# Python runs), then the bundled verifier in isolated mode.
verify_tree() (
    set -euo pipefail
    tree=$1 seal=$2 commit=$3
    [ "$(sha256sum <"$tree/artifact-inputs.sha256" | cut -d' ' -f1)" = "$seal" ] \
        || { echo "bundle trust-anchor mismatch" >&2; exit 1; }
    (cd "$tree" && sha256sum --strict --quiet -c artifact-inputs.sha256) || exit 1
    # closed set before any bundle Python runs: only directories and regular files, each listed in the seal
    other=$(find "$tree" ! -type d ! -type f -print) || exit 1
    [ -z "$other" ] || { echo "not a regular file or directory: $other" >&2; exit 1; }
    unlisted=$(cd "$tree" && { find . -type f ! -path ./artifact-inputs.sha256 -printf '%P\0'
        sed -E 's/^[0-9a-f]{64}  //' artifact-inputs.sha256 artifact-inputs.sha256 | tr '\n' '\0'
    } | LC_ALL=C sort -z | LC_ALL=C uniq -zu | tr '\0' '\n') || exit 1
    [ -z "$unlisted" ] || { echo "unlisted bundle file(s): $unlisted" >&2; exit 1; }
    python3.11 -I -B "$tree/services/release-bundle/release.py" verify --bundle "$tree" --expect-commit "$commit"
)

# verify_bundle <tar> <new directory> <expected seal> <expected commit>: the one verified extraction of a release
# bundle (RUNBOOK.md §1 `fetch` and the CI jobs carry the same text, checked by test_runbook_steps.py). Only regular
# files and directories inside the new directory are written; then verify_tree checks them. On any failure the new
# directory is removed, so nothing unverified can be used by a later command even in a shell without `set -e`. Used
# here for a compatible update (PILOT.md).
verify_bundle() (
    set -euo pipefail
    archive=$1 destination=$2 seal=$3 commit=$4
    [ ! -e "$destination" ] || { echo "$destination already exists; nothing extracted" >&2; exit 1; }
    trap 'status=$?; if [ "$status" != 0 ]; then chmod -R u+w "$destination" 2>/dev/null; rm -rf "$destination"
        echo "BUNDLE REJECTED: $archive is not release $commit with seal $seal; nothing installed, stop here" >&2; fi' EXIT
    mkdir -p "$destination" || exit 1
    python3.11 -I - "$archive" "$destination" <<'PY' || exit 1
import os
from pathlib import Path, PurePosixPath
import shutil
import sys
import tarfile

archive, destination = sys.argv[1:]
root = Path(destination).resolve()
# The release workflow emits plain GNU tar. Bound headers (including GNU
# long-name records) before tarfile processes their payloads.
MAX_HEADERS, MAX_PATHS = 16384, 16384
MAX_BYTES, RESERVE = 2 << 30, 512 << 20

class ReleaseHeader(tarfile.TarInfo):
    count = 0

    def _proc_member(self, bundle):
        # tarfile calls this for each raw header, before resolving extensions.
        ReleaseHeader.count += 1
        if ReleaseHeader.count > MAX_HEADERS:
            raise SystemExit("bundle exceeds the tar header limit")
        if self.type == tarfile.GNUTYPE_LONGNAME and 0 < self.size <= 4096:
            pass
        elif self.type in (tarfile.REGTYPE, tarfile.AREGTYPE) and self.size >= 0:
            pass
        elif not (self.isdir() and self.size == 0):
            raise SystemExit(f"unsupported bundle entry: {self.name}")
        return super()._proc_member(bundle)

if not Path(archive).is_file():
    raise SystemExit("bundle archive must be a regular file")
fs = os.statvfs(root)
block = fs.f_frsize
seen, dirs = set(), set()
plan = []
declared = allocated = 0
with tarfile.open(archive, "r:", tarinfo=ReleaseHeader) as bundle:
    for member in bundle:
        name = PurePosixPath(member.name)
        if name.is_absolute() or ".." in name.parts:
            raise SystemExit(f"unsafe bundle path: {member.name}")
        parts = name.parts
        if not parts:
            if member.isdir():
                continue
            raise SystemExit(f"invalid bundle path: {member.name}")
        if parts in seen:
            raise SystemExit(f"duplicate bundle path: {member.name}")
        seen.add(parts)
        if len(parts) > 64:
            raise SystemExit(f"bundle path exceeds the nesting limit: {member.name}")
        depth = len(parts) - (not member.isdir())
        for i in range(1, depth + 1):
            dirs.add(parts[:i])
        if len(dirs) + len(plan) + 1 > MAX_PATHS:
            raise SystemExit("bundle exceeds the filesystem entry limit")
        declared += member.size
        if declared > MAX_BYTES:
            raise SystemExit("bundle exceeds the expanded byte limit")
        allocated += (member.size + block - 1) // block * block
        plan.append((member, root.joinpath(*parts)))

    entries = len(dirs) + len(plan)  # conservative: explicit directories count twice
    if allocated + entries * block + RESERVE > fs.f_bavail * block:
        raise SystemExit("not enough staging space for bundle and 512 MiB reserve")
    if fs.f_files and entries > fs.f_favail:
        raise SystemExit("not enough free inodes to stage bundle")

    for member, target in plan:
        if member.isdir():
            target.mkdir(parents=True, exist_ok=True)
            continue
        target.parent.mkdir(parents=True, exist_ok=True)
        source = bundle.extractfile(member)
        if source is None:
            raise SystemExit(f"missing bundle bytes: {member.name}")
        with source, target.open("xb") as output:
            shutil.copyfileobj(source, output)
        os.chmod(target, 0o755 if member.mode & 0o111 else 0o644)
PY
    verify_tree "$destination" "$seal" "$commit"
)

# record_installed <seal> <commit>: $QASPA_HOME/bundle.installed names the installed bundle (seal, commit, time;
# upgrade plan 3.1), written right after a verified installation or update. It is written only when the installed
# bundle's own seal and commit are those values, atomically (temporary file, fsync, rename, fsync of the directory).
record_installed() {
    python3.11 -I - "$QASPA_HOME" "$1" "$2" <<'PY'
import hashlib, json, os, sys, time
home, seal, commit = sys.argv[1:]
bundle = os.path.join(home, "bundle")
with open(os.path.join(bundle, "artifact-inputs.sha256"), "rb") as f:
    actual = hashlib.sha256(f.read()).hexdigest()
if actual != seal:
    raise SystemExit(f"bundle.installed not written: the installed bundle's seal is {actual}, not {seal}")
with open(os.path.join(bundle, "release-manifest.json")) as f:
    built = json.load(f).get("source", {}).get("commit")
if built != commit:
    raise SystemExit(f"bundle.installed not written: the installed bundle is commit {built}, not {commit}")
stamp = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
tmp = os.path.join(home, ".bundle.installed.tmp")
with open(tmp, "w") as f:
    f.write(f"seal={seal}\ncommit={commit}\ninstalled_at={stamp}\n")
    f.flush()
    os.fsync(f.fileno())
os.replace(tmp, os.path.join(home, "bundle.installed"))
directory = os.open(home, os.O_RDONLY)
os.fsync(directory)
os.close(directory)
print(f"bundle.installed: seal {seal} commit {commit}")
PY
}

# verify_installed: the installed bundle is still exactly the release that bundle.installed names, checked in place
# with verify_tree (upgrade plan 3.1). An installation from before that record names its release with INSTALLED_SEAL
# and INSTALLED_COMMIT; both given with a record, they must agree with it. Fails closed and changes nothing.
verify_installed() (
    set -euo pipefail
    seal=${INSTALLED_SEAL:-} commit=${INSTALLED_COMMIT:-}
    record=$QASPA_HOME/bundle.installed
    if [ -f "$record" ]; then
        recorded_seal=$(sed -n 's/^seal=\([0-9a-f]\{64\}\)$/\1/p' "$record")
        recorded_commit=$(sed -n 's/^commit=\([0-9a-f]\{40\}\)$/\1/p' "$record")
        [ -n "$recorded_seal" ] && [ -n "$recorded_commit" ] || { echo "$record is malformed; nothing verified" >&2; exit 1; }
        if [ -n "$seal$commit" ] && [ "$seal $commit" != "$recorded_seal $recorded_commit" ]; then
            echo "INSTALLED_SEAL/INSTALLED_COMMIT differ from $record; nothing verified" >&2
            exit 1
        fi
        seal=$recorded_seal commit=$recorded_commit
    fi
    [ -n "$seal" ] && [ -n "$commit" ] || {
        echo "no $record: set INSTALLED_SEAL and INSTALLED_COMMIT to the installed release's seal and commit" >&2
        exit 1
    }
    verify_tree "$B" "$seal" "$commit" || {
        echo "INSTALLED BUNDLE REJECTED: $B is not release $commit with seal $seal" >&2
        exit 1
    }
    echo "INSTALLED BUNDLE VERIFIED: $B is release $commit with seal $seal"
)

# proc_identity <pid>: "<boot id> <start time in clock ticks>" of that live process (Linux /proc), else fails.
# Within one boot a pid and its start time name exactly one process, so a reused pid has another start time.
proc_identity() {
    local stat boot
    case $1 in '' | *[!0-9]*) return 1 ;; esac
    stat=$(cat "/proc/$1/stat" 2>/dev/null) && boot=$(cat /proc/sys/kernel/random/boot_id) || return 1
    set -- ${stat##*") "}   # the fields after "(comm)"; comm may contain spaces
    case $1 in Z | X) return 1 ;; esac   # field 3, state: a zombie has exited
    echo "$boot ${20}"    # field 22, starttime
}

# pidfd_signal <pid> <boot id> <start time> <TERM|KILL> <seconds>: signal that process through a stable handle and
# wait for its exit. The pidfd is opened first and the identity checked after: a pid that exited and was reused
# before the open fails the check, and once open the handle can only ever name that one process. Exit status:
#   0 signalled, exit observed   1 signalled, still running after <seconds>   2 no pidfd support (nothing signalled)
#   3 already exited (nothing signalled)   4 the pid names another process (nothing signalled)
pidfd_signal() {
    python3.11 -I - "$@" <<'PY'
import os, select, signal, sys
pid, boot, start, name, timeout = int(sys.argv[1]), sys.argv[2], sys.argv[3], sys.argv[4], float(sys.argv[5])
try:
    fd = os.pidfd_open(pid)
except ProcessLookupError:
    sys.exit(3)
except (AttributeError, OSError) as error:
    print(f"pidfd_open: {error}", file=sys.stderr)
    sys.exit(2)
try:
    if select.select([fd], [], [], 0)[0]:
        sys.exit(3)
    try:
        state, *fields = open(f"/proc/{pid}/stat").read().rsplit(") ", 1)[1].split()
        now = open("/proc/sys/kernel/random/boot_id").read().strip(), fields[18]
    except OSError:
        sys.exit(3)
    if state in ("Z", "X"):
        sys.exit(3)
    if now != (boot, start):
        sys.exit(4)
    try:
        signal.pidfd_send_signal(fd, getattr(signal, "SIG" + name))
    except ProcessLookupError:
        sys.exit(3)
    sys.exit(0 if select.select([fd], [], [], timeout)[0] else 1)
finally:
    os.close(fd)
PY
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
    local name=$1 dir=$2 pid id monitor=0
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
    # With job control enabled, a background child is a process group leader and setsid forks.
    # Preserve the caller's setting while ensuring $! is the detached service itself.
    if [[ $- == *m* ]]; then monitor=1; set +m; fi
    (cd "$dir" && exec setsid nohup "$@" >>"$LOGS/$name.log" 2>&1 </dev/null 9>&-) &
    pid=$!
    if [ "$monitor" = 1 ]; then set -m; fi
    if id=$(proc_identity "$pid"); then echo "$name $pid $id" >"$RUN/$name.id"; fi
    echo "$pid" >"$RUN/$name.pid"
    echo "started $name pid $pid"
}

# stop_service <name> [seconds] [kill]: SIGTERM, wait; reports success only once the exit is observed.
# `kill` escalates to SIGKILL after the wait; only for the stateless Explorer server (see RUNBOOK.md §4.5).
# Only a verified process (service_state running) is ever signalled, and only through a pidfd that pidfd_signal checks
# against the identity record again: a pid that is reused between the check and the signal is never signalled.
# A stale pid file is removed, an unverified one kept; the records are kept while the process may still run.
stop_service() {
    local name=$1 t=${2:-60} escalate=${3:-} pid rc=0 how=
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
    # shellcheck disable=SC2046  # split on purpose: name pid boot start (checked by service_state)
    set -- $(cat "$RUN/$name.id")
    pidfd_signal "$pid" "$3" "$4" TERM "$t" || rc=$?
    if [ "$rc" = 1 ] && [ "$escalate" = kill ]; then
        rc=0
        pidfd_signal "$pid" "$3" "$4" KILL 10 || rc=$?
        how=" with SIGKILL after ${t}s (stateless)"
    fi
    case $rc in
        0 | 3 | 4)
            if [ "$(service_state "$name")" = running ]; then
                echo "$name (pid $pid): no exit observed and it is still the process this instance started;" \
                    "pid file and identity record kept" >&2
                return 1
            fi
            rm -f "$RUN/$name.pid" "$RUN/$name.id"
            if [ "$rc" = 0 ]; then echo "stopped $name$how"; else
                echo "stopped $name: pid $pid had already exited or names another process; nothing signalled"; fi
            return 0 ;;
        1) echo "$name (pid $pid) did not stop within ${t}s; inspect $LOGS/$name.log before kill -KILL $pid" >&2 ;;
        *) echo "$name: cannot signal pid $pid through a pidfd (Linux >= 5.3, Python >= 3.9); nothing signalled" >&2 ;;
    esac
    return 1
}

# bundle_processes: "<pid> <executable>" of every live process that runs an executable inside $B, except the verified
# running Services (indexer, api, socket, explorer; `pilot.sh stop` ends them). The executable is /proc/<pid>/exe, or,
# for a process of another account whose exe is unreadable, its absolute argv[0]. Nodes and miners belong outside the
# bundle (PILOT.md §3, node binaries): a bundle update moves the bundle away under them.
bundle_processes() {
    local root own=" " s d pid exe
    root=$(realpath -e "$B") || return 1
    for s in indexer api socket explorer; do
        [ "$(service_state "$s")" = running ] && own+="$(cat "$RUN/$s.pid") "
    done
    for d in /proc/[0-9]*; do
        pid=${d#/proc/}
        case $own in *" $pid "*) continue ;; esac
        if ! exe=$(readlink "$d/exe" 2>/dev/null); then
            exe=$(tr '\0' '\n' <"$d/cmdline" 2>/dev/null | head -n 1) || continue
            case $exe in /*) exe=$(realpath -m -- "$exe") ;; *) continue ;; esac
        fi
        case $exe in "$root"/*) echo "$pid $exe" ;; esac
    done
}

# services_report <node rpc>...: the JSON report of this installation's Services (doctor plan 2.7), the one observer
# that `pilot.sh status` prints and `doctor.py` judges: processes (service_state), processes running from the bundle
# (bundle_processes), the given nodes, /ready, Socket.IO and the Explorer. Read-only; it reads no credentials.
services_report() {
    local s extra=
    [ -d "$RUN" ] && extra=$(cd "$RUN" && ls -- *.pid 2>/dev/null | sed 's/\.pid$//' | grep -vxE 'indexer|api|socket|explorer')
    {
        for s in indexer api socket explorer $extra; do
            printf 'process %s %s %s\n' "$s" "$(cat "$RUN/$s.pid" 2>/dev/null || echo -)" "$(service_state "$s")"
        done
        bundle_processes | sed 's/^/resident /' || echo resident-error
    } | "$PY_INDEXER" -B "$B/services/release-bundle/services_report.py" collect --bundle "$B" --home "$QASPA_HOME" \
        --api "$API_URL" --socket "http://$SOCKET_HOST:$SOCKET_PORT" --explorer "http://$EXPLORER_HOST:$EXPLORER_PORT" -- "$@"
}

# require_bundle_unused: fails, naming each pid and binary, while any process other than the Services runs from $B
require_bundle_unused() {
    local found pid exe
    found=$(bundle_processes) || { echo "cannot resolve the bundle $B; update refused" >&2; return 1; }
    [ -z "$found" ] && return 0
    while read -r pid exe; do
        echo "update refused: pid $pid runs $exe from inside the Services bundle $B" >&2
    done <<<"$found"
    echo "A bundle update would move $B away under these processes (nodes, miners or a wallet CLI). Point the" \
        "pilot's binary_dir at a verified directory outside the bundle and restart them from there first" \
        "(PILOT.md §3, node binaries)." \
        "The installed bundle was not moved." >&2
    return 1
}

# runbook_step <name>: run the `<!-- step: NAME -->` block of the installed RUNBOOK.md exactly as written, in a fresh
# `bash -euo pipefail` (extracted as rehearse.sh does). Fails when the step is missing, not unique, or fails.
runbook_step() {
    local file rc=0
    file=$(mktemp) || return 1
    awk -v marker="<!-- step: $1 -->" '
        $0 == marker { found++; armed = 1; next }
        armed && /^```bash$/ { inside = 1; armed = 0; next }
        inside && /^```$/ { inside = 0; next }
        inside { print }
        END { if (found != 1) exit 3 }' "$B/services/release-bundle/RUNBOOK.md" >"$file" && [ -s "$file" ] || {
        rm -f "$file"
        echo "RUNBOOK.md has no single step $1" >&2
        return 1
    }
    bash -euo pipefail "$file" || rc=$?
    rm -f "$file"
    return "$rc"
}

# stop_tree <pid>: freezes that process and its descendants with SIGSTOP, parents before their children, and prints
# their pids. A stopped process can neither fork nor exit, so the list is complete and stays valid until resumed.
stop_tree() {
    local child
    kill -STOP "$1" 2>/dev/null || return 0
    echo "$1"
    for child in $(pgrep -P "$1"); do stop_tree "$child"; done
}

# tree_alive <pid...>: succeeds while one of those processes has not exited (a zombie counts as exited)
tree_alive() {
    local state
    for state in $(ps -o stat= -p "$*" 2>/dev/null); do
        case $state in Z*) ;; *) return 0 ;; esac
    done
    return 1
}

# kill_tree <pid> [grace seconds]: ends that process and all its descendants in bounded time, signalling only them:
# the tree is frozen and listed (stop_tree), sent SIGTERM and resumed, given <grace> seconds (default 5) to exit;
# whatever still runs then is frozen and listed again (with any child forked meanwhile) and sent SIGKILL. Fails when a
# process of the tree is still alive 2 seconds after SIGKILL (uninterruptible sleep); it never waits longer.
kill_tree() {
    local grace=${2:-5} pid i
    local -a pids
    mapfile -t pids < <(stop_tree "$1")
    [ "${#pids[@]}" != 0 ] || return 0
    { kill -TERM "${pids[@]}"; kill -CONT "${pids[@]}"; } 2>/dev/null || true
    for ((i = 0; i < grace * 10; i++)); do tree_alive "${pids[@]}" || return 0; sleep 0.1; done
    mapfile -t pids < <(for pid in "${pids[@]}"; do stop_tree "$pid"; done)
    [ "${#pids[@]}" = 0 ] || kill -KILL "${pids[@]}" 2>/dev/null || true
    for ((i = 0; i < 20; i++)); do tree_alive "${pids[@]}" || return 0; sleep 0.1; done
    echo "probe process(es) ${pids[*]} still alive after SIGKILL" >&2
    return 1
}

# wait_until <seconds> <description> <command...>: retries the probe (a command or a function) once a second until it
# succeeds, for <seconds> in all. Each probe is bounded by the time left: a probe still running at the deadline (a
# listener that accepts but never answers, a stuck RPC, one that ignores SIGTERM) is ended with its descendants by
# kill_tree, within its grace period, and the caller gets its timeout; never a success after the deadline.
wait_until() {
    local t=$1 d=$2 end pid
    shift 2
    end=$((SECONDS + t))
    while [ "$SECONDS" -lt "$end" ]; do
        "$@" >/dev/null 2>&1 </dev/null &
        pid=$!
        while kill -0 "$pid" 2>/dev/null && [ "$SECONDS" -lt "$end" ]; do sleep 0.1; done
        if kill -0 "$pid" 2>/dev/null; then
            # wait reaps the probe only once it has exited; a probe kill_tree could not end is left, never awaited
            if kill_tree "$pid"; then wait "$pid" 2>/dev/null || true; fi
            break
        fi
        wait "$pid" && return 0
        sleep 1
    done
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

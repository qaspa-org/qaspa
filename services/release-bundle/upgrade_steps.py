"""Primitives of the services upgrade's S1-S7 and of its recovery
(docs/product/execution/SERVICES_UPGRADE_TECH_PLAN.md 2, 4.4, 4.6, 4.7, 4.8, 4.11, 4.12).

Each function does one thing and decides from facts (the server's catalogue, the file system, /proc), never from what a
journal says happened. The state machine that calls them in order, and journals intent and done around each, is
upgrade.py. Every SQL identifier is quoted by the server (`format('%I')`), so an operation id with '-' is safe.
"""
import ctypes
import ctypes.util
import os
import shutil
import signal
import subprocess
import sys
import threading
import time
from pathlib import Path

import pgconn

GB = 1024 ** 3
# Plan 4.4: the row text must not depend on the session.
FINGERPRINT_SETTINGS = (("DateStyle", "ISO"), ("IntervalStyle", "postgres"), ("TimeZone", "UTC"),
                        ("extra_float_digits", "3"), ("bytea_output", "hex"))
# Plan 2, open question 12.2 (3): the space watchdog's lower bound is the plan's proposal, max(2 GB, 5 % of the
# volume). It is provisional until the owner decides it.
WATCH_FLOOR_BYTES, WATCH_FLOOR_SHARE = 2 * GB, 0.05
WATCH_TERMINATE_AFTER_S = 10
SESSION_WAIT_S = 30
# services/indexer/rust/database/src/client.rs WRITER_LOCK_ID (0x7161737061_00), as pilot.sh
WRITER_LOCK_ID = 124663362511104
AT_FDCWD, RENAME_EXCHANGE = -100, 2


class Refused(Exception):
    """A step that must not go on; the message holds no secret."""


def boot_id():
    try:
        return Path("/proc/sys/kernel/random/boot_id").read_text().strip()
    except OSError:
        return None


def proc_start(pid):
    """Start time of a live process; None when it is gone or a zombie (exited, not yet reaped)."""
    try:
        fields = Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
        return None if fields[0] == "Z" else fields[19]
    except (OSError, IndexError):
        return None


def identity(pid):
    """What a later process compares to know it is still the same process (plan 4.8, as ops.sh service_state)."""
    return {"pid": pid, "start": proc_start(pid), "boot": boot_id()}


def alive(ident):
    return bool(ident) and ident.get("boot") == boot_id() and ident.get("start") is not None \
        and proc_start(ident["pid"]) == ident["start"]


def quote(conn, template, *names):
    """The server formats identifiers and literals: format(template, names...)."""
    placeholders = ", ".join(f"${i}::text" for i in range(2, len(names) + 2))
    return conn.query(f"SELECT format($1::text, {placeholders})", (template, *names))[0][0]


def execute(conn, template, *names):
    conn.query(quote(conn, template, *names))


# --- holder (4.8) -----------------------------------------------------------------------------------------------------

def start_holder(home, tool):
    """Starts tool/holder.py in its own session with no inherited descriptor; returns its identity. Refused when another
    pilot.sh holds pilot.lock."""
    process = subprocess.Popen([sys.executable, "-I", "-B", str(Path(tool) / "holder.py"), str(home)],
                               stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                               start_new_session=True, close_fds=True)
    line = process.stdout.readline().decode().strip()
    process.stdout.close()
    if line != f"locked {process.pid}":
        process.wait()
        raise Refused("another pilot.sh holds the instance lock; nothing was stopped")
    return identity(process.pid)


def holds_pilot_lock(entry, lock):
    """Match the lock file by device and inode, and confirm a held lock on that descriptor."""
    for fd in (entry / "fd").iterdir():
        try:
            opened = fd.stat()
            if (opened.st_dev, opened.st_ino) != (lock.st_dev, lock.st_ino):
                continue
            for line in (entry / "fdinfo" / fd.name).read_text().splitlines():
                # A waiting lock has an extra '->' field; an inherited lock may name another PID.
                if line.split()[2:6] == ["FLOCK", "ADVISORY", "WRITE", entry.name] and line.startswith("lock:"):
                    return True
        except OSError:
            continue
    return False


def find_holders(home, tool):
    """Running holders this operation's tool started (`tool/holder.py <home>`), found in /proc: a tool killed between
    starting its holder and journaling it leaves one that no record names."""
    script, home = str(Path(tool) / "holder.py"), str(home)
    try:
        lock = (Path(home) / "pilot.lock").stat()
    except FileNotFoundError:
        return []
    uid = str(os.geteuid())
    found = []
    for entry in Path("/proc").iterdir():
        if not entry.name.isdigit():
            continue
        ident = identity(int(entry.name))
        if ident["start"] is None:
            continue
        try:
            args = [a.decode(errors="replace") for a in (entry / "cmdline").read_bytes().split(b"\0")[:-1]]
            if args[-2:] != [script, home]:
                continue
            # /proc status lists real, effective, saved and filesystem UIDs in that order.
            if not any(line.split()[:3] == ["Uid:", uid, uid]
                       for line in (entry / "status").read_text(errors="replace").splitlines()):
                continue
            if holds_pilot_lock(entry, lock) and alive(ident):
                found.append(ident)
        except OSError:
            continue
    return found


def release_holder(ident):
    if not alive(ident):
        return
    pid = ident["pid"]
    try:
        # Pin the signal target before rechecking its identity, so PID reuse cannot redirect SIGTERM.
        fd = os.pidfd_open(pid)
        try:
            if not alive(ident):
                return
            signal.pidfd_send_signal(fd, signal.SIGTERM)
        finally:
            os.close(fd)
    except ProcessLookupError:
        return
    except PermissionError as e:
        raise Refused(f"permission denied releasing the lock holder (pid {pid})") from e
    else:
        for _ in range(50):
            try:
                os.waitpid(pid, os.WNOHANG)   # reaps it when this process started it
            except ChildProcessError:
                pass
            if not alive(ident):
                return
            time.sleep(0.1)
        raise Refused(f"the lock holder (pid {pid}) did not exit")


# --- fingerprint (4.4) ------------------------------------------------------------------------------------------------

def table_columns(conn):
    """{table: [columns in attnum order]} of schema public, goose_db_version excluded."""
    columns = {}
    for table, column in conn.query(
            "SELECT c.relname, a.attname FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace "
            "JOIN pg_attribute a ON a.attrelid = c.oid WHERE n.nspname = 'public' AND c.relkind IN ('r', 'p') "
            "AND a.attnum > 0 AND NOT a.attisdropped AND c.relname <> 'goose_db_version' ORDER BY c.relname, a.attnum"):
        columns.setdefault(table, []).append(column)
    return columns


def fingerprint(conn, columns=None, changes=()):
    """{table: {"columns", "rows", "hash"}}: count(*) and sum(hashtextextended(ROW(columns)::text, 0)) per table, over
    the given columns (default: the current ones) minus the declared `changes` ("table" or "table.column")."""
    for name, value in FINGERPRINT_SETTINGS:
        conn.query("SELECT set_config($1, $2, false)", (name, value))
    current = table_columns(conn)
    columns = current if columns is None else columns
    out = {}
    for table, wanted in sorted(columns.items()):
        if table in changes:
            out[table] = {"declared": True}
            continue
        if table not in current:
            out[table] = {"missing": True}
            continue
        kept = [c for c in wanted if f"{table}.{c}" not in changes]
        gone = [c for c in kept if c not in current[table]]
        if gone:
            out[table] = {"missing_columns": gone}
            continue
        row = ", ".join(quote(conn, "%I", c) for c in kept)
        rows, digest = conn.query(f"SELECT count(*)::text, coalesce(sum(hashtextextended(ROW({row})::text, 0)::numeric), 0)::text "
                                  f"FROM {quote(conn, 'public.%I', table)}")[0]
        out[table] = {"columns": kept, "rows": rows, "hash": digest}
    return out


def compare_fingerprints(before, after):
    """Differences between the S2 and S4 fingerprints, both taken over the S2 columns (plan 4.4)."""
    differences = []
    for table, b in sorted(before.items()):
        a = after.get(table, {"missing": True})
        if b.get("declared") or a.get("declared"):
            continue
        if a.get("missing") or a.get("missing_columns"):
            differences.append(f"{table}: " + ("table gone" if a.get("missing") else f"columns gone {a['missing_columns']}"))
        elif (a["rows"], a["hash"]) != (b["rows"], b["hash"]):
            differences.append(f"{table}: rows {b['rows']} -> {a['rows']}" + ("" if a["rows"] != b["rows"] else ", values differ"))
    return differences


# --- database properties, copy, swap, drop (4.1 S2/S3, 4.6, 4.11) ----------------------------------------------------

def database_properties(conn, name):
    """What TEMPLATE does not copy and the swap must apply again: privileges (defaults made explicit), connection
    limit, database-wide settings and comment."""
    oid, owner, limit, comment = conn.query(
        "SELECT d.oid::text, r.rolname, d.datconnlimit::text, shobj_description(d.oid, 'pg_database') "
        "FROM pg_database d JOIN pg_roles r ON r.oid = d.datdba WHERE d.datname = $1", (name,))[0]
    grants = conn.query(
        "SELECT coalesce(r.rolname, 'PUBLIC'), a.privilege_type, a.is_grantable::text FROM pg_database d, "
        "aclexplode(coalesce(d.datacl, acldefault('d', d.datdba))) a LEFT JOIN pg_roles r ON r.oid = a.grantee "
        "WHERE d.datname = $1 ORDER BY 1, 2", (name,))
    settings = [s for (s,) in conn.query(
        "SELECT unnest(setconfig) FROM pg_db_role_setting WHERE setdatabase = $1::oid AND setrole = 0", (oid,))]
    return {"oid": oid, "owner": owner, "connection_limit": int(limit), "comment": comment,
            "grants": [list(g) for g in grants], "settings": sorted(settings)}


def comparable(properties):
    """The properties a restored database must show again (the oid is the copy's own)."""
    return {k: v for k, v in properties.items() if k not in ("oid", "owner")} | {
        "grants": sorted(tuple(g) for g in properties["grants"])}


# Settings whose stored value is a list of (possibly double-quoted) items, as pg_dump's GUC_LIST_QUOTE handling
LIST_SETTINGS = {"search_path", "temp_tablespaces"}


def list_items(value):
    """'"$user", public' -> ['$user', 'public']."""
    items, current, quoted, i = [], "", False, 0
    while i < len(value):
        ch = value[i]
        if ch == '"':
            if quoted and value[i + 1:i + 2] == '"':
                current += '"'
                i += 1
            else:
                quoted = not quoted
        elif ch == "," and not quoted:
            items.append(current.strip())
            current = ""
        else:
            current += ch
        i += 1
    items.append(current.strip())
    return items


def copy_name(database, op, kind):
    return f"{database}__{kind}_{op}"


def create_copy(service, database, op, live_oid):
    """S3: an immutable copy, closed to connections and marked with the operation and the live oid."""
    prev = copy_name(database, op, "prev")
    execute(service, "CREATE DATABASE %I TEMPLATE %I STRATEGY = FILE_COPY", prev, database)
    execute(service, "ALTER DATABASE %I ALLOW_CONNECTIONS false", prev)
    execute(service, "REVOKE CONNECT, TEMPORARY ON DATABASE %I FROM PUBLIC", prev)
    execute(service, "COMMENT ON DATABASE %I IS %L", prev, f"qaspa-upgrade {op} copy of {database} oid {live_oid}")
    return service.query("SELECT oid::text FROM pg_database WHERE datname = $1", (prev,))[0][0]


def database_oid(service, name):
    rows = service.query("SELECT oid::text FROM pg_database WHERE datname = $1", (name,))
    return rows[0][0] if rows else None


def swap_back(service, database, op, prev_oid, properties):
    """Plan 4.6 step 4, one transaction: the live (migrated) database becomes __failed_<op>, the copy becomes the live
    database and gets the recorded properties; __failed_<op> is closed in the same transaction. When the live name
    already has the copy's oid, only the closing of __failed_<op> is repeated (a run before this order could stop
    between the two), and only when it still has the oid recorded for the live database in S2. Otherwise the live name
    must still have that recorded oid, or nothing is renamed."""
    failed = copy_name(database, op, "failed")
    if database_oid(service, database) == prev_oid:
        failed_oid = database_oid(service, failed)
        if failed_oid is not None and failed_oid != properties["oid"]:
            raise Refused(f"{failed} has oid {failed_oid}, not the migrated database's {properties['oid']}; left as it is")
        if failed_oid is not None:
            execute(service, "ALTER DATABASE %I ALLOW_CONNECTIONS false", failed)
        return "already swapped"
    if database_oid(service, copy_name(database, op, "prev")) != prev_oid:
        raise Refused(f"{copy_name(database, op, 'prev')} is not the copy the journal names (oid {prev_oid})")
    service.query("BEGIN")
    try:
        # the first swap renames only the database recorded in S2: one recreated under the live name is not ours
        live_oid = database_oid(service, database)
        if live_oid != properties["oid"]:
            raise Refused(f"{database} has oid {live_oid}, not the oid {properties['oid']} recorded before the migration; "
                          "nothing renamed")
        execute(service, "ALTER DATABASE %I RENAME TO %I", database, failed)
        oid = database_oid(service, failed)
        execute(service, "COMMENT ON DATABASE %I IS %L", failed, f"qaspa-upgrade {op} migrated {database} oid {oid}")
        execute(service, "ALTER DATABASE %I RENAME TO %I", copy_name(database, op, "prev"), database)
        execute(service, "ALTER DATABASE %I ALLOW_CONNECTIONS true", database)
        execute(service, "REVOKE ALL ON DATABASE %I FROM PUBLIC", database)
        for grantee, privilege, grantable in properties["grants"]:
            template = "GRANT " + {"CONNECT": "CONNECT", "TEMPORARY": "TEMPORARY", "CREATE": "CREATE"}[privilege]
            template += " ON DATABASE %I TO " + ("PUBLIC" if grantee == "PUBLIC" else "%I")
            template += " WITH GRANT OPTION" if grantable == "true" else ""
            execute(service, template, database, *([] if grantee == "PUBLIC" else [grantee]))
        execute(service, f"ALTER DATABASE %I CONNECTION LIMIT {int(properties['connection_limit'])}", database)
        execute(service, "ALTER DATABASE %I RESET ALL", database)
        for setting in properties["settings"]:
            name, _, value = setting.partition("=")
            items = list_items(value) if name in LIST_SETTINGS else [value]
            execute(service, "ALTER DATABASE %I SET %I TO " + ", ".join(["%L"] * len(items)), database, name, *items)
        if properties["comment"] is None:
            execute(service, "COMMENT ON DATABASE %I IS NULL", database)
        else:
            execute(service, "COMMENT ON DATABASE %I IS %L", database, properties["comment"])
        execute(service, "ALTER DATABASE %I ALLOW_CONNECTIONS false", failed)
        service.query("COMMIT")
    except BaseException:
        service.query("ROLLBACK")
        raise
    return "swapped"


def drop_copy(service, database, op, kind, s0_live_oid, before_migration=False, copy_oid=None):
    """Plan 4.11: drops <database>__<kind>_<op> only if its name, oid and comment are this operation's. Never FORCE.
    `copy_oid` is the oid the journal recorded for the copy: given, any other oid refuses. `before_migration` admits a
    __prev_ copy without its comment (S3 interrupted before COMMENT) only when that recorded oid proves it is the
    copy; without one it is kept for inspection, since an unmarked database of that name may predate the operation.
    __failed_<op> is the database that was live in S0, migrated and swapped out: its oid must be the S0 oid, and not
    the live one."""
    if kind not in ("prev", "failed"):
        raise Refused(f"no {kind} copy is ever dropped")
    name = copy_name(database, op, kind)
    rows = service.query("SELECT oid::text, shobj_description(oid, 'pg_database') FROM pg_database WHERE datname = $1", (name,))
    if not rows:
        return "absent"
    oid, comment = rows[0]
    if oid == database_oid(service, database) or (kind == "prev" and oid == s0_live_oid):
        raise Refused(f"{name} has the oid of the live database; not dropped")
    if kind == "failed" and oid != s0_live_oid:
        raise Refused(f"{name} is not the database that was live when operation {op} began; not dropped")
    if copy_oid is not None and oid != copy_oid:
        raise Refused(f"{name} has oid {oid}, not the copy {copy_oid} the journal recorded; not dropped")
    if not (comment and comment.startswith(f"qaspa-upgrade {op} ")):
        if not (kind == "prev" and before_migration and comment is None):
            raise Refused(f"{name} is not marked as operation {op}'s copy; not dropped")
        if copy_oid is None:
            return (f"kept: {name} is unmarked and no recorded oid proves it is this operation's copy; inspect it and "
                    "drop it by hand if it is")
    execute(service, "DROP DATABASE %I", name)
    return "dropped"


# --- sessions (4.5, 4.12) and orphans (2) -----------------------------------------------------------------------------

def client_sessions(conn, database):
    return conn.query("SELECT pid::text, usename, coalesce(host(client_addr), 'local'), application_name "
                      "FROM pg_stat_activity WHERE datname = $1 AND backend_type = 'client backend' "
                      "AND pid <> pg_backend_pid() ORDER BY pid", (database,))


def wait_no_sessions(conn, database, seconds=5):
    deadline = time.monotonic() + seconds
    while True:
        sessions = client_sessions(conn, database)
        if not sessions or time.monotonic() >= deadline:
            return sessions
        time.sleep(0.5)


def end_operation_sessions(service, op, wait=SESSION_WAIT_S):
    """Plan 4.12 step 2: wait for the operation's own sessions to end, then terminate what remains (same role)."""
    pattern = f"qaspa-upgrade-{op}-%"
    deadline = time.monotonic() + wait
    while time.monotonic() < deadline:
        if not service.query("SELECT 1 FROM pg_stat_activity WHERE application_name LIKE $1 AND pid <> pg_backend_pid()",
                             (pattern,)):
            return 0
        time.sleep(0.5)
    rows = service.query("SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE application_name LIKE $1 "
                         "AND pid <> pg_backend_pid()", (pattern,))
    return len(rows)


def orphan_directories(service):
    """base/<oid> directories without a pg_database row (an interrupted FILE_COPY). None when the role may not list
    base/ (EXECUTE on pg_ls_dir is open question 12.2 (2)); recovery then compares statvfs instead."""
    try:
        return [d for (d,) in service.query(
            "SELECT d FROM pg_ls_dir('base') d WHERE d ~ '^[0-9]+$' EXCEPT SELECT oid::text FROM pg_database ORDER BY 1")]
    except pgconn.Refused as e:
        if getattr(e, "sqlstate", None) == "42501":
            return None
        raise


# --- space watchdog (2) -----------------------------------------------------------------------------------------------

def free_bytes(path):
    st = os.statvfs(path)
    return st.f_bavail * st.f_frsize, st.f_blocks * st.f_frsize


class SpaceWatch(threading.Thread):
    """During S3 and S4: once a second, the free space of the data and WAL file systems. Below the floor, cancel the
    operation's backends, and terminate them 10 s later. Also cancels a migration session connected to another
    database than the live one (3.2). `tripped` says why."""

    def __init__(self, url, op, paths, live_oid, floor=None, interval=1.0):
        super().__init__(daemon=True)
        self.url, self.op, self.paths, self.live_oid, self.interval = url, op, paths, live_oid, interval
        self.floor = floor
        self.tripped, self._halt, self._cancelled_at = None, threading.Event(), None

    def limit(self, total):
        return self.floor if self.floor is not None else max(WATCH_FLOOR_BYTES, total * WATCH_FLOOR_SHARE)

    def run(self):
        with pgconn.Connection(self.url, dbname="postgres") as conn:
            conn.query("SELECT set_config('application_name', 'qaspa-watch', false)")
            pattern = f"qaspa-upgrade-{self.op}-%"
            while not self._halt.wait(self.interval):
                if self.tripped is None:
                    for path in self.paths:
                        free, total = free_bytes(path)
                        if free < self.limit(total):
                            self.tripped = f"free space on {path} fell to {free / GB:.1f} GB"
                    wrong = conn.query("SELECT pid FROM pg_stat_activity WHERE application_name = $1 AND datid <> $2::oid",
                                       (f"qaspa-upgrade-{self.op}-migrate", self.live_oid))
                    if wrong and self.tripped is None:
                        self.tripped = "the migration connected to another database than the live one"
                if self.tripped is not None:
                    if self._cancelled_at is None:
                        conn.query("SELECT pg_cancel_backend(pid) FROM pg_stat_activity WHERE application_name LIKE $1",
                                   (pattern,))
                        self._cancelled_at = time.monotonic()
                    elif time.monotonic() - self._cancelled_at >= WATCH_TERMINATE_AFTER_S:
                        conn.query("SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE application_name LIKE $1",
                                   (pattern,))

    def stop(self):
        self._halt.set()
        self.join()


# --- files (4.7) ------------------------------------------------------------------------------------------------------

def rename_exchange(a, b):
    libc = ctypes.CDLL(ctypes.util.find_library("c"), use_errno=True)
    if libc.renameat2(AT_FDCWD, str(a).encode(), AT_FDCWD, str(b).encode(), RENAME_EXCHANGE) != 0:
        raise OSError(ctypes.get_errno(), f"renameat2 RENAME_EXCHANGE {a} {b}: {os.strerror(ctypes.get_errno())}")


def fsync_dir(path):
    fd = os.open(path, os.O_RDONLY)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)


def seal_of(tree):
    import hashlib
    try:
        return hashlib.sha256((Path(tree) / "artifact-inputs.sha256").read_bytes()).hexdigest()
    except OSError:
        return None


def candidate_mark(op):
    """explorer.next carries this file from S0 on, so recovery can tell which Explorer is the candidate's."""
    return f".qaspa-upgrade-{op}"


VENVS = (("venv-indexer", "python3.11", "services/indexer/requirements.txt", False),
         ("venv-socket", "python3.10", "services/socket/requirements.txt", True))


def switch_files(home, op, to_seal, wheels, step=lambda name: None, build_venv=None):
    """S5 forward, one object at a time; `step(name)` journals each. Ends with bundle = candidate, explorer = the
    candidate's, new venvs built offline from the S0 wheels; the previous ones are *.prev-<op>."""
    home = Path(home)
    build_venv = build_venv or offline_venv
    if seal_of(home / "bundle") != to_seal:
        step("bundle")
        rename_exchange(home / "bundle", home / "bundle.next")
        fsync_dir(home)
    if (home / "bundle.next").exists():
        os.rename(home / "bundle.next", home / f"bundle.prev-{op}")
        if (home / "bundle.installed").exists():
            os.rename(home / "bundle.installed", home / f"bundle.prev-{op}.installed")
        fsync_dir(home)
    if not (home / "explorer" / candidate_mark(op)).exists():
        if not (home / "explorer.next" / candidate_mark(op)).exists():
            raise Refused(f"explorer.next is not operation {op}'s prepared Explorer")
        step("explorer")
        rename_exchange(home / "explorer", home / "explorer.next")
        fsync_dir(home)
    if (home / "explorer.next").exists():
        os.rename(home / "explorer.next", home / f"explorer.prev-{op}")
        fsync_dir(home)
    for venv, python, requirements, hashes in VENVS:
        if (home / f"{venv}.prev-{op}").exists() and (home / venv / ".qaspa-upgrade-complete").exists():
            continue
        step(venv)
        if not (home / f"{venv}.prev-{op}").exists():
            os.rename(home / venv, home / f"{venv}.prev-{op}")
        shutil.rmtree(home / venv, ignore_errors=True)
        build_venv(home / venv, python, home / "bundle" / requirements, Path(wheels) / venv.split("-")[1], hashes)
        (home / venv / ".qaspa-upgrade-complete").write_text(op + "\n")
        fsync_dir(home)


def offline_venv(path, python, requirements, wheels, hashes):
    subprocess.run([python, "-m", "venv", str(path)], check=True)
    subprocess.run([str(path / "bin/pip"), "install", "--quiet", "--no-index", "--find-links", str(wheels),
                    *(["--require-hashes"] if hashes else []), "-r", str(requirements)], check=True)


def switch_files_back(home, op, from_seal, to_seal):
    """Plan 4.7 in reverse, by facts, from any partial state of switch_files: venvs, Explorer, then the bundle. The
    candidate's objects are kept as *.failed-<op>. Idempotent."""
    home = Path(home)
    for venv, *_ in VENVS:
        previous = home / f"{venv}.prev-{op}"
        if previous.exists():
            if (home / venv).exists():
                failed = home / f"{venv}.failed-{op}"
                shutil.rmtree(failed, ignore_errors=True)
                os.rename(home / venv, failed)
            os.rename(previous, home / venv)
    if (home / f"explorer.prev-{op}").exists():
        if (home / "explorer").exists():
            os.rename(home / "explorer", home / f"explorer.failed-{op}")
        os.rename(home / f"explorer.prev-{op}", home / "explorer")
    elif (home / "explorer" / candidate_mark(op)).exists() and (home / "explorer.next").exists():
        rename_exchange(home / "explorer", home / "explorer.next")
    previous = home / f"bundle.prev-{op}"
    if seal_of(home / "bundle") == to_seal:
        if previous.exists():
            rename_exchange(home / "bundle", previous)
            os.rename(previous, home / f"bundle.failed-{op}")
        elif seal_of(home / "bundle.next") == from_seal:
            rename_exchange(home / "bundle", home / "bundle.next")
    record = home / "bundle.installed"
    if record.exists() and f"seal={from_seal}" not in record.read_text().splitlines():
        os.rename(record, home / f"bundle.failed-{op}.installed")   # the candidate's record
    if (home / f"bundle.prev-{op}.installed").exists() and not record.exists():
        os.rename(home / f"bundle.prev-{op}.installed", record)
    fsync_dir(home)
    if seal_of(home / "bundle") != from_seal:
        raise Refused(f"after the file switch-back, {home / 'bundle'} is not the previous release")

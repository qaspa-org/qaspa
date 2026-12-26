"""The services upgrade from PREPARED to DONE (S1-S7), the recovery of any operation that stopped between them, the
rollback of a DONE operation inside its window and the cleanup of a finished one
(docs/product/execution/SERVICES_UPGRADE_TECH_PLAN.md 4.1, 4.2, 4.3, 4.6, 4.11).

Every failure before DONE leads back to the previous release: there is no resume (plan 4.1). Recovery decides from
facts: which databases exist with which oid and comment, which bundle is installed (its seal), which processes live.
The journal only supplies names, oids and identities. Everything outside PostgreSQL and the files (stopping and
starting the Services, their status, the node) goes through `Host`, so tests can run the same steps against a real
database with stand-in services.
"""
import fcntl
import functools
import json
import os
import re
import subprocess
import sys
import time
from pathlib import Path

import pgconn
import upgrade_steps as st

HERE = Path(__file__).resolve().parent
STOP_ORDER = (("explorer", 15, "kill"), ("socket", 120, ""), ("api", 120, ""), ("indexer", 120, ""))
SERVICES = ("indexer", "api", "socket", "explorer", "indexer-restored")
MIGRATION_FLOOR_S = 600          # plan 3.2, decision 12.1 (6): statement_timeout = max(10 min, 5 x measured)
LOCK_TIMEOUT = "10s"
WINDOW_HOURS = 24                # plan 4.3 (5), decision 12.1 (5)
DUMP_DAYS = 30                   # plan 4.11, decision 12.1 (5)
NOMINAL_BPS = 10                 # pq-devnet-1 (plan fact 7); the pruning point moves this fast while the indexer catches up
IDENTITY_KEYS = ("network_name", "history_start_hash", "history_from_genesis")


class Failed(Exception):
    """A step that leads back to the previous release."""


class Host:
    """The Services and the node, through the bundle's own scripts. `tool` holds ops.sh of the candidate (plan 4.10)."""

    def __init__(self, home, tool):
        self.home, self.tool = Path(home), Path(tool)

    def _bash(self, script, *args, timeout=900, env=None):
        prelude = ('. "$OPS"; set -a; . "$QASPA_HOME/pilot.env"; set +a; LOGS=${PILOT_LOGS:-$LOGS}; '
                   'NODE_RPC=$PILOT_NODE1_RPC; ')
        return subprocess.run(["bash", "-c", prelude + script, "host", *args], capture_output=True, text=True,
                              timeout=timeout, env={**os.environ, "QASPA_HOME": str(self.home),
                                                    "OPS": str(self.tool / "ops.sh"), **(env or {})})

    def stop_services(self):
        """The tool's own stop_service, in cmd_stop's order and time limits; then every service verifiably stopped.
        Returns {name: state} of those still not stopped."""
        script = "; ".join(f"stop_service {n} {t} {e}".strip() + " || true" for n, t, e in STOP_ORDER)
        self._bash(script)
        return {n: s for n, s in self.service_states().items() if s != "stopped"}

    def service_states(self):
        """{service: state} for every service; a failed or incomplete answer counts as unknown, never as stopped."""
        r = self._bash('for s in "$@"; do echo "$s $(service_state "$s")"; done', *SERVICES)
        states = dict(line.split(" ", 1) for line in r.stdout.splitlines() if " " in line) if r.returncode == 0 else {}
        return {name: states.get(name) or "unknown" for name in SERVICES}

    def pilot(self, command, op=None, log=None, env=None):
        """pilot.sh <command> of the installed bundle; QASPA_UPGRADE_OP lets the operation's own start/stop through."""
        with open(log or os.devnull, "a") as out:
            r = subprocess.run(["bash", str(self.home / "bundle/services/release-bundle/pilot.sh"), command],
                               stdout=out, stderr=subprocess.STDOUT, timeout=3600,
                               env={**os.environ, "QASPA_HOME": str(self.home), **({"QASPA_UPGRADE_OP": op} if op else {}),
                                    **(env or {})})
        return r.returncode

    def node(self, command, params=None):
        script = ('cd "$QASPA_HOME/bundle/services/indexer" && INDEXER_LIVE_RPC=$NODE_RPC "$PY_INDEXER" -c '
                  '"import json, sys; from tests.live_check import rpc; print(json.dumps(rpc(sys.argv[1], json.loads(sys.argv[2]))))" '
                  '"$1" "$2"')
        r = self._bash(script, command, json.dumps(params or {}), timeout=120)
        if r.returncode != 0:
            raise Failed(f"node RPC {command} failed")
        return json.loads(r.stdout)

    def block_daa(self, block):
        r = self.node("getBlockRequest", {"hash": block, "includeTransactions": False})["getBlockResponse"]
        if r.get("error"):
            raise Failed(f"the node does not know block {block}")
        return int(r["block"]["header"]["daaScore"])

    def dag(self):
        d = self.node("getBlockDagInfoRequest")["getBlockDagInfoResponse"]
        return int(d["virtualDaaScore"]), d["pruningPointHash"]


HOST = None   # tests replace it; otherwise Host(home, tool)


def host_for(home, directory):
    return HOST or Host(home, directory / "tool")


def env_url(home):
    for line in (Path(home) / "services.env").read_text().splitlines():
        key, sep, value = line.partition("=")
        if sep and key.strip() == "DATABASE_URL":
            return value.strip().strip('"')
    raise Failed("services.env has no DATABASE_URL")


def session(url, op, name, dbname=None):
    conn = pgconn.Connection(url, dbname=dbname, connect_timeout=10)
    conn.query("SELECT set_config('application_name', $1, false)", (f"qaspa-upgrade-{op}-{name}",))
    return conn


def identity_rows(conn):
    return dict(conn.query("SELECT key, value FROM vars WHERE key = ANY($1::text[]) AND value IS NOT NULL",
                           ("{" + ",".join(IDENTITY_KEYS) + "}",)))


def cursor_of(conn):
    rows = conn.query("SELECT value FROM vars WHERE key = 'vspc_last_start_hash'")
    return rows[0][0] if rows else None


def write_json(path, value):
    temporary = Path(str(path) + ".tmp")
    with open(temporary, "w") as f:
        json.dump(value, f, indent=2)
        f.flush()
        os.fsync(f.fileno())
    os.replace(temporary, path)


def record_installed(home, seal, commit):
    """S5 step 4: bundle.installed of the candidate, written atomically (as ops.sh record_installed)."""
    path = Path(home) / "bundle.installed"
    temporary = Path(str(path) + ".tmp")
    with open(temporary, "w") as f:
        f.write(f"seal={seal}\ncommit={commit}\ninstalled={time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime())}\n")
        f.flush()
        os.fsync(f.fileno())
    os.replace(temporary, path)
    st.fsync_dir(home)


def started(journal, step):
    return any(s["step"] == step and s["status"] == "intent" for s in journal.record.get("steps", []))


def done(journal, step):
    return any(s["step"] == step and s["status"] == "done" for s in journal.record.get("steps", []))


def migration_plan(candidate, schema):
    """changes, rebuilt relations and the statement_timeout of the migrations after `schema` (plan 3.2, 3.4)."""
    manifest = json.loads((Path(candidate) / "release-manifest.json").read_text())
    entries = [e for e in manifest["db_schema"].get("migration_metadata", []) if e["version"] > schema]
    measured = [e["measured"]["seconds"] for e in entries if e.get("measured")]
    return ({c for e in entries for c in e["changes"]}, sorted({r for e in entries for r in e["rebuilds"]}),
            max(MIGRATION_FLOOR_S, 5 * max(measured, default=0)), manifest)


def space_recheck(conn, paths, rebuilds, with_copy):
    """Before S3 and S4 (plan 2): the copy (S3 only), the rebuilt relations and their WAL, with the reserve."""
    import upgrade
    size, max_wal, wal_keep = (int(v) for v in conn.query(
        "SELECT pg_database_size(current_database()), pg_size_bytes(current_setting('max_wal_size')), "
        "pg_size_bytes(current_setting('wal_keep_size'))")[0])
    r = sum(int(s or 0) for (s,) in conn.query(
        "SELECT pg_total_relation_size(to_regclass('public.' || quote_ident(n))) FROM unnest($1::text[]) n",
        ("{" + ",".join(rebuilds) + "}",))) if rebuilds else 0
    volumes = {}
    for role, path in (("T", paths["T"]), ("W", paths["W"]), ("K", paths["T"])):
        stat = os.statvfs(path)
        volumes[role] = (os.stat(path).st_dev, stat.f_bavail * stat.f_frsize, stat.f_blocks * stat.f_frsize)
    result = upgrade.space_check(size if with_copy else 0, r, max_wal + wal_keep, 0, volumes)
    if result["status"] != "ok":
        raise Failed(result["message"])
    return size


def locked(command):
    """upgrades/.lock (upgrade.command_lock) around a command, taken before it reads the journal: one prepare, apply,
    recover, rollback or cleanup of an installation at a time; a command called from another reuses it."""
    @functools.wraps(command)
    def run(home, op, *args, **kwargs):
        import upgrade
        with upgrade.command_lock(Path(home)) as held:
            if not held:
                print(f"upgrade.py: another upgrade command of this installation is running; {op}: nothing changed",
                      file=sys.stderr)
                return 2
            return command(home, op, *args, **kwargs)
    return run


# --- forward ------------------------------------------------------------------------------------------------------

@locked
def apply(home, op):
    import upgrade
    home = Path(home)
    directory = home / "upgrades" / op
    journal = upgrade.Journal.load(directory)
    if journal.record.get("state") != "PREPARED":
        print(f"upgrade.py: operation {op} is {journal.record.get('state')}, not PREPARED", file=sys.stderr)
        return 2
    host = host_for(home, directory)
    url, record = env_url(home), journal.record
    database, live_oid, schema = record["database"]["name"], record["database"]["oid"], record["from"]["schema"]
    candidate = home / "bundle.next"
    pilot_env = upgrade.read_env_file(home / "pilot.env")
    paths = {"T": pilot_env.get("UPGRADE_PG_DATA_FS", ""), "W": pilot_env.get("UPGRADE_PG_WAL_FS", "")}
    changes, rebuilds, timeout_s, manifest = migration_plan(candidate, schema)
    # S1: the holder first; a running pilot.sh refuses the operation before anything stops
    journal.mark("S1", "intent")
    try:
        record["holder"] = st.start_holder(home, directory / "tool")
    except st.Refused as e:
        record["steps"].pop()
        journal.write()
        print(f"UPGRADE_APPLY=REFUSED {op}: {e}")
        return 1
    journal.state("S1")
    watch, lock = None, None
    try:
        left = host.stop_services()
        if left:
            raise Failed(f"services not stopped: {left}")
        with session(url, op, "check", dbname="postgres") as service:
            foreign = st.wait_no_sessions(service, database)
        if foreign:
            raise Failed(f"sessions on {database} after the stop: {foreign}")
        journal.mark("S1", "done")
        # S2
        journal.state("S2")
        journal.mark("S2", "intent")
        with session(url, op, "fingerprint") as conn:
            columns = st.table_columns(conn)
            fingerprint = st.fingerprint(conn, columns, changes)
            identity, cursor = identity_rows(conn), cursor_of(conn)
        with session(url, op, "properties", dbname="postgres") as service:
            properties = st.database_properties(service, database)
        if properties["oid"] != live_oid:
            raise Failed(f"{database} has oid {properties['oid']}, not {live_oid} of the check")
        write_json(directory / "fingerprint-S2.json", {"columns": columns, "changes": sorted(changes), "tables": fingerprint})
        record.update(properties=properties, identity=identity, cursor=cursor,
                      cursor_daa=host.block_daa(cursor) if cursor else None)
        journal.mark("S2", "done")
        # S3
        journal.state("S3")
        with session(url, op, "space") as conn:
            copy_size = space_recheck(conn, paths, rebuilds, with_copy=True)
        free_before = st.free_bytes(paths["T"])[0]
        watch = st.SpaceWatch(url, op, [paths["T"], paths["W"]], live_oid)
        watch.start()
        journal.mark("S3", "intent")
        with session(url, op, "copy", dbname="postgres") as service:
            record["prev_oid"] = st.create_copy(service, database, op, live_oid)
        journal.mark("S3", "done", prev_oid=record["prev_oid"])
        used = free_before - st.free_bytes(paths["T"])[0]
        tolerance = max(copy_size // 10, 256 * 1024 * 1024)
        if copy_size > tolerance and used < copy_size - tolerance:
            raise Failed(f"UPGRADE_PG_DATA_FS {paths['T']} lost {used} bytes for a {copy_size}-byte copy: it is not the "
                         "file system of the PostgreSQL data")
        if watch.tripped:
            raise Failed(watch.tripped)
        # S4
        journal.state("S4")
        with session(url, op, "space") as conn:
            space_recheck(conn, paths, rebuilds, with_copy=False)
        lock = session(url, op, "lock")
        if lock.query("SELECT pg_try_advisory_lock($1::bigint)", (st.WRITER_LOCK_ID,)) != [("t",)]:
            raise Failed("another indexer holds the writer lock of the live database")
        journal.mark("S4", "intent")
        child_env = {**os.environ, **upgrade.read_env_file(home / "services.env"),
                     "MIGRATIONS_DIR": str(candidate / "services/migrations"),
                     "PGOPTIONS": f"-c lock_timeout={LOCK_TIMEOUT} -c statement_timeout={int(timeout_s * 1000)}",
                     "PGAPPNAME": f"qaspa-upgrade-{op}-migrate"}
        try:
            journal.child("migrate", [str(candidate / "services/bin/api"), "migrate"], env=child_env,
                          output=directory / "migrate.log")
        except upgrade.StepFailed as e:
            raise Failed(f"migration failed: {e}") from None
        if watch.tripped:
            raise Failed(watch.tripped)
        target = manifest["db_schema"]["version"]
        with session(url, op, "verify") as conn:
            applied = {int(v) for (v,) in conn.query("SELECT version_id FROM goose_db_version WHERE is_applied AND version_id > 0")}
            expected = {int(m[1]) for p in (candidate / "services/migrations").glob("*.sql") if (m := re.match(r"(\d+)_", p.name))}
            if applied != expected or max(applied) != target:
                raise Failed(f"after the migration the applied versions are {sorted(applied)}, not {sorted(expected)}")
            after = st.fingerprint(conn, columns, changes)
        write_json(directory / "fingerprint-S4.json", {"tables": after})
        differences = st.compare_fingerprints(fingerprint, after)
        if differences:
            raise Failed("the data changed beyond the declared changes: " + "; ".join(differences))
        watch.stop()
        watch = None
        journal.mark("S4", "done")
        # S5
        journal.state("S5")
        journal.mark("S5", "intent")
        st.switch_files(home, op, record["to"]["seal"], directory / "wheels",
                        step=lambda name: journal.mark(f"S5:{name}", "intent"))
        record_installed(home, record["to"]["seal"], record["to"]["commit"])
        journal.mark("S5", "done")
        # S6: the writer-lock session ends just before the candidate's indexer takes the lock itself
        journal.state("S6")
        lock.close()
        lock = None
        journal.mark("S6", "intent")
        s6_at = time.time()
        if host.pilot("start", op=op, log=directory / "start.log") != 0:
            raise Failed(f"pilot.sh start of the candidate failed (log {directory / 'start.log'})")
        journal.mark("S6", "done")
        # S7
        journal.state("S7")
        if host.pilot("status", log=directory / "status.log") != 0:
            raise Failed("pilot.sh status of the candidate is not OK")
        with session(url, op, "verify") as conn:
            now_identity, now_cursor = identity_rows(conn), cursor_of(conn)
        if now_identity != identity:
            raise Failed("the indexed chain identity changed")
        if record["cursor_daa"] is not None and host.block_daa(now_cursor) < record["cursor_daa"]:
            raise Failed("the index cursor is behind the S2 cursor")
        if record["cursor_daa"] is not None:
            # the candidate caught up from the S2 cursor during S6: a lower bound of the previous indexer's speed (4.3 (2))
            try:
                virtual = host.dag()[0]
            except Failed:
                virtual = record["cursor_daa"]
            if virtual > record["cursor_daa"] and time.time() > s6_at:
                record["catchup_rate"] = (virtual - record["cursor_daa"]) / (time.time() - s6_at)
        st.release_holder(record["holder"])
        record["done_at"] = time.time()
        record["window_end"], record["window_reason"] = window_end(record, host, catchup_limit(home))
        journal.state("DONE")
    except (Failed, st.Refused, pgconn.Refused, OSError, subprocess.SubprocessError) as e:
        if watch is not None:
            watch.stop()
        if lock is not None:
            lock.close()
        record["failure"] = pgconn.redact(str(e), url)
        journal.write()
        print(f"UPGRADE_APPLY=FAILED {op} in {record['state']}: {record['failure']}; returning to the previous release")
        return 10 + recover(home, op)
    print(f"UPGRADE_APPLY=DONE {op}: schema {schema} -> {manifest['db_schema']['version']}; rollback possible until "
          f"{utc(record['window_end'])} ({record['window_reason']}), then only forward. "
          f"{st.copy_name(database, op, 'prev')} is kept until then; remove it with cleanup")
    return 0


# --- back (4.2, 4.3, 4.6) -----------------------------------------------------------------------------------------

def utc(epoch):
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(epoch))


def catchup_limit(home, given=None):
    """The previous pilot.sh's catch-up limit: --catchup-seconds, else pilot.env's PILOT_CATCHUP_SECONDS, else its
    default (pilot.sh: ${PILOT_CATCHUP_SECONDS:-1800})."""
    import upgrade
    return given or int(upgrade.read_env_file(Path(home) / "pilot.env").get("PILOT_CATCHUP_SECONDS") or 1800)


def window_end(record, host, limit):
    """The earliest end of the rollback window after DONE (plan 4.3): the retention (5), the node's pruning point
    reaching the S2 cursor less the catch-up margin (1), the previous indexer's catch-up exceeding the limit (2)."""
    ends = [(record["done_at"] + WINDOW_HOURS * 3600, f"{WINDOW_HOURS} h retention")]
    if record.get("cursor_daa") is not None:
        try:
            virtual, pruning = host.dag()
            pruning_daa = host.block_daa(pruning)
        except Failed as e:
            return ends[0][0], f"at most {WINDOW_HOURS} h; the node could not be asked ({e}), rollback checks it again"
        margin = record["cursor_daa"] - NOMINAL_BPS * limit - pruning_daa
        if pruning_daa > 0:   # a pruning point at Genesis: nothing is pruned yet
            ends.append((time.time() + max(margin, 0) / NOMINAL_BPS, "the nodes prune the history after the S2 cursor"))
        if record.get("catchup_rate"):
            spare = limit * record["catchup_rate"] - (virtual - record["cursor_daa"])
            ends.append((time.time() + max(spare, 0) / NOMINAL_BPS,
                         f"the previous indexer's catch-up would pass {limit} s"))
    return min(ends)


def window(home, journal, host, service, given=None):
    """Plan 4.3 before anything is renamed. Conditions 1, 3 and 4 always; after DONE also 2 (catch-up time against the
    limit, from the candidate's measured catch-up, or an explicit --catchup-seconds) and 5 (retention). Before DONE
    condition 2 is reported, not enforced: a previous indexer that does not catch up ends in RESTORED_STOPPED."""
    record = journal.record
    after_done = record.get("done_at") is not None
    if after_done and time.time() > record["done_at"] + WINDOW_HOURS * 3600:
        raise Failed(f"DONE at {utc(record['done_at'])} is more than {WINDOW_HOURS} h ago; the rollback window is "
                     "closed: only the forward path remains (plan 4.3)")
    if after_done:
        h, op = Path(home), record["op"]
        missing = [str(p) for p in [h / f"explorer.prev-{op}", *(h / f"{v}.prev-{op}" for v, *_ in st.VENVS)]
                   if not p.is_dir()]
        if st.seal_of(h / "bundle") != record["to"]["seal"] or st.seal_of(h / f"bundle.prev-{op}") != record["from"]["seal"]:
            missing.append(f"bundle = the candidate and bundle.prev-{op} = the previous release")
        if missing:
            raise Failed(f"the previous release's files are not in place ({', '.join(missing)}); only the forward path "
                         "remains (plan 4.3)")
    database, op = record["database"]["name"], record["op"]
    prev = st.copy_name(database, op, "prev")
    rows = service.query("SELECT oid::text, datallowconn::text, shobj_description(oid, 'pg_database') FROM pg_database "
                         "WHERE datname = $1", (prev,))
    live = st.database_oid(service, database)
    if live != record.get("prev_oid"):
        if not rows or rows[0][0] != record.get("prev_oid") or rows[0][1] != "false" \
                or not (rows[0][2] or "").startswith(f"qaspa-upgrade {op} "):
            raise Failed(f"{prev} is not this operation's closed copy (oid {record.get('prev_oid')}); the rollback "
                         "point is gone: only the forward path remains (plan 4.3)")
    if st.seal_of(home / "bundle") != record["from"]["seal"] and \
            st.seal_of(home / f"bundle.prev-{op}") != record["from"]["seal"] and \
            st.seal_of(home / "bundle.next") != record["from"]["seal"]:
        raise Failed("the previous bundle is gone; only the forward path remains (plan 4.3)")
    if record.get("cursor_daa") is not None:
        virtual, pruning = host.dag()
        pruning_daa = host.block_daa(pruning)
        catchup = catchup_limit(home, given)
        if after_done:
            rate = record.get("catchup_rate")
            if rate:
                estimate = (virtual - record["cursor_daa"]) / rate
                print(f"   window: the previous indexer catches up {virtual - record['cursor_daa']} DAA in about "
                      f"{estimate:.0f} s (limit {catchup} s); the API starts after that")
                if estimate > catchup:
                    raise Failed(f"the previous indexer would need about {estimate:.0f} s to catch up, more than {catchup} "
                                 "s: give --catchup-seconds <s> (the downtime grows with it) or take the forward path")
            elif not given:
                raise Failed("the catch-up speed was not measured: give --catchup-seconds <s> for the previous "
                             "indexer (the downtime grows with it)")
        # a pruning point at Genesis (DAA 0) has pruned nothing: a young chain keeps its whole history
        if pruning_daa > 0 and pruning_daa > record["cursor_daa"] - NOMINAL_BPS * catchup:
            raise Failed(f"the node's pruning point (DAA {pruning_daa}) is too close to the S2 cursor (DAA "
                         f"{record['cursor_daa']}) for the previous indexer to catch up; only the forward path remains")
        print(f"   window: {virtual - record['cursor_daa']} DAA to catch up; pruning point DAA {pruning_daa}")


@locked
def recover(home, op):
    """Any state from S1 to S7, RETURNED included, back to the previous release (plan 4.2 table)."""
    import upgrade
    home = Path(home)
    directory = home / "upgrades" / op
    journal = upgrade.Journal.load(directory)
    record = journal.record
    host = host_for(home, directory)
    url = env_url(home)
    database = record["database"]["name"]
    if record["state"] != "RETURNED":
        # the holder survives a killed tool, not a reboot (4.8): the first command brings it back before acting. A tool
        # killed after starting it but before journaling it left it running unrecorded: adopt that one
        if not st.alive(record.get("holder")) and (orphans := st.find_holders(home, directory / "tool")):
            record["holder"] = orphans[0]
            journal.write()
        if not st.alive(record.get("holder")):
            try:
                record["holder"] = st.start_holder(home, directory / "tool")
                journal.write()
            except st.Refused as e:
                print(f"upgrade.py: {e}; recovery waits for that pilot.sh", file=sys.stderr)
                return 2
        migrated = started(journal, "S4")
        try:
            with session(url, op, "recover", dbname="postgres") as service:
                if migrated and not started(journal, "return"):
                    window(home, journal, host, service, record.get("catchup_seconds"))
        except Failed as e:
            if record["state"] == "ROLLBACK":   # nothing was stopped yet: the candidate stays DONE
                st.release_holder(record.get("holder"))
                record["rollback_refused"] = str(e)
                journal.state("DONE")
                print(f"UPGRADE_ROLLBACK=REFUSED {op}: {e}; the operation stays DONE", file=sys.stderr)
                return 2
            print(f"UPGRADE_RECOVER=REFUSED {op}: {e}", file=sys.stderr)
            return 2
        journal.mark("return", "intent")
        left = host.stop_services()
        if left:
            return incomplete(journal, directory, f"services still alive: {left}")
        upgrade.kill_children(journal)
        with session(url, op, "recover", dbname="postgres") as service:
            st.end_operation_sessions(service, op)
            foreign = st.wait_no_sessions(service, database)
            if foreign and migrated:
                print(f"UPGRADE_RECOVER=REFUSED {op}: sessions on {database}: {foreign}; stop those readers, then "
                      f"run recover {op}", file=sys.stderr)
                return 2
            if migrated:
                print(f"   database: {st.swap_back(service, database, op, record['prev_oid'], record['properties'])}")
            elif started(journal, "S3"):
                copy = st.drop_copy(service, database, op, "prev", record["database"]["oid"], before_migration=True,
                                    copy_oid=record.get("prev_oid"))
                print(f"   copy: {copy}")
                orphans = st.orphan_directories(service)
                note = ("orphan check unavailable (no EXECUTE on pg_ls_dir): compare the data file system's free "
                        "space with the operation's start" if orphans is None else f"orphan base/ directories: {orphans or 'none'}")
                # one write: a kept, unproven copy must stay in front of the operator next to the orphan check
                (directory / "RECOVERY.txt").write_text((f"{copy}\n" if copy.startswith("kept") else "") + note + "\n")
        st.switch_files_back(home, op, record["from"]["seal"], record["to"]["seal"])
        for leftover in (home / "bundle.next", home / "explorer.next"):
            if leftover.exists() and st.seal_of(leftover) != record["from"]["seal"]:
                upgrade.remove_tree(leftover)
        journal.mark("return", "done")
        journal.state("RETURNED")
    # released on every entry: a tool killed between RETURNED and this release left the holder, which the previous
    # release's pilot.sh would wait for
    st.release_holder(record.get("holder"))
    for orphan in st.find_holders(home, directory / "tool"):
        st.release_holder(orphan)
    # 4.6 step 7: the previous release starts by itself (its pilot.sh takes pilot.lock); only a verified start is RESTORED
    catchup = {"PILOT_CATCHUP_SECONDS": str(record["catchup_seconds"])} if record.get("catchup_seconds") else None
    started_ok = host.pilot("start", op=op, log=directory / "restore-start.log", env=catchup) == 0
    with session(url, op, "verify") as conn:
        same = identity_rows(conn) == record.get("identity", identity_rows(conn))
    if started_ok and same and host.pilot("status", log=directory / "restore-status.log") == 0:
        journal.state("RESTORED")
        print(f"UPGRADE_RECOVER=RESTORED {op}: the previous release runs on the previous database")
        return 0
    host.pilot("stop", op=op, log=directory / "restore-stop.log")
    alive = {n: s for n, s in host.service_states().items() if s != "stopped"}
    if alive:
        return incomplete(journal, directory, f"the previous release did not start and did not stop: {alive}")
    journal.state("RESTORED_STOPPED")
    (directory / "RECOVERY.txt").open("a").write(
        "RESTORED_STOPPED: database and files are the previous release's; its start did not become ready. "
        "Inspect logs, then pilot.sh start.\n")
    print(f"UPGRADE_RECOVER=RESTORED_STOPPED {op}: the previous release is in place but stopped; see RECOVERY.txt")
    return 0


@locked
def rollback(home, op, catchup_seconds=None):
    """Plan 4.6 after DONE: the lock holder first, so no cleanup, recover or pilot.sh runs meanwhile; then the journal
    is read and the window checked before anything changes; then state ROLLBACK and the same return as recover (which
    also finishes a rollback cut short)."""
    import upgrade
    home = Path(home)
    directory = home / "upgrades" / op
    try:
        holder = st.start_holder(home, directory / "tool")
    except st.Refused as e:
        print(f"UPGRADE_ROLLBACK=REFUSED {op}: {e}", file=sys.stderr)
        return 2
    try:
        journal = upgrade.Journal.load(directory)
        record = journal.record
        if record.get("state") != "DONE":
            raise Failed(f"operation {op} is {record.get('state')}; rollback is for DONE only (before DONE: recover)")
        if record.get("cleaned"):
            raise Failed(f"cleaned up at {utc(record['cleaned'])}; only the forward path remains")
        configured = upgrade.read_env_file(home / "pilot.env").get("PILOT_CATCHUP_SECONDS")
        if catchup_seconds and configured and int(configured) != catchup_seconds:
            raise Failed(f"pilot.env sets PILOT_CATCHUP_SECONDS={configured}, which the previous pilot.sh would use "
                         f"instead of {catchup_seconds}; change it there")
        host = host_for(home, directory)
        with session(env_url(home), op, "rollback", dbname="postgres") as service:
            window(home, journal, host, service, catchup_seconds)
        record["holder"] = holder
        record.update(rollback_at=time.time(), **({"catchup_seconds": catchup_seconds} if catchup_seconds else {}))
        record.pop("rollback_refused", None)
        journal.state("ROLLBACK")
    except Failed as e:
        st.release_holder(holder)
        print(f"UPGRADE_ROLLBACK=REFUSED {op}: {e}", file=sys.stderr)
        return 2
    except BaseException:
        st.release_holder(holder)   # nothing changed yet: the journal still says DONE
        raise
    journal.mark("rollback", "intent")
    print(f"UPGRADE_ROLLBACK {op}: the candidate stops; the S2 copy becomes the live database; the migrated one is kept "
          f"as {st.copy_name(record['database']['name'], op, 'failed')}")
    return recover(home, op)


@locked
def cleanup(home, op, no_rollback=False):
    """Plan 4.11: what a finished operation leaves. DONE: __prev_<op> and the previous release's files, only after the
    window or with --no-rollback. RESTORED(_STOPPED): __failed_<op> and the candidate's files. Any: the wheels; the
    dump only after 30 days. The journal and the tool copy stay."""
    import upgrade
    home = Path(home)
    directory = home / "upgrades" / op
    # the same pilot.lock as rollback's holder, held by this process until it exits: the journal is read only after
    # it, so a rollback, recover or pilot.sh either finished before or starts after; a killed cleanup frees it
    lock = os.open(home / "pilot.lock", os.O_WRONLY | os.O_CREAT | os.O_APPEND | os.O_CLOEXEC, 0o600)
    try:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        os.close(lock)
        print(f"UPGRADE_CLEANUP=REFUSED {op}: pilot.lock is held (a pilot.sh, or the lock holder of an operation); "
              "retry when it is free", file=sys.stderr)
        return 2
    try:
        return cleanup_locked(home, op, directory, no_rollback)
    finally:
        os.close(lock)


def cleanup_locked(home, op, directory, no_rollback):
    import upgrade
    journal = upgrade.Journal.load(directory)
    record = journal.record
    state = record.get("state")
    if state not in upgrade.FINAL:
        print(f"UPGRADE_CLEANUP=REFUSED {op}: {state} is not finished; run recover {op} first", file=sys.stderr)
        return 2
    database = record.get("database", {}).get("name")
    removed = []
    if state == "DONE" and not record.get("cleaned"):
        end = record.get("window_end", record["done_at"] + WINDOW_HOURS * 3600)
        if time.time() < end and not no_rollback:
            print(f"UPGRADE_CLEANUP=REFUSED {op}: the rollback window is open until {utc(end)}; after cleanup only the "
                  "forward path remains. Wait, or confirm with --no-rollback", file=sys.stderr)
            return 2
        kind, files = "prev", ("bundle.prev-{op}", "bundle.prev-{op}.installed", "explorer.prev-{op}",
                               *(f"{v}.prev-{{op}}" for v, *_ in st.VENVS))
    elif state in ("RESTORED", "RESTORED_STOPPED"):
        kind, files = "failed", ("bundle.failed-{op}", "bundle.failed-{op}.installed", "explorer.failed-{op}",
                                 *(f"{v}.failed-{{op}}" for v, *_ in st.VENVS))
    else:
        kind, files = None, ()
    journal.mark("cleanup", "intent")
    if kind and database:
        try:
            with session(env_url(home), op, "cleanup", dbname="postgres") as service:
                copy_oid = record.get("prev_oid") if kind == "prev" else None
                dropped = st.drop_copy(service, database, op, kind, record["database"]["oid"], copy_oid=copy_oid)
                removed.append(f"{st.copy_name(database, op, kind)}: {dropped}")
        except st.Refused as e:
            print(f"UPGRADE_CLEANUP=REFUSED {op}: {e}", file=sys.stderr)
            return 2
    for name in (*files, f"upgrades/{op}/wheels"):
        path = home / name.format(op=op)
        if path.exists() or path.is_symlink():
            upgrade.remove_tree(path) if path.is_dir() else path.unlink()
            removed.append(name.format(op=op))
    dump_path = record.get("dump", {}).get("path")
    if dump_path and (dump := Path(dump_path)).exists():
        if time.time() - dump.stat().st_mtime > DUMP_DAYS * 86400:
            dump.unlink()
            removed.append(str(dump))
        else:
            print(f"   {dump} is kept until {utc(dump.stat().st_mtime + DUMP_DAYS * 86400)} ({DUMP_DAYS} days)")
    st.fsync_dir(home)
    record["cleaned"] = time.time()
    journal.mark("cleanup", "done")
    print(f"UPGRADE_CLEANUP=DONE {op}: removed {', '.join(removed) or 'nothing'}"
          + ("; the rollback is no longer possible" if kind == "prev" else ""))
    return 0


def incomplete(journal, directory, reason):
    journal.record["failure"] = reason
    journal.state("RESTORE_INCOMPLETE")
    (directory / "RECOVERY.txt").open("a").write(f"RESTORE_INCOMPLETE: {reason}. The lock holder stays; run recover again.\n")
    print(f"UPGRADE_RECOVER=RESTORE_INCOMPLETE {journal.record['op']}: {reason}", file=sys.stderr)
    return 3

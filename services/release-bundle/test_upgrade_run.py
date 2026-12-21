"""upgrade.py apply, recover, rollback and cleanup (upgrade_run.py): S1-S7 on a real database, real directories and a
real lock holder, with the Services and the node replaced by FakeHost; the kill matrix of plan 8.2 over every journal
point; the rollback window of plan 4.3 and the DROP guard of plan 4.11."""
import ctypes.util
import fcntl
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import unittest
import unittest.mock
from pathlib import Path

import pgconn
import upgrade
import upgrade_run
import upgrade_steps as st

HERE = Path(__file__).resolve().parent
LIBPQ = ctypes.util.find_library("pq") is not None or Path("/usr/lib/x86_64-linux-gnu/libpq.so.5").exists()
DB_URL = os.getenv("PREFLIGHT_TEST_DATABASE_URL")
LINUX = Path("/proc/sys/kernel/random/boot_id").exists()
OP = "20261220T130000Z-0badf00d"
ROLE, DB = "qaspa_run_svc", "qaspa_run_live"
PASSWORD = "Svc-pw-4c1f9e"   # distinctive, so that a leak into argv or a file is found
KILL_POINTS = ("S1:done", "S2:intent", "S2:done", "S3:intent", "S3:done", "S4:intent", "S4:done", "S5:intent",
               "S5:bundle:intent", "S5:explorer:intent", "S5:venv-indexer:intent", "S5:venv-socket:intent",
               "S5:done", "S6:intent", "S6:done")

FAKE_API = f'''#!{sys.executable}
"""api migrate stand-in: applies migration 2 the way goose does (no transaction around the whole), connecting with
the environment libpq reads (PGOPTIONS, PGAPPNAME). FAKE_MIGRATE_FAIL=1 fails after the DDL."""
import os, sys
sys.path.insert(0, {str(HERE)!r})
import pgconn
conn = pgconn.Connection(os.environ["DATABASE_URL"])
assert conn.query("SHOW lock_timeout") == [("10s",)], conn.query("SHOW lock_timeout")
assert conn.query("SELECT current_setting('application_name')")[0][0].endswith("-migrate")
conn.query("ALTER TABLE outputs ADD COLUMN spent boolean")
if os.environ.get("FAKE_MIGRATE_FAIL"):
    sys.exit(1)
conn.query("INSERT INTO goose_db_version (version_id, is_applied) VALUES (2, true)")
'''


class FakeHost:
    """The Services and the node: every call is appended to calls.jsonl with the installed bundle's seal."""

    def __init__(self, home):
        self.home = Path(home)

    def log(self, **entry):
        with open(self.home / "calls.jsonl", "a") as f:
            f.write(json.dumps({**entry, "bundle": st.seal_of(self.home / "bundle")}) + "\n")

    def stop_services(self):
        self.log(call="stop")
        return {}

    def service_states(self):
        return {s: "stopped" for s in ("indexer", "api", "socket", "explorer")}

    def pilot(self, command, op=None, log=None, env=None):
        self.log(call=command, op=op, catchup=(env or {}).get("PILOT_CATCHUP_SECONDS"))
        return int(os.environ.get(f"FAKE_{command.upper()}_RC", "0"))

    def block_daa(self, block):
        return int(os.environ.get("FAKE_PRUNING_DAA", "0")) if block == "pruning" else 5_000_000

    def dag(self):
        return int(os.environ.get("FAKE_VIRTUAL_DAA", "5000100")), "pruning"


DRIVER = (
    "import os, sys\n"
    "sys.path.insert(0, os.environ['TEST_DIR'])\n"
    "import upgrade, upgrade_run, upgrade_steps as st, test_upgrade_run as t\n"
    "upgrade_run.HOST = t.FakeHost(sys.argv[2])\n"
    "st.offline_venv = lambda path, *a: (path.mkdir(), (path / 'which').write_text('B'))\n"
    "upgrade.space_check = lambda *a: {'status': 'ok', 'message': ''}\n"
    "st.WATCH_FLOOR_BYTES = st.WATCH_FLOOR_SHARE = 0\n"
    "sys.exit(upgrade.main([sys.argv[1], '--home', sys.argv[2], *sys.argv[3:]]))\n")


class ArgvWatch(threading.Thread):
    """Plan 8.2: samples the argv of every process this test started (TEST_DIR in its environment) while a command
    runs; a connection string or the password must never be there."""

    def __init__(self, marker):
        super().__init__(daemon=True)
        self.marker, self.leaks, self.halt = marker.encode(), set(), threading.Event()

    def run(self):
        needles = (b"postgresql://", b"postgres://", PASSWORD.encode())
        while not self.halt.is_set():
            for pid in os.listdir("/proc"):
                if not pid.isdigit() or int(pid) == os.getpid():
                    continue
                try:
                    if self.marker not in Path(f"/proc/{pid}/environ").read_bytes():
                        continue
                    argv = Path(f"/proc/{pid}/cmdline").read_bytes()
                except OSError:
                    continue
                if any(n in argv for n in needles):
                    self.leaks.add(argv.replace(b"\0", b" ").decode(errors="replace").replace(PASSWORD, "<password>"))
            time.sleep(0.02)


def seal(text):
    return hashlib.sha256(text.encode()).hexdigest()


@unittest.skipUnless(LINUX and LIBPQ and DB_URL and shutil.which("flock"),
                     "Linux, flock, libpq and PREFLIGHT_TEST_DATABASE_URL required")
class ApplyAndRecover(unittest.TestCase):

    @classmethod
    def setUpClass(cls):
        cls.admin = pgconn.Connection(DB_URL)
        cls.drop_all()
        cls.admin.query(f"DROP ROLE IF EXISTS {ROLE}")
        cls.admin.query(f"CREATE ROLE {ROLE} LOGIN CREATEDB PASSWORD '{PASSWORD}'")
        parsed = pgconn.fields(DB_URL)
        cls.url = f"postgresql://{ROLE}:{PASSWORD}@{parsed['host'].value}:{parsed['port'].value if 'port' in parsed else '5432'}/{DB}"

    @classmethod
    def drop_all(cls):
        for name in (DB, st.copy_name(DB, OP, "prev"), st.copy_name(DB, OP, "failed")):
            cls.admin.query(f'DROP DATABASE IF EXISTS "{name}"')

    @classmethod
    def tearDownClass(cls):
        cls.drop_all()
        cls.admin.query(f"DROP ROLE IF EXISTS {ROLE}")
        cls.admin.close()

    def setUp(self):
        self.drop_all()
        self.admin.query(f"CREATE DATABASE {DB} OWNER {ROLE}")
        with pgconn.Connection(self.url) as conn:
            conn.query("CREATE TABLE goose_db_version (id serial, version_id bigint NOT NULL, is_applied boolean NOT NULL)")
            conn.query("INSERT INTO goose_db_version (version_id, is_applied) VALUES (0, true), (1, true)")
            conn.query("CREATE TABLE outputs (id bigint PRIMARY KEY, amount numeric)")
            conn.query("INSERT INTO outputs SELECT g, g FROM generate_series(1, 300) g")
            conn.query("CREATE TABLE vars (key text PRIMARY KEY, value text)")
            conn.query("INSERT INTO vars VALUES ('network_name', 'pq-devnet-1'), ('history_start_hash', 'ab'), "
                       "('history_from_genesis', 'true'), ('vspc_last_start_hash', 'cursor')")
            conn.query(f"COMMENT ON DATABASE {DB} IS 'pilot services'")
            self.columns, self.s2 = st.table_columns(conn), st.fingerprint(conn)
        with pgconn.Connection(self.url, dbname="postgres") as service:
            self.live_oid = st.database_oid(service, DB)
        self.home = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.home, True)
        h = self.home
        self.from_seal, self.to_seal = seal("A\n"), seal("B\n")
        for name, mark in (("bundle", "A"), ("bundle.next", "B")):
            (h / name / "services/migrations").mkdir(parents=True)
            (h / name / "artifact-inputs.sha256").write_text(f"{mark}\n")
            (h / name / "services/migrations/001_init.sql").write_text("-- 1\n")
            for req in ("indexer", "socket"):
                (h / name / f"services/{req}").mkdir()
                (h / name / f"services/{req}/requirements.txt").write_text("")
        (h / "bundle.next/services/migrations/002_spent.sql").write_text("-- 2\n")
        (h / "bundle.next/release-manifest.json").write_text(json.dumps({"db_schema": {"version": 2, "migration_metadata": [
            {"version": 2, "rebuilds": [], "changes": [], "measured": None}]}}))
        (h / "bundle.next/services/bin").mkdir()
        (h / "bundle.next/services/bin/api").write_text(FAKE_API)
        (h / "bundle.next/services/bin/api").chmod(0o755)
        (h / "bundle.installed").write_text(f"seal={self.from_seal}\ncommit={'a' * 40}\n")
        for name, mark in (("explorer", "A"), ("explorer.next", "B"), ("venv-indexer", "A"), ("venv-socket", "A")):
            (h / name).mkdir()
            (h / name / "which").write_text(mark)
        (h / "explorer.next" / st.candidate_mark(OP)).write_text(OP)
        (h / "services.env").write_text(f'DATABASE_URL="{self.url}"\n')
        (h / "pilot.env").write_text(f"PILOT_INSTANCE=ci\nUPGRADE_PG_DATA_FS={h}\nUPGRADE_PG_WAL_FS={h}\n")
        directory = h / "upgrades" / OP
        (directory / "wheels").mkdir(parents=True)
        (directory / "tool").mkdir()
        for name in upgrade.TOOL_FILES:
            shutil.copy(HERE / name, directory / "tool" / name)
        upgrade.Journal(directory, {
            "schema": "qaspa.services.upgrade.v1", "op": OP, "state": "PREPARED", "steps": [],
            "from": {"seal": self.from_seal, "commit": "a" * 40, "schema": 1},
            "to": {"seal": self.to_seal, "commit": "b" * 40, "schema": 2},
            "database": {"name": DB, "oid": self.live_oid}}).write()
        self.directory = directory
        self.addCleanup(self.release_holder)

    def release_holder(self):
        try:
            st.release_holder(json.loads((self.directory / "state.json").read_text()).get("holder"))
        except (OSError, ValueError, st.Refused):
            pass

    def run_tool(self, command, *options, **env):
        marker = f"QASPA_TEST_RUN={self.home}"
        watch = ArgvWatch(marker)
        watch.start()
        try:
            r = subprocess.run([sys.executable, "-B", "-c", DRIVER, command, str(self.home), *options, OP],
                               cwd=self.directory / "tool", capture_output=True, text=True, timeout=300,
                               env={**os.environ, "TEST_DIR": str(HERE), "QASPA_TEST_RUN": str(self.home), **env})
        finally:
            watch.halt.set()
            watch.join()
        self.assertEqual(watch.leaks, set(), "a connection string or the password in a child's argv")
        leaked = [str(p) for p in self.directory.rglob("*") if p.is_file() and PASSWORD.encode() in p.read_bytes()]
        self.assertEqual(leaked, [], "the password in the operation's files")
        self.assertNotIn(PASSWORD, r.stdout + r.stderr)
        return r

    def state(self):
        return json.loads((self.directory / "state.json").read_text())

    def calls(self):
        path = self.home / "calls.jsonl"
        return [json.loads(l) for l in path.read_text().splitlines()] if path.exists() else []

    def lock_free(self):
        return subprocess.run(["flock", "-n", str(self.home / "pilot.lock"), "true"]).returncode == 0

    def assert_previous_release(self, migrated):
        h = self.home
        self.assertEqual(st.seal_of(h / "bundle"), self.from_seal)
        self.assertEqual((h / "explorer/which").read_text(), "A")
        self.assertEqual([(h / v / "which").read_text() for v in ("venv-indexer", "venv-socket")], ["A", "A"])
        self.assertEqual((h / "bundle.installed").read_text().splitlines()[0], f"seal={self.from_seal}")
        self.assertFalse((h / "bundle.next").exists() or (h / "explorer.next").exists())
        with pgconn.Connection(self.url) as conn:
            self.assertEqual(st.compare_fingerprints(self.s2, st.fingerprint(conn, self.columns)), [])
            self.assertEqual(conn.query("SELECT max(version_id) FROM goose_db_version WHERE is_applied"), [("1",)])
            self.assertEqual(st.table_columns(conn)["outputs"], ["id", "amount"])
        with pgconn.Connection(self.url, dbname="postgres") as service:
            live = st.database_properties(service, DB)
            self.assertEqual(live["comment"], "pilot services")
            failed = st.database_oid(service, st.copy_name(DB, OP, "failed"))
            self.assertIsNone(st.database_oid(service, st.copy_name(DB, OP, "prev")))
            if migrated:
                self.assertEqual(failed, self.live_oid)   # the migrated database is kept for inspection
                self.assertNotEqual(live["oid"], self.live_oid)
            else:
                self.assertIsNone(failed)
                self.assertEqual(live["oid"], self.live_oid)
        self.assertTrue(self.lock_free())

    def test_apply_reaches_done(self):
        r = self.run_tool("apply")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(self.state()["state"], "DONE")
        h = self.home
        self.assertEqual(st.seal_of(h / "bundle"), self.to_seal)
        self.assertEqual(st.seal_of(h / f"bundle.prev-{OP}"), self.from_seal)
        self.assertEqual((h / "bundle.installed").read_text().splitlines()[0], f"seal={self.to_seal}")
        self.assertEqual((h / "explorer/which").read_text(), "B")
        with pgconn.Connection(self.url) as conn:
            self.assertEqual(st.table_columns(conn)["outputs"], ["id", "amount", "spent"])
        with pgconn.Connection(self.url, dbname="postgres") as service:
            self.assertEqual(st.database_oid(service, DB), self.live_oid)
            prev = st.copy_name(DB, OP, "prev")
            self.assertEqual(service.query("SELECT datallowconn::text FROM pg_database WHERE datname = $1", (prev,)), [("false",)])
        self.assertEqual([(c["call"], c["bundle"]) for c in self.calls()],
                         [("stop", self.from_seal), ("start", self.to_seal), ("status", self.to_seal)])
        self.assertEqual(self.calls()[1]["op"], OP)
        self.assertTrue(self.lock_free())
        self.assertTrue((self.directory / "fingerprint-S2.json").exists() and (self.directory / "fingerprint-S4.json").exists())
        state = self.state()
        self.assertGreater(state["catchup_rate"], 0)
        self.assertLessEqual(state["window_end"], state["done_at"] + 24 * 3600)
        self.assertIn("rollback possible until", r.stdout)

    def test_apply_and_recover_wait_for_another_upgrade_command(self):
        lock = open(self.home / "upgrades/.lock", "a")   # a prepare (or another command) in flight
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            results = [self.run_tool(command) for command in ("apply", "recover")]
        finally:
            lock.close()
        for r in results:
            self.assertEqual(r.returncode, 2, r.stdout + r.stderr)
            self.assertIn("another upgrade command", r.stderr)
        self.assertEqual(self.state()["state"], "PREPARED")
        self.assertEqual(self.calls(), [])
        self.assertTrue(self.lock_free())
        r = self.run_tool("apply")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(self.state()["state"], "DONE")

    def test_a_failed_migration_returns_to_the_previous_release(self):
        r = self.run_tool("apply", FAKE_MIGRATE_FAIL="1")
        self.assertEqual(r.returncode, 10, r.stdout + r.stderr)
        self.assertIn("migration failed", self.state()["failure"])
        self.assertEqual(self.state()["state"], "RESTORED")
        self.assert_previous_release(migrated=True)
        self.assertEqual([c["call"] for c in self.calls()], ["stop", "stop", "start", "status"])
        self.assertEqual(self.calls()[2]["bundle"], self.from_seal)

    def test_a_foreign_session_after_the_stop_returns_without_touching_the_database(self):
        with pgconn.Connection(self.url) as reader:
            reader.query("SET application_name = 'admin'")
            r = self.run_tool("apply")
        self.assertEqual(r.returncode, 10, r.stdout + r.stderr)
        self.assertIn("sessions on", self.state()["failure"])
        self.assert_previous_release(migrated=False)

    def test_a_kill_at_every_journal_point_is_recovered(self):
        for point in KILL_POINTS:
            with self.subTest(point=point):
                if point != KILL_POINTS[0]:
                    self.setUp()
                killed = self.run_tool("apply", QASPA_UPGRADE_KILL_AT=point)
                self.assertEqual(killed.returncode, -9, killed.stdout + killed.stderr)
                holder = self.state().get("holder")
                self.assertTrue(st.alive(holder), "the holder outlives the killed tool")
                self.assertFalse(self.lock_free(), "no pilot.sh can take the instance meanwhile")
                r = self.run_tool("recover")
                self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
                self.assertEqual(self.state()["state"], "RESTORED")
                migrated = any(s["step"] == "S4" and s["status"] == "intent" for s in self.state()["steps"])
                self.assert_previous_release(migrated=migrated)
                self.assertEqual(self.calls()[-2:][0]["call"], "start")
                self.assertEqual(self.calls()[-2]["bundle"], self.from_seal)
                self.release_holder()

    def test_an_unproven_copy_is_kept_and_reported_with_the_orphan_check(self):
        """A kill at S3 intent with an unmarked database already under the copy's name: recovery keeps it and the
        RECOVERY.txt note names it next to the orphan check (one write, neither note lost)."""
        killed = self.run_tool("apply", QASPA_UPGRADE_KILL_AT="S3:intent")
        self.assertEqual(killed.returncode, -9, killed.stdout + killed.stderr)
        prev = st.copy_name(DB, OP, "prev")
        with pgconn.Connection(self.url, dbname="postgres") as service:
            service.query(f'CREATE DATABASE "{prev}"')
            foreign = st.database_oid(service, prev)
        self.addCleanup(lambda: pgconn.Connection(self.url, dbname="postgres").query(f'DROP DATABASE IF EXISTS "{prev}"'))
        r = self.run_tool("recover")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        note = (self.directory / "RECOVERY.txt").read_text()
        self.assertIn(f"kept: {prev} is unmarked", note)
        self.assertRegex(note, "orphan (base/ directories|check unavailable)")
        with pgconn.Connection(self.url, dbname="postgres") as service:
            self.assertEqual(st.database_oid(service, prev), foreign)

    def test_an_unrecorded_holder_is_released_by_recover(self):
        """An apply killed after starting its holder but before journaling it (state PREPARED, S1 intent): recover finds
        the holder by its command line and releases it, so the pilot lock is free after ABORTED."""
        journal = upgrade.Journal.load(self.directory)
        journal.mark("S1", "intent")
        orphan = st.start_holder(self.home, self.directory / "tool")
        self.addCleanup(st.release_holder, orphan)
        self.assertFalse(self.lock_free())
        self.assertEqual(st.find_holders(self.home, self.directory / "tool"), [orphan])
        r = self.run_tool("recover")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(self.state()["state"], "ABORTED")
        self.assertFalse(st.alive(orphan))
        self.assertTrue(self.lock_free())

    def test_a_recover_killed_after_returned_releases_the_holder_on_reentry(self):
        """A recover killed between state RETURNED and releasing the holder: the next recover releases it before the
        previous release's start, which needs the same pilot lock."""
        failed = self.run_tool("apply", QASPA_UPGRADE_KILL_AT="S5:explorer:intent")
        self.assertEqual(failed.returncode, -9, failed.stdout + failed.stderr)
        killed = self.run_tool("recover", QASPA_UPGRADE_KILL_AT="return:done")
        self.assertEqual(killed.returncode, -9, killed.stdout + killed.stderr)
        record = self.state()
        record["state"] = "RETURNED"   # the statement that followed the killed mark
        (self.directory / "state.json").write_text(json.dumps(record))
        self.assertTrue(st.alive(record["holder"]))
        r = self.run_tool("recover")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(self.state()["state"], "RESTORED")
        self.assertFalse(st.alive(record["holder"]))
        self.assertTrue(self.lock_free())
        self.assertEqual(self.calls()[-2]["call"], "start")

    def test_an_unconfirmed_service_state_is_never_stopped(self):
        host = upgrade_run.Host(self.home, HERE)
        with unittest.mock.patch.object(upgrade_run.Host, "_bash",
                                        return_value=subprocess.CompletedProcess([], 1, stdout="", stderr="boom")):
            self.assertEqual(host.service_states(), {name: "unknown" for name in upgrade_run.SERVICES})
            self.assertEqual(set(host.stop_services()), set(upgrade_run.SERVICES))
        partial = subprocess.CompletedProcess([], 0, stdout=f"{upgrade_run.SERVICES[0]} stopped\n", stderr="")
        with unittest.mock.patch.object(upgrade_run.Host, "_bash", return_value=partial):
            self.assertEqual(set(host.stop_services()), set(upgrade_run.SERVICES[1:]))

    def test_outside_the_window_recovery_refuses_before_renaming(self):
        killed = self.run_tool("apply", QASPA_UPGRADE_KILL_AT="S4:done")
        self.assertEqual(killed.returncode, -9)
        r = self.run_tool("recover", FAKE_PRUNING_DAA="4999000")
        self.assertEqual(r.returncode, 2, r.stdout + r.stderr)
        self.assertIn("only the forward path remains", r.stderr)
        self.assertEqual(self.state()["state"], "S4")
        with pgconn.Connection(self.url, dbname="postgres") as service:
            self.assertEqual(st.database_oid(service, DB), self.live_oid)   # nothing renamed
        r = self.run_tool("recover")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assert_previous_release(migrated=True)

    def test_a_previous_release_that_does_not_start_ends_stopped(self):
        r = self.run_tool("apply", FAKE_MIGRATE_FAIL="1", FAKE_START_RC="1")
        self.assertEqual(self.state()["state"], "RESTORED_STOPPED", r.stdout + r.stderr)
        self.assertIn("RESTORED_STOPPED", (self.directory / "RECOVERY.txt").read_text())
        self.assertEqual([c["call"] for c in self.calls()][-2:], ["start", "stop"])

    # --- rollback after DONE and cleanup (PR-5) ---------------------------------------------------------------------

    def done(self, **changes):
        r = self.run_tool("apply")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        with pgconn.Connection(self.url) as conn:   # the candidate's indexer writes after S6
            conn.query("INSERT INTO outputs SELECT g, g FROM generate_series(301, 350) g")
        if changes:
            record = self.state()
            for key, value in changes.items():
                if value is None:
                    record.pop(key, None)
                else:
                    record[key] = value
            (self.directory / "state.json").write_text(json.dumps(record))

    def assert_still_done(self, r, reason):
        self.assertEqual(r.returncode, 2, r.stdout + r.stderr)
        self.assertIn(reason, r.stderr)
        self.assertEqual(self.state()["state"], "DONE")
        self.assertTrue(self.lock_free())
        self.assertEqual(st.seal_of(self.home / "bundle"), self.to_seal)
        with pgconn.Connection(self.url, dbname="postgres") as service:
            self.assertEqual(st.database_oid(service, DB), self.live_oid)   # nothing renamed

    def test_rollback_after_done_returns_and_cleanup_removes_the_migrated_database(self):
        self.done()
        r = self.run_tool("rollback")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(self.state()["state"], "RESTORED")
        self.assert_previous_release(migrated=True)   # the S2 fingerprint: the candidate's rows are gone
        self.assertEqual([c["call"] for c in self.calls()][-3:], ["stop", "start", "status"])
        self.assertEqual(self.calls()[-2]["bundle"], self.from_seal)
        h = self.home
        self.assertTrue((h / f"bundle.failed-{OP}").is_dir() and (h / f"explorer.failed-{OP}").is_dir())
        r = self.run_tool("cleanup")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        for name in (f"bundle.failed-{OP}", f"bundle.failed-{OP}.installed", f"explorer.failed-{OP}",
                     f"venv-indexer.failed-{OP}", f"venv-socket.failed-{OP}", f"upgrades/{OP}/wheels"):
            self.assertFalse((h / name).exists(), name)
        with pgconn.Connection(self.url, dbname="postgres") as service:
            self.assertIsNone(st.database_oid(service, st.copy_name(DB, OP, "failed")))
        self.assertEqual(st.seal_of(h / "bundle"), self.from_seal)
        self.assertEqual(self.run_tool("cleanup").returncode, 0)   # idempotent

    def test_rollback_refuses_outside_the_window_before_anything_changes(self):
        self.done(done_at=time.time() - 25 * 3600)
        self.assert_still_done(self.run_tool("rollback"), "window is closed")
        self.setUp()
        self.done()
        self.assert_still_done(self.run_tool("rollback", FAKE_PRUNING_DAA="4999000"), "only the forward path remains")
        os.rename(self.home / f"explorer.prev-{OP}", self.home / "explorer.aside")
        self.assert_still_done(self.run_tool("rollback"), "files are not in place")
        os.rename(self.home / "explorer.aside", self.home / f"explorer.prev-{OP}")
        with pgconn.Connection(self.url) as reader:   # an external reader on the database: refused after the stop
            reader.query("SET application_name = 'admin'")
            r = self.run_tool("rollback")
        self.assertEqual(r.returncode, 2, r.stdout + r.stderr)
        self.assertIn("stop those readers", r.stderr)
        self.assertEqual(self.state()["state"], "ROLLBACK")
        self.assertFalse(self.lock_free())
        r = self.run_tool("recover")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assert_previous_release(migrated=True)

    def test_rollback_checks_the_catch_up_time(self):
        self.done(catchup_rate=None)
        self.assert_still_done(self.run_tool("rollback"), "--catchup-seconds")
        self.setUp()
        self.done(catchup_rate=0.01)   # 100 DAA behind at 0.01 DAA/s: 10000 s > 1800 s
        self.assert_still_done(self.run_tool("rollback"), "about 10000 s to catch up")
        self.assert_still_done(self.run_tool("rollback", "--catchup-seconds", "600000", FAKE_PRUNING_DAA="1"),
                               "only the forward path")
        with (self.home / "pilot.env").open("a") as f:
            f.write("PILOT_CATCHUP_SECONDS=1800\n")
        self.assert_still_done(self.run_tool("rollback", "--catchup-seconds", "20000"), "change it there")
        (self.home / "pilot.env").write_text((self.home / "pilot.env").read_text().replace("PILOT_CATCHUP_SECONDS=1800\n", ""))
        r = self.run_tool("rollback", "--catchup-seconds", "20000")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(self.state()["state"], "RESTORED")
        self.assertEqual((self.calls()[-2]["call"], self.calls()[-2]["catchup"]), ("start", "20000"))

    def test_a_killed_rollback_is_finished_by_recover(self):
        for point in ("rollback:intent", "return:intent", "return:done"):
            with self.subTest(point=point):
                if point != "rollback:intent":
                    self.setUp()
                self.done()
                killed = self.run_tool("rollback", QASPA_UPGRADE_KILL_AT=point)
                self.assertEqual(killed.returncode, -9, killed.stdout + killed.stderr)
                self.assertEqual(self.state()["state"], "ROLLBACK")
                self.assertFalse(self.lock_free(), "the holder outlives the killed tool")
                r = self.run_tool("recover")
                self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
                self.assertEqual(self.state()["state"], "RESTORED")
                self.assert_previous_release(migrated=True)
                self.release_holder()

    def test_a_killed_rollback_outside_the_window_stays_done(self):
        self.done()
        self.assertEqual(self.run_tool("rollback", QASPA_UPGRADE_KILL_AT="rollback:intent").returncode, -9)
        self.assert_still_done(self.run_tool("recover", FAKE_PRUNING_DAA="4999000"), "stays DONE")

    def test_cleanup_after_done_waits_for_the_window_or_a_confirmation(self):
        self.done()
        old, new = self.home / "backups/old.dump", self.home / "backups/new.dump"
        old.parent.mkdir()
        old.write_text("x")
        os.utime(old, (time.time() - 31 * 86400,) * 2)
        record = self.state()
        record["dump"] = {"path": str(old)}
        (self.directory / "state.json").write_text(json.dumps(record))
        r = self.run_tool("cleanup")
        self.assertEqual(r.returncode, 2, r.stdout + r.stderr)
        self.assertIn("window is open", r.stderr)
        self.assertTrue(old.exists())
        r = self.run_tool("cleanup", "--no-rollback")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("no longer possible", r.stdout)
        h = self.home
        for name in (f"bundle.prev-{OP}", f"bundle.prev-{OP}.installed", f"explorer.prev-{OP}",
                     f"venv-indexer.prev-{OP}", f"venv-socket.prev-{OP}", str(old)):
            self.assertFalse((h / name).exists(), name)
        with pgconn.Connection(self.url, dbname="postgres") as service:
            self.assertIsNone(st.database_oid(service, st.copy_name(DB, OP, "prev")))
            self.assertEqual(st.database_oid(service, DB), self.live_oid)
        with pgconn.Connection(self.url) as conn:
            self.assertEqual(st.table_columns(conn)["outputs"], ["id", "amount", "spent"])
        self.assertEqual(st.seal_of(h / "bundle"), self.to_seal)
        self.assert_still_done(self.run_tool("rollback"), "cleaned up")
        new.write_text("x")   # a recent dump is kept
        record = self.state()
        record["dump"] = {"path": str(new)}
        (self.directory / "state.json").write_text(json.dumps(record))
        r = self.run_tool("cleanup")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertTrue(new.exists())
        self.assertIn("is kept until", r.stdout)

    def test_cleanup_and_rollback_exclude_each_other(self):
        self.done()
        lock = os.open(self.home / "pilot.lock", os.O_WRONLY | os.O_CREAT)
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)   # a cleanup (or pilot.sh) in flight
        try:
            r = self.run_tool("rollback")
        finally:
            os.close(lock)
        self.assert_still_done(r, "another pilot.sh holds the instance lock")
        killed = self.run_tool("rollback", QASPA_UPGRADE_KILL_AT="rollback:intent")
        self.assertEqual(killed.returncode, -9, killed.stdout + killed.stderr)
        r = self.run_tool("cleanup", "--no-rollback")   # the killed rollback's holder keeps cleanup out
        self.assertEqual(r.returncode, 2, r.stdout + r.stderr)
        self.assertIn("pilot.lock is held", r.stderr)
        self.assertEqual(self.state()["state"], "ROLLBACK")
        self.assertTrue((self.home / f"bundle.prev-{OP}").is_dir())
        self.assertEqual(self.run_tool("recover").returncode, 0)
        self.assert_previous_release(migrated=True)
        for _ in range(3):   # both at once: one of them, never a mix
            self.setUp()
            self.done()
            env = {**os.environ, "TEST_DIR": str(HERE)}
            run = lambda *a: subprocess.Popen([sys.executable, "-B", "-c", DRIVER, a[0], str(self.home), *a[1:], OP],
                                              cwd=self.directory / "tool", env=env, text=True,
                                              stdout=subprocess.PIPE, stderr=subprocess.PIPE)
            cleaning, rolling = run("cleanup", "--no-rollback"), run("rollback")
            (c_out, c_err), (r_out, r_err) = cleaning.communicate(timeout=300), rolling.communicate(timeout=300)
            record = self.state()
            if record["state"] == "RESTORED":
                self.assertEqual(rolling.returncode, 0, r_out + r_err)
                if cleaning.returncode == 0:   # cleanup came after the rollback: the failed copy is gone too
                    self.assertTrue(record.get("cleaned"))
                    self.assertEqual(st.seal_of(self.home / "bundle"), self.from_seal)
                else:
                    self.assert_previous_release(migrated=True)
            else:
                self.assertEqual((record["state"], rolling.returncode), ("DONE", 2), r_out + r_err)
                self.assertEqual(cleaning.returncode, 0, c_out + c_err)
                self.assertTrue(record.get("cleaned"))
                self.assertEqual(st.seal_of(self.home / "bundle"), self.to_seal)
                with pgconn.Connection(self.url, dbname="postgres") as service:
                    self.assertEqual(st.database_oid(service, DB), self.live_oid)
                    self.assertIsNone(st.database_oid(service, st.copy_name(DB, OP, "prev")))
            self.assertTrue(self.lock_free())

    def test_cleanup_refuses_an_unfinished_operation(self):
        r = self.run_tool("cleanup")
        self.assertEqual(r.returncode, 2, r.stdout + r.stderr)
        self.assertIn("run recover", r.stderr)
        self.assertTrue((self.home / "bundle.next").exists())


@unittest.skipUnless(LINUX, "Linux /proc required")
class MarkerBypass(unittest.TestCase):
    """Only the operation's own start/stop pass the marker: its holder alive, or the previous release RETURNED."""

    def setUp(self):
        self.home = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.home)
        (self.home / "upgrades" / OP).mkdir(parents=True)

    def open_op(self, record, own):
        (self.home / "upgrades" / OP / "state.json").write_text(json.dumps(record))
        r = subprocess.run(["bash", "-c", '. "$1"; upgrade_open', "x", str(HERE / "ops.sh")], capture_output=True, text=True,
                           env={**os.environ, "QASPA_HOME": str(self.home), **({"QASPA_UPGRADE_OP": own} if own else {})})
        return r.returncode == 0

    def test_bypass(self):
        import preflight
        me = st.identity(os.getpid())
        cases = (({"state": "S6", "holder": me}, OP, False), ({"state": "S6", "holder": me}, None, True),
                 ({"state": "S6", "holder": {**me, "start": "1"}}, OP, True), ({"state": "RETURNED"}, OP, False),
                 ({"state": "RETURNED"}, "20261220T130000Z-ffffffff", True))
        for record, own, expected in cases:
            with self.subTest(record=record, own=own):
                self.assertEqual(self.open_op(record, own), expected)
                os.environ.pop("QASPA_UPGRADE_OP", None)
                if own:
                    os.environ["QASPA_UPGRADE_OP"] = own
                try:
                    self.assertEqual(bool(preflight.upgrade_marker_errors(self.home)), expected)
                finally:
                    os.environ.pop("QASPA_UPGRADE_OP", None)


@unittest.skipUnless(shutil.which("python3.11"), "python3.11 required (ops.sh)")
class StatusNotes(unittest.TestCase):
    """pilot.sh status names what an operation still keeps (plan 4.3, 4.11)."""

    def test_notes(self):
        home = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, home)
        now = time.time()
        records = {"20261220T100000Z-00000001": {"state": "DONE", "done_at": now, "window_end": now + 3600},
                   "20261220T100000Z-00000002": {"state": "DONE", "done_at": now - 90000, "window_end": now - 3600},
                   "20261220T100000Z-00000003": {"state": "RESTORED"},
                   "20261220T100000Z-00000004": {"state": "S4"},
                   "20261220T100000Z-00000005": {"state": "DONE", "done_at": now - 90000, "cleaned": now},
                   "20261220T100000Z-00000006": {"state": "ABORTED"}}
        for op, record in records.items():
            (home / "upgrades" / op).mkdir(parents=True)
            (home / "upgrades" / op / "state.json").write_text(json.dumps(record))
        out = subprocess.run(["bash", "-c", '. "$1"; upgrade_notes', "x", str(HERE / "ops.sh")], capture_output=True,
                             text=True, env={**os.environ, "QASPA_HOME": str(home)}).stdout.splitlines()
        self.assertEqual(len(out), 4, out)
        self.assertIn("-00000001 DONE: rollback possible until", out[0])
        self.assertTrue(out[1].startswith("  WARNING: upgrade 20261220T100000Z-00000002: the rollback window ended"))
        self.assertIn("cleanup", out[1])
        self.assertIn("-00000003 RESTORED: __failed_", out[2])
        self.assertIn("-00000004 is S4, not finished", out[3])
        self.assertIn("upgrade_notes", (HERE / "pilot.sh").read_text().split("cmd_status() {")[1].split("\n}")[0])


if __name__ == "__main__":
    unittest.main()

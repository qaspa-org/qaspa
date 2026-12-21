"""upgrade.py apply and recover (upgrade_run.py): S1-S7 on a real database, real directories and a real lock holder,
with the Services and the node replaced by FakeHost; and the kill matrix of plan 8.2 over every journal point."""
import ctypes.util
import fcntl
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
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

    def pilot(self, command, op=None, log=None):
        self.log(call=command, op=op)
        return int(os.environ.get(f"FAKE_{command.upper()}_RC", "0"))

    def block_daa(self, block):
        return int(os.environ.get("FAKE_PRUNING_DAA", "0")) if block == "pruning" else 5_000_000

    def dag(self):
        return 5_000_100, "pruning"


DRIVER = (
    "import os, sys\n"
    "sys.path.insert(0, os.environ['TEST_DIR'])\n"
    "import upgrade, upgrade_run, upgrade_steps as st, test_upgrade_run as t\n"
    "upgrade_run.HOST = t.FakeHost(sys.argv[2])\n"
    "st.offline_venv = lambda path, *a: (path.mkdir(), (path / 'which').write_text('B'))\n"
    "upgrade.space_check = lambda *a: {'status': 'ok', 'message': ''}\n"
    "st.WATCH_FLOOR_BYTES = st.WATCH_FLOOR_SHARE = 0\n"
    "sys.exit(upgrade.main([sys.argv[1], '--home', sys.argv[2], sys.argv[3]]))\n")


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
        cls.admin.query(f"CREATE ROLE {ROLE} LOGIN CREATEDB PASSWORD 'svc'")
        parsed = pgconn.fields(DB_URL)
        cls.url = f"postgresql://{ROLE}:svc@{parsed['host'].value}:{parsed['port'].value if 'port' in parsed else '5432'}/{DB}"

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

    def run_tool(self, command, **env):
        return subprocess.run([sys.executable, "-B", "-c", DRIVER, command, str(self.home), OP], cwd=self.directory / "tool",
                              capture_output=True, text=True, timeout=300,
                              env={**os.environ, "TEST_DIR": str(HERE), **env})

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


if __name__ == "__main__":
    unittest.main()

"""upgrade.py check: the S0 rules (upgrade plan 3.1, 2, 4.5, 4.6, 4.8, 4.11, 6) and their facts on real PostgreSQL."""
import ctypes.util
import json
import os
import shutil
import sys
import tempfile
import time
import unittest
from unittest import mock
from pathlib import Path

import pgconn
import upgrade

LIBPQ = ctypes.util.find_library("pq") is not None or Path("/usr/lib/x86_64-linux-gnu/libpq.so.5").exists()
DB_URL = os.getenv("PREFLIGHT_TEST_DATABASE_URL")
HERE = Path(__file__).resolve().parent
GB = upgrade.GB


def field(keyword, value, envvar="PGX"):
    return pgconn.Field(keyword, envvar, value, False)


def bundle(version, migrations, supported_from=None):
    return {"version": version, "migrations": migrations, "supported_from": version - 1 if supported_from is None else supported_from}


class Rules(unittest.TestCase):
    def test_an_unfinished_operation_blocks_a_new_one(self):
        self.assertEqual(upgrade.marker_check({"a": "DONE", "b": "RESTORED_STOPPED"})["status"], "ok")
        failed = upgrade.marker_check({"a": "DONE", "b": "S3"})
        self.assertEqual(failed["status"], "fail")
        self.assertIn("tool/upgrade.py recover b", failed["message"])

    def test_schema_rule(self):
        installed = bundle(4, {1: b"1", 2: b"2", 3: b"3", 4: b"4"})
        candidate = bundle(5, {1: b"1", 2: b"2", 3: b"3", 4: b"4", 5: b"5"})
        applied = {1, 2, 3, 4}
        self.assertEqual(upgrade.schema_check(4, applied, installed, candidate)["status"], "ok")
        cases = {
            "declares schema 3": (4, applied, bundle(3, {1: b"1", 2: b"2", 3: b"3", 4: b"4"}), candidate),
            "hybrid database": (4, {1, 2, 4}, installed, candidate),
            "compatible update": (4, applied, installed, bundle(4, installed["migrations"])),
            "upgrades only from schema 5..5": (4, applied, installed, bundle(6, {**candidate["migrations"], 6: b"6"})),
            "changes or lacks applied migrations [3]": (4, applied, installed, bundle(5, {**candidate["migrations"], 3: b"x"})),
        }
        for expected, args in cases.items():
            with self.subTest(expected):
                result = upgrade.schema_check(*args)
                self.assertEqual(result["status"], "fail")
                self.assertIn(expected, result["message"])
        # a candidate that declares an older supported predecessor accepts it
        two_steps = bundle(6, {**candidate["migrations"], 6: b"6"}, supported_from=4)
        self.assertEqual(upgrade.schema_check(4, applied, installed, two_steps)["status"], "ok")

    def test_readers_must_declare_the_target_schema(self):
        self.assertIn("no $QASPA_HOME/upgrade.readers", upgrade.readers_check(None, 6)["message"])
        self.assertEqual(upgrade.readers_check('{"readers": []}', 6)["status"], "ok")
        ok = json.dumps({"readers": [{"name": "production api", "stop": "systemctl stop api", "schema": [3, 6]}]})
        self.assertEqual(upgrade.readers_check(ok, 6)["status"], "ok")
        for readers, expected in (([{"name": "api", "stop": "x", "schema": [3, 5]}], "api"),
                                  ([{"name": "admin", "stop": "x", "schema": "unknown"}], "admin")):
            result = upgrade.readers_check(json.dumps({"readers": readers}), 6)
            self.assertEqual(result["status"], "fail")
            self.assertIn(expected, result["message"])
        for malformed in ("[]", '{"readers": [{"name": "a"}]}', '{"readers": [{"name": "a", "stop": "", "schema": [5, 3]}]}', "{"):
            with self.subTest(malformed):
                self.assertIn("is not", upgrade.readers_check(malformed, 6)["message"])

    def test_url_fields_the_operation_cannot_carry(self):
        base = {"host": field("host", "127.0.0.1"), "dbname": field("dbname", "qaspa")}
        self.assertEqual(upgrade.url_check(base)["status"], "ok")
        self.assertEqual(upgrade.url_check({**base, "host": field("host", "/var/run/postgresql")})["status"], "ok")
        self.assertEqual(upgrade.url_check({"dbname": field("dbname", "qaspa")})["status"], "ok")   # default: local socket
        for extra, expected in (({"sslpassword": field("sslpassword", "x", None)}, "sslpassword"),
                                ({"options": field("options", "-c x=1")}, "options"),
                                ({"application_name": field("application_name", "a")}, "application_name"),
                                ({"host": field("host", "db.example")}, "not this host"),
                                ({"host": field("host", "127.0.0.1,127.0.0.2")}, "not this host")):
            with self.subTest(expected):
                result = upgrade.url_check({**base, **extra})
                self.assertEqual(result["status"], "fail")
                self.assertIn(expected, result["message"])

    def test_inherited_destinations_cannot_bypass_the_local_server_check(self):
        parsed = {"host": field("host", "localhost")}
        for name in ("PGHOSTADDR", "PGSERVICE", "PGPORT"):
            with self.subTest(name=name), mock.patch.dict(os.environ, {name: "remote"}, clear=True):
                result = upgrade.url_check(parsed)
                self.assertEqual(result["status"], "fail")
                self.assertIn(name, result["message"])
        with mock.patch.dict(os.environ, {"PGHOSTADDR": "192.0.2.10"}, clear=True):
            explicit = {**parsed, "hostaddr": field("hostaddr", "127.0.0.1")}
            self.assertEqual(upgrade.url_check(explicit)["status"], "ok")
        self.assertEqual(upgrade.url_check({**parsed, "service": field("service", "hidden")})["status"], "fail")

    def test_names_fit_63_bytes_and_no_previous_copy_remains(self):
        self.assertEqual(upgrade.names_check("q" * 29, [])["status"], "ok")
        self.assertIn("at most 29", upgrade.names_check("q" * 30, [])["message"])
        self.assertIn("at most 29", upgrade.names_check("ü" * 15, [])["message"])   # bytes, not characters
        self.assertIn("upgrades/x/tool/upgrade.py cleanup --home $QASPA_HOME x",
                      upgrade.names_check("qaspa", ["qaspa__prev_x"])["message"])

    def test_space_terms_add_up_on_a_shared_file_system(self):
        apart = {"T": (1, 40 * GB, 100 * GB), "W": (2, 30 * GB, 100 * GB), "K": (3, 20 * GB, 100 * GB)}
        # T: 12 + 2 = 14, reserve 15 -> 26 <= 40; W: 2 + 1 = 3 + 15 <= 30; K: 1 + 15 <= 20
        self.assertEqual(upgrade.space_check(12 * GB, 2 * GB, 1 * GB, 1 * GB, apart)["status"], "ok")
        shared = {role: (1, 40 * GB, 100 * GB) for role in "TWK"}
        result = upgrade.space_check(12 * GB, 2 * GB, 1 * GB, 1 * GB, shared)   # 14 + 3 + 1 = 18, + 15 = 33 <= 40
        self.assertEqual(result["status"], "ok")
        result = upgrade.space_check(12 * GB, 6 * GB, 1 * GB, 1 * GB, shared)   # 18 + 7 + 1 = 26 + 15 = 41 > 40
        self.assertEqual(result["status"], "fail")
        self.assertIn("T+W+K: needs 26.0 GB plus a 15.0 GB reserve, 40.0 GB free", result["message"])
        small = {role: (1, 12 * GB, 20 * GB) for role in "TWK"}   # reserve max(5 GB, 3 GB) = 5 GB
        self.assertIn("5.0 GB reserve", upgrade.space_check(6 * GB, 0, 1 * GB, 1 * GB, small)["message"])

    def test_properties_the_owner_cannot_restore(self):
        self.assertEqual(upgrade.properties_check([], [], "pg_default")["status"], "ok")
        cases = (((["reader"], [], "pg_default"), "CREATEROLE"), (([], ["log_statement"], "pg_default"), "superuser"),
                 (([], [], "fast"), "tablespace fast"))
        for args, expected in cases:
            self.assertIn(expected, upgrade.properties_check(*args)["message"])

    def test_a_failed_or_unfinished_state_file_is_read_as_open(self):
        with tempfile.TemporaryDirectory() as home:
            for op, body in (("a", '{"state": "DONE"}'), ("b", "{broken")):
                (Path(home) / "upgrades" / op).mkdir(parents=True)
                (Path(home) / "upgrades" / op / "state.json").write_text(body)
            self.assertEqual(upgrade.operation_states(Path(home)), {"a": "DONE", "b": "unreadable"})

    def test_hostaddr_decides_where_libpq_connects(self):
        base = {"dbname": field("dbname", "qaspa")}
        for host in ({}, {"host": field("host", "localhost")}):
            remote = upgrade.url_check({**base, **host, "hostaddr": field("hostaddr", "192.0.2.10")})
            self.assertEqual(remote["status"], "fail")
            self.assertIn("192.0.2.10", remote["message"])
            self.assertEqual(upgrade.url_check({**base, **host, "hostaddr": field("hostaddr", "127.0.0.1")})["status"], "ok")

    def test_pilot_env_is_read_as_bash_reads_it(self):
        with tempfile.TemporaryDirectory() as home:
            self.assertEqual(upgrade.read_pilot_env(home), {})
            path = Path(home) / "pilot.env"
            path.write_text("UPGRADE_PG_DATA_FS=$QASPA_HOME/pg   # the data volume\nUPGRADE_PG_WAL_FS='/srv/wal dir'\n"
                            "echo noise\n#PILOT_CATCHUP_SECONDS=1\n")
            self.assertEqual(upgrade.read_pilot_env(home), {"UPGRADE_PG_DATA_FS": f"{home}/pg", "UPGRADE_PG_WAL_FS": "/srv/wal dir"})
            path.write_text("UPGRADE_PG_DATA_FS='open\n")
            with self.assertRaisesRegex(OSError, "cannot be read as shell code"):
                upgrade.read_pilot_env(home)

    def test_pilot_env_inherits_exported_roots_and_uses_launcher_strictness(self):
        with tempfile.TemporaryDirectory() as home:
            path = Path(home) / "pilot.env"
            with mock.patch.dict(os.environ, {"UPGRADE_TEST_ROOT": "/srv/operator root"}, clear=True):
                path.write_text('UPGRADE_PG_DATA_FS="$UPGRADE_TEST_ROOT/pg"\n')
                self.assertEqual(upgrade.read_pilot_env(home)["UPGRADE_PG_DATA_FS"], "/srv/operator root/pg")
            # pilot.sh sources ops.sh first: its variables are set, whatever the operator's shell exports
            path.write_text("UPGRADE_PG_DATA_FS=$BACKUPS\n")
            for exported in ({}, {"BACKUPS": "/elsewhere"}):
                with self.subTest(exported=exported), mock.patch.dict(os.environ, exported):
                    self.assertEqual(upgrade.read_pilot_env(home)["UPGRADE_PG_DATA_FS"], f"{home}/backups")
            for contents in ('UPGRADE_PG_DATA_FS="$MISSING_UPGRADE_ROOT/pg"\n',
                             'false\nUPGRADE_PG_DATA_FS=/srv/pg\n',
                             'false | true\nUPGRADE_PG_DATA_FS=/srv/pg\n'):
                with self.subTest(contents=contents), mock.patch.dict(os.environ, {}, clear=True):
                    path.write_text(contents)
                    with self.assertRaisesRegex(OSError, "cannot be read as shell code"):
                        upgrade.read_pilot_env(home)

    def test_only_loopback_connections_to_the_server_are_own(self):
        line = "ESTAB 0 0 {} {} users:((\"api\",pid={},fd=7))".format
        out = "\n".join((line("127.0.0.1:40001", "127.0.0.1:5432", 10), line("[::1]:40002", "[::1]:5432", 10),
                         line("[::ffff:127.0.0.1]:40003", "[::ffff:127.0.0.1]:5432", 10),
                         line("127.0.0.1:40004", "127.0.0.1:16110", 10),      # own process, another server
                         line("10.0.0.5:40005", "192.0.2.7:5432", 10),        # own process, a remote PostgreSQL
                         line("127.0.0.1:40006", "127.0.0.1:5432", 11), "ESTAB 0 0 127.0.0.1:40007 127.0.0.1:5432"))
        self.assertEqual(upgrade.loopback_ports(out, {10}, "5432"), {40001, 40002, 40003})

    @unittest.skipUnless(sys.platform == "linux", "/proc is Linux")
    def test_a_pid_file_counts_only_with_the_identity_of_the_live_process(self):
        boot = Path("/proc/sys/kernel/random/boot_id").read_text().strip()
        start = Path("/proc/self/stat").read_text().rsplit(") ", 1)[1].split()[19]
        with tempfile.TemporaryDirectory() as run:
            pidfile, record = Path(run) / "api.pid", Path(run) / "api.id"
            pidfile.write_text(f"{os.getpid()}\n")
            self.assertIsNone(upgrade.own_pid(pidfile))   # no record
            for text, expected in ((f"api {os.getpid()} {boot} {start}\n", os.getpid()), (f"api {os.getpid()} {boot} 1\n", None),
                                   (f"api {os.getpid()} other-boot {start}\n", None), (f"socket {os.getpid()} {boot} {start}\n", None)):
                record.write_text(text)
                self.assertEqual(upgrade.own_pid(pidfile), expected, text)

    @unittest.skipUnless(sys.platform == "linux", "renameat2 is Linux")
    def test_rename_exchange_without_a_writable_home_is_a_failed_check(self):
        result = upgrade.rename_exchange_check(Path("/nonexistent-qaspa-home"))
        self.assertEqual(result["status"], "fail")
        self.assertIn("cannot create a probe directory", result["message"])

    @unittest.skipUnless(sys.platform == "linux", "renameat2 is Linux")
    def test_rename_exchange_probe_leaves_nothing(self):
        with tempfile.TemporaryDirectory() as home:
            self.assertEqual(upgrade.rename_exchange_check(Path(home))["status"], "ok")
            self.assertEqual(list(Path(home).iterdir()), [])


@unittest.skipUnless(LIBPQ and DB_URL, "libpq and PREFLIGHT_TEST_DATABASE_URL required")
class DatabaseFacts(unittest.TestCase):
    """A non-superuser services role on a real server, as on the pilot (plan 8.1)."""

    ROLE, DB, PASSWORD = "qaspa_upgrade_svc", "qaspa_upgrade_live", "svc pass'1"

    @classmethod
    def setUpClass(cls):
        cls.admin = pgconn.Connection(DB_URL)
        cls.drop()
        cls.admin.query(f"CREATE ROLE {cls.ROLE} LOGIN CREATEDB PASSWORD $$" + cls.PASSWORD + "$$")
        cls.admin.query(f"CREATE DATABASE {cls.DB} OWNER {cls.ROLE}")
        parsed = pgconn.fields(DB_URL)
        host, port = parsed["host"].value, parsed["port"].value if "port" in parsed else "5432"
        cls.url = f"postgresql://{cls.ROLE}:{cls.PASSWORD.replace(' ', '%20').replace(chr(39), '%27')}@{host}:{port}/{cls.DB}"
        with pgconn.Connection(cls.url) as conn:
            conn.query("CREATE TABLE goose_db_version (id serial, version_id bigint NOT NULL, is_applied boolean NOT NULL)")
            conn.query("INSERT INTO goose_db_version (version_id, is_applied) VALUES (0, true), (1, true), (2, true)")
            conn.query("CREATE TABLE outputs (id bigint)")
            conn.query("CREATE INDEX idx_outputs ON outputs (id)")

    @classmethod
    def drop(cls):
        for name in (cls.DB, f"{cls.DB}__prev_20261220T000000Z-0badc0de"):
            cls.admin.query(f'DROP DATABASE IF EXISTS "{name}"')
        cls.admin.query(f"DROP ROLE IF EXISTS {cls.ROLE}")
        cls.admin.query("DROP ROLE IF EXISTS qaspa_upgrade_reader")

    @classmethod
    def tearDownClass(cls):
        cls.drop()
        cls.admin.close()

    def setUp(self):
        self.home = Path(tempfile.mkdtemp())
        (self.home / "backups").mkdir()
        (self.home / "run").mkdir()
        self.addCleanup(shutil.rmtree, self.home)
        self.installed = {"version": 2, "migrations": {1: b"1", 2: b"2"}, "supported_from": 1, "metadata": {}}
        self.candidate = {"version": 3, "migrations": {1: b"1", 2: b"2", 3: b"3"}, "supported_from": 2,
                          "metadata": {3: {"version": 3, "rebuilds": ["idx_outputs", "not_yet_created"], "changes": [], "measured": None}}}
        self.env = {"UPGRADE_PG_DATA_FS": str(self.home), "UPGRADE_PG_WAL_FS": str(self.home)}

    def results(self, env=None):
        out = upgrade.database_checks(self.url, self.home, self.env if env is None else env, self.installed, self.candidate)
        return {c["check"]: c for c in out}

    def test_a_prepared_role_passes_the_database_checks(self):
        r = self.results()
        for name in ("schema", "role", "db_properties", "names", "service_db", "wal", "sessions"):
            self.assertEqual(r[name]["status"], "ok", r[name])
        self.assertIn(r["space"]["status"], ("ok", "fail"))   # the runner's free space decides; the rule has unit tests
        self.assertIn("copy" if r["space"]["status"] == "ok" else "not enough space", r["space"]["message"])
        self.assertNotIn(self.PASSWORD, json.dumps(list(r.values())))

    def test_space_needs_the_data_and_wal_paths(self):
        self.assertIn("UPGRADE_PG_DATA_FS and UPGRADE_PG_WAL_FS", self.results(env={})["space"]["message"])

    def test_an_unreadable_path_is_a_failed_space_check(self):
        r = self.results({**self.env, "UPGRADE_PG_WAL_FS": "/nonexistent-wal"})
        self.assertEqual(r["space"]["status"], "fail")
        self.assertIn("/nonexistent-wal: No such file", r["space"]["message"])
        self.assertIn("sessions", r)   # the later checks still run

    def test_a_similar_database_name_is_not_a_previous_copy(self):
        similar = f"{self.DB.replace('_', 'x', 1)}__prev_1"   # LIKE's _ would match any character
        self.admin.query(f'CREATE DATABASE "{similar}"')
        self.addCleanup(self.admin.query, f'DROP DATABASE IF EXISTS "{similar}"')
        self.assertEqual(self.results()["names"]["status"], "ok")

    def test_missing_rights_name_the_command(self):
        self.admin.query(f"ALTER ROLE {self.ROLE} NOCREATEDB")
        self.addCleanup(self.admin.query, f"ALTER ROLE {self.ROLE} CREATEDB")
        role = self.results()["role"]
        self.assertEqual(role["status"], "fail")
        self.assertIn(f'ALTER ROLE "{self.ROLE}" CREATEDB', role["message"])
        self.assertNotIn("OWNER TO", role["message"])

    def test_properties_the_owner_cannot_restore_refuse(self):
        self.admin.query("CREATE ROLE qaspa_upgrade_reader")
        self.admin.query(f"ALTER ROLE qaspa_upgrade_reader IN DATABASE {self.DB} SET work_mem = '8MB'")
        self.admin.query(f"ALTER DATABASE {self.DB} SET log_min_duration_statement = 1000")   # superuser context
        self.admin.query(f"ALTER DATABASE {self.DB} SET work_mem = '16MB'")                    # user context: fine
        def undo():
            self.admin.query(f"ALTER DATABASE {self.DB} RESET ALL")
            self.admin.query(f"ALTER ROLE qaspa_upgrade_reader IN DATABASE {self.DB} RESET ALL")
            self.admin.query("DROP ROLE qaspa_upgrade_reader")
        self.addCleanup(undo)
        props = self.results()["db_properties"]
        self.assertEqual(props["status"], "fail")
        self.assertIn("qaspa_upgrade_reader", props["message"])
        self.assertIn("log_min_duration_statement", props["message"])
        self.assertNotIn("work_mem", props["message"])

    def test_a_previous_copy_and_a_foreign_session_are_reported(self):
        prev = f"{self.DB}__prev_20261220T000000Z-0badc0de"
        self.admin.query(f'CREATE DATABASE "{prev}"')
        self.addCleanup(self.admin.query, f'DROP DATABASE IF EXISTS "{prev}"')
        with pgconn.Connection(self.url) as other:
            other.query("SET application_name = 'external-reader'")
            r = self.results()
        self.assertEqual(r["names"]["status"], "fail")
        self.assertIn(prev, r["names"]["message"])
        self.assertEqual(r["sessions"]["status"], "warn")
        self.assertIn("external-reader", r["sessions"]["message"])

    def test_the_rebuilt_relations_are_sized_from_the_candidate_metadata(self):
        with pgconn.Connection(self.url) as conn:
            conn.query("INSERT INTO outputs SELECT generate_series(1, 20000)")
            size = int(conn.query("SELECT pg_total_relation_size('idx_outputs')")[0][0])
        captured = {}
        original = upgrade.space_check
        upgrade.space_check = lambda c, r, wal, d, volumes: captured.update(r=r) or original(c, r, wal, d, volumes)
        self.addCleanup(setattr, upgrade, "space_check", original)
        self.results()
        self.assertEqual(captured["r"], size)
        self.assertGreater(size, 0)

    def test_a_hybrid_database_fails_the_schema_rule(self):
        def applied(value):
            with pgconn.Connection(self.url) as conn:
                conn.query("UPDATE goose_db_version SET is_applied = $1 WHERE version_id = 1", (value,))
        applied("false")
        self.addCleanup(applied, "true")
        self.assertIn("hybrid", self.results()["schema"]["message"])


def fake_candidate(root):
    """A candidate tree with the files prepare reads: the tool files listed in artifact-inputs.sha256, both
    requirements files and an Explorer package."""
    import hashlib
    for name in upgrade.TOOL_FILES:
        (root / "services/release-bundle").mkdir(parents=True, exist_ok=True)
        shutil.copy(Path(upgrade.__file__).parent / name, root / "services/release-bundle" / name)
    for path, text in (("services/indexer/requirements.txt", "x==1\n"), ("services/socket/requirements.txt", "y==1\n"),
                       ("services/explorer/package.json", "{}\n")):
        (root / path).parent.mkdir(parents=True, exist_ok=True)
        (root / path).write_text(text)
    lines = [f"{hashlib.sha256((root / f).read_bytes()).hexdigest()}  {f}"
             for f in sorted(str(p.relative_to(root)) for p in root.rglob("*") if p.is_file())]
    (root / "artifact-inputs.sha256").write_text("\n".join(lines) + "\n")
    return root


def stub(path, body):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("#!/bin/sh\n" + body)
    path.chmod(0o755)


class JournalAndRecovery(unittest.TestCase):
    OP = "20261220T120000Z-0123abcd"

    def setUp(self):
        self.home = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.home)
        self.dir = self.home / "upgrades" / self.OP
        self.dir.mkdir(parents=True)

    def test_the_journal_is_replaced_atomically_with_intent_and_done(self):
        journal = upgrade.Journal(self.dir, {"op": self.OP, "state": "S0"})
        journal.write()
        journal.mark("dump", "intent")
        journal.mark("dump", "done", bytes=3)
        record = json.loads((self.dir / "state.json").read_text())
        self.assertEqual([(s["step"], s["status"]) for s in record["steps"]], [("dump", "intent"), ("dump", "done")])
        self.assertEqual(record["steps"][1]["bytes"], 3)
        self.assertEqual(sorted(p.name for p in self.dir.iterdir()), ["state.json"])

    def test_the_tool_copy_refuses_a_file_that_differs_from_the_seal_list(self):
        candidate = fake_candidate(self.home / "candidate")
        upgrade.copy_tool(candidate, self.dir / "tool")
        self.assertEqual(sorted(p.name for p in (self.dir / "tool").iterdir()), sorted(upgrade.TOOL_FILES))
        (candidate / "services/release-bundle/pgconn.py").write_text("# changed\n")
        with self.assertRaisesRegex(upgrade.StepFailed, "pgconn.py does not match"):
            upgrade.copy_tool(candidate, self.dir / "tool2")

    def test_recover_aborts_an_s0_operation_and_keeps_the_dump(self):
        for path in ("bundle.next/x", "explorer.next/y", f"upgrades/{self.OP}/wheels/z", "backups/d.dump"):
            (self.home / path).parent.mkdir(parents=True, exist_ok=True)
            (self.home / path).write_text("1")
        (self.home / "bundle.next").chmod(0o555)
        upgrade.Journal(self.dir, {"op": self.OP, "state": "PREPARED",
                                   "dump": {"path": str(self.home / "backups/d.dump")}}).write()
        self.assertEqual(upgrade.recover(self.home, self.OP), 0)
        self.assertEqual(json.loads((self.dir / "state.json").read_text())["state"], "ABORTED")
        for gone in ("bundle.next", "explorer.next", f"upgrades/{self.OP}/wheels"):
            self.assertFalse((self.home / gone).exists(), gone)
        self.assertTrue((self.home / "backups/d.dump").exists())
        self.assertEqual(upgrade.recover(self.home, self.OP), 0)   # final: nothing changes
        self.assertEqual(upgrade.marker_check(upgrade.operation_states(self.home))["status"], "ok")

    def test_recover_refuses_an_invalid_operation_id(self):
        self.assertEqual(upgrade.recover(self.home, "../x"), 2)

    def test_pilot_sh_and_preflight_refuse_while_an_operation_is_open(self):
        import preflight
        upgrade.Journal(self.dir, {"op": self.OP, "state": "PREPARED"}).write()
        errors = preflight.upgrade_marker_errors(self.home)
        self.assertEqual(len(errors), 1)
        self.assertIn(f"tool/upgrade.py recover --home {self.home} {self.OP}", errors[0])
        import subprocess
        open_op = subprocess.run(["bash", "-c", '. "$1"; upgrade_open', "x", str(HERE / "ops.sh")],
                                 capture_output=True, text=True, env={**os.environ, "QASPA_HOME": str(self.home)})
        self.assertEqual((open_op.returncode, open_op.stdout.strip()), (0, f"{self.OP} PREPARED"))
        self.assertIn("open=$(upgrade_open)", (HERE / "pilot.sh").read_text().split("lifecycle_lock() {")[1].split("\n}")[0])
        upgrade.Journal(self.dir, {"op": self.OP, "state": "ABORTED"}).write()
        self.assertEqual(preflight.upgrade_marker_errors(self.home), [])
        closed = subprocess.run(["bash", "-c", '. "$1"; upgrade_open', "x", str(HERE / "ops.sh")],
                                capture_output=True, text=True, env={**os.environ, "QASPA_HOME": str(self.home)})
        self.assertEqual(closed.returncode, 1)


@unittest.skipUnless(LIBPQ and DB_URL and shutil.which("pg_dump"), "libpq, pg_dump and PREFLIGHT_TEST_DATABASE_URL required")
class Prepare(unittest.TestCase):
    """prepare on a real database: journal, tool, a hot dump whose identity matches, wheels, explorer.next; then
    recover. The checks have their own tests; here they are replaced by a passing result."""

    DB = "qaspa_upgrade_prepare"

    @classmethod
    def setUpClass(cls):
        cls.admin = pgconn.Connection(DB_URL)
        cls.admin.query(f"DROP DATABASE IF EXISTS {cls.DB}")
        cls.admin.query(f"CREATE DATABASE {cls.DB}")
        parsed = pgconn.fields(DB_URL)
        cls.url = DB_URL.rsplit("/", 1)[0] + "/" + cls.DB
        with pgconn.Connection(cls.url) as conn:
            conn.query("CREATE TABLE vars (key text PRIMARY KEY, value text)")
            conn.query("INSERT INTO vars VALUES ('network_name', 'pq-devnet-1'), ('history_start_hash', 'ab'), "
                       "('history_from_genesis', 'true'), ('vspc_last_start_hash', NULL), ('cursor', 'cd')")

    @classmethod
    def tearDownClass(cls):
        cls.admin.query(f"DROP DATABASE IF EXISTS {cls.DB}")
        cls.admin.close()

    def setUp(self):
        self.home = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.home)
        (self.home / "backups").mkdir()
        (self.home / "bundle").mkdir()
        (self.home / "services.env").write_text(f'DATABASE_URL="{self.url}"\n')
        (self.home / "pilot.env").write_text("PILOT_INSTANCE=ci\n")
        self.candidate = fake_candidate(self.home / "bundle.next")
        for venv in ("venv-indexer", "venv-socket"):   # pip download: one file into --dest
            stub(self.home / venv / "bin/pip", 'while [ "$1" != --dest ]; do shift; done; mkdir -p "$2"; touch "$2/w.whl"\n')
        self.bin = self.home / "stub-bin"
        stub(self.bin / "npm", "mkdir -p node_modules\n")
        self.env = {**os.environ, "PATH": f"{self.bin}:{os.environ['PATH']}"}

    DRIVER = (
        "import sys, upgrade\n"
        "upgrade.run_check = lambda home, cand, strict=False, facts=None: "
        "(facts.update(database='qaspa_upgrade_prepare', oid='1', schema=4), [])[1]\n"
        "upgrade.manifest = lambda b: {'manifest': {'source': {'commit': 'c' * 40}}, 'version': 5}\n"
        "sys.exit(upgrade.prepare(*map(upgrade.Path, sys.argv[1:])))\n")

    def run_prepare(self, **env):
        import subprocess
        return subprocess.run([sys.executable, "-B", "-c", self.DRIVER, str(self.home), str(self.candidate)],
                              cwd=HERE, capture_output=True, text=True, env={**self.env, **env})

    def operation(self):
        (directory,) = [p for p in (self.home / "upgrades").iterdir() if p.is_dir()]
        return directory, json.loads((directory / "state.json").read_text())

    def test_prepare_writes_s0_and_recover_aborts_it(self):
        r = self.run_prepare()
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("UPGRADE_PREPARE=DONE", r.stdout)
        directory, record = self.operation()
        self.assertRegex(directory.name, r"^\d{8}T\d{6}Z-[0-9a-f]{8}$")
        self.assertEqual(record["state"], "PREPARED")
        self.assertEqual([s["step"] for s in record["steps"] if s["status"] == "done"], ["tool", "dump", "wheels", "explorer"])
        dump = Path(record["dump"]["path"])
        self.assertEqual(dump.name, f"qaspa-ci-pre-upgrade-{directory.name}.dump")
        self.assertEqual(dump.stat().st_mode & 0o077, 0)
        self.assertEqual(upgrade.dump_identity(dump), {"network_name": "pq-devnet-1", "history_start_hash": "ab",
                                                       "history_from_genesis": "true"})
        self.assertEqual(record["dump"]["sha256"], upgrade.sha256_file(dump))
        self.assertTrue((directory / "wheels/indexer/w.whl").exists() and (directory / "wheels/socket/w.whl").exists())
        self.assertTrue((self.home / "explorer.next/node_modules").is_dir())
        self.assertNotIn(self.url.split("@")[0], (directory / "state.json").read_text())
        # the marker is open now: another prepare is refused before writing
        again = self.run_prepare()
        self.assertEqual(again.returncode, upgrade.EXIT_REFUSED)
        self.assertEqual(len([p for p in (self.home / "upgrades").iterdir() if p.is_dir()]), 1)
        self.assertEqual(upgrade.recover(self.home, directory.name), 0)
        self.assertEqual(self.operation()[1]["state"], "ABORTED")
        self.assertFalse((self.home / "bundle.next").exists() or (self.home / "explorer.next").exists())
        self.assertTrue(dump.exists())

    def test_a_kill_after_the_dump_leaves_an_open_operation_that_recover_closes(self):
        r = self.run_prepare(QASPA_UPGRADE_KILL_AT="dump:done")
        self.assertEqual(r.returncode, -9, r.stdout + r.stderr)
        directory, record = self.operation()
        self.assertEqual((record["state"], record["steps"][-1]["step"], record["steps"][-1]["status"]), ("S0", "dump", "done"))
        self.assertTrue((directory / "tool/upgrade.py").exists())
        import subprocess
        closed = subprocess.run([sys.executable, "-I", "-B", str(directory / "tool/upgrade.py"), "recover",
                                 "--home", str(self.home), directory.name], capture_output=True, text=True)
        self.assertEqual(closed.returncode, 0, closed.stdout + closed.stderr)
        self.assertIn("UPGRADE_RECOVER=ABORTED", closed.stdout)
        self.assertFalse((self.home / "bundle.next").exists())

    def test_a_dump_whose_identity_differs_fails_with_an_open_operation(self):
        stub(self.bin / "pg_dump", 'for a; do case $a in --file=*) f=${a#--file=};; esac; done\n'
                                   f'exec "{shutil.which("pg_dump")}" --format=custom --file="$f" --exclude-table-data=vars\n')
        r = self.run_prepare()
        self.assertEqual(r.returncode, upgrade.EXIT_OPEN, r.stdout + r.stderr)
        self.assertIn("identity rows of the dump differ", r.stdout)
        self.assertEqual(self.operation()[1]["state"], "S0")


    def test_recover_waits_for_an_active_prepare(self):
        real = shutil.which("pg_dump")
        started, go = self.home / "dump.started", self.home / "dump.go"
        stub(self.bin / "pg_dump", f'touch "{started}"; while [ ! -e "{go}" ]; do sleep 0.1; done; exec "{real}" "$@"\n')
        import subprocess
        preparing = subprocess.Popen([sys.executable, "-B", "-c", self.DRIVER, str(self.home), str(self.candidate)],
                                     cwd=HERE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, env=self.env)
        try:
            for _ in range(600):
                if started.exists() or preparing.poll() is not None:
                    break
                time.sleep(0.1)
            self.assertTrue(started.exists(), "prepare never reached the dump")
            directory, record = self.operation()
            self.assertEqual(record["state"], "S0")
            r = subprocess.run([sys.executable, "-I", "-B", str(directory / "tool/upgrade.py"), "recover",
                                "--home", str(self.home), directory.name], capture_output=True, text=True)
            self.assertEqual(r.returncode, 2, r.stdout + r.stderr)
            self.assertIn("another upgrade command", r.stderr)
            self.assertEqual(self.operation()[1]["state"], "S0")
            self.assertTrue((self.home / "bundle.next").exists())
        finally:
            go.touch()
            out, err = preparing.communicate(timeout=300)
        self.assertEqual(preparing.returncode, 0, out + err)
        self.assertEqual(self.operation()[1]["state"], "PREPARED")
        self.assertEqual(upgrade.recover(self.home, directory.name), 0)   # afterwards it proceeds
        self.assertEqual(self.operation()[1]["state"], "ABORTED")

    def test_the_cursor_moving_on_during_the_dump_is_not_a_different_identity(self):
        with pgconn.Connection(self.url) as conn:
            conn.query("UPDATE vars SET value = 'c1' WHERE key = 'vspc_last_start_hash'")
        def reset():
            with pgconn.Connection(self.url) as conn:
                conn.query("UPDATE vars SET value = NULL WHERE key = 'vspc_last_start_hash'")
        self.addCleanup(reset)
        # the indexer accepts a block after the dump's snapshot and before the comparison
        stub(self.bin / "pg_dump", f'"{shutil.which("pg_dump")}" "$@" || exit\n'
                                   f'exec "{shutil.which("psql")}" -qAt -c "UPDATE vars SET value = \'c2\' '
                                   "WHERE key = 'vspc_last_start_hash'\"\n")
        r = self.run_prepare()
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        record = self.operation()[1]
        self.assertEqual((record["state"], record["dump"]["cursor"]), ("PREPARED", "c1"))
        with pgconn.Connection(self.url) as conn:
            self.assertEqual(conn.query("SELECT value FROM vars WHERE key = 'vspc_last_start_hash'"), [("c2",)])
        self.assertEqual(upgrade.recover(self.home, self.operation()[0].name), 0)

if __name__ == "__main__":
    unittest.main()

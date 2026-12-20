"""upgrade.py check: the S0 rules (upgrade plan 3.1, 2, 4.5, 4.6, 4.8, 4.11, 6) and their facts on real PostgreSQL."""
import ctypes.util
import json
import os
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

import pgconn
import upgrade

LIBPQ = ctypes.util.find_library("pq") is not None or Path("/usr/lib/x86_64-linux-gnu/libpq.so.5").exists()
DB_URL = os.getenv("PREFLIGHT_TEST_DATABASE_URL")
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
        self.assertIn("--recover b", failed["message"])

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

    def test_names_fit_63_bytes_and_no_previous_copy_remains(self):
        self.assertEqual(upgrade.names_check("q" * 29, [])["status"], "ok")
        self.assertIn("at most 29", upgrade.names_check("q" * 30, [])["message"])
        self.assertIn("at most 29", upgrade.names_check("ü" * 15, [])["message"])   # bytes, not characters
        self.assertIn("--cleanup", upgrade.names_check("qaspa", ["qaspa__prev_x"])["message"])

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

    def test_missing_rights_name_the_command(self):
        self.admin.query(f"ALTER ROLE {self.ROLE} NOCREATEDB")
        self.addCleanup(self.admin.query, f"ALTER ROLE {self.ROLE} CREATEDB")
        role = self.results()["role"]
        self.assertEqual(role["status"], "fail")
        self.assertIn(f"ALTER ROLE {self.ROLE} CREATEDB", role["message"])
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


if __name__ == "__main__":
    unittest.main()

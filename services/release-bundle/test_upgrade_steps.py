"""upgrade_steps: the S1-S7 primitives on real PostgreSQL and real directories (upgrade plan 4.4, 4.6, 4.7, 4.8, 4.11,
4.12, 2)."""
import ctypes.util
import hashlib
import itertools
import os
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path
from unittest.mock import patch

import pgconn
import upgrade_steps as steps

HERE = Path(__file__).resolve().parent
LIBPQ = ctypes.util.find_library("pq") is not None or Path("/usr/lib/x86_64-linux-gnu/libpq.so.5").exists()
DB_URL = os.getenv("PREFLIGHT_TEST_DATABASE_URL")
LINUX = Path("/proc/sys/kernel/random/boot_id").exists()
OP = "20261220T120000Z-0123abcd"


def tree(path, marker):
    """A bundle-like directory whose seal (the SHA-256 of artifact-inputs.sha256) depends on `marker`."""
    path.mkdir(parents=True)
    (path / "artifact-inputs.sha256").write_text(f"{marker}\n")
    (path / "services/indexer").mkdir(parents=True)
    (path / "services/socket").mkdir(parents=True)
    (path / "services/indexer/requirements.txt").write_text("")
    (path / "services/socket/requirements.txt").write_text("")
    return hashlib.sha256(f"{marker}\n".encode()).hexdigest()


@unittest.skipUnless(LINUX, "Linux /proc, renameat2 and flock required (the bundle's platform)")
class Files(unittest.TestCase):
    """switch_files forward from every partial state, and switch_files_back from every point, end consistent."""

    def setUp(self):
        self.home = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.home)
        self.from_seal = tree(self.home / "bundle", "A")
        self.to_seal = tree(self.home / "bundle.next", "B")
        (self.home / "bundle.installed").write_text(f"seal={self.from_seal}\ncommit={'a' * 40}\n")
        for d, mark in (("explorer", "A"), ("explorer.next", "B")):
            (self.home / d).mkdir()
            (self.home / d / "which").write_text(mark)
        (self.home / "explorer.next" / steps.candidate_mark(OP)).write_text(OP)
        for venv in ("venv-indexer", "venv-socket"):
            (self.home / venv).mkdir()
            (self.home / venv / "which").write_text("A")

    @staticmethod
    def fake_venv(path, python, requirements, wheels, hashes):
        path.mkdir()
        (path / "which").write_text("B")

    def state(self):
        h = self.home
        return {"bundle": steps.seal_of(h / "bundle"), "explorer": (h / "explorer/which").read_text(),
                "venvs": [(h / v / "which").read_text() for v in ("venv-indexer", "venv-socket")],
                "record": (h / "bundle.installed").read_text().splitlines()[0] if (h / "bundle.installed").exists() else None}

    def test_forward_switch_then_back(self):
        steps.switch_files(self.home, OP, self.to_seal, self.home / "wheels", build_venv=self.fake_venv)
        s = self.state()
        self.assertEqual((s["bundle"], s["explorer"], s["venvs"], s["record"]), (self.to_seal, "B", ["B", "B"], None))
        self.assertEqual(steps.seal_of(self.home / f"bundle.prev-{OP}"), self.from_seal)
        steps.switch_files(self.home, OP, self.to_seal, self.home / "wheels", build_venv=self.fake_venv)   # idempotent
        (self.home / "bundle.installed").write_text(f"seal={self.to_seal}\n")   # S5 step 4: the candidate's record
        steps.switch_files_back(self.home, OP, self.from_seal, self.to_seal)
        self.assertEqual(self.state(), {"bundle": self.from_seal, "explorer": "A", "venvs": ["A", "A"],
                                        "record": f"seal={self.from_seal}"})
        self.assertEqual(steps.seal_of(self.home / f"bundle.failed-{OP}"), self.to_seal)

    def test_back_from_every_interruption_point(self):
        """Kill switch_files after each of its renames (the 2^3 objects of plan 4.7, and the moves between), then
        switch back: always the previous release, Explorer and venvs."""
        points = 0
        while True:
            home = Path(tempfile.mkdtemp())
            shutil.rmtree(home)
            shutil.copytree(self.home, home, symlinks=True)
            calls = itertools.count()
            limit = points

            class Stop(Exception):
                pass

            real_rename, real_exchange = os.rename, steps.rename_exchange

            def counted(fn):
                def wrapper(*a):
                    if next(calls) == limit:
                        raise Stop()
                    return fn(*a)
                return wrapper
            os.rename, steps.rename_exchange = counted(real_rename), counted(real_exchange)
            try:
                steps.switch_files(home, OP, self.to_seal, home / "wheels", build_venv=self.fake_venv)
                finished = True
            except Stop:
                finished = False
            finally:
                os.rename, steps.rename_exchange = real_rename, real_exchange
            with self.subTest(interrupted_after=points):
                steps.switch_files_back(home, OP, self.from_seal, self.to_seal)
                s = {"bundle": steps.seal_of(home / "bundle"), "explorer": (home / "explorer/which").read_text(),
                     "venvs": [(home / v / "which").read_text() for v in ("venv-indexer", "venv-socket")],
                     "record": (home / "bundle.installed").read_text().splitlines()[0]}
                self.assertEqual(s, {"bundle": self.from_seal, "explorer": "A", "venvs": ["A", "A"],
                                     "record": f"seal={self.from_seal}"})
            shutil.rmtree(home)
            if finished:
                break
            points += 1
        self.assertGreaterEqual(points, 7)

    def test_an_explorer_without_the_operation_mark_is_refused(self):
        (self.home / "explorer.next" / steps.candidate_mark(OP)).unlink()
        with self.assertRaisesRegex(steps.Refused, "not operation"):
            steps.switch_files(self.home, OP, self.to_seal, self.home / "wheels", build_venv=self.fake_venv)


@unittest.skipUnless(LINUX and shutil.which("flock"), "Linux and util-linux flock required")
class Holder(unittest.TestCase):
    def setUp(self):
        self.home = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.home)

    def flock_free(self):
        return subprocess.run(["flock", "-n", str(self.home / "pilot.lock"), "true"]).returncode == 0

    def test_the_holder_keeps_pilot_lock_after_its_starter_is_killed(self):
        starter = subprocess.run(
            [sys.executable, "-c", "import json, sys, upgrade_steps as s; print(json.dumps(s.start_holder(sys.argv[1], sys.argv[2])))",
             str(self.home), str(HERE)], cwd=HERE, capture_output=True, text=True, timeout=30)
        import json
        ident = json.loads(starter.stdout)
        self.addCleanup(lambda: steps.alive(ident) and os.kill(ident["pid"], signal.SIGKILL))
        self.assertTrue(steps.alive(ident))
        self.assertFalse(self.flock_free(), "a pilot.sh would get the lock")
        self.assertEqual(steps.find_holders(self.home, HERE), [ident])
        with patch.object(steps.os, "geteuid", return_value=os.geteuid() + 1):
            self.assertEqual(steps.find_holders(self.home, HERE), [])
        with self.assertRaisesRegex(steps.Refused, "another pilot.sh"):
            steps.start_holder(self.home, HERE)
        steps.release_holder(ident)
        self.assertFalse(steps.alive(ident))
        self.assertTrue(self.flock_free())

    def test_only_exclusive_flock_on_the_expected_file_counts(self):
        import fcntl
        entry = Path("/proc") / str(os.getpid())
        with (self.home / "pilot.lock").open("w") as lock, (self.home / "other.lock").open("w") as other:
            expected = os.fstat(lock.fileno())
            fcntl.flock(other, fcntl.LOCK_EX)
            self.assertFalse(steps.holds_pilot_lock(entry, expected))
            fcntl.flock(lock, fcntl.LOCK_SH)
            self.assertFalse(steps.holds_pilot_lock(entry, expected))
            fcntl.flock(lock, fcntl.LOCK_EX)
            self.assertTrue(steps.holds_pilot_lock(entry, expected))

    def test_a_running_pilot_sh_refuses_the_holder(self):
        with open(self.home / "pilot.lock", "a") as lock:
            import fcntl
            fcntl.flock(lock, fcntl.LOCK_EX)
            with self.assertRaisesRegex(steps.Refused, "nothing was stopped"):
                steps.start_holder(self.home, HERE)


class Pure(unittest.TestCase):
    def test_list_settings_split_like_pg_dump(self):
        self.assertEqual(steps.list_items('"$user", public'), ["$user", "public"])
        self.assertEqual(steps.list_items('"a,b", "c""d"'), ["a,b", 'c"d'])

    def test_fingerprint_comparison(self):
        before = {"t": {"columns": ["a"], "rows": "2", "hash": "5"}, "u": {"declared": True}}
        self.assertEqual(steps.compare_fingerprints(before, dict(before)), [])
        self.assertEqual(steps.compare_fingerprints(before, {"t": {"columns": ["a"], "rows": "2", "hash": "6"}}),
                         ["t: rows 2 -> 2, values differ"])
        self.assertEqual(steps.compare_fingerprints(before, {"t": {"missing_columns": ["a"]}}), ["t: columns gone ['a']"])
        self.assertEqual(steps.compare_fingerprints(before, {}), ["t: table gone"])


@unittest.skipUnless(LIBPQ and DB_URL, "libpq and PREFLIGHT_TEST_DATABASE_URL required")
class Database(unittest.TestCase):
    """A non-superuser role with CREATEDB that owns its database, as plan 8.1 requires."""

    ROLE, DB, OTHER = "qaspa_steps_svc", "qaspa_steps_live", "qaspa_steps_reader"

    @classmethod
    def setUpClass(cls):
        cls.admin = pgconn.Connection(DB_URL)
        cls.cleanup()
        cls.admin.query(f"CREATE ROLE {cls.ROLE} LOGIN CREATEDB PASSWORD 'svc'")
        cls.admin.query(f"CREATE ROLE {cls.OTHER}")
        parsed = pgconn.fields(DB_URL)
        host, port = parsed["host"].value, parsed["port"].value if "port" in parsed else "5432"
        cls.url = f"postgresql://{cls.ROLE}:svc@{host}:{port}/{cls.DB}"

    @classmethod
    def cleanup(cls):
        for name in (cls.DB, steps.copy_name(cls.DB, OP, "prev"), steps.copy_name(cls.DB, OP, "failed")):
            cls.admin.query(f'DROP DATABASE IF EXISTS "{name}"')
        cls.admin.query(f"DROP ROLE IF EXISTS {cls.ROLE}")
        cls.admin.query(f"DROP ROLE IF EXISTS {cls.OTHER}")

    @classmethod
    def tearDownClass(cls):
        cls.cleanup()
        cls.admin.close()

    def setUp(self):
        for name in (self.DB, steps.copy_name(self.DB, OP, "prev"), steps.copy_name(self.DB, OP, "failed")):
            self.admin.query(f'DROP DATABASE IF EXISTS "{name}"')
        self.admin.query(f"CREATE DATABASE {self.DB} OWNER {self.ROLE}")
        with pgconn.Connection(self.url) as conn:
            conn.query("CREATE TABLE outputs (id bigint PRIMARY KEY, address varchar(64), amount numeric, seen timestamptz)")
            conn.query("INSERT INTO outputs SELECT g, 'qaspa:' || g, g * 1.5, '2026-12-20 10:00+03' FROM generate_series(1, 500) g")
            conn.query("CREATE TABLE vars (key text PRIMARY KEY, value text)")
            conn.query("INSERT INTO vars VALUES ('network_name', 'pq-devnet-1')")
        self.service = pgconn.Connection(self.url, dbname="postgres")
        self.addCleanup(self.service.close)

    def live(self):
        return pgconn.Connection(self.url)

    def test_fingerprint_sees_writes_but_not_a_text_preserving_type_change(self):
        with self.live() as conn:
            columns = steps.table_columns(conn)
            s2 = steps.fingerprint(conn)
            declared = steps.fingerprint(conn, columns, changes={"outputs.amount"})   # S2 and S4 exclude the same
            conn.query("ALTER TABLE outputs ALTER COLUMN address TYPE varchar")   # migration 005's kind of change
            self.assertEqual(steps.compare_fingerprints(s2, steps.fingerprint(conn, columns)), [])
            conn.query("SET TimeZone = 'Asia/Tokyo'")   # the fingerprint fixes its own settings
            self.assertEqual(steps.compare_fingerprints(s2, steps.fingerprint(conn, columns)), [])
            conn.query("UPDATE outputs SET amount = amount + 1 WHERE id = 7")
            self.assertEqual(steps.compare_fingerprints(s2, steps.fingerprint(conn, columns)), ["outputs: rows 500 -> 500, values differ"])
            self.assertEqual(steps.compare_fingerprints(declared, steps.fingerprint(conn, columns, changes={"outputs.amount"})), [])
            conn.query("ALTER TABLE outputs DROP COLUMN seen")
            self.assertIn("columns gone ['seen']", steps.compare_fingerprints(s2, steps.fingerprint(conn, columns))[0])

    def test_copy_is_closed_and_the_swap_restores_its_properties(self):
        self.admin.query(f"GRANT CONNECT ON DATABASE {self.DB} TO {self.OTHER}")
        self.admin.query(f"REVOKE TEMPORARY ON DATABASE {self.DB} FROM PUBLIC")
        with self.live() as conn:   # the owner sets everything a rollback must restore
            conn.query(f"ALTER DATABASE {self.DB} CONNECTION LIMIT 40")
            conn.query(f"ALTER DATABASE {self.DB} SET work_mem = '16MB'")
            conn.query(f"""ALTER DATABASE {self.DB} SET search_path = "$user", public""")
            conn.query(f"COMMENT ON DATABASE {self.DB} IS 'pilot services'")
            columns, s2 = steps.table_columns(conn), steps.fingerprint(conn)
        recorded = steps.database_properties(self.service, self.DB)
        prev_oid = steps.create_copy(self.service, self.DB, OP, recorded["oid"])
        prev = steps.copy_name(self.DB, OP, "prev")
        with self.assertRaisesRegex(pgconn.Refused, "not currently accepting connections"):
            pgconn.Connection(self.url, dbname=prev)
        with self.live() as conn:   # "migration" of the live database
            conn.query("ALTER TABLE outputs ADD COLUMN spent boolean")
            conn.query("UPDATE outputs SET amount = 0")
        # another database recreated under the live name before the first swap: refused, nothing renamed or closed
        aside = self.DB + "_aside"
        self.service.query(f'ALTER DATABASE "{self.DB}" RENAME TO "{aside}"')
        self.service.query(f'CREATE DATABASE "{self.DB}"')
        replacement = steps.database_oid(self.service, self.DB)
        with self.assertRaisesRegex(steps.Refused, "recorded before the migration; nothing renamed"):
            steps.swap_back(self.service, self.DB, OP, prev_oid, recorded)
        self.assertEqual(steps.database_oid(self.service, self.DB), replacement)
        self.assertEqual(steps.database_oid(self.service, prev), prev_oid)
        self.assertIsNone(steps.database_oid(self.service, steps.copy_name(self.DB, OP, "failed")))
        self.assertEqual(self.service.query("SELECT datallowconn::text FROM pg_database WHERE datname = $1", (self.DB,)),
                         [("true",)])
        self.service.query(f'DROP DATABASE "{self.DB}"')
        self.service.query(f'ALTER DATABASE "{aside}" RENAME TO "{self.DB}"')
        self.assertEqual(steps.swap_back(self.service, self.DB, OP, prev_oid, recorded), "swapped")
        self.assertEqual(steps.swap_back(self.service, self.DB, OP, prev_oid, recorded), "already swapped")
        restored = steps.database_properties(self.service, self.DB)
        self.assertEqual(restored["oid"], prev_oid)
        self.assertEqual(steps.comparable(restored), steps.comparable(recorded))
        with self.live() as conn:
            self.assertEqual(steps.compare_fingerprints(s2, steps.fingerprint(conn, columns)), [])
            self.assertEqual(conn.query("SHOW search_path"), [('"$user", public',)])
        with self.assertRaisesRegex(pgconn.Refused, "not currently accepting connections"):
            pgconn.Connection(self.url, dbname=steps.copy_name(self.DB, OP, "failed"))
        # a run stopped after the rename COMMIT but before closing __failed_ (the order before the fix): the retry closes it
        failed = steps.copy_name(self.DB, OP, "failed")
        self.service.query(f'ALTER DATABASE "{failed}" ALLOW_CONNECTIONS true')
        pgconn.Connection(self.url, dbname=failed).close()
        self.assertEqual(steps.swap_back(self.service, self.DB, OP, prev_oid, recorded), "already swapped")
        self.assertEqual(self.service.query("SELECT datallowconn::text FROM pg_database WHERE datname = $1", (failed,)),
                         [("false",)])
        with self.assertRaisesRegex(pgconn.Refused, "not currently accepting connections"):
            pgconn.Connection(self.url, dbname=failed)
        self.assertTrue(self.service.query("SELECT shobj_description(oid, 'pg_database') FROM pg_database WHERE datname = $1",
                                           (failed,))[0][0].startswith(f"qaspa-upgrade {OP} migrated "))
        with self.assertRaisesRegex(steps.Refused, "not the database that was live"):
            steps.drop_copy(self.service, self.DB, OP, "failed", prev_oid)
        self.assertEqual(steps.drop_copy(self.service, self.DB, OP, "failed", recorded["oid"]), "dropped")
        self.assertIsNone(steps.database_oid(self.service, failed))
        # another database under the failed name (the original dropped above): refused, its datallowconn untouched
        self.service.query(f'CREATE DATABASE "{failed}"')
        self.addCleanup(self.service.query, f'DROP DATABASE IF EXISTS "{failed}"')
        with self.assertRaisesRegex(steps.Refused, "not the migrated database"):
            steps.swap_back(self.service, self.DB, OP, prev_oid, recorded)
        self.assertEqual(self.service.query("SELECT datallowconn::text FROM pg_database WHERE datname = $1", (failed,)),
                         [("true",)])

    def test_drop_refuses_anything_but_this_operations_copy(self):
        live_oid = steps.database_oid(self.service, self.DB)
        prev = steps.copy_name(self.DB, OP, "prev")
        self.service.query(f'CREATE DATABASE "{prev}"')   # interrupted S3: no comment yet
        with self.assertRaisesRegex(steps.Refused, "not marked"):
            steps.drop_copy(self.service, self.DB, OP, "prev", live_oid)
        self.service.query(f"""COMMENT ON DATABASE "{prev}" IS 'qaspa-upgrade 20261220T120000Z-ffffffff copy'""")
        with self.assertRaisesRegex(steps.Refused, "not marked"):   # another operation's mark, even before migration
            steps.drop_copy(self.service, self.DB, OP, "prev", live_oid, before_migration=True)
        self.service.query(f'COMMENT ON DATABASE "{prev}" IS NULL')
        with self.assertRaisesRegex(steps.Refused, "oid of the live database"):
            steps.drop_copy(self.service, self.DB, OP, "prev", steps.database_oid(self.service, prev), before_migration=True)
        with self.assertRaisesRegex(steps.Refused, "is ever dropped"):
            steps.drop_copy(self.service, self.DB, OP, "live", live_oid)
        # an unmarked database under the copy's name with no recorded oid (S3 failed because it already existed, or
        # was cut short before the journal recorded the copy): not proven ours, kept for inspection
        foreign = steps.database_oid(self.service, prev)
        self.assertRegex(steps.drop_copy(self.service, self.DB, OP, "prev", live_oid, before_migration=True), "^kept: ")
        self.assertEqual(steps.database_oid(self.service, prev), foreign)
        with self.assertRaisesRegex(steps.Refused, "not the copy"):
            steps.drop_copy(self.service, self.DB, OP, "prev", live_oid, before_migration=True, copy_oid="1")
        self.assertEqual(steps.database_oid(self.service, prev), foreign)
        # the recorded oid proves the unmarked copy is this operation's
        self.assertEqual(steps.drop_copy(self.service, self.DB, OP, "prev", live_oid, before_migration=True, copy_oid=foreign),
                         "dropped")
        self.assertEqual(steps.drop_copy(self.service, self.DB, OP, "prev", live_oid), "absent")
        prev_oid = steps.create_copy(self.service, self.DB, OP, live_oid)
        self.assertEqual(steps.drop_copy(self.service, self.DB, OP, "prev", live_oid), "dropped")
        self.assertIsNone(steps.database_oid(self.service, prev))
        self.assertNotEqual(prev_oid, live_oid)

    def test_the_operations_sessions_end_and_others_are_counted(self):
        with pgconn.Connection(self.url) as op_session, pgconn.Connection(self.url) as reader:
            op_session.query("SELECT set_config('application_name', $1, false)", (f"qaspa-upgrade-{OP}-migrate",))
            reader.query("SET application_name = 'external-reader'")
            self.assertEqual(len(steps.client_sessions(self.service, self.DB)), 2)
            self.assertEqual(steps.end_operation_sessions(self.service, OP, wait=1), 1)
            time.sleep(0.5)
            self.assertEqual([s[3] for s in steps.client_sessions(self.service, self.DB)], ["external-reader"])
        self.assertEqual(steps.wait_no_sessions(self.service, self.DB, seconds=5), [])

    def test_orphans_are_listed_or_unavailable(self):
        orphans = steps.orphan_directories(self.service)   # a plain role without EXECUTE on pg_ls_dir: None
        self.assertIsNone(orphans)

    def test_the_watchdog_cancels_the_operation_below_the_floor(self):
        with pgconn.Connection(self.url) as op_session:
            op_session.query("SELECT set_config('application_name', $1, false)", (f"qaspa-upgrade-{OP}-copy",))
            watch = steps.SpaceWatch(self.url, OP, [tempfile.gettempdir()], steps.database_oid(self.service, self.DB),
                                     floor=1 << 62, interval=0.2)
            watch.start()
            with self.assertRaises(pgconn.Refused) as cancelled:
                op_session.query("SELECT pg_sleep(30)")
            watch.stop()
        self.assertEqual(cancelled.exception.sqlstate, "57014")
        self.assertIn("free space", watch.tripped)


if __name__ == "__main__":
    unittest.main()

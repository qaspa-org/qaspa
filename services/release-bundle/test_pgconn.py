"""pgconn.py: libpq parsing, the client environment, `exec` without the URL in argv, in-process sessions and the one
redaction (upgrade plan §6). Redaction is pure Python and runs everywhere; the libpq cases need libpq (on the bundle's
Linux host and in CI, where no case may skip) and the session cases PREFLIGHT_TEST_DATABASE_URL."""
import ctypes.util
import os
import re
import subprocess
import sys
import unittest
from pathlib import Path

import pgconn

HERE = Path(__file__).resolve().parent
LIBPQ = ctypes.util.find_library("pq") is not None or Path("/usr/lib/x86_64-linux-gnu/libpq.so.5").exists()
DB_URL = os.getenv("PREFLIGHT_TEST_DATABASE_URL")
SECRET = "s3cr et'p@ss"


class Redaction(unittest.TestCase):
    CASES = [
        ("postgresql://qaspa:s3cret@127.0.0.1:5432/qaspa", "postgresql://qaspa:***@127.0.0.1:5432/qaspa"),
        ("postgresql://onlyuser@db/qaspa", "postgresql://onlyuser@db/qaspa"),
        ("postgresql://u@h/q?user=a&password=s3cret&sslmode=require", "postgresql://u@h/q?user=a&password=***&sslmode=require"),
        ("postgresql://u@h/q?PASSWORD=s3cret#f", "postgresql://u@h/q?PASSWORD=***#f"),
        ("host=db sslpassword=k3y passfile=/home/q/.pgpass dbname=qaspa", "host=db sslpassword=*** passfile=*** dbname=qaspa"),
        ("host=db password='s3 cr\\'et' dbname=qaspa", "host=db password=*** dbname=qaspa"),
        ("host=db password = 'a b' user=q", "host=db password = *** user=q"),
        ("sslkey='/k/my key.pem' sslcert=/k/c.pem", "sslkey=*** sslcert=***"),
        ("connect failed: password='unterminated secret", "connect failed: password=***"),
        ("passwords=x password=", "passwords=x password="),
        ("no secrets here", "no secrets here"),
    ]

    def test_patterns(self):
        for text, expected in self.CASES:
            self.assertEqual(pgconn.redact(text), expected, text)

    def test_idempotent(self):
        for text, expected in self.CASES:
            self.assertEqual(pgconn.redact(expected), expected)

    def test_preflight_uses_the_one_redaction(self):
        import preflight
        self.assertIs(preflight.redact, pgconn.redact)


@unittest.skipUnless(LIBPQ, "libpq is not installed")
class Parsing(unittest.TestCase):
    URL = "postgresql://qaspa:s3cret@db.example:6543/qaspa?sslmode=require&connect_timeout=7"

    def test_fields_are_libpqs(self):
        parsed = pgconn.fields(self.URL)
        self.assertEqual({k: f.value for k, f in parsed.items()},
                         {"user": "qaspa", "password": "s3cret", "host": "db.example", "port": "6543", "dbname": "qaspa",
                          "sslmode": "require", "connect_timeout": "7"})
        self.assertTrue(parsed["password"].secret)
        self.assertFalse(parsed["user"].secret)
        self.assertEqual(parsed["password"].envvar, "PGPASSWORD")

    def test_an_invalid_url_is_refused_without_its_secret(self):
        with self.assertRaises(pgconn.Refused) as caught:
            pgconn.fields("postgresql://u:s3cret@h/q?nosuchfield=1")
        self.assertNotIn("s3cret", str(caught.exception))
        self.assertIn("invalid URI query parameter", str(caught.exception))
        # libpq quotes the broken token, here a piece of the password; a known keyword stays readable
        for url in ("postgresql://u:pa%zzword@h/q", "host=h password"):
            with self.assertRaises(pgconn.Refused) as caught:
                pgconn.fields(url)
            self.assertNotIn("pa%zz", str(caught.exception))
            self.assertIn("not a valid libpq connection string", str(caught.exception))
        with self.assertRaises(pgconn.Refused) as caught:
            pgconn.fields("host=h password")
        self.assertIn('"password"', str(caught.exception))

    def test_child_env_carries_every_field(self):
        env = pgconn.child_env(self.URL, base={"PATH": "/bin", "PGAPPNAME": "inherited", "PGHOST": "other"})
        self.assertEqual((env["PGUSER"], env["PGPASSWORD"], env["PGHOST"], env["PGPORT"], env["PGDATABASE"]),
                         ("qaspa", "s3cret", "db.example", "6543", "qaspa"))
        self.assertEqual((env["PGSSLMODE"], env["PGCONNECT_TIMEOUT"]), ("require", "7"))
        self.assertEqual(env["PGAPPNAME"], "inherited", "a field the URL does not set keeps libpq's usual fallback")
        self.assertEqual(env["PATH"], "/bin")
        self.assertEqual(pgconn.child_env(self.URL, base={}, dbname="postgres")["PGDATABASE"], "postgres")
        # the key=value form is libpq's too
        self.assertEqual(pgconn.child_env("host=h dbname='a b'", base={})["PGDATABASE"], "a b")

    def test_a_field_without_an_environment_variable_is_refused(self):
        for url in ("postgresql://u@h/q?sslpassword=k3y", "postgresql://u@h/q?keepalives=0",
                    "postgresql://u@h/q?replication=database"):
            with self.assertRaises(pgconn.Refused) as caught:
                pgconn.child_env(url, base={})
            self.assertNotIn("k3y", str(caught.exception))
            self.assertIn("cannot take from the environment", str(caught.exception))

    def test_known_secret_values_are_masked_anywhere(self):
        url = "postgresql://qaspa:Tr1cky%40pw@h/q?sslkey=/etc/k.pem"
        text = "FATAL: password authentication failed (Tr1cky@pw); key /etc/k.pem"
        self.assertEqual(pgconn.redact(text, url), "FATAL: password authentication failed (***); key ***")

    def test_exec_keeps_the_url_out_of_argv_and_of_the_environment(self):
        env = {"PATH": os.environ["PATH"], "DATABASE_URL": self.URL, "SQL_URI": self.URL}
        script = 'printf "%s\\n" "$0" "$@"; env'
        out = subprocess.run([sys.executable, "-I", str(HERE / "pgconn.py"), "exec", "--", "sh", "-c", script, "x"],
                             env=env, capture_output=True, text=True, timeout=30)
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertIn("PGPASSWORD=s3cret", out.stdout)
        self.assertNotIn("DATABASE_URL", out.stdout)
        self.assertNotIn("SQL_URI", out.stdout)
        self.assertNotIn("postgresql://", out.stdout)

    def test_exec_refuses_before_running_anything(self):
        for env, needle in (({"PATH": os.environ["PATH"]}, "DATABASE_URL is not set"),
                            ({"PATH": os.environ["PATH"], "DATABASE_URL": "postgresql://u@h/q?sslpassword=k3y"},
                             "sslpassword")):
            out = subprocess.run([sys.executable, "-I", str(HERE / "pgconn.py"), "exec", "--", "touch", "/nonexistent/x"],
                                 env=env, capture_output=True, text=True, timeout=30)
            self.assertEqual(out.returncode, 2)
            self.assertIn(needle, out.stderr)
            self.assertNotIn("k3y", out.stderr)


@unittest.skipUnless(LIBPQ and DB_URL, "libpq and PREFLIGHT_TEST_DATABASE_URL required")
class Sessions(unittest.TestCase):
    def test_query_and_second_dbname(self):
        with pgconn.Connection(DB_URL) as conn:
            self.assertEqual(conn.query("SELECT $1::int + 1, NULL::text", (41,)), [("42", None)])
            own = conn.query("SELECT current_database()")[0][0]
        with pgconn.Connection(DB_URL, dbname="postgres") as conn:
            self.assertEqual(conn.query("SELECT current_database(), current_user")[0][0], "postgres")
        self.assertNotEqual(own, "postgres")

    def test_errors_carry_the_sqlstate(self):
        with pgconn.Connection(DB_URL) as conn:
            with self.assertRaises(pgconn.Refused) as caught:
                conn.query("SELECT * FROM no_such_table_here")
        self.assertEqual(caught.exception.sqlstate, "42P01")

    def test_a_failed_connection_is_redacted(self):
        user = pgconn.fields(DB_URL).get("user")
        bad = f"postgresql://{user.value if user else 'x'}:{SECRET.replace(' ', '%20').replace(chr(39), '%27')}" \
              f"@127.0.0.1:1/q?connect_timeout=2"
        with self.assertRaises(pgconn.Refused) as caught:
            pgconn.Connection(bad)
        self.assertNotIn(SECRET, str(caught.exception))
        self.assertIn("cannot connect", str(caught.exception))

    def test_psql_through_exec_never_sees_the_url(self):
        env = {**os.environ, "DATABASE_URL": DB_URL}
        out = subprocess.run([sys.executable, "-I", str(HERE / "pgconn.py"), "exec", "--", "psql", "-X", "-tAc",
                              "SELECT current_database() || ' ' || application_name FROM pg_stat_activity "
                              "WHERE pid = pg_backend_pid()"],
                             env=env, capture_output=True, text=True, timeout=30)
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertEqual(out.stdout.split(), [pgconn.fields(DB_URL)["dbname"].value, "psql"])


class NoUrlInArgv(unittest.TestCase):
    """Every PostgreSQL client the operator documents and scripts run gets its connection through `pg` (libpq's
    environment), never a database URL in argv, where the password shows in /proc/<pid>/cmdline (upgrade plan §6)."""

    CLIENT = re.compile(r'(?<![\w-])(psql|pg_dump|pg_restore)\b[^\n|;]*"\$\{?(\w*DATABASE_URL|SQL_URI)\b')

    def test_documented_steps_and_scripts_pass_no_url_to_a_client(self):
        for name in ("RUNBOOK.md", "PILOT.md", "pilot.sh", "ops.sh"):
            text = (HERE / name).read_text()
            calls = [m.group(0) for m in self.CLIENT.finditer(text)]
            self.assertEqual(calls, [], name)

    def test_the_pattern_finds_a_url_in_argv(self):
        for line in ('psql "$DATABASE_URL" -tAc x', 'pg_dump --file=x "$DATABASE_URL"',
                     'pg_restore --dbname="$QASPA_RESTORE_DATABASE_URL" x'):
            self.assertRegex(line, self.CLIENT)
        for line in ('pg psql -tAc x', 'pg_tools_match "$DATABASE_URL" || exit 1', 'pg pg_dump --file=x'):
            self.assertNotRegex(line, self.CLIENT)


if __name__ == "__main__":
    unittest.main()

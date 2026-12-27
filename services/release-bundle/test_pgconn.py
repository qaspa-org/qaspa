"""pgconn.py: libpq parsing, the client environment, `exec` without the URL in argv, in-process sessions and the one
redaction (upgrade plan §6). Redaction is pure Python and runs everywhere; the libpq cases need libpq (on the bundle's
Linux host and in CI, where no case may skip) and the session cases PREFLIGHT_TEST_DATABASE_URL."""
import ctypes.util
import json
import os
import re
import subprocess
import sys
import unittest
from unittest import mock
from pathlib import Path

import pgconn

HERE = Path(__file__).resolve().parent
LIBPQ = ctypes.util.find_library("pq") is not None or Path("/usr/lib/x86_64-linux-gnu/libpq.so.5").exists()
DB_URL = os.getenv("PREFLIGHT_TEST_DATABASE_URL")
SECRET = "s3cr et'p@ss"


class Redaction(unittest.TestCase):
    CASES = [
        ("postgresql://qaspa:s3cret@127.0.0.1:5432/qaspa", "postgresql://***@127.0.0.1:5432/qaspa"),
        ("postgresql://onlyuser@db/qaspa", "postgresql://***@db/qaspa"),
        ("postgresql://u@h/q?user=a&password=s3cret&sslmode=require", "postgresql://***@h/q?user=a&password=***&sslmode=require"),
        ("postgresql://u@h/q?PASSWORD=s3cret#f", "postgresql://***@h/q?PASSWORD=***#f"),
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

    def test_adjacent_assignments_keep_their_delimiters(self):
        source = "password='a\\'b'passfile=/tmp/key&sslkey=\"quoted elsewhere\" # end\n"
        masked = 'password=***passfile=***&sslkey="quoted elsewhere" # end\n'
        self.assertEqual(pgconn.redact(source * 1024), masked * 1024)

    def test_the_shared_doctor_vectors(self):
        """docs/product/contracts/doctor.v1/redaction.json: the same rules as the helper's doctor."""
        vectors = json.loads((HERE.parents[1] / "docs/product/contracts/doctor.v1/redaction.json").read_text())
        for case in vectors["cases"]:
            self.assertEqual(pgconn.redact(case["in"]), case["out"], case["in"])

    def test_preflight_uses_the_one_redaction(self):
        import preflight
        self.assertIs(preflight.redact, pgconn.redact)


class DestinationEnvironment(unittest.TestCase):
    def test_hidden_destination_is_refused_before_connecting_or_starting_a_client(self):
        parsed = {"host": pgconn.Field("host", "PGHOST", "127.0.0.1", False)}
        for name in ("PGHOSTADDR", "PGSERVICE", "PGPORT"):
            with self.subTest(name=name), mock.patch.dict(os.environ, {name: "remote"}, clear=True):
                with mock.patch.object(pgconn, "fields", return_value=parsed), mock.patch.object(pgconn, "libpq") as lib:
                    with self.assertRaisesRegex(pgconn.Refused, name):
                        pgconn.Connection("host=127.0.0.1")
                    lib.assert_not_called()
                    with self.assertRaisesRegex(pgconn.Refused, name):
                        pgconn.child_env("host=127.0.0.1")

    def test_explicit_remote_connections_remain_supported(self):
        parsed = {"host": pgconn.Field("host", "PGHOST", "remote.example", False),
                  "port": pgconn.Field("port", "PGPORT", "6543", False)}
        with mock.patch.object(pgconn, "fields", return_value=parsed):
            env = pgconn.child_env("remote", base={})
        self.assertEqual((env["PGHOST"], env["PGPORT"]), ("remote.example", "6543"))

    def test_explicit_destination_wins_without_mutating_the_parent_environment(self):
        parsed = {key: pgconn.Field(key, env, value, False) for key, env, value in
                  (("host", "PGHOST", "localhost"), ("hostaddr", "PGHOSTADDR", "127.0.0.1"),
                   ("port", "PGPORT", "5432"))}
        base = {"PGHOSTADDR": "192.0.2.10", "PGHOST": "remote", "PGPORT": "9999"}
        with mock.patch.object(pgconn, "fields", return_value=parsed):
            env = pgconn.child_env("explicit", base=base)
        self.assertEqual((env["PGHOST"], env["PGHOSTADDR"], env["PGPORT"]), ("localhost", "127.0.0.1", "5432"))
        self.assertEqual(base["PGHOSTADDR"], "192.0.2.10")
        with self.assertRaisesRegex(pgconn.Refused, "PGHOST"):
            pgconn.validate_destination_environment({}, {"PGHOST": "remote"})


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
    """No program the operator documents or the scripts run gets a database URL in argv, where the password shows in
    /proc/<pid>/cmdline (upgrade plan §6): PostgreSQL clients run through `pg` (libpq's environment), and any other
    command, a Python helper included, gets the URL through its environment. A URL variable may be an argument only
    of the ops.sh shell functions below, which run no process with it in argv."""

    URL = re.compile(r'"\$\{?(\w*DATABASE_URL|SQL_URI)\}?"')
    FUNCTIONS = {"with_database_url", "pg_tools_match"}   # bash functions: the URL reaches awk/pg via the environment

    @classmethod
    def commands_given_a_url(cls, text):
        text = text.replace("\\\n", " ")
        found = []
        for line in text.splitlines():
            code = re.sub(r"'[^']*'", "''", line.split(" # ")[0])
            if code.lstrip().startswith("#"):
                continue
            for m in cls.URL.finditer(code):
                segment = re.split(r"\$\(|\||;|&&|\(", code[:m.start()])[-1]
                words = [w for w in segment.split() if not re.fullmatch(r"\w+=\S*", w)]
                if not words or words[0] not in cls.FUNCTIONS:
                    found.append(line.strip())
        return found

    def test_documented_steps_and_scripts_pass_no_url_in_argv(self):
        for name in ("RUNBOOK.md", "PILOT.md", "pilot.sh", "ops.sh", "rehearse.sh"):
            self.assertEqual(self.commands_given_a_url((HERE / name).read_text()), [], name)

    def test_the_check_finds_a_url_in_argv(self):
        for line in ('psql "$DATABASE_URL" -tAc x', 'pg_dump --file=x "$DATABASE_URL"',
                     'x=$(pg_restore --dbname="$QASPA_RESTORE_DATABASE_URL" x)',
                     "restore_db=$(python3.11 -I -c 'import sys; print(sys.argv[1])' \\\n    \"$QASPA_RESTORE_DATABASE_URL\")",
                     'env=$(QASPA_X=1 helper "${SQL_URI}")'):
            self.assertTrue(self.commands_given_a_url(line), line)
        for line in ('pg psql -tAc x', 'pg_tools_match "$DATABASE_URL" || exit 1', 'pg pg_dump --file=x',
                     'env=$(with_database_url "$f" "$QASPA_RESTORE_DATABASE_URL") || exit 1',
                     'restore_db=$(QASPA_PG_URL_ENV=QASPA_RESTORE_DATABASE_URL pg_dbname) || exit 1'):
            self.assertEqual(self.commands_given_a_url(line), [], line)

    @unittest.skipUnless(LIBPQ, "libpq required")
    def test_dbname_reads_the_url_from_the_environment(self):
        url = "postgresql://u:secret@h/qaspa%20restore?dbname=other&application_name=x"
        for value, expected in ((url, "other"), ("postgresql://u:secret@h/qaspa%20restore", "qaspa restore"),
                                ("postgresql://u:secret@h", "")):
            r = subprocess.run([sys.executable, "-I", "-B", str(HERE / "pgconn.py"), "dbname", "--url-env", "U"],
                               capture_output=True, text=True, env={**os.environ, "U": value})
            self.assertEqual((r.returncode, r.stdout), (0, expected + "\n"), r.stderr)


if __name__ == "__main__":
    unittest.main()

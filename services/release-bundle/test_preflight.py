"""G9.3 preflight regressions: invalid configurations fail before node/database contact; live checks fail closed.

PostgreSQL cases run against PREFLIGHT_TEST_DATABASE_URL and need psycopg2. Its setup drops goose_db_version, vars and
blocks, so the URL must name a disposable database: postgresql://host/<name>_test without a query string.
"""
import os
from pathlib import Path
import re
import socket
import time
from unittest import mock
import subprocess
import sys
import unittest

import preflight
import release
from test_release import Fixture, ROOT

SECRET = "s3cret-Never-Print"
GENESIS = "1975a83480fb493e8dc0af0a3aea4d9855e59c3269910c9faef6db1d08986cf8"


def free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


class DestinationEnvironment(unittest.TestCase):
    def test_hidden_hostaddr_is_refused_before_psycopg_can_connect(self):
        parsed = {"host": preflight.pgconn.Field("host", "PGHOST", "localhost", False)}
        with mock.patch.dict(os.environ, {"PGHOSTADDR": "192.0.2.10"}, clear=True):
            with mock.patch.object(preflight.pgconn, "fields", return_value=parsed):
                with self.assertRaisesRegex(preflight.Failed, "destination refused: inherited PGHOSTADDR"):
                    preflight.database_state("host=localhost dbname=qaspa")


class PreflightFixture(Fixture):
    def setUp(self):
        super().setUp()
        self.appdir = self.tmp / "node"
        self.port = free_port()  # nothing listens here
        self.env = {"ADDRESS_PROFILE": "pq-devnet-1", "EXPECTED_GENESIS_HASH": self.manifest["profile"]["genesis_hash"],
                    "KASPAD_HOST_1": f"127.0.0.1:{self.port}", "KASPAD_RPC_ADDRESS": f"127.0.0.1:{self.port}",
                    "KASPAD_ENABLED": "true", "DATABASE_URL": f"postgresql://qaspa:{SECRET}@127.0.0.1:{self.port}/q",
                    "CORS_ALLOWED_ORIGINS": "http://localhost:3000", "HOST": "0.0.0.0"}
        self.node = ["--pq-devnet", "--utxoindex", f"--appdir={self.appdir}", "--rpclisten=127.0.0.1:16110",
                     "--listen=0.0.0.0:16111"]

    def errors(self, env=None, node=None, bridge=None, allowed=()):
        return preflight.static_checks(self.manifest, env or self.env, preflight.parse_node(node or self.node),
                                       self.bundle, bridge, set(allowed))

    def assertRejects(self, item, text, **kwargs):
        errors = self.errors(**kwargs)
        self.assertTrue(any(e.startswith(f"{item}:") and text in e for e in errors), errors)

    def cli(self, env, *extra, node=None):
        path = self.tmp / "services.env"
        path.write_text("".join(f"{k}={v}\n" for k, v in env.items()))
        path.chmod(0o600)
        return subprocess.run([sys.executable, "-B", Path(preflight.__file__), "--bundle", self.bundle,
                               "--env", path, *extra, "--", *(node or self.node)], capture_output=True, text=True)


class StaticTest(PreflightFixture):
    def test_valid_configuration(self):
        self.assertEqual(self.errors(), [])
        result = self.cli(self.env, "--static-only")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("PREFLIGHT=STATIC_OK", result.stdout)
        self.assertNotIn("PASS", result.stdout)

    def test_private_profile_needs_its_selector_and_loopback_endpoints(self):
        anchor = release.genesis_from_source(self.repo, release.QUALIFICATION)
        self.manifest["profile"].update(name=anchor["profile"], genesis_hash=anchor["genesis_hash"],
                                        node_flag=anchor["selector"], network="kaspa-testnet-3", data_dir=anchor["directory"])
        self.env.update(ADDRESS_PROFILE=anchor["profile"], EXPECTED_NETWORK_NAME="kaspa-testnet-3",
                        EXPECTED_GENESIS_HASH=anchor["genesis_hash"], HOST="127.0.0.1")
        self.node = [anchor["selector"], "--utxoindex", f"--appdir={self.appdir}", "--listen=127.0.0.1:26413"]
        self.assertEqual(self.errors(), [])
        self.assertRejects(1, anchor["selector"], node=self.node + ["--pq-devnet"])
        self.assertRejects(2, "EXPECTED_NETWORK_NAME", env={**self.env, "EXPECTED_NETWORK_NAME": "kaspa-devnet"})
        self.assertRejects(6, "reset", node=self.node + ["--reset-db"])
        self.assertRejects(7, "loopback", node=self.node + ["--connect=192.0.2.1:26413"])
        self.assertRejects(7, "loopback", env={**self.env, "HOST": "0.0.0.0"})

    def test_1_profile_must_be_explicit(self):
        self.assertRejects(1, "ADDRESS_PROFILE", env={**self.env, "ADDRESS_PROFILE": ""})
        self.assertRejects(1, "--pq-devnet", node=self.node[1:])
        self.assertRejects(1, "--pq-devnet", node=self.node + ["--pq-testnet-3"])
        self.assertRejects(1, "--pq-devnet", node=self.node + ["--testnet"])
        self.assertRejects(1, "command line", node=self.node + ["--configfile=/etc/kaspad.toml"])

    def test_2_components_share_one_identity(self):
        self.assertRejects(2, "EXPECTED_GENESIS_HASH", env={**self.env, "EXPECTED_GENESIS_HASH": "0" * 64})
        self.assertRejects(2, "EXPECTED_GENESIS_HASH", env={k: v for k, v in self.env.items()
                                                            if k != "EXPECTED_GENESIS_HASH"})
        self.assertRejects(2, "KASPAD_RPC_ADDRESS", env={**self.env, "KASPAD_RPC_ADDRESS": "127.0.0.1:1"})
        self.assertRejects(2, "KASPAD_RPC_ADDRESS", env={**self.env, "KASPAD_ENABLED": "false"})
        self.assertRejects(2, "one PostgreSQL", env={**self.env, "SQL_URI": "postgresql://x@127.0.0.1/other"})
        # the API reads only DATABASE_URL: SQL_URI alone passes the indexer, not the API
        only_sql = {k: v for k, v in self.env.items() if k != "DATABASE_URL"}
        self.assertRejects(2, "DATABASE_URL is required", env={**only_sql, "SQL_URI": self.env["DATABASE_URL"]})
        self.assertRejects(2, "DATABASE_URL is required", env=only_sql)
        self.assertEqual(self.errors(env={**self.env, "SQL_URI": self.env["DATABASE_URL"]}), [])

    def test_6_directories_are_dedicated(self):
        self.assertRejects(6, "explicit", node=[a for a in self.node if not a.startswith("--appdir")])
        (self.appdir / "kaspa-testnet-10").mkdir(parents=True)
        self.assertRejects(6, "kaspa-testnet-10")
        self.assertRejects(6, "inside the release bundle", node=self.node + [f"--appdir={self.bundle}/node"])
        (self.appdir / "kaspa-testnet-10").rmdir()
        (self.appdir / self.manifest["profile"]["data_dir"]).mkdir()
        self.assertEqual(self.errors(), [])

    def test_7_exposure_matches_topology(self):
        self.assertRejects(7, "--rpclisten=0.0.0.0:16110", node=self.node + ["--rpclisten=0.0.0.0:16110"])
        self.assertRejects(7, "--rpclisten-borsh=public", node=self.node + ["--rpclisten-borsh=public"])
        self.assertRejects(7, "public address", env={**self.env, "KASPAD_HOST_1": "8.8.8.8:16110",
                                                     "KASPAD_RPC_ADDRESS": "8.8.8.8:16110"})
        # The repository's multi-instance bridge example binds Stratum on every interface.
        self.assertRejects(7, "stratum_port ':5559'", bridge=ROOT / "bridge/config.yaml")
        private = self.tmp / "bridge.yaml"
        private.write_text('kaspad_address: "127.0.0.1:16110"\ninstances:\n  - stratum_port: "10.0.0.5:5555"\n')
        self.assertEqual(self.errors(bridge=private), [])

    def test_8_secrets_stay_private_and_unprinted(self):
        path = self.tmp / "loose.env"
        path.write_text("".join(f"{k}={v}\n" for k, v in self.env.items()))
        path.chmod(0o644)
        self.assertTrue(any(e.startswith("8:") for e in preflight.read_env(path)[1]))
        self.assertRejects(8, "command line", node=self.node + [f"--addpeer=postgres://u:{SECRET}@h"])
        bad = {**self.env, "ADDRESS_PROFILE": "", "SQL_URI": f"postgresql://other:{SECRET}@10.0.0.9/db"}
        result = self.cli(bad)
        self.assertEqual(result.returncode, 1)
        self.assertNotIn(SECRET, result.stdout + result.stderr)
        result = self.cli(self.env, "--static-only")  # live DB failure path is covered in LiveTest
        self.assertNotIn(SECRET, result.stdout + result.stderr)

    def test_9_development_overrides_are_never_silent(self):
        for name, env, node in (("rate-limit-disabled", {"RATE_LIMIT_ENABLED": "false"}, []),
                                ("cors-wildcard", {"CORS_ALLOWED_ORIGINS": "*"}, []),
                                ("unsafe-rpc", {}, ["--unsaferpc"]),
                                ("unsynced-mining", {}, ["--enable-unsynced-mining"]),
                                ("example-db-password", {"DATABASE_URL": "postgresql://qaspa:qaspa@127.0.0.1/q"}, [])):
            with self.subTest(name):
                self.assertRejects(9, name, env={**self.env, **env}, node=self.node + node)
                self.assertEqual(self.errors(env={**self.env, **env}, node=self.node + node, allowed=[name]), [])
        self.manifest["release_class"] = "public"
        self.assertRejects(9, "unsafe-rpc", node=self.node + ["--unsaferpc"], allowed=["unsafe-rpc"])
        self.assertRejects(9, "preallocation", node=self.node + ["--num-prealloc-utxos=10"])

    def test_tampered_bundle_fails_before_configuration(self):
        self.put("built-cli/kaspad", b"\x7fELF tampered")
        result = self.cli(self.env, "--static-only")
        self.assertEqual(result.returncode, 1)
        self.assertIn("SHA-256 mismatch: built-cli/kaspad", result.stderr)

    def test_rate_limit_uses_api_boolean_semantics(self):
        for value in ("", "true", "TrUe", "1"):
            with self.subTest(value=value):
                self.assertEqual(self.errors(env={**self.env, "RATE_LIMIT_ENABLED": value}), [])
        for value in ("0", "off", " true ", "unexpected"):
            with self.subTest(value=value):
                env = {**self.env, "RATE_LIMIT_ENABLED": value}
                self.assertRejects(9, "rate-limit-disabled", env=env)
                self.assertEqual(self.errors(env=env, allowed=["rate-limit-disabled"]), [])
                with mock.patch.dict(self.manifest, release_class="public"):
                    self.assertRejects(9, "rate-limit-disabled", env=env, allowed=["rate-limit-disabled"])

    def test_rate_limit_file_and_inherited_environment(self):
        with mock.patch.dict(os.environ, RATE_LIMIT_ENABLED="off"):
            for value in (None, "0", '" true "'):
                with self.subTest(value=value):
                    env = self.env if value is None else {**self.env, "RATE_LIMIT_ENABLED": value}
                    result = self.cli(env, "--static-only")
                    self.assertEqual(result.returncode, 1, result.stderr)
                    self.assertIn("9: development override rate-limit-disabled", result.stderr)
            for value in ("", "'TrUe'"):
                with self.subTest(value=value):
                    result = self.cli({**self.env, "RATE_LIMIT_ENABLED": value}, "--static-only")
                    self.assertEqual(result.returncode, 0, result.stderr)
            result = self.cli({**self.env, "RATE_LIMIT_ENABLED": '"${LIMIT}"'}, "--static-only")
            self.assertEqual(result.returncode, 1, result.stderr)
            self.assertIn("RATE_LIMIT_ENABLED in the env file must be a literal shell assignment", result.stderr)
        with mock.patch.dict(os.environ, RATE_LIMIT_ENABLED="true"):
            # bash also exports these: `export NAME=off`, and an assignment behind another one on the same line
            for name, expected in (("export RATE_LIMIT_ENABLED", "development override rate-limit-disabled"),
                                   ("OTHER=1 RATE_LIMIT_ENABLED", "must be a literal shell assignment"),
                                   ("OTHER=1; export RATE_LIMIT_ENABLED", "must be a literal shell assignment")):
                with self.subTest(name=name):
                    result = self.cli({**self.env, name: "off"}, "--static-only")
                    self.assertEqual(result.returncode, 1, result.stderr)
                    self.assertIn(expected, result.stderr)
            result = self.cli({**self.env, "export RATE_LIMIT_ENABLED": "true"}, "--static-only")
            self.assertEqual(result.returncode, 0, result.stderr)


class LiveTest(PreflightFixture):
    def test_unreachable_node_fails_before_database(self):
        result = self.cli(self.env)
        self.assertEqual(result.returncode, 1)
        self.assertIn(f"3: node RPC 127.0.0.1:{self.port} is unreachable", result.stderr)
        self.assertNotIn("PREFLIGHT=PASS", result.stdout)

    def test_node_identity(self):
        """The node's reported PQ identity proves the chain, so a node that pruned the Genesis block passes (#131); no
        Genesis block is fetched. Another chain id, Genesis or contract, or no identity at all, is refused."""
        profile = self.manifest["profile"]
        self.assertEqual(profile["admission_contract"], 2)
        server = {"networkId": "devnet", "pqChainId": profile["chain_id"], "genesisHash": GENESIS, "pqPaymentVersion": 2}
        dag = {"networkName": "kaspa-devnet"}
        self.assertEqual(preflight.check_node_identity(self.manifest, dag, server), "kaspa-devnet")
        self.assertEqual(preflight.check_node_identity(self.manifest, dag, {**server, "genesisHash": GENESIS.upper()}),
                         "kaspa-devnet")
        refused = [
            ({"networkName": "kaspa-testnet-3"}, server),
            (dag, {**server, "networkId": "testnet-3"}),
            (dag, {**server, "hasStealthSupport": True}),
            (dag, {**server, "mldsaMasterActivationDaa": "0"}),
            (dag, {**server, "pqChainId": "ab" * 32}),
            (dag, {**server, "genesisHash": "cd" * 32}),
            (dag, {**server, "pqPaymentVersion": 1}),
            (dag, {**server, "pqPaymentVersion": 3}),
            (dag, {k: v for k, v in server.items() if k != "pqChainId"}),
            (dag, {"genesisHash": GENESIS}),  # a legacy node: no PQ identity
            (dag, {"error": {"message": "x"}}),
            ({"error": {"message": "x"}}, server),
            ({}, server),
        ]
        for dag_, server_ in refused:
            with self.subTest(dag=dag_, server=server_), self.assertRaisesRegex(preflight.Failed, "^3:"):
                preflight.check_node_identity(self.manifest, dag_, server_)

    def test_schema_version(self):
        expected = self.manifest["db_schema"]["version"]
        preflight.check_schema(self.manifest, None)
        preflight.check_schema(self.manifest, expected)
        for version, text in ((expected + 1, "newer"), (expected - 1, "older")):
            with self.assertRaisesRegex(preflight.Failed, text):
                preflight.check_schema(self.manifest, version)

    def test_index_identity_and_history(self):
        bound = {"network_name": "kaspa-devnet", "history_start_hash": GENESIS, "history_from_genesis": "true",
                 "vspc_last_start_hash": "ab" * 32}
        preflight.check_index(self.manifest, "kaspa-devnet", {}, False, False, GENESIS)
        preflight.check_index(self.manifest, "kaspa-devnet", bound, True, True, "cd" * 32)
        for args, text in ((({}, True, False, GENESIS), "^5: existing index rows"),
                           (({}, False, False, "cd" * 32), "^10: source history"),
                           (({**bound, "history_from_genesis": ""}, True, True, GENESIS), "^5: incomplete"),
                           (({**bound, "network_name": "kaspa-simnet"}, True, True, GENESIS), "^5: index belongs"),
                           (({**bound, "history_start_hash": "ef" * 32}, True, True, GENESIS), "^5: .*another Genesis"),
                           (({**bound, "history_from_genesis": "false", "history_start_hash": "ef" * 32},
                             True, True, GENESIS), "^10: index does not cover"),
                           ((bound, True, False, GENESIS), "^5: source does not know the index cursor")):
            with self.subTest(text), self.assertRaisesRegex(preflight.Failed, text):
                preflight.check_index(self.manifest, "kaspa-devnet", *args)


@unittest.skipUnless(os.getenv("PREFLIGHT_TEST_DATABASE_URL"), "PREFLIGHT_TEST_DATABASE_URL is not set")
class PostgresTest(PreflightFixture):
    def setUp(self):
        super().setUp()
        import psycopg2
        self.url = os.environ["PREFLIGHT_TEST_DATABASE_URL"]
        # no query string: libpq lets ?dbname= / ?host= override the path, so the checked name would not be the target
        if not re.fullmatch(r"postgres(ql)?://[^/?]+/[A-Za-z0-9_]+_test", self.url):
            self.fail("refusing to drop tables: PREFLIGHT_TEST_DATABASE_URL must be postgresql://host/<name>_test "
                      "without a query string")
        self.conn = psycopg2.connect(self.url)
        self.conn.autocommit = True
        self.addCleanup(self.conn.close)
        self.sql("DROP TABLE IF EXISTS goose_db_version, vars, blocks")
        self.addCleanup(self.sql, "DROP TABLE IF EXISTS goose_db_version, vars, blocks")

    def sql(self, statement, *args):
        with self.conn.cursor() as cur:
            cur.execute(statement, args)

    def preflight_session(self):
        """database_state on a connection whose session settings and write refusal are recorded before its reads."""
        import psycopg2
        seen, real = {}, psycopg2.connect

        def connect(*args, **kwargs):
            conn = real(*args, **kwargs)
            with conn.cursor() as cur:
                for name in ("transaction_read_only", "statement_timeout", "lock_timeout"):
                    cur.execute(f"SHOW {name}")
                    seen[name] = cur.fetchone()[0]
                try:
                    cur.execute("DELETE FROM vars")
                except psycopg2.errors.ReadOnlySqlTransaction:
                    seen["write"] = "refused"
                except psycopg2.errors.UndefinedTable:
                    seen["write"] = "no table"
            conn.rollback()
            return conn

        with mock.patch.object(psycopg2, "connect", connect):
            return preflight.database_state(self.url), seen

    def test_fresh_and_bound_database_read_only(self):
        state, seen = self.preflight_session()
        self.assertEqual(state, (None, None, None))
        self.assertEqual(seen["transaction_read_only"], "on")
        self.sql("CREATE TABLE goose_db_version (version_id bigint, is_applied boolean)")
        self.sql("CREATE TABLE vars (key text PRIMARY KEY, value text)")
        self.sql("CREATE TABLE blocks (hash text)")
        expected = self.manifest["db_schema"]["version"]
        self.sql("INSERT INTO goose_db_version SELECT generate_series(0, %s), true", expected + 1)
        self.sql("INSERT INTO vars VALUES ('network_name', 'kaspa-devnet'), ('history_from_genesis', 'true')")
        version, metadata, has_rows = preflight.database_state(self.url)
        self.assertEqual((version, has_rows), (expected + 1, False))
        self.assertEqual(metadata, {"network_name": "kaspa-devnet", "history_from_genesis": "true"})
        with self.assertRaisesRegex(preflight.Failed, "newer than this bundle"):
            preflight.check_schema(self.manifest, version)
        with self.assertRaisesRegex(preflight.Failed, "^5: incomplete"):
            preflight.check_index(self.manifest, "kaspa-devnet", metadata, has_rows, False, GENESIS)
        # The session preflight opens is read-only and time-bounded: a write there is refused, rows are untouched.
        state, seen = self.preflight_session()
        self.assertEqual(state, (version, metadata, has_rows))
        self.assertEqual((seen["transaction_read_only"], seen["write"]), ("on", "refused"))
        self.assertEqual((seen["statement_timeout"], seen["lock_timeout"]), ("10s", "10s"))

    def test_held_lock_fails_on_time(self):
        """A session holding a lock on vars must not keep preflight waiting after PostgreSQL accepted it."""
        import psycopg2
        self.sql("CREATE TABLE vars (key text PRIMARY KEY, value text)")
        holder = psycopg2.connect(self.url)
        self.addCleanup(holder.close)
        with holder.cursor() as cur:
            cur.execute("LOCK TABLE vars IN ACCESS EXCLUSIVE MODE")
        started = time.monotonic()
        with mock.patch.object(preflight, "DB_READ_TIMEOUT_MS", 300), self.assertRaises(preflight.Failed) as caught:
            preflight.database_state(self.url)
        self.assertLess(time.monotonic() - started, 5)
        self.assertRegex(str(caught.exception), r"^4: PostgreSQL .* read failed: .*(lock|statement) timeout")
        holder.rollback()

    def test_unreachable_database_redacts_password(self):
        with self.assertRaises(preflight.Failed) as caught:
            preflight.database_state(self.env["DATABASE_URL"])
        self.assertIn("4: PostgreSQL postgresql://***@", str(caught.exception))
        self.assertNotIn(SECRET, str(caught.exception))

    def test_query_string_password_is_redacted(self):
        url = f"postgresql://qaspa@127.0.0.1:1/q?sslmode=disable&PASSWORD={SECRET}&application_name=x#f"
        with self.assertRaises(preflight.Failed) as caught:
            preflight.database_state(url)
        self.assertNotIn(SECRET, str(caught.exception))
        self.assertIn("&PASSWORD=***&application_name=x", str(caught.exception))
        self.assertEqual(preflight.redact(f"postgresql://u:{SECRET}@h/q?password={SECRET}"),
                         "postgresql://***@h/q?password=***")
        self.assertEqual(preflight.redact("postgresql://u@h/q?sslmode=require"), "postgresql://***@h/q?sslmode=require")


if __name__ == "__main__":
    unittest.main()



class BridgeYamlTest(PreflightFixture):
    def check_bridge(self, source):
        path = self.tmp / "bridge.yaml"
        path.write_text(source)
        return self.errors(bridge=path)

    def test_single_instance_plain_and_quoted_public_stratum_binds_are_rejected(self):
        for source in (
            "stratum_port: 0.0.0.0:5555\n",
            "stratum_port: '0.0.0.0:5555'\n",
            'stratum_port: "0.0.0.0:5555"\n',
        ):
            errors = self.check_bridge(source)
            self.assertTrue(any(e.startswith("7:") and "stratum_port" in e for e in errors), errors)

    def test_omitted_single_instance_port_applies_the_public_bridge_default(self):
        errors = self.check_bridge("kaspad_address: 127.0.0.1:16110\n")
        self.assertTrue(any(e.startswith("7:") and "stratum_port" in e for e in errors), errors)

    def test_multi_instance_flow_mapping_and_prometheus_binds_are_checked(self):
        errors = self.check_bridge(
            "instances: [{stratum_port: '127.0.0.1:5555', min_share_diff: 1, prom_port: ':2118'}]\n"
        )
        self.assertTrue(any(e.startswith("7:") and "prom_port" in e for e in errors), errors)
        errors = self.check_bridge(
            "instances: [{stratum_port: '0.0.0.0:5555', min_share_diff: 1}]\n"
        )
        self.assertTrue(any(e.startswith("7:") and "stratum_port" in e for e in errors), errors)

    def test_dashboard_and_health_check_effective_binds_are_checked(self):
        for source, label in (
            ("web_dashboard_port: '0.0.0.0:3030'\nstratum_port: '127.0.0.1:5555'\n", "web_dashboard_port"),
            ("health_check_port: '0.0.0.0:8081'\nstratum_port: '127.0.0.1:5555'\n", "health_check_port"),
        ):
            errors = self.check_bridge(source)
            self.assertTrue(any(e.startswith("7:") and label in e for e in errors), errors)

    def test_malformed_yaml_is_rejected_without_network_checks(self):
        errors = self.check_bridge("instances: [\n")
        self.assertTrue(any(e.startswith("7:") and "malformed YAML" in e for e in errors), errors)

    def test_private_single_and_multi_instance_binds_are_accepted(self):
        for source in (
            "stratum_port: '127.0.0.1:5555'\nweb_dashboard_port: '127.0.0.1:3030'\n",
            "instances: [{stratum_port: '10.0.0.5:5555', min_share_diff: 1, prom_port: '127.0.0.1:2118'}]\n",
            "health_check_port: '127.0.0.1:8081'\nstratum_port: '127.0.0.1:5555'\n",
        ):
            self.assertEqual(self.check_bridge(source), [])

"""python3 -m unittest test_check (needs the docker compose command, not a running Docker)"""
import copy
import json
import os
from pathlib import Path
import subprocess
import sys
import unittest

import check

HERE = Path(__file__).resolve().parent
PASSWORD = "0123456789abcdef0123"


def render(**settings):
    env = {**os.environ, "QASPA_SERVICES_SHA": "a" * 40, "QASPA_PG_DIR": "/srv/qaspa/test", "PG_PASSWORD": PASSWORD}
    for name in ("NODE_RPC", "PG_PORT", "API_URL", "SOCKET_URL", "EXPLORER_ORIGIN"):
        env.pop(name, None)
    env.update(settings)
    command = ["docker", "compose", "--env-file", "/dev/null", "-f", str(HERE / "docker-compose.yml"),
               "config", "--format", "json"]
    return json.loads(subprocess.run(command, env=env, check=True, capture_output=True, text=True).stdout)


class CheckTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.rendered = render()

    def errors(self, change=lambda services: None):
        config = copy.deepcopy(self.rendered)
        change(config["services"])
        return check.check(config)

    def refused(self, text, *assignments):
        """Each assignment is (service, section, key, value)."""
        def change(services):
            for service, section, key, value in assignments:
                target = services[service]["build"]["args"] if section == "args" else services[service][section]
                target[key] = value
        errors = self.errors(change)
        self.assertTrue(any(text in error for error in errors), errors)
        self.assertNotIn(PASSWORD, "\n".join(errors))

    def test_the_configuration_of_this_directory_passes(self):
        self.assertEqual(self.errors(), [])

    def test_an_optional_standby_behind_a_tunnel_passes(self):
        def standby(services):
            for name in ("indexer", "socket"):
                services[name]["environment"]["KASPAD_HOST_2"] = "127.0.0.1:26210"
        self.assertEqual(self.errors(standby), [])

    def test_one_setting_moves_every_service_to_another_local_port(self):
        services = render(NODE_RPC="127.0.0.1:16310")["services"]
        self.assertEqual(check.check({"services": services}), [])
        used = [services["api"]["environment"]["KASPAD_RPC_ADDRESS"]]
        used += [services[name]["environment"]["KASPAD_HOST_1"] for name in ("indexer", "socket")]
        self.assertEqual(used, ["127.0.0.1:16310"] * 3)
        self.assertTrue(check.check(render(NODE_RPC="10.0.0.1:16210")))

    def test_database_parameters_cannot_redirect_the_connection(self):
        for service in ("migrate", "indexer", "api"):
            url = self.rendered["services"][service]["environment"]["DATABASE_URL"]
            for extra in ("&host=127.0.0.1&port=5432", "&port=5432", "&dbname=other", "&hostaddr=10.0.0.1", "&%68ost=10.0.0.1",
                          "&service=other", "&options=-csearch_path%3Dother"):
                self.refused("not supported", (service, "environment", "DATABASE_URL", url + extra))

    def test_images_of_different_commits(self):
        for service in ("migrate", "indexer", "api", "socket", "explorer"):
            def other(services):
                services[service]["image"] = services[service]["image"].replace("a" * 40, "b" * 40)
            self.assertTrue(any("different commits" in error for error in self.errors(other)), service)

        def not_the_api(services):
            services["migrate"]["image"] = "other/api:" + "a" * 40
        self.assertIn("migrate and api must use the same image", self.errors(not_the_api))

    def test_mixed_networks(self):
        for service in ("indexer", "api", "socket"):
            self.refused("ADDRESS_PROFILE", (service, "environment", "ADDRESS_PROFILE", "pq-devnet-1"))
            self.refused("EXPECTED_GENESIS_HASH", (service, "environment", "EXPECTED_GENESIS_HASH", "0" * 64))
        self.refused("EXPECTED_NETWORK_NAME", ("socket", "environment", "EXPECTED_NETWORK_NAME", "kaspa-devnet"))
        self.refused("not set (Devnet)", ("socket", "environment", "EXPECTED_NETWORK_NAME", None))
        self.refused("VITE_ADDRESS_PREFIX", ("explorer", "args", "VITE_ADDRESS_PREFIX", "qaspa-dev"))
        self.refused("Devnet port", ("api", "environment", "KASPAD_RPC_ADDRESS", "127.0.0.1:16610"))

    def test_conflicting_or_leftover_databases(self):
        good = self.rendered["services"]["indexer"]["environment"]["DATABASE_URL"]
        pilot = f"postgresql://qaspa:{PASSWORD}@127.0.0.1:5432/qaspa"
        self.refused("indexer: SQL_URI points to 127.0.0.1:5432/qaspa", ("indexer", "environment", "SQL_URI", pilot))
        self.refused("api: DATABASE_URL points to", ("api", "environment", "DATABASE_URL", pilot))
        self.refused("migrate: DATABASE_URL points to",
                     ("migrate", "environment", "DATABASE_URL", good.replace("127.0.0.1", "10.0.0.5")))
        self.refused("can redirect", ("indexer", "environment", "PGHOSTADDR", "10.0.0.5"))
        self.refused("16 letters and digits", ("postgres", "environment", "POSTGRES_PASSWORD", "qaspa"))

    def test_incompatible_transport(self):
        self.refused("uses TLS", ("socket", "environment", "KASPAD_HOST_1", "10.0.0.5:16210"))
        self.refused("different nodes", ("socket", "environment", "KASPAD_HOST_1", "127.0.0.1:26210"))
        self.refused("without a gap", ("indexer", "environment", "KASPAD_HOST_3", "127.0.0.1:26210"))
        self.refused("listed twice", ("indexer", "environment", "KASPAD_HOST_2", "127.0.0.1:16210"))
        self.refused("expected host:port", ("api", "environment", "KASPAD_RPC_ADDRESS", "127.0.0.1"))

    def test_browser_addresses(self):
        site = [(name, "environment", key, "https://explorer.example")
                for name, key in (("api", "CORS_ALLOWED_ORIGINS"), ("socket", "CORS_ORIGINS"))]
        self.refused("the browser blocks it", *site)
        self.refused("is a loopback address", *site)
        self.refused("different Explorer addresses", site[0])
        self.refused("not every site", ("socket", "environment", "CORS_ORIGINS", "*"))
        self.refused("is not an origin", ("api", "environment", "CORS_ALLOWED_ORIGINS", "http://127.0.0.1:3000/"))

    def test_same_origin_browser_addresses(self):
        def proxied(services):
            services["explorer"]["build"]["args"].update(VITE_API_BASE="/api", VITE_SOCKET_URL="/")
        self.assertEqual(self.errors(proxied), [])

        self.refused("not an http(s) address", ("explorer", "args", "VITE_API_BASE", "//other.example/api"))
        self.refused("not an http(s) address", ("explorer", "args", "VITE_SOCKET_URL", "//other.example"))

    def test_public_ports(self):
        self.refused("every interface", ("explorer", "ports", 0, {"published": "3000", "target": 3000}))
        self.refused("HOST must be", ("api", "environment", "HOST", "0.0.0.0"))
        self.refused("must be bound", ("socket", "command", 2, "0.0.0.0:8081"))
        self.refused("must be bound", ("socket", "command", 1, "--threads"))

    def test_the_command_reports_and_exits(self):
        broken = copy.deepcopy(self.rendered)
        broken["services"]["api"]["environment"]["ADDRESS_PROFILE"] = "pq-devnet-1"
        for text, code, expected in ((json.dumps(self.rendered), 0, "OK"), (json.dumps(broken), 1, "FAIL api"), ("", 1, "")):
            result = subprocess.run([sys.executable, HERE / "check.py"], input=text, capture_output=True, text=True)
            self.assertEqual(result.returncode, code)
            self.assertIn(expected, result.stdout)


if __name__ == "__main__":
    unittest.main()

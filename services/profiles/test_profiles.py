"""Every services/profiles/<profile>.env holds its profile's own values, read from their sources, and Compose with that
file hands them to every service: the kaspad flag (kaspad/src/args.rs), the node network name kaspa-<NetworkId> and
the Genesis of testing/fixtures/pq_genesis_reference.py. Without an env file Compose stays on pq-devnet-1.
Standard library only; the Compose cases need `docker compose`."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import unittest

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
REFERENCE = ROOT / "testing/fixtures/pq_genesis_reference.py"
COMPOSE = HERE.parent / "docker-compose.yml"


def read_env(path):
    return dict(line.split("=", 1) for line in path.read_text().splitlines() if line and not line.startswith("#"))


def reference(*args):
    return json.loads(subprocess.check_output([sys.executable, "-B", str(REFERENCE), *args], cwd=ROOT))


def compose(*args, **extra):
    """`docker compose config` with no profile variable inherited from the caller's shell, plus `extra`."""
    env = {k: v for k, v in os.environ.items() if not k.startswith("QASPA_") and k != "EXPECTED_GENESIS_HASH"} | extra
    out = subprocess.run(["docker", "compose", *args, "-f", str(COMPOSE), "--profile", "mining", "config", "--format",
                          "json"], env=env, check=True, capture_output=True, text=True).stdout
    return json.loads(out)["services"]


class ProfileFilesTest(unittest.TestCase):
    def test_each_file_holds_its_profiles_own_values(self):
        networks = {p["profile"]: p["network_id"] for p in reference("--address-vectors")["profiles"]}
        args_rs = (ROOT / "kaspad/src/args.rs").read_text()
        files = sorted(HERE.glob("*.env"))
        self.assertEqual([f.stem for f in files], ["pq-devnet-1", "pq-testnet-1"])
        for path in files:
            with self.subTest(profile=path.stem):
                env, profile = read_env(path), path.stem
                self.assertEqual(set(env), {"QASPA_PROFILE", "QASPA_NODE_FLAG", "QASPA_NETWORK_NAME",
                                            "EXPECTED_GENESIS_HASH"})
                self.assertEqual(env["QASPA_PROFILE"], profile)
                self.assertIn(f'arg!(--"{env["QASPA_NODE_FLAG"][2:]}"', args_rs)
                self.assertEqual(env["QASPA_NETWORK_NAME"], f"kaspa-{networks[profile]}")
                genesis = reference() if profile == "pq-devnet-1" else reference("--profile", profile)
                self.assertEqual((genesis["profile"], env["EXPECTED_GENESIS_HASH"]), (profile, genesis["genesis_hash"]))


@unittest.skipUnless(shutil.which("docker"), "docker compose required")
class ComposeTest(unittest.TestCase):
    def assert_profile(self, services, env):
        self.assertEqual(services["qaspad"]["command"][1], env["QASPA_NODE_FLAG"])
        for name in ("db-filler", "rest-api"):
            self.assertEqual(services[name]["environment"]["ADDRESS_PROFILE"], env["QASPA_PROFILE"], name)
        for name in ("db-filler", "rest-api", "socket-server"):
            self.assertEqual(services[name]["environment"]["EXPECTED_GENESIS_HASH"], env["EXPECTED_GENESIS_HASH"], name)
        self.assertEqual(services["socket-server"]["environment"]["EXPECTED_NETWORK_NAME"], env["QASPA_NETWORK_NAME"])

    def test_an_env_file_selects_its_profile_for_every_service(self):
        for path in sorted(HERE.glob("*.env")):
            with self.subTest(profile=path.stem):
                self.assert_profile(compose("--env-file", str(path)), read_env(path))

    def test_without_an_env_file_compose_stays_on_the_pilot_profile(self):
        genesis = "b" * 64  # without an env file the Genesis stays a required input
        self.assert_profile(compose(EXPECTED_GENESIS_HASH=genesis),
                            {**read_env(HERE / "pq-devnet-1.env"), "EXPECTED_GENESIS_HASH": genesis})


if __name__ == "__main__":
    unittest.main()

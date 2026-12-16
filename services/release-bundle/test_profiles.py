"""release.py PROFILES against its sources: the reference script's profiles (network id, HRP), the kaspad flags
(kaspad/src/args.rs) and Core's coinbase maturity rule; and ops.sh, whose NODE_NETWORK must agree with it."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

import release as profiles  # the chain profiles live in release.py (it must stay self-contained)

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]


class ProfilesMatchTheirSources(unittest.TestCase):
    def test_every_reference_profile_with_its_network_hrp_and_flag(self):
        vectors = json.loads(subprocess.check_output(
            [sys.executable, "-B", "testing/fixtures/pq_genesis_reference.py", "--address-vectors"], cwd=ROOT))
        reference = {p["profile"]: (p["network_id"], p["hrp"]) for p in vectors["profiles"]}
        self.assertEqual({n: (p["network"], p["hrp"]) for n, p in profiles.PROFILES.items()}, reference)
        args = (ROOT / "kaspad/src/args.rs").read_text()
        for name, flag in profiles.NODE_FLAGS.items():
            self.assertIn(f'arg!(--"{flag[2:]}"', args, name)
        self.assertIn(profiles.DEFAULT_PROFILE, profiles.PROFILES)

    def test_coinbase_maturity_follows_cores_rule(self):
        # Core: 1000 DAA on the public profile (is_public: Testnet1), 10 on the local qualification profiles
        params = (ROOT / "consensus/core/src/config/params.rs").read_text()
        self.assertIn("assert_eq!(params.coinbase_maturity(), if profile.is_public() { 1000 } else { 10 });", params)
        self.assertIn("matches!(self, Self::Testnet1)", params)
        public = {"pq-testnet-1"}
        for name, p in profiles.PROFILES.items():
            self.assertEqual(p["coinbase_maturity"], 1000 if name in public else 10, name)


class VerifierStaysSelfContained(unittest.TestCase):
    def test_release_py_runs_isolated_from_another_directory(self):
        """The verifier runs as `python3 -I -B release.py` from the bundle being verified: -I puts no script directory
        on the import path, so release.py may import only the standard library (a sibling module would fail there
        and must not be trusted before the bundle is verified)."""
        r = subprocess.run([sys.executable, "-I", "-B", str(HERE / "release.py"), "--help"], cwd=tempfile.gettempdir(),
                           capture_output=True, text=True)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("--profile", r.stdout)

class OpsNetworkFollowsProfiles(unittest.TestCase):
    def test_node_network_of_each_installed_profile(self):
        home = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, home, ignore_errors=True)
        (home / "bundle").mkdir()
        for name, p in profiles.PROFILES.items():
            (home / "bundle/release-manifest.json").write_text(json.dumps({"profile": {"node_flag": p["node_flag"]}}))
            r = subprocess.run(["bash", "-euo", "pipefail", "-c", f'. "{HERE / "ops.sh"}"; echo "$NODE_NETWORK"'],
                               env={**os.environ, "QASPA_HOME": str(home)}, capture_output=True, text=True)
            self.assertEqual((r.returncode, r.stdout.strip()), (0, p["network"]), (name, r.stderr))


class ConfigureNamesTheBundlesProfile(unittest.TestCase):
    """ops.sh with_bundle_profile, used by the RUNBOOK `configure` step: services.env gets the installed bundle's
    ADDRESS_PROFILE and Genesis; an env text without exactly one of each key is refused with nothing written."""

    def run_helper(self, text, profile="pq-testnet-1", genesis="ab" * 32):
        home = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, home, ignore_errors=True)
        (home / "bundle").mkdir()
        (home / "bundle/release-manifest.json").write_text(json.dumps(
            {"profile": {"name": profile, "genesis_hash": genesis, "node_flag": profiles.NODE_FLAGS[profile]}}))
        return subprocess.run(["bash", "-euo", "pipefail", "-c", f'. "{HERE / "ops.sh"}"; with_bundle_profile'],
                              input=text, env={**os.environ, "QASPA_HOME": str(home)}, capture_output=True, text=True)

    def test_the_example_becomes_the_bundles_profile(self):
        example = (HERE / "services.env.example").read_text()
        r = self.run_helper(example)
        self.assertEqual(r.returncode, 0, r.stderr)
        lines = r.stdout.splitlines()
        self.assertIn("ADDRESS_PROFILE=pq-testnet-1", lines)
        self.assertIn("EXPECTED_GENESIS_HASH=" + "ab" * 32, lines)
        self.assertEqual(len(lines), len(example.splitlines()))  # every other line unchanged
        self.assertEqual([l for l in lines if not l.startswith(("ADDRESS_PROFILE=", "EXPECTED_GENESIS_HASH="))],
                         [l for l in example.splitlines() if not l.startswith(("ADDRESS_PROFILE=", "EXPECTED_GENESIS_HASH="))])

    def test_a_missing_or_repeated_key_writes_nothing(self):
        for text in ("EXPECTED_GENESIS_HASH=x\n", "ADDRESS_PROFILE=a\nADDRESS_PROFILE=b\nEXPECTED_GENESIS_HASH=x\n"):
            r = self.run_helper(text)
            self.assertNotEqual(r.returncode, 0)
            self.assertEqual(r.stdout, "")
            self.assertIn("must appear exactly once", r.stderr)

if __name__ == "__main__":
    unittest.main()

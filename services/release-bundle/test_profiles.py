"""profiles.py against its sources: the reference script's profiles (network id, HRP), the kaspad flags
(kaspad/src/args.rs) and Core's coinbase maturity rule; and ops.sh, whose NODE_NETWORK must agree with it."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

import profiles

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
        self.assertIn(profiles.DEFAULT, profiles.PROFILES)

    def test_coinbase_maturity_follows_cores_rule(self):
        # Core: 1000 DAA on the public profile (is_public: Testnet1), 10 on the local qualification profiles
        params = (ROOT / "consensus/core/src/config/params.rs").read_text()
        self.assertIn("assert_eq!(params.coinbase_maturity(), if profile.is_public() { 1000 } else { 10 });", params)
        self.assertIn("matches!(self, Self::Testnet1)", params)
        public = {"pq-testnet-1"}
        for name, p in profiles.PROFILES.items():
            self.assertEqual(p["coinbase_maturity"], 1000 if name in public else 10, name)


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


if __name__ == "__main__":
    unittest.main()

#!/usr/bin/env python3
"""Negative controls on private package inputs, optionally using real images."""
from copy import deepcopy
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import preflight as p

ANCHOR = p.parse(p.FIXTURE.read_text())


class PrivatePackage(unittest.TestCase):
    def test_duplicate_or_missing_record(self):
        for text in ('{}{}', '{"suite":1,"suite":2}', '[]', ''):
            with self.subTest(text=text), self.assertRaises(ValueError):
                p.parse(text)

    def test_profile_fields(self):
        cases = [
            ("identity", "admission_contract_version", 2), ("identity", "profile_name", "pq-testnet-2"),
            ("identity", "chain_id", "0" * 64), ("identity", "address_hrp", "qaspa-test2"),
            ("identity.genesis", "hash", "0" * 64), ("identity.genesis", "utxo_commitment", "0" * 64),
            ("identity.genesis", "spendable_outputs", 1), ("timing_and_consensus", "skip_proof_of_work", True),
            ("authorization", "suite", 1), ("authorization", "signature_script_bytes", 3739),
            ("state_commitment", "scheme", "muhash3072-blake2b256"), ("state_commitment", "serialized_version", True),
            ("node_storage", "format", "legacy"), ("node_storage", "write_version", 8),
            ("build_features", "debug_assertions", True), ("build_features", "test", True),
        ]
        for section, key, value in cases:
            report = deepcopy(self.report)
            target = report
            for part in section.split("."):
                target = target[part]
            target[key] = value
            with self.subTest(field=key), self.assertRaises(ValueError):
                p.check_report(report, ANCHOR)
        report = deepcopy(self.report)
        del report["identity"]["admission_contract_version"]
        with self.assertRaisesRegex(ValueError, "missing identity.admission_contract_version"):
            p.check_report(report, ANCHOR)

    def test_foreign_or_substituted_payout(self):
        address = ANCHOR["addresses"][0]["address"]
        good = dict(address=address, prefix=ANCHOR["hrp"], profile=p.PROFILE, version="PubKeyMLDSAHash")
        p.check_payout(good, address, ANCHOR)
        for field, bad in [("profile", "pq-testnet-2"), ("prefix", "qaspa-test2"),
                           ("address", ANCHOR["addresses"][1]["address"]), ("version", "PubKey")]:
            with self.subTest(field=field), self.assertRaisesRegex(ValueError, field):
                p.check_payout({**good, field: bad}, address, ANCHOR)

    def test_wrong_configuration(self):
        example = (p.HERE / "kaspad.toml.example").read_text()
        p.check_config(example)
        for wrong in (example.replace("pq-testnet-3", "pq-testnet"), example.replace("127.0.0.1", "0.0.0.0"),
                      example + '"unsaferpc" = true', example + '"yes" = true', example + "reset-db = true"):
            with self.assertRaisesRegex(ValueError, "loopback"):
                p.check_config(wrong)

    def test_stale_directory_is_unchanged(self):
        with tempfile.TemporaryDirectory() as scratch:
            data = Path(scratch).resolve()
            p.check_data(data, ANCHOR)
            marker = data / ANCHOR["directory"] / "datadir" / "pq-profile"
            marker.parent.mkdir(parents=True)
            marker.write_text("payment-version=2\n")
            with self.assertRaisesRegex(ValueError, "stale directory marker"):
                p.check_data(data, ANCHOR)
            self.assertEqual(marker.read_text(), "payment-version=2\n")

    def test_fixture_rejects_foreign_selector(self):
        with self.assertRaisesRegex(ValueError, "selector"):
            p.expected_report(dict(ANCHOR, selector="--pq-testnet"))


def live():
    p.run("./preflight.sh", "--mining")
    sha = p.run("git", "rev-parse", "HEAD")
    image = f"qaspa/{p.PROFILE}-kaspad:{sha}"
    PrivatePackage.report = p.parse(p.run("docker", "run", "--rm", "--network", "none", image,
                                          "/app/kaspad", "--pq-testnet-3", "--print-pq-profile"))
    p.check_report(PrivatePackage.report, ANCHOR)
    tree = p.run("git", "rev-parse", "HEAD^{tree}")
    for wrong_sha, wrong_tree, wrong_digest, reason in [
        ("0" * 40, tree, "", "revision"), (sha, "0" * 40, "", "tree"), (sha, tree, "0" * 64, "differs from program")
    ]:
        with unittest.TestCase().assertRaisesRegex(ValueError, reason):
            p.check_image("kaspad", image, wrong_sha, wrong_tree, wrong_digest)
    for address in ANCHOR["reject"]:
        result = subprocess.run(["docker", "run", "--rm", "--network", "none", "-e", "RUST_LOG=warn",
                                 "-e", f"PAYOUT_ADDRESS={address}", f"qaspa/{p.PROFILE}-miner-agent:{sha}",
                                 "/app/miner-agent", "--check-payout"], capture_output=True, text=True, timeout=30)
        p.require(result.returncode != 0 and "payout address does not decode" in result.stderr, "wrong rejection of payout")
    print("verified image provenance and payout refusals")


if __name__ == "__main__":
    if "--live" in sys.argv:
        sys.argv.remove("--live")
        live()
    else:
        PrivatePackage.report = p.expected_report(ANCHOR)
    unittest.main()

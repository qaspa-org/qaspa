"""Synthetic contract regression only; no mining or funding claims."""
import copy
import hashlib
import json
from pathlib import Path
import tempfile
import unittest

from pq_mining_h3_handoff import PQ_PAYMENT_CONTRACT_VERSION, endpoint, validate, verify_snapshot
from pq_payment_v1 import bech32m, decode_address


class HandoffTest(unittest.TestCase):
    def setUp(self):
        self.address = bech32m(b"\x03" + bytes([7]) * 32)
        self.h2 = {"schema": "qaspa.mining.h2-payout.v1", "network": "pq-devnet-1", "payout_address": self.address,
                   "batch": {"id": 0, "digest": "ab" * 32}, "backup": {"sha256": "cd" * 32},
                   "wallet_handoff": {"source_commit": "ef" * 20}}
        self.genesis = {"profile": "pq-devnet-1", "chain_id": "01" * 32, "genesis_hash": "02" * 32}
        self.receipt = {"schema": "qaspa.mining.h3-node.v1", "network": "pq-devnet-1",
                        "chain_id": self.genesis["chain_id"], "genesis_hash": self.genesis["genesis_hash"],
                        "node_data_directory": "node-data", "node_rpc_endpoint_at_capture": "127.0.0.1:1",
                        "wallet": {"payout_address": self.address, "batch_id": 0, "batch_digest": "ab" * 32,
                                   "backup_sha256": "cd" * 32, "wallet_source_commit": "ef" * 20},
                        "reward": {"source_block_hash": "03" * 32, "coinbase_producing_block_hash": "04" * 32,
                                   "accepting_block_hash": "05" * 32, "transaction_id": "06" * 32, "script_hex": "07" * 32,
                                   "output_index": 0, "is_coinbase": True, "script_version": 1, "amount_sompi": "4400000000",
                                   "entry_daa_score": "2", "containing_header_daa_score": "1", "initial_virtual_daa_score": "2",
                                   "accepting_virtual_daa_score": "3", "coinbase_maturity_daa_blocks": "10", "maturity_daa_score": "12"}}

    def convert(self, receipt):
        return validate(receipt, self.h2, self.genesis, "12" * 20)

    def test_exact_wallet_fields_no_stale_endpoint(self):
        out = self.convert(self.receipt)
        self.assertEqual(out["identity"], {"chain_id": "01" * 32, "genesis": "02" * 32})
        self.assertEqual(out["reward"], {"outpoint": "06" * 32 + ":0", "amount": 4400000000, "block_daa_score": 2})
        self.assertEqual(out["maturity"], {"coinbase_maturity_daa": 10})
        self.assertEqual(out["payout_address"], self.address)
        self.assertNotIn("node", out)

    def test_reject_mutated_receipt(self):
        for path, value in [("chain_id", "00" * 32), ("wallet.payout_address", "different"),
                            ("wallet.batch_digest", "00" * 32), ("wallet.backup_sha256", "00" * 32),
                            ("wallet.wallet_source_commit", "00" * 20), ("reward.is_coinbase", False),
                            ("reward.output_index", True), ("reward.amount_sompi", "0"),
                            ("reward.script_hex", "08" * 32),
                            ("reward.amount_sompi", str(2**64)), ("reward.entry_daa_score", "1"),
                            ("reward.maturity_daa_score", "11"), ("reward.coinbase_maturity_daa_blocks", "9"),
                            ("reward.accepting_block_hash", "04" * 32), ("node_data_directory", "../outside")]:
            with self.subTest(path=path, value=value):
                receipt = copy.deepcopy(self.receipt)
                parent = receipt
                *parts, key = path.split(".")
                for part in parts:
                    parent = parent[part]
                parent[key] = value
                with self.assertRaises(ValueError):
                    self.convert(receipt)

    def test_real_pinned_h2_address_with_synthetic_reward(self):
        h2 = json.loads(Path(__file__).with_name("pq_mining_h2_payout.json").read_bytes())
        receipt = copy.deepcopy(self.receipt)
        receipt["wallet"] = {"payout_address": h2["payout_address"], "batch_id": h2["batch"]["id"],
                             "batch_digest": h2["batch"]["digest"], "backup_sha256": h2["backup"]["sha256"],
                             "wallet_source_commit": h2["wallet_handoff"]["source_commit"]}
        receipt["reward"]["script_hex"] = decode_address(h2["payout_address"]).hex()
        self.assertEqual(validate(receipt, h2, self.genesis, "12" * 20)["payout_address"], h2["payout_address"])
        receipt["reward"]["script_hex"] = "08" * 32
        with self.assertRaisesRegex(ValueError, "reward script does not match H2 payout"):
            validate(receipt, h2, self.genesis, "12" * 20)

    def snapshot(self, root, payment_version=PQ_PAYMENT_CONTRACT_VERSION):
        h3 = Path(root)
        data = json.dumps(self.receipt).encode()
        (h3 / "h3-receipt.json").write_bytes(data)
        datadir = h3 / "node-data" / ("qaspa-" + self.receipt["network"]) / "datadir"
        (datadir / "consensus").mkdir(parents=True)
        marker = f"chain-id={self.receipt['chain_id']}\ngenesis-hash={self.receipt['genesis_hash']}\npayment-version={payment_version}\n"
        if self.receipt["network"] == "pq-testnet-3":
            marker += "state-commitment=quhash-v1\ndb-version=6\n"
        (datadir / "pq-profile").write_text(marker)
        (datadir / "consensus" / "000001.sst").write_bytes(b"rows")
        files = sorted(p for p in (h3 / "node-data").rglob("*") if p.is_file())
        (h3 / "node-data.sha256").write_text("".join(
            f"{hashlib.sha256(p.read_bytes()).hexdigest()}  {p.relative_to(h3).as_posix()}\n" for p in files))
        (h3 / "receipt.sha256").write_text(f"{hashlib.sha256(data).hexdigest()}  h3-receipt.json\n")
        return h3, data, datadir

    def test_snapshot_binds_manifests_and_profile_marker(self):
        with tempfile.TemporaryDirectory() as root:
            h3, data, _ = self.snapshot(root)
            verify_snapshot(h3, data, self.receipt)
        tampering = {
            "changed file": lambda h3, d: (d / "consensus" / "000001.sst").write_bytes(b"other"),
            "missing file": lambda h3, d: (d / "consensus" / "000001.sst").unlink(),
            "extra file": lambda h3, d: (d / "consensus" / "000002.sst").write_bytes(b"x"),
            "receipt": lambda h3, d: (h3 / "receipt.sha256").write_text("00" * 32 + "  h3-receipt.json\n"),
            "empty manifest": lambda h3, d: (h3 / "node-data.sha256").write_text(""),
        }
        for name, tamper in tampering.items():
            with self.subTest(name), tempfile.TemporaryDirectory() as root:
                h3, data, datadir = self.snapshot(root)
                tamper(h3, datadir)
                with self.assertRaises(ValueError):
                    verify_snapshot(h3, data, self.receipt)
        with tempfile.TemporaryDirectory() as root:
            h3, data, _ = self.snapshot(root)
            other = copy.deepcopy(self.receipt)
            other["genesis_hash"] = "09" * 32
            with self.assertRaisesRegex(ValueError, "profile marker"):
                verify_snapshot(h3, data, other)

    def test_qualification_pins_source_identity_maturity_and_marker(self):
        self.genesis = json.loads(Path(__file__).with_name("pq_testnet3.json").read_bytes())
        self.receipt.update(network="pq-testnet-3", chain_id=self.genesis["chain_id"],
                            genesis_hash=self.genesis["genesis_hash"], admission_version=3, suite=2)
        self.receipt["reward"].update(coinbase_maturity_daa_blocks="1000", maturity_daa_score="1002")
        self.h2.update(network="pq-testnet-3", suite=2, payout_address=self.genesis["addresses"][1]["address"])
        self.h2["batch"]["keys"] = {"receive": 4, "change": 4, "payout": 1}
        self.h2["backup"]["bytes"] = 900
        self.h2["wallet_handoff"].update(source_commit="12" * 20, transcript_sha256="99" * 32, cli_sha256="88" * 32)
        self.receipt["wallet"].update(payout_address=self.h2["payout_address"], wallet_source_commit="12" * 20)
        self.assertEqual(self.convert(self.receipt)["maturity"]["coinbase_maturity_daa"], 1000)
        self.test_reject_mutated_receipt()
        for field, wrong in (("network", "pq-devnet-1"), ("genesis_hash", "03" * 32), ("admission_version", 2), ("suite", 1)):
            with self.subTest(field=field), self.assertRaises(ValueError):
                self.convert(dict(self.receipt, **{field: wrong}))
        with self.assertRaisesRegex(ValueError, "H2 source"):
            validate(self.receipt, self.h2, self.genesis, "55" * 20)
        with self.assertRaisesRegex(ValueError, "public H2"):
            self.h2["backup"]["password"] = "must not be shared"
            self.convert(self.receipt)
        for version in (2, 3):
            with tempfile.TemporaryDirectory() as root:
                h3, data, datadir = self.snapshot(root, payment_version=version)
                if version == 2:
                    with self.assertRaisesRegex(ValueError, "profile marker"):
                        verify_snapshot(h3, data, self.receipt)
                else:
                    verify_snapshot(h3, data, self.receipt)
                    (datadir / "extra").symlink_to(datadir / "pq-profile")
                    with self.assertRaisesRegex(ValueError, "files differ"):
                        verify_snapshot(h3, data, self.receipt)

    def test_endpoints_require_explicit_ports(self):
        self.assertEqual(endpoint("127.0.0.1:16110", False), "127.0.0.1:16110")
        self.assertEqual(endpoint("ws://[::1]:17110", True), "ws://[::1]:17110")
        for value, websocket in [("localhost", False), ("ws://localhost", True), ("http://localhost:1", True),
                                 ("ws://user@localhost:1", True), ("localhost:0", False), ("localhost:1/path", False)]:
            with self.subTest(value=value), self.assertRaises(ValueError):
                endpoint(value, websocket)

    def test_old_admission_snapshot_is_rejected_without_modification(self):
        with tempfile.TemporaryDirectory() as root:
            h3, data, datadir = self.snapshot(root, payment_version=1)
            # Hashes are valid: rejection must come from the old admission
            # marker, not from accidental corruption of the artifact.
            before = {p: p.read_bytes() for p in h3.rglob("*") if p.is_file()}
            with self.assertRaisesRegex(ValueError, "current admission contract"):
                verify_snapshot(h3, data, self.receipt)
            self.assertEqual({p: p.read_bytes() for p in h3.rglob("*") if p.is_file()}, before)
            self.assertIn(b"payment-version=1\n", (datadir / "pq-profile").read_bytes())


if __name__ == "__main__":
    unittest.main()

"""Offline synthetic binding checks only. No node, H4, H5, wallet or launch evidence."""
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from verify_qualification import CORPUS, PROFILE, compiled, digest, load, verify_h4, verify_integrated


class QualificationTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.sha = "ab" * 20
        a = self.anchor = load(PROFILE)
        self.report = {
            "schema": "qaspa.pq-effective-profile.v1",
            "identity": {"chain_id": a["chain_id"], "genesis": {"hash": a["genesis_hash"], "spendable_outputs": 0},
                         "profile_name": a["profile"], "network_id": a["network_id"], "address_hrp": a["hrp"],
                         "p2p_network_name": a["network_name"], "admission_contract_version": 3,
                         "release_class": "local-qualification"},
            "authorization": {"suite": 2, "signature_script_bytes": 7226},
            "timing_and_consensus": {"coinbase_maturity_daa_score": "1000", "skip_proof_of_work": False},
            "state_commitment": {"scheme": "quhash-v1"},
            "node_storage": {"format": "quhash-v1", "write_version": 6, "data_directory_name": a["directory"]},
            "build_features": dict(devnet_prealloc=False, heap=False, semaphore_trace=False, debug_assertions=False),
        }

    def test_report(self):
        with patch("verify_qualification.subprocess.check_output") as command:
            command.return_value = json.dumps(self.report)
            self.assertEqual(compiled("kaspad", self.anchor), self.report)
            for field, key, bad in (("authorization", "suite", 1), ("authorization", "signature_script_bytes", 3739),
                                    ("identity", "admission_contract_version", 2), ("node_storage", "write_version", 5),
                                    ("timing_and_consensus", "skip_proof_of_work", True)):
                altered = json.loads(json.dumps(self.report))
                altered[field][key] = bad
                command.return_value = json.dumps(altered)
                with self.subTest(key=key), self.assertRaises(ValueError):
                    compiled("kaspad", self.anchor)

    def test_closed_handoff(self):
        root, sha, a = self.root, self.sha, self.anchor
        marker = root / "appdir" / a["directory"] / "datadir/pq-profile"
        marker.parent.mkdir(parents=True)
        marker.write_text(f"chain-id={a['chain_id']}\ngenesis-hash={a['genesis_hash']}\n"
                          "payment-version=3\nstate-commitment=quhash-v1\ndb-version=6\n")
        binary = root / "kaspad"
        binary.write_bytes(b"not an executable")
        original = root / "h3-receipt.original.json"
        wallet = {"wallet_source_commit": sha, "payout_address": a["addresses"][0]["address"]}
        original.write_text(json.dumps({
            "schema": "qaspa.mining.h3-node.v1", "network": a["profile"], "admission_version": 3, "suite": 2,
            "chain_id": a["chain_id"], "genesis_hash": a["genesis_hash"], "wallet": wallet,
            "reward": {"transaction_id": "ab" * 32, "entry_daa_score": "55", "coinbase_maturity_daa_blocks": "1000"}}))
        source = {"mining_commit": sha, "mining_run_id": 5, "h2": wallet, "h3_receipt_sha256": digest(original)}
        outpoint = "ab" * 32 + ":0"
        tx = {"txid": "01" * 32, "full_hash": "02" * 32, "witness_sha256": "03" * 32, "inputs": [outpoint]}
        h4 = {"label": "H4", "wallet_commit": sha, "pay_with_change": {"txid": tx["txid"]},
              "spend_recovered": {"to": "bob"}, "reward": {"outpoint": outpoint, "premature_spend": "refused"},
              "maturity_boundary": {"refused_at": 1054, "submitted_at": 1055, "original": tx},
              "h3_receipt": {"source": source, "payout_address": wallet["payout_address"],
                             "identity": {"genesis": a["genesis_hash"], "chain_id": a["chain_id"]},
                             "maturity": {"coinbase_maturity_daa": 1000},
                             "reward": {"outpoint": outpoint, "block_daa_score": 55}}}
        lost = dict(tx, to="bob", submission_held_before_node=True, second_payment_refused=True,
                    resumed_same_bytes=True, node_mempool_witnesses_match=True, accepted=True)
        receipt, supplement = root / "h4-receipt.json", root / "h4-supplement-receipt.json"

        def seal():
            receipt.write_text(json.dumps(h4))
            supplement.write_text(json.dumps({"label": "H4-SUPPLEMENT", "source": source, "wallet_commit": sha,
                                              "h4_receipt_sha256": digest(receipt), "lost_acknowledgement": lost}))
            files = [receipt, original, binary, marker, supplement]
            (root / "h4-artifact.sha256").write_text("".join(f"{digest(p)}  {p.relative_to(root)}\n" for p in files))

        seal()
        self.assertEqual(verify_h4(root, sha, self.report, binary)["mining_run_id"], 5)
        for obj, key, value in ((h4, "label", "H4-REPLAY"), (source, "mining_commit", "00" * 20),
                                (lost, "accepted", False), (h4["maturity_boundary"], "submitted_at", 1056)):
            with self.subTest(key=key), self.assertRaises(ValueError):
                saved, obj[key] = obj[key], value
                seal()
                obj[key] = saved
                verify_h4(root, sha, self.report, binary)
        marker.write_text(marker.read_text().replace("payment-version=3", "payment-version=2"))
        seal()
        with self.assertRaisesRegex(ValueError, "marker"):
            verify_h4(root, sha, self.report, binary)
        supplement.unlink()
        with self.assertRaisesRegex(ValueError, "supplement"):
            verify_h4(root, sha, self.report, binary)

    def test_integrated_rpc_network_is_distinct_from_p2p_identity(self):
        root, a = self.root, self.anchor
        p = {"source_sha": self.sha, "wallet_source_sha": self.sha, "profile": "pq-testnet-3 (--pq-testnet-3 ...)",
             "chain_id": a["chain_id"], "expected_genesis": a["genesis_hash"], "admission_version": 3,
             "coinbase_maturity_daa": 1000, "profile_vector_sha256": digest(PROFILE), "payment_vector_sha256": digest(CORPUS),
             "binaries": {"kaspad": {"sha256": "aa"}}, "indexer_writer": {"rust": {"sha256": "bb"}}}
        (root / "provenance.json").write_text(json.dumps(p))
        nodes = {key: {"network": "kaspa-testnet-3", "p2p_id": key} for key in "ABC"}
        for stage in ("initial", "final"):
            (root / f"nodes-{stage}.json").write_text(json.dumps(nodes))
        (root / "plan.jsonl").write_text("".join(json.dumps({"name": key, "txid": key}) + "\n"
                                                  for key in ("p1", "p2", "pr", "p3")))
        binaries = {"kaspad": "aa", "indexer": "bb"}
        verify_integrated(root, self.sha, a, binaries)
        with self.assertRaisesRegex(ValueError, "binaries"):
            verify_integrated(root, self.sha, a, {**binaries, "indexer": "cc"})
        nodes["A"]["network"] = a["network_name"]
        (root / "nodes-final.json").write_text(json.dumps(nodes))
        with self.assertRaisesRegex(ValueError, "node identities"):
            verify_integrated(root, self.sha, a, binaries)

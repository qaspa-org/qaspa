"""Offline contract checks. These use public test vectors only and do not count as an H5 run."""
import json
import unittest
from unittest.mock import patch

from tests.live_profile import FIXTURES, expected_profile
from tests.oracle import Oracle


class LiveProfileTest(unittest.TestCase):
    def test_unknown_live_selection_refuses(self):
        with patch.dict("os.environ", LIVE_PROFILE="pq-testnet-4"):
            with self.assertRaises(ValueError):
                expected_profile()

    def test_oracle_requires_the_selected_witness_and_exact_projections(self):
        for name, file in (("pq-devnet-1", "pq_payment_v1.json"), ("pq-testnet-3", "pq_payment_87.json")):
            with self.subTest(name=name), patch.dict("os.environ", LIVE_PROFILE=name):
                profile = expected_profile()
                vector = json.loads((FIXTURES / file).read_text())
                self.assertEqual(profile["chain_id"], vector["chain_id_hex"])
                case = vector["cases"][0]
                txid = case["expected"]["transaction_id_hex"]
                full_hash = case["expected"]["full_hash_hex"]
                tx = case["transaction"]
                signatures = [i["witness_hex"] for i in tx["inputs"]]
                length = profile["witness_bytes"]
                oracle = Oracle(profile["genesis_hash"])
                oracle.txs[txid] = {"verboseData": {"hash": full_hash}, "payload": tx["payload_hex"],
                                    "inputs": [{"signatureScript": s} for s in signatures]}
                oracle.accepted[txid] = "block"
                sql = {"accepted": {txid: "block"}, "hashes": {txid: full_hash}, "payloads": {txid: tx["payload_hex"]},
                       "witnesses": {txid: {i: bytes.fromhex(s) for i, s in enumerate(signatures)}}}
                rest = {"transaction_id": txid, "hash": full_hash, "accepting_block_hash": "block",
                        "payload_available": True, "payload": tx["payload_hex"], "outputs": [],
                        "inputs": [{"signature_script": s} for s in signatures]}
                evidence = oracle.verify_transaction(txid, sql, rest, length)
                self.assertEqual(evidence["witness_lengths"], [length] * len(signatures))
                for changed in ({"hash": txid}, {"payload_available": False}, {"inputs": []},
                                {"accepting_block_hash": None}):
                    with self.assertRaises(AssertionError):
                        oracle.verify_transaction(txid, sql, {**rest, **changed}, length)
                with self.assertRaises(AssertionError):
                    oracle.verify_transaction(txid, sql, rest, length - 1)
                sql["witnesses"][txid][0] = b""
                with self.assertRaises(AssertionError):
                    oracle.verify_transaction(txid, sql, rest, length)

"""Cross-check the independent observer with the frozen signed 87 transaction."""
import json
from pathlib import Path
import runpy
import sys
import unittest
from unittest.mock import patch

E2E = Path(__file__).resolve().parents[1]
with patch.object(sys, "path", sys.path.copy()):
    verify = runpy.run_path(str(E2E / "h4_payment.py"))["verify_payment"]


class PaymentTest(unittest.TestCase):
    def test_input_output_resource_and_hash_binding(self):
        fixture = json.loads((E2E.parents[1] / "testing/fixtures/pq_payment_87.json").read_bytes())
        case, = (row for row in fixture["cases"] if row["name"] == "inputs_1_outputs_2")
        tx, expected = case["transaction"], case["expected"]
        inp, = tx["inputs"]
        txid, full_hash = expected["transaction_id_hex"], expected["full_hash_hex"]
        payment = {
            "verboseData": {"transactionId": txid, "hash": full_hash, "computeMass": expected["compute_mass"]},
            "inputs": [{"previousOutpoint": {"transactionId": inp["transaction_id_hex"], "index": inp["index"]},
                        "sigOpCount": inp["sig_op_count"], "sequence": inp["sequence"], "signatureScript": inp["witness_hex"]}],
            "outputs": [{"amount": row["value"], "scriptPublicKey": {"version": 1, "scriptPublicKey": row["script_hex"]}}
                        for row in tx["outputs"]],
            "mass": tx["mass_commitment"], "subnetworkId": tx["subnetwork_hex"],
        }
        entry = {"transaction": payment, "fee": expected["fee"]}
        args = (txid, full_hash, case["signing"][0]["witness_sha256"], inp["transaction_id_hex"] + ":1",
                int(case["prevouts"][0]["amount"]), fixture["keys"][5]["address"], int(tx["outputs"][0]["value"]))
        receipt = verify(entry, *args)
        self.assertEqual(receipt["transient_mass"], int(expected["transient_mass"]))
        self.assertEqual(len(bytes.fromhex(receipt["full_hash_preimage_hex"])), int(expected["full_hash_preimage_size"]))
        for obj, field, value in [(entry, "fee", "1"), (payment, "mass", "1"),
                                  (payment["inputs"][0], "sequence", "0"),
                                  (payment["verboseData"], "computeMass", "42"),
                                  (payment["outputs"][0]["scriptPublicKey"], "scriptPublicKey", "00" * 32)]:
            with self.subTest(field=field):
                original, obj[field] = obj[field], value
                with self.assertRaises(AssertionError):
                    verify(entry, *args)
                obj[field] = original

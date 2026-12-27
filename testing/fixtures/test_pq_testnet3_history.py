"""Offline operator guard tests. Synthetic files only, no recovery process, keys or qualification claims."""
import json
from pathlib import Path
import tempfile
import types
import unittest

from pq_testnet3_receipt import InvalidEvidence

SCRIPT = Path(__file__).with_name("pq_testnet3_history.sh")
driver = types.ModuleType("history_driver")
source = SCRIPT.read_text().split("<<'PY'\n", 1)[1].rsplit("\nPY\n", 1)[0]
exec(compile(source, str(SCRIPT), "exec"), driver.__dict__)


class HistoryRunner(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        v = self.anchor = driver.load(SCRIPT.with_name("pq_testnet3.json"))
        self.profile = {
            "schema": "qaspa.pq-effective-profile.v1",
            "identity": {"profile_name": v["profile"], "network_id": v["network_id"], "chain_id": v["chain_id"],
                         "p2p_network_name": v["network_name"], "address_hrp": v["hrp"], "dns_seeders": [],
                         "release_class": "local-qualification", "admission_contract_version": 3,
                         "genesis": {"hash": v["genesis_hash"], "bits": v["bits"], "nonce": "0", "daa_score": "0",
                                     "version": 0, "spendable_outputs": 0, "timestamp_ms": str(v["timestamp_ms"]),
                                     "hash_merkle_root": v["hash_merkle_root"], "utxo_commitment": v["utxo_commitment"],
                                     "coinbase_payload_hex": v["coinbase_payload_hex"]}},
            "timing_and_consensus": {"coinbase_maturity_daa_score": "1000", "target_time_per_block_ms": 100,
                                     "pruning_depth_blue_score": "1080000", "finality_depth_blue_score": "432000",
                                     "skip_proof_of_work": False, "effective_bps_at_genesis": 10},
            "resource_rules": {"mass_per_tx_byte": 1, "mass_per_script_public_key_byte": 2, "mass_per_sig_op": 800,
                               "transient_byte_to_mass_factor": 4, "storage_mass_parameter": str(10**12)},
            "authorization": {"suite": 2, "signature_script_bytes": 7226, "signing_context_utf8": "Qaspa/PQPayment/v1",
                              "output_commitment_bytes": 32, "block_version": 1, "script_version": 1,
                              "ordinary_transaction_version": 0, "max_payment_inputs": 6, "max_payment_outputs": 2},
            "state_commitment": {"scheme": "quhash-v1", "serialized_version": 1, "digest_bytes": 48, "root_bytes": 32},
        }

    def test_exact_prefix_result(self):
        log = self.root / "recovery.log"
        case = "pq_recovery_tests::pq_quhash_recovery_prefix_calibration"
        text = (f"running 1 test\ntest {case} ... PQ_EFFECTIVE_PROFILE {json.dumps(self.profile)}\n"
                "PQ_QUHASH_RECOVERY_CALIBRATION blocks=10000 elapsed_ms=900000 scope=valid_prefix_only profile=pq-testnet-3\n"
                "ok\ntest result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 99 filtered out; finished in 900.00s\n")

        def check(data):
            log.write_text(data)
            return driver.qualify("prefix", self.root, None, set(), 0, {}, self.anchor, {})

        self.assertEqual(check(text), {"scope": "valid_prefix_only", "blocks": 10000})
        for bad in (text + text, text.replace(case, "wrong"), text.replace("1 passed", "0 passed"),
                    text.replace("0 ignored", "1 ignored"), text.replace("1080000", "100")):
            with self.assertRaises(InvalidEvidence):
                check(bad)

    def test_external_anchor_and_wallet_fence(self):
        backup = self.root / "wallet/offline/covering.wallet"
        backup.parent.parent.mkdir(mode=0o700)
        backup.parent.mkdir(mode=0o700)
        backup.write_bytes(b"synthetic")
        pins = dict(source="a" * 40, source_tree="b" * 40, cli_sha256="c" * 64,
                    wallet_driver_sha256="d" * 64, cli_session_sha256="e" * 64)
        inputs = dict(pins, test_binary_sha256="f" * 64, schema="qaspa.private-history.v1", blocks=driver.HEIGHT,
                      segment=driver.SEGMENT, effective_profile=self.profile)
        prepared = dict(pins, initial_backup_sha256=driver.digest(backup), original_home_removed_before_reward=True,
                        initial_key_count=5, profile=driver.PROFILE, wallet_format={})
        manifest = self.root / "manifest.json"
        driver.save(manifest, dict(inputs=inputs, prepared=prepared))
        segment = self.root / "0000002000.blocks"
        segment.write_bytes(driver.digest(manifest).encode() + b"synthetic segment")
        tip = driver.digest(segment)
        self.assertEqual(driver.resume_height(self.root, tip, pins, self.anchor, {}), 2000)
        with self.assertRaisesRegex(InvalidEvidence, "external checkpoint"):
            driver.resume_height(self.root, driver.digest(manifest), pins, self.anchor, {})
        with self.assertRaisesRegex(InvalidEvidence, "different history"):
            driver.resume_height(self.root, tip, dict(pins, source="0" * 40), self.anchor, {})
        segment.write_bytes(b"0" * 64 + b"synthetic segment")
        with self.assertRaisesRegex(InvalidEvidence, "broken segment"):
            driver.resume_height(self.root, driver.digest(segment), pins, self.anchor, {})
        (self.root / "wallet-attempt.json").write_text("{}")
        with self.assertRaisesRegex(InvalidEvidence, "wallet intent"):
            driver.resumable(self.root)

    def test_accepted_change_is_the_second_input(self):
        addr = lambda value: "qaspa-qual31" + value * 59
        attempt = self.root / "attempt-fixture"
        attempt.mkdir()
        prepared = dict(payout=addr("a"))
        manifest = dict(prepared=prepared, recipient=addr("b"))
        reward = dict(address=prepared["payout"], outpoint="a" * 64 + ":0", amount=4_400_000_000,
                      credited_after_covering_backup=True, block_daa_score="2")
        driver.save(self.root / "wallet-attempt.json", dict(attempt=attempt.name, reward=reward["outpoint"], history_sha256="tip"))
        first = dict(txid="b" * 64, id="first", state="submitted", inputs=[reward["outpoint"]],
                     amount=300_000_000, change=4_099_999_999, fee=1, change_address=addr("c"),
                     recipient=manifest["recipient"], full_hash="c" * 64, witness_sha256="d" * 64)
        second = dict(first, txid="d" * 64, id="next", inputs=[first["txid"] + ":1"], recipient=addr("d"),
                      change=3_799_999_998, change_address=addr("e"))
        driver.save(attempt / "respend.json", dict(operation=second))
        wallet = dict(prepared=prepared, operation=first, restored_into_fresh_home=True, old_key_retained_retired=True,
                      accepted=True, journal_reopened_after_submission=True, node_full_hash_matches=True,
                      node_witness_sha256_matches=True, discovered_outpoint=reward["outpoint"],
                      discovered_reward_daa="2", discovered_amount=reward["amount"])
        spend = dict(transaction_id=first["txid"], full_hash=first["full_hash"], source_peer_relay_verified=True,
                     source_and_receiver_effects_verified=True, selected_sink="e" * 64, containing_block="f" * 64,
                     recipient=dict(amount=first["amount"], outpoint=first["txid"] + ":0", address=first["recipient"]),
                     change=dict(amount=first["change"], outpoint=first["txid"] + ":1", address=first["change_address"]))
        respend = dict(operation=second, selected_sink="1" * 64, containing_block="2" * 64, reopened_journal_accepted=True)
        receipt = dict(wallet=wallet, reward=reward, accepted_spend=spend, accepted_change_spend=respend)
        driver.joined(receipt, manifest, "tip", attempt)
        for obj, field, wrong in [(second, "inputs", [first["txid"] + ":0"]), (second, "change", 99),
                                  (wallet, "node_witness_sha256_matches", False), (respend, "reopened_journal_accepted", False)]:
            previous, obj[field] = obj[field], wrong
            with self.assertRaises(InvalidEvidence):
                driver.joined(receipt, manifest, "tip", attempt)
            obj[field] = previous

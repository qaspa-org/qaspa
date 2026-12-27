#!/usr/bin/env python3
"""Unfunded, private Testnet3 identity. Compute without reading Rust sources."""

import argparse
import hashlib
import json
from pathlib import Path
import struct

if not __debug__:
    raise SystemExit("run without -O")


def digest(domain, data):
    return hashlib.blake2b(data, digest_size=32, key=domain).digest()


def reference():
    chain_input = b"Qaspa/pq-testnet-3/2026-12-26"
    chain = hashlib.sha256(chain_input).digest()
    label = b"Qaspa/PQTestnet/3\0"
    timestamp, bits = 1798243200000, 0x1e1bf647
    root = bytes.fromhex("0501b8c515611cd123ba16b25872250c2c5d7259b64f7fbd4c669fffce5ed133")
    payload = bytes(16) + struct.pack("<HB", 1, 32) + bytes(32) + label + chain
    assert len(payload) == 101 and payload[69:] == chain
    transaction = struct.pack("<HQQQ", 0, 0, 0, 0) + b"\x01" + bytes(19) + struct.pack("<QQ", 0, len(payload)) + payload
    assert len(transaction) == 163
    merkle = digest(b"TransactionHash", transaction)
    txid = digest(b"TransactionID", transaction)
    assert txid != merkle
    header = (struct.pack("<HQ", 0, 0) + merkle + bytes(32) + root +
              struct.pack("<QIQQQQ", timestamp, bits, 0, 0, 0, 0) + bytes(32))
    assert len(header) == 182 and header[74:106] == root
    genesis = digest(b"BlockHash", header)
    assert genesis != digest(b"BlockHash", header[:10] + txid + header[42:])
    assert chain != hashlib.sha256(chain_input + b"\n").digest()
    return {
        "profile": "pq-testnet-3", "network_id": "testnet-3", "selector": "--pq-testnet-3",
        "directory": "qaspa-pq-testnet-3", "hrp": "qaspa-qual3", "prefix_discriminant": 10,
        "chain_id_preimage": chain_input.decode("ascii"), "chain_id": chain.hex(),
        "coinbase_payload_hex": payload.hex(), "coinbase_transaction_id": txid.hex(),
        "coinbase_hash_preimage_hex": transaction.hex(), "hash_merkle_root": merkle.hex(),
        "timestamp_ms": timestamp, "bits": bits, "utxo_commitment": root.hex(),
        "header_hash_preimage_hex": header.hex(), "genesis_hash": genesis.hex(),
        "admission_version": 3, "suite_byte": 2,
        "network_name": f"qaspa-pq-v3-{chain.hex()}-{genesis.hex()}",
    }


def vectors():
    result = reference()
    # Reuse only the historical independent Bech32m reference, after computing the anchor.
    from pq_genesis_reference import address
    hrp = result["hrp"]
    result["addresses"] = [{"commitment_hex": (bytes([n]) * 32).hex(), "address": address(hrp, bytes([n]) * 32)}
                           for n in (0, 7, 255)]
    commitment = bytes([7]) * 32
    good = address(hrp, commitment)
    result["reject"] = [address(hrp, commitment, version=2), address(hrp, commitment, checksum=1),
                        address(hrp, commitment, nonzero_padding=True), "Q" + good[1:], good + "q",
                        address("qaspa-test3", commitment), address("qaspa-qual4", commitment)]
    return result


def compare_report(path, expected):
    """Check one actual --pq-testnet-3 --print-pq-profile stdout capture."""
    report = json.loads(path.read_bytes())
    checks = {
        "schema": "qaspa.pq-effective-profile.v1",
        "identity": {
            "profile_name": expected["profile"], "network_id": expected["network_id"],
            "release_class": "local-qualification", "chain_id": expected["chain_id"],
            "address_hrp": expected["hrp"], "p2p_network_name": expected["network_name"],
            "admission_contract_version": 3, "dns_seeders": [],
            "default_p2p_port": 26413, "default_rpc_port": 26213,
            "default_borsh_rpc_port": 27213, "default_json_rpc_port": 28213,
            "genesis": {
                "hash": expected["genesis_hash"], "version": 0, "hash_merkle_root": expected["hash_merkle_root"],
                "utxo_commitment": expected["utxo_commitment"], "timestamp_ms": str(expected["timestamp_ms"]),
                "bits": expected["bits"], "nonce": "0", "daa_score": "0",
                "coinbase_payload_hex": expected["coinbase_payload_hex"], "spendable_outputs": 0,
            },
        },
        "timing_and_consensus": {
            "target_time_per_block_ms": 100, "effective_bps_at_genesis": 10, "skip_proof_of_work": False,
            "coinbase_maturity_daa_score": "1000", "ghostdag_k": 124, "mergeset_size_limit": 248,
            "pruning_depth_blue_score": "1080000", "finality_depth_blue_score": "432000",
            "difficulty_sample_rate_blocks": 40, "minimum_difficulty_window_samples": 150,
        },
        "resource_rules": {
            "max_block_mass": 2000000, "max_signature_script_bytes": 10000, "mass_per_sig_op": 800,
            "transient_byte_to_mass_factor": 4, "mass_per_script_public_key_byte": 2,
        },
        "monetary_inputs": {"deflationary_phase_daa_score": "0", "pre_deflationary_phase_base_subsidy_atoms": "50000000000"},
        "authorization": {
            "block_version": 1, "ordinary_transaction_version": 0, "script_version": 1,
            "suite": 2, "signature_script_bytes": 7226, "output_commitment_bytes": 32,
            "signing_context_utf8": "Qaspa/PQPayment/v1", "max_payment_inputs": 6, "max_payment_outputs": 2,
        },
        "state_commitment": {
            "scheme": "quhash-v1", "serialized_version": 1, "root_bytes": 32, "digest_bytes": 48,
            "record_codec": "quhash-v1", "codec_fields": ["txid32", "index_le32", "accepting_daa_le64",
                "amount_le64", "coinbase_u8", "script_version_le16", "script_length_le64", "script_bytes", "absent_id_u8"],
        },
        "node_storage": {"write_version": 6, "format": "quhash-v1", "data_directory_name": expected["directory"]},
    }

    def check(observed, wanted, field):
        if type(observed) is not type(wanted):
            raise ValueError(f"{field}: unexpected JSON type")
        if isinstance(wanted, dict):
            for key, value in wanted.items():
                check(observed.get(key), value, f"{field}.{key}")
        elif observed != wanted:
            raise ValueError(f"{field}: expected {wanted!r}, observed {observed!r}")

    check(report, checks, "report")
    if "subsidy_schedule" in report["monetary_inputs"]:
        raise ValueError("unexpected emission override")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--report", type=Path, help="compare an actual node JSON report with the private full-depth rules")
    args = parser.parse_args()
    expected = vectors()
    result = json.dumps(expected, indent=2, sort_keys=True) + "\n"
    if args.check or args.report:
        assert Path(__file__).with_name("pq_testnet3.json").read_bytes() == result.encode("ascii")
        print("verified private Testnet3 anchor and addresses")
        if args.report:
            compare_report(args.report, expected)
            print("verified private Testnet3 node report")
    else:
        print(result, end="")

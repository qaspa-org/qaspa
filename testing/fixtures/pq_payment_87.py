#!/usr/bin/env python3
"""Independent Testnet3 payment vectors. No production encoders or signer.

python3 -B testing/fixtures/pq_payment_87.py                     # stdlib reference
python3 -B testing/fixtures/pq_payment_87.py --verify-openssl    # also verify every signature
python3 -B testing/fixtures/pq_payment_87.py --regenerate         # replace hedged signatures

Only the producer needs the pinned OpenSSL. The normal Rust corpus consumers
verify the frozen signatures on hosts without a second ML-DSA implementation.
All seeds below are PUBLIC, fixed test data, never suitable for real funds.
"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from pq_payment_v1 import CONTEXT, DOMAIN, bech32m, compact, little, raw, transaction_encoding

CORPUS = Path(__file__).with_suffix(".json")
CHAIN = hashlib.sha256(b"Qaspa/pq-testnet-3/2026-12-26").digest()
PRODUCER = "OpenSSL 4.1.1 1 Dec 2026"
SPKI = bytes.fromhex("30820a32300b060960864801650304031303820a2100")
SEEDS = [bytes([i]) * 32 for i in range(1, 7)]


def openssl(*args):
    return subprocess.run(["openssl", *args], check=True, stdout=subprocess.PIPE).stdout


def key_record(folder, index, frozen):
    seed = SEEDS[index]
    if frozen is None:
        private = folder / f"{index}.pem"
        openssl("genpkey", "-algorithm", "ML-DSA-87", "-pkeyopt", "hexseed:" + seed.hex(), "-out", private)
        der = openssl("pkey", "-in", private, "-pubout", "-outform", "DER")
        assert der.startswith(SPKI) and len(der) == len(SPKI) + 2592
        public = der[len(SPKI):]
    else:
        public = raw(frozen["keys"][index]["public_key_hex"], 2592)
    commitment = hashlib.blake2b(b"\x02" + public, key=b"QaspaPaymentKeyV1", digest_size=32).digest()
    return dict(key_index=index, test_only_seed_hex=seed.hex(), public_key_hex=public.hex(),
                commitment_hex=commitment.hex(), address=bech32m(b"\x03" + commitment, "qaspa-qual3"),
                script_version=1, script_hex=commitment.hex())


def message(tx, prevouts, index):
    result = DOMAIN + CHAIN + b"\x02\x01\x01" + little(index, 4) + little(tx["version"], 2) + little(len(prevouts), 4)
    for item, prevout in zip(tx["inputs"], prevouts, strict=True):
        result += raw(item["transaction_id_hex"], 32) + little(item["index"], 4)
        result += little(item["sequence"], 8) + little(item["sig_op_count"], 1) + little(prevout["amount"], 8)
        result += little(1, 2) + little(32, 4) + compact(prevout)
    result += little(len(tx["outputs"]), 4)
    for output in tx["outputs"]:
        result += little(output["value"], 8) + little(1, 2) + little(32, 4) + compact(output)
    payload = raw(tx["payload_hex"])
    return result + little(tx["lock_time"], 8) + raw(tx["subnetwork_hex"], 20) + little(tx["gas"], 8) + little(len(payload), 4) + payload


def witness(folder, msg, key, frozen, verify):
    public = raw(key["public_key_hex"], 2592)
    path = folder / "message"
    options = ["-rawin", "-in", path, "-pkeyopt", "context-string:" + CONTEXT.decode("ascii")]
    if verify or frozen is None:
        path.write_bytes(msg)
    if frozen is None:
        sig = openssl("pkeyutl", "-sign", "-inkey", folder / f'{key["key_index"]}.pem', *options)
    else:
        sig = raw(frozen["witness_hex"], 7226)[3:4630]
    assert len(sig) == 4627
    if verify:
        (folder / "public").write_bytes(SPKI + public)
        (folder / "signature").write_bytes(sig)
        openssl("pkeyutl", "-verify", "-pubin", "-keyform", "DER", "-inkey", folder / "public",
                "-sigfile", folder / "signature", *options)
    return b"\x4d\x14\x12" + sig + b"\x01\x4d\x20\x0a" + public


def build(folder, frozen, verify):
    keys = [key_record(folder, i, frozen) for i in range(6)]
    cases = []

    def add(name, inputs, outputs, relay, *, payload_size=0, discount=0, recipient=50_000_000, parent=None):
        # Values follow the actual integer division order for compact (plurality-one) UTXOs.
        amounts = [100_000_000, 75_000_000, 125_000_000, 150_000_000, 80_000_000, 70_000_000][:inputs]
        if parent:
            amounts = [int(parent["transaction"]["outputs"][1]["value"])]
        size = 94 + inputs * 7278 + outputs * 50 + payload_size
        compute = size + 68 * outputs + 800 * inputs
        fee = compute - discount
        values = [recipient] if outputs == 2 else []
        values.append(sum(amounts) - sum(values) - fee)
        assert min(values) > 0
        debit = (sum(10**12 // x for x in amounts) if outputs == 1 or inputs <= 2
                 else inputs * (10**12 // (sum(amounts) // inputs)))
        storage = max(0, sum(10**12 // x for x in values) - debit)
        verdict = ("transient" if size * 4 > 100_000 else "dust" if min(values) < 3 * (50 + 52 + 7226)
                   else "storage" if storage > 100_000 else "fee" if fee < compute else "accept")
        assert verdict == relay, name
        expected = dict(estimated_serialized_size=str(size), compute_mass=str(compute), transient_mass=str(size * 4),
                        storage_mass=str(storage), minimum_relay_fee=str(compute), fee=str(fee), standard_relay=relay)
        payload = bytes(i % 256 for i in range(payload_size))
        tx = dict(version=0, inputs=[], outputs=[], lock_time="0", subnetwork_hex="00" * 20,
                  gas="0", payload_hex=payload.hex(), mass_commitment=str(storage))
        prevouts, signing = [], []
        for i, amount in enumerate(amounts):
            previous_id = parent["expected"]["transaction_id_hex"] if parent else f"{0xa0+i:02x}" * 32
            point = dict(transaction_id_hex=previous_id, index=i + 1)
            tx["inputs"].append(dict(point, sequence=str(2**64 - 1), sig_op_count=1))
            prevouts.append(dict(point, amount=str(amount), script_version=1, script_hex=keys[i]["script_hex"],
                                 block_daa_score="0", is_coinbase=False))
        for i, value in enumerate(values):
            tx["outputs"].append(dict(value=str(value), script_version=1, script_hex=keys[5 if i == 0 else 0]["script_hex"]))
        for i, item in enumerate(tx["inputs"]):
            msg = message(tx, prevouts, i)
            assert len(msg) == 116 + inputs * 91 + outputs * 46 + payload_size
            source = frozen["cases"][len(cases)]["transaction"]["inputs"][i] if frozen else None
            signed = witness(folder, msg, keys[i], source, verify)
            item["witness_hex"] = signed.hex()
            signing.append(dict(input_index=i, key_index=i, message_hex=msg.hex(),
                                message_sha256=hashlib.sha256(msg).hexdigest(), witness_sha256=hashlib.sha256(signed).hexdigest()))
        for full, field, domain in [(False, "transaction_id", b"TransactionID"), (True, "full_hash", b"TransactionHash")]:
            data = transaction_encoding(tx, full)
            expected[field + "_hex"] = hashlib.blake2b(data, key=domain, digest_size=32).hexdigest()
            expected[field + "_preimage_size"] = str(len(data))
        cases.append(dict(name=name, transaction=tx, prevouts=prevouts, signing=signing, expected=expected))

    for n, m in [(1, 1), (1, 2), (2, 2), (3, 2), (4, 1), (4, 2), (6, 2)]:
        add(f"inputs_{n}_outputs_{m}", n, m, "accept" if n <= 3 else "transient")
    add("change_child", 1, 1, "accept", parent=cases[1])
    add("change_child_low_fee", 1, 1, "fee", parent=cases[1], discount=1)
    add("fee_minus_one", 1, 2, "fee", discount=1)
    add("dust_minus_one", 1, 2, "dust", recipient=21_983)
    add("dust_exact", 1, 2, "storage", recipient=21_984)
    add("storage_exact", 1, 2, "accept", recipient=10_113_781)
    add("storage_plus_one", 1, 2, "storage", recipient=10_113_780)
    for n, limit in enumerate([17_528, 10_250, 2_972], 1):
        add(f"payload_{n}_exact", n, 2, "accept", payload_size=limit)
        add(f"payload_{n}_plus_one", n, 2, "transient", payload_size=limit + 1)
    return dict(revision="pq-payment-87-r1", base="4f119ef7656389c36c768b7f0d12c69f07b0d431",
                provenance=PRODUCER + " ML-DSA-87 hedged, public disposable seeds, pq_payment_87.py --regenerate",
                profile="pq-testnet-3", network="testnet-3", hrp="qaspa-qual3", admission=3, suite=2,
                genesis="af0a478802aa948613d3037749d34f143d0304bd5143fac4be950469de1007c5",
                signing_version=1, signing_mode=1, chain_id_hex=CHAIN.hex(), context_hex=CONTEXT.hex(), keys=keys, cases=cases)


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("requires Python assertions")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--regenerate", action="store_true")
    parser.add_argument("--verify-openssl", action="store_true")
    args = parser.parse_args()
    with TemporaryDirectory() as directory:
        folder = Path(directory)
        if args.regenerate:
            assert openssl("version").decode().strip().split(" (Library:")[0] == PRODUCER
            CORPUS.write_text(json.dumps(build(folder, None, True), indent=2) + "\n", encoding="ascii")
        assert CORPUS.stat().st_size <= 1_250_000
        blob = CORPUS.read_bytes()
        frozen = json.loads(blob)
        assert build(folder, frozen, args.verify_openssl) == frozen
        print("PQ_TESTNET3_PAYMENT_REFERENCE", len(frozen["cases"]), "cases",
              sum(len(c["signing"]) for c in frozen["cases"]), "witnesses",
              "openssl_verification", args.regenerate or args.verify_openssl, "sha256", hashlib.sha256(blob).hexdigest())

#!/usr/bin/env python3
"""Bounded, standard-library reference for the shared PQ payment v1 corpus.

Independently encodes commitments, generic Bech32m and full signing fields.
Does not implement ML-DSA: Rust consumers verify the frozen real signatures.
--regenerate invokes the fixture-only Rust producer with public disposable seeds.
"""

import argparse
import copy
import hashlib
import json
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
CORPUS = HERE / "pq_payment_v1.json"
DOMAIN = b"Qaspa/PQPayment/Message/v1\0"
CONTEXT = b"Qaspa/PQPayment/v1"
CHAIN = hashlib.sha256(b"Qaspa/pq-devnet-1/2026-12-06").digest()
ALPHABET = "qpzry9x8gf2tvdw0s3jn54khce6mua7l"
HRP = "qaspa-dev1"
SHAPES = [(1, 1), (1, 2), (2, 2), (6, 1), (6, 2)]


def raw(text, size=None):
    value = bytes.fromhex(text)
    assert value.hex() == text and (size is None or len(value) == size)
    return value


def little(value, size):
    number = int(value)
    assert str(number) == str(value) and 0 <= number < 1 << (8 * size)
    return number.to_bytes(size, "little")


def polymod(symbols):
    state = 1
    for symbol in symbols:
        high, state = state >> 25, ((state & 0x1ffffff) << 5) ^ symbol
        for bit, polynomial in enumerate((0x3b6a57b2, 0x26508e6d, 0x1ea119fa, 0x3d4233dd, 0x2a1462b3)):
            if high & (1 << bit):
                state ^= polynomial
    return state


def bech32m(data, hrp=HRP, constant=0x2bc830a3, bad_padding=False):
    bits = "".join(f"{byte:08b}" for byte in data)
    bits += "0" * (-len(bits) % 5)
    symbols = [int(bits[i:i + 5], 2) for i in range(0, len(bits), 5)]
    if bad_padding:
        symbols[-1] |= 1
    expanded = [ord(c) >> 5 for c in hrp] + [0] + [ord(c) & 31 for c in hrp]
    checksum = polymod(expanded + symbols + [0] * 6) ^ constant
    symbols += [(checksum >> shift) & 31 for shift in range(25, -1, -5)]
    return hrp + "1" + "".join(ALPHABET[s] for s in symbols)


def decode_address(text):
    assert len(text) == 70 and text.isascii() and (text.islower() or text.isupper())
    hrp, tail = text.lower().rsplit("1", 1)
    assert hrp == HRP
    symbols = [ALPHABET.index(c) for c in tail]
    expanded = [ord(c) >> 5 for c in hrp] + [0] + [ord(c) & 31 for c in hrp]
    assert polymod(expanded + symbols) == 0x2bc830a3
    bits = "".join(f"{symbol:05b}" for symbol in symbols[:-6])
    assert len(bits) == 265 and bits[-1] == "0"
    data = bytes(int(bits[i:i + 8], 2) for i in range(0, 264, 8))
    assert data[0] == 3 and bech32m(data) == text.lower()
    return data[1:]


def compact(output):
    assert output["script_version"] == 1
    return raw(output["script_hex"], 32)


def message(case, index, chain=CHAIN):
    tx, prevouts = case["transaction"], case["prevouts"]
    assert len(chain) == 32 and any(chain)
    assert tx["version"] == 0 and tx["subnetwork_hex"] == "00" * 20 and tx["gas"] == "0"
    payload = raw(tx["payload_hex"])
    assert 1 <= len(tx["inputs"]) <= 6 and 1 <= len(tx["outputs"]) <= 2
    assert len(prevouts) == len(tx["inputs"]) and 0 <= index < len(prevouts)
    data = DOMAIN + chain + bytes([1, 1, 1]) + little(index, 4) + little(tx["version"], 2) + little(len(prevouts), 4)
    for input_, prevout in zip(tx["inputs"], prevouts):
        assert input_["sig_op_count"] == 1
        assert input_["transaction_id_hex"] == prevout["transaction_id_hex"] and input_["index"] == prevout["index"]
        data += raw(input_["transaction_id_hex"], 32) + little(input_["index"], 4) + little(input_["sequence"], 8) + bytes([1])
        data += little(prevout["amount"], 8) + little(1, 2) + little(32, 4) + compact(prevout)
    data += little(len(tx["outputs"]), 4)
    for output in tx["outputs"]:
        data += little(output["value"], 8) + little(1, 2) + little(32, 4) + compact(output)
    return data + little(tx["lock_time"], 8) + raw(tx["subnetwork_hex"], 20) + little(tx["gas"], 8) + little(len(payload), 4) + payload


def transaction_encoding(tx, with_witness):
    data = little(tx["version"], 2) + little(len(tx["inputs"]), 8)
    for input_ in tx["inputs"]:
        witness = raw(input_["witness_hex"]) if with_witness else b""
        data += raw(input_["transaction_id_hex"], 32) + little(input_["index"], 4) + little(len(witness), 8) + witness
        if with_witness:
            data += little(input_["sig_op_count"], 1)
        data += little(input_["sequence"], 8)
    data += little(len(tx["outputs"]), 8)
    for output in tx["outputs"]:
        data += little(output["value"], 8) + little(1, 2) + little(32, 8) + compact(output)
    payload = raw(tx["payload_hex"])
    data += little(tx["lock_time"], 8) + raw(tx["subnetwork_hex"], 20) + little(tx["gas"], 8) + little(len(payload), 8) + payload
    if with_witness and int(tx["mass_commitment"]):
        data += little(tx["mass_commitment"], 8)
    return data


def resource_values(case):
    tx = case["transaction"]
    inputs, outputs = len(tx["inputs"]), len(tx["outputs"])
    amounts = [int(entry["amount"]) for entry in case["prevouts"]]
    values = [int(output["value"]) for output in tx["outputs"]]
    assert all(amount > 0 for amount in amounts) and all(value >= 11523 for value in values)
    size = 94 + 3791 * inputs + 50 * outputs + len(raw(tx["payload_hex"]))
    compute = size + 68 * outputs + 800 * inputs
    harmonic_out = sum(10**12 // value for value in values)
    deduct = sum(10**12 // amount for amount in amounts) if outputs == 1 or inputs <= 2 else inputs * (10**12 // (sum(amounts) // inputs))
    storage = max(0, harmonic_out - deduct)
    assert max(compute, size * 4, storage) <= 100000 and sum(amounts) - sum(values) >= compute
    return {name: str(value) for name, value in dict(estimated_serialized_size=size, compute_mass=compute,
        transient_mass=size * 4, storage_mass=storage, fee=sum(amounts) - sum(values), minimum_relay_fee=compute).items()}


def expected(case):
    values = resource_values(case)
    tx = case["transaction"]
    assert tx["mass_commitment"] == values["storage_mass"]
    for flag, name, domain in [(False, "transaction_id", b"TransactionID"), (True, "full_hash", b"TransactionHash")]:
        encoded = transaction_encoding(tx, flag)
        values[name + "_hex"] = hashlib.blake2b(encoded, digest_size=32, key=domain).hexdigest()
        values[name + "_preimage_size"] = str(len(encoded))
    return values


def rust_material(requests):
    result = subprocess.run(["cargo", "run", "--locked", "--quiet", "-p", "kaspa-mldsa", "--example", "pq_payment_fixture"],
        input=json.dumps(requests), text=True, stdout=subprocess.PIPE, check=True, cwd=ROOT)
    return json.loads(result.stdout)


def regenerate():
    keys = rust_material([])["keys"]
    for key in keys:
        commitment = hashlib.blake2b(b"\x01" + raw(key["public_key_hex"], 1312), digest_size=32, key=b"QaspaPaymentKeyV1").digest()
        key.update(commitment_hex=commitment.hex(), address=bech32m(b"\x03" + commitment), script_version=1, script_hex=commitment.hex())
    cases, requests = [], []
    for inputs, outputs in SHAPES:
        tx = dict(version=0, inputs=[], outputs=[], lock_time="0", subnetwork_hex="00" * 20, gas="0", payload_hex="", mass_commitment="0")
        prevouts = []
        for index in range(inputs):
            point = dict(transaction_id_hex=bytes([0xa0 + index]).hex() * 32, index=index + 1)
            tx["inputs"].append(dict(point, sequence=str(2**64 - 1), sig_op_count=1, witness_hex=""))
            prevouts.append(dict(point, amount="100000000", script_version=1, script_hex=keys[index]["commitment_hex"], block_daa_score="0", is_coinbase=False))
        for index in range(outputs):
            tx["outputs"].append(dict(value=str((inputs * 100000000 - 100000) // outputs), script_version=1, script_hex=keys[5 if index == 0 else 0]["commitment_hex"]))
        case = dict(name=f"inputs_{inputs}_outputs_{outputs}", transaction=tx, prevouts=prevouts, signing=[])
        tx["mass_commitment"] = resource_values(case)["storage_mass"]
        for index in range(inputs):
            encoded = message(case, index)
            case["signing"].append(dict(input_index=index, key_index=index, message_hex=encoded.hex(), message_sha256=hashlib.sha256(encoded).hexdigest()))
            requests.append(dict(key_index=index, message_hex=encoded.hex()))
        cases.append(case)
    signatures = iter(rust_material(requests)["signatures"])
    for case in cases:
        for input_, signing in zip(case["transaction"]["inputs"], case["signing"]):
            witness = b"\x4d\x75\x09" + raw(next(signatures), 2420) + b"\x01\x4d\x20\x05" + raw(keys[signing["key_index"]]["public_key_hex"], 1312)
            input_["witness_hex"] = witness.hex()
            signing["witness_sha256"] = hashlib.sha256(witness).hexdigest()
        case["expected"] = expected(case)
    data = b"\x03" + raw(keys[0]["commitment_hex"])
    classical_x = bytes.fromhex("79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798")
    unsupported_outputs = [
        ("classical Schnorr", 0, b"\x20" + classical_x + b"\xac"),
        ("classical ECDSA", 0, b"\x21\x02" + classical_x + b"\xab"),
        ("legacy direct ML-DSA", 0, b"\x4d\x20\x05" + raw(keys[0]["public_key_hex"]) + b"\xa7"),
        ("script hash", 0, b"\xaa\x20" + data[1:] + b"\x87"),
        ("stealth", 16, b"\x02" + classical_x + b"\x00" + classical_x),
        ("unknown version", 17, b"\x51"),
        ("unknown maximum version", 65535, b""),
        ("wrong compact length", 1, bytes(31)),
    ]
    rejects = dict(addresses=[dict(reason=reason, text=text) for reason, text in [
        ("wrong HRP", bech32m(data, "qaspa-dev2")), ("old checksum", bech32m(data, constant=1)),
        ("unsupported address version", bech32m(b"\x00" + data[1:])), ("nonzero padding", bech32m(data, bad_padding=True)),
        ("mixed case", "Q" + keys[0]["address"][1:]), ("extra symbol", keys[0]["address"] + "q")]],
        outputs=[dict(reason=reason, script_version=version, script_hex=script.hex()) for reason, version, script in unsupported_outputs],
        chain_ids_hex=[bytes(32).hex(), (bytes([CHAIN[0] ^ 1]) + CHAIN[1:]).hex()],
        contexts_hex=["", b"Qaspa/PQPayment/v2".hex()], sighash_modes=[0, 2, 4, 129, 130, 132])
    corpus = dict(revision="pq-payment-v1-r1", provenance="PUBLIC DISPOSABLE SEEDS ONLY; ml-dsa =0.1.2; production PaymentKey hedged signing; Python independently encodes all messages", profile="pq-devnet-1", chain_id_hex=CHAIN.hex(), context_hex=CONTEXT.hex(), keys=keys, cases=cases, reject=rejects)
    CORPUS.write_text(json.dumps(corpus, indent=2) + "\n", encoding="ascii")


def check():
    blob = CORPUS.read_bytes()
    assert len(blob) <= 524288
    corpus = json.loads(blob)
    assert corpus["revision"] == "pq-payment-v1-r1" and corpus["profile"] == "pq-devnet-1"
    assert raw(corpus["chain_id_hex"], 32) == CHAIN and raw(corpus["context_hex"]) == CONTEXT
    assert len(corpus["keys"]) == 6 and len(corpus["cases"]) == len(SHAPES)
    for index, key in enumerate(corpus["keys"]):
        assert key["key_index"] == index and raw(key["test_only_seed_hex"], 32) == bytes([index + 1]) * 32
        commitment = hashlib.blake2b(b"\x01" + raw(key["public_key_hex"], 1312), digest_size=32, key=b"QaspaPaymentKeyV1").digest()
        assert raw(key["commitment_hex"], 32) == compact(key) == decode_address(key["address"]) == commitment
        assert decode_address(key["address"].upper()) == commitment
    for case, shape in zip(corpus["cases"], SHAPES):
        tx = case["transaction"]
        assert (len(tx["inputs"]), len(tx["outputs"])) == shape and len(case["signing"]) == shape[0]
        assert case["expected"] == expected(case)
        for index, signing in enumerate(case["signing"]):
            assert signing["input_index"] == index and signing["key_index"] == index
            encoded = message(case, index)
            assert raw(signing["message_hex"]) == encoded and signing["message_sha256"] == hashlib.sha256(encoded).hexdigest()
            witness = raw(tx["inputs"][index]["witness_hex"], 3739)
            assert witness[:3] == b"\x4d\x75\x09" and witness[2423:2427] == b"\x01\x4d\x20\x05"
            assert witness[2427:] == raw(corpus["keys"][index]["public_key_hex"], 1312)
            assert compact(case["prevouts"][index]) == raw(corpus["keys"][index]["commitment_hex"], 32)
            assert signing["witness_sha256"] == hashlib.sha256(witness).hexdigest()
            assert len(encoded) == 116 + 91 * shape[0] + 46 * shape[1]
    for reject in corpus["reject"]["addresses"]:
        try:
            decode_address(reject["text"])
        except (AssertionError, ValueError):
            continue
        raise AssertionError(reject["reason"])
    for output in corpus["reject"]["outputs"]:
        assert output["script_version"] != 1 or len(raw(output["script_hex"])) != 32
    assert corpus["reject"]["sighash_modes"] == [0, 2, 4, 129, 130, 132]
    for wrong in corpus["reject"]["chain_ids_hex"]:
        assert raw(wrong, 32) != CHAIN
    for wrong in corpus["reject"]["contexts_hex"]:
        assert raw(wrong) != CONTEXT
    altered = copy.deepcopy(corpus["cases"][2])
    altered["prevouts"][1]["amount"] = "100000001"
    assert message(altered, 0) != raw(corpus["cases"][2]["signing"][0]["message_hex"])
    # Admission revision 2 preserves every stored empty-payload vector. Check
    # nonempty framing and byte-dependent costs without replacing its witnesses
    # or claiming that these deliberately unchanged signatures authorize it.
    payload_case = copy.deepcopy(corpus["cases"][0])
    payload = b"Qaspa signed application data\x00\xff"
    payload_case["transaction"]["payload_hex"] = payload.hex()
    base_message = message(corpus["cases"][0], 0)
    assert message(payload_case, 0) == base_message[:-4] + little(len(payload), 4) + payload
    base_resources = resource_values(corpus["cases"][0])
    payload_resources = resource_values(payload_case)
    for name, factor in [("estimated_serialized_size", 1), ("compute_mass", 1), ("transient_mass", 4)]:
        assert int(payload_resources[name]) == int(base_resources[name]) + factor * len(payload)
    assert payload_resources["storage_mass"] == base_resources["storage_mass"]
    for with_witness in (False, True):
        before = transaction_encoding(corpus["cases"][0]["transaction"], with_witness)
        after = transaction_encoding(payload_case["transaction"], with_witness)
        assert len(after) == len(before) + len(payload) and after != before
    print("Nonempty payload framing, transaction encoding and resource accounting: PASS")
    print(f"Encoding/commitment/resource checks passed: 6 keys, 5 shapes, 16 witnesses. SHA-256 {hashlib.sha256(blob).hexdigest()}")
    print("ML-DSA verification is performed by the Rust corpus consumers, not this Python checker.")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("run without Python -O: assertions are the fixture checks")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--regenerate", action="store_true", help="replace disposable signature fixtures; requires Rust and a supported signing host")
    if parser.parse_args().regenerate:
        regenerate()
    check()

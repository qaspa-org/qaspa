#!/usr/bin/env python3
"""Bounded D19 conformance evidence, not a security or native-consensus proof.

Uses Python's independent arithmetic/ChaCha reference and libsodium's C
BLAKE2b/ChaCha20 implementations. Replays only the positive retained native
traces. Synthetic records exercise encoding, not transaction validity.
Run with Python 3 and libsodium installed; this is not a required CI gate.
"""
import ctypes
import ctypes.util
import hashlib
import json
import platform
import random
import re
import struct
import subprocess
import sys
import time
import zipfile
from collections import Counter
from pathlib import Path

import rq01_native_muhash_verify as reference

ROOT = Path(__file__).resolve().parents[4]
HERE = Path(__file__).resolve().parent
SEED = 20261209
SOURCES = [
    "consensus/core/src/muhash.rs",
    "consensus/core/src/hashing/mod.rs",
    "crypto/hashes/src/hashers.rs",
    "crypto/muhash/src/lib.rs",
    "crypto/muhash/src/u3072.rs",
    "consensus/core/src/constants.rs",
    "consensus/src/processes/transaction_validator/tx_validation_in_isolation.rs",
    "consensus/src/processes/transaction_validator/tx_validation_in_utxo_context.rs",
    "consensus/src/processes/difficulty.rs",
    "consensus/src/processes/coinbase.rs",
    "consensus/src/pipeline/body_processor/body_validation_in_context.rs",
    "consensus/src/pipeline/virtual_processor/utxo_validation.rs",
    "consensus/src/consensus/mod.rs",
    "consensus/src/pipeline/virtual_processor/processor.rs",
    "rpc/service/src/service.rs",
    "indexes/utxoindex/src/index.rs",
    "indexes/utxoindex/src/stores/supply.rs",
    "testing/fixtures/pq_emission_reference.py",
    "docs/product/research/fixtures/rq01_native_muhash_verify.py",
]


def require(value, message):
    if not value:
        raise AssertionError(message)


class Sodium:
    def __init__(self):
        library = ctypes.util.find_library("sodium")
        if not library:
            raise RuntimeError("libsodium is required for the independent C cross-check")
        self.lib = ctypes.CDLL(library)
        self.lib.sodium_init.restype = ctypes.c_int
        require(self.lib.sodium_init() >= 0, "sodium_init")
        self.lib.sodium_version_string.restype = ctypes.c_char_p
        self.version = self.lib.sodium_version_string().decode()
        self.lib.crypto_generichash.argtypes = [ctypes.c_void_p, ctypes.c_size_t,
            ctypes.c_void_p, ctypes.c_ulonglong, ctypes.c_void_p, ctypes.c_size_t]
        self.lib.crypto_generichash.restype = ctypes.c_int
        self.lib.crypto_stream_chacha20.argtypes = [ctypes.c_void_p,
            ctypes.c_ulonglong, ctypes.c_void_p, ctypes.c_void_p]
        self.lib.crypto_stream_chacha20.restype = ctypes.c_int
        self.element_checks = 0
        self.finalization_checks = 0

    def blake(self, data, tag):
        output = ctypes.create_string_buffer(32)
        raw = ctypes.create_string_buffer(data, max(1, len(data)))
        key = ctypes.create_string_buffer(tag, len(tag))
        require(self.lib.crypto_generichash(output, 32, raw, len(data), key,
                                           len(tag)) == 0, "C BLAKE2b")
        return output.raw

    def element(self, record):
        seed = self.blake(record, b"MuHashElement")
        require(seed == reference.blake(record, b"MuHashElement"), "element seed")
        output = ctypes.create_string_buffer(384)
        nonce = ctypes.create_string_buffer(8)
        key = ctypes.create_string_buffer(seed, 32)
        require(self.lib.crypto_stream_chacha20(output, 384, nonce, key) == 0,
                "C ChaCha20")
        value = int.from_bytes(output.raw, "little") % reference.P
        require(value == reference.element(record), "expanded element")
        require(value != 0, "sample must have an invertible element")
        self.element_checks += 1
        return value

    def digest(self, value):
        result = self.blake(value.to_bytes(384, "little"), b"MuHashFinalize").hex()
        require(result == reference.digest(value), "final digest")
        self.finalization_checks += 1
        return result


def encode(txid, index, daa, amount, coinbase, version, script):
    require(len(txid) == 32 and type(coinbase) is bool, "encoding input types")
    return txid + struct.pack("<IQQ?HQ", index, daa, amount, coinbase, version,
                             len(script)) + script


def decode(record):
    require(len(record) >= 63 and record[52] in (0, 1), "record shape")
    size = int.from_bytes(record[55:63], "little")
    require(size == len(record) - 63, "script length")
    return (record[:32], int.from_bytes(record[32:36], "little"),
            int.from_bytes(record[36:44], "little"),
            int.from_bytes(record[44:52], "little"), bool(record[52]),
            int.from_bytes(record[53:55], "little"), record[63:])


def rust_vectors(sodium):
    source = (ROOT / "crypto/muhash/src/lib.rs").read_text()
    section = source.split("const TEST_VECTORS:", 1)[1].split("fn element_from_byte", 1)[0]
    pattern = (r"data:\s*&\[(.*?)\],\s*multiset_hash:\s*Hash::from_bytes\(\[(.*?)\]\),"
               r"\s*cumulative_hash:\s*Hash::from_bytes\(\[(.*?)\]\)")
    vectors = re.findall(pattern, section, re.S)
    require(len(vectors) == 3, "Rust known-answer vector count")
    total = 1
    for raw, singleton, cumulative in vectors:
        data, one, many = [bytes(map(int, re.findall(r"\d+", part)))
                           for part in (raw, singleton, cumulative)]
        element = sodium.element(data)
        require(sodium.digest(element) == one.hex(), "Rust singleton vector")
        total = total * element % reference.P
        require(sodium.digest(total) == many.hex(), "Rust cumulative vector")
    require(sodium.digest(1) == reference.EMPTY, "empty known answer")
    reference.verify_vectors()
    return {"source_singleton_and_cumulative_pairs": 3,
            "retained_empty_and_add_remove_vectors": 2}


def synthetic(sodium):
    rng = random.Random(SEED)
    cases = []
    for i in range(128):
        version = i % 2
        length = 32 if version == 1 else (0, 1, 34, 255)[(i // 2) % 4]
        values = (rng.randbytes(32), (0, 1, 2**32 - 1)[i % 3],
                  (0, 1, 2**64 - 1)[i % 3],
                  (1, 100_000_000, 2_900_000_000_000_000_000)[i % 3],
                  bool(i % 3), version, rng.randbytes(length))
        record = encode(*values)
        require(decode(record) == values, "independent field roundtrip")
        cases.append(record)
    elements = [sodium.element(record) for record in cases]
    baseline = reference.full(cases)
    root = sodium.digest(baseline)
    for count in (1, 2, 7, 16, 64):
        combined = 1
        for start in range(0, len(cases), count):
            combined = combined * reference.full(cases[start:start + count]) % reference.P
        require(sodium.digest(combined) == root, "partition/combine")
    for _ in range(8):
        order = cases.copy()
        rng.shuffle(order)
        require(sodium.digest(reference.full(order)) == root, "permutation")
    state = baseline
    for element in reversed(elements):
        state = state * pow(element, -1, reference.P) % reference.P
    require(state == 1 and sodium.digest(state) == reference.EMPTY, "exact removal")
    fields = list(decode(cases[1]))
    mutations = {"txid": (0, bytes([fields[0][0] ^ 1]) + fields[0][1:]),
                 "index": (1, fields[1] + 1), "accepting_daa": (2, fields[2] + 1),
                 "amount": (3, fields[3] + 1), "coinbase": (4, not fields[4]),
                 "script_version": (5, 0), "script_bytes": (6, fields[6] + b"\x00")}
    original_root = sodium.digest(sodium.element(cases[1]))
    for name, (index, value) in mutations.items():
        changed = fields.copy()
        changed[index] = value
        record = encode(*changed)
        require(record != cases[1], "field encoding: " + name)
        require(sodium.digest(sodium.element(record)) != original_root,
                "sample field sensitivity: " + name)
    return {"records": len(cases), "version_1_32_byte_shapes": 64,
            "field_roundtrips": len(cases), "partition_counts": [1, 2, 7, 16, 64],
            "permutations": 8, "exact_removals": len(elements),
            "field_sensitivity": list(mutations), "root": root,
            "corpus_sha256": hashlib.sha256(b"".join(cases)).hexdigest(),
            "scope": "serialization shapes only; not valid transactions or native v1 consensus acceptance"}


def native_traces(sodium):
    results = []
    for name in ("rq01-native-dag-trace.zip", "rq01-native-dag-daa-reacceptance.zip"):
        archive = HERE / name
        with zipfile.ZipFile(archive) as z:
            raw = z.read("rq01-native-trace.json")
        trace = json.loads(raw)
        verified = reference.verify(trace)
        records = set(trace["base"]["records"])
        for row in trace["blocks"]:
            records.update(row["remove"] + row["add"])
        for row in trace["observations"]:
            records.update(row["records"] + row["remove"] + row["add"])
        decoded = [bytes.fromhex(row) for row in sorted(records)]
        for record in decoded:
            require(encode(*decode(record)) == record, "native record roundtrip")
            sodium.element(record)
        results.append({"archive": name, "source": trace["source"],
            "archive_sha256": hashlib.sha256(archive.read_bytes()).hexdigest(),
            "trace_sha256": hashlib.sha256(raw).hexdigest(),
            "block_roots": len(verified["block_roots"]),
            "virtual_roots": len(verified["virtual_roots"]),
            "unique_records": len(decoded),
            "script_versions": dict(Counter(str(decode(row)[5]) for row in decoded)),
            "script_lengths": dict(Counter(str(len(row) - 63) for row in decoded)),
            "native_stage_b_version_1_coverage": False})
    return results


def main():
    started = time.perf_counter()
    sodium = Sodium()
    vectors = rust_vectors(sodium)
    shapes = synthetic(sodium)
    traces = native_traces(sodium)
    manifest = {}
    for name in SOURCES + [str(Path(__file__).resolve().relative_to(ROOT))]:
        raw = (ROOT / name).read_bytes()
        manifest[name] = {"sha256": hashlib.sha256(raw).hexdigest(),
            "git_blob_sha1": hashlib.sha1(b"blob " + str(len(raw)).encode() + b"\0" + raw).hexdigest()}
    result = {"schema": "rq01-assurance-checks-v1", "result": "PASS",
        "source_commit": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
        "seed": SEED, "python": sys.version, "platform": platform.platform(),
        "libsodium": sodium.version, "elapsed_seconds": round(time.perf_counter() - started, 6),
        "known_answers": vectors, "synthetic": shapes, "native_traces": traces,
        "independent_c_element_checks": sodium.element_checks,
        "independent_c_finalization_checks": sodium.finalization_checks,
        "source_manifest": manifest,
        "limitations": ["No Rust rebuild, live node, real signature or peer-network test.",
            "Sample agreement and nonzero elements do not prove collision resistance, map-wide nonzero support, or PQ security.",
            "Historical native traces use version 0 scripts only and skipped PoW.",
            "No cumulative monetary-supply theorem, valid-state reduction, primality certificate or independent crypto audit.",
            "No malformed snapshot, collision search, forged state or exploit reproduction."]}
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

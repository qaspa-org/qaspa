#!/usr/bin/env python3
"""Offline, disposable-key ML-DSA-44 interoperability and conformance checks.

Requires a pinned dilithium-py checkout, cryptography with ML-DSA support, and
pinned NIST ACVP JSON files. No downloads, wallet access, node traffic, timing
attacks, or production signing configuration changes occur in this script.
The Python reference is educational/nonconstant-time; it is only a test oracle.
"""

import argparse
import hashlib
import json
import platform
import subprocess
import sys
import time
from pathlib import Path

import cryptography
from cryptography.exceptions import InvalidSignature
from cryptography.hazmat.backends.openssl.backend import backend
from cryptography.hazmat.primitives.asymmetric.mldsa import (
    MLDSA44PrivateKey,
    MLDSA44PublicKey,
)

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
SOURCE = "c0aef05407bc542ab1e645d6940fea5dc94ee43a"
REFERENCE = "9a462683e14f00bfde14e7c885569b52253cabc8"
NIST = "c719d09ba78c58c8a2083f0967c23fafb2e088bc"
CONTEXT = b"Qaspa/PQPayment/v1"
NIST_SHA256 = {
    "ML-DSA-keyGen-FIPS204/prompt.json": "e452891e6849605ece0dedaf0d4cd216cda283abd950d7503921e7b46a3f7953",
    "ML-DSA-keyGen-FIPS204/expectedResults.json": "2de20e48f07d0e3895b84197917f564504670f17c368a36eae1eed4bc20dbf85",
    "ML-DSA-sigGen-FIPS204-tr1/prompt.json": "86899023a5ecea4885771516b1e89bd2b480313d21aff820075a2a73f05c9dbf",
    "ML-DSA-sigGen-FIPS204-tr1/expectedResults.json": "944cc5224d1b310f6998f965e28f50dff91ca6179efc57dd6e20e74c2c6b9d07",
    "ML-DSA-sigVer-FIPS204/prompt.json": "c079f98addbde09bb8a577fa37683fa592a32e82ea116f1de21c91eda8c8c9bb",
    "ML-DSA-sigVer-FIPS204/expectedResults.json": "09404115e6ae01df4d7da39d26923f5e7d0f4f4aa8337968e06151ec322e4013",
}


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def decode(value):
    return bytes.fromhex(value)


def openssl_verify(pk, message, signature, context):
    key = MLDSA44PublicKey.from_public_bytes(pk)
    try:
        key.verify(signature, message, context)
    except InvalidSignature:
        return False
    return True


def references(reference):
    revision = subprocess.check_output(
        ["git", "rev-parse", "HEAD"], cwd=reference, text=True
    ).strip()
    assert revision == REFERENCE, "use the pinned independent implementation"
    assert not subprocess.check_output(
        ["git", "status", "--porcelain", "--untracked-files=no"],
        cwd=reference, text=True,
    ).strip(), "independent source must be unchanged"
    sys.path.insert(0, str(reference / "src"))
    from dilithium_py.ml_dsa import ML_DSA_44
    return ML_DSA_44


def paired_verify(py, pk, message, signature, context, expected=True):
    assert py.verify(pk, message, signature, ctx=context) is expected
    assert openssl_verify(pk, message, signature, context) is expected


def qaspa_corpus(py):
    path = ROOT / "testing/fixtures/pq_payment_v1.json"
    corpus = json.loads(path.read_text())
    assert decode(corpus["context_hex"]) == CONTEXT
    encoding_check = subprocess.check_output(
        [sys.executable, "-B", str(path.with_suffix(".py"))], text=True
    ).splitlines()
    for key in corpus["keys"]:
        seed, expected = decode(key["test_only_seed_hex"]), decode(key["public_key_hex"])
        assert py.key_derive(seed)[0] == expected
        assert MLDSA44PrivateKey.from_seed_bytes(seed).public_key().public_bytes_raw() == expected
    count = controls = 0
    for case in corpus["cases"]:
        for item in case["signing"]:
            index = item["input_index"]
            witness = decode(case["transaction"]["inputs"][index]["witness_hex"])
            assert len(witness) == 3739
            message = decode(item["message_hex"])
            signature, pk = witness[3:2423], witness[2427:]
            paired_verify(py, pk, message, signature, CONTEXT)
            wrong_pk = decode(corpus["keys"][(index + 1) % len(corpus["keys"])]["public_key_hex"])
            for key, data, ctx in [
                (pk, message, b""), (pk, message, b"Qaspa/PQPayment/v2"),
                (pk, message + b"\x00", CONTEXT), (wrong_pk, message, CONTEXT),
            ]:
                paired_verify(py, key, data, signature, ctx, expected=False)
                controls += 1
            count += 1
    assert count == 16 and controls == 64
    return {"keys_per_independent_implementation": len(corpus["keys"]),
            "signatures_per_independent_implementation": count,
            "binding_controls_per_independent_implementation": controls,
            "corpus_sha256": digest(path), "encoding_check": encoding_check}


def interoperability(py, rust_path):
    fixture_path = HERE / "mldsa_payment_independent_v1.json"
    fixture = json.loads(fixture_path.read_text())
    rust = json.loads(rust_path.read_text())
    assert fixture["schema_version"] == 1 and decode(fixture["context_hex"]) == CONTEXT
    assert rust["schema_version"] == 1 and decode(rust["context_hex"]) == CONTEXT
    assert rust["producer"] == "kaspa_mldsa::PaymentKey::sign"
    assert rust["signature_mode"] == "hedged_os_rng"
    by_id = {item["id"]: item for item in rust["cases"]}
    assert len(fixture["cases"]) == 3 and set(by_id) == {item["id"] for item in fixture["cases"]}
    for item in fixture["cases"]:
        seed, message = decode(item["seed_hex"]), decode(item["message_hex"])
        pk, sk = py.key_derive(seed)
        assert pk == decode(item["public_key_hex"])
        openssl_key = MLDSA44PrivateKey.from_seed_bytes(seed)
        assert openssl_key.public_key().public_bytes_raw() == pk
        assert py.sign(sk, message, ctx=CONTEXT, deterministic=True) == decode(item["signature_hex"])
        for field in ["signature_hex", "openssl_signature_hex"]:
            paired_verify(py, pk, message, decode(item[field]), CONTEXT)
        native = by_id[item["id"]]
        assert decode(native["public_key_hex"]) == pk
        assert decode(native["message_hex"]) == message
        paired_verify(py, pk, message, decode(native["signature_hex"]), CONTEXT)
        fresh = openssl_key.sign(message, CONTEXT)
        assert py.verify(pk, message, fresh, ctx=CONTEXT)
    return {"independent_fixture_sha256": digest(fixture_path),
            "rust_output_sha256": digest(rust_path), "distinct_messages": 3,
            "foreign_signatures_rechecked_by_both_references": 6,
            "fresh_rust_signatures_accepted_by_each_reference": 3,
            "fresh_openssl_signatures_accepted_by_python": 3}


def nist_conformance(py, directory):
    report = {"repository_commit": NIST, "input_sha256": {}, "groups": []}
    for suite in ["ML-DSA-keyGen-FIPS204", "ML-DSA-sigGen-FIPS204-tr1", "ML-DSA-sigVer-FIPS204"]:
        prompt_path, expected_path = directory / suite / "prompt.json", directory / suite / "expectedResults.json"
        prompt, expected = json.loads(prompt_path.read_text()), json.loads(expected_path.read_text())
        for path in [prompt_path, expected_path]:
            name = f"{suite}/{path.name}"
            report["input_sha256"][name] = digest(path)
            assert report["input_sha256"][name] == NIST_SHA256[name], "NIST input pin: " + name
        answers = {(group["tgId"], case["tcId"]): case for group in expected["testGroups"] for case in group["tests"]}
        for group in prompt["testGroups"]:
            if group["parameterSet"] != "ML-DSA-44":
                continue
            if "keyGen" not in suite and not (
                group.get("signatureInterface") == "external" and group.get("preHash") == "pure"
            ):
                continue
            if "sigGen" in suite and group.get("keyFormat") != "seed":
                continue
            passed = rejected = 0
            for case in group["tests"]:
                answer = answers[group["tgId"], case["tcId"]]
                if "keyGen" in suite:
                    seed = decode(case["seed"])
                    pk, sk = py.key_derive(seed)
                    assert pk == decode(answer["pk"]) and sk == decode(answer["sk"])
                    assert MLDSA44PrivateKey.from_seed_bytes(seed).public_key().public_bytes_raw() == pk
                elif "sigGen" in suite:
                    seed, message, ctx = decode(case["seed"]), decode(case["message"]), decode(case["context"])
                    pk, sk = py.key_derive(seed)
                    original_random = py.random_bytes
                    fixed_random = decode(case.get("rnd", "00" * 32))
                    assert len(fixed_random) == 32
                    def vector_random(length):
                        assert length == 32
                        return fixed_random
                    try:
                        py.random_bytes = vector_random
                        signature = py.sign(sk, message, ctx=ctx, deterministic=group["deterministic"])
                    finally:
                        py.random_bytes = original_random
                    assert signature == decode(answer["signature"])
                    assert MLDSA44PrivateKey.from_seed_bytes(seed).public_key().public_bytes_raw() == pk
                    paired_verify(py, pk, message, signature, ctx)
                else:
                    accepted = answer["testPassed"]
                    paired_verify(py, decode(case["pk"]), decode(case["message"]),
                                  decode(case["signature"]), decode(case["context"]), accepted)
                    rejected += not accepted
                passed += 1
            report["groups"].append({"suite": suite, "tgId": group["tgId"], "passed": passed,
                                      "expected_rejections": rejected,
                                      "deterministic": group.get("deterministic")})
    assert [g["passed"] for g in report["groups"]] == [25, 15, 15, 15]
    report["not_exercised"] = ["ML-DSA-65/87", "prehash and external-mu/internal interfaces",
                                "expanded-key signing", "ACVP certification service",
                                "zeroization, physical entropy quality and side-channel resistance"]
    return report


def main():
    if not __debug__:
        raise SystemExit("run without Python -O; assertions are qualification checks")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--reference", type=Path, required=True)
    parser.add_argument("--nist", type=Path, required=True)
    parser.add_argument("--rust-output", type=Path, default=HERE / "mldsa_payment_rust_output_v1.json")
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    started = time.perf_counter()
    py = references(args.reference.resolve())
    report = {"status": "PASS", "scope": "functional ML-DSA-44 conformance and interoperability, not an audit",
              "source_baseline": SOURCE, "python_reference_commit": REFERENCE,
              "python": platform.python_version(), "cryptography": cryptography.__version__,
              "openssl": backend.openssl_version_text(), "script_sha256": digest(Path(__file__)),
              "qaspa_corpus": qaspa_corpus(py),
              "interoperability": interoperability(py, args.rust_output),
              "nist": nist_conformance(py, args.nist)}
    report["elapsed_seconds"] = round(time.perf_counter() - started, 6)
    encoded = json.dumps(report, indent=2) + "\n"
    if args.output:
        args.output.write_text(encoded)
    print(encoded)


if __name__ == "__main__":
    main()

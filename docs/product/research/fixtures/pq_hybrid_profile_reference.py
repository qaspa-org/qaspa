#!/usr/bin/env python3
"""Research-only OpenSSL 3.5+ CLI profile/AND reference. Synthetic locks, not Qaspa consensus.
Run: taskset -c 0 python3 pq_hybrid_profile_reference.py > pq_hybrid_profile_results.json
Uses DER SPKI in a toy commitment; no real addresses, money, persistence or independent verifier.
"""
import hashlib
import json
import pathlib
import statistics
import struct
import subprocess
import tempfile
import time

if not __debug__:
    raise SystemExit("Research verification requires assertions; disable Python optimization.")

PROFILES = {1: (("ML-DSA-87", 2592, 4627),),
            2: (("ML-DSA-87", 2592, 4627), ("SLH-DSA-SHA2-192s", 48, 16224)),
            3: (("ML-DSA-87", 2592, 4627), ("SLH-DSA-SHA2-256s", 64, 29792))}
CTX = "Qaspa/Research/Profile/v1"


def cli(*args, check=True):
    p = subprocess.run(["openssl", *args], capture_output=True, check=False)
    if check and p.returncode:
        raise RuntimeError(p.stderr.decode(errors="replace"))
    return p


def lock(suite, keys):
    return hashlib.sha384(b"QaspaResearchLockV1\0" + bytes([suite, len(keys)]) +
                          b"".join(struct.pack("<I", len(k)) + k for k in keys)).digest()


def transcript(suite, root, chain=7, input_index=1, amount=10000000, dest=9):
    return b"QaspaResearchSpendV1\0" + bytes([suite, chain, input_index, dest]) + struct.pack("<Q", amount) + root


def corrupt(blob):
    return bytes([blob[0] ^ 1]) + blob[1:]


def run(suite, folder):
    specs = PROFILES[suite]
    pubs, privs = [], []
    for i, (alg, _, _) in enumerate(specs):
        priv = folder / f"{suite}-{i}.pem"
        cli("genpkey", "-algorithm", alg, "-out", str(priv))
        privs.append(priv)
        pubs.append(cli("pkey", "-in", str(priv), "-pubout", "-outform", "DER").stdout)
    root = lock(suite, pubs)
    msg = folder / "message.bin"
    sigfile = folder / "signature.bin"
    pubfile = folder / "public.der"

    def authorized(witness_suite, keys, sigs, expected_suite=suite, expected_root=root, context=CTX, **kw):
        if expected_suite not in PROFILES or witness_suite != expected_suite:
            return False
        plan = PROFILES[expected_suite]
        if len(keys) != len(plan) or len(sigs) != len(plan):
            return False
        if any(len(s) != p[2] for s, p in zip(sigs, plan)) or lock(expected_suite, keys) != expected_root:
            return False
        msg.write_bytes(transcript(expected_suite, expected_root, **kw))
        for pk, sig in zip(keys, sigs):
            pubfile.write_bytes(pk)
            sigfile.write_bytes(sig)
            if cli("pkeyutl", "-verify", "-rawin", "-pubin", "-keyform", "DER", "-inkey", str(pubfile),
                   "-in", str(msg), "-sigfile", str(sigfile), "-pkeyopt", "context-string:" + context, check=False).returncode:
                return False
        return True

    signing, timing = [], []
    for _ in range(2):
        msg.write_bytes(transcript(suite, root))
        start = time.perf_counter()
        sigs = [cli("pkeyutl", "-sign", "-rawin", "-inkey", str(k), "-in", str(msg), "-pkeyopt", "context-string:" + CTX).stdout for k in privs]
        signing.append((time.perf_counter() - start) * 1000)
        assert authorized(suite, pubs, sigs)
    for _ in range(20):
        start = time.perf_counter()
        assert authorized(suite, pubs, sigs)
        timing.append((time.perf_counter() - start) * 1000)
    neg = 0
    def reject(*a, **kw):
        nonlocal neg
        assert not authorized(*a, **kw), "negative unexpectedly accepted"
        neg += 1
    for change in ({"chain": 8}, {"input_index": 2}, {"amount": 10000001}, {"dest": 8}, {"context": CTX+"/other"}, {"expected_root": corrupt(root)}):
        reject(suite, pubs, sigs, **change)
    reject(99, pubs, sigs)
    reject(suite, pubs, [])
    for i in range(len(specs)):
        bad = sigs.copy(); bad[i] = corrupt(bad[i]); reject(suite, pubs, bad)
        bad = sigs.copy(); bad[i] = bad[i][:-1]; reject(suite, pubs, bad)
        wrong = pubs.copy(); wrong[i] = corrupt(wrong[i]); reject(suite, wrong, sigs)
    if len(specs) == 2:
        reject(suite, pubs[:1], sigs[:1])
        reject(1, pubs[:1], sigs[:1])
        reject(1, pubs[:1], sigs[:1], expected_suite=1, expected_root=lock(1, pubs[:1]))
        reject(suite, pubs, list(map(corrupt, sigs)))
    return dict(suite=suite, algorithms=[x[0] for x in specs], auth_bytes=sum(x[1]+x[2] for x in specs),
                signing_median_ms=round(statistics.median(signing), 3), verify_median_cli_ms=round(statistics.median(timing), 3),
                verify_max_cli_ms=round(max(timing), 3), positive=22, negative=neg)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as d:
        print(json.dumps(dict(openssl=cli("version").stdout.decode().strip(),
                              scope="CLI process and file overhead included; same provider, synthetic transcript and locks",
                              profiles=[run(s, pathlib.Path(d)) for s in PROFILES]), indent=2))

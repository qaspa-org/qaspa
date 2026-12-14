#!/usr/bin/env python3
"""Research-only canonical tree comparison; no native node/DB or security proof."""
import hashlib
import json
import random
import statistics
import struct
import time

N = 10000
PROFILES = ("BLAKE2b-256", "BLAKE2b-384", "BLAKE2b-512", "SHA3-384", "SHA3-512")


def hasher(profile):
    width = int(profile.split("-")[-1]) // 8
    def digest(kind, payload=b""):
        if profile.startswith("BLAKE2b"):
            domain = f"QaspaUtxo{kind}T{width}V1".encode("ascii")
            return hashlib.blake2b(payload, key=domain, digest_size=width).digest()
        domain = f"QaspaResearchUtxo{kind}{profile}V1".encode("ascii")
        return hashlib.new(profile.lower().replace("-", "_"), struct.pack("<H", len(domain)) + domain + payload).digest()
    return digest


def record(txid, index, daa, amount, coinbase=0, version=1, script=b"\x00\x01\xff"):
    key = txid + struct.pack("<I", index)
    payload = key + struct.pack("<QQBH", daa, amount, coinbase, version) + struct.pack("<Q", len(script)) + script
    return int.from_bytes(key, "big"), payload


def root(records, digest):
    rows = sorted(records)
    if any(a[0] == b[0] for a, b in zip(rows, rows[1:])):
        raise ValueError("duplicate outpoint")
    def subtree(lo, hi):
        if hi - lo == 1:
            return digest("Leaf", rows[lo][1])
        split = 288 - (rows[lo][0] ^ rows[hi - 1][0]).bit_length()
        mask = 1 << (287 - split)
        l, r = lo + 1, hi
        while l < r:
            m = (l + r) // 2
            if rows[m][0] & mask:
                r = m
            else:
                l = m + 1
        return digest("Branch", struct.pack("<H", split) + subtree(lo, l) + subtree(l, hi))
    node = subtree(0, len(rows)) if rows else digest("Empty")
    return digest("Root", struct.pack("<Q", len(rows)) + node)


def main():
    if not __debug__:
        raise SystemExit("Research receipt requires enabled assertions; run without -O or PYTHONOPTIMIZE")
    digest = hasher("BLAKE2b-256")
    txid = bytes(range(32))
    r1 = record(txid, 0, 0x0102030405060708, 100000000, 1)
    r2 = record(txid, 256, 0x0102030405060708, 100000000, 1)
    assert root([], digest).hex() == "e2f495078f34460597aaa318690429de9c2dd52bc7ed219b503529f991e44bc8"
    assert root([r1], digest).hex() == "c1b18a91472a0c7282fb21fa923bf35369798f7b3a2e30b37f00d7a570033be0"
    assert root([r1, r2], digest).hex() == "940493277273b0f3383c4bd9ad71d87c5638e78612a1c500a99aaa74a761c545"
    assert root([record(txid, 0, 0x0102030405060709, 100000000, 1), r2], digest).hex() == "e7fa71dfa4c8663a54dcdadacb36f3803ce1784714fd43a07e806efecfe84ecb"
    data = [record(hashlib.sha256(struct.pack("<Q", i)).digest(), i % 8, i, i + 1) for i in range(N)]
    shuffled = data.copy()
    random.Random(20261214).shuffle(shuffled)
    changed = data.copy()
    k, p = changed[N // 2]
    changed[N // 2] = (k, p[:36] + struct.pack("<Q", N) + p[44:])
    results = []
    for profile in PROFILES:
        digest = hasher(profile)
        expected = root(data, digest)
        assert root(shuffled, digest) == expected
        assert root(changed, digest) != expected
        assert root(data[:-1], digest) != expected
        try:
            root(data + [data[0]], digest)
        except ValueError:
            pass
        else:
            raise AssertionError("duplicate accepted")
        times = []
        for _ in range(3):
            start = time.perf_counter()
            actual = root(shuffled, digest)
            assert actual == expected
            times.append((time.perf_counter() - start) * 1000)
        results.append(dict(profile=profile, root_bytes=len(expected), root=expected.hex(), median_ms=round(statistics.median(times), 3), min_ms=round(min(times), 3), max_ms=round(max(times), 3), checks=4))
    print(json.dumps(dict(records=N, repeats=3, t32_source_vectors=4, variants=results), indent=2))


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Synthetic ordered event commitment; not authorization, consensus, or data availability."""
import hashlib
import json
import struct
import time

N = 10000
DOMAIN = b"QaspaResearch/AppBatch/v1\0"
APP = b"game-demo"

def h(tag, data, app=APP):
    return hashlib.sha384(DOMAIN + struct.pack("<H", len(app)) + app + bytes([tag]) + data).digest()

def leaf(i, row, app=APP):
    return h(0, struct.pack("<QI", i, len(row)) + row, app)

def tree(rows, app=APP):
    if not rows:
        raise ValueError("empty batch")
    levels = [[leaf(i, r, app) for i, r in enumerate(rows)]]
    while len(levels[-1]) > 1:
        a = levels[-1]
        levels.append([h(1, a[i] + (a[i+1] if i+1 < len(a) else a[i]), app) for i in range(0, len(a), 2)])
    return h(2, struct.pack("<Q", len(rows)) + levels[-1][0], app), levels

def proof(levels, i):
    out = []
    for a in levels[:-1]:
        j = i ^ 1
        out.append(a[j] if j < len(a) else a[i])
        i //= 2
    return out

def verify(root, i, row, p, n, app=APP):
    if not 0 <= i < n:
        return False
    total = n
    x = leaf(i, row, app)
    for y in p:
        if n <= 1 or len(y) != 48:
            return False
        if i % 2 == 0 and i + 1 == n and x != y:
            return False
        x = h(1, y + x if i % 2 else x + y, app)
        i //= 2
        n = (n + 1) // 2
    return n == 1 and h(2, struct.pack("<Q", total) + x, app) == root

def main():
    rows = [struct.pack("<Q", i) + hashlib.sha256(struct.pack("<Q", i)).digest() + bytes(24) for i in range(N)]
    start = time.perf_counter()
    root, levels = tree(rows)
    ms = 1000 * (time.perf_counter() - start)
    positive = negative = 0
    for i in [0, 1, 127, 4999, 9999]:
        p = proof(levels, i)
        assert verify(root, i, rows[i], p, N)
        positive += 1
        bad = p.copy()
        bad[0] = bytes([bad[0][0] ^ 1]) + bad[0][1:]
        for args in [(i, rows[i][:-1] + b"\x01", p, N, APP), ((i+1)%N, rows[i], p, N, APP),
                     (i, rows[i], p[:-1], N, APP), (i, rows[i], bad, N, APP),
                     (i, rows[i], p, N+1, APP), (i, rows[i], p, N, b"different-app")]:
            assert not verify(root, *args)
            negative += 1
    print(json.dumps(dict(records=N, record_bytes=64, root=root.hex(), root_bytes=48,
                          proof_bytes=len(proof(levels, 9999))*48, positive=positive, negative=negative,
                          build_ms=round(ms, 3), scope="synthetic in-memory hashing only; no blockchain throughput or application validity claim"), indent=2))

if __name__ == "__main__":
    main()

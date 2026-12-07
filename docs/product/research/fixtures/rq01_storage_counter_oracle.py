#!/usr/bin/env python3
"""Independent logical-write oracle for pinned RQ01 RocksDB pilot; no disk timing."""
import hashlib
import json
import struct
from bisect import bisect_left
from collections import deque

PAIRS, BATCH, WIDTH, RECORD = 2048, 32, 288, 95


def key(i):
    tx = hashlib.blake2b(struct.pack('<Q', i), digest_size=32).digest()
    return int.from_bytes(tx + struct.pack('<I', i % 65537), 'big')


def base(meta):
    # 32 deletes + 32 full-record puts, shared inverse diff, current/root/height.
    return BATCH * (37 + 37 + RECORD) + 9 + 2 * BATCH * RECORD + (9 + meta) + (1 + meta) + 9


def oracle(n):
    initial = sorted(map(key, range(n)))
    ordered = initial.copy()
    live = set(initial)
    q = deque((True, k) for k in initial)
    q_put = q_del = prefix_events = fresh_branches = 0
    for offset in range(0, PAIRS, BATCH):
        rm = sorted(initial[(7919 * j) % n] for j in range(offset, offset + BATCH))
        ad = sorted(key(n + j) for j in range(offset, offset + BATCH))
        old_remaining = len(q)
        for k in rm:
            live.remove(k)
            q.append((False, k)); q_put += 1
            for _ in range(min(6, len(q))):
                e = q.popleft(); q_del += 1
                if old_remaining:
                    prefix_events += 1; old_remaining -= 1
                if e[0] and e[1] in live:
                    q.append(e); q_put += 1
            idx = bisect_left(ordered, k)
            assert ordered[idx] == k
            ordered.pop(idx)
        for k in ad:
            assert k not in live
            live.add(k); q.append((True, k)); q_put += 1
            ordered.insert(bisect_left(ordered, k), k)
        # Independent canonical-Patricia characterization: a branch at a bit
        # prefix exists iff both its halves are nonempty in the final sorted set.
        # A final branch is fresh iff its prefix contains at least one changed key.
        prefixes = set()
        for k in rm + ad:
            for bits in range(WIDTH):
                prefix = k >> (WIDTH - bits)
                if (bits, prefix) in prefixes:
                    continue
                step = 1 << (WIDTH - bits - 1)
                lo = prefix << (WIDTH - bits)
                mid, hi = lo + step, lo + 2 * step
                i = bisect_left(ordered, mid)
                if i and i < len(ordered) and ordered[i - 1] >= lo and ordered[i] < hi:
                    prefixes.add((bits, prefix))
        fresh_branches += len(prefixes)
        assert len(q) <= 2 * len(live)
    assert len(ordered) == len(live) == n
    assert set(ordered) == live
    blocks = PAIRS // BATCH
    puts = blocks * (BATCH + 4)
    deletes = PAIRS
    return dict(n=n, blocks=blocks, queue_event_puts=q_put, queue_event_deletes=q_del,
                original_prefix_events=prefix_events, patricia_fresh_branches=fresh_branches,
                patricia_fresh_leaves=PAIRS,
                mu=dict(logical_bytes=blocks * base(416), puts=puts, deletes=deletes),
                queue=dict(logical_bytes=blocks * base(144) + 58*q_put + 9*q_del + 49*prefix_events,
                           puts=puts+q_put, deletes=deletes+q_del),
                trie=dict(logical_bytes=blocks * base(80) + 148*fresh_branches + 145*PAIRS,
                          puts=puts+fresh_branches+PAIRS, deletes=deletes))


if __name__ == '__main__':
    if not __debug__:
        raise RuntimeError('assertions required')
    print(json.dumps({'schema': 1, 'rows': [oracle(n) for n in (10_000, 200_000, 1_000_000)]}, indent=2))

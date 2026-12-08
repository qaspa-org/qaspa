#!/usr/bin/env python3
"""Research-only, synthetic records. Not Qaspa consensus, native RocksDB or a PQ proof.
Run: python3 utxo_persistent_trie_spike.py > results.json
"""
from bisect import bisect_left
from collections import deque
from dataclasses import dataclass
from hashlib import blake2b
from random import Random
from struct import pack
from time import perf_counter
import json
import platform
import statistics
import sys

SEED = 20261207
BITS = 288  # Full 32-byte transaction ID + 4-byte output index.
TAG = b'Qaspa/RQ01/trie-spike/v1/'


class Meter:
    def __init__(self):
        self.reset()

    def reset(self):
        self.calls = self.bytes = 0

    def h(self, tag, data, size=48):
        payload = TAG + tag + data
        self.calls += 1
        self.bytes += len(payload)
        return blake2b(payload, digest_size=size).digest()


def record(i, daa=None):
    # Source-shaped encoding, NOT a valid transaction or normative new format.
    txid = blake2b(pack('<Q', i), digest_size=32).digest()
    script = blake2b(b'synthetic-script' + txid, digest_size=32).digest()
    return txid + pack('<IQQBHQ', i % 65537, i if daa is None else daa,
                       1000 + i % 100, i % 11 == 0, 1, len(script)) + script


def key(rec):
    return int.from_bytes(rec[:36], 'big')


@dataclass(frozen=True, slots=True)
class Node:
    key: int
    bit: int
    digest: bytes
    generation: int
    left: object = None
    right: object = None
    record: bytes = b''


class Trie:
    """Canonical binary crit-bit tree; immutable path-copy nodes, not JMT."""
    def __init__(self):
        self.m = Meter()
        self.gen = 0
        self.empty = self.m.h(b'empty', b'')

    def leaf(self, rec):
        return Node(key(rec), -1, self.m.h(b'leaf', rec), self.gen, record=rec)

    def branch(self, bit, left, right):
        assert left.bit < bit and right.bit < bit
        assert not ((left.key >> bit) & 1) and ((right.key >> bit) & 1)
        return Node(left.key, bit, self.m.h(b'branch', pack('>H', bit) + left.digest + right.digest),
                    self.gen, left, right)

    def put(self, n, leaf):
        if n is None:
            return leaf
        bit = (n.key ^ leaf.key).bit_length() - 1
        if bit > n.bit:
            return self.branch(bit, n, leaf) if (leaf.key >> bit) & 1 else self.branch(bit, leaf, n)
        assert n.bit >= 0, 'duplicate outpoint'
        if (leaf.key >> n.bit) & 1:
            return self.branch(n.bit, n.left, self.put(n.right, leaf))
        return self.branch(n.bit, self.put(n.left, leaf), n.right)

    def remove(self, n, rec):
        assert n is not None
        k = key(rec)
        if n.bit == -1:
            assert n.record == rec
            return None
        if (k >> n.bit) & 1:
            child = self.remove(n.right, rec)
            return n.left if child is None else self.branch(n.bit, n.left, child)
        child = self.remove(n.left, rec)
        return n.right if child is None else self.branch(n.bit, child, n.right)

    def build(self, records):
        # Independent canonical shape from a sorted key array, not put().
        records = sorted(records, key=key)
        ks = [key(r) for r in records]
        assert len(set(ks)) == len(ks)

        def walk(a, b):
            if a == b:
                return None
            if b == a + 1:
                return self.leaf(records[a])
            bit = (ks[a] ^ ks[b - 1]).bit_length() - 1
            threshold = ((ks[a] >> bit) + 1) << bit
            mid = bisect_left(ks, threshold, a, b)
            assert a < mid < b
            return self.branch(bit, walk(a, mid), walk(mid, b))

        return walk(0, len(ks))

    def root(self, n):
        return self.m.h(b'trie-root', self.empty if n is None else n.digest, 32)

    def apply(self, n, removes, adds):
        self.gen += 1
        for rec in sorted(removes, key=key):
            n = self.remove(n, rec)
        for rec in sorted(adds, key=key):
            n = self.put(n, self.leaf(rec))
        return n

    def retained_new(self, n):
        if n is None or n.generation != self.gen:
            return 0
        return 1 + self.retained_new(n.left) + self.retained_new(n.right)

    def entries(self, n):
        if n is not None:
            if n.bit == -1:
                yield n.record
            else:
                yield from self.entries(n.left)
                yield from self.entries(n.right)


class Queue:
    def __init__(self):
        self.m = Meter()
        self.head = self.tail = self.m.h(b'queue-init', b'')
        self.events = deque()
        self.live = {}
        self.live_digests = set()
        self.pushes = self.pops = 0

    def append(self, event):
        self.events.append(event)
        self.tail = self.m.h(b'link', self.tail + event)
        self.pushes += 1

    def apply(self, removes, adds):
        for rec in sorted(removes, key=key):
            d = self.m.h(b'record', rec)
            assert self.live.pop(key(rec)) == d
            self.live_digests.remove(d)
            self.append(b'\x00' + d)
            for _ in range(min(6, len(self.events))):
                e = self.events.popleft()
                self.head = self.m.h(b'link', self.head + e)
                self.pops += 1
                if e[0] and e[1:] in self.live_digests:
                    self.append(e)
        for rec in sorted(adds, key=key):
            d = self.m.h(b'record', rec)
            assert key(rec) not in self.live and d not in self.live_digests
            self.live[key(rec)] = d
            self.live_digests.add(d)
            self.append(b'\x01' + d)
        assert len(self.events) <= 2 * len(self.live) + 2

    def root(self):
        return self.m.h(b'queue-root', self.head + pack('>Q', len(self.events)) + self.tail, 32)

    def copy(self):
        q = Queue()
        q.head, q.tail = self.head, self.tail
        q.events, q.live, q.live_digests = deque(self.events), self.live.copy(), self.live_digests.copy()
        q.m.reset()
        return q

    def verify(self, records):
        h, last = self.head, {}
        for e in self.events:
            h = self.m.h(b'link', h + e)
            last[e[1:]] = e[0]
        assert h == self.tail
        expected = {key(r): self.m.h(b'record', r) for r in records}
        assert expected == self.live
        assert set(expected.values()) == self.live_digests == {d for d, sign in last.items() if sign}


def semantics():
    a, b, c = [record(i) for i in range(3)]
    b2 = record(1, daa=987654)
    assert key(b) == key(b2) and b != b2
    t, q = Trie(), Queue()
    base = t.build([a, b]); q.apply([], [a, b]); qr = q.root()
    # The two branches share one parent, but replace one record's DAA metadata.
    ta = t.apply(base, [b], [b2]); qa = q.copy(); qa.apply([b], [b2])
    tb = t.apply(base, [a], [c]); qb = q.copy(); qb.apply([a], [c])
    assert t.root(ta) == t.root(t.build([a, b2]))
    assert t.root(tb) == t.root(t.build([b, c]))
    assert t.root(ta) != t.root(base)
    qa.verify([a, b2]); qb.verify([b, c]); q.verify([a, b])
    assert q.root() == qr and set(t.entries(base)) == {a, b}
    # Applying inverse net changes is not an exact queue rollback.
    ta_back = t.apply(ta, [b2], [b]); qa.apply([b2], [b])
    assert t.root(ta_back) == t.root(base)
    qa.verify([a, b]); assert qa.root() != qr
    # Replaying from the actual parent works, even after another branch is evaluated.
    replay = q.copy(); replay.apply([a], [c]); assert replay.root() == qb.root()
    # A canonical tree can be rebuilt from a shuffled set and from a full drain.
    x = None
    for r in [c, a, b]:
        x = t.apply(x, [], [r])
    assert t.root(x) == t.root(t.build([b, c, a]))
    for r in [b, a, c]:
        x = t.apply(x, [r], [])
    assert x is None
    return dict(branch_replay=True, daa_metadata_bound=True, inverse_net_diff_restores_tree=True,
                inverse_net_diff_does_not_restore_queue=True, canonical_rebuild=True, full_drain=True)


def bench(n, mode, pairs=2048, batch=32):
    assert pairs <= n
    initial = sorted((record(i) for i in range(n)), key=key)
    rng = Random(SEED)
    indices = (rng.sample(range(n), pairs) if mode == 'random' else
               list(range(pairs)) if mode == 'oldest' else list(range(n - pairs, n)))
    removed = [initial[i] for i in indices]
    added = [record(n + i) for i in range(pairs)]
    blocks = [(removed[i:i + batch], added[i:i + batch]) for i in range(0, pairs, batch)]
    expected = (set(initial) - set(removed)) | set(added)
    t, q = Trie(), Queue()
    root = t.build(initial); q.apply([], initial)
    t.m.reset(); q.m.reset(); q.pushes = q.pops = 0
    timings, retained, calls = [], 0, 0
    for rm, ad in blocks:
        start = perf_counter(); root = t.apply(root, rm, ad); t.root(root)
        timings.append(perf_counter() - start)
        retained += t.retained_new(root)
    calls = t.m.calls
    tree_result = dict(hashes=calls, hashed_bytes=t.m.bytes, seconds=round(sum(timings), 6),
                       p50_ms=round(statistics.median(timings)*1000, 4),
                       p95_ms=round(sorted(timings)[(len(timings)*95-1)//100]*1000, 4),
                       retained_new_nodes_per_block_sum=retained)
    timings = []
    for rm, ad in blocks:
        start = perf_counter(); q.apply(rm, ad); q.root()
        timings.append(perf_counter() - start)
    queue_result = dict(hashes=q.m.calls, hashed_bytes=q.m.bytes, seconds=round(sum(timings), 6),
                        p50_ms=round(statistics.median(timings)*1000, 4),
                        p95_ms=round(sorted(timings)[(len(timings)*95-1)//100]*1000, 4),
                        pushes=q.pushes, pops=q.pops, final_events=len(q.events))
    # Untimed oracle and independent full rebuild. Never count them as update work.
    assert set(t.entries(root)) == expected
    assert t.root(root) == t.root(t.build(expected))
    q.verify(expected)
    return dict(n=n, mode=mode, pairs=pairs, batch=batch, blocks=len(blocks),
                tree=tree_result, queue=queue_result, oracle='PASS')


if __name__ == '__main__':
    if not __debug__:
        raise RuntimeError('Run without -O; assertions are required')
    print(json.dumps(dict(python=sys.version.split()[0], platform=platform.machine(), seed=SEED,
                          semantics=semantics(), benchmarks=[bench(10000, 'oldest'),
                          bench(10000, 'newest'), bench(10000, 'random', batch=1),
                          bench(10000, 'random'), bench(200000, 'random')]), indent=2))

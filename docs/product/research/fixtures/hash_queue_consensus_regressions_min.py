#!/usr/bin/env python3
"""Research-only hash queue consensus-semantics regression, no Qaspa node.

python3 docs/product/research/fixtures/hash_queue_consensus_regressions_min.py
Synthetic 8-byte UTXOs and BLAKE2b tags. This does NOT implement the exact
Kaspa canonical format, selected-parent ordering, RocksDB, or quantum security.
"""
from collections import deque
from hashlib import blake2b
from random import Random
from struct import pack


def h(tag, body, size=48):
    return blake2b(tag + body, digest_size=size).digest()


def record(key, value):
    return h(b'toy/record', pack('>Q', key) + value)


def event_bytes(event):
    sign, key, digest = event
    return (b'+' if sign else b'-') + digest


class Queue:
    def __init__(self):
        self.head = self.tail = h(b'toy/init', b'')
        self.events = deque()
        self.live = {}

    def _step(self, old, event):
        return h(b'toy/link', old + event_bytes(event))

    def append(self, event):
        self.events.append(event)
        self.tail = self._step(self.tail, event)

    def create(self, key, value):
        assert key not in self.live
        self.live[key] = value
        self.append((True, key, record(key, value)))

    def spend(self, key):
        value = self.live.pop(key)
        self.append((False, key, record(key, value)))
        for _ in range(min(6, len(self.events))):
            ev = self.events.popleft()
            self.head = self._step(self.head, ev)
            if ev[0] and ev[1] in self.live:
                self.append(ev)

    def root(self):
        return h(b'toy/root', self.head + pack('>Q', len(self.events)) + self.tail, 32)

    def check(self):
        tail, last = self.head, {}
        for event in self.events:
            tail = self._step(tail, event)
            last[event[1]] = event[0]
        assert tail == self.tail
        assert {key for key, sign in last.items() if sign} == set(self.live)
        assert len(self.events) <= 2 * len(self.live) + 2


def canonical_set_commitment(live):
    payload = b''.join(pack('>Q', k) + pack('>Q', len(v)) + v
                       for k, v in sorted(live.items()))
    return h(b'toy/canonical-set', payload, 32)


def run():
    genesis = Queue()
    initially_empty = genesis.root()
    genesis.create(10, b'x')
    genesis.spend(10)
    genesis.check()
    assert not genesis.events and not genesis.live
    assert genesis.head == genesis.tail
    assert genesis.root() != initially_empty
    assert canonical_set_commitment(genesis.live) == canonical_set_commitment({})

    original = Queue()
    for key in range(6):
        original.create(key, b'12345678')
    from copy import deepcopy
    sequential, batched = deepcopy(original), deepcopy(original)
    sequential.spend(0)
    sequential.spend(1)
    # Alternative consensus *rule*: append both minus events, then clean 12.
    for key in (0, 1):
        value = batched.live.pop(key)
        batched.append((False, key, record(key, value)))
    for _ in range(min(12, len(batched.events))):
        ev = batched.events.popleft()
        batched.head = batched._step(batched.head, ev)
        if ev[0] and ev[1] in batched.live:
            batched.append(ev)
    sequential.check()
    batched.check()
    assert sequential.live == batched.live
    assert canonical_set_commitment(sequential.live) == canonical_set_commitment(batched.live)
    assert (len(sequential.events), len(batched.events)) == (5, 4)
    assert sequential.root() != batched.root()

    random = Random(20261207)
    q = Queue()
    next_key = 0
    for step in range(5000):
        if not q.live or random.random() < 0.55:
            q.create(next_key, pack('>Q', next_key))
            next_key += 1
        else:
            key = random.choice(sorted(q.live))
            q.spend(key)
        if step % 97 == 0:
            q.check()
    q.check()
    print('PASS: 5,000 random operations, independent last-sign reconstruction, 2N+2 bound')
    print('PASS: empty after spend has history-dependent queue root')
    print('PASS: 6 coins / 2 spends: same live set, 5 vs 4 events, different roots')
    print('LIMIT: not canonical Kaspa encoding, native consensus, real storage, or crypto audit')


if __name__ == '__main__':
    run()

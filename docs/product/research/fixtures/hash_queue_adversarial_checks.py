#!/usr/bin/env python3
"""Independent symbolic hash-queue adversarial checks. NOT a crypto/consensus proof.

Finite-state exhaustive transition exploration to depth 14, bounded randomized
creation/spend/drain streams, and newest-first in-memory batch hash link check.
Uses simplified unique integer outpoints; NOT Kaspa canonical UTXO encoding,
selected-parent BlockDAG, RocksDB, actual pruning snapshot or Rust binaries.
Run: python3 docs/product/research/fixtures/hash_queue_adversarial_checks.py
"""
from collections import deque
from hashlib import sha384
from random import Random

INIT = sha384(b"Qaspa/toy/init").digest()


def link(h, e):
    op, key = e
    return sha384(b"Qaspa/toy/link" + h + bytes([1 if op else 0]) + key.to_bytes(8, "little")).digest()


def apply(queue, live, next_id, action):
    q = deque(queue)
    alive = set(live)
    if action is None:
        k = next_id
        next_id += 1
        alive.add(k)
        q.append((True, k))
    else:
        assert action in alive
        alive.remove(action)
        q.append((False, action))
        for _ in range(min(6, len(q))):
            op, k = q.popleft()
            if op and k in alive:
                q.append((True, k))
    return tuple(q), frozenset(alive), next_id


def verify(q, live):
    last = {}
    for op, key in q:
        last[key] = op
    recovered = frozenset(k for k, is_live in last.items() if is_live)
    assert recovered == live, (recovered, live)
    assert len(q) <= 2 * len(live) + 2, (len(q), len(live))


def exhaustive(depth=14):
    layer = {((), frozenset(), 0)}
    states = transitions = 0
    peak = 0.0
    for t in range(depth + 1):
        new_layer = set()
        for q, live, nxt in layer:
            states += 1
            verify(q, live)
            peak = max(peak, len(q) / (2 * len(live) + 2))
            if t == depth:
                continue
            for a in [None] + sorted(live):
                transitions += 1
                new_layer.add(apply(q, live, nxt, a))
        layer = new_layer
    return {"depth": depth, "states_checked": states, "transitions": transitions,
            "max_occupancy_ratio": round(peak, 6)}


def adversarial(cycles=5, steps_per_cycle=2500):
    rng = Random(20261207)
    observations = []
    for mode in ("newest", "oldest", "alternating", "random"):
        q, live, nxt = (), frozenset(), 0
        peak = 0.0
        for _ in range(cycles):
            for i in range(steps_per_cycle):
                if not live or i % 5 in (0, 1, 2):
                    action = None
                elif mode == "newest":
                    action = max(live)
                elif mode == "oldest":
                    action = min(live)
                elif mode == "alternating":
                    action = max(live) if i % 2 else min(live)
                else:
                    action = rng.choice(sorted(live))
                q, live, nxt = apply(q, live, nxt, action)
                verify(q, live)
                peak = max(peak, len(q) / (2 * len(live) + 2))
            for k in tuple(sorted(live)):
                q, live, nxt = apply(q, live, nxt, k)
                verify(q, live)
                peak = max(peak, len(q) / (2 * len(live) + 2))
        observations.append({"mode": mode, "cycles": cycles, "live": len(live),
                             "queued": len(q), "max_ratio": round(peak, 6)})
    return observations


def batch_sanity():
    q, live, nxt = (), frozenset(), 0
    for action in ([None] * 20 + [0, 1, 2] + [None] * 6 + [3, 4] + [None] * 3):
        if action is not None:
            assert action in live
        q, live, nxt = apply(q, live, nxt, action)
    head = INIT
    tail = head
    for e in q:
        tail = link(tail, e)
    indices = list(range(0, len(q), 4))
    starts = {}
    h = head
    for i, e in enumerate(q):
        if i in indices:
            starts[i] = h
        h = link(h, e)
    expected_tail = tail
    for i in reversed(indices):
        h = starts[i]
        for e in q[i:i + 4]:
            h = link(h, e)
        assert h == expected_tail
        expected_tail = starts[i]
    assert expected_tail == head
    if q:
        corrupt = list(q)
        corrupt[-1] = (True, 999999)
        h = starts[indices[-1]]
        for e in corrupt[indices[-1]:]:
            h = link(h, e)
        assert h != tail
    return {"events": len(q), "batches": len(indices), "tampered_last_event_rejected": True}


if __name__ == "__main__":
    print("exhaustive", exhaustive())
    print("adversarial", adversarial())
    print("snapshot", batch_sanity())

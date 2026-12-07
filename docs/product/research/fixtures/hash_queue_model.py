#!/usr/bin/env python3
"""Independent toy bookkeeping model; NOT Kaspa canonical encoding or a security proof.

Uses SHA-384 link hash; 100,000 reproducible pseudorandom create/spend operations.
Verifies the queue-root chaining, live-set reconstruction, 2*N+2 bound,
and demonstrates that event order changes roots even when final sets match.
Run: python3 docs/product/research/fixtures/hash_queue_model.py
"""
from collections import deque
from hashlib import sha384
from random import Random
import struct

SEED = 20261207
OPERATIONS = 100_000
INIT = sha384(b"Qaspa/toy/hashqueue/init").digest()
LINK_TAG = b"Qaspa/toy/hashqueue/link"
ROOT_TAG = b"Qaspa/toy/hashqueue/root"


def event_bytes(event):
    is_creation, outpoint = event
    return (b"\x01" if is_creation else b"\x00") + outpoint.to_bytes(8, "big")


def chain_hash(previous, event):
    return sha384(LINK_TAG + previous + event_bytes(event)).digest()


def root_for_creation_order(order):
    tail = INIT
    for outpoint in order:
        tail = chain_hash(tail, (True, outpoint))
    return sha384(ROOT_TAG + INIT + struct.pack(">Q", len(order)) + tail).digest()


def run():
    rng = Random(SEED)
    queue = deque()
    live = {}
    head = tail = INIT
    next_outpoint = 0
    created = spent = link_hashes = checkpoints = 0
    max_queue_ratio = 0.0

    def link(previous, event):
        nonlocal link_hashes
        link_hashes += 1
        return chain_hash(previous, event)

    def check():
        nonlocal checkpoints
        recomputed = head
        for event in queue:
            recomputed = link(recomputed, event)
        assert recomputed == tail, "chain link mismatch"
        last_sign = {}
        for is_creation, outpoint in queue:
            last_sign[outpoint] = is_creation
        assert {x for x, alive in last_sign.items() if alive} == set(live), "live set mismatch"
        assert len(queue) <= 2 * len(live) + 2, "queue size bound exceeded"
        checkpoints += 1

    for step in range(OPERATIONS):
        if not live or rng.random() < 0.552:
            outpoint = next_outpoint
            next_outpoint += 1
            live[outpoint] = True
            event = (True, outpoint)
            queue.append(event)
            tail = link(tail, event)
            created += 1
        else:
            # Deliberately simple O(N) research oracle, not a production UTXO index.
            outpoint = rng.choice(tuple(live))
            del live[outpoint]
            event = (False, outpoint)
            queue.append(event)
            tail = link(tail, event)
            spent += 1
            for _ in range(min(6, len(queue))):
                oldest = queue.popleft()
                head = link(head, oldest)
                if oldest[0] and oldest[1] in live:
                    queue.append(oldest)
                    tail = link(tail, oldest)
        max_queue_ratio = max(max_queue_ratio, len(queue) / max(1, (2 * len(live) + 2)))
        if step % 1000 == 0 or step == OPERATIONS - 1:
            check()

    assert root_for_creation_order((1, 2, 3)) != root_for_creation_order((3, 2, 1))
    return dict(seed=SEED, operations=OPERATIONS, created=created, spent=spent,
                live=len(live), queued=len(queue), hash_calls_including_verification=link_hashes,
                checkpoints=checkpoints, max_bound_ratio=round(max_queue_ratio, 6),
                different_order_same_set_different_root=True)


if __name__ == "__main__":
    print(run())

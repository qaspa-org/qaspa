#!/usr/bin/env python3
"""Research-only inverse journal and branch replay; no RocksDB, no GHOSTDAG.
Run beside utxo_persistent_trie_spike.py. Uses synthetic records only.
"""
from collections import deque
from random import Random
import json
from utxo_persistent_trie_spike import Queue, Trie, record, key, SEED


class JournalDeque(deque):
    def __init__(self, events=()):
        super().__init__(events)
        self.ops = []

    def append(self, event):
        super().append(event)
        self.ops.append((True, event))

    def popleft(self):
        event = super().popleft()
        self.ops.append((False, event))
        return event


def apply(q, removes, adds):
    old_head, old_tail = q.head, q.tail
    assert not q.events.ops
    q.apply(removes, adds)
    ops, q.events.ops = q.events.ops, []
    return old_head, old_tail, removes, adds, ops


def undo(q, journal):
    head, tail, removes, adds, ops = journal
    for pushed, event in reversed(ops):
        if pushed:
            assert deque.pop(q.events) == event
        else:
            deque.appendleft(q.events, event)
    for rec in adds:
        d = q.live.pop(key(rec))
        q.live_digests.remove(d)
    for rec in removes:
        d = q.m.h(b'record', rec)
        assert key(rec) not in q.live and d not in q.live_digests
        q.live[key(rec)] = d
        q.live_digests.add(d)
    q.head, q.tail = head, tail
    assert not q.events.ops


def snapshot(q):
    return q.head, q.tail, tuple(q.events), q.live.copy(), q.live_digests.copy()


def run():
    initial = [record(i) for i in range(256)]
    q, t = Queue(), Trie()
    q.apply([], initial); q.events = JournalDeque(q.events)
    base, base_tree = snapshot(q), t.build(initial)
    base_root = q.root()
    depth = 1000

    def branch(seed, start, expected_roots=None):
        rng = Random(seed)
        live = initial.copy()
        node = base_tree
        journals, roots = [], []
        for i in range(depth):
            pos = rng.randrange(len(live)); old = live[pos]
            # A small number of updates replace DAA metadata of the same outpoint.
            new = record(start + i) if i % 7 else old[:36] + (start+i).to_bytes(8, 'little') + old[44:]
            live[pos] = new
            journals.append(apply(q, [old], [new]))
            node = t.apply(node, [old], [new])
            roots.append((q.root(), t.root(node)))
            if i + 1 in (1, 100, depth):
                q.verify(live)
                assert set(t.entries(node)) == set(live)
                assert t.root(node) == t.root(t.build(live))
        if expected_roots is not None:
            assert roots == expected_roots
        # The old immutable parent is not changed by either branch.
        assert set(t.entries(base_tree)) == set(initial)
        operations = sum(len(j[-1]) for j in journals)
        for i, journal in reversed(list(enumerate(journals))):
            undo(q, journal)
            assert q.root() == (base_root if i == 0 else roots[i-1][0])
        assert snapshot(q) == base
        q.verify(initial)
        return roots, operations

    a, ops_a = branch(SEED, 10000)
    b, ops_b = branch(SEED+1, 20000)
    assert a[-1] != b[-1]
    _, ops_replay = branch(SEED, 10000, a)
    return dict(seed=SEED, depth=depth, forward_blocks=3*depth, rollback_blocks=3*depth,
                journal_events=[ops_a, ops_b, ops_replay], exact_parent_restored=True,
                exact_root_at_every_undo=True, exact_branch_replay=True,
                full_set_checkpoints=[1, 100, 1000], result='PASS')


if __name__ == '__main__':
    if not __debug__:
        raise RuntimeError('Run without -O')
    print(json.dumps(run(), indent=2))

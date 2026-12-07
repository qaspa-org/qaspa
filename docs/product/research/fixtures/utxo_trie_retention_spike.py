#!/usr/bin/env python3
"""RQ01 synthetic immutable content-addressed Patricia version retention.
Models exact incoming-edge/root references, not RocksDB or consensus.
"""
from collections import Counter
from hashlib import blake2b
from random import Random
from struct import pack
import json
import platform
from time import perf_counter
from utxo_persistent_trie_spike import Trie, record, key, TAG, SEED


class Store:
    def __init__(self):
        self.nodes = {}
        self.refs = Counter()
        self.roots = {}
        self.created = self.deleted = self.reused = 0
        self.bytes = self.peak_bytes = self.peak_nodes = 0
        self.max_cascade = 0

    @staticmethod
    def payload(node):
        return (b'L'+node.record if node.bit == -1 else
                b'B'+pack('>H', node.bit)+node.left.digest+node.right.digest)

    @staticmethod
    def children(value):
        return (value[3:51], value[51:99]) if value[:1] == b'B' else ()

    @staticmethod
    def size(value):
        return 48 + 8 + len(value)  # digest key + hypothetical u64 refcount + payload

    def insert(self, node):
        if node is None:
            return None
        d = node.digest
        value = self.payload(node)
        if d in self.nodes:
            assert self.nodes[d] == value
            self.reused += 1
            return d
        if node.bit >= 0:
            for child in (node.left, node.right):
                self.refs[self.insert(child)] += 1
        self.nodes[d] = value
        self.bytes += self.size(value)
        self.created += 1
        return d

    def pin(self, name, node):
        assert name not in self.roots
        d = self.insert(node)
        self.roots[name] = d
        if d is not None:
            self.refs[d] += 1
        self.peak_bytes = max(self.peak_bytes, self.bytes)
        self.peak_nodes = max(self.peak_nodes, len(self.nodes))

    def unpin(self, name):
        d = self.roots.pop(name)
        work = [] if d is None else [d]
        removed = 0
        while work:
            d = work.pop()
            assert self.refs[d] > 0
            self.refs[d] -= 1
            if self.refs[d]:
                continue
            del self.refs[d]
            value = self.nodes.pop(d)
            self.bytes -= self.size(value)
            work.extend(self.children(value))
            self.deleted += 1
            removed += 1
        self.max_cascade = max(self.max_cascade, removed)
        return removed

    def audit(self):
        # Independent reachability/edge-count walk from all named roots.
        counts, seen, work = Counter(), set(), []
        for d in self.roots.values():
            if d is not None:
                counts[d] += 1
                work.append(d)
        while work:
            d = work.pop()
            if d in seen:
                continue
            seen.add(d)
            v = self.nodes[d]
            tag = b'leaf' if v[:1] == b'L' else b'branch'
            assert blake2b(TAG+tag+v[1:], digest_size=48).digest() == d
            for child in self.children(v):
                counts[child] += 1
                work.append(child)
        assert seen == set(self.nodes) and counts == self.refs
        assert self.bytes == sum(self.size(v) for v in self.nodes.values())
        assert self.created - self.deleted == len(self.nodes)


def run(n, depth, batch, window):
    start = perf_counter()
    rng = Random(SEED)
    t = Trie(); store = Store(); base = [record(i) for i in range(n)]
    initial = t.build(base); store.pin('base', initial); store.audit()
    baseline = store.bytes
    branch_data = {}
    audits = 1
    store.pin('reader', initial)
    assert store.bytes == baseline
    for label in ('A','B'):
        node = initial; live = base.copy(); history = []
        for height in range(1, depth+1):
            rm, ad = [], []
            for j, pos in enumerate(rng.sample(range(n), batch)):
                old = live[pos]
                i = n+(0 if label == 'A' else depth*batch)+((height-1)*batch+j)
                new = old[:36]+pack('<Q', i)+old[44:] if j % 7 == 0 else record(i)
                live[pos] = new; rm.append(old); ad.append(new)
            node = t.apply(node, rm, ad)
            name = f'{label}/{height}'; before = store.created
            store.pin(name, node)
            history.append(store.created-before)
            if height > window:
                store.unpin(f'{label}/{height-window}')
            if height in {1, depth, min(100,depth)}:
                assert t.root(node) == t.root(t.build(live))
                assert set(t.entries(node)) == set(live)
                store.audit(); audits += 1
        branch_data[label] = (node, live, history)
    a, al, ah = branch_data['A']; b, bl, bh = branch_data['B']
    assert t.root(a) != t.root(b)
    # Independently allocated equal state shares all persisted nodes.
    before = store.created; store.pin('alias', t.build(bl)); assert store.created == before
    store.audit(); audits += 1
    two_branches = store.bytes
    # Reorg to B, retire A roots; B and the reader pin remain independently valid.
    for h in range(max(1,depth-window+1),depth+1): store.unpin(f'A/{h}')
    store.audit(); audits += 1
    after_reorg = store.bytes
    store.unpin('base'); assert store.roots['reader'] == initial.digest
    store.audit(); audits += 1
    before_reader_release = store.bytes; store.unpin('reader')
    reader_reclaimed = before_reader_release-store.bytes
    for h in range(max(1,depth-window+1),depth): store.unpin(f'B/{h}')
    store.unpin('alias'); store.audit(); audits += 1
    tip_only = store.bytes
    assert set(t.entries(b)) == set(bl) and store.roots[f'B/{depth}'] == b.digest
    assert len(store.nodes) == 2*n-1
    store.unpin(f'B/{depth}'); store.audit(); audits += 1
    assert not store.nodes and not store.refs and not store.roots and store.bytes == 0
    return dict(n=n, depth_per_branch=depth, pairs_per_block=batch, window=window,
                blocks=2*depth, audits=audits, base_logical_bytes=baseline,
                peak_logical_bytes=store.peak_bytes, peak_nodes=store.peak_nodes,
                two_branches_bytes=two_branches, after_reorg_bytes=after_reorg,
                reader_release_reclaimed_bytes=reader_reclaimed, tip_only_bytes=tip_only,
                created_nodes=store.created, deleted_nodes=store.deleted,
                max_single_gc_nodes=store.max_cascade,
                mean_new_nodes_per_block=round(sum(ah+bh)/(2*depth),3),
                max_new_nodes_per_block=max(ah+bh), alias_new_nodes=0,
                final_nodes=len(store.nodes), elapsed_s=round(perf_counter()-start,3),result='PASS')


if __name__ == '__main__':
    if not __debug__: raise RuntimeError('assertions required')
    print(json.dumps(dict(seed=SEED,python=platform.python_version(),
                          cases=[run(*c) for c in [(10000,1000,1,100),(10000,100,32,100),(100000,128,32,128)]]),indent=2))

#!/usr/bin/env python3
"""RQ01 checkpoint-vs-all-version retention, synthetic selected-parent branches only."""
import json
from random import Random
from struct import pack
from time import perf_counter
from utxo_persistent_trie_spike import Trie, record, SEED
from utxo_trie_retention_spike import Store

N, DEPTH, BATCH = 10000, 256, 32


def workload():
    base = [record(i) for i in range(N)]
    rng = Random(SEED)
    branches = []
    for branch in range(2):
        live = base.copy(); changes = []
        for height in range(DEPTH):
            rm, ad = [], []
            for j, pos in enumerate(rng.sample(range(N), BATCH)):
                old = live[pos]; i = N+(branch*DEPTH+height)*BATCH+j
                new = old[:36]+pack('<Q', i)+old[44:] if j % 7 == 0 else record(i)
                live[pos] = new; rm.append(old); ad.append(new)
            changes.append((rm, ad))
        branches.append(changes)
    return base, branches


def run(interval, base, branches):
    t, store = Trie(), Store()
    initial = t.build(base); store.pin('base', initial)
    checks = [{0: initial}, {0: initial}]
    roots = [[t.root(initial)], [t.root(initial)]]
    start = perf_counter()
    for b, changes in enumerate(branches):
        node = initial
        for h, (rm,ad) in enumerate(changes, 1):
            node = t.apply(node,rm,ad); roots[b].append(t.root(node))
            if h % interval == 0 or h == DEPTH:
                checks[b][h] = node; store.pin(f'{b}/{h}', node)
    store.audit()
    build_ms = (perf_counter()-start)*1000
    retained = store.bytes
    # Every scheme has the same exact root list, parent relation and full diff.
    # Full record diffs here are conservative; not additional production store estimates.
    diff_bytes = sum(sum(map(len, rm))+sum(map(len, ad)) for changes in branches for rm,ad in changes)
    root_parent_bytes = 64*2*DEPTH
    heights = [1,2,15,16,17,63,64,65,100,127,128,129,200,255,256]
    queries = [(b,h) for b in range(2) for h in heights]
    rng = Random(SEED+1)
    queries += [(rng.randrange(2),rng.randrange(1,DEPTH+1)) for _ in range(32)]
    steps = []; start = perf_counter()
    for b,h in queries:
        cp = max(i for i in checks[b] if i <= h)
        node = checks[b][cp]
        assert t.root(node)==roots[b][cp]
        for k in range(cp+1,h+1):
            node = t.apply(node,*branches[b][k-1])
            assert t.root(node)==roots[b][k]
        assert t.root(node)==roots[b][h]
        steps.append(h-cp)
    replay_ms=(perf_counter()-start)*1000
    for name in list(store.roots): store.unpin(name)
    store.audit(); assert not store.nodes
    return dict(interval=interval,checkpoint_roots=sum(len(c)-1 for c in checks)+1,
                trie_logical_bytes=retained,full_diff_payload_bytes=diff_bytes,
                root_parent_payload_bytes=root_parent_bytes,queries=len(queries),
                replayed_blocks=sum(steps),max_replay_blocks=max(steps),
                replay_ms=round(replay_ms,3),build_ms=round(build_ms,3),result='PASS'), roots


if __name__=='__main__':
    if not __debug__: raise RuntimeError('assertions required')
    base,branches=workload(); reference=None; rows=[]
    for interval in (1,16,64,128):
        result, roots=run(interval,base,branches)
        if reference is None: reference=roots
        else: assert reference==roots
        rows.append(result)
    print(json.dumps(dict(seed=SEED,n=N,depth_per_branch=DEPTH,pairs_per_block=BATCH,cases=rows),indent=2))

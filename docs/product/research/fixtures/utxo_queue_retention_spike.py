#!/usr/bin/env python3
"""RQ01 exact inverse queue journal payload, matching synthetic trie workload.
Not a persistence schema, real DAG, or implementation performance claim.
"""
from random import Random
from struct import pack
from time import perf_counter
import json
import platform
from utxo_persistent_trie_spike import Queue, record, SEED
from utxo_queue_journal_spike import JournalDeque, apply, undo, snapshot


def run(n, depth, batch):
    start = perf_counter()
    rng = Random(SEED)
    base = [record(i) for i in range(n)]
    q = Queue(); q.apply([], base); q.events = JournalDeque(q.events)
    initial = snapshot(q); base_root = q.root()
    # Explicit illustrative payload: previous head+tail (96B), op count (8B),
    # operation flag (1B) + event (49B). Full remove/add records are common diffs.
    base_events = 104+49*len(q.events)
    journal_bytes = diff_bytes = total_ops = 0
    max_journal = max_events = checkpoint_checks = 0
    rows = []
    for b in range(2):
        live = base.copy(); journals = []; roots = [base_root]; ops = []
        for height in range(1, depth+1):
            rm, ad = [], []
            for j, pos in enumerate(rng.sample(range(n), batch)):
                old = live[pos]; i = n+b*depth*batch+(height-1)*batch+j
                new = old[:36]+pack('<Q', i)+old[44:] if j % 7 == 0 else record(i)
                live[pos] = new; rm.append(old); ad.append(new)
            journal = apply(q, rm, ad); journals.append(journal); roots.append(q.root())
            count = len(journal[-1]); ops.append(count); total_ops += count
            size = 104+50*count
            journal_bytes += size; max_journal = max(max_journal,size)
            diff_bytes += sum(map(len,rm))+sum(map(len,ad))
            max_events = max(max_events,len(q.events))
            if height in {1,min(100,depth),depth}:
                q.verify(live); checkpoint_checks += 1
        end = snapshot(q); tip_events = len(q.events)
        for h in range(depth,0,-1):
            undo(q,journals[h-1]); assert q.root()==roots[h-1]
        assert snapshot(q)==initial; q.verify(base); checkpoint_checks += 1
        # Forward replay of exact historical delta sequence after full reverse.
        for h,j in enumerate(journals,1):
            replay = apply(q,j[2],j[3])
            assert replay==j and q.root()==roots[h]
        assert snapshot(q)==end; q.verify(live); checkpoint_checks += 1
        for h in range(depth,0,-1):
            undo(q,journals[h-1]); assert q.root()==roots[h-1]
        assert snapshot(q)==initial
        rows.append(dict(branch=b,tip_events=tip_events,operations=sum(ops),
                         tip_extra_bytes=104+49*tip_events,tip_root=roots[-1].hex()))
    return dict(n=n,depth_per_branch=depth,pairs_per_block=batch,distinct_blocks=2*depth,
                forward_blocks=4*depth,reverse_blocks=4*depth,checkpoint_checks=checkpoint_checks,
                base_event_payload_bytes=base_events,base_record_payload_bytes=sum(map(len,base)),
                inverse_journal_payload_bytes=journal_bytes,common_full_diff_payload_bytes=diff_bytes,
                root_parent_payload_bytes=64*2*depth,mean_journal_bytes_per_block=round(journal_bytes/(2*depth),3),
                max_journal_bytes_per_block=max_journal,total_logged_operations=total_ops,
                max_live_events=max_events,branch_results=rows,elapsed_s=round(perf_counter()-start,3),result='PASS')


if __name__=='__main__':
    if not __debug__: raise RuntimeError('assertions required')
    print(json.dumps(dict(seed=SEED,python=platform.python_version(),
                          cases=[run(*c) for c in [(10000,1000,1),(10000,100,32),(100000,128,32),(10000,256,32)]]),indent=2))

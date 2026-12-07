#!/usr/bin/env python3
"""Synthetic snapshot roundtrip; no production wire format or RocksDB claim."""
from collections import deque
from struct import pack
from random import Random
import json
from utxo_persistent_trie_spike import Queue, Trie, record, key, SEED


def export(q, records):
    return q.head, q.tail, tuple(q.events), tuple(records)


def import_queue(snap, trusted, max_records):
    head, tail, events, records = snap
    if len(records) > max_records or len(events) > 2*len(records)+2:
        raise ValueError('bounds')
    if len(head) != 48 or len(tail) != 48:
        raise ValueError('digest size')
    q = Queue(); q.head, q.tail = head, tail; q.events = deque(events)
    for r in records:
        if len(r) < 63 or r[52] not in (0, 1) or int.from_bytes(r[55:63], 'little') != len(r)-63:
            raise ValueError('record shape')
        d = q.m.h(b'record', r); k = key(r)
        if k in q.live or d in q.live_digests:
            raise ValueError('duplicate')
        q.live[k] = d; q.live_digests.add(d)
    h, last = head, {}
    for e in events:
        if len(e) != 49 or e[0] not in (0, 1):
            raise ValueError('event shape')
        h = q.m.h(b'link', h+e); last[e[1:]] = e[0]
    if h != tail or q.live_digests != {d for d, v in last.items() if v} or q.root() != trusted:
        raise ValueError('commitment or membership')
    return q


def run(n):
    initial = [record(i) for i in range(n)]
    rng = Random(SEED); live = initial.copy(); q, t = Queue(), Trie()
    q.apply([], initial); node = t.build(initial)
    for i in range(2048):
        pos = rng.randrange(n); old = live[pos]
        new = record(n+i) if i % 7 else old[:36]+pack('<Q', n+i)+old[44:]
        live[pos] = new; q.apply([old], [new]); node = t.apply(node,[old],[new])
    root = q.root(); tr = t.root(node)
    rng.shuffle(live); snap = export(q, live)
    restored = import_queue(snap, root, n)
    assert restored.root() == root and t.root(t.build(live)) == tr
    q2 = Queue(); q2.apply([], live); assert q2.root() != root
    # A trusted root is supplied separately, not obtained from the snapshot.
    h, tail, ev, rs = snap
    cases = [(h,tail,ev,rs+rs[:1]),(h,tail,ev,rs[:-1]+rs[:1]),
             (h,tail,ev,rs[:-1]+(rs[0][:36]+pack('<Q',999)+rs[0][44:],)),
             (h,tail,ev,rs[:-1]),(h,tail,ev[:-1],rs),
             (h,tail,ev[::-1],rs),(h,tail,ev,rs[:-1]+(rs[-1][:-1],)),
             (h[:-1],tail,ev,rs),(h,tail,ev+(b'\x02'+ev[0][1:],),rs)]
    rejected=0
    for bad in cases:
        try: import_queue(bad,root,n)
        except ValueError: rejected+=1
        else: raise AssertionError('invalid snapshot accepted')
    try: import_queue(snap,b'\x00'*32,n)
    except ValueError: rejected+=1
    else: raise AssertionError('wrong trusted root accepted')
    # Continue from the separately reconstructed indexes, compare all roots.
    for i in range(128):
        pos=rng.randrange(n); old=live[pos]; new=record(n+2048+i); live[pos]=new
        q.apply([old],[new]); restored.apply([old],[new]); assert q.root()==restored.root()
    restored.verify(live)
    raw=sum(map(len,rs)); extra=96+8+sum(map(len,ev))
    return dict(n=n,events=len(ev),utxo_payload_bytes=raw,queue_additional_bytes=extra,
                additional_pct=round(100*extra/raw,2),negative_cases_rejected=rejected,
                continuation_blocks=128,canonical_tree_set_only=True,queue_set_only=False,result='PASS')


if __name__=='__main__':
    if not __debug__: raise RuntimeError('Run without -O')
    print(json.dumps([run(n) for n in (10000,200000)],indent=2))

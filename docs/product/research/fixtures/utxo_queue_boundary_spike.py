#!/usr/bin/env python3
"""RQ01: bounded verification of compact inverse journal against trusted child opening.
Assumes the actual child event chain and live indexes and exact full diff are trusted.
No native storage/authentication, consensus, cryptographic proof or network claim.
"""
from collections import deque
from itertools import islice
from random import Random
from struct import pack, unpack_from
import json
import platform
from utxo_persistent_trie_spike import Queue, record, key, SEED
from utxo_queue_journal_spike import snapshot
from utxo_queue_compact_journal_spike import compact_apply, compact_undo, compact_clone, small_workload
from utxo_trie_checkpoint_spike import workload


def chain(m, start, events):
    for event in events:
        start=m.h(b'link',start+event)
    return start


def verify_boundary(q, data, rm, ad, expected_parent, expected_child):
    """No mutation; q is a previously validated actual opening, not metadata alone."""
    if len(data)<112 or q.root()!=expected_child:
        raise ValueError('child or journal header')
    old_head, old_tail=data[:48],data[48:96]
    popped,new=unpack_from('>QQ',data,96)
    if popped>6*len(rm) or new>len(q.events) or new>7*len(rm)+len(ad) or len(data)!=112+49*popped:
        raise ValueError('bounds')
    remaining=len(q.events)-new
    old_count=remaining+popped
    old_live=len(q.live)-len(ad)+len(rm)
    if old_live<0 or old_count>2*old_live+2:
        raise ValueError('old count')
    if q.m.h(b'queue-root',old_head+pack('>Q',old_count)+old_tail,32)!=expected_parent:
        raise ValueError('parent')
    prefix=(data[i:i+49] for i in range(112,len(data),49))
    def checked_events(events):
        for e in events:
            if len(e)!=49 or e[0] not in (0,1): raise ValueError('event shape')
            yield e
    end=chain(q.m,old_head,checked_events(prefix))
    if remaining:
        # Some old entries survive: no freshly appended entry could have been popped.
        # Trusted child opening authenticates B+C; old prefix A must join child head.
        if end!=q.head: raise ValueError('prefix link')
        tail=list(islice(reversed(q.events),new))
        if chain(q.m,old_tail,checked_events(reversed(tail)))!=q.tail:
            raise ValueError('tail link')
    elif end!=old_tail:
        # The complete old sequence was popped. Fresh events may have been popped too.
        raise ValueError('complete old opening')
    return remaining>0


def check(base,branches,name):
    initial=Queue(); initial.apply([],base); init_root=initial.root()
    cases={'old_suffix_survives':0,'entire_old_queue_popped':0}
    total=max_calls=full_scan_events=negative_checks=blocks=0
    for changes in branches:
        q=compact_clone(initial); history=[]; live={key(r):r for r in base}
        for rm,ad in changes:
            parent=q.root(); j=compact_apply(q,rm,ad); child=q.root()
            history.append((j,rm,ad,parent,child))
            for r in rm: assert live.pop(key(r))==r
            for r in ad: assert key(r) not in live; live[key(r)]=r
        q.verify(live.values())
        for j,rm,ad,parent,child in reversed(history):
            child_state=snapshot(q) if len(base)<100 else None
            # In the small fixture, independent full validation before each inverse.
            if child_state is not None: q.verify(live.values())
            q.m.reset()
            survives=verify_boundary(q,j,rm,ad,parent,child)
            calls=q.m.calls
            assert calls<=2+13*len(rm)+len(ad)
            total+=calls; max_calls=max(max_calls,calls); full_scan_events+=len(q.events)
            cases['old_suffix_survives' if survives else 'entire_old_queue_popped']+=1
            if len(j)>112:
                bad=j[:113]+bytes([j[113]^1])+j[114:]
                try: verify_boundary(q,bad,rm,ad,parent,child)
                except ValueError: negative_checks+=1
                else: raise AssertionError('damaged prefix passed')
            compact_undo(q,j,rm,ad,parent); blocks+=1
            for r in ad: assert live.pop(key(r))==r
            for r in rm: assert key(r) not in live; live[key(r)]=r
            if child_state is not None:
                q.verify(live.values()); replay=compact_clone(q)
                assert compact_apply(replay,rm,ad)==j and snapshot(replay)==child_state
        q.verify(base); assert snapshot(q)==snapshot(initial) and q.root()==init_root
    return dict(name=name,n=len(base),blocks=blocks,paths=cases,bounded_hash_calls=total,
                max_calls_per_block=max_calls,full_child_chain_event_count=full_scan_events,
                corrupt_prefix_rejected=negative_checks,result='PASS')


def randomized():
    rng=Random(SEED+2); base=[record(i) for i in range(5)]; next_id=1000; branches=[]
    for _ in range(32):
        live=base.copy(); changes=[]
        for _ in range(40):
            rm=rng.sample(live,rng.randint(0,len(live))); ad=[]
            for r in rm: live.remove(r)
            for _ in range(rng.randint(0,12-len(live))):
                r=record(next_id); next_id+=1; ad.append(r); live.append(r)
            changes.append((rm,ad))
        branches.append(changes)
    return base,branches


def boundary_negatives():
    base=[record(i) for i in range(20)]; q=Queue(); q.apply([],base)
    c=compact_clone(q); rm=[base[0]]; ad=[record(100)]; parent=q.root()
    j=compact_apply(c,rm,ad); child=c.root(); before=snapshot(c)
    tests=[('wrong_parent',j,b'\0'*32,child),('wrong_child',j,parent,b'\0'*32),
           ('truncated',j[:-1],parent,child),('old_head',bytes([j[0]^1])+j[1:],parent,child),
           ('old_tail',j[:48]+bytes([j[48]^1])+j[49:],parent,child),
           ('count',j[:96]+pack('>Q',1000)+j[104:],parent,child),
           ('new_tail_count',j[:104]+pack('>Q',999)+j[112:],parent,child),
           ('bad_event_flag',j[:112]+b'\x02'+j[113:],parent,child)]
    for name,bad,p,ch in tests:
        try: verify_boundary(c,bad,rm,ad,p,ch)
        except ValueError: pass
        else: raise AssertionError(name)
        assert snapshot(c)==before
    return [name for name,*_ in tests]


if __name__=='__main__':
    if not __debug__: raise RuntimeError('assertions required')
    results=[check(*workload(),'matched_10k_256_32'),check(*small_workload(),'drain_and_empty'),check(*randomized(),'random_small_variable_size')]
    print(json.dumps(dict(seed=SEED,python=platform.python_version(),cases=results,negative_cases=boundary_negatives()),indent=2))

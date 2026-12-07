#!/usr/bin/env python3
"""RQ01: exact compact inverse journal and matched checkpoint policies.
Synthetic full-record workload; no Rust, RocksDB, P2P, consensus, or PQ proof.
"""
from collections import deque
from random import Random
from struct import pack, unpack_from
from time import perf_counter
import json
import platform
from utxo_persistent_trie_spike import Queue, record, key, SEED
from utxo_queue_journal_spike import JournalDeque, apply, undo, snapshot
from utxo_snapshot_spike import export, import_queue
from utxo_trie_checkpoint_spike import workload, N, DEPTH, BATCH


class CompactDeque(deque):
    """Track only old-prefix pops and number of surviving new-tail entries."""
    def begin(self):
        self.old_left = len(self)
        self.popped = []
        self.new_tail = 0

    def append(self, event):
        super().append(event)
        self.new_tail += 1

    def popleft(self):
        event = super().popleft()
        if self.old_left:
            self.old_left -= 1
            self.popped.append(event)
        else:
            self.new_tail -= 1
        assert self.new_tail >= 0
        return event


def compact_apply(q, rm, ad):
    old_head, old_tail = q.head, q.tail
    q.events.begin()
    q.apply(rm, ad)
    popped, new = q.events.popped, q.events.new_tail
    assert len(q.events) == q.events.old_left + new
    # Experimental bounded logical encoding: old head/tail + two u64 counts + popped old prefix.
    return old_head + old_tail + pack('>QQ', len(popped), new) + b''.join(popped)


def compact_undo(q, data, rm, ad, expected_parent_root):
    # Disposable candidate object; don't publish until independently known parent root matches.
    if len(data) < 112:
        raise ValueError('truncated journal')
    popped, new = unpack_from('>QQ', data, 96)
    if popped > 6*len(rm) or new > len(q.events) or new > 7*len(rm)+len(ad):
        raise ValueError('operation bound')
    if len(data) != 112+49*popped:
        raise ValueError('journal length')
    prefix = [data[i:i+49] for i in range(112,len(data),49)]
    if any(e[0] not in (0,1) for e in prefix):
        raise ValueError('event flag')
    for _ in range(new):
        deque.pop(q.events)
    for event in reversed(prefix):
        deque.appendleft(q.events,event)
    for rec in ad:
        d = q.live.pop(key(rec))
        if d != q.m.h(b'record',rec):
            raise ValueError('add mismatch')
        q.live_digests.remove(d)
    for rec in rm:
        d = q.m.h(b'record',rec)
        if key(rec) in q.live or d in q.live_digests:
            raise ValueError('remove mismatch')
        q.live[key(rec)] = d; q.live_digests.add(d)
    q.head,q.tail = data[:48],data[48:96]
    if q.root() != expected_parent_root:
        raise ValueError('parent root')
    # Root metadata alone is insufficient: caller must verify event chain/membership
    # or validate persisted authenticated links and indexes in a native implementation.
    return q


def compact_clone(q):
    other=q.copy(); other.events=CompactDeque(other.events); return other


def journal_run(base, branches, name):
    q=Queue(); q.apply([],base); q.events=JournalDeque(q.events)
    c=compact_clone(q); init=snapshot(q); base_root=q.root()
    size_full=size_compact=forward=reverse=audits=0
    pop_counts=[]; max_saving=0
    for changes in branches:
        live={key(r):r for r in base}; journals=[]; roots=[base_root]
        for h,(rm,ad) in enumerate(changes,1):
            j=apply(q,rm,ad); cj=compact_apply(c,rm,ad)
            assert q.root()==c.root() and q.head==c.head and q.tail==c.tail
            assert q.events==c.events and q.live==c.live and q.live_digests==c.live_digests
            roots.append(q.root()); journals.append((j,cj)); forward+=1
            full=104+50*len(j[-1]); compact=len(cj)
            size_full+=full; size_compact+=compact; max_saving=max(max_saving,full-compact)
            pop_counts.append((len(cj)-112)//49)
            for r in rm: assert live.pop(key(r))==r
            for r in ad: assert key(r) not in live; live[key(r)]=r
            if h in {1, min(100,len(changes)), len(changes)}:
                assert snapshot(q)==snapshot(c); c.verify(live.values()); audits+=1
        for h,(j,cj) in reversed(list(enumerate(journals))):
            undo(q,j); compact_undo(c,cj,j[2],j[3],roots[h]); reverse+=1
            assert q.root()==c.root()==roots[h]
            assert q.events==c.events and q.live==c.live and q.live_digests==c.live_digests
            for r in j[3]: assert live.pop(key(r))==r
            for r in j[2]: live[key(r)]=r
            if h in {0, min(99,len(changes)-1),len(changes)-1}:
                assert snapshot(q)==snapshot(c); c.verify(live.values()); audits+=1
        assert snapshot(q)==snapshot(c)==init
    return dict(name=name,n=len(base),blocks=forward,forward=forward,reverse=reverse,
                full_audits=audits,full_journal_bytes=size_full,compact_journal_bytes=size_compact,
                saving_pct=round(100*(1-size_compact/size_full),3),max_old_prefix_pops=max(pop_counts,default=0),
                mean_compact_bytes=round(size_compact/forward,3),max_single_saving_bytes=max_saving,result='PASS')


def small_workload():
    # Exercise popping events created during the same block, fully draining and empty states.
    base=[record(i) for i in range(3)]
    a,b,c=base; d,e,f=(record(i) for i in range(3,6))
    return base, [[([a,b,c],[]),([],[d,e,f]),([d,e,f],[]),([],[]),([],[a,b,c])],
                  [([b],[d]),([a,c,d],[]),([],[e]),([e],[f]),([f],[])]]


def checkpoint_run(interval,base,branches):
    # Whole checkpoint opening: all full records and queue event sequence; no compression/dedup.
    q=Queue(); q.apply([],base); init=export(q,base); init_root=q.root()
    checkpoints=[{0:init},{0:init}]; roots=[[init_root],[init_root]]
    start=perf_counter()
    for b,changes in enumerate(branches):
        q=import_queue(init,init_root,len(base)); live={key(r):r for r in base}
        for h,(rm,ad) in enumerate(changes,1):
            q.apply(rm,ad); roots[b].append(q.root())
            for r in rm: assert live.pop(key(r))==r
            for r in ad: assert key(r) not in live; live[key(r)]=r
            if h%interval==0 or h==len(changes): checkpoints[b][h]=export(q,live.values())
    elapsed_build=(perf_counter()-start)*1000
    all_checks=[init]+[s for c in checkpoints for h,s in c.items() if h]
    event_bytes=sum(104+49*len(s[2]) for s in all_checks)
    record_bytes=sum(sum(map(len,s[3])) for s in all_checks)
    heights=[1,2,15,16,17,63,64,65,100,127,128,129,200,255,256]
    queries=[(b,h) for b in range(2) for h in heights]
    rng=Random(SEED+1); queries += [(rng.randrange(2),rng.randrange(1,DEPTH+1)) for _ in range(32)]
    start=perf_counter(); steps=[]
    for b,h in queries:
        cp=max(i for i in checkpoints[b] if i<=h)
        q=import_queue(checkpoints[b][cp],roots[b][cp],len(base))
        for k in range(cp+1,h+1):
            q.apply(*branches[b][k-1]); assert q.root()==roots[b][k]
        assert q.root()==roots[b][h]; steps.append(h-cp)
    return dict(interval=interval,checkpoint_roots=len(all_checks),event_payload_bytes=event_bytes,
                record_payload_bytes=record_bytes,total_snapshot_payload_bytes=event_bytes+record_bytes,
                queries=len(queries),replayed_blocks=sum(steps),max_replay_blocks=max(steps),
                build_ms=round(elapsed_build,3),restore_and_replay_ms=round((perf_counter()-start)*1000,3),result='PASS'),roots


def negatives():
    base=[record(i) for i in range(4)]; q=Queue(); q.apply([],base); parent=q.root()
    c=compact_clone(q); rm=[base[0]]; ad=[record(10)]; j=compact_apply(c,rm,ad)
    # Tamper journal, validate both metadata root and entire event/membership opening.
    tests=[('truncated',j[:-1],parent),('excess_pops',j[:96]+pack('>Q',7)+j[104:],parent),
           ('excess_tail',j[:104]+pack('>Q',999)+j[112:],parent),('bad_flag',j[:112]+b'\x02'+j[113:],parent),
           ('wrong_parent',j,b'\0'*32),('wrong_prefix',j[:113]+bytes([j[113]^1])+j[114:],parent)]
    rejected=[]
    for label,bad,root in tests:
        candidate=compact_clone(c)
        try:
            compact_undo(candidate,bad,rm,ad,root)
            candidate.verify(base)
        except (ValueError, AssertionError, KeyError): rejected.append(label)
        else: raise AssertionError(label)
    # A corrupted prefix preserves metadata and length, so root-only checking is insufficient.
    candidate=compact_clone(c)
    compact_undo(candidate,tests[-1][1],rm,ad,parent)
    assert candidate.root()==parent
    try: candidate.verify(base)
    except AssertionError: pass
    else: raise AssertionError('root metadata alone accepted corrupt opening')
    compact_undo(c,j,rm,ad,parent); c.verify(base); assert snapshot(c)==snapshot(q)
    return rejected


if __name__=='__main__':
    if not __debug__: raise RuntimeError('assertions required')
    base,branches=workload(); small,small_branches=small_workload()
    journals=[journal_run(base,branches,'matched_10k_256_32'),journal_run(small,small_branches,'full_drain_and_empty')]
    rows=[]; reference=None
    for interval in (16,64,128):
        row,roots=checkpoint_run(interval,base,branches)
        if reference is None: reference=roots
        else: assert reference==roots
        rows.append(row)
    print(json.dumps(dict(seed=SEED,python=platform.python_version(),journals=journals,
                          checkpoint_cases=rows,negatives=negatives()),indent=2))

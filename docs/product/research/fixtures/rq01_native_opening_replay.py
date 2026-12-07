#!/usr/bin/env python3
"""Fresh candidate snapshot opening and continuation on native accepted-diff trace.
Research-only: roots derive from independent replay, not production headers.
No real candidate wire protocol, trusted-header selection or security certification.
"""
import copy
import hashlib
import json
import sys
import zipfile
from collections import deque
from struct import pack

TAG = b'Qaspa/RQ01/trie-spike/v1/'


def h(tag, data=b'', n=48):
    return hashlib.blake2b(TAG + tag + data, digest_size=n).digest()


def records(raw):
    out = {}
    for r in raw:
        if len(r) < 63 or r[52] not in (0, 1) or int.from_bytes(r[55:63], 'little') != len(r)-63:
            raise ValueError('record encoding')
        if r[:36] in out:
            raise ValueError('duplicate key')
        out[r[:36]] = r
    return out


def trie(rs):
    ordered = sorted(records(rs).values())
    def digest(rows):
        if not rows:
            return h(b'empty')
        if len(rows) == 1:
            return h(b'leaf', rows[0])
        a, b = [int.from_bytes(r[:36], 'big') for r in (rows[0], rows[-1])]
        bit = (a ^ b).bit_length()-1
        i = next(i for i,r in enumerate(rows) if (int.from_bytes(r[:36], 'big') >> bit) & 1)
        return h(b'branch', pack('>H', bit)+digest(rows[:i])+digest(rows[i:]))
    return h(b'trie-root', digest(ordered), 32)


def root(s):
    head, tail, ev, _ = s
    return h(b'queue-root', head+pack('>Q', len(ev))+tail, 32)


def apply(s, rm, ad):
    head, tail, ev, live = s
    q, live = deque(ev), dict(live)
    active = {h(b'record',r) for r in live.values()}
    def append(e):
        nonlocal tail
        q.append(e); tail = h(b'link', tail+e)
    for k,r in sorted(records(rm).items()):
        if live.pop(k) != r:
            raise ValueError('removal mismatch')
        d = h(b'record',r); active.remove(d); append(b'\x00'+d)
        for _ in range(min(6,len(q))):
            e=q.popleft(); head=h(b'link',head+e)
            if e[0] and e[1:] in active:
                append(e)
    for k,r in sorted(records(ad).items()):
        d=h(b'record',r)
        if k in live or d in active:
            raise ValueError('duplicate add')
        live[k]=r; active.add(d); append(b'\x01'+d)
    if len(q)>2*len(live)+2:
        raise ValueError('queue bound')
    return head,tail,tuple(q),live


def export(s, size):
    head,tail,ev,rs=s
    chunks=[]; link=head
    for i in range(0,len(ev),size):
        part=ev[i:i+size]; chunks.append((link,part))
        for e in part:
            link=h(b'link',link+e)
    assert link==tail
    return [head,tail,len(ev),list(reversed(chunks)),list(reversed(sorted(rs.values())))]


def opening(snap, trusted, max_records, chunk_limit):
    head,tail,count,chunks,rs=snap
    if len(head)!=48 or len(tail)!=48 or len(rs)>max_records or not 0<=count<=2*len(rs)+2:
        raise ValueError('opening bounds')
    if h(b'queue-root',head+pack('>Q',count)+tail,32)!=trusted:
        raise ValueError('untrusted endpoints')
    live=records(rs); expected={h(b'record',r) for r in live.values()}
    if len(expected)!=len(live):
        raise ValueError('record digest duplicate')
    cursor=tail; seen=0; last={}; ev=deque()
    for start,part in chunks:
        if len(start)!=48 or not 0<len(part)<=chunk_limit or seen+len(part)>count:
            raise ValueError('batch bounds/progress')
        link=start
        for e in part:
            if len(e)!=49 or e[0] not in (0,1):
                raise ValueError('event encoding')
            link=h(b'link',link+e)
        if link!=cursor:
            raise ValueError('batch link')
        for e in reversed(part):
            last.setdefault(e[1:],e[0]); ev.appendleft(e)
        cursor=start; seen+=len(part)
    if seen!=count or cursor!=head or expected!={d for d,v in last.items() if v}:
        raise ValueError('incomplete or inconsistent opening')
    return head,tail,tuple(ev),live


def main(path):
    with zipfile.ZipFile(path) as z:
        raw=z.read('rq01-native-trace.json'); trace=json.loads(raw)
        ref=json.loads(z.read('rq01-native-trace-results.json'))
    assert trace['schema']=='rq01-dag-trace-v1' and ref['result']=='PASS'
    decode=lambda rs:[bytes.fromhex(r) for r in rs]
    empty=h(b'queue-init'); base=apply((empty,empty,(),{}),[],decode(trace['base']['records']))
    states={trace['base']['hash']:base}; checks=negatives=continuations=0; names={}
    def verify(s):
        nonlocal checks,negatives
        t=root(s); tr=trie(s[3].values())
        for width in (1,3,7):
            snap=export(s,width); assert opening(snap,t,len(s[3]),width)==s; checks+=1
        snap=export(s,3)
        bads=[('wrong_root',snap,bytes(32))]
        if snap[2]:
            bad=copy.deepcopy(snap); bad[3].pop(); bads.append(('missing_prefix',bad,t))
            bad=copy.deepcopy(snap); bad[3].append(bad[3][-1]); bads.append(('repeated_batch',bad,t))
            bad=copy.deepcopy(snap); start,part=bad[3][0]; bad[3][0]=(start,(b'\x02'+part[0][1:],)+part[1:]); bads.append(('bad_sign',bad,t))
        if snap[4]:
            bad=copy.deepcopy(snap); bad[4].append(bad[4][0]); bads.append(('duplicate_record',bad,t))
            bad=copy.deepcopy(snap); r=bytearray(bad[4][0]); r[36]^=1; bad[4][0]=bytes(r); bads.append(('changed_daa',bad,t))
            bad=copy.deepcopy(snap); bad[4].pop(); bads.append(('missing_record',bad,t))
        for name,bad,rt in bads:
            try:
                opening(bad,rt,len(s[3])+1,3)
            except ValueError:
                negatives+=1; names[name]=names.get(name,0)+1
            else:
                raise AssertionError(name+' accepted')
        return t,tr
    verify(base)
    for block in trace['blocks']:
        parent=states[block['parent']]; fresh=opening(export(parent,3),root(parent),len(parent[3]),3)
        args=decode(block['remove']),decode(block['add'])
        state=apply(parent,*args); assert apply(fresh,*args)==state; continuations+=1
        verify(state); states[block['hash']]=state
    assert len(ref['roots'])==len(trace['observations'])
    for obs,expected in zip(trace['observations'],ref['roots']):
        parent=states[obs['sink']]; fresh=opening(export(parent,3),root(parent),len(parent[3]),3)
        state=apply(fresh,decode(obs['remove']),decode(obs['add'])); continuations+=1
        assert state[3]==records(decode(obs['records']))
        qr,tr=verify(state)
        assert expected['sink']==obs['sink'] and qr.hex()==expected['queue'] and tr.hex()==expected['trie']
    print(json.dumps({'artifact_sha256':hashlib.sha256(open(path,'rb').read()).hexdigest(),
                      'trace_sha256':hashlib.sha256(raw).hexdigest(),'blocks':len(trace['blocks']),
                      'observations':len(trace['observations']),'fresh_openings':checks,
                      'continuations':continuations,'negative_cases_rejected':negatives,
                      'negative_breakdown':names,'candidate_root_pairs_matched':len(ref['roots']),
                      'result':'PASS'},indent=2))


if __name__=='__main__':
    if not __debug__:
        raise RuntimeError('assertions required')
    main(sys.argv[1])

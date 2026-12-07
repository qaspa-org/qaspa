#!/usr/bin/env python3
"""RQ01: independent accepted-transaction/diff replay of a test-only trace.
A self-test is synthetic; a native trace must come from the pinned Rust harness.
Does not validate GHOSTDAG, PoW, scripts, signatures or cryptographic assumptions.
"""
import json
import sys
from collections import deque
from struct import pack
from utxo_persistent_trie_spike import Queue, Trie, key, record
from utxo_queue_journal_spike import JournalDeque, apply, undo, snapshot


def decode(values):
    out = {}
    for v in values:
        r = bytes.fromhex(v)
        if len(r) < 63 or r[52] not in (0, 1) or int.from_bytes(r[55:63], 'little') != len(r)-63:
            raise ValueError('invalid record')
        k = key(r)
        if k in out:
            raise ValueError('duplicate outpoint')
        out[k] = r
    return out


def changed(before, after):
    return ({k:r for k,r in before.items() if after.get(k) != r},
            {k:r for k,r in after.items() if before.get(k) != r})


def delta(before, rm, ad):
    live = before.copy()
    for k,r in rm.items():
        if live.pop(k, None) != r:
            raise ValueError('removed full record mismatch')
    for k,r in ad.items():
        if k in live:
            raise ValueError('added existing outpoint')
        live[k] = r
    return live


def accepted(before, txs, daa):
    live = before.copy()
    seen = set()
    for tx in txs:
        txid = bytes.fromhex(tx['id'])
        if len(txid) != 32 or txid in seen or not isinstance(tx['coinbase'], bool):
            raise ValueError('transaction identity')
        seen.add(txid)
        if tx['coinbase'] and tx['inputs']:
            raise ValueError('coinbase inputs')
        for value in tx['inputs']:
            b = bytes.fromhex(value)
            if len(b) != 36 or live.pop(int.from_bytes(b, 'big'), None) is None:
                raise ValueError('missing or repeated accepted input')
        for i,out in enumerate(tx['outputs']):
            script = bytes.fromhex(out['script'])
            r = txid + pack('<IQQBHQ', i, daa, out['amount'], tx['coinbase'], out['version'], len(script)) + script
            k = key(r)
            if k in live:
                raise ValueError('accepted output collision')
            live[k] = r
    return live


def verify(trace):
    if trace['schema'] != 'rq01-dag-trace-v1':
        raise ValueError('schema')
    base = trace['base']['hash']
    initial = decode(trace['base']['records'])
    t = Trie(); q = Queue(); q.apply([], initial.values()); q.events = JournalDeque(q.events)
    states = {base:(initial, t.build(initial.values()), q, None, None)}
    changes = {}; metadata_changes = conflicts_checked = 0
    for block in trace['blocks']:
        h,p = block['hash'],block['parent']
        if h in states or p not in states:
            raise ValueError('duplicate block or missing parent')
        if not (block['header_root'] == block['store_root'] == block['rebuilt_root']):
            raise ValueError('native MuHash root mismatch')
        before,node,parent_q,_,_ = states[p]
        rm,ad = decode(block['remove']),decode(block['add'])
        expected = accepted(before, block['accepted'], block['daa_score'])
        if changed(before, expected) != (rm,ad) or delta(before,rm,ad) != expected:
            raise ValueError('accepted transaction effects differ from persisted net diff')
        metadata_changes += sum(rm[k] != ad[k] for k in rm.keys() & ad.keys())
        for group in block.get('conflict_groups', []):
            ids = {tx['id'] for tx in block['accepted']}
            if len(ids.intersection(group)) != 1:
                raise ValueError('conflicting transactions were not exclusive')
            conflicts_checked += 1
        node = t.apply(node,rm.values(),ad.values())
        if set(t.entries(node)) != set(expected.values()) or t.root(node) != t.root(t.build(expected.values())):
            raise ValueError('canonical trie mismatch')
        cq = parent_q.copy(); cq.events = JournalDeque(cq.events)
        journal = apply(cq,list(rm.values()),list(ad.values())); cq.verify(expected.values())
        # Undo exactly, not via inverse net changes, then replay the exact edge.
        back = cq.copy(); back.events = JournalDeque(back.events); undo(back,journal)
        if snapshot(back) != snapshot(parent_q) or back.root() != parent_q.root():
            raise ValueError('queue parent mismatch')
        if apply(back,list(rm.values()),list(ad.values())) != journal or snapshot(back) != snapshot(cq):
            raise ValueError('queue replay mismatch')
        states[h] = (expected,node,cq,p,journal)
        changes[h] = rm,ad
    reaccepted = 0
    if 'reaccepted' in trace:
        witness = trace['reaccepted']
        k = int.from_bytes(bytes.fromhex(witness['key']), 'big')
        old = states[witness['old_block']][0][k]
        new = states[witness['new_block']][0][k]
        if old != bytes.fromhex(witness['old']) or new != bytes.fromhex(witness['new']):
            raise ValueError('reaccepted witness differs from reconstructed native state')
        if old[:36] != new[:36] or old[44:] != new[44:] or old[36:44] == new[36:44]:
            raise ValueError('same outpoint must differ only by accepting DAA')
        reaccepted = 1
    previous = None; switches = 0; roots = []
    for obs in trace['observations']:
        sink = obs['sink']
        if sink not in states or obs['native_root'] != obs['rebuilt_root']:
            raise ValueError('virtual root or sink')
        live,node,cq,_,_ = states[sink]
        rm,ad = decode(obs['remove']),decode(obs['add']); actual = decode(obs['records'])
        if delta(live,rm,ad) != actual:
            raise ValueError('virtual UTXO mismatch')
        v = t.apply(node,rm.values(),ad.values()); vq = cq.copy(); vq.apply(rm.values(),ad.values()); vq.verify(actual.values())
        if t.root(v) != t.root(t.build(actual.values())):
            raise ValueError('virtual trie mismatch')
        if previous is not None and previous != sink:
            ancestors = set(); p = sink
            while p is not None:
                ancestors.add(p); p = states[p][3]
            if previous not in ancestors:
                switches += 1
        previous = sink
        roots.append({'sink':sink,'n':len(actual),'trie':t.root(v).hex(),'queue':vq.root().hex()})
    if not trace['blocks'] or not roots or switches < 1 or conflicts_checked < 1:
        raise ValueError('insufficient branch/conflict coverage')
    return dict(source=trace['source'],blocks=len(changes),observations=len(roots),selected_parent_switches=switches,
                conflict_groups=conflicts_checked,same_outpoint_changes=metadata_changes,cross_branch_daa_reacceptances=reaccepted,roots=roots,result='PASS')


def self_test():
    import copy
    a,b=record(1),record(2)
    aid=bytes.fromhex('11'*32); bid=bytes.fromhex('22'*32)
    txa=dict(id=aid.hex(),coinbase=False,inputs=[a[:36].hex()],outputs=[dict(amount=9,version=0,script='51')])
    txb=dict(id=bid.hex(),coinbase=False,inputs=[a[:36].hex()],outputs=[dict(amount=8,version=0,script='51')])
    base={key(a):a,key(b):b}
    def block(h,tx,daa):
        out=accepted(base,[tx],daa); rm,ad=changed(base,out)
        return dict(hash=h,parent='G',daa_score=daa,header_root='control',store_root='control',rebuilt_root='control',
                    remove=[r.hex() for r in rm.values()],add=[r.hex() for r in ad.values()],accepted=[tx],conflict_groups=[[txa['id'],txb['id']]])
    x,y=block('A',txa,10),block('B',txb,11)
    def obs(bl):
        return dict(sink=bl['hash'],native_root='control',rebuilt_root='control',remove=[],add=[],
                    records=[r.hex() for r in delta(base,decode(bl['remove']),decode(bl['add'])).values()])
    tr=dict(schema='rq01-dag-trace-v1',source='SYNTHETIC SELF TEST ONLY',base=dict(hash='G',records=[a.hex(),b.hex()]),blocks=[x,y],observations=[obs(x),obs(y)])
    result=verify(tr); assert result['selected_parent_switches']==1
    tests=[lambda z:z['blocks'][0].update(parent='missing'),lambda z:z['blocks'][0].update(store_root='wrong'),
           lambda z:z['blocks'][0].update(remove=[]),lambda z:z['blocks'][0]['accepted'].append(txb),
           lambda z:z['observations'][0].update(records=[]),lambda z:z['blocks'][0].update(conflict_groups=[]),
           lambda z:z['blocks'][0].update(add=z['blocks'][0]['add']*2)]
    # Conflict coverage from the second block remains; remove groups from both for that case.
    for i,mutate in enumerate(tests):
        z=copy.deepcopy(tr); mutate(z)
        if i==5: z['blocks'][1]['conflict_groups']=[]
        try: verify(z)
        except (ValueError, AssertionError, KeyError): pass
        else: raise AssertionError(f'negative {i} passed')
    result['negative_cases_rejected']=len(tests)
    return result


if __name__=='__main__':
    if not __debug__: raise RuntimeError('assertions required')
    if sys.argv[1:]==['--self-test']:
        result=self_test()
    elif len(sys.argv)==2:
        with open(sys.argv[1]) as f: result=verify(json.load(f))
    else: raise SystemExit('usage: utxo_dag_trace_verify.py TRACE.json | --self-test')
    print(json.dumps(result,indent=2))

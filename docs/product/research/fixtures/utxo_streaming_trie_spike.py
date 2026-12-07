#!/usr/bin/env python3
"""Streaming verification of the experimental sorted Patricia snapshot (RQ-01).
No production codec, DB publication, protocol or cryptographic security claim.
Only a trusted independently obtained root authorizes completion; all input limits
here are fixture limits, not consensus constants. Run with assertions enabled.
"""
from hashlib import blake2b
from itertools import islice
import json
import sys
from random import Random
from struct import pack
from time import perf_counter
from utxo_persistent_trie_spike import Meter, Trie, key, record, BITS, SEED


class Opening:
    def __init__(self, trusted, declared_count, max_records, max_record_bytes, max_bytes):
        if len(trusted) != 32 or not 0 <= declared_count <= max_records:
            raise ValueError('root/count')
        self.trusted, self.count_limit = trusted, declared_count
        self.record_limit, self.byte_limit = max_record_bytes, max_bytes
        self.m = Meter()
        self.stack = []
        self.last = self.current = None
        self.count = self.bytes = self.max_stack = 0
        self.done = self.failed = False

    def merge(self):
        bit, left = self.stack.pop()
        self.current = self.m.h(b'branch', pack('>H', bit) + left + self.current)

    def feed(self, records):
        if self.failed or self.done:
            raise ValueError('closed')
        try:
            for rec in records:
                if (len(rec) < 63 or len(rec) > self.record_limit or rec[52] not in (0, 1)
                        or int.from_bytes(rec[55:63], 'little') != len(rec) - 63):
                    raise ValueError('record')
                if self.count == self.count_limit or self.bytes + len(rec) > self.byte_limit:
                    raise ValueError('budget')
                k = key(rec)
                if self.last is not None:
                    if k <= self.last:
                        raise ValueError('duplicate or unordered key')
                    bit = (k ^ self.last).bit_length() - 1
                    while self.stack and self.stack[-1][0] < bit:
                        self.merge()
                    if self.stack and self.stack[-1][0] == bit:
                        raise AssertionError('distinct sorted keys cannot repeat an active split')
                    self.stack.append((bit, self.current))
                    self.max_stack = max(self.max_stack, len(self.stack))
                self.last = k
                self.current = self.m.h(b'leaf', rec)
                self.count += 1
                self.bytes += len(rec)
                assert len(self.stack) <= BITS
        except Exception:
            self.failed = True
            raise

    def finish(self):
        if self.failed or self.done:
            raise ValueError('closed')
        self.done = True
        if self.count != self.count_limit:
            raise ValueError('incomplete')
        while self.stack:
            self.merge()
        root = self.m.h(b'trie-root', self.current if self.current is not None else self.m.h(b'empty', b''), 32)
        if root != self.trusted:
            raise ValueError('commitment')
        return root


def opening(records, root, chunks, max_bytes=None, declared_count=None, max_records=None, max_record_bytes=4096):
    v = Opening(root, len(records) if declared_count is None else declared_count,
                len(records) if max_records is None else max_records,
                max_record_bytes, sum(map(len, records)) if max_bytes is None else max_bytes)
    it = iter(records)
    for size in chunks:
        v.feed(islice(it, size))
    v.feed(it)
    assert v.finish() == root
    return v


def check(records, name, chunks=(1, 17, 1024, 8192)):
    records = sorted(records, key=key)
    tree = Trie()
    start = perf_counter()
    root = tree.root(tree.build(records))
    bulk_ms = (perf_counter() - start) * 1000
    results = []
    for chunk in chunks:
        start = perf_counter()
        v = opening(records, root, [chunk] * (len(records) // chunk + 1))
        ms = (perf_counter() - start) * 1000
        assert v.m.calls == (2 * len(records) if records else 2)
        results.append(dict(chunk=chunk, ms=round(ms, 3), max_stack=v.max_stack, calls=v.m.calls,
                            hashed_bytes=v.m.bytes, logical_frontier_bytes=50*v.max_stack+48+36))
    return dict(name=name, n=len(records), payload_bytes=sum(map(len, records)), root=root.hex(),
                bulk_ms=round(bulk_ms, 3), runs=results, result='PASS')


def negatives():
    a = sorted([record(i) for i in range(64)], key=key)
    t = Trie(); root = t.root(t.build(a)); total = sum(map(len, a))
    dup = a[32][:36] + pack('<Q', 99999) + a[32][44:]
    cases = [
        ('duplicate_cross_chunk', a[:33]+[a[32]]+a[33:], root, {}, [33]),
        ('same_key_new_metadata', a[:33]+[dup]+a[33:], root, {}, [33]),
        ('unordered_cross_chunk', a[:31]+[a[32], a[31]]+a[33:], root, {}, [32]),
        ('truncated', a[:-1], root, {'declared_count':64,'max_records':64}, [17]),
        ('extra', a+[record(9000)], root, {'declared_count':64}, [64]),
        ('changed_record', a[:32]+[dup]+a[33:], root, {}, [32]),
        ('bad_script_length', a[:-1]+[a[-1][:-1]], root, {}, [63]),
        ('bad_coinbase', a[:-1]+[a[-1][:52]+b'\x02'+a[-1][53:]], root, {}, [63]),
        ('wrong_trusted_root', a, b'\0'*32, {}, [17]),
        ('byte_budget', a, root, {'max_bytes':total-1}, [63]),
        ('record_budget', a, root, {'max_record_bytes':94}, [17]),
        ('declared_count_budget', a, root, {'max_records':63}, [17]),
    ]
    rejected=[]
    for label, recs, trusted, kwargs, chunks in cases:
        try:
            opening(recs, trusted, chunks, **kwargs)
        except ValueError:
            rejected.append(label)
        else:
            raise AssertionError(label)
    v=Opening(root,64,64,4096,total); v.feed(a[:32])
    try: v.feed([a[31]])
    except ValueError: pass
    else: raise AssertionError('invalid input')
    for call in (lambda: v.feed(a[32:]), v.finish):
        try: call()
        except ValueError: pass
        else: raise AssertionError('failed receiver reused')
    return rejected + ['failed_receiver_cannot_resume_or_publish']


def ordering():
    # Mirrors source UtxoKey::as_ref(): truncate LE index's high zero bytes, keep >=1.
    rng = Random(SEED)
    indices = set(range(65536)) | {0, 1, 255, 256, 65535, 65536, (1<<32)-1}
    indices.update(rng.getrandbits(32) for _ in range(100000))
    full = lambda i: pack('<I', i)
    stored = lambda i: full(i).rstrip(b'\0') or b'\0'
    assert len({stored(i) for i in indices}) == len(indices)
    assert sorted(indices,key=full) == sorted(indices,key=stored)
    assert sorted([1,256],key=full) == [256,1]
    return dict(distinct_indices=len(indices), full_vs_trimmed_order=True, numeric_order_differs=True)


def run():
    # Synthetic concentrated prefixes model output groups, not actual transactions or reachable attack costs.
    cases=[('empty', []), ('singleton',[record(1)]), ('random_10k',[record(i) for i in range(10000)]),
           ('random_200k',[record(i) for i in range(200000)]),
           ('grouped_txid_10k',[blake2b(pack('<Q', i//1000),digest_size=32).digest()+pack('<I',i%1000)+record(i)[36:]
                               for i in range(10000)]),
           ('comb_left_289',[(0 if i==0 else 1<<(i-1)).to_bytes(36,'big')+record(i)[36:] for i in range(289)]),
           ('comb_right_289',[((1<<288)-(1<<(288-i))).to_bytes(36,'big')+record(i)[36:] for i in range(289)])]
    mixed=[]
    for i in range(512):
        length=(0,1,32,34,256,1024,4033)[i%7]
        mixed.append(record(i)[:55]+pack('<Q',length)+bytes([i%256])*length)
    cases.insert(-2, ('mixed_script_512',mixed))
    results = [check(a,n) for n,a in cases]
    assert results[-1]['runs'][0]['max_stack'] == BITS
    rng = Random(SEED)
    for _ in range(100):
        records = [record(i) for i in rng.sample(range(100000),rng.randrange(0,256))]
        t = Trie(); root = t.root(t.build(records)); records.sort(key=key)
        opening(records, root, [rng.randrange(1,32) for _ in range(20)])
    return dict(seed=SEED, results=results, randomized_cases=100, order=ordering(), negatives=negatives())


if __name__=='__main__':
    if not __debug__: raise RuntimeError('Run without -O')
    if sys.argv[1:] == ['--million']:
        print(json.dumps(check([record(i) for i in range(1000000)],'random_1m',chunks=(8192,)),indent=2))
    elif not sys.argv[1:]:
        print(json.dumps(run(),indent=2))
    else:
        raise SystemExit('usage: utxo_streaming_trie_spike.py [--million]')

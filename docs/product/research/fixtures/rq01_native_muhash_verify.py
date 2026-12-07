#!/usr/bin/env python3
"""Independent stdlib-only MuHash arithmetic for a pinned native RQ01 trace.
Not a consensus verifier, signature check, or cryptographic security proof.
"""
import copy
import hashlib
import json
import struct
import sys
import zipfile
from pathlib import Path
from functools import lru_cache

P = (1 << 3072) - 1103717
MASK = (1 << 32) - 1
EMPTY = '544eb3142c000f0ad2c76ac41f4222abbababed830eeafee4b6dc56b52d5cac0'
VECTOR = 'b557f7cfc13cf9abc31374832715e7bff2cf5859897523337a0ead9dde012974'


def blake(data, tag):
    return hashlib.blake2b(data, key=tag, digest_size=32).digest()


def rotate(v, n):
    return ((v << n) | (v >> (32 - n))) & MASK


def quarter(x, a, b, c, d):
    x[a] = (x[a] + x[b]) & MASK; x[d] = rotate(x[d] ^ x[a], 16)
    x[c] = (x[c] + x[d]) & MASK; x[b] = rotate(x[b] ^ x[c], 12)
    x[a] = (x[a] + x[b]) & MASK; x[d] = rotate(x[d] ^ x[a], 8)
    x[c] = (x[c] + x[d]) & MASK; x[b] = rotate(x[b] ^ x[c], 7)


@lru_cache(maxsize=4096)
def element(record):
    seed = blake(record, b'MuHashElement')
    words = struct.unpack('<4I', b'expand 32-byte k') + struct.unpack('<8I', seed)
    stream = bytearray()
    for counter in range(6):
        initial = list(words + (counter, 0, 0, 0))
        x = initial.copy()
        for _ in range(10):
            for indices in ((0,4,8,12),(1,5,9,13),(2,6,10,14),(3,7,11,15),
                            (0,5,10,15),(1,6,11,12),(2,7,8,13),(3,4,9,14)):
                quarter(x, *indices)
        stream.extend(struct.pack('<16I', *((a + b) & MASK for a, b in zip(x, initial))))
    return int.from_bytes(stream, 'little') % P


def digest(value):
    return blake(value.to_bytes(384, 'little'), b'MuHashFinalize').hex()


def full(records):
    value = 1
    for r in records:
        value = value * element(r) % P
    return value


def decode(rows):
    result = {}
    for h in rows:
        r = bytes.fromhex(h)
        if len(r) < 63 or r[52] not in (0, 1) or int.from_bytes(r[55:63], 'little') != len(r) - 63:
            raise ValueError('noncanonical record')
        k = r[:36]
        if k in result:
            raise ValueError('duplicate outpoint')
        result[k] = r
    return result


def change(parent, accumulator, removed, added):
    state = parent.copy()
    rm, ad = decode(removed), decode(added)
    for k, r in rm.items():
        if state.pop(k, None) != r:
            raise ValueError('incorrect removal')
        accumulator = accumulator * pow(element(r), -1, P) % P
    for k, r in ad.items():
        if k in state:
            raise ValueError('existing outpoint')
        state[k] = r
        accumulator = accumulator * element(r) % P
    if full(state.values()) != accumulator:
        raise ValueError('incremental/full-set discrepancy')
    return state, accumulator


def verify(trace):
    if trace['schema'] != 'rq01-dag-trace-v1':
        raise ValueError('schema')
    initial = decode(trace['base']['records'])
    states = {trace['base']['hash']: (initial, full(initial.values()))}
    edges = []
    for b in trace['blocks']:
        if b['hash'] in states or b['parent'] not in states:
            raise ValueError('parent/identity')
        s, a = change(*states[b['parent']], b['remove'], b['add'])
        d = digest(a)
        if not all(b[k] == d for k in ('header_root','store_root','rebuilt_root')):
            raise ValueError('native block root mismatch')
        states[b['hash']] = (s, a)
        edges.append({'block': b['hash'], 'root': d, 'records': len(s)})
    observations = []
    for o in trace['observations']:
        if o['sink'] not in states:
            raise ValueError('unknown sink')
        s, a = change(*states[o['sink']], o['remove'], o['add'])
        actual = decode(o['records'])
        d = digest(a)
        if s != actual or d != o['native_root'] or d != o['rebuilt_root']:
            raise ValueError('native virtual root or full map mismatch')
        observations.append({'sink': o['sink'], 'root': d, 'records': len(s)})
    if not edges or not observations:
        raise ValueError('empty trace')
    return {'block_roots': edges, 'virtual_roots': observations}


def verify_vectors():
    if digest(1) != EMPTY:
        raise AssertionError('empty native vector')
    data = [bytes([i]) + bytes(31) for i in range(3)]
    a = element(data[0]) * element(data[1]) * pow(element(data[2]), -1, P) % P
    if digest(a) != VECTOR:
        raise AssertionError('nonempty native vector')


def main(path):
    verify_vectors()
    raw = Path(path).read_bytes()
    if zipfile.is_zipfile(path):
        with zipfile.ZipFile(path) as z:
            trace_raw = z.read('rq01-native-trace.json')
    else:
        trace_raw = raw
    trace = json.loads(trace_raw)
    result = verify(trace)
    def change_record(t):
        o = t['observations'][0]
        row = bytearray.fromhex(o['records'][0]); row[44] ^= 1
        o['records'][0] = row.hex()
    mutations = {
        'block_header_root': lambda t: t['blocks'][0].update(header_root='00'*32),
        'virtual_root': lambda t: t['observations'][0].update(native_root='00'*32),
        'virtual_amount': change_record,
        'virtual_duplicate': lambda t: t['observations'][0]['records'].append(t['observations'][0]['records'][0]),
        'missing_parent': lambda t: t['blocks'][0].update(parent='unknown'),
        'wrong_base_metadata': lambda t: t['base']['records'].__setitem__(0, t['base']['records'][0][:72] + 'ff' + t['base']['records'][0][74:]),
    }
    rejected = []
    for name, mutate in mutations.items():
        t = copy.deepcopy(trace); mutate(t)
        try:
            verify(t)
        except ValueError:
            rejected.append(name)
        else:
            raise AssertionError('accepted mutation: '+name)
    print(json.dumps({'artifact_sha256':hashlib.sha256(raw).hexdigest(),
                      'trace_sha256':hashlib.sha256(trace_raw).hexdigest(),
                      'source':trace['source'], 'native_vectors':2,
                      'block_roots_verified':len(result['block_roots']),
                      'virtual_roots_verified':len(result['virtual_roots']),
                      'negative_cases_rejected':rejected, **result, 'result':'PASS'}, indent=2))


if __name__ == '__main__':
    if len(sys.argv) != 2:
        raise SystemExit('usage: rq01_native_muhash_verify.py TRACE.json or ARTIFACT.zip')
    main(sys.argv[1])

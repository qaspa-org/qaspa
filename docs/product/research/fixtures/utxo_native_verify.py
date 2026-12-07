#!/usr/bin/env python3
"""Compare independently generated C++ roots and counters to Python RQ01.
Build C++ with -O3 -std=c++17 -Wall -Wextra -Werror and link libsodium.
Run with the executable path; stdout is JSON. No production or disk benchmark.
"""
import json
import platform
import statistics
import subprocess
import sys
from pathlib import Path
from utxo_persistent_trie_spike import Trie, Queue, record, key


def check(executable, n, batch):
    reps = 3
    t, q = Trie(), Queue()
    initial = sorted((record(i) for i in range(n)), key=key)
    node = t.build(initial)
    q.apply([], initial)
    roots = {"initial": [t.root(node).hex(), q.root().hex()]}
    t.m.reset(); q.m.reset()
    expected = initial.copy()
    for i in range(0, 2048, batch):
        rm, ad = [], []
        for j in range(i, min(i + batch, 2048)):
            pos = (7919*j) % n
            rm.append(initial[pos]); a = record(n+j); ad.append(a); expected[pos] = a
        node = t.apply(node, rm, ad); q.apply(rm, ad)
        roots[i] = [t.root(node).hex(), q.root().hex()]
    counters = [t.m.calls, q.m.calls, t.m.bytes, q.m.bytes]
    assert set(t.entries(node)) == set(expected)
    assert t.root(node) == t.root(t.build(expected)); q.verify(expected)
    del t, q, node, initial, expected
    output = subprocess.check_output([executable, str(n), str(batch), str(reps)], text=True)
    rows, seen, oracle, initial_seen, rec_seen = [], set(), set(), set(), 0
    for line in output.splitlines():
        kind, *fields = line.split()
        if kind == "record0":
            assert fields == [record(0).hex()]; rec_seen += 1
        elif kind == "initial":
            rep = int(fields[0]); assert rep not in initial_seen and fields[1:] == roots["initial"]; initial_seen.add(rep)
        elif kind == "block":
            rep, i = map(int, fields[:2]); assert (rep, i) not in seen and fields[2:] == roots[i]; seen.add((rep, i))
        elif kind == "metrics":
            rep = int(fields[0]); assert list(map(int, fields[3:])) == counters; rows.append([rep, float(fields[1]), float(fields[2])])
        elif kind == "oracle":
            rep = int(fields[0]); assert rep not in oracle and fields[1:] == ["PASS"]; oracle.add(rep)
        else:
            raise AssertionError(line)
    assert seen == {(r, i) for r in range(reps) for i in range(0, 2048, batch)}
    assert initial_seen == oracle == set(range(reps)) and rec_seen == 1 and sorted(r[0] for r in rows) == list(range(reps))
    return dict(n=n, batch=batch, reps=reps, root_pairs_checked=len(seen)+reps,
                trie_hashes=counters[0], queue_hashes=counters[1], trie_bytes=counters[2], queue_bytes=counters[3],
                native_ms=rows, trie_median_ms=statistics.median(r[1] for r in rows),
                queue_median_ms=statistics.median(r[2] for r in rows), result="PASS")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Run without -O")
    executable = str(Path(sys.argv[1]).resolve())
    print(json.dumps(dict(platform=platform.machine(), python=platform.python_version(),
                          compiler=subprocess.check_output(["g++", "--version"], text=True).splitlines()[0],
                          cases=[check(executable, n, batch) for n, batch in [(10000, 1), (10000, 32), (200000, 32), (200000, 128)]]), indent=2))

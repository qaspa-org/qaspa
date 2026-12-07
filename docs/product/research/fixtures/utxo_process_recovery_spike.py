#!/usr/bin/env python3
"""Process-crash test of synthetic UTXO/queue snapshot publication using SQLite WAL.
Not RocksDB, not power-loss, not real consensus or a proposed persistence layout.
"""
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import sys
from tempfile import TemporaryDirectory
from utxo_persistent_trie_spike import Queue, Trie, record
from utxo_snapshot_spike import import_queue

N = 1024
PHASES = ('begin', 'records', 'events', 'meta', 'committed')


def connect(path):
    db = sqlite3.connect(path, isolation_level=None)
    assert db.execute('PRAGMA journal_mode=WAL').fetchone()[0] == 'wal'
    db.execute('PRAGMA synchronous=FULL')
    assert db.execute('PRAGMA synchronous').fetchone()[0] == 2
    return db


def build(branch):
    records = [record(i) for i in range(N)]
    q, t = Queue(), Trie()
    q.apply([], records)
    node = t.build(records)
    if branch:
        for i in range(32):
            old, new = records[i], record(N + 100 * branch + i)
            if i % 7 == 0:
                new = old[:36] + (N + 100 * branch + i).to_bytes(8, 'little') + old[44:]
            records[i] = new
            q.apply([old], [new]); node = t.apply(node, [old], [new])
    return records, q, t.root(node)


def publish(db, branch, phase=None):
    records, q, tr = build(branch)
    def cut(name):
        if name == phase:
            # Actual process exit: no destructors, connection close or explicit rollback.
            os._exit(77)
    db.execute('BEGIN IMMEDIATE'); cut('begin')
    db.execute('DELETE FROM utxo')
    db.executemany('INSERT INTO utxo VALUES (?,?)', ((r[:36], r) for r in records)); cut('records')
    db.execute('DELETE FROM event')
    db.executemany('INSERT INTO event VALUES (?,?)', enumerate(q.events)); cut('events')
    db.execute('INSERT OR REPLACE INTO meta VALUES (1,?,?,?,?,?)', (branch, q.head, q.tail, q.root(), tr)); cut('meta')
    db.execute('COMMIT'); cut('committed')


def observe(path, branch):
    expected, q, tr = build(branch)
    db = connect(path)
    try:
        # A single read transaction: both commitments, records and log share one visibility boundary.
        db.execute('BEGIN')
        assert db.execute('PRAGMA integrity_check').fetchone()[0] == 'ok'
        actual, h, tail, root, tree = db.execute('SELECT epoch,head,tail,qroot,troot FROM meta').fetchone()
        records = tuple(r[0] for r in db.execute('SELECT record FROM utxo ORDER BY key'))
        events = tuple(r[0] for r in db.execute('SELECT event FROM event ORDER BY idx'))
        db.execute('COMMIT')
        assert actual == branch and set(records) == set(expected)
        assert (h, tail, root, tree) == (q.head, q.tail, q.root(), tr)
        assert events == tuple(q.events)
        recovered = import_queue((h, tail, events, records), q.root(), N)
        t = Trie(); node = t.build(records); assert t.root(node) == tr
        for i in range(16):
            old, new = expected[100+i], record(100000+i)
            recovered.apply([old],[new]); q.apply([old],[new]); assert recovered.root() == q.root()
            node = t.apply(node,[old],[new]); expected[100+i] = new
        assert t.root(node) == t.root(t.build(expected))
    finally:
        db.close()


def run():
    checks = []
    with TemporaryDirectory() as d:
        for branch in (1, 2):
            for phase in PHASES:
                path = str(Path(d) / f'{branch}-{phase}.sqlite')
                db = connect(path)
                db.executescript('''CREATE TABLE utxo(key BLOB PRIMARY KEY, record BLOB NOT NULL);
                    CREATE TABLE event(idx INTEGER PRIMARY KEY, event BLOB NOT NULL);
                    CREATE TABLE meta(id INTEGER PRIMARY KEY CHECK(id=1), epoch INTEGER NOT NULL,
                        head BLOB NOT NULL, tail BLOB NOT NULL, qroot BLOB NOT NULL, troot BLOB NOT NULL);''')
                # Publish A, then switch from A to sibling B built from the same original parent.
                initial = 0 if branch == 1 else 1
                publish(db, initial); db.close()
                child = subprocess.run([sys.executable, __file__, 'child', path, str(branch), phase], check=False)
                assert child.returncode == 77
                wanted = branch if phase == 'committed' else initial
                observe(path, wanted)
                checks.append(dict(branch=branch, initial=initial, cut=phase, observed=wanted, result='PASS'))
    return dict(sqlite=sqlite3.sqlite_version, records=N, mutations_per_branch=64,
                process_exits=len(checks), continuation_pairs=16*len(checks),
                phases=checks, result='PASS')


if __name__ == '__main__':
    if not __debug__: raise RuntimeError('Run without -O')
    if len(sys.argv) > 1:
        assert sys.argv[1] == 'child'
        publish(connect(sys.argv[2]), int(sys.argv[3]), sys.argv[4]); raise AssertionError('missing cut')
    print(json.dumps(run(),indent=2))

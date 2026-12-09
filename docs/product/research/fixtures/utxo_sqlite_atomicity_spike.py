#!/usr/bin/env python3
"""Research ONLY: SQLite atomic-write vs split-write durability illustration.

Maps *toy* Queue live records + events + head/tail/header root into one SQLite
transaction. SQLite WAL/FULL is NOT RocksDB's actual transaction semantics;
this does not exercise crash/power loss, Qaspa's pruning or actual BlockDAG.
Run python3 docs/product/research/fixtures/utxo_sqlite_atomicity_spike.py
"""
import sqlite3
import tempfile
from pathlib import Path

from hash_queue_consensus_regressions_min import Queue, h, record


def connect(path):
    c = sqlite3.connect(path)
    c.execute('PRAGMA journal_mode=WAL')
    c.execute('PRAGMA synchronous=FULL')
    c.executescript('''
    CREATE TABLE IF NOT EXISTS utxo (id INTEGER PRIMARY KEY, value BLOB NOT NULL);
    CREATE TABLE IF NOT EXISTS queue (pos INTEGER PRIMARY KEY, sign INTEGER NOT NULL, id INTEGER NOT NULL, digest BLOB NOT NULL);
    CREATE TABLE IF NOT EXISTS meta (id INTEGER PRIMARY KEY CHECK(id=1), head BLOB NOT NULL, tail BLOB NOT NULL, length INTEGER NOT NULL, root BLOB NOT NULL);
    ''')
    c.commit()
    return c


def replace_queue_only(c, q):
    c.execute('DELETE FROM queue')
    c.executemany('INSERT INTO queue VALUES (?,?,?,?)',
      [(n, 1 if sign else 0, key, d) for n, (sign, key, d) in enumerate(q.events)])
    c.execute('DELETE FROM meta')
    c.execute('INSERT INTO meta VALUES (1,?,?,?,?)',
              (q.head, q.tail, len(q.events), q.root()))


def replace_all(c, q):
    c.execute('DELETE FROM utxo')
    c.executemany('INSERT INTO utxo VALUES (?,?)', sorted(q.live.items()))
    replace_queue_only(c, q)


def check(c):
    m = c.execute('SELECT head,tail,length,root FROM meta WHERE id=1').fetchone()
    if not m:
        raise ValueError('missing state root')
    head, tail, length, root = m
    events = tuple((bool(sign), key, d) for sign, key, d in
                   c.execute('SELECT sign,id,digest FROM queue ORDER BY pos'))
    live = dict(c.execute('SELECT id,value FROM utxo'))
    if h(b'toy/root', head + length.to_bytes(8,'big') + tail, 32) != root:
        raise ValueError('root mismatch')
    if len(events) != length:
        raise ValueError('event count mismatch')
    tip, last = head, {}
    for ev in events:
        tip = h(b'toy/link', tip + (b'+' if ev[0] else b'-') + ev[2])
        last[ev[1]] = ev[0]
    if tip != tail or {k for k, plus in last.items() if plus} != set(live):
        raise ValueError('queue and UTXO records disagree')
    if length > 2 * len(live) + 2:
        raise ValueError('queue bound')
    for sign, key, dig in events:
        if key in live and dig != record(key, live[key]):
            raise ValueError('record body mismatch')
    return True


def run():
    with tempfile.TemporaryDirectory(prefix='qaspa-toy-queue-sqlite-') as temp:
        path = Path(temp) / 'toy-state.db'
        c = connect(path)
        old = Queue()
        for key in range(16):
            old.create(key, bytes([key + 1]) * 8)
        with c:
            replace_all(c, old)
        assert check(c)
        from copy import deepcopy
        new = deepcopy(old)
        new.spend(5)
        new.create(99, b'abcdefgh')
        try:
            with c:
                c.execute('DELETE FROM utxo WHERE id=5')
                c.execute('INSERT INTO utxo VALUES (?,?)', (99, b'abcdefgh'))
                raise RuntimeError('injected rollback before queue update')
        except RuntimeError:
            pass
        c.close()
        c = connect(path)
        assert check(c)
        assert c.execute('SELECT COUNT(*) FROM utxo WHERE id=5').fetchone()[0] == 1

        # Intentionally wrong split commits: UTXOs new, queue/root old.
        with c:
            c.execute('DELETE FROM utxo WHERE id=5')
            c.execute('INSERT INTO utxo VALUES (?,?)', (99, b'abcdefgh'))
        c.close()
        c = connect(path)
        try:
            check(c)
            raise AssertionError('split update unexpectedly looked consistent')
        except ValueError:
            pass
        with c:
            replace_all(c, old)
        assert check(c)
        with c:
            replace_all(c, new)
        c.close()
        c = connect(path)
        assert check(c)
        assert c.execute('SELECT COUNT(*) FROM utxo WHERE id=99').fetchone()[0] == 1
        c.close()
    print('PASS: atomic rollback retains old state; split write detected; atomic new state reopens')
    print('LIMIT: SQLite transaction toy, NOT Qaspa RocksDB or power-loss E2E')


if __name__ == '__main__':
    run()

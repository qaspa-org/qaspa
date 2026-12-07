#!/usr/bin/env python3
"""RQ01 pruning-page epoch model; no real node, concurrency or production defect claim.
Models pinned Core sender's before/page/after checks and separate committed cursor.
"""
from itertools import combinations
import json
from utxo_persistent_trie_spike import Trie, record, key

# Use a common txid and explicit little-endian output index so page order is known.
def rec(i):
    r = record(i)
    return bytes(32) + i.to_bytes(4, 'little') + r[36:]

SETS = tuple(tuple(rec(i) for i in ids) for ids in ((1, 2, 3, 5), (1, 3, 4, 5), (1, 4, 5, 6)))


def page(records, cursor=None, limit=2, strict=False):
    rows = [r for r in records if cursor is None or key(r) >= cursor]
    if cursor is not None:
        # Existing seek_iterator skip_first skips one row unconditionally.
        if strict and (not rows or key(rows[0]) != cursor):
            return None
        rows = rows[1:]
    return tuple(rows[:limit])


def schedules(nw, nr):
    for writers in combinations(range(nw+nr), nw):
        w = set(writers)
        yield ''.join('W' if i in w else 'R' for i in range(nw+nr))


def run(schedule, expected, strict):
    marker = pos = w = r = 0
    accepted = True
    response = None
    observed_pos = None
    for op in schedule:
        if op == 'W':
            # Marker update precedes per-chain-block DB batches.
            if w == 0:
                marker = 2
            else:
                pos = w
            w += 1
        else:
            if r in (0, 2):
                accepted &= marker == expected
            else:
                observed_pos = pos
                # Position and UTXO data read under same modeled metadata lock.
                accepted &= not strict or pos == expected
                response = page(SETS[pos])
            r += 1
    return accepted, observed_pos, response


def enumerate_epoch():
    rows = []
    for expected in (0, 2):
        for strict in (False, True):
            correct = wrong = rejected = 0
            witness = None
            for order in schedules(3, 3):
                accepted, position, got = run(order, expected, strict)
                if not accepted:
                    rejected += 1
                elif position == expected and got == page(SETS[expected]):
                    correct += 1
                else:
                    wrong += 1
                    witness = witness or {'schedule': order, 'advertised': expected, 'actual_position': position}
            rows.append(dict(expected=expected,guard='marker+position' if strict else 'marker_only',
                             schedules=correct+wrong+rejected,correct=correct,mislabeled=wrong,rejected=rejected,witness=witness))
            if strict:
                assert wrong == 0
    assert rows[2]['mislabeled'] > 0
    return rows


def multi_page():
    # Writer already advertised epoch 2; page 1 arrives from old set before cursor catches up.
    old = page(SETS[0]); cursor = key(old[-1]); assert cursor not in {key(r) for r in SETS[2]}
    got = old + page(SETS[2], cursor)
    # Continue from last returned cursor (stable new set after transition).
    got += page(SETS[2], key(got[-1]))
    assert page(SETS[2], cursor, strict=True) is None
    t = Trie(); expected = t.root(t.build(SETS[2])); received = t.root(t.build(got))
    assert expected != received
    # All authentic stable pages join without omissions or repeats; verify the full root.
    stable = []; cursor = None
    while True:
        rows = page(SETS[2], cursor, strict=True)
        assert rows is not None
        stable.extend(rows)
        if len(rows) < 2:
            break
        cursor = key(rows[-1])
    assert tuple(stable) == SETS[2] and t.root(t.build(stable)) == expected
    indices = lambda xs: [int.from_bytes(r[32:36], 'little') for r in xs]
    return dict(mixed_indices=indices(got),expected_indices=indices(SETS[2]),
                root_mismatch=True,strict_cursor_rejects=True,stable_exact_root=True)


def transitional():
    # An advertised/current-position pair alone does not attest a completed import.
    # Stage visibility is not modeled, so this does not establish real network reachability.
    cases=[]
    for stable, matches in ((False,False),(False,True),(True,True),(True,False)):
        allowed=stable and matches
        cases.append(dict(stable=stable,position_matches=matches,guard_allows=allowed))
    assert sum(c['guard_allows'] for c in cases)==1
    return cases


if __name__ == '__main__':
    if not __debug__:
        raise RuntimeError('assertions required')
    print(json.dumps(dict(source='synthetic source-shaped interleaving model only',
                          single_page=enumerate_epoch(),multiple_pages=multi_page(),
                          transitional_import=transitional(),result='PASS'),indent=2))

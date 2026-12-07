#!/usr/bin/env python3
"""Exact live/stale projection of unique-identity six-pop queue; not consensus."""
import json
from collections import deque


def explore(cap):
    pending = deque([b''])
    seen = {b''}
    transitions = 0
    best_l, best_n, witness = 0, 1, b''
    while pending:
        state = pending.popleft()
        n = state.count(1)
        assert len(state) <= 2 * n, (state, n)
        if n and len(state) * best_n > best_l * n:
            best_l, best_n, witness = len(state), n, state
        successors = []
        if n < cap:
            successors.append(state + b'\x01')
        for i, marker in enumerate(state):
            if marker != 1:
                continue
            marked = state[:i] + b'\x00' + state[i + 1:] + b'\x00'
            count = min(6, len(marked))
            successors.append(marked[count:] + bytes(x for x in marked[:count] if x == 1))
        for child in successors:
            transitions += 1
            assert len(child) <= 2 * child.count(1)
            if child not in seen:
                seen.add(child)
                pending.append(child)
    return dict(max_live=cap, states=len(seen), transitions=transitions,
                max_ratio_numerator=best_l, max_ratio_denominator=best_n,
                witness=''.join('L' if x else 'D' for x in witness), result='PASS')


if __name__ == '__main__':
    if not __debug__:
        raise RuntimeError('assertions required')
    print(json.dumps({'schema': 1, 'model': 'unique identity; append before six pops; L=live marker; D=permanently stale marker',
                      'runs': [explore(cap) for cap in (6, 10, 14, 18)]}, indent=2))

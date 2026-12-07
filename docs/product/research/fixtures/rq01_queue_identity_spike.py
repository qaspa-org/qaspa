#!/usr/bin/env python3
"""Research only: exact record identity prerequisite of queue-size bound.
No real transactions, consensus, or cryptographic collision. Each action is a
separate abstract block; the recreate control either reuses a full identity or
uses a new accepting DAA score for the same synthetic outpoint.
"""
import json
from collections import deque
from random import Random

WITNESS = (1, 1, 5, 2, 2, 2, 0, 0, 0, 4, 4, 2, 5, 1)


def run(slots, spends, fresh):
    q = deque((1, (x, 0)) for x in range(slots))
    live = {x: (x, 0) for x in range(slots)}
    highest = 0.0
    checks = 0
    for height, x in enumerate(spends, 1):
        old = live.pop(x)
        q.append((0, old))
        # Fixed six-step cleanup; use whole-record identity, not outpoint alone.
        remaining = set(live.values())
        for _ in range(min(6, len(q))):
            op, record = q.popleft()
            if op and record in remaining:
                q.append((op, record))
        for phase in ('spend', 'create'):
            if phase == 'create':
                record = (x, height) if fresh else old
                live[x] = record
                q.append((1, record))
            last = {record: op for op, record in q}
            assert {r for r, op in last.items() if op} == set(live.values())
            bound = 2 * len(live) + 2
            highest = max(highest, len(q) / bound)
            checks += 1
            if len(q) > bound:
                return {'steps_checked': checks, 'cycle': height, 'phase': phase,
                        'live': len(live), 'events': len(q), 'bound': bound,
                        'queue': list(q), 'max_ratio': highest, 'bound_ok': False}
    return {'steps_checked': checks, 'live': len(live), 'events': len(q),
            'max_ratio': highest, 'bound_ok': True}


def main():
    reused = run(6, WITNESS, False)
    assert not reused['bound_ok']
    assert (reused['cycle'], reused['phase'], reused['live'], reused['events'], reused['bound']) == (14, 'spend', 5, 13, 12)
    fresh_witness = run(6, WITNESS, True)
    assert fresh_witness['bound_ok']
    # Same-slot recreation with a new full record identity at each later block.
    # Deterministic synthetic workload, not a chain-reachability proof.
    rows = []
    for n in (6, 16, 64):
        rng = Random(20261207 + n)
        result = run(n, [rng.randrange(n) for _ in range(25000)], True)
        assert result['bound_ok']
        rows.append({'slots': n, **result})
    print(json.dumps({'scope': __doc__.strip(), 'witness_slots': 6,
                      'spend_slots': WITNESS, 'exact_identity_reuse': reused,
                      'fresh_accepting_daa_control': fresh_witness,
                      'fresh_daa_random': rows,
                      'fresh_daa_steps': sum(r['steps_checked'] for r in rows),
                      'result': 'PASS (conditional size invariant, no production exploit)'}, indent=2))


if __name__ == '__main__':
    if not __debug__:
        raise RuntimeError('assertions required')
    main()

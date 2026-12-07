"""Same-root cleanup classification only: synthetic, not threaded or native."""
from collections import deque
from hashlib import blake2b
from itertools import islice
import json
import random


def h(tag, *parts, n=48):
    return blake2b(b'RQ01/parallel/v1/' + tag + b''.join(parts), digest_size=n).digest()


class Queue:
    def __init__(self):
        self.head = self.tail = h(b'init')
        self.events = deque()
        self.live = set()

    def append(self, event):
        self.events.append(event)
        self.tail = h(b'link', self.tail, event[0], event[1])

    def pop(self):
        e = self.events.popleft()
        self.head = h(b'link', self.head, e[0], e[1])
        return e

    def baseline(self, rm, ad):
        for d in rm:
            self.live.remove(d)
            self.append((b'-', d))
            for _ in range(min(6, len(self.events))):
                e = self.pop()
                if e[0] == b'+' and e[1] in self.live:
                    self.append(e)
        self.add(ad)

    def add(self, ad):
        for d in ad:
            assert d not in self.live
            self.live.add(d)
            self.append((b'+', d))

    def planned(self, rm, ad):
        # The original prefix must be long enough: no appended event is consumed.
        if len(self.events) < 6 * len(rm):
            self.baseline(rm, ad)
            return False
        removed_at = {d: j for j, d in enumerate(rm)}
        assert len(removed_at) == len(rm)
        prefix = list(islice(self.events, 6 * len(rm)))
        plans = []
        for j in range(len(rm)):
            group = prefix[6*j:6*(j+1)]
            plans.append([(e, e[0] == b'+' and e[1] in self.live
                           and removed_at.get(e[1], len(rm)) > j) for e in group])
        # Only classification can run independently. Each endpoint chain remains ordered.
        for d, plan in zip(rm, plans):
            self.live.remove(d)
            self.append((b'-', d))
            for e, keep in plan:
                assert self.pop() == e
                if keep:
                    self.append(e)
        self.add(ad)
        return True

    def root(self):
        return h(b'root', self.head, len(self.events).to_bytes(8,'big'), self.tail,n=32)

    def verify(self):
        last = {}
        x = self.head
        for op,d in self.events:
            x = h(b'link', x, op, d)
            last[d] = op
        assert x == self.tail
        assert {d for d,op in last.items() if op==b'+'} == self.live
        assert len(self.events) <= 2 * len(self.live) + 2


def main():
    rng = random.Random(20261207)
    counts = dict(transitions=0, fast=0, fallback=0, spends=0,
                  adds=0, fast_nonempty=0, exact_boundary=0, below_boundary=0, full_openings=0)
    serial = 0
    def fresh(n):
        nonlocal serial
        result = [h(b'record',i.to_bytes(8,'big')) for i in range(serial,serial+n)]
        serial += n
        return sorted(result)
    def compare(a,b,rm,ad):
        assert len(set(rm))==len(rm) and len(set(ad))==len(ad)
        assert set(rm) <= a.live and not set(ad) & a.live
        delta=len(a.events)-6*len(rm)
        counts['exact_boundary'] += delta==0 and bool(rm)
        counts['below_boundary'] += delta==-1 and bool(rm)
        a.baseline(rm,ad)
        fast=b.planned(rm,ad)
        assert fast==(delta>=0)
        assert a.root()==b.root()
        assert a.head==b.head and a.tail==b.tail
        assert a.events==b.events and a.live==b.live
        counts['transitions']+=1
        counts['fast']+=fast
        counts['fast_nonempty']+=fast and bool(rm)
        counts['fallback']+=not fast
        counts['spends']+=len(rm)
        counts['adds']+=len(ad)
    # Exact boundary and just-below cases for s=1..16, including drains.
    for s in range(1,17):
        for n in (6*s-1,6*s,6*s+1):
            a,b=Queue(),Queue()
            compare(a,b,[],fresh(n))
            compare(a,b,sorted(a.live)[:s],fresh(s))
            a.verify();b.verify();counts['full_openings']+=2
    # Random mixtures of tiny/large, spend-heavy and create-heavy blocks.
    for initial in (0,6,32,200,2000):
        for mode in ('steady','oldest','newest','burst'):
            a,b=Queue(),Queue()
            compare(a,b,[],fresh(initial))
            for step in range(240):
                ordered=sorted(a.live)
                max_spend=min(len(ordered),32)
                if mode=='burst' and step%17==0:
                    count=min(len(ordered),128)
                else:
                    count=rng.randrange(max_spend+1)
                if mode=='oldest':
                    # Use actual queue position among live creation events.
                    candidates=list(dict.fromkeys(d for op,d in a.events if op==b'+' and d in a.live))
                    rm=sorted(candidates[:count])
                elif mode=='newest':
                    candidates=list(dict.fromkeys(d for op,d in reversed(a.events) if op==b'+' and d in a.live))
                    rm=sorted(candidates[:count])
                else:
                    rm=sorted(rng.sample(ordered,count))
                nadd=max(0,count+rng.randrange(-4,5))
                compare(a,b,rm,fresh(nadd))
                if step%24==0:
                    a.verify();b.verify();counts['full_openings']+=2
            # Full drain is deliberately outside the fast-path precondition when needed.
            compare(a,b,sorted(a.live),[])
            a.verify();b.verify();counts['full_openings']+=2
    assert counts['fast'] and counts['fallback']
    assert counts['exact_boundary']>=16 and counts['below_boundary']>=16
    print(json.dumps(counts,sort_keys=True))


if __name__=='__main__':
    main()

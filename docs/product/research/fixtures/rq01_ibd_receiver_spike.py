"""RQ-01 bounded receiver model; not a MuHash collision or Rust/P2P test."""
from itertools import product
import json

RECORDS = ((0, 0), (0, 1), (1, 0), (1, 1))
CHUNKS = ((),) + tuple((r,) for r in RECORDS) + tuple(product(RECORDS, repeat=2))

def model(chunks, strict):
    # Integers model DB key *byte* order. Rows model the incoming multiset;
    # db models RocksDB last-write-wins keys. No actual hash is used.
    rows, db, last, empty_seen = [], {}, None, False
    for i, chunk in enumerate(chunks):
        if strict:
            if empty_seen or len(chunk) > 2:
                return None
            if not chunk:
                # Pinned sender emits one empty final page for an empty set or
                # when the previous page was full. DONE immediately is OK too.
                if i and len(chunks[i-1]) != 2:
                    return None
                empty_seen = True
            for key, _ in chunk:
                if last is not None and key <= last:
                    return None
                last = key
        for key, value in chunk:
            rows.append((key, value))
            db[key] = value
    return sorted(rows), sorted(db.items())

def main():
    counts = dict(streams=0, legacy_mismatch=0, guarded_rejections=0,
                  guarded_accepted=0, guarded_mismatch=0, honest_orders=0)
    # All streams of up to 3 pages of at most 2 records over 2 keys/2 values.
    for size in range(4):
        for chunks in product(CHUNKS, repeat=size):
            counts["streams"] += 1
            legacy = model(chunks, False)
            guarded = model(chunks, True)
            counts["legacy_mismatch"] += legacy[0] != legacy[1]
            if guarded is None:
                counts["guarded_rejections"] += 1
            else:
                counts["guarded_accepted"] += 1
                counts["guarded_mismatch"] += guarded[0] != guarded[1]
                assert guarded == legacy
    for a,b in product(range(2), repeat=2):
        records = ((0,a),(1,b))
        for stream in ((records,), (records,()), ((records[0],),(records[1],))):
            assert model(stream, True) == model(stream, False)
            counts["honest_orders"] += 1
    assert model(((),), True) == ([],[])
    assert model(((),(),), True) is None
    assert model(((),((0,0),)), True) is None
    assert model((((0,0),),()), True) is None
    assert model((((0,0),(1,0)),((1,1),)), True) is None
    assert counts["legacy_mismatch"] > 0
    assert counts["guarded_mismatch"] == 0
    print(json.dumps(counts, sort_keys=True))

if __name__ == "__main__":
    main()

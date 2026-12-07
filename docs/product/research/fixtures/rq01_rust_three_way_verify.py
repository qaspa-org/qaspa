#!/usr/bin/env python3
"""Independent compiled roots and explicit execution verification."""
from pathlib import Path
import re
import sys

def read(path,prefix):
    return [line.strip().split() for line in Path(path).read_text().splitlines()
            if line.strip().startswith(prefix)]

rust=read(sys.argv[1],"RQ01_ROOT ")
cpp=read(sys.argv[2],"initial ")+read(sys.argv[2],"block ")
assert len(rust)==len(cpp)==65
for r,c in zip(rust,cpp):
    assert c[1]=="0"
    assert r[1:]==[c[0],*c[2:]], (r,c)
lines=Path(sys.argv[1]).read_text().splitlines()
rows=[line for line in lines if line.startswith("RQ01_RUST3 n=")]
assert len(rows)==13 and all(line.endswith(" PASS") for line in rows)
observed=set()
for row in rows:
    match=re.match(r"RQ01_RUST3 n=(\d+) batch=(\d+) rep=(\d+) ",row)
    assert match
    observed.add(tuple(map(int,match.groups())))
expected={(n,b,r) for n,b,reps in [(10000,1,3),(10000,32,3),(200000,32,3),(200000,128,3),(1000000,32,1)] for r in range(reps)}
assert observed==expected
assert "RQ01_RUST3 COMPLETE rows=13" in lines
assert "oracle 0 PASS" in Path(sys.argv[2]).read_text().splitlines()
print("RQ01_RUST3_CROSSCHECK PASS roots=65 rows=13")

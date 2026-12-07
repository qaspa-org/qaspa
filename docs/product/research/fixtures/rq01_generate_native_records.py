#!/usr/bin/env python3
"""Same synthetic record layout as the published native reference; no production data."""
import hashlib
import struct
import sys


def h(data):
    return hashlib.blake2b(data, digest_size=32).digest()


with open(sys.argv[1], "wb") as f:
    for i in range(1_000_000 + 2048):
        tx = h(struct.pack("<Q", i))
        script = h(b"synthetic-script" + tx)
        f.write(tx + struct.pack("<IQQBHQ", i % 65537, i, 1000 + i % 100,
                                 i % 11 == 0, 1, len(script)) + script)

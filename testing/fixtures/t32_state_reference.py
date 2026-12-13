#!/usr/bin/env python3
"""Independent T32 encoding/root vectors; synthetic records, not accepted chain history.

Uses Python's standard-library BLAKE2b and a sorted bulk construction. It does not
call the Rust encoder or incremental update implementation, and is not a
production bounded-memory snapshot importer or a cryptographic proof.
"""

import hashlib
import json
import struct


def digest(kind, payload=b""):
    domain = ("QaspaUtxo" + kind + "T32V1").encode("ascii")
    return hashlib.blake2b(payload, key=domain, digest_size=32).digest()


def key(record):
    return record["txid"] + struct.pack("<I", record["index"])


def encode(record):
    script = record["script"]
    return (
        key(record)
        + struct.pack("<QQBH", record["daa"], record["amount"], record["coinbase"], record["version"])
        + struct.pack("<Q", len(script))
        + script
    )


def node(records):
    if not records:
        return digest("Empty")
    if len(records) == 1:
        return digest("Leaf", encode(records[0]))
    first, last = key(records[0]), key(records[-1])
    # The first differing bit of the extreme sorted keys is the canonical split.
    xor = int.from_bytes(first, "big") ^ int.from_bytes(last, "big")
    split = 288 - xor.bit_length()
    mask = 1 << (287 - split)
    pivot = next(i for i, record in enumerate(records) if int.from_bytes(key(record), "big") & mask)
    return digest("Branch", struct.pack("<H", split) + node(records[:pivot]) + node(records[pivot:]))


def root(records):
    ordered = sorted(records, key=key)
    if len({key(record) for record in ordered}) != len(ordered):
        raise ValueError("duplicate outpoint")
    return digest("Root", struct.pack("<Q", len(ordered)) + node(ordered))


def fixture(index=0, daa=0x0102030405060708):
    return dict(txid=bytes(range(32)), index=index, daa=daa, amount=100_000_000, coinbase=1, version=1, script=b"\x00\x01\xff")


def vectors():
    first = fixture()
    second = fixture(index=256)
    assert root([first, second]) == root([second, first])
    return dict(
        empty_node=digest("Empty").hex(),
        empty_root=root([]).hex(),
        first_record=encode(first).hex(),
        first_leaf=digest("Leaf", encode(first)).hex(),
        singleton_root=root([first]).hex(),
        pair_node=node(sorted([first, second], key=key)).hex(),
        pair_root=root([first, second]).hex(),
        changed_daa_root=root([fixture(daa=0x0102030405060709), second]).hex(),
    )


if __name__ == "__main__":
    print(json.dumps(vectors(), indent=2, sort_keys=True))

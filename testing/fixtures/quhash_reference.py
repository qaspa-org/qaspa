#!/usr/bin/env python3
"""Verify the QuHash v1 record and page vectors with the Python standard library.

The default checks the pinned fixture. --print emits independently calculated
values for inspection. Neither path imports Rust output or updates the fixture.
"""
import argparse
from hashlib import blake2b
import json
from pathlib import Path
from struct import pack


def digest(domain, data):
    return blake2b(data, digest_size=48, person=b"QuHash" + domain).digest()


def commitment(head, tail, length, count, skip=0):
    cursor = head + tail + pack("<QQQ", length, count, skip)
    return blake2b(cursor, digest_size=32, key=b"QuHashRoot").digest()


def record(txid_byte, index, daa, amount, coinbase, version, script):
    fields = pack("<IQQBHQ", index, daa, amount, coinbase, version, len(script))
    return bytes([txid_byte]) * 32 + fields + script + b"\x00"


def frame(events):
    # Reduce pages bottom-up, carrying an unpaired node unchanged.
    level = []
    for offset in range(0, len(events), 64):
        page = events[offset:offset + 64]
        level.append(digest(b"Page", pack("<Q", len(page)) + b"".join(page)))
    while len(level) > 1:
        parents = [digest(b"Node", a + b) for a, b in zip(level[::2], level[1::2])]
        if len(level) % 2:
            parents.append(level[-1])
        level = parents
    return level[0]


def link(before, events):
    return digest(b"LinkFrame", before + pack("<Q", len(events)) + frame(events))


def vectors():
    initial = digest(b"Init", b"")
    donor = record(0x11, 0x12345678, 0x0102030405060708, 123456789, 1, 0, bytes.fromhex("5121ac"))
    local = record(0xab, 7, 1001, 100000, 0, 1, bytes(range(32)))
    creation = [b"\xab" + digest(b"Record", local)]
    tail = link(initial, creation)
    values = {
        "initial": initial,
        "empty": commitment(initial, initial, 0, 0),
        "record": local,
        "record_digest": digest(b"Record", local),
        "page": frame(creation),
        "tail": tail,
        "create": commitment(initial, tail, 1, 1),
        "drain": commitment(tail, tail, 0, 0),
        "donor_record": donor,
        "donor_digest": digest(b"Record", donor),
    }

    # Synthetic events from 08c686251, crypto/quhash/src/tests.rs.
    events = [bytes([1 - i % 2]) + digest(b"Record", bytes([i // 2])) for i in range(257)]
    for n in [1, 63, 64, 65, 129, 257]:
        values[f"page_tree_{n}"] = frame(events[:n])
    tail = link(initial, events[:129])
    second = link(link(initial, events[:64]), events[64:129])
    values.update(
        full=commitment(initial, tail, 129, 1),
        split=commitment(initial, second, 129, 2),
        partial=commitment(initial, tail, 128, 1, 1),
        drained=commitment(tail, tail, 0, 0),
    )
    return {name: value.hex() for name, value in values.items()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--print", action="store_true", help="print the computed vectors")
    args = parser.parse_args()
    actual = vectors()
    if args.print:
        print(json.dumps(actual, indent=2))
        return
    expected = json.loads(Path(__file__).with_name("quhash_v1.json").read_text())
    if actual != expected:
        failed = sorted(key for key in expected.keys() | actual.keys() if actual.get(key) != expected.get(key))
        raise SystemExit(f"QuHash vector mismatch: {failed}")
    print(f"Verified {len(actual)} QuHash vectors")


if __name__ == "__main__":
    main()

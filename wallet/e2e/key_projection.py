#!/usr/bin/env python3
"""All-key preservation in the existing capacity CLI rehearsal; public projections only."""
import hashlib
import json
import os
import re
import sys
from pathlib import Path


ADDRESS = r"qaspa-qual31[0-9a-z]{59}" if os.environ.get("WALLET_PROFILE") == "pq-testnet-3" else r"qaspa-dev1[0-9a-z]+"


def canonical(projection):
    keys, batches = projection["keys"], projection["batches"]
    assert keys and batches, "empty key projection"
    assert all(len(row) == 4 and re.fullmatch(ADDRESS, row[0])
               and row[1] in ("Receive", "Change", "Payout")
               and type(row[2]) is int and row[2] >= 0
               and re.fullmatch(r"fresh|retired|allocated to \S+", row[3]) for row in keys), "invalid key row"
    assert all(len(row) == 2 and type(row[0]) is int and row[0] >= 0
               and re.fullmatch(r"[0-9a-f]{64}", row[1]) for row in batches), "invalid batch row"
    assert len({row[0] for row in keys}) == len(keys), "duplicate key address"
    assert len({row[0] for row in batches}) == len(batches), "duplicate batch"
    assert {row[2] for row in keys} == {row[0] for row in batches}, "missing or unused batch"
    return {"keys": sorted(keys), "batches": sorted(batches)}


def transcript(path):
    rows = [json.loads(line) for line in Path(path).read_text().splitlines()]
    assert rows and all(row["ok"] is True for row in rows), "incomplete CLI expectations"
    listings = [row["output"] for row in rows if row["command"] == "pq keys list"]
    assert len(listings) == 1, "expected one complete key listing"
    keys, batches = [], []
    for line in listings[0].splitlines():
        batch = re.fullmatch(r"batch ([0-9]+) ([0-9a-f]{64}): .+", line)
        key = re.fullmatch(r"\s+batch ([0-9]+) (Receive|Change|Payout) (" + ADDRESS + r") (fresh|retired|allocated to \S+)", line)
        if batch:
            batches.append([int(batch[1]), batch[2]])
        elif key:
            keys.append([key[3], key[2], int(key[1]), key[4]])
        else:
            assert not line.lstrip().startswith("batch "), "unparsed key or batch row"
    return canonical({"keys": keys, "batches": batches})


def digest(projection):
    return hashlib.sha256(json.dumps(projection, sort_keys=True, separators=(",", ":")).encode("ascii")).hexdigest()


def compare(before, after, *, restore=False, new_batch=None, allocations=()):
    """The only allowed changes are one named fresh batch, named change allocations, or restore retirement."""
    before, after = canonical(before), canonical(after)
    old = {row[0]: row for row in before["keys"]}
    new = {row[0]: row for row in after["keys"]}
    assert old.keys() <= new.keys(), "a retained key is missing"
    added = new.keys() - old.keys()
    old_batches, new_batches = dict(before["batches"]), dict(after["batches"])
    assert all(new_batches.get(batch) == value for batch, value in old_batches.items()), "retained batch changed"
    if new_batch is None:
        assert not added and new_batches.keys() == old_batches.keys(), "unexpected key or batch"
    else:
        batch, count = new_batch
        assert batch not in old_batches and new_batches.keys() - old_batches.keys() == {batch}, "wrong new batch"
        assert len(added) == count, "wrong number of new keys"
        assert all(new[address][1:] == ["Change", batch, "fresh"] for address in added), "wrong new key role/state"
    assigned = {operation: 0 for operation in allocations}
    assert len(assigned) == len(allocations), "duplicate expected allocation"
    for address, previous in old.items():
        current = new[address]
        assert previous[:3] == current[:3], "retained commitment/address, role or batch changed"
        state = "retired" if restore and previous[3] == "fresh" else previous[3]
        if current[3] == state:
            continue
        operation = current[3].removeprefix("allocated to ")
        assert not restore and previous[1] == "Change" and previous[3] == "fresh", "invalid key-state transition"
        assert current[3] == "allocated to " + operation and operation in assigned, "unrequested allocation"
        assigned[operation] += 1
    assert all(count == 1 for count in assigned.values()), "expected exactly one change allocation per payment"
    return {"before_keys": len(old), "after_keys": len(new),
            "before_projection_sha256": digest(before), "after_projection_sha256": digest(after),
            "fresh_to_retired": restore, "new_batch": new_batch, "allocated_operations": list(allocations)}


def main():
    work, first_id, next_batch, old_opened = sys.argv[1:]
    work = Path(work)
    fixture = canonical(json.loads((work / "input/capacity.json").read_text())["cli_keys_projection"])
    def read(name):
        return transcript(work / (name + ".out"))
    checks = {}
    checks["native_fixture_to_first_restore"] = compare(fixture, read("a0"), restore=True)
    checks["grow_preserving_every_old_key"] = compare(read("a0"), read("a2"), new_batch=(int(next_batch), 4))
    checks["ordinary_reopen_before_first_payment"] = compare(read("a2"), read("before"))
    checks["first_payment_change_allocation"] = compare(read("before"), read("first"), allocations=(first_id,))
    if old_opened == "1":
        checks["actual_old_reader"] = compare(read("first"), read("old_reader"))
        checks["actual_old_export_to_new_restore"] = compare(read("old_reader"), read("old_export_restored"), restore=True)
        old_result = "all-key read/export/restore verified"
    else:
        assert old_opened == "0", "invalid old reader outcome"
        old_result = "explicit no-write refusal; old export not run"
    checks["stale_backup_after_losing_working_copy"] = compare(read("a2"), read("restored"), restore=True)
    checks["complete_2048_key_read_only_scan"] = compare(read("scan_prepare"), read("scan-keys"))
    receipt = {"schema": "qaspa.wallet-key-preservation.v1", "checks": checks, "old_reader": old_result,
               "scope": "Every canonical address represents its full payment-key commitment; role, batch and state are compared for every key. Batch digests also bind material/version/suite, chain and ordered identities. Only existing public CLI output is read; seeds are not published."}
    (work / "key-preservation.json").write_text(json.dumps(receipt, indent=2, sort_keys=True) + "\n")
    print(f"WALLET_ALL_KEY_PRESERVATION_PASS: initial={len(fixture['keys'])} grown={checks['grow_preserving_every_old_key']['after_keys']} stale_restored={checks['stale_backup_after_losing_working_copy']['after_keys']} scan=2048 old_reader={old_opened}")


if __name__ == "__main__":
    main()

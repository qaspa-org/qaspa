"""Check a disposable run's syscall order and exact receiver output."""
import json
import pathlib
import sys

p = pathlib.Path(sys.argv[1]).resolve()
lines = (p / "signed-rename-strace.log").read_text().splitlines()
sequence = []
for line in lines:
    if "fsync(" in line and "fresh.wallet." in line and ".tmp>" in line and ") = 0" in line:
        sequence.append("temp_fsync")
    elif "rename(" in line and "fresh.wallet" in line and line.endswith("= 0"):
        sequence.append("rename")
    elif "fsync(" in line and f"{p}/sender>" in line and ") = 0" in line:
        sequence.append("directory_fsync")
assert sequence == ["temp_fsync", "rename", "directory_fsync", "temp_fsync", "rename"], sequence
assert any("killed by SIGKILL" in line for line in lines)


def item(name, prefix):
    return json.loads(next(line[len(prefix):] for line in (p / name).read_text().splitlines() if line.startswith(prefix)))


before = item("receiver-before.log", "BAL ")
after = item("receiver-after.log", "BAL ")
op = item("confirmed.log", "CONFIRMED ")
assert op["state"] == "accepted"
assert int(after["total"]) - int(before["total"]) == 1_200_000_000
assert sum(x["outpoint"] == op["txid"] + ":0" and x["amount"] == "1200000000" for x in after["utxos"]) == 1
print(json.dumps({"trace_sequence": sequence, "sigkill_seen": True, "receiver_delta_sompi": "1200000000", "matching_outputs": 1, "state": op["state"], "txid": op["txid"]}, indent=2))

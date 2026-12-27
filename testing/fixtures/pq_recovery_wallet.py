#!/usr/bin/env python3
"""Test-only CLI join for isolated, profile-bound recovery; encrypted data stays in a private temporary directory."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import socket
import subprocess
import sys
import time
from urllib.parse import urlsplit

PASSWORD = "disposable-full-depth-wallet-only"
PROFILES = {
    "pq-devnet-1": ("devnet", r"qaspa-dev1[0-9a-z]+", 1),
    "pq-testnet-3": ("testnet-3", r"qaspa-qual31[0-9a-z]{59}", 2),
}
PROFILE = os.environ.get("QASPA_RECOVERY_PROFILE", "pq-devnet-1")
NETWORK, ADDRESS, SUITE = PROFILES[PROFILE]
OPERATION = re.compile(
    r"^operation (?P<id>[0-9a-f]{16}-[0-9]+) (?P<state>.+?): "
    r"txid=(?P<txid>[0-9a-f]{64}) to=(?P<recipient>\S+) amount=(?P<amount>[0-9]+) "
    r"fee=(?P<fee>[0-9]+) change=(?P<change>[0-9]+) inputs=(?P<inputs>\S+) "
    r"attempts=(?P<attempts>[0-9]+) full_hash=(?P<full_hash>[0-9a-f]{64}) "
    r"witness_sha256=(?P<witness_sha256>[0-9a-f]{64})$", re.M
)


def digest(path):
    result = hashlib.sha256()
    with Path(path).open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            result.update(block)
    return result.hexdigest()


def required_path(name):
    path = Path(os.environ[name])
    assert path.is_absolute() and path.is_file(), f"invalid {name}"
    return path


def match(pattern, text):
    found = pattern.search(text) if isinstance(pattern, re.Pattern) else re.search(pattern, text, re.M)
    assert found, f"missing public CLI result: {pattern}"
    return found


def session(work, label, home, endpoint, commands):
    address = urlsplit(endpoint)
    assert address.scheme == "ws" and address.hostname == "127.0.0.1" and address.port
    deadline = time.monotonic() + 30
    while True:
        try:
            with socket.create_connection((address.hostname, address.port), timeout=1):
                break
        except OSError:
            assert time.monotonic() < deadline, "receiver wRPC listener did not become ready"
            time.sleep(0.1)
    script = work / f"{label}.json"
    script.write_text(json.dumps([[f"network {NETWORK}", "Setting network id"],
                                 [f"connect {endpoint}", "Connected to"], *commands]))
    try:
        completed = subprocess.run(
            [sys.executable, str(required_path("QASPA_RECOVERY_CLI_SESSION")),
             str(required_path("QASPA_RECOVERY_CLI_BIN")), str(home), PASSWORD, str(script)],
            capture_output=True, text=True, timeout=300,
        )
    except subprocess.TimeoutExpired:
        raise RuntimeError(f"bounded CLI session timed out: {label}") from None
    assert completed.returncode == 0, (
        f"CLI session failed: {label}\n" + (completed.stdout + completed.stderr)[-8000:].replace(PASSWORD, "<redacted>")
    )
    rows = [json.loads(line) for line in completed.stdout.splitlines() if line.strip()]
    assert len(rows) == len(commands) + 2 and all(row["ok"] for row in rows)
    return "\n".join(row["output"] for row in rows)


def save(work, name, value):
    (work / name).write_text(json.dumps(value, sort_keys=True))
    return value


def prepare(args):
    work = args.work
    assert not (work / "prepare.json").exists()
    source, tree = os.environ["EXPECTED_SOURCE"], os.environ["QASPA_RECOVERY_SOURCE_TREE"]
    assert re.fullmatch(r"[0-9a-f]{40}", source) and re.fullmatch(r"[0-9a-f]{40}", tree)
    cli = required_path("QASPA_RECOVERY_CLI_BIN")
    wallet_format = json.loads(subprocess.check_output([str(cli), "--print-pq-wallet-format"], text=True, timeout=30))
    assert wallet_format["schema"] == "qaspa.pq-wallet-format.v2"
    assert wallet_format["format"]["payment_suites"] == [1, 2]
    assert wallet_format["format"]["write_suite_by_profile"][PROFILE] == SUITE
    assert wallet_format["format"]["container_write"] == 0 and wallet_format["format"]["payload_write"] == 4
    origin = work / "origin"
    assert not origin.exists()
    exported = work / "original.wallet"
    output = session(work, "create", origin, args.endpoint, [
        ["pq create joined", "created wallet"],
        ["pq keys generate 2 2 1", "batch 0 generated"],
        [f"pq backup export {exported}", r"sha256 [0-9a-f]{64}"],
    ])
    initial_hash = match(r"sha256 ([0-9a-f]{64})", output).group(1)
    assert digest(exported) == initial_hash
    offline = work / "offline"
    offline.mkdir()
    backup = offline / "covering.wallet"
    shutil.copyfile(exported, backup)
    assert digest(backup) == initial_hash
    output = session(work, "cover", origin, args.endpoint, [
        ["pq open joined", "opened joined"],
        [f"pq backup verify 0 {backup}", "restores exactly"],
        [f"pq backup custody 0 {initial_hash} disposable separate recovery copy", "batch 0 covered"],
        ["pq payout", f"^({ADDRESS})"],
    ])
    payout = match(f"^({ADDRESS})", output).group(1)
    shutil.rmtree(origin)
    assert not origin.exists()
    return save(work, "prepare.json", {
        "profile": PROFILE, "network_id": NETWORK, "payout": payout,
        "initial_backup_sha256": initial_hash, "initial_key_count": 5,
        "original_home_removed_before_reward": True, "wallet_format": wallet_format,
        "source": source, "source_tree": tree, "cli_sha256": digest(cli),
        "wallet_driver_sha256": digest(required_path("QASPA_RECOVERY_WALLET_DRIVER")),
        "cli_session_sha256": digest(required_path("QASPA_RECOVERY_CLI_SESSION")),
    })


def spend(args):
    work = args.work
    prepared = json.loads((work / "prepare.json").read_text())
    assert (prepared["profile"], prepared["network_id"]) == (PROFILE, NETWORK)
    backup, restored = work / "offline/covering.wallet", work / "restored"
    assert digest(backup) == prepared["initial_backup_sha256"]
    assert not restored.exists(), "restore must use a genuinely fresh CLI home"
    assert re.fullmatch(r"[0-9a-f]{64}:[0-9]+", args.outpoint)
    assert re.fullmatch(ADDRESS, args.recipient) and args.reward_amount > 300_000_000
    output = session(work, "restore", restored, args.endpoint, [
        [f"pq restore {backup}", "restored joined"],
        ["pq keys list", "batch 0"],
        ["pq balance", "^balance total="],
    ])
    match(r"\b" + re.escape(prepared["payout"]) + r" retired$", output)
    assert len(re.findall(r"\b" + ADDRESS + r" retired$", output, re.M)) == 5
    utxos = re.findall(r"^utxo (\S+) ([0-9]+) (\S+) daa=([0-9]+)[ \t]*([^\n]*)", output, re.M)
    assert len(utxos) == 1, "restored wallet must discover exactly the imported reward"
    outpoint, amount, owner, daa, flags = utxos[0]
    assert (outpoint, int(amount), owner) == (args.outpoint, args.reward_amount, prepared["payout"])
    assert not flags.strip(), "the imported reward must be mature and unreserved"
    continued = work / "continued.wallet"
    output = session(work, "new-change", restored, args.endpoint, [
        ["pq open joined", "opened joined"],
        ["pq keys generate 1 3 0", "batch 1 generated"],
        [f"pq backup export {continued}", r"sha256 [0-9a-f]{64}"],
    ])
    continued_hash = match(r"sha256 ([0-9a-f]{64})", output).group(1)
    assert digest(continued) == continued_hash
    covered = work / "offline/continued.wallet"
    shutil.copyfile(continued, covered)
    assert digest(covered) == continued_hash
    output = session(work, "send", restored, args.endpoint, [
        ["pq open joined", "opened joined"],
        [f"pq backup verify 1 {covered}", "restores exactly"],
        [f"pq backup custody 1 {continued_hash} disposable separate continuation copy", "batch 1 covered"],
        [f"pq send {args.recipient} 300000000 1000000", r"^operation [0-9a-f]{16}-[0-9]+ submitted"],
        ["pq keys list", "batch 1"],
    ])
    operation = payment_operation(args, output)
    return save(work, "spend.json", {
        "prepared": prepared, "continued_backup_sha256": continued_hash,
        "restored_into_fresh_home": True, "old_key_retained_retired": True,
        "discovered_outpoint": args.outpoint, "discovered_amount": args.reward_amount,
        "discovered_reward_daa": daa, "operation": operation,
    })


def payment_operation(args, output):
    operation = match(OPERATION, output).groupdict()
    assert operation["state"] == "submitted"
    operation["inputs"] = operation["inputs"].split(",")
    for key in ["amount", "fee", "change", "attempts"]:
        operation[key] = int(operation[key])
    assert operation["inputs"] == [args.outpoint]
    assert operation["recipient"] == args.recipient and operation["amount"] == 300_000_000
    assert 0 < operation["fee"] <= 1_000_000 and operation["change"] > 0
    assert operation["amount"] + operation["fee"] + operation["change"] == args.reward_amount
    operation["change_address"] = match(
        r"^\s+batch 1 Change (" + ADDRESS + r") allocated to " + re.escape(operation["id"]) + r"$", output
    ).group(1)
    return operation


def respend(args):
    assert PROFILE == "pq-testnet-3"
    work = args.work
    first = json.loads((work / "spend.json").read_text())
    assert first["prepared"]["profile"] == PROFILE
    original = first["operation"]
    assert args.outpoint == original["txid"] + ":1" and args.reward_amount == original["change"]
    assert re.fullmatch(ADDRESS, args.recipient)
    output = session(work, "respend", work / "restored", args.endpoint, [
        ["pq open joined", "opened joined"],
        ["pq balance", "^balance total="],
        [f"pq send {args.recipient} 300000000 1000000", r"^operation [0-9a-f]{16}-[0-9]+ submitted"],
        ["pq keys list", "batch 1"],
    ])
    utxos = re.findall(r"^utxo (\S+) ([0-9]+) (\S+) daa=([0-9]+)[ \t]*([^\n]*)", output, re.M)
    assert len(utxos) == 1
    outpoint, amount, address, _, flags = utxos[0]
    assert (outpoint, int(amount), address, flags.strip()) == (args.outpoint, args.reward_amount, original["change_address"], "")
    operation = payment_operation(args, output)
    for field in ["id", "txid", "change_address"]:
        assert operation[field] != original[field]
    return save(work, "respend.json", {"operation": operation, "prepared": first["prepared"]})


def accepted(args):
    work = args.work
    filename = "respend.json" if args.phase == "respend-accepted" else "spend.json"
    result = json.loads((work / filename).read_text())
    assert result["prepared"]["profile"] == PROFILE
    original = result["operation"]
    output = session(work, args.phase, work / "restored", args.endpoint, [
        ["pq open joined", "opened joined"],
        [f"pq status {original['id']}", r"^operation [0-9a-f]{16}-[0-9]+ accepted"],
    ])
    current = match(OPERATION, output).groupdict()
    assert current["state"] == "accepted (in the node's current view)"
    for field in ["id", "txid", "recipient", "full_hash", "witness_sha256"]:
        assert current[field] == original[field], f"durable operation changed: {field}"
    for field in ["amount", "fee", "change", "attempts"]:
        assert int(current[field]) == original[field]
    assert current["inputs"].split(",") == original["inputs"]
    assert args.node_full_hash == original["full_hash"]
    assert len(bytes.fromhex(args.node_witness)) == (7226 if SUITE == 2 else 3739)
    assert hashlib.sha256(bytes.fromhex(args.node_witness)).hexdigest() == original["witness_sha256"]
    result["journal_reopened_after_submission"] = True
    result["accepted"] = True
    result["node_full_hash_matches"] = True
    result["node_witness_sha256_matches"] = True
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    phases = {"prepare": prepare, "spend": spend, "accepted": accepted, "respend": respend, "respend-accepted": accepted}
    parser.add_argument("phase", choices=phases)
    parser.add_argument("--work", type=Path, required=True)
    parser.add_argument("--endpoint", required=True)
    parser.add_argument("--recipient")
    parser.add_argument("--outpoint")
    parser.add_argument("--reward-amount", type=int)
    parser.add_argument("--node-full-hash")
    parser.add_argument("--node-witness")
    args = parser.parse_args()
    assert args.work.is_absolute() and args.work.is_dir()
    print(json.dumps(phases[args.phase](args), sort_keys=True))


if __name__ == "__main__":
    main()

"""Build or verify the public projection from private, disposable Testnet3 custody evidence."""
import argparse
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "testing" / "fixtures"))
from pq_mining_h3_handoff import file_sha256, qualification_h2, require


def project(directory, source, cli):
    wallet = json.loads((directory / "wallet_h2_payout.json").read_bytes())
    backup = directory / "wallet_h2_payout.backup"
    transcript = directory / "wallet_h2_payout.transcript.jsonl"
    rows = [json.loads(line) for line in transcript.read_text().splitlines()]
    sha = file_sha256(backup)
    address, batch = wallet["payout_address"], wallet["batch"]
    require(wallet["network"] == "pq-testnet-3" and wallet["backup"]["sha256"] == sha
            and wallet["produced_by"]["source"] == source and wallet["produced_by"]["cli_sha256"] == file_sha256(cli),
            "H2 backup, source or CLI changed")
    commands = [row["command"] for row in rows]
    require(len(rows) == 10 and all(row["ok"] is True for row in rows) and commands[:7] == [
        "network testnet-3", "pq create h2-payout", "pq keys generate 4 4 1", "pq backup export /work/h2-payout.backup",
        "network testnet-3", "pq open h2-payout", "pq backup verify 0 /work/offline/h2-payout.backup"]
        and commands[7].startswith(f"pq backup custody 0 {sha} ") and commands[8:] == ["pq payout", "pq keys list"],
        "expected successful verify and custody before payout")
    require(f"backup written: sha256 {sha}" in rows[3]["output"]
            and re.search(rf"batch 0 restores exactly from .*/offline/h2-payout\.backup: sha256 {sha}", rows[6]["output"])
            and "batch 0 covered" in rows[7]["output"]
            and address in rows[8]["output"].splitlines() and all(address not in r["output"] for r in rows[:8]),
            "H2 payout was not first issued after coverage")
    listing = rows[9]["output"]
    require(f"batch 0 {batch['digest']}: covered by {sha}" in listing
            and f"batch 0 Payout {address} allocated to payout" in listing, "payout allocation does not match coverage")
    keys = re.findall(r"^\s+batch 0 (Receive|Change|Payout) (qaspa-qual31[0-9a-z]{59}) ", listing, re.M)
    require(len({key for _, key in keys}) == 9, "missing or repeated batch address")
    roles = [role for role, _ in keys]
    require(sorted(roles) == ["Change"] * 4 + ["Payout"] + ["Receive"] * 4, "incomplete batch listing")
    public = {
        "schema": "qaspa.mining.h2-payout.v1", "network": wallet["network"], "suite": 2,
        "payout_address": address, "batch": batch, "backup": {"sha256": sha, "bytes": backup.stat().st_size},
        "wallet_handoff": {"source_commit": source, "transcript_sha256": file_sha256(transcript),
                           "cli_sha256": wallet["produced_by"]["cli_sha256"]},
    }
    qualification_h2(public, source)
    return public


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("source")
    parser.add_argument("cli", type=Path)
    parser.add_argument("--verify", type=Path)
    args = parser.parse_args()
    projection = project(args.directory, args.source, args.cli)
    if args.verify:
        require(json.loads(args.verify.read_bytes()) == projection, "H2 public projection changed")
    else:
        print(json.dumps(projection, sort_keys=True))

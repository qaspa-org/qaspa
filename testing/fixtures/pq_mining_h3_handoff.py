#!/usr/bin/env python3
"""Validate retained Mining H3 evidence; bind it to a resumed node for Wallet H4.

This is an offline contract check, not a node liveness or funding proof.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
from urllib.parse import urlsplit

from pq_payment_v1 import bech32m

# Matches the compiled node's admission contract, not its signing format.
PQ_PAYMENT_CONTRACT_VERSION = 2


def require(condition, message):
    if not condition:
        raise ValueError(message)


def hex_string(value, size):
    return isinstance(value, str) and re.fullmatch(r"[0-9a-f]{%d}" % (size * 2), value) is not None


def decimal(value):
    require(isinstance(value, str) and re.fullmatch(r"0|[1-9][0-9]{0,19}", value), "invalid unsigned decimal string")
    number = int(value)
    require(number < 2**64, "unsigned decimal overflow")
    return number


def load(path):
    return json.loads(path.read_bytes())


def qualification_h2(h2, source):
    """Only this closed, public set may be sent from the private wallet to mining."""
    require(set(h2) == {"schema", "network", "suite", "payout_address", "batch", "backup", "wallet_handoff"}
            and h2["schema"] == "qaspa.mining.h2-payout.v1" and h2["network"] == "pq-testnet-3"
            and type(h2["suite"]) is int and h2["suite"] == 2, "unexpected public H2 fields or profile")
    batch, backup, wallet = h2["batch"], h2["backup"], h2["wallet_handoff"]
    require(set(batch) == {"id", "digest", "keys"} and type(batch["id"]) is int and batch["id"] == 0
            and batch["keys"] == {"receive": 4, "change": 4, "payout": 1}
            and all(type(n) is int for n in batch["keys"].values())
            and hex_string(batch["digest"], 32), "wrong covered H2 batch")
    require(set(backup) == {"sha256", "bytes"} and hex_string(backup["sha256"], 32)
            and type(backup["bytes"]) is int and backup["bytes"] > 0, "invalid public H2 backup digest or size")
    require(set(wallet) == {"source_commit", "transcript_sha256", "cli_sha256"}
            and hex_string(source, 20) and wallet["source_commit"] == source
            and hex_string(wallet["transcript_sha256"], 32) and hex_string(wallet["cli_sha256"], 32),
            "wrong H2 source or producer evidence")
    require(isinstance(h2["payout_address"], str) and re.fullmatch(r"qaspa-qual31[0-9a-z]{59}", h2["payout_address"]),
            "wrong H2 address profile")


def validate(receipt, h2, genesis, source):
    require(receipt["schema"] == "qaspa.mining.h3-node.v1", "wrong H3 schema")
    require(h2["schema"] == "qaspa.mining.h2-payout.v1", "wrong H2 schema")
    profile = receipt["network"]
    require(profile == h2["network"] == genesis["profile"] and profile in ("pq-devnet-1", "pq-testnet-3"), "wrong network")
    hrp, expected_maturity = "qaspa-dev1", 10
    if profile == "pq-testnet-3":
        qualification_h2(h2, source)
        expected = load(Path(__file__).with_name("pq_testnet3.json"))
        require(genesis == expected and expected["profile"] == profile, "wrong qualification genesis")
        require(receipt.get("admission_version") == expected["admission_version"] == 3
                and receipt.get("suite") == expected["suite_byte"] == 2, "wrong admission or suite")
        hrp, expected_maturity = expected["hrp"], 1000
    require(hex_string(source, 20), "invalid source commit")
    for name in ("chain_id", "genesis_hash"):
        require(hex_string(receipt[name], 32) and receipt[name] == genesis[name], "wrong " + name)
    require(receipt["node_data_directory"] == "node-data", "wrong snapshot path")
    wallet = receipt["wallet"]
    require(wallet["payout_address"] == h2["payout_address"], "wrong H2 payout")
    require(type(wallet["batch_id"]) is int and wallet["batch_id"] == h2["batch"]["id"] == 0, "wrong H2 batch")
    for key, expected, size in (("batch_digest", h2["batch"]["digest"], 32),
                                ("backup_sha256", h2["backup"]["sha256"], 32),
                                ("wallet_source_commit", h2["wallet_handoff"]["source_commit"], 20)):
        require(hex_string(wallet[key], size) and wallet[key] == expected, "wrong H2 " + key)
    reward = receipt["reward"]
    for key in ("source_block_hash", "coinbase_producing_block_hash", "accepting_block_hash", "transaction_id", "script_hex"):
        require(hex_string(reward[key], 32), "invalid reward " + key)
    require(bech32m(b"\x03" + bytes.fromhex(reward["script_hex"]), hrp=hrp) == wallet["payout_address"],
            "reward script does not match H2 payout")
    require(len({reward[k] for k in ("source_block_hash", "coinbase_producing_block_hash", "accepting_block_hash")}) == 3,
            "reward block checkpoints must be distinct")
    require(type(reward["output_index"]) is int and reward["output_index"] == 0, "wrong reward index")
    require(reward["is_coinbase"] is True and type(reward["script_version"]) is int and reward["script_version"] == 1,
            "not a compact PQ coinbase")
    amount = decimal(reward["amount_sompi"])
    entry = decimal(reward["entry_daa_score"])
    maturity = decimal(reward["coinbase_maturity_daa_blocks"])
    require(amount == 4_400_000_000 and maturity == expected_maturity, "wrong reward amount or profile maturity")
    require(decimal(reward["containing_header_daa_score"]) < entry == decimal(reward["initial_virtual_daa_score"])
            < decimal(reward["accepting_virtual_daa_score"]), "inconsistent DAA checkpoints")
    require(entry + maturity == decimal(reward["maturity_daa_score"]), "wrong maturity threshold")
    return {
        "identity": {"chain_id": receipt["chain_id"], "genesis": receipt["genesis_hash"]},
        "payout_address": wallet["payout_address"],
        "reward": {"outpoint": f'{reward["transaction_id"]}:{reward["output_index"]}',
                   "amount": amount, "block_daa_score": entry},
        "maturity": {"coinbase_maturity_daa": maturity},
        "source": {"mining_commit": source, "h2": wallet},
    }


def sha256_manifest(path):
    require(path.is_file() and not path.is_symlink(), f"invalid manifest {path.name}")
    entries = {}
    for line in path.read_text().splitlines():
        match = re.fullmatch(r"([0-9a-f]{64})  (\S.*)", line)
        require(match and match[2] not in entries, f"malformed {path.name}")
        entries[match[2]] = match[1]
    require(entries, f"empty {path.name}")
    return entries


def file_sha256(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def verify_snapshot(h3, data, receipt):
    """Bind the retained receipt and every node-data file to the artifact's manifests and identity."""
    require(sha256_manifest(h3 / "receipt.sha256") == {"h3-receipt.json": hashlib.sha256(data).hexdigest()},
            "receipt does not match receipt.sha256")
    node_data = h3 / "node-data"
    require(node_data.is_dir() and not node_data.is_symlink(), "missing retained node-data")
    files = {p.relative_to(h3).as_posix(): p for p in node_data.rglob("*") if not p.is_dir() or p.is_symlink()}
    manifest = sha256_manifest(h3 / "node-data.sha256")
    require(set(manifest) == set(files), "node-data files differ from node-data.sha256")
    for name, path in files.items():
        require(path.is_file() and not path.is_symlink() and file_sha256(path) == manifest[name],
                "node-data file does not match node-data.sha256: " + name)
    markers = [path for name, path in files.items() if path.name == "pq-profile"]
    require(len(markers) == 1, "node-data must hold exactly one pq-profile marker")
    admission = 3 if receipt["network"] == "pq-testnet-3" else PQ_PAYMENT_CONTRACT_VERSION
    expected = (f"chain-id={receipt['chain_id']}\ngenesis-hash={receipt['genesis_hash']}\n"
                f"payment-version={admission}\n")
    if receipt["network"] == "pq-testnet-3":
        expected += "state-commitment=quhash-v1\ndb-version=6\n"
        require(markers[0] == node_data / "qaspa-pq-testnet-3/datadir/pq-profile", "wrong profile marker path")
    require(markers[0].read_bytes() == expected.encode(),
            "node-data profile marker does not match the receipt identity and current admission contract")


def endpoint(value, websocket):
    parsed = urlsplit(value if websocket else "//" + value)
    require(parsed.scheme == ("ws" if websocket else "") and parsed.hostname and parsed.port
            and not parsed.username and not parsed.password and not parsed.path and not parsed.query and not parsed.fragment
            and not any(c.isspace() for c in value), "expected explicit host:port or ws://host:port")
    return value


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("receipt", type=Path)
    parser.add_argument("--check", action="store_true", help="validate offline, without creating an H4 input")
    parser.add_argument("--grpc", help="reachable gRPC endpoint of the resumed node")
    parser.add_argument("--wrpc-borsh", help="reachable wRPC endpoint of the resumed node")
    args = parser.parse_args()
    try:
        root = args.receipt.parent.parent
        require(not args.receipt.is_symlink(), "receipt must not be a symlink")
        data = args.receipt.read_bytes()
        receipt = json.loads(data)
        converted = validate(receipt, load(root / "corpus/pq_mining_h2_payout.json"),
                             load(root / "genesis.json"), (root / "source.txt").read_text().strip())
        verify_snapshot(args.receipt.parent, data, receipt)
        if args.check:
            require(not args.grpc and not args.wrpc_borsh, "--check does not bind endpoints")
            print("H3 offline contract OK; node liveness and H4 spend not checked")
        else:
            require(args.grpc and args.wrpc_borsh, "both resumed-node endpoints are required")
            converted["node"] = {"grpc": endpoint(args.grpc, False), "wrpc_borsh": endpoint(args.wrpc_borsh, True)}
            converted["source"]["h3_receipt_sha256"] = hashlib.sha256(data).hexdigest()
            print(json.dumps(converted, indent=2))
    except (OSError, KeyError, TypeError, ValueError) as exc:
        parser.exit(1, f"H3 handoff rejected: {exc}\n")


if __name__ == "__main__":
    main()

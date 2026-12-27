"""Verify the private Testnet3 checkout and compiled report before service qualification."""
import argparse
import hashlib
import json
import os
import re
import subprocess
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
FIXTURES = REPO / "testing/fixtures"
PROFILE = FIXTURES / "pq_testnet3.json"
CORPUS = FIXTURES / "pq_payment_87.json"


def require(ok, message):
    if not ok:
        raise ValueError(message)


def unique(pairs):
    require(len(dict(pairs)) == len(pairs), "duplicate field in evidence")
    return dict(pairs)


def load(path):
    return json.loads(path.read_bytes(), object_pairs_hook=unique)


def digest(path):
    require(path.is_file() and not path.is_symlink(), f"expected regular file: {path.name}")
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def git(*args):
    return subprocess.check_output(["git", "-C", REPO, *args], text=True).strip()


def compiled(binary, anchor):
    require(anchor["profile"] == "pq-testnet-3" and anchor["selector"] == "--pq-testnet-3", "wrong profile")
    with tempfile.TemporaryDirectory() as tmp:
        appdir = Path(tmp) / "absent"
        report = json.loads(subprocess.check_output(
            [binary, anchor["selector"], "--print-pq-profile", f"--appdir={appdir}"]), object_pairs_hook=unique)
        require(not appdir.exists(), "report opened data")
    identity, storage = report["identity"], report["node_storage"]
    require(report["schema"] == "qaspa.pq-effective-profile.v1"
            and identity["profile_name"] == anchor["profile"] and identity["release_class"] == "local-qualification"
            and identity["chain_id"] == anchor["chain_id"] and identity["genesis"]["hash"] == anchor["genesis_hash"]
            and identity["network_id"] == anchor["network_id"] and identity["address_hrp"] == anchor["hrp"]
            and identity["p2p_network_name"] == anchor["network_name"]
            and identity["admission_contract_version"] == anchor["admission_version"] == 3
            and identity["genesis"]["spendable_outputs"] == 0, "compiled identity differs from anchor")
    timing, auth = report["timing_and_consensus"], report["authorization"]
    require(auth["suite"] == anchor["suite_byte"] == 2 and auth["signature_script_bytes"] == 7226
            and timing["coinbase_maturity_daa_score"] == "1000" and timing["skip_proof_of_work"] is False
            and report["state_commitment"]["scheme"] == storage["format"] == "quhash-v1"
            and storage["data_directory_name"] == anchor["directory"] and storage["write_version"] == 6
            and report["build_features"] == dict(devnet_prealloc=False, heap=False, semaphore_trace=False,
                                                debug_assertions=False), "unexpected binary contract")
    return report


def verify_h4(root, sha, report, binary):
    appdir = root / "appdir"
    require(appdir.is_dir() and not appdir.is_symlink(), "missing closed appdir")
    files = [root / name for name in ("h4-receipt.json", "h3-receipt.original.json", "kaspad")]
    files.extend(sorted(p for p in appdir.rglob("*") if not p.is_dir() or p.is_symlink()))
    files.append(root / "h4-supplement-receipt.json")
    manifest = root / "h4-artifact.sha256"
    require(not manifest.is_symlink() and manifest.is_file(), "missing H4 manifest")
    # Wallet seals these files in this order, appending the supplement only after checking the closed handoff.
    expected = "".join(f"{digest(path)}  {path.relative_to(root)}\n" for path in files)
    require(manifest.read_bytes() == expected.encode(), "H4 snapshot manifest mismatch")
    require(digest(root / "kaspad") == digest(binary), "wrong retained node binary")
    node, storage = report["identity"], report["node_storage"]
    marker = appdir / storage["data_directory_name"] / "datadir/pq-profile"
    require([p for p in files if p.name == "pq-profile"] == [marker], "wrong marker location")
    expected = (f"chain-id={node['chain_id']}\ngenesis-hash={node['genesis']['hash']}\n"
                f"payment-version={node['admission_contract_version']}\n"
                f"state-commitment={storage['format']}\ndb-version={storage['write_version']}\n")
    require(marker.read_bytes() == expected.encode(), "retained marker differs from compiled report")

    h4, original = load(files[0]), load(files[1])
    h3 = h4["h3_receipt"]
    source = h3["source"]
    require(original["schema"] == "qaspa.mining.h3-node.v1" and h4["label"] == "H4" and h4["wallet_commit"] == source["mining_commit"] == sha
            and type(source["mining_run_id"]) is int and source["mining_run_id"] > 0
            and source["h3_receipt_sha256"] == digest(files[1])
            and original["network"] == node["profile_name"] and original["wallet"] == source["h2"]
            and original["wallet"]["wallet_source_commit"] == sha
            and original["admission_version"] == node["admission_contract_version"]
            and original["suite"] == report["authorization"]["suite"]
            and original["genesis_hash"] == h3["identity"]["genesis"] == node["genesis"]["hash"]
            and original["chain_id"] == h3["identity"]["chain_id"] == node["chain_id"]
            and h3["payout_address"] == original["wallet"]["payout_address"], "wrong H3/H4 provenance")
    boundary, reward = h4["maturity_boundary"], original["reward"]
    maturity = int(report["timing_and_consensus"]["coinbase_maturity_daa_score"])
    require(h3["maturity"]["coinbase_maturity_daa"] == int(reward["coinbase_maturity_daa_blocks"]) == maturity
            and h3["reward"]["block_daa_score"] == int(reward["entry_daa_score"])
            and boundary["refused_at"] + 1 == boundary["submitted_at"] == int(reward["entry_daa_score"]) + maturity
            and h4["reward"]["premature_spend"].startswith("refused")
            and h4["reward"]["outpoint"] == h3["reward"]["outpoint"] == f"{reward['transaction_id']}:0"
            and boundary["original"]["inputs"] == [h4["reward"]["outpoint"]]
            and boundary["original"]["txid"] == h4["pay_with_change"]["txid"], "wrong H4 maturity boundary")
    supplement = load(files[-1])
    lost = supplement["lost_acknowledgement"]
    require(supplement["label"] == "H4-SUPPLEMENT" and supplement["source"] == source
            and supplement["wallet_commit"] == sha and supplement["h4_receipt_sha256"] == digest(files[0])
            and lost["to"] == h4["spend_recovered"]["to"]
            and all(lost[key] is True for key in ("submission_held_before_node", "second_payment_refused",
                                                  "resumed_same_bytes", "node_mempool_witnesses_match", "accepted"))
            and all(re.fullmatch("[a-f0-9]{64}", tx[key]) for tx in (lost, boundary["original"])
                    for key in ("txid", "full_hash", "witness_sha256")), "missing or unrelated H4 supplement")
    return {"mining_run_id": source["mining_run_id"], "h4_manifest_sha256": digest(manifest),
            "h4_receipt_sha256": digest(files[0]), "supplement_sha256": digest(files[-1])}


def verify_integrated(root, sha, anchor, binaries):
    p = load(root / "provenance.json")
    require(p["source_sha"] == p["wallet_source_sha"] == sha
            and p["profile"].startswith("pq-testnet-3 (--pq-testnet-3 ")
            and p["chain_id"] == anchor["chain_id"] and p["expected_genesis"] == anchor["genesis_hash"]
            and p["coinbase_maturity_daa"] == 1000 and p["admission_version"] == anchor["admission_version"]
            and p["profile_vector_sha256"] == digest(PROFILE) and p["payment_vector_sha256"] == digest(CORPUS),
            "wrong integrated provenance")
    records = {**p["binaries"], "indexer": p["indexer_writer"]["rust"]}
    require({key: value["sha256"] for key, value in records.items()} == binaries, "integrated binaries changed")
    for stage in ("initial", "final"):
        nodes = load(root / f"nodes-{stage}.json")
        require(set(nodes) == set("ABC") and len({n["p2p_id"] for n in nodes.values()}) == 3
                and all(n["network"] == "kaspa-" + anchor["network_id"] for n in nodes.values()), "wrong node identities")
    plan = [json.loads(line) for line in (root / "plan.jsonl").read_text().splitlines()]
    require([p["name"] for p in plan] == ["p1", "p2", "pr", "p3"] and len({p["txid"] for p in plan}) == 4,
            "incomplete integrated payment history")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("h4", "live", "integrated"))
    parser.add_argument("root", nargs="?", type=Path)
    args = parser.parse_args()
    if (args.root is None) != (args.mode == "live"):
        parser.error("supply an evidence directory only for h4 or integrated")
    sha = git("rev-parse", "HEAD")
    require(os.environ["LIVE_PROFILE"] == "pq-testnet-3" and sha == os.environ["SOURCE_SHA"]
            and not git("status", "--porcelain", "--untracked-files=no"), "source changed")
    anchor = load(PROFILE)
    binary = Path(os.environ["KASPAD_BIN"])
    report = compiled(binary, anchor)
    binaries = {"kaspad": digest(binary), "miner-agent": digest(Path(os.environ["MINER_BIN"])),
                "indexer": digest(Path(os.environ["INDEXER_BIN"]))}
    evidence = {"source_sha": sha, "source_tree": git("rev-parse", "HEAD^{tree}"), "report": report,
                "binaries": binaries, "profile_sha256": digest(PROFILE), "corpus_sha256": digest(CORPUS)}
    if args.mode == "h4":
        evidence.update(verify_h4(args.root, sha, report, binary))
    elif args.mode == "integrated":
        binaries["kaspa-cli (linux/amd64)"] = digest(Path(os.environ["CLI_LINUX_BIN"]))
        verify_integrated(args.root, sha, anchor, binaries)
    else:
        binaries["pq_pay"] = digest(Path(os.environ["PQ_PAY_BIN"]))
    print(json.dumps(evidence, indent=2))


if __name__ == "__main__":
    main()

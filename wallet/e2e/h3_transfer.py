#!/usr/bin/env python3
"""Split Testnet3 H3 acquisition from private wallet execution. Python 3.11+.

On the authenticated operator workstation, acquire RUN SHA ABSENT_DIR uses gh
and prints H3_METADATA_SHA256 and H3_ARCHIVE_SHA256. Transfer the directory
unchanged over SSH. Supply both printed pins independently through the trusted
operator session on the wallet host. Never derive the pins from received files.
Use recheck RUN SHA DIR on the workstation before consuming a staged transfer
or to revalidate the producer after a run. No wallet material is needed there.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import stat
import subprocess
import sys
import zipfile

REPO = "qaspa-org/qaspa"
WORKFLOW = ".github/workflows/mining-network.yml"
NAME = "Mining Network Baseline"


def require(test, message):
    if not test:
        raise ValueError(message)


def gh_api(path, output=None):
    command = ["gh", "api", "--hostname", "github.com", f"repos/{REPO}/actions/{path}"]
    if output is not None:
        subprocess.run(command, stdout=output, check=True)
    else:
        return json.loads(subprocess.check_output(command))


def validate(data, run, sha):
    require(data["repository"] == REPO and data["workflow"] == WORKFLOW and data["name"] == NAME
            and data["event"] == "workflow_dispatch", "wrong producer")
    require(data["status"] == "completed" and data["conclusion"] == "success", "whole Mining run has not succeeded")
    require(data["run_id"] == run and data["head_sha"] == sha, "wrong Mining run or source")
    for key in ("run_id", "run_attempt", "artifact_id", "size_in_bytes"):
        require(type(data[key]) is int and data[key] > 0, f"invalid {key}")
    require(data["artifact_name"] == "mining-network-testnet3-" + sha and data["expired"] is False,
            "wrong or expired artifact")
    require(re.fullmatch(r"sha256:[0-9a-f]{64}", data["digest"]), "missing GitHub artifact digest")


def metadata(run, sha):
    producer = gh_api(f"runs/{run}")
    artifacts = gh_api(f"runs/{run}/artifacts?per_page=100")
    require(artifacts["total_count"] == len(artifacts["artifacts"]), "incomplete artifact list")
    candidates = [item for item in artifacts["artifacts"] if item["name"] == "mining-network-testnet3-" + sha]
    require(len(candidates) == 1, "expected one Testnet3 artifact")
    item = candidates[0]
    require(item["workflow_run"]["id"] == run and item["workflow_run"]["head_sha"] == sha,
            "artifact belongs to another producer")
    data = dict(repository=producer["repository"]["full_name"], workflow=producer["path"], name=producer["name"],
                event=producer["event"], status=producer["status"], conclusion=producer["conclusion"],
                run_id=producer["id"], run_attempt=producer["run_attempt"], head_sha=producer["head_sha"],
                artifact_name=item["name"], artifact_id=item["id"], size_in_bytes=item["size_in_bytes"],
                expired=item["expired"], digest=item["digest"])
    validate(data, run, sha)
    return data


def check_archive(stream, data):
    info = os.fstat(stream.fileno())
    require(stat.S_ISREG(info.st_mode) and info.st_size == data["size_in_bytes"], "wrong ZIP type or size")
    digest = hashlib.file_digest(stream, "sha256").hexdigest()
    require(data["digest"] == "sha256:" + digest, "ZIP differs from GitHub digest")
    return digest


def acquire(directory, run, sha, recheck=False):
    data = metadata(run, sha)
    record = directory / "mining-run.json"
    archive = directory / "mining.zip"
    if not recheck:
        directory.mkdir(mode=0o700)
        with archive.open("xb") as stream:
            gh_api(f"artifacts/{data['artifact_id']}/zip", stream)
    require(not archive.is_symlink(), "expected original artifact ZIP")
    with archive.open("rb") as stream:
        digest = check_archive(stream, data)
    require(metadata(run, sha) == data, "Mining run or artifact changed during acquisition")
    canonical = (json.dumps(data, sort_keys=True) + "\n").encode()
    if recheck:
        require(not record.is_symlink() and record.read_bytes() == canonical, "staged metadata differs from GitHub")
    else:
        record.write_bytes(canonical)
    print("H3_METADATA_SHA256=" + hashlib.sha256(canonical).hexdigest())
    print("H3_ARCHIVE_SHA256=" + digest)


def verify(directory, run, sha, target, receipt=None):
    record = directory / "mining-run.json"
    require(record.is_file() and not record.is_symlink(), "missing regular Mining metadata")
    raw = record.read_bytes()
    metadata_pin = hashlib.sha256(raw).hexdigest()
    require(metadata_pin == os.environ.get("H3_METADATA_SHA256"), "missing or mismatched operator metadata pin")
    data = json.loads(raw)
    validate(data, run, sha)
    archive = directory / "mining.zip"
    require(not archive.is_symlink(), "expected original artifact ZIP")
    with archive.open("rb") as stream:
        digest = check_archive(stream, data)
        require(digest == os.environ.get("H3_ARCHIVE_SHA256"), "missing or mismatched operator archive pin")
        proof = dict(producer=data, metadata_sha256=metadata_pin, archive_sha256=digest)
        if receipt:
            source = json.loads(receipt.read_bytes())["h3_receipt"]["source"]
            require(source["h3_transfer"] == proof and source["mining_run_id"] == run and source["mining_commit"] == sha,
                    "H4 used a different producer or archive")
        with zipfile.ZipFile(stream) as zipped:
            names = set()
            for entry in zipped.infolist():
                name = entry.filename
                kind = stat.S_IFMT(entry.external_attr >> 16)
                require(name and "\\" not in name and not name.startswith("/") and name not in names
                        and all(part not in ("", ".", "..") for part in name.removesuffix("/").split("/"))
                        and kind in (0, stat.S_IFDIR if entry.is_dir() else stat.S_IFREG), "unexpected ZIP entry")
                names.add(name)
            require({"source.txt", "source-tree.txt", "artifact-inputs.sha256", "source-inputs.sha256",
                     "h3/h3-receipt.json", "built-cli/kaspad", "built-cli/miner-agent"} <= names, "incomplete H3 archive")
            require(zipped.read("source.txt") == (sha + "\n").encode(), "wrong source in ZIP")
            target.mkdir(mode=0o700)
            zipped.extractall(target)
    return proof


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=("acquire", "recheck", "verify"))
    parser.add_argument("run", type=int)
    parser.add_argument("sha")
    parser.add_argument("directory", type=Path)
    parser.add_argument("target", nargs="?", type=Path, help="new extraction directory, verify only")
    parser.add_argument("--h4-receipt", type=Path, help="bind verified transfer to the H4 producer for H5")
    args = parser.parse_args()
    require(args.run > 0 and re.fullmatch("[0-9a-f]{40}", args.sha), "expected a run ID and full commit SHA")
    if args.action == "verify":
        require(args.target is not None, "verify requires a fresh extraction directory")
        print(json.dumps(verify(args.directory, args.run, args.sha, args.target, args.h4_receipt), sort_keys=True))
    else:
        require(args.target is None and args.h4_receipt is None, "unexpected extraction arguments")
        acquire(args.directory, args.run, args.sha, args.action == "recheck")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, TypeError, zipfile.BadZipFile, subprocess.CalledProcessError) as error:
        sys.exit(f"H3 transfer refused: {error}")

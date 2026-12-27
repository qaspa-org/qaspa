#!/usr/bin/env python3
"""Check the private installation without opening a database or starting a service."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import tomllib

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
PROFILE = "pq-testnet-3"
FIXTURE = ROOT / "testing/fixtures/pq_testnet3.json"
CONFIG = "/etc/qaspa/kaspad.toml"


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def unique(items):
    result = {}
    for key, value in items:
        require(key not in result, f"duplicate field {key}")
        result[key] = value
    return result


def parse(text):
    row = json.loads(text, object_pairs_hook=unique)
    require(isinstance(row, dict), "expected one JSON object")
    return row


def match(actual, required, path=""):
    for key, expected in required.items():
        field = path + key
        require(key in actual, "missing " + field)
        value = actual[key]
        require(type(value) is type(expected), f"wrong type for {field}")
        if isinstance(expected, dict):
            match(value, expected, field + ".")
        else:
            require(value == expected, f"unexpected {field}")


def expected_report(anchor):
    match(anchor, {"profile": PROFILE, "selector": "--pq-testnet-3", "network_id": "testnet-3",
                   "hrp": "qaspa-qual3", "suite_byte": 2, "admission_version": 3, "directory": "qaspa-pq-testnet-3"})
    return {
        "schema": "qaspa.pq-effective-profile.v1", "unsafe_rpc": False,
        "identity": {
            "profile_name": PROFILE, "release_class": "local-qualification",
            "address_hrp": anchor["hrp"], "network_id": anchor["network_id"],
            "p2p_network_name": anchor["network_name"], "chain_id": anchor["chain_id"],
            "admission_contract_version": anchor["admission_version"], "dns_seeders": [],
            "default_rpc_port": 26213, "default_p2p_port": 26413,
            "default_borsh_rpc_port": 27213, "default_json_rpc_port": 28213,
            "genesis": {
                "hash": anchor["genesis_hash"], "hash_merkle_root": anchor["hash_merkle_root"],
                "utxo_commitment": anchor["utxo_commitment"], "coinbase_payload_hex": anchor["coinbase_payload_hex"],
                "timestamp_ms": str(anchor["timestamp_ms"]), "bits": anchor["bits"], "nonce": "0",
                "daa_score": "0", "version": 0, "spendable_outputs": 0,
            },
        },
        "timing_and_consensus": {"skip_proof_of_work": False, "effective_bps_at_genesis": 10,
                                 "ghostdag_k": 124, "mergeset_size_limit": 248, "coinbase_maturity_daa_score": "1000"},
        "resource_rules": {"max_block_mass": 2_000_000, "transient_byte_to_mass_factor": 4},
        "authorization": {"block_version": 1, "ordinary_transaction_version": 0, "script_version": 1,
                          "suite": anchor["suite_byte"], "signature_script_bytes": 7226,
                          "max_payment_inputs": 6, "max_payment_outputs": 2, "output_commitment_bytes": 32},
        "state_commitment": {"scheme": "quhash-v1", "serialized_version": 1,
                             "root_bytes": 32, "digest_bytes": 48, "record_codec": "quhash-v1",
                             "codec_fields": ["txid32", "index_le32", "accepting_daa_le64", "amount_le64",
                                              "coinbase_u8", "script_version_le16", "script_length_le64",
                                              "script_bytes", "absent_id_u8"]},
        "node_storage": {"write_version": 6, "format": "quhash-v1", "data_directory_name": anchor["directory"]},
        "build_features": {"heap": False, "semaphore_trace": False, "debug_assertions": False, "devnet_prealloc": False},
    }


def check_report(report, anchor):
    match(report, expected_report(anchor))
    require(all(flag is False for flag in report["build_features"].values()), "unsupported build feature")


def check_config(text):
    require(tomllib.loads(text) == tomllib.loads((HERE / "kaspad.toml.example").read_text()),
            "use the reviewed loopback qualification settings")


def check_data(path, anchor):
    require(path.is_absolute() and path.is_dir() and path == path.resolve(), "dedicated absolute data directory required")
    if not any(path.iterdir()):
        return
    network = path / anchor["directory"]
    data = network / "datadir"
    marker = data / "pq-profile"
    require(set(path.iterdir()) == {network} and marker.is_file() and not any(
        item.is_symlink() for item in (network, data, marker)), "stale or foreign data directory")
    expected = (f"chain-id={anchor['chain_id']}\ngenesis-hash={anchor['genesis_hash']}\n"
                "payment-version=3\nstate-commitment=quhash-v1\ndb-version=6\n")
    require(marker.read_bytes() == expected.encode(), "stale directory marker")


def run(*args):
    return subprocess.run(args, cwd=HERE, check=True, text=True, stdout=subprocess.PIPE, timeout=90).stdout.strip()


def check_source(sha, tree):
    build = HERE / "build"
    expected = {"kaspad", "miner-agent", "kaspa-cli", "stratum-bridge", "LICENSE", "source.txt"}
    checks = unique((name, digest) for digest, name in (line.split() for line in (build / "SHA256SUMS").read_text().splitlines()))
    require(set(checks) == expected, "unexpected program manifest")
    for name, digest in checks.items():
        with (build / name).open("rb") as f:
            require(hashlib.file_digest(f, "sha256").hexdigest() == digest, f"program digest mismatch for {name}")
    provenance = (build / "source.txt").read_text().splitlines()
    require(provenance[0] == f"{PROFILE} {sha} {tree}", "wrong source commit or tree")
    for source in (ROOT / "Cargo.lock", FIXTURE):
        require(f"{hashlib.sha256(source.read_bytes()).hexdigest()}  {source.relative_to(ROOT)}" in provenance,
                f"wrong source digest for {source.name}")
    return checks


def check_image(name, image, sha, tree, digest):
    info, = json.loads(run("docker", "image", "inspect", image))
    match(info, {"Os": "linux", "Architecture": "amd64", "Config": {"User": "65532:65532", "Labels": {
        "org.opencontainers.image.revision": sha, "org.qaspa.tree": tree, "org.qaspa.profile": PROFILE}}})
    with tempfile.TemporaryDirectory() as scratch:
        program = Path(scratch) / name
        cid = run("docker", "create", "--network", "none", info["Id"])
        try:
            run("docker", "cp", f"{cid}:/app/{name}", str(program))
            with program.open("rb") as f:
                require(hashlib.file_digest(f, "sha256").hexdigest() == digest, f"{name} image differs from program")
            if name == "kaspad":
                require(sha.encode() in program.read_bytes(), "node does not embed source commit")
        finally:
            run("docker", "rm", cid)
    return info["Id"]


def settings():
    rows = (HERE / ".env").read_text().splitlines()
    env = unique(line.split("=", 1) for line in rows if line and not line.startswith("#"))
    require(set(env) == {"QASPA_SOURCE_SHA", "QASPA_DATA_DIR", "PAYOUT_ADDRESS", "MINER_THREADS"}, "unexpected .env keys")
    for key, value in env.items():
        require(os.environ.get(key, value) == value, f"shell overrides {key}")
    require(re.fullmatch(r"[1-9][0-9]{0,2}", env["MINER_THREADS"]) and int(env["MINER_THREADS"]) <= 255,
            "invalid MINER_THREADS")
    return env


def check_payout(report, address, anchor):
    match(report, {"address": address, "prefix": anchor["hrp"], "profile": PROFILE, "version": "PubKeyMLDSAHash"})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--mining", action="store_true")
    mining = parser.parse_args().mining
    sha = run("git", "rev-parse", "HEAD")
    tree = run("git", "rev-parse", "HEAD^{tree}")
    require(not run("git", "status", "--porcelain", "--untracked-files=no"), "tracked checkout changed")
    env = settings()
    require(env["QASPA_SOURCE_SHA"] == sha, "checkout and .env source mismatch")
    run(sys.executable, "-B", FIXTURE.with_name("pq_testnet3_reference.py"), "--check")
    anchor = parse(FIXTURE.read_text())
    check_config((HERE / "kaspad.toml").read_text())
    path = Path(env["QASPA_DATA_DIR"])
    check_data(path, anchor)
    require((path.stat().st_uid, path.stat().st_gid) == (65532, 65532), "data directory must belong to 65532:65532")
    require(path.stat().st_mode & 0o700 == 0o700, "data directory must be writable by the node")
    storage = os.statvfs(path)
    free = storage.f_bavail * storage.f_frsize
    require(free > 0 and not (storage.f_flag & os.ST_RDONLY), "data filesystem is full or read-only")
    print(f"archive bytes available {free}")
    checks = check_source(sha, tree)
    wallet = parse(run(HERE / "build/kaspa-cli", "--print-pq-wallet-format"))
    match(wallet, {"schema": "qaspa.pq-wallet-format.v2", "format": {
        "payment_suites": [1, 2], "root_payment_suite": 1,
        "write_suite_by_profile": {"pq-devnet-1": 1, "pq-testnet-2": 1, PROFILE: 2},
    }})
    run(HERE / "build/stratum-bridge", "--help")
    services = parse(run("docker", "compose", "-f", "docker-compose.yml", "--profile", "mining",
                         "config", "--format", "json"))["services"]
    node, miner = services["node"], services["miner"]
    match(node, {"network_mode": "none", "command": ["/app/kaspad", f"--configfile={CONFIG}"]})
    match(miner, {"network_mode": "service:node", "environment": {"PAYOUT_ADDRESS": env["PAYOUT_ADDRESS"],
           "THREADS": env["MINER_THREADS"], "MINING_MODE": "solo", "NODE_GRPC_URL": "grpc://127.0.0.1:26213"}})
    require(not node.get("ports") and not miner.get("ports") and not node.get("environment"), "unexpected network or environment")
    volumes = unique((v["target"], v) for v in node["volumes"])
    match(volumes, {"/app/data": {"source": str(path)}, CONFIG: {"source": str(HERE / "kaspad.toml"), "read_only": True}})
    for service, program in [(node, "kaspad"), (miner, "miner-agent")]:
        tag = f"qaspa/{PROFILE}-{program}:{sha}"
        require(service["image"] == tag, f"wrong {program} image")
        if program == "miner-agent" and not mining:
            continue
        image = check_image(program, tag, sha, tree, checks[program])
        command = ["docker", "run", "--rm", "--network", "none", "--read-only"]
        if program == "kaspad":
            report = parse(run(*command, "-v", f"{HERE}/kaspad.toml:{CONFIG}:ro", image, "/app/kaspad",
                               f"--configfile={CONFIG}", "--print-pq-profile"))
            check_report(report, anchor)
        else:
            require(env["PAYOUT_ADDRESS"], "missing payout")
            report = parse(run(*command, "-e", "RUST_LOG=warn", "-e", "PAYOUT_ADDRESS=" + env["PAYOUT_ADDRESS"],
                               image, "/app/miner-agent", "--check-payout"))
            check_payout(report, env["PAYOUT_ADDRESS"], anchor)
        print(f"verified {program} {image} {checks[program]}")
    print(f"PREFLIGHT PASS {PROFILE} {sha} {tree}")


if __name__ == "__main__":
    try:
        main()
    except (ValueError, KeyError, TypeError, OSError, subprocess.SubprocessError) as error:
        sys.exit(f"PREFLIGHT FAIL: {error}")

#!/usr/bin/env python3
"""Build, describe and verify the controlled Stage B release bundle (G9.1/G9.2).

The bundle reuses the Mining/Wallet evidence layout: source.txt, source-tree.txt, toolchain.txt,
source-inputs.sha256, genesis.json, artifact-scope.txt and a closed `sha256sum` set in
artifact-inputs.sha256. release-manifest.json only binds those values together; every identity value
is read from its canonical source (git, testing/fixtures/pq_genesis_reference.py, kaspad, migrations).

  release.py build    --repo ROOT --bundle DIR   # run the existing locked build commands, then generate
  release.py generate --repo ROOT --bundle DIR   # describe already staged build outputs
  release.py verify   --bundle DIR [--repo ROOT] [--expect-commit SHA]
Standard library only.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess
import sys

SCHEMA = "qaspa.services.release-bundle.v1"
MANIFEST, SEAL = "release-manifest.json", "artifact-inputs.sha256"
TARGET, PLATFORM = "x86_64-unknown-linux-gnu", {"os": "linux", "arch": "x86_64"}
SUPPORTED_FEATURES = frozenset()  # default features only; kaspad refuses devnet-prealloc on the PQ profile
# No public Qaspa profile exists yet (P0-03/G1): every bundle is a controlled development candidate.
RELEASE_CLASS = "development"
MIGRATIONS = "services/api/db/migrations"
LOCKFILES = ("Cargo.lock", "services/api/go.sum", "services/explorer/package-lock.json",
             "services/indexer/Pipfile.lock", "services/indexer/requirements.txt",
             "services/socket/Pipfile.lock", "services/socket/requirements.txt")
PROTOCOL = {"spec": "docs/protocol/PQ_PAYMENT_V1.md", "corpus": "testing/fixtures/pq_payment_v1.json",
            "corpus_schema": "testing/fixtures/pq_payment_v1.schema.json"}
PROFILE_SOURCES = ("testing/fixtures/pq_genesis_reference.py", "consensus/core/src/config/genesis.rs",
                   "consensus/core/src/config/params.rs", "kaspad/src/daemon.rs")
METADATA = ("source.txt", "source-tree.txt", "toolchain.txt", "source-inputs.sha256", "genesis.json",
            "artifact-scope.txt", MANIFEST)
# name, bundle path, kind, existing locked build command (from the Mining/Wallet/Services workflows), output
CARGO = "cargo build --release --locked -p kaspad -p kaspa-cli -p miner-agent -p kaspa-stratum-bridge " \
        "--bin kaspad --bin kaspa-cli --bin miner-agent --bin stratum-bridge"
COMPONENTS = (
    ("kaspad", "built-cli/kaspad", "elf", CARGO, "release/kaspad"),
    ("kaspa-cli", "built-cli/kaspa-cli", "elf", CARGO, "release/kaspa-cli"),
    ("miner-agent", "built-cli/miner-agent", "elf", CARGO, "release/miner-agent"),
    ("stratum-bridge", "built-cli/stratum-bridge", "elf", CARGO, "release/stratum-bridge"),
    ("api", "services/bin/api", "elf", "make -C services/api build", "services/api/bin/api"),
    ("explorer", "services/explorer", "tree", "npm ci && npm run build (in services/explorer)",
     "services/explorer/build"),
    ("migrations", "services/migrations", "tree", "copied from " + MIGRATIONS, MIGRATIONS),
)
SOURCE_COMPONENTS = ("services/indexer", "services/socket")  # run from source: identity is the git tree id
CONFIG_INPUTS = (  # names only; values, and secrets in particular, are never recorded
    ("ADDRESS_PROFILE", "api", False), ("EXPECTED_GENESIS_HASH", "api,indexer", False),
    ("DATABASE_URL", "api,indexer", True), ("SQL_URI", "indexer,socket", True),
    ("KASPAD_HOST_1", "indexer,socket", False), ("KASPAD_RPC_ADDRESS", "api", False),
    ("KASPAD_ENABLED", "api", False), ("HOST", "api", False), ("PORT", "api", False),
    ("CORS_ALLOWED_ORIGINS", "api", False), ("RATE_LIMIT_ENABLED", "api", False),
    ("VITE_API_BASE", "explorer build", False), ("VITE_SOCKET_URL", "explorer build", False),
    ("kaspad --pq-devnet --utxoindex --appdir --rpclisten --listen", "node", False),
)
LIMITATIONS = (
    "Controlled pq-devnet-1 development/demo candidate only; no public Testnet/Mainnet or H6 claim",
    "Chain identity is the provisional pq-devnet-1 Genesis; independent P0-03/G1 launch identity is not qualified",
    "Native Linux x86_64 (glibc) with default Cargo features only",
    "Byte-for-byte rebuild reproducibility is not demonstrated; Go VCS stamps and npm build metadata may vary",
    "Indexer and Socket.IO run from the recorded source tree with the recorded locked requirements",
    "Explorer bakes VITE_* endpoints at build time; rebuild it for other endpoints",
    "DB schema compatibility is local storage compatibility, separate from consensus/relay compatibility",
)
_LINE = re.compile(r"([0-9a-f]{64})  (\S.*)")


class Rejected(Exception):
    pass


def require(condition, message):
    if not condition:
        raise Rejected(message)


def sha256(path):
    with Path(path).open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def read_sums(path):
    """Parse a `sha256sum` manifest strictly, like the Mining H3 converter does."""
    entries = {}
    for line in Path(path).read_text().splitlines():
        match = _LINE.fullmatch(line)
        require(match and match[2] not in entries, f"malformed {Path(path).name}: {line!r}")
        name = match[2]
        require(not name.startswith("/") and ".." not in name.split("/"), f"unsafe path in {Path(path).name}: {name}")
        entries[name] = match[1]
    require(entries, f"empty {Path(path).name}")
    return entries


def write_sums(path, root, names):
    Path(path).write_text("".join(f"{sha256(Path(root) / n)}  {n}\n" for n in sorted(names)))


def bundle_files(bundle):
    files = {}
    for path in Path(bundle).rglob("*"):
        if path.is_symlink() or not path.is_dir():
            require(path.is_file() and not path.is_symlink(), f"not a regular file: {path.relative_to(bundle)}")
            files[path.relative_to(bundle).as_posix()] = path
    return files


def git(repo, *args):
    return subprocess.run(["git", "-C", str(repo), *args], check=True, capture_output=True, text=True).stdout.strip()


def source_identity(repo):
    require(git(repo, "status", "--porcelain") == "", "source checkout is not clean")
    return git(repo, "rev-parse", "HEAD"), git(repo, "rev-parse", "HEAD^{tree}")


def genesis_from_source(repo):
    out = subprocess.run([sys.executable, "-B", "testing/fixtures/pq_genesis_reference.py"], cwd=repo,
                         check=True, capture_output=True, text=True).stdout
    return json.loads(out)


def schema_from_source(root, migrations):
    """Expected goose version (newest migration) and the writer/reader minimums compiled into the services."""
    versions = [int(m[1]) for p in Path(migrations).glob("*.sql") if (m := re.match(r"(\d+)_", p.name))]
    require(versions, "no migrations")
    writer = re.search(r"^REQUIRED_SCHEMA_VERSION = (\d+)", (root / "services/indexer/dbsession.py").read_text(), re.M)
    reader = re.search(r"requiredSchemaVersion = (\d+)", (root / "services/api/cmd/api/ready.go").read_text())
    require(writer and reader, "schema minimum not found in indexer/API source")
    return {"version": max(versions), "migrations": len(versions), "indexer_writer_min": int(writer[1]),
            "api_reader_min": int(reader[1]), "table": "goose_db_version"}


def profile_digest(genesis, inputs):
    material = {"genesis": genesis, "sources": {p: inputs[p] for p in PROFILE_SOURCES}}
    return hashlib.sha256(json.dumps(material, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def parse_toolchain(text):
    tools = {}
    for key, pattern in (("rustc", r"^rustc (\S+)"), ("rust_host", r"^host: (\S+)"), ("cargo", r"^cargo (\S+)"),
                         ("go", r"^go version go(\S+)"), ("node", r"^v(\d+\.\d+\.\d+)$"),
                         ("npm", r"^(\d+\.\d+\.\d+)$"), ("python", r"^Python (\S+)")):
        match = re.search(pattern, text, re.M)
        require(match, f"toolchain.txt lacks {key}")
        tools[key] = match[1]
    return tools


def elf_machine(path):
    head = Path(path).read_bytes()[:20]
    require(head[:4] == b"\x7fELF", f"{path.name} is not an ELF executable")
    require(head[4] == 2 and head[5] == 1, f"{path.name} is not a 64-bit little-endian ELF")
    return int.from_bytes(head[18:20], "little")


def check_platform(manifest, files):
    require(manifest["platform"] == PLATFORM and manifest["build"]["target"] == TARGET
            and manifest["toolchain"]["rust_host"] == TARGET, f"unsupported platform {manifest['platform']}")
    extra = set(manifest["build"]["features"]) - SUPPORTED_FEATURES
    require(not extra, f"unsupported feature(s) {sorted(extra)}")
    for c in manifest["components"]:
        if c["kind"] == "elf":
            require(elf_machine(files[c["path"]]) == 0x3E, f"{c['name']} is not an x86_64 binary")


def generate(repo, bundle):
    repo, bundle = Path(repo).resolve(), Path(bundle).resolve()
    commit, tree = source_identity(repo)
    (bundle / "source.txt").write_text(commit + "\n")
    (bundle / "source-tree.txt").write_text(tree + "\n")
    toolchain = parse_toolchain((bundle / "toolchain.txt").read_text())
    shutil.rmtree(bundle / "services/migrations", ignore_errors=True)
    shutil.copytree(repo / MIGRATIONS, bundle / "services/migrations")
    tracked = list(LOCKFILES) + list(PROTOCOL.values()) + list(PROFILE_SOURCES) + \
        [f"{MIGRATIONS}/{p.name}" for p in (repo / MIGRATIONS).glob("*.sql")]
    write_sums(bundle / "source-inputs.sha256", repo, tracked)
    inputs = read_sums(bundle / "source-inputs.sha256")
    genesis = genesis_from_source(repo)
    (bundle / "genesis.json").write_text(json.dumps(genesis, indent=2, sort_keys=True) + "\n")
    data_dir = re.search(r'if args\.pq_devnet \{ "([^"]+)"', (repo / "kaspad/src/daemon.rs").read_text())
    require(data_dir, "pq profile data directory not found in kaspad/src/daemon.rs")
    (bundle / "artifact-scope.txt").write_text("\n".join(LIMITATIONS) + "\n")
    files = bundle_files(bundle)
    components = []
    for name, path, kind, command, _ in COMPONENTS:
        members = sorted(f for f in files if f == path or f.startswith(path + "/")) if kind == "tree" else [path]
        require(members and all(m in files for m in members), f"missing build output for {name}: {path}")
        components.append({"name": name, "path": path, "kind": kind, "build_command": command, "files": members})
    components += [{"name": Path(p).name, "path": p, "kind": "source", "git_tree": git(repo, "rev-parse", f"HEAD:{p}"),
                    "dependency_inputs": [f for f in LOCKFILES if f.startswith(p + "/")]} for p in SOURCE_COMPONENTS]
    manifest = {
        "schema": SCHEMA, "release_class": RELEASE_CLASS,
        "repository": "qaspa-org/qaspa", "source": {"commit": commit, "tree": tree},
        "toolchain": toolchain,
        "build": {"target": TARGET, "cargo_profile": "release", "features": [], "cargo_flags": ["--locked"]},
        "lockfiles": {p: inputs[p] for p in LOCKFILES},
        "protocol": {k: {"path": p, "sha256": inputs[p]} for k, p in PROTOCOL.items()},
        "profile": {"name": genesis["profile"], "chain_id": genesis["chain_id"], "genesis_hash": genesis["genesis_hash"],
                    "node_flag": "--pq-devnet", "data_dir": data_dir[1], "digest": profile_digest(genesis, inputs)},
        "db_schema": schema_from_source(repo, repo / MIGRATIONS),
        "platform": PLATFORM,
        "components": components,
        "config_inputs": [{"name": n, "components": c, "secret": s} for n, c, s in CONFIG_INPUTS],
        "limitations": list(LIMITATIONS),
    }
    (bundle / MANIFEST).write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n")
    files = bundle_files(bundle)
    check_platform(manifest, files)
    write_sums(bundle / SEAL, bundle, [f for f in files if f != SEAL])
    return manifest


def verify(bundle, repo=None, expect_commit=None):
    """Accept only the exact sealed bundle; with --repo also recompute every source-derived value."""
    bundle = Path(bundle)
    sums = read_sums(bundle / SEAL)
    files = {k: v for k, v in bundle_files(bundle).items() if k != SEAL}
    require(not sorted(set(sums) - set(files)), f"missing artifact(s): {sorted(set(sums) - set(files))}")
    require(not sorted(set(files) - set(sums)), f"unlisted artifact(s): {sorted(set(files) - set(sums))}")
    for name, digest in sorted(sums.items()):
        require(sha256(files[name]) == digest, f"SHA-256 mismatch: {name}")
    manifest = json.loads((bundle / MANIFEST).read_text())
    require(manifest.get("schema") == SCHEMA, "wrong manifest schema")
    require(all(m in files for m in METADATA), "bundle metadata incomplete")
    source = manifest["source"]
    require((bundle / "source.txt").read_text().strip() == source["commit"]
            and (bundle / "source-tree.txt").read_text().strip() == source["tree"], "source.txt disagrees with manifest")
    require(expect_commit is None or expect_commit == source["commit"],
            f"bundle source commit {source['commit']} is not the expected {expect_commit}")
    require(parse_toolchain((bundle / "toolchain.txt").read_text()) == manifest["toolchain"], "toolchain mismatch")
    inputs = read_sums(bundle / "source-inputs.sha256")
    for path, digest in manifest["lockfiles"].items():
        require(inputs.get(path) == digest, f"lockfile digest mismatch: {path}")
    require(set(manifest["lockfiles"]) == set(LOCKFILES), "lockfile set differs")
    for entry in manifest["protocol"].values():
        require(inputs.get(entry["path"]) == entry["sha256"], f"protocol/corpus digest mismatch: {entry['path']}")
    genesis, profile = json.loads((bundle / "genesis.json").read_text()), manifest["profile"]
    require((genesis["profile"], genesis["chain_id"], genesis["genesis_hash"])
            == (profile["name"], profile["chain_id"], profile["genesis_hash"]), "Genesis/Chain ID disagrees with manifest")
    require(profile_digest(genesis, inputs) == profile["digest"], "profile digest mismatch")
    schema = manifest["db_schema"]
    bundled = {f: f"{MIGRATIONS}/{Path(f).name}" for f in files if f.startswith("services/migrations/")}
    require(bundled == {f"services/migrations/{Path(p).name}": p for p in inputs if p.startswith(MIGRATIONS + "/")}
            and all(sha256(files[f]) == inputs[p] for f, p in bundled.items()), "bundled migrations differ from source")
    versions = [int(re.match(r"(\d+)_", Path(f).name)[1]) for f in bundled]
    require(versions and max(versions) == schema["version"], "bundled migrations disagree with schema version")
    require(schema["version"] >= max(schema["indexer_writer_min"], schema["api_reader_min"]),
            f"incompatible PostgreSQL schema {schema['version']} for indexer/API minimums")
    listed = set()
    for c in manifest["components"]:
        if c["kind"] != "source":
            require(c["files"] and all(f in files for f in c["files"]), f"component {c['name']} incomplete")
            listed.update(c["files"])
    require(set(files) - listed - set(METADATA) == set(), "artifact not owned by any component")
    check_platform(manifest, files)
    if repo:
        repo = Path(repo)
        require(git(repo, "rev-parse", "HEAD") == source["commit"],
                f"source checkout is not the bundle commit {source['commit']}")
        for path, digest in inputs.items():
            require(sha256(repo / path) == digest, f"source input differs from bundle: {path}")
        require(git(repo, "rev-parse", "HEAD^{tree}") == source["tree"], "source tree mismatch")
        require(genesis_from_source(repo) == genesis, "Genesis/Chain ID differs from the canonical source")
        require(schema_from_source(repo, repo / MIGRATIONS) == schema, "PostgreSQL schema differs from source")
        for c in manifest["components"]:
            if c["kind"] == "source":
                require(git(repo, "rev-parse", f"HEAD:{c['path']}") == c["git_tree"], f"{c['name']} tree mismatch")
        require(git(repo, "status", "--porcelain") == "", "source checkout is not clean")
    return manifest


def build(repo, bundle):
    """Run the existing locked build commands from a clean checkout and stage their outputs."""
    repo, bundle = Path(repo).resolve(), Path(bundle).resolve()
    source_identity(repo)
    pin = re.search(r"dtolnay/rust-toolchain@(\S+)", (repo / ".github/workflows/services-live-chain.yml").read_text())
    rustc = subprocess.run(["rustc", "--version", "--verbose"], check=True, capture_output=True, text=True).stdout
    require(pin and f"release: {pin[1]}" in rustc, f"rustc is not the workflow pin {pin and pin[1]}")
    require(not bundle.exists() or not any(bundle.iterdir()), "bundle directory must be empty")
    bundle.mkdir(parents=True, exist_ok=True)
    versions = [rustc] + [subprocess.run(c, check=True, capture_output=True, text=True).stdout
                          for c in (["cargo", "--version"], ["go", "version"], ["node", "--version"],
                                    ["npm", "--version"], [sys.executable, "--version"])]
    run = lambda cmd, cwd=repo: subprocess.run(cmd, cwd=cwd, check=True, shell=isinstance(cmd, str))  # noqa: E731
    run(CARGO)
    run(["make", "-C", "services/api", "build"])
    run("npm ci && npm run build", repo / "services/explorer")
    target = Path(json.loads(subprocess.run(["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"],
                                            cwd=repo, check=True, capture_output=True).stdout)["target_directory"])
    for name, path, kind, _, output in COMPONENTS:
        source = target / output if output.startswith("release/") else repo / output
        if kind == "elf":
            (bundle / path).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(source, bundle / path)
        elif name == "explorer":
            shutil.copytree(source, bundle / path / "build")
    (bundle / "toolchain.txt").write_text("".join(versions))
    return generate(repo, bundle)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("command", choices=("build", "generate", "verify"))
    parser.add_argument("--bundle", type=Path, required=True)
    parser.add_argument("--repo", type=Path)
    parser.add_argument("--expect-commit")
    args = parser.parse_args()
    try:
        if args.command == "verify":
            m = verify(args.bundle, args.repo, args.expect_commit)
            scope = "source recomputed" if args.repo else "source NOT recomputed (no --repo)"
            print(f"RELEASE_BUNDLE=VERIFIED {m['source']['commit']} profile {m['profile']['name']} "
                  f"digest {m['profile']['digest']}; {scope}")
        else:
            require(args.repo, "--repo is required")
            m = (build if args.command == "build" else generate)(args.repo, args.bundle)
            print(f"RELEASE_BUNDLE=GENERATED {m['source']['commit']} ({len(m['components'])} components)")
    except (Rejected, OSError, KeyError, TypeError, ValueError, subprocess.CalledProcessError) as exc:
        parser.exit(1, f"RELEASE_BUNDLE=REJECTED {exc}\n")


if __name__ == "__main__":
    main()

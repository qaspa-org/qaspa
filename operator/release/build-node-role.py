#!/usr/bin/env python3
"""Seal and pack the Qaspa node-role artifact (operator contract v1, section A) from already built binaries.

  build-node-role.py --repo ROOT --bin-dir DIR --out DIR
      ROOT is a clean checkout; DIR holds kaspad, kaspa-cli and qaspa-operator built from it by
      `cargo build --release --locked ...`. Writes OUT/qaspa-node-role-<commit>.tar and OUT/node-role.env.
  build-node-role.py reseal --dir EXTRACTED --out DIR
      NEGATIVE TESTS ONLY: rewrites artifact-inputs.sha256 over an (edited) extracted tree and re-tars it, so a test
      can prove the verifier's manifest checks reject a correctly sealed but wrong artifact. Never use for releases.

Same seal as the Services release bundle (services/release-bundle/release.py): artifact-inputs.sha256 is a closed
`sha256sum` set over every other file; its SHA-256 is the out-of-band QASPA_EXPECT_SEAL. Standard library only.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile

SCHEMA = "qaspa.operator.node-role.v1"
MANIFEST, SEAL = "release-manifest.json", "artifact-inputs.sha256"
TARGET, PLATFORM = "x86_64-unknown-linux-gnu", {"os": "linux", "arch": "x86_64"}
PROFILE_SOURCES = ("testing/fixtures/pq_genesis_reference.py", "consensus/core/src/config/genesis.rs",
                   "consensus/core/src/config/params.rs", "kaspad/src/daemon.rs", "kaspad/src/args.rs")
FACTORY = "consensus/src/consensus/factory.rs"
SOURCE_INPUTS = ("Cargo.lock",) + PROFILE_SOURCES + (FACTORY, "consensus/core/src/constants.rs")   # constants: admission contract
BINARIES = ("kaspad", "kaspa-cli", "qaspa-operator", "stratum-bridge")
CARGO = "cargo build --release --locked -p kaspad -p kaspa-cli -p qaspa-operator -p kaspa-stratum-bridge " \
        "--bin kaspad --bin kaspa-cli --bin qaspa-operator --bin stratum-bridge"
COCKPIT, VERIFIER = "operator/cockpit/qaspa", "operator/release/verify-node-role.sh"
COCKPIT_REQUIRED = ("index.html", "manifest.json", "qaspa.css", "qaspa.js")
REPO_FILES = ("operator/systemd/qaspa-node.service", "operator/systemd/qaspa-bridge.service", "operator/config/operator.json",
              "operator/config/node.env", VERIFIER)
TREES = (("cockpit", COCKPIT), ("systemd", "operator/systemd"), ("config", "operator/config"))
LIMITATIONS = (
    "Controlled pq-devnet-1 development candidate only; no public Testnet/Mainnet claim",
    "Node role plus the existing stratum-bridge (default features, inert until `bridge setup`); no Services, miner or "
    "wallet components",
    "Native Linux x86_64 (glibc) with default Cargo features only",
    "Byte-for-byte rebuild reproducibility is not demonstrated",
)
_LINE = re.compile(r"([0-9a-f]{64})  (\S.*)")


class Rejected(Exception):
    pass


def require(condition, message):
    if not condition:
        raise Rejected(message)


def sha256(path):
    digest = hashlib.sha256()
    with Path(path).open("rb") as stream:
        for block in iter(lambda: stream.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def read_sums(path):
    """Parse a `sha256sum` manifest strictly (release.py read_sums)."""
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


def tree_files(root):
    """Every regular file below root by relative POSIX path; anything else is refused (release.py bundle_files)."""
    files = {}
    for path in Path(root).rglob("*"):
        if path.is_symlink() or not path.is_dir():
            require(path.is_file() and not path.is_symlink(), f"not a regular file: {path.relative_to(root)}")
            files[path.relative_to(root).as_posix()] = path
    return files


def profile_digest(genesis, inputs):
    """Byte-identical to release.py profile_digest: same artifact commit, same digest."""
    material = {"genesis": genesis, "sources": {p: inputs[p] for p in PROFILE_SOURCES}}
    return hashlib.sha256(json.dumps(material, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def parse_toolchain(text):
    tools = {}
    for key, pattern in (("rustc", r"^rustc (\S+)"), ("rust_host", r"^host: (\S+)"), ("cargo", r"^cargo (\S+)")):
        match = re.search(pattern, text, re.M)
        require(match, f"toolchain.txt lacks {key}")
        tools[key] = match[1]
    return tools


def elf_machine(path):
    head = Path(path).read_bytes()[:20]
    require(head[:4] == b"\x7fELF", f"{Path(path).name} is not an ELF executable")
    require(head[4] == 2 and head[5] == 1, f"{Path(path).name} is not a 64-bit little-endian ELF")
    return int.from_bytes(head[18:20], "little")


def git(repo, *args):
    return subprocess.run(["git", "-C", str(repo), *args], check=True, capture_output=True, text=True).stdout.strip()


def run(*cmd, cwd=None):
    return subprocess.run(cmd, cwd=cwd, check=True, capture_output=True, text=True).stdout


def place(source, target, mode):
    require(source.is_file() and not source.is_symlink(), f"missing input: {source}")
    target.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(source, target)
    os.chmod(target, mode)


def seal_and_pack(stage, out, commit, epoch):
    """Write the closed seal, then a deterministic tar: sorted, mtime=epoch, root:root, 0755/0644, no ./ prefix."""
    files = [f for f in tree_files(stage) if f != SEAL]
    write_sums(stage / SEAL, stage, files)
    seal, tar_path = sha256(stage / SEAL), out / f"qaspa-node-role-{commit}.tar"
    partial = tar_path.with_name(tar_path.name + ".partial")
    with tarfile.open(partial, "w", format=tarfile.USTAR_FORMAT) as tar:
        for name in sorted(p.relative_to(stage).as_posix() for p in stage.rglob("*")):
            path, info = stage / name, tarfile.TarInfo(name)
            info.mtime, info.uid, info.gid, info.uname, info.gname = epoch, 0, 0, "", ""
            if path.is_dir():
                info.type, info.mode = tarfile.DIRTYPE, 0o755
                tar.addfile(info)
                continue
            info.size, info.mode = path.stat().st_size, 0o755 if path.stat().st_mode & 0o111 else 0o644
            with path.open("rb") as stream:
                tar.addfile(info, stream)
    partial.replace(tar_path)
    digest = sha256(tar_path)
    (out / "node-role.env").write_text(f"QASPA_EXPECT_COMMIT={commit}\nQASPA_EXPECT_SEAL={seal}\n"
                                       f"QASPA_NODE_ROLE_TAR={tar_path.resolve()}\n")
    print(f"NODE_ROLE=BUILT {commit} seal {seal} tar {tar_path.resolve()} sha256 {digest}")


def build(repo, bin_dir, out):
    repo, bin_dir, out = Path(repo).resolve(), Path(bin_dir).resolve(), Path(out).resolve()
    require(git(repo, "status", "--porcelain") == "", "source checkout is not clean")
    commit, tree = git(repo, "rev-parse", "HEAD"), git(repo, "rev-parse", "HEAD^{tree}")
    epoch = int(git(repo, "log", "-1", "--format=%ct", "HEAD"))
    out.mkdir(parents=True, exist_ok=True)
    stage = Path(tempfile.mkdtemp(prefix=".node-role-stage-", dir=out))
    try:
        for name in BINARIES:
            place(bin_dir / name, stage / "built-cli" / name, 0o755)
            require(elf_machine(stage / "built-cli" / name) == 0x3E, f"{name} is not an x86_64 binary")
        tracked = git(repo, "ls-files", "--", COCKPIT, *REPO_FILES).splitlines()  # tracked only: no ignored debris
        missing = sorted(({f"{COCKPIT}/{n}" for n in COCKPIT_REQUIRED} | set(REPO_FILES)) - set(tracked))
        require(not missing, f"missing tracked input(s): {missing}")
        for rel in sorted(tracked):
            place(repo / rel, stage / rel, 0o755 if rel == VERIFIER else 0o644)
        toolchain_text = run("rustc", "--version", "--verbose") + run("cargo", "--version")
        (stage / "toolchain.txt").write_text(toolchain_text)
        toolchain = parse_toolchain(toolchain_text)
        require(toolchain["rust_host"] == TARGET, f"rust host {toolchain['rust_host']} is not {TARGET}")
        (stage / "source.txt").write_text(commit + "\n")
        (stage / "source-tree.txt").write_text(tree + "\n")
        genesis = json.loads(run(sys.executable, "-B", "testing/fixtures/pq_genesis_reference.py", cwd=repo))
        (stage / "genesis.json").write_text(json.dumps(genesis, indent=2, sort_keys=True) + "\n")
        write_sums(stage / "source-inputs.sha256", repo, SOURCE_INPUTS)
        inputs = read_sums(stage / "source-inputs.sha256")
        db = re.search(r"pub const LATEST_DB_VERSION: u32 = (\d+);", (repo / FACTORY).read_text())
        # the node admission contract (PR 93): an update to another contract cannot reuse the node's data directory
        contract = re.search(r"pub const PQ_PAYMENT_CONTRACT_VERSION: u16 = (\d+);",
                             (repo / "consensus/core/src/constants.rs").read_text())
        require(contract, "consensus/core/src/constants.rs lacks PQ_PAYMENT_CONTRACT_VERSION")
        require(db, f"LATEST_DB_VERSION not found in {FACTORY}")
        (stage / "artifact-scope.txt").write_text("\n".join(LIMITATIONS) + "\n")
        files = tree_files(stage)
        components = [{"name": n, "kind": "elf", "path": f"built-cli/{n}", "files": [f"built-cli/{n}"]}
                      for n in BINARIES]
        components += [{"name": n, "kind": "tree", "path": p, "files": sorted(f for f in files if f.startswith(p + "/"))}
                       for n, p in TREES]
        components.append({"name": "verifier", "kind": "script", "path": VERIFIER, "files": [VERIFIER]})
        manifest = {
            "schema": SCHEMA, "role": "node", "release_class": "development", "repository": "qaspa-org/qaspa",
            "source": {"commit": commit, "tree": tree}, "toolchain": toolchain,
            "build": {"target": TARGET, "cargo_profile": "release", "features": [], "cargo_flags": ["--locked"],
                      "source_date_epoch": epoch, "command": CARGO},
            "profile": {"name": genesis["profile"], "operator_profile": "pq-devnet", "chain_id": genesis["chain_id"],
                        "genesis_hash": genesis["genesis_hash"], "node_flag": "--pq-devnet",
                        "digest": profile_digest(genesis, inputs)},
            "node_db_version": int(db[1]), "admission_contract": int(contract[1]), "platform": PLATFORM,
            "components": components,
            "limitations": list(LIMITATIONS),
        }
        (stage / MANIFEST).write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n")
        seal_and_pack(stage, out, commit, epoch)
    finally:
        shutil.rmtree(stage, ignore_errors=True)


def reseal(directory, out):
    directory, out = Path(directory).resolve(), Path(out).resolve()
    for path in [directory, *directory.rglob("*")]:
        if not path.is_symlink():
            os.chmod(path, path.stat().st_mode | 0o200)  # a verified extraction is read-only
    commit = (directory / "source.txt").read_text().strip()
    epoch = json.loads((directory / MANIFEST).read_text())["build"]["source_date_epoch"]
    out.mkdir(parents=True, exist_ok=True)
    seal_and_pack(directory, out, commit, int(epoch))


def main():
    reseal_mode = sys.argv[1:2] == ["reseal"]
    parser = argparse.ArgumentParser(prog="build-node-role.py" + (" reseal" if reseal_mode else ""), description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    if reseal_mode:
        parser.add_argument("--dir", type=Path, required=True,
                            help="NEGATIVE TESTS ONLY: extracted tree to reseal (an edited, wrong artifact)")
    else:
        parser.add_argument("--repo", type=Path, required=True, help="clean source checkout")
        parser.add_argument("--bin-dir", type=Path, required=True, help="kaspad, kaspa-cli, qaspa-operator")
    parser.add_argument("--out", type=Path, required=True, help="output directory for the tar and node-role.env")
    args = parser.parse_args(sys.argv[2:] if reseal_mode else sys.argv[1:])
    try:
        reseal(args.dir, args.out) if reseal_mode else build(args.repo, args.bin_dir, args.out)
    except (Rejected, OSError, KeyError, TypeError, ValueError, subprocess.CalledProcessError) as exc:
        detail = exc.stderr.strip() if isinstance(exc, subprocess.CalledProcessError) and exc.stderr else ""
        parser.exit(1, f"NODE_ROLE=BUILD_FAILED {exc} {detail}".rstrip() + "\n")


if __name__ == "__main__":
    main()

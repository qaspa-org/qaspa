#!/usr/bin/env bash
# Verify and extract a Qaspa node-role artifact: the trusted first step (operator contract v1, sections A and F).
#
#   verify-node-role.sh TAR DEST SEAL COMMIT [PROFILE]
#
# SEAL and COMMIT are the out-of-band QASPA_EXPECT_SEAL (SHA-256 of artifact-inputs.sha256) and QASPA_EXPECT_COMMIT.
# DEST must not exist. Every member is validated before any is written; extraction writes only regular files and
# directories (no links, absolute or `..` paths, duplicates); then the seal is compared with SEAL, every file is
# checked against it, the seal must list every file, and the manifest is checked -- all before anything from the
# artifact is executed. Nothing from DEST is ever sourced, imported or run here. Needs bash, coreutils, GNU find and
# python3 (stdlib only, isolated mode).
#
# Exit 0: DEST is the verified, read-only artifact; the last stdout line is
#   NODE_ROLE=VERIFIED <commit> profile <name> operator_profile <p> seal <seal> db <n>
# Exit 1: rejected; DEST removed (the line says so, or that it could not be); the last stderr line is
#   NODE_ROLE=REJECTED <reason>.
# Exit 2: usage.
#
# Same extraction and seal rules as verify_bundle in services/release-bundle/RUNBOOK.md section 1, except that this
# uses `python3`, not `python3.11`: the node host is Ubuntu 24.04 (python3 is 3.12) and Cockpit's bridge already
# depends on python3, so no extra interpreter is installed for the node role.

usage() {
    echo "usage: verify-node-role.sh TAR DEST SEAL COMMIT [PROFILE]${1:+ ($1)}" >&2
    exit 2
}
[ $# -eq 4 ] || [ $# -eq 5 ] || usage "wrong number of arguments"
[[ $3 =~ ^[0-9a-f]{64}$ ]] || usage "SEAL must be 64 lowercase hex characters"
[[ $4 =~ ^[0-9a-f]{40}$ ]] || usage "COMMIT must be 40 lowercase hex characters"
[ $# -eq 4 ] || [ -n "$5" ] || usage "PROFILE must not be empty"
[ -n "$2" ] || usage "DEST must not be empty"

verify_node_role() (
    set -euo pipefail
    archive=$1 destination=$2 seal=$3 commit=$4 profile=${5:-}
    reason=""
    fail() { reason=$*; reason=${reason//$'\n'/ }; exit 1; }  # one line: REJECTED stays the last stderr line
    if [ -e "$destination" ] || [ -L "$destination" ]; then
        echo "NODE_ROLE=REJECTED $destination already exists; nothing extracted" >&2
        exit 1
    fi
    # mkdir without -p for DEST itself: fails if anything appeared at DEST since the check above
    if ! mkdir -p -- "$(dirname -- "$destination")" || ! mkdir -m 0755 -- "$destination"; then
        echo "NODE_ROLE=REJECTED cannot create $destination; nothing extracted" >&2
        exit 1
    fi
    # From here on any failure removes DEST; the REJECTED line is the last stderr line.
    # `--`: DEST is a path even when it starts with "-"; the footer says whether it is really gone (review 4911462753).
    trap 'status=$?; if [ "$status" != 0 ]; then chmod -R u+w -- "$destination" 2>/dev/null || true
        if rm -rf -- "$destination"; then removed="$destination removed"; else removed="$destination could NOT be removed; remove it before reusing it"; fi
        echo "NODE_ROLE=REJECTED ${reason:-unexpected failure (exit $status)}; $archive is not node role $commit with seal $seal; $removed" >&2; fi' EXIT
    [ -f "$archive" ] || fail "no such artifact: $archive"
    out=$(python3 -I - "$archive" "$destination" <<'PY'
import os
from pathlib import Path, PurePosixPath
import sys
import tarfile

archive, destination = sys.argv[1:]
root = Path(destination).resolve()
seen = set()
# Bounds before any byte is written: the sealer writes a plain (uncompressed) tar, so no decompression is accepted,
# and the declared sizes must fit a fixed cap and leave a reserve free on DEST's filesystem (a running node may share it).
MAX_BYTES, MAX_MEMBERS, RESERVE = 512 << 20, 4096, 512 << 20
# Directories, including implicit parents, are bounded too (each costs a block and an inode); the sealed artifact
# has a few dozen.
MAX_DIRS, DIR_COST = 256, 4096
override = os.environ.get("QASPA_VERIFY_MAX_BYTES", "")  # tests may only lower the cap
if override.isdigit():
    MAX_BYTES = min(MAX_BYTES, int(override))
try:
    with tarfile.open(archive, "r:") as bundle:
        # Counted while the headers are parsed (review 4911462766): getmembers() would read and keep every header of
        # an oversized archive before the limit could reject it.
        members = []
        for member in bundle:
            if member.size < 0:
                raise SystemExit(f"negative artifact size: {member.name}")
            if member.issparse():
                raise SystemExit(f"sparse artifact entry: {member.name}")
            members.append(member)
            if len(members) > MAX_MEMBERS:
                raise SystemExit(f"artifact has more than {MAX_MEMBERS} entries")
        declared = sum(m.size for m in members if m.isfile())
        if declared > MAX_BYTES:
            raise SystemExit(f"artifact declares {declared} bytes, more than the {MAX_BYTES}-byte limit")
        dirs = set()
        for member in members:
            parts = tuple(part for part in PurePosixPath(member.name).parts if part not in ("", "."))
            depth = len(parts) - (0 if member.isdir() else 1)
            # Depth first, then the running count: prefixes cost memory quadratic in depth (review 4907728799).
            if depth > MAX_DIRS:
                raise SystemExit(f"artifact path nests {depth} directories, more than {MAX_DIRS}")
            dirs.update(parts[:i] for i in range(1, depth + 1))
            if len(dirs) > MAX_DIRS:
                raise SystemExit(f"artifact would create at least {len(dirs)} directories, more than {MAX_DIRS}")
        fs = os.statvfs(root)
        if fs.f_bavail * fs.f_frsize < declared + len(dirs) * DIR_COST + RESERVE:
            raise SystemExit(f"not enough space for {declared} bytes plus a {RESERVE}-byte reserve under {root}")
        if fs.f_files and fs.f_favail < len(members) + len(dirs) + 1024:
            raise SystemExit(f"not enough free inodes under {root} for {len(members)} entries and {len(dirs)} directories")
        # Every member is validated before the first one is written (review 4912855365): a later invalid entry
        # rejects the archive with nothing extracted.
        plan = []
        for member in members:
            name = PurePosixPath(member.name)
            if name.is_absolute() or ".." in name.parts:
                raise SystemExit(f"unsafe artifact path: {member.name}")
            parts = tuple(part for part in name.parts if part not in ("", "."))
            if not parts:
                if member.isdir():
                    continue
                raise SystemExit(f"invalid artifact path: {member.name}")
            if member.issym() or member.islnk() or not (member.isdir() or member.isfile()):
                raise SystemExit(f"unsupported artifact entry: {member.name}")
            relative = Path(*parts)
            if relative in seen:
                raise SystemExit(f"duplicate artifact path: {member.name}")
            seen.add(relative)
            plan.append((member, root / relative))
        # Enforce the preflight byte budget across all files, checking actual bytes before each write.
        remaining = declared
        for member, target in plan:
            if member.isdir():
                target.mkdir(parents=True, exist_ok=True)
                continue
            target.parent.mkdir(parents=True, exist_ok=True)
            source = bundle.extractfile(member)
            if source is None:
                raise SystemExit(f"missing artifact bytes: {member.name}")
            with source, target.open("xb") as output:
                while chunk := source.read(min(1 << 20, remaining + 1)):
                    if len(chunk) > remaining:
                        raise SystemExit(f"artifact exceeds the {declared}-byte extraction budget")
                    output.write(chunk)
                    remaining -= len(chunk)
            os.chmod(target, 0o755 if member.mode & 0o111 else 0o644)
except SystemExit as exc:
    print(exc)
    sys.exit(1)
except Exception as exc:  # unreadable tar, I/O error: a reason, never a traceback
    print(f"extraction failed: {type(exc).__name__}: {exc}")
    sys.exit(1)
PY
) || fail "$out"
    [ -f "$destination/artifact-inputs.sha256" ] && [ ! -L "$destination/artifact-inputs.sha256" ] \
        || fail "no artifact-inputs.sha256"
    actual=$(sha256sum <"$destination/artifact-inputs.sha256" | cut -d' ' -f1)
    [ "$actual" = "$seal" ] || fail "trust-anchor mismatch: artifact-inputs.sha256 is $actual, expected seal $seal"
    # find takes no `--`: an option-like relative DEST is given to it as ./DEST (review 4912122122)
    dest_path=$destination
    case $dest_path in -*) dest_path=./$dest_path ;; esac
    (cd -- "$destination" && sha256sum --strict --quiet -c artifact-inputs.sha256) >&2 \
        || fail "file(s) differ from artifact-inputs.sha256"
    # closed set: only directories and regular files, each listed in the seal
    other=$(find "$dest_path" ! -type d ! -type f -print)
    [ -z "$other" ] || fail "not a regular file or directory: $other"
    unlisted=$(cd -- "$destination" && { find . -type f ! -path ./artifact-inputs.sha256 -printf '%P\0'
        sed -E 's/^[0-9a-f]{64}  //' artifact-inputs.sha256 artifact-inputs.sha256 | tr '\n' '\0'
    } | LC_ALL=C sort -z | LC_ALL=C uniq -zu | tr '\0' '\n')
    [ -z "$unlisted" ] || fail "unlisted artifact file(s): $unlisted"
    host=$(uname -m)
    [ "$host" = x86_64 ] || fail "host architecture is $host, the node role is x86_64 only"
    # Manifest checks: inline, isolated python reading DEST as data only (nothing imported from it).
    out=$(python3 -I - "$destination" "$commit" "$profile" <<'PY'
import hashlib
import json
from pathlib import Path
import re
import sys

SCHEMA = "qaspa.operator.node-role.v1"
SEAL = "artifact-inputs.sha256"
TARGET, PLATFORM = "x86_64-unknown-linux-gnu", {"os": "linux", "arch": "x86_64"}
PROFILE_SOURCES = ("testing/fixtures/pq_genesis_reference.py", "consensus/core/src/config/genesis.rs",
                   "consensus/core/src/config/params.rs", "kaspad/src/daemon.rs", "kaspad/src/args.rs")
METADATA = {"source.txt", "source-tree.txt", "toolchain.txt", "genesis.json", "source-inputs.sha256",
            "artifact-scope.txt", "release-manifest.json"}
COMPONENTS = {"kaspad": "elf", "kaspa-cli": "elf", "qaspa-operator": "elf", "stratum-bridge": "elf", "cockpit": "tree",
              "systemd": "tree", "config": "tree", "verifier": "script"}
LINE = re.compile(r"([0-9a-f]{64})  (\S.*)")


class Rejected(Exception):
    pass


def require(condition, message):
    if not condition:
        raise Rejected(message)


def read_sums(path):
    entries = {}
    for line in path.read_text().splitlines():
        match = LINE.fullmatch(line)
        require(match and match[2] not in entries, f"malformed {path.name}: {line!r}")
        entries[match[2]] = match[1]
    require(entries, f"empty {path.name}")
    return entries


def profile_digest(genesis, inputs):  # byte-identical to services/release-bundle/release.py profile_digest
    material = {"genesis": genesis, "sources": {p: inputs[p] for p in PROFILE_SOURCES}}
    return hashlib.sha256(json.dumps(material, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def parse_toolchain(text):
    tools = {}
    for key, pattern in (("rustc", r"^rustc (\S+)"), ("rust_host", r"^host: (\S+)"), ("cargo", r"^cargo (\S+)")):
        match = re.search(pattern, text, re.M)
        require(match, f"toolchain.txt lacks {key}")
        tools[key] = match[1]
    return tools


def check(root, commit, operator_profile):
    files = {p.relative_to(root).as_posix(): p for p in root.rglob("*") if p.is_file() and not p.is_symlink()}
    files.pop(SEAL)
    require(METADATA <= set(files), f"artifact metadata incomplete: {sorted(METADATA - set(files))}")
    manifest = json.loads(files["release-manifest.json"].read_text())
    require(manifest.get("schema") == SCHEMA, f"wrong manifest schema {manifest.get('schema')!r}")
    require(manifest.get("role") == "node", f"wrong role {manifest.get('role')!r}")
    source = manifest["source"]
    require(files["source.txt"].read_text() == source["commit"] + "\n"
            and files["source-tree.txt"].read_text() == source["tree"] + "\n", "source.txt disagrees with manifest")
    require(source["commit"] == commit, f"artifact source commit {source['commit']} is not the expected {commit}")
    require(parse_toolchain(files["toolchain.txt"].read_text()) == manifest["toolchain"], "toolchain mismatch")
    require(manifest["platform"] == PLATFORM and manifest["build"]["target"] == TARGET
            and manifest["toolchain"]["rust_host"] == TARGET, f"unsupported platform {manifest['platform']}")
    require(manifest["build"]["features"] == [], f"unsupported feature(s) {manifest['build']['features']}")
    genesis, profile = json.loads(files["genesis.json"].read_text()), manifest["profile"]
    require((genesis["profile"], genesis["chain_id"], genesis["genesis_hash"])
            == (profile["name"], profile["chain_id"], profile["genesis_hash"]), "Genesis/Chain ID disagrees with manifest")
    inputs = read_sums(files["source-inputs.sha256"])
    require(all(p in inputs for p in PROFILE_SOURCES), "source-inputs.sha256 lacks a profile source")
    require(profile_digest(genesis, inputs) == profile["digest"], "profile digest mismatch")
    require(not operator_profile or operator_profile == profile["operator_profile"],
            f"artifact operator profile {profile['operator_profile']!r} is not the expected {operator_profile!r}")
    db = manifest["node_db_version"]
    require(type(db) is int and db > 0, f"invalid node_db_version {db!r}")
    contract = manifest.get("admission_contract", 1)   # artifacts before the field serve contract 1
    require(type(contract) is int and contract > 0, f"invalid admission_contract {contract!r}")
    components = {c["name"]: c for c in manifest["components"]}
    require(len(components) == len(manifest["components"])
            and {n: c["kind"] for n, c in components.items()} == COMPONENTS, "component set differs")
    listed = set()
    for name, c in components.items():
        missing = [f for f in c["files"] if f not in files]
        require(c["files"] and not missing, f"component {name} incomplete: {missing}")
        require(all(f == c["path"] or f.startswith(c["path"] + "/") for f in c["files"]),
                f"component {name} lists a file outside {c['path']}")
        if c["kind"] in ("elf", "script"):
            require(c["files"] == [c["path"]] and files[c["path"]].stat().st_mode & 0o111,
                    f"{name} is not a single executable file")
        if c["kind"] == "elf":
            require(c["path"] == f"built-cli/{name}", f"{name} is not at built-cli/{name}")
            head = files[c["path"]].read_bytes()[:20]
            require(head[:4] == b"\x7fELF", f"{name} is not an ELF executable")
            require(head[4] == 2 and head[5] == 1, f"{name} is not a 64-bit little-endian ELF")
            require(int.from_bytes(head[18:20], "little") == 0x3E, f"{name} is not an x86_64 binary")
        listed.update(c["files"])
    unowned = sorted(set(files) - listed - METADATA)
    require(not unowned, f"artifact file(s) not owned by any component: {unowned}")
    for value in (profile["name"], profile["operator_profile"]):
        require(isinstance(value, str) and re.fullmatch(r"[a-z0-9][a-z0-9.-]{0,63}", value), f"bad profile {value!r}")
    return f"{profile['name']} {profile['operator_profile']} {db}"


try:
    print(check(Path(sys.argv[1]).resolve(), sys.argv[2], sys.argv[3]))
except Rejected as exc:
    print(exc)
    sys.exit(1)
except Exception as exc:  # malformed manifest (missing key, wrong type, bad JSON): a reason, never a traceback
    print(f"malformed artifact: {type(exc).__name__}: {exc}")
    sys.exit(1)
PY
) || fail "$out"
    read -r name operator_profile db <<<"$out"
    chmod -R a-w -- "$destination"   # `--`: an option-like DEST is still a path (review 4912122122)
    echo "NODE_ROLE=VERIFIED $commit profile $name operator_profile $operator_profile seal $seal db $db"
)

verify_node_role "$@"   # not in a `||` list: that would disable set -e inside the subshell
status=$?
[ "$status" = 0 ] || exit 1

#!/usr/bin/env python3
"""Build, describe and verify the controlled Stage B release bundle (G9.1/G9.2).

The bundle reuses the Mining/Wallet evidence layout: source.txt, source-tree.txt, toolchain.txt,
source-inputs.sha256, genesis.json, artifact-scope.txt and a closed `sha256sum` set in
artifact-inputs.sha256. release-manifest.json only binds those values together; every identity value
is read from its canonical source (git, testing/fixtures/pq_genesis_reference.py, kaspad, migrations).

  release.py build    --repo ROOT --bundle DIR   # run the existing locked build commands, then generate
  release.py generate --repo ROOT --bundle DIR   # describe already staged build outputs
  release.py verify   --bundle DIR [--repo ROOT] [--expect-commit SHA]
  release.py compare --bundle DIR --other DIR [--explained GLOB=REASON ...]   # independent rebuild (G9.2 step 8)
Standard library only.
"""
import argparse
import fnmatch
import hashlib
import io
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tarfile

SCHEMA = "qaspa.services.release-bundle.v2"
MANIFEST, SEAL = "release-manifest.json", "artifact-inputs.sha256"
TARGET, PLATFORM = "x86_64-unknown-linux-gnu", {"os": "linux", "arch": "x86_64"}
SUPPORTED_FEATURES = frozenset()  # default features only; kaspad refuses devnet-prealloc on the PQ profile
# No public Qaspa profile exists yet (P0-03/G1): every bundle is a controlled development candidate.
RELEASE_CLASS = "development"
PILOT = "pq-devnet-1"
QUALIFICATION = "pq-testnet-3"
# Bundle entry points are deliberately narrower than the wallet's readable profiles.
NODE_FLAGS = {PILOT: "--pq-devnet", QUALIFICATION: "--pq-testnet-3"}
WRITE_SUITES = {PILOT: 1, "pq-testnet-2": 2, QUALIFICATION: 2}

MIGRATIONS = "services/api/db/migrations"
LOCKFILES = ("Cargo.lock", "services/api/go.sum", "services/explorer/package-lock.json",
             "services/explorer/shared/live-ui/kgi/package-lock.json",
             "services/indexer/requirements.txt", "services/indexer/rust/Cargo.lock",
             "services/socket/Pipfile.lock", "services/socket/requirements.txt")
PROTOCOL = {"spec": "docs/protocol/PQ_PAYMENT_V1.md", "corpus": "testing/fixtures/pq_payment_v1.json",
            "corpus_schema": "testing/fixtures/pq_payment_v1.schema.json",
            "qualification_corpus": "testing/fixtures/pq_payment_87.json"}
PROFILE_SOURCES = ("testing/fixtures/pq_genesis_reference.py", "consensus/core/src/config/genesis.rs",
                   "consensus/core/src/config/params.rs", "kaspad/src/daemon.rs", "kaspad/src/args.rs",
                   "kaspad/src/profile_report.rs", "kaspad/src/profile_report/effective.rs",
                   "crypto/muhash/src/lib.rs", "testing/fixtures/pq_testnet3_reference.py",
                   "testing/fixtures/pq_testnet3.json", "crypto/addresses/src/payment_contract.rs")
FORMAT_SOURCES = ("wallet/core/src/storage/local/wallet.rs", "wallet/core/src/storage/local/payload.rs",
                  "wallet/core/src/storage/payment_keys.rs", "crypto/mldsa/src/payment.rs",
                  "consensus/src/consensus/factory.rs", "cli/src/main.rs", "wallet/keys/src/pq_payment_derivation.rs")
COMPILED_REPORTS = {"node_profile": "compiled-node-profile.json", "wallet_format": "compiled-wallet-format.json"}
METADATA = ("source.txt", "source-tree.txt", "toolchain.txt", "source-inputs.sha256", "genesis.json",
            "artifact-scope.txt", MANIFEST, *COMPILED_REPORTS.values())
# name, bundle path, kind, existing locked build command (from the Mining/Wallet/Services workflows), output
CARGO = "cargo build --release --locked -p kaspad -p kaspa-cli -p miner-agent -p kaspa-stratum-bridge " \
        "--bin kaspad --bin kaspa-cli --bin miner-agent --bin stratum-bridge"
# the indexer writer: its own nested workspace, lockfile and pinned toolchain (services/indexer/rust/rust-toolchain.toml)
INDEXER = "services/indexer/rust"
INDEXER_CARGO = "cargo build --release --locked -p simply-kaspa-indexer (in services/indexer/rust)"
COMPONENTS = (
    ("kaspad", "built-cli/kaspad", "elf", CARGO, "release/kaspad"),
    ("kaspa-cli", "built-cli/kaspa-cli", "elf", CARGO, "release/kaspa-cli"),
    ("miner-agent", "built-cli/miner-agent", "elf", CARGO, "release/miner-agent"),
    ("stratum-bridge", "built-cli/stratum-bridge", "elf", CARGO, "release/stratum-bridge"),
    ("api", "services/bin/api", "elf", "make -C services/api build", "services/api/bin/api"),
    ("qaspa-indexer", "services/bin/qaspa-indexer", "elf", INDEXER_CARGO, INDEXER + "/target/release/simply-kaspa-indexer"),
    ("explorer", "services/explorer", "tree", "npm ci && npm run build (in services/explorer)",
     "services/explorer/build"),
    ("migrations", "services/migrations", "tree", "copied from " + MIGRATIONS, MIGRATIONS),
)
# Run from source: bundled as `git archive` of the commit's tree; identity is that git tree id, recomputed offline.
# services/release-bundle carries this verifier, the preflight, the runbook and the configuration example.
SOURCE_COMPONENTS = ("services/indexer", "services/socket", "services/release-bundle")
# Explorer runtime: react-router-serve needs the locked production dependencies (`npm ci --omit=dev`).
EXPLORER_RUNTIME = ("services/explorer/package.json", "services/explorer/package-lock.json")
# the Explorer build the runbook serves: react-router-serve starts build/server/index.js, which serves build/client/
EXPLORER_BUILD = ("services/explorer/build/server/index.js", "services/explorer/build/client/")
# Endpoints baked into the release Explorer build: the documented single-host controlled topology (RUNBOOK.md).
EXPLORER_ENV = {"VITE_API_BASE": "http://127.0.0.1:8080", "VITE_SOCKET_URL": "http://127.0.0.1:8081"}
CONFIG_INPUTS = (  # names only; values, and secrets in particular, are never recorded
    ("ADDRESS_PROFILE", "api,indexer,socket", False), ("EXPECTED_GENESIS_HASH", "api,indexer,socket", False),
    ("EXPECTED_NETWORK_NAME", "socket", False),
    ("ENABLE_STEALTH_INDEXING", "indexer", False),
    ("DATABASE_URL", "api,indexer", True), ("SQL_URI", "indexer", True),
    ("KASPAD_HOST_1", "indexer,socket", False), ("KASPAD_RPC_ADDRESS", "api", False),
    ("KASPAD_ENABLED", "api", False), ("HOST", "api", False), ("PORT", "api", False),
    ("CORS_ALLOWED_ORIGINS", "api", False), ("RATE_LIMIT_ENABLED", "api", False),
    ("VITE_API_BASE", "explorer build", False), ("VITE_SOCKET_URL", "explorer build", False),
    ("kaspad {selector} --utxoindex --appdir --rpclisten --listen", "node", False),
)
LIMITATIONS = (
    "Controlled {profile} development/demo candidate only; no public Testnet/Mainnet or H6 claim",
    "Chain identity is the provisional {profile} Genesis; independent P0-03/G1 launch identity is not qualified",
    "Native Linux x86_64 (glibc) with default Cargo features only",
    "Byte-for-byte rebuild reproducibility is not demonstrated; Go VCS stamps and npm build metadata may vary",
    "The indexer writer is the bundled Rust executable services/bin/qaspa-indexer (nested workspace"
    " services/indexer/rust, its own Cargo.lock and pinned toolchain); the bundled services/indexer source tree only"
    " serves read-only probes (preflight, live checks); the Python writer is deleted from it",
    "Socket.IO and the indexer probes run from the bundled source trees (git tree ids recorded); their Python packages"
    " are installed from PyPI: Socket.IO with --require-hashes, the probes from version ranges (not hash-locked)",
    "Explorer bakes VITE_API_BASE=http://127.0.0.1:8080 and VITE_SOCKET_URL=http://127.0.0.1:8081 at build time;"
    " other endpoints need a rebuild from the recorded source",
    "Explorer server dependencies are installed with npm ci --omit=dev from the bundled package-lock.json",
    "Unsupported: other OS/architectures, non-default Cargo features, UTXO preallocation, public RPC exposure,"
    " multi-host deployment, automatic node failover, pruned-history sources for a full-history index",
    "DB schema compatibility is local storage compatibility, separate from consensus/relay compatibility",
    "Compiled reports describe these normal release executables; they do not attest running node state,"
    " prove binary reproducibility, or authorize an upgrade of a different profile",
    "Wallet capacity is finite; retaining and reading old data does not guarantee that an older writer can"
    " create another payment. Only the separately recorded installed A-to-B exercise qualifies continuation",
    "Only the historical suite supports PQ roots. Testnet3 uses covered random-key batches only.",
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


def tree_hex(path):
    """The git tree object id of a directory of regular files, computed without git (executable bit = 100755)."""
    entries = []
    for child in Path(path).iterdir():
        require(not child.is_symlink() and (child.is_file() or child.is_dir()), f"not a regular file: {child}")
        if child.is_dir():
            entries.append((child.name + "/", b"40000 " + child.name.encode(), bytes.fromhex(tree_hex(child))))
        else:
            data = child.read_bytes()
            mode = b"100755" if child.stat().st_mode & 0o100 else b"100644"
            entries.append((child.name, mode + b" " + child.name.encode(),
                            hashlib.sha1(b"blob %d\0" % len(data) + data).digest()))
    body = b"".join(head + b"\0" + oid for _, head, oid in sorted(entries, key=lambda e: e[0].encode()))
    return hashlib.sha1(b"tree %d\0" % len(body) + body).hexdigest()


def git(repo, *args):
    return subprocess.run(["git", "-C", str(repo), *args], check=True, capture_output=True, text=True).stdout.strip()


def source_identity(repo):
    require(git(repo, "status", "--porcelain") == "", "source checkout is not clean")
    return git(repo, "rev-parse", "HEAD"), git(repo, "rev-parse", "HEAD^{tree}")


def genesis_from_source(repo, profile=PILOT):
    require(profile in NODE_FLAGS, "unsupported bundle profile")
    reference = (["testing/fixtures/pq_testnet3_reference.py"] if profile == QUALIFICATION
                 else ["testing/fixtures/pq_genesis_reference.py", "--profile", profile])
    out = subprocess.run([sys.executable, "-B", *reference], cwd=repo, check=True, capture_output=True, text=True).stdout
    genesis = json.loads(out)
    require(genesis["profile"] == profile, "genesis reference returned a different profile")
    if profile == QUALIFICATION:
        require(genesis == json.loads((Path(repo) / "testing/fixtures/pq_testnet3.json").read_text()),
                "qualification genesis reference disagrees with the reviewed vectors")
    return genesis


def data_dir_from_source(repo, profile):
    """The node's data directory name for `profile`, read from `Args::data_network_name` (kaspad/src/args.rs; older
    trees had it inline in daemon.rs). Two source forms name the same directory: the literal of the single-profile
    node (`if self.pq_devnet { "qaspa-pq-devnet-1".into() }`) and the profile-derived name of the multi-profile node
    (`format!("qaspa-{}", profile.name())`). Any other form is refused rather than guessed."""
    for f in ("kaspad/src/args.rs", "kaspad/src/daemon.rs"):
        path = repo / f
        if not path.is_file():
            continue
        text = path.read_text()
        if m := re.search(r'(?:args|self)\.pq_devnet \{ "([^"]+)"', text):
            return m[1]
        if re.search(r'format!\("qaspa-\{\}", profile\.name\(\)\)', text):
            return f"qaspa-{profile}"
    require(False, "pq profile data directory not found in kaspad/src/args.rs or daemon.rs")


# Migration metadata (upgrade plan 3.4). Migrations up to MIGRATION_BASELINE are applied on the live pilot and their
# files are frozen byte for byte (plan 3.1: an upgrade requires every migration <= N to be equal), so their metadata
# lives here; every later migration declares it in one header line of its own file:
#   -- qaspa-migration: {"rebuilds": [...], "changes": [...], "measured": null | {...}[, "supported_from": N]}
# rebuilds: tables and indexes the migration rebuilds (space estimate); changes: tables or table.column whose values
# it changes on purpose (fingerprint, plan 4.4); measured: time, space, WAL and locks on the pilot's volume, required
# for a migration that writes to or rebuilds a large table; supported_from: the oldest live schema an upgrade to a
# bundle whose newest migration this is accepts, default version - 1. A file stays byte-identical once released, so an
# older migration keeps its declaration; only the newest one's applies.
MIGRATION_BASELINE = 5
LEGACY_MIGRATIONS = {5: {"rebuilds": ["idx_tx_outputs_address", "idx_tx_outputs_unspent"], "changes": [],
                         "measured": None}}
MIGRATION_HEADER = "-- qaspa-migration: "
MIGRATION_KEYS = {"rebuilds", "changes", "measured", "supported_from"}
MEASURED_KEYS = {"seconds": (int, float), "bytes": int, "wal_bytes": int, "locks": list, "volume": str}
# Tables that do not grow with the chain; every other existing table is large.
SMALL_TABLES = {"vars", "network_info", "goose_db_version"}
NAME = r"[a-z_][a-z0-9_]*"
WRITES = re.compile(r"\b(?:ALTER\s+TABLE|UPDATE|DELETE\s+FROM|INSERT\s+INTO|TRUNCATE(?:\s+TABLE)?|CLUSTER|"
                    r"REINDEX\s+TABLE|VACUUM\s+FULL|CREATE\s+(?:UNIQUE\s+)?INDEX(?:\s+CONCURRENTLY)?"
                    r"(?:\s+IF\s+NOT\s+EXISTS)?(?:\s+\w+)?\s+ON)\s+(?:ONLY\s+)?(?:public\.)?(\w+)", re.I)


def large_tables_written(up, existing):
    """The large existing tables an Up section writes to or rebuilds (SQL comments ignored)."""
    code = re.sub(r"--[^\n]*", "", up)
    return sorted({t.lower() for t in WRITES.findall(code)} & (existing - SMALL_TABLES))


def migrations_metadata(texts):
    """{supported_from, migration_metadata} from the migration files ({version: text}), validated. Build and verify
    both derive it from the files, so the manifest cannot disagree with them."""
    require(texts, "no migrations")
    newest, existing, entries = max(texts), set(), []
    for version in sorted(texts):
        text = texts[version]
        up = text.split("-- +goose Down")[0]
        headers = [line[len(MIGRATION_HEADER):] for line in text.splitlines() if line.startswith(MIGRATION_HEADER)]
        if version <= MIGRATION_BASELINE:
            require(not headers, f"migration {version} is frozen; its metadata is LEGACY_MIGRATIONS")
            meta = LEGACY_MIGRATIONS.get(version)
        else:
            require(len(headers) == 1, f"migration {version} needs exactly one '{MIGRATION_HEADER.strip()}' header line")
            try:
                meta = json.loads(headers[0])
            except ValueError:
                raise Rejected(f"migration {version}: its metadata header is not JSON") from None
            require(isinstance(meta, dict) and set(meta) <= MIGRATION_KEYS and {"rebuilds", "changes", "measured"} <= set(meta),
                    f"migration {version}: metadata keys must be rebuilds, changes, measured[, supported_from]")
            declared = meta.get("supported_from", version - 1)
            require(isinstance(declared, int) and not isinstance(declared, bool) and 1 <= declared < version,
                    f"migration {version}: supported_from {declared!r} must be an integer with 1 <= supported_from "
                    f"< {version}")
        if meta is not None:
            require(isinstance(meta["rebuilds"], list) and all(isinstance(n, str) and re.fullmatch(NAME, n)
                                                               for n in meta["rebuilds"]),
                    f"migration {version}: rebuilds must be table or index names")
            require(isinstance(meta["changes"], list) and all(isinstance(n, str) and re.fullmatch(rf"{NAME}(\.{NAME})?", n)
                                                              for n in meta["changes"]),
                    f"migration {version}: changes must be table or table.column names")
            measured = meta["measured"]
            require(measured is None or (isinstance(measured, dict) and set(measured) == set(MEASURED_KEYS)
                                         and all(isinstance(measured[k], t) and not isinstance(measured[k], bool)
                                                 for k, t in MEASURED_KEYS.items())
                                         and measured["seconds"] > 0 and min(measured["bytes"], measured["wal_bytes"]) >= 0),
                    f"migration {version}: measured needs {', '.join(MEASURED_KEYS)} on the pilot's volume")
            if version > MIGRATION_BASELINE:
                large = large_tables_written(up, existing)
                require(measured is not None or not large,
                        f"migration {version} writes to or rebuilds large tables ({', '.join(large)}) without a "
                        "'measured' declaration (upgrade plan 3.4)")
            entries.append({"version": version, **{k: meta[k] for k in ("rebuilds", "changes", "measured")}})
        existing |= {t.lower() for t in re.findall(r"CREATE\s+TABLE\s+(?:IF\s+NOT\s+EXISTS\s+)?(?:public\.)?(\w+)", up, re.I)}
        if version == newest:
            declared = (meta or {}).get("supported_from")
    supported_from = newest - 1 if declared is None else declared
    require(isinstance(supported_from, int) and not isinstance(supported_from, bool) and 1 <= supported_from < newest,
            f"supported_from {supported_from!r} must be an integer with 1 <= supported_from < {newest}")
    return {"supported_from": supported_from, "migration_metadata": entries}


def schema_from_source(root, migrations):
    """Expected goose version (newest migration) and the writer/reader minimums compiled into the services."""
    versions = [int(m[1]) for p in Path(migrations).glob("*.sql") if (m := re.match(r"(\d+)_", p.name))]
    require(versions, "no migrations")
    # the Rust writer's single declaration (services/indexer/rust/database/src/client.rs SCHEMA_VERSIONS)
    writer = re.findall(r"^pub const SCHEMA_VERSIONS: std::ops::RangeInclusive<i64> = (\d+)\.\.=(\d+);$",
                        (root / INDEXER / "database/src/client.rs").read_text(), re.M)
    ready = (root / "services/api/cmd/api/ready.go").read_text()
    reader = [re.search(rf"\b{name} = (\d+)", ready) for name in ("requiredSchemaVersion", "knownSchemaVersion")]
    require(len(writer) == 1 and all(reader),
            "schema range (indexer SCHEMA_VERSIONS, API required/knownSchemaVersion) not found in source")
    texts = {int(m[1]): p.read_text() for p in Path(migrations).glob("*.sql") if (m := re.match(r"(\d+)_", p.name))}
    return {"version": max(versions), "migrations": len(versions),
            "indexer_writer_min": int(writer[0][0]), "indexer_writer_max": int(writer[0][1]),
            "api_reader_min": int(reader[0][1]), "api_reader_max": int(reader[1][1]), "table": "goose_db_version",
            **migrations_metadata(texts)}


def profile_digest(genesis, inputs):
    material = {"genesis": genesis, "sources": {p: inputs[p] for p in PROFILE_SOURCES}}
    return hashlib.sha256(json.dumps(material, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def storage_from_source(root):
    """Cross-check the compiled report against its existing numeric owners, without executing a verifier's input.

    These are compatibility observations, not another configuration registry. If an owner stops using a literal
    constant, require an explicit update to this narrow check rather than silently guessing a supported range.
    """
    def constant(path, name):
        matches = re.findall(rf"\bpub const {name}: [^=;]+ = ([0-9_]+);", (root / path).read_text())
        require(len(matches) == 1, f"literal format owner not found: {path}::{name}")
        return int(matches[0].replace("_", ""))

    wallet, payload, keys, payment, node, _, derivation = FORMAT_SOURCES
    # The suite and material tags are closed match arms in the address contract.
    contract = (root / "crypto/addresses/src/payment_contract.rs").read_text()
    def tags(method):
        body = re.search(rf"pub const fn {method}\(self\) -> u8 \{{(.*?)\n    \}}", contract, re.S)
        require(body, f"payment contract method not found: {method}")
        return [int(x) for x in re.findall(r"=> (\d+),", body[1])]
    require(tags("suite_byte") == [1, 2] and tags("material_version") == [1], "unsupported payment contract tags")
    container = constant(wallet, "STORAGE_VERSION")
    payload_version = constant(payload, "STORAGE_VERSION")
    return {
        "wallet_formats": {
            "container_read_max": container, "container_write": container,
            "payload_read_max": payload_version, "payload_write": payload_version,
            "pq_payload_read_min": constant(payload, "FIRST_PAYMENT_KEYS_VERSION"),
            "payment_material_kind": constant(keys, "MATERIAL_ML_DSA_SEED"),
            "payment_material_version": 1, "payment_suites": [1, 2],
            "write_suite_by_profile": dict(WRITE_SUITES), "root_payment_suite": 1,
            "payment_seed_bytes": constant(payment, "PAYMENT_SEED_LEN"),
            "root_derivation_version": constant(derivation, "PQ_ROOT_DERIVATION_VERSION"),
            "root_slot_count": constant(derivation, "PQ_ROOT_SLOT_COUNT"),
        },
        "wallet_capacity": {
            "max_batch_keys": constant(keys, "MAX_BATCH_KEYS"),
            "max_inventory_keys": constant(keys, "MAX_INVENTORY_KEYS"),
            "max_payment_records": constant(keys, "MAX_OPERATIONS"),
        },
        "node_write_version": constant(node, "LATEST_DB_VERSION"),
    }


def capture_compiled_reports(bundle, profile=PILOT):
    """Run only the builder's newly built, normal executables. Offline `verify` never executes bundled code."""
    commands = {
        "node_profile": [str(bundle / "built-cli/kaspad"), NODE_FLAGS[profile], "--print-pq-profile"],
        "wallet_format": [str(bundle / "built-cli/kaspa-cli"), "--print-pq-wallet-format"],
    }
    reports = {}
    for key, command in commands.items():
        require(Path(command[0]).is_file(), f"missing build output for {Path(command[0]).name}")
        result = subprocess.run(command, check=True, capture_output=True, text=True, timeout=30)
        reports[key] = json.loads(result.stdout)
    return reports


def check_compiled_reports(reports, genesis, source_storage=None):
    node, wallet = reports["node_profile"], reports["wallet_format"]
    require(node.get("schema") == "qaspa.pq-effective-profile.v1"
            and wallet.get("schema") == "qaspa.pq-wallet-format.v2", "unsupported compiled report schema")
    identity = node["identity"]
    require((identity["profile_name"], identity["chain_id"], identity["genesis"]["hash"])
            == (genesis["profile"], genesis["chain_id"], genesis["genesis_hash"]),
            "compiled node profile differs from Genesis/Chain ID")
    require(identity["genesis"]["spendable_outputs"] == 0, "funded genesis is outside this bundle")
    name = genesis["profile"]
    require(name in NODE_FLAGS, "unsupported bundle profile")
    candidate = name == QUALIFICATION
    require(identity["admission_contract_version"] == (3 if candidate else 2)
            and identity["network_id"] == ("testnet-3" if candidate else "devnet")
            and identity["address_hrp"] == ("qaspa-qual3" if candidate else "qaspa-dev1")
            and identity["release_class"] == "local-qualification", "compiled node profile contract mismatch")
    auth, state, timing = node["authorization"], node["state_commitment"], node["timing_and_consensus"]
    require(type(auth["suite"]) is int and auth["suite"] == WRITE_SUITES[name]
            and auth["signature_script_bytes"] == (7226 if candidate else 3739)
            and timing["coinbase_maturity_daa_score"] == ("1000" if candidate else "10")
            and timing["skip_proof_of_work"] is False
            and state["scheme"] == ("quhash-v1" if candidate else "muhash3072-blake2b256")
            and state["serialized_version"] == (1 if candidate else None), "compiled payment or state contract mismatch")
    if candidate:
        require(identity["genesis"]["utxo_commitment"] == genesis["utxo_commitment"]
                and identity["p2p_network_name"] == genesis["network_name"]
                and genesis["selector"] == NODE_FLAGS[name] and node["node_storage"]["format"] == "quhash-v1",
                "qualification node storage or identity differs from anchor")
    require(node["build_features"] == {"devnet_prealloc": False, "heap": False,
                                        "semaphore_trace": False, "debug_assertions": False},
            "compiled executable has unsupported build features")
    formats, capacity = wallet["format"], wallet["capacity"]
    suites, writers = formats["payment_suites"], formats["write_suite_by_profile"]
    require(suites == [1, 2] and all(type(v) is int for v in suites)
            and writers == WRITE_SUITES and all(type(v) is int for v in writers.values())
            and formats["root_payment_suite"] == 1
            and all(type(v) is int for v in [*suites, *writers.values()]), "unsupported wallet payment suites")
    require(all(type(v) is int and v >= 0 for k, v in formats.items()
                if k not in {"payment_suites", "write_suite_by_profile"}), "invalid compiled wallet format number")
    require(all(type(v) is int and v > 0 for v in capacity.values()), "invalid compiled wallet capacity")
    require(formats["container_write"] <= formats["container_read_max"]
            and formats["pq_payload_read_min"] <= formats["payload_write"] <= formats["payload_read_max"],
            "compiled wallet reader cannot read its PQ writer")
    require(capacity["max_batch_keys"] <= capacity["max_inventory_keys"], "compiled wallet batch exceeds capacity")
    storage = node["node_storage"]
    require(type(storage["write_version"]) is int and storage["write_version"] >= 0
            and storage["data_directory_name"] == "qaspa-" + identity["profile_name"],
            "invalid compiled node storage contract")
    if source_storage is not None:
        require(formats == source_storage["wallet_formats"] and capacity == source_storage["wallet_capacity"]
                and storage["write_version"] == source_storage["node_write_version"],
                "compiled storage report differs from source owners")
    return formats, capacity, storage


def parse_toolchain(text):
    tools = {}
    for key, pattern in (("rustc", r"^rustc (\S+)"), ("rust_host", r"^host: (\S+)"), ("cargo", r"^cargo (\S+)"),
                         ("go", r"^go version go(\S+)"), ("node", r"^v(\d+\.\d+\.\d+)$"),
                         ("npm", r"^(\d+\.\d+\.\d+)$"), ("python", r"^Python (\S+)"),
                         ("indexer_rustc", r"^indexer: rustc (\S+)")):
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
            # the seal hashes content only; the runbook executes these files directly
            require(files[c["path"]].stat().st_mode & 0o100, f"{c['name']} is not executable: {c['path']}")


def check_inventory(manifest):
    """Every component the release defines, exactly: a bundle and manifest that both omit one are incomplete."""
    expected = {(n, p, k) for n, p, k, _, _ in COMPONENTS} | {(Path(p).name, p, "source") for p in SOURCE_COMPONENTS}
    listed = [(c["name"], c["path"], c["kind"]) for c in manifest["components"]]
    require(len(listed) == len(set(listed)) and set(listed) == expected,
            f"component inventory differs from the release definition: missing {sorted(expected - set(listed))}, "
            f"unexpected {sorted(set(listed) - expected)}")


def generate(repo, bundle, profile=PILOT):
    require(profile in NODE_FLAGS, "unsupported bundle profile")
    repo, bundle = Path(repo).resolve(), Path(bundle).resolve()
    commit, tree = source_identity(repo)
    (bundle / "source.txt").write_text(commit + "\n")
    (bundle / "source-tree.txt").write_text(tree + "\n")
    toolchain = parse_toolchain((bundle / "toolchain.txt").read_text())
    shutil.rmtree(bundle / "services/migrations", ignore_errors=True)
    shutil.copytree(repo / MIGRATIONS, bundle / "services/migrations")
    for path in SOURCE_COMPONENTS:
        shutil.rmtree(bundle / path, ignore_errors=True)
        archive = subprocess.run(["git", "-C", str(repo), "archive", "--format=tar", f"HEAD:{path}"],
                                 check=True, capture_output=True).stdout
        with tarfile.open(fileobj=io.BytesIO(archive)) as tar:
            tar.extractall(bundle / path, filter="data")
    for path in EXPLORER_RUNTIME:
        (bundle / path).parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(repo / path, bundle / path)
    tracked = list(LOCKFILES) + list(PROTOCOL.values()) + list(PROFILE_SOURCES) + list(FORMAT_SOURCES) + \
        [f"{MIGRATIONS}/{p.name}" for p in (repo / MIGRATIONS).glob("*.sql")] + \
        [p for p in EXPLORER_RUNTIME if p not in LOCKFILES]
    write_sums(bundle / "source-inputs.sha256", repo, tracked)
    inputs = read_sums(bundle / "source-inputs.sha256")
    genesis = genesis_from_source(repo, profile)
    (bundle / "genesis.json").write_text(json.dumps(genesis, indent=2, sort_keys=True) + "\n")
    reports = capture_compiled_reports(bundle, profile)
    formats, capacity, node_storage = check_compiled_reports(reports, genesis, storage_from_source(repo))
    require(node_storage["data_directory_name"] == data_dir_from_source(repo, genesis["profile"]),
            "compiled node data directory differs from source")
    for key, path in COMPILED_REPORTS.items():
        (bundle / path).write_text(json.dumps(reports[key], indent=2, sort_keys=True) + "\n")
    # The PQ wallet commands exist only when the commit contains the Wallet module (master after #37).
    wallet_pq = (repo / "cli/src/modules/pq.rs").is_file()
    limitations = [line.format(profile=profile) for line in LIMITATIONS] + [
        "kaspa-cli includes the PQ wallet (`pq` commands) from this commit" if wallet_pq else
        "kaspa-cli of this commit has no `pq` wallet module (Services-only commit); PQ payments need a Wallet build"]
    (bundle / "artifact-scope.txt").write_text("\n".join(limitations) + "\n")
    files = bundle_files(bundle)
    require_explorer_build(files)
    components = []
    for name, path, kind, command, _ in COMPONENTS:
        members = sorted(f for f in files if f == path or f.startswith(path + "/")) if kind == "tree" else [path]
        require(members and all(m in files for m in members), f"missing build output for {name}: {path}")
        components.append({"name": name, "path": path, "kind": kind, "build_command": command, "files": members})
    for c in components:
        if c["name"] == "explorer":
            c.update(build_env=dict(EXPLORER_ENV), runtime_inputs=list(EXPLORER_RUNTIME))
    for p in SOURCE_COMPONENTS:
        tree_id = git(repo, "rev-parse", f"HEAD:{p}")
        require(tree_hex(bundle / p) == tree_id, f"bundled {p} does not reproduce git tree {tree_id}")
        components.append({"name": Path(p).name, "path": p, "kind": "source", "git_tree": tree_id,
                           "files": sorted(f for f in files if f.startswith(p + "/")),
                           "dependency_inputs": [f for f in LOCKFILES if f.startswith(p + "/")]})
    manifest = {
        "schema": SCHEMA, "release_class": RELEASE_CLASS,
        "repository": "qaspa-org/qaspa", "source": {"commit": commit, "tree": tree},
        "toolchain": toolchain,
        "build": {"target": TARGET, "cargo_profile": "release", "features": [], "cargo_flags": ["--locked"],
                  "source_date_epoch": int(source_date_epoch(repo))},
        "lockfiles": {p: inputs[p] for p in LOCKFILES},
        "protocol": {k: {"path": p, "sha256": inputs[p]} for k, p in PROTOCOL.items()},
        "profile": {"name": genesis["profile"], "chain_id": genesis["chain_id"], "genesis_hash": genesis["genesis_hash"],
                    "admission_contract": reports["node_profile"]["identity"]["admission_contract_version"],
                    "node_flag": NODE_FLAGS[profile],
                    "network": "kaspa-" + reports["node_profile"]["identity"]["network_id"],
                    "payment_suite": WRITE_SUITES[profile], "data_dir": node_storage["data_directory_name"],
                    "digest": profile_digest(genesis, inputs)},
        "db_schema": schema_from_source(repo, repo / MIGRATIONS),
        "compiled_contracts": {key: {"path": path, "sha256": sha256(bundle / path)}
                               for key, path in COMPILED_REPORTS.items()},
        "wallet_formats": formats, "wallet_capacity": capacity, "node_storage": node_storage,
        "platform": PLATFORM,
        "components": components,
        "config_inputs": [{"name": n.format(selector=NODE_FLAGS[profile]), "components": c, "secret": s} for n, c, s in CONFIG_INPUTS],
        "wallet_pq": wallet_pq,
        "limitations": limitations,
    }
    check_inventory(manifest)
    (bundle / MANIFEST).write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n")
    files = bundle_files(bundle)
    check_platform(manifest, files)
    write_sums(bundle / SEAL, bundle, [f for f in files if f != SEAL])
    return manifest


def require_explorer_build(files):
    """The package files alone are not a runnable Explorer: the server entry point and client assets are required."""
    entry, client = EXPLORER_BUILD
    require(entry in files and files[entry].stat().st_size > 0,
            "missing Explorer build: missing Explorer server build entry point")
    require(any(f.startswith(client) and f.endswith(".js") and files[f].stat().st_size > 0 for f in files),
            "missing Explorer build: missing Explorer client JavaScript build output")
    # Vite inlines VITE_* as string literals; assets built without them use other endpoints (app/config.ts)
    assets = [files[f].read_bytes() for f in files if f.startswith(client)]
    for name, url in EXPLORER_ENV.items():
        require(any(f'"{url}"'.encode() in a for a in assets),
                f"Explorer build does not target {name}={url}: rebuild it with the build command's environment")


def verify(bundle, repo=None, expect_commit=None, expect_profile=None):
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
    name = profile["name"]
    require(name in NODE_FLAGS and profile["node_flag"] == NODE_FLAGS[name]
            and (expect_profile is None or name == expect_profile), "unsupported or mismatched profile selector")
    require(profile["payment_suite"] == WRITE_SUITES[name] and profile["network"] ==
            ("kaspa-testnet-3" if name == QUALIFICATION else "kaspa-devnet"), "manifest profile contract mismatch")
    require(profile_digest(genesis, inputs) == profile["digest"], "profile digest mismatch")
    require(set(manifest["compiled_contracts"]) == set(COMPILED_REPORTS), "compiled contract set differs")
    reports = {}
    for key, path in COMPILED_REPORTS.items():
        require(manifest["compiled_contracts"][key] == {"path": path, "sha256": sha256(files[path])},
                f"compiled report binding differs: {key}")
        reports[key] = json.loads(files[path].read_text())
    formats, capacity, node_storage = check_compiled_reports(reports, genesis)
    require(formats == manifest["wallet_formats"] and capacity == manifest["wallet_capacity"]
            and node_storage == manifest["node_storage"], "compiled storage differs from manifest")
    require(profile["data_dir"] == node_storage["data_directory_name"], "profile data directory differs from executable")
    require(profile.get("admission_contract") == reports["node_profile"]["identity"]["admission_contract_version"],
            "profile admission contract differs from executable")
    require(all(p in inputs for p in FORMAT_SOURCES), "format source owners incomplete")
    schema = manifest["db_schema"]
    bundled = {f: f"{MIGRATIONS}/{Path(f).name}" for f in files if f.startswith("services/migrations/")}
    require(bundled == {f"services/migrations/{Path(p).name}": p for p in inputs if p.startswith(MIGRATIONS + "/")}
            and all(sha256(files[f]) == inputs[p] for f, p in bundled.items()), "bundled migrations differ from source")
    versions = [int(re.match(r"(\d+)_", Path(f).name)[1]) for f in bundled]
    require(versions and max(versions) == schema["version"], "bundled migrations disagree with schema version")
    texts = {int(re.match(r"(\d+)_", Path(f).name)[1]): files[f].read_text() for f in bundled}
    require({k: schema.get(k) for k in ("supported_from", "migration_metadata")} == migrations_metadata(texts),
            "db_schema supported_from or migration metadata disagrees with the bundled migrations")
    require(len(versions) == len(set(versions)) == schema["migrations"], "bundled migration count disagrees with schema")
    for side in ("indexer_writer", "api_reader"):
        require(schema[f"{side}_min"] <= schema["version"] <= schema[f"{side}_max"],
                f"incompatible PostgreSQL schema {schema['version']} for {side} "
                f"[{schema[f'{side}_min']}, {schema[f'{side}_max']}]")
    for path in EXPLORER_RUNTIME:
        require(path in files and inputs.get(path) == sha256(files[path]), f"explorer runtime input differs: {path}")
    require_explorer_build(files)
    check_inventory(manifest)
    listed = set()
    for c in manifest["components"]:
        require(c["files"] and all(f in files for f in c["files"]), f"component {c['name']} incomplete")
        if c["kind"] == "elf":
            require(c["files"] == [c["path"]], f"binary component {c['name']} file set differs")
        if c["kind"] in ("source", "tree"):
            require(set(c["files"]) == {f for f in files if f.startswith(c["path"] + "/")},
                    f"{c['kind']} component {c['name']} file set differs")
        if c["kind"] == "source":
            require(tree_hex(bundle / c["path"]) == c["git_tree"], f"{c['name']} source does not match its git tree")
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
        require(genesis_from_source(repo, name) == genesis, "Genesis/Chain ID differs from the canonical source")
        check_compiled_reports(reports, genesis, storage_from_source(repo))
        require(profile["data_dir"] == data_dir_from_source(repo, genesis["profile"]),
                "node data directory differs from source")
        require(schema_from_source(repo, repo / MIGRATIONS) == schema, "PostgreSQL schema differs from source")
        require(set(bundled.values()) == {p.relative_to(repo).as_posix() for p in (repo / MIGRATIONS).glob("*.sql")},
                "bundled migration filenames differ from source")
        for c in manifest["components"]:
            if c["kind"] == "source":
                require(git(repo, "rev-parse", f"HEAD:{c['path']}") == c["git_tree"], f"{c['name']} tree mismatch")
        require(git(repo, "status", "--porcelain") == "", "source checkout is not clean")
    return manifest


# Manifest fields that identify what was built; an independent rebuild must reproduce them exactly.
IDENTITY_FIELDS = ("schema", "release_class", "repository", "source", "build", "lockfiles", "protocol", "profile",
                   "db_schema", "compiled_contracts", "wallet_formats", "wallet_capacity", "node_storage",
                   "platform", "components", "config_inputs", "wallet_pq", "limitations")


def compare(bundle, other, explained=()):
    """Compare two independent builds of one commit from their manifests and closed SHA-256 sets.

    `other` needs only release-manifest.json, toolchain.txt and artifact-inputs.sha256. Identity fields must be equal;
    a differing file must match an explained GLOB=REASON, otherwise the rebuild is rejected. Returns the report lines.
    """
    a, b = (json.loads((Path(d) / MANIFEST).read_text()) for d in (bundle, other))
    report = []
    differing_fields = [k for k in IDENTITY_FIELDS if a.get(k) != b.get(k)]
    require(not differing_fields, f"rebuild identity differs: {differing_fields}")
    if a["toolchain"] != b["toolchain"]:
        report.append(f"toolchain differs: {a['toolchain']} vs {b['toolchain']}")
    sa, sb = read_sums(Path(bundle) / SEAL), read_sums(Path(other) / SEAL)
    require(set(sa) == set(sb), f"rebuild file sets differ: {sorted(set(sa) ^ set(sb))}")
    rules = [r.split("=", 1) for r in explained]
    differing = sorted(f for f in sa if sa[f] != sb[f])
    unexplained = []
    for f in differing:
        reason = next((why for glob, why in rules if fnmatch.fnmatchcase(f, glob)), None)
        report.append(f"DIFFERENT {f}: {reason or 'UNEXPLAINED'}")
        if reason is None:
            unexplained.append(f)
    report.append(f"REBUILD_COMPARE identical {len(sa) - len(differing)}/{len(sa)} files; "
                  f"{len(differing)} differ ({len(unexplained)} unexplained)")
    require(not unexplained, f"unexplained rebuild differences: {unexplained}")
    return report


def source_date_epoch(repo):
    return git(repo, "log", "-1", "--format=%ct", "HEAD")


def build(repo, bundle, profile=PILOT):
    """Run the existing locked build commands from a clean checkout and stage their outputs."""
    require(profile in NODE_FLAGS, "unsupported bundle profile")
    repo, bundle = Path(repo).resolve(), Path(bundle).resolve()
    source_identity(repo)
    pin = re.search(r"dtolnay/rust-toolchain@(\S+)", (repo / ".github/workflows/services-live-chain.yml").read_text())
    rustc = subprocess.run(["rustc", "--version", "--verbose"], check=True, capture_output=True, text=True).stdout
    require(pin and f"release: {pin[1]}" in rustc, f"rustc is not the workflow pin {pin and pin[1]}")
    # the indexer workspace builds with its own pinned toolchain (rustup applies its rust-toolchain.toml there)
    channel = re.search(r'^channel = "(\S+)"', (repo / INDEXER / "rust-toolchain.toml").read_text(), re.M)
    indexer_rustc = subprocess.run(["rustc", "--version"], cwd=repo / INDEXER, check=True, capture_output=True,
                                   text=True).stdout
    require(channel and indexer_rustc.startswith(f"rustc {channel[1]} "),
            f"indexer rustc is not its pin {channel and channel[1]}: {indexer_rustc.strip()}")
    require(not bundle.exists() or not any(bundle.iterdir()), "bundle directory must be empty")
    bundle.mkdir(parents=True, exist_ok=True)
    versions = [rustc] + [subprocess.run(c, check=True, capture_output=True, text=True).stdout
                          for c in (["cargo", "--version"], ["go", "version"], ["node", "--version"],
                                    ["npm", "--version"], [sys.executable, "--version"])]
    # SOURCE_DATE_EPOCH = commit time: GCC then expands __DATE__/__TIME__ (mimalloc's options.c, compiled by
    # libmimalloc-sys for kaspa-alloc, which only kaspad and stratum-bridge link) to a source-derived value.
    env = {**os.environ, "SOURCE_DATE_EPOCH": source_date_epoch(repo)}
    run = lambda cmd, cwd=repo, extra=None: subprocess.run(  # noqa: E731
        cmd, cwd=cwd, check=True, shell=isinstance(cmd, str), env={**env, **(extra or {})})
    run(CARGO)
    run(["cargo", "build", "--release", "--locked", "-p", "simply-kaspa-indexer"], repo / INDEXER)
    run(["make", "-C", "services/api", "build"])
    run("npm ci && npm run build", repo / "services/explorer", EXPLORER_ENV)
    target = Path(json.loads(subprocess.run(["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"],
                                            cwd=repo, check=True, capture_output=True).stdout)["target_directory"])
    indexer_target = Path(json.loads(subprocess.run(["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"],
                                                    cwd=repo / INDEXER, check=True, capture_output=True).stdout)["target_directory"])
    for name, path, kind, _, output in COMPONENTS:
        source = target / output if output.startswith("release/") else repo / output
        if output.startswith(INDEXER + "/target/"):  # the nested workspace's own target directory
            source = indexer_target / Path(output).relative_to(INDEXER + "/target")
        if kind == "elf":
            (bundle / path).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(source, bundle / path)
        elif name == "explorer":
            shutil.copytree(source, bundle / path / "build")
    (bundle / "toolchain.txt").write_text("".join(versions) + f"indexer: {indexer_rustc}")
    return generate(repo, bundle, profile)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("command", choices=("build", "generate", "verify", "compare"))
    parser.add_argument("--bundle", type=Path, required=True)
    parser.add_argument("--repo", type=Path)
    parser.add_argument("--expect-commit")
    parser.add_argument("--profile", choices=tuple(NODE_FLAGS), help="build/generate selection or expected verify/compare profile")
    parser.add_argument("--other", type=Path, help="compare: the independent rebuild")
    parser.add_argument("--explained", action="append", default=[], help="compare: GLOB=REASON for a known difference")
    args = parser.parse_args()
    try:
        if args.command == "compare":
            require(args.other, "--other is required")
            if args.profile:
                verify(args.bundle, expect_profile=args.profile)
                verify(args.other, expect_profile=args.profile)
            print("\n".join(compare(args.bundle, args.other, args.explained)))
        elif args.command == "verify":
            m = verify(args.bundle, args.repo, args.expect_commit, args.profile)
            scope = "source recomputed" if args.repo else "source NOT recomputed (no --repo)"
            print(f"RELEASE_BUNDLE=VERIFIED {m['source']['commit']} profile {m['profile']['name']} "
                  f"digest {m['profile']['digest']}; {scope}")
        else:
            require(args.repo, "--repo is required")
            m = (build if args.command == "build" else generate)(args.repo, args.bundle, args.profile or PILOT)
            print(f"RELEASE_BUNDLE=GENERATED {m['source']['commit']} ({len(m['components'])} components)")
    except (Rejected, OSError, KeyError, TypeError, ValueError, subprocess.CalledProcessError, subprocess.TimeoutExpired) as exc:
        parser.exit(1, f"RELEASE_BUNDLE=REJECTED {exc}\n")


if __name__ == "__main__":
    main()

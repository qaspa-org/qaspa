"""G9.2 verifier regressions on real files: a git checkout copied from this repository and a staged bundle.

Run: python3 -B -m unittest discover -s services/release-bundle -p 'test_*.py' -v
"""
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import release

ROOT = Path(__file__).resolve().parents[2]
SOURCES = sorted(set(release.LOCKFILES) | set(release.PROTOCOL.values()) | set(release.PROFILE_SOURCES)
                 | set(release.FORMAT_SOURCES)
                 | {"crypto/muhash/src/lib.rs", "services/indexer/dbsession.py", "services/api/cmd/api/ready.go",
                    "services/indexer/rust/database/src/client.rs",
                    "services/indexer/tests/live_check.py", "services/socket/main.py", "services/explorer/package.json"}
                 | {p.relative_to(ROOT).as_posix() for p in (ROOT / "services/release-bundle").iterdir()
                    if p.is_file() and p.suffix in (".py", ".md", ".example")}
                 | {p.relative_to(ROOT).as_posix() for p in (ROOT / release.MIGRATIONS).glob("*.sql")})
TOOLCHAIN = """rustc 1.93.0 (254b59607 2026-01-19)
binary: rustc
host: x86_64-unknown-linux-gnu
release: 1.93.0
cargo 1.93.0 (083ac5135 2025-12-15)
go version go1.24.4 linux/amd64
v22.12.0
10.9.0
Python 3.11.9
indexer: rustc 1.96.0 (ac68faa20 2026-05-25)
"""


def elf(machine=0x3E, payload=b""):
    """Smallest header the verifier inspects: ELF64, little-endian, given e_machine."""
    return b"\x7fELF\x02\x01\x01" + bytes(11) + machine.to_bytes(2, "little") + bytes(44) + payload


def git(repo, *args):
    return subprocess.run(["git", "-C", str(repo), "-c", "user.name=t", "-c", "user.email=t@t", "-c",
                           "commit.gpgsign=false", *args], check=True, capture_output=True, text=True).stdout.strip()


# what Vite inlines from release.EXPLORER_ENV into the client assets (the build command's endpoints)
EXPLORER_CLIENT = b'<script>const c={api:{baseUrl:"http://127.0.0.1:8080",socketUrl:"http://127.0.0.1:8081"}}</script>'


class Fixture(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp(prefix="g9-release-"))
        self.addCleanup(shutil.rmtree, self.tmp)
        self.repo, self.bundle = self.tmp / "repo", self.tmp / "bundle"
        for path in SOURCES:
            (self.repo / path).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(ROOT / path, self.repo / path)
        git(self.repo, "init", "-q")
        git(self.repo, "add", "-A")
        git(self.repo, "commit", "-q", "-m", "fixture")
        for name, path, kind, _, _ in release.COMPONENTS:
            if kind == "elf":
                self.put(path, elf(payload=name.encode()))
                (self.bundle / path).chmod(0o755)
        self.put("services/explorer/build/client/index.html", EXPLORER_CLIENT)
        self.put("services/explorer/build/client/assets/entry.js", b"export {};")
        self.put("services/explorer/build/server/index.js", b"export {};")
        self.put("toolchain.txt", TOOLCHAIN.encode())
        # File/manifest contract tests use explicit synthetic reports with fake ELF headers. Native report
        # execution is qualified by Wallet Stage B and the installed release jobs, never by these fixtures.
        genesis, storage = release.genesis_from_source(self.repo), release.storage_from_source(self.repo)
        self.compiled_reports = {
            "node_profile": {
                "schema": "qaspa.pq-effective-profile.v1", "scope": "synthetic verifier fixture",
                "authorization": {"suite": 1, "signature_script_bytes": 3739},
                "state_commitment": {"scheme": "muhash3072-blake2b256", "serialized_version": None},
                "timing_and_consensus": {"coinbase_maturity_daa_score": "10", "skip_proof_of_work": False},
                "identity": {"network_id": "devnet", "address_hrp": "qaspa-dev1", "release_class": "local-qualification",
                             "profile_name": genesis["profile"], "chain_id": genesis["chain_id"], "admission_contract_version": 2,
                             "genesis": {"hash": genesis["genesis_hash"], "spendable_outputs": 0}},
                "build_features": {"devnet_prealloc": False, "heap": False,
                                   "semaphore_trace": False, "debug_assertions": False},
                "node_storage": {"write_version": storage["node_write_version"],
                                 "data_directory_name": "qaspa-" + genesis["profile"],
                                 "policy": "synthetic fixture, no native migration exercised"},
            },
            "wallet_format": {"schema": "qaspa.pq-wallet-format.v2", "scope": "synthetic verifier fixture",
                              "format": storage["wallet_formats"], "capacity": storage["wallet_capacity"]},
        }
        capture = patch.object(release, "capture_compiled_reports", return_value=self.compiled_reports)
        capture.start()
        self.addCleanup(capture.stop)
        self.manifest = release.generate(self.repo, self.bundle)

    def put(self, name, data):
        (self.bundle / name).parent.mkdir(parents=True, exist_ok=True)
        (self.bundle / name).write_bytes(data)
        if data.startswith(b"\x7fELF"):  # staged build outputs are executable, as `cargo build` leaves them
            (self.bundle / name).chmod(0o755)

    def reseal(self):
        """Recompute the closed SHA-256 set, as a careless or hostile packager would; semantic checks must still fail."""
        files = release.bundle_files(self.bundle)
        release.write_sums(self.bundle / release.SEAL, self.bundle, [f for f in files if f != release.SEAL])

    def edit_manifest(self, change):
        manifest = json.loads((self.bundle / release.MANIFEST).read_text())
        change(manifest)
        (self.bundle / release.MANIFEST).write_text(json.dumps(manifest, indent=2, sort_keys=True))
        self.reseal()

    def edit_report(self, key, change):
        path = self.bundle / release.COMPILED_REPORTS[key]
        report = json.loads(path.read_text())
        change(report)
        path.write_text(json.dumps(report, indent=2, sort_keys=True))
        self.edit_manifest(lambda m: m["compiled_contracts"][key].update(sha256=release.sha256(path)))

    def rejects(self, message, **kwargs):
        with self.assertRaises(release.Rejected) as caught:
            release.verify(self.bundle, **kwargs)
        self.assertIn(message, str(caught.exception))


class DataDirTest(unittest.TestCase):
    """The node data directory is read from either source form of Args::data_network_name, never guessed."""

    def tree(self, args_rs):
        root = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, root)
        (root / "kaspad/src").mkdir(parents=True)
        (root / "kaspad/src/args.rs").write_text(args_rs)
        return root

    def test_single_profile_literal(self):
        root = self.tree('fn data_network_name(&self) -> String {\n'
                         '    if self.pq_devnet { "qaspa-pq-devnet-1".into() } else { self.network().to_prefixed() }\n}\n')
        self.assertEqual(release.data_dir_from_source(root, "pq-devnet-1"), "qaspa-pq-devnet-1")

    def test_profile_derived_name_names_the_same_directory(self):
        root = self.tree('fn data_network_name(&self) -> String {\n    self.pq_profile().map(|profile| '
                         'format!("qaspa-{}", profile.name())).unwrap_or_else(|| self.network().to_prefixed())\n}\n')
        self.assertEqual(release.data_dir_from_source(root, "pq-devnet-1"), "qaspa-pq-devnet-1")
        self.assertEqual(release.data_dir_from_source(root, "pq-testnet-2"), "qaspa-pq-testnet-2")

    def test_an_unknown_form_is_refused(self):
        root = self.tree('fn data_network_name(&self) -> String { self.network().to_prefixed() }\n')
        with self.assertRaises(release.Rejected):
            release.data_dir_from_source(root, "pq-devnet-1")


class GenerateTest(Fixture):
    def test_manifest_reads_canonical_sources(self):
        m = self.manifest
        genesis = json.loads(subprocess.check_output(["python3", "-B", ROOT / "testing/fixtures/pq_genesis_reference.py"]))
        self.assertEqual((m["profile"]["chain_id"], m["profile"]["genesis_hash"], m["profile"]["name"]),
                         (genesis["chain_id"], genesis["genesis_hash"], genesis["profile"]))
        self.assertEqual(m["source"], {"commit": git(self.repo, "rev-parse", "HEAD"),
                                       "tree": git(self.repo, "rev-parse", "HEAD^{tree}")})
        self.assertEqual(m["profile"]["data_dir"], "qaspa-pq-devnet-1")
        self.assertEqual(m["db_schema"]["version"], len(list((ROOT / release.MIGRATIONS).glob("*.sql"))))
        self.assertEqual(m["lockfiles"]["Cargo.lock"], release.sha256(ROOT / "Cargo.lock"))
        self.assertEqual(m["protocol"]["corpus"]["sha256"], release.sha256(ROOT / "testing/fixtures/pq_payment_v1.json"))
        self.assertEqual(m["toolchain"]["rustc"], "1.93.0")
        self.assertFalse(any(c["secret"] and "=" in c["name"] for c in m["config_inputs"]))
        tree = {c["name"]: c for c in m["components"]}
        self.assertEqual(tree["indexer"]["git_tree"], git(self.repo, "rev-parse", "HEAD:services/indexer"))
        self.assertIn("services/explorer/build/server/index.js", tree["explorer"]["files"])
        self.assertEqual(m["wallet_formats"], release.storage_from_source(self.repo)["wallet_formats"])
        self.assertEqual(m["wallet_capacity"], release.storage_from_source(self.repo)["wallet_capacity"])
        self.assertEqual(m["node_storage"]["write_version"], release.storage_from_source(self.repo)["node_write_version"])

    def test_qualification_requires_its_own_reports_and_selector(self):
        name = "pq-testnet-3"
        with self.assertRaisesRegex(release.Rejected, "compiled node profile differs"):
            release.generate(self.repo, self.bundle, name)
        node = self.compiled_reports["node_profile"]
        anchor = release.genesis_from_source(self.repo, name)
        node["identity"].update(profile_name=name, chain_id=anchor["chain_id"], admission_contract_version=3,
                                network_id="testnet-3", address_hrp="qaspa-qual3", p2p_network_name=anchor["network_name"])
        node["identity"]["genesis"].update(hash=anchor["genesis_hash"], utxo_commitment=anchor["utxo_commitment"])
        node["node_storage"].update(data_directory_name="qaspa-pq-testnet-3", format="quhash-v1")
        node["state_commitment"].update(scheme="quhash-v1", serialized_version=1)
        node["authorization"].update(suite=2, signature_script_bytes=7226)
        node["timing_and_consensus"].update(coinbase_maturity_daa_score="1000")
        release.generate(self.repo, self.bundle, name)
        profile = release.verify(self.bundle, self.repo, expect_profile=name)["profile"]
        self.assertEqual((profile["node_flag"], profile["network"], profile["payment_suite"]),
                         ("--pq-testnet-3", "kaspa-testnet-3", 2))
        with self.assertRaisesRegex(release.Rejected, "selector"):
            release.verify(self.bundle, expect_profile="pq-devnet-1")
        self.compiled_reports["wallet_format"]["format"]["write_suite_by_profile"][name] = 1
        with self.assertRaisesRegex(release.Rejected, "unsupported wallet payment suites"):
            release.generate(self.repo, self.bundle, name)

    def test_dirty_checkout_is_refused(self):
        (self.repo / "Cargo.lock").write_text("changed\n")
        with self.assertRaisesRegex(release.Rejected, "not clean"):
            release.generate(self.repo, self.bundle)

    def test_explorer_package_files_without_the_build_are_refused(self):
        for missing in ("services/explorer/build/server/index.js", "services/explorer/build/client/assets/entry.js"):
            with self.subTest(missing=missing):
                (self.bundle / missing).unlink()
                with self.assertRaisesRegex(release.Rejected, "missing Explorer build"):
                    release.generate(self.repo, self.bundle)
                self.put(missing, b"restored")

    def test_explorer_built_for_other_endpoints_is_refused(self):
        """Staged assets built without the release's VITE_* values fall back to other endpoints (app/config.ts)."""
        for client, missing in ((b'{baseUrl:"https://api.qaspa.org",socketUrl:"https://api.qaspa.org"}', "8080"),
                                (b'{baseUrl:"http://127.0.0.1:8080",socketUrl:"https://api.qaspa.org"}', "8081"),
                                (b'{baseUrl:"http://127.0.0.1:38080",socketUrl:"http://127.0.0.1:8081"}', "8080")):
            with self.subTest(client=client):
                self.put("services/explorer/build/client/index.html", client)
                with self.assertRaisesRegex(release.Rejected, f"Explorer build does not target .*:{missing}"):
                    release.generate(self.repo, self.bundle)

    def test_missing_build_output_is_refused(self):
        (self.bundle / "built-cli/kaspa-cli").unlink()
        with self.assertRaisesRegex(release.Rejected, "missing build output for kaspa-cli"):
            release.generate(self.repo, self.bundle)


    def test_missing_explorer_build_with_runtime_inputs_is_refused(self):
        shutil.rmtree(self.bundle / "services/explorer/build")
        for path in release.EXPLORER_RUNTIME:
            self.assertTrue((self.bundle / path).is_file())
        with self.assertRaisesRegex(release.Rejected, "missing Explorer server build entry point"):
            release.generate(self.repo, self.bundle)


class VerifyTest(Fixture):
    def test_exact_bundle_is_accepted(self):
        self.assertEqual(release.verify(self.bundle)["source"]["commit"], self.manifest["source"]["commit"])
        release.verify(self.bundle, repo=self.repo, expect_commit=self.manifest["source"]["commit"])
        result = subprocess.run(["python3", "-B", Path(release.__file__), "verify", "--bundle", self.bundle,
                                 "--repo", self.repo], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("RELEASE_BUNDLE=VERIFIED", result.stdout)

    def test_modified_binary(self):
        self.put("built-cli/kaspad", elf(payload=b"patched"))
        self.rejects("SHA-256 mismatch: built-cli/kaspad")

    def test_missing_artifact(self):
        (self.bundle / "built-cli/stratum-bridge").unlink()
        self.rejects("missing artifact(s): ['built-cli/stratum-bridge']")

    def test_extra_unlisted_artifact(self):
        self.put("built-cli/extra-tool", elf())
        self.rejects("unlisted artifact(s): ['built-cli/extra-tool']")
        self.reseal()  # listed but owned by no component: the closed set is still violated
        self.rejects("not owned by any component")

    def test_required_binary_without_execute_permission(self):
        binary = self.bundle / "services/bin/api"
        before = release.sha256(binary)
        binary.chmod(0o644)
        self.assertEqual(release.sha256(binary), before)
        self.rejects("is not executable")

    def test_consistently_omitted_required_component(self):
        component = "services/indexer"
        shutil.rmtree(self.bundle / component)
        self.edit_manifest(lambda m: m.update(components=[c for c in m["components"] if c["path"] != component]))
        self.rejects("component inventory differs")

    def test_consistently_omitted_explorer_build(self):
        prefix = "services/explorer/build/"
        shutil.rmtree(self.bundle / prefix)

        def omit_build(manifest):
            component = next(c for c in manifest["components"] if c["name"] == "explorer")
            component["files"] = [name for name in component["files"] if not name.startswith(prefix)]

        self.edit_manifest(omit_build)
        for path in release.EXPLORER_RUNTIME:
            self.assertTrue((self.bundle / path).is_file())
        self.rejects("missing Explorer server build entry point")
        self.rejects("missing Explorer server build entry point", repo=self.repo)

    def test_consistently_omitted_explorer_client_js(self):
        entry = "services/explorer/build/client/assets/entry.js"
        (self.bundle / entry).unlink()
        self.edit_manifest(lambda m: next(c for c in m["components"] if c["name"] == "explorer")["files"].remove(entry))
        self.rejects("missing Explorer client JavaScript build output")
        with self.assertRaisesRegex(release.Rejected, "missing Explorer client JavaScript build output"):
            release.generate(self.repo, self.bundle)

    def test_consistently_omitted_migration(self):
        name = "003_indexer_compat.sql"
        artifact = f"services/migrations/{name}"
        (self.bundle / artifact).unlink()
        sums = self.bundle / "source-inputs.sha256"
        sums.write_text("".join(line for line in sums.read_text().splitlines(keepends=True)
                                if not line.rstrip().endswith("/" + name)))
        self.edit_manifest(lambda m: next(c for c in m["components"] if c["name"] == "migrations")["files"].remove(artifact))
        self.rejects("bundled migration count disagrees with schema")
        self.rejects("bundled migration count disagrees with schema", repo=self.repo)

    def test_incorrect_sha256_entry(self):
        seal = self.bundle / release.SEAL
        lines = seal.read_text().splitlines()
        lines[0] = "0" * 64 + lines[0][64:]
        seal.write_text("\n".join(lines) + "\n")
        self.rejects("SHA-256 mismatch")

    def test_different_source_commit(self):
        self.rejects("is not the expected", expect_commit="f" * 40)
        (self.repo / "README.md").write_text("next\n")
        git(self.repo, "add", "README.md")
        git(self.repo, "commit", "-q", "-m", "next")
        self.rejects("source checkout is not the bundle commit", repo=self.repo)
        self.edit_manifest(lambda m: m["source"].update(commit="e" * 40))
        self.rejects("source.txt disagrees")

    def test_different_profile_digest(self):
        self.edit_manifest(lambda m: m["profile"].update(digest="a" * 64))
        self.rejects("profile digest mismatch")

    def test_wrong_genesis_or_chain_id(self):
        genesis = json.loads((self.bundle / "genesis.json").read_text())
        genesis["chain_id"] = "11" * 32
        (self.bundle / "genesis.json").write_text(json.dumps(genesis))
        self.reseal()
        self.rejects("Genesis/Chain ID disagrees with manifest")
        # A consistent forgery (manifest and digest recomputed) is caught against the canonical source.
        inputs = release.read_sums(self.bundle / "source-inputs.sha256")
        self.edit_manifest(lambda m: m["profile"].update(chain_id=genesis["chain_id"],
                                                         digest=release.profile_digest(genesis, inputs)))
        self.rejects("compiled node profile differs from Genesis/Chain ID")
        self.edit_report("node_profile", lambda r: r["identity"].update(chain_id=genesis["chain_id"]))
        release.verify(self.bundle)
        self.rejects("Genesis/Chain ID differs from the canonical source", repo=self.repo)

    def test_compiled_profile_and_manifest_must_agree(self):
        self.edit_report("node_profile", lambda r: r["identity"].update(profile_name="invalid-other-profile"))
        self.rejects("compiled node profile differs from Genesis/Chain ID")

    def test_normal_release_features_are_checked(self):
        self.edit_report("node_profile", lambda r: r["build_features"].update(devnet_prealloc=True))
        self.rejects("compiled executable has unsupported build features")

    def test_wallet_report_binding_and_numeric_owners(self):
        self.edit_report("wallet_format", lambda r: r["capacity"].update(max_inventory_keys=4096))
        self.rejects("compiled storage differs from manifest")
        self.edit_manifest(lambda m: m["wallet_capacity"].update(max_inventory_keys=4096))
        release.verify(self.bundle)  # Offline verification checks consistency, not source authenticity.
        self.rejects("compiled storage report differs from source owners", repo=self.repo)

    def test_wallet_reader_covers_writer_and_pq_range(self):
        self.edit_report("wallet_format", lambda r: r["format"].update(pq_payload_read_min=r["format"]["payload_write"] + 1))
        self.rejects("compiled wallet reader cannot read its PQ writer")

    def test_node_db_and_directory_reports_are_not_interchangeable(self):
        self.edit_report("node_profile", lambda r: r["node_storage"].update(data_directory_name="qaspa-invalid-other-profile"))
        self.rejects("invalid compiled node storage contract")

    def test_incompatible_postgresql_schema(self):
        self.edit_manifest(lambda m: m["db_schema"].update(version=m["db_schema"]["indexer_writer_min"] - 1))
        self.rejects("bundled migrations disagree")
        (self.bundle / "services/migrations/004_stealth_accepted_state.sql").unlink()
        self.edit_manifest(lambda m: next(c for c in m["components"] if c["name"] == "migrations")["files"].remove(
            "services/migrations/004_stealth_accepted_state.sql"))
        self.rejects("bundled migrations differ from source")

    def test_writer_minimum_above_schema(self):
        self.edit_manifest(lambda m: m["db_schema"].update(indexer_writer_min=m["db_schema"]["version"] + 1))
        self.rejects("incompatible PostgreSQL schema")

    def test_schema_range_is_recorded(self):
        schema = self.manifest["db_schema"]
        self.assertLessEqual(schema["api_reader_min"], schema["version"])
        self.assertEqual((schema["api_reader_max"], schema["indexer_writer_max"]), (schema["version"], schema["version"]))

    def test_schema_newer_than_the_api_reader_supports(self):
        # an API binary that knows only older migrations must not be bundled with a newer schema
        self.edit_manifest(lambda m: m["db_schema"].update(api_reader_max=m["db_schema"]["version"] - 1))
        self.rejects("for api_reader")
        self.edit_manifest(lambda m: m["db_schema"].update(api_reader_max=m["db_schema"]["version"],
                                                          indexer_writer_max=m["db_schema"]["version"] - 1))
        self.rejects("for indexer_writer")

    def test_supported_from_and_migration_metadata_are_derived_and_checked(self):
        """Upgrade plan 3.1 and 3.4: the manifest carries the supported predecessor and each migration's metadata,
        derived from the migration files; a manifest that disagrees with the bundled migrations is rejected."""
        schema = self.manifest["db_schema"]
        self.assertEqual(schema["supported_from"], schema["version"] - 1)
        self.assertIn({"version": 5, "rebuilds": ["idx_tx_outputs_address", "idx_tx_outputs_unspent"], "changes": [],
                       "measured": None}, schema["migration_metadata"])
        self.edit_manifest(lambda m: m["db_schema"].update(supported_from=1))
        self.rejects("supported_from or migration metadata disagrees")
        self.edit_manifest(lambda m: m["db_schema"].update(supported_from=m["db_schema"]["version"] - 1,
                                                          migration_metadata=[]))
        self.rejects("supported_from or migration metadata disagrees")

    def test_modified_lockfile(self):
        (self.repo / "services/api/go.sum").write_text("tampered\n")
        self.rejects("source input differs from bundle: services/api/go.sum", repo=self.repo)
        self.edit_manifest(lambda m: m["lockfiles"].update({"Cargo.lock": "b" * 64}))
        self.rejects("lockfile digest mismatch: Cargo.lock")

    def test_unsupported_platform(self):
        self.edit_manifest(lambda m: m["platform"].update(arch="aarch64"))
        self.rejects("unsupported platform")

    def test_binary_for_another_architecture(self):
        self.put("built-cli/kaspad", elf(machine=0xB7))  # aarch64
        self.reseal()
        self.rejects("kaspad is not an x86_64 binary")

    def test_binary_without_execute_permission(self):
        # same bytes, same SHA-256: only the mode differs, and the runbook executes kaspad directly
        (self.bundle / "built-cli/kaspad").chmod(0o644)
        self.rejects("kaspad is not executable: built-cli/kaspad")
        with self.assertRaisesRegex(release.Rejected, "kaspad is not executable"):
            release.generate(self.repo, self.bundle)

    def test_component_omitted_with_its_manifest_entry(self):
        # a packager that drops services/bin/api and its manifest entry still matches its own reseal
        (self.bundle / "services/bin/api").unlink()
        self.edit_manifest(lambda m: m["components"].remove(next(c for c in m["components"] if c["name"] == "api")))
        self.rejects("component inventory differs from the release definition: missing [('api', 'services/bin/api'")
        self.edit_manifest(lambda m: m["components"].append(
            {**next(c for c in m["components"] if c["name"] == "kaspad"), "name": "kaspad-copy"}))
        self.rejects("unexpected [('kaspad-copy'")

    def test_unsupported_feature(self):
        self.edit_manifest(lambda m: m["build"]["features"].append("devnet-prealloc"))
        self.rejects("unsupported feature(s) ['devnet-prealloc']")

    def test_source_tree_identity(self):
        tree = next(c for c in self.manifest["components"] if c["name"] == "indexer")
        self.assertEqual(release.tree_hex(self.bundle / "services/indexer"), tree["git_tree"])
        self.assertIn("services/release-bundle/release.py",
                      next(c for c in self.manifest["components"] if c["name"] == "release-bundle")["files"])
        # A consistently resealed edit still breaks the recorded git tree id, without a checkout.
        self.put("services/indexer/tests/live_check.py", b"print('patched')\n")
        self.reseal()
        self.rejects("indexer source does not match its git tree")

    def test_source_mode_change(self):
        path = self.bundle / "services/socket/main.py"
        path.chmod(path.stat().st_mode | 0o100)
        self.rejects("socket source does not match its git tree")

    def test_extra_source_file(self):
        self.put("services/socket/extra.py", b"")
        self.reseal()
        self.rejects("source component socket file set differs")

    def test_explorer_package_files_without_the_build(self):
        """A bundle whose Explorer component is only package.json and package-lock.json (consistently sealed)."""
        shutil.rmtree(self.bundle / "services/explorer/build")
        self.edit_manifest(lambda m: [c.update(files=[f for f in c["files"] if "/build/" not in f])
                                      for c in m["components"] if c["name"] == "explorer"])
        self.rejects("missing Explorer build")

    def test_explorer_built_for_other_endpoints(self):
        self.put("services/explorer/build/client/index.html", b'{baseUrl:"https://api.qaspa.org"}')
        self.reseal()
        self.rejects("Explorer build does not target")

    def test_explorer_runtime_lockfile(self):
        self.put("services/explorer/package-lock.json", b"{}")
        self.reseal()
        self.rejects("explorer runtime input differs: services/explorer/package-lock.json")

    def test_symlinked_artifact(self):
        (self.bundle / "built-cli/kaspad").unlink()
        (self.bundle / "built-cli/kaspad").symlink_to("kaspa-cli")
        self.rejects("not a regular file")

    def test_cli_reports_rejection(self):
        (self.bundle / "built-cli/miner-agent").unlink()
        result = subprocess.run(["python3", "-B", Path(release.__file__), "verify", "--bundle", self.bundle],
                                capture_output=True, text=True)
        self.assertEqual(result.returncode, 1)
        self.assertIn("RELEASE_BUNDLE=REJECTED missing artifact", result.stderr)


class CompareTest(Fixture):
    def other(self):
        other = self.tmp / "other"
        other.mkdir()
        for name in (release.MANIFEST, release.SEAL, "toolchain.txt"):
            shutil.copy2(self.bundle / name, other / name)
        return other

    def test_identical_rebuild(self):
        self.assertIn("identical", release.compare(self.bundle, self.other())[-1])

    def test_differing_binary_needs_an_explanation(self):
        other = self.other()
        sums = (other / release.SEAL).read_text().replace(release.sha256(self.bundle / "services/bin/api"), "c" * 64)
        (other / release.SEAL).write_text(sums)
        with self.assertRaisesRegex(release.Rejected, r"unexplained rebuild differences: \['services/bin/api'\]"):
            release.compare(self.bundle, other)
        report = release.compare(self.bundle, other, ["services/bin/api=Go build id"])
        self.assertIn("DIFFERENT services/bin/api: Go build id", report)

    def test_identity_difference_is_rejected(self):
        other = self.other()
        manifest = json.loads((other / release.MANIFEST).read_text())
        manifest["profile"]["digest"] = "d" * 64
        (other / release.MANIFEST).write_text(json.dumps(manifest))
        with self.assertRaisesRegex(release.Rejected, r"rebuild identity differs: \['profile'\]"):
            release.compare(self.bundle, other)


if __name__ == "__main__":
    unittest.main()


class MigrationMetadataTest(unittest.TestCase):
    """migrations_metadata over synthetic migration files: the header rules of upgrade plan 3.4."""
    BASE = {1: "-- +goose Up\nCREATE TABLE tx_outputs (id int);\nCREATE TABLE vars (k text);\n-- +goose Down\n",
            5: "-- +goose Up\nALTER TABLE tx_outputs ALTER COLUMN id TYPE bigint;\n-- +goose Down\n"}
    MEASURED = {"seconds": 13.6, "bytes": 1 << 30, "wal_bytes": 1 << 29, "locks": ["ACCESS EXCLUSIVE tx_outputs"],
                "volume": "pilot copy, 12 GB"}

    def meta(self, header=None, sql="SELECT 1;", extra=None):
        text = "-- +goose Up\n" + (f"-- qaspa-migration: {json.dumps(header)}\n" if header is not None else "") + sql
        return release.migrations_metadata({**self.BASE, 6: text + "\n-- +goose Down\n", **(extra or {})})

    def rejected(self, message, *args, **kwargs):
        with self.assertRaises(release.Rejected) as caught:
            self.meta(*args, **kwargs)
        self.assertIn(message, str(caught.exception))

    def test_real_migrations(self):
        texts = {int(p.name[:3]): p.read_text() for p in (ROOT / release.MIGRATIONS).glob("*.sql")}
        meta = release.migrations_metadata(texts)
        self.assertEqual(meta["supported_from"], max(texts) - 1)

    def test_a_new_migration_declares_its_metadata(self):
        self.assertEqual(self.meta({"rebuilds": [], "changes": [], "measured": None}),
                         {"supported_from": 5, "migration_metadata": [
                             {"version": 5, **release.LEGACY_MIGRATIONS[5]},
                             {"version": 6, "rebuilds": [], "changes": [], "measured": None}]})
        self.rejected("needs exactly one", None)
        self.rejected("metadata keys", {"rebuilds": [], "changes": []})
        self.rejected("metadata keys", {"rebuilds": [], "changes": [], "measured": None, "note": "x"})
        self.rejected("rebuilds must be", {"rebuilds": ["Bad Name"], "changes": [], "measured": None})
        self.rejected("changes must be", {"rebuilds": [], "changes": ["tx_outputs.id.x"], "measured": None})
        self.rejected("measured needs", {"rebuilds": [], "changes": [], "measured": {"seconds": 1}})
        self.rejected("is not JSON", None, sql="-- qaspa-migration: {nope\nSELECT 1;")

    def test_writing_a_large_table_needs_a_measurement(self):
        write = "UPDATE tx_outputs SET id = id; -- vars is small: UPDATE vars SET k = k;"
        self.rejected("large tables (tx_outputs) without a 'measured'",
                      {"rebuilds": [], "changes": ["tx_outputs.id"], "measured": None}, sql=write)
        self.assertEqual(self.meta({"rebuilds": [], "changes": ["tx_outputs.id"], "measured": self.MEASURED}, sql=write)
                         ["migration_metadata"][-1]["measured"], self.MEASURED)
        for sql in ("UPDATE vars SET k = k;", "CREATE TABLE fresh (i int);\nCREATE INDEX idx_fresh ON fresh (i);",
                    "-- ALTER TABLE tx_outputs is only mentioned in a comment\nSELECT 1;"):
            self.meta({"rebuilds": [], "changes": [], "measured": None}, sql=sql)
        for sql in ("CREATE INDEX CONCURRENTLY IF NOT EXISTS idx_o ON public.tx_outputs (id);",
                    "ALTER TABLE ONLY tx_outputs ADD COLUMN x int;", "INSERT INTO tx_outputs SELECT * FROM tx_outputs;"):
            self.rejected("without a 'measured'", {"rebuilds": [], "changes": [], "measured": None}, sql=sql)

    def test_supported_from(self):
        header = {"rebuilds": [], "changes": [], "measured": None}
        self.assertEqual(self.meta({**header, "supported_from": 4})["supported_from"], 4)
        for bad in (6, 0, "5", True):
            self.rejected("supported_from", {**header, "supported_from": bad})


    def test_a_released_supported_from_stays_when_a_newer_migration_follows(self):
        """006 declares supported_from and is released; 007 is added later with 006 byte for byte: the newest one's
        declaration (or its default) applies, and 006's stays valid."""
        header = {"rebuilds": [], "changes": [], "measured": None}
        m006 = f"-- +goose Up\n-- qaspa-migration: {json.dumps({**header, 'supported_from': 4})}\nSELECT 6;\n-- +goose Down\n"
        self.assertEqual(release.migrations_metadata({**self.BASE, 6: m006})["supported_from"], 4)
        m007 = f"-- +goose Up\n-- qaspa-migration: {json.dumps(header)}\nSELECT 7;\n-- +goose Down\n"
        texts = {**self.BASE, 6: m006, 7: m007}
        meta = release.migrations_metadata(texts)
        self.assertEqual(meta["supported_from"], 6)
        self.assertEqual([e["version"] for e in meta["migration_metadata"]], [5, 6, 7])
        self.assertEqual(texts[6], m006)
        m007 = f"-- +goose Up\n-- qaspa-migration: {json.dumps({**header, 'supported_from': 5})}\nSELECT 7;\n-- +goose Down\n"
        self.assertEqual(release.migrations_metadata({**self.BASE, 6: m006, 7: m007})["supported_from"], 5)
        bad = m006.replace('"supported_from": 4', '"supported_from": 6')   # an older declaration is still checked
        with self.assertRaises(release.Rejected) as caught:
            release.migrations_metadata({**self.BASE, 6: bad, 7: m007})
        self.assertIn("migration 6: supported_from 6", str(caught.exception))

    def test_frozen_migrations_carry_no_header(self):
        with self.assertRaises(release.Rejected) as caught:
            release.migrations_metadata({**self.BASE, 5: "-- qaspa-migration: {}\n" + self.BASE[5]})
        self.assertIn("frozen", str(caught.exception))

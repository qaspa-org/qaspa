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
                    "services/indexer/main.py", "services/socket/main.py", "services/explorer/package.json"}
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
"""


def elf(machine=0x3E, payload=b""):
    """Smallest header the verifier inspects: ELF64, little-endian, given e_machine."""
    return b"\x7fELF\x02\x01\x01" + bytes(11) + machine.to_bytes(2, "little") + bytes(44) + payload


def git(repo, *args):
    return subprocess.run(["git", "-C", str(repo), "-c", "user.name=t", "-c", "user.email=t@t", "-c",
                           "commit.gpgsign=false", *args], check=True, capture_output=True, text=True).stdout.strip()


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
        self.put("services/explorer/build/client/index.html", b"<html></html>")
        self.put("services/explorer/build/client/assets/entry.js", b"export {};")
        self.put("services/explorer/build/server/index.js", b"export {};")
        self.put("toolchain.txt", TOOLCHAIN.encode())
        # File/manifest contract tests use explicit synthetic reports with fake ELF headers. Native report
        # execution is qualified by Wallet Stage B and the installed release jobs, never by these fixtures.
        genesis, storage = release.genesis_from_source(self.repo), release.storage_from_source(self.repo)
        self.compiled_reports = {
            "node_profile": {
                "schema": "qaspa.pq-effective-profile.v1", "scope": "synthetic verifier fixture",
                "identity": {"profile_name": genesis["profile"], "chain_id": genesis["chain_id"],
                             "genesis": {"hash": genesis["genesis_hash"], "spendable_outputs": 0}},
                "build_features": {"devnet_prealloc": False, "heap": False,
                                   "semaphore_trace": False, "debug_assertions": False},
                "node_storage": {"write_version": storage["node_write_version"],
                                 "data_directory_name": "qaspa-" + genesis["profile"],
                                 "policy": "synthetic fixture, no native migration exercised"},
            },
            "wallet_format": {"schema": "qaspa.pq-wallet-format.v1", "scope": "synthetic verifier fixture",
                              "format": storage["wallet_formats"], "capacity": storage["wallet_capacity"]},
        }
        capture = patch.object(release, "capture_compiled_reports", return_value=self.compiled_reports)
        capture.start()
        self.addCleanup(capture.stop)
        self.manifest = release.generate(self.repo, self.bundle)

    def put(self, name, data):
        (self.bundle / name).parent.mkdir(parents=True, exist_ok=True)
        (self.bundle / name).write_bytes(data)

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

    def test_dirty_checkout_is_refused(self):
        (self.repo / "Cargo.lock").write_text("changed\n")
        with self.assertRaisesRegex(release.Rejected, "not clean"):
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
        self.rejects("lacks owner execute permission")

    def test_consistently_omitted_required_component(self):
        component = "services/indexer"
        shutil.rmtree(self.bundle / component)
        self.edit_manifest(lambda m: m.update(components=[c for c in m["components"] if c["path"] != component]))
        self.rejects("required component catalog differs")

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
        self.edit_report("node_profile", lambda r: r["identity"].update(profile_name="pq-t32-devnet-1"))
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
        self.edit_report("wallet_format", lambda r: r["format"].update(pq_payload_read_min=4))
        self.rejects("compiled wallet reader cannot read its PQ writer")

    def test_node_db_and_directory_reports_are_not_interchangeable(self):
        self.edit_report("node_profile", lambda r: r["node_storage"].update(data_directory_name="qaspa-pq-t32-devnet-1"))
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

    def test_unsupported_feature(self):
        self.edit_manifest(lambda m: m["build"]["features"].append("devnet-prealloc"))
        self.rejects("unsupported feature(s) ['devnet-prealloc']")

    def test_source_tree_identity(self):
        tree = next(c for c in self.manifest["components"] if c["name"] == "indexer")
        self.assertEqual(release.tree_hex(self.bundle / "services/indexer"), tree["git_tree"])
        self.assertIn("services/release-bundle/release.py",
                      next(c for c in self.manifest["components"] if c["name"] == "release-bundle")["files"])
        # A consistently resealed edit still breaks the recorded git tree id, without a checkout.
        self.put("services/indexer/main.py", b"print('patched')\n")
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

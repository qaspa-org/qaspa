import csv
import importlib.util
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / "refresh_inventory.py"
spec = importlib.util.spec_from_file_location("refresh_inventory", SCRIPT)
module = importlib.util.module_from_spec(spec)
assert spec and spec.loader
spec.loader.exec_module(module)


def run_git(repo: Path, *args: str) -> str:
    return subprocess.check_output(["git", "-C", str(repo), *args], text=True).strip()


class InventoryTests(unittest.TestCase):
    def test_path_delta_classifies_add_modify_delete(self):
        base = {"same.txt": "a", "changed.txt": "b", "removed.txt": "c"}
        head = {"same.txt": "a", "changed.txt": "d", "added.txt": "e"}
        rows = module.path_delta(base, head)
        self.assertEqual(
            [(r["status"], r["path"]) for r in rows],
            [("ADDED", "added.txt"), ("MODIFIED", "changed.txt"), ("DELETED", "removed.txt")],
        )

    def test_overlap_preserves_human_decision_for_unchanged_source(self):
        upstream = [
            {"status": "MODIFIED", "path": "shared.txt", "base_blob": "a", "head_blob": "b"},
        ]
        qaspa = [
            {"status": "MODIFIED", "path": "shared.txt", "base_blob": "a", "head_blob": "c"},
        ]
        prior = {
            "shared.txt": {
                "upstream_status": "MODIFIED",
                "qaspa_status": "MODIFIED",
                "base_blob": "a",
                "upstream_blob": "b",
                "qaspa_blob": "c",
                "review_status": "REVIEWED_SOURCE",
                "disposition": "ADAPT",
                "evidence": "reviewed with tests",
                "reviewed_at": "2026-12-05",
            }
        }
        rows = module.overlap_delta(upstream, qaspa, prior)
        self.assertEqual(len(rows), 1)
        self.assertEqual(rows[0]["qaspa_blob"], "c")
        self.assertEqual(rows[0]["disposition"], "ADAPT")
        self.assertEqual(rows[0]["review_status"], "REVIEWED_SOURCE")

    def test_overlap_requires_new_review_when_any_source_evidence_changes(self):
        upstream = [{"status": "MODIFIED", "path": "shared.txt", "base_blob": "a", "head_blob": "b"}]
        qaspa = [{"status": "MODIFIED", "path": "shared.txt", "base_blob": "a", "head_blob": "c"}]
        reviewed = {
            "upstream_status": "MODIFIED", "qaspa_status": "MODIFIED",
            "base_blob": "a", "upstream_blob": "b", "qaspa_blob": "c",
            "review_status": "REVIEWED_SOURCE", "disposition": "ADAPT",
            "evidence": "reviewed old source", "reviewed_at": "2026-12-05",
        }
        for field in ("base_blob", "upstream_blob", "qaspa_blob", "upstream_status", "qaspa_status"):
            with self.subTest(field=field):
                prior = {"shared.txt": {**reviewed, field: "old"}}
                row = module.overlap_delta(upstream, qaspa, prior)[0]
                self.assertEqual(row["review_status"], "NOT_REVIEWED")
                self.assertEqual(row["disposition"], "REVIEW_REQUIRED")
                self.assertEqual(row["evidence"], "")
                self.assertEqual(row["reviewed_at"], "")
                self.assertEqual(prior["shared.txt"]["evidence"], "reviewed old source")

    def test_new_overlap_is_review_required(self):
        upstream = [
            {"status": "ADDED", "path": "new.txt", "base_blob": "-", "head_blob": "b"},
        ]
        qaspa = [
            {"status": "ADDED", "path": "new.txt", "base_blob": "-", "head_blob": "c"},
        ]
        rows = module.overlap_delta(upstream, qaspa, {})
        self.assertEqual(rows[0]["review_status"], "NOT_REVIEWED")
        self.assertEqual(rows[0]["disposition"], "REVIEW_REQUIRED")

    def test_upstream_ancestry_is_not_double_counted_as_qaspa_only(self):
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp)
            run_git(repo, "init", "-b", "main")
            run_git(repo, "config", "user.name", "Sync Inventory Test")
            run_git(repo, "config", "user.email", "sync-inventory@example.invalid")

            (repo / "base.txt").write_text("base\n", encoding="utf-8")
            run_git(repo, "add", "base.txt")
            run_git(repo, "commit", "-m", "base")
            base = run_git(repo, "rev-parse", "HEAD")

            run_git(repo, "checkout", "-b", "upstream")
            (repo / "upstream.txt").write_text("upstream\n", encoding="utf-8")
            run_git(repo, "add", "upstream.txt")
            run_git(repo, "commit", "-m", "upstream change")
            upstream_commit = run_git(repo, "rev-parse", "HEAD")

            run_git(repo, "checkout", "-b", "qaspa", base)
            (repo / "qaspa.txt").write_text("qaspa\n", encoding="utf-8")
            run_git(repo, "add", "qaspa.txt")
            run_git(repo, "commit", "-m", "Qaspa change")
            qaspa_commit = run_git(repo, "rev-parse", "HEAD")
            run_git(repo, "merge", "--no-ff", "upstream", "-m", "merge upstream")
            qaspa_head = run_git(repo, "rev-parse", "HEAD")

            self.assertEqual(module.rev_list(repo, upstream_commit, base), [upstream_commit])
            qaspa_only = module.rev_list(repo, qaspa_head, base, upstream_commit)
            self.assertEqual(set(qaspa_only), {qaspa_commit, qaspa_head})

            metadata = module.commit_metadata(repo, qaspa_head)
            self.assertEqual(metadata["merge"], "true")
            self.assertEqual(json.loads(metadata["changed_path_list"]), ["qaspa.txt", "upstream.txt"])

    def test_unresolved_review_required_prefix_fails(self):
        self.assertTrue(module.needs_review("REVIEWED_SOURCE", "REVIEW_REQUIRED_PARENT_DIFF", "evidence", "reviewer"))
        self.assertTrue(module.needs_review("NOT_REVIEWED", "DEFER", "evidence", "reviewer"))

    def test_explicit_defer_with_evidence_is_a_decision(self):
        self.assertFalse(module.needs_review("REVIEWED_SOURCE", "DEFER_UNTIL_OWNER_PROTOCOL_CHOICE", "owner choice documented", "source-review"))

    def test_whitespace_does_not_satisfy_review_evidence(self):
        self.assertTrue(module.needs_review("REVIEWED_SOURCE", " REVIEW_REQUIRED_NEXT_PASS ", "evidence", "reviewer"))
        self.assertTrue(module.needs_review("REVIEWED_SOURCE", "DEFER", " \t", "reviewer"))
        self.assertTrue(module.needs_review("REVIEWED_SOURCE", "DEFER", "evidence", " \t"))


    def test_non_overlap_review_validates_one_sided_path_and_blob_evidence(self):
        rows = [{
            "path": "upstream-only.txt",
            "classification": "UPSTREAM_ONLY_DELTA",
            "common_base_sha": "base-blob",
            "upstream_head_sha": "upstream-blob",
            "qaspa_head_sha": "base-blob",
            "review_status": "REVIEWED_SOURCE",
            "disposition": "PORT",
            "evidence": "source reviewed",
        }]
        problems = module.validate_non_overlap_review(
            rows,
            [{"path": "upstream-only.txt"}],
            [],
            {"upstream-only.txt": "base-blob"},
            {"upstream-only.txt": "upstream-blob"},
            {"upstream-only.txt": "base-blob"},
        )
        self.assertEqual(problems, [])

        for disposition in ("REVIEW_REQUIRED", "REVIEW_REQUIRED_SOURCE", "PENDING", " "):
            with self.subTest(disposition=disposition):
                rows[0]["disposition"] = disposition
                problems = module.validate_non_overlap_review(
                    rows, [{"path": "upstream-only.txt"}], [],
                    {"upstream-only.txt": "base-blob"},
                    {"upstream-only.txt": "upstream-blob"},
                    {"upstream-only.txt": "base-blob"},
                )
                self.assertTrue(any("unresolved disposition" in p for p in problems))

    def test_non_overlap_review_rejects_overlap_and_stale_blob(self):
        rows = [{
            "path": "shared.txt",
            "classification": "QASPA_ONLY_DELTA",
            "common_base_sha": "base",
            "upstream_head_sha": "upstream",
            "qaspa_head_sha": "qaspa",
            "review_status": "REVIEWED_SOURCE",
            "disposition": "KEEP_QASPA",
            "evidence": "source reviewed",
        }]
        problems = module.validate_non_overlap_review(
            rows,
            [{"path": "shared.txt"}],
            [{"path": "shared.txt"}],
            {"shared.txt": "base"},
            {"shared.txt": "upstream"},
            {"shared.txt": "qaspa"},
        )
        self.assertTrue(any("actually an overlap" in problem for problem in problems))

        one_sided = [{
            "path": "upstream-only.txt",
            "classification": "UPSTREAM_ONLY_DELTA",
            "common_base_sha": "stale-base",
            "upstream_head_sha": "upstream-blob",
            "qaspa_head_sha": "stale-base",
            "review_status": "REVIEWED_SOURCE",
            "disposition": "ADAPT",
            "evidence": "source reviewed",
        }]
        stale_problems = module.validate_non_overlap_review(
            one_sided,
            [{"path": "upstream-only.txt"}],
            [],
            {"upstream-only.txt": "actual-base"},
            {"upstream-only.txt": "upstream-blob"},
            {"upstream-only.txt": "actual-base"},
        )
        self.assertTrue(any("common_base_sha mismatch" in problem for problem in stale_problems))

    def test_non_overlap_review_supports_explicit_absent_blobs(self):
        rows = [{
            "path": "qaspa-added.txt",
            "classification": "QASPA_ONLY_DELTA",
            "common_base_sha": "ABSENT",
            "upstream_head_sha": "ABSENT",
            "qaspa_head_sha": "qaspa-blob",
            "review_status": "REVIEWED_SOURCE",
            "disposition": "KEEP_QASPA",
            "evidence": "source reviewed",
        }]
        problems = module.validate_non_overlap_review(
            rows,
            [],
            [{"path": "qaspa-added.txt"}],
            {},
            {},
            {"qaspa-added.txt": "qaspa-blob"},
        )
        self.assertEqual(problems, [])


    def test_dependency_review_accepts_complete_upstream_decision(self):
        rows = [{
            "upstream_commit": "upstream-sha",
            "crate": "h2",
            "upstream_before": "0.4.6",
            "upstream_after": "0.4.21",
            "qaspa_current": "0.4.13",
            "decision": "ADAPT_HTTP2",
            "reason": "reviewed",
            "required_validation": "gRPC tests",
        }]
        self.assertEqual(
            module.validate_dependency_review(rows, {"upstream-sha"}),
            [],
        )
        for decision in ("REVIEW_REQUIRED", "REVIEW_REQUIRED_CRYPTO_REVIEW", "PENDING"):
            with self.subTest(decision=decision):
                rows[0]["decision"] = decision
                problems = module.validate_dependency_review(rows, {"upstream-sha"})
                self.assertTrue(any("unresolved decision" in p for p in problems))
        rows[0]["decision"] = "DEFER_UNTIL_GRPC_MATRIX"
        self.assertEqual(module.validate_dependency_review(rows, {"upstream-sha"}), [])

    def test_dependency_review_rejects_missing_fields_and_unknown_commit(self):
        rows = [{
            "upstream_commit": "not-upstream",
            "crate": "h2",
            "upstream_before": "0.4.6",
            "upstream_after": "0.4.21",
            "qaspa_current": "0.4.13",
            "decision": "ADAPT_HTTP2",
            "reason": "reviewed",
            "required_validation": "gRPC tests",
        }]
        problems = module.validate_dependency_review(rows, {"upstream-sha"})
        self.assertTrue(any("non-inventoried upstream commit" in p for p in problems))
        rows[0]["required_validation"] = ""
        missing = module.validate_dependency_review(rows, {"upstream-sha"})
        self.assertTrue(any("missing fields" in p for p in missing))


class InventoryCliTests(unittest.TestCase):
    """Exercise the public command against real Git objects and independent ledgers."""

    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.repo = Path(temporary.name) / "repo"
        self.repo.mkdir()
        self.output = Path(temporary.name) / "output"
        run_git(self.repo, "init", "-b", "main")
        run_git(self.repo, "config", "user.name", "Sync Inventory Test")
        run_git(self.repo, "config", "user.email", "sync-inventory@example.invalid")
        (self.repo / "shared.txt").write_text("base\n", encoding="utf-8")
        self.base = self.commit("base")
        run_git(self.repo, "checkout", "-b", "upstream")
        (self.repo / "shared.txt").write_text("upstream\n", encoding="utf-8")
        (self.repo / "upstream-only.txt").write_text("upstream only\n", encoding="utf-8")
        self.upstream = self.commit("upstream change")
        run_git(self.repo, "checkout", "-b", "qaspa", self.base)
        (self.repo / "shared.txt").write_text("qaspa\n", encoding="utf-8")
        (self.repo / "qaspa-only.txt").write_text("qaspa only\n", encoding="utf-8")
        self.qaspa = self.commit("Qaspa change")

        self.ledger_dir = self.repo / "docs/plans/sync-inventory"
        self.ledger_dir.mkdir(parents=True)
        self.commits = [
            {
                "side": side, "sha": sha, "date": "2026-12-05T12:30:03Z",
                "merge": "false", "parent_shas": self.base, "subject": subject,
                "review_status": "REVIEWED_SOURCE",
                "decision": "PORT" if side == "UPSTREAM" else "KEEP_QASPA",
                "disposition": "PORT_FIXTURE_CHANGE" if side == "UPSTREAM" else "KEEP_QASPA_FIXTURE_CHANGE",
                "tests_evidence": "fixture source review", "reviewer": "fixture reviewer",
            }
            for side, sha, subject in (
                ("UPSTREAM", self.upstream, "upstream change"),
                ("QASPA", self.qaspa, "Qaspa change"),
            )
        ]
        self.write_rows("commit-review-ledger.tsv", self.commits)
        for side, head in (("upstream", self.upstream), ("qaspa", self.qaspa)):
            self.write_rows(f"{side}-changed-paths.tsv", [
                {"status": "MODIFIED", "path": "shared.txt",
                 "base_blob": self.blob(self.base, "shared.txt"), "head_blob": self.blob(head, "shared.txt")},
                {"status": "ADDED", "path": f"{side}-only.txt", "base_blob": "-",
                 "head_blob": self.blob(head, f"{side}-only.txt")},
            ])
        self.overlap = {
            "path": "shared.txt", "upstream_status": "MODIFIED", "qaspa_status": "MODIFIED",
            "base_blob": self.blob(self.base, "shared.txt"),
            "upstream_blob": self.blob(self.upstream, "shared.txt"),
            "qaspa_blob": self.blob(self.qaspa, "shared.txt"),
            "review_status": "REVIEWED_SOURCE", "disposition": "ADAPT",
            "evidence": "reviewed both changes", "reviewed_at": "2026-12-05",
        }
        self.write_rows("overlap-paths.tsv", [self.overlap])
        self.write_rows("non-overlap-source-review.tsv", [{
            "path": "upstream-only.txt", "classification": "UPSTREAM_ONLY_DELTA",
            "common_base_sha": "ABSENT", "qaspa_head_sha": "ABSENT",
            "upstream_head_sha": self.blob(self.upstream, "upstream-only.txt"),
            "review_status": "REVIEWED_SOURCE", "disposition": "PORT", "evidence": "source reviewed",
        }])
        self.write_rows("dependency-refresh-review.tsv", [{
            "upstream_commit": self.upstream, "crate": "fixture-crate",
            "upstream_before": "1.0.0", "upstream_after": "1.0.1", "qaspa_current": "1.0.0",
            "decision": "DEFER", "reason": "requires integration review", "required_validation": "fixture integration",
        }])
        self.commit("record reviewed inventory")

    def commit(self, subject):
        run_git(self.repo, "add", ".")
        run_git(self.repo, "commit", "--date=2026-12-05T14:30:03+02:00", "-m", subject)
        return run_git(self.repo, "rev-parse", "HEAD")

    def blob(self, ref, path):
        return run_git(self.repo, "rev-parse", f"{ref}:{path}")

    def write_rows(self, name, rows):
        with (self.ledger_dir / name).open("w", encoding="utf-8", newline="") as handle:
            writer = csv.DictWriter(handle, fieldnames=list(rows[0]), delimiter="\t", lineterminator="\n")
            writer.writeheader()
            writer.writerows(rows)

    def output_rows(self, name):
        with (self.output / name).open(encoding="utf-8", newline="") as handle:
            return list(csv.DictReader(handle, delimiter="\t"))

    def run_inventory(self, verify_manifests=True):
        command = [
            sys.executable, str(SCRIPT), "--repo", str(self.repo),
            "--base", self.base, "--upstream", self.upstream, "--qaspa", self.qaspa,
            "--out-dir", str(self.output), "--check",
        ]
        if verify_manifests:
            command.append("--verify-path-manifests")
        return subprocess.run(command, text=True, capture_output=True, check=False)

    def test_cli_validates_real_history_and_preserves_source_ledgers(self):
        before = {path: path.read_bytes() for path in self.ledger_dir.iterdir()}
        result = self.run_inventory()
        self.assertEqual(result.returncode, 0, result.stderr)
        snapshot = json.loads((self.output / "snapshot.json").read_text(encoding="utf-8"))
        self.assertEqual(snapshot, {
            "base": self.base, "upstream": self.upstream, "qaspa": self.qaspa,
            "base_blob_count": 1, "upstream_blob_count": 2, "qaspa_blob_count": 2,
            "upstream_commit_count": 1, "qaspa_side_commit_count": 1,
            "upstream_changed_path_count": 2, "qaspa_changed_path_count": 2,
            "overlap_path_count": 1, "unreviewed_commit_count": 0, "unreviewed_overlap_count": 0,
            "upstream_decisions": {"PORT": 1}, "qaspa_decisions": {"KEEP_QASPA": 1},
            "commit_review_status_counts": {"REVIEWED_SOURCE": 2},
        })
        self.assertEqual(json.loads(result.stdout), snapshot)
        self.assertEqual(self.output_rows("unreviewed-commits.tsv"), [])
        self.assertEqual([row["sha"] for row in self.output_rows("upstream-commits.tsv")], [self.upstream])
        self.assertEqual([row["sha"] for row in self.output_rows("qaspa-side-commits.tsv")], [self.qaspa])
        self.assertEqual(self.output_rows("upstream-commits.tsv")[0]["decision"], "PORT")
        self.assertEqual(self.output_rows("qaspa-side-commits.tsv")[0]["decision"], "KEEP_QASPA")
        self.assertEqual(self.output_rows("overlap-paths.tsv"), [self.overlap])
        self.assertEqual({path: path.read_bytes() for path in self.ledger_dir.iterdir()}, before)
        self.assertEqual(run_git(self.repo, "status", "--porcelain"), "")

    def test_cli_reports_missing_and_stale_commit_rows(self):
        self.write_rows("commit-review-ledger.tsv", [self.commits[0], {**self.commits[1], "sha": self.base}])
        result = self.run_inventory()
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertIn(f"commits missing from ledger: {self.qaspa}", result.stderr)
        self.assertIn(f"stale ledger commits: {self.base}", result.stderr)
        unreviewed = self.output_rows("unreviewed-commits.tsv")
        self.assertEqual([(row["side"], row["sha"]) for row in unreviewed], [("QASPA", self.qaspa)])
        self.assertEqual(unreviewed[0]["review_status"], "REVIEW_REQUIRED")
        self.assertEqual(unreviewed[0]["decision"], "REVIEW_REQUIRED")

    def test_cli_requires_explicit_decision_column(self):
        self.write_rows("commit-review-ledger.tsv", [
            {key: value for key, value in row.items() if key != "decision"}
            for row in self.commits
        ])
        result = self.run_inventory()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("ledger is missing required columns: ['decision']", result.stderr)

    def test_cli_rejects_unresolved_unknown_and_wrong_side_decisions(self):
        for index, decision in ((0, ""), (0, "REVIEW_REQUIRED"), (0, "OPTIONAL"),
                                (0, "KEEP_QASPA"), (1, "PORT")):
            with self.subTest(index=index, decision=decision):
                rows = [dict(row) for row in self.commits]
                rows[index]["decision"] = decision
                self.write_rows("commit-review-ledger.tsv", rows)
                result = self.run_inventory()
                self.assertEqual(result.returncode, 1, result.stderr)
                self.assertIn("1 commit rows lack source review, a valid decision or disposition/evidence", result.stderr)
                unreviewed = self.output_rows("unreviewed-commits.tsv")
                self.assertEqual([(r["side"], r["sha"], r["decision"]) for r in unreviewed],
                                 [(rows[index]["side"], rows[index]["sha"], decision)])

    def test_cli_rejects_scope_only_and_unknown_review_status(self):
        for status in ("REVIEWED_SCOPE", "APPROVED", "REVIEWED_UNKNOWN"):
            with self.subTest(status=status):
                self.write_rows("commit-review-ledger.tsv", [
                    {**self.commits[0], "review_status": status}, self.commits[1],
                ])
                result = self.run_inventory()
                self.assertEqual(result.returncode, 1, result.stderr)
                self.assertIn("1 commit rows lack source review, a valid decision or disposition/evidence", result.stderr)
                self.assertEqual(self.output_rows("unreviewed-commits.tsv")[0]["sha"], self.upstream)

    def test_cli_rejects_scope_only_and_non_source_path_reviews(self):
        for name, diagnostic in (
            ("overlap-paths.tsv", "1 overlap paths lack a reviewed disposition/evidence"),
            ("non-overlap-source-review.tsv", "non-overlap review path is not reviewed: upstream-only.txt"),
        ):
            with (self.ledger_dir / name).open(encoding="utf-8", newline="") as handle:
                original = list(csv.DictReader(handle, delimiter="\t"))
            for status in ("REVIEWED_SCOPE", "REVIEWED_UNKNOWN", "REVIEWED_SOURCE_PROVENANCE"):
                with self.subTest(name=name, status=status):
                    self.write_rows(name, [{**row, "review_status": status} for row in original])
                    result = self.run_inventory()
                    self.assertEqual(result.returncode, 1, result.stderr)
                    self.assertIn(diagnostic, result.stderr)
                    self.assertTrue((self.output / "snapshot.json").exists())
            self.write_rows(name, original)

    def test_cli_rejects_stale_overlap_without_manifest_verification(self):
        self.write_rows("overlap-paths.tsv", [{**self.overlap, "qaspa_blob": self.overlap["base_blob"]}])
        result = self.run_inventory(verify_manifests=False)
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertIn("1 overlap paths lack a reviewed disposition/evidence", result.stderr)
        generated = self.output_rows("overlap-paths.tsv")[0]
        self.assertEqual(generated["qaspa_blob"], self.overlap["qaspa_blob"])
        self.assertEqual(generated["review_status"], "NOT_REVIEWED")
        self.assertEqual(generated["evidence"], "")

    def test_cli_rejects_unknown_commit_side_and_duplicate_overlap(self):
        self.write_rows("commit-review-ledger.tsv", [self.commits[0], {**self.commits[1], "side": "QASPA_TYPO"}])
        result = self.run_inventory()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("unknown ledger side: QASPA_TYPO", result.stderr)
        self.write_rows("commit-review-ledger.tsv", self.commits)
        self.write_rows("overlap-paths.tsv", [self.overlap, self.overlap])
        result = self.run_inventory()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("duplicate overlap ledger path: shared.txt", result.stderr)

    def test_cli_checks_commit_metadata_and_accepts_equivalent_timezones(self):
        # The ledger's 12:30:03Z equals the Git author date 14:30:03+02:00.
        result = self.run_inventory()
        self.assertEqual(result.returncode, 0, result.stderr)
        for field, value, diagnostic in (
            ("parent_shas", self.upstream, "commit parent metadata mismatch"),
            ("date", "2026-12-05T12:30:04Z", "commit date metadata mismatch"),
            ("date", "not-a-date", "invalid commit date metadata"),
            ("merge", "true", "commit merge metadata mismatch"),
            ("subject", "wrong subject", "commit subject metadata mismatch"),
        ):
            with self.subTest(field=field, value=value):
                self.write_rows("commit-review-ledger.tsv", [self.commits[0], {**self.commits[1], field: value}])
                result = self.run_inventory()
                self.assertEqual(result.returncode, 1, result.stderr)
                self.assertIn(diagnostic, result.stderr)


if __name__ == "__main__":
    unittest.main()

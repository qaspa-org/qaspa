import copy
import csv
import hashlib
import importlib.util
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / "check_implementation_map.py"
spec = importlib.util.spec_from_file_location("check_implementation_map", SCRIPT)
module = importlib.util.module_from_spec(spec)
assert spec and spec.loader
spec.loader.exec_module(module)


class ImplementationMapTests(unittest.TestCase):
    def setUp(self):
        self.packages = {"WP-01", "WP-02", "WP-06.TXV1_VM"}
        self.decisions = {"DEC-04"}
        self.ledger, self.rows = [], []
        for index, decision in enumerate(("PORT", "ADAPT", "REJECT", "DEFER"), 1):
            source = {
                "side": "UPSTREAM", "sha": f"{index:040x}", "decision": decision,
                "review_status": "REVIEWED_SOURCE_PATCH", "disposition": f"{decision}: selected scope → ",
                "tests_evidence": f"source {index}: exact evidence\nno runtime PASS → ",
            }
            self.ledger.append(source)
            self.rows.append({
                "sha": source["sha"], "decision": decision, "package_id": "WP-02",
                "handling": {"PORT": "implement", "ADAPT": "retain", "REJECT": "exclude", "DEFER": "conditional"}[decision],
                "prerequisites": "WP-01", "unlock_condition": "Named input contract is available.",
                "type": {"PORT": "technical_qualification", "ADAPT": "already_present", "REJECT": "excluded", "DEFER": "dependency"}[decision],
                "owner_decision_ids": "DEC-04" if decision == "DEFER" else "NONE",
                "acceptance_gate": "Old/new fixtures agree after implementation.", "secondary_routes": "[]",
                "source_review_status": source["review_status"],
                "source_evidence_sha256": hashlib.sha256(source["tests_evidence"].encode("utf-8")).hexdigest(),
                "source_disposition_sha256": hashlib.sha256(source["disposition"].encode("utf-8")).hexdigest(),
            })
        self.ledger.append({**self.ledger[0], "side": "QASPA", "sha": "f" * 40, "decision": "KEEP_QASPA"})

    def problems(self, rows=None, ledger=None):
        return module.validate_map(self.ledger if ledger is None else ledger,
                                   self.rows if rows is None else rows, self.packages, self.decisions)

    def assert_problem(self, expected, rows=None, ledger=None):
        self.assertTrue(any(expected in error for error in self.problems(rows, ledger)), expected)

    def test_small_complete_map_uses_ledger_membership_not_172(self):
        self.assertEqual(self.problems(), [])
        self.rows[1]["secondary_routes"] = json.dumps([
            {"package_id": "WP-06.TXV1_VM", "handling": "conditional", "condition": "After selected v1 contract."}
        ])
        self.assertEqual(self.problems(), [])

    def test_missing_duplicate_unknown_and_empty_membership_fail(self):
        self.assert_problem("missing upstream SHA", self.rows[:-1])
        self.assert_problem("duplicate SHA", self.rows + [self.rows[0]])
        changed = copy.deepcopy(self.rows)
        changed[0]["sha"] = "e" * 40
        self.assert_problem("unknown upstream SHA", changed)
        self.assert_problem("duplicate SHA", ledger=self.ledger + [self.ledger[0]])
        self.assert_problem("no UPSTREAM rows", rows=[], ledger=[])

    def test_decision_and_review_status_match_canonical_source(self):
        for field, value, expected in (("decision", "DEFER", "canonical decision mismatch"),
                                       ("source_review_status", "REVIEWED_MERGE_RESOLUTION", "review_status mismatch")):
            with self.subTest(field=field):
                changed = copy.deepcopy(self.rows)
                changed[0][field] = value
                self.assert_problem(expected, changed)

    def test_changed_evidence_or_disposition_invalidates_map(self):
        for field in ("tests_evidence", "disposition"):
            for suffix in (" ", "\n", " → changed"):
                with self.subTest(field=field, suffix=repr(suffix)):
                    changed = copy.deepcopy(self.ledger)
                    changed[0][field] += suffix
                    self.assert_problem(f"{field} hash mismatch", ledger=changed)

    def test_corrupt_digest_fails(self):
        for field in ("source_evidence_sha256", "source_disposition_sha256"):
            with self.subTest(field=field):
                changed = copy.deepcopy(self.rows)
                changed[0][field] = "0" * 64
                self.assert_problem("hash mismatch", changed)

    def test_invalid_package_decision_and_prerequisite_references_fail(self):
        for field, value, expected in (
            ("package_id", "WP-99", "unknown package"),
            ("prerequisites", "WP-99", "unknown reference"),
            ("owner_decision_ids", "DEC-99", "unknown reference"),
            ("prerequisites", "WP-01;WP-01", "duplicate references"),
            ("prerequisites", "", "expected NONE"),
            ("owner_decision_ids", "NONE;DEC-04", "unknown reference"),
        ):
            with self.subTest(field=field, value=value):
                changed = copy.deepcopy(self.rows)
                changed[0][field] = value
                self.assert_problem(expected, changed)

    def test_empty_defer_entry_or_acceptance_fails(self):
        for field in ("unlock_condition", "acceptance_gate"):
            with self.subTest(field=field):
                changed = copy.deepcopy(self.rows)
                changed[3][field] = " \t\n"
                self.assert_problem(f"empty {field}", changed)

    def test_handling_and_type_are_consistent(self):
        for index, field, value, expected in (
            (3, "handling", "implement", "DEFER requires"),
            (2, "handling", "conditional", "REJECT requires"),
            (0, "handling", "retain", "PORT requires"),
            (1, "type", "technical_qualification", "retain requires"),
            (3, "type", "already_present", "type already_present requires handling retain"),
            (3, "type", "excluded", "type excluded requires handling exclude"),
            (0, "type", "UNREVIEWED", "invalid type"),
        ):
            with self.subTest(index=index, field=field):
                changed = copy.deepcopy(self.rows)
                changed[index][field] = value
                self.assert_problem(expected, changed)

    def test_secondary_json_schema_references_and_duplicates_fail(self):
        valid = {"package_id": "WP-06.TXV1_VM", "handling": "conditional", "condition": "Selected contract."}
        cases = [
            ("{", "invalid secondary_routes JSON"),
            ("{}", "must be a JSON list"),
            ("[1]", "expected package_id/handling/condition"),
            (json.dumps([{**valid, "package_id": "WP-99"}]), "unknown package or handling"),
            (json.dumps([{**valid, "handling": "approved"}]), "unknown package or handling"),
            (json.dumps([{**valid, "condition": "  "}]), "nonempty strings"),
            (json.dumps([{**valid, "condition": 1}]), "nonempty strings"),
            (json.dumps([valid, valid]), "duplicate route"),
            ('[{"package_id":"WP-99","package_id":"WP-01","handling":"retain","condition":"x"}]', "invalid secondary_routes JSON"),
        ]
        for value, expected in cases:
            with self.subTest(value=value):
                changed = copy.deepcopy(self.rows)
                changed[0]["secondary_routes"] = value
                self.assert_problem(expected, changed)

    def test_fenced_examples_are_not_heading_definitions(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "packages.md"
            path.write_text("### WP-01\n```md\n### WP-99\n```\n### WP-02\n", encoding="utf-8")
            self.assertEqual(module.heading_ids(path, "WP"), {"WP-01", "WP-02"})
            path.write_text("### WP-01\n### WP-01\n", encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "duplicate heading"):
                module.heading_ids(path, "WP")

    def test_missing_duplicate_columns_and_malformed_tsv_fail(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "map.tsv"
            for contents, expected in (("sha\tsha\na\ta\n", "duplicate column"),
                                       ("other\nx\n", "missing columns"),
                                       ("sha\tvalue\na\n", "malformed TSV")):
                with self.subTest(contents=contents):
                    path.write_text(contents, encoding="utf-8")
                    with self.assertRaisesRegex(ValueError, expected):
                        module.read_tsv(path, {"sha"})

    def test_real_cli_is_read_only_and_rejects_stale_source(self):
        with tempfile.TemporaryDirectory() as tmp:
            directory = Path(tmp) / "docs/plans/sync-inventory"
            directory.mkdir(parents=True)

            def write_tsv(name, rows):
                with (directory / name).open("w", encoding="utf-8", newline="") as stream:
                    writer = csv.DictWriter(stream, fieldnames=list(rows[0]), delimiter="\t")
                    writer.writeheader()
                    writer.writerows(rows)

            write_tsv("commit-review-ledger.tsv", self.ledger)
            write_tsv("implementation-map.tsv", self.rows)
            (directory / "IMPLEMENTATION.md").write_text("\n".join(f"### {p}" for p in sorted(self.packages)), encoding="utf-8")
            (directory / "DECISIONS.md").write_text("### DEC-04 — Scope\n", encoding="utf-8")
            command = [sys.executable, str(SCRIPT), "--repo", tmp]
            before = {p.name: p.read_bytes() for p in directory.iterdir()}
            valid = subprocess.run(command, capture_output=True, text=True)
            self.assertEqual(valid.returncode, 0, valid.stderr)
            self.assertIn("4 upstream rows", valid.stdout)
            self.assertIn("no runtime qualification", valid.stdout)
            self.assertEqual(before, {p.name: p.read_bytes() for p in directory.iterdir()})
            self.ledger[0]["disposition"] += " changed after review"
            write_tsv("commit-review-ledger.tsv", self.ledger)
            invalid_before = {p.name: p.read_bytes() for p in directory.iterdir()}
            invalid = subprocess.run(command, capture_output=True, text=True)
            self.assertNotEqual(invalid.returncode, 0)
            self.assertIn("disposition hash mismatch", invalid.stderr)
            self.assertNotIn("Implementation map valid", invalid.stdout)
            self.assertEqual(invalid_before, {p.name: p.read_bytes() for p in directory.iterdir()})


if __name__ == "__main__":
    unittest.main()

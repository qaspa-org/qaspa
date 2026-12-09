#!/usr/bin/env python3
"""Read-only structural checks for the execution map, not runtime qualification."""

import argparse
import csv
import hashlib
import json
import re
import sys
from collections import Counter
from pathlib import Path


LEDGER_FIELDS = {"side", "sha", "decision", "review_status", "disposition", "tests_evidence"}
MAP_FIELDS = {
    "sha", "decision", "package_id", "handling", "prerequisites", "unlock_condition",
    "type", "owner_decision_ids", "acceptance_gate", "secondary_routes",
    "source_review_status", "source_evidence_sha256", "source_disposition_sha256",
}
HANDLINGS = {"implement", "retain", "exclude", "conditional"}
TYPES = {"dependency", "owner_decision", "technical_qualification", "excluded", "already_present"}
DECISIONS = {"PORT", "ADAPT", "REJECT", "DEFER"}
SHA = re.compile(r"[0-9a-f]{40}\Z")


def field_hash(value: str) -> str:
    """Hash the decoded TSV field as UTF-8, without trimming or an added newline."""
    return hashlib.sha256(value.encode("utf-8")).hexdigest()


def unique_object(pairs: list[tuple[str, object]]) -> dict:
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"duplicate JSON key {key}")
        result[key] = value
    return result


def read_tsv(path: Path, required: set[str]) -> list[dict[str, str]]:
    with path.open(encoding="utf-8", newline="") as stream:
        reader = csv.DictReader(stream, delimiter="\t", strict=True)
        fields = reader.fieldnames or []
        if len(fields) != len(set(fields)):
            raise ValueError(f"{path}: duplicate column names")
        missing = required - set(fields)
        if missing:
            raise ValueError(f"{path}: missing columns: {', '.join(sorted(missing))}")
        rows = []
        for row in reader:
            if None in row or any(value is None for value in row.values()):
                raise ValueError(f"{path}: malformed TSV row ending at line {reader.line_num}")
            rows.append(row)
        return rows


def heading_ids(path: Path, prefix: str) -> set[str]:
    """Read package/decision headings, ignoring fenced examples."""
    pattern = re.compile(rf"^###\s+({prefix}-[0-9]{{2}}(?:\.[A-Z0-9_]+)*)(?:\s.*)?$")
    ids = set()
    fence = None
    for line in path.read_text(encoding="utf-8").splitlines():
        marker = re.match(r"^\s{0,3}(`{3,}|~{3,})", line)
        if marker:
            token = marker.group(1)
            if fence is None:
                fence = token
            elif token[0] == fence[0] and len(token) >= len(fence):
                fence = None
            continue
        if fence is None and (match := pattern.fullmatch(line)):
            identifier = match.group(1)
            if identifier in ids:
                raise ValueError(f"{path}: duplicate heading {identifier}")
            ids.add(identifier)
    if not ids:
        raise ValueError(f"{path}: no {prefix} headings")
    return ids


def validate_map(
    ledger_rows: list[dict[str, str]],
    map_rows: list[dict[str, str]],
    package_ids: set[str],
    decision_ids: set[str],
) -> list[str]:
    problems = []
    upstream = [row for row in ledger_rows if row["side"] == "UPSTREAM"]
    if not upstream:
        problems.append("ledger: no UPSTREAM rows")
    for label, rows in (("ledger UPSTREAM", upstream), ("map", map_rows)):
        for sha, count in Counter(row["sha"] for row in rows).items():
            if not SHA.fullmatch(sha):
                problems.append(f"{label}: invalid SHA {sha!r}")
            if count > 1:
                problems.append(f"{label}: duplicate SHA {sha}")
    expected = {row["sha"]: row for row in upstream}
    actual = {row["sha"] for row in map_rows}
    for sha in sorted(expected.keys() - actual):
        problems.append(f"map: missing upstream SHA {sha}")
    for sha in sorted(actual - expected.keys()):
        problems.append(f"map: unknown upstream SHA {sha}")

    def references(value: str, allowed: set[str], label: str) -> None:
        if value == "NONE":
            return
        parts = value.split(";")
        if not value.strip() or any(not part or part != part.strip() for part in parts):
            problems.append(f"{label}: expected NONE or semicolon-separated IDs")
            return
        if len(parts) != len(set(parts)):
            problems.append(f"{label}: duplicate references")
        for identifier in parts:
            if identifier not in allowed:
                problems.append(f"{label}: unknown reference {identifier}")

    for row in map_rows:
        sha = row["sha"]
        label = f"map {sha}"
        source = expected.get(sha)
        if source is not None:
            if row["decision"] != source["decision"]:
                problems.append(f"{label}: canonical decision mismatch")
            if not source["review_status"].strip() or row["source_review_status"] != source["review_status"]:
                problems.append(f"{label}: source review_status mismatch or empty")
            for field, digest_column in (
                ("tests_evidence", "source_evidence_sha256"),
                ("disposition", "source_disposition_sha256"),
            ):
                if row[digest_column] != field_hash(source[field]):
                    problems.append(f"{label}: {field} hash mismatch")
        if row["decision"] not in DECISIONS:
            problems.append(f"{label}: invalid decision {row['decision']!r}")
        if row["handling"] not in HANDLINGS:
            problems.append(f"{label}: invalid handling {row['handling']!r}")
        if row["type"] not in TYPES:
            problems.append(f"{label}: invalid type {row['type']!r}")
        expected_handling = {"PORT": "implement", "REJECT": "exclude", "DEFER": "conditional"}.get(row["decision"])
        if expected_handling and row["handling"] != expected_handling:
            problems.append(f"{label}: {row['decision']} requires handling {expected_handling}")
        if row["decision"] == "ADAPT" and row["handling"] == "exclude":
            problems.append(f"{label}: ADAPT cannot exclude the entire selected scope")
        if row["handling"] == "retain" and row["type"] != "already_present":
            problems.append(f"{label}: retain requires type already_present")
        if row["handling"] == "exclude" and row["type"] != "excluded":
            problems.append(f"{label}: exclude requires type excluded")
        if row["type"] == "already_present" and row["handling"] != "retain":
            problems.append(f"{label}: type already_present requires handling retain")
        if row["type"] == "excluded" and row["handling"] != "exclude":
            problems.append(f"{label}: type excluded requires handling exclude")
        if row["package_id"] not in package_ids:
            problems.append(f"{label}: unknown package {row['package_id']!r}")
        references(row["prerequisites"], package_ids, f"{label} prerequisites")
        references(row["owner_decision_ids"], decision_ids, f"{label} owner_decision_ids")
        for field in ("unlock_condition", "acceptance_gate"):
            if not row[field].strip():
                problems.append(f"{label}: empty {field}")
        try:
            routes = json.loads(row["secondary_routes"], object_pairs_hook=unique_object)
        except (ValueError, TypeError):
            problems.append(f"{label}: invalid secondary_routes JSON")
            continue
        if not isinstance(routes, list):
            problems.append(f"{label}: secondary_routes must be a JSON list")
            continue
        seen = set()
        for index, route in enumerate(routes):
            route_label = f"{label} secondary_routes[{index}]"
            if not isinstance(route, dict) or set(route) != {"package_id", "handling", "condition"}:
                problems.append(f"{route_label}: expected package_id/handling/condition object")
                continue
            if any(not isinstance(value, str) or not value.strip() for value in route.values()):
                problems.append(f"{route_label}: fields must be nonempty strings")
                continue
            if route["package_id"] not in package_ids or route["handling"] not in HANDLINGS:
                problems.append(f"{route_label}: unknown package or handling")
            key = (route["package_id"], route["handling"], route["condition"])
            if key in seen:
                problems.append(f"{route_label}: duplicate route")
            seen.add(key)
    return problems


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", type=Path, default=Path(__file__).resolve().parents[2])
    parser.add_argument("--ledger", type=Path)
    parser.add_argument("--map", dest="map_path", type=Path)
    parser.add_argument("--implementation", type=Path)
    parser.add_argument("--decisions", type=Path)
    args = parser.parse_args(argv)
    directory = args.repo / "docs/plans/sync-inventory"
    try:
        ledger = read_tsv(args.ledger or directory / "commit-review-ledger.tsv", LEDGER_FIELDS)
        rows = read_tsv(args.map_path or directory / "implementation-map.tsv", MAP_FIELDS)
        packages = heading_ids(args.implementation or directory / "IMPLEMENTATION.md", "WP")
        decisions = heading_ids(args.decisions or directory / "DECISIONS.md", "DEC")
        problems = validate_map(ledger, rows, packages, decisions)
    except (OSError, UnicodeError, ValueError, csv.Error) as error:
        print(f"Implementation map check failed: {error}", file=sys.stderr)
        return 1
    if problems:
        for problem in problems:
            print(problem, file=sys.stderr)
        return 1
    counts = ", ".join(f"{key}={value}" for key, value in sorted(Counter(row["decision"] for row in rows).items()))
    print(f"Implementation map valid: {len(rows)} upstream rows; {counts}.")
    print("Structural consistency only; no runtime qualification or owner approval is established.")
    return 0


if __name__ == "__main__":
    sys.exit(main())

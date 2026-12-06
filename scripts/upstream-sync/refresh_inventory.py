#!/usr/bin/env python3
"""Rebuild and validate the Qaspa ↔ Rusty Kaspa synchronization inventory.

This tool deliberately does not decide whether code should be ported. It rebuilds
Git ancestry/tree evidence and preserves human-reviewed dispositions by commit
SHA or unchanged path/blob evidence. New or changed sources require review.
"""
from __future__ import annotations

import argparse
import csv
import json
import subprocess
import sys
from collections import Counter
from datetime import datetime
from pathlib import Path
from typing import Iterable


COMMIT_DECISIONS = {
    "UPSTREAM": frozenset({"PORT", "ADAPT", "REJECT", "DEFER"}),
    "QASPA": frozenset({"KEEP_QASPA", "ADAPT", "REJECT", "DEFER"}),
}
SOURCE_REVIEW_STATUSES = frozenset({
    "REVIEWED_SOURCE", "REVIEWED_SOURCE_PATCH", "REVIEWED_SOURCE_PROVENANCE",
    "REVIEWED_MERGE_RESOLUTION",
})
PATH_SOURCE_REVIEW_STATUSES = frozenset({"REVIEWED_SOURCE", "REVIEWED_SOURCE_PATCH"})


def git(repo: Path, *args: str, check: bool = True) -> bytes:
    proc = subprocess.run(
        ["git", "-C", str(repo), *args],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        check=False,
    )
    if check and proc.returncode:
        raise RuntimeError(
            f"git {' '.join(args)} failed ({proc.returncode}): "
            f"{proc.stderr.decode('utf-8', 'replace').strip()}"
        )
    return proc.stdout


def resolve(repo: Path, ref: str) -> str:
    return git(repo, "rev-parse", "--verify", f"{ref}^{{commit}}").decode().strip()


def assert_ancestor(repo: Path, base: str, head: str) -> None:
    proc = subprocess.run(
        ["git", "-C", str(repo), "merge-base", "--is-ancestor", base, head],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
        check=False,
    )
    if proc.returncode:
        raise RuntimeError(f"baseline {base} is not an ancestor of {head}")


def rev_list(repo: Path, ref: str, base: str, exclude: str | None = None) -> list[str]:
    args = ["rev-list", "--reverse", "--topo-order", ref, f"^{base}"]
    if exclude:
        args.append(f"^{exclude}")
    return git(repo, *args).decode().splitlines()


def tree_map(repo: Path, ref: str) -> dict[str, str]:
    raw = git(repo, "ls-tree", "-r", "-z", "--full-tree", ref)
    result: dict[str, str] = {}
    for entry in raw.split(b"\0"):
        if not entry:
            continue
        metadata, raw_path = entry.split(b"\t", 1)
        mode, kind, sha = metadata.decode("ascii").split()
        if kind == "blob":
            result[raw_path.decode("utf-8", "surrogateescape")] = sha
    return result


def path_delta(base: dict[str, str], head: dict[str, str]) -> list[dict[str, str]]:
    rows: list[dict[str, str]] = []
    for path in sorted(set(base) | set(head)):
        before, after = base.get(path), head.get(path)
        if before is None:
            status = "ADDED"
        elif after is None:
            status = "DELETED"
        elif before != after:
            status = "MODIFIED"
        else:
            continue
        rows.append({
            "status": status,
            "path": path,
            "base_blob": before or "-",
            "head_blob": after or "-",
        })
    return rows


def overlap_delta(
    upstream: list[dict[str, str]],
    qaspa: list[dict[str, str]],
    prior: dict[str, dict[str, str]],
) -> list[dict[str, str]]:
    up = {r["path"]: r for r in upstream}
    qa = {r["path"]: r for r in qaspa}
    rows: list[dict[str, str]] = []
    for path in sorted(set(up) & set(qa)):
        old = prior.get(path, {})
        source = {
            "path": path,
            "upstream_status": up[path]["status"],
            "qaspa_status": qa[path]["status"],
            "base_blob": up[path]["base_blob"],
            "upstream_blob": up[path]["head_blob"],
            "qaspa_blob": qa[path]["head_blob"],
        }
        if any(old.get(field) != value for field, value in source.items() if field != "path"):
            old = {}
        rows.append({
            **source,
            "review_status": old.get("review_status", "NOT_REVIEWED"),
            "disposition": old.get("disposition", "REVIEW_REQUIRED"),
            "evidence": old.get("evidence", ""),
            "reviewed_at": old.get("reviewed_at", ""),
        })
    return rows


def read_tsv(path: Path) -> tuple[list[str], list[dict[str, str]]]:
    if not path.exists():
        return [], []
    with path.open(encoding="utf-8", newline="") as handle:
        reader = csv.DictReader(handle, delimiter="\t")
        return reader.fieldnames or [], list(reader)


def write_tsv(path: Path, fields: list[str], rows: Iterable[dict[str, str]]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("w", encoding="utf-8", newline="") as handle:
        writer = csv.DictWriter(handle, fieldnames=fields, delimiter="\t", lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


def commit_metadata(repo: Path, sha: str) -> dict[str, str]:
    raw = git(repo, "show", "-s", "--format=%P%x09%aI%x09%s", sha).decode().rstrip("\n")
    parents, date, subject = (raw.split("\t", 2) + ["", ""])[:3]
    changed = git(
        repo, "diff-tree", "--no-commit-id", "--name-only", "--no-renames",
        "-r", "-m", "--root", sha,
    ).decode().splitlines()
    unique_paths = sorted(set(changed))
    return {
        "sha": sha,
        "date": date,
        "parents": parents,
        "merge": "true" if len(parents.split()) > 1 else "false",
        "subject": subject,
        "changed_paths": str(len(unique_paths)),
        "changed_path_list": json.dumps(unique_paths),
    }


def build_commit_rows(
    repo: Path,
    side: str,
    commits: list[str],
    reviews: dict[tuple[str, str], dict[str, str]],
) -> list[dict[str, str]]:
    result = []
    for sha in commits:
        meta = commit_metadata(repo, sha)
        review = reviews.get((side, sha), {})
        result.append({
            **meta,
            "review_status": review.get("review_status", "REVIEW_REQUIRED"),
            "decision": review.get("decision", "REVIEW_REQUIRED"),
            "disposition": review.get("disposition", "REVIEW_REQUIRED_NEW_COMMIT"),
            "evidence": review.get("tests_evidence", ""),
            "reviewer": review.get("reviewer", ""),
        })
    return result



def unresolved(value: str) -> bool:
    value = value.strip().upper()
    unresolved = {"", "NOT_REVIEWED", "PENDING", "UNDECIDED"}
    return value in unresolved or value.startswith("REVIEW_REQUIRED")


def needs_review(status: str, disposition: str, evidence: str, reviewer: str) -> bool:
    return (
        unresolved(status)
        or unresolved(disposition)
        or not evidence.strip()
        or not reviewer.strip()
    )


def commit_needs_review(side: str, row: dict[str, str]) -> bool:
    return (
        row["review_status"] not in SOURCE_REVIEW_STATUSES
        or row["decision"] not in COMMIT_DECISIONS[side]
        or needs_review(row["review_status"], row["disposition"], row["evidence"], row["reviewer"])
    )


def compare_sets(label: str, expected: set[str], actual: set[str]) -> list[str]:
    messages: list[str] = []
    missing = sorted(expected - actual)
    stale = sorted(actual - expected)
    if missing:
        messages.append(f"{label}: {len(missing)} commits missing from ledger: {', '.join(missing[:8])}")
    if stale:
        messages.append(f"{label}: {len(stale)} stale ledger commits: {', '.join(stale[:8])}")
    return messages


def validate_commit_metadata(
    side: str,
    generated: list[dict[str, str]],
    reviews: dict[tuple[str, str], dict[str, str]],
) -> list[str]:
    problems: list[str] = []
    for commit in generated:
        row = reviews.get((side, commit["sha"]))
        if row is None:
            continue  # Missing/stale rows are reported by compare_sets.
        label = f"{side} {commit['sha']}"
        if row["parent_shas"].replace(",", " ").split() != commit["parents"].split():
            problems.append(f"commit parent metadata mismatch: {label}")
        for field in ("merge", "subject"):
            if row[field] != commit[field]:
                problems.append(f"commit {field} metadata mismatch: {label}")
        try:
            recorded_date = datetime.fromisoformat(row["date"].replace("Z", "+00:00"))
            actual_date = datetime.fromisoformat(commit["date"])
        except ValueError:
            problems.append(f"invalid commit date metadata: {label}")
        else:
            if recorded_date != actual_date:
                problems.append(f"commit date metadata mismatch: {label}")
    return problems



def validate_non_overlap_review(
    rows: list[dict[str, str]],
    upstream_paths: list[dict[str, str]],
    qaspa_paths: list[dict[str, str]],
    base_tree: dict[str, str],
    upstream_tree: dict[str, str],
    qaspa_tree: dict[str, str],
) -> list[str]:
    """Validate that reviewed sidecar rows are truly one-sided and match pinned blobs."""
    problems: list[str] = []
    seen: set[str] = set()
    upstream_set = {row["path"] for row in upstream_paths}
    qaspa_set = {row["path"] for row in qaspa_paths}

    for row in rows:
        path = row.get("path", "")
        if not path:
            problems.append("non-overlap review contains an empty path")
            continue
        if path in seen:
            problems.append(f"non-overlap review contains duplicate path: {path}")
            continue
        seen.add(path)

        in_upstream = path in upstream_set
        in_qaspa = path in qaspa_set
        if in_upstream and in_qaspa:
            problems.append(f"non-overlap review path is actually an overlap: {path}")
            continue
        if not in_upstream and not in_qaspa:
            problems.append(f"non-overlap review path is absent from both path deltas: {path}")
            continue

        expected_class = "UPSTREAM_ONLY_DELTA" if in_upstream else "QASPA_ONLY_DELTA"
        if row.get("classification") != expected_class:
            problems.append(
                f"non-overlap review classification mismatch for {path}: "
                f"expected {expected_class}, got {row.get('classification', '')}"
            )

        for field, tree in (
            ("common_base_sha", base_tree),
            ("upstream_head_sha", upstream_tree),
            ("qaspa_head_sha", qaspa_tree),
        ):
            expected_blob = tree.get(path, "ABSENT")
            if row.get(field) != expected_blob:
                problems.append(
                    f"non-overlap review {field} mismatch for {path}: "
                    f"expected {expected_blob}, got {row.get(field, '')}"
                )

        if row.get("review_status", "") not in PATH_SOURCE_REVIEW_STATUSES:
            problems.append(f"non-overlap review path is not reviewed: {path}")
        if unresolved(row.get("disposition", "")):
            problems.append(f"non-overlap review path has an unresolved disposition: {path}")
        if not row.get("evidence", "").strip():
            problems.append(f"non-overlap review path has no evidence: {path}")

    return problems



def validate_dependency_review(
    rows: list[dict[str, str]],
    upstream_commits: set[str],
) -> list[str]:
    """Ensure dependency decisions are complete, unique and tied to an inventoried upstream commit."""
    problems: list[str] = []
    seen: set[tuple[str, str]] = set()
    allowed_prefixes = ("PORT", "ADAPT", "KEEP", "REPLACE", "SKIP", "DEFER")
    required = (
        "upstream_commit", "crate", "upstream_before", "upstream_after",
        "qaspa_current", "decision", "reason", "required_validation",
    )

    for row in rows:
        missing = [field for field in required if not row.get(field, "").strip()]
        if missing:
            problems.append(
                f"dependency review row is missing fields {','.join(missing)}: "
                f"{row.get('crate', '<unknown>')}"
            )
            continue
        commit = row["upstream_commit"]
        crate = row["crate"]
        key = (commit, crate)
        if key in seen:
            problems.append(f"duplicate dependency review row: {commit} {crate}")
            continue
        seen.add(key)
        if commit not in upstream_commits:
            problems.append(f"dependency review references a non-inventoried upstream commit: {commit} {crate}")
        decision = row["decision"].strip()
        if unresolved(decision):
            problems.append(f"dependency review has an unresolved decision: {commit} {crate} {decision}")
        elif not any(decision == prefix or decision.startswith((prefix + "_", prefix + "-")) for prefix in allowed_prefixes):
            problems.append(f"dependency review has an unknown decision: {commit} {crate} {row['decision']}")

    return problems


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", default=".", help="Git working tree (default: current directory)")
    parser.add_argument("--base", required=True, help="Common ancestor commit/ref")
    parser.add_argument("--upstream", required=True, help="Pinned Rusty Kaspa commit/ref")
    parser.add_argument("--qaspa", required=True, help="Pinned Qaspa commit/ref")
    parser.add_argument("--ledger", default="docs/plans/sync-inventory/commit-review-ledger.tsv")
    parser.add_argument("--overlap-ledger", default="docs/plans/sync-inventory/overlap-paths.tsv")
    parser.add_argument("--non-overlap-ledger", default="docs/plans/sync-inventory/non-overlap-source-review.tsv")
    parser.add_argument("--dependency-review", default="docs/plans/sync-inventory/dependency-refresh-review.tsv")
    parser.add_argument("--out-dir", default=".sync-work/inventory")
    parser.add_argument("--check", action="store_true", help="Fail on missing/stale/unreviewed ledger entries")
    parser.add_argument("--verify-path-manifests", action="store_true",
                        help="Also compare generated tree deltas with tracked path manifests")
    args = parser.parse_args()

    repo = Path(args.repo).resolve()
    base, upstream, qaspa = (resolve(repo, r) for r in (args.base, args.upstream, args.qaspa))
    assert_ancestor(repo, base, upstream)
    assert_ancestor(repo, base, qaspa)

    ledger_path = (repo / args.ledger).resolve()
    overlap_path = (repo / args.overlap_ledger).resolve()
    non_overlap_path = (repo / args.non_overlap_ledger).resolve()
    dependency_review_path = (repo / args.dependency_review).resolve()
    out_dir = (repo / args.out_dir).resolve()

    ledger_fields, ledger_rows = read_tsv(ledger_path)
    required = {"side", "sha", "date", "merge", "parent_shas", "subject",
                "review_status", "decision", "disposition", "tests_evidence", "reviewer"}
    if not required.issubset(set(ledger_fields)):
        raise RuntimeError(f"ledger is missing required columns: {sorted(required - set(ledger_fields))}")

    reviews: dict[tuple[str, str], dict[str, str]] = {}
    for row in ledger_rows:
        if row["side"] not in {"UPSTREAM", "QASPA"}:
            raise RuntimeError(f"unknown ledger side: {row['side']}")
        key = (row["side"], row["sha"])
        if key in reviews:
            raise RuntimeError(f"duplicate ledger row: {key}")
        reviews[key] = row

    upstream_commits = rev_list(repo, upstream, base)
    qaspa_side_commits = rev_list(repo, qaspa, base, upstream)
    up_rows = build_commit_rows(repo, "UPSTREAM", upstream_commits, reviews)
    qa_rows = build_commit_rows(repo, "QASPA", qaspa_side_commits, reviews)

    base_tree = tree_map(repo, base)
    upstream_tree = tree_map(repo, upstream)
    qaspa_tree = tree_map(repo, qaspa)
    up_paths = path_delta(base_tree, upstream_tree)
    qa_paths = path_delta(base_tree, qaspa_tree)

    non_overlap_fields, non_overlap_rows = read_tsv(non_overlap_path)
    required_non_overlap = {"path", "classification", "common_base_sha", "qaspa_head_sha", "upstream_head_sha", "review_status", "disposition", "evidence"}
    if not required_non_overlap.issubset(set(non_overlap_fields)):
        raise RuntimeError(f"non-overlap ledger is missing required columns: {sorted(required_non_overlap - set(non_overlap_fields))}")

    dependency_fields, dependency_rows = read_tsv(dependency_review_path)
    required_dependency = {"upstream_commit", "crate", "upstream_before", "upstream_after", "qaspa_current", "decision", "reason", "required_validation"}
    if not required_dependency.issubset(set(dependency_fields)):
        raise RuntimeError(f"dependency review is missing required columns: {sorted(required_dependency - set(dependency_fields))}")

    overlap_fields, prior_overlap_rows = read_tsv(overlap_path)
    required_overlap = {"path", "upstream_status", "qaspa_status", "base_blob", "upstream_blob",
                        "qaspa_blob", "review_status", "disposition", "evidence", "reviewed_at"}
    if not required_overlap.issubset(set(overlap_fields)):
        raise RuntimeError(f"overlap ledger is missing required columns: {sorted(required_overlap - set(overlap_fields))}")
    prior_overlap: dict[str, dict[str, str]] = {}
    for row in prior_overlap_rows:
        if not row["path"].strip() or row["path"] in prior_overlap:
            raise RuntimeError(f"empty or duplicate overlap ledger path: {row['path']}")
        prior_overlap[row["path"]] = row
    overlaps = overlap_delta(up_paths, qa_paths, prior_overlap)

    commit_fields = ["sha", "date", "parents", "merge", "subject", "changed_paths", "changed_path_list",
                     "review_status", "decision", "disposition", "evidence", "reviewer"]
    write_tsv(out_dir / "upstream-commits.tsv", commit_fields, up_rows)
    write_tsv(out_dir / "qaspa-side-commits.tsv", commit_fields, qa_rows)
    write_tsv(out_dir / "upstream-changed-paths.tsv",
              ["status", "path", "base_blob", "head_blob"], up_paths)
    write_tsv(out_dir / "qaspa-changed-paths.tsv",
              ["status", "path", "base_blob", "head_blob"], qa_paths)
    write_tsv(out_dir / "overlap-paths.tsv",
              ["path", "upstream_status", "qaspa_status", "base_blob", "upstream_blob",
               "qaspa_blob", "review_status", "disposition", "evidence", "reviewed_at"], overlaps)

    unreviewed_commits = [
        {"side": side, **row}
        for side, rows in (("UPSTREAM", up_rows), ("QASPA", qa_rows))
        for row in rows
        if commit_needs_review(side, row)
    ]
    write_tsv(out_dir / "unreviewed-commits.tsv",
              ["side", *commit_fields], unreviewed_commits)

    unreviewed_overlaps = [
        r for r in overlaps
        if r["review_status"] not in PATH_SOURCE_REVIEW_STATUSES
        or needs_review(r["review_status"], r["disposition"], r["evidence"], r["reviewed_at"])
    ]
    snapshot = {
        "base": base,
        "upstream": upstream,
        "qaspa": qaspa,
        "base_blob_count": len(base_tree),
        "upstream_blob_count": len(upstream_tree),
        "qaspa_blob_count": len(qaspa_tree),
        "upstream_commit_count": len(upstream_commits),
        "qaspa_side_commit_count": len(qaspa_side_commits),
        "upstream_changed_path_count": len(up_paths),
        "qaspa_changed_path_count": len(qa_paths),
        "overlap_path_count": len(overlaps),
        "unreviewed_commit_count": len(unreviewed_commits),
        "unreviewed_overlap_count": len(unreviewed_overlaps),
        "upstream_decisions": dict(sorted(Counter(r["decision"] for r in up_rows).items())),
        "qaspa_decisions": dict(sorted(Counter(r["decision"] for r in qa_rows).items())),
        "commit_review_status_counts": dict(sorted(Counter(r["review_status"] for r in up_rows + qa_rows).items())),
    }
    (out_dir / "snapshot.json").write_text(json.dumps(snapshot, indent=2) + "\n", encoding="utf-8")

    problems: list[str] = []
    if args.check:
        problems.extend(validate_non_overlap_review(
            non_overlap_rows, up_paths, qa_paths, base_tree, upstream_tree, qaspa_tree
        ))
        problems.extend(validate_dependency_review(dependency_rows, set(upstream_commits)))
        problems.extend(validate_commit_metadata("UPSTREAM", up_rows, reviews))
        problems.extend(validate_commit_metadata("QASPA", qa_rows, reviews))
        problems.extend(compare_sets("UPSTREAM", set(upstream_commits),
                                     {r["sha"] for r in ledger_rows if r["side"] == "UPSTREAM"}))
        problems.extend(compare_sets("QASPA", set(qaspa_side_commits),
                                     {r["sha"] for r in ledger_rows if r["side"] == "QASPA"}))
        if unreviewed_commits:
            problems.append(f"{len(unreviewed_commits)} commit rows lack source review, a valid decision or disposition/evidence")
        if unreviewed_overlaps:
            problems.append(f"{len(unreviewed_overlaps)} overlap paths lack a reviewed disposition/evidence")
        expected_overlaps = {r["path"] for r in overlaps}
        stale_overlaps = set(prior_overlap) - expected_overlaps
        if stale_overlaps:
            problems.append(f"{len(stale_overlaps)} stale overlap ledger paths: {', '.join(sorted(stale_overlaps)[:8])}")

    if args.verify_path_manifests:
        manifest_dir = repo / "docs/plans/sync-inventory"
        for name, generated in (("upstream-changed-paths.tsv", up_paths),
                                ("qaspa-changed-paths.tsv", qa_paths)):
            _, tracked_rows = read_tsv(manifest_dir / name)
            tracked = {(r["status"], r["path"], r["base_blob"], r["head_blob"]) for r in tracked_rows}
            actual = {(r["status"], r["path"], r["base_blob"], r["head_blob"]) for r in generated}
            if tracked != actual:
                problems.append(f"{name} differs from generated Git tree delta ({len(actual - tracked)} missing, {len(tracked - actual)} stale)")
        tracked_overlap = {
            (r["path"], r["upstream_status"], r["qaspa_status"], r["base_blob"], r["upstream_blob"], r["qaspa_blob"])
            for r in prior_overlap_rows
        }
        actual_overlap = {
            (r["path"], r["upstream_status"], r["qaspa_status"], r["base_blob"], r["upstream_blob"], r["qaspa_blob"])
            for r in overlaps
        }
        if tracked_overlap != actual_overlap:
            problems.append(f"overlap-paths.tsv differs from generated Git tree overlap ({len(actual_overlap - tracked_overlap)} missing, {len(tracked_overlap - actual_overlap)} stale)")

    print(json.dumps(snapshot, indent=2))
    if problems:
        for problem in problems:
            print(f"ERROR: {problem}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

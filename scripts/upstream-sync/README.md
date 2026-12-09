# Repeatable upstream synchronization inventory

scripts/upstream-sync/refresh_inventory.py rebuilds commit ancestry and tracked-path evidence from Git. It does not make migration decisions. Existing recorded decisions and dispositions are preserved by commit SHA. Path reviews are preserved only when both delta statuses and all three source blob IDs are unchanged; new or changed sources require review.

## Requirements

- Git with full history for the selected refs
- Python 3.10+
- A working tree containing Qaspa and a fetched Rusty Kaspa remote

## Decision contract

The commit ledger requires a separate `decision` column. Upstream rows use
`PORT`, `ADAPT`, `REJECT` or `DEFER`; Qaspa-side rows use `KEEP_QASPA`, `ADAPT`,
`REJECT` or `DEFER`. The detailed `disposition` and `tests_evidence` explain the
selected action, dependencies and acceptance gates. `ADAPT` can retain an
already-present equivalent without replaying historical merge commits.

`--check` requires a source-review status (`REVIEWED_SOURCE`,
`REVIEWED_SOURCE_PATCH`, `REVIEWED_MERGE_RESOLUTION` or
`REVIEWED_SOURCE_PROVENANCE`). Unknown, scope-only and unresolved review states
fail. Unknown or wrong-side decisions also fail. New commits receive
`REVIEW_REQUIRED` for both status and decision. The diagnostic artifact retains
their rows and records decision/review counts in `snapshot.json`.

Overlap and one-sided path rows require `REVIEWED_SOURCE` or
`REVIEWED_SOURCE_PATCH`; commit-level merge or provenance methods do not satisfy
the path-source gate. `REVIEWED_SOURCE` is the general source-review marker for
bounded source-family review as well as earlier rows, with the actual scope
and limits stated in evidence.

These markers validate the completeness and structure of a decision
record, not the correctness of arbitrary prose. Reassess retained decisions
when their applicability changes, such as adding a previously absent dependency
or activating a deferred feature; source evidence may remain reusable while
the migration decision changes.

## Example

    git remote add upstream https://github.com/kaspanet/rusty-kaspa.git
    git fetch --no-tags origin master
    git fetch --no-tags upstream master

    python3 scripts/upstream-sync/refresh_inventory.py \
      --base 3be6630fea6eccc87c906b632f3cd1ec2152907a \
      --upstream 68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1 \
      --qaspa 625fba6976268fe26ec49806ab3f97ab8fdecd85 \
      --ledger docs/plans/sync-inventory/commit-review-ledger.tsv \
      --overlap-ledger docs/plans/sync-inventory/overlap-paths.tsv \
      --non-overlap-ledger docs/plans/sync-inventory/non-overlap-source-review.tsv \
      --dependency-review docs/plans/sync-inventory/dependency-refresh-review.tsv \
      --out-dir .sync-work/inventory \
      --check \
      --verify-path-manifests

## Outputs

- snapshot.json: exact refs and counts
- upstream-commits.tsv / qaspa-side-commits.tsv: commit SHA, date, parents, merge flag, changed-path count and JSON path list, plus preserved decision, disposition and source evidence
- upstream-changed-paths.tsv / qaspa-changed-paths.tsv: base/head blob inventory
- overlap-paths.tsv: both-side path overlap plus prior recorded review decision
- unreviewed-commits.tsv: new/missing decisions

## Safety rules

1. The common base must be an ancestor of both refs; otherwise the command fails.
2. The upstream ledger is base..upstream.
3. The Qaspa-side ledger is qaspa --not base --not upstream. It means commits not reachable from the pinned current upstream ref; it can include commits imported from historical/diverged upstream branches as well as Qaspa-originated commits. The ledger disposition records that provenance; do not infer authorship from this side label.
4. Merge commits remain explicit entries with every parent recorded; they are never flattened into an ambiguous patch list.
5. New commits, new overlap paths and changed overlap source evidence default to REVIEW_REQUIRED and make --check fail. Old path evidence is not reused for new blobs.
6. The script never cherry-picks, merges, pushes, edits the tracked ledger, or changes a branch.
7. Use pinned refs for reproducible reviews. Move refs only when deliberately refreshing the baseline and re-review the resulting delta.
8. Commit parents, merge flags, subjects and author dates must match Git objects. Equivalent timezone representations of an author date are accepted.
9. Unresolved decisions, blank evidence, unknown commit sides and duplicate overlap rows fail validation. An explicit DEFER decision with evidence remains valid.

Dependency decisions are checked for required fields, unique commit/crate pairs, membership in the pinned upstream history and resolved decision labels. Version comparisons and completeness of the selected dependency review remain source-review responsibilities.

Run the unit and real-Git CLI regression tests with:

    python3 -m unittest discover -s scripts/upstream-sync/tests -v

The script uses only the Python standard library. The PR #18 CI workflow checks out the event's exact source commit, runs the tests, validates the pinned 397-row ledger and uploads the generated inventory, including diagnostics when ledger validation fails.

## Implementation map integrity

The [execution map](../../docs/plans/sync-inventory/implementation-map.tsv) routes every
canonical UPSTREAM row to a package in [IMPLEMENTATION.md](../../docs/plans/sync-inventory/IMPLEMENTATION.md).
Run its separate read-only standard-library checker from the repository:

    python3 scripts/upstream-sync/check_implementation_map.py

The checker derives membership from the ledger, without hardcoding 172. It rejects
missing/duplicate/unknown SHA rows, stale decisions/review status/evidence/disposition,
unknown package/DEC headings, inconsistent handling/types, empty entry/acceptance
conditions and invalid secondary-route JSON. Hashes use the exact decoded TSV field
as UTF-8 without trimming, normalization or an added newline. `--repo` selects another
checkout; explicit `--ledger`, `--map`, `--implementation` and `--decisions` paths support
review fixtures. The same test discovery command above runs the checker regressions,
including stale-source and read-only CLI cases.

The CI workflow runs this check separately from source-tree inventory validation.
It leaves the seven generated inventory payloads unchanged. Structural consistency
does not establish semantic correctness, runtime qualification or owner approval;
update the package/decision records and execute the selected gates separately.

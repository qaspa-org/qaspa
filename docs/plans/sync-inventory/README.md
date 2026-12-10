# Qaspa / Rusty Kaspa tree inventory

> **Historical planning snapshot — 2026-12-09.** The selected synchronization was integrated by [PR #29](https://github.com/qaspa-org/qaspa/pull/29). These pinned ledgers, plans, and tools are retained for provenance and reproducibility, not as a new implementation assignment or current runtime qualification. For remaining work use [current product status](../../product/STATUS.md) and [acceptance ledger](../../product/REMAINING_WORK_LEDGER.md). Preserve current master workflow policy and existing TEST_COMMANDS.md; do not reapply old patches or promote deferred Stage A scope.

**For implementers and agents:** begin with [START_HERE.md](./START_HERE.md). It explains the decisions, reading order, first packages, preservation requirements and verification rules.

This is a source-tree snapshot manifest for migration planning. It inventories tracked Git blobs, not directories. It does not by itself prove semantic compatibility or safe porting.

- Historical common-base anchor: `3be6630fea6eccc87c906b632f3cd1ec2152907a`
- Upstream master: `68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1`
- Qaspa master: `625fba6976268fe26ec49806ab3f97ab8fdecd85`
- Previous Qaspa snapshot: `66aef64f3830a4b5bdc5431bdf27c54f59c43fca`
- Current tracked blobs: upstream 1349; Qaspa 3479
- Current complete delta: upstream 669 paths; Qaspa 2,495 paths; 141 overlaps.
- Qaspa commits after the previous snapshot: 25, with 24 endpoint paths (22 Markdown and two test files). No production/build/dependency/workflow paths changed. See [CURRENT_BASELINE](./CURRENT_BASELINE.md). The one changed overlap blob was re-reviewed; all eight one-sided bindings remain valid.

## Reconciliation documents

- [Full synchronization plan](../RUSTY_KASPA_FULL_SYNC_PLAN.md)
- [Reconciliation addendum](../RUSTY_KASPA_SYNC_RECONCILIATION.md)

PR #20 is a separate paused Qaspa implementation/change source, not an upstream commit set. Its intake and provisional package routing are specified in reconciliation addendum §18.

## Implementation handoff

- [IMPLEMENTATION.md](./IMPLEMENTATION.md): concrete first sequence, package cards, dependencies, acceptance and bounded estimates.
- [DECISIONS.md](./DECISIONS.md): DEC-01–10 crosswalk to accepted product D01–D19, remaining engineering/owner choices and start/freeze/activation boundaries.
- [TEST_COMMANDS.md](./TEST_COMMANDS.md): existing command catalog with working directories and coverage limits.
- [implementation-map.tsv](./implementation-map.tsv): one route per 172 upstream SHAs; preserves canonical decisions and names DEFER entry triggers and acceptance.

The [canonical product plan](../../product/README.md) governs accepted full B → compatible A. These instructions map the upstream work into that scope; accepted direction is distinct from frozen protocol bytes, runtime qualification and release authorization.

## Inventory files

- `upstream-changed-paths.tsv`: prior complete upstream delta relative to the common base; upstream head remains pinned.
- `qaspa-changed-paths.tsv`: complete Qaspa delta to the current pinned source, including the 20 added product files.
- `overlap-paths.tsv`: prior overlap review with post-snapshot Qaspa blob SHAs refreshed.
- `commit-review-ledger.tsv`: 397 historical commits (172 upstream-side, 225 Qaspa-side); 397 have explicit review status/disposition/evidence, 0 remain unreviewed.
- `non-overlap-source-review.tsv`: eight high-risk one-sided paths with source review; CI verifies side membership, classification and all pinned blob IDs.
- `dependency-refresh-review.tsv`: crate-by-crate decisions for the upstream HEAD dependency refresh (12 package rows) plus the separate chacha20 0.10.x applicability decision; ADAPT/KEEP/SKIP/DEFER.
- `restoration-path-review.tsv` and `restoration-review.md`: all 1,481 paths in the historical service restoration, exact blob/mode/provenance classifications, merge decomposition and explicit source/runtime limits.
- `large-import-path-review.tsv`: all 1,135 paths across the 334-path wallet sibling patch, 351-path testnet sibling patch and 450-path initial Flutter import, with exact source/baseline identities and per-path review coverage.
- `VALIDATION.md`: current goal-to-evidence map, decision/review-depth contract, qualified PR #23 runs and Qaspa feature-preservation proof.

Method: the common-base commit SHA is resolvable and verified as an ancestor of both pinned refs. The manifests reproduce the full 669/2,495-path deltas; source evidence from the earlier 372-row audit is retained and the 25 new Qaspa commits are explicitly classified. The new full-history Git workflow regenerates path deltas from the pinned common base and both pinned heads, compares them with the tracked manifests, validates the 141 overlap rows and the eight one-sided sidecar rows against exact tree blobs, and uploads a reproducible artifact. The manifests are no longer accepted solely as retained snapshots; CI must prove they match the pinned Git trees.

Limitations:
- Blob SHA changes do not prove textual conflicts.
- Same-path overlap does not prove semantic incompatibility.
- Different-path changes can interact through APIs, types, serialization and consensus.
- The full-history workflow must pass on the exact PR head and its uploaded artifact must match the tracked manifests before the inventory is mechanically qualified.

## Semantic review progress

All 172 upstream-side ledger rows at the pinned upstream ref now have explicit dispositions. Qaspa-side commit-level review is complete for the pinned 225 Qaspa-side rows. This does not mean every cross-path dependency or runtime behavior is integration-qualified; those remain covered by the package/dependency plan and staged E2E gates. The overlap ledger retains 141 previously reviewed paths.

Additional source-review decisions recorded after the initial ledger refresh:
- pre-Toccata standard-mass activation window: defer as a coherent activation bundle;
- TN10 daemon guard removal: skip as upstream-specific network policy;
- upstream package version bump: skip;
- spin 0.9.8→0.9.9: adapt dependency fix;
- MASM `.asm` package include: adapt and verify package archives;
- SECURITY.md: adapt Qaspa private reporting guidance without upstream reward promises;
- upstream HEAD dependency refresh (#1182): review 12 package changes independently; adapt URL/HTTP2/TLS patches with subsystem tests, keep the already-matching percent-encoding version, skip packages absent from Qaspa's graph, and defer native compression/concurrency updates until platform/storage tests.

The historical first implementation trial completed at PR #23 source `5042da0801103d57ec78c2809a6f781d53f27ace`: a bounded non-consensus package slice (spin dependency + MASM package include), with successful root workspace checks and verified package archives/builds on Ubuntu and Windows MSVC. The [qualification report](./VALIDATION.md) records its exact source/tree, all four completed runs and the unchanged Qaspa production-source proof. Current PR #23 source `153e6d920c9480cd6922cb526f1b5f68627626e1` incorporates master625f and requires its own four runs; their observed results are recorded in the PR body. Later runtime migration packages retain their own acceptance gates.


## Repeatable refresh tool

Use `scripts/upstream-sync/refresh_inventory.py` to rebuild commit ancestry and path manifests from pinned Git refs. It preserves commit decisions by SHA and path decisions only for identical delta statuses and base/upstream/Qaspa blob IDs. New or changed sources require review. Commit metadata is checked against Git objects; absent/unknown/wrong-side canonical decisions, scope-only review states, unresolved dispositions and duplicate/unknown ledger identities fail validation. The `Upstream Sync Inventory` workflow runs the tool with `--check --verify-path-manifests --non-overlap-ledger --dependency-review` and uploads a reproducible artifact. See [tool usage](../../../scripts/upstream-sync/README.md).

Each commit has an explicit `decision`: upstream `PORT` / `ADAPT` / `REJECT` / `DEFER`, and Qaspa-side `KEEP_QASPA` / `ADAPT` / `REJECT` / `DEFER`. The detailed disposition and evidence explain package dependencies and retained invariants. A source patch, merge-resolution review and restoration-provenance review are distinct methods; their limits are recorded instead of treating every large import as an exhaustive security audit. See the [decision and review contract](./VALIDATION.md#explicit-decisions-and-review-depth).


## Final review status

- Unique commit rows: 397 (172 upstream-side + 225 Qaspa-side).
- Classified with explicit decision/source-review status/disposition/evidence/reviewer marker: 397/397.
- Unreviewed commit rows: 0.
- Reviewed path overlaps: 141.
- First implementation trial: PR #23, Draft for maintainer review; the historical qualified slice and the refreshed-source check results are distinguished in its PR body. See [the evidence record](./VALIDATION.md#exact-source-ci-evidence).
- Repeatable refresh: scripts/upstream-sync/refresh_inventory.py. [PR #18](https://github.com/qaspa-org/qaspa/pull/18) must record the tested revision, exact-source inventory/root results and artifact digest for this ledger revision; historical earlier results do not qualify a later changed revision.


**Review independence:** the reviewer marker records the source-review pass performed while preparing this ledger. It is not an independent human APPROVED review and does not satisfy branch protection or authorize merge. PR #18 and PR #23 remain Draft for maintainer review. The paused PR #20 intake is tracked separately in reconciliation §18; its full implementation is outside this bounded trial.

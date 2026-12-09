# Migration ledger and bounded synchronization qualification

**Starting implementation:** read [START_HERE.md](./START_HERE.md) for the entry point, decision meanings, package order and execution rules. This qualification record remains the source for audit status and executed evidence.

This record defines the completed audit boundary and the evidence for the first
implementation trial. The per-revision inventory CI result, tested commit and
artifact digest are recorded in [PR #18](https://github.com/qaspa-org/qaspa/pull/18).
The [canonical product plan](../../product/README.md) governs accepted full B → compatible A. The sync package map governs selected upstream transfer and its activation/database/review gates; exact protocol definitions, runtime qualification and release approval remain separate.

## Goal-to-evidence map

| Requested result | Reviewable evidence |
|---|---|
| Complete PR #18 migration ledger | Commit ledger, overlap/one-sided/dependency sidecars, exact-revision CI and artifact comparison in PR #18. |
| Account for the whole historical 369-entry scope | Full Git ancestry reproduces 172 upstream + 197 historical Qaspa entries, extended first to 200 and now to 225 Qaspa entries at the pinned 625f baseline. |
| Decide how to handle each change | Canonical `decision`, detailed disposition and source evidence on all 397 commit rows. |
| Check subsystem dependencies | Linked package graph and source findings across consensus, database, P2P, RPC, mining and wallet. |
| Make subsequent updates repeatable | Standard-library inventory CLI, source-bound review reuse, diagnostics and real-Git regression tests. |
| Complete one bounded synchronization trial | PR #23's two selected upstream changes, real Ubuntu/Windows package verification and completed root CI. |
| Preserve Qaspa functionality | Complete trial tree comparison, no deleted baseline paths and unchanged production source, plus workspace regression results. |
| Include and pause PR #20 | Separate intake/splitting plan, Draft status and the linked PAUSED comment. |
| Make the handoff actionable | [IMPLEMENTATION](./IMPLEMENTATION.md) package cards/first sequence, [DECISIONS](./DECISIONS.md) start/freeze/activation boundaries, [TEST_COMMANDS](./TEST_COMMANDS.md) and a source-bound route for every upstream SHA in [implementation-map.tsv](./implementation-map.tsv). These plan future work; they do not claim its runtime PASS. |

## Pinned audit boundary

| Ref | Commit |
|---|---|
| Common ancestor | `3be6630fea6eccc87c906b632f3cd1ec2152907a` |
| Rusty Kaspa | `68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1` |
| Qaspa master | `625fba6976268fe26ec49806ab3f97ab8fdecd85` |

The original 369 entries were **172 upstream-side and 197 Qaspa-side commits**.
Three subsequent Qaspa commits produced 372 rows on 66aef64f. A further 25 Qaspa commits, including PR #22/#24, produce the current **397-entry ledger**: 172 upstream-side and 225 Qaspa-side. The [current baseline intake](./CURRENT_BASELINE.md) records every new SHA, endpoint change and already-present fix. Qaspa-side means membership in the
diverged history after excluding upstream ancestry; it does not assert original
Qaspa authorship for every imported historical change.

The path manifests contain 669 upstream changes, 2,495 Qaspa changes and 141
same-path overlaps. Eight additional one-sided paths have a source-review
sidecar. The dependency sidecar contains 12 package decisions for upstream
HEAD plus the separate chacha20 applicability decision.

## Explicit decisions and review depth

Each commit has a canonical `decision` in addition to its detailed `disposition`
and source evidence. These are decisions for the pinned migration baseline:

| Decision | Meaning |
|---|---|
| `PORT` | Select a bounded upstream change for direct transfer, with its stated validation gates. |
| `ADAPT` | Select Qaspa-specific reconciliation or extraction; this includes retaining an already-present equivalent without replaying its merge. |
| `REJECT` | Exclude direct replay into this baseline, for example foreign network identity, absent consumers or a superseded intermediate change. |
| `DEFER` | Keep the change with its named dependency package or unresolved protocol/product condition. |
| `KEEP_QASPA` | Preserve Qaspa-side source/history and its stated invariant; replaying old intermediate trees is unnecessary. |

`PORT`, `ADAPT`, `REJECT` and `DEFER` apply to upstream rows. Qaspa-side rows use
`KEEP_QASPA`, `ADAPT`, `REJECT` or `DEFER`. A decision selects the handling of a
change; runtime acceptance is established separately by the owning package's
tests. Rejecting replay of a historical Qaspa patch does not delete its ancestry
or discard later corrected functionality.

The final canonical action counts are:

| Side | `PORT` | `ADAPT` | `REJECT` | `DEFER` | `KEEP_QASPA` | Total |
|---|---:|---:|---:|---:|---:|---:|
| Upstream | 11 | 44 | 23 | 94 | — | 172 |
| Qaspa | — | 32 | 5 | 1 | 187 | 225 |

Selected `PORT` and `ADAPT` entries are implementation candidates with stated
gates, not a claim that all selected changes have been integrated. Only the two
upstream changes in the bounded PR #23 package have the execution qualification
recorded below.

Review status records the method actually used:

- `REVIEWED_SOURCE` / `REVIEWED_SOURCE_PATCH`: source differences, applicability and the stated tests
  or test limitations were inspected.
- `REVIEWED_MERGE_RESOLUTION`: merge ancestry and resolution differences were
  inspected, with explicit source coverage for imported children. Source already
  in the common ancestor is identified instead of counted as a new feature.
- `REVIEWED_SOURCE_PROVENANCE`: the restoration or snapshot-cleanup boundary,
  path/blob inventory, available historical references and integration changes,
  or exact source equivalence with an already-reviewed sibling were inspected.
  Unverified independent provenance and future service qualification remain
  explicit in the evidence.

The source marker identifies an audit pass; it is not an independent GitHub
`APPROVED` review. An inventory-only `REVIEWED_SCOPE` marker cannot satisfy the
commit validation gate. `REVIEWED_SOURCE` is the general source-review marker
used for bounded source-family review as well as earlier rows; their evidence
states the actual scope and limits.
Overlap and one-sided path sidecars accept only `REVIEWED_SOURCE` or
`REVIEWED_SOURCE_PATCH`, so a commit-level provenance or merge marker cannot
substitute for their source review.

| Review method | Upstream | Qaspa | Total |
|---|---:|---:|---:|
| `REVIEWED_SOURCE_PATCH` | 152 | 181 | 333 |
| `REVIEWED_SOURCE` | 0 | 34 | 34 |
| `REVIEWED_MERGE_RESOLUTION` | 20 | 6 | 26 |
| `REVIEWED_SOURCE_PROVENANCE` | 0 | 4 | 4 |
| **Total** | **172** | **225** | **397** |

The [restoration review](./restoration-review.md) and its complete
[1,481-path manifest](./restoration-path-review.tsv) make the provenance method
reviewable: 191 paths match preserved component reference blobs, 150 differ
from those references, 1,125 lack separate history in the restoration manifest,
and 15 are root integration changes. The complete restoration path set and all
restored/reviewed blob IDs and modes were independently checked against Git.
The restoration manifest retains its reviewed 66aef64f source identity. At current
625fba69, the restored component paths retain that state; the root README change
is separately covered by CURRENT_BASELINE. The manifest explicitly distinguishes
entrypoint/configuration reading from inventory-only coverage;
unknown provenance and service runtime gates are retained as follow-up work.

Large historical patches were checked against complete local Git path lists,
including generated artifacts. For example, `f4bd76e0` and `3be18186` have the
same parent and tree: their shared patch changes 46 paths and deletes 288
generated files. The ledger records direct authored-source review once and
exact sibling equivalence separately; the two commits remain distinct ancestry
entries. Generated-file inventory is not presented as a manual audit of every
generated line. The [large-import manifest](./large-import-path-review.tsv)
records all 1,135 paths across three unique historical deltas (334, 351 and
450 paths), with source/baseline blob and mode identities and the actual
per-path review method. Equivalent sibling commits reference the same delta
instead of pretending to introduce a second implementation phase.

The 25 new Qaspa rows add 21 KEEP_QASPA and 4 ADAPT decisions. Their methods are
18 source-patch, 3 bounded source-family and 4 merge-resolution reviews. The large
intermediate product-document bundles explicitly distinguish full path/hunk
inventory and selected contract review from exhaustive line/security review.
All prior decisions/provenance remain intact. The updated upstream 530402be evidence
records partial readiness equivalence; its canonical PORT remains unchanged.
Only one overlap blob/evidence row changed; 140 overlaps and all 8 one-sided source
bindings retain their previous bytes. The product plan changes no runtime source.

## Dependency and feature-preservation contract

The reconciliation addendum's [cross-package dependency graph](../RUSTY_KASPA_SYNC_RECONCILIATION.md#26-cross-package-dependency-graph-and-qaspa-feature-preservation-contract)
covers consensus/DAA/mass, database/IBD, P2P/header encoding, RPC/client
serialization, mining/Stratum and wallet/ML-DSA/stealth. It records both ordering
and package-specific acceptance criteria. The overlap ledger binds the
decisions to exact base/upstream/Qaspa blobs.

Consensus activation, transaction versions, covenant opcodes, lane/SMT state,
database migrations and their RPC/wallet encodings remain coupled packages.
In particular, the Qaspa ML-DSA opcode allocation must be reconciled with the
upstream opcode map before any script-engine migration. Network identity,
genesis, economics and Qaspa-specific wallet, privacy and service source remain
preservation requirements.

## Completed implementation trial: PR #23

[PR #23](https://github.com/qaspa-org/qaspa/pull/23) adapts exactly these upstream
changes:

- `91888a4a25ddeb941124ceaa05d7357fe72fe3d5`: spin 0.9.8 to 0.9.9.
- `24854ef83998a6da29f4012fb6d2a8e225685702`: include MASM sources in crate archives.

The other publication changes in `91888a4a` have separate ledger decisions:
defer the perf-monitor package transition and broader archive globs; exclude
metadata for the upstream-only rocknroll crate. The trial extracts the selected
spin fix and MASM packaging change without importing those unrelated changes.

### Current-base refresh at 153e6d92

Current PR23 source: `153e6d920c9480cd6922cb526f1b5f68627626e1`; tree
`c9e8dc66e434e9d34e9a65218c1e55d55c29a801`. Its ordered parents are the historical
qualified trial 5042da08 and current master 625fba69. Local and published Git trees
match. Against 625f, exactly three paths differ: Cargo.toml, Cargo.lock and the
focused workflow (+102/−2). All production and test source matches current master;
the ML-DSA fixture repair is already present there.

Current-source runs are [focused PR 47578788774](https://github.com/qaspa-org/qaspa/actions/runs/47578788774),
[focused push 47578784342](https://github.com/qaspa-org/qaspa/actions/runs/47578784342),
[root PR 47578788761](https://github.com/qaspa-org/qaspa/actions/runs/47578788761) and
[root push 47578784320](https://github.com/qaspa-org/qaspa/actions/runs/47578784320).
Their inspected final results, actual checkout/test-merge and evidence are recorded
in [PR #23](https://github.com/qaspa-org/qaspa/pull/23). The historical results below
are retained for their exact source and are not substituted for new runs.

### Historical completed qualification at 5042da08

Qualified historical Qaspa source: `5042da0801103d57ec78c2809a6f781d53f27ace`.
Source tree: `7b2e8da8041b3e299165fc5ba5c2cca916e7f62f`.
The historical PR test merge `d823862ecdf78b870f9ed22637df733ead4f3fcb` has Qaspa base `66aef64f3830a4b5bdc5431bdf27c54f59c43fca` and this trial commit as parents, and has the same source tree.

The historical complete difference from base 66aef64f contains four paths:

| Path | Change and purpose |
|---|---|
| `Cargo.lock` | spin version/checksum only; retain the existing `lock_api` dependency edge. |
| `Cargo.toml` | Add `src/**/*.asm` to the workspace package inclusion list. |
| `.github/workflows/upstream-sync-package-trial.yml` | Verify locked resolution, real archives and builds on Ubuntu and Windows MSVC. |
| `crypto/txscript/tests/mldsa_transactions_e2e.rs` | Restore the intended fee declaration accidentally embedded in a comment and apply Rust 1.93 formatting. Assertions are retained. |

The focused workflow uses locked Cargo metadata, packages both `kaspa-utils` and
`kaspa-hashes` with default verification enabled, checks the MASM archive member
against the checkout bytes, and runs all four hashes crate tests. Cargo's local
package workspace handles the unpublished utils version. No package publication
or verification bypass is involved.

### Exact-source CI evidence

| Run | Event / checks | Result |
|---|---|---|
| [47554480419](https://github.com/qaspa-org/qaspa/actions/runs/47554480419) | PR package trial, Ubuntu and Windows | 2/2 jobs success |
| [47554476391](https://github.com/qaspa-org/qaspa/actions/runs/47554476391) | Push package trial, Ubuntu and Windows | 2/2 jobs success |
| [47554480458](https://github.com/qaspa-org/qaspa/actions/runs/47554480458) | PR root Tests | 8/8 jobs success |
| [47554476344](https://github.com/qaspa-org/qaspa/actions/runs/47554476344) | Push root Tests | 8/8 jobs success |

All four completed on their first attempt for the qualified source. Earlier
failed revisions remain historical failures and are not counted as passes.

Both root Test Suite logs confirm:

- Workspace nextest: **1,059 passed, 0 failed, 26 skipped**, across 81 binaries.
- Workspace doctests: **18 passed, 0 failed, 16 ignored**.
- Hashes without assembly, including benches: **29 passed, 0 failed**.
- The separate no-assembly doctest command succeeded and contained zero tests.
- Devnet preallocation build, workspace documentation and four KIP10 scenarios
  completed successfully.

The root workflows also passed Rust 1.93 formatting and Clippy, four musl binary
builds, WASM SDK build/artifact upload, and 14 WASM/Node tests; one WASM doctest
was ignored. Their optional LLVM 15 setup step encountered the pre-existing apt
failure allowed by the workflow, while the actual WASM tests completed and
passed. The step warning is not represented as successful LLVM installation.

The repaired ML-DSA transaction test is still marked ignored by its existing
harness. Compilation of that file is verified; its individual runtime execution
is not claimed by the workspace result.

### Qaspa preservation proof for the trial

The baseline has 3,459 tracked blobs. Of those, **3,456 paths retain identical
mode and blob IDs** in the trial. The other three baseline paths are the two
Cargo files and the test fixture listed above. One new focused workflow brings
the trial total to 3,460. **No baseline path is deleted.**

Thus all existing production source for ML-DSA, master/delegation accounts,
stealth, network identity/economics, priority fees, Testnet Controller, miner
agent, UI and restored services is byte-for-byte preserved. The locked dependency
change is exercised by the root and package suites. This preservation evidence
does not qualify every existing service or deferred consensus feature for a
production launch.

## Reproducing and extending the ledger

Run the [inventory command and tests](../../../scripts/upstream-sync/README.md)
against full Git history. CI checks exact commit membership/parents/metadata,
decisions, review evidence and the pinned source manifests, then uploads seven
deterministic files. Compare those generated files with the local result for the
same ledger revision and record the CI artifact digest in PR #18.

The validator rejects absent/unknown/wrong-side decisions, unknown or scope-only
commit review states, non-source path review states, missing evidence, duplicate identities and stale source
manifests. New commit decisions are `REVIEW_REQUIRED`; existing decisions are
preserved by SHA. Path evidence is preserved only when both delta statuses and
all three source blob IDs are unchanged.

For a future update, pin the new refs, regenerate the inventories, review the
new/changed set and re-evaluate applicability conditions of retained decisions.
For example, adopting a previously absent verifier or consensus feature changes
the relevance of its formerly rejected or deferred patches. Reuse existing
source evidence where valid; do not infer integration qualification from an
unchanged SHA or a similar commit subject.

## PR #20 remains paused

PR #20 is Draft at `30b16d0f6f046d64e62fb3314b1798cad66faa85`. Its explicit
[PAUSED status comment](https://github.com/qaspa-org/qaspa/pull/20#issuecomment-7439899762)
remains in place. The [intake plan](../RUSTY_KASPA_SYNC_RECONCILIATION.md#18-pr-20-intake--paused-implementation-branch-not-an-upstream-commit-set)
separates upstream candidates, Qaspa crypto/security changes and restored-service
work. Its exact commit/path classification and scope split are prerequisites to
resuming that separate branch. Its commits are not added to the 172-entry
upstream history, and its current CI is not substituted for PR #23's results.

PR #18 and PR #23 retain their Draft review state. Merging either PR remains
subject to its independent review and repository approval rules. This audit and
bounded trial do not authorize the later full migration or network activation.

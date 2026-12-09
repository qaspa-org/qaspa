# Qaspa upstream synchronization history and operating ledger

**Status:** living, append-only integration journal  
**Last verified snapshot:** 8 December 2026 (UTC); pre-refresh master snapshot b05c9b9bad8af962d68b2d34cfc166181476e6a1 (812 ahead / 172 behind).  
**Repository:** qaspa-org/qaspa  
**Upstream:** kaspanet/rusty-kaspa

This journal records what was synchronized, adapted, retained, deferred or rejected; when it happened; the exact source and Qaspa commits/trees; how the result was qualified; and what remains open. It is the readable chronology and navigation point, not a replacement for the row-level inventory. Keep historical entries immutable: append a correction or a new snapshot instead of silently rewriting old decisions.

## 1. Current verified snapshot

| Item | Exact ref | Meaning |
|---|---|---|
| Common Git ancestor | 3be6630fea6eccc87c906b632f3cd1ec2152907a | Common base used by the pinned source inventory; 6 April 2026 |
| Upstream master snapshot | 68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1 | Upstream master at the 8 December 2026 comparison; commit dated 29 November 2026 |
| Qaspa inventory baseline | 625fba6976268fe26ec49806ab3f97ab8fdecd85 | Qaspa source baseline used by the full 172-commit inventory; merged 5 December 2026 |
| Sync plan source | 84297986a9921ccee03f4c43b63e17163b10506a | Pinned full synchronization plan and canonical decision inventory |
| Current PR #18 plan/ledger branch head | a52f6364b0dd8d41c0a3b7a31f6095bbe63534ac | Latest inspected plan/ledger branch head; PR #18 remains Draft and is not merged into master |
| Final Sync #29 source head | 0ac74c4309c040119a25bb30437275b64126687f | Exact source parent used by the Sync merge |
| Sync #29 merge commit | 9997a346e848ca256df853244f53c9aaf878c8c7 | Normal two-parent merge into Qaspa master, 8 December 2026 03:52:05 UTC |
| Qaspa source snapshot before journal docs | ae341d771216d7c165e356e673a3cf06b1b9cdfa | Master after Core #33; exact source snapshot used for the original 799-ahead / 172-behind comparison |
| Intermediate Qaspa comparison snapshot | a5a8d75fdceb4a370dceeb27ea4727299ba46820 | Master after three documentation-only journal commits; 802 ahead / 172 behind |
| Previous verified comparison snapshot | fb03ba10040549a16b2e8a035258b73bedd04b90 | Master at 8 December 2026 12:32:45 UTC; 807 ahead / 172 behind; superseded by the b05c9b9 snapshot below |
| Latest verified comparison snapshot before this journal refresh | b05c9b9bad8af962d68b2d34cfc166181476e6a1 | Master at 8 December 2026 12:38:26 UTC; 812 ahead / 172 behind; compare base upstream 68cf8a51 and head master; merge-base 3be6630 |

The pinned inventory contains **172 upstream commits** and **225 Qaspa-side commits**: 397 commit-ledger rows total. Its path comparison records 669 upstream-side changed paths, 2,495 Qaspa-side changed paths and 141 overlapping paths. All 172 upstream-side commits have explicit decisions; all 225 Qaspa-side rows have commit-level review; the inventory reports zero unreviewed commit rows and zero unresolved overlap rows. These are structural/source-review results, not proof that every possible runtime behavior or deferred change has been implemented.

### Why GitHub shows divergent ahead/behind counters

At the source snapshot immediately before this journal was added, GitHub compared Qaspa master **ae341d771216d7c165e356e673a3cf06b1b9cdfa** with upstream and reported **799 ahead / 172 behind**. The journal then added three documentation-only commits:
- **4d25bfee1c38f7845beefcf1374832b3da14fea4** — create this synchronization history document.
- **8637c6b2d6e921886ff0a428152384c03b9fbad1** — add its link to the execution README.
- **a5a8d75fdceb4a370dceeb27ea4727299ba46820** — expand the journal with the complete plan/sidecar links and current comparison details.

At Qaspa master **a5a8d75fdceb4a370dceeb27ea4727299ba46820**, a fresh comparison reports **802 ahead / 172 behind**. The three extra ahead commits since ae341d are documentation-only; none changes runtime source. The behind count and upstream source pin have not changed. This is a frozen comparison snapshot; always fetch live refs for the next refresh because this journal itself may receive later documentation-only updates.

At the latest verified Qaspa master **fb03ba10040549a16b2e8a035258b73bedd04b90** (8 December 2026 12:32:45 UTC), a fresh comparison reports **807 ahead / 172 behind**. The five commits after a5a8d75 — `901ad948`, `cb780188`, `1b985256`, `1c33c5d1` and `fb03ba10` — only update this journal, add the PR #29 commit snapshot, add the source-to-target provenance crosswalk, and link those records from the execution README. They do not change runtime source. The next refresh must still fetch live master and upstream refs rather than reuse this documentation snapshot.

- Common ancestor: **3be6630fea6eccc87c906b632f3cd1ec2152907a**.
- Upstream head: **68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1**.
- Qaspa source snapshot for the original 799/172 comparison: **ae341d771216d7c165e356e673a3cf06b1b9cdfa**.
- Qaspa master at the 802/172 comparison: **a5a8d75fdceb4a370dceeb27ea4727299ba46820**.
- Latest verified Qaspa comparison (807/172): **fb03ba10040549a16b2e8a035258b73bedd04b90**.

These are Git ancestry counts, not a code-completion score. A Qaspa adaptation can implement the intent of an upstream commit under a new Qaspa SHA; Git still counts the original upstream SHA as absent from Qaspa ancestry. The ahead count (812 at the latest recorded pre-refresh snapshot) includes fork-specific and documentation history, not 812 unreviewed upstream changes.

**Do not make these numbers zero with a wholesale upstream merge, an `ours` merge, or history rewriting.** That could mark DEFER/REJECT commits as ancestors without applying or validating their changes. The intended success measure is a refreshed, reviewed commit/path inventory plus explicit implementation mapping and tests—not cosmetically aligned ahead/behind counters.

## 2. Decision vocabulary — preserve these meanings

The pinned 172-row implementation map uses four canonical decisions:

| Decision | Count | Meaning and required handling |
|---|---:|---|
| **PORT** | 11 | A selected upstream change is applicable to Qaspa. Port the relevant behavior, inspect dependencies and run the specified regressions. A matching patch still needs Qaspa-side review. |
| **ADAPT** | 44 | The upstream idea or selected hunks are applicable but must be adapted to Qaspa contracts, architecture, consumers or compatibility requirements. Some rows explicitly say retain/no replay because an equivalent is already present. |
| **DEFER** | 94 | **Отложено на будущее.** The change was reviewed and deliberately not included in this synchronization scope. Its implementation-map row records a package, prerequisites and/or an entry trigger for reconsideration. When the trigger occurs, re-read current Qaspa and upstream source, re-check dependencies and assign a bounded future scope. The trigger does not automatically promote or merge the change. DEFER is not rejection, but it is also not completed implementation. |
| **REJECT** | 23 | The direct upstream patch is excluded from the pinned Qaspa baseline for the recorded reason. Reconsider only if new evidence or changed applicability justifies an explicit new decision. REJECT is not a blanket claim that the upstream feature is bad in every context. |

The selected implementation scope was **55 PORT + ADAPT rows**. The execution plan subdivides that scope into **34 implement** and **21 retain**. “Retain” is an implementation disposition, not a fifth canonical upstream decision: the required equivalent already exists in Qaspa, so a duplicate patch is not wanted; the row still needs its stated evidence.

Therefore:
- Sync #29 was scoped to the selected 55 rows.
- The 94 DEFER rows remain a future-review backlog, with triggers preserved in the implementation map.
- The 23 REJECT rows remain excluded from direct replay on this baseline.
- Classification of all 172 rows does not mean all 172 were ported.
- Do not silently reclassify an unfinished selected PORT/ADAPT row as DEFER or REJECT just to close a task.

## 3. Canonical inventory and source-of-truth documents

The detailed inventory is maintained on the current Draft PR #18 branch at exact head **a52f6364b0dd8d41c0a3b7a31f6095bbe63534ac**. PR #18 is not merged, so these pinned links intentionally point to that exact branch commit rather than implying the files are already in master.

- [PR #18 — full synchronization plan and inventory](https://github.com/qaspa-org/qaspa/pull/18)
- [Full Rusty Kaspa synchronization plan](https://github.com/qaspa-org/qaspa/blob/a52f6364b0dd8d41c0a3b7a31f6095bbe63534ac/docs/plans/RUSTY_KASPA_FULL_SYNC_PLAN.md)
- [Rusty Kaspa synchronization reconciliation](https://github.com/qaspa-org/qaspa/blob/a52f6364b0dd8d41c0a3b7a31f6095bbe63534ac/docs/plans/RUSTY_KASPA_SYNC_RECONCILIATION.md)
- [Inventory README](https://github.com/qaspa-org/qaspa/blob/a52f6364b0dd8d41c0a3b7a31f6095bbe63534ac/docs/plans/sync-inventory/README.md)
- [START_HERE — source baseline, decision meanings and operating sequence](https://github.com/qaspa-org/qaspa/blob/a52f6364b0dd8d41c0a3b7a31f6095bbe63534ac/docs/plans/sync-inventory/START_HERE.md)
- [CURRENT_BASELINE — Qaspa-side changes since the prior inventory snapshot](https://github.com/qaspa-org/qaspa/blob/a52f6364b0dd8d41c0a3b7a31f6095bbe63534ac/docs/plans/sync-inventory/CURRENT_BASELINE.md)
- [DECISIONS — decision definitions and crosswalk](https://github.com/qaspa-org/qaspa/blob/a52f6364b0dd8d41c0a3b7a31f6095bbe63534ac/docs/plans/sync-inventory/DECISIONS.md)
- [IMPLEMENTATION — 172 upstream SHAs, package routes, prerequisites and acceptance](https://github.com/qaspa-org/qaspa/blob/a52f6364b0dd8d41c0a3b7a31f6095bbe63534ac/docs/plans/sync-inventory/IMPLEMENTATION.md)
- [Commit review ledger — 397 commit rows and their decisions/evidence](https://github.com/qaspa-org/qaspa/blob/a52f6364b0dd8d41c0a3b7a31f6095bbe63534ac/docs/plans/sync-inventory/commit-review-ledger.tsv)
- [Implementation map — one route per upstream SHA](https://github.com/qaspa-org/qaspa/blob/a52f6364b0dd8d41c0a3b7a31f6095bbe63534ac/docs/plans/sync-inventory/implementation-map.tsv)
- [PR #29 target-side commit history — 223 PR commits plus merge](UPSTREAM_SYNC_PR29_COMMITS.tsv)
- [55-row source-to-target provenance crosswalk](UPSTREAM_SYNC_SOURCE_TARGET_CROSSWALK.tsv)
- [VALIDATION — inventory, review-depth contract and exact-source evidence](https://github.com/qaspa-org/qaspa/blob/a52f6364b0dd8d41c0a3b7a31f6095bbe63534ac/docs/plans/sync-inventory/VALIDATION.md)
- [TEST_COMMANDS — selected regression commands and their limits](https://github.com/qaspa-org/qaspa/blob/a52f6364b0dd8d41c0a3b7a31f6095bbe63534ac/docs/plans/sync-inventory/TEST_COMMANDS.md)
- [Dependency refresh review](https://github.com/qaspa-org/qaspa/blob/a52f6364b0dd8d41c0a3b7a31f6095bbe63534ac/docs/plans/sync-inventory/dependency-refresh-review.tsv)
- [Large import-path review](https://github.com/qaspa-org/qaspa/blob/a52f6364b0dd8d41c0a3b7a31f6095bbe63534ac/docs/plans/sync-inventory/large-import-path-review.tsv)
- [Non-overlap source review](https://github.com/qaspa-org/qaspa/blob/a52f6364b0dd8d41c0a3b7a31f6095bbe63534ac/docs/plans/sync-inventory/non-overlap-source-review.tsv)
- [Restoration-path review](https://github.com/qaspa-org/qaspa/blob/a52f6364b0dd8d41c0a3b7a31f6095bbe63534ac/docs/plans/sync-inventory/restoration-path-review.tsv)
- [Restoration review notes](https://github.com/qaspa-org/qaspa/blob/a52f6364b0dd8d41c0a3b7a31f6095bbe63534ac/docs/plans/sync-inventory/restoration-review.md)
- [Overlap paths](https://github.com/qaspa-org/qaspa/blob/a52f6364b0dd8d41c0a3b7a31f6095bbe63534ac/docs/plans/sync-inventory/overlap-paths.tsv)
- [Qaspa changed paths](https://github.com/qaspa-org/qaspa/blob/a52f6364b0dd8d41c0a3b7a31f6095bbe63534ac/docs/plans/sync-inventory/qaspa-changed-paths.tsv)
- [Upstream changed paths](https://github.com/qaspa-org/qaspa/blob/a52f6364b0dd8d41c0a3b7a31f6095bbe63534ac/docs/plans/sync-inventory/upstream-changed-paths.tsv)

The commit 84297986a9921ccee03f4c43b63e17163b10506a itself was a documentation scope clarification relative to its parent (+112/−38 across two existing documents); that single commit did not change the inventory, ledger, map, tooling or workflows. Do not confuse that commit with the later full PR #18 branch delta: compare 84297986...a52f6364 reports **28 commits ahead** and changes in **eight workflow files**; the canonical inventory, 397-row ledger, 172-row map and path sidecars are unchanged across that interval.

At this verification, PR #18 remains open Draft at [a52f6364b0dd8d41c0a3b7a31f6095bbe63534ac](https://github.com/qaspa-org/qaspa/commit/a52f6364b0dd8d41c0a3b7a31f6095bbe63534ac). Compared with current master [b05c9b9bad8af962d68b2d34cfc166181476e6a1](https://github.com/qaspa-org/qaspa/commit/b05c9b9bad8af962d68b2d34cfc166181476e6a1), it is **525 commits ahead / 587 behind**, has 32 changed files and GitHub reports mergeable=false. It is the planning/inventory PR, not a code parent to Sync #29. Do not merge or rebase it wholesale; any future reconciliation must preserve its canonical inventory/tooling while reconciling generic CI with current master and the actual #29 integration.

Exact-head evidence for a52f6364: [Upstream Sync Inventory run 47908958168](https://github.com/qaspa-org/qaspa/actions/runs/47908958168) completed **1/1 SUCCESS**. Its log checked out the exact a52f6364 head, ran **34 tests**, validated the 172-row implementation map (11 PORT / 44 ADAPT / 94 DEFER / 23 REJECT), and uploaded artifact **16102096701** (450,113 bytes; ZIP SHA256 5fa63bd58925ebe68241f3a7bb2c646454feda947a32d64414b48a3f430cc877). The independently re-read branch files contain 397 unique ledger rows (172 upstream + 225 Qaspa), 172 unique implementation-map rows and 141 overlap rows. [Root Tests run 47908957651](https://github.com/qaspa-org/qaspa/actions/runs/47908957651) completed **8/8 SUCCESS**, but its log tested synthetic merge candidate 62b5c0d23c2f8f4b3fe61ac302d852895517968d against then-base 7a9428a045852a7a86628384764477bbd621f857, not current master b05c9b9; it is not evidence that PR #18 is mergeable against current master. Services API 47908957874, Services Explorer 47908957533, Services Python 47908957621 and Cancel Stale 47908958101 also completed successfully. The inventory result is structural consistency, not runtime synchronization qualification, merge readiness or owner approval.

The inventory's detailed source pins remain common base 3be6630, upstream 68cf8a51 and Qaspa baseline 625fba69.

The inventory README records that the earlier snapshot 66aef64f had 172 upstream and 200 Qaspa-side rows (372 total); the refresh to Qaspa baseline 625fba69 added 25 Qaspa-side commits, including intervening Qaspa PR history, resulting in 225 Qaspa-side rows (397 total). The 25-commit endpoint delta was 24 paths (22 Markdown and two test files); the inventory review found no production-source, build, dependency or workflow paths in that particular delta. Exact blobs and path manifests are recorded in CURRENT_BASELINE and the TSVs.

The 8 December 12:38 UTC master snapshot b05c9b9bad8af962d68b2d34cfc166181476e6a1 supersedes the earlier fb03ba10 comparison: 68cf8a51... → master reports **812 ahead / 172 behind**, with common ancestor 3be6630fea6eccc87c906b632f3cd1ec2152907a. The five commits after fb03ba10 (032a485d, 7c976eed, 1e79d434, 464c4f9a, b05c9b9b) are documented in §4.5; their combined delta is limited to docs/product/README.md, this execution README, this history file and the source-target crosswalk. No runtime source, manifest, lockfile or workflow path changed in that five-commit interval. This is the verified pre-refresh snapshot; this journal update itself is another documentation-only commit, so the next comparison must use live refs rather than reusing 812/172.

The full inventory also contains source-path, overlap, non-overlap, restoration-path and large-import review sidecars. These record review coverage and its limits; a structural path review is not an exhaustive security audit or a substitute for runtime qualification.

## 4. Synchronization event history

### 4.1 Pinned baseline and inventory — 5–6 December 2026

- Common ancestor: 3be6630fea6eccc87c906b632f3cd1ec2152907a.
- Upstream snapshot: 68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1.
- Qaspa source baseline: 625fba6976268fe26ec49806ab3f97ab8fdecd85.
- Full source review: 172 upstream commits and 225 Qaspa-side commits; 397 rows, 141 overlapping paths, zero unreviewed commit/overlap rows in the pinned inventory.
- Canonical plan commit: 84297986a9921ccee03f4c43b63e17163b10506a (6 December 2026).
- Current detailed-plan branch head: a52f6364b0dd8d41c0a3b7a31f6095bbe63534ac (8 December 2026); PR #18 remains Draft.

The inventory is a decision and routing baseline. It is not an instruction to merge all 172 upstream commits. The full implementation plan bounds Sync #29 to the selected 55 PORT/ADAPT rows, with 34 implement and 21 retain.

### 4.2 Bounded packaging trial — PR #23, 5 December 2026

The first executable trial was deliberately narrow and non-consensus:

| Upstream source | Qaspa integration commit | Change |
|---|---|---|
| 91888a4a25ddeb941124ceaa05d7357fe72fe3d5 | 886d3789d97ea707bf954225b274897efa3c59ee | spin 0.9.8 → fixed 0.9.9, preserving Qaspa's lock_api dependency edge |
| 24854ef83998a6da29f4012fb6d2a8e225685702 | 37a7c127821625dec637649a440db9e86460ae95 | Include the MASM assembly source in the kaspa-hashes crate archive |

The trial also added package/archive verification and platform-specific checks. Its qualified source was **153e6d920c9480cd6922cb526f1b5f68627626e1**, tree **c9e8dc66e434e9d34e9a65218c1e55d55c29a801**, a normal two-parent integration of the bounded trial and Qaspa baseline 625fba69.

Exact-source qualification at 153e6d92:
- [Focused package trial — PR, run 47578788774](https://github.com/qaspa-org/qaspa/actions/runs/47578788774): 2/2 Ubuntu and Windows MSVC jobs successful.
- [Focused package trial — push, run 47578784342](https://github.com/qaspa-org/qaspa/actions/runs/47578784342): 2/2 successful.
- [Root Tests — PR, run 47578788761](https://github.com/qaspa-org/qaspa/actions/runs/47578788761): 8/8 jobs successful.
- [Root Tests — push, run 47578784320](https://github.com/qaspa-org/qaspa/actions/runs/47578784320): 8/8 jobs successful.

These 20/20 job results qualify the exact 153e6d92 source, not every later PR #23 commit. PR #23's current head is 6a00f47ec3319b9d399f50a34a472e87550d8665 and remains Draft; it contains later stale-workflow cleanup/CI maintenance evolution. Do not describe the entire current PR #23 branch as merged merely because its original spin/MASM trial commits were included in the Sync integration.

### 4.3 Selected synchronization integration — PR #29, 6–8 December 2026

- Integration PR: [#29 — selected PORT/ADAPT integration](https://github.com/qaspa-org/qaspa/pull/29).
- Final integration head: **0ac74c4309c040119a25bb30437275b64126687f**, 8 December 2026 02:07 UTC.
- Merge commit: **9997a346e848ca256df853244f53c9aaf878c8c7**, 8 December 2026 03:52:05 UTC.
- Merge parents, in order: pre-merge master **3893717a2f8b0605ec6f8f332f17432ff3b45496** and Sync head **0ac74c4309c040119a25bb30437275b64126687f**.
- Merge tree: **d9cdccbcf39791f2bbc24ecbcd0c8acaf9c78f36**.
- Merge method: normal two-parent merge commit; no squash and no force-push.
- [Complete PR #29 commit history](https://github.com/qaspa-org/qaspa/pull/29/commits).

The final integration retained the selected 55-row scope. The pinned implementation map records each upstream SHA's canonical decision, package, handling, prerequisites, acceptance and evidence digests; the commit-review ledger separately records 172 upstream-side and 225 Qaspa-side commits with their review dispositions. **Neither file has a structured one-to-one upstream-SHA → Qaspa-implementation-SHA column.** The [PR #29 target-side commit snapshot](UPSTREAM_SYNC_PR29_COMMITS.tsv) freezes all 223 PR commits in GitHub's returned order plus the merge commit. The [55-row source-to-target provenance crosswalk](UPSTREAM_SYNC_SOURCE_TARGET_CROSSWALK.tsv) records only explicit references found in PR #29 commit messages or the PR #23 handoff: 32/34 selected implement rows have at least one explicit target SHA (29 source-SHA references in target commit messages plus three patch-level path/hunk matches); one retain row has a target test/compatibility reference; two aggregate merge rows are not replayed as units and have no one-to-one target SHA; and 20 retain rows have no new implementation commit by design. The crosswalk is provenance evidence, not proof that every source hunk was fully ported or that a target commit implements the entire source patch. Unmapped rows remain visible; do not infer target SHAs from similar subjects or dates.

Notable selected implementation areas include:
- spin and MASM packaging compatibility;
- Rust/WASM wallet and SDK API compatibility;
- RPC JSON compatibility and reward attribution;
- consensus compressed-parent, mempool and pruning guards;
- database version refusal and archival-flag persistence;
- gRPC TLS provider/transport compatibility;
- bridge metrics/history behavior and shutdown/lifecycle fixes;
- build-info behavior for detached HEAD, packed refs and worktrees;
- selected regression fixtures and exact consumer qualification.

Exact final-source checks on Sync head 0ac74c43:
- [Tests run 47968235688](https://github.com/qaspa-org/qaspa/actions/runs/47968235688): **8/8 jobs successful**.
- [Upstream Sync Package Trial run 47968235347](https://github.com/qaspa-org/qaspa/actions/runs/47968235347): **7/7 jobs successful**, including Linux/Windows package verification, Rust 1.88 workspace/MSRV, macOS/Windows TLS, ML-DSA/airgap and SDK/pool contracts.
- [ML-DSA E2E run 47968235371](https://github.com/qaspa-org/qaspa/actions/runs/47968235371): four jobs successful; the nightly fuzz job was **skipped** and is not counted as PASS.
- The final review recorded ten resolved review threads. The owner explicitly waived an independent APPROVED review for Sync #29 only; this was a PR-specific owner decision, not a general review-policy change. No branch-protection or required-check bypass was made.

Post-merge verification:
- [Master push Tests run 47982141812](https://github.com/qaspa-org/qaspa/actions/runs/47982141812), exact merge SHA 9997a346: **8/8 jobs successful**.

The later Core #33 merge advanced Qaspa master to **ae341d771216d7c165e356e673a3cf06b1b9cdfa**. That is a downstream Qaspa product integration after Sync #29; it does not change the historical identity of the Sync #29 merge commit or imply a new upstream refresh. The subsequent journal commits 4d25bfee, 8637c6b2 and a5a8d75f were documentation-only at the time of that earlier snapshot. The a5a8d75f comparison is historical; the later Core and journal-only snapshots are recorded in §§4.4–4.5.


### 4.4 Downstream Qaspa Core integration after Sync #29 — PR #33, 8 December 2026

PR #33 was a Qaspa-owned Stage B Core implementation integrated **after** Sync #29. It is not an additional upstream import and does not change any of the 172 upstream decision rows or the identity of the Sync #29 merge.

- Exact Core PR head: **edf11b78c610f46799d4e37350f119c9a241c182**.
- Actual master merge commit: [**ae341d771216d7c165e356e673a3cf06b1b9cdfa**](https://github.com/qaspa-org/qaspa/commit/ae341d771216d7c165e356e673a3cf06b1b9cdfa).
- Ordered parents: Sync #29 merge **9997a346e848ca256df853244f53c9aaf878c8c7**, then Core head **edf11b78c610f46799d4e37350f119c9a241c182**.
- Actual master tree: **442c0c6fa4e8c86061562c7a9f6bdbe2cb71b636**. The exact synthetic candidate **e055e18a3b344146735d91b7732a15075cd41574** has the same tree, so the pre-merge package trial is valid for the identical source tree.
- [PR #33](https://github.com/qaspa-org/qaspa/pull/33) was merged normally; no upstream SHA or Sync #29 mapping was rewritten.

Actual post-merge evidence:
- [Master Tests run 48046131347](https://github.com/qaspa-org/qaspa/actions/runs/48046131347): **8/8 jobs PASS**; Test Suite **1,185/1,185 executed tests passed, 0 failed, 27 skipped**; no-ASM **29/29 PASS**. The real two-node PQ payment/relay/spend test passed.
- [PQ native run 48046131197](https://github.com/qaspa-org/qaspa/actions/runs/48046131197): **134 tests, 0 failed, 0 ignored** across 14 result groups; real two-node PQ payment/relay/spend passed.
- [ML-DSA E2E run 48046131338](https://github.com/qaspa-org/qaspa/actions/runs/48046131338): unit, integration and Docker E2E jobs passed; Docker evidence includes **6/6 ML-DSA tests** and **3/3 transaction creation/mining/propagation tests**. The scheduled Wallet Core Fuzz job was skipped by its nightly condition and is not counted as PASS.
- [Package Trial run 47992883210](https://github.com/qaspa-org/qaspa/actions/runs/47992883210): **7/7 PASS**, including Rust 1.88 MSRV, Linux/Windows package builds, Windows/macOS TLS, SDK/pool contracts and ML-DSA/airgap. It checked the exact synthetic merge tree, which is identical to the actual master merge tree.

This closes the bounded Stage B Core foundation PR only. It does not claim Wallet H2–H5, full Mining/Services MVP, public testnet/mainnet or P0-15 release readiness. Downstream Mining #34 and Services #35 remain separate workstreams.

### 4.5 Journal-only updates and latest ancestry comparison — 8 December 2026

After the fb03ba10 snapshot (807/172), five documentation commits advanced master to b05c9b9:

| Commit | UTC | Subject |
|---|---|---|
| [032a485d](https://github.com/qaspa-org/qaspa/commit/032a485d5a670d1248867c4e375014e722e694ac) | 12:33:56 | docs(sync): record latest verified ancestry snapshot |
| [7c976eed](https://github.com/qaspa-org/qaspa/commit/7c976eed72bff8181b8971fb4a61c96bfa86417d) | 12:36:08 | docs(sync): verify three additional source target mappings |
| [1e79d434](https://github.com/qaspa-org/qaspa/commit/1e79d4344fb5f1fd74c15b9b8a85c039f0f7b59c) | 12:37:19 | docs(sync): reconcile product index and provenance counts |
| [464c4f9a](https://github.com/qaspa-org/qaspa/commit/464c4f9a15685ebaac27bd802274f961b6aeac75) | 12:38:08 | docs(sync): explain aggregate merge provenance boundaries |
| [b05c9b9b](https://github.com/qaspa-org/qaspa/commit/b05c9b9bad8af962d68b2d34cfc166181476e6a1) | 12:38:26 | docs(sync): reconcile crosswalk coverage counts |

The live compare fb03ba10040549a16b2e8a035258b73bedd04b90...master reports **5 ahead / 0 behind** and only four changed paths: docs/product/README.md, docs/product/execution/README.md, docs/product/execution/UPSTREAM_SYNC_HISTORY.md and docs/product/execution/UPSTREAM_SYNC_SOURCE_TARGET_CROSSWALK.tsv. The compare 68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1...master resolves to **812 ahead / 172 behind**, with merge-base **3be6630fea6eccc87c906b632f3cd1ec2152907a**. The compare from Core merge ae341d77 to master contains 13 commits and only documentation paths; no runtime source changed after the Core merge in this interval.

The crosswalk integrity check at this snapshot confirms **55 rows** (11 PORT / 44 ADAPT; 34 implement / 21 retain), with **33 rows carrying target references** (32 implement rows plus one retain/test-compatibility row). Those rows reference **41 distinct Qaspa target commit SHAs**, and all 41 are present in the frozen 224-row target commit snapshot (223 PR commits plus merge). The 20 retain/no-replay rows have no new target commit by design. The two aggregate upstream merge rows — **399ebb57c7abf4957748343586b3987af14d4c64** and **0ae28f939e61994a11eb8eb6dd775255e2924afb** — are intentionally not assigned a single target SHA; constituent-level provenance is credited only where a separate crosswalk row has explicit evidence; otherwise it remains unresolved rather than inferred. Do not guess a one-to-one mapping for either aggregate row.

The b05c9b9 comparison is the frozen **pre-this-entry** snapshot. This journal refresh itself is another documentation-only commit; the next refresh must fetch live master and upstream refs again. Neither 812/172 nor any later ahead/behind value is a completion percentage.

## 5. What is complete, deferred, rejected, or still open

| Area | Snapshot status | Correct interpretation |
|---|---|---|
| Selected Sync #29 scope | Merged to master | The selected 55 PORT/ADAPT rows were integrated and exact-source plus post-merge checks passed. |
| Full 172-commit upstream delta | Classified, not wholesale merged | All rows have explicit dispositions; 94 DEFER and 23 REJECT were intentionally excluded from Sync #29. |
| 21 retain dispositions | Retained as existing Qaspa equivalents | Do not replay duplicate patches; preserve their evidence and re-check only if the underlying source or consumer changes. |
| PR #18 inventory/plan | Draft, current head a52f6364 | Detailed full inventory and implementation map are available on that branch; this journal points to them. The plan PR itself is not merged. |
| PR #23 package trial | Draft, current head 6a00f47 | Its selected spin/MASM trial was incorporated into the Sync #29 integration history; later PR #23 CI cleanup commits are not automatically considered merged. |
| PR #20 | Separate Qaspa-side security/source intake | It is not part of the 172 upstream commit set. Track it separately and do not silently mix it into the upstream inventory. |
| Next upstream refresh | Not yet recorded after 68cf8a51 | Re-pin upstream master and current Qaspa master, regenerate the inventory, and review only the new delta. |

### DEFER is a real backlog, not a forgotten label

Every DEFER row must retain its source SHA, package/paths, reason for postponement, entry prerequisites/trigger and expected acceptance. When the trigger becomes true:
1. Re-read the exact upstream patch and current Qaspa implementation; do not assume the 2026 baseline is still applicable.
2. Check whether the behavior is already implemented by another Qaspa change.
3. Reassess dependencies, product/consensus compatibility, security and test requirements.
4. Record a new decision or promotion explicitly; keep the original historical DEFER decision intact.
5. Assign a bounded implementation PR/scope and map the upstream SHA to the actual Qaspa implementation commit(s).
6. Run exact-source checks and record evidence before marking it implemented/qualified.

A DEFER trigger is permission to re-evaluate, not automatic permission to import. A future entry may remain deferred if prerequisites or owner decisions are still absent.

## 6. Procedure for every future synchronization

For each new upstream update, create a new dated snapshot rather than moving old pins in place.

1. **Freeze inputs.** Record current common ancestor, upstream master SHA/tree, Qaspa master SHA/tree and capture time. The next Qaspa baseline must start from actual current master (latest recorded pre-refresh comparison: b05c9b9bad8af962d68b2d34cfc166181476e6a1; re-fetch live master before running the tool), not the old 625fba69 source baseline.
2. **Refresh the inventory.** Use the reviewed inventory tool and workflow described in the pinned [sync-inventory README](https://github.com/qaspa-org/qaspa/blob/a52f6364b0dd8d41c0a3b7a31f6095bbe63534ac/docs/plans/sync-inventory/README.md) and [tool usage](https://github.com/qaspa-org/qaspa/blob/a52f6364b0dd8d41c0a3b7a31f6095bbe63534ac/scripts/upstream-sync/README.md). Regenerate commit ancestry, changed-path manifests and overlap checks from exact Git refs.
3. **Preserve decisions by identity.** Carry a prior decision only when commit/path identity and relevant base/upstream/Qaspa blob identities still match. New commits, changed patches, changed overlapping blobs or changed applicability require review. Never assign a new commit the old decision just because its message or path looks similar.
4. **Review new and changed rows.** For each new upstream SHA, record PORT/ADAPT/DEFER/REJECT, reason, selected hunks/files, dependencies, Qaspa owner, entry trigger where deferred and concrete acceptance. Re-check existing equivalents before creating code.
5. **Map implementation.** For every PORT/ADAPT implementation, record upstream SHA → Qaspa commit SHA(s), PR, files, direct-port/adaptation status, review disposition and regression evidence. For retain/no-replay rows, record the Qaspa implementation blob/commit and the test/evidence proving equivalence.
6. **Integrate once.** Use the existing Sync PR/workstream and a normal merge/fast-forward history. Resolve shared-file ownership before changing generic CI, Cargo manifests/lockfiles or shared contracts. Do not merge the entire upstream branch just to reduce ahead/behind counters.
7. **Qualify the exact result.** Record exact PR head, actual PR merge-test SHA/tree, final merge commit/tree, required workflow/job conclusions, artifacts/digests, skipped/ignored tests and limitations. Queued, cancelled, skipped, local-only or historical-SHA checks are not PASS for the new source.
8. **Verify master.** After merge, verify actual master tree and post-merge checks. Record final commit and update the current snapshot only in a new dated journal entry.
9. **Keep the fork boundary.** Read upstream source as needed, but keep issues, reviews, comments and publication inside qaspa-org/qaspa. Do not publish Qaspa links or fork details upstream.

### Append-only entry template

For every future sync event, append:
- Date/time UTC and reason for refresh.
- Common base SHA; upstream repository/ref/SHA/tree; Qaspa master SHA/tree.
- GitHub ahead/behind snapshot and merge-base SHA, with comparison direction stated.
- New upstream commit count, changed-path counts, overlaps, Qaspa-side delta and inventory validation result.
- Decision counts (PORT / ADAPT / DEFER / REJECT) and changes from the previous snapshot.
- Selected implementation scope and retain/no-replay evidence.
- Integration PR, branch/head SHA, Qaspa implementation commits, merge method, merge commit SHA, ordered parents and tree SHA.
- Exact CI run/job IDs, terminal conclusions, artifact IDs/SHA256 and explicit skipped/ignored/NOT RUN limitations.
- Review-thread status, independent review/owner waiver if any, and confirmation that required protections were not bypassed.
- Remaining DEFER triggers, REJECT rationale, unresolved conflicts and next action.

Never delete or silently rewrite an earlier decision or receipt. If a prior decision was wrong, append a correction with new evidence and a link to the original entry.

## 7. Useful links

- [Sync #29 — merged selected integration](https://github.com/qaspa-org/qaspa/pull/29)
- [Sync #29 merge commit 9997a346](https://github.com/qaspa-org/qaspa/commit/9997a346e848ca256df853244f53c9aaf878c8c7)
- [Sync #29 complete target commit list](UPSTREAM_SYNC_PR29_COMMITS.tsv)
- [Sync #29 source-to-target provenance crosswalk](UPSTREAM_SYNC_SOURCE_TARGET_CROSSWALK.tsv)
- [Sync #29 final PR Tests](https://github.com/qaspa-org/qaspa/actions/runs/47968235688)
- [Sync #29 final package trial](https://github.com/qaspa-org/qaspa/actions/runs/47968235347)
- [Sync #29 post-merge master Tests](https://github.com/qaspa-org/qaspa/actions/runs/47982141812)
- [PR #18 — detailed source inventory and implementation plan](https://github.com/qaspa-org/qaspa/pull/18)
- [PR #23 — bounded spin/MASM package trial](https://github.com/qaspa-org/qaspa/pull/23)
- [Current Qaspa execution topology](README.md)


## 8. Qualification receipt and downstream head change — 8 December 2026, 13:19 UTC

**Frozen inputs:** common base `3be6630fea6eccc87c906b632f3cd1ec2152907a`, tree `dedea2e3cd001e284d4bcb8695943535f596e496`; live upstream master `68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1`, tree `78bee4bc83be2e68a2f28bd5a8e2293fe7c61a7c`; Qaspa master before this append `526d4d0143109cd81af035b4659dc135dcec456d`, tree `9fb515941bae9aef14e4adebcf126e9c157688d9`, parent `b05c9b9bad8af962d68b2d34cfc166181476e6a1`. Compare upstream SHA as base to Qaspa master SHA as head: **813 ahead / 172 behind**, same common base. Core merge ae341d77 to this master: 14 ahead / 0 behind, five changed documentation paths only. No new upstream delta since the pinned 68cf8a51 snapshot; no new inventory generation or source import. The historical 397-row inventory (172 upstream / 225 Qaspa, 669 upstream paths / 2,495 Qaspa paths / 141 overlaps) remains pinned, not a regenerated inventory of 813 Qaspa commits. Its 11 PORT / 44 ADAPT / 94 DEFER / 23 REJECT decisions, 34 implement / 21 retain mapping, aggregate-merge exceptions and DEFER triggers remain as documented above.

**Master documentation push qualification:** [Tests run 48063761430](https://github.com/qaspa-org/qaspa/actions/runs/48063761430) for exact `526d4d0143109cd81af035b4659dc135dcec456d` completed SUCCESS, all eight jobs terminal SUCCESS: Check 147468466816, Build WASM32 SDK 147468467198, Check WASM32 147468467241, Test WASM32 147468467247, Check no_std 147468467262, Build Linux Release 147468467282, Lints 147468467392, Test Suite 147468467635. SDK job log confirms exact checkout and [artifact 16168708418](https://github.com/qaspa-org/qaspa/actions/runs/48063761430/artifacts/16168708418), 55,530,215 bytes, SHA256 `583a477b7ff72eecff4437d46050321c8b6722fb0e27b560b3e3ac73ca3fb542` matches API metadata and upload log; ZIP bytes not independently downloaded in this cycle. Test Suite log includes 29/29 no-ASM tests; ignored tests are not counted as passed. This qualifies the journal-only master snapshot, not the assembled downstream MVP. No reruns or review/protection bypass.

**Downstream funded sibling qualification (historical exact source triple, not master):**

| Handoff | Exact source | Terminal run/job | Artifact and API SHA256 |
|---|---|---|---|
| H3 Mining #34 | `d7079f7ffcedb45ec83fa376702c71f8d395acb6` | [48046976893 / 147410544789](https://github.com/qaspa-org/qaspa/actions/runs/48046976893/job/147410544789) SUCCESS | 16165891400 / `5a31335c7da58ad8e5b9930d4e8873a69ed362942927898b6c338ae4afe47e71` |
| H4 Wallet #37 | `ef9447d9f878c1b2f5b8b70edc188c4246cbbd67` | [48047112333 / 147411005404](https://github.com/qaspa-org/qaspa/actions/runs/48047112333/job/147411005404) SUCCESS | 16165529796 / `0f3f8c36f937a2b4505900d0595502ffef5ec8335475c724462bab335e4071cc` |
| H5 Services #35 | `a5ce161aa0ae472a3185c00aea639c3f520ab0a8` | [48049293770 / 147418730449](https://github.com/qaspa-org/qaspa/actions/runs/48049293770/job/147418730449) SUCCESS | 16167000242 / `5bb9d50c98cc870616b23a6d59412c6ab21e2b9e8973247764e90467c36ca40d` |

These jobs and API artifact source identities were re-read at this checkpoint. The prior evidence reviews in [#34](https://github.com/qaspa-org/qaspa/pull/34#pullrequestreview-6240371536), [#37](https://github.com/qaspa-org/qaspa/pull/37#issuecomment-7516907144) and [#35](https://github.com/qaspa-org/qaspa/pull/35#issuecomment-7516907917) retain the verified H3/H4 manifest checks, reward outpoint, immature rejection, mature spend/restore, H5 exact join, restart and browser receipts. No independent archive re-download in this cycle. Mining moved to `f2fb51aa6db186002436f5432eef1c5f32254d8d`: three bridge files changed for pre-submit failure versus lost acknowledgement, with unit and profile-binding regression. [New Mining Baseline 48067618781](https://github.com/qaspa-org/qaspa/actions/runs/48067618781) is in progress; the old funded triple is not current-head proof. Wallet and Services still have outstanding review/security corrections; no independent APPROVED review on the current three heads. Unified master H3→H4→H5, public launch gates and physical ASIC remain unqualified.

PR #18 remains Draft at a52f6364, 525 ahead / 588 behind, 32 paths; reconcile the canonical ledger and validators without replaying generic CI. PR #23 remains Draft at 6a00f47, 29 ahead / 572 behind, merge base 153e6d92; the remaining compare delta is eight workflow paths, not another spin/MASM implementation. PR #20 remains separate security intake; #19 remains deferred A. No change to ownership or upstream decisions. This entry is appended only; previous receipts are retained.

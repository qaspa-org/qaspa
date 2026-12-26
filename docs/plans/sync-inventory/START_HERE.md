# Start implementing Qaspa synchronization

> **Historical planning snapshot — 2026-12-09.** The selected synchronization was integrated by [PR #29](https://github.com/qaspa-org/qaspa/pull/29). These pinned ledgers, plans, and tools are retained for provenance and reproducibility, not as a new implementation assignment or current runtime qualification. For remaining work use [current product status](../../product/STATUS.md) and [acceptance ledger](../../product/REMAINING_WORK_LEDGER.md). Preserve current master workflow policy and existing TEST_COMMANDS.md; do not reapply old patches or promote deferred Stage A scope.

This is the single entry point for a developer and their agents: how to use the ready
upstream audit when implementing the accepted [product plan](../../product/README.md).
First the full transparent PQ release **B**, then compatible invoice receiving **A**
on the same chain and with unchanged released B node/core-service binaries.

**Boundary of the assignment.** The synchronization task covers the assigned WP/source
slices, their compatibility work, regressions and handover of the result to the product. References
to P0–P4 define requirements and consumers; they do not assign this executor
the whole MVP. The full B and the subsequent A are done by explicitly assigned product lanes.
A shared result has one implementation owner and is listed simultaneously
under the corresponding WP and P IDs: do not task two teams with independently writing
one wallet, reward path or service adapter. The boundary of each assignment is recorded
in the existing task/PR by the [assignment rule](./IMPLEMENTATION.md#how-source-work-packages-link-to-product-lanes-and-h0h7).

For an assignment for the whole agreed synchronization, the
[single scope boundary](./IMPLEMENTATION.md#boundary-of-the-full-synchronization-assignment) applies:
all 55 PORT/ADAPT rows and their selected slices, including checking retain equivalents.
Queue 0–5 is the start of the work; it is not the completion criterion of the whole goal.
Full WP cards, prerequisites and conditional routes do not extend this assignment
automatically. Minimal necessary adaptations are allowed, incidental reworks are not.

**Implementation may start.** For sync the first result is a reproducible baseline
and a map of already present fixes; the assigned product lane in parallel
prepares the Phase 0 candidate contract with fixtures. Do your independent packages
from the [synchronization queue](./IMPLEMENTATION.md#2-initial-queue-of-the-full-synchronization-scope).
Packages, source SHAs, actions, dependencies, commands and acceptance criteria are described.
Exact protocol bytes and measured limits are closed by engineering work before their
freeze gates; they do not mean that the executor must invent the product anew.

## 1. What is already ready and where to read the current state

- [PR #18 — plan, ledger and synchronization mechanism](https://github.com/qaspa-org/qaspa/pull/18).
  Until the PR is merged, the documents and the tool are on the branch
  `docs/rusty-kaspa-full-sync-plan`; use a separate checkout/worktree.
- [Product](../../product/README.md), [accepted directions and remaining decisions](../../product/DECISION_REGISTER.md)
  and [Phase 0](../../product/phases/PHASE_0_PROTOCOL_FREEZE.md) — the release goal and its contracts.
- [VALIDATION.md](./VALIDATION.md) — the current audit result, source SHAs,
  boundaries of the check and evidence of the trial port.
- [CURRENT_BASELINE.md](./CURRENT_BASELINE.md) — the verified 25 new Qaspa commits,
  already integrated fixes and the link with the accepted product plan from PR #24.
- [PR #23 — limited trial](https://github.com/qaspa-org/qaspa/pull/23):
  spin 0.9.9 and MASM packaging. Historically version `5042da08` was qualified;
  after including master `625fba69` the current version is `153e6d92`.
  The exact source/tree and the results of all four runs are in the PR description;
  the historical result and its boundaries are preserved in VALIDATION.
  This is a slice of WP-02; the other runtime packages keep their gates.
- [PR #20 — Draft / PAUSED](https://github.com/qaspa-org/qaspa/pull/20):
  a separate source of Qaspa changes that requires intake and scope splitting.

**Source priority:** current explicitly agreed owner decisions and
repository rules. For product scope and accepted directions use
[QASPA_MVP](../../product/QASPA_MVP.md), [D01–D19](../../product/DECISION_REGISTER.md)
and [B→A compatibility](../../product/UPGRADE_COMPATIBILITY.md); for sources and
the porting method — the current VALIDATION and canonical TSV. IMPLEMENTATION/DECISIONS
connect these two layers; the execution map is derived from the ledger. Old sections of the full
sync plan and privacy strategy keep historical context and do not override
a later accepted product direction.
On a divergence, check the exact baseline and fix the description. Check live refs
and CI in the PR: an old PASS relates to the SHA stated there.

The large plan preserves the history of the work: former counters, queue statuses and
taxonomy examples may relate to an earlier state. This document
explains the order of work; the exact decisions are kept in the ledger.

### Reading order

| Read | What to take for implementation |
|---|---|
| [Product README](../../product/README.md), [TEAM_EXECUTION](../../product/TEAM_EXECUTION.md) | The accepted full B→A, roles C/W/N/S and order H0–H7 |
| [Phase 0](../../product/phases/PHASE_0_PROTOCOL_FREEZE.md), [D01–D19](../../product/DECISION_REGISTER.md) | The common candidate contract, corpus, engineering closure and remaining owner choices |
| [IMPLEMENTATION](./IMPLEMENTATION.md) | Link with product phases, first sync queue, package cards, dependencies and acceptance |
| [DECISIONS](./DECISIONS.md) | DEC-01…10 → D01–D19: already accepted directions, specific actions and freeze gates |
| [TEST_COMMANDS](./TEST_COMMANDS.md) | 41 existing commands with cwd and boundaries; future assertions separately |
| [implementation-map.tsv](./implementation-map.tsv) | All 172 upstream SHAs → package, exact action, entry trigger and acceptance |
| [VALIDATION](./VALIDATION.md) | What was checked, on which refs and with what limitations |
| [Commit ledger](./commit-review-ledger.tsv) | Decision for every SHA, detailed action, evidence and conditions |
| [Overlap ledger](./overlap-paths.tsv), [one-sided review](./non-overlap-source-review.tsv), [dependencies](./dependency-refresh-review.tsv) | Overlaps, interactions of different paths and decisions on crates |
| [Full plan §70–73](../RUSTY_KASPA_FULL_SYNC_PLAN.md#70-migration-scheduler-work-packages-and-their-dependencies) | WP-00…WP-14 graph, package template and exit criteria |
| [Reconciliation §26](../RUSTY_KASPA_SYNC_RECONCILIATION.md#26-cross-package-dependency-graph-and-qaspa-feature-preservation-contract) | Linked runtime packages and preservation of Qaspa |
| [Plan §112–113](../RUSTY_KASPA_FULL_SYNC_PLAN.md#112-pre-implementation-decision-briefs-with-recommended-mvp-defaults) | Decision history; current boundaries and clarifications in DECISIONS |
| [Plan §122](../RUSTY_KASPA_FULL_SYNC_PLAN.md#122-first-upstream-hardening-batch--executable-order) | The first queue of independent hardening packages H1–H4 |

## 2. What PORT, ADAPT, REJECT and DEFER mean

These are decisions on how to handle a change for the selected source version.
They are not statuses "code already written" or "tests passed".

| Decision | Upstream commits | Executor action |
|---|---:|---|
| `PORT` | 11 | Port the selected applicable fix, check dependencies and run the stated regressions. Match the patch against the current Qaspa before porting. |
| `ADAPT` | 44 | Reconcile the change with Qaspa: extract the needed parts, keep its contracts and functions. Some rows say `retain/no replay` — the equivalent is already present, repeating the historical merge is not required. |
| `REJECT` | 23 | Exclude direct porting into the current source version for the recorded reason. Keep the decision and evidence. If applicability conditions change, revisit the decision explicitly. |
| `DEFER` | 94 | Keep the package and trigger from implementation-map. Start after entry prerequisites in a separately assigned scope; a fired trigger does not by itself extend the current assignment. Independent selected slices continue. |
| **Total** | **172** | All rows reviewed and classified. |

`REJECT` refers to direct porting of the reviewed patch and does not mean
removing already existing code or rewriting history.

Separately, 225 Qaspa-side commits were reviewed. For them there is also
`KEEP_QASPA`: keep Qaspa's own behavior and history.
In total the current ledger has 397 rows. The historical "369" meant 172 upstream
and 197 Qaspa-side records; snapshot `66aef64f` contained 372 = 172 + 200.
The update to `625fba69` added 25 Qaspa commits, including PR #22 and #24,
with an unchanged 172 upstream. These are not 397 upstream commits.

In each row read `decision`, `disposition` and `tests_evidence` together.
`decision` contains the canonical category; `disposition` specifies what exactly
to do with parts of the change. `review_status` describes the source review method.
The `reviewer` marker does not replace an independent GitHub APPROVED.
A commit title or a file name by itself does not determine the decision.

### Why REJECT does not mean "quantum resistance does not fit"

The reasons differ; they are recorded for every SHA. For example:

| Upstream SHA | Reason for excluding direct porting |
|---|---|
| `889abddf7338bb00c7d795dfeb4ff41b06a1c7fd` | Genesis, ports and activation of the separate Kaspa TN12 network. Qaspa keeps its own network identity. |
| `f643baf49ce7e35c30f22e1f29c7f10774fb1c34` | Version checks are removed in Borsh decoding of RPC. Strict version handling and schema compatibility are required. |
| `388f93bc78024d25bfd6bd0278e88be42be9e2dc` | A useful Risc0 fix, but the selected Qaspa lacks the corresponding verifier. When that package is implemented in the future, the check is mandatory again. |
| `5417ed03f4732459cdd594ee0d1bb868c3838bde` | Upstream fixes chacha20 0.10.x; the verified Qaspa graph has no such consumer. If the graph changes, the decision must be revisited. |
| `bd6d582f7b35bfb80ee9c1244bb0ba3a1172a759` | A numeric standard transaction mass limit cannot be ported without a calculation for Qaspa and ML-DSA. Here the PQ profile really does affect the decision. |

Examples of the other categories: `da2a3d137a37e8cd112801d5093130351149a724` —
`PORT` of a right shift test fix; `91888a4a25ddeb941124ceaa05d7357fe72fe3d5` —
`ADAPT` of the spin 0.9.8 → 0.9.9 update from a packaging commit; `e2b77bb88a8eaa8eedefe677ed21994e3dea024d` —
`DEFER` of a linked covenant/activation/hashing package.

`DEFER` means a change that was reviewed and deliberately postponed.
Source review was performed to the extent stated in `review_status` and `tests_evidence`;
this does not confirm readiness for introduction. When returning to a package, check
the recorded dependencies and conditions on the current baseline, then separately
confirm the implementation and its checks.
All 94 `DEFER` are routed in the execution map. These are not 94 questions for the owner:
several rows are part of one linked upgrade. The start of prototype/tests, the freeze
of a public contract and activation have different gates; they are explained in DECISIONS.
The number of commits is not equal to the number of tasks, PRs or lines of future code.

## 3. Check the starting point

Work with the full Git history. Before integration, check the working tree,
the current HEAD/base of PRs, availability of the recorded commit objects and
recovery of the source version per WP-00. Preserve the user's uncommitted changes.

| Purpose | Recorded SHA |
|---|---|
| Common ancestor | `3be6630fea6eccc87c906b632f3cd1ec2152907a` |
| Rusty Kaspa | `68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1` |
| Qaspa source baseline after PR #22/#24 | `625fba6976268fe26ec49806ab3f97ab8fdecd85` |

The HEAD of the documentation PR is a separate revision of the ledger. Do not substitute it for
the Qaspa runtime baseline in the command given. If master has already changed, first
check the new delta and explicitly update the source refs and the corresponding records.

Check that the remote `upstream` points to `kaspanet/rusty-kaspa`. If
history is missing, get it with a regular fetch; the recorded SHAs are kept
even after obtaining a newer upstream. Preparation of refs is described in the
[tool instructions](../../../scripts/upstream-sync/README.md#example).

From the root of a checkout with current documents and tool:

~~~bash
python3 scripts/upstream-sync/refresh_inventory.py \
  --base 3be6630fea6eccc87c906b632f3cd1ec2152907a \
  --upstream 68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1 \
  --qaspa 625fba6976268fe26ec49806ab3f97ab8fdecd85 \
  --ledger docs/plans/sync-inventory/commit-review-ledger.tsv \
  --overlap-ledger docs/plans/sync-inventory/overlap-paths.tsv \
  --non-overlap-ledger docs/plans/sync-inventory/non-overlap-source-review.tsv \
  --dependency-review docs/plans/sync-inventory/dependency-refresh-review.tsv \
  --out-dir ../qaspa-sync-inventory \
  --check \
  --verify-path-manifests
~~~

Git, Python 3.10+ and the full history of the selected refs are needed. Expected result:
172 upstream + 225 Qaspa-side rows, 141 overlap, 0 unreviewed commit/overlap rows,
successful verification of manifests. The command creates seven diagnostic files,
does not transfer commits and does not change the tracked ledger. The output directory is
next to the checkout and contains temporary diagnostics; keep it on error.

Separately check the source-bound execution map:

~~~bash
python3 scripts/upstream-sync/check_implementation_map.py
~~~

Expected: exact upstream membership, the current 172 rows with the same decisions,
matching source evidence/disposition hashes and existing package/DEC refs.
This read-only check is also run in CI. It does not make decisions for the owner
and does not confirm the semantics of a future patch or a runtime PASS.

The inventory check confirms completeness and consistency of records with Git. Correctness
of implementation is confirmed by the checks of the corresponding package. When changing the tool
itself, run its [unit and real-Git CLI tests](../../../scripts/upstream-sync/README.md#safety-rules).

## 4. Order of starting implementation

Follow the [ready queue](./IMPLEMENTATION.md#2-initial-queue-of-the-full-synchronization-scope):

1. WP-00/01: refs, recovery, inventory, current master and PR #20 duplicate intake.
2. WP-02: keep the qualified PR #23 spin/MASM slice with a check of the integration tree.
3. WP-10.A: xprv/WASM/typing and the agreed legacy JSON slice.
4. WP-11.A: Stratum bounds, lifecycle, metrics and selected arithmetic.
5. WP-07/WP-11.B: coinbase admission, defensive bounds and selected narrow bookkeeping.
6. WP-05.BASELINE: named core guard/shutdown/notification/error/test corrections.

The cards already contain the sources, source SHAs, actions and expected assertions.
After the starting queue, close the remaining selected routes of all 55 PORT/ADAPT rows;
do not declare full synchronization complete from these first five packages.
For `530402be` the readiness barrier is already partially present: do not port it
twice, check the remainder of the stream freshness/timeout/subscription contract.
Details are in CURRENT_BASELINE. The ML-DSA fee/newline repair is already in master.

The assigned product lanes in parallel carry out [Phase 0](../../product/phases/PHASE_0_PROTOCOL_FREEZE.md)
and the [delivery handoffs](../../product/details/DELIVERY_HANDOFFS.md): common contract
and fixtures → covered backup payout address → real early reward funding →
full wallet money path. Early funding does not wait for readiness of the whole wallet/ASIC.
A sync-only executor consumes the needed contract and hands its result to the owner
of that path; does not create a second variant of the product to close its own card.
All five sync packages do not become a common prerequisite of every product slice.
Full plan H1–H4 serves as historical context; the exact current disposition and
a confirmed already-present fix take priority over the earlier general heading.

**Context of separately assigned product stages:** for dependent formats and
rules, their owners use [DECISIONS](./DECISIONS.md).
Full B, subsequent A, strict-PQ fresh genesis, 32-byte Chain ID, conditional
ML-DSA-44 and a common compact payment/change/reward output are already accepted as direction.
Exact encoding/context/commitment bytes, RNG API, resource constants and assurance
are implemented and verified by the corresponding product lanes per P0. Do not consider direction acceptance to be finished
cryptographic qualification and do not ask for the same choice again.

Remaining owner decisions: **D07** monetary parameters, **D17** PoW/confirmation
risk assumptions, **D18** target load/hardware/throughput, then
a specific release permission. The owners of these product packages prepare options
and measurements for their gate. For the selected sync slices, make ordinary compatible
internal engineering choices on your own.
A physical ASIC and a minimal explorer/services are part of the acceptance of the full B;
a CLI/software-miner demo is an intermediate result.

## 5. Card of each package

The cards are already in IMPLEMENTATION. During implementation add the actual
result per the [§71 template](../RUSTY_KASPA_FULL_SYNC_PLAN.md#71-standard-work-package-template)
in the integration PR description or package notes:

1. **Input:** Qaspa SHA, upstream SHA, selected paths/hunks, dependencies, initial checks.
2. **Change:** required behavior, Qaspa invariants to preserve, affected APIs/formats.
3. **Decision:** PORT/ADAPT or a justified change of the previous decision; already present parts.
4. **Checks:** exact commands, expected assertions, necessary fixtures and consumers to check.
5. **Output:** own commit SHA, actual results, CI/log/artifact links, residual limitations.
6. **Estimate:** LOC range separately for implementation, tests and config/generated; complexity,
   confidence in the range on a 10-point scale with a justification. Confirm the reliability of
   the implementation by gates, not by a score assigned in advance.

Extract real linked changes, keep the current architectural boundaries
and the repository style. New levels of abstraction must solve a specific task of the package.
The sum of the source upstream patches is not an estimate of future Qaspa code.

## 6. What to preserve in Qaspa

Check the [preservation contract](../RUSTY_KASPA_SYNC_RECONCILIATION.md#26-cross-package-dependency-graph-and-qaspa-feature-preservation-contract)
for every affected consumer:

- network identity, genesis, economic rules and approved activations;
- mandatory PQ verification of protected spends, ML-DSA and the agreed opcode map;
- wallet/master/delegation, key formats, recovery and client compatibility;
- declared privacy/stealth properties with actually confirmed limitations;
- Qaspa mass/fees, mining/Stratum and the path of paying out/spending a reward;
- source/history and contracts of the restored services, controller, miner agent and UI.

Existing source/history and supported recovery profiles are preserved.
This does not permit classical signing or an unknown-script monetary bypass in the new
strict-PQ public B: the chosen PQ contract is verified by consensus on all paths of
creation/spend/reward, including third-party block templates. First A uses
the same output/signing domain and the released B binaries; it does not require a new genesis,
a mandatory sweep, a new opcode or a full reindex. The goal and limit of the privacy claim of A is
limited receiver unlinkability, without promises of hidden amounts or general anonymity;
confirmation requires an independent privacy review and G6 acceptance.
A change of wire/storage/consensus semantics goes through the corresponding linked package.

## 7. How to confirm the result

- Run targeted regressions and downstream checks of the package. Full CI is run
  by repository rules; a successful build by itself does not confirm a runtime property.
- For CI record the exact source SHA, base/test-merge, run/attempt, the outcome of every
  mandatory job and the necessary logs/artifacts. After new changes the previous
  result remains historical evidence.
- Separate passed, failed, skipped and ignored. REVIEWED in the ledger means source review.
- A queue, runner and running CI require normal waiting. Meanwhile continue
  independent work; do not replace waiting with reruns.
- Do not weaken assertions, required checks or default package verification for the sake of PASS.
  Check the causes of errors and fix them within the package scope.
- For inventory, compare the seven generated files with the local result of the same
  revision and record the artifact digest. For other artifacts state the actually
  performed level of checking.
- For a separately assigned product scope, the money E2E WP-13 is run on the test network:
  **accepted block → PQ reward → maturity → CLI discovery/spend → confirmation
  by several nodes → restore into a clean profile → repeated spend**.
  All necessary steps must be executed; skipping a step keeps the gate open.
  The full product campaign is not a gate of the assignment for the selected 55 sync rows;
  the existing mandatory tests and regressions of the selected slices remain mandatory.

The repaired ML-DSA transaction test is already present in master and remains ignored
by its harness. Its compilation was verified on the historically qualified trial;
a separate run of this test and a full money MVP E2E are not claimed. The exact qualification of the trial port is in VALIDATION.

## 8. Branches, PR, review and agents

- One main integration branch and one main implementation PR in this
  repository, with logical packages/commits and an evidence index. Documentation
  PR #18 and limited trial #23 keep their separate roles.
- Push finished logical commits to the working branch. The shared main/master and
  others' uncommitted changes are preserved until permitted integration.
- Merge is performed after the owner's permission, the required independent review
  and successful mandatory checks. Branch protection is kept. A reviewer marker
  in the TSV and an agent's self-review are not a GitHub APPROVED.
- Do not assign reviewers automatically. The conditions of a specific owner permission
  must be explicitly recorded.
- [PR #20 intake](../RUSTY_KASPA_SYNC_RECONCILIATION.md#18-pr-20-intake--paused-implementation-branch-not-an-upstream-commit-set):
  check commits/paths, duplicates and dependencies, distribute core sync,
  Qaspa crypto/security and services. Until the scope decision, PR #20 remains PAUSED.
  Independent corrections may get a focused PR under this routing.
- Assign agents bounded packages and separate worktrees for parallel
  writing. One responsible person assembles the integration; a separate reviewer checks
  the actual diff and evidence. An agent's source review helps review, but does not replace
  the required independent approval.
- Set model and effort explicitly for each agent. Quality is confirmed by the result of
  the package and checks; a model name does not change acceptance gates.

### Claude Code: recommended configuration

Recommendation for this task: **Claude Opus 5.5, effort `high`** — lead
integrator and reviewer of complex changes; temporarily `xhigh` for consensus, database
migration, PQ/opcode/output and analysis of contradictory fixtures. **Claude Sonnet 5.5,
`high`** — bounded independent patches, tests and adapters; `medium` is enough
for mechanical docs/typing tasks with a check of the result. This is an engineering
recommendation, not a measured comparative benchmark on Qaspa.

~~~bash
claude --model claude-opus-5-5 --effort high
~~~

For a separate auxiliary process:

~~~bash
claude --model claude-sonnet-5-5 --effort high
~~~

Set model/effort explicitly also in subagent definitions: a subagent of another model
may use its own default effort. Check the active settings
via `/effort status`; `max` is not needed as a permanent default. For parallel
writing use separate worktrees; the main agent assembles and checks the diff.
Independent agent review is useful, but does not replace the required GitHub APPROVED.

Model names and CLI options were verified on 2026-12-05 against the official
[Claude Code model configuration](https://code.claude.com/docs/en/model-config) and
[Anthropic models overview](https://platform.claude.com/docs/en/models/overview).
If availability differs for the account/provider, choose an available comparable model
explicitly and record it; the project gates stay the same.

## 9. Next upstream update

1. Record the new refs, the full delta and recovery of the source version.
2. Run the [refresh tool](../../../scripts/upstream-sync/README.md) with the new set of refs.
3. Reuse source evidence for unchanged SHAs; path evidence —
   only with the same delta statuses and base/upstream/Qaspa blobs.
4. Review the new/changed records that appear as REVIEW_REQUIRED.
5. Revisit the applicability of previous decisions if a new consumer appeared,
   a previously postponed package was selected or protocol/activation conditions changed.
6. Update ledger/sidecars and execution map: one route for each upstream SHA,
   known package/DEC IDs, entry trigger and acceptance.
7. Check completeness and qualify real
   implementation packages. A historical source review does not carry over an old runtime PASS.

## 10. What to report to the owner

For each package: what changed and why; SHA/PR; what was actually verified;
which Qaspa invariants are preserved; what remains; which dependency is unblocked.
For a required owner decision, prepare concrete options and consequences.
Mark size and confidence estimates as estimates and refine them after the first real patches.

### Short message for handing over the task

The assignment covers the whole agreed synchronization within the
[scope boundary](./IMPLEMENTATION.md#boundary-of-the-full-synchronization-assignment),
while queue 0–5 defines only the start. Start the lead session with the CLI
model/effort given above; the helper settings are also included in the text to copy.
Claude Code /goal accepts up to 4,000 characters; this text fits within the limit
([official documentation](https://code.claude.com/docs/en/goal)).

~~~text
/goal In the qaspa-org/qaspa repository, complete the WHOLE agreed synchronization with Rusty Kaspa per PR #18 in the recorded upstream range: all 55 PORT/ADAPT rows and selected implement/retain routes. The result is the full verified scope in one main integration branch/PR, with current evidence. Queue 0–5 is only the start; after it continue the other selected changes.

1. Start with docs/plans/sync-inventory/START_HERE.md in PR #18. Read the boundary of the full assignment in IMPLEMENTATION.md, DECISIONS.md, VALIDATION.md, TEST_COMMANDS.md and implementation-map.tsv. Record the documentation SHA, upstream pin and actual implementation base.

2. The scope includes 11 PORT + 44 ADAPT: in the map these are 34 implement and 21 retain. Execute the selected primary/secondary slices; confirm already present equivalents in the target integration tree. Do not port mixed/merge commits whole and do not duplicate constituents. A WP name does not assign all directions of its card.

3. Keep 23 REJECT, 94 DEFER and conditional/exclude subroutes out of automatic porting. A fired trigger does not extend the assignment. Do not widen the upstream range and do not move unfinished selected slices to DEFER/REJECT to finish the goal. The full MVP and independent implementation of Qaspa-side/product directions are separate tasks.

4. Check the current master, PR #23 and intake PR #20. An equivalent only in someone else's branch is not yet part of your result. Use PR #23 preserving provenance and with a new check of the integration tree. Leave PR #20 Draft/PAUSED, do not merge it whole; take only parts relevant to selected slices. Keep Qaspa functions, PQ invariants and current compatible contracts.

5. Choose the minimal correct solution on the existing architecture and test infrastructure. Selected API/dependency changes are allowed per their exact routes. Include an accompanying change only if needed for a selected slice, its contract or a mandatory check; state that link in the same PR. No incidental refactoring, general updates, new universal frameworks/configuration or hypothetical consumers. Record independent improvements and continue the assigned work.

6. For all selected slices check cross-component dependencies and the planned regressions. Update the existing implementation/evidence links: upstream SHA/slice → implementation commit or retain proof → actual checks. Do not weaken assertions/checks and do not count skipped/ignored as executed tests.

7. Achieve successful mandatory checks of the final integration SHA and the actual test-merge; for spin/MASM run Linux/Windows package verification. Wait normally for CI already running, fix errors without pointless reruns. If an external contract is missing, name the needed input and continue independent work; do not mark an unfinished slice done. Observe limits, manual stop and review/merge rules.

Models: lead session claude-opus-5-5, effort=high. When usefully delegating bounded tasks, explicitly set claude-sonnet-5-5 and effort=high; for complex consensus/database/PQ review — claude-opus-5-5 and effort=xhigh. Do not rely on inherited settings. Do not create extra agents or parallel implementations of one result.

Done when all selected routes of all 55 rows are closed, retain equivalents confirmed, Qaspa invariants preserved, evidence updated and mandatory checks of the final version successful. The integration PR is ready for acceptance; merge is performed per the granted permission and repository rules. The first five packages, a single PASS or a full source review do not by themselves complete this goal.
~~~

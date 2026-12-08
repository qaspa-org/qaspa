# B services and release contribution

**Status:** Ready for bounded assignments. Core #33 now provides an implementation-candidate H1 payment contract and public vectors for consumer development; live H3/H4 funding/restore and full service qualification remain pending. Candidate bytes are not a public-release freeze.

**Executable agent goal:** [SERVICES_GOAL.md](SERVICES_GOAL.md). Start there, then follow this detailed assignment and the existing Phase 3/accounting evidence contracts.

**Parent:** [Execution entry point](README.md). Read [Phase 3](../phases/PHASE_3_SERVICES_RELEASE.md), [chain accounting](../details/CHAIN_ACCOUNTING.md), [handoffs H1/H4/H5/H6](../details/DELIVERY_HANDOFFS.md), [team ownership](../TEAM_EXECUTION.md) and [qualification](../QUALIFICATION_PLAN.md).

**Recorded references:** synchronization source `f9e14aa70fd548a9c395a0ebe8804e12ce4c8e4b`; product-plan reference `a306bbc0cf11716c99c99d6bceb938d136a7d2e0`. These identify inspected inputs, not permission to consume a moving head without review.

**Initial profile:** native Linux x86_64, a controlled local/development network and the existing service deployment. Additional platforms and public launch are not implied.

### Current stacked intake — 7 December 2026 (snapshot, refresh before dispatch)

The historical `f9e14aa` intake above remains provenance, **not** the active implementation base. Keep the agreed Sync → Core → (Mining, Services) stack; after Sync updates reach Core, only Core's authorized integrator merges them into that parent. Services uses the resulting Core revision and never independently cherry-picks selected Sync or sibling Mining commits. Verify each live head before creating the first service commit and record the actual consumed revision. At this snapshot, all three PRs are Draft; no pending branch is a released build.

| Producer | Checked head and scope | What Services may consume now |
|---|---|---|
| [Sync #29](https://github.com/qaspa-org/qaspa/pull/29) | `84d7a2a1`: selected upstream RPC/dependency/node fixes and four latest focused RPC/coinbase/CI test files; the Core integration owner is bringing this exact parent SHA into Core | Do **not** cherry-pick or directly merge sync patches in S. The Core integration owner reconciles them, then S updates from the agreed Core revision. |
| [Core #33](https://github.com/qaspa-org/qaspa/pull/33) | `392de506`: shared compact PQ payment implementation candidate, `docs/protocol/PQ_PAYMENT_V1.md` and `testing/fixtures/pq_payment_v1.json` (`pq-payment-v1-r1`) | **Use as the S branch base.** Consume actual candidate vectors and the native RPC/model behavior: `pq-devnet-1`, Bech32m `qaspa-dev1...`, compact script version 1 and raw 32-byte commitment. Verify against the exact checked source; do not copy the old `kaspa:`/`qaspa:` alias or invent an S-only codec. |
| [Mining/network #34](https://github.com/qaspa-org/qaspa/pull/34) | `9008de92`: sibling child of Core, profile/node/bridge binding and reward/network test work (check live head before intake) | **Not the S branch base.** Inspect its identity/profile behavior and public accepted-state/reward tests as a producer contract. H3 covered-wallet funding and final physical ASIC evidence are **not** established merely by its profile tests. Wait for the exact qualified reward/outpoint/DAA receipt only for live money E2E. |

**Reuse from sibling #34 — inspect and adapt, do not fork the implementation.** Specifically, read `testing/integration/src/common/daemon.rs` and the named local three-node/restart case in `testing/integration/src/daemon_integration_tests.rs` for bounded isolated daemon lifecycle and real peer/UTXO checks; read `bridge/tests/profile_binding.rs` for wrong-chain, changed-endpoint and stale-job assertions; and use `docs/product/execution/MINING_NETWORK_RECEIPT.md` to identify the precise tested identity/profile/acceptance meaning and outstanding qualification gates. These are examples of **test setup and producer semantics**, not permission to copy Rust harness code into Python/Go, reimplement reward calculation, import Mining's branch into Services, or count simulated rewards as H3. Reuse existing S service/test helpers first, and add only the minimum missing service fixture/assertion. The real service join consumes the agreed public H3/H4 ledger with accepted tx/outpoint/amount/checkpoint from the qualified combined candidate; do not invent one from a Mining test log.

Create the first Services Draft PR from an exact current `mvp/core` commit with `base=mvp/core` (sibling of #34). The first independent P3-02 PostgreSQL checkpoint/replay fix does not depend on merging #34 or finishing H3/H4. For the later live integration, combine accepted Core/Mining/Wallet artifacts in an isolated integration checkout at recorded SHAs, then run the same node → SQL → API/socket → browser fixture; do not silently merge #34 into S or copy reward logic. The integration owner handles retargeting after parent merges/squashes.

**H1 consumer contract now available for development:** the Core candidate includes canonical address/script vectors and public identity/amount/transaction fields. Native Serde RPC still exposes `u64` as JSON numbers; **S must preserve exact monetary and DAA integers across Go, SQL and browser** (for example, explicit decimal-string DTOs at a reviewed service API boundary), not assume JavaScript `number` safely covers the protocol range. Do not change node wire encoding independently. `GetServerInfoResponse` identity advertising does not turn an untrusted RPC view into a trustworthy one. Use the recorded Core corpus digest and actual consumer test results; future Core changes trigger only affected contract checks. This is an implementation input, **not** S accepting H1 as final cryptographic/security qualification.

## 1. Goal, owner and boundary

Deliver the existing node → Python indexer → PostgreSQL → Go REST API / Python Socket.IO → React explorer path for transparent B. Exact values, accepted monetary effects, declared history coverage and recovery must agree at a recorded observation checkpoint. An observed block, a live process and a complete accounting view are different results.

The service owner **S** owns P3-01–P3-05. A contributor may prepare P3-06/P3-07 packaging and rehearsal with the integration owner. The project owner/integrator owns the P3-08 release decision and assembled evidence. P3-09 is deferred A work; this assignment only preserves B's shared output/API compatibility.

These are bounded instructions for existing packages, not additional packages or a second backlog. One full service owner coordinates indexer, schema, API and browser semantics. A frontend-only contributor takes the narrower assignment in section 7.

| Allowed source area | Responsibility | Required boundary |
|---|---|---|
| `services/indexer/` | Existing ingestion, acceptance, mappings, sessions and RPC clients | N owns authoritative consensus/acceptance; S owns durable representation |
| `services/api/internal/` and existing API database/migration files | Exact DTOs, queries, errors, readiness and necessary storage changes | One S owner coordinates schema/query changes; no unrelated API redesign |
| `services/socket/` | Existing notification envelope and reconnect behavior | Events trigger authoritative refresh; no independent balance ledger |
| `services/explorer/` | B rendering, exact amounts, supported states and recovery | Consume agreed DTOs and fixture IDs; no wallet signing or accounting rules |
| `services/e2e-tests/explorer/` and component tests | Focused service assertions and diagnostics | Consume the shared money fixture; do not create a second funding authority |
| Existing Compose, workflow and release configuration | Named P3-06/P3-07 contribution | Coordinate each shared-file edit with integration before writing |

Shared protocol/corpus files, `rpc/`, consensus, wallet storage/signing, genesis, root lockfiles, shared manifests and CI have their assigned owners. Propose a small producer-side change with its consumer requirement; do not edit these concurrently or fork their constants into service code.

Reuse the existing stack and selected PR #20 changes. No second indexer, payment gateway, public invoice registry, new event bus, migration framework, distributed snapshot service, pool accounting, faucet or additional wallet platform belongs here. Services never receive users' signing keys or private backups.

Consume C's resource/fee rules and W's wallet state; do not add a second signer or fee estimator in services.

Follow [repository instructions](../../../AGENTS.md), including when delegating: keep issues, reviews, plans and implementation discussion in `qaspa-org/qaspa`; do not publish or contact upstream. Record inherited provenance as plain commit SHAs and paths without cross-repository issue/PR references that create upstream notifications. An inherited defect outside selected synchronization acceptance gets a bounded Qaspa record, not an expansion of this assignment.

## 2. Branch and integration contract

The proposed services branch is `mvp/services`, reviewed against `mvp/core`; the foundation is based on `sync/rusty-kaspa-integration`. The Core #33 and Mining #34 Draft PRs already exist; this card does not create the Services PR. Wallet, Mining and Services are sibling branches. Do not stack Services on Mining or Wallet, or merge contribution branches into the foundation to make its PR depend on them.

Pin the actual foundation commit, selected service intake and contract/corpus revision in the contribution receipt. After the parent PRs merge, reconcile the contribution with actual `master`, retarget its PR and rerun affected checks. The integration owner controls this order and shared-file arbitration; a clean textual merge does not prove compatible money semantics.

A first services slice can qualify and merge after its parents without waiting for wallet completion: useful candidates are real database replay/checkpoint corrections, exact-value component handling and fixture consumers. Its completion claim must match the tested behavior. P3-05 live B qualification waits for H4/H5; it is not a required check for merging the foundation or an otherwise complete independent service correction.

Before implementation, fill this small assignment header in the contribution PR; it does not require another planning document:

| Assignment field | Required value |
|---|---|
| Owner / reviewer | One S owner; N reviews acceptance, W reviews the real transaction fixtures |
| Package / allowed paths | Named P3 package and bounded substeps from this file |
| Base and shared inputs | Exact foundation, intake and H1/corpus revisions; pending fields named |
| First deliverable | Small independently testable behavior and actual acceptance command |
| Next join | Exact H1 field or H4/H5 fixture needed; work continuing in parallel |

## 3. Required input table

The following fields must have explicit values or an explicit pending status. A method name, inherited prefix or nonempty JSON response is insufficient. Final measurements and public-release evidence need not block implementation of already settled fields. Core #33 now has an **implementation-candidate** H1 contract and corpus for the fields it specifies. Mark those candidate fields **AVAILABLE FOR CONSUMER IMPLEMENTATION, NOT RELEASE QUALIFIED** after checking the exact source/corpus revision; keep absent or changing fields **WAIT** with their C/N producer. Do not treat the candidate as released binaries or as proof of live service behavior.

| Input | Authoritative producer and minimum receipt | Dependent work waits for | Work that can continue |
|---|---|---|---|
| Baseline / PR #20 intake | Integration: source commits, relevant selected patches and exclusions | Applying a conflicting borrowed implementation | Source inspection, reusable tests and identifying actual gaps |
| Immutable identity | C/N, H1: chain/genesis identity, trusted configuration, concrete development profile, endpoint validation rules | Real endpoint/DB binding and final network examples | Error states and reconnect tests using clearly synthetic identities |
| Amounts and counters | C, H1/P0-12: atomic unit, allowed ranges, canonical wire form, overflow rules; S selects sufficient exact SQL representation | Final interoperable DTO/storage assertions for undecided ranges | Auditing float conversion, boundary-test structure and explicit parse failures |
| Address and script | C, H1: canonical address/encoding, version/network binding, script bytes/class and valid/reject vectors | Final parser acceptance and genuine B output interpretation | Mapping current consumers and unsupported-format handling |
| Accepted state and maturity | N with C, H1/H5: observation versus acceptance, virtual UTXO versus history, processing context, reorg transitions and maturity inputs | Live authoritative money/maturity assertions | Durable replay structure and synthetic removal/addition tests |
| RPC/API capabilities | N supplies qualified node methods, history/cursor limits and source assumptions; S maps supported public responses and errors | Claims requiring unavailable or unqualified node data | Explicit unavailable/stale responses, bounded retries and consumer DTO tests |
| Transaction identity | C, H1: canonical txID/outpoint, full-hash/witness relationship and canonical encodings | Final deduplication/provenance assertions | Auditing existing keys/relationships and duplicate-observation handling |
| Shared live ledger | N/W/integration, H3/H4: actual reward/payment/change/restore outpoints, atomic values, acceptance/maturity and observation checkpoints | P3-05 live money E2E and those demonstrated reward branches | Component, real-DB and fixture-consumer tests with accurately limited claims |

S returns H1 consumer feedback: can the implemented languages round-trip identity/address/amounts and distinguish raw bytes, canonical monetary entities and accepted state without guessing? The proposed common specification/corpus remain C-owned; a service-specific copy must not become an independent protocol definition.

Where reward attribution needs a new RPC, N must establish its mapping to accepted rewards and processing context. An endpoint returning an amount does not establish correctness. S consumes that qualified result and independent expected ledger; it does not derive rewards from the current miner address or invent fees from unresolved inputs.

## 4. Start now: inspect and complete independent slices

### First assignable task: one durable acceptance/checkpoint update

For a full S owner, begin with the existing **P3-02 accepted-effect/checkpoint boundary**, using the actual PostgreSQL test database and existing transaction/block representations. This is more useful than trying to finish every service concurrently. A frontend-only contributor uses section 7 instead.

| Source seam verified at the recorded revision | First inspection/change |
|---|---|
| `services/indexer/VirtualChainProcessor.py`, `__update_transactions_in_db` | Trace removal and acceptance effects, their separate commits, the last complete prefix and in-memory start point |
| `services/indexer/helper/KeyValueStore.py`, `set` | It creates its own session and commits the cursor independently; include the required cursor change in the selected recovery unit instead of relying on that success alone |
| `services/indexer/main.py` and `dbsession.py` | Check saved-cursor startup and the actual session lifecycle; an empty database/latest-parent fallback does not establish coverage |

1. Write the expected rows and checkpoint for one small disposable batch before invoking the updater. Cover a previously accepted transaction removed from the view, an accepted addition and repetition of the same response, using valid existing representations. Keep raw observations distinct from accepted effects.
2. Select one coherent SQL transaction or demonstrate the existing recoverable unit for effects plus checkpoint. A small session-aware change to the existing helper is sufficient when applicable; do not introduce a transaction framework or a second cursor store.
3. Prove that required transaction/input/output data and mappings are available before advertising the relevant prefix. If a prerequisite is absent, retain the incomplete batch for retry and leave the affected view incomplete. Presence of an accepting-block row alone is insufficient.
4. Interrupt at the actual commit boundary, restart from the persisted checkpoint, replay and compare with the independently declared clean result. Update the in-memory cursor only after the corresponding durable result; duplicated responses must not count money twice.
5. Deliver the changed boundary, real-DB command/results, defined view/coverage and retained limitations. This closes only the tested P3-02 slice. It does not qualify B's future address bytes, all balance projections or P3-05 live payments.

Use an isolated test database with an explicit disposable identity; refuse destructive setup against an unmarked database. Existing node semantics and clearly labeled synthetic rows are enough for this component result. Final B field semantics still come from the relevant C/N handoff. No new node endpoint, event bus or production deployment is needed for this first task.

### P3-01 — Choose the actual service surfaces and reuse

1. Read the pinned implementation and relevant PR #20 diff before modifying it. Record selected changes, already present behavior and remaining B-specific gaps. Wholesale import or completion of PR #20 is not required for independent work.
2. Enumerate current address/script/amount/score/ID consumers across indexer, API, socket and browser. Record each wire and storage representation; retain actual script version/bytes separately from a script-class label.
3. Record the selected topology and separate claims for current funds and history, using the decision boundary below. Name required node/source capabilities. Do not select a smaller history claim just to make an unavailable source pass.
4. Create or extend the expected-data fixture consumer in existing tests. Use one shared fixture identity and agreed transitions; synthetic data stays labeled synthetic until a producer supplies real H3/H4 evidence.
5. Audit PR #20 harness reuse. At the inspected synchronization source, the explorer E2E Makefile still has a fixed readiness sleep and a `seed` target that only prints success. Neither establishes fixtures or B readiness; consume the relevant qualified correction or repair the bounded gap.

**Independent receipt:** consumer map, selected intake, missing exact fields, runnable focused fixture/component checks and the next producer input. A reviewable contract/test slice may finish before live PQ payment support.

**History decision for the first controlled join:** use a fresh isolated development chain/database and a local source able to serve the complete genesis-to-target fixture history. N supplies the actual start/target and source capability; S proves replay before claiming coverage. If the range is unavailable, keep that live check open and continue independent component work. A separately selected bounded-history profile needs an explicit start, supported starting ledger and owner-approved claim; current UTXO availability alone cannot establish historical acceptance coverage. S must not turn a missing archive or invalid cursor into an implicit latest-tip reset or a smaller public-history promise.

### P3-02 — Inspect and correct durable processing

1. Trace raw insertion, transaction/block relationships, input/output rows, acceptance, derived address views and cursor writes in the selected code. Identify the real SQL transaction boundaries.
2. Choose the smallest coherent accepted-effect/checkpoint unit using existing sessions and one ordered updater. Apply removals/additions and advertise only a fully durable prefix; no new distributed locking service is needed.
3. Prove idempotent replay with a real test database where SQL behavior matters. Duplicate observations must preserve block associations and count a canonical monetary output once.
4. Interrupt before/after relevant commits and cursor writes; restart and compare with a clean replay. A cursor helper committing independently of effects needs correction or a demonstrated recovery design.
5. Keep unresolved previous-output references retryable through existing processing. Do not permanently advance mapping progress or substitute zero value/fee when the predecessor is missing.

These corrections can be reviewed independently if expected state is explicit and actual tests pass. Synthetic replay validates that slice; it does not qualify the final B address, reward semantics or live wallet path.

### P3-03 — Prepare truthful consumer behavior

1. Prepare exact-value handling and display boundaries; final interoperable assertions consume the relevant H1 fields. Retain exact integers until formatting; never round-trip a formatted balance into payment data.
2. Prepare distinct loading, stale, incomplete-history, wrong-chain, unsupported and verified-zero states. Empty data or a dependency error cannot imply a verified zero balance.
3. Implement bounded authoritative refresh after socket hints, reconnect or a missed/reordered event. Coalesce duplicate refreshes; the API remains usable during socket outage.
4. Keep fixture UI tests tied to shared IDs/values/transitions. Do not manufacture a separate browser ledger that happens to make the test pass.

## 5. After relevant H1 fields: integrate B contracts

### P3-01 — Complete the shared representation

1. Consume the selected common vectors in each participating language. Reject malformed/unsupported address versions, wrong network binding and invalid monetary inputs explicitly.
2. Cover zero, supported maxima, aggregate bounds, negative/fractional/exponent inputs where forbidden and long valid addresses. Check SQL sums as well as individual rows and JSON round trips.
3. Separate canonical transaction/outpoint identity from observed full-hash/witness provenance. Multiple appearances or valid byte representations cannot create duplicate receipts or spends.
4. Specify timestamp units, deterministic pagination ordering/tie-breakers and cursor view semantics. An invalidated view triggers explicit refetch/restart rather than silent omission or duplication.

### P3-02 — Bind completeness, acceptance and recovery

1. Bind the existing database to the intended immutable chain, schema and declared coverage. Validate every RPC endpoint at initial connection, reconnect and failover; a synchronized node is not proof of correct chain or retained history.
2. Define clean start/backfill against an available source range and a recorded target. A latest-tip start cannot claim full history; a lagging replacement must not reset a verified cursor to its own tip.
3. Require raw input/output data and necessary mappings before advancing the advertised accepted prefix. Observed transactions do not produce accepted balances by themselves.
4. Apply accepted creation/spending effects once. Reverse/reapply them on reorg while preserving raw observations; restore an input only under the resulting accepted creation/spend state.
5. Bridge backfill into live processing with checkpointed, idempotent overlap. Reconcile acceptance changes occurring during backfill before declaring the target covered.
6. Flush the final small batch within a declared bound and during supported graceful shutdown. Verify crash recovery without assuming graceful shutdown occurs; no subsequent mining may be required to expose the last payment.
7. Expose raw, acceptance and required derived-view progress. Missing history/pruned cursor/failed updater makes the affected capability incomplete or unavailable; preserve verified data and use an explicit supported recovery route.

### P3-03 — Expose the same state through API/socket/browser

1. Return exact values, actual script fields, canonical identities and accepted/spend states for included endpoints. Explorer balance and wallet-available balance remain explicitly different categories.
2. Reuse the existing socket with a minimal chain/version/state reference. Events are refresh hints; deduplicating them is not a substitute for authoritative state reconciliation.
3. Make readiness depend on required DB access, application RPC, intended chain and usable view progress/freshness. Process liveness, a TCP connection or `isSynced` alone cannot qualify readiness.
4. On timeout, unsupported response or wrong-chain failover, return the affected capability's error/stale state. Cached values may remain visible only with that status.
5. Configure B's transparent profile. Existing stealth labels/settings do not implement A. No new public invoice endpoint, owner mapping or chain-wide A flag is needed.

### P3-04 — Change storage only when necessary

1. For every proposed migration, state why existing fields cannot express the agreed B data/range/progress. Prefer the existing schema and accepted-state query corrections where sufficient.
2. Use existing migration facilities and the smallest explicit version transition. Record supported readers/writers, retry point and unsupported old-reader behavior.
3. Test actual old data, interruption/retry and consistent backup restore in a separate test instance. Withhold affected readiness during partial migration.
4. Require a semantic reason and an available recovery source before a full reindex. Record an explicit no-migration result where appropriate; later A does not require reindexing unchanged B chain data.

Only the explicitly supported predecessor schema needs a compatibility path. Do not build migration support for every historical experiment. A documented reset/rebuild of disposable development fixtures may be the selected setup procedure; it is not an upgrade or rollback procedure for an existing durable public chain.

## 6. After H4/H5: close P3-05 with real money evidence

P3-05 joins the existing wallet/mining and service results. Mining #34 provides candidate profile/bridge/reward-network behavior as a **sibling** of this work; it does not by itself supply the H3 covered-wallet payout or H4 paid/restore fixture. H3 may provide early valid funding after W's H2; full reward-edge qualification remains N-owned. Do not wait for physical ASIC evidence to run software-mined local integration, and do not present that run as hardware qualification.

The H5 input here is the agreed acceptance/checkpoint/coverage interface. This integration produces H5's final live evidence; it does not wait for that same evidence to exist already.

1. Consume the shared real reward → maturity → payment/change → receive/spend → restart → restore/spend ledger. Record exact node/wallet/service commits, profile digest, transaction/outpoint IDs, atomic values and checkpoint.
2. Start clean controlled services with verified dependency readiness and actual fixture presence. Use bounded condition-based waits; missing binaries, methods, source history or required scenarios fail rather than skip successfully.
3. Compare node, independently queried SQL, REST and browser for those exact IDs and values at the same checkpoint, after the index covers it. Socket observations demonstrate delivery/recovery, not a separate balance authority.
4. Hold the controlled checkpoint stable or detect change and reconcile/retry within the declared bound. A temporary pause in test mining is sufficient; do not build a production snapshot protocol.
5. Exercise duplicate batches, interrupted restart, removed/reaccepted transactions, fresh backfill, reorg during backfill, last sub-batch without later blocks, delayed prevout mapping and endpoint failover.
6. Exercise dependency outage and browser reconnect/missed notifications. Require honest unavailable/stale state, then authoritative recovery with no duplicated balance or unexplained missing history.
7. Produce the compact evidence receipt below. Preserve assertion failure status even if cleanup succeeds; publish sanitized diagnostics, not test wallet secrets or private recovery inputs.

**Done for P3-05:** integrated real money/service results at one identified revision and declared coverage. Passing parser/UI mocks, unrelated nonempty API lists, screenshots or an existing workflow cannot replace this result. Direct-node wallet operation does not depend on explorer startup; S's live join is a qualification dependency, not a reason to stop independent core work.

Use this evidence boundary when reviewing a slice; one PASS does not silently qualify the other rows:

| Claimed result | Minimum evidence | Remaining dependency |
|---|---|---|
| Component representation | Shared vectors, boundary values and explicit failures on included surfaces | Final H1 fields for an interoperable B claim |
| Durable SQL correction | Real database interruption/replay versus clean expected state | Live B fixture for P3-05 |
| Complete declared history | Supported source range, backfill/live cutover and derived coverage at a checkpoint | An archive if the selected source cannot serve that range |
| Current accepted accounting | Accepted creation/spend/reorg checks against qualified node semantics | No automatic claim of complete historical receipts or wallet availability |
| Browser recovery | Same fixture IDs/values after missed/reordered events and authoritative refresh | Real H4 inputs for live B qualification |
| Live service money path | H4 ledger and node/SQL/API/browser agreement, including recovery | Broader N/W and public-release gates remain separately owned |
| Release preparation | Exact artifacts, clean install and supported recovery receipt | P3-08 authorization and all applicable release qualifications |

Identity checks catch accidental cross-chain selection; they do not establish a malicious RPC server's truthfulness. Record the selected own-node/approved-source trust assumption. This assignment does not introduce a trustless light client.

## 7. Frontend-only assignment

Assign only P3-03 browser/consumer substeps when the contributor does not own Go/Python/database behavior. The full S owner supplies canonical DTOs, valid/invalid examples, accepted-state transitions, a fixture checkpoint and clear errors.

The frontend contributor owns `services/explorer/` and its relevant tests: exact amount rendering, canonical address/transaction links, state labels, loading/stale/incomplete/unsupported/zero distinctions, socket reconnect and authoritative refetch. API shape changes are proposed to S before implementation.

They return evidence for the same fixture IDs and checkpoint. They do not redefine monetary acceptance, fee rules, rewards, wallet available funds or database progress. An independently complete frontend slice may merge after its parents; closing the whole service E2E still needs P3-02/P3-05 and a full service owner.

## 8. Release contribution: P3-06/P3-07, with P3-08 retained by integration

### P3-06 — Prepare the existing bundle and runbook

1. Record exact source/toolchain/lockfiles/features/target, artifact hashes, profile/protocol revision and storage compatibility for the selected Linux x86_64 development profile. Do not silently add another platform or public-release claim.
2. Reuse one configuration path and validate repeated identity settings against the shared manifest. Start public views in order: identity-checked node/source and history availability, indexer, ready API/socket, explorer.
3. Document the actual topology's RPC/Stratum exposure, transport/authentication and secret locations without publishing secrets. Coordinate root Compose/workflow/manifest edits with integration.
4. Verify a clean install and supported recovery with only the bundle/runbook; no hidden SDK checkout or private dependency. Record measured resources and known limits for that configuration.

Wallet creation/backup may precede network startup. Wallet balance/send waits for its selected qualified discovery source; a direct-node wallet does not wait for services. Preparing the bundle does not require a public launch date or completed physical-device review.

### P3-07 — Rehearse the declared demonstration

1. Use a distinct demonstration identity, test assets and explicit reset/history policy. Reuse the real fixture and supported wallet recovery operation; do not collect users' backups.
2. Rehearse node replacement, indexer resume, restored service database/configuration and RPC outage, then verify another actual payment/spend. Restart alone is not lost-disk recovery.
3. Record artifact/fixture IDs, resource observations, operator commands and remaining qualifications. Local/demo success does not qualify public B or authorize paid hosting/public deployment.

### P3-08 — Supply evidence; integration owns the decision

S supplies the qualified artifact/service results, recovery limits and remaining gaps. The project owner/integrator assembles all applicable G0–G5/G7–G9 results, independent review, hardware/supply evidence and the release decision. Only that authorized release publishes the same qualified artifact set.

Preserve durable chain identity, accepted history and ownership. A rollback must respect schema/consensus compatibility; it cannot reset genesis or silently replace the asset. Public launch, communication and live-network changes are outside this implementation assignment.

## 9. Verification commands and evidence receipt

The following entry points were inspected at synchronization source `f9e14aa70fd548a9c395a0ebe8804e12ce4c8e4b`; they were not executed by this planning change. Recheck scripts/configuration on the actual implementation head before use.

| Working directory | Existing entry point | What it can establish |
|---|---|---|
| `services/api/` | `make test-unit`; `make build` | API short/race tests and build; selected integration checks are still separate |
| `services/explorer/` | `npm ci`; `npm test`; `npm run typecheck`; `npm run build` | Existing frontend dependency installation, component checks and build |
| `services/explorer/` | `npm run test:e2e` | Browser checks only after the selected live profile/fixtures are established |
| `services/e2e-tests/explorer/` | `make test-only` | Existing pytest suite against a separately verified running environment |

Sources: [API Makefile](../../../services/api/Makefile), [explorer scripts](../../../services/explorer/package.json), [service E2E Makefile](../../../services/e2e-tests/explorer/Makefile). Do not use the inspected `make up`/`seed` success messages as readiness evidence. Select and record the real database, Python regression, migration/restore and live B invocations when their implementation/profile exists; this plan does not invent test targets or imply an unexecuted PASS.

Every contribution receipt records:

- Package/substeps and exact completed claim: Defined, Implemented or Qualified.
- Source/base/intake commits, contract/corpus/profile revision and selected capabilities.
- Changed files, focused commands, actual outcomes and reproducible fixture/evidence locations.
- For live checks: public tx/outpoint IDs, atomic values, checkpoint, coverage and measured lag/recovery bounds.
- Missing inputs, failures, unsupported cases and the next consumer; secrets stay in the isolated test environment.
- Shared-file coordination and the checks affected by rebasing or a changed producer contract.

Keep this receipt in the existing PR/evidence output. Do not introduce a reporting service, second fixture generator or mandatory PR per substep.

## 10. Estimate and stopping rule

Use the existing Phase 3 estimate as a planning envelope, not an additional budget: shared service representation **350–800 LOC**; index completeness/restart/reorg/minimal migration **400–900**; API/socket/browser consistency/readiness **300–650**; product fixtures/release/recovery harness/manifests **400–900**; whole phase **1,450–3,250**. These include handwritten tests/configuration and exclude already completed PR #20 code and Phase 1/2 work.

These groups are not per-task promises or a frontend-only estimate. Existing estimate confidence is 5/10 overall and 4/10 for indexing work. Re-estimate after selected reuse and the first real backfill/reorg slice; do not count the same fixture, contract or release configuration twice.

Stop a slice when its declared behavior and material failure cases pass on the recorded revision, its consumer can reproduce the result, and remaining joins are explicit. Repeat review/testing for a concrete unresolved risk or changed input. Missing H4, hardware or launch authorization gates only the results that need it; other complete service contributions can continue.

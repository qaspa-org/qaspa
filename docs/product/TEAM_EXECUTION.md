# Qaspa — Execution, Parallel Work and Team Handoffs

**Status:** Instructions for the existing plan; the named W/S assignment and Public Testnet split below are owner-approved. Assignment is not evidence of completed implementation.

**Start:** [Execution map](README.md). **Risks:** [Risk register](RISK_REGISTER.md). **Evidence:** [Qualification plan](QUALIFICATION_PLAN.md).

**Current execution arrangement:** [Foundation and assignment cards](execution/README.md) select the sync → MVP → sibling-contribution stack and its start/wait boundaries. The owner keeps C + N + integration; Artem (`artemrootman`) owns W (#58) and S (#55). The initial implementation profile is native Linux x86_64 on a controlled local/development network. Exact protocol fields and runtime results remain outstanding implementation inputs, not facts established by these cards.

For implementation-level input/output ordering, use [detailed H0–H7 handoffs](details/DELIVERY_HANDOFFS.md). Its full package map covers the same 49 tasks, with logical data/validation/accounting contracts and composed-failure checks linked by responsibility. It is not another backlog or an instruction to create a PR per handoff.

## 1. Scope and starting a package

B ships first; A reuses released B money semantics. The existing 49 work packages remain the scope. Handoffs subdivide them; they do not create a second backlog or require 49 PRs.

One owner assembles each package and its evidence. Other contributors take nonoverlapping code or review. Required independent cryptographic review remains separate; another coding agent's approval cannot replace it.

1. Read scope, compatibility invariants, the relevant phase, D-items and risk rows.
2. Pin the actual source baseline and incoming contract/corpus revision. Inspect touched code; paths in a plan are starting points, not promises about later branches.
3. Identify provisional fields. Never invent protocol bytes, expected balances or fallback behavior to fill a missing contract.
4. Start independent work immediately; wait only for the specific input a dependent step consumes.
5. Deliver a reviewable patch and focused evidence; integrate before stacking many dependent changes. Individually green branches do not qualify their combination.

Use existing modules, wallet storage, harnesses and services. B owns the common output/signer/mass/key-inventory/recovery foundation. A adds invoice behavior. Pool accounting, public faucet, Flutter, on-chain KEM, new privacy cryptography, distributed wallet coordination and generic migration/event platforms are excluded unless separately selected.

Resolve ordinary implementation choices locally. Escalate a concrete change to an accepted security claim, money rule, address format, release scope or public launch. Do not reopen accepted choices or require repeated approval for routine reversible engineering. A checklist in the coordinated workstream suffices; no new management service is needed.

## 2. Responsibility lanes

| Lane | Owns | Main source areas | Boundary / reviewer |
|---|---|---|---|
| C — common contract | P0; P1-01/02/03 | Crypto/address/txscript, hashing/validation, shared signer/mass adapters | One byte/semantic contract; W reviews key use, N consensus/rewards, S representation |
| W — wallet/recovery | P1-04–P1-07; wallet part of P1-08; P4 | Wallet storage/accounts/generation/recovery/CLI | Reuse C's contract; no second signer or wallet-defined consensus |
| N — mining/network | P2; reward/node part of P1-08 | Consensus, identity/configuration, Stratum and integration harness | C's contract + W's covered payout keys; pool custody/accounting excluded |
| S — services/release | P3 and service E2E evidence | Indexer/API/socket/browser, workflows/release | Exact identity/amount/acceptance; block appearance alone is insufficient |
| Integration responsibility | Baseline, shared-file arbitration, joins/impact and cross-lane H4/H6/H7 evidence assembly | Contract/corpus, shared manifests, integrated branch | Consume lane-owned results; one lane also holds this role, not a mandatory fifth contributor |

P1-03 implements resource/policy primitives; P2-04 exercises them through relay/miners; S consumes them. P1 owns covered-key inventory; P4 calls it. P2 owns reward fixtures; P1/P3 consume them. Do not count or implement these foundations twice.

| Team size | Practical split | Serial seams remain |
|---|---|---|
| Two | C + N; W + S; alternate cross-boundary review | Bytes/sighash, baseline intake, first money-path join |
| Three, current owner-led arrangement | Owner: C + N + integration; teammate W; teammate S | Canonical contract edits, early H2/H3 and final evidence integration |
| Four or more | C, W, N, S; extras take review or a named test/platform slice | No parallel competing authors of consensus/storage semantics |

Split by responsibility, not language alone. Rust/Go/Python/JavaScript implementations consume one address/amount/state contract and shared vectors.

**Public Testnet (9 December 2026):** follow the [owner-approved Public Testnet execution split](QASPA_MVP.md#public-testnet--owner-approved-execution-split-9-december-2026). C/N own the single public identity, profile, Genesis, seed/bootstrap and node-side evidence; Artem owns Wallet compatibility and Services deployment preparation/recovery, including #55 and #58. Integration coordinates #60 and the exact-source combined receipt, and arranges a non-author runbook rehearsal. Faucet is deferred; use ordinary transfers of matured mined test funds. Live publication/hosting requires separate owner authorization.

## 3. Concrete handoffs

These are references to existing packages and small artifacts in the planned contract, corpus or existing workflow output. They are not new services, approval ceremonies or mandatory standalone files.

| Handoff | Producer and minimum contents | Consumer / acceptance |
|---|---|---|
| H0 — baseline | Integration/C: SHA/tree, relevant PR #18/#19/#20 dispositions, opcode/version map, profile | All lanes identify their source; unrelated upstream work is not a blanket blocker |
| H1 — candidate contract | C/P0: identity, output policy, suite/context/preimage/encoding, vectors, resource formulas and explicit provisional measured values | W/N/S implement settled interfaces; final measured/reviewed freeze still gates release |
| H2 — ownership/coverage | W/P1-04: generate/persist/verify-coverage/reserve/expose/restore operations, writer rules and failures | N gets a covered test reward destination; B send/change and A reuse this boundary |
| H3 — early funding | N/P2-01–P2-03: dev identity, real PQ reward, amount/outpoint/acceptance, maturity condition, exact node/fixture revision | W can complete P1-08/recovery without waiting for all P2-07 cases or physical ASIC; those retain their own gates |
| H4 — first money path | W + C + N/P1-08: reward → mature → pay/change → receive/spend → restart → restore/spend | S creates live accounting fixtures; N extends DAG/network cases; mocks/preallocation alone are insufficient |
| H5 — public state | N + S/P3-01/02: acceptance authority, entity keys, exact amounts, cursor/coverage meaning, observation checkpoint and reorg fixture | API/socket/browser and discovery agree; socket events alone are not authority |
| H6 — qualified then published B set | Integration assembles lane/review results: exact candidate artifacts, final contract/corpus/parameters, evidence and representative data/backups | Publish that same qualified set and record release references; A then tests actual released B artifacts, not a rebuild labeled B |
| H7 — A proof | W/P4 with N/S: populated upgrade, recovery/late payments, unchanged B node/core-service matrix and privacy review | A stays in scope; required consensus/relay changes fail this handoff and return to design |

An early handoff is not completion of the producer's entire package. H3 unblocks wallet work; full reward arithmetic, maturity, DAG branches and spends still qualify P2-03/P2-07.

## 4. Waves and actual parallelism

| Wave | C | W | N | S | Wait only for |
|---|---|---|---|---|---|
| W0 — inspect | Baseline/policy, crypto dependency, digest/address options | Storage/export/import, lifecycle, failure cases | Identity/genesis/rewards, bridge, hardware availability | PR #20 reuse, cursor/coverage, amounts/state, harness gaps | No final bytes needed for inspection |
| W1 — interfaces | H1/corpus slices; verifier/signer/resources | H2, durable storage/coverage and error behavior | Dev genesis; rewards after H1 and covered destination from H2 | Parser tests, expected-data model, fixture orchestration | Relevant fields, not final G0 or hardware |
| W2 — money path | Resolve shared primitive mismatches | Real send/change/restore and CLI | H3, relay/maturity, Stratum preparation | H4 connected to index/API/browser | H3 + supported P1 primitives, not whole phases |
| W3 — failures | Review findings/resource measurements | Crash/retry/stale restore/rescan/exhaustion | DAG rewards, partition/reorg/sync, actual ASIC when available | Cursor/backfill/reorg/restart, packaging and demo | Each scenario's inputs; hardware blocks its applicable gate only |
| W4 — B evidence | P0-15/review and affected retests | Supported platform/recovery proof | Final network/miner qualification; preserve B | Release rehearsal/manifest/runbook | Every applicable B release gate |
| W5 — A | Review attempted contract changes | Invoice/reservation/lifecycle/populated update | Unchanged B node/miner proof using H6 | Unchanged B public-data behavior and optional A UI | Design may start earlier; final proof needs H6; enablement needs G6 |

W0–W5 are coordination waves, P0–P4 implementation phases, and product P0/P1/P2 priority labels a separate vocabulary. A wave is not a calendar promise or an all-team barrier.

### Serial seams with one authoritative answer

1. Select the baseline before reserving opcode/version bytes.
2. Settle identity, commitment/address layout and signing domain before publishing interoperable destinations or signing public money.
3. Persist key material and verify recovery coverage before exposing receive/change/reward/invoice destinations.
4. Join real funding and wallet primitives before claiming money E2E.
5. Persist authoritative effects and progress consistently before advancing durable index checkpoints.
6. Freeze qualified B artifacts before claiming compatibility with released B behavior.

Other work continues around these seams. A missing artifact is a scoped dependency, not a reason for all contributors to stop.

## 5. Shared files and integration

| Surface | Single owner while editing | Others do |
|---|---|---|
| Planned `docs/protocol/PQ_PAYMENT_V1.md` / `testing/fixtures/pq_payment_v1.json` | C/integration | Propose fields/vectors with consumer/expected result; review one revision |
| Opcode/class tables, validation policy, resource constants | C with N review | Use selected revision; no private constant forks |
| Wallet schema, coverage/allocation and writer boundary | W | Request small shared operations; A does not bypass B's storage owner |
| Identity/genesis/parameters/reward fixture | N with C review | Consume the same profile; record dev overrides |
| Index schema/cursor and API/socket state contract | S with N/W review | Supply assertions; do not invent a separate meaning of paid |
| Shared manifests/lockfiles/CI/release configuration | Integration or one delegated lane | Batch intentional changes; avoid unrelated churn |

Use separate worktrees/branches or explicit nonoverlapping file ownership in a shared workspace. Never concurrently write the same file or modify, reset or overwrite another contributor's uncommitted work. Shared workspaces are supported when ownership is respected. Accepted product planning is on master; the [current foundation](execution/README.md) carries it into the selected sync-based execution branch. PR #18/#19/#20 and synchronization #29 retain their owners; citation is not authorization to mutate them.

The first MVP foundation PR has a bounded core completion claim. Wallet/services are reviewed as sibling contributions based on it, then retargeted to master after their parents merge; they are not merged back into core to turn its scope into the entire MVP. Their early independent slices can finish before live H4/H5, while all outstanding funded/recovery/service assertions remain attached to the original packages. The shared final B qualification still consumes the actual combined result.

Integrate in dependency order: contract/corpus → primitives/covered storage → funding/money path → network/services → final release freeze → later invoices. Small contribution branches may implement this order within one coordinated workstream; no new PR per phase is mandated.

Before integration, re-read the target head and relevant differences. Resolve semantic conflicts in the producing layer, regenerate affected vectors once and rerun impacted checks. Conflict-free text merging is not compatibility proof. Use a guarded update, never force-push over a changed head.

## 6. Copyable task brief

```text
Task/package: P?-?? and bounded substeps
Stage/profile: B or A; local/demo/public candidate; supported platform
Owner / reviewer / integration contact: agreed responsibilities
Baseline: repository + exact SHA; handoff/contract/corpus revision
Goal: observable behavior, including its important failure behavior
Read first: relevant phase, D-items, risks and qualification cases
Allowed changes: source areas and shared-file arrangement
Inputs: artifacts/vectors/fixtures and exact provenance
Missing input: exact field/artifact; independent work that can continue
Implement in order: minimal phase steps, without new scope
Do not add: excluded formats/fallbacks/services/platforms/migrations
Done: code + focused tests + actual results + known limits
Handoff: exact commit/diff, invocation, sanitized evidence, next consumer
If blocked: concrete incompatibility and smallest decision required
```

**Example — wallet:** Assign P1-04 to W on an exact H0/H1 revision. Inputs are existing storage/export/import and minimal key metadata. Implement durable replacement, verified coverage and serialized allocation, preserving the common signer/output contract. Deliver interruption/restore evidence with synthetic keys and H2 for N's reward destination. Invoice journals, cloud backup, HD derivation and hardware-wallet integration are excluded. Full reward-funded restore joins later in P1-08; it does not block writing the primitive.

**Example — services:** Assign P3-01/02 to S after public fields are defined. Start with the expected-data fixture model and existing ingestion code. Add consistent effects/checkpoints, idempotent replay and honest incomplete-history state in the existing DB/process. Consume H3/H4 for live assertions. A second indexer, event bus, public invoice registry and pool accounting are excluded. Stubs can support development but are not live B evidence.

## 7. Review loops and stopping rule

| Round | Question | Required output |
|---|---|---|
| 1 — contract/scope | Are accepted requirements owned? Any contradictory or deferred security/format/recovery choice? | Concrete gap, impacted package and smallest correction |
| 2 — failures | What happens around writes, timeouts, restart, reorg, restore and upgrade? | Observable recovery behavior and focused assertions |
| 3 — independent consumer | Can the next lane use the artifact without guessing? Any cycle/duplicate owner? | Agreement on fields, evidence and missing prerequisites |
| 4 — integration/impact | Does the combined revision preserve scope, compatibility and applicable gates? | Integrated revision, affected checks, remaining findings and disposition |

Use another lane as reviewer where possible. Review from the consumer's perspective; do not silently edit producer-owned files. Resolve a concrete finding, then recheck the boundary. Further rounds require an unresolved material risk or changed input, not a target count or repeated green tests.

This documentation update applies these rounds to planning/traceability only. The [risk register](RISK_REGISTER.md) records findings; implementation needs its own code/runtime and required independent security reviews.

## 8. Minimal progress record

| Package | Owner | Baseline / inputs | State | Evidence / limit | Next dependency |
|---|---|---|---|---|---|
| Example only: P1-04 | W | H0/H1 revision | Not started / In progress / Implemented / Qualified | Exact commit/scenarios when available | H2 consumer N |

Keep one such table in the coordinated implementation workstream. Record Defined, Implemented and Qualified separately. Name queued jobs, missing ASIC/review or incomplete history with the affected gate. Continue unrelated work; do not duplicate jobs or weaken requirements for a green status.

A handoff is complete when the consumer can reproduce the relevant result from supplied revisions/fixtures, knows its limits and can name the remaining join. No extra reporting hierarchy is needed.

When a task needs deeper review, inspect its source inputs, logical data ownership, atomic ordering, composed failures, consumer use and integrated evidence impact. Treat these as six focused questions; repeat only the affected checks when an answer changes. One source owner resolves a shared rule, then all consumers adopt the same revision.

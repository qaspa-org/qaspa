# Qaspa Product Plan — Execution Map

**26 December 2026 · First public Testnet.** Use the [full autonomous implementation goal](execution/testnet-87/GOAL.ru.md) and the [ML-DSA-87 and QuHash plan](execution/TESTNET_87_QUHASH.md) for the updated engineering sequence, measured source comparison, estimates and qualification. See the [owner choices](execution/testnet-87/OWNER.ru.md), [parallel schedule](execution/testnet-87/PARALLEL.md) and [implementation guides](execution/testnet-87/README.md). Keep the 44/MuHash profiles separate.

**Planning snapshot:** 8 December 2026. Live implementation state is in [STATUS.md](STATUS.md); release gates are rolled up in [LAUNCH_READINESS_CHECKLIST.md](LAUNCH_READINESS_CHECKLIST.md); the residual LOC and acceptance ledger is [REMAINING_WORK_LEDGER.md](REMAINING_WORK_LEDGER.md).

**Current priority map — 12 December 2026:** [Priorities, full-PQ assurance and evolution](PRIORITIES_AND_EVOLUTION.md) collects the next B/MVP, state-security, Mainnet and optional-privacy decisions in one place, with urgency, conditional LOC and the changes that become expensive after funds exist. It links the existing authorities below and does not create new packages or release gates. Cryptographic review follows the [owner-assigned internal review mode](DECISION_REGISTER.md#1b-owner-assigned-cryptographic-review).

**Accepted direction:** Stage B first; Stage A later on the same chain. B includes the common compact PQ payment, change and reward format. The first A release adds invoice behavior over the unchanged released B consensus and relay rules.

**Historical planning result:** Detailed planning and source review. Substantial B implementation and qualified runtime evidence have since landed; see the current priority map and exact-source receipts. Implementation, runtime qualification and public launch remain separate completion states.

**Execution start, 6 December 2026:** use the [selected foundation and parallel assignments](execution/README.md) for the actual sync → MVP → contribution bases, current source intake, first Linux x86_64 profile and precise start/wait boundaries. The owner keeps core/mining/integration; wallet and services have separate task briefs. Earlier inspection SHAs below remain historical evidence.

**8 December 2026 research/status update:** [Current research index](research/README.md) separates current decision evidence from historical experiments. New [RQ-18 mining launch/pool source collection](research/MINING_DECENTRALIZATION_AND_POOLS_2026-12-08.md) gathers sources without selecting a design. This is a research overlay, not a change to accepted B-first/A-later or existing packages.

**7 December 2026 architecture research update:** [First-pass Kaspa PQ comparison and RQ-01–RQ-12](research/KASPA_PQ_ARCHITECTURE_COMPARISON_2026-12-07.md) plus the [second-pass security/practicality analysis with RQ-13/RQ-14](research/KASPA_PQ_DEEP_TRADEOFFS_2026-12-07.md). They analyze authenticated UTXO history vs snapshots, hash queue vs canonical Merkle/Utreexo, full script costs, NIST parameter limitations, unsafe legacy ZK verifiers, address hash security, wallet random batches vs deterministic keys and real throughput. **Research is not protocol approval**, is not additional MVP packages, and does not alter Stage B→A. The [RQ-01–RQ-18 criticality and C/W/N/S handoff matrix](research/MVP_DECISION_IMPACT_AND_HANDOFFS_2026-12-07.md) distinguishes the actual decision deadline from a universal PR/CI gate.

**13 December 2026 — implementation follow-through:** [Six prelaunch priorities: detailed implementation and qualification](PRELAUNCH_IMPLEMENTATION_PLAN.md) gives the bounded steps, invariants, consumer ownership, test/resource criteria, concrete public-parameter proposals and review corrections requested by the owner. It refines the existing packages and records implementation separately from qualification and launch.

## 1. Where each decision and step lives

| Document | Responsibility |
|---|---|
| [Priorities and evolution](PRIORITIES_AND_EVOLUTION.md) | One current priority view: B completion, full-PQ claim, pre-genesis contracts, Mainnet, later A and conditional future features |
| [Current status](STATUS.md) | Exact PR heads/checks, accepted directions and open research snapshot |
| [Remaining work & acceptance ledger](REMAINING_WORK_LEDGER.md) | Residual LOC by existing package, exact acceptance order, Testnet/Mainnet split, current evidence and conditional scope |
| [Launch readiness checklist](LAUNCH_READINESS_CHECKLIST.md) | Agent-facing checklist for Public Testnet and Mainnet, mapped to existing G0–G9 and D-items |
| [Product MVP](QASPA_MVP.md) | Product scope, stages, exclusions and G0–G9 gates |
| [PQ research library (updated 8 Dec)](research/README.md) | Current RQ-01–RQ-18 index, decision-facing evidence, wallet/state-root research, mining/pool source collection and historical report archive |
| [B-to-A compatibility](UPGRADE_COMPATIBILITY.md) | Shared invariants, immutable B behavior, component compatibility and minimal A migration |
| [Accepted alternatives](OPEN_DECISIONS.md) | Scored options and already accepted engineering direction |
| [Kaspa PQ technical comparison and research queue](research/KASPA_PQ_ARCHITECTURE_COMPARISON_2026-12-07.md) | Source-pinned competing accumulator, signature, wallet, receive and resource designs; estimates, risks and research acceptance without activating features |
| [Fourth-pass uncertainty assurance with PoCs](research/PQ_UNCERTAINTY_ASSURANCE_REGRESSION_2026-12-07.md) | Prioritized unknowns, actual Wallet TxA-vs-TxB `Accepted` inference counterexample, signed-intent caller review, 119k-state symbolic queue checks, NIST source caveats and limited P1-05/H4 acceptance tests |
| [RQ-01 measured queue/Merkle and SQLite spikes](research/UTXO_COMMITMENT_THREE_WAY_SPIKES_2026-12-07.md) | BLAKE2b toy comparison at 8k/50k/200k UTXOs, same-set different roots, 6-coin/2-spend cleanup rule, atomic DB toy, reusable negative tests; no preapproved accumulator or new CI blocker |
| [Critical PQ third-pass primary-source audit](research/PQ_CRITICAL_ASSURANCE_SOURCE_AUDIT_2026-12-07.md) | Original MuHash theorem and exact attack game; Kaspa hash-queue snapshot caveats; 256-bit hash security; NIST/RFC guidance; 7 Dec Shorless wallet; bounded PQ seed zeroization review |
| [Deeper PQ design trade-offs and new evidence](research/KASPA_PQ_DEEP_TRADEOFFS_2026-12-07.md) | Security games; Kaspa SLH/LMS/XMSS/ZK experiments; NIST profile limits; wallet key derivation; 10-BPS size arithmetic; exact decision-changing experiments and RQ-13/RQ-14 |
| [Cross-component decision criticality and handoffs](research/MVP_DECISION_IMPACT_AND_HANDOFFS_2026-12-07.md) | For every RQ: severity, specific affected Core/Wallet/Mining/Services contract, decision moment, alternatives, independent work and anti-refactor guidance |
| [Decision register](DECISION_REGISTER.md) | Exact remaining definitions, closure evidence and implementation versus qualification boundaries |
| [Team execution and parallel work](TEAM_EXECUTION.md) | C/W/N/S responsibilities, H0–H7 handoffs, work for teams of two/three/four, shared-file ownership and copyable task brief |
| [Current foundation and assignment cards](execution/README.md) | Selected baseline; bounded core PR; separate wallet, mining/network and services/release tasks; exact missing inputs and independent starts |
| [Critical risks and failure behavior](RISK_REGISTER.md) | 23 risk areas, including inherited MuHash PQ-claim gap and Wallet inventory lifetime; controls, stop/recovery boundaries and planning-review findings |
| [Phase 0 — protocol freeze](phases/PHASE_0_PROTOCOL_FREEZE.md) | Source baseline, security/address/network decisions, supported semantics and shared reference vectors |
| [Phase 1 — PQ core and wallet](phases/PHASE_1_PQ_WALLET.md) | Output/verifier, real signer, fees, covered key storage, transparent payments and recovery |
| [Phase 2 — mining and network](phases/PHASE_2_MINING_NETWORK.md) | Independent genesis, complete DAG rewards, Stratum/ASIC, multi-node/reorg/sync |
| [Phase 3 — services and release](phases/PHASE_3_SERVICES_RELEASE.md) | Indexer/API/socket/browser, real fixtures, packaging and release profiles |
| [Phase 4 — private receiving](phases/PHASE_4_PRIVATE_RECEIVE.md) | Invoice lifecycle and backup-safe compatible update on unchanged B rules |
| [MVP acceptance](MVP_ACCEPTANCE.md) | Product release conditions |
| [Qualification plan](QUALIFICATION_PLAN.md) | Concrete environments, B/A scenarios, compatibility matrix and evidence |
| [Implementation matrix](IMPLEMENTATION_MATRIX.md) | Current source status and missing/unverified behavior |

These are complementary planning documents, not independent protocols with competing constants. Core [#33](https://github.com/qaspa-org/qaspa/pull/33) is merged into master and carries the **candidate** `docs/protocol/PQ_PAYMENT_V1.md` plus the shared `testing/fixtures/pq_payment_v1.json` corpus; their presence is not the final public protocol freeze or final-SHA PASS. Phase 0/D19 still own review and release qualification. The research reports are non-normative and must not allocate competing bytes.

Read the product scope and compatibility contract before a phase. Resolve its applicable decision-register items, then implement the numbered work packages and record qualification evidence. A phase cannot silently override the accepted product direction.

For a teammate handoff, read the relevant phase plus its D-items/risk rows and copy the task brief from the team document. For a release review, read the risk/qualification documents and actual evidence. Do not require every contributor to reread the entire plan before a bounded task.

### Contract-level implementation detail

| Question to resolve | Detail document | Boundary |
|---|---|---|
| What exact data/context does each validation stage consume? | [Protocol boundaries](details/PROTOCOL_BOUNDARIES.md) | Source/rule/consumer mapping, logical interfaces, signing/hash/resource dependencies and assurance evidence |
| Which state must survive a crash, stale restore or cancelled operation? | [Wallet recovery](details/WALLET_RECOVERY.md) | Minimal existing-storage records, atomic operation boundaries, writer/retry scope, backup/retention and key-versus-history guarantees |
| Which accepted money effects and progress can services truthfully publish? | [Chain accounting](details/CHAIN_ACCOUNTING.md) | DAG reward ledger, canonical identities, durable update units, derived views, readiness, recovery and exact numeric representation |
| What if failures happen together? | [Composed failures](details/COMPOSED_FAILURES.md) | 18 bounded combinations mapped to existing B/A cases, independent expected results and a worked integer-accounting example |
| What should an agent deliver next, and who consumes it? | [Detailed handoffs](details/DELIVERY_HANDOFFS.md) | Ordered H0–H7 slices, explicit early joins and a complete map of all 49 packages |

These notes are implementation proposals within the accepted scope. Logical record/operation names do not mandate a new service or type for each row. Exact wire constants still belong in the one planned protocol specification/corpus after their D-items close. The notes expose unresolved choices and knowledge limits rather than claiming that prose establishes runtime safety.

## 2. Architecture and user journey

The node validates the shared PQ money contract. The wallet owns keys, covered key inventory and optional invoice metadata. The indexer/explorer describes public chain data and its acceptance state. A does not create a second spending authority, asset or public invoice registry.

Extend existing crypto/address/txscript/wallet modules and existing service adapters. Reuse pure serialization/formulas where practical, with common vectors across languages. No generic protocol plugin system, second wallet database, migration framework, event bus or parallel E2E platform is required.

The intended first-A experience is updating/opening the same wallet, retaining existing funds and ordinary payments, then optionally enabling invoices when the necessary keys are safely covered. An actual local schema change gets a small recoverable migration. No mandatory coin conversion, UTXO sweep, bridge, replacement account, node/miner upgrade or routine full reindex is part of first A.

**Recovery starts in B.** Independently generated receive, change and reward keys need the same bounded backed-up inventory/coverage primitive that A later reuses. Local durable storage alone is not independent backup coverage. A backed batch avoids a manual backup after every payment. On exhaustion, stop new-key exposure and sends requiring an uncovered change key; existing funds remain owned and recoverable.

A restored snapshot can have keys but stale issuance state. Retain/scan those keys for unpaid and late payments and retire uncertain restored inventory from new issuance. Do not build distributed multi-device reservation to solve a single-writer wallet's initial requirements. Old backups cannot recover independent keys from later batches they never contained.

Persist the original signed transaction before broadcast. Submission timeout means its outcome may be unknown, not permission to create a second payment. Recovering keys from an older backup is distinct from recovering a later outgoing-payment journal. A restored wallet must disclose that limit and never automatically reconstruct old sends.

## 3. Dependency order

```mermaid
flowchart TD
    C["P0: candidate contract and vectors"] --> W["P1: shared core and wallet"]
    C --> R["P2: genesis and reward funding"]
    C --> V["Required protocol review"]
    W --> S["Real payment, spend and restore"]
    R --> S
    S --> N["P2: mining and network qualification"]
    S --> E["P3: live services and release rehearsal"]
    N --> B["B: final freeze and release qualification"]
    E --> B
    V --> B
    B --> A["P4: invoices on unchanged B rules"]
```

Phase 0 separates an implementation-ready candidate from the final release freeze. Deterministic semantics are defined before dependent implementation; provisional resource values are measured/calibrated through that implementation and frozen before release. Required review can proceed alongside development.

P1 and the early P2 packages join at the first real two-wallet path: valid dev PQ reward, maturity, payment, receive/spend, restart and backup restore/spend. P2-03 exposes usable funding before final downstream reward-spend qualification, avoiding a dependency cycle. Physical ASIC evidence is needed for its release gate, but not for writing and testing this initial software slice.

P3 can develop parsers/adapters and fixture support in parallel; its full E2E depends on real money and network behavior. Packaging and a software-only demo profile need only their applicable prerequisites. Continue independent work while CI, hardware or review is pending; do not turn absent evidence into PASS or create repeated jobs because a runner is queued.

[Team execution](TEAM_EXECUTION.md) turns this graph into work lanes and concrete H0–H7 receipts. Early funding does not wait for complete reward/ASIC qualification. Release-candidate artifacts are qualified first, then the same set is published and preserved as actual released B input to A. One integration owner assembles cross-lane evidence; each lane owns its own results.

## 4. Completion map

| Phase | Main deliverable | Completion boundary |
|---|---|---|
| P0 | Selected baseline; joint security/address/network contract; signing, resource and storage rules; vectors | Candidate unblocks implementation; final values/review close G0 |
| P1 | Shared compact contract, signer/fees, covered key persistence, send/change/restore and simple CLI | G2–G4 plus mined-funding money-path proof |
| P2 | Own genesis/identity, all DAG reward paths, mining, network and recovery | G1/G5/G7 and preserved released B compatibility artifacts |
| P3 | Complete declared indexing, exact public state, real fixtures, reproducible bundle/runbook | G8/G9 under the declared local/demo/public profile |
| P4 | Same-contract invoices, key reservations, lifecycle and existing-funds compatibility | G6 plus unchanged-B-binary matrix and affected regression gates |

B requires G0–G5 and G7–G9. G6 is outside B scope, not a skipped test credited as PASS. First A must prove that unchanged released B nodes and public-data components still accept and account for its transactions.

A feature needing changed output validation, witness interpretation, consensus or admission policy returns to design or enters a separately scoped future protocol upgrade. It is not an implicit extra step in P4.

## 5. Critical closure map

| Risk of later rework | Required resolution | Owner in this plan |
|---|---|---|
| Commitment does not fit the address codec/network layout | Joint digest/encoding/network freeze, with exact cross-language vectors | P0; D02–D03 |
| Legacy/unsupported semantics escape the accepted authorization policy | Consensus monetary-type review, beyond mempool classification | P0/P1; D04–D06 |
| A needs a new script or relay exception | Same B contract; actual released-B-binary compatibility proof | P0/P1/P4 |
| Only the current miner's payout is tested | Merge-set blue/red reward branches, maturity and spend | P2; D07 |
| Fresh B change key is absent from the user's recovery copy | Shared covered inventory before exposing receive/change/reward destinations | P1; D08–D09 |
| Restored unpaid key is reissued as fresh | Retain/scan all covered keys; retire uncertain restored inventory | P1/P4; D09/D15 |
| Timed-out submission becomes a duplicate payment | Durable original signed bytes/intent; reconcile pending outcome and reservations | P1; D08–D10 |
| Cursor/live handoff outruns durable accounting | Explicit cutover, replay, derived-view progress, quiet-tail handling and checkpoint comparisons | P3; D11–D12 |
| Recent-tip ingestion is presented as complete history | Explicit backfill/checkpoint, pruning and completeness guarantees | P2/P3; D10/D12 |
| Amount/acceptance differs between languages or UI | Exact atomic values and authoritative reorg-aware state | P3; D11–D12 |
| First A forces unnecessary migration/reindex | Conditional small local changes only; unchanged public representation | P3/P4; D12/D16 |
| E2E succeeds without required fixtures | Real manifest, mandatory assertions and fail-closed prerequisites | P3 and qualification plan |
| Upstream import changes frozen semantics | Selected-baseline reconciliation and affected-gate requalification | P0/P2; D01 |
| Strict PQ wallet authorization is mistaken for full PQ state commitment | Research MuHash exposure; compare hash-only alternatives and qualify an explicit PQ-claim boundary before freeze/public messaging | P0/D19/P0-15; R21; C+N |

Exact definitions unblock implementation. Runtime measurements and required review close qualification before the relevant release. A date, hosting choice, hardware booking or review result can remain pending while independent work proceeds.

The full [risk register](RISK_REGISTER.md) assigns critical failure behavior and evidence. After public monetary history exists, compatible software recovery preserves it; resetting genesis or losing later keys is not rollback. First A may stop new issuance while retaining recognition/spending of existing invoice funds.

## 6. Estimates

Scores and LOC in the phase files are subjective capacity judgments, not security proofs, deadlines or actual completed changes. For the residual estimate after current implementation, use [REMAINING_WORK_LEDGER.md](REMAINING_WORK_LEDGER.md). The phase envelopes below describe the original full plan; they are not the remaining LOC.

| Phase | Estimate | Counting boundary |
|---|---:|---|
| P0 | 350–650 specification/decision lines + 150–350 corpus/schema/helper lines | 500–1,000 total; no production implementation counted here |
| P1 | 3,500–7,000 LOC | All shared output/signer/relay/storage/covered-inventory code and its tests |
| P2 | 1,650–3,750 incremental LOC | Distinct identity/reward/mining/network work and evidence |
| P3 | 1,450–3,250 incremental LOC | Services/release work, reusing reconciled PR #20 code |
| P4 | 1,860–4,050 incremental LOC | Invoice-specific behavior and A compatibility; shared P1 code excluded |

P1–P3 sum to **6,600–14,000 changed handwritten implementation/test/configuration LOC**. P0's structured corpus/helpers add a separately identified 150–350 lines; its prose is not production LOC. P4 is the later increment. Overall estimate confidence remains about **5/10** until the first integrated slice and reuse review; the precise endpoints are arithmetic over rough ranges, not precise forecasts.

Do not add this breakdown on top of the earlier broad 8–16.5k combined reference. It replaces that historical estimate. Copied upstream code, generated bindings, lockfile churn, broad formatting and these product-plan pages are excluded. Review, hardware and hosting time/cost are separate from LOC.

The **900–2,500 LOC** Public Testnet remainder was a historical estimate before selection of ML-DSA-87 and QuHash. Use the [26 December profile budget](execution/TESTNET_87_QUHASH.md#5-changed-line-budget) and [implementation instructions](execution/testnet-87/README.md). The scopes overlap. Do not add the older amount to the new one. The provisional 300–900 LOC Mainnet-only operations allowance and any separately chosen pool work remain outside this profile budget.

## 7. Source snapshots and neighboring work

The append-only record of actual upstream intake, selected implementation, merge ancestry, exact checks and deferred work is the [Qaspa upstream synchronization history](execution/UPSTREAM_SYNC_HISTORY.md). It links the complete 223-commit Sync #29 target history and the 55-row source-to-target provenance crosswalk. The detailed 172-row source inventory, 397-row decision ledger, refresh tool and review sidecars remain on Draft PR #18 until that plan is reconciled and merged.

| Source | Exact snapshot | Use |
|---|---|---|
| Historical Qaspa source snapshot | [66aef64f](https://github.com/qaspa-org/qaspa/tree/66aef64f3830a4b5bdc5431bdf27c54f59c43fca) | Earlier source-review baseline; not current master |
| Pinned Qaspa inventory baseline | [625fba69](https://github.com/qaspa-org/qaspa/commit/625fba6976268fe26ec49806ab3f97ab8fdecd85) | Qaspa side of the reviewed 172-upstream-commit inventory |
| Pinned upstream master | 68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1 | Upstream source pin used for that inventory; re-fetch before the next sync |
| Common Git ancestor | 3be6630fea6eccc87c906b632f3cd1ec2152907a | Reproducible ancestry anchor for the pinned inventory |
| Sync #29 final source | [0ac74c43](https://github.com/qaspa-org/qaspa/commit/0ac74c4309c040119a25bb30437275b64126687f) | Selected 55-row PORT/ADAPT integration source |
| Sync #29 merge | [9997a346](https://github.com/qaspa-org/qaspa/commit/9997a346e848ca256df853244f53c9aaf878c8c7) | Normal two-parent merge; selected synchronization is in master |
| Qaspa runtime source after Sync #29 and Core #33 | [ae341d77](https://github.com/qaspa-org/qaspa/commit/ae341d771216d7c165e356e673a3cf06b1b9cdfa) | Last runtime-source integration before the documentation-only synchronization journal commits |
| PR #18 current plan/ledger branch | [a52f6364](https://github.com/qaspa-org/qaspa/tree/a52f6364b0dd8d41c0a3b7a31f6095bbe63534ac) | Full plan, canonical ledger/map, refresh tool and sidecars; PR remains Draft and is not merged |
| PR #23 bounded package trial | [153e6d92](https://github.com/qaspa-org/qaspa/commit/153e6d920c9480cd6922cb526f1b5f68627626e1) | Spin/MASM trial source used by Sync #29; later PR #23 branch changes are not all included |
| PR #20 separate intake | [30b16d0f](https://github.com/qaspa-org/qaspa/tree/30b16d0f6f046d64e62fb3314b1798cad66faa85) | Qaspa-side security/service changes, not part of the upstream commit inventory |

These are dated, independent snapshots—not interchangeable baselines or proof that every neighboring PR is merged. The old 66aef64f snapshot and pinned 625fba69 inventory remain useful historical anchors; the next refresh must use the live Qaspa master and live upstream master. PR #18 is the detailed plan/ledger source, not an extra production-code parent. PR #23's selected package-trial source is already in Sync #29 ancestry, but its later CI cleanup commits must be reviewed separately. PR #20 is a separate Qaspa-side intake. Preserve ownership and consume overlapping changes once.

## 8. Handoff and progress discipline

Each numbered phase package records dependencies, touched source areas, ordered steps, artifacts, expected behavior, evidence and responsible role. On implementation, add its exact commit, relevant D-items and qualification cases. One package owner assembles evidence even when multiple contributors participate; role labels do not introduce new teams or services.

Use four review passes: contract/scope, failure boundaries, independent consumer handoff, then combined integration/change impact. Resolve concrete findings and recheck the changed boundary; do not repeat expensive checks without a changed input or remaining risk. The team document supplies shared-file rules, task templates and team-size options without adding tooling or a reporting hierarchy.

For the deeper implementation slices, also inspect logical data ownership and composed failure ordering explicitly. Use the detail documents to resolve a concrete ambiguity, then update the owning contract/phase and affected assertions. The provisional LOC envelopes are not revalidated by adding detail; re-estimate affected packages from actual storage, signing, indexing and recovery prototypes before a delivery commitment.

Report Defined, Implemented and Qualified separately. A detailed plan does not raise implementation-completion percentage. A VM test, a restored source directory or service-only E2E retains its actual evidence boundary.

The next concrete implementation checkpoint is P0's candidate plus the P1/P2 reward-funded two-wallet path. First A stays smaller because transaction semantics, key ownership, recovery and public-data compatibility are already part of B.

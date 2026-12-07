# Qaspa — Critical Risks, Failure Boundaries and Review Record

**Status:** Planning controls and required evidence. Implementation and runtime qualification remain open unless a future entry cites actual evidence. A risk addressed in prose is not a fixed implementation or a completed audit.

**Parent:** [Execution map](README.md). **Decisions:** [D01–D19](DECISION_REGISTER.md). **Execution/owners:** [Team handoffs](TEAM_EXECUTION.md). **Tests:** [Qualification plan](QUALIFICATION_PLAN.md).

## 1. How to use this register

This file explains why the critical steps exist and what to do when they fail. The phase documents own implementation order; the canonical protocol contract will own exact bytes/constants; qualification owns executable observations. Do not copy these into competing specifications.

**Critical** means a failure could violate money authorization, recoverability, accounting or the promised B-to-A boundary. **High** means a failure can make the product unavailable, misreport evidence or force avoidable rework. These are prioritization judgments, not statistical failure probabilities or a cryptographic security rating.

A stop condition blocks the affected step or release claim. It does not automatically block unrelated implementation, a properly labeled local experiment or a demonstration with a narrower declared profile. No mitigation may silently weaken an accepted claim.

The [contract-level details](README.md#contract-level-implementation-detail) assign logical data/validation/accounting boundaries. [CF-01–CF-18](details/COMPOSED_FAILURES.md) combine the existing risks into bounded ordered scenarios; they are refinements of current gates, not a new release or platform. An expected safe refusal during an injected fault does not substitute for successful healthy-path qualification.

## 2. Risk-to-work-to-evidence map

| ID / priority | Failure and consequence | Minimum control / owner | Qualification and stop boundary |
|---|---|---|---|
| R01 / Critical | Digest, address length, network identity or suite assumptions diverge; destinations or signatures become incompatible after funds exist | Joint D02/D03/D05 freeze; one reviewed byte contract/corpus. C owns, W/N/S consume; P0-03/05–09 | B01–B04; stop dependent public-format implementation on an undefined field, and release on unresolved final values/review. Source inspection and unrelated work continue |
| R02 / Critical | An inherited/unknown monetary path does not enforce the selected PQ authorization | Explicit creation/spend/reward eligibility table, exact genesis/nonspendable treatment; D04, P0-04/07, P1-01. C + N | B03/B04/B09; mempool-only rejection cannot close consensus policy |
| R03 / Critical | Signer/verifier/cache use different preimages, prevouts, transaction identities or contexts | Freeze transaction ID/full-hash/witness semantics, supported sighash modes and context-dependent validation placement. D04/D05, P0-08, P1-01/02. C | B03/B04/B11; cached and fresh decisions agree under relevant context changes; no tx-ID-only signature-validity assumption |
| R04 / Critical | RNG/dependency/secret lifecycle does not support the claimed security profile | Pinned reviewed library/API/features, supported signer targets, explicit entropy failure and secret-copy/lifetime review; **FIPS 204 §3.6.1 approved-RBG strength/category and §3.6.3 sensitive material lifecycle** need qualified evidence; `OsRandom` alone isn't certification. W checks explicit `Payload::zeroize()`/PQ seed Drop behavior only on real call paths, not a presumed leak. [Primary-source audit](research/PQ_CRITICAL_ASSURANCE_SOURCE_AUDIT_2026-12-07.md#5-bounded-source-level-wallet-review-temporary-secret-memory-and-key-lifetime). D05, P0-05, P1-02/04. C + W | B01/B03/B04/B08 and the B07 injected entropy-failure assertion; no classical/deterministic/empty-context fallback that silently preserves a stronger claim |
| R05 / High | PQ witness/resource cost differs from fee/admission assumptions; valid wallet sends cannot relay or remain unbounded | One class-aware resource model, measured shapes and explicit supported bounds; D06, P0-10, P1-03, P2-04. C owns formulas, N integration | B05/B06; over-limit sends explain the limit; no invisible splitting/consolidation or global policy weakening |
| R06 / Critical | A crash or concurrent allocator exposes a key before recoverable persistence, or reuses one reservation | Existing storage with durable replacement, one writer, explicit allocation states and failure recovery; D08/D09, P1-04/05. W | B07/B08/A02/A03; no new exposure on unknown persistence/coverage. UI/background receive/change/reward/invoice calls share the boundary |
| R07 / Critical | Backup omits later independent keys, falsely covers a different batch, or restored stale inventory is reissued | Bind verified recovery contents to immutable key set/chain/suite; preserve uncertain restored keys for monitoring, retire them from new issuance. D09/D10, P1-04/06, P4-02/05. W | B08/A03/A04/A07; lost acknowledgement is reconciled, not assumed successful. A static old backup cannot recover keys never generated into it |
| R08 / Critical | Send timeout creates a second payment, frees still-used inputs/change or loses an unresolved intent | Persist signed bytes and P0-defined identity/input/change records before first broadcast; reconcile/rebroadcast the same transaction. D08, P1-05. W | B07/B08/B11; ambiguous submission is pending/unknown, not authority to recreate payment. Key-only restore cannot reconstruct a lost send journal |
| R09 / Critical | Only direct miner payout is tested; DAG fee/reward distribution or maturity is wrong | One expected reward ledger for all applicable blue/red/aggregate paths; actual acceptance and before/at/after maturity boundary. D07, P2-03/07. N | B09/B10/B11/B16; block/share presence or elapsed time alone is insufficient; expected amount and real spend must agree |
| R10 / High | Mining job or reconnect retains wrong chain/payout/template; ASIC proof is only a share | Identity-bound configuration/endpoint generation and bounded stale-work handling, covered payout key, named real hardware path. D02/D07/D13, P2-05/06. N | B02/B09/B10; stop affected job generation on identity/payout mismatch; software work continues while hardware is absent |
| R11 / Critical | Cursor advances beyond durable effects, backfill/live transition drops data, or replay counts value twice | Existing DB/process with idempotent entity updates, durable progress for complete effects, explicit backfill cutover and tail handling. D12, P3-02. S | B13/B14; inject interruption at persistence boundaries; readiness cannot be inferred from latest tip alone |
| R12 / Critical | Pruned/stale/wrong-chain source is treated as complete; restored funds remain undiscovered | Validate configured chain on every endpoint change; declare scan/index coverage, resume point and missing history. D10/D11/D12, P2-08, P3-02, P1-06. N + S + W | B02/B08/B12/B14; incomplete is explicit and actionable, never zero balance with successful recovery |
| R13 / Critical | Languages round money differently or UI presents inclusion as acceptance; asynchronously sampled totals disagree | Exact atomic representation, independent expected ledger, shared observation checkpoint and explicit lag/state. D11/D12, P3-03/05. S with N | B05/B13/B14; compare the same accepted view; disconnected/stale service must not claim current final accounting |
| R14 / Critical | Invoice retry changes destination, expiration hides funds, or identity/privacy is overstated | Durable canonical invoice + request identity; retain keys through cancel/expiry/reorg; authenticate recipient through declared delivery assumptions. D14/D15, P4-01–06. W | A02/A04–A09; no on-chain single-use/expiry claim, automatic refund, inferred refund identity or retroactive anonymity |
| R15 / Critical | First A needs changed B validation/relay or destructive data migration | Actual released-B binary/config/data fixture; unchanged money semantics; minimal local migration only when needed. D16, P2-09, P3-09, P4-05/07. W + N + S | A01/A10 and full compatibility matrix; return incompatible feature to design, never silently add node rollout/sweep/reindex |
| R16 / Critical | Test overrides reach public release, or rollback resets public money history | Profile-specific manifests, reproducible genesis/allocation, explicit point of no return and compatible recovery. D07/D13, P2-02, P3-06–08. S (release) with N | B02/B15/B16/A10; public genesis/history are not disposable recovery tools. Public launch requires the concrete release decision |
| R17 / High | Stale branch, no-op fixture, skipped scenario or queued job is credited as qualification | Exact artifact/config/corpus provenance and required assertion counts; targeted change-impact review. D01/D13, P0-13–15, P3-05. Integration | B01/B13/B15 and all gate evidence; missing/skip/queue is not PASS; only affected evidence is invalidated |
| R19 / Critical | External kHeavyHash hashrate dominates early Qaspa and reorganizes history or double-spends | Publish confirmation guidance with explicit hashrate assumptions and limits, including that finite depth cannot guarantee safety against sustained dominant hashrate; wallets/explorer show observed confirmation/reorganization state; no PQ finality claim. D17, P1-05, P3-01, P3-08. N with product owner | B16 risk/assumption publication; B11 reorg handling; explorer/wallet confirmation display. Publication does not prove attack prevention |
| R20 / High | PQ workload exceeds the declared node profile, or supported reward spending cannot handle its agreed operating workload | Separate size-meter estimates from measured wire/CPU/disk use; freeze the measured profile on the selected baseline; qualify ordinary bounded multi-input reward spends before proposing extra automation or reward changes. D18, P0-10, P1-03, P1-05, P2-04. C + N with W | B05/B06 shape/resource limits; B15 measured operating profile; B09 bounded mature-reward spends and truthful pre-submission refusal beyond the supported shape |
| **R21 / Critical (research open)** | ML-DSA payment signatures are described as a fully PQ L1 while inherited MuHash still authenticates UTXO state; a hastily adopted alternative can break selected-parent/reorg/pruning/snapshot invariants | C+N under D19/P0-15: state the exact quantum threat/accepted-root trust model; compare hash-queue, canonical SMT and partitioned hash tree; review historical/Genesis scope, atomic rollback and independent oracle, or explicitly restrict the public PQ claim. [Study RQ-01/RQ-09](research/KASPA_PQ_ARCHITECTURE_COMPARISON_2026-12-07.md) | B01/B02/B11/B12/B15/B16 **if affected by selected design**; no unconditional full-PQ-state claim until reviewed; research does not automatically add a new production feature or halt unrelated H2–H4 work |
| **R22 / High (research open)** | Current Wallet #37 retains spent/allocated PQ key records and caps inventory at 1,024 keys; a long-lived public wallet can exhaust fresh receive/change/reward issuance or restore stale inventory with no fresh keys left | W under D08–D10/P1-04/06 measures 1k/10k/100k snapshot/scan/export costs and compares explicit bounded policy, larger cap, lossless active/archive views, future derived-root migration or deliberate profile rollover. Preserve **all** potentially funded old keys and an honest blocked-issuance result; no unsafe pruning. [RQ-15 research](research/PQ_WALLET_RECOVERY_CRYPTO_SECURITY_2026-12-07.md#5-newly-observed-high-impact-capacity-issue-in-wallet-37) | Before public indefinite-use/backup claims, publish supported capacity/retention and recovery evidence; **does not block** existing bounded W1/W2 H2, Core #33, Mining #34 or Services #35 |
| **R23 / High (source-level counterexample, real-network confirmation open)** | Wallet #37 non-restored `PaymentKeyInventory::reconcile` currently infers an operation is `Accepted` when **all its inputs are spent**, even if a distinct conflicting transaction consumed them and the original txID was never accepted. An empty/unknown default evidence object also has an unsafe truth value if a caller supplies it. Separately, `attach_signed` relies on a future caller for the full actual-transaction-vs-confirmed-intent comparison; this second concern remains conditional. | W P1-05/H4 with C/N accepted-chain input: require acceptance evidence for **the exact original signed txID** and complete/authenticated selected-chain view, never input absence alone. Add negative TxA-vs-TxB conflict, outputs spent later, reorg, pruned/failed RPC, wrong output/amount/fee/prevout tests using the real client; keep original signed bytes and unknown until source is sufficient. [RQ-16/RQ-17 and executed toy](research/PQ_UNCERTAINTY_ASSURANCE_REGRESSION_2026-12-07.md) | **Before W P1-05/H4 can claim an accurate payment/status E2E**, not before already independent W1 writer/W2 H2 key-coverage work or C/N/S source tests. This source-semantic counterexample is **not yet a proven shipped Rust/network exploit**, and it creates no new package/CI gate. |
| R18 / High | Agents duplicate foundation code, mutate shared files or create circular prerequisites | One owner per shared surface, H0–H7 receipts, early funding and candidate/final-freeze distinction. [Team execution](TEAM_EXECUTION.md) | Consumer review and integrated H4/H6/H7; no fake stubs counted as a completed join, no whole-team wait for an unrelated missing artifact |

**Theory/evidence distinction for R21:** the [original MuHash collision-resistance theorem](https://cseweb.ucsd.edu/~mihir/papers/inchash.pdf) assumes hard discrete logarithms; this assumption does not survive a large quantum discrete-log adversary, but **a successful valid-UTXO fixed-header second-opening is not thereby demonstrated**. [Detailed threat model and comparison](research/PQ_CRITICAL_ASSURANCE_SOURCE_AUDIT_2026-12-07.md). This is a pre-public state-security/claim decision, not a blanket interruption of draft E2E.

Every row has an implementation owner and an observable closure. R21 is a new **cross-cutting research/claim risk**, not a new phase package, a selected hash algorithm or an executed test. **R23** is the separate High exact-payment-acceptance source-level risk for W P1-05/H4, with real-node status tests still required; it does **not** invalidate W1/H2 and is not yet a demonstrated deployed exploit. **R22** is a separately tracked **High wallet-availability/capacity risk** at a *pre-public wallet user claim*, not a second crypto-signature risk or an instruction to delete funds keys. See the [research library](research/README.md) for source data and alternatives. [The decision-impact matrix](research/MVP_DECISION_IMPACT_AND_HANDOFFS_2026-12-07.md) separates severity from timing: R21 is important before an unconditional *public full-PQ-state claim*, not a blanket hold on Core #33, Wallet W1, Mining #34 or Services #35. The [second-pass PQ study](research/KASPA_PQ_DEEP_TRADEOFFS_2026-12-07.md) distinguishes pruned-bootstrap root forgery from full history replay, quantifies queue storage and full spend cost, and records RQ-13 (the *existing* R06/R07 backed-key recovery risks) and RQ-14 (R02/R03 unknown-authorization/verifier risks). Neither research question changes the accepted stop condition, release format or active implementation ownership. The exact cryptographic design, measurements and runtime results remain to be produced; this register does not convert them into settled facts.

### Knowledge and retention limits carried into implementation

| Existing risk | Additional precise boundary | Required observable result |
|---|---|---|
| R03/R12 | Expected chain metadata and transport trust do not prove arbitrary remote state | Declare own-node/approved-source assumptions; no false trustless-client claim |
| R06/R08 | A cancelled/locked operation can receive a late signing completion | Recheck authoritative current state before any possible-submission transition |
| R07 | Older valid snapshots and old passwords do not erase newer state or revoke old copies | Preserve recovery candidates; report actual artifact coverage/credentials |
| R08/R14 | A retry promise depends on surviving operation history and its scope | Unavailable/retired handles refuse without allocating or rebuilding a payment |
| R11/R13 | Multiple appearances/raw witnesses are distinct from monetary effect | Keep provenance correct while counting canonical accepted effects once |
| R12/R14 | Current UTXOs do not reveal complete spent-receipt/business history | Separate current balance, received history and missing metadata status |
| R05/R07 | Retained unpaid keys and unresolved journals consume storage/scan budget | Measure bounded supported work; fail affected new allocation safely without deleting required keys |
| R10/R16 | A locally obsolete job may still produce a valid same-chain block | Classify against actual consensus and retain old covered payout keys |

## 3. Failure response: smallest safe action

| Event | Immediate behavior | Recovery / work that can continue | Forbidden shortcut |
|---|---|---|---|
| Key save/backup verification fails | Stop exposing affected fresh keys and sends needing uncovered change | Preserve prior valid wallet; repair/verify coverage; monitor existing keys | Reuse a supposedly unused destination or mark coverage from a success message alone |
| Save interrupted / outcome unknown | Reopen a recoverable committed state; keep uncertain allocation unavailable for new use | Reconcile the existing small record; retain uncertain keys | Overwrite original state or treat absent journal entry as proof nothing escaped |
| Signing entropy/API fails | Do not produce/send a fallback signature | Explain the specific unsupported/failed operation; existing ownership/monitoring remains | Quietly use classical, empty-context or unapproved alternate signing |
| Submission times out | Keep original signed transaction and reservations in a pending/unknown state | Query/reconcile authoritative state; rebroadcast the same bytes when appropriate | Assume failure, regenerate a second business payment or promise cancellation of propagated bytes |
| Wallet restored from older copy | Recover covered keys, retire uncertain inventory from new issuance, show journal/scan limits | Scan supported data and watch late funds; establish new covered inventory when needed | Derive missing independent keys from a scan or claim exactly-once payment intent recovery without its record |
| Reorg reverses acceptance | Reverse derived payment/accounting state according to authoritative chain view | Reconcile spendability, maturity and invoice totals; retain all keys | Delete a paid invoice's key, leave a stuck terminal paid label or infer acceptance from block inclusion |
| Indexer switches endpoints | Validate expected chain, cursor/resume availability and coverage before presenting progress as ready | Catch up or report incomplete; wallet uses only its qualified discovery path | Trust a synced flag, silently reset cursor to current tip, or report complete zero history |
| Index effect/checkpoint write fails | Keep progress at a durable complete point; retry idempotently | Repair/replay bounded affected data, preserving diagnostic state | Advance cursor first or perform an unconditional whole-chain reindex for every restart |
| Invoice issuance retry/cancel | Return the same persisted invoice for the same immutable request; conflicting terms are an error | Cancel future issuance while retaining disclosed/uncertain destination keys | Reassign the destination to a different invoice or infer no disclosure from no payment |
| Old software cannot read new wallet data | Refuse safely with actionable version/recovery information | Use supported newer software and preserved data/backups | Rewrite or discard unknown fields to force downgrade |
| A regression after issuance | Disable new invoice issuance if necessary, retain recognition/spending/monitoring of existing destinations | Compatible wallet/service recovery over the same B chain | New genesis, old wallet snapshot that loses A keys, altered B policy or forced token conversion |
| Consensus/accounting discrepancy on public chain | Preserve evidence/state; contain the affected local component and stop making unsupported readiness claims | Diagnose with protocol/integration owners; prepare a separately reviewed compatible fix or explicit incident decision | Claim that stopping one operator halts an open network, silently reset history or broaden A scope |

These responses are requirements for implementation/runbooks, not actions performed by this planning PR. Network broadcast is an external event: local cancellation or rollback cannot guarantee a transaction will never be accepted later.

## 4. Point of no return and release boundaries

| Situation | Permitted planned action | Required boundary |
|---|---|---|
| Local disposable network with synthetic funds | Reset/recreate explicitly identified test state | Keep test identity/data separate and record any dev overrides |
| Demonstration network with an announced reset policy | Reset only under that declared policy and authorized operational scope | Never present test balances as durable mainnet custody; do not silently erase another operator's state |
| B public monetary history exists | Compatible software/config recovery preserving identity, authorization and history | A new genesis or changed old-output semantics is not an ordinary rollback |
| First A feature rollback | Stop new invoices; preserve funds keys, pending transactions, reservations and late-payment monitoring | Roll back only to software/data handling proven to preserve already issued A funds; a pre-A copy alone may be insufficient |
| A design needs changed consensus/admission | Return to same-contract design, or propose separate future protocol scope | Do not add a hidden mandatory node/miner rollout to this plan |

Do not invent a global emergency stop, administrative spend key or validator permission list for an open PoW network. Operational safeguards here concern the components the operator actually controls.

## 5. Scope controls that avoid unnecessary machinery

| Requirement | Smallest planned mechanism | Excluded expansion |
|---|---|---|
| Crash-safe key ownership | Existing encrypted storage, durable replacement, one writer and bounded inventory records | New database/service, distributed key allocator, unreviewed HD derivation |
| Reliable send retry | Existing wallet record for intent, original signed bytes, identity and reconciliation | Payment queue platform or false exactly-once promise after journal loss |
| Invoice retry/lifecycle | Local canonical invoice/reservation record over B inventory | Public invoice registry, second asset/spend authority, on-chain expiry |
| Index recovery | Existing relational transactions/checkpoints, entity idempotence and explicit coverage | Event bus, generic orchestration engine, unconditional reindex |
| Parallel implementation | One owner per shared contract, small handoff receipt and exact revisions | Framework for agents, approval bureaucracy or task/PR count as progress |
| Qualification | Extend existing harness/workflow artifacts with focused assertions and a small manifest | Separate testing platform, production faucet or unnecessary public deployment |

No new numerical probability, fee limit, batch size, retry timer or confirmation threshold is invented here. Owners select concrete bounded values from the contract, measured behavior and release profile; qualify those values and document user-visible effects. A resource estimate is not a schedule or security guarantee.

## 6. Planning review record

**Baseline of this review:** PR #24 at `9d9ba8a19fdf90a2ad78a56f7de864ae5dde0afa`; code inspection baseline remains `66aef64f3830a4b5bdc5431bdf27c54f59c43fca`. This records documentation findings, not a runtime audit. Detailed pinned source links are in the owning phase/compatibility documents.

| Finding from the first two passes | Correction required in the plan | Ownership / evidence |
|---|---|---|
| Cache placement and transaction identity were underspecified | Freeze witness/ID/full-hash semantics, populated-prevout source and contextual revalidation | P0/P1; B03/B04/B11; R03 |
| Backup coverage and lost acknowledgement lacked an exact key-set binding | Bind recovered contents to immutable batch/chain/suite; separate coverage from export-destination resilience | P1/P4; B08/A02–A04; R06/R07 |
| Broadcast timeout could be interpreted as a fresh payment retry | Persist/reconcile original signed bytes; distinguish full journal recovery from keys-only restore | P1; B07/B08; R08 |
| Invoice retries and cancellation could reuse an uncertain destination | Immutable request/canonical bytes; retain every possibly disclosed key | P4; A02/A04/A05; R14 |
| Index progress did not describe full backfill/live/crash boundaries | Qualify durable effects/cursor, low-traffic tails, derived mappings and declared coverage | P3; B12–B14; R11/R12 |
| Endpoint readiness could be mistaken for chain/history identity | Recheck configured identity and resume capability on switch/reconnect | P2/P3; B02/B12/B14; R12 |
| Money comparisons lacked a shared observation point | Reuse one reward/transaction ledger and checkpoint; expose lag explicitly | P2/P3; B09/B13/B14; R09/R13 |
| Software rollback and public-chain reset were conflated | Explicit prelaunch/public-funds boundary; A disablement retains keys/history | Compatibility/P3/P4; B15/A10; R15/R16 |
| Parallel implementation could duplicate shared foundations or wait for whole phases | C/W/N/S ownership, H0–H7, early funding and scoped blockers | Team execution; R18 |

### Independent consumer pass and integrated corrections

Three reviewers read across protocol, wallet, network/service and coordination boundaries. Cross-review found these additional ambiguities; they are corrected in the owning documents and rechecked in the combined plan.

| Finding | Integrated correction |
|---|---|
| H6/E3 could require publication before qualification | Qualify candidate artifacts, publish the same set, then use actual released B artifacts for A |
| H3 could imply reward tests must wait for wallet completion | Early funding unblocks wallet completion without waiting for every reward/ASIC case; independent cases proceed |
| Service/integration evidence ownership overlapped | S assembles service results; Integration owns cross-lane H4/H6/H7 assembly |
| Legacy rejection could be mistaken for size-bound proof | B rejects unsupported classes at any size; retained caps tested in applicable isolated/dev profiles |
| Deduplication could conflate ID with exact witness bytes | Monetary identities stay separate from raw/full-hash provenance under UC-13 |
| Whole PR/service-stack prerequisites could serialize work | Consume relevant PR portions; candidate fixtures unblock clients; node-backed wallet need not wait for explorer |
| Backup format name could imply all future keys/journals covered | Claims bind to actual verified key set; metadata/journal coverage separate |
| Retry promises could survive a missing restored journal | Intact-scope retry returns original bytes; old unavailable handles fail without allocation |
| Minimal migration sounded unconditional | Define open/version behavior; migrate only an actually changed representation |
| Shared-workspace rule conflicted with nonoverlapping ownership | Permit explicit owned files; prohibit changing/resetting others' uncommitted work |

The four planning passes are source/contract scope, ordered failure behavior, independent consumer review, and integrated consistency/change impact. The PR's final validation record identifies exact committed files and document checks. Source/runtime risks still require implementation evidence; these reviews do not qualify a public chain or replace independent cryptographic review.

## 7. Contract-detail refinement record

**Starting plan:** `46c0c2b69d30b52dc9f604c33798a05a33b98aa8`. **Runtime source:** the same pinned master `66aef64f`; PR #18's later inventory-only change is recorded in the execution map. These findings refine the existing 49 packages, 16 D-items and 18 risk areas (D17–D19 and R19–R20 were added by the later planning review). Source inspection and logical examples are separate from runtime qualification.

| Deeper finding | Concrete correction / existing owner |
|---|---|
| A key-containing backup cannot reconstruct absent outgoing intent or spent-receipt history | Separate key, journal and history coverage; preserve unknown states and avoid automatic duplicate payments; P1/P4, R07/R08/R14 |
| A valid older local copy is not proof of complete current ownership | Explicit snapshot authority, recovery provenance and retained candidate copies; P1-04/P1-06, R06/R07 |
| Cancellation can race a late signer completion and first submission | Serialized operation-state check before the possible-submission boundary; distinguish local cancellation from recall of a possible network effect; P1-05, R08 |
| Transport byte size can be mistaken for the deterministic mass meter or one scalar for every consensus limit | Separate transport, compute/transient/storage components and script plurality; compare the actual generator with core rules over final signed shapes; P0-10/P1-03/P2-04, R05 |
| Current UTXOs, closed historical acceptance, mature ownership and available funds are distinct | Compare equivalent views at recorded observations; close target fixtures and isolate unrelated housekeeping rewards; P2/P3, R09/R11/R13 |
| The inspected raw queue is cleared before later UTXO deletion, while raw inputs already set spent flags | Derive accepted effects from durable canonical facts; one bounded accepted-effect/cursor transaction or an equivalent concrete recovery proof; P3-02, R11 |
| Reward maturity metadata can be mistaken for the containing block's header score | Independent source/contribution/outpoint ledger with actual UTXO entry and validation context; P2-03/P2-07, R09 |
| Numeric and script representation can be wrong despite a successful JSON response | Actual script bytes/version, whole-path exact ranges, cumulative-flow bounds and coherent pages/totals; P3-01–P3-04, R13 |
| Large retained inventories and reused payout addresses stress different limits | Measure key/open/export cost, address batching, response size and pending-journal bounds; preserve keys and unresolved operations under compaction; P1/P3/P4, R05/R07/R12 |
| A local mining configuration change cannot recall submitted work or rewrite payout ownership | Exact job/configuration identity, original-block reconciliation and retained old payout keys; P2-05/P2-06, R10/R16 |

The [detail handoffs](details/DELIVERY_HANDOFFS.md) map every existing package to a producer, consumer join and concrete result. [CF-01–CF-18](details/COMPOSED_FAILURES.md) turn the interacting failures into ordered scenarios with independent oracles. Their six-view integer example was checked as arithmetic only; it is not an executed chain fixture. Required cryptographic decisions, resource measurements, implementation and release qualification remain explicit obligations.

### Consumer corrections in this refinement

The network/service consumer pass found a remaining publication cycle in the B10 matrix wording: it required a released bridge for pre-release qualification. B10 now uses the exact candidate node/bridge/wallet set, followed by publication of that same qualified set. CF-16 likewise separates a controlled distribution rehearsal from later authorized real publication and actual B release references. Candidate qualification and A's old-release comparison retain their distinct inputs.

Protocol and wallet consumer review also distinguished a fresh recovery scope from a restored sequence: repeating restoration of the same stale artifact must not recreate a namespace in which an old handle becomes a new request. Retry never allocates from an unknown/future handle, and loss of the caller's handle has its own recovery limit. CF-06 now exercises repeated restoration explicitly. Candidate resource bounds/methods unblock implementation; final measured wallet limits close release qualification, avoiding a measurement-before-code cycle.

The reverse wallet-to-protocol pass found that generator intermediate transactions had resource recipes but only a single-transaction send lifecycle. The included profile now decides that boundary explicitly: unsupported sequences stop before first broadcast; a declared existing multi-step flow applies durable bytes/attempt/reconciliation to each step, preserves dependencies and reports accepted-prefix costs. CF-03/B07 and H4 cover that distinction without adding a mandatory payment engine or automatic sequence restart.

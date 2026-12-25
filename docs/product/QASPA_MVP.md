# Qaspa Genesis v1 — Product MVP and Delivery Plan

**Status:** Owner-accepted release direction; implementation and protocol qualification pending

**Planning baseline:** 8 December 2026  
**Architecture research addendum:** 8 December 2026 — [current research index](research/README.md), [RQ-18 mining launch/pool source collection](research/MINING_DECENTRALIZATION_AND_POOLS_2026-12-08.md), [RQ-19 network bootstrap/routing and inherited-identity source audit](research/NETWORK_BOOTSTRAP_AND_ROUTING_RESILIENCE_2026-12-08.md), [current status](STATUS.md) and [Testnet/Mainnet checklist](LAUNCH_READINESS_CHECKLIST.md). These are non-normative evidence dossiers; RQ-19 identifies an existing P0-03/G1 source-level identity/bootstrap gap but does not select a fix or change accepted direction.  
**Historical 7 December research batch:** [critical original-source assurance review](research/PQ_CRITICAL_ASSURANCE_SOURCE_AUDIT_2026-12-07.md), [research library and branch distribution](research/README.md), [initial comparison, RQ-01–RQ-12](research/KASPA_PQ_ARCHITECTURE_COMPARISON_2026-12-07.md), [deeper study, RQ-13/RQ-14](research/KASPA_PQ_DEEP_TRADEOFFS_2026-12-07.md) and [criticality, refactor impact and non-blocking decision timing](research/MVP_DECISION_IMPACT_AND_HANDOFFS_2026-12-07.md). All are research overlays, not changes to accepted B-first/A-later, final public protocol bytes, required PR checks or a release-date promise.
**Owner update:** Transparent PQ payments first (Stage B), optional receiver unlinkability in a later update (Stage A). The other recommendations and plan structure are accepted as engineering direction, retaining their stated review/evidence conditions. The full B scope includes mining, explorer/services and release preparation. CLI-only or software-mining-only testnets are possible earlier milestones; they have not replaced the accepted full B scope.

**Canonical repository:** `qaspa-org/qaspa`  
**Scope owner:** Qaspa product owner  
**Out of scope for this plan:** Rusty Kaspa upstream synchronization (PR #18) and implementation/security work owned by the separate PR #20 agent.

This document is the product-level source of truth for the first Qaspa network release and its receiver-privacy follow-up. The protocol specification, research reports and implementation PRs remain supporting sources. Accepted direction does not settle unspecified protocol constants or establish implementation, audit or launch readiness. Record the remaining freeze items in [OPEN_DECISIONS.md](OPEN_DECISIONS.md); do not ask the owner to reapprove the accepted release sequence.

Use the [execution map](README.md) to navigate the detailed implementation phases. Use [STATUS.md](STATUS.md) for current PR/check state and [LAUNCH_READINESS_CHECKLIST.md](LAUNCH_READINESS_CHECKLIST.md) for the concrete pre-Testnet/pre-Mainnet roll-up. The [compatibility contract](UPGRADE_COMPATIBILITY.md) fixes the first A boundary, the [decision register](DECISION_REGISTER.md) defines remaining closure obligations, and the [qualification plan](QUALIFICATION_PLAN.md) maps work to observable E2E evidence. These documents expand this scope; they do not claim that the planned implementation exists.

[Team execution](TEAM_EXECUTION.md) gives bounded assignments, parallel lanes, shared-file ownership and handoff artifacts for agents or teammates. The [risk register](RISK_REGISTER.md) specifies failure/recovery behavior and release stop conditions. This detail refines the same 49 work packages; it adds no invoice prerequisite to B, orchestration platform or mandatory first-A migration. **Critical research severity does not imply holding every implementation PR**: only the named consumer operation or irreversible public claim requires the corresponding decision. See the [component decision-impact matrix](research/MVP_DECISION_IMPACT_AND_HANDOFFS_2026-12-07.md).

## 1. Product definition

Qaspa is an independent proof-of-work BlockDAG L1 based on the Rusty Kaspa codebase. Its first usable release must demonstrate a real post-quantum payment lifecycle on Qaspa's own network, not merely ML-DSA library support, a VM proof of concept, a service stack, or a renamed Kaspa network.

**Ownership-first strategic rationale (owner direction, 11 December 2026).** The [public vision](../../README.md#ownership-first-why-start-with-a-pq-genesis) and [legacy-chain transition evidence dossier](research/LEGACY_L1_PQ_TRANSITION_ECONOMICS_2026-12-11.md) explain why the product starts with a fresh strict-PQ monetary history rather than importing historical classical balances. A compulsory migration backed by possible permanent loss of spendability is a major structural failure of the self-custody promise, even when the rules are enforced by independent nodes. An immutable balance is not enough: legitimate owners must be able to exercise control. We reuse an established codebase, not an inherited monetary distribution or a snapshot of classical claims. The initial absence of that migration debt is a primary competitive advantage, not a secondary marketing feature. We want long-term holders to retain practical control without privileged approvals or an initial classical-key migration obligation; absence from the network is not abandonment. Preserve the accepted B-to-A compatibility contract and fair-launch direction. Prefer transparent, owner-controlled evolution and accessible recovery over discretionary historical-balance intervention. This is a product-value statement and rationale for existing scope, not a new consensus restriction, release gate, guarantee against every future emergency, or approval of a new recovery mechanism. Any future cryptographic transition requires separate review and an explicit owner decision under the existing process.

**Fair distribution across centuries (owner direction, 20 December 2026).** Aim to preserve open opportunities to earn newly issued coins across many generations, without premine or privileged allocation, while protecting the control of inactive owners. The owner-selected working Mainnet baseline and remaining review are recorded in [D07](DECISION_REGISTER.md#d07--monetary-parameters-and-all-reward-paths). Testnet emission remains unchanged. The early 16-year example is a comparison case, not an approved schedule or a guarantee of broad ownership.

The product goals for Genesis v1 are:

1. Independent Qaspa network identity and a reproducible genesis.
2. A clearly specified post-quantum authorization policy for protected funds.
3. A normal wallet payment lifecycle: create, receive, spend, back up, restore and spend again.
4. Transparent PQ payments in the first release, with a compatible foundation for optional one-time PQ receive invoices in the later Stage A update. Genesis v1 makes no receiver-unlinkability claim.
5. Mining and spendable rewards on the independent network, with the intended kHeavyHash / Stratum compatibility validated on real hardware.
6. A minimal explorer and operator stack that report the same canonical chain as the nodes.
7. A reproducible, observable launch rehearsal and a fair-launch procedure with no hidden premine.

Performance is a product objective, not a claim. Publish measured throughput, latency, signature verification cost, resource use and network behavior only after reproducible benchmarks. Do not compare 2,080-byte Kaspa OTS primitive signatures against 3,739-byte Qaspa *full witnesses* without also counting Kaspa's redeem scripts, actual transaction wire bytes, CPU, mass and wallet recovery.

## 2. MVP boundary

**20 December 2026.** The [launch decisions](OPEN_DECISIONS.md#launch-decisions-of-20-december-2026) retain MuHash and ML-DSA-44 per input for the first operational Testnet. Keep T32 on its research branch. Rehearse ML-DSA-87 per input before Mainnet and assess QuHash separately before choosing the monetary state commitment. The [20 December owner decision in #122](https://github.com/qaspa-org/qaspa/blob/599f9300a203504e8d596cfb6d10815f7289bc50/docs/product/research/AUTHORIZATION_MODEL_AND_DEFAULT_SUITE_2026-12-18.md#owner-decision--20-december-2026--signature-groups-deferred) closes the group-timing question recorded in #137: groups are deferred until after MVP and required for neither the operational Testnet nor the first monetary Mainnet. Keep ML-DSA-44 per input on Testnet and ML-DSA-87 per input as the Mainnet default. No group implementation, activation or future delivery commitment is approved.

**Owner amendment, 13 December 2026:** qualify native 24-word PQ root recovery before monetary Mainnet; keep current Testnet/#90 independent and old random keys/backups usable. [PQ root wallet plan](execution/PQ_ROOT_WALLET_PLAN.md) refines existing D08–D10/RQ-13/G4. No consensus change or automatic Stage A expansion. Older random-only wording applies to the existing foundation/legacy profiles.


### Release sequence accepted on 5 December 2026

| Stage | Product scope | Release boundary |
|---|---|---|
| B — Genesis v1 | Transparent PQ payments, spendable PQ mining rewards, wallet recovery and a working independent network | Complete the shared PQ foundation and all Stage B acceptance gates; no invoice-privacy requirement |
| A — Later update on the same chain | Optional one-time PQ receive invoices, durable per-invoice keys, discovery, reuse warnings and reviewed receiver unlinkability | Qualify G6 over the exact released B output/verifier/relay contract, using unchanged B binaries; requalify affected wallet/service behavior |

The stage letters refer to the privacy alternatives in decision 9; they are not version numbers. A remains the product direction after B. Neither stage includes confidential amounts or sender/graph/network anonymity. This sequence does not itself authorize a public mainnet launch or promise a release date.

**PQ system-safety claim boundary (research open; [deeper authenticated-state threat model](research/KASPA_PQ_DEEP_TRADEOFFS_2026-12-07.md)):** B's ML-DSA money-authority design alone does not establish a quantum-resistant **UTXO state commitment**: current Qaspa consensus still uses inherited MuHash. [RQ-01 and RQ-09](research/KASPA_PQ_ARCHITECTURE_COMPARISON_2026-12-07.md) require competing hash-only designs, a clear adversary/property statement, selected-parent/reorg/pruning/snapshot tests and independent review before representing the *whole L1* as PQ-safe. This does not mandate Kaspa's proposed hash queue, change Stage A to a consensus upgrade, or automatically prevent independent wallet/mining/services development. The outcome and any proposed consensus code must be separately approved under D19/P0-15.

The priority labels P0/P1/P2 below describe product scope. They are separate from the numbered implementation Phases 0–4 in the execution map; the implementation phases may overlap where their dependencies permit.

**Fair participation over decades.** The owner wants people who discover Qaspa years after launch to have a meaningful opportunity to earn newly issued coins. Publish the rules and mining access fairly, start without a premine and preserve the control of long-term owners. Compare distribution across decades alongside miner participation and security. The [six-priority plan](PRELAUNCH_IMPLEMENTATION_PLAN.md#distribution-over-decades) compares options under D07. No Mainnet schedule is selected.

### P0 — required before the Stage B public Genesis v1 launch

| Workstream | Included | Completion evidence |
|---|---|---|
| Network identity | Unique immutable Qaspa identity, genesis commitment, network-specific address/signing binding, P2P/RPC defaults and Qaspa seed configuration | Fresh nodes reject wrong-network peers before address gossip/IBD/relay; every participating wallet, miner and service verifies the same expected identity; Qaspa↔Kaspa negative tests and public/private peer-address admission are qualified |
| Genesis and consensus | Independently reproducible genesis, explicit consensus parameters, DAA/emission schedule and activation policy | Independent builds produce identical genesis and parameters; consensus tests cover boundary conditions |
| PQ transaction contract | Reviewed compact PQ output for ordinary payments and rewards, versioned spend semantics, chain-bound signing domain, context/signing mode, canonical serialization and strict validation | Positive and negative consensus vectors; cross-language vectors where clients use different implementations |
| Bounded PQ data carrier (owner-approved, 13 December 2026) | Prelaunch support for bounded ordinary transaction payload; existing P2P/RPC admission contract revision 2 separates it from empty-only nodes. Genesis, Chain ID, ML-DSA signing version/domain, output and address bytes remain unchanged | Qualified signing/validation/relay/resource boundaries and mixed-revision rejection on the exact candidate; no token engine, arbitrary-code VM or live pilot activation is implied |
| Mempool and fees | Class-aware standardness, script/witness limits, mass, sigop cost, dust and fee estimation | Exact boundary tests; valid PQ transaction relays; legacy limits are not globally weakened |
| Wallet | PQ account/signer, shared covered random-key inventory for receive/change/reward destinations, UTXO selection, send-all, fees, encrypted persistence and recovery | Two wallets complete a payment; restored wallet finds and spends its funds; destination keys are durable and backup-covered before exposure |
| Upgrade compatibility | Stable shared output/verifier/relay rules, preservation of B UTXOs and a small versioned wallet/backup contract | Qualify B's ordinary fresh-key payment/change/reward paths and wallet/backup contract; unknown versions cannot bypass authorization. Actual first-A compatibility with unchanged released B binaries is qualified later in Phase 4/G6 and is not a B release prerequisite |
| Mining rewards | Shared compact PQ reward contract across all BlockDAG reward paths, maturity and spending | Accepted reward ledger, including relevant merge-set branches, reconciles with supply/fees; mature rewards are spent with PQ authorization |
| Mining compatibility | kHeavyHash and Stratum Bridge adapted to Qaspa identity and payout contract | At least one named physical ASIC/firmware configuration mines an accepted Qaspa block; configuration is published |
| Explorer and services | Minimum network status, accepted transactions, exact amounts, history/balance/UTXO and explicit index coverage | Node, indexer, DB, API, socket and browser agree through mining/restart/reorg; incomplete history is not a false zero balance |
| Release operations | Reproducible binaries/configuration, secure RPC exposure, monitoring, full native history on project-operated launch/reference/archive nodes, backups and recovery runbook | Clean-machine rehearsal succeeds; release artifacts are reproducible; independent archive copies and genesis-to-checkpoint restore/coverage are verified |
| Fair launch / mining decentralization | Published genesis, supply/emission rules, no hidden premine or privileged allocation, public miner software and one public start procedure; measure hardware, pool and rental-hash concentration | Independent reviewer reproduces genesis/supply; G9 publishes launch assumptions, source coverage, confirmation limits, pool/solo policy and monitoring/runbook. Equal hashrate distribution is not promised; slow-start, whitelisting and PoW changes are not approved defaults and require separate owner decision; see RQ-18 |

### Project-operated history retention — owner direction, 13 December 2026

Full native history retention is part of Stage B launch operations under existing **D10/D13, P2-08, P3-02/P3-06/P3-07 and G7–G9**:

- Project-operated launch, reference and archive nodes must start with `--archival` from their chain's genesis. Record the effective setting in the existing profile/runbook and verify it on the actual deployment; an ordinary-user default is not the project launch configuration.
- Maintain **at least two complete, independently recoverable archive copies in separate host/storage failure domains**, with consistent, verified restorable backups. Record each copy's genesis, covered range and common protected checkpoint, plus backup cadence and observed lag. Two directories on one host do not meet this independence requirement; protection of a checkpoint is not a zero-loss promise for a newer unprotected tail.
- Native block bodies and transaction bytes, interpreted under the chain's validated accepted ordering, are the source for reconstructing historical effects. The Explorer/PostgreSQL index is an additional searchable projection, not a substitute for the full native archive or a second consensus authority.
- Qualify restoration to separate storage and verify genesis-to-checkpoint coverage, block/body integrity and accepted effects against the selected chain/profile and an independent node observation. Resume ingestion from that checkpoint and prove the resulting history and current state agree. An archive flag, a matching tip or a successful database-open command alone is insufficient.
- A node that starts late, catches up through pruning/IBD, or has already deleted history must report its actual range. Enabling archival mode does not recover missing bodies. Restore gaps from a verified complete source/backup before claiming full history; preserve the remaining complete copies during recovery.

Ordinary users retain the choice to run pruned nodes. This is an operating policy for project infrastructure, not a consensus rule forcing every participant to retain all history, a new archive protocol or a new storage subsystem. Existing disposable test fixtures keep their explicit lifecycle. **Status:** the retention requirement is accepted; this document does not establish deployed independent archives or a passing launch restore receipt. Record those results for the actual Public Testnet and Mainnet candidates in the [launch checklist](LAUNCH_READINESS_CHECKLIST.md).

### P1 — after Stage B, including the Stage A privacy update

- Stage A: one-time invoice issue/pay/discover/reuse-warning lifecycle, encrypted per-invoice journal, backup/restore and independently reviewed receiver unlinkability. G6 is required before claiming this feature.
- Flutter UI connected to the real Rust wallet backend on one agreed native platform.
- Pool accounting and share handling; invoice-based PQ payout batches once Stage A is qualified.
- Additional ASIC families and firmware combinations.
- Expanded operational dashboards, alerting and public node/operator documentation.
- Additional wallet platforms and packaging.

Pool accounting/share handling remains P1 after the Stage B solo reward path is qualified. This accepted sequencing is not a final decision that Mainnet should launch solo-only. RQ-18 must inform the D17/G9 owner decision on whether pooled mining is needed at public Mainnet and, if so, which architecture. Do not silently promote a pool implementation into Stage B or assume it is unnecessary for Mainnet.

P1 must not be represented as complete merely because source code or a development Compose service exists.

### P2 — explicitly deferred

- Confidential amounts, Pedersen commitments and range proofs.
- Full sender anonymity or transaction-graph anonymity.
- Network-layer anonymity such as Tor/I2P.
- Reusable public stealth/payment codes until a reviewed unlinkability construction exists.
- Stealth/private coinbase rewards.
- General smart-contract/L2 scope, marketplace/PoUW and unrelated tokenomics.
- New PoW algorithm or a new GPU miner.
- Multi-platform Flutter release and app-store distribution.

## 3. Product and cryptographic claims

The owner has accepted Stage B first, followed by Stage A. B protects spending with the selected PQ contract while amounts, destinations and transaction history remain public. A adds a conditional receiver-unlinkability claim for fresh privately delivered invoices; its detailed construction still requires review.

The previously identified mismatch between the saved ML-KEM discovery design and PR #19's invoice key-hash design is tracked in [OPEN_DECISIONS.md](OPEN_DECISIONS.md). The accepted recommendation for A is the interactive invoice key-hash path, without on-chain KEM discovery. Reconcile its canonical specification before A implementation; any shared output, commitment or signing rule used in B must be frozen and reviewed before B. PR #19's inherited Genesis-v1 invoice scope must be aligned with this newer staged product decision. Its VM PoC is not proof of the final chain-bound contract or production relayability.

### B-to-A compatibility contract

Use the same reviewed compact PQ output and signing contract for B's transparent payments/rewards and A's later fresh invoice destinations. This shared foundation is required in B; the invoice workflow can be deferred. Ordinary B addresses do not force users to reuse keys, and fresh change addresses remain sound wallet behavior without a receiver-unlinkability product claim.

The first A release is required to change only key issuance, invoice transport, scanning of already-supported destinations and the necessary wallet/service behavior. Its transactions must use the exact released B output/script, commitment, signing domain and normal relay rules. Demonstrate this with unchanged released B node binaries. A feature needing different consensus or standardness is excluded from first A and becomes a separately scoped future proposal; it is not a hidden coordinated-upgrade fallback. No new genesis, replacement asset, snapshot, mandatory sweep/token swap or unconditional chain reindex is part of B-to-A.

Preserve validation and spending of B UTXOs after A, and preserve access to B funds when migrating/restoring wallets. New independently generated invoice keys require updated backups; an old backup cannot recover keys it never contained. Version the wallet schema, make migration recoverable and explicitly document downgrade support. Never make unknown outputs/scripts spendable as a shortcut to future compatibility.

B already needs a shared covered inventory of random keys for ordinary receive, change and mining-reward destinations. Phase 1 owns small pre-backed batches and safe issuance; A reuses the same mechanism and adds invoice lifecycle metadata. This avoids manual backup after every payment without pretending that a static seed derives future independent keys. A stale restored snapshot retains/scans potentially issued keys and does not recycle an uncertain destination into new issuance. **Additional pre-public wallet capacity research RQ-15:** the current Wallet #37 `PaymentKeyInventory` uses 64-key batches and a hard 1,024-key inventory limit with retained allocated/spent keys. This is a safe bounded development choice, but may exhaust fresh address issuance in long-lived public wallets. [Alternatives, exact source and non-blocking tests](research/PQ_WALLET_RECOVERY_CRYPTO_SECURITY_2026-12-07.md#5-newly-observed-high-impact-capacity-issue-in-wallet-37) belong to existing D08–D10/P1-04/06. **Do not delete keys, invent HD derivation or block W1/H2** merely because the research is open. See [Phase 1](phases/PHASE_1_PQ_WALLET.md) and [Phase 4](phases/PHASE_4_PRIVATE_RECEIVE.md): local durability and independent backup coverage are distinct guarantees, and exhaustion blocks operations needing a fresh key until coverage is restored without deleting access to existing funds.

Freeze the shared chain ID, suite, signing domain, commitment construction, address/output versions and resource policy before B. Reconcile opcode allocation with the selected upstream baseline before assigning bytes; PR #19 reports a candidate-opcode collision with the PR #18 Toccata work. This is a concrete compatibility dependency, not a requirement to finish all upstream migration first. See the [PR #19 design snapshot](https://github.com/qaspa-org/qaspa/blob/3696ea1683149d370ec1a84a90e84235a77f0592/docs/plans/PQ_STEALTH_RECEIVE_V1.md).

### Critical details covered by the expanded plan

| Boundary to settle | Concrete requirement | Detailed owner |
|---|---|---|
| Commitment and destination codec | Resolve security target, digest length, address-length budget and actual codec together; an inherited prefix alias is not the chosen wire format | [Phase 0](phases/PHASE_0_PROTOCOL_FREEZE.md), D02–D03 |
| Monetary script/version policy | Enforce supported PQ semantics in consensus creation/spend/reward paths; mempool rejection alone is insufficient | [Phase 0](phases/PHASE_0_PROTOCOL_FREEZE.md), D04 |
| Shared wallet and backup inventory | B receive/change/reward keys are durable and backup-covered before exposure; A reuses the inventory. Recoverable migration and stale restore never recycle uncertain issued keys | [Phase 1](phases/PHASE_1_PQ_WALLET.md), reused by [Phase 4](phases/PHASE_4_PRIVATE_RECEIVE.md), D08–D10 |
| BlockDAG rewards | Qualify all applicable merge-set reward paths, fee allocation, maturity and actual spending | [Phase 2](phases/PHASE_2_MINING_NETWORK.md), D07 |
| History availability | Apply the project-operated archive policy above; distinguish native archive, derived index and current-funds completeness; ordinary users may prune; no historical reindex merely to add invoices | [Phases 2](phases/PHASE_2_MINING_NETWORK.md) and [3](phases/PHASE_3_SERVICES_RELEASE.md), D10–D13 |
| Cross-language values/state | Exact atomic amounts, canonical destination parsing and accepted/reverted state agree from node through browser | [Phase 3](phases/PHASE_3_SERVICES_RELEASE.md), D11–D12 |
| Actual B-to-A compatibility | Preserve released B artifacts and a populated fixture; prove A with those unchanged binaries and existing funds/backups | [Phase 4](phases/PHASE_4_PRIVATE_RECEIVE.md), D16 and [qualification](QUALIFICATION_PLAN.md) |

The D-identifiers refer to the [decision register](DECISION_REGISTER.md). Each records a closure obligation rather than pretending that the remaining research or implementation is complete.

Required claim boundaries:

- ML-DSA library/key/address/script support is not a complete PQ wallet payment path.
- A VM test is not proof of mempool admission, P2P relay, mining, wallet recovery or production consensus.
- Existing secp256k1 ECDH/Schnorr stealth and ML-DSA-master-to-classical-delegation flows must not be marketed as PQ-safe spending.
- Receiver unlinkability does not hide amounts, sender inputs, timing, transaction graph, IP/network origin or external invoice disclosure.
- Stage A does not erase B-era public history. Moving old funds to a fresh destination leaves a visible transaction edge, and combining invoice outputs can link them. Privacy is prospective and conditional on the reviewed receiving/spending behavior.
- A 37-byte proposed output and a roughly 3,739-byte unlocking script are design-specific measurements, not proof that current policy accepts the transaction.
- A chain label, HRP or `NETWORK_NAME` string alone is not cryptographic network identity.
- PQ spending authorization does not protect against reorganization by external kHeavyHash hashrate. Confirmation guidance follows D17.
- A compact key-hash destination's public key is revealed when an output is spent, not merely when payments are received. Reusing that destination links its remaining and later payments to the exposed key. A planned move to a future supported suite can use ordinary spends while the old authorization is still trustworthy; migration after a cryptographic break is not guaranteed (D19).
- Stage A uses the same ordinary on-chain output class as fresh B destinations. Its additional discipline is one-time invoice issuance, private delivery and avoiding public owner/invoice metadata; scanning does not itself create privacy. A remote RPC operator can associate the destinations actually queried together or correlated within a wallet session, including retained invoice keys. This does not automatically identify which queried keys are invoices or reveal invoice contents or real-world identity. Using one's own trusted node removes that particular operator exposure but does not hide amounts, spend-time graph links, timing or network metadata.

## 4. Dependency order and delivery gates

The work is dependency-driven; independent service hardening can proceed in parallel, but no downstream payment claim can pass before its prerequisites.

G0 has two boundaries: an **implementation-ready candidate** with exact deterministic contract rules, and the **final release freeze** after implementation measurements, genesis evidence and required review. Downstream work consumes the candidate and supplies the evidence needed for final G0 PASS; it does not wait for its own runtime results before starting. [Phase 0](phases/PHASE_0_PROTOCOL_FREEZE.md) and the [qualification join](QUALIFICATION_PLAN.md#4-first-integrated-slice-and-dependency-joins) define this order.

| Gate | Required outputs | Depends on |
|---|---|---|
| G0 — Contract and release freeze | Candidate contract enables implementation; final B freeze closes measured values, genesis parameters and required review | Accepted direction and P0 definitions; downstream evidence closes final PASS |
| G1 — Independent chain | Chain identity, genesis, network defaults, seeds and address/signing binding | G0 candidate identity/construction; final evidence feeds G0 release freeze |
| G2 — Consensus contract | PQ output class, spend opcode/template, chain-bound sighash, signing mode and versioning | G0 candidate semantics and G1 identity |
| G3 — Relay and resource policy | Mempool class rules, size limits, mass/fees/dust/sigop calibration and DoS tests | G2 |
| G4 — Wallet money path | PQ signer, UTXO selection, send/change, durable keys, covered backup and restore | G2, G3 and minimal valid dev reward funding from P2-03; no need to wait for physical-ASIC qualification. P2-03 itself needs P1-04's minimal covered payout-key creation, so P1-04 (not only P1-01/02) is on the critical path to the first funded payment |
| G5 — Mining reward path | Compact PQ coinbase, maturity, reward spend and Stratum payout integration | G1, G2, G3 for construction; actual reward spend uses the G4 signer path (P1-02), so G5 PASS follows the G4 money path |
| G6 — Stage A privacy lifecycle | One-time invoice issue, pay, scan, consume/warn, restore, spend and B-to-A migration | Released B artifacts/contract; reviewed A workflow and unchanged-node proof |
| G7 — Multi-node qualification | Payment and reward scenarios across nodes, restart, reorg, wrong-network and negative tests | G1–G4 and local reward path; G5 hardware remains required for ASIC-support claims and Mainnet; the first software-only Public Testnet may leave hardware qualification open; repeat affected A scenarios |
| G8 — Explorer/operator qualification | Indexer/API/Explorer reflect canonical node state and recover after reorg/restart | G1, G7 |
| G9 — Launch rehearsal | Clean install, hardware, monitoring, backup, supply audit, public parameters and runbook | G0–G5, G7, G8 for B; include G6 and upgrade rehearsal for A |

G6 is explicitly outside Stage B scope, not a skipped test counted as PASS. The owner permits a first software-only Public Testnet with physical ASIC qualification explicitly open, subject to the [launch checklist](LAUNCH_READINESS_CHECKLIST.md#2-before-a-public-testnet); this does not qualify ASIC support or waive Mainnet hardware gates. Public B requires final G0 plus G1–G5 and G7–G9. Before A, requalify affected wallet/service behavior and prove compatibility against unchanged B consensus, relay and mining; no automatic node/miner rollout is introduced. Local/demo/hardware/public-release evidence stays distinct as specified in [Phase 3](phases/PHASE_3_SERVICES_RELEASE.md).

Upstream synchronization is a separate workstream. This MVP plan consumes an explicitly selected, reviewed upstream baseline; it does not require completing every upstream commit before product work can proceed. The other agent owns PR #18 and its migration ledger.

## 5. Estimates and planning assumptions

The earlier MVP audit estimated roughly 5–10k changed handwritten LOC for a narrower transparent-PQ CLI MVP and roughly 7–14k including a single Flutter native target. The later one-time receiver-unlinkability specification separately estimated 1.35–3.25k production LOC plus 1.55–3.2k tests/integration for its PQ stealth subsystem. These are historical planning references.

The prior **8–16.5k combined B+A envelope** is also historical and is superseded for current planning by the phase breakdown in the [execution map](README.md). Do not add or subtract the old overlapping subsystem ranges. Compact outputs, PQ signing, relay/fees and ordinary wallet recovery belong in B even when earlier estimates placed them in the invoice subsystem. The decision-table figure of 0–400 LOC for transparent payments means incremental privacy-specific work only; it is not the cost of a usable PQ network.

The current phase documents state their own ranges, confidence and ownership so the shared foundation is counted once. Phase 0 specification/fixture work is distinct from production code; Phase 1 owns the shared signer/storage/policy implementation; later phases own mining/service qualification and invoice additions. Use the execution map's reconciled totals and re-estimate after the integrated slice. Exclude copied upstream code, generated bindings, lockfile churn and mass formatting. Optional Flutter remains separately scoped, with the older 1.6–3.4k range only a provisional reference.

LOC is a capacity estimate, not an acceptance criterion. Re-estimate each work package after source-level design and the first working vertical slice. Do not use the older 7–15 working-day estimate as a launch commitment; it was a low-confidence estimate for a narrower CLI candidate.

## 6. Status discipline

Use exactly these statuses in the implementation matrix:

- **Implemented** — code exists on the default branch and the specific behavior is source-verified.
- **Partial** — some implementation exists, but a required product path is missing.
- **Draft proposal** — design/test PoC exists only in an unmerged PR.
- **Unverified** — code exists, but current reproducible tests/evidence are absent.
- **Missing** — required behavior is not implemented.
- **Owner decision** — design choice is intentionally unresolved.

A queued workflow is not PASS. A successful build is not a payment E2E. A service E2E is not PQ money-path qualification. A devnet is not mainnet. A PR description is not evidence of merged implementation.

## 7. Work ownership

| Workstream | Owner |
|---|---|
| Product scope, MVP plan, open decisions and acceptance contract | Product-plan owner |
| Upstream Rusty Kaspa migration and PR #18 | Separate upstream agent |
| API hardening, service CI and PR #20 | Separate implementation/security agent |
| Shared PQ output foundation and later Stage A invoice proposal, PR #19 | Protocol implementation owner; reconcile inherited Genesis wording with this accepted sequence and independent review |
| Consensus, wallet, mining, services and release implementation | Assigned implementation owners against this plan |

The owner's accepted direction is recorded here and in the decisions document. Unspecified constants and unresolved protocol choices must be resolved before becoming Genesis rules; owner acceptance does not substitute for technical qualification or a public-launch decision.

### Public Testnet — owner-approved execution split (9 December 2026)

The immediate Stage B milestone is the [closed shared pilot](#closed-shared-pilot--owner-clarification-9-december-2026) clarified below; a reproducible Public Testnet candidate follows it. Integration and recovery remain the same existing workstream, not a new product phase. The controlled PQ devnet already has an implementation of independent identity/genesis; that does not qualify the public Testnet profile or bootstrap. Mining #34, Wallet #37 and Services #35 are merged implementation baselines. Their historical sibling receipts do not establish the final release-candidate result. A combined controlled-profile receipt now exists for the #65 merge source; see [STATUS.md](STATUS.md#closed-shared-pilot--integration-receipt).

**Ownership (approved by the product owner):**

| Workstream | Accountable owner | Required delivery |
|---|---|---|
| Public Testnet network profile, genesis and immutable Chain ID; network/address/signing binding; P2P bootstrap, seed nodes and discovery | Product owner / C + N | One reviewed, reproducible Testnet-only manifest and supported node profile; Qaspa-specific bootstrap and identity/recovery evidence, including wrong-network rejection and fresh-node sync. Actual public seed locations/operators, domains and parameters are not chosen by this assignment. |
| Node/mining/reward qualification, full-depth IBD/pruning and node-side recovery | Product owner / N with C | Authoritative producer receipts and qualified history/UTXO capabilities; physical ASIC evidence remains a separate applicable G5 requirement. |
| Wallet compatibility, durable ownership and recovery | Artem (@artemrootman), W — [#58](https://github.com/qaspa-org/qaspa/pull/58) | Consume the owner-provided profile and existing signer/storage interfaces. Verify identity, actual payments, backup/restore, original-operation retry and spend after recovery against that profile. No new cryptographic or network identity contract. |
| Explorer, REST API, Socket.IO, Indexer and PostgreSQL; service deployment preparation | Artem (@artemrootman), S — [#55](https://github.com/qaspa-org/qaspa/pull/55) | Complete the existing service-side G7/G8/G9 and original P3 acceptance; prepare the Testnet-only deployment configuration, release artifacts, dependency/startup checks, monitoring, backup/restore, recovery and operator instructions using the current stack. |
| Cross-lane integration and final publication/launch | Product owner / integration, with Artem's W/S consumer evidence | Consume the merged H4 provenance fix in [#60](https://github.com/qaspa-org/qaspa/pull/60); prove the final H3 → H4 (+ supplement) → H5 on one exact candidate SHA and configuration, including applicable G7–G9 cases. Arrange independent execution of the runbook by a non-author, review its receipt and make the go/no-go decision. |

**Execution and handoff:** #55 remains Artem's implementation responsibility; do not introduce competing writers, a third Services continuation PR, or repeat completed #34/#35/#37 code. #58 retains Wallet recovery. #60 is the narrow shared H4 harness fix, not a second wallet implementation. Artem may continue independent W/S corrections, deployment templates and controlled rehearsals before the public profile is settled. C/N supply the single versioned profile/genesis/identity, expected RPC capabilities and bootstrap inputs; consumers verify them without duplicating their definitions. Requalify affected tests when those inputs change. Keep the existing [integration/recovery Goal](execution/NETWORK_RECOVERY_RELEASE_GOAL.md), [execution routing](execution/README.md) and [launch checklist](LAUNCH_READINESS_CHECKLIST.md) as the detailed acceptance path.

**Test funds:** defer a public faucet for the initial Testnet. Use legitimately mined, matured testnet rewards and ordinary PQ transfers to fund test wallets; document that test coins have no production value and the supported way to obtain them. Do not enable an inherited classical faucet, preallocate test balances in service databases, or create new faucet infrastructure to satisfy the first milestone. Revisit only if real external testing demonstrates a need and the owner separately approves it.

**Authorization and finish line:** this approves preparation and implementation ownership, not a live deployment, domain/hosting purchase, public seed deployment or an announcement. Actual deployment uses an owner-approved target, budget, network manifest and qualified artifacts. A software-only early Testnet may be explicitly limited under the existing checklist; it is not physical-ASIC qualification, Mainnet readiness or a whole-L1 PQ security claim. Independent cryptographic review, D19 claim disposition, remaining public identity/network/economic requirements and all applicable existing release gates stay in force. No new package IDs, decisions, CI gates or product features are introduced.

### Closed shared pilot — owner clarification (9 December 2026)

**Immediate target:** a persistent, closed PQ development network on one server for the owner and Artem, before inviting external users. Call it the shared devnet/pilot. Devnet describes the controlled network and test-only rules; it does not imply simulated consensus. Use real node processes, valid PoW mining, matured rewards, ordinary PQ payments, and the existing Wallet/Services stack. Public Testnet remains a later, separately qualified milestone under the ownership above. The [scoped node/miner integration receipt](STATUS.md#closed-shared-pilot--integration-receipt) records launcher source and recovery evidence; actual-server deployment and the complete Wallet/Services money path retain their existing owners and acceptance.

- **Topology and access:** reuse the existing `pq-devnet-1` contract, three node processes with separate ports/data directories, and two competing software miners by default; an optional third uses the third node. Each miner has a distinct Wallet-backed payout address, log and loopback stats endpoint. Use explicit local peers and keep the current loopback identity/access boundaries. Native Linux x86_64 processes from the qualified bundle are sufficient; SSH access/port forwards can give both participants access without public RPC or public seeds. Bound per-process cache/CPU use on the shared host. The concrete server and authorized access must be supplied before remote execution.
- **Real mining and adjustable activity:** `miner-agent` already performs PoW and supports `--threads` and `--target-bps` in solo mode. Start with an aggregate nominal pacing of 10 mining/submission iterations per second (5 + 5 for two miners, about 3.33 each for three), with a shared mining-thread budget and actual cadence measurements. These are adjustable operator defaults, not a performance guarantee. Pacing limits each miner's loop, not accepted network-wide BPS; work/submit overhead and other miners still matter. DAA adjusts difficulty from block work/time, not transaction load or node count. Miner pacing is not an approved public consensus-rate choice.
- **Persistent lifecycle:** extend the existing bundle/runbook operations with a thin node/miner launcher. Provide start, stop, status/logs and miner control; document an explicit coordinated reset procedure separately. The first launcher does not automate destructive reset while Wallet/Services reconciliation remains owned by W/S. Ordinary stop, crash recovery, host restart and compatible bundle updates preserve node databases, service state, wallet keys and backups. Disposable E2E scripts which clean test databases/temp directories are not the persistent launcher. Reset must coordinate all pilot nodes and the corresponding service cursors/database through the existing W/S owner; never automatically delete wallet backups. Coordinate Wallet operation/history reconciliation through the existing W owner as well. Preserve each participant's separate wallet key store and backups; never silently reuse stale pending/accepted operation state after a chain reset.
- **Parameters without a framework:** keep operator settings in one small explicit test configuration, using existing options. Logging, ports, miner pacing/threads and endpoint locations do not create a new chain. Consensus rules remain fixed for a running instance. An incompatible experiment changes the recorded identity/genesis inputs, starts fresh separate chain/service state, preserves old diagnostics and updates every affected consumer/vector. The current PQ profile does not accept arbitrary parameter overrides; its data marker is not a fingerprint of arbitrary consensus changes. Do not enable silent overrides, hot consensus edits or a generic profile/activation system.
- **Implementation:** use the small [shared pilot launcher](../../testnet/pilot/README.md), fixed existing PQ profile and public-only operator configuration. Its process/RPC/HTTP status consumes the existing endpoints; it does not create a new service supervisor, balance indexer or Wallet key manager.
- **Handoff and ownership:** C/N first provide the existing controlled-profile inputs, node lifecycle and H3 producer evidence. Artem retains #58 Wallet and #55 Services/bundle/runbook, consumes those inputs and continues his own corrections. Do not wait for public genesis/seeds to exercise the closed system. Public-profile introduction later triggers the affected consumer checks; no competing writers or duplicate Services continuation.
- **Evidence:** identify the source SHA, binary/configuration inputs, actual mining cadence and history boundaries. Prove mining → maturity → two-wallet PQ payment → restart/backup/restore → another real payment, plus applicable multi-node recovery on this topology. A pilot receipt is a scoped milestone, not automatic completion of the full integration Goal. Slow miner pacing stretches score-based maturity/pruning in wall time; full-depth qualification uses the selected rules and actual state progression, not a reduced-depth shortcut.
- **Later boundary:** single-host success does not qualify independent operators/failure domains, public bootstrap/propagation, physical ASICs or public security claims. Those existing release requirements remain applicable to their later milestone and do not block controlled development. A subsequent public test network gets its own approved identity/parameters and qualification; private pilot keys/state do not silently become public launch state.

## 8. Supporting documents

- [Execution map and current phase estimates](README.md)
- [B-to-A compatibility contract](UPGRADE_COMPATIBILITY.md)
- [Critical decision register](DECISION_REGISTER.md)
- [Detailed E2E qualification and evidence plan](QUALIFICATION_PLAN.md)
- [Phase 0: shared protocol freeze](phases/PHASE_0_PROTOCOL_FREEZE.md)
- [Phase 1: ordinary PQ wallet and shared foundation](phases/PHASE_1_PQ_WALLET.md)
- [Phase 2: mining, rewards and network](phases/PHASE_2_MINING_NETWORK.md)
- [Phase 3: services and release](phases/PHASE_3_SERVICES_RELEASE.md)
- [Phase 4: first compatible invoice update](phases/PHASE_4_PRIVATE_RECEIVE.md)
- [Monorepo and component development guide](../monorepo.md)
- [Privacy and quantum strategy](../PRIVACY_AND_QUANTUM_STRATEGY.md) — historical strategy; where it conflicts with this plan or the Genesis v1 spec, reconcile before implementation.
- [PR #19 Genesis v1 proposal](https://github.com/qaspa-org/qaspa/pull/19) — Draft proposal and test-only PoC; not merged implementation.
- [PR #20 security/service work](https://github.com/qaspa-org/qaspa/pull/20) — separate agent's implementation branch; not the complete PQ payment lifecycle.
- [PR #18 upstream migration](https://github.com/qaspa-org/qaspa/pull/18) — separate agent's upstream responsibility.
- [PR #21 README/vision](https://github.com/qaspa-org/qaspa/pull/21) — merged project presentation, not the implementation roadmap.
- [Current status](STATUS.md)
- [Testnet/Mainnet readiness checklist](LAUNCH_READINESS_CHECKLIST.md)
- [MVP acceptance and E2E contract](MVP_ACCEPTANCE.md)
- [Open Genesis decisions](OPEN_DECISIONS.md)
- [Implementation evidence matrix](IMPLEMENTATION_MATRIX.md)

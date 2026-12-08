# Qaspa Research Library

**Updated:** 8 December 2026. **Status:** non-normative research and evidence archive. This library does not approve consensus bytes, activate a feature, add a release gate or replace the MVP/Decision Register.

## Read this first

1. [Current project status](../STATUS.md) — exact active PR heads/checks and accepted-vs-open directions.
2. [Testnet/Mainnet readiness checklist](../LAUNCH_READINESS_CHECKLIST.md) — concrete implementation and release evidence.
3. [This research index](README.md) — current decision-facing reports and historical/superseded reports.
4. [Cross-component decision impact](MVP_DECISION_IMPACT_AND_HANDOFFS_2026-12-07.md) — who owns each question, when it matters and what can continue independently.
5. [Decision Register](../DECISION_REGISTER.md) and [Risk Register](../RISK_REGISTER.md) — canonical D/R items.
6. [MVP plan](../QASPA_MVP.md) and the [Core candidate protocol](https://github.com/qaspa-org/qaspa/blob/mvp/core/docs/protocol/PQ_PAYMENT_V1.md) — product scope and candidate bytes. Research documents are not normative protocol sources.

## Current research register

| Area | Research IDs | Current state | Primary read |
|---|---|---|---|
| UTXO state commitment and full-L1 PQ claims | RQ-01, RQ-09 | Native engineering evidence package complete; no replacement selected and no independent crypto audit. | [Decision evidence](UTXO_COMMITMENT_DECISION_EVIDENCE_2026-12-07.md) |
| Output/suite, script eligibility and proof-system safety | RQ-02, RQ-03, RQ-08, RQ-14 | Candidate protocol in Core #33; exact public contract and independent review remain. | [Critical source audit](PQ_CRITICAL_ASSURANCE_SOURCE_AUDIT_2026-12-07.md), [deep trade-offs](KASPA_PQ_DEEP_TRADEOFFS_2026-12-07.md) |
| Wallet durability, recovery and key lifetime | RQ-06, RQ-13, RQ-15 | W1/W2/H4 have implementation evidence; 1,024-key inventory limit and public lifetime policy remain. | [Wallet recovery/security](PQ_WALLET_RECOVERY_CRYPTO_SECURITY_2026-12-07.md) |
| Wallet acceptance and intent binding | RQ-16, RQ-17 | Source-level adversarial findings; native Rust/selected-chain negative qualification remains. | [Uncertainty/assurance regression](PQ_UNCERTAINTY_ASSURANCE_REGRESSION_2026-12-07.md) |
| PQ resource economics and history completeness | RQ-07, RQ-10 | Partial measurements and sync evidence exist; final 10-BPS profile and explicit history guarantees remain. | [Consensus resource research](PQ_CONSENSUS_RESOURCE_UPGRADE_RESEARCH_2026-12-07.md) |
| Mining launch distribution, ASIC/hashpower concentration, pool architecture, miner incentives and PoW/pool attacks | **RQ-18A–J** | **Source collection v8 checked 8 Dec; no conclusion or design selected.** Includes fair-launch/slow-start/ASIC-resistance case studies, mining-economics/security-budget and attack literature, KatPool/Braidpool/P2Pool implementation references, payout models, timestamped hardware/rental/pool snapshots, a pool-control/decentralization comparison matrix, a first-order solo block-count variance model, and a read-only Qaspa code audit of blue/red/non-DAA coinbase rewards and 1,000-DAA maturity. The variance model is not a DAG reward forecast; conflicting market attribution remains explicitly unassigned. | [RQ-18 mining/pool dossier](MINING_DECENTRALIZATION_AND_POOLS_2026-12-08.md) |
| Public network bootstrap, peer diversity, propagation and routing resilience | **RQ-19A–F** | **Source collection v5 checked 8 Dec; no network design selected.** Adds Ethereum devp2p network/fork fields, BIP-324 transport/authentication boundary, BIP-155 address-type distinction and Bitcoin Core ASMap/ASN peer grouping as comparative primary sources; refreshes the read-only Qaspa audit to current master and Sync/Core/Mining/Services/Wallet candidate heads. The inherited identity/bootstrap gap remains an existing P0-03/G1 obligation, not a selected fix. | [RQ-19 network bootstrap/routing dossier](NETWORK_BOOTSTRAP_AND_ROUTING_RESILIENCE_2026-12-08.md) |
| Stage A receiving privacy and optional extensions | RQ-04, RQ-05, RQ-11, RQ-12 | Deferred/future; do not expand Stage B. | [First comparison](KASPA_PQ_ARCHITECTURE_COMPARISON_2026-12-07.md), [second comparison](KASPA_PQ_DEEP_TRADEOFFS_2026-12-07.md) |

RQ-18A–J is research under existing D07/D17/D18 and R19/R20. RQ-19A–F is research under existing D02/D13/D17 and R12/R19. Neither creates a new D-item, implementation package, pool/network implementation branch, consensus change or mandatory CI gate. Source collection is not an owner decision.

## RQ register — concise status for agents

| ID | Question | Status / decision boundary |
|---|---|---|
| RQ-01 | UTXO state/snapshot commitment | Engineering evidence package complete; owner choice and independent crypto review open. |
| RQ-02 | Output commitment size and ML-DSA suite/security target | ML-DSA-44 candidate in Core; final public bytes/security target not frozen. |
| RQ-03 | Legacy #19 vs current #33 monetary/script format | Use the #33 B candidate; do not revive old #19 bytes without a separate decision. |
| RQ-04 | Stable public receive / reusable address | Stage A/future; no B dependency. |
| RQ-05 | Fee sponsorship and signing intent | Future; keep current full-context signed transaction and retry semantics. |
| RQ-06 | Key durability, backup coverage and retries | W1/W2/H4 evidence exists; final exact-head qualification and public backup contract remain. |
| RQ-07 | PQ mass, fees and sustainable throughput | D18 release profile and real 10-BPS measurements remain. |
| RQ-08 | Legacy transaction/script paths that could bypass PQ-only spending | Actual consensus fail-closed boundary and negative corpus remain a B consumer gate. |
| RQ-09 | Full-L1 PQ claim inventory | Pre-public security-claim review; distinguish signatures, state commitment, PoW, trust roots and transport. |
| RQ-10 | Snapshot, pruning, scan and spent-history completeness | IBD evidence exists; define exact archive/pruned-node and wallet-history guarantees. |
| RQ-11 | Receiver privacy and metadata leakage | Stage A; no B unlinkability claim. |
| RQ-12 | ZK and future proof-system lanes | Exploratory/future; no new verifier or VM in B. |
| RQ-13 | Random backed batches vs deterministic key derivation | Decide before final public backup format; do not silently change the current covered-batch design. |
| RQ-14 | Alternative signatures, scripts and ZK verification | Research only; direct ML-DSA remains the B candidate. |
| RQ-15 | Wallet key-inventory lifetime | Current cap is 1,024; bound the public profile or qualify lossless expansion/rollover before a lifetime promise. |
| RQ-16 | Wallet false Accepted inference for conflicting transactions | Source-level counterexample; native Rust/selected-chain negative qualification remains. |
| RQ-17 | Final signed transaction vs user-confirmed intent | Verify the final C-signed bytes are bound to W's durable intent before broadcast; caller contract remains to qualify. |
| **RQ-18A–F** | **Fair launch, hardware/rented hash, pool control, payouts, 51% economics and monitoring** | **Source collection v8.** No solution selected; collect synchronized market data and Qaspa-specific reward/reorg evidence before D07/D17/G9 decisions. |
| **RQ-18G** | **Emission, miner incentives and security budget** | Source collection added: current CCAF security-budget research, fee-market and subsidy/fee incentive papers. Bitcoin findings are comparison evidence, not Qaspa forecasts. |
| **RQ-18H** | **Selfish mining, DAA, pool attacks and mining transport security** | Source collection added: selfish mining, pool infiltration/withholding, pool hopping, Stratum and routing attacks. Qaspa-specific simulations remain open. |
| **RQ-18I** | **Production pool implementations and DAG-aware share-to-payout accounting** | Source collection v8 adds Qaspa's source-level blue/red/non-DAA coinbase and DAA-maturity semantics plus a third-party maturity-tracker correction as a failure case. No Qaspa pool design selected. |
| **RQ-18J** | **Solo-mining reward variance versus pool smoothing at Qaspa block rate** | First-order Poisson block-count model added for a conditional 10-BPS baseline. It is explicitly not an actual GHOSTDAG reward model; native blue/red/mergeset/maturity simulation remains required before D17 decisions. |
| **RQ-19A–E** | **Bootstrap, peer/ASN diversity, GHOSTDAG propagation, routing attacks and public network operations** | Source collection v5. Includes the Qaspa default-branch and active Sync/Core candidate seed/peer/identity audit plus multi-operator Testnet evidence plan; no seed/peer architecture selected. |
| **RQ-19F** | **Immutable Chain ID and cross-network isolation** | Source collection v5; source audit confirms the default and all active Sync/Core/Mining/Services/Wallet candidates still use a network-string-only P2P version message; Qaspa/Kaspa wrong-chain rejection requires the accepted P0-03 identity contract and a negative cross-network E2E. No wire format is selected here. |

## RQ-01 — current decision-facing evidence

**Use these as the current summary, not the old experiment status lines below:**

- [UTXO commitment decision evidence](UTXO_COMMITMENT_DECISION_EVIDENCE_2026-12-07.md) — overall recommendation, threat model, RQ-01 evidence and F1–F10 remaining scope.
- [Completed RocksDB and P2P transport results](UTXO_COMMITMENT_STORAGE_TRANSPORT_RESULTS_2026-12-07.md) — 15/15 matched RocksDB rows, 12 process-exit controls, actual three-node pruned IBD and live relay.
- [Queue identity and conditional bound](UTXO_COMMITMENT_QUEUE_IDENTITY_AND_STORAGE_2026-12-07.md) — full-record uniqueness, DAA premise and queue-size analysis.
- [Exact native DAG/DAA reacceptance and fresh opening](fixtures/README.md) — original native trace, cross-branch same-outpoint/different-DAA witness, independent MuHash replay, 93 fresh openings, 30 continuations and 217 rejected corrupt openings.
- [Reproducible fixtures](fixtures/README.md) — scripts, exact artifacts, commands and scope limits.

**Current conclusion boundary:** Hash-queue is a leading hash-based research candidate, not an approved or integrated consensus. The measured RocksDB pilot favours existing MuHash for storage/update cost. Full-state PQ claims still require an owner decision, independent qualified cryptographic review and exact production qualification.

## Research by subject

### Consensus, signatures and security

- [Kaspa ↔ Qaspa first comparison, RQ-01–RQ-12](KASPA_PQ_ARCHITECTURE_COMPARISON_2026-12-07.md) — source map and original option space.
- [Deep trade-offs, RQ-13/RQ-14](KASPA_PQ_DEEP_TRADEOFFS_2026-12-07.md) — NIST profiles, signature alternatives, output/state security and wallet derivation.
- [Critical primary-source assurance audit](PQ_CRITICAL_ASSURANCE_SOURCE_AUDIT_2026-12-07.md) — MuHash theorem assumptions, fixed-root threat game, NIST/RFC boundaries and wallet secret lifecycle.
- [Uncertainty-first adversarial audit](PQ_UNCERTAINTY_ASSURANCE_REGRESSION_2026-12-07.md) — RQ-16/RQ-17 source-level counterexamples and exact missing native tests.
- [Consensus resource/upgrade research](PQ_CONSENSUS_RESOURCE_UPGRADE_RESEARCH_2026-12-07.md) — mass, transport, KIP/version and proof-system source review.

### Wallet and recovery

- [Wallet recovery/crypto security](PQ_WALLET_RECOVERY_CRYPTO_SECURITY_2026-12-07.md) — covered batches, backup/restore, derivation options, 1,024-key inventory and security assumptions.
- [Uncertainty/assurance regression](PQ_UNCERTAINTY_ASSURANCE_REGRESSION_2026-12-07.md) — false Accepted inference and exact-intent review question.
- [Fixture index](fixtures/README.md) — wallet acceptance counterexample and reproducible source-level checks.

### Mining, launch and economics

- [RQ-18 mining launch distribution and pool source collection v8](MINING_DECENTRALIZATION_AND_POOLS_2026-12-08.md) — fair launch, ASIC supply, rented hash, pool architecture, production/prototype case studies, Qaspa blue/red/non-DAA reward semantics, DAA maturity, miner incentives, security budget, attack literature and conditional solo-variance model.
- [Cross-component impact and handoffs](MVP_DECISION_IMPACT_AND_HANDOFFS_2026-12-07.md) — D07/D17/D18 timing and C/W/N/S ownership.
- [Phase 2 mining/network implementation](../phases/PHASE_2_MINING_NETWORK.md) — existing accepted solo/ASIC/reward scope.

### Network bootstrap and routing resilience

- [RQ-19 network bootstrap/routing source collection v5](NETWORK_BOOTSTRAP_AND_ROUTING_RESILIENCE_2026-12-08.md) — DNS seed/peer discovery, Qaspa's inherited network identity/bootstrap source audit, layered network identity/transport/address types, ASN-aware peer grouping, eclipse/BGP/routing attacks and Testnet/Mainnet evidence needs.

### Process and branch integrity

- [Branch plan integrity](BRANCH_PLAN_INTEGRITY_2026-12-07.md) — branch-local plan preservation and agent handoffs.
- [Fixtures and source provenance](fixtures/README.md) — reproducibility requirements and limitations.

## Source coverage snapshot — 8 December 2026

- **RQ-18:** 89 unique URL targets after removing fragment-only differences, across academic papers, protocol specifications, Qaspa consensus source, external pool implementations, manufacturer listings, operator documentation and timestamped market snapshots.
- **RQ-19:** 49 unique URL targets after removing fragment-only differences, across peer-reviewed network/routing research, primary P2P/address/ASMap specifications and code, pinned Qaspa/upstream source files, active candidate PR refs and local network-test evidence.
- **Combined:** 129 unique URL targets after cross-dossier de-duplication and fragment normalization. This is a source count, not a quality score or proof of completeness. Peer-reviewed research, primary specifications/code, vendor claims, operator data and secondary aggregators remain separately labelled in the dossiers.

## Next research passes — no new implementation scope

The following order is a research queue, not an implementation priority or an approved design:

1. **RQ-18G/H/I/J — deepen source comparison.** Compare open/no-premine launch, Zcash-style slow-start, ASIC-resistance attempts, centralized pool accounting, DATUM/SV2 template separation, P2Poolv2 and Braidpool sharechain designs without assuming any is production-ready for Qaspa. Collect independent, timestamped kHeavyHash ASIC/rental/pool observations; map academic attack models to the exact Qaspa DAA, GHOSTDAG parameters and DAG reward paths. Replace the Poisson block-count baseline with a Qaspa-native blue/red/mergeset/maturity reward-variance simulation. Do not reuse Bitcoin percentages or thresholds.
2. **RQ-19 — move from source audit to qualifying evidence.** The current source audit is recorded. Next reconcile the P0-03 immutable identity contract with genesis, P2P/RPC/address/signing and seed configuration; then require Qaspa↔Kaspa Mainnet/Testnet negative handshake tests and prepare multi-operator Testnet bootstrap, peer/ASN diversity and propagation measurements. Do not treat inherited Kaspa defaults or protocol-version mismatch as network isolation.
3. **After Public Testnet exists — replace assumptions with observations.** Build time series for hashrate, pool attribution, hardware, rentals, propagation, peer/ASN diversity, stale blocks and reorgs. Preserve raw observations and missing coverage.
4. **Before Mainnet — prepare decision evidence, not a preferred solution.** Compare options against D07/D17/D18/G9, state what each option does not solve, and present remaining unknowns for the owner.

Not in this research pass: a new PoW/GPU algorithm, slow-start, whitelist/identity-gated mining, a pool/sharechain implementation, exchange listings, price targets, or Stage A privacy work. These remain outside the accepted Stage B scope unless a separate owner decision changes it.

## Historical RQ-01 experiment archive — keep, but do not use old status as current status

These reports preserve original methods, results and failed runs. They are not deleted because their provenance is useful. Their old queued/failed/not-run statements are historical and have been superseded by the current decision evidence and storage/transport report.

| Historical report | How to use it now |
|---|---|
| [Native E2E results](UTXO_COMMITMENT_NATIVE_E2E_RESULTS_2026-12-07.md) | Original DAG/receiver/Rust evidence; its first P2P failure and pending retest are superseded by the later successful transport run. |
| [ARM64/IBD progress](UTXO_COMMITMENT_ARCH_IBD_PROGRESS_2026-12-07.md) | Original cross-architecture and failed-IBD diagnostic; final IBD status is in Storage/Transport Results. |
| [Native results / IBD epoch](UTXO_COMMITMENT_NATIVE_RESULTS_IBD_EPOCH_2026-12-07.md) | Earlier baseline; later native RocksDB, cross-architecture and real P2P evidence supersede its pending states. |
| [Native snapshot comparison](UTXO_COMMITMENT_NATIVE_SNAPSHOT_2026-12-07.md) | Earlier C++/synthetic snapshot work; useful methodology, not the final Rust/RocksDB decision. |
| [Three-way synthetic spikes](UTXO_COMMITMENT_THREE_WAY_SPIKES_2026-12-07.md) | Early in-memory Python/SQLite experiment; use matched Rust and RocksDB results for current performance discussion. |
| [Parallel/native comparison](UTXO_COMMITMENT_PARALLEL_AND_NATIVE_COMPARISON_2026-12-07.md) | Earlier in-memory native comparison; later ARM64 and durable storage results supersede its performance conclusion. |
| [MuHash recovery baseline](UTXO_COMMITMENT_MUHASH_RECOVERY_2026-12-07.md) | SQLite/process-exit model; use native RocksDB results for current storage evidence. |
| [DAG/trie decision study](UTXO_COMMITMENT_DAG_TRIE_DECISION_2026-12-07.md) | Original architecture matrix and toy studies; use the latest decision evidence for current trade-offs. |
| [Native DAG trace harness](UTXO_COMMITMENT_NATIVE_DAG_TRACE_2026-12-07.md) | Base accepted-diff harness; cross-branch DAA reacceptance is added in the final decision-evidence artifact. |
| [Security research](UTXO_COMMITMENT_SECURITY_RESEARCH_2026-12-07.md) | Initial threat study; use the later primary-source assurance audit and decision evidence for current security wording. |
| [Retention/checkpoint models](UTXO_COMMITMENT_RETENTION_CHECKPOINTS_2026-12-07.md) | Still useful as a model only; no production retention/GC policy has been selected. |
| [Streaming IBD model](UTXO_COMMITMENT_STREAMING_IBD_2026-12-07.md) | Still useful as a verifier model only; not candidate production wire or network IBD. |
| [Receiver integrity study](UTXO_COMMITMENT_RECEIVER_INTEGRITY_2026-12-07.md) | Source audit and native receiver controls; not an independent cryptographic audit. |

## Rules for agents and future research

- The normative product/decision/qualification docs outrank every research report.
- Every new report must state source revision/date, question, evidence type, result, limits, owner, decision deadline and what would change the decision.
- Label source-code facts, operator-reported data, peer-reviewed studies, toy models, native tests, CI artifacts and independent reviews separately.
- A green test for an experiment is not a production implementation or a full-L1 PQ proof.
- Do not create new D-items, packages, protocol bytes or CI gates merely because a research question exists.
- Keep upstream provenance as plain read-only links/SHAs; per AGENTS.md, do not publish Qaspa issues/PRs/comments upstream.

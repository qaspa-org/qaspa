# Qaspa critical research synthesis — 8 December 2026

**Snapshot:** implementation status rechecked 9 December 2026 at Qaspa master `f294ded87468b69edb025a2bca72f7e541f284b6`. Earlier source audits remain pinned to their cited revisions; Mining #34, Wallet #37 and Services #35 have since merged, including the IBD input/store-integrity remediation. The implementation status below supersedes earlier open-PR and unpatched-source observations.
**Purpose:** decision-grade integration of existing RQ-01–RQ-19 evidence and the latest source audits. Non-normative. No new D-item, consensus rule, MVP feature, implementation package or CI gate is created.

## Executive position

The project has enough broad research coverage. The remaining risk is not a shortage of surveys; it is a small set of unresolved, high-impact assumptions that need concrete attack games, source-level verification, independent review and measurements.

**Implementation handoff boundary (9 Dec):** the new [Stage B End-to-End Integration, System Integrity and Recovery Goal](../execution/NETWORK_RECOVERY_RELEASE_GOAL.md) now defines the downstream Wallet/Services integration and G7–G9 recovery/release qualification. It does not transfer ownership of P0-03/G1 public Genesis/Chain ID/bootstrap to Services; that remains Core/Network-owned. This research package supplies evidence and open questions, not a second implementation plan or a new protocol decision.

**Merged Stage B evidence (9 Dec):** Mining #34, Wallet #37 and Services #35 are merged. Their final source receipts are listed in §2. The fresh combined master H3/H4/H5 runs are a separate qualification record; a historical sibling-branch receipt is not a PASS for a later integrated tree. Wallet recovery continues in #58 and Services/release recovery in #55.

**LtHash candidate update:** the DagKnight fork's `dk-lthash-shadow` branch implements an unaudited devnet-only shadow (1024×16, 512-bit Blake2b seed split across two ChaCha20 streams), never used for validation. It reports strong single-machine CPU results but 5.33× serialized state size (+1,664 bytes per retained block), and leaves major cryptographic questions open: Wagner 200-vs-255-bit discrepancy, custom expansion review, SIS/BKZ, quantum k-tree and 32-byte digest width. Under ideal generic models, the 512-bit element seed would imply ~2^170.7 BHT collision queries and ~2^225.35 multi-target Grover second-preimage queries under the conditional nominal-supply target-count substitution described below; the 256-bit final digest is a separate whole-state game. The specific ePrint 2026/2083 support comparison remains conditional on a proved cumulative live-supply bound and its applicability to the snapshot verifier's acceptance domain; neither premise is established by this dossier. Treat it as a research candidate, not a production replacement; see RQ Deep Review §2.12a and the [D19/ML-DSA assurance check](CRYPTO_ASSURANCE_CHECKS_2026-12-09.md).

**New quantum-PoW papers:** Park's 2025/2026 “Big Step” paper and the 2026 Suh/Park follow-up claim a non-unitary one-step nonce-search approach and search-space expansion. They are published journal/conference papers whose claims are not yet reconciled with PRX's hardware/resource model; the non-unitary operation's physical realization, postselection success probability, and full expected resources need independent reproduction. Bitcoin extra-nonce/timestamp search does not transfer directly to Qaspa's template-dependent kHeavyHash matrix. See RQ Deep Review §2.11a.

**PoW quantum update:** the 2026 PRX Grover-mining assessment is specific to Bitcoin SHA-256. Exact upstream kHeavyHash source shows its matrix is fixed per pre-PoW template and reusable across nonce search; the reversible oracle therefore need not regenerate the matrix per Grover iteration, but its forward hash evaluation still contains two Keccak permutations and a fixed-matrix integer transform; target comparison and inverse/uncomputation add further work. No kHeavyHash circuit resource estimate or Qaspa GHOSTDAG economic simulation is established in this dossier. Keep kHeavyHash for MVP; treat this as a measurable Mainnet research item, not a reason to replace PoW. See RQ Deep Review §2.11. The consensus PoW state searches a `u64` nonce for one fixed timestamp/template, so its direct domain is only 2^64; additional search space requires protocol-valid timestamp or template changes. A generic 2^128 Grover estimate is not justified until that expanded domain and solution count are specified.

**Do not change the current MVP architecture in this pass.** Keep the Stage B ML-DSA-44 payment candidate and the current MuHash implementation baseline provisionally. Do not claim full-L1 PQ. The evaluated LtHash16 two-state collision attack requires at least 550^8 (~2^72.83) elements across both colliding sets; a nominal-schedule substitution would give <2^62.30 combined nonzero UTXOs only after a cumulative issuance/DAA bound and its applicability to the snapshot-opening domain are proved. Those premises remain open, so the 10.53-bit arithmetic margin does not yet establish infeasibility for every verifier-admissible opening. See the [D19/ML-DSA assurance check](CRYPTO_ASSURANCE_CHECKS_2026-12-09.md). The most important new result is that the MuHash D19 question is more specific than “Shor breaks discrete log”: the fixed-header multi-target second-preimage path through the 256-bit per-UTXO element hash is one concrete concern, while a potentially lower-cost chosen-record collision game must be analyzed under valid transaction-output and selected-chain constraints. The 2026 modular equal-subset-sum result gives an algorithm for the abstract post-Shor balance problem, not a demonstrated fixed-header opening. No reduction from that abstract result to a valid fixed accepted Qaspa state is established; see §4.3 of the [D19 report](UTXO_MUHASH_POSTQUANTUM_OPENING_RESEARCH_2026-12-08.md).

## 1. Critical workstream status

| Workstream | Current evidence | Confidence / residual | Next decision-grade evidence |
|---|---|---|---|
| **D19 / RQ-01: UTXO commitment and state opening** | Exact MuHash encoding, header binding and historical import audit; original storage/input invariant remediated by merged #34. [RQ-01 report](UTXO_MUHASH_POSTQUANTUM_OPENING_RESEARCH_2026-12-08.md) records source and retained tests. | **Highest impact, medium-low crypto confidence.** Ideal second-preimage/collision query models are conditional, with coherent-lookup, valid-state, group and D07 supply assumptions. No accepted alternate snapshot or practical exploit is demonstrated. Import guards do not prove PQ security. | Independent cryptographic assessment; normative D07 supply/minimum-output rules; physical resource accounting; compare alternatives under the same state-authentication claim. |
| **RQ-02/03/08/14: ML-DSA and payment authorization** | Qaspa uses RustCrypto `ml-dsa 0.1.2`, exact lock checksum, explicit context, full payment message and fresh fallible signing randomness. Three known upstream advisories (variable-time signing division, repeated hint-index malleability and `use_hint` zero-edge off-by-two) are patched by pre-0.1.0 release candidates and therefore precede the locked 0.1.2; the upstream crate still says it has never been independently audited. | **Algorithm choice 7/10; exact implementation assurance 4/10.** Ordinary payment signer is Linux x86_64-only; OS RNG is not a FIPS-approved-RBG claim. | Independent implementation/side-channel review; FIPS 204 errata mapping; rejection-loop and latency review; ACVP/KAT/Wycheproof; invalid-signature DoS and supported-platform qualification. |
| **D08–D10/RQ-06/13/15/16/17: wallet durability and recovery** | Wallet #37 is merged at `8956a469`; final source `bf43457d` has retained H4 run `48307677962` PASS. Backup temp ownership, watch identity, explicit NotAccepted precedence, public acceptance bypass and workflow coverage findings were addressed. | **Bounded Stage B delivery, not complete release qualification.** The 64-key batch / 1,024-key inventory remains. Historical `edc3abde` open threads are resolved implementation history. Broader recovery acceptance remains in #58; public lifetime/backup and supported-platform promises remain bounded. | Complete owner-approved recovery scope in #58 and exact integrated H3/H4/H5 qualification; publish the inventory lifetime policy. |
| **D06/D18/RQ-07/10: consensus resources and history** | Candidate PQ payment v1 defines bounded 1–6 inputs / 1–2 outputs and a 3,739-byte witness. Existing VM samples are component timings, not sustained 10-BPS node qualification. | **Medium-low.** Resource estimates do not yet establish a public minimum-hardware profile or full-history sync guarantee. | Same-node p50/p95/p99 and throughput; invalid-signature CPU/memory DoS; bandwidth/disk/write amplification; 10-BPS sustained load; full IBD/history/pruning and recovery tests. |
| **D07/D17/D18/RQ-18: PoW, mining, pools and security budget** | Source audit confirms blue rewards are attributed to their source payout scripts; red rewards aggregate to the merging block's miner script; red blocks outside the DAA window contribute fees only; coinbase maturity in the current 10-BPS profile is 1,000 DAA-score units. | **High architectural clarity, low economic confidence.** No Qaspa-native long-run DAG reward / pool / rental-hash simulation or hardware ownership census. | Qaspa-native blue/red/mergeset/reorg/maturity simulator; hashprice and ASIC/rental evidence with timestamps; cost per accepted blue block; pool template/share/payout custody comparison; security-budget sensitivity. |
| **D02/D13/D17/RQ-19: network identity and resilience** | Public Mainnet/Testnet profiles retain inherited genesis/seeds and `pq_chain_id: None`. For the controlled PQ devnet, `Params::network_name` binds Chain ID + genesis into the existing Version network string and the handshake rejects a mismatch; merged #34 also binds node/bridge identity. | **Public P0-03/G1 remains open.** The existing devnet contract is source-backed, but it does not qualify dedicated public genesis/bootstrap, independent peers or operator diversity. Self-asserted identity is not peer authentication. | Qualify the approved public profile and cross-network rejection, dedicated seeds and multi-operator routing/propagation evidence; retain one identity authority. |
| **RQ-02/05/11/12/14: long-term migration and optional PQ mechanisms** | Kaspa P2MR/P2SH proposals reduce classical public-key exposure while outputs are unspent; neither supplies PQ spend authorization. Falcon verifier PR #761 is stale/incomplete and FN-DSA/FIPS 206 is not final. | **Low maturity for these optional directions.** | Keep Stage A/legacy migration research separate. Only revisit if a concrete legacy-fund or product use case exists and a reviewed PQ leaf/activation plan is available. |

## 2. Current Qaspa source and PR reality

The source/status recheck is pinned to master `f294ded87468b69edb025a2bca72f7e541f284b6` on 9 December. Research #48 and CI #49 are already merged; the source tree now also contains the three Stage B deliveries below.

| Delivery | Final PR source | Merge into master | Retained relevant receipt |
|---|---|---|---|
| [Mining #34](https://github.com/qaspa-org/qaspa/pull/34) | `97a38771` | `d0412f4e` | [H3 48224576042](https://github.com/qaspa-org/qaspa/actions/runs/48224576042), PASS; controlled genuine funded reward path, not public ASIC qualification |
| [Wallet #37](https://github.com/qaspa-org/qaspa/pull/37) | `bf43457d` | `8956a469` | [H4 48307677962](https://github.com/qaspa-org/qaspa/actions/runs/48307677962), PASS; source-bound Mining H3 join |
| [Services #35](https://github.com/qaspa-org/qaspa/pull/35) | `d41d5f26` | `3504f693` | [H5 48313247332](https://github.com/qaspa-org/qaspa/actions/runs/48313247332), PASS; H3/H4 join and 7/7 Chromium checks |

These retained passes do not mean every workflow on each branch was green: the Wallet and Services package-trial aggregates included a cancelled macOS TLS job. Cancelled, skipped and queued checks are not PASS.

Master `f294ded8` aligns the H3/H4/H5 triggers. Its combined qualification has terminal [H3 48314187874](https://github.com/qaspa-org/qaspa/actions/runs/48314187874) **PASS**, [H4 48314188004](https://github.com/qaspa-org/qaspa/actions/runs/48314188004) **FAIL** and [H5 48314188071](https://github.com/qaspa-org/qaspa/actions/runs/48314188071) **FAIL**. H4 completed the reward/restore/spend steps, then its final provenance guard compared combined master `f294ded8` with the closed Mining PR's head `97a38771` and rejected the mismatch. `wallet/e2e/h4.sh` still queries PR #34 unconditionally at that final check; this is a combined-mode test-harness defect, not evidence of an observed payment failure. H5's standalone rehearsal passed, but its required producer join correctly failed because H4 did not publish a qualified receipt. The exact [H4 failure log](https://github.com/qaspa-org/qaspa/actions/runs/48314188004/job/148339241780) and [H5 join log](https://github.com/qaspa-org/qaspa/actions/runs/48314188071/job/148339228440) are the evidence. [Tests 48314187882](https://github.com/qaspa-org/qaspa/actions/runs/48314187882) is a separate build/test record. Combined H3/H4/H5 is **not qualified** until the owning implementation follow-up fixes the provenance check and retains new source-bound H4/H5 passes; earlier sibling receipts do not close it.

The original IBD input/store-invariant finding from source `90cc0967` is remediated in merged #34 by duplicate rejection and persisted-store MuHash verification. Retained tests are documented in [Mining receipt §§43–44](../execution/MINING_NETWORK_RECEIPT.md) and [D19 §2.2](UTXO_MUHASH_POSTQUANTUM_OPENING_RESEARCH_2026-12-08.md). This does not close independent D19 cryptographic assurance or the full recovery/release program.

[Wallet #58](https://github.com/qaspa-org/qaspa/pull/58) and [Services #55](https://github.com/qaspa-org/qaspa/pull/55) own the remaining recovery work. [Documentation #59](https://github.com/qaspa-org/qaspa/pull/59) reconciles STATUS/ledger/execution records. This research PR edits only the eight research documents and does not absorb those workstreams.

## 3. Original Kaspa trajectory — maturity, not headlines

The latest inspected official upstream state still does not show an adopted PQ transaction-signature migration or an adopted UTXO commitment replacement.

- KIPs PR #50 (epoch-bound LtHash, count binding and DAG-derived entropy) remains **open / Proposed**. Its assumptions around entropy bias, remapping and same-cardinality collision resistance remain unproven.
- KIPs PR #37 (P2MR) and PR #48 (P2SH/P2PKH convention) remain unmerged. P2MR and P2SH are key-exposure reduction while unspent, not PQ authorization.
- The external KOC1/KOC2 OTS-covenant prototype remains experimental. KOC1 issue #4 remained open at the cited source check: one-time key consumption assurance is unresolved in KOC1 and differs from KOC2. PR #3 addresses multi-target salt only, not one-time-key consumption. This is not an official Kaspa node feature or a human-audited mainnet vulnerability; see [RQ Deep Review §3](PQ_DEEP_REVIEW_KASPA_TRAJECTORY_2026-12-08.md).
- Rusty Kaspa PR #1192 is a Draft for **classical Schnorr** SDK input verification, not PQ.
- Rusty Kaspa PR #761 is an old Draft Falcon-512 verifier with TODO/disabled integration paths and WASM dependency issues; FN-DSA/FIPS 206 remains under development.
- KIP-16 remains an active ZK precompile framework, but legacy RISC Zero STARK verifier tag 0x21 is deprecated/unsound for new deployments and retained for consensus compatibility only.
- Rusty Kaspa PR #1186 (“Versioned UMC tree storage, tree voting, and pruning”) is based on the separate `dagknight` branch and concerns **DAGKnight conflict-zone voting state** (block-hash leaves and signed-work scores). It is not a UTXO set commitment or a PQ accumulator proposal. Do not conflate the acronym UMC in that PR with MuHash/LtHash UTXO state.

The useful lesson is to assess the specific layer and maturity of each proposal, not to copy an upstream experiment.

## 4. Priority order and parallel execution

One integration owner, parallel evidence gathering, one consolidated decision record:

### P0 — close security-claim uncertainty

1. **D19 fixed-header opening:** complete the new MuHash multi-target analysis; independently review the actual IBD import trust boundary; derive the final maximum target count from D07; decide what public state-security claim is defensible.
2. **ML-DSA assurance:** commission independent review of the exact locked implementation and Qaspa signing path; no second algorithm is added merely to hedge uncertainty.
3. **Wallet recovery:** retain the merged source fixes and H4 evidence, then complete the remaining recovery acceptance in #58 before broader public-wallet promises.
4. **Network identity:** qualify the approved public chain/genesis/bootstrap contract and cross-network rejection; the controlled devnet contract is already present.

### P1 — quantify operational safety

5. Run sustained 10-BPS resource, invalid-signature DoS, IBD, disk and history-completeness qualification on declared minimum hardware.
6. Build a Qaspa-native GHOSTDAG/DAA reward and mining/pool simulation. Do not import Bitcoin selfish-mining thresholds as Qaspa results.
7. Measure bootstrap diversity, peer-source provenance, propagation tails, partition recovery and seed-operator failure.

### P2 — keep optional/future scope bounded

8. Revisit P2MR/P2SH only for a concrete legacy-fund migration or script-tree need.
9. Keep receiver unlinkability, OTS/KOC and alternative proof systems out of Stage B unless new evidence or a product requirement changes their priority.
10. Monitor Kaspa's KIPs and releases, but only promote a proposal to an architecture input after accepted specification, merged code, release/deployment evidence and independent review are separately recorded.

## 5. Explicit non-decisions

- No UTXO accumulator replacement selected.
- No claim that Shor alone trivially forges MuHash.
- No claim that MuHash is post-quantum secure at 128 bits without independent review of the multi-target record-hash game.
- No second signature family added to Stage B.
- No P2MR/P2SH, Falcon, KOC or receiver-unlinkability implementation added to the MVP.
- No change to kHeavyHash, emission, difficulty, pool model or launch distribution.
- No new D-item, CI gate or mandatory package created by this research synthesis.

## 6. Primary evidence index

- [RQ-01 MuHash fixed-header / post-quantum opening analysis](UTXO_MUHASH_POSTQUANTUM_OPENING_RESEARCH_2026-12-08.md)
- [RQ Deep Review — Kaspa PQ trajectory and unresolved Qaspa choices](PQ_DEEP_REVIEW_KASPA_TRAJECTORY_2026-12-08.md)
- [Wallet recovery and crypto security](PQ_WALLET_RECOVERY_CRYPTO_SECURITY_2026-12-07.md)
- [Mining decentralization and pools](MINING_DECENTRALIZATION_AND_POOLS_2026-12-08.md)
- [Network bootstrap and routing resilience](NETWORK_BOOTSTRAP_AND_ROUTING_RESILIENCE_2026-12-08.md)
- [Consensus resource and upgrade research](PQ_CONSENSUS_RESOURCE_UPGRADE_RESEARCH_2026-12-07.md)
- [Primary-source assurance audit](PQ_CRITICAL_ASSURANCE_SOURCE_AUDIT_2026-12-07.md)
- [Uncertainty and assurance regression](PQ_UNCERTAINTY_ASSURANCE_REGRESSION_2026-12-07.md)

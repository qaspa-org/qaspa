# Qaspa critical research synthesis — 8 December 2026

**Snapshot:** Qaspa master `8b8133efa56d998b0e3ad20af5dc639f5e4b9865` (the intervening PR #45 change narrows a CI build scope; the reviewed consensus/P2P code blobs are unchanged).  
**Purpose:** decision-grade integration of existing RQ-01–RQ-19 evidence and the latest source audits. Non-normative. No new D-item, consensus rule, MVP feature, implementation package or CI gate is created.

## Executive position

The project has enough broad research coverage. The remaining risk is not a shortage of surveys; it is a small set of unresolved, high-impact assumptions that need concrete attack games, source-level verification, independent review and measurements.

**LtHash candidate update:** the DagKnight fork's `dk-lthash-shadow` branch implements an unaudited devnet-only shadow (1024×16, 512-bit Blake2b seed split across two ChaCha20 streams), never used for validation. It reports strong single-machine CPU results but 5.33× serialized state size (+1,664 bytes per retained block), and leaves major cryptographic questions open: Wagner 200-vs-255-bit discrepancy, custom expansion review, SIS/BKZ, quantum k-tree and 32-byte digest width. Under ideal generic models, the 512-bit element seed would imply ~2^170.7 BHT collision queries and ~2^225.35 multi-target Grover second-preimage queries at the current maximum UTXO target count; the 256-bit final digest is a separate whole-state game. The specific ePrint 2026/2083 support-bound attack appears infeasible under the current source-derived Kaspa/Qaspa issuance bound, but that does not settle the other questions. Treat it as a research candidate, not a production replacement; see RQ Deep Review §2.12a.

**New quantum-PoW papers:** Park's 2025/2026 “Big Step” paper and the 2026 Suh/Park follow-up claim a non-unitary one-step nonce-search approach and search-space expansion. They are peer-reviewed but not yet reconciled with PRX's hardware/resource model; the non-unitary operation's physical realization, postselection success probability, and full expected resources need independent reproduction. Bitcoin extra-nonce/timestamp search does not transfer directly to Qaspa's template-dependent kHeavyHash matrix. See RQ Deep Review §2.11a.

**PoW quantum update:** the 2026 PRX Grover-mining assessment is specific to Bitcoin SHA-256. Exact upstream kHeavyHash source shows its matrix is fixed per pre-PoW template and reusable across nonce search; the reversible oracle therefore need not regenerate the matrix per Grover iteration, but still requires two Keccak permutations, a fixed-matrix integer transform, target comparison and uncomputation. No kHeavyHash circuit resource estimate or Qaspa GHOSTDAG economic simulation exists. Keep kHeavyHash for MVP; treat this as a measurable Mainnet research item, not a reason to replace PoW. See RQ Deep Review §2.11. The consensus PoW state searches a `u64` nonce for one fixed timestamp/template, so its direct domain is only 2^64; additional search space requires protocol-valid timestamp or template changes. A generic 2^128 Grover estimate is not justified until that expanded domain and solution count are specified.

**Do not change the current MVP architecture in this pass.** Keep the Stage B ML-DSA-44 payment candidate and the current MuHash implementation baseline provisionally. Do not claim full-L1 PQ. The evaluated LtHash16 two-state collision attack requires at least 550^8 (~2^72.83) elements across both colliding sets; the current Qaspa issuance schedule bounds two valid UTXO sets to <2^62.30 combined, conditional on D07 and the one-sompi minimum. This is a meaningful parameter-specific feasibility margin, not a general proof for other LtHash parameterizations. The most important new result is that the MuHash D19 question is more specific than “Shor breaks discrete log”: the fixed-header multi-target second-preimage path through the 256-bit per-UTXO element hash is one concrete concern, while a potentially lower-cost chosen-record collision game must be analyzed under valid transaction-output and selected-chain constraints. The 2026 modular equal-subset-sum result gives an algorithm for the abstract post-Shor balance problem, not a demonstrated fixed-header opening. A Qaspa reduction still needs 3,072 valid record pairs, a coherent selected-chain/alternate-record embedding, and a sign/side assignment that respects actual victim-owned outputs; see §4.3 of the [D19 report](UTXO_MUHASH_POSTQUANTUM_OPENING_RESEARCH_2026-12-08.md).

## 1. Critical workstream status

| Workstream | Current evidence | Confidence / residual | Next decision-grade evidence |
|---|---|---|---|
| **D19 / RQ-01: UTXO commitment and state opening** | Exact MuHash source, header binding, pruning-point IBD import and source-level snapshot validation path inspected. New fixed-header multi-target second-preimage model and post-Shor modular subset-sum comparison documented in [RQ-01 report](UTXO_MUHASH_POSTQUANTUM_OPENING_RESEARCH_2026-12-08.md). | **Highest impact, medium-low confidence.** No exploit reproduced; no independent crypto review. The current 256-bit per-record MuHash seed creates a generic fixed-header multi-target second-preimage path (about 2^97.35 idealized queries if every issued sompi could be an eligible target; fewer eligible records increase the query estimate), while a chosen-record collision game may have a lower generic 2^85.3 collision-query scale (with a ~2^85-entry classical table that must be coherently addressable via QRAM; this is not 2^85 qubits, and without coherent lookup the query bound does not translate to the same wall-clock cost) if valid transaction-output constraints can be satisfied. The 2026 modular equal-subset-sum algorithm still lacks a fixed-state record-pair reduction (D19 §4.3), and its group mapping remains conditional on independent certification of the U3072 safe-prime modulus. Source audit also found no duplicate-outpoint guard at the IBD chunk-write boundary: duplicate keys can overwrite in RocksDB while each occurrence contributes to the imported MuHash, so exact root-matching input could diverge from the materialized DB; no exploit has been reproduced. Neither is an end-to-end Qaspa attack yet. The hash-queue proposal's 384-bit record/link hashes may avoid the per-record 256-bit ceiling, but its 256-bit outer root, chosen-state collision game and unproven history/journal invariants remain. The current Mainnet 1→10-BPS historical emission schedule sum (~28.3762B KAS) is a source-derived candidate bound, not a finalized D07 global-supply decision; the actual live UTXO count must be measured separately. | Independent cryptographer review; final D07 maximum supply/min-output bound; physical quantum resource estimate; adversarial IBD/import tests; same-game comparison with hash queue/SMT; separate quantum collision analysis of `BlockHash` plus the timestamp/nonce-zeroed pre-PoW hash. |
| **RQ-02/03/08/14: ML-DSA and payment authorization** | Qaspa uses RustCrypto `ml-dsa 0.1.2`, exact lock checksum, explicit context, full payment message and fresh fallible signing randomness. Three known upstream advisories (variable-time signing division, repeated hint-index malleability and `use_hint` zero-edge off-by-two) are patched by pre-0.1.0 release candidates and therefore precede the locked 0.1.2; the upstream crate still says it has never been independently audited. | **Algorithm choice 7/10; exact implementation assurance 4/10.** Ordinary payment signer is Linux x86_64-only; OS RNG is not a FIPS-approved-RBG claim. | Independent implementation/side-channel review; FIPS 204 errata mapping; rejection-loop and latency review; ACVP/KAT/Wycheproof; invalid-signature DoS and supported-platform qualification. |
| **D08–D10/RQ-06/13/15/16/17: wallet durability and recovery** | Wallet #37 has a bounded 64-key batch / 1,024-key inventory. Current source review found backup temp-file ownership cleanup, watch-connection identity and CI path-coverage gaps. Selected-chain acceptance reconciliation has been strengthened in the current candidate. | **High impact, incomplete.** Wallet #37 is still open and is not a release-qualified wallet. At the 8 Dec 22:24 UTC review snapshot, its exact head `edc3abde` had 10 inline review threads: 1 resolved/outdated and 9 unresolved. The unresolved set includes the stale-positive UTXO-vs-`NotAccepted` reorg race, watch-RPC chain/genesis identity, backup temp-file ownership/symlink safety, the public `mark_accepted` evidence bypass, wallet workflow path coverage, and H4/H3 artifact-gating/source-binding issues. The earlier spent-input-only false acceptance was fixed and a selected-chain anchor/accepting-block proof plus a real two-node conflicting-spend scenario were added; that does not close the distinct stale-positive race. The exact-head H3/H4 receipts described in historical Mining evidence are not evidence that the current Wallet head or a later integrated tree is release-qualified. | Fix and independently review temp cleanup ownership; verify watch RPC chain/genesis identity; include all storage files in Stage B workflow paths; finish H4 backup/restore, rollback, reorg, crash and stale-backup tests; publish a truthful inventory lifetime policy. |
| **D06/D18/RQ-07/10: consensus resources and history** | Candidate PQ payment v1 defines bounded 1–6 inputs / 1–2 outputs and a 3,739-byte witness. Existing VM samples are component timings, not sustained 10-BPS node qualification. | **Medium-low.** Resource estimates do not yet establish a public minimum-hardware profile or full-history sync guarantee. | Same-node p50/p95/p99 and throughput; invalid-signature CPU/memory DoS; bandwidth/disk/write amplification; 10-BPS sustained load; full IBD/history/pruning and recovery tests. |
| **D07/D17/D18/RQ-18: PoW, mining, pools and security budget** | Source audit confirms blue rewards are attributed to their source payout scripts; red rewards aggregate to the merging block's miner script; red blocks outside the DAA window contribute fees only; coinbase maturity in the current 10-BPS profile is 1,000 DAA-score units. | **High architectural clarity, low economic confidence.** No Qaspa-native long-run DAG reward / pool / rental-hash simulation or hardware ownership census. | Qaspa-native blue/red/mergeset/reorg/maturity simulator; hashprice and ASIC/rental evidence with timestamps; cost per accepted blue block; pool template/share/payout custody comparison; security-budget sensitivity. |
| **D02/D13/D17/RQ-19: network identity and resilience** | Public Mainnet/Testnet profiles in the inspected master still inherit Kaspa genesis/seeder configuration and have `pq_chain_id: None`; the Version message has no separate Chain ID/genesis fields. A 9 Dec re-check of the live Mining #34 head `333d204f` confirms the controlled PQ devnet still binds Chain ID and genesis into the existing Version network string and rejects mismatches. That is a valid devnet boundary, not public G1 qualification. | **High-confidence code/configuration gap; no live topology evidence.** A minimal candidate contract is documented: one canonical Chain ID + genesis identity in P2P/RPC/bridge/Wallet, fail closed on absent/mismatch, dedicated Qaspa seeds; this is not yet an approved wire format. The version message remains self-asserted, not peer authentication. This is an identity/bootstrap issue, not a cryptographic primitive failure. | Define exact immutable chain/genesis identity handshake; verify node, bridge, RPC, wallet and peer paths; multi-operator seed/ASN/region evidence; partition/eclipse/reconnect tests; capture real DNS and propagation measurements before public launch. |
| **RQ-02/05/11/12/14: long-term migration and optional PQ mechanisms** | Kaspa P2MR/P2SH proposals reduce classical public-key exposure while outputs are unspent; neither supplies PQ spend authorization. Falcon verifier PR #761 is stale/incomplete and FN-DSA/FIPS 206 is not final. | **Low maturity for these optional directions.** | Keep Stage A/legacy migration research separate. Only revisit if a concrete legacy-fund or product use case exists and a reviewed PQ leaf/activation plan is available. |

## 2. Current Qaspa source and PR reality

- Qaspa master is `bc8f0e04983adb68fb9f4f6d0d1bff3ff7835f75`; since the audited source snapshot `90cc0967`, only execution-plan documentation changed, and the audited consensus/crypto source blobs are unchanged.
- Research PR #48 has been squash-merged into master at that SHA. It remains documentation-only.
- Historical Mining #34 snapshot (8 Dec 2026): head `8fb8d6eaf84d0905c2a13ad69150ed9bd86000f1`, with exact-head Baseline run `48171042107` in progress at that check. The earlier successful funded H3/H4 receipts from `a73bdaa2` remain historical and must not be promoted to later heads. Earlier source findings about synthetic reward-ledger fixtures versus production coinbase behavior remain historical code-review evidence.
- **Live 9 Dec Mining #34 check:** head `c684eb805794394c4a4af91c68035153f49fa714`, base master `bc8f0e04`; Baseline run `48188601689` is still in progress, Tests / PQ core qualification / ML-DSA E2E / upstream trial are queued or in progress. No exact-head H3 receipt is yet confirmed, so the 8 Dec H3 artifact is not current qualification.
- **Live 9 Dec Services #35 check:** open Draft at `24667815a2b45aa4b77b3f7dd218cab0e0bb1c7f`; not merged or release-qualified.
- **Live 9 Dec Wallet #37 check:** open at `1dac4b39faf8fe1ec2cba81d34398b79d4d1646d`, 15 unresolved inline review threads. Stage B run `48188448510` failed before build/rehearsal/H4: 235 wallet tests passed, one failed because `timed_out_watch_connect_is_cancelled_and_temporary_client_cleanup_is_awaited` panicked at `payments.rs:75` with “no reactor running” (the test calls `futures::executor::block_on` around a runtime-backed sleep). This appears to be a test-runtime mismatch, not yet a proven production-path failure; it still must be fixed before a green exact-head qualification. No H4 PASS is established. The earlier 8 Dec snapshot `edc3abde` is historical, not the current head.
- CI PR #49 is open at `4e5950d54f8b96fba158bd9bc2b76c6625087ea2`; it changes CI scheduling/test execution, not protocol security.

The active implementation candidates are not interchangeable with merged/qualified product behavior. Keep source SHAs and test receipts tied to the exact branch head.

## 3. Original Kaspa trajectory — maturity, not headlines

The latest inspected official upstream state still does not show an adopted PQ transaction-signature migration or an adopted UTXO commitment replacement.

- KIPs PR #50 (epoch-bound LtHash, count binding and DAG-derived entropy) remains **open / Proposed**. Its assumptions around entropy bias, remapping and same-cardinality collision resistance remain unproven.
- KIPs PR #37 (P2MR) and PR #48 (P2SH/P2PKH convention) remain unmerged. P2MR and P2SH are key-exposure reduction while unspent, not PQ authorization.
- The external KOC1/KOC2 OTS-covenant prototype remains experimental. KOC1 issue #4 is still open: current master and open salt-hardening PR #3 retain the terminal-guard `previous == guard` path, while KOC2 rejects it. PR #3 addresses multi-target salt only, not one-time-key consumption. This is not an official Kaspa node feature or a human-audited mainnet vulnerability; see [RQ Deep Review §3](PQ_DEEP_REVIEW_KASPA_TRAJECTORY_2026-12-08.md).
- Rusty Kaspa PR #1192 is a Draft for **classical Schnorr** SDK input verification, not PQ.
- Rusty Kaspa PR #761 is an old Draft Falcon-512 verifier with TODO/disabled integration paths and WASM dependency issues; FN-DSA/FIPS 206 remains under development.
- Rusty Kaspa PR #1186 is a separate DAGKnight branch proposal for a versioned conflict-zone voting tree (block-hash leaves and signed-work scores). It is not a UTXO commitment, LtHash/MuHash replacement or PQ proposal; do not conflate its UMC acronym with UTXO multiset commitment.
- KIP-16 remains an active ZK precompile framework, but legacy RISC Zero STARK verifier tag 0x21 is deprecated/unsound for new deployments and retained for consensus compatibility only.
- Rusty Kaspa PR #1186 (“Versioned UMC tree storage, tree voting, and pruning”) is based on the separate `dagknight` branch and concerns **DAGKnight conflict-zone voting state** (block-hash leaves and signed-work scores). It is not a UTXO set commitment or a PQ accumulator proposal. Do not conflate the acronym UMC in that PR with MuHash/LtHash UTXO state.

The useful lesson is to assess the specific layer and maturity of each proposal, not to copy an upstream experiment.

## 4. Priority order and parallel execution

One integration owner, parallel evidence gathering, one consolidated decision record:

### P0 — close security-claim uncertainty

1. **D19 fixed-header opening:** complete the new MuHash multi-target analysis; independently review the actual IBD import trust boundary; derive the final maximum target count from D07; decide what public state-security claim is defensible.
2. **ML-DSA assurance:** commission independent review of the exact locked implementation and Qaspa signing path; no second algorithm is added merely to hedge uncertainty.
3. **Wallet recovery:** close the three current source findings and finish H4 failure-injection / recovery E2E before public-wallet promises.
4. **Network identity:** define the immutable chain/genesis handshake contract and prove cross-network rejection before public network launch.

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


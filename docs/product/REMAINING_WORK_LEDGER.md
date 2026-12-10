# Qaspa — Remaining Work & Acceptance Ledger

**Snapshot:** 9 December 2026. Master source snapshot `f294ded87468b69edb025a2bca72f7e541f284b6` already includes Mining #34 (`d0412f4e`), Wallet #37 (`8956a469`) and Services #35 (`3504f693`). Sync #29 and Core #33 are merged. All follow-ups use master; never re-merge the original feature branches after squash. [Wallet #58](https://github.com/qaspa-org/qaspa/pull/58) (`mvp/wallet-recovery`, observed head `09ef27e3`) is assigned to **Artem (`artemrootman`), W**, for residual W3–W5/G4 qualification and narrow Wallet fixes. [Services #55](https://github.com/qaspa-org/qaspa/pull/55) (`mvp/services-recovery`, observed head `e469c7a2`) is assigned to **Artem (`artemrootman`), S**, for the remaining original P3-01–P3-05 acceptance together with the already assigned service-side G7/G8/G9 recovery, integrated E2E, release bundle and runbook. Both are Draft and target master; at this snapshot both contain master `f294ded8` with zero commits behind. This is one Services continuation, not a reason to create a third Services PR. Wallet implementation stays in #58. Independent public identity, full-depth node pruning, physical ASIC, public economics and release authorization retain their C/N/owner boundaries. See [STATUS.md](STATUS.md) for exact producer and combined-run evidence.

**C/N evidence update — 10 December 2026:** #62's controlled-profile software continuation is qualified and merged; #65 is merged and its exact-source and post-merge combined controlled-profile qualification are recorded in the [closed shared pilot integration receipt](STATUS.md#closed-shared-pilot--integration-receipt). The dated planning estimates and historical Wallet/Services snapshots below are retained; this update does not recalculate LOC or reassign their work.

**Purpose:** one current, agent-facing view of the *remaining* implementation and qualification work for Stage B / Public Testnet and Mainnet. This ledger maps existing P0–P3 packages, G0–G9 gates and D01–D19 decisions. It creates no new protocol, package, decision, owner or CI gate.

**Authority:** [QASPA_MVP.md](QASPA_MVP.md) defines product scope; [Decision Register](DECISION_REGISTER.md) and [OPEN_DECISIONS.md](OPEN_DECISIONS.md) define accepted direction and owner choices; [Phase 0–4 plans](README.md) define implementation packages; [Launch Readiness Checklist](LAUNCH_READINESS_CHECKLIST.md) defines release acceptance; [STATUS.md](STATUS.md) records exact PR/CI state; [Research Library](research/README.md) is non-normative evidence.

## 1. Executive estimate

| Milestone / option | Remaining handwritten LOC | Confidence | Included / excluded |
|---|---:|---:|---|
| **Public Testnet — Stage B** | **900–2,500** | 5/10 | Residual implementation, focused tests and configuration in the existing P0–P3 packages. Does not count existing PR code again. |
| **Additional Mainnet preparation** | **300–900** | 4/10 | Economic simulations, launch/security monitoring and public-network operational hardening after Testnet evidence. Excludes hardware and independent review effort. |
| Pool implementation, only if selected | +1,500–3,000 | 3/10 | Conditional new pool accounting/share/payout scope; not approved and not in Stage B estimate. |
| UTXO commitment replacement, only if selected | +1,500–4,000+ | 3/10 | Conditional consensus/state commitment redesign and full requalification; not selected. |
| Later Stage A receiver unlinkability | 1,860–4,050 | 5/10 | Existing P4 estimate; after Stage B, not a Testnet/Mainnet B prerequisite. |

The Testnet row estimates the residual work across the packages below. Their endpoint totals are approximate (about 900–2,500 LOC); the range is not a deadline or a measured code count.

**Counting rules**
- Count only remaining changed handwritten implementation, focused tests and configuration. Count shared work once, under its owning package.
- Exclude already implemented code in merged #33/#34/#35/#37 and existing #55/#58 work; copied upstream code; generated bindings; lockfile churn; broad formatting; documentation prose; and the LOC of research itself.
- Hardware availability, multi-operator measurements, external cryptographic review, audits, hosting and launch authorization are not LOC.
- The old P1–P3 envelope of 6,600–14,000 LOC in [Execution Map §6](README.md#6-estimates) describes the original full plan, not the remaining amount. Do not subtract raw PR additions/deletions from that envelope or add the new residual estimate on top of it.
- Re-estimate only when an exact implementation slice exposes a concrete gap. A research hypothesis does not automatically become code or a new package.

## 2. Remaining implementation packages

| Existing package / gate | Remaining LOC | Complexity /10 | Owner(s) | Priority | Current evidence | Required closure / E2E acceptance |
|---|---:|---:|---|---|---|
| **P0-03–P0-15 / G0 — final protocol and release freeze** | 0–100 | 8 | C + Integration; independent crypto reviewer | Critical before Testnet | Core #33 is merged; the candidate PQ Payment v1 spec and shared corpus are in master. This is an implementation candidate, not a final public freeze. | Close the remaining D03–D06/D18 fields, strict monetary-class disposition, dependency/RNG and independent cryptographic review findings; measure/freeze final resource limits; produce the exact release manifest. Mostly review/qualification, not a new subsystem. |
| **P1-04–P1-08 / G4 — Wallet durability and money path** | 100–250 | 7 | W | Critical before Testnet | #37 merged; final source `bf43457d`, H4 and supplement run 48307677962 PASS. #58 adds CLI cancellation/refusal regression; current execution is in progress and remains unqualified (see STATUS). | Complete W3–W5 gaps, notably distinct accepted-node/lost-reply recovery, original-byte retry, and covered restore; reuse current writer and real CLI. Requalify exact Wallet and combined candidate. |
| **P2-01/P2-02 / G1 — Independent Qaspa identity and Genesis** | 400–900 | 8 | C + N + Integration | **Critical before Public Testnet** | The controlled PQ devnet already implements independent identity/genesis; see the [accepted scope](QASPA_MVP.md#public-testnet--owner-approved-execution-split-9-december-2026). A reviewed Public Testnet manifest, reproducible public genesis and Qaspa-specific bootstrap remain separate inputs and qualification. | Reuse the existing immutable identity contract to prepare and qualify the approved Public Testnet profile/genesis and versioned manifest; bind P2P, RPC, address/signing, node data paths, miner/bridge and services to the same trusted expected identity; reject Qaspa↔Kaspa and wrong-profile peers before address gossip/IBD/relay; replace inherited seeds with Qaspa-specific bootstrap; prove reproducible genesis and no premine. |
| **P2-03/P2-04/P2-07 / G5 — PQ reward, maturity and relay edges** | 50–250 | 7 | N + C; W consumes H4 | Critical before Testnet | #34/#37/#35 merged; final producer H3/H4/H5 chain PASS (48224576042 / 48307677962 / 48313247332). | Same-checkout combined evidence passed for the #65 merge source; qualify the final public candidate and named physical ASIC separately and preserve reward/maturity/relay invariants. |
| **P2-05/P2-06 — Stratum and physical ASIC** | 0–100 code; hardware effort separate | 6 | N | Required for miner-facing public qualification | Stratum authorize/submit/reauthorize, lost-ack reconciliation, real software kHeavyHash/node-accepted reward and exact H3→H4 are qualified on the current software candidate. This is not physical ASIC evidence. | No known device-specific software defect remains in this candidate; qualify at least one named ASIC/firmware, exact node/bridge build, accepted Qaspa block, mature PQ reward and ordinary wallet spend before claiming physical-miner readiness. |
| **P2-08 / G7 — Network, IBD, pruning and recovery** | 100–350 | 8 | N + S; Integration | Critical before Public Testnet readiness | Mining #34 merged to master includes same/cross-chunk duplicate rejection, fail-closed store errors, no-cache writes, persisted-store MuHash revalidation and production RocksDB regressions. Exact Baseline on `97a38771` passed the pruning integrity group 3/3; 10k benchmark measured 31,093 μs baseline vs 37,102 μs checked import (+6,009 μs) on the recorded runner. Controlled-profile full-depth recovery is now qualified by #62 on `717eea28`, merged at `0df51ede`: 1,512,200 real-PoW blocks at unchanged pruning/finality depths, actual archive/pruned comparison, fresh-peer P2P IBD, cursor traversal, persisted reopen and recovered-reward spend PASS ([Mining receipt §46](execution/MINING_NETWORK_RECEIPT.md#46-mining-software-continuation-qualified-through-full-depth-recovery--10-december-2026)). The shared pilot retains its [separate exact-source integration receipt](STATUS.md#closed-shared-pilot--integration-receipt); public-profile/network and Wallet/Services joins remain separate. | Retain #62/#65's completed controlled-profile node, pilot and existing master Wallet/Services combined evidence; qualify actual-server and final release-candidate composition separately. For the applicable public milestone, qualify three or more independent nodes through restart, partition/reconnect and controlled reorg; fresh-node IBD, pruning proof/snapshot, cursor resume, archive availability and recovery; fail closed on wrong/stale sources and incomplete history; assess the recorded import-cost delta on the declared runner/profile; record propagation and topology evidence. Do not assign the completed #62 software continuation as a new implementation package. |
| **P3-01–P3-05 / G8 — Services and integrated E2E** | 100–200 | 7 | S | Critical before Testnet | #35 merged at `3504f693`; final H5 join PASS on `d41d5f26`, Chromium 7/7; #55 owns remaining original Services acceptance and extends recovery/three-node E2E; current harness and CI-result defects are recorded in STATUS. | Qualify #55 on current master-derived source and final combined candidate; compare exact node/SQL/REST/Socket/browser state through restart/reorg. |
| **P3-06–P3-08 / G9 — Release bundle and operations** | 150–350 | 6 | S + Release operator; Integration | Critical before public launch | #55 implements controlled bundle, preflight and clean-install/recovery harness; two Linux builds succeeded, but comparison/install failed on the recorded source; the recovery-balance correction is implemented and not yet qualified (STATUS). | Verify exact artifacts, clean install, supported config, measured operator recovery and post-recovery payment; public instructions and release authorization remain separate. |

**Total:** rounded **900–2,500 LOC** for the Public Testnet implementation remainder. The largest uncertainty is P2 identity/genesis and the extent of P2-08/P3 integration corrections. The largest non-code dependencies are independent review, physical hardware (for miner-facing qualification), independent operators and real network measurements.

## 3. Public Testnet acceptance order

The following are existing G-gates, not new gates. A software-only internal/devnet milestone can proceed earlier; it must not be described as a Public Testnet-ready independent Qaspa network.

- [ ] **G0 — Protocol freeze:** one reviewed candidate contract/corpus; exact allowed monetary classes; signing/context/RNG/dependency disposition; measured fee/mass/size limits; final Testnet profile manifest; D19 state-root threat/review disposition and an explicitly bounded state-security claim.
- [ ] **G1 — Independent identity/Genesis:** fresh reproducible Qaspa Genesis and immutable Chain ID; Qaspa-specific seeds; identity checked consistently by node, P2P, RPC, wallet, bridge and services; cross-network negative tests before gossip/IBD/relay.
- [ ] **G2/G3 — PQ consensus and relay:** real normal-policy PQ payments, change and rewards; strict rejection of unsupported/classical monetary paths; exact boundary tests and measured resource profile.
- [ ] **G4 — Wallet:** covered receive/change/reward keys; atomic no-clobber backup; two-wallet send/receive/spend; ambiguous-send retry with original bytes; clean-profile restore; conflicting reorg and exact selected-chain acceptance proof.
- [ ] **G5 — Mining/rewards:** exact-source H3→H4→H5 money path; reward ledger and maturity; named physical ASIC/firmware before claiming miner-facing public readiness. A software-only early Testnet must leave hardware qualification explicitly open.
- [ ] **G7 — Network:** independent nodes converge through reorg/restart/partition; IBD, pruning, archive and cursor recovery have explicit supported boundaries; no incomplete history is presented as complete.
- [ ] **G8 — Services:** node/indexer/PostgreSQL/API/socket/Explorer agree on exact values and accepted state at one checkpoint; wrong-chain, stale source and outage states are visible.
- [ ] **G9 — Release:** reproducible artifacts, clean install, public Testnet-only configuration, secure operations, monitoring, backup/incident runbook and public instructions.

A green subsystem workflow, H3/H4/H5 artifact, mergeable PR or successful build is scoped evidence only. The exact release candidate must satisfy all applicable gates and required review.

## 4. Additional Mainnet work — research, decisions and qualification

These items mostly require measurements, simulation, independent review and operational evidence. Do not convert all of them into new MVP code.

| Existing decision / research | Required Mainnet result | Code expectation |
|---|---|---:|
| **D07 — Supply/emission/DAA/maturity** | Owner-approved final parameters; independent integer-arithmetic supply audit; startup/low-hashrate/stalled-network and boundary simulations. | 100–300 |
| **D17 — PoW security/confirmation policy** | Qaspa-specific 51%/reorg economics, confirmation guidance with explicit hashrate assumptions/limits, payment-credit/withholding policy and owner decision on Mainnet solo-first vs pooled mining. | 0–150 |
| **D18 — Capacity/security budget** | Measured PQ verification, block rate, bandwidth, CPU/RAM/disk, fees/mass and reward-consolidation profile on declared minimum hardware. | 0–150 |
| **RQ-18 — Early launch / ASIC / pools / attacks** | Time-stamped multi-source ASIC, rental-hash, pool/operator, manufacturer and power/hosting data; distinguish pool share from underlying farm ownership; Qaspa-native blue/red/mergeset/maturity/reorg reward-variance and attack simulation. | 0–150 for small monitoring/simulation helpers; research itself is not LOC |
| **RQ-19 — Network independence** | Multiple independent seed operators; seed-outage/compromise recovery; operator/ASN/region diversity; propagation p50/p95/p99; routing/partition monitoring and incident procedures. | 100–250 |
| **D19/RQ-01 — UTXO state commitment** | **Before Public Testnet:** G0/P0-15 must record the exact MuHash state-root threat model, independent review disposition, and a bounded/accurate public claim; no unreviewed state-security or full-L1 PQ claim. **Before Mainnet:** owner/security decision whether to retain MuHash with that bounded claim or select a replacement, plus full review/qualification of the actual state/snapshot threat model. | 0 if retained with reviewed bounded claim; +1,500–4,000+ only if a replacement is selected and qualified |

The **300–900 LOC Mainnet allowance** is a rough combined envelope for D07/D17/D18 simulation helpers, RQ-19/RQ-18 monitoring and operational hardening. It is not the sum of every row's maximum and does not include conditional pool or consensus replacement work.

### Mining decentralization decisions that remain open

**Already accepted**
- Open fair launch; reproducible public Genesis; no hidden premine or privileged allocation.
- Keep the kHeavyHash/GHOSTDAG direction.
- Solo-first for Stage B so the base PQ reward path is qualified before pool accounting.

**Not approved**
- Slow-start or difficulty/emission ramp as a miner-exclusion mechanism.
- Whitelist, identity caps or permissioned mining.
- New PoW, merge-mining or a pool architecture/payout method.
- A final Mainnet solo-only policy.

A fair launch does not promise equal hashrate distribution. A pool does not necessarily own the hashrate it aggregates; one farm can split across pools, and one pool can aggregate independent farms. Pool concentration, hardware ownership, template-selection authority and payout custody must be measured separately.

If the owner selects pooled mining for Mainnet, scope and qualify it before launch. A preliminary **1,500–3,000 LOC** is reserved for conventional pool accounting/share/payout work only; a decentralized sharechain is a separate, higher-complexity design and is not included. Do not start this implementation merely because RQ-18 discusses it.

## 5. Accepted decisions vs research hypotheses

| Topic | Accepted / current baseline | Still open — do not silently implement |
|---|---|---|
| Release sequence | Stage B transparent PQ payments first; Stage A receiver unlinkability later on the same chain. | No invoice privacy requirement for B. |
| PQ authorization | ML-DSA-44 candidate and compact PQ payment/reward foundation in merged Core #33. | Final public security/RNG review and G0 freeze. |
| PoW | kHeavyHash/GHOSTDAG direction. | New PoW, merge-mining or GPU-miner redesign. |
| Fair launch | Open participation, no hidden premine or privileged allocation. | Slow-start, whitelist or identity caps. |
| Mining mode | Solo-first Stage B; pool accounting later. | Whether Mainnet must support pooled mining from day one. |
| UTXO state | MuHash remains the current consensus baseline. | Hash-queue or another accumulator; no replacement selected. |
| Wallet key lifecycle | Random independently generated keys in a covered inventory. | HD/deterministic derivation and a broader lifetime promise. |
| Stage A | Later optional one-time invoice receiver unlinkability. | No new on-chain field or B consensus/relay change for first A. |

RQ-18 and RQ-19 are evidence dossiers, not architecture approvals. Their findings map to existing D07/D17/D18/D19 and G1/G7/G9 obligations. Research does not create a new package, mandatory pool, new PoW or new CI gate.

## 6. Current source and evidence references

**Post-merge checkpoint — 9 December 2026.** Master source snapshot `f294ded87468b69edb025a2bca72f7e541f284b6` already includes Mining #34 (`d0412f4e`), Wallet #37 (`8956a469`) and Services #35 (`3504f693`). Sync #29 and Core #33 are merged. All follow-ups use master; never re-merge the original feature branches after squash.

Mining #34 `97a38771` / H3 [48224576042](https://github.com/qaspa-org/qaspa/actions/runs/48224576042); Wallet #37 `bf43457d` / H4 and supplement [48307677962](https://github.com/qaspa-org/qaspa/actions/runs/48307677962); Services #35 `d41d5f26` / H5 [48313247332](https://github.com/qaspa-org/qaspa/actions/runs/48313247332). The actual H5 job 148335904577 logged H5_JOIN=PASS in sibling mode against those H3/H4 runs; Chromium 7 passed, zero skipped/failed/flaky. Wallet H4 artifact 16290807481 has GitHub-reported SHA-256 7052ba6d4695d785e35dbf30f7975e1587c772a6321ceb587dbc3adb2e8e08c9. This is recorded producer-source evidence, not a new independent download/hash verification or a combined master receipt.

[Wallet #58](https://github.com/qaspa-org/qaspa/pull/58) (`mvp/wallet-recovery`, observed head `09ef27e3`) is assigned to **Artem (`artemrootman`), W**, for residual W3–W5/G4 qualification and narrow Wallet fixes. [Services #55](https://github.com/qaspa-org/qaspa/pull/55) (`mvp/services-recovery`, observed head `e469c7a2`) is assigned to **Artem (`artemrootman`), S**, for the remaining original P3-01–P3-05 acceptance together with the already assigned service-side G7/G8/G9 recovery, integrated E2E, release bundle and runbook. Both are Draft and target master; at this snapshot both contain master `f294ded8` with zero commits behind. This is one Services continuation, not a reason to create a third Services PR. Wallet implementation stays in #58. Independent public identity, full-depth node pruning, physical ASIC, public economics and release authorization retain their C/N/owner boundaries.

**Current C/N qualification:** see the [closed shared pilot integration receipt](STATUS.md#closed-shared-pilot--integration-receipt). The [9 December qualification snapshot](STATUS.md#qualification-at-this-snapshot) retains its dated exact-head run/job results, including failed tests hidden by a green workflow. Preserve the final producer receipts above as historical source evidence; they do not qualify #55, #58 or a new combined master. The failed final #37/#35 Package Trial lanes remain recorded there.

| PR | Final producer source / merge | Evidence / remaining boundary |
|---|---|---|
| #34 Mining | `97a38771` / `d0412f4e` | H3 PASS; physical ASIC, full-depth node IBD/pruning/archive and public launch remain separate. |
| #37 Wallet | `bf43457d` / `8956a469` | Wallet Stage B/H4 and supplement PASS; residual qualification in #58. |
| #35 Services | `d41d5f26` / `3504f693` | H5_JOIN=PASS, sibling mode; G7/G8/G9 follow-up in #55. |

- [Mining execution receipt](execution/MINING_NETWORK_RECEIPT.md) §44 records earlier exact sibling receipts. Preserve those as historical evidence.
- [Network/Recovery/Release goal](execution/NETWORK_RECOVERY_RELEASE_GOAL.md), [Wallet goal](execution/WALLET_GOAL.md), [Launch Readiness Checklist](LAUNCH_READINESS_CHECKLIST.md).

## 7. Ledger maintenance rules

1. Re-check the exact PR HEAD and workflow before changing a status. A result on an older SHA remains historical evidence.
2. Use only the existing statuses and gates. Queued, cancelled, skipped, in-progress or stand-in results are not PASS.
3. Update one owning package and count shared code/tests once; link consumer handoffs rather than duplicate LOC.
4. Separate IMPLEMENT, QUALIFY, OWNER DECISION and RESEARCH ONLY. Research recommendations never create implementation scope by themselves.
5. Re-estimate only after a concrete source gap or a changed owner decision; keep confidence and exclusions visible.
6. Before Mainnet, the product owner closes D07/D17/D18 and irreversible launch choices. Independent cryptographic review is not replaced by maintainer or AI source review.


## 8. Mining #34 completion — historical topology

Mining #34 was promoted by squash at `d0412f4e`, after the parent-to-child merge in #40. Source `97a38771` and H3 48224576042/artifact 16249431026 remain historical producer evidence. The earlier complete sibling join (Wallet `2893c852`, Services `77715f81`, H4 48280402572, H5 48268286593) is retained in Mining receipt §44. Do not re-merge old feature branches after squash; the later #37/#35 merges are recorded above.

## 9. Active follow-up coordination — 9 December 2026

[Wallet #58](https://github.com/qaspa-org/qaspa/pull/58) (`mvp/wallet-recovery`, observed head `09ef27e3`) is assigned to **Artem (`artemrootman`), W**, for residual W3–W5/G4 qualification and narrow Wallet fixes. [Services #55](https://github.com/qaspa-org/qaspa/pull/55) (`mvp/services-recovery`, observed head `e469c7a2`) is assigned to **Artem (`artemrootman`), S**, for the remaining original P3-01–P3-05 acceptance together with the already assigned service-side G7/G8/G9 recovery, integrated E2E, release bundle and runbook. Both are Draft and target master; at this snapshot both contain master `f294ded8` with zero commits behind. This is one Services continuation, not a reason to create a third Services PR. Wallet implementation stays in #58. Independent public identity, full-depth node pruning, physical ASIC, public economics and release authorization retain their C/N/owner boundaries.

**Public Testnet owner decision (9 December 2026):** [owner-approved Public Testnet execution split](QASPA_MVP.md#public-testnet--owner-approved-execution-split-9-december-2026). Artem retains #55/#58 and prepares Testnet Wallet/Services deployment configuration, monitoring and recovery; C/N retain public genesis, identity, seeds/bootstrap and node recovery. #60 is the existing narrow H4 provenance fix. Independent operator rehearsal and the exact combined candidate remain acceptance work. Test funds come from matured mining rewards and ordinary transfers; faucet is deferred. This routing is not an extra LOC allowance or a new package.

Keep the previous LOC envelope as a dated estimate, not a new budget or claim that all existing #55 code is still unwritten. Re-estimate only after qualifying concrete residual gaps. The integration owner runs exact combined H3/H4/H5 and G7–G9 on the final candidate. Neither PR merge, sibling evidence nor running CI is a public-release decision.

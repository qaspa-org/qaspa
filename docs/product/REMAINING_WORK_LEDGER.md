# Qaspa — Remaining Work & Acceptance Ledger

**Snapshot:** 9 December 2026. **Master source baseline:** `bc8f0e04983adb68fb9f4f6d0d1bff3ff7835f75`. **Current PR heads:** Mining #34 (Rust code-bearing source `0cdc9651`; later branch commits are documentation-only checkpoints; normal master merge `73ef4825`; IBD integrity implementation, production duplicate/persisted-store regressions and 10k no-cache import benchmark included); Services #35 `a5ce161aa0ae472a3185c00aea639c3f520ab0a8`; Wallet #37 `f589e665b731eb27fe8542a3e49644c273f1e7a1`.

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
- Exclude already implemented code in merged #33 and the current #34/#35/#37 candidates; copied upstream code; generated bindings; lockfile churn; broad formatting; documentation prose; and the LOC of research itself.
- Hardware availability, multi-operator measurements, external cryptographic review, audits, hosting and launch authorization are not LOC.
- The old P1–P3 envelope of 6,600–14,000 LOC in [Execution Map §6](README.md#6-estimates) describes the original full plan, not the remaining amount. Do not subtract raw PR additions/deletions from that envelope or add the new residual estimate on top of it.
- Re-estimate only when an exact implementation slice exposes a concrete gap. A research hypothesis does not automatically become code or a new package.

## 2. Remaining implementation packages

| Existing package / gate | Remaining LOC | Complexity /10 | Owner(s) | Priority | Current evidence | Required closure / E2E acceptance |
|---|---:|---:|---|---|---|
| **P0-03–P0-15 / G0 — final protocol and release freeze** | 0–100 | 8 | C + Integration; independent crypto reviewer | Critical before Testnet | Core #33 is merged; the candidate PQ Payment v1 spec and shared corpus are in master. This is an implementation candidate, not a final public freeze. | Close the remaining D03–D06/D18 fields, strict monetary-class disposition, dependency/RNG and independent cryptographic review findings; measure/freeze final resource limits; produce the exact release manifest. Mostly review/qualification, not a new subsystem. |
| **P1-04–P1-08 / G4 — Wallet durability and money path** | 100–250 | 7 | W | Critical before Testnet | #37 HEAD `96db600`; PQ Core and Sync Package Trial PASS; general Tests and Wallet Stage B qualification are in progress. The selected-chain conflicting-reorg implementation and two-branch regression are present in the branch. | Fix the exclusive-temp ownership cleanup in `publish_new`; independently verify identity/genesis/sync on the separate watch RPC before notifications; verify bounded temporary-client shutdown; obtain exact-current-HEAD real H4, backup/restore and reorg E2E. Do not reuse an H4 artifact from an older Wallet SHA. |
| **P2-01/P2-02 / G1 — Independent Qaspa identity and Genesis** | 400–900 | 8 | C + N + Integration | **Critical missing implementation** | RQ-19 source audit shows the current network code still inherits Kaspa identity/bootstrap defaults: inherited genesis/network ID and seed configuration, and a P2P version message without a separate immutable Qaspa Chain ID/genesis identity. The gap is present in the active candidate lineages. | Implement one immutable Chain ID/genesis construction and versioned manifest; bind P2P, RPC, address/signing, node data paths, miner/bridge and services to the same trusted expected identity; reject Qaspa↔Kaspa and wrong-profile peers before address gossip/IBD/relay; replace inherited seeds with Qaspa-specific bootstrap; prove reproducible genesis and no premine. |
| **P2-03/P2-04/P2-07 / G5 — PQ reward, maturity and relay edges** | 50–250 | 7 | N + C; W consumes H4 | Critical before Testnet | Mining #34 code-bearing SHA `a73bdaa2`: H3 Baseline [48148614571](https://github.com/qaspa-org/qaspa/actions/runs/48148614571) PASS; artifact `16213810749` independently verified 66/66 inputs and 34/34 exact node-data files. Wallet #37 [48144353071](https://github.com/qaspa-org/qaspa/actions/runs/48144353071) consumes that exact H3 and records H4 PASS; artifact `16214861521` verifies 42/42 hashes. General Tests, PQ Core, ML-DSA E2E and Package Trial also pass on the Mining candidate. | H3/H4 software money path, independent reward ledger, maturity, signed PQ relay and reorg evidence are qualified for this exact pair. Retain exact-source H3→H4→H5 evidence; H5 remains S-owned and the current H5 join is not implied. |
| **P2-05/P2-06 — Stratum and physical ASIC** | 0–100 code; hardware effort separate | 6 | N | Required for miner-facing public qualification | Stratum authorize/submit/reauthorize, lost-ack reconciliation, real software kHeavyHash/node-accepted reward and exact H3→H4 are qualified on the current software candidate. This is not physical ASIC evidence. | No known device-specific software defect remains in this candidate; qualify at least one named ASIC/firmware, exact node/bridge build, accepted Qaspa block, mature PQ reward and ordinary wallet spend before claiming physical-miner readiness. |
| **P2-08 / G7 — Network, IBD, pruning and recovery** | 100–350 | 8 | N + S; Integration | Critical before Public Testnet readiness | Mining #34 includes bounded same/cross-chunk duplicate-outpoint rejection, fail-closed store errors, no-cache chunk writes, persisted-store MuHash revalidation, production RocksDB-backed regressions for both duplicate rejection and persisted-store mismatch, plus a 10k no-cache import-cost comparison benchmark (issue #54; exact-head qualification pending). Full-depth selected-profile pruning/archive-history and fresh-node cursor recovery remain NOT QUALIFIED. | Qualify three or more independent nodes through restart, partition/reconnect and controlled reorg; fresh-node IBD, pruning proof/snapshot, cursor resume, archive availability and recovery; fail closed on wrong/stale sources and incomplete history; evaluate the recorded import-cost delta on the declared runner/profile; record propagation and topology evidence. |
| **P3-01–P3-05 / G8 — Services and integrated E2E** | 100–200 | 7 | S | Critical before Testnet | #35 HEAD `a5ce161a`: Tests, PQ, API, Explorer, Python and its live H5 join passed. H5 run [48049293770](https://github.com/qaspa-org/qaspa/actions/runs/48049293770) used older producer heads (Wallet `ef9447d9`, Mining `d7079f7`), so it is scoped H5 evidence, not proof of the current combined producer set. | Fix forwarded-client-IP trust/rate-limit spoofing; make combined same-checkout H5 fail closed when a genuine H4/H3 input is absent or stale; qualify the actual integrated candidate and compare node, SQL, REST, Socket and browser at one checkpoint through restart/reorg. |
| **P3-06–P3-08 / G9 — Release bundle and operations** | 150–350 | 6 | S + Release operator; Integration | Critical before public launch | Existing phase/checklist/runbook structure is present; a qualified public release bundle and full operator rehearsal are not established. | Produce reproducible node/CLI/bridge artifacts and hashes, immutable profile manifest, clean-machine install, secure RPC/P2P config, monitoring/alerts, backups, incident/recovery runbook and public Testnet instructions. Rehearse replacement/recovery using the actual artifacts. |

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

- [Master baseline](https://github.com/qaspa-org/qaspa/tree/03fc47ca88bbd2ef4ec009439f08ec9fcdd5b167)
- [Mining #34](https://github.com/qaspa-org/qaspa/pull/34) — code-bearing SHA `a73bdaa2`; Mining Baseline/H3 [48148614571](https://github.com/qaspa-org/qaspa/actions/runs/48148614571) PASS, exact H4 consumer [48144353071](https://github.com/qaspa-org/qaspa/actions/runs/48144353071) PASS; General Tests, PQ Core, ML-DSA E2E and Package Trial (7/7) pass. Physical ASIC and full-depth pruning/archive recovery remain open; independent APPROVED review is pending.
- [Services #35](https://github.com/qaspa-org/qaspa/pull/35) — scoped H5 [48049293770](https://github.com/qaspa-org/qaspa/actions/runs/48049293770); producer heads were older than the current Wallet/Mining heads.
- [Wallet #37](https://github.com/qaspa-org/qaspa/pull/37) — current HEAD `96db600`; Tests [48121743678](https://github.com/qaspa-org/qaspa/actions/runs/48121743678) and Wallet Stage B/H4 [48121743815](https://github.com/qaspa-org/qaspa/actions/runs/48121743815) were in progress at this snapshot.
- [RQ-18 — Mining Decentralization and Pools](research/MINING_DECENTRALIZATION_AND_POOLS_2026-12-08.md)
- [RQ-19 — Network Bootstrap and Routing Resilience](research/NETWORK_BOOTSTRAP_AND_ROUTING_RESILIENCE_2026-12-08.md)
- [Launch Readiness Checklist](LAUNCH_READINESS_CHECKLIST.md), [MVP Acceptance](MVP_ACCEPTANCE.md), [Qualification Plan](QUALIFICATION_PLAN.md)

## 7. Ledger maintenance rules

1. Re-check the exact PR HEAD and workflow before changing a status. A result on an older SHA remains historical evidence.
2. Use only the existing statuses and gates. Queued, cancelled, skipped, in-progress or stand-in results are not PASS.
3. Update one owning package and count shared code/tests once; link consumer handoffs rather than duplicate LOC.
4. Separate IMPLEMENT, QUALIFY, OWNER DECISION and RESEARCH ONLY. Research recommendations never create implementation scope by themselves.
5. Re-estimate only after a concrete source gap or a changed owner decision; keep confidence and exclusions visible.
6. Before Mainnet, the product owner closes D07/D17/D18 and irreversible launch choices. Independent cryptographic review is not replaced by maintainer or AI source review.

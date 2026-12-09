# Qaspa — Remaining Work & Acceptance Ledger

**Snapshot:** 9 December 2026. **Master source baseline:** `d0412f4e5eeb95e58ac1fc62fc28de1c3386834b` (Mining #34 code merge; master also contains subsequent documentation-only status updates). **Current PR heads:** Mining #34 `97a38771` MERGED to master; Services #35 `77715f8119b5164c76d99866925d3441b0cffa79` OPEN; Wallet #37 `2f2456e8b0dc610ac96e60f0cf0fec5049257347` OPEN (exact-head H4 rerun in progress). Exact H3→H4→H5 software qualification for this producer set is recorded in `docs/product/execution/MINING_NETWORK_RECEIPT.md` §44.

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
| **P1-04–P1-08 / G4 — Wallet durability and money path** | 100–250 | 7 | W | Critical before Testnet | #37 current HEAD `2f2456e8`; its one-commit delta from H4-qualified `2893c852` changes only Wallet workflow/H4 harness files, not Rust runtime. Exact-head Wallet Stage B run `48305591087` is in progress; the previous H4/H5 evidence remains bound to `2893c852`. Wallet branch base is pre-Mining master `bc8f0e04` and needs current-master integration. | Finish exact-head H4, then merge current master into the Wallet child branch using a merge commit, rerun checks/H4, and obtain a new Services H5 join against the final Wallet head. Do not reuse an H4 artifact from an older Wallet SHA as current-head evidence. |
| **P2-01/P2-02 / G1 — Independent Qaspa identity and Genesis** | 400–900 | 8 | C + N + Integration | **Critical missing implementation** | RQ-19 source audit shows the current network code still inherits Kaspa identity/bootstrap defaults: inherited genesis/network ID and seed configuration, and a P2P version message without a separate immutable Qaspa Chain ID/genesis identity. The gap is present in the active candidate lineages. | Implement one immutable Chain ID/genesis construction and versioned manifest; bind P2P, RPC, address/signing, node data paths, miner/bridge and services to the same trusted expected identity; reject Qaspa↔Kaspa and wrong-profile peers before address gossip/IBD/relay; replace inherited seeds with Qaspa-specific bootstrap; prove reproducible genesis and no premine. |
| **P2-03/P2-04/P2-07 / G5 — PQ reward, maturity and relay edges** | 50–250 | 7 | N + C; W consumes H4 | Critical before Testnet | Mining #34 is merged to master at `d0412f4e`; exact Mining `97a38771` H3 run [48224576042](https://github.com/qaspa-org/qaspa/actions/runs/48224576042), Wallet `2893c852` H4 run [48280402572](https://github.com/qaspa-org/qaspa/actions/runs/48280402572), and Services `77715f81` H5 join [48268286593](https://github.com/qaspa-org/qaspa/actions/runs/48268286593) all PASS. H3 66/66 artifact-input + 34/34 node-data hashes; H4 43/43 hashes; H5 Chromium 7/7. Exact receipts and limits: Mining receipt §44. | Software reward/maturity/relay and exact H3→H4→H5 money path are qualified for Mining `97a38771` / Wallet `2893c852` / Services `77715f81`. Current Wallet PR head `2f2456e8` has an H4 rerun in progress; new exact-head H4/H5 is pending. Physical ASIC P2-06 is separate and remains NOT RUN; H5 evidence does not merge Services #35. |
| **P2-05/P2-06 — Stratum and physical ASIC** | 0–100 code; hardware effort separate | 6 | N | Required for miner-facing public qualification | Stratum authorize/submit/reauthorize, lost-ack reconciliation, real software kHeavyHash/node-accepted reward and exact H3→H4 are qualified on the current software candidate. This is not physical ASIC evidence. | No known device-specific software defect remains in this candidate; qualify at least one named ASIC/firmware, exact node/bridge build, accepted Qaspa block, mature PQ reward and ordinary wallet spend before claiming physical-miner readiness. |
| **P2-08 / G7 — Network, IBD, pruning and recovery** | 100–350 | 8 | N + S; Integration | Critical before Public Testnet readiness | Mining #34 merged to master includes same/cross-chunk duplicate rejection, fail-closed store errors, no-cache writes, persisted-store MuHash revalidation and production RocksDB regressions. Exact Baseline on `97a38771` passed the pruning integrity group 3/3; 10k benchmark measured 31,093 μs baseline vs 37,102 μs checked import (+6,009 μs) on the recorded runner. Full-depth selected-profile pruning/archive-history and fresh-node cursor recovery remain NOT QUALIFIED. | Qualify three or more independent nodes through restart, partition/reconnect and controlled reorg; fresh-node IBD, pruning proof/snapshot, cursor resume, archive availability and recovery; fail closed on wrong/stale sources and incomplete history; assess the recorded import-cost delta on the declared runner/profile; record propagation and topology evidence. |
| **P3-01–P3-05 / G8 — Services and integrated E2E** | 100–200 | 7 | S | Critical before Testnet | #35 HEAD `77715f81`; H5 run [48268286593](https://github.com/qaspa-org/qaspa/actions/runs/48268286593) / job `148247609072` passed against Mining `97a38771` and Wallet `2893c852`, Chromium 7/7. Wallet has since advanced to `2f2456e8`; the old H5 is not an exact-current Wallet join. Services branch also has the pre-Mining merge base `bc8f0e04`. | Merge current master into the Services child branch using a merge commit, qualify its exact head, then rerun H5 against the final Wallet H4 and Mining source; compare node, SQL, REST, Socket and browser at one checkpoint through restart/reorg. |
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
- [Mining #34](https://github.com/qaspa-org/qaspa/pull/34) — **MERGED** to `master` at `d0412f4e`; final source `97a38771`. Exact H3 [48224576042](https://github.com/qaspa-org/qaspa/actions/runs/48224576042), H4 [48280402572](https://github.com/qaspa-org/qaspa/actions/runs/48280402572) and H5 [48268286593](https://github.com/qaspa-org/qaspa/actions/runs/48268286593) PASS for Mining `97a38771` / Wallet `2893c852` / Services `77715f81`. Remaining: physical ASIC P2-06, full-depth pruning/archive recovery, D07 and H6; see Mining receipt §44.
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


## 8. Mining #34 completion and current master topology — 9 December 2026

- PR #34 is merged from `mvp/mining-network` into `master` by squash; merge commit `d0412f4e5eeb95e58ac1fc62fc28de1c3386834b`, final source `97a38771b7c398debd0b7f71505522093f624214`. GitHub reports `merged=true`; at merge time master and the merge commit compared identical. Current master is four documentation commits ahead and contains the merge commit in its ancestry.
- Sync #29 and Core #33 were already merged to master; PR #40 was the reverse-direction parent integration (`master` → Mining child); #34 was the final feature promotion (Mining child → `master`). Do not merge the old Mining branch into master again after squash. Its post-squash divergence is ancestry behavior, not missing code.
- Exact software chain: Mining H3 run `48224576042` / artifact `16249431026`; Wallet H4 run `48280402572` / artifact `16272789686`; Services H5 join run `48268286593` / job `148247609072`. Exact heads and artifact digests are in Mining receipt §44.
- H3/H4/H5 qualify the software money path for the exact producer set. They do not qualify physical ASIC P2-06, full-depth P2-08 recovery, owner-approved D07 economics or H6/public release.
- Services #35 and Wallet #37 remain separate open PRs on `master`; their H5/H4 evidence does not imply those PRs are merged. Current heads at this snapshot: Services `77715f8119b5164c76d99866925d3441b0cffa79`; Wallet `2f2456e8b0dc610ac96e60f0cf0fec5049257347`. Both child branches still have the pre-Mining merge base `bc8f0e04`; integrate current master with merge commits before their PR merges.
Post-merge CI note: the original merge-commit Mining Baseline and Tests runs were cancelled by stale-run cleanup after subsequent documentation-only pushes. Those pushes triggered replacement runs on newer master commits. These docs-only changes do not change the Mining source qualified by H3/H4/H5; nevertheless, query the live master Actions runs for terminal post-merge status. Do not claim post-merge CI complete from earlier PR-event results or cancelled runs.


## 9. Wallet/Services child branches after Mining merge — 9 December 2026

- The exact H3/H4/H5 pair in Mining receipt §44 is a valid qualification for Mining `97a38771`, Wallet `2893c852` and Services `77715f81`. It is not silently promoted to later Wallet heads.
- Wallet #37 current head is `2f2456e8`; its delta from `2893c852` is limited to `.github/workflows/wallet-stage-b.yml` and `wallet/e2e/h4_from_artifact.sh`, with no Rust runtime change in that commit. Wallet Stage B `48305591087` is requalifying this exact head.
- The Wallet branch is based on `bc8f0e04`, before Mining #34 was merged to master. Its Mining Baseline run `48305590893` failed at evidence setup because the old branch lacks `testing/fixtures/pq_emission_reference.py`, added by the Mining merge. This is a stale child-branch integration issue, not a failure of the qualified Mining master source.
- Services #35 is also based on `bc8f0e04`. Its H5 run `48268286593` passed against Wallet `2893c852`; rerun H5 after Wallet's exact current H4 and after integrating current master into both child branches.
- Use merge commits for the parent-to-child master integrations. Do not squash the ancestry update, and do not re-merge Mining into master.

# Qaspa — Testnet and Mainnet Readiness Checklist

**Purpose:** one agent-facing roll-up from the accepted MVP, existing G0–G9 gates, D01–D19 decisions and Phase 0–4 work packages. This document adds no new protocol, package, D-item or CI gate.

**Authority:** [QASPA_MVP.md](QASPA_MVP.md), [MVP_ACCEPTANCE.md](MVP_ACCEPTANCE.md), [QUALIFICATION_PLAN.md](QUALIFICATION_PLAN.md), [Decision Register](DECISION_REGISTER.md), [Risk Register](RISK_REGISTER.md), [Current Status](STATUS.md), [Remaining Work & Acceptance Ledger](REMAINING_WORK_LEDGER.md).

## 1. Release stages and status rules

| Stage | Meaning | What it does not mean |
|---|---|---|
| Internal/devnet | Controlled development network with explicit test-only rules; disposable rehearsals and persistent shared pilots have distinct lifecycle contracts. | Not a public launch, not production economics, not proof of Mainnet readiness. |
| Public Testnet | Public candidate chain for independent operators, miners, wallets, pools (if selected), services, sync and adversarial testing. | Not a public monetary launch; testnet parameters and keys must remain separate from Mainnet. |
| Mainnet | Irreversible public genesis and monetary history under the final approved protocol, economic and operational policy. | Not a resettable test network. |

Use only these evidence states:

- **Not started** — no qualifying evidence.
- **In progress** — implementation or exact-head checks are running.
- **Evidence available** — a scoped test passed, but the full gate is not closed.
- **Qualified** — every required scenario passed on the exact release candidate and required review is recorded.
- **Owner decision** — evidence/options are ready, but an irreversible product/security choice remains.
- **Deferred** — explicitly outside the applicable release; not PASS.

A check is complete only with repository, exact SHA, workflow/command, environment, artifact/log, expected result and reviewer. Queued, in_progress, cancelled, skipped, an old SHA or a green build alone is not PASS.

**Work-type labels for agents:**

- **IMPLEMENT** — code, configuration, manifests, runbooks or monitoring that must exist.
- **QUALIFY** — exact-head tests, simulations, measurements, audits or operator evidence that prove the behavior.
- **OWNER DECISION** — an irreversible product/security choice; prepare evidence/options, do not choose on the owner's behalf.
- **RESEARCH ONLY** — collect sources and unknowns; do not turn it into a new MVP feature or package.

One checklist item may require more than one type. A research report is not implementation evidence, and a code path existing is not qualification.
### Immediate closed pilot — 9 December 2026

The owner selected a shared single-server environment for the owner and Artem before the public milestone; see the [canonical pilot scope](QASPA_MVP.md#closed-shared-pilot--owner-clarification-9-december-2026). Use real PoW, mature rewards and PQ payments on the existing controlled profile. Persistent stop/restart preserves chain/service/wallet state; explicit reset is separate. Record single-host functional recovery evidence and actual mining cadence. Public-only items below remain open for Public Testnet and do not prevent running the pilot. Passing this intermediate milestone neither marks the full integration Goal DONE nor qualifies public topology, independent operators, physical ASICs or release security claims.

Current C/N source and successful #65 merge-source combined qualification evidence are recorded in the [closed shared pilot integration receipt](STATUS.md#closed-shared-pilot--integration-receipt); controlled-profile recovery evidence does not close the Public Testnet checklist below.

## 2. Before a Public Testnet

**20 December direction.** Use MuHash, ML-DSA-44 per input, covered random keys with measured limits and solo-first mining. Record the unresolved PQ state and snapshot assurance boundary. Keep T32 outside release builds and preserve the pilot. The [owner decisions](OPEN_DECISIONS.md#launch-decisions-of-20-december-2026) and [candidate evidence from #90](STATUS.md#testnet-evidence-from-pr-90) explain which results can be reused. The checkboxes below refer to the actual release candidate.

The first operational Testnet qualifies the selected B payment/consensus candidate with a clearly separate testnet genesis, supply, keys and operating profile. It is not assumed to use the final Mainnet state commitment. These checks are the existing MVP/G0–G8 scope organized as a testnet milestone, not new gate IDs. The earlier residual estimate of **900–2,500 LOC** (confidence 5/10) is not a fresh estimate including a state replacement; use the [Remaining Work & Acceptance Ledger](REMAINING_WORK_LEDGER.md) and each selected implementation scope for remaining work and exact E2E closure. No launch-readiness claim follows from that estimate.

**Owner-approved delivery split (9 December 2026):** [owner-approved Public Testnet execution split](QASPA_MVP.md#public-testnet--owner-approved-execution-split-9-december-2026). C/N own public identity/genesis/profile/bootstrap and node-side qualification; Artem (`artemrootman`) owns Wallet (#58) and Services (#55), including Testnet deployment preparation. Controlled devnet identity already exists; public identity and bootstrap are still distinct qualification inputs. Integration coordinates #60 and final combined evidence; a non-author must independently rehearse the runbook.

### Protocol and chain identity — G0/G1, D01–D05

- [ ] Candidate protocol specification and shared corpus identify one exact output, address, signature, chain binding, serialization and version contract.
- [ ] ML-DSA-44 signer/verifier and RNG failure behavior are qualified on supported targets; unsupported and reserved versions fail closed.
- [ ] Genesis and Chain ID are independently reproducible from a versioned testnet manifest.
- [ ] Wrong-chain peers, RPC endpoints, addresses and replay attempts are rejected as specified.
- [ ] Consensus rejects unsupported monetary classes and classical fallback at the actual creation/spend/reward boundary, not only in wallet or mempool policy.
- [ ] Fee/mass/dust/size limits are measured for the real PQ witness and tested at boundaries.

### Wallet and complete money path — G4/G5, D08–D10

- [ ] W1 durable write/reopen and single-writer behavior are qualified.
- [ ] Every exposed receive/change/reward key is durably allocated and covered by a separately verified, restorable backup.
- [ ] Two independent wallets complete fund → send → receive → spend → restart → clean-profile restore → spend again.
- [ ] Submission timeout/restart reuses the exact signed transaction; it never creates a second payment.
- [ ] Conflicting spends, removed/reaccepted transactions and exact accepted-status reporting have native negative tests.
- [ ] Wallet exhaustion, stale restore, late payments and incomplete history fail safely and are displayed honestly.

### Mining, rewards and network — G1/G5/G7, P2-01–P2-08

- [ ] Fresh independent Qaspa nodes agree on genesis and network identity.
- [ ] Qaspa Testnet uses its own reproducible genesis/immutable Chain ID and Qaspa-specific seed configuration; inherited Kaspa Mainnet/Testnet genesis and DNS seed entries are not treated as Qaspa identity or bootstrap.
- [ ] Cross-network P2P negative E2E proves Qaspa rejects Kaspa Mainnet and Kaspa Testnet peers (and vice versa) on immutable identity before address gossip, IBD or relay; a network-name/HRP match or protocol-version mismatch is not accepted as isolation evidence.
- [ ] The selected kHeavyHash/Stratum bridge produces a node-accepted block with the expected payout script.
- [ ] For a miner-facing public-testnet profile, qualify at least one named physical ASIC/firmware path. The owner permits a first software-only Public Testnet before that evidence is available: mark ASIC qualification open and claim only the qualified software reward path, not full G5/public-miner or ASIC-support readiness. Named physical-hardware evidence remains required before an ASIC-support claim and for the applicable Mainnet gates; this Testnet exception does not extend to Mainnet.
- [ ] The accepted reward ledger covers all applicable BlockDAG blue/red/non-DAA paths, fees, maturity and reorg effects.
- [ ] A mature PQ reward is actually spent by the intended wallet; an accepted share or coinbase appearance alone is insufficient.
- [ ] Three or more independent nodes converge through restart, delayed peer, partition/reconnect and controlled reorg.
- [ ] Clean nodes bootstrap through the documented public discovery path; seed outage, stale answers and a seed returning only untrusted peers do not leave the node permanently isolated.
- [ ] Peer gossip/discovery can add independently operated peers after bootstrap; DNS seeds are not the only source of peer knowledge.
- [ ] Public-profile peer-address admission explicitly handles loopback, unspecified, private, link-local, documentation, multicast and reserved ranges; private/dev profiles retain only explicitly configured local peers. Test the policy against peer-gossiped addresses and record the source-provenance/trust limitation.
- [ ] Record block/transaction propagation p50/p95/p99 across multiple operator/network paths and compare the observations with the selected GHOSTDAG delay assumptions; a single LAN test is not a network-wide bound.
- [ ] Fresh-node IBD, pruning proof/snapshot import, cursor/resume and history-completeness boundaries are qualified.
- [ ] Wrong-network, stale-template, duplicate submission and incompatible database/profile cases fail closed.

### Services and operations — G8/G9, P3-01–P3-08

- [ ] Indexer, PostgreSQL, API, socket and Explorer agree with independently queried node state at one checkpoint.
- [ ] Reorg, replay, restart, backfill/live cutover and incomplete-history behavior are tested.
- [ ] Clean-machine install, reproducible binaries, checksums, secure RPC/P2P configuration, backups and runbooks exist.
- [ ] Testnet-only overrides are explicit and cannot be mistaken for production values.
- [ ] Public testnet documentation states that coins have no production value, how to obtain test funds by mining and ordinary transfers of matured rewards, what is monitored and where to report failures. A public faucet is deferred and is not a launch prerequisite for the initial Testnet.
- [ ] The exact integrated candidate qualifies H3 → H4 (+ supplement) → H5 on one source SHA/profile; required recovery assertions and a non-author runbook execution have actual receipts. Prepare service deployment configuration without inventing another public identity or declaring launch authorization.

**Historical snapshot (8 Dec 2026; superseded by [STATUS.md](STATUS.md) and the 9 Dec ownership update above):** Sync #29 and Core #33 are merged. Mining #34 has H3 Baseline, Tests, PQ Core and ML-DSA E2E PASS; its macOS Sync TLS job was cancelled, so the full Sync Package Trial is not PASS. Services #35 has a scoped H5 PASS using older Wallet/Mining producer heads, plus unresolved proxy-trust and same-checkout/fail-closed actions. Wallet #37 has PQ Core and Sync Package Trial PASS; general Tests and exact-current H4 are still in progress, with backup-publication and watch-RPC identity findings outstanding. Exact heads and run IDs are in [STATUS.md](STATUS.md). None of these states declares Public Testnet ready.

## 3. Before Mainnet

All applicable Stage B gates must be Qualified: G0–G5 and G7–G9. G6 remains Stage A and is not a Mainnet B prerequisite. The following owner decisions and release evidence must be closed before the irreversible public genesis.

### Monetary, protocol and cryptographic decisions

- [ ] Review, qualify and freeze the working monetary baseline in [D07](DECISION_REGISTER.md#d07--monetary-parameters-and-all-reward-paths), including its remaining arithmetic and slow-start decisions. Freeze block rate, difficulty, maturity, fee and reward parameters. Complete the independent integer supply audit and boundary simulations. Testnet emission remains unchanged.
- [ ] D03–D06 and D18. Qualify ML-DSA-87 per input on the Mainnet candidate, including payment, change, reward spends, recovery, supported hardware, randomness, fees and relay. The [20 December owner decision in #122](https://github.com/qaspa-org/qaspa/blob/599f9300a203504e8d596cfb6d10815f7289bc50/docs/product/research/AUTHORIZATION_MODEL_AND_DEFAULT_SUITE_2026-12-18.md#owner-decision--20-december-2026--signature-groups-deferred) closes #137's group-timing question: signature groups are deferred after MVP and are not required for Testnet or the first monetary Mainnet. No group activation or future implementation commitment is approved. Freeze the selected format, limits, vectors and supported money classes.
- [ ] RQ-01/D19. Decide the commitment and state assurance claim. For QuHash, verify consensus, resource use, reorgs, pruning, snapshot import into a fresh node, IBD and restart on the Qaspa candidate. Distinguish a fresh genesis from a change preserving live history, which also needs transition and rollback evidence. Neither an upstream release nor MuHash Testnet uptime qualifies Mainnet.
- [ ] Owner-assigned cryptographic review covers transaction authorization, state/snapshot commitment, key generation/lifecycle, header/root binding and the exact PQ claims. Record mathematical, implementation and composition findings separately. The existing internal/AI-assisted assignment does not claim external certification or require procuring an external auditor.
- [ ] D18: publish a measured capacity profile: transaction shapes, valid/invalid verification CPU, p50/p95/p99, bandwidth, storage/RSS, sustained block rate and reward-consolidation workload.
- [ ] D19: preserve reserved identifiers and a future-upgrade boundary without introducing an unneeded activation framework into B. Review offline-owner/backup access, historical output meanings and pre-compromise migration capacity; 10/20/100-year planning horizons are not algorithm warranties.

### Mainnet wallet recovery — existing D08–D10/G4

- [ ] Qualify [native PQ root/mnemonic recovery](execution/PQ_ROOT_WALLET_PLAN.md): reviewed derivation vectors, bounded complete mnemonic-only discovery, real restored ordinary spend with change and continued use, old random-backup spend, exact original recovery where available, supported format transition, resources and explicit recovery limits. Required before monetary genesis, not a new Testnet gate.

### Fair launch, early hashrate and 51% risk — D07/D17, R19, RQ-18

- [ ] Reproduce the final genesis and full supply from public source/parameters; no hidden premine or unaccounted spendable allocation.
- [ ] Publish one open-launch schedule; make genesis, consensus parameters, node/miner/bridge source and binaries, and miner instructions available under the same public conditions; disclose unavoidable delivery/availability asymmetry and do not promise equal hashrate. Any slow-start/difficulty ramp, whitelist/identity cap or PoW change requires Qaspa-specific D07/D17 evidence and explicit owner approval.
- [ ] Collect a time-stamped, multi-source baseline for kHeavyHash network hashrate, ASIC models/efficiency/availability, manufacturer concentration, firmware, hosting/power geography and secondary-market availability.
- [ ] Measure hashpower-rental availability and price at several windows. Compare rentable capacity with the expected early Qaspa network hashrate; do not assume hardware ownership costs make an attack impossible.
- [ ] Measure pool-operator concentration separately from underlying miner/farm ownership, template-selection authority and reward-accounting control. Publish data coverage and unattributed share; do not infer that a pool's coinbase tag reveals the ultimate hardware owner.
- [ ] Model startup under low hashrate, sudden large-farm arrival, miner switching, pool concentration, external/rented hashpower, propagation delay, DAA adjustment and controlled reorganizations.
- [ ] Close D17: publish confirmation depth/time and its explicit assumptions/limits, reorg handling and the operational boundary for withholding payment acceptance/credit. No finite depth is described as safe against sustained dominant effective hashrate.
- [ ] Owner decision from RQ-18: decide whether public Mainnet launches solo-first or requires pooled mining from day one. Existing accepted Stage B sequencing is solo-first, with pool accounting later after reward E2E; this is not yet evidence that solo-only is the right public-Mainnet operating model.

  Use the [current reuse comparison](research/TESTNET_CHOICES_AND_MAINNET_REVIEW_2026-12-13.md#6-solo-first-now-compare-pool-reuse-before-mainnet--d17rq-18). Existing pool code and Kaspa pool donors need PQ/reward/recovery adaptation; current 1–6 input/1–2 output payments constrain payout economics. A conventional service can fit unchanged consensus, but arbitrary fan-out, direct coinbase distribution or a foreign sharechain is not promised to fit. No pool implementation is required merely to keep this later option open.

- [ ] If pool support is selected for Mainnet, qualify its exact architecture and operators before launch:
  - [ ] Who builds/selects block templates, who validates shares, who can reject work and who broadcasts valid blocks.
  - [ ] Share difficulty/vardiff, stale-share treatment, duplicate/withheld shares and reorg-aware accounting.
  - [ ] Payout method and risk allocation (PPS/FPPS/PPLNS/PROP/SOLO), fees, payout thresholds, solvency and transparent accounting.
  - [ ] Correct Qaspa BlockDAG reward accounting, including accepted blue/red/non-DAA effects, coinbase constraints, PQ payout scripts, maturity and reorgs.
  - [ ] Miner exit, pool switching/failover, custody and recovery; no single pool's wallet becomes the miners' spending authority.
  - [ ] If a decentralized sharechain is considered, separately qualify its own consensus/security, sharechain reorgs, anti-withholding behavior, payout proofs and operational complexity. A Bitcoin P2Pool design is not assumed to transfer directly to Qaspa.
- [ ] If Mainnet remains solo-first, explicitly publish that limitation and test reward variance/accessibility for small miners using the actual DAG blue/red/mergeset, maturity, reorg and payout-window rules. The RQ-18 Poisson block-count baseline is not a spendable-reward forecast. Do not claim equal hashrate distribution or protection from large farms.
- [ ] Complete a launch rehearsal with independent operators, at least one intended physical ASIC path, monitoring, incident response, node replacement and key recovery.

### Public network topology and routing resilience — D02/D13/D17, RQ-19

- [ ] Document the public Qaspa seed providers, operators, update process and incident contact; no inherited Kaspa DNS seeders remain in the Qaspa release profile, and no single seed operator is an undisclosed sole bootstrap dependency.
- [ ] Verify clean-node recovery when one or more seed providers are unavailable, stale or compromised; peer gossip and network identity checks remain effective.
- [ ] Measure visible node count separately from unique operators, ASNs, hosting providers, regions and known network paths; unknown ownership/coverage remains explicit.
- [ ] Record block/transaction propagation p50/p95/p99 and the relevant block size/rate/load; map the observed distribution to the selected GHOSTDAG Dmax/k assumptions without claiming a universal safe delay.
- [ ] Monitor seed anomalies, peer churn/isolation, routing changes, delayed propagation and partitions; publish response and recovery runbooks.
- [ ] If pooled mining is selected, qualify authenticated/encrypted miner-to-pool/gateway transport, job freshness, share delivery and failover. Application-layer encryption or Stratum V2 does not by itself prevent routing-level isolation or availability attacks.

### Mainnet monitoring and incident readiness

- [ ] Dashboard separates network hashrate, pool-attributed hashrate, miner/worker counts, hardware model, template-provider attribution and unknown/unattributed share.
- [ ] Record rolling top-1/top-3/top-5 pool/operator share and HHI with explicit time windows and data provenance; thresholds are set by the owner after RQ-18, not guessed in this checklist.
- [ ] Monitor rented-hash availability, block propagation, stale/orphan rates, reorg depth, DAA response, node diversity and pool/bridge availability.
- [ ] Publish alerts and runbooks for abnormal hashrate jumps, pool/operator concentration, deep reorgs, pool payout failure, bridge compromise and network partition.
- [ ] Wallet/Explorer/API distinguish observed confirmations from deterministic finality and show pending/accepted/reversed states honestly.
- [ ] Release artifacts, genesis manifest, node/miner/bridge versions, source revisions and rollback/incident procedures are reproducible and archived.

**Mainnet additional allowances (not a current total):** historical economic/operational hardening **300–900 LOC**, plus owner-required [root wallet](execution/PQ_ROOT_WALLET_PLAN.md) **1,610–3,260 LOC**, giving **1,910–4,160 LOC** for these two nonoverlapping planning increments only. Extra RQ-15 lifetime continuation if required, conditional pool/different crypto or state design, Rust indexer adaptation, existing unfinished Testnet/integration work and hardware/qualification are not included. Do not count the already-written #90 T32 candidate as wholly unwritten replacement work. See the [current cross-PR decision overlay](REMAINING_WORK_LEDGER.md#10-current-cross-pr-decision-overlay--13-december-2026) and its source-specific evidence/remaining decisions.

## 4. RQ-18/RQ-19 research is deliberately not a design decision

- [RQ-18 mining launch/pool dossier v10](research/MINING_DECENTRALIZATION_AND_POOLS_2026-12-08.md) compares fair-launch levers, ASIC/hashpower, pool accounting, DAG-aware payout, miner incentives, security budget, attacks and solo-variance evidence. It selects no launch mechanism, pool, payout scheme, identity cap or PoW change.
- [RQ-19 network bootstrap/routing dossier v6](research/NETWORK_BOOTSTRAP_AND_ROUTING_RESILIENCE_2026-12-08.md) includes the source audit of inherited Kaspa identity/seeds, P2P handshake, peer-address provenance/admission and the multi-operator topology evidence plan. It does not select a seed operator, peer allowlist, new network infrastructure or trust model.
- Neither research lane creates a new D-item, package, CI gate or mandatory implementation branch. The output expected before the relevant D07/D17/G9 decisions is source-backed evidence, Qaspa-specific measurements, a comparison of limitations and explicit unknowns.

## 5. Existing authority and change control

- Product scope: [QASPA_MVP.md](QASPA_MVP.md).
- Exact decision closure: [DECISION_REGISTER.md](DECISION_REGISTER.md) and [OPEN_DECISIONS.md](OPEN_DECISIONS.md).
- Release tests: [MVP_ACCEPTANCE.md](MVP_ACCEPTANCE.md) and [QUALIFICATION_PLAN.md](QUALIFICATION_PLAN.md).
- Implementation sequencing: [Phase 0](phases/PHASE_0_PROTOCOL_FREEZE.md), [Phase 1](phases/PHASE_1_PQ_WALLET.md), [Phase 2](phases/PHASE_2_MINING_NETWORK.md), [Phase 3](phases/PHASE_3_SERVICES_RELEASE.md).
- Research status and historical/superseded reports: [Research Library](research/README.md).
- Remaining LOC, package ownership, current evidence and milestone acceptance: [Remaining Work & Acceptance Ledger](REMAINING_WORK_LEDGER.md).

Do not create a second plan or rewrite existing work packages. Update this checklist when an existing G-gate or D-item changes; preserve exact evidence and the owner decision.

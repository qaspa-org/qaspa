# Qaspa — current project status

**Snapshot:** 8 December 2026. **Master baseline:** `03fc47ca88bbd2ef4ec009439f08ec9fcdd5b167`. Sync #29 and Core #33 are merged. Current open Stage B candidates: Mining #34 `e2498d261001541726ddedc554d5359d11387b90`; Services #35 `a5ce161aa0ae472a3185c00aea639c3f520ab0a8`; Wallet #37 `96db600bf6b736381de713a25bb51016b4f5ead3`. All three branches are 20 commits behind master; comparison from their common base shows the intervening master delta is documentation-only (11 paths), but those docs must be reconciled before merge. This is a dated snapshot, not a live dashboard. Queued/in-progress/failed/cancelled/skipped are not PASS. See [Remaining Work & Acceptance Ledger](REMAINING_WORK_LEDGER.md) for residual LOC and release acceptance.

**Authority order:** [Product MVP](QASPA_MVP.md) and [Decision Register](DECISION_REGISTER.md) define accepted scope and decisions; [Launch Readiness Checklist](LAUNCH_READINESS_CHECKLIST.md) rolls up testnet/mainnet evidence; [Research Library](research/README.md) contains non-normative research. A research recommendation never overrides the accepted plan by itself.

## 1. Accepted direction — do not reopen without decision-changing evidence

| Area | Current accepted direction | Boundary / not yet approved |
|---|---|---|
| Release sequence | Stage B: transparent PQ payments, wallet recovery, mining rewards and services. Stage A: optional receiver unlinkability later on the same chain. | Stage A does not change released B consensus or relay. |
| PQ spending | ML-DSA-44 is the current implementation candidate and is used by Core #33. | Final public protocol, RNG/security review and release qualification remain G0/D03–D05. |
| PoW / network | Independent Qaspa network using the inherited kHeavyHash/GHOSTDAG direction. | No new PoW, merge-mining, checkpointing or permissioned mining is approved. |
| Fair launch | Open participation, reproducible public genesis, no hidden premine or privileged allocation. | Equal hashrate distribution is not guaranteed. Slow-start and whitelisting are not selected. |
| Mining mode | Solo-first for Stage B; pool accounting follows qualification of the PQ reward path (existing option C in OPEN_DECISIONS §6). | This is not yet a decision that public Mainnet should be solo-only. RQ-18 informs the D07/D17/G9 owner decision on mining/pool architecture; RQ-19 informs the existing network-readiness evidence. |
| UTXO commitment | Existing MuHash remains the current source/consensus baseline. | Hash-queue is the leading research candidate, not selected or integrated. Native comparison favours MuHash for measured RocksDB cost; independent crypto review and D19 remain open. |
| Wallet keys | Covered, independently backed random-key batches are the current implementation direction. | Deterministic/HD derivation is research only. Current 1,024-key inventory limit must be addressed or explicitly bounded before a public lifetime promise. |
| Stage A / optional work | Invoice privacy, sponsorship, ZK and broader scripting remain deferred or future research. | No new opcode, general activation framework or second wallet authority is approved. |

## 2. Active implementation PR snapshot

**Merged into master**

| PR | Result |
|---|---|
| [#29 Sync](https://github.com/qaspa-org/qaspa/pull/29) | Merged 8 Dec. Upstream Sync is part of master; do not treat it as an open PR. |
| [#33 Core](https://github.com/qaspa-org/qaspa/pull/33) | Merged 8 Dec. PQ Payment v1 candidate spec, implementation and reference corpus are in master; final public freeze/review/qualification remain separate. |

**Open Stage B candidates — exact-head snapshot**

| PR | Exact head | State / exact checks | Remaining work |
|---|---|---|---|
| [#34 Mining](https://github.com/qaspa-org/qaspa/pull/34) | `e2498d261001541726ddedc554d5359d11387b90` | Open, non-draft, mergeable; 41 COMMENTED reviews, no independent APPROVED. Tests `48082097869`, PQ Core `48082097859`, ML-DSA E2E `48082097874` and Mining Network Baseline/H3 `48082097853` PASS. Upstream Sync Package Trial `48082097773` is not a full PASS: its macOS TLS job was cancelled (other listed jobs succeeded). | Preserve genuine H3 artifact `16180889982`. Finish/reconcile the cancelled package-trial lane without treating cancellation as success; close remaining reward/IBD/pruning qualification and physical ASIC G5 before claiming miner-facing public readiness. |
| [#35 Services](https://github.com/qaspa-org/qaspa/pull/35) | `a5ce161aa0ae472a3185c00aea639c3f520ab0a8` | Open Draft, mergeable; review disposition CHANGES_REQUESTED. Tests `48049293787`, PQ Core `48049294222`, ML-DSA E2E `48049293843`, API `48049293753`, Explorer `48049293878`, Python `48049294015`, Sync Package Trial `48049293827` and scoped H5 `48049293770` PASS. | H5 used older producer heads (Wallet `ef9447d9`, Mining `d7079f7`); it is not same-current-producer or same-master qualification. Fix forwarded-client-IP/rate-limit trust and the combined workflow's same-checkout/fail-closed behavior; retain H5 only as scoped evidence until the final combined candidate is qualified. |
| [#37 Wallet](https://github.com/qaspa-org/qaspa/pull/37) | `96db600bf6b736381de713a25bb51016b4f5ead3` | Open, non-draft, mergeable; review disposition CHANGES_REQUESTED (2). PQ Core `48121743617` and Sync Package Trial `48121743579` PASS. General Tests `48121743678` and Wallet Stage B/H4 `48121743815` are in progress; current H4 is not yet PASS. | The selected-chain conflicting-reorg proof and two-branch regression are now present. Remaining review findings include the exclusive-temp ownership cleanup in backup publication and independent identity/genesis/sync verification on the separate watch RPC. Bounded shutdown of the temporary RPC client's background services also needs verification; the leak concern is not yet reproduced. Do not reuse H4 from an older SHA. |

**Branch ancestry:** the 20 commits between the current PR base and master change 11 documentation paths only; no production runtime source path changed in that delta. Reconcile the documentation overlap before merge, then re-check the exact PR heads and affected workflows.

**Other open drafts:** [#18 upstream synchronization plan](https://github.com/qaspa-org/qaspa/pull/18), [#23 upstream spin/hash-package trial](https://github.com/qaspa-org/qaspa/pull/23), [#20 API/secret hardening](https://github.com/qaspa-org/qaspa/pull/20), and [#19 deferred Stage A receive proposal](https://github.com/qaspa-org/qaspa/pull/19). They are separate scopes; do not merge them wholesale or treat them as Stage B E2E completion.

**Do not infer:** a merged Sync/Core base, passing subsystem workflow, H3/H4/H5 receipt or mergeable GitHub state is not Public Testnet-ready or Mainnet-ready. The independent Qaspa chain identity/Genesis, current-head review, complete wallet money path, full network recovery and release gates still govern.

## 3. Research status

| Research | Current status | What remains |
|---|---|---|
| RQ-01 UTXO commitment | Engineering comparison and native experimental evidence are complete enough for a decision package. | Owner decision on state-security claim/commitment; independent qualified crypto review; production implementation only after selection. |
| RQ-02/03/08/09/14 protocol and PQ claims | Source audits and candidate protocol work exist. | Final public bytes, allowed money classes, RNG/security review and exact G0 qualification. |
| RQ-06/13/15 wallet recovery and inventory | Covered random-key inventory and recovery implementation are in #37; current inventory is capped at 1,024. | Exact-current Wallet/H4 qualification, backup publication safety, watch-RPC identity verification, and an explicit public wallet lifetime/backup promise. |
| RQ-07/D18 resource economics | Benchmarks and source analysis exist. | Measured release profile, 10-BPS workload, fees/mass and reward consolidation budget. |
| RQ-10 history completeness | Pruned IBD and services evidence exists. | Explicit supported archive/pruned history guarantees and fail-closed recovery behavior. |
| RQ-16/17 Wallet acceptance/intent | The selected-chain acceptance anchor and conflicting-spend two-branch regression are now present in #37. | Exact-current-head native/E2E qualification and final review; preserve exact signed transaction vs confirmed intent. |
| RQ-18 mining launch distribution and pools | Source collection v10 checked 8 Dec: adds direct FAW, propagation-delay FAW, EFAW/eclipse interaction and pool-retaliation research to the miner fairness/churn, electricity-shock, Stratum/JDP, reward-sharing, FWAP and kHeavyHash rental evidence. Current-master blue/red/non-DAA reward and 1,000-DAA maturity audit remains source-level only. No launch/pool/payout design selected. | Build synchronized raw ASIC/rental/pool time series; model Qaspa-specific DAA/GHOSTDAG attack and reorg economics; replace the Poisson baseline with native blue/red/mergeset/maturity reward-variance simulation before D07/D17/D18/G9. |
| RQ-19 public network bootstrap and routing resilience | Source collection v6 checked 8 Dec; master `03fc47ca` and active #34 (`e2498d26`), #35 (`a5ce161a`) and #37 (`96db600b`) retain the audited inherited identity/bootstrap gap. Current source still inherits Kaspa genesis/seeds/network identity; the P2P VersionMessage has no separate immutable Qaspa Chain ID/genesis field. | Critical existing P0-03/G1 work: implement fresh Qaspa identity/Genesis, bind P2P/RPC/address/signing/data paths/bridge/services, use Qaspa-specific seeds, and qualify cross-network rejection before gossip/IBD/relay; then collect multi-operator Testnet bootstrap/ASN/propagation evidence. RQ-19 does not select a seed operator or new trust infrastructure. |

## 4. What agents should read before changing anything

1. Read this status board, the [Remaining Work & Acceptance Ledger](REMAINING_WORK_LEDGER.md) and the [Launch Readiness Checklist](LAUNCH_READINESS_CHECKLIST.md).
2. Read the relevant phase and D-items; use [Research Library](research/README.md) for evidence, not as a protocol specification.
3. Re-check the exact PR head and current workflow status. Never copy an old PASS from a different SHA.
4. Keep research-only work separate from implementation. RQ-18/RQ-19 create no new D-item, package, CI gate, pool implementation or network-infrastructure assignment.
5. Keep existing owners and scopes: C = protocol/consensus, W = wallet, N = mining/network, S = services, integration = cross-branch evidence. The product owner closes D07/D17/D18 and irreversible launch choices.

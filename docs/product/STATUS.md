# Qaspa — current project status

**Snapshot:** 8 December 2026, exact-head query at 00:37 UTC. Master documentation HEAD before this status refresh: `48ab3219b89e9a7d1ae42dfe5f0dbcd8676b00b9`. The latest docs-only Tests workflow `47955384117` is pending; no PASS is claimed for this documentation batch. Product PR checks below are exact-head snapshots; queued/in-progress/failed/skipped are not PASS. This is a dated status board, not a live dashboard; re-check moving PRs and exact workflow results before acting.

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

All refs below are exact heads observed at this snapshot. Open and Draft are not merged implementation. A workflow applies only to the exact head shown.

| PR | Exact head | State / current evidence | Remaining visible work |
|---|---|---|---|
| [#29 Sync](https://github.com/qaspa-org/qaspa/pull/29) | 48072696faaf7a144eb174a6f721a29c2be1a0b7 | Open, non-draft, base `master`. | New exact-head Tests 47954690538 is queued; ML-DSA E2E 47954690527 is in progress (unit tests in progress, nightly fuzz skipped); Sync Package Trial 47954690671 is queued. The previous-head Sync Trial did not PASS (macOS TLS job was cancelled); only the new exact-head trial can qualify this head. |
| [#33 Core](https://github.com/qaspa-org/qaspa/pull/33) | 0b3fa9febafc6c49b5befdadedef55a82e08caae | Open Draft, base Sync #29. | Exact-head Tests 47946907532 completed PASS and PQ Core qualification 47946907653 completed PASS. PR remains Draft/open and depends on Sync #29; checks passing does not mean merged or release-qualified. |
| [#34 Mining](https://github.com/qaspa-org/qaspa/pull/34) | 4373de7a2589cb8d044cfb9bbea2e2c92c8db1f8 | Open Draft, base Core #33. | Exact-head Tests 47949567974 completed PASS. PQ Core qualification 47949567978 and Mining Network Baseline 47949567970 remain in progress. The complete mining/reward E2E is not yet qualified. |
| [#35 Services](https://github.com/qaspa-org/qaspa/pull/35) | 0b3b0066da2efc5afbacc9fb7caf62cad79cfdb4 | Open Draft, base Core #33. | Exact-head Tests 47951229735 and live-chain qualification 47951229694 are in progress. API 47951229695, Explorer 47951229682, Socket syntax and Indexer tests 47951229947 passed; build WASM, Linux release, native/PQ and full Test Suite remain in progress. No complete current-head PASS yet. |
| [#37 Wallet](https://github.com/qaspa-org/qaspa/pull/37) | 6c32c578f15ac1354c8f66170f11a27eb59c4811 | Open Draft, base Core #33. | Exact-head Tests 47950500715 remains in progress: Lints failed at `cargo fmt` (clippy was skipped); WASM/no_std/check and Linux release passed; Test Suite remains in progress. Wallet Stage B qualification 47950500660 and PQ Core qualification 47950500671 are in progress. Re-qualify H4 against the latest exact-head Mining H3 before treating the cross-PR handoff as current. No complete PASS yet. |

**Do not infer:** these PRs are not a public-testnet release, none of the above means Mainnet-ready, and the research E2E runs for RQ-01 are not candidate-consensus integration.

## 3. Research status

| Research | Current status | What remains |
|---|---|---|
| RQ-01 UTXO commitment | Engineering comparison and native experimental evidence are complete enough for a decision package. | Owner decision on state-security claim/commitment; independent qualified crypto review; production implementation only after selection. |
| RQ-02/03/08/09/14 protocol and PQ claims | Source audits and candidate protocol work exist. | Final public bytes, allowed money classes, RNG/security review and exact G0 qualification. |
| RQ-06/13/15 wallet recovery and inventory | W1/W2/H4 evidence has advanced; current key inventory is capped at 1,024. | Final Wallet CI/review, RQ-16/17 native negative qualification, and an explicit public wallet lifetime/backup promise. |
| RQ-07/D18 resource economics | Benchmarks and source analysis exist. | Measured release profile, 10-BPS workload, fees/mass and reward consolidation budget. |
| RQ-10 history completeness | Pruned IBD and services evidence exists. | Explicit supported archive/pruned history guarantees and fail-closed recovery behavior. |
| RQ-16/17 Wallet acceptance/intent | Source-level adversarial findings are recorded. | Native Rust/selected-chain tests for conflicting spend acceptance and exact signed transaction vs user-confirmed intent. |
| RQ-18 mining launch distribution and pools | Source collection v6 checked 8 Dec: 84 unique external URLs; adds fair-launch/slow-start/ASIC-resistance case studies, current Zcash/on-chain slow-start references, a vendor-listed ASIC efficiency comparison, mining/security-budget and attack literature, KatPool/Braidpool/P2Pool implementation evidence, payout models and timestamped ASIC/rental/pool snapshots. Adds a first-order solo block-count variance model conditional on 10 BPS; it is not a DAG reward forecast. Conflicting market attribution remains explicit; no attack-capacity estimate is accepted. | Build synchronized raw ASIC/rental/pool time series; model Qaspa-specific DAA/GHOSTDAG attack and reorg economics; replace the Poisson baseline with native blue/red/mergeset/maturity reward-variance simulation before D07/D17/D18/G9. |
| RQ-19 public network bootstrap and routing resilience | Source collection v2 checked 8 Dec. Read-only code audit found inherited Kaspa Mainnet/Testnet genesis and DNS seeds, NetworkId/HRP/ports, and a P2P version handshake with no immutable Chain ID/genesis field; peer diversity is IP-prefix-only, peer-address provenance is not retained, non-public address admission is unqualified, and current network E2E is loopback/manual-seed. | Existing P0-03/G1 gap: reconcile fresh Qaspa genesis/Chain ID across P2P, RPC, addresses/signing, data paths and Qaspa-specific seeds; qualify cross-network rejection before address gossip/IBD, then collect multi-operator Testnet bootstrap/ASN/propagation evidence. No design selected by research. |

## 4. What agents should read before changing anything

1. Read this status board and the [Launch Readiness Checklist](LAUNCH_READINESS_CHECKLIST.md).
2. Read the relevant phase and D-items; use [Research Library](research/README.md) for evidence, not as a protocol specification.
3. Re-check the exact PR head and current workflow status. Never copy an old PASS from a different SHA.
4. Keep research-only work separate from implementation. RQ-18/RQ-19 create no new D-item, package, CI gate, pool implementation or network-infrastructure assignment.
5. Keep existing owners and scopes: C = protocol/consensus, W = wallet, N = mining/network, S = services, integration = cross-branch evidence. The product owner closes D07/D17/D18 and irreversible launch choices.

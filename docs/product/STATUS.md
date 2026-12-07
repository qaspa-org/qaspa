# Qaspa — current project status

**Snapshot:** 8 December 2026, refreshed after the latest PR-head/workflow query. This is a dated status board, not a live dashboard; re-check exact PR heads and workflow results before acting.

**Authority order:** [Product MVP](QASPA_MVP.md) and [Decision Register](DECISION_REGISTER.md) define accepted scope and decisions; [Launch Readiness Checklist](LAUNCH_READINESS_CHECKLIST.md) rolls up testnet/mainnet evidence; [Research Library](research/README.md) contains non-normative research. A research recommendation never overrides the accepted plan by itself.

## 1. Accepted direction — do not reopen without decision-changing evidence

| Area | Current accepted direction | Boundary / not yet approved |
|---|---|---|
| Release sequence | Stage B: transparent PQ payments, wallet recovery, mining rewards and services. Stage A: optional receiver unlinkability later on the same chain. | Stage A does not change released B consensus or relay. |
| PQ spending | ML-DSA-44 is the current implementation candidate and is used by Core #33. | Final public protocol, RNG/security review and release qualification remain G0/D03–D05. |
| PoW / network | Independent Qaspa network using the inherited kHeavyHash/GHOSTDAG direction. | No new PoW, merge-mining, checkpointing or permissioned mining is approved. |
| Fair launch | Open participation, reproducible public genesis, no hidden premine or privileged allocation. | Equal hashrate distribution is not guaranteed. Slow-start and whitelisting are not selected. |
| Mining mode | Solo-first for Stage B; pool accounting follows qualification of the PQ reward path (existing option C in OPEN_DECISIONS §6). | This is not yet a decision that public Mainnet should be solo-only. RQ-18 must inform the D17/G9 owner decision on pool availability and architecture. |
| UTXO commitment | Existing MuHash remains the current source/consensus baseline. | Hash-queue is the leading research candidate, not selected or integrated. Native comparison favours MuHash for measured RocksDB cost; independent crypto review and D19 remain open. |
| Wallet keys | Covered, independently backed random-key batches are the current implementation direction. | Deterministic/HD derivation is research only. Current 1,024-key inventory limit must be addressed or explicitly bounded before a public lifetime promise. |
| Stage A / optional work | Invoice privacy, sponsorship, ZK and broader scripting remain deferred or future research. | No new opcode, general activation framework or second wallet authority is approved. |

## 2. Active implementation PR snapshot

All refs below are exact heads observed at this snapshot. Open and Draft are not merged implementation. A workflow applies only to the exact head shown.

| PR | Exact head | State / current evidence | Remaining visible work |
|---|---|---|---|
| [#29 Sync](https://github.com/qaspa-org/qaspa/pull/29) | cd2dc8e458ea397428f09bccc2525523b9ab293d | Open, non-draft; currently reports mergeable=false against the moving master. Tests, ML-DSA E2E, Services API/Python/Explorer and Windows/TLS checks passed. | Upstream Sync Package Trial run 47922296914 is queued; its macOS TLS job is queued while the other jobs passed. Reconcile the base/mergeability and wait for the queued job before qualification/merge. |
| [#33 Core](https://github.com/qaspa-org/qaspa/pull/33) | e3a342455fc4011b9ba421f0c7760f6874d0da86 | Open Draft. Tests and PQ Core qualification passed at runs 47923978609 and 47923978977. | Candidate protocol and corpus still need final review/freeze and integration through the selected parent. |
| [#34 Mining](https://github.com/qaspa-org/qaspa/pull/34) | 672446ebf1cac3779ac2148a53867c5b387ecd35 | Open Draft; mergeable against Core #33 head e3a342455fc4011b9ba421f0c7760f6874d0da86. Previous H3 run 47915825074 passed only on old head af0289a5. | Exact-head Tests 47939638437, PQ qualification 47939638351 and Mining Network Baseline 47939638517 are still in progress. Lints job already failed at cargo clippy: bridge/tests/profile_binding.rs:631 (clippy::op_ref); fix and rerun are required. Prior cargo fmt issue was addressed; do not transfer old H3 PASS to new head. |
| [#35 Services](https://github.com/qaspa-org/qaspa/pull/35) | 3851a94b0b5d2a6e7bca39c8dd52f21db5511699 | Open Draft. Services API/Python/Explorer, live-chain qualification and PQ Core qualification passed at the listed exact-head runs. | General Tests run 47926508424 failed only at cargo fmt; final integration and review remain. |
| [#37 Wallet](https://github.com/qaspa-org/qaspa/pull/37) | ace796b999042a07418e616fc28dc4e6fa271c24 | Open Draft. H4 PASS is documented against the earlier Mining H3 artifact from head af0289a5, not the current Mining head. | Current Wallet qualification 47940875402, PQ Core qualification 47940875684 and Tests 47940875845 are in progress. Re-qualify H4 against the new exact-head H3 before treating the cross-PR handoff as current. |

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
| RQ-18 mining launch distribution and pools | Source collection v1 checked 8 Dec: primary PoW/pool specs plus timestamped ASIC/rental/pool market snapshots; no conclusion. | Build synchronized raw time series, compare attack/reorg economics and map pool share accounting to Qaspa DAG rewards before the D07/D17/D18 Mainnet decision. |

## 4. What agents should read before changing anything

1. Read this status board and the [Launch Readiness Checklist](LAUNCH_READINESS_CHECKLIST.md).
2. Read the relevant phase and D-items; use [Research Library](research/README.md) for evidence, not as a protocol specification.
3. Re-check the exact PR head and current workflow status. Never copy an old PASS from a different SHA.
4. Keep research-only work separate from implementation. RQ-18 creates no new D-item, package, CI gate or pool implementation assignment.
5. Keep existing owners and scopes: C = protocol/consensus, W = wallet, N = mining/network, S = services, integration = cross-branch evidence. The product owner closes D07/D17/D18 and irreversible launch choices.

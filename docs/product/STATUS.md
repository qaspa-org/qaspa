# Qaspa — current project status

**Snapshot:** 9 December 2026. Master source snapshot `f294ded87468b69edb025a2bca72f7e541f284b6` already includes Mining #34 (`d0412f4e`), Wallet #37 (`8956a469`) and Services #35 (`3504f693`). Sync #29 and Core #33 are merged. All follow-ups use master; never re-merge the original feature branches after squash. This is a dated snapshot, not a live dashboard. See [Remaining Work & Acceptance Ledger](REMAINING_WORK_LEDGER.md).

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

## 2. Current implementation and follow-up snapshot

| PR | Final producer source / merge | Evidence / remaining boundary |
|---|---|---|
| #34 Mining | `97a38771` / `d0412f4e` | H3 PASS; physical ASIC, full-depth node IBD/pruning/archive and public launch remain separate. |
| #37 Wallet | `bf43457d` / `8956a469` | Wallet Stage B/H4 and supplement PASS; residual qualification in #58. |
| #35 Services | `d41d5f26` / `3504f693` | H5_JOIN=PASS, sibling mode; G7/G8/G9 follow-up in #55. |

Mining #34 `97a38771` / H3 [48224576042](https://github.com/qaspa-org/qaspa/actions/runs/48224576042); Wallet #37 `bf43457d` / H4 and supplement [48307677962](https://github.com/qaspa-org/qaspa/actions/runs/48307677962); Services #35 `d41d5f26` / H5 [48313247332](https://github.com/qaspa-org/qaspa/actions/runs/48313247332). The actual H5 job 148335904577 logged H5_JOIN=PASS in sibling mode against those H3/H4 runs; Chromium 7 passed, zero skipped/failed/flaky. Wallet H4 artifact 16290807481 has GitHub-reported SHA-256 7052ba6d4695d785e35dbf30f7975e1587c772a6321ceb587dbc3adb2e8e08c9. This is recorded producer-source evidence, not a new independent download/hash verification or a combined master receipt.

[Wallet #58](https://github.com/qaspa-org/qaspa/pull/58) (`mvp/wallet-recovery`, initial head `09ef27e3`) owns residual W3–W5/G4 tests and narrow Wallet fixes. [Services #55](https://github.com/qaspa-org/qaspa/pull/55) (`mvp/services-recovery`, observed head `839c45ad`) owns service-side G7/G8/G9, including integrated three-node E2E, recovery, release bundle and runbook. Both are Draft; base master. Neither owns independent public identity, full-depth node pruning, physical ASIC, public economics or release authorization. No second wallet/backend, signer, ledger or duplicate service PR.

Combined master runs [H3 48314187874](https://github.com/qaspa-org/qaspa/actions/runs/48314187874), [H4 48314188004](https://github.com/qaspa-org/qaspa/actions/runs/48314188004), [H5 48314188071](https://github.com/qaspa-org/qaspa/actions/runs/48314188071) and Tests 48314187882 were in progress at this snapshot. Do not promote sibling evidence or a pending run into combined PASS. Package Trial failed on the final #37 and #35 heads (48307677967, 48313247521); retain those failures until explicitly reconciled.

**Do not infer:** a merged feature or passing subsystem receipt is not Public Testnet/Mainnet readiness. G0–G9 and owner decisions still govern. Other open PRs retain their own scopes; do not wholesale import them.

## 3. Research status

| Research | Current status | What remains |
|---|---|---|
| RQ-01 UTXO commitment | Engineering comparison and native experimental evidence are complete enough for a decision package. | Owner decision on state-security claim/commitment; independent qualified crypto review; production implementation only after selection. |
| RQ-02/03/08/09/14 protocol and PQ claims | Source audits and candidate protocol work exist. | Final public bytes, allowed money classes, RNG/security review and exact G0 qualification. |
| RQ-06/13/15 wallet recovery and inventory | Covered random-key inventory and recovery merged in #37; current inventory is capped at 1,024. | Residual #58 qualification and explicit public wallet lifetime/backup promise. |
| RQ-07/D18 resource economics | Benchmarks and source analysis exist. | Measured release profile, 10-BPS workload, fees/mass and reward consolidation budget. |
| RQ-10 history completeness | Pruned IBD and services evidence exists. | Explicit supported archive/pruned history guarantees and fail-closed recovery behavior. |
| RQ-16/17 Wallet acceptance/intent | Selected-chain acceptance and conflicting-reorg tests are in merged #37; final source H4 PASS. | Preserve exact signed transaction vs confirmed intent; finish residual recovery cases in #58. |
| RQ-18 mining launch distribution and pools | Source collection v10 checked 8 Dec: adds direct FAW, propagation-delay FAW, EFAW/eclipse interaction and pool-retaliation research to the miner fairness/churn, electricity-shock, Stratum/JDP, reward-sharing, FWAP and kHeavyHash rental evidence. Current-master blue/red/non-DAA reward and 1,000-DAA maturity audit remains source-level only. No launch/pool/payout design selected. | Build synchronized raw ASIC/rental/pool time series; model Qaspa-specific DAA/GHOSTDAG attack and reorg economics; replace the Poisson baseline with native blue/red/mergeset/maturity reward-variance simulation before D07/D17/D18/G9. |
| RQ-19 public network bootstrap and routing resilience | Source collection v6 checked 8 Dec, before #34/#35/#37 merges; public independent identity/bootstrap qualification remains open. Current source still inherits Kaspa genesis/seeds/network identity; the P2P VersionMessage has no separate immutable Qaspa Chain ID/genesis field. | Critical existing P0-03/G1 work: implement fresh Qaspa identity/Genesis, bind P2P/RPC/address/signing/data paths/bridge/services, use Qaspa-specific seeds, and qualify cross-network rejection before gossip/IBD/relay; then collect multi-operator Testnet bootstrap/ASN/propagation evidence. RQ-19 does not select a seed operator or new trust infrastructure. |

## 4. What agents should read before changing anything

1. Read this status board, the [Remaining Work & Acceptance Ledger](REMAINING_WORK_LEDGER.md) and the [Launch Readiness Checklist](LAUNCH_READINESS_CHECKLIST.md).
2. Read the relevant phase and D-items; use [Research Library](research/README.md) for evidence, not as a protocol specification.
3. Re-check the exact PR head and current workflow status. Never copy an old PASS from a different SHA.
4. Keep research-only work separate from implementation. RQ-18/RQ-19 create no new D-item, package, CI gate, pool implementation or network-infrastructure assignment.
5. Keep existing owners and scopes: C = protocol/consensus, W = wallet, N = mining/network, S = services, integration = cross-branch evidence. The product owner closes D07/D17/D18 and irreversible launch choices.

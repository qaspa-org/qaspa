# Qaspa — current project status

**Snapshot:** 8 December 2026. **Code baseline:** `cc6c26cdac4b94893aa173c37cde4cf9a4d49e56` (the commits in this documentation refresh after that code baseline are docs-only). Sync #29 and Core #33 are merged. Open Stage B candidates are Mining #34, Services #35 and Wallet #37. Their branch bases remain at `ae341d77`; master has since received documentation-only updates, so reconcile/recheck before merging. This is a dated status board, not a live dashboard; re-check exact heads and workflows before acting. Queued/in-progress/failed/skipped are not PASS.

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
| [#29 Sync](https://github.com/qaspa-org/qaspa/pull/29) | Merged 8 Dec. Upstream Sync is now part of master; do not treat it as an open PR. |
| [#33 Core](https://github.com/qaspa-org/qaspa/pull/33) | Merged 8 Dec. The PQ Payment v1 candidate spec and reference corpus are in master; public freeze/review/qualification remain separate. |

**Open Stage B candidates — exact-head snapshot**

| PR | Exact head | State | Exact checks / remaining work |
|---|---|---|---|
| [#34 Mining](https://github.com/qaspa-org/qaspa/pull/34) | `27ea2316ae354b98570e910aa986eac87d793b36` | Open, non-draft; GitHub currently reports `mergeable=false`. No independent APPROVED review recorded. | Mining Network Baseline 48077578698 and PQ Core qualification 48077578600 are in progress; Tests 48077578467 and ML-DSA E2E 48077578454 are queued; Upstream Sync Package Trial 48077578647 is in progress. No complete exact-head PASS yet. Latest commit tightens H3 handoff by validating receipt hash, node-data manifest and profile marker. |
| [#35 Services](https://github.com/qaspa-org/qaspa/pull/35) | `a5ce161aa0ae472a3185c00aea639c3f520ab0a8` | Open Draft; GitHub currently reports `mergeable=false`. Latest review disposition remains CHANGES_REQUESTED from earlier head `7be8d53e`. | Tests 48049293787, PQ Core 48049294222, ML-DSA E2E 48049293843, Services live-chain/H5 join 48049293770, API 48049293753, Explorer 48049293878, Python 48049294015 and Upstream Sync Package Trial 48049293827 all PASS. H5_JOIN=PASS is scoped evidence, not merge approval. Still resolve fail-closed combined-workflow behavior (`NOT_RUN` must not appear as success and must use the intended same-checkout qualification) and the forwarded-client-IP/rate-limit trust issue before merge. |
| [#37 Wallet](https://github.com/qaspa-org/qaspa/pull/37) | `ef9447d9f878c1b2f5b8b70edc188c4246cbbd67` | Open, non-draft; GitHub currently reports `mergeable=false`; current-head review is CHANGES_REQUESTED. | Tests 48047112374, Wallet Stage B/H4 48047112333, PQ Core 48047112438 and Upstream Sync Package Trial 48047112349 all PASS. Two material review findings remain: conflicting reorg can leave a false `Accepted` state without proof that the exact txID was accepted; backup export has a check-then-publish/no-clobber and temporary-path symlink race. Add selected-chain two-branch regression and atomic no-follow/no-replace backup tests before merge. |

**Other open drafts:** [#18 upstream synchronization plan](https://github.com/qaspa-org/qaspa/pull/18), [#23 upstream spin/hash-package trial](https://github.com/qaspa-org/qaspa/pull/23), [#20 API/secret hardening](https://github.com/qaspa-org/qaspa/pull/20), and [#19 deferred Stage A receive proposal](https://github.com/qaspa-org/qaspa/pull/19). They are separate scopes; do not merge them wholesale or treat them as Stage B E2E completion.

**Do not infer:** a merged Sync/Core base, passing subsystem workflow, H3/H4/H5 receipt or mergeable GitHub state is not Public Testnet-ready or Mainnet-ready. The full chain identity, current-head review, integrated money path and release gates still govern.
## 3. Research status

| Research | Current status | What remains |
|---|---|---|
| RQ-01 UTXO commitment | Engineering comparison and native experimental evidence are complete enough for a decision package. | Owner decision on state-security claim/commitment; independent qualified crypto review; production implementation only after selection. |
| RQ-02/03/08/09/14 protocol and PQ claims | Source audits and candidate protocol work exist. | Final public bytes, allowed money classes, RNG/security review and exact G0 qualification. |
| RQ-06/13/15 wallet recovery and inventory | W1/W2/H4 evidence has advanced; current key inventory is capped at 1,024. | Final Wallet CI/review, RQ-16/17 native negative qualification, and an explicit public wallet lifetime/backup promise. |
| RQ-07/D18 resource economics | Benchmarks and source analysis exist. | Measured release profile, 10-BPS workload, fees/mass and reward consolidation budget. |
| RQ-10 history completeness | Pruned IBD and services evidence exists. | Explicit supported archive/pruned history guarantees and fail-closed recovery behavior. |
| RQ-16/17 Wallet acceptance/intent | Source-level adversarial findings are recorded. | Native Rust/selected-chain tests for conflicting spend acceptance and exact signed transaction vs user-confirmed intent. |
| RQ-18 mining launch distribution and pools | Source collection v9 checked 8 Dec: adds 2026 miner fairness/churn and electricity-shock studies, Stratum Mining vs Job Declaration distinction, formal pool reward-sharing and protection-racket/withholding research, plus a timestamped kHeavyHash rental snapshot. Current-master blue/red/non-DAA reward and 1,000-DAA maturity audit remains source-level only. No launch/pool/payout design selected. | Build synchronized raw ASIC/rental/pool time series; model Qaspa-specific DAA/GHOSTDAG attack and reorg economics; replace the Poisson baseline with native blue/red/mergeset/maturity reward-variance simulation before D07/D17/D18/G9. |
| RQ-19 public network bootstrap and routing resilience | Source collection v6 checked 8 Dec: current master `cc6c26c` and active Mining #34 (`27ea2316`), Services #35 (`a5ce161a`) and Wallet #37 (`ef9447d9`) have identical audited identity/bootstrap code blobs. Mainnet still inherits Kaspa genesis/seeds/network ID; `pq_chain_id` is `None`; P2P VersionMessage contains only a network string. | Existing P0-03/G1 gap: reconcile fresh Qaspa genesis/Chain ID across P2P, RPC, addresses/signing, data paths and Qaspa-specific seeds; qualify cross-network rejection before address gossip/IBD, then collect multi-operator Testnet bootstrap/ASN/propagation evidence. No design selected by research. |

## 4. What agents should read before changing anything

1. Read this status board and the [Launch Readiness Checklist](LAUNCH_READINESS_CHECKLIST.md).
2. Read the relevant phase and D-items; use [Research Library](research/README.md) for evidence, not as a protocol specification.
3. Re-check the exact PR head and current workflow status. Never copy an old PASS from a different SHA.
4. Keep research-only work separate from implementation. RQ-18/RQ-19 create no new D-item, package, CI gate, pool implementation or network-infrastructure assignment.
5. Keep existing owners and scopes: C = protocol/consensus, W = wallet, N = mining/network, S = services, integration = cross-branch evidence. The product owner closes D07/D17/D18 and irreversible launch choices.

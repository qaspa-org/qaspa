# Qaspa — current project status

**Snapshot:** 9 December 2026, checked at 16:49 EET (14:49 UTC). Master source snapshot `f294ded87468b69edb025a2bca72f7e541f284b6` already includes Mining #34 (`d0412f4e`), Wallet #37 (`8956a469`) and Services #35 (`3504f693`). Sync #29 and Core #33 are merged. All follow-ups use master; never re-merge the original feature branches after squash. This is a dated snapshot, not a live dashboard. See [Remaining Work & Acceptance Ledger](REMAINING_WORK_LEDGER.md).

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

**Owner-directed handoff:** Artem (`artemrootman`) continues Wallet in #58 and Services in #55. The merged PRs remain the accepted implementation baseline; remaining qualification is listed separately.

| PR | State | Branch / base | Current purpose |
|---|---|---|---|
| [#34 Mining](https://github.com/qaspa-org/qaspa/pull/34) | Merged | Original branch retained as history | Mining delivery in master; remaining N-owned gates stay with N/C. |
| [#37 Wallet](https://github.com/qaspa-org/qaspa/pull/37) | Merged | Original branch retained as history | Wallet delivery in master; follow-up is #58. |
| [#35 Services](https://github.com/qaspa-org/qaspa/pull/35) | Merged | Original branch retained as history | Services delivery in master; follow-up is #55. |
| [#58 Wallet Recovery](https://github.com/qaspa-org/qaspa/pull/58) | Draft | `mvp/wallet-recovery` → `master` | W3–W5 / P1-04–P1-08 / G4 residual acceptance. |
| [#55 Services Recovery](https://github.com/qaspa-org/qaspa/pull/55) | Draft | `mvp/services-recovery` → `master` | Remaining original Services acceptance plus G7/G8/G9. |
| [#59 Documentation](https://github.com/qaspa-org/qaspa/pull/59) | Open | `docs/stage-b-post-merge-recovery` → `master` | This routing/status reconciliation; integration owns merge timing. |

All three open branches contain the checked master source. Their compare results are respectively #58 **1 ahead / 0 behind**, #55 **164 ahead / 0 behind**, and #59 **0 behind**. The #55 commit count includes preserved ancestry; its actual standalone diff is 33 Services/workflow paths, not a second import of #35.

| PR | Final producer source / merge | Evidence / remaining boundary |
|---|---|---|
| #34 Mining | `97a38771` / `d0412f4e` | H3 PASS; physical ASIC, full-depth node IBD/pruning/archive and public launch remain separate. |
| #37 Wallet | `bf43457d` / `8956a469` | Wallet Stage B/H4 and supplement PASS; residual qualification in #58. |
| #35 Services | `d41d5f26` / `3504f693` | H5_JOIN=PASS, sibling mode; G7/G8/G9 follow-up in #55. |

Mining #34 `97a38771` / H3 [48224576042](https://github.com/qaspa-org/qaspa/actions/runs/48224576042); Wallet #37 `bf43457d` / H4 and supplement [48307677962](https://github.com/qaspa-org/qaspa/actions/runs/48307677962); Services #35 `d41d5f26` / H5 [48313247332](https://github.com/qaspa-org/qaspa/actions/runs/48313247332). The actual H5 job 148335904577 logged H5_JOIN=PASS in sibling mode against those H3/H4 runs; Chromium 7 passed, zero skipped/failed/flaky. Wallet H4 artifact 16290807481 has GitHub-reported SHA-256 7052ba6d4695d785e35dbf30f7975e1587c772a6321ceb587dbc3adb2e8e08c9. This is recorded producer-source evidence, not a new independent download/hash verification or a combined master receipt.

[Wallet #58](https://github.com/qaspa-org/qaspa/pull/58) (`mvp/wallet-recovery`, observed head `09ef27e3`) is assigned to **Artem (`artemrootman`), W**, for residual W3–W5/G4 qualification and narrow Wallet fixes. [Services #55](https://github.com/qaspa-org/qaspa/pull/55) (`mvp/services-recovery`, observed head `e469c7a2`) is assigned to **Artem (`artemrootman`), S**, for the remaining original P3-01–P3-05 acceptance together with the already assigned service-side G7/G8/G9 recovery, integrated E2E, release bundle and runbook. Both are Draft and target master; at this snapshot both contain master `f294ded8` with zero commits behind. This is one Services continuation, not a reason to create a third Services PR. Wallet implementation stays in #58. Independent public identity, full-depth node pruning, physical ASIC, public economics and release authorization retain their C/N/owner boundaries.

### Qualification at this snapshot

| Source / check | Observed result | Claim allowed |
|---|---|---|
| Master `f294ded8`, [H3 48314187874](https://github.com/qaspa-org/qaspa/actions/runs/48314187874) | Workflow completed / success | H3 workflow success; this handoff did not independently re-audit its artifact. |
| Same master, [H4 48314188004](https://github.com/qaspa-org/qaspa/actions/runs/48314188004) | Failed at the final H3 source check | Native 246 tests, two focused groups of 6 and the CLI rehearsal passed; the inner `h4.sh` compares master H3 to merged #34 unconditionally. No qualified H4 receipt or supplement. Wallet #58 owns the mode-aware harness fix. |
| Same master, [H5 48314188071](https://github.com/qaspa-org/qaspa/actions/runs/48314188071) | Failed closed: H5_JOIN=NOT_RUN because exact-source H4 is missing | Independent Services rehearsal/browser 7/7 passed; combined H5 is not qualified. This failure adds no separate Services implementation defect. |
| Same master, [Tests 48314187882](https://github.com/qaspa-org/qaspa/actions/runs/48314187882) | Workflow completed / success | General tests success only; combined qualification remains open. |
| Wallet #58 `09ef27e3`, [Stage B 48323562595](https://github.com/qaspa-org/qaspa/actions/runs/48323562595) | In progress; new CLI assertions unqualified | Implemented is not yet Qualified. |
| Services #55 `839c45ad`, [preflight job 148367927045](https://github.com/qaspa-org/qaspa/actions/runs/48322322369/job/148367927045) | Actions reports success, but the actual log says **46 tests, 1 failure** | Not PASS. Fix the negative fixture and preserve test exit status through both `unittest`/`pytest` pipelines in `services-python.yml`. |
| Same #55, [live-chain job 148368146400](https://github.com/qaspa-org/qaspa/actions/runs/48322322247/job/148368146400) | Failed at the wrong-Genesis diagnostic assertion; H5 step skipped | The indexer refused the stored/configured Genesis mismatch; the harness expected an older message. Correct that specific oracle and retain DB/cursor and endpoint-identity checks. |
| Same historical #55 source `839c45ad`, [integrated job 148368146945](https://github.com/qaspa-org/qaspa/actions/runs/48322322247/job/148368146945) | Cancelled | No final G8 receipt. |
| Same historical #55 source `839c45ad`, [release bundle 48322322418](https://github.com/qaspa-org/qaspa/actions/runs/48322322418) | Build A/B succeeded; comparison and clean install failed | Compare rejected unexplained `kaspad`/`stratum-bridge` binary differences. Clean install failed on the node/REST reward-tail comparison; G9 remains unqualified. |

Services #55 advanced to `e469c7a2` while this handoff was published. Its only source delta is `services/release-bundle/rehearse.sh` (+8/−2): compare node/REST balances at the selected-chain boundary after node recovery. This addresses the old clean-install failure by source inspection only. New [live-chain 48328408180](https://github.com/qaspa-org/qaspa/actions/runs/48328408180), [Python 48328408296](https://github.com/qaspa-org/qaspa/actions/runs/48328408296) and [bundle 48328408537](https://github.com/qaspa-org/qaspa/actions/runs/48328408537) checks are pending; the preflight fixture, lost test exit status, Genesis oracle and unexplained reproducibility differences remain open. The old clean-install log did confirm `UNTRUSTED_HARNESS=REJECTED_BEFORE_EXECUTION`; this is limited evidence for that negative case, not a passing installation.

Services #55 has six unresolved review threads at this snapshot: five earlier findings have source corrections awaiting runtime receipts; the current preflight fixture finding still requires a fix. Its Python job also loses failing test exit status through `tee`. Resolve findings against actual tests on the corrected SHA, not merely the workflow badge. The existing [bundle coverage map](https://github.com/qaspa-org/qaspa/blob/839c45ad7ccaf2ea5191c4642b1b97083d14d6fa/services/release-bundle/EVIDENCE.md) records remaining installed-bundle browser/demo, live source replacement/lagging/pruned-history, explicit browser reload and independent operator evidence; source-build or simulated cases do not substitute for them.

Wallet #58 must first align the final H3 provenance check in `wallet/e2e/h4.sh` with the existing wrapper contract: explicit `H4_MINING_COMMIT` in combined mode, current producer PR head in sibling mode, preserving all mismatch/artifact checks. Master H4 compared `f294ded8` to merged #34 `97a38771` despite the successful money-path assertions. Then qualify node-accepted/lost-acknowledgement recovery separately from the existing held-before-node fault, map the remaining W3/W4 matrix to existing tests, then produce final native/CLI/H3→H4 receipts. Watch/reconnect, v2 migration and direct-send conflicting-reorg regressions already exist; preserve them instead of assigning their implementation again. See [Wallet Goal](execution/WALLET_GOAL.md) and [Services Goal](execution/SERVICES_GOAL.md) for the current dispatch.

Package Trial failed on the final #37 and #35 sources ([48307677967](https://github.com/qaspa-org/qaspa/actions/runs/48307677967), [48313247521](https://github.com/qaspa-org/qaspa/actions/runs/48313247521)); those failures are retained until explicitly reconciled.

**Documentation integration:** the master H4/H5 runs are now terminal, so they no longer hold the documentation merge. #59 can merge after its documentation review and applicable repository checks. Bring the resulting master documentation into #55/#58 through ordinary merges, preserving collaborator commits. Every run remains evidence for its recorded source; new combined qualification follows the Wallet harness correction. No rebase, force push or replay of merged feature branches.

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

# Qaspa — current project status

**26 December 2026 · Public Testnet target.** [ML-DSA-87 per input and QuHash from fresh genesis](execution/TESTNET_87_QUHASH.md) supersede the 44/MuHash public target. At `4f119ef76` the payment path and state still use 44/MuHash. Signed payload integration landed in `41201dfa1`. Reuse its behavior and requalify it on the new profile. The owner selected [the complete implementation through private E2E](execution/testnet-87/GOAL.ru.md) in one assignment. Qualification results and public launch authorization remain outstanding.

**Historical snapshot · 21 December 2026.** [#90](https://github.com/qaspa-org/qaspa/pull/90) merged. The MuHash candidate exists. [#93](https://github.com/qaspa-org/qaspa/pull/93) still needs [integration with the node and Services](PRELAUNCH_IMPLEMENTATION_PLAN.md#integrating-pr-93-after-pr-90). See [remaining launch work](LAUNCH_READINESS_CHECKLIST.md#work-remaining-after-pr-90) and the [final Testnet decision](LAUNCH_READINESS_CHECKLIST.md#final-testnet-decision). [#96](https://github.com/qaspa-org/qaspa/pull/96) delivered the [wallet plan](execution/PQ_ROOT_WALLET_PLAN.md#40-first-delivery-and-review-order). Its implementation and [emission review](execution/MAINNET_SLOW_START_PLAN.md) belong to Mainnet.

**Earlier source snapshot.** 9 December 2026, 16:49 EET (14:49 UTC). Master `f294ded87468b69edb025a2bca72f7e541f284b6` already includes Mining #34 (`d0412f4e`), Wallet #37 (`8956a469`) and Services #35 (`3504f693`). Sync #29 and Core #33 are merged. All follow-ups use master. Never re-merge the original feature branches after squash. See [Remaining Work & Acceptance Ledger](REMAINING_WORK_LEDGER.md).

**20 December 2026 update.** See the [launch decisions](OPEN_DECISIONS.md#launch-decisions-of-20-december-2026) and [Testnet evidence from #90](#testnet-evidence-from-pr-90). The [pilot receipt](#closed-shared-pilot--integration-receipt) and older tables retain their original dates and profiles.

**PR #90 implementation update, 20 December.** The [plan at that time](PRELAUNCH_IMPLEMENTATION_PLAN.md) replaced both T32 candidates with an independent MuHash qualification profile, `pq-testnet-2`. The pilot remains unchanged. Check the current head, exact tests, combined recovery and real deployment evidence separately. Earlier results apply only to their recorded profiles.

**Authority order:** [Product MVP](QASPA_MVP.md) and [Decision Register](DECISION_REGISTER.md) define accepted scope and decisions; [Launch Readiness Checklist](LAUNCH_READINESS_CHECKLIST.md) rolls up testnet/mainnet evidence; [Research Library](research/README.md) contains non-normative research. A research recommendation never overrides the accepted plan by itself.

**Owner-directed increment, 13 December 2026 — implementation/qualification in progress:**
signed native payload under existing resource limits and archival retention for
project launch/reference nodes are selected in the [MVP](QASPA_MVP.md) and
[Core plan](execution/CORE_FOUNDATION.md#owner-approved-payload-increment--13-december-2026).
The candidate advertises admission revision 2 while keeping signing format v1,
Chain ID, genesis and historical valid bytes. The running pilot is not deployed
or reset by this work. Exact candidate checks and archive rollout/restore
evidence remain separate from all historical receipts below.

## 1. Accepted direction — do not reopen without decision-changing evidence

| Area | Current accepted direction | Boundary / not yet approved |
|---|---|---|
| Release sequence | Stage B: transparent PQ payments, wallet recovery, mining rewards and services. Stage A: optional receiver unlinkability later on the same chain. | Stage A does not change released B consensus or relay. |
| PQ spending | First public Testnet and Mainnet target ML-DSA-87 per input. [Groups deferred after MVP (#122)](https://github.com/qaspa-org/qaspa/blob/599f9300a203504e8d596cfb6d10815f7289bc50/docs/product/research/AUTHORIZATION_MODEL_AND_DEFAULT_SUITE_2026-12-18.md#owner-decision--20-december-2026--signature-groups-deferred), closing #137's group-timing question. | Groups are required for neither Testnet nor first monetary Mainnet; no activation or future delivery commitment. Freeze and qualify the per-input format. |
| PoW / network | Independent Qaspa network using the inherited kHeavyHash/GHOSTDAG direction. | No new PoW, merge-mining, checkpointing or permissioned mining is approved. |
| Fair launch | Open participation, reproducible genesis and no premine or privileged allocation. The working monetary baseline is recorded in [D07](DECISION_REGISTER.md#d07--monetary-parameters-and-all-reward-paths). | Review and qualification before freeze remain open. No permanent minimum issuance. Testnet emission is unchanged. Equal hashrate is not guaranteed and whitelisting is not selected. |
| Mining mode | Solo-first for Stage B; pool accounting follows qualification of the PQ reward path (existing option C in OPEN_DECISIONS §6). | This is not yet a decision that public Mainnet should be solo-only. RQ-18 informs the D07/D17/G9 owner decision on mining/pool architecture; RQ-19 informs the existing network-readiness evidence. |
| UTXO commitment | First public Testnet targets QuHash from genesis. Qualification is open. T32 is research only. | QuHash is the preferred candidate for evaluation. Mainnet selection and D19 remain open. |
| Wallet keys | Use covered random key batches for Testnet. Qualify [24-word root recovery](execution/PQ_ROOT_WALLET_PLAN.md) before Mainnet. | Keep older random keys and backups usable. Bound and measure recovery and operation capacity. |
| Stage A / optional work | Invoice privacy, sponsorship, ZK and broader scripting remain deferred or future research. | No new opcode, general activation framework or second wallet authority is approved. |

## 2. Current implementation and follow-up snapshot

**Owner-directed handoff:** Artem (`artemrootman`) continues Wallet in #58 and Services in #55. The merged PRs remain the accepted implementation baseline; remaining qualification is listed separately.

### Testnet evidence from PR 90

The [merge source](https://github.com/qaspa-org/qaspa/commit/d3bfb8c6597569d40de74561051723d3ad2cb947) is `d3bfb8c6597569d40de74561051723d3ad2cb947`. On 21 December, 35/35 checks were successful on that revision. The [current source reviewed for planning](https://github.com/qaspa-org/qaspa/commit/10a601ebca1e42fdcd059fd3842141367a61e621) also includes #140, #142 and #143. Keep the receipts below attributed to the merge source.

| Evidence on the merged revision | Remaining boundary |
|---|---|
| [Public candidate PoW, maturity, peer relay and persisted spend](https://github.com/qaspa-org/qaspa/actions/runs/50642651839/job/156285976912) on MuHash `pq-testnet-2` | Check final mining capacity, genesis parameters, public seeds, independent operators, wrong-network rejection and routes. |
| [Full-depth recovery](https://github.com/qaspa-org/qaspa/actions/runs/50642651839/job/156285976909) and [36,000-payment workload](https://github.com/qaspa-org/qaspa/actions/runs/50642651839/job/156285976889) | Controlled profile and direct-signer load. The public deployment, full native history and actual recovery still require evidence. |
| [Mining H3](https://github.com/qaspa-org/qaspa/actions/runs/50642651839) → [Wallet H4 and supplement](https://github.com/qaspa-org/qaspa/actions/runs/50642651903/job/156266086877) → [Services H5](https://github.com/qaspa-org/qaspa/actions/runs/50642651847/job/156561625643) on the same source. H5 passed on attempt 2 after a producer wait timed out. | Requalify the changed admission contract and public release configuration together. |
| [Bundle, clean install and pilot upgrade](https://github.com/qaspa-org/qaspa/actions/runs/50642651843) | Prepare the actual Testnet package and non-author runbook rehearsal. |

**Historical draft evidence.** The next table predates the MuHash integration. Its T32, profile and pending combined-run notes apply only to the old draft.

On 20 December 2026, [draft #90](https://github.com/qaspa-org/qaspa/pull/90) at `2985c982ce27937e74a0f509d73a0b0e0cab8a5b` had 44 successful checks out of 44 and conflicted with master `fc86494d8010ef9609e541f8e27a442bf041043a`. The evidence spans different profiles. The earlier [combined run on master](research/README.md) covered a different revision. Keep these results and rerun the affected scenarios on the integrated MuHash release candidate.

| Area | Implemented and exercised | Remaining release work |
|---|---|---|
| G0/G1 identity | The [unfunded genesis and Chain ID](https://github.com/qaspa-org/qaspa/blob/2985c982ce27937e74a0f509d73a0b0e0cab8a5b/consensus/core/src/config/genesis.rs#L100-L144) have [independent vectors](https://github.com/qaspa-org/qaspa/blob/2985c982ce27937e74a0f509d73a0b0e0cab8a5b/testing/fixtures/pq_genesis_reference.py#L31-L35). The [profile](https://github.com/qaspa-org/qaspa/blob/2985c982ce27937e74a0f509d73a0b0e0cab8a5b/consensus/core/src/config/params.rs#L887-L902) uses 10 BPS and no inherited DNS seeds. | The genesis root and `pq-testnet-1` rules both use T32. Reuse the profile machinery under P0-03, bind the MuHash manifest and regenerate and verify its vectors across consumers. Avoid reinterpreting an existing identity or database. |
| G1/G7 peers | The [handshake name](https://github.com/qaspa-org/qaspa/blob/2985c982ce27937e74a0f509d73a0b0e0cab8a5b/consensus/core/src/config/params.rs#L436-L441) includes the full Chain ID and genesis hash. [Peers must match it](https://github.com/qaspa-org/qaspa/blob/2985c982ce27937e74a0f509d73a0b0e0cab8a5b/protocol/flows/src/flow_context.rs#L733-L736). The [wire test](https://github.com/qaspa-org/qaspa/blob/2985c982ce27937e74a0f509d73a0b0e0cab8a5b/testing/integration/src/pq_identity_tests.rs#L101-L175) [passed](https://github.com/qaspa-org/qaspa/actions/runs/49453384955/job/152232192228) on controlled devnet for mismatches, inherited network names and valid reconnect. | The seed list is empty. Qualify Qaspa discovery, bidirectional rejection against the other networks before gossip, IBD or relay, and independent operators and routes. |
| G4/G5 payments | [Public-rule test](https://github.com/qaspa-org/qaspa/actions/runs/49453384955/job/152265960390) passed at 1,006 blocks with 1,000 DAA maturity, relay, reopen and two payments. [Wallet](https://github.com/qaspa-org/qaspa/actions/runs/49453384977/job/152232193126) spent a mature reward, resumed original bytes, restored a stale backup and spent again. | Exercise these on the operational profile with the approved payload and archive scope. Keep physical ASIC qualification separate. |
| G7 recovery and load | Separate full-depth runs passed on [MuHash devnet](https://github.com/qaspa-org/qaspa/actions/runs/49453384955/job/152265960498) and [T32 devnet](https://github.com/qaspa-org/qaspa/actions/runs/49453384955/job/152265960413), including fresh-node sync, restart and spend. The [36,000-payment hour](https://github.com/qaspa-org/qaspa/actions/runs/49453384955/job/152265960465) used T32 with a direct signer. | Qualify the selected profile, independently hosted archives and actual network paths. Keep node load separate from wallet throughput. |
| G8/G9 integration | [Integrated recovery](https://github.com/qaspa-org/qaspa/actions/runs/49453384943/job/152232192570), [clean install](https://github.com/qaspa-org/qaspa/actions/runs/49453384841/job/152239672252) and [pilot upgrade](https://github.com/qaspa-org/qaspa/actions/runs/49453384841/job/152239672403) passed. The wallet H4 and [Services H5](https://github.com/qaspa-org/qaspa/actions/runs/49453384943/job/152232191922) handoffs used sibling mode. | H4 used Mining run `48224576042`. H5 used H4 run `48307677962`. Complete H3 → H4 with supplement → H5 on a single release revision and profile. The [operator rehearsal](https://github.com/qaspa-org/qaspa/blob/1cbc0f207fa3e6c06b437e596c4c39428b1132ed/services/release-bundle/RUNBOOK_PASS.md#L93-L103) used another bundle and recorded defects. A non-author must execute the release runbook. |

### Operator and services diagnostics — 20 December 2026

Plan: [doctor command](execution/DOCTOR_COMMAND_TECH_PLAN.md). Contract `qaspa.doctor.v1`: [schema and shared fixtures](contracts/doctor.v1/README.md).

| Stage | State | What it gives the operator |
|---|---|---|
| D0a | merged, [#135](https://github.com/qaspa-org/qaspa/pull/135) | A failed or stuck `systemctl` or port read is unknown, never "absent": install and `bridge setup` refuse instead of proceeding. |
| D0 | merged, [#136](https://github.com/qaspa-org/qaspa/pull/136) | `qaspa-operator doctor`: node checks, one verdict and exit code (0/10/11/12), a next action with its runbook section; `status` and `doctor` share one collector bounded to 15 s. |
| D1 | merged, [#139](https://github.com/qaspa-org/qaspa/pull/139) | Node + Bridge checks; installed fit scenarios: Bridge not set up, foreign unit, with and without sudo, stopped Bridge, node killed and restarted. |
| D2 | open, [#141](https://github.com/qaspa-org/qaspa/pull/141) | `pilot.sh doctor` and the RUNBOOK `doctor` step on the one services report that `pilot.sh status` prints. |
| D3 | merged, [#142](https://github.com/qaspa-org/qaspa/pull/142) | The Diagnose button on the Cockpit page shows the helper's result. |

NOT RUN: the manual acceptance by an operator who did not write the code (plan §6, `operator/fit/DOCTOR_ACCEPTANCE.md`), and the disk-full and foreign-chain scenarios on an installed host (unit tests only).

### Closed shared pilot — integration receipt

**C/N checkpoint — 10 December 2026.** [Mining #62](https://github.com/qaspa-org/qaspa/pull/62) is merged and its controlled-profile software continuation is qualified on source `717eea28fafb6667d2a5da6422e4e8f426d4f728`, merged at `0df51edea5844c8e739e3ff16fd417c76a122080`. The completed [full-depth run 48405850236](https://github.com/qaspa-org/qaspa/actions/runs/48405850236/job/148715457789) executed one exact test: **1 passed, 0 failed, 0 ignored**, using 1,512,200 real-PoW blocks and unchanged pruning/finality depths. Source, archive/pruned comparison, fresh-peer IBD, cursor traversal, persisted reopen, recovered-reward spend and independently verified artifact hashes are recorded in [Mining receipt §46](execution/MINING_NETWORK_RECEIPT.md#46-mining-software-continuation-qualified-through-full-depth-recovery--10-december-2026).

**Pilot #65 full-depth qualification — PASS and merged.** The [persistent launcher](../../testnet/pilot/README.md) provides three nodes and two competing miners by default, with an optional third miner. Exact source `161b8cfac83eef10f026793c5a8fb019de849b18`, tree `3ed7ad3297fc3a98a6bf40d040b4f2ddabb42f11`, corrects the IBD logger target and asserts INFO diagnostics. [Full-depth run 48443348513 / job 148826110407](https://github.com/qaspa-org/qaspa/actions/runs/48443348513/job/148826110407): 1 passed, 0 failed, 0 ignored, 6,190.62 s, exit 0; 1,512,200 real-PoW blocks, 152 prefix records, non-genesis pruning, archive traversal, fresh-peer P2P IBD, persisted reopen and recovered-reward spend. The 60-minute IBD checkpoint, three-hour prefix and four-hour whole budgets and consensus depths remain unchanged. [Artifact 16361798346](https://github.com/qaspa-org/qaspa/actions/runs/48443348513/artifacts/16361798346) ZIP SHA-256 `522b1433a3ae0610322961f7060b5af3e560d94d4631f395f2aed27c392635aa`, 18/18 manifest checks, executable `7665eabf2f50b308d78ce8ba4c1efb9201bbb5a86f29c1c725f1d35af8507e88` verified against same-run baseline. The previous timeout's root cause remains unproven. GitHub normal merge [`1f43815c7ab624176d49ce7607588e7d97dcb0f1`](https://github.com/qaspa-org/qaspa/commit/1f43815c7ab624176d49ce7607588e7d97dcb0f1) has parents `1e49ed11` and `161b8cfa` and tree `92e77064e398f4db2d615d14c33ab381384e9cae`, matching the qualified synthetic merge; #62 ancestry is retained.

**Post-merge combined controlled-profile qualification — PASS, 10 December 2026, 08:14 UTC.** All eight push workflows on exact merge SHA `1f43815c7ab624176d49ce7607588e7d97dcb0f1` succeeded. [Mining 48467350134](https://github.com/qaspa-org/qaspa/actions/runs/48467350134) passed full-depth recovery (1,512,200 real-PoW blocks; artifact [16372221351](https://github.com/qaspa-org/qaspa/actions/runs/48467350134/artifacts/16372221351)); [Wallet 48467350168](https://github.com/qaspa-org/qaspa/actions/runs/48467350168) passed H4 plus supplement after a focused rerun following producer completion. H4 [artifact 16376679777](https://github.com/qaspa-org/qaspa/actions/runs/48467350168/artifacts/16376679777) ZIP `2dea2700a276a660908289d2a8b56fda2ab0db3a271db34da9b49487542021ec`, all 43 manifest entries and same-source H3/H4/supplement provenance verified; the lost-ack supplement reports same-byte resume, matched node witnesses and acceptance. [Services 48467350130 / job 148988020578](https://github.com/qaspa-org/qaspa/actions/runs/48467350130/job/148988020578) logged `H5_JOIN=PASS (combined mode; H4 run 48467350168, Mining run 48467350134; exact node/SQL/REST/browser money checkpoint and restart)`, same checkpoint before and after indexer restart/SIGKILL, and 2 live + 5 checkpoint browser tests (7 passed, 0 skipped, 0 failed, 0 flaky). [H5 artifact 16380414238](https://github.com/qaspa-org/qaspa/actions/runs/48467350130/artifacts/16380414238) downloaded ZIP SHA-256 `7562027302834e23eacd435691cf8a5fd09fe26e83b73c822d0607d59e3da635`; `source.txt` matches the merge and the embedded H4 receipt is byte-identical to the verified producer (SHA-256 `e1cd47e5337659a5811975932adea52e21c32226c387aaa6bee092e5e26970de`). H5 does not publish an internal checksum manifest; the ZIP digest, H4 manifest and logs were checked. This closes the #62/#65 merge-source integration check, not the final release-candidate money path or #55/#58. The later workflow-only #72 commit `97cb18a7` starts its own qualification; do not attribute this receipt to that SHA or a documentation commit.

**Current functional pilot — PASS on `161b8cfa`:** [run 48443348559](https://github.com/qaspa-org/qaspa/actions/runs/48443348559) passed 14 Python tests, 6 miner tests and 1 exact native recovery test. The persistent three-node smoke exercised two then three competing miners and preserved the DAA 61 / 60-UTXO checkpoint through persisted reopen. [Artifact 16354463135](https://github.com/qaspa-org/qaspa/actions/runs/48443348559/artifacts/16354463135) has independently verified ZIP SHA-256 `264f9438875e97f9faa17f92f707aec6d0e6942e8a78c3ce74252fd1219b54ff`, 13/13 source-manifest checks and 50 live-process binary records. Miner loop counters do not establish accepted network-wide BPS.

**Retained pilot evidence:** previous source `7878379faf0223d690e11da71123225c3d2993a5` passed the [short pilot E2E, run 48405928364](https://github.com/qaspa-org/qaspa/actions/runs/48405928364), but its separate [full-depth job 148709086699](https://github.com/qaspa-org/qaspa/actions/runs/48405928246/job/148709086699) failed the 60-minute IBD checkpoint after real prefix, pruning and archive-cursor completion: **0 passed, 1 failed, 0 ignored**. Retain that failure; teardown state alone does not establish the IBD failure cause.

**Current macOS compatibility:** [ARM64 TLS job 148800512190](https://github.com/qaspa-org/qaspa/actions/runs/48443348517/job/148800512190) passed the unchanged TLS fixture on macOS 26 / `aarch64-apple-darwin`: **1 passed, 0 failed, 0 ignored, 0 filtered**, in 0.05 seconds. Its executed synthetic merge is `dde9704662467a6f6bbbe55438eb1c722b26a604`, tree `92e77064e398f4db2d615d14c33ab381384e9cae`, with parents `1e49ed11` and `161b8cfa`. This is current ARM64 compatibility evidence, not a full-depth or whole-pilot acceptance result.

**Latest observed related PR state — 10 December 2026, 08:49 UTC:**

| PR | State | Observed head |
|---|---|---|
| [#55 Services Recovery](https://github.com/qaspa-org/qaspa/pull/55) | Open, ready for review | `77038aaa4dfa5ce99402086778e2deb8fe22bf1b` |
| [#58 Wallet Recovery](https://github.com/qaspa-org/qaspa/pull/58) | Open, draft | `fad4df4eacb26783244777b28ee2c4abdaad5a8f` |
| [#63](https://github.com/qaspa-org/qaspa/pull/63) | Open, ready for review | `3aa84470f3ee8597211ad6c669ed025eb9007874` |

At this checkpoint, #55 does not contain #58. The merge-source combined join above passes for the existing master components, not these separate continuation PRs or the final release candidate.

**Remaining handoff:** Artem retains Wallet #58 and Services #55. The final release-candidate same-source H3 → H4 (+ supplement) → H5 join after the remaining continuations, actual-server installation and independent runbook execution retain their existing owners and acceptance. No remote deployment or public launch is recorded here. Public identity/bootstrap, independent failure domains and applicable physical-ASIC qualification remain separate.

**Earlier integration instructions:** [documentation #59](https://github.com/qaspa-org/qaspa/pull/59) merged at `a706589032ef8f8c1b7ce27b5191e4a832d80fd8`; the [H4 provenance fix #60](https://github.com/qaspa-org/qaspa/pull/60) merged at `d91ed67006b7aa1bd4c83abf8a2d5e64e4b5adcf`. Consume these merged changes; the old directions below to merge #59 or implement the #60 fix are historical.

**Historical snapshot — 9 December 2026:** the following PR-state tables, compare counts and qualification subsection describe `f294ded8` at their recorded time. They retain their original evidence boundaries; the current C/N status for #62/#65 is recorded above.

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

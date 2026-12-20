# Six prelaunch priorities for the first operational Testnet

**20 December 2026 · [PR #90](https://github.com/qaspa-org/qaspa/pull/90)**

Build the first operational Testnet on MuHash and compact ML-DSA-44, with one signature per input. Preserve the existing pilot and use a fresh disposable network for qualification. Keep T32 and both prototypes on [the research branch](https://github.com/qaspa-org/qaspa/tree/8d7650ecf602eab6934bacfbc80c46a32fe9dba2). That branch also preserves the [original six work packages, design review and experiment log](https://github.com/qaspa-org/qaspa/blob/2985c982ce27937e74a0f509d73a0b0e0cab8a5b/docs/product/PRELAUNCH_IMPLEMENTATION_PLAN.md). The earlier T32 selection, numeric identity and commands are historical.

The [decision register](DECISION_REGISTER.md) and [launch checklist](LAUNCH_READINESS_CHECKLIST.md) govern release. Implementation of a profile does not authorize deployment. Record the source, built binaries, profile and actual environment for each result. Reuse valid evidence on unchanged components, but repeat exercises whose identity, state, dependencies or data paths changed.

## 1. Post-quantum state binding and recovery

- Keep the existing MuHash UTXO accumulator. Preserve committed-state publication, generation checks on index reset/reopen, duplicate detection, persisted-set verification and recovery after a failed import. Ship no T32 selector, storage format, migration or runtime switch.
- Rehearse full-depth pruning, import from a peer into a fresh node, restart, agreement with the source, encrypted backup restore and spending an imported mature reward. Report which steps run on the controlled pilot. The public-rule profile requires its own evidence.
- Describe the result as PQ-authorized payments. State and snapshot assurance remain bounded under D19/R21. For Mainnet, prefer testing QuHash from a fresh genesis once a usable implementation exists. Require reproducible update, reorg, resource, pruning, import, IBD and restart results before deciding. No automatic fallback or live chain migration is approved.

## 2. Network identity and payments

1. Preserve `pq-devnet-1` byte for byte. Derive a new MuHash candidate named `pq-testnet-2`. The former instance used a different state commitment. Never relabel its database, wallet, keys or signatures. See the [compiled profile and independent vectors](../protocol/PQ_PAYMENT_V1.md#known-profile-bindings-in-the-prelaunch-candidate).
2. Compare independent genesis, target and address fixtures with the compiled node report. Exercise P2P rejection and reconnection, directory markers, wallet, miner, bridge, RPC, API, socket, indexer, Explorer and installed bundle. Refuse retired names and discriminants.
3. Keep the single suite, version and signing mode in [the v1 message](../../consensus/core/src/hashing/pq_payment.rs). Unknown versions remain invalid. No group encoding, spare witness bytes or dynamic algorithm selector in this release. A future suite needs explicit activation and continued support for existing outputs.
4. Keep the current empty-payload contract explicit. Reconcile [#93](https://github.com/qaspa-org/qaspa/pull/93) admission version 2, signed payload and separate archives before a launch that includes those features. Signing version and admission version are distinct. Recheck [#132](https://github.com/qaspa-org/qaspa/pull/132) for identity after pruning.

## 3. Monetary and mining rules

The test-fund schedule stays unchanged. Check independent issuance against accepted rewards, fees and balances through maturity, spends and reorgs. Use solo software mining first. Physical ASIC evidence is optional for this first Testnet launch, and remains necessary for any hardware-support claim. Mainnet pool policy remains open.

The owner-selected working Mainnet baseline and remaining review are recorded in [D07](DECISION_REGISTER.md#d07--monetary-parameters-and-all-reward-paths). Testnet emission remains unchanged. Use the [distribution comparison](#distribution-over-decades) to discuss the remaining parameters. This plan activates no monetary change.

## 4. Resources

Measure supported payment shapes, relay and dust boundaries, queue drain, reorgs and recovery before the hour-long workload in [section 7.2](#72-owner-selected-operating-target-and-engineering-experiment-for-d18). Record topology and resource limits. A controlled direct signer does not measure sustainable wallet use or public bandwidth.

## 5. Wallet capacity and long-term control

Keep backup-covered random keys on Testnet. Exercise finite growth, restore from a stale backup, scanning, late receipts to earlier keys and new payments after reopening. Retain the original key material and backups. Before monetary Mainnet, complete the [24-word recovery plan from #96](execution/PQ_ROOT_WALLET_PLAN.md), including clean-device recovery and a real spend. New seed words cannot recreate previously random keys.

Rehearse ML-DSA-87 per input before Mainnet. Test normal payments, reward spends, fragmented balances, fees, change, backup and recovery. The [20 December owner decision in #122](https://github.com/qaspa-org/qaspa/blob/599f9300a203504e8d596cfb6d10815f7289bc50/docs/product/research/AUTHORIZATION_MODEL_AND_DEFAULT_SUITE_2026-12-18.md#owner-decision--20-december-2026--signature-groups-deferred) closes the group-timing question left in #137: groups are deferred until after MVP and are required for neither Testnet nor the first monetary Mainnet. Keep one signature per input, ML-DSA-44 on Testnet and ML-DSA-87 as the Mainnet default. This approves no group implementation, activation or future delivery commitment. The historical estimate of 1,900–4,000 changed lines covers wallet, consensus, accounting, interoperability and tests [in the 18 December study](https://github.com/qaspa-org/qaspa/blob/5c29ce96e91d9eab9472a5e1b776c2279368db52/docs/product/research/AUTHORIZATION_MODEL_AND_DEFAULT_SUITE_2026-12-18.md#L81-L107); it is not an approved work package.

## 6. Release and data compatibility

Verify installed A-to-B updates with populated SQL, node and wallet data, rollback, exact monetary API values, Rust indexer identity and the browser path. Check the resulting bundle against the intended network, including after pruning. Keep a release rehearsal by an independent operator open until recorded. Distinguish the [earlier runbook exercise](https://github.com/qaspa-org/qaspa/pull/117) from this build.

Join Mining H3 → Wallet H4 and supplement → Services H5 from matching source and artifacts. The earlier sibling workflow results establish component behavior. They cannot stand in for this combined run.

## 7. Qualification and launch

### 7.1 Owner-selected Public-Testnet target

| Item | Current engineering candidate | Before publication |
|---|---|---|
| Network | `--pq-testnet`, `pq-testnet-2`, `testnet-2`, `qaspa-test2` | Publish exact chain, genesis and reset policy. Test funds have no Mainnet entitlement. |
| Rules | 10 BPS from genesis, maturity 1,000 DAA, real PoW, zero premine | Validate DAA, lower and higher hash rates, mature rewards and a subsequent spend. |
| Startup | `0x1e1bf647` assumes **6 MH/s aggregate**. This is an arithmetic example. | Measure full PoW on permitted hardware. If the bytes must change, regenerate the identity and evidence before freezing it. |
| Nodes and discovery | Existing non-production capacity is a candidate for non-mining nodes and seeds, subject to host terms and isolation. The node ships without inherited public seeds. | Record Qaspa endpoints, loss of a seed, clean bootstrap, network paths, restore and independent operators. No infrastructure is provisioned here. |
| Mining | Start with willing operators on permitted personal or dedicated machines. Exclude hosts whose terms prohibit mining, including test-fund mining absent an explicit exception. | Measure real aggregate work and template control separately from miner process count. |
| Cost | Reuse equipment within a small budget. | Price incremental SSD capacity, backups, traffic and any second location only after measuring demand. No purchase is approved. |

An independent operator controls their own node, access, updates, configuration and recovery. Extra processes or PCs under one administrator improve testing but do not provide independent control. Track operator, hosting, route and archive failure domains separately. The owner will approve the final manifest and date immediately before launch, after reviewing the evidence and remaining limitations.

### 7.2 Owner-selected operating target and engineering experiment for D18

The owner accepted a **10 ordinary payments/second, 60-minute arrival phase** on 13 December 2026. The engineering experiment uses 80% one-input/two-output and 20% two-input/two-output payments, followed by queue drain and another normal post-reopen payment. The mix consumes 43,200 inputs over 36,000 payments. Before starting the timed phase, derive and verify the real mined funding, maturity, split preparation, fee reserve and finite input cohort needed for that shape. The controlled fixture may reuse the existing historical-prefix method with real PoW and ordinary consensus validation to prepare separate mature rewards; its elapsed preparation is reported separately, and the measured arrivals/mining still run for a genuine hour. Reusing already confirmed change is permitted only when explicitly declared in the workload and checked against node state. Measure maximum supported reward-spend shapes separately; do not quietly include an automatic consolidation product. This run is a node/relay measurement using the existing direct signer, explicitly not durable-wallet throughput. Pair it with the encrypted-wallet continuation test in section 5. If an ordinary full-client workload is later required, first specify a funded finite wallet cohort, per-wallet original/change-key budget and backup coverage; never rotate away history or bypass caps just to fit a load generator. No profile preallocation or bypassed admission is allowed. Keep subsidy issuance, fees transferred to miners, and resulting balances in separate ledger columns: redistributed fees are not newly issued supply.

The accepted host target is **native Linux x86_64, four declared logical CPUs, 16 GiB RAM and SSD**, with **100 Mbit/s** as the network target. It is not a proven minimum or a purchase recommendation. Record available disk space, exact CPU/storage and how virtualized limits are enforced. Eight independently routed peers and 100 GiB free were planning suggestions, not additional owner-approved obligations; a co-located peer experiment must report its actual topology and cannot prove public routing/bandwidth. The historical full-depth controlled receipt recorded a four-logical-CPU/approximately-16-GiB runner and peak RSS around 10 GiB; it does not establish that a similarly labeled host handles this sustained public workload. ([Mining receipt, hardware observations](https://github.com/qaspa-org/qaspa/blob/615b8f4b2c99a018d71ed58b8f44a187b6f525a5/docs/product/execution/MINING_NETWORK_RECEIPT.md).)

For a concrete proposed acceptance contract, use 36,000 authorized submitted payments, exact accepted/rejected accounting, no unexpected rejection, accepted-checkpoint latency p95 at most five seconds in the declared steady phase, queue peak at most 1,000, complete drain within 120 seconds after arrivals stop, no swap/OOM and node process peak RSS at most 12 GiB, with the total resident footprint of every co-located peer/miner/signer also fitting the declared host without swap. Record process placement; a per-node limit does not reserve room for an entire multi-node workload on that host. These are **engineering experiment thresholds**, not additional owner-selected product promises or claims supported by current measurements. Stable operating/consensus state and declared mining assumptions are prerequisites for interpreting acceptance latency; that latency is not economic finality. The CI experiment pins the process to four allowed logical CPUs and enforces a shared 100-Mbit/s loopback queue for co-located RPC/P2P traffic, preserving queue statistics. That models the bandwidth limit; it does not create independent routing or operators. Record all storage growth and actual wire counters rather than inventing a long-term disk-retention limit from an hour's data. Keep raw observations even if a proposed target fails.

The target intentionally fits an MVP proof instead of chasing a maximum TPS headline. A different user/operator target can replace it before qualification. The harness should expose only the few fixed workload arguments it needs; no generic workload language. Three-node local correctness tests and existing full-depth checks remain useful but do not simulate eight independently routed public peers. If that topology is unavailable, finish the local measured slice and leave only the unmatched topology/hardware claim open.

## Distribution over decades

**Owner objective, 20 December.** Build money that people can earn and use across generations, with fair distribution considered over a horizon of centuries. Preserve an opportunity to earn newly issued coins for later participants. Avoid preallocation and privileged access at launch. Protect the control of inactive owners. No schedule guarantees broad ownership or neutralizes the advantage of cheaper power, hardware, capital and early information.

**Working Mainnet baseline, 20 December 2026.** Use [D07](DECISION_REGISTER.md#d07--monetary-parameters-and-all-reward-paths) for the selected formula, nominal periods and remaining review.

The [issuance and launch review](research/MAINNET_ISSUANCE_AND_SLOW_START_2026-12-20.md) records the owner’s priority to limit absolute early earnings, the current preference for six months and the compensation variants still under review. It preserves the earlier one-month model for comparison.

**Earlier comparison retained for provenance, not the selected baseline.** Normalize each candidate to its eventual issuance. The table measures cumulative subsidy, excluding fees. Changing denominations alone changes none of these percentages.

| Illustrative schedule | Year 1 | Year 4 | Year 10 | Year 20 | Year 40 | Year 80 |
|---|---:|---:|---:|---:|---:|---:|
| Bitcoin-style four-year steps | 12.50% | 50.00% | 81.25% | 96.88% | 99.90% | ~100% |
| Monthly decline, 8-year half-life | 8.30% | 29.29% | 57.96% | 82.32% | 96.88% | 99.90% |
| Monthly decline, 12-year half-life | 5.61% | 20.63% | 43.88% | 68.50% | 90.08% | 99.02% |
| Monthly decline, 16-year half-life | 4.24% | 15.91% | 35.16% | 57.96% | 82.32% | 96.88% |

For four-year steps use `k = floor(t/4)` and `F(t) = 1 − 2^(-k) + (t − 4k) × 2^(-k)/8`. This is an idealized comparison at a constant block rate. Bitcoin actually counts blocks. For monthly decline use `F(m) = 1 − 2^(-m/(12h))` after m full months with half-life h years. Allocate each month's difference across its blocks. These fractions ignore discrete units, missed work and rounding. A real proposal must specify the DAA clock, integer table and final subsidy, and verify accepted issuance independently.

**Early illustrative option, not an accepted schedule.** The 16-year half-life and 12-year alternative are initial comparison cases. The owner's later 69-billion/69-year/23-month baseline supersedes these early options. Under 16 years about 42% is still unissued after 20 years. The first year's issuance is roughly one third of the four-year-step model for the same cap. Lower initial rewards can discourage independent miners. Compare net revenue at several price, fee, electricity and participation assumptions, plus the eventual dependence on fees. A permanent minimum subsidy is outside the accepted fixed-cap direction.

**Slow-start comparison for review.** One nominal month at the initial full rate issues `cap / (37 × 23) ≈ 81.08 million coins`, or approximately 0.1175% of the cap. A linear ramp from zero to the full rate over that month issues approximately 40.54 million. A linear ramp from 20% to the full rate issues approximately 48.65 million. These illustrations apply no timing compensation and do not define a calendar 30-day interval. This earlier one-month illustration remains a control. D07 leaves starting rate, duration, compensation and discretization open. This calculation activates no consensus rule.

**Launch fairness.** Publish binaries, genesis, the schedule and mining instructions with equal notice. Review the six-month preference and shorter or regular-start controls using actual independent mining capacity, template authority, interruptions, reorgs and confirmation behavior. A ramp can reduce both the early windfall and honest work at the most fragile time. It cannot ensure diverse hashpower. See the [mining research](research/MINING_DECENTRALIZATION_AND_POOLS_2026-12-08.md). No slow-start, pool requirement or confirmation count is activated here.

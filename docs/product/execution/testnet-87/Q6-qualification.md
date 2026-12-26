# Q6 and integrated qualification · Prove a recovered node can spend

[Execution index](README.md) · [Recovery mechanics](Q4-recovery.md) · [Peer flow](Q5-wire.md) · [Wallet](W-wallet.md) · [Release](E-release.md)

**Scope accounting.** Q6 owns the simulator and two daemon regressions below. The long recovery, resource campaign and combined receipts use the separate integrated-harness allowance. C6 owns the payment boundary examples. W owns durable restore. Reuse results with matching source and scope. Count each changed line once.

## Three different experiments

| Exercise | What it proves | What it cannot establish |
|---|---|---|
| Deterministic simulation and short two-daemon fixture | The named sequence happened, including the requested proof or catch-up branch, queue transfer, restart and rollback | Real launch difficulty, elapsed retention, resource cost on a target host |
| Unmodified profile through full depth | Native history, actual pruning, ordinary join, durable state, subsequent payment under the frozen rules | Sustained capacity or independence of co-located operators |
| Genuine 60-minute measured arrivals | Relay, admission, mining, acceptance, queues, resource use and recovery on the recorded topology | Wallet lifetime, external network propagation or a security claim |

Use isolated directories per role. Record the effective profile at process start, configuration deviations, selected source and test binary digests, permissions, CPU placement and the result of connecting each role. Never point these fixtures at a live pilot. Use two actual daemon instances for peer claims. Replacing transport with internal calls is limited to fixture preparation and local checks.

## Q6.1 · Port only the useful daemon behavior

1. Compare `simpa/src/main.rs` and `testing/integration/src/daemon_integration_tests.rs` at the donor tip with the destination. Search for `test_pruning_via_simpa`, `daemon_quhash_pruning_proof_sync`, `daemon_quhash_pruning_catchup` and the common `daemon_quhash_pruning_sync(catch_up)`. Read the donor test **including its setup**. It skips work, uses an override file, TN14 and a classical payout. Preserve the test logic without importing those assumptions.
2. In the simulator, introduce an explicit test parameter at the `main_impl` seam, retain the CLI's existing parameter choice and use Q2's compatible family-open behavior for input DBs. Exercise both old and QuHash fixture selection. Audit local overrides of maturity, storage mass, genesis processing, allocation and activation. These can invalidate a candidate claim. If the ordinary simulator cannot generate valid PQ traffic, limit its assertion to state transitions with explicitly supported inputs. Measure ordinary payments in the daemon.
3. In pruning tests replace any immediate shutdown after block generation with a bounded wait for a non-genesis pruning point **and** stable committed state. On timeout print last point, sink, stable flags and last completed validation step. Release sessions before shutdown. A completed producer loop alone is insufficient.
4. Build one destination helper with two named wrappers for the two IBD modes. Obtain a valid compact payout using the approved profile, isolated keys and real typed address. Include an indexed receiver and genuine spendable outputs. Keep source and receiver on distinct directories and ports, no unrelated peers and no borrowed discovery defaults. Run short cases with deliberately labeled test parameters only when supported. Never weaken executable-profile restrictions to start them.
5. Advance beyond two pruning samples. The donor starts from `pruning_depth + 2 * finality_depth + 5` on an ordered fixture. Predict the expected points from the actual accepted path and sample rules. Wait until the first point loses its body and the later point is stable. Stop mining during comparisons. Save the checkpoint, first and second points, earlier missing body, exact reward outpoint and source next-template fields.
6. Start receiver at the correct empty genesis. Save instance identity and creation time, pre-import index generation, balance and UTXO count. Instrument the actual branch in the test harness. A timestamp alone can collide. See the mode table below.
7. Connect via the ordinary peer path. Await the exact target sink, pruning point, stable state and finished import. Check the installed instance versus the initial one and its index generation. Require a nonempty imported payout lookup before new mining. No donor SMT requirement belongs here.
8. Page through **all** pruning and virtual UTXOs at a stable checkpoint. The donor's first 1,000 entries are a smoke check. Exercise at least one continuation and the final partial page. Check boundary inclusion semantics of the actual API. Fail on repeated cursor, duplicates, omission, an unbounded loop or a checkpoint moving mid-scan. Compare counts, canonical UTXO records, ordered event data, persisted and independently replayed roots, index totals and each watched outpoint. Local sequence numbers may differ.
9. Ask each node for a new template using the same payout and distinct extra data. Compare parents, UTXO commitment and accepted-ID Merkle root. Solve two valid siblings on the frozen parent set. Select their submission order using the **solved** hashes and actual tie-break. Observe an initial winning sink, a real detach, new winning sink and both nodes' convergence before requesting the next templates. If no detach happened, the case did not run.
10. Reopen the receiver from the same directory with no peer, check state and index, then reconnect, extend and spend. Require selected-chain evidence of the actual transaction ID and compare output entries. An equal balance alone cannot show correct queue continuation.

| Mode | Arrange before peer addition | Required proof |
|---|---|---|
| Pruning proof | Genesis-only receiver, no target headers or imported rows | Actual proof path, replacement instance, installed placeholder never reported stable, Q4 final reset addresses the installed generation |
| Catch-up | Validate and insert headers only through the target pruning point. Assert header-only status and no UTXO snapshot | Actual catch-up branch, expected instance retained, index rebuilt or updated for the committed snapshot |
| Incompatible | Correct ordinary protocol number where possible, wrong approved identity or missing required support | No stream or partial import, existing state unchanged, later valid peer succeeds |

Repeat both positive modes with a disconnect before first durable chunk, after a committed bucket and during finalization. Use the [Q4 recovery matrix](Q4-recovery.md) for exact disk expectations. A correct refusal and verified fresh retry is permitted only where that matrix allows it. Report restart-from-zero separately from a demonstrated resume.

## Integrated recovery · Turn the existing fixture into valid candidate evidence

### R1 · Find the controlled assumptions first

Read `testing/integration/src/pq_recovery_tests.rs` in this order.

| Seam | Current assumption | Required adaptation |
|---|---|---|
| `args`, `address`, `solve` | Two profile booleans, isolated unsafe RPC and unsynced mining, old commitment helper, one million nonce attempts | Select exact approved profile. Keep private control interfaces isolated. Use the selected commitment. Reuse the deadline-bounded real work search logic from `pq_payment_tests.rs::mine_public_payment_block` without its 1,020-block scenario ceiling |
| `run_calibration`, `qualify_full_depth` | Explicitly refuse public profiles without a controlled historical epoch | Preserve these safety checks. Add a separate target-profile driver that waits for genuine history or consumes validated history from an authorized private rehearsal |
| `seed`, `run_full_depth` | Controlled timestamps, fixed depth assertion and short budgets | Verify elapsed epoch, work, depth, accepted timestamps, actual prune and retention. Keep any historical preparation separate from real-time measurements |
| `muhash_pruning_readback` | Legacy commutative reconstruction | Keep it for old profiles. Add a QuHash readback with Q4's ordered persistent verifier and independent expected state. Never compare a MuHash serialization to a QuHash root |
| `recovery_wallet_phase`, `wallet.is_some()` | Joined execution only for Devnet1 | Explicit candidate branch. Require real wallet preparation, restore, spending and acceptance, actual CLI/source checks and readback. Missing receipt fails that claim |
| `testing/fixtures/pq_recovery_wallet.py` | `network devnet`, literal profile/network and existing CLI output | Take locally verified expectations, drive `prepare`, `spend`, `accepted`, confirm the intended HRP and record exact public IDs. Keep credentials and private wallet files out of retained artifacts |

**Time feasibility.** Current controlled assertion is `1,080,000 + 432,000 + 200 = 1,512,200` blocks. At an illustrative steady 10 blocks/s this is 151,220 seconds, or **42 h 00 min 20 s**, before extra work, variance or competing branches. The two-sample short-test formula on those depths gives 1,944,005 blocks, about 54 hours in total. See the [timing and evidence table](#scheduling-the-history-and-workload). Neither count is a clock guarantee for the final network. The old 210-minute seeding budget, 330-minute test and 360-minute CI job describe the controlled fixture. Do not schedule real-history production into those limits or backdate a fresh release by convenience.

1. Calculate depth, epoch availability, storage and expected wall time from I0. Prepare an authorized long-lived private rehearsal with real history where necessary. Keep its identity distinct from any future public monetary launch. Freeze the covered range and retain evidence of first block, cumulative work, checkpoints, pruning and uninterrupted archive coverage.
2. If the exact final genesis cannot yet have sufficient elapsed history, disclose the difference. A private rehearsal can prove the exercised rules on its own inputs. It cannot close an unmet exact-profile requirement. Take the open discrepancy to Integration and the owner before any public decision. Never publish a shortened-depth receipt as full-depth.
3. Keep long source production independent of bounded consumer jobs. A restart must check the recorded I0 manifest, binary hashes, protected checkpoint and stored state before continuing. A source switch requires equality proof and a new receipt. Do not share a live writable DB between jobs.

### R2 · Run the observed sequence

1. Provision separate pruned source, archival source and future empty receiver. Verify `identity` on every fresh/reopened RPC connection. For release coverage add the second independently placed archive in [E](E-release.md). Prepare a covered random-key wallet payout and real backup before mining. Record a second unrelated address for controls.
2. Mine a reward to the covered payout. Preserve its exact creating transaction, index, amount, DAA, script and maturity. Include an earlier accepted signed native transaction with the existing binary `HISTORICAL_PAYLOAD`, record full hash, ID, containing/accepting blocks and payload bytes. Keep the reward intended for restoration unspent. Validate all blocks on both sources.
3. At a common stable sink run `checkpoint` and `assert_archived_payment`. Require `history_is_pruned` on the old block and historical payment at the pruned source. Check missing body and cursor refusal independently. Establish that the archive returns both, with exact bytes and acceptance order, then reopen its original directory and check again. Record actual point, depth and stable checkpoint.
4. Start receiver with its own empty directory. Verify genesis sink, empty watched balance and absence of the reward. Connect **only to the pruned source**. Keep the archive disconnected from this peer path. Observe proof, queue, UTXO, retained bodies, index reset, stability and exact checkpoint. Run `resume_history` from a current valid cursor and refuse the old one. A moving point requires a new coherent observation.
5. Disconnect, close and reopen the receiver with no peers on its original directory. Repeat identity, reward entry, pruned-history refusal, current-cursor success, persisted Q4 verification, queue and index comparison. Save parent set and next root against source. Verify the node did not reacquire the missing state by network.
6. Restore the wallet from its actual protected backup on the isolated client. Verify its exact covered reward. Reconnect valid peers, wait for synchronization, submit a normal 87 spend, mine via ordinary template/submit path, observe acceptance on both nodes, then reopen and spend supported change. Match fee and outputs with [C4–C6](C4-C6-admission.md) and [W](W-wallet.md). Confirm no second spend or orphaned wallet reservation.
7. Repeat at the next pruning point and exercise interruption. Keep one record per stage, including first durable boundary, last verified page, index generation, public readiness and next block result. Do not turn a new clean process after deleting the receiver into reopen evidence.

## Integrated workload · Make the 60-minute claim falsifiable

Use [D18 operating target and proposed thresholds](../../PRELAUNCH_IMPLEMENTATION_PLAN.md#72-owner-selected-operating-target-and-engineering-experiment-for-d18). Start with `testing/integration/src/pq_payment_tests.rs::{seed_sustained_funding,run_sustained_payment_resource_qualification}`. Preserve `pq_muhash_sustained_payment_resource_qualification` and its historical report. Add a distinct candidate wrapper and schema/identity checks. Change the producer, resource assessment, address, startup and acceptance paths together.

1. Record native Linux x86_64, four allocated logical CPUs, 16 GiB RAM, SSD and 100 Mbit/s target versus actual. Capture OS, limits, free space, CPU model, placement of each node/miner/signer, traffic shaping, peer routes and clock source. Current loopback, two nodes in one process at `ram_scale=0.25` cannot establish routed measurements or separate process peaks. Measure host totals as well as processes.
2. Compute actual available, mature funding from node UTXOs. The current preparation asks for `43,200 + maturity + 2` blocks, or 44,202 at maturity 1,000. At 10 BPS this alone is roughly 74 minutes. Verify all 43,200 distinct usable inputs, balances, selected branch and fees before the timed interval. Add reserve by honest mining if needed. Record elapsed preparation separately. Revisit the two-hour test and 150-minute workflow budgets before scheduling.
3. Freeze the funded input list and assign each outpoint once. For zero-based sequence `i` in [0,36000), take two inputs when `i % 5 == 4` and one otherwise. Produce a recipient and change output. Preflight consensus and relay, storage mass and dust using the actual amount for each shape. The legacy fee constant 100,000 sompi is a fixture hypothesis. Never lower policy to make it fit.
4. Verify the expected ledger before submitting. The equation is `28,800 × 1 + 7,200 × 2 = 43,200` inputs and 72,000 ordinary outputs. With unchanged framing, `43,200 × 7,226 = 312,163,200` witness bytes versus `43,200 × 3,739 = 161,524,800`. The delta is 150,638,400 bytes. Measure actual serialized transactions, fan-out, retries, block exchanges, DB data and write amplification separately.
5. Schedule from one monotonic start at `start + i × 100 ms`. Record preparation, scheduled and actual submission, acknowledgement, first peer observation, both accepted checkpoints and any detach for each ID. Include the final slot up to the full hour. Report missed slots, lateness and client queueing. Do not conceal a delayed producer with a burst, dropped request or time compression.
6. Keep a typed ledger keyed by transaction ID and compare full transaction hash, consumed outpoints, output scripts and values. Distinguish submitted, RPC accepted, peer seen, selected-chain accepted, removed, reaccepted and unresolved. Charge each fee once. Reconcile issuance separately from redistributed fees. Include mined rewards when balancing the UTXO change.
7. Sample source and peer mempool sizes, outstanding authorized work, resource peaks, disk growth by role, commitment update time, pruning lag and network bytes. Record sample interval and missed samples. For latencies retain raw observations and nearest-rank p50/p95/p99/max. State whether signing and observer delay are included. Report latency to both-node accepted observation separately from finality.
8. Stop arrivals, continue mining, wait for zero pending work on both peers and reconcile all 36,000 authorized payments. Reopen persisted nodes, check balances and next template, sign a fresh transaction from confirmed change, relay, accept and verify. Keep the post-reopen payment outside the timed counters.
9. Report the engineering comparisons separately from owner-selected volume. The existing proposals include p95 ≤5 s, queue peak ≤1,000, drain ≤120 s, node peak RSS ≤12 GiB, no swap or OOM. Record every miss and unknown, retain partial metrics and do not adjust limits after seeing a result. An interrupted run cannot prove the full hour.
10. Keep `durable_wallet_qualification` false for a direct signer. Publish the separate W recovery/capacity result with the same profile. Do not expand wallet caps or discard the journal to fit the benchmark.

## Evidence for a fresh public genesis

Use [D02](../../DECISION_REGISTER.md#d02--chain-identity-genesis-and-address-network-binding), [P0-03](../../phases/PHASE_0_PROTOCOL_FREEZE.md#p0-03--freeze-chain-id-construction-and-genesisnetwork-binding) and the [current checklist](../../LAUNCH_READINESS_CHECKLIST.md#2-before-a-public-testnet). A qualification network may be instantiated before release constants exist. A different Chain ID remains a different network even with identical source. The checklist currently requires the actual release candidate. This matrix records coverage. It grants no exemption.

| Claim | Run on the isolated qualification profile | Compare or repeat on the exact release profile |
|---|---|---|
| Implementation and build | Same source, compiler, feature set, dependency locks and binary hashes where possible | List every actual difference, including test-only builders. A different binary requires its own evidence. Never identify an old test executable as the release node |
| Pure rules | Compare signature mode, per-input policy, script/commitment, QuHash, header and transport, DB scheme and resource coefficients | Independent byte trace using final inputs, known and foreign vectors, local marker refusal. Check every changed field and downstream effect |
| Parameters and genesis | Explicit separate name, HRP, selectors, Chain ID, label, genesis, bootstrap, directories, unfunded test keys and timestamp. Real work, selected 10 BPS, test emission, 1,000 DAA and full depth | Derive final values independently, compare actual compiled profile, exact header, zero allocations, start bits and different-domain rejection. Do not carry any checkpoint, state, key material or reward into public genesis |
| Mined money path | Real reward, exact eligibility, H2–H5, historical payload, change and archive recovery. Count each accepted operation once | Identify which checks actually need blocks or signing in the final domain. Never mine an undisclosed final-domain prefix or release reusable signed final-domain spends as fixtures |
| Deep history | Establish actual body loss, two advances, both peer paths, interruption, reopen, archive rebuild and restored spend. Preserve earliest complete archive copy | Before opening verify archive configuration and coverage beginning at genesis. Record which proofs need elapsed final-chain history. An empty full-depth checklist entry remains open |
| Load and timing | Prepare independent mature inputs, then run an honest hour, drain and post-reopen transaction. Record host and topology | Assess changes in difficulty, elapsed epoch, host, placement and deployment. A controlled test cannot prove external routing or elapsed public retention |
| Operations | Rehearse independent install, seed loss, network partition and failover where authorized | Actual public endpoints, responsible operators, protected storage, backup and clean-machine results on the selected package |

For each row save the expected and observed values side by side. Record the code path exercised, every differing parameter, whether it can change the claimed result, the exact rerun and its status. If an effect is unknown classify it as affected. Do not treat matching source alone as proof of identical behavior under different profile flags.

**Current default is hold.** If a fresh independent public start and an exact pre-opening history cannot both be demonstrated, notify the owner once with the actual difference table. The [recommended option](OWNER.ru.md) is to consider a limited opening after isolated full-rule evidence and exact final preflight, followed by named final-chain checks as history becomes available. This changes release timing or acceptance and needs explicit owner adoption in the existing checklist. Until then the existing requirements remain in force. No unattended exception, unannounced early mining, deletion or transfer of private test balances.

If that option is later authorized, specify which exact checks remain due at the first mature reward, at the first usable pruning point, and at the next advance. Assign a responsible operator, observation deadline relative to the actual checkpoint and incident response. Capture both native archives from block one. Stop the affected claims and downstream activity if recovery, spend or root comparison fails. Preserve history and private evidence. No automatic reset.

### Scheduling the history and workload

| Scenario at a hypothetical steady 10 blocks/s | Blocks | Nominal production time | What to verify |
|---|---:|---:|---|
| First full-depth controlled example | 1,512,200 | 42 h 00 min 20 s | First usable non-genesis point, old body absent and archive complete |
| Two-sample example at those same depths | 1,944,005 | 54 h 00 min 00.5 s **total** | Next actual point stable, earlier body gone, receiver and archive continuity repeated |
| Funding when using one mature reward per input | 44,202 | 1 h 13 min 40.2 s | 43,200 distinct eligible and usable outpoints. The count is a starting scenario |
| Funding plus real arrivals at that speed | Same funding prefix, then measured blocks | 2 h 13 min 40.2 s before drain | Already longer than the old two-hour test timeout. Include reopen and overhead separately |

These counts are examples of an ordered history under the current parameters. Neither wall time nor DAA progress follows just from counting blocks. Recompute from the effective parameters and observe the actual point. One history through two points includes the first point. Retain a verified snapshot or pause at the earlier point while testing it. Never sum the two totals.

1. On a **distinct declared qualification identity** a historical test epoch can permit the existing real-PoW historical-prefix method. Validate every timestamp and ordinary block, keep the epoch and actual compression recorded, and compare the observed state at the target. No clock override, bypass, arbitrary balance injection or copying a profile's data to another. This can establish recovery at full protocol depth. It does not prove that a node ran for the nominal hours.
2. Benchmark a shorter valid prefix first. Use actual wall time, cumulative work, execution and validation time per block, archive growth and checkpoint delays to project the remaining run. Throughput can change over depth, so retain the uncertainty and update after each real checkpoint. A prefix-only run proves no pruning claim.
3. Schedule authorized long-lived history production outside a single GitHub-hosted job. [GitHub's hosted job limit](https://docs.github.com/en/actions/reference/limits) is six hours. Raising the YAML timeout cannot make that a 54-hour run. Keep ordinary CI responsible for bounded checks and verified handoffs. Use only infrastructure where this work is permitted. Do not request new paid resources automatically.
4. Reuse an already verified mature cohort if the experiment, source, identity, isolation and ownership match. If using authorized ordinary splits instead of one reward per input, first demonstrate accounting, shape limits, fees, storage mass, dust, accepted outputs and unique outpoints. Record preparation separately. Preserve the existing one-reward-per-input control. The 60-minute arrival phase cannot be accelerated.
5. On interruption compare the recorded source and configuration, protected point, stable status, queue position, index and history checksums before continuing. Keep the old live job handle until a terminal state is known. A fresh receiver, reopened receiver and resumed interrupted import prove different outcomes. Reuse source history where valid, never collapse these observations into one.

## Commands and receipt

Inspect current test inventory on a suitable test host. These commands list or locate tests. They do not qualify the new pair.

```sh
git -C "$DONOR" diff "$QBASE" "$QTIP" -- simpa/src/main.rs testing/integration/src/daemon_integration_tests.rs
cargo test --locked --release -p kaspa-testing-integration --lib -- --list
cargo test --locked -p simpa -- --list
git grep -nE 'RECOVERY_|--ignored|SUSTAINED|pq_testnet_payment' -- .github/workflows/mining-network.yml
```

After implementation pick each **actual** fully qualified test name from the built test executable. Use the already captured executable from E, including its source/tree and digest. Set `TEST_BIN` to that path and `CASE` to exactly one name. For ignored tests use the second invocation below. For ordinary tests omit `--ignored`. Verify the required environment and working directories first. Require exactly one executed test and its expected profile-specific receipt.

```sh
"$TEST_BIN" --list
"$TEST_BIN" "$CASE" --exact --ignored --nocapture --test-threads=1
```

Stop on a zero-match success, wrong branch, timeout, missing receipt, nonzero status, altered protected files, incomplete ledger or root mismatch. Record last good checkpoint and first divergent stage. Retain diagnostics privately and provide only reviewed public observations to [E](E-release.md).

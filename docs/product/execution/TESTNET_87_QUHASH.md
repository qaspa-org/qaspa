# First public Testnet with ML-DSA-87 and QuHash

**[Цель для запуска реализации](testnet-87/GOAL.ru.md)** · **[Кратко для владельца](testnet-87/OWNER.ru.md)** · [Dispatch parallel work](testnet-87/PARALLEL.md) · [Engineering decisions](testnet-87/ENGINEERING.md) · [13 implementation guides](testnet-87/README.md)

26 December 2026 · **Owner-selected target, implementation and release qualification pending** · Source inspected at `4f119ef7656389c36c768b7f0d12c69f07b0d431`

The first public Qaspa Testnet will require **one ML-DSA-87 signature per spent input** and use **QuHash from a fresh independent genesis**. Prove the pair in a private rehearsal before exposing it to operators. Keep the existing 44/MuHash pilot intact. Run one public chain. If the candidate fails, hold publication, fix it and repeat the affected checks. A different public profile requires a new decision.

| Read first | Use |
|---|---|
| [Owner decision](../OPEN_DECISIONS.md#public-testnet-amendment-of-26-december-2026) and [decision register](../DECISION_REGISTER.md) | Scope, contract decisions and what remains open |
| [Payment engineering](TESTNET_87_PAYMENT.md) | Per-symbol crypto, VM, message, witness, cost calculations, corpus, commands and estimate |
| [QuHash transfer guide](TESTNET_QUHASH_PORT.md) | Four donor commits, 90-path comparison, byte-level compatibility, storage, reorg, pruning and synchronization |
| [Wallet, mining and Services](TESTNET_87_CONSUMERS.md) | Consumer-by-consumer code map, compatibility, recovery, rewards, RPC, indexer, API, Explorer, bundle and tests |
| [Existing prelaunch targets](../PRELAUNCH_IMPLEMENTATION_PLAN.md#7-qualification-and-launch) and [release checklist](../LAUNCH_READINESS_CHECKLIST.md#2-before-a-public-testnet) | Operating assumptions, evidence and launch authorization |

## 1. What changes and what stays fixed

| Surface | At the inspected master | Target and evidence needed |
|---|---|---|
| Pilot and rehearsal | `pq-devnet-1` and `pq-testnet-2` both have historical 44/MuHash meanings | Keep old chain IDs, genesis, HRPs, signing semantics, data directories and receipts. Never repoint a pilot command or wallet at the new network. |
| Money authorization | Strict payment API hardcodes 44 although lower-level 87 support exists | Reuse the backend and compact payment design. Bind the accepted profile to 87 for ordinary payments, change and reward spends. No mixed suites, groups, vaults, classical bypass or automatic conversion. |
| UTXO commitment | MuHash integrated into virtual state, templates, pruning, import and persisted-state checks | Reuse the pinned hash queue and sync design. Keep exactly one active state rule derived from trusted local profile selection. Preserve Qaspa integrity and index guarantees. |
| Work and rewards | kHeavyHash, GHOSTDAG, test emission, 10 BPS, 1,000 DAA maturity on Testnet2 | Retain the selected rules, no premine, software solo first. Requalify them with new header bytes and reward spends. No change to mining economics or a Mainnet pool decision. |
| Payload | Signed native payload integration landed in `41201dfa1`. Current admission is 2 and signing format v1. | Preserve bounded opaque signed bytes and native archival history. Version the replacement contract deliberately. No token execution, new script language or unrelated upstream fork. |
| Custody | Covered random batches and implemented Testnet root support have 44-era fixtures | Keep covered random keys available. Any root mode offered on the new profile needs its own 87 binding, vectors and restoration. Otherwise explicitly refuse that mode there. Preserve historical root recovery. |
| Mainnet | ML-DSA-87 per input is the intended default. State selection remains open. | Independent monetary genesis and evidence. No test balances transfer. No automatic QuHash promotion, even after a successful public Testnet. |

**Why now.** The old plan deferred QuHash pending a working node. The donor now provides fixed-mode storage, reorganization and peer synchronization, exactly the parts a fresh genesis needs. Its live MuHash migration remains separate. Choosing 87 now exposes real witness, fee, device and propagation costs before users depend on them. It does not confer the security category of the signature on the complete network.

## 2. Implementation order

These are review slices under existing P0–P3 and H0–H7 responsibilities. They allocate neither new protocol numbers nor additional release gates. C owns consensus and signing, N owns network and mining, W and S retain their wallet and Services ownership. Integration owns the common fixtures, combined receipt and handoff. The numbers in the final section count each responsibility once.

Complete all the work as a single assignment through verified private E2E. Do not stop at the first review group or wait for another product decision between groups. Use the [dependency table](testnet-87/PARALLEL.md#dependency-graph) for the exact start conditions, code ownership and checks. It replaces the old numbered run order. The critical joins are as follows.

1. Start donor primitives, format decisions, identity preparation, legacy storage controls and consumer fixtures concurrently on one audited base. Engineers can resolve ordinary definition choices under [D01–D19](testnet-87/ENGINEERING.md#authority-by-subject).
2. After the empty root exists, build the isolated profile and payment context alongside the local record adapter. Develop signing and policy alongside storage. Prepare peer encodings before the full importer exists.
3. Prove state publication and export before installing a snapshot. Build the responder while local import and index reset are being verified. Join both sides before activation.
4. Consumers can adapt against frozen expected bytes and reports. Combine a working private node, real admitted payment, two daemon modes and all consumer builds on one actual tree.
5. Reuse the sealed artifacts in the ordered H-series and independent long scenarios. Apply the [fresh-genesis evidence matrix](testnet-87/Q6-qualification.md#evidence-for-a-fresh-public-genesis). Any requirement to move an exact-chain check after opening goes to the owner. Publication remains on hold until all applicable requirements and explicit authorization are met.

Keep dependent changes small enough for meaningful review. Split Q2 into storage primitives and DB integration, Q4 into local verification and recoverable installation, and the consumer work by existing owner. During integration keep unfinished candidate selection unavailable to normal operators. An incomplete QuHash build must fail closed, never compute MuHash for the new profile. Do not merge the whole donor branch or introduce a production algorithm switch to make intermediate changes runnable.

The [review groups and base sizes](testnet-87/PARALLEL.md#review-budget) partition the same budget as section 5. No new work estimate is added for the planning guides.

**Concurrency at intake.** Qaspa PR #304 was open at `89f8bf979383b4233d71a0cc2b15141ff411ce9f` on inspection. It overlaps `consensus/core/src/api/mod.rs`, `consensus/src/consensus/{factory,mod}.rs`, virtual state, pruning and IBD. Check its actual disposition and current master before implementation. Preserve landed fixes and re-run the per-file comparison for the affected paths. Never assume a review head is integrated. [Two dry runs and the interface differences](testnet-87/ENGINEERING.md#moving-source) show what changes on that head. Keep [source history](UPSTREAM_SYNC_HISTORY.md) and any actual transfer receipts separate from planned work.

## 3. Identity and compatibility contract

Use the existing [P0-03 procedure](../phases/PHASE_0_PROTOCOL_FREEZE.md#p0-03--freeze-chain-id-construction-and-genesisnetwork-binding) and D02. The term **candidate** below is descriptive. No CLI flag, network suffix, payment ID, hash, opcode, port or activation number is reserved by this document.

1. **Freeze one known tuple.** Record the profile name, network discriminant and suffix, prefix/HRP, chain ID input, genesis bytes and hash, header version, payment-suite and message versions, admission contract, state/record format, required peer behavior and database marker. Make the trusted compiled mapping authoritative. RPC reports the mapping for comparison. A peer or downloaded file cannot choose it. An identity match establishes configured agreement. It cannot prove that a remote endpoint reports correct balances.
2. **Construct in one direction.** Choose the immutable Chain ID input under P0-03. Commit it to the unfunded genesis metadata. Bind the verified empty QuHash commitment. Derive the genesis transaction, Merkle root and configured anchor header. Verify real PoW on ordinary blocks under the chosen parameters. See the [genesis byte trace](testnet-87/I-identity.md). Verify against independently generated bytes before pinning the profile. Recompute after any change to bits, timestamp, payload or rules. No circular dependence on the final hash.
3. **Keep distinct version domains.** A library level, a payment suite, a message format, a node admission revision, a block version, a wire version and a database revision have different meanings. Freeze each separately. A new chain ID alone cannot teach an old signer the new witness. An unchanged 32-byte field alone cannot tell an importer the state format.
4. **Extend the closed local mapping.** Use `consensus/core/src/config/{genesis,params}.rs`, `PqProfile::{from_prefix,from_network_id,from_chain_id,params}`, `Params::network_name`, `consensus/core/src/network.rs` and `crypto/addresses/src/{lib,payment}.rs`. Preserve every old inverse. Audit exhaustive matches, suffix parsing and canonical round trips in each supported language. Reject ambiguous, unknown or retired values.
5. **Guard every startup path.** In `kaspad/src/{args,daemon,profile}.rs` inspect argument/config precedence, explicit peers, data-directory selection and `identity/check/initialize` before opening or resetting databases. Require a fresh profile-specific directory. Test the old binary against new data and new binary against old data without modifying either. Keep pilot startup commands and existing deploy files intact.
6. **Expose and compare effective values.** Update `kaspad/src/profile_report.rs` and `profile_report/effective.rs`. Replace global suite, witness, cap and block-version assumptions in `effective_profile` with values from the selected contract. Include state mode and record identity in the reviewed report. Compare with `rpc/core/src/model/message.rs`, `rpc/service/src/service.rs`, miner and release-bundle consumers, including reconnect. Prefer a closed local derivation from the existing authenticated tuple when sufficient.
7. **Produce vectors.** Extend `testing/fixtures/pq_genesis_reference.py`, `pq_startup_reference.py`, `pq_profile.rs` and the address fixture set alongside the frozen examples. Exercise `testing/integration/src/pq_identity_tests.rs`, `consensus/src/processes/difficulty.rs` and real startup. Verify scheduled issuance, low/high hash rate, maturity at the exact boundary, wrong-network round trips, no inherited DNS seeds and no legacy monetary outputs.

**Producer handoff.** Supply the trusted manifest, node effective report, wallet format report, actual public address and payout vectors, unsigned and populated transaction, signed bytes, ID and full hash, expected fee and three mass dimensions, genesis and next-header commitments, plus expected failures. Only public test vectors and deliberately unfunded material belong in shared evidence. Never upload a wallet, seed phrase, private key or encrypted backup as a CI artifact.

## 4. Integrated qualification

| Exercise | How to run it | Pass evidence |
|---|---|---|
| Identity matrix | Pair the candidate with itself, Devnet1, Testnet2, retired fixtures, unknown IDs and same-name wrong genesis/contract across node, P2P, RPC, miner, wallet and service preflight. | Include foreign Mainnet and Testnet peers with otherwise matching protocol versions. Require identity refusal before gossip, IBD or relay. Only the intended pair works. No fallback, directory adoption, stale reconnect or silent empty balance. |
| Payment capacity | Use native Linux x86_64 with the reviewed RNG. Measure 1–3 input spends, 4-input rejection under the current policy, both output shapes, actual payload boundaries, fees, dust, repeated payouts and fragmented balances. | Wallet preflight, relay, template, block and recovered balances match. A user can spend real mature rewards under the supported shapes. Explicitly resolve any unusable reward distribution before freeze. |
| Reward and rollback | Generate covered payout, mine with real PoW, reject premature spend, spend at maturity, spend change, force alternate acceptance and reopen. | Per-outpoint accounting reconciles issuance, fees and actual accepted balances on every node. Store exact acceptance references. |
| Pruned join | Keep `testing/integration/src/pq_recovery_tests.rs::pq_full_depth_pruning_archive_ibd_reopen_and_spend` for Devnet1. Add a candidate scenario and adapt `testing/fixtures/pq_recovery_wallet.py`. Compare source, pruned receiver and archive. Repeat interrupted import with another peer. | Same logical state, next template commitment and index after restart. Restore an actual encrypted backup in isolation and spend through the joined receiver. No shortened-depth substitute. |
| Archive and projection | Restore an independent native archive, rebuild the Rust indexer into an empty database, replay to a common checkpoint, compare accepted transactions and payloads through API, Socket and Explorer. | Complete versus unavailable history is explicit. Compare exact integer amounts, reorg effects and acceptance. SQL and a QuHash snapshot do not substitute for native history. |
| Capacity and continuity | Use the existing [D18 experiment](../PRELAUNCH_IMPLEMENTATION_PLAN.md#72-owner-selected-operating-target-and-engineering-experiment-for-d18). Separate funding from timed arrivals. | Report latency, rejection reasons, queue drain, CPU/RSS, disk, network, QuHash state growth and a post-reopen payment. Distinguish direct signer throughput from durable wallet continuation. |
| Release rehearsal | Exercise clean installation and peer discovery, loss of a seed, restart, archive failover, rollback to an isolated known installation and a non-author runbook rehearsal. | Independent operators and routes identified, checksums verified, pilot untouched, raw evidence bound to one candidate and final manifest. |

**Plan the long run early.** The [full-depth and workload instructions](testnet-87/Q6-qualification.md) separate controlled history from real elapsed history. At 10 blocks/s the current 1,512,200-block example takes about 42 hours before join and restore. Recalculate for the frozen profile. The second example reaches 1,944,005 blocks, roughly 54 hours **total** at the same pace. A disclosed historical epoch can demonstrate depth on the isolated network without proving real elapsed operation. The [release instructions](testnet-87/E-release.md) cover build provenance, operator tests, archive recovery and evidence invalidation.

**Workload sizing.** At 10 ordinary payments/s for 60 minutes, 28,800 one-input and 7,200 two-input payments require 43,200 signatures. With unchanged framing, 87 increases the witness by 3,487 bytes per input. That is 150,638,400 additional witness bytes in this arrival set before framing, fan-out or retries. These are bytes of authorization data, not measured wire rate or disk growth. Fund and mature the cohort first. On the declared four logical CPUs, 16 GiB RAM, SSD and 100 Mbit/s target, record process placement and independent versus co-located peers. Apply the existing distinction between selected workload and proposed performance thresholds.

**Use the existing workflows.** In `.github/workflows/mining-network.yml` review the changed-path filter for full-depth runs, source hash list, ignored-test selection, profile-specific log assertions, resource limits and artifact names. Include the new primitive, core accumulator, store and transport locations. A log containing only `PQ_MUHASH_SUSTAINED_WORKLOAD PASS` is legacy evidence. Check `pq-core.yml`, `mldsa-tests.yml`, `wallet-stage-b.yml`, `services-live-chain.yml`, `services-release-bundle.yml` and `shared-pilot.yml` for pinned producer assumptions. Keep pilot jobs intact. Update the applicable existing jobs, without claiming all jobs or release gates pass just because a filter skipped work.

Use `testnet/deploy/pq-testnet-2/` as a reference for Dockerfile, compose, preflight, image, tag and payout checks. Preserve the old deployment target. Adapt `.github/workflows/testnet-release.yml` to package only an explicitly selected compatible source and checked manifest. Keep deployment credentials, operator data and endpoint provisioning out of the repository. Require approved Qaspa-only network inputs. Do not import the donor's unsynchronized mining setting or seed.

**Stop conditions.** A root mismatch, unstable publication, data loss, inconsistent spend, unsupported signing target, incomplete restore, lineage mismatch or missed required launch evidence blocks release. Preserve logs and private failed data in the appropriate isolated environment. Stop the candidate, retain the unaffected pilot, and diagnose at the first divergent checkpoint. A protocol-byte change requires regenerated affected vectors and a fresh incompatible test instance when necessary. Never downgrade an existing directory in place. An already public reset would require an explicit owner decision and communication. The current scope does not authorize one.

**Receipt template for each run**

```text
source and build SHA | lockfile and artifact hashes | profile and manifest hash
OS / toolchain / CPU / RAM / disk / network / workload / actual peer placement
test names and counts | configuration deviations | start / end / exit status
checkpoint hash and DAA | UTXO and queue counts | root | next template root
reward / maturity / spend / change IDs | fee / mass | wallet restore result
import point / resume stage | index generation | archive coverage | operator
raw metrics and log hashes | failures / exclusions | reviewer | decision
```

## 5. Changed-line budget

**Use about 20,700 changed lines for planning, including about 9,200 production/configuration and 11,500 tests, references and harness work.** The scenario range is 12,905–31,945. Values are additions plus deletions relative to the inspected Qaspa base. Count retained donor source once at its destination. These are engineering estimates, not a measured Qaspa patch, new code written from scratch, or a schedule.

| Area | Donor changed | Production low / base / high | Tests low / base / high | Base combined |
|---|---:|---:|---:|---:|
| Q1 primitives, record adapter, manifests | 1,715 | 1,000 / 1,150 / 1,450 | 500 / 750 / 1,050 | 1,900 |
| Q2 queue storage, database, open/restart | 3,170 | 1,550 / 2,050 / 2,800 | 950 / 1,450 / 2,050 | 3,500 |
| Q3 validation, virtual, templates, reorg | 1,457 | 450 / 750 / 1,200 | 850 / 1,250 / 1,800 | 2,000 |
| Q4 pruning, export/import, install | 1,355 | 800 / 1,200 / 1,850 | 650 / 1,100 / 1,750 | 2,300 |
| Q5 peer negotiation, wire, IBD, responder | 833 | 720 / 1,050 / 1,700 | 380 / 750 / 1,350 | 1,800 |
| Q6 simulator and daemon regressions | 183 | 0 / 0 / 0 | 200 / 450 / 750 | 450 |
| **QuHash subtotal** | **8,713** | **4,520 / 6,200 / 9,000** | **3,530 / 5,750 / 8,750** | **11,950** |
| [C1–C6 payment](TESTNET_87_PAYMENT.md) | — | 685 / 1,185 / 1,870 | 1,210 / 2,045 / 3,155 | 3,230 |
| [Wallet, mining and Services](TESTNET_87_CONSUMERS.md) | — | 490 / 990 / 1,740 | 1,140 / 2,110 / 3,480 | 3,100 |
| Profile, genesis, identity and report producers | — | 320 / 530 / 850 | 360 / 650 / 1,050 | 1,180 |
| Release configuration and integrated harness | — | 130 / 260 / 450 | 520 / 950 / 1,600 | 1,210 |
| **Total** | **8,713** | **6,145 / 9,165 / 13,910** | **6,760 / 11,505 / 18,035** | **20,670** |

**Why the estimate changed.** The [measured inventory](TESTNET_QUHASH_PORT.md#8-reproducible-donor-inventory) includes 5,080 lines in new files and only 128 changed lines in existing files whose patches apply cleanly. New files include tests and refer to donor-specific types. There is no verified count of verbatim reusable lines until a compiling port exists. The base estimate adds 3,237 lines over the non-lock donor diff for QuHash, mainly local persistence and import guarantees, protocol adaptation and their regression tests. The donor has no implementation of Qaspa's payment contract.

- **Low** assumes limited adapter changes, no broad schema or transport redesign, and existing consumer formats handling the larger witness. The port can omit irrelevant donor compatibility work.
- **Base** includes the reviewed compiler/dependency adaptation, generation-safe installation, adaptation to the existing v9 transport code, old-profile tests, wallet context and backup changes, and extending existing same-source QA. Identity counts network and node metadata only. Payment counts suite propagation. Consumer tests cover local behavior. Q6 counts donor-style daemon tests. Final rehearsal counts only additions for combining the paths.
- **High** allows deeper database and protocol work, extra replay and recovery fixtures, and larger consumer edits. It is not a guaranteed ceiling if the design or scope changes. The largest uncertainties are Q2, Q4 and Q5. Re-estimate after the first successful DB reopen, two-node resumed sync and actual 87 reward spend.
- **Excluded** generated bindings, lockfile churn, bulk generated JSON, vendored dependency trees, documentation, CI logs, infrastructure provisioning, operations, optional UI redesign, old-chain state migration and Mainnet work. Runtime testing and review time do not scale directly with LOC.

Track actuals with `git diff --numstat BASE HEAD` over the integrated result. Assign each changed hunk once. Split inline Rust tests by hunk during review and report generated files separately. Do not add individual PR churn, the donor column, the QuHash subtotal or historical roadmap estimates to the total a second time.

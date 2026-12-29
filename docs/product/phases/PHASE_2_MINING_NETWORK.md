# Phase 2 — Independent Network, PQ Mining Rewards and Multi-node Qualification

**Status:** Implementation plan; no test result or network launch is implied.

**Release:** Stage B shared foundation, retained unchanged by the first Stage A invoice update.

**Parent:** [Product plan](../QASPA_MVP.md). Related contracts: [upgrade compatibility](../UPGRADE_COMPATIBILITY.md), [Phase 0](PHASE_0_PROTOCOL_FREEZE.md), [Phase 1](PHASE_1_PQ_WALLET.md), [acceptance](../MVP_ACCEPTANCE.md).

**Detailed data/control contract:** [Chain, reward and service accounting](../details/CHAIN_ACCOUNTING.md) defines the source-to-effect reward ledger, actual UTXO context, job/payout binding and cross-component observation rules used by these packages.

**Mining decentralization research (RQ-18 v10):** [source dossier](../research/MINING_DECENTRALIZATION_AND_POOLS_2026-12-08.md) collects fair-launch, ASIC/rental-hash, pool, payout and 51%/reorg sources without selecting a design. Solo-first remains the accepted Stage B sequence; pool accounting remains later scope unless the owner decides before Mainnet that it is needed. This does not add a Phase 2 package or block existing solo/ASIC/reward E2E.

**Network bootstrap and identity research (RQ-19 v6):** [source dossier and source audit](../research/NETWORK_BOOTSTRAP_AND_ROUTING_RESILIENCE_2026-12-08.md) found inherited Kaspa genesis/seed/network defaults, no immutable Chain ID/genesis field in the current P2P version message, peer-address provenance gaps and unqualified public-profile address admission. These are existing P0-03/G1 and P2-01 obligations, not a new discovery service or a new phase.

**Non-blocking state-root research:** [C/N, RQ-01 and H2→H3 decision timing](../research/MVP_DECISION_IMPACT_AND_HANDOFFS_2026-12-07.md). Keep independent accepted-UTXO/reward/reorg/pruning fixtures and trust/provenance checks in existing tests, **not** a speculative hash-queue, extra Stratum field or second root store. Only a selected consensus change requalifies affected header/state/genesis/IBD tests. Continue #34 bridge, software PoW and reward evidence; H3 requires the actual W H2 backup-covered payout key, while physical ASIC remains a separate hardware qualification.

## 1. Result and scope

A Qaspa node, wallet and Stratum bridge must agree on one independent chain, produce a valid compact PQ reward output, observe its maturity and spend it through the ordinary PQ signer. Multiple nodes must converge on the same accepted transactions and UTXO state after normal operation, restart and a controlled reorganization.

The same compact output class is used for ordinary receives, change, mining rewards and later invoice destinations. The first Stage A release must work with released B node binaries and B relay policy. Miners do not need to understand invoice lifecycle metadata to accept A transactions. New consensus semantics or a change of PoW are separate future work, not a fallback inside this phase or the first A update.

This phase owns G1, mining/network qualification for G3, G5 and G7. The canonical verifier and wallet implementation belong to Phases 0–1. Service persistence, browser checks and release operations belong to [Phase 3](PHASE_3_SERVICES_RELEASE.md). Pool accounting, public faucet, additional ASIC families and private coinbase rewards are not first-release dependencies under the accepted Stage B sequence; RQ-18/G9 still requires an explicit Mainnet decision on whether that remains acceptable.

## 2. Source evidence and assumptions

**Current source snapshot:** Qaspa master `cc6c26cdac4b94893aa173c37cde4cf9a4d49e56` (8 Dec 2026). The observations below are not approved launch parameters or a qualified public-network profile. Older `66aef64f` references are historical and must not be copied as current implementation evidence.

| Observed current boundary | Planning consequence | Current source |
|---|---|---|
| `MAINNET_PARAMS` still selects inherited `GENESIS`, Kaspa `NetworkId` and Kaspa DNS seed domains; it currently sets `pq_chain_id: None`. | P2-01/P0-03 must define independent Qaspa genesis, immutable Chain ID, signing/network binding and Qaspa seed profile. A display prefix or compiled PQ code path is not proof that Mainnet has a chain-bound PQ identity. | [Mainnet parameters](https://github.com/qaspa-org/qaspa/blob/cc6c26cdac4b94893aa173c37cde4cf9a4d49e56/consensus/core/src/config/params.rs), [genesis](https://github.com/qaspa-org/qaspa/blob/cc6c26cdac4b94893aa173c37cde4cf9a4d49e56/consensus/core/src/config/genesis.rs), [network ID](https://github.com/qaspa-org/qaspa/blob/cc6c26cdac4b94893aa173c37cde4cf9a4d49e56/consensus/core/src/network.rs) |
| Mainnet coinbase payload configuration currently sets a 150-byte miner script public-key limit and a 204-byte maximum payload. | Qualify the final compact PQ destination through actual payload serialization and coinbase construction; test script and total payload boundaries. Do not assume the inherited limit is the final public profile. | [Mainnet parameters](https://github.com/qaspa-org/qaspa/blob/cc6c26cdac4b94893aa173c37cde4cf9a4d49e56/consensus/core/src/config/params.rs), [coinbase](https://github.com/qaspa-org/qaspa/blob/cc6c26cdac4b94893aa173c37cde4cf9a4d49e56/consensus/src/processes/coinbase.rs) |
| Coinbase construction pays each eligible blue mergeset block's subsidy plus fees to that block's script; red mergeset rewards are aggregated to the current merging block's miner script, with non-DAA red blocks contributing fees only. | Reward/pool accounting must reconstruct actual accepted coinbase outputs/outpoints across blue/red/non-DAA cases; a found-block or share event is not itself the realised payout ledger. | [Current coinbase construction](https://github.com/qaspa-org/qaspa/blob/cc6c26cdac4b94893aa173c37cde4cf9a4d49e56/consensus/src/processes/coinbase.rs) |
| Coinbase maturity is checked as `entry.block_daa_score + coinbase_maturity > pov_daa_score`; current Mainnet profile uses 10 BPS and 100 seconds, yielding 1,000 DAA-score units. | Preserve the actual UTXO entry DAA score and validator point-of-view score. Test before, at and after the predicate; do not substitute blue-score depth, containing-header score, wall-clock elapsed time or a generic block count. | [Contextual validator](https://github.com/qaspa-org/qaspa/blob/cc6c26cdac4b94893aa173c37cde4cf9a4d49e56/consensus/src/processes/transaction_validator/tx_validation_in_utxo_context.rs), [DAA maturity formula](https://github.com/qaspa-org/qaspa/blob/cc6c26cdac4b94893aa173c37cde4cf9a4d49e56/consensus/core/src/config/bps.rs), [Mainnet profile](https://github.com/qaspa-org/qaspa/blob/cc6c26cdac4b94893aa173c37cde4cf9a4d49e56/consensus/core/src/config/params.rs) |
| PQ input eligibility is gated by `pq_chain_id.is_some()`, while current Mainnet parameters set `pq_chain_id: None`. Mempool standardness separately has a `pq_only` output-policy flag. | Do not infer that a strict-PQ public Mainnet profile is active because code contains a PQ branch. P0-03/Phase 0 must wire the selected immutable identity and strict-PQ policy into the actual release profile, then test consensus and mempool behavior separately. | [Contextual validator](https://github.com/qaspa-org/qaspa/blob/cc6c26cdac4b94893aa173c37cde4cf9a4d49e56/consensus/src/processes/transaction_validator/tx_validation_in_utxo_context.rs), [mempool standardness](https://github.com/qaspa-org/qaspa/blob/cc6c26cdac4b94893aa173c37cde4cf9a4d49e56/mining/src/mempool/check_transaction_standard.rs), [Mainnet parameters](https://github.com/qaspa-org/qaspa/blob/cc6c26cdac4b94893aa173c37cde4cf9a4d49e56/consensus/core/src/config/params.rs) |
| Genesis DAA scores and subsidy scheduling retain upstream historical assumptions. | Recompute the manifest/supply model for the fresh chain; do not copy checkpoint, DAA offset or activation values as new-chain defaults. | [Current genesis](https://github.com/qaspa-org/qaspa/blob/cc6c26cdac4b94893aa173c37cde4cf9a4d49e56/consensus/core/src/config/genesis.rs), [subsidy logic](https://github.com/qaspa-org/qaspa/blob/cc6c26cdac4b94893aa173c37cde4cf9a4d49e56/consensus/src/processes/coinbase.rs) |
| Mempool standardness has separate transaction-version, mass, signature-script, output-class and dust checks; PQ-only mode changes which output class is relayable. | Qualify normal-policy relay separately from VM/consensus validity and record exact profile flags. A direct VM test or relaxed mempool profile does not prove public relay. | [Current mempool standardness](https://github.com/qaspa-org/qaspa/blob/cc6c26cdac4b94893aa173c37cde4cf9a4d49e56/mining/src/mempool/check_transaction_standard.rs) |
| Bridge documentation still contains inherited Kaspa terminology, address examples and miner-specific job-format notes. | Treat it as an upstream operational guide, not a Qaspa release specification. Qualify each ASIC model/firmware using final Qaspa address, chain identity, job and reward rules. | [Current bridge guide](https://github.com/qaspa-org/qaspa/blob/cc6c26cdac4b94893aa173c37cde4cf9a4d49e56/bridge/docs/README.md) |

**Historical size note:** PR #19's 37-byte output, approximately 3,739-byte witness and proposed 4,000-byte class limit are historical proposal values, not the current Stage B implementation target. PR #19 is a deferred Stage A invoice proposal. Use the merged Core candidate's [current PQ Payment v1 spec](https://github.com/qaspa-org/qaspa/blob/cc6c26cdac4b94893aa173c37cde4cf9a4d49e56/docs/protocol/PQ_PAYMENT_V1.md) and [reference corpus](https://github.com/qaspa-org/qaspa/blob/cc6c26cdac4b94893aa173c37cde4cf9a4d49e56/testing/fixtures/pq_payment_v1.json), and rederive sizes from those exact vectors.
## 3. Dependency order without a funding cycle

1. Phase 0 produces the shared specification and separate local/demo/public chain profiles. Its proposed artifacts are `docs/protocol/PQ_PAYMENT_V1.md` and `testing/fixtures/pq_payment_v1.json` with a small schema/README.
2. P2-01/P2-02 establish a local independent profile and reproducible genesis.
3. P2-03 publishes its minimum valid PQ funding artifact before its final spend/restore checks. This unblocks Phase 1's real money path without a package dependency cycle. A software miner on a controlled local network is sufficient for this early handoff.
4. Phase 1 completes ordinary signing, send/change and recovery against those UTXOs; P2-04 qualifies network relay/resources.
5. P2-05–P2-08 qualify the candidate mining route, hardware, reward edge cases and network recovery before its public release.
6. P2-09 preserves the B compatibility fixture consumed by Phase 4.

Physical ASIC access is not a prerequisite for implementing the local chain, serializer, signer or service tests. Software mining can qualify the Public Testnet route. Physical model and firmware claims require a separate hardware result. Do not insert spendable UTXOs directly into the database or bypass validation to obtain a green money-path result.

### Parallel work and concrete handoffs

| Lane | Can start with | Must wait for | Handoff to the next owner |
|---|---|---|---|
| Identity/genesis and deterministic reward fixtures | P0 candidate identity/economics and selected upstream baseline | Final numeric decisions before qualifying a release profile | Profile/configuration digest, canonical genesis and expected reward ledger |
| Minimal PQ reward/template integration | P0 output candidate plus P1's durable, covered destination creation | Working consensus output recognition/verifier before claiming valid funds | P2-03 funding checkpoint with real outpoints; no complete-wallet prerequisite |
| Wallet send/restore and service parser work | P0 vectors; existing modules and harness | Real P2-03 funds for the integrated payment test | P1 signed transaction/restore results and P3 views of the same fixture IDs |
| Bridge adapter and reproducible packaging | Profile, final address candidate and template interface | Named hardware only for the physical-device result | Node/bridge versions, job-to-block trace and tested configuration |
| Network/reorg qualification and public release | Working money path and deterministic fixtures | Applicable final resource, review and physical-device gates for public B | Common accepted-state checkpoints, recovery evidence and preserved B artifacts |

Use the shared protocol corpus and the existing E2E evidence manifest for these handoffs. A short fixture record may be extended as checks finish; it must not be regenerated under new IDs merely to cross a team boundary. Do not add a separate network orchestration framework, scheduler or funding service.

## 4. Work packages

### P2-01 — One chain identity from configuration to operator tools

**Inputs:** Phase 0 identity, address rules, selected upstream baseline and profile contract.

1. Enumerate chain-sensitive boundaries: genesis/parameters, P2P discovery/handshake, RPC server information, data directories, wallet connections, bridge node/payout parsing, service configuration and release manifests.
2. Define explicit local development, demonstration testnet and public-release profiles. Isolate genesis/Chain ID, database directories and peer discovery; a network label alone is insufficient.
3. Expose expected immutable identity through existing node information/configuration surfaces, adding the smallest explicit field/check where missing. No identity service or plugin registry is needed.
4. Verify identity before accepting payments, serving mining jobs or showing a balance. Unknown or mismatched identity blocks the affected operation and produces a clear unavailable/wrong-network state.
5. Replace inherited seed/address examples in the release profile with reviewed Qaspa configuration; the current source audit shows Kaspa Mainnet/Testnet seed domains are still inherited. Development profiles use explicit local peers and cannot silently discover a public network.
6. Bind persistent data to its profile. Reject an accidentally reused directory without deleting or rewriting its contents.
7. Revalidate immutable identity after RPC reconnect, node replacement and bridge reconfiguration. A cached network label, `isSynced`, server version or P2P instance ID cannot replace genesis/Chain ID validation. Mark the affected component unavailable until the new connection is checked.
8. Keep development parameters in an explicit profile with separate storage. A test-only relaxation must appear in the evidence record and cannot qualify the public configuration.
9. Reject a peer with the wrong immutable Chain ID/genesis during the P2P identity handshake, before address gossip, IBD or block relay. Add negative Qaspa↔Kaspa Mainnet and Qaspa↔Kaspa Testnet cases; a protocol-version mismatch or matching network label is not identity evidence.
10. Define public-profile peer-address admission separately from private/dev profiles. Test loopback, unspecified, private, link-local, documentation, multicast and reserved ranges; explicit local/private peers remain usable only where the selected profile/configuration allows them. Record whether seed/gossip source provenance is retained or explicitly accepted as a trust limitation.

**Source surfaces:** `consensus/core/src/config/params.rs`, `consensus/core/src/config/genesis.rs`, `protocol/`, `rpc/`, `kaspad/`, `bridge/` and their wallet/service consumers. Resolve exact implementation files against the selected baseline.

**Completion:** component identity matrix; clean start/restart; controlled wrong-profile/wrong-genesis checks at node, wallet, bridge and API boundaries, including reconnect; Qaspa↔Kaspa P2P rejection before address gossip/IBD/relay; and public-vs-private peer-address admission/gossip tests. Record which exact immutable fields each component checked and where they came from. A `qaspa` label with a mismatched immutable identity must not pass.

### P2-02 — Reproducible genesis, emission and difficulty parameters

**Inputs:** P2-01 and resolved Phase 0 consensus/economic decisions. Fresh genesis and no premine are accepted directions; concrete values must still be materialized and reviewed.

1. Produce a versioned manifest of every field affecting genesis, validation, supply, maturity, timing, difficulty, activation and pruning, with units and derivations.
2. Identify inherited historical constants such as checkpoint DAA scores, subsidy offsets and previous activation schedules. Decide each explicitly for the fresh chain; do not apply blanket zeroing.
3. Generate genesis through canonical serialization/hashing and independently reconstruct identical bytes/hash on a clean build.
4. Calculate subsidy and cumulative supply with an independent integer-arithmetic reference. Cover phase boundaries, selected block-rate changes, rounding and eventual tail/termination behavior.
5. Audit genesis and first rewards for unaccounted spendable allocation. Distinguish genesis payload data from spendable outputs.
6. Simulate start-up, low-hashrate/stalled periods and controlled hashrate changes under selected DAA rules. Record block intervals and recovery; do not infer a throughput guarantee from a short successful run.
7. Publish the manifest/vectors with the candidate. Changes invalidate affected identity/consensus/reward qualification.
8. Separate prelaunch candidate regeneration from a durable released chain. Before release, changing a candidate genesis changes its profile and invalidates its dependent fixtures. After public history/funds exist, do not reset genesis, rewrite supply or replace UTXOs as a release rollback. Any future consensus change needs its own approved design and activation plan; first A has none.

**Minimum manifest contents:** genesis header/payload and hash; genesis DAA/blue-score assumptions; Chain ID and address/network binding; emission start, interval, unit, rounding and terminal behavior; consensus block-rate/DAA/maturity parameters; activation selections; pruning/history requirements; and a digest of the canonical configuration. Keep this as one release manifest with linked derivations, not a new configuration registry. Record any value still provisional and the package that measures or resolves it.

**Completion:** two clean-build genesis hashes, complete parameter manifest, independent supply calculation and DAA/boundary report. This task list does not approve numerical emission or activation values.

**Scope:** open fair launch remains the default. Whitelisted miners, new PoW and slow-start economics are separate proposals. An emission ramp does not guarantee exclusion of large external miners.

### P2-03 — Compact PQ rewards and valid development funding

**Inputs:** implementation-ready P0 candidate with deterministic output/verifier semantics, P2-01/P2-02's local profile and Phase 1's minimal durable, backup-covered key/address creation. The complete wallet send/restore path and final public resource freeze are not required for the funding handoff. Repeat affected qualification after a candidate change.

1. Make block-template construction accept the same canonical destination as an ordinary B payment. The compact script does not embed invoice IDs, a persistent wallet identity or a full long-term key.
2. Validate payout chain, output version, length and PQ semantics before mining. Reject unsupported/classical routes under the strict-PQ profile without substituting a default destination.
3. Exercise payload encode/decode and actual coinbase construction. Check miner-script and overall payload limits, boundary errors and canonical round trips.
4. Cover consensus reward paths as well as bridge input validation. Miner-provided scripts in accepted history must not bypass the selected PQ policy when subsequent reward outputs are constructed.
5. Mine valid development blocks to the ordinary wallet and record the real maturity condition and accepted UTXOs.
6. Publish the initial funding artifact immediately: configuration digest, destination/key reference, block/accepting-block IDs, outpoints and expected maturity transition. Phase 1 can now implement and test spending/restore against valid funds. Use only explicitly non-production test material.
7. Once Phase 1's actual signer and recovery path are ready, reject an immature spend, execute a mature spend, relay it to another node and restore/spend a second reward. Add these transaction/results references to the existing artifact.

**Funding record:** include profile/genesis and fixture digest; destination script/address and a non-secret reference to the covered test key; producing block and coinbase ID; reward output index/value; accepting context where applicable; UTXO `is_coinbase` and actual entry DAA score; separately recorded containing-header score, configured maturity and validation/observation point of view. Mining a block does not imply its payload immediately pays that same miner: derive the actual reward outpoints from consensus state and P2-07's ledger. Backup files/test secrets remain visibly non-production and separate from public logs.

**Funding handoff:** accepted compact reward UTXOs and the documented maturity/identity fixture exist. This checkpoint unblocks Phase 1 without requiring its completed send/restore implementation.

**Full completion:** immature-spend rejection, valid mature spend/relay and restored-wallet spending of a second reward. These close the Phase 1/2 integration join; they are not prerequisites for producing the funding artifact. Physical hardware remains a separate qualification.

### P2-04 — Relay, fees and resources for the shared PQ class

**Inputs:** Phase 1 signing/class-aware policy/fee implementation and P2-03 funds.

1. Pass the frozen witness through contextual mempool admission and peers using normal B configuration. Record referenced UTXO class and serialized size.
2. Check the agreed whole-witness boundary separately from element, transaction and block limits. Public B rejects monetary classes excluded by its supported-type policy at every size. Historical legacy-class cap checks belong only to explicitly declared development/compatibility profiles or focused tests that still support those classes; preserve their bounds instead of globally enlarging limits. A passing legacy-size test is not permission to create or spend that class in public B.
3. Exercise 1–7 input shapes and the final admitted size/mass boundaries, change, send-all, dust, insufficient fee and change disappearance at fee boundaries. Expected admission follows final mass formulas; do not promise a fixed input count independent of transaction shape.
4. Compare wallet estimates, node calculations and block-template selection for the same transactions. Include a consensus-valid transaction outside relay policy to make the two contracts explicit.
5. Measure verification cost and CPU/RAM/bandwidth per transaction on minimum candidate hardware. Include bounded defensive invalid-input fixtures on a controlled network.
6. Record fee/mass/sigop calibration with raw measurements and propose release thresholds with rationale to P0-10. P0-10/P0-15 own the final frozen values; P1-03 and P2-04 supply measurements. Do not adjust thresholds after failure merely to obtain PASS.
7. Recheck adopted upstream mass/policy changes against the frozen shared B/A contract.

**Measurement sequence:** first inventory the selected baseline's applicable consensus and relay limits; then run the same serialized fixtures through wallet estimation, mempool admission, peer relay and template selection; finally measure sustained bounded workloads on the declared minimum host. Record implementation SHA, CPU/platform, build mode, transaction shape, witness/public-key bytes, mass/sigops, verification time distribution, peak RSS, queue depth, bandwidth and recovery after the workload ends. Report the number of observations and errors. Separate one-time initialization from steady-state work and do not convert a short benchmark into a production TPS guarantee.

Use cheap bounded parsing/version/length checks before expensive cryptographic work where the consensus contract allows it. Reuse existing admission/concurrency/queue controls and specify their selected values or an explicit calibration owner; no new scheduling layer is required. A consensus size rule, a local relay admission rule and an operator capacity limit are different controls and must be labeled separately. Retry/load tests are finite, controlled and defensive; they must also show that ordinary valid payment processing resumes within the predeclared qualification bound.

**Stop condition:** unresolved verifier cost or a normal B transaction requiring a permissive relay flag keeps this package unqualified. Benchmark work may start with candidate resource values; final G0 freezes them only after measurements. First A must remain within these released B rules, including transaction/witness sizes, fee policy and ordinary relay behavior.

**Completion:** serialized fixtures, wallet/node mass comparison, peer/block results and resource report at an exact SHA. Generic service transactions or a permissive test-only stealth flag do not qualify this package.

### P2-05 — Stratum and mining-job integration

**Inputs:** P2-01 and P2-03's funding/template handoff, selected bridge build and one target device/firmware. Bridge integration does not wait for the completed wallet restore test.

1. Trace payout address through bridge parsing, node template request, miner data and submitted block. Check immutable node identity before serving jobs.
2. Preserve selected kHeavyHash/header/job semantics. Adapt the existing bridge's identity/payout contract rather than adding a second miner or changing PoW for privacy.
3. Verify final address length/characters survive worker-name parsing and device username limits. If firmware cannot carry the address, review an explicit bridge-configured payout mapping; never truncate it or silently redirect funds.
4. Check target/difficulty conversion, byte order, timestamp/nonce/extranonce handling and stale-template invalidation against node-validated work. Select the correct device protocol mode.
5. Exercise node disconnect/reconnect, wrong-network endpoint, stale work, duplicate submission and clean shutdown with local fixtures. Report rejection causes without logging wallet secrets.
6. Publish the minimal solo-mining configuration and exact node/bridge/device versions.

Bind each outstanding job to the checked node/profile, template identity, payout script and active bridge configuration. On endpoint/profile/payout or device-mode change, invalidate affected outstanding jobs before issuing new work; reject old submissions against their original identity instead of relabeling them as current. A reconnect may retain a job only when the selected protocol explicitly allows it and its original binding is still valid. Keep this state in the existing bridge job lifecycle.

Separate three outcomes in logs and evidence: a protocol-valid share, a node-accepted block, and an accepted mature reward controlled by the intended wallet. Record the reason and retry behavior when the node is unavailable, a template expires or a submission response is lost. A retry uses the original block identity; duplicate submission must not produce duplicate reward/accounting claims. A firmware-compatible configured payout mapping, if needed, is explicit operator configuration whose tested destination is shown before mining; it is not pool accounting or a dynamic payment-routing service.

**Completion:** trace from a generated job to the exact node-accepted block, payout script and resulting wallet reward. Connection, accepted share or dashboard counter alone is insufficient.

### P2-06 — Physical ASIC qualification

**Inputs:** P2-05, exact release-candidate node/bridge/wallet artifacts, authorized hardware access and intended controlled network profile. Qualify the exact software and configuration before making hardware compatibility claims. Public Testnet may open with a qualified software route while this work remains pending.

1. Record model, firmware, relevant settings, bridge configuration, node build and genesis/Chain ID.
2. Mine a node-accepted block through that candidate bridge route; obtain reward outpoints from the authoritative node state.
3. Reach the actual maturity condition and spend the reward using the ordinary PQ wallet. Confirm accepted state on a second node and in Phase 3's explorer integration.
4. Restart device/bridge; verify correct new work and payout without replacing accounts or keys.
5. Preserve sanitized configuration/logs, hashes and repeatable operator instructions.

**Completion:** hardware-specific G5 evidence for accepted work, mature PQ reward and valid spend. Simulators/software miners remain lower-level evidence.

**Scheduling:** unavailable hardware leaves this specific result open, while implementation and local/demo qualification continue. This plan does not authorize hardware purchases, paid hashrate or publication of a network.

### P2-07 — BlockDAG reward, maturity and acceptance edge cases

**Inputs:** P2-03/P2-04 and a deterministic controlled DAG fixture.

1. Build a small controlled DAG with distinct covered test destinations for the relevant miners and fee-paying transactions. Keep block relationships, rewards and expected acceptance in the existing consensus fixture format; no new DAG simulator is required.
2. Derive the expected ledger independently of the function under test. At the inspected baseline, eligible blue branches pay the source block's recorded script with subsidy plus fees; excluded non-DAA blues do not enter that loop; the red aggregate pays the merging miner, with fees-only treatment for non-DAA reds. Reconcile these rules with the chosen upstream baseline before qualification.
3. Exercise zero reward/empty aggregate branches, fee allocation and the selected arithmetic bounds. Assert exact output count, order where consensus requires it, script/version, value and ownership. Do not create expected results merely by calling the same production reward builder a second time.
4. Verify every resulting spendable reward uses the required compact PQ contract, including scripts supplied by earlier miners and imported/synced blocks. The payload acceptance rule and later reward-output construction must enforce the same supported monetary policy.
5. Evaluate the actual contextual maturity predicate. In the inspected validator, a coinbase input is immature while `entry.block_daa_score + coinbase_maturity > pov_daa_score`. Test one score before, exactly at and one score after the resulting boundary, using the selected baseline's valid score/arithmetic domain. Record the point of view used by mempool validation and by block validation; do not substitute a displayed tip height or elapsed time.
6. Repeat the relevant cases after restart and a controlled acceptance change. Recompute outpoint presence, maturity and wallet spendability. A pending spend whose source becomes unavailable is no longer counted as available funds; reacceptance restores monetary state once, without manufacturing a second receipt.
7. Feed the same ledger/IDs/checkpoint into Phase 3. Keep block observation, transaction acceptance, current UTXO state and wallet spendability separate. API confirmation labels are derived presentation and cannot redefine consensus.

**Expected ledger fields:** source block/miner destination, subsidy and accepted fee contribution, blue/red/non-DAA branch, resulting coinbase/outpoint/value/script, accepting context, actual UTXO entry DAA score separate from the raw containing-header score, maturity boundary, and expected present/spent state at each fixture checkpoint. Use the [detailed reward and context contract](../details/CHAIN_ACCOUNTING.md). Only public test identifiers and integer values belong in the shared ledger. The Phase 1 backup/recovery owner supplies key coverage evidence instead of duplicating key storage here.

**Completion:** fixture DAG/identifiers, expected reward ledger, per-outpoint maturity/ownership checks and node/wallet agreement across history changes.

### P2-08 — Multi-node, restart, reorganization, sync and pruning

**Inputs:** local B money/reward path and three independent node instances.

1. Start nodes with separate directories and identical profile. Broadcast through one and verify propagation, accepted inclusion and UTXO results at the others.
2. Exercise delayed peer, restart, controlled temporary partition and reconnection. Measure convergence against authoritative accepted-state queries, not only matching displayed tips.
3. Restore a wallet and spend after convergence. Cover pending, accepted, removed and reaccepted transactions without double-counting payments/rewards.
4. Add a fresh node after history exists; verify initial synchronization and the final UTXO/acceptance state. Record the history/proof mode used.
5. Define the supported pruned-node recovery boundary. Test current-funds recovery using supported UTXO/index data and separately test full historical reconstruction from the native archive under the [project-operated history policy](../QASPA_MVP.md#project-operated-history-retention--owner-direction-13-december-2026). An Explorer index is a supplementary derived view; current balance recovery does not imply complete history.
6. Handle unavailable/stale history sources or an unserviceable cursor explicitly. Choose a supported recovery source instead of silently showing incomplete history as complete.
7. Check incompatible chain/protocol and database/profile mismatch against the frozen rules without disabling validation for convenience.

Use independent process/storage directories and compare a common observation checkpoint or a controlled quiescent fixture state. A node can have additional observed DAG blocks while agreeing on the relevant accepted ledger; conversely, matching a displayed tip is insufficient. Record node identity, checkpoint/point-of-view score, expected outpoints and accepted transaction IDs, plus a bounded convergence deadline selected before the run. If convergence fails, retain each node's last state and diagnostics rather than resetting the fixture and reporting success.

For restart/IBD, declare what data is required: current UTXO proof/index, retained native blocks/archive RPC, and any independently restorable derived index. Validate the configured source's identity, block/body integrity, accepted-ordering context and actual range before rescan/backfill. Test an unavailable old cursor, a partially synchronized replacement node and an archive outage. Existing funds that can be verified through supported UTXO data may still be recoverable while full transaction history remains incomplete; the wallet/service contract must display those guarantees separately. Recover from a supported checkpoint/source without silently wiping data or changing genesis.

Project-operated launch/reference/archive nodes use `--archival` from genesis. P2-08 supplies the native coverage and recovery evidence for at least two complete copies in independent host/storage failure domains, coordinated with P3 backup/runbook qualification. Prove a replacement restored onto separate storage has the declared genesis-to-checkpoint bodies and reproduces the accepted effects, then continues correctly. A late/pruned IBD peer remains explicitly incomplete until its missing history is recovered; it must not replace the last complete source. Ordinary participant pruning and the existing pruned-node negative fixtures remain supported. These are existing G7 recovery assertions, not a new storage protocol or blanket no-pruning rule.

**Completion:** node builds/topology, checkpoints, accepted transaction/outpoint results, recovery results and documented pruning/archive assumptions. Services use the same identity and acceptance boundary.

### P2-09 — Preserve the released B compatibility fixture for A

**Inputs:** B candidate passing applicable G1/G3/G5/G7 checks.

1. Preserve the qualified candidate B binaries/configuration and a controlled fixture containing ordinary receives, change, immature/mature rewards and wallet backups. Any fixture keys are visibly non-production. At publication, record the actual B release references for that same artifact set; only then use it as released-B compatibility evidence.
2. Record output/witness/verifier/relay contract, network fingerprint, expected balances/outpoints and artifact hashes in the evidence manifest.
3. Phase 4 creates A invoice transactions and proves that unchanged released B nodes accept, relay and mine them. Keep a B node unmodified throughout qualification.
4. Confirm existing rewards/payments remain spendable and mining destinations need no conversion. No snapshot, replacement coin or mandatory transfer of existing funds is required.
5. A feature that needs different consensus or relay semantics leaves the first A scope and becomes a separate future proposal. Do not disguise a failed compatibility check as a required node upgrade for invoices.

Preserve actual release binaries and their checksums, not only a source branch rebuilt later with different dependencies. The compatibility run identifies exactly which artifact is unchanged, which wallets/services changed and which fixture state existed before the update. Keep wallet/DB copies or reproducible restore inputs according to their supported schema and coverage contract; a chain snapshot must not replace the ordinary sync/spend checks.

**Completion:** preserved candidate artifact hashes and fixture contract, supplemented with actual B release references after publication. Phase 4 consumes the actual released set and performs the final A check; public release is not a prerequisite for preparing the fixture.

## 5. Scenario checklist

| Scenario | Required observation | Gate |
|---|---|---|
| Fresh profile/genesis | Clean builds agree on identity and parameters | G1 |
| PQ development reward funding | Real UTXO, enforced maturity and actual PQ spend | G2/G4/G5 integration checkpoint |
| Shared PQ transaction across peers | Normal admission, matching fee/mass and accepted state | G3/G7 |
| Physical mining route | Named device, accepted block, mature reward and spend | G5 |
| Merge-set reward branches | Correct accepted reward ledger and PQ policy throughout | G5/G7 |
| Restart/partition/reorganization | Converged accepted state and restored-wallet spending | G7 |
| Fresh-node/wallet recovery | Correct funds with an explicit history/pruning boundary | G7 |
| Preserved B fixture | Released B artifacts for unchanged-node A checks | G6 prerequisite |

Separate local fixture, simulated network, physical hardware and public-network evidence. Missing or skipped required scenarios are not PASS. Record exact SHA and network/configuration digest; requalify affected packages when consensus, signer, serialization, policy or configuration changes.

### Failure and recovery checks

| Failure or boundary | Required behavior | Evidence / owner |
|---|---|---|
| Wrong chain or reused data directory at startup/reconnect | Stop the affected operation; preserve the old data and identify the mismatch | P2-01 identity fields and observed rejection, consumed by wallet/services |
| Reward payload fits one limit but violates another or selects an unsupported monetary class | Reject under the frozen consensus/profile rule; no classical/default-payout substitution | P2-03 serialized payload, node result and candidate contract reference |
| Earlier miner's destination reaches a blue/red reward path | Apply the same allowed script semantics as locally requested rewards | P2-07 distinct miner scripts and exact output ledger |
| Coinbase spend immediately before/at/after maturity | Match the selected contextual score predicate; UI and mempool agree with the node's point of view | P2-07 outpoint/score/result triples |
| Resource fixture exceeds a frozen B bound | Deterministic rejection under the named bound; bounded processing and resumed valid traffic | P2-04 policy/consensus classification plus measurement record |
| Bridge endpoint, payout or job configuration changes | Check new identity, invalidate incompatible work, issue new jobs bound to the intended destination | P2-05 old/new job trace; no wrong-destination accepted block |
| Submission succeeds but acknowledgement is lost | Reconcile by original block identity; do not create a second reward claim or alter the payout | P2-05 node observation and duplicate/retry result |
| Device connects and submits shares but finds no accepted block | Report only connection/share evidence; hardware reward gate remains open | P2-06 named device record and explicit missing result |
| Restart/partition changes accepted history | Reconcile actual outpoints and pending spends; eventually agree at the declared checkpoint or fail with diagnostics | P2-08 node/wallet ledger comparison; P3 consumes the same IDs |
| Pruned or lagging source cannot answer the needed history range | Preserve verified data; show partial/unavailable history and choose a supported recovery source | P2-08 source/range evidence and restore outcome |
| Candidate genesis/consensus parameters change | Regenerate the affected candidate evidence; never reuse an old PASS under the new digest | P2-02 manifest revision and affected-package list |
| First A is rejected by an unchanged released B node | First-A compatibility fails; defer incompatible semantics rather than requiring a node upgrade | P2-09 artifact hashes and Phase 4 result |

These cases belong in existing unit/integration/E2E facilities. Run expensive multi-node/hardware scenarios only for their concrete qualification or a relevant changed boundary; do not repeat all suites for unrelated documentation or UI changes.

## 6. Estimates and ownership

Subjective ranges cover changed handwritten code, tests and configuration. They exclude copied upstream code and the canonical verifier/signer/policy implementation already counted in Phase 1. These are neither commitments nor security ratings.

| Work group | Incremental LOC | Complexity /10 | Expected reliability after qualification /10 | Estimate confidence /10 |
|---|---:|---:|---:|---:|
| Identity/genesis/parameter manifests and deterministic checks | 400–900 | 7 | 9 | 5 |
| Reward integration and DAG/maturity fixtures | 450–1,000 | 8 | 9 | 5 |
| Bridge adaptation and hardware evidence harness | 250–650 | 6 | 9 | 5 |
| Network/reorg/sync/compatibility and resource qualification | 550–1,200 | 8 | 9 | 4 |
| **Phase-specific envelope** | **1,650–3,750** | **8** | **9** | **5** |

Hardware access and observation time are separate from LOC. Phase 1 owns class/policy code; this phase adds mining and multi-node qualification, avoiding duplicate estimates. Re-estimate after the reward-funded two-wallet slice and reuse review of PRs #18–#20.

The deeper failure and handoff detail refines this envelope; it does not add a second set of LOC for shared fixtures, manifests or existing bridge/indexer work. If implementation exposes an actual new subsystem need, name its affected package and re-estimate explicitly before expanding scope.

The consensus/network owner closes P2-01–P2-04 and P2-07–P2-09; the mining integration owner closes P2-05/P2-06. One package owner assembles evidence when several contributors participate. No new organizational layer or generic upgrade framework is required.

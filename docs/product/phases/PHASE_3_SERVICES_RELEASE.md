# Phase 3 — Service Consistency, Demonstration and Release Qualification

**Status:** Detailed implementation/qualification plan; no runtime PASS or public launch is implied.

**Release:** Stage B explorer/operator path, designed so the first Stage A needs no new on-chain parser, forced reindex or mandatory node/miner upgrade.

**Parent:** [Product plan](../QASPA_MVP.md). Dependencies: [Phase 0](PHASE_0_PROTOCOL_FREEZE.md), [Phase 1](PHASE_1_PQ_WALLET.md), [Phase 2](PHASE_2_MINING_NETWORK.md), [upgrade compatibility](../UPGRADE_COMPATIBILITY.md), [acceptance](../MVP_ACCEPTANCE.md).

**Detailed data/control contract:** [Chain, reward and service accounting](../details/CHAIN_ACCOUNTING.md) defines canonical rows, accepted delta/cursor units, SQL/wire ranges, current UTXOs versus historical receipts, query budgets and capability readiness. It includes the refreshed PR #20 reuse boundary.

**Avoid future Explorer/indexer rewrite:** [S cross-component handoff matrix](../research/MVP_DECISION_IMPACT_AND_HANDOFFS_2026-12-07.md). Preserve node-authoritative accepted money, exact script version/bytes, canonical txid/outpoint and full-hash provenance where needed, integer sompi, and incomplete/accepted/removed views. Do not duplicate MuHash/a future root in SQL or advertise fully PQ-verified chain state from an address label. Changing an internal UTXO commitment should not require reindexing accepted monetary tables unless an actual on-chain fact changes. Services' disposable-key live E2E is valuable but not backed-wallet H2/H4 or authoritative covered-reward H3; keep independent S fixes moving.

## 1. Result and minimal architecture

The existing node → indexer → PostgreSQL → REST API/Socket.IO → browser path must show consistent chain, accepted transactions, balances and UTXOs for the same declared view and accounting category as the wallet/node comparison. Current virtual UTXOs, a closed selected-chain acceptance prefix and wallet-available funds are distinct views; label their authority and lag rather than assuming a matching tip makes them equal. Restore, restart and reorganization must repair the declared view without duplicate balances or silent history gaps. Release artifacts and operator instructions must reproduce the qualified configuration.

Reuse these existing components. Do not add a new message bus, payment service, invoice registry, blockchain gateway, migration platform or second explorer. The node owns consensus and acceptance; the indexer stores/reconciles it; API/socket/browser expose that result. Services never need invoice private keys, invoice-to-owner mappings or a new public "private transaction" type for Stage A.

The [owner-approved project archive policy](../QASPA_MVP.md#project-operated-history-retention--owner-direction-13-december-2026) applies to launch operations: project-operated nodes retain native history from genesis, with independent complete copies and verified restoration. Explorer/PostgreSQL is supplementary. Its rows neither replace native block/transaction history nor make an unverified archive authoritative.

For the first A update, a fresh invoice destination is the same B output type. Keep B APIs, indexers, databases and nodes unchanged wherever their existing contracts suffice. A wallet UI update does not justify a chain-wide reindex or database migration. Optional new service features must be justified separately and remain compatible with unchanged B nodes.

## 2. Source evidence and workstream intake

| Evidence snapshot | Confirmed boundary | Required action |
|---|---|---|
| [Service overview at master `66aef64f`](https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/services/README.md) | Existing explorer, Go API, Python indexer/socket, pool/faucet and service tests; PR #20 is separate integration work | Consume its qualified implementation instead of duplicating that work; retain product-specific acceptance |
| [Indexer startup](https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/services/indexer/main.py) | Resumes a saved `vspc_last_start_hash`; if missing, selects a latest virtual parent | Specify initial completeness/backfill; an empty DB is not automatically a full-genesis index |
| [Virtual-chain processor](https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/services/indexer/VirtualChainProcessor.py) | Consumes accepted transaction IDs and removed-chain blocks, updates acceptance and stores a restart cursor | Test acceptance reversals, partial processing, restart and checkpoint durability |
| [Cursor store](https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/services/indexer/helper/KeyValueStore.py) and the virtual-chain processor | The cursor helper opens/commits its own SQL session, separate from acceptance commits | A cursor must describe a durable, fully applied prefix; prove crash/replay behavior or use the existing SQL transaction for both |
| [Block processor](https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/services/indexer/BlocksProcessor.py) and [address mapper](https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/services/indexer/TxAddrMappingUpdater.py) | Ingestion commits several groups separately, flushes around batch thresholds, and address mapping has separate input/output progress | Qualify partially written groups, low-traffic tails and inputs whose referenced outputs are not yet available |
| [Indexer multi-client](https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/services/indexer/kaspad/KaspadMultiClient.py) and [client ping](https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/services/indexer/kaspad/KaspadClient.py) | Endpoint selection uses synchronized/UTXO-indexed flags; the inspected ping records version/flags/P2P ID, not an immutable genesis/Chain ID check | Validate each endpoint and its available history at connection, reconnect and failover |
| [Existing E2E Makefile](https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/services/e2e-tests/explorer/Makefile) | `seed` only prints a success message; `up` can warn about seed failure and still report readiness | Require actual verified fixtures and dependency readiness before product E2E |
| [PR #20 workflow at `30b16d0`](https://github.com/qaspa-org/qaspa/blob/30b16d0f6f046d64e62fb3314b1798cad66faa85/.github/workflows/services-explorer-e2e.yml) | Exercises the full service path, but its browser profile sets `devnet`, `kaspadev` and `VITE_ENABLE_STEALTH=true` | Add the frozen B chain/output/transparent profile; inherited stealth/devnet results cannot qualify B |
| [Socket startup](https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/services/socket/main.py) | Initializes node clients and restarts a block-delivery task | Exercise reconnect, node identity changes, missed events and browser state repair |

The pinned PR #20 branch is not merged implementation merely because it contains workflow/code. Re-read the selected head, dependent PR #18 baseline and exact test results at implementation time. Adopt only changes reconciled with the B contract. Do not overwrite another workstream's branch or treat its service E2E as PQ wallet/reward evidence.

## 3. Release levels and prerequisites

| Level | What it is for | Prerequisites and claim boundary |
|---|---|---|
| Local integration | Build/debug the shared PQ money path and service fixtures | Controlled profiles and test keys; software mining is sufficient. Report component/integration results, not mainnet readiness |
| Demonstration testnet candidate | Reproducible demonstration and external testing of explicitly qualified features | Separate testnet identity, disposable test assets, known limitations, reset policy and reliable claimed paths. Actual publication/hosting is a separate deployment action; no financial or mainnet security claim |
| Stage B public Genesis release | Durable transparent PQ chain with usable wallet, mining and operators | All applicable G0–G5 and G7–G9, including required independent review, physical-ASIC evidence, supply/genesis audit and release authorization |
| Stage A update | Optional invoices on the existing B contract | Phase 4 and same-chain compatibility evidence against released B binaries; additional privacy review; no new consensus behavior in this first update |

Run local development and demo-candidate work while hardware access or mainnet review is outstanding. Do not waive a public-release gate by relabeling a demo result. The owner has accepted the sequence, not a mainnet launch date, a hosting budget or a promise that a small initial hashrate provides mature economic security.

**Public Testnet implementation routing (owner-approved, 9 December 2026):** [owner-approved Public Testnet execution split](../QASPA_MVP.md#public-testnet--owner-approved-execution-split-9-december-2026). Artem (`artemrootman`) owns the existing W/S follow-ups (#58/#55), including Testnet-specific consumer configuration, deployment preparation, monitoring, backup and recovery under P3-05–P3-07. C/N provide the authoritative public network profile, genesis/identity and seed/bootstrap inputs; integration owns #60 coordination, combined qualification, independent operator rehearsal and actual P3-08 authorization. Use matured mined test funds and ordinary PQ transfers; defer faucet. No live deployment, hosting spend, new infrastructure subsystem or public readiness claim is authorized by this preparation.

### Parallel preparation and integration joins

P3-01 parser/amount contracts, small P3-02 indexing corrections and P3-06 packaging can proceed against the P0 candidate and existing services. P3-03 UI states can be built from the shared fixtures. Their end-to-end qualification joins P1's real payment/restore path and P2-03's early valid funding checkpoint; they do not wait for physical hardware or completion of every mining task.

Use one service owner for the coordinated indexer/API/socket/browser contract, with a contributor taking presentation or packaging independently when useful. The service owner consumes the protocol owner's canonical vectors and the wallet/mining owners' exact transaction/outpoint ledger. The release contributor assembles already produced evidence and runbooks; they do not rebuild the fixture generator or redefine acceptance. P3-05 is the integration join. P3-08 waits for all public-profile gates; P3-09 waits for the later invoice implementation and preserves the released B artifacts.

Keep artifacts in existing module tests/configuration and the shared evidence manifest. Do not introduce a background-job platform, new event bus, distributed snapshot service, general migration engine, second indexer or extra public invoice backend. Pool, faucet, additional wallet platforms and product analytics remain separately scoped.

## 4. Work packages

### P3-01 — Freeze the minimal service contracts and consume existing work

**Inputs:** Phase 0 shared protocol/vectors, a selected implementation commit and dispositions for the relevant PR #20 changes. Consume reconciled overlapping work; completion or wholesale import of that separate PR is not a prerequisite for independent service-contract implementation.

1. Record the exact node/wallet/bridge/service source commits and which PR #18/#20 changes are consumed. Review the integration diff; do not silently pick a moving branch.
2. Map every current consumer of address strings, script classes, transaction IDs, outpoints, network labels, amounts, scores and accepted-state fields. Existing source surfaces are `rpc/`, `services/indexer/`, `services/api/internal/`, `services/socket/` and `services/explorer/`.
3. Define the smallest shared wire contract and canonical examples in Phase 0's proposed `docs/protocol/PQ_PAYMENT_V1.md` and `testing/fixtures/pq_payment_v1.json`. Every implemented language consumes the same valid/invalid fixtures without needing a new cross-language runtime framework.
4. Verify the final address encoding, length, checksum/version and exact network-binding behavior. Do not assume an inherited Kaspa/Qaspa prefix alias implements the selected codec. The commitment/address layout is a Phase 0 joint decision.
5. Specify integer ranges and wire representation for amounts, DAA/blue scores and counters. Use an exact representation across Rust, Go, Python, SQL and JavaScript; never route money through a floating-point JSON number. Formatting/units belong at display boundaries.
6. Give timestamps an explicit unit/time basis, hashes/outpoints a canonical encoding and pagination/cursors stable ordering semantics. Test large values and round trips, not just small balances.
7. Define observed-in-block, accepted, pending and removed states from authoritative node data. Document the selected confirmation/maturity policy; an explorer label does not redefine consensus.
8. Keep required-field failures explicit. An unsupported class may be displayed as unsupported where legitimate, but never decoded as a classical address or shown as a spendable PQ balance by fallback. Actual script version/bytes, a script-type label and a canonical address are separate fields; the inspected DTO's script-type-to-`scriptPublicKey` assignment is a concrete correction described in the detailed contract.

**Contract details to resolve before adapters diverge:** for each monetary field, declare atomic unit, permitted range, canonical wire form and SQL storage/aggregate type. Check the selected unsigned protocol range against SQL signed integer capacity; use a sufficient exact representation where needed, including sums. Browser code retains exact integers until display formatting and never round-trips a formatted balance into payment amounts. Cover zero, maximum supported value, aggregate boundaries, fractional/exponent/malformed input and negative values where forbidden. Do not infer full-width support from a small-value smoke test.

For pagination, choose a deterministic total order with a stable tie-breaker and bind the cursor to its chain/view semantics. If acceptance changes invalidate that view, explicitly restart/refetch instead of quietly omitting or duplicating records. Return explicit timestamp units or UTC-formatted instants; browser locale affects presentation only. Preserve separate fields for block observation, accepted context and current spend state rather than compressing them into one boolean confirmation label.

Follow UC-13's exact relationship between canonical transaction ID, outpoint identity, full hash and witness bytes. Deduplicate monetary entities by the consensus transaction/outpoint identity, while retaining the actual observed byte/full-hash provenance needed to identify the tested or indexed representation. If different valid witnesses share one canonical ID, they must not create a second receipt, output or spend. Do not assume canonical ID equality proves identical witness bytes or signature-validation inputs. Reuse existing transaction/block records or bounded raw fixture evidence; this distinction alone does not require a new table or public API.

**Completion:** contract mapping, common fixtures and passing serialization/parser/amount checks in every participating component. A services consumer handles future A destinations because it already handles the shared B class.

### P3-02 — Complete indexing and restart-safe acceptance

**Inputs:** P3-01, Phase 2 independent profile and deterministic reward/payment/reorg fixtures.

1. Inspect the reconciled implementation's actual ingestion, acceptance, UTXO and address-mapping paths before changing them. Bind the DB to immutable chain identity, genesis, schema version and history coverage. Refuse wrong-chain reuse; preserve the DB for inspection/recovery.
2. Validate each configured RPC endpoint's immutable identity and required methods/history range before use, including reconnect/failover. A synchronized node may lack the old cursor or retained history. A lagging same-chain replacement cannot silently reset the DB's processed checkpoint to its own tip.
3. Define first-start behavior: full history from a verified native genesis/archive source, or an explicitly bounded partial index. The project launch/reference service must complete its declared genesis-to-checkpoint backfill; partial mode remains an honest recovery/limited-capability state, not closure of that launch obligation. Capture a source checkpoint/coverage target for the initial pass. Check that the source can actually serve that range; report recovery progress and completeness separately from process liveness.
4. Adapt canonical B output/script/address decoding in the existing block/transaction/mapping paths. Persist observations idempotently by block hash, canonical transaction ID, outpoint and transaction/block relationship. The same monetary transaction in several observed blocks is counted once, while its block associations remain distinct. Apply UC-13 when witness/full-hash representations differ: retain required actual-byte provenance without turning a different valid witness into another monetary entity or assuming the canonical ID uniquely identifies every observed byte.
5. Finish prerequisites for each accepted batch before declaring it processed: the relevant transaction/output/input data and any required address mappings must be available. Mere existence of an accepting-block row is insufficient. When a referenced output is not yet loaded, defer/revisit the mapping through the existing processing path; do not advance an input counter permanently past unresolved data and report complete history.
6. Apply removed and added acceptance in an ordered batch, then advance its cursor only for the fully durable prefix. Prefer one existing SQL transaction for acceptance mutations and its cursor; if a smaller reuse-based recovery design is chosen, document its exact crash points and prove replay equivalence. Do not let concurrent acceptance tasks commit out of order. This needs a single coherent updater, not a new distributed lock service.
7. Define accepted monetary views explicitly: only accepted creation contributes an output; only accepted spending consumes it. Queries may join canonical acceptance state, or existing materialized tables may be updated/reconciled before their progress is advertised. Observed-but-unaccepted transactions must not create a spendable balance. Reorg reverses/reapplies effects once while retaining public block observations.
8. Bridge initial backfill into live polling without a gap. Reconcile/replay from the persisted checkpoint, including changes that occurred during backfill, using idempotent overlap rather than a new stream. Publish current readiness only after raw ingestion, acceptance and the required address/balance views cover the declared target. If a reorg invalidates the target, reconcile it before making the completeness claim.
9. Flush the final sub-batch after a bounded idle interval and at supported graceful shutdown. A network with one final payment must not need additional unrelated blocks to make that payment visible. Crash recovery must still be safe when graceful flushing never occurs.
10. Interrupt processing around raw-row commits, missing-reference resolution, removal/addition commits and cursor persistence; compare restarted results with clean replay. Also exercise duplicate batches, an empty delta, a missing prerequisite, a source timeout and reorg during backfill.
11. If pruning or an invalid cursor prevents continuation, retain verified local data and mark the affected coverage unavailable. Select a supported archive/checkpoint recovery path explicitly; do not automatically wipe the database or restart at the latest parent. Current-funds verification and full historical completeness remain separate guarantees.
12. Run clean backfill, live transition, restart and reorg against the same expected P2 ledger and observation checkpoints. Record ingestion/acceptance/address-view progress, not a single ambiguous "synced" flag.

**Minimal source changes:** `services/indexer/main.py`, `BlocksProcessor.py`, `VirtualChainProcessor.py`, `TxAddrMappingUpdater.py`, `helper/KeyValueStore.py`, the existing models/session code and the RPC client only where those inspected gaps remain after PR #20 intake. Add metadata or a small migration only when the selected existing representation cannot express identity, coverage or safe progress. There is no requirement for one new table/file per step.

**Completion:** clean-backfill/live-cutover, low-traffic-tail, interrupted-restart, failover and reorg results with cursor/coverage metadata and independently queried SQL/node outputs. A latest-tip-only start cannot pass a full-history claim. A stopped/erroring worker cannot remain ready merely because its process or RPC connection is alive.

### P3-03 — API, Socket.IO and browser agree on actual state

**Inputs:** P3-01's candidate contract/fixtures and P3-02's defined state/coverage interfaces for early API/UI work. The real Phase 1 wallet path and completed indexing behavior are required for integrated qualification, not for starting parser, display or unavailable-state implementation.

1. Update existing block/transaction/address endpoints to return the shared PQ class, exact amounts and authoritative acceptance/spend state. Exercise address parsing and long/unknown values at API and UI boundaries.
2. Define a minimal event envelope with chain identity, event/schema version and a usable state/cursor reference. Reuse the existing socket channel; clients can recover through existing API queries rather than requiring a new durable streaming service.
3. Handle duplicated/out-of-order events, a browser reconnect and missed reorg notifications. Refresh the affected authoritative view instead of blindly adding/subtracting balances from events.
4. Derive displayed pending/accepted/maturity states from the frozen node/API contract. A block observed by the indexer must not appear as an accepted payment merely because it has a timestamp.
5. Verify `/health` or the existing readiness endpoint checks required database access, application-level node RPC, expected chain identity and usable index progress. A healthy TCP connection or `isSynced` alone does not establish the intended chain or complete index.
6. Make the UI distinguish loading, stale/incomplete history, wrong chain, unsupported format and a verified zero balance. Use transparent Stage B labels and feature configuration; do not enable legacy stealth branding as a substitute for A.
7. Ensure logs, metrics, socket rooms and URLs contain no private keys, backup secrets or invoice-to-owner database. Record public-address query metadata limitations without claiming network privacy.
8. Preserve the same API/output-class behavior for A. Invoice rendering/payment UX can live in the wallet; the explorer must not require public invoice publication or a new "A" chain flag.

**Availability contract:** distinguish a live process from a service ready to answer the claimed view. Report the checked immutable chain identity, last fully applied acceptance checkpoint, required address/balance-view progress, declared history coverage, and measured freshness/lag. Use existing health/status responses with a small explicit extension where necessary. A dependency timeout, unsupported RPC response, dead updater or wrong-chain failover makes the affected answer unavailable/stale; cached values may be displayed only with that status. Empty/unknown data must not be coerced to a verified zero.

Keep retry behavior bounded: idempotent reads may retry within the selected deadline; a retry must recheck identity after an endpoint change. Socket messages are hints to refresh canonical state, not a second authoritative balance ledger. Debounce/coalesce duplicate refresh hints through existing client code, cap outstanding work and recover a missed sequence with one authoritative view refresh. Set payload/page/request limits in existing server/client configuration and test valid longest supported addresses. The explorer must remain usable during a socket outage when its API view is healthy.

**Handoff:** the API/browser contributor receives canonical address/amount examples, accepted-state transitions and a fixed fixture checkpoint from the service/index owner. They return exact-value rendering and stale/reorg/reconnect behavior for the same IDs. UI tests must not manufacture an independent monetary ledger that can disagree with the shared fixture.

**Completion:** API/SQL/node/browser equality for deterministic fixtures, visible new accepted payment, restart/reconnect/reorg recovery and a deliberate required-dependency outage producing an unhealthy/stale state.

### P3-04 — Small, explicit database and API evolution

**Inputs:** actual storage/contract changes found by P3-01–P3-03.

1. List each proposed migration and why existing fields cannot represent the B contract. If the schema already stores the canonical script/hash and exact amounts correctly, reuse it.
2. Prefer additive changes and a single explicit schema-version transition. Existing migration facilities are sufficient; no generic migration orchestrator or parallel legacy/new service stack is required.
3. Test old schema data upgraded to the new reader, partial migration recovery, duplicate migration invocation, and unsupported old-reader behavior. Use the smallest compatibility window needed by the chosen deployment.
4. Back up DB/configuration before a destructive migration. Validate a recovery copy and document whether downgrade is supported; an incompatible old binary must not open and corrupt migrated data.
5. Run only justified incremental backfills with progress/checkpoints. A full reindex requires a concrete semantic reason and an operator cost estimate.
6. For A over unchanged B chain data, the default is no chain-data migration or reindex. Optional off-chain invoice UI/service fields cannot force all node operators to replace their database.

For each real schema change, record old/new schema versions, supported binary readers/writers, whether old data remains readable, the safe retry point, and the tested recovery command. Take a database-consistent backup with matching chain/schema/checkpoint metadata through existing database tools. Restore it to a separate test instance and resume against the same chain before claiming recovery works. During an interrupted migration, withhold readiness for affected views; do not let an old process write incompatible data or label a partial migration as a complete index.

Prefer correcting an accepted-state query or replaying the affected retained range over a blanket rebuild. If the previous index discarded information needed for correctness, name the missing data, supported recovery source, expected disk/time cost and the operator decision required. This is a concrete exception based on data semantics, not a mandatory B-to-A migration step.

**Completion:** per-change migration matrix, tested restore/restart behavior and an explicit "no migration required" result wherever the format remains compatible. Wallet key/schema migration and covered key batches are Phase 1/4 responsibilities, not a new service-owned key store.

### P3-05 — One reproducible product E2E harness

**Inputs:** Phase 1 money path, Phase 2 local reward/network fixture and P3-01–P3-04.

1. Reuse the relevant PR #20 full-stack harness and testnet controller. Its inspected head already uses a bounded Compose wait and live indexed data instead of no-op seeding; preserve that improvement. Add explicit preparation/verification of actual PQ reward/payment/restore fixture IDs and state, correcting any remaining assumed readiness at the chosen integrated revision.
2. Pin node/service builds and the B configuration. Set the final immutable identity, address codec/output class and transparent feature scope; inherited `kaspadev`/stealth settings do not qualify B.
3. Start a clean controlled network and services. Mine valid PQ rewards, reach maturity and fund two real PQ wallets; do not substitute the existing classical faucet.
4. Execute receive, spend, multiple-input/change, restart and clean-wallet restore flows. Save exact transaction/outpoint IDs and expected balances for service assertions.
5. Query node state, SQL, REST, socket observations and browser independently for those exact fixtures. Assert both presence and values; an unrelated block or any nonempty transaction list is insufficient.
6. Include history removal/reacceptance, indexer restart, browser reconnect and an additional fresh-index backfill. Compare the resulting accepted ledger, not only screenshots or HTTP status codes.
7. Fail if a required binary, service, fixture, history range or configured transaction scenario is missing. Optional analytics may be reported separately, but cannot make a required payment/reorg scenario skip successfully.
8. Bound readiness/retry deadlines and publish diagnostics on failure. Check the condition rather than sleeping a fixed period and printing success. Cleanup may be best-effort; test assertions may not be warning-only.
9. Produce a compact machine-readable evidence manifest and human summary containing exact SHA, configuration/fixture digests, commands, outcomes and artifact links. Preserve actual failure status even if later cleanup succeeds.

**Deterministic comparison procedure:** advance the controlled network to the expected maturity/acceptance state, then record its authoritative checkpoint and ledger. Compare node, SQL, REST and browser at that checkpoint or after explicitly waiting for the service to cover it. For a fixture, temporarily pausing new mining or checking that the checkpoint remained stable across the observation is sufficient; no production snapshot protocol is required. If the chain changes during comparison, reconcile and repeat within the declared deadline. Never compare an old index balance to a later node balance and call the discrepancy a semantic failure or an accidental match a PASS.

The shared fixture record contains chain/configuration digest, exact artifact commits/hashes, public wallet test references, transaction/outpoint IDs, expected atomic values/acceptance, observation checkpoints and coverage. Link private recovery inputs only inside the isolated test environment and publish sanitized evidence. Reuse the P2 ledger instead of funding a second unexplained wallet set. Include the last small batch with no subsequent blocks, reorg during backfill, missing output before address mapping, and endpoint failover; these expose readiness gaps that a busy happy-path network can hide.

Readiness, retry, index-lag and recovery thresholds are selected for the declared profile before qualification and recorded alongside measurements. Mark unmeasured values explicitly pending. Do not invent latency/TPS targets from LOC or weaken a threshold after a failed result. Preserve failure logs and last checkpoints for diagnosis, while cleaning up only the controlled test resources.

**Completion:** deterministic full money/service path and recovery checks at one integrated commit. Component builds, queued jobs and the existence of a workflow are not this result. Hardware G5 remains a separate linked result.

### P3-06 — Reproducible release bundle and minimal operator configuration

**Inputs:** selected candidate/profile, its concrete protocol/configuration revision and available local integration results. Packaging and demo-candidate preparation proceed without physical hardware. Hardware/review evidence is required when the selected profile claims public B release qualification, as enforced by P3-08 and G5/G9.

1. Build the initial supported node/CLI-wallet/bridge target from the exact candidate with locked dependencies. Record toolchain, build inputs, checksums and provenance. Other platforms and Flutter remain separately scoped.
2. Bundle the immutable network/genesis manifest, component versions, compatible wallet/DB versions, chain-specific configuration and minimal runbook. Include the relevant Phase 0 protocol/vector version.
3. Give operators one documented configuration path and a working default topology. Avoid duplicate per-component settings that can silently disagree; generate or validate repeated identity fields from the same manifest.
4. Require explicit intended network selection at install/connect. Keep development override flags and public-release configuration clearly separate and prevent accidental use of a permissive profile.
5. Document RPC/Stratum exposure, transport/authentication choices for the actual topology, secret locations and least required network access. Do not present raw private keys in example commands or logs.
6. Publish measured CPU/RAM/disk/bandwidth requirements and index growth for the tested configuration. List seed/archive dependencies and their failure behavior. No throughput/hardware promise is inferred from upstream numbers.
7. Verify that a clean machine can install, check identity, sync, use a wallet and recover with only the bundle and runbook. No undocumented local SDK checkout, private dependency or developer environment is allowed in the claimed release path.
8. Preserve the exact qualified B candidate artifacts and fixture references. When publication occurs, record actual release references for that same set; first-A compatibility uses those released artifacts unchanged. Preparing this bundle does not wait for public publication.

For project-operated launch/reference/archive nodes, the existing bundle configuration/runbook must select `--archival` from genesis and identify the independent full copies, backup owners, protected checkpoint, cadence and lag. Validate effective settings without changing the pruning choice for ordinary users. Reuse the node's archival mode and supported consistent backup procedure; no new archive server or snapshot format is required. Retention settings and a live process do not prove the source's historical range.

The per-artifact manifest identifies source commit, toolchain/lockfiles, build feature/profile, OS/architecture/runtime assumptions, binary hash, protocol/vector revision, supported chain identity and storage compatibility. Separate consensus/relay compatibility from wallet/DB schema compatibility. A binary can speak the same protocol yet be unable to open a newer local schema; check that before opening data. Reproducibility means a documented rebuild/verification path on the claimed target, with any nondeterministic packaging metadata explained, not an unsupported promise that every archive byte will match.

Keep one working configuration path. Wallet creation, covered-key backup and payout preparation may occur before network/services start. For public explorer views, validate identity/configuration → start/sync the configured node/source → establish its declared history availability → start/resume indexer → expose ready API/socket → open explorer. Wallet balance/send waits for its configured, identity-checked and qualified discovery source; a direct-node wallet does not depend on explorer, API or indexer startup. A dedicated demo profile may use software mining. Physical-device evidence, independent cryptographic review and authorized public launch are separate gates; their absence does not prevent producing and testing this bundle.

**Completion:** repeatable clean-install record, reproducible artifact manifest and one complete operator runbook. A binary on one developer machine is not a distributable release.

### P3-07 — Demonstration candidate and operational rehearsal

**Inputs:** working local B path and the applicable P3-05/P3-06 evidence. Public demo deployment remains a separate action.

1. Prepare a dedicated demonstration profile with visibly non-production assets and an explicit reset/history-retention policy. Its address/chain identity cannot be confused with a future public-release network.
2. Demonstrate the exact claimed sequence: start/sync → mine test reward → maturity → PQ payment → explorer observation → spend → wallet restore → second spend. Display incomplete qualifications honestly.
3. Exercise operator restart, replacement of a failed node, indexer resume, database restoration, temporarily missing RPC and monitoring alerts using the documented procedure.
4. Measure resource use and estimate the selected deployment's recurring costs from an actual topology. Capacity and spending are not inferred from LOC; obtain a concrete hosting/hardware choice before any paid deployment.
5. Keep internal/demo progress independent of outstanding public-mainnet review/hardware gates. If physical hardware is absent, label the demo mining route accurately.
6. Store the demo transcript, fixture IDs, artifact hashes and remaining qualifications. Demonstration success does not authorize accepting real funds or create a token-conversion promise.

Rehearse recovery with an actual saved service backup/configuration and the Phase 1 supported wallet backup, then verify a new payment/spend after recovery. A process restart alone does not qualify lost-disk recovery. Record which data can be rebuilt from the chain, which needs an archive, and which wallet key material cannot be reconstructed from public data. Keep wallet recovery ownership in Phase 1; operators do not collect users' private backups to make the demo work.

For the launch archive obligation, restore a consistent native archive backup onto separate storage while another complete copy remains available. Verify the selected genesis/profile, declared history range, native bodies and accepted ordering/effects at a common checkpoint, then resume ingestion and rebuild the required index views through the same checkpoint. Record archive outage and a late/pruned replacement as explicit coverage cases. A service-only SQL restore cannot close native-history retention; single-host pilot evidence cannot close independent-failure-domain qualification.

**Completion:** repeatable candidate demonstration plus recovery/monitoring evidence and a concrete remaining-gap list. A testnet reset policy applies to that testnet; it is not the B-to-A migration strategy for a durable released chain.

### P3-08 — Public B release decision and launch runbook

**Inputs:** all applicable G0–G5/G7–G9 results, cryptographic review findings disposition, Phase 2 hardware/supply evidence and reproducible candidate.

1. Assemble the qualification manifest with exact implementation and artifact hashes. Every required scenario is PASS or explicitly unresolved; queued/skipped/warning-only results cannot be promoted into release evidence.
2. Confirm no stale protocol constants, unreconciled opcode allocation, unsupported signer platform or known unresolved finding invalidates the claimed shared PQ contract.
3. Reproduce genesis/supply from the public manifest and document open-participation launch conditions, mining setup and start procedure. Make the same public instructions available without privileged hidden allocation.
4. Record the concrete release date, operational owners, topology, funded capacity and launch authorization when those choices are actually made. The current planning approval is not an instruction to publish a mainnet or spend funds.
5. Publish the same qualified candidate artifact set through the project's established trusted release channel with checksums/provenance and the selected authentication/verification mechanism. Record the release references and test operator verification; do not invent a new distribution PKI merely for this feature. A changed artifact returns to the affected qualification checks before publication.
6. Exercise the incident procedure: pause unsafe wallet operations where necessary, preserve evidence and key material, restore supported service data, and communicate status through the agreed operational route.
7. State rollback limits. A service can revert only when its schema/data contract supports that version. A node binary must not be rolled back across an incompatible consensus activation; this plan's first A does not introduce such an activation.
8. After launch, verify the published artifacts/configuration and actual chain identity. Observe new rewards, PQ spends and explorer/indexer consistency, while keeping production secrets out of diagnostics. Report the scope and duration of observation instead of claiming long-term economic security.

**Launch boundary:** during candidate preparation, a changed genesis/profile can be regenerated under a new identity and its evidence rerun. Once the project publishes a durable chain and participants can rely on its accepted history, treat the chain identity, asset and valid UTXOs as persistent. A rollback procedure cannot silently reset genesis, replay a replacement allocation, wipe operator databases or describe a snapshot/reissued asset as the same B chain. An operational stop/pause preserves evidence and existing ownership; recovery depends on the supported consensus/storage contract.

**Minimum incident runbook:** identify the affected artifact/profile and checkpoint; stop only the affected unsafe writes or wallet operation; preserve key material and database/log evidence; distinguish node consensus disagreement from index/UI staleness; restore/reconcile the supported component; verify identity, accepted funds and readiness before resuming; and publish status through the project's established operational route. Assign a concrete operator/release owner and backup owner before public launch. This document authorizes preparation, not sending public announcements or changing a live network.

For any separately approved future consensus activation, preserve a brief explicit rule: validate the activation parameters and compatible versions before deployment, qualify mixed-version behavior as designed, and define recovery without rolling an incompatible node back across the activation. First A does not use this path and must not acquire an activation height as a workaround for failed old-B compatibility.

**Completion:** concrete reviewed release package, authorized launch record and post-deployment observation for that exact package. Preparation can finish before public deployment is scheduled; unresolved launch choices do not block unrelated implementation.

### P3-09 — Minimal operational path from B to the first A

**Inputs:** released B artifacts, Phase 4 invoice implementation and [compatibility contract](../UPGRADE_COMPATIBILITY.md).

**Boundary:** P4-07 owns the compatibility evidence and its unchanged-binary rule (released B node and core indexer/API/socket stay unchanged in the baseline run). P3-09 owns only the operator/service side of that run: service regression, the optional presentation update as a separate result, and the upgrade note. Its LOC is counted in Phase 4, not in this phase's envelope.

1. Start from an already populated B network, existing wallets and service DBs. Keep the released B node binary and normal B relay/mining policy unchanged.
2. Update only components that actually implement A's off-chain wallet/invoice behavior. Existing miner/bridge/indexer/API/explorer versions continue where their contracts suffice. There is no mandatory chain flag or network-wide rollout for invoices.
3. Execute the ordinary wallet update and supported automatic local schema migration, preserving original keys and recoverable data. Phase 1/4 own pre-backed key batches and backup coverage; services do not introduce a second key-backup workflow.
4. Show that users retain existing accounts, receive addresses, balances and spending access. They do not transfer every coin, import a replacement seed, use a bridge or create an invoice just to keep using ordinary payments.
5. Receive/spend A payments while unchanged B nodes relay and mine them. Restore an old B backup into A software for old funds, and a current covered backup for newly issued A keys.
6. Verify unchanged indexer/API/socket/browser handling of those transactions and no unnecessary full reindex. If an optional service update is justified, apply only its tested additive migration and preserve older compatible clients.
7. Exercise interrupted wallet update/restart and the documented supported recovery path. Unsupported downgrades are detected before modifying the migrated wallet.
8. Publish a short upgrade note: supported prior version, automatic migration behavior, backup coverage, retained transparent history and optional invoice use. Routine users should not manage node activation heights or implementation details to enable this wallet feature.

The compatibility run starts from retained B artifacts and populated B data, not a fresh all-A test network. Record which components stayed untouched. If invoice metadata requires a wallet schema change, exercise its interrupted/repeated migration and supported recovery using the wallet owner's procedure; no service-owned backup or conversion workflow is added. Existing B keys/funds remain owned and recoverable when new invoice issuance is unavailable. Resume ordinary spending only through a schema-compatible wallet and its normal key-coverage rules; do not bypass an incomplete migration to create a successful upgrade demonstration.

**Completion:** same-chain, existing-funds and unchanged-node compatibility evidence plus a concise user/operator upgrade path. If a proposed feature requires new consensus or relay rules, defer it from the first A release and plan it separately instead of adding hidden upgrade steps.

## 5. Required fixture matrix

| Fixture | Cross-component equality to establish |
|---|---|
| Valid ordinary PQ receive and change | Canonical destination/script, exact value, accepted status and outpoint |
| Mature and immature PQ rewards | Accepted reward ledger and consensus-defined spendability |
| Pending, accepted, removed and reaccepted transaction | Correct reversible monetary state in node, SQL, API and UI |
| Large integer and address/version boundaries | Lossless values, valid codec round trips and explicit rejection/unsupported state |
| Interrupted index batch and restart | No duplicated balance or silently skipped history |
| Backfill while live acceptance changes | Complete cutover at a declared checkpoint, including intervening reorgs |
| Final payment below the normal batch threshold | Visibility within the predeclared bound without unrelated later mining |
| Input seen before its referenced output | Mapping revisited or explicitly incomplete; no permanent cursor skip |
| Empty DB plus explicit backfill | Declared history coverage and authoritative current funds |
| Node/DB missing or wrong chain | Unhealthy/read-only unavailable state, not success or a false zero balance |
| RPC failover to wrong-chain, lagging or pruned endpoint | Identity/range checked again; retained cursor/data cannot be silently reset |
| Socket disconnect and missed reorg | Recovered state from authoritative API queries |
| Restored wallet and historical UTXOs | Actual PQ spend and matching explorer state |
| A payment on unchanged B stack | Same output/relay semantics, no forced reindex or replacement asset |

Use fixture IDs generated by the real controlled node/wallet path. Parser fixtures and unit tests supplement these observations. Run only concrete remaining qualification/release gates; do not create repeated CI reruns merely because a job is queued.

### Failure, retry and view recovery

| Boundary | Required behavior | Qualification evidence |
|---|---|---|
| Raw block saved but dependent transaction/output/mapping absent | Do not advertise the affected accepted view as complete; finish/replay the missing prefix | Crash/restart at that boundary matches a clean ledger |
| Removed/added acceptance or cursor commit interrupted | One coherent durable prefix; idempotent replay repairs partial work without double-counting | Saved cursor, SQL state and node comparison before/after restart |
| Last batch never reaches the configured count | Bounded idle flush makes the final accepted payment visible | One-payment quiet-network fixture and measured visibility |
| Referenced output or full archive range unavailable | Retry/revisit through existing path or expose partial coverage; no fabricated address/balance | Missing-dependency fixture and later resolution or explicit unsupported result |
| Backfill target changes while indexing | Reconcile overlap/reorg before current readiness; keep progress visible | Intervening payment/reorg appears exactly once at the final checkpoint |
| RPC timeout or endpoint replacement | Bounded retries, immutable identity/range recheck, preserved local cursor | Wrong-chain and lagging/pruned failover fixtures |
| Socket duplicate, missed event or disconnection | Refresh authoritative API state; no incremental double-counted balance | Browser reconnect/reorg result and correct exact amount |
| API/DB/index worker unavailable | Affected view is stale/unavailable, including cached display; no false zero or ready response | Dependency-outage check with last verified checkpoint retained |
| Amount exceeds a consumer's integer range or parser contract | Exact accepted round trip or explicit rejection; no rounding/truncation | Shared boundary fixtures through DB/API/browser |
| Schema upgrade interrupted or unsupported old writer starts | Resume/restore the documented state; refuse incompatible write access | Separate-copy restore and binary/schema compatibility result |
| Release artifact or configuration differs from qualified digest | Requalify the affected contract; do not attach old PASS to a new build | Manifest comparison and affected-case list |
| First A requires a new node rule, mandatory chain-data reindex or token conversion | Fail the first-A compatibility claim and remove the incompatible requirement | Unchanged B artifact run plus explicit deferred scope |

### Rollback and compatibility limits

| Change | Minimum safe path | Boundary that cannot be hidden |
|---|---|---|
| UI/API change with unchanged data contract | Revert compatible artifact/configuration and refresh authoritative state | Old client must understand the returned fields/amounts and stale-state behavior |
| Service schema change | Use tested compatible reader/writer or restore a consistent service backup and replay the supported range | Restore/replay cost and coverage; no automatic destructive downgrade |
| Wallet update, including first A | Use Phase 1/4 migration/recovery with existing keys and coverage; preserve a supported data copy | An old binary must not corrupt a newer schema or lose independent issued keys |
| Node update with unchanged released B consensus/relay | Verify storage/protocol compatibility before an ordinary binary rollback | Same network protocol does not imply the old binary can open every newer database |
| Future separately approved consensus activation | Follow that proposal's activation/recovery runbook | No incompatible rollback across an activated rule; first A has no such change |
| Public genesis/asset identity | Preserve durable history and ownership | A reset/reissued chain is not an ordinary update or rollback |

## 6. Estimates, decisions and ownership

The following subjective ranges cover incremental service/release work, handwritten tests and configuration. They exclude Phase 1 wallet/crypto work, Phase 2 mining/network tests and already completed PR #20 implementation. Resolve reuse before totaling estimates.

| Work group | Incremental LOC | Complexity /10 | Expected reliability after qualification /10 | Estimate confidence /10 |
|---|---:|---:|---:|---:|
| Shared output/address/amount contracts across services | 350–800 | 7 | 9 | 5 |
| Index completeness, restart/reorg and minimal migration work | 400–900 | 8 | 9 | 4 |
| API/socket/browser consistency and readiness | 300–650 | 7 | 9 | 5 |
| Product fixtures, release/recovery harness and manifests | 400–900 | 7 | 9 | 5 |
| **Phase-specific envelope** | **1,450–3,250** | **8** | **9** | **5** |

The service owner closes P3-01–P3-05; the release/operator owner assembles P3-06–P3-08; the service owner drives P3-09 with wallet support and contributes its service-side evidence to P4-07's compatibility result. These are responsibility labels, not new teams/services. Exact infrastructure cost, initial physical device, deployment date and security-review capacity are not derived from this LOC estimate.

This review deepens existing correctness/recovery work inside the same estimate; it does not add separately billable implementations of shared fixtures, API contracts or PR #20 code. Re-estimate after the first live backfill/reorg slice shows the actual reuse and missing data. Source rechecks, documents and more precise acceptance steps are not runtime-completion credit.

Remaining concrete choices are the supported first platform/topology, exact final contract fields, archive operators/backup cadence within the accepted full-history policy and service rollout compatibility. Resolve implementation details using the accepted architecture and measured evidence; revisit the owner only for a materially changed product/consensus claim, concrete spending or public-launch decision. Do not reopen the accepted B-first sequence or require invoice privacy before B.

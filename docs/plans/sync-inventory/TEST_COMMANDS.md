# Commands and check boundaries

The catalog was initially verified against the sources at Qaspa baseline
`66aef64f3830a4b5bdc5431bdf27c54f59c43fca`. The selected integration baseline is
`625fba6976268fe26ec49806ab3f97ab8fdecd85`: the [full post-pin intake](https://github.com/qaspa-org/qaspa/blob/84297986a9921ccee03f4c43b63e17163b10506a/docs/plans/sync-inventory/CURRENT_BASELINE.md)
confirmed the state of production/manifests/workflows at that checkpoint and accounted for two changed test files.
This is **not** a claim that the target `master` has not changed since: at the time of the repeat
check it was at `a306bbc0cf11716c99c99d6bceb938d136a7d2e0`, six commits ahead of the
checkpoint. The verified master delta at this SHA after the baseline is `AGENTS.md`, the Apache-2.0 `LICENSE`/`NOTICE`,
README, license metadata in Cargo/npm manifests and product-planning docs; no additional
production-source changes were found in this delta. When merging PR #29, these master changes
must be preserved, including the new repository instructions and Apache-2.0 metadata.

**No catalog entry is a statement of a newly executed PASS.** CI evidence already obtained
is in [VALIDATION](https://github.com/qaspa-org/qaspa/blob/84297986a9921ccee03f4c43b63e17163b10506a/docs/plans/sync-inventory/VALIDATION.md)
and in the corresponding PR at the exact source SHA.

## Run rules

1. Run the command from the stated `cwd` relative to the repository root. Use
   reviewed lockfiles, toolchain/features and prerequisite setup from the corresponding
   manifest/CI/Makefile. The root Rust workflow does not automatically cover the Go/Python/
   Node/faucet/Flutter checks.
2. Baseline first, then the new selected patch and the necessary regressions. For
   filters, check discovery and the expected non-zero number of required tests.
   Zero matches and a skipped mandatory scenario are not confirmation.
3. For integration/service tests, prepare disposable data and the actually required
   backend processes. Do not run old setup/cleanup targets that delete volumes
   or use stale paths until their scope and addresses are fixed.
4. Keep unit/mock, compilation, Node/browser, real-node, hardware and monetary
   evidence separate. Save commands, exit codes, source/base/tree, fixture versions and
   passed/failed/ignored/skipped counts. Do not disable assertions/verification.
5. New acceptance scenarios are listed in [IMPLEMENTATION](https://github.com/qaspa-org/qaspa/blob/84297986a9921ccee03f4c43b63e17163b10506a/docs/plans/sync-inventory/IMPLEMENTATION.md).
   The implementer adds tests and their actual selectors/commands to the card during
   implementation. Do not present the proposed name of a future test as an existing target.

Root gates and setup are defined in [ci.yaml](../../../.github/workflows/ci.yaml), the inventory
in [upstream-sync-inventory.yml](https://github.com/qaspa-org/qaspa/blob/84297986a9921ccee03f4c43b63e17163b10506a/.github/workflows/upstream-sync-inventory.yml).
Run the full native/WASM/lint/build checks on the final integration tree. A changed
consumer requires its own targeted gate, even if the shared Rust workflow is green.

## Existing targets

### math-u128

**cwd:** `.`

~~~bash
cargo test -p kaspa-math --locked test_u128
~~~

**Source:** `math/Cargo.toml` and `math/src/uint.rs::tests::test_u128`.

**Coverage limit:** existing integer target. Add the selected overflowing-right-shift regression from `da2a3d13`; do not count an unchanged left-shift-only assertion as that regression. Require the expected nonzero matched test count.

### core-network

**cwd:** `.`

~~~bash
cargo test -p kaspa-consensus-core --locked network_id
~~~

**Source:** consensus/core/src/network.rs; current parse/roundtrip tests

**Coverage limit:** Current network representation only; add new identity consumer vectors.

### core

**cwd:** `.`

~~~bash
cargo test -p kaspa-consensus-core --locked
~~~

**Source:** consensus/core/Cargo.toml

**Coverage limit:** Legacy/core tests do not qualify a future tx/header/activation contract.

### consensus

**cwd:** `.`

~~~bash
cargo test -p kaspa-consensus --locked
~~~

**Source:** consensus/Cargo.toml

**Coverage limit:** Record passed/ignored counts; new differential/recovery fixtures are separate.

### txscript

**cwd:** `.`

~~~bash
cargo test -p kaspa-txscript --locked
~~~

**Source:** crypto/txscript/Cargo.toml

**Coverage limit:** Existing ignored ML-DSA scenarios and absent ZK cannot be counted as executed.

### database

**cwd:** `.`

~~~bash
cargo test -p kaspa-database --locked
~~~

**Source:** database/Cargo.toml

**Coverage limit:** New Qaspa legacy/rebuild/write-failure fixtures still need implementation.

### p2p

**cwd:** `.`

~~~bash
cargo test -p kaspa-p2p-lib --locked
~~~

**Source:** protocol/p2p/Cargo.toml

**Coverage limit:** Current handshake and codecs only, not future v10/v11 peer compatibility.

### p2p-flows

**cwd:** `.`

~~~bash
cargo test -p kaspa-p2p-flows --locked
~~~

**Source:** protocol/flows/Cargo.toml

**Coverage limit:** Future UA/streaming/SMT consumers are absent at the pinned baseline.

### utxoindex

**cwd:** `.`

~~~bash
cargo test -p kaspa-utxoindex --locked
~~~

**Source:** indexes/utxoindex/Cargo.toml

**Coverage limit:** Old/new key migration and paginated reorg corpus are additional gates.

### utxo-viewtag

**cwd:** `.`

~~~bash
cargo test -p kaspa-testing-integration --locked test_utxo_index_view_tag_query
~~~

**Source:** testing/integration/src/rpc_tests.rs

**Coverage limit:** Current Qaspa view-tag behavior only; require expected nonzero matches.

### kip10

**cwd:** `.`

~~~bash
cargo run -p kaspa-txscript --example kip-10 --locked
~~~

**Source:** crypto/txscript/examples/kip-10.rs

**Coverage limit:** Current example scenarios do not establish PQ reward/spend or future covenant/ZK acceptance.

### consensus-difficulty-test

**cwd:** `.`

~~~bash
cargo test -p kaspa-testing-integration --locked difficulty_test
~~~

**Source:** testing/integration/src/consensus_integration_tests.rs and consensus_pipeline_tests.rs

**Coverage limit:** Existing filter; inspect actual matched tests and fixtures. Future protocol state vectors need new tests.

### consensus-median-time-test

**cwd:** `.`

~~~bash
cargo test -p kaspa-testing-integration --locked median_time_test
~~~

**Source:** testing/integration/src/consensus_integration_tests.rs and consensus_pipeline_tests.rs

**Coverage limit:** Existing filter; inspect actual matched tests and fixtures. Future protocol state vectors need new tests.

### consensus-selected-chain-test

**cwd:** `.`

~~~bash
cargo test -p kaspa-testing-integration --locked selected_chain_test
~~~

**Source:** testing/integration/src/consensus_integration_tests.rs and consensus_pipeline_tests.rs

**Coverage limit:** Existing filter; inspect actual matched tests and fixtures. Future protocol state vectors need new tests.

### consensus-pruning-test

**cwd:** `.`

~~~bash
cargo test -p kaspa-testing-integration --locked pruning_test
~~~

**Source:** testing/integration/src/consensus_integration_tests.rs and consensus_pipeline_tests.rs

**Coverage limit:** Existing filter; inspect actual matched tests and fixtures. Future protocol state vectors need new tests.

### consensus-staging-consensus-test

**cwd:** `.`

~~~bash
cargo test -p kaspa-testing-integration --locked staging_consensus_test
~~~

**Source:** testing/integration/src/consensus_integration_tests.rs and consensus_pipeline_tests.rs

**Coverage limit:** Existing filter; inspect actual matched tests and fixtures. Future protocol state vectors need new tests.

### wallet-unit

**cwd:** `.`

~~~bash
cargo test --locked -p kaspa-wallet-core --lib
~~~

**Source:** wallet/core/Cargo.toml and src/tests/mod.rs; existing master/delegation/storage/payload tests

**Coverage limit:** No new ordinary PQ spend account or monetary E2E is established by existing tests.

### bip32

**cwd:** `.`

~~~bash
cargo test --locked -p kaspa-bip32
~~~

**Source:** wallet/bip32/Cargo.toml

**Coverage limit:** Add the different-key/same-metadata equality regression before treating this as proof of the one-line correction.

### wallet-integration

**cwd:** `.`

~~~bash
cargo nextest run --locked -p kaspa-testing-integration -E 'test(airgap_mldsa::) | test(mldsa_master::) | test(stealth_flow::)'
~~~

**Source:** testing/integration/src/lib.rs exposes all three test modules

**Coverage limit:** Existing daemon-backed integration; does not prove the future CLI mining-reward/restore flow.

### rpc-unit

**cwd:** `.`

~~~bash
cargo test --locked -p kaspa-rpc-core -p kaspa-grpc-core -p kaspa-wrpc-client
~~~

**Source:** Package names verified in respective Cargo.toml files

**Coverage limit:** Add missing converter/version/lifecycle assertions; inspect actual test discovery per package.

### rpc-integration

**cwd:** `.`

~~~bash
cargo nextest run --locked -p kaspa-testing-integration -E 'test(rpc_tests::)'
~~~

**Source:** testing/integration/src/rpc_tests.rs contains sanity and template/stealth/index tests

**Coverage limit:** Baseline has no deferred v2 pagination/covenant RPC implementation.

### client-unit

**cwd:** `.`

~~~bash
cargo test --locked -p kaspa-consensus-client --lib
~~~

**Source:** consensus/client/Cargo.toml

**Coverage limit:** Native baseline checks do not replace browser/Node JSON ABI vectors.

### pskt-native

**cwd:** `.`

~~~bash
cargo test --locked -p kaspa-wallet-pskt
~~~

**Source:** wallet/pskt/Cargo.toml

**Coverage limit:** Non-SIGHASH_ALL approval is a separate wallet policy decision.

### wasm-existing

**cwd:** `.`

~~~bash
wasm-pack test --node wallet/pskt
~~~

**Source:** .github/workflows/ci.yaml executes this existing target

**Coverage limit:** Add corresponding cases to native and WASM suites; root current workflow is Node-only, not browser proof.

### sdk-build

**cwd:** `.`

~~~bash
bash wasm/build-release
~~~

**Source:** .github/workflows/ci.yaml and wasm/build-release

**Coverage limit:** Build/upload evidence is not live TLS/reconnect/serialization qualification.

### bridge

**cwd:** `.`

~~~bash
cargo test --locked -p kaspa-stratum-bridge
cargo test --locked -p kaspa-stratum-bridge duplicate_worker_names_keep_wallet_stats_and_share_dedup_separate
cargo test --locked -p kaspa-stratum-bridge concurrent_duplicate_submissions_reserve_only_one_acceptance_path
cargo test --locked -p kaspa-stratum-bridge test_worker_prom_session_syncs_start_time_for_current_wallet
cargo test --locked -p kaspa-stratum-bridge test_default_worker_name_when_miner_omits_dot_worker
cargo test --locked -p kaspa-stratum-bridge set_client_vardiff_does_not_recreate_pruned_stats
cargo test --locked -p kaspa-stratum-bridge worker_session_metric_reinitialization_preserves_accounting
cargo test --locked -p kaspa-stratum-bridge disconnected_worker_block_totals_remain_available
node --test bridge/tests/dashboard-blocks.test.cjs
~~~

**Source:** bridge/src/share_handler.rs, bridge/src/client_handler.rs, bridge/src/stratum_context.rs, bridge/src/prom.rs, bridge/src/tests.rs, bridge/src/hasher.rs, and bridge/tests/dashboard-blocks.test.cjs.

**Coverage limit:** Cargo does not execute the Node dashboard suite; the explicit Node command is also a CI gate in ci.yaml. Two diagnostic difficulty tests are already ignored; distinguish them from the new deterministic checked-division regressions.

### mining

**cwd:** `.`

~~~bash
cargo test --locked -p kaspa-mining
~~~

**Source:** mining/Cargo.toml and manager/mempool test sources

**Coverage limit:** Add explicit ingress/admission and resource-policy vectors; do not infer hardware or reward-spend qualification.

### controller-miner

**cwd:** `.`

~~~bash
cargo test --locked -p testnet-controller -p miner-agent
~~~

**Source:** Root workspace entries and both package manifests

**Coverage limit:** A binary test harness may discover few/no tests; it is only baseline compilation until lifecycle/operational assertions are added.

### api

**cwd:** `services/api`

~~~bash
go test -short -race ./...
~~~

**Source:** services/api/Makefile test-unit target

**Coverage limit:** Database/Kaspad readiness and real gRPC interruption require integration fixtures; short tests are not live-service proof.

### api-integration

**cwd:** `services/api`

~~~bash
go test -run Integration ./...
~~~

**Source:** services/api/Makefile test-integration target

**Coverage limit:** Require expected nonzero matches and explicit isolated backend fixture setup.

### indexer

**cwd:** `services/indexer`

~~~bash
python3 -m pytest tests/test_models.py tests/test_stealth_enricher.py
~~~

**Source:** Both existing test files

**Coverage limit:** Model/enrichment tests do not prove full reorg/resync or migrated protobuf compatibility.

### explorer-unit

**cwd:** `services/explorer`

~~~bash
npm test
~~~

**Source:** package.json -> vitest run

**Coverage limit:** Use the checked-in lock; any generated data/fixtures need source SHA.

### explorer-types

**cwd:** `services/explorer`

~~~bash
npm run typecheck
~~~

**Source:** package.json -> react-router typegen && tsc

**Coverage limit:** Static check only.

### explorer-browser

**cwd:** `services/explorer`

~~~bash
npm run test:e2e
~~~

**Source:** package.json -> playwright test; playwright.config.ts uses TEST_BASE_URL and Chromium

**Coverage limit:** Provide live isolated API/socket/indexer/node stack in CI; no fallback to mocks or empty backend assertions. Existing retry count must be reported.

### service-e2e

**cwd:** `services/e2e-tests/explorer`

~~~bash
python3 -m pytest -v --tb=short tests/
~~~

**Source:** Existing Makefile test-only target and conftest.py

**Coverage limit:** Needs explicitly prepared API/controller/Postgres/devnet. Do not blindly use old setup/cleanup targets: some testnet Makefile paths point to repos/qaspa-pool, and targets can remove volumes.

### pool-unit

**cwd:** `services/pool`

~~~bash
npm test
~~~

**Source:** package.json -> vitest run

**Coverage limit:** Local kaspa-wasm file dependency must be built from the integration SHA.

### pool-integration

**cwd:** `services/pool`

~~~bash
npm run test:e2e:integration
~~~

**Source:** package.json selects test/e2e/devnet/integration/

**Coverage limit:** Prepare a dedicated devnet/pool backend. Software miner results are not hardware claims or PQ payout-spend proof.

### faucet-http

**cwd:** `services/faucet`

~~~bash
cargo test --locked --test e2e_tests
~~~

**Source:** Standalone faucet workspace and tests/e2e_tests.rs

**Coverage limit:** The standalone faucet workspace has a tracked Cargo.lock (verified Git blob 1c630701615cde785b703c2c9261a6f2d8041249). Common TestServer mocks claim/status/rate-limit/health services; container integration is separate and full live payout requires an additional gate.

### flutter-existing

**cwd:** `wallet/flutter/packages/core/wallet_rust_bridge`

~~~bash
flutter test test/mock_wallet_bridge_test.dart
~~~

**Source:** Existing mock_wallet_bridge_test.dart

**Coverage limit:** Mock bridge proof only. No claim that the native/web bridge is implemented.

### flutter-app

**cwd:** `wallet/flutter/apps/mobile`

~~~bash
flutter test test/module/app_module_test.dart
~~~

**Source:** Existing module test

**Coverage limit:** Real bridge initialization, backup binding, amount precision and async account lifecycle assertions still need implementation.

### core-wasm-existing

**cwd:** `.`

~~~bash
wasm-pack test --node consensus/core
~~~

**Source:** .github/workflows/ci.yaml executes this existing target; consensus/core/Cargo.toml has wasm-bindgen-test

**Coverage:** `wasm_sighash_mapping_preserves_all_six_consensus_values` is annotated with
`wasm_bindgen_test` on wasm32. The exact Test WASM32 log records it as PASS; the
consensus/core WASM target ran 4 tests with 0 failures.

## Selected migration follow-up gates (PR #29)

The following selectors were added by the selected WP-02/WP-04/WP-05/WP-10 gates.
Run them from the repository root. These are focused regressions; they do not replace
the full native/WASM/lint/package workflow on the final integration tree.

### sync-reward-accounting

~~~bash
cargo test --locked -p kaspa-consensus merged_reward_queries_ -- --nocapture
~~~

**Source:** consensus/src/pipeline/virtual_processor/tests.rs.

**Coverage:** Zero-reward blue with omitted coinbase output before two paid blues sharing
one script; distinct fee attribution; zero/positive selected-parent red aggregate;
captured merger context across a competing-chain reorg. Requires actual populated
prevouts and retained acceptance data, not mocked reward values. The real-daemon RPC
fixture also separates the current merger's red aggregate (paid to its own miner) from
sibling Blue payouts, then verifies that aggregate appears in the merger's reward only
after a child accepts it as selected parent, with gRPC/Borsh/JSON parity.

### sync-pruning-guards

~~~bash
cargo test --locked -p kaspa-consensus anticone_request_ -- --nocapture
cargo test --locked -p kaspa-consensus selected_tip_must_be_the_last_header_at_its_level
cargo test --locked -p kaspa-testing-integration pruning_test -- --nocapture
~~~

**Source:** consensus/src/processes/pruning_proof/mod.rs, validate.rs, and testing/integration/src/consensus_integration_tests.rs.

**Coverage:** Genesis pruning point, insufficient non-genesis depth, successful
sufficient-depth non-genesis anticone/trusted-data response, and selected tip must be
the final header at its level. The broader integration pruning_test separately
qualifies retained context becoming pruned and a later non-genesis trusted-data proof.

### sync-v2-ibd-guard

~~~bash
cargo test --locked -p kaspa-rpc-service virtual_chain_v2_rejects_transitional_ibd_without_changing_synced_behavior
~~~

**Source:** rpc/service/src/service.rs.

**Coverage:** Typed rejection during transitional IBD and unchanged normal-state behavior.
The actual V2 handler passes the live consensus-session state to this guard.

### sync-db-version-refusal

~~~bash
cargo test --locked -p kaspad newer_db_version_is_refused_and_older_versions_are_not
cargo test --locked -p kaspad --test newer_db_version newer_db_requires_confirmation_and_preserves_refused_data -- --nocapture
~~~

**Source:** kaspad/src/daemon.rs and kaspad/tests/newer_db_version.rs.

**Coverage:** The real daemon-core startup path refuses a database written by a newer
node, preserves the existing database and marker on explicit refusal and stdin EOF,
and only deletes/recreates the fixture after explicit confirmation. This is distinct
from the in-place v5-to-v6 migration below.

### sync-db-v5-migration

~~~bash
cargo test --locked -p kaspad db_version_tests::v5_relation_cleanup_is_idempotent_after_interrupted_version_update -- --nocapture
cargo test --locked -p kaspad --test newer_db_version v5_database_migrates_and_reopens_preserving_level_zero_relations -- --nocapture
~~~

**Source:** kaspad/src/daemon.rs and kaspad/tests/newer_db_version.rs.

**Coverage:** The actual simnet daemon startup migrates a v5 fixture, preserves level-zero RelationsParents/RelationsChildren, removes levels 1 and the
configured maximum level, preserves the exclusive end boundary, commits version 6,
and reopens the same database on a second daemon startup. The unit fixture also verifies an unrelated non-relation key is untouched and simulates
interruption after range deletion but before the version metadata update, proving the
repeated migration is idempotent.

### sync-utxo-key-compatibility

~~~bash
cargo test --locked -p kaspa-utxoindex legacy_utxo_index_key_bytes_and_lookup_are_preserved
~~~

**Source:** indexes/utxoindex/src/stores/indexed_utxos.rs.

**Coverage:** Empty, short and long script keys; exact legacy byte layout; reading a
pre-seeded legacy DB key; balance/UTXO lookup; add/remove using the same persisted key.

### sync-connectionmanager-shutdown

~~~bash
cargo test --locked -p kaspa-connectionmanager add_peer_request_after_connection_loop_shutdown
~~~

**Source:** components/connectionmanager/src/lib.rs.

**Coverage:** AddPeer already pending when shutdown begins, receiver closure, and a
request initiated after the event loop has closed.

### sync-tls-transport

~~~bash
cargo test --locked -p kaspa-grpc-core --test tls_transport
~~~

**Source:** rpc/grpc/core/tests/tls_transport.rs.

**Coverage:** Real loopback TLS/HTTP2, private-CA rejection by public roots, malformed
certificate rejection and consecutive reconnects. The package trial also runs this
fixture on Windows and macOS; Linux runs it in the main Test Suite.

### sync-url-serde

~~~bash
cargo test --locked -p kaspa-wrpc-client selected_url_stack_roundtrips_rpc_endpoint
~~~

**Source:** rpc/wrpc/client/src/parse.rs.

**Coverage:** URL path/query percent encoding, plus versus percent-encoded plus, empty values,
Serde round-trip and preservation through the resolver descriptor and wallet parser.

### sync-build-info

~~~bash
cargo test --locked -p kaspa-build-info
cargo package --locked -p kaspa-build-info
cargo test --locked -p kaspa-wallet-core --no-default-features version_with_git_hash_remains_available
~~~

**Source:** build-info/build.rs, build-info/tests/build_script.rs, and wallet/core/src/lib.rs.

**Coverage:** Packed refs, detached HEAD, linked worktree, vendored/no-Git archive
fallback and explicit disabled-Git metadata. The integration test includes the exact
build script so its cfg(test) fixtures are actually executed by Cargo. The isolated
wallet test also proves the existing public `version_with_git_hash()` entry point
remains available without default-feature unification.

### sync-coinbase-admission

~~~bash
cargo test --locked -p kaspa-mining test_reject_coinbase_transaction
cargo test --locked -p kaspa-testing-integration daemon_block_reward_info_test -- --nocapture
~~~

**Source:** mining/src/manager_tests.rs and testing/integration/src/daemon_integration_tests.rs.

**Coverage:** All priority/orphan/RBF modes, standard and nonstandard policy, batch
P2P admission, gRPC submit/replacement, no mempool insertion, and acceptance of the
same coinbase inside a valid block. The real-daemon RPC fixture also verifies Unknown,
Blue and Red reward responses, Borsh/JSON parity, and selected-parent red aggregation
against the actual merger coinbase outputs.

### sync-selected-boundary-guards

~~~bash
cargo test --locked -p kaspa-consensus-core compressed_parents_reject_zero_first_cumulative_level
cargo test --locked -p kaspa-p2p-lib negotiated_header_formats_preserve_parents_and_hash
cargo test --locked -p kaspa-mining test_reject_impossible_outpoint_of_mempool_parent
cargo test --locked -p kaspa-p2p-lib reject_reason_is_bounded_on_a_char_boundary
cargo test --locked -p kaspa-p2p-flows transaction_id_message_limits_are_checked_before_conversion
cargo test --locked -p kaspa-p2p-flows ibd_orphan_window_handles_daa_score_overflow
cargo test --locked -p kaspa-p2p-flows progress_reporter_handles_maximum_daa_scores_without_overflow
~~~

**Source:** consensus/core/src/header.rs, mining/src/manager_tests.rs,
protocol/p2p/src/common.rs, protocol/flows/src/v7/txrelay/flow.rs,
protocol/flows/src/v7/blockrelay/flow.rs and protocol/flows/src/ibd/progress.rs.

**Coverage:** Zero first cumulative parent level, impossible mempool-parent output index,
both inbound and outbound transaction-id list limits before conversion/allocation,
UTF-8-safe bounded rejection text, and DAA-score arithmetic at u64::MAX. This is
the selected narrow guard slice only; storage-mass, trusted-body and header-only-chain
changes remain conditional/deferred as recorded in the implementation map.

### sync-bridge-metrics

~~~bash
cargo test --locked -p kaspa-stratum-bridge set_client_vardiff_does_not_recreate_pruned_stats
cargo test --locked -p kaspa-stratum-bridge duplicate_worker_names_keep_wallet_stats_and_share_dedup_separate
cargo test --locked -p kaspa-stratum-bridge duplicate_guard_prunes_expired_entries_behind_refreshed_outcomes
cargo test --locked -p kaspa-stratum-bridge duplicate_guard_evicts_oldest_live_entry_after_outcome_refresh
cargo test --locked -p kaspa-stratum-bridge test_worker_prom_session_syncs_start_time_for_current_wallet
cargo test --locked -p kaspa-stratum-bridge test_default_worker_name_when_miner_omits_dot_worker
cargo test --locked -p kaspa-stratum-bridge worker_session_metric_reinitialization_preserves_accounting
cargo test --locked -p kaspa-stratum-bridge disconnected_worker_block_totals_remain_available
node --test bridge/tests/dashboard-blocks.test.cjs
~~~

**Source:** bridge/src/share_handler.rs, bridge/src/prom.rs and
bridge/tests/dashboard-blocks.test.cjs.

**Coverage:** Lookup-only paths do not recreate pruned worker stats; reconnect keeps
session accounting; disconnected-worker block totals remain available; dashboard
lifetime/period, CPU-only, offline-worker and bounded-history behavior is preserved.



### sync-sdk-and-msrv

~~~bash
cargo +1.88.0 check --locked --workspace --tests
cargo +1.88.0 test --locked -p kaspa-build-info
~~~

**Source:** .github/workflows/upstream-sync-package-trial.yml, job msrv-workspace.

**Coverage:** The declared Rust 1.88.0 MSRV for workspace/test targets and executable
build-info fixtures. The exact Node/WASM SDK + simnet daemon runtime contract is run
by the workflow's sync-sdk-contract job; it is not a standalone unit-test selector.

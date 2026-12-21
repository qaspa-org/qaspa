# Rust indexer — test and review preservation register

**Planning only, exact reference 4a40e1d960ff24ba6ec89d2a086ad6bba7cad76e, #84 stacked on #55.** Companion to [60-capability preservation matrix](RUST_INDEXER_PRESERVATION_MATRIX.md) and [adaptation plan](RUST_INDEXER_ADAPTATION_PLAN.md). Selected target: v2.3.1-beta1/current main `5e7ffb7ee2f154ca9f18ff89e527440ca849bbf3` (owner-approved pinned prerelease, not runtime-qualified). All tests start NOT RUN on Rust. Test names/lines below are source inventory, not a test execution count; parameterized definitions may expand into more cases. Keep independently observed node/DB/REST oracle and real PostgreSQL. Do not silently delete a failing Python test. White-box Python tests require an equivalent Rust implementation assertion, black-box tests should run against the actual Rust process. Retain Python tests as reference only where appropriate; do not count them as Rust coverage.

## 1. Existing review regressions

At planning snapshot #55 still open, #84 stacked. Preserve all resolved findings when replacing the writer or touching its SQL/deployment seams. The two open #55 findings must be reconciled from the final merged implementation. Thread descriptions below are condensed source-level issue labels; full original threads carry the exact acceptance. Resolution is historical and does not qualify Rust.

| Review thread | State at snapshot | Location | Original finding (excerpt) |
|---|---|---|---|
| [thread 4854286492](https://github.com/qaspa-org/qaspa/pull/55#discussion_r4854286492) | resolved | `services/release-bundle/preflight.py` | G9.3 / item 7: this regexp ignores valid YAML plain/single-quoted scalars, flow maps, and omitted fields. For example `stratum_port: '0.0.0.0:5555'` in single-instance mode produces no match, yet BridgeConfig::from_yaml  |
| [thread 4854941637](https://github.com/qaspa-org/qaspa/pull/55#discussion_r4854941637) | resolved | `services/indexer/kaspad/KaspadMultiClient.py` | G7 backfill uses the virtual DAA score as the target, but VirtualChainProcessor.py:204–207 clears coverage only when the DAA of an actual applied selected-chain block reaches that number. Those are different domains: the |
| [thread 4855756781](https://github.com/qaspa-org/qaspa/pull/55#discussion_r4855756781) | resolved | `services/explorer/tests/e2e/live-chain.spec.ts` | Confirmed Playwright strict mode failure: `getByText("Not accepted")` matches both the status pill and `Transaction is not accepted.`. Set `{ exact: true }` on the pill locator in both branches, and on the distinct expla |
| [thread 4856363288](https://github.com/qaspa-org/qaspa/pull/55#discussion_r4856363288) | resolved | `services/indexer/main.py` | The new check is conditional on history_from_genesis == 'true'. For a partial index bootstrapped with expected genesis A, the durable KeyValueStore identity stores network/history start/cursor but not the verified genesi |
| [thread 4857127130](https://github.com/qaspa-org/qaspa/pull/55#discussion_r4857127130) | resolved | `.github/workflows/services-release-bundle.yml` | The no-checkout consumer extracts rehearse.sh and RUNBOOK.md at lines 253–254 and executes the former here, before checking QASPA_EXPECT_SEAL or any file hash. The script itself interprets and executes the runbook's prer |
| [thread 4858061083](https://github.com/qaspa-org/qaspa/pull/55#discussion_r4858061083) | resolved | `services/release-bundle/test_preflight.py` | This negative dashboard case uses `127.0.0.1:3030` with `127.0.0.1:5555`, which is the same private configuration as the positive test at line 266 (only YAML key ordering differs). `bridge_config_errors` accepts both loo |
| [thread 4858869080](https://github.com/qaspa-org/qaspa/pull/55#discussion_r4858869080) | resolved | `services/api/cmd/api/ready.go` | This accepts any non-null JSON object except the literal string `incomplete` for two keys. With otherwise-good state, `history_capabilities='{}'` (or unknown enum values) yields `capabilities=ok` and HTTP 200; a nonempty |
| [thread 4861497748](https://github.com/qaspa-org/qaspa/pull/55#discussion_r4861497748) | resolved | `services/release-bundle/pilot.sh` | High: `running` trusts a numeric PID plus kill -0, while `ops.sh` stop_service subsequently signals that PID (including SIGKILL for Explorer). After a host reboot or PID reuse, a stale service PID file may refer to an un |
| [thread 4861497767](https://github.com/qaspa-org/qaspa/pull/55#discussion_r4861497767) | resolved | `services/release-bundle/pilot.sh` | High: reset checks `running` only before interactive confirmation and pg_dump; start/configure/reset are not serialized. A second operator can start the same instance while reset waits or dumps, then this command destroy |
| [thread 4862288286](https://github.com/qaspa-org/qaspa/pull/55#discussion_r4862288286) | resolved | `services/explorer/tests/e2e/live-chain.spec.ts` | Both actual jobs fail here (expected 5,368.0003188, received 5,588.0003188 in integrated job). This oracle assumes dropping new-block messages is sufficient to keep the UI stale, but useIndexRefresh also invalidates inde |
| [thread 4862288306](https://github.com/qaspa-org/qaspa/pull/55#discussion_r4862288306) | resolved | `services/release-bundle/pilot.sh` | Closed pilot rehearsal job 148582470488 failed here: real 3 nodes started, preflight verified Genesis, schema 4 applied, indexer process started, then 120s timeout waiting for its Genesis marker. Inspect retained pilot-e |
| [thread 4864632727](https://github.com/qaspa-org/qaspa/pull/55#discussion_r4864632727) | resolved | `services/explorer/app/Dashboard.tsx` | The new Indexed supply query uses ['coinSupply'], but utils/indexState.ts:86–98 does not include coinSupply in INDEXED_KEYS. Root's QueryClient defaults to staleTime: Infinity (root.tsx:67–72), and this new query has no  |
| [thread 4869574707](https://github.com/qaspa-org/qaspa/pull/55#discussion_r4869574707) | resolved | `services/indexer/TxAddrMappingUpdater.py` | **High — durable address-coverage overflow silently forgets unresolved history.** The persisted unresolved list is truncated to `UNRESOLVED_LIMIT` while the input counter advances. On the next pass, only retained IDs plu |
| [thread 4869574731](https://github.com/qaspa-org/qaspa/pull/55#discussion_r4869574731) | resolved | `services/indexer/dbsession.py` | **High — the single-writer invariant is not fenced at commit.** `check_writer_lock()` uses the dedicated connection, but raw ingestion, acceptance and mapping commit on other connections after the check. If the lock sess |
| [thread 4869574737](https://github.com/qaspa-org/qaspa/pull/55#discussion_r4869574737) | resolved | `services/indexer/main.py` | **High — startup rejection is not actually mutation-free.** This check is before node requests in `main()`, but the entry point starts `TxAddrMappingUpdater` at lines 133–157 before `asyncio.run(main())`. That worker can |
| [thread 4869574747](https://github.com/qaspa-org/qaspa/pull/55#discussion_r4869574747) | resolved | `services/explorer/app/utils/indexState.ts` | **High — a current readiness receipt can bless an older monetary response indefinitely.** The balance/supply queries have infinite stale time and only refresh on socket block hints/reconnect/focus; `/ready` independently |
| [thread 4869574757](https://github.com/qaspa-org/qaspa/pull/55#discussion_r4869574757) | resolved | `services/release-bundle/pilot.sh` | **High — destructive reset is scoped to a directory, not to the database that will be emptied.** The per-home flock and PID checks protect only local service records; another installation (or separately launched indexer) |
| [thread 4869574766](https://github.com/qaspa-org/qaspa/pull/55#discussion_r4869574766) | resolved | `.github/workflows/services-release-bundle.yml` | **High — verification-before-use is still inconsistent across the release install paths.** The corrected clean-install consumer uses a hardened extraction boundary; the pilot consumer still uses plain extraction before c |
| [thread 4869980678](https://github.com/qaspa-org/qaspa/pull/55#discussion_r4869980678) | resolved | `services/indexer/helper/KeyValueStore.py` | **High — disabled derived writers can still be certified as complete/current.** `config.py:19–20` accepts `ENABLE_UTXO_TABLE=false` / `ENABLE_ADDRESS_TX=false`; `VirtualChainProcessor.py:250,304` then skips those project |
| [thread 4869980696](https://github.com/qaspa-org/qaspa/pull/55#discussion_r4869980696) | resolved | `services/indexer/kaspad/KaspadMultiClient.py` | **High — endpoint verification is not immutable for the operation it authorizes.** `_classify()` overwrites shared `k.session` at line 62 before finishing identity validation. Raw ingestion and acceptance share this clie |
| [thread 4869980704](https://github.com/qaspa-org/qaspa/pull/55#discussion_r4869980704) | resolved | `services/release-bundle/RUNBOOK.md` | **High — the supported hot-backup receipt is not from the dump's snapshot.** Section 6 explicitly allows the indexer to keep running. `pg_dump` at line 280 takes one consistent snapshot, but this later independent query  |
| [thread 4904905380](https://github.com/qaspa-org/qaspa/pull/55#discussion_r4904905380) | OPEN — consume final fix | `services/release-bundle/PILOT.md` | **P1 — align compatible-update schema admission with the real startup contract.** This runbook declares same or newer db_schema compatible, but the update block checks only chain identity before stopping/replacing the bu |
| [thread 4904932859](https://github.com/qaspa-org/qaspa/pull/55#discussion_r4904932859) | OPEN — consume final fix | `services/socket/sockets/blocks.py` | **P2 — qualify the live Socket.IO source identity on reconnect.** The renewed subscription uses the socket client's sync/indexed ping and subscription acknowledgement only; it does not bind the actual source to the confi |
| #84 / #85 | resolved DAA comment at inspected head | stealth_enricher.py | Preserve exact node header DAA, typed request/response tags and normalized data; dormant Stage B behavior. |

## 2. Named test inventory (part 1)

Each row needs final implementation disposition: KEEP black-box / ADAPT white-box / EQUIVALENT with linked test / N/A with explicit reason and review. IDs are primary links, not exclusive coverage. Source anchor is snapshot only.

### __init__.py — 0 definitions

Package marker; retain as needed for reference/test imports.

### live_check.py — 0 definitions

Independent helper symbols: `rpc_at` (L21), `rpc` (L26), `cursor_is_sink` (L30), `wait_caught_up` (L40), `dag_at` (L54), `dag_state` (L60), `selected_chain` (L66), `all_blocks` (L85), `utxos_at` (L101), `identity_at` (L109), `ready_watch` (L121), `_main` (L150).

### oracle.py — 0 definitions

Independent helper symbols: `__init__` (L19), `observe_blocks` (L30), `observe_chain` (L39), `created` (L57), `spends` (L66), `view` (L71), `spends_outside_history` (L92), `address_mapping` (L96).

### test_accepted_state_db.py — 26 definitions

| Line | Exact test name | Capability IDs |
|---:|---|---|
| 171 | `test_observed_transaction_has_no_monetary_effect` | F18 |
| 178 | `test_accepted_effects_and_cursor` | F34 |
| 192 | `test_duplicate_response_is_idempotent` | F21,F34 |
| 203 | `test_chained_spend_in_one_batch` | F38 |
| 211 | `test_reorg_reverts_and_reaccepts` | F35,F36 |
| 232 | `test_reorg_to_unstored_blocks_applies_nothing_and_flip_back_matches_clean_replay` | F35,F36 |
| 253 | `test_coinbase_subnetwork_matches_node_encoding` | F26 |
| 261 | `test_incomplete_prefix_stops_and_resumes` | F32,F33 |
| 294 | `test_busy_chain_tip_lag_is_not_a_gap` | F33,F46 |
| 309 | `test_tip_reorg_to_unfetched_blocks_is_lag_but_removal_without_added_blocks_is_a_gap` | F33,F46 |
| 323 | `test_crash_before_commit_leaves_no_partial_effects_and_replay_matches_clean_run` | F34 |
| 343 | `test_in_memory_cursor_moves_only_after_commit` | F34 |
| 363 | `test_idle_tail_is_stored_without_later_blocks` | F16,F31 |
| 384 | `test_compact_pq_output_keeps_script_bytes_version_and_class` | F23,F25 |
| 401 | `test_address_history_follows_acceptance_with_received_and_spent_rows` | F39 |
| 424 | `test_stealth_outputs_follow_selected_chain_acceptance_spends_and_reorgs` | F40 |
| 466 | `test_stealth_row_observed_after_acceptance_takes_selected_chain_state` | F30 |
| 503 | `test_legacy_identity_is_not_bound_to_an_arbitrary_node` | F06,F07 |
| 513 | `test_partial_index_persists_expected_genesis_and_rejects_a_changed_configuration` | F06,F07 |
| 527 | `test_legacy_partial_index_without_expected_genesis_fails_closed` | F06,F07 |
| 540 | `test_legacy_genesis_index_can_prove_expected_genesis_from_its_immutable_start` | F06,F07 |
| 551 | `test_unbound_observed_data_is_not_a_fresh_index` | F06,F07 |
| 557 | `test_new_identity_is_bound_once_and_retains_cursor` | F06,F07 |
| 568 | `test_incomplete_rpc_never_moves_cursor_or_claims_complete_history` | F32,F44,F45 |
| 583 | `test_pruned_start_missing_accepted_transaction_keeps_history_unverified` | F32,F44,F45 |
| 600 | `test_delta_from_a_stale_or_future_start_is_rejected` | F32,F33 |

### test_backup_restore_db.py — 5 definitions

| Line | Exact test name | Capability IDs |
|---:|---|---|
| 105 | `test_restored_copy_resumes_from_its_cursor_and_matches_a_clean_replay` | F07,F45,F52 |
| 128 | `test_restored_incomplete_history_backup_stays_incomplete` | F07,F45,F52 |
| 146 | `test_restored_partial_index_keeps_expected_genesis_and_rejects_reconfiguration` | F07,F45,F52 |
| 161 | `test_restored_partial_history_backup_keeps_its_coverage_partial` | F07,F45,F52 |
| 191 | `test_restored_copy_with_a_wrong_chain_endpoint_stays_not_ready_and_intact` | F07,F45,F52 |

### test_chain_identity.py — 23 definitions

| Line | Exact test name | Capability IDs |
|---:|---|---|
| 117 | `test_correct_chain_complete_range_is_used` | F08,F09,F13,F14 |
| 122 | `test_correct_chain_insufficient_range_is_history_unavailable` | F08,F09,F13,F14 |
| 126 | `test_pruned_node_without_genesis_is_identified_by_an_indexed_pruning_point` | F08,F09,F13,F14 |
| 134 | `test_correct_chain_behind_cursor_is_lagging_not_a_new_start` | F08,F09,F13,F14 |
| 141 | `test_wrong_genesis_or_network_fails_closed` | F13 |
| 146 | `test_same_chain_without_the_anchor_is_transient_not_another_chain` | F08,F09,F13,F14 |
| 161 | `test_same_chain_proof_through_an_indexed_pruning_point_and_fail_closed_without_it` | F13 |
| 167 | `test_a_transient_primary_is_used_again_after_failover_once_it_has_the_anchor` | F08,F09,F13,F14 |
| 176 | `test_a_wrong_chain_endpoint_is_named_once_while_it_stays_refused` | F08,F09,F13,F14 |
| 185 | `test_unknown_or_partial_identity_fails_closed` | F13 |
| 192 | `test_identity_change_after_reconnect_discards_the_response` | F11 |
| 202 | `test_restart_on_the_same_chain_is_reverified_and_used` | F08,F09,F13,F14 |
| 213 | `test_primary_fails_and_secondary_is_valid` | F08,F09,F13,F14 |
| 221 | `test_both_endpoints_unavailable` | F08,F09,F13,F14 |
| 228 | `test_secondary_on_a_different_chain_is_not_a_failover` | F08,F09,F13,F14 |
| 235 | `test_source_lost_while_a_batch_is_in_flight` | F11 |
| 242 | `test_before_the_first_start_any_synced_node_is_used` | F08,F09,F13,F14 |
| 247 | `test_bootstrap_verifies_exact_genesis_and_uses_the_real_sink_daa_not_virtual_daa` | F12 |
| 276 | `test_an_overlapping_reclassification_cannot_bless_a_response_of_a_replaced_node` | F10 |
| 306 | `test_an_older_classification_never_overwrites_a_newer_one` | F10 |
| 343 | `test_bootstrap_metadata_comes_from_one_verified_session` | F12 |
| 355 | `test_bootstrap_fails_closed_while_the_endpoint_keeps_changing` | F12 |
| 363 | `test_overlapping_stream_classifications_publish_only_their_own_peer` | F10 |

### test_kaspad_channel.py — 8 definitions

| Line | Exact test name | Capability IDs |
|---:|---|---|
| 69 | `test_request_closes_its_channel` | F13 |
| 79 | `test_notify_stream_ended_by_a_node_stop_closes_its_channel` | F13 |
| 223 | `test_a_data_response_of_another_peer_is_never_accepted` | F11 |
| 240 | `test_a_wrong_peer_is_rejected_before_any_data_is_read_and_the_operation_fails_closed` | F13 |
| 256 | `test_a_disconnect_mid_operation_retries_the_whole_operation_on_one_new_stream` | F11 |
| 274 | `test_the_bootstrap_read_is_bound_to_one_verified_stream` | F12 |
| 294 | `test_the_mocked_connection_trace_a_b_a_is_rejected` | F11 |
| 334 | `test_the_stealth_enricher_reads_view_tags_on_a_verified_stream` | F29 |

### test_live_api.py — 7 definitions

| Line | Exact test name | Capability IDs |
|---:|---|---|
| 46 | `test_ready_reports_expected_chain_and_coverage` | F27,F47,F48,F56 |
| 59 | `test_wrong_chain_instance_is_not_ready` | F27,F47,F48,F56 |
| 69 | `test_balance_and_utxos_match_the_index_exactly` | F27,F47,F48,F56 |
| 89 | `test_transaction_detail_has_exact_amount_and_actual_script` | F27,F47,F48,F56 |
| 101 | `test_api_connected_to_other_node_is_not_ready` | F27,F47,F48,F56 |
| 114 | `test_address_history_lists_only_accepted_transactions` | F27,F47,F48,F56 |
| 130 | `test_top_addresses_amount_is_exact_sompi` | F27,F47,F48,F56 |

Part 1 subtotal: **69 definitions in 8 files.**

## 3. Named test inventory (part 2)

### test_live_h4.py — 1 definitions

| Line | Exact test name | Capability IDs |
|---:|---|---|
| 22 | `test_h4_money_checkpoint` | F34,F56 |

### test_live_integrated.py — 6 definitions

| Line | Exact test name | Capability IDs |
|---:|---|---|
| 174 | `test_plan_transactions_on_the_selected_chain` | F35–F39,F56 |
| 209 | `test_other_nodes_agree_with_node_a` | F35–F39,F56 |
| 223 | `test_node_utxos_by_address_equal_the_selected_chain_view` | F37,F38,F56 |
| 244 | `test_postgresql_equals_the_oracle` | F35–F39,F56 |
| 291 | `test_rest_equals_the_oracle` | F27,F48,F56 |
| 296 | `test_socket_hints_name_real_blocks_and_gaps_refetch` | F49,F50,F56 |

### test_live_money.py — 5 definitions

| Line | Exact test name | Capability IDs |
|---:|---|---|
| 41 | `test_payments_are_accepted_and_spent_outputs_are_gone` | F35–F39,F56 |
| 54 | `test_node_and_database_hold_the_same_utxos` | F37,F38,F56 |
| 59 | `test_recipient_and_change_outputs_are_exact` | F35–F39,F56 |
| 69 | `test_rest_balances_and_transaction_detail_are_exact` | F27,F48,F56 |
| 88 | `test_rest_history_shows_received_and_spent_per_transaction` | F27,F48,F56 |

### test_live_node.py — 1 definitions

| Line | Exact test name | Capability IDs |
|---:|---|---|
| 38 | `test_checkpoint_matches_node` | F34,F56 |

### test_live_reorg.py — 2 definitions

| Line | Exact test name | Capability IDs |
|---:|---|---|
| 45 | `test_index_equals_node_view` | F35–F39,F56 |
| 63 | `test_pay3_state` | F35–F39,F56 |

### test_models.py — 13 definitions

| Line | Exact test name | Capability IDs |
|---:|---|---|
| 11 | `test_requires_selected_chain_stealth_migration` | F02,F30 |
| 20 | `test_script_version_stealth_value` | F28,F29,F30 |
| 26 | `test_coinbase_subnetwork_value` | F26 |
| 35 | `test_stealth_output_dict_structure` | F28,F29,F30 |
| 65 | `test_utxo_dict_structure` | F37 |
| 84 | `test_address_tx_dict_structure` | F39 |
| 104 | `test_build_lookup_empty_list` | F28,F29,F30 |
| 111 | `test_build_lookup_single_output` | F28,F29,F30 |
| 124 | `test_build_lookup_multiple_outputs` | F28,F29,F30 |
| 141 | `test_build_lookup_preserves_all_fields` | F28,F29,F30 |
| 167 | `test_script_type_mapping` | F25 |
| 184 | `test_view_tag_valid_range` | F28,F29,F30 |
| 191 | `test_view_tag_hex_parsing` | F28,F29,F30 |

### test_recovery_db.py — 40 definitions

| Line | Exact test name | Capability IDs |
|---:|---|---|
| 207 | `test_crash_before_raw_commit` | F17,F18 |
| 231 | `test_crash_while_reobserving_accepted_blocks_keeps_their_rows` | F17,F18 |
| 248 | `test_crash_after_raw_before_accepted_effects` | F17,F18 |
| 263 | `test_crash_after_accepted_effects_before_cursor` | F34 |
| 279 | `test_crash_after_cursor_commit_attempt` | F34 |
| 300 | `test_duplicate_delta_and_duplicate_appearance` | F21,F34 |
| 315 | `test_empty_delta_changes_nothing` | F31–F38,F56 |
| 329 | `test_removed_then_reaccepted_transaction` | F35,F36,F38 |
| 347 | `test_accepted_spend_then_conflicting_reorg` | F35,F36,F38 |
| 368 | `test_missing_previous_output` | F38,F42 |
| 404 | `test_missing_address_mapping_prerequisite` | F41,F42 |
| 440 | `test_unresolved_overflow_is_kept_until_the_omitted_inputs_are_reconciled` | F43 |
| 469 | `test_unresolved_overflow_clears_only_when_every_omitted_input_resolves` | F43 |
| 485 | `test_unaccepted_junk_spend_does_not_hold_readiness` | F43 |
| 500 | `test_partial_history_does_not_track_pre_history_predecessors` | F43 |
| 510 | `test_output_without_address_does_not_stall_the_mapping` | F41,F42 |
| 516 | `test_mapping_backlog_and_coverage_views_join_in_the_readiness_reason` | F41,F44 |
| 532 | `test_two_batches_completing_out_of_order` | F32,F33 |
| 553 | `test_second_updater_waits_for_the_first` | F32,F33 |
| 568 | `test_acceptance_refuses_a_snapshot_that_could_predate_the_lock` | F32,F33 |
| 578 | `test_a_second_indexer_process_is_refused` | F04 |
| 653 | `test_a_stale_writer_never_commits_after_its_replacement_started` | F05 |
| 673 | `test_a_replacement_waits_for_a_write_already_past_its_ownership_check` | F05 |
| 717 | `test_overlapping_mapper_and_raw_writers_never_share_the_lock_connection` | F05 |
| 748 | `test_schema_outside_the_known_range_is_refused` | F02 |
| 773 | `test_small_batches_match_one_batch` | F16,F31 |
| 782 | `test_final_batch_below_threshold_reaches_accepted_state` | F16,F31 |
| 848 | `test_failover_never_mixes_chains_or_resets_the_cursor` | F11,F14 |
| 869 | `test_source_replaced_while_a_batch_is_in_flight` | F11,F14 |
| 942 | `test_final_payment_is_applied_within_the_flush_bound` | F16,F31 |
| 961 | `test_anticone_order_and_tip_lag_never_report_a_gap` | F15,F33,F46 |
| 988 | `test_acceptance_change_during_backfill` | F15,F33,F46 |
| 1011 | `test_stationary_tip_backfill_uses_reachable_sink_daa_below_virtual_daa` | F15,F33,F46 |
| 1032 | `test_restart_during_cutover_and_duplicate_overlap` | F21,F34 |
| 1060 | `test_genesis_backed_history_claims_every_capability` | F44,F45 |
| 1071 | `test_pruned_start_declares_its_range_and_never_invents_balances` | F44,F45 |
| 1097 | `test_unusable_archive_keeps_the_verified_index_and_cursor` | F44,F45 |
| 1129 | `test_source_loss_reconnects_with_bounded_backoff_and_resumes_from_the_cursor` | F11,F14 |
| 1256 | `test_a_refused_start_mutates_nothing_before_the_binding_is_checked` | F06,F07 |
| 1281 | `test_a_disabled_projection_is_refused_before_anything_is_written` | F03 |

### test_stealth_enricher.py — 15 definitions

| Line | Exact test name | Capability IDs |
|---:|---|---|
| 17 | `test_script_version_constant` | F28,F29,F30 |
| 21 | `test_coinbase_subnetwork_constant` | F26 |
| 25 | `test_parse_valid_stealth_script` | F28,F29,F30 |
| 51 | `test_parse_stealth_script_with_anchor_hint` | F28,F29,F30 |
| 71 | `test_parse_short_script_returns_none` | F28,F29,F30 |
| 82 | `test_parse_empty_script_returns_none` | F28,F29,F30 |
| 95 | `test_stealth_output_detected` | F28,F29,F30 |
| 105 | `test_regular_output_not_stealth` | F28,F29,F30 |
| 115 | `test_missing_version_defaults_to_zero` | F28,F29,F30 |
| 128 | `test_stealth_type` | F28,F29,F30 |
| 136 | `test_pubkey_type` | F28,F29,F30 |
| 144 | `test_pubkey_ecdsa_type` | F28,F29,F30 |
| 152 | `test_script_hash_type` | F28,F29,F30 |
| 160 | `test_unknown_type_returns_non_standard` | F28,F29,F30 |
| 172 | `test_view_tag_values` | F28,F29,F30 |

Part 2 subtotal: **83 definitions in 8 files.** Total: **152 named test definitions in 16 Python files**, including three helper/package files. Not an executed test count.

## 4. External acceptance inventory (do not omit)

| Existing test consumer | Retained evidence / transfer |
|---|---|
| services/api Go tests and cmd/api/ready.go | strict genesis/profile/schema/capability/cursor/freshness, exact amount/script DTO and REST recovery; actual Rust-written DB. F27,F47,F48. |
| services/socket/tests/ and existing socket workflow | actual source reconnect/readiness; consume final #55 wrong-chain rejection fix; REST remains authoritative. F49. |
| services/explorer/tests/e2e/live-chain.spec.ts and existing browser tests | delayed/out-of-order/duplicate events, missed-event refetch, current-cursor certificate, wrong chain/unavailable, exact amounts. F50. |
| services/e2e-tests/live-chain/run.sh and integrated.sh | reuse existing real node/Wallet/PQ money fixture and independent oracle; adapt actual indexer start/stop/restore commands; H3→H4 (+ supplement)→H5 on final same source. F56. |
| services/release-bundle tests, RUNBOOK.md/PILOT.md/rehearsal | verified artifact, one schema owner, native install, distinct A→B with node/miners continuing, backup/restore, reset guard, non-author runbook; no loss of external node-bin/process ownership. F52–F55. |
| All current supported indexer entrypoints (Compose, both Dockerfiles, CI and sealed release) | confirm Rust writer actually runs; no Python production writer; retained diagnostic/test helpers remain explicitly read-only. F55. |

For each final test record: exact old and new identifier; F-ID; retained/adapted/equivalent/N/A decision and reason; test source and executed implementation; command; actual run/job/receipt; executed assertions/parameter cases; source/binary SHA; result. No reduction in accepted assertions merely because the implementation language changed. An independent comparison of the actual node and two isolated DBs at the same checkpoint remains required; equality between two potentially incorrect writers alone is insufficient.

**Refresh rule:** the complete ledger is for #84 at 4a40e1d960ff24ba6ec89d2a086ad6bba7cad76e. Before implementation inspect final #55/#84 merge trees and new review/test changes in all affected paths, including newer regressions after this snapshot. Amend this inventory before deleting the old runtime. No claim of Rust execution, parity, speed or release approval is made here.


## 5. Beta-delta regression crosswalk: preserve semantics, not the upstream implementation bug

The source review of B01–B15 identified the following integration risks at the actual beta function boundaries. This is **not** a new test infrastructure or a requirement to add every listed assertion in a separate test function. First adapt the existing named test to exercise the actual Rust/SQL path and preserve its old assertions; add a narrow case only if the existing case does not cover the beta-specific behavior. Do not count the same source-level test multiple times. All remain NOT RUN on Rust.

| Group | Existing named tests to adapt / reuse | Exact additional assertion to confirm in Rust (if absent) | Scope |
|---|---|---|---|
| Tβ01 — Raw-first dependency (B03,B08) | test_idle_tail_is_stored_without_later_blocks; test_final_payment_is_applied_within_the_flush_bound; test_stationary_tip_backfill_uses_reachable_sink_daa_below_virtual_daa | At fresh start and quiet tip the raw group commits with VCP unchanged; acceptance then applies; no raw waiting for VCP's future DAA. Timer/idle and shutdown flush without another raw queue item. | Existing loop/real-DB fixture, no scheduler test framework. |
| Tβ02 — No clearing on resume (B03) | test_crash_while_reobserving_accepted_blocks_keeps_their_rows; test_duplicate_delta_and_duplicate_appearance | Re-observe already accepted raw blocks across restart, accepted flags/UTXO/history/cursor unchanged; all block appearances retained. | Reuse existing crash/replay and node oracle. |
| Tβ03 — Prefix vs response tail (B10) | test_incomplete_prefix_stops_and_resumes; test_delta_from_a_stale_or_future_start_is_rejected; test_busy_chain_tip_lag_is_not_a_gap | Capture actual second RPC start after a partial prefix; it equals last committed accepting block, never the last block returned/queued. No fetch-ahead skip on rejected delta. | One selected transport and VCP path, existing test fixture. |
| Tβ04 — Empty/removed-only response and idle tip (B10,B11) | test_tip_reorg_to_unfetched_blocks_is_lag_but_removal_without_added_blocks_is_a_gap; test_reorg_to_unstored_blocks_applies_nothing_and_flip_back_matches_clean_replay; test_incomplete_rpc_never_moves_cursor_or_claims_complete_history | A removed-only response is evaluated, not dropped by the fetcher; no partial monetary undo without applicable prefix. Empty success distinct from error/incomplete; no artificial confirmation distance withholding final payment. | Existing acceptance cases; one small fetch-call assertion if needed. |
| Tβ05 — Atomic VCP save (B09,B11) | test_crash_after_accepted_effects_before_cursor; test_crash_after_cursor_commit_attempt; test_a_stale_writer_never_commits_after_its_replacement_started | Inject failure at actual Rust cursor/commit seam, observe DB from independent connection; either all accepted effects and cursor are committed or none. Subsequent request starts at actual durable cursor; applied metric never ahead. | Existing real PostgreSQL crash/fence family; no duplicate checkpoint mechanism. |
| Tβ06 — Startup/read error vs absent key (B04,B05,B07,B09) | test_a_refused_start_mutates_nothing_before_the_binding_is_checked; test_legacy_partial_index_without_expected_genesis_fails_closed; test_bootstrap_fails_closed_while_the_endpoint_keeps_changing | Bound index with raw progress and missing/invalid accepted cursor outside valid initial binding refuses rather than substituting raw/tip; transient DB read failure does not become missing. Valid empty/initial anchor succeeds. Existing vars keys stay canonical. | Add one focused parameterized startup case only if existing tests lack it. |
| Tβ07 — Source epoch (B02,B10) | test_source_loss_reconnects_with_bounded_backoff_and_resumes_from_the_cursor; test_a_data_response_of_another_peer_is_never_accepted | Replacement while raw or accepted response outstanding cannot publish mixed-source result; whole operation retries from committed state. Distinguish same-chain lag/partial from wrong/unknown. | Actual chosen local client, no permanent second transport. |
| Tβ08 — Field and appearance fidelity (B01,B14,B15) | test_compact_pq_output_keeps_script_bytes_version_and_class; test_duplicate_delta_and_duplicate_appearance; test_coinbase_subnetwork_matches_node_encoding; H5 exact API/SQL field checks | Local typed script/version/canonical address, amount/index/sequence/nonce checked without narrowing; preserve consumed parent-level and all observed block relations. No covenant/compute_budget activation. V1/V2 choice comes from actual local probe, not optional unwrap. | Reuse shared corpus and real node response; no new protocol codec or generalized mapping layer. |
| Tβ09 — Excluded modes and diagnostics (B01,B06,B12,B13) | test_a_disabled_projection_is_refused_before_anything_is_written; existing Go readiness and sealed-release preflight | Unsupported pruning/filter/reset/auto-upgrade never active; raw/VCP counters are diagnostics, existing Go readiness tied to verified DB. No additional public HTTP listener or upstream default resolver. | One config admission case and existing consumers; no separate dashboard or readiness service. |

### 5.1 Cross-layer execution and proof order

- I0/I1: actual selected-beta build, local transport and binding probe; run startup/identity cases first. Record exact source/binary and real DB, not just typecheck.
- I2: raw commit/fields/appearance/flush tests (Tβ01/Tβ02/Tβ08) against actual Rust; keep independent SQL observer and existing Python reference.
- I3/I4: actual accepted-prefix, reorg, cursor/fence, failure/reconnect and incomplete-history cases (Tβ03–Tβ07); only then claim monetary/recovery parity.
- I5/I6: existing installed H5, real node/wallet/SQL/REST/socket/browser, clean artifact/maintenance/rollback and measured workload, no Python live writer. Check excluded modes/diagnostics through existing readiness and installed harness (Tβ09).

Existing named test count stays 152 for the pinned Python snapshot. These nine crosswalk groups and additional proposed assertions are **not** nine executed tests or an increase of product scope. Before implementing, refresh final merged #55/#84 and newly introduced regressions; port exact final behavior rather than recopying obsolete historical tests. In later upstream updates, use the existing affected-test classifier rather than requiring full dual-writer migration on every patch.

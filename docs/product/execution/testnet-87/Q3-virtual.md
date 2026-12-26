# Q3: ordered acceptance, virtual state, templates and branch changes

[Execution index and shared rules](README.md) · [Scope](../TESTNET_87_QUHASH.md) · [Transfer source](../TESTNET_QUHASH_PORT.md#4-q3--acceptance-virtual-state-and-reorganization)

This is a proposed implementation runbook, not an implementation receipt or an allocation of protocol identifiers.
It expands existing Q3 only. Q1 owns record bytes and queue primitives; Q2 owns stores, serialization and failure-safe caches;
Q4 owns pruning and import installation. Consume their reviewed interfaces. Do not implement another accumulator or importer here.
Keep the 44/MuHash chains and their serialization unchanged. Candidate selection comes from the reviewed trusted local profile;
do not copy the donor's `header.version >= BLOCK_VERSION_PQ` algorithm selector or permit a received header to select state rules.
No network activation, public deployment, premine, live conversion or Mainnet decision is authorized by these cards.

## Entry and source facts

- Re-read the execution index, current repository instructions and moving integration heads before edits. Never revert another worker's changes.
- Planning source: Qaspa `622d3c154`; relevant production functions below were inspected in that tree.
- Read-only donor: release `e14645cb9ff99d0d01ad10f3ac5833a7791ee2ff`; extract only the cumulative `045eb46a470612b87fe80cb1b0cbbd5b54763614..08c686251478ae7523ed8b6d5c994fa3eecf3c54` changes.
- Use plain donor SHAs and paths for provenance. Do not contact, tag, notify or create cross-repository references to the original project.
- Q3 may begin after Q1's exact record/event vectors and Q2's frame/cursor/spend/index interfaces pass their own tests.
- Q2 must provide a candidate commitment representation, `BlockQueueStore`, `FrameDataStore`, `ActiveFrameStore`, spend-set storage,
  `QueueDiff`, `QueueView`, and a post-commit cache publication contract. Names may follow donor names; record any reviewed local rename.
- Do not guess missing profile/header/genesis decisions. Keep the candidate unavailable to operators while those inputs are unresolved.
- Donor Q3 inventory is six paths, 1,457 changed lines; Qaspa base budget is about 750 production plus 1,250 test lines.
  Re-estimate the actual diff. Do not split atomic invariants solely to meet that estimate.

Deliver the [producer-side frame bound](ENGINEERING.md#frame-memory-and-transport) to Q4/Q5 with the replay result. Identify exactly which paths enforce the accepted witness length and which reuse a prior check. A mempool limit cannot bound a consensus mergeset.

## Exact junction map

All paths in this table are repository-relative. `virtual_processor/` abbreviates `consensus/src/pipeline/virtual_processor/` only here.

| Existing Qaspa junction | Before | Required after / donor reference |
|---|---|---|
| `virtual_processor/utxo_validation.rs::UtxoProcessingContext` | Owns `multiset_hash: MuHash` and acceptance/diff/reward fields | Accumulator passed separately; retain Qaspa `accepted_tx_ids`, rewards, acceptance indices and pruning sample. Donor lacks Qaspa's accepted-ID handling. |
| `calculate_utxo_state` in that file | Mutates context MuHash while calculating final `mergeset_diff` | Generic `A: UtxoAccumulator + Send`; `acc.add_transaction` for selected-parent coinbase, then `acc.merge(block_acc)` in mergeset order. |
| `validate_transactions_with_muhash_in_parallel` | Returns accepted indexed transactions and `MuHash` | Rename to `validate_transactions_with_accumulator_in_parallel`; return accepted indexed transactions and `A`; use `A::from_transaction`, `A::identity`, ordered `merge`. |
| New `calculate_quhash_events` in that file | Absent | Collect `Vec<HashedEvent>`, finish `mergeset_diff`, then `net_events(events, &ctx.mergeset_diff)`. |
| `verify_expected_utxo_state` | Finalizes context MuHash | Accept computed expected root explicitly; retain `BadUTXOCommitment`, accepted-ID Merkle, coinbase, pruning-point and transaction checks, returning local `BlockProcessResult<()>`. |
| `virtual_processor/processor.rs::resolve_virtual` and `sink_search_algorithm` | Carry one `UtxoDiff` and fetch sink MuHash | Carry paired `VirtualDiff`; initialize at prior sink; preserve stable gate, lock order, finality and candidate ordering. |
| `calculate_utxo_state_relatively` | Reverse/apply UTXO diffs | Move UTXO and queue overlays through the identical selected-parent path; validate before attaching fresh queue changes. |
| New `calculate_commitment` in `processor.rs` | Absent | Local fixed-profile branch: legacy accumulator or selected-parent cursor + ordered events + `QueueView::prefetch` + `Queue::apply`. |
| `commit_utxo_state` | Stores block diff, MuHash, acceptance, pruning sample, UTXO-valid status | Store applicable commitment data and optional immutable frame before exposing cached diff/status; no active sink index edits here. |
| `calculate_virtual_state` / `calculate_and_commit_virtual_state` | Take sink MuHash and advance `UtxoDiff` | Compute transient virtual queue update from sink; retain only commitment in virtual state; apply virtual mergeset only to `VirtualDiff.utxos`. |
| `commit_virtual_state` | Batch virtual UTXOs and selected-chain path, then `state.commit_batch` | Add winning sink active-frame/spend changes to same batch; preserve local post-durable state/cache/LKG publication. |
| `build_block_template_from_virtual_state` | `virtual_state.multiset.clone().finalize()` | Read selected profile's committed virtual root; keep Qaspa accepted-ID Merkle, payout accounting, mass and parent rules. |
| `process_genesis`, `VirtualState::from_genesis` | Empty MuHash | Candidate uses verified `Cursor::initial()` and no frame/spends; Q2 supplies representation and initialization storage. |
| `virtual_processor/test_block_builder.rs::build_block_template_with_parents` | Reverse virtual diff; fetch PoV sink MuHash | Same paired overlay and PoV commitment path as normal code, with no virtual preview publication. |
| `consensus/src/consensus/{test_consensus,utxo_set_override}.rs` | Test/devnet funding through MuHash import | Explicit test-only ordered queue fixture support; production candidate rejects funded overrides. Coordinate test plumbing with Q2. |

## Card: collect deterministic events without changing acceptance

**Ownership:** `utxo_validation.rs`, with tests in its existing test module. Read Q1's
`consensus/core/src/{quhash.rs,utxo/accumulator.rs}`; do not edit their record contract independently.

1. Change `UtxoProcessingContext::new(ghostdag, selected_parent_multiset)` to `new(ghostdag)` after moving the accumulator outside it.
   Preserve capacities and every Qaspa field. Adapt callers together so no context silently starts from an empty parent accumulator.
2. Change `calculate_utxo_state<V>` to `calculate_utxo_state<V, A>(ctx, acc, selected_parent_utxo_view, pov_daa_score)`.
   The legacy caller initializes `acc` from the selected parent's persisted MuHash, not `A::identity()`.
3. Keep the selected-parent coinbase addition first, exactly once, at the **accepting** `pov_daa_score`.
   Keep `accepted_tx_ids.push(coinbase_id)` and the selected-parent acceptance entry at original block index zero.
   Other mergeset blocks' coinbases remain reward metadata, not additional accepted coinbase transactions.
4. Keep `once(selected_parent).chain(consensus_ordered_mergeset_without_selected_parent(...))` unchanged.
   Compose the parent UTXO view with the accumulated mergeset diff before validating each block.
   Keep selected-parent `SkipScriptChecks`, other-block `Full`, all Qaspa validation flags and fee accounting.
5. Rename the parallel accumulator helper as mapped above. Every accepted transaction emits spends in input order,
   then creations in output order. Missing-input/script-rejected transactions emit neither events nor accepted IDs.
   Preserve original `index_within_block` values after filtering. Never renumber survivors.
6. The parallel reduction may group consecutive ranges differently but must concatenate left before right.
   `merge` is associative, not commutative. Do not collect by worker completion, sort digests, iterate an event hash map,
   use an unordered bridge, or combine arbitrary partitions. Retain the existing Rayon-order regression.
7. Append each block's accumulator only in the outer consensus order. Build the final `UtxoDiff` through existing accepted-transaction logic.
   In `calculate_quhash_events`, run `net_events` only after all accepted mergeset transactions have updated that final diff.
   A create followed by its spend inside this mergeset disappears as a pair; other event positions remain unchanged.
8. Populate spend digests from the original input `UtxoEntry`, including its original accepting DAA, coinbase flag and script.
   A reaccepted creation on another accepting block can have a different record digest; do not reuse a digest merely by transaction ID.
9. Change `verify_expected_utxo_state(..., header)` to `(..., header, expected_commitment)` and compare first as before.
   Preserve the local error's actual/expected order and all remaining validation. Do not add donor SMT/sequencing return values.

**Check:** port donor `utxo_validation::tests::test_parallel_quhash_accumulation` with 129 transactions,
one unfunded transaction at index 65 and worker counts 1 and 8. Expected surviving original indices are `1..=129` excluding 65;
expected event vector equals a sequential acceptance fixture. Use Qaspa constructors without donor covenant/compute-budget parameters.
The test must fail if either order or the rejected transaction leaks into the stream. Handoff actual indices and event bytes to replay tests.

## Card: follow the candidate selected parent through reorganization

**Ownership:** paired overlay and replay portions of `processor.rs`; Q2 owns the underlying `QueueDiff` methods.

1. Introduce donor-shaped `VirtualDiff { utxos: UtxoDiff, queue: Option<QueueDiff> }`, or the reviewed equivalent.
   `utxos` always describes a change **from persisted previous virtual UTXOs**; `queue` always describes a change
   **from persisted previous sink indexes**. Both describe the same candidate selected-parent checkpoint during search.
2. Implement `to_sink`: `utxos = state.utxo_diff.clone().to_reversed()`; candidate queue starts empty at the persisted
   `block_cursor(state.ghostdag_data.selected_parent).next_seq`. Do not reverse a virtual queue: it was never installed.
3. Replace old accumulated-diff initializations in `resolve_virtual` and `TestBlockBuilder` with this constructor.
   Remove the redundant `get(new_sink)` MuHash argument only after commitment lookup moves into `calculate_commitment`.
4. In `calculate_utxo_state_relatively`, retain the known-disqualified early return without changing either overlay.
   On each downward edge child→parent, apply reversed child's UTXO diff and
   `queue.detach(frame_store, active_reader, parent_cursor, child_cursor)`.
   Resolve sibling frames by `(ordinal, tail_hash)`, never ordinal alone. Preserve a partially consumed boundary frame.
5. At the split both overlays must describe the split checkpoint. On upward edges with a cached UTXO diff,
   also load parent/child cursors and `attach_cached`. A cached diff implies the matching immutable cursor/frame is already durable.
   Missing cursor/frame is a storage failure, not permission to use MuHash or pretend the child is valid.
6. For a fresh child, compose `stores.utxo_set` with `diff.utxos`, calculate its commitment update without publishing it,
   and run the full existing `verify_expected_utxo_state`. Only on success add `ctx.mergeset_diff` and attach cursor/spends.
   Then persist the independent verified block using `commit_utxo_state`. The returned `diff_point` advances only with both overlays.
7. Invalid root, accepted-ID root, coinbase, pruning point or own transaction context: retain the local disqualification path;
   discard that child's update and leave both overlays at its valid parent. Propagate disqualification to descendants as currently done.
   Keep immutable valid ancestors from an unsuccessful candidate search; they are valid block history, not a provisional sink.
8. Preserve the existing sink-search retry topology. A→losing candidate→another candidate must reuse the correctly rewound paired view,
   not the first candidate's prefetched frames. Each `QueueView` belongs to its exact borrowed overlay version.
9. `calculate_commitment` loads the cursor for `ctx.selected_parent()`, creates net events and a `QueueView` over immutable frames,
   persisted active mapping/spends and this candidate's queue overlay. Prefetch before `Queue::apply`, under current lock ownership.
   The queue marks **all** net spends before rotating any inherited event and creates at most one new frame per update.
   Use `QueueUpdate` unchanged; do not reimplement rotations, decrement skip manually or persist prefetch answers.

**Check:** fresh execution and `attach_cached` must yield identical logical queue/spend state through a partial head.
Switch A→B→A, try two disqualified branches, reopen on B and extend. Compare at the split and every attached edge;
comparing only the final UTXO balance misses queue corruption. Retain existing finality and merge-depth tests.

## Card: commit winning sink state and publish virtual state

**Ownership:** `commit_utxo_state`, `calculate_virtual_state`, `commit_virtual_state`, and notification adaptation in `processor.rs`.
Coordinate the cache failure boundary with Q2 before treating this card as complete.

1. Use an explicit per-update result, donor `CommitmentUpdate` or equivalent: legacy MuHash versus candidate `QueueUpdate`.
   Candidate finalization is `update.cursor.commitment()`. No successful candidate path stores or reads a fallback MuHash.
2. `commit_utxo_state` stages optional frame at `(cursor.next_seq - 1, cursor.tail_hash)`, block→cursor, UTXO diff,
   acceptance data, pruning sample and UTXO-valid status in the block batch. Identical sibling frames may use existing
   idempotent insertion; conflicting bytes at the same complete key are an error. Empty update has no new frame.
   Publish cached diff/status only after its matching cursor/frame batch succeeds. Preserve Qaspa notices and validation fields.
3. `calculate_virtual_state` uses the candidate sink's cursor and paired overlay, calculates DAA/bits/median-time as before,
   then calculates the virtual mergeset update. Add only its UTXO diff to `accumulated_diff.utxos`.
   Put its root in virtual state, alongside the accepted IDs and rewards from this calculation.
   **Never** attach the virtual queue update to the persisted sink overlay or store its optional frame/spend markers.
4. Therefore persisted virtual UTXOs may be ahead of the sink queue by exactly `VirtualState.utxo_diff`.
   Another sibling can change virtual parents, UTXOs and next root while the sink, active mapping and persisted spend set stay identical.
   On the next resolve, reverse that virtual UTXO diff and recompute from the sink, without stacking two previews.
5. In `commit_virtual_state`, hold the existing virtual write/selected-chain guards and required active-frame guard.
   Stage `accumulated_diff.utxos`, winning sink `QueueDiff::write_batch`, selected-chain changes and new virtual state
   in **one** durable batch. Keep `DbVirtualStateStore::commit_batch`, not donor `set_batch` followed by `db.write`.
   Q2's active/spend/UTXO/selected-chain caches must also remain at their previous revision on rejected batch writes.
   The current `commit_batch` comment explicitly does not guarantee rollback for other stores' caches: extending the batch alone is insufficient.
6. Keep `worker` waiting while `resolve_virtual()` reports unstable state. Preserve lock order:
   pruning lock, pruning point/meta, virtual stores, then existing downstream guards. Keep pruning-meta read guard through commit
   and notification generation capture, so import cannot lower stability during an in-flight resolve.
7. After successful commit only, inform pruning and emit the current notification sequence: `NewBlockTemplate`, `UtxosChanged`,
   `SinkBlueScoreChanged`, `VirtualDaaScoreChanged`, subscribed `VirtualChainChanged`.
   `UtxosChanged` receives the **full old-virtual→new-virtual UTXO diff**, new virtual parents and current
   `pruning_meta_read.utxo_set_generation()`. Do not transplant the donor's generation-less constructor or different pruning message.
   The chain notification uses actual added/removed chain path and stored acceptance data, never provisional search candidates.

| Failure boundary | Required action and retry behavior |
|---|---|
| Queue read/prefetch/detach/attach fails | Discard unsuccessful view/update; do not classify a valid block as consensus-invalid because storage failed. Existing internal storage failures may terminate processing; no success/task acknowledgement or notifications. Reopen/retry from the last confirmed state. |
| Block verification rule fails | Mark only through existing disqualification semantics; no cursor/frame for invalid block, no queue attach; continue search from last valid ancestor. |
| Block-history batch rejected | No cached UTXO-valid status/diff/cursor without the rest. Abort resolve; retry after reopening or restoring Q2 cache coherence. Never acknowledge successful processing. |
| Final virtual batch rejected | Previous durable virtual state, selected chain, active indexes, spend set and LKG remain authoritative. Discard candidate; no pruning message or change notifications. Verify cache/disk agreement before any in-process retry. |
| Failure after final durable batch but before notification | State remains committed; do not reverse it or replay debit-like deltas blindly. On restart derive from committed state. Existing notifications are not a durable exactly-once event log; do not invent such a guarantee. |
| Shutdown while import remains unstable | Preserve pending-task/shutdown behavior; do not release tasks as `StatusUTXOValid` from stale state. Q4 owns subsequent import retry and stable publication. |

**Check:** use Q2's supported rejected-write boundary, not deletion under an open DB. Assert disk reopen, cache, LKG,
active mapping, spends, virtual root and notification capture all remain on the old checkpoint. Valid immutable blocks from an earlier
successful block batch may remain. A retry must produce the same next template as clean execution, without duplicate frame/state changes.

## Card: templates, coinbase and genesis plumbing

**Ownership:** template/genesis portions of `processor.rs`, `test_block_builder.rs`; bounded test plumbing in `test_consensus.rs`
and `utxo_set_override.rs`. Q2 owns persisted representation; identity owner supplies reviewed header version and empty-genesis vector.

1. Replace template MuHash finalization with the selected representation's root accessor. Preserve snapshot ownership:
   validate candidate transactions against the locked virtual UTXO view, retain its `Arc<VirtualState>`, then build from that same state.
   Do not fetch a newer queue root after dropping the read lock. Preserve fees, parents, accepted-ID root and red-reward accounting.
2. Template header root commits to the **past/virtual** state. The newly inserted template coinbase and its ordinary transactions
   do not enter that header's accumulator. They enter later when accepted by a child/mergeset.
   A valid child processing its selected parent's coinbase must not count the child's own coinbase prematurely.
3. Use the reviewed compiled header version consistently in normal templates, validation and test helpers; preserve old profile values.
   Do not import donor version 3 or TN14 activation configuration as a Qaspa decision.
4. In `TestBlockBuilder`, compute PoV paired overlay→PoV virtual state→PoV UTXO view via `accumulated_diff.utxos`.
   Validate supplied transactions there. Drop the preview without active/spend/frame publication; immutable independently verified blocks
   encountered during search may still be persisted through the normal block path.
5. `process_genesis` stores candidate initial cursor, no frame and empty spend set; initializes selected chain and virtual state
   through reviewed Q2 initialization. Assert root equals the approved empty-genesis commitment. Genesis has no monetary output.
   Do not use the donor's preallocation helper to make the actual candidate start funded.
6. Seeded fixtures are explicit test-only state with deterministic funding order, a recomputed test genesis hash and isolated DB.
   Never iterate an unordered funding map to define queue order. Keep legacy `devnet-prealloc` behavior on its own profiles;
   refuse a nonempty override on the public candidate even if that feature is compiled. No fixture may enable a production bypass.

**Check:** repeat templates at unchanged state; insert template and verify stored block cursor equals its header root; then verify the
next root includes the newly accepted coinbase. Corrupt only the root and require `StatusDisqualifiedFromChain`, unchanged sink/indexes,
and no invalid block cursor. Existing reward-query tests must still pass with omitted blue outputs and red aggregates.

## Worked logical trace to transcribe into fixtures

These symbols denote complete record digests, not outpoints alone. `+a` is a create event with the creating txid bucket;
`-a` retains that bucket and digest. Hex commitments come from Q1's independent reference over the explicit fixture bytes,
not invented constants here. The following is an isolated queue/reorg fixture, not a funded public genesis.

Start at common block P: one retained frame `F0=[+a1,+a2,+a3,+a4,+a5,+a6,+a7,+a8]`,
`next_seq=1, frame_count=1, length=8, skip=0`, no spend markers, live UTXOs `{a1..a8}`.
P's accepted coinbase is explicitly a zero-output **queue fixture**; full consensus tests must also include real rewarded coinbases.

| Step | Net events / head work | Expected cursor, appended frame and logical state |
|---|---|---|
| Child-state A from P | `[-a8,+x]`; mark a8 first; inspect six inherited creations a1..a6 | `F1A=[-a8,+a1,+a2,+a3,+a4,+a5,+a6,+x]`; inherited suffix `[+a7,+a8]`; `next_seq=2, frame_count=2, length=10, skip=6`; markers `{a8}`; live `{a1..a7,x}`. |
| Alternative child-state B from P | `[-a7,+y]`; mark a7 first; inspect a1..a6 | `F1B=[-a7,+a1,+a2,+a3,+a4,+a5,+a6,+y]`; same cursor counters as A but different tail/root; markers `{a7}`; live `{a1..a6,a8,y}`. |
| Installed sink A→split P | Reverse A's UTXO diff; detach A against P cursor | Candidate returns to `length=8, skip=0, next_seq=1`; remove a8 marker in overlay; discard candidate F1A mapping, retain immutable F1A bytes. |
| Split P→installed sink B | Apply B's diff; `attach_cached(P,B)` | Replace active ordinal 1 with tail B; final UTXO delta A→B removes `{a7,x}` and adds `{a8,y}`; marker a8 false, a7 true; F0 complete prefix remains available. |
| B→A | Detach B, attach cached A | Original A cursor/root, active tails and markers restored byte-for-byte; no second immutable F1A variant is created. |

For an actual mergeset-order fixture, use `base→A1→A2`, `base→B1→B2`, then merge M with parents `[A2,B2]` and forced deterministic tie-breaking.
A2 spends funded p→x; B1 has an independent q→t0,t1 plus a conflicting p spend; B2 spends t0→u.
At M, acceptance order is A2 first, then B1, then B2. Raw event order is `[coinbase(A2) outputs, -p,+x,-q,+t0,+t1,-t0,+u]`;
the conflicting B1 transaction emits nothing and keeps a hole in its original block indices. Final net events are
`[coinbase(A2) outputs,-p,+x,-q,+t1,+u]`. The t0 pair cancels; t1 stays before u.
The selected-parent cursor at A2 already covers its past, not A2's own transactions. Never apply A2's spend twice.
Repeat with the opposite branch winning and changed acceptance DAA; recompute creation records and expected root from fixture bytes.
To test same sink/growing mergeset, use three spending siblings as in the donor test: add siblings one by one while retaining the winner;
virtual root and UTXO diff change, but sink frame count/active tails/spend markers stay fixed until their child becomes sink.

## Test roster, commands, expected evidence and handoff

The names below are source observations, **not local pass receipts**. Port donor tests without its unrelated sequencing/covenant fields.
Existing Qaspa module prefix is `pipeline::virtual_processor::tests`; helper order test is under `utxo_validation::tests`.

| Source | Exact observed tests / action |
|---|---|
| Donor `consensus/src/pipeline/virtual_processor/tests.rs` | Port `muhash_quhash_mergeset_commitments_and_acceptance_test`, `quhash_queue_stays_at_sink_while_virtual_mergeset_grows`, `quhash_double_search_disqualified_test`; adapt `tn14_templates_and_validation_use_only_quhash` to local profile naming. |
| Same donor file | Borrow `run_muhash_quhash_dag`, `assert_quhash_mergeset` and the live-set/spend reconstruction assertions in `TestQueueStore`. Its replay calls production queue/event generation: add Q1's separate FIFO oracle for independent expected state. |
| Donor `consensus/quhash-store/src/view/tests.rs` | Q2 supplies `cached_spends_match_fresh_execution_across_a_partial_head`, `missing_consumed_frame_leaves_the_candidate_unchanged`, `returning_to_the_sink_cancels_both_suffixes_and_spends`; Q3 exercises their integration in branch search. |
| Existing Qaspa `tests.rs` | Retain `template_mining_sanity_test`, `antichain_merge_test`, `basic_utxo_disqualified_test`, `double_search_disqualified_test`, `merged_reward_queries_use_actual_coinbase_accounting`, `merged_reward_queries_preserve_omitted_blue_output_positions_and_distinct_fees`, `merged_reward_queries_include_zero_and_positive_selected_parent_red_aggregates`. |
| Existing Qaspa `model/stores/virtual_state.rs::tests` | Preserve `staged_virtual_state_is_invisible_until_the_related_batch_commits`, `discarded_initial_state_does_not_initialize_the_store`, `read_only_write_failures_preserve_the_reopened_state_and_both_views`; Q3 final-batch test must additionally cover active/spend/UTXO caches and notifications. |
| Existing Qaspa `processor.rs::pruning_utxo_multiset_tests` | Preserve `failed_import_keeps_virtual_processing_gated_until_a_successful_retry` with Q4; it protects worker acknowledgements, generation-bound updates and unstable import. |

Planned candidate commands, from repository root after Q1/Q2 and these cards compile:

```sh
cargo test --locked -p kaspa-consensus --lib pipeline::virtual_processor::utxo_validation::tests -- --nocapture
cargo test --locked -p kaspa-consensus --lib pipeline::virtual_processor::tests -- --nocapture
cargo test --locked -p kaspa-consensus --lib model::stores::virtual_state::tests -- --nocapture
cargo test --release --locked -p kaspa-consensus --lib pipeline::virtual_processor::processor::pruning_utxo_multiset_tests -- --nocapture
```

Require exit 0 and a nonzero selected-test count on every command. A compile error, ignored case or zero-test match is not acceptance.
Run the fixed DAG with workers 1 and 8, same ordered funding/events and independent reference; include 63/64/65 event boundaries,
rejected middle transaction, removed/reaccepted transactions, partial-head A→B→A, second disqualified search, reopen on B and failed final commit.
At each block and virtual checkpoint retain accepted `(block,index,txid)` order, complete UTXO records, raw/net event bytes,
cursor root/head/tail/length/frame_count/skip, active ordinal→tail mapping, spends, full virtual diff and next template root.
Same-history restart must preserve the cursor exactly. Fresh Q4 import may renumber local `next_seq`; compare logical queue and commitment there.
Do not copy donor pinned DAG roots as Qaspa expected roots: transaction/header encoding and accepted-ID rules differ.

Handoff to integration and Q4: actual source SHA, changed paths, selected test names/counts, exact command/exit/log hashes,
fixture/reference hashes, first divergent checkpoint for failures, and confirmed final-batch publication behavior.
State which fixture used seeded funds or simulated PoW. Full-depth reward/recovery qualification remains with the integrated rehearsal.
Rollback of an unactivated slice means revert its dependent code slices in reverse order and reopen only compatible isolated test data;
never downgrade a candidate database in place or reinterpret it as MuHash. Preserve failed DB/log evidence until diagnosis is complete.

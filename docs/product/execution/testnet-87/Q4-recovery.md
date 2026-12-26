# Q4a/Q4b: pruning, verified export and recoverable installation

Implementation task cards; no implementation or test execution is claimed here. Start at the [execution index](README.md), then read [the transfer contract](../TESTNET_QUHASH_PORT.md#5-q4--pruning-import-and-recovery). These cards refine existing Q4, not protocol IDs, new consensus fields, a live migration, or release approval. Candidate selection remains unavailable to ordinary operators until the complete integration works.

Source checked: local plan tree `622d3c1548cd2621ffe3a916c630d7afc36c1943`; read-only donor checkout `e14645cb9ff99d0d01ad10f3ac5833a7791ee2ff`; selected donor diff `045eb46a470612b87fe80cb1b0cbbd5b54763614..08c686251478ae7523ed8b6d5c994fa3eecf3c54`. The Q4 source files below are unchanged between the selected tip and that release. Reinspect the destination head before editing; preserve landed Qaspa fixes. Donor paths and symbols are comparison inputs, never instructions to merge its branch.

## Shared inputs and ownership

- Q1 supplies the reviewed record bytes, cursor metadata, `FrameDecoder`, event limits and independent queue vectors. Do not invent missing record fields or limits here.
- Q2 supplies frame/cursor/active/spend stores, atomic writes with post-success cache publication, native key range iteration, profile-bound DB open and retained-stage handling. Required import/checkpoint prefixes must come from its reviewed local registry allocation; donor prefix numbers are not allocations.
- Q3 supplies deterministic queue/UTXO agreement and the virtual installation boundary. Coordinate edits to `consensus/src/pipeline/virtual_processor/processor.rs`; Q4 owns import verification and install sequencing, Q3 owns ordinary acceptance, reorg and templates.
- Q4 owns local pruning verification, export, importer/checkpoint and installation/retry tests. Q5 owns peer messages, route lifetime, flow registration, credit, cancellation and both IBD callers. Keep transport details outside the importer.
- Index handoff covers `components/consensusmanager/src/lib.rs`, `indexes/utxoindex/src/index.rs` and `indexes/processor/src/processor.rs`. Coordinate any result-bearing reset change with their consumers; do not silently change a shared trait in isolation.
- All fixtures use disposable private candidate data. Preserve old MuHash profile encodings, errors, tests and directories. No upstream publication, mentions, cross-repository conversation links or notifications; provenance is plain SHAs and paths.

Before Q4a starts, record actual destination SHA, Q1-Q3 dependency heads, trusted candidate profile/format manifest hash and fixture hashes. Before Q4b starts, Q4a must export a verified fixture and Q2 must demonstrate a real reopen. If a dependency is missing, prepare tests/documentation without enabling an incomplete production path.

Use the [source-difference table](ENGINEERING.md#moving-source) before editing proof or manager paths. Preserve existing fallible proof creation, trusted selected-parent checks and retention-point behavior on temporary storage failure where present. Q4b includes any mechanical flow caller changes needed for its shared signatures. Hand `ibd/flow.rs` to Q5 after those compile.

## Source map: read and edit in this order

| Step | Donor source/symbol | Local destination and required adaptation |
|---|---|---|
| 1 | `consensus/core/src/api/mod.rs`: `QuHashExportMode`, export constants/type, `QuHashImport`, `open_quhash_import`, two stream methods | Same API module; keep local fallible `append_imported_pruning_point_utxos`. Add only required QuHash APIs; no SMT, sequencing or header-version dispatch from donor. |
| 2 | `consensus/src/consensus/quhash_import.rs`: `ImportIndex::{record_events,consume_utxo}` | New same-path module; Q4a introduces reusable reconciliation needed by pruning, Q4b completes importer. Coordinate visibility rather than duplicate event pairing. |
| 3 | `consensus/src/pipeline/pruning_processor/processor.rs`: `advance_pruning_utxoset`, `assert_quhash_commitment`, `prune` | Same path; retain local pruning-update lock, transitional-state checks, finality/depth checks and recovery workflow. Use trusted local state mode, never donor network suffix or block-version thresholds. |
| 4 | `consensus/src/consensus/quhash_export.rs`: `read_quhash_export`, `export_quhash`, `export_utxo_range`, `export_error` | New same-path module, registered in `consensus/src/consensus/mod.rs`; adapt Qaspa stores/errors and expose through local API. |
| 5 | `quhash_import.rs`: `Checkpoint`, `Import`, `open`, `start`, `commit_frames`, `QuHashImport` implementation | New same-path module and import lease on local `Consensus`; map every fallible read, decode and batch write. Bind checkpoint to local identity and instance. |
| 6 | `consensus/src/pipeline/virtual_processor/processor.rs`: `import_quhash_pruning_point`, `install_pruning_point_utxo_set` | Adapt local `import_pruning_point_utxo_set`; preserve persisted-store verification, full transaction checks, delayed position publication and propagated storage errors. Do not replace it with donor's earlier position update. |
| 7 | `consensus/src/consensus/mod.rs`: catch-up, reset, API delegation; `consensus/src/processes/pruning_proof/apply.rs`: placeholder | Preserve local `validate_and_commit_pruning_catchup`, `intrusive_pruning_point_update`, and atomic placeholder/stable-false commit. Q4b adds install state handling, not a separate proof verifier. |
| 8 | Donor `quhash_export/tests.rs`, `quhash_import/tests.rs`, pruning test module | Port same-path tests with local entry constructors and compiled candidate fixtures. Add the Qaspa-specific persisted-store, failure and generation cases below. |

## Q4a task card: retention, reconciliation and local export

**Deliverable:** one reviewable slice demonstrating verified pruning/export without peer transport or activating candidate startup. Planning budget is approximately 1,150 changed lines; keep a larger coherent verifier together if the measured patch requires it.

1. Create a small disposable DAG fixture from Q3, with at least two frames, a partially consumed oldest frame, create/spend pairs across frames, unmatched old spends, live rows in buckets 0 and 127, empty middle buckets and a fork variant at the same ordinal. Save expected logical queue, retained bytes and live records from the independent reference.
2. Extract/adapt `ImportIndex` before wiring pruning. Index state distinguishes absent, unmatched tagged digest and paired digest. Empty value means paired; `[0]` means an unmatched spend in bucket 0. Never conflate them. Traverse frames newest to oldest and events backwards; exclude only the oldest frame's consumed prefix from liveness, while retaining that prefix for root verification.
3. Preserve `record_events`' per-batch pending overlay: a RocksDB batch cannot read its own writes. Reject a third digest occurrence, create/create, spend/spend and inconsistent bucket pair in the same batch and across committed batches. Histogram changes and paired markers belong to the successful batch; a rejected frame cannot leave a modified histogram or cache.
4. Implement one bounded, fallible persisted-state reconciliation routine, reused by pruning qualification and Q4b installation. Its name is an implementation proposal, not an existing API. Read frame data with an empty/new cache; use a private temporary index DB rather than retaining all digests in RAM.
5. Read the cursor for accepted point `P` and the locally stored header commitment. Require `cursor.commitment() == header.utxo_commitment`. For each retained frame backwards, recompute its complete frame root and link, including skipped events; verify the expected tail, oldest head, frame count and total event count `cursor.length + cursor.skip` with checked arithmetic.
6. Feed only active events into the temporary index and 128-bucket histogram. Iterate the actual persisted pruning UTXO records, hash each exact record using Q1's adapter, and consume its outstanding creation. Reject missing, extra, altered, duplicate or undecodable rows and any nonempty final live histogram. Unmatched historical spends and paired tombstones can remain; they are not live UTXOs. Rehashing just an unordered live set is insufficient.
7. Use Result-returning verification for imported/untrusted state. A scheduled local sanity wrapper may preserve local assertion style, but must distinguish interruption from successful verification. Donor's `assert_quhash_commitment -> bool` is not itself a production import error contract. No blanket `unwrap`, swallowed decoder error or unconditional success on exit.
8. Adapt `advance_pruning_utxoset`: preserve per-chain-block UTXO diff plus `utxoset_position` batch, halt on transitional import or exit, and retain the existing depth guard. Select the new reconciliation path from trusted local profile state. Do not copy the donor's Devnet/Simnet/Testnet14-only full-scan filter; full qualification must execute the scan for the candidate. Record scan cost separately from deciding normal runtime scheduling.
9. Adapt `prune`: obtain the safe retention-root cursor, preserve its entire head frame, and prune active mappings and all frame variants only strictly below `first_seq`. Keep the boundary's consumed prefix. If catch-up left only a header at the retention root, do not guess an ordinal or delete queue history; conservatively retain until a valid safe boundary exists.
10. Delete obsolete block cursors when their corresponding block state is pruned, while preserving retained proof/point needs. Keep archival behavior and existing retention-checkpoint ordering. Do not import donor live-migration cleanup, SMT pruning or unrelated store deletion.
11. Implement `read_quhash_export`: acquire a short pruning read guard, then validate current point, UTXO position and stable state all match `P`; read owned data; drop guards/iterators before invoking a callback. Qaspa has no SMT stable flag to satisfy. Recheck before later reads/sends. Changed point maps to `ConsensusError::UnexpectedPruningPoint`.
12. Implement `export_quhash` ranges in newest-first offsets: half-open `[start_frame,end_frame)`, `end_frame == 0` means queue end; validate bounds before data callbacks. An empty queue at `(0,0)` emits metadata only. Use the Q1 metadata encoder; resume offsets count complete verified frames, not bytes or receiver ordinals.
13. The combined stream emits each frame's link followed by all its events. If retaining `Links` and `Events`, test their exact projections; Q5 separately decides which projections it advertises. Bound owned chunks using the reviewed export constant. Never keep a DB snapshot or pruning read guard while a slow callback waits for credit.
14. Implement `export_utxo_range` over native stored-key order and half-open transaction-ID prefix bounds; paginate strictly after the prior full outpoint. Use Q2's `DbUtxoSetStore::outpoint_range`, not an in-memory sort. Drop iterator/locks before `consume`, revalidate `P` on each page and propagate callback/storage errors.
15. Preserve the actual `UtxoKey::as_ref` representation: transaction ID plus little-endian index with high zero bytes trimmed, minimum one index byte. Use all four index bytes only for the Q1 record hash. Index 256 precedes 1 in the database. Paging after index 1 must still include index 65537 sharing its key prefix. The donor seeks past the exact key by appending a zero byte. Verify the [Q5 order example](Q5-wire.md) against the actual DB iterator.

**Q4a pass/fail cases:**

| Test action | Required observation |
|---|---|
| Verify fixture before and after pruning, then close/reopen with cold caches | Same header root, logical cursor, exact live set and next template commitment; complete boundary frame remains readable. |
| Corrupt one byte in the consumed prefix, active event, link, persisted UTXO amount or script | Verification fails at the affected layer; no export success or stable replacement is published. |
| Remove a required row/frame, add an unexpected row, repeat a paired event | Verification rejects; counts alone cannot certify the state. |
| Export whole queue, every valid frame suffix, empty queue and invalid range | Metadata/bytes match independent fixture; invalid bounds fail before data; joined suffixes have no missing/repeated frame. |
| Cross a page at indices 1 and 65537, include 256 and 1, empty ranges and exact page-size sets | Every row appears once in native order; termination does not omit the final page. |
| Change `P` in a callback; block a callback while advancing pruning | Subsequent export refuses changed point; advancement is not pinned by callback-held guards or iterators. Already sent bytes do not imply a complete usable snapshot. |
| Trigger failure in frame/index/batch read or write | Caller gets local error, original committed state/caches remain coherent and no retention checkpoint falsely advances. |

Record scan wall time, maximum pruning lock duration, frame/live-record counts, queue length/skip, bytes on disk, retained inactive variants and temporary-index peak size. Do not invent performance pass thresholds. Correctness and bounded memory must pass before handing Q4b the fixture and verifier.

## Q4b task card: resumable import and installation

**Deliverable:** a locally driven importer that survives interruption/reopen and publishes only after persisted verification and confirmed index reset. Planning budget is approximately 1,150 changed lines. Q5 transport calls this API; it must not implement a second verifier.

### Open and checkpoint binding

1. Have Q5 finish existing proof/header, point history, future-time and catch-up checks before calling `open_quhash_import(P)`. Metadata or a peer never selects the network, state algorithm or expected root. Resolve the expected commitment from the locally accepted header for `P`.
2. Add one exclusive owned import lease per consensus storage instance. Keep it alive through any in-flight blocking write, even after a cancelled caller drops its outer task. Refuse a second concurrent importer and conflicting point mutation/cleanup. Keep the existing pruning-point update lock; define acquisition order once with Q2/Q3 and test cancellation without deadlock.
3. Require unstable target state before accepting writes. For proof-based import, retain local `apply_proof`'s single commit of proof-derived placeholder and stable-false metadata. For catch-up, retain `validate_and_commit_pruning_catchup`'s verified history and stable-false placeholder commit. Never copy donor placeholder `state.set` ahead of that batch. The current proof flow promotes staging after header/proof work and before UTXO import; retain that order. The replacement is explicitly unstable during import, rather than promising that the previous active state remains available. Never mutate an independent old consensus while preparing staging.
4. Define a local checkpoint format and validated binding with Q2: trusted profile/chain-genesis and record format, management consensus entry key/directory plus DB marker, accepted `P`, its commitment, and import phase. Derive values locally. A persistent process-local generation is not checkpoint authority. Reopened instances get fresh process-local generations.
5. Preserve donor position and histogram meanings (`point`, `Position`, 128 counts), adding local binding/phase only under the agreed storage contract. Decode fallibly; reject corrupt, unknown-format, foreign-instance/profile, wrong-point and wrong-root checkpoints before mutating stores. Do not silently `.filter` a wrong-point checkpoint into a fresh import. Preserve failed private data for diagnosis; fresh import uses an explicitly isolated target.
6. Coordinate real process resume with Q2. Current `Factory::new -> delete_inactive_consensus_entries -> delete_staging_entry` deletes staging even on archival startup, and `new_staging_consensus` allocates a new entry. The proposed candidate path must identify/retain a fully eligible checkpoint before cleanup, reopen that exact entry with creation disabled and genesis skipped, then keep it unstable. Existence of a checkpoint file alone is insufficient. If eligibility cannot be proved, retain the old evidence and start a fresh isolated target; report restart-from-scratch, not resume.

### Authenticate and checkpoint queue frames

7. `queue_start()` returns `Some(0)` for fresh import, persisted complete-frame count for partial queue, and `None` for completed queue. Call `begin_queue(metadata)` for any resumed queue and authenticate `open_cursor(metadata, locally_expected_commitment)` before clearing temporary state. Invalid metadata must preserve earlier retained state.
8. In fresh `start`, atomically clear only the target's obsolete cursors, frames, active mappings, pruning UTXOs, temporary import index and spend set, then persist the initial checkpoint. Never clear another active instance or pilot. Q2 must make failed writes invisible to caches; donor's batch-building cache mutations are not permission to publish early.
9. Reset the in-memory decoder on reconnect. Set remaining bytes from the persisted `Position`, with overflow checks. Decode combined frames newest first, validating links before payload allocation, complete page/frame roots, event bound, oldest head/skip and stream byte exhaustion. Derive the bound from Q1/Q3's local contract; donor's loose 1 GiB allowance is not a Qaspa resource decision.
10. Hold incomplete link/event bytes only in the decoder. At a complete-frame boundary, prepare verified frame data, active mappings, reconstructed paired-spend changes, temporary index entries, histogram and checkpoint position in one batch. After durable success publish matching caches and in-memory checkpoint. On failure discard decoder/transient checkpoint and reopen from last committed frame.
11. Apply `ImportIndex::record_events` to active events, newest to oldest and reverse within frame. Preserve paired markers across restart to reject a third occurrence. Rebase ordinals through `Position::new`; logical queue identity does not require matching sender sequence numbers.
12. Reject surplus bytes, truncated terminal state, wrong oldest prefix/root, impossible counts and any event-pair error. A peer timeout permits retry at the saved boundary; a committed-header/internally inconsistent authenticated queue is not repaired merely by changing peers. Preserve exact failure evidence and remain unstable; never auto-reset a public chain.

### Match ordered live UTXOs

13. Start UTXO import only when queue decoding is complete. Fresh run scans `0..128`; resumed run starts at its first incomplete histogram bucket and continues to 128. `begin_utxo_range` resets per-run `last_key` and retains the initial resume bucket for that handle. Never advance past an earlier nonzero bucket.
14. Compare incoming `UtxoKey::as_ref` bytes strictly across all chunks within the run. Enforce range membership before writing. Reject same-key duplicates and descending keys before mutation. Preserve Qaspa `DuplicateUtxoOutpoint` behavior where the existing duplicate contract applies; do not replace local duplicate rejection with donor overwrite semantics.
15. For each new row, hash exact outpoint/entry, require its unmatched creation tag for that bucket, and decrement that bucket once. Stage record insertion, consumed import-index deletion and histogram checkpoint together. Never decrement from caller-supplied counts or accept an outpoint only because it already exists.
16. Only the initial incomplete bucket on reopen may replay persisted rows. Permit identical outpoint plus exact entry bytes/fields, without rewriting or decrementing again. Conflicting entry, replay in another bucket, repeated key in the same run, and lookups failing with storage error all fail. This narrow resume exception must not weaken the MuHash duplicate preflight.
17. At a bucket transition require every preceding bucket's outstanding counts to be zero. At `end_utxo_range`, require the whole requested range empty, then close it. `begin_utxo_range == None` and empty counts do not by themselves certify persisted data; installation still runs full reconciliation.

### Verify, install, reset and publish

18. Before `finish`, require complete queue position, no open range, zero outstanding live counts, accepted point/header unchanged and valid lease. Read back the actually persisted retained frames and UTXOs through Q4a's independent bounded reconciliation, with fresh/empty caches. Include the destination virtual copy in verification or copy/readback validation so a dropped copy batch cannot escape detection. Test corruption after stream authentication and before finish.
19. Stage the verified point cursor and matching spend/active state, then install the pruning UTXO set into virtual in bounded batches. Adapt Q3's queue-aware virtual installation without deleting local full pruning-point transaction validation. Preserve `NewPruningPointTxErrors`, contextual rule errors and all local result propagation.
20. Use local `DbVirtualStateStore::commit_batch` so the last-known-good view follows durable commit. Publish `utxoset_position = P` only after required persisted/virtual verification and commits succeed, as the local import already does. Keep stable false through every partial copy/install phase. Durable installation can require multiple batches; the persistent phase/checkpoint makes incomplete work explicitly retryable rather than pretending one transaction spans consensus and index DBs.
21. Reset dependent indexes synchronously against the installed generation before publishing stability. Donor `finish(..., &dyn Fn())` and local `ConsensusResetHandler::handle_consensus_reset` return no result; current UTXO handler calls `resync().unwrap()`. Use the proposed result-bearing signatures below and propagate failure into the importer. Review all affected callers. Callback return alone or catching a panic is not reset evidence.
22. `UtxoIndex::resync` must remain unbound until all rows, supply and tips are committed and the generation still matches the manager's current instance. Preserve `UtxoIndex::update`'s stale-generation rejection before mutation, and processor handling of queued obsolete notifications. Reopening an index whose tips happen to equal `[P]` cannot prove reset; placeholder and installed state can share those tips.
23. A full persisted checkpoint must survive until both virtual installation and every required reset complete. If phase says installed-but-not-published, rerun idempotent verification/install/reset after reopen. Do not serve partial wallet balances, templates, success notifications or claim ordinary readiness during this retry state. Coordinate active versus staging visibility with Q5 and the existing readiness gates.
24. In the final consensus durable batch delete the temporary import checkpoint/index and set stable true together, only after reset confirmation for the current generation. Publish corresponding caches after write success. If that batch fails, retain/recover the complete checkpoint and stay unready. If it succeeds, a fresh reopen must find complete committed state and rebuild/bind process-local index generation normally.
25. Ensure Q5 does not also raise stability or run an unconfirmed reset after the importer has claimed finish. In the existing proof flow, `StagingConsensus::commit` runs before `sync_new_utxo_set` and invokes reset on the placeholder; that early reset cannot certify the later installed UTXOs. Final `finish` must reset the installed active instance again. Do not call a manager-current reset while importing an unpromoted staging instance. A promotion/reset failure leaves the replacement unready and cannot be converted into success. No protocol or database numeric ID is selected by these steps.

### Proposed result-bearing interface and exact caller updates

These are implementation choices for this task, not existing source signatures. Introduce them as one compiling edit group; do not leave a second unchecked reset entry point in the candidate finish path.

```rust
// consensus/core/src/api/mod.rs, on QuHashImport
fn finish(self: Box<Self>, reset_indexes: &dyn Fn() -> PruningImportResult<()>) -> PruningImportResult<()>;

// components/consensusmanager/src/lib.rs
// Use this local alias for handler, invocation and staging-commit results.
pub type ConsensusResetResult = Result<(), String>;
// ConsensusResetHandler::handle_consensus_reset(&self) -> ConsensusResetResult
// ConsensusManager::invoke_consensus_reset_handlers(&self) -> ConsensusResetResult
// StagingConsensus::commit(self) -> ConsensusResetResult
```

Make both virtual UTXO page reads in `indexes/utxoindex/src/index.rs::resync` fallible. On the inspected base `consensus/src/consensus/mod.rs::get_virtual_utxos` unwraps each iterator item before the handler can see an error. Carry a fallible read through `consensus/core/src/api/mod.rs` and its implementation. Collect a page as a result, preserve the original store error or its typed equivalent and propagate it through `indexes/utxoindex/src/core/errors.rs`. Check the initial page and the skip-first continuation. Update affected callers together. Never turn a failed row into a shorter page or successful EOF.

Change the single production handler `UtxoIndexConsensusResetHandler` to return `resync` failure rather than unwrap; an expired weak index reference remains the existing no-index success case. Manager invocation propagates the first handler error. At the Q4 finish adapter capture expected current generation, compare manager current generation before and after reset, and map reset/generation failure to `UtxoSetImportError` with reset-stage context. `StagingConsensus::commit` must propagate reset failure and skip success cleanup/publication when it fails, leaving the active placeholder unstable and recoverable.

Update both `protocol/flows/src/ibd/flow.rs` sites: handle `spawn_blocking` join failure separately from the returned reset/commit failure; do not treat successful thread join as successful reset. The candidate finish path replaces the old clear/download/reset/set-stable sequence; the legacy path retains its behavior with proper error propagation. Update `indexes/processor/src/processor.rs`'s existing test invocation to assert successful reset. Compile the manager, index and flows packages together after this shared signature edit. No new crate or numeric error code is needed.

### Required error disposition

| Condition | Local behavior to preserve/adapt |
|---|---|
| Export point/position changed or became unstable | Existing `ConsensusError::UnexpectedPruningPoint`; Q5 maps to its changed-point response. |
| Header, iterator, decode, lookup, batch, virtual-copy or reset storage failure | Preserve `PruningImportError::UtxoSetImportError`/existing local error propagation with stage context; never panic or downgrade it to peer timeout. |
| Legacy incoming root differs / legacy materialized store differs | Keep `ImportedMultisetHashMismatch` / `PersistedMultisetHashMismatch` and existing tests unchanged. QuHash verification cannot be implemented by fabricating a MuHash. |
| Duplicate local outpoint outside allowed resume exception | Existing `DuplicateUtxoOutpoint`; no mutation or count change. |
| QuHash malformed queue, wrong point/binding or inconsistent stored view | Adapt reviewed domain errors such as donor `InvalidQuHash` and point mismatch in local enum, preserving distinctions above. Names are proposals where absent locally; no numeric protocol allocation. |
| Cancellation/exit before completion | Explicit interruption/retry; stable remains false and only durable checkpoint progress is reusable. |

### State transition table

The phase names below describe required behavior; they do not allocate persistent enum discriminants. Agree the representation with Q2 before implementation.

| State | Durable facts | Allowed next action | Forbidden publication |
|---|---|---|---|
| Previous consistent instance | Previous state/index committed | Validate proof/catch-up and isolate replacement | No replacement success yet. |
| Prepared, unstable | Accepted `P`, placeholder, generation fence, identity binding | Authenticate metadata; fresh start or validated resume | No candidate template/balance/ready signal. |
| Queue partial | Whole verified frames + position/index/histogram in same successful batches | Fetch suffix at `queue_start`; discard partial decoder | No claim from received but uncommitted bytes. |
| Queue complete, UTXOs partial | Complete cursor proof + partial rows/counts | Rescan initial incomplete bucket with exact replay exception | No complete-state claim from zero later buckets. |
| Snapshot complete, unstable | All required rows received; retained checkpoint | Readback reconciliation, then virtual install | No stability solely from authenticated incoming stream. |
| Installed, reset pending | Verified virtual state/cursor; complete checkpoint retained | Confirm/repeat index reset for current generation | Matching `[P]` tips alone cannot publish. |
| Reset complete, final batch pending | Verified current index, durable consensus state; checkpoint retained | Atomic checkpoint/index cleanup + stable true | No success before final durable batch. |
| Stable installed | Final batch committed, no import checkpoint; exact state/index | Normal resolve, next template, extension and mature spend | No late old-generation delta may alter state. |

### Crash/reopen drills and independent assertions

Use a parent-process harness and disposable database paths, persist the failing directory before diagnosis, and actually reopen in a new process. Failpoints below are test-only proposals at the named boundaries; avoid production-only hooks when the existing harness can stop there. Compare each run with uninterrupted import of the same point, including a retry through another local provider of the identical fixture.

| Stop/fault location | Required observation after fresh reopen |
|---|---|
| Before valid metadata, then after initial checkpoint batch | Invalid metadata never clears previous state; fresh checkpoint target remains unstable and isolated. |
| Halfway through a link/event payload | No partial frame persisted; queue start equals preceding complete-frame count and exact suffix replays. |
| After complete-frame batch; before next frame completes | Frame/index/spend/count/position agree on disk; resume starts after that frame, not after bytes received. |
| After a UTXO batch halfway through a bucket | First incomplete bucket replays identical rows once; remaining counts reach zero without rewriting or double decrement. |
| Before/after virtual copy or point/cursor install | Old consistent active instance or retryable unstable target; no false position/last-known-good publication. Complete checkpoint permits reconstruction. |
| After virtual install, before reset; index already has tips `[P]` | Startup forces verified reset; old index rows/supply cannot be accepted from equal tips. |
| Virtual UTXO read error on the initial page and again in a separate run after a full first page | Reset returns a stage-specific error, no worker panic. No complete tips, supply or ready generation published. Rebuild the partial index from the retained checkpoint on retry and compare the full result. |
| During reset, including injected index write failure | Index stays unbound/unready; checkpoint survives; retry completes and stale queued deltas are rejected. |
| After successful reset, before final batch; final batch write fails | Stable false, complete checkpoint retained/recoverable; repeat reset is safe. |
| Immediately after final successful batch | Stable complete state, no checkpoint/import index; fresh generation/index binding, same live state and next commitment. |
| Matching staging retained across process exit; foreign/ambiguous checkpoint | Matching supported path resumes durable progress. Foreign/ambiguous path refuses reuse, preserves evidence and truthfully starts isolated fresh work. |

For every row compare persisted live records, logical cursor/root/skip, retained frame roots, active mappings, spend markers, UTXO position, stable flag, virtual parents/next commitment, index outpoints/balances/supply/tips and generation binding. Observe readiness/template/balance requests during the pause and verify no partial replacement is exposed. Complete final extension and a mature imported reward spend; process termination alone does not demonstrate power-loss durability. Any power-loss claim needs a separate storage/WAL/fault model and evidence.

### Focused checks and handoff

Commands below are **planned**, not executed receipts. Run from the actual integrated candidate checkout. Package names were checked in local manifests; QuHash test modules are introduced by these cards. First list selections and require nonzero counts; an empty filter is failure, not green evidence.

```sh
cargo test --locked -p kaspa-consensus --lib quhash_export -- --list
cargo test --locked -p kaspa-consensus --lib quhash_import -- --list
cargo test --locked -p kaspa-consensus --lib quhash_export
cargo test --locked -p kaspa-consensus --lib quhash_import
cargo test --release --locked -p kaspa-consensus --lib pruning_point_utxo_import_tests
cargo test --release --locked -p kaspa-consensus --lib pruning_utxo_multiset_tests
cargo test --release --locked -p kaspa-index-processor --lib processor::tests::queued_utxo_deltas_do_not_cross_reset_or_consensus_instances -- --exact
cargo test --release --locked -p kaspa-utxoindex --lib index::tests::reused_synced_index_binds_the_current_instance_generation -- --exact
```

Add meaningful Q4 tests to the new modules and list/run their actual names for persisted corruption, prune retention, lease cancellation, checkpoint identity, crash/reopen and reset failure; do not present suggested names as already existing tests. Execute storage failure tests with a failing/read-only store and assert the intended error, unchanged disk/caches and closed publication. Do not count an unrelated compile failure or any nonzero exit as an expected refusal.

Q4 completion receipt contains destination/dependency SHAs, fixture/manifest hashes, test names and nonzero counts, actual test exit statuses, crash boundary and reopened directory identity, first incomplete frame/bucket before/after, state/index comparisons and raw log hashes. Explain tests using reduced pruning depth. Q5 receives the exact API/error/range semantics, lease ownership and reset/publication owner; Q6 receives the crash matrix and full-depth assertions. Final public qualification must still run real full-depth proof sync and catch-up, reopen, next commitment and mature reward spend against the combined 87/QuHash candidate.

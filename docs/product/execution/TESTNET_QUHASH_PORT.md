# QuHash from genesis | engineering transfer guide

**Detailed steps** · [Source intake](testnet-87/README.md#source-intake) · [Q1 primitives](testnet-87/Q1-primitives.md) · [Q2 storage](testnet-87/Q2-storage.md) · [Q3 virtual state](testnet-87/Q3-virtual.md) · [Q4 recovery](testnet-87/Q4-recovery.md) · [Q5 transport](testnet-87/Q5-wire.md) · [Q6 qualification](testnet-87/Q6-qualification.md)

26 December 2026 · [Public Testnet integration plan](TESTNET_87_QUHASH.md) · [Payment path](TESTNET_87_PAYMENT.md) · [Consumers](TESTNET_87_CONSUMERS.md)

**Decision boundary.** One commitment per chain. Start a fresh Qaspa instance with QuHash, including its empty genesis. Keep old MuHash data, binaries and fixtures isolated. No live transition, dual root, runtime selector, silent fallback or Mainnet selection. The sections below specify proposed implementation and acceptance work. The source measurements are the only completed port work.

## 1. Source and scope

Use the Rusty Kaspa release `v2.3.0-tn14.1` at `e14645cb9ff99d0d01ad10f3ac5833a7791ee2ff` as read-only comparison material. Extract the following contiguous series, in order, with the **last tree** as the byte reference. Qaspa baseline `4f119ef7656389c36c768b7f0d12c69f07b0d431`. Paths in the transfer inventory refer to that donor tree unless explicitly labelled Qaspa. Keep source notices, the existing ISC text in `NOTICE` and any component notices. Record the actual destination SHA and any semantic differences when each portion lands.

| Revision | Purpose | Keep / adapt |
|---|---|---|
| `045eb46a470612b87fe80cb1b0cbbd5b54763614` | Parent, excluded | Diff boundary only. Its TN14 profile, activation configuration and signing opcodes are outside the port. |
| `ecc77c8bc26ea8a534b0e5a40cd3a00491a815af` | Ordered updates and validation | Queue, digest, cursors, DAG replay, branch changes. Adapt the local acceptance path. |
| `b8461100074791888915b556c1a55b903bf9d8c7` | Restart and storage | Frame and cursor stores, active index, spend set, cache and tests. Keep Qaspa's publication rules. |
| `09e0976bbfdb500f3d00b3a5b417b5f126728209` | Event format | Include the outpoint bucket in **both** event kinds. Discard intermediate unbucketed test histories. |
| `08c686251478ae7523ed8b6d5c994fa3eecf3c54` | Snapshot import/export | Final wire format, checkpoint, range validation, recovery and tests. Adapt to Qaspa peer negotiation. |

Do not merge the release branch wholesale. The later field operations, seed, mining changes, TN14 addresses and release metadata are irrelevant. Comparing the four-change tip with the release across these 90 paths shows only `Cargo.toml`, `Cargo.lock` and `consensus/core/src/config/params.rs` changed further. Read the parent for dependencies, including profile selection. Do not port covenants, SMT, sequencing rules or the whole v10/v11 protocol stack merely to satisfy imports.

**Evidence.** Release CI run `51789082397`, Test Suite job `160105967165` at the release SHA above, includes passes for `daemon_quhash_pruning_catchup` and `daemon_quhash_pruning_proof_sync`, plus persistence and queue tests. The authors separately reported 5,000 local simulation blocks and 22 pruning-point advances. These are useful test cases. They establish neither sustained public operation nor successful Qaspa execution. The donor still marks choices concerning hash personalization, full queue scan cost, pruning lock time and live migration as open. Recheck fixes after this pin before freezing the candidate. Never pull a moving branch into a release build.

[Recheck after the pin](testnet-87/ENGINEERING.md#donor-check-after-the-pin). The observed later Testnet branch changes affected the guide and seeding configuration. Use the four-change tip for the port. Compare the target-specific [compiler](testnet-87/ENGINEERING.md#compiler-and-storage) and [frame/transport](testnet-87/ENGINEERING.md#frame-memory-and-transport) constraints before treating any clean patch as ready.

### Why change the state commitment?

MuHash has a small commutative accumulator. A node can reconstruct it from the unordered live set. QuHash uses hash functions and an authenticated ordered queue, removing the large-field group assumption from this component. The same 32-byte header slot suffices. At most six inherited events are inspected per net spend in the pinned queue algorithm. That bound covers logical inspections, not disk reads, wall time, or a whole block. See the [construction](https://arxiv.org/abs/2612.16808) and [Qaspa state review](../research/MILLENNIUM_QUHASH_ASSURANCE_2026-12-14.md). The pinned code controls implementation details.

An unordered dump of live UTXOs alone cannot reconstruct the ordered cursor. Balances may agree while the next block differs. A node must persist, prune, transfer and verify supporting queue data. Count space for fork history, partially consumed frames, indexes, caches and import staging separately. Do not promise lower CPU, better TPS, a fixed disk multiplier, a proven MuHash compromise, or whole-chain quantum security.

## 2. Q1 | primitives and record format

1. Start with `crypto/quhash/src/{lib.rs,queue.rs,wire.rs,wire/decoder.rs}` and their tests. Retain the reviewed source tree as a comparison oracle. Wire the workspace and `crypto/hashes/src/hashers.rs` for `QuHashRoot`. Review each dependency against Qaspa's lockfile. The donor declares Rust 1.95, Qaspa 1.88. Check `strict_add/sub`, `zerocopy` derives, `hashbrown`, `serde_with`, the `std` feature on hashes, parallel features and Cargo include lists. Keep checked arithmetic and byte equivalence if adapting to the supported compiler. Resolve any compiler-floor change explicitly. Regenerate the local lock rather than transplanting the donor lock.
2. Preserve the donor's 48-byte internal hashes and BLAKE2b personalization for `QuHashRecord`, `QuHashPage`, `QuHashNode`, `QuHashLinkFrame` and `QuHashInit`. The outer `QuHashRoot` follows the donor hasher macro. Test exact outputs, including empty `Cursor::initial().commitment() == EMPTY_QUHASH`. Personalization, keyed hashing and output length are distinct parameters. A drained queue may retain a different chain endpoint from genesis.
3. Adapt `consensus/core/src/hashing/utxo.rs`, `quhash.rs` and `utxo/accumulator.rs`. Compare Qaspa `tx.rs::UtxoEntry` and `muhash.rs`. Qaspa has no `covenant_id`. Proposed mapping for review is the donor's **absent** case, including its trailing zero tag for QuHash only. Do not invent a spendable covenant, change the legacy encoding, or silently drop a byte. Freeze the mapping under D02/D19 before deriving public vectors.
4. Pin the record order using the donor writers. Transaction ID, output index (u32), accepting DAA (u64), amount (u64), coinbase flag, script version (u16), length-prefixed script bytes, then the reviewed absent-field encoding. Check little-endian widths and the actual `write_var_bytes` length encoding independently. Compare the donor's `None` vector and new ordinary Qaspa compact payment and reward examples. Reuse the creation record for spending, including its original DAA. Reacceptance on another branch can change that score.
5. Preserve the 49-byte event (one tag and a 48-byte digest). The high seven bits come from the **creating** transaction ID's first byte, the low bit selects the kind. Retain the tag on rotation. Reuse 64-event pages, frame links and cursor commitment over head, tail, length, frame count and skip. `next_seq` is local numbering. Verify equal commitment after import with different local numbering.
6. Copy primitive tests and validate with a second, simple ordered replay independent of the optimized queue and DB. Compare empty, issue-only, spent, residual prefix, complete drain, reinsertion on competing histories, 63/64/65 events, every bucket boundary and single/multiple workers. Keep bytes, inputs and expected outputs alongside the reference generator. Fail the comparison on the first unequal intermediate digest.

**Exit.** Both the release reference and the Qaspa port agree on common inputs. Differences require an explicit field-by-field disposition. Old MuHash fixtures stay byte-identical. No new daemon profile can serve traffic yet.

## 3. Q2 | storage and restart

| Responsibility | Donor starting point | Qaspa requirement |
|---|---|---|
| Immutable history | `consensus/quhash-store/src/{block_queue,frame_data,codec}.rs` | Validated block to cursor, frame keyed by ordinal and tail. Same ordinal can refer to different forks. Never overwrite a sibling by ordinal alone. |
| Active branch | `active_frame.rs`, `spend_set.rs`, `view.rs` in that crate | Resolve active ordinal to tail, keep active spent digests in their own family. Reuse staged `QueueDiff` and `QueueView` with no visible writes during a preview. |
| Physical storage | `database/src/{codec,access,cache,item,registry}.rs`, `db/conn_builder.rs` | Validate prefix uniqueness locally. Preserve existing codecs, cache invalidation, batch errors and read-only behavior. Bring over just the required codec/column-family support. |
| Open paths | `consensus/src/consensus/{factory,storage,test_consensus}.rs` and `kaspad/src/daemon.rs` | Check active, staging, restart and simulated stores. Separate initial creation from reopen. Missing required family or mismatched marker on reopen must fail without recreating data. |
| Publication | `consensus/src/model/stores/{quhash,virtual_state,utxo_set}.rs` and `pruning_meta.rs` | Keep Qaspa's `DbVirtualStateStore::commit_batch`, last-known-good view, process-local generation and unstable import gate. Readers see one committed revision. |

Qaspa's factory declares schema **6** here. The donor's upgrade targets **8** and carries its own legacy layout. Do not claim these version numbers describe the same database. For a new network prefer an empty, profile-bound store. Freeze the candidate schema, marker and reader policy after inspecting current master. Do not upgrade or reset a pilot database. Avoid porting the donor's sequencer conversion. Verify that old builds refuse the candidate directory, and the opposite, before any file changes including reset paths.

Implement the cursor-backed state in a separate representation or explicitly tagged branch as appropriate to the current store. Preserve the existing legacy serialization in place. Test valid reopen, wrong profile, incomplete creation, missing spend family, a retained partial frame after cache eviction, sibling frames, read-only batch failure and retry after process exit. Reopen in a second process and compare the first subsequent template. Verify that cached state and disk agree on failure. Never infer successful recovery from an in-memory comparison alone.

## 4. Q3 | acceptance, virtual state and reorganization

**Source junction.** In `consensus/src/pipeline/virtual_processor/utxo_validation.rs` the current `calculate_utxo_state`, `validate_transactions_with_muhash_in_parallel` and `verify_expected_utxo_state` combine and finalize a MuHash. Follow the donor's accumulator boundary while preserving Qaspa transaction validation, ordering, coinbase, accepted IDs, proof and mass rules. In `processor.rs` examine `resolve_virtual`, `calculate_utxo_state_relatively`, `commit_utxo_state`, `calculate_and_commit_virtual_state`, `commit_virtual_state`, `build_block_template`, `process_genesis` and the import functions together.

1. Produce events for accepted transactions in consensus order. Inputs precede outputs inside each transaction. Include accepted coinbase data in its actual position. No events for rejected transactions. Parallel workers merge consecutive ranges in stable order, independent of completion order.
2. Use `HashedEvent` plus the **final** mergeset `UtxoDiff` to obtain `net_events`. Exclude outputs both created and consumed in that mergeset. Preserve the order of surviving events. Do not build the sequence by iterating a hash map. Compare against the existing UTXO result and test removed/reaccepted transactions.
3. Start at the correct selected-parent cursor. Mark net spends before rotation, apply `Queue::apply` and retain at most one new frame per update. Persist validated block history. Keep overlays used to compute virtual templates transient. Validate the expected root against the header on every normal path. Wrong root is a validation error even if the transactions balance.
4. Adapt `QueueDiff::{detach,attach,attach_cached,write_batch}` and `QueueView::prefetch`. Walk the old suffix back to the split, then apply the winning suffix. Keep the active-frame and spend indexes consistent with the chosen sink. Changing the virtual mergeset can change the next commitment even with an unchanged sink.
5. Commit the winning active indexes and matching UTXO/virtual state in the same durable transition. Publish caches, generation-bound updates and notifications only after success. Discard unsuccessful previews and overlays. Persist independent immutable blocks through the appropriate earlier block batch. Do not publish a provisional sink.
6. Keep the existing unstable-state gate in `worker` and `resolve_virtual`. Ensure genesis initializes the new representation, reject unexpected seeded overrides outside explicit test fixtures, and exercise equivalent checks in `test_block_builder.rs`. Avoid transplanting the donor's unrelated sequencing/SMT code.

**Exit.** With one and eight workers replay a fixed DAG using a separate FIFO reference. Include sibling tips, changing merge order, disqualified spends, a partial-head reorg, equal sink with a growing mergeset, A→B→A, restart on B and rollback. Compare accepted IDs, UTXO records, cursor commitment, active mapping, spend markers and the next header commitment at each checkpoint. A fresh sync can renumber frames. Compare logical order in that case.

## 5. Q4 | pruning, import and recovery

Keep the donor API split between `consensus/core/src/api/mod.rs`, `consensus/src/consensus/{quhash_import,quhash_export}.rs` and the virtual/pruning processors. In Qaspa also review `consensus/src/consensus/mod.rs`, `processes/pruning_proof/apply.rs` under `consensus/src`, `consensus/src/model/stores/pruning_meta.rs` and the index reset/reopen consumers. These are two distinct trust boundaries. Consensus validates state against a locally accepted pruning header. Networking delivers bytes and deals with interruption.

1. **Retention.** Adapt `advance_pruning_utxoset`, `assert_quhash_commitment` and `prune`. Retain the complete boundary frame, including the consumed prefix needed to check its root. Reclaim obsolete fork variants only below the safe retention boundary. Exercise a reader during advancement. Measure lock hold time, frame count, bytes and retained inactive variants. Run full checks in qualification even if release scheduling of expensive scans is still open.
2. **Open.** Finish existing header, proof, time and chain verification first. Bind temporary state to the exact network, storage instance, pruning point and commitment. Mark the target unstable. Refuse to resume from a checkpoint of a different point. Preserve successful independent state until the existing installation path can commit the replacement.
3. **Export.** Reuse `read_quhash_export`, `export_quhash` and `export_utxo_range`. Take short guarded reads and recheck the point. On a point change, stop with the appropriate changed-point response. Do not pin a DB snapshot for the lifetime of a slow connection.
4. **Queue stream.** `open_cursor` checks the received metadata against the accepted commitment. Read frames newest first. `FrameDecoder` checks links, event bounds, complete page contents and the skipped prefix. Feed active events in reverse to `ImportIndex::record_events`. Reconstruct spend information and expected live digests with 128 bucket counts. Store verified complete frames and checkpoint progress together. Drop partial decoder state on reconnect.
5. **UTXO stream.** `begin_utxo_range` starts from the first incomplete bucket. Preserve strictly increasing byte keys within each run, including across chunk boundaries. Compare actual `UtxoKey::as_ref()` bytes. The suffix trims high zero bytes from the little-endian index and retains at least one byte. The record hash still uses all four bytes. See the [cross-chunk fixture](testnet-87/Q5-wire.md). Require exact digest matches and bucket completeness before crossing a boundary. Permit only an identical replay of persisted records in the initial resumed bucket. Keep Qaspa's duplicate detection. Write the accepted rows, index removals and histogram checkpoint atomically.
6. **Persisted state verification.** Port the invariant of Qaspa's `import_pruning_point_utxo_set` to the new representation. An authenticated incoming stream alone does not prove the stored view. Reopen/read back the actually persisted records and verify the full retained queue and live digest reconciliation against the header, including missing, repeated or unexpected records. Reuse the pruning sanity logic and temporary index with bounded batches. Rehashing an unordered UTXO list alone cannot establish correct queue order.
7. **Install.** Require a complete cursor, no open range, no unmatched live records and empty outstanding counts. Stage the cursor and matching state, rebuild/reset dependent indexes, then publish stability while deleting the temporary checkpoint and import index. Map fallible storage and reset results into the local error flow. A callback returning without confirmed reset cannot certify installation. Preserve Qaspa's generation checks for queued changes and reopened indexes. Do not publish a partial wallet balance, template or success notification.
8. **Recovery.** Stop the process after a full frame, halfway through a bucket, after state install, before and after index reset and around the final durable batch. Restart against the same point, including from a different peer. The accepted outcome is the previous consistent state, an explicitly retryable unstable state, or the fully installed generation. Compare with uninterrupted import and then spend a mature imported reward. A process exit alone is not evidence of power-loss durability.

## 6. Q5 | network protocol adaptation

This is the largest compatibility gap. At the measured Qaspa head `protocol/flows/src/flow_context.rs` advertises **9**, registering `v8` for 8 and 9 and `v7` for 7. A higher version can select the current registration. The donor's `v12/mod.rs` delegates to `v10::register_flows` and relies on v11 chunk support. Neither registration module exists here. A higher number alone cannot indicate the required semantics.

| Donor path under `protocol/` | Local integration |
|---|---|
| `p2p/proto/{messages,p2p}.proto` | Audit local reservations and generated types. Donor oneof 68–74 covers frame ranges, links, events, metadata, chunks, credit and UTXO range. Freeze the supported subset and local allocation before implementation. Retain the existing peer identity check. |
| `p2p/src/{common,convert/messages,core/payload_type,core/connection_handler}.rs` | Map each supported request and response to the local transport. Compare max sizes, route lifetime, backpressure, receive limits and shutdown. Keep current error and cancellation behavior. Test a full encode/decode round trip. |
| `flows/src/v10/mod.rs`, `v11/mod.rs`, `v12/mod.rs` | Feed one reviewed registration from local `flows/src/{lib,flow_context}.rs`. Preserve v7/v8 for legacy use. Explicitly reject missing synchronization support on the new chain before IBD. A foreign network remains foreign even if its messages decode. |
| `flows/src/v12/request_pruning_point_quhash.rs`, `v10/request_pruning_point_utxo_set.rs` | Adapt the responder beside local `flows/src/v7/request_pruning_point_utxo_set.rs` and current routing. Validate point, request bounds and cancellation. Do not enable the MuHash-only export as a fallback for the QuHash chain. |
| `flows/src/ibd/{mod,quhash,flow}.rs` | Integrate `sync_pruning_point_quhash` at local `sync_new_utxo_set`. Cover both `pruning_point_catchup` and `ibd_with_headers_proof`. Inspect `streams.rs`, `components/consensusmanager/src/session.rs` and `ConsensusProxy` for session lifetime and blocking work. Keep existing proof validation and timestamp checks. |

The donor receiver uses combined frames, then UTXO ranges. Start with this path and document whether split link/event requests are supported before advertising compatibility. The pinned donor uses 120-byte metadata, 104-byte links, 49-byte events, 1 MiB export chunks, a window of 10 and a 1,000-record UTXO chunk limit. These are comparison inputs. Check the byte budget of each message with actual Qaspa framing. Derive the event bound from local accepted mergeset sizes, net spends and rotations. Do not borrow a foreign maximum block mass. Bound partial frame memory separately from a chunk. Verify exact-boundary terminal messages, empty ranges, credit exhaustion, timeout, interruption, duplicate replay on resume, point change and removal of per-session resources.

Qaspa has a fixed ordinary header version **1**. The donor distinguishes **2** and **3**. Check `consensus/core/src/{constants,config/params,errors/block}.rs`, `consensus/src/pipeline/header_processor/pre_ghostdag_validation.rs`, template building, pruning headers and test helpers together. Use the reviewed compiled profile and its expected header version consistently. Never accept a peer's version as permission to switch the local accumulator. No number is allocated by this document.

## 7. Q6 | tests and measured comparison

- Port the donor tests in `testing/integration/src/daemon_integration_tests.rs`, plus fast simulator cases in `simpa/src`. Test fresh proof sync and in-place catch-up, force a change of selected tip, compare UTXOs, index, cursor and next commitment again. Track progress through more than one pruning point. The donor's 5,000-block simulation is a sanity comparison, not the Qaspa full-depth run.
- Reuse the local `testing/integration/src/pq_recovery_tests.rs` and `pq_payment_tests.rs` for the final network exercise in the parent plan. A short pruning interval or simulated PoW cannot substitute for the public candidate. Record which checks used shortened rules.
- Benchmark with a fixed logical UTXO trace against MuHash on isolated data. Then run the real 87/QuHash path. Keep the first experiment's transactions, hardware and storage configuration matched so the effects of signature size and state representation can be separated. Report initial and final UTXO count, churn, queue length and skip, bytes per live record, peak temporary storage, write amplification, cache hit rate, CPU, RSS, p50/p95/p99 update and template time, longest pruning stall, sync bytes, catch-up time, restart and replay work. Separate cold from warm runs.
- Reject any root, payment or index disagreement. If the host target cannot keep up, identify the expensive stage from its measurements and repeat the affected experiment after changes. Do not silently reduce load, skip durable writes or downgrade to MuHash.

Focused command examples after introducing the indicated crates and tests. Confirm package names and nonzero selected tests from the candidate. These commands are **planned**, not receipts.

```sh
cargo test --locked -p kaspa-quhash -p kaspa-quhash-store
cargo test --locked -p kaspa-consensus-core --lib quhash
cargo test --locked -p kaspa-consensus --lib quhash
cargo test --locked -p kaspa-database --lib
cargo test --locked -p kaspa-p2p-lib -p kaspa-p2p-flows --lib
cargo test --release --locked -p kaspa-testing-integration --lib daemon_quhash -- --test-threads=1
cargo test --release --locked -p kaspa-consensus --lib pruning_point_utxo_import_tests
cargo test --release --locked -p kaspa-consensus --lib pruning_utxo_multiset_tests
cargo test --release --locked -p kaspa-index-processor --lib processor::tests::queued_utxo_deltas_do_not_cross_reset_or_consensus_instances -- --exact
cargo test --release --locked -p kaspa-utxoindex --lib index::tests::reused_synced_index_binds_the_current_instance_generation -- --exact
```

## 8. Reproducible donor inventory

Measured cumulative diff, **90 files, +8,207 / −539 = 8,746 changed lines**, including 33 lockfile lines. Implementation planning uses 8,713 excluding lock. Intermediate churn across the four individual commits is counted once at the endpoints. Rows identify the dominant destination for estimating, even when a file contributes to more than one step.

| Class | Files | Changed | Meaning |
|---|---:|---:|---|
| New | 33 | 5,080 | New file in donor diff, path absent in Qaspa. Review imports, coupling and tests before reuse. |
| Clean | 9 | 128 | Existing path, patch text applied in a per-file dry run. Compilation and semantics unverified. |
| Adapt | 45 | 3,420 | Existing file with at least one failing hunk, including the lockfile. |
| Absent | 3 | 118 | Donor modifies v10/v11 files that Qaspa lacks. Map behavior to local registrations. |

Reproduce with a read-only donor checkout in `DONOR` and a disposable clean Qaspa checkout in `TARGET` at the listed commits. The loop performs no writes to either tree. A new path is not evidence that the file can be copied without edits.

```sh
base=045eb46a470612b87fe80cb1b0cbbd5b54763614
tip=08c686251478ae7523ed8b6d5c994fa3eecf3c54
git -C "$DONOR" diff --shortstat "$base" "$tip"
git -C "$DONOR" diff --numstat "$base" "$tip"
git -C "$DONOR" diff --name-status "$base" "$tip" |
while read -r status path; do
    if [ "$status" = A ] && [ ! -e "$TARGET/$path" ]; then result=New
    elif [ ! -e "$TARGET/$path" ]; then result=Absent
    elif git -C "$DONOR" diff "$base" "$tip" -- "$path" |
        git -C "$TARGET" apply --check - 2>/dev/null; then result=Clean
    else result=Adapt
    fi
    printf '%s\t%s\n' "$result" "$path"
done
```

| Area | Source path | Added | Removed | Class |
|---|---|---:|---:|---|
| Lock | `Cargo.lock` | 33 | 0 | Adapt |
| Q1 | `Cargo.toml` | 4 | 0 | Adapt |
| Q1 | `consensus/Cargo.toml` | 2 | 0 | Adapt |
| Q1 | `consensus/benches/parallel_muhash.rs` | 1 | 1 | Clean |
| Q1 | `consensus/core/Cargo.toml` | 2 | 0 | Adapt |
| Q1 | `consensus/core/src/api/mod.rs` | 62 | 0 | Adapt |
| Q1 | `consensus/core/src/config/genesis.rs` | 6 | 3 | Adapt |
| Q1 | `consensus/core/src/config/params.rs` | 32 | 4 | Adapt |
| Q1 | `consensus/core/src/constants.rs` | 6 | 2 | Adapt |
| Q1 | `consensus/core/src/errors/consensus.rs` | 3 | 0 | Clean |
| Q1 | `consensus/core/src/errors/pruning.rs` | 3 | 0 | Clean |
| Q1 | `consensus/core/src/hashing/mod.rs` | 1 | 0 | Adapt |
| Q1 | `consensus/core/src/hashing/utxo.rs` | 78 | 0 | New |
| Q1 | `consensus/core/src/lib.rs` | 1 | 0 | Adapt |
| Q1 | `consensus/core/src/muhash.rs` | 14 | 54 | Adapt |
| Q1 | `consensus/core/src/quhash.rs` | 185 | 0 | New |
| Q1 | `consensus/core/src/utxo/accumulator.rs` | 50 | 0 | New |
| Q1 | `consensus/core/src/utxo/mod.rs` | 2 | 0 | Adapt |
| Q1 | `crypto/hashes/src/hashers.rs` | 1 | 0 | Adapt |
| Q1 | `crypto/quhash/Cargo.toml` | 31 | 0 | New |
| Q1 | `crypto/quhash/src/lib.rs` | 377 | 0 | New |
| Q1 | `crypto/quhash/src/queue.rs` | 145 | 0 | New |
| Q1 | `crypto/quhash/src/queue/tests.rs` | 167 | 0 | New |
| Q1 | `crypto/quhash/src/tests.rs` | 188 | 0 | New |
| Q1 | `crypto/quhash/src/wire.rs` | 111 | 0 | New |
| Q1 | `crypto/quhash/src/wire/decoder.rs` | 179 | 0 | New |
| Q2 | `consensus/quhash-store/Cargo.toml` | 35 | 0 | New |
| Q2 | `consensus/quhash-store/benches/spend_set.rs` | 145 | 0 | New |
| Q2 | `consensus/quhash-store/src/active_frame.rs` | 55 | 0 | New |
| Q2 | `consensus/quhash-store/src/block_queue.rs` | 42 | 0 | New |
| Q2 | `consensus/quhash-store/src/codec.rs` | 124 | 0 | New |
| Q2 | `consensus/quhash-store/src/codec/tests.rs` | 119 | 0 | New |
| Q2 | `consensus/quhash-store/src/frame_data.rs` | 54 | 0 | New |
| Q2 | `consensus/quhash-store/src/lib.rs` | 95 | 0 | New |
| Q2 | `consensus/quhash-store/src/memory.rs` | 135 | 0 | New |
| Q2 | `consensus/quhash-store/src/spend_set.rs` | 69 | 0 | New |
| Q2 | `consensus/quhash-store/src/tests.rs` | 177 | 0 | New |
| Q2 | `consensus/quhash-store/src/tests/persistence.rs` | 249 | 0 | New |
| Q2 | `consensus/quhash-store/src/view.rs` | 302 | 0 | New |
| Q2 | `consensus/quhash-store/src/view/tests.rs` | 207 | 0 | New |
| Q2 | `consensus/src/consensus/factory.rs` | 109 | 28 | Adapt |
| Q2 | `consensus/src/consensus/storage.rs` | 53 | 4 | Adapt |
| Q2 | `consensus/src/model/stores/mod.rs` | 1 | 0 | Clean |
| Q2 | `consensus/src/model/stores/quhash.rs` | 4 | 0 | New |
| Q2 | `consensus/src/model/stores/utxo_set.rs` | 48 | 3 | Clean |
| Q2 | `consensus/src/model/stores/virtual_state.rs` | 349 | 105 | Adapt |
| Q2 | `database/src/access.rs` | 66 | 35 | Adapt |
| Q2 | `database/src/cache.rs` | 44 | 0 | Clean |
| Q2 | `database/src/codec.rs` | 117 | 0 | New |
| Q2 | `database/src/db.rs` | 1 | 1 | Clean |
| Q2 | `database/src/db/conn_builder.rs` | 221 | 21 | Adapt |
| Q2 | `database/src/db/rocksdb_preset.rs` | 43 | 41 | Adapt |
| Q2 | `database/src/item.rs` | 1 | 2 | Adapt |
| Q2 | `database/src/lib.rs` | 3 | 1 | Adapt |
| Q2 | `database/src/registry.rs` | 7 | 0 | Adapt |
| Q2 | `kaspad/src/args.rs` | 4 | 0 | Adapt |
| Q2 | `kaspad/src/daemon.rs` | 39 | 11 | Adapt |
| Q3 | `consensus/src/consensus/test_consensus.rs` | 8 | 3 | Adapt |
| Q3 | `consensus/src/consensus/utxo_set_override.rs` | 54 | 13 | Adapt |
| Q3 | `consensus/src/pipeline/virtual_processor/processor.rs` | 222 | 64 | Adapt |
| Q3 | `consensus/src/pipeline/virtual_processor/test_block_builder.rs` | 6 | 14 | Adapt |
| Q3 | `consensus/src/pipeline/virtual_processor/tests.rs` | 957 | 12 | Adapt |
| Q3 | `consensus/src/pipeline/virtual_processor/utxo_validation.rs` | 85 | 19 | Adapt |
| Q4 | `consensus/src/consensus/mod.rs` | 86 | 22 | Adapt |
| Q4 | `consensus/src/consensus/quhash_export.rs` | 140 | 0 | New |
| Q4 | `consensus/src/consensus/quhash_export/tests.rs` | 233 | 0 | New |
| Q4 | `consensus/src/consensus/quhash_import.rs` | 409 | 0 | New |
| Q4 | `consensus/src/consensus/quhash_import/tests.rs` | 307 | 0 | New |
| Q4 | `consensus/src/pipeline/pruning_processor/processor.rs` | 128 | 17 | Adapt |
| Q4 | `consensus/src/processes/pruning_proof/apply.rs` | 6 | 7 | Adapt |
| Q5 | `protocol/flows/src/flow_context.rs` | 5 | 4 | Adapt |
| Q5 | `protocol/flows/src/ibd/flow.rs` | 26 | 2 | Adapt |
| Q5 | `protocol/flows/src/ibd/mod.rs` | 1 | 0 | Adapt |
| Q5 | `protocol/flows/src/ibd/quhash.rs` | 289 | 0 | New |
| Q5 | `protocol/flows/src/lib.rs` | 1 | 0 | Adapt |
| Q5 | `protocol/flows/src/v10/mod.rs` | 57 | 31 | Absent |
| Q5 | `protocol/flows/src/v10/request_pruning_point_utxo_set.rs` | 25 | 3 | Absent |
| Q5 | `protocol/flows/src/v11/mod.rs` | 1 | 1 | Absent |
| Q5 | `protocol/flows/src/v12/mod.rs` | 12 | 0 | New |
| Q5 | `protocol/flows/src/v12/request_pruning_point_quhash.rs` | 250 | 0 | New |
| Q5 | `protocol/p2p/proto/messages.proto` | 7 | 0 | Adapt |
| Q5 | `protocol/p2p/proto/p2p.proto` | 28 | 0 | Adapt |
| Q5 | `protocol/p2p/src/common.rs` | 3 | 0 | Clean |
| Q5 | `protocol/p2p/src/convert/messages.rs` | 36 | 0 | Adapt |
| Q5 | `protocol/p2p/src/core/connection_handler.rs` | 1 | 4 | Adapt |
| Q5 | `protocol/p2p/src/core/payload_type.rs` | 46 | 0 | Adapt |
| Q6 | `simpa/src/main.rs` | 15 | 4 | Clean |
| Q6 | `simpa/src/simulator/network.rs` | 5 | 1 | Adapt |
| Q6 | `testing/integration/src/consensus_integration_tests.rs` | 1 | 1 | Adapt |
| Q6 | `testing/integration/src/daemon_integration_tests.rs` | 155 | 1 | Adapt |

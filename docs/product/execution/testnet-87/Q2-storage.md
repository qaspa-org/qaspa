# Q2a / Q2b — QuHash storage and restart

Return to the [execution index](README.md). These are implementation task cards,
not a statement that the port or any test has run. Apply the shared intake,
contract, evidence and isolation rules in that index first. Read
[the transfer guide](../TESTNET_QUHASH_PORT.md#3-q2--storage-and-restart).

## Scope and fixed starting facts

- Target inspected: `622d3c154`; recheck the actual implementation base before editing.
  Donor checkout is read-only, release tree `e14645cb9ff99d0d01ad10f3ac5833a7791ee2ff`;
  use `045eb46a470612b87fe80cb1b0cbbd5b54763614..08c686251478ae7523ed8b6d5c994fa3eecf3c54`
  as the transfer boundary. The last tree defines the storage bytes below.
- Q2 owns codecs, persistent queue stores, DB opening and publication plumbing.
  Q3 owns acceptance, templates and branch transitions; Q4 owns verified import,
  checkpoint semantics, pruning and installation. Coordinate overlapping files.
  Other agents are working: preserve their edits and the existing pilot behavior.
- Target `consensus/src/consensus/factory.rs::LATEST_DB_VERSION` is **6**.
  Donor **8** is a different schema history. Never copy that number, the donor's
  `upgrade_to_v8`, `load_or_migrate`, sequencing conversion or activation switch.
- The candidate is fresh-only. Its locally selected profile fixes QuHash; legacy
  profiles keep MuHash. No runtime algorithm argument, dual root, in-place
  conversion, auto-reset, fallback decode or pilot spend-family creation.
- Candidate schema discriminator, marker bytes, virtual-row key/tag and new prefix
  values come from the common frozen contract. This card allocates none. Until
  those values exist, use private test parameters and keep normal candidate
  startup unavailable. Do not turn a provisional value into a public constant.

## Q2a — codecs, queue stores and batch-safe cache behavior

**Start when:** Q1 provides `Cursor`, `Frame`, `Event`, `Hash384`, `Queue`,
`QueueReader`, `SpendDiff`, fixed vectors and the reviewed compiler/dependency
adaptation. No daemon or peer is needed. This slice should compile and test by itself.

**Own:** new `consensus/quhash-store/`; minimal additions to
`database/src/{codec,access,cache,lib,registry,db}.rs` and
`database/src/db/{conn_builder,rocksdb_preset}.rs`; workspace/package wiring.
Only mechanical DB-error call-site fixes in factory/daemon belong here; profile
integration belongs to Q2b. Do not edit processors or open a network profile.

### Before editing

1. From the target root, record `git rev-parse HEAD`, `git status --short` and
   `git -C "$DONOR" rev-parse HEAD`. Read `Cargo.toml`, `database/Cargo.toml` and Q1's
   actual changes. Confirm `kaspa-quhash-store` does not already exist and do not
   re-add Q1's workspace entries. Keep source/component notices.
2. Read target `database/src/{access,item,writer,key,cache,registry}.rs`.
   `CachedDbAccess` currently serializes with bincode; `CachedDbItem` already has
   `write_without_cache` and `cache_committed`. `BatchDbWriter::put/delete` return
   success after appending bytes, **before** `DB::write` can fail.
3. Record every occupied `DatabaseStorePrefixes` value, including `Separator`.
   Compare the donor's five named QuHash entries, but do not assume their numeric
   values are locally reserved. Keep Q4's import index/checkpoint names in the
   shared allocation so two slices cannot reuse one prefix.

### Edit in this order

1. Add the donor package skeleton and dependency edges. Copy the new store files
   as starting material: `src/{lib,codec,block_queue,frame_data,active_frame,
   spend_set,view,memory}.rs` plus their tests. Expose `memory` only under tests or
   `test-utils`, as in the donor. Use the existing locked workspace dependencies;
   do not transplant a lockfile, compiler floor, package metadata or unrelated
   donor versioned-access/SMT support.
2. Add `database/src/codec.rs::{DbEncode,DbDecode}` and export them from the local
   prelude. Keep blanket Serde implementations using the **existing** bincode
   calls/options. Change target `CachedDbAccess::{read,read_with_fallback,
   iterator,seek_iterator,write,write_many,write_many_without_cache}` to invoke
   these traits. Preserve current keys and error conversion. Decode before
   caching. Do not add donor-only version-suffix or multi-range APIs just to
   copy tests; adapt tests to the target's actual access surface.
3. Port minimal named-CF and read-only opening support into local `ConnBuilder`
   before compiling spend persistence tests; preserve all type-state/statistics
   paths. Keep local `enable_stats`/`disable_stats` names and path-hashed WAL
   subdirectories. Check [the current Qaspa open contract](ENGINEERING.md#moving-source).
   If present, extend `DbOpenError::{FdBudget,Directory,Open}` directly. Otherwise
   preserve the same distinctions in the minimal local adaptation. Only a
   descriptor-budget error may use `limit/acquired` to retry. Apply this to
   active/staging factory and daemon UTXO-index callers. Directory setup and
   RocksDB failures propagate without this retry. Ordinary writable opens require named
   families; discovery cannot create a missing DB. Read-only probes never create
   missing DBs/families. Share one block cache across family table options;
   adapt donor `RocksDbPreset::{apply_base_options,block_cache,block_options}`
   while retaining local presets/settings, cache budgets and WAL behavior.
4. Add half-open logical-key range deletion needed by frame pruning. Prefix
   logical bounds with the store prefix exactly once. Reuse donor
   `Cache::delete_if` only where the local cache implementation requires it;
   retain its tracked-memory accounting test. A prefix bound is not a complete
   `FrameKey`; `[seq_be(0), seq_be(first_retained))` must include every fork tail.
5. Implement the store byte contract below, then compare raw RocksDB rows with
   fixed expected bytes. `StoredFrame` uses its custom codec; cursor/tail keep
   donor-compatible fixed-size Serde bytes. Reject truncated frame headers and
   payload lengths not divisible by 49. All 256 event tags are valid. Structural
   decode does not authenticate a frame: Q3/Q4 validate roots/links separately.

| Store / donor symbol | Physical key (prefix means one locally allocated byte) | Value |
|---|---|---|
| `DbBlockQueueStore` / `StoredCursor` | `QuHashBlockQueue \|\| block_hash[32]` | `head[48] \|\| tail[48] \|\| length_u64le \|\| frame_count_u64le \|\| skip_u64le \|\| next_seq_u64le` = 128 bytes |
| `DbFrameDataStore` / `FrameKey` | `QuHashFrameData \|\| seq_u64be \|\| tail[48]` = 57 bytes | `prev_tail[48] \|\| frame_root[48] \|\| event[49]...` = `96 + 49*n` bytes; no count/Serde vector prefix |
| `DbActiveFrameStore` / `FrameSeq` | `QuHashActiveFrame \|\| seq_u64be` = 9 bytes | tail digest, 48 raw bytes |
| `DbSpendSetStore` | separate CF `quhash_spend_set`; key is digest[48], no registry prefix | empty value means present; absence means unspent |

6. Preserve `FrameSeq` big-endian ordering at 255/256 and other byte carries.
   Preserve the full `(seq,tail)` key: two sibling frames at one ordinal coexist.
   Keep an entire original frame when the cursor has nonzero `skip`; do not
   rewrite the frame to its active suffix. Keep a drained cursor's endpoint and
   `next_seq`; do not replace it with `Cursor::initial()`.
7. Keep donor store traits and error distinctions: missing block/frame/active
   entry maps through `MissingKey`; duplicate block is `HashAlreadyExists`;
   duplicate identical immutable frame can be handled idempotently by callers.
   A duplicate full key with different bytes is corruption, including release
   builds: do not rely only on donor `debug_assert_eq!`. Check pending keys in a
   staged batch too; `has()` reads committed storage and cannot see that batch.
8. Implement **stage-only batch writes** before enabling DB-backed stores.
   The donor `CachedDbAccess::write` populates caches early; copying it verbatim
   can make a discarded frame look persisted or leave an active index advanced
   after a failed commit. Introduce narrowly scoped stage helpers at the access
   boundary (provisional names: `stage_write`, `stage_delete`,
   `stage_delete_range`, `stage_delete_all`, `invalidate_cache`). They encode and
   append to the caller's batch without inserting/removing shared cached rows.
   On successful durable commit, invalidate the affected store caches before
   releasing their guards or publishing state; reads then refill from disk.
   On failure/discard, discard pending effects and retain the prior caches.
   Existing direct-write APIs and pilot consumers retain their behavior.
9. Use these stage helpers in persistent block/frame/active stores. The spend
   family already writes directly into the shared RocksDB batch and has no
   separate cache. Never execute its batch independently of active/virtual
   changes. Read paths resolve committed data; preview data belongs only to
   `QueueDiff`/`QueueView` or the caller's private pending-key overlay.
10. Preserve `QueueDiff::{attach,detach,attach_cached,write_batch}` and
    `QueueView::{new,prefetch}` behavior. Prefetched answers belong to one borrowed
    diff/revision. A failed consumed-frame read must leave the diff unchanged.
    `is_spent_batch` returns one result per query in input order, including repeats.
    Keep checked arithmetic when adapting `strict_add/sub` to the supported Rust.
11. Retain donor `DbSpendSetStore::{CF_NAME,configure_cf,clear_batch}` behavior:
    fixed-width exact lookup; Bloom is only a negative-lookup optimization;
    ordered batched multi-get; `delete_range_cf([], [0xff;49])` clears all 48-byte
    markers. The donor's 16 MiB buffers, four buffers and 10-bit filter are
    implementation comparison settings, not protocol limits or throughput proof.

### Verify Q2a

Run planned commands from the target root after implementation; save exact
command, source SHA, exit status and nonzero selected-test counts. These are not
execution receipts. First use `cargo test --locked -p kaspa-quhash-store --lib
-- --list` to verify names after adaptations.

```sh
cargo test --locked -p kaspa-database --lib
cargo test --locked -p kaspa-quhash-store --lib
```

- Reuse donor `codec/tests.rs`: fixed key ordering, cursor/tail bytes, frame
  page-boundary bytes, invalid sizes and shared frame-buffer reads. Replace
  hardcoded donor prefix bytes with the frozen local values, while asserting
  those local values explicitly in a separate registry uniqueness fixture.
- Reuse `tests.rs` and `view/tests.rs`, especially
  `switching_forks_changes_only_the_active_suffix`,
  `sibling_blocks_can_share_a_frame_without_publishing_their_spends`,
  `draining_the_queue_updates_spends_without_appending_a_frame`,
  `missing_consumed_frame_leaves_the_candidate_unchanged`,
  `cached_spends_match_fresh_execution_across_a_partial_head`,
  `returning_to_the_sink_cancels_both_suffixes_and_spends` and the prefetch bound.
  Memory stores mutate immediately and are an algorithm oracle; they do not
  prove DB batch atomicity. Keep that distinction in the test descriptions.
- Reuse `tests/persistence.rs`: sibling sharing, boundary retention across all
  variants, oversized eviction, active suffix replacement across 255/256,
  ordered spend queries, family-only marker bytes, joint reopen and marker clear.
  Extend `active_frames_and_spends_reopen_together`: inspect the *same live
  objects* after discarding a batch, then a fresh reader and a closed/reopened
  DB. The donor's reopen-only assertion can miss early cache publication.
- Add one real rejected-write case using a supported read-only CF-aware DB open:
  stage frame, block cursor, active suffix and spend changes, reject `DB::write`,
  compare old live/cache-free/reopened answers, then reopen writable and rebuild
  the update once. Assert no phantom duplicate and no lost sibling. A failure
  produced by a missing CF panic or malformed test setup is not this evidence.
- Adapt donor database tests `serde_rows_keep_bincode_layout_and_reject_invalid_data`
  and `decode_before_caching`. Exercise both target iterators, fallback reads,
  bulk writes and malformed rows through the adapted codec. Preserve existing
  database tests; omit tests of APIs deliberately not introduced.
- Port `conn_builder` tests for family registration/reopen, existing-only
  discovery, explicit creation, shared/configured cache budgets and stats builds.
  Preserve distinct local WAL directories. Verify read-only missing-path probes
  leave the path absent and that a missing family produces a database-open
  refusal (`Open` on the reviewed #304 path). No descriptor retry is permitted.

**Exit / handoff:** Q1 byte vectors remain identical; pilot Serde records remain
identical; persistent store APIs, prefix table, batch/cache ownership rules and
the passing test names are recorded. Q2b receives a crate that cannot publish a
staged value. Q3 receives the memory reference and QueueDiff/View API; it must
not treat memory-store publication as a durable operation.

## Q2b — profile-bound DB creation, reopening and committed virtual views

**Start when:** Q2a passes; the shared identity/storage contract has concrete
frozen values. Q3 may supply in-memory representation edits on a coordinated
integration head. Keep candidate startup closed until its downstream invariants
work; compiling new stores does not authorize ordinary node activation.

**Own:** `consensus/src/consensus/{factory,storage,test_consensus}.rs`;
`consensus/src/model/stores/{mod,quhash,virtual_state,utxo_set}.rs` and narrow
stage/cache plumbing in `selected_chain.rs`. Coordinate `kaspad/src/daemon.rs` with
identity ownership and checkpoint/retention changes with Q4. No migration code.

### Before editing

1. Read target `kaspad/src/daemon.rs::{validate_startup,
   try_create_core_with_runtime}`, `kaspad/src/profile.rs::{identity,check,
   initialize}` and the existing marker tests. Marker checks already precede
   reset and DB opens; preserve this across both CLI and embedded startup.
2. Read `Factory::{new,new_active_consensus,new_staging_consensus,
   delete_inactive_consensus_entries,delete_staging_entry}` and
   `MultiConsensusManagementStore::{new,init,active_consensus_entry,
   new_staging_consensus_entry,save_new_active_consensus,commit_staging_consensus}`.
   `new/init` can write metadata; `Factory::new` can delete staging/inactive
   directories. An identity check after constructing them is too late.
3. Read target `DbVirtualStateStore::{new,clone_with_new_cache,stage_batch,
   commit_batch}`, `CachedDbItem::{write_without_cache,cache_committed}` and
   `PruningMetaStores`. The existing state commit protects state/LKG only, and
   explicitly does **not** roll back other caches in its batch.

### Edit in this order

1. Recheck Q2a's actual CF API, presets and error call-site changes. Production
   writable opens name every expected family; discovery is never permission to
   adopt an unknown candidate DB. Preserve FD-only retry and no-create probes.
2. Introduce one local-profile-derived consensus DB builder helper (donor
   `configure_consensus_db` is the starting point). Candidate new active and
   new staging use create-DB=true/create-missing-CF=true. Existing active and
   eligible resumed staging use **both false**. `process_genesis=false` does
   not imply reopen: a new staging DB skips genesis but still needs its family.
   Legacy opens retain the current family/layout behavior and no new family.
3. Identity work must reject a foreign/malformed/unmarked populated candidate
   directory before logging/reset/WAL mkdir, writable metadata initialization,
   schema-upgrade loops or factory cleanup. Keep schema 6 legacy handling
   separate. Candidate mismatch is a refusal, never the old testnet
   "genesis missing, delete?" path, including `--yes --reset-db`.
   The daemon genesis probe must use a no-create read-only open; when it needs
   only default-family headers, do not open candidate families writable.
4. Distinguish creation from interruption using actual files, marker, metadata
   and required-family/row completeness. An unused genuinely new slot may be
   initialized. An existing allocated slot with missing DB/family/state is not
   silently recreated. Completeness is phase-specific for Q4's retained staging
   (an early supported phase may not have an installed virtual row). Preserve
   inconsistent data, report the exact inconsistency, and leave
   the previous active instance selected. Never publish an active management
   entry before its instance/genesis transaction has completed successfully.
5. Adapt `ConsensusStorage::new`: attach immutable block/frame stores and a
   guarded active-frame store, plus the spend store under `VirtualStores`.
   Use local compiled state identity, not `header.version >= donor_constant`.
   Avoid allocating QuHash caches on legacy profiles. Use frame event units
   including fixed header overhead and scaled local budgets; record measured
   cache behavior later instead of promising the donor budget is sufficient.
6. Add local aliases in `model/stores/quhash.rs` as in the donor. Update
   `TestConsensus::{new,with_notifier,with_db}`: new candidate test DBs use the
   same creation helper; caller-provided DBs must already have the required
   family. A missing family is a useful negative test, not an auto-create hook.
7. Implement separate candidate virtual-row encoding. Preserve the legacy
   `VirtualState` bincode field order and bytes at its existing key. Use donor
   `UtxoCommitment` (MuHash multiset / QuHash root) as the runtime type with explicit
   legacy/candidate row adapters; preserve Qaspa `accepted_tx_ids`, rewards,
   `UtxoDiff` and GHOSTDAG fields. Do not copy donor `SeqCommit`, pre-Toccata
   shadow types or migration suffixes. Candidate reads only its frozen row
   format, checks the expected mode, and refuses corrupt/wrong-mode rows or
   phase-required missing rows on reopen. Never decode old bytes as candidate
   or write a "repaired" row. New staging placeholders remain unstable.
8. Keep `DbVirtualStateStore::commit_batch`'s durable-before-state/LKG order.
    Add a narrow candidate commit path that stages related rows with Q2a's
    stage-only APIs, calls `DB::write` once, invalidates affected UTXO/active/selected-chain
    caches while holding their guards, then calls `cache_committed` and publishes
    LKG. A post-write cache-reset callback, if used, is infallible and performs
    no I/O; do not publish before it. This is plumbing for Q3/Q4, not a new
    transaction framework. Failed batches leave all observable old views intact.
    Q3 also uses the stage helpers for block-history status/diff/acceptance caches;
    no cached valid block may outlive a rejected cursor/frame batch. Guard or
    invalidate every live alias; independent stale mutable caches are not readers
    of the current revision. Keep `clone_with_new_cache` from rolling LKG backward.
9. Adapt `DbUtxoSetStore::{clear_batch,write_many_batch,outpoint_range}` for Q4,
    with stage-only cache handling. Preserve the existing compressed UTXO DB key
    (trailing zero index bytes omitted, at least one index byte retained).
    Range resume seeks after that exact physical key without excluding longer
    keys sharing its prefix. Q4 wire order uses normalized `txid || u32le(index)`;
    distinguish it from physical compressed rows. Cover 0/1/255/256/65536/65537 and
    keys where one physical key prefixes another; never sort indexes numerically.
10. Reconcile staging retention with Q4 before enabling recovery. Today startup
    unconditionally calls `delete_staging_entry`, even archival. Retain/reopen
    only a staging instance whose Q4-validated checkpoint binds the same local
    compiled chain/genesis/record identity, management entry key/directory and
    DB marker, accepted pruning point, header commitment, checkpoint format and
    supported phase. Refresh process-local generation; it is not checkpoint authority.
    Open it without creation, skip genesis and keep its stable flag false.
    Unknown, partial or ambiguous evidence cannot become active or be erased as
    generic cleanup: preserve that private directory, then restart with a new
    isolated staging target if Q4's recovery path permits. Q4 supplies validation
    and phase rules; Q2 supplies retention/open policy. No resume claim until the
    actual factory restart path has been tested.

### Verify Q2b and expose the handoff

```sh
cargo test --locked -p kaspa-database --lib
cargo test --locked -p kaspa-consensus --lib consensus::factory::tests
cargo test --locked -p kaspa-consensus --lib model::stores::virtual_state::tests
cargo test --locked -p kaspad --lib profile::tests
```

List tests first and record nonzero counts; new test names below are acceptance
descriptions, not commands for tests that already exist.

- Reuse Q2a's DB tests; add production caller coverage for candidate CF selection,
  no-create reopening and a real missing-family refusal. Do not repeat a proven
  low-level matrix unless the integration changed it.
- Adapt `spend_family_is_created_only_on_initialization_or_upgrade` to **creation
  only**: no upgrade fixture. New candidate succeeds; existing missing DB or
  family fails without adding it. Reopen preserves real marker bytes. Adapt
  `quhash_factory_distinguishes_restart_from_staging` to the frozen local
  candidate plus both preserved profiles; do not activate donor TN14/devnet modes.
- Keep target `archival_node_flag_persists_after_reopen` and all three existing
  virtual publication tests. Extend them with a candidate row, UTXO changes,
  active suffix and spend marker in one commit. Assert live reader, cloned
  reader, LKG, cache-free disk reader and second-process reopen all agree after
  success/discard/read-only write failure. Preserve legacy raw-row fixtures.
- Adapt donor wrong-mode and corrupt-row rejection tests; omit successful
  migration/SeqCommit tests. A corrupt current row plus a valid old row must
  still refuse; no fallback and no new/deleted rows. Test a complete retained
  partial-head frame after eviction, two sibling tails at the same ordinal and
  a drain/reinsert trace after closing every DB handle.
- Use identity's actual startup harness for old binary/new directory and new
  binary/old directory; verify marker/data files unchanged, including reset
  flags. A comparison of `profile::check` alone does not exercise daemon order.
- Crash/exit probes use isolated test directories. Stop after allocation, after
  initial family creation, before active-entry publication and after successful
  commit; reopen in a second process. Accept consistent prior state, explicit
  incomplete/unstable refusal or completed state. Never label process-exit tests
  as power-loss durability. Test preserved eligible staging and rejected
  mismatched checkpoint against Q4's actual startup path.

**Q3 handoff:** provide the exact creation/reopen helper, runtime row adapter,
stage-only cache API, lock/commit order and a persisted branch fixture containing
block cursors, sibling frame keys, active mapping, spend markers and virtual
root. Q3 must compare the first next-header commitment after restart with
uninterrupted replay; storage tests alone cannot prove that template result.

**Q4 handoff:** provide whole-frame retention/range APIs, physical-versus-wire
key examples, actual CF read-only/open behavior, atomic UTXO batch helpers and
the tested staging eligibility/open path. Q4 owns checkpoint/index row formats,
persisted-state verification, reset completion and final stability publication.
Keep `PruningMetaStores` process-local generation fences intact. Neither a
matching root nor a returned reset callback alone establishes installed indexes.

**Complete only when:** every receipt identifies implementation SHA, frozen
format values, reused/adapted tests, failure probe outcomes and deferred Q3/Q4
observations. No candidate daemon traffic, pilot mutation, migration or release
readiness is implied by finishing Q2.

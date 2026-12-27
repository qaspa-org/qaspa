//! Consume a pruning-point snapshot in two passes. Authenticate frames from
//! the tail to recover the live digests, then match records in UTXO key order.
//! Only whole frames and verified UTXO batches advance the durable checkpoint.

#[cfg(test)]
mod tests;

use super::{Consensus, storage::ConsensusStorage};
use crate::{
    model::stores::{
        headers::{DbHeadersStore, HeaderStoreReader},
        pruning::{DbPruningStore, PruningStoreReader},
        pruning_meta::PruningMetaStores,
        utxo_set::{UtxoKey, UtxoSetStoreReader},
    },
    pipeline::virtual_processor::{VirtualStateProcessor, errors::PruningImportResult},
};
use bincode::Options;
use kaspa_consensus_core::{
    api::{QuHashImport, QuHashImportProgress},
    config::Config,
    errors::pruning::PruningImportError::{self, PruningValidationInterrupted, UtxoSetImportError},
    errors::pruning::PruningImportError::{InvalidQuHash, UnexpectedPruningPoint},
    quhash::{MAX_FRAME_EVENTS, hash_utxo},
    tx::{TransactionOutpoint, UtxoEntry},
};
use kaspa_database::{
    prelude::{CachePolicy, DB, StoreResultExt},
    registry::DatabaseStorePrefixes,
};
use kaspa_hashes::{Hash, Hasher, QuHashRoot};
use kaspa_quhash::{
    BUCKET_COUNT, Bucket, BucketHistogram, Event, EventKind, Hash384, SpendDiff,
    wire::{FrameDecoder, Position, VerifiedFrame, open_cursor},
};
use kaspa_quhash_store::{ActiveFrameStore, BlockQueueStore, FrameDataStore, SpendSetStore};
use rocksdb::WriteBatch;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    ops::Range,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use tokio::sync::OwnedMutexGuard;

const INDEX: DatabaseStorePrefixes = DatabaseStorePrefixes::QuHashImportIndex;
const CHECKPOINT: DatabaseStorePrefixes = DatabaseStorePrefixes::QuHashImportCheckpoint;

fn storage(error: impl std::fmt::Display) -> PruningImportError {
    UtxoSetImportError(format!("QuHash snapshot: {error}"))
}

// Local checkpoint schema v1. The instance marker binds the management key,
// creation time, chain and genesis. A live notification generation is not durable.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
struct Binding {
    format: [u8; 4],
    marker: Vec<u8>,
    directory: Vec<u8>,
    point: Hash,
    commitment: Hash,
}

impl Binding {
    fn read(db: &Arc<DB>, config: &Config) -> PruningImportResult<Self> {
        if !config.uses_quhash() {
            return Err(InvalidQuHash("QuHash import on a MuHash network"));
        }
        let marker = db
            .get(DatabaseStorePrefixes::QuHashInstanceMarker.as_ref())
            .map_err(storage)?
            .ok_or(InvalidQuHash("missing consensus instance marker"))?;
        let directory = db.path().file_name().ok_or(InvalidQuHash("missing consensus directory"))?.as_encoded_bytes().to_vec();
        let point = DbPruningStore::new(db.clone()).pruning_point().map_err(storage)?;
        if PruningMetaStores::new(db.clone(), CachePolicy::Empty).try_stable().map_err(storage)? {
            return Err(InvalidQuHash("expected unstable pruning UTXOs"));
        }
        let commitment = DbHeadersStore::new(db.clone(), CachePolicy::Empty, CachePolicy::Empty)
            .get_header(point)
            .map_err(storage)?
            .utxo_commitment;
        Ok(Self { format: *b"QIC\x01", marker, directory, point, commitment })
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
enum Phase {
    Downloading,
    ResetPending,
}

#[derive(Clone, Serialize, Deserialize)]
struct Checkpoint {
    binding: Binding,
    phase: Phase,
    position: Position,
    histogram: BucketHistogram,
}

impl Checkpoint {
    fn first_incomplete_bucket(&self) -> Option<usize> {
        if !self.position.complete() {
            return None;
        }
        self.histogram.first_nonempty_bucket()
    }

    fn write(&self, batch: &mut WriteBatch) -> PruningImportResult<()> {
        let mut bytes = bincode::serialize(self).map_err(storage)?;
        let checksum = QuHashRoot::hash(&bytes);
        bytes.extend_from_slice(&checksum.as_bytes());
        batch.put(CHECKPOINT.as_ref(), bytes);
        Ok(())
    }

    fn read(db: &DB, binding: &Binding) -> PruningImportResult<Option<Self>> {
        let Some(bytes) = db.get_pinned(CHECKPOINT.as_ref()).map_err(storage)? else { return Ok(None) };
        let len = bytes.len().checked_sub(32).ok_or(InvalidQuHash("truncated checkpoint"))?;
        let (data, checksum) = bytes.split_at(len);
        if len > 4096 || checksum != QuHashRoot::hash(data).as_bytes() {
            return Err(InvalidQuHash("invalid checkpoint checksum or length"));
        }
        let cp: Self = bincode::DefaultOptions::new()
            .with_fixint_encoding()
            .with_limit(4096)
            .reject_trailing_bytes()
            .deserialize(data)
            .map_err(storage)?;
        if &cp.binding != binding {
            return Err(InvalidQuHash("checkpoint belongs to a different instance, point or format"));
        }
        let pos = cp.position;
        let cursor = pos.cursor;
        let total = cursor.length.checked_add(cursor.skip).ok_or(InvalidQuHash("invalid checkpoint count"))?;
        let outstanding = cp.histogram.checked_total().ok_or(InvalidQuHash("invalid checkpoint histogram"))?;
        if open_cursor(&kaspa_quhash::wire::encode_metadata(&cursor), binding.commitment) != Some(cursor)
            || pos.remaining_bytes().is_none()
            || pos.remaining_events > total
            || outstanding > total - pos.remaining_events
            || (pos.verified_frames == 0 && pos != Position::new(cursor))
            || (pos.complete() && (pos.remaining_events != 0 || pos.expected_tail != cursor.head_hash))
            || (!pos.complete() && pos.remaining_events <= cursor.skip)
            || (cp.phase == Phase::ResetPending && (!pos.complete() || outstanding != 0))
        {
            return Err(InvalidQuHash("inconsistent checkpoint position"));
        }
        Ok(Some(cp))
    }
}

pub(super) fn has_checkpoint(db: &DB) -> PruningImportResult<bool> {
    Ok(db.get_pinned(CHECKPOINT.as_ref()).map_err(storage)?.is_some())
}

pub(super) fn check_resume(db: &Arc<DB>, config: &Config) -> PruningImportResult<bool> {
    if !has_checkpoint(db)? {
        return Ok(false);
    }
    let binding = Binding::read(db, config)?;
    Ok(Checkpoint::read(db, &binding)?.is_some())
}

pub(super) fn progress(consensus: &Consensus) -> PruningImportResult<Option<QuHashImportProgress>> {
    // Exclude target preparation and final publication. Every intermediate
    // checkpoint is a single atomic read, including its histogram.
    let _meta = consensus.pruning_meta_stores.read();
    if !consensus.config.uses_quhash() || !has_checkpoint(&consensus.db)? {
        return Ok(None);
    }
    let binding = Binding::read(&consensus.db, &consensus.config)?;
    Ok(Checkpoint::read(&consensus.db, &binding)?
        .map(|cp| (binding.point, cp.position.verified_frames, cp.first_incomplete_bucket().map(|bucket| bucket as u32))))
}

pub(super) fn lock_for_update(consensus: &Consensus) -> PruningImportResult<OwnedMutexGuard<()>> {
    let lease = consensus.quhash_import_lock.clone().try_lock_owned().map_err(|_| InvalidQuHash("another import is active"))?;
    if consensus.config.uses_quhash() && has_checkpoint(&consensus.db)? {
        return Err(InvalidQuHash("cannot replace an unfinished import"));
    }
    Ok(lease)
}

// A missing key is unseen. One byte holds an unmatched event's tag. An empty
// value marks a completed pair so a third occurrence is rejected even after restart.
#[derive(Clone, Copy, PartialEq, Eq)]
enum IndexEntry {
    Unmatched(u8),
    Paired,
}

fn index_key(digest: Hash384) -> [u8; Hash384::SIZE + 1] {
    let mut key = [0; Hash384::SIZE + 1];
    key[0] = INDEX.into();
    key[1..].copy_from_slice(digest.as_bytes());
    key
}

fn clear_index(batch: &mut WriteBatch) {
    let prefix = u8::from(INDEX);
    batch.delete_range([prefix], [prefix + 1]);
}

fn index_entry(db: &DB, digest: Hash384) -> PruningImportResult<Option<IndexEntry>> {
    let Some(value) = db.get_pinned(index_key(digest)).map_err(storage)? else { return Ok(None) };
    Ok(Some(match &*value {
        [tag] => IndexEntry::Unmatched(*tag),
        [] => IndexEntry::Paired,
        _ => return Err(InvalidQuHash("malformed import index row")),
    }))
}

/// Matches each creation in the active queue to either a later spend or a live UTXO.
/// Walking the queue backwards builds a histogram of unmatched creations per bucket.
/// Each matching UTXO then decrements its bucket until the histogram is empty.
pub(crate) struct ImportIndex<'a> {
    db: &'a DB,
    histogram: &'a mut BucketHistogram,
}

impl<'a> ImportIndex<'a> {
    /// Borrows the index database and the caller's current bucket counts.
    pub(crate) fn new(db: &'a DB, histogram: &'a mut BucketHistogram) -> Self {
        Self { db, histogram }
    }

    /// Records active frames from newest to oldest and calls `on_pair` for each creation matched to a spend.
    pub(crate) fn record_events<'f>(
        &mut self,
        frames: impl IntoIterator<Item = &'f [Event]>,
        batch: &mut WriteBatch,
        mut on_pair: impl FnMut(Hash384),
    ) -> PruningImportResult<()> {
        // The batch is invisible to reads. Resolve pairs within it through the
        // overlay as well as across batches through the persisted index.
        let mut pending = HashMap::new();
        let mut counts = self.histogram.clone();
        for events in frames {
            for event in events.iter().rev() {
                let digest = event.digest();
                let bucket = event.bucket();
                let previous = match pending.get(&digest).copied() {
                    Some(entry) => Some(entry),
                    None => index_entry(self.db, digest)?,
                };
                match (previous, event.kind()) {
                    (None, kind) => {
                        pending.insert(digest, IndexEntry::Unmatched(bucket.tag(kind)));
                        if kind == EventKind::Create {
                            counts.increment(bucket);
                        }
                    }
                    (Some(IndexEntry::Unmatched(tag)), EventKind::Create) if tag == bucket.tag(EventKind::Spend) => {
                        pending.insert(digest, IndexEntry::Paired);
                    }
                    (Some(IndexEntry::Paired), _) => return Err(InvalidQuHash("digest repeated after a spend pair")),
                    _ => return Err(InvalidQuHash("invalid event pair or mismatched bucket")),
                }
            }
        }

        *self.histogram = counts;
        for (digest, entry) in pending {
            match entry {
                IndexEntry::Unmatched(tag) => batch.put(index_key(digest), [tag]),
                IndexEntry::Paired => {
                    batch.put(index_key(digest), []);
                    on_pair(digest);
                }
            }
        }
        Ok(())
    }

    /// Matches a live UTXO to an outstanding creation and decrements its bucket count.
    pub(crate) fn consume_utxo(
        &mut self,
        bucket: Bucket,
        outpoint: &TransactionOutpoint,
        entry: &UtxoEntry,
    ) -> PruningImportResult<Hash384> {
        let digest = hash_utxo(outpoint, entry);
        if index_entry(self.db, digest)? != Some(IndexEntry::Unmatched(bucket.tag(EventKind::Create))) {
            return Err(InvalidQuHash("unexpected UTXO"));
        }
        if !self.histogram.try_decrement(bucket) {
            return Err(InvalidQuHash("too many UTXOs in bucket"));
        }
        Ok(digest)
    }
}

struct Import {
    // An aborted download can leave a blocking task in flight. Keep the
    // exclusive lease until that task has stopped writing to this database.
    _lease: OwnedMutexGuard<()>,
    db: Arc<DB>,
    stores: Arc<ConsensusStorage>,
    processor: Arc<VirtualStateProcessor>,
    binding: Binding,
    config: Arc<Config>,
    exiting: Arc<AtomicBool>,
    checkpoint: Option<Checkpoint>,
    decoder: FrameDecoder,
    bytes_left: u64,
    range: Option<Range<usize>>,
    last_key: Option<UtxoKey>,
    resume_bucket: Option<usize>,
}

pub(super) fn open(consensus: &Consensus, point: Hash) -> PruningImportResult<Box<dyn QuHashImport>> {
    // Order: exclusive import lease, nonblocking point-update fence, storage guards.
    // Once unstable, the pruning worker defers all work until final publication.
    let lease = consensus.quhash_import_lock.clone().try_lock_owned().map_err(|_| InvalidQuHash("another import is active"))?;
    let _point_guard = consensus.pruning_processor.try_lock_pruning_point_update().ok_or(InvalidQuHash("pruning in progress"))?;
    let binding = Binding::read(&consensus.db, &consensus.config)?;
    if binding.point != point {
        return Err(UnexpectedPruningPoint { expected: binding.point, actual: point });
    }
    let checkpoint = Checkpoint::read(&consensus.db, &binding)?;
    Ok(Box::new(Import {
        _lease: lease,
        db: consensus.db.clone(),
        stores: consensus.storage.clone(),
        processor: consensus.virtual_processor.clone(),
        binding,
        config: consensus.config.clone(),
        exiting: consensus.is_consensus_exiting.clone(),
        resume_bucket: checkpoint.as_ref().and_then(Checkpoint::first_incomplete_bucket),
        checkpoint,
        decoder: FrameDecoder::default(),
        bytes_left: 0,
        range: None,
        last_key: None,
    }))
}

impl Import {
    fn ensure_current(&self) -> PruningImportResult<()> {
        if self.exiting.load(Ordering::Relaxed) {
            return Err(PruningValidationInterrupted);
        }
        if Binding::read(&self.db, &self.config)? != self.binding {
            return Err(InvalidQuHash("target changed during import"));
        }
        Ok(())
    }

    fn start(&mut self, cursor: kaspa_quhash::Cursor) -> PruningImportResult<()> {
        self.ensure_current()?;
        let cp = Checkpoint {
            binding: self.binding.clone(),
            phase: Phase::Downloading,
            position: Position::new(cursor),
            histogram: BucketHistogram::default(),
        };
        cp.position.remaining_bytes().ok_or(InvalidQuHash("queue length overflow"))?;

        // A fresh import starts at ordinal zero. Clear old cursors along with the frames
        // so pruning cannot apply an old pruning point's ordinal to the new queue.
        let mut batch = WriteBatch::default();
        let mut meta = self.stores.pruning_meta_stores.write();
        let mut virtual_write = self.stores.virtual_stores.write();
        let mut active = self.stores.active_frame_store.write();
        self.stores.block_queue_store.clear_batch(&mut batch).map_err(storage)?;
        self.stores.frame_data_store.clear_batch(&mut batch).map_err(storage)?;
        active.clear_batch(&mut batch).map_err(storage)?;
        meta.utxo_set.clear_batch(&mut batch).map_err(storage)?;
        virtual_write.spend_set_store.clear_batch(&mut batch);
        clear_index(&mut batch);
        cp.write(&mut batch)?;
        self.db.write(batch).map_err(storage)?;
        self.stores.block_queue_store.invalidate_cache();
        self.stores.frame_data_store.invalidate_cache();
        active.invalidate_cache();
        meta.utxo_set.invalidate_cache();
        self.checkpoint = Some(cp);
        Ok(())
    }

    fn commit_frames(&self, frames: Vec<VerifiedFrame>, cp: &mut Checkpoint) -> PruningImportResult<()> {
        // Do not update write-through caches until every event has passed.
        let mut batch = WriteBatch::default();
        let mut spends = SpendDiff::default();
        let active_events = frames.iter().map(|f| &f.frame.events()[f.skip..]);
        let mut index = ImportIndex::new(&self.db, &mut cp.histogram);
        index.record_events(active_events, &mut batch, |digest| {
            spends.added.insert(digest);
        })?;
        let mut virtual_write = self.stores.virtual_stores.write();
        virtual_write.spend_set_store.apply_spends(&mut batch, spends).map_err(storage)?;
        let mut active = self.stores.active_frame_store.write();
        for f in frames {
            self.stores.frame_data_store.insert_batch(&mut batch, f.seq, f.tail, f.frame).map_err(storage)?;
            active.apply_changes(&mut batch, f.seq..f.seq, &[f.tail]).map_err(storage)?;
        }
        cp.write(&mut batch)?;
        self.db.write(batch).map_err(storage)?;
        self.stores.frame_data_store.invalidate_cache();
        active.invalidate_cache();
        Ok(())
    }
}

impl QuHashImport for Import {
    fn queue_start(&self) -> Option<u64> {
        match &self.checkpoint {
            None => Some(0),
            Some(cp) => (!cp.position.complete()).then_some(cp.position.verified_frames),
        }
    }

    fn begin_queue(&mut self, metadata: &[u8]) -> PruningImportResult<u64> {
        let cursor = open_cursor(metadata, self.binding.commitment)
            .ok_or(InvalidQuHash("cursor does not open the pruning-point commitment"))?;
        if self.checkpoint.is_none() {
            self.start(cursor)?;
        }
        let cp = self.checkpoint.as_ref().ok_or(InvalidQuHash("missing cursor"))?;
        self.decoder = FrameDecoder::default();
        self.bytes_left = cp.position.remaining_bytes().ok_or(InvalidQuHash("queue length overflow"))?;
        Ok(self.bytes_left)
    }

    fn append_queue(&mut self, mut chunk: &[u8]) -> PruningImportResult<()> {
        if self.exiting.load(Ordering::Relaxed) {
            return Err(PruningValidationInterrupted);
        }
        // A rejected chunk discards the partial decoder. A retry must start
        // at the last committed whole frame and authenticate the metadata again.
        let mut decoder = std::mem::take(&mut self.decoder);
        let bytes_left = std::mem::take(&mut self.bytes_left);
        if chunk.len() > kaspa_consensus_core::api::QUHASH_EXPORT_CHUNK_SIZE {
            return Err(InvalidQuHash("oversized queue chunk"));
        }
        let remaining = bytes_left.checked_sub(chunk.len() as u64).ok_or(InvalidQuHash("queue exceeds expected length"))?;
        let mut cp = self.checkpoint.clone().ok_or(InvalidQuHash("missing cursor"))?;
        let mut frames = Vec::new();
        while !chunk.is_empty() {
            if let Some(frame) = decoder.read(&mut chunk, &mut cp.position, MAX_FRAME_EVENTS).map_err(InvalidQuHash)? {
                frames.push(frame);
                // Bound the number of pending immutable frame keys even for
                // a stream of single-event frames.
                if frames.len() == 64 {
                    self.commit_frames(std::mem::take(&mut frames), &mut cp)?;
                    self.checkpoint = Some(cp.clone());
                }
            }
        }
        if cp.position.complete() != (remaining == 0) {
            return Err(InvalidQuHash("queue ended at the wrong byte offset"));
        }
        if !frames.is_empty() {
            self.commit_frames(frames, &mut cp)?;
            self.checkpoint = Some(cp);
        }
        self.decoder = decoder;
        self.bytes_left = remaining;
        Ok(())
    }

    fn begin_utxo_range(&mut self) -> Option<Range<u32>> {
        if self.range.is_some() {
            return None;
        }
        self.checkpoint.as_ref()?.first_incomplete_bucket()?;
        // We never advance past an incomplete bucket, so any later zero counts
        // are empty buckets. One forward scan covers the entire remainder.
        let range = self.resume_bucket.unwrap_or(0)..BUCKET_COUNT;
        self.last_key = None;
        self.range = Some(range.clone());
        Some(range.start as u32..range.end as u32)
    }

    fn append_utxos(&mut self, records: &[(TransactionOutpoint, UtxoEntry)]) -> PruningImportResult<()> {
        if self.exiting.load(Ordering::Relaxed) {
            return Err(PruningValidationInterrupted);
        }
        let range = self.range.as_ref().ok_or(InvalidQuHash("no active UTXO range"))?;
        let mut cp = self.checkpoint.clone().ok_or(InvalidQuHash("missing cursor"))?;
        let mut last = self.last_key;
        let mut current = last.map_or(range.start, |key| Bucket::from_byte(key.as_ref()[0]).index());
        let mut batch = WriteBatch::default();
        let mut accepted = Vec::with_capacity(records.len());
        let mut index = ImportIndex::new(&self.db, &mut cp.histogram);
        let mut meta = self.stores.pruning_meta_stores.write();
        for record @ (outpoint, entry) in records {
            let key = UtxoKey::from(*outpoint);
            let bucket = Bucket::from_byte(key.as_ref()[0]);
            let b = bucket.index();
            if last == Some(key) {
                return Err(PruningImportError::DuplicateUtxoOutpoint(outpoint.to_string()));
            }
            if !range.contains(&b) || last.is_some_and(|prev| prev.as_ref() >= key.as_ref()) {
                return Err(InvalidQuHash("UTXO out of range or out of order"));
            }
            if !index.histogram.is_range_empty(current..b) {
                return Err(InvalidQuHash("omitted UTXO in an earlier bucket"));
            }
            current = b;
            last = Some(key);
            // Keys increase strictly within a run, and we never advance past an incomplete bucket.
            // Only the first incomplete bucket at reopen can contain replays. Keep it fixed even
            // as the checkpoint advances so later buckets need no extra UTXO lookups.
            if let Some(stored) = meta.utxo_set.get(outpoint).optional().map_err(storage)? {
                if self.resume_bucket != Some(b) {
                    return Err(PruningImportError::DuplicateUtxoOutpoint(outpoint.to_string()));
                }
                if stored.as_ref() != entry {
                    return Err(InvalidQuHash("conflicting UTXO on retry"));
                }
                continue;
            }
            let digest = index.consume_utxo(bucket, outpoint, entry)?;
            batch.delete(index_key(digest));
            accepted.push(record);
        }
        meta.utxo_set.write_many_batch(&mut batch, accepted.into_iter()).map_err(storage)?;
        cp.write(&mut batch)?;
        self.db.write(batch).map_err(storage)?;
        meta.utxo_set.invalidate_cache();
        self.last_key = last;
        self.checkpoint = Some(cp);
        Ok(())
    }

    fn end_utxo_range(&mut self) -> PruningImportResult<()> {
        let range = self.range.as_ref().ok_or(InvalidQuHash("no active UTXO range"))?;
        if !self.checkpoint.as_ref().ok_or(InvalidQuHash("missing cursor"))?.histogram.is_range_empty(range.clone()) {
            return Err(InvalidQuHash("incomplete UTXO range"));
        }
        self.range = None;
        Ok(())
    }

    fn finish(self: Box<Self>, reset_indexes: &dyn Fn() -> PruningImportResult<()>) -> PruningImportResult<()> {
        let mut cp = self.checkpoint.clone().ok_or(InvalidQuHash("missing cursor"))?;
        if !cp.position.complete() || self.range.is_some() || !cp.histogram.is_empty() {
            return Err(InvalidQuHash("incomplete snapshot"));
        }
        let cursor = cp.position.cursor;
        let point = self.binding.point;
        self.ensure_current()?;
        let saved = Checkpoint::read(&self.db, &self.binding)?.ok_or(InvalidQuHash("missing persisted checkpoint"))?;
        if saved.position != cp.position || saved.phase != cp.phase || !saved.histogram.is_empty() {
            return Err(InvalidQuHash("checkpoint changed during import"));
        }
        reconcile(&self.db, cursor, self.binding.commitment, &self.exiting, true)?;

        let mut batch = WriteBatch::default();
        match self.stores.block_queue_store.block_cursor(point).optional().map_err(storage)? {
            Some(stored) if stored != cursor => return Err(InvalidQuHash("conflicting persisted cursor")),
            Some(_) => (),
            None => self.stores.block_queue_store.insert_batch(&mut batch, point, cursor).map_err(storage)?,
        }
        self.db.write(batch).map_err(storage)?;
        self.stores.block_queue_store.invalidate_cache();
        self.processor.import_quhash_pruning_point(point)?;
        cp.phase = Phase::ResetPending;
        let mut batch = WriteBatch::default();
        cp.write(&mut batch)?;
        self.db.write(batch).map_err(storage)?;

        // Tips [P] also describe the placeholder. Rebuild even on a reset retry.
        self.ensure_current()?;
        reset_indexes()?;
        self.ensure_current()?;
        let mut meta = self.stores.pruning_meta_stores.write();
        let mut batch = WriteBatch::default();
        clear_index(&mut batch);
        batch.delete(CHECKPOINT.as_ref());
        meta.publish_import(&self.db, batch).map_err(storage)
    }
}

/// Authenticate the complete frame, including a consumed oldest prefix.
pub(crate) fn verify_frame(frame: &kaspa_quhash::Frame, tail: Hash384) -> PruningImportResult<()> {
    let events = frame.events();
    if events.len() as u64 > MAX_FRAME_EVENTS {
        return Err(InvalidQuHash("frame exceeds the event limit"));
    }
    let root = kaspa_quhash::frame_root(events).ok_or(InvalidQuHash("empty frame"))?;
    if root != frame.frame_root() || kaspa_quhash::link_frame(&frame.prev_tail(), events.len(), &root) != tail {
        return Err(InvalidQuHash("invalid persisted frame root or link"));
    }
    Ok(())
}

/// Re-read stored state independently of the download index and live caches.
/// At installation the active and spend indexes describe P exactly. During
/// normal pruning they already describe the sink, which may be far ahead of P.
pub(crate) fn reconcile(
    db: &Arc<DB>,
    cursor: kaspa_quhash::Cursor,
    commitment: Hash,
    exiting: &AtomicBool,
    installing: bool,
) -> PruningImportResult<()> {
    use kaspa_database::prelude::ConnBuilder;
    use kaspa_quhash_store::{ActiveFrameStoreReader, DbActiveFrameStore, DbFrameDataStore, DbSpendSetStore};

    let started = std::time::Instant::now();
    let interrupted = || {
        if exiting.load(Ordering::Relaxed) { Err(PruningValidationInterrupted) } else { Ok(()) }
    };
    interrupted()?;
    if cursor.frame_count > cursor.next_seq || open_cursor(&kaspa_quhash::wire::encode_metadata(&cursor), commitment).is_none() {
        return Err(InvalidQuHash("persisted cursor does not open pruning commitment"));
    }

    let mut builder = tempfile::Builder::new();
    builder.prefix("qaspa-reconcile-");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(std::fs::Permissions::from_mode(0o700));
    }
    let dir = builder.tempdir().map_err(storage)?;
    let temp = ConnBuilder::default().with_files_limit(10).with_db_path(dir.path().to_owned()).build().map_err(storage)?;
    let frames = DbFrameDataStore::new(db.clone(), CachePolicy::Empty);
    let active = DbActiveFrameStore::new(db.clone(), CachePolicy::Empty);
    let mut histogram = BucketHistogram::default();
    let mut index = ImportIndex::new(&temp, &mut histogram);
    let mut tail = cursor.tail_hash;
    let mut remaining = cursor.length.checked_add(cursor.skip).ok_or(InvalidQuHash("event count overflow"))?;
    let mut paired = 0u64;
    for seq in (cursor.first_seq()..cursor.next_seq).rev() {
        interrupted()?;
        if installing && active.active_tail(seq).map_err(storage)? != tail {
            return Err(InvalidQuHash("persisted active mapping differs from queue"));
        }
        let frame = frames.frame(seq, tail).map_err(storage)?;
        verify_frame(&frame, tail)?;
        let events = frame.events();
        let skip = if seq == cursor.first_seq() { cursor.skip } else { 0 };
        if skip >= events.len() as u64 {
            return Err(InvalidQuHash("consumed prefix exceeds oldest frame"));
        }
        remaining = remaining.checked_sub(events.len() as u64).ok_or(InvalidQuHash("too many persisted events"))?;
        let mut batch = WriteBatch::default();
        index.record_events([&events[skip as usize..]], &mut batch, |_| paired += 1)?;
        temp.write(batch).map_err(storage)?;
        tail = frame.prev_tail();
    }
    if tail != cursor.head_hash || remaining != 0 {
        return Err(InvalidQuHash("persisted queue does not reach the committed head"));
    }

    if installing {
        // An import rebases ordinals and clears all prior active mappings. The
        // point reads above check exact membership. Count the prefix as well so
        // an extra stale row cannot become visible on a subsequent extension.
        let mut opts = rocksdb::ReadOptions::default();
        opts.set_iterate_range(rocksdb::PrefixRange(DatabaseStorePrefixes::QuHashActiveFrame.as_ref()));
        opts.fill_cache(false);
        let mut mappings = cursor.frame_count;
        for row in db.iterator_opt(rocksdb::IteratorMode::Start, opts) {
            interrupted()?;
            row.map_err(storage)?;
            mappings = mappings.checked_sub(1).ok_or(InvalidQuHash("extra active mapping"))?;
        }
        if mappings != 0 {
            return Err(InvalidQuHash("missing active mapping"));
        }
        // Equality of sizes and membership excludes both missing and stale markers.
        let cf = db.cf_handle(DbSpendSetStore::CF_NAME).ok_or(InvalidQuHash("missing spend set"))?;
        for item in db.iterator_cf(&cf, rocksdb::IteratorMode::Start) {
            interrupted()?;
            let (key, value) = item.map_err(storage)?;
            let digest = Hash384::from_bytes(key.as_ref().try_into().map_err(|_| InvalidQuHash("invalid spend marker"))?);
            if !value.is_empty() || index_entry(&temp, digest)? != Some(IndexEntry::Paired) {
                return Err(InvalidQuHash("unexpected spend marker"));
            }
            paired = paired.checked_sub(1).ok_or(InvalidQuHash("extra spend marker"))?;
        }
        if paired != 0 {
            return Err(InvalidQuHash("missing spend marker"));
        }
    }

    let meta = PruningMetaStores::new(db.clone(), CachePolicy::Empty);
    let mut last: Option<UtxoKey> = None;
    let mut live = 0u64;
    // Scan the full physical prefix, including keys too short to be valid
    // outpoints and therefore potentially preceding a seek to the zero ID.
    for row in meta.utxo_set.iterator() {
        interrupted()?;
        let (outpoint, entry) = row.map_err(storage)?;
        let key = UtxoKey::from(outpoint);
        if last.is_some_and(|prev| prev.as_ref() >= key.as_ref()) {
            return Err(PruningImportError::DuplicateUtxoOutpoint(outpoint.to_string()));
        }
        last = Some(key);
        index.consume_utxo(Bucket::from_byte(key.as_ref()[0]), &outpoint, &entry)?;
        live += 1;
    }
    if !histogram.is_empty() {
        return Err(InvalidQuHash("missing live UTXOs"));
    }
    kaspa_core::info!(
        "Verified {} QuHash frames, length {}, skip {}, {live} live records in {:?}",
        cursor.frame_count,
        cursor.length,
        cursor.skip,
        started.elapsed()
    );
    Ok(())
}

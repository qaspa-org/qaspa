//! Verify pruning-point queue membership against the persisted UTXO set.
//! This verifier uses its own bounded temporary index and no live caches.
#[cfg(test)]
mod tests;

use crate::{
    model::stores::{pruning_meta::PruningMetaStores, utxo_set::UtxoKey},
    pipeline::virtual_processor::errors::PruningImportResult,
};
use kaspa_consensus_core::{
    errors::pruning::PruningImportError::{self, InvalidQuHash, PruningValidationInterrupted, UtxoSetImportError},
    quhash::{MAX_FRAME_EVENTS, hash_utxo},
    tx::{TransactionOutpoint, UtxoEntry},
};
use kaspa_database::{
    prelude::{CachePolicy, DB},
    registry::DatabaseStorePrefixes,
};
use kaspa_hashes::Hash;
use kaspa_quhash::{Bucket, BucketHistogram, Event, EventKind, Hash384, wire::open_cursor};
use kaspa_quhash_store::FrameDataStore;
use rocksdb::WriteBatch;
use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

const INDEX: DatabaseStorePrefixes = DatabaseStorePrefixes::QuHashImportIndex;

fn storage(error: impl std::fmt::Display) -> PruningImportError {
    UtxoSetImportError(format!("QuHash snapshot: {error}"))
}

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

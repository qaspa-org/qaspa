//! CachedDbAccess prefixes the block hash, frame key and active ordinal.
//! Big-endian ordinals keep all forks at each position together for range pruning.

use crate::MissingKey;
use kaspa_database::{
    prelude::{DbDecode, DbEncode, DbKey, StoreError, StoreResult},
    registry::DatabaseStorePrefixes,
};
use kaspa_quhash::{Cursor, Event, Frame, Hash384};
use kaspa_utils::mem_size::MemSizeEstimator;
use serde::Serialize;
use std::{fmt, sync::Arc};
use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout};

#[cfg(test)]
mod tests;

impl From<MissingKey> for StoreError {
    fn from(missing: MissingKey) -> Self {
        use DatabaseStorePrefixes::*;
        Self::KeyNotFound(match missing {
            MissingKey::Block(hash) => DbKey::new(QuHashBlockQueue.as_ref(), hash),
            MissingKey::Frame(seq, tail) => DbKey::new(QuHashFrameData.as_ref(), FrameKey::new(seq, tail)),
            MissingKey::ActiveFrame(seq) => DbKey::new(QuHashActiveFrame.as_ref(), FrameSeq::from(seq)),
        })
    }
}

/// Key for the active frame index and the leading bytes of every frame key.
#[derive(Clone, Copy, Eq, PartialEq, Hash, IntoBytes, Immutable)]
#[repr(transparent)]
pub struct FrameSeq([u8; 8]);

impl From<u64> for FrameSeq {
    fn from(seq: u64) -> Self {
        Self(seq.to_be_bytes())
    }
}

impl AsRef<[u8]> for FrameSeq {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

impl fmt::Display for FrameSeq {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        u64::from_be_bytes(self.0).fmt(f)
    }
}

#[derive(Clone, Copy, Eq, PartialEq, Hash, IntoBytes, Immutable)]
#[repr(C)]
pub struct FrameKey {
    seq: FrameSeq,
    tail: Hash384,
}

impl FrameKey {
    pub fn new(seq: u64, tail: Hash384) -> Self {
        Self { seq: seq.into(), tail }
    }
}

impl AsRef<[u8]> for FrameKey {
    fn as_ref(&self) -> &[u8] {
        self.as_bytes()
    }
}

impl fmt::Display for FrameKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{:02x?}", self.seq, self.tail.as_bytes())
    }
}

#[derive(Clone, Copy, Serialize)]
pub struct StoredCursor(pub Cursor);

impl MemSizeEstimator for StoredCursor {}

impl DbDecode for StoredCursor {
    fn decode(bytes: &[u8]) -> StoreResult<Self> {
        if bytes.len() != 128 {
            return Err(StoreError::DataInconsistency("invalid QuHash cursor size".into()));
        }
        let cursor = Cursor::decode(bytes)?;
        if cursor.frame_count > cursor.next_seq
            || cursor.frame_count > cursor.length
            || cursor.length.checked_add(cursor.skip).is_none()
            || (cursor.frame_count == 0 && (cursor.skip != 0 || cursor.length != 0 || cursor.head_hash != cursor.tail_hash))
        {
            return Err(StoreError::DataInconsistency("invalid QuHash cursor".into()));
        }
        Ok(Self(cursor))
    }
}

#[derive(Clone, Copy, Serialize)]
pub struct StoredTail(pub Hash384);

impl MemSizeEstimator for StoredTail {}

impl DbDecode for StoredTail {
    fn decode(bytes: &[u8]) -> StoreResult<Self> {
        if bytes.len() != Hash384::SIZE {
            return Err(StoreError::DataInconsistency("invalid active QuHash tail size".into()));
        }
        Ok(Self(Hash384::decode(bytes)?))
    }
}

/// The original frame is immutable. Only the cursor records how much of it has been consumed.
#[derive(FromBytes, IntoBytes, Immutable, KnownLayout)]
#[repr(C)]
struct FrameHeader {
    prev_tail: Hash384,
    frame_root: Hash384,
}

#[derive(Clone)]
pub struct StoredFrame(pub Arc<Frame>);

impl MemSizeEstimator for StoredFrame {
    #[allow(clippy::arithmetic_side_effects)]
    fn estimate_mem_units(&self) -> usize {
        // Count prev_tail and frame_root as one event-sized unit each.
        self.0.events().len() + 2
    }
}

impl DbEncode for StoredFrame {
    fn encode(&self) -> StoreResult<Vec<u8>> {
        let frame = &self.0;
        let header = FrameHeader { prev_tail: frame.prev_tail(), frame_root: frame.frame_root() };
        Ok([header.as_bytes(), frame.events().as_bytes()].concat())
    }
}

impl DbDecode for StoredFrame {
    fn decode(bytes: &[u8]) -> StoreResult<Self> {
        let (header, payload) =
            FrameHeader::ref_from_prefix(bytes).map_err(|_| StoreError::DataInconsistency("Invalid QuHash frame header".into()))?;
        // The remaining bytes determine the event count. All 256 tag values are valid.
        let events =
            <[Event]>::ref_from_bytes(payload).map_err(|_| StoreError::DataInconsistency("Invalid QuHash frame events".into()))?;
        let frame = Frame::from_storage(header.prev_tail, header.frame_root, events);
        Ok(Self(Arc::new(frame)))
    }
}

/// Point inserts can precede others for the same immutable key in the caller's
/// private batch. A DB read alone misses these. Reject batches whose operations
/// RocksDB cannot enumerate (e.g. a range deletion before a history insert).
pub(crate) fn pending_value(batch: &rocksdb::WriteBatch, key: DbKey) -> StoreResult<Option<Vec<u8>>> {
    #[derive(Default)]
    struct Lookup<'a> {
        key: &'a [u8],
        visited: usize,
        value: Option<Vec<u8>>,
    }
    impl rocksdb::WriteBatchIteratorCf for Lookup<'_> {
        fn put_cf(&mut self, cf: u32, key: &[u8], value: &[u8]) {
            self.visited += 1;
            if cf == 0 && key == self.key {
                self.value = Some(value.to_vec());
            }
        }
        fn delete_cf(&mut self, cf: u32, key: &[u8]) {
            self.visited += 1;
            if cf == 0 && key == self.key {
                self.value = None;
            }
        }
        fn merge_cf(&mut self, _: u32, _: &[u8], _: &[u8]) {}
    }
    let mut lookup = Lookup { key: key.as_ref(), ..Default::default() };
    batch.iterate_cf(&mut lookup);
    if lookup.visited != batch.len() {
        return Err(StoreError::DataInconsistency("incomplete immutable queue batch inspection".into()));
    }
    Ok(lookup.value)
}

use crate::{
    FrameDataStore,
    codec::{FrameKey, FrameSeq, StoredFrame},
};
use kaspa_database::{
    prelude::{CachePolicy, CachedDbAccess, DB, DbEncode, StoreError, StoreResult},
    registry::DatabaseStorePrefixes,
};
use kaspa_quhash::{Frame, Hash384, link_frame};
use rocksdb::WriteBatch;
use std::sync::Arc;

pub struct DbFrameDataStore {
    // TODO(QuHash): Evaluate a const generic for the inline key capacity in CachedDbAccess.
    // A prefixed frame key needs 57 bytes and exceeds DbKey's 36-byte inline buffer.
    access: CachedDbAccess<FrameKey, StoredFrame>,
}

impl DbFrameDataStore {
    pub fn new(db: Arc<DB>, cache_policy: CachePolicy) -> Self {
        Self { access: CachedDbAccess::new(db, cache_policy, DatabaseStorePrefixes::QuHashFrameData.into()) }
    }

    /// Called after successful publication while the write guard is held.
    pub fn invalidate_cache(&self) {
        self.access.invalidate_cache()
    }

    pub fn clear_batch(&self, batch: &mut WriteBatch) -> StoreResult<()> {
        self.access.stage_delete_all(batch)
    }
}

impl FrameDataStore for DbFrameDataStore {
    type Error = StoreError;

    fn frame(&self, seq: u64, tail_hash: Hash384) -> StoreResult<Arc<Frame>> {
        Ok(self.access.read(FrameKey::new(seq, tail_hash))?.0)
    }

    fn insert_batch(&self, batch: &mut WriteBatch, seq: u64, tail_hash: Hash384, frame: Frame) -> StoreResult<()> {
        if tail_hash != link_frame(&frame.prev_tail(), frame.events().len(), &frame.frame_root()) {
            return Err(StoreError::DataInconsistency("QuHash frame tail does not match key".into()));
        }
        let key = FrameKey::new(seq, tail_hash);
        let stored = StoredFrame(Arc::new(frame));
        let previous = match crate::codec::pending_value(batch, kaspa_database::prelude::DbKey::new(self.access.prefix(), key))? {
            Some(bytes) => Some(bytes),
            None if self.access.has(key)? => Some(self.access.read(key)?.encode()?),
            None => None,
        };
        if let Some(bytes) = previous {
            if bytes != stored.encode()? {
                return Err(StoreError::DataInconsistency(format!("conflicting immutable QuHash frame {key}")));
            }
            return Err(StoreError::KeyAlreadyExists(key.to_string()));
        }
        self.access.stage_write(batch, key, stored)
    }

    fn prune_below(&self, batch: &mut WriteBatch, first_seq: u64) -> StoreResult<()> {
        if first_seq == 0 {
            return Ok(());
        }
        // The ordinal leads every frame key, so this covers all forks and retains the entire head frame.
        self.access.stage_delete_range(batch, FrameSeq::from(0)..FrameSeq::from(first_seq))
    }
}

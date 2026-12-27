use crate::{BlockQueueStore, codec::StoredCursor};
use kaspa_database::{
    prelude::{CachePolicy, CachedDbAccess, DB, StoreError, StoreResult},
    registry::DatabaseStorePrefixes,
};
use kaspa_hashes::Hash;
use kaspa_quhash::Cursor;
use rocksdb::WriteBatch;
use std::sync::Arc;

pub struct DbBlockQueueStore {
    access: CachedDbAccess<Hash, StoredCursor>,
}

impl DbBlockQueueStore {
    pub fn new(db: Arc<DB>, cache_policy: CachePolicy) -> Self {
        Self { access: CachedDbAccess::new(db, cache_policy, DatabaseStorePrefixes::QuHashBlockQueue.into()) }
    }

    /// Called after successful publication while the write guard is held.
    pub fn invalidate_cache(&self) {
        self.access.invalidate_cache()
    }

    pub fn clear_batch(&self, batch: &mut WriteBatch) -> StoreResult<()> {
        self.access.stage_delete_all(batch)
    }
}

impl BlockQueueStore for DbBlockQueueStore {
    type Error = StoreError;

    fn block_cursor(&self, block: Hash) -> StoreResult<Cursor> {
        Ok(self.access.read(block)?.0)
    }

    fn insert_batch(&self, batch: &mut WriteBatch, block: Hash, cursor: Cursor) -> StoreResult<()> {
        if self.access.has(block)?
            || crate::codec::pending_value(batch, kaspa_database::prelude::DbKey::new(self.access.prefix(), block))?.is_some()
        {
            return Err(StoreError::HashAlreadyExists(block));
        }
        self.access.stage_write(batch, block, StoredCursor(cursor))
    }

    fn delete_batch(&self, batch: &mut WriteBatch, block: Hash) -> StoreResult<()> {
        self.access.stage_delete(batch, block)
    }
}

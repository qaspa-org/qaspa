use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

use kaspa_database::prelude::CachePolicy;
use kaspa_database::prelude::DB;
use kaspa_database::prelude::StoreResult;
use kaspa_database::prelude::StoreResultExt;
use kaspa_database::prelude::{BatchDbWriter, CachedDbItem};
use kaspa_database::registry::DatabaseStorePrefixes;
use kaspa_hashes::Hash;
use rocksdb::WriteBatch;

use super::utxo_set::DbUtxoSetStore;

/// Notifications are process-local, so their reset fence needs no persistent format.
/// Distinct instances also fence late notifications from a retired staging consensus.
static NEXT_UTXO_SET_GENERATION: AtomicU64 = AtomicU64::new(1);

fn next_utxo_set_generation() -> u64 {
    NEXT_UTXO_SET_GENERATION
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |generation| generation.checked_add(1))
        .expect("process-local UTXO-state generation exhausted")
}

/// Used in order to group stores related to the pruning point utxoset under a single lock
pub struct PruningMetaStores {
    pub utxo_set: DbUtxoSetStore,
    utxoset_position_access: CachedDbItem<Hash>,
    utxoset_stable_flag_access: CachedDbItem<bool>,
    body_missing_anticone_blocks: CachedDbItem<Vec<Hash>>,
    utxo_set_generation: u64,
}

impl PruningMetaStores {
    pub fn new(db: Arc<DB>, utxoset_cache_policy: CachePolicy) -> Self {
        Self {
            utxo_set: DbUtxoSetStore::new(db.clone(), utxoset_cache_policy, DatabaseStorePrefixes::PruningUtxoset.into()),
            utxoset_position_access: CachedDbItem::new(db.clone(), DatabaseStorePrefixes::PruningUtxosetPosition.into()),
            utxoset_stable_flag_access: CachedDbItem::new(db.clone(), DatabaseStorePrefixes::PruningUtxosetSyncFlag.into()),
            body_missing_anticone_blocks: CachedDbItem::new(db.clone(), DatabaseStorePrefixes::BodyMissingAnticone.into()),
            utxo_set_generation: next_utxo_set_generation(),
        }
    }

    /// Represents the exact point of the current pruning point utxoset. Used in order to safely
    /// progress the pruning point utxoset in batches and to allow recovery if the process crashes
    /// during the pruning point utxoset movement
    pub fn utxoset_position(&self) -> StoreResult<Hash> {
        self.utxoset_position_access.read()
    }

    pub fn set_utxoset_position(&mut self, batch: &mut WriteBatch, pruning_utxoset_position: Hash) -> StoreResult<()> {
        self.utxoset_position_access.write(BatchDbWriter::new(batch), &pruning_utxoset_position)
    }

    /// Flip the sync flag in the same batch as your other writes
    pub fn set_pruning_utxoset_stable_flag(&mut self, batch: &mut WriteBatch, stable: bool) -> StoreResult<()> {
        self.utxoset_stable_flag_access.write(BatchDbWriter::new(batch), &stable)?;
        if !stable {
            // Callers already hold the metadata write guard, which excludes every
            // virtual resolve through its final notification. Repeated reset steps
            // may advance this fence again while virtual processing remains stopped.
            self.utxo_set_generation = next_utxo_set_generation();
        }
        Ok(())
    }

    pub(crate) fn stage_import(&self, batch: &mut WriteBatch, missing: &[Hash]) -> StoreResult<()> {
        self.utxoset_stable_flag_access.write_without_cache(BatchDbWriter::new(batch), &false)?;
        self.body_missing_anticone_blocks.write_without_cache(BatchDbWriter::new(batch), &missing.to_vec())
    }

    pub(crate) fn import_committed(&mut self, missing: Vec<Hash>) {
        self.utxoset_stable_flag_access.cache_committed(false);
        self.body_missing_anticone_blocks.cache_committed(missing);
        self.utxo_set_generation = next_utxo_set_generation();
    }

    /// Couple a durable position or stability transition to its data batch.
    /// The metadata write guard must be held until cache publication.
    pub(crate) fn commit_position(&mut self, db: &DB, mut batch: WriteBatch, point: Hash) -> StoreResult<()> {
        self.utxoset_position_access.write_without_cache(BatchDbWriter::new(&mut batch), &point)?;
        db.write(batch)?;
        self.utxoset_position_access.cache_committed(point);
        Ok(())
    }

    pub(crate) fn publish_import(&mut self, db: &DB, mut batch: WriteBatch) -> StoreResult<()> {
        self.utxoset_stable_flag_access.write_without_cache(BatchDbWriter::new(&mut batch), &true)?;
        db.write(batch)?;
        self.utxoset_stable_flag_access.cache_committed(true);
        Ok(())
    }

    pub(crate) fn try_stable(&self) -> StoreResult<bool> {
        self.utxoset_stable_flag_access.read()
    }

    pub fn utxo_set_generation(&self) -> u64 {
        self.utxo_set_generation
    }

    /// Read the flag; default to true if missing - this is important because a node upgrading should have this value true
    /// as all non staging consensuses had a stable utxoset previously
    pub fn pruning_utxoset_stable_flag(&self) -> bool {
        self.utxoset_stable_flag_access.read().optional().unwrap().unwrap_or(true)
    }

    /// Represents blocks in the anticone of the current pruning point which may lack a block body
    /// These blocks need to be kept track of as they require trusted validation,
    /// so that downloading of further blocks on top of them could resume
    pub fn set_body_missing_anticone(&mut self, batch: &mut WriteBatch, body_missing_anticone: Vec<Hash>) -> StoreResult<()> {
        self.body_missing_anticone_blocks.write(BatchDbWriter::new(batch), &body_missing_anticone)
    }

    /// Default to empty if missing - this is important because a node upgrading should have this value empty
    /// since all non staging consensuses had no missing body anticone previously
    pub fn get_body_missing_anticone(&self) -> Vec<Hash> {
        self.body_missing_anticone_blocks.read().optional().unwrap().unwrap_or(vec![])
    }

    // check if there are any body missing blocks remaining in the anticone of the current pruning point
    pub fn is_anticone_fully_synced(&self) -> bool {
        self.get_body_missing_anticone().is_empty()
    }

    pub fn is_in_transitional_ibd_state(&self) -> bool {
        !self.is_anticone_fully_synced() || !self.pruning_utxoset_stable_flag()
    }
}

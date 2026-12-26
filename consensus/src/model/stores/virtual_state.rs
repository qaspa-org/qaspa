use std::ops::Deref;
use std::sync::Arc;

use arc_swap::ArcSwap;
use kaspa_consensus_core::api::stats::VirtualStateStats;
use kaspa_consensus_core::{
    BlockHashMap, BlockHashSet, HashMapCustomHasher, block::VirtualStateApproxId, coinbase::BlockRewardData,
    config::genesis::GenesisBlock, tx::TransactionId, utxo::utxo_diff::UtxoDiff,
};
use kaspa_database::prelude::{BatchDbWriter, CachedDbItem, StoreResultExt};
use kaspa_database::prelude::{CachePolicy, StoreResult};
use kaspa_database::prelude::{DB, StoreError};
use kaspa_database::registry::DatabaseStorePrefixes;
use kaspa_hashes::Hash;
use kaspa_muhash::MuHash;
use rocksdb::WriteBatch;
use serde::{Deserialize, Serialize};

use super::ghostdag::GhostdagData;
use super::utxo_set::DbUtxoSetStore;

#[derive(Clone, Serialize, Deserialize, Default)]
pub struct VirtualState {
    pub parents: Vec<Hash>,
    pub ghostdag_data: GhostdagData,
    pub daa_score: u64,
    pub bits: u32,
    pub past_median_time: u64,
    pub multiset: MuHash,
    pub utxo_diff: UtxoDiff, // This is the UTXO diff from the selected tip to the virtual. i.e., if this diff is applied on the past UTXO of the selected tip, we'll get the virtual UTXO set.
    pub accepted_tx_ids: Vec<TransactionId>, // TODO: consider saving `accepted_id_merkle_root` directly
    pub mergeset_rewards: BlockHashMap<BlockRewardData>,
    pub mergeset_non_daa: BlockHashSet,
}

impl VirtualState {
    pub fn new(
        parents: Vec<Hash>,
        daa_score: u64,
        bits: u32,
        past_median_time: u64,
        multiset: MuHash,
        utxo_diff: UtxoDiff,
        accepted_tx_ids: Vec<TransactionId>,
        mergeset_rewards: BlockHashMap<BlockRewardData>,
        mergeset_non_daa: BlockHashSet,
        ghostdag_data: GhostdagData,
    ) -> Self {
        Self {
            parents,
            ghostdag_data,
            daa_score,
            bits,
            past_median_time,
            multiset,
            utxo_diff,
            accepted_tx_ids,
            mergeset_rewards,
            mergeset_non_daa,
        }
    }

    pub fn from_genesis(genesis: &GenesisBlock, ghostdag_data: GhostdagData) -> Self {
        Self {
            parents: vec![genesis.hash],
            ghostdag_data,
            daa_score: genesis.daa_score,
            bits: genesis.bits,
            past_median_time: genesis.timestamp,
            multiset: MuHash::new(),
            utxo_diff: UtxoDiff::default(), // Virtual diff is initially empty since genesis receives no reward
            accepted_tx_ids: genesis.build_genesis_transactions().into_iter().map(|tx| tx.id()).collect(),
            mergeset_rewards: BlockHashMap::new(),
            mergeset_non_daa: BlockHashSet::from_iter(std::iter::once(genesis.hash)),
        }
    }

    pub fn to_virtual_state_approx_id(&self) -> VirtualStateApproxId {
        VirtualStateApproxId::new(self.daa_score, self.ghostdag_data.blue_work, self.ghostdag_data.selected_parent)
    }
}

impl From<&VirtualState> for VirtualStateStats {
    fn from(state: &VirtualState) -> Self {
        Self {
            num_parents: state.parents.len() as u32,
            daa_score: state.daa_score,
            bits: state.bits,
            past_median_time: state.past_median_time,
        }
    }
}

/// Represents the "last known good" virtual state. To be used by any logic which does not want to wait
/// for a possible virtual state write to complete but can rather settle with the last known state
#[derive(Clone, Default)]
pub struct LkgVirtualState {
    inner: Arc<ArcSwap<VirtualState>>,
}

/// Guard for accessing the last known good virtual state (lock-free)
/// It's a simple newtype over arc_swap::Guard just to avoid explicit dependency
pub struct LkgVirtualStateGuard(arc_swap::Guard<Arc<VirtualState>>);

impl Deref for LkgVirtualStateGuard {
    type Target = Arc<VirtualState>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl LkgVirtualState {
    /// Provides a temporary borrow to the last known good virtual state.
    pub fn load(&self) -> LkgVirtualStateGuard {
        LkgVirtualStateGuard(self.inner.load())
    }

    /// Loads the last known good virtual state.
    pub fn load_full(&self) -> Arc<VirtualState> {
        self.inner.load_full()
    }

    // Kept private in order to make sure it is only updated by DbVirtualStateStore
    fn store(&self, virtual_state: Arc<VirtualState>) {
        self.inner.store(virtual_state)
    }
}

/// Used in order to group virtual related stores under a single lock
pub struct VirtualStores {
    pub state: DbVirtualStateStore,
    pub utxo_set: DbUtxoSetStore,
}

impl VirtualStores {
    pub fn new(db: Arc<DB>, lkg_virtual_state: LkgVirtualState, utxoset_cache_policy: CachePolicy) -> Self {
        Self {
            state: DbVirtualStateStore::new(db.clone(), lkg_virtual_state),
            utxo_set: DbUtxoSetStore::new(db, utxoset_cache_policy, DatabaseStorePrefixes::VirtualUtxoset.into()),
        }
    }
}

/// Reader API for `VirtualStateStore`.
pub trait VirtualStateStoreReader {
    fn get(&self) -> StoreResult<Arc<VirtualState>>;
}

pub trait VirtualStateStore: VirtualStateStoreReader {
    fn set(&mut self, state: Arc<VirtualState>) -> StoreResult<()>;
}

/// A DB + cache implementation of `VirtualStateStore` trait
#[derive(Clone)]
pub struct DbVirtualStateStore {
    db: Arc<DB>,
    access: CachedDbItem<Arc<VirtualState>>,
    /// The "last known good" virtual state
    lkg_virtual_state: LkgVirtualState,
}

impl DbVirtualStateStore {
    pub fn new(db: Arc<DB>, lkg_virtual_state: LkgVirtualState) -> Self {
        let access = CachedDbItem::new(db.clone(), DatabaseStorePrefixes::VirtualState.into());
        lkg_virtual_state.store(access.read().optional().unwrap().unwrap_or_default());
        Self { db, access, lkg_virtual_state }
    }

    pub fn clone_with_new_cache(&self) -> Self {
        let mut access = CachedDbItem::new(self.db.clone(), DatabaseStorePrefixes::VirtualState.into());
        if let Some(state) = self.get().optional().unwrap() {
            access.cache_committed(state);
        }
        // Cloning a reader is not a new publication event and must not roll the shared LKG back.
        Self { db: self.db.clone(), access, lkg_virtual_state: self.lkg_virtual_state.clone() }
    }

    pub fn is_initialized(&self) -> StoreResult<bool> {
        match self.access.read() {
            Ok(_) => Ok(true),
            Err(StoreError::KeyNotFound(_)) => Ok(false),
            Err(e) => Err(e),
        }
    }

    fn stage_batch(&self, batch: &mut WriteBatch, state: &Arc<VirtualState>) -> StoreResult<()> {
        self.access.write_without_cache(BatchDbWriter::new(batch), state)
    }

    /// Commits the state together with the caller's related changes, then publishes it to readers.
    /// The caller keeps the virtual-store write lock across this operation. On failure, neither
    /// the shared state cache nor the lock-free LKG view advances. Other stores in the batch keep
    /// their own failure policy; this does not provide rollback for their caches.
    pub fn commit_batch(&mut self, mut batch: WriteBatch, state: Arc<VirtualState>) -> StoreResult<()> {
        self.stage_batch(&mut batch, &state)?;
        self.db.write(batch)?;
        self.access.cache_committed(state.clone());
        self.lkg_virtual_state.store(state);
        Ok(())
    }
}

impl VirtualStateStoreReader for DbVirtualStateStore {
    fn get(&self) -> StoreResult<Arc<VirtualState>> {
        self.access.read()
    }
}

impl VirtualStateStore for DbVirtualStateStore {
    fn set(&mut self, state: Arc<VirtualState>) -> StoreResult<()> {
        self.commit_batch(WriteBatch::default(), state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kaspa_database::{create_temp_db, prelude::ConnBuilder, utils::get_kaspa_tempdir};

    fn state(daa_score: u64) -> Arc<VirtualState> {
        Arc::new(VirtualState { parents: vec![daa_score.into()], daa_score, ..VirtualState::default() })
    }

    fn persisted_state(db: &Arc<DB>) -> Arc<VirtualState> {
        CachedDbItem::<Arc<VirtualState>>::new(db.clone(), DatabaseStorePrefixes::VirtualState.into()).read().unwrap()
    }

    #[test]
    fn staged_virtual_state_is_invisible_until_the_related_batch_commits() {
        let (_lifetime, db) = create_temp_db!(ConnBuilder::default().with_files_limit(10));
        let lkg = LkgVirtualState::default();
        let mut store = DbVirtualStateStore::new(db.clone(), lkg.clone());
        store.set(state(1)).unwrap();
        let reader = store.clone(); // This reader shares the cached item without taking the store's writer lock.
        let marker = b"virtual-state-publication-test";

        let mut discarded = WriteBatch::default();
        discarded.put(marker, [2]);
        store.stage_batch(&mut discarded, &state(2)).unwrap();
        assert_eq!(reader.get().unwrap().daa_score, 1);
        assert_eq!(lkg.load().daa_score, 1);
        assert_eq!(persisted_state(&db).daa_score, 1);
        assert!(db.get(marker).unwrap().is_none());
        drop(discarded);

        let mut committed = WriteBatch::default();
        committed.put(marker, [3]);
        store.commit_batch(committed, state(3)).unwrap();
        assert_eq!(reader.get().unwrap().daa_score, 3);
        assert_eq!(lkg.load().daa_score, 3);
        assert_eq!(persisted_state(&db).daa_score, 3);
        assert_eq!(db.get(marker).unwrap().unwrap(), vec![3]);
    }

    #[test]
    fn discarded_initial_state_does_not_initialize_the_store() {
        let (_lifetime, db) = create_temp_db!(ConnBuilder::default().with_files_limit(10));
        let lkg = LkgVirtualState::default();
        let store = DbVirtualStateStore::new(db, lkg.clone());
        let mut discarded = WriteBatch::default();
        store.stage_batch(&mut discarded, &state(1)).unwrap();
        drop(discarded);

        assert!(!store.is_initialized().unwrap());
        assert!(matches!(store.get(), Err(StoreError::KeyNotFound(_))));
        assert_eq!(lkg.load().daa_score, 0);
    }

    #[test]
    fn read_only_write_failures_preserve_the_reopened_state_and_both_views() {
        let directory = get_kaspa_tempdir().expect("failed to create test directory");
        let path = directory.path().to_owned();
        {
            let db = ConnBuilder::default().with_files_limit(10).with_db_path(path.clone()).build().unwrap();
            let mut store = DbVirtualStateStore::new(db, LkgVirtualState::default());
            store.set(state(1)).unwrap();
        }

        // A supported read-only RocksDB open gives a real rejected-write boundary, without
        // modifying files underneath an open database or inventing a successful fake commit.
        let inner =
            rocksdb::DBWithThreadMode::<rocksdb::MultiThreaded>::open_for_read_only(&rocksdb::Options::default(), &path, false)
                .unwrap();
        let db = Arc::new(DB::new(inner, kaspa_utils::fd_budget::acquire_guard(10).unwrap()));
        let lkg = LkgVirtualState::default();
        let mut store = DbVirtualStateStore::new(db.clone(), lkg.clone());
        let reader = store.clone();
        assert_eq!(lkg.load().daa_score, 1);

        assert!(matches!(store.set(state(2)), Err(StoreError::DbError(_))));
        assert_eq!(reader.get().unwrap().daa_score, 1);
        assert_eq!(lkg.load().daa_score, 1);

        let marker = b"virtual-state-publication-test";
        let mut batch = WriteBatch::default();
        batch.put(marker, [3]);
        assert!(matches!(store.commit_batch(batch, state(3)), Err(StoreError::DbError(_))));
        assert_eq!(reader.get().unwrap().daa_score, 1);
        assert_eq!(lkg.load().daa_score, 1);
        assert_eq!(persisted_state(&db).daa_score, 1);
        assert!(db.get(marker).unwrap().is_none());
    }
}

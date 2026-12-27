use std::ops::Deref;
use std::sync::Arc;

use super::quhash::SpendSetStore;
use arc_swap::ArcSwap;
use bincode::Options;
use kaspa_consensus_core::api::stats::VirtualStateStats;
use kaspa_consensus_core::{
    BlockHashMap, BlockHashSet, HashMapCustomHasher, block::VirtualStateApproxId, coinbase::BlockRewardData,
    config::genesis::GenesisBlock, tx::TransactionId, utxo::utxo_diff::UtxoDiff,
};
use kaspa_database::prelude::{CachePolicy, StoreResult};
use kaspa_database::prelude::{CachedDbItem, StoreResultExt};
use kaspa_database::prelude::{DB, StoreError};
use kaspa_database::registry::DatabaseStorePrefixes;
use kaspa_hashes::Hash;
use kaspa_muhash::MuHash;
use kaspa_quhash::Cursor;
use rocksdb::WriteBatch;
use serde::{Deserialize, Serialize};

use super::ghostdag::GhostdagData;
use super::utxo_set::DbUtxoSetStore;

/// Virtual keeps MuHash unnormalized until template construction. For QuHash
/// it only needs the root, since the next transition starts at the sink.
/// Variant order fixes the database tags (MuHash = 0, QuHash = 1).
#[derive(Clone, Serialize, Deserialize)]
#[allow(clippy::large_enum_variant)] // Keep MuHash inline as it was in VirtualState.
pub enum UtxoCommitment {
    MuHash(MuHash),
    QuHash(Hash),
}

impl UtxoCommitment {
    pub fn genesis(quhash: bool) -> Self {
        if quhash { Self::QuHash(Cursor::initial().commitment()) } else { Self::MuHash(MuHash::new()) }
    }

    pub fn hash(&self) -> Hash {
        match self {
            Self::MuHash(multiset) => multiset.clone().finalize(),
            Self::QuHash(hash) => *hash,
        }
    }
}

impl Default for UtxoCommitment {
    fn default() -> Self {
        Self::MuHash(MuHash::new())
    }
}

/// The legacy record has a bare MuHash at offset field six. Only candidate
/// rows carry the tagged commitment and a versioned envelope.
pub type VirtualState = VirtualStateRecord<UtxoCommitment>;

#[derive(Clone, Serialize, Deserialize, Default)]
pub struct VirtualStateRecord<C> {
    pub parents: Vec<Hash>,
    pub ghostdag_data: GhostdagData,
    pub daa_score: u64,
    pub bits: u32,
    pub past_median_time: u64,
    pub utxo_commitment: C,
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
        utxo_commitment: UtxoCommitment,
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
            utxo_commitment,
            utxo_diff,
            accepted_tx_ids,
            mergeset_rewards,
            mergeset_non_daa,
        }
    }

    pub fn from_genesis(genesis: &GenesisBlock, ghostdag_data: GhostdagData, quhash: bool) -> Self {
        Self {
            parents: vec![genesis.hash],
            ghostdag_data,
            daa_score: genesis.daa_score,
            bits: genesis.bits,
            past_median_time: genesis.timestamp,
            utxo_commitment: UtxoCommitment::genesis(quhash),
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
    pub spend_set_store: SpendSetStore,
}

impl VirtualStores {
    pub fn new(db: Arc<DB>, lkg_virtual_state: LkgVirtualState, utxoset_cache_policy: CachePolicy) -> Self {
        Self::for_profile(db, lkg_virtual_state, utxoset_cache_policy, false)
    }

    pub(crate) fn for_profile(
        db: Arc<DB>,
        lkg_virtual_state: LkgVirtualState,
        utxoset_cache_policy: CachePolicy,
        quhash: bool,
    ) -> Self {
        if quhash {
            assert!(db.cf_handle(SpendSetStore::CF_NAME).is_some(), "missing QuHash spend family");
        }
        Self {
            state: DbVirtualStateStore::open(db.clone(), lkg_virtual_state, quhash).expect("invalid virtual state"),
            spend_set_store: SpendSetStore::new(db.clone()),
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
    quhash: bool,
    /// The "last known good" virtual state
    lkg_virtual_state: LkgVirtualState,
}

const QUHASH_TAG: [u8; 4] = *b"QVS\x01";

impl DbVirtualStateStore {
    pub fn new(db: Arc<DB>, lkg_virtual_state: LkgVirtualState) -> Self {
        Self::open(db, lkg_virtual_state, false).expect("invalid legacy virtual state")
    }

    pub(crate) fn open(db: Arc<DB>, lkg_virtual_state: LkgVirtualState, quhash: bool) -> StoreResult<Self> {
        let key = if quhash { DatabaseStorePrefixes::QuHashVirtualState } else { DatabaseStorePrefixes::VirtualState };
        let access = CachedDbItem::new(db.clone(), key.into());
        let store = Self { db, access, lkg_virtual_state, quhash };
        if let Some(state) = store.load_initial().optional()? {
            store.lkg_virtual_state.store(state);
        } else if quhash {
            store
                .lkg_virtual_state
                .store(Arc::new(VirtualState { utxo_commitment: UtxoCommitment::genesis(true), ..Default::default() }));
        }
        Ok(store)
    }

    pub fn is_quhash(&self) -> bool {
        self.quhash
    }

    pub fn clone_with_new_cache(&self) -> Self {
        // There is only one mutable item. Sharing its committed view avoids stale
        // aliases, and constructing a reader must never roll the shared LKG back.
        self.clone()
    }

    pub fn is_initialized(&self) -> StoreResult<bool> {
        Ok(self.get().optional()?.is_some())
    }

    fn stage_batch(&self, batch: &mut WriteBatch, state: &Arc<VirtualState>) -> StoreResult<()> {
        match (&state.utxo_commitment, self.quhash) {
            (UtxoCommitment::MuHash(multiset), false) => {
                // This tuple preserves the untagged field order under the original key.
                let row = (
                    &state.parents,
                    &state.ghostdag_data,
                    state.daa_score,
                    state.bits,
                    state.past_median_time,
                    multiset,
                    &state.utxo_diff,
                    &state.accepted_tx_ids,
                    &state.mergeset_rewards,
                    &state.mergeset_non_daa,
                );
                batch.put(DatabaseStorePrefixes::VirtualState.as_ref(), bincode::serialize(&row)?);
            }
            (UtxoCommitment::QuHash(_), true) => {
                batch.put(DatabaseStorePrefixes::QuHashVirtualState.as_ref(), bincode::serialize(&(QUHASH_TAG, state))?);
            }
            _ => return Err(StoreError::DataInconsistency("virtual commitment mode mismatch".into())),
        }
        Ok(())
    }

    pub fn commit_batch(&mut self, batch: WriteBatch, state: Arc<VirtualState>) -> StoreResult<()> {
        self.commit_batch_after(batch, state, || {})
    }

    /// Stage all related rows under their write guards. A successful DB write
    /// precedes infallible cache invalidation, then shared state and LKG publication.
    pub fn commit_batch_after(
        &mut self,
        mut batch: WriteBatch,
        state: Arc<VirtualState>,
        invalidate: impl FnOnce(),
    ) -> StoreResult<()> {
        self.stage_batch(&mut batch, &state)?;
        self.db.write(batch)?;
        invalidate();
        self.access.cache_committed(state.clone());
        self.lkg_virtual_state.store(state);
        Ok(())
    }

    fn load_initial(&self) -> StoreResult<Arc<VirtualState>> {
        self.access.read_with(|bytes| {
            if self.quhash {
                let bytes = bytes
                    .strip_prefix(&QUHASH_TAG)
                    .ok_or_else(|| StoreError::DataInconsistency("unknown QuHash virtual row".into()))?;
                let state: VirtualState = bincode::DefaultOptions::new()
                    .with_fixint_encoding()
                    .with_limit(bytes.len() as u64)
                    .reject_trailing_bytes()
                    .deserialize(bytes)?;
                if !matches!(state.utxo_commitment, UtxoCommitment::QuHash(_)) {
                    return Err(StoreError::DataInconsistency("expected QuHash virtual commitment".into()));
                }
                Ok(Arc::new(state))
            } else {
                let row: VirtualStateRecord<MuHash> = bincode::deserialize(bytes)?;
                Ok(Arc::new(VirtualState::new(
                    row.parents,
                    row.daa_score,
                    row.bits,
                    row.past_median_time,
                    UtxoCommitment::MuHash(row.utxo_commitment),
                    row.utxo_diff,
                    row.accepted_tx_ids,
                    row.mergeset_rewards,
                    row.mergeset_non_daa,
                    row.ghostdag_data,
                )))
            }
        })
    }
}

impl VirtualStateStoreReader for DbVirtualStateStore {
    fn get(&self) -> StoreResult<Arc<VirtualState>> {
        self.access.read_committed()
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
        DbVirtualStateStore::new(db.clone(), LkgVirtualState::default()).get().unwrap()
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
    fn candidate(daa_score: u64) -> Arc<VirtualState> {
        Arc::new(VirtualState { utxo_commitment: UtxoCommitment::QuHash(daa_score.into()), ..state(daa_score).as_ref().clone() })
    }

    #[test]
    fn old_virtual_bytes_are_unchanged_and_corrupt_candidate_never_falls_back() {
        let (_lifetime, db) = create_temp_db!(ConnBuilder::default().with_files_limit(10));
        let mut old = DbVirtualStateStore::new(db.clone(), LkgVirtualState::default());
        old.set(state(7)).unwrap();
        let expected =
            bincode::serialize(&VirtualStateRecord::<MuHash> { parents: vec![7.into()], daa_score: 7, ..Default::default() }).unwrap();
        assert_eq!(db.get([28]).unwrap().unwrap(), expected);
        assert!(old.set(candidate(1)).is_err());
        let open = || DbVirtualStateStore::open(db.clone(), LkgVirtualState::default(), true);
        assert!(!open().unwrap().is_initialized().unwrap());
        let mut store = open().unwrap();
        store.set(candidate(8)).unwrap();
        let valid = db.get([85]).unwrap().unwrap();
        assert!(valid.starts_with(b"QVS\x01"));
        assert!(store.set(state(9)).is_err());
        assert_eq!(open().unwrap().get().unwrap().daa_score, 8);
        let mut extra = valid.clone();
        extra.push(0);
        let wrong = bincode::serialize(&(*b"QVS\x01", state(9))).unwrap();
        for invalid in [expected.clone(), valid[..valid.len() - 1].to_vec(), extra, wrong, b"QVS\x02".to_vec()] {
            db.put([85], &invalid).unwrap();
            assert!(open().is_err());
            assert_eq!(db.get([85]).unwrap().unwrap(), invalid);
            assert_eq!(db.get([28]).unwrap().unwrap(), expected);
        }
    }

    #[test]
    fn candidate_related_rows_publish_together_only_after_a_successful_write() {
        use super::super::{
            selected_chain::{DbSelectedChainStore, SelectedChainStoreReader},
            utxo_set::UtxoSetStoreReader,
        };
        use kaspa_consensus_core::tx::{TransactionOutpoint, UtxoEntry};
        use kaspa_quhash::{Hash384, SpendDiff};
        use kaspa_quhash_store::{ActiveFrameStore, ActiveFrameStoreReader, DbActiveFrameStore, SpendSetStore as _};
        const READ_BACK: &str = "QASPA_TEST_Q2_READ_COMMITTED";
        let dir = get_kaspa_tempdir().expect("failed to create test directory");
        let child_path = std::env::var_os(READ_BACK).map(std::path::PathBuf::from);
        let builder = || {
            ConnBuilder::default()
                .with_db_path(child_path.as_deref().unwrap_or_else(|| dir.path()).to_owned())
                .with_files_limit(10)
                .with_column_family(SpendSetStore::CF_NAME, SpendSetStore::configure_cf)
        };
        let record = TransactionOutpoint::new(1.into(), 0);
        let digest = |value: u8| Hash384::from_bytes([value; 48]);
        let check = |stores: &VirtualStores, active: &DbActiveFrameStore, chain: &DbSelectedChainStore, value: u8| {
            let state = stores.state.get().unwrap();
            assert_eq!(state.daa_score, u64::from(value));
            assert_eq!(state.utxo_commitment.hash(), Hash::from_u64_word(value.into()));
            assert_eq!(stores.state.lkg_virtual_state.load().daa_score, state.daa_score);
            assert_eq!(stores.utxo_set.get(&record).unwrap().amount, state.daa_score);
            assert_eq!(active.active_tail(0).unwrap(), digest(value));
            assert_eq!(chain.get_tip().unwrap(), (0, Hash::from_u64_word(value.into())));
            assert_eq!(stores.spend_set_store.is_spent(&digest(2)).unwrap(), value == 2);
        };
        let disk = |db: &Arc<DB>, expected| {
            let stores = VirtualStores::for_profile(db.clone(), LkgVirtualState::default(), CachePolicy::Empty, true);
            let active = DbActiveFrameStore::new(db.clone(), CachePolicy::Empty);
            let chain = DbSelectedChainStore::new(db.clone(), CachePolicy::Empty);
            check(&stores, &active, &chain, expected);
        };
        if child_path.is_some() {
            let expected = std::env::var("QASPA_TEST_Q2_EXPECTED").unwrap().parse::<u8>().unwrap();
            disk(&builder().build_readonly().unwrap(), expected);
            println!("verified snapshot {expected}");
            return;
        }
        let reopen = |expected: u8| {
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    concat!(module_path!(), "::candidate_related_rows_publish_together_only_after_a_successful_write")
                        .split_once("::")
                        .unwrap()
                        .1,
                    "--nocapture",
                ])
                .env(READ_BACK, dir.path())
                .env("QASPA_TEST_Q2_EXPECTED", expected.to_string())
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
            assert!(String::from_utf8_lossy(&output.stdout).contains(&format!("verified snapshot {expected}")), "{output:?}");
        };
        let attempt = |db: Arc<DB>, value: u8, readonly: bool, discard: bool| {
            let mut stores = VirtualStores::for_profile(db.clone(), LkgVirtualState::default(), CachePolicy::Count(4), true);
            let mut active = DbActiveFrameStore::new(db.clone(), CachePolicy::Count(4));
            let chain = DbSelectedChainStore::new(db.clone(), CachePolicy::Count(4));
            let reader = stores.state.clone_with_new_cache();
            if value == 2 {
                check(&stores, &active, &chain, 1);
            }
            let mut batch = WriteBatch::default();
            let score = u64::from(value);
            chain.stage_init_with_pruning_point(&mut batch, score.into()).unwrap();
            stores
                .utxo_set
                .write_many_batch(&mut batch, [(record, UtxoEntry { amount: score, ..Default::default() })].iter())
                .unwrap();
            active.apply_changes(&mut batch, 0..1, &[digest(value)]).unwrap();
            stores
                .spend_set_store
                .apply_spends(&mut batch, SpendDiff { added: [digest(value)].into_iter().collect(), ..Default::default() })
                .unwrap();
            if value == 2 {
                check(&stores, &active, &chain, 1);
                disk(&db, 1);
            }
            if discard {
                stores.state.stage_batch(&mut batch, &candidate(score)).unwrap();
                drop(batch);
                check(&stores, &active, &chain, 1);
                assert_eq!(reader.get().unwrap().daa_score, 1);
                disk(&db, 1);
                return;
            }
            let outcome = stores.state.commit_batch_after(batch, candidate(score), || {
                assert!(!readonly);
                if value == 2 {
                    assert_eq!(reader.get().unwrap().daa_score, 1);
                } else {
                    assert!(!reader.is_initialized().unwrap());
                }
                stores.utxo_set.invalidate_cache();
                active.invalidate_cache();
                chain.invalidate_cache();
            });
            if readonly {
                assert!(matches!(outcome, Err(StoreError::DbError(_))));
            } else {
                outcome.unwrap();
            }
            let expected = if readonly { 1 } else { value };
            check(&stores, &active, &chain, expected);
            assert_eq!(reader.get().unwrap().daa_score, u64::from(expected));
            disk(&db, expected);
        };
        attempt(builder().with_create_missing_column_families(true).build().unwrap(), 1, false, false);
        attempt(builder().with_create_if_missing(false).build().unwrap(), 2, false, true);
        reopen(1);
        attempt(builder().build_readonly().unwrap(), 2, true, false);
        reopen(1);
        attempt(builder().with_create_if_missing(false).build().unwrap(), 2, false, false);
        reopen(2);
    }
}

use crate::{
    IDENT,
    api::UtxoIndexApi,
    errors::{UtxoIndexError, UtxoIndexResult},
    model::{CirculatingSupply, UtxoChanges, UtxoSetByScriptPublicKey},
    stores::store_manager::Store,
    update_container::UtxoIndexChanges,
};
use kaspa_consensus_core::{
    BlockHashSet,
    tx::{ScriptPublicKey, ScriptPublicKeyVersion, ScriptPublicKeys, TransactionOutpoint},
    utxo::utxo_diff::UtxoDiff,
};
use kaspa_consensusmanager::{ConsensusManager, ConsensusResetHandler};
use kaspa_core::{info, trace};
use kaspa_database::prelude::{DB, StoreError, StoreResult};
use kaspa_hashes::Hash;
use kaspa_index_core::indexed_utxos::{BalanceByScriptPublicKey, CompactUtxoEntry};
use kaspa_utils::arc::ArcExtensions;
use parking_lot::RwLock;
use std::{
    fmt::Debug,
    sync::{Arc, Weak},
};

const RESYNC_CHUNK_SIZE: usize = 2048; // Increased from 1k (used in go-kaspad), for quicker resets, while still having a low memory footprint.

/// UtxoIndex indexes `CompactUtxoEntryCollections` by [`ScriptPublicKey`](kaspa_consensus_core::tx::ScriptPublicKey),
/// commits them to its owns store, and emits changes.
/// Note: The UtxoIndex struct by itself is not thread safe, only correct usage of the supplied RwLock via `new` makes it so.
/// please follow guidelines found in the comments under `utxoindex::core::api::UtxoIndexApi` for proper thread safety.
pub struct UtxoIndex {
    consensus_manager: Arc<ConsensusManager>,
    store: Store,
    /// A runtime value holding a monotonic supply value. Used to prevent supply fluctuations due
    /// to the single round gap between fee deduction and its payment to miners
    monotonic_circulating_supply: CirculatingSupply,
    /// Bound only after a complete rebuild (or a verified startup reuse). No queue survives restart.
    utxo_set_generation: Option<u64>,
}

impl UtxoIndex {
    fn ensure_ready(&self) -> StoreResult<()> {
        let consensus = self.consensus_manager.consensus();
        let session = consensus.unguarded_session_blocking();
        if !session.is_pruning_utxoset_stable() || self.utxo_set_generation != Some(session.utxo_set_generation()) {
            return Err(StoreError::DataInconsistency("UTXO index reset in progress".into()));
        }
        Ok(())
    }

    /// Creates a new [`UtxoIndex`] within a [`RwLock`]
    pub fn new(consensus_manager: Arc<ConsensusManager>, db: Arc<DB>) -> UtxoIndexResult<Arc<RwLock<Self>>> {
        let generation = consensus_manager.consensus().unguarded_session_blocking().utxo_set_generation();
        let mut utxoindex = Self {
            consensus_manager: consensus_manager.clone(),
            store: Store::new(db),
            monotonic_circulating_supply: 0,
            utxo_set_generation: None,
        };
        if utxoindex.is_synced()? {
            utxoindex.monotonic_circulating_supply = utxoindex.store.get_circulating_supply()?;
            if generation != consensus_manager.consensus().unguarded_session_blocking().utxo_set_generation() {
                return Err(StoreError::DataInconsistency("consensus changed during UTXO-index initialization".into()).into());
            }
            utxoindex.utxo_set_generation = Some(generation);
        } else if consensus_manager.consensus().unguarded_session_blocking().is_pruning_utxoset_stable() {
            utxoindex.resync()?;
        }
        // A retryable installation can have the same tips as the old placeholder.
        // Keep it unbound until the importer calls the registered handler.
        let utxoindex = Arc::new(RwLock::new(utxoindex));
        consensus_manager.register_consensus_reset_handler(Arc::new(UtxoIndexConsensusResetHandler::new(Arc::downgrade(&utxoindex))));
        Ok(utxoindex)
    }
}

impl UtxoIndexApi for UtxoIndex {
    /// Retrieve circulating supply from the utxoindex db.
    fn get_circulating_supply(&self) -> StoreResult<u64> {
        trace!("[{0}] retrieving circulating supply", IDENT);

        self.ensure_ready()?;
        Ok(self.monotonic_circulating_supply)
    }

    /// Retrieve utxos by script public keys from the utxoindex db.
    fn get_utxos_by_script_public_keys(&self, script_public_keys: ScriptPublicKeys) -> StoreResult<UtxoSetByScriptPublicKey> {
        trace!("[{0}] retrieving utxos from {1} script public keys", IDENT, script_public_keys.len());

        self.ensure_ready()?;
        self.store.get_utxos_by_script_public_key(script_public_keys)
    }

    /// Retrieve utxos by script public keys from the utxoindex db.
    fn get_balance_by_script_public_keys(&self, script_public_keys: ScriptPublicKeys) -> StoreResult<BalanceByScriptPublicKey> {
        trace!("[{0}] retrieving utxos from {1} script public keys", IDENT, script_public_keys.len());

        self.ensure_ready()?;
        self.store.get_balance_by_script_public_key(script_public_keys)
    }

    /// Retrieve the stored tips of the utxoindex.
    fn get_utxo_index_tips(&self) -> StoreResult<Arc<BlockHashSet>> {
        trace!("[{0}] retrieving tips", IDENT);

        self.ensure_ready()?;
        self.store.get_tips()
    }

    fn get_utxos_by_script_version(
        &self,
        version: ScriptPublicKeyVersion,
        cursor_key: Option<Vec<u8>>,
        limit: usize,
    ) -> StoreResult<Vec<(ScriptPublicKey, TransactionOutpoint, CompactUtxoEntry, Vec<u8>)>> {
        self.ensure_ready()?;
        self.store.get_utxos_by_script_version(version, cursor_key, limit)
    }

    /// Updates the [UtxoIndex] via the virtual state supplied:
    /// 1) Saves updated utxo differences, virtual parent hashes and circulating supply to the database.
    /// 2) returns an event about utxoindex changes.
    fn update(&mut self, utxo_diff: Arc<UtxoDiff>, tips: Arc<Vec<Hash>>, utxo_set_generation: u64) -> UtxoIndexResult<UtxoChanges> {
        // The caller holds the same index write lock used by resync. Reject queued
        // pre-reset/retired-instance work before mutating any UTXO, supply or tip.
        let consensus = self.consensus_manager.consensus();
        let session = consensus.unguarded_session_blocking();
        if self.utxo_set_generation != Some(utxo_set_generation)
            || session.utxo_set_generation() != utxo_set_generation
            || !session.is_pruning_utxoset_stable()
        {
            return Err(UtxoIndexError::StaleGeneration { received: utxo_set_generation, expected: self.utxo_set_generation });
        }
        trace!("[{0}] updating...", IDENT);
        trace!("[{0}] adding {1} utxos", IDENT, utxo_diff.add.len());
        trace!("[{0}] removing {1} utxos", IDENT, utxo_diff.remove.len());

        // Initiate update container
        let mut utxoindex_changes = UtxoIndexChanges::new();
        utxoindex_changes.update_utxo_diff(utxo_diff.unwrap_or_clone());
        utxoindex_changes.set_tips(tips.unwrap_or_clone().to_vec());

        // Commit changed utxo state to db
        self.store.update_utxo_state(&utxoindex_changes.utxo_changes.added, &utxoindex_changes.utxo_changes.removed, false)?;

        // Update the stored circulating supply with the accumulated delta of the changes
        let updated_circulating_supply = self.store.update_circulating_supply(utxoindex_changes.supply_change, false)?;

        // Update the monotonic runtime value
        if updated_circulating_supply > self.monotonic_circulating_supply {
            self.monotonic_circulating_supply = updated_circulating_supply;
        }

        // Commit new consensus virtual tips.
        self.store.set_tips(utxoindex_changes.tips, false)?; //we expect new tips with every virtual!

        // Return the resulting changes in utxoindex.
        Ok(utxoindex_changes.utxo_changes)
    }

    /// Checks to see if the [UtxoIndex] is sync'd. This is done via comparing the utxoindex committed `VirtualParent` hashes with those of the consensus database.
    ///
    /// **Note:** Due to sync gaps between the utxoindex and consensus, this function is only reliable while consensus is not processing new blocks.
    fn is_synced(&self) -> UtxoIndexResult<bool> {
        trace!("[{0}] checking sync status...", IDENT);

        let consensus = self.consensus_manager.consensus();
        let session = futures::executor::block_on(consensus.session_blocking());

        if !session.is_pruning_utxoset_stable() {
            return Ok(false);
        }
        let utxoindex_tips = self.store.get_tips();
        match utxoindex_tips {
            Ok(utxoindex_tips) => {
                let consensus_tips = session.get_virtual_parents();
                let res = *utxoindex_tips == consensus_tips;
                trace!("[{0}] sync status is {1}", IDENT, res);
                Ok(res)
            }
            Err(error) => match error {
                StoreError::KeyNotFound(_) => {
                    //Means utxoindex tips database is empty i.e. not sync'd.
                    trace!("[{0}] sync status is {1}", IDENT, false);
                    Ok(false)
                }
                other_store_errors => Err(UtxoIndexError::StoreAccessError(other_store_errors)),
            },
        }
    }
    /// Deletes and reinstates the utxoindex database, syncing it from scratch via the consensus database.
    ///
    /// **Notes:**
    /// 1) There is an implicit expectation that the consensus store must have VirtualParent tips. i.e. consensus database must be initiated.
    /// 2) resyncing while consensus notifies of utxo differences, may result in a corrupted db.
    fn resync(&mut self) -> UtxoIndexResult<()> {
        info!("Resyncing the utxoindex...");

        let consensus = self.consensus_manager.consensus();
        let session = futures::executor::block_on(consensus.session_blocking());
        let generation = session.utxo_set_generation();
        self.utxo_set_generation = None;
        self.store.delete_all()?;

        let consensus_tips = session.get_virtual_parents();
        let mut circulating_supply: CirculatingSupply = 0;

        //Initial batch is without specified seek and none-skipping.
        let mut virtual_utxo_batch = session.try_get_virtual_utxos(None, RESYNC_CHUNK_SIZE, false)?;
        let mut current_chunk_size = virtual_utxo_batch.len();
        trace!("[{0}] resyncing with batch of {1} utxos from consensus db", IDENT, current_chunk_size);
        // While loop stops resync attempts from an empty utxo db, and unneeded processing when the utxo state size happens to be a multiple of [`RESYNC_CHUNK_SIZE`]
        while current_chunk_size > 0 {
            // Potential optimization TODO: iterating virtual utxos into an [UtxoIndexChanges] struct is a bit of overhead (i.e. a potentially unneeded loop),
            // but some form of pre-iteration is done to extract and commit circulating supply separately.

            let mut utxoindex_changes = UtxoIndexChanges::new(); //reset changes.

            let next_outpoint_from = Some(virtual_utxo_batch.last().expect("expected a last outpoint").0);
            utxoindex_changes.add_utxos_from_vector(virtual_utxo_batch);

            circulating_supply += utxoindex_changes.supply_change as CirculatingSupply;

            self.store.update_utxo_state(&utxoindex_changes.utxo_changes.added, &utxoindex_changes.utxo_changes.removed, true)?;

            if current_chunk_size < RESYNC_CHUNK_SIZE {
                break;
            };

            virtual_utxo_batch = session.try_get_virtual_utxos(next_outpoint_from, RESYNC_CHUNK_SIZE, true)?;
            current_chunk_size = virtual_utxo_batch.len();
            trace!("[{0}] resyncing with batch of {1} utxos from consensus db", IDENT, current_chunk_size);
        }

        // Commit to the remaining stores.

        trace!("[{0}] committing circulating supply {1} from consensus db", IDENT, circulating_supply);
        self.store.insert_circulating_supply(circulating_supply, true)?;
        self.monotonic_circulating_supply = circulating_supply;

        trace!("[{0}] committing consensus tips {consensus_tips:?} from consensus db", IDENT);
        self.store.set_tips(consensus_tips, true)?;

        // Read the current manager as well: a retained session can refer to a retired instance.
        // A failed/incomplete rebuild remains unbound and the reset caller stays unready.
        if generation != session.utxo_set_generation()
            || generation != self.consensus_manager.consensus().unguarded_session_blocking().utxo_set_generation()
        {
            return Err(StoreError::DataInconsistency("consensus changed during UTXO-index resync".into()).into());
        }
        self.utxo_set_generation = Some(generation);

        Ok(())
    }

    // This can have a big memory footprint, so it should be used only for tests.
    fn get_all_outpoints(&self) -> StoreResult<std::collections::HashSet<kaspa_consensus_core::tx::TransactionOutpoint>> {
        self.store.get_all_outpoints()
    }
}

impl Debug for UtxoIndex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UtxoIndex").finish()
    }
}

struct UtxoIndexConsensusResetHandler {
    utxoindex: Weak<RwLock<UtxoIndex>>,
}

impl UtxoIndexConsensusResetHandler {
    fn new(utxoindex: Weak<RwLock<UtxoIndex>>) -> Self {
        Self { utxoindex }
    }
}

impl ConsensusResetHandler for UtxoIndexConsensusResetHandler {
    fn handle_consensus_reset(&self) -> kaspa_consensusmanager::ConsensusResetResult {
        if let Some(utxoindex) = self.utxoindex.upgrade() {
            utxoindex.write().resync().map_err(|err| err.to_string())?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::{UtxoIndex, api::UtxoIndexApi, model::CirculatingSupply, testutils::virtual_change_emulator::VirtualChangeEmulator};
    use kaspa_consensus::{
        config::Config,
        consensus::test_consensus::TestConsensus,
        model::stores::{
            utxo_set::UtxoSetStore,
            virtual_state::{VirtualState, VirtualStateStore},
        },
        params::DEVNET_PARAMS,
    };
    use kaspa_consensus_core::{
        api::ConsensusApi,
        utxo::{utxo_collection::UtxoCollection, utxo_diff::UtxoDiff},
    };
    use kaspa_consensusmanager::ConsensusManager;
    use kaspa_core::info;
    use kaspa_database::create_temp_db;
    use kaspa_database::prelude::ConnBuilder;
    use std::{collections::HashSet, sync::Arc, time::Instant};

    #[test]
    fn reused_synced_index_binds_the_current_instance_generation() {
        let config = Config::new(DEVNET_PARAMS);
        let first = TestConsensus::new(&config);
        let first_generation = first.utxo_set_generation();
        let first_manager = Arc::new(ConsensusManager::from_consensus(first.consensus_clone()));
        let (_index_lifetime, db) = create_temp_db!(ConnBuilder::default().with_files_limit(10));
        let index = UtxoIndex::new(first_manager, db.clone()).unwrap();
        assert!(index.read().is_synced().unwrap());
        drop(index);

        // The same known genesis/tips permit startup to reuse the persisted index.
        // It still must bind the live instance, because process queues are not persisted.
        let current = TestConsensus::new(&config);
        let generation = current.utxo_set_generation();
        assert_ne!(generation, first_generation);
        let manager = Arc::new(ConsensusManager::from_consensus(current.consensus_clone()));
        let index = UtxoIndex::new(manager, db).unwrap();
        assert!(index.read().is_synced().unwrap());
        let tips = Arc::new(current.get_virtual_parents().into_iter().collect::<Vec<_>>());
        let empty = Arc::new(UtxoDiff::default());
        assert!(index.write().update(empty.clone(), tips.clone(), first_generation).is_err());
        assert!(index.write().update(empty, tips, generation).is_ok());
    }

    #[test]
    fn failed_index_write_keeps_reset_unbound_until_reopen() {
        let tc = TestConsensus::new(&Config::new(DEVNET_PARAMS));
        let manager = Arc::new(ConsensusManager::from_consensus(tc.consensus_clone()));
        let (_lifetime, db) = create_temp_db!(ConnBuilder::default().with_files_limit(10));
        let path = db.path().to_owned();
        let open = || ConnBuilder::default().with_db_path(path.clone()).with_files_limit(10).with_create_if_missing(false);
        drop(UtxoIndex::new(manager.clone(), db).unwrap());
        let index = UtxoIndex::new(manager.clone(), open().build_readonly().unwrap()).unwrap();
        assert!(index.read().is_synced().unwrap());
        tc.set_pruning_utxoset_stable_flag(false);
        let generation = tc.utxo_set_generation();
        manager.reset_consensus_generation(generation).unwrap_err();
        assert_eq!(index.read().utxo_set_generation, None);
        assert!(index.read().get_circulating_supply().is_err());
        drop(index);

        let index = UtxoIndex::new(manager.clone(), open().build().unwrap()).unwrap();
        assert_eq!(index.read().utxo_set_generation, None);
        manager.reset_consensus_generation(generation).unwrap();
        tc.set_pruning_utxoset_stable_flag(true);
        assert_eq!(index.read().utxo_set_generation, Some(generation));
        assert_eq!(index.read().get_circulating_supply().unwrap(), 0);
    }

    #[test]
    fn failed_virtual_page_keeps_reset_unbound_until_retry() {
        use kaspa_consensus_core::tx::{TransactionOutpoint, UtxoEntry};
        use kaspa_database::registry::DatabaseStorePrefixes;
        use kaspa_hashes::Hash;
        for good_rows in [0usize, super::RESYNC_CHUNK_SIZE] {
            let (_lifetime, db) = create_temp_db!(ConnBuilder::default().with_files_limit(10));
            let tc = TestConsensus::with_db(db.clone(), &Config::new(DEVNET_PARAMS), async_channel::unbounded().0);
            let manager = Arc::new(ConsensusManager::from_consensus(tc.consensus_clone()));
            let (_index_lifetime, index_db) = create_temp_db!(ConnBuilder::default().with_files_limit(10));
            let index = UtxoIndex::new(manager.clone(), index_db.clone()).unwrap();
            let records: Vec<_> = (0..good_rows)
                .map(|i| {
                    let mut id = [0; 32];
                    id[..8].copy_from_slice(&(i as u64).to_be_bytes());
                    (TransactionOutpoint::new(Hash::from_bytes(id), 0), UtxoEntry { amount: 1, ..Default::default() })
                })
                .collect();
            tc.virtual_stores.write().utxo_set.write_many(&records).unwrap();
            let invalid = [DatabaseStorePrefixes::VirtualUtxoset.as_ref(), &[0xff; 32], &[0]].concat();
            db.put(&invalid, [0]).unwrap();
            let generation = tc.utxo_set_generation();
            let error = manager.reset_consensus_generation(generation).unwrap_err();
            assert!(error.contains("virtual UTXO page"), "{error}");
            assert_eq!(index.read().utxo_set_generation, None);
            assert!(index.read().get_circulating_supply().is_err());
            assert!(index.read().get_utxo_index_tips().is_err());
            db.delete(invalid).unwrap();
            manager.reset_consensus_generation(generation).unwrap();
            assert_eq!(index.read().get_circulating_supply().unwrap(), good_rows as u64);
            assert_eq!(index.read().get_all_outpoints().unwrap().len(), good_rows);

            // An interrupted transition can have identical tips before and after
            // install. Restarting with those tips cannot certify this generation.
            drop(index);
            tc.set_pruning_utxoset_stable_flag(false);
            let reopened = UtxoIndex::new(manager.clone(), index_db).unwrap();
            assert_eq!(reopened.read().utxo_set_generation, None);
            assert!(manager.reset_consensus_generation(generation).is_err());
            manager.reset_consensus_generation(tc.utxo_set_generation()).unwrap();
            assert!(reopened.read().get_circulating_supply().is_err());
            tc.set_pruning_utxoset_stable_flag(true);
            assert_eq!(reopened.read().get_circulating_supply().unwrap(), good_rows as u64);
        }
    }

    /// TODO: use proper Simnet when implemented.
    #[test]
    fn test_utxoindex() {
        kaspa_core::log::try_init_logger("INFO");

        let resync_utxo_collection_size = 10_000;
        let update_utxo_collection_size = 1_000;
        let script_public_key_pool_size = 200;

        // Initialize all components, and virtual change emulator proxy.
        let mut virtual_change_emulator = VirtualChangeEmulator::new();
        let (_utxoindex_db_lifetime, utxoindex_db) = create_temp_db!(ConnBuilder::default().with_files_limit(10));
        let config = Config::new(DEVNET_PARAMS);
        let tc = Arc::new(TestConsensus::new(&config));
        let consensus_manager = Arc::new(ConsensusManager::from_consensus(tc.consensus_clone()));
        let utxoindex = UtxoIndex::new(consensus_manager, utxoindex_db).unwrap();

        // Fill initial utxo collection in emulator.
        virtual_change_emulator.fill_utxo_collection(resync_utxo_collection_size, script_public_key_pool_size); //10_000 utxos belonging to 100 script public keys

        // Create a virtual state for the test consensus from emulator variables.
        let test_consensus_virtual_state = Arc::new(VirtualState {
            daa_score: 0,
            parents: Vec::from_iter(virtual_change_emulator.tips.clone()),
            utxo_diff: UtxoDiff::new(virtual_change_emulator.utxo_collection.clone(), UtxoCollection::new()),
            ..Default::default()
        });
        // Write virtual state from emulator to test_consensus db.
        tc.virtual_stores.write().utxo_set.write_diff(&test_consensus_virtual_state.utxo_diff).expect("expected write diff");
        tc.virtual_stores.write().state.set(test_consensus_virtual_state).expect("setting of state");

        // Sync utxoindex from scratch.
        assert!(!utxoindex.read().is_synced().expect("expected bool"));
        let now = Instant::now(); // TODO: move over to proper benching eventually.
        utxoindex.write().resync().expect("expected resync");
        let bench_time = now.elapsed().as_millis();
        info!(
            "re-synced {0} utxos from {1} script public keys in {2} ms, (note: run test with `--release` for accurate results)",
            resync_utxo_collection_size, script_public_key_pool_size, bench_time
        ); // Ad-hoc benchmark (run with --release)
        assert!(utxoindex.read().is_synced().expect("expected bool"));

        // Test the sync from scratch via consensus db.
        let consensus_utxos = tc.get_virtual_utxos(None, usize::MAX, false); // `usize::MAX` to ensure to get all.
        let mut i = 0;
        let mut consensus_supply: CirculatingSupply = 0;
        let consensus_utxo_set_size = consensus_utxos.len();
        for (tx_outpoint, utxo_entry) in consensus_utxos.into_iter() {
            consensus_supply += utxo_entry.amount;
            let indexed_utxos = utxoindex
                .read()
                .get_utxos_by_script_public_keys(HashSet::from_iter(vec![utxo_entry.script_public_key.clone()]))
                .expect("expected script public key to be in database");
            for (indexed_script_public_key, indexed_compact_utxo_collection) in indexed_utxos.into_iter() {
                let compact_utxo = indexed_compact_utxo_collection.get(&tx_outpoint).expect("expected outpoint as key");
                assert_eq!(indexed_script_public_key, utxo_entry.script_public_key);
                assert_eq!(utxo_entry.amount, compact_utxo.amount);
                assert_eq!(utxo_entry.block_daa_score, compact_utxo.block_daa_score);
                assert_eq!(utxo_entry.is_coinbase, compact_utxo.is_coinbase);
                i += 1;
            }
        }

        assert_eq!(i, consensus_utxo_set_size);
        assert_eq!(utxoindex.read().get_circulating_supply().expect("expected circulating supply"), consensus_supply);
        assert_eq!(*utxoindex.read().get_utxo_index_tips().expect("expected circulating supply"), tc.get_virtual_parents());

        // Test update: Change and signal new virtual state.
        virtual_change_emulator.clear_virtual_state();
        virtual_change_emulator.change_virtual_state(update_utxo_collection_size, update_utxo_collection_size, 1);

        let now = Instant::now();
        let utxo_changes = utxoindex
            .write()
            .update(
                virtual_change_emulator.accumulated_utxo_diff.clone(),
                virtual_change_emulator.virtual_parents,
                tc.utxo_set_generation(),
            )
            .expect("expected utxoindex utxo changes");
        let bench_time = now.elapsed().as_millis();
        // TODO: move over to proper benching eventually.
        info!(
            "updated {0} utxos from {1} script public keys in {2} ms, (note: run test with `--release` for accurate results)",
            update_utxo_collection_size, script_public_key_pool_size, bench_time
        ); //ad-hoc benchmark (run with --release)

        let mut i = 0;
        for (script_public_key, compact_utxo_collection) in utxo_changes.added.iter() {
            for (tx_outpoint, compact_utxo_entry) in compact_utxo_collection.iter() {
                let utxo_entry = virtual_change_emulator.accumulated_utxo_diff.add.get(tx_outpoint).expect("expected utxo_entry");
                assert_eq!(*script_public_key, utxo_entry.script_public_key);
                assert_eq!(compact_utxo_entry.amount, utxo_entry.amount);
                assert_eq!(compact_utxo_entry.block_daa_score, utxo_entry.block_daa_score);
                assert_eq!(compact_utxo_entry.is_coinbase, utxo_entry.is_coinbase);
                i += 1;
            }
        }
        assert_eq!(i, virtual_change_emulator.accumulated_utxo_diff.add.len());

        i = 0;

        for (script_public_key, compact_utxo_collection) in utxo_changes.removed.iter() {
            for (tx_outpoint, compact_utxo_entry) in compact_utxo_collection.iter() {
                assert!(virtual_change_emulator.accumulated_utxo_diff.remove.contains_key(tx_outpoint));
                let utxo_entry = virtual_change_emulator.accumulated_utxo_diff.remove.get(tx_outpoint).expect("expected utxo_entry");
                assert_eq!(*script_public_key, utxo_entry.script_public_key);
                assert_eq!(compact_utxo_entry.amount, utxo_entry.amount);
                assert_eq!(compact_utxo_entry.block_daa_score, utxo_entry.block_daa_score);
                assert_eq!(compact_utxo_entry.is_coinbase, utxo_entry.is_coinbase);
                i += 1;
            }
        }
        assert_eq!(i, virtual_change_emulator.accumulated_utxo_diff.remove.len());

        assert_eq!(
            utxoindex.read().get_circulating_supply().expect("expected circulating supply"),
            virtual_change_emulator.circulating_supply
        );
        assert_eq!(*utxoindex.read().get_utxo_index_tips().expect("expected circulating supply"), virtual_change_emulator.tips);

        //test if resync clears db.

        utxoindex.write().resync().expect("expected resync");

        // Since we changed virtual state in the emulator, but not in test-consensus db,
        // we expect the resync to get the utxo-set from the test-consensus,
        // these utxos correspond the initial sync test.
        let consensus_utxos = tc.get_virtual_utxos(None, usize::MAX, false); // `usize::MAX` to ensure to get all.
        let mut i = 0;
        let consensus_utxo_set_size = consensus_utxos.len();
        for (tx_outpoint, utxo_entry) in consensus_utxos.into_iter() {
            let indexed_utxos = utxoindex
                .read()
                .get_utxos_by_script_public_keys(HashSet::from_iter(vec![utxo_entry.script_public_key.clone()]))
                .expect("expected script public key to be in database");
            for (indexed_script_public_key, indexed_compact_utxo_collection) in indexed_utxos.into_iter() {
                let compact_utxo = indexed_compact_utxo_collection.get(&tx_outpoint).expect("expected outpoint as key");
                assert_eq!(indexed_script_public_key, utxo_entry.script_public_key);
                assert_eq!(utxo_entry.amount, compact_utxo.amount);
                assert_eq!(utxo_entry.block_daa_score, compact_utxo.block_daa_score);
                assert_eq!(utxo_entry.is_coinbase, compact_utxo.is_coinbase);
                i += 1;
            }
        }
        assert_eq!(i, consensus_utxo_set_size);
        assert_eq!(*utxoindex.read().get_utxo_index_tips().expect("expected circulating supply"), tc.get_virtual_parents());

        // Deconstruct
        drop(utxoindex);
        drop(tc);
    }
}

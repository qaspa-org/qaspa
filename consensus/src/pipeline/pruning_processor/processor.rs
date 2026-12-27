//! TODO: module comment about locking safety and consistency of various pruning stores

use crate::{
    consensus::{
        services::{ConsensusServices, DbParentsManager, DbPruningPointManager},
        storage::ConsensusStorage,
    },
    model::{
        services::reachability::{MTReachabilityService, ReachabilityService},
        stores::{
            ghostdag::GhostdagStoreReader,
            headers::HeaderStoreReader,
            past_pruning_points::PastPruningPointsStoreReader,
            pruning::PruningStoreReader,
            pruning_samples::PruningSamplesStoreReader,
            reachability::{DbReachabilityStore, ReachabilityStoreReader, StagingReachabilityStore},
            relations::StagingRelationsStore,
            selected_chain::{SelectedChainStore, SelectedChainStoreReader},
            statuses::StatusesStoreReader,
            tips::{TipsStore, TipsStoreReader},
            utxo_diffs::UtxoDiffsStoreReader,
            virtual_state::VirtualStateStoreReader,
        },
    },
    processes::{pruning_proof::PruningProofManager, reachability::inquirer as reachability, relations},
};
use crossbeam_channel::Receiver as CrossbeamReceiver;
use itertools::Itertools;
use kaspa_consensus_core::{
    BlockHashMap, BlockHashSet, BlockLevel,
    blockhash::ORIGIN,
    blockstatus::BlockStatus::StatusHeaderOnly,
    config::Config,
    errors::consensus::ConsensusError,
    muhash::MuHashExtensions,
    pruning::{PruningPointProof, PruningPointTrustedData},
    trusted::ExternalGhostdagData,
};
use kaspa_consensusmanager::SessionLock;
use kaspa_core::{debug, info, trace, warn};
use kaspa_database::prelude::{BatchDbWriter, DB, MemoryWriter, StoreResultExt};
use kaspa_hashes::Hash;
use kaspa_muhash::MuHash;
use kaspa_quhash_store::{ActiveFrameStore, BlockQueueStore, FrameDataStore};
use kaspa_utils::iter::IterExtensions;
use parking_lot::{Mutex, MutexGuard, RwLockUpgradableReadGuard};
use rocksdb::WriteBatch;
use std::{
    collections::{VecDeque, hash_map::Entry::Vacant},
    ops::Deref,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

pub enum PruningProcessingMessage {
    Exit,
    Process,
}

/// A processor dedicated for moving the pruning point and pruning any possible data in its past
pub struct PruningProcessor {
    // Channels
    receiver: CrossbeamReceiver<PruningProcessingMessage>,

    // DB
    db: Arc<DB>,

    // Storage
    storage: Arc<ConsensusStorage>,

    // Managers and Services
    reachability_service: MTReachabilityService<DbReachabilityStore>,
    pruning_point_manager: DbPruningPointManager,
    pruning_proof_manager: Arc<PruningProofManager>,
    parents_manager: DbParentsManager,

    // Pruning lock
    pruning_lock: SessionLock,
    // Keeps the pruning point fixed even when the worker yields the pruning lock.
    pruning_point_update: Mutex<()>,
    // A failed or interrupted scan must run again even if the last position
    // batch succeeded. A restart also checks the persisted boundary once.
    verify_boundary: AtomicBool,

    // Config
    config: Arc<Config>,

    // Signals
    is_consensus_exiting: Arc<AtomicBool>,
}

impl Deref for PruningProcessor {
    type Target = ConsensusStorage;

    fn deref(&self) -> &Self::Target {
        &self.storage
    }
}

impl PruningProcessor {
    pub fn new(
        receiver: CrossbeamReceiver<PruningProcessingMessage>,
        db: Arc<DB>,
        storage: &Arc<ConsensusStorage>,
        services: &Arc<ConsensusServices>,
        pruning_lock: SessionLock,
        config: Arc<Config>,
        is_consensus_exiting: Arc<AtomicBool>,
    ) -> Self {
        Self {
            receiver,
            db,
            storage: storage.clone(),
            reachability_service: services.reachability_service.clone(),
            pruning_point_manager: services.pruning_point_manager.clone(),
            pruning_proof_manager: services.pruning_proof_manager.clone(),
            parents_manager: services.parents_manager.clone(),
            pruning_lock,
            pruning_point_update: Mutex::new(()),
            verify_boundary: AtomicBool::new(true),
            config,
            is_consensus_exiting,
        }
    }

    pub fn worker(self: &Arc<Self>) {
        // On start-up, check if any pruning workflows require recovery. We wait for the first processing message to arrive
        // in order to make sure the node is already connected and receiving blocks before we start background recovery operations
        while let Ok(PruningProcessingMessage::Process) = self.receiver.recv() {
            let _point_guard = self.pruning_point_update.lock();
            // Catch-up can leave recovery work even after startup. Retry on the next virtual update
            // if IBD is still in progress or virtual has not reached the required pruning depth.
            if self.recover_pruning_workflows_if_needed() {
                self.advance_pruning_point_if_possible();
            }
        }
    }

    pub(crate) fn try_lock_pruning_point_update(&self) -> Option<MutexGuard<'_, ()>> {
        // Catch-up runs in a pruning read session. Waiting here could deadlock with a worker
        // holding the update lock while waiting for exclusive pruning permission.
        self.pruning_point_update.try_lock()
    }

    fn recover_pruning_workflows_if_needed(&self) -> bool {
        let pruning_point_read = self.pruning_point_store.read();
        let pruning_point = pruning_point_read.pruning_point().unwrap();
        let retention_checkpoint = pruning_point_read.retention_checkpoint().unwrap();
        let retention_period_root = pruning_point_read.retention_period_root().unwrap();
        let pruning_meta_read = self.pruning_meta_stores.read();
        if pruning_meta_read.is_in_transitional_ibd_state() {
            return false;
        }
        let pruning_utxoset_position = pruning_meta_read.utxoset_position().unwrap();
        drop(pruning_meta_read);
        drop(pruning_point_read);

        // This indicates the node crashed during a former pruning point move and we need to recover
        if pruning_utxoset_position != pruning_point {
            info!("Recovering pruning utxo-set from {} to the pruning point {}", pruning_utxoset_position, pruning_point);
            if !self.advance_pruning_utxoset(pruning_utxoset_position, pruning_point) {
                debug!("Pruning point UTXO advancement deferred");
                return false;
            }
        }
        if self.config.uses_quhash() && self.verify_boundary.load(Ordering::Relaxed) && !self.verify_quhash_boundary(pruning_point) {
            return false;
        }
        if !self.confirm_pruning_depth_below_virtual(pruning_point) {
            return false;
        }

        // This indicates the node crashed or was forced to stop during a former data prune operation hence
        // we need to complete it
        if !self.config.is_archival && retention_checkpoint != retention_period_root {
            return self.prune(pruning_point, retention_period_root);
        }
        true
    }

    fn advance_pruning_point_if_possible(&self) -> bool {
        // A queued notification may predate catch-up. Read the current sink under the update lock.
        let sink = self.virtual_stores.read().state.get().unwrap().ghostdag_data.selected_parent;
        let sink_ghostdag_data = self.ghostdag_store.get_compact_data(sink).unwrap();
        let pruning_point_read = self.pruning_point_store.upgradable_read();
        let (current_pruning_point, current_index) = pruning_point_read.pruning_point_and_index().unwrap();
        let new_pruning_points = self.pruning_point_manager.next_pruning_points(sink_ghostdag_data, current_pruning_point);

        if let Some(new_pruning_point) = new_pruning_points.last().copied() {
            let retention_period_root = pruning_point_read.retention_period_root().unwrap();

            // Update past pruning points and pruning point stores
            let mut batch = WriteBatch::default();
            let mut pruning_point_write = RwLockUpgradableReadGuard::upgrade(pruning_point_read);
            for (i, past_pp) in new_pruning_points.iter().copied().enumerate() {
                self.past_pruning_points_store.insert_batch(&mut batch, current_index + i as u64 + 1, past_pp).unwrap();
            }
            let new_pp_index = current_index + new_pruning_points.len() as u64;
            pruning_point_write.set_batch(&mut batch, new_pruning_point, new_pp_index).unwrap();

            // For archival nodes, keep the retention root in place
            let adjusted_retention_period_root = if self.config.is_archival {
                retention_period_root
            } else {
                let adjusted_retention_period_root = self.advance_retention_period_root(retention_period_root, new_pruning_point);
                pruning_point_write.set_retention_period_root(&mut batch, adjusted_retention_period_root).unwrap();
                adjusted_retention_period_root
            };

            self.db.write(batch).unwrap();
            drop(pruning_point_write);

            trace!("New Pruning Point: {} | New Retention Period Root: {}", new_pruning_point, adjusted_retention_period_root);

            // Inform the user
            info!("Periodic pruning point movement: advancing from {} to {}", current_pruning_point, new_pruning_point);

            // Advance the pruning point utxoset to the state of the new pruning point using chain-block UTXO diffs
            if !self.advance_pruning_utxoset(current_pruning_point, new_pruning_point) {
                debug!("Pruning point UTXO advancement deferred");
                return false;
            }
            info!("Updated the pruning point UTXO set");

            // Finally, prune data in the new pruning point past
            return self.prune(new_pruning_point, adjusted_retention_period_root);
        }
        true
    }

    fn advance_pruning_utxoset(&self, utxoset_position: Hash, new_pruning_point: Hash) -> bool {
        // If the latest pruning point is the result of an IBD catchup, it is guaranteed that the headers selected tip
        // is pruning_depth on top of it
        // but crucially it is not guaranteed *virtual* is of sufficient depth above it
        // internally the pruning process checks this process for virtual and fails otherwise
        // for this reason, pruning is held until virtual has advanced enough.
        if !self.confirm_pruning_depth_below_virtual(new_pruning_point) {
            return false;
        }

        let started = Instant::now();
        for (index, chain_block) in
            self.reachability_service.forward_chain_iterator(utxoset_position, new_pruning_point, true).skip(1).enumerate()
        {
            if self.is_consensus_exiting.load(Ordering::Relaxed) {
                return false;
            }
            // halt pruning if an unstable IBD state was initiated in the midst of it
            let pruning_meta_read = self.pruning_meta_stores.upgradable_read();

            if pruning_meta_read.is_in_transitional_ibd_state() {
                return false;
            }
            let mut pruning_meta_write = RwLockUpgradableReadGuard::upgrade(pruning_meta_read);

            let utxo_diff = self.utxo_diffs_store.get(chain_block).expect("chain blocks have utxo state");
            let mut batch = WriteBatch::default();
            if self.config.uses_quhash() {
                self.verify_boundary.store(true, Ordering::Relaxed);
                if let Err(error) = pruning_meta_write
                    .utxo_set
                    .stage_write_diff_batch(&mut batch, utxo_diff.as_ref())
                    .and_then(|_| pruning_meta_write.commit_position(&self.db, batch, chain_block))
                {
                    warn!("Failed to advance pruning UTXOs to {chain_block}: {error}");
                    return false;
                }
                pruning_meta_write.utxo_set.invalidate_cache();
            } else {
                pruning_meta_write.utxo_set.write_diff_batch(&mut batch, utxo_diff.as_ref()).unwrap();
                pruning_meta_write.set_utxoset_position(&mut batch, chain_block).unwrap();
                self.db.write(batch).unwrap();
            }
            drop(pruning_meta_write);
            if (index + 1).is_multiple_of(10_000) || chain_block == new_pruning_point {
                info!(
                    "Pruning UTXO progress: applied {} chain blocks in {:?}, position {}, target {}",
                    index + 1,
                    started.elapsed(),
                    chain_block,
                    new_pruning_point
                );
            }
        }

        if self.config.uses_quhash() {
            return self.verify_quhash_boundary(new_pruning_point);
        }
        if self.config.enable_sanity_checks {
            info!("Performing a sanity check that the new UTXO set has the expected UTXO commitment");
            self.assert_utxo_commitment(new_pruning_point);
        }
        true
    }

    fn verify_quhash_boundary(&self, point: Hash) -> bool {
        use kaspa_database::prelude::CachePolicy;
        let verify = || {
            let cursor = kaspa_quhash_store::DbBlockQueueStore::new(self.db.clone(), CachePolicy::Empty)
                .block_cursor(point)
                .map_err(|e| e.to_string())?;
            let header = self
                .headers_store
                .clone_with_new_cache(CachePolicy::Empty, CachePolicy::Empty)
                .get_header(point)
                .map_err(|e| e.to_string())?;
            crate::consensus::quhash_import::reconcile(&self.db, cursor, header.utxo_commitment, &self.is_consensus_exiting, false)
                .map_err(|e| e.to_string())
        };
        if let Err(error) = verify() {
            warn!("Pruning deferred at {point}: {error}");
            return false;
        }
        self.verify_boundary.store(false, Ordering::Relaxed);
        true
    }

    fn assert_utxo_commitment(&self, pruning_point: Hash) {
        info!("Verifying the new pruning point UTXO commitment (sanity test)");
        let commitment = self.headers_store.get_header(pruning_point).unwrap().utxo_commitment;
        let mut multiset = MuHash::new();
        let pruning_meta_read = self.pruning_meta_stores.read();
        for (outpoint, entry) in pruning_meta_read.utxo_set.iterator().map(|r| r.unwrap()) {
            multiset.add_utxo(&outpoint, &entry);
        }
        assert_eq!(multiset.finalize(), commitment, "Updated pruning point utxo set does not match the header utxo commitment");
        info!("Pruning point UTXO commitment was verified correctly (sanity test)");
    }

    /// Under the exclusive pruning guard, before editing body tips or chain indexes.
    /// The local ordinal is outside the commitment. Check it against both persisted
    /// boundary links before discarding any frame variants.
    pub(crate) fn prune_quhash_history(&self, root: Hash) -> kaspa_database::prelude::StoreResult<()> {
        use crate::model::stores::headers::DbHeadersStore;
        use kaspa_database::prelude::{CachePolicy, StoreError};
        use kaspa_quhash_store::{ActiveFrameStoreReader, DbActiveFrameStore, DbBlockQueueStore, DbFrameDataStore};

        let cursors = DbBlockQueueStore::new(self.db.clone(), CachePolicy::Empty);
        let Some(cursor) = cursors.block_cursor(root).optional()? else {
            // A header-only catch-up root has no safe ordinal.
            return Ok(());
        };
        let headers = DbHeadersStore::new(self.db.clone(), CachePolicy::Empty, CachePolicy::Empty);
        let commitment = headers.get_header(root)?.utxo_commitment;
        if cursor.frame_count > cursor.next_seq
            || kaspa_quhash::wire::open_cursor(&kaspa_quhash::wire::encode_metadata(&cursor), commitment).is_none()
        {
            return Err(StoreError::DataInconsistency("invalid QuHash retention cursor".into()));
        }
        let first = cursor.first_seq();
        if first == 0 || cursor.frame_count == 0 {
            // An empty queue supplies no retained frame to authenticate the ordinal.
            return Ok(());
        }
        let active = DbActiveFrameStore::new(self.db.clone(), CachePolicy::Empty);
        let frames = DbFrameDataStore::new(self.db.clone(), CachePolicy::Empty);
        let tail = active.active_tail(first)?;
        let head = frames.frame(first, tail)?;
        crate::consensus::quhash_import::verify_frame(&head, tail).map_err(|e| StoreError::DataInconsistency(e.to_string()))?;
        if head.prev_tail() != cursor.head_hash
            || cursor.skip >= head.events().len() as u64
            || active.active_tail(cursor.next_seq - 1)? != cursor.tail_hash
        {
            return Err(StoreError::DataInconsistency("QuHash retention boundary mismatch".into()));
        }
        let mut batch = WriteBatch::default();
        let mut active = self.active_frame_store.write();
        active.prune_below(&mut batch, first)?;
        self.frame_data_store.prune_below(&mut batch, first)?;
        self.db.write(batch)?;
        active.invalidate_cache();
        self.frame_data_store.invalidate_cache();
        Ok(())
    }

    fn prune(&self, new_pruning_point: Hash, retention_period_root: Hash) -> bool {
        if self.config.is_archival {
            warn!("The node is configured as an archival node -- avoiding data pruning. Note this might lead to heavy disk usage.");
            return true;
        }

        info!("Header and Block pruning: preparing proof and anticone data...");

        let data = match self.pruning_proof_manager.get_pruning_point_anticone_and_trusted_data() {
            Ok(data) => data,
            Err(ConsensusError::PruningPointInsufficientDepth) => return false,
            Err(err) => panic!("could not prepare pruning point trusted data: {err}"),
        };
        let proof = match self.pruning_proof_manager.get_pruning_point_proof() {
            Ok(proof) => proof,
            Err(err) => {
                // Leave the retention checkpoint unchanged so recovery retries before the next pruning point advance.
                warn!("Deferring data pruning: {err}");
                return false;
            }
        };

        let genesis = self.past_pruning_points_store.get(0).unwrap();

        assert_eq!(new_pruning_point, proof[0].last().unwrap().hash);
        assert_eq!(new_pruning_point, data.anticone[0]);
        assert_eq!(genesis, self.config.genesis.hash);
        assert_eq!(genesis, proof.last().unwrap().last().unwrap().hash);

        // We keep full data for pruning point and its anticone, relations for DAA/GD
        // windows and pruning proof, and only headers for past pruning points
        let keep_blocks: BlockHashSet = data.anticone.iter().copied().collect();
        let mut keep_relations: BlockHashMap<BlockLevel> = std::iter::empty()
            .chain(data.anticone.iter().copied())
            .chain(data.daa_window_blocks.iter().map(|th| th.header.hash))
            .chain(data.ghostdag_blocks.iter().map(|gd| gd.hash))
            .chain(proof[0].iter().map(|h| h.hash))
            .map(|h| (h, 0)) // Mark block level 0 for all the above. Note that below we add the remaining levels
            .collect();
        let keep_headers: BlockHashSet = self.past_pruning_points();

        info!("Header and Block pruning: waiting for consensus write permissions...");

        let mut prune_guard = self.pruning_lock.blocking_write();

        info!("Starting Header and Block pruning...");

        {
            let mut counter = 0;
            let mut batch = WriteBatch::default();
            // At this point keep_relations only holds level-0 relations which is the correct filtering criteria for primary GHOSTDAG
            for kept in keep_relations.keys().copied() {
                let Some(ghostdag) = self.ghostdag_store.get_data(kept).optional().unwrap() else {
                    continue;
                };
                if ghostdag.unordered_mergeset().any(|h| !keep_relations.contains_key(&h)) {
                    let mut mutable_ghostdag: ExternalGhostdagData = ghostdag.as_ref().into();
                    mutable_ghostdag.mergeset_blues.retain(|h| keep_relations.contains_key(h));
                    mutable_ghostdag.mergeset_reds.retain(|h| keep_relations.contains_key(h));
                    mutable_ghostdag.blues_anticone_sizes.retain(|k, _| keep_relations.contains_key(k));
                    if !keep_relations.contains_key(&mutable_ghostdag.selected_parent) {
                        mutable_ghostdag.selected_parent = ORIGIN;
                    }
                    counter += 1;
                    self.ghostdag_store.update_batch(&mut batch, kept, &Arc::new(mutable_ghostdag.into())).unwrap();
                }
            }
            self.db.write(batch).unwrap();
            info!("Header and Block pruning: updated ghostdag data for {} blocks", counter);
        }

        // No need to hold the prune guard while we continue populating keep_relations
        drop(prune_guard);

        // Add additional levels only after filtering GHOSTDAG data via level 0
        for (level, level_proof) in proof.iter().enumerate().skip(1) {
            let level = level as BlockLevel;
            // We obtain the headers of the pruning point anticone (including the pruning point)
            // in order to mark all parents of anticone roots at level as not-to-be-deleted.
            // This optimizes multi-level parent validation (see ParentsManager)
            // by avoiding the deletion of high-level parents which might still be needed for future
            // header validation (avoiding the need for reference blocks; see therein).
            //
            // Notes:
            //
            // 1. Normally, such blocks would be part of the proof for this level, but here we address the rare case
            //    where there are a few such parallel blocks (since the proof only contains the past of the pruning point's
            //    selected-tip-at-level)
            // 2. We refer to the pp anticone as roots even though technically it might contain blocks which are not a pure
            //    antichain (i.e., some of them are in the past of others). These blocks only add redundant info which would
            //    be included anyway.
            let roots_parents_at_level = data
                .anticone
                .iter()
                .copied()
                .map(|hash| self.headers_store.get_header_with_block_level(hash).expect("pruning point anticone is not pruned"))
                .filter(|root| level > root.block_level) // If the root itself is at level, there's no need for its level-parents
                .flat_map(|root| self.parents_manager.parents_at_level(&root.header, level).iter().copied().collect_vec());
            for hash in level_proof.iter().map(|header| header.hash).chain(roots_parents_at_level) {
                if let Vacant(e) = keep_relations.entry(hash) {
                    // This hash was not added by any lower level -- mark it as affiliated with proof level `level`
                    e.insert(level);
                }
            }
        }

        prune_guard = self.pruning_lock.blocking_write();
        if self.config.uses_quhash()
            && let Err(error) = self.prune_quhash_history(retention_period_root)
        {
            warn!("Cannot prune QuHash history at {retention_period_root}: {error}");
            return false;
        }
        let mut lock_acquire_time = Instant::now();
        let mut reachability_read = self.reachability_store.upgradable_read();

        {
            // Start with a batch for pruning body tips and selected chain stores
            let mut batch = WriteBatch::default();

            // Prune tips which can no longer be merged by virtual.
            // By the prunality proof, any tip which isn't in future(pruning_point) will never be merged
            // by virtual and hence can be safely deleted
            let mut tips_write = self.body_tips_store.write();
            let pruned_tips = tips_write
                .get()
                .unwrap()
                .read()
                .iter()
                .copied()
                .filter(|&h| !reachability_read.try_is_dag_ancestor_of(new_pruning_point, h).unwrap())
                .collect_vec();
            tips_write.prune_tips_with_writer(BatchDbWriter::new(&mut batch), &pruned_tips).unwrap();
            if !pruned_tips.is_empty() {
                info!(
                    "Header and Block pruning: pruned {} tips: {}...{}",
                    pruned_tips.len(),
                    pruned_tips.iter().take(5.min(pruned_tips.len().div_ceil(2))).reusable_format(", "),
                    pruned_tips.iter().rev().take(5.min(pruned_tips.len() / 2)).reusable_format(", ")
                )
            }

            // Prune the selected chain index below the pruning point
            let mut selected_chain_write = self.selected_chain_store.write();
            // Temp — bug fix upgrade logic: the prev wrong logic might have pruned the new retention period root from the selected chain store,
            //                               hence we verify its existence first and only then proceed.
            // TODO (in upcoming versions): remove this temp condition
            if retention_period_root == new_pruning_point
                || selected_chain_write.get_by_hash(retention_period_root).optional().unwrap().is_some()
            {
                selected_chain_write.prune_below_point(BatchDbWriter::new(&mut batch), retention_period_root).unwrap();
            }

            self.db.write(batch).unwrap();
            drop(selected_chain_write);
            drop(tips_write);
        }

        // Now we traverse the anti-future of the new pruning point starting from origin and going up.
        // The most efficient way to traverse the entire DAG from the bottom-up is via the reachability tree
        let mut queue = VecDeque::<Hash>::from_iter(reachability_read.get_children(ORIGIN).unwrap().iter().copied());
        let (mut counter, mut traversed) = (0, 0);
        info!("Header and Block pruning: starting traversal from: {} (genesis: {})", queue.iter().reusable_format(", "), genesis);
        while let Some(current) = queue.pop_front() {
            if reachability_read.try_is_dag_ancestor_of(retention_period_root, current).unwrap() {
                continue;
            }
            traversed += 1;
            // Obtain the tree children of `current` and push them to the queue before possibly being deleted below
            queue.extend(reachability_read.get_children(current).unwrap().iter());

            // If we have the lock for more than a few milliseconds, release and recapture to allow consensus progress during pruning
            if lock_acquire_time.elapsed() > Duration::from_millis(5) {
                drop(reachability_read);
                // An exit signal was received. Exit from this long running process.
                if self.is_consensus_exiting.load(Ordering::Relaxed) {
                    drop(prune_guard);
                    info!("Header and Block pruning interrupted: Process is exiting");
                    return false;
                }
                prune_guard.blocking_yield();
                lock_acquire_time = Instant::now();
                reachability_read = self.reachability_store.upgradable_read();
            }

            if traversed % 1000 == 0 {
                info!("Header and Block pruning: traversed: {}, pruned {}...", traversed, counter);
            }

            // Remove window cache entries
            self.block_window_cache_for_difficulty.remove(&current);
            self.block_window_cache_for_past_median_time.remove(&current);

            if !keep_blocks.contains(&current) {
                let mut batch = WriteBatch::default();
                let mut relations_write = self.relations_store.write();
                let mut reachability_relations_write = self.reachability_relations_store.write();
                let mut staging_reachability_relations = StagingRelationsStore::new(&mut reachability_relations_write);
                let mut staging_reachability = StagingReachabilityStore::new(reachability_read);
                let mut statuses_write = self.statuses_store.write();

                // Prune data related to block bodies and UTXO state
                if self.config.uses_quhash() {
                    self.block_queue_store.delete_batch(&mut batch, current).unwrap();
                } else {
                    self.utxo_multisets_store.delete_batch(&mut batch, current).unwrap();
                }
                self.utxo_diffs_store.delete_batch(&mut batch, current).unwrap();
                self.acceptance_data_store.delete_batch(&mut batch, current).unwrap();
                self.block_transactions_store.delete_batch(&mut batch, current).unwrap();

                if let Some(&affiliated_proof_level) = keep_relations.get(&current) {
                    if statuses_write.get(current).optional().unwrap().is_some_and(|s| s.is_valid()) {
                        // We set the status to header-only only if it was previously set to a valid
                        // status. This is important since some proof headers might not have their status set
                        // and we would like to preserve this semantic (having a valid status implies that
                        // other parts of the code assume the existence of GD data etc.)
                        statuses_write.set_batch(&mut batch, current, StatusHeaderOnly).unwrap();
                    }

                    // delete relations and ghostdag unless current is in level 0 of the pruning proof
                    if affiliated_proof_level > 0 {
                        let mut staging_relations = StagingRelationsStore::new(&mut relations_write);
                        relations::delete_level_relations(MemoryWriter, &mut staging_relations, current).optional().unwrap();
                        staging_relations.commit(&mut batch).unwrap();
                        self.ghostdag_store.delete_batch(&mut batch, current).optional().unwrap();
                    }
                    // while we keep headers for keep relation blocks regardless,
                    // some of those relations blocks may accidentally have a pruning sample stored,
                    // delete those samples unless the block is a pruning block itself
                    if !keep_headers.contains(&current) {
                        self.pruning_samples_store.delete_batch(&mut batch, current).unwrap();
                    }
                } else {
                    // Count only blocks which get fully pruned including DAG relations
                    counter += 1;
                    // Prune data related to headers: relations, reachability, ghostdag
                    let mergeset = relations::delete_reachability_relations(
                        MemoryWriter, // Both stores are staging so we just pass a dummy writer
                        &mut staging_reachability_relations,
                        &staging_reachability,
                        current,
                    );
                    reachability::delete_block(&mut staging_reachability, current, &mut mergeset.iter().copied()).unwrap();
                    let mut staging_relations = StagingRelationsStore::new(&mut relations_write);
                    relations::delete_level_relations(MemoryWriter, &mut staging_relations, current).optional().unwrap();
                    staging_relations.commit(&mut batch).unwrap();

                    self.ghostdag_store.delete_batch(&mut batch, current).optional().unwrap();

                    // Remove additional header related data
                    self.daa_excluded_store.delete_batch(&mut batch, current).unwrap();
                    self.depth_store.delete_batch(&mut batch, current).unwrap();
                    // Remove status completely
                    statuses_write.delete_batch(&mut batch, current).unwrap();

                    if !keep_headers.contains(&current) {
                        // Prune the actual headers
                        self.headers_store.delete_batch(&mut batch, current).unwrap();

                        // We want to keep the pruning sample from POV for past pruning points
                        // so that pruning point queries keep working for blocks right after the current
                        // pruning point (keep_headers contains the past pruning points)
                        self.pruning_samples_store.delete_batch(&mut batch, current).unwrap();
                    }
                }

                let reachability_write = staging_reachability.commit(&mut batch).unwrap();
                staging_reachability_relations.commit(&mut batch).unwrap();

                // Flush the batch to the DB
                self.db.write(batch).unwrap();
                if self.config.uses_quhash() {
                    self.block_queue_store.invalidate_cache();
                }

                // Calling the drops explicitly after the batch is written in order to avoid possible errors.
                drop(reachability_write);
                drop(statuses_write);
                drop(reachability_relations_write);
                drop(relations_write);

                reachability_read = self.reachability_store.upgradable_read();
            }
        }

        drop(reachability_read);
        drop(prune_guard);

        info!("Header and Block pruning completed: traversed: {}, pruned {}", traversed, counter);
        info!(
            "Header and Block pruning stats: proof size: {}, pruning point and anticone: {}, unique headers in proof and windows: {}, pruning points in history: {}",
            proof.iter().map(|l| l.len()).sum::<usize>(),
            keep_blocks.len(),
            keep_relations.len(),
            keep_headers.len()
        );

        if self.config.enable_sanity_checks {
            self.assert_proof_rebuilding(proof, new_pruning_point);
            self.assert_data_rebuilding(data, new_pruning_point);
        }

        {
            // Set the retention checkpoint to the new retention root only after we successfully pruned its past
            let mut pruning_point_write = self.pruning_point_store.write();
            let mut batch = WriteBatch::default();
            pruning_point_write.set_retention_checkpoint(&mut batch, retention_period_root).unwrap();
            self.db.write(batch).unwrap();
            drop(pruning_point_write);
        }
        true
    }

    /// Adjusts the retention period root to latest pruning point sample that covers the retention period.
    /// This is the pruning point sample B such that B.timestamp <= retention_period_days_ago. This may return the old hash if
    /// the retention period cannot be covered yet with the node's current history.
    ///
    /// This function is expected to be called only when a new pruning point is determined and right before
    /// doing any pruning. Pruning point must be the new pruning point this node is advancing to.
    ///
    /// The returned retention_period_root is guaranteed to be in past(pruning_point) or the pruning point itself.
    pub fn advance_retention_period_root(&self, retention_period_root: Hash, pruning_point: Hash) -> Hash {
        match self.config.retention_period_days {
            // If the retention period wasn't set, immediately default to the pruning point.
            None => pruning_point,
            Some(retention_period_days) => {
                // The retention period in milliseconds we need to cover
                // Note: If retention period is set to an amount lower than what the new pruning point would cover
                // this function will simply return the new pruning point. The new pruning point passed as an argument
                // to this function serves as a clamp.
                let retention_period_ms = (retention_period_days * 86400.0 * 1000.0).ceil() as u64;

                // The target timestamp we would like to find a point below
                let sink_timestamp_as_current_time = self.get_sink_timestamp();
                let retention_period_root_ts_target = sink_timestamp_as_current_time.saturating_sub(retention_period_ms);

                // Iterate from the new pruning point to the prev retention root and search for the first point with enough days above it.
                // Note that prev retention root is always a past pruning point, so we can iterate via pruning samples until we reach it.
                let mut new_retention_period_root = pruning_point;

                trace!(
                    "Adjusting the retention period root to cover the required retention period. Target timestamp: {}",
                    retention_period_root_ts_target,
                );

                while new_retention_period_root != retention_period_root {
                    let block = new_retention_period_root;

                    let timestamp = self.headers_store.get_timestamp(block).unwrap();
                    trace!("block | timestamp = {} | {}", block, timestamp);
                    if timestamp <= retention_period_root_ts_target {
                        trace!("block {} timestamp {} >= {}", block, timestamp, retention_period_root_ts_target);
                        // We are now at a pruning point that is at or below our retention period target
                        break;
                    }

                    new_retention_period_root = self.pruning_samples_store.pruning_sample_from_pov(block).unwrap();
                }

                new_retention_period_root
            }
        }
    }

    fn get_sink_timestamp(&self) -> u64 {
        self.headers_store.get_timestamp(self.get_sink()).unwrap()
    }

    fn get_sink(&self) -> Hash {
        self.lkg_virtual_state.load().ghostdag_data.selected_parent
    }

    fn past_pruning_points(&self) -> BlockHashSet {
        (0..self.pruning_point_store.read().pruning_point_index().unwrap())
            .map(|index| self.past_pruning_points_store.get(index).unwrap())
            .collect()
    }

    fn confirm_pruning_depth_below_virtual(&self, pruning_point: Hash) -> bool {
        let virtual_state = self.virtual_stores.read().state.get().unwrap();
        let pp_bs = self.headers_store.get_blue_score(pruning_point).unwrap();
        virtual_state.ghostdag_data.blue_score >= pp_bs + self.config.params.pruning_depth()
    }

    fn assert_proof_rebuilding(&self, ref_proof: Arc<PruningPointProof>, new_pruning_point: Hash) {
        info!("Rebuilding the pruning proof after pruning data (sanity test)");
        let built_proof = match self.pruning_proof_manager.build_pruning_point_proof(new_pruning_point) {
            Ok(proof) => proof,
            Err(err) => {
                warn!("Skipping pruning proof rebuild sanity check: {err}");
                return;
            }
        };
        if ref_proof.len() != built_proof.len() {
            panic!("Rebuilt proof does not match the original one ({} ref vs. {} rebuilt levels)", ref_proof.len(), built_proof.len());
        }
        for (i, (ref_level, built_level)) in ref_proof.iter().zip(built_proof.iter()).enumerate() {
            if ref_level.iter().map(|h| h.hash).ne(built_level.iter().map(|h| h.hash)) {
                panic!("Rebuilt proof for level {} does not match the original one", i);
            }
        }
        info!("Proof was rebuilt successfully following pruning");
    }

    fn assert_data_rebuilding(&self, ref_data: Arc<PruningPointTrustedData>, new_pruning_point: Hash) {
        info!("Rebuilding pruning point trusted data (sanity test)");
        let virtual_state = self.lkg_virtual_state.load();
        let built_data = self
            .pruning_proof_manager
            .calculate_pruning_point_anticone_and_trusted_data(new_pruning_point, virtual_state.parents.iter().copied());
        assert_eq!(
            ref_data.anticone.iter().copied().collect::<BlockHashSet>(),
            built_data.anticone.iter().copied().collect::<BlockHashSet>()
        );
        assert_eq!(
            ref_data.daa_window_blocks.iter().map(|th| th.header.hash).collect::<BlockHashSet>(),
            built_data.daa_window_blocks.iter().map(|th| th.header.hash).collect::<BlockHashSet>()
        );
        assert_eq!(
            ref_data.ghostdag_blocks.iter().map(|gd| gd.hash).collect::<BlockHashSet>(),
            built_data.ghostdag_blocks.iter().map(|gd| gd.hash).collect::<BlockHashSet>()
        );
        info!("Trusted data was rebuilt successfully following pruning");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{config::ConfigBuilder, consensus::test_consensus::TestConsensus, model::stores::pruning::PruningStore};
    use kaspa_consensus_core::config::params::MAINNET_PARAMS;

    #[tokio::test]
    async fn prune_defers_without_advancing_checkpoint_when_virtual_is_shallow() {
        let config = ConfigBuilder::new(MAINNET_PARAMS).skip_proof_of_work().build();
        let consensus = TestConsensus::new(&config);
        let handles = consensus.init();
        let point: Hash = 1u64.into();
        let status = consensus.add_empty_utxo_valid_block_with_parents(point, vec![config.genesis.hash]).await.unwrap();
        assert!(status.has_block_body());
        consensus.shutdown(handles);

        // Set up an already published point whose anticone has not finalized yet.
        let processor = &consensus.pruning_processor;
        let _point_guard = processor.pruning_point_update.lock();
        processor.pruning_point_store.write().set(point, 1).unwrap();
        assert!(!processor.prune(point, point));
        assert_eq!(processor.pruning_point_store.read().retention_checkpoint().unwrap(), config.genesis.hash);
    }
}

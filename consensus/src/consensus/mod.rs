pub mod cache_policy_builder;
pub mod ctl;
pub mod factory;
mod quhash_export;
pub(crate) mod quhash_import;
pub mod services;
pub mod storage;
pub mod test_consensus;

#[cfg(feature = "devnet-prealloc")]
mod utxo_set_override;

use crate::{
    config::Config,
    errors::{BlockProcessResult, RuleError},
    model::{
        services::reachability::ReachabilityService,
        stores::{
            DB,
            acceptance_data::AcceptanceDataStoreReader,
            block_transactions::BlockTransactionsStoreReader,
            daa::DaaStoreReader,
            ghostdag::{GhostdagData, GhostdagStoreReader},
            headers::{CompactHeaderData, HeaderStoreReader},
            headers_selected_tip::HeadersSelectedTipStoreReader,
            past_pruning_points::PastPruningPointsStoreReader,
            pruning::PruningStoreReader,
            relations::RelationsStoreReader,
            statuses::StatusesStoreReader,
            tips::{TipsStore, TipsStoreReader},
            utxo_set::UtxoSetStoreReader,
            virtual_state::VirtualState,
        },
    },
    pipeline::{
        ProcessingCounters,
        body_processor::BlockBodyProcessor,
        deps_manager::{BlockProcessingMessage, BlockResultSender, BlockTask, VirtualStateProcessingMessage},
        header_processor::HeaderProcessor,
        pruning_processor::processor::{PruningProcessingMessage, PruningProcessor},
        virtual_processor::{VirtualStateProcessor, errors::PruningImportResult},
    },
    processes::{
        ghostdag::ordering::SortableBlock,
        window::{WindowManager, WindowType},
    },
};
use kaspa_consensus_core::{
    BlockHashSet, BlueWorkType, ChainPath, HashMapCustomHasher,
    acceptance_data::{AcceptanceData, MergedBlockContext, MergesetBlockAcceptanceData},
    api::{
        BlockValidationFutures, ConsensusApi, ConsensusStats,
        args::{TransactionValidationArgs, TransactionValidationBatchArgs},
        stats::BlockCount,
    },
    block::{Block, BlockTemplate, TemplateBuildMode, TemplateTransactionSelector, VirtualStateApproxId},
    blockhash::BlockHashExtensions,
    blockstatus::BlockStatus,
    coinbase::MinerData,
    daa_score_timestamp::DaaScoreTimestamp,
    errors::{
        coinbase::CoinbaseResult,
        consensus::{ConsensusError, ConsensusResult},
        difficulty::DifficultyError,
        pruning::PruningImportError,
        tx::TxResult,
    },
    header::Header,
    mass::{ContextualMasses, NonContextualMasses},
    merkle::calc_hash_merkle_root,
    mining_rules::MiningRules,
    muhash::MuHashExtensions,
    network::NetworkType,
    pruning::{PruningPointProof, PruningPointTrustedData, PruningPointsList, PruningProofMetadata},
    trusted::{ExternalGhostdagData, TrustedBlock},
    tx::{
        MutableTransaction, Transaction, TransactionId, TransactionIndexType, TransactionOutpoint, TransactionQueryResult,
        TransactionType, UtxoEntry,
    },
};
use kaspa_consensus_notify::root::ConsensusNotificationRoot;

use crossbeam_channel::{
    Receiver as CrossbeamReceiver, Sender as CrossbeamSender, bounded as bounded_crossbeam, unbounded as unbounded_crossbeam,
};
use itertools::Itertools;
use kaspa_consensusmanager::{SessionLock, SessionReadGuard};

use kaspa_database::prelude::StoreResultExt;
use kaspa_hashes::Hash;
use kaspa_muhash::MuHash;
use kaspa_txscript::caches::TxScriptCacheCounters;
use kaspa_utils::arc::ArcExtensions;
use rayon::iter::{IntoParallelRefIterator, ParallelIterator};
use rocksdb::WriteBatch;

use std::{
    cmp,
    cmp::Reverse,
    collections::{BinaryHeap, HashSet, VecDeque},
    future::Future,
    iter::once,
    ops::Deref,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
};
use tokio::sync::oneshot;

use self::{services::ConsensusServices, storage::ConsensusStorage};

use crate::model::stores::selected_chain::SelectedChainStoreReader;

pub struct Consensus {
    // DB
    db: Arc<DB>,

    // Channels
    block_sender: CrossbeamSender<BlockProcessingMessage>,

    // Processors
    pub(super) header_processor: Arc<HeaderProcessor>,
    pub(super) body_processor: Arc<BlockBodyProcessor>,
    pub(super) virtual_processor: Arc<VirtualStateProcessor>,
    pub(super) pruning_processor: Arc<PruningProcessor>,

    // Storage
    pub(super) storage: Arc<ConsensusStorage>,

    // Services and managers
    pub(super) services: Arc<ConsensusServices>,

    // Pruning lock
    pruning_lock: SessionLock,
    quhash_import_lock: Arc<tokio::sync::Mutex<()>>,

    // Notification management
    notification_root: Arc<ConsensusNotificationRoot>,

    // Counters
    counters: Arc<ProcessingCounters>,

    // Config
    config: Arc<Config>,

    // Other
    creation_timestamp: u64,

    // Signals
    is_consensus_exiting: Arc<AtomicBool>,
}

impl Deref for Consensus {
    type Target = ConsensusStorage;

    fn deref(&self) -> &Self::Target {
        &self.storage
    }
}

/// Validate a streamed pruning-point UTXO chunk before either persisting it or
/// incorporating it into the authenticated MuHash. The caller supplies a lookup
/// against the already imported prefix, keeping memory bounded to this chunk.
fn validate_pruning_point_utxo_chunk<I, F>(outpoints: I, mut is_already_imported: F) -> PruningImportResult<()>
where
    I: IntoIterator<Item = TransactionOutpoint>,
    F: FnMut(&TransactionOutpoint) -> Result<bool, String>,
{
    let outpoints = outpoints.into_iter();
    let mut chunk_outpoints = HashSet::with_capacity(outpoints.size_hint().0);
    for outpoint in outpoints {
        if !chunk_outpoints.insert(outpoint) || is_already_imported(&outpoint).map_err(PruningImportError::UtxoSetImportError)? {
            return Err(PruningImportError::DuplicateUtxoOutpoint(outpoint.to_string()));
        }
    }
    Ok(())
}

impl Consensus {
    pub fn new(
        db: Arc<DB>,
        config: Arc<Config>,
        pruning_lock: SessionLock,
        notification_root: Arc<ConsensusNotificationRoot>,
        counters: Arc<ProcessingCounters>,
        tx_script_cache_counters: Arc<TxScriptCacheCounters>,
        creation_timestamp: u64,
        mining_rules: Arc<MiningRules>,
    ) -> Self {
        let storage = ConsensusStorage::new(db.clone(), config.clone());
        Self::with_stores(
            db,
            config,
            storage,
            pruning_lock,
            notification_root,
            counters,
            tx_script_cache_counters,
            creation_timestamp,
            mining_rules,
        )
    }

    fn with_stores(
        db: Arc<DB>,
        config: Arc<Config>,
        storage: Arc<ConsensusStorage>,
        pruning_lock: SessionLock,
        notification_root: Arc<ConsensusNotificationRoot>,
        counters: Arc<ProcessingCounters>,
        tx_script_cache_counters: Arc<TxScriptCacheCounters>,
        creation_timestamp: u64,
        mining_rules: Arc<MiningRules>,
    ) -> Self {
        let params = &config.params;
        let perf_params = &config.perf;
        let is_consensus_exiting: Arc<AtomicBool> = Arc::new(AtomicBool::new(false));

        //
        // Services and managers
        //

        let services = ConsensusServices::new(
            db.clone(),
            storage.clone(),
            config.clone(),
            tx_script_cache_counters,
            is_consensus_exiting.clone(),
        );

        //
        // Processor channels
        //

        let (sender, receiver): (CrossbeamSender<BlockProcessingMessage>, CrossbeamReceiver<BlockProcessingMessage>) =
            unbounded_crossbeam();
        let (body_sender, body_receiver): (CrossbeamSender<BlockProcessingMessage>, CrossbeamReceiver<BlockProcessingMessage>) =
            unbounded_crossbeam();
        let (virtual_sender, virtual_receiver): (
            CrossbeamSender<VirtualStateProcessingMessage>,
            CrossbeamReceiver<VirtualStateProcessingMessage>,
        ) = unbounded_crossbeam();
        let (pruning_sender, pruning_receiver): (
            CrossbeamSender<PruningProcessingMessage>,
            CrossbeamReceiver<PruningProcessingMessage>,
        ) = bounded_crossbeam(2);

        //
        // Thread-pools
        //

        // Pool for header and body processors
        let block_processors_pool = Arc::new(
            rayon::ThreadPoolBuilder::new()
                .num_threads(perf_params.block_processors_num_threads)
                .thread_name(|i| format!("block-pool-{i}"))
                .build()
                .unwrap(),
        );
        // We need a dedicated thread-pool for the virtual processor to avoid possible deadlocks probably caused by the
        // combined usage of `par_iter` (in virtual processor) and `rayon::spawn` (in header/body processors).
        // See for instance https://github.com/rayon-rs/rayon/issues/690
        let virtual_pool = Arc::new(
            rayon::ThreadPoolBuilder::new()
                .num_threads(perf_params.virtual_processor_num_threads)
                .thread_name(|i| format!("virtual-pool-{i}"))
                .build()
                .unwrap(),
        );

        //
        // Pipeline processors
        //

        let header_processor = Arc::new(HeaderProcessor::new(
            receiver,
            body_sender,
            block_processors_pool.clone(),
            params,
            db.clone(),
            &storage,
            &services,
            pruning_lock.clone(),
            counters.clone(),
        ));

        let body_processor = Arc::new(BlockBodyProcessor::new(
            body_receiver,
            virtual_sender,
            block_processors_pool,
            params,
            db.clone(),
            &storage,
            &services,
            pruning_lock.clone(),
            notification_root.clone(),
            counters.clone(),
        ));

        let virtual_processor = Arc::new(VirtualStateProcessor::new(
            virtual_receiver,
            pruning_sender,
            pruning_receiver.clone(),
            virtual_pool,
            params,
            db.clone(),
            &storage,
            &services,
            pruning_lock.clone(),
            notification_root.clone(),
            counters.clone(),
            mining_rules,
        ));

        let pruning_processor = Arc::new(PruningProcessor::new(
            pruning_receiver,
            db.clone(),
            &storage,
            &services,
            pruning_lock.clone(),
            config.clone(),
            is_consensus_exiting.clone(),
        ));

        // Ensure the relations stores are initialized
        header_processor.init();
        // Ensure that some pruning point is registered
        virtual_processor.init();

        // Ensure that genesis was processed
        if config.process_genesis {
            header_processor.process_genesis();
            body_processor.process_genesis();
            virtual_processor.process_genesis();
        }

        let this = Self {
            db,
            block_sender: sender,
            header_processor,
            body_processor,
            virtual_processor,
            pruning_processor,
            storage,
            services,
            pruning_lock,
            quhash_import_lock: Default::default(),
            notification_root,
            counters,
            config,
            creation_timestamp,
            is_consensus_exiting,
        };

        // Fresh QuHash stores initialize these rows in the pruning-point
        // batch. Existing candidate rows are checked before opening and must
        // never be repaired by the legacy default-value upgrades.
        if !this.config.uses_quhash() {
            this.run_database_upgrades();
        }

        this
    }

    /// A procedure for calling database upgrades which are self-contained (i.e., do not require knowing the DB version)
    fn run_database_upgrades(&self) {
        // Upgrade to initialize the new retention root field correctly
        self.retention_root_database_upgrade();
        self.consensus_transitional_flags_upgrade();
    }

    fn retention_root_database_upgrade(&self) {
        let mut pruning_point_store = self.pruning_point_store.write();
        if pruning_point_store.retention_period_root().optional().unwrap().is_none() {
            let mut batch = rocksdb::WriteBatch::default();
            if self.config.is_archival {
                // The retention checkpoint is what was previously known as history root
                let retention_checkpoint = pruning_point_store.retention_checkpoint().unwrap();
                pruning_point_store.set_retention_period_root(&mut batch, retention_checkpoint).unwrap();
            } else {
                // For non-archival nodes the retention root was the pruning point
                let pruning_point = pruning_point_store.pruning_point().unwrap();
                pruning_point_store.set_retention_period_root(&mut batch, pruning_point).unwrap();
            }
            self.db.write(batch).unwrap();
        }
    }

    fn consensus_transitional_flags_upgrade(&self) {
        // Write the defaults to the internal storage so they will remain in cache
        // *For a new staging consensus these flags will be updated again explicitly*
        let mut batch = rocksdb::WriteBatch::default();
        let mut pruning_meta_write = self.storage.pruning_meta_stores.write();
        if pruning_meta_write.is_anticone_fully_synced() {
            pruning_meta_write.set_body_missing_anticone(&mut batch, vec![]).unwrap();
        }
        if pruning_meta_write.pruning_utxoset_stable_flag() {
            pruning_meta_write.set_pruning_utxoset_stable_flag(&mut batch, true).unwrap();
        }
        self.db.write(batch).unwrap();
    }

    pub fn run_processors(&self) -> Vec<JoinHandle<()>> {
        // Spawn the asynchronous processors.
        let header_processor = self.header_processor.clone();
        let body_processor = self.body_processor.clone();
        let virtual_processor = self.virtual_processor.clone();
        let pruning_processor = self.pruning_processor.clone();

        vec![
            thread::Builder::new().name("header-processor".to_string()).spawn(move || header_processor.worker()).unwrap(),
            thread::Builder::new().name("body-processor".to_string()).spawn(move || body_processor.worker()).unwrap(),
            thread::Builder::new().name("virtual-processor".to_string()).spawn(move || virtual_processor.worker()).unwrap(),
            thread::Builder::new().name("pruning-processor".to_string()).spawn(move || pruning_processor.worker()).unwrap(),
        ]
    }

    /// Acquires a consensus session, blocking data-pruning from occurring until released
    pub fn acquire_session(&self) -> SessionReadGuard<'_> {
        self.pruning_lock.blocking_read()
    }

    fn validate_and_insert_block_impl(
        &self,
        task: BlockTask,
    ) -> (
        impl Future<Output = BlockProcessResult<BlockStatus>> + 'static,
        impl Future<Output = BlockProcessResult<BlockStatus>> + 'static,
    ) {
        let (btx, brx): (BlockResultSender, _) = oneshot::channel();
        let (vtx, vrx): (BlockResultSender, _) = oneshot::channel();
        self.block_sender.send(BlockProcessingMessage::Process(task, btx, vtx)).unwrap();
        self.counters.blocks_submitted.fetch_add(1, Ordering::Relaxed);
        (async { brx.await.unwrap() }, async { vrx.await.unwrap() })
    }

    pub fn body_tips(&self) -> BlockHashSet {
        self.body_tips_store.read().get().unwrap().read().clone()
    }

    pub fn block_status(&self, hash: Hash) -> BlockStatus {
        self.statuses_store.read().get(hash).unwrap()
    }

    pub fn session_lock(&self) -> SessionLock {
        self.pruning_lock.clone()
    }

    pub fn notification_root(&self) -> Arc<ConsensusNotificationRoot> {
        self.notification_root.clone()
    }

    pub fn processing_counters(&self) -> &Arc<ProcessingCounters> {
        &self.counters
    }

    pub fn signal_exit(&self) {
        self.is_consensus_exiting.store(true, Ordering::Relaxed);
        self.block_sender.send(BlockProcessingMessage::Exit).unwrap();
    }

    pub fn shutdown(&self, wait_handles: Vec<JoinHandle<()>>) {
        self.signal_exit();
        // Wait for async consensus processors to exit
        for handle in wait_handles {
            handle.join().unwrap();
        }
    }

    /// Validates that a valid block *header* exists for `hash`
    fn validate_block_exists(&self, hash: Hash) -> Result<(), ConsensusError> {
        if match self.statuses_store.read().get(hash).optional().unwrap() {
            Some(status) => status.is_valid(),
            None => false,
        } {
            Ok(())
        } else {
            Err(ConsensusError::HeaderNotFound(hash))
        }
    }

    fn estimate_network_hashes_per_second_impl(&self, ghostdag_data: &GhostdagData, window_size: usize) -> ConsensusResult<u64> {
        let window = match self.services.window_manager.block_window(ghostdag_data, WindowType::VaryingWindow(window_size)) {
            Ok(w) => w,
            Err(RuleError::InsufficientDaaWindowSize(s)) => return Err(DifficultyError::InsufficientWindowData(s).into()),
            Err(e) => return Err(ConsensusError::GeneralOwned(e.to_string())),
        };
        Ok(self.services.window_manager.estimate_network_hashes_per_second(window)?)
    }

    fn pruning_point_compact_headers(&self) -> Vec<(Hash, CompactHeaderData)> {
        // PRUNE SAFETY: index is monotonic and past pruning point headers are expected permanently
        let (pruning_point, pruning_index) = self.pruning_point_store.read().pruning_point_and_index().unwrap();
        (0..pruning_index)
            .map(|index| self.past_pruning_points_store.get(index).unwrap())
            .chain(once(pruning_point))
            .map(|hash| (hash, self.headers_store.get_compact_header_data(hash).unwrap()))
            .collect_vec()
    }

    /// See: intrusive_pruning_point_update implementation below for details
    fn validate_and_commit_pruning_catchup(&self, new_pruning_point: Hash, syncer_sink: Hash) -> ConsensusResult<()> {
        let _prune_guard = self.pruning_lock.blocking_read();
        self.validate_block_exists(new_pruning_point)?;
        self.validate_block_exists(syncer_sink)?;

        // Serialize with ordinary pruning advancement and header tip publication.
        let mut pruning_point_write = self.pruning_point_store.write();
        let headers_tip_read = self.headers_selected_tip_store.read();
        let storage = |error: kaspa_database::prelude::StoreError| ConsensusError::GeneralOwned(format!("pruning catch-up: {error}"));
        let (old_pruning_point, old_pp_index) = pruning_point_write.pruning_point_and_index().map_err(storage)?;
        let pruning_manager = &self.services.pruning_point_manager;
        if !pruning_manager.is_valid_pruning_point(new_pruning_point, headers_tip_read.get().map_err(storage)?.hash) {
            return Err(ConsensusError::General("pruning point does not coincide with the synced header selected tip"));
        }
        if !pruning_manager.is_valid_pruning_point(new_pruning_point, syncer_sink) {
            return Err(ConsensusError::General("pruning point does not coincide with the syncer's sink (virtual selected parent)"));
        }
        // Preserve the catch-up depth check against the headers as well as local GHOSTDAG data.
        let candidate = self.headers_store.get_header(new_pruning_point).map_err(storage)?;
        let candidate_score = candidate.blue_score;
        let syncer_score = self.headers_store.get_header(syncer_sink).map_err(storage)?.blue_score;
        if syncer_score.saturating_sub(candidate_score) < self.config.pruning_depth() {
            return Err(ConsensusError::General("declared pruning point is not of sufficient depth"));
        }
        let pruning_points_to_add =
            self.get_and_verify_path_to_new_pruning_point(old_pruning_point, new_pruning_point, syncer_sink)?;
        let new_pp_index = old_pp_index + pruning_points_to_add.len() as u64;
        pruning_manager
            .validate_pruning_point_history(new_pruning_point, new_pp_index, syncer_sink, |idx| {
                // The proposed points are ordered newest first, above the stored history.
                if idx > old_pp_index { Some(pruning_points_to_add[(new_pp_index - idx) as usize]) } else { None }
            })
            .map_err(|e| ConsensusError::GeneralOwned(format!("past pruning points do not form a valid chain: {}", e)))?;

        // Finish fallible checks before any batch operations update store caches.
        let mut anticone = self.services.dag_traversal_manager.anticone(new_pruning_point, [syncer_sink].into_iter(), None)?;
        anticone.push(new_pruning_point);

        let mut pruning_meta_write = self.pruning_meta_stores.write();
        let mut batch = WriteBatch::default();
        // Stage the placeholder on private store views. A failed write leaves
        // the current point, tips, generation and last-known-good view intact.
        let mut point = pruning_point_write.clone_with_new_cache();
        let history = self.past_pruning_points_store.clone_with_new_cache(kaspa_database::prelude::CachePolicy::Empty);
        let retention_period_root = point.retention_period_root().map_err(storage)?;
        point.set_batch(&mut batch, new_pruning_point, new_pp_index).map_err(storage)?;
        for (i, &past_pp) in pruning_points_to_add.iter().rev().enumerate() {
            history.insert_batch(&mut batch, old_pp_index + i as u64 + 1, past_pp).map_err(storage)?;
        }

        // For archival nodes, keep the retention root in place
        if !self.config.is_archival {
            let adjusted_retention_period_root =
                self.pruning_processor.advance_retention_period_root(retention_period_root, new_pruning_point);
            point.set_retention_period_root(&mut batch, adjusted_retention_period_root).map_err(storage)?;
        }

        // Update virtual state based to the new pruning point
        // Updating of the utxoset is done separately as it requires downloading the new utxoset in its entirety.
        let virtual_parents = vec![new_pruning_point];
        let virtual_state = Arc::new(VirtualState {
            parents: virtual_parents.clone(),
            ghostdag_data: self.services.ghostdag_manager.ghostdag(&virtual_parents),
            utxo_commitment: if self.config.uses_quhash() {
                crate::model::stores::virtual_state::UtxoCommitment::QuHash(candidate.utxo_commitment)
            } else {
                Default::default()
            },
            ..VirtualState::default()
        });
        let mut tips_write = self.body_tips_store.write();
        let mut tips = tips_write.clone_with_new_cache();
        tips.delete_all_tips(&mut batch).map_err(storage)?;
        tips.init_batch(&mut batch, &virtual_parents).map_err(storage)?;
        let mut virtual_stores = self.virtual_stores.write();
        let selected_chain = self.selected_chain_store.write();
        selected_chain.stage_init_with_pruning_point(&mut batch, new_pruning_point).map_err(storage)?;
        pruning_meta_write.stage_import(&mut batch, &anticone).map_err(storage)?;
        virtual_stores
            .state
            .commit_batch_after(batch, virtual_state, || {
                *pruning_point_write = point;
                *tips_write = tips;
                selected_chain.invalidate_cache();
                pruning_meta_write.import_committed(anticone);
            })
            .map_err(storage)?;
        drop(pruning_meta_write);
        drop(headers_tip_read);
        drop(pruning_point_write);
        Ok(())
    }

    /// Verify that the new pruning point can be safely imported
    /// and return all new pruning point on path to it that needs to be updated in consensus
    fn get_and_verify_path_to_new_pruning_point(
        &self,
        old_pruning_point: Hash,
        new_pruning_point: Hash,
        syncer_sink: Hash,
    ) -> ConsensusResult<VecDeque<Hash>> {
        // Let B.sp denote the selected parent of a block B, let f be the finality depth, and let p be the pruning depth.
        // The new pruning point P can be "finalized" into consensus if:
        // 1) P satisfies P.blue_score>Nf and selected_parent(P).blue_score<=NF
        // where N is some integer (i.e. it is a valid pruning point based on score)
        let Ok(candidate_ghostdag_data) = self.get_ghostdag_data(new_pruning_point) else {
            return Err(ConsensusError::General(
                "Catchup cannot be continued since the syncer pruning point could not be confirmed to be a valid pruning point",
            ));
        };
        let Ok(selected_parent_ghostdag_data) = self.get_ghostdag_data(candidate_ghostdag_data.selected_parent) else {
            return Err(ConsensusError::General(
                "Catchup cannot be continued since the syncer pruning point could not be confirmed to be a valid pruning point",
            ));
        };
        self.services
            .pruning_point_manager
            .is_pruning_sample(
                candidate_ghostdag_data.blue_score,
                selected_parent_ghostdag_data.blue_score,
                self.config.params.finality_depth(),
            )
            .then_some(())
            .ok_or(ConsensusError::General("the alleged pruning point is not a valid pruning point, aborting catchup attempt"))?;

        // The chain iterator requires the old point to be on the sink's selected chain.
        // This also prevents a stale IBD attempt from replacing a newer local point.
        if old_pruning_point == new_pruning_point
            || !self.services.reachability_service.is_chain_ancestor_of(old_pruning_point, new_pruning_point)
        {
            return Err(ConsensusError::General("new pruning point does not advance the local pruning point"));
        }

        // Note that the function below also updates the pruning samples,
        // and implicitly confirms any pruning point pointed at en route to virtual is a pruning sample.
        // it is emphasized that updating pruning samples for individual blocks is not harmful
        // even if the verification ultimately does not succeed.
        let mut pruning_points_to_add =
            self.services.pruning_point_manager.pruning_points_on_path_to_syncer_sink(old_pruning_point, syncer_sink).map_err(
                |e: PruningImportError| {
                    ConsensusError::GeneralOwned(format!("pruning points en route to syncer sink do not form a valid chain: {}", e))
                },
            )?;
        // next we filter the returned list so it contains only the pruning point that must be introduced to consensus

        // Remove the excess pruning points before the old pruning point
        while let Some(past_pp) = pruning_points_to_add.pop_back() {
            if past_pp == old_pruning_point {
                break;
            }
        }
        if pruning_points_to_add.is_empty() {
            return Err(ConsensusError::General("old pruning points is inconsistent with synced headers"));
        }
        // Remove the excess pruning points beyond the new pruning_point
        while let Some(&future_pp) = pruning_points_to_add.front() {
            if future_pp == new_pruning_point {
                break;
            }
            // Here we only pop_front after checking as we want the new pruning_point to stay in the list
            pruning_points_to_add.pop_front();
        }
        if pruning_points_to_add.is_empty() {
            return Err(ConsensusError::General("new pruning point is inconsistent with synced headers"));
        }
        Ok(pruning_points_to_add)
    }
}

impl ConsensusApi for Consensus {
    fn build_block_template(
        &self,
        miner_data: MinerData,
        tx_selector: Box<dyn TemplateTransactionSelector>,
        build_mode: TemplateBuildMode,
    ) -> Result<BlockTemplate, RuleError> {
        if !self.config.uses_quhash() {
            return self.virtual_processor.build_block_template(miner_data, tx_selector, build_mode);
        }
        let generation = self.utxo_set_generation();
        if self.is_consensus_in_transitional_ibd_state() {
            return Err(RuleError::PruningImportInProgress);
        }
        let template = self.virtual_processor.build_block_template(miner_data, tx_selector, build_mode)?;
        let meta = self.pruning_meta_stores.read();
        if meta.utxo_set_generation() != generation || meta.is_in_transitional_ibd_state() {
            return Err(RuleError::PruningImportInProgress);
        }
        Ok(template)
    }

    fn validate_and_insert_block(&self, block: Block) -> BlockValidationFutures {
        let (block_task, virtual_state_task) = self.validate_and_insert_block_impl(BlockTask::Ordinary { block });
        BlockValidationFutures { block_task: Box::pin(block_task), virtual_state_task: Box::pin(virtual_state_task) }
    }

    fn validate_and_insert_trusted_block(&self, tb: TrustedBlock) -> BlockValidationFutures {
        let (block_task, virtual_state_task) = self.validate_and_insert_block_impl(BlockTask::Trusted { block: tb.block });
        BlockValidationFutures { block_task: Box::pin(block_task), virtual_state_task: Box::pin(virtual_state_task) }
    }

    fn validate_mempool_transaction(&self, transaction: &mut MutableTransaction, args: &TransactionValidationArgs) -> TxResult<()> {
        self.virtual_processor.validate_mempool_transaction(transaction, args)?;
        Ok(())
    }

    fn validate_mempool_transactions_in_parallel(
        &self,
        transactions: &mut [MutableTransaction],
        args: &TransactionValidationBatchArgs,
    ) -> Vec<TxResult<()>> {
        self.virtual_processor.validate_mempool_transactions_in_parallel(transactions, args)
    }

    fn populate_mempool_transaction(&self, transaction: &mut MutableTransaction) -> TxResult<()> {
        self.virtual_processor.populate_mempool_transaction(transaction)?;
        Ok(())
    }

    fn populate_mempool_transactions_in_parallel(&self, transactions: &mut [MutableTransaction]) -> Vec<TxResult<()>> {
        self.virtual_processor.populate_mempool_transactions_in_parallel(transactions)
    }

    fn calculate_transaction_non_contextual_masses(&self, transaction: &Transaction) -> NonContextualMasses {
        self.services.mass_calculator.calc_non_contextual_masses(transaction)
    }

    fn calculate_transaction_contextual_masses(&self, transaction: &MutableTransaction) -> Option<ContextualMasses> {
        self.services.mass_calculator.calc_contextual_masses(&transaction.as_verifiable())
    }

    fn get_stats(&self) -> ConsensusStats {
        // This method is designed to return stats asap and not depend on locks which
        // might take time to acquire
        ConsensusStats {
            block_counts: self.estimate_block_count(),
            // This call acquires the tips store read lock which is expected to be fast. If this
            // turns out to be not fast enough then we should maintain an atomic integer holding this value
            num_tips: self.get_tips_len() as u64,
            virtual_stats: self.lkg_virtual_state.load().as_ref().into(),
        }
    }

    fn get_virtual_daa_score(&self) -> u64 {
        self.lkg_virtual_state.load().daa_score
    }

    fn get_virtual_bits(&self) -> u32 {
        self.lkg_virtual_state.load().bits
    }

    fn get_virtual_past_median_time(&self) -> u64 {
        self.lkg_virtual_state.load().past_median_time
    }

    fn get_virtual_merge_depth_root(&self) -> Option<Hash> {
        // TODO: consider saving the merge depth root as part of virtual state
        let pruning_point = self.pruning_point_store.read().pruning_point().unwrap();
        let virtual_state = self.lkg_virtual_state.load();
        let virtual_ghostdag_data = &virtual_state.ghostdag_data;
        let root = self.services.depth_manager.calc_merge_depth_root(virtual_ghostdag_data, pruning_point);
        if root.is_origin() { None } else { Some(root) }
    }

    fn get_virtual_merge_depth_blue_work_threshold(&self) -> BlueWorkType {
        // PRUNE SAFETY: merge depth root is never close to being pruned (in terms of block depth)
        self.get_virtual_merge_depth_root().map_or(BlueWorkType::ZERO, |root| self.ghostdag_store.get_blue_work(root).unwrap())
    }

    fn get_sink(&self) -> Hash {
        self.lkg_virtual_state.load().ghostdag_data.selected_parent
    }

    fn get_sink_timestamp(&self) -> u64 {
        self.headers_store.get_timestamp(self.get_sink()).unwrap()
    }

    fn get_sink_blue_score(&self) -> u64 {
        self.headers_store.get_blue_score(self.get_sink()).unwrap()
    }

    fn get_sink_daa_score_timestamp(&self) -> DaaScoreTimestamp {
        let sink = self.get_sink();
        let compact = self.headers_store.get_compact_header_data(sink).unwrap();
        DaaScoreTimestamp { daa_score: compact.daa_score, timestamp: compact.timestamp }
    }

    fn get_current_block_color(&self, hash: Hash) -> Option<bool> {
        self.get_merged_block_context(hash).ok().flatten().map(|context| context.is_blue)
    }

    /// Find the merging chain block relative to one captured sink.
    fn get_merged_block_context(&self, hash: Hash) -> ConsensusResult<Option<MergedBlockContext>> {
        let _guard = self.pruning_lock.blocking_read();
        self.validate_block_exists(hash)?;

        if !self.services.reachability_service.is_dag_ancestor_of(self.get_retention_period_root(), hash) {
            return Err(ConsensusError::General("the queried hash does not have retention root in its past"));
        }
        let sink = self.get_sink();
        if hash == sink || !self.services.reachability_service.is_dag_ancestor_of(hash, sink) {
            return Ok(None);
        }

        let sink_blue_score = self.get_header(sink)?.blue_score;
        let mut heap: BinaryHeap<Reverse<SortableBlock>> = BinaryHeap::new();
        let mut visited = BlockHashSet::new();
        for child in self.get_block_children(hash).ok_or(ConsensusError::MissingData(hash))? {
            if visited.insert(child) {
                let blue_work = self.get_header(child)?.blue_work;
                heap.push(Reverse(SortableBlock::new(child, blue_work)));
            }
        }

        while let Some(Reverse(SortableBlock { hash: descendant, .. })) = heap.pop() {
            if self.services.reachability_service.is_chain_ancestor_of(descendant, sink) {
                let data = self.get_ghostdag_data(descendant)?;
                let is_blue = if data.mergeset_blues.contains(&hash) {
                    true
                } else if data.mergeset_reds.contains(&hash) {
                    false
                } else {
                    kaspa_core::warn!("DAG topology inconsistency: {descendant} is expected to be a merging block of {hash}");
                    return Ok(None);
                };
                return Ok(Some(MergedBlockContext {
                    merging_chain_block_hash: descendant,
                    is_blue,
                    confirmation_count: sink_blue_score.saturating_sub(data.blue_score),
                }));
            }
            for child in self.get_block_children(descendant).ok_or(ConsensusError::MissingData(descendant))? {
                if visited.insert(child) {
                    let blue_work = self.get_header(child)?.blue_work;
                    heap.push(Reverse(SortableBlock::new(child, blue_work)));
                }
            }
        }
        Ok(None)
    }

    fn get_merged_blue_reward(&self, hash: Hash, merging_block: Hash) -> ConsensusResult<u64> {
        let _guard = self.pruning_lock.blocking_read();
        let merger = self.get_ghostdag_data(merging_block)?;
        if !merger.mergeset_blues.contains(&hash) {
            return Err(ConsensusError::General("the block is not blue in the specified merging context"));
        }

        // Reuse the retained acceptance data and UTXO inquirer. Compute the actual
        // fees in this accepting context, not output positions or payout-script equality.
        // This follows CoinbaseManager::expected_coinbase_transaction without
        // revalidating transactions or changing consensus issuance.
        let accepted_reward =
            |accepting: Hash, rewarded: Hash, acceptance: &AcceptanceData, include_subsidy: bool| -> ConsensusResult<u64> {
                let data =
                    acceptance.iter().find(|entry| entry.block_hash == rewarded).ok_or(ConsensusError::MissingData(rewarded))?;
                let subsidy = if include_subsidy {
                    let block = self.get_block(rewarded)?;
                    let coinbase = block.transactions.first().ok_or(ConsensusError::MissingData(rewarded))?;
                    self.services
                        .coinbase_manager
                        .deserialize_coinbase_payload(&coinbase.payload)
                        .map_err(|err| ConsensusError::GeneralOwned(err.to_string()))?
                        .subsidy
                } else {
                    0
                };
                if data.accepted_transactions.iter().all(|tx| tx.index_within_block == 0) {
                    return Ok(subsidy);
                }
                let txs = self.virtual_processor.get_populated_transactions_by_block_acceptance_data(None, data.clone(), accepting)?;
                txs.iter().filter(|tx| !tx.tx.is_coinbase()).try_fold(subsidy, |total, tx| {
                    let input = tx.entries.iter().try_fold(0u64, |sum, entry| sum.checked_add(entry.as_ref()?.amount));
                    let output = tx.tx.outputs.iter().try_fold(0u64, |sum, output| sum.checked_add(output.value));
                    input
                        .zip(output)
                        .and_then(|(input, output)| input.checked_sub(output))
                        .and_then(|fee| total.checked_add(fee))
                        .ok_or(ConsensusError::General("incomplete or invalid retained reward accounting"))
                })
            };

        let non_daa =
            self.daa_excluded_store.get_mergeset_non_daa(merging_block).map_err(|_| ConsensusError::MissingData(merging_block))?;
        // Non-DAA blues do not get their own output. A zero-reward blue also
        // gets no output, so its reported reward is zero.
        let mut reward = if non_daa.contains(&hash) {
            0
        } else {
            let acceptance = self.get_block_acceptance_data(merging_block)?;
            accepted_reward(merging_block, hash, &acceptance, true)?
        };

        // Only the selected parent in the captured merger gets its own red
        // aggregate. Never read the current sink again after finding the merger.
        if merger.selected_parent == hash {
            let own = self.get_ghostdag_data(hash)?;
            if !own.mergeset_reds.is_empty() {
                let acceptance = self.get_block_acceptance_data(hash)?;
                let non_daa = self.daa_excluded_store.get_mergeset_non_daa(hash).map_err(|_| ConsensusError::MissingData(hash))?;
                for red in own.mergeset_reds {
                    let amount = accepted_reward(hash, red, &acceptance, !non_daa.contains(&red))?;
                    reward = reward.checked_add(amount).ok_or(ConsensusError::General("reward amount overflow"))?;
                }
            }
        }
        Ok(reward)
    }

    fn get_virtual_state_approx_id(&self) -> VirtualStateApproxId {
        self.lkg_virtual_state.load().to_virtual_state_approx_id()
    }

    fn get_retention_period_root(&self) -> Hash {
        self.pruning_point_store.read().retention_period_root().unwrap()
    }

    /// Estimates the number of blocks and headers stored in the node database.
    ///
    /// This is an estimation based on the DAA score difference between the node's `retention root` and `virtual`'s DAA score,
    /// as such, it does not include non-daa blocks, and does not include headers stored as part of the pruning proof.
    fn estimate_block_count(&self) -> BlockCount {
        // PRUNE SAFETY: retention root is always a current or past pruning point which its header is kept permanently
        let retention_period_root_score = self.headers_store.get_daa_score(self.get_retention_period_root()).unwrap();
        let virtual_score = self.get_virtual_daa_score();
        // TODO(relaxed): change virtual's 0 daa initialization, and revert to normal subtraction
        let header_count = self
            .headers_store
            .get_daa_score(self.get_headers_selected_tip())
            .optional()
            .unwrap()
            .unwrap_or(virtual_score)
            .max(virtual_score)
            .saturating_sub(retention_period_root_score);
        let block_count = virtual_score.saturating_sub(retention_period_root_score);
        BlockCount { header_count, block_count }
    }

    fn get_virtual_chain_from_block(&self, low: Hash, chain_path_added_limit: Option<usize>) -> ConsensusResult<ChainPath> {
        // Calculate chain changes between the given `low` and the current sink hash (up to `limit` amount of block hashes).
        // Note:
        // 1) that we explicitly don't
        // do the calculation against the virtual itself so that we
        // won't later need to remove it from the result.
        // 2) supplying `None` as `chain_path_added_limit` will result in the full chain path, with optimized performance.
        let _guard = self.pruning_lock.blocking_read();

        // Verify that the block exists
        self.validate_block_exists(low)?;

        // Verify that retention root is on chain(block)
        self.services
            .reachability_service
            .is_chain_ancestor_of(self.get_retention_period_root(), low)
            .then_some(())
            .ok_or(ConsensusError::General("the queried hash does not have retention root on its chain"))?;

        Ok(self.services.dag_traversal_manager.calculate_chain_path(low, self.get_sink(), chain_path_added_limit))
    }

    fn get_virtual_accepted_transactions(&self, candidate_sinks: [Option<Hash>; 2]) -> ConsensusResult<(Hash, u64, Vec<Transaction>)> {
        let _guard = self.pruning_lock.blocking_read();
        let retention_root = self.get_retention_period_root();
        let pruning_meta = self.pruning_meta_stores.read();
        if !pruning_meta.pruning_utxoset_stable_flag() {
            return Err(ConsensusError::General("the virtual UTXO set is being rebuilt"));
        }
        let state = self.lkg_virtual_state.load_full();
        let sink = state.ghostdag_data.selected_parent;
        // A pruning point import or consensus swap can invalidate the previous cursor.
        let previous_sink = candidate_sinks
            .into_iter()
            .flatten()
            .find(|&hash| {
                self.validate_block_exists(hash).is_ok()
                    && self.services.reachability_service.try_is_chain_ancestor_of(retention_root, hash).unwrap_or(false)
            })
            .unwrap_or(sink);
        // The cursor does not move during IBD, so the gap to the sink can be arbitrarily long. Bound the work
        // to the most recent chain blocks, and stop at history imported without acceptance data (an archival
        // node keeps its old cursor valid across a pruning catch-up).
        let mut added: Vec<_> = self
            .services
            .reachability_service
            .default_backward_chain_iterator(sink)
            .take(self.config.mergeset_size_limit() as usize)
            .take_while(|&hash| !self.services.reachability_service.is_chain_ancestor_of(hash, previous_sink))
            .map_while(|hash| self.acceptance_data_store.get(hash).optional().unwrap())
            .collect();
        added.reverse();
        let mut transactions = Vec::new();
        for acceptance_data in added {
            for merged_block in acceptance_data.iter() {
                if merged_block.accepted_transactions.iter().all(|entry| entry.index_within_block == 0) {
                    continue;
                }
                let body = self.get_block_body(merged_block.block_hash)?;
                for entry in merged_block.accepted_transactions.iter().filter(|entry| entry.index_within_block != 0) {
                    let tx = body
                        .get(entry.index_within_block as usize)
                        .filter(|tx| tx.id() == entry.transaction_id)
                        .ok_or(ConsensusError::MissingData(merged_block.block_hash))?;
                    transactions.push(tx.clone());
                }
            }
        }

        // Virtual acceptance is relative to the sink and can change without a sink change.
        // Its accepted IDs are persisted in the virtual state, separate from chain acceptance records.
        // The selected parent's coinbase is always the first accepted ID.
        let mut virtual_ids: HashSet<_> = state.accepted_tx_ids.iter().skip(1).copied().collect();
        for hash in state.ghostdag_data.consensus_ordered_mergeset(self.ghostdag_store.deref()) {
            if virtual_ids.is_empty() {
                break;
            }
            for tx in self.get_block_body(hash)?.iter().skip(1) {
                if virtual_ids.remove(&tx.id()) {
                    transactions.push(tx.clone());
                }
            }
        }
        if !virtual_ids.is_empty() {
            return Err(ConsensusError::MissingData(sink));
        }
        Ok((sink, state.daa_score, transactions))
    }

    /// Returns a Vec of header samples since genesis
    /// ordered by ascending daa_score, first entry is genesis
    fn get_chain_block_samples(&self) -> Vec<DaaScoreTimestamp> {
        // We need consistency between the past pruning points, selected chain and header store reads
        let _guard = self.pruning_lock.blocking_read();

        // Sorted from genesis to latest pruning_point_headers
        let pp_headers = self.pruning_point_compact_headers();
        let step_divisor: usize = 3; // The number of extra samples we'll get from blocks after last pp header
        let prealloc_len = pp_headers.len() + step_divisor + 1;

        let mut sample_headers;

        // Part 1: Add samples from pruning point headers:
        if self.config.net.network_type == NetworkType::Mainnet {
            // For mainnet, we add extra data (16 pp headers) from before checkpoint genesis.
            // Source: https://github.com/kaspagang/kaspad-py-explorer/blob/main/src/tx_timestamp_estimation.ipynb
            // For context see also: https://github.com/kaspagang/kaspad-py-explorer/blob/main/src/genesis_proof.ipynb
            const POINTS: &[DaaScoreTimestamp] = &[
                DaaScoreTimestamp { daa_score: 0, timestamp: 1636298787842 },
                DaaScoreTimestamp { daa_score: 87133, timestamp: 1636386662010 },
                DaaScoreTimestamp { daa_score: 176797, timestamp: 1636473700804 },
                DaaScoreTimestamp { daa_score: 264837, timestamp: 1636560706885 },
                DaaScoreTimestamp { daa_score: 355974, timestamp: 1636650005662 },
                DaaScoreTimestamp { daa_score: 445152, timestamp: 1636737841327 },
                DaaScoreTimestamp { daa_score: 536709, timestamp: 1636828600930 },
                DaaScoreTimestamp { daa_score: 624635, timestamp: 1636912614350 },
                DaaScoreTimestamp { daa_score: 712234, timestamp: 1636999362832 },
                DaaScoreTimestamp { daa_score: 801831, timestamp: 1637088292662 },
                DaaScoreTimestamp { daa_score: 890716, timestamp: 1637174890675 },
                DaaScoreTimestamp { daa_score: 978396, timestamp: 1637260956454 },
                DaaScoreTimestamp { daa_score: 1068387, timestamp: 1637349078269 },
                DaaScoreTimestamp { daa_score: 1139626, timestamp: 1637418723538 },
                DaaScoreTimestamp { daa_score: 1218320, timestamp: 1637495941516 },
                DaaScoreTimestamp { daa_score: 1312860, timestamp: 1637609671037 },
            ];
            sample_headers = Vec::<DaaScoreTimestamp>::with_capacity(prealloc_len + POINTS.len());
            sample_headers.extend_from_slice(POINTS);
        } else {
            sample_headers = Vec::<DaaScoreTimestamp>::with_capacity(prealloc_len);
        }

        for header in pp_headers.iter() {
            sample_headers.push(DaaScoreTimestamp { daa_score: header.1.daa_score, timestamp: header.1.timestamp });
        }

        // Part 2: Add samples from recent chain blocks
        let sc_read = self.storage.selected_chain_store.read();
        let high_index = sc_read.get_tip().unwrap().0;
        // The last pruning point is always expected in the selected chain store. However if due to some reason
        // this is not the case, we prefer not crashing but rather avoid sampling (hence set low index to high index)
        let low_index = sc_read.get_by_hash(pp_headers.last().unwrap().0).optional().unwrap().unwrap_or(high_index);
        let step_size = cmp::max((high_index - low_index) / (step_divisor as u64), 1);

        // We chain `high_index` to make sure we sample sink, and dedup to avoid sampling it twice
        for index in (low_index + step_size..=high_index).step_by(step_size as usize).chain(once(high_index)).dedup() {
            let compact = self
                .storage
                .headers_store
                .get_compact_header_data(sc_read.get_by_index(index).expect("store lock is acquired"))
                .unwrap();
            sample_headers.push(DaaScoreTimestamp { daa_score: compact.daa_score, timestamp: compact.timestamp });
        }

        sample_headers
    }
    fn get_transactions_by_accepting_daa_score(
        &self,
        accepting_daa_score: u64,
        tx_ids: Option<Vec<TransactionId>>,
        tx_type: TransactionType,
    ) -> ConsensusResult<TransactionQueryResult> {
        // We need consistency between the acceptance store and the block transaction store,
        let _guard = self.pruning_lock.blocking_read();
        let accepting_block = self
            .virtual_processor
            .find_accepting_chain_block_hash_at_daa_score(accepting_daa_score, self.get_retention_period_root())?;
        self.get_transactions_by_accepting_block(accepting_block, tx_ids, tx_type)
    }

    fn get_transactions_by_block_acceptance_data(
        &self,
        accepting_block: Hash,
        block_acceptance_data: MergesetBlockAcceptanceData,
        tx_ids: Option<Vec<TransactionId>>,
        tx_type: TransactionType,
    ) -> ConsensusResult<TransactionQueryResult> {
        // Need consistency between the acceptance store and the block transaction store.
        let _guard = self.pruning_lock.blocking_read();

        match tx_type {
            TransactionType::Transaction => {
                if let Some(tx_ids) = tx_ids {
                    let mut tx_ids_filter = HashSet::with_capacity(tx_ids.len());
                    tx_ids_filter.extend(tx_ids);

                    Ok(TransactionQueryResult::Transaction(Arc::new(
                        self.get_block_transactions(
                            block_acceptance_data.block_hash,
                            Some(
                                block_acceptance_data
                                    .accepted_transactions
                                    .into_iter()
                                    .filter_map(|atx| {
                                        if tx_ids_filter.contains(&atx.transaction_id) { Some(atx.index_within_block) } else { None }
                                    })
                                    .collect(),
                            ),
                        )?,
                    )))
                } else {
                    Ok(TransactionQueryResult::Transaction(Arc::new(self.get_block_transactions(
                        block_acceptance_data.block_hash,
                        Some(block_acceptance_data.accepted_transactions.iter().map(|atx| atx.index_within_block).collect()),
                    )?)))
                }
            }
            TransactionType::SignableTransaction => Ok(TransactionQueryResult::SignableTransaction(Arc::new(
                self.virtual_processor.get_populated_transactions_by_block_acceptance_data(
                    tx_ids,
                    block_acceptance_data,
                    accepting_block,
                )?,
            ))),
        }
    }

    fn get_transactions_by_accepting_block(
        &self,
        accepting_block: Hash,
        tx_ids: Option<Vec<TransactionId>>,
        tx_type: TransactionType,
    ) -> ConsensusResult<TransactionQueryResult> {
        // need consistency between the acceptance store and the block transaction store,
        let _guard = self.pruning_lock.blocking_read();

        match tx_type {
            TransactionType::Transaction => {
                let accepting_block_mergeset_acceptance_data_iter = self
                    .acceptance_data_store
                    .get(accepting_block)
                    .map_err(|_| ConsensusError::MissingData(accepting_block))?
                    .unwrap_or_clone()
                    .into_iter();

                if let Some(tx_ids) = tx_ids {
                    let mut tx_ids_filter = HashSet::with_capacity(tx_ids.len());
                    tx_ids_filter.extend(tx_ids);

                    Ok(TransactionQueryResult::Transaction(Arc::new(
                        accepting_block_mergeset_acceptance_data_iter
                            .flat_map(|mbad| {
                                self.get_block_transactions(
                                    mbad.block_hash,
                                    Some(
                                        mbad.accepted_transactions
                                            .into_iter()
                                            .filter_map(|atx| {
                                                if tx_ids_filter.contains(&atx.transaction_id) {
                                                    Some(atx.index_within_block)
                                                } else {
                                                    None
                                                }
                                            })
                                            .collect(),
                                    ),
                                )
                            })
                            .flatten()
                            .collect::<Vec<_>>(),
                    )))
                } else {
                    Ok(TransactionQueryResult::Transaction(Arc::new(
                        accepting_block_mergeset_acceptance_data_iter
                            .flat_map(|mbad| {
                                self.get_block_transactions(
                                    mbad.block_hash,
                                    Some(mbad.accepted_transactions.iter().map(|atx| atx.index_within_block).collect()),
                                )
                            })
                            .flatten()
                            .collect::<Vec<_>>(),
                    )))
                }
            }
            TransactionType::SignableTransaction => Ok(TransactionQueryResult::SignableTransaction(Arc::new(
                self.virtual_processor.get_populated_transactions_by_accepting_block(tx_ids, accepting_block)?,
            ))),
        }
    }

    fn get_virtual_parents(&self) -> BlockHashSet {
        self.lkg_virtual_state.load().parents.iter().copied().collect()
    }

    fn get_virtual_parents_len(&self) -> usize {
        self.lkg_virtual_state.load().parents.len()
    }

    fn try_get_virtual_utxos(
        &self,
        from_outpoint: Option<TransactionOutpoint>,
        chunk_size: usize,
        skip_first: bool,
    ) -> ConsensusResult<Vec<(TransactionOutpoint, UtxoEntry)>> {
        let virtual_stores = self.virtual_stores.read();
        let iter = virtual_stores.utxo_set.seek_iterator(from_outpoint, chunk_size, skip_first);
        iter.map(|item| item.map_err(|err| ConsensusError::GeneralOwned(format!("virtual UTXO page: {err}")))).collect()
    }

    fn get_tips(&self) -> Vec<Hash> {
        self.body_tips_store.read().get().unwrap().read().iter().copied().collect_vec()
    }

    fn get_tips_len(&self) -> usize {
        self.body_tips_store.read().get().unwrap().read().len()
    }

    fn get_pruning_point_utxos(
        &self,
        expected_pruning_point: Hash,
        from_outpoint: Option<TransactionOutpoint>,
        chunk_size: usize,
        skip_first: bool,
    ) -> ConsensusResult<Vec<(TransactionOutpoint, UtxoEntry)>> {
        let storage = |error: kaspa_database::prelude::StoreError| ConsensusError::GeneralOwned(format!("pruning UTXOs: {error}"));
        // Hold the two read guards in point-before-metadata order while copying
        // a single page. Never expose partially installed candidate records.
        let point = self.pruning_point_store.read();
        if point.pruning_point().map_err(storage)? != expected_pruning_point {
            return Err(ConsensusError::UnexpectedPruningPoint);
        }
        let meta = self.pruning_meta_stores.read();
        if self.config.uses_quhash()
            && (!meta.try_stable().map_err(storage)? || meta.utxoset_position().map_err(storage)? != expected_pruning_point)
        {
            return Err(ConsensusError::UnexpectedPruningPoint);
        }
        let utxos = meta
            .utxo_set
            .seek_iterator(from_outpoint, chunk_size, skip_first)
            .map(|row| row.map_err(|err| ConsensusError::GeneralOwned(format!("pruning UTXO page: {err}"))))
            .collect::<ConsensusResult<Vec<_>>>()?;
        Ok(utxos)
    }

    fn modify_coinbase_payload(&self, payload: Vec<u8>, miner_data: &MinerData) -> CoinbaseResult<Vec<u8>> {
        self.services.coinbase_manager.modify_coinbase_payload(payload, miner_data)
    }

    fn calc_transaction_hash_merkle_root(&self, txs: &[Transaction]) -> Hash {
        calc_hash_merkle_root(txs.iter())
    }

    fn validate_pruning_proof(
        &self,
        proof: &PruningPointProof,
        proof_metadata: &PruningProofMetadata,
    ) -> Result<(), PruningImportError> {
        self.services.pruning_proof_manager.validate_pruning_point_proof(proof, proof_metadata)
    }

    fn apply_pruning_proof(&self, proof: PruningPointProof, trusted_set: &[TrustedBlock]) -> PruningImportResult<()> {
        let _lease = quhash_import::lock_for_update(self)?;
        self.services.pruning_proof_manager.apply_proof(proof, trusted_set)
    }

    fn import_pruning_points(&self, pruning_points: PruningPointsList) -> PruningImportResult<()> {
        let _lease = quhash_import::lock_for_update(self)?;
        self.services.pruning_proof_manager.import_pruning_points(&pruning_points)
    }

    fn quhash_import_progress(&self) -> PruningImportResult<Option<kaspa_consensus_core::api::QuHashImportProgress>> {
        quhash_import::progress(self)
    }

    fn open_quhash_import(&self, pruning_point: Hash) -> PruningImportResult<Box<dyn kaspa_consensus_core::api::QuHashImport>> {
        quhash_import::open(self, pruning_point)
    }

    fn append_imported_pruning_point_utxos(
        &self,
        utxoset_chunk: &[(TransactionOutpoint, UtxoEntry)],
        current_multiset: &mut MuHash,
    ) -> PruningImportResult<()> {
        let mut pruning_meta_write = self.pruning_meta_stores.write();

        if self.config.uses_quhash() {
            return Err(PruningImportError::InvalidQuHash("MuHash UTXO import disabled on QuHash"));
        }
        // Reject duplicates before writing or changing the authenticated multiset.
        // The set is bounded by the incoming chunk; prior chunks are checked in the DB.
        validate_pruning_point_utxo_chunk(utxoset_chunk.iter().map(|(outpoint, _)| *outpoint), |outpoint| {
            pruning_meta_write.utxo_set.get(outpoint).optional().map(|existing| existing.is_some()).map_err(|error| error.to_string())
        })?;

        pruning_meta_write
            .utxo_set
            .write_from_iterator_without_cache(utxoset_chunk.iter().map(|(outpoint, entry)| (*outpoint, Arc::new(entry.clone()))))
            .map_err(|error| PruningImportError::UtxoSetImportError(error.to_string()))?;

        // Parallelize processing using the context of an existing thread pool.
        let inner_multiset = self.virtual_processor.install(|| {
            utxoset_chunk.par_iter().map(|(outpoint, entry)| MuHash::from_utxo(outpoint, entry)).reduce(MuHash::new, |mut a, b| {
                a.combine(&b);
                a
            })
        });

        current_multiset.combine(&inner_multiset);
        Ok(())
    }

    fn import_pruning_point_utxo_set(&self, new_pruning_point: Hash, imported_utxo_multiset: MuHash) -> PruningImportResult<()> {
        self.virtual_processor.import_pruning_point_utxo_set(new_pruning_point, imported_utxo_multiset)
    }

    fn validate_pruning_points(&self, syncer_virtual_selected_parent: Hash) -> ConsensusResult<()> {
        let hst = self.storage.headers_selected_tip_store.read().get().unwrap().hash;
        let (synced_pruning_point, synced_pp_index) = self.pruning_point_store.read().pruning_point_and_index().unwrap();
        if !self.services.pruning_point_manager.is_valid_pruning_point(synced_pruning_point, hst) {
            return Err(ConsensusError::General("pruning point does not coincide with the synced header selected tip"));
        }
        if !self.services.pruning_point_manager.is_valid_pruning_point(synced_pruning_point, syncer_virtual_selected_parent) {
            return Err(ConsensusError::General("pruning point does not coincide with the syncer's sink (virtual selected parent)"));
        }
        self.services
            .pruning_point_manager
            .are_pruning_points_in_valid_chain(synced_pruning_point, synced_pp_index, syncer_virtual_selected_parent)
            .map_err(|e| ConsensusError::GeneralOwned(format!("past pruning points do not form a valid chain: {}", e)))
    }

    fn stream_pruning_point_quhash(
        &self,
        expected_pruning_point: Hash,
        start_frame: u64,
        end_frame: u64,
        mode: kaspa_consensus_core::api::QuHashExportMode,
        send_metadata: &mut dyn FnMut([u8; kaspa_quhash::wire::METADATA_SIZE]) -> ConsensusResult<()>,
        send_chunk: &mut dyn FnMut(Vec<u8>) -> ConsensusResult<()>,
    ) -> ConsensusResult<()> {
        self.export_quhash(expected_pruning_point, start_frame, end_frame, mode, send_metadata, send_chunk)
    }

    fn stream_pruning_point_utxo_range(
        &self,
        expected_pruning_point: Hash,
        start_outpoint_prefix: Hash,
        end_outpoint_prefix: Option<Hash>,
        consume: &mut kaspa_consensus_core::api::QuHashUtxoRangeConsumer<'_>,
    ) -> ConsensusResult<()> {
        self.export_utxo_range(expected_pruning_point, start_outpoint_prefix, end_outpoint_prefix, consume)
    }

    fn is_chain_ancestor_of(&self, low: Hash, high: Hash) -> ConsensusResult<bool> {
        let _guard = self.pruning_lock.blocking_read();
        self.validate_block_exists(low)?;
        self.validate_block_exists(high)?;
        Ok(self.services.reachability_service.is_chain_ancestor_of(low, high))
    }

    // max_blocks has to be greater than the merge set size limit
    fn get_hashes_between(&self, low: Hash, high: Hash, max_blocks: usize) -> ConsensusResult<(Vec<Hash>, Hash)> {
        let _guard = self.pruning_lock.blocking_read();
        assert!(max_blocks as u64 > self.config.mergeset_size_limit());
        self.validate_block_exists(low)?;
        self.validate_block_exists(high)?;

        Ok(self.services.sync_manager.antipast_hashes_between(low, high, Some(max_blocks))?)
    }

    fn get_header(&self, hash: Hash) -> ConsensusResult<Arc<Header>> {
        self.headers_store.get_header(hash).optional().unwrap().ok_or(ConsensusError::HeaderNotFound(hash))
    }

    fn get_headers_selected_tip(&self) -> Hash {
        self.headers_selected_tip_store.read().get().unwrap().hash
    }

    fn get_antipast_from_pov(&self, hash: Hash, context: Hash, max_traversal_allowed: Option<u64>) -> ConsensusResult<Vec<Hash>> {
        let _guard = self.pruning_lock.blocking_read();
        self.validate_block_exists(hash)?;
        self.validate_block_exists(context)?;
        Ok(self.services.dag_traversal_manager.antipast(hash, std::iter::once(context), max_traversal_allowed)?)
    }

    fn get_anticone(&self, hash: Hash) -> ConsensusResult<Vec<Hash>> {
        let _guard = self.pruning_lock.blocking_read();
        self.validate_block_exists(hash)?;
        let virtual_state = self.lkg_virtual_state.load();
        Ok(self.services.dag_traversal_manager.anticone(hash, virtual_state.parents.iter().copied(), None)?)
    }

    fn get_pruning_point_proof(&self) -> PruningImportResult<Arc<PruningPointProof>> {
        // PRUNE SAFETY: proof is cached before the prune op begins and the
        // pruning point cannot move during the prune so the cache remains valid
        self.services.pruning_proof_manager.get_pruning_point_proof()
    }

    fn create_virtual_selected_chain_block_locator(&self, low: Option<Hash>, high: Option<Hash>) -> ConsensusResult<Vec<Hash>> {
        let _guard = self.pruning_lock.blocking_read();
        if let Some(low) = low {
            self.validate_block_exists(low)?;
        }

        if let Some(high) = high {
            self.validate_block_exists(high)?;
        }

        Ok(self.services.sync_manager.create_virtual_selected_chain_block_locator(low, high)?)
    }

    fn pruning_point_headers(&self) -> Vec<Arc<Header>> {
        // PRUNE SAFETY: index is monotonic and past pruning point headers are expected permanently
        let (pruning_point, pruning_index) = self.pruning_point_store.read().pruning_point_and_index().unwrap();
        (0..pruning_index)
            .map(|index| self.past_pruning_points_store.get(index).unwrap())
            .chain(once(pruning_point))
            .map(|hash| self.headers_store.get_header(hash).unwrap())
            .collect_vec()
    }

    fn get_pruning_point_anticone_and_trusted_data(&self) -> ConsensusResult<Arc<PruningPointTrustedData>> {
        // PRUNE SAFETY: anticone and trusted data are cached before the prune op begins and the
        // pruning point cannot move during the prune so the cache remains valid
        self.services.pruning_proof_manager.get_pruning_point_anticone_and_trusted_data()
    }

    fn get_block(&self, hash: Hash) -> ConsensusResult<Block> {
        if match self.statuses_store.read().get(hash).optional().unwrap() {
            Some(status) => !status.has_block_body(),
            None => true,
        } {
            return Err(ConsensusError::BlockNotFound(hash));
        }

        Ok(Block {
            header: self.headers_store.get_header(hash).optional().unwrap().ok_or(ConsensusError::BlockNotFound(hash))?,
            transactions: self.block_transactions_store.get(hash).optional().unwrap().ok_or(ConsensusError::BlockNotFound(hash))?,
        })
    }

    fn get_block_transactions(&self, hash: Hash, indices: Option<Vec<TransactionIndexType>>) -> ConsensusResult<Vec<Transaction>> {
        let transactions = self.block_transactions_store.get(hash).optional().unwrap().ok_or(ConsensusError::BlockNotFound(hash))?;
        let tx_len = transactions.len();

        if let Some(indices) = indices {
            if tx_len < indices.len() {
                return Err(ConsensusError::TransactionQueryTooLarge(indices.len(), hash, transactions.len()));
            }

            let res = transactions
                .unwrap_or_clone()
                .into_iter()
                .enumerate()
                .filter(|(index, _tx)| indices.contains(&(*index as TransactionIndexType)))
                .map(|(_, tx)| tx)
                .collect::<Vec<_>>();

            if res.len() != indices.len() {
                Err(ConsensusError::TransactionIndexOutOfBounds(*indices.iter().max().unwrap(), tx_len, hash))
            } else {
                Ok(res)
            }
        } else {
            Ok(transactions.unwrap_or_clone())
        }
    }

    fn get_block_body(&self, hash: Hash) -> ConsensusResult<Arc<Vec<Transaction>>> {
        if match self.statuses_store.read().get(hash).optional().unwrap() {
            Some(status) => !status.has_block_body(),
            None => true,
        } {
            return Err(ConsensusError::BlockNotFound(hash));
        }

        self.block_transactions_store.get(hash).optional().unwrap().ok_or(ConsensusError::BlockNotFound(hash))
    }

    fn get_block_even_if_header_only(&self, hash: Hash) -> ConsensusResult<Block> {
        let Some(status) = self.statuses_store.read().get(hash).optional().unwrap().filter(|&status| status.has_block_header()) else {
            return Err(ConsensusError::HeaderNotFound(hash));
        };
        Ok(Block {
            header: self.headers_store.get_header(hash).optional().unwrap().ok_or(ConsensusError::HeaderNotFound(hash))?,
            transactions: if status.is_header_only() {
                Default::default()
            } else {
                self.block_transactions_store.get(hash).optional().unwrap().unwrap_or_default()
            },
        })
    }

    fn get_ghostdag_data(&self, hash: Hash) -> ConsensusResult<ExternalGhostdagData> {
        match self.get_block_status(hash) {
            None => return Err(ConsensusError::HeaderNotFound(hash)),
            Some(BlockStatus::StatusInvalid) => return Err(ConsensusError::InvalidBlock(hash)),
            _ => {}
        };
        let ghostdag = self.ghostdag_store.get_data(hash).optional().unwrap().ok_or(ConsensusError::MissingData(hash))?;
        Ok((&*ghostdag).into())
    }

    fn get_block_children(&self, hash: Hash) -> Option<Vec<Hash>> {
        self.services
            .relations_service
            .get_children(hash)
            .optional()
            .unwrap()
            .map(|children| children.read().iter().copied().collect_vec())
    }

    fn get_block_parents(&self, hash: Hash) -> Option<Arc<Vec<Hash>>> {
        self.services.relations_service.get_parents(hash).optional().unwrap()
    }

    fn get_block_status(&self, hash: Hash) -> Option<BlockStatus> {
        self.statuses_store.read().get(hash).optional().unwrap()
    }

    fn get_block_acceptance_data(&self, hash: Hash) -> ConsensusResult<Arc<AcceptanceData>> {
        self.acceptance_data_store.get(hash).optional().unwrap().ok_or(ConsensusError::MissingData(hash))
    }

    fn get_blocks_acceptance_data(
        &self,
        hashes: &[Hash],
        merged_blocks_limit: Option<usize>,
    ) -> ConsensusResult<Vec<Arc<AcceptanceData>>> {
        // Note: merged_blocks_limit will limit after the sum of merged blocks is breached along the supplied hash's acceptance data
        // and not limit the acceptance data within a queried hash. i.e. It has mergeset_size_limit granularity, this is to guarantee full acceptance data coverage.
        if merged_blocks_limit.is_none() {
            return hashes
                .iter()
                .copied()
                .map(|hash| self.acceptance_data_store.get(hash).optional().unwrap().ok_or(ConsensusError::MissingData(hash)))
                .collect::<ConsensusResult<Vec<_>>>();
        }
        let merged_blocks_limit = merged_blocks_limit.unwrap(); // we handle `is_none`, so may unwrap.
        let mut num_of_merged_blocks = 0usize;

        hashes
            .iter()
            .copied()
            .map_while(|hash| {
                let entry = self.acceptance_data_store.get(hash).optional().unwrap().ok_or(ConsensusError::MissingData(hash));
                num_of_merged_blocks += entry.as_ref().map_or(0, |entry| entry.len());
                if num_of_merged_blocks > merged_blocks_limit { None } else { Some(entry) }
            })
            .collect::<ConsensusResult<Vec<_>>>()
    }

    fn is_chain_block(&self, hash: Hash) -> ConsensusResult<bool> {
        self.is_chain_ancestor_of(hash, self.get_sink())
    }

    fn get_missing_block_body_hashes(&self, high: Hash) -> ConsensusResult<Vec<Hash>> {
        let _guard = self.pruning_lock.blocking_read();
        self.validate_block_exists(high)?;
        Ok(self.services.sync_manager.get_missing_block_body_hashes(high)?)
    }
    /// Returns the set of blocks in the anticone of the current pruning point
    /// which (may) lack a block body due to being in a transitional state
    /// If not in a transitional state this list is supposed to be empty
    fn get_body_missing_anticone(&self) -> Vec<Hash> {
        self.pruning_meta_stores.read().get_body_missing_anticone()
    }

    fn clear_body_missing_anticone_set(&self) {
        let mut pruning_meta_write = self.pruning_meta_stores.write();
        let mut batch = rocksdb::WriteBatch::default();
        pruning_meta_write.set_body_missing_anticone(&mut batch, vec![]).unwrap();
        self.db.write(batch).unwrap();
    }

    fn pruning_point(&self) -> Hash {
        self.pruning_point_store.read().pruning_point().unwrap()
    }

    fn create_block_locator_from_pruning_point(&self, high: Hash, limit: usize) -> ConsensusResult<Vec<Hash>> {
        let _guard = self.pruning_lock.blocking_read();
        self.validate_block_exists(high)?;
        // Keep the pruning point read guard throughout building the locator
        let pruning_point_read = self.pruning_point_store.read();
        let pruning_point = pruning_point_read.pruning_point().unwrap();
        Ok(self.services.sync_manager.create_block_locator_from_pruning_point(high, pruning_point, Some(limit))?)
    }

    fn estimate_network_hashes_per_second(&self, start_hash: Option<Hash>, window_size: usize) -> ConsensusResult<u64> {
        let _guard = self.pruning_lock.blocking_read();
        match start_hash {
            Some(hash) => {
                self.validate_block_exists(hash)?;
                let ghostdag_data = self.ghostdag_store.get_data(hash).unwrap();
                // The selected parent header is used within to check for sampling activation, so we verify its existence first
                if !self.headers_store.has(ghostdag_data.selected_parent).unwrap() {
                    return Err(ConsensusError::DifficultyError(DifficultyError::InsufficientWindowData(0)));
                }
                self.estimate_network_hashes_per_second_impl(&ghostdag_data, window_size)
            }
            None => {
                let virtual_state = self.lkg_virtual_state.load();
                self.estimate_network_hashes_per_second_impl(&virtual_state.ghostdag_data, window_size)
            }
        }
    }

    fn are_pruning_points_violating_finality(&self, pp_list: PruningPointsList) -> bool {
        self.virtual_processor.are_pruning_points_violating_finality(pp_list)
    }

    fn creation_timestamp(&self) -> u64 {
        self.creation_timestamp
    }

    fn finality_point(&self) -> Hash {
        self.virtual_processor.virtual_finality_point(&self.lkg_virtual_state.load().ghostdag_data, self.pruning_point())
    }

    /// The utxoset is an additive structure,
    /// to make room for the gradual aggregation of a new utxoset,
    /// first the old one must be cleared.
    /// Likewise, clearing the old utxoset is also a gradual process.
    /// The utxo stable flag guarantees that a full utxoset is never mistaken for
    /// an incomplete or partially deleted one.
    fn clear_pruning_utxo_set(&self) {
        if self.config.uses_quhash() {
            // Only an authenticated QuHash cursor may clear candidate state.
            return;
        }
        let mut pruning_meta_write = self.pruning_meta_stores.write();
        let mut batch = rocksdb::WriteBatch::default();
        // Currently under the conditions in which this function is called, this flag should already be false.
        // We lower it down regardless as it is conceptually true to do so.
        pruning_meta_write.set_pruning_utxoset_stable_flag(&mut batch, false).unwrap();
        self.db.write(batch).unwrap();
        pruning_meta_write.utxo_set.clear().unwrap();
    }

    /// The usual flow consists of the pruning point naturally updating during pruning, and hence maintains consistency by default
    /// During pruning catchup, we need to manually update the pruning point and
    /// make sure that consensus looks "as if" it has just moved to a new pruning point.
    fn intrusive_pruning_point_update(&self, new_pruning_point: Hash, syncer_sink: Hash) -> ConsensusResult<()> {
        let _lease = self.quhash_import_lock.try_lock().map_err(|_| ConsensusError::General("QuHash import in progress"))?;
        if self.config.uses_quhash()
            && quhash_import::has_checkpoint(&self.db).map_err(|err| ConsensusError::GeneralOwned(err.to_string()))?
        {
            return Err(ConsensusError::General("resume the current QuHash import before changing pruning point"));
        }
        let _point_guard = self
            .pruning_processor
            .try_lock_pruning_point_update()
            .ok_or(ConsensusError::General("pruning is in progress; retry pruning catch-up"))?;
        self.validate_and_commit_pruning_catchup(new_pruning_point, syncer_sink)
    }

    fn set_pruning_utxoset_stable_flag(&self, val: bool) {
        // A new staging instance starts unstable. Only the importer may raise
        // the flag, or change it once checkpointed work exists.
        let _lease = if self.config.uses_quhash() {
            let Ok(lease) = self.quhash_import_lock.try_lock() else { return };
            if val || !matches!(quhash_import::has_checkpoint(&self.db), Ok(false)) {
                return;
            }
            Some(lease)
        } else {
            None
        };
        let mut pruning_meta_write = self.pruning_meta_stores.write();
        let mut batch = rocksdb::WriteBatch::default();

        pruning_meta_write.set_pruning_utxoset_stable_flag(&mut batch, val).unwrap();
        self.db.write(batch).unwrap();
    }

    fn is_pruning_utxoset_stable(&self) -> bool {
        let pruning_meta_read = self.pruning_meta_stores.read();
        pruning_meta_read.pruning_utxoset_stable_flag()
    }

    fn is_pruning_point_anticone_fully_synced(&self) -> bool {
        let pruning_meta_read = self.pruning_meta_stores.read();
        pruning_meta_read.is_anticone_fully_synced()
    }

    fn is_consensus_in_transitional_ibd_state(&self) -> bool {
        let pruning_meta_read = self.pruning_meta_stores.read();
        pruning_meta_read.is_in_transitional_ibd_state()
    }

    fn utxo_set_generation(&self) -> u64 {
        self.pruning_meta_stores.read().utxo_set_generation()
    }

    fn get_n_last_pruning_points(&self, n: usize) -> Vec<Hash> {
        if n == 0 {
            return vec![];
        }

        let (pruning_point, pruning_index) = self.pruning_point_store.read().pruning_point_and_index().unwrap();
        std::iter::once(pruning_point)
            .chain((0..pruning_index).rev().map(|ind| self.past_pruning_points_store.get(ind).unwrap()))
            .take(n)
            .collect_vec()
    }
}

#[cfg(test)]
mod sync_range_tests {
    use super::*;
    use crate::{config::ConfigBuilder, consensus::test_consensus::TestConsensus, model::stores::ghostdag::GhostdagStore};
    use kaspa_consensus_core::{config::params::pq_devnet_params, errors::sync::SyncManagerError};

    #[test]
    fn sync_range_reports_missing_ghostdag_data() {
        let config = ConfigBuilder::new(pq_devnet_params()).build();
        let consensus = TestConsensus::new(&config);
        let hash = config.genesis.hash;
        let limit = config.mergeset_size_limit() as usize + 1;

        assert_eq!(consensus.get_hashes_between(hash, hash, limit).unwrap(), (vec![], hash));
        consensus.ghostdag_store().delete(hash).unwrap();

        assert!(matches!(
            consensus.get_hashes_between(hash, hash, limit),
            Err(ConsensusError::SyncManagerError(SyncManagerError::MissingGhostdagData(missing))) if missing == hash
        ));
    }
}

#[cfg(test)]
mod pruning_catchup_tests {
    use super::*;
    use crate::{config::ConfigBuilder, consensus::test_consensus::TestConsensus};
    use kaspa_consensus_core::config::params::MAINNET_PARAMS;

    /// Builds a chain of 106 headers over genesis, returning the consensus and the header tip.
    async fn header_chain(archival: bool) -> (TestConsensus, Hash) {
        let builder = ConfigBuilder::new(MAINNET_PARAMS);
        let config = if archival { builder.set_archival() } else { builder }
            .skip_proof_of_work()
            .edit_consensus_params(|params| {
                params.finality_depth = 2;
                params.mergeset_size_limit = 2;
                params.ghostdag_k = 2;
                params.merge_depth = 3;
                params.pruning_depth = 100;
            })
            .build();
        let consensus = TestConsensus::new(&config);
        let handles = consensus.init();
        let genesis = config.genesis.hash;
        let mut parent = genesis;
        for score in 1u64..=106 {
            let hash = Hash::from(score);
            let mut header = consensus.build_header_with_parents(hash, vec![parent]);
            assert_eq!(header.blue_score, score);
            // On this linear chain, samples occur every two blocks.
            let pruning_score = score.saturating_sub(100) / 2 * 2;
            header.pruning_point = if pruning_score == 0 { genesis } else { pruning_score.into() };
            assert!(
                consensus.validate_and_insert_block(Block::from_header(header)).virtual_state_task.await.unwrap().is_header_only()
            );
            parent = hash;
        }
        consensus.shutdown(handles);
        (consensus, parent)
    }

    #[tokio::test]
    async fn catchup_publishes_validated_history_and_virtual_checkpoint() {
        let (consensus, parent) = header_chain(false).await;
        let genesis = consensus.params().genesis.hash;
        let checkpoint = Hash::from(6u64);
        assert_eq!(consensus.pruning_point(), genesis);
        assert!(consensus.is_pruning_utxoset_stable());
        consensus.intrusive_pruning_point_update(checkpoint, parent).unwrap();

        assert_eq!(consensus.pruning_point(), checkpoint);
        assert_eq!(consensus.get_sink(), checkpoint);
        assert!(!consensus.is_pruning_utxoset_stable());
        let history: Vec<_> = consensus.pruning_point_headers().iter().map(|header| header.hash).collect();
        assert_eq!(history, vec![genesis, 2u64.into(), 4u64.into(), checkpoint]);
        consensus.validate_pruning_points(parent).unwrap();
    }

    /// An archival node keeps genesis as its retention root, so the sink from before the catch-up stays
    /// a valid cursor although the chain blocks up to the new pruning point have no acceptance data.
    #[tokio::test]
    async fn accepted_transactions_are_readable_after_archival_catchup() {
        let (consensus, parent) = header_chain(true).await;
        let previous_sink = consensus.get_sink();
        let checkpoint = Hash::from(6u64);
        consensus.intrusive_pruning_point_update(checkpoint, parent).unwrap();
        consensus.set_pruning_utxoset_stable_flag(true);

        assert_eq!(consensus.get_retention_period_root(), previous_sink);
        let (sink, _, transactions) = consensus.get_virtual_accepted_transactions([Some(previous_sink), Some(checkpoint)]).unwrap();
        assert_eq!(sink, checkpoint);
        assert!(transactions.is_empty());
    }
}

#[cfg(test)]
mod pruning_point_utxo_import_tests {
    use super::*;
    use crate::{config::ConfigBuilder, consensus::test_consensus::TestConsensus};
    use kaspa_consensus_core::config::params::pq_devnet_params;

    fn outpoint(tx_id: u64, index: u32) -> TransactionOutpoint {
        TransactionOutpoint::new(tx_id.into(), index)
    }

    fn test_config() -> Config {
        ConfigBuilder::new(pq_devnet_params())
            .skip_proof_of_work()
            .edit_consensus_params(|params| {
                params.finality_depth = 2;
                params.mergeset_size_limit = 2;
                params.ghostdag_k = 2;
                params.merge_depth = 3;
                params.pruning_depth = 100;
            })
            .build()
    }

    #[test]
    fn rejects_duplicate_outpoints_within_one_chunk() {
        let duplicate = outpoint(1, 0);
        let result = validate_pruning_point_utxo_chunk([duplicate, duplicate], |_| Ok(false));
        assert!(matches!(result, Err(PruningImportError::DuplicateUtxoOutpoint(_))));
    }

    #[test]
    fn rejects_duplicate_outpoints_across_chunks() {
        let first = outpoint(1, 0);
        let second = outpoint(2, 0);
        let mut imported_prefix = HashSet::new();

        validate_pruning_point_utxo_chunk([first, second], |candidate| Ok(imported_prefix.contains(candidate))).unwrap();
        imported_prefix.insert(first);
        imported_prefix.insert(second);

        let result = validate_pruning_point_utxo_chunk([first], |candidate| Ok(imported_prefix.contains(candidate)));
        assert!(matches!(result, Err(PruningImportError::DuplicateUtxoOutpoint(_))));
    }

    #[test]
    fn accepts_unique_outpoints_across_chunks() {
        let first = outpoint(1, 0);
        let second = outpoint(2, 1);
        let third = outpoint(3, 0);
        let mut imported_prefix = HashSet::new();

        validate_pruning_point_utxo_chunk([first, second], |candidate| Ok(imported_prefix.contains(candidate))).unwrap();
        imported_prefix.insert(first);
        imported_prefix.insert(second);

        validate_pruning_point_utxo_chunk([third], |candidate| Ok(imported_prefix.contains(candidate))).unwrap();
    }

    #[test]
    fn aborts_when_existing_outpoint_lookup_fails() {
        let candidate = outpoint(1, 0);
        let result = validate_pruning_point_utxo_chunk([candidate], |_| Err("database read failed".to_owned()));
        assert!(matches!(result, Err(PruningImportError::UtxoSetImportError(_))));
    }

    #[test]
    fn measures_duplicate_preflight_overhead_against_streaming_store_write() {
        use rayon::iter::{IntoParallelRefIterator, ParallelIterator};
        use std::time::Instant;

        let config = test_config();
        let entries: Vec<_> = (0..10_000u64).map(|id| (outpoint(id, 0), UtxoEntry::default())).collect();
        let baseline = TestConsensus::new(&config);
        let checked = TestConsensus::new(&config);

        let baseline_started = Instant::now();
        {
            let mut pruning_meta = baseline.pruning_meta_stores.write();
            pruning_meta
                .utxo_set
                .write_from_iterator_without_cache(entries.iter().map(|(outpoint, entry)| (*outpoint, Arc::new(entry.clone()))))
                .unwrap();
        }
        let mut baseline_multiset = baseline.virtual_processor.install(|| {
            entries.par_iter().map(|(outpoint, entry)| MuHash::from_utxo(outpoint, entry)).reduce(MuHash::new, |mut left, right| {
                left.combine(&right);
                left
            })
        });
        let baseline_elapsed = baseline_started.elapsed();

        let mut checked_multiset = MuHash::new();
        let checked_started = Instant::now();
        checked.append_imported_pruning_point_utxos(&entries, &mut checked_multiset).unwrap();
        let checked_elapsed = checked_started.elapsed();

        assert_eq!(baseline_multiset.finalize(), checked_multiset.finalize());
        eprintln!(
            concat!(
                "PRUNING_UTXO_IMPORT_BENCH entries={} ",
                "baseline_stream_write_and_muhash_us={} ",
                "duplicate_checked_import_us={} added_us={}"
            ),
            entries.len(),
            baseline_elapsed.as_micros(),
            checked_elapsed.as_micros(),
            checked_elapsed.saturating_sub(baseline_elapsed).as_micros()
        );
    }

    #[test]
    fn production_append_rejects_duplicates_before_store_or_multiset_mutation() {
        let config = test_config();
        let consensus = TestConsensus::new(&config);
        let first = outpoint(1, 0);
        let second = outpoint(2, 0);
        let entry = UtxoEntry::default();
        let mut multiset = MuHash::new();

        consensus.append_imported_pruning_point_utxos(&[(first, entry.clone())], &mut multiset).unwrap();
        let accepted_prefix_hash = multiset.clone().finalize();

        let cross_chunk_duplicate = consensus.append_imported_pruning_point_utxos(&[(first, entry.clone())], &mut multiset);
        assert!(matches!(cross_chunk_duplicate, Err(PruningImportError::DuplicateUtxoOutpoint(_))));
        assert_eq!(multiset.clone().finalize(), accepted_prefix_hash);

        let same_chunk_duplicate = [(second, entry.clone()), (second, entry.clone())];
        let same_chunk_result = consensus.append_imported_pruning_point_utxos(&same_chunk_duplicate, &mut multiset);
        assert!(matches!(same_chunk_result, Err(PruningImportError::DuplicateUtxoOutpoint(_))));
        assert_eq!(multiset.clone().finalize(), accepted_prefix_hash);

        // The rejected same-chunk write must not have inserted its first entry.
        consensus.append_imported_pruning_point_utxos(&[(second, entry)], &mut multiset).unwrap();
    }
}

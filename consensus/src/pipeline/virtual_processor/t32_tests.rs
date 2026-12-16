//! Native component qualification: actual accepted DAG state, RocksDB pruning and
//! proof/import APIs, with shortened depths and synthetic block hashes. These tests
//! do not qualify live P2P transport, the production depth, real PoW or wallet custody.

use crate::{
    consensus::test_consensus::TestConsensus,
    model::stores::{utxo_tree::TreeRootOwner, virtual_state::VirtualStateStoreReader},
};
use kaspa_consensus_core::{
    api::ConsensusApi,
    block::Block,
    blockstatus::BlockStatus,
    coinbase::MinerData,
    config::{Config, ConfigBuilder, params::pq_t32_devnet_params},
    pruning::PruningProofMetadata,
    trusted::TrustedBlock,
    utxo::state_commitment::{ImportedUtxoState, StateCommitmentScheme, TreeRoot, root_from_sorted_entries},
};
use kaspa_database::{prelude::ConnBuilder, utils::get_kaspa_tempdir};
use kaspa_hashes::Hash;
use kaspa_txscript::pay_to_pq_commitment;
use std::{collections::HashMap, path::Path, thread::JoinHandle, time::Duration};

struct Node {
    consensus: TestConsensus,
    handles: Vec<JoinHandle<()>>,
}

impl Node {
    fn new(consensus: TestConsensus) -> Self {
        let handles = consensus.init();
        Self { consensus, handles }
    }

    fn open(path: &Path, config: &Config) -> Self {
        let db = ConnBuilder::default().with_files_limit(10).with_db_path(path.to_owned()).build().unwrap();
        let (sender, _) = async_channel::unbounded();
        Self::new(TestConsensus::with_db(db, config, sender))
    }
}

impl Drop for Node {
    fn drop(&mut self) {
        self.consensus.shutdown(std::mem::take(&mut self.handles));
    }
}

fn config(archival: bool) -> Config {
    ConfigBuilder::new(pq_t32_devnet_params())
        .skip_proof_of_work()
        .edit_consensus_params(|p| {
            p.finality_depth = 20;
            p.merge_depth = 10;
            p.mergeset_size_limit = 4;
            p.ghostdag_k = 2;
            p.pruning_depth = 100;
            p.pruning_proof_m = 4;
        })
        .apply_args(|cfg| cfg.is_archival = archival)
        .build()
}

fn assert_materialized_virtual_root(consensus: &TestConsensus) -> TreeRoot {
    let stores = consensus.virtual_stores();
    let stores = stores.read();
    let state = stores.state.get().unwrap();
    let actual =
        root_from_sorted_entries(stores.utxo_set.iterator().map(|entry| entry.map(|(point, entry)| (point, entry.as_ref().clone()))))
            .unwrap();
    assert_eq!(state.tree_root, Some(actual));
    assert_eq!(state.utxo_commitment(StateCommitmentScheme::CanonicalT32V1), actual.commitment());
    assert_eq!(consensus.virtual_processor().lkg_virtual_state.load().tree_root, Some(actual));
    actual
}

async fn append(consensus: &TestConsensus, id: u64, parents: Vec<Hash>) -> Hash {
    let hash = id.into();
    // Compact PQ-class reward without a spend-key/signing claim in this state component test.
    let miner = MinerData::new(pay_to_pq_commitment(&[42; 32]), id.to_le_bytes().to_vec());
    let block = consensus.build_utxo_valid_block_with_parents(hash, parents, miner, vec![]);
    let commitment = block.header.utxo_commitment;
    let status = consensus.validate_and_insert_block(block.to_immutable()).virtual_state_task.await.unwrap();
    assert!(status.is_utxo_valid_or_pending());
    if status == BlockStatus::StatusUTXOValid {
        let tree = &consensus.virtual_processor().utxo_tree_store;
        assert_eq!(tree.required_root(TreeRootOwner::Block(hash), hash).unwrap().commitment(), commitment);
    }
    assert_materialized_virtual_root(consensus);
    hash
}

#[tokio::test]
async fn t32_native_dag_pruning_import_restart_component() {
    let config = config(false);
    let source = Node::new(TestConsensus::new(&config));
    let base = append(&source.consensus, 1, vec![config.genesis.hash]).await;
    let left = append(&source.consensus, 2, vec![base]).await;
    let left = append(&source.consensus, 3, vec![left]).await;
    let right = append(&source.consensus, 4, vec![base]).await;
    let right = append(&source.consensus, 5, vec![right]).await;
    let right = append(&source.consensus, 6, vec![right]).await;
    let mut parent = append(&source.consensus, 7, vec![left, right]).await;
    for id in 8..250 {
        parent = append(&source.consensus, id, vec![parent]).await;
    }
    tokio::time::timeout(Duration::from_secs(30), async {
        while source.consensus.get_block_status(base).is_some_and(|status| status.has_block_body()) {
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .expect("old body/root must actually be pruned");
    assert!(source.consensus.virtual_processor().utxo_tree_store.root(TreeRootOwner::Block(base)).unwrap().is_none());

    let (pruning_point, proof, points, mut trusted, entries, expected_root, proof_metadata) = {
        // Snapshot the needed material under the existing pruning session; no session is
        // retained across the target node's import or any asynchronous network-like wait.
        let lock = source.consensus.session_lock();
        let _guard = lock.blocking_read();
        let point = source.consensus.pruning_point();
        let proof = source.consensus.get_pruning_point_proof().as_ref().clone();
        let data = source.consensus.get_pruning_point_anticone_and_trusted_data().unwrap();
        let mut trusted = HashMap::new();
        for header in &data.daa_window_blocks {
            trusted
                .insert(header.header.hash, TrustedBlock::new(Block::from_header_arc(header.header.clone()), header.ghostdag.clone()));
        }
        for hash in &data.anticone {
            trusted.insert(
                *hash,
                TrustedBlock::new(source.consensus.get_block(*hash).unwrap(), source.consensus.get_ghostdag_data(*hash).unwrap()),
            );
        }
        let entries = source.consensus.get_pruning_point_utxos(point, None, 10_000, false).unwrap();
        let expected = source.consensus.virtual_processor().utxo_tree_store.required_root(TreeRootOwner::Pruning, point).unwrap();
        assert_eq!(expected.commitment(), source.consensus.get_header(point).unwrap().utxo_commitment);
        assert_eq!(expected.records as usize, entries.len());
        let metadata = PruningProofMetadata::new(source.consensus.get_header(parent).unwrap().blue_work);
        (
            point,
            proof,
            source.consensus.pruning_point_headers(),
            trusted.into_values().collect::<Vec<_>>(),
            entries,
            expected,
            metadata,
        )
    };
    assert!(entries.len() > 17);
    trusted.sort_unstable_by_key(|entry| entry.block.header.blue_work);
    let mut import_config = config.clone();
    import_config.process_genesis = false;
    let directory = get_kaspa_tempdir();
    let interrupted_generation;
    {
        // Real IBD validates against the initialized active consensus, then applies
        // the accepted proof to an empty staging consensus with no genesis state.
        let defender = Node::new(TestConsensus::new(&config));
        assert_eq!(defender.consensus.pruning_point(), config.genesis.hash);
        defender.consensus.validate_pruning_proof(&proof, &proof_metadata).unwrap();
        let target = Node::open(directory.path(), &import_config);
        assert!(target.consensus.get_header(config.genesis.hash).is_err());
        target.consensus.apply_pruning_proof(proof, &trusted).unwrap();
        target.consensus.import_pruning_points(points).unwrap();
        assert!(!target.consensus.is_pruning_utxoset_stable());
        assert!(target.consensus.is_consensus_in_transitional_ibd_state());
        for block in trusted {
            target.consensus.validate_and_insert_trusted_block(block).virtual_state_task.await.unwrap();
        }
        target.consensus.clear_body_missing_anticone_set();
        target.consensus.clear_pruning_utxo_set();
        let mut state = target.consensus.begin_pruning_point_utxo_import(pruning_point).unwrap();
        target.consensus.append_imported_pruning_point_utxos(&entries[..17], &mut state).unwrap();
        let ImportedUtxoState::T32 { root, .. } = state else { panic!("profile must choose T32 import") };
        assert_eq!(root.records, 17);
        assert_eq!(
            target.consensus.virtual_processor().utxo_tree_store.required_root(TreeRootOwner::Import, pruning_point).unwrap(),
            root
        );
        assert!(!target.consensus.is_pruning_utxoset_stable());
        assert!(target.consensus.is_consensus_in_transitional_ibd_state());
        interrupted_generation = target.consensus.utxo_set_generation();
        // Drop closes the actual node/DB while the import is durably incomplete.
    }

    let final_root;
    let continued;
    {
        let target = Node::open(directory.path(), &import_config);
        assert_ne!(target.consensus.utxo_set_generation(), interrupted_generation);
        assert!(!target.consensus.is_pruning_utxoset_stable());
        assert!(target.consensus.is_consensus_in_transitional_ibd_state());
        assert_eq!(
            target.consensus.virtual_processor().utxo_tree_store.required_root(TreeRootOwner::Import, pruning_point).unwrap().records,
            17
        );
        assert!(target.consensus.begin_pruning_point_utxo_import(pruning_point).is_err());
        assert!(!target.consensus.virtual_processor().resolve_virtual());
        // Follow the real retry contract: clear and restart, without inventing partial resume.
        let before_clear = target.consensus.utxo_set_generation();
        target.consensus.clear_pruning_utxo_set();
        assert_ne!(target.consensus.utxo_set_generation(), before_clear);
        let mut state = target.consensus.begin_pruning_point_utxo_import(pruning_point).unwrap();
        for chunk in entries.chunks(17) {
            target.consensus.append_imported_pruning_point_utxos(chunk, &mut state).unwrap();
        }
        let before_duplicate = state.clone().finalize();
        assert!(target.consensus.append_imported_pruning_point_utxos(&entries[..1], &mut state).is_err());
        assert_eq!(state.clone().finalize(), before_duplicate);
        target.consensus.import_pruning_point_utxo_set(pruning_point, state).unwrap();
        assert!(target.consensus.is_consensus_in_transitional_ibd_state());
        let adopted_generation = target.consensus.utxo_set_generation();
        target.consensus.set_pruning_utxoset_stable_flag(true);
        assert_eq!(target.consensus.utxo_set_generation(), adopted_generation);
        assert!(!target.consensus.is_consensus_in_transitional_ibd_state());
        assert_eq!(
            target.consensus.virtual_processor().utxo_tree_store.required_root(TreeRootOwner::Pruning, pruning_point).unwrap(),
            expected_root
        );
        assert!(target.consensus.virtual_processor().utxo_tree_store.root(TreeRootOwner::Import).unwrap().is_none());
        assert_materialized_virtual_root(&target.consensus);
        continued = append(&target.consensus, 10_000, vec![pruning_point]).await;
        final_root = assert_materialized_virtual_root(&target.consensus);
    }
    {
        let target = Node::open(directory.path(), &import_config);
        assert!(target.consensus.is_pruning_utxoset_stable());
        assert!(!target.consensus.is_consensus_in_transitional_ibd_state());
        assert_eq!(assert_materialized_virtual_root(&target.consensus), final_root);
        append(&target.consensus, 10_001, vec![continued]).await;
    }
}

#[tokio::test]
async fn t32_archival_retains_old_block_owner_component() {
    let config = config(true);
    let node = Node::new(TestConsensus::new(&config));
    let first = append(&node.consensus, 1, vec![config.genesis.hash]).await;
    let mut parent = first;
    for id in 2..230 {
        parent = append(&node.consensus, id, vec![parent]).await;
    }
    tokio::time::timeout(Duration::from_secs(30), async {
        while node.consensus.pruning_point() == config.genesis.hash {
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .expect("archival node must advance its pruning-point materialization");
    assert!(node.consensus.get_block_status(first).unwrap().has_block_body());
    let root = node.consensus.virtual_processor().utxo_tree_store.required_root(TreeRootOwner::Block(first), first).unwrap();
    assert_eq!(root.commitment(), node.consensus.get_header(first).unwrap().utxo_commitment);
}

use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap, HashSet, hash_map::Entry::Vacant},
    sync::Arc,
};

use itertools::Itertools;
use kaspa_consensus_core::{
    BlockHashMap, BlockHashSet, HashMapCustomHasher,
    blockhash::{BlockHashes, ORIGIN},
    errors::pruning::{PruningImportError, PruningImportResult},
    header::Header,
    pruning::PruningPointProof,
    trusted::TrustedBlock,
};
use kaspa_core::{debug, trace};
use kaspa_hashes::Hash;
use kaspa_pow::calc_block_level;
use kaspa_utils::{binary_heap::BinaryHeapExtensions, vec::VecExtensions};
use rocksdb::WriteBatch;

use crate::{
    model::{
        services::reachability::ReachabilityService,
        stores::{
            ghostdag::{GhostdagData, GhostdagStore},
            headers::HeaderStore,
            pruning::PruningProofDescriptor,
            reachability::StagingReachabilityStore,
            relations::StagingRelationsStore,
            virtual_state::VirtualState,
        },
    },
    processes::{
        ghostdag::{mergeset::unordered_mergeset_without_selected_parent, ordering::SortableBlock},
        reachability::inquirer as reachability,
        relations::RelationsStoreExtensions,
    },
};

use super::PruningProofManager;

struct DagEntry {
    header: Arc<Header>,
    parents: BlockHashSet,
}

fn validate_reachability_parent_order(dag: &BlockHashMap<DagEntry>) -> PruningImportResult<()> {
    for (hash, entry) in dag {
        for parent in &entry.parents {
            // Parents outside the retained proof are intentionally omitted during reconstruction.
            if dag.get(parent).is_some_and(|parent_entry| parent_entry.header.blue_work >= entry.header.blue_work) {
                return Err(PruningImportError::InvalidPruningProofParentOrder(*hash, *parent));
            }
        }
    }
    Ok(())
}

fn validate_trusted_ghostdag_data(headers: &[Arc<Header>], trusted_gd_map: &BlockHashMap<GhostdagData>) -> PruningImportResult<()> {
    // ORIGIN marks a selected parent outside the retained history. Every other link
    // must point to a retained direct parent with strictly less header blue work.
    let work_by_hash: HashMap<_, _> = headers.iter().map(|header| (header.hash, header.blue_work)).collect();
    for header in headers {
        let Some(gd) = trusted_gd_map.get(&header.hash) else { continue };
        if gd.blue_work != header.blue_work {
            return Err(PruningImportError::TrustedBlockBlueWorkMismatch(header.hash));
        }
        let parent = gd.selected_parent;
        if parent != ORIGIN
            && (!header.direct_parents().contains(&parent) || work_by_hash.get(&parent).is_none_or(|work| *work >= header.blue_work))
        {
            return Err(PruningImportError::InvalidTrustedSelectedParent(header.hash, parent));
        }
    }
    Ok(())
}

impl PruningProofManager {
    pub fn apply_proof(&self, proof: PruningPointProof, trusted_set: &[TrustedBlock]) -> PruningImportResult<()> {
        // Following validation of a pruning proof, various consensus storages must be updated

        let pruning_point_header = proof[0].last().unwrap().clone();
        let pruning_point = pruning_point_header.hash;

        // Build the descriptor based on the new proof before modifying it
        let descriptor = PruningProofDescriptor::from_proof(&proof, pruning_point, true);

        // Create a copy of the proof, since we're going to be mutating the proof passed to us
        let proof_sets = (0..=self.max_block_level)
            .map(|level| BlockHashSet::from_iter(proof[level as usize].iter().map(|header| header.hash)))
            .collect_vec();

        let mut expanded_proof = proof;
        let mut trusted_gd_map: BlockHashMap<GhostdagData> = BlockHashMap::new();
        // This loop expands the proof with the headers of the trusted set
        // and creates a hash to ghostdag data map of the trusted set
        for tb in trusted_set.iter() {
            trusted_gd_map.insert(tb.block.hash(), tb.ghostdag.clone().into());
            let tb_block_level = calc_block_level(&tb.block.header, self.max_block_level);

            (0..=tb_block_level).for_each(|current_proof_level| {
                // If this block was in the original proof, ignore it
                if proof_sets[current_proof_level as usize].contains(&tb.block.hash()) {
                    return;
                }
                // otherwise, add this block to the proof data
                expanded_proof[current_proof_level as usize].push(tb.block.header.clone());
            });
        }
        // topologically sort every level in the proof
        expanded_proof.iter_mut().for_each(|level_proof| {
            level_proof.sort_by(|a, b| a.blue_work.cmp(&b.blue_work));
        });

        validate_trusted_ghostdag_data(&expanded_proof[0], &trusted_gd_map)?;
        self.populate_reachability_and_headers(&expanded_proof)?;

        // sanity check
        {
            let reachability_read = self.reachability_store.read();
            for tb in trusted_set.iter() {
                // A trusted block not in the past of the pruning point is in its anticone and thus must have a body
                if tb.block.is_header_only() && !reachability_read.is_dag_ancestor_of(tb.block.hash(), pruning_point) {
                    return Err(PruningImportError::PruningPointAnticoneMissingBody(tb.block.hash()));
                }

                // Trusted blocks are expected to be in the pruning point anti-future.
                if tb.block.hash() != pruning_point && reachability_read.is_dag_ancestor_of(pruning_point, tb.block.hash()) {
                    return Err(PruningImportError::TrustedBlockInPruningPointFuture(tb.block.hash(), pruning_point));
                }
            }
        }
        // Populate ghostdag_store and relation store for every block in the proof
        trace!("Applying level 0 from the pruning point proof");
        // We are only interested in those ancestors that belong to the pruning proof,
        // so other parents are filtered out.
        // Since the dag is topologically sorted, we can construct the ancestors
        // on the fly rather than constructing it ahead of time
        let mut ancestors: HashSet<Hash> = HashSet::new();
        ancestors.insert(ORIGIN);

        for header in expanded_proof[0].iter() {
            let parents = Arc::new(
                self.parents_manager
                    .parents_at_level(header, 0)
                    .iter()
                    .copied()
                    .filter(|parent| ancestors.contains(parent))
                    .collect_vec()
                    .push_if_empty(ORIGIN),
            );

            self.relations_store.write().insert(header.hash, parents.clone()).unwrap();
            let gd = if let Some(gd) = trusted_gd_map.get(&header.hash) {
                gd.clone()
            } else {
                let calculated_gd = self
                    .ghostdag_manager
                    .try_ghostdag(&parents)
                    .ok_or(PruningImportError::PruningProofInvalidGhostdagWork(header.hash, 0))?;
                // Override the ghostdag data with the real blue score and blue work
                GhostdagData {
                    blue_score: header.blue_score,
                    blue_work: header.blue_work,
                    selected_parent: calculated_gd.selected_parent,
                    mergeset_blues: calculated_gd.mergeset_blues,
                    mergeset_reds: calculated_gd.mergeset_reds,
                    blues_anticone_sizes: calculated_gd.blues_anticone_sizes,
                }
            };
            self.ghostdag_store.insert(header.hash, Arc::new(gd)).unwrap();

            ancestors.insert(header.hash);
        }

        // Update virtual state based on proof derived pruning point.
        // updating of the utxoset is done separately as it requires downloading the new utxoset in its entirety.
        let virtual_parents = vec![pruning_point];
        let virtual_state = Arc::new(VirtualState {
            parents: virtual_parents.clone(),
            ghostdag_data: self
                .ghostdag_manager
                .try_ghostdag(&virtual_parents)
                .ok_or(PruningImportError::PruningProofInvalidGhostdagWork(pruning_point, 0))?,
            utxo_commitment: if self.virtual_stores.read().state.is_quhash() {
                crate::model::stores::virtual_state::UtxoCommitment::QuHash(pruning_point_header.utxo_commitment)
            } else {
                Default::default()
            },
            ..VirtualState::default()
        });

        let storage =
            |error: kaspa_database::prelude::StoreError| PruningImportError::UtxoSetImportError(format!("proof placeholder: {error}"));
        self.pruning_point_store.write().set_pruning_proof_descriptor(descriptor).map_err(storage)?;

        let mut batch = WriteBatch::default();
        let mut headers_write = self.headers_selected_tip_store.write();
        let mut headers = headers_write.clone_with_new_cache();
        headers
            .set_batch(&mut batch, SortableBlock { hash: pruning_point, blue_work: pruning_point_header.blue_work })
            .map_err(storage)?;
        let mut pruning_meta = self._pruning_meta_stores.write();
        let mut tips_write = self.body_tips_store.write();
        let mut tips = tips_write.clone_with_new_cache();
        tips.init_batch(&mut batch, &virtual_parents).map_err(storage)?;
        let mut virtual_stores = self.virtual_stores.write();
        let selected_chain = self.selected_chain_store.write();
        selected_chain.stage_init_with_pruning_point(&mut batch, pruning_point).map_err(storage)?;
        self.depth_store
            .clone_with_new_cache(kaspa_database::prelude::CachePolicy::Empty)
            .insert_batch(&mut batch, pruning_point, ORIGIN, ORIGIN)
            .map_err(storage)?;
        pruning_meta.stage_import(&mut batch, &[]).map_err(storage)?;
        // A proof supplies trusted anticone bodies separately. The placeholder
        // and unstable metadata become visible together only after the write.
        virtual_stores
            .state
            .commit_batch_after(batch, virtual_state, || {
                *headers_write = headers;
                *tips_write = tips;
                selected_chain.invalidate_cache();
                pruning_meta.import_committed(vec![]);
            })
            .map_err(storage)?;

        Ok(())
    }

    fn populate_reachability_and_headers(&self, proof: &PruningPointProof) -> PruningImportResult<()> {
        let capacity_estimate = self.estimate_proof_unique_size(proof);
        let mut dag = BlockHashMap::with_capacity(capacity_estimate);
        let mut up_heap = BinaryHeap::with_capacity(capacity_estimate);
        for header in proof.iter().flatten().cloned() {
            if let Vacant(e) = dag.entry(header.hash) {
                let mut parents = BlockHashSet::with_capacity(header.direct_parents().len() * 2);
                // We collect all available parent relations in order to maximize reachability information.
                // By taking into account parents from all levels we ensure that the induced DAG has valid
                // reachability information for each level-specific sub-DAG -- hence a single reachability
                // oracle can serve them all
                for level in 0..=self.max_block_level {
                    for parent in self.parents_manager.parents_at_level(&header, level) {
                        parents.insert(*parent);
                    }
                }

                up_heap.push(Reverse(SortableBlock { hash: header.hash, blue_work: header.blue_work }));
                e.insert(DagEntry { header, parents });
            }
        }

        // The expanded proof includes peer headers and edges that were not checked by proof validation.
        // Strictly increasing work on every retained edge makes the work ordering topological.
        validate_reachability_parent_order(&dag)?;
        for entry in dag.values() {
            let block_level = calc_block_level(&entry.header, self.max_block_level);
            self.headers_store.insert(entry.header.hash, entry.header.clone(), block_level).unwrap();
        }

        debug!("Estimated proof size: {}, actual size: {}", capacity_estimate, dag.len());

        for reverse_sortable_block in up_heap.into_sorted_iter() {
            // TODO: Convert to into_iter_sorted once it gets stable
            let hash = reverse_sortable_block.0.hash;
            let dag_entry = dag.get(&hash).unwrap();

            // Filter only existing parents
            let parents_in_dag = BinaryHeap::from_iter(
                dag_entry
                    .parents
                    .iter()
                    .cloned()
                    .filter(|parent| dag.contains_key(parent))
                    .map(|parent| SortableBlock { hash: parent, blue_work: dag.get(&parent).unwrap().header.blue_work }),
            );

            let reachability_read = self.reachability_store.upgradable_read();

            // Find the maximal parent antichain from the possibly redundant set of existing parents
            let mut reachability_parents: Vec<SortableBlock> = Vec::new();
            for parent in parents_in_dag.into_sorted_iter() {
                if reachability_read.is_dag_ancestor_of_any(parent.hash, &mut reachability_parents.iter().map(|parent| parent.hash)) {
                    continue;
                }

                reachability_parents.push(parent);
            }
            let reachability_parents_hashes =
                BlockHashes::new(reachability_parents.iter().map(|parent| parent.hash).collect_vec().push_if_empty(ORIGIN));
            let selected_parent = reachability_parents.iter().max().map(|parent| parent.hash).unwrap_or(ORIGIN);

            // Prepare batch
            let mut batch = WriteBatch::default();
            let mut reachability_relations_write = self.reachability_relations_store.write();
            let mut staging_reachability = StagingReachabilityStore::new(reachability_read);
            let mut staging_reachability_relations = StagingRelationsStore::new(&mut reachability_relations_write);

            // Stage
            staging_reachability_relations.insert(hash, reachability_parents_hashes.clone()).unwrap();
            let mergeset = unordered_mergeset_without_selected_parent(
                &staging_reachability_relations,
                &staging_reachability,
                selected_parent,
                &reachability_parents_hashes,
            );
            reachability::add_block(&mut staging_reachability, hash, selected_parent, &mut mergeset.iter().copied())
                .map_err(|err| PruningImportError::PruningProofReachability(hash, err.to_string()))?;

            // Commit
            let reachability_write = staging_reachability.commit(&mut batch).unwrap();
            staging_reachability_relations.commit(&mut batch).unwrap();

            // Write
            self.db.write(batch).unwrap();

            // Drop
            drop(reachability_write);
            drop(reachability_relations_write);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::consensus::test_consensus::TestConsensus;
    use kaspa_consensus_core::{
        api::ConsensusApi,
        block::Block,
        config::{Config, params::MAINNET_PARAMS},
    };

    #[test]
    fn reachability_order_checks_all_retained_parents() {
        let parent = Hash::from_u64_word(1);
        let child = Hash::from_u64_word(2);
        let pruned = Hash::from_u64_word(3);
        let mut dag = BlockHashMap::new();
        let mut parent_header = Header::from_precomputed_hash(parent, vec![]);
        parent_header.blue_work = 2u64.into();
        dag.insert(parent, DagEntry { header: Arc::new(parent_header), parents: BlockHashSet::new() });

        for (work, valid) in [(1u64, false), (2, false), (3, true)] {
            let mut child_header = Header::from_precomputed_hash(child, vec![pruned]);
            child_header.blue_work = work.into();
            // The parent set includes edges from higher levels, beyond the direct parents.
            dag.insert(child, DagEntry { header: Arc::new(child_header), parents: BlockHashSet::from_iter([pruned, parent]) });
            let result = validate_reachability_parent_order(&dag);
            if valid {
                result.unwrap();
            } else {
                assert!(matches!(result, Err(PruningImportError::InvalidPruningProofParentOrder(h, p)) if h == child && p == parent));
            }
        }
    }

    #[test]
    fn trusted_selected_parent_must_be_a_retained_direct_parent() {
        let parent = Hash::from_u64_word(1);
        let unrelated = Hash::from_u64_word(2);
        let child = Hash::from_u64_word(3);
        let missing = Hash::from_u64_word(4);
        let equal_work = Hash::from_u64_word(5);
        let mut child_header = Header::from_precomputed_hash(child, vec![parent, missing, equal_work]);
        child_header.blue_work = 1u64.into();
        let mut equal_work_header = Header::from_precomputed_hash(equal_work, vec![]);
        equal_work_header.blue_work = child_header.blue_work;
        let headers = [
            Arc::new(Header::from_precomputed_hash(parent, vec![])),
            Arc::new(Header::from_precomputed_hash(unrelated, vec![])),
            Arc::new(equal_work_header),
            Arc::new(child_header),
        ];
        let mut trusted = BlockHashMap::new();
        let trusted_data = |selected_parent| {
            let mut gd = GhostdagData::new_with_selected_parent(selected_parent, 1);
            gd.blue_work = 1u64.into();
            gd
        };
        for selected_parent in [ORIGIN, parent] {
            trusted.insert(child, trusted_data(selected_parent));
            validate_trusted_ghostdag_data(&headers, &trusted).unwrap();
        }

        for selected_parent in [unrelated, missing, equal_work] {
            trusted.insert(child, trusted_data(selected_parent));
            assert!(matches!(
                validate_trusted_ghostdag_data(&headers, &trusted),
                Err(PruningImportError::InvalidTrustedSelectedParent(h, p)) if h == child && p == selected_parent
            ));
        }
    }

    #[test]
    fn apply_proof_rejects_trusted_blue_work_that_does_not_match_the_header() {
        let consensus = TestConsensus::new(&Config::new(MAINNET_PARAMS));
        let proof = consensus.get_pruning_point_proof().unwrap().as_ref().clone();
        let header = proof[0].last().unwrap().clone();
        let hash = header.hash;
        let mut gd = GhostdagData::new_with_selected_parent(ORIGIN, 1);
        gd.blue_work = header.blue_work + 1u64;
        let trusted = TrustedBlock::new(Block::from_header_arc(header), (&gd).into());
        assert!(matches!(
            consensus.apply_pruning_proof(proof, &[trusted]),
            Err(PruningImportError::TrustedBlockBlueWorkMismatch(h)) if h == hash
        ));
    }
}

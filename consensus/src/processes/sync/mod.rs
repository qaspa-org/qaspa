use std::{cmp::min, iter::once, sync::Arc};

use itertools::Itertools;
use kaspa_consensus_core::errors::sync::{SyncManagerError, SyncManagerResult};
use kaspa_database::prelude::StoreResultExt;
use kaspa_hashes::Hash;
use kaspa_math::uint::malachite_base::num::arithmetic::traits::CeilingLogBase2;
use parking_lot::RwLock;

use crate::model::{
    services::reachability::{MTReachabilityService, ReachabilityService},
    stores::{
        ghostdag::GhostdagStoreReader, headers_selected_tip::HeadersSelectedTipStoreReader, pruning::PruningStoreReader,
        reachability::ReachabilityStoreReader, relations::RelationsStoreReader, selected_chain::SelectedChainStoreReader,
        statuses::StatusesStoreReader,
    },
};

use super::{ghostdag::ordering::SortableBlock, traversal_manager::DagTraversalManager};

// The nine samples requested on 10 BPS networks span at most 255 blue score steps.
const MAX_BLOCK_LOCATOR_PARENT_READS: usize = 512;

#[derive(Clone)]
pub struct SyncManager<
    S: RelationsStoreReader,
    T: ReachabilityStoreReader,
    U: GhostdagStoreReader,
    V: SelectedChainStoreReader,
    W: HeadersSelectedTipStoreReader,
    X: PruningStoreReader,
    Y: StatusesStoreReader,
> {
    mergeset_size_limit: u64,
    reachability_service: MTReachabilityService<T>,
    traversal_manager: DagTraversalManager<U, T, S>,
    ghostdag_store: Arc<U>,
    selected_chain_store: Arc<RwLock<V>>,
    _header_selected_tip_store: Arc<RwLock<W>>,
    pruning_point_store: Arc<RwLock<X>>,
    statuses_store: Arc<RwLock<Y>>,
}

impl<
    S: RelationsStoreReader,
    T: ReachabilityStoreReader,
    U: GhostdagStoreReader,
    V: SelectedChainStoreReader,
    W: HeadersSelectedTipStoreReader,
    X: PruningStoreReader,
    Y: StatusesStoreReader,
> SyncManager<S, T, U, V, W, X, Y>
{
    pub fn new(
        mergeset_size_limit: u64,
        reachability_service: MTReachabilityService<T>,
        traversal_manager: DagTraversalManager<U, T, S>,
        ghostdag_store: Arc<U>,
        selected_chain_store: Arc<RwLock<V>>,
        header_selected_tip_store: Arc<RwLock<W>>,
        pruning_point_store: Arc<RwLock<X>>,
        statuses_store: Arc<RwLock<Y>>,
    ) -> Self {
        Self {
            mergeset_size_limit,
            reachability_service,
            traversal_manager,
            ghostdag_store,
            selected_chain_store,
            _header_selected_tip_store: header_selected_tip_store,
            pruning_point_store,
            statuses_store,
        }
    }

    /// Returns the hashes of the blocks between low's antipast and high's antipast, or up to `max_blocks`, if provided.
    /// The result excludes low and includes high. If low == high, returns nothing. If max_blocks is some then it MUST be >= MergeSetSizeLimit
    /// because it returns blocks with MergeSet granularity, so if MergeSet > max_blocks, the function will return nothing which is undesired behavior.
    pub fn antipast_hashes_between(&self, low: Hash, high: Hash, max_blocks: Option<usize>) -> SyncManagerResult<(Vec<Hash>, Hash)> {
        let max_blocks = max_blocks.unwrap_or(usize::MAX);
        assert!(max_blocks >= self.mergeset_size_limit as usize);

        // If low is not in the chain of high - forward_chain_iterator will fail.
        // Therefore, we traverse down low's chain until we reach a block that is in
        // high's chain.
        // We keep original_low to filter out blocks in its past later down the road
        let original_low = low;
        let low = self.find_highest_common_chain_block(low, high)?;

        // A valid header status can outlive level-0 GHOSTDAG data after pruning.
        let blue_score = |hash| self.ghostdag_store.get_blue_score(hash).map_err(|_| SyncManagerError::MissingGhostdagData(hash));
        let low_bs = blue_score(low)?;
        let high_bs = blue_score(high)?;
        assert!(low_bs <= high_bs);

        let mut highest_reached = low; // The highest chain block we reached before completing/reaching a limit
        let mut blocks = Vec::with_capacity(min(max_blocks, (high_bs - low_bs) as usize));
        for current in self.reachability_service.forward_chain_iterator(low, high, true).skip(1) {
            let gd = self.ghostdag_store.get_data(current).map_err(|_| SyncManagerError::MissingGhostdagData(current))?;
            if blocks.len() + gd.mergeset_size() > max_blocks {
                break;
            }
            let sort_key = |&hash| -> SyncManagerResult<SortableBlock> {
                let work = self.ghostdag_store.get_blue_work(hash).map_err(|_| SyncManagerError::MissingGhostdagData(hash))?;
                Ok(SortableBlock::new(hash, work))
            };
            // Merge the two sorted lists in consensus order. Yield an error as
            // soon as either list cannot supply a sort key.
            let mergeset = gd
                .mergeset_blues
                .iter()
                .skip(1)
                .map(sort_key)
                .merge_by(gd.mergeset_reds.iter().map(sort_key), |a, b| a.as_ref().ok() <= b.as_ref().ok());
            for hash in once(Ok(gd.selected_parent)).chain(mergeset.map(|block| block.map(|block| block.hash))) {
                let hash = hash?;
                if !self.reachability_service.is_dag_ancestor_of(hash, original_low) {
                    blocks.push(hash);
                }
            }
            highest_reached = current;
        }

        // The process above doesn't return `highest_reached`, so include it explicitly unless it is `low`
        if low != highest_reached {
            blocks.push(highest_reached);
        }

        Ok((blocks, highest_reached))
    }

    pub fn find_highest_common_chain_block(&self, low: Hash, high: Hash) -> SyncManagerResult<Hash> {
        self.reachability_service
            .default_backward_chain_iterator(low)
            .find(|candidate| self.reachability_service.is_chain_ancestor_of(*candidate, high))
            .ok_or(SyncManagerError::NoCommonChainBlock(low, high))
    }

    /// Returns a logarithmic amount of blocks sampled from the virtual selected chain between `low` and `high`.
    /// Expects both blocks to be on the virtual selected chain, otherwise an error is returned
    pub fn create_virtual_selected_chain_block_locator(&self, low: Option<Hash>, high: Option<Hash>) -> SyncManagerResult<Vec<Hash>> {
        let low = low.unwrap_or_else(|| self.pruning_point_store.read().pruning_point().unwrap());
        let sc_read = self.selected_chain_store.read();
        let high = high.unwrap_or_else(|| sc_read.get_tip().unwrap().1);
        if low == high {
            return Ok(vec![low]);
        }

        let low_index = match sc_read.get_by_hash(low).optional().unwrap() {
            Some(index) => index,
            None => return Err(SyncManagerError::BlockNotInSelectedParentChain(low)),
        };

        let high_index = match sc_read.get_by_hash(high).optional().unwrap() {
            Some(index) => index,
            None => return Err(SyncManagerError::BlockNotInSelectedParentChain(high)),
        };

        if low_index > high_index {
            return Err(SyncManagerError::LowHashHigherThanHighHash(low, high));
        }

        let mut locator = Vec::with_capacity((high_index - low_index).ceiling_log_base_2() as usize);
        let mut step = 1;
        let mut current_index = high_index;
        while current_index > low_index {
            locator.push(sc_read.get_by_index(current_index).unwrap());
            if current_index < step {
                break;
            }

            current_index -= step;
            step *= 2;
        }

        locator.push(low);
        Ok(locator)
    }

    pub fn get_missing_block_body_hashes(&self, high: Hash) -> SyncManagerResult<Vec<Hash>> {
        let pp = self.pruning_point_store.read().pruning_point().unwrap();
        if !self.reachability_service.is_chain_ancestor_of(pp, high) {
            return Err(SyncManagerError::PruningPointNotInChain(pp, high));
        }

        let mut highest_with_body = None;
        let mut forward_iterator = self.reachability_service.forward_chain_iterator(pp, high, true).tuple_windows();
        let mut backward_iterator = self.reachability_service.backward_chain_iterator(high, pp, true);
        loop {
            // We loop from both directions in parallel in order to use the shorter path
            let Some((parent, current)) = forward_iterator.next() else {
                break;
            };
            let status = self.statuses_store.read().get(current).unwrap();
            if status.is_header_only() {
                // Going up, the first parent which has a header-only child is our target
                highest_with_body = Some(parent);
                break;
            }

            let Some(backward_current) = backward_iterator.next() else {
                break;
            };
            let status = self.statuses_store.read().get(backward_current).unwrap();
            if status.has_block_body() {
                // Since this iterator is going down, current must be the highest with body
                highest_with_body = Some(backward_current);
                break;
            }
        }

        if highest_with_body.is_none_or(|h| h == high) {
            return Ok(vec![]);
        };

        let (mut hashes_between, _) = self.antipast_hashes_between(highest_with_body.unwrap(), high, None)?;
        let statuses = self.statuses_store.read();
        hashes_between.retain(|&h| statuses.get(h).unwrap().is_header_only());

        Ok(hashes_between)
    }

    /// Samples the selected parent chain from `high` toward `low`. The count or parent read budget may truncate it.
    pub fn create_block_locator_from_pruning_point(
        &self,
        high: Hash,
        low: Hash,
        limit: Option<usize>,
    ) -> SyncManagerResult<Vec<Hash>> {
        if !self.reachability_service.is_chain_ancestor_of(low, high) {
            return Err(SyncManagerError::LocatorLowHashNotInHighHashChain(low, high));
        }
        if limit == Some(0) {
            return Ok(Vec::new());
        }

        let low_bs = self.ghostdag_store.get_blue_score(low).unwrap();
        let mut remaining_parent_reads = MAX_BLOCK_LOCATOR_PARENT_READS;
        let mut current = high;
        let mut step = 1;
        let mut locator = Vec::new();
        loop {
            locator.push(current);
            if limit == Some(locator.len()) {
                break;
            }

            let current_gd = self.ghostdag_store.get_compact_data(current).unwrap();

            // Nothing more to add once the low node has been added.
            if current_gd.blue_score <= low_bs {
                break;
            }

            // Calculate the previous sample's blue score without targeting below `low`.
            let next_bs = if current_gd.blue_score < step || current_gd.blue_score - step < low_bs {
                low_bs
            } else {
                current_gd.blue_score - step
            };

            // Walk down current's selected parent chain to the appropriate ancestor
            let Some(next) =
                self.traversal_manager.lowest_chain_block_above_or_equal_to_blue_score(current, next_bs, &mut remaining_parent_reads)
            else {
                break;
            };
            current = next;

            // Double the distance between included hashes
            step = step.saturating_mul(2);
        }

        Ok(locator)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{config::ConfigBuilder, consensus::test_consensus::TestConsensus};
    use kaspa_consensus_core::{api::ConsensusApi, config::params::MAINNET_PARAMS};

    #[tokio::test]
    async fn pruning_point_locator_keeps_only_completed_samples_within_budget() {
        let config = ConfigBuilder::new(MAINNET_PARAMS).skip_proof_of_work().build();
        let consensus = TestConsensus::new(&config);
        let wait_handles = consensus.init();
        let genesis = config.genesis.hash;
        let mut parent = genesis;
        for index in 1..=520u64 {
            let hash = index.into();
            consensus.add_header_only_block_with_parents(hash, vec![parent]).await.unwrap();
            parent = hash;
        }

        tokio::task::spawn_blocking(move || {
            let expected: Vec<Hash> = [520u64, 519, 517, 513, 505, 489, 457, 393, 265, 9].into_iter().map(Hash::from).collect();
            assert_eq!(consensus.create_block_locator_from_pruning_point(parent, usize::MAX).unwrap(), expected);
            assert_eq!(consensus.create_block_locator_from_pruning_point(parent, 9).unwrap(), expected[..9]);
            assert!(consensus.create_block_locator_from_pruning_point(parent, 0).unwrap().is_empty());
            assert_eq!(
                consensus.create_block_locator_from_pruning_point(2u64.into(), 9).unwrap(),
                vec![2u64.into(), 1u64.into(), genesis]
            );
            consensus.shutdown(wait_handles);
        })
        .await
        .unwrap();
    }
}

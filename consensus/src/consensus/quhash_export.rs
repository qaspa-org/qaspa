#[cfg(test)]
mod tests;

use super::Consensus;
use crate::model::stores::{headers::HeaderStoreReader, pruning::PruningStoreReader, pruning_meta::PruningMetaStores};
use kaspa_consensus_core::{
    api::{QUHASH_EXPORT_CHUNK_SIZE, QuHashExportMode, QuHashUtxoRangeConsumer},
    errors::consensus::{ConsensusError, ConsensusResult},
};
use kaspa_database::prelude::{CachePolicy, StoreError, StoreResult, StoreResultExt};
use kaspa_hashes::Hash;
use kaspa_quhash::wire::{METADATA_SIZE, encode_link, encode_metadata};
use kaspa_quhash_store::{ActiveFrameStoreReader, BlockQueueStore, FrameDataStore};

const UTXO_BATCH_SIZE: usize = 1000;

impl Consensus {
    /// Guard one local read. Neither a pruning lock nor a DB iterator may survive into a send callback.
    fn read_quhash_export<T>(&self, expected_pp: Hash, read: impl FnOnce(&PruningMetaStores) -> StoreResult<T>) -> ConsensusResult<T> {
        if !self.config.uses_quhash() {
            return Err(ConsensusError::General("QuHash range requested on a MuHash network"));
        }

        let _guard = self.pruning_lock.blocking_read();
        let point = self.pruning_point_store.read();
        let meta = self.pruning_meta_stores.read();
        // The new point can be published before its UTXO set has caught up.
        if point.pruning_point().optional().map_err(export_error)? != Some(expected_pp)
            || meta.utxoset_position().optional().map_err(export_error)? != Some(expected_pp)
            || !meta.try_stable().map_err(export_error)?
        {
            return Err(ConsensusError::UnexpectedPruningPoint);
        }
        read(&meta).map_err(export_error)
    }

    pub(super) fn export_quhash(
        &self,
        expected_pp: Hash,
        start_frame: u64,
        end_frame: u64,
        mode: QuHashExportMode,
        send_metadata: &mut dyn FnMut([u8; METADATA_SIZE]) -> ConsensusResult<()>,
        send_chunk: &mut dyn FnMut(Vec<u8>) -> ConsensusResult<()>,
    ) -> ConsensusResult<()> {
        let cursors = kaspa_quhash_store::DbBlockQueueStore::new(self.db.clone(), CachePolicy::Empty);
        let headers = self.headers_store.clone_with_new_cache(CachePolicy::Empty, CachePolicy::Empty);
        let (cursor, commitment) = self.read_quhash_export(expected_pp, |_| {
            Ok((cursors.block_cursor(expected_pp)?, headers.get_header(expected_pp)?.utxo_commitment))
        })?;
        if cursor.frame_count > cursor.next_seq || kaspa_quhash::wire::open_cursor(&encode_metadata(&cursor), commitment).is_none() {
            return Err(ConsensusError::General("inconsistent QuHash cursor"));
        }
        let end_frame = if end_frame == 0 { cursor.frame_count } else { end_frame };
        let metadata = encode_metadata(&cursor);
        if cursor.frame_count == 0 && start_frame == 0 && end_frame == 0 {
            send_metadata(metadata)?;
            return self.read_quhash_export(expected_pp, |_| Ok(()));
        }
        if start_frame >= end_frame || end_frame > cursor.frame_count {
            return Err(ConsensusError::General("invalid QuHash frame range"));
        }

        let mut seq = cursor.next_seq - 1 - start_frame;
        let mut tail = if start_frame == 0 {
            cursor.tail_hash
        } else {
            let active = kaspa_quhash_store::DbActiveFrameStore::new(self.db.clone(), CachePolicy::Empty);
            self.read_quhash_export(expected_pp, |_| active.active_tail(seq))?
        };
        send_metadata(metadata)?;

        // One frame can span several chunks, with a wait for peer credit between them.
        let mut send = |data| {
            self.read_quhash_export(expected_pp, |_| Ok(()))?;
            send_chunk(data)
        };
        let mut chunk = Vec::new();
        let mut append = |mut bytes: &[u8]| -> ConsensusResult<()> {
            while !bytes.is_empty() {
                if chunk.capacity() == 0 {
                    chunk.reserve_exact(QUHASH_EXPORT_CHUNK_SIZE);
                }
                let count = bytes.len().min(QUHASH_EXPORT_CHUNK_SIZE - chunk.len());
                let (part, rest) = bytes.split_at(count);
                bytes = rest;
                chunk.extend_from_slice(part);
                if chunk.len() == QUHASH_EXPORT_CHUNK_SIZE {
                    send(std::mem::take(&mut chunk))?;
                }
            }
            Ok(())
        };

        let remaining = end_frame - start_frame;
        let frames = kaspa_quhash_store::DbFrameDataStore::new(self.db.clone(), CachePolicy::Empty);
        for offset in 1..=remaining {
            let frame = self.read_quhash_export(expected_pp, |_| frames.frame(seq, tail))?;
            super::quhash_import::verify_frame(&frame, tail).map_err(|err| ConsensusError::GeneralOwned(err.to_string()))?;
            if seq == cursor.first_seq() && (frame.prev_tail() != cursor.head_hash || cursor.skip >= frame.events().len() as u64) {
                return Err(ConsensusError::General("inconsistent oldest QuHash frame"));
            }
            if mode != QuHashExportMode::Events {
                append(&encode_link(&frame))?;
            }
            if mode != QuHashExportMode::Links {
                append(frame.event_bytes())?;
            }
            if offset < remaining {
                seq -= 1;
                tail = frame.prev_tail();
            }
        }
        if !chunk.is_empty() {
            send(chunk)?;
        }
        self.read_quhash_export(expected_pp, |_| Ok(()))
    }

    pub(super) fn export_utxo_range(
        &self,
        expected_pp: Hash,
        start_outpoint_prefix: Hash,
        end_outpoint_prefix: Option<Hash>,
        consume: &mut QuHashUtxoRangeConsumer<'_>,
    ) -> ConsensusResult<()> {
        if end_outpoint_prefix.is_some_and(|end| start_outpoint_prefix >= end) {
            return Err(ConsensusError::General("invalid UTXO outpoint prefix range"));
        }
        let mut after = None;
        loop {
            let batch = self.read_quhash_export(expected_pp, |meta| {
                meta.utxo_set
                    .outpoint_range(start_outpoint_prefix, end_outpoint_prefix, after)
                    .take(UTXO_BATCH_SIZE)
                    .collect::<StoreResult<Vec<_>>>()
            })?;
            let Some((last, _)) = batch.last() else { return Ok(()) };
            after = Some(*last);
            let done = batch.len() < UTXO_BATCH_SIZE;
            consume(batch)?;
            if done {
                return self.read_quhash_export(expected_pp, |_| Ok(()));
            }
        }
    }
}

fn export_error(error: StoreError) -> ConsensusError {
    ConsensusError::GeneralOwned(format!("QuHash pruning-point export: {error}"))
}

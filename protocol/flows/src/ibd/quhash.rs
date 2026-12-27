//! Combined receiver adapted from 08c686251478ae7523ed8b6d5c994fa3eecf3c54,
//! protocol/flows/src/ibd/quhash.rs. Authentication and checkpointing are
//! owned by the session's import lease.
use super::streams::receive_before;
use crate::ibd::{IBD_BATCH_SIZE, IbdFlow, UtxosetChunk};
#[cfg(feature = "quhash-test-fixture")]
use crate::quhash_test_fixture::{Boundary, Disconnect};
use kaspa_consensus_core::errors::pruning::PruningImportError;
use kaspa_consensus_core::{
    api::{QUHASH_EXPORT_CHUNK_SIZE, QUHASH_EXPORT_METADATA_SIZE, QuHashImport},
    errors::consensus::ConsensusError,
};
use kaspa_consensusmanager::ConsensusProxy;
use kaspa_hashes::{HASH_SIZE, Hash};
use kaspa_p2p_lib::quhash::{QUEUE_WINDOW, ROW_LIMIT};
use kaspa_p2p_lib::{
    IncomingRoute,
    common::{DEFAULT_TIMEOUT, ProtocolError},
    make_message,
    pb::{
        QuHashRange, RequestNextPruningPointQuHashChunkMessage, RequestNextPruningPointUtxoSetChunkMessage,
        RequestPruningPointUtxoRangeMessage, kaspad_message::Payload,
    },
};
use std::ops::Range;
use tokio::{task::spawn_blocking, time::Instant};

impl IbdFlow {
    pub(super) async fn sync_pruning_point_quhash(
        &mut self,
        consensus: &ConsensusProxy,
        pruning_point: Hash,
    ) -> Result<(), ProtocolError> {
        let session = consensus.clone();
        let mut import = run_import(consensus, move || Ok(session.open_quhash_import(pruning_point)?)).await?;
        let mut deadline = Instant::now() + DEFAULT_TIMEOUT;
        if let Some(start_frame) = import.queue_start() {
            import = self.download_quhash_queue(consensus, import, pruning_point, start_frame, &mut deadline).await?;
        }
        while let Some(range) = import.begin_utxo_range() {
            import = self.download_quhash_utxo_range(consensus, import, pruning_point, range, &mut deadline).await?;
        }
        let ctx = self.ctx.clone();
        let installed = consensus.clone();
        #[cfg(feature = "quhash-test-fixture")]
        let barrier = Disconnect::receiver(&ctx, pruning_point).map(|probe| (probe, self.router.clone()));
        run_import(consensus, move || {
            import.finish(&|| {
                #[cfg(feature = "quhash-test-fixture")]
                if let Some((probe, router)) = &barrier {
                    futures::executor::block_on(probe.disconnect(Boundary::DuringReset, router));
                }
                ctx.consensus_manager
                    .reset_consensus_generation(installed.utxo_set_generation())
                    .map_err(PruningImportError::UtxoSetImportError)
            })?;
            ctx.on_pruning_point_utxoset_override();
            #[cfg(feature = "quhash-test-fixture")]
            if let Some((probe, _)) = barrier {
                probe.installed();
            }
            Ok(())
        })
        .await
    }

    async fn download_quhash_queue(
        &mut self,
        consensus: &ConsensusProxy,
        mut import: Box<dyn QuHashImport>,
        pruning_point: Hash,
        start_frame: u64,
        deadline: &mut Instant,
    ) -> Result<Box<dyn QuHashImport>, ProtocolError> {
        self.router
            .request_quhash(make_message!(
                Payload::RequestPruningPointQuHash,
                QuHashRange { pruning_point_hash: Some(pruning_point.into()), start_frame, end_frame: 0 }
            ))
            .await?;

        let reply = pruning_state_reply(&mut self.incoming_route, *deadline).await?;
        let Some(Payload::QuHashMetadata(metadata)) = reply else {
            return Err(ProtocolError::UnexpectedMessage(stringify!(Payload::QuHashMetadata), reply.as_ref().map(Into::into)));
        };
        if metadata.data.len() != QUHASH_EXPORT_METADATA_SIZE {
            return Err(ProtocolError::Other("invalid QuHash metadata length"));
        }
        let (returned_import, remaining) = run_import(consensus, move || {
            let remaining = import.begin_queue(&metadata.data)?;
            Ok((import, remaining))
        })
        .await?;
        import = returned_import;
        #[cfg(feature = "quhash-test-fixture")]
        if let Some(probe) = Disconnect::receiver(&self.ctx, pruning_point) {
            probe.disconnect(Boundary::BeforeFirstChunk, &self.router).await;
        }

        let mut window = QuHashQueueWindow { remaining, chunks: 0 };
        while window.remaining != 0 {
            let reply = pruning_state_reply(&mut self.incoming_route, *deadline).await?;
            let Some(Payload::QuHashChunk(chunk)) = reply else {
                return Err(ProtocolError::UnexpectedMessage(stringify!(Payload::QuHashChunk), reply.as_ref().map(Into::into)));
            };
            let grant_credit = window.receive_chunk(chunk.data.len())?;
            import = run_import(consensus, move || {
                import.append_queue(&chunk.data)?;
                Ok(import)
            })
            .await?;
            *deadline = Instant::now() + DEFAULT_TIMEOUT;
            if grant_credit {
                self.router
                    .request_quhash(make_message!(
                        Payload::RequestNextPruningPointQuHashChunk,
                        RequestNextPruningPointQuHashChunkMessage {}
                    ))
                    .await?;
            }
        }
        self.router.finish_quhash_queue(window.chunks)?;
        Ok(import)
    }

    async fn download_quhash_utxo_range(
        &mut self,
        consensus: &ConsensusProxy,
        mut import: Box<dyn QuHashImport>,
        pruning_point: Hash,
        range: Range<u32>,
        deadline: &mut Instant,
    ) -> Result<Box<dyn QuHashImport>, ProtocolError> {
        if range.end > 128 || range.is_empty() {
            return Err(ProtocolError::Other("invalid QuHash range"));
        }
        self.router
            .request_quhash(make_message!(
                Payload::RequestPruningPointUtxoRange,
                RequestPruningPointUtxoRangeMessage {
                    pruning_point_hash: Some(pruning_point.into()),
                    start_outpoint_prefix: Some(
                        bucket_prefix(range.start).ok_or(ProtocolError::Other("invalid QuHash range start"))?.into()
                    ),
                    end_outpoint_prefix: bucket_prefix(range.end).map(Into::into),
                }
            ))
            .await?;

        let mut window = QuHashUtxoWindow::default();
        loop {
            match pruning_state_reply(&mut self.incoming_route, *deadline).await? {
                Some(Payload::PruningPointUtxoSetChunk(chunk)) => {
                    let count = chunk.outpoint_and_utxo_entry_pairs.len();
                    let grant_credit = window.receive_chunk(count)?;
                    if count != 0 {
                        import = run_import(consensus, move || {
                            let records: UtxosetChunk = chunk.try_into()?;
                            import.append_utxos(&records)?;
                            Ok(import)
                        })
                        .await?;
                        #[cfg(feature = "quhash-test-fixture")]
                        if let Some(probe) = Disconnect::receiver(&self.ctx, pruning_point) {
                            probe.disconnect(Boundary::AfterRows, &self.router).await;
                        }
                        *deadline = Instant::now() + DEFAULT_TIMEOUT;
                    }
                    if grant_credit {
                        self.router
                            .request_quhash(make_message!(
                                Payload::RequestNextPruningPointUtxoSetChunk,
                                RequestNextPruningPointUtxoSetChunkMessage {}
                            ))
                            .await?;
                    }
                }
                Some(Payload::DonePruningPointUtxoSetChunks(_)) => {
                    return run_import(consensus, move || {
                        import.end_utxo_range()?;
                        Ok(import)
                    })
                    .await;
                }
                payload => {
                    return Err(ProtocolError::UnexpectedMessage(
                        stringify!(Payload::PruningPointUtxoSetChunk | Payload::DonePruningPointUtxoSetChunks),
                        payload.as_ref().map(Into::into),
                    ));
                }
            }
        }
    }
}

// The bucket occupies the high seven bits of the outpoint. The exclusive
// end of the last bucket (128) lies beyond the largest possible prefix.
fn bucket_prefix(bucket: u32) -> Option<Hash> {
    let mut bytes = [0; HASH_SIZE];
    bytes[0] = u8::try_from(bucket.checked_mul(2)?).ok()?;
    Some(Hash::from_bytes(bytes))
}

async fn run_import<T: Send + 'static>(
    consensus: &ConsensusProxy,
    work: impl FnOnce() -> Result<T, ProtocolError> + Send + 'static,
) -> Result<T, ProtocolError> {
    // Keep the session guard and import lease in the blocking worker through each write.
    let session = consensus.clone();
    spawn_blocking(move || {
        let _session = session;
        work()
    })
    .await
    .map_err(|err| ProtocolError::OtherOwned(format!("QuHash import task failed: {err}")))?
}

async fn pruning_state_reply(route: &mut IncomingRoute, deadline: Instant) -> Result<Option<Payload>, ProtocolError> {
    let message = receive_before(route.recv(), deadline).await?.ok_or(ProtocolError::ConnectionClosed)?;
    if matches!(message.payload, Some(Payload::UnexpectedPruningPoint(_))) {
        return Err(ConsensusError::UnexpectedPruningPoint.into());
    }
    Ok(message.payload)
}

struct QuHashQueueWindow {
    remaining: u64,
    chunks: usize,
}

impl QuHashQueueWindow {
    fn receive_chunk(&mut self, bytes: usize) -> Result<bool, ProtocolError> {
        let expected = self.remaining.min(QUHASH_EXPORT_CHUNK_SIZE as u64);
        if expected == 0 || bytes as u64 != expected {
            return Err(ProtocolError::OtherOwned(format!("QuHash chunk has {bytes} bytes, expected {expected}")));
        }
        self.remaining -= expected;
        self.chunks += 1;
        if self.chunks == QUEUE_WINDOW && self.remaining != 0 {
            self.chunks = 0;
            return Ok(true);
        }
        Ok(false)
    }
}

#[derive(Default)]
struct QuHashUtxoWindow {
    chunks: usize,
    saw_empty: bool,
}

impl QuHashUtxoWindow {
    fn receive_chunk(&mut self, records: usize) -> Result<bool, ProtocolError> {
        if self.saw_empty {
            return Err(ProtocolError::Other("received a UTXO chunk after the empty terminal chunk"));
        }
        if records > ROW_LIMIT {
            return Err(ProtocolError::Other("pruning-point UTXO chunk exceeds the record limit"));
        }
        self.saw_empty = records == 0;
        self.chunks += 1;
        if self.chunks == IBD_BATCH_SIZE {
            self.chunks = 0;
            return Ok(true);
        }
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bucket_boundaries_are_zero_padded_outpoint_prefixes() {
        for bucket in 0..128 {
            let prefix = bucket_prefix(bucket).unwrap().as_bytes();
            assert_eq!(u32::from(prefix[0]), bucket * 2);
            assert_eq!(prefix[1..], [0; HASH_SIZE - 1]);
        }
        assert_eq!(bucket_prefix(128), None);
    }

    #[test]
    fn queue_credit_requires_remaining_bytes() {
        let window_bytes = QUEUE_WINDOW.saturating_mul(QUHASH_EXPORT_CHUNK_SIZE) as u64;
        for extra in [0, 1] {
            let mut window = QuHashQueueWindow { remaining: window_bytes.saturating_add(extra), chunks: 0 };
            for index in 1..=QUEUE_WINDOW {
                assert_eq!(window.receive_chunk(QUHASH_EXPORT_CHUNK_SIZE).unwrap(), index == QUEUE_WINDOW && extra != 0);
            }
            if extra != 0 {
                assert!(!window.receive_chunk(extra as usize).unwrap());
            }
            assert_eq!(window.remaining, 0);
            assert!(window.receive_chunk(1).is_err());
        }
    }

    #[test]
    fn queue_chunk_rejects_wrong_length() {
        let mut window = QuHashQueueWindow { remaining: QUHASH_EXPORT_CHUNK_SIZE as u64 + 1, chunks: 0 };
        assert!(window.receive_chunk(QUHASH_EXPORT_CHUNK_SIZE + 1).is_err());
        assert!(window.receive_chunk(0).is_err());
        assert!(window.receive_chunk(1).is_err());
        assert!(!window.receive_chunk(QUHASH_EXPORT_CHUNK_SIZE).unwrap());
        assert!(window.receive_chunk(0).is_err());
        assert!(window.receive_chunk(2).is_err());
        assert!(!window.receive_chunk(1).unwrap());
    }

    #[test]
    fn range_credits_a_terminal_empty_chunk() {
        let mut window = QuHashUtxoWindow::default();
        assert!(window.receive_chunk(ROW_LIMIT + 1).is_err());
        for _ in 1..IBD_BATCH_SIZE {
            assert!(!window.receive_chunk(1).unwrap());
        }
        assert!(window.receive_chunk(0).unwrap());
        assert!(window.receive_chunk(QUHASH_EXPORT_CHUNK_SIZE + 1).is_err());
        assert!(window.receive_chunk(0).is_err());
        assert!(window.receive_chunk(1).is_err());

        let mut next_range = QuHashUtxoWindow::default();
        assert!(!next_range.receive_chunk(ROW_LIMIT).unwrap());
    }

    #[test]
    fn exact_queue_terminal_sizes() {
        const S: u64 = 1_048_576;
        for size in [0, 1, S - 1, S, S + 1, 10 * S, 10 * S + 1] {
            let mut window = QuHashQueueWindow { remaining: size, chunks: 0 };
            let mut credits = 0;
            for n in 0..size.div_ceil(S) {
                let length = (size - n * S).min(S) as usize;
                if window.receive_chunk(length).unwrap() {
                    credits += 1;
                }
            }
            assert_eq!(credits, usize::from(size > 10 * S));
            assert_eq!(window.remaining, 0);
            assert!(window.receive_chunk(1).is_err());
        }
    }
}

//! Combined stream adapted from 08c686251478ae7523ed8b6d5c994fa3eecf3c54,
//! protocol/flows/src/v12/request_pruning_point_quhash.rs.
use super::{EXPORT_BYTES, EXPORT_CHANNEL_CAPACITY, MAX_QUEUE_ENVELOPE};
use crate::{flow_context::FlowContext, flow_trait::Flow, ibd::IBD_BATCH_SIZE};
use kaspa_consensus_core::{
    api::QuHashExportMode,
    constants::BLOCK_VERSION,
    errors::consensus::{ConsensusError, ConsensusResult},
    tx::{TransactionOutpoint, UtxoEntry},
};
use kaspa_hashes::Hash;
use kaspa_p2p_lib::quhash::{QUEUE_WINDOW, ROW_ENVELOPE_LIMIT, ROW_LIMIT};
use kaspa_p2p_lib::{
    IncomingRoute, Router,
    common::{DEFAULT_TIMEOUT, ProtocolError},
    dequeue_with_timeout, make_message,
    pb::{
        DonePruningPointUtxoSetChunksMessage, KaspadMessage, OutpointAndUtxoEntryPair, PruningPointUtxoSetChunkMessage,
        QuHashChunkMessage, QuHashMetadataMessage, UnexpectedPruningPointMessage, kaspad_message::Payload,
    },
    unwrap_message,
};
use prost::Message;
use std::sync::Arc;
use tokio::{sync::mpsc, task::spawn_blocking};

enum ExportRequest {
    QuHash((Hash, u64, u64)),
    Utxos((Hash, Hash, Option<Hash>)),
}

pub(crate) struct RequestPruningPointQuHashFlow {
    ctx: FlowContext,
    router: Arc<Router>,
    incoming_route: IncomingRoute,
}

#[async_trait::async_trait]
impl Flow for RequestPruningPointQuHashFlow {
    fn router(&self) -> Option<Arc<Router>> {
        Some(self.router.clone())
    }

    async fn start(&mut self) -> Result<(), ProtocolError> {
        if !self.ctx.config.uses_quhash() {
            return Err(ProtocolError::Other("QuHash profile required"));
        }
        loop {
            let message = self.incoming_route.recv().await.ok_or(ProtocolError::ConnectionClosed)?;
            let request = match message.payload {
                Some(Payload::RequestPruningPointQuHash(range)) => ExportRequest::QuHash(range.try_into()?),
                Some(Payload::RequestPruningPointUtxoRange(range)) => ExportRequest::Utxos(range.try_into()?),
                payload => {
                    return Err(ProtocolError::UnexpectedMessage(
                        "a combined QuHash or UTXO range request",
                        payload.as_ref().map(Into::into),
                    ));
                }
            };
            self.serve(request).await?;
        }
    }
}

impl RequestPruningPointQuHashFlow {
    pub(crate) fn new(ctx: FlowContext, router: Arc<Router>, incoming_route: IncomingRoute) -> Self {
        Self { ctx, router, incoming_route }
    }

    async fn serve(&mut self, request: ExportRequest) -> Result<(), ProtocolError> {
        let expected_pp = match &request {
            ExportRequest::QuHash((point, ..)) | ExportRequest::Utxos((point, ..)) => *point,
        };
        if expected_pp == self.ctx.config.genesis.hash {
            return Err(ProtocolError::Other("cannot request the genesis UTXO set"));
        }
        let consensus = self.ctx.consensus();
        // Reserve before reading/building. A stalled transport holds this
        // allocation until dequeue. The worker owns a share until it exits.
        let budget = Arc::new(
            self.ctx
                .quhash_export_bytes
                .clone()
                .try_acquire_many_owned(EXPORT_BYTES as u32)
                .map_err(|_| ProtocolError::Other("QuHash export capacity exhausted"))?,
        );
        let worker_budget = budget.clone();
        let (sender, mut replies) = mpsc::channel(EXPORT_CHANNEL_CAPACITY);
        let is_quhash = matches!(request, ExportRequest::QuHash(..));
        let row_limit = ROW_ENVELOPE_LIMIT;
        #[cfg(feature = "quhash-test-fixture")]
        let probe = crate::quhash_test_fixture::Disconnect::sender(&self.ctx, expected_pp);
        #[cfg(feature = "quhash-test-fixture")]
        let row_limit = if let Some(probe) = &probe {
            match &request {
                ExportRequest::QuHash((_, offset, _)) => probe.queue(*offset),
                ExportRequest::Utxos((_, start, _)) => probe.rows(*start),
            }
            // Force an ordinary byte-driven split on the tiny fixture.
            if probe.with_small_rows() { 2048 } else { row_limit }
        } else {
            row_limit
        };

        let worker = spawn_blocking(move || {
            let _guard = worker_budget;
            let send = |message: KaspadMessage| {
                let limit = if is_quhash { MAX_QUEUE_ENVELOPE } else { ROW_ENVELOPE_LIMIT };
                if message.encoded_len() > limit {
                    return Err(ConsensusError::General("oversized pruning point reply"));
                }
                sender.blocking_send(message).map_err(|_| ConsensusError::General("QuHash export canceled"))
            };
            // Never hold a pruning session across a callback or credit wait.
            let header = {
                let session = futures::executor::block_on(consensus.session_blocking());
                session.get_header(session.pruning_point())?
            };
            if header.hash != expected_pp {
                return send(make_message!(Payload::UnexpectedPruningPoint, UnexpectedPruningPointMessage {}));
            }
            if header.version != BLOCK_VERSION {
                return Err(ConsensusError::General("invalid pruning header version"));
            }
            let session = consensus.unguarded_session_blocking();
            let result = match request {
                ExportRequest::QuHash((point, start, end)) => session.stream_pruning_point_quhash(
                    point,
                    start,
                    end,
                    QuHashExportMode::Combined,
                    &mut |data| send(make_message!(Payload::QuHashMetadata, QuHashMetadataMessage { data: data.to_vec() })),
                    &mut |data| send(make_message!(Payload::QuHashChunk, QuHashChunkMessage { data })),
                ),
                ExportRequest::Utxos((point, start, end)) => session.stream_pruning_point_utxo_range(point, start, end, &mut |rows| {
                    export_utxo_chunks(rows, row_limit, |chunk| send(make_message!(Payload::PruningPointUtxoSetChunk, chunk)))
                }),
            };
            // Terminal messages follow the same credit rules as the next chunk. In particular, if the
            // point changes after a full window, consume its credit before returning to the request loop.
            match result {
                Ok(()) if !is_quhash => {
                    send(make_message!(Payload::DonePruningPointUtxoSetChunks, DonePruningPointUtxoSetChunksMessage {}))
                }
                Err(ConsensusError::UnexpectedPruningPoint) => {
                    send(make_message!(Payload::UnexpectedPruningPoint, UnexpectedPruningPointMessage {}))
                }
                result => result,
            }
        });

        let router = &self.router;
        #[cfg(feature = "quhash-test-fixture")]
        let probe = probe.as_ref();
        let sent = send_windowed(
            is_quhash,
            async || self.incoming_route.recv().await,
            &mut replies,
            |msg| async move {
                #[cfg(feature = "quhash-test-fixture")]
                let barrier = probe.filter(|p| p.pause_after(&msg));
                router.send_quhash_reply(msg).await?;
                #[cfg(feature = "quhash-test-fixture")]
                if let Some(p) = barrier {
                    p.wait_for_disconnect().await?;
                }
                Ok(())
            },
        )
        .await;
        // Unblock a producer waiting for capacity before joining after any send error.
        drop(replies);
        let produced = worker.await.map_err(|e| ProtocolError::OtherOwned(format!("pruning-point export worker failed: {e}")))?;
        drop(budget);
        sent?;
        produced?;
        Ok(())
    }
}

enum CreditReceiver<'a> {
    Peer(&'a mut IncomingRoute),
    #[cfg(test)]
    Test(&'a mut mpsc::Receiver<KaspadMessage>),
}

impl CreditReceiver<'_> {
    async fn recv(&mut self) -> Option<KaspadMessage> {
        match self {
            Self::Peer(route) => route.recv().await,
            #[cfg(test)]
            Self::Test(route) => route.recv().await,
        }
    }
}

async fn send_windowed<F: Future<Output = Result<(), ProtocolError>>>(
    is_quhash: bool,
    mut credit_receiver: CreditReceiver<'_>,
    replies: &mut mpsc::Receiver<KaspadMessage>,
    mut send: impl FnMut(KaspadMessage) -> F,
) -> Result<(), ProtocolError> {
    if is_quhash && let Some(metadata) = replies.recv().await {
        send(metadata).await?;
    }
    let window = if is_quhash { QUEUE_WINDOW } else { IBD_BATCH_SIZE };
    let mut chunks = 0usize;
    while let Some(chunk) = replies.recv().await {
        // A terminal reply after a full window needs a credit too. An
        // exhausted queue never awaits a credit for a nonexistent Done.
        if chunks == window {
            let credit = tokio::time::timeout(DEFAULT_TIMEOUT, credit_receiver.recv())
                .await
                .map_err(|_| ProtocolError::Timeout(DEFAULT_TIMEOUT))?;
            if is_quhash {
                unwrap_message!(credit, Payload::RequestNextPruningPointQuHashChunk)?;
            } else {
                unwrap_message!(credit, Payload::RequestNextPruningPointUtxoSetChunk)?;
            }
            chunks = 0;
        }
        send(chunk).await?;
        chunks += 1;
    }
    Ok(())
}

fn export_utxo_chunks(
    rows: impl IntoIterator<Item = (TransactionOutpoint, UtxoEntry)>,
    max_message_size: usize,
    mut send: impl FnMut(PruningPointUtxoSetChunkMessage) -> ConsensusResult<()>,
) -> ConsensusResult<()> {
    let mut pairs = Vec::with_capacity(ROW_LIMIT);
    let mut payload_len = 0usize;
    for (outpoint, entry) in rows {
        let pair: OutpointAndUtxoEntryPair = (&outpoint, &entry).into();
        let pair_len = prost::encoding::message::encoded_len(1, &pair);
        if utxo_chunk_message_len(pair_len)? > max_message_size {
            return Err(ConsensusError::General("UTXO exceeds the P2P message size limit"));
        }
        if pairs.len() == ROW_LIMIT
            || utxo_chunk_message_len(payload_len.checked_add(pair_len).ok_or(ConsensusError::General("UTXO length overflow"))?)?
                > max_message_size
        {
            send(PruningPointUtxoSetChunkMessage { outpoint_and_utxo_entry_pairs: std::mem::take(&mut pairs) })?;
            pairs.reserve_exact(ROW_LIMIT);
            payload_len = 0;
        }
        pairs.push(pair);
        payload_len = payload_len.checked_add(pair_len).ok_or(ConsensusError::General("UTXO length overflow"))?;
    }
    if !pairs.is_empty() {
        send(PruningPointUtxoSetChunkMessage { outpoint_and_utxo_entry_pairs: pairs })?;
    }
    Ok(())
}

fn utxo_chunk_message_len(payload_len: usize) -> ConsensusResult<usize> {
    // PruningPointUtxoSetChunk has field number 25 in KaspadMessage. Route IDs are zero.
    prost::encoding::key_len(25)
        .checked_add(prost::length_delimiter_len(payload_len))
        .and_then(|n| n.checked_add(payload_len))
        .ok_or(ConsensusError::General("UTXO length overflow"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use kaspa_consensus_core::tx::ScriptPublicKey;

    #[test]
    fn utxo_chunks_fit_the_protobuf_envelope_and_preserve_order() {
        let entry = UtxoEntry { script_public_key: ScriptPublicKey::from_vec(0, vec![0x51; 100]), ..Default::default() };
        let hash = Hash::from_bytes([0x10; 32]);
        let rows = [0, 65536, 256, 1, 65537, 257, 2].map(|index| (TransactionOutpoint::new(hash, index), entry.clone()));
        let pairs: Vec<_> = rows.iter().map(|(outpoint, entry)| (outpoint, entry).into()).collect();
        let first_chunk = PruningPointUtxoSetChunkMessage { outpoint_and_utxo_entry_pairs: pairs[..2].to_vec() };
        let max_size = make_message!(Payload::PruningPointUtxoSetChunk, first_chunk).encoded_len();
        let mut chunks = Vec::new();
        export_utxo_chunks(rows.clone(), max_size, |chunk| {
            let len = make_message!(Payload::PruningPointUtxoSetChunk, chunk.clone()).encoded_len();
            assert!(len <= max_size);
            chunks.push(chunk);
            Ok(())
        })
        .unwrap();
        assert_eq!(chunks[0].outpoint_and_utxo_entry_pairs.len(), 2);
        assert_eq!(chunks.into_iter().flat_map(|chunk| chunk.outpoint_and_utxo_entry_pairs).collect::<Vec<_>>(), pairs);

        assert!(export_utxo_chunks(rows, 1, |_| panic!("oversized record reached the peer")).is_err());
    }

    #[test]
    fn utxo_chunks_cap_the_record_count() {
        let end = u32::try_from(ROW_LIMIT).unwrap();
        let rows = (0..=end).map(|index| (TransactionOutpoint::new(Hash::default(), index), UtxoEntry::default()));
        let mut sizes = Vec::new();
        export_utxo_chunks(rows, ROW_ENVELOPE_LIMIT, |chunk| {
            sizes.push(chunk.outpoint_and_utxo_entry_pairs.len());
            Ok(())
        })
        .unwrap();
        assert_eq!(sizes, [ROW_LIMIT, 1]);
    }

    #[tokio::test]
    async fn no_credit_pauses_the_next_reply_even_on_point_change() {
        use kaspa_p2p_lib::pb::{QuHashRange, RequestNextPruningPointQuHashChunkMessage, RequestNextPruningPointUtxoSetChunkMessage};
        use std::cell::Cell;

        for queue in [true, false] {
            for point_changed in [true, false] {
                for wrong_credit in [true, false] {
                    tokio::task::yield_now().await;
                    let (tx, mut replies) = mpsc::channel(IBD_BATCH_SIZE + 1);
                    let (peer, mut incoming) = mpsc::channel(1);
                    let before_credit = if queue {
                        tx.try_send(make_message!(Payload::QuHashMetadata, QuHashMetadataMessage { data: vec![0; 120] })).unwrap();
                        for _ in 0..QUEUE_WINDOW {
                            tx.try_send(make_message!(Payload::QuHashChunk, QuHashChunkMessage { data: vec![1] })).unwrap();
                        }
                        QUEUE_WINDOW + 1
                    } else {
                        for _ in 0..IBD_BATCH_SIZE {
                            tx.try_send(make_message!(Payload::PruningPointUtxoSetChunk, PruningPointUtxoSetChunkMessage::default()))
                                .unwrap();
                        }
                        IBD_BATCH_SIZE
                    };
                    if point_changed {
                        tx.try_send(make_message!(Payload::UnexpectedPruningPoint, UnexpectedPruningPointMessage {})).unwrap();
                    } else if !queue {
                        tx.try_send(make_message!(Payload::DonePruningPointUtxoSetChunks, DonePruningPointUtxoSetChunksMessage {}))
                            .unwrap();
                    }
                    drop(tx);
                    let count = Cell::new(0);
                    let mut transfer = Box::pin(send_windowed(
                        queue,
                        async || incoming.recv().await,
                        &mut replies,
                        |_| {
                            count.set(count.get() + 1);
                            std::future::ready(Ok(()))
                        },
                    ));
                    let first = futures::poll!(transfer.as_mut());
                    assert_eq!(count.get(), before_credit);
                    if queue && !point_changed {
                        assert!(matches!(first, std::task::Poll::Ready(Ok(()))));
                        continue;
                    }
                    assert!(first.is_pending());
                    let credit = if wrong_credit {
                        make_message!(Payload::RequestPruningPointQuHash, QuHashRange::default())
                    } else if queue {
                        make_message!(Payload::RequestNextPruningPointQuHashChunk, RequestNextPruningPointQuHashChunkMessage {})
                    } else {
                        make_message!(Payload::RequestNextPruningPointUtxoSetChunk, RequestNextPruningPointUtxoSetChunkMessage {})
                    };
                    peer.try_send(credit).unwrap();
                    assert_eq!(transfer.await.is_err(), wrong_credit);
                    assert_eq!(count.get(), before_credit + usize::from(!wrong_credit));
                }
            }
        }
    }

    #[tokio::test]
    async fn canceled_export_releases_a_blocked_third_reply() {
        let (tx, rx) = mpsc::channel(EXPORT_CHANNEL_CAPACITY);
        let (ready, started) = tokio::sync::oneshot::channel();
        let producer = spawn_blocking(move || {
            tx.blocking_send(()).unwrap();
            tx.blocking_send(()).unwrap();
            ready.send(()).unwrap();
            tx.blocking_send(())
        });
        started.await.unwrap();
        drop(rx);
        assert!(producer.await.unwrap().is_err());
    }
}

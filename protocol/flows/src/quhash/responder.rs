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
    make_message,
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
        let sent = send_windowed(is_quhash, CreditReceiver::Peer(&mut self.incoming_route), &mut replies, |msg| async move {
            #[cfg(feature = "quhash-test-fixture")]
            let barrier = probe.filter(|p| p.pause_after(&msg));
            router.send_quhash_reply(msg).await?;
            #[cfg(feature = "quhash-test-fixture")]
            if let Some(p) = barrier {
                p.wait_for_disconnect().await?;
            }
            Ok(())
        })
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
                    let mut transfer = Box::pin(send_windowed(queue, CreditReceiver::Test(&mut incoming), &mut replies, |_| {
                        count.set(count.get() + 1);
                        std::future::ready(Ok(()))
                    }));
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

#[cfg(test)]
mod loopback {
    //! Exercise the responder's real credit loop over two local Tonic routers.
    //! Synthetic ordered reward records replace the database and a test initializer
    //! registers the negotiated routes. No handshake, consensus install or mining.
    //! Run with `cargo test --locked -p kaspa-p2p-flows --lib quhash::responder::loopback::credit_windows -- --exact --nocapture`.

    use super::*;
    use kaspa_consensus_core::{
        api::QUHASH_EXPORT_CHUNK_SIZE as CHUNK,
        constants::{PQ_PAYMENT_COMMITMENT_SIZE, PQ_PAYMENT_SCRIPT_VERSION},
        quhash::{MAX_FRAME_EVENTS, hash_utxo},
        tx::ScriptPublicKey,
    };
    use kaspa_p2p_lib::{
        Adaptor, ConnectionInitializer, Hub, KaspadMessagePayloadType as Route,
        pb::{
            PingMessage, PongMessage, QuHashRange, RequestNextPruningPointQuHashChunkMessage,
            RequestNextPruningPointUtxoSetChunkMessage, RequestPruningPointUtxoRangeMessage,
        },
    };
    use kaspa_quhash::{
        Cursor, Event, Frame, frame_root, link_frame,
        wire::{FrameDecoder, LINK_SIZE, Position, encode_link, encode_metadata, open_cursor},
    };
    use std::{cell::Cell, net::TcpListener, time::Duration};

    struct Peer {
        router: Arc<Router>,
        data: IncomingRoute,
        control: IncomingRoute,
    }

    struct Register(mpsc::Sender<Peer>);

    #[async_trait::async_trait]
    impl ConnectionInitializer for Register {
        async fn initialize_connection(&self, router: Arc<Router>) -> Result<(), ProtocolError> {
            assert!(router.net_address().ip().is_loopback());
            router.require_quhash();
            let (data, control) = if router.is_outbound() {
                (
                    router.subscribe(vec![
                        Route::QuHashMetadata,
                        Route::QuHashChunk,
                        Route::PruningPointUtxoSetChunk,
                        Route::DonePruningPointUtxoSetChunks,
                        Route::UnexpectedPruningPoint,
                    ]),
                    Route::Pong,
                )
            } else {
                (
                    router.subscribe_with_capacity(
                        vec![
                            Route::RequestPruningPointQuHash,
                            Route::RequestNextPruningPointQuHashChunk,
                            Route::RequestPruningPointUtxoRange,
                            Route::RequestNextPruningPointUtxoSetChunk,
                        ],
                        2,
                    ),
                    Route::Ping,
                )
            };
            let control = router.subscribe(vec![control]);
            router.start();
            self.0.try_send(Peer { router, data, control }).map_err(|_| ProtocolError::ConnectionClosed)
        }
    }

    // 54,203 links and 98,952 records fill exactly ten chunks. One newest
    // single-output frame adds a short eleventh chunk to the full stream.
    const FRAMES: usize = 54_203;
    const ROWS: usize = 98_952;
    const NEWEST: usize = LINK_SIZE + size_of::<Event>();

    fn row(i: usize) -> (TransactionOutpoint, UtxoEntry) {
        let pairs = ROWS - FRAMES;
        let (frame, output) = if i < pairs * 2 { (i / 2, (i % 2) as u32) } else { (i - pairs, 0) };
        let mut id = [0; 32];
        id[24..].copy_from_slice(&(frame as u64 + 1).to_be_bytes());
        let script = ScriptPublicKey::from_vec(PQ_PAYMENT_SCRIPT_VERSION, vec![42; PQ_PAYMENT_COMMITMENT_SIZE]);
        (
            TransactionOutpoint::new(Hash::from_bytes(id), output),
            UtxoEntry::new(1_000_000 + i as u64, script, 100 + frame as u64, true),
        )
    }

    fn fixture() -> (Cursor, Vec<u8>) {
        let mut cursor = Cursor::initial();
        let mut bytes = vec![0; 10 * CHUNK + NEWEST];
        let mut end = bytes.len();
        for seq in 0..=FRAMES {
            let count = if seq < ROWS - FRAMES { 2 } else { 1 };
            let start = cursor.length as usize;
            let events: Vec<_> = (start..start + count)
                .map(|i| {
                    let (outpoint, entry) = row(i);
                    Event::create(outpoint.transaction_id, hash_utxo(&outpoint, &entry))
                })
                .collect();
            let root = frame_root(&events).unwrap();
            let frame = Frame::from_storage(cursor.tail_hash, root, &events);
            cursor.tail_hash = link_frame(&cursor.tail_hash, count, &root);
            cursor.length += count as u64;
            cursor.frame_count += 1;
            cursor.next_seq += 1;
            // The combined stream presents newest first.
            let link = end - LINK_SIZE - frame.event_bytes().len();
            bytes[link..link + LINK_SIZE].copy_from_slice(&encode_link(&frame));
            bytes[link + LINK_SIZE..end].copy_from_slice(frame.event_bytes());
            end = link;
        }
        assert_eq!(end, 0);
        assert_eq!(cursor.length as usize, ROWS + 1);
        (cursor, bytes)
    }

    #[derive(Clone, Copy, Debug)]
    enum Request {
        Queue,
        Resume,
        Rows,
        RowsPointMoved,
    }

    impl Request {
        fn row_count(self) -> usize {
            if matches!(self, Self::RowsPointMoved) { ROWS } else { ROWS + 1 }
        }

        fn message(self, point: Hash) -> KaspadMessage {
            match self {
                Self::Queue | Self::Resume => make_message!(
                    Payload::RequestPruningPointQuHash,
                    QuHashRange {
                        pruning_point_hash: Some(point.into()),
                        start_frame: u64::from(matches!(self, Self::Resume)),
                        end_frame: 0,
                    }
                ),
                Self::Rows | Self::RowsPointMoved => make_message!(
                    Payload::RequestPruningPointUtxoRange,
                    RequestPruningPointUtxoRangeMessage {
                        pruning_point_hash: Some(point.into()),
                        start_outpoint_prefix: Some(Hash::default().into()),
                        end_outpoint_prefix: None,
                    }
                ),
            }
        }

        fn produce(self, cursor: Cursor, bytes: &[u8], tx: mpsc::Sender<KaspadMessage>) {
            match self {
                Self::Queue | Self::Resume => {
                    tx.blocking_send(make_message!(
                        Payload::QuHashMetadata,
                        QuHashMetadataMessage { data: encode_metadata(&cursor).to_vec() }
                    ))
                    .unwrap();
                    let offset = if matches!(self, Self::Resume) { NEWEST } else { 0 };
                    for chunk in bytes[offset..].chunks(CHUNK) {
                        tx.blocking_send(make_message!(Payload::QuHashChunk, QuHashChunkMessage { data: chunk.to_vec() })).unwrap();
                    }
                }
                Self::Rows | Self::RowsPointMoved => {
                    export_utxo_chunks((0..self.row_count()).map(row), ROW_ENVELOPE_LIMIT, |chunk| {
                        tx.blocking_send(make_message!(Payload::PruningPointUtxoSetChunk, chunk)).unwrap();
                        Ok(())
                    })
                    .unwrap();
                    // Model a point advance detected at the final export check.
                    let terminal = if matches!(self, Self::RowsPointMoved) {
                        make_message!(Payload::UnexpectedPruningPoint, UnexpectedPruningPointMessage {})
                    } else {
                        make_message!(Payload::DonePruningPointUtxoSetChunks, DonePruningPointUtxoSetChunksMessage {})
                    };
                    tx.blocking_send(terminal).unwrap();
                }
            }
        }
    }

    async fn exercise(request: Request, client: &mut Peer, server: &mut Peer, cursor: Cursor, bytes: Arc<[u8]>) {
        let point = Hash::from(if matches!(request, Request::RowsPointMoved) { 122u64 } else { 123u64 });
        let message = request.message(point);
        client.router.request_quhash(message.clone()).await.unwrap();
        assert_eq!(server.data.recv().await.unwrap(), message);
        let queue = matches!(request, Request::Queue | Request::Resume);
        let (tx, mut rx) = mpsc::channel(EXPORT_CHANNEL_CAPACITY);
        let source = bytes.clone();
        let mut worker = spawn_blocking(move || request.produce(cursor, &source, tx));
        let attempts = Cell::new(0usize);
        let outgoing = &server.router;
        let sender = send_windowed(queue, CreditReceiver::Peer(&mut server.data), &mut rx, |message| {
            attempts.set(attempts.get() + 1);
            outgoing.send_quhash_reply(message)
        });
        let receive = async {
            let mut decoder = FrameDecoder::default();
            let mut position = Position::new(cursor);
            if queue {
                let Some(Payload::QuHashMetadata(meta)) = client.data.recv().await.unwrap().payload else {
                    panic!("missing metadata")
                };
                assert_eq!(open_cursor(&meta.data, cursor.commitment()), Some(cursor));
                if matches!(request, Request::Resume) {
                    // Authenticate the one previously downloaded frame before resuming.
                    let mut prefix = &bytes[..NEWEST];
                    assert!(decoder.read(&mut prefix, &mut position, MAX_FRAME_EVENTS).unwrap().is_some());
                    assert!(prefix.is_empty());
                }
            }
            let mut remaining = position.remaining_bytes().unwrap() as usize;
            let mut envelopes = 0usize;
            let mut records = 0usize;
            let mut credits = 0;
            let window = if queue { QUEUE_WINDOW } else { IBD_BATCH_SIZE };
            let extra = usize::from(!matches!(request, Request::Resume));
            for index in 0..window + extra {
                if index == window {
                    let credit = if queue {
                        make_message!(Payload::RequestNextPruningPointQuHashChunk, RequestNextPruningPointQuHashChunkMessage {})
                    } else {
                        make_message!(Payload::RequestNextPruningPointUtxoSetChunk, RequestNextPruningPointUtxoSetChunkMessage {})
                    };
                    client.router.request_quhash(credit).await.unwrap();
                    credits += 1;
                }
                let message = client.data.recv().await.unwrap();
                let len = message.encoded_len();
                assert!(len <= if queue { MAX_QUEUE_ENVELOPE } else { ROW_ENVELOPE_LIMIT });
                envelopes += len;
                match message.payload {
                    Some(Payload::QuHashChunk(chunk)) if queue => {
                        assert_eq!(chunk.data.len(), remaining.min(CHUNK));
                        remaining -= chunk.data.len();
                        let mut input = chunk.data.as_slice();
                        while !input.is_empty() {
                            decoder.read(&mut input, &mut position, MAX_FRAME_EVENTS).unwrap();
                        }
                    }
                    Some(Payload::PruningPointUtxoSetChunk(chunk)) if !queue && index < window => {
                        let decoded: Vec<(TransactionOutpoint, UtxoEntry)> = chunk.try_into().unwrap();
                        assert_eq!(decoded.len(), ROW_LIMIT.min(request.row_count() - records));
                        for actual in decoded {
                            assert_eq!(actual, row(records));
                            records += 1;
                        }
                    }
                    Some(Payload::DonePruningPointUtxoSetChunks(_)) if matches!(request, Request::Rows) && index == window => {
                        assert_eq!(records, ROWS + 1);
                    }
                    Some(Payload::UnexpectedPruningPoint(_)) if matches!(request, Request::RowsPointMoved) && index == window => {
                        assert_eq!(records, ROWS);
                    }
                    other => panic!("unexpected reply for {request:?}: {:?}", other.as_ref().map(Route::from)),
                }
                if index + 1 == window {
                    // The producer has supplied the next reply, if any. Use a
                    // round trip on an independent route as a progress barrier
                    // while the peer withholds credit. No timing-based sleep.
                    (&mut worker).await.unwrap();
                    let nonce = envelopes as u64;
                    let ping = make_message!(Payload::Ping, PingMessage { nonce });
                    client.router.enqueue(ping.clone()).await.unwrap();
                    assert_eq!(server.control.recv().await.unwrap(), ping);
                    let pong = make_message!(Payload::Pong, PongMessage { nonce });
                    outgoing.enqueue(pong.clone()).await.unwrap();
                    assert_eq!(client.control.recv().await.unwrap(), pong);
                    assert_eq!(attempts.get(), window + usize::from(queue));
                }
            }
            if queue {
                assert_eq!(remaining, 0);
                assert!(position.complete());
                assert_eq!(position.expected_tail, cursor.head_hash);
                client.router.finish_quhash_queue(if extra == 0 { window } else { extra }).unwrap();
            }
            assert_eq!(credits, extra);
            assert_eq!(attempts.get(), window + extra + usize::from(queue));
            println!(
                "{request:?}: window={window}, credits={credits}, replies={}, protobuf_bytes_after_metadata={envelopes}, rows={records}",
                attempts.get()
            );
        };
        let (sent, ()) = tokio::join!(sender, receive);
        sent.unwrap();
    }

    #[tokio::test]
    async fn credit_windows() {
        assert_eq!((QUEUE_WINDOW, IBD_BATCH_SIZE, ROW_LIMIT, CHUNK), (10, 99, 1000, 1 << 20));
        let (cursor, bytes) = spawn_blocking(fixture).await.unwrap();
        let bytes: Arc<[u8]> = bytes.into();
        tokio::time::timeout(DEFAULT_TIMEOUT, async {
            let (accepted, mut incoming) = mpsc::channel(1);
            let (connected, mut outgoing) = mpsc::channel(1);
            let addr = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
            let listener = Adaptor::bidirectional(addr.into(), Hub::new(), Arc::new(Register(accepted)), Default::default()).unwrap();
            let dialer = Adaptor::client_only(Hub::new(), Arc::new(Register(connected)), Default::default());
            dialer.connect_peer_with_retries(addr.to_string(), 20, Duration::from_millis(50)).await.unwrap();
            let mut server = incoming.recv().await.unwrap();
            let mut client = outgoing.recv().await.unwrap();
            // Point 122 advances after its 99th row envelope. On this same
            // connection, the next request must start point 123 at frame zero.
            // A leftover credit would be read in place of that request.
            for request in [Request::RowsPointMoved, Request::Queue, Request::Resume, Request::Rows] {
                exercise(request, &mut client, &mut server, cursor, bytes.clone()).await;
            }
            dialer.close().await;
            listener.close().await;
        })
        .await
        .expect("loopback credit exchange timed out");
    }
}

//!
//! Logical stream abstractions used throughout the IBD negotiation protocols
//!

use kaspa_consensus_core::{
    BlockHashSet,
    errors::consensus::ConsensusError,
    header::Header,
    tx::{TransactionOutpoint, UtxoEntry},
};
use kaspa_core::{debug, info};
use kaspa_p2p_lib::{
    IncomingRoute, Router,
    common::{DEFAULT_TIMEOUT, ProtocolError},
    convert::{header::HeaderFormat, header::Versioned, model::trusted::TrustedDataEntry},
    make_message,
    pb::{
        KaspadMessage, RequestNextHeadersMessage, RequestNextPruningPointAndItsAnticoneBlocksMessage,
        RequestNextPruningPointUtxoSetChunkMessage, kaspad_message::Payload,
    },
};
use std::sync::Arc;
use tokio::time::{Instant, timeout, timeout_at};

pub const IBD_BATCH_SIZE: usize = kaspa_p2p_lib::quhash::ROW_WINDOW;

pub(super) async fn receive_before(
    receive: impl Future<Output = Option<KaspadMessage>>,
    deadline: Instant,
) -> Result<Option<KaspadMessage>, ProtocolError> {
    if Instant::now() >= deadline {
        return Err(ProtocolError::Timeout(DEFAULT_TIMEOUT));
    }
    let received = timeout_at(deadline, receive).await.map_err(|_| ProtocolError::Timeout(DEFAULT_TIMEOUT))?;
    // Tokio can return a ready message even if the timer has expired.
    if Instant::now() >= deadline {
        return Err(ProtocolError::Timeout(DEFAULT_TIMEOUT));
    }
    Ok(received)
}

pub struct TrustedEntryStream<'a, 'b> {
    router: &'a Router,
    incoming_route: &'b mut IncomingRoute,
    header_format: HeaderFormat,
    eligible_hashes: BlockHashSet,
    i: usize,
}

impl<'a, 'b> TrustedEntryStream<'a, 'b> {
    pub fn new(
        router: &'a Router,
        incoming_route: &'b mut IncomingRoute,
        header_format: HeaderFormat,
        eligible_hashes: BlockHashSet,
    ) -> Self {
        Self { router, incoming_route, header_format, eligible_hashes, i: 0 }
    }

    pub async fn next(&mut self) -> Result<Option<TrustedDataEntry>, ProtocolError> {
        let res = match timeout(DEFAULT_TIMEOUT, self.incoming_route.recv()).await {
            Ok(op) => {
                if let Some(msg) = op {
                    match msg.payload {
                        Some(Payload::BlockWithTrustedDataV4(payload)) => {
                            let entry: TrustedDataEntry = Versioned(self.header_format, payload).try_into()?;
                            if entry.block.is_header_only() {
                                Err(ProtocolError::OtherOwned(format!("trusted entry block {} is header only", entry.block.hash())))
                            } else if !self.eligible_hashes.remove(&entry.block.hash()) {
                                Err(ProtocolError::Other("duplicate trusted entry or missing ghostdag data"))
                            } else {
                                Ok(Some(entry))
                            }
                        }
                        Some(Payload::DoneBlocksWithTrustedData(_)) => {
                            debug!("trusted entry stream completed after {} items", self.i);
                            Ok(None)
                        }
                        _ => Err(ProtocolError::UnexpectedMessage(
                            stringify!(Payload::BlockWithTrustedDataV4 | Payload::DoneBlocksWithTrustedData),
                            msg.payload.as_ref().map(|v| v.into()),
                        )),
                    }
                } else {
                    Err(ProtocolError::ConnectionClosed)
                }
            }
            Err(_) => Err(ProtocolError::Timeout(DEFAULT_TIMEOUT)),
        };

        // Request the next batch only if the stream is still live
        if let Ok(Some(_)) = res {
            self.i += 1;
            if self.i.is_multiple_of(IBD_BATCH_SIZE) {
                info!("Downloaded {} blocks from the pruning point anticone", self.i - 1);
                self.router
                    .enqueue(make_message!(
                        Payload::RequestNextPruningPointAndItsAnticoneBlocks,
                        RequestNextPruningPointAndItsAnticoneBlocksMessage {}
                    ))
                    .await?;
            }
        }

        res
    }
}

/// A chunk of headers
pub type HeadersChunk = Vec<Arc<Header>>;

pub struct HeadersChunkStream<'a, 'b> {
    router: &'a Router,
    incoming_route: &'b mut IncomingRoute,
    header_format: HeaderFormat,
    i: usize,
}

impl<'a, 'b> HeadersChunkStream<'a, 'b> {
    pub fn new(router: &'a Router, incoming_route: &'b mut IncomingRoute, header_format: HeaderFormat) -> Self {
        Self { router, incoming_route, header_format, i: 0 }
    }

    pub async fn next(&mut self, progress_deadline: Instant) -> Result<Option<HeadersChunk>, ProtocolError> {
        let res = match receive_before(self.incoming_route.recv(), progress_deadline).await {
            Ok(op) => {
                if let Some(msg) = op {
                    match msg.payload {
                        Some(Payload::BlockHeaders(payload)) => {
                            if payload.block_headers.is_empty() {
                                // The syncer should have sent a done message if the search completed, and not an empty list
                                Err(ProtocolError::Other("Received an empty headers message"))
                            } else {
                                Ok(Some(Versioned(self.header_format, payload).try_into()?))
                            }
                        }
                        Some(Payload::DoneHeaders(_)) => {
                            debug!("headers chunk stream completed after {} chunks", self.i);
                            Ok(None)
                        }
                        _ => Err(ProtocolError::UnexpectedMessage(
                            stringify!(Payload::BlockHeaders | Payload::DoneHeaders),
                            msg.payload.as_ref().map(|v| v.into()),
                        )),
                    }
                } else {
                    Err(ProtocolError::ConnectionClosed)
                }
            }
            Err(err) => Err(err),
        };

        // Request the next batch only if the stream is still live
        if let Ok(Some(_)) = res {
            self.i += 1;
            self.router.enqueue(make_message!(Payload::RequestNextHeaders, RequestNextHeadersMessage {})).await?;
        }

        res
    }
}

/// A chunk of UTXOs
pub type UtxosetChunk = Vec<(TransactionOutpoint, UtxoEntry)>;

pub struct PruningPointUtxosetChunkStream<'a, 'b> {
    router: &'a Router,
    incoming_route: &'b mut IncomingRoute,
    i: usize, // Chunk index
    utxo_count: usize,
    expect_done: bool,
}

impl<'a, 'b> PruningPointUtxosetChunkStream<'a, 'b> {
    pub fn new(router: &'a Router, incoming_route: &'b mut IncomingRoute) -> Self {
        Self { router, incoming_route, i: 0, utxo_count: 0, expect_done: false }
    }

    pub async fn next(&mut self, progress_deadline: Instant) -> Result<Option<UtxosetChunk>, ProtocolError> {
        let res: Result<Option<UtxosetChunk>, ProtocolError> =
            match receive_before(self.incoming_route.recv(), progress_deadline).await {
                Ok(op) => {
                    if let Some(msg) = op {
                        match msg.payload {
                            Some(Payload::PruningPointUtxoSetChunk(payload)) => {
                                if self.expect_done {
                                    return Err(ProtocolError::Other("received another UTXO chunk after an empty chunk"));
                                }
                                let chunk: UtxosetChunk = payload.try_into()?;
                                // An empty final page is valid (for example, after an exact
                                // multiple of the page size). It must be followed by Done.
                                self.expect_done = chunk.is_empty();
                                Ok(Some(chunk))
                            }
                            Some(Payload::DonePruningPointUtxoSetChunks(_)) => {
                                info!("Finished receiving the UTXO set. Total UTXOs: {}", self.utxo_count);
                                Ok(None)
                            }
                            Some(Payload::UnexpectedPruningPoint(_)) => {
                                // Although this can happen also to an honest syncer (if his pruning point moves during the sync),
                                // we prefer erring and disconnecting to avoid possible exploits by a syncer repeating this failure
                                Err(ProtocolError::ConsensusError(ConsensusError::UnexpectedPruningPoint))
                            }
                            _ => Err(ProtocolError::UnexpectedMessage(
                                stringify!(
                                    Payload::PruningPointUtxoSetChunk
                                        | Payload::DonePruningPointUtxoSetChunks
                                        | Payload::UnexpectedPruningPoint
                                ),
                                msg.payload.as_ref().map(|v| v.into()),
                            )),
                        }
                    } else {
                        Err(ProtocolError::ConnectionClosed)
                    }
                }
                Err(err) => Err(err),
            };

        // Request the next batch only if the stream is still live
        if let Ok(Some(chunk)) = res {
            self.i += 1;
            self.utxo_count += chunk.len();
            if self.i.is_multiple_of(IBD_BATCH_SIZE) {
                info!("Received {} UTXO set chunks so far, totaling in {} UTXOs", self.i, self.utxo_count);
                self.router
                    .enqueue(make_message!(
                        Payload::RequestNextPruningPointUtxoSetChunk,
                        RequestNextPruningPointUtxoSetChunkMessage {}
                    ))
                    .await?;
            }
            Ok(Some(chunk))
        } else {
            res
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kaspa_p2p_lib::pb::DoneHeadersMessage;
    use tokio::sync::mpsc;

    #[tokio::test]
    async fn buffered_completion_respects_the_progress_deadline() {
        let (send, mut recv) = mpsc::channel(1);
        send.try_send(make_message!(Payload::DoneHeaders, DoneHeadersMessage {})).unwrap();

        assert!(matches!(receive_before(recv.recv(), Instant::now()).await, Err(ProtocolError::Timeout(_))));
        let received = receive_before(recv.recv(), Instant::now() + DEFAULT_TIMEOUT).await.unwrap().unwrap();
        assert!(matches!(received.payload, Some(Payload::DoneHeaders(_))));
    }
}

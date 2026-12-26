//! Only the locally selected QuHash profile arms these limits. The single
//! active IBD may admit at most one response window across the entire node.
use crate::{
    common::{DEFAULT_TIMEOUT, ProtocolError},
    pb::{KaspadMessage, kaspad_message::Payload},
};
use parking_lot::Mutex;
use prost::Message;
use std::sync::{Arc, Weak};
use tokio::sync::{mpsc, oneshot};

pub const QUEUE_WINDOW: usize = 10;
pub const ROW_WINDOW: usize = 99;
pub const ROW_LIMIT: usize = 1000;
pub const ROW_ENVELOPE_LIMIT: usize = 1 << 20;

#[derive(Debug, Default)]
pub(super) enum Inbound {
    #[default]
    Legacy,
    Idle,
    Metadata,
    Queue(usize),
    Rows(usize),
}

impl Inbound {
    // Called before the request/credit is visible to the transport.
    pub(super) fn grant(&mut self, msg: &KaspadMessage) -> Result<(), ProtocolError> {
        *self = match (&*self, &msg.payload) {
            (Self::Idle, Some(Payload::RequestPruningPointQuHash(_))) => Self::Metadata,
            (Self::Idle, Some(Payload::RequestPruningPointUtxoRange(_))) => Self::Rows(ROW_WINDOW),
            (Self::Queue(0), Some(Payload::RequestNextPruningPointQuHashChunk(_))) => Self::Queue(QUEUE_WINDOW),
            (Self::Rows(0), Some(Payload::RequestNextPruningPointUtxoSetChunk(_))) => Self::Rows(ROW_WINDOW),
            _ => return Err(ProtocolError::Other("invalid QuHash request or credit")),
        };
        Ok(())
    }

    pub(super) fn finish_queue(&mut self, final_window_chunks: usize) -> Result<(), ProtocolError> {
        if matches!(self,Self::Queue(left) if QUEUE_WINDOW - *left == final_window_chunks) {
            *self = Self::Idle;
            Ok(())
        } else {
            Err(ProtocolError::Other("unexpected data after QuHash queue"))
        }
    }

    pub(super) fn admit(&mut self, msg: &KaspadMessage) -> Result<(), ProtocolError> {
        use Payload::*;
        let Some(payload) = &msg.payload else { return Ok(()) };
        match payload {
            QuHashMetadata(_)
            | QuHashChunk(_)
            | RequestPruningPointQuHash(_)
            | RequestNextPruningPointQuHashChunk(_)
            | RequestPruningPointUtxoRange(_) => {}
            PruningPointUtxoSetChunk(_)
            | DonePruningPointUtxoSetChunks(_)
            | RequestNextPruningPointUtxoSetChunk(_)
            | UnexpectedPruningPoint(_)
            | RequestPruningPointUtxoSet(_)
                if !matches!(self, Self::Legacy) => {}
            _ => return Ok(()),
        }
        if msg.request_id != 0 || msg.response_id != 0 || matches!(self, Self::Legacy) {
            return Err(ProtocolError::Other("invalid QuHash route"));
        }
        match (&mut *self, payload) {
            (
                _,
                RequestPruningPointQuHash(_)
                | RequestNextPruningPointQuHashChunk(_)
                | RequestPruningPointUtxoRange(_)
                | RequestNextPruningPointUtxoSetChunk(_),
            ) if msg.encoded_len() <= 128 => (),
            (Self::Metadata, QuHashMetadata(m)) if m.data.len() == 120 => *self = Self::Queue(QUEUE_WINDOW),
            (Self::Queue(left), QuHashChunk(c)) if *left > 0 && (1..=1 << 20).contains(&c.data.len()) => *left -= 1,
            (Self::Rows(left), PruningPointUtxoSetChunk(c))
                if *left > 0 && c.outpoint_and_utxo_entry_pairs.len() <= ROW_LIMIT && msg.encoded_len() <= ROW_ENVELOPE_LIMIT =>
            {
                *left -= 1
            }
            (Self::Rows(1..), DonePruningPointUtxoSetChunks(_))
            | (Self::Metadata | Self::Queue(1..) | Self::Rows(1..), UnexpectedPruningPoint(_)) => *self = Self::Idle,
            _ => return Err(ProtocolError::Other("unexpected or oversized QuHash payload")),
        }
        Ok(())
    }
}

// The caller owns the byte reservation AND the only strong reference through
// dequeue. Timeout or cancellation drops the bytes even if tonic stops polling.
// Keep ordinary messages inline to avoid a new allocation per legacy message.
#[derive(Debug)]
#[allow(clippy::large_enum_variant)]
pub(super) enum Outgoing {
    Ordinary(KaspadMessage),
    Transfer(Weak<Mutex<Option<KaspadMessage>>>, oneshot::Sender<()>),
}

impl Outgoing {
    pub(super) fn dequeue(self) -> Option<KaspadMessage> {
        match self {
            Self::Ordinary(msg) => Some(msg),
            Self::Transfer(weak, ack) => {
                let msg = weak.upgrade()?.lock().take()?;
                ack.send(()).ok()?;
                Some(msg)
            }
        }
    }

    pub(super) async fn transfer(route: &mpsc::Sender<Self>, message: KaspadMessage, peer: String) -> Result<(), ProtocolError> {
        let pending = Arc::new(Mutex::new(Some(message)));
        let (ack, wait) = oneshot::channel();
        route.try_send(Self::Transfer(Arc::downgrade(&pending), ack)).map_err(|err| match err {
            mpsc::error::TrySendError::Full(_) => ProtocolError::OutgoingRouteCapacityReached(peer),
            mpsc::error::TrySendError::Closed(_) => ProtocolError::ConnectionClosed,
        })?;
        tokio::time::timeout(DEFAULT_TIMEOUT, wait)
            .await
            .map_err(|_| ProtocolError::Timeout(DEFAULT_TIMEOUT))?
            .map_err(|_| ProtocolError::ConnectionClosed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{make_message, pb::*};

    #[tokio::test]
    async fn stalled_transport_cancels_without_stale_reply() {
        let (tx, mut rx) = mpsc::channel(3);
        let chunk = || make_message!(Payload::QuHashChunk, QuHashChunkMessage { data: vec![7; 1 << 20] });
        {
            let mut stalled = Box::pin(Outgoing::transfer(&tx, chunk(), String::new()));
            assert!(futures::poll!(stalled.as_mut()).is_pending());
            tx.try_send(Outgoing::Ordinary(KaspadMessage::default())).unwrap();
        }
        assert!(rx.recv().await.unwrap().dequeue().is_none());
        assert_eq!(rx.recv().await.unwrap().dequeue(), Some(KaspadMessage::default()));
        let valid = Outgoing::transfer(&tx, chunk(), String::new());
        let (sent, received) = tokio::join!(valid, async { rx.recv().await.unwrap().dequeue() });
        sent.unwrap();
        assert_eq!(received, Some(chunk()));
    }

    #[test]
    fn reject_malformed_or_unnegotiated_data_before_route_admission() {
        let mut metadata = Inbound::Metadata;
        for size in [119, 121] {
            assert!(metadata.admit(&make_message!(Payload::QuHashMetadata, QuHashMetadataMessage { data: vec![1; size] })).is_err());
        }
        let mut meta = make_message!(Payload::QuHashMetadata, QuHashMetadataMessage { data: vec![1; 120] });
        assert!(Inbound::Legacy.admit(&meta).is_err());
        meta.response_id = 1;
        assert!(metadata.admit(&meta).is_err());
        meta.response_id = 0;
        meta.request_id = 1;
        assert!(metadata.admit(&meta).is_err());
        meta.request_id = 0;
        metadata.admit(&meta).unwrap();
        for size in [0, (1 << 20) + 1] {
            assert!(metadata.admit(&make_message!(Payload::QuHashChunk, QuHashChunkMessage { data: vec![1; size] })).is_err());
        }
        let old = make_message!(Payload::RequestPruningPointUtxoSet, RequestPruningPointUtxoSetMessage::default());
        assert!(metadata.admit(&old).is_err());
        assert!(Inbound::Legacy.admit(&old).is_ok());
        let rows = make_message!(
            Payload::PruningPointUtxoSetChunk,
            PruningPointUtxoSetChunkMessage {
                outpoint_and_utxo_entry_pairs: vec![OutpointAndUtxoEntryPair::default(); ROW_LIMIT + 1]
            }
        );
        assert!(Inbound::Rows(ROW_WINDOW).admit(&rows).is_err());
    }

    #[test]
    fn incoming_windows_admit_only_the_requested_stream() {
        let mut state = Inbound::Idle;
        let meta = make_message!(Payload::QuHashMetadata, QuHashMetadataMessage { data: vec![0; 120] });
        assert!(state.admit(&meta).is_err());
        state.grant(&make_message!(Payload::RequestPruningPointQuHash, QuHashRange::default())).unwrap();
        state.admit(&meta).unwrap();
        let chunk = make_message!(Payload::QuHashChunk, QuHashChunkMessage { data: vec![1] });
        for _ in 0..10 {
            state.admit(&chunk).unwrap();
        }
        assert!(state.admit(&chunk).is_err());
        assert!(state.finish_queue(9).is_err());
        state.finish_queue(10).unwrap();
        state.grant(&make_message!(Payload::RequestPruningPointUtxoRange, RequestPruningPointUtxoRangeMessage::default())).unwrap();
        let row = make_message!(Payload::PruningPointUtxoSetChunk, PruningPointUtxoSetChunkMessage::default());
        let done = make_message!(Payload::DonePruningPointUtxoSetChunks, DonePruningPointUtxoSetChunksMessage {});
        for _ in 0..99 {
            state.admit(&row).unwrap();
        }
        assert!(state.admit(&done).is_err());
        state
            .grant(&make_message!(Payload::RequestNextPruningPointUtxoSetChunk, RequestNextPruningPointUtxoSetChunkMessage {}))
            .unwrap();
        state.admit(&done).unwrap();
        assert!(state.admit(&row).is_err());
    }
}

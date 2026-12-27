use super::quhash::Outgoing;
use crate::{
    common::{DEFAULT_TIMEOUT, ProtocolError},
    pb::KaspadMessage,
};
use std::{net::SocketAddr, sync::Arc};
use tokio::{
    sync::{
        OwnedSemaphorePermit, Semaphore,
        mpsc::{self, error::TrySendError},
    },
    time::timeout,
};

#[derive(Debug)]
pub(super) struct OutgoingMessage {
    message: Outgoing,
    _block_slot: Option<OwnedSemaphorePermit>,
}

impl OutgoingMessage {
    pub(super) fn into_message(self) -> Option<KaspadMessage> {
        self.message.dequeue()
    }
}

#[derive(Debug)]
pub(super) struct OutgoingRoute {
    sender: mpsc::Sender<OutgoingMessage>,
    block_slot: Arc<Semaphore>,
}

impl OutgoingRoute {
    pub(super) fn channel(capacity: usize) -> (Self, mpsc::Receiver<OutgoingMessage>) {
        let (sender, receiver) = mpsc::channel(capacity);
        // Budget for one whole block (regardless of its size) across all hash-list
        // responders on this peer. Hold the slot from before lookup until Tonic
        // takes the response, or until the queued response is dropped.
        (Self { sender, block_slot: Arc::new(Semaphore::new(1)) }, receiver)
    }

    pub(super) fn send(&self, peer: SocketAddr, message: KaspadMessage) -> Result<(), ProtocolError> {
        assert!(message.payload.is_some(), "Kaspad P2P message should always have a value");
        self.sender
            .try_send(OutgoingMessage { message: Outgoing::Ordinary(message), _block_slot: None })
            .map_err(|err| capacity_error(peer, err))
    }

    pub(super) async fn send_block_response<F, Fut>(&self, peer: SocketAddr, build: F) -> Result<(), ProtocolError>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<KaspadMessage, ProtocolError>>,
    {
        let block_slot = tokio::select! {
            biased;
            _ = self.sender.closed() => return Err(ProtocolError::ConnectionClosed),
            result = timeout(DEFAULT_TIMEOUT, self.block_slot.clone().acquire_owned()) => {
                result.map_err(|_| ProtocolError::Timeout(DEFAULT_TIMEOUT))?.map_err(|_| ProtocolError::ConnectionClosed)?
            }
        };
        let queue_slot = self.sender.try_reserve().map_err(|err| capacity_error(peer, err))?;
        let message = tokio::select! {
            biased;
            _ = self.sender.closed() => return Err(ProtocolError::ConnectionClosed),
            result = build() => result?,
        };
        assert!(message.payload.is_some(), "Kaspad P2P message should always have a value");
        queue_slot.send(OutgoingMessage { message: Outgoing::Ordinary(message), _block_slot: Some(block_slot) });
        Ok(())
    }

    pub(super) async fn send_transfer(&self, peer: SocketAddr, message: KaspadMessage) -> Result<(), ProtocolError> {
        Outgoing::transfer(message, |message| {
            self.sender.try_send(OutgoingMessage { message, _block_slot: None }).map_err(|err| capacity_error(peer, err))
        })
        .await
    }

    pub(super) fn close_block_responses(&self) {
        self.block_slot.close();
    }
}

fn capacity_error<T>(peer: SocketAddr, error: TrySendError<T>) -> ProtocolError {
    match error {
        TrySendError::Closed(_) => ProtocolError::ConnectionClosed,
        TrySendError::Full(_) => ProtocolError::OutgoingRouteCapacityReached(peer.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        make_message,
        pb::{PingMessage, kaspad_message::Payload},
    };
    use std::{cell::Cell, task::Poll};

    fn ping() -> KaspadMessage {
        make_message!(Payload::Ping, PingMessage { nonce: 1 })
    }

    #[tokio::test]
    async fn block_slot_is_held_until_transport_takes_the_message() {
        let peer = "127.0.0.1:16111".parse().unwrap();
        let (route, mut receiver) = OutgoingRoute::channel(8);
        route.send_block_response(peer, || async { Ok(ping()) }).await.unwrap();

        let built = Cell::new(false);
        let mut next = std::pin::pin!(route.send_block_response(peer, || async {
            built.set(true);
            Ok(ping())
        }));
        assert!(matches!(futures::poll!(&mut next), Poll::Pending));

        assert!(!built.get());

        // Other traffic can still be queued while the block producer waits.
        route.send(peer, ping()).unwrap();
        assert!(receiver.recv().await.unwrap().into_message().unwrap().payload.is_some());
        assert!(matches!(futures::poll!(&mut next), Poll::Ready(Ok(()))));
        assert!(built.get());
    }

    #[tokio::test]
    async fn closing_the_route_releases_a_waiting_producer() {
        let peer = "127.0.0.1:16111".parse().unwrap();
        let (route, _receiver) = OutgoingRoute::channel(8);
        route.send_block_response(peer, || async { Ok(ping()) }).await.unwrap();
        let mut next = std::pin::pin!(route.send_block_response(peer, || async { panic!("built after shutdown") }));
        assert!(matches!(futures::poll!(&mut next), Poll::Pending));
        route.close_block_responses();
        assert!(matches!(next.await, Err(ProtocolError::ConnectionClosed)));
    }
}

use super::quhash::Inbound;
use crate::core::hub::HubEvent;
use crate::pb::RejectMessage;
use crate::pb::{KaspadMessage, kaspad_message::Payload as KaspadMessagePayload};
use crate::{KaspadMessagePayloadType, common::ProtocolError};
use crate::{Peer, make_message};
use kaspa_core::{debug, error, info, trace, warn};
use kaspa_hashes::HASH_SIZE;
use kaspa_utils::networking::PeerId;
use parking_lot::{Mutex, RwLock};
use seqlock::SeqLock;
use std::fmt::{Debug, Display};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Instant;
use std::{collections::HashMap, sync::Arc};
use tokio::select;
use tokio::sync::mpsc::error::TrySendError;
use tokio::sync::mpsc::{Receiver as MpscReceiver, Sender as MpscSender, channel as mpsc_channel};
use tokio::sync::oneshot::{Sender as OneshotSender, channel as oneshot_channel};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tonic::Streaming;

use super::{
    outgoing_route::OutgoingRoute,
    peer::{PeerKey, PeerProperties},
};

// Leave room for the decoded layout of mineable transactions on the default networks.
const MAX_RELAY_TRANSACTION_BYTES: usize = 4 * 1024 * 1024;
const MAX_QUEUED_RELAY_TRANSACTION_BYTES: usize = 32 * 1024 * 1024;

struct RoutedMessage {
    message: KaspadMessage,
    _transaction_bytes: Option<OwnedSemaphorePermit>,
}

pub struct IncomingRoute {
    rx: MpscReceiver<RoutedMessage>,
    id: u32,
}

// BLANK_ROUTE_ID is the value that is used in the p2p when no request or response IDs
// are needed. To support backward compatibility, this is set to the default gRPC value
// for uint32.
pub const BLANK_ROUTE_ID: u32 = 0;
static ROUTE_ID: AtomicU32 = AtomicU32::new(BLANK_ROUTE_ID + 1);

impl IncomingRoute {
    fn new(rx: MpscReceiver<RoutedMessage>) -> Self {
        let id = ROUTE_ID.fetch_add(1, Ordering::SeqCst);
        Self { rx, id }
    }

    pub fn id(&self) -> u32 {
        self.id
    }

    pub async fn recv(&mut self) -> Option<KaspadMessage> {
        self.rx.recv().await.map(|queued| queued.message)
    }
}

#[derive(Clone)]
pub struct SharedIncomingRoute(Arc<tokio::sync::Mutex<IncomingRoute>>);

impl SharedIncomingRoute {
    pub fn new(incoming_route: IncomingRoute) -> Self {
        Self(Arc::new(tokio::sync::Mutex::new(incoming_route)))
    }

    pub async fn recv(&mut self) -> Option<KaspadMessage> {
        self.0.lock().await.recv().await
    }
}

/// The policy for handling the case where route capacity is reached for a specific route type
pub enum IncomingRouteOverflowPolicy {
    /// Drop the incoming message
    Drop,

    /// Disconnect from this peer
    Disconnect,
}

impl From<KaspadMessagePayloadType> for IncomingRouteOverflowPolicy {
    fn from(msg_type: KaspadMessagePayloadType) -> Self {
        match msg_type {
            // Inv messages are unique in the sense that no harm is done if some of them are dropped
            KaspadMessagePayloadType::InvTransactions | KaspadMessagePayloadType::InvRelayBlock => IncomingRouteOverflowPolicy::Drop,
            _ => IncomingRouteOverflowPolicy::Disconnect,
        }
    }
}

#[derive(Debug, Default)]
struct RouterMutableState {
    /// Used on router init to signal the router receive loop to start listening
    start_signal: Option<OneshotSender<()>>,

    /// Used on router close to signal the router receive loop to exit
    shutdown_signal: Option<OneshotSender<()>>,

    /// Properties of the peer
    properties: Arc<PeerProperties>,

    /// Duration of the last ping to this peer
    last_ping_duration: u64,
}

impl RouterMutableState {
    fn new(start_signal: Option<OneshotSender<()>>, shutdown_signal: Option<OneshotSender<()>>) -> Self {
        Self { start_signal, shutdown_signal, ..Default::default() }
    }
}

/// A router object for managing the communication to a network peer. It is named a router because it's responsible
/// for internally routing messages to P2P flows based on registration and message types
#[derive(Debug)]
pub struct Router {
    /// Internal identity of this peer
    identity: SeqLock<PeerId>,

    /// The socket address of this peer
    net_address: SocketAddr,

    /// Indicates whether this connection is an outbound connection
    is_outbound: bool,

    // Set only for locally requested permanent outbound connections.
    is_permanent: bool,

    /// Time of creation of this object and the connection it holds
    connection_started: Instant,

    /// Routing map for mapping messages to subscribed flows
    routing_map_by_type: RwLock<HashMap<KaspadMessagePayloadType, MpscSender<RoutedMessage>>>,

    routing_map_by_id: RwLock<HashMap<u32, MpscSender<RoutedMessage>>>,

    queued_transaction_bytes: Arc<Semaphore>,

    /// The outgoing route for sending messages to this peer
    outgoing_route: OutgoingRoute,
    quhash: Mutex<Inbound>,
    closing: tokio::sync::watch::Sender<bool>,

    /// A channel sender for internal event management. Used to send information from each router to a central hub object
    hub_sender: MpscSender<HubEvent>,

    /// Used for managing router mutable state
    mutable_state: Mutex<RouterMutableState>,
}

impl Display for Router {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.net_address)
    }
}

impl From<&Router> for PeerKey {
    fn from(value: &Router) -> Self {
        Self::new(value.identity.read(), value.net_address.ip().into())
    }
}

impl From<&Router> for Peer {
    fn from(router: &Router) -> Self {
        Self::new(
            router.identity(),
            router.net_address,
            router.is_outbound,
            router.connection_started,
            router.properties(),
            router.last_ping_duration(),
        )
    }
}

fn message_summary(msg: &KaspadMessage) -> impl Debug {
    // TODO (low priority): display a concise summary of the message. Printing full messages
    // overflows the logs and is hardly useful, hence we currently only return the type
    msg.payload.as_ref().map(std::convert::Into::<KaspadMessagePayloadType>::into)
}

/// Apply the budget regardless of whether the peer selected a route by type or response ID.
fn reserve_relay_transaction_bytes(
    budget: &Arc<Semaphore>,
    payload: &KaspadMessagePayload,
) -> Result<Option<OwnedSemaphorePermit>, ProtocolError> {
    let size = match payload {
        KaspadMessagePayload::Transaction(tx) => tx.relay_memory_size(),
        KaspadMessagePayload::TransactionNotFound(response) => {
            let Some(id) = response.id.as_ref().filter(|id| id.bytes.len() == HASH_SIZE) else {
                return Err(ProtocolError::Other("invalid transaction not found ID size"));
            };
            id.bytes.capacity()
        }
        _ => return Ok(None),
    };
    if size > MAX_RELAY_TRANSACTION_BYTES {
        return Err(ProtocolError::Other("standalone relay transaction exceeds size limit"));
    }
    budget
        .clone()
        .try_acquire_many_owned(size as u32)
        .map(Some)
        .map_err(|_| ProtocolError::Other("queued relay transactions exceed byte budget"))
}

impl Router {
    pub(super) async fn new(
        net_address: SocketAddr,
        is_outbound: bool,
        is_permanent: bool,
        hub_sender: MpscSender<HubEvent>,
        mut incoming_stream: Streaming<KaspadMessage>,
        outgoing_route: OutgoingRoute,
    ) -> Arc<Self> {
        let (start_sender, start_receiver) = oneshot_channel();
        let (shutdown_sender, mut shutdown_receiver) = oneshot_channel();

        let router = Arc::new(Router {
            identity: Default::default(),
            net_address,
            is_outbound,
            is_permanent,
            connection_started: Instant::now(),
            routing_map_by_type: RwLock::new(HashMap::new()),
            routing_map_by_id: RwLock::new(HashMap::new()),
            queued_transaction_bytes: Arc::new(Semaphore::new(MAX_QUEUED_RELAY_TRANSACTION_BYTES)),
            outgoing_route,
            quhash: Mutex::default(),
            closing: tokio::sync::watch::channel(false).0,
            hub_sender,
            mutable_state: Mutex::new(RouterMutableState::new(Some(start_sender), Some(shutdown_sender))),
        });

        let router_clone = router.clone();
        // Start the router receive loop
        tokio::spawn(async move {
            // Wait for a start signal before entering the receive loop
            let _ = start_receiver.await;
            loop {
                select! {
                    biased; // We use biased polling so that the shutdown signal is always checked first

                    _ = &mut shutdown_receiver => {
                        debug!("P2P, Router receive loop - shutdown signal received, exiting router receive loop, router-id: {}", router.identity());
                        break;
                    }

                    res = incoming_stream.message() => match res {
                        Ok(Some(msg)) => {
                            trace!("P2P msg: {:?}, router-id: {}, peer: {}", message_summary(&msg), router.identity(), router);
                            match router.route_to_flow(msg) {
                                Ok(()) => {},
                                Err(e) => {
                                    match e {
                                        ProtocolError::IgnorableReject(reason) => debug!("P2P, got reject message: {} from peer: {}", reason, router),
                                        // Debug formatting escapes line breaks and control characters in the peer's reason.
                                        ProtocolError::Rejected(reason) => warn!("P2P, got reject message: {:?} from peer: {}", reason, router),
                                        e => warn!("P2P, route error: {} for peer: {}", e, router),
                                    }
                                    break;
                                },
                            }
                        }
                        Ok(None) => {
                            info!("P2P, incoming stream ended from peer {}", router);
                            break;
                        }
                        Err(status) => {
                            if let Some(err) = match_for_io_error(&status) {
                                info!("P2P, network error: {} from peer {}", err, router);
                            } else {
                                info!("P2P, network error: {} from peer {}", status, router);
                            }
                            break;
                        }
                    }
                }
            }
            router.close().await;
            debug!("P2P, Router receive loop - exited, router-id: {}, router refs: {}", router.identity(), Arc::strong_count(&router));
        });

        router_clone
    }

    /// Internal identity of this peer
    pub fn identity(&self) -> PeerId {
        self.identity.read()
    }

    pub fn set_identity(&self, identity: PeerId) {
        *self.identity.lock_write() = identity;
    }

    /// The socket address of this peer
    pub fn net_address(&self) -> SocketAddr {
        self.net_address
    }

    pub fn key(&self) -> PeerKey {
        self.into()
    }

    /// Indicates whether this connection is an outbound connection
    pub fn is_outbound(&self) -> bool {
        self.is_outbound
    }

    pub fn is_permanent(&self) -> bool {
        self.is_permanent
    }

    pub fn connection_started(&self) -> Instant {
        self.connection_started
    }

    pub fn time_connected(&self) -> u64 {
        Instant::now().duration_since(self.connection_started).as_millis() as u64
    }

    pub fn properties(&self) -> Arc<PeerProperties> {
        self.mutable_state.lock().properties.clone()
    }

    pub fn set_properties(&self, properties: Arc<PeerProperties>) {
        self.mutable_state.lock().properties = properties;
    }

    /// Sets the duration of the last ping
    pub fn set_last_ping_duration(&self, last_ping_duration: u64) {
        self.mutable_state.lock().last_ping_duration = last_ping_duration;
    }

    pub fn last_ping_duration(&self) -> u64 {
        self.mutable_state.lock().last_ping_duration
    }

    pub fn incoming_flow_baseline_channel_size() -> usize {
        256
    }

    /// Send a signal to start this router's receive loop
    pub fn start(&self) {
        // Acquire state mutex and send the start signal
        let op = self.mutable_state.lock().start_signal.take();
        if let Some(signal) = op {
            let _ = signal.send(());
        } else {
            debug!("P2P, Router start was called more than once, router-id: {}", self.identity())
        }
    }

    /// Subscribe to specific message types.
    ///
    /// This should be used by `ConnectionInitializer` instances to register application-specific flows
    pub fn subscribe(&self, msg_types: Vec<KaspadMessagePayloadType>) -> IncomingRoute {
        self.subscribe_with_capacity(msg_types, Self::incoming_flow_baseline_channel_size())
    }

    /// Subscribe to specific message types with a specific channel capacity.
    ///
    /// This should be used by `ConnectionInitializer` instances to register application-specific flows.
    pub fn subscribe_with_capacity(&self, msg_types: Vec<KaspadMessagePayloadType>, capacity: usize) -> IncomingRoute {
        let (sender, receiver) = mpsc_channel(capacity);
        let incoming_route = IncomingRoute::new(receiver);
        let mut map_by_type = self.routing_map_by_type.write();
        for msg_type in msg_types {
            match map_by_type.insert(msg_type, sender.clone()) {
                Some(_) => {
                    // Overrides an existing route -- panic
                    error!(
                        "P2P, Router::subscribe overrides an existing message type: {:?}, router-id: {}",
                        msg_type,
                        self.identity()
                    );
                    panic!("P2P, Tried to subscribe to an existing route");
                }
                None => {
                    trace!("P2P, Router::subscribe - msg_type: {:?} route is registered, router-id:{:?}", msg_type, self.identity());
                }
            }
        }
        let mut map_by_id = self.routing_map_by_id.write();
        match map_by_id.insert(incoming_route.id, sender.clone()) {
            Some(_) => {
                // Overrides an existing route -- panic
                error!(
                    "P2P, Router::subscribe overrides an existing route id: {:?}, router-id: {}",
                    incoming_route.id,
                    self.identity()
                );
                panic!("P2P, Tried to subscribe to an existing route");
            }
            None => {
                trace!(
                    "P2P, Router::subscribe - route id: {:?} route is registered, router-id:{:?}",
                    incoming_route.id,
                    self.identity()
                );
            }
        }
        incoming_route
    }

    /// Routes a message coming from the network to the corresponding registered flow
    pub fn route_to_flow(&self, msg: KaspadMessage) -> Result<(), ProtocolError> {
        let Some(payload) = msg.payload.as_ref() else {
            debug!("P2P, Route to flow got empty payload, peer: {}", self);
            return Err(ProtocolError::Other("received kaspad p2p message with empty payload"));
        };
        let msg_type: KaspadMessagePayloadType = payload.into();
        // Handle the special case of a reject message ending the connection
        if msg_type == KaspadMessagePayloadType::Reject {
            let Some(KaspadMessagePayload::Reject(reject)) = msg.payload else { unreachable!() };
            return Err(ProtocolError::from_reject_message(reject.reason));
        }

        self.quhash.lock().admit(&msg)?;
        let op = if msg.response_id != BLANK_ROUTE_ID {
            self.routing_map_by_id.read().get(&msg.response_id).cloned()
        } else {
            self.routing_map_by_type.read().get(&msg_type).cloned()
        };

        if let Some(sender) = op {
            let transaction_bytes = reserve_relay_transaction_bytes(&self.queued_transaction_bytes, payload)?;
            match sender.try_send(RoutedMessage { message: msg, _transaction_bytes: transaction_bytes }) {
                Ok(_) => Ok(()),
                Err(TrySendError::Closed(_)) => Err(ProtocolError::ConnectionClosed),
                Err(TrySendError::Full(_)) => {
                    let overflow_policy: IncomingRouteOverflowPolicy = msg_type.into();
                    match overflow_policy {
                        IncomingRouteOverflowPolicy::Drop => Ok(()),
                        IncomingRouteOverflowPolicy::Disconnect => {
                            Err(ProtocolError::IncomingRouteCapacityReached(msg_type, self.to_string()))
                        }
                    }
                }
            }
        } else {
            Err(ProtocolError::NoRouteForMessageType(msg_type))
        }
    }

    pub fn require_quhash(&self) {
        *self.quhash.lock() = Inbound::Idle;
    }

    pub async fn request_quhash(&self, msg: KaspadMessage) -> Result<(), ProtocolError> {
        self.quhash.lock().grant(&msg)?;
        self.enqueue(msg).await
    }

    pub fn finish_quhash_queue(&self, final_window_chunks: usize) -> Result<(), ProtocolError> {
        self.quhash.lock().finish_queue(final_window_chunks)
    }

    /// Wait for actual dequeue while the producer owns the export reservation.
    pub async fn send_quhash_reply(&self, msg: KaspadMessage) -> Result<(), ProtocolError> {
        let mut closing = self.closing.subscribe();
        if self.mutable_state.lock().shutdown_signal.is_none() {
            return Err(ProtocolError::ConnectionClosed);
        }
        tokio::select! {
            biased;
            _ = closing.changed() => Err(ProtocolError::ConnectionClosed),
            result = self.outgoing_route.send_transfer(self.net_address, msg) => result,
        }
    }

    /// Enqueues a locally-originated message to be sent to the network peer
    pub async fn enqueue(&self, msg: KaspadMessage) -> Result<(), ProtocolError> {
        self.outgoing_route.send(self.net_address, msg)
    }

    /// Waits for the peer's block-response slot before invoking the response builder.
    pub async fn enqueue_block_response<F, Fut>(&self, build: F) -> Result<(), ProtocolError>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<KaspadMessage, ProtocolError>>,
    {
        self.outgoing_route.send_block_response(self.net_address, build).await
    }

    /// Based on the type of the protocol error, tries sending a reject message before shutting down the connection
    pub async fn try_sending_reject_message(&self, err: &ProtocolError) {
        if err.can_send_outgoing_message() {
            // Send an explicit reject message for easier tracing of logical bugs causing protocol errors.
            // No need to handle errors since we are closing anyway
            let _ = self.enqueue(make_message!(KaspadMessagePayload::Reject, RejectMessage { reason: err.to_reject_message() })).await;
        }
    }

    /// Closes the router, signals exit, and cleans up all resources so that underlying connections will be aborted correctly.
    /// Returns true if this is the first call to close.
    pub async fn close(self: &Arc<Router>) -> bool {
        if !self.close_without_notification() {
            return false;
        }

        // Send a close notification to the central Hub
        self.hub_sender.send(HubEvent::PeerClosing(self.clone())).await.expect("hub receiver should never drop before senders");

        true
    }

    /// Shut down a router locally. The hub uses this for routers that are not in its peer map,
    /// since it cannot wait for space in the event queue that it drains.
    pub(super) fn close_without_notification(&self) -> bool {
        // Acquire state mutex and send the shutdown signal
        // NOTE: Using a block to drop the lock asap
        {
            let mut state = self.mutable_state.lock();

            // Make sure start signal was fired, just in case `self.start()` was never called
            if let Some(signal) = state.start_signal.take() {
                let _ = signal.send(());
            }

            if let Some(signal) = state.shutdown_signal.take() {
                let _ = signal.send(());
            } else {
                // This means the router was already closed
                trace!("P2P, Router close was called more than once, router-id: {}", self.identity());
                return false;
            }
        }

        let _ = self.closing.send(true);
        self.outgoing_route.close_block_responses();

        // Drop all flow senders
        self.routing_map_by_type.write().clear();
        self.routing_map_by_id.write().clear();

        true
    }
}

fn match_for_io_error(err_status: &tonic::Status) -> Option<&std::io::Error> {
    let mut err: &(dyn std::error::Error + 'static) = err_status;

    loop {
        if let Some(io_err) = err.downcast_ref::<std::io::Error>() {
            return Some(io_err);
        }

        // h2::Error do not expose std::io::Error with `source()`
        // https://github.com/hyperium/h2/pull/462
        if let Some(h2_err) = err.downcast_ref::<h2::Error>()
            && let Some(io_err) = h2_err.get_io()
        {
            return Some(io_err);
        }

        err = err.source()?;
    }
}

#[cfg(test)]
impl Router {
    pub(crate) fn for_admission_test(
        net_address: SocketAddr,
        is_outbound: bool,
        is_permanent: bool,
    ) -> (Arc<Self>, tokio::sync::oneshot::Receiver<()>) {
        let (shutdown_signal, shutdown_receiver) = tokio::sync::oneshot::channel();
        let router = Arc::new(Self {
            identity: Default::default(),
            net_address,
            is_outbound,
            is_permanent,
            connection_started: Instant::now(),
            routing_map_by_type: Default::default(),
            routing_map_by_id: Default::default(),
            queued_transaction_bytes: Arc::new(Semaphore::new(MAX_QUEUED_RELAY_TRANSACTION_BYTES)),
            outgoing_route: OutgoingRoute::channel(1).0,
            quhash: Mutex::default(),
            closing: tokio::sync::watch::channel(false).0,
            hub_sender: mpsc_channel(1).0,
            mutable_state: Mutex::new(RouterMutableState::new(None, Some(shutdown_signal))),
        });
        (router, shutdown_receiver)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pb::{TransactionInput, TransactionMessage, TransactionNotFoundMessage};

    #[test]
    fn standalone_relay_size_limit_counts_payload_and_input_storage() {
        let budget = Arc::new(Semaphore::new(MAX_QUEUED_RELAY_TRANSACTION_BYTES));
        let mut tx = TransactionMessage { inputs: vec![TransactionInput::default(); 8], ..Default::default() };
        tx.payload = vec![0; MAX_RELAY_TRANSACTION_BYTES - tx.relay_memory_size()];
        assert!(reserve_relay_transaction_bytes(&budget, &KaspadMessagePayload::Transaction(tx.clone())).is_ok());

        tx.inputs[0].signature_script = vec![0];
        assert!(matches!(
            reserve_relay_transaction_bytes(&budget, &KaspadMessagePayload::Transaction(tx)),
            Err(ProtocolError::Other("standalone relay transaction exceeds size limit"))
        ));

        let not_found = TransactionNotFoundMessage { id: Some(crate::pb::TransactionId { bytes: vec![0; HASH_SIZE + 1] }) };
        assert!(reserve_relay_transaction_bytes(&budget, &KaspadMessagePayload::TransactionNotFound(not_found)).is_err());
    }

    #[tokio::test]
    async fn queued_relay_bodies_release_budget_on_receive_and_drop() {
        let (router, _shutdown) = Router::for_admission_test("127.0.0.1:0".parse().unwrap(), false, false);
        let mut route = router.subscribe(vec![KaspadMessagePayloadType::Transaction]);
        let mut tx = TransactionMessage::default();
        tx.payload = vec![0; MAX_RELAY_TRANSACTION_BYTES - tx.relay_memory_size()];
        let message = KaspadMessage { payload: Some(KaspadMessagePayload::Transaction(tx)), ..Default::default() };

        for _ in 0..MAX_QUEUED_RELAY_TRANSACTION_BYTES / MAX_RELAY_TRANSACTION_BYTES {
            router.route_to_flow(message.clone()).unwrap();
        }
        // The byte budget also applies when the peer selects a route by response ID.
        let response = KaspadMessage { response_id: route.id(), ..message };
        assert!(matches!(
            router.route_to_flow(response.clone()),
            Err(ProtocolError::Other("queued relay transactions exceed byte budget"))
        ));
        assert!(route.recv().await.is_some());
        router.route_to_flow(response).unwrap();
        drop(route);
        assert_eq!(router.queued_transaction_bytes.available_permits(), MAX_QUEUED_RELAY_TRANSACTION_BYTES);
    }
}

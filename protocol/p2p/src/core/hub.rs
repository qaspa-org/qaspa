use crate::{ConnectionInitializer, Peer, Router, common::ProtocolError, pb::KaspadMessage};
use kaspa_core::{debug, info, warn};
use parking_lot::RwLock;
use std::{
    collections::{HashMap, hash_map::Entry::Occupied},
    sync::Arc,
};
use tokio::sync::mpsc::Receiver as MpscReceiver;

use super::peer::PeerKey;
use rand::prelude::IteratorRandom;

#[derive(Debug)]
pub(crate) enum HubEvent {
    NewPeer(Arc<Router>),
    PeerClosing(Arc<Router>),
}

/// Hub of active peers (represented as Router objects). Note that all public methods of this type are exposed through the Adaptor
#[derive(Debug, Clone)]
pub struct Hub {
    /// Map of currently active peers
    ///
    /// Note: the map key holds the node id and IP to prevent node impersonating.
    pub(crate) peers: Arc<RwLock<HashMap<PeerKey, Arc<Router>>>>,
}

impl Hub {
    pub fn new() -> Self {
        Self { peers: Arc::new(RwLock::new(HashMap::new())) }
    }

    /// Starts a loop for receiving central hub events from all peer routers. This mechanism is used for
    /// managing a collection of active peers and for supporting a broadcast operation.
    pub(crate) fn start_event_loop(self, mut hub_receiver: MpscReceiver<HubEvent>, initializer: Arc<dyn ConnectionInitializer>) {
        tokio::spawn(async move {
            while let Some(new_event) = hub_receiver.recv().await {
                match new_event {
                    HubEvent::NewPeer(new_router) => {
                        // Outbound handshakes complete before their NewPeer event is queued.
                        let initialized = if new_router.is_outbound() {
                            Ok(())
                        } else {
                            initializer.initialize_connection(new_router.clone()).await
                        };
                        let result = initialized.and_then(|()| self.register_new_router(new_router.clone(), initializer.as_ref()));
                        match result {
                            Ok(()) => {
                                // The node guide tells operators to look for these exact lines.
                                if new_router.is_outbound() {
                                    info!("P2P Connected to outgoing peer {} (outbound: {})", new_router, self.peers_query(true));
                                } else {
                                    info!("P2P Connected to incoming peer {} (inbound: {})", new_router, self.peers_query(false));
                                }
                            }
                            Err(err) => {
                                new_router.try_sending_reject_message(&err).await;
                                // The rejected router was never inserted into the peer map.
                                new_router.close_without_notification();
                                match err {
                                    ProtocolError::LoopbackConnection(_)
                                    | ProtocolError::PeerAlreadyExists(_)
                                    | ProtocolError::VersionMismatch(_, ..=6) => {
                                        debug!("P2P, handshake failed for peer {}: {}", new_router, err);
                                    }
                                    _ => warn!("P2P, handshake failed for peer {}: {}", new_router, err),
                                }
                            }
                        }
                    }
                    HubEvent::PeerClosing(router) => {
                        if let Occupied(entry) = self.peers.write().entry(router.key()) {
                            // We search for the router by identity, but make sure to delete it only if it's actually the same object.
                            // This is extremely important in cases of duplicate connection rejection etc.
                            if Arc::ptr_eq(entry.get(), &router) {
                                entry.remove_entry();
                                debug!("P2P, Hub event loop, removing peer, router-id: {}", router.identity());
                            }
                        }
                    }
                }
            }
            debug!("P2P, Hub event loop exiting");
        });
    }

    fn register_new_router(&self, new_router: Arc<Router>, initializer: &dyn ConnectionInitializer) -> Result<(), ProtocolError> {
        initializer.finalize_connection(&new_router, &mut || self.insert_new_router(new_router.clone()))
    }

    fn insert_new_router(&self, new_router: Arc<Router>) {
        let prev = self.peers.write().insert(new_router.key(), new_router);
        if let Some(previous_router) = prev {
            // This is not supposed to ever happen but can on rare race-conditions
            previous_router.close_without_notification();
            warn!("P2P, Hub event loop, removing peer with duplicate key: {}", previous_router.key());
        }
    }

    /// Selects a random subset of peers, trying to select at least half for outbound when possible
    fn select_some_peers(&self, num_peers: usize) -> impl Iterator<Item = Arc<Router>> {
        let peers = self.peers.read();
        let total_outbound = peers.values().filter(|peer| peer.is_outbound()).count();
        let total_inbound = peers.len() - total_outbound;

        let mut outbound_count = num_peers.div_ceil(2).min(total_outbound);

        // If there won't be enough inbound peers to meet the num_peers after we've selected only half for outbound,
        // try to require more outbound peers for the difference
        if total_inbound + outbound_count < num_peers {
            outbound_count = (num_peers - total_inbound).min(total_outbound);
        }

        let inbound_count = (num_peers - outbound_count).min(total_inbound);

        let thread_rng = &mut rand::thread_rng();

        peers
            .values()
            .filter(|peer| peer.is_outbound())
            .cloned()
            .choose_multiple(thread_rng, outbound_count) // Randomly select about half from outbound
            .into_iter() // Then select the rest from inbound
            .chain(peers.values().filter(|peer| !peer.is_outbound()).cloned().choose_multiple(thread_rng, inbound_count))
    }

    /// Send a message to a specific peer
    pub async fn send(&self, peer_key: PeerKey, msg: KaspadMessage) -> Result<bool, ProtocolError> {
        let op = self.peers.read().get(&peer_key).cloned();
        if let Some(router) = op {
            router.enqueue(msg).await?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// Broadcast a message to all peers (except an optional filtered peer)
    pub async fn broadcast(&self, msg: KaspadMessage, filter_peer: Option<PeerKey>) {
        let peers = self
            .peers
            .read()
            .values()
            .filter(|&r| filter_peer.is_none_or(|filter_peer| r.key() != filter_peer))
            .cloned()
            .collect::<Vec<_>>();
        for router in peers {
            let _ = router.enqueue(msg.clone()).await;
        }
    }

    /// Broadcast a message to only some number of peers
    pub async fn broadcast_to_some_peers(&self, msg: KaspadMessage, num_peers: usize) {
        assert!(num_peers > 0);

        let peers = self.select_some_peers(num_peers);

        for router in peers {
            let _ = router.enqueue(msg.clone()).await;
        }
    }

    /// Broadcast a vector of messages to all peers (except an optional filtered peer)
    pub async fn broadcast_many(&self, msgs: Vec<KaspadMessage>, filter_peer: Option<PeerKey>) {
        if msgs.is_empty() {
            return;
        }
        let peers = self
            .peers
            .read()
            .values()
            .filter(|&r| filter_peer.is_none_or(|filter_peer| r.key() != filter_peer))
            .cloned()
            .collect::<Vec<_>>();
        for router in peers {
            for msg in msgs.iter().cloned() {
                let _ = router.enqueue(msg).await;
            }
        }
    }

    /// Terminate a specific peer
    pub async fn terminate(&self, peer_key: PeerKey) {
        let op = self.peers.read().get(&peer_key).cloned();
        if let Some(router) = op {
            // This will eventually lead to peer removal through the Hub event loop
            router.close().await;
        }
    }

    /// Terminate all peers
    pub async fn terminate_all_peers(&self) {
        let peers = self.peers.write().drain().map(|(_, r)| r).collect::<Vec<_>>();
        for router in peers {
            router.close().await;
        }
    }

    /// Returns a list of all currently active peers
    pub fn active_peers(&self) -> Vec<Peer> {
        self.peers.read().values().map(|r| r.as_ref().into()).collect()
    }

    /// Returns the number of currently active peers
    pub fn active_peers_len(&self) -> usize {
        self.peers.read().len()
    }

    /// Returns the number of outbound/inbound active peers (depending on the `outbound` argument)
    pub fn peers_query(&self, outbound: bool) -> usize {
        self.peers.read().values().filter(|r| r.is_outbound() == outbound).count()
    }

    /// Returns whether there are currently active peers
    pub fn has_peers(&self) -> bool {
        !self.peers.read().is_empty()
    }

    /// Returns whether a peer matching `peer_key` is registered
    pub fn has_peer(&self, peer_key: PeerKey) -> bool {
        self.peers.read().contains_key(&peer_key)
    }
}

impl Default for Hub {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use parking_lot::Mutex;
    use std::{sync::mpsc, time::Duration};
    use tokio::sync::{mpsc::channel, oneshot};

    struct PausedAdmission {
        banned: Arc<Mutex<bool>>,
        entered: Mutex<Option<oneshot::Sender<()>>>,
        resume: Mutex<mpsc::Receiver<()>>,
        registered: Mutex<Option<oneshot::Sender<()>>>,
    }

    #[tonic::async_trait]
    impl ConnectionInitializer for PausedAdmission {
        async fn initialize_connection(&self, _router: Arc<Router>) -> Result<(), ProtocolError> {
            Ok(())
        }

        fn finalize_connection(&self, router: &Router, register: &mut dyn FnMut()) -> Result<(), ProtocolError> {
            self.entered.lock().take().unwrap().send(()).unwrap();
            self.resume.lock().recv_timeout(Duration::from_secs(5)).unwrap();
            let banned = self.banned.lock();
            if *banned && !router.is_permanent() {
                return Err(ProtocolError::Other("Peer IP is banned"));
            }
            register();
            self.registered.lock().take().unwrap().send(()).unwrap();
            Ok(())
        }
    }

    async fn admission_after_ban(is_outbound: bool, is_permanent: bool) {
        let hub = Hub::new();
        let banned = Arc::new(Mutex::new(false));
        let (entered_tx, entered_rx) = oneshot::channel();
        let (resume_tx, resume_rx) = mpsc::sync_channel(1);
        let (registered_tx, registered_rx) = oneshot::channel();
        let initializer = Arc::new(PausedAdmission {
            banned: banned.clone(),
            entered: Mutex::new(Some(entered_tx)),
            resume: Mutex::new(resume_rx),
            registered: Mutex::new(Some(registered_tx)),
        });
        let (sender, receiver) = channel(1);
        hub.clone().start_event_loop(receiver, initializer);
        let (router, closed) = Router::for_admission_test("192.0.2.1:16111".parse().unwrap(), is_outbound, is_permanent);
        sender.send(HubEvent::NewPeer(router.clone())).await.unwrap();
        tokio::time::timeout(Duration::from_secs(5), entered_rx).await.unwrap().unwrap();
        assert!(!hub.has_peer(router.key()));

        // Model ban publication and its active-peer snapshot while admission is paused.
        *banned.lock() = true;
        assert!(hub.active_peers().is_empty());
        resume_tx.send(()).unwrap();
        if is_permanent {
            tokio::time::timeout(Duration::from_secs(5), registered_rx).await.unwrap().unwrap();
            assert!(hub.has_peer(router.key()));
        } else {
            tokio::time::timeout(Duration::from_secs(5), closed).await.unwrap().unwrap();
            assert!(hub.active_peers().is_empty());
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn ban_before_hub_insertion_rejects_inbound_and_outbound_peers() {
        admission_after_ban(false, false).await;
        admission_after_ban(true, false).await;
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn permanent_outbound_admission_preserves_ban_exception() {
        admission_after_ban(true, true).await;
    }
}

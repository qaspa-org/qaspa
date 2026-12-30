use std::{
    cmp::min,
    collections::{HashMap, HashSet},
    net::{IpAddr, SocketAddr, ToSocketAddrs},
    sync::Arc,
    time::Duration,
};

use duration_string::DurationString;
use futures_util::future::{join_all, try_join_all};
use itertools::Itertools;
use kaspa_addressmanager::{AddressManager, NetAddress};
use kaspa_core::{debug, info, warn};
use kaspa_p2p_lib::{ConnectionError, Peer, common::ProtocolError};
use kaspa_utils::triggers::SingleTrigger;
use parking_lot::Mutex as ParkingLotMutex;
use rand::{seq::SliceRandom, thread_rng};
use tokio::{
    select,
    sync::{
        Mutex as TokioMutex,
        mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
    },
    time::{Instant, MissedTickBehavior, interval, sleep_until},
};

/// The longest time between two attempts to connect to a permanent peer.
const MAX_PERMANENT_RETRY_INTERVAL: Duration = Duration::from_secs(60);

/// Time from a failed attempt to the next one: 30 seconds, then a minute. The operator chose this peer, and a node with
/// few peers stands still until it is back.
fn permanent_retry_interval(attempts: u32) -> Duration {
    min(Duration::from_secs(30) * 2u32.pow(min(attempts, 4)), MAX_PERMANENT_RETRY_INTERVAL)
}

pub struct ConnectionManager {
    p2p_adaptor: Arc<kaspa_p2p_lib::Adaptor>,
    outbound_target: usize,
    inbound_limit: usize,
    dns_seeders: &'static [&'static str],
    default_port: u16,
    address_manager: Arc<ParkingLotMutex<AddressManager>>,
    connection_requests: TokioMutex<HashMap<SocketAddr, ConnectionRequest>>,
    force_next_iteration: UnboundedSender<()>,
    shutdown_signal: SingleTrigger,
}

#[derive(Clone, Debug)]
struct ConnectionRequest {
    next_attempt: Instant,
    is_permanent: bool,
    attempts: u32,
}

impl ConnectionRequest {
    fn new(is_permanent: bool) -> Self {
        Self { next_attempt: Instant::now(), is_permanent, attempts: 0 }
    }
}

impl ConnectionManager {
    pub fn new(
        p2p_adaptor: Arc<kaspa_p2p_lib::Adaptor>,
        outbound_target: usize,
        inbound_limit: usize,
        dns_seeders: &'static [&'static str],
        default_port: u16,
        address_manager: Arc<ParkingLotMutex<AddressManager>>,
    ) -> Arc<Self> {
        let (tx, rx) = unbounded_channel::<()>();
        let manager = Arc::new(Self {
            p2p_adaptor,
            outbound_target,
            inbound_limit,
            address_manager,
            connection_requests: Default::default(),
            force_next_iteration: tx,
            shutdown_signal: SingleTrigger::new(),
            dns_seeders,
            default_port,
        });
        manager.clone().start_event_loop(rx);
        // Fire-and-forget wakeup: if the event loop is already gone the wakeup is moot, so ignore
        // a send error rather than panicking (the receiver is dropped on shutdown).
        let _ = manager.force_next_iteration.send(());
        manager
    }

    fn start_event_loop(self: Arc<Self>, mut rx: UnboundedReceiver<()>) {
        let mut ticker = interval(Duration::from_secs(30));
        ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
        tokio::spawn(async move {
            let mut next_retry = None;
            loop {
                if self.shutdown_signal.trigger.is_triggered() {
                    break;
                }
                select! {
                    _ = rx.recv() => {},
                    _ = ticker.tick() => {},
                    _ = sleep_until(next_retry.unwrap_or_else(Instant::now)), if next_retry.is_some() => {},
                    _ = self.shutdown_signal.listener.clone() => break,
                }
                next_retry = self.clone().handle_event().await;
            }
            debug!("Connection manager event loop exiting");
        });
    }

    /// Returns the time of the next attempt to connect to a permanent peer, if one is not connected.
    async fn handle_event(self: Arc<Self>) -> Option<Instant> {
        debug!("Starting connection loop iteration");
        let peers = self.p2p_adaptor.active_peers();
        let peer_by_address: HashMap<SocketAddr, Peer> = peers.into_iter().map(|peer| (peer.net_address(), peer)).collect();

        let next_retry = self.handle_connection_requests(&peer_by_address).await;
        self.handle_outbound_connections(&peer_by_address).await;
        self.handle_inbound_connections(&peer_by_address).await;
        next_retry
    }

    pub async fn add_connection_request(&self, address: SocketAddr, is_permanent: bool) {
        // If the request already exists, it resets the attempts count and overrides the `is_permanent` setting.
        self.connection_requests.lock().await.insert(address, ConnectionRequest::new(is_permanent));
        // Force the next iteration of the connection loop. This is a fire-and-forget wakeup, so if
        // the event loop receiver was already dropped (e.g. during shutdown) the send is a no-op
        // rather than a panic. add_connection_request is reachable from the AddPeer RPC handler,
        // which can race with shutdown.
        let _ = self.force_next_iteration.send(());
    }

    pub async fn stop(&self) {
        self.shutdown_signal.trigger.trigger()
    }

    async fn handle_connection_requests(self: &Arc<Self>, peer_by_address: &HashMap<SocketAddr, Peer>) -> Option<Instant> {
        let mut requests = self.connection_requests.lock().await;
        let mut next_retry = None;
        let mut new_requests = HashMap::with_capacity(requests.len());
        for (address, request) in requests.iter() {
            let address = *address;
            let request = request.clone();
            let is_connected = peer_by_address.contains_key(&address);
            if is_connected && !request.is_permanent {
                // The peer is connected and the request is not permanent - no need to keep the request
                continue;
            }

            let now = Instant::now();
            if !is_connected && request.next_attempt <= now {
                if !request.is_permanent && self.address_manager.lock().is_banned(address.ip().into()) {
                    debug!("Skipping connection request for banned peer {}", address);
                    continue;
                }
                debug!("Connecting to peer request {}", address);
                // Pass permanence into admission: the request lock is held until the dial completes.
                let result = if request.is_permanent {
                    self.p2p_adaptor.connect_permanent_peer(address).await
                } else {
                    self.p2p_adaptor.connect_peer(address.to_string()).await
                };
                match result {
                    Err(err) => {
                        debug!("Failed connecting to peer request: {}, {}", address, err);
                        if request.is_permanent {
                            let retry_duration = permanent_retry_interval(request.attempts);
                            let next_attempt = now + retry_duration;
                            next_retry = next_retry.into_iter().chain([next_attempt]).min();
                            debug!("Will retry peer request {} in {}", address, DurationString::from(retry_duration));
                            new_requests.insert(
                                address,
                                ConnectionRequest { next_attempt, attempts: request.attempts + 1, is_permanent: true },
                            );
                        }
                    }
                    Ok(_) if request.is_permanent => {
                        // Permanent requests are kept forever
                        new_requests.insert(address, ConnectionRequest::new(true));
                    }
                    Ok(_) => {}
                }
            } else {
                if !is_connected {
                    next_retry = next_retry.into_iter().chain([request.next_attempt]).min();
                }
                new_requests.insert(address, request);
            }
        }

        *requests = new_requests;
        next_retry
    }

    async fn handle_outbound_connections(self: &Arc<Self>, peer_by_address: &HashMap<SocketAddr, Peer>) {
        let active_outbound: HashSet<kaspa_addressmanager::NetAddress> =
            peer_by_address.values().filter(|peer| peer.is_outbound()).map(|peer| peer.net_address().into()).collect();
        if active_outbound.len() >= self.outbound_target {
            return;
        }

        let mut missing_connections = self.outbound_target - active_outbound.len();
        let mut addr_iter = self.address_manager.lock().iterate_prioritized_random_addresses(active_outbound);
        let mut progressing = true;
        let mut connecting = true;
        while connecting && missing_connections > 0 {
            if self.shutdown_signal.trigger.is_triggered() {
                return;
            }
            let mut addrs_to_connect = Vec::with_capacity(missing_connections);
            let mut jobs = Vec::with_capacity(missing_connections);
            while jobs.len() < missing_connections {
                let Some(net_addr) = addr_iter.next() else {
                    connecting = false;
                    break;
                };
                // The address snapshot may predate a ban.
                if self.address_manager.lock().is_banned(net_addr.ip) {
                    continue;
                }
                let socket_addr = SocketAddr::new(net_addr.ip.into(), net_addr.port).to_string();
                debug!("Connecting to {}", &socket_addr);
                addrs_to_connect.push(net_addr);
                jobs.push(self.p2p_adaptor.connect_peer(socket_addr.clone()));
            }

            if progressing && !jobs.is_empty() {
                // Log only if progress was made
                info!(
                    "Connection manager: has {}/{} outgoing P2P connections, trying to obtain {} additional connection(s)...",
                    self.outbound_target - missing_connections,
                    self.outbound_target,
                    jobs.len(),
                );
                progressing = false;
            } else {
                debug!(
                    "Connection manager: outgoing: {}/{} , connecting: {}, iterator: {}",
                    self.outbound_target - missing_connections,
                    self.outbound_target,
                    jobs.len(),
                    addr_iter.len(),
                );
            }
            for (res, net_addr) in (join_all(jobs).await).into_iter().zip(addrs_to_connect) {
                match res {
                    Ok(_) => {
                        self.address_manager.lock().mark_connection_success(net_addr);
                        missing_connections -= 1;
                        progressing = true;
                    }
                    Err(ConnectionError::ProtocolError(ProtocolError::PeerAlreadyExists(_))) => {
                        // We avoid marking the existing connection as connection failure
                        debug!("Failed connecting to {:?}, peer already exists", net_addr);
                    }
                    Err(err) => {
                        debug!("Failed connecting to {:?}, err: {}", net_addr, err);
                        self.address_manager.lock().mark_connection_failure(net_addr);
                    }
                }
            }
        }

        if missing_connections > 0 && !self.dns_seeders.is_empty() {
            if missing_connections > self.outbound_target / 2 {
                // If we are missing more than half of our target, query all in parallel.
                // This will always be the case on new node start-up and is the most resilient strategy in such a case.
                self.dns_seed_many(self.dns_seeders.len()).await;
            } else {
                // Try to obtain at least twice the number of missing connections
                self.dns_seed_with_address_target(2 * missing_connections).await;
            }
        }
    }

    async fn handle_inbound_connections(self: &Arc<Self>, peer_by_address: &HashMap<SocketAddr, Peer>) {
        let active_inbound = peer_by_address.values().filter(|peer| !peer.is_outbound()).collect_vec();
        let active_inbound_len = active_inbound.len();
        if self.inbound_limit >= active_inbound_len {
            return;
        }

        let mut futures = Vec::with_capacity(active_inbound_len - self.inbound_limit);
        for peer in active_inbound.choose_multiple(&mut thread_rng(), active_inbound_len - self.inbound_limit) {
            debug!("Disconnecting from {} because we're above the inbound limit", peer.net_address());
            futures.push(self.p2p_adaptor.terminate(peer.key()));
        }
        join_all(futures).await;
    }

    /// Queries DNS seeders in random order, one after the other, until obtaining `min_addresses_to_fetch` addresses
    async fn dns_seed_with_address_target(self: &Arc<Self>, min_addresses_to_fetch: usize) {
        let cmgr = self.clone();
        tokio::task::spawn_blocking(move || cmgr.dns_seed_with_address_target_blocking(min_addresses_to_fetch)).await.unwrap();
    }

    fn dns_seed_with_address_target_blocking(self: &Arc<Self>, mut min_addresses_to_fetch: usize) {
        let shuffled_dns_seeders = self.dns_seeders.choose_multiple(&mut thread_rng(), self.dns_seeders.len());
        for &seeder in shuffled_dns_seeders {
            // Query seeders sequentially until reaching the desired number of addresses
            let addrs_len = self.dns_seed_single(seeder);
            if addrs_len >= min_addresses_to_fetch {
                break;
            } else {
                min_addresses_to_fetch -= addrs_len;
            }
        }
    }

    /// Queries `num_seeders_to_query` random DNS seeders in parallel
    async fn dns_seed_many(self: &Arc<Self>, num_seeders_to_query: usize) -> usize {
        info!("Querying {} DNS seeders", num_seeders_to_query);
        let shuffled_dns_seeders = self.dns_seeders.choose_multiple(&mut thread_rng(), num_seeders_to_query);
        let jobs = shuffled_dns_seeders.map(|seeder| {
            let cmgr = self.clone();
            tokio::task::spawn_blocking(move || cmgr.dns_seed_single(seeder))
        });
        try_join_all(jobs).await.unwrap().into_iter().sum()
    }

    /// Query a single DNS seeder and add the obtained addresses to the address manager.
    ///
    /// DNS lookup is a blocking i/o operation so this function is assumed to be called
    /// from a blocking execution context.
    fn dns_seed_single(self: &Arc<Self>, seeder: &str) -> usize {
        info!("Querying DNS seeder {}", seeder);
        // Since the DNS lookup protocol doesn't come with a port, we must assume that the default port is used.
        let addrs = match (seeder, self.default_port).to_socket_addrs() {
            Ok(addrs) => addrs,
            Err(e) => {
                warn!("Error connecting to DNS seeder {}: {}", seeder, e);
                return 0;
            }
        };

        let addrs_len = addrs.len();
        info!("Retrieved {} addresses from DNS seeder {}", addrs_len, seeder);
        let mut amgr_lock = self.address_manager.lock();
        for addr in addrs {
            amgr_lock.add_address(NetAddress::new(addr.ip().into(), addr.port()));
        }

        addrs_len
    }

    /// Bans the given IP and disconnects from all the peers with that IP.
    ///
    /// _GO-KASPAD: BanByIP_
    pub async fn ban(&self, ip: IpAddr) {
        if self.ip_has_permanent_connection(ip).await {
            return;
        }
        self.address_manager.lock().ban(ip.into());
        for peer in self.p2p_adaptor.active_peers() {
            if peer.net_address().ip().to_canonical() == ip.to_canonical() {
                self.p2p_adaptor.terminate(peer.key()).await;
            }
        }
    }

    /// Returns whether the given address is banned.
    pub async fn is_banned(&self, address: &SocketAddr) -> bool {
        !self.is_permanent(address).await && self.address_manager.lock().is_banned(address.ip().into())
    }

    /// Returns whether the given address is a permanent request.
    pub async fn is_permanent(&self, address: &SocketAddr) -> bool {
        self.connection_requests.lock().await.get(address).is_some_and(|request| request.is_permanent)
    }

    /// Returns whether the given IP has some permanent request.
    pub async fn ip_has_permanent_connection(&self, ip: IpAddr) -> bool {
        self.connection_requests
            .lock()
            .await
            .iter()
            .any(|(address, request)| request.is_permanent && address.ip().to_canonical() == ip.to_canonical())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kaspa_consensus_core::config::{Config, params::SIMNET_PARAMS};
    use kaspa_core::task::tick::TickService;
    use kaspa_database::{create_temp_db, prelude::ConnBuilder};
    use kaspa_p2p_lib::{Adaptor, ConnectionInitializer, Hub, Router};

    struct NoConnections;

    #[async_trait::async_trait]
    impl ConnectionInitializer for NoConnections {
        async fn initialize_connection(&self, _router: Arc<Router>) -> Result<(), ProtocolError> {
            panic!("shutdown fixture must not open a peer connection")
        }
    }

    #[tokio::test(flavor = "current_thread")]
    async fn only_permanent_request_has_ban_exception() {
        let (_db_lifetime, db) = create_temp_db!(ConnBuilder::default().with_files_limit(10));
        let mut config = Config::new(SIMNET_PARAMS);
        config.disable_upnp = true;
        let (address_manager, _) = AddressManager::new(Arc::new(config), db, Arc::new(TickService::default()));
        let adaptor = Adaptor::client_only(Hub::new(), Arc::new(NoConnections), Default::default());
        let manager = ConnectionManager::new(adaptor, 0, 0, &[], 0, address_manager);
        manager.stop().await;
        tokio::time::timeout(Duration::from_secs(5), manager.force_next_iteration.closed()).await.unwrap();

        let address = SocketAddr::from(([192, 0, 2, 1], 16111));
        let another_port = SocketAddr::new(address.ip(), 16112);
        manager.ban(address.ip()).await;
        manager.add_connection_request(address, false).await;
        assert!(manager.is_banned(&address).await);

        manager.add_connection_request(address, true).await;
        assert!(!manager.is_banned(&address).await);
        assert!(manager.is_banned(&another_port).await);

        manager.add_connection_request(address, false).await;
        assert!(manager.is_banned(&address).await);
    }

    #[tokio::test(flavor = "current_thread", start_paused = true)]
    async fn permanent_peer_is_dialed_at_least_every_minute() {
        let (_db_lifetime, db) = create_temp_db!(ConnBuilder::default().with_files_limit(10));
        let mut config = Config::new(SIMNET_PARAMS);
        config.disable_upnp = true;
        let (address_manager, _) = AddressManager::new(Arc::new(config), db, Arc::new(TickService::default()));
        let adaptor = Adaptor::client_only(Hub::new(), Arc::new(NoConnections), Default::default());
        let manager = ConnectionManager::new(adaptor, 0, 0, &[], 0, address_manager);

        // Between two regular wakeups of the loop, which come every 30 seconds
        tokio::time::sleep(Duration::from_secs(5)).await;
        // A free port of this host: every attempt fails
        let address = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        manager.add_connection_request(address, true).await;

        let mut failed_at = vec![];
        while failed_at.len() < 6 {
            tokio::time::sleep(Duration::from_millis(100)).await;
            // One more wakeup, as when another peer is added: it must neither delay the next attempt nor add one
            if failed_at.len() == 3 {
                let _ = manager.force_next_iteration.send(());
            }
            let attempts = manager.connection_requests.lock().await[&address].attempts as usize;
            if attempts > failed_at.len() {
                failed_at.push(Instant::now());
            }
        }
        let pauses = failed_at.windows(2).map(|pair| (pair[1] - pair[0]).as_secs_f32().round()).collect_vec();
        // An attempt itself takes up to a second, the limit for a connection
        for (pause, expected) in pauses.iter().zip([30.0, 60.0, 60.0, 60.0, 60.0]) {
            assert!((expected - 1.0..=expected + 1.0).contains(pause), "{pauses:?}");
        }

        manager.stop().await;
        manager.force_next_iteration.closed().await;
    }

    #[tokio::test(flavor = "current_thread")]
    async fn add_peer_request_after_connection_loop_shutdown() {
        let (_db_lifetime, db) = create_temp_db!(ConnBuilder::default().with_files_limit(10));
        let mut config = Config::new(SIMNET_PARAMS);
        config.disable_upnp = true;
        let (address_manager, extender) = AddressManager::new(Arc::new(config), db, Arc::new(TickService::default()));
        assert!(extender.is_none());
        let adaptor = Adaptor::client_only(Hub::new(), Arc::new(NoConnections), Default::default());
        let manager = ConnectionManager::new(adaptor, 0, 0, &[], 0, address_manager);

        let address = SocketAddr::from(([127, 0, 0, 1], 1));
        // Start an AddPeer request before shutdown and hold it at the existing
        // request mutex, without opening a network connection.
        // The current-thread runtime and non-yielding lock acquisition ensure
        // the loop cannot already be waiting on this mutex when we stop it.
        let requests = manager.connection_requests.try_lock().unwrap();
        let pending = manager.add_connection_request(address, true);
        tokio::pin!(pending);
        std::future::poll_fn(|cx| {
            assert!(std::future::Future::poll(pending.as_mut(), cx).is_pending());
            std::task::Poll::Ready(())
        })
        .await;

        manager.stop().await;
        // Observe actual receiver closure rather than assuming a sleep was long enough.
        tokio::time::timeout(Duration::from_secs(5), manager.force_next_iteration.closed()).await.unwrap();
        drop(requests);
        pending.await;
        assert!(manager.is_permanent(&address).await);

        // A request initiated after shutdown must also remain a harmless wakeup.
        let after_shutdown = SocketAddr::from(([127, 0, 0, 1], 2));
        manager.add_connection_request(after_shutdown, true).await;
        assert!(manager.is_permanent(&after_shutdown).await);
    }
}

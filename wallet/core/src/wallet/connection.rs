//!
//! The wallet's connection to its node: `connect_node` stays connected until `disconnect_node`.
//!
//! After a lost connection the WebSocket client tries only once more by itself (`ConnectStrategy::Fallback`). Its other
//! strategy, `Retry`, never ends when a new `connect` comes during its pause: the client would then have two
//! connections. So the attempts are made here, one at a time, and a newer request of the user ends them.
//!

use crate::imports::*;
use crate::wallet::Wallet;
use kaspa_rpc_core::api::rpc::RpcApi;
use kaspa_wrpc_client::KaspaRpcClient;
use kaspa_wrpc_client::prelude::{ConnectOptions, ConnectStrategy};
use std::sync::Weak;
use workflow_core::task::{sleep, spawn};
use workflow_core::time::{Duration, Instant};

/// The client's own attempt after a loss ends within its connect timeout of 5 seconds. Ours must not overlap it.
const FIRST_PAUSE: Duration = Duration::from_secs(6);
const MIN_PAUSE: Duration = Duration::from_secs(2);
const MAX_PAUSE: Duration = Duration::from_secs(30);
const TICK: Duration = Duration::from_millis(250);

/// A server that is gone without closing the connection shows only by its silence, and a wallet at rest asks nothing.
const PING_EVERY: Duration = Duration::from_secs(if cfg!(test) { 10 } else { 15 });
/// Long, because the answer waits behind a large list of coins on a slow line.
const PING_TIMEOUT: Duration = Duration::from_secs(if cfg!(test) { 3 } else { 30 });

/// A node that was just started needs a moment until it takes connections
const START_ATTEMPTS: usize = 5;
const START_PAUSE: Duration = Duration::from_secs(1);

/// What the user asked for last. Everything older ends as soon as it sees a newer request.
#[derive(Default)]
pub(super) struct NodeConnection {
    /// The number of the last request, times two, plus one while that request wants a connection
    state: AtomicU64,
    /// One request or attempt at a time. The number is of the newest request that has closed the connection it found.
    guard: AsyncMutex<u64>,
}

impl NodeConnection {
    /// A new request, to connect or to stay away. Returns its number and whether the one before wanted a connection.
    fn begin(&self, connect: bool) -> (u64, bool) {
        let next = |state: u64| (state / 2 + 1) * 2 + connect as u64;
        let before = self.state.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |state| Some(next(state))).unwrap();
        (next(before) / 2, before % 2 == 1)
    }

    fn is_last(&self, request: u64) -> bool {
        self.state.load(Ordering::SeqCst) / 2 == request
    }

    /// The request ends without a connection, unless a newer one has taken over.
    fn give_up(&self, request: u64) {
        let _ = self.state.compare_exchange(request * 2 + 1, request * 2, Ordering::SeqCst, Ordering::SeqCst);
    }
}

fn options(url: &str) -> ConnectOptions {
    ConnectOptions { block_async_connect: true, strategy: ConnectStrategy::Fallback, url: Some(url.to_string()), ..Default::default() }
}

impl Wallet {
    /// Connects to `url`. An error of this first attempt is returned and nothing goes on in the background. Once
    /// connected, a lost connection is made again, with pauses of up to 30 seconds, until `disconnect_node`, the next
    /// `connect_node` or another network.
    pub async fn connect_node(&self, url: String) -> Result<()> {
        let (request, _) = self.inner.node_connection.begin(true);
        self.first_attempt(&url, request).await.inspect_err(|_| self.inner.node_connection.give_up(request))?;
        spawn(keep(Arc::downgrade(&self.inner), url, request));
        Ok(())
    }

    /// `connect_node` for a node that is just starting: a few attempts in the background. They are one request, so
    /// whatever the user asks for meanwhile ends them.
    pub fn connect_starting_node(&self, url: String) {
        let (request, _) = self.inner.node_connection.begin(true);
        let inner = Arc::downgrade(&self.inner);
        spawn(async move {
            for _ in 0..START_ATTEMPTS {
                sleep(START_PAUSE).await;
                let Some(wallet) = inner.upgrade().map(|inner| Wallet { inner }) else { return };
                if !wallet.inner.node_connection.is_last(request) {
                    return;
                }
                if wallet.first_attempt(&url, request).await.is_ok() {
                    drop(wallet);
                    return keep(inner, url, request).await;
                }
            }
            if let Some(inner) = inner.upgrade() {
                inner.node_connection.give_up(request);
            }
        });
    }

    async fn first_attempt(&self, url: &str, request: u64) -> Result<()> {
        let client = self.try_wrpc_client().ok_or(Error::NotWrpcClient)?;
        let connection = &self.inner.node_connection;
        let mut closed = connection.guard.lock().await;
        if connection.is_last(request) {
            // `connect` begins with a disconnect
            *closed = request;
            client.connect(Some(options(url))).await.map_err(|err| Error::custom(err.to_string()))?;
        }
        // whoever replaced this request waits for the guard, and disconnects or connects anew
        if !connection.is_last(request) {
            return Err(Error::custom("replaced by a newer request to connect or disconnect"));
        }
        Ok(())
    }

    /// Disconnects, and ends the attempts to connect again.
    pub async fn disconnect_node(&self) -> Result<()> {
        let (request, _) = self.inner.node_connection.begin(false);
        self.close_connection_before(request).await
    }

    /// The address of the node belongs to the network that was selected: after a change nothing may connect to it any
    /// more, and an attempt that is under way must not leave a connection behind.
    pub(super) fn forget_node(&self) {
        let (request, wanted) = self.inner.node_connection.begin(false);
        if wanted {
            let wallet = self.clone();
            spawn(async move {
                if let Err(err) = wallet.close_connection_before(request).await {
                    log_error!("Unable to disconnect from the node of the previous network: {err}");
                }
            });
        }
    }

    /// Closes the connection that `request` found. However late it comes: when a newer request has closed that one, the
    /// present connection is none of its business.
    async fn close_connection_before(&self, request: u64) -> Result<()> {
        let client = self.try_wrpc_client().ok_or(Error::NotWrpcClient)?;
        let mut closed = self.inner.node_connection.guard.lock().await;
        if *closed < request {
            *closed = request;
            client.disconnect().await?;
        }
        Ok(())
    }

    /// Whether the wallet makes a lost connection again without anyone asking.
    pub(super) fn keeps_connection(&self) -> bool {
        self.inner.node_connection.state.load(Ordering::SeqCst) % 2 == 1
    }
}

/// Whether the node answers at all, be it with an error.
async fn answers(client: &KaspaRpcClient) -> bool {
    select! {
        _ = client.ping().fuse() => true,
        _ = sleep(PING_TIMEOUT).fuse() => false,
    }
}

async fn keep(inner: Weak<super::Inner>, url: String, request: u64) {
    let mut lost: Option<Instant> = None;
    let mut pinged = Instant::now();
    let (mut wait, mut pause) = (FIRST_PAUSE, MIN_PAUSE);
    loop {
        sleep(TICK).await;
        let Some(inner) = inner.upgrade() else { return };
        let wallet = Wallet { inner };
        let connection = &wallet.inner.node_connection;
        if !connection.is_last(request) {
            return;
        }
        let Some(client) = wallet.try_wrpc_client() else { return };
        if client.rpc_client().is_connected() {
            lost = None;
            // not for a node that takes the connection and then fails the handshake
            if wallet.is_connected() {
                (wait, pause) = (FIRST_PAUSE, MIN_PAUSE);
            }
            if pinged.elapsed() < PING_EVERY {
                continue;
            }
            pinged = Instant::now();
            // a connection that was lost and made again meanwhile gave its answer away: only a silent one is dead
            if answers(&client).await || !client.rpc_client().is_connected() {
                continue;
            }
        } else if lost.get_or_insert_with(Instant::now).elapsed() < wait {
            continue;
        }
        let _guard = connection.guard.lock().await;
        if !connection.is_last(request) {
            return;
        }
        if client.connect(Some(options(&url))).await.is_err() {
            (wait, pause) = (pause, (pause * 2).min(MAX_PAUSE));
        } else {
            wait = FIRST_PAUSE.max(pause);
        }
        lost = None;
        pinged = Instant::now();
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::api::{ConnectRequest, WalletApi};
    use crate::rpc::{DynRpcApi, Rpc};
    use kaspa_wrpc_client::WrpcEncoding;
    use std::net::TcpListener;
    use std::sync::atomic::AtomicUsize;

    /// A server that completes the WebSocket handshake only while `up`, and otherwise closes what it accepts. Each
    /// connection stays open until `drop_all`.
    struct Server {
        url: String,
        up: Arc<AtomicBool>,
        accepted: Arc<AtomicUsize>,
        open: Arc<Mutex<Vec<std::net::TcpStream>>>,
    }

    fn server() -> Server {
        use base64::Engine;
        use sha1::Digest;
        use std::io::{Read, Write};
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let this = Server {
            url: format!("ws://{}", listener.local_addr().unwrap()),
            up: Arc::new(AtomicBool::new(true)),
            accepted: Default::default(),
            open: Default::default(),
        };
        let (up, accepted, open) = (this.up.clone(), this.accepted.clone(), this.open.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                accepted.fetch_add(1, Ordering::SeqCst);
                if !up.load(Ordering::SeqCst) {
                    continue;
                }
                let (mut request, mut byte) = (vec![], [0u8; 1]);
                while !request.ends_with(b"\r\n\r\n") && matches!(stream.read(&mut byte), Ok(1)) {
                    request.push(byte[0]);
                }
                let request = String::from_utf8_lossy(&request).to_string();
                let Some(key) = request.lines().find(|l| l.to_ascii_lowercase().starts_with("sec-websocket-key:")) else { continue };
                let digest = sha1::Sha1::digest(format!("{}258EAFA5-E914-47DA-95CA-C5AB0DC85B11", key[18..].trim()).as_bytes());
                let accept = base64::engine::general_purpose::STANDARD.encode(digest);
                let head = "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade";
                stream.write_all(format!("{head}\r\nSec-WebSocket-Accept: {accept}\r\n\r\n").as_bytes()).unwrap();
                open.lock().unwrap().push(stream);
            }
        });
        this
    }

    impl Server {
        fn accepted(&self) -> usize {
            self.accepted.load(Ordering::SeqCst)
        }

        fn go_down(&self) {
            self.up.store(false, Ordering::SeqCst);
            for stream in self.open.lock().unwrap().drain(..) {
                let _ = stream.shutdown(std::net::Shutdown::Both);
            }
        }
    }

    fn wallet() -> (Wallet, Arc<KaspaRpcClient>) {
        let client = Arc::new(KaspaRpcClient::new_with_args(WrpcEncoding::SerdeJson, None, None, None, None).unwrap());
        let rpc = Rpc::new(client.clone() as Arc<DynRpcApi>, client.ctl().clone());
        (Wallet::try_with_rpc(Some(rpc), Wallet::resident_store().unwrap(), None).unwrap(), client)
    }

    async fn connected_within(client: &KaspaRpcClient, seconds: u64) -> bool {
        for _ in 0..seconds * 20 {
            if client.rpc_client().is_connected() {
                return true;
            }
            sleep(Duration::from_millis(50)).await;
        }
        false
    }

    /// The node is away for longer than the client's own single attempt: the wallet still comes back.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_lost_connection_is_made_again_after_failed_attempts() {
        let node = server();
        let (wallet, client) = wallet();
        wallet.connect_node(node.url.clone()).await.unwrap();
        assert!(wallet.keeps_connection());
        node.go_down();
        sleep(Duration::from_secs(7)).await;
        assert!(!client.rpc_client().is_connected());
        assert_eq!(node.accepted(), 3, "the first connection, the client's own attempt and one of ours");
        node.up.store(true, Ordering::SeqCst);
        assert!(connected_within(&client, 5).await);
        sleep(Duration::from_secs(1)).await;
        assert_eq!(node.open.lock().unwrap().len(), 1, "one connection");
        wallet.disconnect_node().await.unwrap();
    }

    /// The server is gone without a word: the connection looks open and nothing is ever answered.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_silent_connection_is_replaced() {
        let node = server();
        let (wallet, client) = wallet();
        wallet.connect_node(node.url.clone()).await.unwrap();
        sleep(PING_EVERY).await;
        assert_eq!(node.accepted(), 1);
        sleep(PING_TIMEOUT + Duration::from_secs(2)).await;
        assert_eq!(node.accepted(), 2);
        assert!(client.rpc_client().is_connected());
        wallet.disconnect_node().await.unwrap();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn nothing_connects_again_after_a_disconnect() {
        let node = server();
        let (wallet, client) = wallet();
        wallet.connect_node(node.url.clone()).await.unwrap();
        node.go_down();
        sleep(Duration::from_secs(1)).await;
        wallet.disconnect_node().await.unwrap();
        assert!(!wallet.keeps_connection());
        node.up.store(true, Ordering::SeqCst);
        let before = node.accepted();
        assert!(!connected_within(&client, 9).await);
        assert_eq!(node.accepted(), before);
    }

    /// During the attempts the user connects to another node: the old one gets no connection any more.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn another_node_replaces_the_one_that_is_away() {
        let (away, other) = (server(), server());
        let (wallet, client) = wallet();
        wallet.connect_node(away.url.clone()).await.unwrap();
        away.go_down();
        sleep(Duration::from_secs(1)).await;
        wallet.connect_node(other.url.clone()).await.unwrap();
        away.up.store(true, Ordering::SeqCst);
        let before = away.accepted();
        sleep(Duration::from_secs(9)).await;
        assert!(client.rpc_client().is_connected());
        assert_eq!((away.accepted(), other.accepted()), (before, 1));
        wallet.disconnect_node().await.unwrap();
    }

    /// The network is changed while the node is away, in the middle of the attempts: the old address gets nothing more.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn another_network_ends_the_attempts() {
        let node = server();
        let (wallet, client) = wallet();
        wallet.set_network_id(&NetworkId::with_suffix(NetworkType::Testnet, 2)).unwrap();
        wallet.connect_node(node.url.clone()).await.unwrap();
        node.go_down();
        sleep(Duration::from_secs(1)).await;
        wallet.set_network_id(&NetworkId::with_suffix(NetworkType::Testnet, 2)).unwrap();
        assert!(wallet.keeps_connection(), "the same network changes nothing");
        wallet.set_network_id(&NetworkId::with_suffix(NetworkType::Testnet, 3)).unwrap();
        assert!(!wallet.keeps_connection());
        node.up.store(true, Ordering::SeqCst);
        let before = node.accepted();
        assert!(!connected_within(&client, 9).await);
        assert_eq!(node.accepted(), before);
    }

    /// The connection is made and the node has not answered yet, so the wallet does not count as connected and lets
    /// the network change: the connection to the node of the old network must go.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn another_network_closes_a_connection_that_is_not_ready() {
        let node = server();
        let (wallet, client) = wallet();
        wallet.set_network_id(&NetworkId::with_suffix(NetworkType::Testnet, 2)).unwrap();
        wallet.connect_node(node.url.clone()).await.unwrap();
        assert!(client.rpc_client().is_connected() && !wallet.is_connected());
        wallet.set_network_id(&NetworkId::with_suffix(NetworkType::Testnet, 3)).unwrap();
        sleep(Duration::from_secs(1)).await;
        assert!(!client.rpc_client().is_connected());
        assert!(!connected_within(&client, 8).await);
        assert_eq!(node.accepted(), 1);
    }

    /// Two changes at once: on one thread the task of the first one cannot run before the second one is made. The old
    /// connection must go all the same, and a `connect` right after the changes must not suffer from it.
    #[tokio::test]
    async fn two_quick_changes_of_the_network_close_the_old_connection() {
        for connect_after in [false, true] {
            let (old, new) = (server(), server());
            let (wallet, client) = wallet();
            wallet.set_network_id(&NetworkId::with_suffix(NetworkType::Testnet, 2)).unwrap();
            wallet.connect_node(old.url.clone()).await.unwrap();
            assert!(client.rpc_client().is_connected());
            wallet.set_network_id(&NetworkId::with_suffix(NetworkType::Testnet, 3)).unwrap();
            wallet.set_network_id(&NetworkId::with_suffix(NetworkType::Testnet, 4)).unwrap();
            if connect_after {
                wallet.connect_node(new.url.clone()).await.unwrap();
            }
            sleep(Duration::from_secs(1)).await;
            assert_eq!(client.rpc_client().is_connected(), connect_after);
            sleep(Duration::from_secs(7)).await;
            assert_eq!(client.rpc_client().is_connected(), connect_after);
            assert_eq!((old.accepted(), new.accepted()), (1, connect_after as usize));
            wallet.disconnect_node().await.unwrap();
        }
    }

    /// `connect_call` of the wallet API connects the client itself. A task left over from a change of the network just
    /// before must not close that connection.
    #[tokio::test]
    async fn a_connection_of_the_api_survives_the_changes_of_the_network_before_it() {
        for changes in [1, 2] {
            let (old, new) = (server(), server());
            let (wallet, client) = wallet();
            let wallet = wallet.to_arc();
            let network = |suffix| NetworkId::with_suffix(NetworkType::Testnet, suffix);
            wallet.set_network_id(&network(2)).unwrap();
            wallet.connect_node(old.url.clone()).await.unwrap();
            let changed = wallet.inner.node_connection.state.load(Ordering::SeqCst) / 2 + 1;
            for suffix in 3..3 + changes {
                wallet.set_network_id(&network(suffix)).unwrap();
            }
            let request = ConnectRequest {
                url: Some(new.url.clone()),
                network_id: network(5),
                retry_on_error: false,
                block_async_connect: true,
                require_sync: false,
            };
            // connected, and then it waits for the node's answer to the handshake, which this server never gives
            select! {
                result = wallet.clone().connect_call(request).fuse() => panic!("{result:?}"),
                _ = sleep(Duration::from_secs(3)).fuse() => {}
            }
            assert!(client.rpc_client().is_connected(), "after {changes} changes");
            // the same when the task of the first change gets its turn only now
            wallet.close_connection_before(changed).await.unwrap();
            assert!(client.rpc_client().is_connected(), "after a late task, {changes} changes");
            assert_eq!((old.accepted(), new.accepted()), (1, 1));
            wallet.disconnect_node().await.unwrap();
            assert!(!client.rpc_client().is_connected());
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_starting_node_is_connected_and_kept() {
        let node = server();
        node.go_down();
        let (wallet, client) = wallet();
        wallet.connect_starting_node(node.url.clone());
        sleep(Duration::from_millis(1500)).await;
        assert_eq!(node.accepted(), 1);
        node.up.store(true, Ordering::SeqCst);
        assert!(connected_within(&client, 3).await);
        node.go_down();
        sleep(Duration::from_secs(1)).await;
        node.up.store(true, Ordering::SeqCst);
        assert!(connected_within(&client, 9).await);
        wallet.disconnect_node().await.unwrap();
    }

    /// `disconnect` or another node while the attempts for a starting node go on: none of them comes after that.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_newer_request_ends_the_attempts_for_a_starting_node() {
        for connect_elsewhere in [false, true] {
            let (starting, other) = (server(), server());
            starting.go_down();
            let (wallet, client) = wallet();
            wallet.connect_starting_node(starting.url.clone());
            sleep(Duration::from_millis(1500)).await;
            if connect_elsewhere {
                wallet.connect_node(other.url.clone()).await.unwrap();
            } else {
                wallet.disconnect_node().await.unwrap();
            }
            starting.up.store(true, Ordering::SeqCst);
            let before = starting.accepted();
            sleep(Duration::from_secs(6)).await;
            assert_eq!(starting.accepted(), before);
            assert_eq!(client.rpc_client().is_connected(), connect_elsewhere);
            wallet.disconnect_node().await.unwrap();
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_starting_node_that_never_answers_is_given_up() {
        let node = server();
        node.go_down();
        let (wallet, _) = wallet();
        wallet.connect_starting_node(node.url.clone());
        assert!(wallet.keeps_connection());
        sleep(Duration::from_secs(8)).await;
        assert!(!wallet.keeps_connection());
        assert_eq!(node.accepted(), START_ATTEMPTS);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_first_attempt_that_fails_is_reported_and_not_repeated() {
        let node = server();
        node.go_down();
        let (wallet, _) = wallet();
        assert!(wallet.connect_node(node.url.clone()).await.is_err());
        assert!(!wallet.keeps_connection());
        sleep(Duration::from_secs(8)).await;
        assert_eq!(node.accepted(), 1);
    }
}

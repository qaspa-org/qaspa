//!
//! The wallet's connection to its node: `connect_node` stays connected until `disconnect_node`.
//!
//! After a lost connection the WebSocket client tries only once more by itself (`ConnectStrategy::Fallback`). Its other
//! strategy, `Retry`, never ends when a new `connect` comes during its pause: the client would then have two
//! connections. So the attempts are made here, one at a time, and a newer request ends them.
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

#[derive(Default)]
pub(super) struct NodeConnection {
    /// Counts the requests to connect and to disconnect: an older one ends when it is no longer the last
    request: AtomicU64,
    /// Whether the last request was to be connected
    kept: AtomicBool,
    /// One request or attempt at a time
    guard: AsyncMutex<()>,
}

impl NodeConnection {
    fn begin(&self) -> u64 {
        self.kept.store(false, Ordering::SeqCst);
        self.request.fetch_add(1, Ordering::SeqCst) + 1
    }

    fn is_last(&self, request: u64) -> bool {
        self.request.load(Ordering::SeqCst) == request
    }
}

fn options(url: &str) -> ConnectOptions {
    ConnectOptions { block_async_connect: true, strategy: ConnectStrategy::Fallback, url: Some(url.to_string()), ..Default::default() }
}

impl Wallet {
    /// Connects to `url`. An error of this first attempt is returned and nothing goes on in the background. Once
    /// connected, a lost connection is made again, with pauses of up to 30 seconds, until `disconnect_node` or the next
    /// `connect_node`.
    pub async fn connect_node(&self, url: String) -> Result<()> {
        let client = self.try_wrpc_client().ok_or(Error::NotWrpcClient)?;
        let connection = &self.inner.node_connection;
        let request = connection.begin();
        let _guard = connection.guard.lock().await;
        if !connection.is_last(request) {
            return Err(Error::custom("replaced by a newer request to connect or disconnect"));
        }
        client.connect(Some(options(&url))).await.map_err(|err| Error::custom(err.to_string()))?;
        if connection.is_last(request) {
            connection.kept.store(true, Ordering::SeqCst);
            spawn(keep(Arc::downgrade(&self.inner), url, request));
        }
        Ok(())
    }

    /// Disconnects, and ends the attempts to connect again.
    pub async fn disconnect_node(&self) -> Result<()> {
        let client = self.try_wrpc_client().ok_or(Error::NotWrpcClient)?;
        let connection = &self.inner.node_connection;
        connection.begin();
        let _guard = connection.guard.lock().await;
        client.disconnect().await?;
        Ok(())
    }

    /// Whether a lost connection is made again without anyone asking.
    pub(super) fn keeps_connection(&self) -> bool {
        self.inner.node_connection.kept.load(Ordering::SeqCst)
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

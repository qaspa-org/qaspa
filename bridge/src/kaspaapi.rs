use crate::app_config::ExpectedPqIdentity;
use crate::log_colors::LogColors;
use crate::share_handler::KaspaApiTrait;
use anyhow::{Context, Result};
use kaspa_addresses::Address;
use kaspa_consensus_core::block::Block;
use kaspa_grpc_client::GrpcClient;
use kaspa_notify::{listener::ListenerId, scope::NewBlockTemplateScope};
use kaspa_rpc_core::notify::mode::NotificationMode;
use kaspa_rpc_core::{
    GetBlockDagInfoRequest, GetBlockTemplateRequest, GetConnectedPeerInfoRequest, GetCurrentBlockColorRequest, GetInfoRequest,
    GetServerInfoRequest, GetServerInfoResponse, Notification, RpcHash, RpcRawBlock, SubmitBlockRequest, SubmitBlockResponse,
    api::rpc::RpcApi,
};
use once_cell::sync::Lazy;
use parking_lot::{Mutex, RwLock};
use std::collections::{HashMap, VecDeque};
use std::future::Future;
use std::str::FromStr;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use tokio::sync::watch;
use tokio::time::sleep;
use tracing::{debug, error, info, warn};

const STRATUM_COINBASE_TAG_BYTES: &[u8] = b"RK-Stratum";
const MAX_COINBASE_TAG_SUFFIX_LEN: usize = 64;

fn sanitize_coinbase_tag_suffix(suffix: &str) -> Option<String> {
    let suffix = suffix.trim().trim_start_matches('/');
    if suffix.is_empty() {
        return None;
    }

    let mut out = String::with_capacity(suffix.len().min(MAX_COINBASE_TAG_SUFFIX_LEN));
    for ch in suffix.chars() {
        if out.len() >= MAX_COINBASE_TAG_SUFFIX_LEN {
            break;
        }
        if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-') {
            out.push(ch);
        } else if ch.is_ascii_whitespace() {
            out.push('_');
        }
    }

    let out = out.trim_matches('_').to_string();
    if out.is_empty() { None } else { Some(out) }
}

fn build_coinbase_tag_bytes(suffix: Option<&str>) -> Vec<u8> {
    let mut tag = STRATUM_COINBASE_TAG_BYTES.to_vec();
    if let Some(suffix) = suffix.and_then(sanitize_coinbase_tag_suffix) {
        tag.push(b'/');
        tag.extend_from_slice(suffix.as_bytes());
    }
    tag
}

struct BlockSubmitGuard {
    ttl: Duration,
    max_entries: usize,
    entries: HashMap<String, Instant>,
    order: VecDeque<String>,
}

impl BlockSubmitGuard {
    fn new(ttl: Duration, max_entries: usize) -> Self {
        Self { ttl, max_entries, entries: HashMap::new(), order: VecDeque::new() }
    }

    fn prune(&mut self, now: Instant) {
        while let Some(front) = self.order.front() {
            let remove = match self.entries.get(front) {
                Some(ts) => now.duration_since(*ts) > self.ttl,
                None => true,
            };
            if remove {
                if let Some(key) = self.order.pop_front() {
                    self.entries.remove(&key);
                }
            } else {
                break;
            }
        }

        while self.entries.len() > self.max_entries {
            if let Some(key) = self.order.pop_front() {
                self.entries.remove(&key);
            } else {
                break;
            }
        }
    }

    fn try_mark(&mut self, hash: &str, now: Instant) -> bool {
        self.prune(now);
        if self.entries.contains_key(hash) {
            return false;
        }
        self.entries.insert(hash.to_string(), now);
        self.order.push_back(hash.to_string());
        true
    }

    fn remove(&mut self, hash: &str, now: Instant) {
        self.prune(now);
        self.entries.remove(hash);
        // A confirmed rejection permits re-submission. Remove the old FIFO
        // slot too: otherwise a later insertion of this hash can be evicted
        // ahead of older unrelated entries by a stale queue position.
        self.order.retain(|entry| entry != hash);
    }
}

static BLOCK_SUBMIT_GUARD: Lazy<Mutex<BlockSubmitGuard>> =
    Lazy::new(|| Mutex::new(BlockSubmitGuard::new(Duration::from_secs(600), 50_000)));

#[derive(Clone, Debug, Default)]
pub struct NodeStatusSnapshot {
    pub last_updated: Option<std::time::Instant>,
    pub is_connected: bool,
    pub is_synced: Option<bool>,
    pub network_id: Option<String>,
    pub server_version: Option<String>,
    pub virtual_daa_score: Option<u64>,
    pub block_count: Option<u64>,
    pub header_count: Option<u64>,
    pub difficulty: Option<f64>,
    pub tip_hash: Option<String>,
    pub peers: Option<usize>,
    pub mempool_size: Option<u64>,
}

pub static NODE_STATUS: Lazy<Mutex<NodeStatusSnapshot>> = Lazy::new(|| Mutex::new(NodeStatusSnapshot::default()));

/// Kaspa API client wrapper using RPC client
/// Both use gRPC under the hood, but through an RPC client wrapper abstraction
pub struct KaspaApi {
    client: RwLock<Arc<GrpcClient>>,
    reconnect: tokio::sync::Mutex<()>,
    address: String,
    expected_identity: Option<ExpectedPqIdentity>,
    shutdown_rx: watch::Receiver<bool>,
    notification_tx: mpsc::UnboundedSender<Notification>,
    notification_rx: Arc<Mutex<Option<mpsc::UnboundedReceiver<Notification>>>>,
    coinbase_tag: Vec<u8>,
}

const NODE_OPERATION_TIMEOUT: Duration = Duration::from_secs(10);

async fn node_operation<T, E>(
    shutdown_rx: &watch::Receiver<bool>,
    operation: impl Future<Output = std::result::Result<T, E>>,
) -> Result<T>
where
    E: Into<anyhow::Error>,
{
    let mut shutdown_rx = shutdown_rx.clone();
    tokio::select! {
        biased;
        _ = shutdown_rx.wait_for(|v| *v) => Err(anyhow::anyhow!("shutdown requested")),
        result = tokio::time::timeout(NODE_OPERATION_TIMEOUT, operation) => {
            result.context("node operation timed out")?.map_err(Into::into)
        }
    }
}

fn verify_node_identity(info: &GetServerInfoResponse, expected: Option<ExpectedPqIdentity>) -> Result<()> {
    match expected {
        Some(expected) => info.verify_pq_identity(expected.chain_id, expected.genesis_hash).context("PQ node identity mismatch"),
        None if info.pq_chain_id.is_some() || info.pq_payment_version.is_some() => {
            Err(anyhow::anyhow!("PQ node identity requires configured expected_pq_identity (chain_id and genesis_hash)"))
        }
        None => Ok(()),
    }
}

async fn disconnect_client(client: &GrpcClient) {
    // Wake the direct-mode forwarder even when the transport has already stopped.
    client.notification_channel_receiver().close();
    if let Err(error) = tokio::time::timeout(NODE_OPERATION_TIMEOUT, client.disconnect()).await {
        warn!("node client disconnect timed out: {error}");
    }
}

async fn connect_client(address: &str, shutdown_rx: &watch::Receiver<bool>) -> Result<Arc<GrpcClient>> {
    // A request validated on this connection must never be replayed on a replacement.
    let client = node_operation(
        shutdown_rx,
        GrpcClient::connect_with_args(
            NotificationMode::Direct,
            address.to_owned(),
            None,
            false,
            None,
            false,
            Some(10_000),
            Default::default(),
        ),
    )
    .await?;
    Ok(Arc::new(client))
}

// A caller may cancel setup while it owns a live but unpublished connection.
// Ensure that connection's background tasks are stopped as well.
struct PendingClient(Option<Arc<GrpcClient>>);

impl Drop for PendingClient {
    fn drop(&mut self) {
        if let Some(client) = self.0.take() {
            tokio::spawn(async move {
                disconnect_client(&client).await;
            });
        }
    }
}

async fn prepare_client(
    client: &Arc<GrpcClient>,
    expected: Option<ExpectedPqIdentity>,
    shutdown_rx: &watch::Receiver<bool>,
) -> Result<()> {
    let mut pending = PendingClient(Some(client.clone()));
    let result = async {
        let info = node_operation(shutdown_rx, client.get_server_info()).await?;
        verify_node_identity(&info, expected)?;
        // Retain transient subscription retry, bounded by the same setup deadline.
        node_operation(shutdown_rx, async {
            loop {
                match client.start_notify(ListenerId::default(), NewBlockTemplateScope {}.into()).await {
                    Ok(()) => return Ok::<_, kaspa_rpc_core::RpcError>(()),
                    Err(error) if !client.is_connected() => return Err(error),
                    Err(error) => warn!("node template subscription not ready: {error}"),
                }
                sleep(Duration::from_millis(250)).await;
            }
        })
        .await?;
        Ok(())
    }
    .await;
    if result.is_err() {
        disconnect_client(client).await;
    }
    pending.0 = None;
    result
}

impl KaspaApi {
    /// Legacy configuration shares the same verified connection path, without PQ trust.
    pub async fn new(address: String, coinbase_tag_suffix: Option<String>, shutdown_rx: watch::Receiver<bool>) -> Result<Arc<Self>> {
        Self::new_with_identity(address, coinbase_tag_suffix, None, shutdown_rx).await
    }

    pub async fn new_with_identity(
        address: String,
        coinbase_tag_suffix: Option<String>,
        expected_identity: Option<ExpectedPqIdentity>,
        mut shutdown_rx: watch::Receiver<bool>,
    ) -> Result<Arc<Self>> {
        let address = if address.starts_with("grpc://") { address } else { format!("grpc://{address}") };
        info!("Connecting to node at {address}");
        let mut backoff_ms = 250;
        let client = loop {
            match connect_client(&address, &shutdown_rx).await {
                Ok(client) => break client,
                Err(error) => {
                    warn!("node connection failed: {error}; retrying in {backoff_ms} ms");
                    tokio::select! {
                        _ = shutdown_rx.wait_for(|v| *v) => return Err(anyhow::anyhow!("shutdown requested")),
                        _ = sleep(Duration::from_millis(backoff_ms)) => {}
                    }
                    backoff_ms = (backoff_ms * 2).min(5_000);
                }
            }
        };
        prepare_client(&client, expected_identity, &shutdown_rx).await?;
        let (notification_tx, notification_rx) = mpsc::unbounded_channel();
        let api = Arc::new(Self {
            client: RwLock::new(client.clone()),
            reconnect: tokio::sync::Mutex::new(()),
            address,
            expected_identity,
            shutdown_rx: shutdown_rx.clone(),
            notification_tx,
            notification_rx: Arc::new(Mutex::new(Some(notification_rx))),
            coinbase_tag: build_coinbase_tag_bytes(coinbase_tag_suffix.as_deref()),
        });
        api.forward_notifications(client);
        let stats_api = api.clone();
        let mut stats_shutdown = shutdown_rx.clone();
        tokio::spawn(async move {
            tokio::select! {
                _ = stats_shutdown.wait_for(|v| *v) => {},
                _ = stats_api.start_stats_thread() => {},
            }
        });
        let status_api = api.clone();
        tokio::spawn(async move {
            tokio::select! {
                _ = shutdown_rx.wait_for(|v| *v) => {},
                _ = status_api.start_node_status_thread() => {},
            }
        });
        Ok(api)
    }

    fn forward_notifications(&self, client: Arc<GrpcClient>) {
        let receiver = client.notification_channel_receiver();
        let sender = self.notification_tx.clone();
        let mut shutdown_rx = self.shutdown_rx.clone();
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = shutdown_rx.wait_for(|v| *v) => break,
                    notification = receiver.recv() => match notification {
                        Ok(notification) => if sender.send(notification).is_err() { break; },
                        Err(_) => break,
                    }
                }
            }
            disconnect_client(&client).await;
        });
    }

    async fn verified_client(&self) -> Result<Arc<GrpcClient>> {
        let mut client = self.client.read().clone();
        if !client.is_connected() {
            // Serialize replacements, not ordinary RPC calls. Waits and setup are bounded.
            let mut shutdown_rx = self.shutdown_rx.clone();
            let _reconnect = tokio::select! {
                _ = shutdown_rx.wait_for(|v| *v) => return Err(anyhow::anyhow!("shutdown requested")),
                guard = tokio::time::timeout(NODE_OPERATION_TIMEOUT, self.reconnect.lock()) => guard.context("node reconnect busy")?,
            };
            client = self.client.read().clone();
            if !client.is_connected() {
                *NODE_STATUS.lock() = NodeStatusSnapshot::default();
                // Retire the old receiver and timeout monitor before any new setup.
                disconnect_client(&client).await;
                let replacement = connect_client(&self.address, &self.shutdown_rx).await?;
                prepare_client(&replacement, self.expected_identity, &self.shutdown_rx).await?;
                self.forward_notifications(replacement.clone());
                *self.client.write() = replacement.clone();
                client = replacement;
            }
        }
        let info = node_operation(&self.shutdown_rx, client.get_server_info()).await?;
        if let Err(error) = verify_node_identity(&info, self.expected_identity) {
            *NODE_STATUS.lock() = NodeStatusSnapshot::default();
            disconnect_client(&client).await;
            return Err(error);
        }
        Ok(client)
    }

    /// Start network stats thread
    /// Fetches network stats every 30 seconds and records them in Prometheus
    async fn start_stats_thread(self: Arc<Self>) {
        use crate::prom::record_network_stats;
        use kaspa_rpc_core::{EstimateNetworkHashesPerSecondRequest, GetBlockDagInfoRequest};

        let mut interval = tokio::time::interval(Duration::from_secs(30));
        loop {
            interval.tick().await;

            let client = match self.verified_client().await {
                Ok(client) => client,
                Err(error) => {
                    warn!("node unavailable for network stats: {error}");
                    continue;
                }
            };
            let dag_response =
                match node_operation(&self.shutdown_rx, client.get_block_dag_info_call(None, GetBlockDagInfoRequest {})).await {
                    Ok(r) => r,
                    Err(e) => {
                        warn!("failed to get network hashrate from kaspa, prom stats will be out of date: {}", e);
                        continue;
                    }
                };

            // Get tip hash (first one)
            // tip_hashes is Vec<Hash> in the response (already parsed)
            let tip_hash = match dag_response.tip_hashes.first() {
                Some(hash) => Some(*hash), // Clone the Hash
                None => {
                    warn!("no tip hashes available for network hashrate estimation");
                    continue;
                }
            };

            // Estimate network hashes per second
            // new(window_size: u32, start_hash: Option<RpcHash>)
            // RpcHash is the same as Hash, so we can use tip_hash directly
            let hashrate_response = match node_operation(
                &self.shutdown_rx,
                client.estimate_network_hashes_per_second_call(None, EstimateNetworkHashesPerSecondRequest::new(1000, tip_hash)),
            )
            .await
            {
                Ok(r) => r,
                Err(e) => {
                    warn!("failed to get network hashrate from kaspa, prom stats will be out of date: {}", e);
                    continue;
                }
            };

            // Record network stats
            record_network_stats(hashrate_response.network_hashes_per_second, dag_response.block_count, dag_response.difficulty);
        }
    }

    async fn start_node_status_thread(self: Arc<Self>) {
        let mut interval = tokio::time::interval(Duration::from_secs(10));
        loop {
            interval.tick().await;

            let client = match self.verified_client().await {
                Ok(client) => client,
                Err(_) => {
                    *NODE_STATUS.lock() = NodeStatusSnapshot::default();
                    continue;
                }
            };
            let server_info_fut = node_operation(&self.shutdown_rx, client.get_server_info_call(None, GetServerInfoRequest {}));
            let dag_info_fut = node_operation(&self.shutdown_rx, client.get_block_dag_info_call(None, GetBlockDagInfoRequest {}));
            let peers_fut =
                node_operation(&self.shutdown_rx, client.get_connected_peer_info_call(None, GetConnectedPeerInfoRequest {}));
            let info_fut = node_operation(&self.shutdown_rx, client.get_info_call(None, GetInfoRequest {}));

            let (server_info, dag_info, peers_info, info_resp) = tokio::join!(server_info_fut, dag_info_fut, peers_fut, info_fut);

            let mut snapshot = NODE_STATUS.lock();
            *snapshot = NodeStatusSnapshot::default();
            if !client.is_connected()
                || server_info.as_ref().is_ok_and(|info| verify_node_identity(info, self.expected_identity).is_err())
            {
                continue;
            }
            snapshot.last_updated = Some(std::time::Instant::now());
            snapshot.is_connected = true;

            if let Ok(server_info) = server_info {
                snapshot.is_synced = Some(server_info.is_synced);
                snapshot.network_id = Some(format!("{:?}", server_info.network_id));
                snapshot.server_version = Some(server_info.server_version);
                snapshot.virtual_daa_score = Some(server_info.virtual_daa_score);
            }

            if let Ok(dag) = dag_info {
                snapshot.block_count = Some(dag.block_count);
                snapshot.header_count = Some(dag.header_count);
                snapshot.difficulty = Some(dag.difficulty);
                snapshot.tip_hash = dag.tip_hashes.first().map(|h| format!("{}", h));
                if snapshot.virtual_daa_score.is_none() {
                    snapshot.virtual_daa_score = Some(dag.virtual_daa_score);
                }
                if snapshot.network_id.is_none() {
                    snapshot.network_id = Some(format!("{:?}", dag.network));
                }
            }

            if let Ok(peers) = peers_info {
                snapshot.peers = Some(peers.peer_info.len());
            }

            if let Ok(info) = info_resp {
                snapshot.mempool_size = Some(info.mempool_size);
                if snapshot.server_version.is_none() {
                    snapshot.server_version = Some(info.server_version);
                }
            }
        }
    }

    /// Submit a block
    pub async fn submit_block(&self, block: Block) -> Result<SubmitBlockResponse> {
        // A failed reconnect or identity check happens before the block is
        // marked or sent: the node cannot have it, so say so explicitly
        // rather than leave it to lost-acknowledgement reconciliation.
        let client = self.verified_client().await.map_err(|e| anyhow::anyhow!("{BLOCK_NOT_SENT} {e:#}"))?;
        // Use kaspa_consensus_core::hashing::header::hash() for block hash calculation
        // In Kaspa, the block hash is the header hash (transactions are represented by hash_merkle_root in header)
        use kaspa_consensus_core::hashing::header;
        let block_hash = header::hash(&block.header).to_string();
        let blue_score = block.header.blue_score;
        let timestamp = block.header.timestamp;
        let nonce = block.header.nonce;

        {
            let now = Instant::now();
            let mut guard = BLOCK_SUBMIT_GUARD.lock();
            if !guard.try_mark(&block_hash, now) {
                return Err(anyhow::anyhow!("ErrDuplicateBlock: block already submitted"));
            }
        }

        debug!(
            "{} {}",
            LogColors::api("[API]"),
            LogColors::api(&format!("===== ATTEMPTING BLOCK SUBMISSION TO KASPA NODE ===== Hash: {}", block_hash))
        );
        debug!("{} {}", LogColors::api("[API]"), LogColors::label("Block Details:"));
        debug!("{} {} {}", LogColors::api("[API]"), LogColors::label("  - Hash:"), block_hash);
        debug!("{} {} {}", LogColors::api("[API]"), LogColors::label("  - Blue Score:"), blue_score);
        debug!("{} {} {}", LogColors::api("[API]"), LogColors::label("  - Timestamp:"), timestamp);
        debug!("{} {} {}", LogColors::api("[API]"), LogColors::label("  - Nonce:"), format!("{:x} ({})", nonce, nonce));
        debug!("{} {}", LogColors::api("[API]"), "Converting block to RPC format and sending to node...");

        // Convert Block to RpcRawBlock (use reference)
        let rpc_block: RpcRawBlock = (&block).into();

        // Submit block (don't allow non-DAA blocks)
        debug!("{} {}", LogColors::api("[API]"), "Calling submit_block via RPC client...");
        let result = node_operation(&self.shutdown_rx, client.submit_block_call(None, SubmitBlockRequest::new(rpc_block, false)))
            .await
            .context("Failed to submit block");

        // A transport error is not a confirmed rejection: the node may have
        // accepted the block before its RPC reply was lost. Retain the existing
        // hash guard until its bounded TTL; a definitive Reject below clears it.
        match &result {
            Ok(response) => {
                // IMPORTANT: The RPC call can succeed while the node still rejects the block.
                // Only treat SubmitBlockReport::Success as accepted.
                if !response.report.is_success() {
                    let now = Instant::now();
                    let mut guard = BLOCK_SUBMIT_GUARD.lock();
                    guard.remove(&block_hash, now);

                    warn!(
                        "{} {}",
                        LogColors::api("[API]"),
                        LogColors::validation(&format!("===== BLOCK REJECTED BY KASPA NODE ===== Hash: {}", block_hash))
                    );
                    warn!(
                        "{} {} {}",
                        LogColors::api("[API]"),
                        LogColors::label("REJECTION REASON:"),
                        format!("{:?}", response.report)
                    );
                    warn!(
                        "{} {} {}",
                        LogColors::api("[API]"),
                        LogColors::label("  - Blue Score:"),
                        format!("{}, Timestamp: {}, Nonce: {:x}", blue_score, timestamp, nonce)
                    );
                    return Err(anyhow::anyhow!("Block rejected by node: {:?}", response.report));
                }

                // Keep block accepted message at info (important operational event)
                info!(
                    "{} {}",
                    LogColors::api("[API]"),
                    LogColors::block(&format!("===== BLOCK ACCEPTED BY KASPA NODE ===== Hash: {}", block_hash))
                );
                // Detailed acceptance logs moved to debug
                debug!(
                    "{} {} {}",
                    LogColors::api("[API]"),
                    LogColors::label("ACCEPTANCE REASON:"),
                    "Block passed all node validation checks"
                );
                debug!("{} {} {}", LogColors::api("[API]"), LogColors::label("  - Block structure:"), "VALID");
                debug!("{} {} {}", LogColors::api("[API]"), LogColors::label("  - Block header:"), "VALID");
                debug!("{} {} {}", LogColors::api("[API]"), LogColors::label("  - Transactions:"), "VALID");
                debug!("{} {} {}", LogColors::api("[API]"), LogColors::label("  - DAA validation:"), "PASSED");
                debug!("{} {} {}", LogColors::api("[API]"), LogColors::label("  - Node Response:"), format!("{:?}", response));
                debug!(
                    "{} {} {}",
                    LogColors::api("[API]"),
                    LogColors::label("  - Blue Score:"),
                    format!("{}, Timestamp: {}, Nonce: {:x}", blue_score, timestamp, nonce)
                );

                // Optional: Check if block appears in tip hashes (verifies propagation)
                // This is informational only - block may still propagate even if not immediately in tips
                let client_clone = client.clone();
                let shutdown_rx = self.shutdown_rx.clone();
                let block_hash_clone = block_hash.clone();
                let block_hash_for_check = header::hash(&block.header); // Use the actual Hash type
                tokio::spawn(async move {
                    // Wait a bit for block to be processed and potentially added to DAG
                    tokio::time::sleep(Duration::from_secs(2)).await;

                    // Check if block appears in tip hashes
                    if let Ok(dag_response) =
                        node_operation(&shutdown_rx, client_clone.get_block_dag_info_call(None, GetBlockDagInfoRequest {})).await
                    {
                        // Check if our block hash is in tip hashes
                        let in_tips = dag_response.tip_hashes.contains(&block_hash_for_check);

                        if in_tips {
                            info!(
                                "{} {} {}",
                                LogColors::api("[API]"),
                                LogColors::block("Block appears in tip hashes (good sign for propagation)"),
                                format!("Hash: {}", block_hash_clone)
                            );
                        } else {
                            // This is not necessarily bad - block may still propagate or be in a side chain
                            info!(
                                "{} {} {}",
                                LogColors::api("[API]"),
                                LogColors::label("Block not yet in tip hashes (may still propagate)"),
                                format!("Hash: {}", block_hash_clone)
                            );
                            info!(
                                "{} {} {}",
                                LogColors::api("[API]"),
                                LogColors::label("  - Note:"),
                                "Block may be in a side chain or still propagating"
                            );
                            info!(
                                "{} {} {}",
                                LogColors::api("[API]"),
                                LogColors::label("  - Tip hashes count:"),
                                dag_response.tip_hashes.len()
                            );
                        }
                    }
                });
            }
            Err(e) => {
                let error_str = e.to_string();
                if error_str.contains("ErrDuplicateBlock") || error_str.contains("duplicate") {
                    warn!(
                        "{} {}",
                        LogColors::api("[API]"),
                        LogColors::validation(&format!("===== BLOCK REJECTED BY KASPA NODE: STALE ===== Hash: {}", block_hash))
                    );
                    warn!(
                        "{} {} {}",
                        LogColors::api("[API]"),
                        LogColors::label("REJECTION REASON:"),
                        "Block already exists in the network"
                    );
                    warn!("{} {}", LogColors::api("[API]"), LogColors::label("  - Block was previously submitted and accepted"));
                    warn!("{} {}", LogColors::api("[API]"), LogColors::label("  - This is a duplicate/stale block submission"));
                    warn!("{} {} {}", LogColors::api("[API]"), LogColors::error("  - Error:"), error_str);
                    warn!(
                        "{} {} {}",
                        LogColors::api("[API]"),
                        LogColors::label("  - Blue Score:"),
                        format!("{}, Timestamp: {}, Nonce: {:x}", blue_score, timestamp, nonce)
                    );
                } else {
                    error!(
                        "{} {}",
                        LogColors::api("[API]"),
                        LogColors::error(&format!("===== BLOCK REJECTED BY KASPA NODE: INVALID ===== Hash: {}", block_hash))
                    );
                    error!("{} {} {}", LogColors::api("[API]"), LogColors::label("REJECTION REASON:"), "Block failed node validation");
                    error!("{} {}", LogColors::api("[API]"), LogColors::label("  - Possible validation failures:"));
                    error!("{} {}", LogColors::api("[API]"), "    * Invalid block structure or format");
                    error!("{} {}", LogColors::api("[API]"), "    * Block header validation failed");
                    error!("{} {}", LogColors::api("[API]"), "    * Transaction validation failed");
                    error!("{} {}", LogColors::api("[API]"), "    * DAA (Difficulty Adjustment Algorithm) validation failed");
                    error!("{} {}", LogColors::api("[API]"), "    * Block does not meet network consensus rules");
                    error!("{} {} {}", LogColors::api("[API]"), LogColors::error("  - Error from node:"), error_str);
                    error!(
                        "{} {} {}",
                        LogColors::api("[API]"),
                        LogColors::label("  - Blue Score:"),
                        format!("{}, Timestamp: {}, Nonce: {:x}", blue_score, timestamp, nonce)
                    );
                }
            }
        }

        result
    }

    pub async fn wait_for_sync_with_shutdown(&self, mut shutdown_rx: watch::Receiver<bool>) -> Result<()> {
        debug!("checking kaspad sync state");

        loop {
            let sync_fut = async {
                let client = self.verified_client().await?;
                node_operation(&self.shutdown_rx, client.get_sync_status()).await
            };
            let sync_res = tokio::select! {
                _ = shutdown_rx.wait_for(|v| *v) => {
                    return Err(anyhow::anyhow!("shutdown requested"));
                }
                res = sync_fut => res,
            };

            match sync_res {
                Ok(is_synced) => {
                    if is_synced {
                        debug!("kaspad synced, starting server");
                        break;
                    }
                }
                Err(e) => {
                    warn!("failed to get sync status: {}, retrying...", e);
                }
            }

            warn!("Kaspa is not synced, waiting for sync before starting bridge");

            tokio::select! {
                _ = shutdown_rx.wait_for(|v| *v) => {
                    return Err(anyhow::anyhow!("shutdown requested"));
                }
                _ = sleep(Duration::from_secs(10)) => {}
            }
        }

        Ok(())
    }

    /// Check if connected
    pub fn is_connected(&self) -> bool {
        !*self.shutdown_rx.borrow() && self.client.read().is_connected()
    }

    /// Get block template for a client
    pub async fn get_block_template(&self, wallet_addr: &str, _remote_app: &str, _canxium_addr: &str) -> Result<Block> {
        // Retry up to 3 times if we get "Odd number of digits" error
        // This error can occur if the block template has malformed hash fields
        let max_retries = 3;
        let mut last_error = None;

        for attempt in 0..max_retries {
            let client = self.verified_client().await?;
            // Parse wallet address each time (in case Address doesn't implement Clone)
            let address =
                Address::try_from(wallet_addr).map_err(|e| anyhow::anyhow!("Could not decode address {}: {}", wallet_addr, e))?;

            if let Some(profile) = self.pq_payout_profile() {
                anyhow::ensure!(
                    address.prefix == profile.prefix() && address.version == kaspa_addresses::Version::PubKeyMLDSAHash,
                    "unsupported PQ payout"
                );
            } else {
                anyhow::ensure!(
                    address.prefix != kaspa_addresses::Prefix::PqTestnet3,
                    "qualification payout requires a verified PQ endpoint"
                );
            }
            // Request block template using RPC client wrapper
            let response = match node_operation(
                &self.shutdown_rx,
                client.get_block_template_call(None, GetBlockTemplateRequest::new(address, self.coinbase_tag.clone())),
            )
            .await
            {
                Ok(r) => r,
                Err(e) => {
                    if attempt < max_retries - 1 {
                        warn!("Failed to get block template (attempt {}/{}): {}, retrying...", attempt + 1, max_retries, e);
                        sleep(Duration::from_millis(100 * (attempt + 1) as u64)).await;
                        continue;
                    }
                    return Err(anyhow::anyhow!("Failed to get block template after {} attempts: {}", max_retries, e));
                }
            };

            // Get RPC block from response
            let rpc_block = response.block;

            // Convert RpcRawBlock to Block
            // The RpcRawBlock contains the block data that we need to convert
            // The "Odd number of digits" error can occur here if hash fields have malformed hex strings
            match Block::try_from(rpc_block) {
                Ok(block) => {
                    // Validate that we can serialize the block header
                    // This catches "Odd number of digits" errors early
                    // Convert error to String immediately to avoid Send issues
                    let serialize_result = crate::hasher::serialize_block_header(&block).map_err(|e| e.to_string());

                    match serialize_result {
                        Ok(_) => {
                            return Ok(block);
                        }
                        Err(error_str) => {
                            if error_str.contains("Odd number of digits") {
                                last_error = Some(format!("Block has malformed hash field: {}", error_str));
                                if attempt < max_retries - 1 {
                                    warn!(
                                        "Block template has malformed hash field (attempt {}/{}), retrying...",
                                        attempt + 1,
                                        max_retries
                                    );
                                    sleep(Duration::from_millis(100 * (attempt + 1) as u64)).await;
                                    continue;
                                }
                            }
                            // If it's a different error, return it
                            return Err(anyhow::anyhow!("Failed to serialize block header: {}", error_str));
                        }
                    }
                }
                Err(e) => {
                    let error_str = format!("{:?}", e);
                    last_error = Some(error_str.clone());
                    if error_str.contains("Odd number of digits") && attempt < max_retries - 1 {
                        warn!(
                            "Block conversion failed with 'Odd number of digits' error (attempt {}/{}), retrying...",
                            attempt + 1,
                            max_retries
                        );
                        sleep(Duration::from_millis(100 * (attempt + 1) as u64)).await;
                        continue;
                    }
                    // If the error contains "Odd number of digits", provide more context
                    if error_str.contains("Odd number of digits") {
                        return Err(anyhow::anyhow!(
                            "Failed to convert RPC block to Block after {} attempts: {} - This usually indicates a malformed hash field in the block template from the Kaspa node. The block may have a hash with an odd-length hex string.",
                            max_retries,
                            error_str
                        ));
                    } else {
                        return Err(anyhow::anyhow!("Failed to convert RPC block to Block: {}", error_str));
                    }
                }
            }
        }

        // Should never reach here, but handle it just in case
        Err(anyhow::anyhow!("Failed to get valid block template after {} attempts: {:?}", max_retries, last_error))
    }

    /// Get balances by addresses (for Prometheus metrics)
    pub async fn get_balances_by_addresses(&self, addresses: &[String]) -> Result<Vec<(String, u64)>> {
        let client = self.verified_client().await?;
        let parsed_addresses: Result<Vec<Address>, _> = addresses.iter().map(|addr| Address::try_from(addr.as_str())).collect();

        let addresses = parsed_addresses.map_err(|e| anyhow::anyhow!("Failed to parse addresses: {:?}", e))?;

        let utxos = node_operation(
            &self.shutdown_rx,
            client.get_utxos_by_addresses_call(None, kaspa_rpc_core::GetUtxosByAddressesRequest::new(addresses)),
        )
        .await
        .context("Failed to get UTXOs by addresses")?;

        // Calculate balances from UTXOs
        // Group entries by address
        let mut balance_map: HashMap<String, u64> = HashMap::new();
        for entry in utxos.entries {
            if let Some(address) = entry.address {
                let addr_str = address.to_string();
                let amount = entry.utxo_entry.amount;
                *balance_map.entry(addr_str).or_insert(0) += amount;
            }
        }
        let balances: Vec<(String, u64)> = balance_map.into_iter().collect();

        Ok(balances)
    }

    /// Reconcile an uncertain submission without confusing acceptance with reward
    /// attribution. An unmerged selected tip has no BLUE/RED merger context yet.
    pub async fn block_observed(&self, block_hash: &str) -> Result<bool> {
        let client = self.verified_client().await?;
        let hash = RpcHash::from_str(block_hash).context("Failed to parse block hash")?;
        let dag = node_operation(&self.shutdown_rx, client.get_block_dag_info_call(None, GetBlockDagInfoRequest {})).await?;
        if dag.sink == hash {
            return Ok(true);
        }
        // Only a successful merged-context query establishes presence here.
        // Header-only or merely stored side blocks do not suffice.
        node_operation(&self.shutdown_rx, client.get_current_block_color_call(None, GetCurrentBlockColorRequest { hash }))
            .await
            .map(|_| true)
    }

    pub async fn get_current_block_color(&self, block_hash: &str) -> Result<bool> {
        let client = self.verified_client().await?;
        let hash = RpcHash::from_str(block_hash).context("Failed to parse block hash")?;
        let resp = node_operation(&self.shutdown_rx, client.get_current_block_color_call(None, GetCurrentBlockColorRequest { hash }))
            .await
            .context("Failed to query current block color")?;
        Ok(resp.blue)
    }

    /// Start listening for block template notifications
    /// Uses RegisterForNewBlockTemplateNotifications with ticker fallback
    /// This provides immediate notifications when new blocks are available, with polling as fallback
    pub async fn start_block_template_listener<F>(self: Arc<Self>, block_wait_time: Duration, block_cb: F) -> Result<()>
    where
        F: FnMut() + Send + 'static,
    {
        let shutdown_rx = self.shutdown_rx.clone();
        self.start_block_template_listener_with_shutdown(block_wait_time, shutdown_rx, block_cb).await
    }

    pub async fn start_block_template_listener_with_shutdown<F>(
        self: Arc<Self>,
        block_wait_time: Duration,
        mut shutdown_rx: watch::Receiver<bool>,
        mut block_cb: F,
    ) -> Result<()>
    where
        F: FnMut() + Send + 'static,
    {
        let mut rx = self.notification_rx.lock().take().ok_or_else(|| anyhow::anyhow!("Notification receiver already taken"))?;

        let api_clone = Arc::clone(&self);
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(block_wait_time);
            ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

            loop {
                if *shutdown_rx.borrow() {
                    break;
                }

                if let Err(error) = api_clone.wait_for_sync_with_shutdown(shutdown_rx.clone()).await {
                    debug!("block template listener stopped: {error}");
                    break;
                }

                tokio::select! {
                    _ = shutdown_rx.changed() => {
                        if *shutdown_rx.borrow() {
                            break;
                        }
                    }
                    notification_result = rx.recv() => {
                        match notification_result {
                            Some(Notification::NewBlockTemplate(_)) => {
                                while rx.try_recv().is_ok() {}
                                block_cb();
                                ticker = tokio::time::interval(block_wait_time);
                                ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
                            }
                            Some(_) => {}
                            None => {
                                warn!("Block template notification channel closed");
                                break;
                            }
                        }
                    }
                    _ = ticker.tick() => {
                        block_cb();
                    }
                }
            }
        });

        Ok(())
    }
}

/// Prefix of a submit error raised before the block reached the node.
pub const BLOCK_NOT_SENT: &str = "Block not sent to node:";

#[async_trait::async_trait]
impl KaspaApiTrait for KaspaApi {
    fn pq_payout_profile(&self) -> Option<kaspa_consensus_core::config::params::PqProfile> {
        self.expected_identity.map(|expected| {
            kaspa_consensus_core::config::params::PqProfile::from_chain_id(&expected.chain_id.as_bytes())
                .expect("the configured PQ identity was verified before publishing this API")
        })
    }

    async fn get_block_template(
        &self,
        wallet_addr: &str,
        _remote_app: &str,
        _canxium_addr: &str,
    ) -> Result<Block, Box<dyn std::error::Error + Send + Sync>> {
        KaspaApi::get_block_template(self, wallet_addr, "", "").await.map_err(|e| {
            let error_msg = e.to_string();
            Box::new(std::io::Error::other(error_msg)) as Box<dyn std::error::Error + Send + Sync>
        })
    }

    async fn submit_block(
        &self,
        block: Block,
    ) -> Result<kaspa_rpc_core::SubmitBlockResponse, Box<dyn std::error::Error + Send + Sync>> {
        KaspaApi::submit_block(self, block)
            .await
            .map_err(|e| Box::new(std::io::Error::other(e.to_string())) as Box<dyn std::error::Error + Send + Sync>)
    }

    async fn get_balances_by_addresses(
        &self,
        addresses: &[String],
    ) -> Result<Vec<(String, u64)>, Box<dyn std::error::Error + Send + Sync>> {
        KaspaApi::get_balances_by_addresses(self, addresses)
            .await
            .map_err(|e| Box::new(std::io::Error::other(e.to_string())) as Box<dyn std::error::Error + Send + Sync>)
    }

    async fn block_observed(&self, block_hash: &str) -> Result<bool, Box<dyn std::error::Error + Send + Sync>> {
        KaspaApi::block_observed(self, block_hash)
            .await
            .map_err(|e| Box::new(std::io::Error::other(e.to_string())) as Box<dyn std::error::Error + Send + Sync>)
    }

    async fn get_current_block_color(&self, block_hash: &str) -> Result<bool, Box<dyn std::error::Error + Send + Sync>> {
        KaspaApi::get_current_block_color(self, block_hash)
            .await
            .map_err(|e| Box::new(std::io::Error::other(e.to_string())) as Box<dyn std::error::Error + Send + Sync>)
    }
}

#[cfg(test)]
mod submit_guard_tests {
    use super::*;

    #[test]
    fn reinserted_hash_has_only_its_new_fifo_position() {
        let now = Instant::now();
        let mut guard = BlockSubmitGuard::new(Duration::from_secs(60), 2);
        assert!(guard.try_mark("a", now));
        assert!(guard.try_mark("b", now));
        guard.remove("a", now);
        assert!(guard.try_mark("a", now));
        assert!(!guard.try_mark("a", now), "active hash remains guarded");
        assert_eq!(guard.order.iter().map(String::as_str).collect::<Vec<_>>(), vec!["b", "a"]);

        // Under pressure, the oldest unrelated hash must go first, not the
        // freshly reinserted one.
        assert!(guard.try_mark("c", now));
        assert!(guard.try_mark("d", now));
        assert!(guard.entries.contains_key("a"));
        assert!(!guard.entries.contains_key("b"));
    }
}

#[cfg(test)]
mod identity_tests {
    use super::*;
    use kaspa_consensus_core::network::{NetworkId, NetworkType};

    fn pq_info() -> GetServerInfoResponse {
        let params = kaspa_consensus_core::config::params::pq_devnet_params();
        GetServerInfoResponse {
            rpc_api_version: 0,
            rpc_api_revision: 0,
            server_version: "fixture".into(),
            network_id: params.net,
            has_utxo_index: false,
            is_synced: false,
            virtual_daa_score: 0,
            has_stealth_support: false,
            has_mldsa_master: false,
            mldsa_master_enabled: false,
            mldsa_master_activation_daa: None,
            pq_chain_id: params.pq_chain_id.map(RpcHash::from_bytes),
            genesis_hash: Some(params.genesis.hash),
            pq_payment_version: Some(kaspa_consensus_core::constants::PQ_PAYMENT_CONTRACT_VERSION),
        }
    }

    fn expected() -> ExpectedPqIdentity {
        let params = kaspa_consensus_core::config::params::pq_devnet_params();
        ExpectedPqIdentity { chain_id: RpcHash::from_bytes(params.pq_chain_id.unwrap()), genesis_hash: params.genesis.hash }
    }

    #[test]
    fn pq_advertisement_requires_operator_trust() {
        let mut info = pq_info();
        assert!(verify_node_identity(&info, None).is_err());
        info.pq_chain_id = None;
        assert!(verify_node_identity(&info, None).is_err(), "a partial PQ advertisement must not become legacy");
        info.pq_chain_id = Some(RpcHash::from(1));
        info.pq_payment_version = None;
        assert!(verify_node_identity(&info, None).is_err());
    }

    #[test]
    fn trusted_pq_binding_uses_the_core_identity_contract() {
        let info = pq_info();
        assert!(verify_node_identity(&info, Some(expected())).is_ok());
        let invalid: [fn(&mut GetServerInfoResponse); 6] = [
            |info| info.pq_chain_id = Some(RpcHash::from(3)),
            |info| info.genesis_hash = Some(RpcHash::from(3)),
            |info| info.pq_payment_version = None,
            |info| info.pq_payment_version = Some(1),
            |info| info.network_id = NetworkId::new(NetworkType::Simnet),
            |info| info.has_mldsa_master = true,
        ];
        for invalidate in invalid {
            let mut info = info.clone();
            invalidate(&mut info);
            assert!(verify_node_identity(&info, Some(expected())).unwrap_err().to_string().contains("PQ node identity"));
        }
    }

    #[test]
    fn known_profiles_cannot_reuse_another_identity_binding() {
        use kaspa_consensus_core::config::params::PqProfile;
        let profiles = PqProfile::ALL;
        for profile in profiles {
            let params = profile.params();
            let identity =
                ExpectedPqIdentity { chain_id: RpcHash::from_bytes(params.pq_chain_id.unwrap()), genesis_hash: params.genesis.hash };
            let mut info = pq_info();
            info.network_id = params.net;
            info.pq_payment_version = Some(profile.admission_version());
            info.pq_chain_id = Some(identity.chain_id);
            info.genesis_hash = Some(identity.genesis_hash);
            assert_eq!(verify_node_identity(&info, Some(identity)).is_ok(), profile != PqProfile::Testnet3);
            for other in profiles.into_iter().filter(|other| *other != profile) {
                let params = other.params();
                let other_identity = ExpectedPqIdentity {
                    chain_id: RpcHash::from_bytes(params.pq_chain_id.unwrap()),
                    genesis_hash: params.genesis.hash,
                };
                assert!(verify_node_identity(&info, Some(other_identity)).is_err());
            }
        }
    }

    #[test]
    fn legacy_node_may_report_genesis_without_pq_trust() {
        let mut info = pq_info();
        info.pq_chain_id = None;
        info.pq_payment_version = None;
        info.has_mldsa_master = true;
        assert!(verify_node_identity(&info, None).is_ok());
        assert!(verify_node_identity(&info, Some(expected())).is_err());
    }

    #[tokio::test]
    async fn node_operation_observes_shutdown_before_polling_work() {
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        shutdown_tx.send(true).unwrap();
        let work = std::future::poll_fn(|_| -> std::task::Poll<Result<(), std::io::Error>> {
            panic!("work must not start after shutdown");
        });
        assert!(node_operation(&shutdown_rx, work).await.unwrap_err().to_string().contains("shutdown"));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn retired_connection_releases_notification_forwarder() {
        use kaspa_testing_integration::common::daemon::Daemon;
        use kaspad_lib::args::Args;

        let args = Args { simnet: true, disable_upnp: true, disable_dns_seeding: true, outbound_target: 0, ..Default::default() };
        let mut node = Daemon::new_random_with_args(args, 16);
        let node_client = node.start().await;
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let api = KaspaApi::new(format!("127.0.0.1:{}", node.rpc_port), None, shutdown_rx).await.unwrap();
        let original = api.client.read().clone();
        let notifications = original.notification_channel_receiver();
        let retired = Arc::downgrade(&original);
        assert!(!notifications.is_closed());

        // Lose the transport while the bridge still owns its forwarding task.
        original.disconnect().await.unwrap();
        let replacement = api.verified_client().await.unwrap();
        assert!(!Arc::ptr_eq(&original, &replacement));
        assert!(notifications.is_closed());
        drop(original);
        tokio::time::timeout(Duration::from_secs(15), async {
            while retired.upgrade().is_some() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("retired connection is still held by a forwarding or status task");

        shutdown_tx.send(true).unwrap();
        disconnect_client(&replacement).await;
        node_client.disconnect().await.unwrap();
        node.shutdown();
    }
}

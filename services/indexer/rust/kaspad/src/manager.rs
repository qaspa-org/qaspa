//! Qaspa: the upstream wRPC/Resolver manager is replaced by the local typed gRPC client (I0.4 transport choice).
//! A `GrpcClient` from `GrpcClient::connect` serves every request over one MessageStream, which the node serves from
//! one connection, and it never reconnects by itself. So one client is one verified epoch: its PQ identity, profile,
//! contract and history position are checked on that very client before the pool hands it out, a lost connection is
//! dropped, and the next one is verified again from scratch (F08–F14; port of Python `KaspadMultiClient`).
use crate::profile::TrustedProfile;
use deadpool::managed::{Manager, Metrics, RecycleError, RecycleResult};
use kaspa_grpc_client::GrpcClient;
use kaspa_rpc_core::api::rpc::RpcApi;
use kaspa_rpc_core::{GetBlockDagInfoResponse, GetInfoResponse, GetServerInfoResponse, RpcBlock, RpcHash, RpcResult};
use log::{error, info, warn};
use std::collections::HashMap;
use std::fmt;
use std::future::Future;
use std::ops::Deref;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

/// Endpoint classification of Python `KaspadMultiClient`, least to most specific (the reported reason is the most
/// specific one over all endpoints). `IndexUnreadable` is a database read error, never an absent anchor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SourceState {
    Unavailable,
    Lagging,
    HistoryUnavailable,
    UnknownIdentity,
    WrongChain,
    IndexUnreadable,
}

impl SourceState {
    pub fn as_str(self) -> &'static str {
        match self {
            SourceState::Unavailable => "unavailable",
            SourceState::Lagging => "lagging",
            SourceState::HistoryUnavailable => "history_unavailable",
            SourceState::UnknownIdentity => "unknown_identity",
            SourceState::WrongChain => "wrong_chain",
            SourceState::IndexUnreadable => "index_unreadable",
        }
    }
}

/// Why no connection was admitted; `reason` keeps the original error of every endpoint.
#[derive(Clone, Debug)]
pub struct Rejection {
    pub state: SourceState,
    pub reason: String,
}

impl Rejection {
    pub fn new(state: SourceState, reason: impl fmt::Display) -> Rejection {
        Rejection { state, reason: reason.to_string() }
    }
}

impl fmt::Display for Rejection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.state.as_str(), self.reason)
    }
}

/// The durable position the node must serve: the acceptance cursor (or bound history start) and its stored DAA score.
#[derive(Clone, Debug)]
pub struct Anchor {
    pub network: String,
    pub hash: RpcHash,
    pub daa_score: Option<u64>,
}

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Index reads the classification needs (implemented over the database by the indexer). `Ok(None)`: the index is not
/// bound yet; `Err`: the read failed.
pub trait IndexAnchors: Send + Sync {
    fn anchor(&self) -> BoxFuture<'_, Result<Option<Anchor>, String>>;
    fn block_stored(&self, hash: RpcHash) -> BoxFuture<'_, Result<bool, String>>;
}

/// The node calls admission and bootstrap make, all on one connection (a seam for the classification tests).
pub trait NodeRpc: Send + Sync {
    fn server_info(&self) -> impl Future<Output = RpcResult<GetServerInfoResponse>> + Send;
    fn info(&self) -> impl Future<Output = RpcResult<GetInfoResponse>> + Send;
    fn dag_info(&self) -> impl Future<Output = RpcResult<GetBlockDagInfoResponse>> + Send;
    fn block(&self, hash: RpcHash) -> impl Future<Output = RpcResult<RpcBlock>> + Send;
    fn connected(&self) -> bool;
    fn close(&self) -> impl Future<Output = ()> + Send;
}

impl NodeRpc for GrpcClient {
    fn server_info(&self) -> impl Future<Output = RpcResult<GetServerInfoResponse>> + Send {
        self.get_server_info()
    }
    fn info(&self) -> impl Future<Output = RpcResult<GetInfoResponse>> + Send {
        self.get_info()
    }
    fn dag_info(&self) -> impl Future<Output = RpcResult<GetBlockDagInfoResponse>> + Send {
        self.get_block_dag_info()
    }
    fn block(&self, hash: RpcHash) -> impl Future<Output = RpcResult<RpcBlock>> + Send {
        self.get_block(hash, false)
    }
    fn connected(&self) -> bool {
        self.is_connected()
    }
    async fn close(&self) {
        close_within(DISCONNECT_LIMIT, self.disconnect()).await;
    }
}

/// How long a close may take before the connection is abandoned. A peer that never completes the close handshake must
/// not hold shutdown or a recycle forever (upstream v2.4.0 bounds it the same way).
const DISCONNECT_LIMIT: Duration = Duration::from_secs(5);

async fn close_within<E: std::fmt::Display>(limit: Duration, disconnect: impl Future<Output = Result<(), E>>) {
    match tokio::time::timeout(limit, disconnect).await {
        Ok(Ok(())) => {}
        Ok(Err(e)) => warn!("Kaspad disconnect failed: {e}"),
        Err(_) => warn!("Kaspad disconnect did not finish within {limit:?}; abandoning the connection"),
    }
}

/// The block with exactly this hash, `None` if the node answered but does not serve it (or answered another block).
/// A transport failure is not absence.
async fn block_or_none<N: NodeRpc>(node: &N, hash: RpcHash) -> Result<Option<RpcBlock>, Rejection> {
    match node.block(hash).await {
        Ok(block) => Ok((block.header.hash == hash).then_some(block)),
        Err(_) if node.connected() => Ok(None),
        Err(e) => Err(Rejection::new(SourceState::Unavailable, e)),
    }
}

/// Classify one connection with its own answers only. `Ok` admits it for the trusted chain and the index's position.
pub async fn classify<N: NodeRpc>(node: &N, trust: &TrustedProfile, anchors: &dyn IndexAnchors) -> Result<(), Rejection> {
    use SourceState::*;
    let rpc = |e: kaspa_rpc_core::RpcError| Rejection::new(Unavailable, e);
    let server = node.server_info().await.map_err(rpc)?;
    if server.pq_chain_id.is_none() || server.genesis_hash.is_none() || server.pq_payment_version.is_none() {
        // without PQ identity, a reported genesis other than the profile's is still another chain (e.g. a simnet node;
        // the Python writer's wrong_chain by network name)
        if let Some(theirs) = server.genesis_hash.filter(|g| *g != trust.genesis) {
            let reason = format!(
                "the node reports no PQ chain identity and genesis {theirs}; profile {} genesis {}",
                trust.name, trust.genesis
            );
            return Err(Rejection::new(WrongChain, reason));
        }
        return Err(Rejection::new(UnknownIdentity, "the node reports no PQ chain identity"));
    }
    server.verify_pq_identity(trust.chain, trust.genesis).map_err(|e| {
        let (c, g, v) = (server.pq_chain_id, server.genesis_hash, server.pq_payment_version);
        let theirs = format!("chain {c:?}, genesis {g:?}, contract {v:?}");
        Rejection::new(WrongChain, format!("{e} ({theirs}; profile {} chain {} genesis {})", trust.name, trust.chain, trust.genesis))
    })?;
    let ready = node.info().await.map_err(rpc)?;
    if !ready.is_utxo_indexed {
        return Err(Rejection::new(Lagging, "the node has no UTXO index"));
    }
    let Some(anchor) = anchors.anchor().await.map_err(|e| Rejection::new(IndexUnreadable, e))? else {
        // unbound: bootstrap() proves genesis and history on the chosen connection; is_synced only defers it here
        return if ready.is_synced { Ok(()) } else { Err(Rejection::new(Lagging, "an unbound index waits for a synced node")) };
    };
    let dag = node.dag_info().await.map_err(rpc)?;
    if dag.network.to_prefixed() != anchor.network {
        return Err(Rejection::new(WrongChain, format!("network {}, index network {}", dag.network.to_prefixed(), anchor.network)));
    }
    // a pruned node need not serve genesis; one served with parents is another chain
    let genesis = block_or_none(node, trust.genesis).await?;
    if genesis.as_ref().is_some_and(|b| !b.header.direct_parents().is_empty()) {
        return Err(Rejection::new(WrongChain, "the expected genesis is served with parents"));
    }
    if block_or_none(node, anchor.hash).await?.is_some() {
        // a block hash commits to its whole past: identity. Whether this node may serve acceptance from the cursor is
        // its processed position, checked apart (review 4915605077: a header-first IBD node serves the header too)
        return position(node, &dag, &anchor).await;
    }
    let Some(anchor_daa) = anchor.daa_score else {
        return Err(Rejection::new(UnknownIdentity, format!("cursor {} is neither served nor indexed", anchor.hash)));
    };
    position(node, &dag, &anchor).await?;
    let Some(pruning) = block_or_none(node, dag.pruning_point_hash).await? else {
        return Err(Rejection::new(UnknownIdentity, "the node does not serve its pruning point"));
    };
    // same chain: it serves the expected genesis parentless, or its pruning point is a block we indexed
    let same_chain =
        genesis.is_some() || anchors.block_stored(dag.pruning_point_hash).await.map_err(|e| Rejection::new(IndexUnreadable, e))?;
    Err(match (same_chain, pruning.header.daa_score <= anchor_daa) {
        (false, _) => Rejection::new(UnknownIdentity, "no common history with the index is provable"),
        (true, true) => {
            Rejection::new(Lagging, format!("the node keeps history back past cursor {} but does not have it yet", anchor.hash))
        }
        (true, false) => Rejection::new(HistoryUnavailable, format!("the node is pruned past cursor {}", anchor.hash)),
    })
}

/// The acceptance-admission position, apart from identity: the node's processed sink must not be behind the index's
/// cursor. Such a node (header-first IBD, a restarted or lagging peer) serves the selected chain from its own shorter
/// processed chain, i.e. removals and a replacement prefix that could rewind applied money (review 4915605077). Tip
/// lag of the index (sink ahead) and a reorg whose new sink is at or past the cursor's DAA are admitted. A cursor
/// without a stored DAA (legacy index) has no position to compare: identity alone, as before.
async fn position<N: NodeRpc>(node: &N, dag: &GetBlockDagInfoResponse, anchor: &Anchor) -> Result<(), Rejection> {
    let Some(anchor_daa) = anchor.daa_score else { return Ok(()) };
    let sink = block_or_none(node, dag.sink)
        .await?
        .ok_or(Rejection::new(SourceState::UnknownIdentity, "the node does not serve its sink"))?;
    if sink.header.daa_score < anchor_daa {
        return Err(Rejection::new(
            SourceState::Lagging,
            format!("sink DAA {} is behind the cursor DAA {anchor_daa}", sink.header.daa_score),
        ));
    }
    Ok(())
}

/// Whether an admitted connection may still be used (the pool's recycle): its processed position against the current
/// cursor, so admission does not outlive a later lag or restart of the node. An unbound index has no position yet
/// (bootstrap proves it), and an index read error does not retire the source (the database outage is handled apart).
pub async fn still_eligible<N: NodeRpc>(node: &N, anchors: &dyn IndexAnchors) -> Result<(), Rejection> {
    let anchor = match anchors.anchor().await {
        Ok(Some(anchor)) => anchor,
        Ok(None) | Err(_) => return Ok(()),
    };
    let dag = node.dag_info().await.map_err(|e| Rejection::new(SourceState::Unavailable, e))?;
    position(node, &dag, &anchor).await
}

/// Try the endpoints in order from `first`; the first admitted connection wins. Every rejected connection is closed
/// before the next endpoint is tried; the error keeps each endpoint's original reason, under the most specific state.
pub async fn admit_first<N, C, F>(
    hosts: &[String],
    first: usize,
    connect: C,
    trust: &TrustedProfile,
    anchors: &dyn IndexAnchors,
    mut note: impl FnMut(&str, Option<&Rejection>),
) -> Result<(usize, N), Rejection>
where
    N: NodeRpc,
    C: Fn(String) -> F,
    F: Future<Output = Result<N, String>>,
{
    let mut rejected: Vec<(String, Rejection)> = vec![];
    for i in (0..hosts.len()).map(|k| (first + k) % hosts.len()) {
        let rejection = match connect(hosts[i].clone()).await {
            Err(e) => Rejection::new(SourceState::Unavailable, e),
            Ok(node) => match classify(&node, trust, anchors).await {
                Ok(()) => {
                    note(&hosts[i], None);
                    return Ok((i, node));
                }
                Err(r) => {
                    node.close().await;
                    r
                }
            },
        };
        note(&hosts[i], Some(&rejection));
        rejected.push((hosts[i].clone(), rejection));
    }
    let state = rejected.iter().map(|(_, r)| r.state).max().unwrap_or(SourceState::Unavailable);
    let reason = rejected.iter().map(|(h, r)| format!("{h} {r}")).collect::<Vec<_>>().join("; ");
    Err(Rejection::new(state, format!("no verified kaspad on the indexed chain ({reason})")))
}

/// `admit_first` over the configured endpoints not in `exclude`, in configuration order; returns the admitted endpoint's
/// configured index. The selection of `KaspadManager::admit_other`: an operation that an endpoint refused asks each
/// other endpoint at most once, never another pooled connection to the same endpoint (review 4918394555).
pub async fn admit_excluding<N, C, F>(
    hosts: &[String],
    exclude: &[usize],
    connect: C,
    trust: &TrustedProfile,
    anchors: &dyn IndexAnchors,
    note: impl FnMut(&str, Option<&Rejection>),
) -> Result<(usize, N), Rejection>
where
    N: NodeRpc,
    C: Fn(String) -> F,
    F: Future<Output = Result<N, String>>,
{
    let others: Vec<usize> = (0..hosts.len()).filter(|i| !exclude.contains(i)).collect();
    if others.is_empty() {
        return Err(Rejection::new(SourceState::Unavailable, "no other configured endpoint"));
    }
    let candidates: Vec<String> = others.iter().map(|&i| hosts[i].clone()).collect();
    let (k, node) = admit_first(&candidates, 0, connect, trust, anchors, note).await?;
    Ok((others[k], node))
}

/// The upstream pool's connection type: one admitted gRPC connection, i.e. one verified epoch. Deref to the client, so
/// the upstream `RpcApi` call sites stay unchanged.
pub struct VerifiedNode {
    pub client: GrpcClient,
    pub host: String,
    pub epoch: u64,
    index: usize,
}

impl Deref for VerifiedNode {
    type Target = GrpcClient;
    fn deref(&self) -> &GrpcClient {
        &self.client
    }
}

pub struct KaspadManager {
    pub hosts: Vec<String>,
    pub trust: TrustedProfile,
    pub anchors: Arc<dyn IndexAnchors>,
    next: AtomicUsize,
    epochs: AtomicU64,
    states: Mutex<HashMap<String, SourceState>>,
}

impl KaspadManager {
    pub fn new(hosts: Vec<String>, trust: TrustedProfile, anchors: Arc<dyn IndexAnchors>) -> KaspadManager {
        KaspadManager { hosts, trust, anchors, next: AtomicUsize::new(0), epochs: AtomicU64::new(0), states: Default::default() }
    }

    /// The next admission starts after this connection's endpoint: it answered a request with an error that another
    /// verified endpoint may serve (Python `FAILOVER_ON_ERROR`, getBlocks; #55 7960cb98). The caller drops it.
    pub fn retire(&self, node: &VerifiedNode) {
        self.next.store((node.index + 1) % self.hosts.len(), Ordering::SeqCst);
    }

    /// The configured position of this connection's endpoint.
    pub fn endpoint(&self, node: &VerifiedNode) -> usize {
        node.index
    }

    /// One connection to an endpoint not in `exclude`, admitted on itself exactly like a pooled one (`admit_first`,
    /// in configuration order), but outside the pool: the caller uses it for one request and drops it. A raw page
    /// that came without a required body is asked of the other verified endpoints this way (review 4915054214).
    pub async fn admit_other(&self, exclude: &[usize]) -> Result<VerifiedNode, Rejection> {
        let (index, client) =
            admit_excluding(&self.hosts, exclude, connect_grpc, &self.trust, &*self.anchors, |h, r| self.note(h, r)).await?;
        let epoch = self.epochs.fetch_add(1, Ordering::SeqCst) + 1;
        info!(
            "Using kaspad {} (epoch {epoch}) for one request: {} identity verified on this connection",
            self.hosts[index], self.trust.name
        );
        Ok(VerifiedNode { client, host: self.hosts[index].clone(), epoch, index })
    }

    /// A refused endpoint is named once while it stays in the same state (Python: wrong chain logged once).
    fn note(&self, host: &str, rejection: Option<&Rejection>) {
        let mut states = self.states.lock().unwrap();
        match rejection {
            None => {
                states.remove(host);
            }
            Some(r) if states.insert(host.to_string(), r.state) != Some(r.state) => match r.state {
                // "not on the indexed chain": the Python writer's wording, which RUNBOOK.md and the live-chain scripts read
                SourceState::WrongChain => error!("Refusing kaspad {host}: not on the indexed chain ({r}); it is not used"),
                SourceState::UnknownIdentity => error!("Refusing kaspad {host}: {r}; it is not used"),
                _ => warn!("Kaspad {host} not usable: {r}"),
            },
            Some(_) => {}
        }
    }
}

/// Every endpoint's state in configuration order, `host:port state` separated by ", ", for the
/// `No usable kaspad: ...` line that the pilot and the live-chain scripts read.
fn no_usable(hosts: &[String], states: &HashMap<String, SourceState>) -> String {
    let state = |h: &String| states.get(h).copied().unwrap_or(SourceState::Unavailable).as_str();
    hosts.iter().map(|h| format!("{h} {}", state(h))).collect::<Vec<_>>().join(", ")
}

async fn connect_grpc(host: String) -> Result<GrpcClient, String> {
    match tokio::time::timeout(Duration::from_secs(5), GrpcClient::connect(format!("grpc://{host}"))).await {
        Ok(result) => result.map_err(|e| e.to_string()),
        Err(_) => Err("connect timed out".to_string()),
    }
}

impl Manager for KaspadManager {
    type Type = Arc<VerifiedNode>;
    type Error = Rejection;

    async fn create(&self) -> Result<Self::Type, Self::Error> {
        let first = self.next.load(Ordering::SeqCst);
        let admitted = admit_first(&self.hosts, first, connect_grpc, &self.trust, &*self.anchors, |h, r| self.note(h, r)).await;
        let (index, client) =
            admitted.inspect_err(|_| error!("No usable kaspad: {}", no_usable(&self.hosts, &self.states.lock().unwrap())))?;
        let epoch = self.epochs.fetch_add(1, Ordering::SeqCst) + 1;
        info!("Using kaspad {} (epoch {epoch}): {} identity verified on this connection", self.hosts[index], self.trust.name);
        Ok(Arc::new(VerifiedNode { client, host: self.hosts[index].clone(), epoch, index }))
    }

    async fn recycle(&self, conn: &mut Self::Type, _: &Metrics) -> RecycleResult<Self::Error> {
        if conn.client.is_connected() {
            match still_eligible(&conn.client, &*self.anchors).await {
                Ok(()) => return Ok(()),
                Err(r) => {
                    // fell behind (or stopped answering) since its admission: not reused, like a lost connection
                    self.note(&conn.host, Some(&r));
                    warn!("Kaspad {} (epoch {}) is no longer eligible: {r}; verifying a new connection", conn.host, conn.epoch);
                }
            }
        } else {
            warn!("Kaspad {} connection lost (epoch {}); verifying a new connection", conn.host, conn.epoch);
        }
        // never reused: the next connection is admitted again, starting with another endpoint
        self.next.store((conn.index + 1) % self.hosts.len(), Ordering::SeqCst);
        conn.client.close().await;
        Err(RecycleError::Message("Kaspad connection lost".into()))
    }
}

/// Bootstrap metadata of an unbound index (F12), read on one admitted connection: the expected genesis served
/// parentless, the history start (pruning point) and the sink's DAA score as the reachable backfill target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bootstrap {
    pub network: String,
    pub start: RpcHash,
    pub from_genesis: bool,
    pub target_daa: u64,
}

pub async fn bootstrap<N: NodeRpc>(node: &N, trust: &TrustedProfile) -> Result<Bootstrap, Rejection> {
    use SourceState::*;
    let genesis = block_or_none(node, trust.genesis).await?;
    if !genesis.is_some_and(|g| g.header.direct_parents().is_empty()) {
        return Err(Rejection::new(WrongChain, format!("the node does not serve the expected genesis {} parentless", trust.genesis)));
    }
    let dag = node.dag_info().await.map_err(|e| Rejection::new(Unavailable, e))?;
    let start = dag.pruning_point_hash;
    let block =
        block_or_none(node, start).await?.ok_or(Rejection::new(UnknownIdentity, "the node does not serve its pruning point"))?;
    let from_genesis = block.header.direct_parents().is_empty();
    if from_genesis && start != trust.genesis {
        return Err(Rejection::new(WrongChain, "the initial history belongs to another genesis"));
    }
    let sink = block_or_none(node, dag.sink).await?.ok_or(Rejection::new(UnknownIdentity, "the node does not serve its sink"))?;
    Ok(Bootstrap { network: dag.network.to_prefixed(), start, from_genesis, target_daa: sink.header.daa_score })
}

#[cfg(test)]
mod tests {
    use super::*;
    use kaspa_consensus_core::header::Header;
    use kaspa_consensus_core::network::{NetworkId, NetworkType};
    use kaspa_rpc_core::{RpcError, RpcHeader};
    use std::collections::HashSet;
    use std::sync::atomic::AtomicBool;

    fn h(n: u8) -> RpcHash {
        RpcHash::from_bytes([n; 32])
    }

    fn trust() -> TrustedProfile {
        TrustedProfile::from_name("pq-devnet-1").unwrap()
    }

    fn block(hash: RpcHash, parents: Vec<RpcHash>, daa: u64) -> RpcBlock {
        let mut header: RpcHeader = Header::from_precomputed_hash(hash, parents).into();
        header.daa_score = daa;
        RpcBlock { header, transactions: vec![], verbose_data: None }
    }

    /// One connection's answers. Genesis (parentless), cursor h(5) at DAA 50, sink h(9) at DAA 90, pruning point genesis.
    #[derive(Clone)]
    struct Fake {
        server: GetServerInfoResponse,
        info: GetInfoResponse,
        dag: GetBlockDagInfoResponse,
        blocks: HashMap<RpcHash, RpcBlock>,
        connected: Arc<AtomicBool>,
        closed: Arc<AtomicUsize>,
    }

    impl Fake {
        fn good() -> Fake {
            let t = trust();
            let devnet = NetworkId::new(NetworkType::Devnet);
            let server = GetServerInfoResponse {
                rpc_api_version: 1,
                rpc_api_revision: 0,
                server_version: "1.1.0".into(),
                network_id: devnet,
                has_utxo_index: true,
                is_synced: true,
                virtual_daa_score: 1000,
                has_stealth_support: false,
                has_mldsa_master: false,
                mldsa_master_enabled: false,
                mldsa_master_activation_daa: None,
                pq_chain_id: Some(t.chain),
                genesis_hash: Some(t.genesis),
                pq_payment_version: Some(kaspa_consensus_core::constants::PQ_PAYMENT_CONTRACT_VERSION),
            };
            let info = GetInfoResponse {
                p2p_id: "peer".into(),
                mempool_size: 0,
                server_version: "1.1.0".into(),
                is_utxo_indexed: true,
                is_synced: true,
                has_notify_command: true,
                has_message_id: true,
            };
            let dag = GetBlockDagInfoResponse::new(devnet, 10, 10, vec![h(9)], 1.0, 0, vec![h(9)], t.genesis, 1000, h(9));
            let blocks = [block(t.genesis, vec![], 0), block(h(5), vec![t.genesis], 50), block(h(9), vec![h(5)], 90)];
            Fake {
                server,
                info,
                dag,
                blocks: blocks.into_iter().map(|b| (b.header.hash, b)).collect(),
                connected: Arc::new(AtomicBool::new(true)),
                closed: Default::default(),
            }
        }
        fn without(mut self, hash: RpcHash) -> Fake {
            self.blocks.remove(&hash);
            self
        }
        fn with(mut self, b: RpcBlock) -> Fake {
            self.blocks.insert(b.header.hash, b);
            self
        }
    }

    impl NodeRpc for Fake {
        async fn server_info(&self) -> RpcResult<GetServerInfoResponse> {
            Ok(self.server.clone())
        }
        async fn info(&self) -> RpcResult<GetInfoResponse> {
            Ok(self.info.clone())
        }
        async fn dag_info(&self) -> RpcResult<GetBlockDagInfoResponse> {
            Ok(self.dag.clone())
        }
        async fn block(&self, hash: RpcHash) -> RpcResult<RpcBlock> {
            if !self.connected() {
                return Err(RpcError::General("stream ended".into()));
            }
            self.blocks.get(&hash).cloned().ok_or(RpcError::General(format!("cannot find header {hash}")))
        }
        fn connected(&self) -> bool {
            self.connected.load(Ordering::SeqCst)
        }
        async fn close(&self) {
            self.closed.fetch_add(1, Ordering::SeqCst);
        }
    }

    struct Index {
        anchor: Result<Option<Anchor>, String>,
        stored: HashSet<RpcHash>,
    }

    impl Index {
        fn at(hash: RpcHash, daa: Option<u64>) -> Index {
            Index { anchor: Ok(Some(Anchor { network: "kaspa-devnet".into(), hash, daa_score: daa })), stored: HashSet::new() }
        }
    }

    impl IndexAnchors for Index {
        fn anchor(&self) -> BoxFuture<'_, Result<Option<Anchor>, String>> {
            Box::pin(async move { self.anchor.clone() })
        }
        fn block_stored(&self, hash: RpcHash) -> BoxFuture<'_, Result<bool, String>> {
            Box::pin(async move { Ok(self.stored.contains(&hash)) })
        }
    }

    async fn state(node: Fake, index: Index) -> Result<(), SourceState> {
        classify(&node, &trust(), &index).await.map_err(|r| r.state)
    }

    #[tokio::test]
    async fn a_close_that_never_finishes_is_abandoned_after_its_limit() {
        let started = std::time::Instant::now();
        close_within(Duration::from_millis(50), std::future::pending::<Result<(), String>>()).await;
        assert!(started.elapsed() < Duration::from_secs(2));
        close_within(Duration::from_secs(5), async { Err::<(), _>("refused".to_string()) }).await;
        close_within(Duration::from_secs(5), async { Ok::<(), String>(()) }).await;
    }

    #[tokio::test]
    async fn qualification_requires_its_complete_identity_even_before_bootstrap() {
        let trust = TrustedProfile::from_name("pq-testnet-3").unwrap();
        let fresh = Index { anchor: Ok(None), stored: HashSet::new() };
        let mut node = Fake::good();
        let check = async |node: Fake| classify(&node, &trust, &fresh).await.map_err(|e| e.state);
        assert_eq!(check(node.clone()).await, Err(SourceState::WrongChain));
        node.server.network_id = "testnet-3".parse().unwrap();
        node.server.pq_chain_id = Some(trust.chain);
        node.server.genesis_hash = Some(trust.genesis);
        assert_eq!(check(node.clone()).await, Err(SourceState::WrongChain));
        node.server.pq_payment_version = Some(3);
        assert_eq!(check(node.clone()).await, Ok(()));
        for field in 0..3 {
            let mut partial = node.clone();
            match field {
                0 => partial.server.pq_chain_id = None,
                1 => partial.server.genesis_hash = None,
                _ => partial.server.pq_payment_version = None,
            }
            assert_eq!(check(partial).await, Err(SourceState::UnknownIdentity));
        }
        assert_eq!(check(Fake::good()).await, Err(SourceState::WrongChain));
    }

    #[tokio::test]
    async fn test_correct_chain_complete_range_is_used() {
        assert_eq!(state(Fake::good(), Index::at(h(5), Some(50))).await, Ok(()));
        // the cursor is served: admission rests on it, not on is_synced (true at a partial body set in I0.4)
        let mut unsynced = Fake::good();
        unsynced.info.is_synced = false;
        unsynced.server.is_synced = false;
        assert_eq!(state(unsynced, Index::at(h(5), Some(50))).await, Ok(()));
    }

    #[tokio::test]
    async fn test_correct_chain_behind_cursor_is_lagging_not_a_new_start() {
        let mut behind = Fake::good().without(h(5)).without(h(9)).with(block(h(8), vec![], 40));
        behind.dag.sink = h(8);
        assert_eq!(state(behind, Index::at(h(5), Some(50))).await, Err(SourceState::Lagging));
        // keeps history back past the cursor (pruning point at/below it) but does not have the cursor yet
        assert_eq!(state(Fake::good().without(h(5)), Index::at(h(5), Some(50))).await, Err(SourceState::Lagging));
    }

    /// Review 4915605077: A serves the cursor header (identity) but its processed sink is behind the cursor (header-first
    /// IBD, restart): refused for acceptance as lagging, so none of its removals or replacement prefix is ever applied
    /// and the source gap stays in the coverage. B with the current range is used. Fails without the position check on
    /// the served-cursor path (A was admitted).
    #[tokio::test]
    async fn a_source_serving_the_cursor_header_with_its_processed_sink_behind_is_lagging() {
        let behind = |mut f: Fake| {
            f.dag.sink = h(8);
            f.with(block(h(8), vec![trust().genesis], 40))
        };
        assert_eq!(state(behind(Fake::good()), Index::at(h(5), Some(50))).await, Err(SourceState::Lagging));
        // the same with a header-only cursor (no body, no verbose data) and a node that reports itself synced
        let mut header_only = behind(Fake::good());
        header_only.blocks.get_mut(&h(5)).unwrap().transactions.clear();
        assert_eq!(state(header_only, Index::at(h(5), Some(50))).await, Err(SourceState::Lagging));
        assert_eq!(state(Fake::good(), Index::at(h(5), Some(50))).await, Ok(())); // B: current range
        // a reorg whose new sink is at or past the cursor's DAA, and index tip lag, stay admitted
        let mut reorged = Fake::good().with(block(h(7), vec![trust().genesis], 50));
        reorged.dag.sink = h(7);
        assert_eq!(state(reorged, Index::at(h(5), Some(50))).await, Ok(()));
    }

    /// The same transition on a connection admitted earlier: `still_eligible` refuses it. The pool's `recycle` calls it
    /// on every reuse (by construction; a real `GrpcClient` is not faked here), so admission does not outlive a later
    /// lag or restart of the node.
    #[tokio::test]
    async fn a_pooled_connection_that_falls_behind_the_cursor_is_not_reused() {
        let mut node = Fake::good();
        assert!(still_eligible(&node, &Index::at(h(5), Some(50))).await.is_ok());
        node.dag.sink = h(8);
        let node = node.with(block(h(8), vec![trust().genesis], 40));
        let refused = still_eligible(&node, &Index::at(h(5), Some(50))).await.unwrap_err();
        assert_eq!(refused.state, SourceState::Lagging, "{refused}");
        // nothing to compare on an unbound index or an unreadable one (handled by admission and the outage path)
        assert!(still_eligible(&node, &Index { anchor: Ok(None), stored: HashSet::new() }).await.is_ok());
        assert!(still_eligible(&node, &Index { anchor: Err("db down".into()), stored: HashSet::new() }).await.is_ok());
        node.connected.store(false, Ordering::SeqCst);
        assert_eq!(still_eligible(&node, &Index::at(h(5), Some(50))).await.unwrap_err().state, SourceState::Unavailable);
    }

    #[tokio::test]
    async fn test_correct_chain_insufficient_range_is_history_unavailable() {
        let mut pruned = Fake::good().without(h(5)).with(block(h(7), vec![h(6)], 60));
        pruned.dag.pruning_point_hash = h(7);
        assert_eq!(state(pruned, Index::at(h(5), Some(50))).await, Err(SourceState::HistoryUnavailable));
    }

    #[tokio::test]
    async fn test_same_chain_proof_through_an_indexed_pruning_point_and_fail_closed_without_it() {
        let t = trust();
        let mut pruned = Fake::good().without(h(5)).without(t.genesis).with(block(h(7), vec![h(6)], 60));
        pruned.dag.pruning_point_hash = h(7);
        assert_eq!(state(pruned.clone(), Index::at(h(5), Some(50))).await, Err(SourceState::UnknownIdentity));
        let mut index = Index::at(h(5), Some(50));
        index.stored.insert(h(7));
        assert_eq!(state(pruned, index).await, Err(SourceState::HistoryUnavailable));
        // an unindexed cursor that is not served cannot be placed at all
        assert_eq!(state(Fake::good().without(h(5)), Index::at(h(5), None)).await, Err(SourceState::UnknownIdentity));
    }

    #[tokio::test]
    async fn test_wrong_genesis_or_network_fails_closed() {
        use SourceState::*;
        let cases: Vec<(Fake, SourceState)> = vec![
            (
                {
                    let mut f = Fake::good();
                    f.server.pq_chain_id = Some(h(1));
                    f
                },
                WrongChain,
            ),
            (
                {
                    let mut f = Fake::good();
                    f.server.genesis_hash = Some(h(2));
                    f
                },
                WrongChain,
            ),
            (
                {
                    let mut f = Fake::good();
                    f.server.pq_payment_version = Some(1);
                    f
                },
                WrongChain,
            ),
            (
                {
                    let mut f = Fake::good();
                    f.server.has_stealth_support = true;
                    f
                },
                WrongChain,
            ),
            (
                {
                    let mut f = Fake::good();
                    f.server.pq_chain_id = None;
                    f
                },
                UnknownIdentity,
            ),
            (
                // a node without PQ identity on another genesis (integrated.sh's simnet endpoint) is another chain
                {
                    let mut f = Fake::good();
                    (f.server.pq_chain_id, f.server.pq_payment_version, f.server.genesis_hash) = (None, None, Some(h(2)));
                    f
                },
                WrongChain,
            ),
            (
                {
                    let mut f = Fake::good();
                    f.dag.network = NetworkId::new(NetworkType::Mainnet);
                    f
                },
                WrongChain,
            ),
            (Fake::good().with(block(trust().genesis, vec![h(3)], 0)), WrongChain),
            (
                {
                    let mut f = Fake::good();
                    f.info.is_utxo_indexed = false;
                    f
                },
                Lagging,
            ),
        ];
        for (i, (node, expected)) in cases.into_iter().enumerate() {
            assert_eq!(state(node, Index::at(h(5), Some(50))).await, Err(expected), "case {i}");
        }
    }

    #[tokio::test]
    async fn an_unbound_index_waits_for_a_synced_node_and_an_unreadable_index_is_not_unbound() {
        let unbound = || Index { anchor: Ok(None), stored: HashSet::new() };
        assert_eq!(state(Fake::good(), unbound()).await, Ok(()));
        let mut unsynced = Fake::good();
        unsynced.info.is_synced = false;
        assert_eq!(state(unsynced, unbound()).await, Err(SourceState::Lagging));
        let broken = Index { anchor: Err("index metadata cannot be read: connection reset".into()), stored: HashSet::new() };
        assert_eq!(state(Fake::good(), broken).await, Err(SourceState::IndexUnreadable));
    }

    #[tokio::test]
    async fn a_transport_failure_is_unavailable_never_an_absent_block() {
        let node = Fake::good();
        node.connected.store(false, Ordering::SeqCst);
        assert_eq!(state(node, Index::at(h(5), Some(50))).await, Err(SourceState::Unavailable));
    }

    /// Review 4918394555: the different-peer retry selects among the endpoints not yet asked in this operation, even
    /// when an excluded one is eligible; with every endpoint excluded there is no other peer.
    #[tokio::test]
    async fn the_exclusion_selection_skips_every_endpoint_already_asked() {
        let hosts = vec!["a:1".to_string(), "b:2".to_string(), "c:3".to_string()];
        let tried = Mutex::new(vec![]);
        let connect = |host: String| {
            tried.lock().unwrap().push(host.clone());
            async move { Ok::<_, String>(Fake::good()) }
        };
        let index = Index::at(h(5), Some(50));
        let (i, _) = admit_excluding::<Fake, _, _>(&hosts, &[0], &connect, &trust(), &index, |_, _| {}).await.unwrap();
        assert_eq!((i, tried.lock().unwrap().clone()), (1, vec!["b:2".to_string()]));
        let (i, _) = admit_excluding::<Fake, _, _>(&hosts, &[1, 0], &connect, &trust(), &index, |_, _| {}).await.unwrap();
        assert_eq!(i, 2);
        let none = admit_excluding::<Fake, _, _>(&hosts, &[0, 1, 2], &connect, &trust(), &index, |_, _| {}).await;
        assert!(none.is_err());
    }

    #[test]
    fn the_no_usable_summary_lists_every_endpoint_in_order() {
        // pilot.sh and integrated.sh read `No usable kaspad: host:port state, ...`
        let hosts = ["127.0.0.1:2".to_string(), "127.0.0.1:1".to_string(), "127.0.0.1:3".to_string()];
        let states =
            HashMap::from([("127.0.0.1:1".to_string(), SourceState::Lagging), ("127.0.0.1:2".to_string(), SourceState::WrongChain)]);
        assert_eq!(no_usable(&hosts, &states), "127.0.0.1:2 wrong_chain, 127.0.0.1:1 lagging, 127.0.0.1:3 unavailable");
    }

    #[tokio::test]
    async fn every_rejected_connection_is_closed_and_keeps_its_original_error() {
        let wrong = {
            let mut f = Fake::good();
            f.server.genesis_hash = Some(h(2));
            f
        };
        let good = Fake::good();
        let hosts = vec!["a:1".to_string(), "b:2".to_string(), "c:3".to_string()];
        let nodes: HashMap<&str, Fake> = [("a:1", wrong.clone()), ("b:2", good.clone())].into();
        let tried = Mutex::new(vec![]);
        let connect = |host: String| {
            tried.lock().unwrap().push(host.clone());
            let node = nodes.get(host.as_str()).cloned();
            async move { node.ok_or(format!("connection refused by {host}")) }
        };
        let mut notes = vec![];
        let index = Index::at(h(5), Some(50));
        let (i, _) =
            admit_first(&hosts, 0, &connect, &trust(), &index, |h, r| notes.push((h.to_string(), r.map(|r| r.state)))).await.unwrap();
        assert_eq!(i, 1);
        assert_eq!((wrong.closed.load(Ordering::SeqCst), good.closed.load(Ordering::SeqCst)), (1, 0));
        assert_eq!(notes, [("a:1".to_string(), Some(SourceState::WrongChain)), ("b:2".to_string(), None)]);

        // after a lost connection the next admission starts at another endpoint; with none usable, the most specific
        // state is reported and every endpoint's own error is kept
        tried.lock().unwrap().clear();
        let r = match admit_first::<Fake, _, _>(
            &hosts[..1].iter().chain(&hosts[2..]).cloned().collect::<Vec<_>>(),
            1,
            &connect,
            &trust(),
            &index,
            |_, _| {},
        )
        .await
        {
            Err(r) => r,
            Ok(_) => panic!("no endpoint is usable"),
        };
        assert_eq!(*tried.lock().unwrap(), ["c:3", "a:1"]);
        assert_eq!(r.state, SourceState::WrongChain);
        assert!(r.reason.contains("c:3 unavailable: connection refused by c:3"), "{r}");
        assert!(r.reason.contains("a:1 wrong_chain: PQ payment identity, genesis or contract mismatch"), "{r}");
        assert_eq!(wrong.closed.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn test_bootstrap_verifies_exact_genesis_and_uses_the_real_sink_daa_not_virtual_daa() {
        let t = trust();
        let b = bootstrap(&Fake::good(), &t).await.unwrap();
        assert_eq!(b, Bootstrap { network: "kaspa-devnet".into(), start: t.genesis, from_genesis: true, target_daa: 90 });
        // partial history from a pruning point; the expected genesis must still be served parentless
        let mut partial = Fake::good().with(block(h(7), vec![h(5)], 60));
        partial.dag.pruning_point_hash = h(7);
        let b = bootstrap(&partial, &t).await.unwrap();
        assert_eq!((b.start, b.from_genesis, b.target_daa), (h(7), false, 90));

        let mut other_genesis = Fake::good().with(block(h(7), vec![], 0));
        other_genesis.dag.pruning_point_hash = h(7);
        for node in [Fake::good().without(t.genesis), Fake::good().with(block(t.genesis, vec![h(3)], 0)), other_genesis] {
            assert_eq!(bootstrap(&node, &t).await.unwrap_err().state, SourceState::WrongChain);
        }
        let lost = Fake::good();
        lost.connected.store(false, Ordering::SeqCst);
        assert_eq!(bootstrap(&lost, &t).await.unwrap_err().state, SourceState::Unavailable);
    }
}

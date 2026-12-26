//! Bridge mode: the generic software-client contract of the Stratum Bridge (`bridge/`).
//!
//! Kept apart from pool mode, which speaks the Services pool wire and its test target:
//! - subscribe as this client (`miner-agent/<version>`); the subscribe reply and a later
//!   `mining.set_extranonce` are handled separately; the extranonce is the session nonce prefix
//!   (the high bytes of the 64-bit nonce), and the submitted nonce omits it so the Bridge prepends it;
//! - authorize as `<payout>.<worker>`;
//! - `mining.notify` is `[job_id, [u64; 4], timestamp]`: the pre-PoW hash as four little-endian words, in order;
//! - share target = (2^224 - 1) / difficulty, the Bridge's standard base (pool mode's test base is 2^256 - 1);
//! - a submission counts only when the Bridge's response to its request ID accepts it. A locally found nonce
//!   is a candidate, never an accepted share.
//!
//! Stratum is plaintext, so this client only connects to loopback. For a remote Bridge, bind its Stratum
//! listener to loopback on the Bridge host and use a trusted local SSH forward. After installing the
//! independently verified host key in known_hosts, run this on the miner host, with the SSH server on the
//! same host as the Bridge:
//! `ssh -N -o StrictHostKeyChecking=yes -o ExitOnForwardFailure=yes -L 127.0.0.1:5555:127.0.0.1:5555 user@bridge-host`
//! Then use `--stratum-url 127.0.0.1:5555` on the miner. Both loopback endpoints must be in trusted environments.
//!
//! Evidence lines (`{"bridge_event": ...}`) go to stdout as JSON, one per line.

use crate::config::Config;
use crate::miner::{IdentityMismatch, MiningStats, connect_verified};
use anyhow::{Context, bail, ensure};
use kaspa_addresses::Address;
use kaspa_consensus_core::{hashing::header::hash_override_nonce_time, header::Header};
use kaspa_grpc_client::GrpcClient;
use kaspa_hashes::{Hash, PowHash};
use kaspa_math::{Uint256, Uint320};
use kaspa_pow::matrix::Matrix;
use kaspa_rpc_core::{RpcExtraData, api::rpc::RpcApi};
use serde_json::{Value, json};
use std::collections::{BTreeMap, VecDeque};
use std::future::pending;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::sync::Notify;
use tokio::sync::mpsc::{self, error::TryRecvError};
use tokio::time::{Instant, sleep_until, timeout_at};
use tracing::{debug, info, warn};

/// This client's own identity; it does not impersonate an ASIC family.
pub const CLIENT_IDENTITY: &str = concat!("miner-agent/", env!("CARGO_PKG_VERSION"));
/// The Bridge's float-difficulty scale (`diff_to_target_standard`).
const SCALE: u128 = 1_000_000_000_000_000_000;
const BATCH: u64 = 4_096;
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(15);
// The bundled Bridge sends decimal u64 IDs (at most 20 bytes). Allow short opaque IDs too.
const MAX_JOB_ID_BYTES: usize = 128;
const MAX_PENDING_SUBMISSIONS: usize = 64;
// Leave time for the Bridge to submit a block to its node and reconcile a lost node reply.
const SUBMISSION_TIMEOUT: Duration = Duration::from_secs(60);
const SUBMISSION_TIMEOUT_REASON: &str = "the Bridge did not answer a submission in time";
const FIXTURE_LABEL: &str = "network-valid fixture block through the node-template oracle: not a CPU share at ASIC \
                             difficulty, not physical-device qualification, not a mature or spendable reward";

/// The Bridge's standard maximum target, 2^224 - 1.
pub fn bridge_max_target() -> Uint256 {
    Uint256::MAX >> 32
}

/// The Bridge's difficulty-to-target conversion: (2^224 - 1) * 1e18 / trunc(difficulty * 1e18).
/// Non-positive, NaN or vanishing difficulties give the maximum target, as in the Bridge. A target above
/// 2^256 - 1 accepts every hash there, so it is clamped to `Uint256::MAX` here.
pub fn bridge_difficulty_to_target(difficulty: f64) -> Uint256 {
    let max = bridge_max_target();
    if difficulty.is_nan() || difficulty <= 0.0 {
        return max;
    }
    let scaled = (difficulty * SCALE as f64) as u128;
    if scaled == 0 {
        return max;
    }
    let target = Uint320::from(max) * Uint320::from_u128(SCALE) / Uint320::from_u128(scaled);
    Uint256::try_from(target).unwrap_or(Uint256::MAX)
}

/// The session nonce prefix: the extranonce occupies the nonce's high bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NoncePrefix {
    value: u64,
    bytes: u32,
}

impl NoncePrefix {
    pub fn parse(hex: &str) -> anyhow::Result<Self> {
        ensure!(
            hex.len().is_multiple_of(2) && hex.len() <= 14 && hex.bytes().all(|b| b.is_ascii_hexdigit()),
            "extranonce {hex:?} is not at most 7 whole hex bytes"
        );
        if hex.is_empty() {
            return Ok(Self::default());
        }
        Ok(Self { value: u64::from_str_radix(hex, 16)?, bytes: hex.len() as u32 / 2 })
    }

    fn suffix_bits(self) -> u32 {
        64 - 8 * self.bytes
    }

    fn suffix_mask(self) -> u64 {
        if self.bytes == 0 { u64::MAX } else { (1u64 << self.suffix_bits()) - 1 }
    }

    /// The full nonce the Bridge validates for this session's search counter.
    pub fn apply(self, counter: u64) -> u64 {
        if self.bytes == 0 { counter } else { (self.value << self.suffix_bits()) | (counter & self.suffix_mask()) }
    }

    /// The submitted nonce: the suffix only, at the width the Bridge pads before it prepends the extranonce.
    pub fn submit_hex(self, nonce: u64) -> String {
        let width = (self.suffix_bits() / 4) as usize;
        format!("{:0width$x}", nonce & self.suffix_mask())
    }

    pub fn hex(self) -> String {
        if self.bytes == 0 { String::new() } else { format!("{:0width$x}", self.value, width = 2 * self.bytes as usize) }
    }
}

/// A Bridge job in the generic layout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BridgeJob {
    pub job_id: Arc<str>,
    pub pre_pow_hash: Hash,
    pub timestamp: u64,
}

/// Parse `[job_id, [u64; 4], timestamp]` losslessly: integers only, no float coercion.
pub fn parse_notify(params: &[Value]) -> anyhow::Result<BridgeJob> {
    ensure!(params.len() == 3, "expected [job_id, [u64; 4], timestamp], got {} params", params.len());
    let job_id = match &params[0] {
        Value::String(id) if !id.is_empty() => {
            ensure!(id.len() <= MAX_JOB_ID_BYTES, "job id exceeds {MAX_JOB_ID_BYTES} bytes");
            Arc::from(id.as_str())
        }
        Value::Number(id) if id.is_u64() => Arc::from(id.to_string()),
        _ => bail!("job id is not a nonempty string or unsigned integer"),
    };
    let words = params[1].as_array().filter(|w| w.len() == 4).context("pre-PoW hash is not an array of four words")?;
    let mut bytes = [0u8; 32];
    for (i, word) in words.iter().enumerate() {
        let word = word.as_u64().with_context(|| format!("pre-PoW hash word {i} ({word}) is not an exact u64"))?;
        bytes[i * 8..(i + 1) * 8].copy_from_slice(&word.to_le_bytes());
    }
    // An all-zero pre-PoW hash seeds xoshiro256++ with its all-zero fixed point: the matrix generator would never reach
    // full rank and the session would stall in it (review 4907402011). No real header hashes to zero.
    ensure!(bytes != [0u8; 32], "pre-PoW hash is all zero; no full-rank PoW matrix exists for it");
    let timestamp = params[2].as_u64().with_context(|| format!("timestamp {} is not an exact u64", params[2]))?;
    Ok(BridgeJob { job_id, pre_pow_hash: Hash::from_bytes(bytes), timestamp })
}

/// The subscribe reply. The generic reply `[true, "EthereumStratum/1.0.0"]` carries no extranonce (it follows in
/// `mining.set_extranonce`); only the `[null, extranonce, size]` form carries one. Its second field is never
/// mistaken for an extranonce.
pub fn subscribe_prefix(result: &Value) -> anyhow::Result<Option<NoncePrefix>> {
    match result.as_array().map(Vec::as_slice) {
        Some([Value::Bool(true), ..]) => Ok(None),
        Some([Value::Null, Value::String(extranonce), ..]) => NoncePrefix::parse(extranonce).map(Some),
        _ => bail!("unexpected subscribe result {result}"),
    }
}

/// `mining.set_extranonce` params: `[extranonce]` or `[extranonce, extranonce2_size]`.
pub fn set_extranonce_prefix(params: &[Value]) -> anyhow::Result<NoncePrefix> {
    let hex = params.first().and_then(Value::as_str).context("set_extranonce without an extranonce string")?;
    let prefix = NoncePrefix::parse(hex)?;
    if let Some(size) = params.get(1) {
        ensure!(size.as_u64() == Some(8 - u64::from(prefix.bytes)), "extranonce2 size {size} does not match {hex:?}");
    }
    Ok(prefix)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Accepted,
    Rejected(String),
}

/// Accepted only as `result: true` without an error.
pub fn submit_outcome(frame: &Value) -> Outcome {
    let error = frame.get("error").filter(|e| !e.is_null());
    match (frame.get("result"), error) {
        (Some(Value::Bool(true)), None) => Outcome::Accepted,
        (result, Some(error)) => Outcome::Rejected(format!("error {error}, result {}", result.unwrap_or(&Value::Null))),
        (result, None) => Outcome::Rejected(format!("result {}", result.unwrap_or(&Value::Null))),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Submitted {
    pub job_id: Arc<str>,
    pub nonce: u64,
    pub network_valid: bool,
    pub block_hash: Option<Hash>,
}

/// Per-session request IDs and the submissions still waiting for their response.
#[derive(Debug, Default)]
pub struct Correlator {
    last_id: u64,
    pending: BTreeMap<u64, (Instant, Submitted)>,
}

impl Correlator {
    pub fn request_id(&mut self) -> u64 {
        self.last_id += 1;
        self.last_id
    }

    fn submit(&mut self, id: u64, deadline: Instant, submitted: Submitted) {
        debug_assert!(self.has_capacity());
        self.pending.insert(id, (deadline, submitted));
    }

    fn has_capacity(&self) -> bool {
        self.pending.len() < MAX_PENDING_SUBMISSIONS
    }

    fn deadline(&self) -> Option<Instant> {
        // Request IDs and deadlines both increase in send order, even when replies arrive out of order.
        self.pending.first_key_value().map(|(_, (deadline, _))| *deadline)
    }

    /// The response for a pending submission; unknown, repeated or non-submit IDs resolve nothing.
    pub fn resolve(&mut self, frame: &Value) -> Option<(u64, Submitted, Outcome)> {
        let id = frame.get("id")?.as_u64()?;
        let (_, submitted) = self.pending.remove(&id)?;
        Some((id, submitted, submit_outcome(frame)))
    }

    pub fn unanswered(&self) -> usize {
        self.pending.len()
    }
}

/// The client's PoW for a Bridge job: consensus kHeavyHash over the notified hash and timestamp.
pub fn pow_value(hasher: &PowHash, matrix: &Matrix, nonce: u64) -> Uint256 {
    let hash = matrix.heavy_hash(hasher.clone().finalize_with_nonce(nonce));
    Uint256::from_le_bytes(hash.as_bytes())
}

/// The node template that reproduces a job's pre-PoW hash, and its consensus target.
struct OracleTemplate {
    header: Header,
    target: Uint256,
}

struct Work {
    job: BridgeJob,
    matrix: Matrix,
    hasher: PowHash,
    network: Option<OracleTemplate>,
    counter: u64,
    paused: bool,
}

impl Work {
    fn new(job: BridgeJob) -> Self {
        let matrix = Matrix::generate(job.pre_pow_hash);
        let hasher = PowHash::new(job.pre_pow_hash, job.timestamp);
        Self { job, matrix, hasher, network: None, counter: rand::random(), paused: false }
    }

    fn search(&mut self, prefix: NoncePrefix, target: Uint256, stats: &MiningStats) -> Option<(u64, Uint256)> {
        let mut checked = 0;
        let mut found = None;
        while checked < BATCH {
            let nonce = prefix.apply(self.counter);
            self.counter = self.counter.wrapping_add(1);
            checked += 1;
            let pow = pow_value(&self.hasher, &self.matrix, nonce);
            if pow <= target {
                found = Some((nonce, pow));
                break;
            }
        }
        stats.hashes_computed.fetch_add(checked, Ordering::Relaxed);
        found
    }
}

/// Test fixture only: a verified node connection that recognizes the Bridge's job by reproducing its template.
struct NodeOracle {
    url: String,
    payout: Address,
    extra_data: RpcExtraData,
    client: Option<GrpcClient>,
}

impl NodeOracle {
    async fn client(&mut self) -> anyhow::Result<&GrpcClient> {
        if self.client.is_none() {
            self.client = Some(connect_verified(&self.url, &self.payout).await?);
        }
        Ok(self.client.as_ref().expect("connected above"))
    }

    async fn reset(&mut self) {
        if let Some(client) = self.client.take() {
            let _ = client.disconnect().await;
        }
    }

    async fn match_job(&mut self, job: &BridgeJob) -> anyhow::Result<Option<OracleTemplate>> {
        for attempt in 1..=3u64 {
            let (payout, extra_data) = (self.payout.clone(), self.extra_data.clone());
            let template = match self.client().await?.get_block_template(payout, extra_data).await {
                Ok(template) => template,
                Err(error) => {
                    self.reset().await;
                    return Err(error.into());
                }
            };
            let header: Header = template.block.header.try_into()?;
            if hash_override_nonce_time(&header, 0, 0) == job.pre_pow_hash {
                return Ok(Some(OracleTemplate { target: Uint256::from_compact_target_bits(header.bits), header }));
            }
            tokio::time::sleep(Duration::from_millis(100 * attempt)).await;
        }
        Ok(None)
    }

    async fn node_has_block(&mut self, hash: Hash) -> anyhow::Result<bool> {
        let found = self.client().await?.get_block(hash, false).await;
        Ok(found.is_ok_and(|block| block.header.hash == hash))
    }
}

#[derive(Debug, Default)]
pub struct BridgeCounters {
    pub sessions: AtomicU64,
    pub submitted: AtomicU64,
    pub accepted: AtomicU64,
    pub rejected: AtomicU64,
    pub unanswered: AtomicU64,
}

async fn wait_for_deadline(deadline: Option<Instant>) {
    match deadline {
        Some(deadline) => sleep_until(deadline).await,
        None => pending().await,
    }
}

fn evidence(session: u64, event: &str, mut fields: Value) {
    fields["bridge_event"] = json!(event);
    fields["session"] = json!(session);
    println!("{fields}");
}

struct AbortOnDrop(tokio::task::JoinHandle<()>);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

async fn read_frames(reader: OwnedReadHalf, tx: mpsc::UnboundedSender<Value>) {
    let mut lines = BufReader::new(reader).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        if line.trim().is_empty() {
            continue;
        }
        match serde_json::from_str::<Value>(&line) {
            Ok(frame) => {
                if tx.send(frame).is_err() {
                    break;
                }
            }
            Err(error) => warn!("Unparseable frame from the Bridge: {error}"),
        }
    }
}

async fn send(writer: &mut OwnedWriteHalf, id: u64, method: &str, params: Value) -> anyhow::Result<()> {
    let line = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string() + "\n";
    writer.write_all(line.as_bytes()).await.with_context(|| format!("sending {method}"))
}

enum Followup {
    NewJob,
    BlockAccepted(Hash),
}

/// One connection's state. Nothing here outlives the connection.
struct Session {
    id: u64,
    prefix: NoncePrefix,
    share_target: Uint256,
    correlator: Correlator,
    backlog: VecDeque<Value>,
    work: Option<Work>,
}

impl Session {
    fn new(id: u64) -> Self {
        Self {
            id,
            prefix: NoncePrefix::default(),
            share_target: bridge_difficulty_to_target(1.0),
            correlator: Correlator::default(),
            backlog: VecDeque::new(),
            work: None,
        }
    }

    async fn await_reply(&mut self, rx: &mut mpsc::UnboundedReceiver<Value>, id: u64) -> anyhow::Result<Value> {
        let reply = tokio::time::timeout(HANDSHAKE_TIMEOUT, async {
            while let Some(frame) = rx.recv().await {
                if frame.get("method").is_none() && frame.get("id").and_then(Value::as_u64) == Some(id) {
                    return Some(frame);
                }
                self.backlog.push_back(frame);
            }
            None
        })
        .await
        .context("the Bridge did not answer the handshake in time")?;
        reply.context("the Bridge closed the connection during the handshake")
    }

    fn handle(&mut self, frame: Value, counters: &BridgeCounters, stats: &MiningStats) -> Option<Followup> {
        let params = frame.get("params").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
        match frame.get("method").and_then(Value::as_str) {
            Some("mining.set_extranonce") => match set_extranonce_prefix(params) {
                Ok(prefix) => {
                    self.prefix = prefix;
                    evidence(self.id, "extranonce", json!({"nonce_prefix": prefix.hex()}));
                }
                Err(error) => warn!("Ignoring set_extranonce: {error:#}"),
            },
            Some("mining.set_difficulty") => match params.first().and_then(Value::as_f64) {
                Some(difficulty) => {
                    self.share_target = bridge_difficulty_to_target(difficulty);
                    info!("Bridge difficulty {difficulty}");
                }
                None => warn!("Ignoring set_difficulty {params:?}"),
            },
            Some("mining.notify") => match parse_notify(params) {
                // The newest job replaces the current one at the next batch boundary; it is never dropped.
                Ok(job) => {
                    debug!("New Bridge job {}", job.job_id);
                    self.work = Some(Work::new(job));
                    return Some(Followup::NewJob);
                }
                Err(error) => warn!("Ignoring a notify outside the Bridge's generic layout: {error:#}"),
            },
            Some(other) => debug!("Ignoring {other}"),
            None => match self.correlator.resolve(&frame) {
                Some((request, submitted, outcome)) => {
                    let accepted = outcome == Outcome::Accepted;
                    let reason = match &outcome {
                        Outcome::Accepted => Value::Null,
                        Outcome::Rejected(reason) => json!(reason),
                    };
                    if accepted {
                        counters.accepted.fetch_add(1, Ordering::AcqRel);
                        stats.blocks_found.fetch_add(1, Ordering::AcqRel);
                    } else {
                        counters.rejected.fetch_add(1, Ordering::AcqRel);
                    }
                    evidence(
                        self.id,
                        "response",
                        json!({"request_id": request, "job_id": submitted.job_id.as_ref(), "nonce": format!("{:016x}", submitted.nonce),
                               "accepted": accepted, "reason": reason, "network_valid": submitted.network_valid,
                               "block_hash": submitted.block_hash.map(|h| h.to_string())}),
                    );
                    if let (true, Some(hash)) = (accepted, submitted.block_hash) {
                        return Some(Followup::BlockAccepted(hash));
                    }
                }
                None => debug!("Response matches no pending submission: {frame}"),
            },
        }
        None
    }
}

pub struct BridgeMiner {
    config: Config,
    stats: Arc<MiningStats>,
    counters: Arc<BridgeCounters>,
    should_stop: Arc<AtomicBool>,
    stop_notify: Notify,
    reconnect_delay: Duration,
}

impl BridgeMiner {
    pub fn new(config: Config) -> Self {
        Self {
            config,
            stats: Arc::new(MiningStats::new()),
            counters: Arc::new(BridgeCounters::default()),
            should_stop: Arc::new(AtomicBool::new(false)),
            stop_notify: Notify::new(),
            reconnect_delay: Duration::from_secs(2),
        }
    }

    pub fn stats_arc(&self) -> Arc<MiningStats> {
        self.stats.clone()
    }

    pub fn stop(&self) {
        self.should_stop.store(true, Ordering::Release);
        self.stop_notify.notify_one();
    }

    fn stopped(&self) -> bool {
        self.should_stop.load(Ordering::Acquire)
    }

    fn identity(&self) -> String {
        format!("{}.{}", self.config.payout_address, self.config.stratum_worker)
    }

    async fn wait_or_stop(&self, delay: Duration) {
        if !self.stopped() {
            tokio::select! {
                _ = tokio::time::sleep(delay) => {}
                _ = self.stop_notify.notified() => {}
            }
        }
    }

    pub async fn run(&self) -> anyhow::Result<()> {
        let mut oracle = match &self.config.bridge_node_oracle {
            Some(url) => Some(NodeOracle {
                url: url.clone(),
                payout: crate::payout::mining_payout(&self.config.payout_address)?,
                extra_data: self.config.extra_data.as_bytes().to_vec(),
                client: None,
            }),
            None => None,
        };
        info!("Bridge mode as {} ({})", self.identity(), CLIENT_IDENTITY);
        while !self.stopped() {
            let session = self.counters.sessions.fetch_add(1, Ordering::AcqRel) + 1;
            match self.session(session, oracle.as_mut()).await {
                Err(error) if error.is::<IdentityMismatch>() => return Err(error),
                Err(error) => {
                    warn!("Bridge session {session} ended: {error:#}");
                    evidence(session, "session_end", json!({"reason": format!("{error:#}")}));
                }
                Ok(()) => {}
            }
            self.wait_or_stop(self.reconnect_delay).await;
        }
        if let Some(oracle) = oracle.as_mut() {
            oracle.reset().await;
        }
        Ok(())
    }

    async fn session(&self, id: u64, mut oracle: Option<&mut NodeOracle>) -> anyhow::Result<()> {
        let endpoints = self.config.bridge_endpoints()?;
        let stream =
            TcpStream::connect(endpoints.as_slice()).await.with_context(|| format!("connecting to {}", self.config.stratum_url))?;
        let (reader, mut writer) = stream.into_split();
        let (tx, mut rx) = mpsc::unbounded_channel();
        let _reader = AbortOnDrop(tokio::spawn(read_frames(reader, tx)));
        let identity = self.identity();
        let mut session = Session::new(id);

        let request = session.correlator.request_id();
        send(&mut writer, request, "mining.subscribe", json!([CLIENT_IDENTITY])).await?;
        let reply = session.await_reply(&mut rx, request).await?;
        ensure!(reply.get("error").is_none_or(Value::is_null), "the Bridge refused subscribe: {reply}");
        if let Some(prefix) = subscribe_prefix(reply.get("result").unwrap_or(&Value::Null))? {
            session.prefix = prefix;
        }
        let request = session.correlator.request_id();
        send(&mut writer, request, "mining.authorize", json!([identity, "x"])).await?;
        let reply = session.await_reply(&mut rx, request).await?;
        ensure!(submit_outcome(&reply) == Outcome::Accepted, "the Bridge refused to authorize {identity}: {reply}");
        info!("Bridge session {id}: authorized as {identity}");
        evidence(id, "authorized", json!({"identity": identity, "client": CLIENT_IDENTITY}));

        let mut next_batch = Instant::now();
        loop {
            if self.stopped() {
                return Ok(());
            }
            // Apply everything the Bridge sent, in order, before the next batch.
            let deadline = loop {
                let deadline = session.correlator.deadline();
                if deadline.is_some_and(|deadline| Instant::now() >= deadline) {
                    self.close(session, SUBMISSION_TIMEOUT_REASON);
                    return Ok(());
                }
                let frame = match session.backlog.pop_front() {
                    Some(frame) => frame,
                    None => match rx.try_recv() {
                        Ok(frame) => frame,
                        Err(TryRecvError::Empty) => break deadline,
                        Err(TryRecvError::Disconnected) => {
                            self.close(session, "the Bridge closed the connection");
                            return Ok(());
                        }
                    },
                };
                let followup = session.handle(frame, &self.counters, &self.stats);
                let deadline = session.correlator.deadline();
                let finished = tokio::select! {
                    result = async {
                        match followup {
                            Some(Followup::NewJob) => {
                                if let (Some(oracle), Some(work)) = (oracle.as_deref_mut(), session.work.as_mut()) {
                                    let matched = match oracle.match_job(&work.job).await {
                                        Ok(matched) => matched,
                                        Err(error) if error.is::<IdentityMismatch>() => return Err(error),
                                        Err(error) => {
                                            warn!("Node oracle unavailable: {error:#}");
                                            None
                                        }
                                    };
                                    evidence(
                                        id,
                                        "job",
                                        json!({"job_id": work.job.job_id.as_ref(), "oracle_match": matched.is_some(),
                                               "network_bits": matched.as_ref().map(|m| format!("{:08x}", m.header.bits))}),
                                    );
                                    work.network = matched;
                                }
                            }
                            Some(Followup::BlockAccepted(hash)) => {
                                if let Some(oracle) = oracle.as_deref_mut() {
                                    let present = oracle.node_has_block(hash).await;
                                    evidence(
                                        id,
                                        "node_block",
                                        json!({"block_hash": hash.to_string(), "node_has_block": present.as_ref().ok(),
                                               "error": present.as_ref().err().map(|e| format!("{e:#}")), "label": FIXTURE_LABEL}),
                                    );
                                }
                            }
                            None => {}
                        }
                        Ok::<_, anyhow::Error>(())
                    } => { result?; true }
                    _ = wait_for_deadline(deadline) => false,
                };
                if !finished {
                    self.close(session, SUBMISSION_TIMEOUT_REASON);
                    return Ok(());
                }
            };

            // Keep processing the socket when the submission window is full or mining is rate limited.
            let ready = session.correlator.has_capacity() && session.work.as_ref().is_some_and(|work| !work.paused);
            if !ready || Instant::now() < next_batch {
                tokio::select! {
                    frame = rx.recv() => match frame {
                        Some(frame) => session.backlog.push_back(frame),
                        None => {
                            self.close(session, "the Bridge closed the connection");
                            return Ok(());
                        }
                    },
                    _ = sleep_until(next_batch), if ready => {}
                    _ = wait_for_deadline(deadline) => {
                        self.close(session, SUBMISSION_TIMEOUT_REASON);
                        return Ok(());
                    }
                    _ = self.stop_notify.notified() => {}
                }
                continue;
            }
            let share_target = session.share_target;
            let prefix = session.prefix;
            let work = session.work.as_mut().expect("ready work");
            let network_target = work.network.as_ref().map(|network| network.target);
            let target = network_target.map_or(share_target, |network| network.max(share_target));
            let found = work.search(prefix, target, &self.stats);
            tokio::task::yield_now().await;
            let Some((nonce, pow)) = found else { continue };

            let network_valid = network_target.is_some_and(|network| pow <= network);
            let block_hash = work
                .network
                .as_ref()
                .filter(|_| network_valid)
                .map(|n| hash_override_nonce_time(&n.header, nonce, work.job.timestamp));
            let job_id = work.job.job_id.clone();
            // A network-valid block ends this job: the Bridge's next template follows it.
            work.paused = network_valid;
            let submitted = Submitted { job_id: job_id.clone(), nonce, network_valid, block_hash };
            let request = session.correlator.request_id();
            let reply_deadline = Instant::now() + SUBMISSION_TIMEOUT;
            let send_deadline = deadline.unwrap_or(reply_deadline);
            if Instant::now() >= send_deadline {
                self.close(session, SUBMISSION_TIMEOUT_REASON);
                return Ok(());
            }
            let params = json!([identity, job_id.as_ref(), prefix.submit_hex(nonce)]);
            match timeout_at(send_deadline, send(&mut writer, request, "mining.submit", params)).await {
                Ok(Ok(())) => session.correlator.submit(request, reply_deadline, submitted),
                Ok(Err(error)) => {
                    self.close(session, &format!("{error:#}"));
                    return Ok(());
                }
                Err(_) => {
                    self.close(session, "timed out while sending a Bridge submission");
                    return Ok(());
                }
            }
            self.counters.submitted.fetch_add(1, Ordering::AcqRel);
            evidence(
                id,
                "submit",
                json!({"request_id": request, "job_id": job_id.as_ref(), "nonce": format!("{nonce:016x}"),
                       "submitted_nonce": prefix.submit_hex(nonce), "nonce_prefix": prefix.hex(),
                       "network_valid": network_valid, "block_hash": block_hash.map(|h| h.to_string()),
                       "note": "candidate only; acceptance is the response to this request id"}),
            );
            if let Some(bps) = self.config.target_bps {
                next_batch = Instant::now() + Duration::from_secs_f64(1.0 / bps.clamp(0.001, 1000.0));
            }
        }
    }

    /// The connection ended: its work is dropped with it and its unanswered submissions are counted, never resolved later.
    fn close(&self, session: Session, reason: &str) {
        let unanswered = session.correlator.unanswered();
        self.counters.unanswered.fetch_add(unanswered as u64, Ordering::AcqRel);
        warn!("Bridge session {} ended: {reason}; {unanswered} submissions unanswered", session.id);
        evidence(session.id, "session_end", json!({"reason": reason, "unanswered": unanswered}));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;
    use kaspa_addresses::{Prefix, Version};
    use kaspa_consensus_core::config::genesis::pq_devnet_genesis;
    use tokio::io::Lines;
    use tokio::net::TcpListener;
    use tokio::time::timeout;

    /// How the Bridge turns the submitted nonce into the validated one (share_handler.rs, extranonce branch).
    fn bridge_final_nonce(extranonce: &str, submitted: &str) -> u64 {
        let width = 16 - extranonce.len();
        let full = if !extranonce.is_empty() && submitted.len() <= width {
            format!("{extranonce}{submitted:0>width$}")
        } else {
            submitted.to_string()
        };
        u64::from_str_radix(&full, 16).unwrap()
    }

    fn hash_words(hash: &Hash) -> Vec<u64> {
        let bytes = hash.as_bytes();
        (0..4).map(|i| u64::from_le_bytes(bytes[i * 8..(i + 1) * 8].try_into().unwrap())).collect()
    }

    /// The Bridge's job words for a header (hasher.rs generate_job_header).
    fn bridge_words(header: &Header) -> Vec<u64> {
        let pre_pow_hash = hash_override_nonce_time(header, 0, 0);
        hash_words(&pre_pow_hash)
    }

    fn fixture_header(timestamp: u64) -> Header {
        let mut header = Header::from(&pq_devnet_genesis());
        header.timestamp = timestamp;
        header.finalize();
        header
    }

    #[test]
    fn nonce_prefix_matches_the_bridge_reconstruction() {
        let prefix = NoncePrefix::parse("00ab").unwrap();
        for counter in [0, 1, 0x1234_5678_9abc, u64::MAX] {
            let nonce = prefix.apply(counter);
            assert_eq!(nonce >> 48, 0x00ab);
            assert_eq!(nonce & 0xffff_ffff_ffff, counter & 0xffff_ffff_ffff);
            let submitted = prefix.submit_hex(nonce);
            assert_eq!(submitted.len(), 12);
            assert_eq!(bridge_final_nonce("00ab", &submitted), nonce, "the Bridge must validate the nonce that was hashed");
        }
        let none = NoncePrefix::parse("").unwrap();
        assert_eq!(none.apply(u64::MAX), u64::MAX);
        assert_eq!(none.submit_hex(7), "0000000000000007");
        assert_eq!(bridge_final_nonce("", &none.submit_hex(7)), 7);
        let wide = NoncePrefix::parse("01020304050607").unwrap();
        assert_eq!(wide.apply(0x1ff), 0x0102_0304_0506_07ff);
        assert_eq!(bridge_final_nonce("01020304050607", &wide.submit_hex(wide.apply(0x1ff))), 0x0102_0304_0506_07ff);
        for bad in ["abc", "+0ab", "zz", "0102030405060708"] {
            assert!(NoncePrefix::parse(bad).is_err(), "accepted {bad:?}");
        }
    }

    #[test]
    fn subscribe_reply_and_set_extranonce_are_separate() {
        let generic = json!([true, "EthereumStratum/1.0.0"]);
        assert_eq!(subscribe_prefix(&generic).unwrap(), None, "the protocol name is not an extranonce");
        assert_eq!(subscribe_prefix(&json!([null, "00ab", 6])).unwrap(), Some(NoncePrefix::parse("00ab").unwrap()));
        assert!(subscribe_prefix(&json!(["sub", "00ab"])).is_err());
        assert_eq!(set_extranonce_prefix(&[json!("00cd")]).unwrap(), NoncePrefix::parse("00cd").unwrap());
        assert_eq!(set_extranonce_prefix(&[json!("00cd"), json!(6)]).unwrap(), NoncePrefix::parse("00cd").unwrap());
        assert!(set_extranonce_prefix(&[json!("00cd"), json!(4)]).is_err());
        assert!(set_extranonce_prefix(&[json!(205)]).is_err());
    }

    #[test]
    fn notify_hash_words_and_timestamp_are_lossless() {
        // Beyond 2^53, a float round trip would change both the words and the timestamp.
        let header = fixture_header((1 << 60) + 12_345);
        let words = bridge_words(&header);
        let wire = json!({"method": "mining.notify", "params": ["17", words, header.timestamp]}).to_string();
        let frame: Value = serde_json::from_str(&wire).unwrap();
        let job = parse_notify(frame["params"].as_array().unwrap()).unwrap();
        assert_eq!(
            job,
            BridgeJob { job_id: "17".into(), pre_pow_hash: hash_override_nonce_time(&header, 0, 0), timestamp: header.timestamp }
        );

        // The client's PoW over the parsed job equals consensus PoW for the header.
        let state = kaspa_pow::State::new(&header);
        let work = Work::new(job);
        for nonce in [0, 1, 0x00ab_0000_0000_0001, u64::MAX] {
            assert_eq!(pow_value(&work.hasher, &work.matrix, nonce), state.calculate_pow(nonce));
        }

        let extreme = [u64::MAX, 1 << 63, 0, 42];
        let frame: Value = serde_json::from_str(&json!(["x", extreme, u64::MAX]).to_string()).unwrap();
        let job = parse_notify(frame.as_array().unwrap()).unwrap();
        let rebuilt: Vec<u64> = hash_words(&job.pre_pow_hash);
        assert_eq!((rebuilt.as_slice(), job.timestamp), (extreme.as_slice(), u64::MAX));

        for bad in [
            json!(["1", [1.0e19, 0, 0, 0], 5]),
            json!(["1", [1, 2, 3], 5]),
            json!(["1", [1, 2, 3, -4], 5]),
            json!(["1", [1, 2, 3, 4], 5.5]),
            json!(["1", [0, 0, 0, 0], 5]),
            json!(["1", [1, 2, 3, 4], "5"]),
            json!(["1", "00".repeat(40)]),
            json!(["1", "ab".repeat(32), "5", "00", true]),
        ] {
            assert!(parse_notify(bad.as_array().unwrap()).is_err(), "accepted {bad}");
        }
    }

    #[test]
    fn notify_bounds_job_id_bytes_and_preserves_unsigned_ids() {
        let parse_id = |id| parse_notify(&[id, json!([1, 2, 3, 4]), json!(5)]).map(|job| job.job_id);
        let max = "é".repeat(MAX_JOB_ID_BYTES / 2);
        assert_eq!(&*parse_id(json!(max)).unwrap(), max.as_str());
        assert!(parse_id(json!(max + "x")).is_err());
        assert_eq!(&*parse_id(json!(u64::MAX)).unwrap(), u64::MAX.to_string().as_str());
    }

    #[test]
    fn a_matching_reply_reopens_the_submission_window() {
        let mut correlator = Correlator::default();
        let deadline = Instant::now() + SUBMISSION_TIMEOUT;
        for nonce in 0..MAX_PENDING_SUBMISSIONS as u64 {
            assert!(correlator.has_capacity());
            let id = correlator.request_id();
            correlator.submit(id, deadline, Submitted { job_id: "job".into(), nonce, network_valid: false, block_hash: None });
        }
        assert!(!correlator.has_capacity());
        assert!(correlator.resolve(&json!({"id": MAX_PENDING_SUBMISSIONS + 1, "result": true})).is_none());
        assert!(!correlator.has_capacity());
        assert!(correlator.resolve(&json!({"id": MAX_PENDING_SUBMISSIONS, "result": false})).is_some());
        assert!(correlator.has_capacity());
        assert_eq!(correlator.deadline(), Some(deadline));
    }

    #[test]
    fn bridge_target_has_the_2_224_base_and_differs_from_the_pool_test_base() {
        let max = bridge_max_target();
        assert_eq!(max, (Uint256::from_u64(1) << 224) - Uint256::from_u64(1));
        assert_eq!(bridge_difficulty_to_target(1.0), max);
        // floor((2^224 - 1) / 4096) = 2^212 - 1
        assert_eq!(bridge_difficulty_to_target(4096.0), (Uint256::from_u64(1) << 212) - Uint256::from_u64(1));
        assert_eq!(bridge_difficulty_to_target(0.5), (Uint256::from_u64(1) << 225) - Uint256::from_u64(2));
        for degenerate in [0.0, -1.0, f64::NAN, 1e-30] {
            assert_eq!(bridge_difficulty_to_target(degenerate), max, "{degenerate}");
        }
        assert_eq!(bridge_difficulty_to_target(1e-10), Uint256::MAX, "above 2^256 every hash passes");
        // The Services pool client's test base is 2^256 - 1: 2^32 times easier at the same difficulty.
        let pool = Uint256::MAX / Uint256::from_u64(4096);
        assert_eq!(pool >> 32, bridge_difficulty_to_target(4096.0));
        assert_ne!(pool, bridge_difficulty_to_target(4096.0));
    }

    #[test]
    fn submit_responses_are_correlated_by_request_id() {
        let mut correlator = Correlator::default();
        let subscribe = correlator.request_id();
        let submitted = |job: &str, nonce| Submitted { job_id: job.into(), nonce, network_valid: false, block_hash: None };
        let now = Instant::now();
        let a = correlator.request_id();
        correlator.submit(a, now, submitted("1", 10));
        let b = correlator.request_id();
        correlator.submit(b, now + Duration::from_secs(1), submitted("1", 11));
        assert!(subscribe < a && a < b);
        assert!(correlator.resolve(&json!({"id": subscribe, "result": true})).is_none(), "not a submission");
        assert!(correlator.resolve(&json!({"id": 999, "result": true})).is_none(), "unknown id");
        assert!(correlator.resolve(&json!({"id": null, "result": true})).is_none());
        // Out of order: b first.
        assert_eq!(correlator.resolve(&json!({"id": b, "result": true})), Some((b, submitted("1", 11), Outcome::Accepted)));
        assert_eq!(correlator.deadline(), Some(now), "a newer reply does not extend the oldest deadline");
        let (id, job, outcome) = correlator.resolve(&json!({"id": a, "error": [23, "Invalid difficulty", null]})).unwrap();
        assert_eq!((id, job.nonce), (a, 10));
        assert!(matches!(outcome, Outcome::Rejected(reason) if reason.contains("Invalid difficulty")));
        assert!(correlator.resolve(&json!({"id": b, "result": true})).is_none(), "a repeated response resolves nothing");
        assert_eq!(correlator.unanswered(), 0);
        assert_eq!(correlator.deadline(), None);
        assert!(matches!(submit_outcome(&json!({"id": 1, "result": false})), Outcome::Rejected(_)));
        assert!(matches!(submit_outcome(&json!({"id": 1, "result": true, "error": [20, "x", null]})), Outcome::Rejected(_)));
    }

    // -- a scripted Bridge over real TCP ------------------------------------------------------

    type Peer = (Lines<BufReader<OwnedReadHalf>>, OwnedWriteHalf);

    async fn read(peer: &mut Peer) -> Value {
        let line = timeout(Duration::from_secs(10), peer.0.next_line()).await.expect("client frame timed out").unwrap().unwrap();
        serde_json::from_str(&line).unwrap()
    }

    async fn write(peer: &mut Peer, frame: Value) {
        peer.1.write_all(format!("{frame}\n").as_bytes()).await.unwrap();
    }

    async fn next_submit(peer: &mut Peer) -> Value {
        loop {
            let frame = read(peer).await;
            if frame["method"] == "mining.submit" {
                return frame;
            }
        }
    }

    fn notification(method: &str, params: Value) -> Value {
        json!({"jsonrpc": "2.0", "id": null, "method": method, "params": params})
    }

    fn notify(job_id: &str, header: &Header) -> Value {
        notification("mining.notify", json!([job_id, bridge_words(header), header.timestamp]))
    }

    async fn handshake(listener: &TcpListener, identity: &str, extranonce: &str, difficulty: f64) -> Peer {
        let (stream, _) = timeout(Duration::from_secs(10), listener.accept()).await.expect("client did not connect").unwrap();
        let (reader, writer) = stream.into_split();
        let mut peer = (BufReader::new(reader).lines(), writer);
        let subscribe = read(&mut peer).await;
        assert_eq!((subscribe["method"].as_str(), &subscribe["params"]), (Some("mining.subscribe"), &json!([CLIENT_IDENTITY])));
        write(&mut peer, json!({"id": subscribe["id"], "result": [true, "EthereumStratum/1.0.0"]})).await;
        let authorize = read(&mut peer).await;
        assert_eq!((authorize["method"].as_str(), &authorize["params"]), (Some("mining.authorize"), &json!([identity, "x"])));
        write(&mut peer, json!({"id": authorize["id"], "result": true})).await;
        write(&mut peer, notification("mining.set_extranonce", json!([extranonce]))).await;
        write(&mut peer, notification("mining.set_difficulty", json!([difficulty]))).await;
        peer
    }

    async fn until(what: &str, condition: impl Fn() -> bool) {
        timeout(Duration::from_secs(10), async {
            while !condition() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .unwrap_or_else(|_| panic!("timed out waiting for {what}"));
    }

    fn submitted_nonce(submit: &Value, extranonce: &str) -> u64 {
        let hex = submit["params"][2].as_str().unwrap();
        assert_eq!(hex.len(), 16 - extranonce.len(), "the Bridge prepends the extranonce to the suffix");
        bridge_final_nonce(extranonce, hex)
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn session_correlates_by_id_keeps_the_next_job_and_drops_stale_work_on_restart() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let payout = Address::try_new(Prefix::PqDevnet, Version::PubKeyMLDSAHash, &[7; 32]).unwrap().to_string();
        let identity = format!("{payout}.rig");
        let config = Config::try_parse_from([
            "miner-agent",
            "--mining-mode",
            "bridge",
            "--stratum-url",
            &format!("localhost:{}", listener.local_addr().unwrap().port()),
            "--payout-address",
            &payout,
            "--stratum-worker",
            "rig",
            "--target-bps",
            "50",
            "--stats-port",
            "0",
        ])
        .unwrap();
        config.validate().unwrap();
        let mut miner = BridgeMiner::new(config);
        miner.reconnect_delay = Duration::from_millis(50);
        let miner = Arc::new(miner);
        let running = tokio::spawn({
            let miner = miner.clone();
            async move { miner.run().await }
        });
        let counters = miner.counters.clone();
        let header = fixture_header(1_700_000_000_123);

        // Session 1: every hash meets the target, so each batch yields a candidate.
        let mut first = handshake(&listener, &identity, "00ab", 1e-10).await;
        write(&mut first, notify("1", &header)).await;
        let a = next_submit(&mut first).await;
        let b = next_submit(&mut first).await;
        for submit in [&a, &b] {
            assert_eq!((&submit["params"][0], &submit["params"][1]), (&json!(identity), &json!("1")));
            assert_eq!(submitted_nonce(submit, "00ab") >> 48, 0x00ab);
        }
        assert_eq!(counters.accepted.load(Ordering::Acquire), 0, "a local candidate is not acceptance");
        write(&mut first, json!({"id": 999_999, "result": true})).await;
        write(&mut first, json!({"id": b["id"], "result": true})).await;
        write(&mut first, json!({"id": a["id"], "error": [23, "Invalid difficulty", null]})).await;
        write(&mut first, json!({"id": b["id"], "result": true})).await;
        until("both responses", || counters.accepted.load(Ordering::Acquire) + counters.rejected.load(Ordering::Acquire) >= 2).await;
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!((counters.accepted.load(Ordering::Acquire), counters.rejected.load(Ordering::Acquire)), (1, 1));
        assert_eq!(miner.stats.blocks_found.load(Ordering::Acquire), 1);
        drop(first); // the Bridge restarts

        // Session 2: the old job is gone; nothing is submitted until this session has a job.
        let mut second = handshake(&listener, &identity, "00cd", 1e-10).await;
        assert!(
            timeout(Duration::from_millis(500), next_submit(&mut second)).await.is_err(),
            "stale work was submitted after restart"
        );
        assert_eq!(counters.sessions.load(Ordering::Acquire), 2);
        // Job 2 is unreachable; job 3 arrives while it is being mined and must be the next work, not dropped.
        write(&mut second, notification("mining.set_difficulty", json!([1e30]))).await;
        write(&mut second, notify("2", &header)).await;
        tokio::time::sleep(Duration::from_millis(200)).await;
        write(&mut second, notify("3", &fixture_header(header.timestamp + 1))).await;
        write(&mut second, notification("mining.set_difficulty", json!([1e-10]))).await;
        let c = next_submit(&mut second).await;
        assert_eq!(c["params"][1], "3");
        assert_eq!(submitted_nonce(&c, "00cd") >> 48, 0x00cd);
        write(&mut second, json!({"id": c["id"], "result": true})).await;
        until("the new session's acceptance", || counters.accepted.load(Ordering::Acquire) == 2).await;

        miner.stop();
        timeout(Duration::from_secs(5), running).await.expect("stop must end the session").unwrap().unwrap();
        assert!(counters.submitted.load(Ordering::Acquire) >= 3);
    }
}

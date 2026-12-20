use crate::{
    errors::*,
    jsonrpc_event::{JsonRpcEvent, JsonRpcResponse},
    kaspaapi::NODE_STATUS,
    log_colors::LogColors,
    mining_state::{GetMiningState, Job},
    prom::*,
    stratum_context::StratumContext,
};

#[cfg(feature = "rkstratum_cpu_miner")]
use crate::rkstratum_cpu_miner::InternalMinerMetrics;
use kaspa_consensus_core::block::Block;
use kaspa_hashes::Hash;
// kaspa_pow used inline for PoW validation
use num_bigint::BigUint;
use num_traits::{ToPrimitive, Zero};
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde_json::Value;
use std::borrow::Cow;
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tokio::sync::watch;
use tracing::{debug, error, info, warn};

#[allow(dead_code)]
const VAR_DIFF_THREAD_SLEEP: u64 = 10;
#[allow(dead_code)]
const WORK_WINDOW: u64 = 80;
const STATS_PRUNE_INTERVAL: Duration = Duration::from_secs(60);
const STATS_PRINT_INTERVAL: Duration = Duration::from_secs(10);
const BLOCK_CONFIRM_RETRY_DELAY: Duration = Duration::from_secs(2);
const BLOCK_CONFIRM_MAX_ATTEMPTS: usize = 30;

// VarDiff tunables
const VARDIFF_MIN_ELAPSED_SECS: f64 = 30.0;
const VARDIFF_MAX_ELAPSED_SECS_NO_SHARES: f64 = 90.0;
const VARDIFF_MIN_SHARES: f64 = 3.0;
const VARDIFF_LOWER_RATIO: f64 = 0.75; // below this => decrease diff
const VARDIFF_UPPER_RATIO: f64 = 1.25; // above this => increase diff
const VARDIFF_MAX_STEP_UP: f64 = 2.0; // max 2x per adjustment tick
const VARDIFF_MAX_STEP_DOWN: f64 = 0.5; // max -50% per adjustment tick

fn vardiff_pow2_clamp_towards(current: f64, next: f64) -> f64 {
    if !next.is_finite() || next <= 0.0 {
        return 1.0;
    }

    let exp = if next >= current { next.log2().ceil() } else { next.log2().floor() };
    let clamped = 2_f64.powi(exp as i32);
    if clamped < 1.0 { 1.0 } else { clamped }
}

fn vardiff_compute_next_diff(current: f64, shares: f64, elapsed_secs: f64, expected_spm: f64, clamp_pow2: bool) -> Option<f64> {
    if !current.is_finite() || current <= 0.0 {
        return None;
    }
    if !elapsed_secs.is_finite() || elapsed_secs <= 0.0 {
        return None;
    }

    if shares == 0.0 && elapsed_secs >= VARDIFF_MAX_ELAPSED_SECS_NO_SHARES {
        let mut next = current * VARDIFF_MAX_STEP_DOWN;
        if next < 1.0 {
            next = 1.0;
        }
        if clamp_pow2 {
            next = vardiff_pow2_clamp_towards(current, next);
        }
        return if (next - current).abs() > f64::EPSILON { Some(next) } else { None };
    }

    if elapsed_secs < VARDIFF_MIN_ELAPSED_SECS || shares < VARDIFF_MIN_SHARES {
        return None;
    }

    let observed_spm = (shares / elapsed_secs) * 60.0;
    let ratio = observed_spm / expected_spm.max(1.0);
    if !ratio.is_finite() || ratio <= 0.0 {
        return None;
    }
    if ratio > VARDIFF_LOWER_RATIO && ratio < VARDIFF_UPPER_RATIO {
        return None;
    }

    let step = ratio.sqrt().clamp(VARDIFF_MAX_STEP_DOWN, VARDIFF_MAX_STEP_UP);
    let mut next = current * step;
    if next < 1.0 {
        next = 1.0;
    }
    if clamp_pow2 {
        next = vardiff_pow2_clamp_towards(current, next);
    }

    let rel_change = (next - current).abs() / current.max(1.0);
    if rel_change < 0.10 {
        return None;
    }
    if (next - current).abs() > f64::EPSILON { Some(next) } else { None }
}

struct StatsPrinterEntry {
    instance_id: String,
    inst_short: String,
    target_spm: f64,
    start: Instant,
    stats: Arc<Mutex<HashMap<String, WorkStats>>>,
    overall: Arc<WorkStats>,
}

static STATS_PRINTER_REGISTRY: Lazy<Mutex<Vec<StatsPrinterEntry>>> = Lazy::new(|| Mutex::new(Vec::new()));
pub static STATS_PRINTER_STARTED: AtomicBool = AtomicBool::new(false);

#[cfg(feature = "rkstratum_cpu_miner")]
pub static RKSTRATUM_CPU_MINER_METRICS: Lazy<parking_lot::Mutex<Option<Arc<InternalMinerMetrics>>>> =
    Lazy::new(|| parking_lot::Mutex::new(None));

#[cfg(feature = "rkstratum_cpu_miner")]
pub fn set_rkstratum_cpu_miner_metrics(metrics: Arc<InternalMinerMetrics>) {
    *RKSTRATUM_CPU_MINER_METRICS.lock() = Some(metrics);
}

#[derive(Clone)]
pub struct WorkStats {
    pub blocks_found: Arc<Mutex<i64>>,
    pub shares_found: Arc<Mutex<i64>>,
    pub shares_diff: Arc<Mutex<f64>>,
    pub stale_shares: Arc<Mutex<i64>>,
    pub invalid_shares: Arc<Mutex<i64>>,
    pub worker_name: Arc<Mutex<String>>,
    pub start_time: Instant,
    pub last_share: Arc<Mutex<Instant>>,
    pub var_diff_start_time: Arc<Mutex<Option<Instant>>>,
    pub var_diff_shares_found: Arc<Mutex<i64>>,
    pub var_diff_window: Arc<Mutex<usize>>,
    pub min_diff: Arc<Mutex<f64>>,
}

impl WorkStats {
    pub fn new(worker_name: String) -> Self {
        Self {
            blocks_found: Arc::new(Mutex::new(0)),
            shares_found: Arc::new(Mutex::new(0)),
            shares_diff: Arc::new(Mutex::new(0.0)),
            stale_shares: Arc::new(Mutex::new(0)),
            invalid_shares: Arc::new(Mutex::new(0)),
            worker_name: Arc::new(Mutex::new(worker_name)),
            start_time: Instant::now(),
            last_share: Arc::new(Mutex::new(Instant::now())),
            var_diff_start_time: Arc::new(Mutex::new(None)),
            var_diff_shares_found: Arc::new(Mutex::new(0)),
            var_diff_window: Arc::new(Mutex::new(0)),
            min_diff: Arc::new(Mutex::new(0.0)),
        }
    }
}

/// A job may be used only by the authorization generation that requested it.
fn job_matches_authorization(ctx: &StratumContext, job: &Job) -> bool {
    let (address, epoch) = ctx.authorization_snapshot();
    job.matches_authorization(&address, epoch)
}

// The production adapter preserves the explicit SubmitBlockReport reason in
// this prefix. Transport errors do not contain a completed node report.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NodeRejection {
    Invalid,
    TemporarilyUnavailable,
}

fn classify_node_rejection(error: &str) -> Option<NodeRejection> {
    // Never sent (reconnect or identity check failed first): the node has no
    // such block, so a retry must submit again instead of reconciling.
    if error.starts_with(crate::kaspaapi::BLOCK_NOT_SENT) {
        return Some(NodeRejection::TemporarilyUnavailable);
    }
    let report = error.split_once("Block rejected by node:")?.1.trim();
    if report.starts_with("Reject(IsInIBD)") || report.starts_with("Reject(RouteIsFull)") {
        Some(NodeRejection::TemporarilyUnavailable)
    } else {
        // Every explicit rejection is terminal unless the node reports a known
        // temporary refusal. Never store a future reject reason as Unconfirmed.
        Some(NodeRejection::Invalid)
    }
}

/// Only ambiguous transport/local-duplicate outcomes may be reconciled.
/// Fail closed for every explicit node rejection, including a future reason
/// not yet represented in NodeRejection.
fn submit_error_may_have_been_accepted(error: &str) -> bool {
    classify_node_rejection(error).is_none()
}

/// Pool shares use the same inclusive target boundary as consensus PoW.
/// Zero/uninitialized pool difficulty is never a valid acceptance target.
fn meets_pool_share_target(pow: &BigUint, target: &BigUint) -> bool {
    !target.is_zero() && pow <= target
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DuplicateSubmitOutcome {
    InFlight,
    Unconfirmed { actual_hash: Hash, was_duplicate: bool, nonce: u64, blue_score: u64 },
    Accepted,
    Stale,
    Bad,
}

fn worker_stats_key(ctx: &StratumContext) -> String {
    let wallet = ctx.wallet_addr.lock().clone();
    let worker = ctx.effective_worker_name();
    format!("{wallet}|{worker}")
}

fn duplicate_submission_key(wallet: &str, worker: &str, submitted_hash: &Hash) -> String {
    format!("{wallet}|{worker}|{submitted_hash}")
}

fn submitted_block_hash(block: &Block, nonce: u64) -> Hash {
    kaspa_consensus_core::hashing::header::hash_override_nonce_time(&block.header, nonce, block.header.timestamp)
}

struct DuplicateSubmitEntry {
    ts: Instant,
    outcome: DuplicateSubmitOutcome,
}

struct DuplicateSubmitGuard {
    ttl: Duration,
    max_entries: usize,
    entries: HashMap<String, DuplicateSubmitEntry>,
    // Timestamp generations move refreshed outcomes to the tail without O(n) retain.
    order: VecDeque<(String, Instant)>,
}

impl DuplicateSubmitGuard {
    fn new(ttl: Duration, max_entries: usize) -> Self {
        Self { ttl, max_entries, entries: HashMap::new(), order: VecDeque::new() }
    }

    fn prune(&mut self, now: Instant) {
        while let Some((front_key, front_ts)) = self.order.front() {
            let remove_front = match self.entries.get(front_key) {
                Some(entry) if entry.ts == *front_ts => now.duration_since(entry.ts) > self.ttl,
                Some(_) | None => true,
            };
            if !remove_front {
                break;
            }
            let Some((key, timestamp)) = self.order.pop_front() else {
                break;
            };
            if self.entries.get(&key).is_some_and(|entry| entry.ts == timestamp && now.duration_since(entry.ts) > self.ttl) {
                self.entries.remove(&key);
            }
        }
        while self.entries.len() > self.max_entries {
            let Some((key, timestamp)) = self.order.pop_front() else {
                break;
            };
            if self.entries.get(&key).is_some_and(|entry| entry.ts == timestamp) {
                self.entries.remove(&key);
            }
        }
    }

    /// Bound lazy timestamp generations. A refreshed key can sit behind an older
    /// live FIFO entry, so its stale generations cannot be pruned from the front
    /// until that older entry expires. Compact only after the queue exceeds 2x
    /// the live-entry limit; ordinary share submissions remain O(1).
    fn compact_order_if_needed(&mut self) {
        if self.order.len() <= self.max_entries.saturating_mul(2) {
            return;
        }
        self.order.retain(|(key, timestamp)| self.entries.get(key).is_some_and(|entry| entry.ts == *timestamp));
    }

    fn reserve(&mut self, key: String, now: Instant) -> Option<DuplicateSubmitOutcome> {
        self.prune(now);
        self.compact_order_if_needed();
        if let Some(entry) = self.entries.get(&key) {
            return Some(entry.outcome);
        }
        self.entries.insert(key.clone(), DuplicateSubmitEntry { ts: now, outcome: DuplicateSubmitOutcome::InFlight });
        self.order.push_back((key, now));
        self.prune(now);
        self.compact_order_if_needed();
        None
    }

    /// Work accepted through ASIC job fallback belongs to the actual validated
    /// header, not to the incorrectly supplied job ID. Move the in-flight claim
    /// before either block submission or ordinary share accounting.
    fn move_reservation(&mut self, requested: &str, actual: String, now: Instant) -> Option<DuplicateSubmitOutcome> {
        if requested == actual.as_str() {
            return None;
        }
        self.forget(requested);
        self.reserve_or_claim(actual, now)
    }

    /// Claim an uncertain submission atomically, even through a fallback job.
    fn reserve_or_claim(&mut self, key: String, now: Instant) -> Option<DuplicateSubmitOutcome> {
        if let Some(outcome) = self.claim_unconfirmed(&key, now) { Some(outcome) } else { self.reserve(key, now) }
    }

    fn get(&mut self, key: &str, now: Instant) -> Option<DuplicateSubmitOutcome> {
        self.prune(now);
        self.entries.get(key).map(|e| e.outcome)
    }

    /// Atomically reserve reconciliation so concurrent retries cannot both credit
    /// one accepted block. The original outcome is returned to the claimant.
    fn claim_unconfirmed(&mut self, key: &str, now: Instant) -> Option<DuplicateSubmitOutcome> {
        let outcome = self.get(key, now)?;
        if matches!(outcome, DuplicateSubmitOutcome::Unconfirmed { .. }) {
            self.set_outcome(key, now, DuplicateSubmitOutcome::InFlight);
        }
        Some(outcome)
    }

    fn set_outcome(&mut self, key: &str, now: Instant, outcome: DuplicateSubmitOutcome) {
        self.prune(now);
        if let Some(e) = self.entries.get_mut(key) {
            e.ts = now;
            e.outcome = outcome;
            self.order.push_back((key.to_owned(), now));
        }
        self.compact_order_if_needed();
    }

    /// A node-confirmed temporary refusal has no monetary effect; allow retry.
    fn forget(&mut self, key: &str) {
        self.entries.remove(key);
        self.compact_order_if_needed();
    }
}

pub struct ShareHandler {
    #[allow(dead_code)]
    tip_blue_score: Arc<Mutex<u64>>,
    stats: Arc<Mutex<HashMap<String, WorkStats>>>,
    overall: Arc<WorkStats>,
    instance_id: String, // Instance identifier for logging
    duplicate_submit_guard: Arc<Mutex<DuplicateSubmitGuard>>,
}

impl ShareHandler {
    pub fn new(instance_id: String) -> Self {
        Self {
            tip_blue_score: Arc::new(Mutex::new(0)),
            stats: Arc::new(Mutex::new(HashMap::new())),
            overall: Arc::new(WorkStats::new("overall".to_string())),
            instance_id,
            duplicate_submit_guard: Arc::new(Mutex::new(DuplicateSubmitGuard::new(Duration::from_secs(180), 50_000))),
        }
    }

    fn log_prefix(&self) -> String {
        format!("[{}]", self.instance_id)
    }

    fn worker_prom_context(&self, ctx: &StratumContext, miner: &str) -> crate::prom::WorkerContext {
        crate::prom::WorkerContext::from_stratum(&self.instance_id, ctx, miner)
    }

    fn workstats_session_start_unix(stats: &WorkStats) -> f64 {
        let now_unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs_f64();
        now_unix - stats.start_time.elapsed().as_secs_f64()
    }

    fn sync_worker_prom_session(&self, ctx: &StratumContext, stats: &WorkStats) {
        if ctx.wallet_addr.lock().is_empty() {
            return;
        }
        let worker = self.worker_prom_context(ctx, "");
        ensure_worker_session_metrics(&worker, Self::workstats_session_start_unix(stats));
    }

    /// Return in-memory stats for a worker when already registered (authorize/submit lifecycle).
    fn get_stats_if_exists(&self, ctx: &StratumContext) -> Option<WorkStats> {
        self.stats.lock().get(&worker_stats_key(ctx)).cloned()
    }

    fn current_stratum_diff(ctx: &StratumContext) -> f64 {
        GetMiningState(ctx).stratum_diff().map(|d| d.diff_value).unwrap_or(0.0)
    }

    pub fn get_create_stats(&self, ctx: &StratumContext) -> WorkStats {
        let worker_id = ctx.effective_worker_name();
        let stats_key = worker_stats_key(ctx);

        let stats = {
            let mut stats_map = self.stats.lock();

            if let Some(stats) = stats_map.get(&stats_key) {
                stats.clone()
            } else {
                let stats = WorkStats::new(worker_id.clone());
                // Seed per-worker displayed diff from current mining state so recreated
                // entries do not start at 0.0 and get stuck in terminal/UI.
                let seeded_diff = GetMiningState(ctx).stratum_diff().map(|d| d.diff_value).unwrap_or(0.0);
                if seeded_diff > 0.0 {
                    *stats.min_diff.lock() = seeded_diff;
                }
                stats_map.insert(stats_key, stats.clone());
                stats
            }
        };

        self.sync_worker_prom_session(ctx, &stats);
        stats
    }

    fn record_accepted_share(&self, ctx: &StratumContext, stats: &WorkStats) {
        *stats.shares_found.lock() += 1;
        *stats.var_diff_shares_found.lock() += 1;
        let hash_value = GetMiningState(ctx).stratum_diff().map(|diff| diff.hash_value).unwrap_or(0.0);
        *stats.shares_diff.lock() += hash_value;
        *stats.last_share.lock() = Instant::now();
        *self.overall.shares_found.lock() += 1;
        record_share_found(&self.worker_prom_context(ctx, ""), hash_value);
    }

    fn record_block_accepted(
        &self,
        ctx: &StratumContext,
        stats: WorkStats,
        kaspa_api: Arc<dyn KaspaApiTrait + Send + Sync>,
        block_hash: String,
        nonce: u64,
        blue_score: u64,
    ) {
        let overall = self.overall.clone();
        let instance_id = self.instance_id.clone();
        let prom_worker = self.worker_prom_context(ctx, "");
        record_block_accepted_by_node(&prom_worker);

        tokio::spawn(async move {
            for _ in 0..BLOCK_CONFIRM_MAX_ATTEMPTS {
                match kaspa_api.get_current_block_color(&block_hash).await {
                    Ok(true) => {
                        *stats.blocks_found.lock() += 1;
                        *overall.blocks_found.lock() += 1;
                        record_block_found(&prom_worker, nonce, blue_score, block_hash.clone());
                        info!(
                            "[{}] {} {}",
                            instance_id,
                            LogColors::block("[BLOCK]"),
                            LogColors::block(&format!("Block confirmed BLUE in DAG! Hash: {}", block_hash))
                        );
                        return;
                    }
                    Ok(false) | Err(_) => tokio::time::sleep(BLOCK_CONFIRM_RETRY_DELAY).await,
                }
            }

            record_block_not_confirmed_blue(&prom_worker);
            info!(
                "[{}] {} {}",
                instance_id,
                LogColors::block("[BLOCK]"),
                LogColors::label(&format!(
                    "Block not confirmed blue after {} attempts (not counted as Blocks). Hash: {}",
                    BLOCK_CONFIRM_MAX_ATTEMPTS, block_hash
                ))
            );
        });
    }

    /// A returned Unconfirmed outcome is owned by this caller: both initial
    /// and fallback reservations claim it under the guard before reaching here.
    async fn reply_duplicate_submission(
        &self,
        ctx: &StratumContext,
        event: &JsonRpcEvent,
        kaspa_api: &Arc<dyn KaspaApiTrait + Send + Sync>,
        submit_key: &str,
        outcome: DuplicateSubmitOutcome,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        match outcome {
            DuplicateSubmitOutcome::Accepted => {
                ctx.reply(JsonRpcResponse { id: event.id.clone(), result: Some(serde_json::Value::Bool(true)), error: None }).await?;
            }
            DuplicateSubmitOutcome::InFlight => {
                // The first attempt is still processing. No second block submission.
                ctx.reply(JsonRpcResponse::error(event.id.clone(), -32000, "submission still in progress", None)).await?;
            }
            DuplicateSubmitOutcome::Unconfirmed { actual_hash, was_duplicate, nonce, blue_score } => {
                // The ASIC compatibility path may have selected an earlier job.
                // Reconcile the actual submitted block, never the requested job's hash.
                let block_hash = actual_hash.to_string();
                if matches!(kaspa_api.block_observed(&block_hash).await, Ok(true)) {
                    if was_duplicate {
                        // A local duplicate guard means another request already
                        // attempted this exact block; observing it must not credit
                        // a second share to this worker.
                        self.duplicate_submit_guard.lock().set_outcome(submit_key, Instant::now(), DuplicateSubmitOutcome::Stale);
                        let stats = self.get_create_stats(ctx);
                        *stats.stale_shares.lock() += 1;
                        *self.overall.stale_shares.lock() += 1;
                        record_stale_share(&self.worker_prom_context(ctx, ""));
                        ctx.reply_stale_share(event.id.clone()).await?;
                    } else {
                        info!("[BLOCK] reconciled previously unconfirmed block {block_hash}");
                        self.duplicate_submit_guard.lock().set_outcome(submit_key, Instant::now(), DuplicateSubmitOutcome::Accepted);
                        let stats = self.get_create_stats(ctx);
                        self.record_accepted_share(ctx, &stats);
                        self.record_block_accepted(ctx, stats, Arc::clone(kaspa_api), block_hash, nonce, blue_score);
                        ctx.reply(JsonRpcResponse { id: event.id.clone(), result: Some(serde_json::Value::Bool(true)), error: None })
                            .await?;
                    }
                } else {
                    // Release the reconciliation claim so a later retry can
                    // observe the node once it recovers.
                    self.duplicate_submit_guard.lock().set_outcome(
                        submit_key,
                        Instant::now(),
                        DuplicateSubmitOutcome::Unconfirmed { actual_hash, was_duplicate, nonce, blue_score },
                    );
                    ctx.reply(JsonRpcResponse::error(event.id.clone(), -32001, "block submission still unconfirmed", None)).await?;
                }
            }
            DuplicateSubmitOutcome::Stale => {
                ctx.reply_stale_share(event.id.clone()).await?;
            }
            DuplicateSubmitOutcome::Bad => {
                ctx.reply_bad_share(event.id.clone()).await?;
            }
        }
        Ok(())
    }

    pub async fn handle_submit(
        &self,
        ctx: Arc<StratumContext>,
        event: JsonRpcEvent,
        kaspa_api: Arc<dyn KaspaApiTrait + Send + Sync>,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let prefix = self.log_prefix();
        debug!("{} [SUBMIT] ===== SHARE SUBMISSION FROM {} =====", prefix, ctx.remote_addr);
        debug!("{} [SUBMIT] Event ID: {:?}", prefix, event.id);
        debug!("{} [SUBMIT] Params count: {}", prefix, event.params.len());
        debug!("{} [SUBMIT] Full params: {:?}", prefix, event.params);

        // Get per-client mining state from context
        let state = GetMiningState(&ctx);
        let _max_jobs = state.max_jobs() as u64;
        let current_counter = state.current_job_counter();
        let stored_ids = state.get_stored_job_ids();
        debug!("{} [SUBMIT] Retrieved MiningState - counter: {}, stored IDs: {:?}", prefix, current_counter, stored_ids);

        // Validate submit
        // Different miners use different parameter layouts:
        // - ASIC-style (3 params): [address.name, job_id, nonce]
        // - EthereumStratum-style (5 params, e.g. lolMiner): [address.name, job_id, extranonce2, ntime, nonce]
        // We get the address from authorize, but we can optionally validate params[0] if present.
        if event.params.len() < 3 {
            error!("{} [SUBMIT] ERROR: Expected at least 3 params, got {}", prefix, event.params.len());
            let wallet_addr = ctx.wallet_addr.lock().clone();
            record_worker_error(&self.instance_id, &wallet_addr, ErrorShortCode::BadDataFromMiner.as_str());
            return Err("malformed event, expected at least 3 params".into());
        }

        let prefix = self.log_prefix();
        debug!("{} [SUBMIT] Params[0] (address/identity): {:?}", prefix, event.params.first());
        debug!("{} [SUBMIT] Params[1] (job_id): {:?}", prefix, event.params.get(1));
        debug!("{} [SUBMIT] Params[2] (nonce-ish): {:?}", prefix, event.params.get(2));

        // Optionally validate params[0] (address.name) if present
        // Some miners send it, others don't - we get address from authorize anyway
        if let Some(Value::String(submitted_identity)) = event.params.first() {
            let wallet_addr = ctx.wallet_addr.lock().clone();
            let _worker_name = ctx.worker_name.lock().clone();

            // Extract address from submitted identity (format: "address.worker")
            let parts: Vec<&str> = submitted_identity.split('.').collect();
            let submitted_address = parts[0];

            // Check if submitted address matches authorized address (case-insensitive, ignore prefix)
            let submitted_clean = submitted_address.trim_start_matches("kaspa:").trim_start_matches("kaspatest:");
            let authorized_clean = wallet_addr.trim_start_matches("kaspa:").trim_start_matches("kaspatest:");

            if submitted_clean.to_lowercase() != authorized_clean.to_lowercase() {
                debug!(
                    "Submit params[0] address mismatch: submitted '{}' vs authorized '{}' (using authorized)",
                    submitted_identity, wallet_addr
                );
            } else {
                debug!("Submit params[0] matches authorized address: {}", submitted_identity);
            }
        }

        // Parse job ID - can be either string or number
        let job_id = match &event.params[1] {
            serde_json::Value::String(s) => {
                debug!("[SUBMIT] Job ID is string: '{}'", s);
                s.parse::<u64>().map_err(|e| format!("job id is not parsable as a number: {}", e))?
            }
            serde_json::Value::Number(n) => {
                debug!("[SUBMIT] Job ID is number: {}", n);
                n.as_u64().ok_or("job id number is out of range")?
            }
            _ => {
                error!("[SUBMIT] ERROR: Job ID must be string or number, got: {:?}", event.params[1]);
                return Err("job id must be a string or number".into());
            }
        };

        debug!("[SUBMIT] Parsed job_id: {}", job_id);

        // Get current job counter for debugging
        let current_job_counter = state.current_job_counter();
        debug!(
            "[SUBMIT] Current job counter: {}, submitted job_id: {} (diff: {})",
            current_job_counter,
            job_id,
            if job_id > current_job_counter {
                format!("+{}", job_id - current_job_counter)
            } else {
                format!("-{}", current_job_counter - job_id)
            }
        );

        // Fail immediately if job doesn't exist
        //          if !exists { return nil, fmt.Errorf("job does not exist. stale?") }
        // get_job verifies the stored ID as well as the ring slot.
        let job = state.get_job(job_id);
        let current_counter = state.current_job_counter();
        let prefix = self.log_prefix();
        let job = match job {
            Some(j) => {
                debug!("{} [SUBMIT] Found job ID {} (current counter: {})", prefix, job_id, current_counter);
                j
            }
            None => {
                // Job doesn't exist at slot - log debug info
                let stored_job_ids = state.get_stored_job_ids();
                warn!(
                    "[SUBMIT] Job ID {} not found at slot {} (current counter: {}, stored IDs: {:?})",
                    job_id,
                    job_id % 300,
                    current_counter,
                    stored_job_ids
                );
                // Job doesn't exist - fail immediately
                let wallet_addr = ctx.wallet_addr.lock().clone();
                record_worker_error(&self.instance_id, &wallet_addr, ErrorShortCode::MissingJob.as_str());
                return Err("job does not exist. stale?".into());
            }
        };

        // Jobs are bound to the payout used to create their node template.
        // A reauthorization cannot retroactively change an old job's receiver.
        if !job_matches_authorization(&ctx, &job) {
            ctx.reply_stale_share(event.id.clone()).await?;
            return Ok(());
        }

        // Choose nonce param index based on miner param layout.
        // - 3 params: nonce is params[2]
        // - 5+ params: nonce is params[4] for EthereumStratum-style miners (and generally last param)
        let nonce_param_idx = if event.params.len() >= 5 { 4 } else { 2 };
        let nonce_str = event.params[nonce_param_idx].as_str().ok_or("nonce must be a string")?;
        debug!("[SUBMIT] Raw nonce string: '{}'", nonce_str);

        let nonce_str = nonce_str.replace("0x", "");
        debug!("[SUBMIT] Nonce after removing 0x: '{}' (length: {} hex chars)", nonce_str, nonce_str.len());

        // Add extranonce if enabled
        let mut final_nonce_str = nonce_str.clone();
        {
            let extranonce = ctx.extranonce.lock();
            if !extranonce.is_empty() {
                let extranonce_val = extranonce.clone();
                let extranonce2_len = 16 - extranonce_val.len();

                // Only prepend extranonce if nonce is shorter than expected
                if nonce_str.len() <= extranonce2_len {
                    // Format with zero-padding on the right
                    final_nonce_str = format!("{}{:0>width$}", extranonce_val, nonce_str, width = extranonce2_len);
                    debug!(
                        "[SUBMIT] Extranonce prepended: '{}' = '{}' + '{:0>width$}'",
                        final_nonce_str,
                        extranonce_val,
                        nonce_str,
                        width = extranonce2_len
                    );
                }
            }
        } // extranonce guard is dropped here

        debug!("[SUBMIT] Final nonce string: '{}'", final_nonce_str);
        let nonce_val = {
            let prefix = self.log_prefix();
            u64::from_str_radix(&final_nonce_str, 16).map_err(|e| {
                error!("{} [SUBMIT] ERROR: Failed to parse nonce '{}' as hex: {}", prefix, final_nonce_str, e);
                format!("failed parsing noncestr: {}", e)
            })?
        };

        debug!("[SUBMIT] Parsed nonce value (u64): {}", nonce_val);
        debug!("[SUBMIT] Nonce hex: {:016x}", nonce_val);

        let worker_id = ctx.effective_worker_name();
        // Pre-PoW hash omits timestamp and nonce; full submitted-header hash does not.
        let submitted_hash = submitted_block_hash(&job.block, nonce_val);
        let wallet_addr = ctx.wallet_addr.lock().clone();
        let mut submit_key = duplicate_submission_key(&wallet_addr, &worker_id, &submitted_hash);

        let duplicate_outcome = {
            let now = Instant::now();
            let mut guard = self.duplicate_submit_guard.lock();
            guard.reserve_or_claim(submit_key.clone(), now)
        };

        if let Some(outcome) = duplicate_outcome {
            return self.reply_duplicate_submission(&ctx, &event, &kaspa_api, &submit_key, outcome).await;
        }

        // PoW validation with job ID workaround
        // Go validates the submitted job first, then tries previous jobs if share doesn't meet pool difficulty
        // This workaround handles IceRiver/Bitmain ASICs that submit jobs with incorrect IDs
        let mut current_job_id = job_id;
        let mut current_job = job;
        let mut invalid_share = false;
        let mut pow_passed;
        let mut pow_value;
        let max_jobs = state.max_jobs() as u64;

        debug!("[SUBMIT] Starting PoW validation for job_id: {} (max_jobs: {})", current_job_id, max_jobs);

        loop {
            // The ASIC fallback may select an older job: check that job's payout as well.
            if !job_matches_authorization(&ctx, &current_job) {
                self.duplicate_submit_guard.lock().set_outcome(&submit_key, Instant::now(), DuplicateSubmitOutcome::Stale);
                ctx.reply_stale_share(event.id.clone()).await?;
                return Ok(());
            }
            // DIAGNOSTIC: Run full diagnostic on first share
            static DIAGNOSTIC_RUN: std::sync::Once = std::sync::Once::new();
            let header = &current_job.block.header;
            let mut header_clone = (**header).clone();

            DIAGNOSTIC_RUN.call_once(|| {
                debug!("{}", LogColors::block("===== RUNNING POW DIAGNOSTIC ====="));
                crate::pow_diagnostic::diagnose_pow_issue(&header_clone, nonce_val);
                debug!("{}", LogColors::block("===== DIAGNOSTIC COMPLETE ====="));
            });

            // DEBUG: Compare what we sent to ASIC vs what we're validating (moved to debug level)
            debug!("{} {}", LogColors::validation("[DEBUG]"), LogColors::label("===== VALIDATION DEBUG ====="));
            debug!(
                "{} {} {}",
                LogColors::validation("[DEBUG]"),
                LogColors::label("Job we sent to ASIC:"),
                format!("job_id={}, timestamp={}", current_job_id, current_job.block.header.timestamp)
            );
            debug!(
                "{} {} {}",
                LogColors::validation("[DEBUG]"),
                LogColors::label("ASIC submitted:"),
                format!("job_id={}, nonce=0x{:x}", current_job_id, nonce_val)
            );
            debug!(
                "{} {} {}",
                LogColors::validation("[DEBUG]"),
                LogColors::label("Header we're validating:"),
                format!("timestamp={}, nonce={}, bits=0x{:08x}", header_clone.timestamp, header_clone.nonce, header_clone.bits)
            );

            // Set the nonce in the header
            header_clone.nonce = nonce_val;

            debug!(
                "{} {} {}",
                LogColors::validation("[DEBUG]"),
                LogColors::label("After setting nonce:"),
                format!("timestamp={}, nonce=0x{:x}, bits=0x{:08x}", header_clone.timestamp, header_clone.nonce, header_clone.bits)
            );

            // Use kaspa_pow::State for PoW validation against the header's compact bits target.
            use kaspa_pow::State as PowState;
            let pow_state = PowState::new(&header_clone);
            let (check_passed, pow_value_uint256) = pow_state.check_pow(nonce_val);

            // Convert Uint256 to BigUint for comparison
            pow_value = num_bigint::BigUint::from_bytes_be(&pow_value_uint256.to_be_bytes());

            debug!(
                "{} {} {}",
                LogColors::validation("[DEBUG]"),
                LogColors::label("PowState result:"),
                format!("check_passed={}, pow_value={:x}", check_passed, pow_value)
            );

            // Calculate network target from header.bits (debug/diagnostic only).
            use crate::hasher::calculate_target;
            let network_target = calculate_target(header_clone.bits as u64);

            // The BigUint target is diagnostic only: unlike consensus it does
            // not reject compact values with a signed/negative mantissa.
            let meets_network_target = pow_value <= network_target;
            // Only the canonical Uint256 compact-target decoder decides acceptance.
            pow_passed = check_passed;

            let pow_value_bytes = pow_value.to_bytes_be();
            let network_target_bytes = network_target.to_bytes_be();

            debug!("[SUBMIT] Target comparison:");
            debug!("[SUBMIT]   - pow_value: {:x} ({} bytes)", pow_value, pow_value_bytes.len());
            debug!("[SUBMIT]   - network_target: {:x} ({} bytes)", network_target, network_target_bytes.len());
            debug!("[SUBMIT]   - meets_network_target(BigUint): {}", meets_network_target);
            debug!("[SUBMIT]   - check_passed(kaspa_pow): {}", check_passed);

            debug!(
                "[SUBMIT] PoW check result: passed={}, pow_value={:x}, network_target={:x}, header.bits={}",
                pow_passed, pow_value, network_target, header_clone.bits
            );

            // Log detailed validation information with colors (moved to debug level)
            debug!(
                "{} {} {}",
                LogColors::validation("[VALIDATION]"),
                LogColors::label("PoW Validation -"),
                format!(
                    "Nonce: {:x}, Pow Value: {:x} ({} bytes), Network Target: {:x} ({} bytes)",
                    nonce_val,
                    pow_value,
                    pow_value_bytes.len(),
                    network_target,
                    network_target_bytes.len()
                )
            );
            debug!(
                "{} {} {}",
                LogColors::validation("[VALIDATION]"),
                LogColors::label("Comparison:"),
                format!("pow_value <= network_target = {} (lower hash is better)", meets_network_target)
            );
            debug!(
                "{} {} {}",
                LogColors::validation("[VALIDATION]"),
                LogColors::label("PowState.check_pow() result:"),
                format!("passed={}, Header bits: {}", pow_passed, header_clone.bits)
            );

            // On devnet, network difficulty is very low, so we should see blocks being found
            // Log at debug level (detailed validation logs moved to debug)
            if pow_passed {
                debug!(
                    "{} {} {}",
                    LogColors::validation("[VALIDATION]"),
                    LogColors::block("*** NETWORK TARGET PASSED ***"),
                    format!("canonical compact target passed, bits=0x{:08x}", header_clone.bits)
                );
            } else if !network_target.is_zero() {
                let ratio = if !pow_value.is_zero() {
                    let target_f64 = network_target.to_f64().unwrap_or(0.0);
                    let pow_f64 = pow_value.to_f64().unwrap_or(1.0);
                    if pow_f64 > 0.0 { (target_f64 / pow_f64) * 100.0 } else { 0.0 }
                } else {
                    0.0
                };
                debug!(
                    "{} {} {}",
                    LogColors::validation("[VALIDATION]"),
                    LogColors::label("Network target NOT met -"),
                    format!("pow_value={:x} > network_target={:x} ({}% of target)", pow_value, network_target, ratio)
                );
            } else {
                warn!("{} {}", LogColors::validation("[VALIDATION]"), LogColors::error("Network target is ZERO - cannot validate!"));
            }

            // A block must pass the exact same compact-target rules as consensus.
            // Do not use the legacy diagnostic BigUint comparison to accept work.
            if pow_passed {
                let wallet_addr = ctx.wallet_addr.lock().clone();
                let worker_name = ctx.effective_worker_name();
                let prefix = self.log_prefix();

                info!(
                    "{} {} {}",
                    prefix,
                    LogColors::block("===== BLOCK FOUND! ====="),
                    format!("Worker: {}, Wallet: {}, Nonce: {:x}", worker_name, wallet_addr, nonce_val)
                );
                debug!(
                    "{} {} {} {}",
                    prefix,
                    LogColors::block("[BLOCK]"),
                    LogColors::label("ACCEPTANCE REASON:"),
                    format!("kaspa_pow::State::check_pow passed (bits=0x{:08x})", header_clone.bits)
                );
                debug!("{} {} {} {}", prefix, LogColors::block("[BLOCK]"), LogColors::label("Pow Value:"), format!("{:x}", pow_value));

                // Log block details before creating the block (to avoid borrow issues)
                let header_bits = header_clone.bits;
                let header_version = header_clone.version;
                let original_timestamp = header_clone.timestamp;

                // Block found - submit it
                // Only set the nonce - keep all other header fields from the real block template
                // The header comes directly from the Kaspa node via get_block_template_call()
                // We preserve: version, bits, timestamp, all hash fields, parents, scores, etc.
                header_clone.nonce = nonce_val;
                // Keep the cached in-memory Block::hash consistent with the submitted nonce.
                // The RPC raw-header conversion omits this cache and the node rehashes on ingress.
                header_clone.finalize();

                // Verify timestamp is still valid (not too old)
                // Kaspa typically accepts blocks with timestamps within a reasonable window
                // Block templates are fetched frequently, so the timestamp should be recent
                let current_time_ms =
                    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
                let timestamp_age_ms = current_time_ms.saturating_sub(original_timestamp);
                let timestamp_age_sec = timestamp_age_ms / 1000;

                // Log header verification to confirm we're using real headers (moved to debug level)
                debug!(
                    "{} {} {}",
                    LogColors::block("[BLOCK]"),
                    LogColors::label("Header Verification:"),
                    "Using REAL header from Kaspa node block template"
                );
                debug!("{} {} {}", LogColors::block("[BLOCK]"), LogColors::label("  - Header Version:"), header_version);
                debug!(
                    "{} {} {}",
                    LogColors::block("[BLOCK]"),
                    LogColors::label("  - Header Bits:"),
                    format!("{} (0x{:x})", header_bits, header_bits)
                );
                debug!(
                    "{} {} {}",
                    LogColors::block("[BLOCK]"),
                    LogColors::label("  - Timestamp:"),
                    format!("{} (age: {}s, preserved from template)", original_timestamp, timestamp_age_sec)
                );
                debug!(
                    "{} {} {}",
                    LogColors::block("[BLOCK]"),
                    LogColors::label("  - Nonce:"),
                    format!("{:x} (set from ASIC submission)", nonce_val)
                );

                // Warn if timestamp is very old (more than 60 seconds)
                // This shouldn't happen with frequent template updates, but log it for debugging
                if timestamp_age_sec > 60 {
                    warn!(
                        "{} {} {}",
                        LogColors::block("[BLOCK]"),
                        LogColors::error("Timestamp is old:"),
                        format!("{} seconds old - block template may be stale", timestamp_age_sec)
                    );
                }

                // Create new block with updated header
                let transactions_vec = current_job.block.transactions.iter().cloned().collect();
                let block = Block::from_arcs(Arc::new(header_clone), Arc::new(transactions_vec));
                let blue_score = block.header.blue_score;

                // Calculate block hash immediately after block creation
                // Use kaspa_consensus_core::hashing::header::hash() for block hash calculation
                // In Kaspa, the block hash is the header hash (transactions are represented by hash_merkle_root in header)
                use kaspa_consensus_core::hashing::header;
                let actual_hash = header::hash(&block.header);
                debug_assert_eq!(block.hash(), actual_hash, "submitted block header cache must be finalized");
                debug_assert_eq!(actual_hash, submitted_block_hash(&current_job.block, nonce_val));
                let block_hash = actual_hash.to_string();
                let actual_key = duplicate_submission_key(&wallet_addr, &worker_id, &actual_hash);

                // Log prominent "Block Found" message with hash
                info!("{} {} {}", prefix, LogColors::block("BLOCK FOUND!"), format!("Hash: {}", block_hash));
                debug!("{} {} {} {}", prefix, LogColors::block("[BLOCK]"), LogColors::label("Worker:"), worker_name);
                debug!("{} {} {} {}", prefix, LogColors::block("[BLOCK]"), LogColors::label("Wallet:"), wallet_addr);
                debug!("{} {} {} {}", prefix, LogColors::block("[BLOCK]"), LogColors::label("Nonce:"), format!("{:x}", nonce_val));

                // Log block submission details before submission (moved to debug level)
                debug!("{} {}", LogColors::block("[BLOCK]"), LogColors::block("=== SUBMITTING BLOCK TO NODE ==="));
                debug!("{} {} {}", LogColors::block("[BLOCK]"), LogColors::label("Worker:"), worker_name);
                debug!(
                    "{} {} {}",
                    LogColors::block("[BLOCK]"),
                    LogColors::label("Nonce:"),
                    format!("{:x} (0x{:016x})", nonce_val, nonce_val)
                );
                debug!(
                    "{} {} {}",
                    LogColors::block("[BLOCK]"),
                    LogColors::label("Bits:"),
                    format!("{} (0x{:08x})", header_bits, header_bits)
                );
                debug!("{} {} {}", LogColors::block("[BLOCK]"), LogColors::label("Timestamp:"), format!("{}", original_timestamp));
                debug!("{} {} {}", LogColors::block("[BLOCK]"), LogColors::label("Blue Score:"), blue_score);
                debug!("{} {} {}", LogColors::block("[BLOCK]"), LogColors::label("Pow Value:"), format!("{:x}", pow_value));
                debug!("{} {} {}", LogColors::block("[BLOCK]"), LogColors::label("Network Target:"), format!("{:x}", network_target));
                debug!("{} {} {}", LogColors::block("[BLOCK]"), LogColors::label("Job ID:"), current_job_id);
                debug!("{} {} {}", LogColors::block("[BLOCK]"), LogColors::label("Wallet:"), wallet_addr);
                debug!(
                    "{} {} {}",
                    LogColors::block("[BLOCK]"),
                    LogColors::label("Client:"),
                    format!("{}:{}", ctx.remote_addr(), ctx.remote_port())
                );
                debug!("{} {} {}", LogColors::block("[BLOCK]"), LogColors::label("Block Hash:"), block_hash);
                debug!("{} {}", LogColors::block("[BLOCK]"), "Calling kaspa_api.submit_block()...");

                // Reauthorization while PoW validation ran invalidates this payout.
                if !job_matches_authorization(&ctx, &current_job) {
                    self.duplicate_submit_guard.lock().set_outcome(&submit_key, Instant::now(), DuplicateSubmitOutcome::Stale);
                    ctx.reply_stale_share(event.id.clone()).await?;
                    return Ok(());
                }

                // A previous-job fallback can find a real network block even when
                // the requested job's header did not pass the pool target. Move the
                // reservation to the actual submitted header before the RPC so a
                // correct-job retry can reconcile a lost acknowledgement.
                if actual_key != submit_key {
                    let outcome = self.duplicate_submit_guard.lock().move_reservation(&submit_key, actual_key.clone(), Instant::now());
                    if let Some(outcome) = outcome {
                        return self.reply_duplicate_submission(&ctx, &event, &kaspa_api, &actual_key, outcome).await;
                    }
                    submit_key = actual_key;
                }

                // Submit block to node
                let block_submit_result = kaspa_api.submit_block(block.clone()).await;

                match block_submit_result {
                    Ok(response) => {
                        if !response.report.is_success() {
                            let prefix = self.log_prefix();
                            warn!("{} {} {}", prefix, LogColors::block("[BLOCK]"), LogColors::error("Block rejected by node"));
                            warn!(
                                "{} {} {} {}",
                                prefix,
                                LogColors::block("[BLOCK]"),
                                LogColors::label("REJECTION REASON:"),
                                format!("{:?}", response.report)
                            );
                            if classify_node_rejection(&format!("Block rejected by node: {:?}", response.report))
                                == Some(NodeRejection::TemporarilyUnavailable)
                            {
                                self.duplicate_submit_guard.lock().forget(&submit_key);
                                let response =
                                    JsonRpcResponse::error(event.id.clone(), -32002, "node temporarily cannot accept block", None);
                                ctx.reply(response).await?;
                                return Ok(());
                            }
                            let stats = self.get_create_stats(&ctx);
                            *stats.invalid_shares.lock() += 1;
                            *self.overall.invalid_shares.lock() += 1;
                            record_invalid_share(&self.worker_prom_context(&ctx, ""));
                            self.duplicate_submit_guard.lock().set_outcome(&submit_key, Instant::now(), DuplicateSubmitOutcome::Bad);
                            ctx.reply_bad_share(event.id.clone()).await?;
                            return Ok(());
                        }

                        let prefix = self.log_prefix();
                        // Block accepted - log after submit to get it submitted faster
                        info!(
                            "{} {} {}",
                            prefix,
                            LogColors::block("[BLOCK]"),
                            LogColors::block(&format!("Block submitted successfully! Hash: {}", block_hash))
                        );
                        info!(
                            "{} {} {}",
                            prefix,
                            LogColors::block("[BLOCK]"),
                            LogColors::block(&format!("BLOCK ACCEPTED BY NODE! Hash: {}", block_hash))
                        );
                        info!("{} {} {} {}", prefix, LogColors::block("[BLOCK]"), LogColors::label("  - Worker:"), worker_name);
                        info!(
                            "{} {} {} {}",
                            prefix,
                            LogColors::block("[BLOCK]"),
                            LogColors::label("  - Nonce:"),
                            format!("{:x}", nonce_val)
                        );

                        let stats = self.get_create_stats(&ctx);
                        self.record_block_accepted(&ctx, stats, Arc::clone(&kaspa_api), block_hash.clone(), nonce_val, blue_score);

                        // Return allows HandleSubmit to record share (blocks are shares too!)
                        // After successful block submission, continue to record the share
                        // Don't return early - let the code continue to record the share
                        invalid_share = false;
                        break;
                    }
                    Err(e) => {
                        let prefix = self.log_prefix();
                        // Only check for "ErrDuplicateBlock" (not "duplicate" or "stale")
                        // Block submission failed
                        let error_str = e.to_string();
                        error!("{} {} {}", prefix, LogColors::block("[BLOCK]"), LogColors::error("Block submission FAILED"));
                        error!("{} {} {} {}", prefix, LogColors::block("[BLOCK]"), LogColors::label("Worker:"), worker_name);
                        error!("{} {} {} {}", prefix, LogColors::block("[BLOCK]"), LogColors::label("Blockhash:"), block_hash);
                        error!("{} {} {} {}", prefix, LogColors::block("[BLOCK]"), LogColors::error("Error:"), error_str);

                        // Reconcile only ambiguous transport errors and local duplicate
                        // guard hits. An explicit SubmitBlockReport rejection is authoritative:
                        // a positive lookup could merely find a block accepted by an earlier
                        // attempt and must not turn this rejected submission into a new share.
                        if submit_error_may_have_been_accepted(&error_str)
                            && matches!(kaspa_api.block_observed(&block_hash).await, Ok(true))
                        {
                            if error_str.contains("ErrDuplicateBlock") {
                                // This is a second attempt at an already-known block.
                                // Do not count it as another valid share or reward.
                                self.duplicate_submit_guard.lock().set_outcome(
                                    &submit_key,
                                    Instant::now(),
                                    DuplicateSubmitOutcome::Stale,
                                );
                                let stats = self.get_create_stats(&ctx);
                                *stats.stale_shares.lock() += 1;
                                *self.overall.stale_shares.lock() += 1;
                                record_stale_share(&self.worker_prom_context(&ctx, ""));
                                ctx.reply_stale_share(event.id.clone()).await?;
                                return Ok(());
                            }
                            info!("{} [BLOCK] reconciled observed block {} after lost submit response", prefix, block_hash);
                            let stats = self.get_create_stats(&ctx);
                            self.record_block_accepted(&ctx, stats, Arc::clone(&kaspa_api), block_hash.clone(), nonce_val, blue_score);
                            invalid_share = false;
                            break;
                        }

                        if let Some(rejection) = classify_node_rejection(&error_str) {
                            if rejection == NodeRejection::TemporarilyUnavailable {
                                // IsInIBD/RouteIsFull explicitly rejected the block.
                                // The node adapter also releases its own submit guard
                                // on that response, so a fresh submit is safe.
                                self.duplicate_submit_guard.lock().forget(&submit_key);
                                let response =
                                    JsonRpcResponse::error(event.id.clone(), -32002, "node temporarily cannot accept block", None);
                                ctx.reply(response).await?;
                                return Ok(());
                            }
                            // BlockInvalid is an actual validation refusal, not a
                            // timeout or a weak pool share.
                            let stats = self.get_create_stats(&ctx);
                            *stats.invalid_shares.lock() += 1;
                            *self.overall.invalid_shares.lock() += 1;
                            record_invalid_share(&self.worker_prom_context(&ctx, ""));
                            self.duplicate_submit_guard.lock().set_outcome(&submit_key, Instant::now(), DuplicateSubmitOutcome::Bad);
                            ctx.reply_bad_share(event.id.clone()).await?;
                            return Ok(());
                        }

                        // ErrDuplicateBlock from the local submit guard means
                        // this exact hash was attempted before. If the DAG query
                        // above is unavailable, that is NOT proof of a stale or
                        // rejected block; keep it available for reconciliation.
                        warn!("{} [BLOCK] submission remains unconfirmed for {}: {}", prefix, block_hash, error_str);
                        {
                            let now = Instant::now();
                            let mut guard = self.duplicate_submit_guard.lock();
                            guard.set_outcome(
                                &submit_key,
                                now,
                                DuplicateSubmitOutcome::Unconfirmed {
                                    actual_hash,
                                    was_duplicate: error_str.contains("ErrDuplicateBlock"),
                                    nonce: nonce_val,
                                    blue_score,
                                },
                            );
                        }
                        ctx.reply(JsonRpcResponse::error(event.id.clone(), -32001, "block submission unconfirmed", None)).await?;
                        return Ok(());
                    }
                }
            }

            // Check pool difficulty
            let pool_target = state.stratum_diff().map(|d| d.target_value.clone()).unwrap_or_else(BigUint::zero);

            // Compare FULL pow_value against pool_target (not just lower bits)
            // Compare full 256-bit values
            let pow_bytes = pow_value.to_bytes_be();
            let target_bytes = pool_target.to_bytes_be();

            // Log difficulty check for debugging
            if pool_target.is_zero() {
                warn!("stratum_diff target is zero! pow_value: {:x}, pool_target: {:x}", pow_value, pool_target);
            } else {
                let pow_len = pow_bytes.len();
                let target_len = target_bytes.len();

                debug!(
                    "difficulty check: nonce: {:x} ({}), pow_value (full): {:x} ({} bytes), pool_target: {:x} ({} bytes), diff_value: {:?}, pow_value <= pool_target = {}",
                    nonce_val,
                    nonce_val,
                    pow_value,
                    pow_len,
                    pool_target,
                    target_len,
                    state.stratum_diff().map(|d| d.diff_value),
                    pow_value <= pool_target
                );
                debug!(
                    "Full comparison - pow_value: {:x} ({} bytes), pool_target: {:x} ({} bytes)",
                    pow_value, pow_len, pool_target, target_len
                );
            }

            // Pool targets are inclusive, matching consensus, and zero is invalid.
            if !meets_pool_share_target(&pow_value, &pool_target) {
                // Share doesn't meet pool difficulty - might be wrong job ID (moved to debug to keep terminal clean)
                let worker_name = ctx.worker_name.lock().clone();
                debug!(
                    "{} {} {}",
                    LogColors::validation("INVALID SHARE (too high)"),
                    LogColors::label("worker:"),
                    format!(
                        "{}, nonce: {:x}, pow_value: {:x}, pool_target: {:x}, pow_above_or_unset_pool_target: true",
                        worker_name, nonce_val, pow_value, pool_target
                    )
                );

                if current_job_id == job_id {
                    debug!("low diff share... checking for bad job ID ({})", current_job_id);
                    invalid_share = true;
                }

                // Job ID workaround for Bitmain/IceRiver ASICs - try previous jobs
                // Validate job ID: jobId == 1 || jobId%maxJobs == submitInfo.jobId%maxJobs+1
                if current_job_id == 1 || (current_job_id % max_jobs == ((job_id % max_jobs) + 1) % max_jobs) {
                    // Exhausted all previous blocks (wrapped around or reached job 1)
                    debug!("Job ID loop exhausted: current_job_id={}, job_id={}, max_jobs={}", current_job_id, job_id, max_jobs);
                    break;
                } else {
                    // Try previous job ID
                    let prev_job_id = current_job_id - 1;
                    if let Some(prev_job) = state.get_job(prev_job_id) {
                        current_job_id = prev_job_id;
                        current_job = prev_job;
                        debug!("Trying previous job ID: {} (submitted as {})", current_job_id, job_id);
                        // Continue loop to validate with previous job
                        continue;
                    } else {
                        // Job doesn't exist, exit loop - bad share will be recorded
                        debug!("Previous job ID {} doesn't exist, exiting loop", prev_job_id);
                        break;
                    }
                }
            } else {
                // Valid share (pow_value <= pool_target) - moved to debug to keep terminal clean
                let worker_name = ctx.worker_name.lock().clone();
                debug!(
                    "{} {} {}",
                    LogColors::validation("VALID SHARE"),
                    LogColors::label("worker:"),
                    format!(
                        "{}, nonce: {:x}, pow_value: {:x}, pool_target: {:x}, pow_at_or_below_pool_target: true",
                        worker_name, nonce_val, pow_value, pool_target
                    )
                );

                if invalid_share {
                    debug!("found correct job ID: {} (submitted as {})", current_job_id, job_id);
                }
                invalid_share = false;
                break;
            }
        }

        let stats = self.get_create_stats(&ctx);

        if invalid_share {
            debug!("low diff share confirmed");
            *stats.invalid_shares.lock() += 1;
            *self.overall.invalid_shares.lock() += 1;

            record_weak_share(&self.worker_prom_context(&ctx, ""));

            // Release before sending the rejection: a miner may retry as soon
            // as it receives the response, and VarDiff may already have changed.
            // LowDiff is target-relative, so never cache it under header identity.
            self.duplicate_submit_guard.lock().forget(&submit_key);

            if let Some(id) = &event.id {
                let _ = ctx.reply_low_diff_share(id).await;
            }
            return Ok(());
        }

        if !job_matches_authorization(&ctx, &current_job) {
            self.duplicate_submit_guard.lock().set_outcome(&submit_key, Instant::now(), DuplicateSubmitOutcome::Stale);
            ctx.reply_stale_share(event.id.clone()).await?;
            return Ok(());
        }

        // An ASIC can report the wrong job ID. Block reservations have already
        // moved to the finalized submitted header before RPC; ordinary shares move
        // here before accounting so a correct-job retry cannot credit them twice.
        let submit_key = if !pow_passed {
            let actual_hash = submitted_block_hash(&current_job.block, nonce_val);
            let actual_key = duplicate_submission_key(&wallet_addr, &worker_id, &actual_hash);
            let outcome = self.duplicate_submit_guard.lock().move_reservation(&submit_key, actual_key.clone(), Instant::now());
            if let Some(outcome) = outcome {
                return self.reply_duplicate_submission(&ctx, &event, &kaspa_api, &actual_key, outcome).await;
            }
            actual_key
        } else {
            submit_key
        };

        // Record valid share
        //   stats.SharesFound.Add(1)
        //   stats.VarDiffSharesFound.Add(1)
        //   stats.SharesDiff.Add(state.stratumDiff.hashValue)  // Accumulates hashValue, not diffValue!
        //   stats.LastShare = time.Now()
        //   sh.overall.SharesFound.Add(1)
        //   RecordShareFound(ctx, state.stratumDiff.hashValue)
        let stats = self.get_create_stats(&ctx);
        self.record_accepted_share(&ctx, &stats);

        {
            let now = Instant::now();
            let mut guard = self.duplicate_submit_guard.lock();
            guard.set_outcome(&submit_key, now, DuplicateSubmitOutcome::Accepted);
        }

        ctx.reply(JsonRpcResponse { id: event.id.clone(), result: Some(serde_json::Value::Bool(true)), error: None })
            .await
            .map_err(|e| format!("failed to reply: {}", e))?;
        Ok(())
    }

    #[allow(dead_code)]
    async fn submit_block(
        &self,
        _ctx: &StratumContext,
        _block: Block,
        _nonce: u64,
        _event_id: &serde_json::Value,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        // Block submission is handled at the HandleSubmit level
        // This method is kept for compatibility but actual submission
        // happens when PoW passes network target in handle_submit
        Ok(())
    }

    pub fn set_client_vardiff(&self, ctx: &StratumContext, min_diff: f64) -> f64 {
        let Some(stats) = self.get_stats_if_exists(ctx) else {
            // Job/difficulty paths must not resurrect pruned 0-share workers in the terminal table.
            return Self::current_stratum_diff(ctx);
        };
        let previous = *stats.min_diff.lock();
        *stats.min_diff.lock() = min_diff;
        *stats.var_diff_start_time.lock() = Some(Instant::now());
        *stats.var_diff_shares_found.lock() = 0;
        *stats.var_diff_window.lock() = 0;
        previous
    }

    pub fn get_client_vardiff(&self, ctx: &StratumContext) -> f64 {
        if let Some(stats) = self.get_stats_if_exists(ctx) {
            return *stats.min_diff.lock();
        }
        Self::current_stratum_diff(ctx)
    }

    pub fn start_client_vardiff(&self, ctx: &StratumContext) {
        let Some(stats) = self.get_stats_if_exists(ctx) else {
            return;
        };
        if stats.var_diff_start_time.lock().is_none() {
            *stats.var_diff_start_time.lock() = Some(Instant::now());
            *stats.var_diff_shares_found.lock() = 0;
        }
    }

    pub fn start_prune_stats_thread(&self) {
        self.start_prune_stats_thread_impl(None);
    }

    pub fn start_prune_stats_thread_with_shutdown(&self, shutdown_rx: watch::Receiver<bool>) {
        self.start_prune_stats_thread_impl(Some(shutdown_rx));
    }

    fn start_prune_stats_thread_impl(&self, mut shutdown_rx: Option<watch::Receiver<bool>>) {
        let stats = Arc::clone(&self.stats);
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(STATS_PRUNE_INTERVAL);
            loop {
                if let Some(ref mut rx) = shutdown_rx {
                    tokio::select! {
                        _ = rx.changed() => {
                            if *rx.borrow() {
                                break;
                            }
                        }
                        _ = interval.tick() => {
                            let mut stats_map = stats.lock();
                            let now = Instant::now();
                            stats_map.retain(|_, v| {
                                let last_share = *v.last_share.lock();
                                let shares = *v.shares_found.lock();
                                (shares > 0 || now.duration_since(v.start_time) < Duration::from_secs(180))
                                    && now.duration_since(last_share) < Duration::from_secs(600)
                            });
                        }
                    }
                } else {
                    interval.tick().await;
                    let mut stats_map = stats.lock();
                    let now = Instant::now();
                    stats_map.retain(|_, v| {
                        let last_share = *v.last_share.lock();
                        let shares = *v.shares_found.lock();
                        (shares > 0 || now.duration_since(v.start_time) < Duration::from_secs(180))
                            && now.duration_since(last_share) < Duration::from_secs(600)
                    });
                }
            }
        });
    }

    pub fn start_print_stats_thread(&self, target_spm: u32) {
        self.start_print_stats_thread_impl(target_spm, None);
    }

    pub fn start_print_stats_thread_with_shutdown(&self, target_spm: u32, shutdown_rx: watch::Receiver<bool>) {
        self.start_print_stats_thread_impl(target_spm, Some(shutdown_rx));
    }

    fn start_print_stats_thread_impl(&self, target_spm: u32, shutdown_rx: Option<watch::Receiver<bool>>) {
        let target_spm = if target_spm == 0 { 20.0 } else { target_spm as f64 };
        let instance_id = self.instance_id.clone();
        let inst_short = {
            let digits: String = instance_id.chars().filter(|c| c.is_ascii_digit()).collect();
            if let Ok(n) = digits.parse::<u32>() { format!("Ins{:02}", n) } else { "Ins??".to_string() }
        };

        {
            let mut registry = STATS_PRINTER_REGISTRY.lock();
            if !registry.iter().any(|e| e.instance_id == instance_id) {
                registry.push(StatsPrinterEntry {
                    instance_id,
                    inst_short,
                    target_spm,
                    start: Instant::now(),
                    stats: Arc::clone(&self.stats),
                    overall: Arc::clone(&self.overall),
                });
            }
        }

        if STATS_PRINTER_STARTED.swap(true, Ordering::AcqRel) {
            return;
        }

        let mut shutdown_rx = shutdown_rx;
        tokio::spawn(async move {
            fn trunc<'a>(s: &'a str, max: usize) -> Cow<'a, str> {
                if s.len() <= max { Cow::Borrowed(s) } else { Cow::Owned(s.chars().take(max).collect()) }
            }

            fn format_uptime(d: Duration) -> String {
                let total_secs = d.as_secs();
                let days = total_secs / 86_400;
                let hours = (total_secs % 86_400) / 3_600;
                let mins = (total_secs % 3_600) / 60;
                let secs = total_secs % 60;
                format!("{:02}:{:02}:{:02}:{:02}", days, hours, mins, secs)
            }

            const WORKER_W: usize = 16;
            const INST_W: usize = 5;
            const HASH_W: usize = 11;
            const DIFF_W: usize = 6;
            const SPM_W: usize = 11;
            const TRND_W: usize = 4;
            const ACC_W: usize = 12;
            const BLK_W: usize = 6;
            const TBLK_W: usize = 6;
            const TIME_W: usize = 11;

            fn border() -> String {
                format!(
                    "+-{}-+-{}-+-{}-+-{}-+-{}-+-{}-+-{}-+-{}-+-{}-+-{}-+",
                    "-".repeat(WORKER_W),
                    "-".repeat(INST_W),
                    "-".repeat(HASH_W),
                    "-".repeat(DIFF_W),
                    "-".repeat(SPM_W),
                    "-".repeat(TRND_W),
                    "-".repeat(ACC_W),
                    "-".repeat(BLK_W),
                    "-".repeat(TBLK_W),
                    "-".repeat(TIME_W)
                )
            }

            fn header() -> String {
                format!(
                    "| {:<WORKER_W$} | {:<INST_W$} | {:>HASH_W$} | {:>DIFF_W$} | {:>SPM_W$} | {:<TRND_W$} | {:>ACC_W$} | {:>BLK_W$} | {:>TBLK_W$} | {:>TIME_W$} |",
                    "Worker", "Inst", "Hash", "Diff", "SPM|TGT", "Trnd", "Acc|Stl|Inv", "Blocks", "Total", "D|HR|M|S",
                )
            }

            let mut interval = tokio::time::interval(STATS_PRINT_INTERVAL);
            // Internal miner hashrate is based on hashes/sec (not Stratum shares), so we keep a
            // last-sample snapshot to compute a stable, accurate rate (matching the dashboard).
            #[cfg(feature = "rkstratum_cpu_miner")]
            let mut last_internal_hashes: Option<u64> = None;
            #[cfg(feature = "rkstratum_cpu_miner")]
            let mut last_internal_sample = Instant::now();
            loop {
                if let Some(ref mut rx) = shutdown_rx {
                    tokio::select! {
                        _ = rx.changed() => {
                            if *rx.borrow() {
                                break;
                            }
                        }
                        _ = interval.tick() => {}
                    }
                } else {
                    interval.tick().await;
                }

                let node_status = {
                    let s = NODE_STATUS.lock();
                    s.clone()
                };

                let entries = {
                    let registry = STATS_PRINTER_REGISTRY.lock();
                    registry
                        .iter()
                        .map(|e| (e.inst_short.clone(), e.target_spm, e.start, Arc::clone(&e.stats), Arc::clone(&e.overall)))
                        .collect::<Vec<_>>()
                };

                if entries.is_empty() {
                    continue;
                }

                let mut rows: Vec<(String, String)> = Vec::new();
                let mut total_rate = 0.0;
                let mut total_shares: i64 = 0;
                let mut total_stales: i64 = 0;
                let mut total_invalids: i64 = 0;
                let mut total_blocks: i64 = 0;
                let mut total_blocks_all_time: i64 = 0;

                let now = Instant::now();
                let start = entries.iter().map(|(_, _, start, _, _)| *start).max_by_key(|t| t.elapsed()).unwrap_or_else(Instant::now);
                let total_uptime_mins = now.duration_since(start).as_secs_f64() / 60.0;

                let mut total_target: Option<f64> = Some(entries[0].1);
                for (inst_short, target_spm, _, stats, overall) in entries.iter() {
                    if let Some(t) = total_target
                        && (t - *target_spm).abs() > 0.0001
                    {
                        total_target = None;
                    }

                    total_shares += *overall.shares_found.lock();
                    total_stales += *overall.stale_shares.lock();
                    total_invalids += *overall.invalid_shares.lock();
                    // overall.blocks_found includes blocks from all workers (even pruned ones)
                    // Accumulate for the "Total" column (all-time blocks)
                    total_blocks_all_time += *overall.blocks_found.lock();

                    let stats_map = stats.lock();
                    for (_, v) in stats_map.iter() {
                        let elapsed = v.start_time.elapsed().as_secs_f64();
                        let rate = if elapsed > 0.0 {
                            let total_hash_value = *v.shares_diff.lock();
                            total_hash_value / elapsed
                        } else {
                            0.0
                        };
                        total_rate += rate;

                        let shares = *v.shares_found.lock();
                        let stales = *v.stale_shares.lock();
                        let invalids = *v.invalid_shares.lock();
                        let blocks = *v.blocks_found.lock();
                        let min_diff = *v.min_diff.lock();

                        // Sum blocks from individual workers for "Blocks" column (online workers only)
                        total_blocks += blocks;

                        let spm = if elapsed > 0.0 { (shares as f64) / (elapsed / 60.0) } else { 0.0 };
                        let trend = if spm > *target_spm * 1.2 {
                            "up"
                        } else if spm < *target_spm * 0.8 {
                            "down"
                        } else {
                            "flat"
                        };

                        let worker = v.worker_name.lock().clone();

                        let spm_tgt = format!("{:>4.1}/{:<4.1}", spm, *target_spm);

                        // For individual workers, "Blocks" and "Total" are the same (they're currently online)
                        let line = format!(
                            "| {:<WORKER_W$} | {:<INST_W$} | {:>HASH_W$} | {:>DIFF_W$} | {:>SPM_W$} | {:<TRND_W$} | {:>ACC_W$} | {:>BLK_W$} | {:>TBLK_W$} | {:>TIME_W$} |",
                            trunc(&worker, WORKER_W),
                            inst_short,
                            format_hashrate(rate),
                            min_diff.round() as u64,
                            spm_tgt,
                            trend,
                            format!("{}/{}/{}", shares, stales, invalids),
                            blocks,
                            blocks, // Total blocks (same as Blocks for active workers)
                            format_uptime(v.start_time.elapsed())
                        );
                        let sort_key = format!("{}:{}", inst_short, worker);
                        rows.push((sort_key, line));
                    }
                }

                rows.sort_by(|a, b| a.0.cmp(&b.0));

                let top = border();
                let sep = border();
                let hdr = header();

                let mut out = Vec::new();

                let sync_str = match node_status.is_synced {
                    Some(true) => "synced".to_string(),
                    Some(false) => "syncing".to_string(),
                    None => "unknown".to_string(),
                };
                let conn_str = if node_status.is_connected { "connected" } else { "disconnected" };

                let net = node_status.network_id.as_deref().unwrap_or("-");
                let ver = node_status.server_version.as_deref().unwrap_or("-");
                let peers = node_status.peers.map(|p| p.to_string()).unwrap_or_else(|| "-".to_string());
                let vdaa = node_status.virtual_daa_score.map(|v| v.to_string()).unwrap_or_else(|| "-".to_string());
                let blocks = node_status.block_count.map(|v| v.to_string()).unwrap_or_else(|| "-".to_string());
                let headers = node_status.header_count.map(|v| v.to_string()).unwrap_or_else(|| "-".to_string());
                let diff = node_status.difficulty.map(|d| format!("{:.2e}", d)).unwrap_or_else(|| "-".to_string());
                let tip = node_status.tip_hash.as_deref().unwrap_or("-");
                let mempool = node_status.mempool_size.map(|v| v.to_string()).unwrap_or_else(|| "-".to_string());

                let tip_short = if tip.len() > 28 { format!("{}...{}", &tip[..16], &tip[tip.len() - 8..]) } else { tip.to_string() };

                let net_short = {
                    let mut network_type = None;
                    let mut suffix = None;
                    if let Some(pos) = net.find("network_type:") {
                        let s = &net[pos + "network_type:".len()..];
                        let s = s.trim_start();
                        network_type = s.split(&[',', '}'][..]).next().map(|v| v.trim());
                    }
                    if let Some(pos) = net.find("suffix:") {
                        let s = &net[pos + "suffix:".len()..];
                        let s = s.trim_start();
                        let raw = s.split(&[',', '}'][..]).next().map(|v| v.trim());
                        if raw != Some("None") {
                            suffix = raw;
                        }
                    }
                    match (network_type, suffix) {
                        (Some(nt), Some(suf)) => format!("{}-{}", nt, suf),
                        (Some(nt), None) => nt.to_string(),
                        _ => net.to_string(),
                    }
                };

                out.push(format!(
                    "[NODE] {}|{} | n={} | v={} | p={} | vd={} | blk={}/{} | d={} | mp={} | tip={}",
                    conn_str, sync_str, net_short, ver, peers, vdaa, blocks, headers, diff, mempool, tip_short
                ));

                out.push(top.clone());
                out.push(hdr);
                out.push(sep.clone());

                for (_, line) in rows.iter() {
                    out.push(line.clone());
                }

                out.push(sep.clone());

                // If present, we also fold the feature-gated internal miner into the TOTAL row.
                // Note: Internal CPU mining doesn't produce Stratum shares; we treat accepted/submitted blocks
                // as the closest analogue for the Acc/Stl columns (same as the InternalCPU row does).
                let internal_totals: Option<(f64, i64, i64, i64, i64)> = {
                    // Feature-gated internal miner row
                    #[cfg(feature = "rkstratum_cpu_miner")]
                    {
                        let mut internal_totals: Option<(f64, i64, i64, i64, i64)> = None; // (ghs, acc, stl, inv, blocks)
                        if let Some(metrics) = RKSTRATUM_CPU_MINER_METRICS.lock().as_ref() {
                            let hashes = metrics.hashes_tried.load(Ordering::Relaxed);
                            let submitted = metrics.blocks_submitted.load(Ordering::Relaxed);
                            let accepted = metrics.blocks_accepted.load(Ordering::Relaxed);

                            // Calculate hashrate based on hash delta
                            let hashrate_ghs = if let Some(last_hashes) = last_internal_hashes {
                                let dt = now.duration_since(last_internal_sample).as_secs_f64().max(0.000_001);
                                let dh = hashes.saturating_sub(last_hashes);
                                // Hashrate as GH/s (format_hashrate expects GH/s)
                                (dh as f64 / dt) / 1e9
                            } else {
                                // First iteration: initialize but show 0 hashrate
                                0.0
                            };

                            // Update tracking variables for next iteration
                            last_internal_hashes = Some(hashes);
                            last_internal_sample = now;
                            internal_totals =
                                Some((hashrate_ghs, accepted as i64, submitted.saturating_sub(accepted) as i64, 0, accepted as i64));
                            let internal_line = format!(
                                "| {:<WORKER_W$} | {:<INST_W$} | {:>HASH_W$} | {:>DIFF_W$} | {:>SPM_W$} | {:<TRND_W$} | {:>ACC_W$} | {:>BLK_W$} | {:>TBLK_W$} | {:>TIME_W$} |",
                                "InternalCPU",
                                "-",
                                format_hashrate(hashrate_ghs),
                                "-",
                                "-",
                                "-",
                                format!("{}/{}/{}", accepted, submitted.saturating_sub(accepted), 0),
                                accepted,
                                accepted, // Total blocks (same as Blocks for InternalCPU)
                                format_uptime(now.duration_since(start))
                            );
                            out.push(internal_line);
                            out.push(sep.clone());
                        }
                        internal_totals
                    }
                    #[cfg(not(feature = "rkstratum_cpu_miner"))]
                    {
                        None
                    }
                };

                if let Some((ghs, acc, stl, inv, blocks)) = internal_totals {
                    total_rate += ghs;
                    total_shares += acc;
                    total_stales += stl;
                    total_invalids += inv;
                    total_blocks += blocks;
                    total_blocks_all_time += blocks; // Also add to all-time total for the "Total" column
                }

                let overall_spm = if total_uptime_mins > 0.0 { (total_shares as f64) / total_uptime_mins } else { 0.0 };
                let total_spm_tgt = match total_target {
                    Some(t) => format!("{:>4.1}/{:<4.1}", overall_spm, t),
                    None => format!("{:>4.1}/-", overall_spm),
                };

                out.push(format!(
                    "| {:<WORKER_W$} | {:<INST_W$} | {:>HASH_W$} | {:>DIFF_W$} | {:>SPM_W$} | {:<TRND_W$} | {:>ACC_W$} | {:>BLK_W$} | {:>TBLK_W$} | {:>TIME_W$} |",
                    "TOTAL",
                    "ALL",
                    format_hashrate(total_rate),
                    "-",
                    total_spm_tgt,
                    "-",
                    format!("{}/{}/{}", total_shares, total_stales, total_invalids),
                    total_blocks,        // Blocks from online workers only
                    total_blocks_all_time, // Total blocks from all workers (including offline)
                    format_uptime(now.duration_since(start))
                ));

                out.push(top);
                info!("{}", out.join("\n"));
            }
        });
    }

    pub fn start_vardiff_thread(&self, _expected_share_rate: u32, _log_stats: bool, _clamp: bool) {
        self.start_vardiff_thread_impl(_expected_share_rate, _log_stats, _clamp, None);
    }

    pub fn start_vardiff_thread_with_shutdown(
        &self,
        expected_share_rate: u32,
        log_stats: bool,
        clamp: bool,
        shutdown_rx: watch::Receiver<bool>,
    ) {
        self.start_vardiff_thread_impl(expected_share_rate, log_stats, clamp, Some(shutdown_rx));
    }

    fn start_vardiff_thread_impl(
        &self,
        expected_share_rate: u32,
        log_stats: bool,
        clamp: bool,
        mut shutdown_rx: Option<watch::Receiver<bool>>,
    ) {
        let stats = Arc::clone(&self.stats);
        let prefix = self.log_prefix();

        tokio::spawn(async move {
            let expected_spm = expected_share_rate.max(1) as f64;
            let mut interval = tokio::time::interval(Duration::from_secs(VAR_DIFF_THREAD_SLEEP));

            if log_stats {
                info!(
                    "{} VarDiff enabled (target={} shares/min, tick={}s, pow2_clamp={})",
                    prefix, expected_spm, VAR_DIFF_THREAD_SLEEP, clamp
                );
            } else {
                debug!(
                    "{} VarDiff thread started (target={} shares/min, tick={}s, pow2_clamp={})",
                    prefix, expected_spm, VAR_DIFF_THREAD_SLEEP, clamp
                );
            }

            loop {
                if let Some(ref mut rx) = shutdown_rx {
                    tokio::select! {
                        _ = rx.changed() => {
                            if *rx.borrow() {
                                break;
                            }
                        }
                        _ = interval.tick() => {}
                    }
                } else {
                    interval.tick().await;
                }

                let mut stats_map = stats.lock();
                let now = Instant::now();

                for (_worker_id, v) in stats_map.iter_mut() {
                    let start_opt = *v.var_diff_start_time.lock();
                    let Some(start) = start_opt else { continue };

                    let elapsed = now.duration_since(start).as_secs_f64().max(0.0);
                    let shares = *v.var_diff_shares_found.lock() as f64;
                    let current = *v.min_diff.lock();
                    let next_opt = vardiff_compute_next_diff(current, shares, elapsed, expected_spm, clamp);
                    let Some(next) = next_opt else { continue };

                    *v.min_diff.lock() = next;
                    *v.var_diff_start_time.lock() = Some(now);
                    *v.var_diff_shares_found.lock() = 0;
                    *v.var_diff_window.lock() = 0;

                    if log_stats {
                        let observed_spm = if elapsed > 0.0 { (shares / elapsed) * 60.0 } else { 0.0 };
                        info!(
                            "{} VarDiff: {:.1} spm (target {:.1}), shares={}, window={:.0}s, diff {:.0} -> {:.0}",
                            prefix, observed_spm, expected_spm, shares as i64, elapsed, current, next
                        );
                    }
                }
            }
        });
    }
}

fn format_hashrate(ghs: f64) -> String {
    if ghs < 1.0 {
        format!("{:.2}MH/s", ghs * 1000.0)
    } else if ghs < 1000.0 {
        format!("{:.2}GH/s", ghs)
    } else {
        format!("{:.2}TH/s", ghs / 1000.0)
    }
}

// Trait for kaspa API operations
#[async_trait::async_trait]
pub trait KaspaApiTrait: Send + Sync {
    /// The locally trusted profile controls payout interpretation, independently of node advertisement.
    fn pq_payout_profile(&self) -> Option<kaspa_consensus_core::config::params::PqProfile> {
        None
    }

    async fn get_block_template(
        &self,
        wallet_addr: &str,
        remote_app: &str,
        canxium_addr: &str,
    ) -> Result<Block, Box<dyn std::error::Error + Send + Sync>>;

    async fn submit_block(
        &self,
        block: Block,
    ) -> Result<kaspa_rpc_core::SubmitBlockResponse, Box<dyn std::error::Error + Send + Sync>>;

    /// Get balances by addresses (for Prometheus metrics)
    /// Get balances for addresses
    async fn get_balances_by_addresses(
        &self,
        addresses: &[String],
    ) -> Result<Vec<(String, u64)>, Box<dyn std::error::Error + Send + Sync>>;

    /// Positive observation of an accepted selected tip or merged block,
    /// distinct from its reward color. Older adapters can use merged context.
    async fn block_observed(&self, block_hash: &str) -> Result<bool, Box<dyn std::error::Error + Send + Sync>> {
        self.get_current_block_color(block_hash).await.map(|_| true)
    }

    async fn get_current_block_color(&self, block_hash: &str) -> Result<bool, Box<dyn std::error::Error + Send + Sync>>;
}

#[cfg(test)]
mod retention_tests {
    use super::*;
    use crate::mining_state::MiningState;
    use std::sync::Arc;
    use tokio::sync::mpsc;

    fn test_ctx() -> Arc<StratumContext> {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let addr = listener.local_addr().unwrap();
            let accept_handle = tokio::spawn(async move { listener.accept().await });
            let _stream = tokio::net::TcpStream::connect(addr).await.unwrap();
            let (accepted_stream, _) = accept_handle.await.unwrap().unwrap();
            let state = Arc::new(MiningState::new());
            let (tx, _rx) = mpsc::unbounded_channel();
            StratumContext::new("127.0.0.1".to_string(), 12345, accepted_stream, state, tx)
        })
    }

    #[test]
    fn reconciled_accepted_share_updates_worker_and_overall_accounting() {
        let handler = ShareHandler::new("test-instance".to_string());
        let ctx = test_ctx();
        ctx.set_authorized_address("authorized-A".into());
        *ctx.worker_name.lock() = "worker".to_string();
        let mut diff = crate::hasher::KaspaDiff::new();
        diff.set_diff_value(2.0);
        let expected_hash_value = diff.hash_value;
        GetMiningState(&ctx).set_stratum_diff(diff);
        let stats = handler.get_create_stats(&ctx);
        let previous_share = *stats.last_share.lock();

        handler.record_accepted_share(&ctx, &stats);

        assert_eq!(*stats.shares_found.lock(), 1);
        assert_eq!(*stats.var_diff_shares_found.lock(), 1);
        assert_eq!(*stats.shares_diff.lock(), expected_hash_value);
        assert!(*stats.last_share.lock() >= previous_share);
        assert_eq!(*handler.overall.shares_found.lock(), 1);
    }

    #[test]
    fn payout_a_b_a_does_not_revive_an_older_job() {
        let ctx = test_ctx();
        ctx.set_authorized_address("authorized-A".into());
        let (address, epoch) = ctx.authorization_snapshot();
        let job = Job {
            block: Block::from_precomputed_hash(Hash::from_bytes([9; 32]), vec![]),
            pre_pow_hash: Hash::default(),
            payout_address: address,
            authorization_epoch: epoch,
        };
        assert!(job_matches_authorization(&ctx, &job));
        ctx.set_authorized_address("authorized-B".into());
        assert!(!job_matches_authorization(&ctx, &job));
        ctx.set_authorized_address("authorized-A".into());
        assert!(!job_matches_authorization(&ctx, &job), "returning to the same payout must not revive old work");
    }

    #[test]
    fn set_client_vardiff_does_not_recreate_pruned_stats() {
        let handler = ShareHandler::new("test-instance".to_string());
        let ctx = test_ctx();
        *ctx.worker_name.lock() = "ghost".to_string();
        *ctx.wallet_addr.lock() = "kaspatest:ghost".to_string();

        handler.get_create_stats(&ctx);
        assert_eq!(handler.stats.lock().len(), 1);

        handler.stats.lock().clear();
        assert!(handler.stats.lock().is_empty());

        let previous = handler.set_client_vardiff(&ctx, 512.0);
        assert_eq!(previous, 0.0, "vardiff should fall back to mining-state diff when stats were pruned");
        assert!(handler.stats.lock().is_empty(), "job/vardiff paths must not recreate pruned stats");

        handler.get_create_stats(&ctx);
        assert_eq!(handler.stats.lock().len(), 1, "authorize/submit lifecycle may recreate stats");
    }

    #[test]
    fn duplicate_worker_names_keep_wallet_stats_and_share_dedup_separate() {
        let handler = ShareHandler::new("test-instance".to_string());
        let first = test_ctx();
        *first.worker_name.lock() = "rig-01".to_string();
        *first.wallet_addr.lock() = "kaspatest:wallet-a".to_string();
        let second = test_ctx();
        *second.worker_name.lock() = "rig-01".to_string();
        *second.wallet_addr.lock() = "kaspatest:wallet-b".to_string();
        let first_stats = handler.get_create_stats(&first);
        let second_stats = handler.get_create_stats(&second);
        assert_eq!(handler.stats.lock().len(), 2);
        assert!(!Arc::ptr_eq(&first_stats.shares_found, &second_stats.shares_found));
        let reconnect = test_ctx();
        *reconnect.worker_name.lock() = "rig-01".to_string();
        *reconnect.wallet_addr.lock() = "kaspatest:wallet-a".to_string();
        let reconnect_stats = handler.get_create_stats(&reconnect);
        assert!(Arc::ptr_eq(&first_stats.shares_found, &reconnect_stats.shares_found));
        let hash = Hash::from_bytes([1; 32]);
        let first_key = duplicate_submission_key("kaspatest:wallet-a", "rig-01", &hash);
        let second_key = duplicate_submission_key("kaspatest:wallet-b", "rig-01", &hash);
        let reconnect_key = duplicate_submission_key("kaspatest:wallet-a", "rig-01", &hash);
        let other_hash_key = duplicate_submission_key("kaspatest:wallet-a", "rig-01", &Hash::from_bytes([2; 32]));
        assert_ne!(first_key, second_key);
        assert_eq!(first_key, reconnect_key);
        assert_ne!(first_key, other_hash_key);

        // The same worker name and submitted block hash on two wallets must
        // reserve independently; a reconnect to wallet A remains a duplicate.
        let mut guard = DuplicateSubmitGuard::new(Duration::from_secs(180), 8);
        let now = Instant::now();
        assert_eq!(guard.reserve(first_key.clone(), now), None);
        assert_eq!(guard.reserve(second_key, now), None);
        assert_eq!(guard.reserve(reconnect_key, now), Some(DuplicateSubmitOutcome::InFlight));
    }

    #[test]
    fn duplicate_guard_prunes_expired_entries_behind_refreshed_outcomes() {
        let mut guard = DuplicateSubmitGuard::new(Duration::from_secs(180), 3);
        let start = Instant::now();
        let first = "first-share".to_string();
        let second = "second-share".to_string();
        assert_eq!(guard.reserve(first.clone(), start), None);
        assert_eq!(guard.reserve(second.clone(), start + Duration::from_secs(10)), None);
        guard.set_outcome(&first, start + Duration::from_secs(100), DuplicateSubmitOutcome::Accepted);
        assert_eq!(guard.reserve("third-share".to_string(), start + Duration::from_secs(191)), None);
        assert_eq!(guard.reserve(second, start + Duration::from_secs(192)), None);
        assert_eq!(guard.reserve(first, start + Duration::from_secs(192)), Some(DuplicateSubmitOutcome::Accepted));
    }

    #[test]
    fn duplicate_guard_evicts_oldest_live_entry_after_outcome_refresh() {
        let mut guard = DuplicateSubmitGuard::new(Duration::from_secs(180), 2);
        let start = Instant::now();
        let first = "first-share".to_string();
        assert_eq!(guard.reserve(first.clone(), start), None);
        assert_eq!(guard.reserve("second-share".to_string(), start + Duration::from_secs(10)), None);
        guard.set_outcome(&first, start + Duration::from_secs(100), DuplicateSubmitOutcome::Accepted);
        assert_eq!(guard.reserve("third-share".to_string(), start + Duration::from_secs(101)), None);
        assert_eq!(guard.reserve(first, start + Duration::from_secs(102)), Some(DuplicateSubmitOutcome::Accepted));
    }

    #[test]
    fn duplicate_guard_bounds_stale_generations_under_hot_refresh_and_forget() {
        let start = Instant::now();
        let mut refreshed = DuplicateSubmitGuard::new(Duration::from_secs(180), 2);
        assert_eq!(refreshed.reserve("old-live".into(), start), None);
        assert_eq!(refreshed.reserve("hot-retry".into(), start + Duration::from_secs(1)), None);
        for second in 2..=100u64 {
            refreshed.set_outcome(
                "hot-retry",
                start + Duration::from_secs(second),
                DuplicateSubmitOutcome::Unconfirmed {
                    actual_hash: Hash::from_bytes([9; 32]),
                    was_duplicate: false,
                    nonce: 17,
                    blue_score: 0,
                },
            );
        }
        assert!(refreshed.order.len() <= refreshed.max_entries.saturating_mul(2));
        assert_eq!(refreshed.get("old-live", start + Duration::from_secs(101)), Some(DuplicateSubmitOutcome::InFlight));
        assert!(matches!(
            refreshed.get("hot-retry", start + Duration::from_secs(101)),
            Some(DuplicateSubmitOutcome::Unconfirmed { .. })
        ));

        let mut forgotten = DuplicateSubmitGuard::new(Duration::from_secs(180), 2);
        assert_eq!(forgotten.reserve("old-live".into(), start), None);
        for index in 0..100u64 {
            let key = format!("temporary-{index}");
            assert_eq!(forgotten.reserve(key.clone(), start + Duration::from_secs(index + 1)), None);
            forgotten.forget(&key);
        }
        assert!(forgotten.order.len() <= forgotten.max_entries.saturating_mul(2));
        assert_eq!(forgotten.get("old-live", start + Duration::from_secs(101)), Some(DuplicateSubmitOutcome::InFlight));
    }

    #[test]
    fn concurrent_duplicate_submissions_reserve_only_one_acceptance_path() {
        const SUBMITTERS: usize = 16;
        let guard = Arc::new(Mutex::new(DuplicateSubmitGuard::new(Duration::from_secs(180), 32)));
        let barrier = Arc::new(std::sync::Barrier::new(SUBMITTERS));
        let handles: Vec<_> = (0..SUBMITTERS)
            .map(|_| {
                let guard = Arc::clone(&guard);
                let barrier = Arc::clone(&barrier);
                std::thread::spawn(move || {
                    barrier.wait();
                    guard.lock().reserve("same-wallet|same-worker|0011223344556677".to_string(), Instant::now())
                })
            })
            .collect();
        let outcomes: Vec<_> = handles.into_iter().map(|handle| handle.join().unwrap()).collect();
        assert_eq!(outcomes.iter().filter(|outcome| outcome.is_none()).count(), 1);
        assert_eq!(outcomes.iter().filter(|outcome| **outcome == Some(DuplicateSubmitOutcome::InFlight)).count(), SUBMITTERS - 1);
        let now = Instant::now();
        guard.lock().set_outcome("same-wallet|same-worker|0011223344556677", now, DuplicateSubmitOutcome::Accepted);
        assert_eq!(
            guard.lock().reserve("same-wallet|same-worker|0011223344556677".to_string(), now),
            Some(DuplicateSubmitOutcome::Accepted)
        );
    }
}

#[cfg(test)]
mod node_submit_outcome_tests {
    use super::*;

    #[test]
    fn definitive_node_rejection_is_distinct_from_unknown_submit_outcome() {
        assert_eq!(classify_node_rejection("Block rejected by node: Reject(BlockInvalid)"), Some(NodeRejection::Invalid));
        assert_eq!(classify_node_rejection("Block rejected by node: Reject(IsInIBD)"), Some(NodeRejection::TemporarilyUnavailable));
        assert_eq!(
            classify_node_rejection("Block rejected by node: Reject(RouteIsFull)"),
            Some(NodeRejection::TemporarilyUnavailable)
        );
        assert_eq!(classify_node_rejection("Failed to submit block: node operation timed out"), None);
        assert_eq!(classify_node_rejection("ErrDuplicateBlock: block already submitted"), None);
        // Local duplicate protection is not an authoritative node-rejection
        // report; it must remain eligible for exact-hash reconciliation.
        assert_eq!(classify_node_rejection("PQ node identity mismatch"), None);
        assert_eq!(
            classify_node_rejection("Failed to submit block: Block rejected by node: Reject(BlockInvalid)"),
            Some(NodeRejection::Invalid)
        );
        let future_rejection = "Failed to submit block: Block rejected by node: Reject(FutureReason)";
        assert_eq!(classify_node_rejection(future_rejection), Some(NodeRejection::Invalid));
        assert!(!submit_error_may_have_been_accepted(future_rejection));

        for explicit_rejection in [
            "Block rejected by node: Reject(BlockInvalid)",
            "Block rejected by node: Reject(IsInIBD)",
            "Block rejected by node: Reject(RouteIsFull)",
        ] {
            assert!(
                !submit_error_may_have_been_accepted(explicit_rejection),
                "an explicit node rejection must not be reconciled as a lost acknowledgement"
            );
        }
        assert!(submit_error_may_have_been_accepted("Failed to submit block: node operation timed out"));
        assert!(submit_error_may_have_been_accepted("ErrDuplicateBlock: block already submitted"));
        // A block the bridge never sent cannot have been accepted: it must be
        // released for a fresh submission, not parked as Unconfirmed.
        let not_sent = format!("{} node reconnect busy", crate::kaspaapi::BLOCK_NOT_SENT);
        assert_eq!(classify_node_rejection(&not_sent), Some(NodeRejection::TemporarilyUnavailable));
        assert!(!submit_error_may_have_been_accepted(&not_sent));
        let identity = format!("{} PQ node identity mismatch", crate::kaspaapi::BLOCK_NOT_SENT);
        assert_eq!(classify_node_rejection(&identity), Some(NodeRejection::TemporarilyUnavailable));

        let mut guard = DuplicateSubmitGuard::new(Duration::from_secs(180), 5);
        let now = Instant::now();
        assert_eq!(guard.reserve("retry-after-ibd".into(), now), None);
        guard.forget("retry-after-ibd");
        assert!(guard.get("retry-after-ibd", now).is_none());
        assert_eq!(guard.reserve("retry-after-ibd".into(), now), None);
        assert!(matches!(guard.get("retry-after-ibd", now), Some(DuplicateSubmitOutcome::InFlight)));
    }
}

#[cfg(test)]
mod share_target_boundary_tests {
    use super::*;

    #[test]
    fn pool_target_is_inclusive_and_zero_is_never_accepted() {
        let target = BigUint::from(7u8);
        assert!(meets_pool_share_target(&BigUint::from(6u8), &target));
        assert!(meets_pool_share_target(&target, &target));
        assert!(!meets_pool_share_target(&BigUint::from(8u8), &target));
        assert!(!meets_pool_share_target(&BigUint::zero(), &BigUint::zero()));
        assert!(!meets_pool_share_target(&target, &BigUint::zero()));
    }
}

#[cfg(test)]
mod canonical_pow_tests {
    use super::*;

    #[test]
    fn changing_submitted_nonce_recomputes_the_cached_block_hash() {
        let mut header = (*Block::from_precomputed_hash(Hash::from_bytes([6; 32]), vec![]).header).clone();
        let previous_hash = header.hash;
        header.nonce = 17;
        header.finalize();

        let block = Block::from_header(header);
        assert_ne!(block.hash(), previous_hash);
        assert_eq!(block.hash(), kaspa_consensus_core::hashing::header::hash(&block.header));
    }

    #[test]
    fn signed_compact_mantissa_is_not_an_accepted_network_target() {
        let mut header = (*Block::from_precomputed_hash(Hash::from_bytes([5; 32]), vec![]).header).clone();
        header.bits = 0x1e800001; // Sign bit set; canonical decoder returns zero.
        let (accepted, _) = kaspa_pow::State::new(&header).check_pow(0);
        assert!(!accepted, "consensus rejects negative compact targets");
        assert!(
            !crate::hasher::calculate_target(header.bits as u64).is_zero(),
            "the legacy BigUint diagnostic does not enforce the sign bit"
        );
    }
}

#[cfg(test)]
mod duplicate_guard_tests {
    use super::*;

    #[test]
    fn lost_acknowledgement_reuses_exact_original_header_and_nonce() {
        let block = Block::from_precomputed_hash(Hash::from_bytes([7; 32]), vec![]);
        let first = submitted_block_hash(&block, 17);
        assert_eq!(first, submitted_block_hash(&block, 17));
        assert_ne!(first, submitted_block_hash(&block, 18));

        // The pre-PoW hash excludes timestamp; the submitted block identity must not.
        let mut later_header = (*block.header).clone();
        later_header.timestamp += 1;
        let later = Block::from_header(later_header);
        assert_ne!(first, submitted_block_hash(&later, 17));
        assert_ne!(
            duplicate_submission_key("wallet-a", "worker", &first),
            duplicate_submission_key("wallet-a", "worker", &submitted_block_hash(&later, 17))
        );
    }

    #[test]
    fn distinct_templates_never_collide_on_worker_job_id_and_nonce() {
        let a = duplicate_submission_key("wallet-a", "worker", &Hash::from_bytes([1; 32]));
        let b = duplicate_submission_key("wallet-a", "worker", &Hash::from_bytes([2; 32]));
        let other_wallet = duplicate_submission_key("wallet-b", "worker", &Hash::from_bytes([1; 32]));
        assert_ne!(a, b);
        assert_ne!(a, other_wallet);
        assert_eq!(a, duplicate_submission_key("wallet-a", "worker", &Hash::from_bytes([1; 32])));
    }

    #[test]
    fn fallback_pool_share_and_correct_job_share_one_reservation() {
        let requested = duplicate_submission_key("wallet-a", "worker", &Hash::from_bytes([1; 32]));
        let actual = duplicate_submission_key("wallet-a", "worker", &Hash::from_bytes([2; 32]));
        let now = Instant::now();
        let later = now + Duration::from_secs(1);
        let mut guard = DuplicateSubmitGuard::new(Duration::from_secs(180), 10);

        // Wrong job ID first, then another wrong ID while the actual header is
        // still in flight: only one request may own the validated header.
        assert_eq!(guard.reserve(requested.clone(), now), None);
        assert_eq!(guard.move_reservation(&requested, actual.clone(), now), None);
        let second_requested = duplicate_submission_key("wallet-a", "worker", &Hash::from_bytes([3; 32]));
        assert_eq!(guard.reserve(second_requested.clone(), later), None);
        assert_eq!(guard.move_reservation(&second_requested, actual.clone(), later), Some(DuplicateSubmitOutcome::InFlight));
        assert_eq!(guard.get(&second_requested, later), None);

        // Once accepted, a correct-job retry and a repeated wrong-job retry
        // both resolve to the same accepted header without another credit.
        guard.set_outcome(&actual, later, DuplicateSubmitOutcome::Accepted);
        assert_eq!(guard.reserve(actual.clone(), later), Some(DuplicateSubmitOutcome::Accepted));
        assert_eq!(guard.reserve(requested.clone(), later), None);
        assert_eq!(guard.move_reservation(&requested, actual.clone(), later), Some(DuplicateSubmitOutcome::Accepted));
        assert_eq!(guard.get(&requested, later), None);
        assert_eq!(guard.get(&actual, later), Some(DuplicateSubmitOutcome::Accepted));
    }

    #[test]
    fn unconfirmed_fallback_retains_actual_submitted_hash() {
        let requested = Block::from_precomputed_hash(Hash::from_bytes([1; 32]), vec![]);
        let mut earlier_header = (*requested.header).clone();
        earlier_header.timestamp += 1;
        let earlier = Block::from_header(earlier_header);
        let requested_hash = submitted_block_hash(&requested, 17);
        let actual_hash = submitted_block_hash(&earlier, 17);
        assert_ne!(requested_hash, actual_hash);
        let requested_key = duplicate_submission_key("wallet-a", "worker", &requested_hash);
        let actual_key = duplicate_submission_key("wallet-a", "worker", &actual_hash);
        let now = Instant::now();
        let mut guard = DuplicateSubmitGuard::new(Duration::from_secs(180), 10);
        assert_eq!(guard.reserve(requested_key.clone(), now), None);
        assert_eq!(guard.move_reservation(&requested_key, actual_key.clone(), now), None);
        let outcome = DuplicateSubmitOutcome::Unconfirmed {
            actual_hash,
            was_duplicate: false,
            nonce: 17,
            blue_score: earlier.header.blue_score,
        };
        guard.set_outcome(&actual_key, now, outcome);
        assert_eq!(guard.get(&requested_key, now), None);

        // The original wrong job ID must reconcile the same actual block.
        let retry = now + Duration::from_secs(1);
        assert_eq!(guard.reserve_or_claim(requested_key.clone(), retry), None);
        assert_eq!(guard.move_reservation(&requested_key, actual_key.clone(), retry), Some(outcome));
        assert_eq!(guard.get(&requested_key, retry), None);
        assert_eq!(guard.reserve_or_claim(actual_key.clone(), retry), Some(DuplicateSubmitOutcome::InFlight));
        guard.set_outcome(&actual_key, retry, DuplicateSubmitOutcome::Accepted);
        assert_eq!(guard.reserve_or_claim(actual_key.clone(), retry), Some(DuplicateSubmitOutcome::Accepted));
        assert_eq!(guard.reserve_or_claim(requested_key.clone(), retry), None);
        assert_eq!(guard.move_reservation(&requested_key, actual_key, retry), Some(DuplicateSubmitOutcome::Accepted));
    }

    #[test]
    fn retry_stays_in_flight_until_result_is_recorded() {
        let mut guard = DuplicateSubmitGuard::new(Duration::from_secs(180), 10);
        let now = Instant::now();
        let key = "worker|3|0001".to_string();
        assert_eq!(guard.reserve(key.clone(), now), None);
        assert!(matches!(guard.get(&key, now), Some(DuplicateSubmitOutcome::InFlight)));
        let outcome = DuplicateSubmitOutcome::Unconfirmed {
            actual_hash: Hash::from_bytes([3; 32]),
            was_duplicate: true,
            nonce: 17,
            blue_score: 0,
        };
        guard.set_outcome(&key, now, outcome);
        assert_eq!(guard.claim_unconfirmed(&key, now), Some(outcome));
        assert_eq!(guard.get(&key, now), Some(DuplicateSubmitOutcome::InFlight));
        assert_eq!(guard.claim_unconfirmed(&key, now), Some(DuplicateSubmitOutcome::InFlight));
        guard.set_outcome(&key, now, outcome);
        assert_eq!(guard.claim_unconfirmed(&key, now), Some(outcome));
        guard.set_outcome(&key, now, DuplicateSubmitOutcome::Accepted);
        assert_eq!(guard.get(&key, now), Some(DuplicateSubmitOutcome::Accepted));
        assert!(guard.get("worker|3|0002", now).is_none());
    }

    #[test]
    fn low_diff_can_be_rechecked_after_vardiff_target_changes() {
        let pow = BigUint::from(10u8);
        let old_target = BigUint::from(9u8);
        let new_target = BigUint::from(11u8);
        assert!(!meets_pool_share_target(&pow, &old_target));
        assert!(meets_pool_share_target(&pow, &new_target));

        let mut guard = DuplicateSubmitGuard::new(Duration::from_secs(180), 10);
        let key = "wallet-a|worker|same-header".to_string();
        let now = Instant::now();
        assert_eq!(guard.reserve(key.clone(), now), None);

        // handle_submit forgets the target-relative LowDiff result. The same
        // immutable block identity can therefore be checked against the new target.
        guard.forget(&key);
        assert_eq!(guard.reserve(key, now + Duration::from_secs(1)), None);
    }

    #[test]
    fn refreshed_outcome_moves_to_fifo_tail_for_ttl_pruning() {
        let start = Instant::now();
        let mut guard = DuplicateSubmitGuard::new(Duration::from_secs(10), 10);
        assert_eq!(guard.reserve("a".into(), start), None);
        assert_eq!(guard.reserve("b".into(), start + Duration::from_secs(1)), None);
        guard.set_outcome("a", start + Duration::from_secs(9), DuplicateSubmitOutcome::Accepted);
        assert_eq!(guard.order.iter().map(|(key, _)| key.as_str()).collect::<Vec<_>>(), vec!["a", "b", "a"]);
        assert_eq!(guard.get("b", start + Duration::from_secs(12)), None);
        assert_eq!(guard.get("a", start + Duration::from_secs(12)), Some(DuplicateSubmitOutcome::Accepted));
    }
}

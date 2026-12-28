use lru::LruCache;
use prometheus::proto::MetricFamily;
#[cfg(feature = "rkstratum_cpu_miner")]
use prometheus::{Counter, register_counter};
use prometheus::{CounterVec, Gauge, GaugeVec, register_counter_vec, register_gauge, register_gauge_vec};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::num::NonZeroUsize;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use tokio::time::timeout;

use crate::app_config::BridgeConfig;
use crate::net_utils::bind_addr_from_port;
use std::path::PathBuf;

/// Worker labels for Prometheus metrics
const WORKER_LABELS: &[&str] = &["instance", "worker", "miner", "wallet", "ip"];

// Each retention cache has a process-wide budget across all bridge instances.
// Each worker tuple can create ten children, so bound tuples rather than just individual label lengths.
const SESSION_SERIES_LIMIT: NonZeroUsize = NonZeroUsize::new(512).unwrap();
const MAX_MINER_LABEL_BYTES: usize = 128;
const MAX_WORKER_LABEL_BYTES: usize = 128;
const INVALID_SHARE_TYPES: [&str; 4] = ["stale", "duplicate", "invalid", "weak"];

type SeriesHistory<const N: usize> = parking_lot::Mutex<LruCache<[String; N], ()>>;

// Serialize eviction and metric updates so a concurrent writer cannot recreate an
// evicted child outside the budget.
fn with_retained_series<const N: usize>(
    history: &SeriesHistory<N>,
    labels: [&str; N],
    evict: impl FnOnce(&[String; N]),
    update: impl FnOnce(),
) {
    let mut history = history.lock();
    let key = labels.map(str::to_owned);
    if history.get(&key).is_none()
        && let Some((old, ())) = history.push(key, ())
    {
        evict(&old);
    }
    update();
}

static WORKER_SERIES: OnceLock<SeriesHistory<5>> = OnceLock::new();
static ERROR_SERIES: OnceLock<SeriesHistory<3>> = OnceLock::new();
static BALANCE_SERIES: OnceLock<SeriesHistory<2>> = OnceLock::new();

fn session_history<const N: usize>() -> SeriesHistory<N> {
    parking_lot::Mutex::new(LruCache::new(SESSION_SERIES_LIMIT))
}

/// Invalid share type labels
const INVALID_LABELS: &[&str] = &["instance", "worker", "miner", "wallet", "ip", "type"];

/// Block labels
const BLOCK_LABELS: &[&str] = &["instance", "worker", "miner", "wallet", "ip", "nonce", "bluescore", "timestamp", "hash"];

/// Maximum number of recent mined-block series retained in `ks_mined_blocks_gauge`.
///
/// Each mined block carries unique `hash`/`nonce`/`timestamp` labels, so without a cap the gauge
/// would grow one permanent series per block. Older series are evicted past this bound;
/// the monotonic `ks_blocks_mined` counter preserves the true lifetime block total.
pub const BLOCK_GAUGE_HISTORY_LIMIT: usize = 512;

/// Error labels
const ERROR_LABELS: &[&str] = &["instance", "wallet", "error"];

/// Balance labels
const BALANCE_LABELS: &[&str] = &["instance", "wallet"];

/// Share counter - number of valid shares found by worker
static SHARE_COUNTER: OnceLock<CounterVec> = OnceLock::new();
static SHARE_TOTAL: OnceLock<CounterVec> = OnceLock::new();

/// Share difficulty counter - total difficulty of shares found by worker
static SHARE_DIFF_COUNTER: OnceLock<CounterVec> = OnceLock::new();

/// Invalid share counter - number of invalid/stale/duplicate/weak shares
static INVALID_COUNTER: OnceLock<CounterVec> = OnceLock::new();

/// Block counter - number of blocks mined
static BLOCK_COUNTER: OnceLock<CounterVec> = OnceLock::new();

static BLOCK_ACCEPTED_COUNTER: OnceLock<CounterVec> = OnceLock::new();

static BLOCK_NOT_CONFIRMED_BLUE_COUNTER: OnceLock<CounterVec> = OnceLock::new();

/// Block gauge - unique instances per block mined
static BLOCK_GAUGE: OnceLock<GaugeVec> = OnceLock::new();

/// Insertion-ordered history of `ks_mined_blocks_gauge` label sets (newest first), used to evict
/// the oldest series once `BLOCK_GAUGE_HISTORY_LIMIT` is exceeded.
static BLOCK_GAUGE_LABEL_HISTORY: OnceLock<parking_lot::Mutex<VecDeque<Vec<String>>>> = OnceLock::new();

/// Disconnect counter - number of disconnects by worker
static DISCONNECT_COUNTER: OnceLock<CounterVec> = OnceLock::new();

/// Stratum connections closed because every connection slot was taken
static REJECTED_CONNECTIONS: OnceLock<prometheus::IntCounter> = OnceLock::new();

fn rejected_connections() -> &'static prometheus::IntCounter {
    REJECTED_CONNECTIONS.get_or_init(|| {
        prometheus::register_int_counter!(
            "ks_stratum_connections_rejected_total",
            "Stratum connections closed at the connection limit"
        )
        .unwrap()
    })
}

/// Job counter - number of jobs sent to miner
static JOB_COUNTER: OnceLock<CounterVec> = OnceLock::new();

/// Balance gauge - wallet balance for connected workers
static BALANCE_GAUGE: OnceLock<GaugeVec> = OnceLock::new();

/// Error counter - errors by worker
static ERROR_BY_WALLET: OnceLock<CounterVec> = OnceLock::new();

/// Estimated network hashrate gauge
static ESTIMATED_NETWORK_HASHRATE: OnceLock<Gauge> = OnceLock::new();

/// Network difficulty gauge
static NETWORK_DIFFICULTY: OnceLock<Gauge> = OnceLock::new();

/// Network block count gauge
static NETWORK_BLOCK_COUNT: OnceLock<Gauge> = OnceLock::new();

/// Worker start time gauge (Unix timestamp in seconds)
static WORKER_START_TIME: OnceLock<GaugeVec> = OnceLock::new();

/// Worker current difficulty gauge (current mining difficulty assigned to worker)
static WORKER_CURRENT_DIFFICULTY: OnceLock<GaugeVec> = OnceLock::new();

/// Last activity recorded for a worker on authorization or share submission
/// Key: "instance:worker:wallet", Value: Instant of last activity
type ActivityHistory = parking_lot::Mutex<LruCache<String, Instant>>;
static WORKER_LAST_ACTIVITY: OnceLock<ActivityHistory> = OnceLock::new();

fn worker_activity() -> &'static ActivityHistory {
    WORKER_LAST_ACTIVITY.get_or_init(|| parking_lot::Mutex::new(LruCache::new(SESSION_SERIES_LIMIT)))
}

/// Bridge start time - tracks when the bridge started (for uptime calculation)
static BRIDGE_START_TIME: OnceLock<Instant> = OnceLock::new();

// ---------------------------
// Internal CPU miner metrics (feature-gated)
// ---------------------------
#[cfg(feature = "rkstratum_cpu_miner")]
static INTERNAL_CPU_HASHES_TRIED_TOTAL: OnceLock<Counter> = OnceLock::new();
#[cfg(feature = "rkstratum_cpu_miner")]
static INTERNAL_CPU_BLOCKS_SUBMITTED_TOTAL: OnceLock<Counter> = OnceLock::new();
#[cfg(feature = "rkstratum_cpu_miner")]
static INTERNAL_CPU_BLOCKS_ACCEPTED_TOTAL: OnceLock<Counter> = OnceLock::new();
#[cfg(feature = "rkstratum_cpu_miner")]
static INTERNAL_CPU_HASHRATE_GHS: OnceLock<Gauge> = OnceLock::new();
#[cfg(feature = "rkstratum_cpu_miner")]
static INTERNAL_CPU_MINING_ADDRESS: OnceLock<String> = OnceLock::new();
#[cfg(feature = "rkstratum_cpu_miner")]
static INTERNAL_CPU_RECENT_BLOCKS: OnceLock<parking_lot::Mutex<VecDeque<InternalCpuBlock>>> = OnceLock::new();
#[cfg(feature = "rkstratum_cpu_miner")]
const INTERNAL_CPU_RECENT_BLOCKS_LIMIT: usize = 256;

/// Initialize Prometheus metrics
pub fn init_metrics() {
    // Record bridge start time for uptime calculation
    BRIDGE_START_TIME.get_or_init(Instant::now);
    rejected_connections();
    SHARE_COUNTER.get_or_init(|| {
        register_counter_vec!("ks_valid_share_counter", "Number of shares found by worker over time", WORKER_LABELS).unwrap()
    });

    SHARE_TOTAL.get_or_init(|| {
        register_counter_vec!("ks_valid_shares_total", "Lifetime valid shares by bridge instance", &["instance"]).unwrap()
    });

    SHARE_DIFF_COUNTER.get_or_init(|| {
        register_counter_vec!("ks_valid_share_diff_counter", "Total difficulty of shares found by worker over time", WORKER_LABELS)
            .unwrap()
    });

    INVALID_COUNTER.get_or_init(|| {
        register_counter_vec!("ks_invalid_share_counter", "Number of stale shares found by worker over time", INVALID_LABELS).unwrap()
    });

    BLOCK_COUNTER.get_or_init(|| register_counter_vec!("ks_blocks_mined", "Number of blocks mined over time", WORKER_LABELS).unwrap());

    BLOCK_ACCEPTED_COUNTER.get_or_init(|| {
        register_counter_vec!(
            "ks_blocks_accepted_by_node",
            "Number of blocks accepted by the connected Kaspa node (may later be red)",
            WORKER_LABELS
        )
        .unwrap()
    });

    BLOCK_NOT_CONFIRMED_BLUE_COUNTER.get_or_init(|| {
        register_counter_vec!(
            "ks_blocks_not_confirmed_blue",
            "Number of node-accepted blocks that were not confirmed blue within the confirmation window",
            WORKER_LABELS
        )
        .unwrap()
    });

    BLOCK_GAUGE.get_or_init(|| {
        register_gauge_vec!("ks_mined_blocks_gauge", "Gauge containing 1 unique instance per block mined", BLOCK_LABELS).unwrap()
    });

    DISCONNECT_COUNTER.get_or_init(|| {
        register_counter_vec!("ks_worker_disconnect_counter", "Number of disconnects by worker", WORKER_LABELS).unwrap()
    });

    JOB_COUNTER.get_or_init(|| {
        register_counter_vec!("ks_worker_job_counter", "Number of jobs sent to the miner by worker over time", WORKER_LABELS).unwrap()
    });

    BALANCE_GAUGE.get_or_init(|| {
        register_gauge_vec!(
            "ks_balance_by_wallet_gauge",
            "Gauge representing the wallet balance for connected workers",
            BALANCE_LABELS
        )
        .unwrap()
    });

    ERROR_BY_WALLET
        .get_or_init(|| register_counter_vec!("ks_worker_errors", "Gauge representing errors by worker", ERROR_LABELS).unwrap());

    ESTIMATED_NETWORK_HASHRATE.get_or_init(|| {
        register_gauge!("ks_estimated_network_hashrate_gauge", "Gauge representing the estimated network hashrate").unwrap()
    });

    NETWORK_DIFFICULTY
        .get_or_init(|| register_gauge!("ks_network_difficulty_gauge", "Gauge representing the network difficulty").unwrap());

    NETWORK_BLOCK_COUNT
        .get_or_init(|| register_gauge!("ks_network_block_count", "Gauge representing the network block count").unwrap());

    WORKER_START_TIME.get_or_init(|| {
        register_gauge_vec!("ks_worker_start_time", "Unix timestamp (seconds) when worker first connected", WORKER_LABELS).unwrap()
    });

    WORKER_CURRENT_DIFFICULTY.get_or_init(|| {
        register_gauge_vec!("ks_worker_current_difficulty", "Current mining difficulty assigned to worker", WORKER_LABELS).unwrap()
    });

    // Internal CPU miner metrics (no labels; there is only one internal miner per process)
    #[cfg(feature = "rkstratum_cpu_miner")]
    {
        INTERNAL_CPU_HASHES_TRIED_TOTAL.get_or_init(|| {
            register_counter!("ks_internal_cpu_hashes_tried_total", "Total hashes tried by the internal CPU miner since process start")
                .unwrap()
        });
        INTERNAL_CPU_BLOCKS_SUBMITTED_TOTAL.get_or_init(|| {
            register_counter!(
                "ks_internal_cpu_blocks_submitted_total",
                "Total blocks submitted by the internal CPU miner since process start"
            )
            .unwrap()
        });
        INTERNAL_CPU_BLOCKS_ACCEPTED_TOTAL.get_or_init(|| {
            register_counter!(
                "ks_internal_cpu_blocks_accepted_total",
                "Total blocks accepted by the connected Kaspa node from the internal CPU miner since process start"
            )
            .unwrap()
        });
        INTERNAL_CPU_HASHRATE_GHS
            .get_or_init(|| register_gauge!("ks_internal_cpu_hashrate_ghs", "Internal CPU miner hashrate (GH/s)").unwrap());
    }
}

/// Update internal CPU miner metrics from a snapshot.
/// Values should be monotonically increasing counts; this function converts them to Prometheus counters.
#[cfg(feature = "rkstratum_cpu_miner")]
pub fn record_internal_cpu_miner_snapshot(hashes_tried: u64, blocks_submitted: u64, blocks_accepted: u64, hashrate_ghs: f64) {
    // Ensure metrics are registered even if the prom server hasn't started yet.
    init_metrics();

    if let Some(c) = INTERNAL_CPU_HASHES_TRIED_TOTAL.get() {
        let current = c.get() as u64;
        if hashes_tried > current {
            c.inc_by((hashes_tried - current) as f64);
        }
    }
    if let Some(c) = INTERNAL_CPU_BLOCKS_SUBMITTED_TOTAL.get() {
        let current = c.get() as u64;
        if blocks_submitted > current {
            c.inc_by((blocks_submitted - current) as f64);
        }
    }
    if let Some(c) = INTERNAL_CPU_BLOCKS_ACCEPTED_TOTAL.get() {
        let current = c.get() as u64;
        if blocks_accepted > current {
            c.inc_by((blocks_accepted - current) as f64);
        }
    }
    if let Some(g) = INTERNAL_CPU_HASHRATE_GHS.get() {
        let v = if hashrate_ghs.is_finite() && hashrate_ghs >= 0.0 { hashrate_ghs } else { 0.0 };
        g.set(v);
    }
}

/// Store the internal CPU miner reward address for display in `/api/stats`.
/// Best-effort: if called multiple times, only the first value is kept.
#[cfg(feature = "rkstratum_cpu_miner")]
pub fn set_internal_cpu_mining_address(addr: String) {
    let addr = addr.trim().to_string();
    if addr.is_empty() {
        return;
    }
    let _ = INTERNAL_CPU_MINING_ADDRESS.set(addr);
}

#[cfg(feature = "rkstratum_cpu_miner")]
#[derive(Clone, Debug)]
struct InternalCpuBlock {
    timestamp_unix: u64,
    bluescore: u64,
    nonce: u64,
    hash: String,
}

/// Record a recently submitted internal CPU miner block so the dashboard can display it
/// without relying on high-cardinality Prometheus labels.
#[cfg(feature = "rkstratum_cpu_miner")]
pub fn record_internal_cpu_recent_block(hash: String, nonce: u64, bluescore: u64) {
    use std::time::{SystemTime, UNIX_EPOCH};

    if hash.trim().is_empty() {
        return;
    }

    let ts = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();

    let mut q = INTERNAL_CPU_RECENT_BLOCKS
        .get_or_init(|| parking_lot::Mutex::new(VecDeque::with_capacity(INTERNAL_CPU_RECENT_BLOCKS_LIMIT)))
        .lock();

    // De-dupe by hash
    if q.iter().any(|b| b.hash == hash) {
        return;
    }

    q.push_front(InternalCpuBlock { timestamp_unix: ts, bluescore, nonce, hash });
    if q.len() > INTERNAL_CPU_RECENT_BLOCKS_LIMIT {
        q.truncate(INTERNAL_CPU_RECENT_BLOCKS_LIMIT);
    }
}

#[derive(Clone)]
enum HttpMode {
    Aggregated { web_bind: String },
    Instance { instance_id: String, web_bind: String, config_write_token: Option<String> },
}

fn content_type_for_path(path: &str) -> &'static str {
    let p = path.to_ascii_lowercase();
    if p.ends_with(".html") {
        "text/html; charset=utf-8"
    } else if p.ends_with(".css") {
        "text/css; charset=utf-8"
    } else if p.ends_with(".js") {
        "application/javascript; charset=utf-8"
    } else if p.ends_with(".svg") {
        "image/svg+xml"
    } else {
        "application/octet-stream"
    }
}

fn try_read_static_file(url_path: &str) -> Option<(String, Vec<u8>)> {
    // Files are vendored under bridge/static.
    // URL layout expected by the dashboard:
    // - / -> index.html
    // - /raw.html
    // - /static/... -> maps to bridge/static/... (strip leading /static/)
    let rel = match url_path {
        "/" => "index.html".to_string(),
        "/index.html" => "index.html".to_string(),
        "/raw.html" => "raw.html".to_string(),
        p if p.starts_with("/static/") => p.trim_start_matches("/static/").to_string(),
        _ => return None,
    };

    // Prevent path traversal
    if rel.contains("..") || rel.contains('\\') {
        return None;
    }

    // Serve only embedded assets; request paths must never reach the filesystem.
    static STATIC_DIR: include_dir::Dir = include_dir::include_dir!("$CARGO_MANIFEST_DIR/static");

    let file = STATIC_DIR.get_file(&rel)?;
    Some((rel, file.contents().to_vec()))
}

async fn write_response(
    mut stream: tokio::net::TcpStream,
    response: String,
    body_bytes: Option<Vec<u8>>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    use tokio::io::AsyncWriteExt;
    stream.write_all(response.as_bytes()).await?;
    if let Some(body) = body_bytes {
        stream.write_all(&body).await?;
    }
    let _ = stream.shutdown().await;
    Ok(())
}

async fn send_response(
    mut stream: tokio::net::TcpStream,
    response: impl AsRef<[u8]>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    use tokio::io::AsyncWriteExt;
    stream.write_all(response.as_ref()).await?;
    let _ = stream.shutdown().await;
    Ok(())
}

async fn handle_http_request(
    stream: tokio::net::TcpStream,
    request: &str,
    mode: &HttpMode,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let path = request.lines().next().and_then(|line| line.split_whitespace().nth(1)).unwrap_or("/");

    if request.starts_with("GET /metrics") {
        use prometheus::Encoder;
        let encoder = prometheus::TextEncoder::new();
        let metric_families = match mode {
            HttpMode::Aggregated { .. } => prometheus::gather(),
            HttpMode::Instance { instance_id, .. } => filter_metric_families_for_instance(prometheus::gather(), instance_id),
        };
        let mut buf = Vec::new();
        encoder.encode(&metric_families, &mut buf)?;

        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/plain; version=0.0.4\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",
            buf.len(),
            String::from_utf8_lossy(&buf)
        );
        send_response(stream, response).await?;
        return Ok(());
    }

    if request.starts_with("GET /api/status") {
        let kaspad_version = crate::kaspaapi::NODE_STATUS.lock().server_version.clone().unwrap_or_else(|| "-".to_string());
        let status_cfg = get_web_status_config();
        let web_bind = match mode {
            HttpMode::Aggregated { web_bind } => web_bind.clone(),
            HttpMode::Instance { web_bind, .. } => web_bind.clone(),
        };

        let status =
            WebStatusResponse { kaspad_address: status_cfg.kaspad_address, kaspad_version, instances: status_cfg.instances, web_bind };
        let json = serde_json::to_string(&status).unwrap_or_else(|_| "{}".to_string());
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\n\r\n{}",
            json.len(),
            json
        );
        send_response(stream, response).await?;
        return Ok(());
    }

    if request.starts_with("GET /api/stats") {
        let stats = match mode {
            HttpMode::Aggregated { .. } => get_stats_json_all().await,
            HttpMode::Instance { instance_id, .. } => get_stats_json(instance_id).await,
        };
        let json = serde_json::to_string(&stats).unwrap_or_else(|_| "{}".to_string());
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\n\r\n{}",
            json.len(),
            json
        );
        send_response(stream, response).await?;
        return Ok(());
    }

    if matches!(mode, HttpMode::Instance { .. }) && request.starts_with("GET /api/config") {
        let config_json = get_config_json().await;
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\n\r\n{}",
            config_json.len(),
            config_json
        );
        send_response(stream, response).await?;
        return Ok(());
    }

    if let HttpMode::Instance { config_write_token, .. } = mode
        && path == "/api/config"
        && request.starts_with("POST ")
    {
        let Some(body) = config_write_token.as_deref().and_then(|token| authorized_config_body(request, token)) else {
            let json_response = r#"{"success": false, "message": "Config write forbidden"}"#;
            let response = format!(
                "HTTP/1.1 403 Forbidden\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",
                json_response.len(),
                json_response
            );
            send_response(stream, response).await?;
            return Ok(());
        };

        let result = update_config_from_json(body).await;
        let json_response = if result.is_ok() {
            r#"{"success": true, "message": "Config updated successfully. Bridge restart required for changes to take effect."}"#
        } else {
            r#"{"success": false, "message": "Failed to update config"}"#
        };
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",
            json_response.len(),
            json_response
        );
        send_response(stream, response).await?;
        return Ok(());
    }

    if request.starts_with("GET /") {
        if let Some((rel, bytes)) = try_read_static_file(path) {
            let ct = content_type_for_path(&rel);
            let response =
                format!("HTTP/1.1 200 OK\r\nContent-Type: {}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n", ct, bytes.len());
            write_response(stream, response, Some(bytes)).await?;
        } else {
            send_response(stream, "HTTP/1.1 404 Not Found\r\nConnection: close\r\n\r\n").await?;
        }
        return Ok(());
    }

    send_response(stream, "HTTP/1.1 404 Not Found\r\nConnection: close\r\n\r\n").await?;
    Ok(())
}

const READ_TIMEOUT: Duration = Duration::from_secs(10);

async fn handle_one_connection(
    mut stream: tokio::net::TcpStream,
    mode: HttpMode,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    use tokio::io::AsyncReadExt;

    let mut buffer = [0u8; 8192];

    match timeout(READ_TIMEOUT, stream.read(&mut buffer)).await {
        Ok(Ok(0)) => Ok(()),
        Ok(Ok(n)) => {
            let request = String::from_utf8_lossy(&buffer[..n]);
            handle_http_request(stream, &request, &mode).await
        }
        Ok(Err(_)) => Ok(()),
        Err(_) => Ok(()),
    }
}

async fn serve_http_loop(listener: tokio::net::TcpListener, mode: HttpMode) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    loop {
        let (stream, _) = match listener.accept().await {
            Ok(conn) => conn,
            Err(e) => {
                tracing::warn!("TCP accept error on web dashboard: {}", e);
                tokio::time::sleep(Duration::from_millis(50)).await;
                continue;
            }
        };

        let mode = mode.clone();
        tokio::spawn(async move {
            let _ = handle_one_connection(stream, mode).await;
        });
    }
}

pub async fn start_web_server_all(port: &str) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    use std::net::SocketAddr;
    use tokio::net::TcpListener;

    init_metrics();

    let addr_str = bind_addr_from_port(port);
    let addr: SocketAddr = addr_str.parse()?;
    let listener = TcpListener::bind(addr).await?;
    let web_bind_for_status = addr_str.clone();

    tracing::debug!("Hosting aggregated web stats on {}/", addr);
    serve_http_loop(listener, HttpMode::Aggregated { web_bind: web_bind_for_status }).await
}

/// Worker label used for stats/metrics: explicit name or stable default (`asic-{id}`).
pub fn prom_worker_id(ctx: &crate::stratum_context::StratumContext) -> String {
    ctx.effective_worker_name()
}

/// Worker context for metrics
pub struct WorkerContext {
    pub instance_id: String,
    pub worker_name: String,
    pub miner: String,
    pub wallet: String,
    pub ip: String,
}

/// Resolve the `miner` (mining-software) label for a worker.
///
/// The value is sourced from the live connection (`ctx.remote_app`, captured at `mining.subscribe`,
/// which always precedes any share/job) so it is identical across every recording path for a
/// session. Callers historically passed the real app string from some sites and `""` from others,
/// which split each worker across an empty and a populated series — unbounded label churn. The
/// caller-provided `hint` is used only as a fallback when the connection has not reported an app.
fn resolve_miner_label(ctx: &crate::stratum_context::StratumContext, hint: &str) -> String {
    let app = ctx.remote_app.lock();
    miner_label(if app.is_empty() { hint } else { &app }).to_owned()
}

fn miner_label(app: &str) -> &str {
    if app.len() > MAX_MINER_LABEL_BYTES { "other" } else { app }
}

// A dot separates authorization fields and cannot appear in a worker name on the wire.
// Keep long names distinct without growing the Prometheus labels or activity keys.
fn metric_worker_name(name: &str) -> String {
    if name.len() <= MAX_WORKER_LABEL_BYTES {
        return name.to_owned();
    }
    use blake2::{Blake2s256, Digest};
    let digest = Blake2s256::digest(name.as_bytes());
    let suffix = hex::encode(&digest[..16]);
    let mut end = MAX_WORKER_LABEL_BYTES - 1 - suffix.len();
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}.{suffix}", &name[..end])
}

impl WorkerContext {
    fn label_values(&self) -> [&str; 5] {
        [&self.instance_id, &self.worker_name, miner_label(&self.miner), &self.wallet, &self.ip]
    }

    pub fn labels(&self) -> Vec<&str> {
        self.label_values().to_vec()
    }

    fn activity_key(&self) -> String {
        format!("{}:{}:{}", self.instance_id, &self.worker_name, self.wallet)
    }

    /// Build Prometheus worker labels from a live Stratum connection.
    pub fn from_stratum(instance_id: &str, ctx: &crate::stratum_context::StratumContext, miner: &str) -> Self {
        Self::from_stratum_parts(instance_id, &prom_worker_id(ctx), ctx, miner)
    }

    /// Build Prometheus worker labels when the stats key is already known.
    pub fn from_stratum_parts(
        instance_id: &str,
        worker_name: &str,
        ctx: &crate::stratum_context::StratumContext,
        miner: &str,
    ) -> Self {
        Self {
            instance_id: instance_id.to_string(),
            worker_name: metric_worker_name(worker_name),
            miner: resolve_miner_label(ctx, miner),
            wallet: ctx.wallet_addr.lock().clone(),
            // Host only — the ephemeral remote *port* changes on every reconnect, minting a fresh
            // time series per connection and growing the metrics endpoint without bound. The host
            // alone is bounded by the real client fleet.
            ip: ctx.remote_addr().to_string(),
        }
    }
}

/// Build Prometheus worker labels from a Stratum session (stable name, no empty `worker` label).
pub fn worker_context(instance_id: &str, ctx: &crate::stratum_context::StratumContext, miner: impl Into<String>) -> WorkerContext {
    WorkerContext::from_stratum(instance_id, ctx, &miner.into())
}

fn with_worker_series(worker: &WorkerContext, update: impl FnOnce()) {
    with_retained_series(WORKER_SERIES.get_or_init(session_history), worker.label_values(), remove_worker_series, update);
}

fn remove_worker_series(labels: &[String; 5]) {
    for counter in [&SHARE_COUNTER, &SHARE_DIFF_COUNTER, &DISCONNECT_COUNTER, &JOB_COUNTER] {
        if let Some(counter) = counter.get() {
            let _ = counter.remove_label_values(labels);
        }
    }
    if let Some(counter) = INVALID_COUNTER.get() {
        let [instance, worker, miner, wallet, ip] = labels.each_ref().map(String::as_str);
        for kind in INVALID_SHARE_TYPES {
            let _ = counter.remove_label_values(&[instance, worker, miner, wallet, ip, kind]);
        }
    }
    for gauge in [&WORKER_CURRENT_DIFFICULTY, &WORKER_START_TIME] {
        if let Some(gauge) = gauge.get() {
            let _ = gauge.remove_label_values(labels);
        }
    }
}

pub fn record_block_accepted_by_node(worker: &WorkerContext) {
    if let Some(counter) = BLOCK_ACCEPTED_COUNTER.get() {
        counter.with_label_values(&worker.labels()).inc();
    }
}

pub fn record_block_not_confirmed_blue(worker: &WorkerContext) {
    if let Some(counter) = BLOCK_NOT_CONFIRMED_BLUE_COUNTER.get() {
        counter.with_label_values(&worker.labels()).inc();
    }
}

/// Record a valid share found
pub fn record_share_found(worker: &WorkerContext, share_diff: f64) {
    if let Some(counter) = SHARE_TOTAL.get() {
        counter.with_label_values(&[&worker.instance_id]).inc();
    }
    with_worker_series(worker, || {
        if let Some(counter) = SHARE_COUNTER.get() {
            counter.with_label_values(&worker.labels()).inc();
        }
        if let Some(counter) = SHARE_DIFF_COUNTER.get() {
            counter.with_label_values(&worker.labels()).inc_by(share_diff);
        }
        // Update last activity time for this worker
        update_worker_activity(worker);
    });
}

/// Record a stale share.
pub fn record_stale_share(worker: &WorkerContext) {
    record_bad_share(worker, "stale");
}

/// Record a duplicate share.
pub fn record_dupe_share(worker: &WorkerContext) {
    record_bad_share(worker, "duplicate");
}

/// Record an invalid share.
pub fn record_invalid_share(worker: &WorkerContext) {
    record_bad_share(worker, "invalid");
}

/// Record a weak share.
pub fn record_weak_share(worker: &WorkerContext) {
    record_bad_share(worker, "weak");
}

fn record_bad_share(worker: &WorkerContext, kind: &str) {
    with_worker_series(worker, || {
        if let Some(counter) = INVALID_COUNTER.get() {
            let mut labels = worker.labels();
            labels.push(kind);
            counter.with_label_values(&labels).inc();
        }
        update_worker_activity(worker);
    });
}

/// Helper function to update worker activity time
fn update_worker_activity(worker: &WorkerContext) {
    worker_activity().lock().put(worker.activity_key(), Instant::now());
}

/// Record a `ks_mined_blocks_gauge` label set and evict the oldest series once the history limit
/// is exceeded. Keeps the gauge bounded even on a high-hashrate bridge that finds many blocks.
fn remember_block_gauge_labels(gauge: &GaugeVec, labels: Vec<String>) {
    let history =
        BLOCK_GAUGE_LABEL_HISTORY.get_or_init(|| parking_lot::Mutex::new(VecDeque::with_capacity(BLOCK_GAUGE_HISTORY_LIMIT)));
    let mut history = history.lock();

    // Move an already-tracked label set back to the front rather than tracking it twice.
    if let Some(existing_idx) = history.iter().position(|existing| existing == &labels) {
        history.remove(existing_idx);
    }
    history.push_front(labels);

    while history.len() > BLOCK_GAUGE_HISTORY_LIMIT {
        let Some(old_labels) = history.pop_back() else {
            break;
        };
        let old_refs = old_labels.iter().map(String::as_str).collect::<Vec<_>>();
        let _ = gauge.remove_label_values(&old_refs);
    }
}

/// Record a block found
pub fn record_block_found(worker: &WorkerContext, nonce: u64, bluescore: u64, hash: String) {
    if let Some(counter) = BLOCK_COUNTER.get() {
        counter.with_label_values(&worker.labels()).inc();
    }
    if let Some(gauge) = BLOCK_GAUGE.get() {
        // Build owned labels in BLOCK_LABELS order (worker labels, then the per-block fields) so the
        // set can be retained for later eviction.
        let mut labels = worker.labels().iter().map(|s| s.to_string()).collect::<Vec<String>>();
        labels.push(nonce.to_string());
        labels.push(bluescore.to_string());
        labels.push(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs().to_string());
        labels.push(hash);
        let label_refs = labels.iter().map(String::as_str).collect::<Vec<_>>();
        gauge.with_label_values(&label_refs).set(1.0);
        remember_block_gauge_labels(gauge, labels);
    }
}

/// Record a connection closed at the connection limit. No labels: the peer chooses its address.
pub(crate) fn record_connection_rejected() {
    rejected_connections().inc();
}

/// Record a disconnect
pub fn record_disconnect(worker: &WorkerContext) {
    with_worker_series(worker, || {
        if let Some(counter) = DISCONNECT_COUNTER.get() {
            counter.with_label_values(&worker.labels()).inc();
        }

        // Remove worker from activity tracking immediately on disconnect
        worker_activity().lock().pop(&worker.activity_key());
    });
}

/// Record a new job sent
pub fn record_new_job(worker: &WorkerContext) {
    with_worker_series(worker, || {
        if let Some(counter) = JOB_COUNTER.get() {
            counter.with_label_values(&worker.labels()).inc();
        }
    });
}

/// Record network stats
pub fn record_network_stats(hashrate: u64, block_count: u64, difficulty: f64) {
    if let Some(gauge) = ESTIMATED_NETWORK_HASHRATE.get() {
        gauge.set(hashrate as f64);
    }
    if let Some(gauge) = NETWORK_BLOCK_COUNT.get() {
        gauge.set(block_count as f64);
    }
    if let Some(gauge) = NETWORK_DIFFICULTY.get() {
        gauge.set(difficulty);
    }
}

#[derive(Serialize)]
struct WebStatusResponse {
    kaspad_address: String,
    kaspad_version: String,
    instances: usize,
    web_bind: String,
}

#[derive(Clone, Debug)]
struct WebStatusConfig {
    kaspad_address: String,
    instances: usize,
}

static WEB_STATUS_CONFIG: OnceLock<parking_lot::RwLock<WebStatusConfig>> = OnceLock::new();
static WEB_CONFIG_PATH: OnceLock<PathBuf> = OnceLock::new();
static WEB_CONFIG_WRITE_LOCK: OnceLock<parking_lot::Mutex<()>> = OnceLock::new();

/// Set which config file `/api/config` reads/writes.
/// If not set, it falls back to `config.yaml` in the current working directory.
pub fn set_web_config_path(path: PathBuf) {
    let _ = WEB_CONFIG_PATH.set(path);
}

fn get_web_config_path() -> PathBuf {
    WEB_CONFIG_PATH.get().cloned().unwrap_or_else(|| PathBuf::from("config.yaml"))
}

fn config_write_token(addr: std::net::SocketAddr, enabled: bool, token: Option<String>) -> Option<String> {
    // The listener uses plain HTTP. Only accept credentials on a loopback bind.
    token.filter(|token| enabled && addr.ip().is_loopback() && token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn authorized_config_body<'a>(request: &'a str, token: &str) -> Option<&'a str> {
    use subtle::ConstantTimeEq;

    let mut headers = [httparse::EMPTY_HEADER; 64];
    let mut parsed = httparse::Request::new(&mut headers);
    let httparse::Status::Complete(body_start) = parsed.parse(request.as_bytes()).ok()? else {
        return None;
    };
    if parsed.method != Some("POST") || parsed.path != Some("/api/config") {
        return None;
    }

    let mut authorization = None;
    for header in parsed.headers.iter() {
        // This is a native client API. Browser requests must not write config.
        if header.name.eq_ignore_ascii_case("origin") {
            return None;
        }
        if header.name.eq_ignore_ascii_case("authorization") && authorization.replace(header.value).is_some() {
            return None;
        }
    }

    let (scheme, credential) = authorization?.split_at_checked(7)?;
    if !scheme.eq_ignore_ascii_case(b"Bearer ") || !bool::from(credential.ct_eq(token.as_bytes())) {
        return None;
    }

    request.get(body_start..)
}

/// Set best-effort status fields used by `/api/status`.
///
/// This avoids re-reading `config.yaml` from within the web/prom servers (which can be wrong when
/// using `--config` / CLI overrides, and also breaks when the working directory differs).
pub fn set_web_status_config(kaspad_address: String, instances: usize) {
    let lock =
        WEB_STATUS_CONFIG.get_or_init(|| parking_lot::RwLock::new(WebStatusConfig { kaspad_address: "-".to_string(), instances: 1 }));
    *lock.write() = WebStatusConfig { kaspad_address, instances: instances.max(1) };
}

fn get_web_status_config() -> WebStatusConfig {
    WEB_STATUS_CONFIG
        .get_or_init(|| parking_lot::RwLock::new(WebStatusConfig { kaspad_address: "-".to_string(), instances: 1 }))
        .read()
        .clone()
}

/// Record a worker error
pub fn record_worker_error(instance_id: &str, wallet: &str, error: &str) {
    if let Some(counter) = ERROR_BY_WALLET.get() {
        let labels = [instance_id, wallet, error];
        with_retained_series(
            ERROR_SERIES.get_or_init(session_history),
            labels,
            |old| {
                let _ = counter.remove_label_values(old);
            },
            || counter.with_label_values(&labels).inc(),
        );
    }
}

/// Record wallet balances
pub fn record_balances(instance_id: &str, balances: &[(String, u64)]) {
    if let Some(gauge) = BALANCE_GAUGE.get() {
        for (address, balance) in balances {
            // Convert from sompi to KAS (divide by 100000000)
            let balance_kas = *balance as f64 / 100_000_000.0;
            let labels = [instance_id, address];
            with_retained_series(
                BALANCE_SERIES.get_or_init(session_history),
                labels,
                |old| {
                    let _ = gauge.remove_label_values(old);
                },
                || gauge.with_label_values(&labels).set(balance_kas),
            );
        }
    }
}

fn metric_matches_instance(metric: &prometheus::proto::Metric, instance_id: &str) -> bool {
    metric.get_label().iter().any(|label| label.name() == "instance" && label.value() == instance_id)
}

fn filter_metric_families_for_instance(metric_families: Vec<MetricFamily>, instance_id: &str) -> Vec<MetricFamily> {
    let mut out = Vec::with_capacity(metric_families.len());

    for family in metric_families {
        let has_instance_label =
            family.get_metric().iter().any(|metric| metric.get_label().iter().any(|label| label.name() == "instance"));

        if !has_instance_label {
            out.push(family);
            continue;
        }

        let mut filtered_family = family.clone();
        filtered_family.mut_metric().retain(|metric| metric_matches_instance(metric, instance_id));
        if !filtered_family.get_metric().is_empty() {
            out.push(filtered_family);
        }
    }

    out
}

/// Initialize session series under the retention lock. Lifetime block series
/// are created only when a block is recorded, so authorization cannot grow them.
fn init_worker_counter_series(worker: &WorkerContext) {
    if let Some(counter) = SHARE_COUNTER.get() {
        counter.with_label_values(&worker.labels()).inc_by(0.0);
    }
    if let Some(counter) = SHARE_DIFF_COUNTER.get() {
        counter.with_label_values(&worker.labels()).inc_by(0.0);
    }
    if let Some(counter) = INVALID_COUNTER.get() {
        for error_type in INVALID_SHARE_TYPES {
            let mut labels = worker.labels();
            labels.push(error_type);
            counter.with_label_values(&labels).inc_by(0.0);
        }
    }
    if let Some(counter) = DISCONNECT_COUNTER.get() {
        counter.with_label_values(&worker.labels()).inc_by(0.0);
    }
    if let Some(counter) = JOB_COUNTER.get() {
        counter.with_label_values(&worker.labels()).inc_by(0.0);
    }
    if let Some(gauge) = WORKER_CURRENT_DIFFICULTY.get() {
        let metric = gauge.with_label_values(&worker.labels());
        if metric.get() <= 0.0 {
            metric.set(0.0);
        }
    }
}

/// Ensure Prometheus worker metrics exist for the current `(instance, worker, wallet)` labels.
/// `session_start_unix` should be aligned with in-memory `WorkStats.start_time` when available so
/// dashboard hashrate/uptime match the terminal table.
pub fn ensure_worker_session_metrics(worker: &WorkerContext, session_start_unix: f64) {
    if worker.wallet.is_empty() {
        return;
    }

    with_worker_series(worker, || {
        init_worker_counter_series(worker);

        if let Some(gauge) = WORKER_START_TIME.get() {
            let metric = gauge.with_label_values(&worker.labels());
            if metric.get() <= 0.0 {
                metric.set(session_start_unix);
            }
        }

        update_worker_activity(worker);
    });
}

/// Initialize the worker session counters and gauges if absent.
pub fn init_worker_counters(worker: &WorkerContext) {
    let start_time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs() as f64;
    ensure_worker_session_metrics(worker, start_time);
}

/// Update the current mining difficulty for a worker.
/// Does not refresh dashboard activity — jobs alone must not keep 0-share workers "online".
pub fn update_worker_difficulty(worker: &WorkerContext, difficulty: f64) {
    with_worker_series(worker, || {
        init_worker_counter_series(worker);

        if let Some(gauge) = WORKER_CURRENT_DIFFICULTY.get() {
            gauge.with_label_values(&worker.labels()).set(difficulty);
        }
    });
}

#[derive(Debug, Serialize, Deserialize)]
#[allow(non_snake_case)]
struct InternalCpuStats {
    hashrateGhs: f64,
    hashesTried: u64,
    blocksSubmitted: u64,
    blocksAccepted: u64,
    shares: u64,
    stale: u64,
    invalid: u64,
    wallet: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[allow(non_snake_case)]
struct StatsResponse {
    totalBlocks: u64,
    totalShares: u64,
    networkHashrate: u64,
    networkDifficulty: f64,
    networkBlockCount: u64,
    activeWorkers: usize,
    internalCpu: Option<InternalCpuStats>,
    blocks: Vec<BlockInfo>,
    workers: Vec<WorkerInfo>,
    /// Lifetime block counters, independent of the active-worker table.
    #[serde(default)]
    blockTotals: Vec<WorkerBlockTotal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bridgeUptime: Option<u64>, // Bridge uptime in seconds
}

#[derive(Debug, Serialize, Deserialize)]
struct WorkerBlockTotal {
    instance: String,
    worker: String,
    wallet: String,
    blocks: u64,
}

#[derive(Debug, Serialize, Deserialize)]
struct BlockInfo {
    instance: String,
    worker: String,
    wallet: String,
    timestamp: String,
    hash: String,
    nonce: String,
    bluescore: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct WorkerInfo {
    instance: String,
    worker: String,
    wallet: String,
    hashrate: f64,
    shares: u64,
    stale: u64,
    invalid: u64,
    blocks: u64,
    #[serde(skip_serializing_if = "Option::is_none", rename = "lastSeen")]
    last_seen: Option<u64>, // Unix timestamp in seconds
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<String>, // "online", "offline", or "idle"
    #[serde(skip_serializing_if = "Option::is_none", rename = "currentDifficulty")]
    current_difficulty: Option<f64>, // Current mining difficulty assigned to this worker
    #[serde(skip_serializing_if = "Option::is_none", rename = "sessionUptime")]
    session_uptime: Option<u64>, // Session uptime in seconds (time since last connection)
}

fn parse_worker_labels(labels: &[prometheus::proto::LabelPair]) -> (String, String, String) {
    let mut instance = String::new();
    let mut worker = String::new();
    let mut wallet = String::new();

    for label in labels {
        match label.name() {
            "instance" => instance = label.value().to_string(),
            "worker" => worker = label.value().to_string(),
            "wallet" => wallet = label.value().to_string(),
            _ => {}
        }
    }

    (instance, worker, wallet)
}

fn new_worker_info(instance: String, worker: String, wallet: String) -> WorkerInfo {
    WorkerInfo {
        instance,
        worker,
        wallet,
        hashrate: 0.0,
        shares: 0,
        stale: 0,
        invalid: 0,
        blocks: 0,
        last_seen: None,
        status: None,
        current_difficulty: None,
        session_uptime: None,
    }
}

/// Get stats as JSON (optionally filtered to a single instance id)
async fn get_stats_json_filtered(instance_id: Option<&str>) -> StatsResponse {
    use prometheus::gather;

    // NOTE: Instance filtering removes metrics that don't carry an `instance` label.
    // The dashboard expects global network gauges too, so we always gather unfiltered
    // for those, and then optionally filter for per-worker/per-block metrics.
    let all_families = gather();
    let families_for_workers_and_blocks = match instance_id {
        Some(id) => filter_metric_families_for_instance(all_families.clone(), id),
        None => all_families.clone(),
    };
    let mut stats = StatsResponse {
        totalBlocks: 0,
        totalShares: 0,
        networkHashrate: 0,
        networkDifficulty: 0.0,
        networkBlockCount: 0,
        activeWorkers: 0,
        internalCpu: None,
        blocks: Vec::new(),
        workers: Vec::new(),
        blockTotals: Vec::new(),
        bridgeUptime: None,
    };

    let mut worker_stats: HashMap<String, WorkerInfo> = HashMap::new();
    let mut worker_hash_values: HashMap<String, f64> = HashMap::new(); // Store hash values for hashrate calculation
    let mut worker_start_times: HashMap<String, f64> = HashMap::new(); // Store start times for hashrate calculation
    let mut worker_difficulties: HashMap<String, f64> = HashMap::new(); // Store current difficulty for each worker
    let mut block_set: HashSet<String> = HashSet::new();
    // The block gauge is capped (see BLOCK_GAUGE_HISTORY_LIMIT), so its unique-hash count can
    // undercount lifetime blocks once older series are evicted; the monotonic ks_blocks_mined
    // counter is the source of truth for the total.
    let mut total_blocks_from_counters = 0u64;

    // Parse global network gauges from the unfiltered set.
    // Also pick up internal CPU miner metrics (if present).
    let mut internal_cpu_hashrate_ghs: Option<f64> = None;
    let mut internal_cpu_hashes_tried: Option<u64> = None;
    let mut internal_cpu_blocks_submitted: Option<u64> = None;
    let mut internal_cpu_blocks_accepted: Option<u64> = None;

    for family in all_families.iter() {
        let name = family.name();

        if name == "ks_estimated_network_hashrate_gauge"
            && let Some(metric) = family.get_metric().first()
        {
            stats.networkHashrate = metric.get_gauge().value() as u64;
        }

        if name == "ks_network_difficulty_gauge"
            && let Some(metric) = family.get_metric().first()
        {
            stats.networkDifficulty = metric.get_gauge().value();
        }

        // Network height / block count gauge. Historical name is "ks_network_block_count".
        // Accept both just in case we rename later.
        if (name == "ks_network_block_count" || name == "ks_network_block_count_gauge")
            && let Some(metric) = family.get_metric().first()
        {
            stats.networkBlockCount = metric.get_gauge().value() as u64;
        }

        // Internal CPU miner metrics (exported when the bridge is built with `rkstratum_cpu_miner`
        // and the internal miner is enabled at runtime).
        if name == "ks_internal_cpu_hashrate_ghs"
            && let Some(metric) = family.get_metric().first()
        {
            internal_cpu_hashrate_ghs = Some(metric.get_gauge().value());
        }
        if name == "ks_internal_cpu_hashes_tried_total"
            && let Some(metric) = family.get_metric().first()
        {
            internal_cpu_hashes_tried = Some(metric.get_counter().value().max(0.0) as u64);
        }
        if name == "ks_internal_cpu_blocks_submitted_total"
            && let Some(metric) = family.get_metric().first()
        {
            internal_cpu_blocks_submitted = Some(metric.get_counter().value().max(0.0) as u64);
        }
        if name == "ks_internal_cpu_blocks_accepted_total"
            && let Some(metric) = family.get_metric().first()
        {
            internal_cpu_blocks_accepted = Some(metric.get_counter().value().max(0.0) as u64);
        }
    }

    {
        let blocks_submitted = internal_cpu_blocks_submitted.unwrap_or(0);
        let blocks_accepted = internal_cpu_blocks_accepted.unwrap_or(0);
        let hashes_tried = internal_cpu_hashes_tried.unwrap_or(0);
        let hashrate_ghs = internal_cpu_hashrate_ghs.unwrap_or(0.0);

        // Only surface internal CPU miner data when it is actually enabled/active.
        // Otherwise a build that includes the feature would always show an "InternalCPU" row with zeros.
        #[cfg(feature = "rkstratum_cpu_miner")]
        let wallet = INTERNAL_CPU_MINING_ADDRESS.get().cloned().unwrap_or_default();
        #[cfg(not(feature = "rkstratum_cpu_miner"))]
        let wallet = String::new();

        let should_show_internal_cpu =
            !wallet.is_empty() || blocks_submitted > 0 || blocks_accepted > 0 || hashes_tried > 0 || hashrate_ghs > 0.0;

        if should_show_internal_cpu {
            let stale = blocks_submitted.saturating_sub(blocks_accepted);
            stats.internalCpu = Some(InternalCpuStats {
                hashrateGhs: hashrate_ghs,
                hashesTried: hashes_tried,
                blocksSubmitted: blocks_submitted,
                blocksAccepted: blocks_accepted,
                // Expose these so the UI can fill Shares/Stale/Invalid columns for InternalCPU.
                // Internal CPU mining doesn't produce Stratum shares; blocks are the closest analogue.
                shares: blocks_accepted,
                stale,
                invalid: 0,
                wallet,
            });
        }
    }

    for family in families_for_workers_and_blocks {
        let name = family.name();

        // Parse block gauge
        if name == "ks_mined_blocks_gauge" {
            for metric in family.get_metric() {
                if metric.get_gauge().value() > 0.0 {
                    let labels = metric.get_label();
                    let mut instance = String::new();
                    let mut worker = String::new();
                    let mut wallet = String::new();
                    let mut timestamp = String::new();
                    let mut hash = String::new();
                    let mut nonce = String::new();
                    let mut bluescore = String::new();

                    for label in labels {
                        match label.name() {
                            "instance" => instance = label.value().to_string(),
                            "worker" => worker = label.value().to_string(),
                            "wallet" => wallet = label.value().to_string(),
                            "timestamp" => timestamp = label.value().to_string(),
                            "hash" => hash = label.value().to_string(),
                            "nonce" => nonce = label.value().to_string(),
                            "bluescore" => bluescore = label.value().to_string(),
                            _ => {}
                        }
                    }

                    if !hash.is_empty() && !block_set.contains(&hash) {
                        block_set.insert(hash.clone());
                        stats.blocks.push(BlockInfo {
                            instance,
                            worker: worker.clone(),
                            wallet: wallet.clone(),
                            timestamp,
                            hash,
                            nonce,
                            bluescore,
                        });
                        stats.totalBlocks += 1;
                    }
                }
            }
        }

        // Parse block counter
        if name == "ks_blocks_mined" {
            for metric in family.get_metric() {
                let (instance, worker_key, wallet) = parse_worker_labels(metric.get_label());

                if !worker_key.is_empty() {
                    let key = format!("{}:{}:{}", instance, worker_key, wallet);
                    let count = metric.get_counter().value() as u64;
                    total_blocks_from_counters = total_blocks_from_counters.saturating_add(count);
                    let entry = worker_stats.entry(key.clone()).or_insert_with(|| new_worker_info(instance, worker_key, wallet));
                    // Aggregate across multiple time series for the same (instance,worker,wallet)
                    entry.blocks = entry.blocks.saturating_add(count);
                }
            }
        }

        // Parse share diff counter (for hashrate calculation)
        if name == "ks_valid_share_diff_counter" {
            for metric in family.get_metric() {
                let (instance, worker_key, wallet) = parse_worker_labels(metric.get_label());

                if !worker_key.is_empty() {
                    let key = format!("{}:{}:{}", instance, worker_key, wallet);
                    let total_hash_value = metric.get_counter().value();
                    // Store hash value for hashrate calculation (aggregate across label variants)
                    *worker_hash_values.entry(key.clone()).or_insert(0.0) += total_hash_value;
                    // Ensure worker exists in stats
                    worker_stats.entry(key.clone()).or_insert_with(|| new_worker_info(instance, worker_key, wallet));
                }
            }
        }

        if name == "ks_valid_shares_total" {
            for metric in family.get_metric() {
                stats.totalShares = stats.totalShares.saturating_add(metric.get_counter().value() as u64);
            }
        }

        // Parse share counter
        if name == "ks_valid_share_counter" {
            for metric in family.get_metric() {
                let (instance, worker_key, wallet) = parse_worker_labels(metric.get_label());

                if !worker_key.is_empty() {
                    let key = format!("{}:{}:{}", instance, worker_key, wallet);
                    let count = metric.get_counter().value() as u64;
                    let entry = worker_stats.entry(key.clone()).or_insert_with(|| new_worker_info(instance, worker_key, wallet));
                    entry.shares = entry.shares.saturating_add(count);
                }
            }
        }

        // Parse invalid share counter
        if name == "ks_invalid_share_counter" {
            for metric in family.get_metric() {
                let mut share_type = String::new();

                let labels = metric.get_label();
                let (instance, worker_key, wallet) = parse_worker_labels(labels);
                for label in labels {
                    if label.name() == "type" {
                        share_type = label.value().to_string();
                    }
                }

                if !worker_key.is_empty() {
                    let key = format!("{}:{}:{}", instance, worker_key, wallet);
                    let count = metric.get_counter().value() as u64;
                    let worker = worker_stats.entry(key.clone()).or_insert_with(|| new_worker_info(instance, worker_key, wallet));

                    if share_type == "stale" {
                        worker.stale = worker.stale.saturating_add(count);
                    } else if share_type == "invalid" {
                        worker.invalid = worker.invalid.saturating_add(count);
                    }
                }
            }
        }

        // Parse network hashrate
        if name == "ks_estimated_network_hashrate"
            && let Some(metric) = family.get_metric().first()
        {
            stats.networkHashrate = metric.get_gauge().value() as u64;
        }

        // Parse worker start time
        if name == "ks_worker_start_time" {
            for metric in family.get_metric() {
                let (instance, worker_key, wallet) = parse_worker_labels(metric.get_label());

                if !worker_key.is_empty() {
                    let key = format!("{}:{}:{}", instance, worker_key, wallet);
                    let start_time_secs = metric.get_gauge().value();
                    // Use earliest start time across multiple label variants
                    worker_start_times
                        .entry(key.clone())
                        .and_modify(|v| {
                            if start_time_secs > 0.0 && (*v <= 0.0 || start_time_secs < *v) {
                                *v = start_time_secs;
                            }
                        })
                        .or_insert(start_time_secs);
                    // Ensure worker exists in stats
                    worker_stats.entry(key.clone()).or_insert_with(|| new_worker_info(instance, worker_key, wallet));
                }
            }
        }

        // Parse worker current difficulty
        if name == "ks_worker_current_difficulty" {
            for metric in family.get_metric() {
                let (instance, worker_key, wallet) = parse_worker_labels(metric.get_label());

                if !worker_key.is_empty() {
                    let key = format!("{}:{}:{}", instance, worker_key, wallet);
                    let difficulty = metric.get_gauge().value();
                    // Use the most recent difficulty value (if multiple label variants exist)
                    if difficulty > 0.0 {
                        worker_difficulties.insert(key.clone(), difficulty);
                    }
                    // Ensure worker exists in stats
                    worker_stats.entry(key.clone()).or_insert_with(|| new_worker_info(instance, worker_key, wallet));
                }
            }
        }
    }

    // Calculate hashrate for workers using share_diff_counter and start_time
    let current_time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs() as f64;

    let mut total_worker_hashrate_ghs = 0.0;

    // Calculate hashrate for each worker
    for (key, worker) in worker_stats.iter_mut() {
        if let (Some(&total_hash_value), Some(&start_time_secs)) = (worker_hash_values.get(key), worker_start_times.get(key)) {
            let elapsed = current_time - start_time_secs;
            // Calculate hashrate: total_hash_value / elapsed_time (in GH/s)
            // Matches console stats: hashrate = shares_diff / elapsed
            // Formula: hashrate = total_hash_value / elapsed (already in GH/s units)
            if elapsed > 0.0 && total_hash_value > 0.0 {
                worker.hashrate = total_hash_value / elapsed;
                total_worker_hashrate_ghs += worker.hashrate;
            }
        }
    }

    // If network hashrate is 0 or unavailable, use total worker hashrate as fallback
    // Convert from GH/s to H/s for network hashrate display
    if stats.networkHashrate == 0 && total_worker_hashrate_ghs > 0.0 {
        stats.networkHashrate = (total_worker_hashrate_ghs * 1e9) as u64;
    }

    // Filter out inactive workers (no activity in the last 5 minutes)
    const WORKER_INACTIVITY_TIMEOUT: Duration = Duration::from_secs(300); // 5 minutes
    const WORKER_IDLE_THRESHOLD: Duration = Duration::from_secs(60); // 1 minute for idle status
    let now = Instant::now();
    let activity_map = worker_activity();
    let current_time_secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();

    // Clean up old entries and filter active workers
    let mut active_workers: Vec<WorkerInfo> = Vec::new();
    {
        let mut activity = activity_map.lock();
        for (key, mut worker) in worker_stats.into_iter() {
            if worker.blocks > 0 {
                stats.blockTotals.push(WorkerBlockTotal {
                    instance: worker.instance.clone(),
                    worker: worker.worker.clone(),
                    wallet: worker.wallet.clone(),
                    blocks: worker.blocks,
                });
            }
            // Populate difficulty and session uptime from collected metrics
            if let Some(&difficulty) = worker_difficulties.get(&key)
                && difficulty > 0.0
            {
                worker.current_difficulty = Some(difficulty);
            }

            // Calculate session uptime from start time
            if let Some(&start_time_secs) = worker_start_times.get(&key)
                && start_time_secs > 0.0
            {
                let start_time_u64 = start_time_secs as u64;
                let session_uptime_secs = current_time_secs.saturating_sub(start_time_u64);
                worker.session_uptime = Some(session_uptime_secs);
            }

            // Check if worker has been active recently
            if let Some(&last_activity) = activity.peek(&key) {
                // Check if duration is valid (handles clock adjustments)
                if let Some(duration) = now.checked_duration_since(last_activity) {
                    if duration <= WORKER_INACTIVITY_TIMEOUT {
                        // Calculate last seen timestamp
                        let last_seen_secs = current_time_secs.saturating_sub(duration.as_secs());
                        worker.last_seen = Some(last_seen_secs);

                        // Determine status based on last activity
                        if duration <= WORKER_IDLE_THRESHOLD {
                            worker.status = Some("online".to_string());
                        } else {
                            worker.status = Some("idle".to_string());
                        }

                        active_workers.push(worker);
                    } else {
                        // Remove stale entries (no activity for > 5 minutes)
                        activity.pop(&key);
                    }
                } else {
                    // Clock went backwards or instant is in the future - treat as active
                    // Update to current time to prevent issues
                    activity.put(key.clone(), now);
                    worker.last_seen = Some(current_time_secs);
                    worker.status = Some("online".to_string());
                    active_workers.push(worker);
                }
            } else {
                // No activity record exists - this means the worker hasn't submitted any shares
                // since the last stats collection. If they have shares, they might be disconnected.
                // Only include them if they have very recent activity (check worker start time)
                if let Some(&start_time_secs) = worker_start_times.get(&key) {
                    let start_time_secs_u64 = start_time_secs as u64;
                    let elapsed_secs = current_time_secs.saturating_sub(start_time_secs_u64);
                    // If worker started less than 1 minute ago and has shares, they might be active
                    // Otherwise, assume they're disconnected
                    if elapsed_secs < 60 && worker.shares > 0 {
                        // Very new worker - give them a chance
                        activity.put(key.clone(), now);
                        worker.last_seen = Some(current_time_secs);
                        worker.status = Some("online".to_string());
                        active_workers.push(worker);
                    }
                    // Otherwise, don't include them (they're likely disconnected)
                }
            }
        }
    }

    stats.workers = active_workers;
    // Active workers are the number of Stratum workers, plus the internal CPU miner if present.
    stats.activeWorkers = stats.workers.len() + stats.internalCpu.as_ref().map(|_| 1).unwrap_or(0);

    // The block gauge may have evicted older blocks; fall back to the monotonic counter total so the
    // "Total Blocks" card still reflects the full lifetime count.
    stats.totalBlocks = stats.totalBlocks.max(total_blocks_from_counters);

    // Fold internal CPU miner counts into summary totals so the dashboard top-cards reflect
    // internal mining even when no ASICs are connected.
    if let Some(icpu) = stats.internalCpu.as_ref() {
        stats.totalBlocks = stats.totalBlocks.saturating_add(icpu.blocksAccepted);
        if icpu.blocksAccepted > 0 {
            stats.blockTotals.push(WorkerBlockTotal {
                instance: "-".to_string(),
                worker: "InternalCPU".to_string(),
                wallet: icpu.wallet.clone(),
                blocks: icpu.blocksAccepted,
            });
        }
        // Internal CPU mining doesn't produce shares in the Stratum sense; however, blocks are
        // "shares too" operationally (they represent successful work). Counting accepted blocks
        // here prevents the Total Shares card from staying at 0 for CPU-only runs.
        stats.totalShares = stats.totalShares.saturating_add(icpu.blocksAccepted);
    }

    // Add internal CPU recent blocks into the unified blocks list so the donut chart and
    // recent blocks table populate even in CPU-only runs.
    #[cfg(feature = "rkstratum_cpu_miner")]
    if let Some(icpu) = stats.internalCpu.as_ref() {
        if let Some(q) = INTERNAL_CPU_RECENT_BLOCKS.get() {
            let wallet = icpu.wallet.clone();
            let guard = q.lock();
            for b in guard.iter() {
                let hash = b.hash.clone();
                if hash.is_empty() || block_set.contains(&hash) {
                    continue;
                }
                block_set.insert(hash.clone());
                stats.blocks.push(BlockInfo {
                    instance: "-".to_string(),
                    worker: "InternalCPU".to_string(),
                    wallet: wallet.clone(),
                    timestamp: b.timestamp_unix.to_string(),
                    hash,
                    nonce: b.nonce.to_string(),
                    bluescore: b.bluescore.to_string(),
                });
            }
        }
    }

    // Sort blocks by bluescore (newest first)
    stats.blocks.sort_by(|a, b| {
        let a_score: u64 = a.bluescore.parse().unwrap_or(0);
        let b_score: u64 = b.bluescore.parse().unwrap_or(0);
        b_score.cmp(&a_score)
    });

    // Sort workers by blocks (most blocks first)
    stats.workers.sort_by_key(|w| std::cmp::Reverse(w.blocks));

    // Calculate bridge uptime
    if let Some(&start_time) = BRIDGE_START_TIME.get() {
        let uptime_secs = now.duration_since(start_time).as_secs();
        stats.bridgeUptime = Some(uptime_secs);
    }

    stats
}

async fn get_stats_json(instance_id: &str) -> StatsResponse {
    get_stats_json_filtered(Some(instance_id)).await
}

async fn get_stats_json_all() -> StatsResponse {
    get_stats_json_filtered(None).await
}

/// Get current config as JSON
async fn get_config_json() -> String {
    use std::fs;

    let config_path = get_web_config_path();
    if let Ok(content) = fs::read_to_string(&config_path)
        && let Ok(config) = BridgeConfig::from_yaml(&content)
    {
        // Convert BridgeConfig to JSON for web UI
        // For backward compatibility with single-instance mode UI, show first instance fields
        let first_instance = config.instances.first();

        let json_value = serde_json::json!({
            // Global fields
            "kaspad_address": config.global.kaspad_address,
            "block_wait_time": config.global.block_wait_time.as_millis() as u64,
            "print_stats": config.global.print_stats,
            "log_to_file": config.global.log_to_file,
            "health_check_port": config.global.health_check_port,
            "web_dashboard_port": config.global.web_dashboard_port,
            "var_diff": config.global.var_diff,
            "shares_per_min": config.global.shares_per_min,
            "var_diff_stats": config.global.var_diff_stats,
            "extranonce_size": config.global.extranonce_size,
            "pow2_clamp": config.global.pow2_clamp,
            "coinbase_tag_suffix": config.global.coinbase_tag_suffix,
            // Instance fields (from first instance for backward compatibility)
            "stratum_port": first_instance.map(|i| &i.stratum_port),
            "min_share_diff": first_instance.map(|i| i.min_share_diff),
            "prom_port": first_instance.and_then(|i| i.prom_port.as_ref()),
        });

        return serde_json::to_string(&json_value).unwrap_or_else(|_| "{}".to_string());
    }
    "{}".to_string()
}

/// Update config from JSON
async fn update_config_from_json(json_body: &str) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    use std::fs;
    use std::time::Duration;

    let updates: serde_json::Value = serde_json::from_str(json_body)?;
    let config_path = get_web_config_path();
    let _guard = WEB_CONFIG_WRITE_LOCK.get_or_init(|| parking_lot::Mutex::new(())).lock();

    let mut config = match fs::read_to_string(&config_path) {
        Ok(content) => BridgeConfig::from_yaml(&content)?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => BridgeConfig::default(),
        Err(error) => return Err(error.into()),
    };

    // Update global fields if provided
    if let Some(addr) = updates.get("kaspad_address").and_then(|v| v.as_str()) {
        config.global.kaspad_address = addr.to_string();
    }
    if let Some(bwt) = updates.get("block_wait_time").and_then(|v| v.as_u64()) {
        config.global.block_wait_time = Duration::from_millis(bwt);
    }
    if let Some(stats) = updates.get("print_stats").and_then(|v| v.as_bool()) {
        config.global.print_stats = stats;
    }
    if let Some(log) = updates.get("log_to_file").and_then(|v| v.as_bool()) {
        config.global.log_to_file = log;
    }
    if let Some(port) = updates.get("health_check_port").and_then(|v| v.as_str()) {
        config.global.health_check_port = port.to_string();
    }
    if let Some(port) = updates.get("web_dashboard_port").and_then(|v| v.as_str()) {
        config.global.web_dashboard_port = crate::net_utils::normalize_port(port);
    }
    if let Some(vd) = updates.get("var_diff").and_then(|v| v.as_bool()) {
        config.global.var_diff = vd;
    }
    if let Some(spm) = updates.get("shares_per_min").and_then(|v| v.as_u64()) {
        config.global.shares_per_min = u32::try_from(spm)?;
    }
    if let Some(vds) = updates.get("var_diff_stats").and_then(|v| v.as_bool()) {
        config.global.var_diff_stats = vds;
    }
    if let Some(ens) = updates.get("extranonce_size").and_then(|v| v.as_u64()) {
        config.global.extranonce_size = u8::try_from(ens)?;
    }
    if let Some(clamp) = updates.get("pow2_clamp").and_then(|v| v.as_bool()) {
        config.global.pow2_clamp = clamp;
    }
    if let Some(suffix) = updates.get("coinbase_tag_suffix") {
        if suffix.is_null() {
            config.global.coinbase_tag_suffix = None;
        } else if let Some(s) = suffix.as_str() {
            let trimmed = s.trim();
            config.global.coinbase_tag_suffix = if trimmed.is_empty() { None } else { Some(trimmed.to_string()) };
        }
    }

    // Update first instance fields if provided (for single-instance mode compatibility)
    if config.instances.is_empty() {
        config.instances.push(Default::default());
    }
    let instance = &mut config.instances[0];

    if let Some(port) = updates.get("stratum_port").and_then(|v| v.as_str()) {
        instance.stratum_port = crate::net_utils::normalize_port(port);
    }
    if let Some(diff) = updates.get("min_share_diff").and_then(|v| v.as_u64()) {
        instance.min_share_diff = u32::try_from(diff)?;
    }
    if let Some(port) = updates.get("prom_port").and_then(|v| v.as_str()) {
        let normalized = crate::net_utils::normalize_port(port);
        if normalized.is_empty() {
            instance.prom_port = None;
        } else {
            instance.prom_port = Some(normalized);
        }
    } else if updates.get("prom_port").map(|v| v.is_null()).unwrap_or(false) {
        instance.prom_port = None;
    }

    // Convert back to YAML with flattened global fields
    let yaml_content = config.to_yaml().map_err(|e| format!("Failed to serialize config to YAML: {}", e))?;

    // Check the entire document with the same loader used at startup.
    BridgeConfig::from_yaml(&yaml_content)?;
    fs::write(config_path, yaml_content)?;

    Ok(())
}

/// Start Prometheus metrics server
pub async fn start_prom_server(port: &str, instance_id: &str) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    use std::net::SocketAddr;
    use tokio::net::TcpListener;

    init_metrics();

    let instance_id = instance_id.to_string();

    let addr_str = bind_addr_from_port(port);

    let addr: SocketAddr = addr_str.parse()?;
    let listener = TcpListener::bind(addr).await?;

    tracing::debug!("Hosting prom stats on {}/metrics", addr);
    let enabled = matches!(
        std::env::var("RKSTRATUM_ALLOW_CONFIG_WRITE").as_deref(),
        Ok("1") | Ok("true") | Ok("TRUE") | Ok("yes") | Ok("YES") | Ok("on") | Ok("ON")
    );
    let config_write_token = config_write_token(addr, enabled, std::env::var("RKSTRATUM_CONFIG_WRITE_TOKEN").ok());
    if enabled && config_write_token.is_none() {
        tracing::warn!("Config writes require a loopback Prometheus bind and a valid RKSTRATUM_CONFIG_WRITE_TOKEN");
    }
    serve_http_loop(listener, HttpMode::Instance { instance_id, web_bind: addr_str, config_write_token }).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    async fn send_request(mode: HttpMode, request: &str) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            handle_one_connection(stream, mode).await.unwrap();
        });

        let mut client = tokio::net::TcpStream::connect(addr).await.unwrap();
        client.write_all(request.as_bytes()).await.unwrap();
        let mut buf = Vec::new();
        client.read_to_end(&mut buf).await.unwrap();
        server.await.unwrap();
        String::from_utf8_lossy(&buf).to_string()
    }

    fn temp_config_path() -> PathBuf {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
        std::env::temp_dir().join(format!("rkstratum_config_test_{}_{}.yaml", std::process::id(), nanos))
    }

    #[test]
    fn dashboard_static_routes_serve_embedded_assets() {
        for (path, expected) in [
            ("/", &include_bytes!("../static/index.html")[..]),
            ("/index.html", &include_bytes!("../static/index.html")[..]),
            ("/raw.html", &include_bytes!("../static/raw.html")[..]),
            ("/static/css/site.css", &include_bytes!("../static/css/site.css")[..]),
        ] {
            let (_, bytes) = try_read_static_file(path).unwrap();
            assert_eq!(bytes, expected, "{path}");
        }
        assert!(try_read_static_file("/static/missing.css").is_none());
    }

    #[tokio::test]
    async fn disconnected_worker_block_totals_remain_available() {
        init_metrics();
        let worker = WorkerContext {
            instance_id: "block-totals-test".to_string(),
            worker_name: "offline-miner".to_string(),
            miner: "test".to_string(),
            wallet: "test-wallet".to_string(),
            ip: "127.0.0.1".to_string(),
        };
        let recorded = BLOCK_GAUGE_HISTORY_LIMIT + 2;
        for index in 0..recorded {
            record_block_found(&worker, index as u64, index as u64, format!("{index:064x}"));
        }
        record_disconnect(&worker);

        let stats = get_stats_json(&worker.instance_id).await;
        assert!(!stats.workers.iter().any(|w| w.worker == worker.worker_name));
        let total = stats.blockTotals.iter().find(|w| w.worker == worker.worker_name).unwrap();
        assert_eq!(total.wallet, worker.wallet);
        assert_eq!(total.blocks, recorded as u64);

        let retained: Vec<_> = stats.blocks.iter().filter(|b| b.worker == worker.worker_name && b.wallet == worker.wallet).collect();
        assert!(retained.len() <= BLOCK_GAUGE_HISTORY_LIMIT);
        assert!(!retained.iter().any(|b| b.hash == format!("{:064x}", 0)));
        let latest_hash = format!("{:064x}", recorded - 1);
        assert!(retained.iter().any(|b| b.hash == latest_hash));
    }

    #[tokio::test]
    async fn long_worker_names_keep_distinct_metrics_and_activity() {
        init_metrics();
        let worker = |suffix: &str| WorkerContext {
            instance_id: "long-worker-test".to_owned(),
            worker_name: metric_worker_name(&format!("{}{suffix}", "a".repeat(MAX_WORKER_LABEL_BYTES))),
            miner: "test".to_owned(),
            wallet: "same-wallet".to_owned(),
            ip: "127.0.0.1".to_owned(),
        };
        let first = worker("one");
        let second = worker("two");
        assert_eq!(first.worker_name.len(), MAX_WORKER_LABEL_BYTES);
        assert_eq!(worker("one").worker_name, first.worker_name);
        assert_ne!(first.worker_name, second.worker_name);
        assert_eq!(metric_worker_name(&"x".repeat(MAX_WORKER_LABEL_BYTES)), "x".repeat(MAX_WORKER_LABEL_BYTES));
        record_share_found(&first, 1.0);
        record_share_found(&second, 1.0);
        assert_eq!(get_stats_json(&first.instance_id).await.workers.len(), 2);
        record_disconnect(&first);
        let stats = get_stats_json(&first.instance_id).await;
        assert_eq!(stats.workers.len(), 1);
        assert_eq!(stats.workers[0].worker, second.worker_name);
        record_disconnect(&second);
    }

    #[tokio::test]
    async fn session_series_eviction_removes_children_and_preserves_lifetime_shares() {
        init_metrics();
        let mut worker = WorkerContext {
            instance_id: "session-eviction-test".to_string(),
            worker_name: "old-worker".to_string(),
            miner: "oversized-app".repeat(512),
            wallet: "test-wallet".to_string(),
            ip: "127.0.0.1".to_string(),
        };
        let old_labels = worker.label_values().map(str::to_owned);
        assert_eq!(old_labels[2], "other");

        // Use a private one-entry history to exercise eviction without evicting other tests' workers.
        let history = parking_lot::Mutex::new(LruCache::new(NonZeroUsize::MIN));
        with_retained_series(&history, worker.label_values(), remove_worker_series, || {
            ensure_worker_session_metrics(&worker, 100.0);
            record_share_found(&worker, 8192.0);
            record_stale_share(&worker);
        });

        worker.worker_name = metric_worker_name(&"é".repeat(MAX_WORKER_LABEL_BYTES));
        with_retained_series(&history, worker.label_values(), remove_worker_series, || {
            ensure_worker_session_metrics(&worker, 200.0);
        });
        assert_eq!(worker.label_values()[1].len(), MAX_WORKER_LABEL_BYTES - 1);

        let families = filter_metric_families_for_instance(prometheus::gather(), &worker.instance_id);
        assert!(families.iter().any(|family| family.name() == "ks_worker_start_time"));
        for family in families {
            assert!(!family.name().starts_with("ks_blocks_"), "authorization must not create lifetime block counters");
            for metric in family.get_metric() {
                assert!(!metric.get_label().iter().any(|label| label.name() == "worker" && label.value() == old_labels[1]));
            }
        }
        let stats = get_stats_json(&worker.instance_id).await;
        assert_eq!(stats.totalShares, 1);
        assert_eq!(stats.workers.len(), 1);
        assert_eq!(stats.workers[0].worker, worker.label_values()[1]);
    }

    #[test]
    fn worker_session_metric_reinitialization_preserves_accounting() {
        init_metrics();
        let worker = WorkerContext {
            instance_id: "session-accounting-test".to_string(),
            worker_name: "reconnecting-miner".to_string(),
            miner: "test".to_string(),
            wallet: "test-wallet".to_string(),
            ip: "127.0.0.1".to_string(),
        };
        let labels = worker.labels();
        let start = WORKER_START_TIME.get().unwrap().with_label_values(&labels);
        let difficulty = WORKER_CURRENT_DIFFICULTY.get().unwrap().with_label_values(&labels);
        let shares = SHARE_COUNTER.get().unwrap().with_label_values(&labels);

        ensure_worker_session_metrics(&worker, 100.0);
        update_worker_difficulty(&worker, 8192.0);
        record_share_found(&worker, 8192.0);
        record_disconnect(&worker);

        let key = format!("{}:{}:{}", worker.instance_id, worker.worker_name, worker.wallet);
        let activity = WORKER_LAST_ACTIVITY.get().unwrap();
        assert!(!activity.lock().contains(&key));
        record_new_job(&worker);
        update_worker_difficulty(&worker, 8192.0);
        assert!(!activity.lock().contains(&key));

        ensure_worker_session_metrics(&worker, 200.0);
        assert_eq!(start.get(), 100.0);
        assert_eq!(difficulty.get(), 8192.0);
        assert_eq!(shares.get(), 1.0);
        assert!(activity.lock().contains(&key));
        record_disconnect(&worker);
    }

    #[tokio::test]
    async fn test_http_routing_and_config_write() {
        let config_path = temp_config_path();
        set_web_config_path(config_path.clone());
        std::fs::write(
            &config_path,
            r#"
kaspad_address: "127.0.0.1:16110"
stratum_port: ":5555"
min_share_diff: 8192
"#,
        )
        .unwrap();

        set_web_status_config("127.0.0.1:16110".to_string(), 2);

        let token = "a".repeat(64);
        let addr: std::net::SocketAddr = "127.0.0.1:0".parse().unwrap();
        let instance_mode = |addr: std::net::SocketAddr, enabled, token| HttpMode::Instance {
            instance_id: "0".to_string(),
            web_bind: addr.to_string(),
            config_write_token: config_write_token(addr, enabled, token),
        };
        let mode = instance_mode(addr, true, Some(token.clone()));

        let status_resp = send_request(mode.clone(), "GET /api/status HTTP/1.1\r\n\r\n").await;
        assert!(status_resp.contains("200 OK"));
        assert!(status_resp.contains("Connection: close"));
        assert!(status_resp.contains("\"kaspad_address\""));
        assert!(status_resp.contains("\"instances\":2"));

        let stats_resp = send_request(mode.clone(), "GET /api/stats HTTP/1.1\r\n\r\n").await;
        assert!(stats_resp.contains("200 OK"));
        assert!(stats_resp.contains("application/json"));

        let config_resp = send_request(mode.clone(), "GET /api/config HTTP/1.1\r\n\r\n").await;
        assert!(config_resp.contains("200 OK"));
        assert!(config_resp.contains("\"kaspad_address\""));

        let original = std::fs::read(&config_path).unwrap();
        let json_body = r#"{"kaspad_address":"127.0.0.2:16110","stratum_port":":5556","min_share_diff":4096}"#;
        let post =
            |headers: &str, body: &str| format!("POST /api/config HTTP/1.1\r\n{headers}Content-Length: {}\r\n\r\n{body}", body.len());
        let auth = format!("aUtHoRiZaTiOn: Bearer {token}\r\n");
        for (test_mode, headers) in [
            (mode.clone(), String::new()),
            (mode.clone(), format!("Authorization: Bearer {}\r\n", "b".repeat(64))),
            (mode.clone(), format!("{auth}{auth}")),
            (mode.clone(), format!("{auth}oRiGiN: null\r\n")),
            (instance_mode(addr, false, Some(token.clone())), auth.clone()),
            (instance_mode(addr, true, None), auth.clone()),
            (instance_mode(addr, true, Some("short".to_string())), auth.clone()),
            (instance_mode("0.0.0.0:0".parse().unwrap(), true, Some(token)), auth.clone()),
        ] {
            let response = send_request(test_mode, &post(&headers, json_body)).await;
            assert!(response.starts_with("HTTP/1.1 403"), "{response}");
            assert_eq!(std::fs::read(&config_path).unwrap(), original);
        }

        let aggregated = HttpMode::Aggregated { web_bind: addr.to_string() };
        let response = send_request(aggregated, &post(&auth, json_body)).await;
        assert!(response.starts_with("HTTP/1.1 404"));
        assert_eq!(std::fs::read(&config_path).unwrap(), original);

        for invalid_body in [r#"{"stratum_port":""}"#, r#"{"extranonce_size":256}"#] {
            let response = send_request(mode.clone(), &post(&auth, invalid_body)).await;
            assert!(response.contains("\"success\": false"));
            assert_eq!(std::fs::read(&config_path).unwrap(), original);
        }

        let response = send_request(mode, &post(&auth, json_body)).await;
        assert!(response.contains("\"success\": true"));

        let saved = std::fs::read_to_string(&config_path).unwrap();
        assert!(!saved.contains("global:"));
        assert!(saved.contains("instances:"));
        let parsed = BridgeConfig::from_yaml(&saved).unwrap();
        assert_eq!(parsed.global.kaspad_address, "127.0.0.2:16110");
        assert_eq!(parsed.instances[0].stratum_port, ":5556");
        assert_eq!(parsed.instances[0].min_share_diff, 4096);
        std::fs::remove_file(config_path).unwrap();
    }
}

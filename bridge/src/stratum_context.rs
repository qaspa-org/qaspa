use crate::jsonrpc_event::{JsonRpcEvent, JsonRpcResponse};
use crate::log_colors::LogColors;
use hex;
use parking_lot::Mutex;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;
use tokio::sync::mpsc;

/// Error for disconnected clients
#[derive(Debug, thiserror::Error)]
#[error("disconnecting")]
pub struct ErrorDisconnected;

/// Release the write lock on cancellation, and close sockets that may contain
/// a partially written JSON frame instead of reusing them.
struct PendingWrite<'a> {
    busy: &'a AtomicBool,
    ctx: &'a StratumContext,
    slot: &'a Mutex<Option<tokio::io::WriteHalf<TcpStream>>>,
    half: Option<tokio::io::WriteHalf<TcpStream>>,
    completed: bool,
}

impl Drop for PendingWrite<'_> {
    fn drop(&mut self) {
        if !self.completed {
            // write_all is not cancellation-safe: it may already have emitted
            // some bytes. Disconnect rather than append another JSON frame.
            self.ctx.disconnect();
        }
        if let Some(half) = self.half.take() {
            // Serialize restoration with disconnect's removal of the socket.
            let mut slot = self.slot.lock();
            if !self.ctx.disconnecting.load(Ordering::Acquire) {
                *slot = Some(half);
            }
        }
        // A disconnected socket half has been dropped before releasing the lock.
        self.busy.store(false, Ordering::Release);
    }
}

/// Context summary for logging
#[derive(Debug, Clone)]
pub struct ContextSummary {
    pub remote_addr: String,
    pub remote_port: u16,
    pub wallet_addr: String,
    pub worker_name: String,
    pub remote_app: String,
}

/// Stratum client context
pub struct StratumContext {
    pub remote_addr: String,
    pub remote_port: u16,
    pub wallet_addr: Arc<Mutex<String>>,
    authorization_epoch: Arc<AtomicU64>,
    pub worker_name: Arc<Mutex<String>>,
    pub canxium_addr: Arc<Mutex<String>>,
    pub remote_app: Arc<Mutex<String>>,
    pub id: Arc<Mutex<i32>>,
    pub extranonce: Arc<Mutex<String>>,
    pub state: Arc<crate::mining_state::MiningState>,
    disconnecting: Arc<AtomicBool>,
    write_lock: Arc<AtomicBool>,
    read_half: Arc<Mutex<Option<tokio::io::ReadHalf<TcpStream>>>>,
    write_half: Arc<Mutex<Option<tokio::io::WriteHalf<TcpStream>>>>,
    on_disconnect: mpsc::UnboundedSender<Arc<StratumContext>>,
}

impl StratumContext {
    pub fn new(
        remote_addr: String,
        remote_port: u16,
        stream: TcpStream,
        state: Arc<crate::mining_state::MiningState>,
        on_disconnect: mpsc::UnboundedSender<Arc<StratumContext>>,
    ) -> Arc<Self> {
        let (read_half, write_half) = tokio::io::split(stream);
        Arc::new(Self {
            remote_addr,
            remote_port,
            wallet_addr: Arc::new(Mutex::new(String::new())),
            authorization_epoch: Arc::new(AtomicU64::new(0)),
            worker_name: Arc::new(Mutex::new(String::new())),
            canxium_addr: Arc::new(Mutex::new(String::new())),
            remote_app: Arc::new(Mutex::new(String::new())),
            id: Arc::new(Mutex::new(0)),
            extranonce: Arc::new(Mutex::new(String::new())),
            state,
            disconnecting: Arc::new(AtomicBool::new(false)),
            write_lock: Arc::new(AtomicBool::new(false)),
            read_half: Arc::new(Mutex::new(Some(read_half))),
            write_half: Arc::new(Mutex::new(Some(write_half))),
            on_disconnect,
        })
    }

    /// Invalidate previously issued work on every successful authorization,
    /// including A -> B -> A where the receiver string returns to its old value.
    pub fn set_authorized_address(&self, address: String) {
        let mut current = self.wallet_addr.lock();
        *current = address;
        self.authorization_epoch.fetch_add(1, Ordering::AcqRel);
    }

    /// Read the payout and its generation under the same existing mutex.
    pub fn authorization_snapshot(&self) -> (String, u64) {
        let current = self.wallet_addr.lock();
        (current.clone(), self.authorization_epoch.load(Ordering::Acquire))
    }

    /// Read while holding wallet_addr when an atomic payout/job decision is needed.
    pub fn authorization_epoch(&self) -> u64 {
        self.authorization_epoch.load(Ordering::Acquire)
    }

    /// Check if client is connected
    pub fn connected(&self) -> bool {
        !self.disconnecting.load(Ordering::Acquire)
    }

    /// Get client ID
    pub fn id(&self) -> Option<i32> {
        let id = *self.id.lock();
        if id > 0 { Some(id) } else { None }
    }

    /// Set client ID
    pub fn set_id(&self, id: i32) {
        *self.id.lock() = id;
    }

    /// Get context summary
    pub fn summary(&self) -> ContextSummary {
        ContextSummary {
            remote_addr: self.remote_addr.clone(),
            remote_port: self.remote_port,
            wallet_addr: self.wallet_addr.lock().clone(),
            worker_name: self.worker_name.lock().clone(),
            remote_app: self.remote_app.lock().clone(),
        }
    }

    /// Get remote address string
    pub fn remote_addr(&self) -> &str {
        &self.remote_addr
    }

    /// Get remote port
    pub fn remote_port(&self) -> u16 {
        self.remote_port
    }

    /// Assign a stable display label when the miner omits `wallet.worker` in authorize.
    ///
    /// Uses connection id (`asic-3`), not IP, so Prometheus/dashboard metrics stay non-empty and
    /// do not leak addresses.
    pub fn ensure_default_worker_name(&self) {
        let mut name = self.worker_name.lock();
        if !name.trim().is_empty() {
            return;
        }
        *name = if let Some(id) = self.id() { format!("asic-{}", id) } else { format!("asic-{}", self.remote_port) };
    }

    /// Worker label for stats, Prometheus, and dashboard (never empty after authorize).
    pub fn effective_worker_name(&self) -> String {
        self.ensure_default_worker_name();
        self.worker_name.lock().clone()
    }

    /// Send a JSON-RPC response
    pub async fn reply(&self, response: JsonRpcResponse) -> Result<(), ErrorDisconnected> {
        if self.disconnecting.load(Ordering::Acquire) {
            return Err(ErrorDisconnected);
        }

        let json = serde_json::to_string(&response).map_err(|_| ErrorDisconnected)?;
        let data = format!("{}\n", json);

        // Get client context for detailed logging
        let wallet_addr = self.wallet_addr.lock().clone();
        let worker_name = self.worker_name.lock().clone();
        let remote_app = self.remote_app.lock().clone();

        // Log outgoing response at DEBUG level (detailed logs moved to debug)
        tracing::debug!("{}", LogColors::bridge_to_asic("========================================"));
        tracing::debug!("{}", LogColors::bridge_to_asic("===== SENDING RESPONSE TO ASIC ===== "));
        tracing::debug!("{}", LogColors::bridge_to_asic("========================================"));
        tracing::debug!("{} {}", LogColors::bridge_to_asic("[BRIDGE->ASIC]"), LogColors::label("Client Information:"));
        tracing::debug!(
            "{} {} {}",
            LogColors::bridge_to_asic("[BRIDGE->ASIC]"),
            LogColors::label("  - IP Address:"),
            format!("{}:{}", self.remote_addr, self.remote_port)
        );
        tracing::debug!(
            "{} {} {}",
            LogColors::bridge_to_asic("[BRIDGE->ASIC]"),
            LogColors::label("  - Wallet Address:"),
            format!("'{}'", wallet_addr)
        );
        tracing::debug!(
            "{} {} {}",
            LogColors::bridge_to_asic("[BRIDGE->ASIC]"),
            LogColors::label("  - Worker Name:"),
            format!("'{}'", worker_name)
        );
        tracing::debug!(
            "{} {} {}",
            LogColors::bridge_to_asic("[BRIDGE->ASIC]"),
            LogColors::label("  - Miner Application:"),
            format!("'{}'", remote_app)
        );
        tracing::debug!("{} {}", LogColors::bridge_to_asic("[BRIDGE->ASIC]"), LogColors::label("Response Details:"));
        tracing::debug!(
            "{} {} {}",
            LogColors::bridge_to_asic("[BRIDGE->ASIC]"),
            LogColors::label("  - Response ID:"),
            format!("{:?}", response.id)
        );
        tracing::debug!(
            "{} {} {}",
            LogColors::bridge_to_asic("[BRIDGE->ASIC]"),
            LogColors::label("  - Response Type:"),
            "JSON-RPC Response"
        );
        if let Some(ref result) = response.result {
            let result_str = serde_json::to_string(result).unwrap_or_else(|_| "N/A".to_string());
            tracing::debug!("{} {} {}", LogColors::bridge_to_asic("[BRIDGE->ASIC]"), LogColors::label("  - Result:"), result_str);
            tracing::debug!(
                "{} {} {}",
                LogColors::bridge_to_asic("[BRIDGE->ASIC]"),
                LogColors::label("  - Result Length:"),
                format!("{} characters", result_str.len())
            );
        }
        if let Some(ref error) = response.error {
            let error_str = serde_json::to_string(error).unwrap_or_else(|_| "N/A".to_string());
            tracing::debug!("{} {} {}", LogColors::bridge_to_asic("[BRIDGE->ASIC]"), LogColors::error("  - Error:"), error_str);
            tracing::debug!(
                "{} {} {}",
                LogColors::bridge_to_asic("[BRIDGE->ASIC]"),
                LogColors::label("  - Error Length:"),
                format!("{} characters", error_str.len())
            );
        }
        tracing::debug!("{} {}", LogColors::bridge_to_asic("[BRIDGE->ASIC]"), LogColors::label("Message Data:"));
        tracing::debug!("{} {} {}", LogColors::bridge_to_asic("[BRIDGE->ASIC]"), LogColors::label("  - Raw JSON:"), json);
        tracing::debug!(
            "{} {} {}",
            LogColors::bridge_to_asic("[BRIDGE->ASIC]"),
            LogColors::label("  - JSON Length:"),
            format!("{} characters", json.len())
        );
        tracing::debug!(
            "{} {} {}",
            LogColors::bridge_to_asic("[BRIDGE->ASIC]"),
            LogColors::label("  - Total Bytes (with newline):"),
            format!("{} bytes", data.len())
        );
        tracing::debug!(
            "{} {} {}",
            LogColors::bridge_to_asic("[BRIDGE->ASIC]"),
            LogColors::label("  - Raw Bytes (hex):"),
            hex::encode(data.as_bytes())
        );
        tracing::debug!("{}", LogColors::bridge_to_asic("========================================"));

        self.write_data(data.as_bytes()).await?;
        Ok(())
    }

    /// Send a JSON-RPC event
    pub async fn send(&self, event: JsonRpcEvent) -> Result<(), ErrorDisconnected> {
        if self.disconnecting.load(Ordering::Acquire) {
            return Err(ErrorDisconnected);
        }

        let json = serde_json::to_string(&event).map_err(|_| ErrorDisconnected)?;
        let data = format!("{}\n", json);

        // Get client context for detailed logging
        let wallet_addr = self.wallet_addr.lock().clone();
        let worker_name = self.worker_name.lock().clone();
        let remote_app = self.remote_app.lock().clone();
        let params_str = serde_json::to_string(&event.params).unwrap_or_else(|_| "[]".to_string());

        // Log outgoing event at DEBUG level (detailed logs moved to debug)
        tracing::debug!("{}", LogColors::bridge_to_asic("========================================"));
        tracing::debug!("{}", LogColors::bridge_to_asic("===== SENDING EVENT TO ASIC ===== "));
        tracing::debug!("{}", LogColors::bridge_to_asic("========================================"));
        tracing::debug!("{} {}", LogColors::bridge_to_asic("[BRIDGE->ASIC]"), LogColors::label("Client Information:"));
        tracing::debug!(
            "{} {} {}",
            LogColors::bridge_to_asic("[BRIDGE->ASIC]"),
            LogColors::label("  - IP Address:"),
            format!("{}:{}", self.remote_addr, self.remote_port)
        );
        tracing::debug!(
            "{} {} {}",
            LogColors::bridge_to_asic("[BRIDGE->ASIC]"),
            LogColors::label("  - Wallet Address:"),
            format!("'{}'", wallet_addr)
        );
        tracing::debug!(
            "{} {} {}",
            LogColors::bridge_to_asic("[BRIDGE->ASIC]"),
            LogColors::label("  - Worker Name:"),
            format!("'{}'", worker_name)
        );
        tracing::debug!(
            "{} {} {}",
            LogColors::bridge_to_asic("[BRIDGE->ASIC]"),
            LogColors::label("  - Miner Application:"),
            format!("'{}'", remote_app)
        );
        tracing::debug!("{} {}", LogColors::bridge_to_asic("[BRIDGE->ASIC]"), LogColors::label("Event Details:"));
        tracing::debug!(
            "{} {} {}",
            LogColors::bridge_to_asic("[BRIDGE->ASIC]"),
            LogColors::label("  - Method:"),
            format!("'{}'", event.method)
        );
        tracing::debug!(
            "{} {} {}",
            LogColors::bridge_to_asic("[BRIDGE->ASIC]"),
            LogColors::label("  - Event ID:"),
            format!("{:?}", event.id)
        );
        tracing::debug!(
            "{} {} {}",
            LogColors::bridge_to_asic("[BRIDGE->ASIC]"),
            LogColors::label("  - JSON-RPC Version:"),
            format!("'{}'", event.jsonrpc)
        );
        tracing::debug!(
            "{} {} {}",
            LogColors::bridge_to_asic("[BRIDGE->ASIC]"),
            LogColors::label("  - Format:"),
            "Standard JSON-RPC (with jsonrpc field)"
        );
        tracing::debug!("{} {}", LogColors::bridge_to_asic("[BRIDGE->ASIC]"), LogColors::label("Parameters:"));
        tracing::debug!(
            "{} {} {}",
            LogColors::bridge_to_asic("[BRIDGE->ASIC]"),
            LogColors::label("  - Params Count:"),
            event.params.len()
        );
        tracing::debug!("{} {} {}", LogColors::bridge_to_asic("[BRIDGE->ASIC]"), LogColors::label("  - Params JSON:"), params_str);
        tracing::debug!(
            "{} {} {}",
            LogColors::bridge_to_asic("[BRIDGE->ASIC]"),
            LogColors::label("  - Params Length:"),
            format!("{} characters", params_str.len())
        );
        // Log each param individually
        for (idx, param) in event.params.iter().enumerate() {
            let param_str = serde_json::to_string(param).unwrap_or_else(|_| "N/A".to_string());
            let param_type = if param.is_string() {
                "String".to_string()
            } else if param.is_number() {
                "Number".to_string()
            } else if param.is_array() {
                "Array".to_string()
            } else if param.is_object() {
                "Object".to_string()
            } else if param.is_boolean() {
                "Boolean".to_string()
            } else {
                "Null".to_string()
            };
            tracing::debug!(
                "{} {} {}",
                LogColors::bridge_to_asic("[BRIDGE->ASIC]"),
                LogColors::label(&format!("  - Param[{}]:", idx)),
                format!("{} (type: {})", param_str, param_type)
            );
        }
        tracing::debug!("{} {}", LogColors::bridge_to_asic("[BRIDGE->ASIC]"), LogColors::label("Message Data:"));
        tracing::debug!("{} {} {}", LogColors::bridge_to_asic("[BRIDGE->ASIC]"), LogColors::label("  - Raw JSON:"), json);
        tracing::debug!(
            "{} {} {}",
            LogColors::bridge_to_asic("[BRIDGE->ASIC]"),
            LogColors::label("  - JSON Length:"),
            format!("{} characters", json.len())
        );
        tracing::debug!(
            "{} {} {}",
            LogColors::bridge_to_asic("[BRIDGE->ASIC]"),
            LogColors::label("  - Total Bytes (with newline):"),
            format!("{} bytes", data.len())
        );
        tracing::debug!(
            "{} {} {}",
            LogColors::bridge_to_asic("[BRIDGE->ASIC]"),
            LogColors::label("  - Raw Bytes (hex):"),
            hex::encode(data.as_bytes())
        );
        tracing::debug!("{}", LogColors::bridge_to_asic("========================================"));

        self.write_data(data.as_bytes()).await?;
        Ok(())
    }

    /// Send a minimal Stratum notification (method + params only, no id or jsonrpc)
    /// This matches the format used by the stratum crate and expected by IceRiver ASICs
    pub async fn send_notification(&self, method: &str, params: Vec<serde_json::Value>) -> Result<(), ErrorDisconnected> {
        if self.disconnecting.load(Ordering::Acquire) {
            return Err(ErrorDisconnected);
        }

        // Manually construct JSON without id or jsonrpc fields (matches StratumNotification format)
        let notification = serde_json::json!({
            "method": method,
            "params": params
        });

        let json = serde_json::to_string(&notification).map_err(|_| ErrorDisconnected)?;
        let data = format!("{}\n", json);

        // Get client context for detailed logging
        let wallet_addr = self.wallet_addr.lock().clone();
        let worker_name = self.worker_name.lock().clone();
        let remote_app = self.remote_app.lock().clone();
        let params_str = serde_json::to_string(&params).unwrap_or_else(|_| "[]".to_string());

        // Log outgoing notification at DEBUG level (detailed logs moved to debug)
        tracing::debug!("{}", LogColors::bridge_to_asic("========================================"));
        tracing::debug!("{}", LogColors::bridge_to_asic("===== SENDING NOTIFICATION TO ASIC ===== "));
        tracing::debug!("{}", LogColors::bridge_to_asic("========================================"));
        tracing::debug!("{} {}", LogColors::bridge_to_asic("[BRIDGE->ASIC]"), LogColors::label("Client Information:"));
        tracing::debug!(
            "{} {} {}",
            LogColors::bridge_to_asic("[BRIDGE->ASIC]"),
            LogColors::label("  - IP Address:"),
            format!("{}:{}", self.remote_addr, self.remote_port)
        );
        tracing::debug!(
            "{} {} {}",
            LogColors::bridge_to_asic("[BRIDGE->ASIC]"),
            LogColors::label("  - Wallet Address:"),
            format!("'{}'", wallet_addr)
        );
        tracing::debug!(
            "{} {} {}",
            LogColors::bridge_to_asic("[BRIDGE->ASIC]"),
            LogColors::label("  - Worker Name:"),
            format!("'{}'", worker_name)
        );
        tracing::debug!(
            "{} {} {}",
            LogColors::bridge_to_asic("[BRIDGE->ASIC]"),
            LogColors::label("  - Miner Application:"),
            format!("'{}'", remote_app)
        );
        tracing::debug!("{} {}", LogColors::bridge_to_asic("[BRIDGE->ASIC]"), LogColors::label("Notification Details:"));
        tracing::debug!(
            "{} {} {}",
            LogColors::bridge_to_asic("[BRIDGE->ASIC]"),
            LogColors::label("  - Method:"),
            format!("'{}'", method)
        );
        tracing::debug!(
            "{} {} {}",
            LogColors::bridge_to_asic("[BRIDGE->ASIC]"),
            LogColors::label("  - Format:"),
            "Minimal Stratum (no id/jsonrpc fields)"
        );
        tracing::debug!(
            "{} {} {}",
            LogColors::bridge_to_asic("[BRIDGE->ASIC]"),
            LogColors::label("  - Target:"),
            "IceRiver/BzMiner compatible"
        );
        tracing::debug!("{} {}", LogColors::bridge_to_asic("[BRIDGE->ASIC]"), LogColors::label("Parameters:"));
        tracing::debug!("{} {} {}", LogColors::bridge_to_asic("[BRIDGE->ASIC]"), LogColors::label("  - Params Count:"), params.len());
        tracing::debug!("{} {} {}", LogColors::bridge_to_asic("[BRIDGE->ASIC]"), LogColors::label("  - Params JSON:"), params_str);
        tracing::debug!(
            "{} {} {}",
            LogColors::bridge_to_asic("[BRIDGE->ASIC]"),
            LogColors::label("  - Params Length:"),
            format!("{} characters", params_str.len())
        );
        // Log each param individually
        for (idx, param) in params.iter().enumerate() {
            let param_str = serde_json::to_string(param).unwrap_or_else(|_| "N/A".to_string());
            let param_type = if param.is_string() {
                format!("String (length: {})", param.as_str().map(|s| s.len()).unwrap_or(0))
            } else if param.is_number() {
                "Number".to_string()
            } else if param.is_array() {
                format!("Array (length: {})", param.as_array().map(|a| a.len()).unwrap_or(0))
            } else if param.is_object() {
                "Object".to_string()
            } else if param.is_boolean() {
                "Boolean".to_string()
            } else {
                "Null".to_string()
            };
            tracing::debug!(
                "{} {} {}",
                LogColors::bridge_to_asic("[BRIDGE->ASIC]"),
                LogColors::label(&format!("  - Param[{}]:", idx)),
                format!("{} (type: {})", param_str, param_type)
            );
        }
        tracing::debug!("{} {}", LogColors::bridge_to_asic("[BRIDGE->ASIC]"), LogColors::label("Message Data:"));
        tracing::debug!("{} {} {}", LogColors::bridge_to_asic("[BRIDGE->ASIC]"), LogColors::label("  - Raw JSON:"), json);
        tracing::debug!(
            "{} {} {}",
            LogColors::bridge_to_asic("[BRIDGE->ASIC]"),
            LogColors::label("  - JSON Length:"),
            format!("{} characters", json.len())
        );
        tracing::debug!(
            "{} {} {}",
            LogColors::bridge_to_asic("[BRIDGE->ASIC]"),
            LogColors::label("  - Total Bytes (with newline):"),
            format!("{} bytes", data.len())
        );
        tracing::debug!(
            "{} {} {}",
            LogColors::bridge_to_asic("[BRIDGE->ASIC]"),
            LogColors::label("  - Raw Bytes (hex):"),
            hex::encode(data.as_bytes())
        );
        tracing::debug!("{}", LogColors::bridge_to_asic("========================================"));

        self.write_data(data.as_bytes()).await?;
        Ok(())
    }

    /// Write data to the connection with backoff
    async fn write_data(&self, data: &[u8]) -> Result<(), ErrorDisconnected> {
        // Check if already disconnected
        if self.disconnecting.load(Ordering::Acquire) {
            return Err(ErrorDisconnected);
        }

        for _ in 0..3 {
            if self.write_lock.compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed).is_ok() {
                let mut pending = PendingWrite {
                    busy: &self.write_lock,
                    ctx: self,
                    slot: &self.write_half,
                    half: self.write_half.lock().take(),
                    completed: false,
                };

                let result = if let Some(half) = pending.half.as_mut() {
                    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
                    tokio::time::timeout_at(deadline, half.write_all(data)).await
                } else {
                    return Err(ErrorDisconnected);
                };
                pending.completed = matches!(&result, Ok(Ok(())));
                // Cancellation or a partial/failed write closes the stream.
                drop(pending);

                match result {
                    Ok(Ok(_)) => return Ok(()),
                    Ok(Err(e)) => {
                        tracing::warn!("Write error: {}", e);
                        self.check_disconnect();
                        return Err(ErrorDisconnected);
                    }
                    Err(_) => {
                        // write_all may have sent part of a JSON frame already.
                        // Retrying from byte zero would corrupt the stream.
                        self.check_disconnect();
                        return Err(ErrorDisconnected);
                    }
                }
            } else {
                // Write blocked - wait and retry
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        }

        Err(ErrorDisconnected)
    }

    /// Reply with stale share error
    pub async fn reply_stale_share(&self, id: Option<Value>) -> Result<(), ErrorDisconnected> {
        tracing::debug!("[BRIDGE->ASIC] Preparing STALE SHARE response (Error Code: 21, Job not found)");
        self.reply(JsonRpcResponse::error(id, 21, "Job not found", None)).await
    }

    /// Reply with duplicate share error
    pub async fn reply_dupe_share(&self, id: Option<Value>) -> Result<(), ErrorDisconnected> {
        tracing::debug!("[BRIDGE->ASIC] Preparing DUPLICATE SHARE response (Error Code: 22, Duplicate share submitted)");
        self.reply(JsonRpcResponse::error(id, 22, "Duplicate share submitted", None)).await
    }

    /// Reply with bad share error
    pub async fn reply_bad_share(&self, id: Option<Value>) -> Result<(), ErrorDisconnected> {
        tracing::debug!("[BRIDGE->ASIC] Preparing BAD SHARE response (Error Code: 20, Unknown problem)");
        self.reply(JsonRpcResponse::error(id, 20, "Unknown problem", None)).await
    }

    /// Reply with low difficulty share error
    pub async fn reply_low_diff_share(&self, id: &serde_json::Value) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        tracing::debug!("[BRIDGE->ASIC] Preparing LOW DIFFICULTY SHARE response (Error Code: 23, Invalid difficulty)");
        self.reply(JsonRpcResponse::error(Some(id.clone()), 23, "Invalid difficulty", None))
            .await
            .map_err(|e| Box::new(std::io::Error::other(e.to_string())) as Box<dyn std::error::Error + Send + Sync>)
    }

    /// Send a response (async)
    #[allow(dead_code)]
    async fn send_response(&self, response: JsonRpcResponse) -> Result<(), ErrorDisconnected> {
        let json = serde_json::to_string(&response).map_err(|_| ErrorDisconnected)?;
        let data = format!("{}\n", json);
        self.write_data(data.as_bytes()).await
    }

    /// Disconnect the client
    pub fn disconnect(&self) {
        if !self.disconnecting.swap(true, Ordering::Release) {
            let worker_name = self.worker_name.lock().clone();
            let remote_app = self.remote_app.lock().clone();
            let wallet_addr = self.wallet_addr.lock().clone();
            let is_pre_handshake = worker_name.is_empty() && remote_app.is_empty() && wallet_addr.is_empty();
            if is_pre_handshake {
                tracing::debug!(
                    "disconnecting client {}:{} worker='{}' app='{}'",
                    self.remote_addr,
                    self.remote_port,
                    worker_name,
                    remote_app
                );
            } else {
                tracing::info!(
                    "disconnecting client {}:{} worker='{}' app='{}'",
                    self.remote_addr,
                    self.remote_port,
                    worker_name,
                    remote_app
                );
            }

            // Close the write half
            let write_half_opt = {
                let mut write_guard = self.write_half.lock();
                write_guard.take()
            };

            if let Some(mut write_half) = write_half_opt {
                // Try to shutdown gracefully in async context
                tokio::spawn(async move {
                    let _ = write_half.shutdown().await;
                });
            }

            // Close the read half
            let _ = {
                let mut read_guard = self.read_half.lock();
                read_guard.take()
            };

            // The existing listener owns on_disconnect cleanup and removes
            // this client from ClientHandler. The atomic swap above guarantees
            // that this event is emitted once, even for concurrent teardown.
            let _ = self.on_disconnect.send(Arc::new(self.clone()));
        }
    }

    fn check_disconnect(&self) {
        if !self.disconnecting.load(Ordering::Acquire) {
            // Spawn async disconnect
            let ctx = self.clone();
            tokio::spawn(async move {
                ctx.disconnect();
            });
        }
    }

    /// Get a reference to the read half (for reading)
    pub fn get_read_half(&self) -> parking_lot::MutexGuard<'_, Option<tokio::io::ReadHalf<TcpStream>>> {
        self.read_half.lock()
    }
}

impl Clone for StratumContext {
    fn clone(&self) -> Self {
        Self {
            remote_addr: self.remote_addr.clone(),
            remote_port: self.remote_port,
            wallet_addr: self.wallet_addr.clone(),
            authorization_epoch: self.authorization_epoch.clone(),
            worker_name: self.worker_name.clone(),
            canxium_addr: self.canxium_addr.clone(),
            remote_app: self.remote_app.clone(),
            id: self.id.clone(),
            extranonce: self.extranonce.clone(),
            state: self.state.clone(),
            disconnecting: self.disconnecting.clone(),
            write_lock: self.write_lock.clone(),
            read_half: self.read_half.clone(),
            write_half: self.write_half.clone(),
            on_disconnect: self.on_disconnect.clone(),
        }
    }
}

use serde_json::Value;

#[cfg(test)]
mod cancelled_write_tests {
    use super::*;
    use crate::mining_state::MiningState;

    #[tokio::test]
    async fn disconnect_emits_one_listener_cleanup_event() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let _miner = tokio::net::TcpStream::connect(listener.local_addr().unwrap()).await.unwrap();
        let (stream, _) = listener.accept().await.unwrap();
        let (tx, mut rx) = mpsc::unbounded_channel();
        let ctx = StratumContext::new("127.0.0.1".into(), 42, stream, Arc::new(MiningState::new()), tx);
        ctx.set_id(7);

        ctx.disconnect();
        let event = rx.try_recv().expect("disconnect must notify the existing listener");
        assert!(!event.connected());
        assert_eq!(event.id(), Some(7));
        ctx.disconnect();
        assert!(matches!(rx.try_recv(), Err(mpsc::error::TryRecvError::Empty)), "disconnect must emit once");
    }

    #[tokio::test]
    async fn completed_write_cannot_restore_socket_after_disconnect() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let _miner = tokio::net::TcpStream::connect(listener.local_addr().unwrap()).await.unwrap();
        let (stream, _) = listener.accept().await.unwrap();
        let (tx, _rx) = mpsc::unbounded_channel();
        let ctx = StratumContext::new("127.0.0.1".into(), 1, stream, Arc::new(MiningState::new()), tx);

        ctx.write_lock.store(true, Ordering::Release);
        let pending = PendingWrite {
            busy: &ctx.write_lock,
            ctx: &ctx,
            slot: &ctx.write_half,
            half: ctx.write_half.lock().take(),
            completed: true,
        };
        assert!(pending.half.is_some());
        ctx.disconnect();
        drop(pending);

        assert!(!ctx.connected());
        assert!(ctx.write_half.lock().is_none(), "disconnect must not restore a completed write half");
        assert!(!ctx.write_lock.load(Ordering::Acquire));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn cancelling_a_blocked_write_disconnects_without_leaking_lock() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let _miner = tokio::net::TcpStream::connect(listener.local_addr().unwrap()).await.unwrap();
        let (stream, _) = listener.accept().await.unwrap();
        let (tx, _rx) = mpsc::unbounded_channel();
        let ctx = StratumContext::new("127.0.0.1".into(), 1, stream, Arc::new(MiningState::new()), tx);

        let writer = Arc::clone(&ctx);
        let task = tokio::spawn(async move {
            // The peer deliberately does not read. This write must suspend.
            let payload = vec![b'x'; 16 * 1024 * 1024];
            writer.write_data(&payload).await
        });

        tokio::time::timeout(Duration::from_secs(2), async {
            while !ctx.write_lock.load(Ordering::Acquire) || ctx.write_half.lock().is_some() {
                assert!(!task.is_finished(), "large blocked TCP write completed unexpectedly");
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("blocked write did not acquire its socket half");
        task.abort();
        assert!(task.await.unwrap_err().is_cancelled());
        assert!(!ctx.write_lock.load(Ordering::Acquire), "cancelled write leaked its lock");
        assert!(!ctx.connected(), "partial frame must never be reused after cancellation");
        assert!(ctx.write_half.lock().is_none(), "cancelled socket must be closed");
    }
}

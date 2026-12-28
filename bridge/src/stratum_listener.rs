use crate::jsonrpc_event::JsonRpcEvent;
use crate::log_colors::LogColors;
use crate::mining_state::MiningState;
use crate::net_utils::bind_addr_from_port;
use crate::stratum_context::StratumContext;
use hex;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::io::AsyncReadExt;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Semaphore;
use tokio::sync::mpsc;
use tokio::sync::watch;
use tracing::{debug, error, info, warn};

/// Maximum permitted size (in bytes) for an incomplete Stratum line awaiting `\n`.
/// Legitimate JSON-RPC Stratum messages are well below this; the cap prevents unbounded
/// memory growth when a client sends data without a newline.
pub const MAX_STRATUM_LINE_BYTES: usize = 64 * 1024;

/// Live Stratum connections allowed by default, on all ports of the process together.
pub const DEFAULT_STRATUM_CONNECTIONS: usize = 128;
/// The highest limit an operator can set.
pub const MAX_STRATUM_CONNECTIONS: usize = 1024;

/// The connection slots of the process, kept within `1..=MAX_STRATUM_CONNECTIONS`. Every listener shares them.
pub fn connection_slots(limit: usize) -> Arc<Semaphore> {
    Arc::new(Semaphore::new(limit.clamp(1, MAX_STRATUM_CONNECTIONS)))
}

/// Append received data to the line buffer. Returns `false` if the append would exceed
/// [`MAX_STRATUM_LINE_BYTES`], leaving the buffer unchanged.
pub fn append_line_data(line_buffer: &mut String, data: &str) -> bool {
    if line_buffer.len().saturating_add(data.len()) > MAX_STRATUM_LINE_BYTES {
        return false;
    }
    line_buffer.push_str(data);
    true
}

/// Event handler function type
pub type EventHandler = Arc<
    dyn Fn(
            Arc<StratumContext>,
            JsonRpcEvent,
        )
            -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<(), Box<dyn std::error::Error + Send + Sync>>> + Send>>
        + Send
        + Sync,
>;

/// Client listener trait
pub trait StratumClientListener: Send + Sync {
    fn on_connect(&self, ctx: Arc<StratumContext>);
    fn on_disconnect(&self, ctx: Arc<StratumContext>);
}

/// State generator function type
pub type StateGenerator = Box<dyn Fn() -> Arc<dyn std::any::Any + Send + Sync> + Send + Sync>;

/// Stratum listener statistics
#[derive(Debug, Default)]
pub struct StratumStats {
    pub disconnects: u64,
}

/// Configuration for the Stratum listener
pub struct StratumListenerConfig {
    pub handler_map: Arc<HashMap<String, EventHandler>>,
    pub on_connect: Arc<dyn Fn(Arc<StratumContext>) + Send + Sync>,
    pub on_disconnect: Arc<dyn Fn(Arc<StratumContext>) + Send + Sync>,
    pub port: String,
    pub connection_slots: Arc<Semaphore>,
}

/// Stratum TCP listener
pub struct StratumListener {
    config: StratumListenerConfig,
    stats: Arc<parking_lot::Mutex<StratumStats>>,
    shutting_down: Arc<std::sync::atomic::AtomicBool>,
}

impl StratumListener {
    /// Create a new Stratum listener
    pub fn new(config: StratumListenerConfig) -> Self {
        Self {
            config,
            stats: Arc::new(parking_lot::Mutex::new(StratumStats::default())),
            shutting_down: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        }
    }

    /// Start listening for connections
    pub async fn listen(&self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        self.listen_impl(None).await
    }

    pub async fn listen_with_shutdown(
        &self,
        shutdown_rx: watch::Receiver<bool>,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        self.listen_impl(Some(shutdown_rx)).await
    }

    async fn listen_impl(
        &self,
        mut shutdown_rx: Option<watch::Receiver<bool>>,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        self.shutting_down.store(false, std::sync::atomic::Ordering::Release);

        // Ensure we bind to IPv4 (0.0.0.0) when given a bare port like ":5555" / "5555".
        let addr_str = bind_addr_from_port(&self.config.port);

        let listener =
            TcpListener::bind(&addr_str).await.map_err(|e| format!("failed listening to socket {}: {}", self.config.port, e))?;

        debug!("Stratum listener started on {}", self.config.port);

        let (disconnect_tx, mut disconnect_rx) = mpsc::unbounded_channel::<Arc<StratumContext>>();
        let on_disconnect = Arc::clone(&self.config.on_disconnect);
        let stats = self.stats.clone();

        let mut disconnect_shutdown_rx = shutdown_rx.clone();
        tokio::spawn(async move {
            loop {
                if let Some(ref mut rx) = disconnect_shutdown_rx {
                    tokio::select! {
                        _ = rx.changed() => {
                            if *rx.borrow() {
                                break;
                            }
                        }
                        maybe_ctx = disconnect_rx.recv() => {
                            let Some(ctx) = maybe_ctx else {
                                break;
                            };
                            info!("[CONNECTION] client disconnecting - {}", ctx.remote_addr);
                            info!("[CONNECTION] Disconnect event for {}:{}", ctx.remote_addr, ctx.remote_port);
                            stats.lock().disconnects += 1;
                            on_disconnect(ctx);
                        }
                    }
                } else {
                    let Some(ctx) = disconnect_rx.recv().await else {
                        break;
                    };
                    info!("[CONNECTION] client disconnecting - {}", ctx.remote_addr);
                    info!("[CONNECTION] Disconnect event for {}:{}", ctx.remote_addr, ctx.remote_port);
                    stats.lock().disconnects += 1;
                    on_disconnect(ctx);
                }
            }
        });

        loop {
            if let Some(ref mut rx) = shutdown_rx {
                tokio::select! {
                    _ = rx.changed() => {
                        if *rx.borrow() {
                            self.shutting_down.store(true, std::sync::atomic::Ordering::Release);
                            break;
                        }
                    }
                    result = listener.accept() => {
                        match result {
                            Ok((stream, addr)) => self.accept_client(stream, addr, &disconnect_tx),
                            Err(e) => {
                            if self.shutting_down.load(std::sync::atomic::Ordering::Acquire) {
                                info!("stopping listening due to server shutdown");
                                break;
                            }
                            error!("[CONNECTION] ===== FAILED TO ACCEPT INCOMING CONNECTION =====");
                            error!("[CONNECTION] Error: {}", e);
                            error!("[CONNECTION] Error kind: {:?}", e.kind());
                            error!("[CONNECTION] Failed to accept connection: {} (kind: {:?})", e, e.kind());
                            }
                        }
                    }
                }
            } else {
                match listener.accept().await {
                    Ok((stream, addr)) => self.accept_client(stream, addr, &disconnect_tx),
                    Err(e) => {
                        if self.shutting_down.load(std::sync::atomic::Ordering::Acquire) {
                            info!("stopping listening due to server shutdown");
                            break;
                        }
                        error!("[CONNECTION] ===== FAILED TO ACCEPT INCOMING CONNECTION =====");
                        error!("[CONNECTION] Error: {}", e);
                        error!("[CONNECTION] Error kind: {:?}", e.kind());
                        error!("[CONNECTION] Failed to accept connection: {} (kind: {:?})", e, e.kind());
                    }
                }
            }
        }

        Ok(())
    }

    /// Set up one accepted connection, or close it at once if every slot is taken. The slot is taken before any
    /// per-client state exists and belongs to the client's task, so every way the task ends releases it.
    fn accept_client(&self, stream: TcpStream, addr: SocketAddr, disconnect_tx: &mpsc::UnboundedSender<Arc<StratumContext>>) {
        let Ok(slot) = Arc::clone(&self.config.connection_slots).try_acquire_owned() else {
            crate::prom::record_connection_rejected();
            debug!("[CONNECTION] every connection slot is taken, closing {}", addr);
            return;
        };
        debug!("[CONNECTION] new client connecting - {}", addr);

        // Each client gets its own isolated state
        let state = Arc::new(MiningState::new());
        let ctx = StratumContext::new(addr.ip().to_string(), addr.port(), stream, state, disconnect_tx.clone());
        (self.config.on_connect)(ctx.clone());

        let handler_map = self.config.handler_map.clone();
        tokio::spawn(async move {
            let _slot = slot;
            Self::spawn_client_listener(ctx, &handler_map).await;
            debug!("[CONNECTION] Client listener task ended for {}", addr);
        });
    }

    /// Spawn a client listener task
    async fn spawn_client_listener(ctx: Arc<StratumContext>, handler_map: &Arc<HashMap<String, EventHandler>>) {
        debug!("[CLIENT_LISTENER] Starting client listener for {}:{}", ctx.remote_addr, ctx.remote_port);
        let mut buffer = [0u8; 1024];
        let mut line_buffer = String::new();
        let mut first_message = true;

        loop {
            // Check if disconnected
            if !ctx.connected() {
                debug!("[CLIENT_LISTENER] Client {}:{} disconnected", ctx.remote_addr, ctx.remote_port);
                break;
            }

            // Get read half for reading (must drop guard before await)
            let read_half_opt = {
                let mut read_guard = ctx.get_read_half();
                read_guard.take()
            };

            let read_result = if let Some(mut read_half) = read_half_opt {
                // Set read deadline
                let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(5);

                let result = tokio::time::timeout_at(deadline, read_half.read(&mut buffer)).await;

                // Disconnect sets its flag before taking this same slot.
                // Never restore the socket or dispatch data after teardown.
                {
                    let mut read_guard = ctx.get_read_half();
                    if !ctx.connected() {
                        break;
                    }
                    *read_guard = Some(read_half);
                }

                result
            } else {
                // Read half is None, disconnect
                warn!("[CONNECTION] Read half is None for {}, disconnecting", ctx.remote_addr);
                break;
            };

            match read_result {
                Ok(Ok(0)) => {
                    // EOF - client closed connection
                    let worker_name = ctx.worker_name.lock().clone();
                    let remote_app = ctx.remote_app.lock().clone();
                    let pending_buffer_bytes = line_buffer.len();
                    let is_pre_handshake = worker_name.is_empty() && remote_app.is_empty();
                    if is_pre_handshake && first_message && pending_buffer_bytes == 0 {
                        debug!(
                            "[CONNECTION] Client {}:{} closed connection (EOF) worker='{}' app='{}' first_message={} pending_buffer_bytes={}",
                            ctx.remote_addr, ctx.remote_port, worker_name, remote_app, first_message, pending_buffer_bytes
                        );
                    } else {
                        info!(
                            "[CONNECTION] Client {}:{} closed connection (EOF) worker='{}' app='{}' first_message={} pending_buffer_bytes={}",
                            ctx.remote_addr, ctx.remote_port, worker_name, remote_app, first_message, pending_buffer_bytes
                        );
                    }
                    break;
                }
                Ok(Ok(n)) => {
                    debug!("[CLIENT_LISTENER] Read {} bytes from {}:{}", n, ctx.remote_addr, ctx.remote_port);

                    // Remove null bytes and process
                    let data: Vec<u8> = buffer[..n].iter().copied().filter(|&b| b != 0).collect();

                    if first_message {
                        let wallet_addr = ctx.wallet_addr.lock().clone();
                        let worker_name = ctx.worker_name.lock().clone();
                        let remote_app = ctx.remote_app.lock().clone();
                        let message_str = String::from_utf8_lossy(&data);

                        // Check for HTTP/2/gRPC protocol in first message (before logging)
                        let first_line = message_str.lines().next().unwrap_or("").trim();
                        if first_line.starts_with("PRI * HTTP/2.0")
                            || first_line.starts_with("PRI * HTTP/2")
                            || first_line == "SM"
                            || first_line.starts_with("GET ")
                            || first_line.starts_with("POST ")
                            || first_line.starts_with("PUT ")
                            || first_line.starts_with("DELETE ")
                            || first_line.starts_with("HEAD ")
                            || first_line.starts_with("OPTIONS ")
                        {
                            error!("{}", LogColors::error("========================================"));
                            error!("{}", LogColors::error("===== PROTOCOL MISMATCH DETECTED (FIRST MESSAGE) ===== "));
                            error!("{}", LogColors::error("========================================"));
                            error!("{} {}", LogColors::error("[ERROR]"), LogColors::label("Client Information:"));
                            error!(
                                "{} {} {}",
                                LogColors::error("[ERROR]"),
                                LogColors::label("  - IP Address:"),
                                format!("{}:{}", ctx.remote_addr, ctx.remote_port)
                            );
                            error!(
                                "{} {} {}",
                                LogColors::error("[ERROR]"),
                                LogColors::label("  - Protocol Detected:"),
                                "HTTP/2 or HTTP (gRPC)"
                            );
                            error!(
                                "{} {} {}",
                                LogColors::error("[ERROR]"),
                                LogColors::label("  - Expected Protocol:"),
                                "Plain TCP/JSON-RPC (Stratum)"
                            );
                            error!(
                                "{} {} {}",
                                LogColors::error("[ERROR]"),
                                LogColors::label("  - First Message (hex):"),
                                hex::encode(&data)
                            );
                            error!(
                                "{} {} {}",
                                LogColors::error("[ERROR]"),
                                LogColors::label("  - First Message (string):"),
                                first_line
                            );
                            error!("{} {}", LogColors::error("[ERROR]"), LogColors::label("Action:"));
                            error!(
                                "{} {}",
                                LogColors::error("[ERROR]"),
                                "  * Rejecting connection - Stratum port only accepts JSON-RPC over plain TCP"
                            );
                            error!(
                                "{} {}",
                                LogColors::error("[ERROR]"),
                                "  * HTTP/2/gRPC connections should use the Kaspa node port (16110), not the bridge port (5555)"
                            );
                            error!("{} {}", LogColors::error("[ERROR]"), "  * Closing connection immediately");
                            error!("{}", LogColors::error("========================================"));

                            // Close connection
                            ctx.disconnect();
                            break;
                        }

                        debug!("{}", LogColors::asic_to_bridge("========================================"));
                        debug!("{}", LogColors::asic_to_bridge("===== FIRST MESSAGE FROM ASIC ===== "));
                        debug!("{}", LogColors::asic_to_bridge("========================================"));
                        debug!("{} {}", LogColors::asic_to_bridge("[ASIC->BRIDGE]"), LogColors::label("Connection Information:"));
                        debug!(
                            "{} {} {}",
                            LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                            LogColors::label("  - IP Address:"),
                            format!("{}:{}", ctx.remote_addr, ctx.remote_port)
                        );
                        debug!(
                            "{} {} {}",
                            LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                            LogColors::label("  - Wallet Address:"),
                            format!("'{}'", wallet_addr)
                        );
                        debug!(
                            "{} {} {}",
                            LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                            LogColors::label("  - Worker Name:"),
                            format!("'{}'", worker_name)
                        );
                        debug!(
                            "{} {} {}",
                            LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                            LogColors::label("  - Miner Application:"),
                            format!("'{}'", remote_app)
                        );
                        debug!("{} {}", LogColors::asic_to_bridge("[ASIC->BRIDGE]"), LogColors::label("First Message Data:"));
                        debug!(
                            "{} {} {}",
                            LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                            LogColors::label("  - Raw Bytes (hex):"),
                            hex::encode(&data)
                        );
                        debug!(
                            "{} {} {}",
                            LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                            LogColors::label("  - Raw Bytes Length:"),
                            format!("{} bytes", data.len())
                        );
                        debug!(
                            "{} {} {}",
                            LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                            LogColors::label("  - Message as String:"),
                            message_str
                        );
                        debug!(
                            "{} {} {}",
                            LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                            LogColors::label("  - String Length:"),
                            format!("{} characters", message_str.len())
                        );
                        debug!(
                            "{} {} {}",
                            LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                            LogColors::label("  - String Length:"),
                            format!("{} bytes (UTF-8)", message_str.len())
                        );
                        // Show byte-by-byte breakdown for first 100 bytes
                        if data.len() <= 100 {
                            debug!(
                                "{} {} {}",
                                LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                LogColors::label("  - Byte Breakdown:"),
                                format!("{:?}", data)
                            );
                        } else {
                            debug!(
                                "{} {} {}",
                                LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                LogColors::label("  - First 100 Bytes:"),
                                format!("{:?}", &data[..100.min(data.len())])
                            );
                        }
                        debug!("{}", LogColors::asic_to_bridge("========================================"));
                        first_message = false;
                    }

                    let chunk = String::from_utf8_lossy(&data);
                    if !append_line_data(&mut line_buffer, &chunk) {
                        warn!(
                            "[CONNECTION] Client {}:{} exceeded maximum Stratum line size ({} bytes), disconnecting",
                            ctx.remote_addr, ctx.remote_port, MAX_STRATUM_LINE_BYTES
                        );
                        ctx.disconnect();
                        break;
                    }

                    // Process complete lines
                    while let Some(newline_pos) = line_buffer.find('\n') {
                        let line = line_buffer[..newline_pos].trim().to_string();
                        line_buffer = line_buffer[newline_pos + 1..].to_string();

                        if !line.is_empty() {
                            // Get client context for detailed logging
                            let wallet_addr = ctx.wallet_addr.lock().clone();
                            let worker_name = ctx.worker_name.lock().clone();
                            let remote_app = ctx.remote_app.lock().clone();

                            // Detect HTTP/2/gRPC connections early and reject them
                            // HTTP/2 connection preface starts with "PRI * HTTP/2.0"
                            if line.starts_with("PRI * HTTP/2.0")
                                || line.starts_with("PRI * HTTP/2")
                                || line == "SM"
                                || line.starts_with("GET ")
                                || line.starts_with("POST ")
                                || line.starts_with("PUT ")
                                || line.starts_with("DELETE ")
                                || line.starts_with("HEAD ")
                                || line.starts_with("OPTIONS ")
                            {
                                error!("{}", LogColors::error("========================================"));
                                error!("{}", LogColors::error("===== PROTOCOL MISMATCH DETECTED ===== "));
                                error!("{}", LogColors::error("========================================"));
                                error!("{} {}", LogColors::error("[ERROR]"), LogColors::label("Client Information:"));
                                error!(
                                    "{} {} {}",
                                    LogColors::error("[ERROR]"),
                                    LogColors::label("  - IP Address:"),
                                    format!("{}:{}", ctx.remote_addr, ctx.remote_port)
                                );
                                error!(
                                    "{} {} {}",
                                    LogColors::error("[ERROR]"),
                                    LogColors::label("  - Protocol Detected:"),
                                    "HTTP/2 or HTTP (gRPC)"
                                );
                                error!(
                                    "{} {} {}",
                                    LogColors::error("[ERROR]"),
                                    LogColors::label("  - Expected Protocol:"),
                                    "Plain TCP/JSON-RPC (Stratum)"
                                );
                                error!("{} {} {}", LogColors::error("[ERROR]"), LogColors::label("  - Received Message:"), &line);
                                error!("{} {}", LogColors::error("[ERROR]"), LogColors::label("Action:"));
                                error!(
                                    "{} {}",
                                    LogColors::error("[ERROR]"),
                                    "  * Rejecting connection - Stratum port only accepts JSON-RPC over plain TCP"
                                );
                                error!(
                                    "{} {}",
                                    LogColors::error("[ERROR]"),
                                    "  * HTTP/2/gRPC connections should use the Kaspa node port (16110), not the bridge port (5555)"
                                );
                                error!("{} {}", LogColors::error("[ERROR]"), "  * Closing connection immediately");
                                error!("{}", LogColors::error("========================================"));

                                // Close connection
                                ctx.disconnect();
                                break;
                            }

                            // Log raw incoming message from ASIC at DEBUG level (verbose details)
                            debug!("{}", LogColors::asic_to_bridge("========================================"));
                            debug!("{}", LogColors::asic_to_bridge("===== RECEIVED MESSAGE FROM ASIC ===== "));
                            debug!("{}", LogColors::asic_to_bridge("========================================"));
                            debug!("{} {}", LogColors::asic_to_bridge("[ASIC->BRIDGE]"), LogColors::label("Client Information:"));
                            debug!(
                                "{} {} {}",
                                LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                LogColors::label("  - IP Address:"),
                                format!("{}:{}", ctx.remote_addr, ctx.remote_port)
                            );
                            debug!(
                                "{} {} {}",
                                LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                LogColors::label("  - Wallet Address:"),
                                format!("'{}'", wallet_addr)
                            );
                            debug!(
                                "{} {} {}",
                                LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                LogColors::label("  - Worker Name:"),
                                format!("'{}'", worker_name)
                            );
                            debug!(
                                "{} {} {}",
                                LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                LogColors::label("  - Miner Application:"),
                                format!("'{}'", remote_app)
                            );
                            debug!("{} {}", LogColors::asic_to_bridge("[ASIC->BRIDGE]"), LogColors::label("Raw Message Data:"));
                            debug!(
                                "{} {} {}",
                                LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                LogColors::label("  - Raw Message:"),
                                line
                            );
                            debug!(
                                "{} {} {}",
                                LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                LogColors::label("  - Message Length:"),
                                format!("{} bytes", line.len())
                            );
                            debug!(
                                "{} {} {}",
                                LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                LogColors::label("  - Message Length:"),
                                format!("{} characters", line.chars().count())
                            );
                            debug!(
                                "{} {} {}",
                                LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                LogColors::label("  - Raw Bytes (hex):"),
                                hex::encode(line.as_bytes())
                            );

                            match crate::jsonrpc_event::unmarshal_event(&line) {
                                Ok(event) => {
                                    let params_str = serde_json::to_string(&event.params).unwrap_or_else(|_| "[]".to_string());

                                    // Log parsed event details at DEBUG level (detailed logs moved to debug)
                                    debug!("{}", LogColors::asic_to_bridge("===== PARSING SUCCESSFUL ===== "));
                                    debug!(
                                        "{} {}",
                                        LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                        LogColors::label("Parsed Event Structure:")
                                    );
                                    debug!(
                                        "{} {} {}",
                                        LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                        LogColors::label("  - Method:"),
                                        format!("'{}'", event.method)
                                    );
                                    debug!(
                                        "{} {} {}",
                                        LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                        LogColors::label("  - Event ID:"),
                                        format!("{:?}", event.id)
                                    );
                                    debug!(
                                        "{} {} {}",
                                        LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                        LogColors::label("  - JSON-RPC Version:"),
                                        format!("'{}'", event.jsonrpc)
                                    );
                                    debug!("{} {}", LogColors::asic_to_bridge("[ASIC->BRIDGE]"), LogColors::label("Parameters:"));
                                    debug!(
                                        "{} {} {}",
                                        LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                        LogColors::label("  - Params Count:"),
                                        event.params.len()
                                    );
                                    debug!(
                                        "{} {} {}",
                                        LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                        LogColors::label("  - Params JSON:"),
                                        params_str
                                    );
                                    debug!(
                                        "{} {} {}",
                                        LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                        LogColors::label("  - Params Length:"),
                                        format!("{} characters", params_str.len())
                                    );
                                    // Log each param individually with type information
                                    for (idx, param) in event.params.iter().enumerate() {
                                        let param_str = serde_json::to_string(param).unwrap_or_else(|_| "N/A".to_string());
                                        let param_type = if param.is_string() {
                                            let s = param.as_str().unwrap_or("");
                                            format!("String (length: {}, value: '{}')", s.len(), s)
                                        } else if param.is_number() {
                                            format!("Number (value: {})", param)
                                        } else if param.is_array() {
                                            let arr = param.as_array().unwrap();
                                            format!(
                                                "Array (length: {}, items: {:?})",
                                                arr.len(),
                                                arr.iter()
                                                    .take(5)
                                                    .map(|v| serde_json::to_string(v).unwrap_or_else(|_| "?".to_string()))
                                                    .collect::<Vec<_>>()
                                            )
                                        } else if param.is_object() {
                                            "Object".to_string()
                                        } else if param.is_boolean() {
                                            format!("Boolean (value: {})", param.as_bool().unwrap_or(false))
                                        } else {
                                            "Null".to_string()
                                        };
                                        debug!(
                                            "{} {} {}",
                                            LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                            LogColors::label(&format!("  - Param[{}]:", idx)),
                                            format!("{} (type: {})", param_str, param_type)
                                        );
                                    }

                                    if let Some(handler) = handler_map.get(&event.method) {
                                        debug!("{}", LogColors::asic_to_bridge("===== PROCESSING MESSAGE ===== "));
                                        debug!(
                                            "{} {} {}",
                                            LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                            LogColors::label("  - Handler Found:"),
                                            "YES"
                                        );
                                        debug!(
                                            "{} {} {}",
                                            LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                            LogColors::label("  - Method:"),
                                            format!("'{}'", event.method)
                                        );
                                        debug!(
                                            "{} {}",
                                            LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                            "  - Starting handler execution..."
                                        );
                                        // An earlier handler or concurrent teardown may have closed
                                        // the session while this batch still contains buffered requests.
                                        if !ctx.connected() {
                                            break;
                                        }
                                        if let Err(e) = handler(ctx.clone(), event).await {
                                            let error_msg = e.to_string();
                                            if error_msg.contains("stale") || error_msg.contains("job does not exist") {
                                                // Log stale job errors as debug (expected behavior, not important)
                                                debug!("{}", LogColors::asic_to_bridge("===== HANDLER EXECUTION RESULT ===== "));
                                                debug!(
                                                    "{} {} {}",
                                                    LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                                    LogColors::validation("  - Result:"),
                                                    "STALE JOB (expected - job no longer exists)"
                                                );
                                                debug!(
                                                    "{} {} {}",
                                                    LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                                    LogColors::label("  - Error Message:"),
                                                    error_msg
                                                );
                                            } else if error_msg.contains("job id is not parsable") {
                                                // Log parsing errors as warnings
                                                warn!(
                                                    "{} {} {}",
                                                    LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                                    LogColors::error("  - Result:"),
                                                    "ERROR (job ID parsing failed)"
                                                );
                                                warn!(
                                                    "{} {} {}",
                                                    LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                                    LogColors::label("  - Error Message:"),
                                                    error_msg
                                                );
                                            } else {
                                                error!(
                                                    "{} {} {}",
                                                    LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                                    LogColors::error("  - Result:"),
                                                    "ERROR (handler execution failed)"
                                                );
                                                error!(
                                                    "{} {} {}",
                                                    LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                                    LogColors::label("  - Error Message:"),
                                                    error_msg
                                                );
                                            }
                                        } else {
                                            debug!("{}", LogColors::asic_to_bridge("===== HANDLER EXECUTION RESULT ===== "));
                                            debug!(
                                                "{} {} {}",
                                                LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                                LogColors::label("  - Result:"),
                                                "SUCCESS"
                                            );
                                            debug!(
                                                "{} {}",
                                                LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                                "  - Message processed successfully"
                                            );
                                        }
                                        debug!("{}", LogColors::asic_to_bridge("========================================"));
                                    }
                                }
                                Err(e) => {
                                    error!("{}", LogColors::asic_to_bridge("========================================"));
                                    error!("{}", LogColors::error("===== ERROR PARSING MESSAGE ===== "));
                                    error!("{}", LogColors::asic_to_bridge("========================================"));
                                    error!(
                                        "{} {}",
                                        LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                        LogColors::label("Client Information:")
                                    );
                                    error!(
                                        "{} {} {}",
                                        LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                        LogColors::label("  - IP Address:"),
                                        format!("{}:{}", ctx.remote_addr, ctx.remote_port)
                                    );
                                    error!(
                                        "{} {} {}",
                                        LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                        LogColors::label("  - Wallet Address:"),
                                        format!("'{}'", wallet_addr)
                                    );
                                    error!(
                                        "{} {} {}",
                                        LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                        LogColors::label("  - Worker Name:"),
                                        format!("'{}'", worker_name)
                                    );
                                    error!(
                                        "{} {} {}",
                                        LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                        LogColors::label("  - Miner Application:"),
                                        format!("'{}'", remote_app)
                                    );
                                    error!("{} {}", LogColors::asic_to_bridge("[ASIC->BRIDGE]"), LogColors::label("Failed Message:"));
                                    error!(
                                        "{} {} {}",
                                        LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                        LogColors::label("  - Raw Message:"),
                                        line
                                    );
                                    error!(
                                        "{} {} {}",
                                        LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                        LogColors::label("  - Message Length:"),
                                        format!("{} bytes", line.len())
                                    );
                                    error!(
                                        "{} {} {}",
                                        LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                        LogColors::label("  - Raw Bytes (hex):"),
                                        hex::encode(line.as_bytes())
                                    );
                                    error!(
                                        "{} {}",
                                        LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                        LogColors::label("Parse Error Details:")
                                    );
                                    error!(
                                        "{} {} {}",
                                        LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                        LogColors::label("  - Error Type:"),
                                        "JSON Parsing Failed"
                                    );
                                    error!(
                                        "{} {} {}",
                                        LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                        LogColors::error("  - Error Message:"),
                                        e
                                    );
                                    error!(
                                        "{} {}",
                                        LogColors::asic_to_bridge("[ASIC->BRIDGE]"),
                                        LogColors::label("  - Possible Causes:")
                                    );
                                    error!("{} {}", LogColors::asic_to_bridge("[ASIC->BRIDGE]"), "    * Malformed JSON syntax");
                                    error!("{} {}", LogColors::asic_to_bridge("[ASIC->BRIDGE]"), "    * Protocol mismatch");
                                    error!("{} {}", LogColors::asic_to_bridge("[ASIC->BRIDGE]"), "    * Incomplete message");
                                    error!("{} {}", LogColors::asic_to_bridge("[ASIC->BRIDGE]"), "    * Encoding issue");
                                    error!("{}", LogColors::asic_to_bridge("========================================"));
                                }
                            }
                        }
                    }
                }
                Ok(Err(e)) => {
                    // Check if it's a connection closed error (expected when client disconnects)
                    let error_msg = e.to_string();
                    if error_msg.contains("forcibly closed")
                        || error_msg.contains("Connection reset")
                        || error_msg.contains("Broken pipe")
                        || e.kind() == std::io::ErrorKind::ConnectionReset
                        || e.kind() == std::io::ErrorKind::BrokenPipe
                    {
                        let worker_name = ctx.worker_name.lock().clone();
                        let remote_app = ctx.remote_app.lock().clone();
                        let is_pre_handshake = worker_name.is_empty() && remote_app.is_empty();
                        if is_pre_handshake {
                            debug!(
                                "[CONNECTION] Client {}:{} disconnected (reset/broken pipe) kind={:?} worker='{}' app='{}' msg='{}'",
                                ctx.remote_addr,
                                ctx.remote_port,
                                e.kind(),
                                worker_name,
                                remote_app,
                                error_msg
                            );
                        } else {
                            info!(
                                "[CONNECTION] Client {}:{} disconnected (reset/broken pipe) kind={:?} worker='{}' app='{}' msg='{}'",
                                ctx.remote_addr,
                                ctx.remote_port,
                                e.kind(),
                                worker_name,
                                remote_app,
                                error_msg
                            );
                        }
                    } else {
                        error!("error reading from socket: {}", e);
                    }
                    break;
                }
                Err(_) => {
                    // Timeout - continue
                    tokio::time::sleep(std::time::Duration::from_millis(10)).await;
                    continue;
                }
            }
        }

        ctx.disconnect();
    }

    /// Handle an event
    pub fn handle_event(
        &self,
        _ctx: Arc<StratumContext>,
        event: JsonRpcEvent,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        if let Some(_handler) = self.config.handler_map.get(&event.method) {
            // Note: This is a sync wrapper - actual handlers should be async
            // For now, we'll handle this in spawn_client_listener
            Ok(())
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod disconnect_read_tests {
    use super::*;
    use crate::mining_state::MiningState;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;
    use tokio::io::AsyncWriteExt;

    #[tokio::test]
    async fn pending_read_cannot_restore_socket_or_dispatch_after_disconnect() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut miner = tokio::net::TcpStream::connect(listener.local_addr().unwrap()).await.unwrap();
        let (stream, _) = listener.accept().await.unwrap();
        let (tx, _rx) = mpsc::unbounded_channel();
        let ctx = StratumContext::new("127.0.0.1".into(), 1, stream, Arc::new(MiningState::new()), tx);

        let calls = Arc::new(AtomicUsize::new(0));
        let handler_calls = Arc::clone(&calls);
        let handler: EventHandler = Arc::new(move |_, _| {
            handler_calls.fetch_add(1, Ordering::Relaxed);
            Box::pin(async { Ok(()) })
        });
        let handlers = Arc::new(HashMap::from([("mining.submit".to_string(), handler)]));
        let reader_ctx = Arc::clone(&ctx);
        let task = tokio::spawn(async move { StratumListener::spawn_client_listener(reader_ctx, &handlers).await });

        tokio::time::timeout(Duration::from_secs(2), async {
            while ctx.get_read_half().is_some() {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("listener did not take the read half");

        ctx.disconnect();
        miner.write_all(b"{\"id\":1,\"method\":\"mining.submit\",\"params\":[]}\n").await.unwrap();
        tokio::time::timeout(Duration::from_secs(2), task).await.unwrap().unwrap();

        assert!(!ctx.connected());
        assert!(ctx.get_read_half().is_none(), "disconnected read half must not be restored");
        assert_eq!(calls.load(Ordering::Relaxed), 0, "disconnected requests must not reach a handler");
    }
}

#[cfg(test)]
mod connection_limit_tests {
    use super::*;
    use std::time::Duration;
    use tokio::time::{sleep, timeout};

    /// A running listener and a counter of the clients it set up.
    async fn listener(slots: &Arc<Semaphore>) -> (String, watch::Sender<bool>, Arc<parking_lot::Mutex<Vec<Arc<StratumContext>>>>) {
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let address = format!("127.0.0.1:{port}");
        let clients = Arc::new(parking_lot::Mutex::new(vec![]));
        let connected = clients.clone();
        let listener = StratumListener::new(StratumListenerConfig {
            handler_map: Arc::new(HashMap::new()),
            on_connect: Arc::new(move |ctx| connected.lock().push(ctx)),
            on_disconnect: Arc::new(|_| {}),
            port: address.clone(),
            connection_slots: slots.clone(),
        });
        let (stop, stopped) = watch::channel(false);
        tokio::spawn(async move { listener.listen_with_shutdown(stopped).await });
        (address, stop, clients)
    }

    async fn connect(address: &str) -> TcpStream {
        for _ in 0..100 {
            if let Ok(stream) = TcpStream::connect(address).await {
                return stream;
            }
            sleep(Duration::from_millis(20)).await;
        }
        panic!("the listener on {address} did not start");
    }

    async fn free(slots: &Semaphore, expected: usize) {
        timeout(Duration::from_secs(10), async {
            while slots.available_permits() != expected {
                sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .unwrap_or_else(|_| panic!("{} free slots, expected {expected}", slots.available_permits()));
    }

    /// The bridge closed the connection: end of stream, or a reset.
    async fn closed(stream: &mut TcpStream) {
        let read = timeout(Duration::from_secs(5), stream.read(&mut [0u8; 1])).await.expect("still open");
        assert!(matches!(read, Ok(0) | Err(_)), "{read:?}");
    }

    #[test]
    fn the_limit_stays_within_its_bounds() {
        for (limit, slots) in [(0, 1), (1, 1), (128, 128), (1024, 1024), (usize::MAX, 1024)] {
            assert_eq!(connection_slots(limit).available_permits(), slots);
        }
    }

    #[tokio::test]
    async fn two_ports_share_one_limit_and_every_ended_client_frees_its_slot() {
        let slots = connection_slots(2);
        let (first, _stop_first, on_first) = listener(&slots).await;
        let (second, stop_second, on_second) = listener(&slots).await;

        let miner = connect(&first).await;
        free(&slots, 1).await;
        let _other = connect(&second).await;
        free(&slots, 0).await;

        // one above the limit, on either port: closed, and nothing was set up for it
        for address in [&first, &second] {
            closed(&mut connect(address).await).await;
        }
        assert_eq!((on_first.lock().len(), on_second.lock().len()), (1, 1));

        drop(miner); // the miner leaves
        free(&slots, 1).await;
        let _next = connect(&first).await;
        free(&slots, 0).await;
        assert_eq!(on_first.lock().len(), 2);

        // the bridge stops a port: `disconnect_all` disconnects its clients
        stop_second.send(true).unwrap();
        on_second.lock().iter().for_each(|ctx| ctx.disconnect());
        free(&slots, 1).await;
    }
}

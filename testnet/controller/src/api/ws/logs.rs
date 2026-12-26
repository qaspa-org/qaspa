use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Query, State};
use axum::response::Response;
use futures::{SinkExt, StreamExt};
use serde::Deserialize;
use std::time::Duration;
use tokio::sync::broadcast;
use tracing::{debug, error, info, warn};

use crate::api::AppState;
use crate::config::ClusterSourceKind;
use crate::state::ClusterState;

/// Maximum number of log lines to fetch (prevents DoS via tail=u64::MAX)
const MAX_TAIL_LINES: u64 = 10_000;

/// Maximum size of a single log message in bytes (1MB)
const MAX_LOG_MESSAGE_SIZE: usize = 1024 * 1024;

/// Broadcast channel capacity for log streaming
const LOG_CHANNEL_CAPACITY: usize = 10_000;

/// Timeout for WebSocket send operations (disconnect slow clients to prevent resource leak)
const WS_SEND_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Deserialize)]
pub struct LogsQuery {
    /// Container ID or name to stream logs from. If not specified, streams from all containers.
    pub container: Option<String>,
    #[serde(default = "default_tail")]
    pub tail: u64,
}

fn default_tail() -> u64 {
    100
}

/// GET /ws/logs?container={id}&tail={n}
/// WebSocket endpoint for container logs
pub async fn handler(State(state): State<AppState>, Query(query): Query<LogsQuery>, ws: WebSocketUpgrade) -> Response {
    if state.config.cluster_source == ClusterSourceKind::Pilot {
        return ws.on_upgrade(pilot_logs_notice);
    }
    ws.on_upgrade(move |socket| handle_socket(socket, state, query))
}

/// Pilot processes are not containers: their logs stay on the pilot host (`pilot logs <component>`).
/// The notice is sent once and the socket stays open until the client leaves, so the page does not reconnect
/// (and repeat the notice) in a loop.
async fn pilot_logs_notice(socket: WebSocket) {
    let (mut sender, mut receiver) = socket.split();
    let message = "Pilot source: node and miner logs are not streamed here; on the pilot host run `pilot logs <component>` (node-a, node-b, node-c, miner-1, ...)";
    let notice = serde_json::json!({ "type": "info", "data": { "message": message } });
    if sender.send(Message::Text(notice.to_string().into())).await.is_err() {
        return;
    }
    while let Some(Ok(message)) = receiver.next().await {
        if matches!(message, Message::Close(_)) {
            break;
        }
    }
}

/// Resolve selectors within the tracked cluster. Docker must only receive daemon IDs.
fn log_container_ids(cluster: &ClusterState, selector: Option<&str>) -> Vec<String> {
    let members = || {
        cluster
            .nodes
            .values()
            .map(|node| (&node.id, &node.name, node.docker_id.as_ref()))
            .chain(cluster.miners.values().map(|miner| (&miner.id, &miner.name, miner.docker_id.as_ref())))
            .filter_map(|(id, name, docker_id)| Some((id, name, docker_id?)))
    };
    match selector {
        Some(selector) => members()
            .find(|(id, _, _)| id.as_str() == selector)
            .or_else(|| members().find(|(_, name, _)| name.as_str() == selector))
            .map(|(_, _, docker_id)| docker_id.clone())
            .into_iter()
            .collect(),
        None => members().map(|(_, _, docker_id)| docker_id.clone()).collect(),
    }
}

async fn handle_socket(socket: WebSocket, state: AppState, query: LogsQuery) {
    let (mut sender, mut receiver) = socket.split();

    let containers = log_container_ids(&state.cluster_state.read(), query.container.as_deref());

    if let Some(container) = query.container.as_deref() {
        if containers.is_empty() {
            error!("Rejected logs request for unknown container: {}", container);
            let _ = sender
                .send(Message::Text(
                    serde_json::json!({
                        "type": "error",
                        "data": { "message": "Container not found in cluster" }
                    })
                    .to_string()
                    .into(),
                ))
                .await;
            let _ = sender.send(Message::Close(None)).await;
            return;
        }
    }

    if containers.is_empty() {
        info!("No containers to stream logs from");
        let _ = sender
            .send(Message::Text(
                serde_json::json!({
                    "type": "info",
                    "data": { "message": "No containers available" }
                })
                .to_string()
                .into(),
            ))
            .await;
        return;
    }

    // Clamp tail to prevent DoS (requesting billions of log lines)
    let tail = query.tail.min(MAX_TAIL_LINES);
    if query.tail > MAX_TAIL_LINES {
        warn!("Clamped tail from {} to {} for containers {:?}", query.tail, MAX_TAIL_LINES, containers);
    }

    let container_display = query.container.clone().unwrap_or_else(|| "all".to_string());
    info!("WebSocket client connected to /ws/logs for {} (tail={})", container_display, tail);

    // Create broadcast channel for logs with larger capacity
    let (tx, mut rx) = broadcast::channel::<String>(LOG_CHANNEL_CAPACITY);

    // Spawn tasks to stream logs from all containers
    let mut log_tasks = Vec::new();
    for container_id in containers {
        let docker = state.docker.clone();
        let tx = tx.clone();
        let container_id_clone = container_id.clone();
        let task = tokio::spawn(async move {
            if let Err(e) = docker.stream_logs(&container_id_clone, tail, tx).await {
                error!("Log streaming error for {}: {}", container_id_clone, e);
            }
        });
        log_tasks.push(task);
    }
    drop(tx); // Drop original sender so channel closes when all tasks complete

    // Spawn task to forward logs to the client
    let send_task = tokio::spawn(async move {
        while let Ok(line) = rx.recv().await {
            // Truncate oversized log messages to prevent memory issues
            // Use floor_char_boundary to safely truncate at UTF-8 char boundaries
            let truncated_line = if line.len() > MAX_LOG_MESSAGE_SIZE {
                warn!("Truncating oversized log message ({} bytes)", line.len());
                // Find safe truncation point at char boundary
                let safe_end = line
                    .char_indices()
                    .take_while(|(i, _)| *i < MAX_LOG_MESSAGE_SIZE)
                    .last()
                    .map(|(i, c)| i + c.len_utf8())
                    .unwrap_or(0);
                format!("{}... [truncated]", &line[..safe_end])
            } else {
                line
            };

            let msg = serde_json::json!({
                "type": "log",
                "data": {
                    "message": truncated_line,
                    "timestamp": chrono::Utc::now().to_rfc3339()
                }
            });

            match serde_json::to_string(&msg) {
                Ok(json) => {
                    // Use timeout to disconnect slow/unresponsive clients
                    // This prevents resource leaks from blocked sends
                    match tokio::time::timeout(WS_SEND_TIMEOUT, sender.send(Message::Text(json.into()))).await {
                        Ok(Ok(_)) => {}
                        Ok(Err(_)) => {
                            // Send error - client disconnected
                            break;
                        }
                        Err(_) => {
                            // Timeout - client is too slow
                            warn!("WebSocket send timeout, disconnecting slow client");
                            break;
                        }
                    }
                }
                Err(e) => {
                    error!("Failed to serialize log: {}", e);
                }
            }
        }
    });

    // Wait for client to disconnect
    while let Some(msg) = receiver.next().await {
        match msg {
            Ok(Message::Close(_)) => {
                debug!("Client sent close");
                break;
            }
            Ok(Message::Ping(_)) => {
                debug!("Received ping");
            }
            Err(e) => {
                error!("WebSocket error: {}", e);
                break;
            }
            _ => {}
        }
    }

    // Abort tasks and wait for cleanup to ensure resources are released
    for task in &log_tasks {
        task.abort();
    }
    send_task.abort();
    // Await to ensure tasks are fully terminated and resources are dropped
    for task in log_tasks {
        let _ = task.await;
    }
    let _ = send_task.await;

    let container_display = query.container.unwrap_or_else(|| "all".to_string());
    info!("WebSocket client disconnected from /ws/logs for {}", container_display);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::docker::ContainerInfo;

    #[test]
    fn log_targets_use_full_docker_ids_for_tracked_members() {
        let member = |name: &str, role: &str, docker_id: Option<String>| ContainerInfo {
            id: docker_id.as_ref().map_or_else(|| name.to_string(), |id| id[..16].to_string()),
            docker_id,
            name: name.to_string(),
            container_name: format!("qaspa_{name}"),
            role: role.to_string(),
            status: "running".to_string(),
            p2p_port: 0,
            grpc_port: 0,
            stats_port: 0,
            target_node: String::new(),
        };
        let node_id = "a".repeat(64);
        let miner_id = "b".repeat(64);
        let mut cluster = ClusterState::new();
        cluster.update_from_containers(&[
            member("node-a", "peer", Some(node_id.clone())),
            member("miner-1", "miner", Some(miner_id.clone())),
            member("pilot-node", "peer", None),
        ]);

        assert_eq!(log_container_ids(&cluster, Some("node-a")), vec![node_id.clone()]);
        assert_eq!(log_container_ids(&cluster, Some(&node_id[..16])), vec![node_id.clone()]);
        assert_eq!(log_container_ids(&cluster, Some("miner-1")), vec![miner_id.clone()]);
        assert_eq!(log_container_ids(&cluster, Some(&miner_id[..16])), vec![miner_id.clone()]);
        assert!(log_container_ids(&cluster, Some("unknown")).is_empty());
        assert!(log_container_ids(&cluster, Some("pilot-node")).is_empty());
        assert_eq!(log_container_ids(&cluster, None), vec![node_id, miner_id]);
    }
}

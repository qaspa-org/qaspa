use axum::Json;
use axum::extract::{Path, Query, State};
use kaspa_grpc_client::GrpcClient;
use kaspa_rpc_core::api::rpc::RpcApi;
use serde::Deserialize;
use std::future::Future;
use std::ops::Deref;
use std::time::Duration;
use tokio::time::{Instant, timeout_at};
use tracing::debug;

use crate::api::AppState;
use crate::api::dto::{DagBlockResponse, DagBlocksResponse, DagInfoResponse};
use crate::error::{ControllerError, Result};

/// Query parameters for getting blocks
#[derive(Debug, Deserialize)]
pub struct GetBlocksQuery {
    #[serde(default = "default_limit")]
    pub limit: usize,
    pub from_daa_score: Option<u64>,
}

fn default_limit() -> usize {
    100
}

/// Maximum blocks to return in a single request
const MAX_BLOCKS: usize = 200;
/// Covers the node's virtual chain batches (up to 2480 entries on 10 BPS)
/// while bounding the lookup even if a node returns a larger batch.
const MAX_SCORE_PROBES: usize = 16;
/// Time budget for DAG block retrieval, or per RPC on the other DAG endpoints
const GRPC_TIMEOUT: Duration = Duration::from_secs(10);

/// Owns a client for the lifetime of one HTTP request.
struct DagClient(Option<GrpcClient>);

impl Deref for DagClient {
    type Target = GrpcClient;

    fn deref(&self) -> &Self::Target {
        self.0.as_ref().expect("client is present until drop")
    }
}

impl Drop for DagClient {
    fn drop(&mut self) {
        if let Some(client) = self.0.take() {
            // Shutdown must continue even if the HTTP request future is dropped.
            tokio::spawn(async move {
                let _ = client.disconnect().await;
            });
        }
    }
}

/// Get gRPC client for a node
async fn get_node_client(state: &AppState, node_id: &str, deadline: Instant) -> Result<DagClient> {
    let (container_name, grpc_port) = {
        let cluster_state = state.cluster_state.read();
        cluster_state
            .nodes
            .get(node_id)
            .map(|n| (n.container_name.clone(), n.grpc_port))
            .ok_or_else(|| ControllerError::NodeNotFound(node_id.to_string()))?
    };

    // Use localhost in local mode, Docker container name otherwise
    let host = if state.config.local_mode { "localhost" } else { container_name.as_str() };
    let grpc_url = format!("grpc://{}:{}", host, grpc_port);
    debug!("Connecting to node {} at {}", node_id, grpc_url);

    let client = timeout_at(deadline, GrpcClient::connect(grpc_url.clone()))
        .await
        .map_err(|_| ControllerError::Grpc(format!("Connection timeout to {}", grpc_url)))?
        .map_err(|e| ControllerError::Grpc(e.to_string()))?;

    Ok(DagClient(Some(client)))
}

/// GET /api/v1/nodes/:id/dag
/// Get DAG info for a node
pub async fn get_dag_info(State(state): State<AppState>, Path(node_id): Path<String>) -> Result<Json<DagInfoResponse>> {
    let client = get_node_client(&state, &node_id, Instant::now() + GRPC_TIMEOUT).await?;

    let dag_info = tokio::time::timeout(GRPC_TIMEOUT, client.get_block_dag_info())
        .await
        .map_err(|_| ControllerError::Grpc("Timeout getting DAG info".to_string()))?
        .map_err(|e| ControllerError::Grpc(e.to_string()))?;

    let tip_hashes: Vec<String> = dag_info.tip_hashes.iter().map(|h| h.to_string()).collect();
    let sink_hash = dag_info.sink.to_string();

    Ok(Json(DagInfoResponse {
        tip_hashes,
        sink_hash,
        pruning_point_hash: dag_info.pruning_point_hash.to_string(),
        virtual_daa_score: dag_info.virtual_daa_score,
        block_count: dag_info.block_count,
        difficulty: dag_info.difficulty,
    }))
}

/// GET /api/v1/nodes/:id/dag/blocks
/// Get recent blocks from DAG
/// Uses get_blocks RPC which returns ALL blocks (chain + off-chain/anticone)
/// with correct is_chain_block flag from consensus
pub async fn get_blocks(
    State(state): State<AppState>,
    Path(node_id): Path<String>,
    Query(query): Query<GetBlocksQuery>,
) -> Result<Json<DagBlocksResponse>> {
    let limit = query.limit.min(MAX_BLOCKS);
    if limit == 0 {
        if !state.cluster_state.read().nodes.contains_key(&node_id) {
            return Err(ControllerError::NodeNotFound(node_id));
        }
        return Ok(Json(DagBlocksResponse { blocks: Vec::new() }));
    }

    let deadline = Instant::now() + GRPC_TIMEOUT;
    let client = get_node_client(&state, &node_id, deadline).await?;
    let result = timeout_at(deadline, fetch_blocks(&client, limit, query.from_daa_score)).await;
    result.map_err(|_| ControllerError::Grpc("Timeout getting DAG blocks".to_string()))?.map(Json)
}

async fn fetch_blocks(client: &GrpcClient, limit: usize, from_daa_score: Option<u64>) -> Result<DagBlocksResponse> {
    let dag_info = client.get_block_dag_info().await.map_err(|e| ControllerError::Grpc(e.to_string()))?;

    // Determine starting point for block retrieval
    let low_hash = if let Some(from_daa) = from_daa_score {
        if from_daa > dag_info.virtual_daa_score {
            return Err(ControllerError::InvalidConfig("from_daa_score exceeds the node's virtual DAA score".to_string()));
        }

        let chain = client
            .get_virtual_chain_from_block(dag_info.pruning_point_hash, false, None)
            .await
            .map_err(|e| ControllerError::Grpc(e.to_string()))?;
        find_score_start(&chain.added_chain_block_hashes, from_daa, |hash| async move {
            let block = client.get_block(hash, false).await.map_err(|e| ControllerError::Grpc(e.to_string()))?;
            Ok(block.header.daa_score)
        })
        .await?
        .unwrap_or(dag_info.pruning_point_hash)
    } else {
        // No explicit start: begin close to the tip. Starting at the pruning point would make the window the OLDEST
        // blocks of the first batch (stuck near genesis on a long chain), so walk back from the sink along the
        // selected parents for about the requested number of blocks and read from there.
        let mut cursor = dag_info.sink;
        for _ in 0..limit {
            if cursor == dag_info.pruning_point_hash {
                break;
            }
            let parent = match client.get_block(cursor, false).await {
                Ok(block) => block.verbose_data.map(|v| v.selected_parent_hash),
                _ => None,
            };
            match parent {
                Some(parent) => cursor = parent,
                None => break,
            }
        }
        cursor
    };

    // Use get_blocks RPC - returns ALL blocks (chain + anticone/off-chain)
    // with verbose_data containing correct is_chain_block from consensus
    let response = client.get_blocks(Some(low_hash), true, false).await.map_err(|e| ControllerError::Grpc(e.to_string()))?;

    // Process blocks - take most recent ones (reverse order and limit)
    let mut blocks = Vec::with_capacity(limit);

    for rpc_block in response.blocks.iter().rev().take(limit) {
        let header = &rpc_block.header;
        let hash = header.hash;

        // Get verbose data which contains is_chain_block from consensus
        let verbose_data = rpc_block.verbose_data.as_ref();

        // Determine block type
        let block_type = if dag_info.tip_hashes.contains(&hash) {
            "tip"
        } else if hash == dag_info.sink {
            "sink"
        } else {
            "regular"
        };

        // is_chain_block comes from consensus via verbose_data
        let is_chain_block = verbose_data.map(|v| v.is_chain_block).unwrap_or(false);

        // selected_parent_hash from verbose_data (correct GHOSTDAG selected parent)
        let selected_parent_hash = verbose_data.map(|v| v.selected_parent_hash.to_string());

        // children_hashes from verbose_data
        let children_hashes: Vec<String> =
            verbose_data.map(|v| v.children_hashes.iter().map(|h| h.to_string()).collect()).unwrap_or_default();

        // merge sets from verbose_data
        let merge_set_blues: Vec<String> =
            verbose_data.map(|v| v.merge_set_blues_hashes.iter().map(|h| h.to_string()).collect()).unwrap_or_default();
        let merge_set_reds: Vec<String> =
            verbose_data.map(|v| v.merge_set_reds_hashes.iter().map(|h| h.to_string()).collect()).unwrap_or_default();

        // blue_score from verbose_data (more accurate than header)
        let blue_score = verbose_data.map(|v| v.blue_score).unwrap_or(header.blue_score);

        blocks.push(DagBlockResponse {
            hash: hash.to_string(),
            daa_score: header.daa_score,
            blue_score,
            blue_work: header.blue_work.to_string(),
            parent_hashes: header
                .parents_by_level
                .first()
                .map(|parents| parents.iter().map(|h| h.to_string()).collect())
                .unwrap_or_default(),
            children_hashes,
            selected_parent_hash,
            merge_set_blues,
            merge_set_reds,
            is_chain_block,
            timestamp: header.timestamp,
            block_type: block_type.to_string(),
        });
    }

    Ok(DagBlocksResponse { blocks })
}

/// Find the first selected-chain block at or above the target. Added chain hashes
/// are ordered from the pruning point toward the sink, with monotonic DAA scores.
async fn find_score_start<T: Copy, F: Future<Output = Result<u64>>>(
    chain: &[T],
    target: u64,
    mut score: impl FnMut(T) -> F,
) -> Result<Option<T>> {
    let (mut low, mut high) = (0, chain.len());
    for _ in 0..MAX_SCORE_PROBES {
        if low == high {
            break;
        }
        let mid = low + (high - low) / 2;
        if score(chain[mid]).await? < target {
            low = mid + 1;
        } else {
            high = mid;
        }
    }
    if low != high {
        return Err(ControllerError::Grpc("DAA score lookup exceeded the probe budget".to_string()));
    }
    Ok(chain.get(low).copied())
}

/// GET /api/v1/nodes/:id/dag/blocks/:hash
/// Get a specific block by hash
/// Uses verbose_data for is_chain_block from consensus
pub async fn get_block(
    State(state): State<AppState>,
    Path((node_id, hash)): Path<(String, String)>,
) -> Result<Json<DagBlockResponse>> {
    // Parse hash before opening a connection
    let block_hash: kaspa_hashes::Hash =
        hash.parse().map_err(|_| ControllerError::InvalidConfig(format!("Invalid block hash: {}", hash)))?;

    let client = get_node_client(&state, &node_id, Instant::now() + GRPC_TIMEOUT).await?;

    // Get DAG info for context
    let dag_info = tokio::time::timeout(GRPC_TIMEOUT, client.get_block_dag_info())
        .await
        .map_err(|_| ControllerError::Grpc("Timeout getting DAG info".to_string()))?
        .map_err(|e| ControllerError::Grpc(e.to_string()))?;

    // Get block with verbose data (include_transactions=true to get verbose_data)
    let block = tokio::time::timeout(GRPC_TIMEOUT, client.get_block(block_hash, true))
        .await
        .map_err(|_| ControllerError::Grpc("Timeout getting block".to_string()))?
        .map_err(|e| ControllerError::Grpc(e.to_string()))?;

    let header = &block.header;
    let verbose_data = block.verbose_data.as_ref();

    // Determine block type
    let block_type = if dag_info.tip_hashes.contains(&block_hash) {
        "tip"
    } else if block_hash == dag_info.sink {
        "sink"
    } else {
        "regular"
    };

    // is_chain_block comes from consensus via verbose_data
    let is_chain_block = verbose_data.map(|v| v.is_chain_block).unwrap_or(false);

    // selected_parent_hash from verbose_data (correct GHOSTDAG selected parent)
    let selected_parent_hash = verbose_data.map(|v| v.selected_parent_hash.to_string());

    // children_hashes from verbose_data
    let children_hashes: Vec<String> =
        verbose_data.map(|v| v.children_hashes.iter().map(|h| h.to_string()).collect()).unwrap_or_default();

    // merge sets from verbose_data
    let merge_set_blues: Vec<String> =
        verbose_data.map(|v| v.merge_set_blues_hashes.iter().map(|h| h.to_string()).collect()).unwrap_or_default();
    let merge_set_reds: Vec<String> =
        verbose_data.map(|v| v.merge_set_reds_hashes.iter().map(|h| h.to_string()).collect()).unwrap_or_default();

    // blue_score from verbose_data
    let blue_score = verbose_data.map(|v| v.blue_score).unwrap_or(header.blue_score);

    Ok(Json(DagBlockResponse {
        hash: block_hash.to_string(),
        daa_score: header.daa_score,
        blue_score,
        blue_work: header.blue_work.to_string(),
        parent_hashes: header
            .parents_by_level
            .first()
            .map(|parents| parents.iter().map(|h| h.to_string()).collect())
            .unwrap_or_default(),
        children_hashes,
        selected_parent_hash,
        merge_set_blues,
        merge_set_reds,
        is_chain_block,
        timestamp: header.timestamp,
        block_type: block_type.to_string(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::future::ready;

    #[tokio::test]
    async fn score_lookup_finds_first_match_in_a_full_chain_batch() {
        let chain: Vec<_> = (0..2480).collect();
        // Include repeated scores and gaps, with the match near the end of the batch.
        let mut probes = 0;
        let start = find_score_start(&chain, 2399, |index| {
            probes += 1;
            ready(Ok(index / 2 * 2))
        })
        .await
        .unwrap();
        assert_eq!(start, Some(2400));
        assert!(probes <= 12);
    }

    #[tokio::test]
    async fn score_lookup_without_a_match_returns_none() {
        let start = find_score_start(&[4, 9], 10, |score| ready(Ok(score))).await.unwrap();
        assert_eq!(start, None);
    }

    #[tokio::test]
    async fn score_lookup_stops_at_the_probe_budget() {
        let chain = vec![1; 1 << MAX_SCORE_PROBES];
        let mut probes = 0;
        let result = find_score_start(&chain, 1, |score| {
            probes += 1;
            ready(Ok(score))
        })
        .await;
        assert!(result.is_err());
        assert_eq!(probes, MAX_SCORE_PROBES);
    }
}

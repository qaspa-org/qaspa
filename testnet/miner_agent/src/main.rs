use anyhow::Context;
use axum::{Json, Router, routing::get};
use serde::Serialize;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use tokio::net::TcpListener;
use tracing::info;
use tracing_subscriber::EnvFilter;

mod bridge;
mod config;
mod miner;
mod payout;
mod stratum;

use bridge::BridgeMiner;
use config::{Config, MiningMode};
use miner::{Miner, MiningStats};
use stratum::StratumMiner;

#[derive(Serialize)]
struct StatsResponse {
    blocks_found: u64,
    hashrate: f64,
    hashes_computed: u64,
}

/// Validate gRPC URL to prevent SSRF attacks.
/// Only allows:
/// - localhost / 127.0.0.1
/// - Valid Docker container names (alphanumeric, hyphen, underscore, max 63 chars)
fn validate_grpc_url(url: &str) -> anyhow::Result<()> {
    // Must start with grpc:// or grpcs://
    let host_part = url
        .strip_prefix("grpc://")
        .or_else(|| url.strip_prefix("grpcs://"))
        .ok_or_else(|| anyhow::anyhow!("Invalid gRPC URL: must start with grpc:// or grpcs://"))?;

    // Extract host (before port)
    let host = host_part.split(':').next().unwrap_or(host_part);

    // Check for allowed hosts
    let is_localhost = host == "localhost" || host == "127.0.0.1" || host == "::1";
    let is_valid_container_name = is_valid_docker_hostname(host);

    if !is_localhost && !is_valid_container_name {
        anyhow::bail!("Invalid gRPC URL host '{}': only localhost or valid Docker container names allowed", host);
    }

    Ok(())
}

/// Check if hostname is a valid Docker container name.
/// Docker container names: alphanumeric, hyphen, underscore, 1-63 chars.
fn is_valid_docker_hostname(name: &str) -> bool {
    if name.is_empty() || name.len() > 63 {
        return false;
    }
    // Must start with alphanumeric
    if !name.chars().next().map(|c| c.is_ascii_alphanumeric()).unwrap_or(false) {
        return false;
    }
    // All chars must be alphanumeric, hyphen, or underscore
    name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Mask gRPC URL for safe logging (shows host, hides credentials if any).
fn mask_grpc_url(url: &str) -> String {
    // Simple masking: just show scheme and host
    if let Some(host_part) = url.strip_prefix("grpc://").or_else(|| url.strip_prefix("grpcs://")) {
        let host = host_part.split(':').next().unwrap_or(host_part);
        let scheme = if url.starts_with("grpcs://") { "grpcs" } else { "grpc" };
        format!("{}://{}:***", scheme, host)
    } else {
        "grpc://***".to_string()
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Initialize tracing
    tracing_subscriber::fmt().with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"))).init();

    info!("Starting Miner Agent");

    // Load configuration
    let config = Config::load();
    config.validate()?;

    if config.check_payout {
        let (address, profile) = payout::check_payout(config.payout_address.trim())?;
        println!("{}", payout::report(&address, profile));
        return Ok(());
    }

    // Validate payout address is not empty
    if config.payout_address.trim().is_empty() {
        anyhow::bail!("PAYOUT_ADDRESS cannot be empty. Please provide a valid address.");
    }

    // Mask payout address for security (show only first 8 and last 4 chars)
    let addr = &config.payout_address;
    let addr_chars: Vec<char> = addr.chars().collect();
    let masked_addr = if addr_chars.len() > 16 {
        let prefix: String = addr_chars.iter().take(8).collect();
        let suffix: String = addr_chars.iter().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect();
        format!("{}...{}", prefix, suffix)
    } else {
        "***".to_string()
    };
    info!("Payout address: {}", masked_addr);
    info!("Threads: {}", config.threads);
    info!("Mining mode: {:?}", config.mining_mode);

    // A mandatory stats endpoint must bind successfully before mining starts.
    let stats_listener = bind_stats_listener(config.stats_host, config.stats_port).await?;

    match config.mining_mode {
        MiningMode::Solo => {
            // Solo mining via gRPC
            validate_grpc_url(&config.node_url)?;
            let masked_url = mask_grpc_url(&config.node_url);
            info!("Node URL: {}", masked_url);
            if let Some(bps) = config.target_bps {
                info!("Target BPS: {}", bps);
            }

            let miner = Miner::new(config).await?;
            let stats = miner.stats_arc();

            let miner_ref = &miner;
            tokio::select! {
                result = miner.run() => {
                    result?;
                }
                result = serve_stats(stats_listener, stats.clone()) => {
                    result.context("Stats API stopped")?;
                }
                _ = tokio::signal::ctrl_c() => {
                    info!("Received Ctrl+C, stopping miner...");
                    miner_ref.stop();
                }
            }

            info!(
                "Mining stopped. Blocks found: {}, Hashrate: {:.2} H/s",
                stats.blocks_found.load(std::sync::atomic::Ordering::Relaxed),
                stats.hashrate()
            );
        }
        MiningMode::Pool => {
            // Pool mining via Stratum
            info!("Stratum URL: {}", config.stratum_url);
            info!("Worker: {}", config.stratum_worker);

            let stratum_miner = StratumMiner::new(config);
            let stats = stratum_miner.stats_arc();

            let miner_ref = &stratum_miner;
            tokio::select! {
                result = stratum_miner.run() => {
                    result?;
                }
                result = serve_stats(stats_listener, stats.clone()) => {
                    result.context("Stats API stopped")?;
                }
                _ = tokio::signal::ctrl_c() => {
                    info!("Received Ctrl+C, stopping miner...");
                    miner_ref.stop();
                }
            }

            info!(
                "Mining stopped. Shares found: {}, Hashrate: {:.2} H/s",
                stats.blocks_found.load(std::sync::atomic::Ordering::Relaxed),
                stats.hashrate()
            );
        }
        MiningMode::Bridge => {
            info!("Stratum Bridge URL: {}", config.stratum_url);
            info!("Worker: {}", config.stratum_worker);
            if let Some(oracle) = &config.bridge_node_oracle {
                validate_grpc_url(oracle)?;
                info!("Test fixture node oracle: {}", mask_grpc_url(oracle));
            }

            let bridge_miner = BridgeMiner::new(config);
            let stats = bridge_miner.stats_arc();

            let miner_ref = &bridge_miner;
            tokio::select! {
                result = bridge_miner.run() => {
                    result?;
                }
                result = serve_stats(stats_listener, stats.clone()) => {
                    result.context("Stats API stopped")?;
                }
                _ = tokio::signal::ctrl_c() => {
                    info!("Received Ctrl+C, stopping miner...");
                    miner_ref.stop();
                }
            }

            info!(
                "Mining stopped. Submissions the Bridge accepted: {}, Hashrate: {:.2} H/s",
                stats.blocks_found.load(std::sync::atomic::Ordering::Relaxed),
                stats.hashrate()
            );
        }
    }

    Ok(())
}

async fn bind_stats_listener(host: IpAddr, port: u16) -> anyhow::Result<Option<TcpListener>> {
    if port == 0 {
        return Ok(None);
    }
    let addr = SocketAddr::new(host, port);
    let listener = TcpListener::bind(addr).await.with_context(|| format!("Cannot bind stats API on {addr}"))?;
    info!("Stats API listening on http://{}", addr);
    Ok(Some(listener))
}

/// Serve alongside mining so a server failure is reported by the main task.
async fn serve_stats(listener: Option<TcpListener>, stats: Arc<MiningStats>) -> std::io::Result<()> {
    let Some(listener) = listener else {
        return std::future::pending().await;
    };
    let app = Router::new().route(
        "/stats",
        get(move || {
            let stats = stats.clone();
            async move {
                Json(StatsResponse {
                    blocks_found: stats.blocks_found.load(std::sync::atomic::Ordering::Relaxed),
                    hashrate: stats.hashrate(),
                    hashes_computed: stats.hashes_computed.load(std::sync::atomic::Ordering::Relaxed),
                })
            }
        }),
    );
    axum::serve(listener, app).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::Ordering;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    #[tokio::test]
    async fn occupied_stats_port_fails_before_start_and_zero_disables_stats() {
        let occupied = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = occupied.local_addr().unwrap();
        let error = bind_stats_listener(addr.ip(), addr.port()).await.unwrap_err();
        assert!(error.to_string().contains("Cannot bind stats API"));
        assert!(bind_stats_listener(addr.ip(), 0).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn loopback_stats_endpoint_reports_process_counters() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let stats = Arc::new(MiningStats::new());
        stats.blocks_found.store(3, Ordering::Relaxed);
        stats.hashes_computed.store(17, Ordering::Relaxed);
        let server = tokio::spawn(serve_stats(Some(listener), stats));
        let response = tokio::time::timeout(std::time::Duration::from_secs(5), async {
            let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
            stream.write_all(b"GET /stats HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n").await.unwrap();
            let mut response = String::new();
            stream.read_to_string(&mut response).await.unwrap();
            response
        })
        .await;
        server.abort();
        let response = response.expect("stats HTTP request timed out");
        assert!(response.starts_with("HTTP/1.1 200"), "{response}");
        let body: serde_json::Value = serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(body["blocks_found"], 3);
        assert_eq!(body["hashes_computed"], 17);
        assert!(body["hashrate"].as_f64().unwrap().is_finite());
    }
}

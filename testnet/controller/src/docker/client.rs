use bollard::Docker;
use bollard::container::{
    Config, CreateContainerOptions, ListContainersOptions, LogOutput, LogsOptions, RemoveContainerOptions, StartContainerOptions,
    StopContainerOptions,
};
use bollard::models::ContainerSummary;
use bollard::network::CreateNetworkOptions;
use futures::StreamExt;
use regex::Regex;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock};
use tokio::sync::broadcast;
use tracing::{debug, error, info};

/// Regex to strip ANSI escape codes from log output
static ANSI_REGEX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\x1b\[[0-9;]*m").expect("Invalid ANSI regex"));

/// Strip ANSI escape codes from a string
fn strip_ansi_codes(s: &str) -> String {
    ANSI_REGEX.replace_all(s, "").to_string()
}

use crate::config::Config as AppConfig;
use crate::error::{ControllerError, Result};

use super::labels;

/// Safely truncate a string to at most `max_chars` characters.
/// Uses char boundaries to avoid UTF-8 panics.
/// Container ID display length - 16 chars for better uniqueness while remaining readable.
/// Docker short IDs are typically 12, but with many containers this can cause collisions.
const CONTAINER_ID_LENGTH: usize = 16;
const FULL_CONTAINER_ID_LENGTH: usize = 64;

fn safe_truncate(s: &str, max_chars: usize) -> String {
    s.chars().take(max_chars).collect()
}

/// Docker manager for testnet containers
pub struct DockerManager {
    docker: Docker,
    config: Arc<AppConfig>,
}

impl DockerManager {
    pub async fn new(config: Arc<AppConfig>) -> Result<Self> {
        let docker = Docker::connect_with_socket_defaults()?;

        // Verify connection
        let info = docker.info().await?;
        info!("Connected to Docker: {:?}", info.name);

        Ok(Self { docker, config })
    }

    /// A client that reaches no Docker daemon, for the pilot source: it lists no containers, its mutating handlers
    /// are refused by the watch-only guard and /ws/logs answers before using it. bollard connects lazily; any call
    /// that still got here would fail (port 0) instead of touching a local Docker.
    pub fn detached(config: Arc<AppConfig>) -> Result<Self> {
        Ok(Self { docker: Docker::connect_with_http("http://127.0.0.1:0", 1, bollard::API_DEFAULT_VERSION)?, config })
    }

    /// Ensure the testnet network exists
    pub async fn ensure_network(&self) -> Result<()> {
        let networks = self.docker.list_networks::<String>(None).await?;

        let exists = networks.iter().any(|n| n.name.as_ref() == Some(&self.config.network_name));

        if !exists {
            info!("Creating network: {}", self.config.network_name);
            self.docker
                .create_network(CreateNetworkOptions {
                    name: self.config.network_name.clone(),
                    driver: "bridge".to_string(),
                    ..Default::default()
                })
                .await?;
        }

        Ok(())
    }

    /// List all containers in the cluster
    pub async fn list_containers(&self) -> Result<Vec<ContainerInfo>> {
        Ok(self.list_cluster_summaries().await?.iter().filter_map(ContainerInfo::from_bollard).collect())
    }

    async fn list_cluster_summaries(&self) -> Result<Vec<ContainerSummary>> {
        self.list_summaries(vec![labels::cluster_filter(&self.config.cluster_label)]).await
    }

    async fn list_summaries(&self, label_filters: Vec<String>) -> Result<Vec<ContainerSummary>> {
        let options = ListContainersOptions::<String> {
            all: true,
            filters: HashMap::from([("label".to_string(), label_filters)]),
            ..Default::default()
        };
        Ok(self.docker.list_containers(Some(options)).await?)
    }

    pub(crate) async fn resolve_lifecycle_target(&self, selector: &str, kind: LifecycleKind) -> Result<LifecycleTarget> {
        let containers = self.list_cluster_summaries().await?;
        resolve_lifecycle_target(&containers, &self.config.cluster_label, selector, kind)
    }

    pub(crate) async fn first_txgen(&self) -> Result<Option<LifecycleTarget>> {
        let containers = self.list_summaries(labels::role_filter(&self.config.cluster_label, labels::ROLE_TXGEN)).await?;
        Ok(containers.iter().find_map(|c| LifecycleTarget::from_summary(c, &self.config.cluster_label, LifecycleKind::Txgen)))
    }

    /// Create a new kaspad node container
    pub async fn create_node(
        &self,
        name: &str,
        p2p_port: u16,
        grpc_port: u16,
        connect_to: Option<&str>,
        utxoindex: bool,
    ) -> Result<ContainerInfo> {
        let mut cmd = vec![
            "--devnet".to_string(),
            format!("--listen=0.0.0.0:{}", p2p_port),
            format!("--rpclisten=0.0.0.0:{}", grpc_port),
            "--nodnsseed".to_string(),
            "--appdir=/app/data".to_string(),
            "--loglevel=info".to_string(),
        ];

        if let Some(peer) = connect_to {
            cmd.push(format!("--connect={}", peer));
        }

        if utxoindex {
            cmd.push("--utxoindex".to_string());
        }

        let role = if connect_to.is_some() { labels::ROLE_PEER } else { labels::ROLE_SEED };

        let mut labels = HashMap::new();
        labels.insert(labels::LABEL_CLUSTER.to_string(), self.config.cluster_label.clone());
        labels.insert(labels::LABEL_ROLE.to_string(), role.to_string());
        labels.insert(labels::LABEL_NAME.to_string(), name.to_string());
        labels.insert(labels::LABEL_P2P_PORT.to_string(), p2p_port.to_string());
        labels.insert(labels::LABEL_GRPC_PORT.to_string(), grpc_port.to_string());

        let container_name = format!("qaspa_{}", name.replace('-', "_"));

        let config = Config {
            image: Some(self.config.kaspad_image.clone()),
            cmd: Some(cmd),
            labels: Some(labels),
            host_config: Some(bollard::service::HostConfig {
                network_mode: Some(self.config.network_name.clone()),
                port_bindings: Some(HashMap::from([
                    (
                        format!("{}/tcp", p2p_port),
                        Some(vec![bollard::service::PortBinding {
                            host_ip: Some("127.0.0.1".to_string()),
                            host_port: Some(p2p_port.to_string()),
                        }]),
                    ),
                    (
                        format!("{}/tcp", grpc_port),
                        Some(vec![bollard::service::PortBinding {
                            host_ip: Some("127.0.0.1".to_string()),
                            host_port: Some(grpc_port.to_string()),
                        }]),
                    ),
                ])),
                restart_policy: Some(bollard::service::RestartPolicy {
                    name: Some(bollard::service::RestartPolicyNameEnum::UNLESS_STOPPED),
                    ..Default::default()
                }),
                // Security hardening - drop all capabilities and prevent privilege escalation
                cap_drop: Some(vec!["ALL".to_string()]),
                security_opt: Some(vec!["no-new-privileges:true".to_string()]),
                // Resource limits for security
                memory: Some(2 * 1024 * 1024 * 1024),      // 2GB max memory
                memory_swap: Some(2 * 1024 * 1024 * 1024), // No swap
                nano_cpus: Some(2_000_000_000),            // 2 CPU cores max
                pids_limit: Some(256),                     // Max 256 processes
                ..Default::default()
            }),
            ..Default::default()
        };

        let options = CreateContainerOptions { name: container_name.clone(), platform: None };

        let response = self.docker.create_container(Some(options), config).await?;
        info!("Created container: {} ({})", container_name, response.id);

        self.docker.start_container(&response.id, None::<StartContainerOptions<String>>).await?;

        Ok(ContainerInfo {
            id: safe_truncate(&response.id, CONTAINER_ID_LENGTH),
            docker_id: Some(response.id),
            name: name.to_string(),
            container_name: container_name.clone(),
            role: role.to_string(),
            status: "running".to_string(),
            p2p_port,
            grpc_port,
            stats_port: 0,
            target_node: String::new(),
        })
    }

    /// Create a new miner container
    pub async fn create_miner(
        &self,
        name: &str,
        target_node_grpc: &str,
        payout_address: &str,
        threads: u8,
        target_bps: Option<f64>,
    ) -> Result<ContainerInfo> {
        let mut cmd = vec![
            "/app/miner-agent".to_string(),
            format!("--node-url={}", target_node_grpc),
            format!("--payout-address={}", payout_address),
            format!("--threads={}", threads),
        ];

        if let Some(bps) = target_bps {
            cmd.push(format!("--target-bps={}", bps));
        }

        // Default stats port for miner agent
        const MINER_STATS_PORT: u16 = 9090;

        let mut labels = HashMap::new();
        labels.insert(labels::LABEL_CLUSTER.to_string(), self.config.cluster_label.clone());
        labels.insert(labels::LABEL_ROLE.to_string(), labels::ROLE_MINER.to_string());
        labels.insert(labels::LABEL_NAME.to_string(), name.to_string());
        labels.insert(labels::LABEL_TARGET_NODE.to_string(), target_node_grpc.to_string());
        labels.insert(labels::LABEL_STATS_PORT.to_string(), MINER_STATS_PORT.to_string());

        let container_name = format!("qaspa_miner_{}", name.replace('-', "_"));

        // Port bindings for stats port (exposed to random host port for local dev)
        let mut port_bindings = HashMap::new();
        port_bindings.insert(
            format!("{}/tcp", MINER_STATS_PORT),
            Some(vec![bollard::service::PortBinding {
                host_ip: Some("127.0.0.1".to_string()),
                host_port: None, // Let Docker assign a random port
            }]),
        );

        let config = Config {
            image: Some(self.config.miner_image.clone()),
            cmd: Some(cmd),
            labels: Some(labels),
            exposed_ports: Some([(format!("{}/tcp", MINER_STATS_PORT), HashMap::new())].into_iter().collect()),
            host_config: Some(bollard::service::HostConfig {
                network_mode: Some(self.config.network_name.clone()),
                port_bindings: Some(port_bindings),
                restart_policy: Some(bollard::service::RestartPolicy {
                    name: Some(bollard::service::RestartPolicyNameEnum::UNLESS_STOPPED),
                    ..Default::default()
                }),
                // Security hardening - drop all capabilities and prevent privilege escalation
                cap_drop: Some(vec!["ALL".to_string()]),
                security_opt: Some(vec!["no-new-privileges:true".to_string()]),
                // Resource limits for security
                memory: Some(1024 * 1024 * 1024),      // 1GB max memory for miner
                memory_swap: Some(1024 * 1024 * 1024), // No swap
                nano_cpus: Some(4_000_000_000),        // 4 CPU cores for mining
                pids_limit: Some(64),                  // Max 64 processes
                ..Default::default()
            }),
            ..Default::default()
        };

        let options = CreateContainerOptions { name: container_name.clone(), platform: None };

        let response = self.docker.create_container(Some(options), config).await?;
        info!("Created miner container: {} ({})", container_name, response.id);

        self.docker.start_container(&response.id, None::<StartContainerOptions<String>>).await?;

        Ok(ContainerInfo {
            id: safe_truncate(&response.id, CONTAINER_ID_LENGTH),
            docker_id: Some(response.id),
            name: name.to_string(),
            container_name: container_name.clone(),
            role: labels::ROLE_MINER.to_string(),
            status: "running".to_string(),
            p2p_port: 0,
            grpc_port: 0,
            stats_port: MINER_STATS_PORT,
            target_node: target_node_grpc.to_string(),
        })
    }

    /// Start a container
    pub(crate) async fn start_container(&self, target: &LifecycleTarget) -> Result<()> {
        self.docker.start_container(&target.full_id, None::<StartContainerOptions<String>>).await?;
        Ok(())
    }

    /// Stop a container
    pub(crate) async fn stop_container(&self, target: &LifecycleTarget) -> Result<()> {
        self.docker.stop_container(&target.full_id, Some(StopContainerOptions { t: 10 })).await?;
        Ok(())
    }

    /// Remove a container with graceful shutdown
    pub(crate) async fn remove_container(&self, target: &LifecycleTarget) -> Result<()> {
        // First try to stop gracefully (10 second timeout)
        if let Err(e) = self.stop_container(target).await {
            // Container might already be stopped, log but continue
            tracing::debug!("Container {} stop failed during removal (may already be stopped): {}", target.full_id, e);
        }

        // Then remove without force
        self.docker
            .remove_container(
                &target.full_id,
                Some(RemoveContainerOptions {
                    force: false, // Graceful removal after stop
                    v: true,
                    ..Default::default()
                }),
            )
            .await?;
        Ok(())
    }

    /// Stream logs using the full Docker ID of a tracked container.
    pub async fn stream_logs(&self, container_id: &str, tail: u64, tx: broadcast::Sender<String>) -> Result<()> {
        if container_id.len() != 64 || !container_id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(ControllerError::Internal("Log streaming requires a full Docker container ID".to_string()));
        }
        let options = LogsOptions::<String> { follow: true, stdout: true, stderr: true, tail: tail.to_string(), ..Default::default() };

        let mut stream = self.docker.logs(container_id, Some(options));

        while let Some(result) = stream.next().await {
            match result {
                Ok(output) => {
                    let line = match output {
                        LogOutput::StdOut { message } => strip_ansi_codes(&String::from_utf8_lossy(&message)),
                        LogOutput::StdErr { message } => strip_ansi_codes(&String::from_utf8_lossy(&message)),
                        _ => continue,
                    };

                    if tx.send(line).is_err() {
                        // All receivers dropped - log and exit gracefully
                        debug!("Log stream ended: no active receivers");
                        break;
                    }
                }
                Err(e) => {
                    error!("Log stream error: {}", e);
                    break;
                }
            }
        }

        Ok(())
    }

    /// After an uncertain removal, only update state if this exact container is gone.
    pub(crate) async fn target_is_gone(&self, target: &LifecycleTarget) -> bool {
        match self.docker.inspect_container(&target.full_id, None).await {
            Ok(container) => container.id.is_some_and(|id| id != target.full_id),
            Err(bollard::errors::Error::DockerResponseServerError { status_code: 404, .. }) => true,
            Err(_) => false,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum LifecycleKind {
    Node,
    Miner,
    Txgen,
}

// Only construct this from Docker metadata after checking the cluster and role.
pub(crate) struct LifecycleTarget {
    full_id: String,
    pub(crate) info: ContainerInfo,
}

impl LifecycleTarget {
    fn from_summary(container: &ContainerSummary, cluster: &str, kind: LifecycleKind) -> Option<Self> {
        let labels_map = container.labels.as_ref()?;
        if labels_map.get(labels::LABEL_CLUSTER)?.as_str() != cluster {
            return None;
        }
        let role = labels_map.get(labels::LABEL_ROLE)?.as_str();
        let allowed = match kind {
            LifecycleKind::Node => matches!(role, labels::ROLE_SEED | labels::ROLE_PEER),
            LifecycleKind::Miner => role == labels::ROLE_MINER,
            LifecycleKind::Txgen => role == labels::ROLE_TXGEN,
        };
        let id = container.id.as_ref()?;
        if !allowed || id.len() != FULL_CONTAINER_ID_LENGTH || !id.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
            return None;
        }
        Some(Self { full_id: id.clone(), info: ContainerInfo::from_bollard(container)? })
    }
}

fn resolve_lifecycle_target(
    containers: &[ContainerSummary],
    cluster: &str,
    selector: &str,
    kind: LifecycleKind,
) -> Result<LifecycleTarget> {
    let not_found = || ControllerError::ContainerNotFound(selector.to_string());
    if selector.is_empty() {
        return Err(not_found());
    }
    // Interpret aliases here; only the selected full ID goes back to Docker.
    let mut matches = containers.iter().filter_map(|container| {
        let target = LifecycleTarget::from_summary(container, cluster, kind)?;
        let docker_name_matches =
            container.names.iter().flatten().any(|name| name == selector || name.strip_prefix('/') == Some(selector));
        (target.full_id.starts_with(selector) || target.info.name == selector || docker_name_matches).then_some(target)
    });
    let target = matches.next().ok_or_else(not_found)?;
    if matches.next().is_some() {
        return Err(not_found());
    }
    Ok(target)
}

/// Container information
#[derive(Debug, Clone)]
pub struct ContainerInfo {
    pub id: String,
    /// Full daemon ID; absent for pilot endpoints.
    pub(crate) docker_id: Option<String>,
    pub name: String,
    /// Docker container name (for DNS resolution within Docker network)
    pub container_name: String,
    pub role: String,
    pub status: String,
    pub p2p_port: u16,
    pub grpc_port: u16,
    pub stats_port: u16,
    pub target_node: String,
}

impl ContainerInfo {
    fn from_bollard(container: &ContainerSummary) -> Option<Self> {
        let labels = container.labels.as_ref()?;

        let id = container.id.as_ref()?;
        let name = labels.get(labels::LABEL_NAME)?.clone();
        let role = labels.get(labels::LABEL_ROLE)?.clone();

        // Get Docker container name (strip leading '/' from names like "/qaspa_seed")
        let container_name = container
            .names
            .as_ref()
            .and_then(|names| names.first())
            .map(|n| n.trim_start_matches('/').to_string())
            .unwrap_or_else(|| format!("qaspa_{}", name.replace('-', "_")));

        let status = container.state.as_ref().map(|s| s.to_string()).unwrap_or_else(|| "unknown".to_string());

        // Parse and validate port numbers (must be in valid range 1-65535)
        let p2p_port = labels
            .get(labels::LABEL_P2P_PORT)
            .and_then(|s| s.parse::<u16>().ok())
            .filter(|&p| p > 0) // 0 is invalid, use for non-node containers
            .unwrap_or(0);

        let grpc_port = labels
            .get(labels::LABEL_GRPC_PORT)
            .and_then(|s| s.parse::<u16>().ok())
            .filter(|&p| p > 0) // 0 is invalid, use for non-node containers
            .unwrap_or(0);

        // For stats port, try to get the host port from Docker port mappings first
        // This is needed for local dev mode where we expose the stats port to a random host port
        let container_stats_port = labels.get(labels::LABEL_STATS_PORT).and_then(|s| s.parse::<u16>().ok()).unwrap_or(0);
        let stats_port = if container_stats_port > 0 {
            // Try to find the host port mapping for the stats port
            container
                .ports
                .as_ref()
                .and_then(|ports| ports.iter().find(|p| p.private_port == container_stats_port).and_then(|p| p.public_port))
                .unwrap_or(container_stats_port) // Fallback to container port (for Docker network access)
        } else {
            0
        };

        let target_node = labels.get(labels::LABEL_TARGET_NODE).cloned().unwrap_or_default();

        Some(Self {
            id: safe_truncate(id, CONTAINER_ID_LENGTH),
            docker_id: Some(id.clone()),
            name,
            container_name,
            role,
            status,
            p2p_port,
            grpc_port,
            stats_port,
            target_node,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn summary(id: &str, cluster: &str, role: &str, label_name: &str, docker_name: &str) -> ContainerSummary {
        ContainerSummary {
            id: Some(id.to_string()),
            names: Some(vec![format!("/{docker_name}")]),
            labels: Some(HashMap::from([
                (labels::LABEL_CLUSTER.to_string(), cluster.to_string()),
                (labels::LABEL_ROLE.to_string(), role.to_string()),
                (labels::LABEL_NAME.to_string(), label_name.to_string()),
            ])),
            ..Default::default()
        }
    }

    #[test]
    fn lifecycle_selectors_resolve_to_the_same_full_id() {
        let id = "a".repeat(64);
        let containers = [
            summary(&id, "local", labels::ROLE_SEED, "seed", "qaspa_seed"),
            summary(&"b".repeat(64), "other", labels::ROLE_PEER, "unmanaged", "seed"),
        ];

        for selector in [id.as_str(), &id[..CONTAINER_ID_LENGTH], "seed", "qaspa_seed", "/qaspa_seed"] {
            let target = resolve_lifecycle_target(&containers, "local", selector, LifecycleKind::Node).unwrap();
            assert_eq!(target.full_id, id);
            assert_eq!(target.info.id, id[..CONTAINER_ID_LENGTH]);
        }
    }

    #[test]
    fn lifecycle_selectors_require_the_cluster_and_role() {
        let foreign_id = "b".repeat(64);
        let miner_id = "c".repeat(64);
        let containers = [
            summary(&foreign_id, "other", labels::ROLE_PEER, "remote", "remote"),
            summary(&miner_id, "local", labels::ROLE_MINER, "worker", "worker"),
            summary(&"d".repeat(64), "local", labels::ROLE_CONTROLLER, "controller", "controller"),
            summary("abcd", "local", labels::ROLE_PEER, "incomplete", "incomplete"),
            summary(&"e".repeat(64), "local", labels::ROLE_PEER, "peer", "qaspa_peer"),
            summary(&"f".repeat(64), "local", labels::ROLE_TXGEN, "txgen", "qaspa_txgen"),
        ];

        for selector in [foreign_id.as_str(), "remote", "worker", "controller", "incomplete", "txgen", "", "missing"] {
            assert!(matches!(
                resolve_lifecycle_target(&containers, "local", selector, LifecycleKind::Node),
                Err(ControllerError::ContainerNotFound(_))
            ));
        }
        let miner = resolve_lifecycle_target(&containers, "local", "worker", LifecycleKind::Miner).unwrap();
        assert_eq!(miner.full_id, miner_id);
        assert!(resolve_lifecycle_target(&containers, "local", "peer", LifecycleKind::Miner).is_err());
        assert!(resolve_lifecycle_target(&containers, "local", "peer", LifecycleKind::Node).is_ok());
        assert!(resolve_lifecycle_target(&containers, "local", "txgen", LifecycleKind::Txgen).is_ok());
    }

    #[test]
    fn lifecycle_selectors_reject_ambiguity_within_the_allowed_scope() {
        let containers = [
            summary(&"1".repeat(64), "local", labels::ROLE_SEED, "seed", "node_a"),
            summary(&format!("{}2", "1".repeat(63)), "local", labels::ROLE_PEER, "peer", "seed"),
        ];
        for selector in ["seed", "1111111111111111"] {
            assert!(matches!(
                resolve_lifecycle_target(&containers, "local", selector, LifecycleKind::Node),
                Err(ControllerError::ContainerNotFound(_))
            ));
        }
    }

    fn inspected(cluster: Option<&str>, role: Option<&str>) -> ContainerSummary {
        let mut labels = HashMap::from([
            (labels::LABEL_NAME.to_string(), "test-target".to_string()),
            (labels::LABEL_P2P_PORT.to_string(), "16111".to_string()),
            (labels::LABEL_GRPC_PORT.to_string(), "16110".to_string()),
        ]);
        for (key, value) in [(labels::LABEL_CLUSTER, cluster), (labels::LABEL_ROLE, role)] {
            if let Some(value) = value {
                labels.insert(key.to_string(), value.to_string());
            }
        }
        ContainerSummary { id: Some("ab".repeat(32)), labels: Some(labels), ..Default::default() }
    }

    #[test]
    fn lifecycle_role_and_cluster_must_both_match() {
        for (expected, allowed, wrong) in [
            (LifecycleKind::Miner, labels::ROLE_MINER, labels::ROLE_SEED),
            (LifecycleKind::Node, labels::ROLE_SEED, labels::ROLE_MINER),
            (LifecycleKind::Node, labels::ROLE_PEER, labels::ROLE_TXGEN),
        ] {
            for (cluster, role) in
                [(Some("other-cluster"), Some(allowed)), (None, Some(allowed)), (Some("devnet"), Some(wrong)), (Some("devnet"), None)]
            {
                assert!(LifecycleTarget::from_summary(&inspected(cluster, role), "devnet", expected).is_none());
            }
            let target = LifecycleTarget::from_summary(&inspected(Some("devnet"), Some(allowed)), "devnet", expected).unwrap();
            assert_eq!(target.full_id, "ab".repeat(32));
            assert_eq!(target.info.id, "ab".repeat(8));
            let expected_ports = match expected {
                LifecycleKind::Node => Some((16111, 16110)),
                LifecycleKind::Miner | LifecycleKind::Txgen => None,
            };
            let ports = (target.info.p2p_port > 0 && target.info.grpc_port > 0 && !matches!(expected, LifecycleKind::Miner))
                .then_some((target.info.p2p_port, target.info.grpc_port));
            assert_eq!(ports, expected_ports);
        }
    }

    /// After a failed removal only Docker's 404 for this container releases its state and ports: another error, or no
    /// answer at all, says nothing about the container.
    #[tokio::test]
    async fn only_a_missing_container_counts_as_gone() {
        use clap::Parser;
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let id = "ab".repeat(32);
        let target =
            LifecycleTarget::from_summary(&inspected(Some("devnet"), Some(labels::ROLE_PEER)), "devnet", LifecycleKind::Node).unwrap();
        let manager = |port: u16| DockerManager {
            docker: Docker::connect_with_http(&format!("http://127.0.0.1:{port}"), 5, bollard::API_DEFAULT_VERSION).unwrap(),
            config: Arc::new(AppConfig::parse_from(["testnet-controller"])),
        };

        for (status, body, gone) in [
            ("404 Not Found", r#"{"message":"No such container"}"#.to_string(), true),
            ("500 Internal Server Error", r#"{"message":"daemon error"}"#.to_string(), false),
            ("200 OK", serde_json::json!({ "Id": id }).to_string(), false),
        ] {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let port = listener.local_addr().unwrap().port();
            let expected_path = format!("/containers/{id}/json");
            let server = tokio::spawn(async move {
                let (mut stream, _) = listener.accept().await.unwrap();
                let (mut request, mut chunk) = (Vec::new(), [0u8; 1024]);
                while !request.windows(4).any(|w| w == b"\r\n\r\n") {
                    let read = stream.read(&mut chunk).await.unwrap();
                    assert!(read > 0, "incomplete request");
                    request.extend_from_slice(&chunk[..read]);
                }
                assert!(String::from_utf8_lossy(&request).contains(&expected_path));
                let length = body.len();
                let response = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
                );
                stream.write_all(response.as_bytes()).await.unwrap();
            });
            assert_eq!(manager(port).target_is_gone(&target).await, gone, "{status}");
            server.await.unwrap();
        }
        assert!(!manager(0).target_is_gone(&target).await, "an unreachable daemon is not a missing container");
    }

    #[test]
    fn lifecycle_target_requires_a_full_container_id() {
        let mut container = inspected(Some("devnet"), Some(labels::ROLE_MINER));
        container.id = Some("ab".repeat(8));
        assert!(LifecycleTarget::from_summary(&container, "devnet", LifecycleKind::Miner).is_none());
        container.id = None;
        assert!(LifecycleTarget::from_summary(&container, "devnet", LifecycleKind::Miner).is_none());
    }
}

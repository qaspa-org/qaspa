use clap::{Parser, ValueEnum};
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::path::PathBuf;

/// Network type for the cluster
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum NetworkType {
    Mainnet,
    Testnet,
    #[default]
    Devnet,
    Simnet,
}

impl NetworkType {
    /// Get the address prefix for this network
    pub fn address_prefix(&self) -> &'static str {
        match self {
            NetworkType::Mainnet => "kaspa:",
            NetworkType::Testnet => "kaspatest:",
            NetworkType::Devnet => "kaspadev:",
            NetworkType::Simnet => "kaspasim:",
        }
    }

    /// Get a default placeholder address for this network
    pub fn default_address(&self) -> &'static str {
        match self {
            NetworkType::Mainnet => "kaspa:qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqkx9awp4e",
            NetworkType::Testnet => "kaspatest:qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqhqrxplya",
            NetworkType::Devnet => "kaspadev:qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq6cqmuuq4",
            NetworkType::Simnet => "kaspasim:qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqf5cqqxej",
        }
    }

    /// Get kaspad network flag
    pub fn kaspad_flag(&self) -> &'static str {
        match self {
            NetworkType::Mainnet => "--mainnet",
            NetworkType::Testnet => "--testnet",
            NetworkType::Devnet => "--devnet",
            NetworkType::Simnet => "--simnet",
        }
    }
}

/// Testnet Controller - manages devnet cluster via HTTP/WS API
#[derive(Parser, Debug, Clone)]
#[command(author, version, about)]
pub struct Config {
    /// Network type (devnet, testnet, mainnet, simnet)
    #[arg(long, env = "NETWORK_TYPE", value_enum, default_value = "devnet")]
    pub network_type: NetworkType,

    /// HTTP server bind address (default localhost for security). 8090 keeps clear of the Services ports
    /// (API 8080, Socket.IO 8081, Explorer 3000).
    #[arg(long, env = "HTTP_BIND", default_value = "127.0.0.1:8090")]
    pub http_bind: SocketAddr,

    /// Where nodes and miners come from: `docker` (containers labelled CLUSTER_LABEL, the local devnet) or
    /// `pilot` (the persistent PQ devnet run by testnet/pilot: fixed loopback endpoints, read-only, no Docker).
    #[arg(long, env = "CLUSTER_SOURCE", value_enum, default_value = "docker")]
    pub cluster_source: ClusterSourceKind,

    /// Pilot nodes, `name=host:grpc_port[/p2p_port]`, comma-separated (defaults: testnet/pilot/pilot.py NODES).
    #[arg(
        long,
        env = "PILOT_NODES",
        default_value = "node-a=127.0.0.1:16610/16611,node-b=127.0.0.1:16620/16621,node-c=127.0.0.1:16630/16631"
    )]
    pub pilot_nodes: String,

    /// Pilot miners, `name=host:stats_port@node`, comma-separated (defaults: pilot.py miners 1 and 2,
    /// `--stats-port` 19090/19091). Add `miner-3=127.0.0.1:19092@node-c` when the pilot runs three.
    #[arg(long, env = "PILOT_MINERS", default_value = "miner-1=127.0.0.1:19090@node-a,miner-2=127.0.0.1:19091@node-b")]
    pub pilot_miners: String,

    /// Services API readiness URL, proxied read-only as `GET /api/v1/services/ready` so the admin needs no
    /// extra CORS origin on the Services API.
    #[arg(long, env = "SERVICES_READY_URL", default_value = "http://127.0.0.1:8080/ready")]
    pub services_ready_url: String,

    /// Allow API requests that change the cluster (create/start/stop/restart/delete nodes and miners, txgen).
    /// Off by default: the controller is watch-only and answers such requests with 403.
    #[arg(long, env = "ALLOW_MUTATIONS", default_value = "false")]
    pub allow_mutations: bool,

    /// Comma-separated browser origins allowed by CORS and by the WebSocket Origin check (e.g. http://127.0.0.1:3090
    /// for `flutter run -d chrome --web-port 3090`). Empty by default: no CORS headers, so only the same-origin admin
    /// UI served from STATIC_DIR can call the API.
    #[arg(long, env = "CORS_ALLOWED_ORIGINS", default_value = "")]
    pub cors_allowed_origins: String,

    /// Directory for serving static files (Flutter web build)
    #[arg(long, env = "STATIC_DIR", default_value = "/static")]
    pub static_dir: PathBuf,

    /// Docker socket path
    #[arg(long, env = "DOCKER_SOCKET", default_value = "unix:///var/run/docker.sock")]
    pub docker_socket: String,

    /// Docker network name for testnet
    #[arg(long, env = "NETWORK_NAME", default_value = "qaspa_testnet_net")]
    pub network_name: String,

    /// Cluster label for filtering containers
    #[arg(long, env = "CLUSTER_LABEL", default_value = "testnet_local")]
    pub cluster_label: String,

    /// Seed node gRPC URL
    #[arg(long, env = "SEED_GRPC_URL", default_value = "grpc://localhost:16210")]
    pub seed_grpc_url: String,

    /// Kaspad Docker image
    #[arg(long, env = "KASPAD_IMAGE", default_value = "qaspa/kaspad:latest")]
    pub kaspad_image: String,

    /// Rothschild Docker image
    #[arg(long, env = "ROTHSCHILD_IMAGE", default_value = "qaspa/rothschild:latest")]
    pub rothschild_image: String,

    /// Miner agent Docker image
    #[arg(long, env = "MINER_IMAGE", default_value = "qaspa/miner_agent:latest")]
    pub miner_image: String,

    /// Monitoring poll interval in milliseconds
    #[arg(long, env = "POLL_INTERVAL_MS", default_value = "2000")]
    pub poll_interval_ms: u64,

    /// gRPC request timeout in milliseconds
    #[arg(long, env = "GRPC_TIMEOUT_MS", default_value = "5000")]
    pub grpc_timeout_ms: u64,

    /// Database URL for metrics storage
    #[arg(long, env = "DATABASE_URL", default_value = "postgres://qaspa:qaspa_dev@localhost:5432/qaspa_testnet")]
    pub database_url: String,

    /// Metrics flush interval in milliseconds
    #[arg(long, env = "METRICS_FLUSH_INTERVAL_MS", default_value = "10000")]
    pub metrics_flush_interval_ms: u64,

    /// Metrics batch size for database writes
    #[arg(long, env = "METRICS_BATCH_SIZE", default_value = "100")]
    pub metrics_batch_size: usize,

    /// Starting port for P2P connections
    #[arg(long, env = "P2P_PORT_START", default_value = "16211")]
    pub p2p_port_start: u16,

    /// Starting port for gRPC connections
    #[arg(long, env = "GRPC_PORT_START", default_value = "16210")]
    pub grpc_port_start: u16,

    /// Local development mode - use localhost instead of Docker hostnames for monitoring
    #[arg(long, env = "LOCAL_MODE", default_value = "false")]
    pub local_mode: bool,
}

/// Source of the cluster's nodes and miners.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ClusterSourceKind {
    /// Docker containers with the cluster label (local devnet; lifecycle via this controller if ALLOW_MUTATIONS).
    Docker,
    /// The testnet/pilot launcher's processes, observed over their loopback gRPC and miner stats endpoints.
    Pilot,
}

impl Config {
    pub fn load() -> Self {
        Config::parse()
    }

    /// Mutating requests reach the handlers only with ALLOW_MUTATIONS=true and a Docker source.
    /// The pilot's lifecycle stays with testnet/pilot, so a pilot source is always watch-only.
    pub fn mutations_enabled(&self) -> bool {
        self.allow_mutations && self.cluster_source == ClusterSourceKind::Docker
    }
}

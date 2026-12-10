use clap::{Parser, ValueEnum};
use std::net::IpAddr;

/// Mining mode selection
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Default)]
pub enum MiningMode {
    /// Solo mining via gRPC directly to node
    #[default]
    Solo,
    /// Pool mining via Stratum protocol
    Pool,
}

/// Miner Agent - PoW miner for testnet
#[derive(Parser, Debug, Clone)]
#[command(author, version, about)]
pub struct Config {
    /// Mining mode: solo (gRPC to node) or pool (Stratum)
    #[arg(long, env = "MINING_MODE", value_enum, default_value = "solo")]
    pub mining_mode: MiningMode,

    /// Node gRPC URL to connect to (for solo mode)
    #[arg(long, env = "NODE_GRPC_URL", default_value = "grpc://localhost:16210")]
    pub node_url: String,

    /// Stratum server URL (for pool mode), e.g. localhost:3333
    #[arg(long, env = "STRATUM_URL", default_value = "localhost:3333")]
    pub stratum_url: String,

    /// Worker name for Stratum (for pool mode)
    #[arg(long, env = "STRATUM_WORKER", default_value = "worker1")]
    pub stratum_worker: String,

    /// Payout address for mining rewards
    #[arg(long, env = "PAYOUT_ADDRESS")]
    pub payout_address: String,

    /// Number of mining threads
    #[arg(long, env = "THREADS", default_value = "1")]
    pub threads: u8,

    /// Target blocks per second (rate limiting, solo mode only)
    #[arg(long, env = "TARGET_BPS")]
    pub target_bps: Option<f64>,

    /// Extra data to include in mined blocks (solo mode only)
    #[arg(long, env = "EXTRA_DATA", default_value = "miner-agent")]
    pub extra_data: String,

    /// Bind address for stats HTTP API (use 127.0.0.1 for a local pilot)
    #[arg(long, env = "STATS_HOST", default_value = "0.0.0.0")]
    pub stats_host: IpAddr,

    /// Port for stats HTTP API (0 to disable)
    #[arg(long, env = "STATS_PORT", default_value = "9090")]
    pub stats_port: u16,
}

impl Config {
    pub fn load() -> Self {
        Config::parse()
    }

    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(self.threads > 0, "THREADS must be at least 1");
        if let Some(bps) = self.target_bps {
            anyhow::ensure!(bps.is_finite() && bps > 0.0, "TARGET_BPS must be finite and greater than zero");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> Config {
        Config::try_parse_from([
            "miner-agent",
            "--payout-address",
            "test",
            "--threads",
            "1",
            "--target-bps",
            "5",
            "--stats-host",
            "127.0.0.1",
        ])
        .unwrap()
    }

    #[test]
    fn rejects_zero_threads_and_invalid_pacing() {
        let mut config = config();
        config.threads = 0;
        assert!(config.validate().is_err());
        config.threads = 1;
        for bps in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            config.target_bps = Some(bps);
            assert!(config.validate().is_err(), "accepted invalid rate {bps}");
        }
    }

    #[test]
    fn accepts_loopback_stats_and_two_or_three_miner_rates() {
        let mut config = config();
        assert_eq!(config.stats_host, IpAddr::from([127, 0, 0, 1]));
        for rate in [None, Some(5.0), Some(10.0 / 3.0)] {
            config.target_bps = rate;
            config.validate().unwrap();
        }
    }
}

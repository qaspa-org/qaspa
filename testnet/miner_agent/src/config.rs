use clap::{Parser, ValueEnum};
use std::net::IpAddr;

/// Mining mode selection
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Default)]
pub enum MiningMode {
    /// Solo mining via gRPC directly to node
    #[default]
    Solo,
    /// Pool mining via Stratum protocol (the Services pool wire and test target)
    Pool,
    /// Generic software client of the Stratum Bridge (`bridge/`): its notify layout, nonce prefix and target base
    Bridge,
}

/// Miner Agent - PoW miner for testnet
#[derive(Parser, Debug, Clone)]
#[command(author, version, about)]
pub struct Config {
    /// Mining mode: solo (gRPC to node), pool (Services pool Stratum) or bridge (Stratum Bridge)
    #[arg(long, env = "MINING_MODE", value_enum, default_value = "solo")]
    pub mining_mode: MiningMode,

    /// Node gRPC URL to connect to (for solo mode)
    #[arg(long, env = "NODE_GRPC_URL", default_value = "grpc://localhost:16210")]
    pub node_url: String,

    /// Stratum server URL (for pool and bridge modes), e.g. localhost:3333
    #[arg(long, env = "STRATUM_URL", default_value = "localhost:3333")]
    pub stratum_url: String,

    /// Worker name for Stratum. Pool mode authorizes as `<worker>.<payout>`, bridge mode as `<payout>.<worker>`
    #[arg(long, env = "STRATUM_WORKER", default_value = "worker1")]
    pub stratum_worker: String,

    /// Payout address for mining rewards
    #[arg(long, env = "PAYOUT_ADDRESS")]
    pub payout_address: String,

    /// Number of mining threads
    #[arg(long, env = "THREADS", default_value = "1")]
    pub threads: u8,

    /// Target blocks per second (rate limiting; in bridge mode, the maximum rate of share submissions)
    #[arg(long, env = "TARGET_BPS")]
    pub target_bps: Option<f64>,

    /// Extra data to include in mined blocks (solo mode); with --bridge-node-oracle, the Bridge's coinbase tag
    #[arg(long, env = "EXTRA_DATA", default_value = "miner-agent")]
    pub extra_data: String,

    /// Test fixture only (bridge mode): the node gRPC URL whose block template, for the same payout and coinbase tag,
    /// must reproduce the Bridge job's pre-PoW hash. Only then is the template's consensus target also searched, so a
    /// software CPU can produce a network-valid block through the Bridge. It does not make a CPU share at ASIC difficulty.
    #[arg(long, env = "BRIDGE_NODE_ORACLE")]
    pub bridge_node_oracle: Option<String>,

    /// Bind address for stats HTTP API (use 127.0.0.1 for a local pilot)
    #[arg(long, env = "STATS_HOST", default_value = "0.0.0.0")]
    pub stats_host: IpAddr,

    /// Check PAYOUT_ADDRESS with the standard decoder (Qaspa PQ profile, PQ reward type), print it as JSON and exit
    /// without connecting to a node or mining.
    #[arg(long)]
    pub check_payout: bool,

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
        if self.mining_mode == MiningMode::Bridge {
            // The Bridge session hashes on one task; a larger count would be accepted and silently ignored.
            anyhow::ensure!(self.threads == 1, "THREADS must be 1 in bridge mode (it mines on one thread)");
            // The Bridge splits `<payout>.<worker>[.<extra>]` on dots: neither part may contain one.
            anyhow::ensure!(!self.payout_address.contains('.'), "PAYOUT_ADDRESS must not contain '.' in bridge mode");
            anyhow::ensure!(
                !self.stratum_worker.is_empty() && !self.stratum_worker.contains('.'),
                "STRATUM_WORKER must be non-empty and must not contain '.' in bridge mode"
            );
        } else {
            anyhow::ensure!(self.bridge_node_oracle.is_none(), "BRIDGE_NODE_ORACLE is only valid in bridge mode");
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

    #[test]
    fn bridge_mode_uses_named_payout_and_worker_and_rejects_dotted_parts() {
        let parse = |extra: &[&str]| {
            let mut argv = vec!["miner-agent", "--mining-mode", "bridge", "--payout-address", "payout", "--stratum-worker", "rig"];
            argv.extend_from_slice(extra);
            Config::try_parse_from(argv).unwrap()
        };
        let config = parse(&["--bridge-node-oracle", "grpc://127.0.0.1:16610"]);
        assert_eq!(
            (config.mining_mode, config.payout_address.as_str(), config.stratum_worker.as_str()),
            (MiningMode::Bridge, "payout", "rig")
        );
        config.validate().unwrap();
        let mut dotted = config.clone();
        dotted.stratum_worker = "a.b".into();
        assert!(dotted.validate().is_err());
        dotted.stratum_worker = "rig".into();
        dotted.payout_address = "pay.out".into();
        assert!(dotted.validate().is_err());
        let mut threads = config.clone();
        threads.threads = 2;
        assert!(threads.validate().is_err(), "bridge mode mines on one thread; --threads 2 is not silently ignored");
        let mut pool = config;
        pool.mining_mode = MiningMode::Pool;
        assert!(pool.validate().is_err(), "the fixture oracle is not a pool-mode option");
    }
}

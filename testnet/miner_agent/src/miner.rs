use kaspa_addresses::Address;
use kaspa_consensus_core::{config::params::PqProfile, header::Header};
use kaspa_grpc_client::GrpcClient;
use kaspa_hashes::Hash;
use kaspa_pow::State as PowState;
use kaspa_rpc_core::RpcExtraData;
use kaspa_rpc_core::api::rpc::RpcApi;
use rayon::prelude::*;
use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};
use tokio::sync::Notify;
use tokio::time::sleep;
use tracing::{debug, error, info, warn};

use crate::config::Config;

#[derive(Debug, thiserror::Error)]
#[error("PQ mining RPC identity verification failed: {0}")]
pub(crate) struct IdentityMismatch(kaspa_rpc_core::RpcError);

/// Each transport is verified before it can supply work. `connect` deliberately
/// disables transparent reconnect, which would otherwise bypass this check.
pub(crate) async fn connect_verified(url: &str, payout: &Address) -> anyhow::Result<GrpcClient> {
    let client = GrpcClient::connect(url.to_owned()).await?;
    let server_info = match client.get_server_info().await {
        Ok(info) => info,
        Err(error) => {
            let _ = client.disconnect().await;
            return Err(error.into());
        }
    };
    if let Some(profile) = PqProfile::from_prefix(payout.prefix) {
        let params = profile.params();
        if let Err(error) = server_info.verify_pq_identity(Hash::from_bytes(params.pq_chain_id.unwrap()), params.genesis.hash) {
            let _ = client.disconnect().await;
            return Err(IdentityMismatch(error).into());
        }
    } else if server_info.pq_chain_id.is_some() || server_info.pq_payment_version.is_some() {
        let _ = client.disconnect().await;
        return Err(IdentityMismatch(kaspa_rpc_core::RpcError::General("PQ node requires a matching PQ reward address".into())).into());
    }
    info!("Connected to {} (network: {:?}, synced: {})", server_info.server_version, server_info.network_id, server_info.is_synced);
    Ok(client)
}

/// Mining statistics
#[derive(Debug, Default)]
pub struct MiningStats {
    pub blocks_found: AtomicU64,
    pub hashes_computed: AtomicU64,
    pub start_time: Option<Instant>,
}

impl MiningStats {
    pub fn new() -> Self {
        Self { blocks_found: AtomicU64::new(0), hashes_computed: AtomicU64::new(0), start_time: Some(Instant::now()) }
    }

    pub fn hashrate(&self) -> f64 {
        if let Some(start) = self.start_time {
            let elapsed = start.elapsed().as_secs_f64();
            // Require minimum 0.1 seconds for accurate measurement (prevents Infinity)
            if elapsed >= 0.1 {
                let hashes = self.hashes_computed.load(Ordering::Acquire) as f64;
                let rate = hashes / elapsed;
                // Ensure result is valid for JSON serialization
                if rate.is_finite() && rate >= 0.0 {
                    return rate;
                }
            }
        }
        0.0
    }
}

/// Miner instance
pub struct Miner {
    config: Config,
    client: GrpcClient,
    payout_address: Address,
    stats: Arc<MiningStats>,
    should_stop: Arc<AtomicBool>,
    stop_notify: Notify,
}

impl Miner {
    pub async fn new(config: Config) -> anyhow::Result<Self> {
        info!("Connecting to node at {}", config.node_url);
        let payout_address = crate::payout::mining_payout(config.payout_address.trim())?;
        let client = connect_verified(&config.node_url, &payout_address).await?;
        info!("Payout address: {}", payout_address);

        Ok(Self {
            config,
            client,
            payout_address,
            stats: Arc::new(MiningStats::new()),
            should_stop: Arc::new(AtomicBool::new(false)),
            stop_notify: Notify::new(),
        })
    }

    /// Run the mining loop
    pub async fn run(&self) -> anyhow::Result<()> {
        info!("Starting mining with {} threads", self.config.threads);

        // Configure rayon thread pool
        if let Err(e) = rayon::ThreadPoolBuilder::new().num_threads(self.config.threads as usize).build_global() {
            // This is expected if the pool was already initialized (e.g., from previous run)
            debug!("Thread pool already initialized or error: {}", e);
        }

        let extra_data: RpcExtraData = self.config.extra_data.as_bytes().to_vec();
        let pq = PqProfile::from_prefix(self.payout_address.prefix).is_some();
        let mut client = Some(self.client.clone());

        loop {
            if self.should_stop.load(Ordering::Acquire) {
                break;
            }

            if client.is_none() {
                self.wait_or_stop(Duration::from_secs(1)).await;
                if self.should_stop.load(Ordering::Acquire) {
                    break;
                }
                match connect_verified(&self.config.node_url, &self.payout_address).await {
                    Ok(connected) => client = Some(connected),
                    Err(error) if error.is::<IdentityMismatch>() => return Err(error),
                    Err(error) => {
                        warn!("Node unavailable; retrying a fresh verified connection: {error}");
                        continue;
                    }
                }
            }
            let rpc = client.as_ref().unwrap();

            // Get block template
            let template = match rpc.get_block_template(self.payout_address.clone(), extra_data.clone()).await {
                Ok(t) => t,
                Err(e) => {
                    error!("Failed to get block template: {}", e);
                    if pq {
                        let _ = rpc.disconnect().await;
                        client = None;
                    } else {
                        self.wait_or_stop(Duration::from_secs(1)).await;
                    }
                    continue;
                }
            };

            // Note: On devnet with --enable-unsynced-mining, we can mine even if node reports not synced
            // The node will accept our blocks anyway. Skipping sync check for devnet.
            if !template.is_synced {
                debug!("Node reports not synced, but continuing with mining (devnet mode)");
            }

            // Extract header for PoW
            let header: Header = template.block.header.clone().try_into()?;
            if self.config.stop_at_daa.is_some_and(|stop| header.daa_score >= stop) {
                break;
            }
            let block_hash = header.hash;

            debug!("Got template with DAA score {}", header.daa_score);

            // Mine the block
            match self.mine_block(&header).await {
                Some(nonce) => {
                    // Found a valid nonce, submit the block
                    let mut block = template.block;
                    block.header.nonce = nonce;

                    match rpc.submit_block(block, false).await {
                        Ok(response) => {
                            if response.report.is_success() {
                                self.stats.blocks_found.fetch_add(1, Ordering::Release);
                                info!(
                                    "Block submitted successfully! Total blocks: {}",
                                    self.stats.blocks_found.load(Ordering::Acquire)
                                );
                            } else {
                                warn!("Block rejected: {:?}", response.report);
                            }
                        }
                        Err(e) => {
                            error!("Failed to submit block: {}", e);
                            if pq {
                                let _ = rpc.disconnect().await;
                                client = None;
                                // Never replay an old template after reconnecting.
                                continue;
                            }
                        }
                    }
                }
                None => {
                    // Template became stale or mining was cancelled
                    debug!("Mining cancelled for block {:?}", block_hash);
                }
            }

            // Rate limiting applies to each mining/submit iteration, not only accepted blocks.
            if let Some(target_bps) = self.config.target_bps {
                // Clamp to safe range: 0.001..1000 BPS to prevent Duration overflow
                let safe_bps = target_bps.clamp(0.001, 1000.0);
                let delay = Duration::from_secs_f64(1.0 / safe_bps);
                self.wait_or_stop(delay).await;
            }
        }

        if pq && let Some(client) = client {
            let _ = client.disconnect().await;
        }
        Ok(())
    }

    async fn wait_or_stop(&self, delay: Duration) {
        if !self.should_stop.load(Ordering::Acquire) {
            tokio::select! {
                _ = sleep(delay) => {}
                _ = self.stop_notify.notified() => {}
            }
        }
    }

    /// Mine a single block, returns the nonce if found
    async fn mine_block(&self, header: &Header) -> Option<u64> {
        let pow_state = PowState::new(header);

        let should_stop = self.should_stop.clone();
        let stats = self.stats.clone();

        // Use rayon for parallel nonce search
        let batch_size = 100_000u64;
        let mut start_nonce = rand::random::<u64>();

        loop {
            if should_stop.load(Ordering::Acquire) {
                return None;
            }

            let end_nonce = start_nonce.wrapping_add(batch_size);

            // Parallel search within the batch
            let result = search_nonce_batch(&pow_state, start_nonce..end_nonce, &stats);

            if let Some(nonce) = result {
                return Some(nonce);
            }

            start_nonce = end_nonce;

            // Yield to allow checking for new templates
            tokio::task::yield_now().await;
        }
    }

    /// Stop the miner
    pub fn stop(&self) {
        self.should_stop.store(true, Ordering::Release);
        self.stop_notify.notify_one();
    }

    /// Get mining statistics
    #[allow(dead_code)]
    pub fn stats(&self) -> &MiningStats {
        &self.stats
    }

    /// Get mining statistics as Arc (for sharing with HTTP server)
    pub fn stats_arc(&self) -> Arc<MiningStats> {
        self.stats.clone()
    }
}

fn search_nonce_batch(pow_state: &PowState, nonces: Range<u64>, stats: &MiningStats) -> Option<u64> {
    nonces.into_par_iter().find_any(|&nonce| {
        let (valid, _) = pow_state.check_pow(nonce);
        // find_any stops early; count completed PoW checks, not the batch's capacity.
        stats.hashes_computed.fetch_add(1, Ordering::Relaxed);
        valid
    })
}

#[cfg(test)]
mod counter_tests {
    use super::*;
    use kaspa_consensus_core::config::genesis::pq_devnet_genesis;

    #[test]
    fn early_pow_success_does_not_count_unsearched_nonces() {
        let state = PowState::new(&Header::from(&pq_devnet_genesis()));
        let stats = MiningStats::new();
        let pool = rayon::ThreadPoolBuilder::new().num_threads(1).build().unwrap();
        let nonce = pool.install(|| search_nonce_batch(&state, 0..100_000, &stats)).expect("easy PQ target must be solved");
        assert!(state.check_pow(nonce).0);
        let attempts = stats.hashes_computed.load(Ordering::Relaxed);
        assert!(attempts > 0 && attempts < 100_000, "early success reported {attempts} PoW checks");
    }

    #[test]
    fn unsuccessful_batch_counts_every_check_once() {
        let mut header = Header::from(&pq_devnet_genesis());
        header.bits = 0;
        let state = PowState::new(&header);
        let stats = MiningStats::new();
        let pool = rayon::ThreadPoolBuilder::new().num_threads(2).build().unwrap();
        assert!(pool.install(|| search_nonce_batch(&state, 0..128, &stats)).is_none());
        assert_eq!(stats.hashes_computed.load(Ordering::Relaxed), 128);
    }
}

#[cfg(all(test, target_os = "linux", target_arch = "x86_64"))]
mod tests {
    use super::*;
    use crate::config::MiningMode;
    use kaspa_addresses::Version;
    use kaspa_consensus_core::config::params::{DEVNET_PARAMS, pq_devnet_params};
    use kaspa_testing_integration::common::daemon::{ClientManager, Daemon};
    use kaspad_lib::args::Args;
    use tokio::time::timeout;

    async fn wait_for_blocks(miner: &Miner, rpc: &GrpcClient, minimum: u64, previous_daa: u64) {
        // Allow the unchanged Testnet2 target to be solved on slower CI hosts.
        timeout(Duration::from_secs(120), async {
            loop {
                if miner.stats.blocks_found.load(Ordering::Acquire) >= minimum
                    && rpc.get_block_dag_info().await.unwrap().virtual_daa_score > previous_daa
                {
                    break;
                }
                sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("the solo miner did not submit accepted blocks");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn pq_solo_miner_reconnects_and_refuses_wrong_identity() {
        // Keep the daemon-owning future alive until panic so failed DB evidence
        // is preserved by the shared harness on a timeout too.
        let mut scenario = Box::pin(run_lifecycle(PqProfile::Devnet1));
        let completed = timeout(Duration::from_secs(90), scenario.as_mut()).await;
        assert!(completed.is_ok(), "PQ solo miner lifecycle exceeded its bounded budget");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn pq_testnet_solo_miner_reconnects_and_refuses_wrong_identity() {
        let mut scenario = Box::pin(run_lifecycle(PqProfile::Testnet2));
        let completed = timeout(Duration::from_secs(300), scenario.as_mut()).await;
        assert!(completed.is_ok(), "Testnet solo miner lifecycle exceeded its bounded budget");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn pq_testnet3_solo_miner_reconnects_and_refuses_wrong_identity() {
        let mut scenario = Box::pin(run_lifecycle(PqProfile::Testnet3));
        let completed = timeout(Duration::from_secs(300), scenario.as_mut()).await;
        assert!(completed.is_ok(), "qualification solo miner lifecycle exceeded its bounded budget");
    }

    async fn run_lifecycle(profile: PqProfile) {
        kaspa_alloc::init_allocator_with_default_settings();
        assert!(!profile.params().skip_proof_of_work);
        let args = Args {
            pq_devnet: profile == PqProfile::Devnet1,
            pq_testnet: profile == PqProfile::Testnet2,
            pq_testnet_3: profile == PqProfile::Testnet3,
            enable_unsynced_mining: true,
            disable_dns_seeding: true,
            disable_upnp: true,
            outbound_target: 0,
            block_template_cache_lifetime: Some(0),
            ram_scale: 0.25,
            ..Default::default()
        };
        let mut node = Daemon::new_random_with_args(args, 32);
        let rpc = node.start().await;
        let network = rpc.get_server_info().await.unwrap().network_id;
        let directory = node.args.read().appdir.clone().unwrap();
        let config = Config {
            mining_mode: MiningMode::Solo,
            node_url: format!("grpc://127.0.0.1:{}", node.rpc_port),
            stratum_url: String::new(),
            stratum_worker: String::new(),
            payout_address: Address::try_new(profile.prefix(), Version::PubKeyMLDSAHash, &[7; 32]).unwrap().to_string(),
            threads: 1,
            target_bps: Some(20.0),
            stop_at_daa: None,
            extra_data: "pq-miner-reconnect-test".into(),
            bridge_node_oracle: None,
            stats_host: std::net::Ipv4Addr::LOCALHOST.into(),
            stats_port: 0,
            check_payout: false,
        };
        if profile == PqProfile::Testnet3 {
            for prefix in [kaspa_addresses::Prefix::Devnet, PqProfile::Devnet1.prefix(), PqProfile::Testnet2.prefix()] {
                let version = if prefix == kaspa_addresses::Prefix::Devnet { Version::PubKey } else { Version::PubKeyMLDSAHash };
                let bad =
                    Config { payout_address: Address::try_new(prefix, version, &[7; 32]).unwrap().to_string(), ..config.clone() };
                let error = Miner::new(bad).await.err().expect("wrong payout must fail before work");
                assert!(error.is::<IdentityMismatch>());
            }

            // H4 advances an isolated chain to the exact E + M - 1 and E + M checkpoints.
            let target = rpc.get_block_dag_info().await.unwrap().virtual_daa_score + 2;
            let bounded = Miner::new(Config { stop_at_daa: Some(target), ..config.clone() }).await.unwrap();
            bounded.run().await.unwrap();
            assert_eq!(rpc.get_block_dag_info().await.unwrap().virtual_daa_score, target);
            assert_eq!(bounded.stats.blocks_found.load(Ordering::Acquire), 2);
        }
        let miner = Arc::new(Miner::new(config.clone()).await.unwrap());
        let running = tokio::spawn({
            let miner = miner.clone();
            async move { miner.run().await }
        });
        wait_for_blocks(&miner, &rpc, 2, 0).await;
        let checkpoint = rpc.get_block_dag_info().await.unwrap();
        rpc.disconnect().await.unwrap();
        node = node.reopen(32);
        assert_eq!(node.args.read().appdir.as_deref(), Some(directory.as_str()));
        let rpc = node.start().await;
        rpc.get_block(checkpoint.sink, false).await.expect("the pre-restart accepted block must persist");
        let before = miner.stats.blocks_found.load(Ordering::Acquire);
        wait_for_blocks(&miner, &rpc, before + 2, checkpoint.virtual_daa_score).await;
        eprintln!(
            "PQ_SOLO_MINER_RECONNECT PASS: profile={} accepted real-PoW blocks before and after same-directory node restart",
            profile.name()
        );

        // A long pacing interval must not delay an explicit miner stop.
        let mut slow_config = config.clone();
        slow_config.target_bps = Some(0.001);
        let slow = Arc::new(Miner::new(slow_config).await.unwrap());
        let slow_running = tokio::spawn({
            let slow = slow.clone();
            async move { slow.run().await }
        });
        wait_for_blocks(&slow, &rpc, 1, checkpoint.virtual_daa_score).await;
        slow.stop();
        timeout(Duration::from_secs(2), slow_running).await.expect("stop must interrupt pacing").unwrap().unwrap();

        let mut replacement_args = node.args.read().clone();
        replacement_args.pq_devnet = profile != PqProfile::Devnet1;
        replacement_args.pq_testnet = false;
        replacement_args.pq_testnet_3 = false;
        replacement_args.devnet = profile == PqProfile::Devnet1;
        rpc.disconnect().await.unwrap();
        node.shutdown();
        drop(node);
        let mut replacement = Daemon::with_manager(Arc::new(ClientManager::new(replacement_args)), 32);
        let rpc = replacement.start().await;
        let identity = rpc.get_server_info().await.unwrap();
        if profile == PqProfile::Devnet1 {
            assert_eq!(identity.network_id, network, "a matching legacy network name alone must not authorize PQ mining");
            assert!(identity.pq_chain_id.is_none());
        } else {
            assert_ne!(identity.network_id, network);
            assert_eq!(identity.pq_chain_id, pq_devnet_params().pq_chain_id.map(Hash::from_bytes));
        }
        let startup_error = match Miner::new(config).await {
            Ok(_) => panic!("startup must reject a wrong PQ identity"),
            Err(error) => error,
        };
        assert!(startup_error.is::<IdentityMismatch>(), "unexpected startup error: {startup_error:#}");
        let reconnect_error = timeout(Duration::from_secs(20), running)
            .await
            .expect("reconnect must reach the identity gate")
            .unwrap()
            .expect_err("wrong identity must stop the miner");
        assert!(reconnect_error.is::<IdentityMismatch>(), "unexpected reconnect error: {reconnect_error:#}");
        let replacement_genesis =
            if profile == PqProfile::Devnet1 { DEVNET_PARAMS.genesis.hash } else { pq_devnet_params().genesis.hash };
        assert_eq!(rpc.get_block_dag_info().await.unwrap().sink, replacement_genesis);
        rpc.disconnect().await.unwrap();
        replacement.shutdown();
        eprintln!(
            "PQ_SOLO_MINER_IDENTITY PASS: profile={} startup and reconnect reject a different identity before mining",
            profile.name()
        );
    }
}

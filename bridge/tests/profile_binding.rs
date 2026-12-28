//! Profile qualification through real local daemons and the production bridge API.
//! The profile-binding scenario mines an H2-covered payout and qualifies H3; physical ASIC G5 remains separate.

use kaspa_addresses::{Address, Prefix, Version};
use kaspa_consensus_core::{
    block::Block,
    config::params::{PqProfile, SIMNET_PARAMS},
};
use kaspa_hashes::Hash;
use kaspa_rpc_core::{RpcBlockColor, RpcTransactionOutpoint, RpcUtxoEntry, api::rpc::RpcApi};
use kaspa_stratum_bridge::{app_config::ExpectedPqIdentity, kaspaapi::KaspaApi};
use kaspa_testing_integration::common::daemon::{ClientManager, Daemon};
use kaspad_lib::args::Args;
use std::{fs, io, path::Path, sync::Arc, time::Duration};
use tokio::sync::watch;

// Non-secret H2 provenance is shared with the artifact and pinned to the
// Wallet handoff's Git blob IDs. The encrypted backup and password stay there.
const H2_PAYOUT_FIXTURE: &str = include_str!("../../testing/fixtures/pq_mining_h2_payout.json");

async fn template_after_reconnect(api: &KaspaApi, payout: &str) -> Block {
    let mut last_error = None;
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            match api.get_block_template(payout, "", "").await {
                Ok(block) => break block,
                Err(error) => last_error = Some(error),
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("same-profile bridge reconnect failed: {last_error:?}"))
}

/// Solve the selected consensus PoW without changing the template's transactions.
fn solve_local_pow(work: &Block) -> Block {
    let pow = kaspa_pow::State::new(&work.header);
    // Testnet2 bootstrap target needs about 600k trials on average. Keep a finite
    // search with ample headroom; never weaken the compiled target for this test.
    let nonce = (0..16_000_000u64)
        .find(|nonce| pow.check_pow(*nonce).0)
        .expect("local PQ profile must yield real PoW within the bounded nonce search");
    let mut header = (*work.header).clone();
    header.nonce = nonce;
    header.finalize();
    Block::from_arcs(Arc::new(header), work.transactions.clone())
}

/// Copy the successful H3 node database before its TempDir owner is dropped.
/// The artifact is a disposable development node, never a wallet backup.
fn copy_h3_node_data(source: &Path, destination: &Path) -> io::Result<()> {
    fs::create_dir_all(destination)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let target = destination.join(entry.file_name());
        if file_type.is_dir() {
            copy_h3_node_data(&entry.path(), &target)?;
        } else if file_type.is_file() {
            fs::copy(entry.path(), target)?;
        } else {
            return Err(io::Error::other(format!("unsupported node-data entry: {}", entry.path().display())));
        }
    }
    Ok(())
}

/// Submit real work using the production bridge transport.
async fn submit_local_pow(api: &KaspaApi, work: &Block) -> Hash {
    let block = solve_local_pow(work);
    let hash = block.hash();
    let nonce = block.header.nonce;
    let response = api.submit_block(block).await.expect("real PQ block submit via verified bridge");
    assert!(response.report.is_success(), "node rejected actual kHeavyHash solution: {:?}", response.report);
    eprintln!("software-only PQ PoW: accepted block {hash}, nonce {nonce}; physical ASIC G5 not exercised");
    hash
}

/// Deterministic branch fixture: all blocks enter via normal native RPC
/// admission. Explicit body delivery separates reorg correctness from P2P timing.
async fn admit_local_block(client: &impl RpcApi, block: &Block) {
    let report = client.submit_block(block.into(), false).await.unwrap().report;
    assert!(report.is_success(), "normal admission rejected {}: {report:?}", block.hash());
}

async fn mine_branch_block(client: &impl RpcApi, payout: &Address, parent: Hash) -> Block {
    let candidate = client.get_block_template(payout.clone(), vec![]).await.unwrap().block;
    let work = Block::try_from(candidate).unwrap();
    assert_eq!(work.header.direct_parents(), &[parent]);
    assert_eq!(work.transactions.len(), 1, "isolated reward fixture has no ordinary payments");
    let solved = solve_local_pow(&work);
    admit_local_block(client, &solved).await;
    tokio::time::timeout(Duration::from_secs(10), async {
        while client.get_block_dag_info().await.unwrap().sink != solved.hash() {
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("mined block {} did not become isolated sink", solved.hash()));
    solved
}

fn single_reward(block: &Block, commitment: &[u8; 32]) -> RpcTransactionOutpoint {
    let coinbase = &block.transactions[0];
    assert!(coinbase.is_coinbase());
    assert_eq!(coinbase.outputs.len(), 1);
    let output = &coinbase.outputs[0];
    assert_eq!(output.value, 4_400_000_000);
    assert_eq!(output.script_public_key.version(), 1);
    assert_eq!(output.script_public_key.script(), commitment);
    RpcTransactionOutpoint { transaction_id: coinbase.id(), index: 0 }
}

/// Read the exact expected rewards at a stable virtual checkpoint, preserving
/// their outpoint order independently of the order returned by the index.
/// The last expected entry is the selected parent's coinbase, accepted at the
/// current virtual DAA score; wait for that metadata as well as membership.
async fn reward_checkpoint(
    client: &impl RpcApi,
    addresses: &[Address; 2],
    sink: Hash,
    expected: &[(RpcTransactionOutpoint, &Address)],
) -> (u64, Vec<RpcUtxoEntry>) {
    let mut last_view = None;
    let mut last_entries = Vec::new();
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let before = client.get_block_dag_info().await.unwrap();
            if before.sink == sink {
                let entries = client.get_utxos_by_addresses(addresses.to_vec()).await.unwrap();
                let after = client.get_block_dag_info().await.unwrap();
                let stable = after.sink == sink && before.virtual_daa_score == after.virtual_daa_score;
                let current_tip_reward = expected.last().is_some_and(|(outpoint, _)| {
                    entries
                        .iter()
                        .any(|entry| entry.outpoint == *outpoint && entry.utxo_entry.block_daa_score == after.virtual_daa_score)
                });
                if stable
                    && current_tip_reward
                    && expected.iter().all(|(outpoint, _)| entries.iter().any(|entry| entry.outpoint == *outpoint))
                {
                    assert_eq!(entries.len(), expected.len(), "unexpected or duplicate indexed reward");
                    let mut observed = Vec::with_capacity(expected.len());
                    for (outpoint, address) in expected {
                        let entry = entries.iter().find(|entry| entry.outpoint == *outpoint).unwrap();
                        assert_eq!(entry.address.as_ref(), Some(*address));
                        observed.push(entry.utxo_entry.clone());
                    }
                    // Preserve public, actual node-indexed evidence only. No
                    // wallet secret, backup or artificial credit is exported.
                    let profile = PqProfile::from_prefix(addresses[0].prefix).unwrap();
                    assert_eq!(addresses[1].prefix, profile.prefix());
                    let maturity = profile.params().coinbase_maturity();
                    let entries: Vec<_> = expected
                        .iter()
                        .zip(&observed)
                        .map(|((outpoint, address), entry)| {
                            serde_json::json!({
                                "transaction_id": outpoint.transaction_id.to_string(),
                                "output_index": outpoint.index,
                                "address": address.to_string(),
                                "amount_sompi": entry.amount.to_string(),
                                "script_version": entry.script_public_key.version(),
                                "script_hex": hex::encode(entry.script_public_key.script()),
                                "is_coinbase": entry.is_coinbase,
                                "entry_daa": entry.block_daa_score.to_string(),
                                "maturity_daa": entry.block_daa_score.checked_add(maturity).unwrap().to_string(),
                            })
                        })
                        .collect();
                    eprintln!(
                        "PQ_REWARD_CHECKPOINT {}",
                        serde_json::json!({
                            "sink": sink.to_string(),
                            "virtual_daa": after.virtual_daa_score.to_string(),
                            "entries": entries,
                        })
                    );
                    return (after.virtual_daa_score, observed);
                }
                last_view = Some(after);
                last_entries = entries;
            } else {
                last_view = Some(before);
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .unwrap_or_else(|_| {
        panic!("rewards at {sink} not indexed: expected {expected:?}, last view {last_view:?}, entries {last_entries:?}")
    })
}

fn identity_rejection<T>(result: anyhow::Result<T>) {
    let error = result.err().expect("an untrusted PQ identity must be rejected");
    assert!(error.to_string().contains("PQ node identity"), "unexpected rejection: {error:#}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pq_reward_reorg_recalculates_virtual_entry_score() {
    tokio::time::timeout(Duration::from_secs(90), run_reward_reorg(PqProfile::Devnet1))
        .await
        .expect("PQ reward reorg scenario timed out");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pq_testnet3_reward_reorg_recalculates_virtual_entry_score() {
    tokio::time::timeout(Duration::from_secs(300), run_reward_reorg(PqProfile::Testnet3))
        .await
        .expect("PQ reward reorg scenario timed out");
}

async fn run_reward_reorg(profile: PqProfile) {
    kaspa_alloc::init_allocator_with_default_settings();
    kaspa_core::log::try_init_logger("warn");
    let params = profile.params();
    assert!(!params.skip_proof_of_work);
    let args = Args {
        pq_devnet: profile == PqProfile::Devnet1,
        pq_testnet: profile == PqProfile::Testnet2,
        pq_testnet_3: profile == PqProfile::Testnet3,
        utxoindex: true,
        unsafe_rpc: true,
        enable_unsynced_mining: true,
        disable_upnp: true,
        disable_dns_seeding: true,
        outbound_target: 0,
        block_template_cache_lifetime: Some(0),
        ..Default::default()
    };
    let mut left = Daemon::new_random_with_args(args.clone(), 32);
    let mut right = Daemon::new_random_with_args(args, 32);
    assert_ne!(left.args.read().appdir, right.args.read().appdir);
    let l = left.start().await;
    let r = right.start().await;
    for rpc in [&l, &r] {
        let info = rpc.get_server_info().await.unwrap();
        info.verify_pq_identity(Hash::from_bytes(params.pq_chain_id.unwrap()), params.genesis.hash).unwrap();
        assert!(info.has_utxo_index);
        assert!(rpc.get_connected_peer_info().await.unwrap().peer_info.is_empty());
    }

    // Disposable compact commitments: no H2-covered wallet or spend claim.
    let addresses = [
        Address::try_new(profile.prefix(), Version::PubKeyMLDSAHash, &[7; 32]).unwrap(),
        Address::try_new(profile.prefix(), Version::PubKeyMLDSAHash, &[8; 32]).unwrap(),
    ];
    let common = mine_branch_block(&l, &addresses[0], params.genesis.hash).await;
    assert!(common.transactions[0].outputs.is_empty(), "genesis supplies no premine");
    admit_local_block(&r, &common).await;

    // Two blocks share the same parent and reward the same common miner, but
    // carry different current payout commitments, hence different coinbase IDs.
    let old = mine_branch_block(&l, &addresses[0], common.hash()).await;
    let replacement = mine_branch_block(&r, &addresses[1], common.hash()).await;
    let old_outpoint = single_reward(&old, &[7; 32]);
    let replacement_outpoint = single_reward(&replacement, &[7; 32]);
    assert_ne!(old.hash(), replacement.hash());
    assert_ne!(old_outpoint, replacement_outpoint);
    let old_view = reward_checkpoint(&l, &addresses, old.hash(), &[(old_outpoint, &addresses[0])]).await;
    assert_eq!(old_view.1[0].amount, 4_400_000_000);
    assert!(old_view.1[0].is_coinbase);

    // Extend the competing branch before delivering its bodies to the left.
    // Strictly greater blue work avoids relying on hash-order tie breaking.
    let winner = mine_branch_block(&r, &addresses[1], replacement.hash()).await;
    assert!(winner.header.blue_work > old.header.blue_work);
    let winner_outpoint = single_reward(&winner, &[8; 32]);
    let expected = [(replacement_outpoint, &addresses[0]), (winner_outpoint, &addresses[1])];
    let isolated = reward_checkpoint(&r, &addresses, winner.hash(), &expected).await;

    admit_local_block(&l, &replacement).await;
    admit_local_block(&l, &winner).await;
    let reconciled = reward_checkpoint(&l, &addresses, winner.hash(), &expected).await;
    let view = l.get_block_dag_info().await.unwrap();
    assert!(view.tip_hashes.contains(&old.hash()));
    assert!(view.tip_hashes.contains(&winner.hash()));
    assert_eq!(view.sink, winner.hash());
    assert_eq!(view.virtual_daa_score, reconciled.0);
    assert!(l.get_block(old.hash(), true).await.is_ok(), "removed selected-chain block still exists in the DAG");
    let chain = l.get_virtual_chain_from_block(old.hash(), true, None).await.unwrap();
    assert_eq!(chain.removed_chain_block_hashes, vec![old.hash()]);
    assert_eq!(chain.added_chain_block_hashes, vec![replacement.hash(), winner.hash()]);
    assert!(chain.accepted_transaction_ids.iter().any(|entry| {
        entry.accepting_block_hash == winner.hash() && entry.accepted_transaction_ids.contains(&replacement_outpoint.transaction_id)
    }));
    assert!(chain.accepted_transaction_ids.iter().all(|entry| !entry.accepted_transaction_ids.contains(&old_outpoint.transaction_id)));

    // The old branch's coinbase is absent from the exact ledger. The common
    // source reward is now represented by replacement's ID; winner's own
    // coinbase remains virtual, with the accepting score recalculated for
    // the extra eligible blue block in the merged DAG.
    assert_eq!(reconciled.1[0], isolated.1[0]);
    assert_eq!(reconciled.1[1].amount, isolated.1[1].amount);
    assert_eq!(reconciled.1[1].script_public_key, isolated.1[1].script_public_key);
    assert!(reconciled.1.iter().all(|entry| entry.is_coinbase));
    assert_eq!(reconciled.0, isolated.0 + 1);
    assert_eq!(reconciled.1[1].block_daa_score, reconciled.0);
    let old_maturity = isolated.1[1].block_daa_score.checked_add(params.coinbase_maturity()).unwrap();
    let new_maturity = reconciled.1[1].block_daa_score.checked_add(params.coinbase_maturity()).unwrap();
    assert_eq!(new_maturity, old_maturity + 1);
    admit_local_block(&r, &old).await;
    assert_eq!(reward_checkpoint(&r, &addresses, winner.hash(), &expected).await, reconciled);
    eprintln!(
        "PQ reorg: removed {old_outpoint:?}, replacement {replacement_outpoint:?}, retained {winner_outpoint:?}, virtual DAA {} -> {}, maturity {old_maturity} -> {new_maturity}",
        isolated.0, reconciled.0
    );

    l.disconnect().await.unwrap();
    r.disconnect().await.unwrap();
    left.shutdown();
    right.shutdown();
}

// Exercise the production TCP listener and JSON-RPC handlers, not just
// direct KaspaApi submission. No device firmware or covered wallet is claimed.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pq_stratum_wire_authorize_submit_and_reauthorize() {
    tokio::time::timeout(Duration::from_secs(90), run_pq_stratum_wire(PqProfile::Devnet1))
        .await
        .expect("PQ Stratum wire scenario timed out");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pq_testnet_stratum_wire_authorize_submit_and_reauthorize() {
    tokio::time::timeout(Duration::from_secs(300), run_pq_stratum_wire(PqProfile::Testnet2))
        .await
        .expect("Testnet Stratum wire scenario timed out");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pq_testnet3_stratum_wire_authorize_submit_and_reauthorize() {
    tokio::time::timeout(Duration::from_secs(300), run_pq_stratum_wire(PqProfile::Testnet3))
        .await
        .expect("qualification Stratum wire scenario timed out");
}

async fn run_pq_stratum_wire(profile: PqProfile) {
    use kaspa_consensus_core::hashing::header::hash_override_nonce_time;
    use kaspa_rpc_core::SubmitBlockResponse;
    use kaspa_stratum_bridge::{KaspaApiTrait, StratumServerBridgeConfig, listen_and_serve_with_shutdown};
    use serde_json::{Value, json};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::{
        io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
        net::TcpStream,
    };

    type WireResult<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

    // Test-only fault at the existing bridge adapter boundary. The first
    // successful submission reaches the real node; only its reply is lost.
    struct LostAck {
        api: Arc<KaspaApi>,
        submits: AtomicUsize,
        observations: AtomicUsize,
    }

    #[async_trait::async_trait]
    impl KaspaApiTrait for LostAck {
        fn pq_payout_profile(&self) -> Option<kaspa_consensus_core::config::params::PqProfile> {
            KaspaApiTrait::pq_payout_profile(self.api.as_ref())
        }

        async fn get_block_template(&self, address: &str, app: &str, extra: &str) -> WireResult<Block> {
            KaspaApiTrait::get_block_template(self.api.as_ref(), address, app, extra).await
        }

        async fn submit_block(&self, block: Block) -> WireResult<SubmitBlockResponse> {
            let attempt = self.submits.fetch_add(1, Ordering::SeqCst);
            let response = KaspaApiTrait::submit_block(self.api.as_ref(), block).await?;
            if attempt == 0 {
                assert!(response.report.is_success());
                return Err(std::io::Error::other("fixture: submit reply lost after real node acceptance").into());
            }
            Ok(response)
        }

        async fn get_balances_by_addresses(&self, addresses: &[String]) -> WireResult<Vec<(String, u64)>> {
            KaspaApiTrait::get_balances_by_addresses(self.api.as_ref(), addresses).await
        }

        async fn block_observed(&self, hash: &str) -> WireResult<bool> {
            if self.observations.fetch_add(1, Ordering::SeqCst) == 0 {
                return Err(std::io::Error::other("fixture: first reconciliation unavailable").into());
            }
            KaspaApiTrait::block_observed(self.api.as_ref(), hash).await
        }

        async fn get_current_block_color(&self, hash: &str) -> WireResult<bool> {
            KaspaApiTrait::get_current_block_color(self.api.as_ref(), hash).await
        }
    }

    async fn send(socket: &mut BufReader<TcpStream>, id: &str, method: &str, params: Value) {
        let frame = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        socket.get_mut().write_all(format!("{frame}\n").as_bytes()).await.unwrap();
    }

    async fn receive(socket: &mut BufReader<TcpStream>, predicate: impl Fn(&Value) -> bool) -> Value {
        tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                let mut line = String::new();
                assert_ne!(socket.read_line(&mut line).await.unwrap(), 0, "Stratum closed before reply");
                let frame: Value = serde_json::from_str(&line).unwrap();
                if predicate(&frame) {
                    return frame;
                }
            }
        })
        .await
        .expect("expected Stratum reply/notification did not arrive")
    }

    async fn wire_job(socket: &mut BufReader<TcpStream>, api: &KaspaApi, address: &str) -> (String, Block) {
        // The separately retrieved template is the oracle for the wire
        // pre-PoW hash. Timestamp comes from the actual miner notification.
        let oracle = api.get_block_template(address, "", "").await.unwrap();
        let pre_pow_hash = hash_override_nonce_time(&oracle.header, 0, 0);
        let bytes = pre_pow_hash.as_bytes();
        let words: Vec<u64> = bytes.chunks_exact(8).map(|part| u64::from_le_bytes(part.try_into().unwrap())).collect();
        let words = json!(words);
        let notify = receive(socket, |frame| frame["method"] == "mining.notify" && frame["params"][1] == words).await;
        let job_id = notify["params"][0].as_str().unwrap().to_string();
        let mut header = (*oracle.header).clone();
        header.timestamp = notify["params"][2].as_u64().unwrap();
        let notified_work = Block::from_arcs(Arc::new(header), oracle.transactions.clone());
        (job_id, solve_local_pow(&notified_work))
    }

    async fn await_sink(client: &impl RpcApi, hash: Hash) {
        tokio::time::timeout(Duration::from_secs(10), async {
            while client.get_block_dag_info().await.unwrap().sink != hash {
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        })
        .await
        .unwrap_or_else(|_| panic!("Stratum submission {hash} did not become sink"));
    }

    kaspa_alloc::init_allocator_with_default_settings();
    kaspa_core::log::try_init_logger("warn");
    kaspa_stratum_bridge::prom::init_metrics();
    let params = profile.params();
    assert!(!params.skip_proof_of_work);
    let args = Args {
        pq_devnet: profile == PqProfile::Devnet1,
        pq_testnet: profile == PqProfile::Testnet2,
        pq_testnet_3: profile == PqProfile::Testnet3,
        utxoindex: true,
        unsafe_rpc: true,
        enable_unsynced_mining: true,
        disable_dns_seeding: true,
        disable_upnp: true,
        outbound_target: 0,
        block_template_cache_lifetime: Some(0),
        ..Default::default()
    };
    let mut node = Daemon::new_random_with_args(args, 32);
    let client = node.start().await;
    let rpc_address = format!("127.0.0.1:{}", node.rpc_port);
    let expected = ExpectedPqIdentity { chain_id: Hash::from_bytes(params.pq_chain_id.unwrap()), genesis_hash: params.genesis.hash };
    let (shutdown, rx) = watch::channel(false);
    let api = KaspaApi::new_with_identity(rpc_address.clone(), None, Some(expected), rx.clone()).await.unwrap();
    let reserved = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = reserved.local_addr().unwrap();
    drop(reserved);
    let config = StratumServerBridgeConfig {
        instance_id: "pq-wire-fixture".into(),
        stratum_port: endpoint.to_string(),
        kaspad_address: rpc_address,
        prom_port: String::new(),
        print_stats: false,
        log_to_file: false,
        health_check_port: String::new(),
        block_wait_time: Duration::from_secs(1),
        min_share_diff: 1,
        var_diff: false,
        shares_per_min: 20,
        var_diff_stats: false,
        extranonce_size: 0,
        pow2_clamp: false,
        coinbase_tag_suffix: None,
        connection_slots: kaspa_stratum_bridge::stratum_listener::connection_slots(8),
    };
    let fault = Arc::new(LostAck { api: api.clone(), submits: AtomicUsize::new(0), observations: AtomicUsize::new(0) });
    let server = tokio::spawn(listen_and_serve_with_shutdown(config, fault.clone(), Some(api.clone()), rx));
    let stream = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            if let Ok(stream) = TcpStream::connect(endpoint).await {
                break stream;
            }
            assert!(!server.is_finished(), "Stratum listener stopped before binding");
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .expect("Stratum listener did not bind");
    let mut socket = BufReader::new(stream);
    let addresses = [
        Address::try_new(profile.prefix(), Version::PubKeyMLDSAHash, &[7; 32]).unwrap(),
        Address::try_new(profile.prefix(), Version::PubKeyMLDSAHash, &[8; 32]).unwrap(),
    ];
    let a = addresses[0].to_string();
    let b = addresses[1].to_string();
    let legacy = Address::new(Prefix::Devnet, Version::PubKey, &[7; 32]).to_string();

    // Exercise the existing Bitmain-compatible legacy notification layout;
    // this is a software protocol client, not a physical miner certification.
    send(&mut socket, "subscribe", "mining.subscribe", json!(["Bitmain software fixture"])).await;
    let reply = receive(&mut socket, |frame| frame["id"] == "subscribe").await;
    assert!(reply["error"].is_null());
    let original_subscription = reply["result"].clone();
    send(&mut socket, "wrong", "mining.authorize", json!([legacy, "x"])).await;
    let reply = receive(&mut socket, |frame| frame["id"] == "wrong").await;
    assert_eq!(reply["error"][0], -32602);
    assert!(reply["result"].is_null());

    let other = if profile == PqProfile::Devnet1 { PqProfile::Testnet2 } else { PqProfile::Devnet1 };
    let other_payout = Address::try_new(other.prefix(), Version::PubKeyMLDSAHash, &[7; 32]).unwrap().to_string();
    send(&mut socket, "wrong-profile", "mining.authorize", json!([other_payout, "x"])).await;
    let reply = receive(&mut socket, |frame| frame["id"] == "wrong-profile").await;
    assert_eq!(reply["error"][0], -32602);
    assert!(reply["result"].is_null());

    send(&mut socket, "auth-a", "mining.authorize", json!([format!("{a}.wire"), "x"])).await;
    assert_eq!(receive(&mut socket, |frame| frame["id"] == "auth-a").await["result"], true);
    let (job_a, solved_a) = wire_job(&mut socket, &api, &a).await;
    assert_eq!(solved_a.header.direct_parents(), &[params.genesis.hash]);
    send(&mut socket, "resubscribe", "mining.subscribe", json!(["Bitmain software fixture"])).await;
    assert_eq!(receive(&mut socket, |frame| frame["id"] == "resubscribe").await["result"], original_subscription);
    send(&mut socket, "wrong-mode", "mining.subscribe", json!(["IceRiver software fixture"])).await;
    assert_eq!(receive(&mut socket, |frame| frame["id"] == "wrong-mode").await["error"][0], -32602);
    let submit_a = json!([format!("{a}.wire"), job_a, format!("{:016x}", solved_a.header.nonce)]);
    send(&mut socket, "submit-a", "mining.submit", submit_a.clone()).await;
    assert_eq!(receive(&mut socket, |frame| frame["id"] == "submit-a").await["error"][0], -32001);
    await_sink(&client, solved_a.hash()).await;
    let hash_a = solved_a.hash().to_string();
    assert!(api.get_current_block_color(&hash_a).await.is_err(), "the unmerged tip has no merger context");
    assert!(api.block_observed(&hash_a).await.unwrap());
    assert!(!matches!(api.block_observed(&Hash::from_bytes([0xA5; 32]).to_string()).await, Ok(true)));
    send(&mut socket, "retry-a", "mining.submit", submit_a.clone()).await;
    assert_eq!(receive(&mut socket, |frame| frame["id"] == "retry-a").await["result"], true);
    send(&mut socket, "duplicate-a", "mining.submit", submit_a.clone()).await;
    assert_eq!(receive(&mut socket, |frame| frame["id"] == "duplicate-a").await["result"], true);
    assert_eq!(fault.submits.load(Ordering::SeqCst), 1, "reconciliation must not send the block again");
    assert_eq!(fault.observations.load(Ordering::SeqCst), 2);
    assert_eq!(client.get_block_dag_info().await.unwrap().sink, solved_a.hash());

    send(&mut socket, "auth-b", "mining.authorize", json!([format!("{b}.wire"), "x"])).await;
    assert_eq!(receive(&mut socket, |frame| frame["id"] == "auth-b").await["result"], true);
    let (job_b, solved_b) = wire_job(&mut socket, &api, &b).await;
    assert_ne!(job_a, job_b);
    send(&mut socket, "stale-a", "mining.submit", submit_a).await;
    assert_eq!(receive(&mut socket, |frame| frame["id"] == "stale-a").await["error"][0], 21);
    assert_eq!(solved_b.header.direct_parents(), &[solved_a.hash()]);
    let submit_b = json!([format!("{b}.wire"), job_b, format!("{:016x}", solved_b.header.nonce)]);
    send(&mut socket, "submit-b", "mining.submit", submit_b).await;
    assert_eq!(receive(&mut socket, |frame| frame["id"] == "submit-b").await["result"], true);
    await_sink(&client, solved_b.hash()).await;
    assert_eq!(fault.submits.load(Ordering::SeqCst), 2, "one submission per distinct accepted block");
    assert!(api.get_current_block_color(&hash_a).await.unwrap(), "merged reward color remains independently observable");

    // A's reward is produced by B's block; authoritative UTXO ownership
    // must not switch to B simply because B is the current authorization.
    let outpoint = single_reward(&solved_b, &[7; 32]);
    let (_, rewards) = reward_checkpoint(&client, &addresses, solved_b.hash(), &[(outpoint, &addresses[0])]).await;
    assert_eq!(rewards[0].amount, 4_400_000_000);
    assert!(rewards[0].is_coinbase);
    drop(socket);
    shutdown.send(true).unwrap();
    tokio::time::timeout(Duration::from_secs(10), server).await.unwrap().unwrap().unwrap();
    client.disconnect().await.unwrap();
    node.shutdown();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pq_profile_bridge_reopen_and_replacement() {
    tokio::time::timeout(Duration::from_secs(90), run_profile_binding(PqProfile::Devnet1, H2_PAYOUT_FIXTURE))
        .await
        .expect("profile-binding scenario timed out");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires a same-source public projection of a freshly covered private H2 wallet"]
async fn pq_testnet3_profile_bridge_reopen_and_replacement() {
    let path = std::env::var("QASPA_H2_PUBLIC").expect("sanitized H2 projection");
    let projection = fs::read_to_string(path).expect("read public H2");
    let fixture: serde_json::Value = serde_json::from_str(&projection).unwrap();
    let source = std::env::var("QASPA_H2_SOURCE").expect("expected build commit");
    assert_eq!(hex::decode(&source).unwrap().len(), 20);
    assert_eq!(fixture["wallet_handoff"]["source_commit"], source);
    assert_eq!(fixture["batch"]["keys"], serde_json::json!({"receive":4,"change":4,"payout":1}));
    assert_eq!(fixture["suite"], 2);
    assert!(fixture["backup"]["bytes"].as_u64().unwrap() > 0);
    for value in [&fixture["batch"]["digest"], &fixture["backup"]["sha256"], &fixture["wallet_handoff"]["transcript_sha256"]] {
        assert_eq!(hex::decode(value.as_str().unwrap()).unwrap().len(), 32);
    }
    tokio::time::timeout(Duration::from_secs(300), run_profile_binding(PqProfile::Testnet3, &projection))
        .await
        .expect("qualification profile-binding scenario timed out");
}

async fn run_profile_binding(profile: PqProfile, h2: &str) {
    kaspa_alloc::init_allocator_with_default_settings();
    kaspa_core::log::try_init_logger("warn");
    let params = profile.params();
    assert!(!params.skip_proof_of_work);
    let expected = ExpectedPqIdentity { chain_id: Hash::from_bytes(params.pq_chain_id.unwrap()), genesis_hash: params.genesis.hash };
    eprintln!(
        "compiled PQ profile: chain_id={}, genesis_hash={}, payment_version={}",
        expected.chain_id,
        expected.genesis_hash,
        profile.admission_version()
    );
    let args = Args {
        pq_devnet: profile == PqProfile::Devnet1,
        pq_testnet: profile == PqProfile::Testnet2,
        pq_testnet_3: profile == PqProfile::Testnet3,
        utxoindex: true,
        unsafe_rpc: true,
        enable_unsynced_mining: true,
        disable_upnp: true,
        disable_dns_seeding: true,
        outbound_target: 0,
        block_template_cache_lifetime: Some(if profile == PqProfile::Testnet3 { 60_000 } else { 0 }),
        ..Default::default()
    };
    let mut node = Daemon::new_random_with_args(args.clone(), 32);
    let client = node.start().await;
    let endpoint = format!("127.0.0.1:{}", node.rpc_port);
    let directory = node.args.read().appdir.clone().unwrap();
    let info = client.get_server_info().await.unwrap();
    info.verify_pq_identity(expected.chain_id, expected.genesis_hash).unwrap();
    assert!(info.has_utxo_index);
    assert!(client.get_fee_estimate_experimental(true).await.unwrap().verbose.is_some());

    // The endpoint is not a source of trusted expected values. These hashes are
    // derived from the compiled qualification profile, independently of its RPC.
    let (shutdown, shutdown_rx) = watch::channel(false);
    identity_rejection(KaspaApi::new_with_identity(endpoint.clone(), None, None, shutdown_rx.clone()).await);
    let mut wrong = expected;
    wrong.chain_id = Hash::from_bytes([42; 32]);
    identity_rejection(KaspaApi::new_with_identity(endpoint.clone(), None, Some(wrong), shutdown_rx.clone()).await);
    let mut wrong = expected;
    wrong.genesis_hash = Hash::from_bytes([43; 32]);
    identity_rejection(KaspaApi::new_with_identity(endpoint.clone(), None, Some(wrong), shutdown_rx.clone()).await);

    let api = KaspaApi::new_with_identity(endpoint, None, Some(expected), shutdown_rx).await.unwrap();
    let h2_fixture: serde_json::Value = serde_json::from_str(h2).expect("H2 payout provenance fixture must parse");
    assert_eq!(h2_fixture["schema"].as_str(), Some("qaspa.mining.h2-payout.v1"));
    assert_eq!(h2_fixture["network"].as_str(), Some(profile.name()));
    assert_eq!(h2_fixture["batch"]["id"].as_u64(), Some(0));
    assert_eq!(h2_fixture["batch"]["keys"]["payout"].as_u64(), Some(1));
    assert!(h2_fixture["backup"].get("password").is_none(), "Mining fixture must not contain wallet passwords");
    let h2_address = h2_fixture["payout_address"].as_str().expect("H2 payout address");
    let batch_digest = h2_fixture["batch"]["digest"].as_str().expect("H2 batch digest");
    let backup_sha256 = h2_fixture["backup"]["sha256"].as_str().expect("H2 backup digest");
    let wallet_source = h2_fixture["wallet_handoff"]["source_commit"].as_str().expect("Wallet source commit");
    let address_a = Address::try_from(h2_address).expect("Wallet H2 payout fixture must parse");
    assert_eq!(address_a.prefix, profile.prefix());
    assert_eq!(address_a.version, Version::PubKeyMLDSAHash);
    assert_eq!(address_a.payload.as_slice().len(), 32);
    let payout = address_a.to_string();
    eprintln!(
        "H2 covered payout: address {payout}, batch {batch_digest}, backup sha256 {backup_sha256}, wallet source {wallet_source}"
    );
    let original = api.get_block_template(&payout, "", "").await.unwrap();
    assert_eq!(original.header.direct_parents(), &[params.genesis.hash]);
    if profile == PqProfile::Testnet3 {
        assert_eq!(original.header.version, 1);
        assert_eq!(original.header.utxo_commitment, params.genesis.utxo_commitment);
        assert!(original.transactions[0].outputs.is_empty(), "no genesis distribution");
        let legacy_pq = Address::try_new(PqProfile::Testnet2.prefix(), Version::PubKeyMLDSAHash, &[7; 32]).unwrap();
        assert!(api.get_block_template(&legacy_pq.to_string(), "", "").await.is_err());
    }
    let legacy = Address::new(Prefix::Devnet, Version::PubKey, &[7; 32]).to_string();
    assert!(api.get_block_template(&legacy, "", "").await.is_err(), "unsupported payout must not be substituted");
    assert!(api.get_balances_by_addresses(std::slice::from_ref(&payout)).await.unwrap().is_empty());
    let peer_error = client.add_peer("192.0.2.1:16511".try_into().unwrap(), true).await.unwrap_err();
    assert!(peer_error.to_string().contains("loopback"), "unexpected peer refusal: {peer_error}");
    assert!(client.get_connected_peer_info().await.unwrap().peer_info.is_empty());

    // Keep both the original directory and endpoint. The bridge must establish
    // and verify a fresh transport rather than reuse authorization on a new one.
    client.disconnect().await.unwrap();
    node = node.reopen(32);
    let client = node.start().await;
    assert_eq!(node.args.read().appdir.as_deref(), Some(directory.as_str()));
    client.get_server_info().await.unwrap().verify_pq_identity(expected.chain_id, expected.genesis_hash).unwrap();
    let old_work = template_after_reconnect(&api, &payout).await;
    assert_eq!(old_work.header.direct_parents(), &[params.genesis.hash]);

    // P2-05/P2-07 plus H3: a block's acceptance is not a reward credit.
    // Mine to Wallet's H2-covered A, then merge it in a block requesting a
    // different disposable payout B. The descendant must pay A's recorded
    // destination, and the real node index must expose the covered outpoint.
    let source_hash = submit_local_pow(&api, &old_work).await;
    let address_b = Address::try_new(profile.prefix(), Version::PubKeyMLDSAHash, &[8; 32]).unwrap();
    let payout_b = address_b.to_string();
    let reward_work = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let view = client.get_block_dag_info().await.unwrap();
            if view.sink == source_hash && view.virtual_daa_score > old_work.header.daa_score {
                let work = api.get_block_template(&payout_b, "", "").await.unwrap();
                if work.header.direct_parents() == [source_hash] {
                    break work;
                }
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("source {source_hash} did not become the parent of a fresh reward template"));
    assert_eq!(reward_work.transactions.len(), 1, "isolated chain must contain only coinbase");
    let coinbase = &reward_work.transactions[0];
    assert_eq!(coinbase.outputs.len(), 1, "one eligible blue, no fees or reds");
    let output = &coinbase.outputs[0];
    // Independent expectations from PQ_PAYMENT_V1 and receipt §7:
    // month-zero subsidy 44_000_000_000 / 10; compact version 1, commitment A.
    let expected_amount = 4_400_000_000u64;
    assert_eq!(output.value, expected_amount);
    assert_eq!(output.script_public_key.version(), 1);
    assert_eq!(output.script_public_key.script(), address_a.payload.as_slice());
    let outpoint = RpcTransactionOutpoint { transaction_id: coinbase.id(), index: 0 };

    if profile == PqProfile::Testnet3 {
        // A different miner requests the same virtual tip. The cached path must
        // replace its coinbase payload without redirecting the prior blue reward.
        use kaspa_consensus_core::merkle::calc_hash_merkle_root;
        let modified = api.get_block_template(&payout, "", "").await.unwrap();
        let changed = &modified.transactions[0];
        assert_eq!(changed.outputs, coinbase.outputs);
        assert_eq!(changed.payload[..16], coinbase.payload[..16]);
        assert_eq!(&changed.payload[16..19], &[1, 0, 32]);
        assert_eq!(&changed.payload[19..51], address_a.payload.as_slice());
        assert_eq!(&coinbase.payload[19..51], address_b.payload.as_slice());
        assert_eq!(changed.payload[51..], coinbase.payload[51..]);
        assert!(modified.header.timestamp >= reward_work.header.timestamp);
        assert_ne!(modified.hash(), reward_work.hash());
        let mut header = (*reward_work.header).clone();
        header.timestamp = modified.header.timestamp;
        header.hash_merkle_root = calc_hash_merkle_root(modified.transactions.iter());
        header.finalize();
        assert_eq!(modified.hash(), header.hash, "only timestamp and the transaction Merkle root may change");
        assert_eq!(modified.header.utxo_commitment, reward_work.header.utxo_commitment);
        assert_eq!(api.get_block_template(&payout_b, "", "").await.unwrap().hash(), reward_work.hash());
    }

    let producing_hash = submit_local_pow(&api, &reward_work).await;
    let addresses = [address_a, address_b];
    let initial_rewards = [(outpoint, &addresses[0])];
    let initial = reward_checkpoint(&client, &addresses, producing_hash, &initial_rewards).await;
    let accepted = &initial.1[0];
    assert_eq!(accepted.block_daa_score, initial.0);
    assert_eq!(accepted.amount, expected_amount);
    assert_eq!(accepted.script_public_key, output.script_public_key);
    assert!(accepted.is_coinbase);
    assert!(accepted.block_daa_score > reward_work.header.daa_score);
    let eligible_at = accepted.block_daa_score.checked_add(params.coinbase_maturity()).unwrap();
    assert!(accepted.block_daa_score < eligible_at, "fresh reward must be immature at this view");
    eprintln!(
        "H3 covered reward: source {source_hash}, producing {producing_hash}, outpoint {outpoint:?}, amount {expected_amount}, entry DAA {}, containing DAA {}, eligible at {eligible_at}; H4 spend and ASIC G5 not run",
        accepted.block_daa_score, reward_work.header.daa_score
    );

    // A consumer's reward RPC is checked against the independently expected
    // amount and producing block, not used as the source of those values.
    let attributed = client.get_block_reward_info(source_hash).await.unwrap();
    assert_eq!(attributed.block_color, RpcBlockColor::Blue);
    assert_eq!(attributed.merging_chain_block_hash, Some(producing_hash));
    assert_eq!(attributed.reward_amount, Some(expected_amount));

    // The earlier reopen was an empty chain. Reopen the funded directory with
    // no peers and require the same exact outpoint before any network catch-up.
    client.disconnect().await.unwrap();
    node = node.reopen(32);
    let client = node.start().await;
    assert_eq!(node.args.read().appdir.as_deref(), Some(directory.as_str()));
    client.get_server_info().await.unwrap().verify_pq_identity(expected.chain_id, expected.genesis_hash).unwrap();
    assert!(client.get_connected_peer_info().await.unwrap().peer_info.is_empty());
    assert_eq!(reward_checkpoint(&client, &addresses, producing_hash, &initial_rewards).await, initial);
    assert_eq!(template_after_reconnect(&api, &payout_b).await.header.direct_parents(), &[producing_hash]);

    // Fresh independent nodes must converge to the same compact reward and
    // accepting score, with explicit loopback peers and no mining meanwhile.
    let peer = format!("127.0.0.1:{}", node.p2p_port);
    let mut node2 = Daemon::new_random_with_args(args.clone(), 10);
    let mut node3 = Daemon::new_random_with_args(args.clone(), 10);
    assert_ne!(node2.args.read().appdir, node.args.read().appdir);
    assert_ne!(node3.args.read().appdir, node.args.read().appdir);
    assert_ne!(node3.args.read().appdir, node2.args.read().appdir);
    let client2 = node2.start().await;
    let client3 = node3.start().await;
    for other in [&client2, &client3] {
        let info = other.get_server_info().await.unwrap();
        info.verify_pq_identity(expected.chain_id, expected.genesis_hash).unwrap();
        assert!(info.has_utxo_index);
        assert!(other.get_utxos_by_addresses(addresses.to_vec()).await.unwrap().is_empty());
        other.add_peer(peer.clone().try_into().unwrap(), false).await.unwrap();
    }
    for other in [&client2, &client3] {
        assert_eq!(reward_checkpoint(other, &addresses, producing_hash, &initial_rewards).await, initial);
    }

    // Partition node 3 by stopping its existing daemon. Advance the other
    // nodes with a real third block, paying B for the previous blue block.
    let directory3 = node3.args.read().appdir.clone();
    client3.disconnect().await.unwrap();
    drop(client3);
    node3.shutdown();
    let advance_work = api.get_block_template(&payout_b, "", "").await.unwrap();
    assert_eq!(advance_work.header.direct_parents(), &[producing_hash]);
    assert_eq!(advance_work.transactions.len(), 1);
    let next_coinbase = &advance_work.transactions[0];
    assert_eq!(next_coinbase.outputs.len(), 1);
    let next_output = &next_coinbase.outputs[0];
    assert_eq!(next_output.value, expected_amount);
    assert_eq!(next_output.script_public_key.version(), 1);
    assert_eq!(next_output.script_public_key.script(), &[8; 32]);
    let next_outpoint = RpcTransactionOutpoint { transaction_id: next_coinbase.id(), index: 0 };
    assert_ne!(next_outpoint, outpoint);
    let advanced_hash = submit_local_pow(&api, &advance_work).await;
    let advanced_rewards = [(outpoint, &addresses[0]), (next_outpoint, &addresses[1])];
    let advanced = reward_checkpoint(&client, &addresses, advanced_hash, &advanced_rewards).await;
    assert!(advanced.0 > initial.0);
    assert_eq!(advanced.1[0], *accepted, "prior reward must not be recreated at a new entry score");
    assert_eq!(advanced.1[1].amount, expected_amount);
    assert_eq!(advanced.1[1].script_public_key, next_output.script_public_key);
    assert!(advanced.1[1].is_coinbase);
    assert_eq!(advanced.1[1].block_daa_score, advanced.0);
    assert!(advanced.0 > advance_work.header.daa_score);
    assert_eq!(reward_checkpoint(&client2, &addresses, advanced_hash, &advanced_rewards).await, advanced);

    // Reopen exactly the old directory while still isolated. Its old UTXO
    // view must survive; only an explicit reconnect may advance the view.
    node3 = node3.reopen(10);
    assert_eq!(node3.args.read().appdir, directory3);
    let client3 = node3.start().await;
    client3.get_server_info().await.unwrap().verify_pq_identity(expected.chain_id, expected.genesis_hash).unwrap();
    assert!(client3.get_connected_peer_info().await.unwrap().peer_info.is_empty());
    assert_eq!(reward_checkpoint(&client3, &addresses, producing_hash, &initial_rewards).await, initial);
    client3.add_peer(peer.try_into().unwrap(), false).await.unwrap();
    assert_eq!(reward_checkpoint(&client3, &addresses, advanced_hash, &advanced_rewards).await, advanced);
    eprintln!("software-only PQ partition recovered: old {outpoint:?}, new {next_outpoint:?}, sink {advanced_hash}");

    // Current UTXOs and the historical selected-chain cursor are distinct.
    // The advanced tip's own reward is present in the virtual UTXO set, but
    // its coinbase will enter selected-chain acceptance history one block later.
    for observer in [&client, &client2, &client3] {
        let view = observer.get_block_dag_info().await.unwrap();
        assert_eq!(view.sink, advanced_hash);
        let history = observer.get_virtual_chain_from_block(producing_hash, true, None).await.unwrap();
        assert!(history.removed_chain_block_hashes.is_empty());
        assert_eq!(history.added_chain_block_hashes, vec![advanced_hash]);
        assert_eq!(history.accepted_transaction_ids.len(), 1);
        let accepted_in_block = &history.accepted_transaction_ids[0];
        assert_eq!(accepted_in_block.accepting_block_hash, advanced_hash);
        assert!(accepted_in_block.accepted_transaction_ids.contains(&outpoint.transaction_id));
        assert!(!accepted_in_block.accepted_transaction_ids.contains(&next_outpoint.transaction_id));

        // An unavailable checkpoint must be rejected, not returned as an
        // apparently complete empty history. This is a missing-hash fixture,
        // not a claim to have produced a pruned historical range.
        let missing = Hash::from_bytes([0xA5; 32]);
        assert!(observer.get_block(missing, true).await.is_err());
        assert!(observer.get_virtual_chain_from_block(missing, true, None).await.is_err());
        eprintln!(
            "PQ history scope: pruning point {}, checkpoint {advanced_hash}; missing checkpoint rejected",
            view.pruning_point_hash
        );
    }
    let balances = api.get_balances_by_addresses(&[payout.clone(), payout_b.clone()]).await.unwrap();
    assert_eq!(balances.len(), 2);
    assert!(balances.contains(&(payout.clone(), expected_amount)));
    assert!(balances.contains(&(payout_b.clone(), expected_amount)));

    client2.disconnect().await.unwrap();
    client3.disconnect().await.unwrap();
    node2.shutdown();
    node3.shutdown();
    drop(node2);
    drop(node3);
    let mut replacement_args = node.args.read().clone();
    replacement_args.pq_devnet = false;
    replacement_args.pq_testnet_3 = false;
    replacement_args.simnet = true;
    client.disconnect().await.unwrap();
    drop(client);
    let capture_rpc_port = node.rpc_port;
    let old_core = Arc::downgrade(&node.core);
    let mut restored_node = node.with_stopped_directory(|stopped_directory| {
        assert!(old_core.upgrade().is_none(), "H3 snapshot must not retain the old daemon core");
        assert_eq!(stopped_directory, Path::new(&directory));
        let snapshot_source = if let Ok(artifact_dir) = std::env::var("QASPA_H3_ARTIFACT_DIR") {
            let artifact_dir = Path::new(&artifact_dir);
            let node_data_dir = artifact_dir.join("node-data");
            fs::create_dir_all(artifact_dir).expect("create H3 artifact directory");
            // Never merge a new capture into a stale artifact directory.
            fs::create_dir(&node_data_dir).expect("H3 node-data must be a fresh directory");
            copy_h3_node_data(stopped_directory, &node_data_dir).expect("preserve the H3 node data directory");
            let mut h3_receipt = serde_json::json!({
                "schema": "qaspa.mining.h3-node.v1",
                "network": profile.name(),
                "chain_id": expected.chain_id.to_string(),
                "genesis_hash": expected.genesis_hash.to_string(),
                "node_rpc_endpoint_at_capture": format!("127.0.0.1:{capture_rpc_port}"),
                "node_version_artifact": "../kaspad-version.txt",
                "node_data_directory": "node-data",
                "wallet": {
                    "payout_address": payout,
                    "batch_id": 0,
                    "batch_digest": batch_digest,
                    "backup_sha256": backup_sha256,
                    "wallet_source_commit": wallet_source
                },
                "reward": {
                    "source_block_hash": source_hash.to_string(),
                    "coinbase_producing_block_hash": producing_hash.to_string(),
                    "accepting_block_hash": advanced_hash.to_string(),
                    "transaction_id": outpoint.transaction_id.to_string(),
                    "output_index": outpoint.index,
                    "amount_sompi": accepted.amount.to_string(),
                    "is_coinbase": accepted.is_coinbase,
                    "script_version": accepted.script_public_key.version(),
                    "script_hex": hex::encode(accepted.script_public_key.script()),
                    "entry_daa_score": accepted.block_daa_score.to_string(),
                    "containing_header_daa_score": reward_work.header.daa_score.to_string(),
                    "initial_virtual_daa_score": initial.0.to_string(),
                    "accepting_virtual_daa_score": advanced.0.to_string(),
                    "coinbase_maturity_daa_blocks": params.coinbase_maturity().to_string(),
                    "maturity_daa_score": eligible_at.to_string()
                },
                "qualification": "real kHeavyHash and production bridge submission; accepted UTXO index, persistence and three-node convergence verified; no H4 spend or physical ASIC G5 claim"
            });
            if profile == PqProfile::Testnet3 {
                h3_receipt["admission_version"] = profile.admission_version().into();
                h3_receipt["suite"] = profile.payment_suite().suite_byte().into();
            }
            fs::write(artifact_dir.join("h3-receipt.json"), serde_json::to_vec_pretty(&h3_receipt).unwrap())
                .expect("write H3 receipt");
            eprintln!("H3_NODE_DATA_DIR {}", node_data_dir.display());
            eprintln!("H3_RECEIPT {}", artifact_dir.join("h3-receipt.json").display());
            node_data_dir
        } else {
            stopped_directory.to_path_buf()
        };
        // Open only a disposable copy of the exported data, not the original.
        // This also exercises snapshot restore when the test runs outside CI.
        Daemon::new_random_with_prepared_directory(args, 32, |destination| {
            copy_h3_node_data(&snapshot_source, destination).expect("restore retained H3 snapshot into fresh appdir");
        })
    });
    assert_ne!(restored_node.args.read().appdir.as_deref(), Some(directory.as_str()));
    let restored_client = restored_node.start().await;
    let restored_info = restored_client.get_server_info().await.unwrap();
    restored_info.verify_pq_identity(expected.chain_id, expected.genesis_hash).unwrap();
    assert!(restored_info.has_utxo_index);
    assert!(restored_client.get_connected_peer_info().await.unwrap().peer_info.is_empty());
    assert_eq!(reward_checkpoint(&restored_client, &addresses, advanced_hash, &advanced_rewards).await, advanced);
    let restored_history = restored_client.get_virtual_chain_from_block(producing_hash, true, None).await.unwrap();
    assert!(restored_history.removed_chain_block_hashes.is_empty());
    assert_eq!(restored_history.added_chain_block_hashes, vec![advanced_hash]);
    assert_eq!(restored_history.accepted_transaction_ids.len(), 1);
    let restored_acceptance = &restored_history.accepted_transaction_ids[0];
    assert_eq!(restored_acceptance.accepting_block_hash, advanced_hash);
    assert!(restored_acceptance.accepted_transaction_ids.contains(&outpoint.transaction_id));
    assert!(!restored_acceptance.accepted_transaction_ids.contains(&next_outpoint.transaction_id));
    restored_client.disconnect().await.unwrap();
    drop(restored_client);
    restored_node.shutdown();
    drop(restored_node);
    eprintln!("H3_SNAPSHOT_REOPEN PASS: isolated copy restored exact indexed reward and acceptance checkpoint");
    eprintln!(
        "H3 PASS: H2-covered payout reward persisted and converged across three independent nodes; H4 spend and physical ASIC G5 not run"
    );
    // Reuse the exact port on a new directory with a different immutable chain.
    let mut replacement = Daemon::with_manager(Arc::new(ClientManager::new(replacement_args)), 32);
    let replacement_client = replacement.start().await;
    assert!(replacement_client.get_server_info().await.unwrap().pq_chain_id.is_none());
    // The old disconnected stream can fail first; a second attempt must reach
    // the identity gate on the replacement, never a protected RPC operation.
    let _ = api.get_block_template(&payout, "", "").await;
    identity_rejection(api.get_block_template(&payout, "", "").await);
    identity_rejection(api.get_balances_by_addresses(std::slice::from_ref(&payout)).await);
    // Refused before sending: the share handler must release it for a fresh
    // submission, never park it as a possibly accepted block.
    let refused = api.submit_block(old_work).await.expect_err("old work must not reach the replacement");
    assert!(refused.to_string().starts_with(kaspa_stratum_bridge::kaspaapi::BLOCK_NOT_SENT), "unexpected rejection: {refused:#}");
    identity_rejection::<()>(Err(refused));
    assert_eq!(replacement_client.get_block_dag_info().await.unwrap().sink, SIMNET_PARAMS.genesis.hash);

    shutdown.send(true).unwrap();
    assert!(
        tokio::time::timeout(Duration::from_secs(1), api.get_block_template(&payout, "", "")).await.unwrap().is_err(),
        "shutdown must make protected operations unavailable"
    );
    replacement_client.disconnect().await.unwrap();
    replacement.shutdown();
    eprintln!("profile binding: clean node, persisted reopen, trusted reconnect and wrong-endpoint rejection passed");
}

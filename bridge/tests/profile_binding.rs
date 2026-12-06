//! Profile qualification through real local daemons and the production bridge API.
//! The disposable receiver supports a software-only real-PoW block smoke; it is not covered H3 or an ASIC test.

use kaspa_addresses::{Address, Prefix, Version};
use kaspa_consensus_core::{
    block::Block,
    config::params::{SIMNET_PARAMS, pq_devnet_params},
};
use kaspa_hashes::Hash;
use kaspa_rpc_core::api::rpc::RpcApi;
use kaspa_stratum_bridge::{app_config::ExpectedPqIdentity, kaspaapi::KaspaApi};
use kaspa_testing_integration::common::daemon::{ClientManager, Daemon};
use kaspad_lib::args::Args;
use std::{sync::Arc, time::Duration};
use tokio::sync::watch;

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

fn identity_rejection<T>(result: anyhow::Result<T>) {
    let error = result.err().expect("an untrusted PQ identity must be rejected");
    assert!(error.to_string().contains("PQ node identity"), "unexpected rejection: {error:#}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pq_profile_bridge_reopen_and_replacement() {
    tokio::time::timeout(Duration::from_secs(90), run_profile_binding()).await.expect("profile-binding scenario timed out");
}

async fn run_profile_binding() {
    kaspa_alloc::init_allocator_with_default_settings();
    kaspa_core::log::try_init_logger("warn");
    let params = pq_devnet_params();
    assert!(!params.skip_proof_of_work);
    let expected = ExpectedPqIdentity { chain_id: Hash::from_bytes(params.pq_chain_id.unwrap()), genesis_hash: params.genesis.hash };
    eprintln!("compiled PQ profile: chain_id={}, genesis_hash={}, payment_version=1", expected.chain_id, expected.genesis_hash);
    let args = Args {
        pq_devnet: true,
        utxoindex: true,
        unsafe_rpc: true,
        enable_unsynced_mining: true,
        disable_upnp: true,
        disable_dns_seeding: true,
        outbound_target: 0,
        ..Default::default()
    };
    let mut node = Daemon::new_random_with_args(args, 32);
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
    let payout = Address::try_new(Prefix::PqDevnet, Version::PubKeyMLDSAHash, &[7; 32]).unwrap().to_string();
    let original = api.get_block_template(&payout, "", "").await.unwrap();
    assert_eq!(original.header.direct_parents(), &[params.genesis.hash]);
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

    // Software-only P2-05 smoke: solve the *real* kHeavyHash target on the
    // disposable PQ profile and submit using the production bridge API.
    // This is not H3: the destination has no H2 covered key/backup.
    let pow = kaspa_pow::State::new(&old_work.header);
    let solved_nonce = (0..100_000u64)
        .find(|nonce| pow.check_pow(*nonce).0)
        .expect("local PQ profile must yield real PoW within the bounded nonce search");
    let mut header = (*old_work.header).clone();
    header.nonce = solved_nonce;
    header.finalize(); // Keep the cached hash consistent with the modified header.
    let accepted_hash = header.hash;
    let solved_block = Block::from_arcs(Arc::new(header), old_work.transactions.clone());
    let response = api.submit_block(solved_block).await.expect("real PQ block submit via verified bridge");
    assert!(response.report.is_success(), "node rejected actual kHeavyHash solution: {:?}", response.report);
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let dag = client.get_block_dag_info().await.expect("query authoritative DAG tips");
            if dag.tip_hashes.contains(&accepted_hash) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .expect("accepted local PoW block did not reach the node DAG");
    eprintln!("software-only PQ PoW: accepted block {accepted_hash}, nonce {solved_nonce}; NOT H3/ASIC");

    let mut replacement_args = node.args.read().clone();
    replacement_args.pq_devnet = false;
    replacement_args.simnet = true;
    client.disconnect().await.unwrap();
    node.shutdown();
    drop(node);
    // Reuse the exact port on a new directory with a different immutable chain.
    let mut replacement = Daemon::with_manager(Arc::new(ClientManager::new(replacement_args)), 32);
    let replacement_client = replacement.start().await;
    assert!(replacement_client.get_server_info().await.unwrap().pq_chain_id.is_none());
    // The old disconnected stream can fail first; a second attempt must reach
    // the identity gate on the replacement, never a protected RPC operation.
    let _ = api.get_block_template(&payout, "", "").await;
    identity_rejection(api.get_block_template(&payout, "", "").await);
    identity_rejection(api.get_balances_by_addresses(std::slice::from_ref(&payout)).await);
    identity_rejection(api.submit_block(old_work).await);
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

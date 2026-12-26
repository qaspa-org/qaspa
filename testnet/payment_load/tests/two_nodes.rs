//! The whole load on two connected Devnet nodes with real proof of work. Signing needs Linux x86_64.
#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use kaspa_addresses::Address;
use kaspa_consensus_core::{config::params::PqProfile, header::Header};
use kaspa_grpc_client::GrpcClient;
use kaspa_mldsa::PaymentKey;
use kaspa_rpc_core::api::rpc::RpcApi;
use kaspa_testing_integration::common::daemon::Daemon;
use kaspad_lib::args::Args;
use payment_load::{Settings, coins_needed, key, run};
use std::time::Duration;
use tokio::{
    sync::watch,
    time::{sleep, timeout},
};

const PROFILE: PqProfile = PqProfile::Devnet1;

async fn mine(client: &GrpcClient, payout: &Address) {
    let mut block = client.get_block_template(payout.clone(), vec![]).await.unwrap().block;
    let state = kaspa_pow::State::new(&Header::try_from(&block.header).unwrap());
    block.header.nonce = (0..1_000_000).find(|nonce| state.check_pow(*nonce).0).expect("the Devnet target is easy");
    let report = client.submit_block(block, false).await.unwrap().report;
    assert!(report.is_success(), "{report:?}");
}

fn settings(nodes: &[&Daemon], recipient: &Address, payments: usize) -> Settings {
    Settings {
        profile: PROFILE,
        nodes: nodes.iter().map(|node| format!("grpc://127.0.0.1:{}", node.rpc_port)).collect(),
        recipient: recipient.clone(),
        payments,
        rate: 5,
        max_pending: 100,
        drain: Duration::from_secs(30),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn every_payment_is_accounted_for_on_both_nodes() {
    let mut scenario = Box::pin(scenario());
    assert!(timeout(Duration::from_secs(240), scenario.as_mut()).await.is_ok(), "the load exceeded its time budget");
}

async fn scenario() {
    kaspa_alloc::init_allocator_with_default_settings();
    let args = Args {
        pq_devnet: true,
        utxoindex: true,
        unsafe_rpc: true,
        enable_unsynced_mining: true,
        disable_dns_seeding: true,
        disable_upnp: true,
        outbound_target: 0,
        block_template_cache_lifetime: Some(0),
        ram_scale: 0.25,
        ..Default::default()
    };
    let mut first = Daemon::new_random_with_args(args.clone(), 32);
    let mut second = Daemon::new_random_with_args(args, 32);
    let (client, miner) = (first.start().await, second.start().await);
    miner.add_peer(format!("127.0.0.1:{}", first.p2p_port).try_into().unwrap(), false).await.unwrap();

    let seed = PaymentKey::generate().unwrap();
    let again = || PaymentKey::from_seed(seed.seed()).unwrap();
    let payer = key::address(PROFILE, &seed).unwrap();
    let recipient = key::address(PROFILE, &PaymentKey::generate().unwrap()).unwrap();

    const PAYMENTS: usize = 20;
    let rewards = coins_needed(PAYMENTS) as u64 + PROFILE.params().coinbase_maturity() + 5;
    for _ in 0..rewards {
        mine(&miner, &payer).await;
        sleep(Duration::from_millis(20)).await;
    }
    while !client.get_server_info().await.unwrap().is_synced || client.get_block_dag_info().await.unwrap().virtual_daa_score < rewards
    {
        sleep(Duration::from_millis(100)).await;
    }

    let (_stop, stopped) = watch::channel(false);
    let error = run(settings(&[&first, &second], &recipient, 1000), again(), stopped.clone()).await.err().expect("too few coins");
    assert!(error.to_string().contains("spendable coins"), "{error:#}");

    // Rewards of the blocks below go elsewhere, so only the payments change the payer's coins.
    let elsewhere = key::address(PROFILE, &PaymentKey::generate().unwrap()).unwrap();
    let mining = tokio::spawn(async move {
        loop {
            mine(&miner, &elsewhere).await;
            sleep(Duration::from_millis(100)).await;
        }
    });
    let outcome = run(settings(&[&first, &second], &recipient, PAYMENTS), again(), stopped).await.unwrap();
    let report = &outcome.report;
    assert!(outcome.passed, "{report:#}");
    assert_eq!(report["payments"]["accepted_on_every_node"], PAYMENTS);
    assert!(report["nodes"].as_array().unwrap().iter().all(|node| node["chain_read_complete"] == true), "{report:#}");
    assert_eq!(outcome.payments_csv.lines().count(), PAYMENTS + 1);

    // A stop before the end is reported and is not a pass, but the payments already sent are followed.
    let (stop, stopped) = watch::channel(false);
    let early = settings(&[&first, &second], &recipient, 4);
    for _ in 0..200 {
        // Change of the first run becomes spendable after 100 blocks.
        if client.get_block_dag_info().await.unwrap().virtual_daa_score > rewards + 160 {
            break;
        }
        sleep(Duration::from_millis(200)).await;
    }
    let stopper = tokio::spawn(async move {
        sleep(Duration::from_millis(500)).await;
        stop.send(true).unwrap();
        sleep(Duration::from_secs(60)).await;
    });
    match run(Settings { rate: 1, ..early }, again(), stopped).await {
        Ok(outcome) => {
            let payments = &outcome.report["payments"];
            assert!(!outcome.passed && outcome.report["stopped_early"].is_string(), "{:#}", outcome.report);
            assert!(payments["sent"].as_u64().unwrap() < 4 && payments["sent"] == payments["accepted_on_every_node"], "{payments:#}");
        }
        Err(error) => assert!(error.to_string().contains("stopped before"), "{error:#}"),
    }
    stopper.abort();
    mining.abort();
    let _ = mining.await;
    client.disconnect().await.unwrap();
    drop((first, second));
}

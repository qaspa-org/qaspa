use crate::common::{
    client::ListeningClient,
    client_notify::ChannelNotify,
    daemon::Daemon,
    utils::{fetch_spendable_utxos, generate_tx, mine_block, wait_for},
};
use kaspa_addresses::Address;
use kaspa_alloc::init_allocator_with_default_settings;
use kaspa_consensus::params::SIMNET_PARAMS;
use kaspa_consensus_core::header::Header;
use kaspa_consensusmanager::ConsensusManager;
use kaspa_core::{task::runtime::AsyncRuntime, trace};
use kaspa_grpc_client::GrpcClient;
use kaspa_hashes::Hash;
use kaspa_notify::scope::{BlockAddedScope, UtxosChangedScope, VirtualDaaScoreChangedScope};
use kaspa_rpc_core::{Notification, RpcTransactionId, api::rpc::RpcApi};
use kaspa_txscript::pay_to_address_script;
use kaspad_lib::args::Args;
use rand::thread_rng;
use std::{sync::Arc, time::Duration};

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn daemon_sanity_test() {
    init_allocator_with_default_settings();
    kaspa_core::log::try_init_logger("INFO");

    // let total_fd_limit =  kaspa_utils::fd_budget::get_limit() / 2 - 128;
    let total_fd_limit = 10;
    let mut kaspad1 = Daemon::new_random(total_fd_limit);
    let rpc_client1 = kaspad1.start().await;
    assert!(rpc_client1.handle_message_id() && rpc_client1.handle_stop_notify(), "the client failed to collect server features");

    let mut kaspad2 = Daemon::new_random(total_fd_limit);
    let rpc_client2 = kaspad2.start().await;
    assert!(rpc_client2.handle_message_id() && rpc_client2.handle_stop_notify(), "the client failed to collect server features");

    tokio::time::sleep(Duration::from_secs(1)).await;
    rpc_client1.disconnect().await.unwrap();
    drop(rpc_client1);
    kaspad1.shutdown();

    rpc_client2.disconnect().await.unwrap();
    drop(rpc_client2);
    kaspad2.shutdown();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn daemon_mining_test() {
    init_allocator_with_default_settings();
    kaspa_core::log::try_init_logger("INFO");

    let args = Args {
        simnet: true,
        unsafe_rpc: true,
        enable_unsynced_mining: true,
        disable_upnp: true, // UPnP registration might take some time and is not needed for this test
        ..Default::default()
    };
    // let total_fd_limit = kaspa_utils::fd_budget::get_limit() / 2 - 128;
    let total_fd_limit = 10;

    let mut kaspad1 = Daemon::new_random_with_args(args.clone(), total_fd_limit);
    let mut kaspad2 = Daemon::new_random_with_args(args, total_fd_limit);
    let rpc_client1 = kaspad1.start().await;
    let rpc_client2 = kaspad2.start().await;

    rpc_client2.add_peer(format!("127.0.0.1:{}", kaspad1.p2p_port).try_into().unwrap(), true).await.unwrap();
    tokio::time::sleep(Duration::from_secs(1)).await; // Let it connect
    assert_eq!(rpc_client2.get_connected_peer_info().await.unwrap().peer_info.len(), 1);

    let (sender, event_receiver) = async_channel::unbounded();
    rpc_client1.start(Some(Arc::new(ChannelNotify::new(sender)))).await;
    rpc_client1.start_notify(Default::default(), VirtualDaaScoreChangedScope {}.into()).await.unwrap();

    // Mine 10 blocks to daemon #1
    let mut last_block_hash = None;
    for i in 0..10 {
        let template = rpc_client1
            .get_block_template(Address::new(kaspad1.network.into(), kaspa_addresses::Version::PubKey, &[0; 32]), vec![])
            .await
            .unwrap();
        let header: Header = (&template.block.header).try_into().unwrap();
        last_block_hash = Some(header.hash);
        rpc_client1.submit_block(template.block, false).await.unwrap();

        while let Ok(notification) = match tokio::time::timeout(Duration::from_secs(1), event_receiver.recv()).await {
            Ok(res) => res,
            Err(elapsed) => panic!("expected virtual event before {}", elapsed),
        } {
            match notification {
                Notification::VirtualDaaScoreChanged(msg) if msg.virtual_daa_score == i + 1 => {
                    break;
                }
                Notification::VirtualDaaScoreChanged(msg) if msg.virtual_daa_score > i + 1 => {
                    panic!("DAA score too high for number of submitted blocks")
                }
                Notification::VirtualDaaScoreChanged(_) => {}
                _ => panic!("expected only DAA score notifications"),
            }
        }
    }

    tokio::time::sleep(Duration::from_secs(1)).await;
    // Expect the blocks to be relayed to daemon #2
    let dag_info = rpc_client2.get_block_dag_info().await.unwrap();
    assert_eq!(dag_info.block_count, 10);
    assert_eq!(dag_info.sink, last_block_hash.unwrap());

    // Check that acceptance data contains the expected coinbase tx ids
    let vc = rpc_client2
        .get_virtual_chain_from_block(
            kaspa_consensus::params::SIMNET_GENESIS.hash, //
            true,
            None,
        )
        .await
        .unwrap();
    assert_eq!(vc.removed_chain_block_hashes.len(), 0);
    assert_eq!(vc.added_chain_block_hashes.len(), 10);
    assert_eq!(vc.accepted_transaction_ids.len(), 10);
    for accepted_txs_pair in vc.accepted_transaction_ids {
        assert_eq!(accepted_txs_pair.accepted_transaction_ids.len(), 1);
    }
}

/// Local legacy/simnet persistence and peer regression, not B/H3 funding:
/// inherited simnet skips proof of work and this payout is classical. No spend,
/// policy override, maturity/restore or immutable B identity is qualified here.
#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn daemon_local_three_node_reopen_test() {
    use kaspa_consensus_core::tx::Transaction;
    use kaspa_rpc_core::{RpcHash, RpcTransactionOutpoint, RpcUtxoEntry};
    use std::collections::HashMap;

    type Ledger = HashMap<RpcTransactionOutpoint, RpcUtxoEntry>;

    async fn checkpoint(client: &GrpcClient, address: &Address, sink: RpcHash, expected: &Ledger, label: &str) {
        let mut last_view = None;
        let mut last_entries = Ledger::new();
        tokio::time::timeout(Duration::from_secs(20), async {
            loop {
                let view = client.get_block_dag_info().await.unwrap();
                let entries = client.get_utxos_by_addresses(vec![address.clone()]).await.unwrap();
                let mut actual = Ledger::new();
                for entry in entries {
                    assert_eq!(entry.address.as_ref(), Some(address));
                    assert!(actual.insert(entry.outpoint, entry.utxo_entry).is_none(), "duplicate indexed outpoint");
                }
                let after = client.get_block_dag_info().await.unwrap();
                let stable = view.sink == sink && after.sink == sink && view.virtual_daa_score == after.virtual_daa_score;
                if stable && actual == *expected {
                    eprintln!("{label}: sink {sink}, virtual DAA {}, accepted ledger {actual:?}", after.virtual_daa_score);
                    return;
                }
                last_view = Some(after);
                last_entries = actual;
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        })
        .await
        .unwrap_or_else(|_| {
            panic!("{label}: expected sink {sink}, ledger {expected:?}; last view {last_view:?}, indexed entries {last_entries:?}")
        });
    }

    async fn mine_rewards(client: &GrpcClient, address: &Address, count: usize, ledger: &mut Ledger) -> RpcHash {
        let script = pay_to_address_script(address).unwrap();
        let mut sink = None;
        for _ in 0..count {
            let template = client.get_block_template(address.clone(), vec![]).await.unwrap();
            let header: Header = (&template.block.header).try_into().unwrap();
            let coinbase: Transaction = template.block.transactions[0].clone().try_into().unwrap();
            let report = client.submit_block(template.block, false).await.unwrap().report;
            assert!(report.is_success(), "submission of {}: {report:?}", header.hash);
            let mut last_view = None;
            let acceptance_score = tokio::time::timeout(Duration::from_secs(20), async {
                loop {
                    let view = client.get_block_dag_info().await.unwrap();
                    if view.sink == header.hash && view.virtual_daa_score > header.daa_score {
                        return view.virtual_daa_score;
                    }
                    last_view = Some(view);
                    tokio::time::sleep(Duration::from_millis(25)).await;
                }
            })
            .await
            .unwrap_or_else(|_| panic!("submitted block {} did not become virtual sink: {last_view:?}", header.hash));
            // Record the actual accepting virtual context separately from the
            // containing header. Template construction alone never credits funds:
            // checkpoint() requires these exact entries in the authoritative index.
            for (index, output) in coinbase.outputs.iter().enumerate() {
                assert_eq!(output.script_public_key, script);
                assert_eq!(output.value, SIMNET_PARAMS.pre_deflationary_phase_base_subsidy);
                let outpoint = RpcTransactionOutpoint { transaction_id: coinbase.id(), index: index as u32 };
                let entry = RpcUtxoEntry::new(output.value, script.clone(), acceptance_score, true);
                assert!(ledger.insert(outpoint, entry).is_none(), "duplicate constructed reward");
            }
            sink = Some(header.hash);
        }
        sink.expect("the fixture must submit at least one block")
    }

    init_allocator_with_default_settings();
    kaspa_core::log::try_init_logger("INFO");
    let args = Args {
        simnet: true,
        unsafe_rpc: true,
        enable_unsynced_mining: true,
        disable_upnp: true,
        disable_dns_seeding: true,
        outbound_target: 0,
        utxoindex: true,
        block_template_cache_lifetime: Some(0),
        ..Default::default()
    };
    let mut node1 = Daemon::new_random_with_args(args.clone(), 10);
    let mut node2 = Daemon::new_random_with_args(args.clone(), 10);
    let client1 = node1.start().await;
    let client2 = node2.start().await;
    let directory2 = node2.args.read().appdir.clone();
    assert_ne!(node1.args.read().appdir, directory2);
    let peer1 = format!("127.0.0.1:{}", node1.p2p_port);
    client2.add_peer(peer1.clone().try_into().unwrap(), false).await.unwrap();
    let address = Address::new(node1.network.into(), kaspa_addresses::Version::PubKey, &[7; 32]);
    let mut ledger = Ledger::new();
    let initial_sink = mine_rewards(&client1, &address, 4, &mut ledger).await;
    assert!(!ledger.is_empty(), "the indexed checkpoint must contain actual rewards");
    checkpoint(&client1, &address, initial_sink, &ledger, "node 1 initial").await;
    checkpoint(&client2, &address, initial_sink, &ledger, "node 2 relay").await;

    // A late third instance starts with a distinct empty directory and must
    // synchronize actual outpoints, not merely display the same tip.
    let mut node3 = Daemon::new_random_with_args(args, 10);
    assert_ne!(node3.args.read().appdir, directory2);
    assert_ne!(node3.args.read().appdir, node1.args.read().appdir);
    let client3 = node3.start().await;
    assert!(client3.get_utxos_by_addresses(vec![address.clone()]).await.unwrap().is_empty());
    client3.add_peer(peer1.clone().try_into().unwrap(), false).await.unwrap();
    checkpoint(&client3, &address, initial_sink, &ledger, "node 3 fresh sync").await;

    let persisted_ledger = ledger.clone();
    client2.disconnect().await.unwrap();
    drop(client2);
    node2.shutdown();
    let final_sink = mine_rewards(&client1, &address, 3, &mut ledger).await;
    assert!(ledger.len() > persisted_ledger.len());
    checkpoint(&client1, &address, final_sink, &ledger, "node 1 advanced").await;
    checkpoint(&client3, &address, final_sink, &ledger, "node 3 advanced").await;

    node2 = node2.reopen(10);
    assert_eq!(node2.args.read().appdir, directory2);
    let client2 = node2.start().await;
    assert!(client2.get_connected_peer_info().await.unwrap().peer_info.is_empty());
    checkpoint(&client2, &address, initial_sink, &persisted_ledger, "node 2 persisted before reconnect").await;
    client2.add_peer(peer1.try_into().unwrap(), false).await.unwrap();
    checkpoint(&client2, &address, final_sink, &ledger, "node 2 reconnected").await;
    for client in [&client1, &client2, &client3] {
        let info = client.get_server_info().await.unwrap();
        assert!(info.has_utxo_index);
        assert_eq!(info.network_id, node1.network);
        client.disconnect().await.unwrap();
    }
}

/// `cargo test --release --package kaspa-testing-integration --lib -- daemon_integration_tests::daemon_utxos_propagation_test`
#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn daemon_utxos_propagation_test() {
    #[cfg(feature = "heap")]
    let _profiler = dhat::Profiler::builder().file_name("kaspa-testing-integration-heap.json").build();

    kaspa_core::log::try_init_logger(
        "INFO,kaspa_testing_integration=trace,kaspa_notify=debug,kaspa_rpc_core=debug,kaspa_grpc_client=debug",
    );
    let args = Args {
        simnet: true,
        unsafe_rpc: true,
        enable_unsynced_mining: true,
        disable_upnp: true, // UPnP registration might take some time and is not needed for this test
        utxoindex: true,
        ..Default::default()
    };
    let total_fd_limit = 10;

    let coinbase_maturity = SIMNET_PARAMS.coinbase_maturity();
    // Disable stealth-only policy only for the two legacy propagation daemons.
    let legacy_args = Args { disable_stealth_policy_for_tests: true, ..args.clone() };
    let mut kaspad1 = Daemon::new_random_with_args(legacy_args.clone(), total_fd_limit);
    let mut kaspad2 = Daemon::new_random_with_args(legacy_args, total_fd_limit);
    let rpc_client1 = kaspad1.start().await;
    let rpc_client2 = kaspad2.start().await;

    // Construct another daemon while both overrides are live in this process.
    // Its unchanged default must be proven through transaction admission.
    let mut default_policy_daemon = Daemon::new_random_with_args(args, total_fd_limit);
    let default_policy_client = default_policy_daemon.start().await;

    // Let rpc_client1 receive virtual DAA score changed notifications
    let (sender1, event_receiver1) = async_channel::unbounded();
    rpc_client1.start(Some(Arc::new(ChannelNotify::new(sender1)))).await;
    rpc_client1.start_notify(Default::default(), VirtualDaaScoreChangedScope {}.into()).await.unwrap();

    // Connect kaspad2 to kaspad1
    rpc_client2.add_peer(format!("127.0.0.1:{}", kaspad1.p2p_port).try_into().unwrap(), true).await.unwrap();
    let check_client = rpc_client2.clone();
    wait_for(
        50,
        20,
        move || {
            async fn peer_connected(client: GrpcClient) -> bool {
                client.get_connected_peer_info().await.unwrap().peer_info.len() == 1
            }
            Box::pin(peer_connected(check_client.clone()))
        },
        "the nodes did not connect to each other",
    )
    .await;
    default_policy_client.add_peer(format!("127.0.0.1:{}", kaspad1.p2p_port).try_into().unwrap(), false).await.unwrap();

    // Mining key and address
    let (miner_sk, miner_pk) = secp256k1::generate_keypair(&mut thread_rng());
    let miner_address =
        Address::new(kaspad1.network.into(), kaspa_addresses::Version::PubKey, &miner_pk.x_only_public_key().0.serialize());
    let miner_schnorr_key = secp256k1::Keypair::from_secret_key(secp256k1::SECP256K1, &miner_sk);
    let miner_spk = pay_to_address_script(&miner_address).expect("valid address");

    // User key and address
    let (_user_sk, user_pk) = secp256k1::generate_keypair(&mut thread_rng());
    let user_address =
        Address::new(kaspad1.network.into(), kaspa_addresses::Version::PubKey, &user_pk.x_only_public_key().0.serialize());

    // Some dummy non-monitored address
    let blank_address = Address::new(kaspad1.network.into(), kaspa_addresses::Version::PubKey, &[0; 32]);

    // Create a multi-listener RPC client on each node and subscribe to the streams used by mine_block
    // before the long initial mining run: multi-listener subscriptions propagate asynchronously, and the
    // initial run below doubles as their readiness barrier.
    let mut clients = vec![ListeningClient::connect(&kaspad2).await, ListeningClient::connect(&kaspad1).await];
    for x in clients.iter_mut() {
        x.start_notify(BlockAddedScope::default().into()).await.unwrap();
        x.start_notify(VirtualDaaScoreChangedScope {}.into()).await.unwrap();
    }

    // Mine 1000 blocks to daemon #1
    let initial_blocks = coinbase_maturity;
    let mut last_block_hash = None;
    for i in 0..initial_blocks {
        let template = rpc_client1.get_block_template(miner_address.clone(), vec![]).await.unwrap();
        let header: Header = (&template.block.header).try_into().unwrap();
        last_block_hash = Some(header.hash);
        rpc_client1.submit_block(template.block, false).await.unwrap();

        while let Ok(notification) = match tokio::time::timeout(Duration::from_secs(1), event_receiver1.recv()).await {
            Ok(res) => res,
            Err(elapsed) => panic!("expected virtual event before {}", elapsed),
        } {
            match notification {
                Notification::VirtualDaaScoreChanged(msg) if msg.virtual_daa_score == i + 1 => {
                    break;
                }
                Notification::VirtualDaaScoreChanged(msg) if msg.virtual_daa_score > i + 1 => {
                    panic!("DAA score too high for number of submitted blocks")
                }
                Notification::VirtualDaaScoreChanged(_) => {}
                _ => panic!("expected only DAA score notifications"),
            }
        }
    }

    let check_client = rpc_client2.clone();
    wait_for(
        50,
        20,
        move || {
            async fn daa_score_reached(client: GrpcClient) -> bool {
                let virtual_daa_score = client.get_server_info().await.unwrap().virtual_daa_score;
                trace!("Virtual DAA score: {}", virtual_daa_score);
                virtual_daa_score == SIMNET_PARAMS.coinbase_maturity()
            }
            Box::pin(daa_score_reached(check_client.clone()))
        },
        "the nodes did not add and relay all the initial blocks",
    )
    .await;

    // Expect the blocks to be relayed to daemon #2
    let dag_info = rpc_client2.get_block_dag_info().await.unwrap();
    assert_eq!(dag_info.block_count, initial_blocks);
    assert_eq!(dag_info.sink, last_block_hash.unwrap());

    // Check that acceptance data contains the expected coinbase tx ids
    let vc = rpc_client2.get_virtual_chain_from_block(kaspa_consensus::params::SIMNET_GENESIS.hash, true, None).await.unwrap();
    assert_eq!(vc.removed_chain_block_hashes.len(), 0);
    assert_eq!(vc.added_chain_block_hashes.len() as u64, initial_blocks);
    assert_eq!(vc.accepted_transaction_ids.len() as u64, initial_blocks);
    for accepted_txs_pair in vc.accepted_transaction_ids {
        assert_eq!(accepted_txs_pair.accepted_transaction_ids.len(), 1);
    }

    // Multi-listener subscriptions propagate asynchronously. Observe the last
    // initial block on each notification stream before mining the tested blocks.
    for client in &clients {
        let block_listener = client.block_added_listener().unwrap();
        let daa_listener = client.virtual_daa_score_changed_listener().unwrap();
        tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                match block_listener.receiver.recv().await.unwrap() {
                    Notification::BlockAdded(msg) if msg.block.header.hash == last_block_hash.unwrap() => break,
                    Notification::BlockAdded(_) => {}
                    _ => panic!("expected only block added notifications"),
                }
            }
            loop {
                match daa_listener.receiver.recv().await.unwrap() {
                    Notification::VirtualDaaScoreChanged(msg) => {
                        assert!(msg.virtual_daa_score <= initial_blocks, "unexpected DAA score before extra blocks");
                        if msg.virtual_daa_score == initial_blocks {
                            break;
                        }
                    }
                    _ => panic!("expected only virtual DAA score notifications"),
                }
            }
        })
        .await
        .expect("initial block notifications did not reach every subscribed client");

        // Consume the remaining warm-up history so the following mine_block calls observe only fresh notifications.
        block_listener.drain();
        daa_listener.drain();
    }

    // Subscribe to address-filtered UTXO notifications only after the initial maturity mining, so the
    // UTXO listener does not accumulate the initial coinbase notifications.
    for x in clients.iter_mut() {
        x.start_notify(UtxosChangedScope::new(vec![miner_address.clone(), user_address.clone()]).into()).await.unwrap();
    }

    // Mine some extra blocks so the latest miner reward is added to its balance and some UTXOs reach maturity
    const EXTRA_BLOCKS: usize = 10;
    for _ in 0..EXTRA_BLOCKS {
        mine_block(blank_address.clone(), &rpc_client1, &clients).await;
    }

    // Check the balance of the miner address
    let miner_balance = rpc_client2.get_balance_by_address(miner_address.clone()).await.unwrap();
    assert_eq!(miner_balance, initial_blocks * SIMNET_PARAMS.pre_deflationary_phase_base_subsidy);
    let miner_balance = rpc_client1.get_balance_by_address(miner_address.clone()).await.unwrap();
    assert_eq!(miner_balance, initial_blocks * SIMNET_PARAMS.pre_deflationary_phase_base_subsidy);

    // Get the miner UTXOs
    let utxos = fetch_spendable_utxos(&rpc_client1, miner_address.clone(), coinbase_maturity, None).await;
    assert_eq!(utxos.len(), EXTRA_BLOCKS - 1);
    for utxo in utxos.iter() {
        assert!(utxo.1.is_coinbase);
        assert_eq!(utxo.1.amount, SIMNET_PARAMS.pre_deflationary_phase_base_subsidy);
        assert_eq!(utxo.1.script_public_key, miner_spk);
    }

    // Drain UTXOs and Virtual DAA score changed notification channels
    clients.iter().for_each(|x| x.utxos_changed_listener().unwrap().drain());
    clients.iter().for_each(|x| x.virtual_daa_score_changed_listener().unwrap().drain());

    // Spend some coins - sending funds from miner address to user address
    // The transaction here is later used to verify utxo return address RPC
    const NUMBER_INPUTS: u64 = 2;
    const NUMBER_OUTPUTS: u64 = 2;
    const TX_AMOUNT: u64 = SIMNET_PARAMS.pre_deflationary_phase_base_subsidy * (NUMBER_INPUTS * 5 - 1) / 5;
    let transaction = generate_tx(miner_schnorr_key, &utxos[0..NUMBER_INPUTS as usize], TX_AMOUNT, NUMBER_OUTPUTS, &user_address);

    // Establish identical confirmed funding before comparing admission policy.
    // The index is asynchronous, so matching the tip alone is not sufficient.
    let funding_sink = rpc_client1.get_sink().await.unwrap().sink;
    let funding_daa_score = rpc_client1.get_server_info().await.unwrap().virtual_daa_score;
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            if default_policy_client.get_sink().await.unwrap().sink == funding_sink
                && default_policy_client.get_server_info().await.unwrap().virtual_daa_score == funding_daa_score
                && let Ok(indexed) = default_policy_client.get_utxos_by_addresses(vec![miner_address.clone()]).await
                && utxos[..NUMBER_INPUTS as usize].iter().all(|(outpoint, entry)| {
                    indexed.iter().any(|actual| {
                        actual.outpoint.transaction_id == outpoint.transaction_id
                            && actual.outpoint.index == outpoint.index
                            && actual.utxo_entry.amount == entry.amount
                            && actual.utxo_entry.script_public_key == entry.script_public_key
                            && actual.utxo_entry.block_daa_score == entry.block_daa_score
                            && actual.utxo_entry.is_coinbase == entry.is_coinbase
                    })
                })
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .expect("default-policy daemon did not synchronize the exact mature funding outputs");

    let rejection = default_policy_client.submit_transaction((&transaction).into(), false).await.unwrap_err();
    assert!(
        rejection.to_string().contains("non-stealth outputs are not allowed under current policy"),
        "default daemon must reject this valid legacy transaction for its stealth-only policy: {rejection}"
    );
    assert!(default_policy_client.get_mempool_entries(true, false).await.unwrap().is_empty());
    // The same signed transaction is admitted by the explicitly overridden daemon.
    rpc_client1.submit_transaction((&transaction).into(), false).await.unwrap();
    default_policy_client.disconnect().await.unwrap();
    drop(default_policy_client);
    default_policy_daemon.shutdown();

    let check_client = rpc_client1.clone();
    let transaction_id = transaction.id();
    wait_for(
        50,
        20,
        move || {
            async fn transaction_in_mempool(client: GrpcClient, transaction_id: RpcTransactionId) -> bool {
                let entry = client.get_mempool_entry(transaction_id, false, false).await;
                entry.is_ok()
            }
            Box::pin(transaction_in_mempool(check_client.clone(), transaction_id))
        },
        "the transaction was not added to the mempool",
    )
    .await;

    mine_block(blank_address.clone(), &rpc_client1, &clients).await;
    let fee_block = rpc_client1.get_sink().await.unwrap().sink;

    // Check UTXOs changed notifications
    for x in clients.iter() {
        let Notification::UtxosChanged(uc) = x.utxos_changed_listener().unwrap().receiver.recv().await.unwrap() else {
            panic!("wrong notification type")
        };
        assert!(uc.removed.iter().all(|x| x.address.is_some() && *x.address.as_ref().unwrap() == miner_address));
        assert!(uc.added.iter().all(|x| x.address.is_some() && *x.address.as_ref().unwrap() == user_address));
        assert_eq!(uc.removed.len() as u64, NUMBER_INPUTS);
        assert_eq!(uc.added.len() as u64, NUMBER_OUTPUTS);
        assert_eq!(
            uc.removed.iter().map(|x| x.utxo_entry.amount).sum::<u64>(),
            SIMNET_PARAMS.pre_deflationary_phase_base_subsidy * NUMBER_INPUTS
        );
        assert_eq!(uc.added.iter().map(|x| x.utxo_entry.amount).sum::<u64>(), TX_AMOUNT);
    }

    // Check the balance of both miner and user addresses
    for x in clients.iter() {
        let miner_balance = x.get_balance_by_address(miner_address.clone()).await.unwrap();
        assert_eq!(miner_balance, (initial_blocks - NUMBER_INPUTS) * SIMNET_PARAMS.pre_deflationary_phase_base_subsidy);

        let user_balance = x.get_balance_by_address(user_address.clone()).await.unwrap();
        assert_eq!(user_balance, TX_AMOUNT);
    }

    // UTXO Return Address Test
    // Mine another block to accept the transactions from the previous block
    // The tx above is sending from miner address to user address
    mine_block(blank_address.clone(), &rpc_client1, &clients).await;
    let reward = rpc_client1.get_block_reward_info(fee_block).await.unwrap();
    let fees = SIMNET_PARAMS.pre_deflationary_phase_base_subsidy * NUMBER_INPUTS - TX_AMOUNT;
    assert_eq!(reward.reward_amount, Some(SIMNET_PARAMS.pre_deflationary_phase_base_subsidy + fees));
    assert_eq!(reward.merging_chain_block_hash, Some(rpc_client1.get_sink().await.unwrap().sink));
    let new_utxos = rpc_client1.get_utxos_by_addresses(vec![user_address]).await.unwrap();
    let new_utxo = new_utxos
        .iter()
        .find(|utxo| utxo.outpoint.transaction_id == transaction.id())
        .expect("Did not find a utxo for the tx we just created but expected to");

    let utxo_return_address = rpc_client1
        .get_utxo_return_address(new_utxo.outpoint.transaction_id, new_utxo.utxo_entry.block_daa_score)
        .await
        .expect("We just created the tx and utxo here");

    assert_eq!(miner_address, utxo_return_address);

    // Terminate multi-listener clients
    for x in clients.iter() {
        x.disconnect().await.unwrap();
        x.join().await.unwrap();
    }
}

// The following test runtime parameters are required for a graceful shutdown of the gRPC server
#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn daemon_cleaning_test() {
    init_allocator_with_default_settings();
    kaspa_core::log::try_init_logger("info,kaspa_grpc_core=trace,kaspa_grpc_server=trace,kaspa_grpc_client=trace,kaspa_core=trace");
    // This test measures gRPC/core shutdown, not external port mapping. Avoid
    // UPnP retries between ephemeral port allocation and the node's bind.
    let args = Args { devnet: true, disable_upnp: true, ..Default::default() };
    let consensus_manager;
    let async_runtime;
    let core;
    {
        let total_fd_limit = 10;
        let mut kaspad1 = Daemon::new_random_with_args(args, total_fd_limit);
        let dyn_consensus_manager = kaspad1.core.find(ConsensusManager::IDENT).unwrap();
        let dyn_async_runtime = kaspad1.core.find(AsyncRuntime::IDENT).unwrap();
        consensus_manager = Arc::downgrade(&Arc::downcast::<ConsensusManager>(dyn_consensus_manager.into_any_arc()).unwrap());
        async_runtime = Arc::downgrade(&Arc::downcast::<AsyncRuntime>(dyn_async_runtime.into_any_arc()).unwrap());
        core = Arc::downgrade(&kaspad1.core);

        let rpc_client1 = kaspad1.start().await;
        rpc_client1.disconnect().await.unwrap();
        drop(rpc_client1);
        kaspad1.shutdown();
    }
    tokio::time::sleep(Duration::from_millis(200)).await;

    assert_eq!(consensus_manager.strong_count(), 0);
    assert_eq!(async_runtime.strong_count(), 0);
    assert_eq!(core.strong_count(), 0);
}

/// Block reward RPC (upstream 770e3e9d) on a real simnet chain: a merged blue block reports the
/// reward paid for it by its merging chain block, and a block not yet merged reports Unknown.
///
/// `cargo test --release --package kaspa-testing-integration --lib -- daemon_integration_tests::daemon_block_reward_info_test`
#[tokio::test]
async fn daemon_block_reward_info_test() {
    use kaspa_consensus::params::{ForkActivation, OverrideParams, Params};
    use kaspa_consensus_core::{network::NetworkType, tx::Transaction};
    use kaspa_rpc_core::RpcBlockColor;
    use kaspa_wrpc_client::{
        KaspaRpcClient, WrpcEncoding,
        client::{ConnectOptions, ConnectStrategy},
    };
    use kaspa_wrpc_server::address::WrpcNetAddress;

    init_allocator_with_default_settings();
    kaspa_core::log::try_init_logger("INFO");

    // A small GHOSTDAG K makes the red-result and selected-parent aggregate
    // observable in this same real-daemon RPC fixture.
    let mut overrides: OverrideParams = Params::from(NetworkType::Simnet).into();
    overrides.crescendo_activation = Some(ForkActivation::never());
    let blockrate = overrides.blockrate.as_mut().expect("simnet overrides include blockrate");
    blockrate.ghostdag_k = 2;
    blockrate.max_block_parents = 10;
    let override_path = std::env::temp_dir().join(format!("qaspa-daemon-block-reward-{}.json", std::process::id()));
    std::fs::write(&override_path, serde_json::to_vec(&overrides).unwrap()).unwrap();

    let args = Args {
        simnet: true,
        unsafe_rpc: true,
        enable_unsynced_mining: true,
        disable_upnp: true,
        block_template_cache_lifetime: Some(0),
        override_params_file: Some(override_path.to_string_lossy().into_owned()),
        ..Default::default()
    };
    let mut kaspad = Daemon::new_random_with_args(args, 10);
    let rpc_client = kaspad.start().await;

    let (sender, event_receiver) = async_channel::unbounded();
    rpc_client.start(Some(Arc::new(ChannelNotify::new(sender)))).await;
    rpc_client.start_notify(Default::default(), VirtualDaaScoreChangedScope {}.into()).await.unwrap();

    // Mine a short chain, one block at a time.
    let miner_address = Address::new(kaspad.network.into(), kaspa_addresses::Version::PubKey, &[7; 32]);
    let mut hashes = vec![];
    for i in 0..3u64 {
        let template = rpc_client.get_block_template(miner_address.clone(), vec![]).await.unwrap();
        let header: Header = (&template.block.header).try_into().unwrap();
        hashes.push(header.hash);
        if i == 0 {
            // The very same coinbase that is valid in this block must never enter the mempool.
            let coinbase = template.block.transactions[0].clone();
            let native: Transaction = coinbase.clone().try_into().unwrap();
            let expected = format!("coinbase transaction {} cannot be added to the mempool", native.id());
            for allow_orphan in [false, true] {
                let error = rpc_client.submit_transaction(coinbase.clone(), allow_orphan).await.unwrap_err();
                assert!(error.to_string().contains(&expected), "{error}");
            }
            let error = rpc_client.submit_transaction_replacement(coinbase).await.unwrap_err();
            assert!(error.to_string().contains(&expected), "{error}");
            assert!(rpc_client.get_mempool_entries(true, false).await.unwrap().is_empty());
        }
        let submitted = rpc_client.submit_block(template.block, false).await.unwrap();
        assert!(submitted.report.is_success());
        loop {
            match tokio::time::timeout(Duration::from_secs(5), event_receiver.recv()).await.expect("virtual DAA event").unwrap() {
                Notification::VirtualDaaScoreChanged(msg) if msg.virtual_daa_score == i + 1 => break,
                _ => {}
            }
        }
    }

    // Block 1 is merged (as blue) by block 2, whose coinbase pays block 1's reward in its first output.
    let merged = rpc_client.get_block_reward_info(hashes[0]).await.unwrap();
    assert_eq!(merged.block_color, RpcBlockColor::Blue);
    assert_eq!(merged.merging_chain_block_hash, Some(hashes[1]));
    let merging_block = rpc_client.get_block(hashes[1], true).await.unwrap();
    let expected_reward = merging_block.transactions[0].outputs[0].value;
    assert!(expected_reward > 0);
    assert_eq!(merged.reward_amount, Some(expected_reward));
    assert!(merged.confirmation_count.is_some());
    assert!(rpc_client.get_current_block_color(hashes[0]).await.unwrap().blue);

    // The sink has not been merged by any chain block yet.
    let unmerged = rpc_client.get_block_reward_info(hashes[2]).await.unwrap();
    assert_eq!(unmerged.block_color, RpcBlockColor::Unknown);
    assert_eq!(unmerged.reward_amount, None);
    assert!(rpc_client.get_current_block_color(hashes[2]).await.is_err());
    assert!(rpc_client.get_block_reward_info(Hash::from_bytes([0xAB; 32])).await.is_err());

    // Build five siblings against the same parent. With K=2, at least one
    // sibling is red. The merger pays that red aggregate to its own miner;
    // a later child verifies the aggregate in the merger's selected-parent reward.
    let before_siblings = rpc_client.get_block_dag_info().await.unwrap().block_count;
    let mut sibling_templates = Vec::with_capacity(5);
    for index in 0..5u8 {
        let template =
            rpc_client.get_block_template(miner_address.clone(), format!("reward-info-red-{index}").into_bytes()).await.unwrap();
        let header: Header = (&template.block.header).try_into().unwrap();
        sibling_templates.push((header.hash, template.block));
    }
    let first_parents = sibling_templates[0].1.header.parents_by_level.clone();
    for (_, block) in sibling_templates.iter().skip(1) {
        assert_eq!(block.header.parents_by_level, first_parents, "competing blocks must share one parent set");
    }
    let sibling_hashes = sibling_templates.iter().map(|(hash, _)| *hash).collect::<Vec<_>>();
    for (_, block) in sibling_templates {
        let submitted = rpc_client.submit_block(block, false).await.unwrap();
        assert!(submitted.report.is_success());
    }

    let expected_sibling_count = before_siblings + sibling_hashes.len() as u64;
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let dag = rpc_client.get_block_dag_info().await.unwrap();
            if dag.block_count >= expected_sibling_count
                && sibling_hashes.iter().all(|hash| dag.tip_hashes.contains(hash))
                && sibling_hashes.iter().all(|hash| dag.virtual_parent_hashes.contains(hash))
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .expect("all competing siblings must be visible as DAG tips");

    let merger_address = Address::new(kaspad.network.into(), kaspa_addresses::Version::PubKey, &[9; 32]);
    let merger_script = pay_to_address_script(&merger_address).unwrap();
    let merger_template = rpc_client.get_block_template(merger_address.clone(), b"reward-info-merger".to_vec()).await.unwrap();
    let merger_header: Header = (&merger_template.block.header).try_into().unwrap();
    let merger_hash = merger_header.hash;
    let submitted = rpc_client.submit_block(merger_template.block, false).await.unwrap();
    assert!(submitted.report.is_success());
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            if rpc_client.get_block_dag_info().await.unwrap().sink == merger_hash {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .expect("the merger must become the selected sink");

    let mut red_count = 0usize;
    let mut blue_count = 0usize;
    let mut reported_reward_total = 0u64;
    for hash in sibling_hashes.iter().copied() {
        let result = rpc_client.get_block_reward_info(hash).await.unwrap();
        assert_eq!(result.merging_chain_block_hash, Some(merger_hash));
        assert!(result.confirmation_count.is_some());
        match &result.block_color {
            RpcBlockColor::Blue => {
                blue_count += 1;
                reported_reward_total = reported_reward_total
                    .checked_add(result.reward_amount.expect("blue blocks expose their reward"))
                    .expect("reward sum must not overflow");
                assert!(rpc_client.get_current_block_color(hash).await.unwrap().blue);
            }
            RpcBlockColor::Red => {
                red_count += 1;
                assert_eq!(result.reward_amount, None, "red blocks do not receive an individual payout");
                assert!(!rpc_client.get_current_block_color(hash).await.unwrap().blue);
            }
            RpcBlockColor::Unknown => panic!("a sibling merged by the selected sink cannot be Unknown"),
        }
    }
    assert!(red_count > 0, "K=2 with five siblings must produce red blocks");
    assert!(blue_count > 0, "the merge set must also contain blue blocks");

    let merger_block = rpc_client.get_block(merger_hash, true).await.unwrap();
    assert_eq!(
        merger_block.transactions[0].outputs.len(),
        blue_count + 1,
        "the merger coinbase must contain one output per blue sibling and one positive red aggregate"
    );
    let red_aggregate = merger_block.transactions[0].outputs.last().unwrap();
    let red_aggregate_value = red_aggregate.value;
    assert!(red_aggregate_value > 0, "the selected-parent red aggregate must be positive in this simnet fixture");
    assert_eq!(
        red_aggregate.script_public_key, merger_script,
        "the merger's red aggregate belongs to the merger miner, not to one of its blue siblings"
    );
    let coinbase_total = merger_block.transactions[0].outputs.iter().map(|output| output.value).sum::<u64>();
    let blue_coinbase_total = coinbase_total.checked_sub(red_aggregate_value).expect("red aggregate is part of the merger coinbase");
    assert_eq!(
        reported_reward_total, blue_coinbase_total,
        "sibling blue reward responses account only for their own outputs; the merger's red aggregate is paid to its own miner"
    );

    // Before a child merges it, the merger itself is still Unknown.
    let merger_unmerged = rpc_client.get_block_reward_info(merger_hash).await.unwrap();
    assert_eq!(merger_unmerged.block_color, RpcBlockColor::Unknown);
    assert_eq!(merger_unmerged.reward_amount, None);
    assert!(rpc_client.get_current_block_color(merger_hash).await.is_err());

    // A child now merges the merger as its selected parent. Its reward response
    // must include both the merger's own blue reward in the child's coinbase and
    // the red aggregate already paid to the merger's miner in the merger coinbase.
    let child_address = Address::new(kaspad.network.into(), kaspa_addresses::Version::PubKey, &[10; 32]);
    let child_template = rpc_client.get_block_template(child_address, b"reward-info-selected-parent-child".to_vec()).await.unwrap();
    let child_header: Header = (&child_template.block.header).try_into().unwrap();
    let child_hash = child_header.hash;
    let submitted = rpc_client.submit_block(child_template.block, false).await.unwrap();
    assert!(submitted.report.is_success());
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            if rpc_client.get_block_dag_info().await.unwrap().sink == child_hash {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .expect("the child must become the selected sink");

    let child_block = rpc_client.get_block(child_hash, true).await.unwrap();
    assert_eq!(child_block.transactions[0].outputs.len(), 1, "the child has only the merger as a blue parent");
    let child_merger_reward = child_block.transactions[0].outputs[0].value;
    assert!(child_merger_reward > 0, "the merger must receive a positive blue reward from its child");
    assert_eq!(child_block.transactions[0].outputs[0].script_public_key, merger_script);

    let expected_merger_reward =
        red_aggregate_value.checked_add(child_merger_reward).expect("selected-parent reward must not overflow");
    let merger_reward = rpc_client.get_block_reward_info(merger_hash).await.unwrap();
    assert_eq!(merger_reward.block_color, RpcBlockColor::Blue);
    assert_eq!(merger_reward.merging_chain_block_hash, Some(child_hash));
    assert!(merger_reward.confirmation_count.is_some());
    assert_eq!(
        merger_reward.reward_amount,
        Some(expected_merger_reward),
        "selected-parent reward must include only its own red aggregate and its actual child-coinbase reward"
    );
    assert!(rpc_client.get_current_block_color(merger_hash).await.unwrap().blue);

    let child_unmerged = rpc_client.get_block_reward_info(child_hash).await.unwrap();
    assert_eq!(child_unmerged.block_color, RpcBlockColor::Unknown);
    assert_eq!(child_unmerged.reward_amount, None);
    assert!(rpc_client.get_current_block_color(child_hash).await.is_err());

    // Refresh sibling responses after extending the selected chain so their
    // confirmation counts are compared across transports at the same sink.
    let mut sibling_results = Vec::with_capacity(sibling_hashes.len());
    for hash in sibling_hashes.iter().copied() {
        let result = rpc_client.get_block_reward_info(hash).await.unwrap();
        assert_eq!(result.merging_chain_block_hash, Some(merger_hash));
        sibling_results.push((hash, result));
    }

    // Confirmation count is relative to the current sink, so refresh the older
    // blue result after extending the chain before comparing transports.
    let merged_current = rpc_client.get_block_reward_info(hashes[0]).await.unwrap();
    assert_eq!(merged_current.block_color, RpcBlockColor::Blue);
    assert_eq!(merged_current.merging_chain_block_hash, Some(hashes[1]));
    assert_eq!(merged_current.reward_amount, merged.reward_amount);

    // Compare all native RPC transports against exactly the same locally mined
    // blocks, using the ports selected by the existing daemon fixture.
    let ports = {
        let args = kaspad.args.read();
        [&args.rpclisten_borsh, &args.rpclisten_json].map(|address| match address.as_ref().unwrap() {
            WrpcNetAddress::Custom(address) => address.normalize(0).port,
            _ => panic!("daemon fixture must use an allocated port"),
        })
    };
    for (encoding, port) in [WrpcEncoding::Borsh, WrpcEncoding::SerdeJson].into_iter().zip(ports) {
        let url = format!("ws://127.0.0.1:{port}");
        let wrpc = KaspaRpcClient::new(encoding, Some(&url), None, Some(kaspad.network), None).unwrap();
        let options = ConnectOptions {
            block_async_connect: true,
            connect_timeout: Some(Duration::from_secs(5)),
            strategy: ConnectStrategy::Fallback,
            ..Default::default()
        };
        tokio::time::timeout(Duration::from_secs(10), wrpc.connect(Some(options))).await.unwrap().unwrap();

        for (hash, expected) in [(hashes[0], &merged_current), (merger_hash, &merger_reward), (child_hash, &child_unmerged)] {
            let actual = wrpc.get_block_reward_info(hash).await.unwrap();
            assert_eq!(actual.header.hash, expected.header.hash);
            assert_eq!(actual.block_color, expected.block_color);
            assert_eq!(actual.confirmation_count, expected.confirmation_count);
            assert_eq!(actual.merging_chain_block_hash, expected.merging_chain_block_hash);
            assert_eq!(actual.reward_amount, expected.reward_amount);
        }
        for (hash, expected) in &sibling_results {
            let actual = wrpc.get_block_reward_info(*hash).await.unwrap();
            assert_eq!(actual.header.hash, expected.header.hash);
            assert_eq!(actual.block_color, expected.block_color);
            assert_eq!(actual.confirmation_count, expected.confirmation_count);
            assert_eq!(actual.merging_chain_block_hash, expected.merging_chain_block_hash);
            assert_eq!(actual.reward_amount, expected.reward_amount);
        }
        assert!(wrpc.get_block_reward_info(Hash::from_bytes([0xAB; 32])).await.is_err());
        tokio::time::timeout(Duration::from_secs(10), wrpc.disconnect()).await.unwrap().unwrap();
    }

    rpc_client.disconnect().await.unwrap();
    kaspad.shutdown();
    let _ = std::fs::remove_file(override_path);
}

#[cfg(all(feature = "quhash-test-fixture", target_os = "linux", target_arch = "x86_64"))]
mod quhash;

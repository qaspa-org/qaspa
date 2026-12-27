//! Short-depth private daemon qualification. Exercises both IBD modes from
//! 08c686251478ae7523ed8b6d5c994fa3eecf3c54, testing/integration/src/daemon_integration_tests.rs.
//! Real PoW and typed payouts, accelerated test timestamps and abbreviated
//! pruning parameters. This is not a full-depth result.
mod interrupt;
use super::*;
use crate::{
    pq_payment_tests::{load::solve, testnet3::Backup},
    pq_recovery_tests::{
        address,
        quhash::{readback, verify_index},
    },
};
use kaspa_consensus_core::{
    block::Block,
    blockstatus::BlockStatus,
    config::params::{PqProfile, pq_short_quhash_fixture_params},
    tx::{TransactionOutpoint, UtxoEntry},
};
use kaspa_consensusmanager::ConsensusProxy;
use kaspa_rpc_core::RpcRawBlock;
use std::{collections::HashSet, time::Instant};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn daemon_quhash_pruning_proof_sync() {
    run(false).await;
}
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn daemon_quhash_pruning_catchup() {
    run(true).await;
}

fn manager(node: &Daemon) -> Arc<ConsensusManager> {
    Arc::downcast::<ConsensusManager>(node.core.find(ConsensusManager::IDENT).unwrap().into_any_arc()).unwrap()
}

async fn solve_block(mut block: RpcRawBlock, pool: &Arc<rayon::ThreadPool>) -> (Header, RpcRawBlock) {
    let header = Header::try_from(&block.header).unwrap();
    let pool = pool.clone();
    block.header.nonce =
        tokio::task::spawn_blocking(move || solve(&header, &pool, Instant::now() + Duration::from_secs(120))).await.unwrap();
    let solved = Header::try_from(&block.header).unwrap();
    assert!(kaspa_pow::State::new(&solved).check_pow(solved.nonce).0);
    (solved, block)
}

async fn scan(session: &ConsensusProxy, point: Option<Hash>) -> Vec<(TransactionOutpoint, UtxoEntry)> {
    const PAGE: usize = 37;
    let mut rows: Vec<(TransactionOutpoint, UtxoEntry)> = Vec::new();
    let mut seen = HashSet::new();
    for _ in 0..32 {
        let cursor = rows.last().map(|row| row.0);
        let page = match point {
            Some(point) => session.async_get_pruning_point_utxos(point, cursor, PAGE, cursor.is_some()).await.unwrap(),
            None => session.async_get_virtual_utxos(cursor, PAGE, cursor.is_some()).await,
        };
        if page.is_empty() {
            assert!(rows.len() > PAGE && !rows.len().is_multiple_of(PAGE));
            return rows;
        }
        for row in page {
            assert!(seen.insert(row.0));
            rows.push(row);
        }
    }
    panic!("fixture UTXO page limit exceeded");
}

async fn insert_headers(receiver_manager: &Arc<ConsensusManager>, headers: &[Header], point: Hash, genesis: Hash) {
    let session = receiver_manager.consensus().session().await;
    for header in headers {
        let hash = header.hash;
        assert_eq!(
            session.validate_and_insert_block(Block::from_header(header.clone())).block_task.await.unwrap(),
            BlockStatus::StatusHeaderOnly
        );
        if hash == point {
            break;
        }
    }
    assert_eq!(session.async_get_block_status(point).await, Some(BlockStatus::StatusHeaderOnly));
    assert_eq!(session.async_pruning_point().await, genesis);
}

async fn run(catch_up: bool) {
    init_allocator_with_default_settings();
    kaspa_core::log::try_init_logger("warn,kaspa_p2p_flows::ibd=info");
    let params = pq_short_quhash_fixture_params();
    let profile = PqProfile::Testnet3;
    assert_eq!((params.pruning_depth(), params.finality_depth()), (200, 100));
    assert!(params.uses_quhash() && !params.skip_proof_of_work);
    let args = Args {
        pq_testnet_3: true,
        quhash_test_fixture: true,
        utxoindex: true,
        unsafe_rpc: true,
        enable_unsynced_mining: true,
        disable_dns_seeding: true,
        disable_upnp: true,
        outbound_target: 0,
        ram_scale: 0.25,
        ..Default::default()
    };
    let (backup, key, recipient) = Backup::covered_keys(PqProfile::Testnet3);
    let payout = address(profile, &key);
    let receiver_address = address(profile, &recipient);
    drop(key);
    let pool = Arc::new(rayon::ThreadPoolBuilder::new().num_threads(4).build().unwrap());
    let mut source = Daemon::new_random_with_args(args.clone(), 64);
    let source_rpc = source.start().await;
    let mut alternate = Daemon::new_random_with_args(args.clone(), 64);
    assert_ne!(source.args.read().appdir, alternate.args.read().appdir);
    assert_ne!(source.p2p_port, alternate.p2p_port);
    let alternate_rpc = alternate.start().await;
    for rpc in [&source_rpc, &alternate_rpc] {
        rpc.get_server_info().await.unwrap().verify_pq_identity(Hash::from_bytes(profile.chain_id()), params.genesis.hash).unwrap();
        assert_eq!(rpc.get_block_dag_info().await.unwrap().sink, params.genesis.hash);
        assert!(rpc.get_connected_peer_info().await.unwrap().peer_info.is_empty());
    }
    let source_manager = manager(&source);
    let block_count = params.pruning_depth() + 2 * params.finality_depth() + 5;
    let epoch = kaspa_core::time::unix_now() - block_count * 100;
    assert!(epoch > params.genesis.timestamp + 600_000);
    let mut headers = Vec::new();
    for height in 1..=block_count {
        let mut block = source_rpc.get_block_template(payout.clone(), vec![]).await.unwrap().block;
        block.header.timestamp = epoch + height * 100;
        let (header, block) = solve_block(block, &pool).await;
        assert_eq!(header.blue_score, height);
        // Each isolated daemon validates the same solved blocks from genesis.
        let (primary, replica) =
            futures::join!(source_rpc.submit_block(block.clone(), false), alternate_rpc.submit_block(block, false));
        assert!(primary.unwrap().report.is_success());
        assert!(replica.unwrap().report.is_success());
        headers.push(header);
    }
    let first = headers[params.finality_depth() as usize - 1].hash;
    let point = headers[(2 * params.finality_depth()) as usize - 1].hash;
    let sink = headers.last().unwrap().hash;
    let source_session = source_manager.consensus().unguarded_session();
    let alternate_session = manager(&alternate).consensus().unguarded_session();
    for session in [&source_session, &alternate_session] {
        wait_for(
            200,
            200,
            || async {
                session.async_get_sink().await == sink
                    && session.async_pruning_point().await == point
                    && session.async_is_pruning_utxoset_stable().await
                    && !session.async_get_block_status(first).await.is_some_and(|s| s.has_block_body())
            },
            "source did not commit second point and prune first body",
        )
        .await;
    }
    drop(alternate_session);
    let expected = readback(&source, point, sink).await;
    assert_eq!(readback(&alternate, point, sink).await, expected);
    interrupt::run(
        [(&source, &source_rpc), (&alternate, &alternate_rpc)],
        args.clone(),
        if catch_up { &headers } else { &[] },
        point,
        &payout,
        &expected,
    )
    .await;
    alternate_rpc.disconnect().await.unwrap();
    drop(alternate_rpc);
    alternate.shutdown();
    drop(alternate);
    let mut receiver = Daemon::new_random_with_args(args, 64);
    assert_ne!(receiver.args.read().appdir, source.args.read().appdir);
    let receiver_rpc = receiver.start().await;
    let receiver_manager = manager(&receiver);
    for rpc in [&source_rpc, &receiver_rpc] {
        rpc.get_server_info().await.unwrap().verify_pq_identity(Hash::from_bytes(profile.chain_id()), params.genesis.hash).unwrap();
    }
    let initial = receiver_manager.consensus().weak_consensus();
    let generation = receiver_manager.consensus().unguarded_session().utxo_set_generation();
    let created = receiver_manager.consensus().unguarded_session().async_creation_timestamp().await;
    assert!(receiver_manager.consensus().unguarded_session().async_get_virtual_utxos(None, 1, false).await.is_empty());
    assert_eq!(receiver_rpc.get_block_dag_info().await.unwrap().sink, params.genesis.hash);
    assert_eq!(receiver_rpc.get_balance_by_address(payout.clone()).await.unwrap(), 0);
    if catch_up {
        insert_headers(&receiver_manager, &headers, point, params.genesis.hash).await;
    }
    let peer = format!("127.0.0.1:{}", source.p2p_port);
    receiver_rpc.add_peer(peer.clone().try_into().unwrap(), false).await.unwrap();
    wait_for(
        300,
        200,
        || async {
            let session = receiver_manager.consensus().unguarded_session();
            session.async_get_sink().await == sink
                && session.async_pruning_point().await == point
                && session.async_is_pruning_utxoset_stable().await
                && session.async_is_pruning_point_anticone_fully_synced().await
        },
        "receiver did not finish QuHash IBD",
    )
    .await;
    assert_eq!(initial.ptr_eq(&receiver_manager.consensus().weak_consensus()), catch_up);
    let receiver_session = receiver_manager.consensus().unguarded_session();
    let installed_generation = receiver_session.utxo_set_generation();
    let installed_created = receiver_session.async_creation_timestamp().await;
    assert_ne!(installed_generation, generation);
    if catch_up {
        assert_eq!(installed_created, created);
    }
    eprintln!(
        "QUHASH_IBD catch_up={catch_up} initial_created={created} installed_created={installed_created} initial_generation={generation} installed_generation={installed_generation} pruned_first_point={first} second_point={point}"
    );
    assert_eq!(readback(&receiver, point, sink).await, expected);
    for snapshot in [Some(point), None] {
        let source_rows = scan(&source_session, snapshot).await;
        assert_eq!(scan(&receiver_session, snapshot).await, source_rows);
        for session in [&source_session, &receiver_session] {
            assert_eq!(session.async_get_sink().await, sink);
            assert_eq!(session.async_pruning_point().await, point);
            assert!(session.async_is_pruning_utxoset_stable().await);
        }
        eprintln!("QUHASH_SCAN pruning_point={snapshot:?} row_count={}", source_rows.len());
    }
    let balance = source_rpc.get_balance_by_address(payout.clone()).await.unwrap();
    assert!(balance > 0);
    wait_for(
        50,
        100,
        || async { receiver_rpc.get_balance_by_address(payout.clone()).await.is_ok_and(|amount| amount == balance) },
        "index reset missed reward outputs",
    )
    .await;
    let indexed = verify_index(&receiver_rpc, &payout, &expected).await;
    assert_eq!(indexed, verify_index(&source_rpc, &payout, &expected).await);
    eprintln!("QUHASH_INDEX catch_up={catch_up} sink={sink} index={indexed}");
    let left = source_rpc.get_block_template(payout.clone(), vec![1]).await.unwrap().block;
    let right = receiver_rpc.get_block_template(payout.clone(), vec![2]).await.unwrap().block;
    assert_eq!(left.header.parents_by_level, right.header.parents_by_level);
    assert_eq!(left.header.utxo_commitment, right.header.utxo_commitment);
    assert_eq!(left.header.accepted_id_merkle_root, right.header.accepted_id_merkle_root);
    let mut siblings = [solve_block(left, &pool).await, solve_block(right, &pool).await];
    siblings.sort_by_key(|(h, _)| h.hash);
    let [loser, winner] = siblings.each_ref().map(|(header, _)| header.hash);
    assert_ne!(loser, winner);
    for (header, block) in siblings {
        assert!(source_rpc.submit_block(block, false).await.unwrap().report.is_success());
        wait_for(
            100,
            100,
            || async {
                receiver_session.async_get_sink().await == header.hash && source_session.async_get_sink().await == header.hash
            },
            "post-IBD sibling did not become selected",
        )
        .await;
    }
    for rpc in [&source_rpc, &receiver_rpc] {
        let path = rpc.get_virtual_chain_from_block(loser, true, None).await.unwrap();
        assert_eq!(path.removed_chain_block_hashes, [loser]);
        assert_eq!(path.added_chain_block_hashes, [winner]);
    }
    let post_reorg_balance = source_rpc.get_balance_by_address(payout.clone()).await.unwrap();
    let reward = scan(&receiver_session, Some(point))
        .await
        .into_iter()
        .find(|(_, entry)| entry.is_coinbase && entry.script_public_key == pay_to_address_script(&payout).unwrap())
        .unwrap();
    drop((receiver_session, receiver_manager));
    receiver_rpc.disconnect().await.unwrap();
    drop(receiver_rpc);
    let directory = receiver.args.read().appdir.clone();
    receiver = receiver.reopen(64);
    assert_eq!(directory, receiver.args.read().appdir);
    let receiver_rpc = receiver.start().await;
    assert!(receiver_rpc.get_connected_peer_info().await.unwrap().peer_info.is_empty());
    assert_eq!(receiver_rpc.get_block_dag_info().await.unwrap().sink, winner);
    assert_eq!(receiver_rpc.get_balance_by_address(payout.clone()).await.unwrap(), post_reorg_balance);
    assert_eq!(readback(&receiver, point, winner).await["accepted_header_commitment"], expected["accepted_header_commitment"]);
    let next = receiver_rpc.get_block_template(payout.clone(), vec![]).await.unwrap().block;
    let source_next = source_rpc.get_block_template(payout.clone(), vec![]).await.unwrap().block;
    assert_eq!(next.header.utxo_commitment, source_next.header.utxo_commitment);
    assert_eq!(next.header.accepted_id_merkle_root, source_next.header.accepted_id_merkle_root);
    receiver_rpc.add_peer(peer.try_into().unwrap(), false).await.unwrap();
    wait_for(
        100,
        100,
        || async { !receiver_rpc.get_connected_peer_info().await.unwrap().peer_info.is_empty() },
        "reconnect timed out",
    )
    .await;
    use kaspa_consensus_core::{
        mass::MassCalculator,
        subnets::SUBNETWORK_ID_NATIVE,
        tx::{PopulatedTransaction, SignableTransaction, Transaction, TransactionInput, TransactionOutput},
    };
    use kaspa_wallet_core::{
        storage::KeyRole,
        tx::{PqPaymentSigner, SignerT},
    };
    let (outpoint, entry) = reward;
    let amount = entry.amount - 100_000;
    let tx = Transaction::new(
        0,
        vec![TransactionInput::new(outpoint, vec![], 0, 1)],
        vec![TransactionOutput::new(amount, pay_to_address_script(&receiver_address).unwrap())],
        0,
        SUBNETWORK_ID_NATIVE,
        0,
        vec![],
    );
    let masses = MassCalculator::new_with_consensus_params(&params)
        .calc_contextual_masses(&PopulatedTransaction::new(&tx, vec![entry.clone()]))
        .unwrap();
    tx.set_mass(masses.storage_mass);
    let restored = backup.restored_key(KeyRole::Payout);
    assert_eq!(address(profile, &restored), payout);
    let signed = PqPaymentSigner::new(profile.chain_id(), vec![restored])
        .unwrap()
        .try_sign(SignableTransaction::with_entries(tx, vec![entry]), std::slice::from_ref(&payout))
        .unwrap();
    let id = signed.tx.id();
    // The abbreviated DAA window permits relay for just 800 ms after a
    // template timestamp. Prepare the spend first, then extend until both
    // nodes see a real, recent tip with time left for the inventory roundtrip.
    let mut live = None;
    let relay_age = params.expected_difficulty_window_duration_in_milliseconds() / 4 - 80;
    for _ in 0..32 {
        let template = source_rpc.get_block_template(payout.clone(), vec![]).await.unwrap().block;
        let (header, block) = solve_block(template, &pool).await;
        assert!(source_rpc.submit_block(block, false).await.unwrap().report.is_success());
        wait_for(
            10,
            1000,
            || async { receiver_rpc.get_block_dag_info().await.unwrap().sink == header.hash },
            "live extension did not reach reopened receiver",
        )
        .await;
        // Block processing advances the inventory broadcast cadence even
        // when no transactions are pending. It has no timer-only flush.
        tokio::time::sleep(Duration::from_millis(520)).await;
        if receiver_rpc.get_server_info().await.unwrap().is_synced
            && source_rpc.get_server_info().await.unwrap().is_synced
            && kaspa_core::time::unix_now() < header.timestamp + relay_age
        {
            live = Some(header);
            break;
        }
    }
    let live = live.expect("no solved block synchronized within the fixture's relay budget");
    assert_eq!(receiver_rpc.submit_transaction((&signed.tx).into(), false).await.unwrap(), id);
    wait_for(
        100,
        100,
        || async { source_rpc.get_mempool_entry(id, false, false).await.is_ok() },
        "restored payout spend did not relay",
    )
    .await;
    let mut tip = live.hash;
    for _ in 0..2 {
        let template = source_rpc.get_block_template(payout.clone(), vec![]).await.unwrap().block;
        let (header, block) = solve_block(template, &pool).await;
        assert!(source_rpc.submit_block(block, false).await.unwrap().report.is_success());
        tip = header.hash;
        wait_for(
            100,
            100,
            || async { receiver_rpc.get_block_dag_info().await.unwrap().sink == header.hash },
            "receiver did not follow spend",
        )
        .await;
    }
    for rpc in [&source_rpc, &receiver_rpc] {
        assert_eq!(rpc.get_block_dag_info().await.unwrap().sink, tip);
        let path = rpc.get_virtual_chain_from_block(live.hash, true, None).await.unwrap();
        assert!(path.accepted_transaction_ids.iter().any(|ids| ids.accepted_transaction_ids.contains(&id)));
        let entries = rpc.get_utxos_by_addresses(vec![receiver_address.clone()]).await.unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].outpoint.transaction_id, id);
        assert_eq!(entries[0].utxo_entry.amount, amount);
    }
    eprintln!(
        "QUHASH_SHORT catch_up={catch_up} point={point} sink={sink} detached={loser} winner={winner} reward={outpoint} restored_spend={id} tip={tip} state={expected}"
    );
    drop((source_manager, source_session));
    receiver_rpc.disconnect().await.unwrap();
    source_rpc.disconnect().await.unwrap();
    drop((receiver_rpc, source_rpc));
    receiver.shutdown();
    source.shutdown();
}

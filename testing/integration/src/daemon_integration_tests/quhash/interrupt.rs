//! Keep the positive control untouched. This second receiver goes through
//! three real router closes and offline reopens on the same isolated DB.
use super::*;
use kaspa_p2p_flows::quhash_test_fixture::{Boundary, Branch, Disconnect};

pub(super) async fn run(
    [(source, source_rpc), (alternate, alternate_rpc)]: [(&Daemon, &GrpcClient); 2],
    args: Args,
    headers: &[Header],
    point: Hash,
    payout: &Address,
    expected: &serde_json::Value,
) {
    let catch_up = !headers.is_empty();
    let source_manager = manager(source);
    let alternate_manager = manager(alternate);
    assert!(!Arc::ptr_eq(&source_manager, &alternate_manager));
    let original_id = source_rpc.get_info().await.unwrap().p2p_id;
    let alternate_id = alternate_rpc.get_info().await.unwrap().p2p_id;
    assert_ne!(original_id, alternate_id);
    for peer in [source_rpc, alternate_rpc] {
        assert!(peer.get_connected_peer_info().await.unwrap().peer_info.is_empty());
    }
    let source_session = source_manager.consensus().unguarded_session();
    let target = source_session.async_get_sink().await;
    let rows = scan(&source_session, Some(point)).await;
    let point_frames = expected["verified_frames"].as_u64().unwrap();
    let params = pq_short_quhash_fixture_params();
    let mut node = Daemon::new_random_with_args(args, 64);
    let directory = node.args.read().appdir.clone();
    assert_ne!(directory, source.args.read().appdir);
    assert_ne!(directory, alternate.args.read().appdir);
    let mut rpc = node.start().await;
    assert_eq!(rpc.get_block_dag_info().await.unwrap().sink, params.genesis.hash);
    assert_eq!(rpc.get_balance_by_address(payout.clone()).await.unwrap(), 0);
    if catch_up {
        insert_headers(&manager(&node), headers, point, params.genesis.hash).await;
    }
    let mut next_bucket = None;
    for boundary in [Boundary::BeforeFirstChunk, Boundary::AfterRows, Boundary::DuringReset] {
        let receiver = manager(&node);
        let initial = receiver.consensus().weak_consensus();
        // Resume the committed row checkpoint through a different sender. Only
        // its manager can record the requested prefix in the DuringReset trace.
        let (provider, sender) =
            if boundary == Boundary::DuringReset { (alternate, &alternate_manager) } else { (source, &source_manager) };
        let probe = Disconnect::arm(sender, &receiver, point, boundary);
        rpc.add_peer(format!("127.0.0.1:{}", provider.p2p_port).try_into().unwrap(), false).await.unwrap();
        let deadline = Instant::now() + Duration::from_secs(90);
        loop {
            let trace = probe.observation();
            let session = receiver.consensus().unguarded_session();
            if trace.disconnected
                && trace.overrides == usize::from(boundary == Boundary::DuringReset)
                && rpc.get_connected_peer_info().await.unwrap().peer_info.is_empty()
                && source_rpc.get_connected_peer_info().await.unwrap().peer_info.is_empty()
                && alternate_rpc.get_connected_peer_info().await.unwrap().peer_info.is_empty()
            {
                break;
            }
            if Instant::now() > deadline {
                panic!(
                    "interruption timeout catch_up={catch_up} boundary={boundary:?} trace={trace:?} point={} sink={} stable={} checkpoint={:?}",
                    session.async_pruning_point().await,
                    session.async_get_sink().await,
                    session.async_is_pruning_utxoset_stable().await,
                    session.quhash_import_progress()
                );
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }

        let trace = probe.observation();
        let current = receiver.consensus();
        let session = current.unguarded_session();
        assert_eq!(session.async_pruning_point().await, point);
        assert_eq!(initial.ptr_eq(&current.weak_consensus()), catch_up || boundary != Boundary::BeforeFirstChunk);
        let progress = session.quhash_import_progress().unwrap();
        let branch = match (boundary, catch_up) {
            (Boundary::BeforeFirstChunk, true) => Branch::PruningCatchUp,
            (Boundary::BeforeFirstChunk, false) => Branch::HeadersProof,
            _ => Branch::Resume,
        };
        assert_eq!(trace.branches, [branch]);
        match boundary {
            Boundary::BeforeFirstChunk => {
                assert_eq!(trace.queue_starts, [0]);
                assert!(trace.row_starts.is_empty());
                assert_eq!(progress, Some((point, 0, None)));
            }
            Boundary::AfterRows => {
                assert_eq!(trace.queue_starts, [0]);
                assert_eq!(trace.row_starts, [Hash::default()]);
                assert!((1..rows.len()).contains(&trace.first_rows));
                let bucket = u32::from(rows[trace.first_rows].0.transaction_id.as_bytes()[0] >> 1);
                assert!((1..128).contains(&bucket));
                assert_eq!(progress, Some((point, point_frames, Some(bucket))));
                next_bucket = Some(bucket);
            }
            Boundary::DuringReset => {
                let mut start = [0; 32];
                start[0] = u8::try_from(next_bucket.unwrap() * 2).unwrap();
                assert_eq!(trace.row_starts, [Hash::from_bytes(start)]);
                assert!(trace.queue_starts.is_empty());
                assert_eq!(trace.reset_pending_frames, Some(point_frames));
                assert_eq!(trace.overrides, 1);
                assert_eq!(progress, None);
            }
        }
        let stable = boundary == Boundary::DuringReset;
        assert_eq!(session.async_is_pruning_utxoset_stable().await, stable);
        if !stable {
            assert!(rpc.get_utxos_by_addresses(vec![payout.clone()]).await.is_err());
            assert!(rpc.get_block_template(payout.clone(), vec![]).await.is_err());
        }
        eprintln!(
            "QUHASH_DISCONNECT catch_up={catch_up} boundary={boundary:?} checkpoint={progress:?} trace={trace:?} stable={stable}"
        );
        drop((session, current, receiver));
        rpc.disconnect().await.unwrap();
        drop(rpc);
        node = node.reopen(64);
        assert_eq!(node.args.read().appdir, directory);
        rpc = node.start().await;
        rpc.get_server_info()
            .await
            .unwrap()
            .verify_pq_identity(Hash::from_bytes(PqProfile::Testnet3.chain_id()), params.genesis.hash)
            .unwrap();
        assert!(rpc.get_connected_peer_info().await.unwrap().peer_info.is_empty());
        let reopened = manager(&node).consensus().unguarded_session();
        assert_eq!(reopened.async_pruning_point().await, point);
        assert_eq!(reopened.async_is_pruning_utxoset_stable().await, stable);
        assert_eq!(reopened.quhash_import_progress().unwrap(), progress);
        if !stable {
            assert!(rpc.get_utxos_by_addresses(vec![payout.clone()]).await.is_err());
            assert!(rpc.get_block_template(payout.clone(), vec![]).await.is_err());
        }
    }

    // The final close happened inside a local install. Only bodies should
    // still be missing after reset, and reconnect must complete that work.
    rpc.add_peer(format!("127.0.0.1:{}", alternate.p2p_port).try_into().unwrap(), false).await.unwrap();
    let session = manager(&node).consensus().unguarded_session();
    wait_for(
        50,
        1200,
        || async {
            session.async_get_sink().await == target
                && session.async_is_pruning_utxoset_stable().await
                && session.async_pruning_point().await == point
                && session.async_is_pruning_point_anticone_fully_synced().await
        },
        "retained-body retry after reset never reached the original sink",
    )
    .await;
    let peers = rpc.get_connected_peer_info().await.unwrap().peer_info;
    assert_eq!(peers.len(), 1);
    assert!(peers[0].is_outbound);
    assert_eq!(peers[0].id.to_string(), alternate_id);
    assert!(source_rpc.get_connected_peer_info().await.unwrap().peer_info.is_empty());
    assert_eq!(readback(&node, point, target).await, *expected);
    let expected_balance = source_rpc.get_balance_by_address(payout.clone()).await.unwrap();
    assert!(expected_balance > 0);
    wait_for(
        50,
        200,
        || async { rpc.get_balance_by_address(payout.clone()).await.is_ok_and(|balance| balance == expected_balance) },
        "interrupted receiver index diverged",
    )
    .await;
    assert_eq!(scan(&session, Some(point)).await, rows);
    assert_eq!(scan(&session, None).await, scan(&source_session, None).await);
    drop(session);
    rpc.disconnect().await.unwrap();
    drop(rpc);
    node.shutdown();
    wait_for(
        50,
        200,
        || async {
            source_rpc.get_connected_peer_info().await.unwrap().peer_info.is_empty()
                && alternate_rpc.get_connected_peer_info().await.unwrap().peer_info.is_empty()
        },
        "interrupted peer leaked",
    )
    .await;
    eprintln!(
        "QUHASH_SOURCE_SWITCH catch_up={catch_up} point={point} from={original_id} to={alternate_id} resumed_bucket={}",
        next_bucket.unwrap()
    );
    eprintln!("QUHASH_RETRY catch_up={catch_up} sink={target} point={point} reconnects=3 verified_frames={point_frames}");
}

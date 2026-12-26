//! Recheck an accepted point independently of the importer's bucket index.
//! The event map is sized for this bounded single-chain fixture only.
use super::*;
use kaspa_consensus_core::{
    api::QuHashExportMode,
    quhash::{MAX_FRAME_EVENTS, hash_utxo},
};
use kaspa_quhash::{
    Event, EventKind,
    wire::{FrameDecoder, Position, open_cursor},
};
use std::{cell::Cell, collections::HashMap};

pub(crate) async fn readback(node: &Daemon, point: Hash, sink: Hash) -> serde_json::Value {
    let manager = manager(node);
    tokio::task::spawn_blocking(move || {
        let instance = manager.consensus();
        let session = instance.unguarded_session_blocking();
        let generation = session.utxo_set_generation();
        let check = || {
            assert_eq!(session.pruning_point(), point);
            assert_eq!(session.get_sink(), sink);
            assert!(session.is_pruning_utxoset_stable());
            assert!(!session.is_consensus_in_transitional_ibd_state());
            assert_eq!(session.utxo_set_generation(), generation);
            assert_eq!(session.get_block_status(point), Some(BlockStatus::StatusUTXOValid));
        };
        check();
        let root = session.get_header(point).unwrap().utxo_commitment;
        let pos = Cell::new(None);
        let mut decoder = FrameDecoder::default();
        let mut events = HashMap::new();
        session
            .stream_pruning_point_quhash(
                point,
                0,
                0,
                QuHashExportMode::Combined,
                &mut |bytes| {
                    let cursor = open_cursor(&bytes, root).expect("accepted header must open the persisted queue");
                    assert!(cursor.length <= 4_000_000, "fixture exceeds its controlled history budget");
                    assert!(pos.replace(Some(Position::new(cursor))).is_none());
                    Ok(())
                },
                &mut |bytes| {
                    let mut position = pos.get().unwrap();
                    let mut input = bytes.as_slice();
                    while !input.is_empty() {
                        if let Some(frame) = decoder.read(&mut input, &mut position, MAX_FRAME_EVENTS).unwrap() {
                            for event in frame.frame.events()[frame.skip..].iter().rev() {
                                if let Some(previous) = events.insert(event.digest(), Some(*event)) {
                                    let newer = previous.expect("repeated paired record");
                                    assert_eq!(newer.kind(), EventKind::Spend);
                                    assert_eq!(event.kind(), EventKind::Create);
                                    assert_eq!(newer.bucket(), event.bucket());
                                    events.insert(event.digest(), None);
                                }
                            }
                        }
                    }
                    pos.set(Some(position));
                    Ok(())
                },
            )
            .unwrap();
        let position = pos.get().unwrap();
        assert!(position.complete());
        assert_eq!(position.remaining_bytes(), Some(0));
        assert_eq!(position.expected_tail, position.cursor.head_hash);
        let mut cursor = None;
        let mut records = 0usize;
        loop {
            let rows = session.get_pruning_point_utxos(point, cursor, 1024, cursor.is_some()).unwrap();
            if rows.is_empty() {
                break;
            }
            for (outpoint, entry) in rows {
                let digest = hash_utxo(&outpoint, &entry);
                assert_eq!(events.remove(&digest), Some(Some(Event::create(outpoint.transaction_id, digest))));
                cursor = Some(outpoint);
                records += 1;
            }
        }
        assert!(records > 0);
        assert!(events.values().flatten().all(|e| e.kind() == EventKind::Spend), "unmatched live outputs");
        check();
        serde_json::json!({
            "scheme":"quhash-combined-v1","pruning_point":point.to_string(),"accepted_header_commitment":root.to_string(),
            "sink":sink.to_string(),"persisted_records":records,"verified_frames":position.verified_frames,
            "events":position.cursor.length,"skipped_prefix":position.cursor.skip,"pruning_utxoset_stable":true,
            "transitional_ibd":false
        })
    })
    .await
    .unwrap()
}

/// Interrupt only after rows past several completed buckets were observed.
/// A clean restart from zero is deliberately insufficient for this exercise.
pub(super) async fn interrupt(
    node: Daemon,
    rpc: GrpcClient,
    params: &Params,
    point: Hash,
    payout: &Address,
    port: u16,
) -> (Daemon, GrpcClient) {
    let directory = node.args.read().appdir.clone();
    eventually(
        Duration::from_secs(120 * 60),
        || async {
            let session = manager(&node).consensus().unguarded_session();
            if session.async_is_pruning_utxoset_stable().await || session.async_pruning_point().await != point {
                return false;
            }
            let progress = tokio::task::spawn_blocking(move || session.quhash_import_progress()).await.unwrap().unwrap();
            matches!(progress, Some((current, 1.., Some(4..=127))) if current == point)
        },
        "durable interrupted import never reached a completed bucket",
    )
    .await;
    assert!(rpc.get_utxos_by_addresses(vec![payout.clone()]).await.is_err());
    assert!(rpc.get_block_template(payout.clone(), vec![]).await.is_err());
    rpc.disconnect().await.unwrap();
    drop(rpc);
    let mut node = node.reopen(64);
    assert_eq!(node.args.read().appdir, directory);
    let rpc = node.start().await;
    identity(&rpc, params).await;
    assert!(rpc.get_connected_peer_info().await.unwrap().peer_info.is_empty());
    let session = manager(&node).consensus().unguarded_session();
    assert!(!session.async_is_pruning_utxoset_stable().await);
    let next = tokio::task::spawn_blocking(move || {
        assert_eq!(session.resumed_quhash_import().unwrap(), Some(point));
        let mut import = session.open_quhash_import(point).unwrap();
        assert_eq!(import.queue_start(), None);
        import.begin_utxo_range().expect("missed interruption before range completion").start
    })
    .await
    .unwrap();
    assert!(next >= 4);
    eprintln!("QUHASH_RESUME point={point} complete_queue=true first_incomplete_bucket={next}");
    rpc.add_peer(format!("127.0.0.1:{port}").try_into().unwrap(), false).await.unwrap();
    (node, rpc)
}

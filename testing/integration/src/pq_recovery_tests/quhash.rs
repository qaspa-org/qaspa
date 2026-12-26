//! Recheck an accepted point independently of the importer's bucket index.
//! The event map is sized for this bounded single-chain fixture only.
use super::*;
use kaspa_consensus_core::{
    api::QuHashExportMode,
    quhash::{MAX_FRAME_EVENTS, hash_utxo},
};
use kaspa_quhash::{
    Event, EventKind, Hash384,
    wire::{FrameDecoder, Position, open_cursor},
};
use sha2::{Digest, Sha256};
use std::{cell::Cell, collections::HashMap};

// Native consensus keys and script-index keys have different orderings.
// Compare the same complete record digests in sorted order. This is bounded
// by the private fixture and is independent of the ordered queue opening.
fn sorted_records(mut digests: Vec<[u8; Hash384::SIZE]>) -> String {
    digests.sort_unstable();
    assert!(digests.windows(2).all(|pair| pair[0] != pair[1]), "duplicate live record");
    let mut hash = Sha256::new();
    for digest in digests {
        hash.update(digest);
    }
    format!("{:x}", hash.finalize())
}

pub(crate) async fn verify_index(rpc: &GrpcClient, payout: &Address, expected: &serde_json::Value) -> serde_json::Value {
    let version = pay_to_address_script(payout).unwrap().version();
    let count = expected["virtual_record_count"].as_u64().unwrap() as usize;
    assert!((1..=4_000_000).contains(&count));
    let mut digests = Vec::with_capacity(count);
    let mut cursor = None;
    let mut pages = 0usize;
    let mut amount = 0u64;
    let sink = rpc.get_block_dag_info().await.unwrap().sink;
    assert_eq!(sink.to_string(), expected["sink"].as_str().unwrap());
    loop {
        let page = rpc.get_utxos_by_script_version(version, cursor, Some(2048)).await.unwrap();
        pages += 1;
        assert!(!page.entries.is_empty() && page.entries.len() <= 2048);
        for row in page.entries {
            let outpoint = TransactionOutpoint::from(row.outpoint);
            let entry = UtxoEntry::from(row.utxo_entry);
            assert_eq!(entry.script_public_key.version(), version);
            amount = amount.checked_add(entry.amount).unwrap();
            digests.push(*hash_utxo(&outpoint, &entry).as_bytes());
            assert!(digests.len() <= count, "index cursor replayed records");
        }
        cursor = page.next_cursor;
        if cursor.is_none() {
            break;
        }
    }
    assert_eq!(digests.len(), count);
    assert_eq!(amount, expected["virtual_atoms"].as_u64().unwrap());
    let digest = tokio::task::spawn_blocking(move || sorted_records(digests)).await.unwrap();
    assert_eq!(digest, expected["sorted_virtual_records_sha256"].as_str().unwrap());
    assert_eq!(rpc.get_coin_supply().await.unwrap().circulating_sompi, amount);
    assert_eq!(rpc.get_block_dag_info().await.unwrap().sink, sink);
    serde_json::json!({"pages":pages,"records":count,"atoms":amount,"sorted_records_sha256":digest})
}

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
        let mut frames_hash = Sha256::new();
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
                    frames_hash.update(&bytes);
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
        let mut records_hash = Sha256::new();
        loop {
            let rows = session.get_pruning_point_utxos(point, cursor, 1024, cursor.is_some()).unwrap();
            if rows.is_empty() {
                break;
            }
            for (outpoint, entry) in rows {
                let digest = hash_utxo(&outpoint, &entry);
                records_hash.update(digest.as_bytes());
                assert_eq!(events.remove(&digest), Some(Some(Event::create(outpoint.transaction_id, digest))));
                cursor = Some(outpoint);
                records += 1;
            }
        }
        assert!(records > 0);
        assert!(events.values().flatten().all(|e| e.kind() == EventKind::Spend), "unmatched live outputs");
        drop(events);
        let mut live_hash = Sha256::new();
        let mut digests = Vec::new();
        let mut live_amount = 0u64;
        let mut cursor = None;
        loop {
            let rows = session.try_get_virtual_utxos(cursor, 1024, cursor.is_some()).unwrap();
            if rows.is_empty() {
                break;
            }
            for (outpoint, entry) in rows {
                assert_ne!(Some(outpoint), cursor);
                let digest = hash_utxo(&outpoint, &entry);
                live_hash.update(digest.as_bytes());
                digests.push(*digest.as_bytes());
                assert!(digests.len() <= 4_000_000);
                live_amount = live_amount.checked_add(entry.amount).unwrap();
                cursor = Some(outpoint);
            }
        }
        let live_records = digests.len();
        assert!(live_records > 0 && live_amount > 0);
        let sorted_hash = sorted_records(digests);
        check();
        serde_json::json!({
            "queue_sha256":format!("{:x}",frames_hash.finalize()),"ordered_records_sha256":format!("{:x}",records_hash.finalize()),
            "virtual_records_sha256":format!("{:x}",live_hash.finalize()),"virtual_record_count":live_records,
            "virtual_atoms":live_amount,"sorted_virtual_records_sha256":sorted_hash,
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
    history: &history::History,
) -> (Daemon, GrpcClient) {
    let directory = node.args.read().appdir.clone();
    let initial = manager(&node).consensus().weak_consensus();
    let generation = manager(&node).consensus().unguarded_session().utxo_set_generation();
    let peer = format!("127.0.0.1:{port}");
    rpc.add_peer(peer.try_into().unwrap(), false).await.unwrap();

    // Check the public gates as soon as the accepted point changes. Doing
    // slow RPCs after the targeted bucket was observed can miss the stop.
    eventually(
        Duration::from_secs(120 * 60),
        || async {
            let session = manager(&node).consensus().unguarded_session();
            session.async_pruning_point().await == point && !session.async_is_pruning_utxoset_stable().await
        },
        "header-only receiver never began pruning catch-up",
    )
    .await;
    assert!(initial.ptr_eq(&manager(&node).consensus().weak_consensus()), "proof promotion replaced the catch-up receiver");
    let importing_generation = manager(&node).consensus().unguarded_session().utxo_set_generation();
    assert_ne!(generation, importing_generation);
    assert!(!rpc.get_server_info().await.unwrap().is_synced);
    assert!(rpc.get_utxos_by_addresses(vec![payout.clone()]).await.is_err());
    assert!(rpc.get_block_template(payout.clone(), vec![]).await.is_err());
    rpc.disconnect().await.unwrap();
    drop(rpc);

    // Return the exact sampling read. A second read here can race the end
    // of the range. Shutdown may allow another complete atomic batch.
    let (frames_before, bucket_before) = tokio::time::timeout(Duration::from_secs(120 * 60), async {
        loop {
            let session = manager(&node).consensus().unguarded_session();
            assert!(!session.async_is_pruning_utxoset_stable().await, "missed the durable partial bucket checkpoint");
            let progress = tokio::task::spawn_blocking(move || session.quhash_import_progress()).await.unwrap().unwrap();
            if let Some((current, frames, Some(bucket @ 4..=127))) = progress {
                assert_eq!(current, point);
                assert!(frames > 0);
                break (frames, bucket);
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("durable interrupted import never reached a completed bucket");
    assert!(initial.ptr_eq(&manager(&node).consensus().weak_consensus()));
    let mut node = node.reopen(64);
    assert_eq!(node.args.read().appdir, directory);
    let rpc = node.start().await;
    identity(&rpc, params).await;
    assert!(rpc.get_connected_peer_info().await.unwrap().peer_info.is_empty());
    let session = manager(&node).consensus().unguarded_session();
    assert!(!session.async_is_pruning_utxoset_stable().await);
    assert_ne!(session.utxo_set_generation(), importing_generation);
    let (next, frames) = tokio::task::spawn_blocking(move || {
        let (current, frames, first_bucket) = session.quhash_import_progress().unwrap().unwrap();
        assert_eq!(current, point);
        assert_eq!(frames, frames_before);
        let mut import = session.open_quhash_import(point).unwrap();
        assert_eq!(import.queue_start(), None);
        let next = import.begin_utxo_range().expect("missed interruption before range completion").start;
        assert_eq!(first_bucket, Some(next));
        assert!(next >= bucket_before);
        (next, frames)
    })
    .await
    .unwrap();
    assert!(next >= 4);
    history.checkpoint(
        "second-interrupted",
        &serde_json::json!({
            "point":point.to_string(),"frames_verified_before_and_after":frames,"before_first_incomplete_bucket":bucket_before,
            "mode":"pruning-catch-up","initial_generation":generation,"same_instance":true,
            "importing_generation":importing_generation,"reopened_generation":manager(&node).consensus().unguarded_session().utxo_set_generation(),
            "resumed_first_incomplete_bucket":next,"queue_complete":true,"offline":true,"stable":false,
            "monetary_rpc_and_template_withheld":true
        }),
    );
    eprintln!("QUHASH_RESUME point={point} complete_queue=true first_incomplete_bucket={next}");
    (node, rpc)
}

/// Spend only the first payment's change after a second offline reopen.
/// The disposable destination belongs to neither the wallet nor the miner.
pub(super) async fn spend_change(
    node: &Daemon,
    rpc: &GrpcClient,
    source: &GrpcClient,
    work: &Path,
    miner: &Address,
    first: &serde_json::Value,
) -> serde_json::Value {
    let profile = PqProfile::Testnet3;
    let recipient = address(profile, &PaymentKey::generate_for_suite(profile.payment_suite()).unwrap());
    let original = &first["operation"];
    let change = Address::try_from(original["change_address"].as_str().unwrap()).unwrap();
    let amount = original["change"].as_u64().unwrap();
    let first_id: Hash = original["txid"].as_str().unwrap().parse().unwrap();
    let outpoint = TransactionOutpoint::new(first_id, 1);
    let rows = rpc.get_utxos_by_addresses(vec![change.clone()]).await.unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(TransactionOutpoint::from(rows[0].outpoint), outpoint);
    assert_eq!(rows[0].utxo_entry.amount, amount);
    assert!(!rows[0].utxo_entry.is_coinbase);
    let respend = recovery_wallet_phase(
        node,
        work,
        "respend",
        vec![
            "--recipient".into(),
            recipient.to_string(),
            "--outpoint".into(),
            format!("{first_id}:1"),
            "--reward-amount".into(),
            amount.to_string(),
        ],
    )
    .await;
    let operation = &respend["operation"];
    let id: Hash = operation["txid"].as_str().unwrap().parse().unwrap();
    assert_ne!(id, first_id);
    let next_change = Address::try_from(operation["change_address"].as_str().unwrap()).unwrap();
    assert_ne!(next_change, change);
    let expected = [
        TransactionOutput::new(300_000_000, pay_to_address_script(&recipient).unwrap()),
        TransactionOutput::new(operation["change"].as_u64().unwrap(), pay_to_address_script(&next_change).unwrap()),
    ];
    let fee = operation["fee"].as_u64().unwrap();
    assert_eq!(fee + expected[0].value + expected[1].value, amount);
    let pending = rpc.get_mempool_entry(id, false, false).await.unwrap();
    assert_eq!(pending.fee, fee);
    let tx = Transaction::try_from(pending.transaction).unwrap();
    assert_eq!(tx.inputs.len(), 1);
    assert_eq!(tx.inputs[0].previous_outpoint, outpoint);
    assert_eq!(tx.outputs, expected);
    let hash = kaspa_consensus_core::hashing::tx::hash(&tx);
    eventually(
        Duration::from_secs(30),
        || async {
            source
                .get_mempool_entry(id, false, false)
                .await
                .is_ok_and(|entry| kaspa_consensus_core::hashing::tx::hash(&Transaction::try_from(entry.transaction).unwrap()) == hash)
        },
        "reopened wallet change spend did not relay intact",
    )
    .await;
    let containing = mine_rpc(source, miner, Some(id)).await;
    let accepting = mine_rpc(source, miner, None).await;
    for peer in [source, rpc] {
        eventually(
            Duration::from_secs(30),
            || async {
                peer.get_block_dag_info().await.unwrap().sink == accepting
                    && peer.get_utxos_by_addresses(vec![change.clone()]).await.unwrap().is_empty()
            },
            "change spend did not converge",
        )
        .await;
        let path = peer.get_virtual_chain_from_block(containing, true, None).await.unwrap();
        assert_eq!(
            path.accepted_transaction_ids
                .iter()
                .filter(|ids| ids.accepting_block_hash == accepting && ids.accepted_transaction_ids.contains(&id))
                .count(),
            1
        );
        let block = peer.get_block(containing, true).await.unwrap();
        let stored = block.transactions.into_iter().map(|rpc| Transaction::try_from(rpc).unwrap()).find(|tx| tx.id() == id).unwrap();
        assert_eq!(kaspa_consensus_core::hashing::tx::hash(&stored), hash);
        for (index, address) in [&recipient, &next_change].into_iter().enumerate() {
            let rows = peer.get_utxos_by_addresses(vec![address.clone()]).await.unwrap();
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].outpoint.transaction_id, id);
            assert_eq!(rows[0].outpoint.index, index as u32);
            assert_eq!(rows[0].utxo_entry.amount, expected[index].value);
            assert!(!rows[0].utxo_entry.is_coinbase);
            assert_eq!(rows[0].utxo_entry.script_public_key, expected[index].script_public_key);
        }
    }
    let witness = tx.inputs[0].signature_script.iter().map(|byte| format!("{byte:02x}")).collect::<String>();
    let accepted = recovery_wallet_phase(
        node,
        work,
        "respend-accepted",
        vec!["--node-full-hash".into(), hash.to_string(), "--node-witness".into(), witness],
    )
    .await;
    assert_eq!(accepted["prepared"], first["prepared"]);
    assert_eq!(accepted["operation"], respend["operation"]);
    assert_eq!(accepted["accepted"], true);
    assert_eq!(accepted["journal_reopened_after_submission"], true);
    serde_json::json!({"operation":operation,"containing_block":containing.to_string(),"selected_sink":accepting.to_string(),"reopened_journal_accepted":true})
}

pub(super) async fn compare_next(source: &GrpcClient, receiver: &GrpcClient, payout: &Address) -> serde_json::Value {
    let left = source.get_block_template(payout.clone(), vec![1]).await.unwrap().block;
    let right = receiver.get_block_template(payout.clone(), vec![2]).await.unwrap().block;
    assert_eq!(left.header.parents_by_level, right.header.parents_by_level);
    assert_eq!(left.header.utxo_commitment, right.header.utxo_commitment);
    assert_eq!(left.header.accepted_id_merkle_root, right.header.accepted_id_merkle_root);
    serde_json::json!({"parents":left.header.parents_by_level,"utxo_commitment":left.header.utxo_commitment.to_string(),
        "accepted_id_merkle_root":left.header.accepted_id_merkle_root.to_string()})
}

pub(super) async fn observe_first(
    history: &history::History,
    source: &Daemon,
    source_rpc: &GrpcClient,
    params: &Params,
    owner: &Address,
    first: &Seed,
) {
    let point = first.first_point.unwrap();
    let expected = readback(source, point, first.sink).await;
    let mut observer = Daemon::new_random_with_args(args(PqProfile::Testnet3, false), 64);
    let directory = observer.args.read().appdir.clone();
    let rpc = observer.start().await;
    identity(&rpc, params).await;
    assert_eq!(rpc.get_block_dag_info().await.unwrap().sink, params.genesis.hash);
    assert!(rpc.get_utxos_by_addresses(vec![owner.clone()]).await.unwrap().is_empty());
    let initial = manager(&observer).consensus().weak_consensus();
    let initial_generation = manager(&observer).consensus().unguarded_session().utxo_set_generation();
    rpc.add_peer(format!("127.0.0.1:{}", source.p2p_port).try_into().unwrap(), false).await.unwrap();
    checkpoint(&rpc, first.sink, owner, &first.reward, Duration::from_secs(120 * 60)).await;
    assert!(!initial.ptr_eq(&manager(&observer).consensus().weak_consensus()));
    assert_eq!(rpc.get_block_dag_info().await.unwrap().pruning_point_hash, point);
    assert!(history_is_pruned(&observer, &rpc, first.old_block).await);
    assert!(history_is_pruned(&observer, &rpc, first.historical_payment_block).await);
    let generation = manager(&observer).consensus().unguarded_session().utxo_set_generation();
    assert_ne!(generation, initial_generation);
    rpc.disconnect().await.unwrap();
    drop(rpc);
    observer = observer.reopen(64);
    assert_eq!(observer.args.read().appdir, directory);
    let rpc = observer.start().await;
    identity(&rpc, params).await;
    assert!(rpc.get_connected_peer_info().await.unwrap().peer_info.is_empty());
    checkpoint(&rpc, first.sink, owner, &first.reward, Duration::from_secs(60)).await;
    assert_ne!(generation, manager(&observer).consensus().unguarded_session().utxo_set_generation());
    assert!(history_is_pruned(&observer, &rpc, first.old_block).await);
    assert!(history_is_pruned(&observer, &rpc, first.historical_payment_block).await);
    resume_history(&rpc, point, first.sink, "first-reopened", first).await;
    assert_eq!(readback(&observer, point, first.sink).await, expected);
    let index = verify_index(&rpc, owner, &expected).await;
    let next = compare_next(source_rpc, &rpc, owner).await;
    history.checkpoint("first-receiver-reopened",&serde_json::json!({
        "history_sha256":first.history_sha256,"blocks":first.blocks,"reward":first.reward,
        "mode":"headers-proof","initial_generation":initial_generation,"same_instance":false,
        "owner":owner.to_string(),"state":expected,"next":next,"index":index,
        "installed_generation":generation,"reopened_generation":manager(&observer).consensus().unguarded_session().utxo_set_generation(),
        "offline":true,"earlier_bodies_absent":true
    }));
    rpc.disconnect().await.unwrap();
    drop(rpc);
    observer.shutdown();
}

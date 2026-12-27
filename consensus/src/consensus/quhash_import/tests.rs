use super::*;
use crate::{
    consensus::{factory::configure_consensus_db, test_consensus::TestConsensus},
    model::stores::{
        headers::{HeaderStore, HeaderStoreReader},
        utxo_set::UtxoSetStore,
    },
};
use kaspa_consensus_core::{
    api::{ConsensusApi, QuHashExportMode},
    config::{ConfigBuilder, params::PqProfile},
    tx::ScriptPublicKey,
};
use kaspa_database::prelude::{ConnBuilder, StoreResultExt};
use kaspa_quhash::{
    Cursor, Frame, frame_root, link_frame,
    wire::{encode_link, encode_metadata},
};
use kaspa_quhash_store::{ActiveFrameStore, BlockQueueStore};

type Record = (TransactionOutpoint, UtxoEntry);

fn record(first_byte: u8, index: u32) -> Record {
    let outpoint = TransactionOutpoint::new(Hash::from_bytes([first_byte; 32]), index);
    let entry = UtxoEntry::new(7, ScriptPublicKey::default(), 0, false);
    (outpoint, entry)
}

fn creation((outpoint, entry): &Record) -> Event {
    Event::create(outpoint.transaction_id, hash_utxo(outpoint, entry))
}

fn spend((outpoint, entry): &Record) -> Event {
    Event::spend(outpoint.transaction_id, hash_utxo(outpoint, entry))
}

fn seal_frame(prev_tail: Hash384, events: &[Event]) -> (Frame, Hash384) {
    let root = frame_root(events).unwrap();
    (Frame::from_storage(prev_tail, root, events), link_frame(&prev_tail, events.len(), &root))
}

fn frame_bytes(frame: &Frame) -> Vec<u8> {
    [encode_link(frame).as_slice(), frame.event_bytes()].concat()
}

#[test]
fn rejects_invalid_pairings_before_publishing_overlay() {
    let file = tempfile::tempdir().unwrap();
    let db = ConnBuilder::default().with_files_limit(10).with_db_path(file.path().to_owned()).build().unwrap();
    let pair = record(0, 7);
    let create = creation(&pair);
    let spent = spend(&pair);
    let wrong_bucket = Event::spend(Hash::from_bytes([0xff; 32]), create.digest());
    let mut counts = BucketHistogram::default();
    let mut index = ImportIndex::new(&db, &mut counts);
    for invalid in [&[create, create][..], &[spent, spent], &[spent, create], &[create, wrong_bucket], &[spent, create, spent]] {
        let mut batch = WriteBatch::default();
        assert!(index.record_events([invalid], &mut batch, |_| panic!("published an invalid pair")).is_err());
        assert!(batch.is_empty());
        assert!(index.histogram.is_empty());
    }
    let mut batch = WriteBatch::default();
    index.record_events([&[spent][..]], &mut batch, |_| panic!()).unwrap();
    db.write(batch).unwrap();
    assert_eq!(db.get(index_key(create.digest())).unwrap().unwrap(), [0]);
    let mut batch = WriteBatch::default();
    let mut pairs = Vec::new();
    index.record_events([&[create][..]], &mut batch, |digest| pairs.push(digest)).unwrap();
    db.write(batch).unwrap();
    assert_eq!(pairs, [create.digest()]);
    assert!(db.get(index_key(create.digest())).unwrap().unwrap().is_empty());
    assert!(index.record_events([&[create][..]], &mut WriteBatch::default(), |_| panic!()).is_err());
    assert!(index.histogram.is_empty());
}

#[test]
fn quhash_cold_readback_checks_consumed_prefix_and_live_rows_after_pruning() {
    let directory = tempfile::tempdir().unwrap();
    let open = |fresh| {
        let mut config = ConfigBuilder::new(PqProfile::Testnet3.params()).skip_proof_of_work().build();
        config.process_genesis = fresh;
        let builder = ConnBuilder::default().with_db_path(directory.path().to_owned()).with_files_limit(10);
        let db = configure_consensus_db(builder, &config.params, fresh).build().unwrap();
        let (sender, _) = async_channel::unbounded();
        TestConsensus::quhash_dag_fixture(&config, Some(db), sender)
    };
    let live = [record(0, 1), record(255, 2)];
    let skipped = record(42, 0);
    let paired = record(0, 3);
    let mut cursor = Cursor::initial();
    let (oldest, oldest_tail) = seal_frame(cursor.head_hash, &[creation(&skipped), creation(&paired), creation(&live[0])]);
    let (newest, tail) = seal_frame(oldest_tail, &[spend(&skipped), spend(&paired), creation(&live[1])]);
    let (fork, fork_tail) = seal_frame(oldest_tail, &[spend(&paired)]);
    let (stale, stale_tail) = seal_frame(cursor.head_hash, &[creation(&record(88, 0))]);
    cursor.next_seq = 3;
    cursor.frame_count = 2;
    cursor.tail_hash = tail;
    cursor.skip = 1;
    cursor.length = 5;
    let expected = [frame_bytes(&newest), frame_bytes(&oldest)].concat();
    let consensus = open(true);
    let mut header = (*consensus.headers_store.get_header(consensus.params().genesis.hash).unwrap()).clone();
    header.utxo_commitment = cursor.commitment();
    header.finalize();
    let point = header.hash;
    consensus.headers_store.insert(point, Arc::new(header), 0).unwrap();
    let mut batch = WriteBatch::default();
    consensus.frame_data_store.insert_batch(&mut batch, 0, stale_tail, stale).unwrap();
    consensus.frame_data_store.insert_batch(&mut batch, 1, oldest_tail, oldest).unwrap();
    consensus.frame_data_store.insert_batch(&mut batch, 2, tail, newest).unwrap();
    consensus.frame_data_store.insert_batch(&mut batch, 2, fork_tail, fork).unwrap();
    consensus.active_frame_store.write().apply_changes(&mut batch, 0..0, &[stale_tail, oldest_tail, tail]).unwrap();
    consensus.block_queue_store.insert_batch(&mut batch, point, cursor).unwrap();
    consensus.pruning_point_store.write().set_batch(&mut batch, point, 1).unwrap();
    consensus.pruning_meta_stores.write().set_utxoset_position(&mut batch, point).unwrap();
    consensus.pruning_meta_stores.write().utxo_set.write_many_batch(&mut batch, live.iter()).unwrap();
    consensus.db.write(batch).unwrap();
    let read = |node: &TestConsensus| {
        let root = node.headers_store.get_header(point).unwrap().utxo_commitment;
        assert_eq!(root, cursor.commitment());
        reconcile(&node.db, cursor, root, &node.is_consensus_exiting, false).unwrap();
        let mut exported = Vec::new();
        node.stream_pruning_point_quhash(
            point,
            0,
            0,
            QuHashExportMode::Combined,
            &mut |data| {
                assert_eq!(data, encode_metadata(&cursor));
                Ok(())
            },
            &mut |chunk| {
                exported.extend(chunk);
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(exported, expected);
        node.frame_data_store.frame(2, fork_tail).unwrap();
        let mut rows = Vec::new();
        node.stream_pruning_point_utxo_range(point, Hash::default(), None, &mut |batch| {
            rows.extend(batch);
            Ok(())
        })
        .unwrap();
        assert_eq!(rows, live);
    };
    read(&consensus);
    {
        let _guard = consensus.pruning_lock.blocking_write();
        consensus.pruning_processor.prune_quhash_history(point).unwrap();
    }
    drop(consensus);
    let consensus = open(false);
    assert!(consensus.frame_data_store.frame(0, stale_tail).optional().unwrap().is_none());
    read(&consensus);
    let verify = || reconcile(&consensus.db, cursor, cursor.commitment(), &consensus.is_consensus_exiting, false);
    assert!(matches!(
        reconcile(&consensus.db, cursor, cursor.commitment(), &AtomicBool::new(true), false),
        Err(PruningValidationInterrupted)
    ));
    let key = [DatabaseStorePrefixes::QuHashFrameData.as_ref(), &1u64.to_be_bytes(), oldest_tail.as_bytes()].concat();
    let mut bytes = consensus.db.get(&key).unwrap().unwrap();
    consensus.frame_data_store.frame(1, oldest_tail).unwrap();
    for offset in [0, 96, 96 + 49] {
        bytes[offset] ^= 1;
        consensus.db.put(&key, &bytes).unwrap();
        assert!(matches!(verify(), Err(InvalidQuHash("invalid persisted frame root or link"))));
        assert!(
            consensus
                .stream_pruning_point_quhash(point, 0, 0, QuHashExportMode::Combined, &mut |_| Ok(()), &mut |_| panic!())
                .is_err()
        );
        bytes[offset] ^= 1;
    }
    consensus.db.delete(&key).unwrap();
    assert!(verify().is_err());
    consensus.db.put(&key, &bytes).unwrap();
    let write = |records: &[Record]| {
        let mut meta = consensus.pruning_meta_stores.write();
        meta.utxo_set.clear().unwrap();
        meta.utxo_set.write_many(records).unwrap();
    };
    write(&live[..1]);
    assert!(matches!(verify(), Err(InvalidQuHash("missing live UTXOs"))));
    for extra in [&paired, &skipped] {
        write(&[live[0].clone(), live[1].clone(), extra.clone()]);
        assert!(matches!(verify(), Err(InvalidQuHash("unexpected UTXO"))));
    }
    let mut changed = live.clone();
    changed[0].1.amount += 1;
    write(&changed);
    assert!(matches!(verify(), Err(InvalidQuHash("unexpected UTXO"))));
    let mut changed = live.clone();
    changed[1].1.script_public_key = ScriptPublicKey::from_vec(1, vec![2]);
    write(&changed);
    assert!(matches!(verify(), Err(InvalidQuHash("unexpected UTXO"))));
    write(&live);
    read(&consensus);
}

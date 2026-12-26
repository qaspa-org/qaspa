use crate::{
    consensus::test_consensus::TestConsensus,
    model::stores::{
        headers::{HeaderStore, HeaderStoreReader},
        utxo_set::UtxoSetStoreReader,
    },
};
use kaspa_consensus_core::{
    api::{ConsensusApi, QUHASH_EXPORT_CHUNK_SIZE},
    config::{ConfigBuilder, params::PqProfile},
    errors::pruning::PruningImportError,
    quhash::hash_utxo,
    tx::{ScriptPublicKey, TransactionOutpoint, UtxoEntry},
};
use kaspa_database::prelude::StoreResultExt;
use kaspa_hashes::Hash;
use kaspa_quhash::{
    BucketHistogram, Cursor, Event, Frame, Hash384, frame_root, link_frame,
    wire::{LINK_SIZE, encode_link, encode_metadata},
};
use kaspa_quhash_store::{ActiveFrameStore, ActiveFrameStoreReader, BlockQueueStore, FrameDataStore, SpendSetStore};
use rocksdb::WriteBatch;
use std::sync::Arc;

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
    use super::{ImportIndex, index_key};
    use kaspa_database::prelude::ConnBuilder;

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
    use super::reconcile;
    use crate::{consensus::factory::configure_consensus_db, model::stores::utxo_set::UtxoSetStore};
    use kaspa_consensus_core::{
        api::QuHashExportMode,
        errors::pruning::PruningImportError::{InvalidQuHash, PruningValidationInterrupted},
    };
    use kaspa_database::{prelude::ConnBuilder, registry::DatabaseStorePrefixes};
    use std::sync::atomic::AtomicBool;

    let directory = tempfile::tempdir().unwrap();
    let open = |fresh| {
        let mut config = ConfigBuilder::new(PqProfile::Testnet3.params()).build();
        config.process_genesis = fresh;
        let builder = ConnBuilder::default().with_db_path(directory.path().to_owned()).with_files_limit(10);
        let db = configure_consensus_db(builder, &config.params, fresh).build().unwrap();
        let (sender, _) = async_channel::unbounded();
        TestConsensus::with_db(db, &config, sender)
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

fn import_point(cursor: &Cursor) -> (TestConsensus, Hash) {
    let config = ConfigBuilder::new(PqProfile::Testnet3.params()).build();
    let consensus = TestConsensus::new(&config);
    let point = prepare_point(&consensus, cursor);
    (consensus, point)
}

fn prepare_point(consensus: &TestConsensus, cursor: &Cursor) -> Hash {
    let genesis = consensus.params().genesis.hash;
    let mut header = consensus.headers_store.get_header(genesis).unwrap().as_ref().clone();
    header.parents_by_level = vec![vec![genesis]].try_into().unwrap();
    header.utxo_commitment = cursor.commitment();
    header.finalize();
    let point = header.hash;
    consensus.headers_store.insert(point, Arc::new(header), 0).unwrap();

    let mut batch = WriteBatch::default();
    consensus.pruning_point_store.write().set_batch(&mut batch, point, 1).unwrap();
    consensus.pruning_meta_stores.write().set_pruning_utxoset_stable_flag(&mut batch, false).unwrap();
    consensus.db.write(batch).unwrap();
    point
}

#[test]
fn bucket_histogram_preserves_checkpoint_encoding() {
    let mut counts = vec![0u64; kaspa_quhash::BUCKET_COUNT];
    counts[0] = 2;
    counts[127] = 1;
    let bytes = bincode::serialize(&counts).unwrap();
    let histogram: BucketHistogram = bincode::deserialize(&bytes).unwrap();
    assert_eq!(histogram.first_nonempty_bucket(), Some(0));
    assert_eq!(bincode::serialize(&histogram).unwrap(), bytes);
}

#[test]
fn resumes_only_whole_frames_and_reconstructs_spends() {
    let skipped = record(0xab, 0);
    let paired = record(0, 1); // Its spend tag [0] must remain distinct from a completed pair [].
    let oldest_live = record(0, 0);
    let newest_live = record(0xff, 0);
    let mut cursor = Cursor::initial();
    let (oldest, oldest_tail) = seal_frame(cursor.head_hash, &[creation(&skipped), creation(&paired), creation(&oldest_live)]);
    let mut events = vec![spend(&skipped), spend(&paired), creation(&newest_live)];
    // Use orphan spends to end the newest frame just before the second chunk boundary.
    let second_boundary = QUHASH_EXPORT_CHUNK_SIZE.checked_mul(2).unwrap();
    let newest_event_count = second_boundary.checked_sub(LINK_SIZE).unwrap() / size_of::<Event>();
    let filler_count = u32::try_from(newest_event_count.checked_sub(events.len()).unwrap()).unwrap();
    events.extend((0..filler_count).map(|index| spend(&record(0xa0, index))));
    let (newest, newest_tail) = seal_frame(oldest_tail, &events);
    cursor.tail_hash = newest_tail;
    cursor.length = newest_event_count.checked_add(oldest.events().len()).unwrap().checked_sub(1).unwrap() as u64;
    cursor.frame_count = 2;
    cursor.skip = 1;
    cursor.next_seq = 702; // The source's ordinals are not transmitted.

    let (consensus, point) = import_point(&cursor);
    let genesis = PqProfile::Testnet3.params().genesis.hash;
    let (old_frame, old_tail) = seal_frame(cursor.head_hash, &[creation(&record(4, 0))]);
    {
        let mut batch = WriteBatch::default();
        let mut active = consensus.active_frame_store.write();
        consensus.frame_data_store.insert_batch(&mut batch, 41, old_tail, old_frame).unwrap();
        active.apply_changes(&mut batch, 41..41, &[old_tail]).unwrap();
        consensus.db.write(batch).unwrap();
    }

    let metadata = encode_metadata(&cursor);
    let newest_bytes = frame_bytes(&newest);
    let oldest_bytes = frame_bytes(&oldest);
    let mut import = consensus.open_quhash_import(point).unwrap();
    assert_eq!(import.queue_start(), Some(0));
    assert!(matches!(import.begin_queue(&metadata[..96]), Err(PruningImportError::InvalidQuHash(_))));
    // Invalid metadata must not clear the previous queue.
    assert!(consensus.block_queue_store.block_cursor(genesis).is_ok());
    assert_eq!(consensus.active_frame_store.read().active_tail(41).unwrap(), old_tail);
    assert!(consensus.frame_data_store.frame(41, old_tail).is_ok());
    drop(import);

    let mut import = consensus.open_quhash_import(point).unwrap();
    let all = [newest_bytes.as_slice(), &oldest_bytes].concat();
    assert_eq!(import.begin_queue(&metadata).unwrap(), all.len() as u64);
    assert!(consensus.block_queue_store.block_cursor(genesis).optional().unwrap().is_none());
    assert!(consensus.active_frame_store.read().active_tail(41).optional().unwrap().is_none());
    assert!(consensus.frame_data_store.frame(41, old_tail).optional().unwrap().is_none());
    import.append_queue(&all[..QUHASH_EXPORT_CHUNK_SIZE]).unwrap();
    drop(import);

    let mut import = consensus.open_quhash_import(point).unwrap();
    assert_eq!(import.queue_start(), Some(0));
    assert_eq!(import.begin_queue(&metadata).unwrap(), all.len() as u64);
    import.append_queue(&all[..QUHASH_EXPORT_CHUNK_SIZE]).unwrap();
    // Finish the newest frame and buffer an incomplete link for the oldest.
    assert!((1..LINK_SIZE).contains(&second_boundary.checked_sub(newest_bytes.len()).unwrap()));
    import.append_queue(&all[QUHASH_EXPORT_CHUNK_SIZE..second_boundary]).unwrap();
    let pair_key = super::index_key(creation(&paired).digest());
    assert_eq!(consensus.db.get(pair_key).unwrap().unwrap(), [0]);
    drop(import);

    let mut import = consensus.open_quhash_import(point).unwrap();
    assert_eq!(import.queue_start(), Some(1));
    let mut wrong_metadata = metadata;
    wrong_metadata[0] ^= 1;
    assert!(matches!(import.begin_queue(&wrong_metadata), Err(PruningImportError::InvalidQuHash(_))));
    drop(import);

    let mut import = consensus.open_quhash_import(point).unwrap();
    assert_eq!(import.begin_queue(&metadata).unwrap(), oldest_bytes.len() as u64);
    let mut wrong_prefix = oldest_bytes.clone();
    wrong_prefix[LINK_SIZE] ^= 1;
    assert!(matches!(import.append_queue(&wrong_prefix), Err(PruningImportError::InvalidQuHash(_))));
    drop(import);

    let mut import = consensus.open_quhash_import(point).unwrap();
    assert_eq!(import.queue_start(), Some(1));
    assert_eq!(import.begin_queue(&metadata).unwrap(), oldest_bytes.len() as u64);
    import.append_queue(&oldest_bytes[..1]).unwrap();
    import.append_queue(&oldest_bytes[1..]).unwrap();
    assert_eq!(import.queue_start(), None);
    assert!(matches!(import.append_queue(&[0]), Err(PruningImportError::InvalidQuHash("queue exceeds expected length"))));
    assert!(consensus.db.get(pair_key).unwrap().unwrap().is_empty());
    assert_eq!(consensus.active_frame_store.read().active_tail(0).unwrap(), oldest_tail);
    assert_eq!(consensus.active_frame_store.read().active_tail(1).unwrap(), newest_tail);
    assert_eq!(consensus.frame_data_store.frame(0, oldest_tail).unwrap().events(), oldest.events());
    assert_eq!(consensus.frame_data_store.frame(1, newest_tail).unwrap().events(), newest.events());
    {
        let virtual_stores = consensus.virtual_stores.read();
        assert!(virtual_stores.spend_set_store.is_spent(&hash_utxo(&paired.0, &paired.1)).unwrap());
        assert!(!virtual_stores.spend_set_store.is_spent(&hash_utxo(&skipped.0, &skipped.1)).unwrap());
    }

    assert_eq!(import.begin_utxo_range(), Some(0..128));
    assert!(matches!(import.append_utxos(&[paired]), Err(PruningImportError::InvalidQuHash(_))));
    import.append_utxos(&[oldest_live]).unwrap();
    drop(import);

    let mut import = consensus.open_quhash_import(point).unwrap();
    assert_eq!(consensus.quhash_import_progress().unwrap(), Some((point, 2, Some(127))));
    assert!(consensus.get_pruning_point_utxos(point, None, 1, false).is_err());
    assert_eq!(import.begin_utxo_range(), Some(127..128));
    import.append_utxos(&[newest_live]).unwrap();
    import.end_utxo_range().unwrap();
    assert_eq!(import.begin_utxo_range(), None);
}

#[test]
fn rejects_a_third_event_in_the_same_batch_and_after_resume() {
    let x = record(0, 0);
    let key = super::index_key(creation(&x).digest());
    for resume in [false, true] {
        // The active queue is +x, +x, -x. A consumed prefix can push the oldest
        // frame across a chunk boundary so the pair is committed before retry.
        let skip = if resume { QUHASH_EXPORT_CHUNK_SIZE / size_of::<Event>() } else { 0 };
        let mut cursor = Cursor::initial();
        let (oldest, tail) = seal_frame(cursor.head_hash, &vec![creation(&x); skip + 1]);
        let (newest, tail) = seal_frame(tail, &[creation(&x), spend(&x)]);
        cursor.tail_hash = tail;
        cursor.frame_count = 2;
        cursor.next_seq = 2;
        cursor.length = 3;
        cursor.skip = skip as u64;
        let (consensus, point) = import_point(&cursor);
        let mut import = consensus.open_quhash_import(point).unwrap();
        let metadata = encode_metadata(&cursor);
        import.begin_queue(&metadata).unwrap();
        let mut bytes = frame_bytes(&newest);
        let oldest_offset = bytes.len();
        bytes.extend(frame_bytes(&oldest));
        let remaining = if resume {
            import.append_queue(&bytes[..QUHASH_EXPORT_CHUNK_SIZE]).unwrap();
            drop(import);
            import = consensus.open_quhash_import(point).unwrap();
            assert_eq!(import.queue_start(), Some(1));
            import.begin_queue(&metadata).unwrap();
            &bytes[oldest_offset..]
        } else {
            &bytes[..]
        };
        let result = remaining.chunks(QUHASH_EXPORT_CHUNK_SIZE).try_for_each(|chunk| import.append_queue(chunk));
        assert!(matches!(result, Err(PruningImportError::InvalidQuHash("digest repeated after a spend pair"))), "{result:?}");
        assert_eq!(consensus.db.get(key).unwrap().is_some(), resume);
    }
}

// Reconnect at the bottom of an unfinished bucket even when the last stored key was higher.
#[test]
fn resumes_missing_utxos_in_native_key_order() {
    // The little-endian index orders 256 (00 01) before 1 (01).
    let rows = [record(0, 256), record(0, 1), record(1, 0), record(2, 0), record(0xff, 0)];
    let mut cursor = Cursor::initial();
    let (frame, tail) = seal_frame(cursor.head_hash, &rows.each_ref().map(creation));
    cursor.tail_hash = tail;
    cursor.length = rows.len() as u64;
    cursor.frame_count = 1;
    cursor.next_seq = 1;
    let (consensus, point) = import_point(&cursor);

    let mut import = consensus.open_quhash_import(point).unwrap();
    import.begin_queue(&encode_metadata(&cursor)).unwrap();
    import.append_queue(&frame_bytes(&frame)).unwrap();
    assert_eq!(import.begin_utxo_range(), Some(0..128));
    import.append_utxos(&rows[1..3]).unwrap();
    assert!(matches!(import.append_utxos(&rows[2..3]), Err(PruningImportError::DuplicateUtxoOutpoint(_))));
    drop(import);

    let mut import = consensus.open_quhash_import(point).unwrap();
    assert_eq!(import.queue_start(), None);
    assert_eq!(import.begin_utxo_range(), Some(0..128));
    // No later bucket can hide the omitted first outpoint.
    assert!(matches!(import.append_utxos(&rows[3..4]), Err(PruningImportError::InvalidQuHash(_))));
    drop(import);

    let mut import = consensus.open_quhash_import(point).unwrap();
    assert_eq!(import.begin_utxo_range(), Some(0..128));
    let mut conflict = rows[1].clone();
    conflict.1.amount = 99;
    assert!(matches!(import.append_utxos(&[conflict]), Err(PruningImportError::InvalidQuHash(_))));
    drop(import);

    let mut import = consensus.open_quhash_import(point).unwrap();
    assert_eq!(import.begin_utxo_range(), Some(0..128));
    import.append_utxos(&rows[..3]).unwrap();
    // The first record was missing. The other two are replays and must not decrement the count.
    assert!(matches!(import.end_utxo_range(), Err(PruningImportError::InvalidQuHash(_))));
    drop(import);

    let mut import = consensus.open_quhash_import(point).unwrap();
    assert_eq!(import.begin_utxo_range(), Some(1..128));
    // Buckets 1 and 127 arrive in the same scan despite the empty buckets between them.
    import.append_utxos(&rows[3..]).unwrap();
    import.end_utxo_range().unwrap();
    assert_eq!(import.begin_utxo_range(), None);

    let meta = consensus.pruning_meta_stores.read();
    for (outpoint, entry) in rows {
        assert_eq!(meta.utxo_set.get(&outpoint).unwrap().as_ref(), &entry);
    }
}

// Even if two expected digests are presented for one outpoint, a retry
// cannot replace the stored record to make the bucket appear complete.
#[test]
fn retry_cannot_overwrite_an_outpoint() {
    let a = record(2, 0);
    let mut b = a.clone();
    b.1.amount = 42;
    let mut cursor = Cursor::initial();
    let (frame, tail) = seal_frame(cursor.head_hash, &[creation(&a), creation(&b)]);
    cursor.tail_hash = tail;
    cursor.length = 2;
    cursor.frame_count = 1;
    cursor.next_seq = 1;
    let (consensus, point) = import_point(&cursor);
    let mut import = consensus.open_quhash_import(point).unwrap();
    import.begin_queue(&encode_metadata(&cursor)).unwrap();
    import.append_queue(&frame_bytes(&frame)).unwrap();
    assert_eq!(import.begin_utxo_range(), Some(0..128));
    import.append_utxos(std::slice::from_ref(&a)).unwrap();
    drop(import);

    let mut retry = consensus.open_quhash_import(point).unwrap();
    assert_eq!(retry.begin_utxo_range(), Some(1..128));
    assert!(retry.append_utxos(&[b]).is_err());
    assert!(retry.end_utxo_range().is_err());
    assert_eq!(consensus.pruning_meta_stores.read().utxo_set.get(&a.0).unwrap().as_ref(), &a.1);
}

#[test]
fn import_lease_and_checkpoint_are_bound_to_the_target() {
    let cursor = Cursor::initial();
    let (a, point) = import_point(&cursor);
    let (b, other) = import_point(&cursor);
    assert_eq!(point, other);
    assert!(matches!(a.open_quhash_import(a.params().genesis.hash), Err(PruningImportError::UnexpectedPruningPoint { .. })));
    let mut lease = a.open_quhash_import(point).unwrap();
    assert!(matches!(a.open_quhash_import(point), Err(PruningImportError::InvalidQuHash("another import is active"))));
    assert!(a.intrusive_pruning_point_update(point, point).is_err());
    assert_eq!(lease.begin_queue(&encode_metadata(&cursor)).unwrap(), 0);
    drop(lease);

    let key = super::CHECKPOINT.as_ref();
    let mut bytes = a.db.get(key).unwrap().unwrap();
    assert!(super::check_resume(&a.db, &a.config).unwrap());
    b.db.put(key, &bytes).unwrap();
    assert!(matches!(
        b.open_quhash_import(point),
        Err(PruningImportError::InvalidQuHash("checkpoint belongs to a different instance, point or format"))
    ));
    assert_eq!(b.db.get(key).unwrap().unwrap(), bytes);
    bytes[12] ^= 1;
    a.db.put(key, &bytes).unwrap();
    assert!(matches!(a.open_quhash_import(point), Err(PruningImportError::InvalidQuHash("invalid checkpoint checksum or length"))));
    assert_eq!(a.db.get(key).unwrap().unwrap(), bytes);
    assert!(!a.is_pruning_utxoset_stable());
}

#[test]
fn verifies_persisted_skipped_prefix_active_index_and_exact_live_record() {
    use crate::model::stores::utxo_set::UtxoSetStore;
    use kaspa_database::registry::DatabaseStorePrefixes;
    let live = record(0xff, 0);
    let spent = record(0, 1);
    let mut cursor = Cursor::initial();
    let (frame, tail) = seal_frame(cursor.head_hash, &[creation(&record(2, 7)), creation(&spent), creation(&live), spend(&spent)]);
    cursor.tail_hash = tail;
    cursor.length = 3;
    cursor.frame_count = 1;
    cursor.next_seq = 1;
    cursor.skip = 1;
    let (consensus, point) = import_point(&cursor);
    let mut import = consensus.open_quhash_import(point).unwrap();
    import.begin_queue(&encode_metadata(&cursor)).unwrap();
    import.append_queue(&frame_bytes(&frame)).unwrap();
    assert_eq!(import.begin_utxo_range(), Some(0..128));
    import.append_utxos(std::slice::from_ref(&live)).unwrap();
    import.end_utxo_range().unwrap();

    let verify = || super::reconcile(&consensus.db, cursor, cursor.commitment(), &consensus.is_consensus_exiting, true);
    verify().unwrap();
    let key = [DatabaseStorePrefixes::QuHashFrameData.as_ref(), &0u64.to_be_bytes(), tail.as_bytes()].concat();
    let mut bytes = consensus.db.get(&key).unwrap().unwrap();
    // Warm the shared cache. Readback must still detect an altered consumed event.
    consensus.frame_data_store.frame(0, tail).unwrap();
    for offset in [0, 96, 96 + 49] {
        bytes[offset] ^= 1;
        consensus.db.put(&key, &bytes).unwrap();
        assert!(matches!(verify(), Err(PruningImportError::InvalidQuHash("invalid persisted frame root or link"))));
        bytes[offset] ^= 1;
    }
    consensus.db.put(&key, &bytes).unwrap();
    let mapping = [DatabaseStorePrefixes::QuHashActiveFrame.as_ref(), &0u64.to_be_bytes()].concat();
    consensus.db.put(&mapping, [77; 48]).unwrap();
    assert!(matches!(verify(), Err(PruningImportError::InvalidQuHash("persisted active mapping differs from queue"))));
    consensus.db.put(&mapping, tail.as_bytes()).unwrap();
    let extra = [DatabaseStorePrefixes::QuHashActiveFrame.as_ref(), &1u64.to_be_bytes()].concat();
    consensus.db.put(&extra, tail.as_bytes()).unwrap();
    assert!(matches!(verify(), Err(PruningImportError::InvalidQuHash("extra active mapping"))));
    consensus.db.delete(extra).unwrap();
    let short_key = [DatabaseStorePrefixes::PruningUtxoset.as_ref(), &[0]].concat();
    consensus.db.put(&short_key, bincode::serialize(&live.1).unwrap()).unwrap();
    assert!(matches!(verify(), Err(PruningImportError::UtxoSetImportError(_))));
    consensus.db.delete(short_key).unwrap();

    consensus.pruning_meta_stores.write().utxo_set.clear().unwrap();
    assert!(matches!(verify(), Err(PruningImportError::InvalidQuHash("missing live UTXOs"))));
    let mut changed = live.clone();
    changed.1.amount += 1;
    consensus.pruning_meta_stores.write().utxo_set.write_many(&[changed]).unwrap();
    let result = import.finish(&|| panic!("reset called for corrupt state"));
    assert!(matches!(result, Err(PruningImportError::InvalidQuHash("unexpected UTXO"))));
    assert!(!consensus.is_pruning_utxoset_stable());
    assert!(super::check_resume(&consensus.db, &consensus.config).unwrap());
    consensus.pruning_meta_stores.write().utxo_set.write_many(&[live]).unwrap();
    verify().unwrap();
}

// Dropping a peer's async task does not stop an already running blocking
// install. The worker owns the lease and must still honor the reset result.
#[tokio::test]
async fn cancelled_waiter_cannot_release_an_inflight_quhash_reset() {
    let config = ConfigBuilder::new(PqProfile::Testnet3.params()).build();
    let point = config.genesis.hash;
    for reset_succeeds in [false, true] {
        let consensus = TestConsensus::new(&config);
        consensus.set_pruning_utxoset_stable_flag(false);
        let generation = consensus.utxo_set_generation();
        let mut import = consensus.open_quhash_import(point).unwrap();
        import.begin_queue(&encode_metadata(&Cursor::initial())).unwrap();
        let (entered, ready) = async_channel::bounded(1);
        let (release, gate) = async_channel::bounded(1);
        let (result, finished) = tokio::sync::oneshot::channel();
        let waiter = tokio::spawn(async move {
            tokio::task::spawn_blocking(move || {
                let installed = import.finish(&|| {
                    entered.send_blocking(()).unwrap();
                    gate.recv_blocking().unwrap();
                    if reset_succeeds { Ok(()) } else { Err(PruningImportError::UtxoSetImportError("detached reset failure".into())) }
                });
                result.send(installed).unwrap();
            })
            .await
            .unwrap();
        });
        ready.recv().await.unwrap();
        waiter.abort();
        assert!(waiter.await.unwrap_err().is_cancelled());
        assert!(matches!(consensus.open_quhash_import(point), Err(PruningImportError::InvalidQuHash("another import is active"))));
        assert!(!consensus.is_pruning_utxoset_stable());
        assert_eq!(consensus.quhash_import_progress().unwrap(), Some((point, 0, None)));
        release.send(()).await.unwrap();
        let installed = finished.await.unwrap();
        assert_eq!(consensus.is_pruning_utxoset_stable(), reset_succeeds);
        assert_eq!(super::has_checkpoint(&consensus.db).unwrap(), !reset_succeeds);
        if reset_succeeds {
            installed.unwrap();
        } else {
            assert!(matches!(installed, Err(PruningImportError::UtxoSetImportError(msg)) if msg == "detached reset failure"));
            consensus.open_quhash_import(point).unwrap().finish(&|| Ok(())).unwrap();
        }
        assert_eq!(generation, consensus.utxo_set_generation());
        assert!(consensus.is_pruning_utxoset_stable());
        assert_eq!(consensus.quhash_import_progress().unwrap(), None);
    }
}

// Run the first half in this same test executable, exit without destructors,
// then reopen the existing column family and retry the synchronous reset.
#[test]
fn process_exit_before_index_publication_preserves_a_retryable_checkpoint() {
    use kaspa_database::prelude::ConnBuilder;
    use kaspa_quhash_store::DbSpendSetStore;
    use std::process::Command;

    const CHILD_DIR: &str = "QASPA_QUHASH_RESET_TEST_DIR";
    let mut config = ConfigBuilder::new(PqProfile::Testnet3.params()).build();
    let point = config.genesis.hash;
    let open = |path: std::path::PathBuf, create: bool| {
        ConnBuilder::default()
            .with_db_path(path)
            .with_files_limit(10)
            .with_create_if_missing(create)
            .with_create_missing_column_families(create)
            .with_column_family(DbSpendSetStore::CF_NAME, DbSpendSetStore::configure_cf)
            .build()
            .unwrap()
    };
    if let Some(dir) = std::env::var_os(CHILD_DIR) {
        let path = std::path::PathBuf::from(dir).join("consensus-test");
        assert!(!path.exists());
        let db = open(path, true);
        let consensus = TestConsensus::with_db(db, &config, async_channel::unbounded().0);
        let mut batch = WriteBatch::default();
        consensus.pruning_meta_stores.write().set_pruning_utxoset_stable_flag(&mut batch, false).unwrap();
        consensus.db.write(batch).unwrap();
        let mut import = consensus.open_quhash_import(point).unwrap();
        import.begin_queue(&encode_metadata(&Cursor::initial())).unwrap();
        let result = import.finish(&|| Err(PruningImportError::UtxoSetImportError("reset failure".into())));
        assert!(matches!(result, Err(PruningImportError::UtxoSetImportError(ref err)) if err == "reset failure"), "{result:?}");
        assert!(!consensus.is_pruning_utxoset_stable());
        assert!(super::check_resume(&consensus.db, &config).unwrap());
        std::process::exit(37);
    }
    let dir = tempfile::tempdir().unwrap();
    let status = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "consensus::quhash_import::tests::process_exit_before_index_publication_preserves_a_retryable_checkpoint",
            "--nocapture",
        ])
        .env(CHILD_DIR, dir.path())
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(37));

    config.process_genesis = false;
    let path = dir.path().join("consensus-test");
    // A failed publication batch must not clear the checkpoint or let
    // either the current or a new metadata reader see a stable state.
    {
        use super::PruningMetaStores;
        use kaspa_database::prelude::CachePolicy;
        let db = ConnBuilder::default()
            .with_db_path(path.clone())
            .with_files_limit(10)
            .with_create_if_missing(false)
            .with_create_missing_column_families(false)
            .with_column_family(DbSpendSetStore::CF_NAME, DbSpendSetStore::configure_cf)
            .build_readonly()
            .unwrap();
        let mut meta = PruningMetaStores::new(db.clone(), CachePolicy::Empty);
        assert!(!meta.try_stable().unwrap());
        let mut batch = WriteBatch::default();
        super::clear_index(&mut batch);
        batch.delete(super::CHECKPOINT.as_ref());
        assert!(matches!(meta.publish_import(&db, batch), Err(kaspa_database::prelude::StoreError::DbError(_))));
        assert!(!meta.try_stable().unwrap());
        assert!(super::check_resume(&db, &config).unwrap());
    }
    let db = open(path.clone(), false);
    assert!(super::check_resume(&db, &config).unwrap());
    let consensus = TestConsensus::with_db(db, &config, async_channel::unbounded().0);
    assert!(!consensus.is_pruning_utxoset_stable());
    let import = consensus.open_quhash_import(point).unwrap();
    assert_eq!(import.queue_start(), None);
    let resets = std::cell::Cell::new(0);
    import
        .finish(&|| {
            assert!(!consensus.is_pruning_utxoset_stable());
            assert_eq!(consensus.pruning_meta_stores.read().utxoset_position().unwrap(), point);
            resets.set(resets.get() + 1);
            Ok(())
        })
        .unwrap();
    assert_eq!(resets.get(), 1);
    assert!(consensus.is_pruning_utxoset_stable());
    assert!(!super::has_checkpoint(&consensus.db).unwrap());
    let generation = consensus.utxo_set_generation();
    drop(consensus);
    let reopened = TestConsensus::with_db(open(path, false), &config, async_channel::unbounded().0);
    assert!(reopened.is_pruning_utxoset_stable());
    assert_ne!(generation, reopened.utxo_set_generation());
    assert_eq!(reopened.block_queue_store.block_cursor(point).unwrap(), Cursor::initial());
    assert!(!super::has_checkpoint(&reopened.db).unwrap());
}

// The child processes exit while partial data is still buffered. Only the
// checkpoint's database batch is eligible to advance a new process.
#[test]
fn process_exit_between_frames_and_within_a_bucket_replays_only_durable_data() {
    use crate::consensus::factory::configure_consensus_db;
    use kaspa_database::prelude::ConnBuilder;
    use std::process::Command;

    const CHILD_DIR: &str = "QASPA_QUHASH_QUEUE_TEST_DIR";
    const PHASE: &str = "QASPA_QUHASH_QUEUE_TEST_PHASE";
    let rows = [record(2, 256), record(2, 1), record(0xff, 0)];
    let mut cursor = Cursor::initial();
    let (oldest, oldest_tail) = seal_frame(cursor.head_hash, &[creation(&rows[0]), creation(&rows[1])]);
    let (newest, newest_tail) = seal_frame(oldest_tail, &[creation(&rows[2])]);
    cursor.tail_hash = newest_tail;
    cursor.frame_count = 2;
    cursor.length = 3;
    cursor.next_seq = 2;
    let metadata = encode_metadata(&cursor);
    let oldest_bytes = frame_bytes(&oldest);
    let newest_bytes = frame_bytes(&newest);
    let open = |dir: &std::path::Path, fresh: bool| {
        let mut config = ConfigBuilder::new(PqProfile::Testnet3.params()).build();
        config.process_genesis = fresh;
        let builder = ConnBuilder::default().with_db_path(dir.join("consensus-test")).with_files_limit(10);
        let db = configure_consensus_db(builder, &config.params, fresh).build().unwrap();
        TestConsensus::with_db(db, &config, async_channel::unbounded().0)
    };
    if let Some(dir) = std::env::var_os(CHILD_DIR) {
        let phase = std::env::var(PHASE).unwrap();
        let consensus = open(std::path::Path::new(&dir), phase == "start");
        let point =
            if phase == "start" { prepare_point(&consensus, &cursor) } else { consensus.resumed_quhash_import().unwrap().unwrap() };
        let mut import = consensus.open_quhash_import(point).unwrap();
        assert!(!consensus.is_pruning_utxoset_stable());
        match phase.as_str() {
            "start" => {
                assert_eq!(import.queue_start(), Some(0));
                import.begin_queue(&metadata).unwrap();
                import.append_queue(&newest_bytes[..LINK_SIZE + 10]).unwrap();
            }
            "event" => {
                assert_eq!(import.queue_start(), Some(0));
                import.begin_queue(&metadata).unwrap();
                import.append_queue(&[&newest_bytes[..], &oldest_bytes[..LINK_SIZE / 2]].concat()).unwrap();
            }
            "link" => {
                assert_eq!(import.queue_start(), Some(1));
                assert_eq!(import.begin_queue(&metadata).unwrap(), oldest_bytes.len() as u64);
                import.append_queue(&oldest_bytes).unwrap();
                assert_eq!(import.begin_utxo_range(), Some(0..128));
                import.append_utxos(&rows[1..2]).unwrap();
            }
            _ => unreachable!(),
        }
        std::process::exit(38);
    }
    let dir = tempfile::tempdir().unwrap();
    for phase in ["start", "event", "link"] {
        let status = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "consensus::quhash_import::tests::process_exit_between_frames_and_within_a_bucket_replays_only_durable_data",
            ])
            .env(CHILD_DIR, dir.path())
            .env(PHASE, phase)
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(38), "interruption at {phase}");
    }
    let consensus = open(dir.path(), false);
    let point = consensus.resumed_quhash_import().unwrap().unwrap();
    let mut import = consensus.open_quhash_import(point).unwrap();
    assert_eq!(import.queue_start(), None);
    assert_eq!(import.begin_utxo_range(), Some(1..128));
    import.append_utxos(&rows).unwrap();
    import.end_utxo_range().unwrap();
    super::reconcile(&consensus.db, cursor, cursor.commitment(), &consensus.is_consensus_exiting, true).unwrap();
    assert!(!consensus.is_pruning_utxoset_stable());
}

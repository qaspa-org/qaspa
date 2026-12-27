use super::{ActiveQueue, create, digest, spend};
use crate::{
    ActiveFrameStore, ActiveFrameStoreReader, BlockQueueStore, DbActiveFrameStore, DbBlockQueueStore, DbFrameDataStore,
    DbSpendSetStore, FrameDataStore, QueueDiff, SpendSetStore,
    memory::{MemoryActiveFrameStore, MemorySpendSetStore},
};
use kaspa_database::{
    create_temp_db,
    prelude::{CachePolicy, ConnBuilder, DB, StoreError, StoreResultExt, StoreResultUnitExt},
    utils::get_kaspa_tempdir,
};
use kaspa_quhash::{Cursor, Queue, QueueUpdate, SpendDiff};
use kaspa_utils::mem_size::MemMode;
use rocksdb::WriteBatch;
use std::{ops::Range, sync::Arc};

fn append(parent: Cursor, i: u8) -> QueueUpdate {
    Queue::new(parent, &ActiveQueue::default()).apply(&[create(i)]).unwrap()
}

#[test]
fn siblings_share_a_persisted_frame_but_block_keys_are_unique() {
    let (_lifetime, db) = create_temp_db!(ConnBuilder::default().with_files_limit(10));
    let blocks = DbBlockQueueStore::new(db.clone(), CachePolicy::Count(2));
    let frames = DbFrameDataStore::new(db.clone(), CachePolicy::Empty);
    let a = append(Cursor::initial(), 1);
    let mut batch = WriteBatch::default();
    frames.insert_batch(&mut batch, 0, a.cursor.tail_hash, a.frame.unwrap()).unwrap();
    blocks.insert_batch(&mut batch, 1.into(), a.cursor).unwrap();
    db.write(batch).unwrap();

    let b = append(Cursor::initial(), 1);
    let mut batch = WriteBatch::default();
    let duplicate = frames.insert_batch(&mut batch, 0, b.cursor.tail_hash, b.frame.unwrap());
    assert!(matches!(duplicate, Err(StoreError::KeyAlreadyExists(_))));
    duplicate.idempotent().unwrap();
    let duplicate = blocks.insert_batch(&mut batch, 1.into(), b.cursor);
    assert!(matches!(duplicate, Err(StoreError::HashAlreadyExists(hash)) if hash == 1.into()));
    assert!(batch.is_empty());
    blocks.insert_batch(&mut batch, 2.into(), b.cursor).unwrap();
    db.write(batch).unwrap();
    assert_eq!(blocks.block_cursor(1.into()).unwrap(), blocks.block_cursor(2.into()).unwrap());
}

#[test]
fn pruning_keeps_the_boundary_and_invalidates_cached_forks() {
    let (_lifetime, db) = create_temp_db!(ConnBuilder::default().with_files_limit(10));
    let blocks = DbBlockQueueStore::new(db.clone(), CachePolicy::Count(1));
    let frames = DbFrameDataStore::new(db.clone(), CachePolicy::Tracked { max_size: 9, min_items: 0, mem_mode: MemMode::Units });
    let a = append(Cursor::initial(), 1);
    let b = append(Cursor::initial(), 2);
    let c = append(a.cursor, 3);
    let mut batch = WriteBatch::default();
    for (block, update) in [(1, a), (2, b), (3, c)] {
        let cursor = update.cursor;
        frames
            .insert_batch(
                &mut batch,
                cursor.next_seq.checked_sub(1).expect("queue arithmetic out of range"),
                cursor.tail_hash,
                update.frame.unwrap(),
            )
            .unwrap();
        blocks.insert_batch(&mut batch, block.into(), cursor).unwrap();
    }
    db.write(batch).unwrap();
    let a = blocks.block_cursor(1.into()).unwrap();
    let b = blocks.block_cursor(2.into()).unwrap();
    let c = blocks.block_cursor(3.into()).unwrap();
    let head = frames.frame(1, c.tail_hash).unwrap();

    let mut batch = WriteBatch::default();
    blocks.delete_batch(&mut batch, 1.into()).unwrap();
    frames.prune_below(&mut batch, 1).unwrap();
    db.write(batch).unwrap();
    blocks.invalidate_cache();
    frames.invalidate_cache();
    assert!(blocks.block_cursor(1.into()).optional().unwrap().is_none());
    assert_eq!(blocks.block_cursor(2.into()).unwrap(), b);
    for tail in [a.tail_hash, b.tail_hash] {
        assert!(frames.frame(0, tail).optional().unwrap().is_none());
    }
    assert_eq!(head.events(), frames.frame(1, c.tail_hash).unwrap().events());
    assert_eq!(head.prev_tail(), a.tail_hash);
}

#[test]
fn oversized_frame_is_readable_after_cache_eviction() {
    let (_lifetime, db) = create_temp_db!(ConnBuilder::default().with_files_limit(10));
    let frames = DbFrameDataStore::new(db.clone(), CachePolicy::Tracked { max_size: 2, min_items: 0, mem_mode: MemMode::Units });
    let a = append(Cursor::initial(), 1);
    let mut batch = WriteBatch::default();
    frames.insert_batch(&mut batch, 0, a.cursor.tail_hash, a.frame.unwrap()).unwrap();
    db.write(batch).unwrap();

    let first = frames.frame(0, a.cursor.tail_hash).unwrap();
    let second = frames.frame(0, a.cursor.tail_hash).unwrap();
    assert_eq!(first.events(), second.events());
    assert!(!Arc::ptr_eq(&first, &second));
}

#[test]
fn active_frame_changes_match_memory() {
    let (_lifetime, db) = create_temp_db!(ConnBuilder::default().with_files_limit(10));
    let mut active = DbActiveFrameStore::new(db.clone(), CachePolicy::Count(8));
    let mut memory = MemoryActiveFrameStore::default();

    // Old suffix, replacement tails, expected number of puts and point deletes.
    let changes: &[(Range<u64>, &[u8], usize)] = &[
        (254..254, &[1, 2, 3], 3),
        (257..257, &[4], 1),    // Append
        (256..258, &[5, 6], 2), // Replace in place
        (257..258, &[7, 8], 2), // Longer fork
        (259..259, &[], 0),     // Unchanged sink
        (258..259, &[], 1),     // Roll back
        (255..258, &[9], 3),    // Shorter fork
    ];
    for (old_suffix, tails, writes) in changes {
        let tails = tails.iter().copied().map(digest).collect::<Vec<_>>();
        let mut batch = WriteBatch::default();
        memory.apply_changes(&mut batch, old_suffix.clone(), &tails).unwrap();
        active.apply_changes(&mut batch, old_suffix.clone(), &tails).unwrap();
        assert_eq!(batch.len(), *writes);
        db.write(batch).unwrap();
        active.invalidate_cache();
        for seq in 254..260 {
            assert_eq!(active.active_tail(seq).optional().unwrap(), memory.active_tail(seq).optional().unwrap());
        }
    }
}

#[test]
fn active_frame_reorg_and_pruning_survive_reopen() {
    let dir = get_kaspa_tempdir().expect("failed to create test directory");
    let open = |create| {
        ConnBuilder::default().with_db_path(dir.path().to_owned()).with_create_if_missing(create).with_files_limit(10).build().unwrap()
    };
    {
        let db = open(true);
        let mut active = DbActiveFrameStore::new(db.clone(), CachePolicy::Count(4));
        let mut batch = WriteBatch::default();
        active.apply_changes(&mut batch, 255..255, &[digest(1), digest(2), digest(3)]).unwrap();
        db.write(batch).unwrap();

        // Overwrite 256 and detach 257, then prune 255 across the byte boundary.
        let mut batch = WriteBatch::default();
        active.apply_changes(&mut batch, 256..258, &[digest(4)]).unwrap();
        active.prune_below(&mut batch, 256).unwrap();
        db.write(batch).unwrap();
        assert_eq!(active.active_tail(255).optional().unwrap(), None);
        assert_eq!(active.active_tail(256).unwrap(), digest(4));
        assert_eq!(active.active_tail(257).optional().unwrap(), None);
    }
    let active = DbActiveFrameStore::new(open(false), CachePolicy::Empty);
    assert_eq!(active.active_tail(255).optional().unwrap(), None);
    assert_eq!(active.active_tail(256).unwrap(), digest(4));
    assert_eq!(active.active_tail(257).optional().unwrap(), None);
}

fn open_spend_db(path: &std::path::Path, create: bool) -> Arc<DB> {
    ConnBuilder::default()
        .with_db_path(path.to_owned())
        .with_files_limit(10)
        .with_create_if_missing(create)
        .with_column_family(DbSpendSetStore::CF_NAME, DbSpendSetStore::configure_cf)
        .with_create_missing_column_families(create)
        .build()
        .unwrap()
}

#[test]
fn spend_markers_match_memory() {
    let dir = get_kaspa_tempdir().expect("failed to create test directory");
    let db = open_spend_db(dir.path(), true);
    let cf = db.cf_handle(DbSpendSetStore::CF_NAME).unwrap();
    let mut spends = DbSpendSetStore::new(db.clone());
    let mut memory = MemorySpendSetStore::default();
    let queries = [3, 1, 2, 3, 4, 1].map(digest);
    assert_eq!(spends.is_spent_batch(&[]).len(), 0);

    // Mix hits, misses and duplicates across inserts, deletes and a restored marker.
    for (added, removed) in [(vec![1, 3], vec![]), (vec![2], vec![1]), (vec![1], vec![2, 3])] {
        let diff = || SpendDiff {
            added: added.iter().copied().map(digest).collect(),
            removed: removed.iter().copied().map(digest).collect(),
        };
        let mut batch = WriteBatch::default();
        memory.apply_spends(&mut batch, diff()).unwrap();
        spends.apply_spends(&mut batch, diff()).unwrap();
        db.write(batch).unwrap();
        db.flush_cf(&cf).unwrap();

        let answers = spends.is_spent_batch(&queries);
        assert_eq!(answers.len(), queries.len());
        assert!(answers.map(Result::unwrap).eq(memory.is_spent_batch(&queries).map(Result::unwrap)));
        for key in &queries {
            assert_eq!(spends.is_spent(key).unwrap(), memory.is_spent(key).unwrap());
        }
    }
    assert_eq!(db.get_cf(&cf, digest(1).as_bytes()).unwrap(), Some(vec![]));
    assert_eq!(db.get(digest(1).as_bytes()).unwrap(), None);
}

#[test]
fn active_frames_and_spends_reopen_together() {
    let dir = get_kaspa_tempdir().expect("failed to create test directory");
    let mut queue = ActiveQueue::default();
    let creates = (1..=7).map(create).collect::<Vec<_>>();
    let parent = queue.publish_block(1.into(), Cursor::initial(), &creates);
    // Six inspections leave +7 at the head, so -7 contributes a marker.
    let child = Queue::new(parent, &queue).apply(&[spend(7)]).unwrap();

    let make_batch = |db: &Arc<DB>| {
        let mut active = DbActiveFrameStore::new(db.clone(), CachePolicy::Count(2));
        let mut spends = DbSpendSetStore::new(db.clone());
        let mut diff = QueueDiff::new(0);
        diff.attach(&parent, &SpendDiff::default());
        diff.attach(&child.cursor, &child.spends);
        let mut batch = WriteBatch::default();
        diff.write_batch(&mut active, &mut spends, &mut batch).unwrap();
        (batch, active, spends)
    };

    // Reopen after discarding the batch so the active frame cache cannot mask a missing write.
    {
        let db = open_spend_db(dir.path(), true);
        let (batch, active, spends) = make_batch(&db);
        drop(batch);
        assert_eq!(active.active_tail(1).optional().unwrap(), None);
        assert!(!spends.is_spent(&digest(7)).unwrap());
    }
    {
        let db = open_spend_db(dir.path(), false);
        let active = DbActiveFrameStore::new(db.clone(), CachePolicy::Empty);
        assert_eq!(active.active_tail(1).optional().unwrap(), None);
        assert!(!DbSpendSetStore::new(db.clone()).is_spent(&digest(7)).unwrap());
        db.write(make_batch(&db).0).unwrap();
    }

    let db = open_spend_db(dir.path(), false);
    let active = DbActiveFrameStore::new(db.clone(), CachePolicy::Empty);
    assert_eq!(active.active_tail(1).unwrap(), child.cursor.tail_hash);
    assert!(DbSpendSetStore::new(db).is_spent(&digest(7)).unwrap());
}

#[test]
fn clear_spend_markers_in_batch() {
    let dir = get_kaspa_tempdir().expect("failed to create test directory");
    let db = open_spend_db(dir.path(), true);
    let mut spends = DbSpendSetStore::new(db.clone());

    let mut batch = WriteBatch::default();
    let markers = [digest(0), digest(127), digest(255)];
    spends.apply_spends(&mut batch, SpendDiff { added: markers.into_iter().collect(), ..Default::default() }).unwrap();
    db.write(batch).unwrap();

    let mut batch = WriteBatch::default();
    spends.clear_batch(&mut batch);
    assert!(spends.is_spent_batch(&markers).all(Result::unwrap));
    db.write(batch).unwrap();
    assert!(!spends.is_spent_batch(&markers).any(Result::unwrap));
}

#[test]
fn conflicting_immutable_frame_is_never_an_idempotent_duplicate() {
    let (_lifetime, db) = create_temp_db!(ConnBuilder::default().with_files_limit(10));
    let frames = DbFrameDataStore::new(db.clone(), CachePolicy::Count(2));
    let blocks = DbBlockQueueStore::new(db.clone(), CachePolicy::Count(2));
    let mut batch = WriteBatch::default();
    let a = append(Cursor::initial(), 1);
    let frame = a.frame.unwrap();
    let prev = frame.prev_tail();
    let root = frame.frame_root();
    frames.insert_batch(&mut batch, 0, a.cursor.tail_hash, frame).unwrap();
    blocks.insert_batch(&mut batch, 1.into(), a.cursor).unwrap();
    let check = |batch: &mut WriteBatch| {
        let frame = |id| kaspa_quhash::Frame::from_storage(prev, root, &[create(id)]);
        assert!(matches!(blocks.insert_batch(batch, 1.into(), a.cursor), Err(StoreError::HashAlreadyExists(_))));
        frames.insert_batch(batch, 0, a.cursor.tail_hash, frame(1)).idempotent().unwrap();
        assert!(matches!(
            frames.insert_batch(batch, 0, a.cursor.tail_hash, frame(2)).idempotent(),
            Err(StoreError::DataInconsistency(_))
        ));
    };
    check(&mut batch);
    assert_eq!(batch.len(), 2);
    db.write(batch).unwrap();
    check(&mut WriteBatch::default());
    assert_eq!(frames.frame(0, a.cursor.tail_hash).unwrap().events(), &[create(1)]);
}

#[test]
fn rejected_history_and_active_batch_has_no_cache_side_effects_and_retries_once() {
    let dir = get_kaspa_tempdir().expect("failed to create test directory");
    let a = append(Cursor::initial(), 1);
    let b = append(Cursor::initial(), 2).cursor;
    {
        let db = open_spend_db(dir.path(), true);
        let mut batch = WriteBatch::default();
        DbFrameDataStore::new(db.clone(), CachePolicy::Empty)
            .insert_batch(&mut batch, 0, a.cursor.tail_hash, a.frame.unwrap())
            .unwrap();
        DbBlockQueueStore::new(db.clone(), CachePolicy::Empty).insert_batch(&mut batch, 1.into(), a.cursor).unwrap();
        DbActiveFrameStore::new(db.clone(), CachePolicy::Empty).apply_changes(&mut batch, 0..0, &[a.cursor.tail_hash]).unwrap();
        db.write(batch).unwrap();
    }
    let attempt = |db: Arc<DB>, readonly: bool| {
        let policy = CachePolicy::Count(4);
        let frames = DbFrameDataStore::new(db.clone(), policy);
        let blocks = DbBlockQueueStore::new(db.clone(), policy);
        let mut active = DbActiveFrameStore::new(db.clone(), policy);
        let mut spends = DbSpendSetStore::new(db.clone());
        let check = |frames: &DbFrameDataStore,
                     blocks: &DbBlockQueueStore,
                     active: &DbActiveFrameStore,
                     spends: &DbSpendSetStore,
                     updated: bool| {
            assert_eq!(frames.frame(0, a.cursor.tail_hash).unwrap().events(), &[create(1)]);
            assert_eq!(blocks.block_cursor(1.into()).unwrap(), a.cursor);
            assert_eq!(frames.frame(0, b.tail_hash).optional().unwrap().is_some(), updated);
            assert_eq!(blocks.block_cursor(2.into()).optional().unwrap(), updated.then_some(b));
            assert_eq!(active.active_tail(0).unwrap(), if updated { b.tail_hash } else { a.cursor.tail_hash });
            assert_eq!(spends.is_spent(&digest(7)).unwrap(), updated);
        };
        check(&frames, &blocks, &active, &spends, false);
        let mut batch = WriteBatch::default();
        frames.insert_batch(&mut batch, 0, b.tail_hash, append(Cursor::initial(), 2).frame.unwrap()).unwrap();
        blocks.insert_batch(&mut batch, 2.into(), b).unwrap();
        active.apply_changes(&mut batch, 0..1, &[b.tail_hash]).unwrap();
        spends.apply_spends(&mut batch, SpendDiff { added: [digest(7)].into_iter().collect(), ..Default::default() }).unwrap();
        check(&frames, &blocks, &active, &spends, false);
        if readonly {
            assert!(db.write(batch).is_err());
        } else {
            db.write(batch).unwrap();
            frames.invalidate_cache();
            blocks.invalidate_cache();
            active.invalidate_cache();
        }
        check(&frames, &blocks, &active, &spends, !readonly);
        check(
            &DbFrameDataStore::new(db.clone(), CachePolicy::Empty),
            &DbBlockQueueStore::new(db.clone(), CachePolicy::Empty),
            &DbActiveFrameStore::new(db.clone(), CachePolicy::Empty),
            &DbSpendSetStore::new(db),
            !readonly,
        );
    };
    let db = ConnBuilder::default()
        .with_db_path(dir.path().to_owned())
        .with_files_limit(10)
        .with_column_family(DbSpendSetStore::CF_NAME, DbSpendSetStore::configure_cf)
        .build_readonly()
        .unwrap();
    attempt(db, true);
    attempt(open_spend_db(dir.path(), false), false);
    let db = open_spend_db(dir.path(), false);
    assert_eq!(DbActiveFrameStore::new(db.clone(), CachePolicy::Empty).active_tail(0).unwrap(), b.tail_hash);
    assert!(DbSpendSetStore::new(db).is_spent(&digest(7)).unwrap());
}

#[test]
fn reopened_partial_frame_drains_and_reinserts_at_the_next_ordinal() {
    let dir = get_kaspa_tempdir().expect("failed to create test directory");
    let mut memory = ActiveQueue::default();
    let initial = (1..=7).map(create).collect::<Vec<_>>();
    let mut parent = Cursor::initial();
    for (round, events) in [initial.clone(), vec![spend(7)], (1..=6).map(spend).collect(), vec![create(8)]].into_iter().enumerate() {
        // Reopen every handle before computing the next update.
        let db = open_spend_db(dir.path(), round == 0);
        let blocks = DbBlockQueueStore::new(db.clone(), CachePolicy::Count(1));
        let frames = DbFrameDataStore::new(db.clone(), CachePolicy::Tracked { max_size: 2, min_items: 0, mem_mode: MemMode::Units });
        let mut active = DbActiveFrameStore::new(db.clone(), CachePolicy::Count(1));
        let mut spends = DbSpendSetStore::new(db.clone());
        if round > 0 {
            assert_eq!(blocks.block_cursor((round as u64).into()).unwrap(), parent);
        }
        if round == 2 {
            assert_eq!(parent.skip, 6);
            assert_eq!(frames.frame(0, active.active_tail(0).unwrap()).unwrap().events(), initial);
            assert!(spends.is_spent(&digest(7)).unwrap());
        }
        if round == 3 {
            assert_eq!((parent.length, parent.next_seq), (0, 2));
            assert_eq!(parent.tail_hash, active.active_tail(1).unwrap());
            assert!(!spends.is_spent(&digest(7)).unwrap());
        }
        let mut diff = QueueDiff::new(parent.next_seq);
        let view = crate::QueueView::new(&frames, &active, &spends, &diff).prefetch(&parent, &events).unwrap();
        let update = Queue::new(parent, &view).apply(&events).unwrap();
        let block = (round as u64 + 1).into();
        let expected = memory.publish_block(block, parent, &events);
        assert_eq!(update.cursor, expected);
        let mut batch = WriteBatch::default();
        if let Some(frame) = update.frame {
            frames.insert_batch(&mut batch, parent.next_seq, expected.tail_hash, frame).unwrap();
        }
        blocks.insert_batch(&mut batch, block, expected).unwrap();
        diff.attach(&update.cursor, &update.spends);
        diff.write_batch(&mut active, &mut spends, &mut batch).unwrap();
        db.write(batch).unwrap();
        parent = expected;
    }
    let db = open_spend_db(dir.path(), false);
    assert_eq!(DbBlockQueueStore::new(db.clone(), CachePolicy::Empty).block_cursor(4.into()).unwrap(), parent);
    assert_eq!(DbActiveFrameStore::new(db, CachePolicy::Empty).active_tail(2).unwrap(), parent.tail_hash);
}

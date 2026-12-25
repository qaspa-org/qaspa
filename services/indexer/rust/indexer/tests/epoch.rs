//! Writer ownership epochs (review 4914538088): a write unit binds to the epoch it started under, so a unit begun
//! before this process's lock session ended never commits after the lock was taken again, even if no other writer
//! holds it by then (A -> B -> A). After the lock is taken again the binding is verified again and the raw walk starts
//! over from the durable cursor, remembering nothing (owner decision 14 December 2026). Real PostgreSQL sessions:
//! the lock session is ended with `pg_terminate_backend` while the unit's transaction is open. Disposable database.
mod common;

use common::TestDb;
use common::chain::{hex_of, origin};
use common::plan::*;
use kaspa_rpc_core::{GetBlocksResponse, RpcBlock, RpcHash};
use simply_kaspa_database::client::KaspaDbClient;
use simply_kaspa_database::failure::Failure;
use simply_kaspa_indexer::address_mapping::{MapperLimits, OUTPUT_COUNTER_KEY, map_once};
use simply_kaspa_indexer::blocks::fetch_blocks::{RawError, RawSource, RawTiming, SourceLost, raw_pass};
use simply_kaspa_indexer::blocks::process_blocks::RawCluster;
use simply_kaspa_indexer::recovery::{Backoff, Retry};
use simply_kaspa_indexer::vars::{BoundIdentity, record_coverage, set};
use simply_kaspa_indexer::virtual_chain::process_virtual_chain::{Applied, CURSOR_KEY, apply_delta};
use simply_kaspa_signal::signal_handler::SignalHandler;
use sqlx::{Connection, PgConnection};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::Notify;
use tokio::task::JoinHandle;

const PAUSE_ID: i64 = 4242;

/// Holds A's unit inside its open transaction, after its reads and writes and before its fence: a trigger on the
/// unit's `when` write waits for an advisory lock the test holds.
struct Pause(PgConnection);

impl Pause {
    async fn install(db: &TestDb, table: &str, when: &str) -> Pause {
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "CREATE FUNCTION pause() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN \
             PERFORM pg_advisory_xact_lock_shared({PAUSE_ID}); RETURN NEW; END $$; \
             CREATE TRIGGER pause BEFORE INSERT OR UPDATE ON {table} FOR EACH ROW WHEN ({when}) EXECUTE FUNCTION pause();"
        )))
        .execute(&db.pool)
        .await
        .unwrap();
        let mut holder = PgConnection::connect(&db.url).await.unwrap();
        sqlx::query("SELECT pg_advisory_lock($1)").bind(PAUSE_ID).execute(&mut holder).await.unwrap();
        Pause(holder)
    }

    async fn reached(&self, db: &TestDb) {
        let t = Instant::now();
        while !sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS (SELECT 1 FROM pg_locks WHERE locktype = 'advisory' AND NOT granted AND objid = $1)",
        )
        .bind(PAUSE_ID as i32)
        .fetch_one(&db.pool)
        .await
        .unwrap()
        {
            assert!(t.elapsed() < Duration::from_secs(10), "the unit did not reach its paused write");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    async fn release(mut self) {
        sqlx::query("SELECT pg_advisory_unlock($1)").bind(PAUSE_ID).execute(&mut self.0).await.unwrap();
        self.0.close().await.unwrap();
    }
}

async fn terminate(db: &TestDb, pid: i32) {
    sqlx::query("SELECT pg_terminate_backend($1)").bind(pid).execute(&db.pool).await.unwrap();
    let t = Instant::now();
    while sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (SELECT 1 FROM pg_stat_activity WHERE pid = $1) OR EXISTS (SELECT 1 FROM pg_locks WHERE pid = $1)",
    )
    .bind(pid)
    .fetch_one(&db.pool)
    .await
    .unwrap()
    {
        assert!(t.elapsed() < Duration::from_secs(5));
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// A's lock session ends (its pool sessions stay); B takes the lock, runs `b_writes` in one fenced transaction and
/// releases the lock; A's other task takes it again.
async fn another_writer_in_between(db: &TestDb, a: &KaspaDbClient, b_writes: &str) {
    let old = a.writer_session_pid().unwrap();
    terminate(db, old).await;
    let mut b = KaspaDbClient::new(&db.url, 2).await.unwrap();
    b.hold_writer_lock().await.unwrap();
    let epoch = b.epoch();
    let mut tx = b.pool().begin().await.unwrap();
    sqlx::raw_sql(sqlx::AssertSqlSafe(b_writes.to_string())).execute(&mut *tx).await.unwrap();
    b.fence_write(&mut tx, epoch).await.unwrap();
    tx.commit().await.unwrap();
    terminate(db, b.writer_session_pid().unwrap()).await;
    a.restore_writer_lock().await.unwrap();
    assert_ne!(a.writer_session_pid().unwrap(), old, "A holds the lock again, on a new session");
}

const B_WRITES: &str = "INSERT INTO vars (key, value) VALUES ('written_by_b', '1')";

/// A's unit, paused before its fence, across A -> B -> A; returns its outcome.
async fn across_another_writer<T: Send + 'static>(
    db: &TestDb,
    a: &KaspaDbClient,
    pause: Pause,
    unit: JoinHandle<Result<T, Failure>>,
) -> Result<T, Failure> {
    pause.reached(db).await;
    another_writer_in_between(db, a, B_WRITES).await;
    pause.release().await;
    let outcome = tokio::time::timeout(Duration::from_secs(10), unit).await.expect("the unit is stuck").unwrap();
    assert_eq!(var(db, "written_by_b").await.as_deref(), Some("1"), "B wrote in between");
    outcome
}

fn refused_as_stale<T: std::fmt::Debug>(outcome: Result<T, Failure>) {
    let f = outcome.expect_err("a unit begun before the lock was taken again must not commit");
    assert!(f.transient && f.contains("writer epoch ended"), "{f:?}");
}

async fn count(db: &TestDb, table: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {table}"))).fetch_one(&db.pool).await.unwrap()
}

fn staged(names: &[u8]) -> RawCluster {
    let (plan, m, mut cluster) = (plan(), mapper(), RawCluster::default());
    for n in names {
        cluster.add_block(&m, &plan[n]).unwrap();
    }
    cluster
}

/// Mutation M-EP.a (the fence ignores the unit's epoch, as before this fix) fails this test.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn a_raw_unit_begun_before_the_lock_was_taken_again_commits_nothing() {
    let (db, a) = bound().await;
    let pause = Pause::install(&db, "vars", "NEW.key = 'raw_last_block_hash'").await;
    let epoch = a.epoch(); // the walk that staged the cluster started here
    let unit = {
        let a = a.clone();
        tokio::spawn(async move { staged(&[B1, B2, B3]).commit(&a, epoch).await })
    };
    refused_as_stale(across_another_writer(&db, &a, pause, unit).await);
    assert_eq!((count(&db, "blocks").await, count(&db, "transactions").await), (0, 0));
    assert_eq!(var(&db, "raw_last_block_hash").await, None);
    // a unit of the new epoch, staged again from the durable state, commits
    assert_eq!(staged(&[B1, B2, B3]).commit(&a, a.epoch()).await.unwrap().blocks, 3);
    db.drop().await;
}

/// Mutation M-EP.a fails this test.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn a_coverage_write_begun_before_the_lock_was_taken_again_commits_nothing() {
    let (db, a) = bound().await;
    let pause = Pause::install(&db, "vars", "NEW.key = 'coverage_acceptance'").await;
    let unit = {
        let a = a.clone();
        tokio::spawn(async move { record_coverage(&a, "acceptance", "source_unavailable").await })
    };
    refused_as_stale(across_another_writer(&db, &a, pause, unit).await);
    assert_eq!(var(&db, "coverage_acceptance").await, None);
    assert_eq!(var(&db, "index_incomplete_reason").await, None);
    record_coverage(&a, "acceptance", "source_unavailable").await.unwrap();
    assert_eq!(incomplete(&db).await, "source_unavailable");
    db.drop().await;
}

/// Mutation M-EP.a fails this test.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn a_mapping_pass_begun_before_the_lock_was_taken_again_commits_nothing() {
    let (db, a) = bound().await;
    ingest(&a, &[B1, B2, B3]).await;
    let pause = Pause::install(&db, "vars", &format!("NEW.key = '{OUTPUT_COUNTER_KEY}'")).await;
    let unit = {
        let a = a.clone();
        tokio::spawn(async move { map_once(&a, MapperLimits::default()).await })
    };
    refused_as_stale(across_another_writer(&db, &a, pause, unit).await);
    assert_eq!(count(&db, "tx_id_address_mapping").await, 0);
    assert_eq!(var(&db, OUTPUT_COUNTER_KEY).await, None);
    assert!(map_once(&a, MapperLimits::default()).await.unwrap().outputs > 0, "the next pass maps from the durable counters");
    db.drop().await;
}

/// B does not move the cursor, so the durable-cursor check alone would let this unit commit. Mutation M-EP.a fails
/// this test.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn an_acceptance_unit_begun_before_the_lock_was_taken_again_commits_nothing() {
    let (db, a) = bound().await;
    ingest(&a, &[B1, B2, B3]).await;
    let before = state(&db).await;
    let pause = Pause::install(&db, "vars", &format!("NEW.key = '{CURSOR_KEY}'")).await;
    let delta = Ok(accepted(&[(B2, &[CB1]), (B3, &[PAY])], &[]));
    let epoch = a.epoch(); // the pass read the durable cursor here
    let unit = {
        let (a, delta) = (a.clone(), delta.clone());
        tokio::spawn(async move { apply_delta(&a, epoch, &hex_of(GENESIS), &delta).await })
    };
    refused_as_stale(across_another_writer(&db, &a, pause, unit).await);
    assert_eq!(state(&db).await, before, "nothing of the unit is applied");
    let applied = apply_delta(&a, a.epoch(), &hex_of(GENESIS), &delta).await.unwrap();
    assert!(matches!(applied, Applied::Prefix { ref cursor, .. } if *cursor == hex_of(B3)), "{applied:?}");
    db.drop().await;
}

/// One getBlocks page: every block the test released so far (the walk's continuation does not matter here).
#[derive(Clone, Default)]
struct Shared(Arc<Mutex<Vec<RpcBlock>>>);

impl RawSource for Shared {
    async fn page(&mut self, low: RpcHash) -> Result<GetBlocksResponse, SourceLost> {
        // inclusive of low, as the node: from the history start (not a released block) its own block comes first
        let released = self.0.lock().unwrap().clone();
        let blocks: Vec<RpcBlock> = match released.iter().position(|b| b.header.hash == low) {
            Some(from) => released[from..].to_vec(),
            None => std::iter::once(origin(low.as_bytes()[0])).chain(released).collect(),
        };
        Ok(GetBlocksResponse { block_hashes: blocks.iter().map(|b| b.header.hash).collect(), blocks })
    }
    async fn first_tip(&mut self) -> Result<Option<RpcHash>, SourceLost> {
        Ok(None)
    }
}

fn quick() -> Retry {
    Retry { min: Duration::from_millis(10), max: Duration::from_millis(40) }
}

fn fast() -> RawTiming {
    RawTiming {
        cluster_initial: 3600,
        cluster_synced: 5,
        idle_poll: Duration::from_millis(10),
        cluster_wait: Duration::from_millis(10),
        max_queue: Duration::from_secs(10),
        cluster_bytes: 256 << 20,
    }
}

async fn stored(db: &TestDb) -> Vec<String> {
    sqlx::query_scalar("SELECT hash FROM blocks ORDER BY daa_score").fetch_all(&db.pool).await.unwrap()
}

async fn until_stored(db: &TestDb, names: &[u8]) {
    let want: Vec<String> = names.iter().map(|n| hex_of(*n)).collect();
    let t = Instant::now();
    while stored(db).await != want {
        assert!(t.elapsed() < Duration::from_secs(10), "stored {:?}, expected {want:?}", stored(db).await);
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

fn binding() -> BoundIdentity {
    BoundIdentity { network: "test".into(), expected_genesis: hex_of(GENESIS) }
}

/// What a `pilot.sh reset` followed by another indexer's binding leaves: an empty index bound to the same chain
/// (TRUNCATE instead of DROP SCHEMA, so this process's pooled prepared statements stay valid).
fn reset_and_rebind(network: &str) -> String {
    format!(
        "DO $$ DECLARE t text; BEGIN FOR t IN SELECT tablename FROM pg_tables WHERE schemaname = 'public' \
         AND tablename <> 'goose_db_version' LOOP EXECUTE format('TRUNCATE %I CASCADE', t); END LOOP; END $$; \
         INSERT INTO vars (key, value) VALUES ('network_name', '{network}'), ('history_start_hash', '{g}'), \
         ('history_from_genesis', 'true'), ('expected_genesis_hash', '{g}')",
        g = hex_of(GENESIS)
    )
}

/// The raw walk remembers the blocks it stored (2998c3f8). Another writer resets the index while this process does
/// not hold the lock; after taking it again the walk must not skip the blocks it remembers: its next write is
/// refused and a new walk from the durable cursor stores them again. Mutation M-EP.a (stale walk commits) fails it.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn after_a_reset_in_between_the_raw_walk_stores_the_blocks_it_remembered_again() {
    let (db, a) = bound().await;
    a.verify_binding_on_restore(binding()).unwrap();
    let plan = plan();
    let source = Shared::default();
    source.0.lock().unwrap().extend([B1, B2, B3].map(|n| plan[&n].clone()));
    let signal = SignalHandler::new();
    // the raw follower: a pass, then after a transient failure the lock recovery and a new pass (main `follow_raw`)
    let follower = {
        let (a, mut source, signal) = (a.clone(), source.clone(), signal.clone());
        tokio::spawn(async move {
            let (mut backoff, mut passes) = (Backoff::new(quick()), 0);
            loop {
                passes += 1;
                match raw_pass(&mut source, &a, &mapper(), &signal, fast(), &Notify::new()).await {
                    Ok(()) => return passes,
                    Err(RawError::Database(_)) if !backoff.recover(&a, Some(&signal)).await.unwrap() => continue,
                    Err(RawError::Database(_)) => return passes,
                    Err(e) => panic!("{e}"),
                }
            }
        })
    };
    until_stored(&db, &[GENESIS, B1, B2, B3]).await; // the history start's own block comes first
    tokio::time::sleep(Duration::from_millis(100)).await; // idle polls: the walk hands nothing out again

    another_writer_in_between(&db, &a, &reset_and_rebind("test")).await;
    assert_eq!(stored(&db).await, Vec::<String>::new(), "B reset the index");
    source.0.lock().unwrap().push(plan[&B4].clone());
    until_stored(&db, &[GENESIS, B1, B2, B3, B4]).await;

    signal.request_shutdown();
    let passes = tokio::time::timeout(Duration::from_secs(10), follower).await.unwrap().unwrap();
    assert_eq!(passes, 2, "the walk of the old epoch ended at its first write; one new walk followed");
    db.drop().await;
}

/// Mutation M-EP.b (no binding verification after the lock is taken again) fails this test.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn a_binding_changed_in_between_is_refused_before_any_write_of_the_new_epoch() {
    let (db, a) = bound().await;
    a.verify_binding_on_restore(binding()).unwrap();
    terminate(&db, a.writer_session_pid().unwrap()).await;
    let mut b = KaspaDbClient::new(&db.url, 2).await.unwrap();
    b.hold_writer_lock().await.unwrap();
    let mut tx = b.pool().begin().await.unwrap();
    sqlx::raw_sql(sqlx::AssertSqlSafe(reset_and_rebind("other"))).execute(&mut *tx).await.unwrap();
    b.fence_write(&mut tx, b.epoch()).await.unwrap();
    tx.commit().await.unwrap();
    terminate(&db, b.writer_session_pid().unwrap()).await;

    let f = a.restore_writer_lock().await.unwrap_err();
    assert!(!f.transient && f.contains("the index binding changed") && f.contains("network other"), "{f:?}");
    let before = db.vars().await;
    let mut tx = a.pool().begin().await.unwrap();
    set(&mut tx, "written_by_a", "1").await.unwrap();
    assert!(a.fence_write(&mut tx, a.epoch()).await.is_err(), "no write of the new epoch before the binding is verified");
    drop(tx);
    assert!(record_coverage(&a, "acceptance", "source_unavailable").await.is_err());
    assert_eq!(db.vars().await, before);
    db.drop().await;
}

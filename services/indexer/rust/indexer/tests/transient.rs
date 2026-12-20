//! A failed write unit is either transient (retried from the durable state, the process keeps running) or an
//! invariant violation (the task ends, the process exits nonzero): owner decision of 14 December 2026, I3 follow-up.
//! The failures are real PostgreSQL errors raised inside the unit by a trigger, or a terminated server session.
//! Disposable database.
mod common;

use common::TestDb;
use common::chain::{block, h, hex_of, origin, tx};
use common::plan::*;
use kaspa_rpc_core::{GetBlocksResponse, RpcHash};
use simply_kaspa_database::client::KaspaDbClient;
use simply_kaspa_database::failure::Failure;
use simply_kaspa_indexer::blocks::fetch_blocks::{RawError, RawSource, RawTiming, RawWalk, SourceLost, run_raw};
use simply_kaspa_indexer::recovery::Retry;
use simply_kaspa_indexer::virtual_chain::process_virtual_chain::run_acceptance;
use simply_kaspa_signal::signal_handler::SignalHandler;
use sqlx::Connection;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Notify;
use tokio::task::JoinHandle;

const SPEND_CHAIN: &[(u8, &[u8])] = &[(B1, &[]), (B2, &[CB1]), (B3, &[PAY]), (B4, &[SPEND])];

fn quick() -> Retry {
    Retry { min: Duration::from_millis(10), max: Duration::from_millis(40) }
}

/// A trigger on `table` whose n-th firing (a sequence: it is not rolled back with the failing unit) runs `action`
/// for n in `nth`. `when` restricts the rows.
async fn inject(db: &TestDb, table: &str, when: &str, actions: &[(i64, &str)]) {
    let cases: String = actions.iter().map(|(n, a)| format!("IF n = {n} THEN {a}; END IF; ")).collect();
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        "CREATE SEQUENCE injected; \
         CREATE FUNCTION inject() RETURNS trigger LANGUAGE plpgsql AS $$ DECLARE n bigint; BEGIN \
         n := nextval('injected'); {cases} RETURN NEW; END $$; \
         CREATE TRIGGER inject BEFORE INSERT OR UPDATE ON {table} FOR EACH ROW WHEN ({when}) EXECUTE FUNCTION inject();"
    )))
    .execute(&db.pool)
    .await
    .unwrap();
}

async fn fired(db: &TestDb) -> i64 {
    sqlx::query_scalar("SELECT last_value FROM injected").fetch_one(&db.pool).await.unwrap()
}

const CURSOR_WRITE: &str = "NEW.key = 'vspc_last_start_hash'";
const SERIALIZATION: &str = "RAISE EXCEPTION 'injected' USING ERRCODE = 'serialization_failure'";
const CONNECTION_LOSS: &str = "PERFORM pg_terminate_backend(pg_backend_pid())";
const UNIQUE: &str = "RAISE EXCEPTION 'injected' USING ERRCODE = 'unique_violation'";

fn acceptance(w: &KaspaDbClient) -> (JoinHandle<Result<(), String>>, Arc<Notify>) {
    let wake = Arc::new(Notify::new());
    let (w, mut node, wake2) = (w.clone(), PlanNode::new(), wake.clone());
    node.select(SPEND_CHAIN);
    let task = tokio::spawn(async move { run_acceptance(&mut node, &w, &wake2, quick()).await });
    wake.notify_one();
    (task, wake)
}

async fn until_cursor(db: &TestDb, block: u8, task: &JoinHandle<Result<(), String>>) {
    let t = Instant::now();
    while cursor(db).await != hex_of(block) {
        assert!(!task.is_finished(), "acceptance ended");
        assert!(t.elapsed() < Duration::from_secs(10), "the cursor did not reach {block}");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

async fn ended(task: JoinHandle<Result<(), String>>) -> String {
    tokio::time::timeout(Duration::from_secs(10), task).await.expect("the task kept running").unwrap().unwrap_err()
}

/// Mutation M-I3F.a (a transient acceptance failure ends the task, as in I3) fails this test.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn a_lost_connection_or_serialization_failure_during_acceptance_is_retried_from_the_durable_cursor() {
    let (clean_db, cw) = bound().await;
    ingest(&cw, &[B1, B2, B3, B4]).await;
    let (task, _) = acceptance(&cw);
    until_cursor(&clean_db, B4, &task).await;
    task.abort();
    let clean = state(&clean_db).await;

    let (db, w) = bound().await;
    ingest(&w, &[B1, B2, B3, B4]).await;
    // the server ends the unit's session at its cursor write, then the retry hits a serialization failure
    inject(&db, "vars", CURSOR_WRITE, &[(1, CONNECTION_LOSS), (2, SERIALIZATION)]).await;
    let (task, _) = acceptance(&w);
    until_cursor(&db, B4, &task).await;
    assert!(fired(&db).await >= 3, "both injected failures happened before the applied pass");
    assert!(!task.is_finished(), "a transient failure must not end acceptance");
    assert_eq!(state(&db).await, clean, "nothing of a failed unit was kept; the retry applied it once");
    task.abort();
    db.drop().await;
    clean_db.drop().await;
}

/// By construction for the payload case (I3.2 refusal); mutation M-I3F.b (every failure transient) fails the SQL case.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn an_invariant_violation_ends_acceptance_without_writing() {
    // a stored payload that the selected chain contradicts
    let (db, w) = bound().await;
    ingest(&w, &[B1, B2, B3, B4]).await;
    sqlx::query("UPDATE transactions SET payload = '\\x00ff' WHERE transaction_id = $1")
        .bind(hex_of(CB1))
        .execute(&db.pool)
        .await
        .unwrap();
    let (task, _) = acceptance(&w);
    assert!(ended(task).await.contains("contradicts its observed payload"));
    assert_eq!(state(&db).await.cursor, None);
    db.drop().await;

    // a constraint violation inside the unit is impossible state, not a database outage
    let (db, w) = bound().await;
    ingest(&w, &[B1, B2, B3, B4]).await;
    inject(&db, "vars", CURSOR_WRITE, &[(1, UNIQUE)]).await;
    let (task, _) = acceptance(&w);
    assert!(ended(task).await.contains("injected"));
    assert_eq!(state(&db).await.cursor, None);
    db.drop().await;
}

/// A TCP relay to the database server of `url` (returned: the same URL through the relay). While the flag is set,
/// every client message waits `STALL` before it is passed on: a client that stalls between the statements of a
/// transaction, as a frozen or starved process does. Server messages pass at once.
async fn stalling_relay(url: &str) -> (String, Arc<AtomicBool>) {
    let (scheme, rest) = url.split_once("://").unwrap();
    let (user, rest) = rest.rsplit_once('@').map_or(("", rest), |(u, r)| (u, r));
    let (server, path) = rest.split_once('/').unwrap();
    let server = server.to_string();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let relay = listener.local_addr().unwrap();
    let stalling = Arc::new(AtomicBool::new(false));
    let flag = stalling.clone();
    tokio::spawn(async move {
        while let Ok((client, _)) = listener.accept().await {
            let (server, flag) = (TcpStream::connect(&server).await.unwrap(), flag.clone());
            let ((mut client_rx, mut client_tx), (mut server_rx, mut server_tx)) = (client.into_split(), server.into_split());
            tokio::spawn(async move {
                let mut buf = vec![0u8; 64 << 10];
                while let Ok(n @ 1..) = client_rx.read(&mut buf).await {
                    if flag.load(Ordering::SeqCst) {
                        tokio::time::sleep(STALL).await;
                    }
                    if server_tx.write_all(&buf[..n]).await.is_err() {
                        break;
                    }
                }
            });
            tokio::spawn(async move { tokio::io::copy(&mut server_rx, &mut client_tx).await });
        }
    });
    let at = if user.is_empty() { String::new() } else { format!("{user}@") };
    (format!("{scheme}://{at}{relay}/{path}"), stalling)
}

const STALL: Duration = Duration::from_millis(50);
/// For the rest of the transaction: the server ends the session once the client stalls between two statements.
const IDLE_TIMEOUT: &str = "PERFORM set_config('idle_in_transaction_session_timeout', '10ms', true)";

/// Review 17 December 2026: the server ending a session for idling in a transaction (SQLSTATE 25P03,
/// `idle_in_transaction_session_timeout` of `SESSION_TIMEOUTS`) is a stalled process, not an invariant violation.
/// The timeout really expires here: the client stalls between statements through a relay. Mutation M-G8.c (25P03
/// not transient) fails both parts.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn a_transaction_the_server_ended_for_idling_is_retried_from_the_durable_cursor() {
    let (clean_db, cw) = bound().await;
    ingest(&cw, &[B1, B2, B3, B4]).await;
    let (task, _) = acceptance(&cw);
    until_cursor(&clean_db, B4, &task).await;
    task.abort();
    let clean = state(&clean_db).await;

    let db = TestDb::current().await;
    bind(&db).await;
    let (url, stalling) = stalling_relay(&db.url).await;

    // the error the server ends such a session with, and its class
    let mut c = sqlx::PgConnection::connect(&url).await.unwrap();
    let mut tx = c.begin().await.unwrap();
    sqlx::query("SELECT set_config('idle_in_transaction_session_timeout', '10ms', true)").execute(&mut *tx).await.unwrap();
    stalling.store(true, Ordering::SeqCst);
    let e = sqlx::query("SELECT 1").execute(&mut *tx).await.unwrap_err();
    stalling.store(false, Ordering::SeqCst);
    assert_eq!(e.as_database_error().and_then(|d| d.code()).as_deref(), Some("25P03"), "{e}");
    assert!(Failure::sql("write", e).transient);
    drop(tx);
    drop(c);

    // inside a write unit: acceptance retries it and applies the chain once
    let mut w = KaspaDbClient::new(&url, 4).await.unwrap();
    w.hold_writer_lock().await.unwrap();
    ingest(&w, &[B1, B2, B3, B4]).await;
    inject(&db, "vars", CURSOR_WRITE, &[(1, IDLE_TIMEOUT)]).await;
    stalling.store(true, Ordering::SeqCst);
    let (task, _) = acceptance(&w);
    let t = Instant::now();
    while cursor(&db).await != hex_of(B4) {
        assert!(!task.is_finished(), "acceptance ended: {}", ended(task).await);
        assert!(t.elapsed() < Duration::from_secs(60), "the cursor did not reach B4");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(fired(&db).await >= 2, "the unit whose session ended was applied again");
    assert!(!task.is_finished(), "a transient failure must not end acceptance");
    assert_eq!(state(&db).await, clean, "nothing of the ended unit was kept; the retry applied it once");
    task.abort();
    db.drop().await;
    clean_db.drop().await;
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

/// Mutation M-I3F.c (a free writer lock after the session ended is refused like a taken one) fails the first part.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn an_ended_writer_session_is_taken_again_but_a_lock_held_by_another_session_is_ownership_loss() {
    let (db, w) = bound().await;
    ingest(&w, &[B1, B2, B3, B4]).await;
    // a database restart ends the lock session; nobody else holds the lock: the fence refuses, the lock is taken again
    let old = w.writer_session_pid().unwrap();
    terminate(&db, old).await;
    let (task, _) = acceptance(&w);
    until_cursor(&db, B4, &task).await;
    assert!(!task.is_finished());
    let new = w.writer_session_pid().unwrap();
    assert_ne!(new, old, "the writer lock is held by a new session");
    task.abort();

    // the session ends and another writer takes the lock: never retried, nothing written
    terminate(&db, new).await;
    let mut other = KaspaDbClient::new(&db.url, 2).await.unwrap();
    other.hold_writer_lock().await.unwrap();
    let before = state(&db).await;
    sqlx::query("DELETE FROM vars WHERE key = 'vspc_last_start_hash'").execute(&db.pool).await.unwrap(); // more to apply
    let (task, _) = acceptance(&w);
    assert_eq!(ended(task).await, "indexer writer lock lost: refusing to commit");
    assert_eq!(
        w.restore_writer_lock().await.unwrap_err(),
        "indexer writer lock lost: another indexer process is writing this database"
    );
    assert_eq!(state(&db).await, without_cursor(before));
    db.drop().await;
}

fn without_cursor(mut s: State) -> State {
    s.cursor = None;
    s
}

/// One page of blocks 1..=3, then idle polls.
struct OnePage(bool);

impl RawSource for OnePage {
    async fn page(&mut self, low: RpcHash) -> Result<GetBlocksResponse, SourceLost> {
        // inclusive of low, as the node: the history start's own block first, then low alone (idle)
        let blocks: Vec<kaspa_rpc_core::RpcBlock> = if std::mem::take(&mut self.0) {
            std::iter::once(origin(low.as_bytes()[0]))
                .chain((1..=3u8).map(|n| block(n, &[n - 1], vec![tx(n, true, b"", &[])])))
                .collect()
        } else {
            vec![block(low.as_bytes()[0], &[low.as_bytes()[0] - 1], vec![tx(low.as_bytes()[0], true, b"", &[])])]
        };
        Ok(GetBlocksResponse { block_hashes: blocks.iter().map(|b: &kaspa_rpc_core::RpcBlock| b.header.hash).collect(), blocks })
    }
    async fn first_tip(&mut self) -> Result<Option<RpcHash>, SourceLost> {
        Ok(None)
    }
}

async fn raw_once(w: &KaspaDbClient) -> Result<(), RawError> {
    let timing = RawTiming {
        cluster_initial: 3600,
        cluster_synced: 5,
        idle_poll: Duration::from_millis(10),
        cluster_wait: Duration::from_millis(10),
        max_queue: Duration::from_secs(10),
        cluster_bytes: 256 << 20,
    };
    let signal = SignalHandler::new();
    let stop = signal.clone();
    let stopper = tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(500)).await;
        stop.request_shutdown();
    });
    let mut walk = RawWalk::new(h(GENESIS), None);
    let r = run_raw(&mut OnePage(true), &mut walk, w, w.epoch(), &mapper(), &signal, timing, &Notify::new()).await;
    stopper.abort();
    r
}

async fn blocks(db: &TestDb) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM blocks").fetch_one(&db.pool).await.unwrap()
}

/// Mutation M-I3F.d (every failure of the raw unit fatal, as in I2/I3) fails the transient part.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn a_transient_raw_commit_failure_drops_the_staged_cluster_and_an_invariant_one_is_fatal() {
    let (db, w) = bound().await;
    inject(&db, "blocks", "true", &[(1, SERIALIZATION), (6, UNIQUE)]).await;
    match raw_once(&w).await {
        Err(RawError::Database(e)) => assert!(e.contains("could not serialize") || e.contains("injected"), "{e}"),
        other => panic!("expected a transient failure, got {other:?}"),
    }
    assert_eq!(blocks(&db).await, 0, "nothing of the failed cluster is stored");
    // the follower resumes from the durable cursor: the same blocks (history start and 1..=3) are stored (firings 2-5)
    raw_once(&w).await.unwrap();
    assert_eq!(blocks(&db).await, 4);
    // an invariant violation of the raw unit stays fatal (firing 6)
    for table in ["transaction_blocks", "block_parents", "tx_outputs", "transactions", "blocks"] {
        sqlx::query(sqlx::AssertSqlSafe(format!("DELETE FROM {table}"))).execute(&db.pool).await.unwrap();
    }
    assert!(matches!(raw_once(&w).await, Err(RawError::Fatal(_))));
    assert_eq!(blocks(&db).await, 0);
    db.drop().await;
}

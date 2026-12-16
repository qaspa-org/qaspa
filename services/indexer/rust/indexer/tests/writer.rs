//! Writer ownership and the trusted binding against a real PostgreSQL (F04–F07, F12, F44; Python dbsession.py and
//! helper/KeyValueStore.py). Disposable database, see tests/common.
mod common;

use common::{TestDb, set_vars};
use kaspa_hashes::Hash;
use simply_kaspa_database::client::{KaspaDbClient, WRITER_LOCK_ID};
use simply_kaspa_indexer::vars::{chain_identity, initialize_chain_identity, record_coverage, verify_expected_genesis};
use simply_kaspa_kaspad::manager::Bootstrap;
use sqlx::{Connection, PgConnection};
use std::str::FromStr;
use std::time::Duration;

const GENESIS: &str = "1975a83480fb493e8dc0af0a3aea4d9855e59c3269910c9faef6db1d08986cf8";
const START: &str = "7777777777777777777777777777777777777777777777777777777777777777";

async fn writer(db: &TestDb) -> KaspaDbClient {
    let mut c = KaspaDbClient::new(&db.url, 4).await.unwrap();
    c.hold_writer_lock().await.unwrap();
    c
}

/// A fenced write through the client's pool, as every Qaspa write commits.
async fn fenced_write(c: &KaspaDbClient, key: &str) -> Result<(), String> {
    let mut tx = c.pool().begin().await.unwrap();
    sqlx::query("INSERT INTO vars (key, value) VALUES ($1, 'x')").bind(key).execute(&mut *tx).await.unwrap();
    c.fence_write(&mut tx, c.epoch()).await?;
    tx.commit().await.map_err(|e| e.to_string())
}

async fn has_var(db: &TestDb, key: &str) -> bool {
    db.vars().await.iter().any(|(k, _)| k == key)
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_a_second_indexer_process_is_refused() {
    let db = TestDb::new(Some(4)).await;
    let first = writer(&db).await;
    let mut second = KaspaDbClient::new(&db.url, 2).await.unwrap();
    assert_eq!(second.hold_writer_lock().await.unwrap_err(), "another indexer process is writing this database");
    assert_eq!(
        second.fence_write(&mut db.pool.acquire().await.unwrap(), second.epoch()).await.unwrap_err(),
        "no indexer writer lock: refusing to commit"
    );
    drop(first);
    // a Python writer (same lock id) excludes this one too
    let mut python = PgConnection::connect(&db.url).await.unwrap();
    sqlx::query("SELECT pg_advisory_lock($1)").bind(WRITER_LOCK_ID).execute(&mut python).await.unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await; // the dropped session ends
    assert!(KaspaDbClient::new(&db.url, 2).await.unwrap().hold_writer_lock().await.is_err());
    python.close().await.unwrap();
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_a_stale_writer_never_commits_after_its_replacement_started() {
    let db = TestDb::new(Some(4)).await;
    let old = writer(&db).await;
    fenced_write(&old, "before").await.unwrap();
    // the old owner's lock session ends (connection loss); a replacement takes over
    sqlx::query("SELECT pg_terminate_backend($1)").bind(old.writer_session_pid().unwrap()).execute(&db.pool).await.unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    let new = writer(&db).await;
    assert_eq!(fenced_write(&old, "stale").await.unwrap_err(), "indexer writer lock lost: refusing to commit");
    fenced_write(&new, "after").await.unwrap();
    assert!(has_var(&db, "before").await && !has_var(&db, "stale").await && has_var(&db, "after").await);
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_a_replacement_waits_for_a_write_already_past_its_ownership_check() {
    let db = TestDb::new(Some(4)).await;
    let old = writer(&db).await;
    let mut tx = old.pool().begin().await.unwrap();
    sqlx::query("INSERT INTO vars (key, value) VALUES ('in_flight', 'x')").execute(&mut *tx).await.unwrap();
    old.fence_write(&mut tx, old.epoch()).await.unwrap(); // checked while still the owner, not yet committed
    sqlx::query("SELECT pg_terminate_backend($1)").bind(old.writer_session_pid().unwrap()).execute(&db.pool).await.unwrap();
    let url = db.url.clone();
    let replacement = tokio::spawn(async move {
        let mut c = KaspaDbClient::new(&url, 2).await.unwrap();
        c.hold_writer_lock().await.map(|_| c)
    });
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(!replacement.is_finished(), "the replacement must wait for the in-flight fenced write");
    tx.commit().await.unwrap();
    let new = tokio::time::timeout(Duration::from_secs(5), replacement).await.unwrap().unwrap().unwrap();
    assert!(has_var(&db, "in_flight").await);
    fenced_write(&new, "after").await.unwrap();
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_overlapping_writers_never_share_the_lock_connection() {
    let db = TestDb::new(Some(4)).await;
    let w = writer(&db).await;
    let lock_pid = w.writer_session_pid().unwrap();
    let mut pids = vec![];
    let mut held = vec![];
    for _ in 0..4 {
        let mut c = w.pool().acquire().await.unwrap();
        pids.push(sqlx::query_scalar::<_, i32>("SELECT pg_backend_pid()").fetch_one(&mut *c).await.unwrap());
        held.push(c);
    }
    assert!(!pids.contains(&lock_pid), "the lock session {lock_pid} is not a pool connection: {pids:?}");
    db.drop().await;
}

fn bootstrap(start: &str, from_genesis: bool) -> Bootstrap {
    Bootstrap { network: "kaspa-devnet".into(), start: Hash::from_str(start).unwrap(), from_genesis, target_daa: 90 }
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_new_identity_is_bound_once_and_retains_cursor() {
    let db = TestDb::new(Some(4)).await;
    let w = writer(&db).await;
    initialize_chain_identity(&w, &bootstrap(GENESIS, true), GENESIS).await.unwrap();
    let caps = r#"{"accepted_transactions": "incomplete", "address_history": "incomplete", "current_funds": "unavailable", "full_history_to_checkpoint": false, "history_from_genesis": true, "history_start_hash": "1975a83480fb493e8dc0af0a3aea4d9855e59c3269910c9faef6db1d08986cf8"}"#;
    let expected: Vec<(String, Option<String>)> = [
        ("backfill_target_daa", "90"),
        ("coverage_backfill", "backfill_in_progress"),
        ("expected_genesis_hash", GENESIS),
        ("history_capabilities", caps),
        ("history_from_genesis", "true"),
        ("history_start_hash", GENESIS),
        ("index_incomplete_reason", "backfill_in_progress"),
        ("network_name", "kaspa-devnet"),
    ]
    .iter()
    .map(|(k, v)| (k.to_string(), Some(v.to_string())))
    .collect();
    assert_eq!(db.vars().await, expected);
    let err = initialize_chain_identity(&w, &bootstrap(GENESIS, true), GENESIS).await.unwrap_err();
    assert_eq!(err, "Index identity is already bound");
    // a later cursor is kept: the binding is never re-derived from the node
    set_vars(&db.pool, &[("vspc_last_start_hash", START)]).await;
    let id = chain_identity(&mut db.pool.acquire().await.unwrap()).await.unwrap().unwrap();
    assert_eq!(id.cursor.to_string(), START);
    // genesis-backed history must start at the expected genesis
    let db2 = TestDb::new(Some(4)).await;
    let w2 = writer(&db2).await;
    assert!(initialize_chain_identity(&w2, &bootstrap(START, true), GENESIS).await.is_err());
    assert_eq!(db2.vars().await, vec![]);
    db.drop().await;
    db2.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn a_binding_commit_without_writer_ownership_writes_nothing() {
    let db = TestDb::new(Some(4)).await;
    let unlocked = KaspaDbClient::new(&db.url, 2).await.unwrap();
    assert!(
        initialize_chain_identity(&unlocked, &bootstrap(GENESIS, true), GENESIS).await.unwrap_err().contains("no indexer writer lock")
    );
    assert!(record_coverage(&unlocked, "acceptance", "source_unavailable").await.is_err());
    assert_eq!(db.vars().await, vec![]);
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_partial_index_persists_expected_genesis_and_rejects_a_changed_configuration() {
    let db = TestDb::new(Some(4)).await;
    let w = writer(&db).await;
    initialize_chain_identity(&w, &bootstrap(START, false), GENESIS).await.unwrap();
    let mut c = db.pool.acquire().await.unwrap();
    verify_expected_genesis(&mut c, GENESIS).await.unwrap();
    let other = "ab".repeat(32);
    let err = verify_expected_genesis(&mut c, &other).await.unwrap_err();
    assert_eq!(err, format!("The index is bound to expected Genesis {GENESIS}, EXPECTED_GENESIS_HASH is {other}"));
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_legacy_genesis_index_can_prove_expected_genesis_from_its_immutable_start() {
    let db = TestDb::new(Some(4)).await;
    set_vars(&db.pool, &[("network_name", "kaspa-devnet"), ("history_start_hash", GENESIS), ("history_from_genesis", "true")]).await;
    let mut c = db.pool.acquire().await.unwrap();
    verify_expected_genesis(&mut c, GENESIS).await.unwrap();
    let err = verify_expected_genesis(&mut c, &"ab".repeat(32)).await.unwrap_err();
    assert!(err.contains("Partial/legacy index has no stored expected Genesis"), "{err}");
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn coverage_keeps_every_view_gap_in_the_aggregate() {
    let db = TestDb::new(Some(4)).await;
    let w = writer(&db).await;
    initialize_chain_identity(&w, &bootstrap(START, false), GENESIS).await.unwrap();
    record_coverage(&w, "address_mapping", "mapping_backlog").await.unwrap();
    record_coverage(&w, "acceptance", "source_lagging").await.unwrap();
    let vars: std::collections::HashMap<_, _> = db.vars().await.into_iter().collect();
    assert_eq!(vars["index_incomplete_reason"].as_deref(), Some("source_lagging,backfill_in_progress,mapping_backlog"));
    assert!(vars["history_capabilities"].as_deref().unwrap().contains(r#""current_funds": "unavailable""#));
    record_coverage(&w, "acceptance", "").await.unwrap();
    let reason: Option<String> =
        sqlx::query_scalar("SELECT value FROM vars WHERE key = 'index_incomplete_reason'").fetch_one(&db.pool).await.unwrap();
    assert_eq!(reason.as_deref(), Some("backfill_in_progress,mapping_backlog"));
    db.drop().await;
}

/// Every session of the writer bounds lock waits and idle transactions on the server (independent review L3), also
/// against a URL that sets other values. Mutation: dropping `SESSION_TIMEOUTS` from the connect options fails it.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn every_writer_session_bounds_lock_waits_and_idle_transactions() {
    let db = TestDb::new(Some(4)).await;
    let sep = if db.url.contains('?') { '&' } else { '?' };
    let url = format!("{}{sep}options=-c%20lock_timeout%3D0", db.url);
    let c = KaspaDbClient::new(&url, 2).await.unwrap();
    let mut conn = c.pool().acquire().await.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, String>("SELECT current_setting($1)").bind("lock_timeout").fetch_one(&mut *conn).await.unwrap(),
        "30s"
    );
    assert_eq!(
        sqlx::query_scalar::<_, String>("SELECT current_setting($1)")
            .bind("idle_in_transaction_session_timeout")
            .fetch_one(&mut *conn)
            .await
            .unwrap(),
        "5min"
    );
    assert_eq!(
        sqlx::query_scalar::<_, String>("SELECT current_setting($1)").bind("statement_timeout").fetch_one(&mut *conn).await.unwrap(),
        "0"
    );
    drop(conn);
    db.drop().await;
}

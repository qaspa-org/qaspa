//! Reading the bound index identity and the anchor every node connection is classified against (F06, F07, F09;
//! review 4906506348: a read error is never "absent"). Disposable PostgreSQL, see tests/common.
mod common;

use common::{TestDb, insert_block, set_vars};
use kaspa_hashes::Hash;
use simply_kaspa_database::client::KaspaDbClient;
use simply_kaspa_indexer::vars::{ChainIdentity, DbAnchors, chain_identity};
use simply_kaspa_kaspad::manager::IndexAnchors;
use std::str::FromStr;

const GENESIS: &str = "1975a83480fb493e8dc0af0a3aea4d9855e59c3269910c9faef6db1d08986cf8";
const CURSOR: &str = "5555555555555555555555555555555555555555555555555555555555555555";

async fn identity(db: &TestDb) -> Result<Option<ChainIdentity>, String> {
    chain_identity(&mut db.pool.acquire().await.unwrap()).await.map_err(String::from)
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn an_empty_index_is_unbound_and_a_bound_one_continues_from_its_cursor() {
    let db = TestDb::new(Some(4)).await;
    assert_eq!(identity(&db).await, Ok(None));
    set_vars(&db.pool, &[("network_name", "kaspa-devnet"), ("history_start_hash", GENESIS), ("history_from_genesis", "true")]).await;
    let start = ChainIdentity { network: "kaspa-devnet".into(), cursor: Hash::from_str(GENESIS).unwrap() };
    assert_eq!(identity(&db).await, Ok(Some(start)));
    set_vars(&db.pool, &[("vspc_last_start_hash", CURSOR), ("expected_genesis_hash", GENESIS)]).await;
    assert_eq!(identity(&db).await.unwrap().unwrap().cursor, Hash::from_str(CURSOR).unwrap());
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_unbound_observed_data_is_not_a_fresh_index() {
    let db = TestDb::new(Some(4)).await;
    insert_block(&db.pool, CURSOR, 50).await;
    let err = identity(&db).await.unwrap_err();
    assert!(err.contains("Unbound existing index"), "{err}");
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_legacy_partial_index_without_expected_genesis_fails_closed() {
    let partial = [("network_name", "kaspa-devnet"), ("history_start_hash", CURSOR), ("history_from_genesis", "false")];
    for (extra, reason) in [
        (&[][..], "Partial legacy index has no verified expected Genesis"),
        (&[("expected_genesis_hash", "XYZ")], "Invalid stored expected Genesis"),
        (&[("expected_genesis_hash", GENESIS), ("vspc_last_start_hash", "")], "Incomplete legacy index identity"),
        (&[("expected_genesis_hash", GENESIS), ("vspc_last_start_hash", "not-a-hash")], "Invalid stored cursor"),
    ] {
        let db = TestDb::new(Some(4)).await;
        set_vars(&db.pool, &partial).await;
        set_vars(&db.pool, extra).await;
        let err = identity(&db).await.unwrap_err();
        assert!(err.contains(reason), "{extra:?}: {err}");
        db.drop().await;
    }
    let db = TestDb::new(Some(4)).await;
    set_vars(&db.pool, &[("network_name", "kaspa-devnet")]).await;
    assert!(identity(&db).await.unwrap_err().contains("Incomplete legacy index identity"));
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn a_metadata_read_error_is_an_error_never_an_unbound_index() {
    let db = TestDb::new(Some(4)).await;
    sqlx::raw_sql("DROP TABLE vars").execute(&db.pool).await.unwrap();
    let err = identity(&db).await.unwrap_err();
    assert!(err.contains("index metadata cannot be read"), "{err}");
    let anchors = DbAnchors(KaspaDbClient::new(&db.url, 2).await.unwrap());
    assert!(anchors.anchor().await.is_err(), "upstream load_*_checkpoint mapped this to a missing checkpoint");
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn the_anchor_carries_the_stored_daa_of_the_cursor() {
    let db = TestDb::new(Some(4)).await;
    let anchors = DbAnchors(KaspaDbClient::new(&db.url, 2).await.unwrap());
    assert!(anchors.anchor().await.unwrap().is_none());
    set_vars(&db.pool, &[("network_name", "kaspa-devnet"), ("history_start_hash", GENESIS), ("history_from_genesis", "true")]).await;
    set_vars(&db.pool, &[("expected_genesis_hash", GENESIS), ("vspc_last_start_hash", CURSOR)]).await;
    let a = anchors.anchor().await.unwrap().unwrap();
    assert_eq!((a.network.as_str(), a.hash, a.daa_score), ("kaspa-devnet", Hash::from_str(CURSOR).unwrap(), None));
    insert_block(&db.pool, CURSOR, 50).await;
    assert_eq!(anchors.anchor().await.unwrap().unwrap().daa_score, Some(50));
    assert!(anchors.block_stored(Hash::from_str(CURSOR).unwrap()).await.unwrap());
    assert!(!anchors.block_stored(Hash::from_str(GENESIS).unwrap()).await.unwrap());
    db.drop().await;
}

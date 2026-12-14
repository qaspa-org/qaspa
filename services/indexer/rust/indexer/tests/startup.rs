//! I1 startup refusals against a real PostgreSQL, through the built binary: no hidden DDL, no write before a
//! refusal, no credential in the log (F01–F03, U09, review A1/A5). Run with
//! `QASPA_TEST_DATABASE_URL=postgres://postgres:…@127.0.0.1:5432/postgres cargo test -p simply-kaspa-indexer -- --ignored`.
mod common;

use common::{TestDb, url_with_db};
use std::process::Command;

const GENESIS: &str = "1975a83480fb493e8dc0af0a3aea4d9855e59c3269910c9faef6db1d08986cf8";

/// Runs the indexer with only the given environment; returns its exit code and combined log.
fn indexer(db_url: &str, env: &[(&str, &str)], args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_simply-kaspa-indexer"))
        .args(["--log-level", "trace", "--log-no-color"])
        .args(args)
        .env_clear()
        .envs([
            ("DATABASE_URL", db_url),
            ("KASPAD_HOST_1", "127.0.0.1:1"),
            ("ADDRESS_PROFILE", "pq-devnet-1"),
            ("EXPECTED_GENESIS_HASH", GENESIS),
            ("ENABLE_STEALTH_INDEXING", "false"),
        ])
        .envs(env.iter().copied())
        .output()
        .unwrap();
    (out.status.code().unwrap_or(-1), format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn an_unmigrated_database_is_refused_without_creating_anything() {
    let db = TestDb::new(None).await;
    let (code, log) = indexer(&db.url, &[], &[]);
    assert_eq!(code, 1, "{log}");
    assert!(log.contains("run `api migrate` first"), "{log}");
    assert_eq!(db.snapshot().await, vec![], "upstream create_schema would have created its own tables");
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_schema_outside_the_known_range_is_refused() {
    let old = TestDb::new(Some(3)).await;
    let before = old.snapshot().await;
    let (code, log) = indexer(&old.url, &[], &[]);
    assert!(code == 1 && log.contains("database schema version Some(3) < 4"), "{log}");
    assert_eq!(old.snapshot().await, before);
    old.drop().await;

    let newer = TestDb::new(Some(4)).await;
    sqlx::query("INSERT INTO goose_db_version (version_id, is_applied) VALUES (5, true)").execute(&newer.pool).await.unwrap();
    let before = newer.snapshot().await;
    let (code, log) = indexer(&newer.url, &[], &[]);
    assert!(code == 1 && log.contains("database schema version 5 is newer than this indexer supports"), "{log}");
    assert_eq!(newer.snapshot().await, before);
    newer.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn upstream_destructive_flags_never_reach_the_database() {
    let db = TestDb::new(Some(4)).await;
    let before = db.snapshot().await;
    for flag in [
        &["--initialize-db"][..],
        &["--upgrade-db"],
        &["--prune-db"],
        &["--ignore-checkpoint", "p"],
        &["--disable", "virtual_chain_processing"],
    ] {
        let (code, log) = indexer(&db.url, &[], flag);
        assert_eq!(code, 2, "{flag:?} {log}"); // clap usage error, before the process connects anywhere
    }
    assert_eq!(db.snapshot().await, before, "upstream -c dropped and recreated the schema");
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_a_disabled_projection_is_refused_before_anything_is_written() {
    let db = TestDb::new(Some(4)).await;
    let before = db.snapshot().await;
    for env in [[("ENABLE_UTXO_TABLE", "false")], [("ENABLE_ADDRESS_TX", "false")], [("ENABLE_STEALTH_INDEXING", "true")]] {
        let (code, log) = indexer(&db.url, &env, &[]);
        assert!(code == 1 && log.contains(&format!("{} must be", env[0].0)), "{log}");
        assert!(!log.contains("Connected to PostgreSQL"), "refused before the database is contacted: {log}");
    }
    assert_eq!(db.snapshot().await, before);
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn the_log_names_host_and_database_but_never_the_password_of_any_role() {
    let db = TestDb::new(Some(4)).await;
    let (role, secret) = (format!("{}_rw", db.name), format!("N0t-In-Logs-{}", std::process::id()));
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!("CREATE ROLE {role} LOGIN PASSWORD '{secret}'"))).execute(&db.pool).await.unwrap();
    let base = url_with_db(&db.url, "");
    let (scheme, rest) = base.split_once("://").unwrap();
    let host = rest.rsplit_once('@').unwrap().1.trim_end_matches('/');
    let url = format!("{scheme}://{role}:{secret}@{host}/{}", db.name);
    // a schema version the role cannot read is an error, never "not migrated"
    let (code, log) = indexer(&url, &[], &[]);
    assert!(code == 1 && log.contains("cannot read the database schema version") && !log.contains("api migrate"), "{log}");
    assert!(!log.contains(&secret), "{log}");
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!("GRANT SELECT ON goose_db_version TO {role}"))).execute(&db.pool).await.unwrap();
    for env in [&[][..], &[("SQL_URI", url.as_str())]] {
        let (code, log) = indexer(&url, env, &[]);
        assert_eq!(code, 1, "{log}");
        assert!(log.contains(&format!("Connected to PostgreSQL {host}/{}", db.name)), "{log}");
        assert!(log.contains("Database schema version 4."), "{log}");
        assert!(!log.contains(&secret), "the password of role {role} is in the log:\n{log}");
    }
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!("DROP OWNED BY {role}; DROP ROLE {role}"))).execute(&db.pool).await.unwrap();
    db.drop().await;
}

#[test]
fn a_refused_configuration_names_no_credential() {
    let (code, log) = indexer("postgresql://writer:Pa55-Secret@127.0.0.1:1/qaspa", &[("ADDRESS_PROFILE", "mainnet")], &[]);
    assert!(code == 1 && log.contains("unsupported ADDRESS_PROFILE"), "{log}");
    assert!(!log.contains("Pa55-Secret"), "{log}");
}

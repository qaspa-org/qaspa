//! I1 startup refusals against a real PostgreSQL, through the built binary: no hidden DDL, no write before a
//! refusal, no credential in the log (F01–F03, U09, review A1/A5). Run with
//! `QASPA_TEST_DATABASE_URL=postgres://postgres:…@127.0.0.1:5432/postgres cargo test -p simply-kaspa-indexer -- --ignored`.
mod common;

use common::{SCHEMA, TestDb, url_with_db};
use simply_kaspa_database::client::SCHEMA_VERSIONS;
use simply_kaspa_indexer::markers;
use std::io::{BufRead, BufReader, Read};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const GENESIS: &str = "1975a83480fb493e8dc0af0a3aea4d9855e59c3269910c9faef6db1d08986cf8";

/// Runs the indexer with only the given environment; returns its exit code and combined log. If it reaches the wait
/// for a verified node (none is reachable here), it is stopped with SIGTERM there.
fn indexer(db_url: &str, env: &[(&str, &str)], args: &[&str]) -> (i32, String) {
    indexer_until(db_url, env, args, &["No verified synced indexed node yet"])
}

/// As `indexer`, but SIGTERM is sent only once the log holds every one of `markers`.
fn indexer_until(db_url: &str, env: &[(&str, &str)], args: &[&str], markers: &[&str]) -> (i32, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_simply-kaspa-indexer"))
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
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let (tx, rx) = mpsc::channel();
    let pipes: [Box<dyn Read + Send>; 2] = [Box::new(child.stdout.take().unwrap()), Box::new(child.stderr.take().unwrap())];
    for pipe in pipes {
        let tx = tx.clone();
        std::thread::spawn(move || BufReader::new(pipe).lines().map_while(Result::ok).for_each(|l| tx.send(l).unwrap_or(())));
    }
    drop(tx);
    let mut log = String::new();
    let deadline = Instant::now() + Duration::from_secs(60);
    let mut sent = false;
    while let Ok(line) = rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
        log.push_str(&line);
        log.push('\n');
        if !sent && markers.iter().all(|m| log.contains(m)) {
            Command::new("kill").args(["-TERM", &child.id().to_string()]).status().unwrap();
            sent = true;
        }
    }
    if Instant::now() >= deadline {
        child.kill().ok(); // still running at the deadline: fail, never hang
    }
    let status = child.wait().unwrap();
    (status.code().unwrap_or(-1), log)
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
    let minimum = *SCHEMA_VERSIONS.start();
    let old = TestDb::new(Some(minimum - 1)).await;
    let before = old.snapshot().await;
    let (code, log) = indexer(&old.url, &[], &[]);
    assert!(code == 1 && log.contains(&format!("database schema version Some({}) < {minimum}", minimum - 1)), "{log}");
    assert_eq!(old.snapshot().await, before);
    old.drop().await;

    let newer = TestDb::current().await;
    sqlx::query("INSERT INTO goose_db_version (version_id, is_applied) VALUES ($1, true)")
        .bind(SCHEMA + 1)
        .execute(&newer.pool)
        .await
        .unwrap();
    let before = newer.snapshot().await;
    let (code, log) = indexer(&newer.url, &[], &[]);
    assert!(
        code == 1 && log.contains(&format!("database schema version {} is newer than this indexer supports", SCHEMA + 1)),
        "{log}"
    );
    assert_eq!(newer.snapshot().await, before);
    newer.drop().await;
}

/// Migration 005 lifts the address length limit in the catalog: on a populated 004 database no table is rewritten
/// (its relfilenode stays); only the two partial indexes whose predicate names `script_public_key_address` are
/// rebuilt, as PostgreSQL does for any type change of a predicate column. Its Down refuses to narrow a column while a
/// longer address is stored. Mutation: a rewriting USING expression (`USING address || ''`) fails it.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn the_address_migration_rewrites_nothing_and_its_down_never_truncates() {
    let db = TestDb::new(Some(4)).await;
    sqlx::raw_sql(
        "INSERT INTO utxos (transaction_id, output_index, address, amount, script_public_key, script_type, block_daa_score) \
         VALUES (repeat('a', 64), 0, 'qaspa-dev1short', 1, '\\x00', 'pubkey_mldsa', 1)",
    )
    .execute(&db.pool)
    .await
    .unwrap();
    let files = "SELECT c.relname::text, c.relfilenode::bigint FROM pg_class c \
                 WHERE c.relnamespace = 'public'::regnamespace AND c.relkind IN ('r', 'i')";
    let before: std::collections::BTreeMap<String, i64> =
        sqlx::query_as(files).fetch_all(&db.pool).await.unwrap().into_iter().collect();
    let migration = std::fs::read_to_string(format!("{}/005_unbounded_addresses.sql", common::MIGRATIONS)).unwrap();
    let (up, down) = migration.split_once("-- +goose Down").unwrap();
    sqlx::raw_sql(sqlx::AssertSqlSafe(up.to_string())).execute(&db.pool).await.unwrap();
    let after: std::collections::BTreeMap<String, i64> =
        sqlx::query_as(files).fetch_all(&db.pool).await.unwrap().into_iter().collect();
    let rebuilt: Vec<&str> = before.iter().filter(|(name, file)| after[*name] != **file).map(|(name, _)| name.as_str()).collect();
    assert_eq!(rebuilt, ["idx_tx_outputs_address", "idx_tx_outputs_unspent"]);
    let limits: Vec<Option<i32>> = sqlx::query_scalar(
        "SELECT character_maximum_length FROM information_schema.columns WHERE table_schema = 'public' AND \
         (table_name, column_name) IN (('blocks', 'miner_address'), ('tx_outputs', 'script_public_key_address'), \
         ('utxos', 'address'), ('address_tx', 'address'))",
    )
    .fetch_all(&db.pool)
    .await
    .unwrap();
    assert_eq!(limits, vec![None; 4]);

    sqlx::query("UPDATE utxos SET address = repeat('q', 2119)").execute(&db.pool).await.unwrap();
    let refused = sqlx::raw_sql(sqlx::AssertSqlSafe(down.to_string())).execute(&db.pool).await.unwrap_err();
    assert!(refused.to_string().contains("value too long"), "{refused}");
    assert_eq!(sqlx::query_scalar::<_, i32>("SELECT length(address) FROM utxos").fetch_one(&db.pool).await.unwrap(), 2119);
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn upstream_destructive_flags_never_reach_the_database() {
    let db = TestDb::current().await;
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
    let db = TestDb::current().await;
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
    let db = TestDb::current().await;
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
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!("GRANT SELECT ON ALL TABLES IN SCHEMA public TO {role}")))
        .execute(&db.pool)
        .await
        .unwrap();
    for env in [&[][..], &[("SQL_URI", url.as_str())]] {
        let (code, log) = indexer(&url, env, &[]);
        assert!(code == 0 && log.contains("nothing was indexed"), "{log}");
        assert!(log.contains(&format!("Connected to PostgreSQL {host}/{}", db.name)), "{log}");
        assert!(log.contains(&format!("Database schema version {SCHEMA}.")), "{log}");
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

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn without_a_verified_node_nothing_is_written_and_sigterm_stops_the_wait() {
    let db = TestDb::current().await;
    let before = db.snapshot().await;
    let (code, log) = indexer(&db.url, &[("KASPAD_HOST_2", "127.0.0.1:2")], &[]);
    assert!(code == 0 && log.contains("Shutdown requested while no endpoint was usable; nothing was indexed."), "{log}");
    // every endpoint is named with its own original error under the most specific state
    assert!(
        log.contains(
            "No verified synced indexed node yet (unavailable: no verified kaspad on the indexed chain (127.0.0.1:1 unavailable: "
        ),
        "{log}"
    );
    assert!(log.contains("; 127.0.0.1:2 unavailable: "), "{log}");
    // the summary line, which the pilot and the live-chain scripts read
    assert!(log.contains("No usable kaspad: 127.0.0.1:1 unavailable, 127.0.0.1:2 unavailable"), "{log}");
    assert!(!log.contains(markers::READY) && !log.contains("Start hash:"), "{log}");
    assert_eq!(db.snapshot().await, before);
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_a_refused_start_mutates_nothing_before_the_binding_is_checked() {
    let other = "ab".repeat(32);
    for (vars, reason) in [
        (vec![("network_name", "kaspa-devnet")], "Incomplete legacy index identity"),
        (
            vec![("network_name", "kaspa-devnet"), ("history_start_hash", other.as_str()), ("history_from_genesis", "false")],
            "Partial legacy index has no verified expected Genesis",
        ),
        (
            vec![
                ("network_name", "kaspa-devnet"),
                ("history_start_hash", other.as_str()),
                ("history_from_genesis", "false"),
                ("expected_genesis_hash", other.as_str()),
            ],
            "The index is bound to expected Genesis abab",
        ),
    ] {
        let db = TestDb::current().await;
        common::set_vars(&db.pool, &vars).await;
        let before = db.snapshot().await;
        let (code, log) = indexer(&db.url, &[], &[]);
        assert!(code == 1 && log.contains(reason), "{log}");
        assert!(
            !log.contains("No verified synced indexed node") && !log.contains("No usable kaspad") && !log.contains("Kaspad 127.0.0.1"),
            "refused before any node request: {log}"
        );
        assert_eq!(db.snapshot().await, before);
        assert_eq!(db.vars().await.len(), vars.len());
        db.drop().await;
    }
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn qualification_cannot_rebind_a_pilot_database() {
    let db = TestDb::current().await;
    common::set_vars(
        &db.pool,
        &[
            ("network_name", "kaspa-devnet"),
            ("history_start_hash", GENESIS),
            ("history_from_genesis", "true"),
            ("expected_genesis_hash", GENESIS),
            ("vspc_last_start_hash", GENESIS),
        ],
    )
    .await;
    let before = (db.snapshot().await, db.vars().await);
    let (code, log) = indexer(
        &db.url,
        &[
            ("ADDRESS_PROFILE", "pq-testnet-3"),
            ("EXPECTED_GENESIS_HASH", "af0a478802aa948613d3037749d34f143d0304bd5143fac4be950469de1007c5"),
        ],
        &[],
    );
    assert!(code == 1 && log.contains("The index is bound to expected Genesis 1975"), "{log}");
    assert_eq!((db.snapshot().await, db.vars().await), before);
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn a_second_writer_process_is_refused_while_the_lock_is_held() {
    let db = TestDb::current().await;
    let mut holder = simply_kaspa_database::client::KaspaDbClient::new(&db.url, 2).await.unwrap();
    holder.hold_writer_lock().await.unwrap();
    let before = db.snapshot().await;
    let (code, log) = indexer(&db.url, &[], &[]);
    assert!(code == 1 && log.contains("another indexer process is writing this database"), "{log}");
    assert_eq!(db.snapshot().await, before);
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn a_bound_index_without_a_verified_source_records_the_source_gap() {
    let db = TestDb::current().await;
    common::set_vars(
        &db.pool,
        &[
            ("network_name", "kaspa-devnet"),
            ("history_start_hash", GENESIS),
            ("history_from_genesis", "true"),
            ("expected_genesis_hash", GENESIS),
        ],
    )
    .await;
    let (code, log) = indexer(&db.url, &[], &[]);
    assert!(code == 0 && log.contains("nothing was indexed"), "{log}");
    let vars: std::collections::HashMap<_, _> = db.vars().await.into_iter().collect();
    assert_eq!(vars["coverage_acceptance"].as_deref(), Some("source_unavailable"));
    assert_eq!(vars["index_incomplete_reason"].as_deref(), Some("source_unavailable"));
    assert!(vars["history_capabilities"].as_deref().unwrap().contains(r#""accepted_transactions": "incomplete""#));
    db.drop().await;
}

async fn bind_kaspa_devnet(db: &TestDb) {
    common::set_vars(
        &db.pool,
        &[
            ("network_name", "kaspa-devnet"),
            ("history_start_hash", GENESIS),
            ("history_from_genesis", "true"),
            ("expected_genesis_hash", GENESIS),
        ],
    )
    .await;
}

/// Python main: on a bound index the mapper maps the stored backlog while no node is verified yet, and SIGTERM stops
/// the wait and the mapper with exit 0 (F14, F41, F51). By construction (no upstream mapper).
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn a_bound_index_maps_its_stored_backlog_while_no_node_is_verified() {
    let db = TestDb::current().await;
    bind_kaspa_devnet(&db).await;
    {
        let mut w = simply_kaspa_database::client::KaspaDbClient::new(&db.url, 2).await.unwrap();
        w.hold_writer_lock().await.unwrap();
        common::plan::ingest(&w, &[common::plan::B1, common::plan::B2]).await;
    }
    let (code, log) = indexer_until(&db.url, &[], &[], &["No verified synced indexed node yet", "Mapped "]);
    assert!(code == 0 && log.contains("nothing was indexed"), "{log}");
    let mapped: i64 = sqlx::query_scalar("SELECT count(*) FROM tx_id_address_mapping").fetch_one(&db.pool).await.unwrap();
    assert!(mapped > 0, "{log}");
    let vars: std::collections::HashMap<_, _> = db.vars().await.into_iter().collect();
    // never behind and nothing unresolved: no address-mapping gap (written only when it changes, as in Python)
    assert_eq!(vars.get("coverage_address_mapping").cloned().flatten().unwrap_or_default(), "");
    assert!(vars["last_id_counter_outputs"].is_some(), "{log}");
    db.drop().await;
}

/// F51 task failure propagation: a mapper that hits an invariant violation (here an invalid stored counter) ends the
/// process nonzero, also while it waits for a node. Mutation M-I4.2b (the wait does not watch the mapper) fails it.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn a_failed_mapper_ends_the_process_nonzero_while_it_waits_for_a_node() {
    let db = TestDb::current().await;
    bind_kaspa_devnet(&db).await;
    common::set_vars(&db.pool, &[("last_id_counter_inputs", "x")]).await;
    let (code, log) = indexer_until(&db.url, &[], &[], &["never logged"]);
    assert!(code == 1 && log.contains("invalid last_id_counter_inputs"), "{code} {log}");
    db.drop().await;
}

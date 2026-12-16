//! Disposable PostgreSQL fixture for the DB-backed startup tests. Needs QASPA_TEST_DATABASE_URL, an admin URL of a
//! disposable server (e.g. a local postgres:15-alpine container); each test creates and drops its own database.
#![allow(dead_code)]

pub mod chain;
pub mod plan;

use sqlx::{Connection, PgConnection, PgPool};
use std::sync::atomic::{AtomicU32, Ordering};

/// The schema the writer runs against (the newest migration, `SCHEMA_VERSIONS`).
pub const SCHEMA: i64 = *simply_kaspa_database::client::SCHEMA_VERSIONS.end();

pub const MIGRATIONS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../api/db/migrations");

pub struct TestDb {
    pub admin: String,
    pub name: String,
    pub url: String,
    pub pool: PgPool,
}

fn admin_url() -> String {
    std::env::var("QASPA_TEST_DATABASE_URL").expect("QASPA_TEST_DATABASE_URL (disposable PostgreSQL admin URL)")
}

pub fn url_with_db(url: &str, db: &str) -> String {
    let (base, _) = url.rsplit_once('/').unwrap();
    format!("{base}/{db}")
}

impl TestDb {
    /// A fresh database; `goose_version` applies the Up sections of migrations 001..=version the way `api migrate`
    /// records them (goose_db_version), None leaves it unmigrated.
    /// A fresh database migrated to the writer's schema.
    pub async fn current() -> TestDb {
        TestDb::new(Some(SCHEMA)).await
    }

    pub async fn new(goose_version: Option<i64>) -> TestDb {
        static N: AtomicU32 = AtomicU32::new(0);
        let admin = admin_url();
        let name = format!("qaspa_i1_{}_{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst));
        let mut c = PgConnection::connect(&admin).await.unwrap();
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!("CREATE DATABASE {name}"))).execute(&mut c).await.unwrap();
        let url = url_with_db(&admin, &name);
        let pool = PgPool::connect(&url).await.unwrap();
        if let Some(version) = goose_version {
            sqlx::raw_sql(
                "CREATE TABLE goose_db_version (id serial PRIMARY KEY, version_id bigint NOT NULL, is_applied boolean NOT NULL, \
                 tstamp timestamp DEFAULT now()); INSERT INTO goose_db_version (version_id, is_applied) VALUES (0, true)",
            )
            .execute(&pool)
            .await
            .unwrap();
            let mut files: Vec<_> = std::fs::read_dir(MIGRATIONS).unwrap().map(|e| e.unwrap().path()).collect();
            files.sort();
            for (i, file) in files.iter().enumerate().take(version as usize) {
                let sql = std::fs::read_to_string(file).unwrap();
                let up = sql.split("-- +goose Down").next().unwrap();
                sqlx::raw_sql(sqlx::AssertSqlSafe(up.to_string())).execute(&pool).await.unwrap();
                sqlx::query("INSERT INTO goose_db_version (version_id, is_applied) VALUES ($1, true)")
                    .bind(i as i64 + 1)
                    .execute(&pool)
                    .await
                    .unwrap();
            }
        }
        TestDb { admin, name, url, pool }
    }

    /// Every table with its row count: a refused start must leave this unchanged.
    pub async fn snapshot(&self) -> Vec<(String, i64)> {
        let tables: Vec<String> =
            sqlx::query_scalar("SELECT table_name::text FROM information_schema.tables WHERE table_schema = 'public' ORDER BY 1")
                .fetch_all(&self.pool)
                .await
                .unwrap();
        let mut out = vec![];
        for t in tables {
            let n: i64 =
                sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {t}"))).fetch_one(&self.pool).await.unwrap();
            out.push((t, n));
        }
        out
    }

    pub async fn vars(&self) -> Vec<(String, Option<String>)> {
        sqlx::query_as("SELECT key, value FROM vars ORDER BY key").fetch_all(&self.pool).await.unwrap()
    }

    /// FORCE ends every session on it, including connections a test still holds (pool.close() would wait for them).
    pub async fn drop(self) {
        let mut c = PgConnection::connect(&self.admin).await.unwrap();
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!("DROP DATABASE {} WITH (FORCE)", self.name))).execute(&mut c).await.unwrap();
    }
}

/// A raw block row with only its required columns (an observed block, nothing accepted).
pub async fn insert_block(pool: &PgPool, hash: &str, daa: i64) {
    let zero = "0".repeat(64);
    sqlx::query(
        "INSERT INTO blocks (hash, version, daa_score, blue_score, blue_work, timestamp, hash_merkle_root, \
         accepted_id_merkle_root, utxo_commitment, bits, nonce) VALUES ($1, 1, $2, $2, '0', 0, $3, $3, $3, 0, 0)",
    )
    .bind(hash)
    .bind(daa)
    .bind(&zero)
    .execute(pool)
    .await
    .unwrap();
}

pub async fn set_vars(pool: &PgPool, vars: &[(&str, &str)]) {
    for (k, v) in vars {
        sqlx::query("INSERT INTO vars (key, value) VALUES ($1, $2)").bind(k).bind(v).execute(pool).await.unwrap();
    }
}

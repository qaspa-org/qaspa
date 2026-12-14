use log::{LevelFilter, debug, info, warn};
use rand::RngExt;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{ConnectOptions, Connection, Error, PgConnection, Pool, Postgres};
use std::future::Future;
use std::str::FromStr;
use std::sync::Arc;
use std::time::Duration;

use crate::models::address_transaction::AddressTransaction;
use crate::models::block::Block;
use crate::models::block_parent::BlockParent;
use crate::models::query::database_details::DatabaseDetails;
use crate::models::query::table_details::TableDetails;
use crate::models::script_transaction::ScriptTransaction;
use crate::models::transaction::Transaction;
use crate::models::transaction_acceptance::TransactionAcceptance;
use crate::models::types::hash::Hash;
use crate::query;

const DEADLOCK_MAX_ATTEMPTS: u32 = 3;

/// The Goose migrations (services/api/db/migrations) this writer is written against. Goose owns the schema: the
/// writer only reads its version and refuses anything outside this range (F02; Python dbsession.require_schema).
pub const SCHEMA_VERSIONS: std::ops::RangeInclusive<i64> = 4..=4;

/// host, port and database of a PostgreSQL URL, never its user or password (F01, review X5/A5)
pub fn describe_url(url: &str) -> String {
    match PgConnectOptions::from_str(url) {
        Ok(o) => format!("{}:{}/{}", o.get_host(), o.get_port(), o.get_database().unwrap_or("")),
        Err(_) => "<unparsable database url>".to_string(),
    }
}

/// Python dbsession.py lock identities, kept so a Python and a Rust writer (and the pilot reset) exclude each other.
#[allow(clippy::unusual_byte_groupings)] // spelled as in dbsession.py
pub const WRITER_LOCK_ID: i64 = 0x7161737061_00;
/// Every write transaction holds this shared until it ends; a new owner takes it exclusively once.
#[allow(clippy::unusual_byte_groupings)]
pub const WRITE_FENCE_ID: i64 = 0x7161737061_02;
const OWNER_SQL: &str = "SELECT EXISTS (SELECT 1 FROM pg_locks l JOIN pg_stat_activity a ON a.pid = l.pid \
    WHERE l.locktype = 'advisory' AND l.granted AND l.pid = $1 AND (extract(epoch FROM a.backend_start) * 1000000)::bigint = $2 \
    AND ((l.classid::bigint << 32) | l.objid::bigint) = $3)";

/// This process's writer ownership: a dedicated server session (never a pool connection) holding WRITER_LOCK_ID for
/// the life of the process. It ends with the session, also when the process dies (F04).
pub struct WriterLock {
    _session: std::sync::Mutex<PgConnection>,
    pid: i32,
    backend_start_us: i64,
}

#[derive(Clone)]
pub struct KaspaDbClient {
    pool: Pool<Postgres>,
    options: PgConnectOptions,
    writer: Option<Arc<WriterLock>>,
}

impl KaspaDbClient {
    pub async fn new(url: &str, pool_size: u32) -> Result<KaspaDbClient, Error> {
        let target = describe_url(url);
        debug!("Connecting to PostgreSQL {}", target);
        let connect_opts = PgConnectOptions::from_str(url)?.log_slow_statements(LevelFilter::Debug, Duration::from_secs(60));
        let pool = PgPoolOptions::new()
            .acquire_timeout(Duration::from_secs(30))
            .max_connections(pool_size)
            .connect_with(connect_opts.clone())
            .await?;
        info!("Connected to PostgreSQL {}", target);
        Ok(KaspaDbClient { pool, options: connect_opts, writer: None })
    }

    /// Take the writer lock on a dedicated session, failing fast if another process (Python or Rust) holds it. Then
    /// take the write fence exclusively once: this waits for every write transaction a previous owner still has in
    /// flight, so none of them commits after this process starts writing (Python `hold_writer_lock`, F04/F05).
    pub async fn hold_writer_lock(&mut self) -> Result<(), String> {
        let e = |e: Error| format!("writer lock: {e}");
        let mut session = PgConnection::connect_with(&self.options).await.map_err(e)?;
        if !sqlx::query_scalar::<_, bool>("SELECT pg_try_advisory_lock($1)")
            .bind(WRITER_LOCK_ID)
            .fetch_one(&mut session)
            .await
            .map_err(e)?
        {
            let _ = session.close().await;
            return Err("another indexer process is writing this database".to_string());
        }
        let (pid, backend_start_us): (i32, i64) = sqlx::query_as(
            "SELECT pid, (extract(epoch FROM backend_start) * 1000000)::bigint FROM pg_stat_activity WHERE pid = pg_backend_pid()",
        )
        .fetch_one(&mut session)
        .await
        .map_err(e)?;
        sqlx::query("SELECT pg_advisory_lock($1)").bind(WRITE_FENCE_ID).execute(&mut session).await.map_err(e)?;
        sqlx::query("SELECT pg_advisory_unlock($1)").bind(WRITE_FENCE_ID).execute(&mut session).await.map_err(e)?;
        info!("Holding the indexer writer lock (session {pid})");
        self.writer = Some(Arc::new(WriterLock { _session: std::sync::Mutex::new(session), pid, backend_start_us }));
        Ok(())
    }

    /// In a write transaction, just before its commit: hold the write fence shared until the transaction ends and
    /// check that this process's lock session still owns the writer lock. A transaction checking after ownership
    /// moved is refused, so a stale writer never commits after its replacement started. Without the lock: refused.
    pub async fn fence_write(&self, tx: &mut PgConnection) -> Result<(), String> {
        let Some(w) = &self.writer else { return Err("no indexer writer lock: refusing to commit".to_string()) };
        let lost = |e: Error| format!("indexer writer lock lost: ownership cannot be checked: {e}");
        sqlx::query("SELECT pg_advisory_xact_lock_shared($1)").bind(WRITE_FENCE_ID).execute(&mut *tx).await.map_err(lost)?;
        let owned: bool = sqlx::query_scalar(OWNER_SQL)
            .bind(w.pid)
            .bind(w.backend_start_us)
            .bind(WRITER_LOCK_ID)
            .fetch_one(&mut *tx)
            .await
            .map_err(lost)?;
        if owned { Ok(()) } else { Err("indexer writer lock lost: refusing to commit".to_string()) }
    }

    /// The server pid of the writer lock session, if held.
    pub fn writer_session_pid(&self) -> Option<i32> {
        self.writer.as_ref().map(|w| w.pid)
    }

    pub fn pool(&self) -> &Pool<Postgres> {
        &self.pool
    }

    pub async fn close(&mut self) -> Result<(), Error> {
        self.pool.close().await;
        Ok(())
    }

    /// Read-only: the applied Goose version, if it is in `supported`. No DDL, no upgrade, no reset (U09).
    pub async fn require_schema(&self, supported: std::ops::RangeInclusive<i64>) -> Result<i64, String> {
        let version: Option<i64> =
            match sqlx::query_scalar("SELECT max(version_id) FROM goose_db_version WHERE is_applied").fetch_one(&self.pool).await {
                Ok(v) => v,
                Err(Error::Database(e)) if e.code().as_deref() == Some("42P01") => None, // undefined_table: never migrated
                Err(e) => return Err(format!("cannot read the database schema version: {e}")),
            };
        match version {
            Some(v) if supported.contains(&v) => Ok(v),
            Some(v) if v > *supported.end() => Err(format!(
                "database schema version {v} is newer than this indexer supports ({supported:?}): run the release that migrated it"
            )),
            v => Err(format!("database schema version {v:?} < {}: run `api migrate` first", supported.start())),
        }
    }

    pub async fn select_database_details(&self) -> Result<DatabaseDetails, Error> {
        query::select::select_database_details(&self.pool).await
    }

    pub async fn select_all_table_details(&self) -> Result<Vec<TableDetails>, Error> {
        query::select::select_all_table_details(&self.pool).await
    }

    pub async fn select_var(&self, key: &str) -> Result<String, Error> {
        query::select::select_var(key, &self.pool).await
    }

    pub async fn insert_blocks(&self, blocks: &[Block]) -> Result<u64, Error> {
        retry_on_deadlock("blocks", || query::insert::insert_blocks(blocks, &self.pool)).await
    }

    pub async fn insert_block_parents(&self, block_parents: &[BlockParent]) -> Result<u64, Error> {
        retry_on_deadlock("block_parents", || query::insert::insert_block_parents(block_parents, &self.pool)).await
    }

    pub async fn insert_transactions(&self, transactions: &[Transaction], upsert_inputs: bool) -> Result<u64, Error> {
        retry_on_deadlock("transactions", || query::insert::insert_transactions(transactions, upsert_inputs, &self.pool)).await
    }

    pub async fn insert_address_transactions(&self, address_transactions: &[AddressTransaction]) -> Result<u64, Error> {
        retry_on_deadlock("addresses_transactions", || query::insert::insert_address_transactions(address_transactions, &self.pool))
            .await
    }

    pub async fn insert_script_transactions(&self, script_transactions: &[ScriptTransaction]) -> Result<u64, Error> {
        retry_on_deadlock("scripts_transactions", || query::insert::insert_script_transactions(script_transactions, &self.pool)).await
    }

    pub async fn insert_transaction_acceptances(&self, transaction_acceptances: &[TransactionAcceptance]) -> Result<u64, Error> {
        retry_on_deadlock("transactions_acceptances", || {
            query::insert::insert_transaction_acceptances(transaction_acceptances, &self.pool)
        })
        .await
    }

    pub async fn upsert_var(&self, key: &str, value: &String) -> Result<u64, Error> {
        query::upsert::upsert_var(key, value, &self.pool).await
    }

    pub async fn delete_transaction_acceptances(&self, block_hashes: &[Hash]) -> Result<u64, Error> {
        retry_on_deadlock("transactions_acceptances", || query::delete::delete_transaction_acceptances(block_hashes, &self.pool)).await
    }

    pub async fn prune_block_parent(&self, blue_score_lt: i64, batch_size: i32) -> Result<u64, Error> {
        retry_on_deadlock("block_parents (prune)", || query::delete::prune_block_parent(blue_score_lt, batch_size, &self.pool)).await
    }

    pub async fn prune_transactions_acceptances_using_blocks(&self, blue_score_lt: i64, batch_size: i32) -> Result<u64, Error> {
        retry_on_deadlock("transactions_acceptances (prune by blocks)", || {
            query::delete::prune_transactions_acceptances_using_blocks(blue_score_lt, batch_size, &self.pool)
        })
        .await
    }

    pub async fn prune_transactions_acceptances_using_transactions(&self, block_time_lt: i64, batch_size: i32) -> Result<u64, Error> {
        retry_on_deadlock("transactions_acceptances (prune by transactions)", || {
            query::delete::prune_transactions_acceptances_using_transactions(block_time_lt, batch_size, &self.pool)
        })
        .await
    }

    pub async fn prune_blocks(&self, blue_score_lt: i64, batch_size: i32) -> Result<u64, Error> {
        retry_on_deadlock("blocks (prune)", || query::delete::prune_blocks(blue_score_lt, batch_size, &self.pool)).await
    }

    pub async fn prune_transactions(&self, block_time_lt: i64, batch_size: i32) -> Result<u64, Error> {
        retry_on_deadlock("transactions (prune)", || query::delete::prune_transactions(block_time_lt, batch_size, &self.pool)).await
    }

    pub async fn prune_addresses_transactions(&self, block_time_lt: i64, batch_size: i32) -> Result<u64, Error> {
        retry_on_deadlock("addresses_transactions (prune)", || {
            query::delete::prune_addresses_transactions(block_time_lt, batch_size, &self.pool)
        })
        .await
    }

    pub async fn prune_scripts_transactions(&self, block_time_lt: i64, batch_size: i32) -> Result<u64, Error> {
        retry_on_deadlock("scripts_transactions (prune)", || {
            query::delete::prune_scripts_transactions(block_time_lt, batch_size, &self.pool)
        })
        .await
    }
}

async fn retry_on_deadlock<F, Fut>(key: &str, mut f: F) -> Result<u64, Error>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<u64, Error>>,
{
    for attempt in 1..=DEADLOCK_MAX_ATTEMPTS {
        match f().await {
            Ok(n) => return Ok(n),
            Err(e) if is_deadlock(&e) && attempt < DEADLOCK_MAX_ATTEMPTS => {
                let backoff_ms = rand::rng().random_range(10..=50);
                warn!("Deadlock on {key} (attempt {attempt}/{DEADLOCK_MAX_ATTEMPTS}), retrying after {backoff_ms}ms: {e}");
                tokio::time::sleep(Duration::from_millis(backoff_ms)).await;
            }
            Err(e) => return Err(e),
        }
    }
    unreachable!()
}

fn is_deadlock(e: &Error) -> bool {
    matches!(e, Error::Database(db) if db.code().as_deref() == Some("40P01"))
}

use log::{LevelFilter, debug, info, warn};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{ConnectOptions, Connection, Error, PgConnection, Pool, Postgres};
use std::str::FromStr;
use std::sync::Arc;
use std::time::Duration;

use crate::failure::Failure;
use crate::models::query::database_details::DatabaseDetails;
use crate::models::query::table_details::TableDetails;
use crate::query;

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
/// Another session (not this process's ending one) holds the writer lock of this database (advisory locks of other
/// databases on the server are listed too).
const HELD_SQL: &str = "SELECT EXISTS (SELECT 1 FROM pg_locks WHERE locktype = 'advisory' AND granted \
    AND database = (SELECT oid FROM pg_database WHERE datname = current_database()) \
    AND ((classid::bigint << 32) | objid::bigint) = $1 AND pid <> $2)";

/// This process's writer ownership: a dedicated server session (never a pool connection) holding WRITER_LOCK_ID. It
/// ends with the session, also when the process dies (F04). A session that ended while no other session took the lock
/// (a database restart) is replaced by `restore_writer_lock`; the owner moves to the new session.
pub struct WriterLock {
    owner: std::sync::Mutex<Owner>,
    restoring: tokio::sync::Mutex<()>,
}

struct Owner {
    _session: PgConnection,
    pid: i32,
    backend_start_us: i64,
}

impl WriterLock {
    fn owner(&self) -> (i32, i64) {
        let o = self.owner.lock().unwrap();
        (o.pid, o.backend_start_us)
    }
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
        let owner = self.take_writer_lock().await?;
        info!("Holding the indexer writer lock (session {})", owner.pid);
        self.writer = Some(Arc::new(WriterLock { owner: std::sync::Mutex::new(owner), restoring: Default::default() }));
        Ok(())
    }

    async fn take_writer_lock(&self) -> Result<Owner, Failure> {
        let e = |e: Error| Failure::sql("writer lock", e);
        let mut session = PgConnection::connect_with(&self.options).await.map_err(e)?;
        if !sqlx::query_scalar::<_, bool>("SELECT pg_try_advisory_lock($1)")
            .bind(WRITER_LOCK_ID)
            .fetch_one(&mut session)
            .await
            .map_err(e)?
        {
            let _ = session.close().await;
            return Err(Failure::invariant("another indexer process is writing this database"));
        }
        let (pid, backend_start_us): (i32, i64) = sqlx::query_as(
            "SELECT pid, (extract(epoch FROM backend_start) * 1000000)::bigint FROM pg_stat_activity WHERE pid = pg_backend_pid()",
        )
        .fetch_one(&mut session)
        .await
        .map_err(e)?;
        sqlx::query("SELECT pg_advisory_lock($1)").bind(WRITE_FENCE_ID).execute(&mut session).await.map_err(e)?;
        sqlx::query("SELECT pg_advisory_unlock($1)").bind(WRITE_FENCE_ID).execute(&mut session).await.map_err(e)?;
        Ok(Owner { _session: session, pid, backend_start_us })
    }

    /// After a transient failure: make sure this process still owns the writer lock. If its lock session ended and no
    /// other session holds the lock (a database restart or a lost connection), take it again on a new session, with
    /// the same exclusive fence pass as at start. If another session holds it, ownership is lost: an invariant
    /// violation, never retried. A database that is still unreachable is transient.
    pub async fn restore_writer_lock(&self) -> Result<(), Failure> {
        let Some(w) = &self.writer else { return Err(Failure::invariant("no indexer writer lock")) };
        let _one = w.restoring.lock().await;
        let (pid, start) = w.owner();
        let owned: bool = sqlx::query_scalar(OWNER_SQL)
            .bind(pid)
            .bind(start)
            .bind(WRITER_LOCK_ID)
            .fetch_one(&self.pool)
            .await
            .map_err(|e| Failure::sql("the writer lock cannot be checked", e))?;
        if owned {
            return Ok(());
        }
        let owner = self.take_writer_lock().await.map_err(|f| match f.transient {
            true => f,
            false => Failure::invariant(format!("indexer writer lock lost: {f}")),
        })?;
        warn!("The writer lock session {pid} ended; holding the indexer writer lock again (session {})", owner.pid);
        *w.owner.lock().unwrap() = owner;
        Ok(())
    }

    /// In a write transaction, just before its commit: hold the write fence shared until the transaction ends and
    /// check that this process's lock session still owns the writer lock. A transaction checking after ownership
    /// moved is refused, so a stale writer never commits after its replacement started. Without the lock: refused.
    /// Refused because another session holds the lock: an invariant violation. Refused because this process's lock
    /// session ended and nobody holds the lock: transient (`restore_writer_lock` takes it again before a retry).
    pub async fn fence_write(&self, tx: &mut PgConnection) -> Result<(), Failure> {
        let Some(w) = &self.writer else { return Err(Failure::invariant("no indexer writer lock: refusing to commit")) };
        let lost = |e: Error| Failure::sql("indexer writer lock lost: ownership cannot be checked", e);
        sqlx::query("SELECT pg_advisory_xact_lock_shared($1)").bind(WRITE_FENCE_ID).execute(&mut *tx).await.map_err(lost)?;
        let (pid, start) = w.owner();
        let owned: bool =
            sqlx::query_scalar(OWNER_SQL).bind(pid).bind(start).bind(WRITER_LOCK_ID).fetch_one(&mut *tx).await.map_err(lost)?;
        if owned {
            return Ok(());
        }
        let held: bool = sqlx::query_scalar(HELD_SQL).bind(WRITER_LOCK_ID).bind(pid).fetch_one(&mut *tx).await.map_err(lost)?;
        if held {
            Err(Failure::invariant("indexer writer lock lost: refusing to commit"))
        } else {
            Err(Failure::transient("indexer writer session ended: refusing to commit until the lock is held again"))
        }
    }

    /// The server pid of the writer lock session, if held.
    pub fn writer_session_pid(&self) -> Option<i32> {
        self.writer.as_ref().map(|w| w.owner().0)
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
}

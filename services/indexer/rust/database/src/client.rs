use log::{LevelFilter, debug, info, warn};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{ConnectOptions, Connection, Error, PgConnection, Pool, Postgres};
use std::future::Future;
use std::pin::Pin;
use std::str::FromStr;
use std::sync::Arc;
use std::time::Duration;

use crate::failure::Failure;

/// The Goose migrations (services/api/db/migrations) this writer is written against. Goose owns the schema: the
/// writer only reads its version and refuses anything outside this range (F02; Python dbsession.require_schema).
pub const SCHEMA_VERSIONS: std::ops::RangeInclusive<i64> = 5..=5;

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
/// Orders a raw commit that lowers a stored `block_time` after an address-mapping pass that copied the old value: the
/// mapper holds it for its whole pass, a raw commit takes it before it corrects `tx_id_address_mapping`.
#[allow(clippy::unusual_byte_groupings)]
pub const BLOCK_TIME_LOCK_ID: i64 = 0x7161737061_03;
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
/// (a database restart) is replaced by `restore_writer_lock`; the owner moves to the new session in a new epoch.
pub struct WriterLock {
    state: std::sync::Mutex<State>,
    restoring: tokio::sync::Mutex<()>,
    binding: std::sync::OnceLock<Box<dyn BindingCheck>>,
}

struct State {
    owner: Owner,
    /// Even: the live ownership epoch. Odd: the lock session ended and the lock is being taken again (or was taken
    /// again and the binding is not re-verified yet); no unit commits until the next even value.
    generation: u64,
}

struct Owner {
    _session: PgConnection,
    pid: i32,
    backend_start_us: i64,
}

impl WriterLock {
    fn owner(&self) -> (i32, i64, u64) {
        let s = self.state.lock().unwrap();
        (s.owner.pid, s.owner.backend_start_us, s.generation)
    }

    fn generation(&self) -> u64 {
        self.state.lock().unwrap().generation
    }
}

/// The writer ownership epoch a write unit started under (`KaspaDbClient::epoch`). Everything the unit read or
/// computed belongs to that epoch: `fence_write` refuses its commit once the writer lock was taken again, because
/// another writer may have held the lock (and written, or reset the index) in between.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Epoch(u64);

/// The index binding this process writes under, verified again after the writer lock was taken again and before
/// any write of the new epoch (owner decision 14 December 2026): another writer may have reset or rebound the index
/// while this process did not hold the lock. A changed binding is an invariant violation; an unreadable one transient.
pub trait BindingCheck: Send + Sync {
    fn verify<'a>(&'a self, c: &'a mut PgConnection) -> Pin<Box<dyn Future<Output = Result<(), Failure>> + Send + 'a>>;
}

/// Server-side bounds on every session of this writer, pooled and the writer-lock session alike (independent review L3).
/// `lock_timeout`: no wait for a lock lasts past 30 s. It ends as SQLSTATE 55P03, which is transient, so the unit
/// is retried from the durable state, and a stop never waits on a commit blocked behind another session's lock (a
/// table lock of a reset or a migration, an old owner's write the fence pass waits for). `idle_in_transaction_session_timeout`:
/// a transaction this process opened and then left idle for 5 min (a stalled or frozen process) is ended by the
/// server, so its locks never hold the database; that ends as SQLSTATE 25P03, also transient: nothing of the unit
/// committed, and it is retried from the durable state. No `statement_timeout`: a large cluster commit runs as long as it must.
/// Appended after any `options` of the database URL, so these values win.
pub const SESSION_TIMEOUTS: [(&str, &str); 2] = [("lock_timeout", "30s"), ("idle_in_transaction_session_timeout", "5min")];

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
        let connect_opts = PgConnectOptions::from_str(url)?
            .log_slow_statements(LevelFilter::Debug, Duration::from_secs(60))
            .options(SESSION_TIMEOUTS);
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
        let state = std::sync::Mutex::new(State { owner, generation: 0 });
        self.writer = Some(Arc::new(WriterLock { state, restoring: Default::default(), binding: Default::default() }));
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

    /// The binding `restore_writer_lock` verifies again after taking the lock again (set once, before any task that
    /// may restore the lock starts). Without one, only the schema range is verified.
    pub fn verify_binding_on_restore(&self, check: impl BindingCheck + 'static) -> Result<(), String> {
        let Some(w) = &self.writer else { return Err("no indexer writer lock".into()) };
        w.binding.set(Box::new(check)).map_err(|_| "the writer binding check is already set".to_string())
    }

    /// The ownership epoch a write unit starts under: take it before the unit's first read and pass it to
    /// `fence_write`.
    pub fn epoch(&self) -> Epoch {
        Epoch(self.writer.as_ref().map_or(0, |w| w.generation()))
    }

    /// After a transient failure: make sure this process still owns the writer lock. If its lock session ended and no
    /// other session holds the lock (a database restart or a lost connection), take it again on a new session, with
    /// the same exclusive fence pass as at start, in a new epoch: from the moment the session is found ended, every
    /// unit begun under the old epoch is refused at its fence, and no unit commits until the schema range and the
    /// binding are verified again (another writer may have held the lock, written or reset the index in between).
    /// If another session holds the lock, ownership is lost: an invariant violation, never retried. A database that
    /// is still unreachable is transient.
    pub async fn restore_writer_lock(&self) -> Result<(), Failure> {
        let Some(w) = &self.writer else { return Err(Failure::invariant("no indexer writer lock")) };
        let _one = w.restoring.lock().await;
        let (pid, start, generation) = w.owner();
        let owned: bool = sqlx::query_scalar(OWNER_SQL)
            .bind(pid)
            .bind(start)
            .bind(WRITER_LOCK_ID)
            .fetch_one(&self.pool)
            .await
            .map_err(|e| Failure::sql("the writer lock cannot be checked", e))?;
        if owned && generation % 2 == 0 {
            return Ok(());
        }
        if !owned {
            // the epoch ends with its session: nothing begun under it commits any more
            w.state.lock().unwrap().generation |= 1;
            let owner = self.take_writer_lock().await.map_err(|f| match f.transient {
                true => f,
                false => Failure::invariant(format!("indexer writer lock lost: {f}")),
            })?;
            warn!("The writer lock session {pid} ended; holding the indexer writer lock again (session {})", owner.pid);
            w.state.lock().unwrap().owner = owner;
        }
        self.verify_binding(w).await?;
        let mut state = w.state.lock().unwrap();
        state.generation += 1;
        info!("Writer epoch {} begins: the binding is verified again; every unit restarts from the durable state", state.generation);
        Ok(())
    }

    async fn verify_binding(&self, w: &WriterLock) -> Result<(), Failure> {
        let mut c = self.pool.acquire().await.map_err(|e| Failure::sql("the index binding cannot be read", e))?;
        let version: Option<i64> = sqlx::query_scalar("SELECT max(version_id) FROM goose_db_version WHERE is_applied")
            .fetch_one(&mut *c)
            .await
            .map_err(|e| match &e {
                Error::Database(d) if d.code().as_deref() == Some("42P01") => Failure::invariant("the database schema is gone"),
                _ => Failure::sql("the database schema version cannot be read", e),
            })?;
        if !version.is_some_and(|v| SCHEMA_VERSIONS.contains(&v)) {
            return Err(Failure::invariant(format!(
                "database schema version {version:?} changed while the writer lock was not held (supported {SCHEMA_VERSIONS:?})"
            )));
        }
        match w.binding.get() {
            Some(check) => check.verify(&mut c).await,
            None => Ok(()),
        }
    }

    /// In a write transaction, just before its commit: hold the write fence shared until the transaction ends, then
    /// check that the unit's epoch is still the live one and that this process's lock session still owns the writer
    /// lock. A unit begun under an earlier epoch is refused (transient: it is re-read from the durable state), so
    /// nothing read or computed before the lock was taken again commits. A transaction checking after ownership moved
    /// is refused, so a stale writer never commits after its replacement started. Without the lock: refused. Refused
    /// because another session holds the lock: an invariant violation. Refused because this process's lock session
    /// ended and nobody holds the lock: transient (`restore_writer_lock` takes it again before a retry).
    pub async fn fence_write(&self, tx: &mut PgConnection, epoch: Epoch) -> Result<(), Failure> {
        let Some(w) = &self.writer else { return Err(Failure::invariant("no indexer writer lock: refusing to commit")) };
        let lost = |e: Error| Failure::sql("indexer writer lock lost: ownership cannot be checked", e);
        let stale =
            || Failure::transient("indexer writer epoch ended: the lock was taken again since this unit began; refusing to commit");
        sqlx::query("SELECT pg_advisory_xact_lock_shared($1)").bind(WRITE_FENCE_ID).execute(&mut *tx).await.map_err(lost)?;
        let (pid, start, generation) = w.owner();
        if generation != epoch.0 || generation % 2 == 1 {
            return Err(stale());
        }
        let owned: bool =
            sqlx::query_scalar(OWNER_SQL).bind(pid).bind(start).bind(WRITER_LOCK_ID).fetch_one(&mut *tx).await.map_err(lost)?;
        if owned {
            return Ok(());
        }
        let held: bool = sqlx::query_scalar(HELD_SQL).bind(WRITER_LOCK_ID).bind(pid).fetch_one(&mut *tx).await.map_err(lost)?;
        if held && w.generation() != epoch.0 {
            Err(stale()) // this process took the lock again meanwhile: the holder is its new session
        } else if held {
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
}

#[cfg(test)]
mod tests {
    use super::SCHEMA_VERSIONS;

    /// I5.1 (F02, F55): the release manifest reads the writer's range from this one declaration (no second copy of the
    /// numbers) and refuses a bundle whose newest Goose migration is outside it, so both are checked here, at build time.
    #[test]
    fn the_declared_schema_range_is_the_release_seam_and_covers_the_newest_goose_migration() {
        let source = include_str!("client.rs");
        let declared = source
            .lines()
            .filter_map(|l| l.strip_prefix("pub const SCHEMA_VERSIONS: std::ops::RangeInclusive<i64> = "))
            .collect::<Vec<_>>();
        assert_eq!(declared, [format!("{}..={};", SCHEMA_VERSIONS.start(), SCHEMA_VERSIONS.end())], "one literal declaration");
        let migrations = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../api/db/migrations");
        let newest = std::fs::read_dir(&migrations)
            .unwrap_or_else(|e| panic!("{}: {e}", migrations.display()))
            .filter_map(|f| f.ok()?.file_name().to_str()?.split_once('_')?.0.parse::<i64>().ok())
            .max()
            .expect("Goose migrations");
        assert!(SCHEMA_VERSIONS.contains(&newest), "newest Goose migration {newest} is outside {SCHEMA_VERSIONS:?}");
    }
}

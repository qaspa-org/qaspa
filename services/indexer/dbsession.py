import atexit
import logging
import os

from sqlalchemy import create_engine, event
from sqlalchemy.orm import declarative_base, sessionmaker

_logger = logging.getLogger(__name__)

# Support both SQL_URI (legacy) and DATABASE_URL (new)
database_url = os.getenv("SQL_URI") or os.getenv("DATABASE_URL", "postgresql://qaspa:qaspa@localhost:5432/qaspa")

# Configure connection pool for long-running processes
engine = create_engine(
    database_url,
    echo=False,
    pool_size=5,  # Number of connections to keep in pool
    max_overflow=10,  # Additional connections allowed beyond pool_size
    pool_recycle=1800,  # Recycle connections after 30 minutes (prevents stale connections)
    pool_pre_ping=True,  # Check connection health before using
)
Base = declarative_base()

session_maker = sessionmaker(engine)


def create_all(drop=False):
    if drop:
        Base.metadata.drop_all(engine)
    Base.metadata.create_all(engine)


# version of services/api/db/migrations the indexer writes against
REQUIRED_SCHEMA_VERSION = 5  # migration 005 lifts the address length limit
MAX_SCHEMA_VERSION = 7  # migrations 006 and 007 keep the block count and the supply in database triggers


def require_schema(min_version=REQUIRED_SCHEMA_VERSION, max_version=MAX_SCHEMA_VERSION):
    """
    The schema is owned by the API goose migrations (`api migrate`). Creating tables from these models instead would
    produce a schema the API cannot read and the migrations cannot later apply to, so refuse to start without it.
    A newer schema was migrated by a newer release: this writer does not know its layout, so refuse it too (G9.1).
    """
    from sqlalchemy import text
    from sqlalchemy.exc import ProgrammingError
    with engine.connect() as c:
        try:
            version = c.execute(text("SELECT max(version_id) FROM goose_db_version WHERE is_applied")).scalar()
        except ProgrammingError:
            version = None
    if version is None or version < min_version:
        raise RuntimeError(f"database schema version {version} < {min_version}: run `api migrate` first")
    if version > max_version:
        raise RuntimeError(f"database schema version {version} is newer than this indexer supports ({max_version}): "
                           "run the release that migrated it")
    return version


WRITER_LOCK_ID = 0x7161737061_00
# every write transaction holds this lock shared until it ends; a new owner takes it exclusively once
WRITE_FENCE_ID = 0x7161737061_02
# held by an address-mapping pass for its whole transaction; a raw commit that lowers a stored block_time takes it
# before correcting tx_id_address_mapping, so a pass that copied the old value commits first and is corrected
BLOCK_TIME_LOCK_ID = 0x7161737061_03
_writer_connection = None
_writer_owner = None  # (pid, backend_start) of the server session holding WRITER_LOCK_ID for this process

_OWNER_SQL = ("SELECT EXISTS (SELECT 1 FROM pg_locks l JOIN pg_stat_activity a ON a.pid = l.pid "
              "WHERE l.locktype = 'advisory' AND l.granted AND l.pid = :pid AND a.backend_start = :start "
              "AND ((l.classid::bigint << 32) | l.objid::bigint) = :id)")


def hold_writer_lock():
    """
    One indexer process writes a database: take a session-level advisory lock on a dedicated connection held for the
    life of the process, and fail fast if another process holds it. Raw ingestion and the mapper assume that single
    writer (row ids commit in order). The lock ends with the connection, also when the process dies.

    The new owner then takes the write fence exclusively (and releases it at once): this waits for every write
    transaction a previous owner still has in flight, so none of them can commit after this process starts writing.
    Those transactions check ownership while holding the fence (fence_write), so a later one is refused.
    The dedicated connection is used only here, on the starting thread; writers check ownership on their own
    connections, so the mapper thread and the asyncio loop never share it.
    """
    global _writer_connection, _writer_owner
    from sqlalchemy import text
    connection = engine.connect()
    if not connection.execute(text("SELECT pg_try_advisory_lock(:id)"), {"id": WRITER_LOCK_ID}).scalar():
        connection.invalidate()
        raise RuntimeError("another indexer process is writing this database")
    owner = tuple(connection.execute(text(
        "SELECT pid, backend_start FROM pg_stat_activity WHERE pid = pg_backend_pid()")).one())
    connection.execute(text("SELECT pg_advisory_lock(:id)"), {"id": WRITE_FENCE_ID})
    connection.execute(text("SELECT pg_advisory_unlock(:id)"), {"id": WRITE_FENCE_ID})
    connection.commit()
    _writer_connection, _writer_owner = connection, owner


def _owned(connection):
    from sqlalchemy import text
    pid, start = _writer_owner
    return connection.execute(text(_OWNER_SQL), {"pid": pid, "start": start, "id": WRITER_LOCK_ID}).scalar()


def check_writer_lock():
    """Before a write: the lock is held by this process's live session, or stop writing (a no-op without the lock)."""
    if _writer_owner is None:
        return
    if _writer_connection is None or _writer_connection.invalidated or _writer_connection.closed:
        raise RuntimeError("indexer writer lock lost: its database session ended")
    try:
        with engine.connect() as c:
            held = _owned(c)
    except Exception as exc:
        raise RuntimeError("indexer writer lock lost: ownership cannot be checked") from exc
    if not held:
        raise RuntimeError("indexer writer lock lost")


def fence_write(session):
    """
    In a write transaction, just before its commit: hold the write fence (shared, until the transaction ends) and
    check that this process still owns the writer lock. A new owner cannot pass hold_writer_lock while this
    transaction is open, and a transaction that checks after ownership moved is refused (rolled back), so a stale
    writer never commits after its replacement started. A no-op without the lock (tests, tools).
    """
    if _writer_owner is None:
        return
    from sqlalchemy import text
    if _writer_connection is None or _writer_connection.invalidated or _writer_connection.closed:
        raise RuntimeError("indexer writer lock lost: its database session ended")
    session.execute(text("SELECT pg_advisory_xact_lock_shared(:id)"), {"id": WRITE_FENCE_ID})
    if not session.execute(text(_OWNER_SQL), {"pid": _writer_owner[0], "start": _writer_owner[1],
                                              "id": WRITER_LOCK_ID}).scalar():
        raise RuntimeError("indexer writer lock lost: refusing to commit")


# every indexer write commits through session_maker: fence each commit against an ownership transfer
event.listen(session_maker, "before_commit", fence_write)


def dispose_engine():
    """Dispose the database engine, closing all connections."""
    global engine
    if engine:
        engine.dispose()
        _logger.debug("Database engine disposed")


# Register cleanup on exit
atexit.register(dispose_engine)

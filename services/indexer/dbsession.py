import atexit
import logging
import os

from sqlalchemy import create_engine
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
REQUIRED_SCHEMA_VERSION = 4  # migration 004 adds selected-chain acceptance to stealth_outputs


def require_schema(min_version=REQUIRED_SCHEMA_VERSION, max_version=REQUIRED_SCHEMA_VERSION):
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
_writer_connection = None


def hold_writer_lock():
    """
    One indexer process writes a database: take a session-level advisory lock on a dedicated connection held for the
    life of the process, and fail fast if another process holds it. Raw ingestion and the mapper assume that single
    writer (row ids commit in order). The lock ends with the connection, also when the process dies.
    """
    global _writer_connection
    from sqlalchemy import text
    connection = engine.connect()
    if not connection.execute(text("SELECT pg_try_advisory_lock(:id)"), {"id": WRITER_LOCK_ID}).scalar():
        connection.invalidate()
        raise RuntimeError("another indexer process is writing this database")
    connection.commit()
    _writer_connection = connection


def check_writer_lock():
    """Before a write: the lock is held by this process's live session, or stop writing (a no-op without the lock)."""
    if _writer_connection is None:
        return
    from sqlalchemy import text
    try:
        held = _writer_connection.execute(text(
            "SELECT EXISTS (SELECT 1 FROM pg_locks WHERE locktype = 'advisory' AND granted AND pid = pg_backend_pid() "
            "AND ((classid::bigint << 32) | objid::bigint) = :id)"), {"id": WRITER_LOCK_ID}).scalar()
        _writer_connection.commit()
    except Exception as exc:
        raise RuntimeError("indexer writer lock lost: its database session ended") from exc
    if not held:
        raise RuntimeError("indexer writer lock lost")


def dispose_engine():
    """Dispose the database engine, closing all connections."""
    global engine
    if engine:
        engine.dispose()
        _logger.debug("Database engine disposed")


# Register cleanup on exit
atexit.register(dispose_engine)

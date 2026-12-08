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


def dispose_engine():
    """Dispose the database engine, closing all connections."""
    global engine
    if engine:
        engine.dispose()
        _logger.debug("Database engine disposed")


# Register cleanup on exit
atexit.register(dispose_engine)

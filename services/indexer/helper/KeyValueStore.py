# encoding: utf-8
from sqlalchemy import select, update, insert

from dbsession import session_maker
from models.Variable import KeyValueModel


def get(key):
    with session_maker() as s:
        result = s.execute(select(KeyValueModel.value).where(KeyValueModel.key == key))
        return result.scalar()


def set(key, value, session=None):
    """
    Store a value. With ``session`` the write joins the caller's transaction and is
    committed (or rolled back) together with it; without one it commits on its own.
    """
    if session is not None:
        return _set(session, key, value)

    with session_maker() as s:
        _set(s, key, value)
        s.commit()
        return True


def _set(s, key, value):
    result = s.execute(update(KeyValueModel)
                       .where(KeyValueModel.key == key)
                       .values(value=value))

    if result.rowcount != 1:
        s.execute(insert(KeyValueModel).values(key=key, value=value))

    return True


_CHAIN_KEYS = ("network_name", "history_start_hash", "history_from_genesis", "vspc_last_start_hash")


def _chain_identity(s):
    from models.Block import Block
    from models.Transaction import Transaction

    metadata = dict(s.execute(select(KeyValueModel.key, KeyValueModel.value)
                              .where(KeyValueModel.key.in_(_CHAIN_KEYS))).all())
    if not metadata:
        # A migrated legacy index can have data without any of the new metadata.
        # Never attach it to the first reachable node.
        if (s.execute(select(Block.hash).limit(1)).first()
                or s.execute(select(Transaction.transaction_id).limit(1)).first()):
            raise RuntimeError("Unbound existing index; explicit reindex into an empty database required")
        return None
    network = metadata.get("network_name")
    start = metadata.get("history_start_hash")
    cursor = metadata.get("vspc_last_start_hash")
    if (not network or not start or metadata.get("history_from_genesis") not in ("true", "false")
            or ("vspc_last_start_hash" in metadata and not cursor)):
        raise RuntimeError("Incomplete legacy index identity; explicit reindex into an empty database required")
    return network, cursor or start


def chain_identity(session=None):
    """Read the existing index identity, failing closed for unbound or partial legacy data."""
    if session is not None:
        return _chain_identity(session)
    with session_maker() as s:
        return _chain_identity(s)


def initialize_chain_identity(network, start_hash, from_genesis):
    """Bind only an empty index; commit all three identity fields together before indexing."""
    if not network or not start_hash:
        raise ValueError("Incomplete node identity")
    with session_maker() as s:
        if _chain_identity(s) is not None:
            raise RuntimeError("Index identity is already bound")
        set("network_name", network, session=s)
        set("history_start_hash", start_hash, session=s)
        set("history_from_genesis", "true" if from_genesis else "false", session=s)
        s.commit()


def anchor():
    """(network, durable cursor or history start, its stored DAA score or None) for endpoint verification; None
    before the index is bound."""
    from models.Block import Block
    with session_maker() as s:
        identity = _chain_identity(s)
        if identity is None:
            return None
        network, block_hash = identity
        return network, block_hash, s.execute(select(Block.daa_score).where(Block.hash == block_hash)).scalar()

# encoding: utf-8
import json

from sqlalchemy import select, update, insert
from sqlalchemy.dialects.postgresql import insert as pg_insert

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


_CHAIN_KEYS = ("network_name", "history_start_hash", "history_from_genesis", "vspc_last_start_hash", "expected_genesis_hash")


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
    from_genesis = metadata.get("history_from_genesis")
    expected_genesis = metadata.get("expected_genesis_hash")
    if (not network or not start or from_genesis not in ("true", "false")
            or ("vspc_last_start_hash" in metadata and not cursor)):
        raise RuntimeError("Incomplete legacy index identity; explicit reindex into an empty database required")
    if from_genesis == "false" and not expected_genesis:
        raise RuntimeError("Partial legacy index has no verified expected Genesis; explicit reindex into an empty database required")
    if expected_genesis and (len(expected_genesis) != 64 or any(c not in "0123456789abcdef" for c in expected_genesis)):
        raise RuntimeError("Invalid stored expected Genesis; explicit reindex into an empty database required")
    return network, cursor or start


def chain_identity(session=None):
    """Read the existing index identity, failing closed for unbound or partial legacy data."""
    if session is not None:
        return _chain_identity(session)
    with session_maker() as s:
        return _chain_identity(s)


def verify_expected_genesis(expected_genesis):
    """Check the durable index binding before any node request or state mutation."""
    if (not isinstance(expected_genesis, str) or len(expected_genesis) != 64
            or any(c not in "0123456789abcdef" for c in expected_genesis)):
        raise RuntimeError("EXPECTED_GENESIS_HASH must be configured as a 32-byte lowercase hex value")
    with session_maker() as s:
        metadata = dict(s.execute(select(KeyValueModel.key, KeyValueModel.value)
                                  .where(KeyValueModel.key.in_(_CHAIN_KEYS))).all())
    if not metadata:
        return
    stored = metadata.get("expected_genesis_hash")
    start = metadata.get("history_start_hash")
    from_genesis = metadata.get("history_from_genesis")
    # A legacy full-history index can prove its identity from its immutable genesis start. A partial index cannot.
    if stored is None and from_genesis == "true" and start == expected_genesis:
        return
    if not stored:
        raise RuntimeError("Partial/legacy index has no stored expected Genesis; explicit reindex into an empty database required")
    if stored != expected_genesis:
        raise RuntimeError(f"The index is bound to expected Genesis {stored}, EXPECTED_GENESIS_HASH is {expected_genesis}")


def initialize_chain_identity(network, start_hash, from_genesis, target_daa=None, expected_genesis=None):
    """
    Bind only an empty index; commit network, history start, history mode and expected Genesis together.
    target_daa is the DAA score of the selected-chain sink captured with the identity (not virtual DAA);
    backfill remains incomplete until an applied selected-chain block reaches that reachable target.
    """
    if not network or not start_hash:
        raise ValueError("Incomplete node identity")
    if expected_genesis is None and from_genesis:
        expected_genesis = start_hash
    if (not isinstance(expected_genesis, str) or len(expected_genesis) != 64
            or any(c not in "0123456789abcdef" for c in expected_genesis)):
        raise ValueError("Expected Genesis is required for both genesis-backed and partial history")
    if from_genesis and start_hash != expected_genesis:
        raise ValueError("Genesis-backed history must start at the expected Genesis")
    with session_maker() as s:
        if _chain_identity(s) is not None:
            raise RuntimeError("Index identity is already bound")
        set("network_name", network, session=s)
        set("history_start_hash", start_hash, session=s)
        set("history_from_genesis", "true" if from_genesis else "false", session=s)
        set("expected_genesis_hash", expected_genesis, session=s)
        if target_daa is not None:
            set(BACKFILL_TARGET_KEY, str(int(target_daa)), session=s)
        set_coverage("backfill", "backfill_in_progress" if target_daa is not None else "", session=s)
        s.commit()


INCOMPLETE_KEY = "index_incomplete_reason"
# The blocks whose bodies the raw walk owes ("" or absent when none): a verified endpoint served each without its
# body and its block is not committed yet. The value is the owed block hashes, sorted and joined by "," (one hash alone
# is the single-hash value earlier versions wrote). The walk stops before an owed block and requests the same page
# again; a hash is removed only once its block is committed (in that transaction). Acceptance reports RAW_GAP_REASON
# while any is owed (VirtualChainProcessor).
RAW_GAP_KEY = "raw_body_unavailable_block"
RAW_GAP_REASON = "raw_body_unavailable"


def raw_gaps(value):
    """The owed block hashes of a RAW_GAP_KEY value (None, "", one hash or a ","-joined list)."""
    return frozenset(b for b in (value or "").split(",") if b)


def format_raw_gaps(hashes):
    """The RAW_GAP_KEY value of the owed block hashes: sorted and ","-joined, "" when none."""
    return ",".join(sorted(hashes))
BACKFILL_TARGET_KEY = "backfill_target_daa"
# views whose coverage gaps /ready reports through index_incomplete_reason, in this order
COVERAGE_VIEWS = ("acceptance", "backfill", "address_mapping")


def set_coverage(view, reason, session=None):
    """
    Record one view's coverage gap ("" when covered) as coverage_<view> and keep index_incomplete_reason, which /ready
    reads, as the comma-joined gaps of all views. The aggregate row is locked first, so writers in different
    transactions (acceptance updater, mapper) cannot lose each other's gap.
    """
    if session is None:
        with session_maker() as s:
            set_coverage(view, reason, s)
            s.commit()
        return
    lock_coverage(session)
    _set(session, f"coverage_{view}", reason)
    gaps = dict(session.execute(select(KeyValueModel.key, KeyValueModel.value).where(
        KeyValueModel.key.in_([f"coverage_{v}" for v in COVERAGE_VIEWS]))).all())
    _set(session, INCOMPLETE_KEY, ",".join(gaps[f"coverage_{v}"] for v in COVERAGE_VIEWS
                                           if gaps.get(f"coverage_{v}")))
    _set(session, CAPABILITIES_KEY, json.dumps(capabilities(
        get_in(session, "history_start_hash"), get_in(session, "history_from_genesis") == "true",
        {v: gaps.get(f"coverage_{v}") or "" for v in COVERAGE_VIEWS}), sort_keys=True))


def lock_coverage(session):
    """Lock the aggregate coverage row until the caller's transaction ends (every coverage writer takes it first)."""
    session.execute(pg_insert(KeyValueModel).values(key=INCOMPLETE_KEY, value="").on_conflict_do_nothing())
    session.execute(select(KeyValueModel.value).where(KeyValueModel.key == INCOMPLETE_KEY).with_for_update())


CAPABILITIES_KEY = "history_capabilities"


def capabilities(history_start, from_genesis, gaps):
    """
    What the index can claim, per capability, at its applied cursor (G7.4). A gap makes a view incomplete; a history
    that starts at a checkpoint is complete only in its range, and cannot derive current funds: unspent outputs
    created before the start are not indexed, so their balance is unknown, never zero (use the node's UTXO route).
    """
    accepted_gap = gaps["acceptance"] or gaps["backfill"]
    in_range = "complete" if from_genesis else "complete_in_range"
    return {
        "history_start_hash": history_start,
        "history_from_genesis": from_genesis,
        "accepted_transactions": "incomplete" if accepted_gap else in_range,
        "address_history": "incomplete" if accepted_gap or gaps["address_mapping"] else in_range,
        "current_funds": "indexed" if from_genesis and not accepted_gap else "unavailable",
        "full_history_to_checkpoint": from_genesis and not any(gaps.values()),
    }

def get_in(session, key):
    return session.execute(select(KeyValueModel.value).where(KeyValueModel.key == key)).scalar()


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


def block_stored(block_hash):
    from models.Block import Block
    with session_maker() as s:
        return s.execute(select(Block.hash).where(Block.hash == block_hash)).first() is not None

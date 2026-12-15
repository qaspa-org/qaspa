# encoding: utf-8
import asyncio
import logging

from sqlalchemy import select, update, delete, text

from config import config
from dbsession import session_maker, check_writer_lock
from helper import KeyValueStore
from models.Block import Block
from models.Stealth import AddressTx, StealthOutput, Utxo, SCRIPT_VERSION_STEALTH
from models.Transaction import Transaction, TxInput, TxOutput

_logger = logging.getLogger(__name__)


class VirtualChainProcessor(object):
    """
    VirtualChainProcessor polls getVirtualSelectedParentChainFromBlockRequest and applies the accepted monetary
    effects: is_accepted, spent outputs and the UTXO table. It runs after blocks and transactions are stored and
    applies only the prefix of chain blocks whose data is already in the database.
    """

    def __init__(self, client, start_point):
        self.virtual_chain_response = None
        self.start_point = start_point
        self.client = client
        self._pending, self._task = False, None

    async def __update_transactions_in_db(self):
        """
        Applies one virtual chain response. Removals, accepted additions, the derived spend/UTXO state and the
        cursor are written in one SQL transaction; the in-memory start point moves only after that commit.
        """
        if self.virtual_chain_response is None:
            return

        check_writer_lock()
        with session_maker() as s:
            applied = apply_virtual_chain_response(s, self.virtual_chain_response, self.start_point)
            s.commit()

        if applied:
            self.start_point = applied

        # Clear the current response
        self.virtual_chain_response = None

    async def on_blocks_committed(self, _=None):
        """
        Wake-up after raw blocks are stored. A wake-up while an update runs schedules one more pass instead of being
        dropped, so the last stored blocks never wait for unrelated later commits.
        """
        self._pending = True
        if self._task is None or self._task.done():
            self._task = asyncio.create_task(self._drain())

    async def _drain(self):
        while self._pending:
            self._pending = False
            try:
                await self.yield_to_database()
            except Exception as ex:
                _logger.exception(f'Error in yield_to_database: {ex}')
                return

    async def yield_to_database(self):
        """
        Fetch the selected-chain delta from the durable cursor and apply it. The cursor is re-read every time, so a
        lost commit acknowledgement or another updater cannot leave this process requesting from a stale point.
        """
        self.start_point = durable_cursor()
        try:
            resp = await self.client.request("getVirtualSelectedParentChainFromBlockRequest",
                                             {"startHash": self.start_point,
                                              "includeAcceptedTransactionIds": True},
                                             timeout=240)
        except Exception:
            # nothing is applied; name why no verified source answered (wrong chain, lagging, pruned, unavailable)
            status = getattr(self.client, "status", "")
            KeyValueStore.set_coverage("acceptance", f"source_{status}" if status else "acceptance_rpc_unavailable")
            raise

        self.virtual_chain_response = resp.get("getVirtualSelectedParentChainFromBlockResponse")
        if self.virtual_chain_response is None:
            KeyValueStore.set_coverage("acceptance", "acceptance_rpc_unavailable")
            return
        await self.__update_transactions_in_db()


COINBASE_SUBNETWORK = "0100000000000000000000000000000000000000"
CURSOR_KEY = "vspc_last_start_hash"
INCOMPLETE_KEY = KeyValueStore.INCOMPLETE_KEY
# acceptance coverage reason while the applied cursor was removed from the selected chain and its replacement is not
# stored yet; like every non-empty index_incomplete_reason, /ready reports it as incomplete history
REORG_PENDING = "acceptance_reorg_pending"
MAX_ACCEPTED_BLOCKS_PER_BATCH = 5000
# transaction-scoped PostgreSQL advisory lock: one acceptance updater per database
ACCEPTANCE_LOCK_ID = 0x7161737061_01


def durable_cursor(s=None):
    """The applied acceptance cursor: the last applied chain block, or the bound history start before the first."""
    if s is None:
        with session_maker() as s:
            return durable_cursor(s)
    identity = KeyValueStore.chain_identity(session=s)
    return identity[1] if identity else None


def apply_virtual_chain_response(s, response, start_hash):
    """
    Applies a getVirtualSelectedParentChainFromBlock response requested from ``start_hash`` inside the caller's
    transaction and returns the last applied chain block (also stored as the cursor), or None when no added chain
    block could be applied; then no monetary effect or cursor is written.

    The response is a delta relative to its start, so it is applied only while ``start_hash`` is still the durable
    cursor. The check runs under a transaction-scoped advisory lock held until commit/rollback: a duplicate, stale or
    out-of-order response (or a second updater) is rejected and the caller refetches from the durable cursor.

    Only accepted transactions spend or create outputs. A chain block is applied only when it and every transaction
    it accepts are already stored; the first block that is not stops the prefix so it is retried later. Repeating a
    response does not apply an effect twice.
    """
    # The cursor read after the lock must see a commit made while this transaction waited: true under READ COMMITTED
    # (the PostgreSQL and engine default), where each statement takes a new snapshot; under REPEATABLE READ the
    # snapshot would predate the wait. Refuse anything else rather than apply a delta from a stale cursor.
    isolation = s.execute(text("SELECT current_setting('transaction_isolation') FROM pg_advisory_xact_lock(:id)"),
                          {"id": ACCEPTANCE_LOCK_ID}).scalar()
    if isolation != "read committed":
        raise RuntimeError(f"acceptance requires READ COMMITTED, not {isolation}")
    durable = durable_cursor(s)
    if durable is None or start_hash != durable:
        _logger.warning("Ignoring a selected-chain delta from %s; the durable cursor is %s", start_hash, durable)
        return None

    # Do not mistake a failed/pruned RPC or incomplete acceptance data for an empty successful response.
    if response.get("error"):
        KeyValueStore.set_coverage("acceptance", "acceptance_rpc_unavailable", session=s)
        return None
    all_accepted = response.get("acceptedTransactionIds") or []
    if [item.get("acceptingBlockHash") for item in all_accepted] != (response.get("addedChainBlockHashes") or []):
        KeyValueStore.set_coverage("acceptance", "acceptance_data_incomplete", session=s)
        return None
    accepted = all_accepted[:MAX_ACCEPTED_BLOCKS_PER_BATCH]
    accepting_hashes = [x['acceptingBlockHash'] for x in accepted]
    blocks = {b.hash: b for b in s.execute(select(Block).where(Block.hash.in_(accepting_hashes))).scalars()} \
        if accepting_hashes else {}

    # the stored prefix of added chain blocks: each block and every transaction it accepts must be stored
    prefix = []
    incomplete = ""
    for i, item in enumerate(accepted):
        block = blocks.get(item['acceptingBlockHash'])
        tx_ids = item.get('acceptedTransactionIds') or []
        if block is None:
            # The delta reaches the node's current sink. The raw loop (getBlocks walks the selected chain in order)
            # has not fetched the chain blocks that arrived after its last poll: on a busy chain that is every pass.
            # A trailing run of unstored chain blocks is that lag, not a gap; it is applied on a later pass, and /ready
            # bounds it by freshness (cursor DAA vs the node's DAA). An unstored chain block followed by a stored one
            # was passed over by the raw walk: that is a gap.
            if any(x['acceptingBlockHash'] in blocks for x in accepted[i + 1:]):
                incomplete = "missing_accepting_block"
            else:
                _logger.debug("%d newest chain block(s) not stored yet; applying the stored prefix", len(accepted) - i)
            break
        if not _all_transactions_stored(s, tx_ids):
            incomplete = "missing_accepted_transactions"
            break
        prefix.append((block, tx_ids))

    # A removal is positive evidence that the applied cursor left the node's selected chain. With no replacement
    # prefix to commit, all monetary effects and the cursor are kept (the effects of the removed blocks are undone only
    # together with applying their replacement), but they are not current: report the coverage gap and retry the same
    # cursor. It clears only when a later pass commits the replacement, or when the node's delta from the same cursor
    # removes nothing (the chain flipped back). Without any added block the node cannot be followed at all (e.g. a
    # pruned source); added blocks that are only not fetched yet make the reorg pending. Ordinary append-only lag (no
    # removal) is not a gap: /ready bounds it by freshness, as above.
    if not prefix and response.get("removedChainBlockHashes") and not incomplete:
        incomplete = REORG_PENDING if accepted else "acceptance_data_incomplete"
    if not incomplete:
        # The raw walk waits at a block whose body the source did not serve (BlocksProcessor) and stores nothing
        # past it, so the history is not complete. Read under the coverage lock, after a concurrent report committed.
        KeyValueStore.lock_coverage(s)
        if KeyValueStore.get_in(s, KeyValueStore.RAW_GAP_KEY):
            incomplete = KeyValueStore.RAW_GAP_REASON
    KeyValueStore.set_coverage("acceptance", incomplete, session=s)
    if incomplete:
        _logger.warning("Incomplete index coverage: %s; preserving the accepted prefix", incomplete)
    if not prefix:
        return None

    # 1. undo removed chain blocks
    removed = response.get('removedChainBlockHashes', [])
    if removed:
        removed_tx_ids = list(s.execute(select(Transaction.transaction_id)
                                        .where(Transaction.accepting_block_hash.in_(removed))).scalars())
        _unaccept(s, removed_tx_ids)
        s.execute(update(Block).where(Block.hash.in_(removed)).values(is_chain_block=False))

    # 2. accept the prefix
    newly_accepted = []
    for block, tx_ids in prefix:
        new_ids = list(s.execute(select(Transaction.transaction_id)
                                 .where(Transaction.transaction_id.in_(tx_ids),
                                        Transaction.is_accepted.is_not(True))).scalars()) if tx_ids else []
        if new_ids:
            s.execute(update(Transaction).where(Transaction.transaction_id.in_(new_ids)).values(
                is_accepted=True,
                accepting_block_hash=block.hash,
                accepting_block_blue_score=block.blue_score,
                accepting_block_time=block.timestamp))
            s.execute(update(StealthOutput).where(StealthOutput.transaction_id.in_(new_ids)).values(is_accepted=True))
            _create_utxos(s, new_ids)
            _add_address_history(s, new_ids, block)
            newly_accepted.extend(new_ids)
    last_known_chain_block = prefix[-1][0].hash
    # the API's latest chain block is the applied selected chain, in the same unit as its effects and cursor
    s.execute(update(Block).where(Block.hash.in_([b.hash for b, _ in prefix])).values(is_chain_block=True))

    # outputs created anywhere in this batch exist before the batch's spends are applied
    _spend_inputs_of(s, newly_accepted)

    # 3. cursor, in the same transaction; target is the captured selected-chain sink DAA, never virtual DAA.
    KeyValueStore.set(CURSOR_KEY, last_known_chain_block, session=s)
    target = KeyValueStore.get_in(s, KeyValueStore.BACKFILL_TARGET_KEY)
    if target is not None and prefix[-1][0].daa_score >= int(target) \
            and KeyValueStore.get_in(s, "coverage_backfill"):
        KeyValueStore.set_coverage("backfill", "", session=s)

    _logger.debug(f'Removed {len(removed)} chain blocks, accepted {len(newly_accepted)} transactions, '
                  f'cursor {last_known_chain_block}')
    return last_known_chain_block


def _all_transactions_stored(s, tx_ids):
    if not tx_ids:
        return True
    stored = s.execute(select(Transaction.transaction_id).where(Transaction.transaction_id.in_(tx_ids))).scalars()
    return len(set(stored)) == len(set(tx_ids))


def _unaccept(s, tx_ids):
    if not tx_ids:
        return
    s.execute(update(Transaction).where(Transaction.transaction_id.in_(tx_ids)).values(
        is_accepted=False,
        accepting_block_hash=None,
        accepting_block_blue_score=None,
        accepting_block_time=None))
    s.execute(update(StealthOutput).where(StealthOutput.transaction_id.in_(tx_ids)).values(is_accepted=False))

    # outputs they created are no longer unspent, and they leave the address history
    s.execute(delete(Utxo).where(Utxo.transaction_id.in_(tx_ids)))
    s.execute(delete(AddressTx).where(AddressTx.transaction_id.in_(tx_ids)))

    # outputs they spent become unspent again
    restored = list(s.execute(select(TxOutput.transaction_id, TxOutput.output_index)
                              .where(TxOutput.spending_tx_id.in_(tx_ids))))
    s.execute(update(TxOutput).where(TxOutput.spending_tx_id.in_(tx_ids)).values(
        is_spent=False, spending_tx_id=None, spending_input_index=None))
    for creating_tx_id, output_index in restored:
        s.execute(update(StealthOutput).where(
            StealthOutput.transaction_id == creating_tx_id,
            StealthOutput.output_index == output_index,
        ).values(is_spent=False))
        _create_utxos(s, [creating_tx_id], output_index=output_index)


def _create_utxos(s, tx_ids, output_index=None):
    """Adds unspent addressable outputs of accepted transactions to the derived UTXO table."""
    if not config.ENABLE_UTXO_TABLE or not tx_ids:
        return
    query = select(TxOutput, Transaction.subnetwork_id, Block.daa_score) \
        .join(Transaction, Transaction.transaction_id == TxOutput.transaction_id) \
        .join(Block, Block.hash == Transaction.accepting_block_hash) \
        .where(TxOutput.transaction_id.in_(tx_ids),
               Transaction.is_accepted.is_(True),
               TxOutput.is_spent.is_not(True),
               TxOutput.script_public_key_address.is_not(None),
               TxOutput.script_version != SCRIPT_VERSION_STEALTH)
    if output_index is not None:
        query = query.where(TxOutput.output_index == output_index)

    for out, subnetwork_id, daa_score in s.execute(query):
        exists = s.execute(select(Utxo.id).where(Utxo.transaction_id == out.transaction_id,
                                                 Utxo.output_index == out.output_index)).first()
        if exists:
            continue
        s.add(Utxo(transaction_id=out.transaction_id,
                   output_index=out.output_index,
                   address=out.script_public_key_address,
                   amount=out.amount,
                   script_public_key=out.script_public_key or b'',
                   script_type=out.script_type or 'non_standard',
                   is_coinbase=subnetwork_id == COINBASE_SUBNETWORK,
                   block_daa_score=daa_score))
    s.flush()


def _spend_inputs_of(s, tx_ids):
    """Marks the outputs referenced by accepted transactions as spent and removes them from the UTXO table."""
    if not tx_ids:
        return
    inputs = s.execute(select(TxInput.transaction_id, TxInput.input_index,
                              TxInput.previous_outpoint_hash, TxInput.previous_outpoint_index)
                       .where(TxInput.transaction_id.in_(tx_ids))).all()
    for tx_id, input_index, prev_hash, prev_index in inputs:
        # an output created before the indexed history has no row; there is nothing to mark
        s.execute(update(TxOutput).where(TxOutput.transaction_id == prev_hash,
                                         TxOutput.output_index == prev_index).values(
            is_spent=True, spending_tx_id=tx_id, spending_input_index=input_index))
        s.execute(update(StealthOutput).where(
            StealthOutput.transaction_id == prev_hash,
            StealthOutput.output_index == prev_index,
        ).values(is_spent=True))
        s.execute(delete(Utxo).where(Utxo.transaction_id == prev_hash, Utxo.output_index == prev_index))


def _add_address_history(s, tx_ids, block):
    """
    Address history rows for accepted transactions, at the accepting block: per address, the amount received by its
    outputs (is_input False) and the amount of its previous outputs spent by the inputs (is_input True). A previous
    output older than the indexed history has no row and contributes nothing.
    """
    if not config.ENABLE_ADDRESS_TX or not tx_ids:
        return
    totals = {}
    received = s.execute(select(TxOutput.transaction_id, TxOutput.script_public_key_address, TxOutput.amount)
                         .where(TxOutput.transaction_id.in_(tx_ids),
                                TxOutput.script_public_key_address.is_not(None),
                                TxOutput.script_version != SCRIPT_VERSION_STEALTH))
    for tx_id, address, amount in received:
        totals[(address, tx_id, False)] = totals.get((address, tx_id, False), 0) + amount
    spent = s.execute(select(TxInput.transaction_id, TxOutput.script_public_key_address, TxOutput.amount)
                      .join(TxOutput, (TxOutput.transaction_id == TxInput.previous_outpoint_hash) &
                            (TxOutput.output_index == TxInput.previous_outpoint_index))
                      .where(TxInput.transaction_id.in_(tx_ids),
                             TxOutput.script_public_key_address.is_not(None),
                             TxOutput.script_version != SCRIPT_VERSION_STEALTH))
    for tx_id, address, amount in spent:
        totals[(address, tx_id, True)] = totals.get((address, tx_id, True), 0) + amount
    for (address, tx_id, is_input), amount in totals.items():
        exists = s.execute(select(AddressTx.id).where(AddressTx.address == address, AddressTx.transaction_id == tx_id,
                                                      AddressTx.is_input == is_input)).first()
        if not exists:
            s.add(AddressTx(address=address, transaction_id=tx_id, is_input=is_input, amount=amount,
                            block_daa_score=block.daa_score, block_time=block.timestamp))
    s.flush()

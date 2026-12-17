# encoding: utf-8

import asyncio
import binascii
import logging
import time
from datetime import datetime

from sqlalchemy import select, text, update

from dbsession import BLOCK_TIME_LOCK_ID, session_maker, check_writer_lock
from helper import KeyValueStore
from models.Block import Block
from models.BlockParent import BlockParent
from models.Transaction import Transaction, TxOutput, TxInput
from models.TransactionBlock import TransactionBlock
from models.Stealth import StealthOutput, SCRIPT_VERSION_STEALTH
from stealth_enricher import StealthEnricher, is_stealth_output, get_script_type
from config import config
from kaspad.KaspadMultiClient import NoAvailableKaspadError, ErrorResponse
from utils.Event import Event

_logger = logging.getLogger(__name__)

# Coinbase subnetwork ID
COINBASE_SUBNETWORK = "0100000000000000000000000000000000000000"

CLUSTER_SIZE_INITIAL = 180 * 20
CLUSTER_SIZE_SYNCED = 5
CLUSTER_WAIT_SECONDS = 4
IDLE_POLL_SECONDS = 2
# A queued block is stored at the first poll that finds nothing new or that comes MAX_QUEUE_SECONDS after it was
# queued: within FLUSH_BOUND_SECONDS (plus RPC time), whatever the traffic or sync state.
MAX_QUEUE_SECONDS = 10
FLUSH_BOUND_SECONDS = MAX_QUEUE_SECONDS + IDLE_POLL_SECONDS + CLUSTER_WAIT_SECONDS
_now = time.monotonic


def _transaction_payload(transaction):
    """The indexer's gRPC RpcTransaction.payload is a hex string, including "" for known empty.
    Missing data stays NULL; do not interpret application bytes as text.
    """
    raw = transaction.get("payload")
    if raw is None:
        return None
    if not isinstance(raw, str):
        raise ValueError("transaction payload is not a gRPC hex string")
    return binascii.unhexlify(raw)


RAW_GAP_KEY, RAW_GAP_REASON = KeyValueStore.RAW_GAP_KEY, KeyValueStore.RAW_GAP_REASON


def _body_unavailable(block):
    """
    getBlocks serves every block even if only its header is stored (rpc/service get_blocks_call uses
    get_block_even_if_header_only): a header-only status (verboseData.isHeaderOnly) yields no transactions, and a body
    deleted under another status yields an empty list too. A valid body always holds its coinbase, so a node block
    without transactions is not a full observation. Node responses always carry isHeaderOnly (KaspadThread keeps
    zero-valued fields); a block without the field makes no availability claim and is taken as observed.
    """
    verbose = block.get("verboseData") or {}
    if "isHeaderOnly" not in verbose:
        return False
    return bool(verbose["isHeaderOnly"]) or not block.get("transactions")


def _malformed(page, low_hash):
    """
    Why a successful getBlocks page cannot be what the node's get_blocks_call builds (rpc/service/src/service.rs), or
    None: that page is inclusive of the requested low hash (prepended first, never repeated), lists each hash once and
    carries one block per hash, in order, whose verboseData.hash is that hash. Nothing of a malformed page is staged:
    it could skip a required observation or attach a body to the wrong block.
    """
    hashes, blocks = page.get("blockHashes") or [], page.get("blocks") or []
    if not hashes or hashes[0] != low_hash:
        return f"getBlocks page does not start at the requested low hash {low_hash}"
    if len(set(hashes)) != len(hashes):
        return "getBlocks page repeats a block hash"
    if len(blocks) != len(hashes):
        return f"getBlocks page carries {len(blocks)} blocks for {len(hashes)} hashes"
    for i, (block_hash, block) in enumerate(zip(hashes, blocks)):
        if not isinstance(block, dict) or (block.get("verboseData") or {}).get("hash") != block_hash:
            return f"getBlocks block {i} is not {block_hash}"
    return None


def _topological(response):
    """
    (index, hash) of a getBlocks response, ancestors before descendants. The node appends the sink's anticone in
    breadth-first order from the tips (children before parents), and blocks are committed in clusters of the iteration
    order: a child could be durable while its parent still waits in the queue. A block has more blue work than each of
    its parents, so a stable sort by blue work keeps every committed prefix closed under ancestry; acceptance relies on
    that to tell a chain block the raw walk has not reached yet from one it skipped.
    """
    hashes = response.get("blockHashes", [])
    try:
        work = [int(response["blocks"][i]["header"]["blueWork"], 16) for i in range(len(hashes))]
    except (IndexError, KeyError, TypeError, ValueError):
        return list(enumerate(hashes))  # no blue work to order by: the node's order
    return sorted(enumerate(hashes), key=lambda item: work[item[0]])


class BlocksProcessor(object):
    """
    BlocksProcessor polls kaspad for blocks and adds the meta information and it's transactions into database.
    Supports stealth outputs indexing for Qaspa.
    """

    def __init__(self, client):
        self.client = client
        self.blocks_to_add = []
        self.block_parents_to_add = []
        self.on_commited = Event()

        self.txs = {}
        self.txs_output = []
        self.txs_input = []
        self.tx_blocks_to_add = []

        # Stealth queue
        self.stealth_outputs = []

        # Stealth enricher for RPC calls
        self.stealth_enricher = StealthEnricher(client) if config.ENABLE_STEALTH_INDEXING else None

        # Did the loop already see the DAG tip
        self.synced = False

        # Lock for protecting shared state (txs, blocks_to_add, etc.)
        self._state_lock = asyncio.Lock()

        # the owed blocks this process last wrote to RAW_GAP_KEY, to write each change once
        self._raw_gap = None
        # blocks a verified endpoint served without their required body, until the body is staged: another endpoint's
        # page that simply omits one (another sink or anticone, a shorter page) does not discharge it. Durably, every
        # one of them stays in RAW_GAP_KEY until its block is committed (_report_raw_gap, commit_all).
        self._missing = set()

    async def loop(self, start_point):
        # go through each block added to DAG
        async for block_hash, block in self.blockiter(start_point):
            if block_hash is not None:
                if not self.blocks_to_add:
                    self._queued_at = _now()
                await self.__add_block_to_queue(block_hash, block)
                await self.__add_tx_to_queue(block_hash, block)

            # store a full cluster, a partial one on an idle poll or once its oldest block waited MAX_QUEUE_SECONDS
            if self.blocks_to_add and (
                    block_hash is None or _now() - self._queued_at >= MAX_QUEUE_SECONDS
                    or len(self.blocks_to_add) >= (CLUSTER_SIZE_INITIAL if not self.synced else CLUSTER_SIZE_SYNCED)):
                await self.commit_all()
            elif block_hash is None:
                await self.on_commited()  # let the acceptance update retry a prefix that was incomplete

    async def commit_all(self):
        """
        Stores the queued cluster in one SQL transaction: blocks, parents, transactions with their outputs and inputs,
        appearances and stealth rows become durable together or not at all. The queues are cleared only after the
        commit; after a crash the cluster is fetched again from the acceptance cursor and re-staged idempotently.
        """
        check_writer_lock()
        with session_maker() as session:
            self._add_blocks(session)
            self._add_block_parents(session)
            self._add_txs(session)
            self._add_transaction_blocks(session)
            self._settle_block_times(session)
            self._add_stealth_outputs(session)
            if self.blocks_to_add:  # raw progress, distinct from the acceptance cursor (restart resumes from that)
                KeyValueStore.set("raw_last_block_hash", self.blocks_to_add[-1].hash, session=session)
                owed = KeyValueStore.raw_gaps(KeyValueStore.get_in(session, RAW_GAP_KEY))
                left = owed - {b.hash for b in self.blocks_to_add}  # their bodies are stored with this cluster
                if left != owed:  # only these: another owed body is never discharged by this commit
                    KeyValueStore.set(RAW_GAP_KEY, KeyValueStore.format_raw_gaps(left), session=session)
                    self._raw_gap = None
            session.commit()
        _logger.debug(f'Stored {len(self.blocks_to_add)} blocks and {len(self.txs)} transactions')

        self.blocks_to_add, self.block_parents_to_add, self.tx_blocks_to_add, self.stealth_outputs = [], [], [], []
        self.txs, self.txs_output, self.txs_input = {}, [], []
        await self.on_commited()

    async def blockiter(self, start_point):
        """
        generator for iterating the blocks added to the blockDAG
        """
        low_hash = start_point
        self._missing.update(self._recorded_gaps())  # gaps reported before a restart are still owed their bodies
        while True:
            # a page missing a required body is not served complete: another verified endpoint is asked for it
            resp = await self.client.request("getBlocksRequest",
                                             params={
                                                 "lowHash": low_hash,
                                                 "includeTransactions": True,
                                                 "includeBlocks": True
                                             },
                                             timeout=60,
                                             complete=lambda r, low=low_hash: self._served_complete(
                                                 r["getBlocksResponse"], low, start_point))
            error = resp["getBlocksResponse"].get("error")
            if error:
                # Not an idle poll: e.g. a replacement node that does not know this page's lowHash (raw ingestion runs
                # ahead of the durable cursor). SourceFollower reconnects and resumes from the durable cursor.
                raise NoAvailableKaspadError(f"getBlocks from lowHash {low_hash} failed: "
                                             f"{error.get('message', error) if isinstance(error, dict) else error}")
            malformed = _malformed(resp["getBlocksResponse"], low_hash)
            if malformed:  # a source error, like an error response: never an idle poll or a partial write
                raise NoAvailableKaspadError(malformed)

            # if it's not synced, get the tiphash, which has to be found for getting synced
            if not self.synced:
                daginfo = await self.client.request("getBlockDagInfoRequest", {})

            # A body this page lists without serving it is owed durably before anything of this page can commit (with
            # small clusters every yielded block may commit at once): a failed commit or termination after a prefix
            # commit then cannot lose the obligation.
            page_gap = self._page_gap(resp["getBlocksResponse"], low_hash, start_point)
            if page_gap is not None:
                self._missing.add(page_gap)
                self._report_raw_gap(page_gap)

            # an owed body this page does not serve (getBlocks pages are bounded: it may lie on a later page, or before
            # the cursor the walk restarted at) is looked up by its hash on the verified endpoints; with its parents
            # stored or queued it is staged first (located, owed until that commit)
            located = set()
            async for owed_hash, owed_block in self._lookup_owed(resp["getBlocksResponse"], low_hash, start_point,
                                                                 located):
                yield owed_hash, owed_block

            # go through each block and yield, ancestors first (see _topological), up to the first missing body; a
            # page that omits an owed body no verified endpoint serves stages nothing and the walk stays at this low
            # hash
            gap = self._required_gap(resp["getBlocksResponse"], low_hash, start_point, located)
            if gap is not None and gap != page_gap:
                self._report_raw_gap(gap)  # an owed body this page omits: recorded already, kept with the others
            listed = gap is None or gap in resp["getBlocksResponse"]["blockHashes"]
            for i, _ in _topological(resp["getBlocksResponse"]) if listed else ():

                if not self.synced:
                    tip_hashes = daginfo.get("getBlockDagInfoResponse", {}).get("tipHashes", [])
                    if tip_hashes and tip_hashes[0] == _:
                        _logger.info('Found tip hash. Generator is synced now.')
                        self.synced = True

                # ignore the first block, which is not start point. It is already processed by previous request
                if _ == low_hash and _ != start_point:
                    continue

                if _ == gap:
                    # A required body is missing on every verified endpoint: stop before it (later blocks in this
                    # order may be its descendants) and request the same page again; low_hash does not move past it.
                    break
                block = resp["getBlocksResponse"]["blocks"][i]
                if _body_unavailable(block) and self._body_stored(_):
                    continue  # proven earlier (its appearances are stored or queued): nothing new to stage

                # yield blockhash and it's data
                yield _, block

            if gap is not None:
                yield None, None  # store the complete prefix (the gap is recorded); the acceptance pass reports it
                await asyncio.sleep(IDLE_POLL_SECONDS)
            # new low hash is the last hash of previous response
            elif len(resp["getBlocksResponse"].get("blockHashes", [])) > 1:
                low_hash = resp["getBlocksResponse"]["blockHashes"][-1]
            else:
                yield None, None  # nothing new (also before sync): lets the caller flush a partial cluster
                await asyncio.sleep(IDLE_POLL_SECONDS)

            # if synced, poll blocks after 1s
            if self.synced:
                _logger.debug(f'Waiting for the next blocks request. ({len(self.blocks_to_add)}/{CLUSTER_SIZE_SYNCED})')
                await asyncio.sleep(CLUSTER_WAIT_SECONDS)

    def _served_complete(self, page, low_hash, start_point):
        """
        For the verified client: a malformed page is rejected like an error response (another verified endpoint is
        tried, then the operation fails); a page missing a required body is incomplete (another one is asked first).
        """
        malformed = _malformed(page, low_hash)
        if malformed:
            raise ErrorResponse(malformed)
        return self._required_gap(page, low_hash, start_point) is None

    def _omitted_owed(self, page, low_hash, start_point):
        """The owed blocks, not staged yet, whose bodies this page does not serve because it does not list them."""
        listed = set(page.get("blockHashes") or [])
        return [b for b in sorted(self._missing) if not self._body_stored(b)
                and (b not in listed or (b == low_hash and b != start_point))]

    async def _lookup_owed(self, page, low_hash, start_point, located):
        """
        Yields the owed blocks this page omits whose bodies a verified endpoint serves by hash (getBlock with
        transactions, failing over like getBlocks) and whose parents are stored or queued, ancestors first; adds every
        omitted owed block whose body was served to ``located``. A located block whose parents are not stored yet is
        not a gap of this page: the walk goes on to the page that lists it (or to its parents) and it stays owed.
        An omitted owed body that no verified endpoint serves stays a gap (_required_gap).
        """
        bodies = {}
        for block_hash in self._omitted_owed(page, low_hash, start_point):
            block = await self._owed_body(block_hash)
            if block is not None:
                bodies[block_hash] = block
                located.add(block_hash)
        progress = True
        while bodies and progress:  # an owed block can be the parent of another
            progress = False
            for block_hash, block in sorted(bodies.items()):
                parents = [p for level in block["header"].get("parents", [])[:1] for p in level.get("parentHashes", [])]
                if all(any(b.hash == p for b in self.blocks_to_add) or KeyValueStore.block_stored(p) for p in parents):
                    del bodies[block_hash]
                    progress = True
                    _logger.info("Owed body of block %s served by hash; staging it", block_hash)
                    yield block_hash, block
                    break

    async def _owed_body(self, block_hash):
        """The block with its body as a verified endpoint serves it by hash, or None if none does."""
        def served(r):
            block = (r.get("getBlockResponse") or {}).get("block") or {}
            verbose = block.get("verboseData") or {}
            # a valid body holds its coinbase: a block without transactions or header-only is no body
            return (not (r.get("getBlockResponse") or {}).get("error") and verbose.get("hash") == block_hash
                    and isinstance(block.get("header"), dict) and not verbose.get("isHeaderOnly")
                    and bool(block.get("transactions")))
        resp = await self.client.request("getBlockRequest", params={"hash": block_hash, "includeTransactions": True},
                                         timeout=60, complete=lambda r: served(r))
        return resp["getBlockResponse"]["block"] if served(resp) else None

    def _required_gap(self, page, low_hash, start_point, located=()):
        """
        The block whose required body this page does not serve, or None: the first one it lists without its body
        (remembered as owed), else an owed body it omits that no verified endpoint served by hash (``located``). An
        owed body is discharged only once it is staged (its appearances are queued or stored), never because another
        page does not list the block.
        """
        gap = self._page_gap(page, low_hash, start_point)
        if gap is not None:
            self._missing.add(gap)
            return gap
        listed = set(page.get("blockHashes") or [])
        for block_hash in sorted(self._missing):
            if self._body_stored(block_hash):
                self._missing.discard(block_hash)
            elif block_hash in located:
                continue  # served by hash: it is staged, or the walk goes on towards it; it stays owed until committed
            elif block_hash not in listed or (block_hash == low_hash and block_hash != start_point):
                return block_hash  # not served here (a listed low hash is not staged again)
        return None

    def _page_gap(self, page, low_hash, start_point):
        """
        The first block of a getBlocks page, ancestors first, whose body is required but not served, or None. A body
        is not required if it was proven earlier (_body_stored) or for the start of a partial history: its header
        anchors the range, its body is before the range.
        """
        for i, block_hash in _topological(page):
            if block_hash == low_hash and block_hash != start_point:
                continue  # processed with the previous page
            if (_body_unavailable(page["blocks"][i]) and not self._body_stored(block_hash)
                    and not (block_hash == start_point and self._partial_history_anchor(block_hash))):
                return block_hash
        return None

    def _body_stored(self, block_hash):
        """Its body was observed: a valid body holds a coinbase, so an appearance is stored or queued for it."""
        if any(tb.block_hash == block_hash for tb in self.tx_blocks_to_add):
            return True
        with session_maker() as s:
            return s.execute(select(TransactionBlock.block_hash)
                             .where(TransactionBlock.block_hash == block_hash).limit(1)).first() is not None

    @staticmethod
    def _recorded_gaps():
        return KeyValueStore.raw_gaps(KeyValueStore.get(RAW_GAP_KEY))

    @staticmethod
    def _partial_history_anchor(block_hash):
        """The bound start of a history that does not begin at Genesis (a pruning point)."""
        return (KeyValueStore.get("history_start_hash") == block_hash
                and KeyValueStore.get("history_from_genesis") != "true")

    def _report_raw_gap(self, block_hash):
        """
        Durably name the unobserved body and mark acceptance coverage incomplete, once per change. RAW_GAP_KEY keeps
        every owed block, not only this page's gap: the ones recorded before (an owed body that another page omits, or
        one staged but not committed yet) and the ones this process holds, except those whose blocks are committed. A
        different gap never replaces an owed one, so a restart still waits for each of them.
        """
        check_writer_lock()
        with session_maker() as session:
            recorded = KeyValueStore.raw_gaps(KeyValueStore.get_in(session, RAW_GAP_KEY))
            owed = recorded | self._missing | {block_hash}
            committed = set(session.execute(select(TransactionBlock.block_hash).distinct()
                                            .where(TransactionBlock.block_hash.in_(owed))).scalars())
            owed = frozenset(owed - committed)
            if owed == recorded and self._raw_gap == owed:
                return
            _logger.warning("Block %s is served without its body; raw ingestion waits at the verified boundary for it "
                            "(owed bodies: %d)", block_hash, len(owed))
            KeyValueStore.set(RAW_GAP_KEY, KeyValueStore.format_raw_gaps(owed), session=session)
            KeyValueStore.set_coverage("acceptance", RAW_GAP_REASON, session=session)
            session.commit()
        self._raw_gap = owed

    async def __add_tx_to_queue(self, block_hash, block):
        """
        Adds block's transactions to queue. This is only prepartion without commit!
        Includes stealth outputs, UTXOs, and address_tx processing.
        """
        block_daa_score = int(block["header"]["daaScore"])
        block_time = int(block["header"]["timestamp"])

        # Go through blocks
        for transaction in block["transactions"]:
            tx_id = transaction["verboseData"]["transactionId"]
            is_coinbase = transaction.get("subnetworkId") == COINBASE_SUBNETWORK
            payload = _transaction_payload(transaction)

            # Check, that the transaction isn't prepared yet. Otherwise ignore
            # Often transactions are added in more than one block
            if not self.is_tx_id_in_queue(transaction["verboseData"]["transactionId"]):
                # Add transaction
                self.txs[tx_id] = Transaction(subnetwork_id=transaction["subnetworkId"],
                                              transaction_id=transaction["verboseData"]["transactionId"],
                                              hash=transaction["verboseData"]["hash"],
                                              payload=payload,
                                              mass=transaction["verboseData"].get("mass"),
                                              block_time=int(transaction["verboseData"]["blockTime"]))

                # Add transaction-block relationship
                self.tx_blocks_to_add.append(TransactionBlock(
                    transaction_id=tx_id,
                    block_hash=block_hash
                ))

                # Add transactions output
                for index, out in enumerate(transaction.get("outputs", [])):
                    script_public_key = out["scriptPublicKey"]
                    script_version = script_public_key.get("version", 0)
                    script_hex = script_public_key.get("scriptPublicKey", "")
                    verbose_data = out.get("verboseData", {})
                    address = verbose_data.get("scriptPublicKeyAddress")
                    amount = int(out["amount"])
                    script_type = get_script_type(out)

                    self.txs_output.append(TxOutput(
                        transaction_id=tx_id,
                        output_index=index,
                        amount=amount,
                        script_public_key=bytes.fromhex(script_hex) if script_hex else b'',
                        script_version=script_version,
                        script_type=script_type,
                        script_public_key_address=address))

                    # Process stealth outputs (script_version == 16)
                    if config.ENABLE_STEALTH_INDEXING and script_version == SCRIPT_VERSION_STEALTH:
                        stealth_data = self._parse_stealth_output(
                            tx_id, index, script_hex, amount,
                            block_hash, block_daa_score, block_time, is_coinbase
                        )
                        if stealth_data:
                            self.stealth_outputs.append(stealth_data)

                    # Non-stealth addressable outputs: the UTXO table and the address history (address_tx) are
                    # derived from accepted transactions by VirtualChainProcessor, not from observed ones.

                # Add transactions input
                for index, tx_in in enumerate(transaction.get("inputs", [])):
                    prev_tx_id = tx_in["previousOutpoint"]["transactionId"]
                    prev_index = int(tx_in["previousOutpoint"].get("index", 0))
                    sig_script = tx_in.get("signatureScript", "")

                    self.txs_input.append(TxInput(
                        transaction_id=tx_id,
                        input_index=index,
                        previous_outpoint_hash=prev_tx_id,
                        previous_outpoint_index=prev_index,
                        signature_script=bytes.fromhex(sig_script) if sig_script else b'',
                        sig_op_count=tx_in.get("sigOpCount", 0),
                        sequence=tx_in.get("sequence", 0)))

            else:
                # Transaction ID commits to payload, independently of the witness variant.
                # Fill only previously unavailable bytes and refuse contradictory observations.
                queued = self.txs[tx_id]
                if payload is not None:
                    if queued.payload is not None and queued.payload != payload:
                        raise ValueError("conflicting payload for observed transaction")
                    queued.payload = payload
                self.tx_blocks_to_add.append(TransactionBlock(
                    transaction_id=tx_id,
                    block_hash=block_hash
                ))

    def _parse_stealth_output(self, tx_id, index, script_hex, amount,
                               block_hash, block_daa_score, block_time, is_coinbase):
        """
        Parse stealth script to extract view_tag, ephemeral_pubkey, destination_pubkey.
        Returns StealthOutput entity or None if parsing fails.
        """
        if self.stealth_enricher:
            parsed = self.stealth_enricher._parse_stealth_script(script_hex)
            if parsed:
                return StealthOutput(
                    transaction_id=tx_id,
                    output_index=index,
                    view_tag=parsed["view_tag"],
                    ephemeral_pubkey=parsed["ephemeral_pubkey"],
                    destination_pubkey=parsed["destination_pubkey"],
                    amount=amount,
                    block_hash=block_hash,
                    block_daa_score=block_daa_score,
                    block_time=block_time,
                    anchor_hint=parsed.get("anchor_hint"),
                    is_coinbase=is_coinbase,
                    is_spent=False
                )
        return None

    def _add_txs(self, session):
        """
        Stages queued transactions that are not stored yet, each with all its outputs and inputs. A stored transaction
        retains its accepted/spent state; only missing payload bytes may be filled on re-observation.
        Spends are marked only by VirtualChainProcessor once the spending transaction is accepted.
        """
        stored = dict(session.execute(select(Transaction.transaction_id, Transaction.payload).where(
            Transaction.transaction_id.in_(list(self.txs)))).all()) if self.txs else {}
        for tx_id, previous in stored.items():
            payload = self.txs[tx_id].payload
            if payload is None:
                continue
            if previous is None:
                session.execute(update(Transaction).where(
                    Transaction.transaction_id == tx_id, Transaction.payload.is_(None)).values(payload=payload))
            elif bytes(previous) != payload:
                raise ValueError("conflicting payload for stored transaction")
        new = {tx_id: t for tx_id, t in self.txs.items() if tx_id not in stored}
        session.add_all(new.values())
        session.flush()
        session.add_all([o for o in self.txs_output if o.transaction_id in new])
        session.add_all([i for i in self.txs_input if i.transaction_id in new])
        session.flush()

    def _settle_block_times(self, session):
        """
        transactions.block_time of the queued transactions becomes the earliest timestamp of their stored containing
        blocks, so it no longer depends on which appearance was observed first (a transaction is often mined in
        several parallel blocks; a node serves its blockTime as the containing block's header timestamp). Runs after
        the appearances are staged. A value copied into tx_id_address_mapping follows under BLOCK_TIME_LOCK_ID, which
        a mapping pass holds for its whole transaction. Same rule as the Rust writer's insert::settle_block_times.
        """
        if not self.txs:
            return
        session.flush()
        changed = session.execute(text(
            "UPDATE transactions t SET block_time = m.block_time "
            "FROM (SELECT tb.transaction_id, min(b.timestamp) AS block_time FROM transaction_blocks tb "
            "      JOIN blocks b ON b.hash = tb.block_hash WHERE tb.transaction_id = ANY(:ids) "
            "      GROUP BY tb.transaction_id) m "
            "WHERE t.transaction_id = m.transaction_id AND t.block_time IS DISTINCT FROM m.block_time "
            "RETURNING t.transaction_id"), {"ids": list(self.txs)}).scalars().all()
        if not changed:
            return
        session.execute(text("SELECT pg_advisory_xact_lock(:id)"), {"id": BLOCK_TIME_LOCK_ID})
        session.execute(text(
            "UPDATE tx_id_address_mapping m SET block_time = t.block_time FROM transactions t "
            "WHERE t.transaction_id = ANY(:ids) AND m.transaction_id = t.transaction_id "
            "AND m.block_time IS DISTINCT FROM t.block_time"), {"ids": list(changed)})

    async def __add_block_to_queue(self, block_hash, block):
        """
        Adds a block to the queue, which is used for adding a cluster
        """
        # Safely get parent hashes from all levels
        parents_data = block["header"].get("parents", [])

        block_entity = Block(hash=block_hash,
                             accepted_id_merkle_root=block["header"]["acceptedIdMerkleRoot"],
                             difficulty=block["verboseData"]["difficulty"],
                             selected_parent_hash=block["verboseData"]["selectedParentHash"],
                             bits=block["header"]["bits"],
                             blue_score=int(block["header"]["blueScore"]),
                             blue_work=block["header"]["blueWork"],
                             daa_score=int(block["header"]["daaScore"]),
                             hash_merkle_root=block["header"]["hashMerkleRoot"],
                             nonce=int(block["header"]["nonce"]),
                             pruning_point=block["header"]["pruningPoint"],
                             timestamp=int(block["header"]["timestamp"]),
                             utxo_commitment=block["header"]["utxoCommitment"],
                             version=block["header"]["version"])

        # is_chain_block is left to VirtualChainProcessor: it follows the applied selected chain, not this observation
        # Remove existing block_parents for this block (will be re-added)
        self.block_parents_to_add = [bp for bp in self.block_parents_to_add if bp.block_hash != block_hash]

        # Add parent relationships for all levels
        for level, parent_level_data in enumerate(parents_data):
            for parent_hash in parent_level_data.get("parentHashes", []):
                self.block_parents_to_add.append(BlockParent(
                    block_hash=block_hash,
                    parent_hash=parent_hash,
                    parent_level=level
                ))

        # remove same block hash
        self.blocks_to_add = [b for b in self.blocks_to_add if b.hash != block_hash]
        self.blocks_to_add.append(block_entity)

    def _add_blocks(self, session):
        """
        Stages queued blocks. A re-observed block is updated in place: deleting it would cascade to its
        transaction_blocks and block_parents rows (ON DELETE CASCADE) and lose appearances of accepted transactions.
        """
        stored = set(session.execute(select(Block.hash).where(
            Block.hash.in_([b.hash for b in self.blocks_to_add]))).scalars()) if self.blocks_to_add else set()
        for b in self.blocks_to_add:
            if b.hash in stored:
                session.merge(b)
            else:
                session.add(b)
        session.flush()
        if stored:  # after a (re)start from the durable cursor: how much was fetched again, never the whole chain
            _logger.info("Re-fetched %d already stored blocks (of %d in this cluster)", len(stored),
                         len(self.blocks_to_add))

    def is_tx_id_in_queue(self, tx_id):
        """
        Checks if given TX ID is already in the queue
        """
        return tx_id in self.txs

    def _add_block_parents(self, session):
        """Stages parent links that are not stored yet; a block's parents are immutable, so none is deleted."""
        if not self.block_parents_to_add:
            return
        stored = {tuple(r) for r in session.execute(
            select(BlockParent.block_hash, BlockParent.parent_hash)
            .where(BlockParent.block_hash.in_({bp.block_hash for bp in self.block_parents_to_add})))}
        for bp in self.block_parents_to_add:
            key = (bp.block_hash, bp.parent_hash)  # the same parent can appear at several levels
            if key not in stored:
                stored.add(key)
                session.add(bp)
        session.flush()

    def _add_transaction_blocks(self, session):
        """Stages appearances (transaction, block) that are not stored yet."""
        if not self.tx_blocks_to_add:
            return
        stored = {tuple(r) for r in session.execute(
            select(TransactionBlock.transaction_id, TransactionBlock.block_hash)
            .where(TransactionBlock.transaction_id.in_({tb.transaction_id for tb in self.tx_blocks_to_add})))}
        for tb in self.tx_blocks_to_add:
            key = (tb.transaction_id, tb.block_hash)
            if key not in stored:
                stored.add(key)
                session.add(tb)
        session.flush()

    def _add_stealth_outputs(self, session):
        """Stages stealth rows that are not stored yet; an existing row keeps its selected-chain state."""
        if not config.ENABLE_STEALTH_INDEXING or not self.stealth_outputs:
            return

        existing = set()
        for so in self.stealth_outputs:
            key = (so.transaction_id, so.output_index)
            if key in existing:
                continue
            existing.add(key)

            # Check if already in DB
            exists = session.query(StealthOutput).filter(
                StealthOutput.transaction_id == so.transaction_id,
                StealthOutput.output_index == so.output_index
            ).first()

            if not exists:
                # A row first stored after its transaction (a legacy index, or a direct call) may belong to an
                # accepted transaction or a spent output: take both from the selected-chain state.
                so.is_accepted = session.query(Transaction.is_accepted).filter(
                    Transaction.transaction_id == so.transaction_id).scalar() is True
                so.is_spent = session.query(TxOutput.is_spent).filter(
                    TxOutput.transaction_id == so.transaction_id,
                    TxOutput.output_index == so.output_index).scalar() is True
                session.add(so)
        session.flush()

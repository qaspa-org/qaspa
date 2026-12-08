# encoding: utf-8

import asyncio
import logging
from datetime import datetime

from sqlalchemy.exc import IntegrityError

from dbsession import session_maker
from models.Block import Block
from models.BlockParent import BlockParent
from models.Transaction import Transaction, TxOutput, TxInput
from models.TransactionBlock import TransactionBlock
from models.Stealth import StealthOutput, Utxo, AddressTx, SCRIPT_VERSION_STEALTH
from stealth_enricher import StealthEnricher, is_stealth_output, get_script_type
from config import config
from utils.Event import Event

_logger = logging.getLogger(__name__)

# Coinbase subnetwork ID
COINBASE_SUBNETWORK = "0000000000000000000000000000000000000001"

CLUSTER_SIZE_INITIAL = 180 * 20
CLUSTER_SIZE_SYNCED = 5
CLUSTER_WAIT_SECONDS = 4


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

        # Stealth/UTXO/AddressTx queues
        self.stealth_outputs = []
        self.utxos = []
        self.address_txs = []

        # Stealth enricher for RPC calls
        self.stealth_enricher = StealthEnricher(client) if config.ENABLE_STEALTH_INDEXING else None

        # Did the loop already see the DAG tip
        self.synced = False

        # Lock for protecting shared state (txs, blocks_to_add, etc.)
        self._state_lock = asyncio.Lock()

    async def loop(self, start_point):
        # go through each block added to DAG
        async for block_hash, block in self.blockiter(start_point):
            # prepare add block and tx to database
            await self.__add_block_to_queue(block_hash, block)
            await self.__add_tx_to_queue(block_hash, block)

            # if cluster size is reached, insert to database
            if len(self.blocks_to_add) >= (CLUSTER_SIZE_INITIAL if not self.synced else CLUSTER_SIZE_SYNCED):
                await self.commit_blocks()
                await self.commit_block_parents()
                await self.commit_txs()
                await self.commit_transaction_blocks()
                await self.commit_stealth_outputs()
                await self.commit_utxos()
                await self.commit_address_txs()
                await self.on_commited()

    async def blockiter(self, start_point):
        """
        generator for iterating the blocks added to the blockDAG
        """
        low_hash = start_point
        while True:
            resp = await self.client.request("getBlocksRequest",
                                             params={
                                                 "lowHash": low_hash,
                                                 "includeTransactions": True,
                                                 "includeBlocks": True
                                             },
                                             timeout=60)

            # if it's not synced, get the tiphash, which has to be found for getting synced
            if not self.synced:
                daginfo = await self.client.request("getBlockDagInfoRequest", {})

            # go through each block and yield
            for i, _ in enumerate(resp["getBlocksResponse"].get("blockHashes", [])):

                if not self.synced:
                    tip_hashes = daginfo.get("getBlockDagInfoResponse", {}).get("tipHashes", [])
                    if tip_hashes and tip_hashes[0] == _:
                        _logger.info('Found tip hash. Generator is synced now.')
                        self.synced = True

                # ignore the first block, which is not start point. It is already processed by previous request
                if _ == low_hash and _ != start_point:
                    continue

                # yield blockhash and it's data
                yield _, resp["getBlocksResponse"]["blocks"][i]

            # new low hash is the last hash of previous response
            if len(resp["getBlocksResponse"].get("blockHashes", [])) > 1:
                low_hash = resp["getBlocksResponse"]["blockHashes"][-1]
            else:
                _logger.debug('')
                await asyncio.sleep(2)

            # if synced, poll blocks after 1s
            if self.synced:
                _logger.debug(f'Waiting for the next blocks request. ({len(self.blocks_to_add)}/{CLUSTER_SIZE_SYNCED})')
                await asyncio.sleep(CLUSTER_WAIT_SECONDS)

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

            # Check, that the transaction isn't prepared yet. Otherwise ignore
            # Often transactions are added in more than one block
            if not self.is_tx_id_in_queue(transaction["verboseData"]["transactionId"]):
                # Add transaction
                self.txs[tx_id] = Transaction(subnetwork_id=transaction["subnetworkId"],
                                              transaction_id=transaction["verboseData"]["transactionId"],
                                              hash=transaction["verboseData"]["hash"],
                                              mass=transaction["verboseData"].get("mass"),
                                              block_time=int(transaction["verboseData"]["blockTime"]))

                # Add transaction-block relationship
                self.tx_blocks_to_add.append(TransactionBlock(
                    transaction_id=tx_id,
                    block_hash=block_hash
                ))

                # Track addresses for address_tx
                address_amounts = {}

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
                        script_type=verbose_data.get("scriptPublicKeyType", script_type),
                        script_public_key_address=address))

                    # Process stealth outputs (script_version == 16)
                    if config.ENABLE_STEALTH_INDEXING and script_version == SCRIPT_VERSION_STEALTH:
                        stealth_data = self._parse_stealth_output(
                            tx_id, index, script_hex, amount,
                            block_hash, block_daa_score, block_time, is_coinbase
                        )
                        if stealth_data:
                            self.stealth_outputs.append(stealth_data)

                    # Process UTXO for non-stealth addressable outputs
                    elif config.ENABLE_UTXO_TABLE and address:
                        self.utxos.append(Utxo(
                            transaction_id=tx_id,
                            output_index=index,
                            address=address,
                            amount=amount,
                            script_public_key=script_hex,
                            script_type=script_type,
                            is_coinbase=is_coinbase,
                            block_daa_score=block_daa_score
                        ))

                        # Track for address_tx (received)
                        if config.ENABLE_ADDRESS_TX:
                            key = (address, False)
                            address_amounts[key] = address_amounts.get(key, 0) + amount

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

                # Create address_tx entries
                if config.ENABLE_ADDRESS_TX:
                    for (addr, is_input), total_amount in address_amounts.items():
                        self.address_txs.append(AddressTx(
                            address=addr,
                            transaction_id=tx_id,
                            is_input=is_input,
                            amount=total_amount,
                            block_daa_score=block_daa_score,
                            block_time=block_time
                        ))
            else:
                # If the TX is already in the Queue, just add another transaction-block relationship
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

    async def commit_txs(self):
        """
        Add all queued transactions and it's in- and outputs to database
        """
        # First check for already existing transactions and remove from queue
        tx_ids_to_add = list(self.txs.keys())
        with session_maker() as session:
            existing_tx_ids = set(
                row[0] for row in session.query(Transaction.transaction_id)
                .filter(Transaction.transaction_id.in_(tx_ids_to_add)).all()
            )
            for tx_id in existing_tx_ids:
                self.txs.pop(tx_id, None)

        # Go through all transactions which were not in the database and add now.
        with session_maker() as session:
            # go through queues and add
            for _ in self.txs.values():
                session.add(_)

            for tx_output in self.txs_output:
                if tx_output.transaction_id in self.txs:
                    session.add(tx_output)

            for tx_input in self.txs_input:
                if tx_input.transaction_id in self.txs:
                    session.add(tx_input)

            # Mark spent outputs based on inputs
            for tx_input in self.txs_input:
                if tx_input.transaction_id in self.txs:
                    session.query(TxOutput).filter(
                        TxOutput.transaction_id == tx_input.previous_outpoint_hash,
                        TxOutput.output_index == tx_input.previous_outpoint_index
                    ).update({
                        "is_spent": True,
                        "spending_tx_id": tx_input.transaction_id,
                        "spending_input_index": tx_input.input_index
                    })

            try:
                session.commit()
                _logger.debug(f'Added {len(self.txs)} TXs to database')

                # reset queues
                self.txs = {}
                self.txs_input = []
                self.txs_output = []

            except IntegrityError:
                session.rollback()
                _logger.error(f'Error adding TXs to database')
                raise

    async def __add_block_to_queue(self, block_hash, block):
        """
        Adds a block to the queue, which is used for adding a cluster
        """
        # Safely get parent hashes from all levels
        parents_data = block["header"].get("parents", [])

        block_entity = Block(hash=block_hash,
                             accepted_id_merkle_root=block["header"]["acceptedIdMerkleRoot"],
                             difficulty=block["verboseData"]["difficulty"],
                             is_chain_block=block["verboseData"].get("isChainBlock", False),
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

    async def commit_blocks(self):
        """
        Insert queued blocks to database
        """
        # delete already set old blocks
        with session_maker() as session:
            d = session.query(Block).filter(
                Block.hash.in_([b.hash for b in self.blocks_to_add])).delete()
            session.commit()

        # insert blocks
        with session_maker() as session:
            for _ in self.blocks_to_add:
                session.add(_)
            try:
                session.commit()
                _logger.debug(f'Added {len(self.blocks_to_add)} blocks to database. '
                              f'Timestamp: {self.blocks_to_add[-1].timestamp}')

                # reset queue
                self.blocks_to_add = []
            except IntegrityError:
                session.rollback()
                _logger.error('Error adding group of blocks')
                raise

    def is_tx_id_in_queue(self, tx_id):
        """
        Checks if given TX ID is already in the queue
        """
        return tx_id in self.txs

    async def commit_block_parents(self):
        """
        Insert queued block_parents to database.
        Handles duplicates (same parent_hash can appear at multiple levels).
        """
        if not self.block_parents_to_add:
            return

        with session_maker() as session:
            # Delete existing parents for blocks we're about to add
            block_hashes = set(bp.block_hash for bp in self.block_parents_to_add)
            session.query(BlockParent).filter(
                BlockParent.block_hash.in_(block_hashes)
            ).delete()
            session.commit()

        with session_maker() as session:
            # Deduplicate block_parents by (block_hash, parent_hash) - keep first occurrence
            seen = set()
            unique_parents = []
            for bp in self.block_parents_to_add:
                key = (bp.block_hash, bp.parent_hash)
                if key not in seen:
                    seen.add(key)
                    unique_parents.append(bp)

            # Add deduplicated block_parents
            for bp in unique_parents:
                session.add(bp)

            try:
                session.commit()
                _logger.debug(f'Added {len(unique_parents)} block_parents to database')
                self.block_parents_to_add = []
            except IntegrityError:
                session.rollback()
                _logger.error('Error adding block_parents to database')
                raise

    async def commit_transaction_blocks(self):
        """
        Insert queued transaction_blocks to database.
        Handles duplicates gracefully (same tx can be in multiple blocks).
        """
        if not self.tx_blocks_to_add:
            return

        with session_maker() as session:
            # Filter out duplicates within queue
            seen = set()
            unique_tx_blocks = []
            for tb in self.tx_blocks_to_add:
                key = (tb.transaction_id, tb.block_hash)
                if key not in seen:
                    seen.add(key)
                    unique_tx_blocks.append(tb)

            # Check which ones already exist
            for tb in unique_tx_blocks:
                exists = session.query(TransactionBlock).filter(
                    TransactionBlock.transaction_id == tb.transaction_id,
                    TransactionBlock.block_hash == tb.block_hash
                ).first()
                if not exists:
                    session.add(tb)

            try:
                session.commit()
                _logger.debug(f'Added transaction_blocks to database')
                self.tx_blocks_to_add = []
            except IntegrityError:
                session.rollback()
                _logger.error('Error adding transaction_blocks to database')
                raise

    async def commit_stealth_outputs(self):
        """
        Insert queued stealth outputs to database.
        Uses upsert to handle duplicates (same tx_id + output_index).
        """
        if not config.ENABLE_STEALTH_INDEXING or not self.stealth_outputs:
            return

        with session_maker() as session:
            # Check for existing stealth outputs to avoid duplicates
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
                    session.add(so)

            try:
                session.commit()
                count = len(self.stealth_outputs)
                if count > 0:
                    _logger.debug(f'Added {count} stealth outputs to database')
                self.stealth_outputs = []
            except IntegrityError:
                session.rollback()
                _logger.error('Error adding stealth outputs to database')
                raise

    async def commit_utxos(self):
        """
        Insert queued UTXOs to database.
        Also marks spent UTXOs based on transaction inputs.
        """
        if not config.ENABLE_UTXO_TABLE:
            return

        with session_maker() as session:
            # First, mark spent UTXOs from inputs
            for tx_input in self.txs_input:
                if tx_input.transaction_id in self.txs:
                    # Delete UTXO that was spent
                    session.query(Utxo).filter(
                        Utxo.transaction_id == tx_input.previous_outpoint_hash,
                        Utxo.output_index == tx_input.previous_outpoint_index
                    ).delete()

            # Add new UTXOs (check for duplicates)
            existing = set()
            for utxo in self.utxos:
                key = (utxo.transaction_id, utxo.output_index)
                if key in existing:
                    continue
                existing.add(key)

                # Check if already in DB
                exists = session.query(Utxo).filter(
                    Utxo.transaction_id == utxo.transaction_id,
                    Utxo.output_index == utxo.output_index
                ).first()

                if not exists:
                    session.add(utxo)

            try:
                session.commit()
                count = len(self.utxos)
                if count > 0:
                    _logger.debug(f'Added {count} UTXOs to database')
                self.utxos = []
            except IntegrityError:
                session.rollback()
                _logger.error('Error adding UTXOs to database')
                raise

    async def commit_address_txs(self):
        """
        Insert queued address_tx entries to database.
        """
        if not config.ENABLE_ADDRESS_TX or not self.address_txs:
            return

        with session_maker() as session:
            # Check for duplicates (same address + tx_id + is_input)
            existing = set()
            for atx in self.address_txs:
                key = (atx.address, atx.transaction_id, atx.is_input)
                if key in existing:
                    continue
                existing.add(key)

                # Check if already in DB
                exists = session.query(AddressTx).filter(
                    AddressTx.address == atx.address,
                    AddressTx.transaction_id == atx.transaction_id,
                    AddressTx.is_input == atx.is_input
                ).first()

                if not exists:
                    session.add(atx)

            try:
                session.commit()
                count = len(self.address_txs)
                if count > 0:
                    _logger.debug(f'Added {count} address_tx entries to database')
                self.address_txs = []
            except IntegrityError:
                session.rollback()
                _logger.error('Error adding address_tx entries to database')
                raise

    async def mark_stealth_spent(self, tx_id: str, output_index: int):
        """
        Mark a stealth output as spent.
        Called when processing inputs that spend stealth outputs.
        """
        if not config.ENABLE_STEALTH_INDEXING:
            return

        with session_maker() as session:
            session.query(StealthOutput).filter(
                StealthOutput.transaction_id == tx_id,
                StealthOutput.output_index == output_index
            ).update({"is_spent": True})
            session.commit()

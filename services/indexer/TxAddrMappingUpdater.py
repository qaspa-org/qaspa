# encoding: utf-8

import json
import logging
import time
from datetime import datetime, timedelta

from sqlalchemy import text

from dbsession import BLOCK_TIME_LOCK_ID, session_maker, check_writer_lock
from helper import KeyValueStore
from models.TxAddrMapping import TxAddrMapping

LIMIT = 1000
PRECONDITION_RETRIES = 2
UNRESOLVED_KEY = "address_mapping_unresolved_input_ids"
UNRESOLVED_LIMIT = 10_000
# set while unresolved ids above it were not retained (overflow): the next passes rescan from it
UNRESOLVED_RESCAN_KEY = "address_mapping_unresolved_rescan_from"

_logger = logging.getLogger(__name__)


class TxAddrMappingUpdater(object):
    def __init__(self):
        self.last_block_time = None
        self.id_counter_inputs = None
        self.id_counter_outputs = None
        self.shutdown_event = None  # Will be set from main.py

    def precondition(self):
        with session_maker() as s:
            self.id_counter_inputs = int(KeyValueStore.get("last_id_counter_inputs") or 0)
            self.id_counter_outputs = int(KeyValueStore.get("last_id_counter_outputs") or 0)

    @staticmethod
    def minimum_timestamp():
        return round((datetime.now() - timedelta(minutes=1)).timestamp() * 1000)

    def _should_shutdown(self):
        """Check if shutdown was requested"""
        return self.shutdown_event is not None and self.shutdown_event.is_set()

    def _interruptible_sleep(self, seconds):
        """Sleep that can be interrupted by shutdown event"""
        if self.shutdown_event is not None:
            self.shutdown_event.wait(seconds)
        else:
            time.sleep(seconds)

    def loop(self):
        self.precondition()

        error_cnt = 0

        _logger.debug('Start TxAddrMappingUpdater')  # type: TxAddrMapping

        while not self._should_shutdown():
            last_id_counter_inputs = self.id_counter_inputs
            last_id_counter_outputs = self.id_counter_outputs
            try:
                count_inputs, count_outputs = self.step()
            except Exception:
                error_cnt += 1
                if error_cnt <= 3:
                    self._interruptible_sleep(10)
                    continue
                raise

            _logger.info(f"Updated {count_inputs} input mappings.")
            _logger.info(f"Updated {count_outputs} outputs mappings.")
            _logger.debug(f"Next TX-Input ID: {self.id_counter_inputs}. Next TX-Output ID: {self.id_counter_outputs}.")

            if last_id_counter_inputs + LIMIT > self.id_counter_inputs and \
                    last_id_counter_outputs + LIMIT > self.id_counter_outputs:
                self._interruptible_sleep(10)

        _logger.info('TxAddrMappingUpdater shutting down gracefully')

    def step(self):
        """
        One mapping pass in one SQL transaction: outputs and inputs in the next id ranges, inputs stored earlier whose
        previous output arrived in this output range, then both counters. The counters can therefore pass an input
        whose previous output is not stored yet without losing it: the pass that stores that output maps the input.
        A previous output outside the indexed history is never stored and its input stays unmapped.
        """
        old_in, old_out = self.id_counter_inputs, self.id_counter_outputs
        check_writer_lock()
        with session_maker() as s:
            # held for the pass: a raw commit that lowers a copied block_time waits for it, then corrects these rows
            s.execute(text("SELECT pg_advisory_xact_lock(:id)"), {"id": BLOCK_TIME_LOCK_ID})
            latest_in = s.execute(text("SELECT id FROM tx_inputs ORDER by id DESC LIMIT 1")).scalar() or 0
            latest_out = s.execute(text("SELECT id FROM tx_outputs ORDER by id DESC LIMIT 1")).scalar() or 0
            max_in, max_out = min(old_in + LIMIT, latest_in), min(old_out + LIMIT, latest_out)
            count_outputs, _ = self.update_outputs(old_out, max_out, s)
            count_inputs, _ = self.update_inputs(old_in, max_in, s)
            count_inputs += self.update_inputs_of_outputs(old_out, max_out, s)

            gap = self._unresolved_gap(s, old_in, max_in, max_out) or \
                ("address_mapping_behind" if (max_in, max_out) != (latest_in, latest_out) else "")
            # also when the key was never written: /ready lists a view only once its coverage key exists
            if KeyValueStore.get_in(s, "coverage_address_mapping") != gap:
                KeyValueStore.set_coverage("address_mapping", gap, session=s)

            KeyValueStore.set("last_id_counter_inputs", max_in, session=s)
            KeyValueStore.set("last_id_counter_outputs", max_out, session=s)
            s.commit()
        self.id_counter_inputs, self.id_counter_outputs = max_in, max_out
        return count_inputs, count_outputs

    @staticmethod
    def _unresolved_gap(s, old_in, max_in, max_out):
        """
        On a genesis-history index every predecessor of a selected-chain accepted spend is indexed, so an accepted
        input whose previous output is not mapped yet is a real address-coverage gap. The ids of passed inputs whose
        previous output is not among outputs with ids <= max_out are kept (one raw writer commits ids in order, so
        that bound is exact) and rechecked each pass; only those of accepted transactions hold readiness, so an
        unaccepted transaction spending an output that never existed cannot. A partial-history index declares its
        range through history_from_genesis instead; its pre-history predecessors are not tracked.

        At most UNRESOLVED_LIMIT ids are kept, the lowest ones. On overflow every id that was not kept is above the
        highest kept id, which is stored durably (UNRESOLVED_RESCAN_KEY, in this transaction): each later pass, also
        after a restart, rescans all passed inputs above it, and only a pass whose complete set fits clears it and the
        overflow gap. Truncation therefore never forgets an unresolved input.
        """
        if KeyValueStore.get_in(s, "history_from_genesis") != "true":
            return ""
        stored = KeyValueStore.get_in(s, UNRESOLVED_KEY)
        try:
            ids = json.loads(stored) if stored is not None else []
            first_new = old_in
        except ValueError:  # an earlier count-only value: rebuild from all passed inputs
            ids, first_new = [], 0
        rescan_from = KeyValueStore.get_in(s, UNRESOLVED_RESCAN_KEY)
        if rescan_from:
            first_new = min(first_new, int(rescan_from))
        ids = sorted(s.execute(text("""SELECT i.id FROM tx_inputs i
            LEFT JOIN tx_outputs o ON o.transaction_id = i.previous_outpoint_hash
                AND o.output_index = i.previous_outpoint_index AND o.id <= :maxOut
            WHERE o.id IS NULL AND (i.id = ANY(:ids) OR (i.id > :minIn AND i.id <= :maxIn))"""),
            {"ids": ids, "minIn": first_new, "maxIn": max_in, "maxOut": max_out}).scalars())
        kept = ids[:UNRESOLVED_LIMIT]
        KeyValueStore.set(UNRESOLVED_KEY, json.dumps(kept), session=s)
        if len(ids) > UNRESOLVED_LIMIT:
            KeyValueStore.set(UNRESOLVED_RESCAN_KEY, str(kept[-1]), session=s)
            return "address_mapping_unresolved_overflow"
        if rescan_from:
            KeyValueStore.set(UNRESOLVED_RESCAN_KEY, "", session=s)  # the complete set is retained again
        accepted = s.execute(text("""SELECT count(*) FROM tx_inputs i
            JOIN transactions t ON t.transaction_id = i.transaction_id AND t.is_accepted
            WHERE i.id = ANY(:ids)"""), {"ids": ids}).scalar()
        return "address_mapping_unresolved_inputs" if accepted else ""

    @staticmethod
    def update_inputs_of_outputs(min_id: int, max_id: int, s):
        """Maps already stored inputs that spend outputs with ids in (min_id, max_id]."""
        return s.execute(text("""INSERT INTO tx_id_address_mapping (transaction_id, address, block_time)
            SELECT DISTINCT tx_inputs.transaction_id, tx_outputs.script_public_key_address, transactions.block_time
            FROM tx_outputs
            JOIN tx_inputs ON tx_inputs.previous_outpoint_hash = tx_outputs.transaction_id
                AND tx_inputs.previous_outpoint_index = tx_outputs.output_index
            JOIN transactions ON transactions.transaction_id = tx_inputs.transaction_id
            WHERE tx_outputs.id > :minId AND tx_outputs.id <= :maxId
               AND tx_outputs.script_public_key_address IS NOT NULL
            ON CONFLICT DO NOTHING"""), {"minId": min_id, "maxId": max_id}).rowcount

    def get_last_block_time(self, start_block_time):
        with session_maker() as s:
            result = s.execute(text(f"""SELECT
                transactions.block_time

                FROM transactions
                WHERE transactions.block_time >= :blocktime
                 ORDER by transactions.block_time ASC
                 LIMIT {LIMIT}"""), {"blocktime": start_block_time}).all()

        try:
            return result[-1][0]
        except (TypeError, IndexError):
            return start_block_time

    def update_inputs(self, min_id: int, max_id: int, s):
        result = s.execute(text("""INSERT INTO tx_id_address_mapping (transaction_id, address, block_time)

            SELECT DISTINCT * FROM (
                SELECT tx_inputs.transaction_id,
                       tx_outputs.script_public_key_address,
                       transactions.block_time FROM tx_inputs
                LEFT JOIN tx_outputs ON

                    tx_outputs.transaction_id = tx_inputs.previous_outpoint_hash AND
                    tx_outputs.output_index = tx_inputs.previous_outpoint_index

                LEFT JOIN transactions ON transactions.transaction_id = tx_inputs.transaction_id

                WHERE tx_inputs.id > :minId AND tx_inputs.id <= :maxId
                   AND tx_outputs.script_public_key_address IS NOT NULL
                ORDER by tx_inputs.id
                ) as distinct_query

             ON CONFLICT DO NOTHING
                     RETURNING block_time;"""), {"minId": min_id, "maxId": max_id})

        try:
            result = result.all()
            return len(result), result[-1][0]
        except IndexError:
            return 0, None

    def update_outputs(self, min_id: int, max_id: int, s):
        result = s.execute(text("""
            INSERT INTO tx_id_address_mapping (transaction_id, address, block_time)

            (SELECT sq.*, transactions.block_time FROM (SELECT transaction_id, script_public_key_address
            FROM tx_outputs
            WHERE tx_outputs.id > :minId and tx_outputs.id <= :maxId
               AND tx_outputs.script_public_key_address IS NOT NULL  -- the mapping address is NOT NULL
            ORDER by tx_outputs.id DESC) as sq
            JOIN transactions ON transactions.transaction_id = sq.transaction_id)

             ON CONFLICT DO NOTHING
             RETURNING block_time;"""), {"minId": min_id, "maxId": max_id})

        try:
            result = result.all()
            return len(result), result[-1][0]
        except IndexError:
            return 0, None

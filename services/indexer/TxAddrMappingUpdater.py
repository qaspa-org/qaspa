# encoding: utf-8

import logging
import time
from datetime import datetime, timedelta

from sqlalchemy import text

from dbsession import session_maker
from helper import KeyValueStore
from models.TxAddrMapping import TxAddrMapping

LIMIT = 1000
PRECONDITION_RETRIES = 2
UNRESOLVED_KEY = "address_mapping_unresolved_inputs"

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
        with session_maker() as s:
            latest_in = s.execute(text("SELECT id FROM tx_inputs ORDER by id DESC LIMIT 1")).scalar() or 0
            latest_out = s.execute(text("SELECT id FROM tx_outputs ORDER by id DESC LIMIT 1")).scalar() or 0
            max_in, max_out = min(old_in + LIMIT, latest_in), min(old_out + LIMIT, latest_out)
            count_outputs, _ = self.update_outputs(old_out, max_out, s)
            count_inputs, _ = self.update_inputs(old_in, max_in, s)
            count_inputs += self.update_inputs_of_outputs(old_out, max_out, s)

            # Address coverage: inputs passed by the counter whose previous output is not mapped yet. One writer
            # stores raw rows in id order, one transaction per cluster, so every id up to a visible maximum is
            # committed and an input counted here is resolved exactly once, by the pass that maps its output.
            unresolved = KeyValueStore.get_in(s, UNRESOLVED_KEY)
            unresolved = int(unresolved) if unresolved is not None else self._unresolved(s, 0, old_in, old_out)
            unresolved += self._unresolved(s, old_in, max_in, max_out) - s.execute(text("""SELECT count(*)
                FROM tx_outputs o JOIN tx_inputs i ON i.previous_outpoint_hash = o.transaction_id
                    AND i.previous_outpoint_index = o.output_index
                WHERE o.id > :minOut AND o.id <= :maxOut AND i.id <= :maxIn"""),
                {"minOut": old_out, "maxOut": max_out, "maxIn": old_in}).scalar()
            gap = "address_mapping_unresolved_inputs" if unresolved else \
                "address_mapping_behind" if (max_in, max_out) != (latest_in, latest_out) else ""
            if (KeyValueStore.get_in(s, "coverage_address_mapping") or "") != gap:
                KeyValueStore.set_coverage("address_mapping", gap, session=s)

            KeyValueStore.set(UNRESOLVED_KEY, str(unresolved), session=s)
            KeyValueStore.set("last_id_counter_inputs", max_in, session=s)
            KeyValueStore.set("last_id_counter_outputs", max_out, session=s)
            s.commit()
        self.id_counter_inputs, self.id_counter_outputs = max_in, max_out
        return count_inputs, count_outputs

    @staticmethod
    def _unresolved(s, min_in, max_in, max_out):
        """Inputs with ids in (min_in, max_in] whose previous output is not among outputs with ids <= max_out."""
        return s.execute(text("""SELECT count(*) FROM tx_inputs i
            LEFT JOIN tx_outputs o ON o.transaction_id = i.previous_outpoint_hash
                AND o.output_index = i.previous_outpoint_index
            WHERE i.id > :minIn AND i.id <= :maxIn AND (o.id IS NULL OR o.id > :maxOut)"""),
            {"minIn": min_in, "maxIn": max_in, "maxOut": max_out}).scalar()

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

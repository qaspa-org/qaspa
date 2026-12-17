# encoding: utf-8
import asyncio
import logging

from BlocksProcessor import BlocksProcessor
from VirtualChainProcessor import durable_cursor
from helper import KeyValueStore
from kaspad.KaspadMultiClient import NoAvailableKaspadError
from kaspad.KaspadThread import KaspadCommunicationError

_logger = logging.getLogger(__name__)

# bounded backoff between reconnect attempts after the verified source is lost
RECONNECT_MIN_SECONDS = 1
RECONNECT_MAX_SECONDS = 30
SOURCE_ERRORS = (NoAvailableKaspadError, KaspadCommunicationError)
# On SIGTERM the final acceptance attempt ends within this bound, well below the operator's stop wait
# (release-bundle pilot.sh: stop_service indexer 120); what it does not apply resumes from the durable cursor.
SHUTDOWN_ACCEPTANCE_SECONDS = 60


class SourceFollower(object):
    """
    Runs the raw loop (with the acceptance wake-up) from the durable cursor and survives the loss of every verified
    endpoint: the index is marked incomplete (source_<status>, so /ready is not_ready), the endpoints are reclassified
    with bounded backoff, and the loop resumes from the durable cursor once one is verified again against the stored
    identity and the expected Genesis. Blocks queued but not committed when the source was lost are dropped; they are
    fetched again from the cursor. Any other error still ends the process.
    """

    def __init__(self, client, vcp, sleep=None):
        self.client = client
        self.vcp = vcp
        self.bp = None  # the running raw loop, if any (its queue is committed on shutdown)
        self.reconnects = 0
        self._sleep = sleep or asyncio.sleep

    async def run(self, start_hash=None):
        start = start_hash
        while True:
            self.bp = BlocksProcessor(self.client)
            self.bp.on_commited += self.vcp.on_blocks_committed
            try:
                await self.bp.loop(start or durable_cursor())
                return
            except SOURCE_ERRORS as ex:
                self.bp, start = None, None
                _logger.error("Lost the verified kaspad source (%s); reconnecting from the durable cursor", ex)
            await self.reconnect()

    async def reconnect(self):
        delay = RECONNECT_MIN_SECONDS
        while True:
            # readiness must not outlive the source the index was following
            KeyValueStore.set_coverage("acceptance", f"source_{self.client.status or 'unavailable'}")
            await self._sleep(delay)
            # the index stays bound to the configured Genesis; every endpoint is verified again against it
            KeyValueStore.verify_expected_genesis(self.client.expected_genesis)
            await self.client.initialize_all()
            if not self.client.status:
                self.reconnects += 1
                _logger.info("Verified kaspad source available again; resuming from cursor %s", durable_cursor())
                return
            delay = min(delay * 2, RECONNECT_MAX_SECONDS)
            _logger.info("No verified kaspad yet (%s); next attempt in %ss", self.client.status, delay)

    async def shutdown(self, deadline=SHUTDOWN_ACCEPTANCE_SECONDS):
        """
        After the raw loop was cancelled: store the queued partial cluster (database only), then make at most one
        acceptance attempt, bounded by ``deadline``. A pass still running, or the one the commit just woke, waits on
        its RPC and applies nothing before the response; it is cancelled and its pending wake-up dropped, since the
        final attempt starts after every commit and sees all stored blocks.
        """
        bp = self.bp
        if bp is not None and bp.blocks_to_add:
            await bp.commit_all()
        self.vcp._pending = False
        task = self.vcp._task
        if task is not None and not task.done():
            task.cancel()
            await asyncio.gather(task, return_exceptions=True)
        try:
            await asyncio.wait_for(self.vcp.yield_to_database(), deadline)
        except SOURCE_ERRORS:  # stopped while no verified source answers: nothing more to apply
            _logger.info("No verified source for a final acceptance pass.")
        except asyncio.TimeoutError:
            _logger.warning("Final acceptance pass did not finish within %ss; it resumes from the durable cursor",
                            deadline)

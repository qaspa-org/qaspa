"""
SIGTERM shutdown (main.py -> SourceFollower.shutdown): the queued raw cluster is stored, then at most one acceptance
attempt runs, bounded below the operator's stop wait (release-bundle pilot.sh waits 120 s for the indexer). Before,
shutdown awaited the running acceptance drain, which also ran the wake-up the final commit queued, and then started a
separate final pass: up to three selected-chain RPCs, none bounded, so a stalled source kept the process alive past the
stop deadline. Unapplied acceptance work resumes from the durable cursor.
"""
import asyncio
import time

import SourceFollower as follower_module
from SourceFollower import SourceFollower
from VirtualChainProcessor import VirtualChainProcessor


class Source:
    """Each acceptance pass is one selected-chain RPC; stalled ones never answer."""

    def __init__(self, stalled):
        self.stalled, self.started, self.applied = stalled, 0, 0

    async def yield_to_database(self):
        self.started += 1
        if self.stalled:
            await asyncio.Event().wait()
        await asyncio.sleep(0.01)
        self.applied += 1


class Raw:
    def __init__(self, vcp, log):
        self.blocks_to_add, self.vcp, self.log = ["queued"], vcp, log

    async def commit_all(self):
        self.log.append("raw commit")
        self.blocks_to_add = []
        await self.vcp.on_blocks_committed()  # the commit wakes acceptance, as in BlocksProcessor


def stopping(stalled, deadline):
    source, log = Source(stalled), []
    vcp = VirtualChainProcessor(None, None)
    vcp.yield_to_database = source.yield_to_database
    follower = SourceFollower(None, vcp)
    follower.bp = Raw(vcp, log)

    async def run():
        await vcp.on_blocks_committed()  # a pass is in flight when SIGTERM arrives
        await asyncio.sleep(0)
        await vcp.on_blocks_committed()  # and another wake-up is pending behind it
        started = time.monotonic()
        await follower.shutdown(deadline)
        return time.monotonic() - started

    return asyncio.run(run()), source, log


def test_a_stalled_source_cannot_hold_shutdown_past_the_bound():
    elapsed, source, log = stopping(stalled=True, deadline=0.2)
    assert log == ["raw commit"]
    assert elapsed < 1.0
    assert source.started == 2  # the pass already in flight, then exactly one final attempt


def test_a_responsive_source_gets_exactly_one_final_attempt():
    _, source, log = stopping(stalled=False, deadline=5)
    assert log == ["raw commit"]
    assert (source.started, source.applied) == (2, 1)  # the in-flight pass is cancelled; the final one applies


def test_the_bound_is_below_the_operator_stop_wait():
    assert follower_module.SHUTDOWN_ACCEPTANCE_SECONDS < 120

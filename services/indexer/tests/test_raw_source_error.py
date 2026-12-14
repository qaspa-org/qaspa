"""
Raw failover: a getBlocks error response (e.g. a replacement node that does not know the in-memory page lowHash,
which runs ahead of the durable cursor) is a source failure, not an idle poll. Before, the empty hash list was treated
as "nothing new", so the raw loop kept polling the unknown hash forever and never went back to the durable cursor.
A successful empty response is still an ordinary idle poll.
"""
import asyncio

import pytest

import BlocksProcessor as bp_module
from BlocksProcessor import BlocksProcessor
from SourceFollower import SOURCE_ERRORS

START, PAGE_END = "aa" * 32, "bb" * 32


def block(blue_work):
    return {"header": {"blueWork": blue_work, "daaScore": "1", "timestamp": "1"}, "transactions": []}


class Client:
    """Answers getBlocks with the queued responses, in order; the DAG info names no tip (never synced)."""

    def __init__(self, *responses):
        self.responses, self.low_hashes = list(responses), []

    async def request(self, command, params=None, timeout=60, complete=None):  # one source: nothing to fail over to
        if command == "getBlockDagInfoRequest":
            return {"getBlockDagInfoResponse": {"tipHashes": []}}
        assert command == "getBlocksRequest"
        self.low_hashes.append(params["lowHash"])
        return {"getBlocksResponse": self.responses.pop(0)}


async def drain(processor, count):
    out, it = [], processor.blockiter(START)
    try:
        while len(out) < count:
            out.append(await it.__anext__())
    finally:
        await it.aclose()
    return out


@pytest.fixture(autouse=True)
def no_sleep(monkeypatch):
    real_sleep = asyncio.sleep
    monkeypatch.setattr(bp_module.asyncio, "sleep", lambda _: real_sleep(0))


def test_error_response_raises_a_source_error_instead_of_idling():
    page = {"blockHashes": [START, PAGE_END], "blocks": [block("1"), block("2")]}
    unknown = {"error": {"message": f"Hash {PAGE_END} does not exist"}, "blockHashes": [], "blocks": []}
    client = Client(page, unknown)
    processor = BlocksProcessor(client)

    async def run():
        seen, it = [], processor.blockiter(START)
        with pytest.raises(SOURCE_ERRORS) as raised:
            async for item in it:
                seen.append(item)
        return seen, raised.value

    seen, error = asyncio.run(run())
    assert [h for h, _ in seen] == [START, PAGE_END]  # the page before the failure; no idle (None, None) event
    assert client.low_hashes == [START, PAGE_END]
    assert PAGE_END in str(error) and "does not exist" in str(error)


def test_successful_empty_response_is_still_an_idle_poll():
    client = Client({"blockHashes": [], "blocks": []}, {"blockHashes": [START], "blocks": [block("1")]})
    items = asyncio.run(drain(BlocksProcessor(client), 2))
    assert items[0] == (None, None)
    assert items[1][0] == START
    assert client.low_hashes == [START, START]


# A successful getBlocks response can serve a block without its body: the node reads every listed block with
# get_block_even_if_header_only (rpc/service/src/service.rs), which returns no transactions for a header-only status
# (consensus/src/consensus/mod.rs) and sets verboseData.isHeaderOnly. Before, such a block was yielded as a complete
# observation and low_hash moved past it, so its appearances were never fetched again.
MID, AFTER = "cc" * 32, "dd" * 32
COINBASE_TX = {"verboseData": {"transactionId": "01" * 32}}


def observed(blue_work, header_only=False):
    b = block(blue_work)
    b["verboseData"] = {"isHeaderOnly": header_only}
    b["transactions"] = [] if header_only else [COINBASE_TX]
    return b


def processor_with(client, stored=(), anchor=None):
    processor, gaps = BlocksProcessor(client), []
    processor._body_stored = lambda block_hash: block_hash in stored
    processor._partial_history_anchor = lambda block_hash: block_hash == anchor
    processor._report_raw_gap = gaps.append
    return processor, gaps


def test_header_only_block_stops_the_walk_until_its_body_is_served():
    gap_page = {"blockHashes": [START, MID, AFTER], "blocks": [observed("1"), observed("2", True), observed("3")]}
    full_page = {"blockHashes": [START, MID, AFTER], "blocks": [observed("1"), observed("2"), observed("3")]}
    client = Client(gap_page, gap_page, full_page)
    processor, gaps = processor_with(client)
    items = asyncio.run(drain(processor, 7))
    # START, then the gap: nothing at or after MID, an idle event that stores the prefix, the same lowHash again
    assert [h for h, _ in items] == [START, None, START, None, START, MID, AFTER]
    assert client.low_hashes == [START, START, START]
    assert gaps == [MID, MID]
    assert items[5][1]["transactions"] == [COINBASE_TX]  # MID is yielded only with its body


def test_empty_body_without_the_header_only_flag_is_not_a_full_observation():
    page = {"blockHashes": [START, MID], "blocks": [observed("1"), observed("2")]}
    page["blocks"][1]["transactions"] = []  # body store missing under a status that claims one: no coinbase
    processor, gaps = processor_with(Client(page))
    assert [h for h, _ in asyncio.run(drain(processor, 2))] == [START, None]
    assert gaps == [MID]


def test_partial_anchor_and_already_stored_bodies_do_not_stop_the_walk():
    page = {"blockHashes": [START, MID, AFTER], "blocks": [observed("1", True), observed("2", True), observed("3")]}
    processor, gaps = processor_with(Client(page), stored={MID}, anchor=START)
    items = asyncio.run(drain(processor, 2))
    assert [h for h, _ in items] == [START, AFTER]  # the anchor header is stored; MID's stored body is kept
    assert gaps == []


def test_header_only_start_of_a_genesis_history_is_a_gap():
    page = {"blockHashes": [START, MID], "blocks": [observed("1", True), observed("2")]}
    processor, gaps = processor_with(Client(page))  # START is not a partial-history anchor
    assert [h for h, _ in asyncio.run(drain(processor, 1))] == [None]
    assert gaps == [START]

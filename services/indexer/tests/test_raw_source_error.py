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

    async def request(self, command, params=None, timeout=60):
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

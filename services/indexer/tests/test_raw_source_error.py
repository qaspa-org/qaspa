"""
Raw failover: a getBlocks error response (e.g. a replacement node that does not know the in-memory page lowHash,
which runs ahead of the durable cursor) is a source failure, not an idle poll. Before, the empty hash list was treated
as "nothing new", so the raw loop kept polling the unknown hash forever and never went back to the durable cursor.
A successful empty response is still an ordinary idle poll.
"""
import asyncio

import pytest
from google.protobuf import json_format

import BlocksProcessor as bp_module
from BlocksProcessor import BlocksProcessor
from SourceFollower import SOURCE_ERRORS
from kaspad import messages_pb2
from kaspad.KaspadThread import _to_dict

START, PAGE_END = "aa" * 32, "bb" * 32


def block(blue_work):
    return {"header": {"blueWork": blue_work, "daaScore": "1", "timestamp": "1"}, "transactions": []}


def page(*pairs):
    """A getBlocks page as get_blocks_call builds it: one block per hash, in order, each naming its hash."""
    blocks = []
    for block_hash, b in pairs:
        blocks.append({**b, "verboseData": {**b.get("verboseData", {}), "hash": block_hash}})
    return {"blockHashes": [block_hash for block_hash, _ in pairs], "blocks": blocks}


def wire(response):
    """The response as the indexer's client reads it: through the protobuf message and KaspadThread._to_dict."""
    message = json_format.ParseDict({"getBlocksResponse": response}, messages_pb2.KaspadMessage())
    return _to_dict(message)["getBlocksResponse"]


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
    monkeypatch.setattr(BlocksProcessor, "_recorded_gap", staticmethod(lambda: None))  # no database here


def test_error_response_raises_a_source_error_instead_of_idling():
    first = page((START, block("1")), (PAGE_END, block("2")))
    unknown = {"error": {"message": f"Hash {PAGE_END} does not exist"}, "blockHashes": [], "blocks": []}
    client = Client(first, unknown)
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


def test_quiet_page_of_only_the_low_hash_is_an_idle_poll():
    """The node always prepends the requested low hash: with nothing new the page is that hash alone."""
    client = Client(page((START, block("1")), (PAGE_END, block("2"))), page((PAGE_END, block("2"))))
    items = asyncio.run(drain(BlocksProcessor(client), 3))
    assert items[2] == (None, None)
    assert [h for h, _ in items[:2]] == [START, PAGE_END]
    assert client.low_hashes == [START, PAGE_END]


def _wire_block(block_hash, blue_work):
    return {"header": {"blueWork": blue_work, "daaScore": "1", "timestamp": "1"},
            "verboseData": {"hash": block_hash, "isHeaderOnly": False},
            "transactions": [{"verboseData": {"transactionId": "01" * 32}}]}


MALFORMED = {
    # impossible from get_blocks_call: it always prepends the low hash; an empty success is not a healthy idle poll
    "empty": {},
    "low-hash-missing": {"blockHashes": [PAGE_END], "blocks": [_wire_block(PAGE_END, "2")]},
    "repeated-hash": {"blockHashes": [START, PAGE_END, PAGE_END],
                      "blocks": [_wire_block(START, "1"), _wire_block(PAGE_END, "2"), _wire_block(PAGE_END, "2")]},
    "fewer-bodies": {"blockHashes": [START, PAGE_END], "blocks": [_wire_block(START, "1")]},
    "more-bodies": {"blockHashes": [START], "blocks": [_wire_block(START, "1"), _wire_block(PAGE_END, "2")]},
    "swapped-bodies": {"blockHashes": [START, PAGE_END],
                       "blocks": [_wire_block(PAGE_END, "2"), _wire_block(START, "1")]},
    "body-without-hash": {"blockHashes": [START, PAGE_END],
                          "blocks": [_wire_block(START, "1"), {**_wire_block(PAGE_END, "2"), "verboseData": {}}]},
}


@pytest.mark.parametrize("name", MALFORMED)
def test_malformed_successful_page_is_a_source_error_and_stages_nothing(name):
    """
    Review P2: before, the reader trusted the hash list and indexed blocks[i]: an empty success was an idle poll, and a
    page without the low hash, with a repeated hash or with bodies that do not correspond to the hashes could skip a
    required observation or stage a body under the wrong hash. Such a page is now a source error before anything is
    yielded, so the follower fails over and resumes from the durable cursor.
    """
    client = Client(wire(MALFORMED[name]))
    processor = BlocksProcessor(client)

    async def run():
        seen, it = [], processor.blockiter(START)
        with pytest.raises(SOURCE_ERRORS, match="getBlocks"):
            async for item in it:
                seen.append(item)
        return seen

    assert asyncio.run(run()) == []  # nothing yielded: no block, no idle (None, None) event
    assert (processor.blocks_to_add, processor.tx_blocks_to_add, processor.txs) == ([], [], {})
    assert client.low_hashes == [START]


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
    gap_page = page((START, observed("1")), (MID, observed("2", True)), (AFTER, observed("3")))
    full_page = page((START, observed("1")), (MID, observed("2")), (AFTER, observed("3")))
    client = Client(gap_page, gap_page, full_page)
    processor, gaps = processor_with(client)
    items = asyncio.run(drain(processor, 7))
    # START, then the gap: nothing at or after MID, an idle event that stores the prefix, the same lowHash again
    assert [h for h, _ in items] == [START, None, START, None, START, MID, AFTER]
    assert client.low_hashes == [START, START, START]
    assert gaps == [MID, MID]
    assert items[5][1]["transactions"] == [COINBASE_TX]  # MID is yielded only with its body


def test_empty_body_without_the_header_only_flag_is_not_a_full_observation():
    served = page((START, observed("1")), (MID, observed("2")))
    served["blocks"][1]["transactions"] = []  # body store missing under a status that claims one: no coinbase
    processor, gaps = processor_with(Client(served))
    assert [h for h, _ in asyncio.run(drain(processor, 2))] == [START, None]
    assert gaps == [MID]


def test_partial_anchor_and_already_stored_bodies_do_not_stop_the_walk():
    served = page((START, observed("1", True)), (MID, observed("2", True)), (AFTER, observed("3")))
    processor, gaps = processor_with(Client(served), stored={MID}, anchor=START)
    items = asyncio.run(drain(processor, 2))
    assert [h for h, _ in items] == [START, AFTER]  # the anchor header is stored; MID's stored body is kept
    assert gaps == []


def test_header_only_start_of_a_genesis_history_is_a_gap():
    served = page((START, observed("1", True)), (MID, observed("2")))
    processor, gaps = processor_with(Client(served))  # START is not a partial-history anchor
    assert [h for h, _ in asyncio.run(drain(processor, 1))] == [None]
    assert gaps == [START]

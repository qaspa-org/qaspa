"""
Every gRPC channel the indexer opens to kaspad is closed (awaited), on a request and on a notify stream that a node
restart ends. Before, KaspadThread.__exit__ called grpc.aio Channel.close() without awaiting it ("coroutine
'Channel.close' was never awaited" on every reconnect) and a notify stream's channel was never closed.

Every verified operation reads its identity check and its data on one MessageStream, so from one peer. Before, each
request and each identity ping opened its own stream; a backend that answered streams A, B, A behind one address had
B's data accepted, because the pings around it came from A.
"""
import asyncio
import contextlib
import gc
import warnings
from unittest import mock

import grpc
import pytest

from kaspad import KaspadClient as client_module
from kaspad import messages_pb2_grpc
from kaspad.KaspadClient import KaspadClient
from kaspad.KaspadMultiClient import KaspadMultiClient, NoAvailableKaspadError
from kaspad.KaspadThread import KaspadCommunicationError, KaspadThread
from kaspad.messages_pb2 import KaspadMessage


class FakeKaspad(messages_pb2_grpc.RPCServicer):
    """Answers getInfoRequest; after notifyBlockAddedRequest keeps the stream open until the server stops."""

    async def MessageStream(self, request_iterator, context):
        async for req in request_iterator:
            resp = KaspadMessage()
            if req.WhichOneof("payload") == "getInfoRequest":
                resp.getInfoResponse.isSynced = True
                yield resp
            else:
                resp.notifyBlockAddedResponse.SetInParent()
                yield resp
                await asyncio.sleep(3600)


async def _with_node(body):
    server = grpc.aio.server()
    messages_pb2_grpc.add_RPCServicer_to_server(FakeKaspad(), server)
    port = server.add_insecure_port("127.0.0.1:0")
    await server.start()
    try:
        return await body(server, KaspadClient("127.0.0.1", str(port)))
    finally:
        await server.stop(0)


def _run_counting_closes(body):
    closes = []
    real_close = getattr(KaspadThread, "close", None)  # absent before the fix: then nothing counts a close

    async def spy(self):
        await real_close(self)
        closes.append(self)

    with warnings.catch_warnings(record=True) as caught, mock.patch.object(KaspadThread, "close", spy, create=True):
        warnings.simplefilter("always")
        asyncio.run(_with_node(body))
        gc.collect()
    leaked = [str(w.message) for w in caught if "never awaited" in str(w.message)]
    return closes, leaked


def test_request_closes_its_channel():
    async def body(server, client):
        for _ in range(3):
            assert (await client.request("getInfoRequest"))["getInfoResponse"]["isSynced"] is True

    closes, leaked = _run_counting_closes(body)
    assert leaked == []
    assert len(closes) == 3


def test_notify_stream_ended_by_a_node_stop_closes_its_channel():
    async def body(server, client):
        got = []

        async def on_message(m):
            got.append(m)

        stream = asyncio.create_task(client.notify("notifyBlockAddedRequest", None, on_message))
        while not got:
            await asyncio.sleep(0.01)
        await server.stop(0)  # the node stops: the stream ends with an RPC error
        with pytest.raises(KaspadCommunicationError):
            await asyncio.wait_for(stream, 10)

    closes, leaked = _run_counting_closes(body)
    assert leaked == []
    assert len(closes) == 1


# ---- one verified operation per stream, against a real grpc.aio server whose peer identity is chosen per stream ----

GENESIS, ANCHOR = "00" * 32, "aa" * 32
IDENTITY = ("kaspa-devnet", ANCHOR, 50)
DATA = "getBlocksRequest"
PEERS = {  # A is the verified node; B answers at the same address on another chain
    "A": dict(network="kaspa-devnet", pruning="a1" * 32, tip="ae" * 32, daa=100, genesis_parents=False),
    "B": dict(network="kaspa-mainnet", pruning="b1" * 32, tip="be" * 32, daa=900, genesis_parents=True),
}


class Abort(Exception):
    pass


class AlternatingKaspad(messages_pb2_grpc.RPCServicer):
    """
    Every MessageStream is served by one peer, as kaspad's Connection serves its incoming stream; which peer serves
    the next stream is taken from `peers` (then A), like a balancer in front of two nodes. Logs (stream, peer,
    command) for every request and aborts a stream with UNAVAILABLE when (stream, command) is in `abort`.
    """

    def __init__(self):
        self.peers, self.abort, self.log, self.streams, self.open = [], set(), [], 0, 0

    async def MessageStream(self, request_iterator, context):
        n, self.streams, self.open = self.streams, self.streams + 1, self.open + 1
        peer = self.peers.pop(0) if self.peers else "A"
        try:
            async for req in request_iterator:
                command = req.WhichOneof("payload")
                self.log.append((n, peer, command))
                if (n, command) in self.abort:
                    await context.abort(grpc.StatusCode.UNAVAILABLE, "peer went away")
                yield self.answer(peer, n, command, req)
        finally:
            self.open -= 1

    @staticmethod
    def answer(peer, n, command, req):
        p, resp = PEERS[peer], KaspadMessage()
        if command == "getInfoRequest":
            r = resp.getInfoResponse
            r.p2pId, r.isSynced, r.isUtxoIndexed = peer, True, True
        elif command == "getBlockDagInfoRequest":
            r = resp.getBlockDagInfoResponse
            r.networkName, r.pruningPointHash, r.virtualDaaScore = p["network"], p["pruning"], p["daa"] + 1
            r.tipHashes.append(p["tip"])
        elif command == "getBlockRequest":
            h, r = req.getBlockRequest.hash, resp.getBlockResponse
            known = {GENESIS, ANCHOR, p["pruning"], p["tip"]} if peer == "A" else {GENESIS, p["pruning"], p["tip"]}
            if h not in known:
                r.error.message = "block not found"
            else:
                r.block.verboseData.hash = h
                if h != GENESIS or p["genesis_parents"]:
                    r.block.header.parents.add().parentHashes.append("ff" * 32)
                r.block.header.daaScore = p["daa"] if h == p["tip"] else 0
                r.block.header.blueWork = "ff"
        elif command == DATA:
            resp.getBlocksResponse.blockHashes.append(f"{peer}@{n}")  # whose data, read on which stream
        elif command == "getBlockViewTagsRequest":
            r = resp.getBlockViewTagsResponse
            r.blockHash, r.daaScore = req.getBlockViewTagsRequest.hash, p["daa"]
            o = r.stealthOutputs.add()
            o.transactionId, o.outputIndex, o.viewTag, o.amount = f"{peer}@{n}", 1, 0xA7, 12_345_678_901
            o.ephemeralPubkey, o.destinationPubkey, o.isCoinbase = "02" + "11" * 32, "03" + "22" * 32, False
        else:
            raise AssertionError(command)
        return resp


def _run_verified(body, identity=IDENTITY):
    """
    body(server, fake, client) on a KaspadMultiClient verified against peer A. Returns (result, fake) and checks the
    close accounting: every channel opened was closed and awaited, one per stream, and no stream is left open.
    """
    closes = []
    real_close = KaspadThread.close

    async def spy(self):
        await real_close(self)
        closes.append(self)

    async def run():
        fake = AlternatingKaspad()
        server = grpc.aio.server()
        messages_pb2_grpc.add_RPCServicer_to_server(fake, server)
        port = server.add_insecure_port("127.0.0.1:0")
        await server.start()
        try:
            client = KaspadMultiClient([f"127.0.0.1:{port}"])
            client.identity, client.expected_genesis = (lambda: identity), GENESIS
            await client.initialize_all()
            assert (client.status, client.kaspads[0].session) == ("", "A")
            try:
                result = await body(fake, client)
            except Exception as exc:  # noqa: BLE001 - returned to the test, after the accounting below
                result = exc
            for _ in range(200):  # the server side of a cancelled stream finishes asynchronously
                if not fake.open:
                    break
                await asyncio.sleep(0.01)
            return result, fake
        finally:
            await server.stop(0)

    with warnings.catch_warnings(record=True) as caught, mock.patch.object(KaspadThread, "close", spy):
        warnings.simplefilter("always")
        result, fake = asyncio.run(run())
        gc.collect()
    assert [str(w.message) for w in caught if "never awaited" in str(w.message)] == []
    assert fake.open == 0, "a stream was left open"
    assert len(closes) == fake.streams, (len(closes), fake.streams)  # one channel per stream, each closed
    return result, fake


def _served_by(fake, peer):
    return [command for _, p, command in fake.log if p == peer]


def _streams_with(fake, command):
    return {n for n, _, c in fake.log if c == command}


def test_a_data_response_of_another_peer_is_never_accepted():
    """
    Regression (A, B, A behind one address): the data stream was served by B, the identity pings around it by A, and
    B's data was returned. Now the data is read only on a stream whose own peer was checked first: B's stream is
    refused, the endpoint is reverified, and the answer is A's, from the stream A was checked on.
    """
    async def body(fake, client):
        fake.peers = ["B"]  # the next stream (the data operation) goes to B, every later one to A
        return await client.request(DATA, {})

    result, fake = _run_verified(body)
    assert not isinstance(result, Exception), result
    peer, stream = result["getBlocksResponse"]["blockHashes"][0].split("@")
    assert peer == "A"
    assert [c for n, _, c in fake.log if n == int(stream)] == ["getInfoRequest", "getBlockDagInfoRequest", DATA]


def test_a_wrong_peer_is_rejected_before_any_data_is_read_and_the_operation_fails_closed():
    """
    Streams alternate B, A, B, A, ... after A was verified: every operation stream reaches B and every
    reclassification A. B's stream is refused at its first answer; no data request is ever sent to B, and after the
    bounded attempts the request fails closed instead of returning anything of B's.
    """
    async def body(fake, client):
        fake.peers = ["B", "A"] * 10
        return await client.request(DATA, {})

    result, fake = _run_verified(body)
    assert isinstance(result, NoAvailableKaspadError), result
    assert set(_served_by(fake, "B")) == {"getInfoRequest"}
    assert _streams_with(fake, DATA) == set()


def test_a_disconnect_mid_operation_retries_the_whole_operation_on_one_new_stream():
    """
    The verified stream is aborted when the data request arrives; the next operation stream reaches B. Nothing of the
    aborted stream or of B is used: the operation starts again and its identity check and data come from one stream.
    """
    async def body(fake, client):
        first = fake.streams
        fake.abort, fake.peers = {(first, DATA)}, ["A", "A", "B"]  # op (aborted), reclassify, op (B), then A
        return await client.request(DATA, {})

    result, fake = _run_verified(body)
    assert not isinstance(result, Exception), result
    peer, stream = result["getBlocksResponse"]["blockHashes"][0].split("@")
    assert peer == "A" and len(_streams_with(fake, DATA)) == 2  # the aborted attempt and the answering one
    assert [c for n, _, c in fake.log if n == int(stream)] == ["getInfoRequest", "getBlockDagInfoRequest", DATA]
    assert DATA not in _served_by(fake, "B")


def test_the_bootstrap_read_is_bound_to_one_verified_stream():
    """
    Genesis proof, pruning anchor and sink target are read on one stream of the verified peer: a B stream is refused
    before it is read, an aborted A stream is discarded, and the metadata is A's alone, all from one stream.
    """
    async def body(fake, client):
        first = fake.streams
        # bootstrap (B), reclassify, bootstrap (A, aborted at its first block read), reclassify, bootstrap (A)
        fake.peers, fake.abort = ["B", "A", "A", "A", "A"], {(first + 2, "getBlockRequest")}
        result = await client.bootstrap_identity(GENESIS)
        return result, first + 4

    (result, stream), fake = _run_verified(body, identity=None)
    a = PEERS["A"]
    assert result == ("kaspa-devnet", a["pruning"], False, a["daa"])
    assert set(_served_by(fake, "B")) == {"getInfoRequest"}
    assert [c for n, _, c in fake.log if n == stream] == [
        "getInfoRequest", "getBlockRequest", "getBlockDagInfoRequest", "getBlockRequest", "getBlockRequest"]


def test_the_mocked_connection_trace_a_b_a_is_rejected():
    """
    The reviewer's harness: a mocked KaspadThread whose successive connections are A, B, A, B, ... with A verified.
    The old client returned B's getBlockDagInfo answer ('other-chain') because its getInfo bookends came from A.
    """
    trace, peers = [], iter(["A"] + ["B", "A"] * 10)

    class Thread:
        def __init__(self, *args, **kwargs):
            self.peer = next(peers)

        async def __aenter__(self):
            return self

        async def __aexit__(self, *args):
            pass

        @contextlib.asynccontextmanager
        async def stream(self, timeout=60):
            yield self

        async def request(self, command, params=None, *args, **kwargs):
            trace.append((self.peer, command))
            if command == "getInfoRequest":
                return {"getInfoResponse": {"p2pId": self.peer, "isSynced": True, "isUtxoIndexed": True}}
            return {"getBlockDagInfoResponse": {"networkName": "kaspa-devnet" if self.peer == "A" else "other-chain"}}

    async def run():
        client = KaspadMultiClient(["node:1"])
        await client.initialize_all()  # unbound: A is verified by its P2P id
        assert client.kaspads[0].session == "A"
        return await client.request("getBlockDagInfoRequest", {})

    with mock.patch.object(client_module, "KaspadThread", Thread):
        with pytest.raises(NoAvailableKaspadError):
            asyncio.run(run())
    assert ("B", "getBlockDagInfoRequest") not in trace
    assert {command for peer, command in trace if peer == "B"} == {"getInfoRequest"}


def test_the_stealth_enricher_reads_view_tags_on_a_verified_stream():
    """
    Regression: getBlockViewTagsRequest was not in the indexer's copy of messages.proto, so building the request
    raised, the enricher swallowed it and always returned no stealth outputs. Now the request is well formed, goes
    through the verified request() path (identity check and data on one stream) and the node's
    GetBlockViewTagsResponseMessage is parsed into stealth_outputs.
    """
    from stealth_enricher import StealthEnricher

    block = "cd" * 32

    async def body(fake, client):
        return await StealthEnricher(client).get_block_view_tags(block)

    result, fake = _run_verified(body)
    assert not isinstance(result, Exception), result
    stream = _streams_with(fake, "getBlockViewTagsRequest")
    assert len(stream) == 1
    assert [c for n, _, c in fake.log if n in stream] == [
        "getInfoRequest", "getBlockDagInfoRequest", "getBlockViewTagsRequest"]
    assert result == {
        "block_hash": block,
        "daa_score": PEERS["A"]["daa"],
        "stealth_outputs": [{
            "transaction_id": f"A@{stream.pop()}",
            "output_index": 1,
            "view_tag": 0xA7,
            "ephemeral_pubkey": "02" + "11" * 32,
            "destination_pubkey": "03" + "22" * 32,
            "amount": 12_345_678_901,
            "is_coinbase": False,
            "anchor_hint": None,
        }],
    }

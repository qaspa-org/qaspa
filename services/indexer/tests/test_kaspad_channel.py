"""
Every gRPC channel the probes' KaspadClient (tests.live_check, release-bundle preflight) opens to kaspad is closed
(awaited), on a request and on a notify stream that a node restart ends. Before, KaspadThread.__exit__ called grpc.aio
Channel.close() without awaiting it ("coroutine 'Channel.close' was never awaited" on every reconnect) and a notify
stream's channel was never closed. (The verified multi-endpoint client of the retired Python writer and its tests are
gone; the Rust writer's own tests cover endpoint verification.)
"""
import asyncio
import gc
import warnings
from unittest import mock

import grpc
import pytest

from kaspad import messages_pb2_grpc
from kaspad.KaspadClient import KaspadClient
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

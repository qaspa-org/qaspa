# encoding: utf-8
"""
A block stream whose connection stays open but carries nothing any more (the node host or the path to it stalls
without closing TCP) is detected by gRPC keepalive: the stream ends, /ready returns 503 and the follower subscribes
again. A quiet chain (no blocks, healthy connection) keeps its subscription.
Run from services/socket: python -m unittest discover -s tests -t .
"""
import asyncio
import unittest
from unittest import mock

from tests.test_reconnect import _until  # first: sets KASPAD_HOST_1, which server.py reads at import

import main  # noqa: E402
from server import sio  # noqa: E402
from sockets import blocks  # noqa: E402
from kaspad import KaspadThread as thread_module  # noqa: E402
from kaspad.KaspadMultiClient import KaspadMultiClient  # noqa: E402
from tests.fake_kaspad import FakeKaspad  # noqa: E402

# test-scale keepalive; FakeKaspad is a gRPC-core server, so it is told to accept pings this frequent
KEEPALIVE = {"KEEPALIVE_TIME_MS": 300, "KEEPALIVE_TIMEOUT_MS": 300}
PERMISSIVE_SERVER = [("grpc.http2.min_ping_interval_without_data_ms", 50), ("grpc.http2.max_ping_strikes", 0)]


class StallingProxy:
    """TCP forwarder; stall() stops forwarding on the open connections without closing them (a black hole)."""

    def __init__(self, target_port):
        self.target_port = target_port
        self.stalled = []

    async def start(self):
        self.server = await asyncio.start_server(self._accept, "127.0.0.1", 0)
        self.port = self.server.sockets[0].getsockname()[1]
        self.tasks, self.writers, self.flags = set(), [], []
        return self.port

    async def _accept(self, client_r, client_w):
        node_r, node_w = await asyncio.open_connection("127.0.0.1", self.target_port)
        flag = {"stalled": False}
        self.flags.append(flag)
        self.writers += [client_w, node_w]

        async def pipe(reader, writer):
            while data := await reader.read(65536):
                if not flag["stalled"]:
                    writer.write(data)
                    await writer.drain()

        for r, w in ((client_r, node_w), (node_r, client_w)):
            task = asyncio.create_task(pipe(r, w))
            self.tasks.add(task)
            task.add_done_callback(self.tasks.discard)

    def stall(self):
        for flag in self.flags:
            flag["stalled"] = True

    async def stop(self):
        self.server.close()
        for task in list(self.tasks):
            task.cancel()
        for w in self.writers:
            w.close()


class PermissiveFakeKaspad(FakeKaspad):
    async def start(self, port=0):
        import grpc
        from kaspad import messages_pb2_grpc
        self.server = grpc.aio.server(options=PERMISSIVE_SERVER)
        messages_pb2_grpc.add_RPCServicer_to_server(self, self.server)
        self.port = self.server.add_insecure_port(f"127.0.0.1:{port}")
        await self.server.start()
        return self.port


class StalledStreamTest(unittest.IsolatedAsyncioTestCase):
    async def asyncSetUp(self):
        blocks.STATE.update(subscribed=False, subscriptions=0, last_error=None, last_block_at=None)
        self.events = []

        async def emit(event, data=None, room=None, **_):
            if event == "new-block":
                self.events.append(data)

        self.node = PermissiveFakeKaspad()
        self.proxy = StallingProxy(await self.node.start())
        port = await self.proxy.start()
        self.patches = [mock.patch.object(sio, "emit", emit), mock.patch.object(blocks, "_log", lambda _: None),
                        mock.patch.object(blocks, "RECONNECT_MIN_SECONDS", 0.05),
                        mock.patch.object(blocks, "kaspad_client", KaspadMultiClient([f"127.0.0.1:{port}"]))]
        self.patches += [mock.patch.object(thread_module, k, v, create=True) for k, v in KEEPALIVE.items()]
        for p in self.patches:
            p.start()
        self.follower = asyncio.create_task(blocks.follow())

    async def asyncTearDown(self):
        self.follower.cancel()
        await asyncio.gather(self.follower, return_exceptions=True)
        for p in self.patches:
            p.stop()
        await self.proxy.stop()
        await self.node.stop()

    async def test_stalled_connection_ends_the_stream_and_resubscribes(self):
        await _until(lambda: len(self.events) >= 3)
        await asyncio.sleep(1.5)  # several keepalive periods in which the client itself sends nothing on the stream
        self.assertEqual((await main.ready()).status_code, 200)
        self.proxy.stall()  # the connection stays open but nothing arrives any more
        await _until(lambda: not blocks.STATE["subscribed"], timeout=5)
        self.assertEqual((await main.ready()).status_code, 503)
        seen = len(self.events)
        await _until(lambda: blocks.STATE["subscriptions"] == 2 and len(self.events) >= seen + 3, timeout=5)
        self.assertEqual((await main.ready()).status_code, 200)

    async def test_quiet_chain_keeps_its_subscription(self):
        self.node.block_interval = 3600  # one block, then a healthy but silent stream
        await _until(lambda: blocks.STATE["subscribed"] and self.events)
        await asyncio.sleep(2)  # several keepalive periods
        self.assertTrue(blocks.STATE["subscribed"])
        self.assertEqual(blocks.STATE["subscriptions"], 1)
        self.assertEqual((await main.ready()).status_code, 200)
        self.proxy.stall()  # nothing has crossed the stream in either direction for a while: still detected
        await _until(lambda: not blocks.STATE["subscribed"], timeout=5)
        self.assertEqual((await main.ready()).status_code, 503)


if __name__ == "__main__":
    unittest.main()

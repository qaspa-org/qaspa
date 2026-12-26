# encoding: utf-8
"""
The block subscription behind the "blocks" room survives a node restart: the node stops (every stream ends), the
server says not_ready, the node returns on the same address and subscribed clients get new-block events again from
the same process, with bounded backoff and without leaking gRPC channels.
Run from services/socket: python -m unittest discover -s tests -t .
"""
import asyncio
import gc
import os
import socket
import unittest
import warnings
from unittest import mock


def _free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


PORT = _free_port()
os.environ["KASPAD_HOST_1"] = f"127.0.0.1:{PORT}"

import main  # noqa: E402  (server.py reads KASPAD_HOST_1 at import)
from server import sio  # noqa: E402
from sockets import blocks  # noqa: E402
from tests.fake_kaspad import FakeKaspad  # noqa: E402


async def _until(predicate, timeout=10.0):
    deadline = asyncio.get_running_loop().time() + timeout
    while not predicate():
        if asyncio.get_running_loop().time() > deadline:
            raise AssertionError("condition not reached in time")
        await asyncio.sleep(0.02)


class NodeRestartTest(unittest.IsolatedAsyncioTestCase):
    async def asyncSetUp(self):
        blocks.STATE.update(subscribed=False, subscriptions=0, last_error=None, last_block_at=None)
        self.events, self.lines = [], []

        async def emit(event, data=None, room=None, **_):
            if event == "new-block":
                self.events.append(data)

        self.patches = [mock.patch.object(sio, "emit", emit),
                        mock.patch.object(blocks, "_log", self.lines.append),
                        mock.patch.object(blocks, "RECONNECT_MIN_SECONDS", 0.05),
                        mock.patch.object(blocks, "RECONNECT_MAX_SECONDS", 0.4)]
        for p in self.patches:
            p.start()
        self.node = FakeKaspad()

    async def asyncTearDown(self):
        for p in self.patches:
            p.stop()

    async def ready(self):
        r = await main.ready()
        return r.status_code

    async def test_node_restart_resubscribes_and_reports_real_state(self):
        with warnings.catch_warnings(record=True) as caught:
            warnings.simplefilter("always")
            await self.node.start(PORT)
            follower = asyncio.create_task(blocks.follow())
            try:
                await _until(lambda: len(self.events) >= 5)
                self.assertEqual(await self.ready(), 200)

                await self.node.stop()  # node stops: its block stream ends
                await _until(lambda: not blocks.STATE["subscribed"])
                self.assertEqual(await self.ready(), 503)
                # stays down for several (bounded) attempts
                await asyncio.sleep(1.5)
                self.assertEqual(await self.ready(), 503)
                delays = [float(x.rsplit(" ", 1)[1].rstrip("s")) for x in self.lines if "next attempt in" in x]
                self.assertGreaterEqual(len(delays), 3, self.lines)
                self.assertLessEqual(max(delays), blocks.RECONNECT_MAX_SECONDS, delays)
                seen = len(self.events)

                self.node = FakeKaspad()
                await self.node.start(PORT)  # same address, as the restarted node
                await _until(lambda: len(self.events) >= seen + 5)
                self.assertEqual(await self.ready(), 200)
                self.assertEqual(blocks.STATE["subscriptions"], 2)
                self.assertFalse(follower.done(), "the follower must keep running, not end with the stream")
            finally:
                follower.cancel()
                await asyncio.gather(follower, return_exceptions=True)
                await self.node.stop()
            gc.collect()
        leaked = [str(w.message) for w in caught if "never awaited" in str(w.message)]
        self.assertEqual(leaked, [], "gRPC channels must be closed (awaited) on every request and resubscription")

    @mock.patch.dict(os.environ, {"ADDRESS_PROFILE": "pq-testnet-3", "EXPECTED_NETWORK_NAME": "kaspa-testnet-3",
                                  "EXPECTED_GENESIS_HASH": "af0a478802aa948613d3037749d34f143d0304bd5143fac4be950469de1007c5"})
    async def test_replaced_node_with_same_genesis_wrong_chain_never_subscribes(self):
        await self.node.start(PORT)
        follower = asyncio.create_task(blocks.follow())
        try:
            await _until(lambda: len(self.events) >= 2)
            await self.node.stop()
            await _until(lambda: not blocks.STATE["subscribed"])
            seen = len(self.events)
            self.node = FakeKaspad()
            self.node.chain_id = "3962d65b2902aa871b0bafee60a579b2e9bc1b2c1736d93ecb46fd72cf494f9d"
            await self.node.start(PORT)
            await _until(lambda: self.node.identity_checks >= 2)
            self.assertEqual((await self.ready(), self.node.blocks_sent, len(self.events)), (503, 0, seen))
            await self.node.stop()
            self.node = FakeKaspad()
            await self.node.start(PORT)
            await _until(lambda: len(self.events) > seen)
            self.assertEqual(await self.ready(), 200)
        finally:
            follower.cancel()
            await asyncio.gather(follower, return_exceptions=True)
            await self.node.stop()

    async def test_not_ready_before_the_node_is_reachable(self):
        follower = asyncio.create_task(blocks.follow())
        try:
            await asyncio.sleep(0.3)
            self.assertEqual(await self.ready(), 503)
            await self.node.start(PORT)
            await _until(lambda: blocks.STATE["subscribed"] and self.events)
            self.assertEqual(await self.ready(), 200)
        finally:
            follower.cancel()
            await asyncio.gather(follower, return_exceptions=True)
            await self.node.stop()


if __name__ == "__main__":
    unittest.main()

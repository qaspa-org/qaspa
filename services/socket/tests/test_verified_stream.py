import unittest
import grpc
from kaspad import messages_pb2_grpc
from kaspad.messages_pb2 import KaspadMessage
from kaspad.KaspadThread import KaspadThread, KaspadCommunicationError
from kaspad.dag_observation import dag_observation
from kaspad.profiles import PROFILES

GENESIS = "1975a83480fb493e8dc0af0a3aea4d9855e59c3269910c9faef6db1d08986cf8"
BLOCK = "b"*64
CHAIN = "3962d65b2902aa871b0bafee60a579b2e9bc1b2c1736d93ecb46fd72cf494f9d"

class FakeNode(messages_pb2_grpc.RPCServicer):
    """A node past its pruning depth: getBlock for Genesis fails, getServerInfo reports the configured identity."""
    def __init__(self, genesis=GENESIS, network="kaspa-devnet", notification_first=False, identity=True, contract=2, chain=CHAIN):
        self.chain = chain
        self.genesis, self.network = genesis, network
        self.identity, self.contract = identity, contract
        self.notification_first = notification_first
        self.streams = []

    async def MessageStream(self, requests, context):
        received = []
        self.streams.append(received)
        async for req in requests:
            kind = req.WhichOneof("payload")
            received.append(kind)
            response = KaspadMessage()
            if kind == "getBlockRequest":
                response.getBlockResponse.error.message = "some data is missing for block"
            elif kind == "getServerInfoRequest":
                info = response.getServerInfoResponse
                info.networkId = self.network.removeprefix("kaspa-")
                if self.identity:
                    info.pqChainId, info.genesisHash, info.pqPaymentVersion = self.chain, self.genesis, self.contract
            elif kind == "getBlockDagInfoRequest":
                response.getBlockDagInfoResponse.networkName = self.network
            elif kind == "notifyBlockAddedRequest":
                response.notifyBlockAddedResponse.SetInParent()
                if not self.notification_first:
                    yield response
                event = KaspadMessage()
                block = event.blockAddedNotification.block
                block.verboseData.hash = BLOCK
                block.header.daaScore = 9007199254740993
                block.header.timestamp = 123
                block.header.parents.add().parentHashes.append(GENESIS)
                yield event
                if self.notification_first:
                    yield response
                return
            yield response

class VerifiedStreamTest(unittest.IsolatedAsyncioTestCase):
    async def run_node(self, node, network="kaspa-devnet", genesis=GENESIS):
        server = grpc.aio.server()
        messages_pb2_grpc.add_RPCServicer_to_server(node, server)
        port = server.add_insecure_port("127.0.0.1:0")
        await server.start()
        thread = KaspadThread("127.0.0.1", port)
        events = []
        async def collect(event):
            events.append(event)
        try:
            await thread.notify_verified_devnet(genesis, collect, network=network)
        finally:
            await thread.channel.close()
            await server.stop(0)
        return events

    async def test_same_stream_verified_before_exact_header(self):
        node = FakeNode()
        events = await self.run_node(node)
        self.assertEqual(node.streams, [["getServerInfoRequest", "getBlockDagInfoRequest", "notifyBlockAddedRequest"]])
        observed = dag_observation(events[1]["blockAddedNotification"]["block"], GENESIS, "f"*32)
        self.assertEqual(observed["hash"], BLOCK)
        self.assertEqual(observed["daaScore"], "9007199254740993")
        self.assertEqual(observed["parents"], [GENESIS])
        self.assertEqual(observed["timestampMs"], "123")

    async def test_wrong_genesis_and_wrong_network_never_subscribe(self):
        """Another Genesis, another network, another payment contract or no PQ identity at all is refused before the
        subscription; the pruned Genesis block is never asked for (#131)."""
        for node in (FakeNode(genesis="c"*64), FakeNode(network="kaspa-mainnet"), FakeNode(contract=1), FakeNode(contract=3),
                     FakeNode(chain="d"*64), FakeNode(identity=False)):
            with self.assertRaises(KaspadCommunicationError):
                await self.run_node(node)
            self.assertNotIn("notifyBlockAddedRequest", node.streams[0])

    async def test_the_configured_network_is_required(self):
        """Another profile's node (pq-testnet-2 reports kaspa-testnet-2) streams only when that network is expected;
        the pilot default still refuses it."""
        for profile in ("pq-testnet-2", "pq-testnet-3"):
            p = PROFILES[profile]
            events = await self.run_node(FakeNode(p.genesis, p.network, contract=p.admission, chain=p.chain), p.network, p.genesis)
            self.assertIn("notifyBlockAddedResponse", events[0])
            for node in (FakeNode(p.genesis, p.network, contract=p.admission),
                         FakeNode(p.genesis, p.network, contract=1, chain=p.chain)):
                with self.assertRaises(KaspadCommunicationError):
                    await self.run_node(node, p.network, p.genesis)
                self.assertNotIn("notifyBlockAddedRequest", node.streams[0])
        node = FakeNode(network="kaspa-testnet-2")
        with self.assertRaises(KaspadCommunicationError):
            await self.run_node(node)
        self.assertNotIn("notifyBlockAddedRequest", node.streams[0])

    def test_invalid_parent_rejected(self):
        block={"header":{"daaScore":"1","timestamp":"1","parents":[{"parentHashes":[BLOCK]}]},"verboseData":{"hash":BLOCK}}
        self.assertIsNone(dag_observation(block,GENESIS,"f"*32))

    async def test_notification_before_acknowledgement(self):
        events = await self.run_node(FakeNode(notification_first=True))
        self.assertIn("notifyBlockAddedResponse", events[0])
        self.assertEqual(events[1]["blockAddedNotification"]["block"]["verboseData"]["hash"], BLOCK)

    async def test_failover_past_unverified_endpoint(self):
        from kaspad.KaspadMultiClient import KaspadMultiClient
        from types import SimpleNamespace
        from unittest.mock import AsyncMock
        client = KaspadMultiClient([])
        async def correct(genesis, callback, network):
            await callback({"notifyBlockAddedResponse": {}})
        bad = SimpleNamespace(is_utxo_indexed=True, is_synced=True,
                              notify_verified_devnet=AsyncMock(side_effect=KaspadCommunicationError("wrong chain")))
        good = SimpleNamespace(is_utxo_indexed=True, is_synced=True, notify_verified_devnet=AsyncMock(side_effect=correct))
        client.kaspads = [bad, good]
        callback = AsyncMock()
        await client.notify_verified_devnet(GENESIS, callback, network="kaspa-testnet-2")
        bad.notify_verified_devnet.assert_awaited_once()
        good.notify_verified_devnet.assert_awaited_once()
        self.assertEqual(good.notify_verified_devnet.await_args.kwargs, {"network": "kaspa-testnet-2"})
        callback.assert_awaited_once_with({"notifyBlockAddedResponse": {}})

    async def test_next_attempt_starts_after_an_endpoint_whose_established_stream_ended(self):
        from kaspad.KaspadMultiClient import KaspadMultiClient
        from types import SimpleNamespace
        from unittest.mock import AsyncMock
        async def ack_then_close(genesis, callback, network):
            await callback({"notifyBlockAddedResponse": {}})
        async def ack_then_fail(genesis, callback, network):
            await callback({"notifyBlockAddedResponse": {}})
            raise KaspadCommunicationError("stream lost")
        a, b = (SimpleNamespace(is_utxo_indexed=True, is_synced=True, notify_verified_devnet=AsyncMock(side_effect=f))
                for f in (ack_then_close, ack_then_fail))
        client = KaspadMultiClient([])
        client.kaspads = [a, b]
        await client.notify_verified_devnet(GENESIS, AsyncMock())  # A acknowledges, then closes normally
        with self.assertRaises(KaspadCommunicationError):  # the next attempt starts at B, which fails after its ack
            await client.notify_verified_devnet(GENESIS, AsyncMock())
        await client.notify_verified_devnet(GENESIS, AsyncMock())  # and the one after that at A again
        self.assertEqual((a.notify_verified_devnet.await_count, b.notify_verified_devnet.await_count), (2, 1))

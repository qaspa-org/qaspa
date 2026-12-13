import unittest
import grpc
from kaspad import messages_pb2_grpc
from kaspad.messages_pb2 import KaspadMessage
from kaspad.KaspadThread import KaspadThread, KaspadCommunicationError
from kaspad.dag_observation import dag_observation

GENESIS = "a"*64
BLOCK = "b"*64

class FakeNode(messages_pb2_grpc.RPCServicer):
    def __init__(self, genesis=GENESIS, network="kaspa-devnet"):
        self.genesis, self.network = genesis, network
        self.streams = []

    async def MessageStream(self, requests, context):
        received = []
        self.streams.append(received)
        async for req in requests:
            kind = req.WhichOneof("payload")
            received.append(kind)
            response = KaspadMessage()
            if kind == "getBlockRequest":
                block = response.getBlockResponse.block
                block.header.SetInParent()
                block.verboseData.hash = self.genesis
            elif kind == "getBlockDagInfoRequest":
                response.getBlockDagInfoResponse.networkName = self.network
            elif kind == "notifyBlockAddedRequest":
                response.notifyBlockAddedResponse.SetInParent()
                yield response
                event = KaspadMessage()
                block = event.blockAddedNotification.block
                block.verboseData.hash = BLOCK
                block.header.daaScore = 9007199254740993
                block.header.timestamp = 123
                block.header.parents.add().parentHashes.append(GENESIS)
                yield event
                return
            yield response

class VerifiedStreamTest(unittest.IsolatedAsyncioTestCase):
    async def run_node(self, node):
        server = grpc.aio.server()
        messages_pb2_grpc.add_RPCServicer_to_server(node, server)
        port = server.add_insecure_port("127.0.0.1:0")
        await server.start()
        thread = KaspadThread("127.0.0.1", port)
        events = []
        async def collect(event):
            events.append(event)
        try:
            await thread.notify_verified_devnet(GENESIS, collect)
        finally:
            await thread.channel.close()
            await server.stop(0)
        return events

    async def test_same_stream_verified_before_exact_header(self):
        node = FakeNode()
        events = await self.run_node(node)
        self.assertEqual(node.streams, [["getBlockRequest", "getBlockDagInfoRequest", "notifyBlockAddedRequest"]])
        observed = dag_observation(events[1]["blockAddedNotification"]["block"], GENESIS, "f"*32)
        self.assertEqual(observed["hash"], BLOCK)
        self.assertEqual(observed["daaScore"], "9007199254740993")
        self.assertEqual(observed["parents"], [GENESIS])
        self.assertEqual(observed["timestampMs"], "123")

    async def test_wrong_genesis_and_wrong_network_never_subscribe(self):
        for node in (FakeNode(genesis="c"*64), FakeNode(network="kaspa-mainnet")):
            with self.assertRaises(KaspadCommunicationError):
                await self.run_node(node)
            self.assertNotIn("notifyBlockAddedRequest", node.streams[0])

    def test_invalid_parent_rejected(self):
        block={"header":{"daaScore":"1","timestamp":"1","parents":[{"parentHashes":[BLOCK]}]},"verboseData":{"hash":BLOCK}}
        self.assertIsNone(dag_observation(block,GENESIS,"f"*32))

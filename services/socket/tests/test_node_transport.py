"""Exercise both channel types against real gRPC TLS handshakes."""
import asyncio
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import grpc

from kaspad import messages_pb2_grpc
from kaspad.KaspadThread import KaspadThread
from kaspad.messages_pb2 import KaspadMessage
from tests.test_verified_stream import FakeNode, GENESIS


class NodeTransportTest(unittest.IsolatedAsyncioTestCase):
    @classmethod
    def setUpClass(cls):
        temp = tempfile.TemporaryDirectory()
        cls.addClassCleanup(temp.cleanup)
        directory = Path(temp.name)

        def cert(name):
            key, pem = directory / "key.pem", directory / "cert.pem"
            subprocess.run(
                ["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "1",
                 "-subj", f"/CN={name}", "-addext", f"subjectAltName=DNS:{name}",
                 "-keyout", key, "-out", pem],
                check=True, capture_output=True,
            )
            return key.read_bytes(), pem.read_bytes()

        # The trailing dot keeps DNS local while exercising the non-loopback-host policy.
        cls.matching = cert("localhost.")
        cls.mismatched = cert("wrong-node.example")

    async def connect(self, pair, roots, async_thread, accepted):
        server = grpc.aio.server()
        node = FakeNode()
        messages_pb2_grpc.add_RPCServicer_to_server(node, server)
        if pair:
            port = server.add_secure_port("127.0.0.1:0", grpc.ssl_server_credentials([pair]))
        else:
            port = server.add_insecure_port("127.0.0.1:0")
        await server.start()
        self.addAsyncCleanup(server.stop, 0)
        credentials = grpc.ssl_channel_credentials(root_certificates=roots)
        with patch.object(grpc, "ssl_channel_credentials", return_value=credentials):
            thread = KaspadThread("localhost.", port, async_thread=async_thread)
        self.addAsyncCleanup(thread.close)
        events = []

        async def collect(event):
            events.append(event)

        async def rpc():
            if async_thread:
                await thread.notify_verified_devnet(GENESIS, collect)
            else:
                message = KaspadMessage()
                message.getServerInfoRequest.SetInParent()

                def request():
                    return list(thread.stub.MessageStream(iter([message]), timeout=5))

                responses = await asyncio.to_thread(request)
                self.assertEqual(responses[0].getServerInfoResponse.genesisHash, GENESIS)

        if accepted:
            await rpc()
            self.assertTrue(node.streams)
            if async_thread:
                self.assertIn("blockAddedNotification", events[1])
        else:
            with self.assertRaises(grpc.RpcError) as error:
                await rpc()
            self.assertEqual(error.exception.code(), grpc.StatusCode.UNAVAILABLE)
            self.assertEqual(node.streams, [])
            self.assertEqual(events, [])

    async def test_remote_channels_require_trust_and_matching_server_name(self):
        for async_thread in (True, False):
            for label, pair, roots, accepted in (
                ("trusted and matching", self.matching, self.matching[1], True),
                ("untrusted", self.matching, self.mismatched[1], False),
                ("wrong name", self.mismatched, self.mismatched[1], False),
                ("plaintext", None, self.matching[1], False),
            ):
                with self.subTest(async_thread=async_thread, case=label):
                    await self.connect(pair, roots, async_thread, accepted)

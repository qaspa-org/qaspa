# encoding: utf-8
"""An in-process gRPC stand-in for kaspad's MessageStream: answers getInfoRequest and streams blockAddedNotification
after notifyBlockAddedRequest. Stopping it ends every open stream, as a node restart does."""
import asyncio

import grpc

from kaspad import messages_pb2_grpc
from kaspad.messages_pb2 import KaspadMessage


class FakeKaspad(messages_pb2_grpc.RPCServicer):
    def __init__(self, block_interval=0.02):
        self.block_interval = block_interval
        self.blocks_sent = 0
        self.chain_id = "cd2d91a713fa299331623da3b2c29eacc9437796339e91306ea30b189d2bebce"
        self.identity_checks = 0
        self.server = None
        self.port = 0

    async def MessageStream(self, request_iterator, context):
        async for req in request_iterator:
            kind = req.WhichOneof("payload")
            if kind == "getInfoRequest":
                resp = KaspadMessage()
                info = resp.getInfoResponse
                info.isSynced, info.isUtxoIndexed, info.serverVersion, info.p2pId = True, True, "fake", "fake-p2p"
                yield resp
            elif kind == "getServerInfoRequest":
                self.identity_checks += 1
                resp = KaspadMessage()
                server = resp.getServerInfoResponse
                server.pqChainId = self.chain_id
                server.genesisHash = "af0a478802aa948613d3037749d34f143d0304bd5143fac4be950469de1007c5"
                server.pqPaymentVersion, server.networkId = 3, "testnet-3"
                yield resp
            elif kind == "getBlockDagInfoRequest":
                resp = KaspadMessage()
                resp.getBlockDagInfoResponse.networkName = "kaspa-testnet-3"
                yield resp
            elif kind == "notifyBlockAddedRequest":
                resp = KaspadMessage()
                resp.notifyBlockAddedResponse.SetInParent()
                yield resp
                while True:
                    self.blocks_sent += 1
                    note = KaspadMessage()
                    block = note.blockAddedNotification.block
                    block.verboseData.hash = f"{self.blocks_sent:064x}"
                    block.header.blueScore = self.blocks_sent
                    block.header.daaScore = self.blocks_sent
                    yield note
                    await asyncio.sleep(self.block_interval)
            else:
                yield KaspadMessage()

    async def start(self, port=0):
        self.server = grpc.aio.server()
        messages_pb2_grpc.add_RPCServicer_to_server(self, self.server)
        self.port = self.server.add_insecure_port(f"127.0.0.1:{port}")
        await self.server.start()
        return self.port

    async def stop(self):
        await self.server.stop(0)

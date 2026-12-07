# encoding: utf-8
import asyncio
import logging

from kaspad.KaspadClient import KaspadClient
# pipenv run python -m grpc_tools.protoc -I./protos --python_out=. --grpc_python_out=. ./protos/rpc.proto ./protos/messages.proto ./protos/p2p.proto
from kaspad.KaspadThread import KaspadCommunicationError


_logger = logging.getLogger(__name__)


class NoAvailableKaspadError(Exception):
    """Raised when no synced kaspad is available."""
    pass


class KaspadMultiClient(object):
    def __init__(self, hosts: list[str]):
        self.kaspads = [KaspadClient(*h.split(":")) for h in hosts]
        # identity() -> (network name, a block hash the index is built on) or None before the first start. A node that
        # reports another network or does not know that block is on another chain and is never used, so a failover or
        # reconnect cannot mix two chains into one index.
        self.identity = lambda: None

    def __get_kaspad(self):
        for k in self.kaspads:
            if k.is_utxo_indexed and k.is_synced and getattr(k, "same_chain", True):
                return k
        raise NoAvailableKaspadError("No synced kaspad on the indexed chain available")

    async def initialize_all(self):
        tasks = [asyncio.create_task(k.ping()) for k in self.kaspads]

        for t in tasks:
            await t

        identity = self.identity()
        for k in self.kaspads:
            if identity is not None and k.is_synced:
                k.same_chain = await self._on_chain(k, *identity)

    @staticmethod
    async def _on_chain(k, network, anchor_hash):
        try:
            dag = (await k.request("getBlockDagInfoRequest", {}))["getBlockDagInfoResponse"]
            block = (await k.request("getBlockRequest", {"hash": anchor_hash, "includeTransactions": False}))
            block = block["getBlockResponse"]
            ok = dag.get("networkName") == network and not block.get("error") and \
                block.get("block", {}).get("verboseData", {}).get("hash") == anchor_hash
        except Exception:
            ok = False
        if not ok:
            _logger.error(f"kaspad {k.kaspad_host}:{k.kaspad_port} is not on the indexed chain "
                          f"(network {network}, block {anchor_hash}); not using it")
        return ok

    async def request(self, command, params=None, timeout=60):
        try:
            return await self.__get_kaspad().request(command, params, timeout=timeout, retry=1)
        except KaspadCommunicationError:
            await self.initialize_all()
            return await self.__get_kaspad().request(command, params, timeout=timeout, retry=3)

    async def notify(self, command, params, callback):
        return await self.__get_kaspad().notify(command, params, callback)

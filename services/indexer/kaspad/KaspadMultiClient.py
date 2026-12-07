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

        results = await asyncio.gather(*tasks)
        identity = self.identity()
        for k, result in zip(self.kaspads, results):
            k.same_chain = bool(result) and bool(k.is_synced) and (
                identity is None or await self._on_chain(k, *identity))
            if not result:
                k.is_synced = k.is_utxo_indexed = False

    @staticmethod
    async def _require_block(k, block_hash):
        response = (await k.request("getBlockRequest",
                                    {"hash": block_hash, "includeTransactions": False}))["getBlockResponse"]
        block = response.get("block") or {}
        if (response.get("error") or not isinstance(block.get("header"), dict)
                or block.get("verboseData", {}).get("hash") != block_hash):
            raise RuntimeError(f"Node cannot verify block {block_hash}")
        return block

    @classmethod
    async def _verify_genesis(cls, k, expected_genesis):
        if expected_genesis:
            try:
                block = await cls._require_block(k, expected_genesis)
                if block["header"].get("parents"):
                    raise RuntimeError("Expected genesis is not a parentless block")
            except RuntimeError as exc:
                raise RuntimeError(f"kaspad is not on the expected chain: {exc}") from exc
            _logger.info("Node has the expected genesis %s.", expected_genesis)

    async def verify_expected_genesis(self, expected_genesis):
        await self._verify_genesis(self.__get_kaspad(), expected_genesis)

    async def bootstrap_identity(self, expected_genesis):
        """Read bootstrap metadata from one selected endpoint, not a mixture of failover responses."""
        k = self.__get_kaspad()
        await self._verify_genesis(k, expected_genesis)
        dag = (await k.request("getBlockDagInfoRequest", {}))["getBlockDagInfoResponse"]
        network, start = dag.get("networkName"), dag.get("pruningPointHash")
        if dag.get("error") or not network or not start:
            raise RuntimeError("Node cannot establish initial index identity")
        block = await self._require_block(k, start)
        from_genesis = not block["header"].get("parents")
        if expected_genesis and from_genesis and start != expected_genesis:
            raise RuntimeError("Initial history belongs to another genesis")
        return network, start, from_genesis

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

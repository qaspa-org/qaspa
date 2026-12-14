# encoding: utf-8
import asyncio

from kaspad.KaspadClient import KaspadClient
# pipenv run python -m grpc_tools.protoc -I./protos --python_out=. --grpc_python_out=. ./protos/rpc.proto ./protos/messages.proto ./protos/p2p.proto
from kaspad.KaspadThread import KaspadCommunicationError


class NoAvailableKaspadError(Exception):
    """Raised when no synced kaspad is available."""
    pass


class KaspadMultiClient(object):
    def __init__(self, hosts: list[str]):
        self.kaspads = [KaspadClient(*h.split(":")) for h in hosts]

    def __get_kaspad(self):
        for k in self.kaspads:
            if k.is_utxo_indexed and k.is_synced:
                return k
        raise NoAvailableKaspadError("No synced kaspad available")

    async def initialize_all(self):
        tasks = [asyncio.create_task(k.ping()) for k in self.kaspads]

        for t in tasks:
            await t

    async def request(self, command, params=None, timeout=5):
        try:
            return await self.__get_kaspad().request(command, params, timeout=timeout)
        except KaspadCommunicationError:
            await self.initialize_all()
            return await self.__get_kaspad().request(command, params, timeout=timeout)

    async def notify(self, command, params, callback):
        return await self.__get_kaspad().notify(command, params, callback)

    async def notify_verified_devnet(self, genesis, callback):
        # Try every eligible endpoint; sync and UTXO indexing are not proof of identity.
        last_error = None
        for node in self.kaspads:
            if not node.is_utxo_indexed or not node.is_synced:
                continue
            established = False
            async def observed(event):
                nonlocal established
                if "notifyBlockAddedResponse" in event:
                    established = True
                await callback(event)
            try:
                return await node.notify_verified_devnet(genesis, observed)
            except Exception as error:
                if established:
                    raise  # normal follower reconnect/reset after an established stream
                last_error = error
        raise NoAvailableKaspadError("No eligible endpoint verified the expected DevNet") from last_error

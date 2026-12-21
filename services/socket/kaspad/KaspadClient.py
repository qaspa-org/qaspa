# encoding: utf-8

from kaspad.KaspadThread import DEFAULT_NETWORK, KaspadThread


# pipenv run python -m grpc_tools.protoc -I./protos --python_out=. --grpc_python_out=. ./protos/rpc.proto ./protos/messages.proto ./protos/p2p.proto

class KaspadClient(object):
    def __init__(self, kaspad_host, kaspad_port):
        self.kaspad_host = kaspad_host
        self.kaspad_port = kaspad_port
        self.server_version = None
        self.is_utxo_indexed = None
        self.is_synced = None
        self.p2p_id = None

    async def ping(self):
        try:
            info = await self.request("getInfoRequest")
            self.server_version = info["getInfoResponse"]["serverVersion"]
            self.is_utxo_indexed = info["getInfoResponse"]["isUtxoIndexed"]
            self.is_synced = info["getInfoResponse"]["isSynced"]
            self.p2p_id = info["getInfoResponse"]["p2pId"]
            return info

        except Exception as exc:
            # an unreachable node is not synced: never keep serving from it on a stale answer
            self.is_synced = False
            return False

    async def request(self, command, params=None, timeout=5):
        async with KaspadThread(self.kaspad_host, self.kaspad_port) as t:
            return await t.request(command, params, wait_for_response=True, timeout=timeout)

    async def notify(self, command, params, callback):
        # the channel is closed when the stream ends or fails, so a resubscription never leaks the previous one
        async with KaspadThread(self.kaspad_host, self.kaspad_port, async_thread=True) as t:
            return await t.notify(command, params, callback)

    async def notify_verified_devnet(self, genesis, callback, network=DEFAULT_NETWORK):
        thread = KaspadThread(self.kaspad_host, self.kaspad_port, async_thread=True)
        try:
            return await thread.notify_verified_devnet(genesis, callback, network=network)
        finally:
            await thread.channel.close()

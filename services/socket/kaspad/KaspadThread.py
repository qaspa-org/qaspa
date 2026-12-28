# encoding: utf-8
import asyncio
from ipaddress import IPv4Address
import logging
from queue import Queue

import grpc
from google.protobuf import json_format
from grpc._channel import _MultiThreadedRendezvous

from . import messages_pb2_grpc
from .messages_pb2 import KaspadMessage
from .profiles import trusted_profile

_logger = logging.getLogger(__name__)

MAX_MESSAGE_LENGTH = 1024 * 1024 * 1024  # 1GB

# HTTP/2 keepalive on the async (subscription) channel: a stream whose connection stops carrying anything, while TCP
# stays open, ends after an unanswered ping instead of waiting forever, so the follower clears /ready and subscribes
# again. The node answers pings at the HTTP/2 layer, so a quiet chain with no blocks keeps its subscription.
KEEPALIVE_TIME_MS = 20_000
KEEPALIVE_TIMEOUT_MS = 10_000



def _to_dict(message):
    """MessageToDict keeping zero-valued scalars (genesis blueScore 0 etc.), so a missing key never means zero."""
    try:
        return json_format.MessageToDict(message, always_print_fields_with_no_presence=True)
    except TypeError:  # protobuf < 5.26
        return json_format.MessageToDict(message, including_default_value_fields=True)

# The node network name of the pq-devnet-1 pilot (getBlockDagInfo); another profile is passed explicitly.
DEFAULT_NETWORK = "kaspa-devnet"


class KaspadCommunicationError(Exception): pass


# pipenv run python -m grpc_tools.protoc -I./protos --python_out=. --grpc_python_out=. ./protos/rpc.proto ./protos/messages.proto ./protos/p2p.proto

class KaspadThread(object):
    def __init__(self, kaspad_host, kaspad_port, async_thread=True):

        self.kaspad_host = kaspad_host
        self.kaspad_port = kaspad_port

        # Plaintext is only for a local node or the local end of an authenticated tunnel.
        # Use a numeric destination for localhost so the exception never depends on DNS.
        host = "127.0.0.1" if kaspad_host.lower() == "localhost" else kaspad_host
        try:
            loopback = IPv4Address(host).is_loopback
        except ValueError:
            loopback = False
        target = f"{host}:{kaspad_port}"
        api = grpc.aio if async_thread else grpc
        options = [
            ('grpc.max_send_message_length', MAX_MESSAGE_LENGTH),
            ('grpc.max_receive_message_length', MAX_MESSAGE_LENGTH),
        ]
        if async_thread:
            options.extend([
                ('grpc.keepalive_time_ms', KEEPALIVE_TIME_MS),
                ('grpc.keepalive_timeout_ms', KEEPALIVE_TIMEOUT_MS),
                # Newer gRPC waits for a ping answer on a separate timer, 60 s by default.
                ('grpc.http2.ping_timeout_ms', KEEPALIVE_TIMEOUT_MS),
                # The client sends nothing after subscribing: keep pinging.
                ('grpc.http2.max_pings_without_data', 0),
            ])
        else:
            self.__sync_queue = Queue()

        if loopback:
            options.append(('grpc.enable_http_proxy', 0))
            self.channel = api.insecure_channel(target, options=options, compression=grpc.Compression.Gzip)
        else:
            # gRPC validates the certificate chain and the configured host; do not retry without TLS.
            self.channel = api.secure_channel(target, grpc.ssl_channel_credentials(),
                                              options=options, compression=grpc.Compression.Gzip)
        self.stub = messages_pb2_grpc.RPCStub(self.channel)

        self.__queue = asyncio.queues.Queue()

        self.__closing = False

    def __enter__(self, *args):
        return self

    def __exit__(self, *args):
        # only the synchronous channel closes synchronously; an aio channel is closed by `async with` (close() is a
        # coroutine there: not awaiting it leaks the channel and warns "coroutine 'Channel.close' was never awaited")
        self.__closing = True
        if self.channel and not isinstance(self.channel, grpc.aio.Channel):
            self.channel.close()

    async def __aenter__(self):
        return self

    async def __aexit__(self, *args):
        self.__closing = True
        await self.close()

    async def close(self):
        """Close the gRPC channel (cancels a stream still open on it)."""
        if self.channel:
            try:
                closed = self.channel.close()
                if asyncio.iscoroutine(closed):
                    await closed
            except Exception as e:
                _logger.warning(f"Error closing gRPC channel: {e}")

    async def request(self, command, params=None, wait_for_response=True, timeout=120):
        if wait_for_response:
            try:
                async for resp in self.stub.MessageStream(self.yield_cmd(command, params), timeout=timeout):
                    self.__queue.put_nowait("done")
                    return _to_dict(resp)
            except grpc.aio._call.AioRpcError as e:
                raise KaspadCommunicationError(str(e))

    async def notify(self, command, params=None, callback_func=None):
        try:
            async for resp in self.stub.MessageStream(self.yield_cmd(command, params)):
                # self.__queue.put_nowait("done")
                if callback_func:
                    await callback_func(_to_dict(resp))

            _logger.debug("Notification stream ended")

        except (grpc.aio._call.AioRpcError, _MultiThreadedRendezvous) as e:
            raise KaspadCommunicationError(str(e))
        finally:
            # let the request iterator finish, so closing the channel does not cancel it mid-await
            self.__queue.put_nowait("done")
            await asyncio.sleep(0)

    async def notify_verified_devnet(self, genesis, callback, network=DEFAULT_NETWORK):
        """Verify network and the node's reported Genesis identity on this very stream, then subscribe."""
        stream = self.stub.MessageStream()

        async def send(command, params=None):
            message = KaspadMessage()
            payload = getattr(message, command)
            if params:
                json_format.ParseDict(params, payload)
            payload.SetInParent()
            await asyncio.wait_for(stream.write(message), timeout=5)

        async def response(name):
            reply = await asyncio.wait_for(stream.read(), timeout=5)
            if reply is grpc.aio.EOF:
                raise KaspadCommunicationError("node closed before stream verification")
            data = _to_dict(reply).get(name)
            if not isinstance(data, dict) or data.get("error"):
                raise KaspadCommunicationError("node identity response unavailable")
            return data

        try:
            # The node's reported PQ identity, not the Genesis block: a non-archival node prunes that block (#131).
            expected = trusted_profile(network, genesis)
            if expected is None:
                raise KaspadCommunicationError("unsupported configured stream identity")
            await send("getServerInfoRequest")
            server = await response("getServerInfoResponse")
            if not server.get("pqChainId") or not server.get("genesisHash") or not server.get("pqPaymentVersion"):
                raise KaspadCommunicationError("node reports no PQ chain identity")
            if (server["genesisHash"].lower() != genesis or server["pqChainId"].lower() != expected.chain
                    or server.get("networkId") != network.removeprefix("kaspa-")
                    or server["pqPaymentVersion"] != expected.admission
                    or server.get("hasStealthSupport") or server.get("hasMldsaMaster")
                    or server.get("mldsaMasterEnabled") or "mldsaMasterActivationDaa" in server):
                raise KaspadCommunicationError("wrong PQ identity on block stream")
            await send("getBlockDagInfoRequest")
            if (await response("getBlockDagInfoResponse")).get("networkName") != network:
                raise KaspadCommunicationError("wrong network on block stream")
            await send("notifyBlockAddedRequest")
            # A notification may race the acknowledgement. Buffer a bounded
            # number until the same absolute acknowledgement deadline.
            deadline = asyncio.get_running_loop().time() + 5
            buffered = []
            while True:
                remaining = deadline - asyncio.get_running_loop().time()
                if remaining <= 0:
                    raise KaspadCommunicationError("block subscription acknowledgement timed out")
                reply = await asyncio.wait_for(stream.read(), timeout=remaining)
                if reply is grpc.aio.EOF:
                    raise KaspadCommunicationError("node closed before subscription acknowledgement")
                event = _to_dict(reply)
                if "notifyBlockAddedResponse" in event:
                    ack = event["notifyBlockAddedResponse"]
                    if not isinstance(ack, dict) or ack.get("error"):
                        raise KaspadCommunicationError("node rejected block subscription")
                    await callback({"notifyBlockAddedResponse": ack})
                    break
                if "blockAddedNotification" not in event or len(buffered) >= 64:
                    raise KaspadCommunicationError("unexpected subscription response")
                buffered.append(event)
            for event in buffered:
                await callback(event)
            while True:
                reply = await stream.read()
                if reply is grpc.aio.EOF:
                    break
                await callback(_to_dict(reply))
        finally:
            stream.cancel()

    async def yield_cmd(self, cmd, params=None):
        msg = KaspadMessage()
        msg2 = getattr(msg, cmd)
        payload = params

        if payload:
            if isinstance(payload, dict):
                json_format.ParseDict(payload, msg2)
            if isinstance(payload, str):
                json_format.Parse(payload, msg2)

        msg2.SetInParent()
        yield msg
        await self.__queue.get()

    def yield_cmd_sync(self, cmd, params=None):
        msg = KaspadMessage()
        msg2 = getattr(msg, cmd)
        payload = params

        if payload:
            if isinstance(payload, dict):
                json_format.ParseDict(payload, msg2)
            if isinstance(payload, str):
                json_format.Parse(payload, msg2)

        msg2.SetInParent()
        yield msg
        self.__sync_queue.get()

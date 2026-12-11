# encoding: utf-8
import asyncio
import contextlib
import logging
from queue import Queue

import grpc
from google.protobuf import json_format
from grpc._channel import _MultiThreadedRendezvous

from . import messages_pb2_grpc
from .messages_pb2 import KaspadMessage

_logger = logging.getLogger(__name__)

MAX_MESSAGE_LENGTH = 1024 * 1024 * 1024  # 1GB



def _to_dict(message):
    """
    Like MessageToDict, but keeps zero-valued scalars (e.g. blueScore 0 of the genesis block) instead of dropping
    them, so a missing key never stands for zero.
    """
    try:
        return json_format.MessageToDict(message, always_print_fields_with_no_presence=True)
    except TypeError:  # protobuf < 5.26
        return json_format.MessageToDict(message, including_default_value_fields=True)

class KaspadCommunicationError(Exception): pass


def _message(cmd, params=None):
    msg = KaspadMessage()
    payload = getattr(msg, cmd)
    if params:
        if isinstance(params, dict):
            json_format.ParseDict(params, payload)
        if isinstance(params, str):
            json_format.Parse(params, payload)
    payload.SetInParent()
    return msg


class KaspadStream(object):
    """
    One bidirectional MessageStream used for sequential request/response pairs. The node serves a whole stream from
    one connection (rpc/grpc/server/src/connection.rs: one Connection owns the incoming stream, routes each request in
    its receive loop and ends on EOF or error), so every answer on it comes from the same peer, unlike separate
    MessageStream calls, even on one channel. It ends with an error, never a silent reconnect. Not for concurrent use.
    """

    def __init__(self, call):
        self._call = call
        self._busy = False

    async def request(self, command, params=None):
        if self._busy:
            raise RuntimeError("a KaspadStream serves one request at a time")
        self._busy = True
        try:
            await self._call.write(_message(command, params))
            resp = await self._call.read()
        except (grpc.aio.AioRpcError, asyncio.InvalidStateError) as e:
            raise KaspadCommunicationError(f"{command}: {e}")
        finally:
            self._busy = False
        if resp is grpc.aio.EOF:
            raise KaspadCommunicationError(f"{command}: stream ended")
        expected = command[:-len("Request")] + "Response"
        if resp.WhichOneof("payload") != expected:
            raise KaspadCommunicationError(f"{command}: unexpected {resp.WhichOneof('payload')} on the stream")
        return _to_dict(resp)


# pipenv run python -m grpc_tools.protoc -I./protos --python_out=. --grpc_python_out=. ./protos/rpc.proto ./protos/messages.proto ./protos/p2p.proto

class KaspadThread(object):
    def __init__(self, kaspad_host, kaspad_port, async_thread=True):

        self.kaspad_host = kaspad_host
        self.kaspad_port = kaspad_port

        if async_thread:
            self.channel = grpc.aio.insecure_channel(f'{kaspad_host}:{kaspad_port}',
                                                     compression=grpc.Compression.Gzip,
                                                     options=[
                                                         ('grpc.max_send_message_length', MAX_MESSAGE_LENGTH),
                                                         ('grpc.max_receive_message_length', MAX_MESSAGE_LENGTH),
                                                     ])
        else:
            self.channel = grpc.insecure_channel(f'{kaspad_host}:{kaspad_port}',
                                                 compression=grpc.Compression.Gzip,
                                                 options=[
                                                     ('grpc.max_send_message_length', MAX_MESSAGE_LENGTH),
                                                     ('grpc.max_receive_message_length', MAX_MESSAGE_LENGTH),
                                                 ])
            self.__sync_queue = Queue()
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

    @contextlib.asynccontextmanager
    async def stream(self, timeout=60):
        """A KaspadStream whose deadline (seconds) covers every request on it; cancelled when the block exits."""
        call = self.stub.MessageStream(timeout=timeout)
        try:
            yield KaspadStream(call)
        finally:
            if not call.done():
                call.cancel()

    async def request(self, command, params=None, wait_for_response=True, timeout=5):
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

        except (grpc.aio._call.AioRpcError, _MultiThreadedRendezvous) as e:
            raise KaspadCommunicationError(str(e))
        finally:
            # let the request iterator finish, so closing the channel does not cancel it mid-await
            self.__queue.put_nowait("done")
            await asyncio.sleep(0)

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

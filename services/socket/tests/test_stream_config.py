"""The block stream's expected identity comes from the environment: EXPECTED_GENESIS_HASH and EXPECTED_NETWORK_NAME
(default kaspa-devnet, the pq-devnet-1 pilot). A malformed name is refused before any node is contacted."""
import os
import unittest
from unittest import mock

os.environ.setdefault("KASPAD_HOST_1", "127.0.0.1:1")

from sockets import blocks  # noqa: E402

GENESIS = "a" * 64


class StreamConfigTest(unittest.IsolatedAsyncioTestCase):
    async def subscribe(self, network=None):
        env = {"EXPECTED_GENESIS_HASH": GENESIS}
        if network is not None:
            env["EXPECTED_NETWORK_NAME"] = network
        client = mock.Mock(notify_verified_devnet=mock.AsyncMock())
        with mock.patch.dict(os.environ, env), mock.patch.object(blocks, "kaspad_client", client), \
                mock.patch.object(blocks.sio, "emit", mock.AsyncMock()):
            if network is None:
                os.environ.pop("EXPECTED_NETWORK_NAME", None)
            await blocks.config()
        return client.notify_verified_devnet

    async def test_the_pilot_network_is_the_default(self):
        call = await self.subscribe()
        self.assertEqual(call.await_args.kwargs, {"network": "kaspa-devnet"})

    async def test_the_configured_network_reaches_the_stream(self):
        for network in ("kaspa-testnet-1", "kaspa-devnet-32"):
            call = await self.subscribe(network)
            self.assertEqual(call.await_args.kwargs, {"network": network})

    async def test_qualification_cannot_fall_back_to_unverified_stream(self):
        env = {"ADDRESS_PROFILE": "pq-testnet-3", "EXPECTED_NETWORK_NAME": "kaspa-testnet-3",
               "EXPECTED_GENESIS_HASH": "af0a478802aa948613d3037749d34f143d0304bd5143fac4be950469de1007c5"}
        client = mock.Mock(notify_verified_devnet=mock.AsyncMock(), notify=mock.AsyncMock())
        with mock.patch.object(blocks, "kaspad_client", client), mock.patch.object(blocks.sio, "emit", mock.AsyncMock()):
            for key in env:
                with mock.patch.dict(os.environ, {**env, key: ""}), self.assertRaises(RuntimeError):
                    await blocks.config()
            client.notify.assert_not_called()
            client.notify_verified_devnet.assert_not_called()
            with mock.patch.dict(os.environ, env):
                await blocks.config()
            client.notify_verified_devnet.assert_awaited_once()

    async def test_a_malformed_network_name_is_refused_before_any_node(self):
        for network in ("", "devnet", "qaspa-dev1", "kaspa-devnet;x", "KASPA-DEVNET"):
            with self.assertRaisesRegex(RuntimeError, "invalid expected network name"):
                await self.subscribe(network)


if __name__ == "__main__":
    unittest.main()

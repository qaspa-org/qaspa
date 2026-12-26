import os
import unittest
from unittest import mock

from socketio import AsyncManager

os.environ.setdefault("KASPAD_HOST_1", "127.0.0.1:1")

from server import sio  # noqa: E402
from sockets import blockdag, bluescore, coinsupply, join_room, leave_room, mempool, snapshots  # noqa: E402


class RoomSnapshotTest(unittest.IsolatedAsyncioTestCase):
    def setUp(self):
        manager = AsyncManager()
        manager.set_server(sio)
        for patch in (mock.patch.object(sio, "manager", manager),
                      mock.patch.dict(snapshots._latest, clear=True),
                      mock.patch.object(mempool, "mempool", None)):
            patch.start()
            self.addCleanup(patch.stop)
        self.first = manager.connect("first", "/")
        self.second = manager.connect("second", "/")

    async def test_initial_snapshots_are_private_and_only_scheduled_updates_read_the_node(self):
        cases = (
            ("blockdag", blockdag, "get_blockdag", blockdag.emit_blockdag, {"blockCount": "10"}),
            ("bluescore", bluescore, "get_virtual_selected_parent_blue_score",
             bluescore.emit_bluescore, {"blueScore": "10"}),
            ("coinsupply", coinsupply, "get_coinsupply", coinsupply.emit_coin_supply, {"totalSupply": "10"}),
            ("mempool", mempool, "get_info", mempool.emit_mempool, 0),
        )
        for room, module, reader, refresh, data in cases:
            with self.subTest(room=room):
                response = {"mempoolSize": data} if room == "mempool" else data
                with mock.patch.object(module, reader, mock.AsyncMock(return_value=response)) as read, \
                        mock.patch.object(sio, "_emit_internal", mock.AsyncMock()) as send:
                    await join_room(self.first, room)
                    read.assert_not_awaited()
                    send.assert_not_awaited()

                    await refresh()
                    send.assert_awaited_once_with("first", room, data, "/", None)
                    send.reset_mock()

                    await join_room(self.second, room)
                    send.assert_awaited_once_with("second", room, data, "/", None)
                    send.reset_mock()

                    await join_room(self.second, room)
                    send.assert_not_awaited()
                    await leave_room(self.second, room)
                    await join_room(self.second, room)
                    send.assert_awaited_once_with("second", room, data, "/", None)
                    read.assert_awaited_once()

                    send.reset_mock()
                    next_data = 1 if room == "mempool" else {"updated": True}
                    read.return_value = {"mempoolSize": next_data} if room == "mempool" else next_data
                    await refresh()
                    send.assert_has_awaits([
                        mock.call("first", room, next_data, "/", None),
                        mock.call("second", room, next_data, "/", None),
                    ], any_order=True)
                    self.assertEqual(send.await_count, 2)

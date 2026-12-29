# encoding: utf-8
import logging

from server import sio
from sockets.snapshots import send_snapshot

_logger = logging.getLogger(__name__)

VALID_ROOMS = ["blocks", "coinsupply", "blockdag", "bluescore", "mempool", "stealth"]


@sio.on("join-room")
async def join_room(sid, room_name):
    if room_name in VALID_ROOMS:
        if not sio.manager.is_connected(sid, "/"):
            return
        # Look up this room directly: sio.rooms(sid) scans every room, including private SID rooms.
        if sid in sio.manager.rooms.get("/", {}).get(room_name, ()):
            return
        _logger.debug(f"{sid} joining {room_name}")
        await sio.enter_room(sid, room_name)

        try:
            await send_snapshot(room_name, sid)
        except Exception as e:
            _logger.exception(f"Error emitting initial data for room {room_name}: {e}")


@sio.on("leave-room")
async def leave_room(sid, room_name):
    if room_name in VALID_ROOMS:
        await sio.leave_room(sid, room_name)

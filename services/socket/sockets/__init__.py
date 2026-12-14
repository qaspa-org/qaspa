# encoding: utf-8
import logging

from server import sio
from sockets.blockdag import emit_blockdag
from sockets.bluescore import emit_bluescore
from sockets.coinsupply import emit_coin_supply
from sockets.mempool import emit_mempool

_logger = logging.getLogger(__name__)

VALID_ROOMS = ["blocks", "coinsupply", "blockdag", "bluescore", "mempool", "stealth"]


@sio.on("join-room")
async def join_room(sid, room_name):
    if room_name in VALID_ROOMS:
        _logger.debug(f"{sid} joining {room_name}")
        sio.enter_room(sid, room_name)

        try:
            if room_name == "blockdag":
                await emit_blockdag()

            if room_name == "coinsupply":
                await emit_coin_supply()

            if room_name == "bluescore":
                await emit_bluescore()

            if room_name == "mempool":
                await emit_mempool()
        except Exception as e:
            _logger.exception(f"Error emitting initial data for room {room_name}: {e}")


@sio.on("leave-room")
async def leave_room(sid, room_name):
    if room_name in VALID_ROOMS:
        sio.leave_room(sid, room_name)

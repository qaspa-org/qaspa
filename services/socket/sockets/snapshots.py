from server import sio

_latest = {}


async def publish_snapshot(room, data):
    """Store a scheduled update for new subscribers and broadcast it to current ones."""
    _latest[room] = data
    await sio.emit(room, data, room=room)


async def send_snapshot(room, sid):
    if room in _latest:
        await sio.emit(room, _latest[room], to=sid)

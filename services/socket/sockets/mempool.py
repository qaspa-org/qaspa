# encoding: utf-8
import asyncio

from fastapi_utils.tasks import repeat_every

from endpoints.get_info import get_info
from server import app
from sockets.snapshots import publish_snapshot

mempool = None
mempool_lock = asyncio.Lock()


@app.on_event("startup")
@repeat_every(seconds=1)
async def periodical_mempool():
    await emit_mempool()


async def emit_mempool():
    global mempool
    try:
        resp = await get_info()
    except Exception:
        return

    async with mempool_lock:
        size = resp.get("mempoolSize", 0)
        if size != mempool:
            mempool = size
            await publish_snapshot("mempool", size)

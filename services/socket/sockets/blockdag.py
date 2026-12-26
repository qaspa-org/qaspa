# encoding: utf-8
from fastapi_utils.tasks import repeat_every

from endpoints.get_blockdag import get_blockdag
from server import app
from sockets.snapshots import publish_snapshot


@app.on_event("startup")
@repeat_every(seconds=5)
async def periodical_blockdag():
    await emit_blockdag()


async def emit_blockdag():
    resp = await get_blockdag()
    await publish_snapshot("blockdag", resp)

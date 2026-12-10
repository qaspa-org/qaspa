# encoding: utf-8
import asyncio
import os
import time
from asyncio import Task

from fastapi_utils.tasks import repeat_every
from starlette.responses import JSONResponse, RedirectResponse

import sockets
from server import app, kaspad_client
from sockets import blocks
from sockets.blockdag import periodical_blockdag
from sockets.bluescore import periodical_blue_score
from sockets.coinsupply import periodic_coin_supply
from sockets.mempool import periodical_mempool
from sockets.stealth import emit_stealth_stats, EMIT_STEALTH_STATS

print(
    f"Loaded: {sockets.join_room}"
    f"{periodic_coin_supply} {periodical_blockdag} {periodical_blue_score} {periodical_mempool}")

BLOCKS_TASK = None  # type: Task


@app.on_event("startup")
async def startup():
    global BLOCKS_TASK
    # find kaspad before staring webserver
    await kaspad_client.initialize_all()
    # renews the node's block subscription by itself, with bounded backoff, for the life of the process
    BLOCKS_TASK = asyncio.create_task(blocks.follow())


@app.get("/ready", include_in_schema=False)
async def ready():
    """
    200 while the node's block subscription is live, 503 while it is not (node stopped, restarting or refusing):
    the real state behind the "blocks" room, not only that this process answers.
    """
    s = blocks.STATE
    last = s["last_block_at"]
    body = {
        "status": "ready" if s["subscribed"] else "not_ready",
        "checks": {"node_subscription": "ok" if s["subscribed"] else "unavailable"},
        "subscriptions": s["subscriptions"],
        "last_block_seconds_ago": None if last is None else round(time.time() - last, 1),
        "last_error": None if s["subscribed"] else s["last_error"],
    }
    return JSONResponse(body, status_code=200 if s["subscribed"] else 503)


@app.on_event("startup")
@repeat_every(seconds=60)
async def periodic_stealth_stats():
    """Emit accumulated stealth stats every 60 seconds"""
    if EMIT_STEALTH_STATS:
        await emit_stealth_stats()


@app.get("/", include_in_schema=False)
async def docs_redirect():
    return RedirectResponse(url='/docs')


if __name__ == '__main__':
    if os.getenv("DEBUG"):
        import uvicorn

        uvicorn.run(app)

#!/usr/bin/env python3
"""Bounded read-only RPC snapshot using the existing wallet observer and schema."""
import asyncio
import importlib.util
import json
from pathlib import Path
import sys


async def snapshot(observer, port):
    commands = {
        "server": "getServerInfoRequest", "info": "getInfoRequest",
        "dag": "getBlockDagInfoRequest", "peers": "getConnectedPeerInfoRequest",
    }
    async def read(command):
        response = await observer.request(f"127.0.0.1:{port}", command, None)
        body = response[command.removesuffix("Request") + "Response"]
        if body.get("error"):
            raise RuntimeError(body["error"])
        return body
    bodies = await asyncio.wait_for(asyncio.gather(*(read(c) for c in commands.values())), 4)
    return dict(zip(commands, bodies))


if __name__ == "__main__":
    path = Path(__file__).resolve().parents[2] / "wallet/e2e/observe.py"
    spec = importlib.util.spec_from_file_location("pilot_wallet_observer", path)
    observer = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(observer)
    print(json.dumps(asyncio.run(snapshot(observer, int(sys.argv[1])))))

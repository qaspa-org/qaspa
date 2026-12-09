# encoding: utf-8
import asyncio
from collections import deque

from server import kaspad_client, sio
from sockets.stealth import update_stealth_stats

# Use deque for thread-safe append/pop operations with maxlen
BLOCKS_CACHE = deque(maxlen=10)
BLOCKS_LOCK = asyncio.Lock()
TASKS = []

# Stealth script version (from crypto/txscript)
SCRIPT_VERSION_STEALTH = 16


def count_stealth_outputs(transactions):
    """Count stealth outputs in transactions"""
    count = 0
    total_stealth_amount = 0
    for tx in transactions:
        for output in tx.get("outputs", []):
            script_key = output.get("scriptPublicKey", {})
            version = script_key.get("version", 0)
            if version == SCRIPT_VERSION_STEALTH:
                count += 1
                total_stealth_amount += int(output.get("amount", 0))
    return count, total_stealth_amount


async def config():
    async def on_new_block(e):
        try:
            block_info = e["blockAddedNotification"]["block"]
        except KeyError:
            return

        # Count stealth outputs
        stealth_count, stealth_amount = count_stealth_outputs(block_info.get("transactions", []))

        # Update stealth stats for periodic emission
        daa_score = int(block_info["header"].get("daaScore", 0))
        if stealth_count > 0:
            await update_stealth_stats(stealth_count, stealth_amount, daa_score)

        # Calculate total amount
        total_amount = 0
        for tx in block_info.get("transactions", []):
            for output in tx.get("outputs", []):
                total_amount += int(output.get("amount", 0))

        emit_info = {
            'block_hash': block_info["verboseData"]["hash"],
            'difficulty': block_info["verboseData"]["difficulty"],
            'blueScore': block_info["header"]["blueScore"],
            'daaScore': block_info["header"].get("daaScore", 0),
            'timestamp': block_info["header"]["timestamp"],
            'txCount': len(block_info.get("transactions", [])),
            'isChainBlock': block_info["verboseData"].get("isChainBlock", True),
            'stealthOutputCount': stealth_count,
            # sompi as decimal strings: amounts exceed JavaScript's 2^53
            'stealthAmount': str(stealth_amount),
            'totalAmount': str(total_amount),
            'txs': [{
                'txId': x["verboseData"]["transactionId"],
                'outputs': [
                    {
                        'address': output.get("verboseData", {}).get("scriptPublicKeyAddress"),
                        'amount': str(output["amount"]),
                        'isStealth': output.get("scriptPublicKey", {}).get("version", 0) == SCRIPT_VERSION_STEALTH
                    }
                    for output in x.get("outputs", [])[-20:]
                ]
            } for x in block_info.get("transactions", [])[-20:]]
        }

        # deque with maxlen=10 automatically removes oldest when full
        async with BLOCKS_LOCK:
            BLOCKS_CACHE.append(emit_info)

        await sio.emit("new-block", emit_info, room="blocks")

    await kaspad_client.notify("notifyBlockAddedRequest", None, on_new_block)


@sio.on("last-blocks")
async def get_last_blocks(sid, msg):
    async with BLOCKS_LOCK:
        blocks = list(BLOCKS_CACHE)
    await sio.emit("last-blocks", blocks, to=sid)

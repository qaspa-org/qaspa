# encoding: utf-8
import asyncio
import os
import re
import time
import uuid
from collections import deque

from server import kaspad_client, sio
from kaspad.dag_observation import dag_observation
from kaspad.KaspadThread import DEFAULT_NETWORK
from kaspad.profiles import PROFILES, trusted_profile
from sockets.stealth import update_stealth_stats
from sockets.activity import node_activity

# A node network name as getBlockDagInfo reports it (kaspa-devnet, kaspa-testnet-2).
NETWORK_NAME = re.compile(r"kaspa-(mainnet|testnet|devnet|simnet)(-[0-9]+)?")

# Use deque for thread-safe append/pop operations with maxlen
BLOCKS_CACHE = deque(maxlen=10)
BLOCKS_LOCK = asyncio.Lock()
TASKS = []

def _log(line):
    # stdout like the server's other lifecycle lines: the process logs show when the subscription is lost and renewed
    print(line, flush=True)


# bounded backoff between attempts to subscribe again after the node's block stream is lost
RECONNECT_MIN_SECONDS = 1
RECONNECT_MAX_SECONDS = 30

# The block subscription as it really is (GET /ready): subscribed only between the node's acceptance of
# notifyBlockAddedRequest and the loss of that stream.
STATE = {"subscribed": False, "subscriptions": 0, "last_error": None, "last_block_at": None}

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
    genesis = os.getenv("EXPECTED_GENESIS_HASH", "").strip().lower()
    if genesis and not re.fullmatch(r"[a-f0-9]{64}", genesis):
        raise RuntimeError("invalid expected genesis for block stream")
    network = os.getenv("EXPECTED_NETWORK_NAME", DEFAULT_NETWORK).strip()
    if not NETWORK_NAME.fullmatch(network):
        raise RuntimeError("invalid expected network name for block stream")
    name = os.getenv("ADDRESS_PROFILE", "").strip()
    candidate = PROFILES["pq-testnet-3"]
    if name or network == candidate.network or genesis == candidate.genesis:
        if not name or name not in PROFILES or trusted_profile(network, genesis) != PROFILES[name]:
            raise RuntimeError("expected profile, network and genesis must match for block stream")
    session = uuid.uuid4().hex
    async def on_new_block(e):
        if "notifyBlockAddedResponse" in e:
            error = (e["notifyBlockAddedResponse"] or {}).get("error")
            if error:
                raise RuntimeError(f"node refused the block subscription: {error}")
            STATE["subscribed"] = True
            STATE["subscriptions"] += 1
            _log(f"Block subscription established (subscription {STATE['subscriptions']})")
            return
        try:
            block_info = e["blockAddedNotification"]["block"]
        except KeyError:
            return
        STATE["last_block_at"] = time.time()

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
                **node_activity(x),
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

        if genesis:
            observation = dag_observation(block_info, genesis, session)
            if observation is not None:
                emit_info["dag"] = observation

        # deque with maxlen=10 automatically removes oldest when full
        async with BLOCKS_LOCK:
            BLOCKS_CACHE.append(emit_info)

        await sio.emit("new-block", emit_info, room="blocks")

    if not genesis:
        await kaspad_client.notify("notifyBlockAddedRequest", None, on_new_block)
        return
    try:
        await kaspad_client.notify_verified_devnet(genesis, on_new_block, network=network)
    finally:
        await sio.emit("dag-reset", {}, room="blocks")


async def follow():
    """
    Keeps the "blocks" room fed across node restarts: when the node's stream ends or fails, the endpoints are pinged
    again and the subscription is renewed with bounded backoff (1 s doubling to 30 s, from 1 s again after a stream
    that was established). Subscribed clients stay connected to this server meanwhile and get events again as soon
    as the node does; STATE says whether the subscription is live.
    """
    delay = RECONNECT_MIN_SECONDS
    while True:
        try:
            await kaspad_client.initialize_all()
            await config()
            error = "the node ended the block stream"
        except Exception as e:  # CancelledError (shutdown) is not an Exception and ends the loop
            error = f"{type(e).__name__}: {(str(e).strip().splitlines() or [''])[0]}"
        was_subscribed, STATE["subscribed"], STATE["last_error"] = STATE["subscribed"], False, error
        if was_subscribed:
            delay = RECONNECT_MIN_SECONDS
            _log(f"Lost the node's block subscription ({error}); subscribing again")
        else:
            _log(f"No block subscription ({error}); next attempt in {delay}s")
        await asyncio.sleep(delay)
        if not was_subscribed:
            delay = min(delay * 2, RECONNECT_MAX_SECONDS)


@sio.on("last-blocks")
async def get_last_blocks(sid, msg):
    async with BLOCKS_LOCK:
        blocks = list(BLOCKS_CACHE)
    await sio.emit("last-blocks", blocks, to=sid)

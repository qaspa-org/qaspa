"""Helpers for the real-node service check (services/e2e-tests/live-chain/run.sh)."""
import asyncio
import os
import time

from kaspad.KaspadClient import KaspadClient


def rpc(command, params=None):
    host, port = os.environ["INDEXER_LIVE_RPC"].rsplit(":", 1)
    return asyncio.run(KaspadClient(host, port).request(command, params or {}, timeout=60))


def cursor_is_sink(cursor):
    """The indexer's proto copy has no `sink` field; the node returning no added or removed chain blocks from the
    cursor means the cursor is the sink."""
    if not cursor:
        return False
    r = rpc("getVirtualSelectedParentChainFromBlockRequest", {"startHash": cursor, "includeAcceptedTransactionIds": False})
    r = r["getVirtualSelectedParentChainFromBlockResponse"]
    return not r.get("error") and not r.get("addedChainBlockHashes") and not r.get("removedChainBlockHashes")


def wait_caught_up(timeout):
    """Waits until the stored acceptance cursor equals the node's sink (the miner is stopped, so it is stable)."""
    from helper import KeyValueStore
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        try:
            if cursor_is_sink(KeyValueStore.get("vspc_last_start_hash")):
                return
        except Exception:  # tables may not exist for a moment, or the node is busy
            pass
        time.sleep(1)
    raise TimeoutError(f"indexer cursor did not reach the node sink within {timeout}s")

"""A node on another chain than the index must never be used, also after a failover or reconnect."""
import asyncio

import pytest

from kaspad.KaspadMultiClient import KaspadMultiClient, NoAvailableKaspadError

ANCHOR = "aa" * 32


class FakeNode:
    def __init__(self, name, network="kaspa-devnet", knows_anchor=True, up=True):
        self.kaspad_host, self.kaspad_port = name, "1"
        self.network, self.knows_anchor, self.up = network, knows_anchor, up
        self.is_utxo_indexed = self.is_synced = None

    async def ping(self):
        self.is_utxo_indexed = self.is_synced = self.up
        return self.up

    async def request(self, command, params=None, timeout=60, retry=0):
        if command == "getBlockDagInfoRequest":
            return {"getBlockDagInfoResponse": {"networkName": self.network, "pruningPointHash": ANCHOR}}
        if command == "getBlockRequest":
            if self.knows_anchor and params["hash"] == ANCHOR:
                return {"getBlockResponse": {"block": {"header": {}, "verboseData": {"hash": ANCHOR}}}}
            return {"getBlockResponse": {"error": {"message": "block not found"}}}
        return {"node": self.kaspad_host}


def client(*nodes, identity=("kaspa-devnet", ANCHOR)):
    c = KaspadMultiClient([])
    c.kaspads = list(nodes)
    c.identity = lambda: identity
    return c


def used(c):
    return asyncio.run(c.request("x"))["node"]


@pytest.mark.parametrize("bad", [FakeNode("other-network", network="kaspa-mainnet"),
                                 FakeNode("other-chain", knows_anchor=False)])
def test_node_on_another_chain_is_skipped(bad):
    c = client(bad, FakeNode("good"))
    asyncio.run(c.initialize_all())
    assert used(c) == "good"


def test_no_node_on_the_indexed_chain_is_an_error_not_a_switch():
    c = client(FakeNode("other-chain", knows_anchor=False))
    asyncio.run(c.initialize_all())
    with pytest.raises(NoAvailableKaspadError):
        used(c)


def test_failover_rechecks_identity():
    first, second = FakeNode("first"), FakeNode("second", knows_anchor=False)
    c = client(first, second)
    asyncio.run(c.initialize_all())
    assert used(c) == "first"
    first.up = False  # first goes away; the only other node is on another chain
    asyncio.run(c.initialize_all())
    with pytest.raises(NoAvailableKaspadError):
        used(c)


def test_before_the_first_start_any_synced_node_is_used():
    c = client(FakeNode("any", network="whatever"), identity=None)
    asyncio.run(c.initialize_all())
    assert used(c) == "any"


def test_bootstrap_verifies_exact_genesis_on_selected_node():
    c = client(FakeNode("good"), identity=None)
    asyncio.run(c.initialize_all())
    assert asyncio.run(c.bootstrap_identity(ANCHOR)) == ("kaspa-devnet", ANCHOR, True)
    with pytest.raises(RuntimeError, match="cannot verify block"):
        asyncio.run(c.bootstrap_identity("bb" * 32))

"""
G7.3: an endpoint is used only after verification against the index identity (network, durable cursor anchor and
expected genesis) on initial connect, reconnect and failover, and a response only counts if the verified session
still answers afterwards. Lagging, pruned, unknown and wrong-chain endpoints are distinguished and never used.
"""
import asyncio

import pytest

from kaspad.KaspadMultiClient import KaspadMultiClient, NoAvailableKaspadError
from kaspad.KaspadThread import KaspadCommunicationError

ANCHOR, GENESIS, PRUNING = "aa" * 32, "00" * 32, "pp" * 32
TIP, SIDE_TIP = "ee" * 32, "ef" * 32  # the sink and another DAG tip
IDENTITY = ("kaspa-devnet", ANCHOR, 50)  # the durable cursor block and its DAA score


class FakeNode:
    def __init__(self, name, network="kaspa-devnet", blocks=(ANCHOR, GENESIS), daa=100, pruning_daa=0, up=True,
                 synced=True, genesis_parents=False):
        self.kaspad_host, self.kaspad_port = name, "1"
        self.network, self.blocks, self.daa, self.pruning_daa = network, set(blocks), daa, pruning_daa
        self.up, self.synced, self.p2p_id, self.genesis_parents = up, synced, None, genesis_parents
        self.node_id = name + "-1"
        self.during_request = None  # called while a data request is in flight
        self.is_utxo_indexed = self.is_synced = None

    async def ping(self):
        if not self.up:
            return False
        self.is_utxo_indexed, self.is_synced, self.p2p_id = True, self.synced, self.node_id
        return {"getInfoResponse": {"p2pId": self.node_id}}

    async def request(self, command, params=None, timeout=60, retry=0):
        if not self.up:
            raise KaspadCommunicationError("down")
        if command == "getBlockDagInfoRequest":
            return {"getBlockDagInfoResponse": {"networkName": self.network, "pruningPointHash": PRUNING,
                                                "virtualDaaScore": str(self.daa + 1), "tipHashes": [TIP, SIDE_TIP]}}
        if command == "getBlockRequest":
            h = params["hash"]
            if h == PRUNING:
                return {"getBlockResponse": {"block": {"header": {"daaScore": str(self.pruning_daa), "parents": [{}]},
                                                       "verboseData": {"hash": h}}}}
            if h in (TIP, SIDE_TIP):  # the sink has more blue work than the other tip, and a lower DAA score
                work, daa = ("ff", self.daa) if h == TIP else ("fe", self.daa + 5)
                return {"getBlockResponse": {"block": {"header": {"blueWork": work, "daaScore": str(daa), "parents": [{}]},
                                                       "verboseData": {"hash": h}}}}
            if h in self.blocks:
                return {"getBlockResponse": {"block": {"header": {"parents": [] if h == GENESIS and not self.genesis_parents else [{}]},
                                                       "verboseData": {"hash": h}}}}
            return {"getBlockResponse": {"error": {"message": "block not found"}}}
        if self.during_request:
            self.during_request(self)
        if not self.up:
            raise KaspadCommunicationError("lost during request")
        return {"node": self.kaspad_host}


def client(*nodes, identity=IDENTITY, genesis=GENESIS, stored=()):
    c = KaspadMultiClient([])
    c.stored_block = lambda block_hash: block_hash in stored
    c.kaspads = list(nodes)
    c.identity = lambda: identity
    c.expected_genesis = genesis
    asyncio.run(c.initialize_all())
    return c


def used(c):
    return asyncio.run(c.request("x"))["node"]


def unusable(c, status):
    with pytest.raises(NoAvailableKaspadError):
        used(c)
    assert c.status == status


def test_correct_chain_complete_range_is_used():
    c = client(FakeNode("good"))
    assert (used(c), c.status) == ("good", "")


def test_correct_chain_insufficient_range_is_history_unavailable():
    unusable(client(FakeNode("pruned", blocks=(GENESIS,), pruning_daa=80)), "history_unavailable")


def test_pruned_node_without_genesis_is_identified_by_an_indexed_pruning_point():
    """A node synced from a pruning point may not serve genesis: that alone is not a wrong chain."""
    assert used(client(FakeNode("no-genesis", blocks=(ANCHOR,)))) == "no-genesis"  # the anchor proves the chain
    pruned = dict(blocks=(), pruning_daa=80)
    unusable(client(FakeNode("pruned", **pruned), stored=(PRUNING,)), "history_unavailable")
    unusable(client(FakeNode("pruned", **pruned)), "unknown_identity")  # nothing ties it to the indexed chain


def test_correct_chain_behind_cursor_is_lagging_not_a_new_start():
    unusable(client(FakeNode("behind", blocks=(GENESIS,), daa=40)), "lagging")
    unusable(client(FakeNode("not-synced", synced=False)), "lagging")


@pytest.mark.parametrize("bad", [dict(network="kaspa-mainnet"), dict(genesis_parents=True)],
                         ids=["other-network", "other-genesis"])
def test_wrong_genesis_or_network_fails_closed(bad):
    unusable(client(FakeNode("bad", **bad)), "wrong_chain")
    assert used(client(FakeNode("bad", **bad), FakeNode("good"))) == "good"


def test_same_chain_without_the_anchor_is_transient_not_another_chain(caplog):
    """
    The node serves the expected genesis and keeps history past the anchor, its DAA score is at or past the anchor's,
    but the anchor has not reached it (propagation, or a parallel block of its own). That proves no other chain: it
    is lagging, never used and never named as refused, and it is used once it has the anchor.
    """
    node = FakeNode("parallel", blocks=(GENESIS,), daa=100, pruning_daa=0)
    c = client(node)
    unusable(c, "lagging")
    assert node.state == "lagging"
    assert not [r for r in caplog.records if r.getMessage().startswith("Refusing kaspad")]
    node.blocks.add(ANCHOR)  # it caught up: the next request reclassifies and uses it
    assert (used(c), node.state, c.status) == ("parallel", "ok", "")


def test_same_chain_proof_through_an_indexed_pruning_point_and_fail_closed_without_it():
    # genesis not served, so only an indexed pruning point ties the node to the chain
    unusable(client(FakeNode("no-genesis", blocks=(), pruning_daa=0), stored=(PRUNING,)), "lagging")
    unusable(client(FakeNode("no-genesis", blocks=(), pruning_daa=0)), "unknown_identity")


def test_a_transient_primary_is_used_again_after_failover_once_it_has_the_anchor():
    primary, secondary = FakeNode("primary", blocks=(GENESIS,)), FakeNode("secondary")
    c = client(primary, secondary)
    assert (primary.state, used(c)) == ("lagging", "secondary")
    primary.blocks.add(ANCHOR)
    secondary.up = False  # the next failover pass reclassifies the primary
    assert used(c) == "primary"


def test_a_wrong_chain_endpoint_is_named_once_while_it_stays_refused(caplog):
    c = client(FakeNode("other", network="kaspa-othernet"), FakeNode("good"))
    for _ in range(3):  # reconnect and failover passes classify it again
        asyncio.run(c.initialize_all())
    assert used(c) == "good"
    refusals = [r.getMessage() for r in caplog.records if r.getMessage().startswith("Refusing kaspad")]
    assert refusals == ["Refusing kaspad other:1: not on the indexed chain (index network kaspa-devnet); it is not used"]


def test_unknown_or_partial_identity_fails_closed():
    unusable(client(FakeNode("no-network", network="")), "unknown_identity")
    # the anchor is unknown and its DAA score is not stored: lag, pruning and a wrong chain cannot be told apart
    unusable(client(FakeNode("unknown", blocks=(GENESIS,)), identity=("kaspa-devnet", ANCHOR, None)),
             "unknown_identity")


def test_identity_change_after_reconnect_discards_the_response():
    node = FakeNode("swapped")
    c = client(node)

    def replace(n):  # another node, on another chain, now answers at the same address
        n.node_id, n.network = "swapped-2", "kaspa-mainnet"
    node.during_request = replace
    unusable(c, "wrong_chain")


def test_restart_on_the_same_chain_is_reverified_and_used():
    node = FakeNode("restarted")
    c = client(node)

    def restart(n):
        n.node_id, n.during_request = "restarted-2", None
    node.during_request = restart
    assert used(c) == "restarted"
    assert node.state == "ok" and node.p2p_id == "restarted-2"


def test_primary_fails_and_secondary_is_valid():
    primary, secondary = FakeNode("primary"), FakeNode("secondary")
    c = client(primary, secondary)
    assert used(c) == "primary"
    primary.up = False
    assert used(c) == "secondary"


def test_both_endpoints_unavailable():
    primary, secondary = FakeNode("primary"), FakeNode("secondary")
    c = client(primary, secondary)
    primary.up = secondary.up = False
    unusable(c, "unavailable")


def test_secondary_on_a_different_chain_is_not_a_failover():
    primary, secondary = FakeNode("primary"), FakeNode("secondary", genesis_parents=True)
    c = client(primary, secondary)
    primary.up = False
    unusable(c, "wrong_chain")


def test_source_lost_while_a_batch_is_in_flight():
    primary, secondary = FakeNode("primary"), FakeNode("secondary", blocks=(GENESIS,), daa=40)
    c = client(primary, secondary)
    primary.during_request = lambda n: setattr(n, "up", False)
    unusable(c, "lagging")  # the only remaining endpoint is behind the cursor; nothing is answered


def test_before_the_first_start_any_synced_node_is_used():
    c = client(FakeNode("any", network="whatever"), identity=None)
    assert used(c) == "any"


def test_bootstrap_verifies_exact_genesis_and_uses_the_real_sink_daa_not_virtual_daa():
    node = FakeNode("good")
    c = client(node, identity=None)
    dag = asyncio.run(node.request("getBlockDagInfoRequest"))["getBlockDagInfoResponse"]
    assert int(dag["virtualDaaScore"]) == 101
    sink = asyncio.run(node.request("getBlockRequest", {"hash": TIP}))["getBlockResponse"]["block"]
    assert int(sink["header"]["daaScore"]) == 100
    assert asyncio.run(c.bootstrap_identity(GENESIS)) == ("kaspa-devnet", PRUNING, False, 100)
    with pytest.raises(RuntimeError, match="cannot verify block"):
        asyncio.run(c.bootstrap_identity("bb" * 32))

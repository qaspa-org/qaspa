"""
G7.3: an endpoint is used only after verification against the index identity (network, durable cursor anchor and
expected genesis) on initial connect, reconnect and failover, and a response only counts if it was read on a stream
whose peer is the verified session. Lagging, pruned, unknown and wrong-chain endpoints are distinguished and never used.
"""
import asyncio
import contextlib

import pytest

from kaspad.KaspadMultiClient import KaspadMultiClient, NoAvailableKaspadError, SessionChanged
from kaspad.KaspadThread import KaspadCommunicationError

ANCHOR, GENESIS, PRUNING = "aa" * 32, "00" * 32, "pp" * 32
TIP, SIDE_TIP = "ee" * 32, "ef" * 32  # the sink and another DAG tip
IDENTITY = ("kaspa-devnet", ANCHOR, 50)  # the durable cursor block and its DAA score


class FakeStream:
    """
    One MessageStream to an in-memory endpoint (ping/request/node_id/up). Like a real one it is served by the peer it
    was opened to: once another peer answers at the address (node_id changed) or the endpoint is down, the stream is
    broken and every request on it fails; it never silently continues on the new peer.
    """

    def __init__(self, endpoint):
        self.endpoint, self.peer = endpoint, endpoint.node_id

    def _check(self, command):
        if not self.endpoint.up or self.endpoint.node_id != self.peer:
            raise KaspadCommunicationError(f"{command}: stream ended")

    async def request(self, command, params=None):
        self._check(command)
        e = self.endpoint
        if command == "getInfoRequest":
            if not await e.ping():
                raise KaspadCommunicationError(f"{command}: stream ended")
            response = {"getInfoResponse": {"p2pId": e.p2p_id, "isSynced": e.is_synced,
                                            "isUtxoIndexed": e.is_utxo_indexed}}
        else:
            response = await e.request(command, params)
        self._check(command)  # replaced while answering: that connection died with the old peer
        return response


@contextlib.asynccontextmanager
async def fake_stream(endpoint, timeout=60):
    yield FakeStream(endpoint)


class FakeNode:
    def __init__(self, name, network="kaspa-devnet", blocks=(ANCHOR, GENESIS), daa=100, pruning_daa=0, up=True,
                 synced=True, genesis_parents=False):
        self.kaspad_host, self.kaspad_port = name, "1"
        self.network, self.blocks, self.daa, self.pruning_daa = network, set(blocks), daa, pruning_daa
        self.up, self.synced, self.p2p_id, self.genesis_parents = up, synced, None, genesis_parents
        self.node_id = name + "-1"
        self.during_request = None  # called while a data request is in flight
        self.is_utxo_indexed = self.is_synced = None

    def stream(self, timeout=60):
        return fake_stream(self, timeout)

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


def test_the_endpoint_in_use_is_logged_once_per_change(caplog):
    """The integrated recovery check proves which source served the index from these lines (not from startup)."""
    caplog.set_level("INFO", logger="kaspad.KaspadMultiClient")
    primary, secondary = FakeNode("primary"), FakeNode("secondary")
    c = client(primary, secondary)
    assert [used(c), used(c)] == ["primary", "primary"]
    primary.up = False
    assert used(c) == "secondary"
    using = [r.getMessage() for r in caplog.records if r.getMessage().startswith("Using kaspad ")]
    assert [m.split(" (")[0] for m in using] == ["Using kaspad primary:1", "Using kaspad secondary:1"]
    assert "session primary-1" in using[0] and "session secondary-1" in using[1]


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


class GatedNode(FakeNode):
    """A FakeNode whose DAG-info answer can be held (a classification in progress) and whose data request can run
    a coroutine while it is in flight."""

    def __init__(self, *args, **kwargs):
        super().__init__(*args, **kwargs)
        self.dag_gate, self.while_in_flight = None, None

    async def request(self, command, params=None, timeout=60, retry=0):
        if command == "getBlockDagInfoRequest" and self.dag_gate is not None:
            await self.dag_gate.wait()
        if command == "x" and self.while_in_flight is not None:
            hook, self.while_in_flight = self.while_in_flight, None
            await hook()
        return await super().request(command, params, timeout, retry)


def test_an_overlapping_reclassification_cannot_bless_a_response_of_a_replaced_node():
    """
    Regression: _classify stored the new node's P2P id as the shared session before verifying it, and request()
    compared the finishing ping with that shared value. A reclassification that had only pinged the replacement
    (another chain at the same address) made the request's check pass, and its response was returned.
    """
    node = GatedNode("primary")
    c = client(node)
    reclassifications = []

    async def replaced_while_a_reclassification_starts():
        node.node_id, node.network = "primary-2", "kaspa-mainnet"
        node.dag_gate = asyncio.Event()
        reclassifications.append(asyncio.create_task(c.initialize_all()))
        for _ in range(5):
            await asyncio.sleep(0)  # it has pinged the replacement and waits for its DAG info

    async def run():
        node.while_in_flight = replaced_while_a_reclassification_starts
        request = asyncio.create_task(c.request("x"))
        for _ in range(20):
            await asyncio.sleep(0)
        node.dag_gate.set()
        return await asyncio.gather(request, *reclassifications, return_exceptions=True)

    answer = asyncio.run(run())[0]
    assert isinstance(answer, NoAvailableKaspadError), answer
    assert (c.status, node.state, node.session) == ("wrong_chain", "wrong_chain", "primary-2")


def test_an_older_classification_never_overwrites_a_newer_one():
    node = GatedNode("primary")
    c = client(node)
    generation = node.generation

    async def run():
        gate = node.dag_gate = asyncio.Event()
        older = asyncio.create_task(c.initialize_all())  # pinged "primary", waits
        for _ in range(5):
            await asyncio.sleep(0)
        node.node_id, node.network, node.dag_gate = "primary-2", "kaspa-mainnet", None
        await c.initialize_all()  # the replacement is classified and published first
        node.node_id, node.network = "primary", "kaspa-devnet"
        gate.set()
        await older  # ... then the older pass finishes: it must not publish over the newer one
    asyncio.run(run())
    assert (node.state, node.session, c.status) == ("wrong_chain", "primary-2", "wrong_chain")
    assert node.generation > generation


class SwappedDuringBootstrap(FakeNode):
    """After its first DAG-info answer, another node (another network, a later sink) answers at the same address."""

    def __init__(self, *args, swaps=1, **kwargs):
        super().__init__(*args, **kwargs)
        self.dag_requests, self.swaps = 0, swaps

    async def request(self, command, params=None, timeout=60, retry=0):
        response = await super().request(command, params, timeout, retry)
        if command == "getBlockDagInfoRequest":
            self.dag_requests += 1
            if self.swaps:
                self.swaps -= 1
                self.node_id, self.network, self.daa = f"{self.node_id}+", "kaspa-devnet-2", 200
        return response


def test_bootstrap_metadata_comes_from_one_verified_session():
    """
    Regression: Genesis proof, pruning anchor and sink DAA were read by direct endpoint calls with no session check,
    so a node replaced during the collection bound the index to a mixture (network and start of the first node, sink
    of the second). Any change discards the reads and the bootstrap starts again on the verified replacement.
    """
    node = SwappedDuringBootstrap("good")
    c = client(node, identity=None)
    assert asyncio.run(c.bootstrap_identity(GENESIS)) == ("kaspa-devnet-2", PRUNING, False, 200)
    assert node.dag_requests == 2 and node.session == "good-1+"


def test_bootstrap_fails_closed_while_the_endpoint_keeps_changing():
    node = SwappedDuringBootstrap("flapping", swaps=10)
    c = client(node, identity=None)
    with pytest.raises(NoAvailableKaspadError):
        asyncio.run(c.bootstrap_identity(GENESIS))


@pytest.mark.parametrize("replacement_synced", [True, False])
def test_overlapping_stream_classifications_publish_only_their_own_peer(replacement_synced):
    """Two live streams at one address may answer from different peers (e.g. a proxy).
    A pending classification must not overwrite the peer or readiness of another.
    """

    class PausedPeer(FakeNode):
        def __init__(self, *args, **kwargs):
            super().__init__(*args, **kwargs)
            self.entered, self.release = asyncio.Event(), asyncio.Event()

        async def request(self, command, params=None, timeout=60, retry=0):
            if command == "getBlockDagInfoRequest":
                self.entered.set()
                await self.release.wait()
            return await super().request(command, params, timeout, retry)

    async def run():
        a = PausedPeer("verified")
        b = PausedPeer("unverified", blocks=(), synced=replacement_synced)
        endpoint = FakeNode("routed")
        routes = iter((a, b))
        endpoint.stream = lambda timeout=60: next(routes).stream(timeout)
        c = KaspadMultiClient([])
        c.kaspads = [endpoint]
        c.identity = lambda: IDENTITY
        c.expected_genesis = GENESIS

        older = asyncio.create_task(c.initialize_all())
        newer = None
        try:
            await asyncio.wait_for(a.entered.wait(), 5)
            newer = asyncio.create_task(c.initialize_all())
            await asyncio.wait_for(b.entered.wait(), 5)
            a.release.set()
            await asyncio.wait_for(older, 5)
            # B has answered getInfo but has not proved the durable anchor.
            assert c.status == ""
            assert (endpoint.state, endpoint.session) == ("ok", a.node_id)
            assert (endpoint.p2p_id, endpoint.is_synced, endpoint.is_utxo_indexed) == (a.node_id, True, True)
            async with b.stream() as stream:
                with pytest.raises(SessionChanged):
                    await c._check_peer(stream.request, c._verified()[1])
            b.release.set()
            await asyncio.wait_for(newer, 5)
            assert (endpoint.state, endpoint.session) == ("unknown_identity", b.node_id)
        finally:
            a.release.set()
            b.release.set()
            await asyncio.gather(older, *([newer] if newer is not None else []), return_exceptions=True)

    asyncio.run(run())


def test_a_failed_attempt_moves_to_another_verified_endpoint():
    """
    Regression: classification streams of the first address reach peer A (verified), its operation streams reach
    peer B. The peer check refuses B, but reclassification marks the address ok again, so every retry chose it and the
    operation failed without trying the healthy second endpoint. A retry now prefers an untried verified endpoint.
    """
    a, b = FakeNode("peer-a"), FakeNode("peer-b")
    split = FakeNode("split")
    # _classify opens k.stream() (no timeout); _operation opens k.stream(timeout=...)
    split.stream = lambda timeout=None: (a if timeout is None else b).stream(timeout or 60)
    secondary = FakeNode("secondary")
    c = client(split, secondary)
    assert split.state == "ok"
    assert used(c) == "secondary"
    assert split.state == "ok"  # still verified: a later operation may try it first again


class RejectingNode(FakeNode):
    """Verified like any other endpoint, but answers getBlocks with an error response (e.g. pruned low-hash data)."""

    async def request(self, command, params=None, timeout=60, retry=0):
        if command == "getBlocksRequest":
            self.rejected = getattr(self, "rejected", 0) + 1
            return {"getBlocksResponse": {"error": {"message": "cannot serve lowHash"}, "blockHashes": []}}
        return await super().request(command, params, timeout, retry)


def test_a_getblocks_error_response_moves_to_another_verified_endpoint():
    """
    Regression: a verified endpoint that rejects getBlocks at the durable cursor returned the error as a successful
    RPC; the raw loop failed, the follower reconnected and the next operation chose the same endpoint again, forever,
    while a second verified endpoint could serve the page. An error response is now a failed attempt.
    """
    first, second = RejectingNode("rejecting"), FakeNode("serving")
    c = client(first, second)
    assert (first.state, second.state) == ("ok", "ok")
    assert asyncio.run(c.request("getBlocksRequest", {"lowHash": ANCHOR}))["node"] == "serving"
    assert first.rejected == 1


def test_getblocks_rejected_by_every_endpoint_fails_closed_with_the_node_error():
    c = client(RejectingNode("only"))
    with pytest.raises(NoAvailableKaspadError, match="cannot serve lowHash"):
        asyncio.run(c.request("getBlocksRequest", {"lowHash": ANCHOR}))


def test_other_error_responses_are_still_returned_to_the_caller():
    """Only getBlocks and the selected-chain delta fail over on an error response."""
    class MempoolError(FakeNode):
        async def request(self, command, params=None, timeout=60, retry=0):
            if command == "getMempoolEntriesRequest":
                return {"getMempoolEntriesResponse": {"error": {"message": "x"}}}
            return await super().request(command, params, timeout, retry)
    c = client(MempoolError("one"), FakeNode("two"))
    response = asyncio.run(c.request("getMempoolEntriesRequest", {}))
    assert response["getMempoolEntriesResponse"]["error"] == {"message": "x"}


VSPC = "getVirtualSelectedParentChainFromBlockRequest"


class VspcErrorNode(FakeNode):
    """Verified like any other endpoint, but answers the selected-chain delta with an error response."""

    def __init__(self, *args, message="consensus is currently in a transitional ibd state", **kwargs):
        super().__init__(*args, **kwargs)
        self.message, self.rejected = message, 0

    async def request(self, command, params=None, timeout=60, retry=0):
        if command == VSPC:
            self.rejected += 1
            return {"getVirtualSelectedParentChainFromBlockResponse": {"error": {"message": self.message}}}
        return await super().request(command, params, timeout, retry)


def test_a_source_local_acceptance_error_moves_to_another_verified_endpoint():
    """
    Review P2: a verified node in a transitional IBD state answers the selected-chain delta with
    ConsensusInTransitionalIbdState (rpc/service/src/service.rs). Before, the error went back to the acceptance pass,
    whose next poll chose the same node first again, while another verified endpoint could serve the delta.
    """
    first, second = VspcErrorNode("ibd"), FakeNode("serving")
    c = client(first, second)
    assert asyncio.run(c.request(VSPC, {"startHash": ANCHOR}))["node"] == "serving"
    assert first.rejected == 1 and (first.state, second.state) == ("ok", "ok")


def test_an_acceptance_error_on_every_endpoint_fails_closed_never_as_empty_success():
    c = client(VspcErrorNode("a"), VspcErrorNode("b"))
    with pytest.raises(NoAvailableKaspadError, match="transitional ibd state"):
        asyncio.run(c.request(VSPC, {"startHash": ANCHOR}))
    assert [k.rejected for k in c.kaspads] == [2, 1]  # bounded: ATTEMPTS, untried endpoint first


def test_an_invalid_acceptance_request_is_returned_not_failed_over():
    """Every node answers a malformed request the same way: the caller records the error, nothing fails over."""
    first, second = VspcErrorNode("a", message="Hex parsing error: Odd number of digits"), FakeNode("b")
    c = client(first, second)
    response = asyncio.run(c.request(VSPC, {"startHash": "0"}))
    assert response[VSPC.replace("Request", "Response")]["error"]["message"].startswith("Hex parsing error")
    assert first.rejected == 1


class BodylessNode(FakeNode):
    """Verified like any other endpoint, but serves getBlocks successfully without a block body it does not store."""

    async def request(self, command, params=None, timeout=60, retry=0):
        if command == "getBlocksRequest":
            self.served = getattr(self, "served", 0) + 1
            return {"getBlocksResponse": {"node": self.kaspad_host, "complete": False}}
        return await super().request(command, params, timeout, retry)


def complete(response):
    return response.get("getBlocksResponse", {}).get("complete", True)


def test_a_verified_response_missing_required_data_moves_to_another_verified_endpoint():
    """
    Regression: a successful response is accepted from the first verified endpoint even when the caller finds a
    required block body missing; only an error moved an operation elsewhere. Now the same bounded operation asks
    another verified endpoint, and returns the complete response.
    """
    first, second = BodylessNode("pruned"), FakeNode("archive")
    c = client(first, second)
    response = asyncio.run(c.request("getBlocksRequest", {"lowHash": ANCHOR}, complete=complete))
    assert response["node"] == "archive"
    assert first.served == 1 and (first.state, second.state) == ("ok", "ok")  # still verified, not refused


def test_when_no_verified_endpoint_serves_it_complete_the_first_verified_response_is_returned():
    """
    Every verified endpoint is asked once (no repeat of an endpoint already asked); the first incomplete answer, which
    named what is missing, goes back to the caller, which records the gap.
    """
    first, second = BodylessNode("a"), BodylessNode("b")
    c = client(first, second)
    response = asyncio.run(c.request("getBlocksRequest", {"lowHash": ANCHOR}, complete=complete))
    assert response["getBlocksResponse"] == {"node": "a", "complete": False}
    assert (first.served, second.served) == (1, 1)
    alone = client(BodylessNode("only"))
    assert asyncio.run(alone.request("getBlocksRequest", {}, complete=complete))["getBlocksResponse"]["node"] == "only"
    assert alone.kaspads[0].served == 1


def test_a_served_cursor_header_does_not_admit_a_source_whose_sink_is_behind():
    """
    Review P1 4915605673: a node in header-first IBD serves the cursor header (and may report isSynced) while its
    processed selected sink is still behind the cursor. It was classified ok on the header alone; its selected-chain
    delta could then remove applied blocks for a shorter competing prefix. Identity is still proven (not wrong_chain
    or unknown); it is lagging until its sink reaches the cursor.
    """
    behind, current = FakeNode("behind", daa=10), FakeNode("current")  # both serve ANCHOR; anchor DAA 50
    c = client(behind, current)
    assert (behind.state, current.state) == ("lagging", "ok")
    assert asyncio.run(c.request(VSPC, {"startHash": ANCHOR}))["node"] == "current"
    alone = client(FakeNode("behind", daa=10))
    unusable(alone, "lagging")


def test_acceptance_rechecks_the_sink_on_its_own_stream_at_request_time():
    """A source admitted earlier whose sink has fallen behind the cursor (restart into IBD) is not asked."""
    first, second = FakeNode("first"), FakeNode("second")
    c = client(first, second)
    assert (first.state, second.state) == ("ok", "ok")
    first.daa = 10  # e.g. restarted into header-first IBD at the same address and session
    asked = []
    first.during_request = lambda n: asked.append(n.kaspad_host)
    assert asyncio.run(c.request(VSPC, {"startHash": ANCHOR}))["node"] == "second"
    assert asked == [] and first.state == "lagging"
    assert used(c) == "second"  # other operations also skip it until it catches up
    first.daa = 100
    asyncio.run(c.initialize_all())
    assert used(c) == "first"

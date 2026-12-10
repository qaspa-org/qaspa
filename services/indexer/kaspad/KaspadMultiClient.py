# encoding: utf-8
import asyncio
import logging

from kaspad.KaspadClient import KaspadClient
# pipenv run python -m grpc_tools.protoc -I./protos --python_out=. --grpc_python_out=. ./protos/rpc.proto ./protos/messages.proto ./protos/p2p.proto
from kaspad.KaspadThread import KaspadCommunicationError


_logger = logging.getLogger(__name__)


class NoAvailableKaspadError(Exception):
    """Raised when no synced kaspad is available."""
    pass


class SessionChanged(Exception):
    """The verified session an operation was bound to was replaced or invalidated before it finished."""


def _p2p_id(info):
    return ((info or {}).get("getInfoResponse") or {}).get("p2pId")


class KaspadMultiClient(object):
    """
    Uses only endpoints verified against the index's identity. Each endpoint is classified on every
    initialize_all (start, reconnect, failover): ok, unavailable, unknown_identity, wrong_chain, lagging or
    history_unavailable. The node's P2P id taken at verification is the session. A classification publishes its state
    and session together, and only when it is complete (an overlapping, older classification never overwrites a
    newer one); any change of either bumps the endpoint's generation. An operation (a request, or the whole bootstrap
    read) captures one verified (endpoint, session, generation) and each response counts only if that same session
    still answers afterwards and nothing was published for the endpoint in between; otherwise it is discarded and the
    operation is retried on a freshly verified session.
    """

    def __init__(self, hosts: list[str]):
        self.kaspads = [KaspadClient(*h.split(":")) for h in hosts]
        # identity() -> None before the first start, else (network name, anchor hash, anchor DAA score or None): the
        # anchor is the durable cursor (or history start) the next request continues from.
        self.identity = lambda: None
        self.expected_genesis = ""
        self.stored_block = lambda block_hash: False  # is this block in the index (same chain up to it)?
        self.status = "unavailable"  # "" when an endpoint is usable, else the best reason none is
        self._classifications = 0  # sequence of initialize_all passes; a pass publishes only over older ones

    def __get_kaspad(self):
        for k in self.kaspads:
            if getattr(k, "state", None) == "ok":
                return k
        raise NoAvailableKaspadError(f"No verified kaspad on the indexed chain available ({self.status})")

    def _verified(self):
        """The (endpoint, session, generation) an operation binds to: a published, verified session."""
        k = self.__get_kaspad()
        return k, k.session, k.generation

    async def initialize_all(self):
        self._classifications += 1
        seq = self._classifications
        identity = self.identity()
        results = await asyncio.gather(*[self._classify(k, identity) for k in self.kaspads])
        states = [state for state, _ in results]
        for k, (state, session) in zip(self.kaspads, results):
            if getattr(k, "classified", 0) > seq:
                continue  # a newer pass already published this endpoint
            # A wrong-chain endpoint stays excluded; say so once per endpoint, naming it, until it changes
            if state == "wrong_chain" and getattr(k, "state", None) != "wrong_chain":
                _logger.error("Refusing kaspad %s:%s: not on the indexed chain (index network %s); it is not used",
                              k.kaspad_host, k.kaspad_port, identity[0] if identity else "unbound")
            # state and session are published together, after the classification is complete
            if (state, session) != (getattr(k, "state", None), getattr(k, "session", None)):
                k.generation = getattr(k, "generation", 0) + 1
            k.state, k.session, k.classified = state, session, seq
        states = [k.state for k in self.kaspads]
        # report the most specific reason: a wrong chain outranks lag, lag outranks an outage
        self.status = "" if "ok" in states else next(
            (r for r in ("wrong_chain", "unknown_identity", "history_unavailable", "lagging") if r in states),
            "unavailable")
        if self.status:
            _logger.error("No usable kaspad: %s", dict(zip((f"{k.kaspad_host}:{k.kaspad_port}" for k in self.kaspads),
                                                         states)))

    async def _classify(self, k, identity):
        """(state, session): the state of the session that answered the first ping, verified on that same session."""
        info = await k.ping()
        if not info:
            k.is_synced = k.is_utxo_indexed = False
            return "unavailable", None
        session = _p2p_id(info)
        state = await self._classify_session(k, identity)
        if state == "ok" and _p2p_id(await k.ping()) != session:
            return "unavailable", None  # replaced while it was being verified: verify again on the next pass
        return state, session

    async def _classify_session(self, k, identity):
        if identity is None:  # bootstrap: bootstrap_identity verifies the selected node
            return "ok" if k.is_synced and k.is_utxo_indexed else "lagging"
        network, anchor, anchor_daa = identity
        try:
            dag = (await k.request("getBlockDagInfoRequest", {}))["getBlockDagInfoResponse"]
            if dag.get("error") or not dag.get("networkName"):
                return "unknown_identity"
            if dag["networkName"] != network:
                return "wrong_chain"
            # Genesis is a pruning-proof header that a node synced from a pruning point may not serve (node source:
            # pruning_processor/processor.rs keeps proof headers only with a valid status; get_block needs one), so an
            # unserved genesis proves nothing; a served block with parents under that hash is another chain.
            genesis = await self._block_or_none(k.request, self.expected_genesis) if self.expected_genesis else None
            if genesis is not None and genesis["header"].get("parents"):
                return "wrong_chain"
            if await self._block_or_none(k.request, anchor) is not None:  # a block hash commits to its whole past
                return "ok" if k.is_synced and k.is_utxo_indexed else "lagging"
            if anchor_daa is None:
                return "unknown_identity"
            if int(dag.get("virtualDaaScore") or 0) < anchor_daa:
                return "lagging"  # never used: its tip must not replace the verified cursor
            pruning = await self._block_or_none(k.request, dag.get("pruningPointHash"))
            if pruning is None:
                return "unknown_identity"
            # Same chain: it serves the expected genesis as a parentless block, or its pruning point is a block we
            # indexed. A missing anchor is not evidence of another chain: the anchor may not have reached this node
            # yet (propagation, a parallel block of its own), so a DAA score at or past the anchor's proves nothing.
            same_chain = genesis is not None or self.stored_block(dag["pruningPointHash"])
            if int(pruning["header"]["daaScore"]) <= anchor_daa:
                # it keeps history back past the anchor but does not have it yet: never used until it does, and
                # reclassified on every pass, so it is used again once it has the anchor
                return "lagging" if same_chain else "unknown_identity"
            # pruned past the anchor
            return "history_unavailable" if same_chain else "unknown_identity"
        except Exception:
            return "unavailable"

    @classmethod
    async def _block_or_none(cls, request, block_hash):
        try:
            return await cls._require_block(request, block_hash)
        except RuntimeError:
            return None

    @staticmethod
    async def _require_block(request, block_hash):
        response = (await request("getBlockRequest",
                                  {"hash": block_hash, "includeTransactions": False}))["getBlockResponse"]
        block = response.get("block") or {}
        if (response.get("error") or not isinstance(block.get("header"), dict)
                or block.get("verboseData", {}).get("hash") != block_hash):
            raise RuntimeError(f"Node cannot verify block {block_hash}")
        return block

    @classmethod
    async def _verify_genesis(cls, request, expected_genesis):
        if expected_genesis:
            try:
                block = await cls._require_block(request, expected_genesis)
                if block["header"].get("parents"):
                    raise RuntimeError("Expected genesis is not a parentless block")
            except RuntimeError as exc:
                raise RuntimeError(f"kaspad is not on the expected chain: {exc}") from exc
            _logger.info("Node has the expected genesis %s.", expected_genesis)

    async def bootstrap_identity(self, expected_genesis):
        """
        Read bootstrap metadata from one verified session, not a mixture of failover responses or of nodes that
        answered behind the same address: every response is bound to the session verified before the first one, and
        any change discards everything read so far and starts again on a freshly verified session.
        """
        for _ in range(3):
            k, session, generation = self._verified()

            async def request(command, params=None):
                return await self._bound_request(k, session, generation, command, params)
            try:
                return await self._bootstrap_from(request, expected_genesis)
            except SessionChanged:
                _logger.warning("kaspad %s:%s changed during bootstrap; reverifying", k.kaspad_host, k.kaspad_port)
            except KaspadCommunicationError:
                pass
            await self.initialize_all()
        raise NoAvailableKaspadError(f"No stable verified kaspad for bootstrap ({self.status or 'session_changed'})")

    @classmethod
    async def _bootstrap_from(cls, request, expected_genesis):
        await cls._verify_genesis(request, expected_genesis)
        dag = (await request("getBlockDagInfoRequest", {}))["getBlockDagInfoResponse"]
        network, start = dag.get("networkName"), dag.get("pruningPointHash")
        if dag.get("error") or not network or not start:
            raise RuntimeError("Node cannot establish initial index identity")
        block = await cls._require_block(request, start)
        from_genesis = not block["header"].get("parents")
        if expected_genesis and from_genesis and start != expected_genesis:
            raise RuntimeError("Initial history belongs to another genesis")
        # The backfill target is observed together with the identity, on the same endpoint. It is the sink's DAA
        # score: the acceptance cursor stops at the sink, whose score is below the virtual's, so a virtual-score target
        # is never reached while no new block arrives. The sink is the tip with the most blue work (hash breaks ties).
        tips = [await cls._require_block(request, t) for t in dag.get("tipHashes") or []]
        if not tips:
            raise RuntimeError("Node reports no DAG tips")
        sink = max(tips, key=lambda b: (int(b["header"].get("blueWork") or "0", 16), b["verboseData"]["hash"]))
        return network, start, from_genesis, int(sink["header"].get("daaScore") or 0)

    async def _bound_request(self, k, session, generation, command, params=None, timeout=60, retry=0):
        """
        A response of the captured verified session: the same session answers after it, and no classification
        published another state or session for the endpoint meanwhile (also when the transport reconnected during
        its retries). Otherwise SessionChanged, and the response is discarded.
        """
        response = await k.request(command, params, timeout=timeout, retry=retry)
        answering = _p2p_id(await k.ping())
        if answering != session or getattr(k, "generation", None) != generation or k.state != "ok":
            raise SessionChanged(f"{command}: session {session} -> {answering}")
        return response

    async def request(self, command, params=None, timeout=60):
        """Answer from one verified session that is unchanged after the response; else reverify, fail over."""
        if self.status:
            # No endpoint was usable at the last pass. Lagging, unknown and unavailable states are transient:
            # reclassify before refusing, so an endpoint that has caught up is verified and used again.
            await self.initialize_all()
        for retry in (1, 3):
            k, session, generation = self._verified()
            try:
                return await self._bound_request(k, session, generation, command, params, timeout=timeout,
                                                 retry=retry)
            except SessionChanged:
                _logger.warning("kaspad %s:%s changed during %s; reverifying", k.kaspad_host, k.kaspad_port, command)
            except KaspadCommunicationError:
                pass
            await self.initialize_all()
        raise NoAvailableKaspadError(f"No stable verified kaspad ({self.status or 'session_changed'})")

    async def notify(self, command, params, callback):
        return await self.__get_kaspad().notify(command, params, callback)

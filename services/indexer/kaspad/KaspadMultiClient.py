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
    """The peer on an operation's stream is not the verified session, or the session was invalidated meanwhile."""


class SourceBehind(SessionChanged):
    """At request time the verified peer's processed selected sink is below the durable cursor: not eligible now."""


class ErrorResponse(Exception):
    """A verified endpoint answered a request that another verified endpoint may serve with an error response."""


# Requests whose error response counts as a failed attempt, so the next attempt prefers another verified endpoint: a
# getBlocks page one verified node rejects (e.g. it pruned the GHOSTDAG data of the low hash) may be served by another,
# and so may a selected-chain delta one node refuses for a source-local reason (ConsensusInTransitionalIbdState while
# its sink lacks a body, rpc/service/src/service.rs get_virtual_chain_from_block_call, or a start hash it lacks).
FAILOVER_ON_ERROR = frozenset({"getBlocksRequest", "getVirtualSelectedParentChainFromBlockRequest"})
# RpcError messages (rpc/core/src/error.rs) that describe the request itself: every node answers it the same way, so it
# is returned to the caller (which records it as an error, never as an empty success) instead of failing over
INVALID_REQUEST_ERRORS = ("Not implemented", "Hex parsing error", "Integer parsing error", "Missing required field",
                          "Wrong rpc api version format", "Feature not supported",
                          "Primitive to enum conversion error")

# Requests answered from the node's own processed selected sink, relative to the durable cursor: a source whose sink
# is behind the cursor could return removals and a shorter competing prefix (a monetary rewind) although it serves the
# cursor header. Their source must be at or past the cursor on the operation's own stream, at request time.
POSITIONED = frozenset({"getVirtualSelectedParentChainFromBlockRequest"})

# bounded attempts of one verified operation, each on a new stream, with a growing pause between them
ATTEMPTS = 3
RETRY_BACKOFF_SECONDS = 0.3


def _info(info):
    return (info or {}).get("getInfoResponse") or {}


class KaspadMultiClient(object):
    """
    Uses only endpoints verified against the index's identity. Each endpoint is classified on every
    initialize_all (start, reconnect, failover): ok, unavailable, unknown_identity, wrong_chain, lagging or
    history_unavailable. A classification runs on one MessageStream: the node serves a stream from one connection, so
    the P2P id it reports there is the peer that answered every identity query, and that P2P id is the session. It
    publishes state and session together, only when complete (an older pass never overwrites a newer one); any change
    bumps the endpoint's generation.

    Every operation (a request, or the whole bootstrap read) also runs on its own single stream: it first checks that
    the peer there is the verified session (P2P id and network), and only then sends its data requests on that same
    stream. Separate operations use separate streams, never a shared one. On EOF, an error, a timeout, a different
    peer, or a newer publication for the endpoint, everything read in the attempt is discarded and the operation starts
    again on a new stream after reclassification, for a bounded number of attempts; then it fails closed.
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
        self._active = None  # "host:port" of the endpoint that served the last successful operation

    def __get_kaspad(self):
        for k in self.kaspads:
            if getattr(k, "state", None) == "ok":
                return k
        raise NoAvailableKaspadError(f"No verified kaspad on the indexed chain available ({self.status})")

    def _verified(self, tried=()):
        """The (endpoint, session, generation) an operation binds to: a published, verified session.

        A verified endpoint not in `tried` comes first, so a retry after a failed attempt reaches another verified
        endpoint even if reclassification marks the failed one ok again; with none left, the first verified one.
        """
        k = next((c for c in self.kaspads if getattr(c, "state", None) == "ok" and c not in tried), None)
        if k is None:
            k = self.__get_kaspad()
        return k, k.session, k.generation

    async def initialize_all(self):
        self._classifications += 1
        seq = self._classifications
        identity = self.identity()
        results = await asyncio.gather(*[self._classify(k, identity) for k in self.kaspads])
        for k, (state, session, is_synced, is_utxo_indexed) in zip(self.kaspads, results):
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
            k.p2p_id, k.is_synced, k.is_utxo_indexed = session, is_synced, is_utxo_indexed
        states = [k.state for k in self.kaspads]
        # report the most specific reason: a wrong chain outranks lag, lag outranks an outage
        self.status = "" if "ok" in states else next(
            (r for r in ("wrong_chain", "unknown_identity", "history_unavailable", "lagging") if r in states),
            "unavailable")
        if self.status:
            _logger.error("No usable kaspad: %s", dict(zip((f"{k.kaspad_host}:{k.kaspad_port}" for k in self.kaspads),
                                                         states)))

    async def _classify(self, k, identity):
        """Classify one stream using only its own peer and readiness snapshot; publish nothing here."""
        try:
            async with k.stream() as stream:
                info = _info(await stream.request("getInfoRequest"))
                session = info.get("p2pId")
                is_synced = bool(info.get("isSynced"))
                is_utxo_indexed = bool(info.get("isUtxoIndexed"))
                if not session:
                    return "unknown_identity", None, is_synced, is_utxo_indexed
                state = await self._classify_session(stream.request, is_synced and is_utxo_indexed, identity)
                return state, session, is_synced, is_utxo_indexed
        except Exception:  # EOF, error or timeout on the stream, or an unusable answer: verify again on the next pass
            return "unavailable", None, False, False

    async def _classify_session(self, request, ready, identity):
        if identity is None:  # bootstrap: bootstrap_identity verifies the selected node
            return "ok" if ready else "lagging"
        network, anchor, anchor_daa = identity
        dag = (await request("getBlockDagInfoRequest", {}))["getBlockDagInfoResponse"]
        if dag.get("error") or not dag.get("networkName"):
            return "unknown_identity"
        if dag["networkName"] != network:
            return "wrong_chain"
        # Genesis is a pruning-proof header that a node synced from a pruning point may not serve (node source:
        # pruning_processor/processor.rs keeps proof headers only with a valid status; get_block needs one), so an
        # unserved genesis proves nothing; a served block with parents under that hash is another chain.
        genesis = await self._block_or_none(request, self.expected_genesis) if self.expected_genesis else None
        if genesis is not None and genesis["header"].get("parents"):
            return "wrong_chain"
        if await self._block_or_none(request, anchor) is not None:  # a block hash commits to its whole past
            # Identity is proven; availability is separate: a node can serve the cursor header (header-first IBD,
            # isSynced already true) while its processed selected sink is still behind the cursor. It is not used
            # until its sink reaches the cursor (reclassified on every pass).
            if await self._sink_behind(request, anchor_daa, dag):
                return "lagging"
            return "ok" if ready else "lagging"
        if anchor_daa is None:
            return "unknown_identity"
        if int(dag.get("virtualDaaScore") or 0) < anchor_daa:
            return "lagging"  # never used: its tip must not replace the verified cursor
        pruning = await self._block_or_none(request, dag.get("pruningPointHash"))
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

    @classmethod
    async def _sink_behind(cls, request, anchor_daa, dag=None):
        """
        Whether the node's processed selected sink (the block get_virtual_chain_from_block walks to) has a lower DAA
        score than the durable cursor. Unknown (no cursor DAA score yet, before the history start block is stored) is
        not behind; a sink the node does not serve is.
        """
        if anchor_daa is None:
            return False
        if dag is None:
            dag = (await request("getBlockDagInfoRequest", {}))["getBlockDagInfoResponse"]
        try:
            sink = await cls._sink(request, dag)
        except RuntimeError:
            return True
        return int(sink["header"].get("daaScore") or 0) < anchor_daa

    @classmethod
    async def _sink(cls, request, dag):
        """
        The node's sink block: the DAG tip (tips are blocks processed with their bodies) with the most blue work, hash
        breaking ties. getBlockDagInfo's own sink field is not in this client's protobuf bindings.
        """
        tips = [await cls._require_block(request, t) for t in dag.get("tipHashes") or []]
        if not tips:
            raise RuntimeError("Node reports no DAG tips")
        return max(tips, key=lambda b: (int(b["header"].get("blueWork") or "0", 16), b["verboseData"]["hash"]))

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
        Read bootstrap metadata (Genesis proof, pruning anchor, sink DAA target) on one stream of one verified session,
        never a mixture of failover responses or of peers that answered behind the same address: any stream failure or
        change discards everything read so far and starts again on a new stream of a freshly verified session.
        """
        return await self._operation("bootstrap", lambda request: self._bootstrap_from(request, expected_genesis))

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
        sink = await cls._sink(request, dag)
        return network, start, from_genesis, int(sink["header"].get("daaScore") or 0)

    async def _check_peer(self, request, session):
        """Before any data is read on a stream: its peer is the verified session, on the indexed network."""
        answering = _info(await request("getInfoRequest")).get("p2pId")
        if answering != session:
            raise SessionChanged(f"peer {answering} on the stream, verified session {session}")
        identity = self.identity()
        if identity is not None:
            network = (await request("getBlockDagInfoRequest", {}))["getBlockDagInfoResponse"].get("networkName")
            if network != identity[0]:
                raise SessionChanged(f"peer {answering} reports network {network}, index network {identity[0]}")

    async def _operation(self, what, body, timeout=60, complete=None):
        """
        body(request) on one new stream of a verified session, after _check_peer on that same stream, and only if no
        classification published another state or session for the endpoint meanwhile. Otherwise everything read is
        discarded and the whole operation is retried on a new stream (bounded, with backoff); then it fails closed.

        complete(result) False: the verified endpoint answered without data the caller requires (e.g. a block body it
        does not store). Within the same bounded attempts another verified endpoint is tried, untried ones first; once
        none is left untried, the first such verified result is returned (the one that named what is missing, rather
        than another endpoint's answer that may merely omit it) and the caller handles what is missing.
        """
        tried = []  # endpoints whose attempt failed: the next attempt prefers another verified endpoint
        rejected = None  # the last error response an attempt received, if any
        incomplete = None  # the first verified result that lacked required data, if any
        for attempt in range(ATTEMPTS):
            if attempt:
                await asyncio.sleep(RETRY_BACKOFF_SECONDS * 2 ** (attempt - 1))
            k, session, generation = self._verified(tried)
            try:
                async with k.stream(timeout=timeout) as stream:
                    await self._check_peer(stream.request, session)
                    result = await body(stream.request)
                if getattr(k, "generation", None) != generation or k.state != "ok":
                    raise SessionChanged(f"kaspad {k.kaspad_host}:{k.kaspad_port} was reclassified")
                if complete is None or complete(result):
                    return self._served(k, session, what, result)
                incomplete = incomplete or (k, session, generation, result)
                _logger.warning("kaspad %s:%s served %s without data it requires; trying another verified endpoint",
                                k.kaspad_host, k.kaspad_port, what)
            except SessionChanged as exc:
                _logger.warning("kaspad %s:%s changed during %s (%s); reverifying", k.kaspad_host, k.kaspad_port,
                                what, exc)
            except KaspadCommunicationError as exc:
                _logger.warning("kaspad %s:%s stream failed during %s (%s); reverifying", k.kaspad_host,
                                k.kaspad_port, what, exc)
            except ErrorResponse as exc:
                rejected = exc
                _logger.warning("kaspad %s:%s rejected %s (%s); trying another verified endpoint", k.kaspad_host,
                                k.kaspad_port, what, exc)
            tried.append(k)
            await self.initialize_all()
            if incomplete is not None and not any(
                    getattr(c, "state", None) == "ok" and c not in tried for c in self.kaspads):
                break  # every verified endpoint was asked
        if incomplete is not None:
            k, session, generation, result = incomplete
            # no verified endpoint served it complete: the caller sees what is missing, if the endpoint that served
            # this result is still the verified session it was read from
            if getattr(k, "generation", None) == generation and k.state == "ok":
                return self._served(k, session, what, result)
        if rejected is not None:  # every attempt was answered with an error: the caller sees the last one
            raise NoAvailableKaspadError(f"No verified kaspad served {what}: {rejected}")
        raise NoAvailableKaspadError(f"No stable verified kaspad for {what} ({self.status or 'session_changed'})")

    def _served(self, k, session, what, result):
        endpoint = f"{k.kaspad_host}:{k.kaspad_port}"
        if endpoint != self._active:  # the source in use changed: say which one served a verified operation
            self._active = endpoint
            _logger.info("Using kaspad %s (session %s, first verified operation: %s)", endpoint, session, what)
        return result

    async def request(self, command, params=None, timeout=60, complete=None):
        """
        One response, read on a stream whose peer was checked as the verified session first; else fail over. With
        complete, a successful response it rejects also moves to another verified endpoint (see _operation).
        """
        if self.status:
            # No endpoint was usable at the last pass. Lagging, unknown and unavailable states are transient:
            # reclassify before refusing, so an endpoint that has caught up is verified and used again.
            await self.initialize_all()

        async def body(request):
            if command in POSITIONED:  # eligibility now, on this stream, not only at the last classification
                identity = self.identity()
                if identity is not None and await self._sink_behind(request, identity[2]):
                    raise SourceBehind(f"processed sink behind the durable cursor {identity[1]}")
            response = await request(command, params)
            if command in FAILOVER_ON_ERROR:
                error = (response.get(command.replace("Request", "Response")) or {}).get("error")
                message = error.get("message", error) if isinstance(error, dict) else error
                if error and not str(message).startswith(INVALID_REQUEST_ERRORS):
                    raise ErrorResponse(message)
            return response
        return await self._operation(command, body, timeout=timeout, complete=complete)

    async def notify(self, command, params, callback):
        return await self.__get_kaspad().notify(command, params, callback)

"""
G7.0 expected-state oracle.

Built only from RPC-shaped inputs: block bodies as getBlocksRequest returns them and the selected chain as
getVirtualSelectedParentChainFromBlockRequest returns it from the history start. In the DB regressions these come from
the controlled transaction plan; a live run can feed the node's own responses. Nothing here reads PostgreSQL or the
API under test. All amounts are integer sompi.

Distinct sets: raw observed blocks/transactions/appearances, selected-chain accepted transactions, created outputs,
currently unspent outputs, accepted spends (inside and outside the observed history) and removed/reaccepted
transactions. The checkpoint is the last chain block of the complete prefix (the block and every transaction it
accepts observed); a view is only compared at that checkpoint.
"""

import hashlib

STEALTH_SCRIPT_VERSION = 16


class Oracle:
    def __init__(self, history_start):
        self.history_start = history_start
        self.blocks = set()
        self.txs = {}  # raw observed: transaction id -> RPC transaction (first appearance)
        self.appearances = set()  # (transaction id, block hash)
        self.accepted = {}  # transaction id -> accepting chain block, within the complete prefix
        self.removed = set()  # ever lost selected-chain acceptance (including a move to another block)
        self.reaccepted = set()  # removed, then accepted again
        self.checkpoint = history_start
        self.chain_blocks = set()  # stored selected-chain blocks of the complete prefix

    def observe_blocks(self, blocks):
        """blocks: iterable of (block hash, RPC block)."""
        for block_hash, block in blocks:
            self.blocks.add(block_hash)
            for t in block["transactions"]:
                tx_id = t["verboseData"]["transactionId"]
                self.txs.setdefault(tx_id, t)
                self.appearances.add((tx_id, block_hash))

    def observe_chain(self, chain):
        """chain: [(chain block hash, [accepted transaction ids])] after the history start, in chain order."""
        accepted, checkpoint, chain_blocks = {}, self.history_start, set()
        for block_hash, tx_ids in chain:
            if block_hash not in self.blocks or any(t not in self.txs for t in tx_ids):
                break
            for t in tx_ids:
                accepted.setdefault(t, block_hash)
            checkpoint = block_hash
            chain_blocks.add(block_hash)
        for t, block_hash in self.accepted.items():
            if accepted.get(t) != block_hash:
                self.removed.add(t)
        for t, block_hash in accepted.items():
            if t in self.removed and self.accepted.get(t) != block_hash:
                self.reaccepted.add(t)
        self.accepted, self.checkpoint, self.chain_blocks = accepted, checkpoint, chain_blocks

    def verify_transaction(self, txid, sql, rest, witness_bytes):
        """Compare node observations with stored and served bytes, including signatures excluded from txid."""
        tx = self.txs[txid]
        assert rest["transaction_id"] == txid
        assert tx["verboseData"]["hash"] == sql["hashes"][txid] == rest["hash"]
        assert rest["payload_available"] is True
        assert tx["payload"] == sql["payloads"][txid] == rest["payload"]
        assert self.accepted.get(txid) == sql["accepted"].get(txid) == rest["accepting_block_hash"]
        witnesses = [bytes.fromhex(i["signatureScript"]) for i in tx.get("inputs", [])]
        assert all(len(w) == witness_bytes for w in witnesses)
        assert [w.hex() for w in witnesses] == [i["signature_script"] for i in rest["inputs"] or []]
        assert dict(enumerate(witnesses)) == sql["witnesses"].get(txid, {})
        return {"txid": txid, "full_hash": rest["hash"], "accepting_block_hash": rest["accepting_block_hash"],
                "witness_sha256": hashlib.sha256(b"".join(witnesses)).hexdigest(),
                "witness_lengths": list(map(len, witnesses)), "payload_bytes": len(rest["payload"]) // 2,
                "outputs": [{"outpoint": f"{txid}:{i}", "sompi": o["amount"],
                             "address": o.get("script_public_key_address")} for i, o in enumerate(rest["outputs"])],
                "payload_sha256": hashlib.sha256(bytes.fromhex(rest["payload"])).hexdigest()}

    def created(self):
        """Outputs of accepted transactions: outpoint -> (address, amount, script version)."""
        result = {}
        for tx_id in self.accepted:
            for i, o in enumerate(self.txs[tx_id].get("outputs", [])):
                result[(tx_id, i)] = (o.get("verboseData", {}).get("scriptPublicKeyAddress"), int(o["amount"]),
                                      o["scriptPublicKey"].get("version", 0))
        return result

    def spends(self):
        """Accepted spends: previous outpoint -> spending transaction, for every input of an accepted transaction."""
        return {(i["previousOutpoint"]["transactionId"], int(i["previousOutpoint"].get("index", 0))): tx_id
                for tx_id in self.accepted for i in self.txs[tx_id].get("inputs", [])}

    def view(self):
        created, spends = self.created(), self.spends()
        addressable = {op: (a, v) for op, (a, v, version) in created.items()
                       if a is not None and version != STEALTH_SCRIPT_VERSION}
        unspent = {op: av for op, av in addressable.items() if op not in spends}
        balances = {}
        for address, amount in unspent.values():
            balances[address] = balances.get(address, 0) + amount
        history = {}
        for (tx_id, _), (address, amount) in addressable.items():
            history[(address, tx_id, False)] = history.get((address, tx_id, False), 0) + amount
        for op, tx_id in spends.items():
            if op in addressable:
                address, amount = addressable[op]
                history[(address, tx_id, True)] = history.get((address, tx_id, True), 0) + amount
        return {"blocks": set(self.blocks), "raw": set(self.txs), "appearances": set(self.appearances),
                "accepted": dict(self.accepted), "unspent": unspent,
                "spent": {op: t for op, t in spends.items() if op in created},
                "history": history, "balances": balances, "cursor": self.checkpoint,
                "chain_blocks": set(self.chain_blocks)}

    def spends_outside_history(self):
        created = self.created()
        return {op: t for op, t in self.spends().items() if op not in created}

    def address_mapping(self):
        """Observation-level (transaction, address) pairs: own outputs and the outputs its inputs spend, if observed."""
        outputs = {(tx_id, i): o.get("verboseData", {}).get("scriptPublicKeyAddress")
                   for tx_id, t in self.txs.items() for i, o in enumerate(t.get("outputs", []))}
        pairs = {(tx_id, a) for (tx_id, _), a in outputs.items()}
        for tx_id, t in self.txs.items():
            for i in t.get("inputs", []):
                pairs.add((tx_id, outputs.get((i["previousOutpoint"]["transactionId"],
                                               int(i["previousOutpoint"].get("index", 0))))))
        return {p for p in pairs if p[1] is not None}

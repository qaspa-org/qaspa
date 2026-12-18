"""
G7.1 crash/replay regressions against a real, disposable PostgreSQL database (INDEXER_TEST_DATABASE_URL, see
test_accepted_state_db). Crashes are injected at the SQL commit boundaries; every recovered database is compared with
the independent oracle (tests/oracle.py) and with a clean, uninterrupted replay of the same observations.

Commit boundaries (indexer, this branch):
  raw      BlocksProcessor.commit_all: blocks, block parents, transactions with their outputs and inputs, appearances
           and stealth rows of one cluster in one SQL transaction; re-observed rows are updated/skipped, never deleted.
  accepted VirtualChainProcessor.apply_virtual_chain_response + the caller's commit: removals, accepted additions,
           UTXO/address-history/stealth state and the cursor in one SQL transaction, under an advisory lock, only while
           the response's start hash is still the durable cursor. Effects and cursor cannot diverge.
  mapping  TxAddrMappingUpdater.step: output/input address mappings and both id counters in one SQL transaction; an
           input passed before its previous output is stored is mapped by the pass that stores that output.
  flags    KeyValueStore.set without a session (index_incomplete_reason on RPC failure): a coverage flag, no money.
Sources: KaspadMultiClient answers only from an endpoint verified against the network, expected genesis and durable
cursor anchor, and only if its session (P2P id) is unchanged after the response; nothing is written otherwise.
Progress and coverage: raw_last_block_hash (raw), the acceptance cursor and the address-mapping counters are kept
separately; coverage_<view> gaps (acceptance, backfill until the cursor reaches the DAA target captured with the
identity, address_mapping while inputs are unresolved or the mapper is behind) are joined into
index_incomplete_reason, which /ready reports. A queued block is stored within BlocksProcessor.FLUSH_BOUND_SECONDS.
Raw resume is the acceptance cursor (main.py starts BlocksProcessor at it), so raw replay after any crash is a
superset of what was lost and is idempotent by canonical keys.
"""
import asyncio

import pytest

# first: checks INDEXER_TEST_DATABASE_URL (or skips) and points the engine at it before any indexer import
from tests.test_accepted_state_db import h, out, tx, block, reset_schema, store_blocks, ADDR_ALICE, ADDR_BOB, \
    ADDR_MINER
from sqlalchemy import select, text
from sqlalchemy.exc import OperationalError

import VirtualChainProcessor as vcp_module
from BlocksProcessor import BlocksProcessor
from VirtualChainProcessor import VirtualChainProcessor, apply_virtual_chain_response, durable_cursor, \
    CURSOR_KEY, INCOMPLETE_KEY
from dbsession import session_maker
from helper import KeyValueStore
from models import AddressTx, Transaction, TxAddrMapping, TxOutput, Utxo
from TxAddrMappingUpdater import TxAddrMappingUpdater
from kaspad.KaspadMultiClient import KaspadMultiClient, NoAvailableKaspadError
from models.Block import Block
from models.TransactionBlock import TransactionBlock
from tests.oracle import Oracle
from tests.test_chain_identity import fake_stream

GENESIS = h("genesis")
ADDR_CAROL = "qaspa-dev1synthetic-carol"
ADDR_DAVE = "qaspa-dev1synthetic-dave"

# Controlled plan. B1 mines cb1 (50_000 to miner), accepted by B2. pay (B2) sends 30_000 to alice and 19_000 change,
# accepted by B3. spend (B4) sends alice's 30_000 output on to bob; conflict (B4b) spends the same output to carol.
# B3b/B3c compete with B3. late (B5) spends an output from before the indexed history.
CB1 = tx("cb1", [out(50_000, ADDR_MINER)], coinbase=True)
PAY = tx("pay", [out(30_000, ADDR_ALICE), out(19_000, ADDR_MINER)], inputs=[("cb1", 0)])
SPEND = tx("spend", [out(29_000, ADDR_BOB)], inputs=[("pay", 0)])
CONFLICT = tx("conflict", [out(29_500, ADDR_CAROL)], inputs=[("pay", 0)])
LATE = tx("late", [out(10_000, ADDR_DAVE)], inputs=[("ancient", 0)])
PLAN = {"B1": block("B1", 1, [CB1]), "B2": block("B2", 2, [PAY], "B1"), "B3": block("B3", 3, [], "B2"),
        "B4": block("B4", 4, [SPEND], "B3"), "B3b": block("B3b", 3, [], "B2"), "B3c": block("B3c", 3, [], "B2"),
        "B4b": block("B4b", 4, [CONFLICT], "B3"), "B5": block("B5", 5, [LATE], "B4"),
        "B2dup": block("B2dup", 2, [PAY], "B1")}
NONSTANDARD = {"amount": "5", "scriptPublicKey": {"version": 0, "scriptPublicKey": "6a"}}  # no address
PLAN["B6"] = block("B6", 6, [tx("nonstd", [NONSTANDARD, out(7, ADDR_ALICE)])], "B5")
PLAN["B7"] = block("B7", 4, [tx("junk", [out(1, ADDR_CAROL)], inputs=[("nowhere", 0)])], "B3")
PLAN.update({f"F{i}": block(f"F{i}", 10 + i, [], "B4") for i in range(12)})  # later traffic, accepts nothing
# the history start as getBlocks serves it when the walk starts there (the node prepends the requested low hash)
PLAN["genesis"] = {**block("genesis", 0, []), "header": {**block("genesis", 0, [])["header"], "parents": []}}
CHAIN_PAY = [("B1", []), ("B2", ["cb1"]), ("B3", ["pay"])]
CHAIN_SPEND = CHAIN_PAY + [("B4", ["spend"])]


class PlanNode:
    """Node RPC stand-in serving the controlled plan: the observed blocks and the current selected chain."""

    def __init__(self, identity=("test", GENESIS, True)):
        self.identity = identity  # (network, history start, from genesis) the index is bound to
        self.observed = []  # block names, in observation order
        self.chain = []  # [(block hash, [accepted tx ids])]
        self.page_limit = None  # getBlocks pages are bounded (the node caps them at mergeset_size_limit + 1)

    def select(self, chain):
        self.chain = [(h(b), [h(t) for t in ts]) for b, ts in chain]

    def delta(self, start):
        hashes = [self.identity[1]] + [b for b, _ in self.chain]
        removed, cur = [], start
        while cur not in hashes:
            removed.append(cur)
            cur = next(b for n, b in PLAN.items() if h(n) == cur)["verboseData"]["selectedParentHash"]
        added = self.chain[hashes.index(cur):]
        return {"removedChainBlockHashes": removed, "addedChainBlockHashes": [b for b, _ in added],
                "acceptedTransactionIds": [{"acceptingBlockHash": b, "acceptedTransactionIds": ids}
                                           for b, ids in added]}

    async def request(self, command, params=None, timeout=60, complete=None):  # one source: no failover
        if command == "getBlocksRequest":
            # like get_blocks_call: inclusive of the requested low hash, which must be known
            if params["lowHash"] == GENESIS and "genesis" not in self.observed:
                self.observed.insert(0, "genesis")  # the walk from Genesis observes Genesis first
            hashes = [h(n) for n in self.observed]
            if params["lowHash"] not in hashes:
                return {"getBlocksResponse": {"error": {"message": f"Hash {params['lowHash']} does not exist"},
                                              "blockHashes": [], "blocks": []}}
            names = self.observed[hashes.index(params["lowHash"]):][:self.page_limit]
            return {"getBlocksResponse": {"blockHashes": [h(n) for n in names], "blocks": [PLAN[n] for n in names]}}
        if command == "getBlockRequest" and params.get("includeTransactions"):  # an observed block, by hash
            name = next((n for n in self.observed if h(n) == params["hash"]), None)
            if name is None:
                return {"getBlockResponse": {"error": {"message": f"Block {params['hash']} not found"}}}
            return {"getBlockResponse": {"block": PLAN[name]}}
        if command == "getBlockDagInfoRequest":
            virtual_daa = max((int(PLAN[n]["header"]["daaScore"]) for n in self.observed), default=0) + 1
            tip_hashes = [h(self.observed[-1])] if self.observed else [self.identity[1]]
            return {"getBlockDagInfoResponse": {"networkName": self.identity[0], "pruningPointHash": self.identity[1],
                                                "virtualDaaScore": str(virtual_daa), "tipHashes": tip_hashes}}
        if command == "getVirtualSelectedParentChainFromBlockRequest":
            return {"getVirtualSelectedParentChainFromBlockResponse": self.delta(params["startHash"])}
        raise AssertionError(command)


@pytest.fixture
def node():
    reset_schema()
    KeyValueStore.initialize_chain_identity("test", GENESIS, True)
    return PlanNode()


def ingest(node, *names):
    """Stores blocks through the real raw path: BlocksProcessor queues and commit_all."""
    processor = BlocksProcessor(node)

    async def run():
        for n in names:
            await processor._BlocksProcessor__add_block_to_queue(h(n), PLAN[n])
            await processor._BlocksProcessor__add_tx_to_queue(h(n), PLAN[n])
        await processor.commit_all()

    asyncio.run(run())
    node.observed += [n for n in names if n not in node.observed]


def accept(node):
    """Runs the real acceptance updater until its durable cursor stops moving."""
    for _ in range(20):
        before = durable_cursor()
        asyncio.run(VirtualChainProcessor(node, before).yield_to_database())
        if durable_cursor() == before:
            return


def snapshot():
    with session_maker() as s:
        view = {
            "blocks": set(s.execute(select(Block.hash)).scalars()),
            "raw": set(s.execute(select(Transaction.transaction_id)).scalars()),
            "appearances": set(s.execute(select(TransactionBlock.transaction_id, TransactionBlock.block_hash)).all()),
            "accepted": dict(s.execute(select(Transaction.transaction_id, Transaction.accepting_block_hash)
                                       .where(Transaction.is_accepted.is_(True))).all()),
            "unspent": {(u.transaction_id, u.output_index): (u.address, u.amount)
                        for u in s.execute(select(Utxo)).scalars()},
            "spent": {(o.transaction_id, o.output_index): o.spending_tx_id
                      for o in s.execute(select(TxOutput).where(TxOutput.is_spent.is_(True))).scalars()},
            "history": {(a.address, a.transaction_id, a.is_input): a.amount
                        for a in s.execute(select(AddressTx)).scalars()},
            "cursor": durable_cursor(s),
            "chain_blocks": set(s.execute(select(Block.hash).where(Block.is_chain_block.is_(True))).scalars()),
        }
    balances = {}
    for address, amount in view["unspent"].values():
        balances[address] = balances.get(address, 0) + amount
    view["balances"] = balances
    view["incomplete"] = KeyValueStore.get(INCOMPLETE_KEY)
    return view


def expected(node):
    oracle = Oracle(node.identity[1])
    oracle.observe_blocks((h(n), PLAN[n]) for n in node.observed)
    oracle.observe_chain(node.chain)
    return oracle


def check(node, oracle=None):
    """Recovered DB == oracle view and == a clean replay of the same observations and chain. Returns the snapshot."""
    recovered = snapshot()
    oracle = oracle or expected(node)
    assert {k: v for k, v in recovered.items() if k != "incomplete"} == oracle.view()
    assert all(type(v) is int for v in recovered["balances"].values())

    observed, node.observed = node.observed, []
    reset_schema()
    KeyValueStore.initialize_chain_identity(*node.identity, expected_genesis=GENESIS)
    ingest(node, *observed)
    accept(node)
    assert snapshot() == recovered
    return recovered


class Crash(Exception):
    pass


def crash_at_commit(monkeypatch, nth=1, after=False):
    """The nth Session.commit fails; with after=True it commits first and then loses the acknowledgement."""
    from sqlalchemy.orm import Session
    real, calls = Session.commit, []

    def commit(self):
        calls.append(1)
        if len(calls) == nth:
            if after:
                real(self)
            raise Crash(f"injected at commit {nth}")
        return real(self)

    monkeypatch.setattr(Session, "commit", commit)


def test_crash_before_raw_commit(node, monkeypatch):
    """A crash at any commit while storing a cluster leaves none of it or all of it, never a block without its body."""
    names = ("B1", "B2", "B3", "B4")
    for nth in range(1, 6):
        reset_schema()
        KeyValueStore.initialize_chain_identity("test", GENESIS, True)
        crash_at_commit(monkeypatch, nth)
        try:
            ingest(node, *names)
        except Crash:
            pass
        monkeypatch.undo()
        st = snapshot()
        assert (st["blocks"], st["raw"], st["appearances"]) in [
            (set(), set(), set()),
            ({h(n) for n in names}, {h("cb1"), h("pay"), h("spend")},
             {(h("cb1"), h("B1")), (h("pay"), h("B2")), (h("spend"), h("B4"))})], nth

    ingest(node, *names)
    node.select(CHAIN_SPEND)
    accept(node)
    check(node)


def test_crash_while_reobserving_accepted_blocks_keeps_their_rows(node, monkeypatch):
    """Re-observing a block must not delete it: its FKs cascade to the appearances of accepted transactions."""
    ingest(node, "B1", "B2", "B3")
    node.select(CHAIN_PAY)
    accept(node)
    accepted_view = snapshot()
    for nth in range(1, 4):
        crash_at_commit(monkeypatch, nth)
        try:
            ingest(node, "B2", "B3")
        except Crash:
            pass
        monkeypatch.undo()
        assert snapshot() == accepted_view, nth
    check(node)


def test_crash_after_raw_before_accepted_effects(node, monkeypatch):
    ingest(node, "B1", "B2", "B3", "B4")
    node.select(CHAIN_SPEND)
    monkeypatch.setattr(vcp_module, "_spend_inputs_of", lambda s, ids: (_ for _ in ()).throw(Crash()))
    with pytest.raises(Crash):
        accept(node)
    monkeypatch.undo()
    st = snapshot()
    assert (st["accepted"], st["unspent"], st["spent"], st["history"], st["cursor"]) == ({}, {}, {}, {}, GENESIS)
    assert len(st["raw"]) == 3

    accept(node)
    check(node)


def test_crash_after_accepted_effects_before_cursor(node, monkeypatch):
    ingest(node, "B1", "B2", "B3")
    node.select(CHAIN_PAY)
    real_set = KeyValueStore._set
    monkeypatch.setattr(KeyValueStore, "_set",
                        lambda s, k, v: (_ for _ in ()).throw(Crash()) if k == CURSOR_KEY else real_set(s, k, v))
    with pytest.raises(Crash):
        accept(node)
    monkeypatch.undo()
    st = snapshot()
    assert (st["accepted"], st["unspent"], st["cursor"]) == ({}, {}, GENESIS)

    accept(node)
    assert check(node)["balances"] == {ADDR_ALICE: 30_000, ADDR_MINER: 19_000}


def test_crash_after_cursor_commit_attempt(node, monkeypatch):
    ingest(node, "B1", "B2", "B3", "B4")
    node.select(CHAIN_PAY)
    updater = VirtualChainProcessor(node, GENESIS)
    crash_at_commit(monkeypatch, after=True)
    with pytest.raises(Crash):
        asyncio.run(updater.yield_to_database())
    monkeypatch.undo()
    assert updater.start_point == GENESIS  # acknowledgement lost
    assert snapshot()["cursor"] == h("B3")  # but the unit is durable

    # A replay of the delta from the stale point is rejected; the same updater resyncs from the durable cursor.
    with session_maker() as s:
        assert apply_virtual_chain_response(s, node.delta(GENESIS), GENESIS) is None
        s.commit()
    node.select(CHAIN_SPEND)
    asyncio.run(updater.yield_to_database())
    assert updater.start_point == h("B4")
    check(node)


def test_duplicate_delta_and_duplicate_appearance(node):
    ingest(node, "B1", "B2", "B3")
    node.select(CHAIN_PAY)
    delta = node.delta(GENESIS)
    for _ in range(2):
        with session_maker() as s:
            apply_virtual_chain_response(s, delta, GENESIS)
            s.commit()
    accept(node)  # a duplicate notification: the node now returns an empty delta
    ingest(node, "B2dup", "B2")  # pay appears in a second block; B2 is observed again
    st = check(node)
    assert (h("pay"), h("B2dup")) in st["appearances"]
    assert st["balances"] == {ADDR_ALICE: 30_000, ADDR_MINER: 19_000}


def test_empty_delta_changes_nothing(node):
    accept(node)  # nothing selected yet
    assert snapshot()["cursor"] == GENESIS
    ingest(node, "B1", "B2", "B3")
    node.select(CHAIN_PAY)
    accept(node)
    before = snapshot()
    with session_maker() as s:
        assert apply_virtual_chain_response(s, node.delta(h("B3")), h("B3")) is None
        s.commit()
    assert snapshot() == before
    check(node)


def test_removed_then_reaccepted_transaction(node):
    ingest(node, "B1", "B2", "B3", "B3b", "B3c")
    node.select(CHAIN_PAY)
    accept(node)
    oracle = expected(node)
    check(node, oracle)

    for chain in ([("B1", []), ("B2", ["cb1"]), ("B3b", ["pay"])],  # pay moves to B3b
                  [("B1", []), ("B2", ["cb1"]), ("B3c", [])],  # pay leaves the selected chain
                  CHAIN_PAY):  # and is reaccepted by B3
        node.select(chain)
        accept(node)
        oracle.observe_chain(node.chain)
        check(node, oracle)
    assert oracle.removed == oracle.reaccepted == {h("pay")}
    assert snapshot()["accepted"][h("pay")] == h("B3")


def test_accepted_spend_then_conflicting_reorg(node):
    ingest(node, "B1", "B2", "B3", "B4", "B4b")
    node.select(CHAIN_SPEND)
    accept(node)
    assert check(node)["spent"][(h("pay"), 0)] == h("spend")

    node.select(CHAIN_PAY + [("B4b", ["conflict"])])
    accept(node)
    st = check(node)
    assert st["spent"][(h("pay"), 0)] == h("conflict")
    assert st["balances"] == {ADDR_CAROL: 29_500, ADDR_MINER: 19_000}
    assert (ADDR_BOB, h("spend"), False) not in st["history"]
    # the replaced spend leaves no stale rows: neither its output as unspent nor its spend of pay:0
    assert (h("spend"), 0) not in st["unspent"] and h("spend") not in st["spent"].values()
    assert h("spend") not in st["accepted"] and (h("conflict"), 0) in st["unspent"]

    node.select(CHAIN_SPEND)
    accept(node)
    assert check(node)["balances"] == {ADDR_BOB: 29_000, ADDR_MINER: 19_000}


def test_reorg_of_the_applied_cursor_to_an_unfetched_conflict_is_not_ready_until_reconciled(node):
    """
    Review P1: the node removes the applied cursor B4 (which accepted spend: pay:0 to bob) and adds B4b, which accepts
    the conflicting spend but is not stored yet. Before, the old effects and cursor were kept (correct) but acceptance
    coverage was cleared: at the same DAA score /ready (freshness within its lag tolerance) returned 200 and the API
    certified bob's funds, which the node no longer has. Now the reorg is pending until the replacement is applied
    or the chain flips back; every stage matches a clean replay.
    """
    ingest(node, "B1", "B2", "B3", "B4")
    node.select(CHAIN_SPEND)
    accept(node)
    applied = check(node)
    assert (applied["cursor"], applied["incomplete"]) == (h("B4"), "")
    conflicting = CHAIN_PAY + [("B4b", ["conflict"])]
    assert PLAN["B4b"]["header"]["daaScore"] == PLAN["B4"]["header"]["daaScore"]  # same DAA: freshness cannot see it

    node.select(conflicting)  # B4 removed, B4b added, not fetched by raw ingestion yet
    accept(node)
    assert snapshot() == dict(applied, incomplete="acceptance_reorg_pending")  # effects and cursor kept atomically
    # ready.go evaluateReadiness: a non-empty index_incomplete_reason is incomplete_history, 503 whatever the lag
    assert KeyValueStore.get(INCOMPLETE_KEY) == "acceptance_reorg_pending"
    assert capabilities()["accepted_transactions"] == "incomplete"
    assert capabilities()["current_funds"] == "unavailable"

    node.select(CHAIN_SPEND)  # flip-back: the delta from B4 removes nothing
    accept(node)
    assert snapshot() == applied
    check(node)

    node.select(conflicting)
    accept(node)
    assert snapshot()["incomplete"] == "acceptance_reorg_pending"
    ingest(node, "B4b")  # the replacement is stored: the reorg is reconciled in one acceptance commit
    accept(node)
    st = check(node)
    assert (st["cursor"], st["incomplete"]) == (h("B4b"), "")
    assert st["spent"][(h("pay"), 0)] == h("conflict")
    assert st["balances"] == {ADDR_CAROL: 29_500, ADDR_MINER: 19_000}
    assert capabilities()["current_funds"] == "indexed"


def test_missing_previous_output(node):
    # Inside history: the creating transaction's block is not stored yet, so neither it nor the spend is applied.
    ingest(node, "B1", "B3", "B4")
    node.select(CHAIN_SPEND)
    accept(node)
    st = check(node)
    assert (st["cursor"], st["spent"], st["incomplete"]) == (h("B1"), {}, "missing_accepting_block")

    ingest(node, "B2")
    accept(node)
    assert check(node)["incomplete"] == ""

    # Outside history: the spent output can never be stored; nothing is marked and no value is invented.
    ingest(node, "B5")
    node.select(CHAIN_SPEND + [("B5", ["late"])])
    accept(node)
    oracle = expected(node)
    st = check(node, oracle)
    assert oracle.spends_outside_history() == {(h("ancient"), 0): h("late")}
    assert st["balances"] == {ADDR_BOB: 29_000, ADDR_MINER: 19_000, ADDR_DAVE: 10_000}
    assert (ADDR_DAVE, h("late"), True) not in st["history"]


def mapping_pass():
    updater = TxAddrMappingUpdater()
    updater.precondition()
    updater.step()
    with session_maker() as s:
        return set(s.execute(select(TxAddrMapping.transaction_id, TxAddrMapping.address)).all())


def unresolved_ids():
    import json
    return json.loads(KeyValueStore.get("address_mapping_unresolved_input_ids") or "[]")


T0 = 1_700_000_000_000


def block_times(table, name):
    with session_maker() as s:
        return sorted(s.execute(text(f"SELECT block_time FROM {table} WHERE transaction_id = :id"),
                                {"id": h(name)}).scalars().all())


def test_block_time_is_the_earliest_stored_appearance_in_any_observation_order(node):
    """
    transactions.block_time is the earliest stored containing block's timestamp, whatever the observation order: within
    one cluster, and when a later cluster stores an earlier parallel block. A mapping row that copied the old value
    follows. Mutations: without _settle_block_times the first observed time stays (T0 + 50, T0 + 90); without its
    mapping update the mapping keeps T0 + 90. Same cases as the Rust raw test of the same name.
    """
    pay = tx("tpay", [out(30_000, ADDR_ALICE)], inputs=[("cb1", 0)])
    other = tx("tother", [out(5, ADDR_BOB)], inputs=[("cb1", 1)])
    # one cluster, the later appearance first
    store_blocks(("P5", block("P5", 5, [pay], timestamp=T0 + 50)), ("P6", block("P6", 6, [pay], timestamp=T0 + 20)))
    assert block_times("transactions", "tpay") == [T0 + 20]
    # a stored transaction, then mapped, then an earlier parallel block in a later cluster
    store_blocks(("P7", block("P7", 7, [other], timestamp=T0 + 90)))
    mapping_pass()
    assert block_times("tx_id_address_mapping", "tother") == [T0 + 90]
    store_blocks(("P8", block("P8", 8, [other], timestamp=T0 + 60)))
    assert block_times("transactions", "tother") == [T0 + 60]
    assert block_times("tx_id_address_mapping", "tother") == [T0 + 60]
    # a later appearance never raises it, and a replay changes nothing
    store_blocks(("P9", block("P9", 9, [other], timestamp=T0 + 95)))
    settled = snapshot(), block_times("transactions", "tother"), block_times("tx_id_address_mapping", "tother")
    store_blocks(("P8", block("P8", 8, [other], timestamp=T0 + 60)))
    assert (snapshot(), block_times("transactions", "tother"), block_times("tx_id_address_mapping", "tother")) == settled
    assert settled[1:] == ([T0 + 60], [T0 + 60])


def test_a_mapping_pass_waits_for_the_block_time_lock(node):
    """
    A mapping pass holds BLOCK_TIME_LOCK_ID for its whole transaction, so a raw commit that lowers a copied block_time
    waits for the pass to commit and then corrects the rows it inserted. Mutation: a step without the lock finishes
    while another session holds it.
    """
    import threading
    from dbsession import BLOCK_TIME_LOCK_ID
    ingest(node, "B1", "B2")
    holder = session_maker()
    holder.execute(text("SELECT pg_advisory_xact_lock(:id)"), {"id": BLOCK_TIME_LOCK_ID})
    done = threading.Event()
    thread = threading.Thread(target=lambda: (mapping_pass(), done.set()))
    thread.start()
    try:
        assert not done.wait(2), "the mapping pass ran while the block-time lock was held"
    finally:
        holder.rollback()
        holder.close()
    thread.join(30)
    assert done.is_set()


def test_missing_address_mapping_prerequisite(node, monkeypatch):
    # The spender is stored and passed by the input counter before the output it spends exists. It is not accepted
    # (its predecessor is not stored, so acceptance cannot reach it): tracked, but readiness is not held.
    ingest(node, "B3", "B4")
    assert mapping_pass() == {(h("spend"), ADDR_BOB)}
    assert int(KeyValueStore.get("last_id_counter_inputs")) == 1
    assert (unresolved_ids(), KeyValueStore.get(INCOMPLETE_KEY) or "") == ([1], "")

    # The pass storing that output can crash: nothing of it is kept, and the retry completes the mapping.
    ingest(node, "B1", "B2")
    crash_at_commit(monkeypatch)
    with pytest.raises(Crash):
        mapping_pass()
    monkeypatch.undo()
    assert int(KeyValueStore.get("last_id_counter_outputs")) == 1
    recovered = mapping_pass()
    assert (h("spend"), ADDR_ALICE) in recovered
    assert recovered == expected(node).address_mapping()
    assert (unresolved_ids(), KeyValueStore.get(INCOMPLETE_KEY) or "") == ([], "")

    # An accepted spend of an output that a genesis-history index never stored is a real coverage gap.
    ingest(node, "B5")
    node.select(CHAIN_SPEND + [("B5", ["late"])])
    accept(node)
    assert mapping_pass() - recovered == {(h("late"), ADDR_DAVE)}
    assert KeyValueStore.get(INCOMPLETE_KEY) == "address_mapping_unresolved_inputs"

    observed, node.observed = node.observed, []
    reset_schema()
    KeyValueStore.initialize_chain_identity("test", GENESIS, True)
    ingest(node, "B1", "B2", "B3", "B4", "B5")
    accept(node)
    assert mapping_pass() == recovered | {(h("late"), ADDR_DAVE)} == expected(node).address_mapping()
    assert KeyValueStore.get(INCOMPLETE_KEY) == "address_mapping_unresolved_inputs"


def test_unresolved_overflow_is_kept_until_the_omitted_inputs_are_reconciled(node, monkeypatch):
    """
    Regression: on overflow only the lowest UNRESOLVED_LIMIT ids were stored while the input counter moved on, so
    the next pass never looked at the others again and the overflow gap disappeared with an accepted input still
    unresolved. Here the limit is 1: spend (input 1) is kept, late (input 2, spending an output this genesis-history
    index never stores) is omitted.
    """
    import TxAddrMappingUpdater as mapper_module
    monkeypatch.setattr(mapper_module, "UNRESOLVED_LIMIT", 1)
    ingest(node, "B4", "B5")
    mapping_pass()
    assert unresolved_ids() == [1]
    assert KeyValueStore.get(INCOMPLETE_KEY) == "address_mapping_unresolved_overflow"
    mapping_pass()  # a restart (each pass is a new updater) and a pass without new inputs keep the overflow
    assert KeyValueStore.get(INCOMPLETE_KEY) == "address_mapping_unresolved_overflow"

    # spend's predecessor arrives and late is accepted; the pass that resolves the kept id must still find late
    ingest(node, "B1", "B2", "B3")
    node.select(CHAIN_SPEND + [("B5", ["late"])])
    accept(node)
    mapping_pass()
    assert unresolved_ids() == [2]
    assert KeyValueStore.get(INCOMPLETE_KEY) == "address_mapping_unresolved_inputs"
    assert capabilities()["address_history"] == "incomplete"
    mapping_pass()
    assert KeyValueStore.get(INCOMPLETE_KEY) == "address_mapping_unresolved_inputs"
    assert mapping_pass() == expected(node).address_mapping()


def test_unresolved_overflow_clears_only_when_every_omitted_input_resolves(node, monkeypatch):
    import TxAddrMappingUpdater as mapper_module
    monkeypatch.setattr(mapper_module, "UNRESOLVED_LIMIT", 1)
    ingest(node, "B4", "B4b")  # spend and conflict (inputs 1 and 2) both wait for pay
    mapping_pass()
    assert (unresolved_ids(), KeyValueStore.get(INCOMPLETE_KEY)) == ([1], "address_mapping_unresolved_overflow")
    ingest(node, "B1", "B2", "B3")
    node.select(CHAIN_SPEND)
    accept(node)
    mapping_pass()
    assert (unresolved_ids(), KeyValueStore.get(INCOMPLETE_KEY)) == ([], "")
    assert KeyValueStore.get("address_mapping_unresolved_rescan_from") == ""
    assert capabilities()["address_history"] == "complete"
    assert mapping_pass() == expected(node).address_mapping()


def test_unaccepted_junk_spend_does_not_hold_readiness(node):
    """A block may carry a transaction spending an output that never existed; it is never accepted."""
    ingest(node, "B1", "B2", "B3", "B7")
    node.select(CHAIN_PAY + [("B7", [])])
    accept(node)
    mapping_pass()
    junk_input = unresolved_ids()
    assert len(junk_input) == 1
    for _ in range(2):
        assert KeyValueStore.get(INCOMPLETE_KEY) == ""
        mapping_pass()
    assert unresolved_ids() == junk_input  # still tracked, still not blocking
    check(node)


def test_partial_history_does_not_track_pre_history_predecessors(node):
    reset_schema()
    KeyValueStore.initialize_chain_identity("test", GENESIS, False, expected_genesis=GENESIS)
    ingest(node, "B1", "B2", "B3", "B4", "B5")
    node.select(CHAIN_SPEND + [("B5", ["late"])])
    accept(node)
    mapping_pass()
    assert (unresolved_ids(), KeyValueStore.get(INCOMPLETE_KEY) or "") == ([], "")


def test_output_without_address_does_not_stall_the_mapping(node):
    ingest(node, "B6")
    assert mapping_pass() == {(h("nonstd"), ADDR_ALICE)} == expected(node).address_mapping()
    assert int(KeyValueStore.get("last_id_counter_outputs")) == 2


def test_mapping_backlog_and_coverage_views_join_in_the_readiness_reason(node, monkeypatch):
    import TxAddrMappingUpdater as mapper_module
    monkeypatch.setattr(mapper_module, "LIMIT", 1)
    ingest(node, "B1", "B2", "B3", "B3c")
    # B3b not stored but the later chain block B3c is (a gap, not tip lag): acceptance stops at B2
    node.select([("B1", []), ("B2", ["cb1"]), ("B3b", ["pay"]), ("B3c", [])])
    accept(node)
    mapping_pass()
    assert KeyValueStore.get(INCOMPLETE_KEY) == "missing_accepting_block,address_mapping_behind"
    for _ in range(3):
        mapping_pass()
    node.select(CHAIN_PAY)
    accept(node)
    assert KeyValueStore.get(INCOMPLETE_KEY) == ""


def test_a_covered_mapping_records_its_coverage_view_from_the_first_pass(node):
    """
    A mapper that never had a gap still records coverage_address_mapping = "", so /ready lists address_mapping as
    complete instead of omitting it. Mutation: the previous rule (absent read as "") fails it. Same as the Rust test.
    """
    ingest(node, "B1", "B2")
    mapping_pass()
    assert KeyValueStore.get("coverage_address_mapping") == ""


def test_two_batches_completing_out_of_order(node):
    ingest(node, "B1", "B2", "B3", "B4")
    node.select(CHAIN_PAY)
    first = node.delta(GENESIS)
    node.select(CHAIN_SPEND)
    second = node.delta(h("B3"))

    def apply_from(delta, start):
        with session_maker() as s:
            result = apply_virtual_chain_response(s, delta, start)
            s.commit()
        return result

    assert apply_from(second, h("B3")) is None  # completed first: its predecessor is not applied
    assert snapshot()["accepted"] == {}
    assert apply_from(first, GENESIS) == h("B3")
    assert apply_from(second, h("B3")) == h("B4")
    assert apply_from(first, GENESIS) is None  # late duplicate cannot move the cursor back
    check(node)


def test_second_updater_waits_for_the_first(node):
    ingest(node, "B1", "B2", "B3")
    node.select(CHAIN_PAY)
    delta = node.delta(GENESIS)
    with session_maker() as first, session_maker() as second:
        assert apply_virtual_chain_response(first, delta, GENESIS) == h("B3")
        second.execute(text("SET LOCAL lock_timeout = '200ms'"))
        with pytest.raises(OperationalError, match="lock timeout"):
            apply_virtual_chain_response(second, delta, GENESIS)
        second.rollback()
        first.commit()
        assert apply_virtual_chain_response(second, delta, GENESIS) is None
    check(node)


def test_acceptance_refuses_a_snapshot_that_could_predate_the_lock(node):
    ingest(node, "B1", "B2", "B3")
    node.select(CHAIN_PAY)
    with session_maker() as s:
        s.execute(text("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ"))
        with pytest.raises(RuntimeError, match="READ COMMITTED"):
            apply_virtual_chain_response(s, node.delta(GENESIS), GENESIS)
    assert snapshot()["cursor"] == GENESIS


def test_a_second_indexer_process_is_refused(node):
    import dbsession
    dbsession.hold_writer_lock()
    first = dbsession._writer_connection
    try:
        with pytest.raises(RuntimeError, match="another indexer"):
            dbsession.hold_writer_lock()  # what a second process would do: another connection, same lock
    finally:
        first.invalidate()  # process exit: the server session ends
    dbsession.hold_writer_lock()
    dbsession.check_writer_lock()
    ingest(node, "B1")  # writes while the lock is held

    # the lock's session ends (server restart, network cut): every writer stops before writing
    dbsession._writer_connection.invalidate()
    try:
        with pytest.raises(RuntimeError, match="writer lock lost"):
            ingest(node, "B2")
        with pytest.raises(RuntimeError, match="writer lock lost"):
            mapping_pass()
        with pytest.raises(RuntimeError, match="writer lock lost"):
            asyncio.run(VirtualChainProcessor(node, None).yield_to_database())
    finally:
        dbsession._writer_connection = dbsession._writer_owner = None
    assert snapshot()["raw"] == {h("cb1")}


REPLACEMENT = r"""
import os, sys
sys.path.insert(0, os.getcwd())
import dbsession
from helper import KeyValueStore
dbsession.hold_writer_lock()
KeyValueStore.set("probe", "replacement")
print("REPLACED", flush=True)
"""


def start_replacement():
    """A replacement indexer process: it takes the writer lock and writes (through the fenced commit)."""
    import os
    import subprocess
    import sys
    return subprocess.Popen([sys.executable, "-B", "-c", REPLACEMENT], cwd=os.path.dirname(os.path.dirname(__file__)),
                            stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)


def lose_writer_lock():
    """The lock's server session ends (network cut, server-side kill) while this process does not notice."""
    import time
    import dbsession
    pid = dbsession._writer_connection.execute(text("SELECT pg_backend_pid()")).scalar()
    dbsession._writer_connection.commit()
    with dbsession.engine.connect() as admin:
        admin.execute(text("SELECT pg_terminate_backend(:pid)"), {"pid": pid})
        for _ in range(500):
            if not admin.execute(text("SELECT count(*) FROM pg_stat_activity WHERE pid = :pid"), {"pid": pid}).scalar():
                return
            admin.rollback()
            time.sleep(0.01)
    raise AssertionError("the lock session did not end")


@pytest.fixture
def writer():
    import dbsession
    dbsession.hold_writer_lock()
    connection = dbsession._writer_connection
    yield dbsession
    connection.invalidate()
    dbsession._writer_connection = None
    if hasattr(dbsession, "_writer_owner"):
        dbsession._writer_owner = None


def test_a_stale_writer_never_commits_after_its_replacement_started(node, writer):
    """
    Regression: ownership was checked before a write transaction, not at its commit. A transaction in flight when the
    lock session ended could commit after a replacement process had taken the lock and written.
    """
    ingest(node, "B1")
    with session_maker() as stale:
        KeyValueStore.set("probe_stale", "stale", session=stale)  # this process's write, in flight
        lose_writer_lock()
        replacement = start_replacement()
        out, err = replacement.communicate(timeout=30)
        assert replacement.returncode == 0 and "REPLACED" in out, err
        with pytest.raises(RuntimeError, match="writer lock lost"):
            stale.commit()
    assert (KeyValueStore.get("probe"), KeyValueStore.get("probe_stale")) == ("replacement", None)
    with pytest.raises(RuntimeError, match="writer lock lost"):
        ingest(node, "B2")  # every later write of the stale process is refused as well
    assert snapshot()["raw"] == {h("cb1")}


def test_a_replacement_waits_for_a_write_already_past_its_ownership_check(node, writer):
    """
    The window between a transaction's ownership check and its COMMIT: the replacement takes the lock but cannot
    pass the write fence until that transaction ends, so the stale commit is ordered before every replacement write.
    """
    import time
    with writer.engine.connect() as inflight:
        inflight.execute(text("SELECT pg_advisory_xact_lock_shared(:id)"), {"id": writer.WRITE_FENCE_ID})
        assert writer._owned(inflight)  # what fence_write checks; COMMIT has not been sent yet
        inflight.execute(text("INSERT INTO vars (key, value) VALUES ('probe', 'stale')"))
        lose_writer_lock()
        replacement = start_replacement()
        for _ in range(500):
            if inflight.execute(text("SELECT count(*) FROM pg_locks WHERE locktype = 'advisory' AND NOT granted "
                                     "AND ((classid::bigint << 32) | objid::bigint) = :id"),
                                {"id": writer.WRITE_FENCE_ID}).scalar():
                break
            time.sleep(0.01)
        else:
            raise AssertionError("the replacement did not wait for the write fence")
        assert replacement.poll() is None  # it holds the writer lock and waits for the in-flight transaction
        inflight.commit()
    out, err = replacement.communicate(timeout=30)
    assert replacement.returncode == 0 and "REPLACED" in out, err
    assert KeyValueStore.get("probe") == "replacement"


class StarterOnly:
    """The writer-lock connection, refusing any use after the lock is taken (only its liveness flags are read)."""

    def __init__(self, connection):
        self._connection = connection

    invalidated = property(lambda self: self._connection.invalidated)
    closed = property(lambda self: self._connection.closed)

    def invalidate(self):
        self._connection.invalidate()

    def __getattr__(self, name):
        import threading
        raise AssertionError(f"writer-lock connection used ({name}) by thread {threading.current_thread().name}")


def test_overlapping_mapper_and_raw_writers_never_share_the_lock_connection(node, writer):
    """
    Regression: every writer checked the lock on the one dedicated SQLAlchemy Connection, from the mapper thread and
    the asyncio loop at once; a Connection is not safe to share between threads. Ownership is checked on each
    writer's own connection, so the lock connection is not touched after it is taken.
    """
    import threading
    writer._writer_connection = StarterOnly(writer._writer_connection)
    errors, done = [], threading.Event()

    def mapper():
        try:
            while not done.is_set():
                mapping_pass()
        except Exception as exc:  # noqa: BLE001 - reported below
            errors.append(exc)

    thread = threading.Thread(target=mapper, name="TxAddrMappingUpdater")
    thread.start()
    try:
        for name in ("B1", "B2", "B3", "B4", "B5"):
            ingest(node, name)
    finally:
        done.set()
        thread.join(30)
    assert errors == []
    node.select(CHAIN_SPEND + [("B5", ["late"])])
    accept(node)
    assert mapping_pass() == expected(node).address_mapping()


def test_schema_outside_the_known_range_is_refused(node):
    """G9.1: the writer opens only the schema it was built for; an older or a newer (unknown) migration is refused."""
    import dbsession
    with pytest.raises(RuntimeError, match="api migrate"):
        dbsession.require_schema()  # reset_schema applies the SQL without goose's version table
    with dbsession.engine.begin() as c:
        c.execute(text("CREATE TABLE goose_db_version (id serial PRIMARY KEY, version_id bigint NOT NULL, "
                       "is_applied boolean NOT NULL, tstamp timestamp DEFAULT now())"))
        c.execute(text("INSERT INTO goose_db_version (version_id, is_applied) "
                       "SELECT v, true FROM generate_series(0, :n) v"), {"n": dbsession.REQUIRED_SCHEMA_VERSION - 1})
    with pytest.raises(RuntimeError, match="api migrate"):
        dbsession.require_schema()
    with dbsession.engine.begin() as c:
        c.execute(text("INSERT INTO goose_db_version (version_id, is_applied) VALUES (:n, true)"),
                  {"n": dbsession.REQUIRED_SCHEMA_VERSION})
    assert dbsession.require_schema() == dbsession.REQUIRED_SCHEMA_VERSION
    before = snapshot()
    with dbsession.engine.begin() as c:  # a newer release migrated this database
        c.execute(text("INSERT INTO goose_db_version (version_id, is_applied) VALUES (:n, true)"),
                  {"n": dbsession.REQUIRED_SCHEMA_VERSION + 1})
    with pytest.raises(RuntimeError, match="newer than this indexer"):
        dbsession.require_schema()
    assert snapshot() == before


def test_small_batches_match_one_batch(node, monkeypatch):
    monkeypatch.setattr(vcp_module, "MAX_ACCEPTED_BLOCKS_PER_BATCH", 1)
    ingest(node, "B1", "B2", "B3", "B4")
    node.select(CHAIN_SPEND)
    accept(node)
    monkeypatch.undo()
    check(node)


def test_final_batch_below_threshold_reaches_accepted_state(node, monkeypatch):
    """Five blocks never fill a cluster; the idle poll stores them and runs acceptance without later blocks."""
    import BlocksProcessor as bp_module
    real_sleep = asyncio.sleep
    monkeypatch.setattr(bp_module.asyncio, "sleep", lambda _: real_sleep(0))
    names = ["B1", "B2", "B3", "B4", "B5"]
    node.observed = list(names)
    node.select(CHAIN_SPEND + [("B5", ["late"])])
    processor = BlocksProcessor(node)
    updater = VirtualChainProcessor(node, GENESIS)

    async def on_commit(_):
        await updater.yield_to_database()
    processor.on_commited += on_commit

    async def run():
        task = asyncio.create_task(processor.loop(GENESIS))
        for _ in range(300):
            await real_sleep(0.01)
            if durable_cursor() == h("B5"):
                break
        task.cancel()

    asyncio.run(run())
    monkeypatch.undo()
    check(node)


class Endpoint:
    """One RPC endpoint serving the plan, with its own identity facts (G7.3)."""

    def __init__(self, node, name, network="test", hidden=(), daa=1_000, pruning_daa=0):
        self.node, self.kaspad_host, self.kaspad_port = node, name, "1"
        self.network, self.hidden, self.daa, self.pruning_daa = network, {h(n) for n in hidden}, daa, pruning_daa
        self.up, self.node_id, self.during_request = True, name, None
        self.sink, self.sink_daa = h(f"sink-{name}"), daa  # its only DAG tip (its sink), at the virtual's DAA score

    def stream(self, timeout=60):
        return fake_stream(self, timeout)

    async def ping(self):
        self.is_synced = self.is_utxo_indexed = self.up
        self.p2p_id = self.node_id
        return self.up and {"getInfoResponse": {"p2pId": self.node_id}}

    async def request(self, command, params=None, timeout=60, retry=0):
        if command == "getBlockDagInfoRequest":
            return {"getBlockDagInfoResponse": {"networkName": self.network, "pruningPointHash": h("B2"),
                                                "virtualDaaScore": str(self.daa), "tipHashes": [self.sink]}}
        if command == "getBlockRequest" and params["hash"] == self.sink:
            return {"getBlockResponse": {"block": {"header": {"daaScore": str(self.sink_daa), "blueWork": "1"},
                                                   "verboseData": {"hash": self.sink}}}}
        if command == "getBlockRequest":
            known = {GENESIS} | {h(n) for n in self.node.observed} - self.hidden
            if params["hash"] not in known:
                return {"getBlockResponse": {"error": {"message": "block not found"}}}
            if params.get("includeTransactions"):
                return await self.node.request(command, params, timeout)
            return {"getBlockResponse": {"block": {"header": {"daaScore": str(self.pruning_daa)},
                                                   "verboseData": {"hash": params["hash"]}}}}
        if self.during_request:
            self.during_request(self)
        return await self.node.request(command, params, timeout)


def via(endpoints):
    c = KaspadMultiClient([])
    c.kaspads, c.identity, c.stored_block = list(endpoints), KeyValueStore.anchor, KeyValueStore.block_stored
    asyncio.run(c.initialize_all())
    return VirtualChainProcessor(c, None)


def test_failover_never_mixes_chains_or_resets_the_cursor(node):
    ingest(node, "B1", "B2", "B3", "B4")
    node.select(CHAIN_PAY)
    primary = Endpoint(node, "primary")
    asyncio.run(via([primary]).yield_to_database())
    applied = snapshot()
    assert applied["cursor"] == h("B3")

    node.select(CHAIN_SPEND)
    primary.up = False
    for secondary, reason in [(Endpoint(node, "behind", hidden=("B3", "B4"), daa=2), "source_lagging"),
                              (Endpoint(node, "other", network="other"), "source_wrong_chain"),
                              (Endpoint(node, "pruned", hidden=("B3",), pruning_daa=10), "source_history_unavailable")]:
        with pytest.raises(NoAvailableKaspadError):
            asyncio.run(via([primary, secondary]).yield_to_database())
        assert snapshot() == dict(applied, incomplete=reason)

    asyncio.run(via([primary, Endpoint(node, "secondary")]).yield_to_database())
    check(node)


def test_source_replaced_while_a_batch_is_in_flight(node):
    ingest(node, "B1", "B2", "B3")
    node.select(CHAIN_PAY)
    endpoint = Endpoint(node, "primary")

    def replaced(e):  # another chain's node answers at the same address from now on
        e.node_id, e.network = "other-node", "other"
    endpoint.during_request = replaced
    with pytest.raises(NoAvailableKaspadError):
        asyncio.run(via([endpoint]).yield_to_database())
    st = snapshot()
    assert (st["accepted"], st["cursor"], st["incomplete"]) == ({}, GENESIS, "source_wrong_chain")

    endpoint.during_request, endpoint.network = None, "test"
    asyncio.run(via([endpoint]).yield_to_database())
    check(node)


class AcceptanceErrorEndpoint(Endpoint):
    """A verified endpoint answering the selected-chain delta with a source-local error (transitional IBD state)."""

    async def request(self, command, params=None, timeout=60, retry=0):
        if command == "getVirtualSelectedParentChainFromBlockRequest":
            self.rejected = getattr(self, "rejected", 0) + 1
            return {"getVirtualSelectedParentChainFromBlockResponse": {
                "error": {"message": "consensus is currently in a transitional ibd state"}}}
        return await super().request(command, params, timeout, retry)


def test_acceptance_error_on_one_verified_endpoint_is_served_by_another(node, monkeypatch):
    """
    Review P2: verified A refuses the delta for a source-local reason while verified B can serve it at the same durable
    cursor. Before, A's error reached the acceptance pass (coverage incomplete, nothing applied) and every later poll
    chose A first again. Now the same bounded operation asks B: exactly one acceptance/cursor commit; with every
    endpoint refusing, the monetary state is unchanged and the pass fails closed.
    """
    ingest(node, "B1", "B2", "B3", "B4")
    node.select(CHAIN_PAY)
    asyncio.run(via([Endpoint(node, "primary")]).yield_to_database())
    kept = snapshot()
    node.select(CHAIN_SPEND)
    commits, real_apply = [], vcp_module.apply_virtual_chain_response
    monkeypatch.setattr(vcp_module, "apply_virtual_chain_response",
                        lambda s, response, start: commits.append(real_apply(s, response, start)) or commits[-1])

    refusing = [AcceptanceErrorEndpoint(node, "a"), AcceptanceErrorEndpoint(node, "b")]
    with pytest.raises(NoAvailableKaspadError, match="transitional ibd state"):
        asyncio.run(via(refusing).yield_to_database())
    assert snapshot() == dict(kept, incomplete="acceptance_rpc_unavailable")  # nothing applied, not empty success
    assert commits == [] and all(e.rejected for e in refusing)

    ibd = AcceptanceErrorEndpoint(node, "a")
    asyncio.run(via([ibd, Endpoint(node, "b")]).yield_to_database())
    assert ibd.rejected == 1 and commits == [h("B4")]  # one acceptance/cursor commit, from B
    st = check(node)
    assert (st["cursor"], st["incomplete"]) == (h("B4"), "")


class BehindEndpoint(Endpoint):
    """
    Same chain, serves every stored block header (the cursor included), but its processed selected sink is behind:
    its selected-chain delta is computed to its own sink on its own, shorter competing chain.
    """

    def __init__(self, node, name, chain, sink_daa, **kwargs):
        super().__init__(node, name, **kwargs)
        self.chain, self.sink_daa, self.deltas = chain, sink_daa, 0

    async def request(self, command, params=None, timeout=60, retry=0):
        if command == "getVirtualSelectedParentChainFromBlockRequest":
            self.deltas += 1
            view = PlanNode(self.node.identity)
            view.observed = self.node.observed
            view.select(self.chain)
            return await view.request(command, params, timeout)
        return await super().request(command, params, timeout, retry)


def test_a_source_with_the_cursor_header_but_a_behind_sink_cannot_rewind_money(node):
    """
    Review P1 4915605673: A serves the cursor header B4 but its processed sink is B3b (DAA 3 < cursor DAA 4), on a
    shorter competing chain; its delta from B4 removes B4 and B3 and adds B3b, which is stored: applying it would undo
    spend (and re-accept pay at B3b). A was admitted on the header alone. Now A is lagging, never asked for the delta,
    and cannot clear coverage; current B serves the delta with the exact stored effects. A source admitted earlier
    whose sink falls behind is refused at request time, on its own stream.
    """
    ingest(node, "B1", "B2", "B3", "B3b", "B4")
    node.select(CHAIN_SPEND)
    asyncio.run(via([Endpoint(node, "current")]).yield_to_database())
    applied = check(node)
    assert applied["cursor"] == h("B4")
    shorter = [("B1", []), ("B2", ["cb1"]), ("B3b", ["pay"])]

    behind = BehindEndpoint(node, "behind", shorter, sink_daa=3)
    with pytest.raises(NoAvailableKaspadError):
        asyncio.run(via([behind]).yield_to_database())
    assert behind.state == "lagging" and behind.deltas == 0
    assert snapshot() == dict(applied, incomplete="source_lagging")  # no rewind; coverage not cleared

    behind = BehindEndpoint(node, "behind", shorter, sink_daa=3)
    asyncio.run(via([behind, Endpoint(node, "current")]).yield_to_database())
    assert behind.deltas == 0
    assert snapshot() == applied
    check(node)

    # admitted while current, then behind at request time (e.g. restarted into header-first IBD)
    behind = BehindEndpoint(node, "behind", shorter, sink_daa=1_000)
    updater = via([behind, Endpoint(node, "current")])
    assert behind.state == "ok"
    behind.sink_daa = 3
    asyncio.run(updater.yield_to_database())
    assert behind.deltas == 0 and behind.state == "lagging"
    assert snapshot() == applied
    check(node)


def run_indexer(node, until, events=(), start=None):
    """
    Runs the real raw loop with the coalescing acceptance wake-up from the durable cursor (or ``start``) on a simulated
    clock. ``events`` are (simulated second, change to the plan). Returns the simulated second at which until() holds;
    the run is then cancelled like a killed process (queued, uncommitted blocks are lost).
    """
    import BlocksProcessor as bp_module
    clock, real_sleep, pending = [0.0], asyncio.sleep, sorted(events, key=lambda e: e[0])

    async def sleep(seconds):
        for _ in range(5):  # tasks ready now (the acceptance pass) run before simulated time moves on
            await real_sleep(0)
        clock[0] += seconds
        await real_sleep(0)

    async def run():
        processor, updater = BlocksProcessor(node), VirtualChainProcessor(node, None)
        processor.on_commited += updater.on_blocks_committed
        task = asyncio.create_task(processor.loop(start or durable_cursor()))
        try:
            seen = None
            for _ in range(20_000):
                await real_sleep(0)
                if task.done():
                    task.result()  # a crash in the raw loop ends the run like a dead process
                while pending and pending[0][0] <= clock[0]:
                    pending.pop(0)[1]()
                if clock[0] != seen:
                    seen = clock[0]
                    if until():
                        return clock[0]
            raise AssertionError(f"not reached by simulated second {clock[0]}")
        finally:
            task.cancel()
            await asyncio.gather(task, *([updater._task] if updater._task else []), return_exceptions=True)

    with pytest.MonkeyPatch.context() as m:
        m.setattr(bp_module.asyncio, "sleep", sleep)
        m.setattr(bp_module, "_now", lambda: clock[0])
        return asyncio.run(run())


def serve(node, *names, chain=None):
    def change():
        node.observed += [n for n in names if n not in node.observed]
        if chain is not None:
            node.select(chain)
    return change


def cursor_at(name):
    return lambda: durable_cursor() == h(name)


@pytest.mark.parametrize("traffic", [0, 12], ids=["quiet", "one-block-per-poll"])
def test_final_payment_is_applied_within_the_flush_bound(node, monkeypatch, traffic):
    """
    A last payment needs no unrelated later blocks. With traffic that never leaves a poll idle and never fills a
    cluster (as before sync, where a cluster is 3,600 blocks), the queue-age bound stores it.
    """
    import BlocksProcessor as bp_module
    from BlocksProcessor import FLUSH_BOUND_SECONDS
    monkeypatch.setattr(bp_module, "CLUSTER_SIZE_SYNCED", 1_000)
    node.observed, added_at = ["B1", "B2", "B3"], 100
    node.select(CHAIN_PAY)
    events = [(added_at, serve(node, "B4", chain=CHAIN_SPEND))]
    events += [(added_at + 3 * (i + 1), serve(node, f"F{i}")) for i in range(traffic)]
    latency = run_indexer(node, cursor_at("B4"), events) - added_at
    print(f"measured flush+acceptance latency ({traffic} later blocks): {latency} simulated s")
    assert latency <= FLUSH_BOUND_SECONDS
    ingest(node, *node.observed)  # what was served but still queued when the run stopped (a restart stores it)
    check(node)


def test_anticone_order_and_tip_lag_never_report_a_gap(node, monkeypatch):
    """
    Regression (pilot at target_bps 10, /ready stuck on missing_accepting_block while mining ran): the node lists the
    sink's anticone children first, and the chain keeps growing past what the raw loop has fetched. Clusters are
    stored ancestors first, and the acceptance pass that runs between commits and polls never reports a gap.
    """
    import BlocksProcessor as bp_module
    for i, name in enumerate(("B1", "B2", "B3", "B4")):
        b = {**PLAN[name], "header": {**PLAN[name]["header"], "blueWork": format(i + 1, "x")}}
        monkeypatch.setitem(PLAN, name, b)
    monkeypatch.setattr(bp_module, "CLUSTER_SIZE_INITIAL", 2)  # B1+B2, then B3 alone: a split between B4 and B3
    reasons, stored_order = [], []
    real_set_coverage, real_add = KeyValueStore.set_coverage, BlocksProcessor._add_blocks
    monkeypatch.setattr(KeyValueStore, "set_coverage",
                        lambda view, reason, session=None: (reasons.append((view, reason)),
                                                            real_set_coverage(view, reason, session))[1])
    monkeypatch.setattr(BlocksProcessor, "_add_blocks",
                        lambda self, s: (stored_order.extend(b.hash for b in self.blocks_to_add), real_add(self, s))[1])
    node.observed = ["B1", "B2", "B4", "B3"]  # B4 before its parent B3, as in the node's anticone listing
    node.select(CHAIN_SPEND)
    run_indexer(node, cursor_at("B4"))
    assert stored_order.index(h("B3")) < stored_order.index(h("B4"))
    assert ("acceptance", "missing_accepting_block") not in reasons, reasons
    assert KeyValueStore.get(INCOMPLETE_KEY) == ""
    check(node)


def test_acceptance_change_during_backfill(node):
    reset_schema()
    KeyValueStore.initialize_chain_identity("test", GENESIS, True, target_daa=4, expected_genesis=GENESIS)
    assert KeyValueStore.get(INCOMPLETE_KEY) == "backfill_in_progress"
    node.observed = ["B1", "B2", "B3", "B3b", "B4"]
    node.select(CHAIN_PAY)
    reorged = [("B1", []), ("B2", ["cb1"]), ("B3b", ["pay"])]
    run_indexer(node, cursor_at("B3"))
    oracle = expected(node)  # what the walk from Genesis observed, Genesis included
    assert KeyValueStore.get(INCOMPLETE_KEY) == "backfill_in_progress"  # DAA 3 < target 4

    # the selected chain changes while the backfill is still short of its target
    run_indexer(node, cursor_at("B3b"), [(0, lambda: node.select(reorged))])
    assert KeyValueStore.get(INCOMPLETE_KEY) == "backfill_in_progress"
    oracle.observe_chain(node.chain)

    run_indexer(node, cursor_at("B4"), [(0, lambda: node.select(CHAIN_SPEND))])
    assert KeyValueStore.get(INCOMPLETE_KEY) == ""  # target reached: the backfill view is complete
    oracle.observe_chain(node.chain)
    assert oracle.removed == oracle.reaccepted == {h("pay")}
    check(node, oracle)


def test_stationary_tip_backfill_uses_reachable_sink_daa_below_virtual_daa(node):
    """A stopped miner must not leave /ready incomplete when the selected-chain sink is fully applied."""
    reset_schema()
    sink_daa = int(PLAN["B4"]["header"]["daaScore"])
    KeyValueStore.initialize_chain_identity("test", GENESIS, True, target_daa=sink_daa, expected_genesis=GENESIS)
    ingest(node, "B1", "B2", "B3", "B4")
    node.select(CHAIN_SPEND)
    dag = asyncio.run(node.request("getBlockDagInfoRequest"))["getBlockDagInfoResponse"]
    assert int(dag["virtualDaaScore"]) > sink_daa
    assert KeyValueStore.get(KeyValueStore.BACKFILL_TARGET_KEY) == str(sink_daa)

    # No more blocks arrive: the last real selected-chain block is the captured sink and must clear the gap.
    accept(node)
    assert durable_cursor() == h("B4")
    assert KeyValueStore.get("coverage_backfill") == ""
    assert KeyValueStore.get(INCOMPLETE_KEY) == ""
    before = snapshot()
    accept(node)  # an empty authoritative acceptance delta at the stationary tip
    assert snapshot() == before


def test_restart_during_cutover_and_duplicate_overlap(node, monkeypatch):
    node.observed = ["B1", "B2", "B3"]
    node.select(CHAIN_PAY)
    run_indexer(node, cursor_at("B3"))

    # killed during cutover: the overlap and the next block are fetched and queued, and their raw commit fails
    serve(node, "B4", chain=CHAIN_SPEND)()
    crash_at_commit(monkeypatch)
    with pytest.raises(Crash):
        run_indexer(node, lambda: False)
    monkeypatch.undo()
    assert durable_cursor() == h("B3") and h("spend") not in snapshot()["raw"]

    # restart from the durable cursor: overlapping blocks are fetched again and stored once
    run_indexer(node, cursor_at("B4"))
    before = snapshot()
    # a restart from the history start replays every block: a full duplicate overlap changes nothing
    run_indexer(node, lambda: snapshot()["raw"] == before["raw"] and durable_cursor() == h("B4"), start=GENESIS)
    assert snapshot() == before
    check(node)



def capabilities():
    import json
    return json.loads(KeyValueStore.get(KeyValueStore.CAPABILITIES_KEY))


def test_genesis_backed_history_claims_every_capability(node):
    ingest(node, "B1", "B2", "B3", "B4")
    node.select(CHAIN_SPEND)
    accept(node)
    mapping_pass()
    check(node)
    assert capabilities() == {"history_start_hash": GENESIS, "history_from_genesis": True,
                              "accepted_transactions": "complete", "address_history": "complete",
                              "current_funds": "indexed", "full_history_to_checkpoint": True}


def test_pruned_start_declares_its_range_and_never_invents_balances():
    """History from a pruning point (B2): cb1 and its reward output predate it."""
    reset_schema()
    node = PlanNode(identity=("test", h("B2"), False))
    KeyValueStore.initialize_chain_identity(*node.identity, expected_genesis=GENESIS)
    ingest(node, "B2", "B3", "B4")
    node.select([("B3", ["pay"]), ("B4", ["spend"])])
    accept(node)
    oracle = expected(node)
    st = check(node, oracle)
    assert oracle.spends_outside_history() == {(h("cb1"), 0): h("pay")}
    # the miner's spent pre-history output is neither an indexed balance nor a negative one
    assert st["balances"] == {ADDR_BOB: 29_000, ADDR_MINER: 19_000}
    assert (ADDR_MINER, h("pay"), True) not in st["history"]
    assert capabilities() == {"history_start_hash": h("B2"), "history_from_genesis": False,
                              "accepted_transactions": "complete_in_range", "address_history": "complete_in_range",
                              "current_funds": "unavailable", "full_history_to_checkpoint": False}


def header_only(name):
    """PLAN[name] as getBlocks serves it when only its header is stored (verboseData.isHeaderOnly, no body)."""
    b = PLAN[name]
    return {**b, "verboseData": {**b["verboseData"], "isHeaderOnly": True}, "transactions": []}


def count_get_blocks(node):
    calls, request = [], node.request

    async def counted(command, params=None, timeout=60, complete=None):
        if command == "getBlocksRequest":
            calls.append(params["lowHash"])
        return await request(command, params, timeout, complete)
    node.request = counted
    return calls


def test_header_only_body_is_not_archived_and_is_recovered_with_its_exact_appearances(node, monkeypatch):
    """
    A successful getBlocks response served B2dup (which repeats pay, already stored from B2) header-only. Before, the
    raw loop stored it as observed without its appearance, moved low_hash past it and acceptance reported complete
    coverage: the (pay, B2dup) appearance was lost for good. Now the walk waits before B2dup, acceptance applies only
    the stored prefix and reports raw_body_unavailable, and once the body is served the exact appearances are stored.
    """
    full = PLAN["B2dup"]
    monkeypatch.setitem(PLAN, "B2dup", header_only("B2dup"))
    node.observed = ["B1", "B2", "B2dup", "B3", "B4"]
    node.select(CHAIN_SPEND)
    gap = lambda: KeyValueStore.get(INCOMPLETE_KEY) == KeyValueStore.RAW_GAP_REASON  # noqa: E731
    run_indexer(node, lambda: durable_cursor() == h("B2") and gap())
    calls = count_get_blocks(node)
    run_indexer(node, lambda: len(calls) >= 5)  # a restart polling repeatedly still waits at the gap
    st = snapshot()
    assert set(calls) == {h("B2")}  # every request starts at the verified boundary, never past the gap
    assert (st["blocks"], st["cursor"], st["incomplete"]) == ({GENESIS, h("B1"), h("B2")}, h("B2"), "raw_body_unavailable")
    assert st["appearances"] == {(h("cb1"), h("B1")), (h("pay"), h("B2"))}
    assert KeyValueStore.get(KeyValueStore.RAW_GAP_KEY) == h("B2dup")
    assert capabilities()["accepted_transactions"] == "incomplete"

    monkeypatch.setitem(PLAN, "B2dup", full)  # the source now serves the body
    run_indexer(node, lambda: durable_cursor() == h("B4") and KeyValueStore.get(INCOMPLETE_KEY) == "")
    st = snapshot()
    assert st["appearances"] == {(h("cb1"), h("B1")), (h("pay"), h("B2")), (h("pay"), h("B2dup")),
                                 (h("spend"), h("B4"))}
    assert KeyValueStore.get(KeyValueStore.RAW_GAP_KEY) == ""
    check(node)

    # Already proven: B4 is now served header-only (pruned on this node) at the resume cursor; its stored body is
    # kept, it is no gap, and the walk continues to later blocks.
    monkeypatch.setitem(PLAN, "B4", header_only("B4"))
    node.observed.append("F0")
    run_indexer(node, lambda: h("F0") in snapshot()["blocks"])
    accept(node)
    st = snapshot()
    assert st["appearances"] == {(h("cb1"), h("B1")), (h("pay"), h("B2")), (h("pay"), h("B2dup")),
                                 (h("spend"), h("B4"))}
    assert st["incomplete"] == "" and not KeyValueStore.get(KeyValueStore.RAW_GAP_KEY)  # check() rebuilt the DB


def test_header_only_anchor_of_a_partial_history_is_its_boundary_not_a_gap(monkeypatch):
    """The pruning point a partial history starts at may be served header-only: its body precedes the range."""
    reset_schema()
    node = PlanNode(identity=("test", h("B1"), False))
    KeyValueStore.initialize_chain_identity(*node.identity, expected_genesis=GENESIS)
    monkeypatch.setitem(PLAN, "B1", header_only("B1"))
    node.observed = ["B1", "B2", "B3"]
    node.select([("B2", []), ("B3", ["pay"])])
    run_indexer(node, lambda: durable_cursor() == h("B3"))
    st = snapshot()
    assert st["blocks"] == {h("B1"), h("B2"), h("B3")}  # the anchor header, for endpoint verification
    assert st["appearances"] == {(h("pay"), h("B2"))}  # no appearance is invented for the anchor
    assert (st["incomplete"], KeyValueStore.get(KeyValueStore.RAW_GAP_KEY)) == ("", None)


class PrunedBodyEndpoint(Endpoint):
    """A synced, verified endpoint that keeps only the headers of `pruned`: getBlocks serves them header-only."""

    def __init__(self, node, name, pruned=(), **kwargs):
        super().__init__(node, name, **kwargs)
        self.pruned, self.pages = {h(n): n for n in pruned}, []  # pages: lowHash of every getBlocks it served
        self.lookups = []  # hash of every getBlock with transactions it was asked

    async def request(self, command, params=None, timeout=60, retry=0):
        response = await super().request(command, params, timeout, retry)
        if command == "getBlocksRequest":
            self.pages.append(params["lowHash"])
            page = response["getBlocksResponse"]
            page["blocks"] = [header_only(self.pruned[b]) if b in self.pruned else block
                              for b, block in zip(page["blockHashes"], page["blocks"])]
        if command == "getBlockRequest" and params.get("includeTransactions"):
            self.lookups.append(params["hash"])
            if params["hash"] in self.pruned and "block" in response["getBlockResponse"]:
                response["getBlockResponse"]["block"] = header_only(self.pruned[params["hash"]])
        return response


def sources(*endpoints):
    """The real verified multi-endpoint client over the given endpoints, bound to the index identity."""
    c = KaspadMultiClient([])
    c.kaspads, c.identity, c.stored_block = list(endpoints), KeyValueStore.anchor, KeyValueStore.block_stored
    c.expected_genesis = GENESIS
    asyncio.run(c.initialize_all())
    return c


def test_a_body_missing_on_one_verified_endpoint_is_fetched_from_another(node):
    """
    Regression (P1 on 930ada68): a synced pruned endpoint A is verified on header-only evidence and serves a successful
    getBlocks page with B2dup header-only. The operation preferred A every time and only an error moved it elsewhere,
    so the raw walk re-read A's incomplete page forever while archive B held the body. A page missing a required body
    now moves the same bounded operation to another verified endpoint; the gap is cleared only by the stored body.
    """
    node.observed = ["B1", "B2", "B2dup", "B3", "B4"]
    node.select(CHAIN_SPEND)
    pruned, archive = PrunedBodyEndpoint(node, "pruned", pruned=("B2dup",)), PrunedBodyEndpoint(node, "archive")
    archive.up = False  # first only the pruned endpoint is verified: the gap is recorded as before
    client = sources(pruned, archive)
    assert (pruned.state, archive.state) == ("ok", "unavailable")
    gap = lambda: KeyValueStore.get(INCOMPLETE_KEY) == KeyValueStore.RAW_GAP_REASON  # noqa: E731
    run_indexer(client, lambda: durable_cursor() == h("B2") and gap())
    st = snapshot()
    assert (st["blocks"], st["cursor"]) == ({GENESIS, h("B1"), h("B2")}, h("B2"))
    assert st["appearances"] == {(h("cb1"), h("B1")), (h("pay"), h("B2"))}
    assert KeyValueStore.get(KeyValueStore.RAW_GAP_KEY) == h("B2dup")
    assert archive.pages == []

    archive.up = True  # the archive comes back; the pruned endpoint is still verified and listed first
    run_indexer(client, lambda: durable_cursor() == h("B4") and KeyValueStore.get(INCOMPLETE_KEY) == "")
    assert archive.pages and set(archive.pages) <= {h("B2"), h("B4")}  # the archive served the page at the gap
    assert set(pruned.pages) <= {GENESIS, h("B2"), h("B4")}  # nobody was asked past the gap
    st = snapshot()
    assert st["blocks"] == {h(n) for n in node.observed}
    assert st["appearances"] == {(h("cb1"), h("B1")), (h("pay"), h("B2")), (h("pay"), h("B2dup")),
                                 (h("spend"), h("B4"))}
    assert KeyValueStore.get(KeyValueStore.RAW_GAP_KEY) == ""  # cleared with the durable body
    assert capabilities()["accepted_transactions"] == "complete"
    check(node)


def test_a_body_missing_on_every_verified_endpoint_stays_a_recorded_gap(node):
    """Every verified endpoint is asked for the body; when none serves it, the walk waits at the verified boundary."""
    node.observed = ["B1", "B2", "B2dup", "B3", "B4"]
    node.select(CHAIN_SPEND)
    first, second = (PrunedBodyEndpoint(node, n, pruned=("B2dup",)) for n in ("first", "second"))
    client = sources(first, second)
    gap = lambda: KeyValueStore.get(INCOMPLETE_KEY) == KeyValueStore.RAW_GAP_REASON  # noqa: E731
    run_indexer(client, lambda: durable_cursor() == h("B2") and gap())
    first.pages, second.pages = [], []
    run_indexer(client, lambda: len(first.pages) >= 3)  # a restart polling repeatedly from the cursor
    assert set(first.pages) == set(second.pages) == {h("B2")}  # both asked, never past the gap
    assert len(second.pages) >= len(first.pages) - 1  # each poll asks the second one too, then stops (bounded)
    st = snapshot()
    assert (st["blocks"], st["cursor"], st["incomplete"]) == ({GENESIS, h("B1"), h("B2")}, h("B2"), "raw_body_unavailable")
    assert st["appearances"] == {(h("cb1"), h("B1")), (h("pay"), h("B2"))}
    assert KeyValueStore.get(KeyValueStore.RAW_GAP_KEY) == h("B2dup")
    assert capabilities()["accepted_transactions"] == "incomplete"


class OmittingEndpoint(PrunedBodyEndpoint):
    """
    A same-chain verified endpoint whose valid getBlocks pages do not list `omitted` (another sink or anticone) or,
    with singleton, list only the requested low hash (the inclusive quiet page).
    """

    def __init__(self, node, name, omitted=(), singleton=False, **kwargs):
        super().__init__(node, name, **kwargs)
        self.omitted, self.singleton = {h(n) for n in omitted}, singleton

    async def request(self, command, params=None, timeout=60, retry=0):
        response = await super().request(command, params, timeout, retry)
        page = response.get("getBlocksResponse")
        if command == "getBlocksRequest" and not page.get("error"):
            kept = [(b, block) for b, block in zip(page["blockHashes"], page["blocks"])
                    if b not in self.omitted][:1 if self.singleton else None]
            page["blockHashes"], page["blocks"] = [b for b, _ in kept], [block for _, block in kept]
        if command == "getBlockRequest" and params["hash"] in self.omitted:  # another DAG: it does not know the block
            return {"getBlockResponse": {"error": {"message": "block not found"}}}
        return response


@pytest.mark.parametrize("singleton", [False, True], ids=["omits-the-block", "singleton-low"])
def test_a_page_that_omits_an_owed_body_never_discharges_the_gap(node, singleton):
    """
    Review (matching #98 P1 4915559065): A serves B2dup (a duplicate appearance of pay) header-only; B is a verified
    same-chain endpoint whose valid page simply does not list B2dup, or lists only the low hash. Accepting B's page as
    recovery let the walk move past B2dup and lose (pay, B2dup) for good. The owed hash is carried across endpoints and
    restarts: the gap stays recorded and low_hash never passes it until a peer serves B2dup's body.
    """
    node.observed = ["B1", "B2", "B2dup", "B3", "B4"]
    node.select(CHAIN_SPEND)
    pruned = PrunedBodyEndpoint(node, "pruned", pruned=("B2dup",))
    other = OmittingEndpoint(node, "other", omitted=("B2dup",), singleton=singleton)
    client = sources(pruned, other)
    gap = lambda: KeyValueStore.get(INCOMPLETE_KEY) == KeyValueStore.RAW_GAP_REASON  # noqa: E731
    run_indexer(client, lambda: durable_cursor() == h("B2") and gap())
    assert set(pruned.pages) | set(other.pages) == {GENESIS}  # the walk never moved past the gap
    assert other.pages  # the other endpoint was asked, and its page did not discharge the gap

    for _ in range(2):  # across restarts (a new BlocksProcessor resumes from the cursor and the recorded gap)
        pruned.pages, other.pages = [], []
        run_indexer(client, lambda: len(pruned.pages) >= 3)
        assert set(pruned.pages) == set(other.pages) == {h("B2")}
        st = snapshot()
        assert (st["blocks"], st["cursor"], st["incomplete"]) == (
            {GENESIS, h("B1"), h("B2")}, h("B2"), "raw_body_unavailable")
        assert st["appearances"] == {(h("cb1"), h("B1")), (h("pay"), h("B2"))}
        assert KeyValueStore.get(KeyValueStore.RAW_GAP_KEY) == h("B2dup")

    other.omitted, other.singleton = set(), False  # the other endpoint now has B2dup with its body
    run_indexer(client, lambda: durable_cursor() == h("B4") and KeyValueStore.get(INCOMPLETE_KEY) == "")
    st = snapshot()
    assert st["appearances"] == {(h("cb1"), h("B1")), (h("pay"), h("B2")), (h("pay"), h("B2dup")),
                                 (h("spend"), h("B4"))}
    assert KeyValueStore.get(KeyValueStore.RAW_GAP_KEY) == ""
    check(node)


def owed():
    """The durable body obligations: RAW_GAP_KEY holds every owed block hash, sorted and joined by ","."""
    return {b for b in (KeyValueStore.get(KeyValueStore.RAW_GAP_KEY) or "").split(",") if b}


def test_a_different_gap_never_replaces_an_owed_body_across_restarts(node):
    """
    Review P1 (4917515563): A serves B2dup (X, a duplicate appearance of pay) header-only. After a restart, B is the
    verified source: its valid page omits X and serves the later B7 (Y) header-only. RAW_GAP_KEY held one hash, so Y
    replaced X; the next restart remembered only Y, B served Y's body while still omitting X, the gap cleared and
    acceptance certified a history without (pay, B2dup). Every owed hash is now kept until its own block is committed.
    """
    X, Y = h("B2dup"), h("B7")
    node.observed = ["B1", "B2", "B3", "B4", "B2dup"]
    node.select(CHAIN_SPEND)
    a = PrunedBodyEndpoint(node, "a", pruned=("B2dup",))
    b = OmittingEndpoint(node, "b", omitted=("B2dup",), pruned=("B7",))
    b.up = False
    client = sources(a, b)
    gap = lambda: KeyValueStore.get(INCOMPLETE_KEY) == KeyValueStore.RAW_GAP_REASON  # noqa: E731
    run_indexer(client, lambda: durable_cursor() == h("B4") and gap())
    assert owed() == {X}

    # B's page names a different gap (B7 is a later block of its DAG); the process is killed right after that report
    node.observed.insert(node.observed.index("B2dup"), "B7")
    a.up, b.up = False, True
    asyncio.run(client.initialize_all())
    run_indexer(client, lambda: Y in owed())
    assert owed() == {X, Y} and gap()

    # restart: B now serves Y with its body but still omits X; X stays owed and the walk does not pass it
    b.pruned, b.pages = {}, []
    run_indexer(client, lambda: len(b.pages) >= 3)
    st = snapshot()
    assert owed() == {X, Y}
    assert (st["cursor"], st["incomplete"]) == (h("B4"), "raw_body_unavailable")
    assert (h("pay"), X) not in st["appearances"]
    assert capabilities()["accepted_transactions"] == "incomplete"

    # restart: A serves Y's body, X still header-only: Y alone is recovered and committed, X stays owed
    a.up, b.up = True, False
    asyncio.run(client.initialize_all())
    run_indexer(client, lambda: (h("junk"), Y) in snapshot()["appearances"] and gap())
    st = snapshot()
    assert KeyValueStore.get(KeyValueStore.RAW_GAP_KEY) == X  # one owed hash: the single-hash value
    assert (st["cursor"], st["incomplete"]) == (h("B4"), "raw_body_unavailable")
    assert (h("pay"), X) not in st["appearances"]

    a.pruned = {}  # X's body is served: both are stored with their exact appearances
    run_indexer(client, lambda: (h("pay"), X) in snapshot()["appearances"] and KeyValueStore.get(INCOMPLETE_KEY) == "")
    st = snapshot()
    assert KeyValueStore.get(KeyValueStore.RAW_GAP_KEY) == ""
    assert st["appearances"] == {(h("cb1"), h("B1")), (h("pay"), h("B2")), (h("pay"), X), (h("spend"), h("B4")),
                                 (h("junk"), Y)}
    assert capabilities()["accepted_transactions"] == "complete"
    check(node)


def owe(*names):
    """Durable state of a raw walk that ran ahead of acceptance and recorded these blocks' bodies as owed."""
    KeyValueStore.set(KeyValueStore.RAW_GAP_KEY, ",".join(sorted(h(n) for n in names)))
    KeyValueStore.set_coverage("acceptance", KeyValueStore.RAW_GAP_REASON)


def test_an_owed_body_beyond_the_first_bounded_page_is_recovered_from_one_healthy_archive(node):
    """
    Review P1 (4917788666): raw ran ahead of acceptance and recorded X (B2dup) on a later page. The restart is at the
    earlier durable cursor B2; getBlocks pages are bounded, so the first complete page B2..B4 omits X and only the
    page from L=B4 lists it. Treating that omission as a gap repeated page one forever on a fully healthy archive. The
    owed body is now looked up by hash on the verified endpoint; it stays owed until its block commits.
    """
    X = h("B2dup")
    node.observed, node.page_limit = ["B1", "B2", "B3", "B4", "B2dup"], 3
    ingest(node, "B1", "B2", "B3", "B4")
    node.select(CHAIN_PAY[:2])
    accept(node)
    assert durable_cursor() == h("B2")
    owe("B2dup")
    node.select(CHAIN_SPEND)
    archive = PrunedBodyEndpoint(node, "archive")  # serves every body
    polls = run_indexer(sources(archive), lambda: (h("pay"), X) in snapshot()["appearances"]
                        and durable_cursor() == h("B4") and KeyValueStore.get(INCOMPLETE_KEY) == "")
    assert polls <= 60  # bounded: a few polls, not a stall
    assert archive.pages[0] == h("B2") and h("B4") in archive.pages  # the walk went on to the page from L
    assert X in archive.lookups
    st = snapshot()
    assert KeyValueStore.get(KeyValueStore.RAW_GAP_KEY) == ""
    assert st["appearances"] == {(h("cb1"), h("B1")), (h("pay"), h("B2")), (h("pay"), X), (h("spend"), h("B4"))}
    assert capabilities()["accepted_transactions"] == "complete"
    check(node)


@pytest.mark.parametrize("parents_stored", [True, False], ids=["parents-stored", "parents-on-later-pages"])
def test_two_owed_bodies_on_separate_bounded_pages_are_both_recovered(node, parents_stored):
    """
    Review P1 (4917788666): X (B2dup) and Y (B7) are owed and listed on different bounded pages (B4..B2dup and
    B2dup..B7); no page lists both and the first page lists neither. Neither page clears the other's debt; both are
    recovered with their exact appearances. Without their parents stored (the obligation outlived its prefix), the
    walk goes on across the page boundaries and stages each once its parents are.
    """
    X, Y = h("B2dup"), h("B7")
    node.observed, node.page_limit = ["B1", "B2", "B3", "B4", "B2dup", "B7"], 2
    ingest(node, *(["B1", "B2", "B3", "B4"] if parents_stored else ["B1", "B2"]))
    node.select(CHAIN_PAY[:2])
    accept(node)
    assert durable_cursor() == h("B2")
    owe("B2dup", "B7")
    node.select(CHAIN_SPEND)
    archive = PrunedBodyEndpoint(node, "archive")
    owed_seen = []
    polls = run_indexer(sources(archive), lambda: owed_seen.append(owed()) or (
        {(h("pay"), X), (h("junk"), Y)} <= snapshot()["appearances"]
        and durable_cursor() == h("B4") and KeyValueStore.get(INCOMPLETE_KEY) == ""))
    assert polls <= 60
    # one hash is discharged only by its own commit: never both by one, never the other's
    assert all(o in ({X, Y}, {X}, {Y}, set()) for o in owed_seen) and owed_seen[0] == {X, Y}
    st = snapshot()
    assert KeyValueStore.get(KeyValueStore.RAW_GAP_KEY) == ""
    assert st["appearances"] == {(h("cb1"), h("B1")), (h("pay"), h("B2")), (h("pay"), X), (h("spend"), h("B4")),
                                 (h("junk"), Y)}
    check(node)


class ShapedNode(PlanNode):
    """One source whose getBlocks pages serve `pruned` header-only and do not list `omitted` (both changeable)."""

    def __init__(self):
        super().__init__()
        self.pruned, self.omitted = set(), set()

    async def request(self, command, params=None, timeout=60, complete=None):
        response = await super().request(command, params, timeout, complete)
        page = response.get("getBlocksResponse")
        if command == "getBlocksRequest" and not page.get("error"):
            names = {h(n): n for n in PLAN}
            kept = [(b, header_only(names[b]) if names[b] in self.pruned else block)
                    for b, block in zip(page["blockHashes"], page["blocks"]) if names[b] not in self.omitted]
            page["blockHashes"], page["blocks"] = [b for b, _ in kept], [block for _, block in kept]
        if command == "getBlockRequest" and "block" in response["getBlockResponse"]:
            name = {h(n): n for n in PLAN}[params["hash"]]
            if name in self.omitted:
                return {"getBlockResponse": {"error": {"message": "block not found"}}}
            if name in self.pruned:
                response["getBlockResponse"]["block"] = header_only(name)
        return response


def test_a_cluster_flush_between_two_owed_bodies_never_drops_the_other(node, monkeypatch):
    """
    Review P1 (4917515563), without a restart: X (B2dup) is owed; a page that omits X names Y (B7) header-only; then a
    page serves Y's body with X still header-only and a one-block cluster commits Y before X is reported again. The
    durable record must name X after every raw commit until X's block is committed: it held only Y, and committing Y
    cleared it, so acceptance could certify a complete history in between.
    """
    import BlocksProcessor as bp_module
    X, Y = h("B2dup"), h("B7")
    src = ShapedNode()
    src.observed, src.pruned = ["B1", "B2", "B3", "B4", "B2dup"], {"B2dup"}
    src.select(CHAIN_SPEND)
    monkeypatch.setattr(bp_module, "CLUSTER_SIZE_INITIAL", 1)
    monkeypatch.setattr(bp_module, "CLUSTER_SIZE_SYNCED", 1)
    real_commit, phase, lapses, commits = BlocksProcessor.commit_all, [0], [], []

    async def commit_all(self):
        await real_commit(self)
        commits.append(phase[0])
        if phase[0] and (h("pay"), X) not in snapshot()["appearances"] and X not in owed():
            lapses.append((phase[0], KeyValueStore.get(KeyValueStore.RAW_GAP_KEY), KeyValueStore.get(INCOMPLETE_KEY)))
    monkeypatch.setattr(BlocksProcessor, "commit_all", commit_all)
    gap = lambda: KeyValueStore.get(INCOMPLETE_KEY) == KeyValueStore.RAW_GAP_REASON  # noqa: E731

    def until():
        appearances = snapshot()["appearances"]
        if phase[0] == 0 and owed() == {X} and gap():
            src.observed.insert(src.observed.index("B2dup"), "B7")  # a page omits X and serves the new Y header-only
            src.omitted, src.pruned, phase[0] = {"B2dup"}, {"B7"}, 1
        elif phase[0] == 1 and Y in owed():
            src.omitted, src.pruned, phase[0] = set(), {"B2dup"}, 2  # Y's body, X still header-only
        elif phase[0] == 2 and (h("junk"), Y) in appearances:
            src.pruned, phase[0] = set(), 3  # X's body
        elif phase[0] == 3:
            return (h("pay"), X) in appearances and KeyValueStore.get(INCOMPLETE_KEY) == ""
        return False
    run_indexer(src, until)
    assert 2 in commits  # Y was committed by a cluster flush before X was reported again
    assert lapses == []
    st = snapshot()
    assert KeyValueStore.get(KeyValueStore.RAW_GAP_KEY) == ""
    assert st["appearances"] == {(h("cb1"), h("B1")), (h("pay"), h("B2")), (h("pay"), X), (h("spend"), h("B4")),
                                 (h("junk"), Y)}
    monkeypatch.undo()
    check(src)


def test_a_gap_is_durable_before_the_commits_of_its_page_with_clusters_of_one(node, monkeypatch):
    """
    Review (4917796626, matching #98 raw_loop.rs a_gap_is_durable_before_the_commits_of_its_page_with_clusters_of_one):
    the page lists X (B2dup) header-only after its prefix. With one-block clusters each prefix block commits as it is
    yielded; the third raw commit fails (a PostgreSQL trigger on the raw progress write). The obligation was written
    only after the prefix, so the failure lost it: the restart, served a page that omits X, certified a history without
    (pay, B2dup). X is now recorded before any prefix block of its page can commit.
    """
    import BlocksProcessor as bp_module
    from sqlalchemy.exc import DBAPIError
    X = h("B2dup")
    src = ShapedNode()
    src.observed, src.pruned = ["B1", "B2", "B3", "B4", "B2dup"], {"B2dup"}
    src.select(CHAIN_SPEND)
    monkeypatch.setattr(bp_module, "CLUSTER_SIZE_INITIAL", 1)
    monkeypatch.setattr(bp_module, "CLUSTER_SIZE_SYNCED", 1)
    with session_maker() as s:
        s.execute(text("CREATE SEQUENCE raw_progress_writes"))
        s.execute(text("""
            CREATE FUNCTION fail_third_raw_progress() RETURNS trigger AS $$
            BEGIN
                IF NEW.key = 'raw_last_block_hash' AND nextval('raw_progress_writes') = 3 THEN
                    RAISE EXCEPTION 'injected failure at the third raw progress write';
                END IF;
                RETURN NEW;
            END $$ LANGUAGE plpgsql"""))
        s.execute(text("CREATE TRIGGER fail_third_raw_progress BEFORE INSERT OR UPDATE ON vars "
                       "FOR EACH ROW EXECUTE FUNCTION fail_third_raw_progress()"))
        s.commit()
    try:
        with pytest.raises(DBAPIError, match="injected failure at the third raw progress write"):
            run_indexer(src, lambda: False)
    finally:
        with session_maker() as s:
            s.execute(text("DROP TRIGGER fail_third_raw_progress ON vars"))
            s.execute(text("DROP FUNCTION fail_third_raw_progress()"))
            s.execute(text("DROP SEQUENCE raw_progress_writes"))
            s.commit()
    st = snapshot()
    assert st["blocks"] == {GENESIS, h("B1")}  # two prefix commits are durable, the third failed
    assert owed() == {X}

    # restart: the source now serves a page that omits X (and cannot serve X by hash): X stays owed
    src.pruned, src.omitted = set(), {"B2dup"}
    calls = count_get_blocks(src)
    run_indexer(src, lambda: len(calls) >= 3)
    st = snapshot()
    assert owed() == {X} and st["incomplete"] == "raw_body_unavailable"
    assert (h("pay"), X) not in st["appearances"]
    assert capabilities()["accepted_transactions"] == "incomplete"

    src.omitted = set()  # X's body is served: its actual appearance is recovered
    run_indexer(src, lambda: (h("pay"), X) in snapshot()["appearances"] and KeyValueStore.get(INCOMPLETE_KEY) == "")
    st = snapshot()
    assert KeyValueStore.get(KeyValueStore.RAW_GAP_KEY) == ""
    assert st["appearances"] == {(h("cb1"), h("B1")), (h("pay"), h("B2")), (h("pay"), X), (h("spend"), h("B4"))}
    monkeypatch.undo()
    check(src)


class SwappedBodiesEndpoint(Endpoint):
    """A verified endpoint whose successful getBlocks pages attach the first two bodies to each other's hash."""

    async def request(self, command, params=None, timeout=60, retry=0):
        response = await super().request(command, params, timeout, retry)
        if command == "getBlocksRequest":
            self.served = getattr(self, "served", 0) + 1
            page = response["getBlocksResponse"]
            if len(page.get("blocks") or []) > 1:
                page["blocks"] = [page["blocks"][1], page["blocks"][0]] + page["blocks"][2:]
        return response


def test_a_malformed_page_moves_to_another_verified_endpoint_and_stages_nothing(node):
    """
    Review P2: a successful page whose bodies do not correspond to its hashes is rejected like an error response by
    the bounded verified failover: another verified endpoint serves the page; with none, the raw loop stops as a
    source failure and nothing of the malformed page is stored.
    """
    node.observed = ["B1", "B2", "B3", "B4"]
    node.select(CHAIN_SPEND)
    swapped = SwappedBodiesEndpoint(node, "swapped")
    with pytest.raises(NoAvailableKaspadError, match="getBlocks block 0 is not"):
        run_indexer(sources(swapped), lambda: False)
    st = snapshot()
    assert (st["blocks"], st["appearances"], st["cursor"]) == (set(), set(), GENESIS)
    assert swapped.served >= 1

    run_indexer(sources(swapped, Endpoint(node, "serving")), cursor_at("B4"))
    st = check(node)
    assert st["appearances"] == {(h("cb1"), h("B1")), (h("pay"), h("B2")), (h("spend"), h("B4"))}


# the reported reason is the most specific over both endpoints: wrong chain > pruned history > lag > outage
@pytest.mark.parametrize("archive, reason", [
    (dict(up=False), "history_unavailable"),  # archive outage
    (dict(hidden=("B3", "B4"), daa=2), "history_unavailable"),  # stale archive, behind the cursor
    (dict(network="other"), "wrong_chain"),  # wrong-chain archive
    (dict(hidden=("B3",), pruning_daa=10), "history_unavailable"),  # partial range: pruned past the old cursor
], ids=["outage", "stale", "wrong-chain", "partial-range"])
def test_unusable_archive_keeps_the_verified_index_and_cursor(node, archive, reason):
    ingest(node, "B1", "B2", "B3", "B4")
    node.select(CHAIN_PAY)
    asyncio.run(via([Endpoint(node, "primary")]).yield_to_database())
    kept = snapshot()

    # the primary has pruned past the cursor (missing old cursor); only the archive could serve the range
    node.select(CHAIN_SPEND)
    pruned = Endpoint(node, "primary", hidden=("B3",), pruning_daa=10)
    unavailable = Endpoint(node, "archive", **{k: v for k, v in archive.items() if k != "up"})
    unavailable.up = archive.get("up", True)
    with pytest.raises(NoAvailableKaspadError):
        asyncio.run(via([pruned, unavailable]).yield_to_database())
    assert snapshot() == dict(kept, incomplete=f"source_{reason}")
    assert capabilities()["accepted_transactions"] == "incomplete"
    assert capabilities()["current_funds"] == "unavailable"

    asyncio.run(via([pruned, Endpoint(node, "archive")]).yield_to_database())  # a verified archive continues
    check(node)
    assert capabilities()["full_history_to_checkpoint"] is True


class WrongGenesisEndpoint(Endpoint):
    """Same network name and address, but its block under the expected Genesis hash has parents: another chain."""

    async def request(self, command, params=None, timeout=60, retry=0):
        response = await super().request(command, params, timeout, retry)
        if command == "getBlockRequest" and params["hash"] == GENESIS:
            response["getBlockResponse"]["block"]["header"]["parents"] = [{"parentHashes": [h("elsewhere")]}]
        return response


def test_source_loss_reconnects_with_bounded_backoff_and_resumes_from_the_cursor(node, monkeypatch):
    """
    Regression (pilot restart of node-a): losing the only verified endpoint ended the indexer with
    NoAvailableKaspadError until someone restarted it. Now the index reports source_<status> (not ready) while no
    verified endpoint answers, retries with bounded backoff, refuses a wrong-Genesis node at the same address, and
    resumes from the durable cursor once the node is back, reaching complete coverage again.
    """
    import BlocksProcessor as bp_module
    import SourceFollower as follower_module
    from SourceFollower import SourceFollower
    real_sleep = asyncio.sleep
    monkeypatch.setattr(bp_module.asyncio, "sleep", lambda _: real_sleep(0))
    node.observed = ["B1", "B2", "B3"]
    node.select(CHAIN_PAY)
    primary = Endpoint(node, "node-a")
    client = KaspadMultiClient([])
    client.kaspads, client.identity, client.stored_block = [primary], KeyValueStore.anchor, KeyValueStore.block_stored
    client.expected_genesis = GENESIS
    asyncio.run(client.initialize_all())

    delays, seen, verified = [], [], []
    real_verify = KeyValueStore.verify_expected_genesis
    monkeypatch.setattr(KeyValueStore, "verify_expected_genesis",
                        lambda g: (verified.append(g), real_verify(g))[1])
    plan = {  # reconnect attempt -> what happens before it (the node is down from attempt 1)
        3: lambda: client.kaspads.__setitem__(0, WrongGenesisEndpoint(node, "node-a")),  # wrong chain answers
        9: lambda: (setattr(primary, "up", True), client.kaspads.__setitem__(0, primary),
                    node.observed.append("B4"), node.select(CHAIN_SPEND)),  # node-a is back, the chain grew
    }

    async def sleep(seconds):
        delays.append(seconds)
        seen.append((KeyValueStore.get(INCOMPLETE_KEY), client.status))
        if len(delays) in plan:
            plan[len(delays)]()
        await real_sleep(0)

    async def run():
        follower = SourceFollower(client, VirtualChainProcessor(client, None), sleep=sleep)
        task = asyncio.create_task(follower.run())
        try:
            for _ in range(20_000):
                await real_sleep(0)
                assert not task.done(), task.result()  # the follower must never exit on a source loss
                if durable_cursor() == h("B3") and not delays:
                    primary.up = False  # pilot stop node-a while indexing
                if durable_cursor() == h("B4") and KeyValueStore.get(INCOMPLETE_KEY) == "":
                    return follower
            raise AssertionError("did not resume")
        finally:
            task.cancel()
            await asyncio.gather(task, return_exceptions=True)

    follower = asyncio.run(run())
    monkeypatch.undo()
    assert follower.reconnects == 1
    # bounded exponential backoff
    assert delays == [1, 2, 4, 8, 16, 30, 30, 30, 30]
    assert follower_module.RECONNECT_MAX_SECONDS == 30
    # not ready (named source gap) during the whole outage; the wrong-Genesis node is refused, never used
    assert all(reason.startswith("source_") for reason, _ in seen), seen
    assert ("source_wrong_chain", "wrong_chain") in seen
    assert verified and set(verified) == {GENESIS}
    check(node)


# The real entry point (main.py run as __main__) in a child process against the test database. The node is never
# reached: the first node request waits for the mapper's first pass and then exits, so a configuration main.py
# accepts is observable as "the mapper ran". verify_expected_genesis first waits for that same pass (bounded), so a
# worker started before the binding is checked has every chance to write before the refusal.
ENTRY_POINT = r"""
import os, runpy, sys, threading
sys.path.insert(0, os.getcwd())
import TxAddrMappingUpdater as mapper
from helper import KeyValueStore
from kaspad.KaspadMultiClient import KaspadMultiClient
mapped = threading.Event()
real_step, real_verify = mapper.TxAddrMappingUpdater.step, KeyValueStore.verify_expected_genesis
def step(self):
    try:
        return real_step(self)
    finally:
        mapped.set()
def verify(expected):
    mapped.wait(2)
    return real_verify(expected)
async def initialize_all(self):
    import asyncio
    await asyncio.to_thread(mapped.wait, 10)
    print("STARTED", flush=True)
    os._exit(0)
mapper.TxAddrMappingUpdater.step = step
KeyValueStore.verify_expected_genesis = verify
KaspadMultiClient.initialize_all = initialize_all
runpy.run_path("main.py", run_name="__main__")
"""


def start_indexer(**env):
    import os
    import subprocess
    import sys
    child_env = dict(os.environ, KASPAD_HOST_1="127.0.0.1:1", EXPECTED_GENESIS_HASH=GENESIS)
    child_env.update(env)
    return subprocess.run([sys.executable, "-B", "-c", ENTRY_POINT], cwd=os.path.dirname(os.path.dirname(__file__)),
                          env=child_env, capture_output=True, text=True, timeout=60)


def durable_state():
    with session_maker() as s:
        return {"vars": dict(s.execute(text("SELECT key, value FROM vars")).all()),
                "mapping": set(s.execute(select(TxAddrMapping.transaction_id, TxAddrMapping.address)).all()),
                "cursor": durable_cursor(s)}


@pytest.fixture
def migrated(node):
    """The schema as `api migrate` leaves it (main.py refuses to start without goose's version)."""
    import dbsession
    with dbsession.engine.begin() as c:
        c.execute(text("CREATE TABLE goose_db_version (id serial PRIMARY KEY, version_id bigint NOT NULL, "
                       "is_applied boolean NOT NULL, tstamp timestamp DEFAULT now())"))
        c.execute(text("INSERT INTO goose_db_version (version_id, is_applied) VALUES (:n, true)"),
                  {"n": dbsession.REQUIRED_SCHEMA_VERSION})
    return node


def test_a_refused_start_mutates_nothing_before_the_binding_is_checked(migrated):
    """
    Regression: the entry point started TxAddrMappingUpdater before main() checked the persisted binding, so a start
    refused for another Genesis could still write mappings, counters, unresolved ids and coverage first.
    """
    node = migrated
    ingest(node, "B1", "B2", "B3")  # a pending mapping backlog
    node.select(CHAIN_PAY)
    accept(node)
    before = durable_state()
    assert before["mapping"] == set() and "last_id_counter_inputs" not in before["vars"]

    refused = start_indexer(EXPECTED_GENESIS_HASH="ff" * 32)
    assert refused.returncode != 0, refused.stdout + refused.stderr
    assert "The index is bound to expected Genesis" in refused.stderr
    assert "STARTED" not in refused.stdout
    assert durable_state() == before

    # the same index under its own configuration: the mapper runs (only then) and maps the backlog
    started = start_indexer()
    assert started.returncode == 0 and "STARTED" in started.stdout, started.stderr
    assert durable_state()["mapping"] == expected(node).address_mapping()


@pytest.mark.parametrize("flag", ["ENABLE_UTXO_TABLE", "ENABLE_ADDRESS_TX"])
def test_a_disabled_projection_is_refused_before_anything_is_written(migrated, flag):
    """
    Regression: with a projection disabled, acceptance advanced the cursor without utxos/address_tx rows while the
    capability claim still said current_funds "indexed" and address_history "complete" (and re-enabling the flag
    did not rebuild the skipped prefix). Such a configuration is refused before any write, and the index is unchanged.
    """
    node = migrated
    ingest(node, "B1", "B2", "B3", "B4")  # stored, not accepted yet: a start would accept and project them
    node.select(CHAIN_SPEND)
    before = durable_state()
    claim = capabilities()

    refused = start_indexer(**{flag: "false"})
    assert refused.returncode != 0, refused.stdout + refused.stderr
    assert f"{flag} must be true" in refused.stderr
    assert "STARTED" not in refused.stdout
    assert durable_state() == before and capabilities() == claim

    started = start_indexer(**{flag: "true"})  # a restart with the projection enabled runs normally
    assert started.returncode == 0 and "STARTED" in started.stdout, started.stderr
    accept(node)
    check(node)

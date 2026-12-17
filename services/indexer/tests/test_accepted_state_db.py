"""
Accepted-state tests against a real, disposable PostgreSQL database.

Set INDEXER_TEST_DATABASE_URL to a database whose name ends in "_test"; every table in it is dropped and recreated.
Without it the whole module is skipped (and a skip is not a pass).

All chain data here is synthetic: hashes, ids and amounts are labelled fixtures, not B network data.
"""
import asyncio
import os
import re

import pytest

TEST_URL = os.getenv("INDEXER_TEST_DATABASE_URL")
if not TEST_URL:
    pytest.skip("INDEXER_TEST_DATABASE_URL not set", allow_module_level=True)
# no query string: libpq lets ?dbname= / ?host= override the path, so the checked name would not be the dropped one
if not re.fullmatch(r"postgres(ql)?://[^/?]+/[A-Za-z0-9_]+_test", TEST_URL):
    raise RuntimeError("refusing to drop tables: INDEXER_TEST_DATABASE_URL must be postgresql://host/<name>_test "
                       "without a query string")

os.environ["SQL_URI"] = TEST_URL

from sqlalchemy import select  # noqa: E402

import BlocksProcessor as bp_module  # noqa: E402
from BlocksProcessor import BlocksProcessor  # noqa: E402
from VirtualChainProcessor import (VirtualChainProcessor, apply_virtual_chain_response, durable_cursor,  # noqa: E402
                                   CURSOR_KEY, INCOMPLETE_KEY)
from dbsession import session_maker  # noqa: E402
from helper import KeyValueStore  # noqa: E402
from models import AddressTx, StealthOutput, Transaction, TxInput, TxOutput, Utxo  # noqa: E402

COINBASE = "0100000000000000000000000000000000000000"
NATIVE = "0000000000000000000000000000000000000000"
ADDR_MINER = "qaspa-dev1synthetic-miner"
ADDR_ALICE = "qaspa-dev1synthetic-alice"
ADDR_BOB = "qaspa-dev1synthetic-bob"


def h(name):
    """Deterministic synthetic 64-hex id."""
    return name.encode().hex().ljust(64, "0")[:64]


def out(amount, address, version=1, script="11" * 32):  # compact PQ commitment shape (corpus r1)
    return {"amount": str(amount),
            "scriptPublicKey": {"version": version, "scriptPublicKey": script},
            "verboseData": {"scriptPublicKeyType": "pubkeymldsahash", "scriptPublicKeyAddress": address}}


def tx(name, outputs, inputs=(), coinbase=False):
    return {"subnetworkId": COINBASE if coinbase else NATIVE,
            "inputs": [{"previousOutpoint": {"transactionId": h(p), "index": i}, "signatureScript": "", "sequence": 0,
                        "sigOpCount": 1} for p, i in inputs],
            "outputs": outputs,
            "verboseData": {"transactionId": h(name), "hash": h(name + "-hash"), "mass": "1000",
                            "blockTime": "1700000000000"}}


def block(name, daa, txs, selected_parent="genesis", timestamp=None):
    timestamp = 1700000000000 + daa if timestamp is None else timestamp
    # as a node serves it: a transaction's blockTime is its containing block's header timestamp
    txs = [{**t, "verboseData": {**t["verboseData"], "blockTime": str(timestamp)}} for t in txs]
    return {"header": {"daaScore": str(daa), "blueScore": str(daa), "timestamp": str(timestamp),
                       "parents": [{"parentHashes": [h(selected_parent)]}], "acceptedIdMerkleRoot": h("amr"),
                       "bits": 1, "blueWork": "1", "hashMerkleRoot": h("hmr"), "nonce": "0",
                       "pruningPoint": h("genesis"), "utxoCommitment": h("uc"), "version": 1},
            "verboseData": {"hash": h(name), "difficulty": 1.0, "selectedParentHash": h(selected_parent)},
            "transactions": txs}


def accepted(*items, removed=()):
    return {"removedChainBlockHashes": [h(r) for r in removed],
            "addedChainBlockHashes": [h(b) for b, _ in items],
            "acceptedTransactionIds": [{"acceptingBlockHash": h(b), "acceptedTransactionIds": [h(t) for t in ts]}
                                       for b, ts in items]}


class FakeClient:
    def __init__(self, blocks=(), chain=None):
        self.blocks = list(blocks)
        self.chain = chain

    async def request(self, command, params=None, timeout=60, complete=None):  # one source: nothing to fail over to
        if command == "getBlocksRequest":
            hashes = [h(n) for n, _ in self.blocks]
            low = params["lowHash"]
            start = hashes.index(low) if low in hashes else 0
            return {"getBlocksResponse": {"blockHashes": hashes[start:], "blocks": [b for _, b in self.blocks][start:]}}
        if command == "getBlockDagInfoRequest":
            return {"getBlockDagInfoResponse": {"tipHashes": [h(self.blocks[-1][0])]}}
        if command == "getVirtualSelectedParentChainFromBlockRequest":
            return {"getVirtualSelectedParentChainFromBlockResponse": self.chain}
        raise AssertionError(command)


MIGRATIONS = os.path.join(os.path.dirname(__file__), "..", "..", "api", "db", "migrations")


def reset_schema():
    """Recreates the schema from the API goose migrations, the schema the deployed services share."""
    from sqlalchemy import text
    from dbsession import engine
    with engine.begin() as c:
        c.execute(text("DROP SCHEMA public CASCADE; CREATE SCHEMA public"))
        for name in sorted(f for f in os.listdir(MIGRATIONS) if f.endswith(".sql")):
            up = open(os.path.join(MIGRATIONS, name)).read().split("-- +goose Down")[0]
            c.exec_driver_sql(up.replace("-- +goose Up", "").replace("-- +goose StatementBegin", "")
                              .replace("-- +goose StatementEnd", ""))


@pytest.fixture(autouse=True)
def fresh_db():
    reset_schema()
    yield


def store_blocks(*named_blocks):
    """Stores blocks through the real observation path (BlocksProcessor queues and commits)."""
    processor = BlocksProcessor(FakeClient())

    async def run():
        for name, b in named_blocks:
            await processor._BlocksProcessor__add_block_to_queue(h(name), b)
            await processor._BlocksProcessor__add_tx_to_queue(h(name), b)
        await processor.commit_all()

    asyncio.run(run())


def bind_identity(start=h("genesis")):
    """Binds the index like main.py does; set directly because observed rows may already exist."""
    if KeyValueStore.get("history_start_hash") is None:
        for key, value in (("network_name", "test"), ("history_start_hash", start), ("history_from_genesis", "true")):
            KeyValueStore.set(key, value)


def apply(response):
    """Applies a response as if the node returned it for the current durable cursor."""
    bind_identity()
    with session_maker() as s:
        cursor = apply_virtual_chain_response(s, response, durable_cursor(s))
        s.commit()
    return cursor


def state():
    """Monetary state as plain values: utxo set, spent map, accepted map, balances, cursor."""
    with session_maker() as s:
        utxos = {(u.transaction_id, u.output_index): (u.address, u.amount, u.is_coinbase, u.block_daa_score)
                 for u in s.execute(select(Utxo)).scalars()}
        spent = {(o.transaction_id, o.output_index): o.spending_tx_id
                 for o in s.execute(select(TxOutput).where(TxOutput.is_spent.is_(True))).scalars()}
        acc = {t.transaction_id: t.accepting_block_hash
               for t in s.execute(select(Transaction).where(Transaction.is_accepted.is_(True))).scalars()}
    balances = {}
    for address, amount, _, _ in utxos.values():
        balances[address] = balances.get(address, 0) + amount
    return {"utxos": utxos, "spent": spent, "accepted": acc, "balances": balances,
            "cursor": KeyValueStore.get(CURSOR_KEY)}


# Synthetic chain: B1 mines cb1 (reward 50_000 to miner); B2 includes pay (miner -> alice 30_000, change 19_000,
# fee 1_000) and is accepted by chain block B3. B3b/B3c are competing chain blocks used for reorgs.
CB1 = tx("cb1", [out(50_000, ADDR_MINER)], coinbase=True)
PAY = tx("pay", [out(30_000, ADDR_ALICE), out(19_000, ADDR_MINER)], inputs=[("cb1", 0)])
SPEND = tx("spend", [out(29_000, ADDR_BOB)], inputs=[("pay", 0)])
BLOCKS = [("B1", block("B1", 1, [CB1])), ("B2", block("B2", 2, [PAY], "B1")), ("B3", block("B3", 3, [], "B2")),
          ("B4", block("B4", 4, [SPEND], "B3"))]


def test_payload_bytes_preserve_history_and_fill_only_missing_rows_on_reobservation():
    cb = dict(CB1, payload="00ff8041")
    spend = dict(SPEND, payload="")
    store_blocks(("B1", block("B1", 1, [cb])), *BLOCKS[1:3],
                 ("B4", block("B4", 4, [spend], "B3")))
    apply(accepted(("B2", ["cb1"]), ("B3", ["pay"]), ("B4", ["spend"])))
    before = state()

    def payloads():
        with session_maker() as s:
            return {txid: None if value is None else bytes(value)
                    for txid, value in s.execute(select(Transaction.transaction_id, Transaction.payload)).all()}

    assert payloads() == {h("cb1"): bytes.fromhex("00ff8041"), h("pay"): None, h("spend"): b""}
    observed = dict(PAY, payload="00ff807f")
    store_blocks(("B2", block("B2", 2, [observed], "B1")))
    store_blocks(("B2", block("B2", 2, [PAY], "B1")))  # missing observation cannot erase known bytes
    assert state() == before
    assert payloads()[h("pay")] == bytes.fromhex("00ff807f")

    # Contradictory bytes under an identical transaction ID are not silently substituted.
    with pytest.raises(ValueError, match="conflicting payload"):
        store_blocks(("B2", block("B2", 2, [dict(PAY, payload="01")], "B1")))
    assert state() == before
    assert payloads()[h("pay")] == bytes.fromhex("00ff807f")

    store_blocks(("B3b", block("B3b", 3, [], "B2")))
    apply(accepted(("B3b", ["pay"]), removed=["B4", "B3"]))
    assert payloads()[h("pay")] == bytes.fromhex("00ff807f")
    assert state()["accepted"][h("pay")] == h("B3b")


@pytest.mark.parametrize("malformed", ["0", "zz", "00 ff", [0, 255]])
def test_invalid_payload_does_not_commit_partial_transaction(malformed):
    with pytest.raises(ValueError):
        store_blocks(("B1", block("B1", 1, [dict(CB1, payload=malformed)])))
    with session_maker() as s:
        assert s.execute(select(Transaction)).scalars().all() == []


def test_observed_transaction_has_no_monetary_effect():
    store_blocks(*BLOCKS)
    st = state()
    # expected before acceptance: nothing spent, nothing unspent, nothing accepted
    assert st == {"utxos": {}, "spent": {}, "accepted": {}, "balances": {}, "cursor": None}


def test_accepted_effects_and_cursor():
    store_blocks(*BLOCKS)
    cursor = apply(accepted(("B2", ["cb1"]), ("B3", ["pay"])))
    expected = {
        "utxos": {(h("pay"), 0): (ADDR_ALICE, 30_000, False, 3), (h("pay"), 1): (ADDR_MINER, 19_000, False, 3)},
        "spent": {(h("cb1"), 0): h("pay")},
        "accepted": {h("cb1"): h("B2"), h("pay"): h("B3")},
        "balances": {ADDR_ALICE: 30_000, ADDR_MINER: 19_000},
        "cursor": h("B3"),
    }
    assert cursor == h("B3")
    assert state() == expected


def test_duplicate_response_is_idempotent():
    store_blocks(*BLOCKS)
    response = accepted(("B2", ["cb1"]), ("B3", ["pay"]))
    apply(response)
    once = state()
    apply(response)
    apply(accepted(("B3", ["pay"])))  # overlapping, out-of-order repeat
    assert state() == once
    assert sum(once["balances"].values()) == 49_000


def test_chained_spend_in_one_batch():
    store_blocks(*BLOCKS)
    apply(accepted(("B2", ["cb1"]), ("B3", ["pay"]), ("B4", ["spend"])))
    st = state()
    assert st["utxos"] == {(h("pay"), 1): (ADDR_MINER, 19_000, False, 3), (h("spend"), 0): (ADDR_BOB, 29_000, False, 4)}
    assert st["spent"] == {(h("cb1"), 0): h("pay"), (h("pay"), 0): h("spend")}


def test_reorg_reverts_and_reaccepts():
    store_blocks(*BLOCKS, ("B3b", block("B3b", 3, [], "B2")))
    apply(accepted(("B2", ["cb1"]), ("B3", ["pay"]), ("B4", ["spend"])))

    # B3 and B4 leave the selected chain; pay is reaccepted by competing B3b, spend is not accepted
    apply(accepted(("B3b", ["pay"]), removed=["B4", "B3"]))
    st = state()
    assert st["accepted"] == {h("cb1"): h("B2"), h("pay"): h("B3b")}
    assert st["spent"] == {(h("cb1"), 0): h("pay")}
    assert st["utxos"] == {(h("pay"), 0): (ADDR_ALICE, 30_000, False, 3), (h("pay"), 1): (ADDR_MINER, 19_000, False, 3)}
    assert st["cursor"] == h("B3b")

    # B3b is replaced by B3c, which accepts nothing: the coinbase output is restored with its accepting DAA score
    store_blocks(("B3c", block("B3c", 3, [], "B2")))
    apply(accepted(("B3c", []), removed=["B3b"]))
    st = state()
    assert st["accepted"] == {h("cb1"): h("B2")}
    assert st["spent"] == {}
    assert st["utxos"] == {(h("cb1"), 0): (ADDR_MINER, 50_000, True, 2)}


def test_reorg_to_unstored_blocks_applies_nothing_and_flip_back_matches_clean_replay():
    """Removals without an applicable added block would leave the cursor on a removed block (review finding)."""
    store_blocks(*BLOCKS)
    apply(accepted(("B2", ["cb1"]), ("B3", ["pay"])))
    before = state()

    # reorg to B3b, which is not stored yet: nothing may change
    assert apply(accepted(("B3b", ["pay"]), removed=["B3"])) is None
    assert state() == before

    # the chain flips back; the response from the unchanged cursor B3 only adds B4
    apply(accepted(("B4", ["spend"])))
    flipped = state()

    reset_schema()
    store_blocks(*BLOCKS)
    apply(accepted(("B2", ["cb1"]), ("B3", ["pay"]), ("B4", ["spend"])))
    assert flipped == state()
    assert sum(flipped["balances"].values()) == 48_000  # 50_000 reward minus two 1_000 fees


def test_coinbase_subnetwork_matches_node_encoding():
    """SUBNETWORK_ID_COINBASE = SubnetworkId::from_byte(1) sets byte 0; the RPC sends it as hex (consensus/core)."""
    assert COINBASE == "01" + "00" * 19
    store_blocks(*BLOCKS)
    apply(accepted(("B2", ["cb1"])))
    assert state()["utxos"] == {(h("cb1"), 0): (ADDR_MINER, 50_000, True, 2)}


def test_incomplete_prefix_stops_and_resumes():
    store_blocks(*BLOCKS[:2])  # B3/B4 and their transactions not fetched yet: the newest chain blocks
    cursor = apply(accepted(("B2", ["cb1"]), ("B3", ["pay"]), ("B4", ["spend"])))
    assert cursor == h("B2")
    st = state()
    assert st["accepted"] == {h("cb1"): h("B2")}
    assert st["cursor"] == h("B2")
    # Not yet fetched at the tip is lag, not a gap: the index is complete up to its cursor (freshness bounds the lag).
    # On a busy chain every pass ends like this; reporting it as a gap kept /ready not_ready while mining ran.
    assert KeyValueStore.get(INCOMPLETE_KEY) == ""

    # B4 stored while B3 is not: the raw walk passed over B3, a real gap
    store_blocks(BLOCKS[3])
    assert apply(accepted(("B3", ["pay"]), ("B4", ["spend"]))) is None
    assert state()["cursor"] == h("B2")
    assert KeyValueStore.get(INCOMPLETE_KEY) == "missing_accepting_block"

    # B3 stored but the transaction it accepts is not: still stops at B2
    store_blocks(("B3", block("B3", 3, [], "B2")))
    with session_maker() as s:  # as if the block that includes pay had not been stored yet
        for model in (Transaction, TxOutput, TxInput):
            s.query(model).filter(model.transaction_id == h("pay")).delete()
        s.commit()
    assert apply(accepted(("B3", ["pay"]))) is None
    assert state()["cursor"] == h("B2")
    assert KeyValueStore.get(INCOMPLETE_KEY) == "missing_accepted_transactions"

    store_blocks(*BLOCKS)
    apply(accepted(("B3", ["pay"]), ("B4", ["spend"])))
    assert KeyValueStore.get(INCOMPLETE_KEY) == ""
    assert state()["balances"] == {ADDR_MINER: 19_000, ADDR_BOB: 29_000}


def test_busy_chain_tip_lag_is_not_a_gap():
    """
    Regression (pilot at target_bps 10): each delta ends at the node's newest chain blocks, which the raw loop fetches
    on its next poll. Every pass applies the stored prefix and the coverage stays complete; nothing is applied twice.
    """
    chain = [("B2", ["cb1"]), ("B3", ["pay"]), ("B4", ["spend"])]
    # (blocks the raw loop has stored, the delta from the durable cursor to the node's sink B4, applied cursor)
    for stored, delta, cursor in ((2, chain, "B2"), (3, chain[1:], "B3"), (4, chain[2:], "B4")):
        store_blocks(*BLOCKS[:stored])
        assert apply(accepted(*delta)) == h(cursor)
        assert KeyValueStore.get(INCOMPLETE_KEY) == ""
        assert state()["cursor"] == h(cursor)
    assert state()["balances"] == {ADDR_MINER: 19_000, ADDR_BOB: 29_000}


def test_tip_reorg_of_the_cursor_to_unfetched_blocks_is_a_pending_reorg_not_lag():
    """
    Review P1: a removal of the applied cursor is positive evidence that it left the selected chain. Before, a
    replacement the raw loop had not fetched yet was treated like append-only tip lag and coverage stayed complete, so
    /ready (cursor DAA within tolerance) could certify the removed block's funds. Append-only lag stays complete.
    """
    store_blocks(*BLOCKS[:3])
    apply(accepted(("B2", ["cb1"]), ("B3", ["pay"])))
    before = state()
    # append-only lag: the node's next chain block B4 is not fetched yet; the index is complete up to its cursor
    assert apply(accepted(("B4", ["spend"]))) is None
    assert (state(), KeyValueStore.get(INCOMPLETE_KEY)) == (before, "")
    # the selected chain moved to B3x, which the raw loop has not fetched yet: effects and cursor are kept, not current
    assert apply(accepted(("B3x", ["pay"]), removed=("B3",))) is None
    assert state() == before
    assert KeyValueStore.get(INCOMPLETE_KEY) == "acceptance_reorg_pending"
    # a removal the node cannot follow with any added block is a gap as before
    assert apply(accepted(removed=("B3",))) is None
    assert state() == before
    assert KeyValueStore.get(INCOMPLETE_KEY) == "acceptance_data_incomplete"
    # a proved flip-back: the node's delta from the same cursor removes nothing
    assert apply(accepted(("B4", ["spend"]))) is None
    assert (state(), KeyValueStore.get(INCOMPLETE_KEY)) == (before, "")
    # authoritative reconciliation: the replacement is stored and applied
    assert apply(accepted(("B3x", ["pay"]), removed=("B3",))) is None
    assert KeyValueStore.get(INCOMPLETE_KEY) == "acceptance_reorg_pending"
    store_blocks(("B3x", block("B3x", 3, [], "B2")))
    assert apply(accepted(("B3x", ["pay"]), removed=("B3",))) == h("B3x")
    assert state() == dict(before, accepted={h("cb1"): h("B2"), h("pay"): h("B3x")}, cursor=h("B3x"))
    assert KeyValueStore.get(INCOMPLETE_KEY) == ""


def test_crash_before_commit_leaves_no_partial_effects_and_replay_matches_clean_run():
    store_blocks(*BLOCKS)
    response = accepted(("B2", ["cb1"]), ("B3", ["pay"]))

    # interrupted run: effects and cursor were written in the session but the commit never happened
    bind_identity()
    with session_maker() as s:
        apply_virtual_chain_response(s, response, h("genesis"))
        s.rollback()
    assert state() == {"utxos": {}, "spent": {}, "accepted": {}, "balances": {}, "cursor": None}

    apply(response)
    replayed = state()

    reset_schema()
    store_blocks(*BLOCKS)
    apply(response)
    assert replayed == state()


def test_in_memory_cursor_moves_only_after_commit(monkeypatch):
    store_blocks(*BLOCKS)
    bind_identity(h("B1"))
    vcp = VirtualChainProcessor(FakeClient(BLOCKS, accepted(("B2", ["cb1"]), ("B3", ["pay"]))), h("B1"))

    def failing_commit(self):
        raise RuntimeError("simulated crash at commit")

    monkeypatch.setattr("sqlalchemy.orm.Session.commit", failing_commit)
    with pytest.raises(RuntimeError):
        asyncio.run(vcp.yield_to_database())
    assert vcp.start_point == h("B1")
    monkeypatch.undo()
    assert state()["cursor"] is None

    asyncio.run(vcp.yield_to_database())
    assert vcp.start_point == h("B3")
    assert state()["cursor"] == h("B3")


def test_idle_tail_is_stored_without_later_blocks(monkeypatch):
    """Fewer blocks than a synced cluster are stored once polling finds nothing new."""
    real_sleep = asyncio.sleep
    monkeypatch.setattr(bp_module.asyncio, "sleep", lambda _: real_sleep(0))
    client = FakeClient(BLOCKS[:2])
    processor = BlocksProcessor(client)

    async def run():
        task = asyncio.create_task(processor.loop(h("B1")))
        for _ in range(200):
            await real_sleep(0.01)
            with session_maker() as s:
                if s.query(Transaction).filter(Transaction.transaction_id == h("pay")).count():
                    break
        task.cancel()

    asyncio.run(run())
    with session_maker() as s:
        assert s.query(Transaction).filter(Transaction.transaction_id.in_([h("cb1"), h("pay")])).count() == 2


def test_compact_pq_output_keeps_script_bytes_version_and_class():
    """Real B outputs are script version 1 with a 32-byte commitment, class pubkeymldsahash (Core corpus r1)."""
    store_blocks(*BLOCKS)
    apply(accepted(("B2", ["cb1"])))
    with session_maker() as s:
        o = s.execute(select(TxOutput).where(TxOutput.transaction_id == h("cb1"))).scalar_one()
        u = s.execute(select(Utxo).where(Utxo.transaction_id == h("cb1"))).scalar_one()
    assert (o.script_version, o.script_type, bytes(o.script_public_key)) == (1, "pubkey_mldsa_hash", b"\x11" * 32)
    assert (u.script_type, bytes(u.script_public_key)) == ("pubkey_mldsa_hash", b"\x11" * 32)


def history():
    with session_maker() as s:
        return {(a.address, a.transaction_id, a.is_input): (a.amount, a.block_daa_score)
                for a in s.execute(select(AddressTx)).scalars()}


def test_address_history_follows_acceptance_with_received_and_spent_rows():
    store_blocks(*BLOCKS, ("B3b", block("B3b", 3, [], "B2")))
    assert history() == {}  # observation alone writes no history

    apply(accepted(("B2", ["cb1"]), ("B3", ["pay"])))
    assert history() == {
        (ADDR_MINER, h("cb1"), False): (50_000, 2),
        (ADDR_MINER, h("pay"), True): (50_000, 3),    # spent the coinbase output
        (ADDR_MINER, h("pay"), False): (19_000, 3),   # change
        (ADDR_ALICE, h("pay"), False): (30_000, 3),
    }
    apply(accepted(("B3", ["pay"])))  # repeat: no duplicate rows
    assert len(history()) == 4

    # pay moves to B3b: its rows follow, at the new accepting block
    apply(accepted(("B3b", ["pay"]), removed=["B3"]))
    assert history()[(ADDR_ALICE, h("pay"), False)] == (30_000, 3)
    store_blocks(("B3c", block("B3c", 3, [], "B2")))
    apply(accepted(("B3c", []), removed=["B3b"]))
    assert history() == {(ADDR_MINER, h("cb1"), False): (50_000, 2)}



def test_stealth_outputs_follow_selected_chain_acceptance_spends_and_reorgs():
    # The row is first observed with its transaction, but is not wallet-visible until selected-chain acceptance.
    store_blocks(*BLOCKS, ("B3b", block("B3b", 3, [], "B2")),
                 ("B3c", block("B3c", 3, [], "B2")),
                 ("B4b", block("B4b", 4, [], "B3")))
    with session_maker() as s:
        s.add(StealthOutput(
            transaction_id=h("pay"), output_index=0, view_tag=7,
            ephemeral_pubkey="02" + "11" * 32, destination_pubkey="22" * 32,
            amount=30_000, block_hash=h("B2"), block_daa_score=2,
            block_time=1_700_000_000_002, is_coinbase=False,
            is_accepted=False, is_spent=False,
        ))
        s.commit()

    def stealth_state():
        with session_maker() as s:
            row = s.execute(select(StealthOutput).where(
                StealthOutput.transaction_id == h("pay"),
                StealthOutput.output_index == 0,
            )).scalar_one()
            return row.is_accepted, row.is_spent

    assert stealth_state() == (False, False)

    # pay is accepted and spend consumes its stealth output in the same selected-chain batch.
    apply(accepted(("B2", ["cb1"]), ("B3", ["pay"]), ("B4", ["spend"])))
    assert stealth_state() == (True, True)

    # Only the spender is removed: the still-accepted stealth output becomes unspent again.
    apply(accepted(("B4b", []), removed=["B4"]))
    assert stealth_state() == (True, False)

    # The creator is removed and reaccepted on a competing selected-chain block; its row follows it.
    apply(accepted(("B3b", ["pay"]), removed=["B4b", "B3"]))
    assert stealth_state() == (True, False)

    # The transaction finally leaves the selected chain. Its observed row remains for history but is no longer exposed.
    apply(accepted(("B3c", []), removed=["B3b"]))
    assert stealth_state() == (False, False)


def test_stealth_row_observed_after_acceptance_takes_selected_chain_state():
    # A stealth row first stored after its transaction was accepted and its output spent (a legacy index: raw rows
    # now commit in one transaction) takes the selected-chain state.
    store_blocks(*BLOCKS)
    apply(accepted(("B2", ["cb1"]), ("B3", ["pay"]), ("B4", ["spend"])))

    def observe(index):
        processor = BlocksProcessor(FakeClient())
        processor.stealth_outputs = [StealthOutput(
            transaction_id=h("pay"), output_index=index, view_tag=7,
            ephemeral_pubkey="02" + "11" * 32, destination_pubkey="22" * 32,
            amount=30_000, block_hash=h("B2"), block_daa_score=2,
            block_time=1_700_000_000_002, is_coinbase=False, is_spent=False,
        )]
        asyncio.run(processor.commit_all())

    def rows():
        with session_maker() as s:
            return {r.output_index: (r.is_accepted, r.is_spent)
                    for r in s.execute(select(StealthOutput).where(StealthOutput.transaction_id == h("pay"))).scalars()}

    observe(0)  # accepted and spent by the accepted "spend"
    observe(1)  # accepted, unspent change
    assert rows() == {0: (True, True), 1: (True, False)}

    # Replaying the same observation neither duplicates the row nor resets its selected-chain state.
    observe(0)
    assert rows() == {0: (True, True), 1: (True, False)}

    # Later reorgs still move the late rows: the spender leaves, then the creator.
    store_blocks(("B4b", block("B4b", 4, [], "B3")), ("B3b", block("B3b", 3, [], "B2")))
    apply(accepted(("B4b", []), removed=["B4"]))
    assert rows() == {0: (True, False), 1: (True, False)}
    apply(accepted(("B3b", []), removed=["B4b", "B3"]))
    assert rows() == {0: (False, False), 1: (False, False)}


def test_legacy_identity_is_not_bound_to_an_arbitrary_node():
    KeyValueStore.set(CURSOR_KEY, h("B2"))
    with pytest.raises(RuntimeError, match="explicit reindex"):
        KeyValueStore.chain_identity()
    with pytest.raises(RuntimeError, match="explicit reindex"):
        KeyValueStore.initialize_chain_identity("test", h("genesis"), True)
    assert KeyValueStore.get("network_name") is None
    assert KeyValueStore.get(CURSOR_KEY) == h("B2")


def test_partial_index_persists_expected_genesis_and_rejects_a_changed_configuration():
    start = h("B2")
    expected = h("genesis")
    KeyValueStore.initialize_chain_identity("kaspa-devnet", start, False, expected_genesis=expected)
    KeyValueStore.set(CURSOR_KEY, start)
    before = state()
    assert KeyValueStore.get("expected_genesis_hash") == expected
    KeyValueStore.verify_expected_genesis(expected)
    with pytest.raises(RuntimeError, match="expected Genesis"):
        KeyValueStore.verify_expected_genesis(h("other-genesis"))
    assert state() == before
    assert KeyValueStore.get("expected_genesis_hash") == expected


def test_legacy_partial_index_without_expected_genesis_fails_closed():
    start = h("B2")
    KeyValueStore.set("network_name", "kaspa-devnet")
    KeyValueStore.set("history_start_hash", start)
    KeyValueStore.set("history_from_genesis", "false")
    KeyValueStore.set(CURSOR_KEY, start)
    with pytest.raises(RuntimeError, match="expected Genesis"):
        KeyValueStore.chain_identity()
    with pytest.raises(RuntimeError, match="expected Genesis"):
        KeyValueStore.verify_expected_genesis(h("genesis"))
    assert KeyValueStore.get(CURSOR_KEY) == start


def test_legacy_genesis_index_can_prove_expected_genesis_from_its_immutable_start():
    KeyValueStore.set("network_name", "kaspa-devnet")
    KeyValueStore.set("history_start_hash", h("genesis"))
    KeyValueStore.set("history_from_genesis", "true")
    KeyValueStore.set(CURSOR_KEY, h("B2"))
    KeyValueStore.verify_expected_genesis(h("genesis"))
    with pytest.raises(RuntimeError, match="expected Genesis"):
        KeyValueStore.verify_expected_genesis(h("other-genesis"))
    assert KeyValueStore.get(CURSOR_KEY) == h("B2")


def test_unbound_observed_data_is_not_a_fresh_index():
    store_blocks(*BLOCKS[:1])
    with pytest.raises(RuntimeError, match="explicit reindex"):
        KeyValueStore.chain_identity()


def test_new_identity_is_bound_once_and_retains_cursor():
    assert KeyValueStore.chain_identity() is None
    KeyValueStore.initialize_chain_identity("test", h("genesis"), True)
    assert KeyValueStore.chain_identity() == ("test", h("genesis"))
    assert KeyValueStore.get("history_from_genesis") == "true"
    with pytest.raises(RuntimeError, match="already bound"):
        KeyValueStore.initialize_chain_identity("other", h("other"), True)
    KeyValueStore.set(CURSOR_KEY, h("B2"))
    assert KeyValueStore.chain_identity() == ("test", h("B2"))


def test_incomplete_rpc_never_moves_cursor_or_claims_complete_history():
    store_blocks(*BLOCKS)
    apply(accepted(("B2", ["cb1"])))
    before = state()
    for response, reason in [
        ({"error": {"message": "unavailable"}}, "acceptance_rpc_unavailable"),
        ({"addedChainBlockHashes": [h("B3")], "acceptedTransactionIds": []}, "acceptance_data_incomplete"),
    ]:
        assert apply(response) is None
        assert state() == before
        assert KeyValueStore.get(INCOMPLETE_KEY) == reason
    apply(accepted(("B3", ["pay"])))
    assert KeyValueStore.get(INCOMPLETE_KEY) == ""
    assert state()["cursor"] == h("B3")

def test_pruned_start_missing_accepted_transaction_keeps_history_unverified():
    # A pruning-point bootstrap can see a chain block but not the merged block containing
    # its accepted transaction. Do not invent monetary state or advance past the gap.
    start = h("B2")
    KeyValueStore.initialize_chain_identity("kaspa-devnet", start, False, expected_genesis=h("genesis"))
    store_blocks(("B2", block("B2", 2, [], "B1")), ("B3", block("B3", 3, [], "B2")))
    KeyValueStore.set(CURSOR_KEY, start)
    before = state()
    missing = accepted(("B3", ["pay"]))
    for _ in range(2):
        assert apply(missing) is None
        assert state() == before
        assert KeyValueStore.get(INCOMPLETE_KEY) == "missing_accepted_transactions"
        assert KeyValueStore.get("history_start_hash") == start
        assert KeyValueStore.get("history_from_genesis") == "false"


def test_delta_from_a_stale_or_future_start_is_rejected():
    """A response is a delta relative to its start: it applies only while that start is the durable cursor."""
    store_blocks(*BLOCKS)
    bind_identity()
    first, second = accepted(("B2", ["cb1"]), ("B3", ["pay"])), accepted(("B4", ["spend"]))

    def apply_from(response, start):
        with session_maker() as s:
            result = apply_virtual_chain_response(s, response, h(start))
            s.commit()
        return result

    assert apply_from(second, "B3") is None  # completed before its predecessor: no spend without pay accepted
    assert state()["accepted"] == {} and state()["cursor"] is None
    assert apply_from(first, "genesis") == h("B3")
    assert apply_from(first, "genesis") is None  # duplicate
    assert apply_from(second, "B3") == h("B4")
    assert state()["cursor"] == h("B4")

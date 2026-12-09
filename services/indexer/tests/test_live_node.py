"""
Compares PostgreSQL with a real pq-devnet-1 node at a paused checkpoint. Run by services/e2e-tests/live-chain/run.sh,
which mines with real PoW, stops the miner, runs `api migrate` and the indexer until its cursor reaches the sink.
Skipped unless INDEXER_LIVE_RPC is set (a skip is not a pass).
"""
import json
import os

import pytest

if not os.getenv("INDEXER_LIVE_RPC"):
    pytest.skip("INDEXER_LIVE_RPC not set", allow_module_level=True)

from sqlalchemy import func, select  # noqa: E402

from dbsession import session_maker  # noqa: E402
from helper import KeyValueStore  # noqa: E402
from models import Block, Transaction, TxOutput, Utxo  # noqa: E402
from tests.live_check import rpc, cursor_is_sink  # noqa: E402

PAYOUT = os.environ["PAYOUT_ADDRESS"]


def node_utxos(address):
    resp = rpc("getUtxosByAddressesRequest", {"addresses": [address]})["getUtxosByAddressesResponse"]
    assert not resp.get("error"), resp.get("error")
    return {(e["outpoint"]["transactionId"], int(e["outpoint"].get("index", 0))):
            (int(e["utxoEntry"]["amount"]), int(e["utxoEntry"]["blockDaaScore"]), bool(e["utxoEntry"].get("isCoinbase")))
            for e in resp.get("entries", [])}


def db_utxos(address):
    with session_maker() as s:
        return {(u.transaction_id, u.output_index): (u.amount, u.block_daa_score, u.is_coinbase)
                for u in s.execute(select(Utxo).where(Utxo.address == address)).scalars()}


def test_checkpoint_matches_node():
    dag = rpc("getBlockDagInfoRequest")["getBlockDagInfoResponse"]
    sink = KeyValueStore.get("vspc_last_start_hash")
    assert cursor_is_sink(sink)

    # fresh chain: history starts at genesis, which is still the pruning point
    assert KeyValueStore.get("history_from_genesis") == "true"
    assert KeyValueStore.get("history_start_hash") == dag["pruningPointHash"]

    with session_maker() as s:
        # the node's blockCount excludes genesis; the indexer stores it as the history start
        stored = set(s.execute(select(Block.hash)).scalars())
    assert dag["pruningPointHash"] in stored
    assert len(stored - {dag["pruningPointHash"]}) == int(dag["blockCount"])

    # The node's UTXO set is the virtual view. Transactions accepted only by the virtual (the sink's merge set) are not
    # in the selected-chain acceptance the index covers, and their entries carry the virtual DAA score
    # (docs/product/details/CHAIN_ACCOUNTING.md, "Selected-chain acceptance can lag current virtual funds").
    # Compare the closed prefix exactly and record the virtual tail separately.
    virtual_daa = int(dag["virtualDaaScore"])
    node = node_utxos(PAYOUT)
    tail = {k: v for k, v in node.items() if v[1] == virtual_daa}
    expected = {k: v for k, v in node.items() if v[1] != virtual_daa}
    actual = db_utxos(PAYOUT)
    assert len(expected) > 0, "the miner produced no spendable reward outputs"
    assert actual == expected

    balance = int(rpc("getBalanceByAddressRequest", {"address": PAYOUT})["getBalanceByAddressResponse"]["balance"])
    assert sum(a for a, _, _ in actual.values()) == balance - sum(a for a, _, _ in tail.values())

    with session_maker() as s:
        # every stored reward output is version-1 compact PQ, class pubkey_mldsa_hash, 32-byte commitment
        rows = s.execute(select(TxOutput).where(TxOutput.script_public_key_address == PAYOUT)).scalars().all()
        assert rows and all((o.script_version, o.script_type, len(o.script_public_key)) == (1, "pubkey_mldsa_hash", 32)
                            for o in rows)
        # unaccepted coinbases (e.g. of the sink itself) have no UTXO
        unaccepted = s.execute(select(func.count()).select_from(Transaction)
                               .where(Transaction.is_accepted.is_not(True))).scalar()

    snapshot = {"sink": sink, "utxos": sorted([list(k) + list(v) for k, v in actual.items()]),
                "balance": balance, "virtual_tail": sorted([list(k) + list(v) for k, v in tail.items()]),
                "unaccepted": unaccepted}
    path = os.environ.get("LIVE_SNAPSHOT")
    if os.getenv("LIVE_EXPECT_SAME"):
        assert snapshot == json.load(open(path))
    elif path:
        json.dump(snapshot, open(path, "w"))
    print(f"checkpoint sink={sink} blocks={dag['blockCount']} utxos={len(actual)} indexed_sum={balance - sum(a for a, _, _ in tail.values())} "
          f"node_balance={balance} virtual_tail={len(tail)} "
          f"unaccepted_txs={unaccepted}")

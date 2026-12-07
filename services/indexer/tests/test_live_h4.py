"""H5 money checkpoint on the retained H3 -> H4 devnet (not the standalone corpus rehearsal).

Run only after the genuine H4 receipt and its chain have been retained. Mine until all
receipt transactions are accepted by the selected chain, stop the miner, and let the
indexer catch up to the sink. From services/indexer run:
  LIVE_H4_RECEIPT=/path/h4-receipt.json INDEXER_LIVE_RPC=host:port \
    LIVE_API_URL=http://host:port PAYOUT_ADDRESS=<receipt payout> \
    python -m pytest -q tests/test_live_h4.py
Use the same configured PostgreSQL database as the indexer/API.
A missing receipt is a skip, not H5 qualification. This checks the money checkpoint,
not the separate restart/reorg/socket/browser acceptance criteria.
"""
import json
import os
from pathlib import Path

import pytest


def test_h4_money_checkpoint():
    receipt_path = os.getenv("LIVE_H4_RECEIPT")
    if not receipt_path:
        pytest.skip("LIVE_H4_RECEIPT not set; H5 money checkpoint not run")
    receipt = json.loads(Path(receipt_path).read_text())
    assert receipt["label"] == "H4", "stand-in receipts cannot qualify H5"
    h3 = receipt["h3_receipt"]
    genesis = "1975a83480fb493e8dc0af0a3aea4d9855e59c3269910c9faef6db1d08986cf8"
    assert h3["identity"]["genesis"] == genesis
    assert h3["identity"]["chain_id"] == "3962d65b2902aa871b0bafee60a579b2e9bc1b2c1736d93ecb46fd72cf494f9d"
    assert h3["maturity"]["coinbase_maturity_daa"] == 10
    for var in ("INDEXER_LIVE_RPC", "LIVE_API_URL", "PAYOUT_ADDRESS"):
        assert os.getenv(var), f"{var} required for H5"
    payout = h3["payout_address"]
    assert os.environ["PAYOUT_ADDRESS"] == payout

    from sqlalchemy import select
    from dbsession import session_maker
    from helper import KeyValueStore
    from models import Transaction, TxOutput
    from tests.live_check import cursor_is_sink, rpc
    from tests.test_live_api import get
    from tests.test_live_node import db_utxos, node_utxos

    reward, p1, p2, p3 = (receipt[k] for k in
                          ("reward", "pay_with_change", "receive_after_backup", "spend_recovered"))
    assert reward["outpoint"] == h3["reward"]["outpoint"]
    assert reward["amount"] == h3["reward"]["amount"]
    assert reward["amount"] == p1["amount"] + p1["fee"] + p1["change"]
    reward_tx, reward_index = reward["outpoint"].rsplit(":", 1)
    recovered = {f'{p1["txid"]}:1', f'{p2["txid"]}:0'}
    assert set(receipt["restore"]["recovered"]) == recovered
    assert set(p3["inputs"].split(",")) == recovered
    txids = {reward_tx, p1["txid"], p2["txid"], p3["txid"]}
    assert len(txids) == 4

    sink = KeyValueStore.get("vspc_last_start_hash")
    assert cursor_is_sink(sink), "pause mining and wait for indexer catch-up"
    assert KeyValueStore.get("history_from_genesis") == "true"
    assert KeyValueStore.get("history_start_hash") == genesis
    status, ready = get("/ready")
    assert status == 200 and ready["status"] == "ready", ready

    # Independently obtain the node's accepted IDs (the short retained devnet fixture).
    chain = rpc("getVirtualSelectedParentChainFromBlockRequest",
                {"startHash": genesis, "includeAcceptedTransactionIds": True})
    chain = chain["getVirtualSelectedParentChainFromBlockResponse"]
    assert not chain.get("error"), chain.get("error")
    added = chain.get("addedChainBlockHashes") or []
    accepted = chain.get("acceptedTransactionIds") or []
    assert added and added[-1] == sink, "need complete retained history through sink"
    assert [a["acceptingBlockHash"] for a in accepted] == added
    node_accepted = {txid for a in accepted for txid in a.get("acceptedTransactionIds", [])}
    assert txids <= node_accepted, "receipt transactions must be selected-chain accepted"

    # Address and amounts are derived from the receipt, not the projections under test.
    expected = {
        (reward_tx, int(reward_index)): (reward["amount"], payout, p1["txid"]),
        (p1["txid"], 0): (p1["amount"], p1["to"], p2["txid"]),
        (p1["txid"], 1): (p1["change"], None, p3["txid"]),
        (p2["txid"], 0): (p2["amount"], p2["to"], p3["txid"]),
        (p3["txid"], 0): (p3["amount"], p3["to"], None),
    }
    with session_maker() as s:
        actual = {t.transaction_id: t.is_accepted for t in
                  s.execute(select(Transaction).where(Transaction.transaction_id.in_(txids))).scalars()}
        assert actual == dict.fromkeys(txids, True)
        rows = {(o.transaction_id, o.output_index): o for o in
                s.execute(select(TxOutput).where(TxOutput.transaction_id.in_(txids))).scalars()}
        addresses = set()
        for key, (amount, address, spender) in expected.items():
            o = rows[key]
            assert o.amount == amount and o.script_version == 1
            assert o.script_type == "pubkey_mldsa_hash" and len(o.script_public_key) == 32
            if address is not None:
                assert o.script_public_key_address == address
            assert o.is_spent == (spender is not None)
            assert o.spending_tx_id == spender
            addresses.add(o.script_public_key_address)

    for txid in txids:
        status, tx = get(f"/transactions/{txid}?resolve_previous_outpoints=light")
        assert status == 200 and tx["is_accepted"] is True
        for (parent, index), (amount, address, _) in expected.items():
            if parent == txid:
                out = tx["outputs"][index]
                assert out["amount"] == str(amount)
                if address is not None:
                    assert out["script_public_key_address"] == address
        if txid in {p1["txid"], p3["txid"]}:
            inputs = {f'{i["previous_outpoint_hash"]}:{int(i["previous_outpoint_index"])}' for i in tx["inputs"]}
            assert inputs == ({reward["outpoint"]} if txid == p1["txid"] else recovered)
        if txid == p1["txid"]:
            assert sum(int(i["previous_outpoint_amount"]) for i in tx["inputs"]) - sum(
                int(o["amount"]) for o in tx["outputs"]) == p1["fee"]

    # Compare the selected-chain prefix: the virtual-only tail has the current virtual DAA score.
    daa = int(rpc("getBlockDagInfoRequest")["getBlockDagInfoResponse"]["virtualDaaScore"])
    for address in addresses:
        node = node_utxos(address)
        db = db_utxos(address)
        assert db == {k: v for k, v in node.items() if v[1] != daa}
        status, balance = get(f"/addresses/{address}/balance")
        assert status == 200 and balance["balance"] == str(sum(v[0] for v in db.values()))
        for key, (_, _, spender) in expected.items():
            if spender is not None:
                assert key not in node and key not in db
        if address == p3["to"]:
            assert db[(p3["txid"], 0)][0] == p3["amount"]
    assert KeyValueStore.get("vspc_last_start_hash") == sink and cursor_is_sink(sink)
    print(f"H5 money checkpoint: sink={sink}, H3 reward={reward['outpoint']}, H4 spend={p3['txid']}")

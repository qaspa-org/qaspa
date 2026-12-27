"""H5 money checkpoint on the retained H3 -> H4 chain (not the standalone corpus rehearsal).

Run only after the genuine H4 receipt and its chain have been retained. Mine until all
receipt transactions are accepted by the selected chain, stop the miner, and let the
indexer catch up to the sink. From services/indexer run:
  LIVE_PROFILE=pq-testnet-3 LIVE_H4_RECEIPT=/path/h4-receipt.json INDEXER_LIVE_RPC=host:port \
    LIVE_API_URL=http://host:port PAYOUT_ADDRESS=<receipt payout> \
    python -m pytest -q tests/test_live_h4.py
Use the same configured PostgreSQL database as the indexer/API.
A missing receipt is a skip, not H5 qualification. This checks the money checkpoint,
not the separate restart/reorg/socket/browser acceptance criteria.
"""
import hashlib
import json
import os
import re
from pathlib import Path

import pytest


def test_h4_money_checkpoint():
    receipt_path = os.getenv("LIVE_H4_RECEIPT")
    if not receipt_path:
        pytest.skip("LIVE_H4_RECEIPT not set; H5 money checkpoint not run")
    receipt = json.loads(Path(receipt_path).read_text())
    assert receipt["label"] == "H4", "stand-in receipts cannot qualify H5"
    h3 = receipt["h3_receipt"]
    source = h3["source"]
    assert type(source["mining_run_id"]) is int and source["mining_run_id"] > 0
    assert re.fullmatch(r"[0-9a-f]{40}", source["mining_commit"])
    assert re.fullmatch(r"[0-9a-f]{40}", receipt["wallet_commit"])
    original_bytes = Path(receipt_path).with_name("h3-receipt.original.json").read_bytes()
    assert hashlib.sha256(original_bytes).hexdigest() == source["h3_receipt_sha256"]
    original = json.loads(original_bytes)
    assert original["schema"] == "qaspa.mining.h3-node.v1"
    assert original["wallet"] == source["h2"]
    assert original["reward"]["is_coinbase"] is True
    from tests.live_profile import expected_profile
    profile = expected_profile()
    genesis = profile["genesis_hash"]
    assert h3["identity"]["genesis"] == genesis
    assert h3["identity"]["chain_id"] == profile["chain_id"]
    assert h3["maturity"]["coinbase_maturity_daa"] == profile["maturity"]
    if profile["profile"] == "pq-testnet-3":
        assert receipt["wallet_commit"] == source["mining_commit"] == os.environ["SOURCE_SHA"]
        boundary = receipt["maturity_boundary"]
        maturity = h3["reward"]["block_daa_score"] + profile["maturity"]
        assert boundary["refused_at"] == maturity - 1 and boundary["submitted_at"] == maturity
    for var in ("INDEXER_LIVE_RPC", "LIVE_API_URL", "PAYOUT_ADDRESS"):
        assert os.getenv(var), f"{var} required for H5"
    payout = h3["payout_address"]
    assert os.environ["PAYOUT_ADDRESS"] == payout

    from sqlalchemy import select
    from dbsession import session_maker
    from helper import KeyValueStore
    from models import Transaction, TxOutput
    from tests.live_check import all_blocks, cursor_is_sink, identity_at, rpc, selected_chain, transaction_bytes
    from tests.oracle import Oracle
    from tests.test_live_api import get
    from tests.test_live_node import db_utxos, node_utxos

    reward, p1, p2, p3 = (receipt[k] for k in
                          ("reward", "pay_with_change", "receive_after_backup", "spend_recovered"))
    assert reward["outpoint"] == h3["reward"]["outpoint"]
    assert reward["amount"] == h3["reward"]["amount"]
    assert reward["amount"] == p1["amount"] + p1["fee"] + p1["change"]
    assert p1["amount"] == p2["amount"] + p2["fee"] + p2["change"]
    assert p1["change"] + p2["amount"] == p3["amount"] + p3["fee"] + p3["change"]
    assert all(p["change"] > 0 for p in (p1, p2, p3))
    reward_tx, reward_index = reward["outpoint"].rsplit(":", 1)
    recovered = {f'{p1["txid"]}:1', f'{p2["txid"]}:0'}
    assert set(receipt["restore"]["recovered"]) == recovered
    assert set(p3["inputs"].split(",")) == recovered
    txids = {reward_tx, p1["txid"], p2["txid"], p3["txid"]}
    assert len(txids) == 4
    assert original["reward"]["transaction_id"] == reward_tx
    assert original["reward"]["output_index"] == int(reward_index)
    assert int(original["reward"]["amount_sompi"]) == reward["amount"]
    assert set(receipt["selected_checkpoint"]["accepted"]) == txids

    sink = KeyValueStore.get("vspc_last_start_hash")
    assert cursor_is_sink(sink), "pause mining and wait for indexer catch-up"
    assert KeyValueStore.get("history_from_genesis") == "true"
    assert KeyValueStore.get("history_start_hash") == genesis
    status, ready = get("/ready")
    assert status == 200 and ready["status"] == "ready", ready

    # Read through the complete selected chain, including qualification runs beyond one RPC page.
    endpoint = os.environ["INDEXER_LIVE_RPC"]
    identity = identity_at(endpoint, genesis)
    assert identity["genesis_parentless"] and identity["utxo_indexed"]
    chain = selected_chain(endpoint, genesis)
    oracle = Oracle(genesis)
    oracle.observe_blocks(all_blocks(endpoint, genesis))
    oracle.observe_chain(chain)
    assert oracle.checkpoint == sink and chain[-1][0] == sink
    assert txids <= set(oracle.accepted)
    retained_sink = receipt["selected_checkpoint"]["sink"]
    prefix = chain[:[block for block, _ in chain].index(retained_sink) + 1]
    assert txids <= {txid for _, ids in prefix for txid in ids}

    # Address and amounts are derived from the receipt, not the projections under test.
    expected = {
        (reward_tx, int(reward_index)): (reward["amount"], payout, p1["txid"]),
        (p1["txid"], 0): (p1["amount"], p1["to"], p2["txid"]),
        (p1["txid"], 1): (p1["change"], None, p3["txid"]),
        (p2["txid"], 0): (p2["amount"], p2["to"], p3["txid"]),
        (p2["txid"], 1): (p2["change"], None, None),
        (p3["txid"], 0): (p3["amount"], p3["to"], None),
        (p3["txid"], 1): (p3["change"], None, None),
    }
    with session_maker() as s:
        stored = transaction_bytes(s, txids)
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
            assert o.script_public_key_address
            if key == (reward_tx, int(reward_index)):
                assert bytes(o.script_public_key).hex() == original["reward"]["script_hex"]
            addresses.add(o.script_public_key_address)

    for txid in txids:
        status, tx = get(f"/transactions/{txid}?resolve_previous_outpoints=light")
        assert status == 200 and tx["is_accepted"] is True
        evidence = oracle.verify_transaction(txid, stored, tx, profile["witness_bytes"])
        if profile["profile"] == "pq-testnet-3" and txid == p1["txid"]:
            for key in ("txid", "full_hash", "witness_sha256"):
                assert evidence[key] == boundary["original"][key]
        print("H5 transaction", json.dumps(evidence, sort_keys=True))
        for (parent, index), (amount, address, _) in expected.items():
            if parent == txid:
                out = tx["outputs"][index]
                assert out["amount"] == str(amount)
                if address is not None:
                    assert out["script_public_key_address"] == address
        payments = {
            p1["txid"]: (p1, {reward["outpoint"]}),
            p2["txid"]: (p2, {f'{p1["txid"]}:0'}),
            p3["txid"]: (p3, recovered),
        }
        if txid in payments:
            payment, want_inputs = payments[txid]
            inputs = {f'{i["previous_outpoint_hash"]}:{int(i["previous_outpoint_index"])}' for i in tx["inputs"]}
            assert inputs == want_inputs and len(tx["inputs"]) == len(want_inputs)
            assert len(tx["outputs"]) == 2
            assert sum(int(i["previous_outpoint_amount"]) for i in tx["inputs"]) - sum(
                int(o["amount"]) for o in tx["outputs"]) == payment["fee"]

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
        for key, (amount, _, spender) in expected.items():
            if spender is None and rows[key].script_public_key_address == address:
                assert db[key][0] == amount
                assert node[key][0] == amount
    assert KeyValueStore.get("vspc_last_start_hash") == sink and cursor_is_sink(sink)
    print(f"H5 money checkpoint: sink={sink}, H3 reward={reward['outpoint']}, H4 spend={p3['txid']}")

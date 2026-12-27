"""
Money check on the selected live chain (services/e2e-tests/live-chain/run.sh, money phase).

pay1: corpus key 0 (miner payout) -> key 1, amount A, change to key 0, signed by the Core PQ signer.
pay2: key 1 spends the received output -> key 2, amount B, change to key 1.

At a paused checkpoint (miner stopped, indexer cursor = sink), the node's UTXO set, the PostgreSQL rows and the Go REST
API agree on the same outpoints and exact sompi. Skipped unless LIVE_MONEY is set (a skip is not a pass).
"""
import json
import os

import pytest

if not os.getenv("LIVE_MONEY"):
    pytest.skip("LIVE_MONEY not set", allow_module_level=True)

from sqlalchemy import select  # noqa: E402

from dbsession import session_maker  # noqa: E402
from models import Transaction  # noqa: E402
from tests.live_check import rpc  # noqa: E402
from tests.test_live_api import address_page, get  # noqa: E402
from tests.test_live_node import db_utxos, node_utxos  # noqa: E402

pay1, pay2 = [json.loads(line) for line in open(os.environ["LIVE_MONEY"]).read().split()][:2]
K0, K1, K2 = pay1["from"], pay1["to"], pay2["to"]
FEE = int(pay1["fee"])


def outpoints(spent):
    return {(op.rsplit(":", 1)[0], int(op.rsplit(":", 1)[1])) for op in spent}


def closed_node_view(address):
    """The node's UTXOs minus the virtual tail (accepted only by the virtual, see test_live_node)."""
    virtual_daa = int(rpc("getBlockDagInfoRequest")["getBlockDagInfoResponse"]["virtualDaaScore"])
    return {k: v for k, v in node_utxos(address).items() if v[1] != virtual_daa}


def test_payments_are_accepted_and_spent_outputs_are_gone():
    assert pay2["from"] == K1 and pay2["spent"] == [f"{pay1['txid']}:0"], "pay2 must spend exactly the received output"
    with session_maker() as s:
        accepted = {t.transaction_id: t.is_accepted for t in
                    s.execute(select(Transaction).where(Transaction.transaction_id.in_([pay1["txid"], pay2["txid"]])))
                    .scalars()}
    assert accepted == {pay1["txid"]: True, pay2["txid"]: True}
    for spent in outpoints(pay1["spent"]) | outpoints(pay2["spent"]):
        assert spent not in db_utxos(K0) | db_utxos(K1), spent
        assert spent not in node_utxos(K0) | node_utxos(K1), spent


@pytest.mark.parametrize("address", ["K0", "K1", "K2"])
def test_node_and_database_hold_the_same_utxos(address):
    a = {"K0": K0, "K1": K1, "K2": K2}[address]
    assert db_utxos(a) == closed_node_view(a)


def test_recipient_and_change_outputs_are_exact():
    a, b = int(pay1["amount"]), int(pay2["amount"])
    assert db_utxos(K2) == {(pay2["txid"], 0): (b, db_utxos(K2)[(pay2["txid"], 0)][1], False)}
    change2 = a - b - FEE
    assert int(pay2["change"]) == change2 and int(pay2["inputs_total"]) == a
    assert {k: v[0] for k, v in db_utxos(K1).items()} == {(pay2["txid"], 1): change2}
    if int(pay1["change"]):
        assert db_utxos(K0)[(pay1["txid"], 1)][0] == int(pay1["change"])


def test_rest_balances_and_transaction_detail_are_exact():
    a, b = int(pay1["amount"]), int(pay2["amount"])
    for addr, want in ((K2, b), (K1, a - b - FEE)):
        status, bal = get(f"/addresses/{addr}/balance")
        assert status == 200 and bal["balance"] == str(want), (addr, bal)

    status, tx = get(f"/transactions/{pay1['txid']}?resolve_previous_outpoints=light")  # as the explorer asks
    assert status == 200 and tx["is_accepted"] is True
    assert [(o["amount"], o["script_public_key_address"]) for o in tx["outputs"]] == \
        [(pay1["amount"], K1)] + ([(pay1["change"], K0)] if int(pay1["change"]) else [])
    # the REST input contract (kaspa-rest-server compatible) carries the index as a decimal string
    assert {(i["previous_outpoint_hash"], int(i["previous_outpoint_index"])) for i in tx["inputs"]} == \
        outpoints(pay1["spent"])
    assert sum(int(i["previous_outpoint_amount"]) for i in tx["inputs"]) == int(pay1["inputs_total"])
    assert all(i["previous_outpoint_address"] == K0 for i in tx["inputs"])
    fee = int(pay1["inputs_total"]) - sum(int(o["amount"]) for o in tx["outputs"])
    assert fee == FEE


def test_rest_history_shows_received_and_spent_per_transaction():
    status, page = get(f"/addresses/{K1}/full-transactions?limit=10")
    assert status == 200 and page["total"] == 2
    rows = {t["transactionId"]: (t["received"], t["spent"]) for t in page["transactions"]}
    a, b = int(pay1["amount"]), int(pay2["amount"])
    assert rows == {pay1["txid"]: (str(a), "0"), pay2["txid"]: (str(a - b - FEE), str(a))}
    history = address_page(f"/addresses/{K0}/full-transactions", "transactions")
    row = next(t for t in history if t["transactionId"] == pay1["txid"])
    assert (row["received"], row["spent"]) == (pay1["change"], pay1["inputs_total"])
    print(f"money pay1={pay1['txid']} A={a} pay2={pay2['txid']} B={b} fee={FEE} change1={pay1['change']}")

"""
Reorg of a real PQ spend (services/e2e-tests/live-chain/run.sh, reorg phase).

pay3 (corpus key 2 -> key 3, change to key 2) is accepted on node A's selected chain. A second node B, forked from A
before pay3, mines a heavier branch while disconnected and then reconnects, so A's chain blocks with pay3 leave the
selected chain. Mining continues and a new chain block accepts pay3 again.

LIVE_REORG_STAGE is one of:
- accepted: before the reorg;
- removed: after it, with no more mining. pay3 is not accepted on the selected chain, key 3 has nothing, and key 2's
  spent output is back;
- reaccepted: after more mining.

At every stage, the indexed UTXOs of keys 0-3 equal the node's view without the virtual tail, at the paused checkpoint.
"""
import json
import os

import pytest

if not os.getenv("LIVE_REORG_STAGE"):
    pytest.skip("LIVE_REORG_STAGE not set", allow_module_level=True)

from sqlalchemy import select  # noqa: E402

from dbsession import session_maker  # noqa: E402
from helper import KeyValueStore  # noqa: E402
from models import Transaction  # noqa: E402
from tests.live_check import cursor_is_sink, rpc  # noqa: E402
from tests.test_live_money import closed_node_view  # noqa: E402
from tests.test_live_node import db_utxos, node_utxos  # noqa: E402

STAGE = os.environ["LIVE_REORG_STAGE"]
pay1, pay2, pay3 = (json.loads(line) for line in open(os.environ["LIVE_MONEY"]).read().split())
KEYS = [pay1["from"], pay1["to"], pay2["to"], pay3["to"]]


def accepted(txid):
    with session_maker() as s:
        t = s.execute(select(Transaction).where(Transaction.transaction_id == txid)).scalar_one_or_none()
        return t.is_accepted if t else None, t.accepting_block_hash if t else None


@pytest.mark.parametrize("key", range(4))
def test_index_equals_node_view(key):
    assert cursor_is_sink(KeyValueStore.get("vspc_last_start_hash"))
    expected = closed_node_view(KEYS[key])
    if STAGE == "removed" and key == 2:
        # After the reconnect the virtual merges A's old tips, so the node's UTXO view already applies pay3 again.
        # Its output sits in the virtual tail (excluded below), and the output it spends is missing from the node view
        # for that reason only. The selected chain has not accepted pay3, so the index keeps that output.
        virtual_daa = int(rpc("getBlockDagInfoRequest")["getBlockDagInfoResponse"]["virtualDaaScore"])
        tail3 = {k: v for k, v in node_utxos(KEYS[3]).items() if v[1] == virtual_daa}
        assert (pay3["txid"], 0) in tail3, "pay3 must be accepted only by the virtual at this point"
        [spent] = [(op.rsplit(":", 1)[0], int(op.rsplit(":", 1)[1])) for op in pay3["spent"]]
        assert spent not in node_utxos(KEYS[2]) and spent in db_utxos(KEYS[2])
        amount, daa, is_coinbase = db_utxos(KEYS[2])[spent]
        assert (amount, is_coinbase) == (int(pay2["amount"]), False)  # independent of the DB: pay2's recorded output
        expected[spent] = (amount, daa, is_coinbase)
    assert db_utxos(KEYS[key]) == expected


def test_pay3_state():
    is_accepted, block = accepted(pay3["txid"])
    k2, k3 = db_utxos(pay2["to"]), db_utxos(pay3["to"])
    spent = (pay2["txid"], 0)
    if STAGE == "removed":
        assert is_accepted is False  # the row exists and is unaccepted, not missing
        assert k3 == {}
        assert spent in k2 and k2[spent][0] == int(pay2["amount"])  # the spent output is back
    else:
        assert is_accepted is True and block
        assert {k: v[0] for k, v in k3.items()} == {(pay3["txid"], 0): int(pay3["amount"])}
        assert spent not in k2
    path = os.environ.get("LIVE_REORG_BLOCKS")
    if path:  # the accepting block before and after the reorg
        blocks = json.load(open(path)) if os.path.exists(path) else {}
        blocks[STAGE] = block
        json.dump(blocks, open(path, "w"))
        if STAGE == "reaccepted":
            assert blocks["reaccepted"] != blocks["accepted"], "pay3 must be accepted again by a different chain block"
    print(f"reorg stage={STAGE} pay3={pay3['txid']} accepted={is_accepted} accepting_block={block}")

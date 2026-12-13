"""
REST view of the same checkpoint as test_live_node.py: /ready, balance, UTXOs and a transaction from the Go API, compared
with the node and PostgreSQL. Run by services/e2e-tests/live-chain/run.sh; skipped unless LIVE_API_URL is set.
"""
import json
import os
import urllib.error
import urllib.request

import pytest

if not os.getenv("LIVE_API_URL"):
    pytest.skip("LIVE_API_URL not set", allow_module_level=True)

from sqlalchemy import or_, select  # noqa: E402

from dbsession import session_maker  # noqa: E402
from helper import KeyValueStore  # noqa: E402
from models import Block, Utxo  # noqa: E402
from models.Variable import KeyValueModel  # noqa: E402

API = os.environ["LIVE_API_URL"]
PAYOUT = os.environ["PAYOUT_ADDRESS"]


def get(path):
    try:
        with urllib.request.urlopen(API + path, timeout=10) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read())


def stored_receipt():
    """What the indexer stored behind /ready: every coverage reason, the backfill target and the cursor's DAA score."""
    with session_maker() as s:
        rows = dict(s.execute(select(KeyValueModel.key, KeyValueModel.value).where(or_(
            KeyValueModel.key.like("coverage_%"),
            KeyValueModel.key.in_([KeyValueStore.INCOMPLETE_KEY, KeyValueStore.BACKFILL_TARGET_KEY,
                                   "vspc_last_start_hash"])))).all())
        cursor = rows.get("vspc_last_start_hash")
        rows["cursor_daa_score"] = cursor and s.execute(select(Block.daa_score).where(Block.hash == cursor)).scalar()
    return rows


def test_ready_reports_expected_chain_and_coverage():
    status, body = get("/ready")
    assert (status, body["status"]) == (200, "ready"), {"ready": body, "stored": stored_receipt()}
    assert body["checks"] == {"database": "ok", "schema": "ok", "index_progress": "ok", "chain": "ok", "node_chain": "ok",
                              "freshness": "ok", "capabilities": "ok"}
    assert body["coverage"]["history_from_genesis"] is True
    # the indexer's explicit claim, validated by the API against its schema and the stored coverage
    caps = body["coverage"]["history_capabilities"]
    assert (caps["accepted_transactions"], caps["address_history"], caps["current_funds"]) == \
        ("complete", "complete", "indexed"), caps
    assert set(body["coverage"]["views"].values()) == {"complete"}, body["coverage"]["views"]


def test_wrong_chain_instance_is_not_ready():
    url = os.getenv("LIVE_WRONG_CHAIN_API_URL")
    if not url:
        pytest.skip("no wrong-chain API instance")
    with pytest.raises(urllib.error.HTTPError) as e:
        urllib.request.urlopen(url + "/ready", timeout=10)
    body = json.loads(e.value.read())
    assert (e.value.code, body["status"], body["checks"]["chain"]) == (503, "not_ready", "wrong_chain")


def test_balance_and_utxos_match_the_index_exactly():
    with session_maker() as s:
        rows = {(u.transaction_id, u.output_index): u for u in s.execute(select(Utxo).where(Utxo.address == PAYOUT)).scalars()}
    assert rows

    status, bal = get(f"/addresses/{PAYOUT}/balance")
    assert status == 200 and bal["balance"] == str(sum(u.amount for u in rows.values()))  # exact decimal string

    status, page = get(f"/addresses/{PAYOUT}/utxos?limit=500")
    assert status == 200 and page["total"] == len(rows)
    got = {(x["outpoint"]["transactionId"], x["outpoint"]["index"]): x["utxoEntry"] for x in page["utxos"]}
    assert set(got) == set(rows)
    for key, e in got.items():
        u = rows[key]
        assert e["amount"] == str(u.amount)
        assert e["blockDaaScore"] == u.block_daa_score and e["isCoinbase"] == u.is_coinbase
        assert e["scriptPublicKey"] == {"version": 1, "scriptPublicKey": bytes(u.script_public_key).hex()}
        assert e["scriptType"] == "pubkey_mldsa_hash" and len(e["scriptPublicKey"]["scriptPublicKey"]) == 64


def test_transaction_detail_has_exact_amount_and_actual_script():
    with session_maker() as s:
        u = s.execute(select(Utxo).where(Utxo.address == PAYOUT).limit(1)).scalar_one()
    status, tx = get(f"/transactions/{u.transaction_id}")
    assert status == 200, tx
    out = tx["outputs"][u.output_index]
    assert out["amount"] == str(u.amount)
    assert (out["script_version"], out["script_public_key"], out["script_public_key_type"]) == \
        (1, bytes(u.script_public_key).hex(), "pubkey_mldsa_hash")
    assert tx["is_accepted"] is True


def test_api_connected_to_other_node_is_not_ready():
    url = os.getenv("LIVE_WRONG_NODE_API_URL")
    if not url:
        pytest.skip("LIVE_WRONG_NODE_API_URL not set")
    with pytest.raises(urllib.error.HTTPError) as e:
        urllib.request.urlopen(url + "/ready", timeout=30)
    body = json.loads(e.value.read())
    assert (e.value.code, body["status"]) == (503, "not_ready")
    assert body["checks"]["chain"] == "ok", body
    assert body["checks"]["node_chain"] == "unverified", body
    assert body["checks"]["freshness"] == "unknown", body


def test_address_history_lists_only_accepted_transactions():
    """Every accepted reward to the payout is one received history row; the unaccepted sink coinbase is not listed."""
    with session_maker() as s:
        n = len(s.execute(select(Utxo).where(Utxo.address == PAYOUT)).scalars().all())
    status, count = get(f"/addresses/{PAYOUT}/transactions-count")
    assert status == 200 and count["total"] == n, count
    status, page = get(f"/addresses/{PAYOUT}/full-transactions?limit=100")
    assert status == 200 and page["total"] == n
    rows = page["transactions"]
    assert len(rows) == n and len({t["transactionId"] for t in rows}) == n  # one row per transaction
    assert all(int(t["received"]) > 0 and t["spent"] == "0" for t in rows)  # coinbase-only chain: rewards only
    with session_maker() as s:
        rewards = {u.transaction_id: u.amount for u in s.execute(select(Utxo).where(Utxo.address == PAYOUT)).scalars()}
    assert {t["transactionId"]: int(t["received"]) for t in rows} == rewards


def test_top_addresses_amount_is_exact_sompi():
    """The rich list reports the payout's exact indexed sompi as a string, not truncated whole KAS."""
    with session_maker() as s:
        total = sum(u.amount for u in s.execute(select(Utxo).where(Utxo.address == PAYOUT)).scalars())
    status, top = get("/addresses/top")
    assert status == 200
    entry = next(e for e in top[0]["ranking"] if e["address"] == PAYOUT)
    assert entry["amount"] == str(total)


def test_landing_activity_matches_index_at_paused_checkpoint():
    """Validate every displayed transaction against its actual appearances and exact indexed outputs."""
    from sqlalchemy import text
    status, ready = get("/ready")
    assert status == 200, ready
    status, dag = get("/api/landing-dag")
    assert status == 200, dag
    hashes = [b["hash"] for b in dag["blocks"][:4]]
    with session_maker() as s:
        appearances = s.execute(text("""
            SELECT tb.transaction_id, b.timestamp FROM transaction_blocks tb
            JOIN blocks b ON b.hash=tb.block_hash WHERE tb.block_hash=ANY(:hashes)
        """), {"hashes": hashes}).all()
        times = {}
        for tx_id, stamp in appearances:
            times[tx_id] = max(times.get(tx_id, stamp), stamp)
        expected = sorted(times, key=lambda tx_id: (times[tx_id], tx_id), reverse=True)[:8]
        assert [row["id"] for row in dag["transactions"]] == expected
        for row in dag["transactions"]:
            tx = s.execute(text("SELECT subnetwork_id, is_accepted FROM transactions WHERE transaction_id=:id"), {"id": row["id"]}).one()
            amounts = s.execute(text("SELECT amount FROM tx_outputs WHERE transaction_id=:id"), {"id": row["id"]}).scalars().all()
            assert row["timestampMs"] == str(times[row["id"]])
            assert row["accepted"] == tx.is_accepted
            assert row["kind"] == ("mining_reward" if tx.subnetwork_id == "0100000000000000000000000000000000000000" else "transaction")
            assert row["outputTotalSompi"] == (str(sum(amounts)) if amounts else None)
        funds = ready.get("checks", {}).get("capabilities") == "ok" and ready["coverage"].get("history_capabilities", {}).get("current_funds") == "indexed"
        if funds:
            assert dag["supplyCheckpoint"] == ready["coverage"]["cursor"]
            total = s.execute(text("SELECT COALESCE(SUM(amount),0) FROM utxos")).scalar_one()
            assert dag["indexedSupplySompi"] == str(total)
        else:
            assert "indexedSupplySompi" not in dag

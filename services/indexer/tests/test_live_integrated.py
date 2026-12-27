"""
G7.5/G8.3 checkpoint of the integrated Stage B scenario (services/e2e-tests/live-chain/integrated.sh).

At one observation checkpoint the expected state is built by tests/oracle.py from node A's own RPC answers (every block
body and the selected chain from genesis) and checked against the controlled transaction plan (the wallet CLI's own
txids, amounts, fees and change). Then every surface is compared with it, never with each other:
  nodes      the other nodes' selected chains and accepted transactions; their UTXOs by address
  SQL        blocks, raw transactions and appearances, accepted transactions and accepting blocks, UTXOs, spends,
             address history (no duplicate rows), selected-chain blocks and the durable cursor
  REST       /ready, balances, UTXOs (paged), transactions with their accepted state and exact output amounts,
             address history without double counting
  Socket.IO  every new-block hint names a block of this chain; a duplicate, missed or reconnect triggers an
             authoritative REST refetch, which must equal the oracle
If node A's DAG changes while the checkpoint is read (block count, virtual DAA score or tips), it is taken again.

Environment: LIVE_STAGE, LIVE_PLAN (JSON lines), LIVE_EXPECT ("name=accepted|removed|reaccepted:<stage>|absent",
comma separated), LIVE_NODES ("A=host:port,B=...", A first), LIVE_COMPARE (names that must equal A),
LIVE_LAGGING ("C:name,..." a node without a plan transaction), LIVE_ADDRESSES (extra addresses), LIVE_API_URL,
LIVE_SOCKET_LOG, LIVE_EVIDENCE (directory), EXPECTED_GENESIS_HASH, SQL_URI. Skipped unless LIVE_STAGE is set
(a skip is not a pass: integrated.sh fails on any skip).
"""
import json
import os
import time
import urllib.error
import urllib.request
from pathlib import Path

import pytest

if not os.getenv("LIVE_STAGE"):
    pytest.skip("LIVE_STAGE not set", allow_module_level=True)

from sqlalchemy import func, select  # noqa: E402

from dbsession import session_maker  # noqa: E402
from helper import KeyValueStore  # noqa: E402
from models import AddressTx, Block, Transaction, TransactionBlock, TxOutput, Utxo  # noqa: E402
from tests.live_check import all_blocks, durable_cursor, dag_at, dag_state, identity_at, selected_chain, utxos_at  # noqa: E402
from tests.live_check import transaction_bytes  # noqa: E402
from tests.live_profile import expected_profile  # noqa: E402
from tests.oracle import Oracle  # noqa: E402

STAGE = os.environ["LIVE_STAGE"]
GENESIS = os.environ["EXPECTED_GENESIS_HASH"]
NODES = dict(n.split("=", 1) for n in os.environ["LIVE_NODES"].split(","))
A = next(iter(NODES))
COMPARE = [n for n in os.getenv("LIVE_COMPARE", "").split(",") if n and n != A]
LAGGING = [tuple(x.split(":", 1)) for x in os.getenv("LIVE_LAGGING", "").split(",") if x]
PLAN = {p["name"]: p for p in (json.loads(line) for line in Path(os.environ["LIVE_PLAN"]).read_text().splitlines()
                                if line.strip())}
EXPECT = dict(x.split("=", 1) for x in os.getenv("LIVE_EXPECT", "").split(",") if x)
API = os.environ["LIVE_API_URL"]
EVIDENCE = Path(os.environ["LIVE_EVIDENCE"])
ATTEMPTS = 5


def get(path):
    try:
        with urllib.request.urlopen(API + path, timeout=20) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"null")


def paged(path, key):
    rows, offset = [], 0
    while True:
        status, page = get(f"{path}{'&' if '?' in path else '?'}limit=500&offset={offset}")
        assert status == 200, (path, status, page)
        rows += page[key]
        offset += len(page[key])
        if not page[key] or offset >= page["total"]:
            assert len(rows) == page["total"], (path, len(rows), page["total"])
            return rows


def node_oracle(endpoint):
    oracle = Oracle(GENESIS)
    oracle.observe_blocks(all_blocks(endpoint, GENESIS))
    oracle.observe_chain(selected_chain(endpoint, GENESIS))
    return oracle


def sql_view():
    with session_maker() as s:
        history_rows = s.execute(select(func.count()).select_from(AddressTx)).scalar()
        txids = set(s.execute(select(Transaction.transaction_id)).scalars())
        view = {
            "blocks": set(s.execute(select(Block.hash)).scalars()),
            "raw": txids,
            **transaction_bytes(s, txids),
            "appearances": set(map(tuple, s.execute(select(TransactionBlock.transaction_id,
                                                           TransactionBlock.block_hash)).all())),
            "unspent": {(u.transaction_id, u.output_index): (u.address, u.amount)
                        for u in s.execute(select(Utxo)).scalars()},
            "spent": {(o.transaction_id, o.output_index): o.spending_tx_id
                      for o in s.execute(select(TxOutput).where(TxOutput.is_spent.is_(True))).scalars()},
            "history": {(a.address, a.transaction_id, a.is_input): a.amount
                        for a in s.execute(select(AddressTx)).scalars()},
            "cursor": durable_cursor(s),
            "chain_blocks": set(s.execute(select(Block.hash).where(Block.is_chain_block.is_(True))).scalars()),
        }
    view["history_rows"] = history_rows
    view["identity"] = {k: KeyValueStore.get(k) for k in
                        ("network_name", "history_start_hash", "history_from_genesis", KeyValueStore.INCOMPLETE_KEY)}
    return view


def addresses():
    result = {p["to"] for p in PLAN.values()} | {a for a in os.getenv("LIVE_ADDRESSES", "").split(",") if a}
    return sorted(result)


def rest_view(oracle_addresses):
    status, ready = get("/ready")
    view = {"ready": (status, ready), "balances": {}, "utxos": {}, "transactions": {}, "history": {}}
    for a in oracle_addresses:
        status, bal = get(f"/addresses/{a}/balance")
        view["balances"][a] = (status, bal.get("balance") if isinstance(bal, dict) else bal)
        view["utxos"][a] = {(u["outpoint"]["transactionId"], int(u["outpoint"]["index"])): u["utxoEntry"]["amount"]
                            for u in paged(f"/addresses/{a}/utxos", "utxos")}
        view["history"][a] = [t["transactionId"] for t in paged(f"/addresses/{a}/full-transactions", "transactions")]
    for name, p in PLAN.items():
        view["transactions"][name] = get(f"/transactions/{p['txid']}?resolve_previous_outpoints=light")
    return view


def read_socket(offset):
    path = os.getenv("LIVE_SOCKET_LOG")
    lines = Path(path).read_text().splitlines() if path and Path(path).exists() else []
    return [json.loads(line) for line in lines[offset:] if line.strip()], len(lines)


def take():
    """One stable checkpoint: node A unchanged from before the first read to after the last one."""
    for attempt in range(1, ATTEMPTS + 1):
        before = dag_state(NODES[A])
        oracle = node_oracle(NODES[A])
        others = {n: node_oracle(NODES[n]) for n in COMPARE + [n for n, _ in LAGGING]}
        sql = sql_view()
        rest = rest_view(addresses())
        after = dag_state(NODES[A])
        if before == after and sql["cursor"] == oracle.checkpoint:
            return {"attempts": attempt, "dag": after, "network": dag_at(NODES[A])["networkName"], "oracle": oracle, "others": others, "sql": sql, "rest": rest}
        print(f"checkpoint {STAGE}: node A moved or the cursor lags ({before[:2]} -> {after[:2]}, "
              f"cursor {sql['cursor']} vs sink {oracle.checkpoint}); taking it again")
        time.sleep(2)
    raise AssertionError(f"no stable checkpoint after {ATTEMPTS} attempts")


@pytest.fixture(scope="module")
def cp():
    data = take()
    data["results"] = {}
    yield data
    view = data["oracle"].view()
    prior = EVIDENCE / "checkpoints"
    prior.mkdir(parents=True, exist_ok=True)
    plan_state = {n: {"txid": p["txid"], "accepting_block": view["accepted"].get(p["txid"]),
                      "observed": p["txid"] in view["raw"]} for n, p in PLAN.items()}
    provenance = json.loads((EVIDENCE / "provenance.json").read_text())
    (prior / f"{STAGE}.json").write_text(json.dumps({
        "source_sha": provenance["source_sha"], "profile": expected_profile()["profile"],
        "profile_vector_sha256": provenance["profile_vector_sha256"],
        "payment_vector_sha256": provenance["payment_vector_sha256"],
        "index": {"cursor": data["sql"]["cursor"], "coverage": data["rest"]["ready"][1]["coverage"]},
        "stage": STAGE, "attempts": data["attempts"], "blocks": data["dag"][0], "virtual_daa": data["dag"][1],
        "tips": list(data["dag"][2]), "sink": view["cursor"], "accepted_transactions": len(view["accepted"]),
        "raw_transactions": len(view["raw"]), "unspent_outputs": len(view["unspent"]),
        "plan": plan_state, "balances": {a: view["balances"].get(a, 0) for a in addresses()},
        "nodes": {n: identity_at(e, GENESIS) for n, e in NODES.items() if n in [A] + COMPARE},
        "results": data["results"]}, indent=1, sort_keys=True))


def record(cp, name, value):
    cp["results"][name] = value


def check_payload_bytes_at_checkpoint(cp):
    # RPC supplies hex, not UTF-8. Compare every stored transaction to the independent node observation,
    # including real coinbase payloads and ordinary payments, at every existing restart/reorg/backfill checkpoint.
    expected = {txid: bytes.fromhex(tx["payload"]).hex() for txid, tx in cp["oracle"].txs.items()}
    assert cp["sql"]["payloads"] == expected
    # Protocol subnetwork IDs are exactly 20 bytes. Keep the oracle independent of the indexer implementation.
    coinbase_subnetwork = bytes([1] + [0] * 19).hex()
    rewards = [txid for txid, tx in cp["oracle"].txs.items()
               if txid in cp["oracle"].accepted and
               tx["subnetworkId"] == coinbase_subnetwork and expected[txid]]
    assert rewards, "checkpoint must contain an accepted coinbase with a nonempty payload"
    reward = rewards[0]
    status, body = get(f"/transactions/{reward}")
    assert status == 200, body
    witness_bytes = expected_profile()["witness_bytes"]
    evidence = [cp["oracle"].verify_transaction(reward, cp["sql"], body, witness_bytes)]
    for name, p in PLAN.items():
        status, body = cp["rest"]["transactions"][name]
        if p["txid"] in expected:
            assert status == 200, body
            observed = cp["oracle"].verify_transaction(p["txid"], cp["sql"], body, witness_bytes)
            assert observed["full_hash"] == p["full_hash"] and observed["witness_sha256"] == p["witness_sha256"]
            evidence.append(observed)
    record(cp, "payload_bytes", {"rows": len(expected), "reward": reward, "transactions": evidence})


def test_plan_transactions_on_the_selected_chain(cp):
    """The node's selected chain holds each plan transaction exactly as the plan expects at this stage."""
    view = cp["oracle"].view()
    created = cp["oracle"].created()
    for name, state in EXPECT.items():
        p = PLAN[name]
        txid = p["txid"]
        if state == "absent":
            assert txid not in view["raw"], name
            continue
        assert txid in view["raw"], f"{name} {txid} was never observed by node A"
        if state == "removed":
            assert txid not in view["accepted"], f"{name} must not be accepted on the selected chain"
            continue
        assert txid in view["accepted"], f"{name} {txid} is not accepted on node A's selected chain"
        if state.startswith("reaccepted:"):
            earlier = json.loads((EVIDENCE / "checkpoints" / f"{state.split(':', 1)[1]}.json").read_text())
            assert view["accepted"][txid] != earlier["plan"][name]["accepting_block"], \
                f"{name} must be accepted again by another chain block"
        tx = cp["oracle"].txs[txid]
        outs = [(o["verboseData"]["scriptPublicKeyAddress"], int(o["amount"])) for o in tx["outputs"]]
        assert outs[0] == (p["to"], int(p["amount"])), (name, outs)
        if int(p.get("change") or 0):
            assert outs[1][1] == int(p["change"]), (name, outs)
        else:
            assert len(outs) == 1, (name, outs)
        inputs = [(i["previousOutpoint"]["transactionId"], int(i["previousOutpoint"].get("index", 0)))
                  for i in tx["inputs"]]
        if p.get("inputs"):
            assert sorted(f"{t}:{i}" for t, i in inputs) == sorted(p["inputs"]), (name, inputs)
        paid_in = sum(created[op][1] for op in inputs)
        assert paid_in - sum(v for _, v in outs) == int(p["fee"]), (name, paid_in, outs)
    record(cp, "plan", {n: EXPECT[n] for n in EXPECT})


def test_other_nodes_agree_with_node_a(cp):
    view = cp["oracle"].view()
    for n in COMPARE:
        other = cp["others"][n].view()
        assert other["accepted"] == view["accepted"], f"node {n} accepts other transactions"
        assert other["unspent"] == view["unspent"], f"node {n} has another selected-chain UTXO view"
        assert other["cursor"] == view["cursor"], f"node {n} has another sink"
    for n, name in LAGGING:
        other = cp["others"][n].view()
        assert PLAN[name]["txid"] not in other["accepted"], f"partitioned node {n} must not have {name}"
        assert other["cursor"] != view["cursor"]
    record(cp, "nodes", {"compared": COMPARE, "lagging": LAGGING})


def test_node_utxos_by_address_equal_the_selected_chain_view(cp):
    """getUtxosByAddresses is the virtual view: it equals the oracle's selected-chain view plus the virtual tail
    (transactions only the virtual accepts, whose entries carry the virtual DAA score) minus what that tail spends."""
    oracle, virtual_daa = cp["oracle"], cp["dag"][1]
    view = oracle.view()
    candidates = [t for t in view["raw"] if t not in view["accepted"]]
    touched = set(addresses())
    for t in candidates:
        touched |= {o.get("verboseData", {}).get("scriptPublicKeyAddress") for o in oracle.txs[t].get("outputs", [])}
    node = {a: utxos_at(NODES[A], a) for a in sorted(x for x in touched if x)}
    tail = {op[0] for entries in node.values() for op, (_, daa, _) in entries.items() if daa == virtual_daa}
    assert tail <= set(candidates), ("virtual-tail entries for selected-chain accepted transactions", tail)
    spent_by_tail = {(i["previousOutpoint"]["transactionId"], int(i["previousOutpoint"].get("index", 0)))
                     for t in tail for i in oracle.txs[t].get("inputs", [])}
    for a in addresses():
        expected = {op: v for op, (addr, v) in view["unspent"].items() if addr == a and op not in spent_by_tail}
        expected |= {op: amount for op, (amount, daa, _) in node[a].items() if daa == virtual_daa}
        assert {op: amount for op, (amount, _, _) in node[a].items()} == expected, a
    record(cp, "node_utxos", {"addresses": len(addresses()), "virtual_tail": sorted(tail)})


def test_postgresql_equals_the_oracle(cp):
    view, sql = cp["oracle"].view(), cp["sql"]
    for key in ("blocks", "raw", "appearances", "accepted", "unspent", "spent", "history", "cursor"):
        if sql[key] != view[key]:
            if isinstance(view[key], (set, dict)):
                missing = {k for k in view[key] if k not in sql[key]}
                extra = {k for k in sql[key] if k not in view[key]}
                differ = {k for k in view[key] if k in sql[key] and isinstance(view[key], dict)
                          and view[key][k] != sql[key][k]}
                raise AssertionError(f"SQL {key}: missing {sorted(missing)[:5]} extra {sorted(extra)[:5]} "
                                     f"differ {sorted(differ)[:5]} ({len(missing)}/{len(extra)}/{len(differ)})")
            raise AssertionError(f"SQL {key}: {sql[key]} != {view[key]}")
    assert sql["chain_blocks"] - {GENESIS} == view["chain_blocks"]
    assert sql["history_rows"] == len(sql["history"]), "duplicate address-history rows"
    assert all(type(v) is int for _, v in sql["unspent"].values())
    for name in EXPECT:
        if EXPECT[name] == "removed":
            assert PLAN[name]["txid"] in sql["raw"], "the raw observation of a removed transaction must be kept"
    identity = dict(sql["identity"])
    assert not identity.pop(KeyValueStore.INCOMPLETE_KEY), sql["identity"]  # unset or empty: complete coverage
    assert identity == {"network_name": cp["network"], "history_start_hash": GENESIS, "history_from_genesis": "true"}
    record(cp, "sql", {k: len(sql[k]) for k in ("blocks", "raw", "accepted", "unspent", "spent", "history")})
    check_payload_bytes_at_checkpoint(cp)


def check_rest(oracle, rest):
    view = oracle.view()
    status, ready = rest["ready"]
    assert (status, ready["status"]) == (200, "ready"), ready
    assert ready["coverage"]["history_from_genesis"] is True
    for a in addresses():
        want = {op: v for op, (addr, v) in view["unspent"].items() if addr == a}
        assert rest["balances"][a] == (200, str(sum(want.values()))), (a, rest["balances"][a], sum(want.values()))
        assert rest["utxos"][a] == {op: str(v) for op, v in want.items()}, a
        history = {t for (addr, t, _) in view["history"] if addr == a}
        assert sorted(rest["history"][a]) == sorted(history), (a, "history differs or counts a transaction twice")
    for name, p in PLAN.items():
        status, tx = rest["transactions"][name]
        txid = p["txid"]
        if txid not in view["raw"]:
            assert status == 404, (name, status)
            continue
        assert status == 200, (name, status, tx)
        assert tx["is_accepted"] is (txid in view["accepted"]), name
        assert tx.get("accepting_block_hash") == view["accepted"].get(txid), name
        assert [o["amount"] for o in tx["outputs"]] == [o["amount"] for o in oracle.txs[txid]["outputs"]], name


def test_rest_equals_the_oracle(cp):
    check_rest(cp["oracle"], cp["rest"])
    record(cp, "rest", {"addresses": len(addresses()), "transactions": len(PLAN)})


def test_socket_hints_name_real_blocks_and_gaps_refetch(cp):
    state_path = EVIDENCE / "socket-state.json"
    state = json.loads(state_path.read_text()) if state_path.exists() else {"offset": 0, "seen": [], "blocks": []}
    events, end = read_socket(state["offset"])
    view = cp["oracle"].view()
    hints = [e["block_hash"] for e in events if e.get("type") == "new-block"]
    connects = sum(e.get("type") == "connect" for e in events)
    unknown = [b for b in hints if b not in view["blocks"]]
    assert not unknown, f"socket hints name blocks node A does not have: {unknown[:3]}"
    seen = set(state["seen"])
    duplicates = len(hints) - len(set(hints)) + len(set(hints) & seen)
    new_blocks = view["blocks"] - set(state["blocks"])
    missed = len(new_blocks - set(hints)) if state["blocks"] else 0
    if new_blocks and state["blocks"] and not connects:
        assert hints, "blocks were added but the socket delivered no hint"
    refetched = False
    if duplicates or missed or connects:
        # hints are not a ledger: any gap, repeat or reconnect is resolved by the authoritative API
        check_rest(cp["oracle"], rest_view(addresses()))
        refetched = True
    state = {"offset": end, "seen": sorted(seen | set(hints)), "blocks": sorted(view["blocks"])}
    state_path.write_text(json.dumps(state))
    record(cp, "socket", {"hints": len(hints), "duplicates": duplicates, "missed": missed, "connects": connects,
                          "refetched": refetched, "new_blocks": len(new_blocks)})
    print(f"socket {STAGE}: hints={len(hints)} duplicates={duplicates} missed={missed} connects={connects} "
          f"refetched={refetched}")

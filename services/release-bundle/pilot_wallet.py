#!/usr/bin/env python3
"""Pilot rehearsal wallets (pilot_rehearse.sh): the wallet_demo.py steps with the bundled `kaspa-cli pq`, but each
participant's wallet talks to its own pilot node over wRPC Borsh: the owner ("alice", also her restored profile
"alice2") to node 1, Artem ("bob") to node 2.

  pilot_wallet.py STATE keys | refuse-and-pay | pay-back | restore-and-pay | confirm NAME   (as wallet_demo.py)
  pilot_wallet.py STATE snapshot FILE    each wallet's total (asserted equal to the node) and the REST balance of
                                         every address it lists, as JSON, for before/after comparisons

Env: as wallet_demo.py (NODE_RPC is node 1 gRPC, the oracle), plus OWNER_BORSH and ARTEM_BORSH.
"""
import json
import os
from pathlib import Path
import re
import sys
import urllib.request

from sqlalchemy import create_engine, text

import wallet_demo as w

BORSH = {"alice": os.environ["OWNER_BORSH"], "bob": os.environ["ARTEM_BORSH"]}
_session = w.session


def session(home, *steps):
    os.environ["NODE_BORSH"] = BORSH[home.rstrip("0123456789")]
    return _session(home, *steps)


w.session = session  # wallet_demo's steps look the name up at call time


def snapshot(state, path):
    result = {}
    for home, wallet in (("alice2" if "recovered" in state else "alice", "alice"), ("bob", "bob")):
        out = session(home, (f"pq open {wallet}", f"opened {wallet}"), ("pq keys list", "batch 0"),
                      ("pq balance", "^balance total="))
        total = w.wallet_equals_node(out)
        addresses = sorted(set(re.findall(w.ADDRESS + r" (?:fresh|retired|allocated to \S+)$", out, re.M)))
        rest = {}
        for a in addresses:
            with urllib.request.urlopen(f"{os.environ['API_URL']}/addresses/{a}/balance") as r:
                rest[a] = json.load(r)["balance"]
        result[wallet] = {"wallet_total": total, "rest_balances": rest}
        print(f"SNAPSHOT {wallet}: wallet = node = {total} sompi; REST {sum(int(v) for v in rest.values())} over "
              f"{len(rest)} addresses")
    with open(path, "w") as f:
        json.dump(result, f, indent=1, sort_keys=True)


def keys(state):
    # Both miners pay the same owner's two independently covered batch-0 keys. Bob receives no mining funds,
    # preserving the ordinary receive-then-spend demonstration. Wallet creation/backup mechanics remain shared.
    w.keys(state, payout_count=2)
    payout_line = r"batch 0 Payout " + w.ADDRESS + r" (?:fresh|allocated to payout)$"
    # The batch header can arrive before its keys; wait for both complete payout lines.
    out = session("alice", ("pq open alice", "opened alice"),
                  ("pq keys list", payout_line + r"\n[\s\S]*" + payout_line))
    payouts = re.findall(payout_line, out, re.M)
    assert len(payouts) == 2 and len(set(payouts)) == 2 and state["payout"] in payouts, payouts
    state["payouts"] = payouts
    print(f"PAYOUT_SECOND={next(p for p in payouts if p != state['payout'])}")


def post_update_pay(state):
    # A fresh recipient makes the exact received amount observable in the Explorer. The current installed CLI
    # opens the older wallet and retained operation records; the last available covered change key is used.
    out = session("bob", ("pq open bob", "opened bob"), ("pq keys generate 1 0 0", "batch 1 generated"),
                  (f"pq backup export {w.STATE}/bob-b1.wallet", r"sha256 [0-9a-f]{64}"))
    sha = w.grab(out, r"sha256 ([0-9a-f]{64})")
    out = session("bob", ("pq open bob", "opened bob"),
                  (f"pq backup verify 1 {w.STATE}/bob-b1.wallet", "restores exactly"),
                  (f"pq backup custody 1 {sha} test: disposable", "batch 1 covered"),
                  ("pq receive after-update", "^" + w.ADDRESS))
    w.pay(state, "p4", "alice2", "alice", w.grab(out, "^" + w.ADDRESS), 200000003)


def checkpoint(path):
    # Read only: retained physical tables and raw monetary rows provide evidence that update did not reset the DB.
    with create_engine(os.environ["SQL_URI"]).connect() as db:
        rows = dict(db.execute(text("SELECT key, value FROM vars")).all())
        tables = [list(row) for row in db.execute(text("SELECT relname, oid::text, relfilenode::text "
                  "FROM pg_class WHERE oid IN ('blocks'::regclass, 'transactions'::regclass, 'vars'::regclass) "
                  "ORDER BY relname")).all()]
        blocks = list(db.execute(text("SELECT hash FROM blocks ORDER BY hash")).scalars())
        txs = list(db.execute(text("SELECT transaction_id FROM transactions ORDER BY transaction_id")).scalars())
    cursor = rows["vspc_last_start_hash"]
    assert cursor != os.environ["EXPECTED_GENESIS_HASH"] and len(blocks) > 10 and txs
    result = dict(cursor=cursor, tables=tables, blocks=blocks, transactions=txs,
                  identity={k: rows[k] for k in ("network_name", "history_start_hash", "history_from_genesis")})
    Path(path).write_text(json.dumps(result, indent=2, sort_keys=True))
    return result


def verify_update(before_path, log_path, receipt_path):
    before = json.loads(Path(before_path).read_text())
    after = checkpoint(receipt_path)
    assert after["tables"] == before["tables"], "update replaced/truncated persisted tables"
    assert after["identity"] == before["identity"]
    assert set(before["blocks"]) <= set(after["blocks"]), "pre-update raw block rows were lost"
    assert set(before["transactions"]) <= set(after["transactions"]), "pre-update transaction rows were lost"
    # Both recovery-resume (A) and ordinary update (B) run the Rust writer. Match its complete startup message.
    starts = re.findall(r"Start hash: ([0-9a-f]{64}); verified kaspad for the bound index$",
                        Path(log_path).read_text(), re.M)
    assert len(starts) == 1 and starts[0] != os.environ["EXPECTED_GENESIS_HASH"], starts
    descendants = {h for h, _ in w.selected_chain(w.NODE, before["cursor"])} | {before["cursor"]}
    assert starts[0] in descendants, "indexer did not resume from the preserved prefix"
    after.update(resume_start=starts[0], previous_cursor=before["cursor"],
                 note="mining continued; cursor and newly accepted rewards may advance")
    Path(receipt_path).write_text(json.dumps(after, indent=2, sort_keys=True))
    print(f"UPDATE_CURSOR_PRESERVED {before['cursor']} -> {starts[0]} -> {after['cursor']}")


def main():
    state = w.load()
    command = sys.argv[2]
    if command == "snapshot":
        snapshot(state, sys.argv[3])
        return
    if command == "checkpoint":
        checkpoint(sys.argv[3])
        return
    if command == "verify-update":
        verify_update(*sys.argv[3:])
        return
    if command == "plan":
        rows = [dict(name=name, **state[name]) for name in ("p1", "p2", "p3", "p4") if name in state]
        Path(sys.argv[3]).write_text("".join(json.dumps(row) + "\n" for row in rows))
        return
    if command == "confirm":
        w.confirm(state, sys.argv[3])
    else:
        {"keys": keys, "refuse-and-pay": w.refuse_and_pay, "pay-back": w.pay_back,
         "restore-and-pay": w.restore_and_pay, "post-update-pay": post_update_pay}[command](state)
    w.save(state)


if __name__ == "__main__":
    main()

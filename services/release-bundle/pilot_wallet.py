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
import re
import sys
import urllib.request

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


def main():
    state = w.load()
    command = sys.argv[2]
    if command == "snapshot":
        snapshot(state, sys.argv[3])
        return
    if command == "confirm":
        w.confirm(state, sys.argv[3])
    else:
        {"keys": w.keys, "refuse-and-pay": w.refuse_and_pay, "pay-back": w.pay_back,
         "restore-and-pay": w.restore_and_pay}[command](state)
    w.save(state)


if __name__ == "__main__":
    main()

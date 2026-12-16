#!/usr/bin/env python3
"""G9.6 demo on the installed bundle: the bundled `kaspa-cli pq` wallet, connected directly to the node, against the
running indexer/API. Each wallet action is a fresh kaspa-cli process in a pseudo-terminal (the CLI needs a TTY).

  wallet_demo.py STATE keys                # alice (covered payout) and bob; verified, custody-recorded backups
  wallet_demo.py STATE refuse-and-pay      # premature spend refused, then p1 alice -> bob with change
  wallet_demo.py STATE pay-back            # p2: bob spends the received output to alice, with change
  wallet_demo.py STATE restore-and-pay     # alice restored from her backup into a clean profile, p3 -> bob
  wallet_demo.py STATE confirm NAME        # wallet says accepted = node selected chain = SQL = REST (exact amounts)

Mining between phases is the runbook `mine` step (rehearse.sh). Run with the indexer venv from
$B/services/indexer (node RPC through tests.live_check). Env: KASPA_CLI, NODE_RPC, NODE_BORSH, API_URL, SQL_URI,
EXPECTED_GENESIS_HASH, ADDRESS_PROFILE. The wallet password is a disposable test value; never use a real wallet here.
"""
import json
import os
from pathlib import Path
import pty
import re
import select
import sys
import time
import urllib.request

from sqlalchemy import create_engine, text

from tests.live_check import dag_state, rpc_at, selected_chain, utxos_at

import release  # this script's directory: the chain profiles

ANSI = re.compile(r"\x1b\[[0-9;?]*[ -/]*[@-~]|\x1b[()][0-9A-Za-z]|\r")
PASSWORD = re.compile(r"(?:Enter|Re-enter) wallet password:")
ID = r"[0-9a-f]{16}-[0-9]+"
# The installed bundle's chain profile (ADDRESS_PROFILE from services.env): its kaspa-cli network, address HRP and
# coinbase maturity (release.py PROFILES).
PROFILE = release.PROFILES[os.environ["ADDRESS_PROFILE"]]
ADDRESS = rf"({re.escape(PROFILE['hrp'])}[0-9a-z]+)"
PW = "disposable-rehearsal-password"
FEE_LIMIT = 1000000  # third `pq send` argument, as integrated.sh passes it; the wallet reports the actual fee
COINBASE_MATURITY = PROFILE["coinbase_maturity"]  # in DAA score
STATE = Path(sys.argv[1])
NODE = os.environ["NODE_RPC"]


def session(home, *steps):
    """One kaspa-cli process: network/connect, then (command, expect) pairs; returns the whole transcript."""
    steps = [(f"network {PROFILE['network']}", "Setting network id"), (f"connect ws://{os.environ['NODE_BORSH']}", "Connected to"),
             *steps]
    (STATE / home).mkdir(parents=True, exist_ok=True)
    pid, fd = pty.fork()
    if pid == 0:
        os.environ.update(HOME=str(STATE / home), TERM="dumb")
        os.execv(os.environ["KASPA_CLI"], [os.environ["KASPA_CLI"]])
    out = ""

    def wait(mark, pattern, timeout=120):
        nonlocal out
        answered, deadline = 0, time.monotonic() + timeout
        while time.monotonic() < deadline:
            tail = out[mark:]
            if len(PASSWORD.findall(tail)) > answered:
                answered += 1
                os.write(fd, PW.encode() + b"\r")
                continue
            body = tail.split("\n", 1)[1] if "\n" in tail else ""
            if re.search(pattern, body, re.M):
                return
            if re.search(r"^(ERROR|Error)", body, re.M):
                break
            if select.select([fd], [], [], 0.2)[0]:
                try:
                    out += ANSI.sub("", os.read(fd, 65536).decode(errors="replace"))
                except OSError:
                    break
        print(out[-4000:])
        raise SystemExit(f"{home}: no {pattern!r} after {out[mark:mark + 120]!r}")

    try:
        deadline = time.monotonic() + 60
        while "$ " not in out and time.monotonic() < deadline:  # the prompt
            if select.select([fd], [], [], 0.2)[0]:
                out += ANSI.sub("", os.read(fd, 65536).decode(errors="replace"))
        for command, expect in steps:
            out += f"\n>>> {command}\n"
            mark = len(out)
            os.write(fd, command.encode())
            time.sleep(0.1)
            os.write(fd, b"\r")
            wait(mark, expect)
        os.write(fd, b"exit\r")
        time.sleep(0.5)
    finally:
        try:
            os.kill(pid, 9)
        except ProcessLookupError:
            pass
        os.waitpid(pid, 0)
    with (STATE / "transcripts.log").open("a") as log:
        log.write(out.replace(PW, "<redacted>") + "\n")
    return out


def grab(out, pattern):
    m = re.search(pattern, out, re.M)
    assert m, pattern
    return m.group(1)


def load():
    return json.loads((STATE / "demo.json").read_text()) if (STATE / "demo.json").exists() else {}


def save(state):
    (STATE / "demo.json").write_text(json.dumps(state, indent=2))


def wallet_utxos(out):
    return {f"{t}:{i}": int(a) for t, i, a in re.findall(r"^utxo (\w+):(\d+) (\d+) ", out, re.M)}


def wallet_equals_node(out):
    """`pq keys list` + `pq balance` output: the wallet's outputs are exactly the node's for every listed key."""
    addresses = sorted(set(re.findall(ADDRESS + r" (?:fresh|retired|allocated to \S+)$", out, re.M)))
    node = {f"{t}:{i}": v[0] for a in addresses for (t, i), v in utxos_at(NODE, a).items()}
    wallet = wallet_utxos(out)
    assert addresses and wallet == node, ("wallet != node", wallet, node)
    return sum(wallet.values())


def keys(state):
    off = STATE / "offline"
    off.mkdir(exist_ok=True)
    out = session("alice", ("pq create alice", "created wallet"), ("pq keys generate 2 2 1", "batch 0 generated"),
                  (f"pq backup export {STATE}/alice-b0.wallet", r"sha256 [0-9a-f]{64}"))
    sha = grab(out, r"sha256 ([0-9a-f]{64})")
    (off / "alice-b0.wallet").write_bytes((STATE / "alice-b0.wallet").read_bytes())
    out = session("alice", ("pq open alice", "opened alice"),
                  (f"pq backup verify 0 {off}/alice-b0.wallet", "restores exactly"),
                  (f"pq backup custody 0 {sha} test: disposable copy in a separate offline directory", "batch 0 covered"),
                  ("pq payout", "^" + ADDRESS))
    state["payout"] = grab(out, "^" + ADDRESS)
    out = session("bob", ("pq create bob", "created wallet"), ("pq keys generate 2 1 0", "batch 0 generated"),
                  (f"pq backup export {STATE}/bob-b0.wallet", r"sha256 [0-9a-f]{64}"))
    sha = grab(out, r"sha256 ([0-9a-f]{64})")
    out = session("bob", ("pq open bob", "opened bob"), (f"pq backup verify 0 {STATE}/bob-b0.wallet", "restores exactly"),
                  (f"pq backup custody 0 {sha} test: disposable", "batch 0 covered"), ("pq receive r1", "^" + ADDRESS))
    state["bob"] = grab(out, "^" + ADDRESS)
    print(f"DEMO keys: alice payout {state['payout']}, bob {state['bob']}")
    print(f"PAYOUT={state['payout']}")


def pay(state, name, home, wallet, to, amount):
    out = session(home, (f"pq open {wallet}", f"opened {wallet}"), (f"pq send {to} {amount} {FEE_LIMIT}", f"^operation {ID} [a-z]"))
    state[name] = {"home": home, "wallet": wallet, "op": grab(out, f"^operation ({ID}) submitted"), "to": to,
                   "amount": amount}
    print(f"DEMO {name}: submitted {state[name]['op']} {wallet} -> {to} {amount}")


def refuse_and_pay(state):
    out = session("alice", ("pq open alice", "opened alice"), ("pq keys list", "batch 0"), ("pq balance", "^balance total="))
    total_node = wallet_equals_node(out)
    virtual = dag_state(NODE)[1]
    utxos = re.findall(r"^utxo \w+:\d+ (\d+) \S+ daa=(\d+) ?(\S*)", out, re.M)
    assert any("immature" in f for _, _, f in utxos), "expected rewards still inside the maturity window"
    for amount, daa, flags in utxos:
        assert ("immature" in flags) == (int(daa) + COINBASE_MATURITY > virtual), (amount, daa, flags, virtual)
    total, spendable = map(int, re.search(r"^balance total=(\d+) spendable=(\d+)", out, re.M).groups())
    assert total == total_node and 0 < spendable < total, (total, spendable)
    session("alice", ("pq open alice", "opened alice"), (f"pq send {state['bob']} {spendable + 1} {FEE_LIMIT}", "Insufficient funds"))
    out = session("alice", ("pq open alice", "opened alice"), ("pq status", r"opened|operation|\$"))
    assert not re.search(f"^operation {ID}", out, re.M), "a refused send left an operation behind"
    print(f"DEMO maturity: wallet = node ({total} sompi), spendable {spendable}; a send of spendable+1 was refused")
    pay(state, "p1", "alice", "alice", state["bob"], 1234567891)


def pay_back(state):
    out = session("alice", ("pq open alice", "opened alice"), ("pq receive from-bob", "^" + ADDRESS))
    alice_r = grab(out, "^" + ADDRESS)
    out = session("bob", ("pq open bob", "opened bob"), ("pq keys list", "batch 0"), ("pq balance", "^balance total="))
    print(f"DEMO bob before p2: wallet = node, {wallet_equals_node(out)} sompi")
    pay(state, "p2", "bob", "bob", alice_r, 1000000000)


def restore_and_pay(state):
    out = session("alice2", (f"pq restore {STATE}/offline/alice-b0.wallet", "restored alice"), ("pq keys list", "batch 0"),
                  ("pq balance", "^balance total="), (f"pq send {state['bob']} 300000000 {FEE_LIMIT}", "No covered Change payment key"))
    recovered = wallet_utxos(out)
    print(f"DEMO restore: clean profile recovered {len(recovered)} outputs, {wallet_equals_node(out)} sompi = node")
    out = session("alice2", ("pq open alice", "opened alice"), ("pq keys generate 1 2 0", "batch 1 generated"),
                  (f"pq backup export {STATE}/alice-b1.wallet", r"sha256 [0-9a-f]{64}"))
    sha = grab(out, r"sha256 ([0-9a-f]{64})")
    session("alice2", ("pq open alice", "opened alice"), (f"pq backup verify 1 {STATE}/alice-b1.wallet", "restores exactly"),
            (f"pq backup custody 1 {sha} test: disposable", "batch 1 covered"))
    out = session("bob", ("pq open bob", "opened bob"), ("pq receive final", "^" + ADDRESS))
    state["recovered"] = sorted(recovered)
    pay(state, "p3", "alice2", "alice", grab(out, "^" + ADDRESS), 300000000)


def confirm(state, name):
    p = state[name]
    out = session(p["home"], (f"pq open {p['wallet']}", f"opened {p['wallet']}"), (f"pq status {p['op']}", f"^operation {ID} [a-z]"))
    m = re.search(rf"^operation {re.escape(p['op'])} ([a-z]+)[^:]*: txid=(\w+) to=(\S+) amount=(\d+) fee=(\d+) "
                  r"change=(\d+) inputs=([0-9a-f:,]+)", out, re.M)
    assert m, out[-2000:]
    st, txid, to, amount, fee, change, inputs = m.groups()
    inputs = inputs.split(",")
    assert (st, to, int(amount)) == ("accepted", p["to"], p["amount"]) and 0 < int(fee) <= FEE_LIMIT, m.group(0)
    genesis = os.environ["EXPECTED_GENESIS_HASH"]
    accepted = [t for _, ts in selected_chain(NODE, genesis) for t in ts]
    assert accepted.count(txid) == 1, f"{txid} accepted {accepted.count(txid)} times on the node's selected chain"
    with create_engine(os.environ["SQL_URI"]).connect() as c:
        rows = c.execute(text("SELECT is_accepted FROM transactions WHERE transaction_id = :t"), {"t": txid}).all()
        outs = c.execute(text("SELECT amount, script_public_key_address FROM tx_outputs WHERE transaction_id = :t "
                              "ORDER BY output_index"), {"t": txid}).all()
    assert rows == [(True,)], rows
    with urllib.request.urlopen(f"{os.environ['API_URL']}/transactions/{txid}?resolve_previous_outpoints=light") as r:
        tx = json.load(r)
    rest_outs = [(int(o["amount"]), o["script_public_key_address"]) for o in tx["outputs"]]
    assert tx["is_accepted"] is True and rest_outs == [(int(a), s) for a, s in outs], (tx, outs)
    assert rest_outs[0] == (p["amount"], p["to"]) and sum(a for a, _ in rest_outs) == p["amount"] + int(change)
    assert {f"{i['previous_outpoint_hash']}:{int(i['previous_outpoint_index'])}" for i in tx["inputs"]} == set(inputs)
    spent = sum(int(i["previous_outpoint_amount"]) for i in tx["inputs"])
    assert spent - sum(a for a, _ in rest_outs) == int(fee), (spent, rest_outs, fee)
    if name == "p3":
        assert set(inputs) <= set(state["recovered"]), ("p3 must spend recovered outputs", inputs)
    p.update(txid=txid, change=int(change), inputs=inputs)
    print(f"DEMO {name} {txid}: wallet accepted = node selected chain (once) = SQL = REST; amount {amount} fee {fee} "
          f"change {change} inputs {len(inputs)}" + (" (all recovered from the backup)" if name == "p3" else ""))


def main():
    state = load()
    command = sys.argv[2]
    if command == "confirm":
        confirm(state, sys.argv[3])
    else:
        {"keys": keys, "refuse-and-pay": refuse_and_pay, "pay-back": pay_back, "restore-and-pay": restore_and_pay}[command](state)
    save(state)


if __name__ == "__main__":
    main()

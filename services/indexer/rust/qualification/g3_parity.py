"""
G3 parity check (Rust indexer plan, gate G3 / I6.1): two index databases written by different writers over the same
controlled chain, compared with each other and with the node as the independent authority, at one paused checkpoint.

Run from `services/indexer` of the tree whose Python oracle is meant (it imports `tests.oracle` and
`tests.live_check`, which read the node only), with a Python that has `services/indexer/requirements.txt`:

    cd services/indexer && python ../indexer/rust/qualification/g3_parity.py \
        --node 127.0.0.1:16610 --db python=postgresql://.../py --db rust=postgresql://.../rs --out <dir>

What is compared:
1. Database against database, every table of the public schema except `goose_db_version`: every column except the
   surrogate `id` and wall-clock `timestamp`/`timestamptz` columns (`created_at`, `network_info.updated_at`; block
   and transaction times are BIGINT chain data and are compared), as a multiset of rows. `vars` is compared key by key.
2. Each database against the node: the #55 G7.0 `Oracle`, fed with the node's own getBlocks walk from the stored
   history start and its V1 selected chain (`getVirtualSelectedParentChainFromBlock`; the Rust writer uses V2), gives
   the observed blocks, raw transactions, appearances, selected-chain blocks, accepted transactions with their
   accepting block, unspent outputs, accepted spends, address history and the address mapping; the cursor must be
   the node's checkpoint. The oracle's selected-chain blocks are those after the history start (the start block is
   stored but not flagged `is_chain_block`, as the #55 oracle defines it).
3. The node's block count, virtual DAA score and tips before and after: if they moved, the run is INCOMPARABLE.

Surrogate ids, timestamps and physical row order are never compared (plan G3). A difference is printed with up to
`--show` rows on each side and written in full to `<out>/<label>-only/<table>.txt`. Exit: 0 every comparison equal,
1 a difference, 3 INCOMPARABLE (the node moved). Equal databases that both disagree with the node are a failure.
"""
import argparse
import json
import os
import sys
from collections import Counter

import psycopg2

sys.path.insert(0, os.getcwd())  # the oracle modules come from the services/indexer tree the script is run in
from tests.live_check import all_blocks, dag_state, selected_chain
from tests.oracle import Oracle

SURROGATE = {"id", "created_at"}


def connect(url):
    c = psycopg2.connect(url)
    c.set_session(readonly=True, autocommit=False)
    return c


def tables(conn):
    with conn.cursor() as cur:
        cur.execute("SELECT table_name FROM information_schema.tables WHERE table_schema='public' "
                    "AND table_type='BASE TABLE' AND table_name <> 'goose_db_version' ORDER BY 1")
        return [r[0] for r in cur.fetchall()]


def columns(conn, table):
    with conn.cursor() as cur:
        cur.execute("SELECT column_name, data_type FROM information_schema.columns WHERE table_schema='public' "
                    "AND table_name=%s ORDER BY ordinal_position", (table,))
        return [n for n, t in cur.fetchall() if n not in SURROGATE and not t.startswith("timestamp")]


def rows(conn, table, cols):
    """Rows rendered by PostgreSQL itself (exact text of every value, bytea as hex), as a multiset."""
    with conn.cursor() as cur:
        cur.execute(f"SELECT ROW({', '.join(cols)})::text FROM {table}")
        return Counter(r[0] for r in cur.fetchall())


def query(conn, sql):
    with conn.cursor() as cur:
        cur.execute(sql)
        return cur.fetchall()


def report(name, a_label, a, b_label, b, out, show):
    """a, b: Counter or set. Prints one line, writes the differing rows; returns True if equal."""
    a, b = Counter(a), Counter(b)
    only_a, only_b = a - b, b - a
    if not only_a and not only_b:
        print(f"EQUAL {name}: {sum(a.values())} rows")
        return True
    print(f"DIFF  {name}: {a_label} {sum(a.values())} rows ({sum(only_a.values())} only there), "
          f"{b_label} {sum(b.values())} rows ({sum(only_b.values())} only there)")
    for label, only in ((a_label, only_a), (b_label, only_b)):
        lines = sorted(str(r) for r in only.elements())
        if out:
            d = os.path.join(out, f"{label}-only")
            os.makedirs(d, exist_ok=True)
            with open(os.path.join(d, name.replace("/", "_") + ".txt"), "w") as f:
                f.write("\n".join(lines) + "\n")
        for line in lines[:show]:
            print(f"      only {label}: {line}")
    return False


def db_view(conn):
    """The DB's sets in the oracle's shape (same keys as Oracle.view(), plus the mapping)."""
    v = {}
    v["blocks"] = {r[0] for r in query(conn, "SELECT hash FROM blocks")}
    v["raw"] = {r[0] for r in query(conn, "SELECT transaction_id FROM transactions")}
    v["appearances"] = set(query(conn, "SELECT transaction_id, block_hash FROM transaction_blocks"))
    v["accepted"] = set(query(conn, "SELECT transaction_id, accepting_block_hash FROM transactions WHERE is_accepted"))
    v["chain_blocks"] = {r[0] for r in query(conn, "SELECT hash FROM blocks WHERE is_chain_block")}
    v["unspent"] = {((t, i), (a, int(m))) for t, i, a, m in
                    query(conn, "SELECT transaction_id, output_index, address, amount FROM utxos")}
    v["spent"] = {((t, i), s) for t, i, s in query(
        conn, "SELECT transaction_id, output_index, spending_tx_id FROM tx_outputs WHERE is_spent")}
    v["history"] = {((a, t, bool(i)), int(m)) for a, t, i, m in
                    query(conn, "SELECT address, transaction_id, is_input, amount FROM address_tx")}
    v["mapping"] = set(query(conn, "SELECT transaction_id, address FROM tx_id_address_mapping"))
    return v


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--node", required=True, help="host:port of the node's gRPC listener")
    p.add_argument("--db", action="append", required=True, help="label=postgresql://... (two of them)")
    p.add_argument("--out", default="")
    p.add_argument("--show", type=int, default=5)
    p.add_argument("--vars-ignore", default="", help="comma-separated vars keys reported but not counted as a failure")
    args = p.parse_args()
    if len(args.db) != 2:
        p.error("exactly two --db label=url")
    (la, ua), (lb, ub) = (d.split("=", 1) for d in args.db)
    ca, cb = connect(ua), connect(ub)
    ignored = {k for k in args.vars_ignore.split(",") if k}
    ok = True

    before = dag_state(args.node)
    print(f"node {args.node}: blocks={before[0]} virtual_daa={before[1]} tips={len(before[2])}")

    print(f"== 1. {la} vs {lb}: every table, surrogate id/created_at excluded")
    ta, tb = tables(ca), tables(cb)
    if ta != tb:
        print(f"DIFF  table list: {la} {ta} / {lb} {tb}")
        ok = False
    for t in ta:
        if t == "vars":
            continue
        cols = columns(ca, t)
        if cols != columns(cb, t):
            print(f"DIFF  {t}: column lists differ")
            ok = False
            continue
        ok &= report(t, la, rows(ca, t, cols), lb, rows(cb, t, cols), args.out, args.show)
    va, vb = dict(query(ca, "SELECT key, value FROM vars")), dict(query(cb, "SELECT key, value FROM vars"))
    for k in sorted(set(va) | set(vb)):
        same = va.get(k) == vb.get(k)
        tag = "EQUAL" if same else ("NOTE " if k in ignored else "DIFF ")
        print(f"{tag} vars.{k}: {la}={va.get(k)!r} {lb}={vb.get(k)!r}"[:400])
        ok &= same or k in ignored

    print("== 2. each database vs the node (independent oracle, V1 selected chain + getBlocks walk)")
    starts = {query(c, "SELECT value FROM vars WHERE key='history_start_hash'")[0][0] for c in (ca, cb)}
    if len(starts) != 1:
        print(f"DIFF  history_start_hash differs: {starts}")
        sys.exit(1)
    start = starts.pop()
    oracle = Oracle(start)
    oracle.observe_blocks(all_blocks(args.node, start))
    oracle.observe_chain([(h, ids) for h, ids in selected_chain(args.node, start)])
    o = oracle.view()
    expected = {
        "blocks": o["blocks"], "raw": o["raw"], "appearances": o["appearances"],
        "accepted": set(o["accepted"].items()), "chain_blocks": o["chain_blocks"],
        "unspent": set(o["unspent"].items()), "spent": set(o["spent"].items()),
        "history": set(o["history"].items()), "mapping": oracle.address_mapping(),
    }
    print(f"node oracle: checkpoint={o['cursor']} blocks={len(o['blocks'])} raw={len(o['raw'])} "
          f"accepted={len(o['accepted'])} unspent={len(o['unspent'])} history={len(o['history'])}")
    for label, conn in ((la, ca), (lb, cb)):
        v = db_view(conn)
        for name, want in expected.items():
            ok &= report(f"{label}/{name}", "node", want, label, v[name], args.out, args.show)
        cur = query(conn, "SELECT value FROM vars WHERE key='vspc_last_start_hash'")[0][0]
        same = cur == o["cursor"]
        print(f"{'EQUAL' if same else 'DIFF '} {label}/cursor: node checkpoint {o['cursor']} stored {cur}")
        ok &= same

    after = dag_state(args.node)
    if after != before:
        print(f"INCOMPARABLE: the node moved during the comparison ({before[:2]} -> {after[:2]})")
        sys.exit(3)
    print("RESULT " + ("EQUAL" if ok else "DIFF"))
    if args.out:
        with open(os.path.join(args.out, "summary.json"), "w") as f:
            json.dump({"node": args.node, "blocks": before[0], "virtual_daa": before[1], "checkpoint": o["cursor"],
                       "equal": bool(ok)}, f)
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()

"""
G3 REST parity (Rust indexer plan, gate G3 / I6.1): the same Go API build served from two index databases written by
different writers over the same paused chain must return byte-for-byte the same HTTP status and JSON body.

    python g3_rest.py --api python=http://127.0.0.1:18080 --api rust=http://127.0.0.1:18081 \
        --db postgresql://.../py [--address <addr>]... [--out <dir>]

The request list is derived from the first database (every block, every transaction in the three previous-outpoint
resolve modes, every address with history plus the given ones) and fixed lists and aggregates. Both APIs must point
at the same node (or both at none) so node-backed fields match, with RATE_LIMIT_ENABLED=false: a 429 is never
compared and makes the run fail. JSON bodies are compared after parsing, key order ignored, numbers exact. Fields
that are timing by nature are listed in VOLATILE and never compared. Lists in UNORDERED are compared as sorted lists:
the API reads them without ORDER BY, so their order is the table's physical order, which G3 does not compare. Block
lists in TIES are ordered by one score with no tie-breaker: the score sequence is compared, blocks with equal scores
are put in hash order. Every such normalization is counted and printed. Exit 0 all equal, 1 a difference.
"""
import argparse
import json
import os
import sys
import urllib.error
import urllib.request

import psycopg2

# Fields whose value is the time of the request or of the API process, not index state.
VOLATILE = {("/ready", "checked_at"), ("/ready", "timestamp"), ("/health", "timestamp")}
# A transaction's appearance list (GetTransactionBlockHashes / GetTransactionsBlockHashes) and a block's transaction
# ids (GetBlockTransactionIDs / GetBlocksTransactionIDs) are read without ORDER BY.
UNORDERED = {"block_hash", "transactionIds"}
# Block lists ordered by one score only (`ORDER BY blue_score` / `daa_score`, no tie-breaker): blocks with equal
# scores come in physical order. The score sequence itself is still compared; only ties are put in hash order.
TIES = {"/blocks-from-bluescore": "blueScore", "/blocks": "daaScore"}
normalized = []


def order_ties(path, value):
    key = TIES.get(path.split("?")[0])
    if not key or not isinstance(value, list):
        return value
    try:
        # /blocks-from-bluescore items are RPC-shaped blocks, /blocks items are flat rows
        scored = [(int(b["header"][key]), b["verboseData"]["hash"], b) if "header" in b else (int(b[key]), b["hash"], b)
                  for b in value]
    except (KeyError, TypeError, ValueError):
        return value
    out, i = [], 0
    while i < len(scored):
        j = i
        while j < len(scored) and scored[j][0] == scored[i][0]:
            j += 1
        group = scored[i:j]
        if [g[1] for g in group] != sorted(g[1] for g in group):
            normalized.append(path)
        out += [g[2] for g in sorted(group, key=lambda g: g[1])]
        i = j
    return out


def get(base, path):
    try:
        with urllib.request.urlopen(base + path, timeout=30) as r:
            return r.status, r.read()
    except urllib.error.HTTPError as e:
        return e.code, e.read()


def parse(body):
    try:
        return json.loads(body)
    except ValueError:
        return body.decode(errors="replace")


def strip_volatile(path, value):
    base = path.split("?")[0]
    if isinstance(value, dict):
        out = {}
        for k, v in value.items():
            if (base, k) in VOLATILE:
                continue
            if k in UNORDERED and isinstance(v, list) and len(v) > 1:
                normalized.append(path)
                v = sorted(v)
            out[k] = strip_volatile(path, v)
        return out
    if isinstance(value, list):
        return [strip_volatile(path, v) for v in value]
    return value


def paths(db, addresses):
    c = psycopg2.connect(db)
    c.set_session(readonly=True)
    cur = c.cursor()
    cur.execute("SELECT hash FROM blocks ORDER BY daa_score, hash")
    blocks = [r[0] for r in cur.fetchall()]
    cur.execute("SELECT transaction_id FROM transactions ORDER BY transaction_id")
    txs = [r[0] for r in cur.fetchall()]
    cur.execute("SELECT DISTINCT address FROM address_tx UNION SELECT DISTINCT address FROM utxos ORDER BY 1")
    addrs = sorted({r[0] for r in cur.fetchall()} | set(addresses))
    cur.execute("SELECT max(blue_score) FROM blocks")
    top = cur.fetchone()[0] or 0
    c.close()
    out = ["/ready", "/health", "/blocks?limit=50", f"/blocks?lowHash={blocks[0]}" if blocks else "/blocks",
           f"/blocks-from-bluescore?blueScore={top // 2}", f"/blocks-from-bluescore?blueScore={top}",
           "/transactions/count", "/addresses/top", "/addresses/distribution", "/info/coinsupply",
           "/info/coinsupply/circulating", "/info/coinsupply/total", "/stealth/outputs", "/info/network"]
    for b in blocks:
        out += [f"/blocks/{b}", f"/blocks/{b}?includeColor=true", f"/blocks/{b}/view-tags"]
    for t in txs:
        out += [f"/transactions/{t}", f"/transactions/{t}?resolve_previous_outpoints=light",
                f"/transactions/{t}?resolve_previous_outpoints=full", f"/search?q={t}"]
    for a in addrs:
        out += [f"/addresses/{a}/balance", f"/addresses/{a}/utxos", f"/addresses/{a}/full-transactions",
                f"/addresses/{a}/full-transactions?limit=500", f"/addresses/{a}/transactions-count", f"/search?q={a}"]
    return out


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--api", action="append", required=True, help="label=http://host:port (two of them)")
    p.add_argument("--db", required=True, help="database the request list is derived from")
    p.add_argument("--address", action="append", default=[])
    p.add_argument("--out", default="")
    p.add_argument("--show", type=int, default=10)
    args = p.parse_args()
    (la, ua), (lb, ub) = (a.split("=", 1) for a in args.api)
    todo = paths(args.db, args.address)
    equal = diff = 0
    statuses = {}
    lines = []
    for path in todo:
        sa, ba = get(ua, path)
        sb, bb = get(ub, path)
        statuses[sa] = statuses.get(sa, 0) + 1
        if 429 in (sa, sb):
            sys.exit(f"rate limited at {path}: start both APIs with RATE_LIMIT_ENABLED=false")
        ja = strip_volatile(path, order_ties(path, parse(ba)))
        jb = strip_volatile(path, order_ties(path, parse(bb)))
        if sa == sb and ja == jb:
            equal += 1
            continue
        diff += 1
        line = f"DIFF {path}: {la} {sa} {json.dumps(ja)[:300]} | {lb} {sb} {json.dumps(jb)[:300]}"
        lines.append(line)
        if diff <= args.show:
            print(line)
    print(f"requests={len(todo)} equal={equal} diff={diff} statuses({la})={dict(sorted(statuses.items()))} "
          f"unordered_lists_sorted={len(normalized)} in {len(set(normalized))} requests")
    if args.out:
        os.makedirs(args.out, exist_ok=True)
        with open(os.path.join(args.out, "rest-diff.txt"), "w") as f:
            f.write("\n".join(lines) + "\n")
    print("RESULT " + ("EQUAL" if diff == 0 else "DIFF"))
    sys.exit(0 if diff == 0 else 1)


if __name__ == "__main__":
    main()

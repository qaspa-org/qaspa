"""Helpers for the real-node service checks (services/e2e-tests/live-chain/run.sh and integrated.sh).

Also a small command line for the shell scenarios, answered from node RPC only (never from the index under test):
  python -m tests.live_check dag <host:port>                 -> "<blocks> <virtual daa> <tips...>"
  python -m tests.live_check accepted <host:port> <txid>...  -> exit 0 iff every txid is selected-chain accepted
  python -m tests.live_check rewards <host:port> <address> <maturity>
                                                             -> JSON {"mature": n, "immature": n}
  python -m tests.live_check identity <host:port>            -> JSON network, genesis, P2P id, version, DAG state
  python -m tests.live_check ready-watch <api url> <seconds> -> JSON summary of /ready sampled every 0.5 s (the API
                                                                under test, observed only)
"""
import asyncio
import json
import os
import sys
import time

from kaspad.KaspadClient import KaspadClient
from tests.live_profile import expected_profile


def rpc_at(endpoint, command, params=None):
    host, port = endpoint.rsplit(":", 1)
    return asyncio.run(KaspadClient(host, port).request(command, params or {}, timeout=60))


def rpc(command, params=None):
    return rpc_at(os.environ["INDEXER_LIVE_RPC"], command, params)


def cursor_is_sink(cursor):
    """The indexer's proto copy has no `sink` field; the node returning no added or removed chain blocks from the
    cursor means the cursor is the sink."""
    if not cursor:
        return False
    r = rpc("getVirtualSelectedParentChainFromBlockRequest", {"startHash": cursor, "includeAcceptedTransactionIds": False})
    r = r["getVirtualSelectedParentChainFromBlockResponse"]
    return not r.get("error") and not r.get("addedChainBlockHashes") and not r.get("removedChainBlockHashes")


def durable_cursor(session=None):
    """The index's applied acceptance cursor (the last applied chain block, or the bound history start before the
    first), read from its stored identity in `session` or a new one; None for an unbound index. Read-only; formerly the
    Python writer's VirtualChainProcessor.durable_cursor."""
    from helper import KeyValueStore
    identity = KeyValueStore.chain_identity(session=session)
    return identity[1] if identity else None


def wait_caught_up(timeout):
    """Waits until the stored acceptance cursor equals the node's sink (the miner is stopped, so it is stable)."""
    from helper import KeyValueStore
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        try:
            if cursor_is_sink(KeyValueStore.get("vspc_last_start_hash")):
                return
        except Exception:  # tables may not exist for a moment, or the node is busy
            pass
        time.sleep(1)
    raise TimeoutError(f"indexer cursor did not reach the node sink within {timeout}s")


def dag_at(endpoint):
    d = rpc_at(endpoint, "getBlockDagInfoRequest")["getBlockDagInfoResponse"]
    assert not d.get("error"), d["error"]
    return d


def dag_state(endpoint):
    """What must not change while one checkpoint is compared: block count, virtual DAA score and tips."""
    d = dag_at(endpoint)
    return int(d["blockCount"]), int(d["virtualDaaScore"]), tuple(sorted(d.get("tipHashes") or []))


def selected_chain(endpoint, start):
    """[(chain block, [accepted txids])] from `start` to the sink, from the node's own selected chain."""
    chain, cursor = [], start
    while True:
        r = rpc_at(endpoint, "getVirtualSelectedParentChainFromBlockRequest",
                   {"startHash": cursor, "includeAcceptedTransactionIds": True})
        r = r["getVirtualSelectedParentChainFromBlockResponse"]
        assert not r.get("error"), r["error"]
        if r.get("removedChainBlockHashes"):
            raise RuntimeError("the selected chain moved while it was read")
        added = r.get("addedChainBlockHashes") or []
        accepted = {a["acceptingBlockHash"]: a.get("acceptedTransactionIds") or []
                    for a in r.get("acceptedTransactionIds") or []}
        chain += [(b, accepted.get(b, [])) for b in added]
        if not added:
            return chain
        cursor = added[-1]


def all_blocks(endpoint, low):
    """Every block body the node serves from `low` up to the sink and its anticone: [(hash, RPC block)]."""
    seen, result = set(), []
    while True:
        r = rpc_at(endpoint, "getBlocksRequest", {"lowHash": low, "includeBlocks": True, "includeTransactions": True})
        r = r["getBlocksResponse"]
        assert not r.get("error"), r["error"]
        new = [(h, b) for h, b in zip(r.get("blockHashes") or [], r.get("blocks") or []) if h not in seen]
        if not new:
            return result
        for h, b in new:
            seen.add(h)
            result.append((h, b))
        low = new[-1][0]


def utxos_at(endpoint, address):
    r = rpc_at(endpoint, "getUtxosByAddressesRequest", {"addresses": [address]})["getUtxosByAddressesResponse"]
    assert not r.get("error"), r["error"]
    return {(e["outpoint"]["transactionId"], int(e["outpoint"].get("index", 0))):
            (int(e["utxoEntry"]["amount"]), int(e["utxoEntry"]["blockDaaScore"]), bool(e["utxoEntry"].get("isCoinbase")))
            for e in r.get("entries") or []}


def identity_at(endpoint, genesis):
    info = rpc_at(endpoint, "getInfoRequest")["getInfoResponse"]
    d = dag_at(endpoint)
    profile = expected_profile()
    server = rpc_at(endpoint, "getServerInfoRequest")["getServerInfoResponse"]
    if (server.get("error") or d["networkName"] != "kaspa-" + profile["network_id"]
            or any(server.get(k) for k in ("hasStealthSupport", "hasMldsaMaster", "mldsaMasterEnabled"))
            or server.get("mldsaMasterActivationDaa") is not None
            or server.get("networkId") != profile["network_id"] or genesis != profile["genesis_hash"]
            or server.get("genesisHash") != genesis or server.get("pqChainId") != profile["chain_id"]
            or server.get("pqPaymentVersion") != profile["admission_version"]):
        raise ValueError("node identity differs from local live profile")
    g = rpc_at(endpoint, "getBlockRequest", {"hash": genesis, "includeTransactions": False})["getBlockResponse"]
    return {"endpoint": endpoint, "network": d["networkName"], "genesis": genesis, "genesis_served": not g.get("error"),
            "chain_id": server["pqChainId"], "admission_version": server["pqPaymentVersion"],
            "genesis_parentless": not g.get("error") and not g["block"]["header"].get("parents"),
            "p2p_id": info.get("p2pId"), "server_version": info.get("serverVersion"),
            "utxo_indexed": info.get("isUtxoIndexed"), "synced": info.get("isSynced"),
            "virtual_daa": int(d["virtualDaaScore"]), "blocks": int(d["blockCount"]),
            "tips": sorted(d.get("tipHashes") or []), "pruning_point": d.get("pruningPointHash")}


def ready_watch(api_url, seconds):
    """Samples /ready: how often it was ready, every not-ready check and incomplete reason seen, the first ready."""
    import urllib.error
    import urllib.request
    summary = {"samples": 0, "ready": 0, "first_ready_s": None, "checks": {}, "reasons": {}}
    start = time.monotonic()
    while time.monotonic() - start < seconds:
        try:
            with urllib.request.urlopen(f"{api_url}/ready", timeout=5) as r:
                body = json.load(r)
        except urllib.error.HTTPError as e:
            body = json.load(e)
        except OSError:
            body = {"status": "unreachable", "checks": {"api": "unreachable"}, "coverage": {}}
        summary["samples"] += 1
        if body.get("status") == "ready":
            summary["ready"] += 1
            if summary["first_ready_s"] is None:
                summary["first_ready_s"] = round(time.monotonic() - start, 1)
        for check, state in (body.get("checks") or {}).items():
            if state != "ok":
                key = f"{check}={state}"
                summary["checks"][key] = summary["checks"].get(key, 0) + 1
        for reason in filter(None, ((body.get("coverage") or {}).get("incomplete_reason") or "").split(",")):
            summary["reasons"][reason] = summary["reasons"].get(reason, 0) + 1
        time.sleep(0.5)
    return summary


def transaction_bytes(session, txids):
    from sqlalchemy import select
    from models import Transaction, TxInput

    rows = list(session.execute(select(Transaction).where(Transaction.transaction_id.in_(txids))).scalars())
    witnesses = {}
    for i in session.execute(select(TxInput).where(TxInput.transaction_id.in_(txids))).scalars():
        witnesses.setdefault(i.transaction_id, {})[i.input_index] = bytes(i.signature_script)
    return {"hashes": {t.transaction_id: t.hash for t in rows},
            "accepted": {t.transaction_id: t.accepting_block_hash for t in rows if t.is_accepted},
            "payloads": {t.transaction_id: bytes(t.payload).hex() for t in rows},
            "witnesses": witnesses}


def _main(argv):
    command, endpoint, *rest = argv
    if command == "dag":
        blocks, daa, tips = dag_state(endpoint)
        print(blocks, daa, *tips)
    elif command == "accepted":
        accepted = {t for _, ts in selected_chain(endpoint, os.environ["EXPECTED_GENESIS_HASH"]) for t in ts}
        return 0 if set(rest) <= accepted else 1
    elif command == "rewards":
        address, maturity = rest[0], int(rest[1])
        virtual = dag_state(endpoint)[1]
        coinbase = [daa for _, daa, cb in utxos_at(endpoint, address).values() if cb]
        print(json.dumps({"mature": sum(daa + maturity <= virtual for daa in coinbase),
                          "immature": sum(daa + maturity > virtual for daa in coinbase)}))
    elif command == "identity":
        print(json.dumps(identity_at(endpoint, os.environ["EXPECTED_GENESIS_HASH"])))
    elif command == "ready-watch":
        print(json.dumps(ready_watch(endpoint, float(rest[0])), sort_keys=True))
    else:
        raise SystemExit(f"unknown command {command}")
    return 0


if __name__ == "__main__":
    sys.exit(_main(sys.argv[1:]))

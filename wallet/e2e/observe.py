#!/usr/bin/env python3
"""Independent node observation for the wallet E2E: asks the node over gRPC, with no wallet code involved.

usage: observe.py <host:port> utxos <address>...      -> JSON {"txid:index": [amount, daa, is_coinbase], ...}
       observe.py <host:port> mempool <txid>           -> JSON {"found": bool, "signature_scripts": [...]}
       observe.py <host:port> synced                   -> JSON {"synced": bool}
       observe.py <host:port> genesis <hash>           -> JSON {"found": bool, "parentless": bool}
       observe.py <host:port> selected <genesis> <txid>... -> selected-chain acceptance from genesis
       observe.py <host:port> selected --current <txid>... -> selected-chain acceptance using node genesis
       observe.py <host:port> dag                      -> JSON {"virtual_daa": n, "blocks": n, "tips": [...]}

The gRPC client is the generic one under services/indexer/kaspad (a test tool here; the wallet does not use it).
"""
import asyncio
import json
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "..", "services", "indexer"))
from kaspad.KaspadClient import KaspadClient  # noqa: E402


def rpc(target, command, params=None):
    host, port = target.rsplit(":", 1)
    return asyncio.run(KaspadClient(host, port).request(command, params or {}, timeout=60))


def main():
    target, what, *args = sys.argv[1:]
    if what == "utxos":
        r = rpc(target, "getUtxosByAddressesRequest", {"addresses": args})["getUtxosByAddressesResponse"]
        if r.get("error"):
            raise SystemExit(r["error"])
        out = {}
        for e in r.get("entries", []):
            u = e["utxoEntry"]
            out[f"{e['outpoint']['transactionId']}:{e['outpoint'].get('index', 0)}"] = [
                int(u["amount"]), int(u.get("blockDaaScore", 0)), bool(u.get("isCoinbase", False))]
        print(json.dumps(out, sort_keys=True))
    elif what == "mempool":
        r = rpc(target, "getMempoolEntryRequest", {"txId": args[0], "includeOrphanPool": True})["getMempoolEntryResponse"]
        found = not r.get("error")
        tx = r.get("entry", {}).get("transaction", {}) if found else {}
        print(json.dumps({"found": found, "signature_scripts": [i.get("signatureScript", "") for i in tx.get("inputs", [])]}))
    elif what == "synced":
        r = rpc(target, "getInfoRequest")["getInfoResponse"]
        print(json.dumps({"synced": bool(r.get("isSynced", False))}))
    elif what == "genesis":
        r = rpc(target, "getBlockRequest", {"hash": args[0], "includeTransactions": False})["getBlockResponse"]
        header = r.get("block", {}).get("header", {})
        print(json.dumps({"found": not r.get("error") and bool(header), "parentless": not header.get("parents")}))
    elif what == "selected":
        if args and args[0] == "--current":
            info = rpc(target, "getServerInfoRequest")["getServerInfoResponse"]
            genesis = info.get("genesisHash")
            if not genesis:
                raise SystemExit("node did not report its genesis hash")
            txids = args[1:]
        else:
            genesis, *txids = args
        r = rpc(target, "getVirtualSelectedParentChainFromBlockRequest",
                {"startHash": genesis, "includeAcceptedTransactionIds": True})["getVirtualSelectedParentChainFromBlockResponse"]
        if r.get("error"):
            raise SystemExit(r["error"])
        added = r.get("addedChainBlockHashes", [])
        acceptance = r.get("acceptedTransactionIds", [])
        if not added or [item.get("acceptingBlockHash") for item in acceptance] != added:
            raise SystemExit("missing retained selected-chain acceptance")
        accepted = {txid for item in acceptance for txid in item.get("acceptedTransactionIds", [])}
        print(json.dumps({"sink": added[-1], "accepted": sorted(set(txids) & accepted)}))
    elif what == "dag":
        r = rpc(target, "getBlockDagInfoRequest")["getBlockDagInfoResponse"]
        # this proto copy has no `sink`: block count and tips identify the DAG view
        print(json.dumps({"virtual_daa": int(r.get("virtualDaaScore", 0)), "blocks": int(r.get("blockCount", 0)),
                          "tips": sorted(r.get("tipHashes", []))}))
    else:
        raise SystemExit(__doc__)


if __name__ == "__main__":
    main()

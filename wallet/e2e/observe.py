#!/usr/bin/env python3
"""Independent node observation for the wallet E2E: asks the node over gRPC, with no wallet code involved.

usage: observe.py <host:port> utxos <address>...      -> JSON {"txid:index": [amount, daa, is_coinbase], ...}
       observe.py <host:port> mempool <txid>           -> JSON {"found": bool, "signature_scripts": [...]}
       observe.py <host:port> mempool-all              -> JSON [{"txid", "full_hash", "witness_sha256", "fee",
                                                          "inputs": ["txid:index"], "outputs": [amount]}] (every entry)
       observe.py <host:port> synced                   -> JSON {"synced": bool}
       observe.py <host:port> genesis <hash>           -> JSON {"found": bool, "parentless": bool}
       observe.py <host:port> selected <genesis> <txid>... -> selected-chain acceptance from genesis
       observe.py <host:port> selected --current <txid>... -> selected-chain acceptance using node genesis
       observe.py <host:port> dag                      -> JSON {"virtual_daa": n, "blocks": n, "tips": [...]}

The gRPC messages are generated from the exact daemon schema in this checkout.
"""
import asyncio
import hashlib
import json
import sys
import time

from pathlib import Path
from tempfile import TemporaryDirectory

import grpc
from google.protobuf import json_format
from grpc_tools import protoc


def load_schema():
    # Generate from this checkout's daemon contract, not the older Services copy.
    proto = Path(__file__).resolve().parents[2] / "rpc" / "grpc" / "core" / "proto"
    with TemporaryDirectory(prefix="qaspa-wallet-observer-") as generated:
        if protoc.main(["grpc_tools.protoc", f"-I{proto}",
                        f"--python_out={generated}", f"--grpc_python_out={generated}",
                        str(proto / "rpc.proto"), str(proto / "messages.proto")]) != 0:
            raise SystemExit("could not generate wallet observer RPC schema")
        sys.path.insert(0, generated)
        try:
            import messages_pb2
            import messages_pb2_grpc
            return messages_pb2, messages_pb2_grpc
        finally:
            sys.path.remove(generated)


messages, services = load_schema()


async def request(target, command, params, measurement=None):
    request_message = messages.KaspadRequest(id=1)
    payload = getattr(request_message, command)
    json_format.ParseDict(params or {}, payload)
    payload.SetInParent()
    started = time.monotonic()
    async with grpc.aio.insecure_channel(
        target, compression=grpc.Compression.Gzip,
        options=[("grpc.max_receive_message_length", 1024 * 1024 * 1024)],
    ) as channel:
        call = services.RPCStub(channel).MessageStream(timeout=60)
        try:
            await call.write(request_message)
            response = await call.read()
            expected = command.removesuffix("Request") + "Response"
            if response is grpc.aio.EOF or response.WhichOneof("payload") != expected:
                raise RuntimeError(f"missing or unexpected RPC response for {command}")
            if measurement is not None:
                measurement.update({
                    "request_elapsed_ms": round((time.monotonic() - started) * 1000, 3),
                    "request_protobuf_bytes": len(request_message.SerializeToString()),
                    "response_protobuf_bytes": len(response.SerializeToString()),
                    "scope": "one gRPC request including connection; uncompressed serialized protobuf envelopes, not wire traffic or CLI Borsh bytes",
                })
            return json_format.MessageToDict(response)
        finally:
            call.cancel()


def rpc(target, command, params=None, measurement=None):
    return asyncio.run(request(target, command, params, measurement))


def current_genesis(target):
    info = rpc(target, "getServerInfoRequest")["getServerInfoResponse"]
    if info.get("error"):
        raise SystemExit(info["error"])
    genesis = info.get("genesisHash")
    if not genesis:
        raise SystemExit("node did not report its genesis hash")
    return genesis


def selected_acceptance(target, genesis, txids, with_context=False):
    """Read a bounded selected-chain prefix to the sink captured before paging."""
    dag = rpc(target, "getBlockDagInfoRequest")["getBlockDagInfoResponse"]
    sink = dag.get("sink")
    if dag.get("error") or not sink or sink == genesis:
        raise RuntimeError("missing retained selected-chain checkpoint")
    cursor, seen, accepted = genesis, {genesis}, set()
    wanted = set(txids)
    contexts = {}
    for _ in range(128):
        response = rpc(target, "getVirtualChainFromBlockRequest",
                       {"startHash": cursor, "includeAcceptedTransactionIds": True})["getVirtualChainFromBlockResponse"]
        if response.get("error") or response.get("removedChainBlockHashes"):
            raise RuntimeError("selected chain unavailable or changed while paging")
        added = response.get("addedChainBlockHashes", [])
        acceptance = response.get("acceptedTransactionIds", [])
        if not added or [item.get("acceptingBlockHash") for item in acceptance] != added:
            raise RuntimeError("missing retained selected-chain acceptance")
        for block, item in zip(added, acceptance):
            if block in seen:
                raise RuntimeError("selected-chain cursor repeated")
            seen.add(block)
            for txid in item.get("acceptedTransactionIds", []):
                if txid in wanted:
                    if with_context and txid in contexts:
                        raise RuntimeError("repeated selected-chain acceptance")
                    accepted.add(txid)
                    contexts[txid] = block
            if block == sink:
                return {"sink": sink, "accepted": sorted(accepted), **({"accepting_blocks": contexts} if with_context else {})}
        cursor = added[-1]
    raise RuntimeError("selected-chain checkpoint exceeded bounded page count")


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
    elif what == "mempool-all":
        r = rpc(target, "getMempoolEntriesRequest", {"includeOrphanPool": True, "filterTransactionPool": False})
        r = r["getMempoolEntriesResponse"]
        if r.get("error"):
            raise SystemExit(r["error"])
        out = []
        for e in r.get("entries", []):
            tx, verbose = e["transaction"], e["transaction"].get("verboseData", {})
            inputs = tx.get("inputs", [])
            out.append({
                "txid": verbose.get("transactionId"), "full_hash": verbose.get("hash"), "fee": int(e.get("fee", 0)),
                "witness_sha256": hashlib.sha256(b"".join(bytes.fromhex(i.get("signatureScript", "")) for i in inputs)).hexdigest(),
                "inputs": [f"{i['previousOutpoint']['transactionId']}:{i['previousOutpoint'].get('index', 0)}" for i in inputs],
                "outputs": [int(o.get("amount", 0)) for o in tx.get("outputs", [])],
            })
        print(json.dumps(sorted(out, key=lambda t: t["txid"] or "")))
    elif what == "synced":
        r = rpc(target, "getInfoRequest")["getInfoResponse"]
        print(json.dumps({"synced": bool(r.get("isSynced", False))}))
    elif what == "genesis":
        r = rpc(target, "getBlockRequest", {"hash": args[0], "includeTransactions": False})["getBlockResponse"]
        header = r.get("block", {}).get("header", {})
        print(json.dumps({"found": not r.get("error") and bool(header), "parentless": not header.get("parents")}))
    elif what in ("selected", "selected-context"):
        if args and args[0] == "--current":
            genesis = current_genesis(target)
            txids = args[1:]
        else:
            genesis, *txids = args
        print(json.dumps(selected_acceptance(target, genesis, txids, what == "selected-context")))
    elif what == "dag":
        r = rpc(target, "getBlockDagInfoRequest")["getBlockDagInfoResponse"]
        # Keep the existing block-count/tip DAG observation contract.
        print(json.dumps({"virtual_daa": int(r.get("virtualDaaScore", 0)), "blocks": int(r.get("blockCount", 0)),
                          "tips": sorted(r.get("tipHashes", []))}))
    else:
        raise SystemExit(__doc__)


if __name__ == "__main__":
    main()

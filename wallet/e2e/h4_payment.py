"""Verify an isolated Testnet3 reward or change spend against its node mempool entry."""
import hashlib
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "testing" / "fixtures"))
from pq_payment_v1 import bech32m, transaction_encoding


def verify_payment(entry, txid, full_hash, witness_digest, prevout, input_value, recipient, amount):
    """Both the initial reward payment and the supplement spend one known output and return change."""
    tx = entry["transaction"]
    verbose = tx["verboseData"]
    inp, = tx["inputs"]
    point = inp["previousOutpoint"]
    assert f'{point["transactionId"]}:{point.get("index", 0)}' == prevout
    assert not entry.get("isOrphan") and inp["sigOpCount"] == 1
    witness = bytes.fromhex(inp["signatureScript"])
    assert len(witness) == 7226 and hashlib.sha256(witness).hexdigest() == witness_digest
    assert not tx.get("version") and not int(tx.get("lockTime", 0)) and not int(tx.get("gas", 0))
    assert tx["subnetworkId"] == "00" * 20 and not tx.get("payload")
    values, addresses, outputs = [], [], []
    for output in tx["outputs"]:
        script = output["scriptPublicKey"]
        commitment = bytes.fromhex(script["scriptPublicKey"])
        assert len(commitment) == 32 and script["version"] == 1
        values.append(int(output["amount"]))
        addresses.append(bech32m(b"\x03" + commitment, "qaspa-qual3"))
        outputs.append(dict(value=values[-1], script_version=1, script_hex=commitment.hex()))
    assert len(outputs) == 2 and values[0] == amount and addresses[0] == recipient
    assert min(values) >= 21_984 and addresses[0] != addresses[1]

    # Independent integer arithmetic, as in the Testnet3 fixture for one input and two outputs.
    fee = input_value - sum(values)
    size = 94 + 7278 + 2 * 50
    compute = size + 2 * 68 + 800
    storage = max(0, sum(10**12 // value for value in values) - 10**12 // input_value)
    assert int(verbose["computeMass"]) == compute and max(compute, size * 4, storage) <= 100_000
    assert int(tx.get("mass", 0)) == storage and int(entry["fee"]) == fee and compute <= fee <= 1_000_000

    original = dict(version=0, lock_time=0, gas=0, payload_hex="", mass_commitment=storage,
                    subnetwork_hex=tx["subnetworkId"], outputs=outputs,
                    inputs=[dict(transaction_id_hex=point["transactionId"], index=point.get("index", 0),
                                 witness_hex=witness.hex(), sequence=inp.get("sequence", 0), sig_op_count=1)])
    unsigned = transaction_encoding(original, False)
    signed = transaction_encoding(original, True)
    assert hashlib.blake2b(unsigned, key=b"TransactionID", digest_size=32).hexdigest() == txid == verbose["transactionId"]
    assert hashlib.blake2b(signed, key=b"TransactionHash", digest_size=32).hexdigest() == full_hash == verbose["hash"]
    return dict(txid=txid, full_hash=full_hash, witness_sha256=witness_digest, inputs=[prevout],
                outputs=values, destinations=addresses, fee=fee, full_hash_preimage_hex=signed.hex(),
                estimated_serialized_size=size, compute_mass=compute, storage_mass=storage, transient_mass=size * 4)


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("run without -O")
    from observe import rpc
    target, txid, full_hash, witness, point, value, recipient, amount = sys.argv[1:]
    result = rpc(target, "getMempoolEntriesRequest", {"includeOrphanPool": True})["getMempoolEntriesResponse"]
    assert not result.get("error")
    entry, = result["entries"]
    print(json.dumps(verify_payment(entry, txid, full_hash, witness, point, int(value), recipient, int(amount))))

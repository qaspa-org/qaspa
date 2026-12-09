#!/usr/bin/env python3
"""Independently encode the unfunded PQ genesis; check source constants and print JSON.

Run: python3 testing/fixtures/pq_genesis_reference.py (standard library only).
"""
import hashlib
import json
from pathlib import Path
import re
import struct

if not __debug__:
    raise SystemExit("Run without -O: source and golden checks use assertions")
ROOT = Path(__file__).resolve().parents[2]
source = (ROOT / "consensus/core/src/config/genesis.rs").read_text()


def capture(pattern, text=source):
    match = re.search(pattern, text, re.S)
    assert match is not None, f"Source constant not found: {pattern}"
    return match.group(1)


chain = bytes(map(int, re.findall(r"\d+", capture(r"PQ_DEVNET_CHAIN_ID: \[u8; 32\] = \[(.*?)\];"))))
assert chain == hashlib.sha256(b"Qaspa/pq-devnet-1/2026-12-06").digest()
fields = capture(r"pub fn pq_devnet_genesis\(\).*?let mut genesis = GenesisBlock \{(.*?)\n    \};")
numbers = {name: int(capture(rf"\b{name}: (0x[0-9a-f]+|[0-9]+),", fields), 0)
           for name in ("version", "timestamp", "bits", "nonce", "daa_score")}
assert numbers == dict(version=0, timestamp=1796515200000, bits=0x207fffff, nonce=0, daa_score=0)
assert "utxo_commitment: EMPTY_MUHASH," in fields
compact = "".join(source.split())
for literal in ("constPQ_DEVNET_PAYLOAD:[u8;100]", "letmutpayload=[0;100];",
                "payload[16]=1;", "payload[18]=32;", 'letlabel=*b"Qaspa/PQDevnet/1\\0";',
                "payload[51+i]=label[i];", "payload[68+i]=PQ_DEVNET_CHAIN_ID[i];",
                "Transaction::new(0,Vec::new(),Vec::new(),0,SUBNETWORK_ID_COINBASE,0,self.coinbase_payload.to_vec())"):
    assert literal in compact, f"Genesis source changed: {literal}"
muhash_source = (ROOT / "crypto/muhash/src/lib.rs").read_text()
muhash = bytes(int(n, 16) for n in re.findall(r"0x[0-9a-f]+", capture(
    r"pub const EMPTY_MUHASH: Hash = Hash::from_bytes\(\[(.*?)\]\);", muhash_source)))
assert len(muhash) == 32

# u64 counts/lengths, zero inputs/outputs/locktime/gas/mass; coinbase subnet = 01 || 00*19.
payload = bytes(16) + struct.pack("<HB", 1, 32) + bytes(32) + b"Qaspa/PQDevnet/1\0" + chain
coinbase = struct.pack("<HQQQ", 0, 0, 0, 0) + b"\x01" + bytes(19) + struct.pack("<QQ", 0, len(payload)) + payload
merkle = hashlib.blake2b(coinbase, digest_size=32, key=b"TransactionHash").digest()  # Single leaf.
# No parent levels; accepted root, blue score/work and pruning point are zero.
header = (struct.pack("<HQ", numbers["version"], 0) + merkle + bytes(32) + muhash
          + struct.pack("<QIQQQQ", numbers["timestamp"], numbers["bits"], numbers["nonce"], numbers["daa_score"], 0, 0)
          + bytes(32))
genesis_hash = hashlib.blake2b(header, digest_size=32, key=b"BlockHash").hexdigest()
assert (len(payload), len(coinbase), len(header)) == (100, 162, 182)
assert merkle.hex() == "c2d6bda9f3051c4cfa51f0b83f59aa1782e6f7413a0b010ccbd399fbbf7cfa7e"
assert genesis_hash == "1975a83480fb493e8dc0af0a3aea4d9855e59c3269910c9faef6db1d08986cf8"
print(json.dumps({
    "profile": "pq-devnet-1",
    "chain_id": chain.hex(),
    "genesis_hash": genesis_hash,
    "hash_merkle_root": merkle.hex(),
    "coinbase_transaction_id": hashlib.blake2b(coinbase, digest_size=32, key=b"TransactionID").hexdigest(),
    "coinbase_payload_hex": payload.hex(),
    "coinbase_hash_preimage_bytes": len(coinbase),
    "header_hash_preimage_bytes": len(header),
}, indent=2, sort_keys=True))

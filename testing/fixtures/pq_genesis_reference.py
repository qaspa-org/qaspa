#!/usr/bin/env python3
"""Independent fixed-profile genesis and compact-address references (standard library only).

The default retains pq-devnet-1's existing output. Select the separate local T32
candidate or the explicit first public Testnet candidate using --profile. --check-address-vectors verifies the
reviewed shared fixture; --address-vectors prints independent candidate vectors
without rewriting that fixture or accepting arbitrary profile inputs.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import struct

if not __debug__:
    raise SystemExit("Run without -O: source and golden checks use assertions")
ROOT = Path(__file__).resolve().parents[2]
source = (ROOT / "consensus/core/src/config/genesis.rs").read_text()
PROFILES = {
    "pq-devnet-1": dict(symbol="PQ_DEVNET", function="pq_devnet_genesis", date="2026-12-06",
        label=b"Qaspa/PQDevnet/1\0", timestamp=1796515200000, payload_len=100, chain_offset=68,
        merkle="c2d6bda9f3051c4cfa51f0b83f59aa1782e6f7413a0b010ccbd399fbbf7cfa7e",
        genesis="1975a83480fb493e8dc0af0a3aea4d9855e59c3269910c9faef6db1d08986cf8",
        network="devnet", hrp="qaspa-dev1", prefix=6),
    "pq-t32-devnet-1": dict(symbol="PQ_T32_DEVNET", function="pq_t32_devnet_genesis", date="2026-12-13",
        label=b"Qaspa/PQT32Devnet/1\0", timestamp=1796515200000, payload_len=103, chain_offset=71,
        merkle="6fe710343a246126505de92c245ecbc1727e58c3dca9da22a1bd5a7a5e102e18",
        genesis="38a51038d24a010826a6cf7cd714545759d08b5e3546aa4cc6e85884f3dbc9ef",
        network="devnet-32", hrp="qaspa-t32d1", prefix=7),
    "pq-testnet-1": dict(symbol="PQ_TESTNET", function="pq_testnet_genesis", date="2026-12-13",
        label=b"Qaspa/PQTestnet/1\0", timestamp=1797120000000, payload_len=101, chain_offset=69, bits=0x1e1bf647,
        merkle="89c53b03569198aff63d3d6f2dfdde8db603b857e30e7408ecd4e6a504e4598e",
        genesis="a8f7f78e8ab9724cd29624143ae29e02cf98d9046c24cd670214a9739ae7e2a8",
        network="testnet-1", hrp="qaspa-test1", prefix=8),
}


def capture(pattern, text=source):
    match = re.search(pattern, text, re.S)
    assert match is not None, f"Source constant not found: {pattern}"
    return match.group(1)


def reference(profile):
    spec = PROFILES[profile]
    symbol = spec["symbol"]
    chain = bytes(map(int, re.findall(r"\d+", capture(rf"{symbol}_CHAIN_ID: \[u8; 32\] = \[(.*?)\];"))))
    assert chain == hashlib.sha256(f"Qaspa/{profile}/{spec['date']}".encode("ascii")).digest()
    fields = capture(rf"pub fn {spec['function']}\(\).*?let mut genesis = GenesisBlock \{{(.*?)\n    \}};")
    numbers = {name: int(capture(rf"\b{name}: (0x[0-9a-f]+|[0-9]+),", fields), 0)
               for name in ("version", "timestamp", "bits", "nonce", "daa_score")}
    assert numbers == dict(version=0, timestamp=spec["timestamp"], bits=spec.get("bits", 0x207fffff), nonce=0, daa_score=0)
    assert f"coinbase_payload: &{symbol}_PAYLOAD," in fields
    payload_source = capture(rf"const {symbol}_PAYLOAD: \[u8; {spec['payload_len']}\] = \{{(.*?)\n\}};")
    compact = "".join(payload_source.split())
    label_literal = spec["label"].decode("ascii").replace("\0", "\\0")
    for literal in (f"letmutpayload=[0;{spec['payload_len']}];", "payload[16]=1;", "payload[18]=32;",
                    f'letlabel=*b"{label_literal}";', f"whilei<{len(spec['label'])}{{",
                    "payload[51+i]=label[i];", f"payload[{spec['chain_offset']}+i]={symbol}_CHAIN_ID[i];"):
        assert literal in compact, f"Genesis source changed: {literal}"
    assert "Transaction::new(0,Vec::new(),Vec::new(),0,SUBNETWORK_ID_COINBASE,0,self.coinbase_payload.to_vec())" in "".join(source.split())
    if profile == "pq-devnet-1":
        assert "utxo_commitment: EMPTY_MUHASH," in fields
        muhash_source = (ROOT / "crypto/muhash/src/lib.rs").read_text()
        root = bytes(int(n, 16) for n in re.findall(r"0x[0-9a-f]+", capture(
            r"pub const EMPTY_MUHASH: Hash = Hash::from_bytes\(\[(.*?)\]\);", muhash_source)))
    else:
        assert "utxo_commitment: crate::utxo::state_commitment::TreeRoot::empty().commitment()," in fields
        hashers = (ROOT / "crypto/hashes/src/hashers.rs").read_text()
        for kind in ("Empty", "Root"):
            assert f'struct QaspaUtxo{kind}T32Hash => b"QaspaUtxo{kind}T32V1"' in hashers
        empty = hashlib.blake2b(key=b"QaspaUtxoEmptyT32V1", digest_size=32).digest()
        root = hashlib.blake2b(struct.pack("<Q", 0) + empty, key=b"QaspaUtxoRootT32V1", digest_size=32).digest()
        assert root.hex() == "e2f495078f34460597aaa318690429de9c2dd52bc7ed219b503529f991e44bc8"
    assert len(root) == 32

    # u64 counts/lengths, no inputs or outputs; coinbase subnet = 01 || 00*19.
    payload = bytes(16) + struct.pack("<HB", 1, 32) + bytes(32) + spec["label"] + chain
    coinbase = struct.pack("<HQQQ", 0, 0, 0, 0) + b"\x01" + bytes(19) + struct.pack("<QQ", 0, len(payload)) + payload
    merkle = hashlib.blake2b(coinbase, digest_size=32, key=b"TransactionHash").digest()
    # No parent levels; accepted root, blue score/work and pruning point are zero.
    header = (struct.pack("<HQ", numbers["version"], 0) + merkle + bytes(32) + root
              + struct.pack("<QIQQQQ", numbers["timestamp"], numbers["bits"], numbers["nonce"], numbers["daa_score"], 0, 0)
              + bytes(32))
    genesis_hash = hashlib.blake2b(header, digest_size=32, key=b"BlockHash").hexdigest()
    assert (len(payload), len(coinbase), len(header)) == (spec["payload_len"], spec["payload_len"] + 62, 182)
    assert merkle.hex() == spec["merkle"]
    assert genesis_hash == spec["genesis"]
    return {
        "profile": profile, "chain_id": chain.hex(), "genesis_hash": genesis_hash,
        "hash_merkle_root": merkle.hex(),
        "coinbase_transaction_id": hashlib.blake2b(coinbase, digest_size=32, key=b"TransactionID").hexdigest(),
        "coinbase_payload_hex": payload.hex(), "coinbase_hash_preimage_bytes": len(coinbase),
        "header_hash_preimage_bytes": len(header),
    }


def address(hrp, commitment, version=3, checksum=0x2bc830a3, nonzero_padding=False):
    """Independent bounded Bech32m reference; the production Rust/Go/TS encoders are not called."""
    symbols, accumulator, bits = [], 0, 0
    for value in bytes([version]) + commitment:
        accumulator = (accumulator << 8) | value
        bits += 8
        while bits >= 5:
            bits -= 5
            symbols.append((accumulator >> bits) & 31)
    if bits:
        symbols.append((accumulator << (5 - bits)) & 31)
    if nonzero_padding:
        symbols[-1] |= 1
    expanded = [ord(c) >> 5 for c in hrp] + [0] + [ord(c) & 31 for c in hrp]
    chk = 1
    for value in expanded + symbols + [0] * 6:
        top = chk >> 25
        chk = ((chk & 0x1ffffff) << 5) ^ value
        for i, generator in enumerate((0x3b6a57b2, 0x26508e6d, 0x1ea119fa, 0x3d4233dd, 0x2a1462b3)):
            if (top >> i) & 1:
                chk ^= generator
    chk ^= checksum
    alphabet = "qpzry9x8gf2tvdw0s3jn54khce6mua7l"
    return hrp + "1" + "".join(alphabet[n] for n in symbols + [(chk >> (5 * (5 - i))) & 31 for i in range(6)])


def address_vectors():
    profiles = []
    for name, spec in PROFILES.items():
        genesis = reference(name)
        profiles.append({
            "profile": name, "network_id": spec["network"], "hrp": spec["hrp"], "prefix_discriminant": spec["prefix"],
            "chain_id": genesis["chain_id"], "genesis_hash": genesis["genesis_hash"],
            "addresses": [{"commitment_hex": (bytes([value]) * 32).hex(), "address": address(spec["hrp"], bytes([value]) * 32)}
                          for value in (0, 7, 255)],
        })
    hrp, commitment = "qaspa-t32d1", bytes([7]) * 32
    good = address(hrp, commitment)
    rejects = [
        ("unsupported future instance", address("qaspa-test2", commitment)),
        ("wrong version", address(hrp, commitment, version=2)),
        ("old checksum", address(hrp, commitment, checksum=1)),
        ("nonzero padding", address(hrp, commitment, nonzero_padding=True)),
        ("mixed case", "Q" + good[1:]), ("extra symbol", good + "q"),
        ("colon lookalike", hrp + ":" + good[len(hrp) + 1:]),
    ]
    return {"revision": "pq-address-profiles-v1-r1", "address_version": 3, "commitment_bytes": 32,
            "profiles": profiles, "reject": [{"reason": reason, "text": text} for reason, text in rejects]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--profile", choices=tuple(PROFILES), default="pq-devnet-1")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--address-vectors", action="store_true")
    mode.add_argument("--check-address-vectors", action="store_true")
    args = parser.parse_args()
    if args.address_vectors or args.check_address_vectors:
        result = address_vectors()
        if args.check_address_vectors:
            reviewed = json.loads((ROOT / "testing/fixtures/pq_address_profiles_v1.json").read_text())
            assert reviewed == result, "reviewed address vectors differ from the independent reference"
            result = {"revision": result["revision"], "profiles": len(result["profiles"]), "verified": True}
    else:
        result = reference(args.profile)
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Independent reference for the candidate PQ root wallet derivation, version 1.

docs/product/execution/PQ_ROOT_WALLET_PLAN.md §2.1 and A1.5; descriptor: docs/product/details/WALLET_PQ_ROOT_V1.md.
Standard library only, no Rust code and no Qaspa crate: BIP39 checksum and words, PBKDF2-HMAC-SHA512 seed and
HKDF-SHA3-512 (RFC 5869, written out from HMAC) are computed here. The BIP39 implementation is first checked against
the published 24-word vectors with passphrase "TREZOR" (trezor/python-mnemonic vectors.json, copied below).

ML-DSA key generation is not reimplemented: the public keys and commitments in the fixture come from the pinned Rust
dependency and are labelled as implementation agreement, not independent validation.

    python3 testing/fixtures/pq_root_wallet_v1.py --check   # recompute and compare with pq_root_wallet_v1.json
    python3 testing/fixtures/pq_root_wallet_v1.py --write   # rewrite the independent fields of the fixture

All secrets here are public, disposable test inputs. Never use them for funds.
"""

import argparse
import hashlib
import hmac
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
FIXTURE = HERE / "pq_root_wallet_v1.json"
WORDLIST = HERE.parent.parent / "wallet/bip32/src/mnemonic/words/english.txt"   # the standard BIP39 English list

ROOT_SALT = b"Qaspa/WalletPQRoot/v1"
CHILD_INFO_PREFIX = b"Qaspa/WalletPQChild/v1"
SLOT_COUNT = 2048
SUITE = 1

# trezor/python-mnemonic vectors.json, "english", the 24-word entries: entropy, words, seed with passphrase "TREZOR"
BIP39_VECTORS = [
    ("00" * 32, "abandon " * 23 + "art",
     "bda85446c68413707090a52022edd26a1c9462295029f2e60cd7c4f2bbd3097170af7a4d73245cafa9c3cca8d561a7c3de6f5d4a10be8ed2a5e608d68f92fcc8"),
    ("7f" * 32, "legal winner thank year wave sausage worth useful " * 2 + "legal winner thank year wave sausage worth title",
     "bc09fca1804f7e69da93c2f2028eb238c227f2e9dda30cd63699232578480a4021b146ad717fbb7e451ce9eb835f43620bf5c514db0f8add49f5d121449d3e87"),
    ("80" * 32, "letter advice cage absurd amount doctor acoustic avoid " * 2 + "letter advice cage absurd amount doctor acoustic bless",
     "c0c519bd0e91a2ed54357d9d1ebef6f5af218a153624cf4f2da911a0ed8f7a09e2ef61af0aca007096df430022f7a2b6fb91661a9589097069720d015e4e982f"),
    ("ff" * 32, "zoo " * 23 + "vote",
     "dd48c104698c30cfe2b6142103248622fb7bb0ff692eebb00089b32d22484e1613912f0a5b694407be899ffd31ed3992c456cdf60f5d4564b8ba3f05a69890ad"),
    ("68a79eaca2324873eacc50cb9c6eca8cc68ea5d936f98787c60c7ebc74e6ce7c",
     "hamster diagram private dutch cause delay private meat slide toddler razor book happy fancy gospel tennis maple dilemma "
     "loan word shrug inflict delay length",
     "64c87cde7e12ecf6704ab95bb1408bef047c22db4cc7491c4271d170a1b213d20b385bc1588d9c7b38f1b39d415665b8a9030c9ec653d75e65f847d8fc1fc440"),
]

# the chain IDs of the known profiles, copied from consensus/core/src/config/genesis.rs (the Rust test checks equality)
CHAINS = {
    "pq-devnet-1": bytes([57, 98, 214, 91, 41, 2, 170, 135, 27, 11, 175, 238, 96, 165, 121, 178, 233, 188, 27, 44, 23, 54,
                          217, 62, 203, 70, 253, 114, 207, 73, 79, 157]),
    "pq-testnet-2": bytes([214, 195, 2, 64, 124, 171, 121, 25, 185, 158, 70, 7, 229, 198, 36, 216, 3, 98, 129, 90, 231, 222,
                           191, 173, 178, 165, 205, 65, 18, 105, 35, 215]),
}
ROOTS = ["00" * 32, "68a79eaca2324873eacc50cb9c6eca8cc68ea5d936f98787c60c7ebc74e6ce7c"]
SLOTS = [0, 1, 2, 3, 1024, SLOT_COUNT - 1]


def words_of(entropy):
    wordlist = WORDLIST.read_text().split()
    assert len(wordlist) == 2048
    checksum = hashlib.sha256(entropy).digest()[0]   # 32 bytes of entropy: 8 checksum bits
    bits = int.from_bytes(entropy + bytes([checksum]), "big")
    return " ".join(wordlist[(bits >> (11 * (23 - i))) & 0x7FF] for i in range(24))


def bip39_seed(words, passphrase=""):
    return hashlib.pbkdf2_hmac("sha512", words.encode(), ("mnemonic" + passphrase).encode(), 2048, 64)


def hkdf(hash_name, salt, ikm, info, length):
    prk = hmac.new(salt, ikm, hash_name).digest()
    out, block, counter = b"", b"", 1
    while len(out) < length:
        block = hmac.new(prk, block + info + bytes([counter]), hash_name).digest()
        out += block
        counter += 1
    return out[:length]


def child_info(chain_id, suite, slot):
    assert len(chain_id) == 32 and 0 <= slot < SLOT_COUNT
    return CHILD_INFO_PREFIX + chain_id + bytes([suite]) + slot.to_bytes(4, "big")


def child_seed(entropy, chain_id, slot):
    return hkdf("sha3_512", ROOT_SALT, bip39_seed(words_of(entropy)), child_info(chain_id, SUITE, slot), 32)


def independent():
    for entropy, words, seed in BIP39_VECTORS:
        assert words_of(bytes.fromhex(entropy)) == words, entropy
        assert bip39_seed(words, "TREZOR").hex() == seed, entropy
    # RFC 5869 defines HKDF for any HMAC hash; the construction is checked with its SHA-256 test case 1 first
    assert hkdf("sha256", bytes(range(13)), b"\x0b" * 22, bytes(range(0xf0, 0xfa)), 42).hex() == \
        "3cb25f25faacd57a90434f64d0362f2a2d2d0a90cf1a5a4c5db02d56ecc4c5bf34007208d5b887185865"
    roots = []
    for entropy in ROOTS:
        e = bytes.fromhex(entropy)
        words = words_of(e)
        root = {"entropy": entropy, "words": words, "bip39_seed_empty_passphrase": bip39_seed(words).hex(), "children": []}
        for chain, chain_id in CHAINS.items():
            for slot in SLOTS:
                info = child_info(chain_id, SUITE, slot)
                root["children"].append({"chain": chain, "slot": slot, "info": info.hex(),
                                         "child_seed": child_seed(e, chain_id, slot).hex()})
        roots.append(root)
    return {
        "bip39_trezor_vectors": [{"entropy": e, "words": w, "seed_trezor": s} for e, w, s in BIP39_VECTORS],
        "chains": {name: cid.hex() for name, cid in CHAINS.items()},
        "roots": roots,
    }


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--write", action="store_true")
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    computed = independent()
    fixture = json.loads(FIXTURE.read_text()) if FIXTURE.exists() else {}
    if args.write:
        fixture.update(computed)
        FIXTURE.write_text(json.dumps(fixture, indent=1) + "\n")
        return 0
    stored = {k: fixture.get(k) for k in computed}
    if stored != computed:
        print("pq_root_wallet_v1.json differs from the independent reference", file=sys.stderr)
        return 1
    print(f"pq_root_wallet_v1: {sum(len(r['children']) for r in computed['roots'])} child seeds and "
          f"{len(BIP39_VECTORS)} BIP39 vectors agree")
    return 0


if __name__ == "__main__":
    sys.exit(main())

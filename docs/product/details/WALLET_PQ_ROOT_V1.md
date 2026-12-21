# PQ root wallet recovery descriptor — derivation version 1 (candidate)

**Status: candidate, not frozen.** Proposed by the [PQ root wallet plan](../execution/PQ_ROOT_WALLET_PLAN.md) (§2.1, A1.4) for review of F1–F3. No wallet command, storage format or address uses it yet. Do not issue a public root address on this version until the review and the A7 range measurements freeze it. A published version is a permanent recovery obligation: later releases must keep deriving it byte for byte.

This descriptor is public, non-secret information. The 24 words do not encode the network, the suite or this version; a user recovering funds needs the words plus the values below and an explicit choice of chain.

| Field | Version 1 value |
|---|---|
| Root | 32 bytes of machine-generated entropy (OS random source of Linux x86_64; generation fails rather than falling back) |
| Words | BIP39 English wordlist, exactly 24 words with the BIP39 checksum. Input: lowercase ASCII words separated by any run of ASCII whitespace; leading/trailing whitespace ignored. Uppercase, non-ASCII characters, other separators and 12-word phrases are refused. |
| BIP39 seed | PBKDF2-HMAC-SHA512, 2,048 rounds, password the canonical phrase (single spaces), salt `mnemonic` (empty passphrase; no passphrase is supported) |
| Child seed | HKDF-SHA3-512 (RFC 5869). Salt: ASCII `Qaspa/WalletPQRoot/v1`. Input key material: the 64-byte BIP39 seed. Info: ASCII `Qaspa/WalletPQChild/v1` ‖ Chain ID (32 bytes) ‖ suite (1 byte) ‖ slot (unsigned 32-bit big-endian). Output: 32 bytes. |
| Child key | ML-DSA-44 key generated from the 32-byte child seed (`PaymentKey::from_seed`), payment suite 1, with the unchanged canonical commitment and hedged signer |
| Chain | The immutable Chain ID of the known profile the user selects (`pq-devnet-1`, `pq-testnet-2`); never a display name, prefix or a peer's claim |
| Namespace | One flat range of slots `0..2047` (2,048 slots). Slots 0, 1 and 2: reusable recovery receive, change and payout. Slots 3–2047: ordinary fresh slots. Recovery derives and scans the whole range; there is no gap rule. |

The fixed salt is a domain separator for high-entropy input, not an entropy contribution. The payment domain is distinct from the legacy delegation/anchor derivation (`kaspa.bip39->mldsa`) and from secp256k1 derivation. A valid phrase from another wallet derives a different, unrelated Qaspa wallet; the same words on another chain derive different children, and an empty result on one chain does not prove an empty wallet.

## Vectors

[`testing/fixtures/pq_root_wallet_v1.json`](../../../testing/fixtures/pq_root_wallet_v1.json), produced by the standard-library reference [`pq_root_wallet_v1.py`](../../../testing/fixtures/pq_root_wallet_v1.py):

- the published 24-word BIP39 vectors (passphrase `TREZOR`) that the reference's BIP39 implementation reproduces, and its HKDF construction checked against RFC 5869 test case 1;
- for two public test roots, both profiles' Chain IDs and slots 0, 1, 2, 3, 1024 and 2047: the exact info bytes and child seeds, computed independently of Rust;
- commitments for slots 0, 3 and 2047, from the pinned ML-DSA dependency. These are implementation agreement, not an independent ML-DSA computation.

The Rust helper (`wallet/keys/src/pq_payment_derivation.rs`) must equal every independent field. The roots in the fixture are public test inputs: never send funds to them.

## Not part of version 1

No optional passphrase, other word counts or languages, secret splitting, xpub or public derivation, account tree, gap discovery, multiple roots or a second namespace. Suite 1 (ML-DSA-44) only: the Mainnet ML-DSA-87 suite will need its own reviewed descriptor and vectors. The final slot range, the recovery-slot policy (plan §2.3) and the storage format remain open until frozen.

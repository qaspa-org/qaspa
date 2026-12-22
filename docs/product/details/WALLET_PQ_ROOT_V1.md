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

## Storage (candidate, root wallet plan A3)

The root lives in the existing encrypted payment inventory, never in a separate file or account. Wallet payload version 4 appends one optional root record to the version-3 inventory. Versions 0–3 stay readable; a version-3 file reads with no root. A binary whose highest readable payload is 3 refuses a version-4 file before reading it, so an upgraded wallet cannot be reopened by an older release, even without a root.

The record holds:
- the 32 bytes of entropy (encrypted with the inventory, never in Debug output);
- the derivation version, Chain ID and suite it is bound to (an inventory with a root but no keys is still bound to that chain);
- the custody coverage: the user confirmed the words and stated where they are kept;
- the mode: `normal`, or `recovery` for any restored or exported copy;
- the next ordinary slot, which never decreases;
- the slot of every retained derived key.

Derived keys stay ordinary payment key records. On every load, import and update before publication, each association must hold one retained key, which must be the key derived for its slot. Recovery slots must have their designated role, and ordinary slots must lie below the counter. Export and import keep the root and switch the copy to `recovery`; the live wallet keeps its own mode and counter. No command creates a root yet (A4).

## Creation, confirmation and issuance (candidate, root wallet plan A4)

1. `pq create <name>` makes an empty wallet as before.
2. `pq root create` gives that wallet a root from fresh OS randomness, only if it holds no key, batch or operation, and prints the 24 words once after the root is saved. An existing random-key wallet is never converted, and a rooted wallet never receives independent random keys.
3. Until `pq root confirm` succeeds, no address exists. `pq root show` re-displays the words, for example after an interrupted creation; once the root is confirmed, the words are never shown again.
4. `pq root confirm <statement>` asks for the 24 words on a hidden prompt and checks that they are this root's. It then records the custody statement. The statement is the user's own declaration, not a proof of storage.

A confirmed normal root derives receive, change and payout keys on demand: each request takes the next ordinary slot (3, 4, …) in the same durable update that reserves it. A retried operation gets its key again, and the configured payout stays stable. Slots 0, 1 and 2 are never handed out as ordinary fresh addresses. When slot 2047 has been issued, new issuance stops and existing keys and funds stay spendable. A recovery-mode root (an imported or exported copy) issues nothing new.

## Recovery and spending after it (candidate, root wallet plans A5 and A6)

- **`pq root restore`** recovers a root from its 24 words, entered on a hidden prompt, into an empty wallet. The root is in recovery mode, and every slot 0–2047 is retained and watched as a non-fresh key: slots 0, 1 and 2 keep their roles, and every other slot gets the role `Recovered`, since its earlier role is unknown. `pq balance` therefore covers the whole range.
- **Importing a root backup** keeps its records and adds the missing slots the same way. An export or import never carries the original wallet's confirmation.
- **`pq root confirm` on a recovery-mode root** is an explicit acknowledgement that every new receive, change and payout reuses the recovery addresses: slot 0 for receive, slot 1 for change, slot 2 for payout. No fresh address is derived again.
- **Change after recovery.** Every payment's change goes to slot 1. A signed transaction whose change is any other key, including another recovered key or the receive key, is refused. Inputs stay reserved per operation, and the intent, fee envelope and original-only retry rules are unchanged.
- **Fresh addresses again.** For those, create a new root and pay yourself.

## Measured envelope (root wallet plan A7)

`root_full_range_resources` runs the full candidate range (2,048 root-derived keys from a words-only recovery) through the real encrypted store. Wallet Stage B records its release-build output as `wallet-evidence/root-measurements.jsonl` (Linux x86_64, with peak RSS). An indicative local release run on macOS arm64, not the supported platform, measured:

| Step | Time |
|---|---|
| Words-only restore (derive and retain 2,048 keys, write) | 0.50 s |
| Small update | 0.14 s |
| Reopen (every key reconstructed and checked against the root) | 0.38 s |
| List all addresses | 0.02 s |
| Export | 0.11 s |
| Import and open | 1.18 s |

The encrypted wallet and its export were 225,723 bytes. The one-call node scan of 2,048 addresses stays within the #90 envelope; a funded scan of a restored root is part of A9. These numbers bound this candidate range only: a different range needs its own run before it is frozen (F3).

## Not part of version 1

No optional passphrase, other word counts or languages, secret splitting, xpub or public derivation, account tree, gap discovery, multiple roots or a second namespace. Suite 1 (ML-DSA-44) only: the Mainnet ML-DSA-87 suite will need its own reviewed descriptor and vectors. The final slot range, the recovery-slot policy (plan §2.3) and the storage format remain open until frozen.

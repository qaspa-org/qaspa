# PQ root wallet recovery descriptor — derivation version 1

**Status: frozen for Testnet on 25 December 2026 (F1, F2, F3 and F5); not selected for Mainnet.** Proposed by the [PQ root wallet plan](../execution/PQ_ROOT_WALLET_PLAN.md) (§2.1, A1.4). The wallet commands and storage below implement it on `pq-devnet-1`. Since 27 December 2026 `pq-testnet-2` uses ML-DSA-87, which this version does not derive, so the wallet refuses a root there and uses covered random-key batches. The `pq-testnet-2` vectors belong to its retired ML-DSA-44 instance. The [freeze status](#freeze-status-f1f8) lists what is still open. Mainnet gets its own decision together with ML-DSA-87. A published version is a permanent recovery obligation: later releases must keep deriving it byte for byte.

This descriptor is public, non-secret information. The 24 words do not encode the network, the suite or this version; a user recovering funds needs the words plus the values below and an explicit choice of chain.

| Field | Version 1 value |
|---|---|
| Root | 32 bytes of machine-generated entropy (OS random source of Linux x86_64; generation fails rather than falling back) |
| Words | BIP39 English wordlist, exactly 24 words with the BIP39 checksum. Input: lowercase ASCII words separated by any run of ASCII whitespace; leading/trailing whitespace ignored. Uppercase, non-ASCII characters, other separators and 12-word phrases are refused. |
| BIP39 seed | PBKDF2-HMAC-SHA512, 2,048 rounds, password the canonical phrase (single spaces), salt `mnemonic` (empty passphrase; no passphrase is supported) |
| Child seed | HKDF-SHA3-512 (RFC 5869). Salt: ASCII `Qaspa/WalletPQRoot/v1`. Input key material: the 64-byte BIP39 seed. Info: ASCII `Qaspa/WalletPQChild/v1` ‖ Chain ID (32 bytes) ‖ suite (1 byte) ‖ slot (unsigned 32-bit big-endian). Output: 32 bytes. |
| Child key | ML-DSA-44 key generated from the 32-byte child seed (`PaymentKey::from_seed`), payment suite 1, with the unchanged canonical commitment and hedged signer |
| Chain | The immutable Chain ID of the known profile the user selects (`pq-devnet-1`); never a display name, prefix or a peer's claim |
| Namespace | One flat range of slots `0..2047` (2,048 slots). Slots 0, 1 and 2: reusable recovery receive, change and payout. Slots 3–2047: ordinary fresh slots. Recovery derives and scans the whole range; there is no gap rule. |

The fixed salt is a domain separator for high-entropy input, not an entropy contribution. The payment domain is distinct from the legacy delegation/anchor derivation (`kaspa.bip39->mldsa`) and from secp256k1 derivation. A valid phrase from another wallet derives a different, unrelated Qaspa wallet; the same words on another chain derive different children, and an empty result on one chain does not prove an empty wallet.

## Vectors

[`testing/fixtures/pq_root_wallet_v1.json`](../../../testing/fixtures/pq_root_wallet_v1.json), produced by the standard-library reference [`pq_root_wallet_v1.py`](../../../testing/fixtures/pq_root_wallet_v1.py):

- the published 24-word BIP39 vectors (passphrase `TREZOR`) that the reference's BIP39 implementation reproduces, and its HKDF construction checked against RFC 5869 test case 1;
- for two public test roots, both profiles' Chain IDs and slots 0, 1, 2, 3, 1024 and 2047: the exact info bytes and child seeds, computed independently of Rust;
- commitments for slots 0, 3 and 2047, from the pinned ML-DSA dependency. These are implementation agreement, not an independent ML-DSA computation.

The Rust helper (`wallet/keys/src/pq_payment_derivation.rs`) must equal every independent field. The roots in the fixture are public test inputs: never send funds to them.

## Storage (candidate, root wallet plan A3)

The root lives in the existing encrypted payment inventory, never in a separate file or account. Wallet payload version 4 appends one optional root record to the version-3 inventory; version 5 appends the bounded source address to each operation record. Versions 0–4 stay readable; a version-3 or version-4 file reads with no operation source. A binary whose highest readable payload is 4 refuses a version-5 file before reading it, so an upgraded wallet cannot be reopened by an older release.

The record holds:
- the 32 bytes of entropy (encrypted with the inventory, never in Debug output);
- the derivation version, Chain ID and suite it is bound to (an inventory with a root but no keys is still bound to that chain);
- the custody coverage: the user confirmed the words and stated where they are kept;
- the mode: `normal`, or `recovery` for any restored or exported copy;
- the next ordinary slot, which never decreases;
- the slot of every retained derived key.

Derived keys stay ordinary payment key records. On every load, import and update before publication, each association must hold one retained key, which must be the key derived for its slot. Recovery slots must have their designated role, and ordinary slots must lie below the counter. Export and import keep the root and switch the copy to `recovery`; the live wallet keeps its own mode and counter.

## Creation, confirmation and issuance (candidate, root wallet plan A4)

1. `pq create <name>` makes an empty wallet as before.
2. `pq root create` gives that wallet a root from fresh OS randomness, only if it holds no key, batch or operation, and prints the 24 words once after the root is saved. An existing random-key wallet is never converted, and a rooted wallet never receives independent random keys.
3. Until `pq root confirm` succeeds, no address exists. `pq root show` re-displays the words, for example after an interrupted creation; once the root is confirmed, the words are never shown again.
4. `pq root confirm <statement>` asks for the 24 words on a hidden prompt and checks that they are this root's. It then records the custody statement. The statement is the user's own declaration, not a proof of storage.

A confirmed normal root derives receive, change and payout keys on demand: each request takes the next ordinary slot (3, 4, …) in the same durable update that reserves it. A retried operation gets its key again, and the configured payout stays stable. Slots 0, 1 and 2 are never handed out as ordinary fresh addresses. When slot 2047 has been issued, new issuance stops and existing keys and funds stay spendable; `pq root confirm` then moves the root to recovery mode for good, after a warning about address reuse, and keeps its keys and operations. A recovery-mode root (an imported or exported copy) issues nothing new.

## Recovery and spending after it (candidate, root wallet plans A5 and A6)

- **`pq root restore`** recovers a root from its 24 words, entered on a hidden prompt, into an empty wallet. The root is in recovery mode, and every slot 0–2047 is retained and watched as a non-fresh key: slots 0, 1 and 2 keep their roles, and every other slot gets the role `Recovered`, since its earlier role is unknown. `pq balance` therefore covers the whole range.
- **Importing a root backup** keeps its records and adds the missing slots the same way. An export carries the whole range, and an older copy without it is completed when it is opened. An export or import never carries the original wallet's confirmation.
- **Before the acknowledgement** below, `pq send` and `pq send-all` are refused; the balance is available.
- **`pq root confirm` on a recovery-mode root** is an explicit acknowledgement that every new receive, change and payout reuses the recovery addresses: slot 0 for receive, slot 1 for change, slot 2 for payout. A payout configured earlier stays owned and watched but is not handed out again. No fresh address is derived again.
- **Change after recovery.** Every payment's change goes to slot 1. A signed transaction whose change is any other key, including another recovered key or the receive key, is refused. Inputs stay reserved per operation, and the intent, fee envelope and original-only retry rules are unchanged.
- **Fresh addresses again.** For those, create a new root and pay yourself.

## Measured envelope (root wallet plan A7)

`root_full_range_resources` runs the full candidate range (2,048 root-derived keys from a words-only recovery) through the real encrypted store. Wallet Stage B records its release-build output as `wallet-evidence/root-measurements.jsonl` (Linux x86_64, with peak RSS). The run on `19aa6981` (Actions run 50946679955, 22 December 2026; a shared CI runner, one sample) measured:

| Step | Time |
|---|---|
| Words-only restore (derive and retain 2,048 keys, write) | 0.46 s |
| Small update | 0.10 s |
| Reopen (every key reconstructed and checked against the root) | 0.40 s |
| List all addresses | 0.02 s |
| Export | 0.09 s |
| Import and open | 0.88 s |

The encrypted wallet and its export were 225,723 bytes; peak RSS of the whole test process was 392 MiB. The one-call node scan of 2,048 addresses stays within the #90 envelope, and the A9 E2E compares a restored root's funded balance with the node's. These numbers bound this candidate range only: a different range needs its own run before it is frozen (F3).

## Freeze status (F1–F8)

Items of [plan §8.3](../execution/PQ_ROOT_WALLET_PLAN.md#83-decisions-to-freeze-before-the-first-public-root-address), evidence as of 25 December 2026 (master `20ba1d02` and the root E2E of this revision). "Frozen for Testnet" records the owners' decision of 25 December 2026. It does not cover Mainnet.

| Item | Status | Evidence | Still open |
|---|---|---|---|
| F1 — words and entropy | Frozen for Testnet | Published BIP39 vectors; count, checksum, case and separator refusals without secret output; generation fails closed | Mainnet decision |
| F2 — KDF and encoding | Frozen for Testnet | Child seeds equal the independent standard-library reference for both profiles and slots 0, 1, 2, 3, 1024, 2047; contexts and slots separate; refusal before derivation | Mainnet decision |
| F3 — range and slots | Frozen for Testnet: 2,048 slots | The measurements above; restored funds at slots 1024 and 2047 found and matched to the node | The Mainnet range. One new address per payment change and per receive uses 2,045 ordinary slots in about 205 days at ten a day, about 5.6 years at one a day; afterwards addresses are reused. 8,192 slots were not measured. |
| F4 — restore and reuse | Partly evidenced | E2E on a real node: words-only recovery, refusal before the acknowledgement, two payments with change to slot 1, late funds, an older export; a reward refused before maturity and spent after it; a reorg that removed rewards and a payment of the recovered wallet, with the same balance found again from the words | UX review |
| F5 — storage | Frozen for Testnet | Payload 4 round trips, export, import, rekey and in-place opening of a copy; versions 0–3 stay readable. Every consumer takes the versions from `WalletStorage::format`. In the root E2E the actual older CLI (built from `2f46444e`, newest readable payload 3) refuses a root wallet and its backup without writing, and this CLI opens a wallet and a backup written by that older CLI with the same keys and funds | Mainnet decision |
| F6 — operation limit | Open | Journal sizes measured to 2,048 records (about 48 MB) | The continuation at the limit (RQ-15), which a root does not solve |
| F7 — Mainnet chain and suite | Open | None: this version covers ML-DSA-44 only | Mainnet Chain ID and ML-DSA-87, with their own descriptor and vectors |
| F8 — platform and packaged tool | Partly evidenced | The wallet format report and the release bundle state the root version and slot count | Root recovery with the CLI installed from a verified release bundle |

The Mainnet range is decided separately, because the ML-DSA-87 descriptor sets its own. A frozen range is permanent: a later version may add to it, never shrink it.

## Not part of version 1

No optional passphrase, other word counts or languages, secret splitting, xpub or public derivation, account tree, gap discovery, multiple roots or a second namespace. Suite 1 (ML-DSA-44) only: the Mainnet ML-DSA-87 suite will need its own reviewed descriptor and vectors. The Mainnet slot range and the recovery-slot policy (plan §2.3) remain open.

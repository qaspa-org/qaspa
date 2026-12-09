# Deferred Stage A proposal: PQ one-time receive invoices and receiver unlinkability

> **Disposition — 9 December 2026: historical research only.** The current [Stage B-first MVP](../product/QASPA_MVP.md) and [Stage A phase plan](../product/phases/PHASE_4_PRIVATE_RECEIVE.md) are authoritative. The older Genesis-v1 recommendation, proposed script class/opcode, policy changes, and historical audit claims below are not approved implementation instructions. The original VM PoC remains preserved at the [pinned research source](https://github.com/qaspa-org/qaspa/blob/a08099973ccd7e07c2ea2bea8d0b37e420013d01/crypto/txscript/src/mldsa_hash_tests.rs); it is not deployed, relay-qualified, or part of Stage B. No production code, policy or CI is added by this documentation delivery. First A must use unchanged released B binaries and the same payment contract; if incompatible, revise the proposal, not B.

> **Current plan reconciliation — 7 December 2026 (supersedes the release ordering and wire candidate in this historical draft):** The accepted Qaspa MVP launches **Stage B transparent PQ payments first**, with **Stage A optional one-time private invoices later on the same chain**, using unchanged released B node/consensus/relay rules. [Current authoritative product scope](https://github.com/qaspa-org/qaspa/blob/master/docs/product/QASPA_MVP.md); [branch-local decision criticality and handoff matrix on Core](https://github.com/qaspa-org/qaspa/blob/mvp/core/docs/product/research/MVP_DECISION_IMPACT_AND_HANDOFFS_2026-12-07.md). Core [PR #33](https://github.com/qaspa-org/qaspa/pull/33) currently implements a **candidate native ScriptPublicKey version 1 / 32-byte commitment** for common B money; this document's **37-byte script-v0/new-opcode and 'in Genesis' invoice descriptions are historical alternatives, not approved B bytes**. Preserve useful PoC and threat research, and reconcile this draft through its own owner before using it as an A protocol specification. No automatic Core rewrite, new R&D merge gate or release approval is implied.

**Status:** Deferred historical proposal; not an implementation assignment, not frozen or audited.  
**Owner-accepted product direction (2026-12-04):** option A — PQ receiver unlinkability with transparent amounts, using a fresh private one-time invoice per payment in Genesis v1. Reusable/static payment codes are deferred and may be added later only after separate key-privacy/recovery research. This acceptance does not freeze the detailed consensus, cryptographic or network-identity choices below.  
**Canonical repository:** `qaspa-org/qaspa`.  
**Reviewed baseline:** `master` at monorepo commit `d32b0316c63b20b87f9bd3341f498c777317cc72`, plus restored ecosystem source.  
**Scope:** Rust address/script/consensus/wallet/CLI, Explorer, Go API, Python indexer, socket, mining pool, faucet and E2E.

---

## 0. Executive decision

### Recommended Genesis v1

Use a **one-time ML-DSA key-hash invoice implemented as a compact standard script template**.

For each invoice:
1. Recipient generates a fresh ML-DSA keypair.
2. Wallet computes a 32-byte BLAKE2b-256 hash of the canonical ML-DSA-44 public-key encoding.
3. Wallet exports a versioned, network-specific invoice/address containing only that 32-byte hash and optional payment metadata.
4. Payer creates a compact output script that checks the revealed public key hashes to the committed value and then verifies an ML-DSA signature.
5. The public key is revealed only when the output is spent.

**Do not put ML-KEM ciphertext in each interactive invoice.** The payer already receives the exact one-time invoice and no encrypted discovery note needs to be delivered. ML-KEM solves a different problem: non-interactive recipient discovery for a reusable/static payment code. That is explicitly out of Genesis v1.

### Important source-level finding

The current Qaspa script engine already implements:
- `OP_DUP`;
- `OP_BLAKE2B` (BLAKE2b with 32-byte output);
- `OP_DATA32`;
- `OP_EQUALVERIFY`;
- `OP_CHECKSIGMLDSA`.

The current `OP_CHECKSIGMLDSA` path verifies ML-DSA-44 (public key 1,312 bytes; signature 2,420 bytes). `MAX_SCRIPT_ELEMENT_SIZE` is 2,500 bytes, so the ML-DSA-44 signature plus one sighash-type byte (2,421 bytes) fits. The existing ML-DSA-65 and ML-DSA-87 sizes do not fit this limit and are not currently enabled by the consensus opcode path.

The current VM PoC exercises the existing `OP_CHECKSIGMLDSA` opcode with its legacy empty-context/generic-sighash semantics. That is **not** the final Genesis spend contract. The target compact output keeps ScriptPublicKey version 0 but uses a new one-byte context-aware opcode (candidate name `OP_CHECKSIGMLDSA_QASPA_V1`) so the final script enforces the fixed FIPS 204 context and Qaspa chain-bound signing hash:

```
OP_DUP
OP_BLAKE2B
OP_DATA32 <32-byte key_hash>
OP_EQUALVERIFY
OP_CHECKSIGMLDSA_QASPA_V1
```

Exact bytes:
- `OP_DUP`: 1 byte
- `OP_BLAKE2B`: 1 byte
- `OP_DATA32`: 1 byte
- key hash: 32 bytes
- `OP_EQUALVERIFY`: 1 byte
- `OP_CHECKSIGMLDSA_QASPA_V1` (candidate new opcode): 1 byte

**Total: 37 bytes.** This is below the current 150-byte coinbase miner-script limit. It avoids the 1,316-byte direct ML-DSA public-key output and avoids a new ScriptPublicKey consensus version.

This is a source-grounded design candidate. A test-only VM proof-of-concept has now been added in `crypto/txscript/src/mldsa_hash_tests.rs` for the exact 37-byte script, valid ML-DSA spend and wrong-public-key rejection. It is not yet CI-qualified and does not implement the production address version, wallet signer, mempool policy, coinbase flow or multi-node E2E. Those remain required before the design is considered qualified.

### Proposed address type

Add a distinct address version, tentatively `PubKeyMLDSAHash` (free address version byte `3` in the current enum), with a 32-byte payload. It maps to the standard script version 0 and the 37-byte script above.

Do **not** reuse generic `ScriptHash` (address version 8): its semantics commit to arbitrary redeem scripts and do not enforce PQ-only spending. Do **not** reuse `PubKeyMLDSA` (version 2): that currently embeds the full 1,312-byte public key in a 1,316-byte script.

The new address type is an address/API type, not a new ScriptPublicKey version. Script version remains 0, and the script itself enforces both key-hash matching and ML-DSA authorization.

---

## 1. Product guarantee and threat model

### 1.1 What v1 provides

For each payment, the recipient uses a fresh one-time ML-DSA keypair. The on-chain output contains only a hash of that one-time public key, not the public key itself or a persistent wallet identifier.

A chain-only observer can see:
- a recognizable Qaspa PQ key-hash output;
- its amount;
- transaction inputs and outputs;
- block/time metadata;
- the later spend and, at that time, the revealed public key.

The observer cannot derive the high-entropy ML-DSA public key from its 32-byte hash under the assumed BLAKE2b-256 preimage resistance, and therefore cannot directly map separate fresh invoices to a stable recipient identity.

This is **receiver unlinkability against chain-only observers**, assuming:
- each invoice uses a fresh independently generated ML-DSA keypair;
- invoices are delivered privately and are not published with an identifying owner;
- wallet/pool/service metadata does not reveal the invoice-to-owner mapping;
- wallet software does not reuse keys.

### 1.2 What v1 does not hide

- The payer knows which invoice it pays.
- If an invoice is published publicly (website, donation page, social media), the resulting output can be associated with that public identity.
- Amounts are transparent.
- Sender inputs, transaction graph, timing and block inclusion are public.
- When spent, the public key is revealed and the spend is linked to the previous UTXO. This does not by itself reveal a real-world identity, but later transactions can create graph correlations. If a wallet co-spends multiple one-time invoice outputs in one transaction, the common-input heuristic can directly cluster those outputs; receiver unlinkability is therefore not a guarantee against spend-time wallet clustering.
- IP address, peer propagation, wallet fingerprinting and RPC query metadata are not hidden.
- Pool worker identity and payout metadata are not hidden.
- A compromised wallet, endpoint, invoice transport or backup can reveal ownership.
- Reusing the same invoice key links all outputs paid to it.

Correct product wording: **“post-quantum one-time receive invoices with receiver unlinkability and transparent amounts.”** Do not call this full anonymity, untraceability, confidential transactions or network privacy.

### 1.3 Adversaries

Consider passive chain analysts, future quantum-capable analysts, malicious payers, compromised RPC/indexer/explorer/pool operators, malformed transaction senders, wallet-backup thieves and attackers attempting to exploit invoice reuse or scanning metadata.

The payer is not hidden from itself. The scheme does not provide sender anonymity.

---

## 2. Exact v1 cryptographic construction

### 2.1 ML-DSA suite

### Dependency qualification — critical PQ security requirement

The inspected workspace manifest declares `ml-dsa = "0.1.0-rc.2"`, while the current `Cargo.lock` resolves `ml-dsa 0.1.0-rc.7`. This distinction matters:
- RustCrypto advisory [GHSA-hcp2-x6j4-29j7](https://github.com/RustCrypto/signatures/security/advisories/GHSA-hcp2-x6j4-29j7) reports a timing side-channel in versions through `0.1.0-rc.2`, fixed in `rc.3`.
- [GHSA-5x2r-hc65-25f9 / CVE-2026-24850](https://github.com/RustCrypto/signatures/security/advisories/GHSA-5x2r-hc65-25f9) reports repeated ML-DSA hint indices accepted by versions through `rc.3`, fixed in `rc.4`.
- [GHSA-h37v-hp6w-2pp8](https://github.com/RustCrypto/signatures/security/advisories/GHSA-h37v-hp6w-2pp8) reports an off-by-two `UseHint` edge case through `rc.4`, fixed in `rc.5`.

The currently locked `rc.7` is above those fixed-version boundaries, so these three published advisories do **not** establish that the currently locked build is vulnerable. However, the workspace manifest still advertises the stale `rc.2` prerelease constraint, and the lockfile's `rc.7` resolution is not the same as adopting the stable release line.

As of this review, RustCrypto `ml-dsa 0.1.2` is available and implements final FIPS 204, but its own documentation explicitly says it has **never been independently audited**. Its API has moved to generic `SigningKey<MlDsa44>` / `VerifyingKey<MlDsa44>` types; Qaspa's current wrapper uses the older `generate_keypair`, `try_sign`, `MlDsaLevel`, `PublicKey` and `SecretKey` API. The workspace also pins `signature = 3.0.0-rc.5` (lock resolves rc10); the stable crate depends on stable `signature 3`, so the workspace signature trait version/imports must be migrated in tandem to avoid duplicate incompatible trait versions. Qaspa's current workspace MSRV is Rust 1.88, while the stable crate requires Rust 1.87, so the declared MSRV is not itself a blocker. Do not bump the version string blindly.

Before Genesis:
1. Migrate the wrapper to a stable release (currently 0.1.2 or later) in a dedicated PR, or document a reviewed reason to retain the patched rc7 implementation.
2. Pin the exact stable crate and lockfile; do not leave a prerelease manifest constraint.
3. Preserve the FIPS 204 known-answer vectors for all supported levels and add Wycheproof valid/invalid ML-DSA verification vectors, including repeated-hint rejection and edge-case `UseHint` coverage.
4. Run the test vectors against both signing and consensus verification paths.
5. Obtain independent cryptographic implementation review/audit; a successful Rust CI build is not an audit.
6. **Upstream and wrapper zeroization — partially implemented in this PR.** The workspace now enables the upstream `ml-dsa/zeroize` feature, and a compile-time test asserts that `SigningKey` implements `ZeroizeOnDrop` and `ExpandedSigningKey` implements `Zeroize` for ML-DSA-44/65/87. Qaspa also wraps the RNG seed, copied key-generation seed and master-KDF output in `zeroize::Zeroizing`, and explicitly wipes the expanded secret-key encoding after copying it into the wrapper. This proves the expected traits are available and that the explicit temporary buffers are guarded; it is not a formal audit of every internal allocation or compiler-generated copy.
7. **Use hedged ML-DSA signing, not the current deterministic wrapper path.** Source inspection of `crypto/mldsa/src/sign.rs` shows that `try_sign` calls `signature::Signer::sign` on `SigningKey`. RustCrypto documents this trait implementation as the optional deterministic ML-DSA variant with empty context; Qaspa's own `test_signature_deterministic` explicitly locks in identical signatures for repeated signing of the same message. FIPS 204 specifies hedged signing as the default and permits deterministic signing only as an optional variant; RFC 9882 says deterministic signing SHOULD NOT be used where side-channel or fault attacks are a concern. For transaction spends, implement fresh-randomness hedged signing (e.g. the stable crate's `ExpandedSigningKey::sign_randomized` / `RandomizedSigner` path with a fallible CSPRNG) and propagate RNG failure; do not silently fall back to deterministic signing. Add tests that two signatures for the same message/key differ and both verify, plus RNG-failure handling. Consensus verification remains compatible with both variants.
8. **Bind the ML-DSA context and chain domain.** FIPS 204 supports an application context of up to 255 bytes. The current Qaspa `try_sign` and `verify` wrappers expose no context parameter and therefore use the empty context. The new protocol should define a fixed versioned context (e.g. `QASPA-TX-MLDSA-V1`) and use the corresponding context-aware signing and verification APIs in wallet and consensus. Keep the immutable chain ID in the canonical transaction-signing message as a separate replay-protection field; the context string is not a replacement for chain-ID binding. Add wrong-context and cross-chain replay vectors. If the selected stable library/API cannot provide the same context-aware behavior in all consensus targets, do not enable a partial implementation.

This is a dependency and assurance gate for every ML-DSA spend, not a feature specific to the new invoice script.

Current consensus code supports ML-DSA-44 / Level 2 in `OP_CHECKSIGMLDSA`:
- public key: 1,312 bytes;
- private key: 2,560 bytes;
- signature: 2,420 bytes.

The crate has wrappers for ML-DSA-44, -65 and -87, but the current consensus opcode hardcodes Level 2 and exact lengths. Do not mistake library-level support for consensus-level support.

**Proposed Genesis v1 suite:** ML-DSA-44, NIST security category 2, because it is the only suite currently implemented in the consensus path and fits the existing 2,500-byte script element limit with the sighash byte. This is a recommendation pending the owner decision in Section 15 and independent cryptographic review.

NIST FIPS 204 currently lists an errata/potential-updates spreadsheet (planning note 2026-07-31). Review the current errata and the exact RustCrypto `ml-dsa` crate version before freezing the mainnet suite. Do not implement custom lattice arithmetic.

NIST's October 2026 transition report (NIST IR 8547) lists ML-DSA-44 as Category 2 / 128-bit classical strength, ML-DSA-65 as Category 3 / 192-bit, and ML-DSA-87 as Category 5 / 256-bit. It explicitly notes that ML-DSA-44 falls to Category 1 when the approved random bit generator provides less than 192 bits of security strength. Therefore the v1 decision is not just "use Level 2": FIPS 204 requires an approved RBG with at least 128-bit security strength for ML-DSA-44 and recommends at least 192 bits. NIST IR 8547 clarifies that if the approved RBG provides less than 192 bits, the ML-DSA-44 security category is reduced from 2 to 1. If Qaspa's target claim is Category 2, require and document an approved RBG with at least 192-bit security strength; if a platform can establish only 128–191 bits, it must not silently retain the Category 2 claim. Below 128 bits or with an unapproved/unqualified source, fail key generation closed. See [NIST FIPS 204 §3.6.1](https://doi.org/10.6028/NIST.FIPS.204) and [NIST IR 8547 Table 3 note 2](https://doi.org/10.6028/NIST.IR.8547). Record the RBG construction, entropy source and platform qualification; do not infer RBG security strength merely from a 32-byte seed buffer or the operating-system API name. The currently inspected Qaspa implementation calls `getrandom::getrandom` from the Rust `getrandom` crate; that API call alone does not prove use of an SP 800-90A/B/C-approved RBG, FIPS validation, or a 192-bit security-strength claim. No such platform qualification is currently demonstrated in this repository. The FIPS 204 errata remain potential updates, not an amended final standard; track them explicitly during dependency and cryptographic review.

The repository's own [`crypto/mldsa/src/params.rs`](https://github.com/qaspa-org/qaspa/blob/d32b0316c63b20b87f9bd3341f498c777317cc72/crypto/mldsa/src/params.rs) records the exact parameter sizes:

| Suite | NIST category | Public key | Signature | Key-hash signature-script size (incl. sighash + push prefixes) | Current 2,500-byte element cap | Rough max PQ inputs at current transient cap |
|---|---:|---:|---:|---:|---|---:|
| ML-DSA-44 | 2 | 1,312 B | 2,420 B | 3,739 B | Fits both elements | 6 |
| ML-DSA-65 | 3 | 1,952 B | 3,309 B | 5,268 B | Signature element does not fit | 4 |
| ML-DSA-87 | 5 | 2,592 B | 4,627 B | 7,226 B | Both elements exceed cap | 3 |

For Level 3, the per-element limit must be raised to at least 3,310 bytes and the standard scriptSig cap to at least 5,268 bytes. For Level 5, those minimums become 4,628 bytes and 7,226 bytes. Both still fit the 10,000-byte script limits, but require broader consensus/mempool policy changes and increase per-input transient mass.

**Hash/suite consistency also needs review:** the proposed invoice commitment currently uses BLAKE2b-256 (32-byte digest). A generic quantum preimage search is subject to Grover's quadratic speedup, giving an idealized query-complexity estimate around 128 bits; this is not interchangeable with a NIST ML-DSA security-category label. The required attack is specifically a second-preimage/substitution attack against a fixed committed hash, not merely arbitrary collision search. NIST's security categories use defined reference attack costs (e.g. AES key search and SHA-256 collision search), so do not claim that a BLAKE2b-256 commitment is automatically "Category 2" or that the overall invoice scheme has exactly the same security as ML-DSA-44. The 32-byte commitment is a candidate that needs independent quantum second-preimage analysis and a clear minimum-security target. A longer digest (e.g. BLAKE2b-512) may be appropriate for higher-security suites, requiring a new opcode/output template even though a 69-byte script would still fit the 150-byte coinbase limit. Do not freeze the digest length or claim Level 3/5 end-to-end security without that analysis.

### 2.2 Key generation and key lifecycle

For each invoice:
1. Generate a fresh ML-DSA-44 keypair using the system CSPRNG.
2. Validate the generated public/private key pair through the pinned ML-DSA implementation.
3. Compute the public-key hash using the exact formula below.
4. Persist the private key encrypted in the wallet before displaying/exporting the invoice.
5. Store invoice ID, address version, network, suite ID, key hash and lifecycle state.
6. Never reuse the keypair for another invoice, recipient or mining payout.

The current ML-DSA key generation API obtains a 32-byte seed using `getrandom` and derives a keypair. Wallet backup must preserve sufficient seed/private-key material to restore all outstanding and historical unspent invoice keys. Do not assume the existing ML-DSA master account automatically backs up every independently generated invoice key; implement and test that relationship explicitly.

**Additional source-level keygen finding:** `crypto/mldsa/src/keypair.rs::try_generate_keypair` previously initialized a stack `[u8; 32]`, called `getrandom::getrandom(&mut seed)?`, and only then explicitly called `seed.zeroize()`. If the RNG call returned an error after partially modifying the buffer, the early-return path skipped that explicit wipe. **PR #19 now wraps the OS entropy seed, the copied seed inside `keypair_from_seed_bytes`, and the HKDF-derived seed inside `derive_keypair_from_seed` in `zeroize::Zeroizing`**, so partial RNG/HKDF output and temporary seed material are wiped on errors, normal return and unwinding.

**PR #19 now also enables the upstream `ml-dsa/zeroize` feature** on the workspace dependency. The lockfile resolves `ml-dsa 0.1.0-rc.7`; its published feature graph propagates zeroization to `hybrid-array` and `module-lattice`, and the crate's `SigningKey` implements `Drop`/`ZeroizeOnDrop` under that feature. A compile-time regression test now asserts `Zeroize` for all three `ExpandedSigningKey` types and `ZeroizeOnDrop` for all three parameter-set `SigningKey` types, so the feature cannot silently disappear. PR #19 now copies the expanded secret bytes into the wrapper's zeroizing `SecretKey` and explicitly zeroizes the temporary expanded-key array. **Upstream KeyPair seed gap and Qaspa mitigation:** the exact pinned RustCrypto `ml-dsa 0.1.0-rc.7` source defines a separate `KeyPair` struct with a raw 32-byte `seed` field and no `Drop`/`ZeroizeOnDrop` implementation ([rc.7 source](https://docs.rs/ml-dsa/0.1.0-rc.7/src/ml_dsa/lib.rs.html), `KeyPair` fields around source lines 187–197). Its nested `SigningKey` zeroizes internal expanded fields when the `zeroize` feature is enabled, but that does not wipe the outer `KeyPair.seed`. **PR #19 avoids this upstream wrapper:** `keypair_from_seed_bytes` constructs `SigningKey::<MlDsa44/65/87>::from_seed` directly and derives the verifying key from that signing key. It keeps both the original 32-byte input and the converted `ml_dsa::Seed` stack value inside `Zeroizing` guards, copies the expanded secret encoding into the wrapper, then explicitly zeroizes that temporary encoding. The workspace enables `ml-dsa/zeroize`; compile-time regression tests assert `Zeroize` for `ml_dsa::Seed` and all three `ExpandedSigningKey` types, plus `ZeroizeOnDrop` for all three `SigningKey` types. This removes the extra unzeroized `KeyPair.seed` copy from Qaspa's generation path. It is not a formal proof against every compiler-generated stack copy or a substitute for independent audit. Existing deterministic known-answer tests in `crypto/mldsa/src/master.rs` must continue to pass to prove the public/secret encodings remain unchanged. This is targeted hardening, not an independent audit.

**Clone hardening — implemented in this PR:** manual `Clone` was removed from `MlDsaKeypair`, `MasterSeed` and the wallet-level ML-DSA keypair wrapper. The one test that needed an independent seed copy now constructs it explicitly from bytes. This avoids silent duplication through the public Clone trait, but callers can still explicitly copy raw secret bytes. `SecretKey` and `MasterSeed` still support generic Serde serialization; wallet persistence must therefore use authenticated encryption and must never serialize plaintext secret material. `MasterSeed::into_bytes()` returns raw secret bytes that the caller must immediately place in a zeroizing owner or wipe. Full-workspace CI and independent cryptographic review remain required.

### 2.3 Key-hash formula

Candidate v1 formula:

```
key_hash = BLAKE2b-256(canonical_ML_DSA_44_public_key_bytes)
```

Requirements:
- exactly 32 bytes;
- canonical FIPS 204 encoded public key;
- no hex/string serialization before hashing;
- no variable-length ambiguous concatenation;
- suite and output type are fixed by the address version and the script template;
- the invoice network is bound by the Qaspa network prefix/NetworkId and the unique network genesis configuration;
- the spend signature commits to the previous output script through the existing transaction sighash construction.

The script's `OP_BLAKE2B` performs BLAKE2b with 32-byte output on the public key, then compares it to the 32-byte constant. Do not silently replace this with SHA-256, a truncated digest, or a different BLAKE2b parameterization.

A separate domain prefix inside the key hash is not included in v1 because the existing opcode hashes only the public-key stack element. The address version, fixed script template and sighash commitment provide protocol context. If a cryptographic reviewer requires an explicit hash-domain prefix, that requires either a reviewed new opcode/script construction or a different script sequence; do not pretend it can be inserted without changing the executable template.

### 2.4 Output script

ScriptPublicKey version: **0**.

Script bytes:

```
OP_DUP OP_BLAKE2B OP_DATA32 <key_hash[32]> OP_EQUALVERIFY OP_CHECKSIGMLDSA_QASPA_V1
```

Semantics:
1. The signature script pushes the ML-DSA signature element first and the ML-DSA public key second.
2. `OP_DUP` duplicates the public key.
3. `OP_BLAKE2B` hashes the duplicate to 32 bytes.
4. `OP_DATA32 <key_hash>` pushes the committed hash.
5. `OP_EQUALVERIFY` requires equality and removes the compared values.
6. `OP_CHECKSIGMLDSA_QASPA_V1` verifies the signature using the remaining public key, the fixed ML-DSA context and the Qaspa chain-bound sighash.

The current stack implementation's `pop_raw` returns the final N stack elements in their existing bottom-to-top order, and `OP_CHECKSIGMLDSA` destructures those as `[sig, key]`. Thus the intended signature-script push order is **signature first, public key second**. The stack trace is:

```text
[sig, pubkey]
OP_DUP             -> [sig, pubkey, pubkey]
OP_BLAKE2B         -> [sig, pubkey, hash(pubkey)]
OP_DATA32 key_hash -> [sig, pubkey, hash(pubkey), key_hash]
OP_EQUALVERIFY     -> [sig, pubkey]
OP_CHECKSIGMLDSA_QASPA_V1 -> pop [sig, pubkey], verify with Qaspa context/domain
```

This order is source-verified from [`data_stack.rs`](https://github.com/qaspa-org/qaspa/blob/d32b0316c63b20b87f9bd3341f498c777317cc72/crypto/txscript/src/data_stack.rs) and [`opcodes/mod.rs`](https://github.com/qaspa-org/qaspa/blob/d32b0316c63b20b87f9bd3341f498c777317cc72/crypto/txscript/src/opcodes/mod.rs), but still must be locked by a unit test and a transaction-level integration test.

Output script size: **37 bytes**. Transaction output value remains transparent.

### 2.5 Spend signature script

The input signature script is push-only and contains:
1. ML-DSA-44 signature plus one sighash-type byte: 2,421 bytes;
2. ML-DSA-44 public key: 1,312 bytes.

Use canonical minimal push encodings. Approximate signature-script serialized size is 3,739 bytes including push prefixes. Each individual pushed element fits the current `MAX_SCRIPT_ELEMENT_SIZE = 2,500`; the complete script fits the current `MAX_SCRIPTS_SIZE = 10,000`.

**Critical mempool finding (inspected current source):** consensus permits signature scripts up to the configured 10,000-byte `max_signature_script_len`, and the script engine permits complete scripts up to 10,000 bytes, but the mempool's `MAXIMUM_STANDARD_SIGNATURE_SCRIPT_SIZE` is currently set to `MAX_SCRIPT_ELEMENT_SIZE` (2,500 bytes). That is enough for the existing direct-P2PK ML-DSA signature push, but **not** for this key-hash design because the signature script must push both the 2,421-byte signature+sighash element and the 1,312-byte public key. The canonical push-only scriptSig is 3,739 bytes (2,424 + 1,315), so a valid spend would be consensus-valid in principle but rejected as non-standard by current mempool relay.

Genesis v1 must therefore include a mempool policy change before this output is usable in ordinary wallets. **Prefer a class-aware cap rather than globally relaxing every input:**
- The isolation-stage check runs before UTXO context is available. Raise its coarse upper bound to **4,000 bytes** (still below the 10,000-byte consensus/script limit), then enforce the actual cap in `check_transaction_standard_in_context` after resolving the referenced UTXO's `ScriptClass`.
- Allow up to 4,000 bytes only when the spent UTXO is the new `ScriptClass::PubKeyMLDSAHash`; preserve the existing 2,500-byte cap for `PubKey`, `PubKeyECDSA`, `PubKeyMLDSA`, `Stealth` and other legacy classes. This avoids making larger arbitrary signature scripts standard merely because the new PQ input needs two pushes.
- Keep the per-element cap at 2,500 bytes; this is not a reason to raise `MAX_SCRIPT_ELEMENT_SIZE`, because neither pushed element exceeds it.
- Add contextual regression tests: the exact 3,739-byte scriptSig is accepted for `PubKeyMLDSAHash`; a 4,001-byte scriptSig is rejected for that class; a 2,501-byte scriptSig remains rejected for legacy classes.
- Extend both output and input standardness matches to recognize the new class explicitly; do not allow it to fall through to `NonStandard`. The current context match explicitly lists `PubKey`, `PubKeyECDSA`, `PubKeyMLDSA`, `Stealth` and `ScriptHash`, so this is a required consensus/mempool integration point.
- Verify compute/transient mass and per-input sigop limits still bound resource use. With current mainnet mass parameters, a single input contributes 3,739 bytes of signature script plus 52 bytes of input framing, and one 800-mass sigop before other transaction/output costs; verify exact mass using the consensus calculator rather than relying on this estimate.
- The current transient-mass factor is 4 and standard transaction mass cap is 100,000; a PQ input is approximately 3,791 serialized bytes, so seven such inputs exceed the transient cap before other transaction overhead. Six inputs are the rough maximum at current settings; add exact 1–7 input boundary tests. Decide whether to keep this limit or raise standard mass after benchmarks.

The mempool dust estimator also needs a new `ScriptClass::PubKeyMLDSAHash` case. It currently estimates 2,466 bytes for direct `PubKeyMLDSA` inputs and 148 bytes for all other classes. The new key-hash output needs an estimate derived from the full signature+public-key scriptSig, not the legacy 148-byte default. Wallet dust/unsigned-fee estimation must use the same PQ spend-size contract.

The exact scriptSig encoding must be tested against:
- minimal push rules;
- max element size;
- max script size;
- stack size;
- sigop count;
- mempool standardness;
- transaction mass.

### 2.6 Sighash and ML-DSA context

The current `OP_CHECKSIGMLDSA` path calls `calc_schnorr_signature_hash` (the function name is inherited/generalized poorly) and includes the previous UTXO ScriptPublicKey version and script in the sighash. Therefore the signature commits to the 37-byte PQ key-hash output script.

The current PoC deliberately uses this legacy generic sighash only to demonstrate script-VM stack behavior and the existing ML-DSA opcode. It does **not** validate the final Genesis signing domain. The PoC's `try_sign` helper also currently uses deterministic signing with an empty ML-DSA context; neither choice is approved for production transaction signing.

**Mandatory Genesis signing contract:**
- define a canonical, versioned Qaspa transaction-signing preimage that commits to immutable chain ID, transaction/input context, sighash type/version and the approved algorithm/suite;
- use a distinct BLAKE2b signing-hash domain tag (candidate name `QaspaTransactionSigningHashV1`) rather than reusing the existing generic `TransactionSigningHash` tag; encode chain ID and all transaction fields with fixed-width or length-prefixed canonical serialization;
- use a fixed non-empty FIPS 204 ML-DSA context string for the transaction-spend domain, consistently in signing and verification;
- **Opcode compatibility must be decided explicitly:** the current `OP_CHECKSIGMLDSA` calls the empty-context verifier and the generic sighash. A context-bound, chain-bound spend cannot be implemented only in the wallet. Either add a distinct versioned Qaspa ML-DSA spend opcode/template (recommended to make the new semantics explicit and preserve existing opcode behavior), or redefine the existing opcode semantics in the independent Qaspa fork from Genesis and explicitly migrate/disable every old direct-ML-DSA output path. Do not allow a legacy ML-DSA P2PK path with the old empty-context/unbound sighash to remain spendable under a Strict PQ-only claim. The key-hash output can remain 37 bytes if the new opcode is one byte. In the inspected opcode table at the pinned baseline, byte `0xc4` is currently an invalid placeholder (`OpUnknown196`), so it is a possible allocation candidate for a Qaspa-specific context-aware ML-DSA opcode. Treat this only as a source-level candidate: re-audit the complete opcode map, upstream changes, opcode classification/serialization and script-version compatibility before reserving any byte.

**Cross-branch opcode collision update (PR #18 source reconciliation):** the Rusty Kaspa Toccata opcode map assigns `0xc4` to `OpTxPayloadLen`, and its covenant/SeqCommit work also changes the `0xc0` opcode region. Therefore `0xc4` is not a safe cross-branch allocation candidate if the sync plan adopts those upstream changes. Do not reserve `0xc4` or `0xc0` for Qaspa ML-DSA. Before choosing an opcode, reconcile the complete post-sync opcode map and script-version semantics; a dedicated script version or another collision-free encoding may be safer. This remains a protocol decision, not a code change.
- retain chain ID in the signed message even when an ML-DSA context is used; context alone does not identify the chain's genesis or replay domain;
- use hedged signing with fresh randomness by default; no deterministic fallback when RNG fails;
- ensure consensus VM, native wallet, offline/PSKT signing and any other signer verify identical vectors;
- test wrong context, wrong chain ID, altered suite/domain/version, all sighash modes, cross-output-type spends and replay on another network;
- verify `SIGHASH_ANYONECANPAY` and other modes do not weaken the intended binding.

Do not silently change sighash, context or domain semantics after mainnet Genesis.


The inspected hasher uses the generic `TransactionSigningHash` domain separator, not a Qaspa-specific chain identifier. The message commits to tx version, previous outpoints, sequences, sigop counts, current input outpoint, previous UTXO script/version and amount, current sequence/sigop count, outputs according to sighash mode, lock time, subnetwork, gas, payload hash and hash type. This protects the specific UTXO/script spend context, but does **not** provide cross-chain replay protection by itself. Qaspa's unique chain ID must be bound into the signing hash (or replay must be prevented by a different rigorously specified mechanism) before Genesis, especially if importing any shared UTXO state. Add cross-chain replay vectors for the selected chain-lineage option.

### 2.7 Per-invoice key derivation and recovery — unresolved design

The current `crypto/mldsa/src/master.rs` exposes a 48-byte `MasterSeed` and derives one deterministic ML-DSA keypair using HKDF-SHA3-512 with a fixed `kaspa.mldsa.master` info string. That helper does not currently derive a distinct keypair for each invoice.

Two viable approaches:

**A. Random keypair per invoice, persist every private key**
- Use the existing CSPRNG-backed `try_generate_keypair(Level2)`.
- Persist the full encrypted private key and public invoice metadata before displaying the invoice.
- Wallet backups must include every issued invoice key.
- Simplest initial implementation and no custom HD derivation.
- Risk: a backup made before invoice creation cannot recover that invoice unless the wallet has a separate automatic backup/secure storage sync.

**B. Deterministic per-invoice derivation from wallet MasterSeed (future option)**
- Derive a **48-byte child MasterSeed** from the encrypted wallet MasterSeed using HKDF-SHA3-512. The existing public `derive_keypair_from_seed` API expects a 48-byte MasterSeed; it does not accept a 32-byte raw key-generation seed.
- Use a distinct, versioned info string such as `qaspa.pq.invoice.v1`, plus the canonical network ID, account ID, suite ID and a monotonically increasing invoice index, with unambiguous length-prefix encoding.
- Construct a zeroizing `MasterSeed` from the 48-byte child output and call `derive_keypair_from_master_seed`. Alternatively, expose a reviewed public helper for deriving directly from a 32-byte ML-DSA keygen seed, but do not pass 32 bytes to the current 48-byte API.
- Persist the highest issued index and invoice metadata; use an atomic monotonic counter to avoid concurrent duplicate derivations.
- Backups must preserve the counter and invoice lifecycle; restore must rescan the derivation range and recover all issued-but-unspent invoices.
- Domain separation must ensure invoice keys cannot collide with the existing ML-DSA master, delegation, direct address or future payment-code key domains.

Option B improves deterministic recovery and pool batch generation but adds derivation protocol and counter rollback complexity. The current `MasterSeed` derivation is deterministic but returns one keypair for a given seed; it must not be reused unchanged for every invoice. The KDF info, index encoding and network/account binding must be normative and tested with cross-language vectors.

**MVP recommendation:** A — random per-invoice keypair persisted in encrypted wallet storage, with an automatic wallet backup/journal update before invoice export. This avoids introducing a new HD derivation protocol and counter semantics into the first mainnet release. Choose B only if backup/recovery and rollback-safe index management are implemented and tested; otherwise a rolled-back counter or stale backup can cause invoice-key reuse or loss.



---

## 3. Address and invoice format

### 3.1 New address version

Add `Version::PubKeyMLDSAHash` (proposed address version byte `3`, currently unused in the inspected enum) with a 32-byte payload containing `key_hash`.

It must:
- use the regular Qaspa network prefix selected by the network identity decision;
- be distinct from `PubKeyMLDSA` (version 2, 1,312-byte public key);
- be distinct from generic `ScriptHash` (version 8);
- be distinct from legacy `Stealth` (version 16);
- add a checked/fallible address constructor for the new version: current `Address::new` only enforces payload lengths with `debug_assert`, so malformed values can be constructed in release builds even though text decoding performs a length check;
- round-trip through Rust, WASM, CLI, JSON/RPC and TypeScript encoders;
- reject wrong network, unknown version, wrong payload length and malformed checksum.

The current address library accepts `qaspa*` aliases but maps them to the same `Prefix::Mainnet` enum as `kaspa`; canonical Display still uses Kaspa prefixes. More importantly, the inspected `MAINNET_PARAMS` uses `NetworkId::new(NetworkType::Mainnet)`, Kaspa DNS seeders and the existing Kaspa `GENESIS` constant. Therefore the current Qaspa alias is **not an independent chain identity**. A new HRP alone does not isolate the network or prevent cross-chain transaction replay.

Before mainnet Genesis, define and test a unique Qaspa chain identity across:
- genesis block/hash and network parameters;
- P2P network identity/handshake and DNS seeders;
- RPC `NetworkId` and network selection; expose the exact immutable Qaspa `chain_id` and `genesis_hash` (or a deterministic chain fingerprint) through server info so wallets/clients can verify the expected network before signing;
- P2P handshake and peer validation must bind the same chain identity, not only the generic Mainnet/Testnet enum;
- address prefix/HRP and parser/encoder;
- transaction signature-hash domain separation / replay protection;
- CLI, wallet, WASM, explorer, API, indexer, pool and faucet network validation.

Do not silently use a testnet suffix as a substitute for a real mainnet identity. `NetworkId` currently has Mainnet/Testnet/Devnet/Simnet types and `Prefix::Mainnet` maps both Kaspa and Qaspa HRPs to the same enum. This needs a deliberate chain-ID design, not just string alias changes.

### 3.2 Invoice fields

The minimal invoice contains:
- protocol/invoice format version;
- Qaspa network prefix/NetworkId;
- address version `PubKeyMLDSAHash`;
- 32-byte key hash;
- optional requested amount;
- optional expiry;
- optional invoice ID/label;
- the address's Bech32 checksum (protects address transcription only; no separate authenticated envelope checksum is defined in v1).

Amount and expiry are wallet/payer policy, not consensus fields. A late payment to an expired invoice remains valid and spendable. Optional URI metadata is not cryptographically authenticated in v1; wallets must display it for explicit payer confirmation and must not treat it as a signed merchant request.

The invoice should be compact enough for ordinary QR scanners. Generate QR test vectors for desktop and mobile scanners before freezing the URI format.

### 3.2.1 Canonical address vs payment URI — format still needs freezing

Keep the consensus address and its optional payment-request envelope separate:
- The **address** is the network-specific Bech32 address containing the 32-byte `key_hash` payload and address version. Its checksum protects address transcription only. The currently inspected `Prefix` enum identifies only Mainnet/Testnet/Simnet/Devnet types, while `NetworkId` can distinguish testnet suffixes; a suffix is not necessarily recoverable from the address HRP alone. If Qaspa operates multiple testnet instances, either allocate distinct HRPs or require an exact `network_id` in the payment URI and bind it to the selected node/network. Do not claim that an address-only string identifies a particular suffixed testnet unless the address format actually encodes it.
- A **payment URI** may wrap that address with payer-side metadata such as amount, label/message, expiry and invoice ID. Those fields are not committed by the on-chain script and are not authenticated merely because the URI checksum/address is valid.

An upstream Kaspa URI proposal exists at [kaspanet/rusty-kaspa issue #127](https://github.com/kaspanet/rusty-kaspa/issues/127). It proposes a `kaspa:<bech32_address>` URI with amount/label/message/payload fields, but the issue remains open and describes the scheme as provisional; this is not evidence that Qaspa has an implemented or finalized URI standard. [BIP 321](https://bips.dev/321/) is a useful modern reference for payment-URI handling, but it is Bitcoin-specific and must not be copied as if it were a Qaspa standard.

**Genesis v1 candidate:** after the owner selects an independent Qaspa HRP/network identity, define a `qaspa:` URI whose path contains exactly one canonical Qaspa address and whose query fields are strictly parsed. Include an exact required `network_id` whenever the HRP does not uniquely identify a network instance (especially suffixed testnets); never infer a testnet suffix from a generic `qaspatest` HRP. Specify decimal denomination/precision, percent-encoding, duplicate-parameter behavior, unknown optional vs required parameter behavior, expiry semantics, and QR size. Never place private keys or scan secrets in the URI; do not add remote-fetch/payment-protocol behavior in v1. A wallet must validate the selected network, display amount/recipient/network clearly, and require explicit user authorization before constructing or broadcasting a payment.

Do not freeze this URI syntax until the Qaspa HRP/network identity is selected and Rust/CLI/WASM/mobile QR vectors round-trip. If the URI work threatens the Genesis schedule, the address alone remains a valid minimal receive format only when its HRP uniquely identifies the intended network instance; for suffixed testnets, use distinct HRPs or defer address-only support until network ambiguity is removed. Optional amount/label/expiry metadata can be omitted for v1.


**Integrity is not authenticity:** the address checksum detects accidental corruption; it does not authenticate the invoice issuer or protect optional amount, expiry or label metadata against a malicious replacement. The 32-byte key-hash destination is the spend commitment, but amount/expiry/label remain payer-side metadata and are not consensus-enforced. Wallet UX must display the resolved network, destination and amount clearly and require payer confirmation. Do not describe a checksum-valid invoice as a signed merchant payment request. If authenticated payment requests become a product requirement, specify a separate signed invoice envelope and identity/key-rotation model; do not overload the ML-DSA spend key or silently add a second key hierarchy to Genesis v1.

### 3.3 No reusable static address in v1

A single-use invoice is not a static stealth address. It requires the recipient to create and privately deliver a fresh invoice for each payment.

**One-time is an issuance/UX rule, not a consensus-enforced one-payment limit.** The script commits to a public key hash and has no global spent-key registry; multiple independent UTXOs can be created with the same invoice key hash and all can later be spent by that key. Wallets should mark the invoice used after the first observed/confirmed payment, warn on subsequent payments and generate a fresh invoice for the next payer, but cannot prevent a sender or third party from reusing an already-known invoice. Reuse links those outputs to the same commitment and defeats the intended receiver unlinkability between those payments. Pool batch payout logic must atomically reserve one invoice per logical payout and reject duplicate reservations at the application/database layer; this is not a consensus invariant.

Wallet UX may make this convenient by:
- generating invoices with one click;
- copying a QR/link;
- maintaining a batch of unused invoices;
- displaying paid/expired/observed/confirmed status.

A public static payment code that lets any sender derive fresh outputs without a new invoice is a separate protocol and is not solved by v1.

---

## 4. Why the compact script is preferable to P2SH or ML-KEM-per-invoice

### 4.1 Compared with the first ML-KEM draft

The earlier proposal placed an ML-KEM-768 ciphertext and encrypted note in every interactive payment. That is unnecessary when the recipient already gives the payer a fresh invoice. It adds key lifecycle, KDF, AEAD, ciphertext, wallet scanning and payload-size complexity without improving the selected invoice threat model.

ML-KEM remains relevant to a future non-interactive reusable payment code where the sender must encrypt discovery data to a recipient key that it knows in advance.

### 4.2 Compared with generic P2SH

A generic ScriptHash output commits to an arbitrary redeem script. A sender can commit to a Schnorr/ECDSA redeem script just as easily as an ML-DSA redeem script. The generic ScriptHash address therefore does not, by itself, establish a PQ-only spend invariant. It is also harder for wallet/API/explorer code to distinguish a PQ invoice from an arbitrary script hash before spend.

The direct 37-byte script explicitly checks the public-key hash and executes ML-DSA verification. It uses existing script version 0 and existing opcodes, and the script itself enforces the intended spend path.

### 4.3 Coinbase size

Current direct ML-DSA P2PK script is 1,316 bytes, while the inspected coinbase miner ScriptPublicKey limit is 150 bytes. The proposed output script is 37 bytes, so it fits without increasing the coinbase limit.

This must be confirmed with a real coinbase template test using the exact Qaspa mainnet params, pool/solo miner address, serialized coinbase payload and a matured reward spend. Do not call the issue solved until that test passes.

---

## 5. Consensus, script and transaction requirements

### 5.1 Address/script integration

Implementation detail from current source: both `Version` and `ScriptClass` use Borsh enum discriminants, so their numeric values are protocol/storage compatibility surfaces.

Current `Version` discriminants are `PubKey=0`, `PubKeyECDSA=1`, `PubKeyMLDSA=2`, `ScriptHash=8`, `Stealth=16`; byte **3 is currently free** for the proposed `PubKeyMLDSAHash`. Current `ScriptClass` discriminants are `NonStandard=0`, `PubKey=1`, `PubKeyECDSA=2`, `PubKeyMLDSA=3`, `ScriptHash=4`, `Stealth=5`. Append `PubKeyMLDSAHash=6`; do not insert/reorder or renumber any existing variant. PR #19 now adds byte-level Borsh regression tests for all existing `Version` and `ScriptClass` values. When the new variants are implemented, extend these tests to assert `Version::PubKeyMLDSAHash=3` and `ScriptClass::PubKeyMLDSAHash=6` while retaining every existing byte.

Update `ScriptClass::from_script`, its string parser/display, `From<Version>`, `version()`, and exhaustive tests. Add serialization compatibility tests asserting the existing variant bytes remain unchanged. The current address `Prefix` enum has no Qaspa-specific network identity: `qaspa`, `qaspatest`, `qaspasim` and `qaspadev` are accepted aliases for the inherited Kaspa prefixes, while normal `Display` still emits `kaspa*` (the `to_string_qaspa()` helper is opt-in). This confirms the HRP/chain identity decision below is substantive, not just a UI label.

- Add `Version::PubKeyMLDSAHash` with exact 32-byte payload validation.
- Update every exhaustive `Version` match: `TryFrom<u8>` (byte 3), `public_key_len()` (32), `Display`, address decoding/encoding, WASM bindings and tests. The current `PAYLOAD_VECTOR_SIZE=1312` already accommodates the 32-byte hash; do not enlarge it.
- The current Bech32 decoder already checks decoded payload length against `Version::public_key_len()` in release builds; adding the new version to that method and `TryFrom<u8>` is therefore essential. `Address::new` itself only uses `debug_assert_eq!` for payload length, so internal production callers should use a fallible validated constructor (or validate before calling it) rather than relying on the debug assertion. Add malformed 31/33-byte payload tests.
- Map it to ScriptPublicKey version 0 and the exact 37-byte script.
- Update `pay_to_address_script` to build the exact script for the new address version, and `extract_script_pub_key_address` to recover the 32-byte hash into `PubKeyMLDSAHash`; round-trip address → script → address must preserve network prefix, version and payload.
- Add a dedicated `ScriptClass::PubKeyMLDSAHash` recognition predicate.
- Append the new `ScriptClass` variant after existing variants; `ScriptClass` uses explicit Borsh discriminants, so do not reorder or renumber existing classes. Map the new class to ScriptPublicKey version 0 and add Display/FromStr/serde round-trip tests.
- Keep `PubKeyMLDSA` and `PubKeyMLDSAHash` distinct.
- Keep legacy script version 16 / secp256k1 stealth separate.
- Do not change the meaning of existing ScriptPublicKey versions.
- Generate cross-language vectors from the Rust reference implementation.

### 5.2 Consensus enforcement

The 37-byte script must enforce both:
1. BLAKE2b-256(public key) equals the committed key hash;
2. valid ML-DSA-44 signature over the transaction sighash.

There must be no alternate spend path for this output. Tests must show:
- valid ML-DSA key + signature succeeds;
- wrong public key fails at `OP_EQUALVERIFY`;
- correct key + invalid signature fails;
- wrong ML-DSA context and wrong chain ID fail;
- legacy empty-context `OP_CHECKSIGMLDSA` cannot spend the Qaspa v1 output;
- Schnorr/ECDSA signature cannot spend it;
- generic ScriptHash redeem scripts are not misclassified as this output;
- malformed key/signature encodings fail closed.

The existing `OP_CHECKSIGMLDSA` hardcodes Level 2. The new `OP_CHECKSIGMLDSA_QASPA_V1` must either explicitly freeze the suite to ML-DSA-44 for Genesis v1 or define a separate versioned suite-selection rule; do not imply the current consensus opcode supports Level 3/5 merely because the crypto crate does.

### 5.3 Resource limits

For ML-DSA-44:
- signature element: 2,421 bytes including sighash byte;
- public key element: 1,312 bytes;
- output script: 37 bytes;
- complete scriptSig: approximately 3,739 bytes;
- existing max script element: 2,500 bytes;
- existing max script size: 10,000 bytes. This is the txscript VM's `MAX_SCRIPTS_SIZE`, not the consensus transaction validator's separate `max_signature_script_len` parameter. Source inspection of `consensus/core/src/config/params.rs` confirms the current Mainnet/Testnet/Devnet parameter sets also configure `max_signature_script_len = 10_000`; `TransactionValidator` receives and checks this limit independently before script execution. Thus 3,739 bytes is below both current limits, but add boundary tests so future parameter changes cannot silently invalidate it. The VM PoC itself does not call the full transaction validator.

Benchmark signature verification CPU and mempool memory. Do not assume the current max limits are sufficient merely because the lengths fit.

### 5.4 Sigops and mass

The current UTXO plurality function uses a 63-byte fixed UTXO overhead and 100-byte storage units. A 37-byte PQ key-hash script makes the UTXO exactly 100 bytes and therefore keeps **plurality = 1**, the same as ordinary standard outputs. This avoids the large persistent storage-mass penalty of the 1,316-byte direct ML-DSA P2PK script (which occupies roughly 14 units). The new test-only `test_mldsa_key_hash_invoice_transient_mass_boundary` verifies `utxo_plurality=1` for the 37-byte script and checks the 1–7 input non-contextual mass boundary; it does not yet validate contextual storage mass against populated real UTXOs.

The current mainnet `mass_per_sig_op` is 800 (the source comment says it was reduced from 1,000 while adding ML-DSA support). Do not assume one ML-DSA verification has the same CPU cost as one Schnorr verification merely because both count as one sigop. Benchmark ML-DSA-44 verification on minimum supported hardware, then calibrate a class-specific or global sigop mass so an attacker cannot submit many cheap-to-fee but expensive-to-verify PQ spends. Include worst-case block and mempool CPU budgets, not only byte/mass arithmetic.

The current mainnet block-mass limit is 2,000,000 and the 10-BPS profile targets ten blocks per second. Under the measured one-input shape above, transient mass alone permits at most 127 such PQ spends in an otherwise empty block (floor(2,000,000 / 15,748)), or a theoretical 1,270 ML-DSA verifications per second at 10 BPS before accounting for coinbase, other transactions and operational headroom. This is a mass-model ceiling, **not** a throughput or safe-capacity claim. Since the current ML-DSA verification path does not use the secp256k1 signature cache, CPU benchmarks and a worst-case verification budget are mandatory before choosing the final sigop mass.

- The standard script parser must count the new `OP_CHECKSIGMLDSA_QASPA_V1` opcode as one sigop; current source confirms both `get_sig_op_count_by_opcodes` and `check_mldsa_signature` account for the legacy `OP_CHECKSIGMLDSA` exactly once (static upper bound and runtime counter respectively). Add the new opcode to both paths and add exact-count/upper-bound tests.
- Runtime sigop accounting for the new opcode must also consume exactly one sigop through the shared runtime counter.
- Transaction mass must account for actual signature-script bytes.
- Dust calculation must use a PQ spend-size estimate, not the current generic 148-byte Schnorr/P2PK input assumption.
- Wallet fee estimator must match consensus mass exactly.
- Pool payout batching must account for multiple 3.7 KB inputs and 37-byte outputs.
- Add tests for worst-case input counts and standard transaction mass.




### 5.5 Coinbase and miner rewards

- Use the same 37-byte PQ key-hash script for solo-miner and pool reward addresses.
- Miner wallet creates a one-time invoice/keypair and retains the private key.
- Coinbase output uses the key hash; public key is revealed only when reward is spent.
- Verify coinbase script limit, serialized coinbase payload, reward maturity and actual spend.
- No classical Schnorr fallback for the PQ reward.
- If the current coinbase code accepts any script <=150 bytes, ensure the new script is parsed and spent under the same ML-DSA rules as normal transactions.

---


### 5.6 Mempool standardness and dust — required consensus-adjacent change

Source review of `mining/src/mempool/check_transaction_standard.rs` found:
- `check_transaction_standard_in_isolation` rejects every output whose `ScriptClass::from_script` returns `NonStandard`; the proposed 37-byte script currently has no recognized class and is rejected before dust checking.
- `MAXIMUM_STANDARD_SIGNATURE_SCRIPT_SIZE` is currently set to `kaspa_txscript::MAX_SCRIPT_ELEMENT_SIZE` (2,500 bytes);
- the new key-hash invoice's exact canonical scriptSig is 3,739 bytes, so it is rejected by the mempool even though the consensus signature-script cap is 10,000 bytes and each pushed element is within the 2,500-byte element limit;
- the dust estimator has a special 2,466-byte input estimate for direct `PubKeyMLDSA`, but every other ScriptClass falls back to 148 bytes.

Required implementation:
1. Raise the isolation-stage coarse standard signature-script cap to 4,000 bytes (it runs before UTXO context is available), then enforce a class-aware contextual cap: allow up to 4,000 bytes only for `PubKeyMLDSAHash` and preserve the existing 2,500-byte cap for all legacy input classes. Add exact 3,739/4,001-byte PQ and 2,501-byte legacy boundary tests. Do not raise the per-element cap.
2. Add `ScriptClass::PubKeyMLDSAHash` and use it in the mempool output classifier.
3. Calculate the dust spend-size estimate from the exact canonical 3,739-byte PQ scriptSig and the transaction serialization rules. Avoid reusing the direct-MLDSA 2,466-byte estimate or the legacy 148-byte fallback.
4. Update wallet unsigned-signature mass estimation. Exact source paths and gaps:
   - `MassCalculator::calc_compute_mass_for_unsigned_consensus_transaction` calls `calc_signature_compute_mass_for_inputs`, which adds `SIGNATURE_SIZE = 66` per input (1-byte push + 64-byte Schnorr signature + 1-byte sighash type). The actual PQ key-hash scriptSig is 3,739 bytes, so this generic unsigned estimate is short by 3,673 bytes per input before any other PQ-specific cost.
   - `is_transaction_output_dust` and `STANDARD_OUTPUT_SIZE_PLUS_INPUT_SIZE` use a fixed 148-byte legacy input estimate. A PQ key-hash spend contributes 3,791 bytes of serialized input (3,739-byte scriptSig + 52-byte input framing), so the dust estimate is short by 3,643 bytes.
   - The existing direct `PubKeyMLDSA` spend is also underestimated: it needs a 2,424-byte signature script, not 66 bytes/148 bytes.
   Make the unsigned signer/fee/dust estimates script-class-aware using each populated UTXO's ScriptClass and exact canonical witness length. Preserve legacy estimates for legacy classes; do not globally inflate all inputs.
5. Verify standard compute mass, transient mass, sigop count, relay fee and block inclusion with the consensus mass calculator for one and multiple PQ inputs.
6. Keep consensus `max_signature_script_len=10,000`, `MAX_SCRIPTS_SIZE=10,000`, and `MAX_SCRIPT_ELEMENT_SIZE=2,500` unless measurements reveal another justified change. The two pushed elements are 2,421 and 1,312 bytes respectively.

This is a newly discovered **must-fix** for the proposed output, not optional tuning. Without it, the wallet can create a valid signature script that normal peers will not relay.

## 6. Wallet and CLI requirements

### 6.1 Receive invoice

- Generate a fresh ML-DSA-44 keypair for each invoice.
- Derive the 32-byte key hash and new address version.
- Persist private key and invoice metadata before exporting.
- Display a single-use warning and optional amount/expiry.
- Never expose the private key in logs, RPC, clipboard diagnostics or crash reports.
- Do not offer current secp256k1 stealth as “PQ receive”.

### 6.2 Scan and receive detection

The wallet stores its own issued invoice key hashes. It can identify matching outputs by exact script/address payload without ECDH or KEM.

Preferred privacy:
- local full node/RPC and local matching;
- avoid sending private keys to services;
- a public key-hash lookup can reveal which invoice the caller is interested in to the API operator.

A watch-only wallet may store public invoice hashes and monitor payments, but cannot spend. It must clearly disclose incoming-payment metadata leakage.

### 6.3 Spend

The existing `SignerT` path is not a small toggle: `wallet/core/src/tx/generator/signer.rs` builds an address → `[u8; 32]` secp256k1 key map and calls `sign_with_multiple_v2`. The PQ signer must be a separate implementation or a deliberately refactored signer abstraction that does not reinterpret ML-DSA private bytes as secp256k1 keys.

Minimum CLI MVP signer contract:
1. Read the populated previous UTXO entry for each input and classify its ScriptPublicKey.
2. For `PubKeyMLDSAHash`, find the exact invoice keypair by the 32-byte key hash (verify the public key hashes to the committed value before signing).
3. Compute the same transaction sighash used by consensus for that input and selected sighash type.
4. Sign with the ML-DSA-44 secret key; serialize `signature || sighash_type` as one push, then the canonical public key as the second push.
5. Set/retain one sigop for that input and return a fully signed transaction only when every input has a valid signer.
6. Reject unknown PQ suite, wrong network, missing key, malformed script or mixed classical inputs under strict-PQ policy; never fall back to Schnorr.

The initial implementation can remain CLI-only; do not expand into Flutter UI. Offline signing can follow after the online CLI signer and restore flow pass E2E, but the transaction sighash and witness serialization must be stable from Genesis.

### 6.3.1 Hedged signing: concrete RustCrypto feature/RNG integration gap

The current `crypto/mldsa/src/sign.rs::try_sign` imports `signature::Signer` and calls `SigningKey::sign`, which is the optional deterministic FIPS 204 variant with an empty context. The production contract must not use this helper.

Source/dependency inspection found an additional integration constraint:
- `crypto/mldsa/Cargo.toml` declares `ml-dsa.workspace = true` without enabling the upstream `rand_core` feature, so `ExpandedSigningKey::sign_randomized` is not currently available in this crate build.
- The current lockfile resolves `ml-dsa 0.1.0-rc.7` against `rand_core 0.10.0`, while the workspace's direct `rand_core` / `rand` dependencies are `0.6.4` / `0.8.5`. Their RNG traits are not interchangeable; do not assume the existing `rand::rngs::OsRng` can be passed to the ML-DSA randomized API.
- RustCrypto's `ExpandedSigningKey::sign_randomized(message, context, rng)` is the context-aware hedged API (behind `rand_core`); its `RandomizedSigner` trait implementation supports only the empty context. The Genesis transaction context therefore needs the explicit method, not just a trait-method substitution.

Before implementation, choose and pin a supported RNG integration compatible with the selected stable ML-DSA release and the required approved-RBG claim. Propagate entropy errors, keep zeroizing ownership of temporary randomness, and test forced RNG failure, wrong context, and two signatures for the same key/message producing distinct valid signatures. No deterministic fallback is permitted.

- Build signature script with ML-DSA signature and public key in the exact required order.
- Append the consensus sighash-type byte exactly as `OP_CHECKSIGMLDSA_QASPA_V1` expects; freeze the new signature-script encoding in cross-language vectors.
- Verify fee/mass before broadcast.
- Do not use the generic Schnorr signer for this address version.
- Do not mix PQ and legacy inputs unless the wallet and consensus behavior are explicitly tested; do not silently downgrade a PQ input.
- Retain private keys until all associated outputs are spent and reorg recovery windows are satisfied.

### 6.4 Backup and restore

The current implementation now removes `Clone` from `MlDsaKeypair`, `MasterSeed` and the wallet-level ML-DSA keypair wrapper, so ordinary `.clone()` cannot silently duplicate those secrets. `SecretKey`, `MlDsaKeypair` and `MasterSeed` still expose generic Serde serialization, however; callers could still serialize secret bytes directly. These APIs are not automatically unsafe, but wallet persistence must only serialize secret material inside an authenticated encrypted envelope. Treat `MasterSeed::into_bytes()` output as raw secret material that the caller must immediately wrap in a zeroizing owner or wipe.

Requirements:
- serialize invoice key material only inside the wallet's authenticated encrypted storage envelope; never write raw serde JSON/Borsh snapshots to logs, debug files, RPC or backups without encryption;
- minimize cloning of invoice keypairs and explicitly zeroize temporary secret buffers;
- ensure encrypted backup exports are authenticated and versioned, and test wrong-password/tampered-backup rejection;
- consider removing generic `Serialize` from secret-key types or replacing it with an explicitly named encrypted-storage adapter in a separate hardening change.

Backup must preserve:
- all one-time ML-DSA private keys or secure seed material;
- invoice IDs and key hashes;
- address version, suite and network;
- associated outpoints and invoice lifecycle;
- wallet encryption/KDF metadata.

A clean restore must rediscover all historical unspent invoice outputs and spend them. Test restore after reorg and after invoice expiry. Expiry never deletes the key or invalidates a late payment.

### 6.5 Invoice state

States:
- `created`;
- `issued`;
- `observed`;
- `confirmed`;
- `spent`;
- `expired`;
- `reorged`.

Do not enforce global invoice uniqueness in consensus. Wallets/pools must warn on reuse. If an invoice is paid twice, both outputs remain valid and spendable by the same key; wallet must not lose either output.

---

## 7. Ecosystem integration — mandatory

The canonical monorepo restores multiple services under `services/`. All components must share the exact address version, script bytes, BLAKE2b key-hash semantics, ML-DSA suite, amount and reorg behavior.

### 7.1 Rust core and CLI

- Address library: add `PubKeyMLDSAHash` version and 32-byte payload validation.
- txscript: build and classify the 37-byte template; implement and test the context-aware Qaspa ML-DSA opcode and exact stack order.
- Consensus: verify script, sigop, mass, coinbase and reorg paths.
- Wallet: invoice creation, key persistence, output discovery, PQ signing, fees and restore.
- WASM/Node SDK: expose address/invoice generation and typed outputs.
- Keep Flutter UI out of the Genesis gate; CLI is sufficient, but WASM bindings still need contract compatibility for services.

### 7.2 Explorer — `services/explorer`

- Add typed rendering for `PubKeyMLDSAHash`.
- Show amount and public transaction metadata.
- Do not show an owner, invoice label or reusable address history.
- Do not use the old ECDH scanner for this output.
- Keep script version 16 legacy display segregated and mark it classical/not PQ-safe.
- Never request private keys or wallet backups.
- Explain that amount and transaction graph remain public.

### 7.3 Go REST API — `services/api`

- Add the new address version and output classification.
- Expose output type, key hash, amount, outpoint, block and spent/reorg state.
- Do not accept private keys or claim to determine ownership.
- A lookup by key hash leaks the caller's interest to the API operator.
- Rate-limit and bound queries.
- Existing `/stealth/scan?view_tag=...` belongs to legacy ECDH stealth only; it is not needed for v1 PQ invoices.

### 7.4 Python indexer — `services/indexer`

- Recognize the exact 37-byte script template and new address version.
- Store output type, suite, key hash, amount, txid, output index, block/DAA, accepted and spent/reorg state.
- Do not store private keys, invoice labels or wallet ownership.
- Handle DAG reorg rollback deterministically and idempotently.
- Do not parse script version 16 as PQ.
- Generate fixtures from Rust reference vectors.

### 7.5 Socket — `services/socket`

- The restored `sockets/stealth.py` currently emits aggregate output-count/amount statistics, not per-wallet ownership. Such aggregate public statistics may remain if their semantics are documented.
- Do not broadcast invoice hashes, wallet ownership, invoice labels or private wallet subscriptions.
- Do not use legacy ECDH view tags as the PQ wallet discovery mechanism.
- Version event schemas and avoid invoice labels.

### 7.6 Mining pool — `services/pool`

The restored pool currently has a secp256k1 ECDH stealth payout implementation and a `STEALTH_PAYOUTS_ENABLED` setting. That is legacy/classical, not PQ-safe.

Genesis v1 pool payout direction:
- miner wallet generates a batch of fresh one-time ML-DSA-hash invoices;
- miner retains all private keys; pool receives only invoice ID, network, suite, address/key hash and optional advisory expiry;
- pool does not need the ML-DSA public key or private key to construct the output;
- each payout atomically reserves one unique unused invoice and binds it to exactly one payout record;
- retries/restarts reuse the same invoice and deterministic payout intent; uncertain broadcasts are reconciled by txid/outpoint before any retry;
- pool never stores miner spend private keys;
- expiry is advisory; late on-chain payments remain spendable;
- refill is supported before invoice batch exhaustion;
- payout E2E verifies actual accepted Qaspa transaction and miner wallet receipt.

**Keep the PQ invoice inventory separate from the legacy `StealthPayout` model.** The current `services/pool/prisma/schema.prisma` `StealthPayout` row stores `ephemeralPubkey`, `viewTag` and `destinationPubkey`; the domain entity/mapper are coupled to those secp256k1 ECDH fields. Do not overload those columns with ML-DSA key hashes.

Proposed minimal persistence boundary:
- `MinerPqInvoice`: `id`, `minerId`, `networkId`, `suiteId`, `keyHash` (32 bytes for Level 2), `status` (AVAILABLE/RESERVED/USED/RETIRED), optional advisory expiry, created/reserved/used timestamps;
- `PqPayout`: payout ID, miner ID, unique invoice ID, amount, status, txid, output index, block/DAA confirmation metadata, retry count and idempotency key;
- unique constraint on `(networkId, suiteId, keyHash)` and unique `invoiceId` on payout to prevent accidental reuse;
- one DB transaction or compare-and-set operation reserves an AVAILABLE invoice and creates its payout record atomically;
- after an uncertain broadcast, reconcile the existing transaction before retrying; never allocate a second invoice for the same logical payout until the first intent is conclusively abandoned.

The pool stores no invoice secret material. A duplicate on-chain payment to a miner invoice remains valid and spendable, but the pool must never intentionally reuse that invoice.

Do not reinterpret `qs1` / `qstest1` legacy addresses as the new address type. Keep legacy payout disabled for PQ mainnet. The pool remains unqualified until target formula, share accounting, stale/duplicate shares, block submission, DB recovery, fee handling, metrics and live ASIC/payout E2E pass.

### 7.7 Faucet — `services/faucet`

The restored faucet is not PQ-ready:
- `TransactionBuilder` stores a secp256k1 `Keypair` and signs with the legacy `kaspa_consensus_core::sign::sign` path.
- `KeyManagerImpl::add_secondary_key` explicitly creates a placeholder address by hashing key material and formatting a truncated value; it is not valid Qaspa address derivation.
- Its fee estimator uses fixed legacy input/output sizes.

Requirements:
- Keep testnet/devnet-only until key/address derivation is replaced and reviewed.
- Replace the secp256k1 payout signer with the approved ML-DSA-44 signer for PQ mainnet.
- Fund the faucet from a PQ key-hash output and send to the new invoice address type.
- Recalculate mass/fees using actual ML-DSA signature-script sizes.
- Never accept/store user private keys.
- Add faucet-to-PQ-wallet E2E, including restart/retry and UTXO locking.
- No mainnet faucet funding before independent review.

### 7.8 Explorer E2E and CI

- Add full flow: generate invoice → pay → mine/accept → index → API/explorer display → wallet detects → spend → restore → spend again.
- Add pool batch payout and faucet testnet claim E2E.
- Test no service confuses address version 2 (direct ML-DSA) with version 3 (ML-DSA key hash).
- Root Rust CI and service workflows must pass. Existing monorepo guide states pool/faucet workflows are manual and API/explorer CI is not full live-node E2E.
- Migration PR #17's 4 workflows / 12 jobs only qualified the restoration snapshot, not mainnet.

---

## 8. Privacy properties and metadata

- Every invoice keypair is fresh.
- No stable public scan key is placed on-chain.
- No view tag or ECDH operation is required.
- The invoice is not safe to publish publicly if the owner wants the payment to remain unlinkable to their real identity.
- The payer necessarily knows the invoice.
- When the output is spent, the public key is revealed and the spend links to that exact UTXO.
- Consolidating multiple invoice outputs in one transaction can link them to the same spender.
- Remote RPC/indexer lookup by invoice hash can link the caller to that payment.
- Pool payout records link miner identity to payout addresses inside pool infrastructure; public observers may infer through timing/amounts.
- Network privacy requires separate work (Tor/I2P, relay policy, Dandelion-like design); not in v1.

---

## 9. Future upgrades

| Future feature | Can it reuse v1 output/script? | Expected upgrade |
|---|---|---|
| Better invoice UX | Yes | Wallet/application update |
| Batch pre-generated invoices | Yes | Wallet/pool update |
| Reusable convenience through pre-generated invoice distribution | Yes | Wallet/pool update; still interactive/batch based |
| Non-interactive static PQ payment code with KEM payload | Not necessarily | New output/script semantics; assume hard fork unless compatibility proven |
| Confidential amounts | No | Assume consensus hard fork |
| Sender anonymity / global UTXO membership proofs | No | Major consensus upgrade; likely hard fork |
| Network-layer privacy | Mostly separate | Node/network coordination; does not hide chain graph |

Before Genesis, reserve address versioning and document upgrade activation. Do not promise that confidential amounts or a future static KEM stealth mode can be added as a wallet-only update.

---

## 10. Performance and fee implications

- Invoice payload: 32-byte hash plus small metadata.
- Output script: 37 bytes.
- Spend signature script: 2,421-byte signature item plus 1,312-byte public-key item and push framing (approximately 3.7 KB).
- Output is small; spend transaction is larger than Schnorr because the ML-DSA signature is larger.
- Confirmation latency is not inherently proportional to signature size, but bandwidth, storage, mempool footprint and signature verification CPU increase.
- Wallet must use exact mass and fee accounting for PQ inputs, not the current Schnorr-sized `SIGNATURE_SIZE = 66`.
- Dust calculation must account for the PQ signature-script size.

Benchmarks:
- one and multiple PQ inputs;
- ML-DSA verification throughput;
- transaction mass vs wallet estimate;
- block propagation with 1/10/100 PQ spends;
- mempool memory under PQ-heavy workload;
- pool payout batches;
- coinbase template size and matured spend;
- local wallet matching vs remote API query.

---

## 11. Security and acceptance tests

### Script/consensus
- Exact 37-byte output script vector.
- Valid invoice keypair creates correct key hash.
- Script stack order is verified by a real transaction.
- Wrong key fails at `OP_EQUALVERIFY`.
- Correct key and invalid signature fail.
- Schnorr/ECDSA signature script fails.
- Malformed key/signature lengths fail.
- Non-canonical key encoding fails.
- ScriptSig push-only and minimal-push checks pass.
- Signature element 2,421 and public key 1,312 fit limits.
- One sigop is charged.
- Exact mass and fee match consensus.
- Coinbase accepts 37-byte output and mature reward can be spent.
- DAG reorg restores wallet state and UTXO state.

### Wallet
- Fresh invoice keys never repeat.
- Invoice persisted before export.
- Expiry does not destroy private key or invalidate late payment.
- Duplicate payment to the same invoice is detected and surfaced as reuse/linkage; both outputs remain consensus-valid and spendable, because one-time use is a wallet/pool policy rather than a consensus uniqueness rule.
- Backup/restore on clean profile rediscovers and spends historical outputs.
- Watch-only can monitor but cannot sign.
- No private key appears in logs/RPC/crash diagnostics.

### Multi-node E2E
1. Start multiple independent Qaspa nodes with identical Genesis/network parameters.
2. Recipient CLI generates one-time ML-DSA-hash invoice.
3. Payer creates a 37-byte PQ key-hash output.
4. Nodes accept and propagate the transaction.
5. Indexer records it and handles reorg.
6. Explorer shows an opaque output and transparent amount.
7. Recipient detects it locally.
8. Recipient spends with ML-DSA.
9. All nodes accept the same spend; Schnorr/ECDSA attempts fail.
10. Restore wallet on a clean profile and spend another invoice output.
11. Solo miner receives a compact PQ coinbase reward, waits maturity and spends it.
12. Pool pays a miner using a batch invoice and miner wallet receives it.
13. Faucet pays a testnet invoice.
14. Reorg/restart and duplicate invoice scenarios preserve funds.

No skipped test, mock-only path, unavailable binary or warning-only propagation result counts as PASS.

---

## 12. Source-level findings that drive this design

Inspected current source at the reviewed base commit `d32b0316c63b20b87f9bd3341f498c777317cc72` (links are pinned to that commit):
- [`crypto/txscript/src/opcodes/mod.rs`](https://github.com/qaspa-org/qaspa/blob/d32b0316c63b20b87f9bd3341f498c777317cc72/crypto/txscript/src/opcodes/mod.rs): `OP_DUP`, `OP_BLAKE2B`, `OP_EQUALVERIFY`, `OP_CHECKSIGMLDSA` are implemented.
- [`crypto/txscript/src/lib.rs`](https://github.com/qaspa-org/qaspa/blob/d32b0316c63b20b87f9bd3341f498c777317cc72/crypto/txscript/src/lib.rs): `MAX_SCRIPT_ELEMENT_SIZE=2500`, `MAX_SCRIPTS_SIZE=10000`; `OP_CHECKSIGMLDSA` currently accepts exactly ML-DSA-44 key/signature lengths and calls the existing transaction sighash.
- **ML-DSA verification cache/performance:** the current `check_mldsa_signature` parses the 1,312-byte public key and 2,420-byte signature and calls `mldsa_verify` on every execution; unlike the Schnorr/ECDSA path, it does not use the existing signature cache (whose key type is currently secp256k1-specific). Do not assume duplicate ML-DSA checks are cached. Benchmark decode+verify cost and worst-case block/mempool load on minimum supported hardware; calibrate `mass_per_sig_op` accordingly. If a cache is later added, it must be bounded and memory/DoS-tested because ML-DSA cache entries are large.
- [`crypto/txscript/src/standard.rs`](https://github.com/qaspa-org/qaspa/blob/d32b0316c63b20b87f9bd3341f498c777317cc72/crypto/txscript/src/standard.rs): direct ML-DSA P2PK script is 1,316 bytes; ScriptHash is generic; stealth is script version 16.
- [`crypto/txscript/src/script_class.rs`](https://github.com/qaspa-org/qaspa/blob/d32b0316c63b20b87f9bd3341f498c777317cc72/crypto/txscript/src/script_class.rs): address/script classification currently recognizes PubKey, ECDSA, ML-DSA, ScriptHash and legacy Stealth.
- [`crypto/addresses/src/lib.rs`](https://github.com/qaspa-org/qaspa/blob/d32b0316c63b20b87f9bd3341f498c777317cc72/crypto/addresses/src/lib.rs): address versions 0, 1, 2, 8 and 16 exist; version 3 is currently unused; payload vector already supports 1,312 bytes.
- [`wallet/keys/src/keypair_mldsa.rs`](https://github.com/qaspa-org/qaspa/blob/d32b0316c63b20b87f9bd3341f498c777317cc72/wallet/keys/src/keypair_mldsa.rs): ML-DSA key generation and direct address construction exist, but the normal wallet transaction signer is not an ML-DSA signer.
- [`wallet/core/src/tx/generator/signer.rs`](https://github.com/qaspa-org/qaspa/blob/d32b0316c63b20b87f9bd3341f498c777317cc72/wallet/core/src/tx/generator/signer.rs): standard signer stores 32-byte secp256k1 private keys and calls the legacy `sign_with_multiple_v2`; it does not sign ML-DSA transaction inputs.
- [`wallet/core/src/account/variants/mldsa_master.rs`](https://github.com/qaspa-org/qaspa/blob/d32b0316c63b20b87f9bd3341f498c777317cc72/wallet/core/src/account/variants/mldsa_master.rs): ML-DSA master account signs master/delegation messages, not ordinary UTXO transaction inputs. A dedicated ML-DSA transaction signer and integration with wallet input selection/signing are required.
- [`crypto/mldsa/src/master.rs`](https://github.com/qaspa-org/qaspa/blob/d32b0316c63b20b87f9bd3341f498c777317cc72/crypto/mldsa/src/master.rs): the public deterministic derivation API requires a 48-byte `MasterSeed`, then derives a 32-byte ML-DSA seed using HKDF-SHA3-512 and fixed info `kaspa.mldsa.master`. A per-invoice HD design must first derive a unique 48-byte child MasterSeed with a separate Qaspa invoice domain and unambiguous network/account/index encoding; do not pass a 32-byte output to the existing API.
- [`mining/src/mempool/check_transaction_standard.rs`](https://github.com/qaspa-org/qaspa/blob/d32b0316c63b20b87f9bd3341f498c777317cc72/mining/src/mempool/check_transaction_standard.rs): standard scriptSig cap is 2,500 bytes; direct ML-DSA has a 2,466-byte input estimate and all other classes fall back to 148 bytes.
- [`consensus/core/src/mass/mod.rs`](https://github.com/qaspa-org/qaspa/blob/d32b0316c63b20b87f9bd3341f498c777317cc72/consensus/core/src/mass/mod.rs): actual input size includes 36-byte outpoint, 8-byte script length, script bytes and 8-byte sequence; transient mass is serialized-size based.
- [`wallet/core/src/tx/mass.rs`](https://github.com/qaspa-org/qaspa/blob/d32b0316c63b20b87f9bd3341f498c777317cc72/wallet/core/src/tx/mass.rs): unsigned-signature estimate uses a 66-byte generic signature constant and dust uses a 148-byte input assumption; it needs PQ-specific accounting.
- [`consensus/src/processes/coinbase.rs`](https://github.com/qaspa-org/qaspa/blob/d32b0316c63b20b87f9bd3341f498c777317cc72/consensus/src/processes/coinbase.rs): coinbase validates miner ScriptPublicKey length against a configurable maximum; current Qaspa audit identifies 150 bytes.
- [`consensus/core/src/network.rs`](https://github.com/qaspa-org/qaspa/blob/d32b0316c63b20b87f9bd3341f498c777317cc72/consensus/core/src/network.rs), [`consensus/core/src/config/params.rs`](https://github.com/qaspa-org/qaspa/blob/d32b0316c63b20b87f9bd3341f498c777317cc72/consensus/core/src/config/params.rs), [`consensus/core/src/config/genesis.rs`](https://github.com/qaspa-org/qaspa/blob/d32b0316c63b20b87f9bd3341f498c777317cc72/consensus/core/src/config/genesis.rs) and [`crypto/addresses/src/lib.rs`](https://github.com/qaspa-org/qaspa/blob/d32b0316c63b20b87f9bd3341f498c777317cc72/crypto/addresses/src/lib.rs): current MAINNET_PARAMS still use Kaspa NetworkId, genesis and DNS seeders; Qaspa HRP is an alias to Prefix::Mainnet, not a unique network identity.
- [`wallet/core/src/tx/generator/stealth_signer.rs`](https://github.com/qaspa-org/qaspa/blob/d32b0316c63b20b87f9bd3341f498c777317cc72/wallet/core/src/tx/generator/stealth_signer.rs) and `crypto/stealth`: legacy stealth uses secp256k1 and Schnorr; not PQ-safe. Flutter also contains legacy stealth receive/send screens; they must not be presented as PQ-safe on mainnet. CLI remains the initial wallet UX.
- `services/indexer/stealth_enricher.py`, Go API, Explorer and Pool: current stealth integration parses the legacy 66-byte ECDH output and must be kept separate.
- [`services/socket/sockets/stealth.py`](https://github.com/qaspa-org/qaspa/blob/d32b0316c63b20b87f9bd3341f498c777317cc72/services/socket/sockets/stealth.py): currently emits aggregate stealth counts/amounts only; preserve only aggregate public statistics, never invoice ownership or private wallet subscription data.
- [`services/faucet/src/features/claim/infrastructure/kaspa/tx_builder.rs`](https://github.com/qaspa-org/qaspa/blob/d32b0316c63b20b87f9bd3341f498c777317cc72/services/faucet/src/features/claim/infrastructure/kaspa/tx_builder.rs): current transaction builder uses secp256k1 `Keypair` and legacy signing. [`key_manager_impl.rs`](https://github.com/qaspa-org/qaspa/blob/d32b0316c63b20b87f9bd3341f498c777317cc72/services/faucet/src/features/keys/infrastructure/key_manager_impl.rs) also contains placeholder address derivation. Both are mainnet blockers for PQ faucet payouts.

These findings are from source inspection, not from a compiled implementation of the proposed 37-byte script.

---

## 13. Research references

- FIPS 204, Sections 3.4 and 6.2 — hedged vs deterministic ML-DSA signing and context handling: https://nvlpubs.nist.gov/nistpubs/FIPS/NIST.FIPS.204.pdf  
- RFC 9882, Security Considerations — hedged signing and side-channel/fault guidance: https://www.rfc-editor.org/rfc/rfc9882.html  
- RustCrypto `ml-dsa 0.1.2` `Signer` and `RandomizedSigner` API documentation: https://docs.rs/ml-dsa/0.1.2/ml_dsa/  
- NIST IR 8547 (October 2026), Transition to Post-Quantum Cryptography Standards: https://csrc.nist.gov/pubs/ir/8547/final  
  Current transition guidance and ML-DSA category/RBG-strength qualification; in particular, ML-DSA-44's category is reduced when the RBG security strength is below 192 bits.  
- RustCrypto `ml-dsa 0.1.2` API and security warning: https://docs.rs/ml-dsa/0.1.2/ml_dsa/  
  The crate documents FIPS 204 final support and explicitly states that the implementation has not been independently audited.  
- NIST FIPS 204 — ML-DSA: https://csrc.nist.gov/pubs/fips/204/final  
  Standard signature algorithm. NIST's 2026-07-31 planning note points to current errata/potential updates; review before suite freeze.
- NIST FIPS 203 — ML-KEM: https://csrc.nist.gov/pubs/fips/203/final  
  Standard KEM; not needed for an interactive one-time invoice.
- NIST SP 800-227 — Recommendations for Key-Encapsulation Mechanisms: https://csrc.nist.gov/pubs/sp/800/227/final  
  Relevant to a future KEM-based reusable/non-interactive payment code.
- RFC 9964 — ML-DSA for JOSE/COSE: https://www.rfc-editor.org/rfc/rfc9964.html  
  Lists ML-DSA key/signature sizes and highlights bandwidth implications.
- RFC 9936 — ML-KEM in CMS: https://www.rfc-editor.org/rfc/rfc9936.html  
  Notes RNG, side-channel and key-separation requirements; do not use KEM intermediate values directly.
- RFC 9958 — Post-Quantum Cryptography for Engineers: https://www.rfc-editor.org/rfc/rfc9958.html  
  Explains KEM binding, authentication and replay considerations.
- ERC-8441 — Hybrid post-quantum stealth address: https://ercs.ethereum.org/ERCS/erc-8441  
  Useful comparison for PQ discovery; spend remains secp256k1 ECDSA, so not a drop-in for Qaspa.
- BIP-352 — Silent Payments: https://bips.dev/352/  
  Reusable static payment codes without interaction, but relies on secp256k1 ECDH and additive public-key tweaks.
- BIP-47 — Reusable Payment Codes: https://bips.dev/47/  
  Useful UX/notification trade-off reference, not a PQ stealth protocol.
- BIP-321 — Bitcoin URI Scheme: https://bips.dev/321/  
  Modern payment-URI handling reference only; Bitcoin-specific, not a Qaspa standard.
- Kaspa URI scheme proposal — rusty-kaspa issue #127: https://github.com/kaspanet/rusty-kaspa/issues/127  
  Open provisional proposal for `kaspa:` address/amount/label/message/payload URIs; not a finalized or implemented Qaspa URI standard.

### Research conclusion

The one-time key-hash invoice is a smaller and simpler protocol for the selected interactive receive UX. It avoids a custom ML-DSA key-tweak construction, KEM ciphertext in every payment and new consensus script-version semantics. It does not offer the no-interaction UX of BIP-352. A future reusable static PQ payment code remains a separate research task.

---

## 14. Scope and LOC estimate

This is a planning range, not a line-count target. It must be revised after a compiling proof-of-concept.

| Workstream | Production implementation | Tests / integration |
|---|---:|---:|
| Address version + script template/classification | 150–350 | 200–400 |
| CLI invoice/key lifecycle and secure storage | 250–600 | 250–500 |
| PQ signer, signature-script serialization and fee/mass | 250–650 | 300–600 |
| Coinbase/miner reward path | 100–250 | 150–300 |
| Explorer/API/indexer/socket | 300–700 | 350–700 |
| Pool invoice batch payout | 250–600 | 300–650 |
| Faucet + cross-service E2E | 100–250 | 250–500 |
| **Total** | **1,400–3,400** | **1,800–3,650** |

This excludes independent cryptographic audit, upstream merge conflicts, deployment work and any redesign demanded by review. Existing services are restored snapshots, not production-qualified.

---

## 15. Decisions to freeze before Genesis

### Proposed defaults

| Decision | Proposed v1 |
|---|---|
| Privacy target | Receiver unlinkability against chain-only observers |
| Amounts | Transparent |
| Receive UX | One-time invoice |
| Spend algorithm | ML-DSA-44 only |
| Key hash | BLAKE2b-256 of canonical ML-DSA-44 public key |
| Address version | New `PubKeyMLDSAHash`, proposed byte 3 |
| Script version | Existing version 0 |
| Output script | 37-byte DUP/BLAKE2B/hash/EQUALVERIFY/CHECKSIGMLDSA |
| Coinbase | Same compact 37-byte script |
| ML-KEM | Not used in interactive v1 invoices |
| Legacy ECDH/Schnorr stealth v16 | Not PQ-safe; disabled for PQ mainnet claims |
| Pool payout | Batch one-time invoices |
| Confidential amounts | Future consensus upgrade; assume hard fork |
| Static non-interactive payment code | Separate future research |

### Owner decisions / unresolved points

1. **ML-DSA-44 vs ML-DSA-65**
   - Recommended: ML-DSA-44 for Genesis v1 because current consensus already verifies only Level 2 and the signature fits the current 2,500-byte script-element limit.
   - Alternative: ML-DSA-65 for a higher NIST security category, but consensus verification, script-element limits, wallet, fees, benchmarks and tests must all be upgraded before Genesis. Current consensus does not support it.

2. **Qaspa address prefix / HRP**
   - Recommended: finalize a canonical Qaspa mainnet prefix alongside the independent NetworkId/genesis work.
   - Alternative: keep current Kaspa canonical HRP and accept Qaspa as an alias. This is less clear for an independent chain and should be a deliberate brand/network decision.

3. **Invoice expiry**
   - Recommended: wallet/pool advisory expiry only; never a consensus invalidation. Late on-chain payment remains spendable.
   - Alternative: no expiry field at all; simpler but less useful for pool batches.

4. **Pool payout batching**
   - Recommended: miners pre-generate batches of one-time invoices; pool stores public descriptors only and atomically consumes each once.
   - Alternative: pool asks the miner for a fresh invoice for every payout; simpler initial code but requires online miner wallet interaction and hurts offline miners.

5. **Mainnet-wide PQ policy**
   - **A. Strict PQ-only (recommended if every spendable Qaspa coin must be quantum-resistant):** consensus rejects all non-PQ spendable outputs and legacy spend paths from Genesis; only approved chain-bound/context-bound ML-DSA spend templates are allowed. Generic ScriptHash is disabled unless a PQ-only redeem-script policy is reviewed. PQ multisig is deferred. Explicitly approved unspendable data outputs may remain.
   - **B. Mixed cryptography:** classical PubKey/Schnorr/ECDSA, generic ScriptHash and legacy stealth may remain spendable, but wallets/Explorer must label them as non-PQ and product claims must say only that Qaspa supports PQ-protected outputs, not that every coin is quantum-resistant.
   - This is a material compatibility/product decision. Do not mix the policies or leave a legacy spend path accidentally enabled.

6. **Sighash domain separation — mandatory before independent Genesis**
   - The current `calc_schnorr_signature_hash` implementation serializes transaction context (including the previous ScriptPublicKey/version and amount) into the generic BLAKE2b `TransactionSigningHash` domain (the hasher macro's literal domain tag is `TransactionSigningHash`), but it does not bind a unique Qaspa chain identifier or an ML-DSA-specific signature domain.
   - **Required v1 rule:** define a versioned Qaspa transaction-signing domain that commits to a unique immutable chain ID (not merely the HRP or network label), the signature algorithm/suite (ML-DSA-44), the sighash version/type, and the existing transaction/input context. The chain ID must be part of the actual signed preimage and independently checked by every verifier; metadata-only separation is insufficient.
   - Apply the same canonical preimage in wallet signer, consensus verifier, PSKT/offline signing and any service-side signer. Publish cross-language known-answer vectors.
   - Add replay tests proving that an otherwise byte-identical transaction signed for Qaspa is rejected on Kaspa and on a second Qaspa network with a different chain ID; also test that changing the suite/domain/version invalidates the signature.
   - Do not reuse the legacy generic sighash unchanged for Genesis merely because the previous script and amount are committed. This is a consensus-format change and must be frozen before genesis parameters are generated.

7. **Canonical invoice/payment URI**
   - Recommended: after selecting the independent Qaspa HRP/network identity, define a `qaspa:` URI wrapping the canonical one-time address with strictly parsed optional amount, label/message, expiry and invoice ID. Use RFC 3986 percent-encoding, explicit denomination/precision, duplicate-field rejection, and required/optional extension semantics. Require explicit payer confirmation and never fetch remote payment instructions in v1.
   - Alternative: ship the Bech32 address only in Genesis v1 and defer amount/label/expiry URI metadata to a wallet UX update. This is simpler and avoids freezing an application protocol before the chain identity is chosen.
   - The existing upstream `kaspa:` URI proposal is still an open provisional issue, not an implemented or finalized Qaspa standard. Do not silently inherit the `kaspa:` scheme for an independent Qaspa chain.

8. **Chain ID derivation**
   - **A. Derive the replay domain from the final genesis block hash:** simplest if every Qaspa network instance is guaranteed to have a unique genesis hash.
   - **B. Define an explicit 32-byte immutable chain ID before genesis construction and commit it in genesis metadata/parameters:** recommended if importing a state snapshot or operating multiple networks with similar genesis state. Use the same value in P2P, RPC and transaction signing.
   - NetworkId and HRP are not substitutes for this cryptographic identifier.

9. **Invoice-key recovery strategy**
   - **A. Random ML-DSA keypair per invoice, encrypted and journaled before export (recommended for v1):** simplest, avoids a custom HD derivation/counter protocol, but every outstanding and historical unspent invoice key must be included in encrypted backups.
   - **B. Deterministic per-invoice derivation from the wallet MasterSeed:** easier recovery and batch generation, but requires a versioned domain-separated KDF, exact network/account/index encoding, rollback-safe counters, cross-language vectors and careful seed-copy/zeroization handling.
   - Do not derive every invoice directly from the existing `kaspa.mldsa.master` KDF; reusing one MasterSeed with that helper produces the same keypair.

10. **Context-bound ML-DSA opcode compatibility**
   - **A. Add a distinct Qaspa v1 opcode (recommended):** preserve the legacy `OP_CHECKSIGMLDSA` semantics for existing/test-only paths and introduce `OP_CHECKSIGMLDSA_QASPA_V1` with fixed context and chain-bound sighash. Candidate byte `0xc4` is currently an invalid placeholder, but it must not be reserved until the full opcode map and script-version compatibility are reviewed.
   - **B. Redefine the existing `OP_CHECKSIGMLDSA` semantics in the independent Qaspa Genesis:** avoids a second opcode but changes the meaning of an existing script byte. All legacy direct-ML-DSA outputs must be disabled or migrated so no empty-context/unbound path remains spendable.
   - Recommendation: A, because it makes the security boundary explicit and avoids silently changing legacy opcode semantics.

11. **Public-key commitment digest length**
   - **A. Keep BLAKE2b-256 (recommended only as the compact prototype):** preserves the 37-byte output and current 32-byte address payload. It requires independent quantum second-preimage/substitution analysis before making a Category 2 end-to-end claim.
   - **B. Use a 64-byte BLAKE2b-512 commitment:** increases the output script to 69 bytes and address payload to 64 bytes, still below the current 150-byte coinbase script limit, but needs a 64-byte hash opcode/template and updated address/standardness/indexer vectors. This is not a drop-in change because current `OP_BLAKE2B` emits 32 bytes.
   - Do not freeze this digest choice or equate the hash's generic quantum work factor with ML-DSA's NIST security category until an independent cryptographic review defines the target.


### Standard PQ transaction input count — policy/performance decision

The new signature script is exactly 3,739 bytes in the VM PoC: 2,421-byte signature+sighash-type plus its 3-byte push prefix, and a 1,312-byte public key plus its 3-byte push prefix. The transaction input framing used by the consensus mass estimator adds 52 bytes (36-byte outpoint + 8-byte signature-script length + 8-byte sequence). The current transient-mass factor is 4 and the standard transaction mass cap is 100,000.

I verified the actual `consensus/core/src/mass/mod.rs` formula and added `test_mldsa_key_hash_invoice_transient_mass_boundary` on this PR branch. With one ordinary 34-byte output, empty payload and one sigop per input, the consensus mass calculator gives:

| PQ inputs | Estimated serialized size | Compute mass | Transient mass |
|---:|---:|---:|---:|
| 1 | 3,937 | 4,809 | 15,748 |
| 2 | 7,728 | 9,400 | 30,912 |
| 3 | 11,519 | 13,991 | 46,076 |
| 4 | 15,310 | 18,582 | 61,240 |
| 5 | 19,101 | 23,173 | 76,404 |
| 6 | 22,892 | 27,764 | 91,568 |
| 7 | 26,683 | 32,355 | 106,732 |

This confirms that six inputs fit under the current 100,000 standard transient-mass cap in this minimal shape, while seven exceed it. Additional outputs, payload or larger scripts reduce the practical input count. The 37-byte previous-output script also occupies exactly one UTXO plurality unit (63 fixed bytes + 37 script bytes = 100 bytes), which is a substantial improvement over the 1,316-byte direct ML-DSA output.

- **A. Keep current 100,000 cap (recommended initially):** smaller mempool/DoS surface, but wallets must consolidate no more than six PQ inputs in this minimal transaction shape and batch operations need chunking. The wallet must calculate actual transaction mass rather than hard-code six as a universal maximum.
- **B. Raise standard transaction mass (e.g. 200,000) after benchmarks:** allows more PQ inputs per transaction but increases per-transaction transient memory and validation work; requires load tests, fee review and explicit anti-DoS analysis.

Do not raise the consensus block mass or standard transaction cap simply to hide the 3.7 KB signature-script cost. Measure first. The added unit test validates the mass formula and rough boundary only; it does not establish mempool relay, contextual storage mass, wallet fees or live block inclusion.

### Independent Qaspa chain identity — critical Genesis blocker
The current `GENESIS` constant in the inspected source is inherited from Kaspa mainnet. The launch plan must decide whether Qaspa starts from a new genesis state or imports a snapshot of an existing chain state. This affects the PQ policy: an imported state may contain outputs created under Schnorr/ECDSA or generic scripts, so a strict PQ-only spend rule needs a defined transition or migration treatment for those outputs.


The inspected canonical source currently configures:
- `MAINNET_PARAMS.net = NetworkId::new(NetworkType::Mainnet)`;
- the original Kaspa mainnet `GENESIS` constant;
- Kaspa-operated DNS seeders;
- `qaspa` HRP parsing as an alias to the same `Prefix::Mainnet` enum used by `kaspa`;
- no dedicated Qaspa variant in `NetworkType` or `NetworkId`.

Consequently, a Qaspa HRP alias is not proof of a separate network. Before any independent public Qaspa mainnet launch, choose an explicit identity/replay-protection design:

**A. Dedicated Qaspa network type and address prefix (recommended)**
- Add a first-class Qaspa mainnet identity to network configuration and address prefixes.
- Define a Qaspa genesis block and unique network parameters.
- Configure Qaspa P2P ports/handshake and DNS seeders.
- Bind transaction signatures to the Qaspa chain ID in the signing hash before Genesis, with cross-chain replay tests.
- Update RPC, wallet, CLI, WASM, Explorer, API, indexer, pool and faucet.

**B. Network-ID suffix / custom chain-id extension**
- Keep shared network-type enums but introduce a unique, consensus-authenticated chain identifier and a distinct HRP.
- Ensure P2P handshake, RPC and transaction signing all use that same identifier.
- This may reduce enum/API changes but still requires protocol changes; merely using `mainnet-N` in UI/config is insufficient unless every boundary validates it.

**Do not launch with only the current `qaspa` string alias.** This decision is independent of the PQ invoice script and is a prerequisite for an independently operated Qaspa mainnet.

**Chain-ID derivation must also be frozen before Genesis:** 
- **A. Derive from the final genesis block hash** (optionally domain-separated with a fixed Qaspa tag). This is simple and deterministic, but two networks that intentionally share the same genesis state/hash also share the replay domain unless another unique value is included.
- **B. Define an explicit 32-byte immutable Qaspa chain ID before genesis construction and commit it in genesis metadata/parameters; use the exact value in P2P handshake, RPC server info and ML-DSA signing preimage.** This supports an imported state snapshot or multiple Qaspa networks with similar genesis state, but requires a canonical generation/commitment rule and test vectors.

**Recommendation:** B if imported state or same-genesis test networks remain possible; A is acceptable only if the final genesis hash is guaranteed unique for every network instance and all clients use that hash as the signing domain. Do not derive the chain ID from a mutable network label or HRP.

**Owner decision — chain lineage**
- **A. New independent Genesis:** clean supply/emission start, no inherited legacy outputs, and a simpler path to strict PQ-only policy.
- **B. Import an existing Kaspa state snapshot:** preserves existing history/distribution, but requires an explicit transition policy for legacy Schnorr/ECDSA outputs before strict PQ-only spending can be enforced.

### Mainnet-wide PQ policy — critical owner decision

The invoice output itself is PQ-only, but the current Qaspa script engine still supports classical Schnorr/ECDSA outputs and generic ScriptHash scripts. If mainnet continues to accept and spend those paths, Qaspa cannot honestly claim that **all spendable funds on the network** are post-quantum protected. It can only claim that the new `PubKeyMLDSAHash` outputs are PQ-protected.

Two policy choices:

**Consensus enforcement finding:** the inspected [`tx_validation_in_isolation.rs`](https://github.com/qaspa-org/qaspa/blob/d32b0316c63b20b87f9bd3341f498c777317cc72/consensus/src/processes/transaction_validator/tx_validation_in_isolation.rs) currently checks output count and maximum ScriptPublicKey length, but does not reject classical/non-standard output classes. The mempool's standardness check is not a consensus rule and can be bypassed by block producers. Therefore strict PQ-only must add an activation-gated **consensus output policy** (including the miner ScriptPublicKey parsed from coinbase payload in [`coinbase.rs`](https://github.com/qaspa-org/qaspa/blob/d32b0316c63b20b87f9bd3341f498c777317cc72/consensus/src/processes/coinbase.rs)), not merely change wallet defaults or mempool policy. It must reject classical Schnorr/ECDSA, generic ScriptHash, legacy stealth and arbitrary spend scripts at consensus validation. Test block acceptance/rejection across the activation boundary and ensure no miner can create an output that wallets cannot spend with ML-DSA.

**A. Strict PQ-only mainnet (recommended if “quantum resistance is mandatory” means every coin)**
- Mainnet consensus permits only approved ML-DSA spend templates for every spendable output; reject all other spendable output classes and legacy spend paths at consensus, not merely in mempool policy.
- Explicitly approved unspendable data outputs (e.g. OP_RETURN-style outputs) may remain allowed where required, provided they cannot create a spendable UTXO or bypass value/consensus validation.
- Direct `PubKeyMLDSA` and `PubKeyMLDSAHash` are allowed only if both use the same chain-bound, context-bound ML-DSA spend domain; otherwise the legacy direct-P2PK path must be disabled for mainnet.
- Schnorr/ECDSA spend paths and legacy script-version-16 stealth are disabled on mainnet.
- Generic ScriptHash/P2SH is disabled unless a PQ-only redeem-script policy is formally specified and validated.
- PQ multisig is deferred until a reviewed PQ multisig design exists.
- Testnet/devnet may retain legacy paths for migration and compatibility testing.
- This is a stronger mainnet consensus restriction and must be implemented/tested before Genesis; it may reduce compatibility with existing Kaspa tooling.

**B. Mixed-cryptography mainnet**
- Existing Schnorr/ECDSA and generic ScriptHash paths remain available.
- The new invoice output is individually PQ-protected.
- Wallets default to PQ outputs, but users can still create/receive classical outputs.
- Product claims must say “Qaspa supports post-quantum protected outputs”, not “all Qaspa funds are quantum-resistant”.
- The Explorer and wallet must clearly label legacy/classical outputs.

**Recommendation:** A, given the project's stated mandatory PQ objective. But it affects multisig, generic script, address compatibility and possibly upstream transaction tooling, so it must be explicitly approved before the consensus policy is frozen.

**Final rule:** do not call the v1 design implemented or audited until the 37-byte script, real ML-DSA spend, exact fee/mass, coinbase payout, wallet restore, pool payout and multi-node E2E all pass and an independent cryptographic reviewer approves the construction.


## Owner decision matrix — ranked engineering options (estimates, not facts)

The scores below are an engineering assessment to help choose scope. They are not cryptographic proof or a commitment. **Complexity**: 1 = simplest, 10 = hardest. **Reliability**: 10 = strongest expected operational/protocol reliability after implementation and testing. **Confidence**: 10 = high confidence in the estimate. LOC is a rough implementation + focused-test estimate across the affected Rust/Go/TypeScript/wallet code; it excludes generated bindings, broad refactors, independent audits and deployment operations.

| Decision | Option | Complexity /10 | Reliability /10 | Confidence /10 | Rough LOC | Assessment |
|---|---|---:|---:|---:|---:|---|
| Chain identity | **A. Dedicated immutable 32-byte ChainId + first-class Qaspa network type/HRP** | 9 | 10 | 8 | 800–1,500 | Strongest independent-chain boundary; touches consensus, P2P, RPC, address, wallet and services |
| Chain identity | B. Replay domain derived from final genesis hash + dedicated HRP | 7 | 9 | 8 | 450–900 | Smaller surface, but requires a guaranteed unique genesis hash and canonical hash use everywhere |
| Chain identity | C. UI label/HRP alias only | 2 | 1 | 10 | 20–80 | Reject: not a cryptographic replay domain and does not establish an independent chain |
| Mainnet PQ policy | **A. Strict PQ-only consensus from Genesis** | 9 | 10 | 8 | 700–1,400 | Matches “every spendable coin is PQ”; requires activation-gated output and coinbase policy plus migration decision |
| Mainnet PQ policy | B. Mixed classical/PQ with explicit security labels | 5 | 7 | 9 | 250–600 | Easier compatibility; only supports the claim that Qaspa offers PQ-protected outputs |
| Mainnet PQ policy | C. Time-limited legacy transition with a consensus sunset | 10 | 8 | 6 | 1,000–2,000 | Possible migration path, but adds activation, sunset and legacy-UTXO policy complexity |
| ML-DSA suite | **A. ML-DSA-44** | 6 | 8 | 8 | 350–750 | Best v1 size/throughput trade-off; Category 2 claim requires approved RBG strength of at least 192 bits |
| ML-DSA suite | B. ML-DSA-65 | 8 | 9 | 7 | 550–1,100 | Higher category, but larger signatures and coordinated verifier, mass, fees, script and wallet work |
| ML-DSA suite | C. ML-DSA-87 | 9 | 9 | 6 | 750–1,400 | Highest listed category; disproportionate v1 resource cost and larger transaction footprint |
| Invoice-key recovery | **A. Random keypair per invoice + encrypted journal/backup** | 5 | 9 | 8 | 300–700 | Simplest safe v1; every outstanding/unspent invoice key must be durably backed up before export |
| Invoice-key recovery | B. Deterministic per-invoice HD derivation | 8 | 9 | 6 | 600–1,200 | Better batch recovery, but needs a versioned KDF, rollback-safe index and cross-language vectors |
| Invoice-key recovery | C. One reusable receive key/address | 3 | 4 | 9 | 100–250 | Reject for receiver unlinkability: re-use links payments and defeats the one-time invoice goal |
| Payment request | A. Bech32 address only | 3 | 9 | 9 | 50–150 | Lowest-risk Genesis cut; amount/label/expiry remain outside the protocol |
| Payment request | **B. Strictly parsed `qaspa:` URI after ChainId/HRP freeze** | 5 | 8 | 7 | 150–350 | Better UX; metadata is unauthenticated unless a separate signed envelope is designed |
| Payment request | C. Signed merchant request envelope | 8 | 9 | 5 | 500–1,200 | Stronger authenticity, but requires merchant identity, signing-key rotation and a separate protocol |
| Standard transaction mass | **A. Keep 100,000 initially; chunk wallet/pool batches** | 3 | 9 | 9 | 100–250 | Conservative DoS boundary; wallet must calculate actual mass, not hard-code six inputs |
| Standard transaction mass | B. Raise to 200,000 after benchmark/load evidence | 6 | 7 | 6 | 250–550 | More inputs per transaction, but larger transient resource and validation exposure |
| Pool payout invoices | **A. Pre-generate batches; atomically reserve one per logical payout** | 6 | 9 | 8 | 300–700 | Supports offline miners and idempotent retries; pool stores public descriptors only |
| Pool payout invoices | B. Request a fresh invoice online for each payout | 4 | 7 | 8 | 200–450 | Simpler initial state, but payout availability depends on the miner wallet being online |

### Recommended coherent v1 bundle

My current recommendation, subject to owner approval and independent cryptographic review:

1. Dedicated immutable ChainId and first-class Qaspa network identity.
2. Strict PQ-only consensus policy, with an explicit new-genesis decision and no ambiguous imported legacy UTXO transition.
3. ML-DSA-44, hedged signing, fixed non-empty context, Qaspa-specific sighash domain and approved RBG strength documented for Category 2.
4. Random per-invoice keys, encrypted durable journal/backup before invoice export.
5. Address-only receive in the earliest Genesis cut; add the `qaspa:` URI only after HRP/ChainId and parser vectors are frozen.
6. Keep standard mass at 100,000 until benchmark evidence justifies change.
7. Pre-generated invoice batches for Pool, with unique reservation and idempotent payout accounting.

The largest unresolved protocol risk is not the 37-byte output script; it is coordinating the new signing domain/opcode with address, consensus policy, wallet signing, mempool standardness, fees/mass, coinbase reward and all services. Do not begin a broad production implementation until the owner decisions and the independent review scope are clear.


### 7.9 gRPC / wRPC notification parity — required transport verification

Current source review found that `rpc/grpc/server/src/connection.rs` intentionally drops the dedicated `StealthUtxosChanged` and `MasterDelegationExpiringSoon` notifications because the current gRPC protobuf schema has no matching payload. This is a transport difference, but it is **not yet proven to be a stealth-scanning failure**: `wallet/core/src/utxo/processor.rs` explicitly subscribes to both the dedicated stealth scope (wRPC) and wildcard `UtxosChangedScope` (gRPC fallback), then filters the wildcard changes for stealth script version. The same processor calls `on_daa_score_changed` on registered handlers, and the stealth account handles delegation expiry there. These fallback paths must be demonstrated end-to-end rather than inferred from comments.

| Option | Complexity / LOC | Reliability | Confidence | Trade-off |
|---|---:|---:|---:|---|
| **A. Keep current gRPC wildcard UtxosChanged + DAA fallback, add explicit transport E2E** | 3/10 · 100–220 LOC | 8/10 if proven | 7/10 | Recommended smallest path; requires proof that gRPC wildcard events include stealth outputs and reorg removals |
| B. Extend gRPC protobuf + server/client decoders for both dedicated notifications | 6/10 · 350–700 LOC | 9/10 | 8/10 | Strongest explicit parity; adds protocol messages and version compatibility work |
| C. Restrict stealth-wallet sessions to wRPC; fail clearly if gRPC is selected | 3/10 · 100–220 LOC | 8/10 | 7/10 | Smallest transport surface, but excludes gRPC native clients and must be enforced at connection setup |

**Recommended default:** A, provided E2E proves the existing fallback. Required test: connect using gRPC, subscribe through the wildcard scope, create a stealth output, confirm it, process a spend/reorg removal, and assert the wallet's stealth UTXO state and ephemeral-key store update correctly. Also advance DAA through a delegation's `valid_until_daa` boundary and assert expiry/orphan state. If the wildcard notification does not carry stealth outputs/removals, choose B; do not silently rely on a comment. The dedicated `MasterDelegationExpiringSoon` warning is not currently transported over gRPC, so any user-facing warning requirement must be separately implemented or explicitly marked wRPC-only.

### 7.10 RPC cursor bounds must cover every untrusted transport

The current custom RPC wire deserializer for `RpcScriptVersionCursor` now bounds `cursor_key` before allocation: minimum 46 bytes, maximum 10,046 bytes (10-byte script-version/length prefix + at most 10,000 script bytes + 36-byte outpoint). It then validates that the embedded script length matches the canonical key layout. Regression tests cover the public request decoder with `u32::MAX`, direct cursor decode with `u32::MAX`, over-maximum length, embedded-length mismatch, truncated data, and exact minimum/maximum valid keys. This closes the unbounded allocation path in that custom wire decoder.

One transport qualification remains: `RpcScriptVersionCursor` and `GetUtxosByScriptVersionRequest` also derive Serde `Deserialize`, and `cursor_key` is represented as a `Vec<u8>`. Before calling this fully closed, verify that no untrusted JSON/Serde RPC entrypoint can deserialize this request through the derived implementation. If such a path exists, add a bounded sequence/byte visitor applying the same 46–10,046 bounds and embedded-length validation before allocation, with a JSON regression test. Do not assume the custom wire-deserializer tests cover the Serde path.

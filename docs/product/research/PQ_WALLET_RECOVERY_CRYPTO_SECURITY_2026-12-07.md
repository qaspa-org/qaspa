# RQ-02 / RQ-06 / RQ-13 — PQ signing, wallet recovery and irreversibility research

**Research snapshot:** 7 December 2026. **Owners for a decision:** Core C (cryptography and canonical key/signing bytes), Wallet W (durability/backup/operation lifecycle), N (covered mining payout and actual UTXO semantics), product owner (accepted user recovery guarantee). **Status:** unapproved research alternatives, not a second wallet implementation, code change, cryptographic audit, new required CI check, or changes to the accepted wallet delivery.

Read together with the [MVP coordination/criticality matrix](MVP_DECISION_IMPACT_AND_HANDOFFS_2026-12-07.md), [first Kaspa/Qaspa PQ study](KASPA_PQ_ARCHITECTURE_COMPARISON_2026-12-07.md), [second study](KASPA_PQ_DEEP_TRADEOFFS_2026-12-07.md), [Wallet execution](https://github.com/qaspa-org/qaspa/blob/mvp/wallet-storage/docs/product/execution/WALLET_GOAL.md), [actual Wallet PR #37](https://github.com/qaspa-org/qaspa/pull/37) and [C-owned current candidate](https://github.com/qaspa-org/qaspa/blob/mvp/core/docs/protocol/PQ_PAYMENT_V1.md).

## 1. What already exists: no redesign justified merely by new research

Core #33's current B candidate is **ML-DSA-44 / FIPS 204**, 32-byte `ml-dsa-seed` with explicit kind/version/suite, fixed `Qaspa/PQPayment/v1` context, fresh randomized/hedged signer entropy, canonical public key 1,312 B, signature 2,420 B, exact full-message authorization for supported 1–6 inputs/1–2 outputs, canonical 3,739 B witness, ScriptPublicKey v1 with 32-byte public-key commitment and a dev-profile Chain ID. C's `PaymentKey::from_seed` reconstructs; W must consume that API, not serialize internal expanded signing objects or implement its own signer.

**Historical 7 December snapshot: Wallet PR #37 had started.** Its recorded W1 slice replaces in-place truncation with temp-write/file fsync/atomic rename/directory fsync for Linux local profiles, uses a stable `flock` lock and an uncertain-write state, serializes writes and tests crash boundaries. The author reports 191 wallet-core tests PASS for the W1 tested source in Linux Docker and macOS development. These are **reported test results**, not independently reproduced by this research; W1 evidence does not by itself establish H2 covered-key backups or H4 funded restore/spend. At that snapshot, the same PR also contained an in-progress W2 `wallet/core/src/storage/payment_keys.rs` typed payment inventory; do not describe W as “not started”.

**Current source-specific boundary to retain:**
- `PaymentKeyRecord` carries material kind/version/suite, seed, public commitment, role, batch and allocation state. `reconstruct()` verifies the actual public key's commitment after `from_seed`.
- Immutable `KeyBatch` binds Chain ID and identities of generated keys; `Coverage` includes an export digest/verification and separate user **declared custody**. A local file write alone is not independent backup availability.
- Imported stale backup retires still-fresh keys from future allocation and preserves their ability to be scanned/spent; an older backup cannot infer that an “unused” address was never issued later.
- The authoritative wallet uses existing encrypted payload/cache; other history/export paths are not a replacement for funds-key ownership or unresolved signed-operation records.
- `WalletStorage::STORAGE_VERSION = 0` and encrypted payload `Payload::STORAGE_VERSION = 2` are **different version layers** in the current branch. Do not bump either gratuitously; test old/new import, newer-reader downgrade and cache/export roundtrips for the actual future change. Presence of a version constant is not proof migration is complete.
- Supported controlled signing profile remains native Linux x86_64 devnet; another platform's successful **storage** unit tests do not prove ML-DSA signing on that platform.

Source: [`wallet/core/src/storage/payment_keys.rs` on W](https://github.com/qaspa-org/qaspa/blob/mvp/wallet-storage/wallet/core/src/storage/payment_keys.rs), [`local/wallet.rs`](https://github.com/qaspa-org/qaspa/blob/mvp/wallet-storage/wallet/core/src/storage/local/wallet.rs), [`local/interface.rs`](https://github.com/qaspa-org/qaspa/blob/mvp/wallet-storage/wallet/core/src/storage/local/interface.rs), [wallet recovery plan](https://github.com/qaspa-org/qaspa/blob/mvp/wallet-storage/docs/product/details/WALLET_RECOVERY.md). Confirm exact head SHA before changing any Rust contract; those files have active W ownership.

## 2. Distinguish three entirely different “one-time” mechanisms

| Mechanism | What is one-time? | What failure it prevents | What it DOES NOT solve |
|---|---|---|---|
| **ML-DSA payment key** | Not cryptographically one-time. Reuse of key to sign several messages is permitted by FIPS 204. | Ordinary authorization under a strong signature key, if nonce/RNG/context conditions hold | Duplicate payment intent, privacy of reused address, backup omission, RPC truth |
| **One-time receive/invoice address (Qaspa Stage A)** | Fresh recipient destination should be handed to one payer/invoice | Some chain-only receiver linkage under honest private delivery | Does not prevent key from signing twice, common-input clustering, payer knowledge, RPC/IP/amount leakage |
| **Kaspa custom OTS / LMS / XMSS leaf** | A **signing leaf/slot** must never sign two distinct messages | Underlying stateful hash-signature security | Backup/clone and out-of-order signer behavior unless a durable irreversible counter/constrained vault prevents reuse |

This distinction matters for restore: it is safe **cryptographically** to re-derive a stateless ML-DSA key and sign again, but not financially safe to create a *second payment transaction* after an unknown result. An OTS wallet also must not sign a new message with a possibly spent leaf. Do not import Kaspa one-use signing-history apparatus into an ML-DSA wallet unnecessarily; borrow its **crash/rollback negative cases**, not its mandatory irreversible key counter.

**Kaspa primary sources:** [KOC1/KOC2 cryptography and unreviewed reduction](https://github.com/michaelsutton/kaspa-ots-chain/blob/1ceab424d3b043d75af72eef5429f450ce8931d1/docs/cryptography.md), [file-locked one-use wallet](https://github.com/michaelsutton/kaspa-ots-chain/blob/1ceab424d3b043d75af72eef5429f450ce8931d1/docs/wallet.md), [LMS/SLH vault project](https://github.com/aglov413/kaspa-pqv/tree/960d6ed24b8babe08f67d547ad3d3a2ab4121fe8), [XMSS covenant states](https://github.com/biryukovmaxim/kaspa-xmss/blob/e36538f98c08ae7def78de5e66065c96169b69b6/docs/two-script-covenant.md). These are research/experimental schemes, not recommended Qaspa B implementation imports.

## 3. Two valid wallet security properties in conflict

**Property R — recover all funds:** after device loss and clean restore from the declared recovery artifact, the user can reconstruct every private key whose destination could have been exposed and accurately scan an available source for every UTXO (subject to explicit history coverage).

**Property I — isolate compromise:** compromise of one payment-key seed should not yield the other independent payment-key seeds or a master root. A cryptographically independent key inventory offers this property more naturally than one compromised root shared across all accounts.

A single deterministic root is appealing for R, but its theft destroys I; random independent batches improve I but make R dependent on the exact backup coverage time and content. **Neither is universally superior**. The product must choose a clear backup/availability and attacker model rather than count backup words.

**Property S — same-byte pending payment recovery** is separate from both. A hedged ML-DSA signing operation can produce a new valid signature for the same message, resulting in **different witness bytes and possibly a different full hash while maintaining the same canonical txid**. Even if a deterministic wallet can reconstruct every payment key, it cannot reconstruct the original randomized signed byte sequence after loss unless that operation was persistently recorded. The planned W P1-05 exact signed-byte journal and unknown-submission reconciliation remain mandatory in either key derivation model.

## 4. Options for ordinary wallet payment keys (not new approved features)

| Option | Restore and backup guarantees | Theft, gap and multi-device failure modes | Practical implementation effects | Candidate place in roadmap |
|---|---|---|---|---|
| **W0 — independent random keys, bounded verified pre-backed batches (current)** | Explicit exact covered key-set; old batch backup can recover later-issued keys **already inside it**, not later-generated ones. Verified artifact + separately acknowledged off-device custody | A stolen batch backup compromises all keys it contains; one isolated key seed does not derive siblings. A lost newer key is unrecoverable if exposed without coverage (W fails closed). Restoring stale issuance state retires uncertain fresh keys | Current W2 typed inventory/encryption/coverage; file-export/import plus scan. Bounded batch refill, capacity and UX need measured limits | **Current baseline for H2/H4** |
| **W1 — hardened deterministic PRF root → child ML-DSA key seeds** | One backed root might regenerate future/recreated indexed keys. Still must discover indices and reconcile late payment outputs against incomplete history | Root compromise exposes all children; cloned wallets may reuse indices, cached next-index lost on restore, large gaps can lead to incomplete funds discovery; no automatic watch-only public derivation | New cryptographic KDF/spec, chain+purpose+suite+index domain, canonical vectors, account schema, export/import and migration; **not** FIPS 204 out of the box | **RQ-13 only**, before public backup format if owner chooses |
| **W2 — derived batches plus explicit issuance journal** | Root derivation reduces frequency of key-material backup, but journal/scan still needed | If it preserves both backup systems blindly, duplicate authorities and more complex restore; root compromise wider blast radius | Only worth it if one source-of-truth recovery contract can be simplified and proven | Future alternative, not default |
| **W3 — independent random keys with periodic/backlog backup after exposure** | Old artifact misses keys generated later | Silent loss of money after device failure; violates already accepted recovery contract | Fewer backup prompts at the cost of funds safety | **Reject in B** |
| **W4 — noninteractive ML-KEM reusable receive code** | Different requirement: discovery/receive privacy, not ordinary key backup | KEM/AEAD, ciphertext and scan metadata, note recovery, likely on-chain format change | Separate protocol and migration, not first-A wallet-only feature | Outside first A |
| **W5 — OTS/XMSS stateful signing in Wallet** | If old backup rolls leaf index back, scheme may be forgeable even without seed theft | Requires robust hardware/monotonic high-water mark or on-chain singleton covenant; multi-device and crash very hard | Changes consensus/signer/client/backup, and separate external cryptographic audit | Not B |

### Real-world derivation proposals worth comparing (none is Qaspa's adopted derivation)

- [Ethereum proposed ERC-8499](https://ercs.ethereum.org/ERCS/erc-8499) specifies BIP-39→HKDF-SHA512 root and seeds for **SLH-DSA** with strict domain separation, account and key type names. Its inclusion shows where cross-wallet interoperability can fail if two independent wallets choose different “obvious” KDF encodings. It is a **proposal**, and does not set Qaspa ML-DSA-44 policy.
- [Bittensor ML-DSA account candidate](https://www.bittensor.com/docs/design/ml-dsa-accounts-spec) provides concrete BIP39/HKDF-SHA512 profile/role/index derivation, type/version identifiers, hedged signing and explicit wallet compatibility. It is an **application-specific protocol candidate**, not NIST HD wallet standard.
- [Animica's ML-DSA-65 wallet format](https://www.animica.org/blog/hd-derivation-ml-dsa-65-wallets/) and [Shell's PQ-HD documentation](https://www.shell.org/en/docs/pq-crypto) show independently selected hardened HD conventions, with distinct chains, paths and signing semantics. Importing one without an intentionally chosen Qaspa version would strand future cross-client restores.
- [NIST FIPS 204](https://csrc.nist.gov/pubs/fips/204/final) defines deterministic internal key generation from a 32-byte `ξ` seed and randomized signing options; it does **not** standardize `(mnemonic, chain, role, index) → ξ`, mnemonic export, encrypted backup or account discovery. The [NIST PQC FAQ](https://csrc.nist.gov/Projects/Post-Quantum-Cryptography/faqs) and FIPS errata do not change that boundary.
- A [2026 lattice-HD research paper](https://eprint.iacr.org/2026/380) investigates more powerful derivation including public/unhardened properties, but should not be treated as reviewed drop-in library or permission to expose public derivation in B.

### If hardened derivation ever wins, freeze all of these before first public key

`SeedFormatV`, `key/suite`, `chainID/genesis binding`, `purpose/role`, `account`, `change vs receive vs reward`, `child index`, `UTF-8/binary encoding and endianness`, `HKDF/HMAC parameters and domain tags`, `single source for 32-byte ξ`, `canonical pubkey representation`, `commitment digest`, `address version`, `duplicate-index policy`, `persistent reservation`, `maximum gap scan`, `wrong-chain and unknown-version errors`, `backup migration`, `offline/HSM handling`, and golden cross-language vectors. A branch's literal “m/...” spelling does not specify enough entropy/KDF bytes. No unhardened `xpub` equivalence may be presumed for ML-DSA.

**Migration from current W0** cannot derive old independent random keys from a newly selected root. Any later W1 upgrade must **preserve old keys, old backups, their suite/chain identity, late-payment watches and original journal**, even if new payments adopt derivation. No compulsory sweep/token swap is justified by a wallet-only derivation change.

## 5. Newly observed high-impact capacity issue in Wallet #37

**Actual source:** `wallet/core/src/storage/payment_keys.rs` at checked Wallet branch defines `MAX_BATCH_KEYS = 64`, `MAX_INVENTORY_KEYS = 1024` and explicitly says allocated/spent keys are **never removed**; new generation stops at the cap. An approximate record size of ~110 bytes gives ~110 KiB for full key records alone, before encrypted snapshot overhead. These are **current implemented constants**, not merely roadmap placeholders.

**Security value:** prevents unlimited inventory growth and hidden unbounded processing. **Availability risk:** after approximately 1,024 separately generated keys in a single wallet profile, issuing new fresh receive/change/reward/invoice destinations may become impossible even if every coin was spent or the user has a correct old backup. Simple illustrative usage: at **10 fresh keys/day**, 1,024 keys is ~102 days; at **3/day**, ~341 days. These are counts, **not** a forecast of actual consumption; change keys and restored/retired inventory can increase usage. A stale restore intentionally retires uncertain fresh keys, which can accelerate visible exhaustion. The wallet must **never delete an old potentially funded private key merely to make room**.

**Research risk RQ-15, High (availability/long-term UX, potentially Critical if product falsely claims indefinite safe new-address generation).** Decision required **before public wallet capacity/backup behavior is promised**, NOT before current W1/W2 H2 can demonstrate a bounded safe batch. Existing D08–D10, R06/R07/R12 and P1-04/06 own the follow-up; no new package or generic scaling store.

| Option | Safety and UX | Potential rework / trade-off | Recommendation status |
|---|---|---|---|
| **L0: current hard cap + truthful blocked-new-issuance behavior** | Fail closed, existing funds still owned/recoverable; documented limited-use/controlled profile | Unsuitable as indefinite ordinary wallet without a supported rollover story | Safe test/development baseline |
| **L1: raise bounded inventory after measured snapshot/load/backup/scan costs** | Smallest code change, keeps single encrypted authority | Eventually another cap; O(N) whole-wallet decrypt/rewrite, bulk scans, backups | Investigate first with 1k/10k/100k synthetic keys and storage p99 |
| **L2: preserve all old keys in one supported format but split active/archived *views*** | Reduces hot-path cache overhead without losing private keys or watch sets | Must keep historical keys/restoration and late deposits discoverable; export proof, index integrity and atomic migration hard | Consider only if L1 measured problematic |
| **L3: deterministic new-account keys plus safe retention of all old W0 keys** | More scalable recovery seed story if reviewed | Adds root compromise, discovery bounds, migration and two key types; no automatic solution for pending operation journal | RQ-13 decision, not a cap quick fix |
| **L4: multiple independent wallet profiles/accounts on existing storage** | No new crypto, can rotate active wallet deliberately | Bad if hidden from user; old profile backups/late funds must be monitored, UX burden | Explicit user action only, not silent rollover |

**Small release-quality matrix:** generate 64-key batches until cap, exhaust on different allocations, import a stale backup with all 64 original fresh keys, issue late payment to a retired key, restart, verify old funds remain recoverable and new issuance reports actionable refusal; measure 1k/10k/100k retained *test-only* keys for snapshot size/read/write/fsync/decrypt/export/import/scan and concurrent operation latency. No unbounded filesystem stress in CI. Do not add a new database or drop historical keys until an owner-approved bounded solution is needed.

## 6. A 256-bit commitment is not automatically the same security as FIPS 204

**Current B candidate:** domain-separated BLAKE2b-256 over the suite/public key binds on-chain 32-byte `script v1` output to the revealed 1,312-byte ML-DSA public key. Different attacks have different generic quantum costs:

1. **Fixed honest funded target:** given an existing 256-bit commitment, find a different valid signing public key with matching digest. In an ideal uniform fixed-target model, Grover complexity scales around `2^128` hash-oracle queries. The exact valid-key distribution, multiple-target setting and complete signature composition need an independent proof; this is **not a measured attack cost**.
2. **Many already-funded targets:** at T independent targets, the generic search scale can decrease roughly by `sqrt(T)`, assuming target distributions and oracle/access model permit it.
3. **Two adversarially chosen public keys before money is committed:** quantum arbitrary-collision search can have a different (about `2^(256/3)`) idealized query bound. That does **not** mean a funded honest fixed target is immediately breakable at that collision bound.
4. **Signature malleability/context/downgrade:** a public key hash match without a valid *chain/context-bound* signature does not authorize a spend. Unknown suite, wrong chain, mismatched populated prevouts or accepted script versions must fail in C consensus.

Candidate alternative **384-bit public-key commitment** would increase a generic collision margin but change output/fees, every address and the Bech32m length. With current `qaspa-dev1` HRP and 48-byte payload, a version byte plus checksum produces roughly **96-character** representation, over standard Bech32m's usual 90-char ceiling. Verify with the **actual** codec and approved profile. **Do not widen it solely because it sounds safer** before an honest-target/multi-target security review demonstrates why 256 bits is inadequate for the accepted safety claim.

The [NIST FIPS 204](https://csrc.nist.gov/pubs/fips/204/final) assurance applies to the **specified signing algorithm and parameters**, not automatically to our combined `hash(pubkey) + output + chain-bound message + wallet` protocol. Keep independent reviewer evidence for output commitment and script eligibility.

## 7. Signing the whole authorized message: an underappreciated correct choice

**Current #33 design:** use **Pure ML-DSA** on the complete canonical signing message with fixed 18-byte application context; do not externally prehash or silently use inherited classical sighash; OS entropy is required for the hedged signer and error must fail closed. Full transcript binds Chain ID, suite/signing mode, actual ordered input outpoints and authoritative populated scripts/amounts, all output scripts/amounts and transaction context.

[**RFC 9958, Post-Quantum Cryptography for Engineers**](https://www.rfc-editor.org/rfc/rfc9958.html), especially §10.4, cautions that **external hash-then-sign** can reintroduce direct message-collision dependence: ML-DSA already performs internal hash processing. This supports **retaining the current pure-message/context design** rather than simplifying it to `ML-DSA.sign(SHA-256(tx))` for cross-language convenience. Any future HashML-DSA use requires separate reviewed prehash identifier, domain, digest length and version/consensus acceptance contract. Do not silently swap it in.

**Never equate transaction identifiers:**
- Canonical normal `txid` can exclude witness/signature scripts.
- Full transaction hash includes signed/witness content where selected protocol defines.
- Two correct hedged signings may share a normal txid and differ in full bytes; fee/mass finalization also matters.
- **P1-05 original fully signed bytes MUST be persisted before first broadcast**, and timeout/unknown outcome is reconciled/rebroadcast only with identical bytes under current agreed model.
- Reconstructing a key from either W0 or W1 backup **does not** reconstruct an unknown earlier randomized witness or original user consent. A key-only backup cannot truthfully promise recovery of every pending send.

This also helps safe later sponsorship research: changing fee/input/output without new consent under `ALL` is not allowed; KOC2 bounded payment-intent signatures are an **entirely different consensus authorization scheme**, not a wallet-side retry optimization.

## 8. Trustworthy wallet scanning and backup completeness

A wallet cannot prove that an external RPC is honest, complete or current merely by reading an expected Chain ID. Before claiming a clean restore “zero funds”:
- Verify the selected trusted profile/genesis expectations and source transport assumptions.
- Establish declared scan-from-genesis or archive/pruning-point history range; if old output history is unavailable, mark **incomplete/unknown**, not zero.
- Retain key watches for all potentially previously issued addresses, even when restored issuance metadata is stale.
- Preserve stale change keys and mining reward destinations, not only freshly received customer destinations.
- Handle accepted vs observed vs virtual UTXO and maturity: inclusion in a non-accepted block does not create a spendable balance; immature rewards do not become mature by UI time alone.
- Test reconnect/reorg and late payments made to a key from a pre-use backup, plus intentional recovery of the exact source fixture.
- The export must differentiate **recoverable funds keys**, **invoice/customer metadata** and **unresolved outgoing intent**. A file that can decrypt isn't necessarily a complete live-wallet backup.

The same facts must be represented in S's API/Explorer as history coverage and accepted-state provenance. S must not implement a second key store or trustless proof system to satisfy W. W/N/S can use existing RPC/SQL and honest unknown-state errors pending a separately designed light-client proof.

### FIPS 204 security-category qualification is conditional on random-bit generation

**Additional primary-source finding (7 December):** [FIPS 204 §3.6.1](https://csrc.nist.gov/pubs/fips/204/final) requires a **fresh 256-bit keygen seed** from an **approved RBG**; for ML-DSA-44 its security strength **should be at least 192 bits** and **shall be at least 128 bits**. If an approved RBG provides only `128 ≤ strength < 192`, the ML-DSA-44 **claimed category drops from 2 to 1**. The [October 2026 NIST IR 8547](https://csrc.nist.gov/pubs/ir/8547/final) repeats this conditional rating. A Linux `OsRng` interface, successful hedged signature test or seed length **alone does not demonstrate** a validated NIST-approved RBG or certified module. C/W must describe the actual supported entropy/qualification profile and distinguish *algorithm category under its conditions* from an asserted certified product. This is an existing **R04/D05** evidence question, not a new signature suite, new key store or a mandatory stall of W2 H2's controlled development profile.

## 9. Crypto library, secret lifecycle and platform gates

The current RustCrypto `ml-dsa` dependency and W `PaymentKey` API should be treated as a **pinned qualified input**, not a permanently stable in-memory object encoding. It is acceptable to back up a known canonical 32-byte seed if Core's exact `from_seed` and commitment reconstruction are pinned/tested. Do not persist expanded signing key struct bytes, infer suite from installed crate version or truncate expanded bytes into guessed seeds.

Test on every **declared signing platform**: generate → seed export/import → derived public key and commitment equality → full-message hedged sign and deterministic verify → actual node acceptance. Malformed seed/unknown version/wrong chain/RNG failure/wrong amount must fail before exposing destinations or broadcasting. C and W maintain one signer owner, not duplicate `PaymentKey::sign()` transaction assembly. A macOS storage test does not certify Linux-only crypto as functioning on macOS.

**Secret handling:** zeroization, heap copies, encryption/KDF, password cost, external backup custody and hardware attack surface require separate review. FIPS 204 does not certify an encrypted wallet file, disk fsync, trust in a cloud service, or the user's saved mnemonic. A correct NIST signature cannot rescue a lost key or unsafe backup.

## 10. Requested research outcomes, timeline and the right stopping conditions

| Question | Importance | Owner / due moment | Evidence capable of changing the recommendation | Independent implementation may continue |
|---|---|---|---|---|
| **RQ-06 W durability and H2** | **Critical** funds-recovery boundary | W: **before real destination exposure/H2**, H4 later joins N H3 | Real saved key, verified independent covering export/import, allocation barrier and restored funded spend; no skipped tests | W1 atomic writer/review; N software mining; S DB logic |
| **RQ-13 W0 vs deterministic root** | **High** user recovery/compromise balance | C/W: **before public backup format commitment**, not before W1 or current H2 development | Canonical independent KDF vectors, root-compromise threat, gap scan, stale clone, no-missing-funds restore, migration path from W0 | Current W0 batch and storage implementation |
| **RQ-15 1,024-key lifetime cap** | **High** public wallet availability | W + product: **before promising durable everyday wallet scaling**, not a new W1 gate | Actual bounded capacity/snapshot/scan performance and truthful rollover or cap policy; no deleted potentially funded key | W2 bounded H2 demonstration and early merge, W P1-05 operations |
| **RQ-02 fixed target / 384-bit choice** | **Critical** irreversibility of money output | C: **before public B output freeze**, not before draft signer tests | Independent composition argument and exact commitment/Bech32m vectors | Core #33 existing corpus, W/S consumer tests |
| **RQ-14 alternative signatures/zk** | High/critical if unsafe verifier is accidentally money-eligible | C+Sync: strict B **negative output-class tests now**; alternative verifier **future** | Exact signed spend binding, NIST profile, proof-system soundness, side channels, full fees and license review | Core/Wallet current direct ML-DSA path |
| **Stage A key/invoice lifecycle** | High for privacy promise | W/S: **later A**, not B | Same released B binaries, one-time private invoices, reuse/stale metadata and backup scan, no unadvertised privacy claim | B wallet/mining/explorer unaffected |

### Smallest next proof obligations instead of speculative refactor

1. **Wallet W2 within existing PR #37:** finish genuine covered keys, actual exported artifact import verification, wrong-chain/seed negative tests and H2 receipt. Keep capacity bound explicit; no HD derivation or unsafe compaction before owner review.
2. **C/W design review (research only):** specify compromise/recovery threat games for W0 vs candidate root, golden ξ derivation, old-W0 migration impact and expected capacity. Preserve `material kind/version` in records, already present.
3. **W/N H3/H4 join:** one backup-covered payout key from W; N real accepted/mature reward; W clean import then spend. No disposable-key fixture represented as actual backup coverage.
4. **S history validation:** exact amount/ID, accepted-state and pruned-source coverage, no false zero. No new wallet database in S.
5. **Before public release:** decide product capacity envelope and acceptable user backup UX; execute real 10-BPS/reward/multi-key source measurements, not only cryptographic microbenchmarks.
6. **Independent audit:** request a human cryptographic review for the combined 256-bit commitment/ML-DSA authorization, entropy and future upgrade safety. This research note is not such an audit.

**Conclusion:** current Core and W1/W2 direction remains reasonable. A seeded HD wallet could reduce backup friction, but absent formal derivation, multi-device/scan and migration answers it is not unambiguously safer. The newly identified **1,024-key lifetime limit** merits explicit pre-public capacity policy and focused tests, **not** removal of old keys or rewriting current H2. Preserve independent actual Wallet #37 progress and avoid a new wallet subsystem.

## 11. Historical Wallet #37 source re-check — 8 December 2026

At the 8 December review, Wallet #37 was an open candidate at `edc3abde030008399ce777712b2f2384eea62f70`. The observations below preserve that source snapshot. They are superseded for implementation status by §12; do not report these repaired findings as current master defects.

### Confirmed progress

- The earlier spent-input-only false acceptance was fixed: reconciliation no longer marks an operation accepted merely because all inputs are spent.
- The current candidate adds a selected-chain anchor / accepting-block proof and a real two-node conflicting-spend scenario. This is stronger evidence than address-balance heuristics alone.
- The backup path uses create-new semantics and no-clobber publication; do not regress to overwrite/rename behavior that can replace an existing backup.

### Findings open at the historical review

1. **Temporary-file ownership cleanup:** the backup publisher's cleanup path can attempt to remove the random temporary path even when `OpenOptions::create_new` failed and the process did not create/own that file. Cleanup must be conditional on successful creation/ownership. The random suffix makes ordinary collision unlikely; it does not justify deleting a path after a failed exclusive create.
2. **Watch RPC identity:** `pq_watch_connection` establishes a separate watch RPC connection but does not run the same expected chain/genesis identity verification as the primary scan connection. Watch notifications currently trigger scans through the primary connection, so this is not proof of false balances by itself; nevertheless, an unverified watch endpoint can cause cross-network wakeups, stale refresh behavior and denial-of-service. Bind the watch endpoint to the same immutable chain/genesis identity before trusting it as part of the wallet session.
3. **CI path coverage:** `.github/workflows/wallet-stage-b.yml` path filters omit wallet storage files involved in backup publication and payload handling. A change to those files can therefore miss the Stage B workflow that is meant to qualify them.
4. **Exact integrated H4 evidence:** a branch-pair H4 artifact that includes Mining #34's head is not automatically evidence for the final integrated source. The artifact helper and receipt must bind to the exact combined source SHA, with H3/H4 executed against that same source snapshot after the parent changes are integrated.

### Qualification boundary

A passing wallet candidate suite does not by itself close independent cryptographic review, multi-device backup rollback, real selected-chain reorg recovery, or cross-platform signer qualification. Do not claim the public wallet is release-ready until the remaining findings are fixed and H4 evidence is attached to the exact integrated source.

Primary source:
- [Wallet #37](https://github.com/qaspa-org/qaspa/pull/37)
- [Backup publication implementation at inspected head](https://github.com/qaspa-org/qaspa/blob/edc3abde030008399ce777712b2f2384eea62f70/wallet/core/src/storage/local/wallet.rs)
- [Wallet payment reconciliation at inspected head](https://github.com/qaspa-org/qaspa/blob/edc3abde030008399ce777712b2f2384eea62f70/wallet/core/src/wallet/payments.rs)
- [Stage B workflow at inspected head](https://github.com/qaspa-org/qaspa/blob/edc3abde030008399ce777712b2f2384eea62f70/.github/workflows/wallet-stage-b.yml)



## 12. Merged Stage B delivery and remaining recovery — 9 December 2026

Wallet #37 is merged into master as `8956a46979c244ba820c2ec104ebfb38cf13dbb7`; its final PR source is `bf43457dfe0ad85ce7f92493a693ab2ad19b7162`. The earlier `edc3abde` / `222b2723` source reviews and failing test-runtime snapshots are historical.

- The final [Wallet H4 run 48307677962](https://github.com/qaspa-org/qaspa/actions/runs/48307677962) passed with a source-bound Mining H3 join. [Services H5 48313247332](https://github.com/qaspa-org/qaspa/actions/runs/48313247332) passed while consuming that H4 and the retained Mining H3 receipt. These are exact-source sibling-delivery receipts.
- The reviewed source findings were addressed: cleanup follows successful exclusive temp-file ownership; the watch connection verifies expected chain/genesis identity; explicit `NotAccepted` overrides stale-positive UTXO evidence; the public acceptance-evidence bypass is removed; wallet-core changes are covered by the Stage B workflow. The real-node test checks the exact payment transaction's selected-chain acceptance; output/input presence is diagnostic and is not its acceptance oracle.
- The separate combined master qualification at `f294ded87468b69edb025a2bca72f7e541f284b6` has [H3 48314187874](https://github.com/qaspa-org/qaspa/actions/runs/48314187874) **PASS**, [H4 48314188004](https://github.com/qaspa-org/qaspa/actions/runs/48314188004) **FAIL** and [H5 48314188071](https://github.com/qaspa-org/qaspa/actions/runs/48314188071) **FAIL**. After the reward/restore/spend steps, H4's final provenance guard incorrectly compares the combined master SHA with the closed Mining PR's head; H5 consequently has no qualified H4 artifact and fails its required join. The [critical synthesis §2](CRITICAL_RESEARCH_SYNTHESIS_2026-12-08.md) records the exact logs. Fix and requalify this harness path in the implementation follow-up; these failed runs are not integrated PASS and do not establish a production payment failure.
- [Wallet recovery #58](https://github.com/qaspa-org/qaspa/pull/58) owns the remaining P1-04–P1-08/G4 recovery acceptance. [Services #55](https://github.com/qaspa-org/qaspa/pull/55) owns its G7/G8/G9 follow-up. The 64-key batch / 1,024-key inventory and Linux-only payment-signing boundary still constrain public product promises.

A merged, tested bounded delivery is not a declaration that all wallet recovery, independent crypto assurance or public release gates are complete. The package-trial aggregate at the final Wallet source also included a cancelled macOS TLS job; it must not be described as fully green. Use the [Stage B integration/recovery Goal](../execution/NETWORK_RECOVERY_RELEASE_GOAL.md) and current execution receipts for remaining acceptance.

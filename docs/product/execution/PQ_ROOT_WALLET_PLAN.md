# PQ root wallet before Mainnet — bounded implementation and qualification plan

**Owner decision, 13 December 2026:** implement and qualify mnemonic/root recovery before monetary Mainnet. Not a prerequisite for the first operational Testnet or the current #90 integration. Keep existing random-key PQ profiles and their backups usable. This is a planning-only change, not implementation, an external audit or public launch authorization. The owner selected the goal and timing; the detailed KDF, namespace, storage and recovery UX below are engineering proposals to freeze after review and evidence.

**Authority:** [Decision Register](../DECISION_REGISTER.md), [owner directions](../OPEN_DECISIONS.md), [wallet contract](../details/WALLET_RECOVERY.md), [Phase 1](../phases/PHASE_1_PQ_WALLET.md), [upgrade compatibility](../UPGRADE_COMPATIBILITY.md), [launch checklist](../LAUNCH_READINESS_CHECKLIST.md). Use existing D08–D10/D19, RQ-13/RQ-15, P1-04–P1-08 and G4/H2/H4. Wallet W owns the increment, C reviews the KDF/crypto contract, N supplies the actual qualified profile, S consumes actual wallet-format support in the existing release manifest. No new D-item, package ID, generic framework or testnet gate. Follow AGENTS.md and existing review rules.

## 1. Current source inventory and reuse

Inspected master ab0b29e8b34604903d37ed67c780f580dd5bfb31 and open #90 1eeccf30fda50a09b5ab2b4825404e30c75cac48; the latter is a candidate, not merged or fully qualified. Recheck the actual selected integration source at implementation intake. #94 is a monetization-only memo, not this wallet implementation. Keep the work separate.

| Existing source at #90 candidate | Reuse / restriction |
|---|---|
| [BIP39 mnemonic](https://github.com/qaspa-org/qaspa/blob/1eeccf30fda50a09b5ab2b4825404e30c75cac48/wallet/bip32/src/mnemonic/phrase.rs), [Seed](https://github.com/qaspa-org/qaspa/blob/1eeccf30fda50a09b5ab2b4825404e30c75cac48/wallet/bip32/src/mnemonic/seed.rs) | English wordlist, entropy/checksum encoding, parser and BIP39 conversion. Existing helper accepts 12/24 words; new PQ mode accepts exactly 24. Review normalization and fallible entropy separately. |
| [BIP32 crate](https://github.com/qaspa-org/qaspa/blob/1eeccf30fda50a09b5ab2b4825404e30c75cac48/wallet/bip32/Cargo.toml), [account scan](https://github.com/qaspa-org/qaspa/blob/1eeccf30fda50a09b5ab2b4825404e30c75cac48/wallet/core/src/account/mod.rs) | Classical extended keys/derivation depend on secp256k1. Borrow patterns, not BIP32 key arithmetic, xpub, default account IDs or output semantics. |
| [Existing ML-DSA master helper](https://github.com/qaspa-org/qaspa/blob/1eeccf30fda50a09b5ab2b4825404e30c75cac48/wallet/keys/src/keypair_mldsa.rs), [master account](https://github.com/qaspa-org/qaspa/blob/1eeccf30fda50a09b5ab2b4825404e30c75cac48/wallet/core/src/account/variants/mldsa_master.rs) | Already derives an old delegation/anchor master seed with HKDF-SHA3-512 from BIP39. Reuse reviewed dependencies/patterns, not its domain, anchor authority or generic signer. |
| [PaymentKey](https://github.com/qaspa-org/qaspa/blob/1eeccf30fda50a09b5ab2b4825404e30c75cac48/crypto/mldsa/src/payment.rs) | Existing fallible supported-host generation and reconstruction via from_seed(32 bytes), canonical commitment, ML-DSA-44, hedged signing. No new signature primitive. |
| [PaymentKeyInventory](https://github.com/qaspa-org/qaspa/blob/1eeccf30fda50a09b5ab2b4825404e30c75cac48/wallet/core/src/storage/payment_keys.rs) | Existing material tuple kind 1/version 1/suite 1, 64-key batch, roles, exact coverage, retired keys, operation originals and retry scope. #90 implements candidate 2,048 retained keys and 2,048 records; do not claim unlimited capacity or qualification from code. |
| [Payload](https://github.com/qaspa-org/qaspa/blob/1eeccf30fda50a09b5ab2b4825404e30c75cac48/wallet/core/src/storage/local/payload.rs), [cache](https://github.com/qaspa-org/qaspa/blob/1eeccf30fda50a09b5ab2b4825404e30c75cac48/wallet/core/src/storage/local/cache.rs), [native store](https://github.com/qaspa-org/qaspa/blob/1eeccf30fda50a09b5ab2b4825404e30c75cac48/wallet/core/src/storage/local/interface.rs) | Outer container 0, payload writer 3; legacy 0/1 have no PQ inventory; PQ payloads 2/3 read. Cache independently encrypts inventory. Reuse same profile lock/writer, atomic replace, uncertain-write lockout, isolated import/export and validation. Root must round-trip through that authority, not only an outer struct. |
| [Payment flow](https://github.com/qaspa-org/qaspa/blob/1eeccf30fda50a09b5ab2b4825404e30c75cac48/wallet/core/src/wallet/payments.rs) | Reuse pq_update, profile verification, pq_scan_with, watch, reconcile, signer, ordinary send/send-all and saved originals. Single query for all addresses today; later DAA read is not a common snapshot token. |
| [Native PQ CLI](https://github.com/qaspa-org/qaspa/blob/1eeccf30fda50a09b5ab2b4825404e30c75cac48/cli/src/modules/pq.rs) | One user-facing path, extend creation/import/status. Preserve existing file restore, backup and payment commands. |
| [Wallet execution](WALLET.md), [goal](WALLET_GOAL.md) | Reuse merged #37/#58 and existing wallet/e2e/run.sh, h4.sh, h4_supplement.sh, observe.py and Wallet Stage B workflow. Stand-in rehearsal is not genuine H4. |

### 1.1 Exact product outcome

New native Mainnet wallets have a familiar 24-word recovery secret. The words plus the documented Qaspa recovery version and correct chain selection must recover all funds controlled by the **supported deterministic namespace**, even after total loss of the local file. Once the root is covered, issuing further derived keys within that namespace needs no new independent secret backup each batch. Local wallet password encrypts the wallet file and is not a hidden mnemonic passphrase; clean recovery may choose a different password.

Words alone cannot recover unrelated old random keys, missing outgoing intents, exact hedged-signature bytes, labels or issuance history. A full encrypted backup remains useful. Root-only recovery cannot know which unpaid addresses were exposed. No claim of infinite addresses, multi-device issuance, xpub/watch-only derivation, perpetual cryptographic security, or private invoice recovery from words alone.

Keep old random-key wallets as supported **legacy PQ profiles** (not classical profiles). New Mainnet creation defaults to root mode after qualification. Existing random profiles and test funds remain on their own chain. A user may continue a random profile or create a new root profile; optional transfers are ordinary user-confirmed payments. No mandatory sweep, balance reset, key deletion, importing Kaspa monetary history or in-place hybrid random+root profile in this increment. Do not start a second signer, wallet or database.

### 1.2 Comparison of incremental routes

Scores 10 = stronger reliability/confidence, complexity 10 = hardest; engineering estimates relative to #90, not security ratings or measured remaining diff.

| Route | Reliability | Confidence | Complexity | Changed LOC including tests | Disposition |
|---|---:|---:|---:|---:|---|
| Keep random only | 9 | 9 | 2 | 0–300 residual if #90 passes | Testnet/legacy; does not meet new Mainnet goal |
| New root profiles, retained old random profiles, complete bounded recovery and explicit continuation | 8 | 7 | 6–7 | 1,600–3,300 | Preferred, subject to exact source and review |
| Mixed in-place random+root conversion, multiple roots, full HD accounts/xpub | 7 | 5 | 9 | 3,500–7,000+ | Separate only if concrete need |
| Rewrite wallet/storage/accounts | 6 | 4 | 10 | 6,000+ | Reject |

Adding just a generator and displaying words is cheaper but does not establish recoverability. Root support is a wallet-local addition if the payment contract is unchanged. Final suite/chain choice still belongs to existing Mainnet review.

## 2. Candidate recovery contract to freeze before issuance

### 2.1 Root, entropy and KDF

Reuse English BIP39 24 words encoding 256 bits of machine-generated entropy. New native creation obtains entropy from a fallible, qualified OS random source; existing Mnemonic::random_impl uses fill_bytes and is not itself evidence of failure-safe entropy. Use checked 32-byte entropy, existing codec, exact count/checksum, canonical ASCII English whitespace policy tested on actual parser. Use the empty BIP39 passphrase for v1; no optional passphrase, 12-word import, brainwallet, secret splitting or generic seed formats. BIP39's 64-byte output does not mean 512 bits of entropy. Distinguish the local encryption password from root material.

**Candidate for reviewed freeze:** private child derivation uses HKDF-SHA3-512 (RFC 5869 extract/expand, dependencies already in wallet/keys), canonical 64-byte BIP39 seed as input, 32-byte output for existing PaymentKey::from_seed. Proposed fixed salt ASCII Qaspa/WalletPQRoot/v1; proposed info fixed ASCII Qaspa/WalletPQChild/v1 followed by exact 32-byte Chain ID, one suite byte, unsigned BE32 slot. Fixed fields, no ambiguous variable concatenation, network display-name alias, runtime configuration or host endianness. New payment domain must not overlap the legacy delegation/anchor HKDF salt/info or secp256k1 derivation. Freeze exact bytes with independent vectors and critical review before any public issuance. This is not a new primitive or a released standard; a future suite/version must not reinterpret previously issued children.

One small helper in the existing wallet/keys module, candidate pq_payment_derivation.rs; inspect actual features and reuse hkdf/sha3/zeroize without a new crate. Do not call the old MlDsaKeypair::from_bip39_root_seed for payments. Existing PaymentKey retains authorization and hedged signing; derivation is not deterministic signing. Root never becomes an on-chain public key.

Review exact entropy, context separation, keyed derivation assumptions, actual child/root exposure implications, constant encoding and zeroization/secret lifetime. Root compromise affects the entire derived namespace; child isolation is a property to review, not a promise from using HKDF alone. NIST permits key-generation seeds as private-key material; does not standardize this wallet KDF or certify Qaspa. Keep D05 RNG/implementation/side-channel/errata review and the pre-Mainnet ML-DSA-44 vs 65 decision. If final suite differs, freeze a consistent new prelaunch mapping and vectors, not a silent reinterpretation.

Primary sources checked 13 Dec: [BIP39](https://bips.dev/39/) (entropy, seed, checksum, missing version); [RFC 5869](https://www.rfc-editor.org/rfc/rfc5869.html) (extract/expand and context); [FIPS 204](https://csrc.nist.gov/pubs/fips/204/final) (including errata); [NIST FAQ](https://csrc.nist.gov/projects/post-quantum-cryptography/faqs) (seed-format answer revised 16 June 2026). Their scope does not establish whole-wallet or whole-chain PQ assurance.

### 2.2 One bounded namespace — no gap heuristic

Preferred v1 design: one flat slot namespace per root/chain/suite with one allocation counter and no account tree. Role is wallet-local metadata rather than KDF input; never allocate one normal slot twice or to two roles. Proposed v1 range 0..2047 inclusive, informed by #90's measured candidate; slots 0/1/2 are designated reusable recovery receive/change/payout, 3..2047 are ordinary fresh slots. Preserve a deliberately configured stable payout as today. Reserved recovery slots must never be issued as ordinary fresh addresses. Freeze the actual finite limit before any public v1 issuance; recheck #90 and actual full-range measurements. If the proposed limit fails, revise it before freeze, not by silently skipping addresses.

Full-range recovery must inspect the entire supported namespace including large unpaid gaps and late funds. A gap scan or current highest funded slot cannot prove later addresses were not issued. After publication, keep all old ranges recoverable; widening supported discovery needs an explicitly versioned recovery policy, published tooling and compatibility, not an invisible cap bump. No claim of unbounded lifetime. The 24 words do not encode scheme/chain/suite; document exact recovery version/profile and preserve vectors/tooling. Unsupported chain/version and an endpoint that does not match the explicitly selected identity fail before any money operation. A different but supported chain chosen by the user legitimately derives a different wallet: the mnemonic alone cannot detect that mistake. Show the selected chain, genesis, derivation version and optional known destination comparison before scanning; no automatic network guessing. A valid checksum, mistyped-but-valid phrase, or zero result on another profile does not prove the user has no funds.

### 2.3 Stale restore: distinguish funds and fresh issuance

A root-only or stale full backup cannot reveal the last slot ever issued or an address disclosed but never paid. Empty UTXO, a spent-history query, local file lock or remembered index cannot prove freshness. Never reset the fresh counter to zero or recycle unknown slots.

Recommended explicit transparent recovery policy, to validate with the owner before public issuance:

- Normal wallet uses the existing local single writer, durable monotonic allocation, fresh roles and verified root coverage. Reserve slots 0/1/2 for declared reusable recovery purposes, not ordinary fresh receive/change.
- On restore, retain all known records, roles, commitments and saved originals, retire uncertain fresh records, derive and retain missing supported slots as owned but non-fresh. Use explicit recovered/unknown role metadata (append a role discriminant only if needed; preserve all old discriminants), never invent old batch labels or make unknown slots eligible for fresh allocation. A full backup preserves known metadata; words alone do not.
- Allow continued transparent receive, ordinary spending with change and payout after explicit acknowledgement of address reuse via the three designated recovery slots only. This must support actual bounded 1–6-input / 1–2-output payments, not only send-all that may fail at the input limit. Never claim freshness/unlinkability; no automatic private invoice. If fresh issuance is desired again, user may create a new root profile, retain old control, optionally transfer explicitly. No compulsory movement. A full stale backup is also conservative about undisclosed later issuance.
- Ordinary reopen of the current authoritative file is not restore. A stale file substituted outside the local writer boundary cannot be identified by a counter alone. Simultaneous cloned wallets/multiple devices are unsupported. Do not claim global duplicate protection.
- Words-only restore starts a new retry scope, has no original outgoing intents and never recreates/resubmits unknown old sends. Verify actual node state and require explicit new confirmation. Full backup restore retains original bytes and existing restored-resume/reorg policy.

### 2.4 Recovery-mode matrix and minimal UX

| Intake | Known authority | Permitted continuation |
|---|---|---|
| New root with no issued keys | Confirmed mnemonic and new durable inventory | Ordinary fresh allocation after custody confirmation |
| Normal reopen of current authoritative inventory | Existing committed root, counter, slot associations and journal | Preserve normal mode; no forced rescan of every theoretical slot on every send |
| Words-only import | Reconstruct all supported slots; no old local operation/issuance facts | Explicit transparent recovery slots after complete discovery and renewed external-custody acknowledgement; no fresh-slot allocation |
| Full root backup import (possibly stale) | Root plus retained metadata/originals as of backup | Preserve originals, complete discovery of later slots, same conservative continuation; no inferred freshness from stored counter |
| Legacy random backup import | Only keys/operations actually in verified artifact | Existing retire/replenish/coverage and restore contract, unchanged |
| Unsupported version, mismatch, failed/incomplete scan | No qualified complete recovery observation | Preserve input artifacts; actionable refusal/incomplete status, no new payment until identity/readiness/discovery contract is satisfied |

Reusing a designated recovery address is an explicit transparent-wallet UX tradeoff, not new privacy. Show recovery mode and missing history in existing status, explain old-wallet limitations before confirmation, and let the user choose a fresh profile if they want fresh issuance. A confirmed phrase can recover a new encrypted file under a new password; merely importing a local encrypted file does not prove the root was stored outside the device. Re-confirm/acknowledge actual root custody before exposing new derived destinations. Do not auto-send funds to a new root or force a sweep to make recovery usable.

Alternative: require full current metadata or a new profile to continue fresh issuance (simpler implementation, less convenient); distributed recoverable epochs/coordinators are significantly more complex. If review rejects explicit transparent recovery reuse, choose the simpler metadata/new-profile continuation route and update the acceptance before implementation. Do not silently weaken freshness, normal operation reservations or first-A privacy guarantees. This is the important UX decision beyond the owner's general root approval.

## 3. Minimal data and money-path changes

### 3.1 One encrypted authority

Add a narrowly typed optional root profile record to the existing encrypted payment inventory: root material (proposed entropy bytes only, not entropy + phrase + expanded root), recovery/derivation version, chain/suite, fixed namespace, monotonic next normal slot, slot-to-key association, coverage and recovery mode. Keep derived child material in existing key records if that avoids rewriting signing/scan APIs; verify each against root/slot and its canonical commitment on import/reconstruction. Redundant material is not another authority. Reject invalid mappings, duplicate slots/commitments, unknown versions, unsupported chains and out-of-range counts before unbounded allocation. Keep normal keys and roots in short-lived zeroizing buffers; audit Debug, serde, logs, exports, caches and error paths. Do not claim perfect erasure from ordinary Drop.

Keep existing kind 1/version 1/suite 1 payment material, old keys, immutable batch digest algorithm, roles, original records and retry state intact. Root derivation version is a wallet-local identifier distinct from the signature suite. Candidate payload 4 with explicit v3 reader, outer container 0 unchanged; retain v2 conversion behavior (unproven acceptance invalidated), 0/1 no PQ keys. Do not append ignored bytes to v3 or reinterpret an old field. Cache and local interface encrypt/decrypt/mutate/export/import must retain the root metadata with the actual inventory. Default one current writer (v4 with optional root); retain a v3 writer only if actual old tooling requires it and the scoped evidence warrants it. Unsupported old reader must reject before modification; verify actual binaries. No separate schema engine or DB.

Use existing LocalStore update transaction, profile lock and atomic file replacement. Root create/confirmation, allocation/counter and exposure share that durable authority. No address before commit and coverage. Checked last slot and operation retry semantics, no counter reset or exposure on uncertain save. Failed/cancelled operations preserve existing rules; never recycle a disclosed slot. No new background allocator.

### 3.2 Root coverage is not file-backup coverage

Legacy KeyBatch::is_covered means an exact verified encrypted artifact and custody acknowledgement. Keep that predicate and digest unchanged for random mode. Introduce only a typed root-coverage fact for derived mode tied to exact root identity, chain, suite, scheme and namespace. During create, explicitly reveal words once on a user-controlled interactive terminal; verify full re-entry or equivalent complete secret confirmation against this root and user acknowledgement of independent storage. No address before verified root coverage and durable commit. Checksum, local encryption or same-device storage alone are not external custody; acknowledgement is a statement, not proof of physical storage.

Derived allocation uses that predicate and validates the mapped batch/child; do not fabricate an artifact hash/custody record for a non-existent file. Reuse existing reserve and batch identities with one narrow mode branch. Legacy export/verify/custody continues. Password change never changes root/child/address. Suspected compromised root is different: stop fresh issuance, preserve affected keys and safe controlled fund recovery; new root requires separate confirmation; no automatic sweep or promise of revocation.

Do not accept or expose real words/entropy/root/child material via shell args/history, environment, telemetry, debug, exception, CI output, artifacts or Git. Hidden input, reviewed interactive output only. Test fixture secrets are public disposable inputs, never real assets. The CLI's current password prompts are not by themselves a safe mnemonic implementation; verify handling of display, capture, cancellation, errors and zeroization.

### 3.3 Bind recovery change to exact operation

Current reserve selects a covered Fresh key or the one already Allocated to an operation; attach_signed requires the change commitment belongs to that allocated key. Do not relax this globally. For explicitly acknowledged recovery mode, add one narrow reusable-change route that binds the designated exact change commitment to the confirmed operation in the same writer transaction, and validates it again before signature/submission. Reuse existing original intent, input reservations, fee/recipient/change checks and same-byte retry. Never set the reusable slot Fresh on cancellation, never make unrelated retired keys reusable. Prefer one unresolved new operation at a time in recovery mode if necessary to preserve local invariants; retain reorg reopening and exact original retry. Review begin_operation, set_operation_inputs, attach_signed, cancel_operation, pq_prepare_from, pq_send, pq_send_all and restored resume. Check that a failed new-operation preparation leaves neither an advanced slot nor a partially created operation; distinguish pre-publication mutation errors from uncertain post-replacement results. A cancellation releases a normal fresh reservation only where existing code proves it was never exposed. Recovery reuse cannot bypass reserved inputs, existing same-intent refusal, or the exact final signed output check; no duplicate send engine or generic change-policy framework. Send-all is not the only recovery option. Old random and normal fresh paths retain current constraints.

## 4. Detailed implementation sequence

| Step / owner | Work | Closure evidence |
|---|---|---|
| 0 — W+C intake | Recheck selected master/#90 source, ancestry, wallet cap/format, actual target profile, fixture and H2/H4 receipts. #90 owns current finite capacity/T32/Services; do not duplicate its fixes or restart it for root work. Consume #93 only if its accepted protocol impacts payment. | Pinned base and path map, existing tests reused, no stale candidate claims. Isolated KDF/vector work may proceed before #90 merge; final integrated tests use actual accepted source. |
| 1 — C+W freeze | Review §2 exact scheme/domain/slot/chain mapping and explicit recovery UX; document exact encoding and independent vectors in one focused specification/fixture. Check old derivation domains, entropy, existing mnemonic parser and dependencies. | Reviewed independent BIP39/child/public key/commitment/address vectors and exact boundaries; no public issuance on an unreviewed candidate. |
| 2 — C+W derive | Add small private helper in wallet/keys, existing hkdf/SHA3 and PaymentKey; no xpub, generic registry or new signer. | Reference agreement, unsupported lengths/versions, chain/suite/domain differentiation, first/last/out-of-range slots, entropy failure. |
| 3 — W persist | Versioned inventory + root record; v3 decoder, preserve v2 conversion and old material. Actual cache/local-store/mutation/format-report support; validate mapping and bounds. | Populated old fixtures, round trips, wrong-password/root/chain/version refusal before writes, actual old-reader no-write test. |
| 4 — W create/allocate | Extend existing pq create/keys backend and CLI with root creation/import, explicit custody, normal monotonic slot reservation and legacy mode. Root default only qualified Mainnet. | No issued key before coverage and commit, last-slot, retry, abort/reopen/concurrent writer and legacy regression. |
| 5 — W restore/discover | Clean nonoverwriting destination, validate words/profile, full finite derivation, preserve known full-backup originals; retire unknown; existing one-query scan/watch/reconnect. No new indexer dependence for current funds. | Exact owned set, sparse high-slot/late funds, actual UTXO script/amount/maturity, wrong-profile or incomplete query fails honestly. |
| 6 — W+C continued spending | Existing signer and Generator; narrow recovery change binding; actual recipient/change/fee/input validation and reorg/retry. | Real ordinary spend with change after words-only restore; subsequent receipt/spend, mined payout, retained original bytes if available; no automatic old-intent replay. |
| 7 — W+N measured envelope | Reuse #90 snapshot and scan fixtures. Full-range derivation, encryption/update/reopen/export/import, RPC size/time/RSS, many reward UTXOs and realistic operation journal. | Named target, predeclared finite bounds, exact outpoints. If current single query cannot meet it, investigate consistency boundary; no invented pagination or incomplete gap scan. |
| 8 — W+S release | Update actual compiled wallet-format constants/report, existing manifest extraction and verifier only as needed; CLI help and public recovery procedure. No node DB/SQL changes for seed. | Real old/new CLI and installed-artifact transition, older backups spend, unsupported reader no-write, truthful support scope. |
| 9 — W+C+integration | Extend existing native and real-process Wallet/H2/H4 and applicable combined release tests. Use actual mined funding/peer/CLI, independent node observation and exact artifacts. Review crypto/source/UX/storage and fix concrete findings. | Exact-head checks and review with no unresolved critical/high findings; existing G4 and release compatibility closure before Mainnet. Normal PR merge rules; no required-check bypass. |

### 4.1 Estimates without double-counting

| Increment | Production/helper LOC | Focused tests/fixtures LOC | Complexity | Reliability | Confidence |
|---|---:|---:|---:|---:|---:|
| Mnemonic/KDF adapter | 90–180 | 80–150 | 5 | 8 | 8 |
| Storage/version/mapping | 180–360 | 170–300 | 6 | 8 | 7 |
| Root coverage and allocation | 140–280 | 100–200 | 6 | 8 | 7 |
| Restore and explicit recovery continuation | 220–450 | 180–380 | 7 | 8 | 6 |
| Native CLI/format handoff | 100–220 | 80–170 | 4 | 8 | 7 |
| Real E2E/resource/install additions | 50–120 | 220–450 | 6 | 8 | 6 |
| **Total** | **780–1,610** | **830–1,650** | **6–7** | **8** | **7** |

Total **1,610–3,260 LOC** (rounded 1.6–3.3k); documentation/generated code excluded. Re-estimate against accepted base after freeze; don't count #90's already implemented snapshot/format/lifetime work again. If actual recovery/format changes materially exceed the envelope, explain the concrete gap before expanding scope. No duration promise or security proof from LOC.

Root support does not solve journal growth: prior synthetic largest-shape measurements are ~24 MB per 1,024 operations; originals dominate, not keys. Keep separate key and op admission bounds. Evaluate archival only if measured need under RQ-15; no deletion of keys, pending originals or unsafe retry history here.

## 5. Qualification matrix and real E2E

| Case | Required observation |
|---|---|
| Derivation vectors | BIP39 known vector, independently computed HKDF fixture, existing ML-DSA constructor/commitment; exact domain/scheme/suite/chain/slot encoding. Same supported verification target results; no production secrets. |
| Entropy and custody | Invalid count/checksum/unsupported profile/mismatched confirmation refused, fail-closed RNG; cancelled/failed save before exposure no new address; verified root coverage before use. Password rotation preserves identity. |
| Normal allocation | Distinct slots, same retry gives same allocation, final slot, concurrent writer, cancelled operation, uncertain write and reopen; never ordinary fresh use of reserved slots. |
| Words-only loss | Create, retain words only, fund early and far-later slots with long unpaid gaps, late mining payout, destroy disposable working file and all post-create metadata. Recover all actual owned/funded outpoints via full range. Node down/mismatch/partial scan not false empty; late payments discoverable. |
| Continue after restore | Explicit recovery reuse, actual ordinary spend with change (not just send-all), another receive and spend, mature reward spend and immature refusal. Multiple bounded transactions if necessary, each user-confirmed. Verify exact destination/amount/fee and acceptance on peer. |
| Full backup restore | Old metadata, key/role/commitment, originals/full hash/witness/operation chain and retry scope remain. Recover missing later derived keys without inventing old labels or intents; stale originals retain existing explicit restored-resume rules. |
| Original-byte retry and reorg | Existing held-before-node and node-accepted lost acknowledgement cases, actual chain acceptance/removal and resume same bytes. No inferred acceptance from spent inputs or automatic replacement. Recovery mode preserves existing exact recipient/change/fee/reservation checks. |
| Legacy and downgrade | Actual populated old random profile/export opens with new writer and spends late funds; old keys/digests/originals unchanged. Unsupported old executable refuses root payload before mutation; compare file bytes. No mandatory transfer. |
| Resource | Full-range native derivation, independent scan, stopped-chain exact UTXO oracle, live reconnect/convergence, file size/rewrite/RSS, many rewards at one address. Separate key-heavy and operation-heavy; failed budget not PASS. |
| Installed and integration | Actual supported native packaged CLI, new and old fixtures, independent node RPC, genuine H3→H4 plus supplement and applicable same-source release/H5. No claim of browser/mobile signing from WASM build or test-only seed. |

Use the existing Wallet Stage B workflow and real-node fixtures; no new always-on pipeline. Receipts name exact source/tree/profile/genesis/Chain ID, toolchain, executed commands/counts, predeclared budgets, sanitized public fixture evidence, actual transaction/outpoint/checkpoint, failures, limitations and review. Never log real wallet secrets or export wallet files as artifacts. Queued/skipped/cancelled/older-source jobs do not establish new PASS. Complete the affected source and E2E before requesting merge, preserve original artifacts and existing controls.

## 6. Scope and release fence

**In:** one native 24-word root creation/recovery path, one private derivation scheme, bounded complete discovery, retained legacy random-key access, explicit transparent recovery continuation, existing payment/signing/writer/retry, compatible format transition, finite measured resource contract and real E2E.

**Out:** new consensus/opcode/signature suite, T32/header/root width/genesis changes, legacy delegation authority, xpub/public derivation, account tree, optional passphrase/seed splitting, cloud backup, wallet DB/whole-account rewrite, automatic sweeps/consolidation/RBF, key deletion, journal archiving by default, unlimited gaps, distributed multi-device issuance, private invoice issuance, mobile/browser/hardware wallet support, token/pool features and unrelated release/operator infrastructure. No generic crypto-agility framework. First A must still work with the actual released B contract and cannot claim recovered fresh private invoices without its own reviewed semantics.

**Mainnet checkpoint:** root feature is required before irreversible monetary genesis under existing D08–D10/G4 and applicable release qualification. Not a dependency of initial Testnet or active #90. Exact Mainnet suite and profile remain separate: if final values differ, requalify the selected wallet/chain and vectors before public addresses. Keep historical profile meanings; old test funds do not become Mainnet assets. Long-term recovery depends on safe custody and timely reviewed crypto evolution; no 100-year algorithm guarantee.

## 7. Ten-pass internal planning review — 13 December 2026

Ten distinct source/contract perspectives, not ten external reviewers, proof audits or executed runtime passes. Findings corrected in this plan; implementation obligations remain.

| Pass | Issue found | Disposition |
|---|---|---|
| 1 — Scope | #94 is monetization; #90 is active Testnet qualification | Separate docs-only wallet increment, preserve #90 and existing launch scope. |
| 2 — Reuse | Original BIP32 is secp256k1; existing ML-DSA master derives delegation/anchor keys | Reuse BIP39 and dependencies only; new payment domain and existing PaymentKey. |
| 3 — Entropy/secrets | Mnemonic helper's fill_bytes and 64-byte seed do not prove 512-bit entropy or failure safety | Fallible supported-host 256-bit entropy, exactly 24 words, no hidden passphrase, confirmation/redaction. |
| 4 — Data | Payload-only root field would not survive current cache reassembly; v3 has no root field | Versioned encrypted inventory, cache round trip, actual old-reader no-write and legacy fixtures. |
| 5 — Coverage | Old random keys cannot be reconstructed; KeyBatch::is_covered names actual file custody | Keep legacy profiles, separate typed root coverage, no invented SHA/custody or forced movement. |
| 6 — Discovery | Gap scan/empty UTXO cannot establish complete funds or issuance; valid words alone cannot distinguish a different supported chain | Full bounded range, explicit selected identity/version and optional known destination check, actual high-slot/late funds. |
| 7 — Stale restore | Counter cannot prove freshness; send-all alone fails with some UTXO sets; stale full file is not evidence of later issuance or physical custody | Unknown slots non-fresh; explicit reusable recovery roles and renewed custody acknowledgement; bounded ordinary spend with change; UX review before freeze. |
| 8 — Retry | reserve/attach_signed bind exact allocated change; words do not recreate hedged signatures | Narrow recovery branch, exact operation binding, retained originals, no automatic unknown-intent replay. |
| 9 — Resource | Keys and originals have separate caps; current query lacks common epoch token | Measure full finite range and actual node scans; no invented pagination, archive or unbounded cap. |
| 10 — Qualification | Synthetic vectors, old H4, parser support and real words-only spend prove different things | Actual funded native restore/continued spend, old/new installed formats, exact-source receipts; Mainnet only. |

Remaining: reviewed exact KDF/namespace and recovery UX freeze, measured native full-range capacity, implementation and real tests. No implementation, new cryptographic assurance or public launch PASS is claimed.

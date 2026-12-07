# Qaspa critical PQ assurance — primary-source third-pass review

**Date:** 7 December 2026. **Purpose:** audit the highest-cost cryptographic and wallet claims against newly inspected primary papers, concrete Qaspa source and a newly announced Kaspa wallet. **Status:** research/evidence, NOT an approved consensus change, external audit, runtime E2E result, new security gate, new product package or permission to edit another agent's code. Keep accepted transparent **Stage B** → later private one-time **Stage A** on unchanged B verifier/relay. All RQ references below belong to the existing [decision-impact matrix](MVP_DECISION_IMPACT_AND_HANDOFFS_2026-12-07.md); detailed prior alternatives and estimated LOC are in [UTXO research](UTXO_COMMITMENT_SECURITY_RESEARCH_2026-12-07.md), [wallet research](PQ_WALLET_RECOVERY_CRYPTO_SECURITY_2026-12-07.md) and [resources/upgrades](PQ_CONSENSUS_RESOURCE_UPGRADE_RESEARCH_2026-12-07.md).

## 1. New primary-source MuHash proof and the real missing argument (RQ-01 / R21)

**Foundational research:** Bellare and Micciancio, [*A New Paradigm for Collision-free Hashing: Incrementality at Reduced Cost*](https://cseweb.ucsd.edu/~mihir/papers/inchash.pdf), Eurocrypt 1997 (1996 manuscript), **§4.3, Theorems 4.1–4.3**. Its MuHASH collision-resistance theorem assumes hardness of the **discrete logarithm problem** in the selected group and an idealized hash-to-group/randomizer. Quantum discrete-log algorithms challenge that assumption; the proof is therefore **not a post-quantum assurance** for Qaspa's inherited MuHash.

**This does NOT prove a ready-made Qaspa exploit.** A concrete attack must construct a **different validly encoded UTXO map**, authenticate it against a fixed **already accepted** header commitment and pass the actual pruning-import acceptance procedure. Showing an efficient quantum discrete log in the underlying group is not identical to exhibiting a state-opening attack with valid outpoints, amounts, signatures, serialization and the 256-bit final digest. Nor is an independently validating full-history node the same security game as a pruned node importing a UTXO snapshot.

**Grounded code paths:** Qaspa [MuHash arithmetic](https://github.com/qaspa-org/qaspa/blob/mvp/core/crypto/muhash/src/lib.rs), [UTXO canonical serialization](https://github.com/qaspa-org/qaspa/blob/mvp/core/consensus/core/src/muhash.rs), [header field](https://github.com/qaspa-org/qaspa/blob/mvp/core/consensus/core/src/header.rs) and [virtual/pruning processor](https://github.com/qaspa-org/qaspa/blob/mvp/core/consensus/src/pipeline/virtual_processor/processor.rs). The [Kaspa pruning import](https://github.com/kaspanet/rusty-kaspa/blob/68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1/consensus/src/pipeline/virtual_processor/processor.rs) compares recomputed MuHash with the **trusted header's** `utxo_commitment`; mismatch rejects. **A matching RPC-reported Chain ID is not proof of header authenticity**.

| Cryptographic or consensus game | Attacker gets/changes | Successful attack | Requisite research proof/test |
|---|---|---|---|
| Fixed trusted header/root | Untrusted snapshot and peer, not the root itself | Alternative spendable state with the same root accepted by importer | Quantum chosen-opening proof plus actual canonical encoding and consensus import simulation |
| Arbitrary two-set collision | Freedom to select *both* multisets | Two distinct maps with the same root | Not to be conflated with theft from an existing honest header |
| Many targets | Multiple independently accepted historical header roots | One of T roots admits a forged opening | Multi-target work factor, number of exposed headers, storage and proof-validation costs |
| Deterministic GHOSTDAG replay | Forks, selected-parent switches, mergeset acceptance order | Honest nodes disagree on root from the **same** accepted history | Independent canonical-set oracle, selected-parent/reorg/replay and pruning tests |
| Partial IBD/rollback | Truncated/duplicated/malicious batches, crashes | “Verified complete” with missing/incorrect UTXOs | Authenticated bounded batches, uniqueness, atomic root/UTXO state, no false-ready status |
| Future activation | Old root/bytes or mixed binaries | Old state evidence is accepted under a new security promise | Separate public Genesis/activation and old-funds compatibility decision |

**Practical conclusion:** this is **Critical before a full-PQ-state public promise or immutable Genesis root decision**; the independent W H2, N software mining, S indexer and C ML-DSA signer PRs **do not** need to stop. Owner either obtains a reviewed stronger accumulator with actual BlockDAG evidence or explicitly adopts a narrower, truthful claim with recorded residual risk. No crypto proof or approved root selection resulted from this study.

## 2. New risk dissection of Kaspa hash queue, including what it cannot prove

**Original revised design, not a release:** [Ori Newman's 6 December 2026 gist](https://gist.github.com/someone235/cdaec4cd48a3447621f0e70f77769bd0). It appends one record on create, one removal marker on spend, then processes up to six old events; it commits `Hroot(head || u64be(len) || tail)` with distinct tags. Proposed queue length `≤2N+2`; *identical final UTXO maps reached through different accepted histories may have different roots*.

For a BlockDAG, those differences are not cosmetic: every block must start from its **selected parent's history-dependent queue**, apply **net removals then net additions** in canonical outpoint order, and persist the UTXO diff plus queue journal atomically. A node reconstructing from snapshot must receive **a complete authenticated event sequence**, not just a valid short suffix or the correct current set. A Merkle tree can instead root the current canonical set independent of history, but needs actual path updates, persisted internal nodes, garbage collection and reorg versions. These are different trade-offs, not interchangeable cryptographic APIs.

| Candidate / reason to study | Where it is practical | Hidden implementation / security liability |
|---|---|---|
| **MuHash plus honest narrow claim** | Lowest code churn, existing full-node/funds authorization tests | Group-DLP-based hash is not proven PQ; cannot claim PQ snapshot authenticity |
| **Hash queue** | Hash-only full-state authenticated streaming and bounded per-spend link-hash work | History-dependent roots, **two durable queue views**, rollback logs, no native short arbitrary UTXO membership proof, fixed-root crypto composition unaudited |
| **Canonical compressed sparse Merkle** | Same-set root and membership/nonmembership proofs, future verifiable clients | High DB path I/O and garbage collection; correct reorg/snapshot versioning |
| **Partitioned canonical Merkle** | Parallel bucket work, possible chunked state proofs | Hot buckets, deterministic mapping, cross-partition root/journal complexity |
| **Utreexo-style forest** | Low-memory verification with supplied proofs | A separate proof-distribution/updating/wallet-reorg architecture, not a cheap MuHash rename |
| **Independent dual commitment** | Transitional diagnosis or special hard fork | Full costs of two schemes; weak old root must not be sufficient to authorize |
| **Lattice/LtHash** | Research into order-independent PQ candidates | Parameter-specific cryptanalysis; no default accept based on “lattice” |
| **KZG/group Verkle** | Short proofs for non-PQ applications | Standard pairing/DLP proof assumptions unsuitable for a PQ state-root guarantee |

**Bare-event capacity calculation:** 1-byte sign + 48-byte inner digest = **49 bytes** at minimum. At N=1,000,000, `2N+2` events mean approximately **98 MB per queue / 196 MB for two**, *excluding DB keys, indexes, UTXO bodies, rollback and cache*. At N=10,000,000 it is **~1.96 GB for two bare queues**. No conclusion about real SSD/RAM or TPS follows from this arithmetic.

**Hash-security nuance:** 48-byte BLAKE2b-384 internal links and a 32-byte outer BLAKE2b-256 root have **different** second-opening, chosen-root and quantum-collision threat games. A 48-byte BLAKE3 XOF output does **not** automatically have a 384-bit internal chain value. The paper's proposed hash composition requires independent cryptographic review. The existing [Qaspa standalone 100k-operation model](fixtures/hash_queue_model.py) tests *toy queue bookkeeping only*; not Kaspa's canonical encoding, real reorg/IBD, proof system or benchmarks. No “same-set root must match” test may be used to reject the queue: history-dependence is by design.

**Best discriminating experiment:** same accepted DAG/UTXO reference oracle, 10k/100k/1m live records, honest random/oldest/newest spends, 1/2/6-input, selected-parent switch, blue/red accepted merge rewards, deep reorg, crash before/after both durable views, adversarial truncated/bad snapshot, full replay, RSS/disk/DB reads-writes/p99. **Only a candidate with a stated security target, independent review and real measured node costs is worth selecting**. Do not add generic accumulator framework merely to benchmark the alternatives.

## 3. Fixed public-key commitment vs arbitrary collisions (RQ-02)

Qaspa #33 uses a **32-byte BLAKE2b commitment** of suite and the canonical ML-DSA-44 public key, a v1 ScriptPublicKey, a chain/context-bound **Pure ML-DSA** full-message signature, and strict validation. Existing code [PaymentKey](https://github.com/qaspa-org/qaspa/blob/mvp/core/crypto/mldsa/src/payment.rs) supplies generation/restoration/sign/verify; exact supported money bytes live in [PQ_PAYMENT_V1.md](https://github.com/qaspa-org/qaspa/blob/mvp/core/docs/protocol/PQ_PAYMENT_V1.md).

| Security game | Ideal 256-bit hash quantum *query* scale | Why this is not a full protocol proof |
|---|---|---|
| Replace one honest **already funded** digest | ~`2^128` for a fixed target | Must find a **different controlled valid ML-DSA public key** with same hash and sign; oracle and valid-key distribution matter |
| Find one among T independently funded digests | ~`2^((256−log2(T))/2)` with ideal access | For T=10³/10⁶/10⁹: ~`2^123` / `2^118` / `2^113`; not an engineering estimate of qubits or wall-clock attack |
| Find two attacker-chosen keys colliding | Generic quantum collision around `2^(256/3)`≈`2^85` | Arbitrary collision is **not** automatic theft from a fixed honest UTXO |
| 384-bit commitment | Ideal ~`2^192` fixed-target, ~`2^128` collision | 48-byte output, changed fees/addresses/corpus/consumers; `qaspa-dev1` Bech32m is likely beyond standard 90-char max, check actual codec |

**Independent corroborating context, NOT certification:** [IETF RFC 9980 §9.4](https://www.rfc-editor.org/rfc/rfc9980.html) explains that a **salted** PQ signing transcript may need second-preimage rather than arbitrary-collision resistance, so a 256-bit digest can be appropriate. Its random-salt/OpenPGP conditions are **different** from a Qaspa fixed public-key commitment; don't copy its security assertion without a fresh composition argument. [RFC 9958 §10.4](https://www.rfc-editor.org/rfc/rfc9958.html) similarly cautions against ad-hoc externally hash-then-sign transforms. The current **Pure ML-DSA full message plus fixed context** is preferable to silently replacing it with `ML-DSA.sign(SHA256(tx))` or the inherited classical sighash.

**FIPS 204 §§3.6.1–3.6.3** ([primary standard](https://nvlpubs.nist.gov/nistpubs/fips/NIST.FIPS.204.pdf)) is also critical: fresh 256-bit keygen seed from an *approved* random bit generator. For ML-DSA-44 the approved RBG **should** have ≥192-bit strength; if an approved 128–191-bit RBG is used, the **claimed category drops 2→1**. Hedged signing randomness primarily mitigates fault/side-channel risks. Exact public key/signature length checks and prompt destruction of sensitive intermediate values are explicit standard requirements. Core's fallible `OsRandom`+`sign_randomized` is directionally sound but **does not by itself establish FIPS-certified RBG/module assurance**. No automatic need to change ML-DSA-44 before source-grounded review.

## 4. New Kaspa wallet reference (announced 7 December): Shorless vs Qaspa

**Primary site:** [Shorless mechanics](https://shorless.com/how-it-works/), [technical facts](https://shorless.com/technical-facts/), [FAQ](https://shorless.com/faq/). The [7 December announcement coverage](https://kaspanews.net/kaspa-shorless-post-quantum-wallet/) describes an upcoming mobile product; it does **not establish** App Store release, public source code, reproducible E2E or an independent audit. Shorless explicitly says its code has **not** been audited and its vault design is based on the [Kaspa OTS Chain research](https://github.com/michaelsutton/kaspa-ots-chain).

| User/system property | Qaspa approved B / later A direction | Shorless first-party described approach |
|---|---|---|
| Spending primitive | FIPS 204 ML-DSA-44, **stateless** reuse of key is cryptographically allowed; deterministic money intent/full-message, hedged signatures | Bespoke BLAKE3 constant-sum Winternitz **one-time signing slot**. Site says 2,080-byte raw signature; full transaction **~10,000 bytes** |
| Receiving | Ordinary transparent B commitments; Stage A private fresh one-time **invoice address** on same node/relay | One **persistent public deposit address** (“PO box”), funds swept to a covenant vault when app open |
| One-time rule | Fresh addresses help privacy; ML-DSA signing not one-use. Unknown broadcast retried with **same originally signed bytes** | Each signing key must not sign two different payments; site says cancellation unsafe; every payment rotates persistent vault state |
| Backup | Current W independent random keys in pre-verified covered batches; old backup cannot derive unknown future keys | BIP-39 **24 words** with Shorless-specific derivation (cannot import existing Kaspa key); optional **seedless** hardware phone mode with **no recovery after device loss/wipe** |
| Wallet privacy/trust | W/S source coverage; later A receiver unlinkability limited to defined observers and private invoice delivery | Chain data via public `api.kaspa.org`; operator can see wallet and IP/network address |
| Economic lock/liveness | No required permanent on-chain reserve or singleton state vault | Site lists **0.2 KAS** reserve in vault, first deposit ≥**1 KAS** |
| Release safety | Qaspa Draft PRs, no claim of public qualified launch | Website explicitly “not audited”; original KOC research also unaudited |

**Important practical lesson:** a reusable address can be easier for donations, but it directly weakens receiver unlinkability and may serialize spending through an on-chain singleton. Seedless hardware custody can improve one threat while violating the product's recoverability goal. A standard 24-word *word list* does not standardize the proprietary derivation mapping or cross-wallet restore. The public REST dependency can correlate private receiving addresses despite on-chain fresh commitments. **Keep Qaspa Stage B/A baseline; note stable authenticated off-chain invoice handle as future optional UX, not a new covenant/seedless feature or public release blocker.**

## 5. Bounded source-level Wallet review: temporary secret memory and key lifetime

**Current Wallet #37 source inspected:** [encrypted Payload](https://github.com/qaspa-org/qaspa/blob/mvp/wallet-storage/wallet/core/src/storage/local/payload.rs), [PaymentKeyRecord and inventory](https://github.com/qaspa-org/qaspa/blob/mvp/wallet-storage/wallet/core/src/storage/payment_keys.rs), [cache](https://github.com/qaspa-org/qaspa/blob/mvp/wallet-storage/wallet/core/src/storage/local/cache.rs).

- `PaymentKeyRecord` has `Drop` zeroizing its **32-byte seed**. Cached `payment_keys` are encrypted. That is positive protection.
- However `Payload` implements `Zeroize` manually and visibly clears `prv_key_data` **but not `payment_keys`**. This is **not** a reproduced memory leak: Drop of nested records may still scrub seeds. It is a concrete **review question** if an explicit `payload.zeroize()` is used while the object remains alive or a decrypted `Payload` is cloned/exported: are PQ seeds reliably cleared at the intended lifecycle boundary? Check actual callers and failure paths; add one focused test or fix the existing Zeroize implementation **only if needed**. No generic secret manager or schema migration.
- Current `MAX_BATCH_KEYS=64`, `MAX_INVENTORY_KEYS=1024`, and allocated/spent/retired keys remain retained for late funds/reorg: **High availability/lifetime risk RQ-15 / R22** before promising indefinite public fresh-address issuance. Preserving old private keys is correct; never delete uncertain funded keys to free capacity.
- Existing `Coverage` binds a verified imported **artifact's contents**, but external backup *custody* is a separate user declaration, not something an app proves by a successful local read. Preserve this distinction in UI/security claims. Restore retires unknown previously fresh keys from new issuance but keeps them watched.
- Original hedged transaction **bytes** must be durably journaled before broadcast. A seed backup alone cannot reproduce the random signature and does not prove whether an old payment intent propagated. Real H2 (keys) and H4 (mine→mature→send→restore→spend) are different proofs.

## 6. Do not create new MVP blockers: exact owner decision moments

| Existing owner | Investigate in current work without altering its scope | What decision can be deferred |
|---|---|---|
| **C #33 / Sync #29** | Strict B monetary type/version eligibility; exact 32-byte commit and Pure-ML-DSA, RBG claims; source-specific allowed/forbidden class vectors | Hash queue vs Merkle *until* public Genesis/full-state-PQ assurance; additional signing suites or generic KIP VM |
| **N #34** | Independent accepted-set/root test oracle, selected-parent/reorg/pruning evidence and true reward/DAA attribution | A new durable queue/Stratum field until consensus candidate selected |
| **W #37** | Real backed batch and atomic exposure barrier, pending exact-byte journal, bounded inventory; source-level explicit Zeroize lifetime check | HD derivation, new backup vendor/format, unbounded key inventory until public capacity decision |
| **S #35** | Correct accepted vs observed facts, exact sompi, txid/witness provenance, source coverage and wrong-node controls | A second root verifier/proof SQL schema, mandatory reindex or on-chain invoice registry |
| **A later** | Clear fresh-invoice privacy and source/metadata leakage model | Static receive vault, fee sponsorship, generic ZK or ML-KEM discovery |

**Evidence classification:** `direct source verified` ≠ `theorem assumptions satisfied` ≠ `toy model passed` ≠ `real network E2E` ≠ `externally audited` ≠ `owner approved public release`. None of the incomplete higher stages is converted to PASS by this report.

## 7. Remaining research questions with explicit possible falsifiers

1. **MuHash:** can an expert provide an actual fixed-header valid-UTXO second-opening attack, not merely argue DLP is quantum-solvable? Which accepted/pruned header trust conditions are essential?
2. **Hash queue:** is the proposed fixed-root binding sound under adaptive chosen event histories and the 256-bit outer + 384-bit inner hash composition? Are newest-first partial batches safely isolated until the full set opens?
3. **BlockDAG:** does selected-parent net-removal/addition order preserve roots through blue/red mergeset acceptance, deep reorg, pruning and restart on two independent nodes?
4. **Costs:** which of hash queue/cached SMT/partitioned canonical tree actually wins for the *same* 10 BPS workload when disk amplification, snapshot and rollback are included?
5. **Output key commitment:** does fixed-funded-target/multi-target 256-bit hashing meet the owner-selected **whole protocol** target? Is 384-bit genuinely needed given address/fee incompatibility?
6. **Wallet memory:** is `Payload::zeroize()` used as an explicit wipe of still-live decrypted PQ inventory? Does `PaymentKeyRecord::Drop` cover all clones and error paths? Investigate before assigning severity to a verified bug.
7. **Wallet lifetime:** how do 1k/10k/100k keys affect local snapshot fsync, restore, scan, and safe active/archived design? What user-visible refusal/rollover is honest at 1,024-key cap?
8. **Off-chain metadata:** can private A invoice scans be made against one public RPC without disclosing the batch-to-recipient linkage? What will be explicitly promised?
9. **Future agility:** will strict B money remain spendable through a later suite/root activation without interpreting old consensus bytes differently? No first-A hard fork fallback.

**Final recommendation (not approval):** keep the narrow ML-DSA-44/Core payment contract, continue independent Wallet/Mining/Services E2E, prioritize threat-specific **pruned UTXO root assurance** and **public key-commitment review**, and address Wallet capacity/memory hygiene as bounded future evidence. Neither Kaspa's hash-queue announcement nor Shorless marketing is enough to alter Qaspa's accepted consensus without real adversarial and recovery proof.

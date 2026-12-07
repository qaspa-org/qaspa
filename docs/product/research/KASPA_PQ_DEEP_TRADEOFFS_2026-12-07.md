# Kaspa ↔ Qaspa — second-pass PQ architecture and practical trade-offs

**Reviewed:** 7 December 2026. **State:** evidence-driven research and engineering recommendations, **not** approved new protocol, final audit, production implementation, runnable E2E or launch permission. **Read first:** [full first-pass comparative study](KASPA_PQ_ARCHITECTURE_COMPARISON_2026-12-07.md); [MVP](../QASPA_MVP.md), [open choices](../OPEN_DECISIONS.md), [risk register](../RISK_REGISTER.md). This addendum examines overlooked Kaspa implementations, competing threat models, wallet-recovery alternatives, real resource units and exact experiments that could **change** the recommendation.

**Scope preserved:** Qaspa **B transparent PQ payments/rewards**, then **A optional one-time private invoices using unchanged released B consensus/relay**. No universal VM, second signature algorithm, new wallet hierarchy, trusted administrator, extra phase package, new genesis decision or release target is authorized. **Scores** below rate only proposed architecture, never users, production status, CI or team size. `C` = implementation complexity 1–10 (10 hardest); `P` = practicality for Qaspa B/A 1–10 (10 best); `conf` = confidence in estimate, not cryptographic security level. **LOC = rough incremental handwritten production / tests**, excluding code already owned by PR #29/#33/#34/#35; alternatives overlap and must not be added.

## 1. Updated pinned source map and genuinely new findings

| Primary source | Checked revision or official reference | Architectural relevance |
|---|---|---|
| Qaspa master at first inspection | `56393cb439d47f4666c2dd83d9d4e9e8d8675a55`, [MuHash source](https://github.com/qaspa-org/qaspa/blob/56393cb439d47f4666c2dd83d9d4e9e8d8675a55/consensus/core/src/muhash.rs) | Crypto limitation is separate from ML-DSA signing |
| Qaspa synchronization [#29](https://github.com/qaspa-org/qaspa/pull/29) | `6a79dcc32de7634ca97d91a45f1ecd5a8baaee93` | Selected upstream integration; does not automatically include post-December hash-queue proposal |
| Qaspa [Core #33](https://github.com/qaspa-org/qaspa/pull/33) | `ecbf85d15e88db79222dc890361659aa13e5d4c9`, [candidate protocol](https://github.com/qaspa-org/qaspa/blob/ecbf85d15e88db79222dc890361659aa13e5d4c9/docs/protocol/PQ_PAYMENT_V1.md) | ML-DSA-44, ScriptPublicKey v1 + 32-byte commitment, B transaction v0, chain-bound full-message signing |
| Qaspa [Mining #34](https://github.com/qaspa-org/qaspa/pull/34) / [Services #35](https://github.com/qaspa-org/qaspa/pull/35) | `9446b62fd8530a9b0f60385fb0b3bf10535983c6` / `84cb0393e65d574597494054bbd333c6cb241c3b` | Reorg/bridge/coinbase and accepted-only SQL/API/explorer; neither substitutes for real W H2–H4 recovery |
| Qaspa [invoice #19](https://github.com/qaspa-org/qaspa/pull/19) | `a18a878858f63cf15249ce69ce52ee8f8f7f66cb` | Older 37-byte v0 script/Genesis timing conflicts with #33 B candidate and agreed A timing |
| Kaspa consensus | [MuHash source](https://github.com/kaspanet/rusty-kaspa/blob/68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1/crypto/muhash/src/lib.rs), [pruning import](https://github.com/kaspanet/rusty-kaspa/blob/68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1/consensus/src/pipeline/virtual_processor/processor.rs) | MuHash accumulates 3072-bit multiplicative elements; imported snapshot digest checked against pruning-point header |
| Kaspa proposed hash queue | [Original Ori Newman design, 6 Dec 2026](https://gist.github.com/someone235/cdaec4cd48a3447621f0e70f77769bd0) | Up to 6 queue cleanup steps/spend; `2N+2` entries; history-dependent roots, two queues and reorg journals |
| Kaspa bespoke OTS | [KOC1/KOC2 cryptographic reasoning](https://github.com/michaelsutton/kaspa-ots-chain/blob/1ceab424d3b043d75af72eef5429f450ce8931d1/docs/cryptography.md), [measurements](https://github.com/michaelsutton/kaspa-ots-chain/blob/1ceab424d3b043d75af72eef5429f450ce8931d1/docs/measurements.md), [one-use wallet journal](https://github.com/michaelsutton/kaspa-ots-chain/blob/1ceab424d3b043d75af72eef5429f450ce8931d1/docs/wallet.md) | Raw 2,080-byte signature is **not** the full 8,711-byte KOC1 script |
| Additional Kaspa native hash PQ | [aglov413/kaspa-pqv `960d6ed`](https://github.com/aglov413/kaspa-pqv/tree/960d6ed24b8babe08f67d547ad3d3a2ab4121fe8); [biryukovmaxim/kaspa-xmss `e36538f`](https://github.com/biryukovmaxim/kaspa-xmss/tree/e36538f98c08ae7def78de5e66065c96169b69b6) | Direct script SLH-DSA, LMS and XMSS examples; very different script costs and signer-state conditions |
| ZK-PQ experimental route | [KaspaKii PQ ZK benchmark `388de9c`](https://github.com/KaspaKii/kaspa-pq-zk-bench/tree/388de9cc8cdcf4db419dec871913bdc21635f882); [independent survey](https://github.com/olafweller/kaspa-privacy-initiative/blob/main/research/kaspa-post-quantum-experiments.md) | Historical proof-generation costs and missing transaction-specific journal binding; no complete safe spending guarantee |
| ZK security changes | [RISC Zero critical advisory 11 Nov](https://github.com/risc0/risc0/security/advisories/GHSA-g6qg-9j8p-7j87), [Kaspa PR #1176](https://github.com/kaspanet/rusty-kaspa/pull/1176), [Ethereum Foundation BN254 warning 6 Dec](https://blog.ethereum.org/2026/12/06/bn254-security-warning) | Old native-STARK verifier unsound/deprecated; generic BN254 Groth16 is separately non-PQ and now classically questioned |
| PQ standards | [FIPS 204](https://csrc.nist.gov/pubs/fips/204/final), [FIPS 205](https://csrc.nist.gov/pubs/fips/205/final), [SP 800-230 **draft**](https://csrc.nist.gov/pubs/sp/800/230/ipd), [SP 800-208](https://csrc.nist.gov/pubs/sp/800/208/final), [seed FAQ](https://csrc.nist.gov/Projects/Post-Quantum-Cryptography/faqs) | Standardization is **parameter/usage-specific**, not blanket approval of custom adaptations |

Other Kaspa proposals to track as **separate problems**: [KIP-17 scripting](https://github.com/kaspanet/kips/blob/d832dbd89347dcb16d3d83bf6755b081714cbcb2/kip-0017.md), [KIP-20 covenant lineage](https://github.com/kaspanet/kips/blob/d832dbd89347dcb16d3d83bf6755b081714cbcb2/kip-0020.md), [KIP-21 application-lane sequencing](https://github.com/kaspanet/kips/blob/d832dbd89347dcb16d3d83bf6755b081714cbcb2/kip-0021.md), [KIP-24 transaction v1](https://github.com/kaspanet/kips/pull/41), [KIP-25 execution budgets](https://github.com/kaspanet/kips/pull/42), [KIP-22 classical public-key hiding](https://github.com/kaspanet/kips/pull/48) and [P2MR alternative](https://github.com/kaspanet/kips/pull/37). None alone provides a post-quantum UTXO commitment or full PQ funds authorization.

## 2. Threat model first: what must resist which quantum attacker?

| Guarantee | Explicit attack success condition | Subsystem | Consequence for decision |
|---|---|---|---|
| **PQ spending authority** | A spend is accepted without the key holder authorizing its actual input/amount/outputs | ML-DSA, signing preimage, validator, 32-byte commitment | This is what B directly targets |
| **Authenticated pruned bootstrap** | A fresh node accepts **different** live UTXOs under the *same already accepted header* | UTXO root, peer-supplied snapshot, IBD/import | Current MuHash risk; PQ signature alone does not fix it |
| **Fully replayed history** | A full-history node accepts invalid coin creation/spend despite checking all historical transactions | DAG acceptance, consensus, keys | Not equivalent to snapshot forgery; do not claim MuHash compromise automatically defeats every full node |
| **Economic reorg resistance** | Adversary's effective PoW overwhelms honest chain | kHeavyHash, real hashrate, DAG finality | Distinct D17 risk; new signatures and hash roots do not solve 51% or quantum mining economics |
| **Wallet recovery** | Funds exist but covered private key/intent cannot be recovered after loss/crash | encrypted wallet, backup, scan, pending journal | Need H2–H4; valid signatures do not imply safe custody |
| **Receiver unlinkability** | Observer groups independent recipient payments from chain or metadata | A invoices, coin selection, directory/RPC | Fresh addresses are not automatic graph/network anonymity |
| **Sound ZK authorization** | Invalid receipt proves a false statement, or a valid proof is not bound to actual transaction | verifier/VM/journal, proof-system keys | ZK adds a second independent high-stakes trust assumption |

**Critical distinction:** Kaspa's `import_pruning_point_utxo_set` compares finalized MuHash to the accepted header (`ImportedMultisetHashMismatch`). This is the **concrete reason** algebraic-group security matters for pruned IBD. The [Kaspa adversarial snapshot hardening issue](https://github.com/kaspanet/rusty-kaspa/issues/1100) describes defenses and found no practical bypass in its review. Quantum vulnerability is **not** a claim that such an exploit has occurred. Before calling *all Qaspa L1 consensus* quantum-resistant, explicitly state the cryptographic game and trust anchoring for that header field.

## 3. MuHash replacement: how to choose instead of following hype

### 3.1 Kaspa hash queue, actual invariants and hidden costs

The proposal appends `+x` on creation; on spend appends `-x`, then processes at most the oldest six events, dropping negative markers and stale positive records, rotating a still-live positive record to the tail. The commitment is `Hroot(head || queue_len || tail)` under separate domain tags. Claimed invariant: queue size at most `2N+2` for N live coins. **Same final set reached via different accepted histories may have different roots.**

- Bounded **hash operations** per spend rely on fast lookup of whether a popped coin is live; this is not O(1) database I/O, total snapshot transfer, arbitrary membership proof or reorg rollback.
- A **complete** hash-chain opening is O(N) events, not a short random-access UTXO membership proof. Newest-first bounded batches can validate the received suffix **against an already authenticated header**, but complete live-state knowledge still needs full opening and unique-outpoint/last-sign checks.
- The scheme explicitly needs **two materialized queue views** (virtual/pruning) and atomic reorg journals alongside UTXO diffs. A crash after updating just one state, a selected-parent switch, stale redo, wrong net removals and pruning-point advancement are consensus hazards.
- With a 48-byte inner digest, a packed sign+digest needs **at least 49 bytes**. At N=1,000,000, the `2N+2` upper bound implies **~98 MB per packed queue**, **~196 MB for two**, before keys, DB overhead, journals and actual UTXO bodies. Arithmetic upper bound, **not measured disk or memory**.
- Root history dependence can be perfectly deterministic when all implementations follow the exact accepted transition order. It is an **additional correctness obligation**, not by itself evidence of collision resistance or failure.
- The proposal's outer 256-bit digest and proposed 384-bit internal links have **different** quantum collision/fixed-target search games. Do not infer that outputting 48 bytes from BLAKE3 gives a 384-bit internal security level. A cryptographer must review the fixed-root second-opening game and multi-target extension.

**Independent limited model sanity check (not protocol proof):** I executed a disposable Python SHA-384-linked deque/live-map model with seed `20261207` for **30,000** create/spend mutations, sampling reconstruction against an independent current-set map. Observed final N=1,198, queue=1,607, link hashes=173,829, maximum sampled ratio `queue/(2N+2)=0.701`; two differently ordered histories with the same final coins yielded different roots. This checks toy algorithm bookkeeping, **not** actual Kaspa encoding, GHOSTDAG, DB crash recovery, quantum security or performance. Use a committed independent fixture and formal review before qualifying any candidate.

### 3.2 Competing alternatives and practicality

| Approach | Authenticated property / best reason to choose | Disadvantages that matter in Qaspa | Estimated additional production / tests LOC | C / P / confidence |
|---|---|---|---:|---|
| **MuHash with strictly limited PQ claim** | Existing fast set-commutative root; no new code | Quantum-snapshot security gap remains; cannot claim PQ state commitment | `0 / 150–400` threat tests | 2 / 5 / 8 |
| **Kaspa hash queue** | Hash-only, bounded hash append/cleanup per spend, streaming batch opening | History-dependent state and extra O(N) queue/journal storage; no compact arbitrary membership proof | `2,500–5,500 / 1,800–3,500` | 9 / 7 / 4 |
| **Canonical compressed sparse Merkle map, keyed by outpoint** | Same-set root independent of insertion order; concise membership/non-membership paths | Tree storage/cache/GC, path mutations and reorg versioning; naive 256-level path expensive without compression/caching | `3,500–7,500 / 2,000–4,000` | 8 / 8 if proof-rich use case / 5 |
| **Fixed-bucket canonical Merkle** | Parallelized state update and snapshot, canonical root if layout frozen | Bucket hot spots, extra layout invariants, multi-bucket root/rollback | `3,000–6,500 / 2,000–3,500` | 8 / 7 / 4 |
| **Utreexo-style authenticated forest** | Compact verifier roots and membership proofs for potential stateless/low-storage nodes | Prover/witness distribution and update complexity, witness freshness under DAG reorg; not a drop-in MuHash hash only | `4,500–9,500 / 3,000–6,000` speculative | 10 / 4 in first B / 2 |
| **Naive canonical sorted-set full hash** | Simple independent oracle of final UTXO set | Rehashes O(N) every block; impractical at 10 BPS for large N | `150–450 / 300–650` *test oracle only* | 2 / 2 in production / 8 |
| **Dual MuHash + independent hash-only scheme** | Defense-in-depth if both fully checked | Still implements second scheme and has two commitment/replay semantics | Chosen scheme **plus** `400–1,000 / 500–1,200` | 9 / 4 / 4 |
| **LtHash16 or new lattice accumulator** | Commutative incremental semantics, possible SIMD | [2026/2083 attack](https://eprint.iacr.org/2026/2083) reports ~`2^81` queries and `2^101` scalar ops for particular LtHash16 parameters, below prior claim; needs parameter-specific third-party crypto analysis | `2,500–6,500 / 1,500–3,500` before proof | 10 / 2 / 3 |

**KIP-21 is NOT the replacement:** it uses an active-lane sparse Merkle tree for **application sequencing commitment**, not for the global live UTXO multiset. Its versioned state/persistence patterns may be useful inspiration, but importing its root does not remove MuHash. Utreexo is likewise a state/witness distribution project, not an automatically canonical set root.

### 3.3 Falsifiable experiment

For 10k / 100k / 1m live UTXOs, measure on identical accepted synthetic histories: creation/spend skew; FIFO/newest-first/adversarial spends; 1/2/6-input transactions; 10-BPS target; independent canonical set oracle; chosen selected parent, blue/red accepted transactions, deep reorg and rollback; pruned snapshot import from an untrusted peer; missing/duplicated/truncated events; interruption before/after each atomic UTXO + root commit; source failover; hash calls, disk I/O, write amplification, memory, snapshot/proof bytes and p95/p99. **Only then** choose which trade-off is better. Hash queue may win if hot-path constant work dominates; canonical Merkle may win if proof APIs, recovery simplicity and state identity dominate. No winner has been demonstrated by our own measurements.

## 4. More Kaspa signature candidates: actual full-spend cost

| Scheme | Raw signature | Source-reported complete unlock/transaction and resource result | Key-lifecycle / cryptographic status | Technical verdict for B |
|---|---:|---|---|---|
| **Qaspa ML-DSA-44** | **2,420 B** | **3,739 B** canonical witness, `S(N,M)=94+3791N+50M` deterministic **mass-accounting** size, not transport bytes | FIPS 204 scheme; hedged/context/Chain ID; implementation and combined authorization need review | **Keep primary** |
| **Kaspa KOC1 bespoke OTS** | **2,080 B** | **8,711 B full script**, 178,511 VM units / 35,992 transient mass (fixture) | Hash-based proof proposal, **no independent human audit**, one signature/key, durable irreversibility | Interesting R&D, not a cleaner general wallet |
| **Kaspa LMS h15/w2** | **4,780 B** | **24,891 tx B**, 375,226 script units (author fixture) | One leaf/message; rollback/clone danger; specific NIST parameter/hardware profile must be checked | Poor everyday UX |
| **Kaspa FIPS205 SLH-DSA-128s** | **7,856 B** | **97,473 tx B**, 1,285,456 script units | Standard stateless signature, but large script/cost | Future specialty, not B |
| **Kaspa SLH-DSA-SHA2-128-24** | **3,856 B** | **25,926 tx B**, 266,270 script units | **NIST SP 800-230 is a draft**, strict lifetime ≤`2^24` signatures, **not approved for general-purpose use** | Investigate rare cold vault only |
| **Kaspa SLH 128-24d2** | **6,176 B** | **40,194 tx B**, 455,267 units | **Nonstandard** variant | Do not integrate |
| **Kaspa XMSS^MT BLAKE3/192** | ~**3,064 B** | ~84 KB compiled verifier plus a state covenant / separate state UTXO | Default chosen hash/tree combination **not NIST-approved** SP800-208 parameter, despite family resemblance; signer counters and hardware constraints | Too complex for B |
| **PQ through RISC Zero guest** | Signatures still computed off-chain | Historical reported RTX4090 ~5.35 s ML-DSA or 16.33 s SLH proving, plus receipt/circuit/VM dependencies | Old tag `0x21` native-STARK verifier **unsound**; complete transaction/journal binding must be proved; Groth16 BN254 **not PQ** | Avoid for B money |

Sources: [KOC1 measurements](https://github.com/michaelsutton/kaspa-ots-chain/blob/1ceab424d3b043d75af72eef5429f450ce8931d1/docs/measurements.md); [kaspa-pqv](https://github.com/aglov413/kaspa-pqv/blob/960d6ed24b8babe08f67d547ad3d3a2ab4121fe8/README.md); [XMSS scheme](https://github.com/biryukovmaxim/kaspa-xmss/blob/e36538f98c08ae7def78de5e66065c96169b69b6/docs/xmssmt-scheme-spec.md); [ZK historical test](https://github.com/KaspaKii/kaspa-pq-zk-bench/blob/388de9cc8cdcf4db419dec871913bdc21635f882/README.md).

**Important NIST correction:** SP 800-208 approves **specific** SHA-256/SHAKE256-based XMSS/LMS parameter sets and requires hardware cryptographic modules without exportable private state; a custom BLAKE3/192 `h=24,d=2` design is **not NIST-approved** merely because its architecture resembles XMSS^MT. [NIST's exact explanation](https://csrc.nist.gov/news/2020/stateful-hash-based-signature-schemes-sp-800-208) controls. SP 800-230 (13 April 2026) is an **initial public draft**, not a final general-use signature profile; high keygen/sign cost and `2^24` limit materially alter its practicality. NIST categories cannot be assigned to arbitrary protocol compositions or custom parameter choices.

**Old ZK verifier warning (distinct issues):** RISC Zero [GHSA-g6qg-9j8p-7j87](https://github.com/risc0/risc0/security/advisories/GHSA-g6qg-9j8p-7j87) required new prover circuit/receipt/verifier. Kaspa [#1176](https://github.com/kaspanet/rusty-kaspa/pull/1176) updates its RISC Zero Groth16 **SDK** but preserves the old native STARK tag `0x21` for consensus compatibility and explicitly deprecates its new use as unsound. Generic BN254 Groth16 tag `0x20` is independent of that *specific* GHSA, but is **not PQ**, and [Ethereum Foundation warned of classical BN254 insecurity on 6 December](https://blog.ethereum.org/2026/12/06/bn254-security-warning). A valid proof of a signature is also insufficient if the journal does **not** authenticate actual transaction outputs and prevouts. Thus proof-wrapped spending adds material risk instead of simplifying B.

## 5. The 32-byte commitment and ML-DSA security are different games

Core #33 binds a 1,312-byte ML-DSA public key to a **32-byte domain-separated BLAKE2b commitment**, revealed with the signature at spend time. To forge authorization for an **already fixed honest destination**, an idealized 256-bit target search with quantum Grover gives ~`2^128` query scale. For **T funded targets**, generic multi-target search can decrease to `sqrt(2^256/T)` (not counting oracle/setup costs). An **arbitrary collision** between *two attacker-chosen* destinations is a different game (~`2^(256/3) ≈ 2^85` ideal quantum collision queries). Do not assign one unconditional bits-of-security score to all three.

| Alternative | Benefit | Cost / open attack premise | Incremental production / tests LOC | C / P / conf |
|---|---|---|---:|---|
| **Current 256-bit commitment** | 32-byte script payload, compact 70-character dev Bech32m address | Requires explicit fixed-honest/multi-target/chosen-key security argument, not blanket FIPS-category inheritance | #33 existing; `0–120 / 250–650` extra vectors | 3 / 9 / 7 |
| **384-bit commitment** | Greater generic quantum arbitrary-collision margin (~128-bit ideal) | Changes script/address/billing/serialization; 48-byte payload + version/HRP/checksum gives roughly **96** Bech32m characters with `qaspa-dev1` (over normal 90-character bound), so actual codec redesign | `700–1,500 / 850–1,750` | 8 / 5 / 5 |
| **Alternative hash/domain without extending digest** | Could improve a *specified* implementation assumption | Does not make a 256-bit value 384-bit; breaks existing bytes if changed | `300–1,000 / 450–1,000` | 6 / 4 / 5 |

**Better decision process:** first get an independent review of the exact funded-target threat/security goal (D03/D05). Only change the 256-bit commitment **before public B format freeze** if that goal is not met. A longer digest is not automatically better for a fixed honest funded target, and a raw 70→96 character estimate needs exact codec vectors before being a protocol decision.

## 6. A real Qaspa architecture trade-off: independently random wallet keys vs deterministic derived keys

The approved B wallet plan uses independently generated keys in **small backup-verified encrypted batches** before exposure in receive/change/miner destinations. It does **not** pretend an old seed regenerates future unrelated random keys. This limits compromise propagation from **one exposed key** but creates refill/backup failure and recoverability UX costs.

FIPS 204 does specify deterministic `ML-DSA.KeyGen_internal(ξ)` from a 32-byte seed; NIST's [June 2026 FAQ](https://csrc.nist.gov/Projects/Post-Quantum-Cryptography/faqs) allows imported/exported seed representations. **This does not define a Qaspa HD wallet/KDF/index scheme.** A new reviewed PRF could derive different 32-byte child seeds for `(root, chain, account, purpose, index, suite, version)` but requires independent cryptographic review, cross-platform golden vectors and wallet migration rules.

| Model | Recovery and privacy | Blast radius and failure cases | Production / tests LOC beyond existing W | C / P / confidence |
|---|---|---|---:|---|
| **W0 accepted independent random batches** | Only immutable backed-up set guaranteed; uncertain old batch keys retained for scanning, no speculative future-key recovery | Batch-covering backup compromises its keys, but one isolated key leak need not derive siblings; backup exhaustion stops new exposed destinations | Existing W scope; extra `0–150 / 350–700` edge tests | 6 / 8 / 8 |
| **W1 deterministic root → child seed** | Root may recover all indexed future keys, but *discovery completeness* still requires authenticated gap/index/source scan | Root theft compromises *all* children; counter rollback, cloned wallet, purpose collision, large unknown gap, stale intent journal and cross-client drift | `1,200–3,000 / 1,500–3,000` | 9 / 7 / 4 |
| **W2 hybrid derived batches + allocation** | Potentially easier refill; must choose **one** coherent backup/coverage authority | Two overlapping recovery stories if not simplified; root still a global key | `1,500–3,500 / 1,700–3,400` | 9 / 6 / 4 |
| **W3 random keys exposed without verified independent backup** | Attractive convenience but funds created after old backup can be lost | Silent irreversible loss; violates accepted W reliability | Not acceptable | 2 / 1 / 9 |

**Required discriminating tests:** restore across 10k receive/change/reward indices with only allowed backup; malicious late payment to an earlier address; independent simultaneous devices; KDF version/chain changes; lost local journal; encrypted import/export; correct H2/H4 actual covered spend; operation retry with same signed bytes. **Even with W1**, ML-DSA hedged re-signing produces new witness bytes and does **not** recover the original pending operation. The transaction journal and key derivation are different authorities. **Recommendation:** retain W0 while H2 implementation continues, but open a **bounded W0-vs-W1 study before irreversible wallet-format freeze**, without starting a second signer or key hierarchy on another branch.

## 7. Fee sponsorship, static addresses and versioned state: useful but different products

Kaspa KOC2 signs bounded **payment intent** rather than the entire final transaction; its covenant verifies the owner's debit/successor and allows a sponsor to provide other inputs. Qaspa B signs ordered current outpoints, actual prevouts, output scripts and amounts, plus Chain ID. Qaspa's signed exact bytes are persisted before broadcast, and a timeout is **unknown**, never permission to re-sign automatically.

| Approach | Real advantage | Most serious extra invariant | Production / tests LOC | C / P / conf |
|---|---|---|---:|---|
| **Full-context ALL + exact-byte retry (Qaspa B)** | Simple review, bounded authorization and deterministic retry behavior | Fee edits require a newly approved signing operation | Already #33+W | 4 / 9 for B / 8 |
| **Sponsor pre-funds ordinary input/payment** | Reuses B, no new consensus | Two transactions; timing/trust/fee-griefing, not atomic | `250–850 / 300–750` optional | 4 / 6 later / 6 |
| **Restricted sponsor-only sighash** | Atomic third-party fee, unchanged owner recipient | Signed max debit, added inputs/output order/change, retry/replay, reorg, nonce/expiry and malleability all need proof | `1,800–4,500 / 2,000–4,500` | 9 / 5 later / 3 |
| **KOC2-style covenant intent** | Stable vault identity and flexible state transitions | Covenant ID, singleton live state, large script, sponsor authority and one-time-key rollback | `4,000–9,000 / 3,000–6,000` *plus prerequisites* | 10 / 3 in B/A / 3 |

A public **stable receive identifier** and **unlinkable one-time invoice** are also different demands. The former helps donation URLs but publicly binds a vault lineage; the latter creates distinct B commitments delivered privately (payer still knows recipient, amounts/graph/RPC metadata remain observable). A stable *off-chain authenticated invoice endpoint* could combine familiar UX with fresh commitments **without** a new consensus, but adds service availability, replacement/downgrade, privacy and backup issues. Existing A is preferable under accepted scope; any static address, KEM discovery note or covenant receive is a **later research item**.

**Version trap:** Qaspa B's **ScriptPublicKey version 1** does **not** mean Kaspa **transaction v1**; #33 candidate is transaction v0. Kaspa KIP-24 v1 includes new txid/payload hashing, covenant output binding and `compute_budget`. KIP-25 prices general VM work. KIP-20 covenant IDs restrict *lineage*, **not** arbitrary script/owner authority. Imported versions/opcodes must not accidentally make generic P2SH, ECC, weak ZK or unknown output class spendable on strict `pq-devnet-1`. Existing #29/C ownership must test every creation/spend/reward path without enabling a new script VM in B. First A may not silently change any released B relay/consensus rule.

## 8. Performance estimates: what we can calculate without inventing TPS

Core #33 development *metered-size* expression: `S(N,M)=94+3791*N+50*M`, with N inputs and M outputs. Current transient mass factor is four:

| Inputs / outputs | Metered size | Transient mass | Interpretation |
|---|---:|---:|---|
| 1 / 1 | **3,935** | **15,740** | One-output ordinary payment |
| 1 / 2 | **3,985** | **15,940** | Payment + change |
| 2 / 2 | **7,776** | **31,104** | Small consolidation |
| 6 / 2 | **22,940** | **91,760** | Upper currently supported ordinary shape |
| 7 / 2 | **26,731** | **106,924** | Violates candidate 100,000 per-transaction bound on this dimension |

At hypothetical **50 one-input/two-output transactions per block and 10 BPS**, `50×10×3985=1,992,500 metered bytes/s`. This is **not actual wire throughput**, because framing, blocks, DAG mergesets, mempool/P2P fanout, CPU, disk and measured stable acceptance are separate. Dividing an arbitrary block mass ceiling by transient mass is not a measured transactions-per-second result. Kaspa KOC1 benchmark's 35,992 transient mass and kaspa-pqv's scripted costs also use different transaction/VM profiles. Compare **identical full-node hardware, supported workloads, invalid-message DoS, p50/p99 signature costs, coinbase/reward consolidation, reorg, snapshot, bandwidth and DB I/O** before declaring a performance winner.

**Practical policy:** preserve one class-aware Qaspa compute/transient/storage calculator and explicit per-transaction limits; test rejection rather than silently splitting 7+ input payouts, auto fee-bumping or expanding generic script limits. KIP-25 generic VM pricing and native hash-chain opcodes solve other workloads and are not free B performance improvements.

## 9. Exact experiments and decisions that could change our architecture

| Research question / order | Independent experiment, review or threat game | A decision changes only if… | Owner / existing gate |
|---|---|---|---|
| **RQ-01 highest** — hash-only state commitment | Differential hash-queue vs canonical compressed/partitioned Merkle; Utreexo **separately**. Reorg, corrupt snapshot, trusted-header opening, crash cuts, I/O/RAM/p99/10 BPS. Distinguish full-history and pruned-bootstrap attacker games | Candidate has clear cryptographic guarantee, reproduces actual selected-parent history and measurable enough cost, or public claim explicitly narrows | C+N, R21, D19/P0-15 |
| **RQ-02 / D03** — 32 vs 48-byte commitment | Honest-funded vs attacker-chosen collision/multi-target security and address codec/policy vectors | Current construction misses owner-approved target; not merely because 384 is a larger number | C, D03/D05 |
| **RQ-03** — output-version contradiction | Source-diff #19's 37-byte v0 Genesis-invoice proposal vs #33's 32-byte native script v1 B format and A-only invoice | Accepted owner needs to reopen B bytes; otherwise #19 historical proposal is not normative | C/#19 owner, D04/D16 |
| **RQ-06** — actual W durability | Dirty crash, concurrent issue, exhausted prebacked batch, stale backup, unknown tx reply, H4 clean restore and spend | Wallet cannot demonstrably preserve money without new key/record semantics | W, D08–D10 |
| **RQ-07** — fair 10-BPS cost | Same SHA/build/CPU: real 1/2/6 input payments, invalid ML-DSA, fees/mass, accepted DAG, reward consolidation, node RSS/disk/P2P | Known B resource policy fails required operating envelope | C+N, D06/D18 |
| **RQ-08/09** — inherited unsafe script or root | Strict `pq-devnet-1` negative vectors for txv0/v1, ScriptPublicKey versions, generic P2SH/covenant, native-STARK tag 0x21, BN254 0x20, legacy Schnorr, unknown classes | One unsupported authority path creates/spends live B money or imported state claims false proof coverage | C+#29 owner, D01/D04/D19 |
| **NEW RQ-13** — random batches vs hardened deterministic ML-DSA child keys | Independent public vectors for `root→child ξ→key→commitment`; gap discovery, multi-device rollback, compromise blast radius, restored miner/change after backup, schema migration | A reviewed deterministic scheme clearly improves recoverability/UX without unacceptable risk or second recovery authority | C+W, D08–D10, before W format freeze |
| **NEW RQ-14** — alternative script/ZK PQ verification | Compare exact NIST parameter IDs, signer state, complete transaction binding, validator soundness, licensing and full resource costs of KOC1, SLH/LMS, XMSS and RISC Zero | A complete, independently reviewed safer/cheaper scheme exists; old unsafe proof path must never be advertised as equivalent | C, D04/D05/D19, future feature only |

**Evidence definition:** state source SHA, exact adversary/property, reference test fixtures and independent oracle, failure injections, benchmark environment, measured limits, real reviewer, caveats and decision owner. Neither a passing toy model nor another project's testnet announcement meets final money-security qualification. Continue independent W/N/S slices without waiting for R&D that does not affect their current contract.

## 10. Revised practical verdict

For ordinary B money, **keep ML-DSA-44, restrictive native 32-byte commitment output, full-context signing, explicit RNG/Chain ID, and same-byte pending retry**. They have fewer stateful invariants, smaller end-to-end script surface, and a clearer test boundary than custom OTS/XMSS, draft limited-use SLH or ZK-wrapped verification. That is a **design preference**, not proof of audit or public readiness.

The three genuinely unresolved **architecture-quality** decisions are **(1)** UTXO state commitment and pruned-bootstrap security, **(2)** exact 32-byte commitment security target vs chosen-key/multi-target adversaries, and **(3)** the wallet's random-backup batch vs carefully derived seed design. Kaspa's queue and hash-only vault work gives real insight into the first and into adversarial key-state tests, but does not supply a vetted replacement for all three.

**Do not** add a speculative alternate signature, broad script/covenant/ZK support or fee-sponsor consensus to current B or first A. Preserve the agreed staged MVP and release-claim honesty. This document is a **proposal**, not an accepted protocol update; no Rust E2E, audit, or merge of implementation PRs is asserted.

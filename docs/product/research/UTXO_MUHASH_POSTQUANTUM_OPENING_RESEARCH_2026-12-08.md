# RQ-01 / D19 — MuHash fixed-header opening and post-quantum assurance

**Snapshot:** research and crypto/issuance source audit at `90cc09675cacd4bd4ab76c443c513b3ca5028747`; implementation-status recheck on 9 December 2026 at master `f294ded87468b69edb025a2bca72f7e541f284b6`. The import path has since changed: merged Mining #34 adds duplicate rejection and persisted-store integrity verification, as recorded in §2.2. Historical source links below identify the original finding, not a current unpatched defect.
**Status:** non-normative cryptographic research supplement. It does not select a replacement accumulator, change protocol bytes, create a new D-item or authorize a full-L1 PQ claim.

## Executive conclusion

The previous shorthand — “Shor breaks MuHash” — is too strong. Shor invalidates the discrete-log assumption used in the original MuHash collision-resistance argument, but it does not automatically construct a different valid UTXO set that opens one already accepted header commitment. Bellare–Micciancio explicitly discuss the post-discrete-log case and reduce the remaining balance problem to modular subset sum; they do not prove that problem secure, but note no known attack in their model.

The source review identifies an assurance boundary in the composition: a domain-separated 256-bit BLAKE2b digest seeds the deterministic expansion into a 3,072-bit MuHash element. Expansion does not create additional seed entropy. Snapshot authentication relies on the committed aggregate value, so fixed-state second-preimage security, chosen-state collision resistance and valid-record constraints need separate evaluation. The generic query models below describe idealized hash problems; they are not demonstrations of an alternative accepted Qaspa snapshot.

The 29,000,000,000-KAS MAX_SOMPI constant is explicitly a **per-transaction** ceiling, not a global supply cap; it must not be used as the UTXO-count bound. I separately summed the current Mainnet schedule with its actual BPS history from [Mainnet parameters](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/consensus/core/src/config/params.rs), [BPS history](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/consensus/core/src/config/bps.rs), [coinbase subsidy calculation/table](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/consensus/src/processes/coinbase.rs), and [sompi limits](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/consensus/core/src/constants.rs): the pre-deflationary segment is before Crescendo at 1 BPS, so 50,000,000,000 sompi per block × 15,519,600 DAA units = 7,759,800,000 KAS. The deflationary segment starts before Crescendo and spans 94,645,400 seconds at 1 BPS, then continues at 10 BPS after activation; the 426-month subsidy table is applied with the code's per-block round-up on the 10-BPS portion. The deflationary subtotal is 20,616,442,445.420252 KAS, and the resulting current code-derived schedule totals 2,837,624,244,542,025,200 sompi (about 28.3762424454 billion KAS), assuming the current Mainnet profile, no premine and no additional issuance path. Consensus rejects zero-value outputs, so a state reachable through valid history satisfies N ≤ S_live / 1 sompi, where S_live is the sum of its live output amounts. Substituting the nominal table sum for an upper bound on S_live gives the illustrative N ≤ 2.8376×10^18 ≈ 2^61.30 and idealized query scale **2^97.35**. That substitution additionally requires a cumulative issuance/DAA accounting proof; summing the subsidy table does not establish it. This is a favorable illustrative target-count assumption conditional on that missing bound, not an expected UTXO count or a proven count of records for which valid attacker-controlled replacements can be constructed; fewer eligible targets increase the query estimate. This is a source-derived emission calculation, not a finalized D07 global-supply decision; D07 must freeze the monetary rules and establish the cumulative state-supply bound before this numerical substitution becomes normative. The actual live and eligible target counts are unknown and must be measured; blockspace, fees and record constraints reduce them, but no public Qaspa network exists from which to obtain live counts.

### Emission arithmetic cross-check

The schedule sum was independently recomputed from the exact 426-entry SUBSIDY_BY_MONTH_TABLE and the CoinbaseManager rounding rule in the pinned source. The month length is **2,629,800 seconds** (365.25 days / 12), not 30 days. The deflationary phase starts at DAA 15,519,600; Crescendo activates at DAA 110,165,000, so the first 94,645,400 deflationary seconds use 1 BPS and the remainder uses 10 BPS.

| Component | Exact sompi | KAS |
|---|---:|---:|
| Pre-deflationary phase | 775,980,000,000,000,000 | 7,759,800,000.000000 |
| Deflationary phase before Crescendo | 1,803,779,049,239,713,200 | 18,037,790,492.397132 |
| Deflationary phase after Crescendo (10-BPS per-block div_ceil) | 257,865,195,302,312,000 | 2,578,651,953.023120 |
| **Total** | **2,837,624,244,542,025,200** | **28,376,242,445.420252** |

**Upstream parity check:** I independently fetched the same source paths from kaspanet/rusty-kaspa master 68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1. The 426-entry subsidy table and 2,629,800-second month constant are byte-for-byte identical. The Mainnet deflationary DAA start (15,519,600), pre-deflationary subsidy (50,000,000,000 sompi per block), 10-BPS profile and Crescendo activation (110,165,000) are also identical. Therefore the same nominal schedule arithmetic applies to both inspected profiles. Source parity does not supply the missing cumulative issuance/DAA or accepted-snapshot state-size proof for either chain.

The reproducible calculation for each table month \(i\) is:
\[
T_i=[iM,(i+1)M),\quad M=2{,}629{,}800,\quad A=94{,}645{,}400,
\]
\[
P_i=|T_i\cap[0,A)|,\quad Q_i=|T_i\cap[A,\infty)|,
\]
\[
R_i=s_iP_i+10\left\lceil\frac{s_i}{10}\right\rceil Q_i,
\]
where \(s_i\) is the source table entry. Sum \(R_i\) over all 426 entries and add the pre-deflationary amount. This reproduces the exact sompi total above. It also catches a 200-sompi decimal transcription error that was corrected in the companion mining dossier.

**State-size qualification:** the new [D19/ML-DSA assurance check](CRYPTO_ASSURANCE_CHECKS_2026-12-09.md) separates the proved arithmetic inequality N ≤ S_live / a_min from the unproved substitution S_live ≤ S_nominal. Common transaction validation supplies a_min = 1 sompi and ordinary-transaction amount conservation; reward accounting, DAA-score progression, initial state and exceptional issuance still require a cumulative argument. A bound on two states reachable through valid history does not automatically bound every opening admitted by an aggregate-root snapshot verifier, which does not independently replay each record's history. That transfer is a separate D19 proof obligation, not evidence of a bypass.

**Multi-target oracle cost caveat:** `2^97.35` counts ideal oracle queries only. The model assumes coherent membership lookup over up to `N <= 2^61.30` existing 256-bit element digests. At that illustrative nominal-supply substitution, raw storage alone is `32N ≈ 9.08 × 10^19 bytes`, or about 90.8 decimal exabytes, before indexing and coherent-access overhead. The live and eligible target counts are unknown. The query model does not establish a practical lookup architecture, physical runtime or an end-to-end Qaspa security bound; it cannot be compared directly with ASIC hashes per second.

This is **not a practical attack demonstration**, a break of BLAKE2b, or evidence that a present-day attacker can steal funds. A divergent imported state would be a conditional consequence if an authenticated state-opening failure were established; no such failure is demonstrated here. That hypothetical local-state consequence does not by itself establish acceptance by honest full-history peers. The inspected path does not establish theft from the canonical chain or a consensus-wide break. The query estimate is a generic bound for a specific fixed-header snapshot-import game and deserves independent cryptographic review before Qaspa claims PQ-secure UTXO state.

## 1. Exact construction in Qaspa source

### 1.1 Per-record encoding

`consensus/core/src/muhash.rs::write_utxo` serializes, in order:

- outpoint transaction ID (32 bytes);
- outpoint index (u32 little-endian);
- UTXO block DAA score (u64 little-endian);
- amount (u64 little-endian);
- coinbase flag;
- ScriptPublicKey version (u16 little-endian);
- length-prefixed script bytes.

The outpoint and all UTXO metadata are part of the element input. Security analysis must preserve the exact canonical encoding and the validity constraints of complete states; hash-output size alone does not establish that relation.

### 1.2 Hash-to-element and final root

The inspected source establishes the following exact composition:

- `MuHashElementHash` is a keyed/domain-separated BLAKE2b hash with 32-byte output and public domain key `MuHashElement`.
- `data_to_element` initializes `ChaCha20Rng::from_seed(hash.as_bytes())`, expands that 32-byte seed to 384 bytes, and parses the result as `U3072`.
- `U3072` arithmetic uses the modulus represented by `2^3072 - 1,103,717`.
- `MuHash` multiplies elements into a numerator, keeps removals in a denominator, normalizes by division at serialization/finalization, and hashes the 3,072-bit serialized accumulator with `MuHashFinalizeHash`.
- `MuHashFinalizeHash` is another domain-separated BLAKE2b hash with 32-byte output and public domain key `MuHashFinalize`.

The domain keys are public domain-separation constants, not secret MAC keys. The 3,072-bit expansion does not increase the second-preimage strength of the 256-bit seed hash: equal `MuHashElementHash` outputs deterministically produce equal ChaCha20 streams and equal accumulator elements.

Primary source:
- [MuHash element and finalization implementation](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/crypto/muhash/src/lib.rs)
- [U3072 modulus and arithmetic](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/crypto/muhash/src/u3072.rs)
- [Domain-separated BLAKE2b hashers](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/crypto/hashes/src/hashers.rs)
- [Canonical UTXO element serialization](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/consensus/core/src/muhash.rs)

## 2. Fixed-header snapshot-import game

### 2.1 What the header authenticates

Qaspa's block-header hash includes `header.utxo_commitment` as a header field. The PoW path also binds the field: `State::new` computes the pre-PoW hash from the header with timestamp and nonce zeroed, then the PoW hasher incorporates that pre-PoW hash, timestamp and nonce. A peer cannot simply substitute an arbitrary UTXO root for an already accepted header: doing so would require a collision/second-preimage in the header hash and would also have to preserve the separate pre-PoW hash context. The fixed-header security question in this report holds the header and its PoW fixed and asks whether the committed value authenticates a unique valid complete state. A quantum chosen-header collision against `BlockHash` and the pre-PoW hash is a separate attack game and is not claimed impossible or fully analyzed here.

Sources: [header hashing](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/consensus/core/src/hashing/header.rs), [PoW pre-hash construction](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/consensus/pow/src/lib.rs), and [PowHash input](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/crypto/hashes/src/pow_hashers.rs).

### 2.2 What the IBD importer verifies

The original import path inspected at `90cc0967` was:

1. IBD requests the pruning-point UTXO set and consumes peer-provided chunks.
2. `append_imported_pruning_point_utxos` writes each chunk into the pruning-meta UTXO store and independently accumulates its MuHash.
3. `import_pruning_point_utxo_set` finalizes the accumulated MuHash and compares it with the authenticated pruning-point header's `utxo_commitment`.
4. After a match, the importer records the UTXO-set position, copies the pruning-meta set into the virtual UTXO set, and validates the pruning point's own transactions.
5. It then calculates/commits virtual state from that imported set.

The P2P conversion maps the received outpoint and UTXO-entry fields into native structures. In this import path, there is no separate replay/proof that each imported outpoint was created by a historically accepted transaction. The aggregate commitment is the snapshot-authentication boundary. This is a normal fast-IBD architecture trade-off, not by itself a bug; it means the accumulator's fixed-root opening security is security-critical.

**Historical uniqueness / store-consistency finding (`90cc0967`):** the import boundary did not explicitly ensure that the tuple stream and materialized unique-outpoint store represented the same set. The original report was conditional on an authenticated root match and did not demonstrate a commitment bypass. [Issue #54](https://github.com/qaspa-org/qaspa/issues/54) tracked this input invariant separately from D19 cryptographic assurance.

**Remediation now merged:** Mining #34 was squash-merged as `d0412f4e` and is included in master `f294ded8`. `validate_pruning_point_utxo_chunk` rejects duplicates within a chunk and against the previously imported store before persistence or MuHash updates; database read errors propagate. During the existing bounded copy, `import_pruning_point_utxo_set` recomputes the persisted-store MuHash and verifies equality before trusted publication. The IBD stable flag is raised only after success. The original missing-guard finding is therefore **remediated in source**, not an outstanding unimplemented fix. This research PR changes no implementation.

The retained [Mining H3 run 48224576042](https://github.com/qaspa-org/qaspa/actions/runs/48224576042) reports 6/6 import tests and 3/3 persisted-store integrity tests passing; the [Mining receipt §§43–44](../execution/MINING_NETWORK_RECEIPT.md) records their scope. These checks establish the tested storage/input invariants, not quantum resistance or complete G7 recovery. Source: [append/preflight](https://github.com/qaspa-org/qaspa/blob/f294ded87468b69edb025a2bca72f7e541f284b6/consensus/src/consensus/mod.rs), [persisted-store verification](https://github.com/qaspa-org/qaspa/blob/f294ded87468b69edb025a2bca72f7e541f284b6/consensus/src/pipeline/virtual_processor/processor.rs), [IBD publication lifecycle](https://github.com/qaspa-org/qaspa/blob/f294ded87468b69edb025a2bca72f7e541f284b6/protocol/flows/src/ibd/flow.rs).

Relevant exact-source paths: [chunk persistence and per-tuple accumulation](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/consensus/src/consensus/mod.rs), [UTXO keying and write_many](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/consensus/src/model/stores/utxo_set.rs), [generic write_many](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/database/src/access.rs), and [cache insert_many](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/database/src/cache.rs).

**Historical upstream comparison:** source revision `68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1` used the same original tuple-stream/materialized-store pattern. Its separate SMT import did not replace the MuHash UTXO import. That observation does not describe Qaspa after the merged remediation above; no upstream publication or coordination is authorized by this dossier.

Sources:
- [IBD chunk consumption](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/protocol/flows/src/ibd/flow.rs)
- [Chunk persistence and multiset accumulation](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/consensus/src/consensus/mod.rs)
- [Aggregate root check, virtual-set copy and pruning-point transaction validation](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/consensus/src/pipeline/virtual_processor/processor.rs)
- [P2P UTXO record conversion](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/protocol/p2p/src/convert/tx.rs)
- [10-BPS emission schedule and rounded monthly subsidies](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/consensus/src/processes/coinbase.rs)
- [10-BPS DAA scaling and pre-deflationary subsidy](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/consensus/core/src/config/bps.rs)
- [Current Mainnet block-rate / deflationary parameters](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/consensus/core/src/config/params.rs)
- [Nonzero output consensus check](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/consensus/src/processes/transaction_validator/tx_validation_in_isolation.rs)

### 2.3 Assurance boundary and limits

The relevant assurance question is whether one authenticated, fixed header can admit a different **valid complete state** under the concrete encoding and commitment construction. An ideal hash collision or an abstract group relation does not answer that question. State validity, unique outpoints, selected-chain provenance, metadata rules and the materialized-store invariant must be considered together.

The merged import guards address malformed-set and store-consistency errors. They do not replace the accumulator's cryptographic assurance, nor does the absence of full-history replay during fast IBD demonstrate a vulnerability by itself. This dossier contains no demonstrated accepted alternate snapshot, fund theft or consensus-wide break. Independent review should assess the security claim and its assumptions without promoting a conditional model to an observed exploit.

## 3. Generic quantum query estimate

For an ideal 256-bit hash and one fixed target, Grover second-preimage search takes approximately 2^128 oracle queries. If the attacker may match any of N distinct target element hashes, the ideal multi-target estimate is:

`Q(N) ≈ sqrt(2^256 / N) = 2^(128 - 0.5 log2(N))`

| Target UTXO hashes N | Idealized query exponent |
|---:|---:|
| 10^6 | 2^118.03 |
| 10^9 | 2^113.05 |
| 10^12 | 2^108.07 |
| 2.8376×10^18 (nominal Mainnet schedule substituted conditionally) | 2^97.35 |

The last row conditionally substitutes the nominal Mainnet schedule for S_live; it is not a proved global UTXO ceiling; MAX_SOMPI is only a transaction cap, not a global supply cap. The consensus isolation validator rejects zero-value outputs, but does not impose a positive consensus dust floor in the inspected output-range check. The 11,523-sompi compact-output dust figure in the current PQ payment research must not be silently treated as a consensus minimum. If D07 later freezes a larger minimum output, the maximum target count and multi-target estimate improve accordingly.

The \(O(\sqrt{M})\) search basis is Grover's unstructured database search ([Grover 1996](https://arxiv.org/abs/quant-ph/9605043)); the \(N\)-target form above assumes the candidate predicate can coherently test membership in the target set. This is a query-complexity model only. It omits:
- fault-tolerant BLAKE2b circuit depth, gate count, logical/physical qubits and error correction;
- coherent membership lookup over the N target hashes;
- the cost of obtaining a trusted full target set;
- candidate-record constraints and implementation overhead;
- any additional network-isolation or PoW requirements.

It is not a forecast of a practical quantum computer or a measured attack time. It does show why “256-bit element hash” must not automatically be described as “128-bit PQ security” without accounting for the multi-target set size.

## 4. Additional collision games and post-discrete-log analysis

The original Bellare–Micciancio construction relies on discrete-log hardness for its formal multiset collision-resistance argument. In [*A New Paradigm for Collision-Free Hashing* (1997)](https://cseweb.ucsd.edu/~mihir/papers/inchash.pdf), §2.4/Appendix B define the abstract group balance problem and relate its hardness to discrete logarithms; Appendix C then considers a particular fixed-message attack path which becomes a modular subset-sum target equation after taking discrete logs. The authors say it is not clear how to find collisions by that route and explicitly caution that this does **not** prove collisions are harder than discrete-log computation. The paper's proof treats the element map as an ideal random oracle into the group. Qaspa instead maps a 256-bit BLAKE2b digest through ChaCha20 into a 3,072-bit integer; this is a deterministic 256-bit-seed image, not a uniform random group element. The exact relationship between that concrete map and the paper's ideal-oracle argument needs separate review. Qaspa's source names the modulus as prime; independent Kaspa Go MuHash and Bitcoin Core implementations describe the same constant as the largest 3,072-bit safe prime ([kaspanet/go-muhash](https://github.com/kaspanet/go-muhash/blob/main/muhash.go), [Bitcoin Core](https://github.com/bitcoin/bitcoin/blob/master/src/crypto/muhash.cpp)). For every prime \(p\), \(\mathbb{F}_p^*\) is cyclic of order \(p-1\). The additional safe-prime condition \(p=2r+1\) with prime \(r\) establishes the special factorization \(p-1=2r\); it is not required for cyclicity. This is strong implementation provenance, but this audit did not find a machine-checkable primality certificate for \(p\) and \(r\); independent arithmetic certification remains an assurance item.

A new result is directly relevant to the **abstract balance subproblem** in that proof. Chukhin, Kulikov, Levitskii and Mihajlin (7 August 2026) give an O*(3^(2n/7)) quantum algorithm for **Pigeonhole Modular Equal Subset Sum**: given n positive integers and modulus q <= 2^n - 1, find two distinct subsets with equal sum modulo q. This is equivalent to finding a nonzero ternary relation with coefficients in {-1, 0, 1} modulo q, exactly the algebraic form of equal products of two disjoint subsets after taking discrete logarithms. The paper's construction assumes coherent read-write quantum random-access memory (QRAQM), with polylogarithmic coherent lookup to stored list entries. This memory model is a major implementation assumption, not a costed physical QRAM architecture.

**Group-order qualification:** the original Kaspa Go MuHash source and Bitcoin's independent MuHash implementation both describe p = 2^3072 - 1,103,717 as the largest 3,072-bit safe prime. An independent arbitrary-precision probable-prime check of p and (p−1)/2 also returned prime for both. This is strong corroboration, but this research pass did not generate or verify a formal primality certificate. Under the source's prime-modulus premise, the multiplicative group modulo p is cyclic of order q = p − 1, and q is below 2^3072, so the theorem's numeric condition q ≤ 2^n − 1 holds at n = 3072. The field/group-order premise depends on primality of p; certification of (p−1)/2 is a separate check of the stronger safe-prime claim. Neither certificate was produced in this dossier. Choosing n = 3072 is an abstract parameter substitution; it does not establish an application-specific valid-state instance. The theorem then gives a worst-case algorithmic upper bound of \(O^*(3^{2\cdot3072/7})=O^*(2^{1391.14})\) for that abstract modular equal-subset-sum instance, after the discrete logarithms have been obtained. This is an asymptotic gate-operation bound in the paper's standard circuit model augmented with coherent read-write QRAQM, where coherent access to a list entry is assumed polylogarithmic in list size; it is not a physical fault-tolerant resource estimate. This is **not yet a direct attack bound for Qaspa's fixed-snapshot game**: the 2026 theorem finds two arbitrary equal-sum subsets, whereas the snapshot attack needs a collision between the actual selected-chain UTXO set and a forged alternative. A reduction must show how to force one side to equal that fixed actual state while preserving valid record encodings and unique outpoints. The theorem also does not include the Shor cost of computing those logs or provide a physical quantum resource estimate.

This is strong evidence against the simplistic claim that “Shor immediately forges MuHash”. The 2026 result gives a quantum algorithm for the abstract balance subproblem after DLP becomes easy, but it is not a demonstrated collision route for Qaspa's accepted UTXO state: a balance relation among abstract group elements does not automatically provide valid alternative outpoints/records, unique live entries, or an opening whose one side is the actual selected-chain state. The more direct 256-bit per-element second-preimage path described in §2–3 remains a separate attack game.

Sources:
- Bellare–Micciancio, *A New Paradigm for Collision-Free Hashing: Incrementality at Reduced Cost* (1997), especially Appendix C: [paper PDF](https://cseweb.ucsd.edu/~mihir/papers/inchash.pdf).
- Chukhin et al., *Improved Quantum Algorithms for Subset Sum and k-SUM* (7 August 2026): [arXiv paper](https://arxiv.org/abs/2608.07309), especially §2.3 and §4 / Theorem 4.2.

### 4.1 Comparison with the current hash-queue proposal

The hash-queue author note suggests BLAKE2b-384 for record/link hashes and a BLAKE2b-256 outer root over the queue head, length and tail. Under the same idealized multi-target model:

- A 384-bit record/link hash has a fixed-target second-preimage scale near 2^192 and an unconstrained arbitrary-collision scale near 2^128. A valid queue-history collision still has to satisfy the proposal's canonical event/order constraints.
- With at most 2N+2 queue records under the proposal's claimed bound, a fixed-target multi-target estimate is roughly 2^192 / sqrt(2N+2). With the same unproved nominal-supply substitution N <= 2.8376×10^18, that illustrative figure is about 2^160.85 queries; the cumulative supply and admissible-opening qualifications above apply equally here.
- The 256-bit outer root still has a generic fixed-target quantum second-preimage scale around 2^128. If the attacker can choose both valid queue states before the header commitment is fixed, the generic arbitrary-collision scale is instead around 2^85.3; whether that chosen-state game is feasible under the queue's canonical history rules is an unresolved proof obligation.

Thus the hash queue may avoid MuHash's specific 256-bit *per-record* multi-target ceiling; in this simplified model its outer 256-bit root becomes the tighter generic bound. This is a potentially meaningful cryptographic advantage, not an approval. The queue's event-history semantics, canonical ordering, 2N+2 bound, snapshot completeness, activation bridge, atomic journal/reorg recovery and independent reduction remain unproven. Its root is history-dependent rather than a pure set commitment, which changes the validation and migration problem.

### 4.2 Chosen-record collision game

There is a second, distinct game that must not be conflated with fixed-target second-preimage search. If an attacker can choose **both** record encodings before the accepted header is fixed, generic quantum collision search against an ideal 256-bit hash has a query scale around \(2^{256/3}\approx2^{85.3}\) (BHT-style collision search), rather than Grover's fixed-target \(2^{128}\). That is only a generic hash bound: the actual Qaspa game must require one side to be a genuinely created, spendable transaction output, preserve the victim's exact script/amount/DAA/coinbase fields as applicable, use unique outpoints, and then substitute the other side in a malicious snapshot. The transaction-ID and valid-output constraints may materially change the search domain and cost. No such valid-record collision or end-to-end snapshot exploit has been demonstrated. The independent review must analyze this chosen-record game alongside the multi-target second-preimage game. The generic query bound is from Brassard, Høyer and Tapp, [*Quantum Algorithm for the Collision Problem* (1997)](https://arxiv.org/abs/quant-ph/9705002). The distinction between the classical table and quantum workspace is also explicit in [Aaronson's query/space discussion](https://www.scottaaronson.com/papers/open.pdf). At its optimal parameter, BHT stores a **classical table** of \(R^{1/3}\) input/output pairs, where \(R\) is the hash output range size, and then runs Grover search; for a 256-bit hash, \(R=2^{256}\) and the table is on the order of \(2^{85.3}\) classical entries. The table itself is **not** 2^85.3 qubits: Aaronson's summary of BHT gives \(O(R^{1/3})\) bits of classical memory and \(O(\log R)\) qubits. However, the Grover predicate must test membership against that table in superposition. Efficient gate-time realization therefore needs QRAM or an equivalent coherent lookup; a naive reversible scan would add \(O(R^{1/3})\) work per Grover iteration. The BHT paper gives a space-time trade-off: reducing table size increases query/time work. The \(2^{85.3}\) figure is a query bound, not a physical runtime estimate, and does not price a reversible valid-transaction generator, memory-access circuitry, or fault-tolerant implementation.

### 4.3 The missing reduction: an equal-subset relation is not a fixed-state opening

The 2026 theorem solves its stated abstract list problem. It does not establish that a previously authenticated Qaspa state has a different valid opening. A complete assurance argument must distinguish arbitrary equal-sum subsets from a fixed accepted state and account for canonical record validity, unique outpoints, selected-chain membership and application-level ownership. None of those conditions follows from a group equality alone.

The arithmetic substitution `n = 3072` gives `O*(2^1391.14)` in the paper's model. Here `n` counts list entries; matching it to the modulus bit length does not supply a valid Qaspa instance. The quoted algorithm assumes coherent read-write QRAQM and polylogarithmic coherent lookup. Its list-size expression at that parameter is `3^439`, approximately `2^695.8` entries. These are abstract model requirements, with no physical implementation cost established here.

For prime `p`, the multiplicative group has order `p−1`; the stronger safe-prime factorization is a separate arithmetic claim. This review has not produced formal primality certificates. More importantly, neither that group structure nor the list theorem supplies the missing fixed-state security reduction.

**Disposition:** retain the paper as relevant theoretical context. Do not call its complexity a Qaspa attack cost, a lower bound on MuHash security or a proof of a valid alternative snapshot. The application-specific security claim remains an independent-review item.

## 5. What this changes — and what it does not

### Changes

- The post-Shor analysis must include both the modular equal-subset-sum balance problem and the per-element hash second-preimage game.
- The element hash's 256-bit output, public domain separation, deterministic ChaCha20 expansion and multi-target set size must be part of the D19 security claim.
- A proved D07 live-supply bound and minimum nonzero output would bound N; nominal schedule arithmetic alone does not establish that bound.
- Snapshot import's lack of per-record historical provenance makes the fixed-header opening game the correct assurance target.

### Does not change

- It does not demonstrate a practical theft or network-wide consensus break.
- It does not justify saying Shor directly solves MuHash.
- It does not automatically select hash queue, SMT, Utreexo, LtHash or dual commitment.
- It does not justify changing the current MVP or adding a new consensus feature without an independent security review.

## 6. Required next evidence

1. **Independent cryptographer review:** assess the exact fixed-header state-authentication claim, concrete hash-to-element composition, validity constraints and available reduction evidence. Distinguish an unresolved assumption from an established vulnerability.
2. **Concrete target-count bound:** establish the cumulative live-supply bound from DAA/reward accounting and the initial state, then combine it with the minimum consensus output amount. Separately justify its application to the snapshot-verifier game. Keep relay dust policy separate from consensus validity.
3. **Quantum resource review:** estimate fault-tolerant BLAKE2b-256 second-preimage search, multi-target coherent lookup and the 3,072-bit finite-field DLP / modular-subset-sum route. Report gates, depth, qubits, memory model and parallelism, not only query exponents.
4. **Collision versus fixed-state assurance:** assess whether generic collision results apply to complete valid states under the protocol encoding and history constraints. Do not transfer an abstract hash bound to an accepted-state claim without a reviewed argument.
5. **Import qualification:** preserve the merged duplicate rejection and persisted-store integrity checks and their retained regression evidence. The broader interrupted-import, retry, recovery and release obligations remain with G7; they do not substitute for accumulator security.
6. **Apples-to-apples alternatives:** compare MuHash, hash queue, SMT and any dual construction under the same fixed-header opening and chosen-record collision games, target count, IBD/reorg/crash model and 256/384-bit hash assumptions.
7. **Header/PoW identity game:** separately analyze quantum chosen-header collisions across `BlockHash` and the timestamp/nonce-zeroed pre-PoW hash. A collision in the full header ID alone does not automatically preserve the PoW input; document the exact dual-hash/PoW game before making a block-identity security claim.
8. **Public claim:** until steps 1–7 have an independent disposition, retain a bounded statement: PQ payment authorization is a candidate; the inherited UTXO state commitment has an unresolved quantum assurance boundary. Do not claim full-L1 PQ.

**Current recommendation:** retain MuHash as the implementation baseline for now, but do not treat its 3,072-bit field size as a 3,072-bit post-quantum security claim. The next decision is a D19 assurance decision, not an immediate accumulator replacement.


## 10 December 2026 addendum — quantum PESS results and the MuHash game boundary

**New source:** Markus Baumann and Claudia Linnhoff-Popien, [*Sampling the Excess: Faster Quantum Algorithms for Pigeonhole Equal Subset Sum*](https://arxiv.org/abs/2612.10800v1), arXiv:2612.10800v1, submitted 7 December 2026 (preprint; not yet peer reviewed).

The paper's stated modular problem is: given arbitrary integers and a modulus `q < 2^n`, find two distinct subsets whose sums agree modulo `q`. Its main bounds are:

- Integer PESS: $O^*(2^{0.281n})$ with ordinary classical memory and polynomially many qubits. The separate Lean execution certificate uses $9/32 = 0.28125$; Appendix G distinguishes it from the parameter-arithmetic check for the headline $0.281$ bound.
- Integer PESS with quantum random-access classical memory (QRACM): $O^*(2^{0.22n})$.
- Modular PESS: $O^*(q^{0.36})$ with ordinary memory and $O^*(q^{0.275})$ with QRACM.
- The algorithms find a collision with probability at least $2/3$ on promised inputs. With ordinary memory, the table size is at most the running time; the QRACM result assumes coherent superposition access to a classical table.

Appendix G reports Lean 4 execution guarantees for ordinary-memory algorithms, with work exponents $9/25$ for modular PESS and $9/32$ for integer PESS, plus a separate parameter-arithmetic check for $0.281$. This dossier checks the paper's description; it does not replay the embedded verification records or certify the QRACM and polynomial-space implementations. Those records do not formalize the MuHash mapping or prove a fixed-header opening reduction.

### Applicability to MuHash

After an algorithm for the underlying group discrete logarithm is available, each multiplicative MuHash element can be represented by an exponent in the cyclic group of order `q = p - 1`; equality of products then becomes equality of sums modulo `q`. Since the source modulus is 3,072 bits and `q < 2^3072`, the paper's modular-PESS promise `q < 2^n` is satisfied at the abstract parameter `n = 3072`. This is a valid application of the theorem to a list of 3,072 group elements as an **abstract subset-balance problem**, conditional on the DLP step and the prime-modulus/group premise. It does not imply that the theorem's list must be the entire UTXO set.

The result is relevant to the **unrestricted two-subset balance/collision subproblem** and should be included in an independent review of the post-discrete-log assumption. It produces an abstract equality between subset products. That equality does not by itself establish two distinct valid UTXO maps satisfying Qaspa's fixed-header acceptance rules; a separate reduction and verifier-level argument are required. No general impossibility claim follows from uniqueness checks alone.

It does **not**, by itself, solve Qaspa's fixed-header snapshot-opening game. A complete attack still needs a different syntactically valid UTXO map, exact canonical record encodings, unique outpoints, admissible amounts/scripts/DAA metadata, and equality to one fixed authenticated header commitment. Those constraints and the reduction from arbitrary PESS output to a valid alternative map are not established by the theorem.

For a 3,072-bit prime field, `q = p - 1` has `log2(q)` just below 3,072. The paper's **modular** bounds therefore correspond approximately to `2^1106` time with ordinary memory (`q^0.36`) or `2^845` with QRACM (`q^0.275`). The latter assumes coherent superposition access to a classical table and is not ordinary RAM. The same paper's general finite-abelian-group sampler (Theorem 2.2 / Corollary 2.3) gives `O*(sqrt(|G|))` with polynomially many qubits and no extra memory; for `|G| ≈ 2^3072`, that is approximately `2^1536`. The faster `q^0.36` / `q^0.275` modular bounds are the scalar modular-subset-sum results, applicable after the quantum discrete-log representation step for this cyclic field group; they are not the generic group bound. The integer-PESS `2^(0.281n)` bound requires the separate positive-integer promise `sum(a_i) < 2^n - 1`, which is not established for the chosen list of 3,072 discrete-log residues. That promise must be checked for any alternative choice of list before using the integer bound; it must not simply replace the modular estimate. These modular bounds remain far beyond practical computation, and they still address collision finding rather than the fixed-target valid-snapshot game.

**Memory-model and low-space qualification (review refinement):** the paper distinguishes QRACM from QRAQM. QRACM stores classical table entries but permits coherent read access in superposition; it does not mean an ordinary classical RAM can be queried coherently for free, and it is not the same model as a memory holding arbitrary quantum states. Therefore the \(q^{0.275}\) modular bound is a separate, stronger memory-access assumption than the \(q^{0.36}\) ordinary-memory result. The paper also gives a polynomial-space modular algorithm with a sub-polynomial saving over the Grover baseline, \(O^*(\sqrt q\,2^{-\Omega(\sqrt{\log q\log\log q})})\). Its short-quantum-run result is for integer PESS; Table 1 does not give a corresponding short-run modular-PESS bound. These are useful algorithmic trade-offs for the abstract subset-sum problem, but they do not repair the application gap: none supplies a reduction from its arbitrary equal-residue pair to a second valid UTXO map opening one fixed accepted Qaspa header. A Qaspa resource estimate must separately price (i) obtaining the discrete-log representation, (ii) the algorithm's memory model and table construction/access, and (iii) the constrained fixed-target record-generation/recovery step. The ordinary-memory Lean records described above do not certify this Qaspa-specific reduction or a physical fault-tolerant cost estimate. See the paper's [arXiv record](https://arxiv.org/abs/2612.10800v1) and [PDF, especially the algorithm comparison and polynomial-space section](https://arxiv.org/pdf/2612.10800v1).

**Concurrent-work comparison:** the paper itself notes Senge's concurrent \(O^*(2^{3n/11})\) PESS claim with QRAQM (LAIF, arXiv:2612.01141, §10.24.8). This is not a better modular-PESS exponent for the MuHash mapping: it is an integer-PESS result under QRAQM, a stronger memory model that permits quantum-state memory, whereas Baumann–Linnhoff-Popien's \(q^{0.275}\) modular result uses QRACM (coherent read access to classical table entries). The paper's own comparison places its \(2^{0.22n}\) QRACM PESS result below Senge's claimed \(2^{3n/11}\) QRAQM exponent. These are separate algorithm/problem/memory rows; do not combine their exponents or treat either as a direct MuHash attack. The Senge item is cited here as a concurrent claim reported by the PESS paper, not independently verified in this dossier: https://arxiv.org/abs/2612.01141.

The modular exponents must not be substituted into the existing `2^97.35` fixed-header query illustration. They use a different problem parameter and success condition; the `q` in the paper is the modular group size, not the number of UTXOs or the nominal coin supply. Any proposed reduction must state whether it solves unrestricted collision, chosen-set collision, or fixed-target second-preimage, and must account for valid-record generation and memory-access assumptions separately.

**Decision impact:** research only. This source strengthens the case for an independent post-Shor modular-balance review, but does not demonstrate a Qaspa snapshot forgery, change the current MuHash implementation, establish a practical attack, or select Hash Queue/Patricia. Keep the existing D19 decision boundary and all current implementation lanes unchanged.


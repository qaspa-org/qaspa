# RQ-01 / D19 — MuHash fixed-header opening and post-quantum assurance

**Snapshot:** 9 December 2026. **Qaspa master:** `bc8f0e04983adb68fb9f4f6d0d1bff3ff7835f75` (master advanced from `90cc0967` with execution-plan documentation only; all MuHash/import/emission source paths audited below were rechecked and remain pinned to `90cc0967`).  
**Status:** non-normative cryptographic research supplement. It does not select a replacement accumulator, change protocol bytes, create a new D-item or authorize a full-L1 PQ claim.

## Executive conclusion

The previous shorthand — “Shor breaks MuHash” — is too strong. Shor invalidates the discrete-log assumption used in the original MuHash collision-resistance argument, but it does not automatically construct a different valid UTXO set that opens one already accepted header commitment. Bellare–Micciancio explicitly discuss the post-discrete-log case and reduce the remaining balance problem to modular subset sum; they do not prove that problem secure, but note no known attack in their model.

A more direct, source-grounded quantum attack path is now identified:

1. Qaspa's per-UTXO element is derived from a **domain-separated 256-bit BLAKE2b digest**.
2. That digest seeds ChaCha20, which deterministically expands it into the 3,072-bit MuHash element.
3. A second-preimage for one existing element digest therefore produces the **exact same 3,072-bit accumulator element**, without solving a discrete logarithm.
4. The IBD snapshot importer authenticates the aggregate MuHash root against the accepted pruning-point header, but it does not independently prove the historical provenance of every imported outpoint/entry. It copies the authenticated snapshot into the virtual UTXO set and validates the pruning point's own transactions.
5. In an ideal Grover model, a fixed-target second-preimage against one 256-bit element hash costs about 2^128 oracle queries. If the attacker can target any of N live UTXO element hashes, the generic multi-target scale is approximately 2^128 / sqrt(N).

The 29,000,000,000-KAS MAX_SOMPI constant is explicitly a **per-transaction** ceiling, not a global supply cap; it must not be used as the UTXO-count bound. I separately summed the current Mainnet schedule with its actual BPS history from [Mainnet parameters](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/consensus/core/src/config/params.rs), [BPS history](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/consensus/core/src/config/bps.rs), [coinbase subsidy calculation/table](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/consensus/src/processes/coinbase.rs), and [sompi limits](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/consensus/core/src/constants.rs): the pre-deflationary segment is before Crescendo at 1 BPS, so 50,000,000,000 sompi per block × 15,519,600 DAA units = 7,759,800,000 KAS. The deflationary segment starts before Crescendo and spans 94,645,400 seconds at 1 BPS, then continues at 10 BPS after activation; the 426-month subsidy table is applied with the code's per-block round-up on the 10-BPS portion. The deflationary subtotal is 20,616,442,445.420252 KAS, and the resulting current code-derived schedule totals 2,837,624,244,542,025,200 sompi (about 28.3762424454 billion KAS), assuming the current Mainnet profile, no premine and no additional issuance path. Since consensus rejects zero-value outputs, this gives a current-code theoretical ceiling N ≤ 2.8376×10^18 ≈ 2^61.30 and an idealized multi-target query estimate of approximately **2^97.35** if every issued sompi could be a distinct eligible target. This is the attacker's most favorable target-count assumption, not an expected UTXO count or a proven count of records for which valid attacker-controlled replacements can be constructed; fewer eligible targets increase the query estimate. This is a source-derived emission calculation, not a finalized D07 global-supply decision; D07 must freeze the emission schedule and minimum output before the bound becomes normative. The actual live and eligible target counts are unknown and must be measured; blockspace, fees and record constraints reduce them, but no public Qaspa network exists from which to obtain live counts.

### Emission arithmetic cross-check

The schedule sum was independently recomputed from the exact 426-entry SUBSIDY_BY_MONTH_TABLE and the CoinbaseManager rounding rule in the pinned source. The month length is **2,629,800 seconds** (365.25 days / 12), not 30 days. The deflationary phase starts at DAA 15,519,600; Crescendo activates at DAA 110,165,000, so the first 94,645,400 deflationary seconds use 1 BPS and the remainder uses 10 BPS.

| Component | Exact sompi | KAS |
|---|---:|---:|
| Pre-deflationary phase | 775,980,000,000,000,000 | 7,759,800,000.000000 |
| Deflationary phase before Crescendo | 1,803,779,049,239,713,200 | 18,037,790,492.397132 |
| Deflationary phase after Crescendo (10-BPS per-block div_ceil) | 257,865,195,302,312,000 | 2,578,651,953.023120 |
| **Total** | **2,837,624,244,542,025,200** | **28,376,242,445.420252** |

**Upstream parity check:** I independently fetched the same source paths from kaspanet/rusty-kaspa master 68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1. The 426-entry subsidy table and 2,629,800-second month constant are byte-for-byte identical. The Mainnet deflationary DAA start (15,519,600), pre-deflationary subsidy (50,000,000,000 sompi per block), 10-BPS profile and Crescendo activation (110,165,000) are also identical. Therefore this conditional supply/UTXO-count bound applies to the inspected Kaspa Mainnet schedule as well as Qaspa's inherited Mainnet schedule; it is not a Qaspa-specific monetary parameter difference.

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
where \(s_i\) is the source table entry. Sum \(R_i\) over all 426 entries and add the pre-deflationary amount. This reproduces the exact sompi total above. It also catches a two-sompi decimal transcription error that was corrected in the companion mining dossier.

**Multi-target oracle cost caveat:** the (2^{97.35}) figure counts ideal Grover oracle queries only. It assumes a coherent membership oracle for the set of up to (Nle2^{61.30}) existing 256-bit element digests. Materializing the maximum theoretical target set would require (32Napprox9.08	imes10^{19}) bytes (~90.8 exabytes) just for raw digests, before indexing or coherent-access overhead. The actual live/eligible target count is unknown and almost certainly far below the one-sompi supply ceiling. Without a practical QRAM/coherent lookup, a naive per-query scan of the target set changes the wall-clock/resource cost substantially. Therefore (2^{97.35}) is an attacker-favorable oracle-query bound, not a physical attack estimate; it must not be compared directly with ASIC hashes per second.

This is **not a practical attack demonstration**, a break of BLAKE2b, or evidence that a present-day attacker can steal funds. The demonstrated consequence at source level is a poisoned snapshot / divergent local UTXO view: a spend relying on a fabricated outpoint can be rejected by honest full-history peers. The inspected path does not establish theft from the canonical chain or a consensus-wide break. The query estimate is a generic bound for a specific fixed-header snapshot-import game and deserves independent cryptographic review before Qaspa claims PQ-secure UTXO state.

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

The outpoint and all UTXO metadata are therefore part of the element input. A candidate replacement record can vary its outpoint and script while retaining the same amount, DAA score and coinbase status as the original record.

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

Qaspa's block-header hash includes `header.utxo_commitment` as a header field. The PoW path also binds the field: `State::new` computes the pre-PoW hash from the header with timestamp and nonce zeroed, then the PoW hasher incorporates that pre-PoW hash, timestamp and nonce. A peer cannot simply substitute an arbitrary UTXO root for an already accepted header: doing so would require a collision/second-preimage in the header hash and would also have to preserve the separate pre-PoW hash context. The attack in this report does **not** alter the header or its PoW; it seeks a different imported UTXO record set with the same committed MuHash value. A quantum chosen-header collision against `BlockHash` and the pre-PoW hash is a separate attack game and is not claimed impossible or fully analyzed here.

Sources: [header hashing](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/consensus/core/src/hashing/header.rs), [PoW pre-hash construction](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/consensus/pow/src/lib.rs), and [PowHash input](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/crypto/hashes/src/pow_hashers.rs).

### 2.2 What the IBD importer verifies

The inspected import path is:

1. IBD requests the pruning-point UTXO set and consumes peer-provided chunks.
2. `append_imported_pruning_point_utxos` writes each chunk into the pruning-meta UTXO store and independently accumulates its MuHash.
3. `import_pruning_point_utxo_set` finalizes the accumulated MuHash and compares it with the authenticated pruning-point header's `utxo_commitment`.
4. After a match, the importer records the UTXO-set position, copies the pruning-meta set into the virtual UTXO set, and validates the pruning point's own transactions.
5. It then calculates/commits virtual state from that imported set.

The P2P conversion maps the received outpoint and UTXO-entry fields into native structures. In this import path, there is no separate replay/proof that each imported outpoint was created by a historically accepted transaction. The aggregate commitment is the snapshot-authentication boundary. This is a normal fast-IBD architecture trade-off, not by itself a bug; it means the accumulator's fixed-root opening security is security-critical.

**Additional source-level uniqueness / store-consistency finding (exact master `90cc0967`):** the IBD append path calls `pruning_meta_write.utxo_set.write_many(utxoset_chunk)` and then independently adds **every tuple** in that chunk to the MuHash accumulator. `DbUtxoSetStore::write_many` converts each tuple to the RocksDB key `(transaction_id, output_index)` and delegates to `CachedDbAccess::write_many`; that method iterates the tuples and issues a `put` for each key. `CachedDbAccess::insert_many` likewise inserts by key, so a repeated outpoint overwrites the earlier value in the materialized store, while every occurrence has already contributed a factor to the chunk MuHash. The same can happen across chunks. The later root comparison authenticates the accumulated supplied multiset; it does not recompute MuHash from the final key-value store after duplicate-key overwrites. Therefore, **if** a peer can supply a root-matching multiset containing duplicate outpoints, the imported DB view and authenticated accumulator can diverge. No such root-matching exploit has been reproduced, and this is not a bypass of the commitment by itself; it is a separate input-invariant that should be rejected explicitly before persistence. Tracked separately for a production-path fix and negative import regressions in [Qaspa issue #54](https://github.com/qaspa-org/qaspa/issues/54); it is intentionally not implemented in this documentation-only PR.

Relevant exact-source paths: [chunk persistence and per-tuple accumulation](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/consensus/src/consensus/mod.rs), [UTXO keying and write_many](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/consensus/src/model/stores/utxo_set.rs), [generic write_many](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/database/src/access.rs), and [cache insert_many](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/database/src/cache.rs).

**Upstream comparison:** the same MuHash UTXO import pattern is present in current `kaspanet/rusty-kaspa` master `68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1`. Its IBD flow still calls `sync_new_utxo_set` and `append_imported_pruning_point_utxos` with `write_many` plus per-tuple MuHash accumulation. Upstream also has a separate SMT-state import path, but it still imports/materializes the UTXO set through this MuHash path; the SMT import does not replace the UTXO store. This is an inherited IBD invariant, not a Qaspa-only divergence. The follow-up is tracked in [Qaspa issue #54](https://github.com/qaspa-org/qaspa/issues/54), which records the upstream comparison and asks for a coordinated, bounded-memory fix.

Sources:
- [IBD chunk consumption](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/protocol/flows/src/ibd/flow.rs)
- [Chunk persistence and multiset accumulation](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/consensus/src/consensus/mod.rs)
- [Aggregate root check, virtual-set copy and pruning-point transaction validation](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/consensus/src/pipeline/virtual_processor/processor.rs)
- [P2P UTXO record conversion](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/protocol/p2p/src/convert/tx.rs)
- [10-BPS emission schedule and rounded monthly subsidies](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/consensus/src/processes/coinbase.rs)
- [10-BPS DAA scaling and pre-deflationary subsidy](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/consensus/core/src/config/bps.rs)
- [Current Mainnet block-rate / deflationary parameters](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/consensus/core/src/config/params.rs)
- [Nonzero output consensus check](https://github.com/qaspa-org/qaspa/blob/90cc09675cacd4bd4ab76c443c513b3ca5028747/consensus/src/processes/transaction_validator/tx_validation_in_isolation.rs)

### 2.3 Candidate second-preimage construction

For one honest UTXO record (x), let (d=\operatorname{MuHashElementHash}(x)). A candidate record (x') with:

- a different, unique outpoint;
- the same amount, DAA score and coinbase flag;
- an attacker-controlled compact PQ ScriptPublicKey;
- and MuHashElementHash(x') = d

produces exactly the same 3,072-bit MuHash element as x. Replacing x with x' leaves the numerator/product and final 32-byte root unchanged.

The candidate fields are structurally available in the imported record format. The source audit confirms that the importer relies on the aggregate root rather than replaying the entire historical chain to prove the new outpoint's origin. A malicious peer could therefore present the original snapshot with one such record substituted and still pass the aggregate root comparison.

If a victim imports that snapshot, its local virtual UTXO set can contain an entry whose script the attacker controls. A later spend may be accepted by that poisoned local state. This is a **snapshot/state-poisoning attack against nodes relying on the malicious import path**; it is not, by itself, a way to make honest full-history nodes accept the fake output. Network isolation, peer selection, subsequent chain extension and user/RPC trust determine the practical impact.

No end-to-end exploit has been reproduced. The research claim is that the source-level import boundary makes this a relevant fixed-header security game, not that an exploit is currently feasible.

## 3. Generic quantum query estimate

For an ideal 256-bit hash and one fixed target, Grover second-preimage search takes approximately 2^128 oracle queries. If the attacker may match any of N distinct target element hashes, the ideal multi-target estimate is:

`Q(N) ≈ sqrt(2^256 / N) = 2^(128 - 0.5 log2(N))`

| Target UTXO hashes N | Idealized query exponent |
|---:|---:|
| 10^6 | 2^118.03 |
| 10^9 | 2^113.05 |
| 10^12 | 2^108.07 |
| 2.8376×10^18 (current Mainnet emission sum) | 2^97.35 |

The last row uses the current Mainnet emission schedule as a conditional supply-only ceiling; MAX_SOMPI is only a transaction cap, not a global supply cap. The consensus isolation validator rejects zero-value outputs, but does not impose a positive consensus dust floor in the inspected output-range check. The 11,523-sompi compact-output dust figure in the current PQ payment research must not be silently treated as a consensus minimum. If D07 later freezes a larger minimum output, the maximum target count and multi-target estimate improve accordingly.

The \(O(\sqrt{M})\) search basis is Grover's unstructured database search ([Grover 1996](https://arxiv.org/abs/quant-ph/9605043)); the \(N\)-target form above assumes the candidate predicate can coherently test membership in the target set. This is a query-complexity model only. It omits:
- fault-tolerant BLAKE2b circuit depth, gate count, logical/physical qubits and error correction;
- coherent membership lookup over the N target hashes;
- the cost of obtaining a trusted full target set;
- candidate-record constraints and implementation overhead;
- any additional network-isolation or PoW requirements.

It is not a forecast of a practical quantum computer or a measured attack time. It does show why “256-bit element hash” must not automatically be described as “128-bit PQ security” without accounting for the multi-target set size.

## 4. Additional collision games and post-discrete-log analysis

The original Bellare–Micciancio construction relies on discrete-log hardness for its formal multiset collision-resistance argument. In [*A New Paradigm for Collision-Free Hashing* (1997)](https://cseweb.ucsd.edu/~mihir/papers/inchash.pdf), §2.4/Appendix B define the abstract group balance problem and relate its hardness to discrete logarithms; Appendix C then considers a particular fixed-message attack path which becomes a modular subset-sum target equation after taking discrete logs. The authors say it is not clear how to find collisions by that route and explicitly caution that this does **not** prove collisions are harder than discrete-log computation. The paper's proof treats the element map as an ideal random oracle into the group. Qaspa instead maps a 256-bit BLAKE2b digest through ChaCha20 into a 3,072-bit integer; this is a deterministic 256-bit-seed image, not a uniform random group element. The exact relationship between that concrete map and the paper's ideal-oracle argument needs separate review. Qaspa's source names the modulus as prime; independent Kaspa Go MuHash and Bitcoin Core implementations describe the same constant as the largest 3,072-bit safe prime ([kaspanet/go-muhash](https://github.com/kaspanet/go-muhash/blob/main/muhash.go), [Bitcoin Core](https://github.com/bitcoin/bitcoin/blob/master/src/crypto/muhash.cpp)). A safe prime \(p=2r+1\) makes \(\mathbb{F}_p^*\) cyclic of order \(p-1=2r\), which is the group structure assumed by the discrete-log mapping. This is strong implementation provenance, but this audit did not find a machine-checkable primality certificate for \(p\) and \(r\); independent arithmetic certification remains an assurance item.

A new result is directly relevant to the **abstract balance subproblem** in that proof. Chukhin, Kulikov, Levitskii and Mihajlin (7 August 2026) give an O*(3^(2n/7)) quantum algorithm for **Pigeonhole Modular Equal Subset Sum**: given n positive integers and modulus q <= 2^n - 1, find two distinct subsets with equal sum modulo q. This is equivalent to finding a nonzero ternary relation with coefficients in {-1, 0, 1} modulo q, exactly the algebraic form of equal products of two disjoint subsets after taking discrete logarithms. The paper's construction assumes coherent read-write quantum random-access memory (QRAQM), with polylogarithmic coherent lookup to stored list entries. This memory model is a major implementation assumption, not a costed physical QRAM architecture.

**Group-order qualification:** the original Kaspa Go MuHash source and Bitcoin's independent MuHash implementation both describe p = 2^3072 - 1,103,717 as the largest 3,072-bit safe prime. An independent arbitrary-precision probable-prime check of p and (p−1)/2 also returned prime for both. This is strong corroboration, but this research pass did not generate or verify a formal primality certificate. Under the source's safe-prime premise, the multiplicative group modulo p is cyclic of order q = p − 1, and q is below 2^3072, so the theorem's numeric condition q ≤ 2^n − 1 holds at n = 3072. The theorem application remains conditional on the safe-prime claim until a certificate or equivalent formal verification is included. This choice of n also presumes at least 3,072 independently variable record-pair positions. The theorem then gives a worst-case algorithmic upper bound of \(O^*(3^{2\cdot3072/7})=O^*(2^{1391.14})\) for that abstract modular equal-subset-sum instance, after the discrete logarithms have been obtained. This is an asymptotic gate-operation bound in the paper's standard circuit model augmented with coherent read-write QRAQM, where coherent access to a list entry is assumed polylogarithmic in list size; it is not a physical fault-tolerant resource estimate. This is **not yet a direct attack bound for Qaspa's fixed-snapshot game**: the 2026 theorem finds two arbitrary equal-sum subsets, whereas the snapshot attack needs a collision between the actual selected-chain UTXO set and a forged alternative. A reduction must show how to force one side to equal that fixed actual state while preserving valid record encodings and unique outpoints. The theorem also does not include the Shor cost of computing those logs or provide a physical quantum resource estimate.

This is strong evidence against the simplistic claim that “Shor immediately forges MuHash”. The 2026 result gives a quantum algorithm for the abstract balance subproblem after DLP becomes easy, but it is not a demonstrated collision route for Qaspa's accepted UTXO state: a balance relation among abstract group elements does not automatically provide valid alternative outpoints/records, unique live entries, or an opening whose one side is the actual selected-chain state. The more direct 256-bit per-element second-preimage path described in §2–3 remains a separate attack game.

Sources:
- Bellare–Micciancio, *A New Paradigm for Collision-Free Hashing: Incrementality at Reduced Cost* (1997), especially Appendix C: [paper PDF](https://cseweb.ucsd.edu/~mihir/papers/inchash.pdf).
- Chukhin et al., *Improved Quantum Algorithms for Subset Sum and k-SUM* (7 August 2026): [arXiv paper](https://arxiv.org/abs/2608.07309), especially §2.3 and §4 / Theorem 4.2.

### 4.1 Comparison with the current hash-queue proposal

The hash-queue author note suggests BLAKE2b-384 for record/link hashes and a BLAKE2b-256 outer root over the queue head, length and tail. Under the same idealized multi-target model:

- A 384-bit record/link hash has a fixed-target second-preimage scale near 2^192 and an unconstrained arbitrary-collision scale near 2^128. A valid queue-history collision still has to satisfy the proposal's canonical event/order constraints.
- With at most 2N+2 queue records under the proposal's claimed bound, a fixed-target multi-target estimate is roughly 2^192 / sqrt(2N+2). Even at the current Mainnet emission-sum bound N <= 2.8376×10^18, that is about 2^160.8 queries.
- The 256-bit outer root still has a generic fixed-target quantum second-preimage scale around 2^128. If the attacker can choose both valid queue states before the header commitment is fixed, the generic arbitrary-collision scale is instead around 2^85.3; whether that chosen-state game is feasible under the queue's canonical history rules is an unresolved proof obligation.

Thus the hash queue may avoid MuHash's specific 256-bit *per-record* multi-target ceiling; in this simplified model its outer 256-bit root becomes the tighter generic bound. This is a potentially meaningful cryptographic advantage, not an approval. The queue's event-history semantics, canonical ordering, 2N+2 bound, snapshot completeness, activation bridge, atomic journal/reorg recovery and independent reduction remain unproven. Its root is history-dependent rather than a pure set commitment, which changes the validation and migration problem.

### 4.2 Chosen-record collision game

There is a second, distinct game that must not be conflated with fixed-target second-preimage search. If an attacker can choose **both** record encodings before the accepted header is fixed, generic quantum collision search against an ideal 256-bit hash has a query scale around \(2^{256/3}\approx2^{85.3}\) (BHT-style collision search), rather than Grover's fixed-target \(2^{128}\). That is only a generic hash bound: the actual Qaspa game must require one side to be a genuinely created, spendable transaction output, preserve the victim's exact script/amount/DAA/coinbase fields as applicable, use unique outpoints, and then substitute the other side in a malicious snapshot. The transaction-ID and valid-output constraints may materially change the search domain and cost. No such valid-record collision or end-to-end snapshot exploit has been demonstrated. The independent review must analyze this chosen-record game alongside the multi-target second-preimage game. The generic query bound is from Brassard, Høyer and Tapp, [*Quantum Algorithm for the Collision Problem* (1997)](https://arxiv.org/abs/quant-ph/9705002). The distinction between the classical table and quantum workspace is also explicit in [Aaronson's query/space discussion](https://www.scottaaronson.com/papers/open.pdf). At its optimal parameter, BHT stores a **classical table** of \(R^{1/3}\) input/output pairs, where \(R\) is the hash output range size, and then runs Grover search; for a 256-bit hash, \(R=2^{256}\) and the table is on the order of \(2^{85.3}\) classical entries. The table itself is **not** 2^85.3 qubits: Aaronson's summary of BHT gives \(O(R^{1/3})\) bits of classical memory and \(O(\log R)\) qubits. However, the Grover predicate must test membership against that table in superposition. Efficient gate-time realization therefore needs QRAM or an equivalent coherent lookup; a naive reversible scan would add \(O(R^{1/3})\) work per Grover iteration. The BHT paper gives a space-time trade-off: reducing table size increases query/time work. The \(2^{85.3}\) figure is a query bound, not a physical runtime estimate, and does not price a reversible valid-transaction generator, memory-access circuitry, or fault-tolerant implementation.

### 4.3 The missing reduction: an equal-subset relation is not yet a fixed-state opening

The 2026 theorem is a genuine worst-case algorithm for its stated *list problem*, but the reduction to a Qaspa fixed-header snapshot opening must be made explicit. The theorem receives a list of \(n\) exponent values and returns two distinct subsets \(S_1,S_2\) with equal sum modulo \(q\). In the MuHash group this gives an equal-product relation among the corresponding group elements. It does **not**, by itself, prove that an arbitrary already-committed full UTXO set has a different valid opening.

A candidate embedding would need to construct \(n=3072\) independently variable record pairs \((b_i,c_i)\), and define
\[
a_i=\log_g(\operatorname{Elem}(c_i))-
    \log_g(\operatorname{Elem}(b_i))\pmod{q},
\qquad q=p-1.
\]
The theorem's relation \(\sum_{i\in S_1}a_i=\sum_{i\in S_2}a_i\pmod q\) would then imply
\[
\prod_{i\in S_1}\frac{\operatorname{Elem}(c_i)}{\operatorname{Elem}(b_i)}
=
\prod_{i\in S_2}\frac{\operatorname{Elem}(c_i)}{\operatorname{Elem}(b_i)}.
\]
A full-state opening could be formed by making the committed state contain \(b_i\) for \(i\in S_1\) and \(c_i\) for \(i\in S_2\), then swapping those choices in the alternative snapshot, while leaving the common complement unchanged. This is a *possible reduction shape*, not a completed attack.

It has several load-bearing constraints that the abstract theorem does not solve:

1. Each pair must have compatible amount, DAA score and coinbase flag; both encodings must have valid, distinct outpoints and canonical record serialization. If script class/version restrictions apply, they must also be met.
2. The actual member selected for the committed state must be a genuinely accepted selected-chain output. The alternate member must be a structurally valid record that the snapshot importer can ingest, while remaining absent from the actual accepted chain.
3. The sign/side assignment is determined by the equal-subset solution. An attacker cannot simply assume that arbitrary pre-existing victim UTXOs all land on the side that is removed. In particular, replacing victim-owned actual outputs with attacker-controlled alternatives requires a reduction that places those victim records on the appropriate side; the theorem gives no such ownership- or side-constrained guarantee.
4. If the attacker can arrange both sides entirely from attacker-controlled outputs before the header is fixed, the result may establish a chosen-state collision or poisoned snapshot, but it does not demonstrate theft from victim-owned UTXOs.
5. The complete alternative must preserve outpoint uniqueness, database key semantics, aggregate accumulation, and the exact accepted header commitment. A relation over group elements alone is insufficient.

The upstream Go MuHash and Bitcoin implementations identify the modulus as a 3,072-bit safe prime; an independent probable-prime check also passed for \(p=2^{3072}-1{,}103{,}717\) and \((p-1)/2\). No formal primality certificate was generated in this pass. Under that safe-prime premise, the multiplicative group order is \(q=p-1=2^{3072}-1{,}103{,}718 < 2^{3072}-1\), so the theorem's numeric condition is met with \(n=3072\). Here \(n\) is the **number of exponent/ratio entries**, not merely the bit length of the modulus. Thus the \(O^*(3^{2n/7})=O^*(2^{1391.14})\) theorem bound is conditional on supplying 3,072 such entries and the paper's standard circuit model augmented with coherent read-write QRAQM. The paper assumes polylogarithmic-time coherent access to stored list/dictionary entries; it does not price a physical QRAM, reversible Qaspa record-pair generator, Shor discrete-log stage, or fault-tolerant resource costs. Its 7-SUM construction uses a list size \(M=3^{\lceil n/7\rceil}\); at \(n=3072\), this is \(3^{439}\approx2^{695.8}\) coherently addressable entries. That is an enormous abstract QRAQM capacity requirement, not a practical memory estimate.

**Disposition:** retain the 2026 result as an important attack on the *abstract modular balance subproblem*. Do not call \(2^{1391.14}\) a Qaspa attack cost or a lower bound on MuHash security. The fixed-state record-pair embedding, especially its selected-chain and victim-ownership constraints, remains unproven and must be independently reviewed.

## 5. What this changes — and what it does not

### Changes

- The post-Shor analysis must include both the modular equal-subset-sum balance problem and the per-element hash second-preimage game.
- The element hash's 256-bit output, public domain separation, deterministic ChaCha20 expansion and multi-target set size must be part of the D19 security claim.
- D07's total supply and minimum nonzero output are cryptographic parameters because they bound N.
- Snapshot import's lack of per-record historical provenance makes the fixed-header opening game the correct assurance target.

### Does not change

- It does not demonstrate a practical theft or network-wide consensus break.
- It does not justify saying Shor directly solves MuHash.
- It does not automatically select hash queue, SMT, Utreexo, LtHash or dual commitment.
- It does not justify changing the current MVP or adding a new consensus feature without an independent security review.

## 6. Required next evidence

1. **Independent cryptographer review:** reproduce the exact fixed-header snapshot-opening game, validate the candidate second-preimage construction and assess whether any source-level checks constrain candidate records more than the current path indicates.
2. **Concrete target-count bound:** finalize D07 supply, prove the minimum consensus output amount, and calculate a conservative maximum N. Keep relay dust policy separate from consensus validity.
3. **Quantum resource review:** estimate fault-tolerant BLAKE2b-256 second-preimage search, multi-target coherent lookup and the 3,072-bit finite-field DLP / modular-subset-sum route. Report gates, depth, qubits, memory model and parallelism, not only query exponents.
4. **Chosen-record collision game:** analyze generic quantum collision search and prove whether an attacker can make one colliding record a valid accepted output while the other is a syntactically valid but historically nonexistent/obsolete snapshot record. Include transaction-ID grinding, output/script constraints, outpoint uniqueness and the selected-chain acceptance game.
5. **Import qualification:** add adversarial tests for duplicate outpoints, arbitrary/nonexistent outpoints, inconsistent UTXO metadata, malformed chunks, interrupted import, retry/cleanup and exact persisted-store-vs-accumulator agreement. These tests should reject invalid import state where possible, but must not be presented as a substitute for accumulator security.
6. **Apples-to-apples alternatives:** compare MuHash, hash queue, SMT and any dual construction under the same fixed-header opening and chosen-record collision games, target count, IBD/reorg/crash model and 256/384-bit hash assumptions.
7. **Header/PoW identity game:** separately analyze quantum chosen-header collisions across `BlockHash` and the timestamp/nonce-zeroed pre-PoW hash. A collision in the full header ID alone does not automatically preserve the PoW input; document the exact dual-hash/PoW game before making a block-identity security claim.
8. **Public claim:** until steps 1–7 have an independent disposition, retain a bounded statement: PQ payment authorization is a candidate; the inherited UTXO state commitment has an unresolved quantum assurance boundary. Do not claim full-L1 PQ.

**Current recommendation:** retain MuHash as the implementation baseline for now, but do not treat its 3,072-bit field size as a 3,072-bit post-quantum security claim. The next decision is a D19 assurance decision, not an immediate accumulator replacement.

# RQ-01 — quantum-resilient UTXO commitments and Kaspa BlockDAG state security

> **Historical snapshot (8 Dec 2026):** Historical first security study. Use the later [primary-source assurance audit](PQ_CRITICAL_ASSURANCE_SOURCE_AUDIT_2026-12-07.md) and [decision evidence](UTXO_COMMITMENT_DECISION_EVIDENCE_2026-12-07.md) for current threat-model wording.


**Research snapshot:** 7 December 2026. **Class:** Critical *if* the product promises PQ protection of state-commitment verification/pruned bootstrap. **Owner of any eventual consensus decision:** C+N and product owner, under D19/P0-15/R21. **Not a new feature/CI requirement for current Core #33, Mining #34, Services #35 or Wallet #37.** Read with [overall MVP impact](MVP_DECISION_IMPACT_AND_HANDOFFS_2026-12-07.md), [first technical comparison](KASPA_PQ_ARCHITECTURE_COMPARISON_2026-12-07.md) and [second-pass trade-offs](KASPA_PQ_DEEP_TRADEOFFS_2026-12-07.md).

**Additional focused engineering spike (7 December, no selection):** [measured hash queue vs naive SMT256 vs bucketed/cached Merkle, test-only snapshot/rollback and minimal 6-coin/2-spend consensus-root divergence](UTXO_COMMITMENT_THREE_WAY_SPIKES_2026-12-07.md). The queue's history-dependent root persists after returning to an empty live set; cached bucket hashes shrink the naïve hash-call gap but still hash substantially more bytes in the toy. These results **do not** prove actual Kaspa/Qaspa RocksDB cost, selected-parent correctness, cryptographic security or 10-BPS throughput. They refine RQ-01/R21 only.

**Decision status:** OPEN. This is an engineering/security research document with alternatives and falsifiable tests, not a consensus spec, cryptographic proof, external audit, selected accumulator, mainnet date or commitment to change Genesis. Preserve the accepted Stage B transparent PQ payment and Stage A unchanged-B wallet-only invoice scopes.

## A. Current concrete implementation and precise attack surface

1. The Qaspa current Core/Sync basis still imports `kaspa_muhash::MuHash` at `consensus/src/pipeline/virtual_processor/processor.rs` and `consensus/core/src/muhash.rs` (source **`qaspa-org/qaspa`, `mvp/core`**, latest checked 7 Dec). [Exact Qaspa source adapter](https://github.com/qaspa-org/qaspa/blob/mvp/core/consensus/core/src/muhash.rs) and [arithmetic implementation](https://github.com/qaspa-org/qaspa/blob/mvp/core/crypto/muhash/src/lib.rs).
2. The upstream [Kaspa MuHash implementation](https://github.com/kaspanet/rusty-kaspa/blob/68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1/crypto/muhash/src/lib.rs) uses numerator/denominator in a 3072-bit multiplicative domain, maps a domain-tagged hashed UTXO record to an element, and finalizes an arithmetic state into a 32-byte digest. Add/remove are commutative and support the same-set root independent of order. **That algebraic assumption deserves separate PQ analysis**; ML-DSA signatures do not protect it.
3. The [pruning import](https://github.com/kaspanet/rusty-kaspa/blob/68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1/consensus/src/pipeline/virtual_processor/processor.rs) computes `imported_utxo_multiset.finalize()` and compares it with the **already accepted** pruning-point header's `utxo_commitment`, rejecting on `ImportedMultisetHashMismatch`. This is the precise place a state-opening attack matters. A proposer must still construct a different validly encoded UTXO state that satisfies the root and existing non-root checks; **Shor-style discrete-log weakness does not by itself demonstrate a current exploit of that complete pipeline**.
4. A node replaying authenticated full transaction history has different inputs/validation than a new pruned node accepting peer-supplied state. **Do not conflate** a compromised snapshot digest with a bypass of signatures and value conservation for a node that independently validates every spend. Also consider whether a malicious snapshot can subsequently enable false transactions, which components trust that state, and how accepted/pruning headers are authenticated.
5. Qaspa's **fresh public Genesis** removes the historical Kaspa problem of retaining *previously published* MuHash roots across activation, but does not eliminate the need to choose one authenticated state meaning before irreversible release. Reusing a 32-byte `Header.utxo_commitment` field with new semantics is still a consensus change requiring exact signed/hashed header and persisted state rules.
6. A security claim should distinguish: **PQ fund authorization** (FIPS 204 signature plus output binding), **PQ state snapshot authentication**, **hash/PoW work assumptions**, **RPC/source trust**, **DAG reorganization safety** and **wallet funds recoverability**. A single “quantum-proof blockchain” label hides different attack games.

**No published practical attack has been reproduced by this review.** Prior discussion among Kaspa researchers treats the threat seriously but disagrees about urgency and whether one old MuHash-authenticated root suffices to forge an accepted chain. [Independent Kaspa community report of this disagreement](https://kaspa.news/articles/change-the-locks-what-the-nsas-post-quantum-warning-means-for-kas-and-the-vault-michael-sutton-built-in-one-night), [Kaspa adversarial IBD issue #1100](https://github.com/kaspanet/rusty-kaspa/issues/1100). For any owner decision, request a defensible threat property rather than rhetorical “broken” or “safe” claims.

## B. Quantum-security questions: use the correct games

| Game | The adversary gets | What winning means | Verification requirement |
|---|---|---|---|
| **Fixed accepted-root snapshot forgery** | A specific authentic header commitment and the ability to supply a different UTXO opening | Two different accepted live UTXO maps open to the **same fixed root**, and importer accepts the attacker's map | Canonical records, duplicate/outpoint checks, full commitment recomputation; independent accepted header anchor |
| **Arbitrary two-set collision** | Can choose both UTXO sets, perhaps before commitment is published | Different sets result in the same commitment under selected hash/arithmetic model | Attack game differs from a fixed target and from money authorization |
| **Many valid target roots** | Multiple authenticated historical headers (possibly numerous targets) | Find a replacement opening for any one target | Multi-target quantum search and cost of validating many candidates |
| **History/determinism failure** | Controls delivery/reorg order; honest nodes follow documented consensus rules | Two honest nodes evaluating the **same** allowed DAG history derive different roots | Precise selected-parent/merge-set accepted order and deterministic state transition |
| **Pruned import and availability** | Controls untrusted peer batches, can go offline/withhold/corrupt/mix fragments | Node falsely marks complete/trustworthy state or permanently stalls/corrupts persistent state | Exact batch authentication, bounds, completeness and retry semantics |
| **Change-of-era rollback** | Can serve old roots, snapshots, old binaries or manipulate mixed versions | Old weak state is treated as adequate for a newer PQ guarantee | Explicit activation/Genesis and no downgrade, accepted-root trust model |

Large quantum speedups for certain group problems threaten MuHash's algebraic security argument; they do not automatically give an *efficient complete collision construction* for a 3072-bit multiset under actual valid UTXO constraints. The 32-byte final hash is a further target-preimage/collision layer; security of the composition must be separately argued. A preimage fixed target and an arbitrary quantum collision have different asymptotic query complexities. Any reviewer must specify the intended quantum oracle and whether adversary controls elements, target digest, number of roots and honest-funds balances.

## C. Primary Kaspa hash-queue design: exactly what it proposes

**Source:** [Ori Newman, `utxo-commitment.md` (6 December)](https://gist.github.com/someone235/cdaec4cd48a3447621f0e70f77769bd0). The author describes it as a proposal; public media mention positive preliminary benchmarks, **not** an independently reviewed consensus implementation or proven deployment. A novel construction deserves an independent crypto+consensus reviewer even if its simple queue invariant is correct.

- Each UTXO record has one **canonical** hashed identifier `x = H(record)`, including outpoint and full UTXO entry.
- Appending a creation emits `+x`; spending emits `-x`. A spend also processes **up to six oldest queue events**: remove spent/stale entries or rotate a still-live creation to the back. A fast lookup of current live outpoints is assumed when deciding whether to rotate.
- A chain link hash is updated at both ends. Proposed root: `Hroot(root_tag || head || u64be(queue_length) || tail)` with distinct record, link, initialization, root domains.
- Claimed size invariant **`queue_length <= 2*N + 2`** where N is the number of live UTXOs. An intuition proof counts removed/obsolete entries cleaned at a rate of up to six per spend; this is a deterministic memory bound, **not** a cryptographic security argument.
- For each new block, start from its **selected parent's queue**, apply **net removals then net additions in sorted outpoint order**. Equal live sets reached by different histories may have **different** roots. This makes the root *history-dependent* rather than a canonical fingerprint of the current set alone.
- Proposed full snapshot verification: an already accepted header root authenticates `(head, length, tail)`; peer supplies newest-first bounded batches, each connected via a chain-link endpoint to the previously verified suffix, with full UTXO record bodies and unique-live-record checks. A bad batch is rejected early; a successful *prefix* is not a completed state opening.
- Requires **virtual and pruning-point queue views** plus atomic append/reorg rollback journals bound to the existing UTXO diff, not just a swap of the MuHash function.
- Original note discusses alternative parallelization, including paged hash chains. **Some optimizations change the consensus root format**. They are future distinct choices, not free performance flags.

**Space illustration with no invented benchmark:** assuming a packed one-byte sign + 48-byte digest, each event needs **at least 49 bytes**, excluding outpoint index, DB entry/prefix, length framing, rollback journal and full record. For N=1,000,000, bound `2,000,002*49 ≈ 98 MB` per queue, or **≈196 MB for two queues**. This is an *upper bound of bare event data*, not actual live RAM, disk, cache or network. Importing full record bodies is O(N), not an O(1) proof. A 256-bit outer digest and optional 384-bit inner BLAKE2b hashes require analysis of the **fixed accepted-root** and **internal collision** games separately. Do not claim a BLAKE3 XOF output of 48 bytes creates a 384-bit chaining value.

## D. Independent sanity check (toy model only)

**Reproduced with an executable [standard-library Python model](fixtures/hash_queue_model.py)** (seed `20261207`, Python 3, 100,000 mutations): **55,126 creations**, **44,874 spends**, **10,252 live UTXOs**, **13,506 queued events** at completion, **101 fully reconstructed checkpoints**. Observed maximum `queue_len/(2*N+2)` across all mutations **0.697531**. **1,223,959 SHA-384 link calls including full rehashes during checkpoint verification**; this is *not* the incremental queue algorithm's standalone hash cost, nor a real throughput benchmark. A separate two-creation-order fixture produced different roots for the same final set, as expected. This was run against exactly the stored script, and the earlier unsourced sample counts in this report are superseded by these reproducible results.

**Limits:** this independent toy did not reproduce Kaspa's exact canonical encoding, BLAKE2b tags, selected-parent/merge-set order, network, actual DB, adversarial quantum attacks, crash/power loss or finality. This is **NOT** a cryptographic audit, performance comparison or real-node E2E; include this only as a sanity fixture hypothesis to reproduce later in proper Rust tests.

## E. Do not select an accumulator without comparing competing contracts

| Option | Semantic property | Primary engineering benefits | Main trade-offs and rework hazards | Best matching use case |
|---|---|---|---|---|
| **M0: retain MuHash with explicitly narrow PQ claim** | Fast order-independent algebraic UTXO set fingerprint | No consensus/database rewrite, retains mature Kaspa semantics | No full PQ-state authentication claim until independent analysis supports it; new full-PQ claim requires later migration | Honest narrower MVP only with owner acceptance |
| **M1: Kaspa event hash queue** | Hash-only, history-dependent root, stream opening | Bounded per-spend link updates, no tree path rebuild on ordinary spends, fast early rejection of bad batches | Two persistent queues and rollback, root depends on transition order, no arbitrary short membership proof, consensus reorg complexity | Low-cost authenticated **complete-state import** when full node already maintains UTXO set |
| **M2: sparse Merkle map keyed by canonical outpoint** | Root determined only by current UTXO map, membership/nonmembership proofs | Easier set-canonical root, directly useful to proofs/light clients | 256-bit trie path and many DB operations unless compressed/cache/versioned; GC/reorg snapshots complex | Strong authenticated queries and proof-rich consumers |
| **M3: fixed partitioned/bucketed canonical Merkle forest/tree** | Canonical root over deterministic fixed-shard mapping | Parallel bucket updates and pruning-appropriate chunked snapshots | Hot-shard skew, multiple affected partitions, root metadata/versioning, deterministic bucket layout | Multi-core throughput with bounded proof/shard query needs |
| **M4: Utreexo-style hash forest** | Compact roots + provided membership proofs, prover/verifier split | Cheap state for verifier nodes with willing prover peers | Witness availability/refresh, reorg proof invalidation, address discovery and per-spend data, extra protocol complexity; not a drop-in MuHash root | Separately approved compact-state/light-node project, not B by default |
| **M5: two roots (MuHash + selected PQ scheme)** | Defense in depth if **both** roots independently checked | Transition and diagnostics | Pays for two schemes; old weak root must not authorize new state by itself; activation/header fields are hard | Special migration or debugging, not default fresh Genesis |
| **M6: LtHash-style lattice incremental hash** | Commutative incremental set, no tree | Potential low per-update latency | [LtHash16 cryptanalysis, 2026/2083](https://eprint.iacr.org/2026/2083) shows much weaker specific parameters; proof, implementation and parameter review nontrivial | Research-only until a reviewed parameter scheme |
| **M7: sorted-current-set full hash** | Unambiguous independent reference oracle | Very simple and useful in tests | Rebuild O(N) per update, unrealistic at sustained 10 BPS for large sets | Oracle/testing, not production |

**Caution on KZG/Verkle:** signing a KZG-based polynomial commitment root with ML-DSA does **not** turn its underlying discrete-log proof opening quantum-safe. [Post-quantum polynomial-commitment review](https://www.mdpi.com/2410-387x/10/2/27), [a Rust crate that explicitly warns about this limit](https://docs.rs/verkle_pq/latest/verkle_pq/). [Utreexo](https://utreexo.net/) is a hash-based forest with an explicit prover/compact-verifier distinction; its extra proof maintenance responsibilities must not be erased in comparisons.

**Relative engineering cost:** see the earlier comparison for **rough LOC alternatives**. Hash queue, compressed Merkle and partitioned Merkle each require **thousands** of handwritten production/testing LOC and separate crypto/reorg review, not a safe weekend opcode replacement. A naive sorted reference oracle can be small (hundreds of lines) and may be used for differential tests **without** selecting production design. Do not sum the LOC for mutually exclusive options.

## F. Source and state layers that must be mapped before a code patch

| Layer | Current upstream/Qaspa source starting point | What to inspect and freeze |
|---|---|---|
| Header commitment | `consensus/core/src/header.rs`, `consensus/core/src/hashing/header.rs`, `consensus/core/src/muhash.rs` | Exactly which 32-byte root is hashed into which header, selected-parent rules, empty/genesis root |
| Multiset arithmetic | `crypto/muhash/src/lib.rs` and `u3072` | Serialization, input element domain, cost, root finalization and independent security assumptions |
| Virtual UTXO updates | `consensus/src/pipeline/virtual_processor/{processor,utxo_validation}.rs` | Contextual accepted order, skip flags, selected-parent view, net diff application |
| Pruning/IBD | `consensus/src/pipeline/virtual_processor/processor.rs` import and pruning metadata/stores | Accepted header trust, full state opening, batch resume, byte and count limits, imported-root mismatch handling |
| DAG reward paths | `consensus/src/processes/coinbase.rs`, P2-07/08 and Mining #34 tests | Blue/red/merge-set accepted UTXOs and maturity, accepted-vs-observed, zero net delta and reorg |
| Storage atomicity | Existing native consensus RocksDB/manager store adapters | Root/queue/UTXO diff **one atomic durability unit**, crash after every step, no journal overcount |
| Wallet/S status | W's trusted node/scan coverage and S's accepted-only index | Source provenance and public **history coverage**, not a second PQ accumulator implementation |

The **exact selected #29 source** may change these paths and constants; re-read live heads and actual current contracts before implementation. Keep the existing C/N ownership. Do not build a generic accumulator provider interface until a concrete selected option demands a narrow boundary.

## G. Required comparisons and adversarial tests (without turning R&D into a CI gate)

1. **Pure state model / independent oracle:** generate canonical accepted creations/spends and compare live UTXO map and total value to a separate sorted-key reference. Never use the accumulator's own reconstructed answer as the only expected oracle.
2. **History equivalence:** identical *accepted history* must give same hash on independent implementations; equal final UTXO map with different valid histories **must** give same hash for M2/M3 and **may** differ for M1. Tests must distinguish properties rather than labeling M1 wrong by design.
3. **DAG selected parent:** branch A/B fork; winning selected parent changes; mergeset accepted transactions; red/blue rewards; invalid conflicting spends; reorg rollback and forward replay; alternate root from parent. Exercise reference source with real consensus selected ordering, not a generic linear Bitcoin-like chain alone.
4. **Crash boundaries:** appended tail before/after durable queue, spent marker before/after UTXO deletion, head popped before tail persisted, parent rollback journal retained/compacted, process restart and lost flush acknowledgement. Simulate storage interruptions in disposable profiles.
5. **Snapshot adversary:** bad root tuple, altered hash link, truncated newest-first batch, valid suffix with missing older prefix, out-of-order batch, duplicate UTXO, stale/duplicate `+`/`-` marker, malformed amount/script, forged previously accepted header, wrong chain/profile, untrusted endpoint failover and state-complete false positive.
6. **Pruning/IBD:** import at Genesis and later pruning point; authenticated/approved header, record bodies, inability to retrieve old payload from pruned peer, archive fallback and explicit incomplete status. Header chain acceptance is a separate prerequisite.
7. **Performance:** compare at 10k, 100k and 1m live coins, at simulated and real sustained 10 BPS, honest random/oldest/newest/bursty spending, per-block 0/1/2/6-input shapes, cold storage, multi-core, p50/p99, RSS, disk amplification, DB operations, reorg depth 1/100/1000, time to full rebuild, per-proof/record bytes.
8. **Crypto:** write an independently reviewed game for fixed-root snapshot forgery, hash collisions/second preimages, chosen keys/records and multi-target quantum search. Prove or explicitly state unproven assumptions. Code correctness does not establish security.
9. **API trust:** a correct-looking header or Chain ID from a connected RPC cannot authenticate its own history. Specify configured trusted root/source and source coverage. S/Wallet should not claim “trustless verified UTXO” unless they implement proofs.
10. **Release qualification impact:** before public Genesis record chosen root scheme and crypto target, exact header/consensus bytes, test seeds/hardware, reviewers, rollback/recovery and migration. Any change after accepted public funds needs a separate consensus activation, not first A's wallet-only update.

### Evidence grading

- **Defined:** candidate, threat game, assumptions and test oracle written down.
- **Modeled:** independent small/large toy differential tests executed with code/seeds and results.
- **Implemented:** exact real node/DB/consensus candidate branch and deterministic root vectors exist.
- **Qualified:** real multi-node reorg/pruned import, crash recovery and measured operating envelope passed at immutable SHAs with no skipped gates.
- **Reviewed:** independent cryptographic and consensus-security review actually conducted; unresolved critique recorded.
- **Public/approved:** owner explicitly selects claim/algorithm/parameters and authorizes a release following existing G0–G9.

A published gist or positive benchmark is at most **Defined/Modeled**. A toy 100k-op exercise is **Modeled only**. Do not upgrade a stage because CI is green for a different package or another agent said "no high bugs."

## H. Decision plan and safe parallelism

- **Immediately:** C continues current `PQ_PAYMENT_V1.md` signature/output/strict-PQ validation, Wallet #37 W1/W2 continues saved keys and restore, Mining #34 continues H3/bridge/reorg, Services #35 continues exact accepted monetary views. **No accumulator research gate for those independent tasks.**
- **Small research task (separate from production PR code):** C/N produce an exact source-to-header/IBD map, explicit games, a deterministic reference event generator and a measured queue-vs-canonical-Merkle comparison. This can live in a bounded research PR/fixture but must not be merged as consensus semantics without owner review.
- **Before public B release or full-state PQ marketing:** owner chooses (a) reviewed new root with launch evidence, or (b) a **truthfully limited PQ authorization claim** with explicitly accepted state threat; the latter does not magically remove the inherited security risk. This is a public-safety/release decision, not a standing prohibition on refactoring code.
- **If hash queue chosen:** freeze exact event bytes, header root bytes, selected-parent update order, two queue state views, rollback and snapshot protocol. Avoid adding optional page hashes until baseline correctness and security are proven. Map any new consumer effects into N, not W or S.
- **If Merkle chosen:** freeze key ordering and leaf/internal domains, deterministic node versioning, reorg-persistent storage, proof/serialization limits and pruning bootstrap. Prover/distribution responsibilities belong to separate approved scope if light clients are not B requirements.

## I. Open questions that still require human cryptography/consensus research

1. Can a fixed-root adversary exploit the multiplicative MuHash commitment under realistic quantum discrete-log capabilities **given valid UTXO encoding and 256-bit final hash**, and what exact work factor results?
2. Is an *entirely new* Qaspa full-PQ-state commitment necessary before public Genesis for the intended product/security statement, or can the claim be explicitly narrower without misleading operators?
3. For the hash queue, can the fixed-root security of 256-bit outer and 384-bit inner hashes be formally reduced to acceptable quantum assumptions **under adaptive chosen event sequences**? What does 384-bit inner output actually buy given tags, implementation and hash state width?
4. Does queue cleanup remain bounded under all valid BlockDAG net-spend/creation sequences, including no-spend reward bursts, red/blue accepted reward branching and deep selected-parent switch?
5. Can a pruned node reconstruct both queue views and rollback journals from *only* available authenticated state with O(N) opening, and what must be retained past pruning?
6. Which canonical Merkle layout gives the lowest **whole-system** cost under Qaspa 10 BPS, including DB write amplification and reorg rather than hash microbenchmarks?
7. How are security targets for state root, public key commitment and transaction signatures coordinated without overstating a single “128-bit PQ security” number?
8. How many live state roots, headers and PQ verification targets are exposed to a multi-target adversary, and how do chosen-set and honest-funded cases differ?
9. Which source-authentication assumptions are acceptable to a wallet/Explorer that connects to external RPC? A matching Chain ID and advertised full history are not proofs.
10. Does the proposed format preserve the **unchanged released B monetary history** across later A upgrade and future consensus migrations without compulsory token swaps?

**This remains open R&D under existing D19/R21, with precise public release and consumer deadlines. No merge, E2E result, approval, consensus change, or new standalone implementation owner is asserted by writing this document.**

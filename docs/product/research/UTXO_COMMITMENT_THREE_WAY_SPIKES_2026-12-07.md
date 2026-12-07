# RQ-01 — controlled hash-queue vs Merkle engineering spikes (7 December 2026)

> **Historical snapshot (8 Dec 2026):** Historical in-memory Python/SQLite experiment. Its performance/status conclusions are superseded by matched Rust, ARM64 and native RocksDB results; see [current decision evidence](UTXO_COMMITMENT_DECISION_EVIDENCE_2026-12-07.md).


**State:** new **reproducible toy-source evidence**, NOT cryptographic proof, formal consensus specification, actual Kaspa/Qaspa Rust benchmark, 10-BPS TPS claim, RocksDB power-loss E2E, selected PQ root, or permission to block independent PRs. **Concern:** R21 / D19 / P0-15; Core C and Network N own any future consensus change. W Wallet and S Services consume node-accepted facts and do not implement a parallel accumulator. Retain the owner-approved transparent Stage B → later wallet/service-only Stage A on unchanged released B.

**Work this updates:** [Original critical UTXO threat study](UTXO_COMMITMENT_SECURITY_RESEARCH_2026-12-07.md), [primary source audit](PQ_CRITICAL_ASSURANCE_SOURCE_AUDIT_2026-12-07.md), [uncertainty review](PQ_UNCERTAINTY_ASSURANCE_REGRESSION_2026-12-07.md), [architecture impact and decision timing](MVP_DECISION_IMPACT_AND_HANDOFFS_2026-12-07.md). This paper adds **new measured research**, not another RQ or a product work package. Code and scenario guidance are in [minimal checked-in hash-queue regression](fixtures/hash_queue_consensus_regressions_min.py) and [toy SQLite crash-model](fixtures/utxo_sqlite_atomicity_spike.py). A larger three-way comparative Python run was also executed with 256-bit uncompressed SMT, a simple 256-bucket Merkle and cached-bucket Merkle; results are recorded below. These scripts use synthetic outpoints, never real wallet seeds or chain data.

## 1. Most consequential additional primary-source clarification

**Bellare–Micciancio, 1996/Eurocrypt 1997, section 4.3, Theorems 4.1–4.3:** [original paper PDF](https://cseweb.ucsd.edu/~mihir/papers/inchash.pdf). MuHash's **proved** collision resistance reduces to hard group discrete logarithms in the idealized hash-to-group model. Shor's algorithm means this particular proof **does not establish post-quantum security**. Critically, the authors *also state in their Security in Practice discussion* that easy discrete logarithms **do not by themselves provide a known collision-finding algorithm**, and they discuss a residual subset-sum/knapsack obstacle. This is **not** a safety proof in the quantum model, either.

That distinction is essential for Qaspa. The real adversarial win is a *different validly encoded UTXO snapshot opening a previously authenticated, fixed header* that the pruned importer actually accepts, not merely a DLP algorithm for the underlying 3,072-bit multiplicative group. The public Qaspa Core still uses [MuHash for the UTXO set](https://github.com/qaspa-org/qaspa/blob/mvp/core/consensus/core/src/muhash.rs) over the [3,072-bit arithmetic](https://github.com/qaspa-org/qaspa/blob/mvp/core/crypto/muhash/src/u3072.rs). The imported set is checked against the already-accepted pruning-point root in the [virtual/pruning processor](https://github.com/qaspa-org/qaspa/blob/mvp/core/consensus/src/pipeline/virtual_processor/processor.rs). A node replaying the entire verified history faces a different threat.

**Evidence classification:** original DLP-dependent theorem = **primary-source-verified**. Lack of a PQ reduction = **confirmed gap**. Concrete valid-Qaspa fixed-header quantum forgery = **not demonstrated**. Selecting MuHash without a full-PQ-state claim needs explicit owner threat/risk acceptance at public Genesis; selecting a novel replacement requires new crypto and real DAG evidence. Neither choice should silently hold present C/N/W/S development.

## 2. Exactly which hash-queue proposal was checked

[Ori Newman's 6 December 2026 primary design](https://gist.github.com/someone235/cdaec4cd48a3447621f0e70f77769bd0) (reviewed 7 Dec) defines:

- Create outpoint x → append a **positive** record-hash event. Spend x → append its **negative** event and process up to **six** oldest events: drop negative/stale entries and rotate still-live positive creations to the tail. The existing live-UTXO index determines stale vs live.
- Two 48-byte hash endpoints **head/tail**, the queue-event length, and a **32-byte outer root** with separate domain tags. Original hash option: BLAKE2b-384 for record/link and BLAKE2b-256 for the root. The snapshot-opening adversary must meet the fixed already-accepted root; ideal quantum inner collision and outer fixed-target costs are different games.
- Claimed **queue length ≤2N+2** after a completed mutation with N live UTXOs. Newest-first fixed-size batches can be checked against a trusted tail boundary. **A verified suffix is not a complete accepted snapshot.**
- For a BlockDAG, derive the next queue from the **selected parent's exact queue**, apply **net removals then net additions sorted by outpoint**. Materialize **both virtual and pruning-point queues**, and atomically persist changes with the UTXO diff and rollback information.
- A separate proposed optimization, **one cleanup pass per block**, is explicitly allowed to change the resulting root. It is a **different consensus rule**, not a transparent performance refactor.

No independently reviewed production implementation or audited quantum-security reduction for the new root was established by this research. [Contemporaneous Kaspa community analysis](https://kaspa.news/articles/hash-it-out-inside-the-hash-queue-designed-to-replace-muhash-in-kaspa-and-the-push-for-january) reports a third-party >900k-operation model and a 99.3%-of-bound adversarial trace, while the authors' claimed MuHash-beating benchmark lacks published reproducible hardware/code data. Treat these **as reported observations**, not qualified Qaspa results.

## 3. New executable semantic findings (smallest counterexamples)

**Case E — empty state is not an interchangeable empty root.**

A fresh queue has no records, head=tail=initialHash and an initial root. If a UTXO is created and then spent, the queue becomes empty again but head=tail=a **later** link hash. The root differs. A canonical Merkle root of the live set returns to its initial empty-set value.

**Result:** reproduced in the checked-in [minimal regression](fixtures/hash_queue_consensus_regressions_min.py) and the larger toy. This is **not a queue bug**. It means two node states with the same UTXO set can require **different consensus header commitments** due to their histories. In particular:
- A previously authenticated snapshot whose format stores only the final live UTXO map **cannot reconstruct the precise queue root** without the additional history/endpoints.
- A verifying pruned node may trust header-bound endpoints plus authenticated full event opening, but must not derive an arbitrary fresh queue from the final set while claiming the old header.
- Restart, selected-parent rollback and pruning-point move require exact durable queue/history semantics; a reusable "UTXO set → root" utility cannot silently replace the history-dependent commitment.

**Case B — cleanup policy changes consensus while final spendable coins stay identical.**

Start with **six live coins**, then spend the first **two** in one accepted batch. Following the baseline algorithm (append minus; process up to six; repeat per spend) leaves **five queued events**. Appending both minus events and performing **one** cleanup of up to 12 events leaves **four queued events**. Both describe **the same four live coins**, yet the hash-queue roots differ. Verified using the exact same toy hashing and independent current-set oracle.

**Result:** this is a *minimal synthetic witness* for the author's documented rule change. C/N must freeze **one per-spend-vs-per-block cleanup order** in the consensus contract. Introducing the faster alternative as a regular optimization after public Genesis would be a consensus-breaking change, even if every final UTXO table appears correct.

**Case F — same history replay versus different history.** Cloning the selected-parent toy state and replaying the **same** accepted event sequence reproduces an identical queue root. Adding two valid new coins in reverse accepted event order produces a **different** queue root, while both Merkle variants retained the same canonical root. No GHOSTDAG selected-parent or mergeset code was run; this only validates the semantics that the live node must implement.

**Case T — snapshot adversary.** In the larger toy, a full snapshot verifies its fixed outer root, head/tail event chain, live-record identities and event limit. Five corrupted variants (wrong length, modified last event, wrong body, omitted live records, changed head) were rejected. These tests **hold all events in process memory**, not a malicious peer's incremental streamed batches. They do **not** prove the fixed-root cryptographic reduction or secure partial-import acknowledgement.

## 4. Three-way update spike and an optimized counterexample to naive benchmarks

**Synthetic contract:** Python 3.13.5, BLAKE2b tags, unique 8-byte outpoint IDs, variable test UTXO bodies, shared ordered put/remove operations, same independent live-set oracle, with CPU wall-clock measured by perf_counter. Four models:

| Prototype | Commitment semantics | What it actually measures | Major excluded real cost |
|---|---|---|---|
| **Q: hash queue** | History-dependent, signed 48-byte record/link chain with 32-byte outer root | Append, up to six cleanup/rotation steps per spend, link-hash calls and bytes | Local DB lookup, persistent event queue, **two queues**, snapshot bytes, journal and IBD |
| **SMT256 naive** | Canonical 256-level sparse tree | Exactly 256 node hashes and naive node-dictionary updates per input change; 256-sibling proof verified | Modern compressed/Patricia SMT optimization, RocksDB caches/GC |
| **B: 256-bucket Merkle** | Canonical root with sorted outpoints inside fixed buckets + 8-level upper tree | Re-hash every record in changed bucket; intentionally unoptimized | Batch/parallel architecture, adversarial bucket skew, authenticated snapshot protocol |
| **BC: cached 256-bucket Merkle** | **Same canonical root as B** (asserted before/after updates) | Reuse prehashed 32-byte per-record digests and rehash the affected bucket's digest list + 8 parents | Persistent cache index/DB, leaf data storage, proof size and actual multi-peer behavior |

The bucket comparator is **NOT a compressed 256-bit SMT** and is **NOT** a production selection. This is deliberate: comparing a heavily optimized queue to an uncompressed SMT alone would unfairly favor the queue. Pre-hashing bucket records provides a sanity counterbalance.

**Small-case uncompressed SMT fixture, 8,000 live UTXOs, 1,200 spend-create pairs (2,400 updates):**

| Q / B / SMT256 | Hash calls | Hashed input bytes | Python update elapsed |
|---|---:|---:|---:|
| Q hash-queue | **16,799** | **1.86 MB** | **0.019 s** |
| B uncached buckets | **97,573** | **6.51 MB** | **0.092 s** |
| SMT256 uncompressed | **615,600** | **46.73 MB** | **0.85 s** |

The uncompressed SMT retained **1,953,209 hash-node dictionary entries**, representing **~62.5 MB minimum digest payload alone** before Python object and database overhead. This is *not* an estimate for a compressed/cached sparse Merkle implementation.

**Larger equal-update fixture, 200,000 initial live UTXOs, 2,000 spend-create pairs (4,000 updates), "newest coin spent":**

| Q / B / BC | Hash calls | Bytes fed into hash functions | Python update elapsed |
|---|---:|---:|---:|
| Q hash-queue | **28,000** | **3.11 MB** | **0.027 s** |
| B uncached buckets | **3,162,299** | **205.83 MB** | **2.76 s** |
| BC cached buckets | **38,000** | **102.73 MB** | **0.44 s** |

**Key insight:** once record digests are cached, the fixed-bucket scheme needs **only 38,000 vs 28,000 hash invocations**. The enormous initial gap in hash-call count was an **implementation choice**, not an inherent benefit of hash queues over every Merkle structure. Yet BC still hashes ~**33× the bytes** Q hashes on this fixture because every changed fixed bucket streams its entire current record-digest list. The queue has the cheaper toy hot path. Which wins with real RocksDB write amplification/reorg/index/SSD/cache is still unknown.

The queue's ending event count implies **~10 MB minimum bare event bytes** at 200k live coins in this fixture, or **~20 MB for two queues** before outpoint mappings/journals/UTXO bodies. BC keeps **~6.4 MB of 32-byte cached record digests** plus a tiny ~16 KiB fixed upper tree, *also before full record bodies, indexes, bucket framing and reorg versions*. These different byte minima **cannot** be compared as whole DB sizes. Real hashes/DB writes/available proofs and user goals decide.

**At 50,000 live UTXOs**, 2,000 spend-create pairs: queue **~28k calls / ~3.11 MB**; cached buckets **38k calls / ~27.76 MB**; uncached buckets **~820k calls / ~53.55 MB**. Queue hot-path cost was nearly independent of total live set in this simulation, while BC bucket streaming grew with N. The 50k/200k tests use **bulk initial construction** for bucket data so that the reported timing covers **updates only**; they do not include initial IBD/snapshot construction time. Repeated runs can vary with host and Python version: **none of these times are node throughput, block validation, FPS or network TPS**.

**Fairness limitations:** the queue uses a Python deque and Python live-dict membership check and does not charge persistent delete/insert or journal costs. B/BC use an in-memory sorted bucket with nontrivial O(k log k) sorting and no DB; the fixed 256-bucket count is arbitrary, with skew and key-distribution costs omitted. All schemes are in pure Python, with no Rust instruction profiles, NUMA, caching, disk durability, large reorgs, network payloads or signature-verify load. **No implementation winner can responsibly be selected from this spike.**

## 5. Toy durability spike: why source journals matter

A second isolated Python script uses **SQLite WAL + synchronous FULL** merely to demonstrate a generic logical transaction boundary, **not Qaspa's RocksDB implementation or actual power-loss behavior**.

- Commit the initial toy UTXO table, event queue, head/tail and root together; on reopen the root and records agree.
- Modify the UTXO table then inject an exception *inside the same database transaction* before updating queue/root: rollback keeps the previous root/UTXO consistent; reopen confirms this.
- Deliberately **split** the writes (commit updated UTXOs with old queue/root): on reopen the verifier detects a state mismatch.
- Atomically commit new UTXO + queue + root: reopen accepts the new consistent snapshot.

**Observed:** atomic aborted update **PASS**, split inconsistent state **DETECTED**, atomic committed/reopened state **PASS**. These are *toy isolation properties*, not evidence that existing Qaspa RocksDB batches are wrong or right.

**Next real N-owned experiment:** inspect current consensus storage boundaries and use the **existing** RocksDB write-batch/journal and pruning/virtual state tests to inject crash/restart around the *hypothetical selected root's* updates in disposable databases. Do not create a second persistence engine or simulate production funds on a test directory. Record whether a corrupted queue can be detected, recovered and replayed under the selected-parent ancestry. The exact journal strategy should be chosen only after the accumulator, not prebuilt generically.

## 6. What practical options remain viable?

| Option | Attractive if… | Needs proof before adoption | Risk of future refactor |
|---|---|---|---|
| **Keep MuHash and explicitly narrow public guarantee** | Small/fair-launch MVP prioritizes stability and ordinary PQ payment authorization | Independent statement of residual pruned-snapshot threat and honest wording; user accepts lack of full PQ-state assurance | A future root upgrade requires a separately designed consensus activation. Cannot claim fully PQ L1 |
| **Kaspa hash queue** | Need low per-spend hashing and authenticated *complete* set opening; no short arbitrary membership proofs needed | Fixed accepted-root crypto reduction; canonical actual Kaspa/Qaspa record bytes; deterministic selected parent and merged deltas; two queues + atomic rollback; snapshot completeness and storage/IO/10BPS | History-dependent root and queue-state schema must freeze before public B; page/one-cleanup-batch optimization is a **different root** |
| **Compressed sparse Merkle/Patricia** | Want canonical set root, small membership/nonmembership proofs, wallet/light-client verifiability | Optimized path updates, DB node persistence+GC, pruning/import, reorg versioning under actual 10 BPS | More storage-node code, but state independent of event ordering; avoids an extra historical queue format |
| **Partitioned canonical hash tree / bucket tree** | Parallel/chunked snapshots and I/O are more important than narrow membership proofs | Deliberately fixed bucket map, adversarial skew, leaf rehash/update, proofs, versioning; choose shard count from actual scale | Fixed layout/schema/leaf ordering must be frozen before public consensus |
| **Utreexo/other compact authenticated forest** | A low-storage verifier/prover architecture is a product feature | Witness availability, changes during DAG reorg, proof freshness, network/relay impact and wallet availability | Significant scope expansion, not a drop-in MuHash change for current B |
| **Lattice/LtHash or dual roots** | Independent crypto review establishes parameters/benefit or a real transition requires redundancy | Published weaknesses of particular LtHash parameters; doubled consensus complexity and source-of-truth semantics | High; no reason to insert speculative second state root into current B |

**Neither hash queue nor Merkle should be chosen from a spreadsheet score.** Research should answer: which *security property* (fixed-root full state opening vs random membership), which *accepted history semantics*, which *per-update resource envelope*, which *bootstrapping/trust roots*, and whether a fresh Genesis can choose the final output before funds exist.

## 7. Highest-value next falsifiers: finite Rust/consensus experiment, not endless research prose

1. **Freeze a test-only, explicitly versioned canonical record/event format** in a disposable research fixture, not production consensus. Use actual Qaspa [UTXO write encoding](https://github.com/qaspa-org/qaspa/blob/mvp/core/consensus/core/src/muhash.rs) for records so the toy's 8-byte outpoints cannot hide serialization disputes. Pin the Core and Sync HEADs and digest.
2. **One shared accepted-UTXO delta corpus** with an independent sorted-set oracle: 1/2/6 inputs, rewards, mergeset blue/red, transient create-spend, conflicting spends and deterministic two-node selected-parent switches. Each candidate must produce the same **UTXO set**; only canonical-root candidates must also have the same root for alternate histories with same set.
3. **Cross-implementation determinism:** independent parsers of event bytes, big/little-endian fixed encoding, witness/script class/amount/coinbase maturity, net removals/additions and six-step versus one-block cleanup. The 6-coin/2-spend counterexample **must stay a negative test** so accidental optimization cannot silently fork history.
4. **Real virtual/pruning RocksDB stress:** crash at every persisted boundary, rollback 1/100/1,000 selected-parent changes, incomplete snapshot, bad/mixed authenticated pages, wrong chain/profile, repeat/failover, pruning-point advancement; compare actual UTXO/header-root agreement on two nodes.
5. **Common hardware honest benchmark:** after correct implementations exist, measure same 10k/100k/1m live sets, same 0/1/2/6-input block shapes, p50/p95/p99 wall CPU, DB writes/reads and bytes, disk/RSS, cold start, reorg and pruning-IBD duration under sustained 10 BPS. Record total CPU including signature verification rather than claiming a per-spend hash microbenchmark is TPS.
6. **Independent human cryptographic review:** exactly prove or scope a fixed-trusted-header second-opening game for inner 384/outer 256-bit queue tags; include adversary-chosen records, multi-target historical headers, malformed/repeated outpoints and quantum oracle assumptions. Separately demand an explicit PQ argument if retaining MuHash. The original 1997 theorem itself cautions that DLP easiness is not a demonstrated collision.
7. **Owner release claim decision:** full PQ-state guarantee requires actually selected/reviewed root and public release tests; narrower "PQ-authorized spending" with a documented inherited state-risk may allow independent engineering work but needs explicit informed acceptance before public publication. Neither is preapproved here.

**Continue without delay:** Sync #29 current PORT/ADAPT, Core #33 ML-DSA/money-class E2E, Mining #34 independent real PoW/reward/reorg, Services #35 accepted-only indexer/API/Explorer and Wallet #37 durable H2/P1-05/H4. The new accumulator work is **R21/D19 source-scoped research** until the owner selects an actual consensus change. No new CI required check, branch protection change, extra service, signature suite, wallet KDF or consensus root is authorized by this report.

## 8. Reproduction and source integrity

**Checked-in reference script:** [hash_queue_consensus_regressions_min.py](fixtures/hash_queue_consensus_regressions_min.py) (standard-library Python 3; run with that path from repository root). Assertions: 5,000 random operations with independent last-sign set check, queue bound, drained-empty history-dependent root and six-coins/two-spends cleanup divergence. **The script's PASS only applies to these toy invariants.**

**Toy DB atomicity script:** [utxo_sqlite_atomicity_spike.py](fixtures/utxo_sqlite_atomicity_spike.py) imports the minimal reference and uses only a temporary SQLite database. It is not the Qaspa native consensus store.

**Larger comparison executed in this research session:** Python 3.13.5, no network, synthetic UTXOs and BLAKE2b. Commands were: run local multi-model prototype with small/bench and with small/large modes, then run local SQLite atomicity model. Results above are representative *single-run* samples with exact counted hashes/bytes; wall timings must be remeasured on actual CI hardware before any usage as a release budget. A separate generated source+JSON archive was provided as a conversation artifact with SHA-256 **ff898cfb66ea4a46d3a215db1e26390d95508a862424e12cf4574d69aab75c7b**. The archive is **not** used as a consensus fixture or treated as a repository release binary; the checked-in minimal scripts and the tables remain the self-contained repository evidence.

**Reference index:** [Ori Newman's primary hash queue note](https://gist.github.com/someone235/cdaec4cd48a3447621f0e70f77769bd0); [Bellare–Micciancio paper, pages 15–17](https://cseweb.ucsd.edu/~mihir/papers/inchash.pdf); [Kaspa community 900k-op report](https://kaspa.news/articles/hash-it-out-inside-the-hash-queue-designed-to-replace-muhash-in-kaspa-and-the-push-for-january); [Qaspa Core UTXO encoder](https://github.com/qaspa-org/qaspa/blob/mvp/core/consensus/core/src/muhash.rs). These sources are evidence to inspect, not upstream endorsement, deployed code or approval. Keep all actual Qaspa issues/PR discussions within the Qaspa organization per repository AGENTS.md.
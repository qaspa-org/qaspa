# UTXO state commitment and hash width — comparison (18 Dec 2026)

**Current direction, 20 December 2026.** The T32 v2 path recommended below is this study's recommendation, not an owner decision. The first Testnet uses MuHash, T32 is research-only, and QuHash is the preferred Mainnet state candidate subject to qualification. The final Mainnet state commitment is still open. See [OPEN_DECISIONS.md](../OPEN_DECISIONS.md#launch-decisions-of-20-december-2026).

**2026-12-18 — owner-requested research, not a protocol activation.** The owner asked for a deeper comparison before settling on T32: how other networks commit to state, whether a wider tree (T48/T64) is better, and what the costs are. Supersedes §5 and §7 of the same-day [decision review](PQ_SUITES_STATE_SCALE_DECISION_REVIEW_2026-12-18.md) where they differ. Existing decisions (MuHash for the nearest Testnet; Mainnet open) are unchanged. Background: [Millennium QuHash assurance (14 Dec)](MILLENNIUM_QUHASH_ASSURANCE_2026-12-14.md), [UTXO commitment decision evidence (7 Dec)](UTXO_COMMITMENT_DECISION_EVIDENCE_2026-12-07.md).

**Method.** Read-only code audit of PR #90 `2985c982ce27937e74a0f509d73a0b0e0cab8a5b` and its CI logs/artifacts, web primary sources, and an independent adversarial critique. Evidence labels: **[P]** primary, **[S]** secondary, **[NF]** not found. Analysis paragraphs are the reviewer's.

## 1. Decision-facing summary (reviewer's analysis)

| Question | Recommendation | Reliability | Confidence |
|---|---|---:|---:|
| Logical structure | Canonical binary Patricia tree (the T family). Not MuHash, ECMH, LtHash, QuHash or an append-only (QMDB-style) log | 8 | 7 |
| Width | **Keep 256 bits (T32)** and state the system level honestly. Widening only the root does not raise system security; the ASIC-compatible PoW binds every header through a 32-byte pre-PoW hash | 7 | 7 |
| Performance | **Superseded by §8 and §9:** a new physical design (flat UTXO store as authority, upper tree as an in-memory rebuildable cache) is ≥ 170× faster than the current store on a cold 10^7 disk and matches the reference root. On a cold 10^8 disk it needs parallel prefetch and an aggregate per-change floor of F ≈ 1,000–2,000 bytes. The current #90 store cannot serve Mainnet. Recommended path: MuHash at launch, T32 v2 behind gates (§9.10) | 8 | 7 |
| IBD | Keep the tree at the pruning point so snapshot chunks can be verified with range proofs (protocol decision, not consensus) | 8 | 6 |
| Fallback | QuHash at 384 bits only if the tree cannot meet the budget at 10^8 UTXOs after the engineering plan | 7 | 5 |

**What changed versus the morning review:** the earlier idea of a 48-byte state root was rejected after the critique and the PoW check. Of the earlier storage ideas, Geth-style in-memory diff layers do not fit Kaspa's finality-depth reorg window; on-disk reverse diffs with a copy-on-write overlay are used instead (§6).

## 2. Candidates and precedents

| Construction | Who uses it | Hash/width | Update | Membership proofs | Root depends on history? | Quantum status | Label |
|---|---|---|---|---|---|---|---|
| MuHash (3072-bit multiplicative group) | Bitcoin Core `gettxoutsetinfo`, Kaspa header | 3072-bit state, 256-bit digest | O(1) multiply | No | No | Relies on discrete log; QuHash paper calls it "quantum-vulnerable"; no concrete published attack | [P] |
| ECMH (Ristretto255) | Sui checkpoints (`ECMHLiveObjectSetDigest`) | 32 B | O(1) | No | No | Discrete log, not PQ | [P] code |
| LtHash | Solana SIMD-0215 (activated) | 2,048 B lattice sum, BLAKE3 XOF | O(1) | No | No | [ePrint 2026/2083](https://eprint.iacr.org/2026/2083): ≈ 2^81 hash queries vs 200 claimed bits; Sui's newer `LtHashQ32` uses a prime modulus and a 64-byte digest, noting "With 32-byte digests … about 2^85 quantum queries" | [P] |
| QuHash | Kaspa proposal ([arXiv 2612.16808](https://arxiv.org/abs/2612.16808)) | λ bits (384 example) | O(1), ≤ 6 inspections per delete | No ("foregoes short membership proofs or order independence") | **Yes**: consensus must fix update order | Hash-only; no implementation or independent review yet | [P] |
| Append-only twig Merkle (QMDB) | [arXiv 2501.05262](https://arxiv.org/abs/2501.05262) | hash | O(1) I/O; "one SSD read per state access" | Yes | **Yes** (append log) | Hash-only | [P] abstract |
| Binary hash tree | Ethereum EIP-7864 (Draft; replaced Verkle because "a binary tree relies only on hash functions") | 32 B, BLAKE3/Keccak/Poseidon2 TBD | log2 n | 768 B example | No | Hash-only | [P] |
| Radix-16 sparse Merkle (JMT) | Aptos/Diem | SHA3-256, 32 B | log16 n reads; physically 16-ary, logically binary | Yes | No | Hash-only; RocksDB write limits led to 16 shards (AIP-97) | [P] |
| Radix-16 Patricia | Polkadot/Substrate; Ethereum MPT (Keccak-256) | 32 B | path | Yes | No | Hash-only; Polkadot's state-version migration needed a dedicated pallet | [P]/[S] |
| Utreexo forest | Bitcoin BIP 181-183 drafts | SHA-512/256 | log n | ≈ 864 B per input (worst, [S]) | Yes | Hash-only; proofs ≈ 3× transaction size for relay | [P] |
| **T32 (Qaspa #90)** | — | keyed BLAKE2b-256 domains, 32 B root over count ‖ node | log2 n path, full record in leaf | Possible | **No** (canonical) | Hash-only | [P] code |

**Lessons (analysis).**
1. Every O(1) design either relies on algebra (MuHash, ECMH, LtHash — two are discrete-log, one already had parameters attacked) or gives up order independence (QuHash, QMDB). A PQ chain should avoid the first group outright.
2. Order independence matters for a blockDAG: a canonical root is recomputable from the set alone, so reorgs roll back one tree with reverse diffs and snapshots verify by a single streaming pass. The current flat UTXO store and the tree key share the same byte order (`consensus/src/model/stores/utxo_set.rs:75`, `state_commitment.rs:152-156`), and the builder keeps a frontier of at most 288 entries (`state_commitment.rs:389`), so a snapshot can be verified without external sorting.
3. The cost of trees is storage engineering: Geth's switch from hash-keyed to path-keyed nodes ([Geth 1.13](https://blog.ethereum.org/2023/09/12/geth-v1-13-0)) ended hash-scheme growth that "exceeded our 1.8TB SSD"; BSC reports ≈ 50 GB/week vs < 5 GB/week [S]; IAVL v2 commits ≈ 10× faster on Osmosis ([iavl-bench](https://github.com/cosmos/iavl-bench)); JMT groups four binary levels per physical node.
4. Changing a committed format later is painful (Polkadot state-version migration; Zcash added a new pool rather than altering its tree). Get the logical definition right before genesis; keep the physical layout free to evolve.

## 3. Measured cost of T32 today

Run 49453384955 on `2985c982` (1,512,200 real-PoW blocks, ≈ 432,000 UTXOs at the pruning point; Linux x86_64, 4 vCPU, 16 GiB). Phase boundaries are taken from log markers and are approximate. [P] CI logs and artifacts 16855781340 / 16849249102.

| Metric | T32 | MuHash | Ratio |
|---|---:|---:|---:|
| Seed of 1,512,200 blocks | 115.6 min | 53.5 min | 2.2× |
| Apply UTXO state up to the pruning point (432,000 chain blocks) | 663.6 s | 35.9 s | 18× |
| IBD total | 61 min | 48 min | 1.3× |
| — of which block bodies | ≈ 45 min | ≈ 30 min | 1.5× |
| Whole test (`time -v` wall) | 3 h 13 m | 1 h 47 m | 1.8× |
| Max RSS | 11.1 GiB | 9.95 GiB | 1.1× |
| Filesystem reads | ≈ 121 GB | ≈ 4 GB | ≈ 29× |
| Filesystem writes | ≈ 337 GB | ≈ 168 GB | 2× |
| Node directory size | 5.3–7.0 GB | 2.7–3.6 GB | ≈ 1.9–2× |

Code facts behind the numbers: nodes are keyed by hash with reference counts and root owners per block/virtual/pruning/import; no upper-level cache by design (`utxo_tree.rs:1-3`); each read verifies the node hash twice (`utxo_tree.rs:112`, `state_commitment.rs:253`); pruning replays every chain block's diff (`pruning_processor/processor.rs:276-278`). Roughly 5·d hashes and 3·d database gets per UTXO change at depth d ≈ log2 n (reviewer's count from code, not measured).

**Not yet known:** an in-memory T32 baseline without RocksDB (needed to prove the cost is storage, not hashing), and any measurement at 10^7–10^8 UTXOs, where upper levels stop fitting in cache.

## 4. Hash width — what width buys and what it cannot

**Generic costs (arithmetic on cited formulas):**

| Output bits | Classical collision | Quantum collision, BHT (queries, huge memory) | Quantum collision, CNS (time, small quantum memory) | Preimage, Grover (queries, ignores depth limits) | NIST category equivalent |
|---|---|---|---|---|---|
| 256 | 2^128 | 2^85.3 | 2^102.4 | 2^128 | 2 (collision) |
| 384 | 2^192 | 2^128 | 2^153.6 | 2^192 | 4 (collision) |
| 512 | 2^256 | 2^170.7 | 2^204.8 | 2^256 | above 5 |

Sources: [BHT 1997](https://arxiv.org/abs/quant-ph/9705002); [Chailloux–Naya-Plasencia–Schrottenloher 2017](https://eprint.iacr.org/2017/847) ("Õ(2^{2n/5}) … polynomial quantum memory"); [Bernstein 2009](https://cr.yp.to/hash/collisioncost-20090823.pdf): "all known quantum algorithms to find collisions in hash functions are less cost-effective than traditional cryptanalytic hardware" and calls the 2^{b/3} reduction "a popular myth"; [Bernstein 2017](https://blog.cr.yp.to/20171017-collisions.html): CNS is "beaten by … parallel rho"; NIST PQC call: category 2 = "collision search on a 256-bit hash function", category 4 = 384-bit, with quantum attacks limited by MAXDEPTH. [P]

**Guidance for long-lived systems:** [BSI TR-02102-1 (2026-01)](https://www.bsi.bund.de/) advises "an output length of at least 384 bits" for long-living systems where collision resistance is required; ANSSI (2023) encourages at least the SHA2-384 level; CNSA 2.0 requires SHA-384/512 (secondary sources only; NSA pages were not reachable). [P]/[S]

**Where collisions matter in Qaspa (attacker controls both inputs):**
- **State tree leaves:** a leaf contains the amount and lock chosen by the creator; two records with one leaf hash would let an attacker put one on chain and serve the other in a snapshot to new nodes (silent inflation on those nodes).
- **txid:** two transactions with one id create ambiguous outpoints (consensus confusion).
- **Block hash and the pre-PoW hash:** the PoW is computed over a 32-byte pre-PoW hash of the header (`consensus/pow/src/lib.rs:29-32`); kHeavyHash ASICs consume exactly that 32-byte value. A collision there lets one PoW serve two headers.
- **Single-key address commitments** need preimage resistance, not collision resistance, and are domain-keyed per chain; 32 bytes remain adequate.

**Analysis.** The system's collision floor is the weakest collision-critical hash. Because kHeavyHash ASIC compatibility (the accepted mining direction) pins the header binding at 256 bits, and txid/block hash/transaction Merkle roots are 256 bits throughout the inherited code (≈ 180 Rust files import the `Hash` type; ≈ 286 literal 32-byte arrays; plus Go, TypeScript, SQL and protobuf consumers), a 48-byte state root alone raises the cost of one attack while leaving equal-cost attacks elsewhere. Three coherent choices exist:

| Option | Reliability | Confidence | Cost and consequence |
|---|---:|---:|---|
| **W32 — 256 bits everywhere, honest statement (recommended)** | 7 | 7 | No refactor; claim "256-bit hash level: 2^128 classical collision; generic quantum collision search is not cheaper in realistic cost models"; deviates from BSI/ANSSI long-term advice |
| W48 — 384 bits for every collision-critical hash except the PoW pre-hash | 6 | 4 | Large consensus-wide refactor (estimate 4,000–10,000 touched lines incl. services, confidence 3); bytes are cheap relative to PQ signatures (+16 B per outpoint on ≈ 5.3 KB inputs), but headers grow and the PoW binding still stays at 256 bits |
| W48 + new PoW pre-hash width | 4 | 6 | Breaks kHeavyHash ASIC compatibility; contradicts the accepted fair-launch mining direction |
| Rejected — 48-byte state root only (T48) | — | 7 | Pays header/type migration cost without raising the system level |

T64 (512-bit) adds ≈ 25% hashing cost in the Python model and nothing to the system level for the same reason.

## 5. Depth (grinding) attack on the tree

Patricia depth is the number of branch points, not the bit index. To lengthen the path to a target key by k levels beyond the natural ≈ log2 n, an attacker must grind txids sharing a prefix of ≈ log2 n + k bits: cost ≈ 2^(log2 n + k). A realistic 2^48–2^56 budget yields depth ≈ 48–56 instead of ≈ 19 at 432k UTXOs (≈ 2.5–3× more reads and hashes for those paths), never near 288. Hashing the outpoint as the key does not help (the attacker grinds the txid anyway) and would destroy the shared byte order with the flat store. **Mitigation:** price every UTXO insertion/removal in mass from the measured cost at a worst-case depth of about 56.

## 6. Engineering plan for the tree (not consensus; reviewer's proposal)

1. Measure an in-memory T32 baseline against the RocksDB implementation on identical diffs.
2. Measure at 10^7 and 10^8 UTXOs (synthetic replay plus a real-node run) with p50/p95/p99, RSS, reads/writes.
3. Storage redesign candidates, each measured: path-keyed single on-disk tree instead of hash-keyed nodes with refcounts; pages that group several binary levels (JMT-style) without changing the logical hash; a bounded upper-level cache; single hash verification per read with an integrity check on a schedule; no full diff replay during pruning.
4. Reorgs: Kaspa's reorg window is bounded by finality depth (hundreds of thousands of blocks at 10 BPS), so Geth-style in-memory layers do not fit. Use the existing on-disk reverse UTXO diffs to roll back one tree, plus a copy-on-write overlay to validate candidate chains; every recomputed chain-block root must equal its header.
5. IBD: keep the tree at the pruning point so the serving peer can attach range proofs to snapshot chunks; a malicious peer is then caught per chunk instead of after the full download. This is a P2P protocol choice to settle before choosing the physical layout.

Estimated changed lines for the storage redesign: 1,500–3,000 including tests (confidence 4).

## 7. Required measurements before freezing the Mainnet commitment

1. In-memory vs RocksDB T32 on identical workloads.
2. T32 at 10^7 and 10^8 UTXOs: per-block update time, IBD snapshot verification time and RSS, DB size.
3. Worst-case block: maximum mass-allowed number of UTXO changes at depth ≈ 56, before and after the signature-group change (see [signature groups and transaction shape](SIGNATURE_GROUPS_AND_TRANSACTION_SHAPE_2026-12-18.md)).
4. Reorg at depth 10^3, 10^4 and finality with one tree.
5. Chunked snapshot with range proofs: bandwidth overhead and detection latency.
6. If the tree fails the budget after redesign: a native QuHash-384 implementation on the same workloads.

## 8. Follow-up later on 18 Dec 2026 — physical design v2 (measured prototype)

The owner asked for a deeper, critical look at the tree's performance.

Evidence base for this section:
- a code audit of the hot path;
- microbenchmarks of the current store;
- a working prototype of an alternative physical layout;
- an adversarial critique of that layout;
- a precise integration map with line counts;
- prior art (Reth, Erigon, Solana, Bitcoin Core).

Measurements: Apple M1 Max, single thread unless stated, warm OS cache, `ConnBuilder` defaults. Scratch crates are not committed. Treat the figures as relative; the CI runners are Linux x86_64 with 4 vCPU.

### 8.1 Why the current store is slow

| Measurement (current RocksDB node store, #90) | Value |
|---|---|
| Cost per UTXO change, N = 10^5 / 10^6 | 270 / 620 µs |
| Cost per UTXO change, block with a single change | 914 µs |
| Throughput, N = 10^6 | ≈ 1,600 changes/s |
| Share of time in RocksDB / in BLAKE2b | ≈ 90% / ≈ 5–8% |
| Key reads / key writes per change (N = 10^6) | ≈ 58 / ≈ 63 |
| Bytes written per change (WAL + flush + compaction) | ≈ 16 KB |
| Block-cache misses per change, N = 10^5 → 10^6 | 2.7 → 39 |
| Same tree in memory (HashMap) | 30–48 µs |
| Full rebuild (`root_from_sorted_entries`) | 0.66 µs per entry, linear |

Causes found in the code:
- nodes keyed by hash, with refcounts stored inside the node (neighbours are rewritten in full);
- no node cache, by design;
- double hash verification on every read;
- an existential `get` without a bloom filter;
- GC-queue seeks over tombstones on every transaction;
- the pruning processor replays every chain block.

**DoS consequence.**
- Full blocks of the current #90 shape can carry ≈ 3,750 UTXO changes per second at 10 BPS.
- The current store sustains ≈ 1,600 per second at 10^6 UTXOs.
- An attacker paying for full blocks could therefore make T32 nodes fall behind. MuHash does not have this problem.

### 8.2 Design v2: flat store as authority, upper tree as a rebuildable cache

Consensus is unchanged: the root is byte-identical.

1. **The existing flat UTXO store is the only authority.** Its key order equals the tree key order (`utxo_set.rs:75`; tested at `utxo_set.rs:197-210`, including index boundaries).
2. **Only Patricia nodes whose subtree has more than S leaves live in memory** (S = 16–32).
   - Hashes of small subtrees are recomputed from one range of the flat store merged with an ordered (BTreeMap) block overlay.
   - Optionally, the leaf hash is cached inside the flat record: +32 bytes per UTXO; it saves ≈ 9 µs per change.
3. **No persistent node store.** `utxo_tree.rs` (712 lines), refcounts, GC, root owners and pruning replay are deleted.
4. **The tree follows `diff_point` during sink search**, with a per-block overlay that is committed or aborted. A block with a bad commitment never mutates the tree. Immutable `Arc` nodes would give O(1) snapshots and aborts.
5. **Reorg.** The tree rolls back through the existing reverse `UtxoDiffs`. Diffs are kept to pruning depth (≥ 1,080,000), which is deeper than finality (432,000). Above a threshold the tree is fully rebuilt instead.
6. **Start, crash, IBD import and pruning-proof application** invalidate the tree and trigger a full rebuild from the flat store.

### 8.3 Prototype results (S = 32, leaf-hash cache on)

| N | µs per change, B = 1 / 10 / 100 / 1000 | Flat store alone (B = 1000) | Changes/s (single thread) |
|---|---|---|---|
| 10^5 | 23.4 / 21.0 / 28.6 / 25.4 | 1.1 µs | ≈ 35–48 k |
| 10^6 | 34.7 / 27.5 / 28.5 / 26.9 | 1.2 µs | ≈ 29–37 k |
| 10^7 | 45.1 / 34.7 / 31.9 / 26.3 | 1.05 µs | ≈ 22–38 k |

| Other result | Value |
|---|---|
| Correctness | Root equal to `root_from_sorted_entries` after every block in 3 × 10^4 small-N blocks (S = 4/16/32, prefixes of 24/48 bits, combs, bursts) and in 300 blocks of ≈ 1,000 changes at N = 10^6; also equal at 10^5, 10^6 and 10^7 after all runs |
| In-memory nodes | 1.4–1.6·N/S. At 10^7 and S = 32: 478k nodes, ≈ 73 MB at 160 B per node |
| Worst cases at N = 10^6 | Scattered random block of 4,200 changes: 27.4 µs per change (≈ 36.5 k/s). Hot 48-bit region: 3.6–15.4 µs per change |
| Full rebuild from the flat store, 10^7 | 5.4 s single thread; 0.93 s on 8 threads |
| BLAKE2b with personalization instead of key | Leaf 337 → 149 ns, branch 280 → 148 ns. Saves 15–24% per change and about half of rebuild hashing. This changes the consensus hash definition, so it must be decided before genesis. |

Compared with the current store this is 10–20× faster per change, and the 914 µs single-change block drops to 45 µs.
- Full-block load at the #90 shape (≈ 3,750 changes/s): sustained with 7–10× headroom on one thread.
- Worst case with groups and a Kaspa-density floor (≈ 42,000 changes/s at 10 BPS): needs 2–4 cores. Parallel update was not implemented; this is an estimate.

### 8.4 Integration map and code volume

Counted against #90 at `2985c982`; ±30%.

| Component | New | Removed |
|---|---:|---:|
| In-memory Patricia (nodes above S, bulk build, apply/rollback, snapshot) | +550 | 0 |
| Flat-store range reader + ordered overlay merge | +175 | 0 |
| Tree manager in the virtual processor (hooks at the diff-point moves, commit/abort, deep-reorg rebuild, start) | +250 | −30 |
| Full-rebuild verification before `StatusDisqualifiedFromChain`, rate-limited | +40 | 0 |
| `utxo_tree.rs`, `PreparedTreeUpdate`, `TreeEditor`, store wiring | 0 | −930 |
| `VirtualState` / store, IBD import, pruning processor | +90 | −300 |
| **Production code** | **≈ +1,100** | **≈ −1,260** |
| Tests: differential vs reference, reorg, crash, import | ≈ +650 | ≈ −660 |
| **Total** | **≈ +1,750** | **≈ −1,920 (net ≈ −165)** |

Hash personalization adds 50–150 lines plus regenerated vectors.

### 8.5 Lessons from prior art and the safety design

**Prior art [P]:**
- Reth persists branch nodes (`AccountsTrie`/`StoragesTrie` in MDBX) and keeps a sparse trie in memory as a cache. When `parent != stored`, it clears the cache.
- Erigon persists branch data by path. Its full rebuild is an administrative tool: about 4–8 h on Ethereum mainnet.
- Solana's sort-and-Merkle "accounts hash" took ≈ 15 s and motivated LtHash.
- Bitcoin Core hashes 174M UTXOs in ≈ 56 s (single-thread SHA-256d), which matches this tree's ≈ 0.6 µs per entry.

**The most important lesson** comes from real bugs:
- Erigon #24711 and #26438;
- Reth #22118 and #26499.

After a reorg or unwind, a state cache diverged from canonical state. A valid block was then rejected and the node halted. No production client treats "no nodes on disk, full rebuild at every start" as its normal mode. At the target scale (≤ 10^7 UTXOs for years) the rebuild costs ≈ 1 s on 8 threads, so it is affordable. At 10^8 it should be re-measured.

**Required safety design.** These are the reviewer's conclusions from the critique and the bugs above.
1. **The tree is a cache.** On any doubt, drop it and rebuild from the flat store. Doubt covers: a panic during resolve, an aborted block, a reorg above the threshold, IBD import, pruning-proof application.
2. **Never persist `StatusDisqualifiedFromChain` for `BadUTXOCommitment` without first confirming the mismatch by a full rebuild** of the parent state (flat store plus overlay).
   - The confirmation is rate-limited.
   - If the limit is exhausted, the candidate is skipped without persisting a status.
   - Today this status is permanent (`processor.rs:505`).
3. **Unconditional full rebuild of the pruning-point set at every pruning-point move** (≈ every 12 h at 10 BPS), compared with the header.
   - This replaces the sanity-only `assert_eq!` (`pruning_processor/processor.rs:307-310`) with an error path.
   - It also catches the scenario where all nodes share an incremental bug, write wrong roots into headers and then cannot onboard new nodes.
4. **A periodic background self-check:** a full rebuild of virtual compared with the incremental root.
5. **Tests:**
   - differential fuzzing against `root_from_sorted_entries`;
   - reorgs at 10^3, 10^4 and finality depth (threshold → rebuild);
   - crash in the middle of a block;
   - a test that no non-canonical data remains after a reorg.

### 8.6 Remaining risks and measurements before freezing

1. **Cold I/O (main risk).** All prototype numbers ran with a warm OS cache (≈ 1.3 GB DB at 10^7).
   - At 10^8 (≈ 13 GB flat store) the set may not fit in RAM. Each insertion region then becomes a random SSD read.
   - Mitigation: outputs of one transaction share a region, and deletions sit next to the input record that validation already reads. So the extra I/O is ≈ 1 random read per transaction, not per change. This is an assumption to measure.
   - Measure on Linux NVMe with a cold cache at 10^7 and 10^8.
2. **Node-count bound under grinding.** The bound "≤ 2N/S nodes" is false: single-big-child chains are bounded only by the number of keys. An attacker grinding about N/S hashes per key gains ≈ 1 node per own UTXO.
   - Mitigation: store such chains compactly (≈ 40 B: sibling hash plus bit index). The bound becomes ≈ 2N/S plus the attacker's UTXO count. Those UTXOs are already priced by storage mass.
3. **Tail latency.** Individual blocks at 10^7 took 0.3–0.48 s, probably due to RocksDB flush and compaction. Measure and tune on reference hardware.
4. **Parallel update** across top-level subtrees is not yet implemented. It is needed for the ≈ 42 k/s worst case.
5. **Restart time at 10^8:** estimated tens of seconds on 8 threads. A non-authoritative node snapshot, like MemIAVL or Solana's snapshot of the LtHash, can be added later without consensus change.

### 8.7 Options

| Option | Reliability | Confidence | Lines |
|---|---:|---:|---:|
| **A. Design v2 with the safety design of §8.5 (recommended for T32)** | 8 | 7 | ≈ +1,750 / −1,920 (±30%) |
| B. Quick fixes to the current store (bloom filter, single hash check, no pruning replay, GC cursor) | 4 | 7 | 70–200; estimated 2–5× gain, which falls short of the 10–20× gap |
| C. Mainnet on MuHash, T32 later | 6 | 7 | 0 now; ≈ 2,000–3,500 later |
| Later, if N reaches 10^8+: persist path-keyed branch nodes (Reth-like) for instant restart, without consensus change | — | — | — |

Notes on option C:
- The later switch is a consensus hard fork for all nodes and miners, although it needs no movement of coins.
- MuHash relies on discrete log.
- It contradicts the PQ-native positioning at launch.

**Hash personalization:** superseded by §9.8. Keep keyed BLAKE2b-256; if a faster construction is wanted, use an unkeyed domain prefix instead of personalization.

The Testnet decision (MuHash) is unchanged. Whether to use T32 on Mainnet stays an owner decision, after the measurements in §8.6.

## 9. Follow-up on 19 Dec 2026: cold disk, attack bounds, hash choice and the revised design

The owner asked for a deeper, critical pass on design v2. That covers cold-disk behaviour on Linux, whether the network can be attacked through the new layout, and whether to switch the hash construction.

**Evidence base:**
- measurements on the project's Hetzner workers host (not production);
- an adversarial analysis with a simulation of in-memory node growth under txid grinding;
- primary sources on BLAKE2 and on Kaspa node sizing.

This section supersedes §8 where they differ, including the hash recommendation in §8.3 and §8.7.

### 9.1 Setup and caveats

- **Host:**
  - Ubuntu 24.04, Intel i5-13500 (14 cores, 20 threads), 62 GB RAM.
  - Intel D7-P5520 NVMe, ext4.
  - The host is shared with other jobs; load average was 3–13 during the runs.
- **Cold cache.** Runs used a transient systemd scope with `MemoryMax` (page cache is charged to the scope) and `MemorySwapMax=0`, with `fadvise(DONTNEED)` on the bench's own files.
  - The limit was 1 GB for 10^7 and 4 GB for 10^8.
  - The pessimistic variant used RocksDB direct reads with a 256 MB block cache.
  - No global cache drop was used.
- **RocksDB:** the node's `Default` preset without bloom filter; `max_open_files` 256.
- **Baseline.** BASE models what a MuHash node does anyway:
  - a point-get of every input;
  - an update with the real `kaspa-muhash` crate;
  - a write of the batch.
- **T32.** T32 is BASE plus region reads and the tree update.
- **Workload.** Transactions of 1–2 random inputs and 1–2 outputs under a fresh txid, plus a 50→1 consolidation. Two block sizes:
  - 375 changes: today's #90 full-block shape, ≈ 3,750 changes/s at 10 BPS;
  - 4,200 changes: Kaspa input density, ≈ 42,000/s.
- **Prefetch.** "8 threads" means the block's input gets and region reads were prefetched in parallel at a queue depth of about 8.

**Caveats:**
- The database was loaded by SST ingestion, so it starts fully compacted. 3-minute runs see compaction, but not a steady-state LSM with long-lived tombstones.
- T32 kept its own ≈ 1–1.5 GB inside the same memory limit. That leaves it less page cache than BASE, which slightly overstates its overhead.
- There is one host and no client-NVMe or 16 GB machine yet.

### 9.2 Results

**E0. fio, 4K random read, direct I/O:**
- QD1: 12.5k IOPS, p50 72 µs, p99 157 µs;
- QD32: 306k IOPS, p50 91 µs, p99 262 µs.

**E1. 10^8 UTXOs, cold (4 GB), leaf-hash cache on:**

| Mode | BASE µs/change | T32 µs/change | T32 extra | T32 changes/s | T32 block p50 / p99 / max |
|---|---:|---:|---:|---:|---|
| 8 threads, 4,200 changes/block | 10.97 | 45.40 | +34.4 | 22,029 | 184 / 262 / 352 ms |
| 8 threads, 375 changes/block | 18.0 | 52.8 | +34.8 | 18,945 | 19 / 29 / 51 ms |
| 1 thread, 4,200 | 76.3 | 279.4 | +203 | 3,579 | 1,136 / 1,807 / 2,138 ms |
| 1 thread, 375 | 92.9 | 284.4 | +192 | 3,516 | 100 / 210 / 333 ms |
| 8 threads, 50→1 consolidation | 22.2 | 50.0 | +27.8 | 20,000 | 209 / 265 / 345 ms |
| 8 threads, direct reads + 256 MB cache | 43.0 | 122.9 | +80 | 8,138 | 514 / 579 / 614 ms |
| 8 threads, warm | 9.62 | 29.36 | +19.7 | 34,063 | 121 / 152 / 183 ms |

- Disk read per change (8 threads, 4,200): BASE ≈ 3 KB, T32 ≈ 10 KB.
- At 10^7 with a 1 GB limit, about 65% of the database fits in cache: BASE 10.0 vs T32 30.5 µs per change (8 threads, 4,200 changes per block).
- After the 10^7 runs the incremental root was compared twice with `root_from_sorted_entries` and matched. No such comparison was run at 10^8.

**E2. Full rebuild from the flat store, cold, S = 32, 10^8:**

| Variant | 8 threads | 1 thread | Peak RSS |
|---|---:|---:|---:|
| Leaf cache on | 11.2 s | 75.5 s | ≈ 0.9 GB |
| Leaf cache off | 14.4 s | 112.8 s | ≈ 0.9 GB |

- Tree in memory at 10^8: 4.38M nodes (1.40·N/S), 701 MB; with S = 64, 340 MB.
- Rebuild at 10^7: 1.3–1.8 s on 8 threads.

**E3. Fairness control: the current #90 hash-keyed node store, bloom filter plus 1 GB cache, 10^7:**
- warming cache: 888 µs per change (1,126 changes/s);
- cold: did not finish in 1,581 s; lower bound > 5.3 ms per change (< 190 changes/s).

v2 is about 29× faster in the warm-ish case and at least 170× faster cold. **The current #90 store cannot serve Mainnet:** at 10^7 UTXOs with a cold cache it falls 20× behind today's full-block load.

**E4. Hash cost on x86 (ns per hash):**

| Construction | Leaf 95 B | Branch 66 B |
|---|---:|---:|
| Keyed BLAKE2b-256 (current) | 200–209 | 202–204 |
| Personalization | 108 | 103–107 |
| Unkeyed + 16-byte ASCII prefix | 106–108 | 105–109 |
| SHA-256 with SHA-NI | 70 | 71 |

Estimated effect of switching, recomputed from hash counts:
- 6–8% per change cold;
- 9–13% warm;
- 13–24% on a single-thread rebuild.

### 9.3 What the numbers mean (reviewer's analysis, corrected after the critique in §9.12)

1. **Parallel prefetch is mandatory.**
   - Single-threaded, T32 misses even today's 3,750 changes/s at 10^8 cold.
   - With 8-thread prefetch, today's full blocks take 19 / 29 / 51 ms (p50 / p99 / max) inside the 100 ms interval.
2. **The right reference is Kaspa's real churn, not "Kaspa input size in a Qaspa block".**
   - Qaspa raised `max_block_mass` from 500,000 to 2,000,000 (`params.rs:604`). The 4,200 changes per block used above is a Kaspa-sized input in a block four times larger.
   - Kaspa's own worst case is roughly 450–1,300 changes per block. This is the reviewer's estimate from Kaspa's compute and transient mass, unverified.
   - At 4,200 changes per block, T32 takes 184 ms per block at p50 cold: slower than real time.
3. **Margin and catch-up.**
   - At catch-up speed v (multiple of real time), a backlog T clears in T/(v − 1). At 2× a 30 h backlog therefore takes 30 h, not 15 h. The earlier figure was wrong.
   - The target is at least 4× headroom for the UTXO layer at p99 on minimum hardware (8 cores, client NVMe, 16 GB), including the template factor of §9.5.
   - Signature verification, GHOSTDAG, block-body writes and the second pruning-point UTXO copy also need CPU and I/O.
4. **Floor F, aggregate form.**
   - A transaction's mass-counted size is `max(actual size, F × (inputs + outputs))`, for compute and transient mass.
   - This gives the same per-block bound as a per-element floor, but leaves normal payments unaffected.
   - With ≈ 500 KB of transient-mass bytes per block (2,000,000 / 4), **provisional F ≈ 1,000 bytes**, so ≤ 500 changes per block (5,000/s).
   - That is close to Kaspa's real worst case and about 4× headroom for non-mining nodes on the measured host (500 × ≈ 53 µs ≈ 26 ms).
   - The final value is 1,000–2,000, depending on §9.11.
5. **What F ≈ 1,000 costs users:**
   - **Normal ML-DSA-87 payment:** unaffected; ≈ 7.47 KB is above 3 × 1,000.
   - **ML-DSA-87 group consolidation with 2 outputs:** ≈ 22 extra inputs per standard transaction (3 today). Each consolidated input costs ≈ 7× less than an input with its own witness.
   - **Hybrid vault group:** ≈ 22 extra inputs. Its large witness already covers the floor.
   - **Batch outputs:** about 1,000 bytes of mass per output, about 7.5× cheaper per recipient than separate payments.
6. **Changing F later needs coordinated activation either way.**
   - Raising F invalidates blocks from non-upgraded miners, and descendants of invalid blocks are rejected (`pre_ghostdag_validation.rs:72-74`).
   - So start conservative, and lower F at a planned upgrade once the node uses QD32 prefetch (`MultiGet`/io_uring) and a parallel tree update. The ≈ 50k changes/s estimate for that configuration is unverified.
   - Set F once at genesis to the T32-calibrated value, whichever commitment launches. A later T32 activation then does not change fee economics.
7. **Kaspa reference points [P]:**
   - ≈ 65.9M UTXOs at the mainnet pruning point (sync measurement in rusty-kaspa PR 1148, merged 14 Oct 2026).
   - Kaspa's 10 BPS guide gives a minimum of 8 cores, 16 GB and a 256 GB SSD; recommended 12–16 cores, 32 GB and 512 GB.
   - 10^8 UTXOs is a realistic horizon. On minimum hardware the flat store (≈ 8–13 GB) does not fit in RAM, so cold is the normal case.

### 9.4 Memory attack by txid grinding

From the adversarial analysis and simulation, with S = 32. [Proven] marks proofs; the ρ values are simulated.
- The prototype's in-memory set is a pure function of the key set: node iff more than S leaves, no hysteresis.
- [Proven] One insertion adds at most one node. The ceiling is therefore 1 node (160 B) per attacker UTXO.
- Practical attacks reach these extra nodes per attacker UTXO (ρ):
  - ≈ 0.20 by clustering, with seconds of grinding;
  - ≈ 0.45 with a comb on top, with hours of GPU time;
  - ≈ 0.53 with about 2 days at 10^10 hashes/s;
  - ρ ≥ 0.6 is infeasible.
- Honest keys give ρ ≈ 0.044.
- Extra RAM with 10^8 attacker UTXOs: 3.2 GB (clusters), 7.2 GB (comb), 8.5 GB.
- The attacker cost is assumed from KIP-9 with 1 coin per output: ≈ 14 h of full blocks and 10^8 coins locked (not burned).
- On 16 GB nodes this is a real lever.

**Mitigation (non-consensus; the root is unchanged; ≈ 150–200 lines):**
- Keep only frontier and binary nodes in memory.
- A chain (one big and one small child) becomes a 40-byte gap slot in its parent and is recomputed with two range reads.
- [Proven] The bound is ≤ 2M/(S+1) nodes, ≤ 9.7 B per UTXO, for any grinding budget. That is ≈ 1 GB worst case at 10^8 including honest nodes.
- Simulated ρ under attack: 0.006–0.010.
- Cost: on attacked paths an update reads 45–60 rows (max ≈ 110) instead of ≈ 32; honest paths average about 5 extra rows.
- **This mitigation is mandatory.**

Other CPU limits:
- The in-memory path grows only as log2 of the grinding budget (46 at 1.7·10^13 hashes); the hard limit is 288.
- Between blocks a region never holds more than S leaves.
- Worst-case per-update CPU is ≈ 1.6× honest.

### 9.5 Revised physical design (corrected after §9.12)

1. **The base tree is the state of the sink, the last committed chain block.**
   - Base = the flat store (virtual) plus an ordered overlay of the reversed virtual mergeset diff. The overlay is bounded by one mergeset.
   - Base == committed state is a checked invariant:
     - on start, the rebuilt root is compared with the stored root;
     - while running, the self-check of item 2 in §9.6 compares them.
   - Avoiding stale-branch bugs (Erigon 24711 and 26438, Reth 22118 and 26499) now depends on the correctness of the `UtxoDiff` algebra and of copy-on-write. Structure alone does not guarantee it.
2. **Versions are chained.**
   - For each new chain block, v_i = v_{i−1} + diff_i. The verified version is promoted into the base.
   - At most 2–3 versions live at once: base, candidate, template holder.
   - Reorgs discard versions back to the split point.
   - Long resolves (IBD after the pruning point, deep reorgs) never rebuild from the base for each block. Such a resolve walks the whole chain in one pass with no chunking (`processor.rs:465-529`). The fix is either chunked commits or version chaining with an incremental ordered overlay.
3. **The ordered overlay is maintained alongside `with_diff_in_place`.**
   - `UtxoCollection` is a `HashMap` (`utxo_collection.rs:5`), so the region reads need an ordered key index.
   - Do not re-sort it per version.
4. **The virtual root is computed only for templates,** once per virtual change, and cached.
   - The T32 leaf includes the DAA score (`UTXO_RECORD_CODEC_NAME`, `state_commitment.rs:20`).
   - New outputs receive the point-of-view DAA score (`utxo_validation.rs:163`).
   - Diff algebra cancels an add and a remove only when the DAA scores are equal (`utxo_diff.rs:87-115`).
   - So every output of the virtual mergeset changes its leaf whenever the virtual changes. Mining nodes pay about one virtual mergeset of re-hashing per virtual change; non-mining nodes do not.
   - The earlier claim that each change is hashed about once was wrong for outputs. The factor is ≥ 2 on mining nodes. Inputs do cancel.
5. **Above a size threshold, use a reference rebuild of flat plus overlay** (11–14 s at 10^8 on 8 threads), asynchronously.
6. **Parallel region prefetch** (see §9.3).
7. **Gap slots** (see §9.4).
8. **No leaf-hash cache at launch.** Add it only if profiling asks for it.
9. **Scans with `fill_cache = false`.** Rebuilds, self-checks and pruning-point checks read 8–13 GB. This keeps scan blocks out of the RocksDB block cache only. Buffered reads still fill the OS page cache, so the node's working set, which competes with the second pruning-point UTXO copy for RAM, can still be evicted. A separate page-cache control (for example direct reads for scans) needs evaluation.
10. **Memory:**
    - base ≈ 0.7–1.0 GB at 10^8;
    - live versions are bounded by their path copies;
    - measure RSS during IBD.

### 9.6 Revised safety design (corrected after §9.12)

1. **Two-implementation check before any disqualification.**
   - On `BadUTXOCommitment`, recompute the candidate root with a second, deliberately simple code path. It uses the reference function over the touched regions merged with the overlay, combined up the touched paths, with untouched hashes taken from the verified base. Its cost is ∝ |diff|.
   - If they agree, the incremental update path is unlikely to be at fault. Both paths reuse the untouched hashes of the base, so agreement does not prove the base: a stale cached hash would mislead both. Final disqualification therefore needs a full rebuild, or an independent check of every reused hash. That cost is not ∝ |diff| and is not measured here.
   - If they disagree, it is our bug:
     - the block becomes **pending in memory**, together with every chain descendant;
     - a full rebuild runs asynchronously on a snapshot, without holding the virtual lock;
     - nothing is persisted until the rebuild resolves it.
   - Today a skipped selected parent makes `processor.rs:466-472` persist `StatusDisqualifiedFromChain` on descendants, so this needs an explicit pending status. A time-based budget can be drained by one junk block per 10 minutes (≈ 1/6000 of hashrate). Re-check pending blocks only once per base generation, with a skip set pruned by finality.
2. **Check the commitment last.**
   - Today it is the first check (`utxo_validation.rs:212-216`).
   - Moving it after the other UTXO-context rules makes cheap junk fail on deterministic rules first.
3. **Background self-check on a deterministic schedule.**
   - Schedule by DAA score, so all nodes check at the same logical point.
   - Low priority, `fill_cache = false`.
4. **Divergence policy: the reference algorithm is the specification.**
   - On divergence:
     - stop serving templates;
     - log at critical level;
     - rebuild in place;
     - re-verify chain blocks since the last verified checkpoint.
   - On start, trust the rebuilt root and log critical instead of refusing to start.
   - A global incremental bug that already put wrong roots in headers is a consensus incident. It needs a coordinated release whichever policy is chosen. The deterministic schedule makes every node reach the same conclusion at the same point.
5. **Unconditional pruning-point rebuild check** at every pruning-point move, with an error path.
6. **Tests:**
   - differential fuzzing against `root_from_sorted_entries` with adversarial structures;
   - reorgs to finality depth;
   - an IBD run with ≥ 10^5 chain blocks;
   - a mergeset burst at `mergeset_size_limit`;
   - crash injection at each commit step;
   - the regression "no non-canonical data after a reorg".

### 9.7 Attack surface of the new layout (reviewer's analysis, corrected after §9.12)

| Attack | Attacker cost | Effect without mitigation | Mitigation | Residual |
|---|---|---|---|---|
| Memory amplification by txid grinding | 10^8 UTXOs (≈ 14 h of full blocks, coins locked) plus GPU hours | +3–8.5 GB RAM | Gap slots; proven bound | ≈ 1 GB per 10^8 UTXOs; growth priced by KIP-9 |
| Flooding with scattered UTXO changes | Fees for full blocks | Cold blocks of 184 ms at 4,200 changes; nodes fall behind | Aggregate floor F ≈ 1,000–2,000 and parallel prefetch | ≈ 4× headroom on the measured host; minimum hardware to measure |
| Mergeset burst at `mergeset_size_limit` = 248 blocks (`bps.rs:75-76`) | Withholding ≈ 25 s of network hashrate, plus fees | One chain block carrying up to 248 × 500 changes. ≈ 6 s on all nodes at once; Kaspa has the same shape with cheaper hashing | Asynchronous reference rebuild above the threshold; parallel update | Occasional multi-second stall; to test |
| Junk blocks with a bad commitment to drain the confirmation budget | Valid PoW: one block per 10 min is ≈ 1/6000 of hashrate | With a time budget, descendants of a skipped honest block get persisted as disqualified (`processor.rs:466-472`) | Two-implementation check, pending status, commitment checked last (§9.6) | A full rebuild before final disqualification, so cost is not ∝ diff |
| Synchronous confirmation stalls | The same junk block reaches every node | 14 s stale templates everywhere if the rebuild runs under the virtual lock | Asynchronous on a snapshot | None material |
| Exploiting an incremental bug to poison header roots | A real bug must exist | Roots that differ from the spec; new nodes cannot sync | Fuzzing, base invariant, deterministic self-check, divergence policy | Ordinary consensus-bug risk |
| Deep reorgs or long IBD resolves | Hashpower bounded by finality; IBD is natural | Rebuilding versions from the base per block (quadratic) | Version chaining or chunked commits | To test with ≥ 10^5 chain blocks |
| Page-cache eviction by scans | None (self-inflicted) | Rebuild or self-check evicts the working set | `fill_cache = false` for the RocksDB block cache; a separate OS page-cache control to evaluate | OS page-cache eviction until measured |
| Deep-path grinding (combs) | 2^L hashes for depth L | ≈ 1.6× honest CPU; path ≤ 288 | Bounded by structure | None material |
| Hot-region stuffing | Cheap grinding | None: regions split by count | Built in | Measured as the easy case |
| Disk corruption | — | Wrong hashes | RocksDB block checksums turn it into an error | Same as Kaspa |
| Quantum forgery of a UTXO snapshot | Discrete-log break | MuHash forgeable | T32 relies on BLAKE2b collision resistance (2^128) | — |

Opportunity: T32 also allows chunk-level Merkle proofs for the pruning-point UTXO import, so a bad peer can be rejected early. This is a later protocol feature, not consensus.

### 9.8 Hash construction: correction of §8.3

**Recommendation: keep keyed BLAKE2b-256.**
- It is Kaspa's convention [P]: `blake2b_simd::Params::new().hash_length(32).key(domain)` in `crypto/hashes/src/hashers.rs`.
- Every BLAKE2 implementation supports it, including Go `x/crypto/blake2b` and RFC 7693.
- The vectors already exist.
- A switch saves only 6–8% per change cold and 13–24% on a single-thread rebuild.

| Option | Reliability | Confidence | Lines | Notes |
|---|---:|---:|---:|---|
| **Keep keyed (recommended)** | 9 | 8 | 0 | — |
| Unkeyed + fixed ASCII domain prefix in the message | 9 | 7 | 50–150 + vectors | Precedents: RFC 9162 `0x00`/`0x01` [P], Sia BLAKE2b leaf/node prefixes [P]. The best alternative if the gain is wanted |
| Personalization | 8 | 6 | 50–150 + vectors | Not recommended (see below) |
| SHA-256 | — | — | — | Fastest with SHA-NI (70 ns), but a new hash family is not justified by this gain |

Why personalization is not recommended:
- Go `x/crypto/blake2b` has no salt or personalization [P].
- RFC 7693 leaves the parameter-block options undefined [P].
- The BLAKE2 paper notes theoretical IV-precomputation multicollisions for salt and personalization, while calling the effect "negligible" [P].
- Zcash ZIP-244 uses it [P], so it is sound. It is just less portable.

### 9.9 Revised code volume (corrected after §9.12; ±30%)

| Component | New | Removed |
|---|---:|---:|
| v2 core as in §8.4 | +1,100 | −1,260 |
| Base at sink, version chaining, ordered overlay index | +350–500 | — |
| Parallel region prefetch | +200 | — |
| Gap slots (attack bound) | +100 | — |
| Two-implementation check, pending status, async rebuild, commitment-last | +250–450 | — |
| Self-check schedule, divergence policy, start cross-check | +100–200 | — |
| **Production** | **≈ +2,100–2,800** | **≈ −1,260** |
| Tests (fuzzing, IBD ≥ 10^5 blocks, mergeset burst, crash injection, reorg residue) | ≈ +1,300–2,000 | ≈ −660 |
| **Total** | **≈ +3,400–4,800** | **≈ −1,920 (net ≈ +1,500–2,900)** |

Two further items:
- Activating T32 after a MuHash launch adds ≈ 150–250 lines: an activation DAA score and a one-time rebuild.
- The floor F lives in the groups package (300–800 lines with the other limits; [signature groups](SIGNATURE_GROUPS_AND_TRANSACTION_SHAPE_2026-12-18.md) §6).

### 9.10 Options after the cold measurements and the critique

| Option | Reliability | Confidence | Lines |
|---|---:|---:|---:|
| **C+. MuHash at launch. T32 v2 is built and soaked on the rehearsal Testnet. It goes live at genesis if it passes the §9.11 gates before the Mainnet freeze, otherwise at the first planned upgrade together with the vault. F is set once at genesis to the T32-calibrated value. (Recommended)** | 8 | 7 | ≈ 0 before launch plus the F constant; T32 ≈ +3,400–4,800 / −1,920 on its own schedule; +150–250 for activation |
| A. T32 v2 at genesis unconditionally | 6 (7–8 after the gates) | 6 | ≈ +3,400–4,800 / −1,920 before genesis |
| C. MuHash at Mainnet; T32 "later" with no gate or target | 6 | 7 | 0 |
| D. #90's current store | 1 | 9 | 0; fewer than 190 changes/s cold at 10^7 |

Why C+ is recommended:
- It keeps new consensus-critical code off the launch path unless it is proven in time. That is the owner's MVP-first direction.
- A switch after launch costs one coordinated activation. That activation is already planned for the vault.
- The quantum risk to MuHash snapshots lasts only between launch and activation. No cryptographically relevant quantum computer is expected in that window, but none is ruled out either.
- The header field stays 32 bytes in both cases.

### 9.11 Gates before T32 goes live (Mainnet or planned upgrade)

1. The P0 fixes of §9.12 are designed, implemented and reviewed:
   - base at sink;
   - pending status and two-implementation check;
   - version chaining for long resolves.
2. An adversarial-structure cold benchmark: gap slots, comb paths and floor-bound worst-case blocks.
3. A long soak (hours) on a steady-state LSM built by normal writes, not SST ingestion.
4. A client-NVMe machine with 8 cores and 16 GB, showing ≥ 4× UTXO-layer headroom at p99, including the template factor.
5. The real per-change factor in the node, on mining and non-mining nodes.
6. An IBD run with ≥ 10^5 chain blocks, and a mergeset-burst test.
7. Then fix the final F, in the range 1,000–2,000.

### 9.12 Independent critique (19 Dec) and what changed

An adversarial review of the first draft of this section found three blocking problems. All three were confirmed against the code.

1. **"Net diff ≈ empty, each change hashed once" was wrong for outputs.**
   - The T32 leaf includes the DAA score, outputs take the point-of-view DAA score, and the diff algebra cancels only when the DAA scores are equal.
   - Fixed in §9.5: base at sink, virtual root only for templates, template factor ≥ 2 on mining nodes. F was raised accordingly.
2. **A non-persisted skip still persisted disqualification of descendants, and a time-based confirmation budget was cheap to drain.**
   - Evidence: `processor.rs:466-472`; the commitment is checked first.
   - Fixed in §9.6: pending status, two-implementation check, commitment last.
3. **Long resolves would rebuild versions from the base for every chain block.**
   - Fixed in §9.5: version chaining or chunked commits.

Other corrections:
- the wrong Kaspa-parity reference (Qaspa's block mass is 4× Kaspa's);
- the catch-up arithmetic (T/(v − 1));
- ambiguous per-element vs aggregate floor (now aggregate);
- an overstated "by construction" claim;
- missing attack rows (mergeset burst, synchronous stalls, cache eviction);
- the code volume, now ≈ +3,400–4,800 instead of +2,480;
- the reliability of unconditional genesis T32, now 6 instead of 8.

The hash recommendation was confirmed.

The Testnet decision (MuHash) is unchanged. The Mainnet commitment, the value of F and approval of the T32 v2 design remain owner decisions.

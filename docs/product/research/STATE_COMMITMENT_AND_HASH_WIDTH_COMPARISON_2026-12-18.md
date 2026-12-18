# UTXO state commitment and hash width — comparison (18 Dec 2026)

**2026-12-18 — owner-requested research, not a protocol activation.** The owner asked for a deeper comparison before settling on T32: how other networks commit to state, whether a wider tree (T48/T64) is better, and what the costs are. Supersedes §5 and §7 of the same-day [decision review](PQ_SUITES_STATE_SCALE_DECISION_REVIEW_2026-12-18.md) where they differ. Existing decisions (MuHash for the nearest Testnet; Mainnet open) are unchanged. Background: [Millennium QuHash assurance (14 Dec)](MILLENNIUM_QUHASH_ASSURANCE_2026-12-14.md), [UTXO commitment decision evidence (7 Dec)](UTXO_COMMITMENT_DECISION_EVIDENCE_2026-12-07.md).

**Method.** Read-only code audit of PR #90 `2985c982ce27937e74a0f509d73a0b0e0cab8a5b` and its CI logs/artifacts, web primary sources, and an independent adversarial critique. Evidence labels: **[P]** primary, **[S]** secondary, **[NF]** not found. Analysis paragraphs are the reviewer's.

## 1. Decision-facing summary (reviewer's analysis)

| Question | Recommendation | Reliability | Confidence |
|---|---|---:|---:|
| Logical structure | Canonical binary Patricia tree (the T family). Not MuHash, ECMH, LtHash, QuHash or an append-only (QMDB-style) log | 8 | 7 |
| Width | **Keep 256 bits (T32)** and state the system level honestly. Widening only the root does not raise system security; the ASIC-compatible PoW binds every header through a 32-byte pre-PoW hash | 7 | 7 |
| Performance | **Superseded by §8:** a prototype of a new physical design (flat UTXO store as authority, upper tree as an in-memory rebuildable cache) is 10–20× faster than the current store and matches the reference root | 8 | 7 |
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

**Hash personalization** (consensus, before genesis): reliability 8, confidence 7. 50–150 lines plus vectors.

The Testnet decision (MuHash) is unchanged. Whether to use T32 on Mainnet stays an owner decision, after the measurements in §8.6.

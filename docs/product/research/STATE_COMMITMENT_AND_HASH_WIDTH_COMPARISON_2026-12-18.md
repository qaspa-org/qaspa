# UTXO state commitment and hash width — comparison (18 Dec 2026)

**2026-12-18 — owner-requested research, not a protocol activation.** The owner asked for a deeper comparison before settling on T32: how other networks commit to state, whether a wider tree (T48/T64) is better, and what the costs are. Supersedes §5 and §7 of the same-day [decision review](PQ_SUITES_STATE_SCALE_DECISION_REVIEW_2026-12-18.md) where they differ. Existing decisions (MuHash for the nearest Testnet; Mainnet open) are unchanged. Background: [Millennium QuHash assurance (14 Dec)](MILLENNIUM_QUHASH_ASSURANCE_2026-12-14.md), [UTXO commitment decision evidence (7 Dec)](UTXO_COMMITMENT_DECISION_EVIDENCE_2026-12-07.md).

**Method.** Read-only code audit of PR #90 `2985c982ce27937e74a0f509d73a0b0e0cab8a5b` and its CI logs/artifacts, web primary sources, and an independent adversarial critique. Evidence labels: **[P]** primary, **[S]** secondary, **[NF]** not found. Analysis paragraphs are the reviewer's.

## 1. Decision-facing summary (reviewer's analysis)

| Question | Recommendation | Reliability | Confidence |
|---|---|---:|---:|
| Logical structure | Canonical binary Patricia tree (the T family). Not MuHash, ECMH, LtHash, QuHash or an append-only (QMDB-style) log | 8 | 7 |
| Width | **Keep 256 bits (T32)** and state the system level honestly. Widening only the root does not raise system security; the ASIC-compatible PoW binds every header through a 32-byte pre-PoW hash | 7 | 7 |
| Performance | T32 is materially slower than MuHash today; treat it as an engineering problem with a measured plan before freeze, not as solved | 7 | 6 |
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

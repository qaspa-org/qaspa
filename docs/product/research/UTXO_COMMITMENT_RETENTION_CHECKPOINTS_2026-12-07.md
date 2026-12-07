# RQ-01 — DAG version retention, bounded GC and checkpoint/replay tradeoff (2026-12-07)

**Research, not selected consensus.** RQ-01 / R21 / D19 / P0-15. Supplements [native snapshot comparison](UTXO_COMMITMENT_NATIVE_SNAPSHOT_2026-12-07.md), [MuHash/recovery reference](UTXO_COMMITMENT_MUHASH_RECOVERY_2026-12-07.md) and [streaming IBD](UTXO_COMMITMENT_STREAMING_IBD_2026-12-07.md). Observation master da52c26d4758d6c59377d2dc4030c85aeed44e4f, Core #33 pinned HEAD 7697a66569d52761151e3698cc835c61017a193f. No active owner branch or production protocol changed.

## 1. Why actual retention depth matters

At the pinned Core source, consensus/core/src/config/constants.rs:69–76 defines finality duration 43,200 s, pruning duration 108,000 s and merge-depth duration 3,600 s. config/bps.rs:89–106 computes the pruning depth as max(BPS*108,000, finality+2*merge depth+4*mergeset limit*K+2*K+2). At 10 BPS the nominal minimum is 1,080,000 units of block depth, not a 100- or 1,000-block version window. Actual retained UTXO-valid states are not inferred from this depth; archival mode, pruning configuration, DAG shape, accepted blocks and state availability matter.

- consensus/src/pipeline/virtual_processor/processor.rs:436,479–494 persists the selected-parent accumulator and then per-block diff/state/status together. Virtual commit separately publishes its derived state. 
- consensus/src/model/stores/utxo_multisets.rs stores a normalized Uint3072 keyed by block hash; its 384-byte mathematical payload is not a disk usage measurement.
- consensus/src/pipeline/pruning_processor/processor.rs:144–194 recovers pruning-set cursor before pruning; 199–241 advances pruning point and retention root (archival may retain); 245–284 updates pruning UTXOs and verifies commitment; 447–550 drops specific old block records including accumulator, diff and acceptance data; 581–585 advances retention checkpoint after work. Actual pruning ownership and eligible roots must drive commitment retirement. Never retire solely because a block left the currently selected chain or because a wall-clock TTL expired.
- Existing DB/preset provides RocksDB and compaction infrastructure. Do not add a second lifecycle, permanent index or independent pruning authority for a research candidate. If content-addressed immutable nodes are selected, map roots and reclamation into the existing store/pruning ownership; protect active readers and pruning/snapshot roots.

For sensitivity only: at 1.08 million hypothetical retained roots, 384 bytes/root is 414.72 MB of normalized MuHash payload. If a tree really retained 660 new nodes/root at ~155 bytes/node (close to one synthetic workload below), a naive linear extrapolation would be about 110.5 GB of logical node data. This is **not** a predicted Qaspa database size, not a same-workload whole-node comparison, not actual retained root count, and ignores deduplication/compaction/reclamation and existing diffs. It demonstrates why long retention, actual accepted block shapes and storage design can dominate the earlier hot-path comparison. Avoid selecting per-block full-version persistence before measuring it.

## 2. Immutable reference-count retention experiment

[Source](fixtures/utxo_trie_retention_spike.py), [raw results](fixtures/trie_retention_results.json). Python 3.13.5, seed 20261207, x86_64, assertions enabled. Same synthetic full records and experimental Patricia hash format. Content-addressed nodes model serialized branch/leaf payload, 48-byte digest key, hypothetical 8-byte reference counter, named roots. Each retained version pins its root; only a newly inserted node acquires child-edge references. Releasing a root iteratively cascades only through zero-reference nodes. Independent full reachability/incoming-edge audit rehashes each stored node, checks exact counts, bytes, no leaked/unreachable nodes. Two branches from same exact parent; deterministic DAA replacements, bounded rolling window, independent rebuild/set checks, duplicate-state root aliases, reader pin survives dropping original parent, reorg to B, final tip-only and full release. No real GHOSTDAG, locks, RocksDB, crashes or valid transactions.

| UTXOs | Depth per branch | pairs/block | retained versions/branch | base MB | peak MB | after dropping A MB | mean newly persisted nodes/block |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 10,000 | 1,000 | 1 | 100 | 3.070 | 4.858 | 3.969 | 14.606 |
| 10,000 | 100 | 32 | 100 | 3.070 | 17.377 | 10.268 | 462.130 |
| 100,000 | 128 | 32 | 128 | 30.700 | 56.882 | 43.817 | 660.457 |

2,456 modeled block transitions, 34 audits, all PASS. Every retained same-state alias inserted zero nodes; after releasing all historical roots, only 2N-1 nodes remained for current nonempty tree; after releasing final tip, zero. Total created/deleted nodes equal in each row (49,211 / 112,425 / 369,076). Maximum cascade 19,999 / 19,999 / 199,999 nodes respectively, includes deliberately dropping final whole tree, not an observed normal single-block pruning cost. This establishes need to bound work per reclamation transaction and resume idempotently. Whole experiment exit 0, elapsed 27.84s and peak RSS 385,852 KiB includes Python structures and independent oracles, not production node RAM. Bytes are logical serialized model estimates, including duplicate full-record leaves, excluding named-root mappings, WAL/LSM, indexing, existing UTXO data, fragmentation and transient candidate allocation. Do not add to existing DB costs without measuring overlap.

## 3. Periodic checkpoint and exact selected-parent replay

[Source](fixtures/utxo_trie_checkpoint_spike.py), [raw results](fixtures/trie_checkpoint_results.json). Identical deterministic workload across four strategies: 10k UTXOs, 2 branches x 256 blocks, 32 pairs/block, including metadata replacements. Independently generate all full-record diffs; every branch's full root sequence must equal interval=1 control. Retain exact checkpoint roots and both tips; reconstruct historical queries from nearest checkpoint **on the same selected-parent branch**, replay every intervening per-block diff, verify every intermediate root. 62 queries per row, boundary plus seeded random. No real chain selection, storage IO or concurrency.

| Checkpoint interval | pinned roots | tree logical MB | reduction vs every block | total replay blocks across 62 queries | maximum replay |
|---:|---:|---:|---:|---:|---:|
| 1 | 513 | 39.679 | 0% | 0 | 0 |
| 16 | 33 | 21.508 | 45.8% | 376 | 15 |
| 64 | 9 | 13.517 | 65.9% | 1,432 | 63 |
| 128 | 5 | 10.283 | 74.1% | 3,480 | 127 |

All 248 historical queries matched. All four 514-entry root lists (base duplicated across two branch lists) agreed. Raw full diff payload 3,112,960 bytes and illustrative root+parent 32,768 bytes common to each scheme, **separate** from tree bytes. All roots were reclaimed at end. The checkpoint scheme does not avoid computing the commitment of every block, and does not reduce the actual native block/transaction validation work. Interval=64 is an experimental point, not a selected constant. Real DAG replay needs arbitrary selected-parent lookup and bounded reconstruction, not global block-height modulus; checkpoints chosen without knowing future forks, retained eligible parent/tip/IBD roots, exact input availability, crash-safe metadata and pruning dependencies. A root digest is not enough to resume if its node records or exact required diffs are missing. Queue would require history-sensitive replay and exact queue checkpoints, not just a canonical live UTXO set. Compare equivalent retention obligations before assigning storage advantage to either.

## 4. Integration contract and tests before deciding a storage variant

Candidate T1: direct all-needed-version persistent trie. Candidate T2: identical trie commitment/consensus bytes, fewer durable checkpoints plus exact replay. T2 is a storage policy alternative, not a second protocol, root or registry. Hot tip/cache is optional only after profiling; don't introduce two authoritative UTXO sets. Qualify F3/F4/F5/F8/F9 with real accepted diffs and actual retention horizon:

1. Root publication atomic with corresponding nodes, per-block delta and status. Failed/cancelled candidates never expose active root. Reused digest must bind the same immutable encoding.
2. Retain parents, current virtual, pruning snapshot and any other required checkpoint/readers according to existing DAG lifecycle. Alias/duplicate publication idempotent; a branch switch alone cannot authorize deletion.
3. Verify reconstruction from exact ancestor and all necessary accepted deltas, including mergeset conflicts, DAA replacement, coinbase/maturity, transient add/spend, alternate branch and reorg depths 1/100/1000. Missing/corrupt checkpoint/diff fails closed; don't silently accept a root-only state.
4. GC uses bounded work, durable cursor or equivalent idempotent batch semantics. Crash before/after batch, repeated restart, concurrent reader and root recreation, orphan candidate, refcount over/underflow and cache coherency. Never skip needed deltas before checkpoint is durable. Separate process interruption and machine power-loss guarantees.
5. Native measurements: realistic UTXO sizes, block shapes and fork/tip distribution, actual horizon and archive policy, 1/4/8 workers, checkpoint miss/GC p95/p99, commit write amplification, WAL, disk growth, compaction stalls, RSS, lock hold, reorg latency, IBD and long sustained 10 BPS. Compare same real MuHash control, queue with exact journal and trie T1/T2. A full replay after every block is not an acceptable default.

## 5. Decision update (no protocol or checkpoint selection)

All-versions T remains semantically attractive for canonical state but retention is a significant engineering risk. Checkpoint/replay shows a measurable mitigation with new replay and GC obligations; no improved reliability score from this model. T1 and T2 use same root format. Keep existing Q/T and M0/M1 decision matrix; T2 is a storage variant to test, not additional mandatory implementation. Rough **incremental experiment**, not production estimate: a native matched checkpoint/replay comparator could be 300–700 LOC and tests 200–500 LOC, complexity 6/10, confidence 7/10; production cost only after profiling and chosen root design. Previous T production+tests range 4.5–8k remains an estimate, not a promise; checkpoint replay can change it. Do not implement both as permanent backends by default.

Existing isolated research branch HEAD 3313245e99b6faa23b66e9472eb2fa61c0f6ae93 and native workflow run 47903480502 were queued at start of this work. No duplicate run, changed check, PR merge or new CI requirement. No native Rust, RocksDB or real two-node/GHOSTDAG run performed by these fixtures; F1–F10 production qualification and independent cryptographic review remain open. No active Core/Sync/Mining/Wallet/Services PR is blocked by this additional research.

Reproduce from fixtures directory (assertions enabled):

    python3 utxo_trie_retention_spike.py
    python3 utxo_trie_checkpoint_spike.py

## 6. Matched hash-queue inverse journal and branch replay

[Source](fixtures/utxo_queue_retention_spike.py) · [raw results](fixtures/queue_retention_results.json). Same seed, synthetic full-record replacements, two selected-parent branches as the trie retention/checkpoint workloads in sections 2–3. The journal encodes the pre-update head/tail (96 bytes), operation count (8 bytes), and each event push/pop as one-byte operation flag plus 49-byte event. Full removed/added records remain in the common diff. This is a deliberately straightforward reversible operation log, not an optimized storage schema. Each branch is applied, undone to exact parent, replayed (including exact journal operation equality), and undone again; roots are checked at every transition, full queue/membership oracles at checkpoints. The base and ending event sequences and both indexes must match exactly, not just live-set identity.

| UTXOs | Depth/branch | Pairs/block | Distinct blocks | Mean inverse journal bytes/block | Total inverse journal MB | Base event opening MB |
|---:|---:|---:|---:|---:|---:|---:|
| 10,000 | 1,000 | 1 | 2,000 | 789.575 | 1.579 | 0.490 |
| 10,000 | 100 | 32 | 200 | 20,825.500 | 4.165 | 0.490 |
| 100,000 | 128 | 32 | 256 | 22,313.180 | 5.712 | 4.900 |
| 10,000 | 256 | 32 | 512 | 19,959.762 | 10.219 | 0.490 |

2,968 distinct modeled blocks; **5,936 forward and 5,936 inverse transitions**, 38 full-state checkpoints, 427,343 distinct logged operations; all four workloads PASS. Max recorded journal in 32-pair cases: 22,504 bytes. Exact replay reproduced journals as well as roots. No native DB writes, crash, actual GHOSTDAG or peer interoperability measured. The model retains all journals across two branches; the first trie workload has a rolling window, so direct total-byte comparison for that row is invalid.

At the matched 10k/256/32 workload (section 3), base queue opening + base records + full inverse journal is 11,659,502 logical bytes, versus all-version trie nodes 39,679,433 or checkpoint64 tree nodes 13,516,806 or checkpoint128 tree nodes 10,283,264. All have the same common full diff (3,112,960 bytes) and illustrative root/parent metadata (32,768 bytes) excluded here. **These are different reconstruction/service policies**, not like-for-like random-access or disk benchmarks. The queue's base-only policy may replay up to 256 blocks from base; trie checkpoint64 at most 63 in the modeled branches. Queue numbers exclude additional durable indexes, active queue copies, checkpoint snapshots, allocation metadata, GC and WAL; trie includes duplicated full-record leaves and refcounts but excludes DB effects. Do not conclude that Q is intrinsically smaller than T2 or that T2 is faster to recover. An optimized queue may retain only some inverse journals or reconstruct from exact queue checkpoints; a canonical trie may use a different node layout. These are implementation tradeoffs to measure, not root format changes.

A sensitivity case at 1.08M hypothetical retained blocks times 22,313 bytes/block yields about 24.1 GB of uncompressed inverse-journal payload, not a predicted database size or actual retention requirement. This is in addition to common diffs and the required queue state. It makes long-horizon native storage profiling necessary for Q as well as T. Exact queue history is mandatory for history-dependent roots, but storing every push/pop forever is not necessarily mandatory if replay/recovery policy is qualified. No claim of bounded production resource usage.

Reproduce: `python3 utxo_queue_retention_spike.py` from fixtures with assertions enabled. No new required CI, root selection, consensus changes or PR hold. Keep both candidates in the owner decision set.

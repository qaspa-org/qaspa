# RQ-01 native cross-check and snapshot qualification — 2026-12-07

> **Historical snapshot (8 Dec 2026):** Historical C++/synthetic snapshot study. It remains useful for its original methods and limits, but it is not the current Rust/RocksDB/IBD comparison; see [current decision evidence](UTXO_COMMITMENT_DECISION_EVIDENCE_2026-12-07.md).


**Status: research evidence, not protocol approval.** Existing RQ-01 / R21 / D19 / P0-15; no new gate or replacement consensus. This supplements [the DAG/trie decision study](UTXO_COMMITMENT_DAG_TRIE_DECISION_2026-12-07.md). Stage B payment authorization and independent Core, Sync, Mining, Services and Wallet work retain their existing scopes. Never equate this fixture with native Qaspa E2E, a PQ proof or a demonstrated production vulnerability.

## 1. Provenance and current source contract

Source read at master 8d4bad5c86f9cada400ebfcfc9c2e1563ed2a9b7 and Core #33 exact HEAD 064c6962b9526d29aedc61ced8eab35b1d74a541; Sync #29 HEAD 177cf9c3468b4a876ab1202c91979c2ab6c8e561; Mining #34 HEAD b94630e78e4478fb2c8c546b28c433a1fa2939ee; Services #35 HEAD 5eb8999d422c6b5a84da763d083c804cf539f527; Wallet #37 HEAD 2a1479f3fc25b18d39de5513d0da3411b57244cb. These are observation-time pins, not assurance that each PR passes. The Core virtual/pruning processor paths moved to pipeline/ on the Sync-derived branch.

| Core #33 pinned source | Design consequence |
|---|---|
| consensus/core/src/muhash.rs:49–60; consensus/core/src/utxo/utxo_diff.rs:90–115,224–241 | Full record includes DAA, amount, coinbase, script version and length. Net diff can cancel matching entries and must not be confused with exact cross-block queue history. A new normative ordering and codec remain open. |
| consensus/src/pipeline/virtual_processor/processor.rs:380–442,494,524–577 | Selected-parent state and mergeset validation; per-block commitment versus virtual commit. Queue journal must recover exact parent, not merely apply inverse net diffs; canonical trie needs version retention. |
| same file:1053–1062,1126–1183 | Template takes finalized multiset; pruning import compares against independently trusted header before later state publication. Alternative root changes consensus and snapshot opening, not just storage. |
| consensus/src/pipeline/pruning_processor/processor.rs:225,271,353,434,550,584; consensus/src/processes/pruning_proof/apply.rs:139–159 | Pruning and proof apply write in stages. Snapshot validity and lifecycle must remain explicit across interruption and re-entry. |
| protocol/flows/src/ibd/flow.rs:597–606,674–693; protocol/flows/src/ibd/streams.rs:140–194 | Today receiver downloads UTXO chunks, accumulates MuHash and imports. Queue needs extra authenticated historical opening data, bounded streaming and resume semantics. Canonical trie can reconstruct root from a set without extra historical log but still needs bounded construction, independent header trust and duplicate detection. |
| database/src/access.rs:134–161; database/src/db.rs:43 | Cache changes, batch commit, WAL durability and in-process reader visibility must be qualified separately. Default options alone do not certify every call site or failure mode. |
| consensus/benches/parallel_muhash.rs | Existing Criterion bench aggregates 256 two-input/two-output transactions sequentially or with Rayon; it returns the accumulator, not finalization. It is not a complete UTXO-state update/reorg/pruning benchmark. Include finalize separately and include the same accepted block workload. |

No consensus source was changed. Existing production code uses MuHash. Do not adopt either experimental codec or SHA/BLAKE output width as a result of these tests.

## 2. Independent compiled cross-check

[Native fixture](fixtures/utxo_native_spike.cpp), [cross-check driver](fixtures/utxo_native_verify.py), [raw results](fixtures/utxo_native_results_2026-12-07.json). C++17 GCC 14.2.0 -O3, assertions on, x86_64, libsodium 23 runtime and Python 3.13.5. Reproduces the earlier synthetic BLAKE2b-384 internal / 256-bit outer root format, independent codec, full 288-bit key, immutable path-copy binary Patricia tree and six-step queue. No new crypto primitive, no real valid transaction. Code uses native shared_ptr allocations, strings, hash tables/deque; neither production data structure is optimized. Native code builds each initial set; 2,048 spend/create pairs (4,096 mutations) in each run, affine permutation of sorted keys (7919*j modulo N, distinct for the tested N), not uniform random sampling. Each block sorts removals and adds before timed update. Root calculation included; generation, sorting, output, initial construction and full oracle excluded. Sequential same-host measurements, three repetitions; not controlled hardware benchmark, no concurrency, no disk, no MuHash native timing, no p99 or memory profile. Use raw counters rather than cross-fixture wall-time ratios.

| UTXOs | pairs/block | median trie ms | median queue ms | trie/queue | trie hashes | queue hashes | root pairs verified |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 10,000 | 1 | 49.630 | 23.448 | 2.12 | 58,076 | 33,395 | 6,147 |
| 10,000 | 32 | 42.141 | 15.132 | 2.78 | 56,087 | 31,409 | 195 |
| 200,000 | 32 | 75.786 | 22.083 | 3.43 | 73,420 | 32,768 | 195 |
| 200,000 | 128 | 73.056 | 20.459 | 3.57 | 73,370 | 32,720 | 51 |

12 runs: 6,588 paired roots (13,176 individual roots), exact cross-language equality at initialization and every block; exact hash-call and byte counters; both independent set/root oracles passed. At 200k batch32, 9,457,932 vs 4,129,600 hashed bytes. Third 200k/32 repeat was noticeably slower for both; median and all raw repetitions retained. Native evidence improves confidence that hash count advantage survives compiled hot path, **not** that Qaspa will sustain 10 BPS. No ARM64 or 1M-set result. Different workload from earlier Python table, no direct performance ratio across fixtures. Both use one underlying hash family and share design assumptions; matching output cannot prove crypto or consensus correctness.

## 3. Fresh receiver snapshot and continuation

[Snapshot fixture](fixtures/utxo_snapshot_spike.py), [raw results](fixtures/utxo_snapshot_results_2026-12-07.json). Seed 20261207; each row starts with N 95-byte synthetic records, applies 2,048 replacements including same-outpoint DAA changes, then exports an intentionally shuffled live set. Tree independently rebuilds its same root from the set. Queue rebuilt from set alone does not recover historical root. Queue exports head/tail (48 bytes each), event count (8 bytes) and 49-byte events, plus the existing full records. A fresh importer checks record/event shapes, count bounds, duplicates including same outpoint with different metadata, independent trusted root, link chain and membership consistency, reconstructs both live indexes, and continues from the imported state.

| N | full live records | queue events | extra raw queue bytes | relative to records | negative cases | continuation |
|---:|---:|---:|---:|---:|---:|---:|
| 10,000 | 950,000 | 12,695 | 622,159 | 65.49% | 10 rejected | 128 roots match |
| 200,000 | 19,000,000 | 204,024 | 9,997,280 | 52.62% | 10 rejected | 128 roots match |

20 negative cases rejected, 256 future roots match. Tests include duplicate records/outpoints, count/shape problems, event order and wrong external commitment. **These are in-memory synthetic snapshots**, not serialized wire bytes, bandwidth benchmarks, trusted-header selection, authenticated P2P IBD or disk crash recovery. Excludes framing, chunks, compression, indexes, proofs, journal retention and transport. The model's assumed 2*N+2 event bound is not a newly proved theorem. Production must enforce byte, record, chunk and work budgets before allocation and avoid relying on Python assertions. Record length and allowed script semantics, zero-set behavior, snapshot epoch, cancellation, stale pruning point, resume and invalid peer data need native qualification. Queue history overhead varies with event count and full record length, not a fixed 52.62% for every blockchain.

## 4. Security and root width

Primary read-only references: https://csrc.nist.gov/Projects/Post-Quantum-Cryptography/Post-Quantum-Cryptography-Standardization/Evaluation-Criteria/Security-%28Evaluation-Criteria%29 ; https://csrc.nist.gov/Projects/post-quantum-cryptography/faqs ; https://doc.libsodium.org/hashing/generic_hashing ; https://github.com/facebook/rocksdb/wiki/Basic-Operations ; https://github.com/facebook/rocksdb/wiki/Write-Ahead-Log-%28WAL%29 . NIST compares collision-search cost for 256- and 384-bit hash references as distinct security categories, with circuit/resource assumptions. It does not certify this scheme, BLAKE2b usage, fixed-header second-opening resistance, or the entire chain. A 384-bit inner digest with a 256-bit outer commitment is not automatically a 384-bit collision-binding claim. Preserve distinctions between arbitrary collision, fixed trusted root, many targets, malicious-but-valid blocks and economically constrained attacks. A wider header root changes serialization, P2P, mining/template, RPC, indexer, explorer and old-node handling. Do not silently widen or introduce a second commitment. Explicit root version and public claim need owner and independent cryptographic review.

RocksDB WriteBatch atomicity, process termination with WAL on, machine/power loss with sync policy, and stale in-process caches are separate properties. Test actual Qaspa write options and reopen, not just the prior SQLite model. No production failure was established here.

## 5. F1–F10 evidence and remaining acceptance

| Gate | New evidence | Still required (not run) |
|---|---|---|
| F1 codec | C++/Python source-shaped records and all roots/counters match on x86_64 | Actual Rust codec vectors with bounds, metadata replacements, same-outpoint ordering, ARM64 and normative spec |
| F2 DAG | Fresh exact Core path audit | Actual accepted GHOSTDAG per-block deltas, conflicts, mergeset ordering, rewards, transient outputs and independent oracle |
| F3 reorg | Earlier 3,000 synthetic journal undo/replay; no new real DAG test | Real rollback depth 1/100/1000, exact branch replay, GC/retention/restart |
| F4 durability | Source/WAL distinction clarified | Real RocksDB WriteBatch across all views with process interruption and cache/reopen; machine durability separately |
| F5 IBD | New two-size fresh in-memory import, 20 negative cases, 256 continuation roots | Two real nodes, authenticated header + pruning snapshot, chunk order/byte bounds, stale epoch, restart/resume, replay comparison |
| F6 crypto | NIST scope/width clarified | Independent state-binding argument and review; no proof from fixtures |
| F7 performance | 12 compiled single-thread runs, exact cross-language hash counts | Actual Rust MuHash, queue and trie, identical accepted-block workloads, root finalization, 1M records, 1/4/8 threads, ARM64 and controlled p50/p95/p99 |
| F8 resource | Measured raw queue snapshot payload only | Real DB bytes/write amp/WAL/compaction/RSS/GC/lock hold, 10 BPS sustainable profile |
| F9 growth | Raw extra 49-byte/event and 104-byte metadata formula in fixture | Long history, pruning/replay and operational budget; real script sizes, compression and throughput |
| F10 protocol | Current source and old header trust/IBD mapped | Choose root semantics and width, genesis/upgrade, old node rejection, rollback and release contract |

All F1–F10 remain open as production qualification, even where research evidence improved. No rustc/cargo or RocksDB runtime in local environment; GCC/libsodium available. No CI workflow was added, no required checks changed, no production E2E or independent crypto review claimed. F1/F2/F3/F4/F5/F6/F10 matter before choosing/releasing a full-PQ state promise; F7–F9 inform engineering and operational tradeoffs. None are new blanket PR merge gates.

## 6. Updated owner decision matrix (proposal, not additive estimates)

Engineering reliability / confidence / complexity each /10; LOC production + tests, approximate and non-additive with previous estimates. Confidence reflects current design evidence, not security certification. Complexity 10 hardest.

| Option | Reliability | Confidence | Complexity | Incremental LOC | Tradeoff |
|---|---:|---:|---:|---:|---|
| M0 retain MuHash, narrow claim | 8.5 | 9 | 2 | 150–500 | Fastest; no unconditional full-PQ state claim |
| M1 retain MuHash, independent full replay bootstrap policy | 8 | 7 | 5 | 900–2,000 | Operational replay cost, does not become PQ accumulator |
| Q history-dependent hash queue | 7.5 | 7.5 | 8 | 4,000–7,000 | Native hot path advantage; extra snapshot opening, exact history and rollback |
| T canonical compressed persistent trie | 8.5 | 8 | 8 | 4,500–8,000 | Simpler set-only root reconstruction, path-copy/GC and write amplification |
| J DAG-adapted JMT storage layout | 8 | 6.5 | 9 | 6,000–10,500 | Needs non-linear version retention; alternative storage of canonical tree |
| P partitioned canonical Merkle | 8 | 7 | 7.5 | 4,000–7,000 | Less complex layout, measure skew and dirty-bucket costs |
| U Utreexo | 7 | 6 | 9.5 | 10,000–18,000 | Separate proof-carrying protocol; defer absent product need |

Recommendation: keep Q and T as primary competitors; compare MuHash as control; keep M0 as explicit narrow release-policy option. New evidence moves confidence +0.5 for Q and T, not reliability or complexity. Q versus T is now a concrete CPU/IBD/reorg tradeoff; not a selection. Do not add dual roots or unnecessary infrastructure. The next decision-changing research should exercise actual Rust/RocksDB and a real two-node pruning/IBD fixture after a scoped prototype contract is chosen. Avoid conflating source/pipeline review, synthetic E2E, native algorithm test and production node E2E.

## Reproduce

From docs/product/research/fixtures on a Linux system with g++ and libsodium (development linker symlink normally -lsodium; this environment has the versioned soname only):

    g++ -O3 -std=c++17 -Wall -Wextra -Werror utxo_native_spike.cpp -Wl,-l:libsodium.so.23 -o /tmp/qaspa-rq01-native
    python3 utxo_native_verify.py /tmp/qaspa-rq01-native
    python3 utxo_snapshot_spike.py

Do not use -DNDEBUG or python -O. The native output time measurements vary. Root pairs, counters, snapshot sizes and negative results should reproduce. No execution in the real Qaspa node was attempted.

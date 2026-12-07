# RQ-01 inherited MuHash reference and process recovery — 2026-12-07

> **Historical snapshot (8 Dec 2026):** Historical SQLite/process-exit baseline. Native RocksDB, rollback, reopen and crash-control results are now recorded in [Storage/Transport Results](UTXO_COMMITMENT_STORAGE_TRANSPORT_RESULTS_2026-12-07.md).


**Research only.** Continue RQ-01/R21/D19/P0-15 without choosing a consensus design, changing the header, adding a public guarantee, a production dependency or mandatory CI. Supplements [native Q/T snapshot study](UTXO_COMMITMENT_NATIVE_SNAPSHOT_2026-12-07.md) and [F1–F10](UTXO_COMMITMENT_DAG_TRIE_DECISION_2026-12-07.md). Independent PRs continue. Source pins at observation: master fa83559ab057ded4172a6f88d8c282f440109c1d, Core #33 7697a66569d52761151e3698cc835c61017a193f, Sync #29 177cf9c3468b4a876ab1202c91979c2ab6c8e561.

## 1. Independent compiled MuHash reference: actual inherited vectors

Read at the exact Core head:
- crypto/hashes/src/hashers.rs:23–32,78–89 — keyed BLAKE2b domain separation.
- crypto/muhash/src/lib.rs:15–139 and TEST_VECTORS — initial identity, add/remove, normalization, serialization, existing vectors.
- crypto/muhash/src/u3072.rs:24–35 — field and representation.
- crypto/muhash/benches/bench.rs — separate add, remove, combine, clone, serialize, finalize cases.
- consensus/benches/parallel_muhash.rs — per-transaction parallel reduction does not include finalization.

[Reference source](fixtures/utxo_muhash_reference_spike.cpp) uses OpenSSL BIGNUM field arithmetic and libsodium, rather than the optimized Rust limbs. It reuses the earlier synthetic C++ record generator and Q/T fixtures in the same process. **The inherited empty root, all three singleton and cumulative source vectors, and removal back to empty matched.** The vectors are extracted from the pinned repo; this is independent implementation evidence, not the Rust implementation's runtime qualification and not a cryptographic audit.

## 2. Same-workload three-way compiled comparison

[Raw measurements](fixtures/muhash_reference_results.json), GCC 14.2.0, OpenSSL 3.5.7, libsodium 23, x86_64, single thread, -O3, assertions enabled. 12 completed runs, three per row, same 2,048 spend/create pairs / 4,096 mutations and initial sorted synthetic records as prior experiment. Each block performs one root computation; for MuHash update and finalize durations are measured separately. Rotate timed algorithm order across repetitions, exclude setup, record generation, sorting and final independent rebuild. Initial-build timings retained separately. Rebuild MuHash from identical final records in reverse order, trie from a canonical sorted set, queue against full reconstructed membership and chain; all final checks PASS. Different algorithms intentionally have different roots. No transaction validity, GHOSTDAG, persistent I/O, concurrency, CPU pinning or optimized Rust arithmetic. All root comparisons here are invariants of each respective scheme.

| UTXOs | pairs/block | MuHash ref total median ms | MuHash finalize median ms | Patricia total median ms | Queue total median ms |
|---:|---:|---:|---:|---:|---:|
| 10,000 | 1 | 864.468 | 837.165 | 48.986 | 20.112 |
| 10,000 | 32 | 67.563 | 28.726 | 46.147 | 16.311 |
| 200,000 | 32 | 64.239 | 26.442 | 72.241 | 18.741 |
| 200,000 | 128 | 51.165 | 8.043 | 88.189 | 25.345 |

Each total is the median of individual per-run totals, not a sum of medians. One finalization per experimental block; high frequency particularly increases the reference normalization cost. At 200k/32, queue is ~3.43x faster than the independent MuHash reference and ~3.85x faster than this trie. At 200k/128, MuHash reference is faster than this trie, queue remains faster than both. This reverses any blanket claim that every hash-only tree beats a multiplicative accumulator. Actual Rust has specialized field arithmetic, parallel reduction and its own finalize schedule; **do not extrapolate these ratios to production**. MuHash initial construction is ~1.858 s median at 200k/32, vs ~0.231 s trie and ~0.325 s queue in this fixture. Variability and setup/allocator effects are visible in raw rows. Neither memory efficiency nor 10-BPS network throughput established. The 1,000,000-record / batch32 / single-repeat attempt exceeded the local 45-second execution window; no complete measurements or RSS result, no OOM claim. Leave 1M qualification OPEN.

## 3. Real process exit and reopen of a synthetic durable state

[Fixture](fixtures/utxo_process_recovery_spike.py), [raw results](fixtures/process_recovery_results.json). Python 3.13.5, SQLite 3.46.1, WAL, synchronous=FULL. 1,024 synthetic UTXOs, 32 spend/create pairs in each independently built branch (including same-outpoint DAA replacements). Publication replaces UTXO rows, event rows, branch epoch and both root commitments in one transaction. A child calls os._exit(77), without explicit rollback/close/destructors, at each of five cuts: BEGIN; records written; queue events written; root metadata written; COMMIT returned. Each phase independently tests both initial->A and A->sibling B. Reopen checks SQLite integrity, exact expected externally computed epoch, all records and events, both commitments and a fresh queue opening/canonical trie build. 16 further pairs per recovered state; queue root compared each step, trie final independently rebuilt.

**10/10 real child exits passed; all eight precommit exits restored old state; both postcommit exits restored new state; 160 continuation pairs passed.** This establishes only the synthetic transaction boundary with this SQLite configuration; not RocksDB WriteBatch durability, asynchronous cache visibility, abrupt loss during commit, physical power-loss, real node reorg, or an efficient production schema. No claim that current Qaspa has a bug or needs this schema.

## 4. Native qualification plan: minimal, existing owners and tests

Actual Core #33 paths: database/src/db.rs (DB wraps DBWithThreadMode), database/src/access.rs:134–161 (cache/DB mutation), its existing tests around :270 (create_temp_db! + BatchDbWriter), database/Cargo.toml (existing rocksdb and tempfile dependencies); consensus/src/pipeline/virtual_processor/processor.rs:380–494,524–577,1126–1183; consensus/src/pipeline/pruning_processor/processor.rs; protocol/flows/src/ibd/flow.rs:597–606,674–693. Current #29 Tests run 47898689880 queued when observed; #33 exact-head only observed Cancel stale workflow runs 47899749699 with startup_failure, no successful checks for that revision. This is an observation, not a diagnosis of CI or authorization to change those PRs. Existing owner handles them. No new workload triggered by this research to compete for their runners.

| Native case | Minimal path, oracle and acceptance |
|---|---|
| Control MuHash | Run existing kaspa-muhash tests and release Criterion benches at exact source SHA; use same records for 1/32/128 pairs, 10k/200k/1M, separate update/finalize and build, 1/4/8 threads, >=3 repeats; compare source vectors and fresh set root. Do not infer a 1M result from extrapolation. |
| RocksDB | In existing database/consensus test owning code, use real temporary DB and same native WriteBatch boundary; test normal write, child process interruption before/after publication, old/new coherent state from fresh reopen, cache visibility and startup recovery. Keep real defaults and an explicit synchronous WAL mode distinct; verify actual write options at each relevant path. Use test-only disposable directories. No new runtime database abstraction. |
| Selected-parent changes | Native consensus test harness produces accepted per-block deltas; verify exact parent root, independent record oracle, rewards and same-outpoint DAA replacements, 1/100/1000 depth and sibling branch replay. Compare accepted deltas rather than raw unvalidated transactions. |
| IBD | Real source and fresh receiving node from actual pruning header/snapshot; verify independently trusted root, duplicate/malformed data rejection, bounded input/CPU, chunk interruption and resume, stale pruning point rejection, restart and subsequent accepted blocks; compare with independent full replay. Queue opening includes history, tree opening set only. |
| Operational cost | Report exact native build SHA, node resource budget, CPU/RSS/DB bytes/WAL/write amplification/GC/lock hold and latency at declared BPS. Test both size growth and churn. Separate machine durability experiment from process exit. |
| Crypto/protocol | Independent reviewed state-binding threat model, exact root width and domain separation, normative ordering/encoding, selected-parent/root semantics, genesis and old-node rejection. No unconditional full-L1 PQ claim from tests. |

Read actual current native APIs and workflow: no rustc/cargo or RocksDB installed locally; normal git remote access failed DNS resolution. GitHub connector can inspect workflow runs but exposes no workflow dispatch or native shell. Existing workspace CI is broad and already queued; no speculative duplicate workflow, no bypass, and no assertion of a native PASS. A scoped native prototype qualification is still necessary once the owner-approved candidate contract exists. All F1–F10 production qualification statuses remain open; F4/F7 now have stronger **reference** evidence only. The earlier confidence/LOC matrix is unchanged because these tests do not resolve the native persistence/security uncertainty. Continue the comparison, not a consensus switch.

## Reproduce

From docs/product/research/fixtures:
    
    g++ -O3 -std=c++17 -Wall -Wextra -Werror utxo_muhash_reference_spike.cpp -Wl,-l:libsodium.so.23 -lcrypto -o /tmp/qaspa-muhash-ref
    /tmp/qaspa-muhash-ref 10000 1
    /tmp/qaspa-muhash-ref 10000 32
    /tmp/qaspa-muhash-ref 200000 32
    /tmp/qaspa-muhash-ref 200000 128
    python3 utxo_process_recovery_spike.py

Optional last argument sets repeats (default 3). For larger run, use sufficient controlled resources and record timeout separately. On a development install the unversioned -lsodium linker flag is typical. Never disable assertions. Source fixtures are explicitly non-production; no OpenSSL/libsodium dependency was added to Qaspa.

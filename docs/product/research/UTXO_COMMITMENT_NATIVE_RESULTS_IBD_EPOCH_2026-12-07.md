# RQ-01 — completed native MuHash/RocksDB results, pruning epoch and transport probe

> **Historical snapshot (8 Dec 2026):** Historical baseline report. Later matched Rust, ARM64, native RocksDB and three-node pruned IBD results supersede its pending/limited qualification statements; see [current decision evidence](UTXO_COMMITMENT_DECISION_EVIDENCE_2026-12-07.md).


**Research only, no consensus selection or release certification.** RQ-01 / R21 / D19 / P0-15. Observation master db9949171b1e08aedc62870f35edafb11b361dc9; current Core #33 source audit pinned 06735a4e640f2bffdf92507aaf8232c2df400945. The native library/DB run was on the separate exact revision stated below. [Earlier C++ reference/SQLite study](UTXO_COMMITMENT_MUHASH_RECOVERY_2026-12-07.md), [native DAG trace](UTXO_COMMITMENT_NATIVE_DAG_TRACE_2026-12-07.md), [retention and rollback](UTXO_COMMITMENT_RETENTION_CHECKPOINTS_2026-12-07.md).

## 1. Actual native runner result — SUCCESS

Run [47903480502](https://github.com/qaspa-org/qaspa/actions/runs/47903480502), job [146922214977](https://github.com/qaspa-org/qaspa/actions/runs/47903480502/job/146922214977), exact HEAD 3313245e99b6faa23b66e9472eb2fa61c0f6ae93. GitHub run and job both completed success; all steps completed success. Rust 1.88.0, Linux x86_64. [Raw selected decoded log lines, measurements and derived medians](fixtures/native_ci_results_47903480502.json). 18 native MuHash source-vector/library tests passed; actual MuHash control integration test, C++ reference on the same runner and native RocksDB process recovery succeeded. No production algorithm was changed.

The actual Rust MuHash control generated identical 95-byte synthetic records as the C++ reference fixture, sorted initial records, 2,048 pairs = 4,096 mutations, and identical deterministic affine-index replacements. It includes **one finalize per block** in the reported update+finalize total; construction, ordering, independent full rebuild and output excluded from hot-path total. Known independent reference root checked for 10k and 200k; actual Rust full-set rebuild also checks 1M final state. These are full-record accumulator microbenchmarks, not actual accepted DAG or storage performance. The C++ trie and queue were run later in the same job on the same runner; different languages, implementations, allocation and no controlled hardware isolation. Three repeats per matched row. Medians of per-run total, not sum of independently rounded component medians.

| UTXOs | pairs/block | Actual optimized Rust MuHash ms | C++ reference MuHash ms | C++ hash-queue ms | C++ Patricia ms |
|---:|---:|---:|---:|---:|---:|
| 10,000 | 1 | 67.166 | 664.868 | 17.042 | 39.003 |
| 10,000 | 32 | 13.006 | 52.679 | 13.102 | 35.330 |
| 200,000 | 32 | 13.086 | 52.956 | 18.244 | 57.525 |
| 200,000 | 128 | 11.804 | 37.616 | 18.806 | 62.176 |
| 1,000,000 | 32 | 13.320 (one run) | NOT RUN in CI | NOT RUN in CI | NOT RUN in CI |

13 actual Rust runs and 12 C++ runs, all applicable oracles PASS. Native 1M build 2,886.033 ms, update 11.392 ms, finalize 1.928 ms, exact final root 0ec76d0e2e18dfd21f3d498029532a1abe0f5debdd5ab9e20c3a20f3270f2688. Earlier local million C++ invocation was not a clean completed run; a repeat also hit the container time limit. No local million C++ timings are promoted to qualified results. 1M native result is not a three-way comparison.

**Corrected performance interpretation:** the generic OpenSSL reference is not the optimized Rust accumulator. Native MuHash is competitive at 10k/32, faster than both current experimental C++ candidates at 200k/32 and /128, and slower than the queue for the one-pair-per-block case. Native finalize median 60.027 ms at 10k/1 vs 1.917 ms at 200k/32 and 0.491 ms at 200k/128 across the 2,048 pairs. No claim that a native optimized queue or trie cannot outperform it; no actual production BPS, fees, P2P latency or cost ranking. Do not select a replacement based on the old reference-only comparison. The quantum state-security decision remains distinct from this measured engineering advantage. F7 now has an actual Rust MuHash baseline but still requires matched native Rust candidates, threading, real blocks and ARM64.

### Actual native RocksDB evidence

The isolated test uses Qaspa's ConnBuilder, actual RocksDB and BatchDbWriter. A child process exits with a designated code before any DB batch commit (after staging records, events or metadata in memory), or immediately after successful commit; parent reopens a fresh disposable DB and compares every synthetic key/value to an independent expected state. Two epochs, four cut positions, sync=false and sync=true = **16/16 PASS**. Precommit retains previous full state; postcommit retains the new full state in this process-interruption test.

This is stronger than the earlier SQLite model, but **not** an actual Qaspa consensus crash/reorg/restart, a kill in the middle of the RocksDB write, machine power loss, WAL durability on every preset, deletion/GC, or cache-publication/concurrent-reader proof. No second state owner is required. F4 remains partial: actual lifecycle boundaries, deleted records, root and index consistency, cache reads, sync/WAL choices and interruption during real publication need testing. Do not count the child harness filtered-out test as a failed check or as a separately executed ordinary test.

## 2. Source-pinned pruning epoch risk

At Core #33 revision 06735a4e640f2bffdf92507aaf8232c2df400945:

- `consensus/src/pipeline/pruning_processor/processor.rs:199–241` writes the announced new pruning point and retention root before advancing the pruning UTXO set; :245–279 advances each exact chain-block UTXO diff and its separate cursor in a batch. :144–194 recovers interrupted movement, checks depth and transitional import. `consensus/src/model/stores/pruning_meta.rs:35–72` distinguishes actual cursor, stable flag and missing anticone.
- `consensus/src/consensus/mod.rs:1087–1107` checks advertised expected pruning point before and after reading a page, with the pruning-meta read lock over the page. This code does not explicitly compare actual UTXO position to expected point or stable flag there. `database/src/access.rs:215–251` seek skips the first row unconditionally on resume. `protocol/flows/src/v7/request_pruning_point_utxo_set.rs` uses previous outpoint, pages of 1,000 and releases/reacquires session after batches. Pruning session lock protects actual prune operations; its full interaction with marker movement and P2P serving must be qualified. A source-shaped possible interleaving is not proof of real reachability or a native race.
- `protocol/flows/src/ibd/flow.rs:158–178,597–606,674–693` staging proof commit, unstable UTXO clear/import, stable marker and reset handlers; receiver compares final native MuHash against the trusted header. A stale or mixed snapshot should fail verification, so this primarily motivates availability/retry and exact publication consistency tests, not a claim of forged valid UTXO state.

[Executed fixture](fixtures/utxo_pruning_epoch_spike.py) · [raw result](fixtures/pruning_epoch_results.json). Python 3.13.5 x86_64, exit 0, compile PASS. Model enumerates all 20 interleavings of three marker/cursor writer steps and three page reader steps for each advertised old/new point and each guard (80 cases total). For new point, current modeled marker-only check accepts 3 correct + 7 mislabeled pages and rejects 10. Adding same-read-lock actual cursor equality accepts 3 correct, zero mislabeled, rejects 17. Old point: one correct, zero mislabeled, 19 rejected for either guard. These are enumerated model schedules, not probabilities or observed production incidents. A synthetic mixed multi-page opening fails independent root verification; explicit resume-cursor identity rejects a missing cursor, stable complete opening reconstructs exactly. Four modeled combinations of cursor match/stable flag permit only a stable matching set. No native concurrency, staging visibility or actual node fault claimed.

Proposed acceptance, not implementation: serve pages only when actual cursor == expected point and appropriate stable state under the metadata lock, preserve before/after epoch checks without a new global lock, reject missing resume cursor when skipping, enforce strict full-key order for canonical-trie streaming if selected, and verify entire independently authenticated root before publication. Assess lock order, retry behavior, concurrent advance and restart on real native stores first. Do not silently change Qaspa consensus or hold unrelated PRs.

## 3. Real P2P transport probe — prepared, not passed

Existing `testing/integration/src/consensus_integration_tests.rs:659–875` has JSON corpus replay and a conditional pruning-proof import path. At pinned tree, the three listed goref fixture directories contain blocks.json.gz only; no proof.json.gz, trusted.json.gz or pp-utxo.json.gz observed in those directories. `pruning_test` at :2033–2102 uses native consensus with shortened depth and asserts pruning of old bodies and reward query behavior, not a late independent receiver. `testing/integration/src/pq_payment_tests.rs:137+` already exercises actual PQ devnet real PoW, two connected nodes, rewards, relay and spend; connecting before mining is not pruned snapshot IBD. Reuse both patterns, do not write a second protocol harness. `kaspad/src/daemon.rs:90–95,319–335` forbids combining pq-devnet with override-params; the accelerated transport test must be ordinary local DEVNET, not described as a strict PQ-profile test.

[Isolated transport research branch](https://github.com/qaspa-org/qaspa/tree/research/rq01-pruned-transport-20261207), exact HEAD de737035ef97b7e1f14f78b71f914c3f86fe274a, parent 06735a4e640f2bffdf92507aaf8232c2df400945. 189 test-only lines appended to the existing Linux x64 integration module to reuse loopback daemons and bounded wait helper; one branch-scoped 36-line workflow. No production change. No merge of experimental branch or new required gate. [Run 47912681807](https://github.com/qaspa-org/qaspa/actions/runs/47912681807) queued at observation. Existing MuHash and DAG runs not restarted.

Scenario (all test data local/disposable, **PoW skipped**, shortened pruning and proof parameters, ordinary DEVNET):
1. Two disconnected nodes (pruning source and archival independent replay) validate the exact same submitted blocks. Require non-genesis pruning point and actual old block body removal on source while archive retains old body.
2. Fresh genesis-only receiver connects solely to pruned source, receives a new relay block. Require matching sink, non-genesis pruning point, no transitional IBD state and >=2 consensus reset callbacks (staging commit and stable UTXO import). The callback count is additional evidence, not proof alone; inspect native log for actual proof-download and UTXO-import path.
3. Freeze chain; compare complete native virtual UTXOs with archive, including script and metadata, not only address balances. Read actual pruning snapshots in small pages, compare exact full records between all three nodes and verify native rebuilt commitment against pruning header. Compare address index count for controlled coinbase-only workload.
4. Submit a subsequent block; require receiver extends and complete state still equals independent archive.
5. Distinct future tests: forced epoch movement and disconnect/resume, malformed/duplicated/corrupt snapshot rejection and no premature publication, process interruption/reopen, strict PQ profile and selected alternative commitment. The present transport probe does not implement those negative P2P cases or candidate root schemes. Existing DAG trace uses seeded funding and legacy test scripts, likewise no strict PQ signature claim.

Run on this isolated branch with `cargo +1.93.0 test --locked -p kaspa-testing-integration --lib rq01_pruned_transport_probe -- --ignored --exact pq_payment_tests::rq01_pruned_transport_probe --nocapture`. Require exact-head job success **and** explicit RQ01_PRUNED_TRANSPORT PASS line; zero selected tests is not success. The workflow uploads the filtered run log file; check actual proof/reset evidence before claiming F5.

## 4. Current gate ledger

| Gate | Updated evidence | Remaining |
|---|---|---|
| F1 | 18 native MuHash tests, independent C++/Python record-shaped equality | actual accepted full-record trace, normative alternative codec, ARM64 |
| F2/F3 | isolated native DAG trace run 47910000152 queued | actual trace execution and independent replay, real deep reorg and persistence |
| F4 | 16/16 actual RocksDB process-exit batch smoke | actual lifecycle, deletion/GC, cache/reader, mid-write/reopen, machine durability separate |
| F5 | source epoch model, native P2P probe queued | exact-head native proof/IBD/continuation evidence, negative network/restart, selected scheme |
| F6 | threat model and root-width research | independent crypto review, no proof from tests |
| F7 | actual Rust baseline incl. 1M, matched C++ runner comparison | optimized native candidate implementations, multicore, real accepted blocks, ARM64 |
| F8/F9 | logical payload/checkpoint/rollback experiments | actual native DB/resource/long retention/10 BPS evidence |
| F10 | source boundaries and alternatives recorded | owner root/width/claim selection, Genesis/compatibility/activation |

Engineering decision unchanged: M0 narrow PQ-authorized-spend scope remains the lowest complexity and preserves the fast baseline; does not justify full-PQ UTXO state claim. Q/T remain viable hash-based competitors, do not choose on synthetic performance alone. No numerical reliability score inflation from a primitive/DB smoke. Independent cryptographic assurance and affected real-node release acceptance remain open; do not freeze Sync/Core/Mining/Services/Wallet work or silently choose consensus. 

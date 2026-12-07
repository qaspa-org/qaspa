# RQ-01 — completed native storage and pruned transport pilots

7 December 2026. Research-only decision evidence, not a selected production commitment, external cryptographic review or public release. Supersedes pending status of these exact runs in the earlier reports.

## 1. Actual native RocksDB comparison: SUCCESS

[Run 47921788488](https://github.com/qaspa-org/qaspa/actions/runs/47921788488), exact head [b51a566](https://github.com/qaspa-org/qaspa/commit/b51a566d5514dd2184bc89b11daaf4cad6c031d6), job 146992730293, [artifact 16108250138](https://github.com/qaspa-org/qaspa/actions/runs/47921788488/artifacts/16108250138), SHA256 d2125e94403dc5ab3c6ddb44d5c5e1b97abd8d7a9dde471a7bd8df0cbb2746d4. One Rust 1.88.0 release process per row on the same x64 runner. 15/15 distinct rows, 12 actual process exits before/after commit (10k, both WAL sync modes, all three algorithms); marker RQ01_STORAGE_COMPLETE rows=15 crash_controls=12. Reopened exact map and algorithm opening, restored a 16-block suffix, replayed the disjoint blocks in reverse order, restored parent again and reproduced original history exactly. Queue roots differ between alternate histories by design; canonical MuHash and Patricia roots converge. All completed rows recorded replay=PASS. No power-loss, in-write fault, concurrent publication or production-node candidate qualification inferred.

Same initial records and 64 blocks of 32 remove/add pairs (4,096 mutations), one repetition per row, common DB preset and WAL-enabled atomic WriteBatch. Size is total directory bytes after flush/compaction/close; logical bytes are key+value bytes put and key bytes deleted (not physical device writes). RSS is peak of the isolated test process, including the independent reference map, input dataset, buffers and verifier; not whole-node memory. p99 of 64 samples is the maximum. Reopen includes full independent verification, not simply opening the DB. MB decimal, MiB binary.

| Live records | WAL sync | Algorithm | Update total ms | p99 ms | Logical MB | Disk MB | Peak RSS MiB | Verified reopen ms | Rollback16 ms |
|---:|:---:|---|---:|---:|---:|---:|---:|---:|---:|
| 10000 | false | mu | 19.133 | 0.329404 | 0.790 | 2.03 | 21.5 | 39.257 | 4.686 |
| 10000 | false | queue | 27.629 | 0.507366 | 2.336 | 3.40 | 27.1 | 20.883 | 4.302 |
| 10000 | false | trie | 56.893 | 0.974085 | 5.537 | 10.26 | 42.6 | 51.580 | 7.322 |
| 10000 | true | mu | 37.367 | 0.745699 | 0.790 | 2.03 | 21.6 | 39.122 | 10.212 |
| 10000 | true | queue | 53.159 | 1.797541 | 2.336 | 3.40 | 27.1 | 21.114 | 9.378 |
| 10000 | true | trie | 82.534 | 1.547164 | 5.537 | 10.26 | 42.7 | 52.065 | 13.171 |
| 200000 | false | mu | 20.140 | 0.510292 | 0.790 | 28.89 | 106.9 | 720.009 | 4.878 |
| 200000 | false | queue | 32.489 | 0.674767 | 2.415 | 42.36 | 173.7 | 450.423 | 5.069 |
| 200000 | false | trie | 91.179 | 1.540652 | 8.136 | 99.18 | 268.9 | 1593.523 | 12.482 |
| 200000 | true | mu | 40.571 | 1.300520 | 0.790 | 28.89 | 107.0 | 724.081 | 11.420 |
| 200000 | true | queue | 52.913 | 1.665253 | 2.415 | 42.36 | 173.6 | 445.470 | 12.179 |
| 200000 | true | trie | 127.951 | 8.279269 | 8.136 | 99.18 | 269.2 | 1587.650 | 18.841 |
| 1000000 | false | mu | 20.482 | 0.545476 | 0.790 | 141.94 | 453.9 | 3603.728 | 4.779 |
| 1000000 | false | queue | 35.301 | 0.685300 | 2.418 | 205.33 | 1007.6 | 2830.366 | 4.738 |
| 1000000 | false | trie | 107.432 | 1.829080 | 9.429 | 463.16 | 1290.4 | 9774.814 | 17.665 |

Independent arithmetic consistency check on all 15 rows: common map/journal/version/root/height operations have 2,304 puts, 2,048 deletes and 737,024 bytes excluding two algorithm metadata values per block. MuHash adds 416 bytes per metadata value; queue 144; trie 80. Queue has exactly 12,288 extra deletes, event value+key 58 bytes per additional put, 9 bytes per delete, and 49 bytes per original popped event in journal. Trie counts 2,048 new leaves (145 bytes key/value) and 148 bytes per additional branch put. Recomputed total logical bytes agree for every row. This is an accounting cross-check, not a measurement of physical write amplification.

### Decision impact

- MuHash wins total measured durable update time, logical write volume, compacted disk and RSS in all five configurations; this corrects the earlier CPU-only lead of queue. At 1M WAL sync=false, queue is 1.72x update time, 1.45x directory size, 2.22x peak RSS and 3.06x logical bytes vs MuHash. Trie is 5.25x update time, 3.26x directory size, 2.84x RSS and 11.93x logical bytes. Queue verified reopen is faster in this layout (2.83 vs 3.60 seconds at 1M); not actual P2P sync duration.
- Queue remains the less costly hash-only candidate in this pilot when the property required is authenticated complete state and not short membership/nonmembership proofs. Patricia remains attractive for canonical-state semantics/proofs. The comparison is not optimized storage: full duplicate live digest indices, per-event keys, full-record leaf values, retained nodes without GC, small 64-block history, no two-active-view overhead or production GHOSTDAG write lock. Do not generalize to every possible physical layout. Page packing, reuse of the authoritative UTXO view, and retained-history bounds are sensible implementation options only if a candidate is selected.
- At 1M the 64-block pilot totals translate to 0.320/0.552/1.679 ms per block in these exact conditions, not sustainable 10 BPS or total validation latency. No throughput claim: no real signatures, network, concurrent readers, continuous arrivals, pruning lag or sustained compaction.

## 2. Actual existing-consensus pruned IBD and live relay: SUCCESS

[Run 47923553945](https://github.com/qaspa-org/qaspa/actions/runs/47923553945), exact head [e0012dd](https://github.com/qaspa-org/qaspa/commit/e0012dd421b1eda39f1dade32d6ab2850602f72c), job 146992779219, [artifact 16108046801](https://github.com/qaspa-org/qaspa/actions/runs/47923553945/artifacts/16108046801), SHA256 d54b33cd072c7c8b85fa0130fdd9ef481b5001186530b32d732fadcdd6eab0a0. Actual native Rust integration test passed (1 selected test, 90 filtered; 8.19 s test runtime). Three isolated loopback nodes: source genuinely pruned first block body, archive independently validated submitted full history and retained body, fresh receiver started at genesis. Exact frozen sink, two consensus resets, non-transitional state and IBD guard cleared. Proof 137 headers (129 unique); 164 downloaded headers and blocks. Stable imported pruning snapshot 126 records, exact records and MuHash equal on all three nodes. Exact virtual set 291 records equal before continuing; receiver address index count equal (count check only). One subsequent ordinary source/archive block reaches receiver with no extra staging reset, exact continued virtual maps agree. No candidate root was integrated into the network. Accelerated ordinary DEVNET, skipped PoW, shortened pruning/DAA/PMT, coinbase workload, not strict PQ spending, malicious peer wire tests, real public mainnet or sustained BPS.

Prior runs: 47912681807 failed DAA-window configuration; 47919560655 reached real proof/import and completed protocol IBD but failed harness sink wait. Corrected coherent test windows and frozen initial sink then live relay; no production consensus edits or weaker production checks. Preserve both failed-run records.

[Decoded exact job measurements and IBD markers](fixtures/rq01_storage_transport_results.json). These results narrow F3–F5/F8 but do not close the selected-implementation gates: native dual-view/long retention, malformed wire snapshots, publication fault injection, sustained realistic load, independently reviewed crypto and explicit D19 root/security target remain separate.

Independent replay/operation-count follow-up: [decision evidence](UTXO_COMMITMENT_DECISION_EVIDENCE_2026-12-07.md), [executed counter oracle](fixtures/rq01_storage_counter_oracle.py), [oracle output](fixtures/rq01_storage_counter_oracle_results.json), [native-trace opening fixture](fixtures/rq01_native_opening_replay.py). All 15 native rows matched exact operation/byte expectations; 93 candidate openings and 30 continuations passed, 217 corrupt openings rejected on original native trace. Not actual candidate wire or production consensus.

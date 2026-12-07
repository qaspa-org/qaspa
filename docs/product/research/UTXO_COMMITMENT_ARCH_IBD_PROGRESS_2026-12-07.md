# RQ-01 — cross-architecture and pruned IBD progress

> **Historical snapshot (8 Dec 2026):** Historical status snapshot: the corrected P2P rerun was pending at this report's capture. The later frozen-sink three-node IBD/live-relay run passed; see [current decision evidence](UTXO_COMMITMENT_DECISION_EVIDENCE_2026-12-07.md) and [final storage/transport results](UTXO_COMMITMENT_STORAGE_TRANSPORT_RESULTS_2026-12-07.md).


7 December 2026. Research-only. No candidate protocol selection or release authorization.

## ARM64 native comparison — SUCCESS

[Run 47923130877](https://github.com/qaspa-org/qaspa/actions/runs/47923130877), exact head `04ecf86881411f00d5fcb83c7cdc9f3d896f27d7`, job 146991247857, [artifact 16104299410](https://github.com/qaspa-org/qaspa/actions/runs/47923130877/artifacts/16104299410). Native aarch64 Linux, Rust 1.88.0 release. All 18 MuHash unit tests passed; matched Rust test reports 13 rows. Exact 65 candidate root pairs equal across x64 and ARM64, also independently checked by compiled C++ on ARM64. Separate direct comparison of the two runner logs confirmed zero differing lines (not merely trusting the PASS marker). These pairs cover the first 10k/32-pair workload repetition, not every row. Other rows have rebuild/verification oracles. [Extracted raw rows and root lines](fixtures/rq01_arch_ibd_progress.json).

| N/pairs per batch | Reps | MuHash ms | Queue ms | Patricia ms | Queue speedup |
|---|---:|---:|---:|---:|---:|
| 10000/1 | 3 | 62.716 | 8.117 | 22.076 | 7.73x |
| 10000/32 | 3 | 19.680 | 7.043 | 21.570 | 2.79x |
| 200000/32 | 3 | 19.705 | 10.528 | 33.895 | 1.87x |
| 200000/128 | 3 | 18.689 | 9.869 | 33.101 | 1.89x |
| 1000000/32 | 1 | 19.952 | 13.227 | 40.636 | 1.51x |

Total per 4,096 synthetic mutations, not time per block or sustained BPS. Each row is median of the measured repetitions, 1M is one sample. Cross-platform timings are not a controlled CPU comparison. The 256-bit outer roots and candidate inner digest lengths are unchanged; equality does not prove PQ security or durable network integration.

## Corrected pruning test — actual proof/import success, overall FAIL

[Run 47919560655](https://github.com/qaspa-org/qaspa/actions/runs/47919560655), exact head `ad9d303b944ba58253cdf085fef90ea052007b2c`, job 146978567588, artifact 16106096579. The corrected short DAA/PMT windows permitted actual native IBD: 137 proof headers (129 unique), 34 trusted blocks, 164 downloaded block headers, staging committed, 126 UTXOs imported, 164 blocks downloaded, protocol log reports IBD completed successfully. The overall test nevertheless timed out on its requested sink after 180 seconds. Do NOT count this as successful three-node map/index equality or continuation. The transport code announces the current sink at connection ([source](https://github.com/qaspa-org/qaspa/blob/ad9d303b944ba58253cdf085fef90ea052007b2c/protocol/flows/src/v7/blockrelay/handle_requests.rs#L35-L68)); [relay code](https://github.com/qaspa-org/qaspa/blob/ad9d303b944ba58253cdf085fef90ea052007b2c/protocol/flows/src/v7/blockrelay/flow.rs#L124-L129) may ignore inventory while unsynced IBD is running. This provides a concrete race explanation for the test sending a new block during automatic initial IBD, not proof of a dropped specific inventory or a production defect.

[Test-only fix e0012dd](https://github.com/qaspa-org/qaspa/commit/e0012dd421b1eda39f1dade32d6ab2850602f72c) freezes the independently replayed source/archive sink before connecting, checks initial IBD completion plus two reset events and non-transitional state, waits until peer is no longer IBD source, then checks exact snapshots/virtual map/index and subsequent relay separately. [Replacement run 47923553945](https://github.com/qaspa-org/qaspa/actions/runs/47923553945) pending at this evidence capture. No production validation weakened beyond original isolated devnet skipped PoW.

## Durable storage

[Exact corrected storage run 47921788488](https://github.com/qaspa-org/qaspa/actions/runs/47921788488) on b51a566d5514dd2184bc89b11daaf4cad6c031d6. Prior head failed to compile on Range<u64>::len (E0599); corrected before failure observation. No result inferred from compilation/scheduling. Final measurements and correctness remain pending here.

## Remaining assurance

F1 cross-platform candidate root evidence now exists; real same-outpoint DAA replacement traces and a selected consensus wire contract remain. F5 real proof/import path observed but full equality/continuation is not yet qualified. F7 native ARM64 and x64 total/p99 comparison is available; larger repetitions and target workload/thread scales still unqualified. F6 independent cryptographic review and F10 owner D19 remain distinct prerequisites for any full-state PQ release claim. No new merge blockers for current unrelated MVP branches.

**Later verified result:** [completed native storage and transport pilots](UTXO_COMMITMENT_STORAGE_TRANSPORT_RESULTS_2026-12-07.md) — storage 15/15 and 12 process-exit controls PASS; real three-node existing MuHash P2P IBD and continuation PASS. Earlier prepared/pending statements are historical.

# RQ-01 — native DAG, independent MuHash replay, matched Rust and receiver results

> **Historical snapshot (8 Dec 2026):** Historical status snapshot: the first P2P run failed and the replacement was pending at this report's capture. The corrected frozen-sink three-node IBD/live-relay run later passed; see [current decision evidence](UTXO_COMMITMENT_DECISION_EVIDENCE_2026-12-07.md) and [final storage/transport results](UTXO_COMMITMENT_STORAGE_TRANSPORT_RESULTS_2026-12-07.md).


7 December 2026. Research only. This records observed results, not production consensus changes, new required checks, release authorization, or a cryptographic audit. It supersedes the pending run statuses in the earlier research documents. D19/R21/P0-15 remain owner decisions; unrelated Core/Sync/Mining/Wallet E2E proceeds.

## Native accepted state and independent arithmetic

- [DAG run 47910000152](https://github.com/qaspa-org/qaspa/actions/runs/47910000152), exact head 552e56f8b13aeeb4e36a4ea18e46a9219f1b70d9, job 146944570809: SUCCESS, one selected native test passed, 57 filtered. 15 blocks, 15 virtual observations, one selected-parent switch, one conflicting group, zero same-outpoint metadata replacements. Python accepted-effects replay rebuilt queue and Patricia roots; seven synthetic negative cases passed separately. MAINNET_PARAMS test fixture, shortened K, skipped PoW, OP_TRUE funding and assigned test block hashes; NOT a real network, production header validation, or actual alternative Rust commitment in consensus.
- Original [artifact 16102629729](https://github.com/qaspa-org/qaspa/actions/runs/47910000152/artifacts/16102629729) preserved as [zip](fixtures/rq01-native-dag-trace.zip), SHA256 e3a75c05af68422de71b250f5e03eff79b6d72808b788eecc799f004274bc681; raw trace SHA256 e9c039ade3fbf88ef360f4efcf5a1e4fef803c1beac2a38b2cc860450638faab.
- [Independent Python arithmetic verifier](fixtures/rq01_native_muhash_verify.py), SHA256 c356925a827af88bad3dcf2f2ed45db29b7cbe97e9d80c32ca4155a86764886b: 2 native vectors, all 15 native block roots + 15 virtual roots matched by independent BLAKE2b/ChaCha20/modular arithmetic and full-set recomputation; 6 actual trace mutations rejected (header root, virtual root, amount, duplicate, missing parent, base metadata). No Rust call in independent verifier. This strengthens record codec/arithmetic evidence, not the cryptographic security assumption.

Reproduce with Python 3 and assertions enabled:

```sh
python3 docs/product/research/fixtures/rq01_native_muhash_verify.py docs/product/research/fixtures/rq01-native-dag-trace.zip
```

## Same-language matched experiment — completed

[Run 47915515173](https://github.com/qaspa-org/qaspa/actions/runs/47915515173), exact head 8c0a75289cdeef50b1a43390ca3772e9e99d99a0, job 146964172990: one native Rust test passed, 13 timed rows, explicit CROSSCHECK PASS roots=65 rows=13. [Artifact 16104192999](https://github.com/qaspa-org/qaspa/actions/runs/47915515173/artifacts/16104192999), SHA256 d9e7a49e4980789fa248251514806fc84822f3ce555c26f9af41b38b794cb9c5. [Decoded measurements](fixtures/rq01_native_e2e_results.json).

Rust 1.88.0 release, same runner, same 95-byte records, 2,048 remove/add pairs, identical sorted mutations and finalize per batch, three repetitions except 1M (one). Total milliseconds across 4,096 mutations:

| N | Pairs per batch | MuHash | Queue | Patricia | Queue speedup | Median per-run p99 MuHash / queue (ms) |
|---:|---:|---:|---:|---:|---:|---:|
| 10000 | 1 | 56.032 | 7.044 | 18.069 | 7.95x | 0.035213 / 0.004516 |
| 10000 | 32 | 13.608 | 6.089 | 17.785 | 2.23x | 0.426782 / 0.132079 |
| 200000 | 32 | 12.366 | 9.483 | 27.468 | 1.30x | 0.204468 / 0.216155 |
| 200000 | 128 | 11.368 | 9.157 | 27.326 | 1.24x | 0.722628 / 0.696949 |
| 1000000 | 32 | 12.556 | 11.636 | 34.450 | 1.08x | 0.213582 / 0.236927 |

Queue wins total in-memory mutation/finalize time in these workloads. At 200k/32 and 1M/32 it does NOT win per-batch p99. Relative advantage falls at 1M; this is not a 10-BPS sustained-node claim. Patricia is an ephemeral tree consuming old paths; queue is sequential; 48-byte candidate inner digests and 32-byte roots, existing MuHash arithmetic. No persistence, rollback, queue transfer, multicore comparison, disk amplification or full-node memory measured here. The 65 independently paired C++ roots cover 10k/32, repetition zero, initial plus 64 batch roots, not every row. Other rows verify internal full-set and rebuild oracles. Earlier different-language timings are not the matched Rust comparison.

## Native receiver / RocksDB controls — completed

[Run 47917885472](https://github.com/qaspa-org/qaspa/actions/runs/47917885472), exact head 5568d375df60a56b229daa5063be7324b5450b7d, job 146972678759: SUCCESS, one native test passed, 58 filtered. [Artifact 16104856268](https://github.com/qaspa-org/qaspa/actions/runs/47917885472/artifacts/16104856268). Actual import/store path tested same/cross-page duplicates, equal/different DAA metadata; four cases produced a different streamed multiset vs persisted latest-value map, four wrong authentic roots were rejected, four virtual states unchanged. Little-endian stored key order and paging verified. Missing cursor and unstable direct-read observations reproduced at API/store level. Empty terminal case passed. This is **not a MuHash collision, network exploit, proof bypass, or production guard implementation**. No consensus changes made.

## Actual pruned P2P probe — failed, corrected test configuration

[Run 47912681807](https://github.com/qaspa-org/qaspa/actions/runs/47912681807), exact head de737035ef97b7e1f14f78b71f914c3f86fe274a, job 146954105207: FAILURE, actual test ran and timed out after repeated "DAA window data has only 3 entries" at proof IBD; stable UTXO import not reached. [Failed artifact 16103563777](https://github.com/qaspa-org/qaspa/actions/runs/47912681807/artifacts/16103563777). Source window.rs requires a full sampled window at ORIGIN; ordinary 10-BPS DAA span = 661*40 = 26,440 blocks, shortened fixture pruning depth = 160. The default median-time window likewise was not shortened. This is a coherent explanation for the fixture failure, not a verified production defect.

[Test-only correction ad9d303](https://github.com/qaspa-org/qaspa/commit/ad9d303b944ba58253cdf085fef90ea052007b2c) changes only integration test parameters: sampling rate 1, DAA 32/min8, PMT11, window-span assertions vs pruning depth. No production checks disabled beyond the original test-only skipped PoW. [Corrected run 47919560655](https://github.com/qaspa-org/qaspa/actions/runs/47919560655) not yet qualified when this entry was written. No IBD PASS inferred from scheduling.

## Remaining qualification and decision

- Existing native MuHash/RocksDB smoke and this real DAG trace/receiver evidence are qualified narrowly; not an actual durable queue or Patricia in consensus. F4/F7/F8/F9 need comparable persistent transactional measurements, retained forks/checkpoints, rollback and reopen, bytes/RSS/latency on real workloads. Native pruned P2P plus exact accepted continuation and malformed streams need observed results; production-safe guards should be proposed to owning C/N scope if confirmed, not silently inserted into this research branch.
- Queue is the current leading in-memory candidate, not selected consensus. Patricia canonical-state/rebuild/proof benefits are distinct from total time; MuHash remains the existing baseline. A full-state PQ claim still needs independently reviewed security argument and owner D19 before public Genesis. Classical discrete-log theorem assumptions are not a PQ proof; absence of demonstrated collision does not prove security. Do not block unrelated accepted transparent-PQ MVP work.

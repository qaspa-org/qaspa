# RQ-01 — guarded same-root cleanup and matched native Rust experiment

> **Historical snapshot (8 Dec 2026):** Historical first matched in-memory Rust comparison. Use the later ARM64 and RocksDB measurements in [current decision evidence](UTXO_COMMITMENT_DECISION_EVIDENCE_2026-12-07.md) for the current trade-off.


7 December 2026. Research only. No protocol selection, consensus code, mandatory CI or release claim.

## 1. Executed same-root classification regression

[Primary queue proposal](https://gist.github.com/someone235/cdaec4cd48a3447621f0e70f77769bd0) separates same-root classification from an alternative block-wide cleanup and paged chain that can change the root. With s sorted net removals, use the parallel classification only when the parent queue length L >= 6s. Each of the s spends consumes six original prefix entries; appended spend markers and rotated events lie beyond the consumed prefix. For spend j the j-th six-entry group can be classified from the original queue, the parent's live-digest set and the sorted spend index: a creation survives iff it was live in the parent and its spend index is strictly greater than j (or it is not spent in the block). This is why the original group partition is valid at equality L=6s but not generally below it. The deterministic head and tail hash chains must still fold the exact event sequence; no unordered concatenation, global post-block liveness substitution, or paged root change is allowed. The model uses unique record digests, not full Qaspa bytes or native outpoint map.

[Executed fixture](fixtures/rq01_queue_parallel_spike.py), [raw result](fixtures/rq01_queue_parallel_results.json). SHA-256 d90fa2a0a3e37c186be98f3fb680f45259b7f2526859e20871fc177bd26eead7. Python 3, deterministic seed 20261207, assertions enabled. This is sequential classification and folding, not actual threading or performance evidence.

| Bounded observation | Count |
|---|---:|
| Exact matching transitions, roots, events and live sets | 4936 |
| Fast-path eligible (including zero-spend blocks) | 2723 |
| Eligible with at least one spend | 2376 |
| Short-queue fallback | 2213 |
| Exact guard boundary with spends | 40 |
| One below boundary with spends | 46 |
| Full independent chain/last-sign openings | 536 |
| Synthetic spends | 75907 |
| Synthetic creates | 78355 |

Oldest, newest, random, burst, tiny/large and complete drain controls passed. No actual speedup, DAG retention cost, collision resistance or native consensus is inferred. The synthetic mix deliberately includes tiny queues; its fast-path frequency is not a real chain statistic. Production implementations must classify by full record identity (including DAA), not solely outpoint presence. Parallel record hashing and independent head/tail folding may be measured separately; same-root classification cannot remove serial dependencies within an endpoint chain. Do not choose the alternative post-block cleanup or paged root without a separate consensus decision.

## 2. New matched-language native test — prepared, not passed

[Isolated exact commit](https://github.com/qaspa-org/qaspa/commit/8c0a75289cdeef50b1a43390ca3772e9e99d99a0), [branch](https://github.com/qaspa-org/qaspa/tree/research/rq01-rust-three-way-20261207), [run 47915515173](https://github.com/qaspa-org/qaspa/actions/runs/47915515173), queued at observation. Parent is exact previously successful native research revision 3313245e99b6faa23b66e9472eb2fa61c0f6ae93. Only test-only code, existing workspace blake2b_simd dev dependency and corresponding single Cargo.lock line, verifier and branch-scoped workflow. No production code, active PR, root format or CI requirement change. Neither existing DAG/IBD run cancelled or duplicated.

The test uses the identical 95-byte synthetic records and affine-index replacements as the previous native baseline, 2,048 spend/create pairs, same five workload rows (10k/1, 10k/32, 200k/32, 200k/128, 1M/32), 13 total repetitions. Rust 1.88.0 release profile. Actual optimized MuHash versus Rust 48-byte BLAKE2b queue links/record hashes and compressed Patricia nodes with 32-byte outer root; both candidate codecs match the earlier independent C++ fixture. All three share one process and block order; rotate timing order by repetition. Report summed per-block update+finalize, construction and nearest-rank per-block p99. Sorting and final independent oracles excluded from hot timing. Queue opens the full events and matches expected live digests; Patricia reconstructs a canonical tree; MuHash rebuilds in reverse order and checks prior fixed roots for 10k/200k. Independent C++ root comparison requires all 65 paired roots for 10k/32 and all 13 distinct successful Rust rows; no test-selection false green.

The Rust tree consumes old paths rather than retaining DAG parent versions. This is an ephemeral in-memory comparison, not an optimized persistent DB or native parallel candidate. 1M has one repetition; p99 with very few blocks is descriptive only. Native compilation and results are unconfirmed: local environment has no Cargo/rustc. Verify exact-head job and explicit RQ01_RUST3_CROSSCHECK PASS before drawing any speed conclusion.

## 3. Remaining gates

Continue existing native [DAG trace](https://github.com/qaspa-org/qaspa/actions/runs/47910000152), [pruned P2P transport](https://github.com/qaspa-org/qaspa/actions/runs/47912681807), the matched Rust run, negative receiver and lifecycle tests, real storage/10 BPS/ARM64, then independent crypto assurance and owner D19. See [receiver integrity](UTXO_COMMITMENT_RECEIVER_INTEGRITY_2026-12-07.md) for the independent source-shaped consistency finding. These are distinct from current B transparent payment work. Keep narrow M0 claim unless/until the state-authentication property is explicitly selected and qualified. No extra gates or branch-protection changes.

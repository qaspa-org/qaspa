# Qaspa PQ research-only executable fixtures

**Current index:** [Research Library](../README.md). For current RQ-01 results use [decision evidence](../UTXO_COMMITMENT_DECISION_EVIDENCE_2026-12-07.md), [RocksDB/P2P results](../UTXO_COMMITMENT_STORAGE_TRANSPORT_RESULTS_2026-12-07.md) and the exact-head [DAA/opening receipt](rq01_daa_reacceptance_receipt.json). The sections below retain historical fixture results; their PASS labels refer only to each stated model or test.

**These scripts are independent toy/source-semantic checks, not Qaspa Rust tests, consensus acceptance, formal cryptographic proofs, peer-network E2E or audit certificates.** They use Python 3's standard library and disposable deterministic integers; they do not use private funds or the current wallet storage.

## D19 and ML-DSA assurance follow-up — 9 December

[Measured report and reproduction](../CRYPTO_ASSURANCE_CHECKS_2026-12-09.md) records
the new bounded checks. Unlike the earlier Python-only fixtures, this follow-up
also includes explicit native harnesses that link the unchanged production
`kaspa-mldsa` crate, independent Python/OpenSSL references, and libsodium-backed
MuHash composition. The report distinguishes each evidence layer and its external
dependencies; none is a cryptographic audit or a new required CI gate.

- `mldsa_independent_checks.py` verifies pinned official NIST inputs, the existing
  Qaspa canonical corpus, independent signatures and retained fresh Rust output.
- `mldsa_payment_harness.rs` / `mldsa_nist_harness.rs` exercise the actual payment
  crate and exact locked ML-DSA dependency through isolated build manifests.
- `rq01_assurance_checks.py` compares independent C/Python composition, source
  known answers and retained native roots. Version-1 synthetic serialization
  shapes are not native consensus acceptance.

All private seeds in these fixtures are explicitly public/disposable test
material. The independent Python implementation is educational/nonconstant-time
and must not be used for production keys. See the report and JSON receipts for
exact pins, counts, commands and excluded claims.

## New independent queue/Merkle and SQLite investigations — 7 December

- [Minimal exact-base hash-queue invariant script](hash_queue_consensus_regressions_min.py): 5,000 deterministic operations, empty-after-drain root, and minimum 6-coin/2-spend batch cleanup root divergence under synthetic records.
- [Toy SQLite atomic state update](utxo_sqlite_atomicity_spike.py): one DB transaction vs intentionally split UTXO/queue/root writes with reconnect. It is **not RocksDB** and cannot simulate power loss.
- [Measured 8k/50k/200k Merkle comparison and source assumptions](../UTXO_COMMITMENT_THREE_WAY_SPIKES_2026-12-07.md). The larger Python prototype and raw JSON samples were supplied as a conversation archive, not automatically accepted as production consensus.

Run the two new repository fixtures with Python 3 (no external packages) from the repository root. They must *not* become required PR CI gates or be described as a Rust/Kaspa/Qaspa network qualification.

## Compressed tree and exact queue rollback — 7 December

- [Persistent crit-bit trie vs baseline queue](utxo_persistent_trie_spike.py): five shared synthetic workloads, full-record DAA replacement, independent sorted build and full set oracle. [Recorded raw JSON](utxo_persistent_trie_results_2026-12-07.json).
- [Reversible queue journal](utxo_queue_journal_spike.py): 1,000-block branches A/B/A; 3,000 forward + 3,000 inverse transitions, checks every previous queue root and exact parent events/live indices. [Recorded raw JSON](utxo_queue_journal_results_2026-12-07.json).
- [Full research and source map](../UTXO_COMMITMENT_DAG_TRIE_DECISION_2026-12-07.md). Both scripts run from the repository root with Python 3 and assertions enabled; neither is native consensus, real GHOSTDAG or RocksDB qualification.

## Reproduce

```sh
python3 docs/product/research/fixtures/hash_queue_model.py
python3 docs/product/research/fixtures/hash_queue_adversarial_checks.py
python3 docs/product/research/fixtures/wallet_acceptance_counterexample.py
```

**`hash_queue_model.py`:** seed `20261207`, 100,000 creates/spends, 55,126 creates / 44,874 spends, 10,252 remaining live UTXOs, 13,506 queued events, max observed queue bound occupancy 0.697531, 101 full-chain/last-sign checkpoints, 1,223,959 SHA-384 calls **including check/recompute costs**. Uses a deliberately O(N) live oracle and simplified record identity. No real node/DB, selected-parent ordering or fee benchmark.

**`hash_queue_adversarial_checks.py`:** depth-14 unique symbolic reachable-state enumeration: 119,323 checked states, 258,533 transitions, no `len(queue) > 2*N+2` or reconstructed-set mismatch. Synthetic newest/oldest/alternating/random creates/spends over five cycles of 2,500 steps each, plus full drains, gave peak occupancy ratios 0.760870 / 0.842995 / 0.792793 / 0.839286. Newest-first **in-memory** batch checks linked 27 events across seven batches and rejected a mutated last event. **Finite symbolic experiments do not prove the unbounded size theorem, cryptographic security, valid Kaspa record encoding, atomic rollback, or BlockDAG correctness.**

**`wallet_acceptance_counterexample.py`:** source-level Boolean `PaymentKeyInventory::reconcile` condition admits a false `Accepted` outcome for an ordinary non-restored TxA when a distinct valid TxB spent the same outpoint. Independent selected-chain oracle says TxA was never accepted. The script's `PASS` means **the model exposes an incorrect inference**, not that Qaspa Rust/real network reproduced a bug. The follow-up belongs to Wallet #37 P1-05/H4's negative tests on actual trusted node accepted-tx identities. It is not a reason to hold W1 durability or H2 key-coverage slices.

## Reading

[Assurance and regression research](../PQ_UNCERTAINTY_ASSURANCE_REGRESSION_2026-12-07.md), [existing original Kaspa hash-queue design analysis](../UTXO_COMMITMENT_SECURITY_RESEARCH_2026-12-07.md), [MVP research index](../README.md).

If a fixture changes, record the exact Git SHA, Python interpreter, seed, commands, observed output and a clear statement of which *real consensus or wallet claim it did not validate*. Never treat source/model `PASS` as genuine Rust CI/E2E or independent PQ cryptography certification. More realistic tests should be implemented in the **existing owning PR** when their exact dependency is ready, not in a second production test harness.

## Native cross-check and fresh snapshot (2026-12-07)

[Report, commands and qualification limits](../UTXO_COMMITMENT_NATIVE_SNAPSHOT_2026-12-07.md). New fixtures: [C++17](utxo_native_spike.cpp), [Python cross-check](utxo_native_verify.py), [native raw measurements](utxo_native_results_2026-12-07.json), [snapshot import](utxo_snapshot_spike.py), [snapshot raw results](utxo_snapshot_results_2026-12-07.json). All 6,588 paired roots, hash counters, 20 negative cases and 256 continuation roots passed on x86_64. C++/libsodium is native algorithm evidence only, not Qaspa Rust/RocksDB or real network qualification. Do not disable assertions.

## MuHash baseline and process recovery (2026-12-07)

[Report and commands](../UTXO_COMMITMENT_MUHASH_RECOVERY_2026-12-07.md): [C++ MuHash reference](utxo_muhash_reference_spike.cpp), [raw measurements](muhash_reference_results.json), [real process-exit SQLite model](utxo_process_recovery_spike.py), [recovery results](process_recovery_results.json). Source vectors and all 12 benchmark final oracles passed; 10 real process exits and 160 continuation pairs passed. Actual Rust/RocksDB and real consensus still NOT RUN. No 1M result.

## Sorted streaming Patricia opening

[Report and exact limitations](../UTXO_COMMITMENT_STREAMING_IBD_2026-12-07.md). Run `python3 utxo_streaming_trie_spike.py` and `python3 utxo_streaming_trie_spike.py --million` from this directory. Raw [matrix](streaming_trie_results.json) and [million result](streaming_trie_million.json). Assertions enabled. Root validation is not actual node state publication, disk or network qualification.

## Version retention and checkpoint/replay

[Report and limits](../UTXO_COMMITMENT_RETENTION_CHECKPOINTS_2026-12-07.md). Run `python3 utxo_trie_retention_spike.py` and `python3 utxo_trie_checkpoint_spike.py`. [Retention results](trie_retention_results.json), [checkpoint results](trie_checkpoint_results.json). In-memory content-addressed node/reference models, synthetic branches, logical byte estimates only. No real pruning, persistence or node E2E.

Matched hash-queue journal fixture: `python3 utxo_queue_retention_spike.py`, [raw results](queue_retention_results.json). 5,936 forward + 5,936 inverse transitions, all roots/journals match; logical payload only.

Compact queue follow-up: `python3 utxo_queue_compact_journal_spike.py`, [raw results](queue_compact_results.json). 522 exact forward/reverse transitions each, six invalid journal cases, 186 checkpoint queries. Root-metadata-only check does not authenticate restored event contents; use full validation in this fixture. No actual node PASS.

Boundary verifier: `python3 utxo_queue_boundary_spike.py`, [raw results](queue_boundary_results.json). Conditional on trusted actual child opening and exact diff, not merely stored roots. 1,802 rollback checks, 1,615 corrupted prefixes and eight other cases rejected; no native DB or node qualification.

## Native DAG trace replay

[Source contract and isolated test](../UTXO_COMMITMENT_NATIVE_DAG_TRACE_2026-12-07.md). `python3 utxo_dag_trace_verify.py --self-test` and [raw local result](dag_trace_selftest.json). Real trace supplied only by native harness; synthetic self-test is not native GHOSTDAG evidence.

## Actual native CI and pruning epoch

[Native runner result and scope](../UTXO_COMMITMENT_NATIVE_RESULTS_IBD_EPOCH_2026-12-07.md). [Selected decoded log evidence and matrix](native_ci_results_47903480502.json), real run SUCCESS at exact HEAD; native RocksDB process-exit smoke 16/16 (not actual consensus crash or power-loss). `python3 utxo_pruning_epoch_spike.py` and [raw model output](pruning_epoch_results.json): 80 schedules, 7 mislabeled pages under modeled marker-only check vs 0 with position guard; not demonstrated native race.

## Receiver stream integrity

[Source audit and candidate guard](../UTXO_COMMITMENT_RECEIVER_INTEGRITY_2026-12-07.md). `python3 rq01_ibd_receiver_spike.py`: [raw result](rq01_ibd_receiver_results.json), 9,724 bounded streams, 0 map/multiset mismatches among guarded accepted streams. Not actual MuHash collisions, network or native RocksDB tests.

## Same-root queue classification

[Report and matched native experiment](../UTXO_COMMITMENT_PARALLEL_AND_NATIVE_COMPARISON_2026-12-07.md). `python3 rq01_queue_parallel_spike.py`: [raw result](rq01_queue_parallel_results.json), 4,936 exact transition matches including guard boundary and fallback. Sequential model, not threaded performance or native consensus.

## Native DAG artifact, independent MuHash replay and matched Rust results

[Latest scope and exact run references](../UTXO_COMMITMENT_NATIVE_E2E_RESULTS_2026-12-07.md). Run `python3 rq01_native_muhash_verify.py rq01-native-dag-trace.zip` with assertions enabled. Original CI archive preserved; 30 independently recomputed native roots, 2 source vectors, 6 mutated trace negatives. [Matched Rust measurements and receiver log excerpts](rq01_native_e2e_results.json) are decoded from the exact completed native jobs; no full node or cryptographic proof claim.

## Queue full-record identity prerequisite

[Report](../UTXO_COMMITMENT_QUEUE_IDENTITY_AND_STORAGE_2026-12-07.md). Run `python3 rq01_queue_identity_spike.py`; [exact executed result](rq01_queue_identity_results.json). Abstract exact identity reuse witness exceeds 2N+2; 150,000 fresh-accepting-DAA controls PASS. No production reachability or crypto exploit claimed. Matched native storage pilot prepared on isolated branch.

## Completed native storage and P2P results

[Report](../UTXO_COMMITMENT_STORAGE_TRANSPORT_RESULTS_2026-12-07.md), [decoded job evidence](rq01_storage_transport_results.json). Test sources and artifacts are pinned in the report. Existing MuHash transport vs isolated candidate storage; not selected candidate networking or release proof.

## Native-trace candidate snapshot replay and independent write-count oracle

[Decision evidence](../UTXO_COMMITMENT_DECISION_EVIDENCE_2026-12-07.md). Run the two commands there; inputs and exact executed outputs retained. Fresh opening/continuation is a research fixture on native accepted data, not production candidate protocol.

## Completed cross-branch DAA reacceptance

[Exact native artifact](rq01-native-dag-daa-reacceptance.zip), [receipt](rq01_daa_reacceptance_receipt.json), [opening results](rq01_daa_opening_results.json). Run the two independent verifiers as documented in the [decision evidence](../UTXO_COMMITMENT_DECISION_EVIDENCE_2026-12-07.md). No candidate production wire or crypto audit claim.

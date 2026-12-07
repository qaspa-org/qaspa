# RQ-01 — native selected-parent trace harness and independent replay

> **Historical snapshot (8 Dec 2026):** Historical base native DAG trace. The later exact-head run added same-outpoint cross-branch DAA reacceptance and independent opening replay; see [final decision evidence](UTXO_COMMITMENT_DECISION_EVIDENCE_2026-12-07.md).


**Research only; no chosen root, production consensus change, or new required gate.** RQ-01/R21/D19/P0-15. This is the next F1/F2/F3 discriminator after [the retention/rollback experiments](UTXO_COMMITMENT_RETENTION_CHECKPOINTS_2026-12-07.md) and [streaming IBD](UTXO_COMMITMENT_STREAMING_IBD_2026-12-07.md).

## 1. Pinned source and integration contract

Master observed at 7a9428a045852a7a86628384764477bbd621f857. Core #33 source pinned to 7697a66569d52761151e3698cc835c61017a193f (Sync-derived pipeline layout). Read-only source audit:

- `consensus/src/pipeline/virtual_processor/utxo_validation.rs:109–173`: accepted UTXO state is computed from the **selected parent's state**, the selected parent's coinbase, and consensus-ordered mergeset transactions. Accepted transaction records contain the actual source block, transaction index and id. Outputs receive the accepting POV DAA score. The current block's own transactions are validated against that resulting view, but are not blindly inserted into its header commitment. Do not derive a header state by iterating only transactions contained in that header's own block. Do not count coinbases of non-selected-parent merged blocks as ordinary accepted outputs.
- `consensus/src/pipeline/virtual_processor/processor.rs:425–494`: actual per-block mergeset diff, MuHash, acceptance data and status are committed in one batch for UTXO-valid blocks; accumulated relative/virtual diffs are different values. `consensus/src/model/stores/utxo_diffs.rs` explicitly describes lazily computed per-block deltas relative to selected parent. A body tip or header-only block need not have this state.
- `consensus/core/src/utxo/utxo_diff.rs:224–263` cancels transient add/remove entries with the same outpoint and DAA metadata. This is a **net block effect**. A history-dependent queue must specify whether its consensus transition uses this exact per-block net diff or ordered individual accepted transaction effects; the two cannot be silently interchanged or coalesced across blocks. The current experimental queue deliberately uses sorted per-block removals then adds; it is not a selected protocol.
- `consensus/src/model/stores/virtual_state.rs` holds the virtual diff from selected tip to virtual; read the real virtual UTXO store and virtual state under the existing shared lock. `consensus/src/pipeline/virtual_processor/tests.rs` and `consensus/src/consensus/test_consensus.rs` already provide the native processor harness, valid template generation, injected test funding, red/blue reward tests and explicit competing-chain reorg. Reuse these rather than add another consensus implementation or a second state owner.

## 2. Prepared isolated native test

[Research branch](https://github.com/qaspa-org/qaspa/tree/research/rq01-core-dag-trace-20261207), exact commit 552e56f8b13aeeb4e36a4ea18e46a9219f1b70d9, parent the pinned Core #33 revision above. Changes are test-only append to the existing virtual-processor tests, three independent Python fixtures, branch-scoped CI. No production algorithm, schema, genesis, API or active owner branch was changed. No PR or merge of the experimental branch is needed at this stage. Do not merge the research-only workflow into master or Core.

The ignored `rq01_native_dag_trace` test uses existing MAINNET_PARAMS test setup with PoW skipped, two seeded OP_TRUE test funding UTXOs, three sibling blocks (two competing spends of one input and one independent payment), a mergeset containing red blocks, observed acceptance of exactly one of the conflicting transactions and the independent transaction, then a longer valid competing chain from the seeded base. This is **native TestConsensus with real processor/store code but synthetic funded genesis, skipped PoW and legacy test script**. It is not public-genesis, strict PQ signature validation, real ASIC, real P2P or two-node IBD qualification.

The trace exports:
- actual UTXO-valid selected-parent paths of observed sinks (parent-first, including old branch), exact block DAA score, persisted full-record removals/additions, native acceptance source transactions, and native header/store/rebuilt MuHash roots;
- real virtual sink, virtual diff and complete virtual UTXO iterator results under one store lock; native full-set recomputation checked against virtual root;
- conflict-group assertion and observed selection switch, with evidence written only after native assertions. Seeded base is an explicit synthetic trust anchor and is not asserted equal to the production genesis header.

A research-only GitHub workflow on this branch runs the native test with pinned Rust 1.93.0 (used in pinned Core lint workflow), then executes the independent Python replay, requiring a nonempty native trace file. It uploads the trace and result as artifacts when available. The previous unrelated native MuHash/RocksDB research branch is not cancelled or rerun.

## 3. Executed local evidence (separate from native trace)

[Independent verifier](fixtures/utxo_dag_trace_verify.py) and [raw local self-test](fixtures/dag_trace_selftest.json). Python 3.13.5, x86_64. Python compilation and synthetic self-test exit 0. The verifier reconstructs accepted output bytes from transaction id, output index, accepting block DAA, amount, coinbase flag, script version/length/bytes; checks exact full-record removals and additions against an independent map of accepted effects; verifies native-reported roots agree, independently rebuilds canonical trie, performs exact queue rollback/replay for each edge, and compares derived virtual UTXOs with observed actual iterator rows. Its local control uses two competing synthetic branches, one switch and two mutually exclusive acceptance groups. Seven negative cases reject missing selected parent, mismatched native root, missing removal, repeated accepted spend, incorrect virtual set, absent conflict coverage and duplicate outpoint. **No actual Rust trace was supplied to the Python verifier locally**. Local equal fake control strings are deliberately not cryptographic evidence. The native Rust test recomputes MuHash; Python only compares those reported values, not an independent native MuHash implementation.

Reproduce local self-test from fixtures directory:

    python3 -m py_compile utxo_dag_trace_verify.py
    python3 utxo_dag_trace_verify.py --self-test

On the isolated branch, run the exact native test and verifier:

    export RQ01_TRACE=/tmp/rq01-native-trace.json
    cargo +1.93.0 test --locked -p kaspa-consensus --lib rq01_native_dag_trace -- --ignored --exact pipeline::virtual_processor::tests::rq01_native_dag_trace --nocapture
    test -s "$RQ01_TRACE"
    python3 docs/product/research/fixtures/utxo_dag_trace_verify.py "$RQ01_TRACE"

## 4. Status and next exact evidence

| Run | HEAD | Observed state |
|---|---|---|
| [Native MuHash/RocksDB research](https://github.com/qaspa-org/qaspa/actions/runs/47903480502) | 3313245e99b6faa23b66e9472eb2fa61c0f6ae93 | in progress; no PASS inferred |
| [Native Core DAG trace](https://github.com/qaspa-org/qaspa/actions/runs/47910000152) | 552e56f8b13aeeb4e36a4ea18e46a9219f1b70d9 | queued; no compilation/test PASS inferred |

Local environment lacks rustc/cargo and RocksDB; GitHub runner is the native execution path. Review native compile/test output and exact-head job/artifacts before crediting F1/F2/F3. The current fixture only checks a short competing branch, not required real 1/100/1000 depths, PQ acceptance, cross-architecture codec, long retention, real RocksDB interruption/cache coherency, pruning snapshot epoch or two-node IBD. Those and independent cryptographic review remain open. No score changes from preparation of a test. Do not freeze unrelated Sync/Core/Mining/Wallet/Services PRs or claim full production E2E.

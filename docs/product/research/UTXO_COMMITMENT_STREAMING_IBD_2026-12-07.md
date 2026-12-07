# RQ-01 — sorted streaming Patricia opening at one million UTXOs

**Research only, not a selected consensus or production IBD implementation.** RQ-01/R21/D19/P0-15, following [native snapshot comparison](UTXO_COMMITMENT_NATIVE_SNAPSHOT_2026-12-07.md) and [MuHash/recovery reference](UTXO_COMMITMENT_MUHASH_RECOVERY_2026-12-07.md). Observation master d9db82ae99382872b7b693634879031fe6c7c112; source review Core #33 at 7697a66569d52761151e3698cc835c61017a193f. Active owner branches are not modified.

## 1. New decision-changing result: verify root without retaining the tree

The canonical binary Patricia commitment from the earlier fixture can be recomputed over a **strictly ordered full-record stream** using a stack of pending left subtree digests. For each adjacent distinct key pair, their first differing bit determines the split. Close pending subtrees with smaller (less significant) split bits before opening a larger split. Remaining active splits are strictly decreasing, so at most 288 can coexist for the fixture's 36-byte key. Every leaf and internal branch is hashed once, plus the outer root. For N>0, exactly 2N calls. Compare the completed result with a trusted root obtained independently of the peer; neither a prefix nor the peer's claimed record count establishes authenticity.

This is a construction-specific algorithmic bound, not a proof of quantum state-binding or a normative wire format. Production must still stage the actual UTXOs and tree nodes durably, manage branch roots/GC, bound parser allocation and work, and publish only after complete verification. The fixture's 4096-byte record bound is **not** the protocol limit. The tree needs no historical opening events to verify the state root; a queue receiver can also use bounded streaming with disk-backed membership, but must authenticate and transfer its historical opening and reconstruct necessary indexes. No universal whole-node memory or CPU ranking follows.

## 2. Executed experiments

[Source](fixtures/utxo_streaming_trie_spike.py) · [raw matrix](fixtures/streaming_trie_results.json) · [million result](fixtures/streaming_trie_million.json).

Python 3.13.5, x86_64, seed 20261207, same experimental full record and hash tags as earlier Patricia fixture. The verifier is independently implemented from the previous recursive bulk builder. Eight deterministic cases each at chunk sizes 1/17/1024/8192; 100 randomized sets with varying chunk boundaries; one separate million-record run. All roots equal their independent bulk oracle. Negative checks reject duplicate outpoint across a chunk, duplicate with changed metadata, out-of-order key, incomplete/extra records, altered full record, malformed length/coinbase, wrong independently supplied root, byte/record/count limits, and reuse/publication of a failed receiver (13 cases). Concentrated key and mixed-record cases are synthetic, not assumed reachable real blocks. No cryptographic collision search, network, or database test.

| Input | N | Maximum pending digests | Logical frontier bytes | Verified |
|---|---:|---:|---:|---|
| Empty/single | 0/1 | 0 | 84 | 8 chunk runs |
| Hash-distributed | 10,000 | 14 | 784 | 4 |
| Hash-distributed | 200,000 | 19 | 1,034 | 4 |
| 10 grouped txids | 10,000 | 12 | 684 | 4 |
| Variable script length (0–4033) | 512 | 10 | 584 | 4 |
| Artificial comb, left | 289 | 1 | 134 | 4 |
| Artificial comb, right | 289 | 288 | 14,484 | 4 |
| Hash-distributed | 1,000,000 | 21 | 1,134 | 1 |

**133 successful root comparisons** (32 deterministic, 100 randomized, 1 million), 13 negative cases. Logical frontier = 50 bytes per pending digest+bit, 48 bytes current digest, 36 bytes previous key. This excludes record/chunk buffers, language/container overhead, counters, independent trusted root, parser, sorting, DB and node state. A 288-stack synthetic comb attained the bound; this is not evidence of feasibility/cost of producing such a shape from valid transactions.

Million-record run: 95,000,000 raw record bytes, 2,000,000 hash calls, 252,999,953 hashed bytes, bulk oracle 15,037.513 ms, streaming validation 3,124.336 ms, chunk=8192; process elapsed 21.84 s, max RSS 793,692 KiB, exit status 0. RSS is whole experiment including generation/sorting/full-tree oracle and is **not** streaming verifier memory. Timing is one local run; do not treat as actual P2P throughput. The separate prior three-way C++ million run printed oracle PASS before timeout during overall process lifetime, so remains not a clean benchmark; no timings from that incomplete invocation are used as qualified results. Native actual Rust control remains a distinct experiment.

Reproduce from fixtures directory:

    python3 utxo_streaming_trie_spike.py
    /usr/bin/time -v python3 utxo_streaming_trie_spike.py --million

Do not use -O. Times are observational; root/call counts and acceptance/rejection are deterministic.

## 3. Existing RocksDB/IBD order could avoid a second sorting index

Pinned Core #33 source:

- consensus/src/model/stores/utxo_set.rs: UtxoKey::as_ref trims high zero bytes from the little-endian u32 output index (keeps at least one byte); conversion restores zero padding. DbUtxoSetStore::seek_iterator maps stored keys back to outpoints. For canonical encodings with same 32-byte txid, comparing trimmed index byte strings has exactly the same ordering as comparing all four little-endian bytes. If neither string is a prefix, the first differing byte is identical in both forms; if one is a prefix, its omitted bytes are zeros and the longer canonical string has a nonzero trailing byte. Thus shorter sorts first in both representations. This is **byte order, not numerical index order**: 256 precedes 1. Executed model check: 165,535 distinct index values, including all u16 and deterministic u32 samples; injectivity and full-vs-trimmed order PASS.
- database/src/access.rs:215–251, seek_iterator uses a prefix-bounded forward RocksDB iterator; skip_first skips the cursor entry without checking its identity. It is correct only under the appropriate stable-range/cursor contract. No confirmed production bug.
- protocol/flows/src/v7/request_pruning_point_utxo_set.rs: handle_request uses 1,000-record chunks, resumes from the previous outpoint, releases and reacquires session across batch requests and passes the expected pruning point. This is an existing natural ordered transport candidate; must qualify stable pruning epoch across all pages, duplicate/gap handling and actual DB comparator/config before relying on it.
- protocol/flows/src/ibd/flow.rs:674–693 currently accumulates MuHash across chunks and calls import_pruning_point_utxo_set. consensus/src/pipeline/virtual_processor/processor.rs:1126–1183 verifies against header, advances pruning-set marker, copies UTXOs to virtual, validates pruning block transactions, marks state. Do not expose an unauthenticated staging set or change status-publication sequence silently.
- RocksDB primary docs: https://github.com/facebook/rocksdb/wiki/Iterator ; https://github.com/facebook/rocksdb/wiki/Basic-Operations ; https://github.com/meta/rocksdb/wiki/RocksDB-Overview ; https://github.com/meta/rocksdb/blob/main/include/rocksdb/comparator.h . Iterator provides point-in-time view; independently created iterators are not automatically the same snapshot. Long scans may pin resources; explicit snapshots are not persisted across restart. Bytewise comparator ordering is lexicographic unsigned bytes. Check actual preset/comparator and source-level epoch lock/recovery before claiming reuse works. None of these docs or synthetic tests verifies real Qaspa snapshot correctness.

**Avoid overengineering:** If the existing source ordering/epoch contract is qualified, a selected canonical trie could verify from the existing paginated raw set instead of a second permanent sorted index or entire extra in-memory tree. A stream check alone is insufficient to construct/persist the active commitment state. Do not introduce a parallel database or second state owner on the basis of this result. No format selected; if the eventual key order is numerical index or hashed outpoint, this reuse argument must be reevaluated.

## 4. Remaining decision-sensitive acceptance

| Gate | Refined acceptance, not yet production PASS |
|---|---|
| F1 | Independent Rust full-record encoder vectors and exact byte sort incl. variable index length, ARM64, malformed inputs |
| F2–F3 | Actual GHOSTDAG accepted per-block diff, selected-parent switch, reorg depths 1/100/1000, state retention, reapply/reopen |
| F4 | Existing research-only native RocksDB process exits test actual WriteBatch with sync false/true and synthetic byte markers; extend to real UTXO/commitment stores, deleted keys, in-process caches and actual lifecycle after selecting a prototype. Do not equate process exits with machine/power-loss guarantee. |
| F5 | Native two nodes, independently chosen trusted pruning header, actual ordered chunk reconstruction, no skipped/duplicate keys, changed pruning point across session, disconnect/resume, bounded bytes before allocation, corrupt data rejection, no publish prior to root check, equivalent replay and subsequent accepted blocks |
| F6 | Independent cryptographic review of state binding/quantum threat model/width |
| F7–F9 | Native actual MuHash control, matched native queue/trie and real persistence cost, threaded/block workload, GC, RAM/WAL/compaction/network, 10 BPS and long history economics |
| F10 | Explicit owner-approved root semantics and activation/Genesis; old-node compatibility, rejection and launch claim |

At observation time the isolated branch research/rq01-native-qualification-20261207 HEAD 3313245e99b6faa23b66e9472eb2fa61c0f6ae93 has existing workflow run 47903480502 queued. Older run 47903064881 at c779e0e was cancelled. The workflow is branch-scoped, research-only, and not a new merge gate; no duplicate run, PR, change to existing branch or claimed native PASS here. It runs actual MuHash library vectors/control and RocksDB synthetic WriteBatch interruption probes. Inspect exact-head jobs/logs before recording results. No rustc/cargo or RocksDB locally; direct git network DNS unavailable in this environment, official GitHub connector used.

Decision: **T's set-only verification and likely reuse of source order are stronger operational evidence**; Q still has the measured hot-path advantage and distinct history/recovery costs. Keep M0 narrow claim as low-complexity release-policy choice. Retain previous reliability/confidence/complexity/LOC estimates rather than inflate them from synthetic streaming evidence. Full node resource and cryptographic assurance remain open. This research changes neither accepted Stage B scope nor Sync/Core/Mining/Services/Wallet merge gates.


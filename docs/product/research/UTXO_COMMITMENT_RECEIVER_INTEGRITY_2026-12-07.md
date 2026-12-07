# RQ-01 — receiver consistency, bounded snapshot stream and fixed-root assurance

7 December 2026. Research only, no consensus change, no new mandatory gate. Follow-up to [native results and pruning epoch](UTXO_COMMITMENT_NATIVE_RESULTS_IBD_EPOCH_2026-12-07.md). Source checked at Core commit f4442f17f56c3bc13f9ea75ef319cd9a051ee160; earlier research runs remain pinned to their own commits.

## New source finding: incoming multiset versus persisted map

- [Consensus append, lines 1135–1148](https://github.com/qaspa-org/qaspa/blob/f4442f17f56c3bc13f9ea75ef319cd9a051ee160/consensus/src/consensus/mod.rs#L1135-L1148) writes every received chunk to the pruning store, then combines a MuHash contribution for every received record. [Store](https://github.com/qaspa-org/qaspa/blob/f4442f17f56c3bc13f9ea75ef319cd9a051ee160/consensus/src/model/stores/utxo_set.rs) keys by outpoint; repeated writes replace its value. Incoming record multiplicity and persisted map multiplicity are therefore different under duplicate input.
- [Import, lines 1125–1193](https://github.com/qaspa-org/qaspa/blob/f4442f17f56c3bc13f9ea75ef319cd9a051ee160/consensus/src/pipeline/virtual_processor/processor.rs#L1125-L1193) compares the accumulated incoming MuHash to the accepted pruning header, then copies the persisted map to virtual and validates pruning-point transactions. This is **not a demonstrated collision, successful malicious snapshot, or monetary validation bypass**. A different incoming multiset must still meet the authentic commitment, and pruning-point transaction validation remains in force. It is a structural integrity invariant worth enforcing before any replacement accumulator is considered.
- [Receiver stream, lines 142–203](https://github.com/qaspa-org/qaspa/blob/f4442f17f56c3bc13f9ea75ef319cd9a051ee160/protocol/flows/src/ibd/streams.rs#L142-L203) has a per-message timeout and requests the next batch at fixed chunk intervals. Its displayed implementation has no explicit nonempty-progress check, global budget or duplicate-key check. Other decoding/transport constraints were not exhaustively audited; do not infer an unbounded resource exploit from this alone.
- [Sender](https://github.com/qaspa-org/qaspa/blob/f4442f17f56c3bc13f9ea75ef319cd9a051ee160/protocol/flows/src/v7/request_pruning_point_utxo_set.rs) walks 1,000-record DB pages, so a final empty page is possible for an empty set or exact multiple of page size. An unconditional ban on empty chunks would break this honest case. [DB key encoding](https://github.com/qaspa-org/qaspa/blob/f4442f17f56c3bc13f9ea75ef319cd9a051ee160/consensus/src/model/stores/utxo_set.rs) uses txID plus trimmed little-endian index; do not assume numeric index order equals DB byte order. The previous pruning-epoch finding still applies: point movement and UTXO advancement occur before acquisition of the destructive prune write guard.

## Executed independent bounded regression

[Fixture](fixtures/rq01_ibd_receiver_spike.py), [raw output](fixtures/rq01_ibd_receiver_results.json). Run with Python 3 and assertions enabled. The exact fixture SHA-256 is 0e1619aad4df101c280977909126d0984c3dbd3404887384af6068df9ca31e07. It enumerates all streams of up to three pages of at most two records over two keys and two values; no hash, network, Rust or actual RocksDB is used. Independent exact sorted multiset/map equality rather than digest equality is the oracle.

| Result | Count |
|---|---:|
| Streams examined | 9724 |
| Incoming multiset differs from persisted map in permissive model | 9616 |
| Rejected by candidate receiver guard | 9706 |
| Accepted by guard | 18 |
| Accepted streams with differing map and multiset | 0 |
| Explicit honest page-layout checks | 12 |

Counts describe exhaustive small synthetic input space, **not probability, actual peer acceptance or a cryptographic exploit**. The candidate guard maintains only the previous DB-order key plus empty-terminal status, accepts the legitimate final empty page, and rejects duplicate/decreasing keys before writing. A production version must confirm canonical order and compatibility across supported wire versions (otherwise use a duplicate check against the existing store, not a second independent map). It must validate an entire chunk before committing it; distinguish bad peer data from transient pruning-point movement, and define a resource/progress policy that does not reject legitimately large states.

## Crypto assurance: explicit conditional claim, not an audit

The original [MuHash security argument](https://cseweb.ucsd.edu/~daniele/papers/IncHash.html) assumes discrete-log hardness. This cannot support a post-quantum certification by itself. The final 256-bit digest does not reestablish the missing algebraic security reduction. Nor does loss of the assumption prove an efficient fixed-root forgery for the real canonical UTXO input domain.

The [hash-queue proposal](https://gist.github.com/someone235/cdaec4cd48a3447621f0e70f77769bd0) distinguishes fixed authenticated root from an attacker-chosen pair of roots. Conditional classical-opening argument: if two different valid openings have distinct endpoint tuples with the same root, they collide at the outer hash. If they have the same endpoints and exact event count but different event bytes, walking backward from the tail reveals a first distinct link input with equal output; if event bytes are identical but live records differ, they collide in the record hash (assuming canonical injective encoding and uniqueness). A canonical Patricia root has an analogous first divergent tagged node/leaf argument. Both need an unambiguous verifier, complete opening, exact count/ordering, separately domain-tagged canonical encodings and an authenticated header; a prefix or peer-chosen root is not sufficient.

For ideal 256-bit outer hash, fixed-target query scale is 2^128, unrestricted collision scale 2^(256/3); a 384-bit internal hash has ideal unrestricted collision scale 2^128. This is a generic query-model distinction, not hardware estimates or a complete proof for BLAKE2b or the scheme. Quantum interactive proof/rewinding settings can require stronger notions than ordinary collision resistance ([reference](https://drops.dagstuhl.de/entities/document/10.4230/LIPIcs.TQC.2023.2)); do not import that stronger guarantee into this classical P2P snapshot protocol without a specific security game. External crypto reviewer must examine malicious header selection and multiple targets, arbitrary openings, resource limits, exact codec, hash choice and downgrade/activation. No reviewer independence is claimed here.

## Remaining qualification and narrow follow-up

1. Native positive transport: existing run 47912681807; confirm exact-head job, actual proof-download and UTXO import, full three-node state equality and post-IBD extension. Existing DAG trace run 47910000152 remains independent. Do not cancel or duplicate either run.
2. Add negative native coverage once positive harness executes: duplicate across pages with different metadata; order mismatch under confirmed codec; terminal empty page; premature DONE and wrong root; disconnect/retry; pruning movement; interruption before stable publication; exact persisted-map root and continuation on archive comparison. No silent production change or mandatory gate.
3. Native fair benchmark: same Rust compiler, hash family/width, record stream and per-block workload; measure serial and same-root parallel mode separately; disk writes/RSS/p99 and ARM64/real blocks. The current native MuHash benchmark is not a qualified three-way Rust or DB comparison.
4. Independent cryptographic qualification remains open. Retain M0 only under explicit narrow PQ-payment claim until decision D19. No change to Stage B/A, production consensus, active owner PRs, or branch protections.

Estimated follow-up for a narrow receiver guard and tests, if authorized after native reproduction: 100–250 changed LOC, complexity 4/10, confidence 6/10 (depends on wire order and compatibility); no second state store. No new feature or consensus selection authorized by this research.

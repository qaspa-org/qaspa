# Six prelaunch priorities — implementation and qualification plan

**Updated:** 13 December 2026 (Europe/Kiev). **Owner request:** detailed bounded plans, implementation end to end, repeated internal review and fixes until no critical findings remain. **Inspected source:** master `615b8f4b2c99a018d71ed58b8f44a187b6f525a5`; predecessor research `c28f92a50cf98102c0c99bb16239394562852469` in PR #90. This document refines the existing MVP/phase packages; it is not a second roadmap or an assertion that planned changes are implemented.

## 0. Delivery contract, decisions and order

The accepted product remains Stage B transparent PQ digital cash, then first Stage A receiver unlinkability on unchanged released-B rules. Existing core, wallet, mining and service owners remain the owners. No token runtime, smart-contract VM, ZK system, new PoW, pool accounting, automatic consolidation, HD wallet rewrite, generic upgrade framework or unrelated upstream synchronization is included.

The current user request authorizes bounded implementation choices and internal/AI-assisted cryptographic review. It does not authorize erasing a funded chain, purchasing infrastructure, choosing arbitrary permanent Mainnet economics, publishing secrets, or claiming an external audit. No external-auditor procurement step is needed. Required repository checks and real release qualification remain in force.

| Priority | Existing decisions/packages | Concrete deliverable | Completion boundary |
|---|---|---|---|
| 1. Authenticated state | D19/R21, P0-14/P0-15, P2-08 | Selected hash-based complete-UTXO commitment, DAG/storage/import integration and explicit crypto argument | Correct accepted-header-bound recovery, continued spend, retention/resource evidence and reviewed claim |
| 2. Public profile and authorization | D02–D05, P0-03–P0-09, P2-01/P2-02 | One explicit known profile with consistent genesis, Chain ID, address/signing/consumer mappings | Exact vectors and actual producer/consumer path; public deployment separately authorized |
| 3. Monetary/mining parameters | D07/D17, P2-02/P2-03/P2-07 | Reviewable numeric disposition, independent genesis/emission/reward ledger and DAA/maturity evidence | Product-selected release values and qualified actual reward/spend semantics |
| 4. Resource budget | D06/D18, P0-10/P1-03/P1-05/P2-04 | Derived shape/accounting report, bounded normal-load and reward-spend measurements | Declared target met on identified hardware/topology, not an inferred TPS claim |
| 5. Wallet lifetime | D08–D10/R22, P1-04–P1-07 | Capacity visibility and measured finite growth-only continuation retaining keys/originals | New ordinary spend beyond old limit, late funds, reopen and backup recovery |
| 6. Release/data compatibility | D08–D13, P3-02/P3-06–P3-08 | Actual format capabilities, exact selected API money, existing bundle update/restore qualification | Real artifacts and populated data transitions; node DB, SQL and wallet formats remain distinct |

### 0.1 Selected engineering route and remaining public decisions

Use **T32**, a canonical compressed binary tree with 32-byte BLAKE2b digests, as the bounded implementation candidate in a distinct controlled qualification profile. This is an engineering selection under the implementation request, not final public activation or a new claim of uniform 128-bit quantum collision security. The old MuHash pilot and its genesis must retain their existing bytes and semantics. Section 1 fixes the precise construction and evidence still needed. T48 is optional and excluded from the baseline; no speculative 96-character SQL migration is required for T32.

Wallet continuation uses **finite growth without deleting keys or signed originals**, keeping payload version 3 unless source review establishes a real incompatible schema change. Key and operation ceilings are selected independently after measurement. No unlimited-lifetime claim follows from a higher ceiling.

D07 explicitly reserves permanent monetary values for the product owner; D18 reserves the public operating target. On 13 December 2026 the owner accepted the Testnet bundle and measurement target in section 7: 10 BPS from genesis, 1,000 DAA maturity, test emission without a premine, ML-DSA-44 and T32 after qualification; 10 payments/second for an hour on Linux x86_64 with 4 CPUs, 16 GiB RAM, SSD and a 100-Mbit/s target. The owner subsequently supplied one shared Intel i5-13500 host (`workers-fsn1-01`, 20 logical threads), 2–3 software-miner processes and a HeavyHash CPU microbenchmark of about 0.55 MH/s per thread, with an estimated whole-host 6–11 MH/s before shared-load/hyperthreading effects. This identifies the bootstrap scenario; it is not a measured end-to-end network hashrate. The engineering candidate now fixes one conservative aggregate of 6 MH/s, compact target `0x1e1bf647`, and a deterministic public genesis. Independent arithmetic and source vectors pass; native startup/rate-change and consumer qualification remains required. Mainnet values and public deployment remain separate. Candidate coding, reference vectors, local execution and review continue independently. There is no authorization to silently replace the persistent pilot.

**Later operational sequencing recorded in master on 13 December:** [the owner follow-up](OPEN_DECISIONS.md#owner-follow-up-13-december-2026) keeps MuHash available for the nearest standalone operational Testnet and explicitly continues this bounded T32 work. The `pq-testnet-1` T32 bytes in section 7 are an explicit implementation/qualification candidate; successful tests do not automatically replace the selected operational release manifest. Reconsider that manifest explicitly if T32 qualifies before the rest of the release. Do not silently change this candidate's root, reset the old pilot, add an automatic fallback, or treat the operational sequencing update as cancellation of the six-priority implementation. Mainnet remains a separate review and monetary decision.

### 0.2 Execution order and joining work

1. Resolve the current research branch against the inspected master, preserving merge ancestry and historical receipts. Integrate this detailed plan and cross-review findings into existing navigation.
2. In parallel implement the independently useful virtual-state publication fix, derived effective-profile/resource evidence, wallet capacity/format reporting and meaningful measurement fixtures.
3. Freeze T32 domains/codec/vectors and implement its persistent tree, DAG transitions, root ownership/pruning and live-record import. Review scheme and composition separately.
4. Instantiate a distinct controlled known profile; retain the old pilot. Complete Rust/native, address, RPC, bridge/miner and Services consumer mapping before calling the new profile supported.
5. Measure finite wallet growth and implement the smallest supported increase. Qualify new spending beyond the old cap and loss-of-working-copy recovery, preserving all old keys and originals.
6. Integrate affected release/profile/format fields through the existing Services bundle, preserving #55/#84 ownership and ancestry; consume #91's separate node-role update contract without duplicating it.
7. Run the existing affected native/real-node/wallet/service/recovery checks on the actual combined source, inspect failures and fix them. Join authenticated node recovery to a real restored-wallet spend. Then review the exact candidate and perform the authorized PR integration with protections intact.
8. Record implemented, qualified, unselected and not-run outcomes separately in the existing decision/launch/status records. Public/Mainnet closure still needs its actual selected values and authorized deployment evidence.

Independent work must continue when another step awaits a concrete owner input. A queued/running check or deployment is waiting, not a blocker. Wait for the existing run rather than starting duplicate work to avoid the queue. A skipped required scenario, a receipt from an older tree, a synthetic fixture or a local peer topology cannot be reported as the missing full E2E or public hardware result.

### 0.3 High benefit at small incremental cost

| Small change | Why it matters | Scope limit |
|---|---|---|
| Publish virtual state only after its DB batch succeeds | Readers cannot observe the staged replacement as committed state | No generic transaction engine or claim that unrelated eager caches rolled back |
| Show retained/covered capacity and useful exhaustion reasons | Users can plan continued receive/change/spend use before the finite ceiling | No key deletion, speculative batching or background consolidation |
| Derive effective profile and format facts from their owners | Source SHA, runtime settings and actual data compatibility become reviewable together | Extend existing report/manifest; no new registry or copied authority |
| Preserve independent arithmetic and exact units | Nominal emission, created reward, accepted supply and spendability stay distinguishable | Reuse current references; do not mirror every implementation line in tests |
| Bound version/profile acceptance explicitly | Unknown network suffixes and old backups cannot silently become another chain | Only known mappings; preserve old serialized discriminants and profile bytes |
| Tie recovery receipts to a new actual spend | A readable backup or imported snapshot becomes useful evidence of recovered control | Test owned disposable funds; no third-party exploitation or production-key substitution |

Estimates below are changed handwritten production/helper and focused verification lines, with documentation separate. They are provisional planning judgments, not remaining measured LOC, schedules or security scores. Shared profile/bundle/E2E work is counted once; alternatives are not added together.

## 1. Post-quantum state binding and recovery

### 1. Recommended outcome and exact scope

Replace the algebraic state-commitment dependency with **one canonical hash-based commitment to the complete live UTXO map**, including its consensus metadata. Retain one authoritative UTXO database. Derive block/virtual/pruning roots from the already accepted DAG transitions, and verify downloaded state against the root in an independently accepted header before publishing a ready state. The release statement must identify its security assumptions and numerical limits; passing E2E is evidence of integration, not a proof of binding.

**Recommended engineering candidate: T, the canonical compressed binary Patricia tree over full outpoints.** The recommendation follows a concrete requirement: a node should be able to rebuild the same state root from live records alone, using the present snapshot model, without obtaining a second authenticated event history. It deliberately differs from the existing dossier's cost-first recommendation of queue Q. Q remains cheaper in the measurements, but its root is history-dependent; choosing Q also means choosing new snapshot-opening, historical-order, retention and rollback semantics. Implement one selected candidate, not both and not a generic runtime registry.

The existing dossier's one-million-record RocksDB sample reports **total update time across its 64-block experiment**, not per-block latency: 20.482 ms for MuHash, 35.301 ms for Q and 107.432 ms for T. Compacted directories were 141.94, 205.33 and 463.16 MB respectively. Those are synthetic pilot results, not production minimum-hardware or sustained-network promises, and they neither rule out T32 nor qualify its new retention/import implementation. T32 needs its own measured resource qualification before selection in an operational public manifest. Source: `docs/product/research/UTXO_COMMITMENT_DECISION_EVIDENCE_2026-12-07.md`; clarified in `research/TESTNET_CHOICES_AND_MAINNET_REVIEW_2026-12-13.md`.

#### Security target must be precise

Three claims must not be collapsed into one:

1. **An accepted-header opening:** an accepted header fixes the expected root, and the imported canonical map must open that root. Header/PoW/history validation supplies the anchor; the peer's advertised root does not.
2. **Chosen-state collision resistance:** an adversary may influence states and their roots before the anchor exists. This is a different security game from opening a fixed accepted root.
3. **Whole-chain PQ assurance:** signatures, keys, address commitments, transaction identifiers, header hashes, PoW, state commitments, snapshot handling and release/key lifecycle have their own assumptions. Replacing MuHash addresses one dependency.

Freeze an exact hash suite, domains, widths, encoding and claim in D19/P0-15 before calling any profile final. A 48-byte internal digest followed by a 32-byte root has a 32-byte outer bottleneck. A 32-byte root cannot be described as having a generic 128-bit quantum chosen-pair collision margin. A 48-byte state root requires a typed root and changes header serialization, hashing, wire/RPC consumers, storage and genesis vectors. It still does not widen the remaining 32-byte header/PoW/transaction hash boundaries.

The owner's implementation request authorizes ordinary engineering selection and internal review; an old statement requesting an independent provider is not a reason to stop. The implementer should record T plus its exact target as a proposed protocol disposition and implement the candidate in an explicit qualification profile. Do not silently adopt a stronger public security slogan than the reviewed composition supports. If the required target is **128-bit quantum chosen-collision resistance throughout the complete chain**, that is a broader hash-width/protocol decision than changing only this commitment and must be assessed across priority 2's consumers. Neither a test run nor a marketing adjective settles it.

#### Concrete proposal for implementation and eventual public selection

**Round-1 correction: propose T32 as the bounded baseline for review; keep T48 an optional stronger state-root profile.** The user requested comprehensive PQ protection, not uniform 128-bit quantum chosen-collision strength at every protocol boundary. That request alone does not justify an expensive width migration. T32 is selected for controlled implementation and review in this plan; public activation remains unqualified until the stated evidence and release decisions close.

T32 uses **BLAKE2b configured for a 32-byte digest throughout, including the exposed state root**, preserving the current header/wire/RPC root width. Its domains follow the existing public-keyed BLAKE2 convention: `H_D(m)` means BLAKE2b with digest length 32 and the ASCII bytes of `D` as its public key parameter. The domain is not a secret authentication key and is not prepended to `m`. Freeze these four exact names: `QaspaUtxoEmptyT32V1`, `QaspaUtxoLeafT32V1`, `QaspaUtxoBranchT32V1`, `QaspaUtxoRootT32V1`. Compute `node_empty = H_empty("")`, `node_leaf = H_leaf(canonical_full_record)`, `node_branch = H_branch(split_bit_LE16 || left_digest32 || right_digest32)` and `state_root = H_root(record_count_LE64 || node_digest32)`. The traversal key is transaction-ID bytes followed by the full LE32 output index, with MSB-first bits within each byte (288 bits total). Count arithmetic is checked and only canonical Patricia structure is valid. The independent Python builder uses `hashlib.blake2b(..., key=..., digest_size=32)` and independently constructs the tree; it does not call the Rust updater. This exact construction supersedes the illustrative prefix-concatenation notation and the earlier 384-bit-node/256-bit-root experiment. No generic hash-width framework is needed.

Proposed claim: **complete live-state binding and reconstruction use an explicitly reviewed hash-based commitment with 256-bit outputs and no discrete-log security dependency in that commitment.** State the fixed-root, chosen-state and multi-target games separately, with their actual assumptions. Do not assert a uniform “128 quantum bits,” practical attack cost, NIST category certification or formal whole-chain proof from output length. NIST's broad security categories are defined relative to reference primitives and computational resources; they are not the idealized collision-query exponent. FIPS 204 places ML-DSA-44's parameter set in Category 2 subject to its implementation/RBG conditions. Neither fact automatically assigns the Qaspa composition a category. See section 8 for the internal review correction and the linked primary standards; no NIST category is assigned to this composition.

T48 has a real optional benefit: a wider state commitment increases its own generic collision/preimage margin. It requires 48-byte nodes and a 48-byte exposed root with a typed header/wire/RPC/storage interpretation, not truncation to 32 bytes. It leaves existing outer header, PoW, transaction-ID and payment-key commitment widths unchanged. Therefore it does not deliver uniform 128-bit quantum collision strength for the complete chain and is not the default prerequisite for “PQ” terminology. Select it only if the owner accepts the stronger state-specific target and added compatibility/resource cost, or a reviewed threat/composition requirement establishes its necessity.

The user's implementation authorization supports independent preparation and qualification work. Before irreversible public activation, the resulting public profile, reviewed claim and resource envelope must be accepted with priorities 2–4. If a stronger system-wide width objective is requested, present that as a distinct scope decision. T32 is still a consensus interpretation change requiring a fresh selected identity/genesis or an explicit funded-chain migration; unchanged field size does not authorize reinterpreting an existing chain.

### 2. What is already implemented and must be preserved

| Current source owner | Established behavior | Consequence for the change |
|---|---|---|
| `consensus/core/src/muhash.rs` | Full record binds transaction ID, output index, accepting DAA score, amount, coinbase status, script version and script bytes. | Preserve all fields; do not reduce identity to outpoint plus amount. |
| `consensus/core/src/hashing/header.rs`; `consensus/core/src/header.rs` | `utxo_commitment` is covered by the header hash and its PoW prehash path. It currently uses the common 32-byte `Hash` type. | Preserve authenticated linkage and explicitly version any interpretation/width change. |
| `consensus/src/pipeline/virtual_processor/utxo_validation.rs` | Accepted state follows the selected parent, consensus-ordered mergeset, accepting DAA context and accepted net UTXO diff. Signature/transaction checks use parallel work. | Change the commitment operation without changing accepted transaction order, reward/DAA metadata or acceptance rules. |
| `consensus/src/model/stores/utxo_multisets.rs`; `virtual_state.rs` | Per-block state and virtual state store MuHash values. | Replace selected-profile representation coherently; do not change only the header-producing call. |
| `consensus/src/consensus/mod.rs` | Import rejects duplicate outpoints within and across chunks before changing the imported accumulator/store. | This fix is already present. Retain it and regression-test it; do not count it as new work. |
| `consensus/src/pipeline/virtual_processor/processor.rs` | Import compares the incoming root with the accepted pruning header and independently recomputes persisted records during copying. | Preserve the independent materialized-store check, bounded copying and no-success-on-mismatch behavior. |
| `protocol/flows/src/ibd/flow.rs`; `v7/request_pruning_point_utxo_set.rs` | Current P2P transport sends live `(outpoint, entry)` records tied to the expected pruning point. Completion/stability follows successful import. | T can preserve that transport payload model; Q cannot obtain its complete authenticated event opening from these records alone. |
| `consensus/src/pipeline/pruning_processor/processor.rs` | Pruning advances UTXO state through accepted diffs and deletes obsolete per-block stores. | Tree root/node retention must follow the existing DAG/pruning ownership, not a linear-height assumption. |

Current source has a separate small improvement worth implementing immediately: `DbVirtualStateStore::set_batch` and `set` publish `lkg_virtual_state` before their database operation completes. `commit_virtual_state` submits the final WriteBatch afterward, while LKG readers are lock-free. `CachedDbItem::write` also updates its shared cache before serialization/write. This is a source-observed publication ordering risk; no exploit or reproducible funds-loss event is asserted.

The batch callers include normal virtual commit and pruning-point catch-up (`consensus/src/consensus/mod.rs`); direct set includes pruning-proof application (`consensus/src/processes/pruning_proof/apply.rs`). Check all of them. Moving one ArcSwap store without checking the shared cache and failure policy is insufficient to claim transactional recovery.

### 3. Normative invariants to freeze first

**Record codec.** Start from the existing full record: transaction ID 32 bytes, output index unsigned LE32, accepting DAA score LE64, amount LE64, coinbase boolean with one allowed representation, script version LE16, then explicit script length and script bytes. Reuse existing consensus length/limit rules where they already define the bytes; specify exactly which widths are normative. Root computation cannot depend on Rust serialization defaults, pointers, database prefixes or host byte order.

**Keys.** The tree key is the complete fixed-width 36-byte outpoint. The disk `UtxoKey::AsRef` intentionally trims trailing zero bytes of the output index and produces 33–36 bytes. Decode before deriving the canonical key. Lexical full-key order, numeric output-index order and raw storage order are not interchangeable specifications. Index vectors must include 0, 255, 256, 65535, 65536 and the maximum representable index, plus transaction-ID boundaries. If a sorted bulk builder relies on DB iteration order, establish that equivalence explicitly or normalize through bounded staging storage; do not assume it and do not allocate a full-state RAM sort.

**Tree shape.** Freeze one canonical compressed binary construction: first differing key bit defines the branch; left/right order and bit numbering are fixed; empty, leaf, branch and exposed root have distinct domains and unambiguous encodings. Leaf hashing binds full key and full canonical value. Branch hashing binds the canonical branching descriptor and ordered child digests. Reject impossible/malformed node encodings. Insertion order must not affect a root. The precise prefix/split-bit representation must match the independent reference builder; do not accidentally mix two experimental variants.

**State semantics.** Root means the complete accepted state represented by the current header contract, not “all transactions in this block appended.” The selected parent's coinbase, mergeset acceptance, transient output creation/spending and accepting DAA metadata retain their exact current meanings. Apply the canonical accepted **net diff** to the selected parent's root. Parallel signature checking remains parallel; root mutation and root publication follow an explicitly deterministic transition.

**Publication.** A root, corresponding UTXO map/diff, accepted transactions, status and selected-chain position may be published only as a coherent committed transition. Ready/verified-complete cannot be true for a partial import. Process crash consistency, cache visibility, database-batch atomicity and power-loss durability are distinct contracts.

**Retention.** Live roots include every eligible DAG parent still needed by consensus, virtual and pruning roots, and active readers/imports. No node reachable from any live root may be reclaimed. Releasing a root and reclaiming its exclusively unreachable nodes must be bounded and restart-safe. One UTXO map remains authoritative; immutable tree nodes are its authenticated index.

### 4. Implementation sequence with bounded changes

### Step 1 — decision receipt and consumer inventory

Update the existing D19/R21 disposition with the selected canonical set requirement, exact candidate, security games/target, remaining composition limits and source-qualified review. Attach an explicit list of fields/types and consumer paths affected by the selected width. Use P0-14 for handoff and P0-15 for final qualification; no new “F11” or new universal gate.

Inventory header creation/validation, genesis/preallocation, block/virtual stores, consensus import API, P2P conversions, RPC header conversions, pruning, replay and DB-format opening. Record existing behavior that is intentionally preserved. This is executable now and does not depend on public emission values.

### Step 2 — independently useful publication fix

Separate staging a virtual state in a batch from publishing it to the LKG view. Publish only after `db.write(batch)` succeeds, including pruning-point catch-up. For direct writes, successful serialization and DB write must precede LKG publication. Define the existing process's failure policy: either invalidate/restore staged caches before continuing, or remain failed/unready and restart; never report a coherent recovery that the code does not provide.

Keep this local to the state-store callers unless the source proves a shared database helper change is necessary. Do not introduce a generic transaction/callback framework to fix two batch call sites. Add a focused test holding a staged batch before submission, a successful commit test, and a controlled storage-failure/no-premature-publication check. A delay in staging is not an attack reproduction.

The smallest complete virtual-state boundary is:

1. Add a small staging operation to `CachedDbItem` (or an equally narrow private state-store equivalent) that serializes and calls the writer without updating the shared cache. Add a separate operation publishing an already committed value to that cache. Existing unrelated database stores need not be rewritten.
2. `DbVirtualStateStore::commit_batch` consumes the caller's completed batch, stages serialized state without publishing, performs the database commit, then publishes the shared cache and LKG. The virtual-store write guard covers this operation. Callers cannot forget a separate postcommit publication step; there is no general callback engine.
3. For normal virtual commit, the existing batch continues to contain UTXO changes, the virtual state and selected-chain update. For pruning-point catch-up, keep the virtual-store guard alive through the current batch containing new pruning metadata, body tips, selected chain and `pruning_utxoset_stable = false`. The visible placeholder remains explicitly unready for full-state operations until import completes.
4. Direct `set` delegates to the same commit boundary with an initially empty batch. Pruning-proof application passes its existing position-metadata batch through `commit_batch` so the placeholder and position share the successful write. The placeholder is still explicitly unready until full UTXO import; it is not a validated map.
5. On serialization/write error, the virtual-state cache and LKG remain old; no successful response or Ready state is published. Other stores still have their existing eager-cache policy, so the process must not continue as though an arbitrary failed database batch rolled back every cache. Retain the existing fail-stop/unready recovery contract and test restart from the committed DB. Improving all database transactions is outside this increment.

Review lock ordering against existing pruning-point, selected-chain and virtual-store guards before extending guard lifetime; a small publication fix must not introduce a deadlock. Tests should cover both batch callers and direct write, including a cloned/read-only cache/LKG reader, and distinguish the state-cache guarantee from wider consensus recovery.

### Step 3 — codec, domains and small reference vectors

Add the selected state-commitment codec and hash-domain definitions beside `consensus/core/src/muhash.rs`/existing hashing code. Keep MuHash's historical decoder/old-profile behavior where the migration policy requires it. Publish checked empty, singleton, multi-key, metadata-change and ordering vectors. The qualification reference builder must derive canonical structure independently; it must not call the production update implementation and therefore merely confirm itself.

No proof-carrying transactions, membership-proof API, contract VM or privacy machinery is introduced. Those have no role in replacing this complete-state commitment.

### Step 4 — persistent tree and storage boundary

Implement immutable/copy-on-write tree nodes with explicit bounded encodings, content-addressed node IDs and a block-to-root store. Reuse the existing authoritative UTXO values; do not create a second mutable monetary ledger. Batch changes within one accepted transition so unchanged paths are shared and repeated writes are coalesced.

For the selected profile, replace per-block MuHash ownership in `utxo_multisets.rs` with T32 root ownership. Preserve the existing serialized `VirtualState` layout: hydrate its in-memory T32 field from separate, versioned tree metadata, committed with the exact persisted virtual-state bytes. Hash those persisted bytes directly when checking the local checkpoint; reserializing decoded HashMaps is not an identical-byte check. The old MuHash slot is compatibility material and must not be updated or consulted as a second authoritative commitment on T32. The root plus new reachable nodes and accepted diff/status share the existing WriteBatch boundary. Publish the shared virtual cache and LKG only after its successful durable commit. Do not retain a full state copy for each DAG block.

### Step 5 — actual DAG transition integration

Modify `UtxoProcessingContext`, `calculate_utxo_state`, `verify_expected_utxo_state`, virtual-state calculation and block-header construction. Continue obtaining accepted transactions from the existing validator. Build the selected commitment from the exact selected-parent root plus accepted net diff. Do not substitute a parallel reduction designed for commutative MuHash with unsynchronized tree mutations.

Exercise the same outpoint accepted on different branches with different DAA metadata, selected-parent changes, accepted/rejected conflicts, transient outputs and reward acceptance. Verify roots against an independent canonical rebuild at observation points. Do not alter monetary rules to make the fixture easier.

### Step 6 — pruning and retention

Attach tree-root release to the existing pruning ownership points. Preserve block, virtual, pruning and import roots needed by active views and eligible DAG transitions. Immutable node references count each stored parent edge once, plus durable root owners; two roots sharing a node do not duplicate that node's outgoing edges. Root replacement and zero-reference queue insertion share the state batch. Drain the durable queue in at most 1,024-node database batches before allowing the next tree producer, rechecking stale or resurrected entries. This supplies explicit storage backpressure and restart-safe cleanup instead of an unbounded background debt. The batch size bounds memory and transaction size, not the wall-clock duration of retiring a large root. A post-commit cleanup failure uses existing fatal/recovery handling and must never report that the already committed state transition was rolled back. Measure latency and retained nodes before making a throughput claim; avoid a general-purpose version database.

Recompute pruning-store roots using the canonical codec. Test actual DAG branching and pruning, not only a linear chain with a synthetic rollback depth. Measure retained-node size and garbage-collection work as part of priority 4.

### Step 7 — snapshot/import/restore

Preserve the current live-record P2P stream for T. Replace the MuHash accumulator carried through `consensus/core/src/api/mod.rs`, `consensus/src/consensus/mod.rs` and `protocol/flows/src/ibd/flow.rs` with a concrete selected-profile import builder. Bound memory and staged writes. Reject duplicate outpoints through the existing checks before committing the affected chunk.

On completion, obtain the expected root exclusively from the accepted pruning header; verify the imported root and independently reconstructed persisted-store root. Validate the pruning point's own transactions and publish only after its state transition commits. Preserve a definite unready state and bounded abort/retry after errors. Do not promise that every failed staged import preserves an old live database unless the existing staging-consensus architecture actually provides that property.

Test truncation, missing/repeated chunks, wrong expected pruning point, unknown formats and interrupted/retried import as defensive validation. No fabricated alternative valid opening or exploitation workflow is needed.

### Step 8 — profile, genesis and DB compatibility

Integrate through an explicit qualification network/profile, with deterministic hash/serialization/genesis vectors and no negotiation based on peer preference. New commitment interpretation is a consensus change even if its field stays 32 bytes. Reject mismatched chain/profile and unknown root/database representations before spending or state publication.

Coordinate the final public identity with priority 2 and emission/DAA choices with priority 3. Avoid circular definitions such as a chain ID derived from a genesis that itself depends on a root domain derived from that same chain ID. Preserve the existing disposable test profile unless its reset is explicitly intended and recorded. A fresh public genesis can choose the new rule before value/history exists; an already funded public chain needs a separate activation/migration design. Do not silently reinterpret old history, roll back funds or introduce a general activation engine in this scope.

### Step 9 — meaningful qualification and E2E

Run native tests on the actual selected implementation, followed by real node processes on the same selected profile. Preserve the existing test ownership and source-qualified CI mechanism. A research replay using synthetic roots is not selected-root P2P E2E, and a green job at a different head is not evidence for this change.

Minimum observations are listed below. Only rerun affected checks or a required existing gate; do not make a new large always-on matrix or repeatedly restart queued CI.

### Step 10 — close review and record the exact release claim

Perform three distinct internal passes: (a) scheme/codec/security-claim review, (b) DAG/storage/restore implementation review, and (c) consumer/profile/resource/E2E review. Each pass records assumptions, specific findings and fixes; repeated rereading without new evidence is not an additional assurance level. Re-run checks affected by fixes. Critical unresolved correctness or claim defects prevent final qualification, but ordinary waiting for current checks does not block progress.

Update the existing decision/research/launch entries to the actual outcome and exact commit. Preserve historical experimental results with their original scope. Retaining MuHash for an interim controlled pilot must remain visibly narrower than completing the desired public full-PQ state goal.

### 5. Qualification matrix

| Boundary | Meaningful assertion |
|---|---|
| Canonical codec/tree | Empty/singleton/multiple-key vectors; insertion permutations; independent sorted reference; all record fields and index boundaries; malformed node encoding rejected. A changed-field test is functional coverage, not a cryptographic proof. |
| Transition | Selected-parent/mergeset acceptance agrees with current rules; applying/reverting supported net diffs restores the root; transient outputs cancel correctly; different acceptance DAA metadata binds distinctly. |
| Persistence/publication | Staged-but-uncommitted state cannot appear through LKG; successful commit advances coherent views; controlled write failure retains old LKG or fails closed; reopen yields a coherent committed state. |
| Retention | Real live parent/virtual/pruning/read roots survive GC; obsolete roots are released and storage is bounded; interrupted cleanup resumes without deleting reachable nodes. |
| Import | Same canonical map reconstructs the same root through chunk sizes 1/3/7 and normal limits; duplicate/missing/truncated/wrong-epoch inputs do not become Ready; persisted-store verification is independent of the streaming accumulator. |
| Real E2E | Archive producer, pruned producer and fresh receiver; accepted headers and actual PoW under the selected profile; real pruning-point transfer, restart, reorg, then a valid spend from recovered state and continued relay. Record source SHA, profile, accepted checkpoint, record count, roots and continued-spend result. |
| Resource budget | Selected target hardware, realistic PQ signature/relay load, 1/4/8 workers, 10k/200k/1M live records where feasible, both active views and retained DAG; measure p50/p95/p99, RSS, DB size, WAL/device bytes, import time and GC. Separate physical writes from logical bytes and sustained production results from synthetic pilots. |
| Compatibility | Unknown/new DB cannot be opened silently by an incompatible binary; wrong profile fails before ready/spend; exact header/genesis/RPC serialization vectors agree across supported architectures. |

**Joined recovery acceptance:** use a fresh receiver whose node state was imported from the live-record stream and checked against its independently accepted header, including the separate persisted-store reconstruction. Restore the ordinary encrypted wallet from its covering wallet backup, connect the real CLI/journal to that trusted qualified receiver, discover late funds at an old retained address and make a new valid payment. Record the node checkpoint/root, source/build/profile, wallet-format transition, exact new transaction/accepted outpoint and continued relay. A node snapshot and a wallet backup recover different authorities. An endpoint returning the expected Chain ID/genesis does not by itself authenticate its reported UTXO state.

Power-cut durability requires its own supported storage/WAL contract. A process-kill/reopen test does not establish power-loss durability; requiring coherent older state plus replay may be the intended node contract. Do not inflate the claim.

### 6. Alternatives explicitly excluded

| Alternative | Why it is outside the recommended route |
|---|---|
| Retain MuHash and call PQ payments full PQ state | Existing evidence does not justify that claim. Loss of the original discrete-log security premise is not itself proof of a practical alternate valid snapshot, either. |
| Q hash queue | Viable candidate with better measured cost, but requires a complete authenticated event opening and history/rollback/retention semantics. It is an alternative decision, not a free internal optimization behind the current set-only import API. |
| Hash the complete map every block | Simple reference oracle; unsuitable as the production update path without a demonstrated resource bound. |
| Dual authoritative commitments/maps | Doubles transition consistency and recovery obligations. Use only for an explicitly required funded-chain migration, which is not the fresh-genesis task. |
| JMT-like generic version engine, Utreexo proof network, novel algebraic accumulator | Introduces unrelated versioning, proof distribution or assumptions beyond the selected complete-state problem. |
| Widen only internal hashes and advertise uniform 128-bit PQ chain security | Leaves outer and other protocol boundaries unchanged; security games and composition still require review. |

### 7. Effort, dependency and decision accounting

The earlier source-qualified T research estimated **4,500–8,000 incremental handwritten lines including production code and tests/fixtures**. Treat that as an order-of-magnitude planning envelope, not a measured residual or a delivery promise. The current review does not have sufficient implementation evidence to replace it with a smaller number. Core/storage/retention/DAG/import work dominates. Historical measurements used wider internal nodes and are not measured T32 production costs. The optional T48 exposed-root migration has additional header/wire/RPC/genesis consumer cost; the earlier provisional 500–1,200-line allowance is too weakly supported to treat as a reliable budget until every legacy and non-PQ consumer is inventoried. Exclude that optional migration from the baseline rather than using a speculative small estimate to justify it. Do not add alternative estimates together or charge shared profile/release/E2E work to several priorities.

The immediately useful LKG publication fix is much smaller, provisionally tens of runtime lines plus focused tests; its real size depends on the already identified shared-cache and catch-up callers. Score expectations on a 1–10 scale: selected-tree integration complexity **8**, confidence in current implementation estimate **5**, expected engineering reliability **8 only after the above qualification**. These are planning judgments, not cryptographic strength or measured assurance scores.

Can proceed now: precise contract/consumer inventory, publication-order fix, codec/reference vectors, concrete candidate implementation in a qualification profile, tree/transition/storage/import tests, resource measurements, internal review, documents and CI/PR integration. None requires a production signing key, public monetary values or a paid external reviewer.

The exact unresolved choices are bounded:

- **Root/claim profile:** choose the numerical security game/target and actual outer width. The implementation team selects T32 for controlled qualification under the owner's authorization; do not manufacture a new external-approval requirement. A stronger whole-chain width target requires broader priority-2 assessment.
- **Public identity/economics/hardware:** final genesis/profile and acceptance budgets depend on priorities 2–4. Candidate correctness and a controlled non-monetary profile do not wait for these values. Do not invent mainnet economic promises or label a test profile a released monetary network.
- **Existing public history:** confirm whether the intended public cohort has already distributed value. A fresh genesis and an existing funded chain require different migration obligations; nothing in this document authorizes erasing funds or repurposing a public chain identity.

State work is complete only when its selected implementation, actual header-linked import/restore path, resource qualification, exact claim and source-qualified evidence are coherent. If public deployment still requires owner-held keys or final economic values, finish and review the independent implementation work first and identify only the remaining concrete action.

## 2. Public profile and authorization


### Step 1: make the existing profile contract explicit

Under P0-03/P2-01, build one field table from the actual `Params`, genesis, payment specification and consumers. Each row has value, unit/encoding, canonical source, consumer and change rule. Include:

- Chain ID construction domain and bytes; independent genesis inputs and resulting hash; profile name; exact address HRP/version; network ID used by existing APIs; data-directory identity; payment/protocol revision.
- Permitted monetary outputs for payment, change and every reward path; canonical witness framing; supported transaction/signature-hash versions; signing domain and Chain ID binding; required prevout/body data according to the existing frozen preimage; reserved/unsupported encodings and their rejection behavior.
- Effective consensus/rate/activation/resource parameters, not only the profile's display name. Separate legacy-history values that are unreachable from those actually used at height/DAA zero or after activation.
- Declared native signing target and toolchain/dependency inputs. Wallet/DB format versions belong to priority 6 and must be cross-referenced, not redefined here.

Review this table against the existing corpus and D02–D05. Do not introduce a new signature format or new transaction fields merely to document existing semantics. An actual missing invariant gets a narrow producer fix and a focused regression; unrelated cleanup stays out.

**Done:** every identity/authentication field resolves to a code owner and one source; C, N, W and S agree on the same bytes and expected-identity trust boundary. The contract still says that an identity-matching RPC server is not by itself a proof of accepted state.

### Step 2: reconcile effective configuration with the existing release record

Use existing `Params`/genesis as the runtime authority and the existing Services release manifest as the derived evidence. First compare current manifest coverage with the field table. Draft #55 already hashes profile sources and derives genesis from the independent script; do not recreate its manifest machinery.

If a needed effective value is absent, add the smallest deterministic export/report at the owning existing boundary and have the existing manifest consume it. Prefer a small fixed record for supported profiles. It must report the selected build/features/target and effective parameter/activation values, with an explicit development/public class. It must not accept arbitrary runtime JSON as a way to create a new public chain. Keep operator endpoints/secrets out of immutable identity material while recording their nonsecret effective configuration in the release evidence.

Reconcile node flags, wallet expectation, bridge config and service expectation before starting money operations. Keep the current devnet override/preallocation rejection. Any permitted public operator setting must be distinguished from immutable consensus values; “same source SHA” alone cannot reconcile differing settings.

**Done:** the exact candidate bundle can explain its effective identity and consensus profile, and its normal preflight rejects a mismatched selection. No duplicated hand-copied constants become authoritative. Priority 6 owns signing/distribution and storage compatibility of that bundle.

### Step 3: implement only a separately selected public profile

**Controlled implementation before public selection:** use the explicit built-in `pq-t32-devnet-1` profile to qualify T32 without changing the existing `pq-devnet-1` pilot. Its node flag is `--pq-t32-devnet`, logical API network is `devnet-32`, compact HRP is `qaspa-t32d1`, and append-only address-prefix discriminant is 7. Its fixed qualification epoch is 6 December 2026 00:00 UTC (`1796515200000` ms); Chain ID is SHA-256 of the exact UTF-8 input `Qaspa/pq-t32-devnet-1/2026-12-13`. The independent genesis fixture derives the distinct hash from that tuple, new payload and empty T32 root. Pre-publication review replaced the initially proposed 13 December epoch: the genuine 1,512,200-block recovery scenario at 100 ms cadence needs about 1.7502 elapsed days. Choosing an already elapsed candidate epoch permits that test without relaxing future-timestamp checks, shortening depth or changing the pilot. This candidate keeps the pilot's local 10-BPS, 10-DAA maturity and `0x207fffff` test difficulty and creates no funded genesis outputs. It retains local exposure restrictions and rejects mixing PQ/legacy profile flags or overriding immutable parameters. These are concrete test-profile inputs, not the proposed public Testnet economics. Resolve consumers through the small `PqProfile` enum before any legacy network-category fallback; the enum is not a runtime registry.

After D19 and D07 inputs are recorded, N adds one explicit built-in profile in the existing configuration path. Keep the controlled profile unchanged. The public profile gets its own reviewed Chain ID/genesis/address namespace/directory binding. Do not relabel inherited `MAINNET_PARAMS` or treat an existing `qaspa`/`qaspatest` alias as sufficient PQ identity.

Extend `Params::prefix()`, the address prefix/version checks and the compact codec for the known new mapping. Audit `Params::from(NetworkId)`, `wallet/core/src/tx/consensus.rs` and `payment_keys::pq_profile()` before relying on a network category: today an unknown Testnet suffix falls back to inherited Testnet-10. A new known PQ mapping must not silently take that fallback. Rust `crypto/addresses/src/payment.rs`, Go `services/api/internal/shared/types/pqaddress.go` and TypeScript `services/explorer/app/crypto/pqAddress.ts` hardcode the old HRP/70-character envelope; the proposed HRP requires 71 characters. Extend known-profile vectors in all three, retaining existing discriminants and legacy byte fixtures. Review Rust/native and WASM/JSON/Borsh serialization surfaces together so an address cannot silently map to a different monetary class. Keep unsupported custom mappings rejected. The exact HRP/network enum approach is selected in this producer review; there is no generic multi-network registry in scope.

Adapt the single wallet `payment_keys::pq_profile()` lookup or its narrowly typed supported-profile selection, then audit consumers. Existing backups bound to the old devnet must remain identifiable; they must not be rewritten or silently adopted as public funds. W owns that storage behavior. Bridge/miner must reject mismatched expected identity before providing usable jobs/accepting payout configuration; reconnect must use the same expectation. Services uses the reviewed producer contract through its existing owner.

Public networking needs explicit seed/bootstrap/operator inputs. Their absence does not stop local tests of the public candidate using explicitly configured local peers. It does prevent claiming that internet bootstrap/operations are qualified. Do not manufacture seeds or introduce peer allowlists as an interim substitute.

**Done:** the selected public candidate can be built and exercised locally with an unambiguous independent identity, existing controlled fixtures still pass, and all consumers either recognize that profile or reject it before a money operation.

### Step 4: preserve the bounded authorization and platform claim

Use the existing shared payment corpus and independent commitments/preimage expectations to review payment/change/reward authorization together. Do not qualify one normal payment and infer that coinbase destinations or every money path share the same rule without checking them. Reuse the existing strict-PQ reward contract and class-aware relay checks.

For the first implementation, preserve native Linux x86_64 signing support. A second signing platform is useful only after its RNG, library/backend, key handling and deployment path are qualified under D05/W ownership. Verify-only or browser address parsing can have different support scope and must be labeled accurately. No browser secret-storage redesign is implied.

**Done:** the released support table matches the implemented checks and actual tests; unsupported signing fails explicitly. Review findings are recorded and fixed under the current internal-review owner policy.

### Step 5: close the identity path on the exact candidate

Reuse existing profile/daemon/P2P/bridge/wallet tests rather than building parallel harnesses. Cover fresh correct directory, mismatched existing directory, wrong Chain ID, wrong genesis, correct reconnect, correct compact prefix/version and unsupported mapping. Use explicitly owned/local fixtures; no remote scanning or third-party targets.

Join one ordinary reward → maturity → wallet payment/change → receive/spend path with peers and services as applicable. Record expected identity, actual source/build/config, atomic values, tx/outpoint IDs and accepted checkpoint. Reopening the node/wallet and reconnecting the consumers must retain the same contract. H3/H4/H5 provenance must refer to the actual combined candidate; historical receipts remain historical.

Final G1 public closure additionally requires its selected bootstrap configuration and public-profile qualification. Local success can close the implemented local slice while that live evidence remains explicitly open.

## 3. Monetary and mining rules


### Step 1: assemble the numeric decision table without silently picking values

D07 explicitly assigns numeric values to the product owner. N should present one bounded recommended profile with alternatives only where measurements justify them. Each row contains units, source expression, selected value or `unselected`, consequence and independent verification.

Required rows include monetary atomic units/ranges; subsidy schedule and initial conditions; start/rate-history/activation values; target block interval/BPS; DAA algorithm/window/start difficulty and limits; coinbase maturity; reward destinations and fee aggregation; relevant pruning/finality timing and rate-dependent dimensions. Reference the current state commitment choice so genesis is constructed once from an agreed tuple.

For every inherited historical constant, record adopt/replace/not-reachable with a reason. Do not remove a history branch solely because it looks old: current formula behavior may still depend on its pre/post-rate semantics. Also do not adopt a value simply because it is in `MAINNET_PARAMS`.

The controlled profile currently uses `BlockrateParams::new::<10>()`, Crescendo-always, zero deflationary start and 10-block qualification maturity. Those are reproducibility inputs, not a recommended economic promise. The owner can choose a resettable public Testnet before monetary Mainnet, but its reset/continuity policy must be explicit; a public resettable Testnet receipt is not a Mainnet genesis freeze.

**Done:** the producer has exact approved values for the target release class, and each parameter is classified as monetary/consensus, relay policy or operator tuning. Unknown numeric cells stay visible until resolved; all calculations possible on the controlled profile continue.

### Step 2: reuse and extend the independent genesis/emission references

Keep `testing/fixtures/pq_genesis_reference.py` and `pq_emission_reference.py` as the independent reference path. Extend them for the selected known profile only when necessary. The production implementation and reference must share selected inputs, not the algorithm implementation being checked.

Genesis evidence includes all serialized fields, payload/transaction/header bytes, hash domain and final hash, with no funded genesis outputs or hidden allocation. Compare independent output with Rust constants and the node's served genesis. State-commitment selection changes these inputs and invalidates earlier final-genesis evidence; it is not a reason to rewrite the current controlled fixture prematurely.

Emission checks use integer atomic units, explicit division/rounding and sufficiently wide intermediate arithmetic. Check month/phase/rate boundaries, last nonzero and first zero reward, any rate-activation transition, and totals. The current reference already distinguishes per-BPS rounding from nominal one-BPS values. Reuse that analysis instead of claiming “table sum times blocks” is enough.

For context only, the current controlled reference's nominal total is `2,061,644,244,967,998,000` atomic units; its first zero month is 425 and first zero DAA score is 11,176,650,000. These source-derived values are neither a public selection nor accepted/spendable chain supply. They should live in reproducible output, not be copied into additional authoritative constants.

**Done:** an independent execution reconstructs the selected profile's genesis and nominal schedule exactly, including boundaries and rounding, with source/build/input provenance. A checked-in expected file is reviewed as evidence, not regenerated automatically to make a mismatch disappear.

### Step 3: verify actual reward and accepted-supply accounting

Extend existing `coinbase.rs` reward-ledger coverage only for missing selected-profile cases. The ledger must distinguish:

1. Source block and its nominal subsidy/fees.
2. Eligibility of blue/red/non-DAA contributions and exclusions.
3. Constructed coinbase outputs, aggregation and zero-output cases.
4. Accepted transaction/outpoint effects at a stated consensus checkpoint.
5. Actual UTXO entry DAA score and spendable maturity at the validating view.

Use independently written expected atomic values, not a second call to the same production reward helper. Include ordinary fees, fees-only contributions if allowed, excluded contributions, multiple destinations and absent zero-valued aggregate output. Check that payment, change and rewards all obey the same supported PQ output class. Mature rewards are spent through the normal wallet/node path; under-mature attempts remain unavailable as required by existing validation.

Reorg/reacceptance evidence must inspect the effective accepted state and maturity entry, not infer maturity from the header containing the transaction. Existing `pq_coinbase_maturity_at_entry_boundary_and_reacceptance` is the starting point. Existing full-depth/reopen/IBD evidence can be reused only within its exact source/configuration scope; a changed consensus profile needs its affected qualification repeated.

**Done:** nominal emission, created reward outputs, accepted supply and spendable balance have separate named totals and reconcile on the same checkpoint. S consumes public accepted effects; it does not implement another subsidy or acceptance algorithm.

### Step 4: check DAA/startup consequences and mining assumptions

Reuse the bounded sampled-DAA test in `consensus/src/processes/difficulty.rs` and extend its selected-parameter coverage only where needed. Record startup behavior, sparse participation, a bounded stall/recovery sequence, timestamps and arithmetic limits. Synthetic component traces validate the algorithm under declared inputs; they cannot establish what real hashrate distribution will be.

Run the selected candidate's existing real-PoW local mining/reward flow. Preserve the actual chosen difficulty/maturity for release qualification. A shortened depth, synthetic PoW or lower difficulty can have a separately labeled component role, but cannot substitute for the unchanged profile's claimed recovery or physical ASIC evidence.

D17's confirmation policy must state its honest/adversarial effective hashpower assumptions and uncertainty. A finite depth does not ensure finality against sustained dominant adversarial work. Where assumptions cannot support a monetary service's acceptance policy, record that operational limit and the required owner risk decision. Do not turn it into an unapproved consensus freeze or checkpoint mechanism.

Mainnet pool/solo architecture is an explicit D17/G9 owner decision informed by existing research. Solo-first controlled B work and public-profile implementation continue independently. No pool accounting or new PoW is smuggled into a small “parameter” change.

**Done:** DAA traces, real mining/reward receipts and confirmation-policy assumptions agree with selected parameters; measurements and assumptions are not mixed into one claimed guarantee.

## 4. Resource budget


### Step 1: classify quantities and change rules

Put the authoritative table in the existing D06/P0-10 boundary documentation and derive reports from the current formulas. Every number must say which dimension it measures:

| Quantity | Measurement/authority | What it does not mean |
|---|---|---|
| Compact authorization bytes | Canonical witness bytes; currently 3,739 per PQ input | Entire transaction, network packet or verification time |
| Estimated serialized size | `transaction_estimated_serialized_size()` | Actual transport bytes |
| Compute/transient masses | Independent noncontextual accounting | One freely interchangeable resource scalar |
| Storage mass | Contextual assessment using actual populated prevouts/amounts/script representation | A constant based only on input/output count |
| Standard relay limits/dust/fees | Existing mempool policy and shared wallet calculation | All consensus validity constraints or sustainable node capacity |
| Actual encoded/transport bytes | Measure named serializer/frame or host interface explicitly | Metered bytes unless equality is actually established |
| Time, memory and growth | Candidate/hardware/workload observations | Universal TPS or unspecified future workload capability |

`NonContextualMasses::max()` explicitly has no consensus meaning in current source; do not replace independent constraints with that convenience value. Current ordinary relay checks enforce 100,000 on both compute and transient mass; the shared witness cap is class/profile specific. `DEVNET_PARAMS.max_block_mass` is 2,000,000, but actual block acceptance/template constraints must be read with their activated rules and dimensions. No resource number becomes a public promise merely by appearing in a constant.

Classify changes precisely. Consensus byte/rule/accounting changes require existing protocol review. Standardness/minimum relay fees are policy but can break practical wallet usability and need compatible consumer updates. Connection counts, log levels and measurement duration are operator/test settings. Supported wallet shape caps are product limits with safe failure behavior; raising one does not expand the actual relay limit.

### Step 2: finish the bounded shape ledger using existing fixtures

Reuse the shared PQ corpus and `wallet/core/src/tx/mass.rs` agreement tests. Cover ordinary one-input payment/change, send-all, supported multi-input payment, reward spending, storage-formula branches, the largest supported shape and the adjacent unsupported shape. Existing source exercises one through seven inputs to show the current supported-boundary behavior; derive acceptance from the actual selected formula and outputs, not from a permanent magic input count.

For each shape record input/prevout data, output values/classes, witness bytes, estimated size, compute/transient/storage masses, fee and dust boundary, and actual signed result. Compare expected arithmetic with the final signed transaction and the normal node admission result. A wallet estimate may conservatively overestimate within its documented bound; it must not silently underfund a valid ordinary transaction. Unsupported/over-budget requests fail before the first broadcast with a useful reason.

Reuse existing `pq_payment_policy_boundaries_and_bounded_workload` for normal submission, peer relay and accepted effects. Existing exact-fee and dust checks are not a request to add dozens of mirrored arithmetic tests. Add a case only for a changed branch, uncovered invariant or concrete review risk.

**Done:** a compact reviewed table links the same candidate transaction across wallet estimate, signed bytes, node policy, peers, template and accepted state.

### Step 3: declare the operating target before qualifying it

D18 now has the owner-selected 10-payment/second, 60-minute target and Linux x86_64/4-CPU/16-GiB/SSD/100-Mbit/s experiment baseline in section 7.2. Record actual storage, peer topology, signing/client placement, sustained mix and reward accumulation/spend pattern. Identify the claimed network stage and headroom. Controlled-profile observations do not by themselves mark public capacity PASS.

The concrete proposal should keep workload small enough to run repeatedly and large enough to exercise normal steady operation. Declare arrival rate, shape proportions, duration, maximum queue, drain/recovery budget, latency bounds, memory/storage limits and measurement windows before the run. Separate warmup from observations. A fixed duration selected for a pilot does not establish multi-year storage cost; report extrapolation assumptions and raw growth independently.

Use the existing calibration example for uncached validation observations, the existing real-node integration harness for the normal path and the existing workflow artifact/report mechanism. No distributed benchmark platform or public-network load generator is needed. A CI runner produces a CI-runner result; qualification for named operator hardware requires that hardware or an explicitly justified matching environment.

**Done:** the target and pass/fail limits are versioned before measurement, while exploratory observations remain clearly separate from release acceptance.

### Step 4: measure the normal path and sustained recovery

Run the exact binary/build/config of the selected candidate. Capture source and tree SHA, lockfiles, toolchain, build flags/features, effective profile, CPU/RAM/disk/network characteristics, test inputs, raw samples and environment limitations. Existing `/usr/bin/time -v` timing excludes compilation; keep build time separate from runtime cost.

Measure at least final signed shape costs, uncached validation distribution, admitted/accepted/rejected counts, queue peak and final depth, acceptance latency distribution, CPU/peak RSS, chain/UTXO growth and recovery after stopping arrivals. Measure actual wire or transport traffic only with a clearly defined boundary; a serialized protobuf message length alone is not host bandwidth. Ensure logs/readiness checks cannot be counted as completed accepted payments.

Use a finite bounded arrival phase, then a drain phase and a subsequent ordinary payment after reopen/reconnect. Every submitted test payment has its own authorization and known funding. Compare node state, not just client success counts. The existing eight-payment queue test supplies a reusable correctness pattern, but its 600 ms submit pacing and the node's separate 500 ms broadcast cadence are not a throughput result. Extend the existing harness only as needed to execute the declared sustained target and produce these observations.

**Done:** declared limits hold with exact accepted money effects and successful post-load operation on the claimed hardware. If they fail, keep the observations, identify the limiting dimension, fix the narrow cause or revise the proposed product target transparently before another qualification; do not change thresholds retroactively to relabel a failure.

### Step 5: include ordinary long-running wallet/miner use

Resource qualification includes accumulated rewards and their later spending. One payout key can receive many UTXOs independently of address count. Model the selected mining/reward workload, then assess ordinary bounded multiple-input spends through the existing Generator. Explicit separately authorized self-payments to a covered destination may be used if already supported. An automatic consolidation scheduler or hidden chain of transactions is not required.

For an over-limit send-all, report the actual shape/cost limit before broadcast. Do not “fix” it by silently dropping old keys, treating old addresses as unfunded or deleting possibly spendable rewards. Wallet lifetime/retention changes remain priority 5.

Current `payments.rs::pq_scan_with` queries all owned addresses in one `get_utxos_by_addresses` call. The wallet owner preserves one UTXO-index query within the measured envelope; this lane owns its server/workload measurements. The response has no snapshot epoch, so concatenated batches plus a later DAA read cannot be called one coherent view. Batching requires a separately reviewed consistency/convergence contract if a concrete resource need arises. Measure response size, peak memory, latency and correctness for both address count and UTXO count. Do not invent a second pagination RPC to avoid measuring the existing interface. The current synthetic 1,024-key storage-bound test is not a whole-wallet scan or public-latency guarantee.

**Done:** the selected reward accumulation and normal spending pattern fits the documented limits, or the product exposes a precise safe limit and approved operating procedure. That conclusion is supported by the actual ordinary path, not only a signature microbenchmark.

## 5. Wallet capacity, long-term control and recovery

### 5.1 Baseline and selected finite continuation candidate

The previous writer admitted 1,024 keys and 1,024 payment records. The implementation candidate in `wallet/core/src/storage/payment_keys.rs` defines:

- `MAX_BATCH_KEYS = 64`;
- `MAX_INVENTORY_KEYS = 2048` retained independent keys;
- `MAX_OPERATIONS = 2048` retained payment operations.

This is a bounded engineering candidate. Its new full-capacity encrypted snapshot and real CLI continuation must pass before the release claims that envelope. Batch size remains 64; storage/container/key formats remain unchanged. No keys or original payment records are deleted.

These are admission checks, not a universal byte limit or cardinality limit applied by every reader. `validate()` checks key reconstruction, duplicates, batch linkage and other semantic consistency; it does not establish that any deserialized wallet is below both count limits. Increasing a writer's limit can therefore leave an older reader able to parse the file but outside its measured operational envelope.

Receive, change and payout records retain independently generated key material. Allocated or retired keys remain available for future incoming funds. A configured covered payout reservation is reused; ordinary block production does not consume one new payout key per block. Many reward UTXOs can accumulate under one key, so key count does not bound UTXO count or scan response size.

At the operation limit, both a new ordinary send and a new send-all are refused. Existing original operations remain available for supported resume/reconcile actions. Retaining secrets alone is insufficient to claim that newly received late funds remain practically spendable without a continuation path.

### 5.2 Existing snapshot evidence

`snapshot_bounds_are_measured` previously constructed 1,024 keys and 1,024 synthetic largest-shape operations with a 32-MiB fixture budget. The new candidate checks 2,048 of each with a 64-MiB fixture budget and a separate 256-KiB key-only budget; those budgets are regression thresholds, not universal deserialization limits. The operation fixture has six inputs with 3739-byte witnesses. This is a synthetic PQ-payload calibration. It is not a universal complete-wallet size bound, a valid consensus spend proof, a maximum import allocation, a public-hardware latency guarantee, or a measurement of every populated legacy account record.

Native baseline evidence exists on `d56f70f8fb771359b3d94e811dfce31636641765`, Wallet workflow 49036367051, job 150832065692. At 1,024 keys / 1,024 synthetic cancelled originals the complete encrypted file was 24,218,827 bytes, durable update 214 ms, reopen 318 ms, export 202 ms, import 850 ms and process peak RSS 303,432 KiB. At 1,024 keys / 2,048 originals it was 48,362,699 bytes, update 392 ms, reopen 445 ms, export 353 ms, import 1,207 ms and peak RSS 379,768 KiB. The largest measured current-plus-temporary file total was 96,725,398 bytes. These are actual runner observations for the fixture, not 2,048 consensus-valid payments or the still-unexecuted 2,048-key corner. The new workflow requires that corner and the real first payment after the old admission cap separately. [Baseline run](https://github.com/qaspa-org/qaspa/actions/runs/49036367051).

Every payment inventory mutation rewrites/re-encrypts the full wallet snapshot. Full signed originals dominate growth more than 32-byte key seeds. Arbitrarily multiplying both limits is therefore not a free usability fix.

### 5.3 Existing retry and reorg contract

An operation's persisted states distinguish Preparing, Signed, Submitting, Submitted, Accepted, Cancelled and Abandoned. Accepted can become Submitted after a reorg. Spent inputs alone do not identify the accepted transaction. An unresolved possibly submitted original must not be deleted by age or because a single scan no longer sees its outputs.

The durable retry handle uses a scope and increasing sequence. Ordinary reopen preserves that scope; restoring a backup creates a new scope and marks restored operations stale. Restored Preparing operations become Abandoned. Existing signed bytes can survive restoration but require the explicit restored-resume path. An unknown or retired handle must never create a new payment.

The current native storage writer applies the mutation to a decrypted local inventory under the single writer, persists the new authoritative snapshot, and only returns success after durable write. Mutation errors before the replacement do not publish the locally modified inventory. An uncertain post-replacement result blocks further writes until reopening. New capacity checks must stay inside this existing transaction, not become an independent counter or journal.


### Step 5.1 — State the finite supported contract in one place

Update the existing D09/recovery contract and link it from the wallet CLI instructions. Do not make a second lifecycle document the new authority. Explicitly state:

1. The retained-key and operation-admission limits separately, and the released platform/filesystem qualification.
2. Which operations continue at each limit: reading, exporting, scanning, existing-original resume and reconcile; new address allocation or new payments may stop according to the exhausted resource.
3. Existing exposed addresses remain watched. Late incoming funds belong to the same retained keys. A zero balance, invoice expiry or old activity date is not permission to recycle a key.
4. A backup contains only the independent keys and journal state that existed when exported. A backup before later key generation cannot recover those keys. A key-covering but journal-stale backup can discover funds without reconstructing missing original payment history.
5. The next measured capacity and the concrete continuation operation. Do not publish a value chosen only because it makes a test pass.
6. B remains the foundation for later A. No key rotation transaction, forced sweep, new derivation scheme, wallet replacement or different on-chain destination is required merely to enable invoices.

This contract can be written now. The measured next capacity and public-target support stay pending until the corresponding evidence exists. That does not block the remaining implementation work.

### Step 5.2 — Add useful capacity visibility to the existing wallet flow

Touch `wallet/core/src/storage/payment_keys.rs`, its existing wallet adapter in `wallet/core/src/wallet/payments.rs` only if needed, and `cli/src/modules/pq.rs`.

Derive a small read-only summary from the authoritative decrypted inventory. It should distinguish retained key count/limit, remaining admission capacity, covered usable fresh keys by role, operation count/limit, and operations needing attention. Avoid a separately persisted usage counter. Use checked/saturating subtraction so an imported above-limit inventory is represented as above its supported admission limit instead of underflowing.

Surface this summary in the existing `pq keys list` or `pq status` flow, selecting the smallest understandable change after checking the CLI shape. New output should not dump seeds, secrets, signed witnesses or every transaction. Existing explicit address/list commands retain their normal purpose.

The admission error should identify the exhausted resource and the supported next action. A message about existing originals remaining available must not imply that any new spend is possible. Show the currently qualified update/export recovery path once it is real. Do not add a speculative migration command.

Checks:

- one slot remaining and exactly full boundaries for keys and operations;
- above-limit imported data produces truthful counts and safe new-work refusal;
- failure before admission leaves the on-disk inventory, sequence, allocations and pending originals unchanged;
- two concurrent callers at the last slot cannot both obtain new work;
- count display never changes key coverage, custody acknowledgement or payment state.

These changes improve supportability but do not by themselves close priority 5.

### Step 5.3 — Measure only what the capacity decision needs

Reuse `snapshot_bounds_are_measured` and existing integration fixtures. Separate key-heavy, operation-heavy and reward-UTXO-heavy populations instead of multiplying every dimension at once. The selected next candidate is 2,048 keys / 2,048 retained operations, informed by the measured 1,024 / 2,048 encrypted fixture. Measure the new full corner before treating it as supported; there is no automatic escalation to 4,096 or larger limits.

Measure on the selected native qualification target:

- actual outer file and encrypted payload sizes, not only serialized inventory size;
- open/decrypt, new payment's full durable write, export, isolated verification/import, and reopen latency;
- peak memory and temporary-plus-current disk requirement during replacement;
- lock hold time and repeated normal payments under the chosen workload;
- retained-address scan latency/response memory and many mature/immature rewards under one payout address;
- low disk/interrupted persistence behaviour using the existing fault harness, preserving the last authoritative file or entering the existing uncertain state.

Record exact build, machine, filesystem, dataset shape, commands and measured values. Agree a usable latency/memory/disk budget with priority 4. A stopwatch print without an acceptance budget is evidence collection, not a pass.

Current `pq_scan_with` sends all owned addresses in one `get_utxos_by_addresses` call. It must not be described as already batched. Preserve this single call for a measured supported envelope first. The UTXO-index query runs under one read lock; its response carries entries without a checkpoint token. Splitting the scan into calls can mix different index states even when every call succeeds and duplicates are removed. The later `get_block_dag_info` DAA value is not a snapshot token. Add batching only after reviewing a concrete consistency contract available through the existing query/watch/reconnect mechanisms, and prove its convergence and failure semantics before using the result for balances or transaction construction. Do not represent an incomplete or mixed scan as complete discovery. Check duplicates, owned script commitments, maturity and reservations as the current implementation does.

Do not promise that address batching bounds one heavily funded payout address. Priority 4 owns measured node response size/latency/peak memory for the workload. If the existing API cannot meet it, state the actual supported response envelope and investigate its existing capabilities before proposing a new pagination protocol. This plan does not create a second scan service or a new indexer dependency.

### Step 5.4 — Implement the minimal qualified continuation

**Recommended default: a growth-only native wallet update, qualified for a finite larger envelope.**

1. Retain all keys, allocations, full original operations, chain evidence and retry scopes. Leave outer version 0 and payload version 3 unchanged.
2. Choose independent next key and operation limits from step 5.3; only increase the dimension whose need and cost are established. A numerical change may be tiny, but its support promise is determined by the measured scenario.
3. Keep the existing atomic admission transaction. Existing original resume must not start a new operation or consume a new admission slot.
4. State the resource envelope in the release support metadata/runbook. Format parseability alone is not qualification for downgrade to an old smaller-cap build.
5. Export and verify a recovery artifact before the transition using the current backup/custody flow. Do not auto-delete the old usable backup. Copying a file to another path on the same disk is not independent custody.
6. Open the old-limit wallet with the new build, preserve a canonical projection of every key commitment/role/batch/state and every original signed transaction, then create the first new payment beyond the old operation boundary.
7. Send a late payment to an old exposed receive address and a reused payout address. Discover and spend those funds after ordinary reopen and in a separate lost-working-copy restore scenario. At least one new payment must be after the former admission boundary; replaying an existing original does not establish continuation.
8. Retain a stale backup scenario: disclose missing journal history honestly, avoid automatic retransmission, and require authoritative node/chain identity for discovery and exact-transaction reconciliation.
9. Stop at the new supported boundary with the same honest error. Do not describe a larger finite capacity as unlimited lifetime.

This route requires no consensus change, mandatory sweep, HD design, key deletion or schema migration. It can be implemented and E2E-qualified autonomously on the selected existing native target. A public hardware commitment is a separate release choice; do not substitute a developer workstation result for it.

Keep two kinds of evidence distinct. A synthetic populated journal proves serialization/capacity transition and can make the boundary test fast; it does not prove that all those historical operations were consensus-valid. The integrated scenario must additionally obtain real mined funds, use the real signer and submit the genuinely new payment through the ordinary node path. Ensure the fixture has verified covered fresh change capacity, or test an explicitly supported no-change payment; otherwise key exhaustion can hide whether operation continuation works. Qualification of both exhausted limits requires increasing and testing both independently, with a newly generated batch exported/verified/custody-acknowledged before any new destination is exposed.

**If full retained snapshots are too expensive, do not silently ship automatic compaction.** Revisit the already allowed D09 retention option with one narrow decision: the exact original-transaction history/retry window and the supported deep-reorg recovery path after deliberately compacted closed records. Keep all unresolved possibly submitted originals and all exposed/uncertain keys. Preserve retired retry handles/high-water semantics; retry must still be original-only. Decide how an encrypted archive is verified and recovered before introducing one. Accepted-once or elapsed wall-clock age alone is not an eligibility rule.

Compaction would require a schema/source audit, likely new compact record representation, atomic transition and archive/reorg tests. It is a different-sized change and should proceed only if the growth-only measurements make it necessary. Do not claim that simple journal deletion safely satisfies the no-key-deletion requirement.

### Step 5.5 — Focused E2E acceptance

Use the existing native wallet/money-path harness and required P1/G evidence; do not build another runner. Publicly check in only synthetic fixture keys that can never receive real assets.

| Scenario | What must be proved |
|---|---|
| Old cap to measured new cap | Populated encrypted wallet opens; existing originals/keys remain identical; first genuinely new payment after the old limit is accepted |
| Late funds | Old exposed receive, change and payout keys remain discoverable after reopen/restore; funds can be spent through ordinary CLI within the qualified envelope |
| Exhaustion | New exposure/new payment fails before submission; old originals remain resumable under their existing contract; export still works |
| Last-slot concurrency | One durable allocation/admission wins; no duplicate operation or unprotected change |
| Stale backup | Existing covered keys recover funds, absent keys/history are not claimed; no automatic duplicate payment |
| Accepted then reorg | Exact original status reopens on authoritative changed chain evidence; no age-based eviction or inferred acceptance |
| Scan limit/failure | An incomplete or oversized scan yields the defined incomplete/error result; no false full balance or false acceptance |
| Low disk/interrupted write | Old usable authority is preserved or the existing uncertain state blocks new writes until reopen; no half-published key or operation |

Do not repeat unrelated full suites merely to increase the number of passes. Run focused changes first, then the repository's required integrated order on the final source. Keep receipts tied to the same integration SHA and actual binaries.

## 6. Release, wallet, database and API compatibility

### 6.1 Existing wallet formats

| Component | Current behaviour | Required compatibility statement |
|---|---|---|
| Outer wallet container, `storage/local/wallet.rs` | Magic `0x5753414b`; storage version 0 | Read 0; write 0; reject a newer unsupported outer version before modification |
| Encrypted payload, `storage/local/payload.rs` | Magic `0x41544144`; writes 3; reads older supported headers through 3 | Distinguish legacy readable payloads 0/1 from PQ-bearing payloads 2/3 |
| Payloads 0/1 | Produce an empty PQ inventory | Read compatibility does not promise recovery of PQ keys absent from those formats |
| Payload 2 | Migrates the old payment inventory into the current one | Preserve keys and original transactions; invalidate unproven cached acceptance and require fresh authoritative chain evidence |
| Payload 3 | Carries the current inventory and operation chain records | Preserve chain/retry/allocation/coverage fields through supported operations |
| PQ seed material | Material kind 1; version 1; suite 1; 32-byte seed, using the owning constants | Record the supported tuple; reject an unsupported tuple rather than trying another scheme |

A format number does not establish supported platforms, atomic filesystem semantics, public-network support, wallet capacity, or indefinite historical coverage. Keep those fields separate.

### 6.2 Distinct data formats and owners

Services #55 has a `qaspa.services.release-bundle.v1` manifest, PostgreSQL migration version and separate indexer-writer/API-reader bounds. It presently has a `wallet_pq` Boolean, not a wallet-format compatibility contract. Its source-input digest list does not presently include all wallet format-owner files.

Operator #91 has a different `qaspa.operator.node-role.v1` manifest and `node_db_version`, extracted from the consensus DB factory. Its installer records a highest observed node DB version before restart and permits automatic recovery to the old binary only under the existing same-DB rule. This is not a substitute for PostgreSQL or wallet compatibility. Its node-role limitations do not qualify wallet use merely because `kaspa-cli` is an artifact component.

The service bundle verifier's Python tests use minimal fake ELF files to exercise artifact verification. They do not demonstrate that packaged native binaries can open a wallet, mine, spend, restore or run a database migration.


### Step 6.1 — Make the format contract canonical without a schema framework

Keep canonical version values in their existing Rust owner modules. If explicit read bounds or PQ-bearing read bounds are needed, name them there and make readers use them. Avoid an independently maintained JSON version table. The release generator may strictly extract those source-owned constants using its existing approach for SQL DB versions; missing, duplicated or unsupported source declarations fail generation rather than guessing.

Record a small wallet compatibility object in the Services release manifest:

- outer read/write versions;
- payload readable versions and emitted version;
- PQ-bearing readable payload versions, explicitly excluding legacy 0/1;
- supported key-material tuple and seed length;
- whether the artifact actually supports the qualified PQ wallet target.

A concrete candidate field shape is `wallet_formats: {container: {read: [0], write: 0}, payload: {read: [0,1,2,3], write: 3, pq_read: [2,3]}, key_material: {kind: 1, version: 1, suite: 1, seed_bytes: 32}}`, with unsupported/null handled explicitly. Field names must be integrated with the existing manifest consumer conventions; the numbers come from their owners, never a second handwritten release table. In addition to the wallet storage files, include `crypto/mldsa/src/payment.rs` when binding the seed-version/suite/length declarations to the release.

Represent an artifact without wallet support explicitly as unsupported/null under the chosen manifest contract. Do not infer PQ support from generic `kaspa-cli` presence or from a format number. Put platform/resource qualification elsewhere in existing build/support fields.

Add the exact version-owner source paths to the tracked source-input digest set. Include wallet compatibility in reproducibility/identity comparison. Verifier checks should establish type/range/semantic consistency, supported manifest version and source-bound agreement when a checkout is provided, following the existing DB/profile pattern.

Decide the manifest transition deliberately. An older v1 bundle missing new required metadata is unqualified for wallet transition; do not infer a compatible default. A schema revision is appropriate if the serialized required contract changes incompatibly; otherwise document and test the exact optional-to-required boundary. Check all existing consumers before choosing. The Operator node-role schema is separate and must not acquire wallet obligations by accident.

### Step 6.2 — Test what the real readers and writers do

Use the existing Rust wallet storage tests to create public synthetic populated encrypted fixtures, and retain stable fixtures only where they actually detect compatibility regressions. Do not treat manually edited JSON manifest fields as proof of wallet migration.

Required cases:

1. Current outer-0/payload-3 populated wallet round trip preserves keys, batch membership/coverage, retry state, chain records and exact signed originals.
2. Payload-2 migration preserves those available keys and originals but invalidates cached acceptance that lacked current authoritative chain evidence. Follow with reconciliation; it must not regain Accepted from spent inputs alone.
3. Legacy payloads 0/1 open under their supported legacy contract with no invented PQ inventory. Support text distinguishes this from PQ backup recovery.
4. Unsupported outer/payload/material versions reject before overwriting an existing wallet. Compare file bytes before/after the failed operation and retain the recoverable source artifact.
5. Ordinary open/reopen preserves scope; restore creates a new scope, retains originals, marks history stale and does not reissue absent handles.
6. A changed format declaration that disagrees with actual serialized output fails a semantic test. This anchors manifest extraction to actual reader/writer behaviour.
7. A source-bound artifact verification test rejects mismatched wallet metadata and missing format-owner digests even when other fields look plausible.

If qualification claims an old/new binary pair, run that actual pair against the fixture. Testing an emulated old payload with only the current code establishes a narrower migration result; label it that way until the actual released old artifact exists. First A qualification later consumes actual B artifacts/fixtures, not an invented substitute.

### Step 6.3 — Classify exact money throughout the selected API surface

`services/api/internal/shared/types/sompi.go` supplies an exact quoted-decimal money codec; that does not make every query aggregate exact. In current `services/api/db/sqlc/queries/stats.sql`, interval volume casts to bigint and history volume casts to float8. Cumulative transaction flow can exceed a bounded monetary stock because the same coins can move repeatedly.

Build a short field table for the endpoints actually supported by B: field, meaning (atomic stock/transaction value/aggregate flow/approximate chart), SQL type, Go/RPC type, JSON representation, browser representation and supported range. Reuse existing D11/D12 ownership. Do not widen every SQL column or invent a universal financial type hierarchy.

For claimed exact monetary fields, test values around JavaScript's exact-integer boundary and the actual signed/unsigned storage limits, including zero and rejected malformed/overflow values. A codec's uint64 round trip is not proof that a PostgreSQL bigint query supports that full range. Approximate analytics may remain approximate only if their contract/UI states this and they are not used as wallet/accounting authority. If an existing endpoint promises exact volume, correct its selected query/codec instead of relying on a disclaimer.

Keep populated-database migration and readiness evidence in #55/#84. Indexer writer compatibility, API reader compatibility and browser exact-value rendering must agree. Do not replicate their schema or checkpoint logic in the wallet lane.

### Step 6.4 — Verify the effective release and data transition

Extend the existing P3-06 bundle and operator handoff, not a new packaging system:

1. Build from the final clean source with the selected toolchain/locks/profile/features. Record component hashes, source commit/tree, profile/genesis/Chain ID and the correct per-component data formats.
2. Verify the closed artifact set and all pinned inputs before running artifacts, using the existing verifier. A digest proves consistency with the expected digest, not the authenticity of whoever supplied it. Use the already selected authenticated publication/custody route; do not create a new PKI solely for this increment.
3. Install or stage through the existing supported role. Record runtime node identity and effective configuration, including operator/runtime overrides. A profile string in a build manifest alone does not establish that the running node uses it.
4. Use the packaged wallet to open/restore the synthetic populated wallet, complete actual mined/matured funding, ordinary payment, recovery and a further spend. A unit test over fake ELF headers does not satisfy this step.
5. Upgrade the supported populated services database under existing migration controls and verify writer/API compatibility plus the supported browser flow. Preserve prior data/evidence before running a writer that may advance formats.
6. Demonstrate the explicitly supported rollback route. Separate binary rollback, wallet-data downgrade and node/service DB downgrade. Never point an old binary at a newly incompatible data directory merely because it follows the same chain.
7. If a new writer requires restore from a pre-upgrade backup for downgrade, say that plainly. Preserve user data and signed originals; do not reset genesis, reissue coins, or substitute an empty database for a successful rollback.
8. Keep the previous qualified B artifact, synthetic wallets and fixtures for first A compatibility qualification. This does not require implementing A now.

Services manifests, node-role manifests, expected seals and release channels must describe their own supported component scope. #91's existing node DB guard should be consumed and tested by its owner, not reimplemented in a second updater.

A rollback must never restore an old backup over the only working copy if independent keys were generated after that backup. Preserve every newer key and signed original. If the old executable cannot safely process the newer file's resource/format envelope, retain the newer qualified executable or qualify a compatible reader; no forced sweep, dropped key or silent history reset is an acceptable downgrade.

### Step 6.5 — Evidence and completion criteria

The evidence receipt must identify exact commit, artifact identifiers/hashes, commands, supported target and filesystem, wallet formats before/after, service and node DB versions separately, actual runtime Chain ID/genesis, and test results. Retain useful sanitized logs and failure diagnostics; never include real secret seeds or user backup files in public release evidence.

Priority 6 closes when actual installed artifacts and existing populated data complete the declared transition and recovery, unsupported transitions refuse safely, and the public support statement matches those results. A manifest-only change is a small implementable increment, not completion of the whole priority.

## 7. Concrete decision packet and effort

### 7.1 Owner-selected Public-Testnet target

**Owner accepted on 13 December 2026:** the distinct `pq-testnet-1` bundle of 10 BPS from genesis, 1,000 DAA maturity, existing test emission without a premine, ML-DSA-44 and T32 after qualification. This is a selected target, not measured release guarantees or public-deployment permission. Exact address/instance/genesis bytes remain subject to source/vector qualification, and initial difficulty must be derived and qualified from the owner-supplied bootstrap scenario below. The initial software contract can be implemented and tested locally before public hosts are available. Keep the current persistent pilot and devnet unchanged.

| Choice | Selected target / remaining exact contract | Reason and remaining evidence |
|---|---|---|
| Stage/lifecycle | First independent public Testnet, test funds only, explicit advance-announced replacement/reset policy; never an implicit reset of the closed persistent pilot | Allows genuine public interoperability without claiming permanent monetary history or silently erasing an existing network. Each replacement has a distinct identity. |
| Identity names | Implemented candidate `pq-testnet-1`, compact HRP `qaspa-test1`, logical API network `testnet-1`; Chain ID is SHA-256 of the exact UTF-8 instance domain `Qaspa/pq-testnet-1/2026-12-13` | Independent vectors cover all three known identities. The explicit node switch is `--pq-testnet`; the legacy `--testnet --netsuffix=1` spelling refuses instead of silently reinterpreting a previous launch. |
| Authorization/platform | Existing compact payment V1/ML-DSA-44; current supported monetary classes and empty ordinary payload; native Linux x86_64 signing | Keeps protocol surface bounded. No tokens, classical fallback, new suite or unqualified signing platform is added. |
| Rate/history | 10 BPS from genesis, existing sampled DAA and Crescendo-always behavior; no fictional inherited prelaunch outage or later 1→10 BPS transition | Reuses exercised rate machinery. This is a Testnet candidate, not an approval of a Mainnet rate. Existing pre-rate constants still receive explicit reachability/disposition review. |
| Derived DAG/timing values | Current 10-BPS derivation: `k=124`, at most 16 parents, mergeset limit 248, merge depth 36,000, finality interval 432,000 and pruning depth 1,080,000 in their **blue-score depth** predicates | Preserves the already exercised depth family. Values are code-derived, not independent knobs. These predicates use blue score, not the coinbase-maturity DAA score; do not label all scores interchangeable. Finality/pruning are not a service confirmation guarantee. |
| Coinbase maturity | 1,000 DAA units, the ordinary `Bps<10>` 100-second target derivation, instead of the special devnet value 10 | Exercises a realistic waiting/recovery path without adopting the devnet shortcut as a public promise. Actual elapsed time depends on observed block work/rate. Mainnet maturity is still a separate owner decision. |
| Test-fund emission | Existing independently computed 10-BPS nominal monthly table, deflationary start 0, no genesis spendable outputs and no preallocation | Minimizes unrelated economic design in Testnet while exercising rounding/reward paths. It explicitly does not choose Mainnet supply/distribution. |
| Initial difficulty | Fixed candidate `0x1e1bf647`: take the lower reported whole-host estimate, 6,000,000 hashes/s, target 10 BPS, then round the target down through the existing compact encoding | Expected initial work is about 600,000.1243 hashes per block. This is derived from the reported HeavyHash microbenchmark/estimate, not a measured full-PoW rate. Minimum sampled window 150, full window 661, sample spacing 40 are unchanged; six independent arithmetic vectors and actual-manager tests cover low capacity, growth and a stall. |
| State commitment | T32 after its D19 state/headers/snapshot qualification | The engineering candidate is implemented in a distinct controlled profile first. Final public activation and the reviewed full-chain claim require the native, recovery and cryptographic-composition evidence. |
| Bootstrap | Qaspa-only configured peers/seeds once operators are named; no inherited Kaspa defaults | The candidate supports ordinary explicit local peers now. Live bootstrap is qualified separately through authorized operators; no allowlist or new discovery framework. |

The numeric Testnet bundle is accepted; do not ask the owner to select it again. The candidate bytes below are fixed in `consensus/core/src/config/genesis.rs` and independently rebuilt by `testing/fixtures/pq_genesis_reference.py`. Qualification still has to establish T32 state/header/recovery behavior and actual public-profile maturity, payment, restart and consumer behavior. The 2–3 processes share one host and are not counted as 2–3 times its estimated hashpower. Public bootstrap endpoints and deployment authorization are operational inputs before publication, not prerequisites for writing the contract or running local integration.

| Fixed candidate fact | Value |
|---|---|
| Chain ID | `22a8d0aeffa5030e8120b13e0acfd9eeed8b9496c91d6451eedf4085e66c5b21` |
| Genesis hash | `a8f7f78e8ab9724cd29624143ae29e02cf98d9046c24cd670214a9739ae7e2a8` |
| Timestamp / header nonce / DAA | `1797120000000` ms (13 December 2026 00:00 UTC), `0`, `0`; no moving-clock default |
| Initial compact target | `0x1e1bf647`; independent derivation and sensitivity: `testing/fixtures/pq_startup_reference.py` |
| Empty T32 root | `e2f495078f34460597aaa318690429de9c2dd52bc7ed219b503529f991e44bc8` |
| Genesis allocation | Zero spendable outputs; preallocation refused |

At unchanged initial difficulty, the reference gives approximately 1.667 BPS at 1 MH/s, 10 BPS at 6 MH/s and 18.333 BPS at 11 MH/s before DAA responds. The nominal first 150×40 sampled blocks take about 3,600, 600 and 327 seconds respectively; these are arithmetic sensitivities, not timing guarantees. The source retains the existing DAA. Public native and actual-CLI tests mine normal blocks with real time and the fixed target, refuse the first reward before maturity 1,000, pay through a valid peer, reopen the same state and spend again. Full-depth T32 pruning/IBD is separately exercised at the unchanged controlled profile depth; it is not relabeled an elapsed public-network run.

### 7.2 Owner-selected operating target and engineering experiment for D18

The owner accepted a **10 ordinary payments/second, 60-minute arrival phase** on 13 December 2026. The engineering experiment uses 80% one-input/two-output and 20% two-input/two-output payments, followed by queue drain and another normal post-reopen payment. The mix consumes 43,200 inputs over 36,000 payments. Before starting the timed phase, derive and verify the real mined funding, maturity, split preparation, fee reserve and finite input cohort needed for that shape. The controlled fixture may reuse the existing historical-prefix method with real PoW and ordinary consensus validation to prepare separate mature rewards; its elapsed preparation is reported separately, and the measured arrivals/mining still run for a genuine hour. Reusing already confirmed change is permitted only when explicitly declared in the workload and checked against node state. Measure maximum supported reward-spend shapes separately; do not quietly include an automatic consolidation product. This run is a node/relay measurement using the existing direct signer, explicitly not durable-wallet throughput. Pair it with section 5's separate encrypted-wallet continuation E2E. If an ordinary full-client workload is later required, first specify a funded finite wallet cohort, per-wallet original/change-key budget and backup coverage; never rotate away history or bypass caps just to fit a load generator. No profile preallocation or bypassed admission is allowed. Keep subsidy issuance, fees transferred to miners, and resulting balances in separate ledger columns: redistributed fees are not newly issued supply.

The accepted host target is **native Linux x86_64, four declared logical CPUs, 16 GiB RAM and SSD**, with **100 Mbit/s** as the network target. It is not a proven minimum or a purchase recommendation. Record available disk space, exact CPU/storage and how virtualized limits are enforced. Eight independently routed peers and 100 GiB free were planning suggestions, not additional owner-approved obligations; a co-located peer experiment must report its actual topology and cannot prove public routing/bandwidth. The historical full-depth controlled receipt recorded a four-logical-CPU/approximately-16-GiB runner and peak RSS around 10 GiB; it does not establish that a similarly labeled host handles this sustained public workload. ([Mining receipt, hardware observations](https://github.com/qaspa-org/qaspa/blob/615b8f4b2c99a018d71ed58b8f44a187b6f525a5/docs/product/execution/MINING_NETWORK_RECEIPT.md).)

For a concrete proposed acceptance contract, use 36,000 authorized submitted payments, exact accepted/rejected accounting, no unexpected rejection, accepted-checkpoint latency p95 at most five seconds in the declared steady phase, queue peak at most 1,000, complete drain within 120 seconds after arrivals stop, no swap/OOM and node process peak RSS at most 12 GiB, with the total resident footprint of every co-located peer/miner/signer also fitting the declared host without swap. Record process placement; a per-node limit does not reserve room for an entire multi-node workload on that host. These are **engineering experiment thresholds**, not additional owner-selected product promises or claims supported by current measurements. Stable operating/consensus state and declared mining assumptions are prerequisites for interpreting acceptance latency; that latency is not economic finality. The CI experiment pins the process to four allowed logical CPUs and enforces a shared 100-Mbit/s loopback queue for co-located RPC/P2P traffic, preserving queue statistics. That models the bandwidth limit; it does not create independent routing or operators. Record all storage growth and actual wire counters rather than inventing a long-term disk-retention limit from an hour's data. Keep raw observations even if a proposed target fails.

The target intentionally fits an MVP proof instead of chasing a maximum TPS headline. A different user/operator target can replace it before qualification. The harness should expose only the few fixed workload arguments it needs; no generic workload language. Three-node local correctness tests and existing full-depth checks remain useful but do not simulate eight independently routed public peers. If that topology is unavailable, finish the local measured slice and leave only the unmatched topology/hardware claim open.

### 7.3 Mainnet decisions

Do not inherit the Testnet recommendation into Mainnet by default. Before committing monetary history, the owner selects: permanent emission/supply and units; block rate/history, DAA/start difficulty and maturity; the D19 state contract/security claim; sustained operating target and acceptable node costs; and D17 confirmation/mining/pool assumptions with actual launch participation. Fair launch, no copied distribution, open participation and unchanged-PoW direction remain the accepted default. Mainnet endpoint/operators, signing/distribution and recovery evidence are assembled under existing release ownership. There is no additional token, pool implementation or new-PoW prerequisite created here.

## 10. Primary references used for this plan

- [Decision Register](https://github.com/qaspa-org/qaspa/blob/615b8f4b2c99a018d71ed58b8f44a187b6f525a5/docs/product/DECISION_REGISTER.md), especially D02–D07/D17/D18; internal-review provider correction is in Draft #90/owner instruction.
- [Phase 0 protocol freeze](https://github.com/qaspa-org/qaspa/blob/615b8f4b2c99a018d71ed58b8f44a187b6f525a5/docs/product/phases/PHASE_0_PROTOCOL_FREEZE.md), P0-03/P0-10.
- [Phase 2 mining/network](https://github.com/qaspa-org/qaspa/blob/615b8f4b2c99a018d71ed58b8f44a187b6f525a5/docs/product/phases/PHASE_2_MINING_NETWORK.md), P2-01/P2-02/P2-04 and reward/recovery acceptance.
- [Protocol boundaries](https://github.com/qaspa-org/qaspa/blob/615b8f4b2c99a018d71ed58b8f44a187b6f525a5/docs/product/details/PROTOCOL_BOUNDARIES.md), §8.3 measurement recipe; [chain accounting](https://github.com/qaspa-org/qaspa/blob/615b8f4b2c99a018d71ed58b8f44a187b6f525a5/docs/product/details/CHAIN_ACCOUNTING.md) for accepted-state and reward semantics.
- [Token/prelaunch research](https://github.com/qaspa-org/qaspa/blob/615b8f4b2c99a018d71ed58b8f44a187b6f525a5/docs/product/research/TOKEN_COMPATIBILITY_AND_PQ_PRELAUNCH_RESEARCH_2026-12-12.md), especially current empty-payload rule, persistent-pilot lifecycle and future first-A/consensus compatibility; [rate-derived values](https://github.com/qaspa-org/qaspa/blob/615b8f4b2c99a018d71ed58b8f44a187b6f525a5/consensus/core/src/config/bps.rs), [consensus constants](https://github.com/qaspa-org/qaspa/blob/615b8f4b2c99a018d71ed58b8f44a187b6f525a5/consensus/core/src/config/constants.rs), [depth predicates](https://github.com/qaspa-org/qaspa/blob/615b8f4b2c99a018d71ed58b8f44a187b6f525a5/consensus/src/processes/block_depth.rs) and [pruning predicates](https://github.com/qaspa-org/qaspa/blob/615b8f4b2c99a018d71ed58b8f44a187b6f525a5/consensus/src/processes/pruning.rs) for the candidate calculation and units.
- [Parameters](https://github.com/qaspa-org/qaspa/blob/615b8f4b2c99a018d71ed58b8f44a187b6f525a5/consensus/core/src/config/params.rs), [node arguments](https://github.com/qaspa-org/qaspa/blob/615b8f4b2c99a018d71ed58b8f44a187b6f525a5/kaspad/src/args.rs), [directory profile](https://github.com/qaspa-org/qaspa/blob/615b8f4b2c99a018d71ed58b8f44a187b6f525a5/kaspad/src/profile.rs), [address library](https://github.com/qaspa-org/qaspa/blob/615b8f4b2c99a018d71ed58b8f44a187b6f525a5/crypto/addresses/src/lib.rs).
- [Independent genesis reference](https://github.com/qaspa-org/qaspa/blob/615b8f4b2c99a018d71ed58b8f44a187b6f525a5/testing/fixtures/pq_genesis_reference.py), [independent nominal emission reference](https://github.com/qaspa-org/qaspa/blob/615b8f4b2c99a018d71ed58b8f44a187b6f525a5/testing/fixtures/pq_emission_reference.py), [coinbase implementation/tests](https://github.com/qaspa-org/qaspa/blob/615b8f4b2c99a018d71ed58b8f44a187b6f525a5/consensus/src/processes/coinbase.rs).
- [Resource calculation](https://github.com/qaspa-org/qaspa/blob/615b8f4b2c99a018d71ed58b8f44a187b6f525a5/consensus/core/src/mass/mod.rs), [ordinary relay checks](https://github.com/qaspa-org/qaspa/blob/615b8f4b2c99a018d71ed58b8f44a187b6f525a5/mining/src/mempool/check_transaction_standard.rs), [wallet mass agreement](https://github.com/qaspa-org/qaspa/blob/615b8f4b2c99a018d71ed58b8f44a187b6f525a5/wallet/core/src/tx/mass.rs), [bounded integration](https://github.com/qaspa-org/qaspa/blob/615b8f4b2c99a018d71ed58b8f44a187b6f525a5/testing/integration/src/pq_payment_tests.rs), [calibration example](https://github.com/qaspa-org/qaspa/blob/615b8f4b2c99a018d71ed58b8f44a187b6f525a5/crypto/txscript/examples/pq_payment_calibration.rs).

### Implementation effort for priorities 2–4

These are planning ranges for changed handwritten lines, not measured remainder or a release date. They exclude generated artifacts, dependency vendoring and unchanged imported code. Verification includes focused fixtures/report code; documentation is separate. Re-estimate after the first source patch. Do not sum rows with priority 5/6 estimates for the same wallet/manifest/harness edits.

| Reviewable increment | Production/helper LOC | Focused verification LOC | Documentation LOC | Complexity / confidence (1–10) |
|---|---:|---:|---:|---|
| Reconcile the current profile field table with existing release evidence; add only missing deterministic report fields | 60–180 | 80–180 | 70–150 | 4 / 7; most authority already exists, Services integration must be coordinated |
| Extend independent selected-profile genesis/emission and reward boundary evidence where existing coverage is missing | 40–140 | 120–280 | 50–120 | 5 / 7; arithmetic modest, accepted-supply semantics require careful review |
| Add resource shape/report fields and a finite declared-workload extension to existing harness | 80–220 | 120–280 | 60–130 | 5 / 6; hardware/timing variability limits estimate confidence |
| Distinct built-in public-profile producer and reviewed known-profile consumer adapters, after concrete values | 300–700 | 250–550 | 80–160 | 7 / 5; address/storage/service interfaces and D19 selection determine exact delta |

Confidence is confidence in the estimate, not a cryptographic security score. Reliability expectation: reports remain derived and fail closed on mismatch; monetary references use independent arithmetic; workload results retain raw evidence; public adapters preserve existing devnet behavior and reject unsupported mappings. An exact reliability percentage would be invented before implementation and qualification.

Recommended delivery order is the first three independently implementable slices, then the selected public-profile slice. A producer/consumer integration can be split into small existing-lane PRs; it should not create a long-lived parallel public-protocol branch. Keep each change small enough that a reviewer can identify the canonical source, affected consumers and actual evidence in one pass.

### Implementation effort for priorities 5–6


Changed handwritten implementation plus focused tests/configuration; excludes generated files, dependency churn and existing code. These are planning ranges to re-estimate after a prototype. Measurements/E2E runtime and investigation time are not proportional to changed lines. Complexity/reliability/confidence use 1–10 subjective scores; reliability assumes correct implementation and required review, not a measured security probability.

| Increment | Estimated changed lines | Complexity | Reliability | Estimate confidence | Qualification boundary |
|---|---:|---:|---:|---:|---|
| Capacity summary, truthful admission reporting and last-slot/above-limit tests | 180–400 | 3 | 8 | 7 | Improves observability; does not establish continued spending |
| Extend existing snapshot/restore resource measurements and old-cap continuation fixture | 150–350 | 4 | 8 | 6 | Includes fixture/assertions; actual target runs still required |
| Growth-only cap change after measurement | 10–40 implementation/doc declarations; integrated tests counted above/below | 2 | 8 | 6 | No format change; finite capacity; actual whole-snapshot cost decides values |
| Bounded scan requests if the measured target needs them | 250–550 | 6 | 7 | 5 | Conditional; full-scan consistency and one-address response size remain explicit |
| Source-owned wallet format constants, release metadata/verifier/digest integration and semantic fixture tests | 270–650 | 4 | 8 | 6 | Includes meaningful source/reader tests, not only a Boolean/JSON field |
| Existing release E2E extension for populated wallet transition/recovery | 100–300 | 5 | 8 | 6 | Reuse the current harness; not another CI pipeline |
| Exact-money support matrix and focused missing cases | 60–180, excluding any necessary selected-endpoint codec/query correction | 3 | 8 | 6 | Estimate reopens if a published exact field currently relies on floating point |
| Conditional journal compaction/archive change | Re-estimate after the retention decision; likely materially larger than a limit change | 8 | 6 | 3 | Not in the recommended first increment; needs reorg/retry/schema recovery design |

Do not sum overlapping integrated tests twice across wallet, resource, services and release lanes. A few changed constant lines do not mean a few lines of work close the support guarantee.

### Cross-lane ownership and scope


| Decision | Default work that can proceed | Narrow choice/evidence still needed |
|---|---|---|
| Next wallet capacity | Visibility, source-owned limit contract, boundary tests, measurement harness, encrypted fixtures, growth-only continuation prototype | Select finite values from the native target's measured latency/memory/disk/scan budget; public target support cannot be invented |
| Journal compaction | Keep all originals and keys; evaluate growth-only route first | Only if required: exact retention/retry/deep-reorg/archive semantics; never silently infer eligibility from Accepted |
| Manifest evolution | Implement canonical extraction and tests on the existing release candidate; inspect actual consumers | Choose compatible schema transition based on those consumers, not an unnecessary user permission question |
| Public release identity/authenticity | Produce and verify reviewable development artifacts and effective-profile evidence | Actual production publication credentials/trust binding, public network/profile/economic decisions belong to their named existing owners |
| Upgrade/downgrade | Preserve data and run supported format/fixture transitions | Claim only actual old/new artifacts and versions qualified; a parser range is insufficient for resource compatibility |

An unresolved public target or publication credential does not block format work, local/native qualification, review or development E2E. Complete those independently. Conversely, a developer-machine run or development profile cannot be relabelled a production release.

Explicit exclusions: no deletion/reuse of exposed keys; no automatic sweeping; no deterministic PQ master derivation; no separate wallet database/archive service; no background compaction hidden from users; no second release authority/updater; no mandatory new index; no new consensus rules for first A; no external-review procurement requirement.

## 8. Critical review record and completion evidence

### Round 1 — source and cross-lane review, 13 December 2026

Three internal reviewers inspected independent lanes and then each other's plans. These are planning findings, not claims of demonstrated exploitation. Corrections included:

| Finding | Concrete correction | Closure evidence still required |
|---|---|---|
| Unjustified default 48-byte exposed root | Select T32 for bounded controlled implementation; keep T48 optional and outside baseline | Exact domains, independently computed vectors, source/composition review and candidate tests |
| 36,000 payments exceed one 1,024-operation/key wallet | Separate node/relay load from durable-wallet lifetime; define a finite cohort only if full-client throughput is requested | Real funding and accepted effects for node load; actual old-cap wallet continuation/restore |
| Chunked UTXO calls lack a common checkpoint | Preserve one query within the measured envelope; no claim that dedup or later DAA makes multiple reads atomic | Native scan latency/size and late-fund/reorg/recovery evidence |
| Proposed testnet-1 silently selects inherited Testnet-10 | Explicit known-profile dispatch must precede category-only Params/wallet helpers | Old/new/legacy profile vectors and real consumer path |
| New HRP has a different encoded length | Update known Rust/Go/TS codecs and shared vectors; preserve old serialized prefix values | CLI/API/browser acceptance and wrong-profile rejection on the same corpus |
| 48-byte roots would overflow existing 64-hex SQL fields | Do not perform that optional migration under T32; inventory and migrate all consumers only if T48 is later selected | Existing 32-byte root/profile bytes unchanged; no truncation introduced |
| Tree roots need bounded retention and crash-safe ownership | Root/node updates join accepted state batches; release roots through actual pruning ownership | Branching DAG, interrupted cleanup/reopen, bounded retained size and independent root rebuild |
| State recovery and wallet recovery were separate smoke claims | Join accepted-header-bound node restore with actual restored-wallet new spending | Same candidate/profile, exact checkpoint, real original/new transaction evidence |
| All scores were at risk of being called DAA scores | Label merge/finality/pruning blue-score predicates separately from maturity/emission DAA | Derived report agrees with exact code predicates |
| Old artifact parseability was treated as safe downgrade | Qualify actual old/new artifacts and supported resource/format combinations | Populated encrypted-wallet transition; node DB/SQL/wallet readers remain separate |
| Local eight-peer fanout could be read as public topology | Record process placement, aggregate CPU/RAM and actual link boundary | Claimed environment measured; independent operators/routing only when actually exercised |

### Further review passes

The second pass covered the integrated implementation and its actual test oracles. The dedicated mathematical/codec/assumption review is recorded in [the internal cryptographic review](execution/PRELAUNCH_CRYPTO_REVIEW_2026-12-13.md), with 27 source fingerprints, primary references and explicit unverified assumptions. The implementation findings below are closed in source unless marked pending; none is a claim that the new native candidate has already passed.

| Finding in implementation review | Bounded correction | Evidence boundary |
|---|---|---|
| A selected-chain observer could exit successfully with no requested transaction ID | Require the exact payment ID in the accepted set before continuing | Actual embedded observer logic checked with empty/wrong-ID controls; native public CLI pending |
| A wallet reopen comparison covered only two destinations | Compare all covered wallet destinations and the complete node checkpoint after a bounded wait | Source/embedded checkpoint checks; real persisted-node reopen pending |
| The capacity rehearsal initially compared its baseline with itself | Bind the initial and restored CLI-visible original records to the native fixture's independent manifest digest; reject missing/duplicate records | Actual comparison block checked on 1,024 records; native fixture and old/new CLI pending |
| Ordinary account creation could reach a panic on compact-PQ profiles | Refuse unsupported ordinary accounts before wallet mutation and use fallible address construction | Focused native regressions added; execution pending |
| The installed update could run without executing the documented backup | Execute the installed backup block, check archive readability and stopped-database identity before placement | Native PostgreSQL and installed-release rehearsal pending |
| Browser recovery could count pre-update data or failed requests | Bind a fresh final-update epoch to successful post-reconnect application data, an increased indexed payout balance and the retained rendered document | Real browser on historical A/current B pending |
| Update recovery had no interrupted placement case | Interrupt once before dependencies/schema changes; retain A, restore its backup into a separate DB, compare cursor/rows/balances and preserve all wallet files and five node/miner processes | This single boundary is implemented; no arbitrary-version rollback claim |
| API/Explorer inherited unsupported emission, network and fallback fee values | Expose exact indexed observations and explicit unavailable responses; update maintained consumer assertions and hide unavailable cached fee recommendations | Source/assertion checks completed; real Go/SQL/API/browser qualification pending |
| Newly ignored long native tests would invalidate the fast suite's zero-ignored rule | Exclude the two named long scenarios from that fast invocation and execute each explicitly in its dedicated existing Mining workflow job | Exact names/counts and artifact provenance reviewed; actual jobs pending |
| Full-depth state recovery and CLI backup recovery still exercised separate node instances | Extend the existing T32 full-depth scenario with the real same-source CLI: cover the payout before its historical reward exists, restore that backup on the actual imported/reopened receiver, and spend that exact imported reward through the ordinary journal | The receiver's persisted pruning map must independently match its accepted pruning header; bind the checkpoint, backup/format and exact payment effects in one public receipt. Reuse the same long prefix; native qualification pending |
| Full-depth disk diagnostics ran after successful temporary-node cleanup | Sample the three live node directories at the imported/reopened checkpoint, using the sustained fixture's existing file-length helper | Record each role's logical regular-file bytes and vanished-file observations. Background compaction makes this a non-atomic sample; it is not peak allocation or device-write volume. Retain the separate post-cleanup diagnostics; native measurements pending |
| The public wallet fixture mined with no P2P peer, so normal Testnet readiness rejected its first balance query | Use a real same-profile loopback companion and compare both nodes' identity, readiness and complete watched checkpoint; stop it before A's isolated persisted-state readback, then reconnect before wallet operations | At `057a1806`, 1,006 real blocks produced five mature rewards under the unchanged 1,000-DAA rule. Public wallet continuation failed on readiness. The corrected topology retains the profile and budgets and still needs native qualification |

The final pass will review the exact candidate's native storage/consumer/E2E receipts and any fixes those runs require. Repeated rereading is not a new assurance level. Only broaden testing for a concrete remaining risk or a required existing gate.

The cryptographic argument uses primary sources: [BLAKE2 specification, RFC 7693](https://www.rfc-editor.org/rfc/rfc7693), [NIST PQC evaluation criteria](https://csrc.nist.gov/Projects/post-quantum-cryptography/post-quantum-cryptography-standardization/evaluation-criteria/security-%28evaluation-criteria%29), and [FIPS 204](https://csrc.nist.gov/pubs/fips/204/final). NIST reference categories, idealized quantum query counts and practical attack resources are different quantities. ML-DSA-44's classification does not certify the composed chain. Review the implementation RNG/key lifecycle, dependency disposition and domain/encoding bindings as well as the signature algorithm.

### Native receipt at 955a9199 — 13 December 2026

All automatic jobs for source `955a919984d86a2421cf27321a4d7fe28a2b37ed`, tree `1bea87586b55c911663ec2c420aff465e3300566`, reached a terminal result. This dated receipt does not qualify the corrections committed after that source. Final current-source checks and the merge receipt are recorded in [PR #90](https://github.com/qaspa-org/qaspa/pull/90), without changing the measured runtime tree merely to record its result.

| Existing acceptance | Observed result at this source | Remaining work in the next candidate |
|---|---|---|
| Consensus, state publication, formats and basic T32 integration | [Tests](https://github.com/qaspa-org/qaspa/actions/runs/49065140273): seven non-lint jobs successful, including native tests, Linux build, WASM and no_std; PQ core and ML-DSA workflows successful | Three Clippy findings corrected in source; qualify the corrected source |
| Public rules, maturity and wallet restoration | Public PoW [job](https://github.com/qaspa-org/qaspa/actions/runs/49065140244/job/150938345829) and public-profile step of [Wallet](https://github.com/qaspa-org/qaspa/actions/runs/49065140354/job/150925581421) passed, including maturity 1,000 and post-restore payments; ordinary pilot and controlled T32 wallet scenarios also passed | Recheck affected source; this fixture does not select or deploy the operational network |
| Sustained resources | [Hour job](https://github.com/qaspa-org/qaspa/actions/runs/49065140244/job/150938345868): 36,000/36,000 accepted in a 3,600,000-ms arrival window, no unexpected rejections or missed slots; p50/p95/p99 459/758/760 ms, max 766 ms, queue peak 8, drain 1,001 ms, reopen and new spend passed | Preserve the exact scope: two nodes plus direct signer/miner in one process, controlled profile and modeled loopback channel; not durable-wallet TPS or public-hardware qualification |
| Full-depth recovery | MuHash [job](https://github.com/qaspa-org/qaspa/actions/runs/49065140244/job/150938345880) passed. T32 [job](https://github.com/qaspa-org/qaspa/actions/runs/49065140244/job/150938345911) built the unchanged 1,512,200-block prefix in 9,071,138 ms, then failed its 600-second first-pruning wait | Complete T32 pruning, P2P import, persisted reopening and the joined restored-CLI spend. The first checkpoint requires 432,000 transitions and only becomes eligible about 200 blocks before the prefix ends |
| Finite wallet continuation | New payment beyond 1,024 records was accepted, but the old-reader wrapper failed after the CLI reported successful open | Reap and account for the actual CLI child, retain positive-RSS and no-write checks, then finish old-reader/export, late old-address funds and restored-wallet spends; later H3/H4 steps were skipped and remain open |
| Installed release | [Release run](https://github.com/qaspa-org/qaspa/actions/runs/49065140253): both independent builds, comparison and clean install passed; API/Python/Explorer/live-chain workflows passed | Historical A→B failed while reading the initial two payout keys, before the update. Wait for both complete lines, then execute interruption/restore, browser/socket recovery and a post-update payment |

During arrivals and drain, the resource report's sampled aggregate process RSS peak was 3,891,834,880 bytes, with no sampled swap; this is not a peak over the entire job. It is not a per-node or certified minimum-hardware result. The original report and exact subsequent spend are retained by the linked hour job.

The bounded corrections preserve the original acceptance: pruning still recomputes every transition and compares its root with the accepted block; ownership adopts already-retained nodes without redundant overlay insertion. Pruning progress is now visible, and its catch-up phase may use up to one hour within the same four-hour overall budget. No chain depth, state validation, fee/signature, recovery, wallet-original or installed-update assertion is removed. The PTY driver additionally requires a reaped successful child exit and cleans up a timed-out owned child as failure. Current-source runtime execution remains necessary.

### Wallet lifecycle follow-through at 55a04865 — 13 December 2026

The [full Clippy job](https://github.com/qaspa-org/qaspa/actions/runs/49115777164/job/151085692903) passed. The [release workflow](https://github.com/qaspa-org/qaspa/actions/runs/49115777173) passed all five jobs: independent builds, 209/209 identical files, clean installation and installed historical A→B. The installed path completed interruption/restore, preserved the cursor, reconnected the retained browser/socket and accepted a new post-update payment, `7b58f763d462ceec71f5b0248fd7fae14f864563d78cbfe78aab4380d52c8cd0`, consistently in the wallet, selected chain, SQL and REST. These results belong to `55a04865`; they do not qualify the subsequent wallet lifecycle correction.

The [real Wallet job](https://github.com/qaspa-org/qaspa/actions/runs/49115777201/job/151085684247) completed Bob's create/key-generation/backup commands, then the CLI failed to exit within the ten-second bound. Source review found that main and delegation-watcher loops competed for one stop request, but only main acknowledged it. The stored watcher also retained a Wallet reference. The correction gives the watcher its own local stop/ack channel; main joins it and clears the stored reference before acknowledging shutdown. A native two-cycle regression checks shutdown and eventual ownership release. Its execution remains pending.

The pinned predecessor used for actual old-reader compatibility contains the same historical shutdown defect. The default current-CLI driver still requires clean exit zero. Only the separate finite old-reader resource helper may accept completed expectations followed by bounded owned cleanup for that named old source. It records actual signals and terminal status and rejects failed expectations and nonzero process failures. Both opening and reading lifecycles remain visible. Unchanged wallet bytes, positive child RSS and exported-backup restore/original checks are still mandatory. This does not qualify historical graceful shutdown or general downgrade behavior.

The full-depth/hour/current-wallet/installed-update and post-merge combined provenance requirements remain unchanged. The current-source outcome belongs in PR #90 after the corrected native run.

### Scan measurement follow-through at 94cbcf48 — 13 December 2026

The [full Clippy, Linux-release and WASM/no_std jobs](https://github.com/qaspa-org/qaspa/actions/runs/49121047550) passed on this source. The [Wallet job](https://github.com/qaspa-org/qaspa/actions/runs/49121047529/job/151102196780) passed the six real-PTY lifecycle regressions, native wallet tests and ordinary real-node rehearsal. The [shared pilot](https://github.com/qaspa-org/qaspa/actions/runs/49121047667) passed native miner reconnect/identity and the three-node smoke. The [integrated Services job](https://github.com/qaspa-org/qaspa/actions/runs/49121047551/job/151102196916) passed 47 stages and 85 executed checks, including 10 browser cases without skips. These are source-specific results; they do not qualify the following measurement additions or unfinished long jobs.

A plan-to-code review found a remaining obligation in §4 step 5 and §5 step 5.3: snapshot costs and functional scans did not independently measure current-wallet scanning resources. The bounded addition reuses the existing workloads:

- **Key-heavy:** after all original capacity/late-funds/recovery assertions, copy only the disposable restored wallet, retain its 1,026 operations (including 1,024 synthetic cancelled originals), and generate ordinary batches of at most 64 keys until exactly 2,048 retained keys. Check the original wallet and retained originals, then measure a strict read-only current-CLI open/key-list/balance session. Preparation is timed separately; no new funding or payment is required.
- **Reward-heavy:** replace the existing public-profile balance session after funding with the same measured session. Require at least 1,000 coinbase UTXOs at the existing payout, with both mature and immature outputs; no additional mining workload is created.
- **Correctness and provenance:** require every CLI outpoint/amount/address/DAA/maturity flag and the totals to match the independent node observation while the stopped chain's sink/DAA/tips remain unchanged. Require an unchanged encrypted wallet and a reaped current CLI exit zero; the historical shutdown allowance cannot qualify this scan. Bind source/tree, actual CLI digest, profile and the observed population.
- **Memory and response boundary:** measure the actual CLI child's lifetime peak RSS and the complete session's time, including startup, KDF, key listing, TTY and Borsh scan. Record the independent observer's actual uncompressed protobuf-envelope bytes and request/connection time. Separate node samples identify the same owned process and report instantaneous RSS/swap and lifetime high-water RSS; neither a sample difference nor an unchanged high-water mark proves isolated allocation by one request.

The following limits are versioned before execution for these two finite CI fixtures. The 768-MiB CLI ceiling leaves explicit headroom above the earlier encrypted-wallet observations; it is not permission to raise the inventory again.

| Observed boundary | Regression limit |
|---|---|
| Whole current-CLI scan session | At most 120 seconds |
| Reaped current-CLI child peak RSS | Positive and at most 768 MiB |
| Independent single gRPC query, including connection | At most 10 seconds |
| Actual uncompressed protobuf response envelope | Positive and at most 8 MiB |

These are CI regression envelopes, not a public UX/SLA, a maximum RPC cardinality, isolated response-allocation measurement, Borsh wire-byte measurement, WAN bandwidth or a qualification of the named D18 operator hardware. Node memory samples add observations, not an invented separate pass threshold. Failed budget receipts retain the measurements with no success claim; exported evidence contains no wallet files or private keys. Three focused contract tests reject exceeded/missing measurements and a failed or historically cleaned-up current process. The new real scans still require native execution.

The full-depth T32 recovery with restored CLI, sustained hour, complete capacity continuation, installed A→B and post-merge combined H3→H4→H5 requirements remain in force. Their final source-bound result belongs in PR #90.

### Complete-key recovery follow-through at a505b988 — 13 December 2026

The [installed release workflow](https://github.com/qaspa-org/qaspa/actions/runs/49126283962) passed all five jobs for this source: independent builds with 209/209 identical files, clean installation, and actual historical A→B update including interruption/restore, retained browser/socket reconnection and a new payment. The [integrated Services job](https://github.com/qaspa-org/qaspa/actions/runs/49126283766/job/151118677693) passed all 47 stages and 85 executed checks, including 10 browser cases with no skips. These are source-specific controlled-profile results; the live H5 receipt still uses sibling provenance rather than the required final combined master source.

The [Wallet job](https://github.com/qaspa-org/qaspa/actions/runs/49126283709/job/151118778773) passed 265 native tests and seven payment integration tests, ordinary and T32 real-node recovery, and the public-profile PoW/maturity/recovery scenario. The strict reward-heavy scan passed with five retained keys and 1,002 payout UTXOs under the predeclared scan budgets. The pinned older CLI completed finite read/export of the grown 1,028-key / 1,025-record wallet; the new CLI restored that export. Historical forced shutdown remained separately recorded, not a clean-exit qualification.

Capacity continuation then failed while Bob attempted to split his 10,000,000-sompi input into a 2,000,000-sompi late payment and change. Under the unchanged storage-mass formula, even zero fee gives 525,000 mass, above the 100,000 standard-transaction bound. The correction uses a 100,000,000-sompi initial funding payment, a 50,000,000-sompi late receipt, and subsequent exact-outpoint spends of 20,000,000 and 30,000,000 sompi. Fee caps, validation, maturity and consensus parameters are unchanged. This fixture qualifies continuation and recovery; it does not establish support for the previously chosen small-output split.

A separate acceptance review confirmed that counts, funded payout/receive addresses and original-transaction digests did not establish preservation of every key through the actual predecessor export and stale restore. The native fixture now exposes a public canonical key projection, and the real CLI transcripts must preserve every address/commitment identity, role, batch and permitted state transition. New allocation must correspond to the actual payment; backup/restore may retire unused keys but cannot change their identity or revive an allocated/retired key. Duplicate, omitted, changed or unexpected keys fail the assertion. This adds qualification assertions only; wallet runtime and storage formats are unchanged.

The failed capacity run did not reach stale late-funds recovery, the 2,048-key scan or H3/H4. Neither its earlier successful stages nor the installed-release result closes those obligations. The corrected candidate requires actual execution, full-depth T32 recovery and the final combined H3→H4→H5 handoff.

### Native receipt and full-depth budget follow-through at 1eeccf30 — 13 December 2026

This receipt belongs to source `1eeccf30fda50a09b5ab2b4825404e30c75cac48`, tree `cf90b4358aa71f2c119576845760374b94bce614`. Default PR checkout `a9523616dfab3089da906adc73e8d86dfb838e1f` has the same tree; explicit node, Wallet, Release and Integrated scenarios use the actual head SHA. These results do not qualify the subsequent budget correction.

| Existing acceptance | Executed result on 1eeccf30 |
|---|---|
| Core and cryptographic implementation | [Tests](https://github.com/qaspa-org/qaspa/actions/runs/49134508805): **8/8 SUCCESS**, including full Clippy, native tests, Linux release, WASM and no_std. [ML-DSA](https://github.com/qaspa-org/qaspa/actions/runs/49134508784): **6/6 SUCCESS**, including real Docker verification and bounded delegation/master-state fuzz. These implementation results do not prove the composed chain's cryptographic assumptions. |
| Wallet continuation and recovery | [Wallet](https://github.com/qaspa-org/qaspa/actions/runs/49134508741/job/151145033467): **SUCCESS**; 32 Python, 265 native and seven payment integration tests; ordinary, controlled T32 and public-profile recovery, finite-cap continuation, late old-address funds, restored spends and both scan-resource scenarios completed. |
| Public candidate rules | [Public PoW](https://github.com/qaspa-org/qaspa/actions/runs/49134508781/job/151170754539): **SUCCESS**; 1,006 real mined blocks, 593,299,782 nonce checks and 2,779,770 ms elapsed. Reward DAA 2 was rejected for spending at DAA 1001 and accepted at 1002 under unchanged maturity 1000. Peer relay, isolated persisted reopen, reconnection and another accepted payment passed. |
| Sustained resources | [T32 hour workload](https://github.com/qaspa-org/qaspa/actions/runs/49134508781/job/151170754410): **SUCCESS**, 36,000/36,000 payments over exactly 3,600,000 ms of live arrivals; zero unexpected rejections or missed slots; p95 accepted-ID observation latency 697 ms, queue peak nine, drain 1,001 ms, persisted reopen and another payment. Preparation was separately measured at 76,741 ms. |
| Installed release | [Release](https://github.com/qaspa-org/qaspa/actions/runs/49134508873): **5/5 SUCCESS**, 209/209 files identical across independent builds, clean installation and historical installed A→B. Actual backup/interrupted-placement recovery, cursor preservation, retained browser/socket reconnection and a new payment passed, including reconfirmation after restart. External node binaries remained A during the Services update; arbitrary node-DB downgrade is not qualified. |
| Services and other selected contracts | [Integrated/live Services](https://github.com/qaspa-org/qaspa/actions/runs/49134508811): **2/2 SUCCESS**, including 47 integrated stages / 85 checks / 10 browser cases without skips, plus 21 API contracts and sibling H5. PQ core, shared pilot, package/MSRV, API, Explorer and Services Python passed; six separately skipped Indexer modules are not counted as executed. |
| Full-depth recovery | [MuHash](https://github.com/qaspa-org/qaspa/actions/runs/49134508781/job/151170754646): **FAIL** at the 60-minute fresh-peer IBD checkpoint. [T32](https://github.com/qaspa-org/qaspa/actions/runs/49134508781/job/151170754561): **FAIL** at the three-hour seed bound. Whole Mining is terminal FAIL: baseline, public PoW and hour workload passed; neither full-depth path completed. |

The Wallet log confirms actual predecessor **read/export**, not the allowed refusal alternative: source `2f46444e058528e0c2a5041ac01e2f8fc12334a7`, rebuilt CLI SHA-256 `9fe04ebc6b631ec1481d3a95042fd5cc6b72065aa420bf46649f2c446fe2ed3a`. The complete-key gate reports **initial=1024, grown=1028, stale_restored=1028, scan=2048, old_reader=1**, comparing canonical public identity, role, batch and permitted state transitions through predecessor export and stale-backup restoration. Original transactions and exact late receive/payout spends remained covered. Historical owned-process cleanup remains distinct from graceful shutdown; the current CLI still requires a clean exit.

Both scan-resource gates passed their predeclared limits with populations **five keys / 1,001 UTXOs** and **2,048 keys / 66 UTXOs**. Exact timings, RSS and response sizes are retained in JSON; the terminal log does not print them, so they are not claimed as separately read. The hour workload's arrivals/drain window had sampled aggregate RSS **3,910,725,632 bytes**, zero sampled swap, four logical CPUs and the modeled shared 100-Mbit/s loopback limit. This covers both daemons plus signer/miner/harness; it is not a full-job peak, per-node measurement, durable-wallet TPS, public-routing result or qualification of the owner's D18 hardware.

**Two distinct time-bound failures.** MuHash completed the unchanged 1,512,200-block seed in 5,362,052 ms, then passed actual pruning and the 1,512,198-block archive cursor. Fresh-peer IBD began at 19:22:44 UTC; 1,080,200 headers completed at 19:59:32, staging committed at 20:04:56 and 431,998 UTXOs arrived by 20:05:00. Bodies advanced to 508,266 / 47% at 20:22:36 before the deadline at 20:22:44. The reward matched but the required sink/DAA checkpoint was not reached. Overall elapsed was 9,358.43 seconds, below four hours. IBD completion, reopen and subsequent spend were not PASS. Artifact `16694662637`, ZIP SHA-256 `87cf72b026606c6b353db1b24e670cc9978a44ca5095e783a281c3a108dd9989`.

T32 separately stopped at block **1,482,054 of 1,512,200** when its seed reached three hours. Its last 80,000 reported blocks took 953,226 ms, with progress continuing up to the limit. Extrapolating that recent rate suggests about six additional minutes for the remaining 30,146 blocks, or roughly 186 minutes for the seed; this is an estimate, not executed completion. The full invocation took 10,820.40 seconds. Actual pruning, archive traversal, fresh-peer IBD, persisted reopen/readback and joined restored-CLI spend were not reached. The log establishes neither a deadlock nor a root mismatch. Artifact `16696357151`, ZIP SHA-256 `1cd1b221cac2c92bc0db08f5fa54759dc8513cfe45e3972314ea21f41b6fbfe5`.

**Bounded next experiment.** The existing full-depth scenario now allows seed **210 minutes**, fresh-peer IBD **120 minutes**, and a shared overall **330-minute** budget. Its hosted job allows **360 minutes**, leaving 30 minutes around the scenario for setup, termination and diagnostic upload; GitHub documents a [six-hour maximum for hosted jobs](https://docs.github.com/en/actions/reference/limits). The separate pruning catch-up stays at 60 minutes. Both profiles retain 1,512,200 real-PoW blocks, source and archive validation, exact root/reward/sink/DAA/cursor/reopen checks and the actual restored-wallet spend. Other short waits are unchanged. The unpublished IBD-only 60→90 proposal was superseded after the T32 result exposed the independent seed limit.

These are execution limits for obtaining the missing evidence, not accepted production performance or a pass under the former four-hour bound. Local maxima are constrained by the shared cap: seed 210 plus IBD 120 would leave no time for the other stages. At the approximately 186-minute seed estimate, a fully used 120-minute IBD allowance leaves around 24 minutes for pruning, cursor walks, readback and wallet recovery; those T32 durations remain unmeasured. The next run must complete every required assertion within its actual bounds. Another timeout requires diagnosis of the measured stage, not automatic extension.

Wallet H4/supplement and Services H5 passed as **PR sibling joins**. Final combined Mining → Wallet → Services still requires one merge SHA. Wallet's existing 300-minute producer wait and Services' existing 180-minute wait are unchanged. If a consumer finishes before its producer is ready, preserve the producer and rerun only that consumer on the same merge SHA after the upstream whole-run SUCCESS. The nearest operational Testnet remains MuHash under its stated assurance boundary; T32/public-candidate results neither select nor deploy the network. The corrected source needs its own applicable native qualification and internal review.

### Full-depth result and bounded reclamation follow-through — 14 December 2026

On exact source `954dcc51`, 12/13 workflows succeeded. [Mining](https://github.com/qaspa-org/qaspa/actions/runs/49162579794) completed with four successful jobs, one failed. MuHash completed the unchanged 1,512,200-block prefix, pruning, 1,512,198-block archive traversal, real P2P IBD, persisted reopen and recovered spend ([artifact 16707451548](https://github.com/qaspa-org/qaspa/actions/runs/49162579794/artifacts/16707451548)). T32 completed the same prefix, pruning and archive traversal, then processed 23% of the retained bodies before its unchanged 120-minute IBD deadline ([artifact 16712211585](https://github.com/qaspa-org/qaspa/actions/runs/49162579794/artifacts/16712211585)). The recovered reward was present, but the required sink was not reached. Joined reopened-node/CLI spend did not run. Both archives' 21-entry SHA-256 manifests were verified. The whole T32 process measured 11,073,700 KiB peak RSS and 204,861,768 filesystem input blocks versus MuHash's 10,546,892 KiB and 5,173,368 input blocks; separate hosts and different termination points prevent causal attribution.

The source review identified a concrete avoidable GC cost: a retired root's newly zero-reference descendants were each queued for a subsequent RocksDB batch even when the current batch had room. The correction drains the existing FIFO queue and cascades into its bounded in-memory overlay, atomically recording unprocessed descendants; no new queue, persistent state or locking policy is introduced. Empty enqueue avoids a redundant sequence write. Small-tree one-batch and large-tree bounded partial-commit/reopen regressions supplement the existing restart-before-first-GC, shared-owner and failed-write tests. This reduces write-batch count by construction, not yet a measured full-depth speedup. No increase to the time/depth limits, no change to T32 commitment or consensus verification, and no weakening of recovery gates.

Synchronize the actual master `6d66eb26` through the preserved integration ancestry; resolve Services/landing overlap without replacing either owner's feature, retain both regression suites. Keep the separate newer Services/payload workstreams and public-launch scope out of this correction. Qualify the combined candidate with one ordinary CI cohort; the full-depth outcome and combined master H3/H4/H5 remain open.

### CodeRabbit and combined-cohort repair (2026-12-14)

On source `4c146674`, the native T32 ownership suite passed 4/4; the Mining workflow failed on its stale expected count of three, so the full-depth children did not execute. The combined Services real live-chain run reached the landing-preview/full-graph equality assertion with different block windows after the outage phase; Integrated Stage B passed. The upstream package trial had a cancelled macOS Intel TLS child, not a diagnosed source failure. Keep all gates and qualify a single corrected source rather than repeatedly dispatching the obsolete cohort.

The bounded review repair corrects Mining's exact test count, includes the CLI entrypoint in both downstream push filters, avoids the T32 preallocation override on an empty configured set, preserves the current selected-chain cursor's reorg coverage gap until a replacement can be applied, and adds the landing raw-block/cursor barrier before comparing documents. E2E waits, process/evidence ownership, wallet observer pagination, release completeness/executability, reset backup exclusivity and test database isolation are corrected without adding a new public feature or storage format. Socket keepalive follows the narrow existing Services approach; idle-chain notification timing is not treated as liveness failure. All new runtime and regression checks require the new cohort. The two remaining GC findings receive a bounded source correction: ordinary commits publish success after the durable write even if later GC fails, log the outstanding reclamation, and require the next ordinary mutation or startup to recover it before further publication. Block pruning atomically persists one removal and its queue, then releases the pruning/reachability/status/relations guards and processes one durable GC batch at a time, checking shutdown between batches. A GC error leaves the retention checkpoint incomplete for recovery. The tree writer stays unique; ordinary mutations still drain before adding debt. Native tests exercise the actual pruning API, partial reclamation, a real read-only RocksDB write failure, and a deliberate post-commit queue fault. This does not guarantee an absolute lock latency (the individual DB batch and competing writers may still wait); measure it in the existing full-depth qualification. No claim of current native PASS, full-depth T32 success, combined H3/H4/H5, or launch readiness is made here.

### Follow-up to exact-source CI and review — 14 December 2026

On `a6d27d86`, all five native ownership tests, Wallet, both Services E2E jobs, Mining baseline, public PoW and the hourly T32 workload passed. Tests failed solely on the published rustfmt diff; release failed at the expected rollback fault: the rehearsal still expected the old diagnostic while PostgreSQL raised the intended CREATE SCHEMA refusal. Preserve both running full-depth producers until terminal evidence before qualifying a single corrected head.

The narrow correction uses the exact rustfmt output, requires the installed Explorer server entry point and nonempty client JavaScript during generation and verification, and binds the rollback oracle to the deliberate PostgreSQL fault, readable pre-reset dump and unchanged copy fingerprint. The reset transaction also acquires the existing Goose migration lock before the dump through DDL; the API migration connector acquires it on every physical session, including reconnection. No second writer or migration implementation is introduced. The installed B API is tested during the reset dump; legacy and direct SQL writers remain an explicit operator exclusion. No commitment, admission, schema version, protocol format, depth or acceptance threshold changes. All amended checks require source-matched evidence.

### Completion ledger

Each row defines its required source SHA/tree, build/features/profile, executed test/measurement, result and material limitation. The dated receipt above updates the initial implementation state below; the final current-source outcome is recorded in PR #90 so that recording the result does not change the source being measured. An item remains Planned/Implemented until its corresponding evidence exists. Historical receipts remain tied to their original source.

| Slice | Initial state in this plan | Required receipt |
|---|---|---|
| Virtual-state committed publication | Implemented; generation-fenced index reset added; candidate native checks pending | Focused staging/write-failure/reopen evidence plus affected consensus CI |
| T32 canonical state/DAG/retention/import | Implemented in a separate controlled profile; source review and independent vectors available; candidate native checks pending | Vectors, internal argument/reviews, native state tests, actual header-linked restore and continued spend, measured storage |
| Explicit known candidate profile and consumers | Old pilot, controlled T32 and public Testnet candidate implemented; independent address/genesis checks passed, native consumer qualification pending | Code-derived identity/auth/resource table, old/new vectors, normal producer/consumer E2E |
| Monetary/DAA/reward evidence | Owner target implemented; independent startup arithmetic and sensitivity passed; actual-manager/public PoW and maturity E2E pending | Independent selected-input arithmetic, actual reward/maturity/reorg/spend ledger |
| Resource budget | Owner target accepted; sustained harness implemented, candidate hour run pending | Named target, exact shape/node/wallet measurements and honest topology |
| Wallet capacity/format/continuation | Baseline encrypted measurements passed; finite 2,048 / 2,048 candidate and continuation implemented, new native qualification pending | Encrypted snapshot costs, finite cap selection, new spend beyond former cap, late funds and restore |
| Existing bundle/API/data integration | Services integrated with ancestry retained; compiled reports, precise money contracts and actual historical-A/current-B rehearsal implemented; native qualification pending | Real artifact profile/formats, exact-money selected fields, populated update/rollback/restore |
| Final PR/release qualification | Not run for the new implementation | Exact-candidate required checks/review and authorized merge; public launch only under concrete authorization |

### Source navigation

Current authority: [MVP](QASPA_MVP.md), [Decision Register](DECISION_REGISTER.md), [Launch Readiness Checklist](LAUNCH_READINESS_CHECKLIST.md), [Phase 0](phases/PHASE_0_PROTOCOL_FREEZE.md), [Phase 1](phases/PHASE_1_PQ_WALLET.md), [Phase 2](phases/PHASE_2_MINING_NETWORK.md), [wallet recovery](details/WALLET_RECOVERY.md), [upgrade compatibility](UPGRADE_COMPATIBILITY.md), [priority map](PRIORITIES_AND_EVOLUTION.md) and [research library](research/README.md).

State decision evidence: `research/UTXO_COMMITMENT_DECISION_EVIDENCE_2026-12-07.md`, `UTXO_COMMITMENT_DAG_TRIE_DECISION_2026-12-07.md`, `UTXO_COMMITMENT_RECEIVER_INTEGRITY_2026-12-07.md`, `UTXO_COMMITMENT_RETENTION_CHECKPOINTS_2026-12-07.md`, `UTXO_MUHASH_POSTQUANTUM_OPENING_RESEARCH_2026-12-08.md`. Their historical benchmarks do not qualify the new T32 domains/layout.

Token compatibility research remains deferred runtime scope: ordinary payload stays empty, no dormant opcode/framework is added, and first A remains compatible with actually released B. Existing release and operator continuations are reviewed at their current heads before integration; a stale PR body or older green receipt is not current qualification.

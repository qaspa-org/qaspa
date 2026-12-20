# Prelaunch cryptographic implementation review — 13 December 2026

> Historical review of the 13 December implementation. Its T32 findings do not apply to the [current MuHash candidate](../PRELAUNCH_IMPLEMENTATION_PLAN.md).

## Result and scope

**Internal/AI-assisted source review: no additional critical correctness defect was established in the reviewed T32 construction, state-publication path or selected ML-DSA payment API. Native qualification of this new candidate remains required.** A source review, historical passing run or Python model is not a native PASS.

Authority: [Decision Register §1b](../DECISION_REGISTER.md#1b-owner-assigned-cryptographic-review). The owner assigned the review to the assistant/internal reviewers; external-auditor procurement is not required. This report serves existing D03–D05/D08–D10/D19 and R04/R21. [The implementation plan](../PRELAUNCH_IMPLEMENTATION_PLAN.md) owns execution and acceptance.

The recommendation is to retain ML-DSA-44 with the updated pinned backend and qualify canonical T32. This is not external certification, complete FIPS module conformance, universal constant-time execution, complete secret-memory erasure, a uniform 128-bit quantum-security claim for the chain, or a completed release.

**Source:** PR #90's reviewed lineage starts at `d56f70f8fb771359b3d94e811dfce31636641765`, with T32/profile/wallet changes and Services parent `2f46444e058528e0c2a5041ac01e2f8fc12334a7`. This source snapshot follows published candidate `1eeccf30fda50a09b5ab2b4825404e30c75cac48` and includes the bounded pruning-owner, lint, PTY lifecycle, wallet-task shutdown, bounded scan-observation, complete-key recovery qualification and measured full-depth execution-budget corrections described in §6. The refreshed file digests below identify the actual reviewed bytes; a published parent SHA alone does not identify pending corrections. The corrected candidate still requires its ordinary exact-source native qualification.

## 1. Threat model and defensible claim

The remote adversary may provide transactions, blocks, pruning proofs and UTXO chunks or operate an RPC endpoint. The verifier selects a known local profile and independently accepts the relevant header. Peer-supplied roots, network names and self-reported Chain IDs do not supply that authority. Wallets still require their own validated node or an explicitly trusted remote source; no light-client proof system is introduced.

| Property | Reviewed mechanism | Boundary |
|---|---|---|
| Spend an honest compact output | ML-DSA-44, fixed context, canonical complete signing message, public-key commitment | Signature/hash assumptions, authoritative prevouts and trusted signer host/entropy |
| Bind a complete UTXO state to its accepted header | Canonical full-record T32; recomputed expected block root; independent persisted-map rebuild at import | Hash binding for the stated game and correct consensus/header acceptance |
| Continue ownership after recovery | Retained keys/original transaction bytes, covering backups, profile-bound restore and coherent state publication | Actual storage/CLI/update qualification and intact secret material |

T32 removes MuHash algebra from the **selected T32 consensus path**. It does not change the old `pq-devnet-1` pilot, authenticate arbitrary remote state or prevent PoW domination/network isolation. Consensus availability and economic confirmations remain separate assumptions.

Replacing a previously accepted honest state while retaining a fixed root is a targeted opening/second-preimage problem. Choosing two states before fixing a root is a collision problem. Multiple targets and adversarial history require their own analysis; no supply-derived UTXO ceiling substitutes for it. Generic quantum search and collision query models differ, and are not practical machine-cost estimates. Consequently, 256-bit roots do not imply one unconditional 128-bit PQ claim for every boundary. T32 retains 32-byte outer roots, transaction hashes and headers; wider internal nodes alone would not remove those boundaries. Primary sources: [Grover](https://arxiv.org/abs/quant-ph/9605043), [Brassard–Høyer–Tapp](https://arxiv.org/abs/quant-ph/9705002).

The supported candidate description is **PQ-authorized payments and a hash-based canonical header-bound UTXO commitment, under explicit signature/hash/consensus/key-custody assumptions**. Functional E2E cannot prove those cryptographic assumptions.

## 2. Pinned backend and arithmetic delta

Root `Cargo.toml` selects `ml-dsa =0.1.3`, default features disabled, with `alloc`, `rand_core`, `zeroize`. Root and wallet/fuzz lockfiles select `module-lattice 0.2.7` and `ctutils 0.4.8`. Faucet remains a separate, deferred dependency graph outside the selected release bundle; this candidate neither upgrades nor qualifies it.

| Published archive | SHA-256 independently recomputed locally |
|---|---|
| ML-DSA 0.1.2 comparison | `6f6d49c3f3f0e10e18ca975ffda66f8da0ec36521c1d911adcbc521bf0743f5c` |
| ML-DSA 0.1.3 candidate | `38e28827319205698f363692c269e81a627ed8a4817b0e2e94e26a062c39614f` |
| module-lattice 0.2.4 comparison | `c4a1e412c8ee83a1c678f427806219c49c96b2511b9f07497514f0e43fb26155` |
| module-lattice 0.2.7 candidate | `c396ab437b035a3a853cb605424c527a62400ce0388cdd6391c2167b3e1e54b4` |

Candidate archive hashes match the delivered root and wallet/fuzz lockfiles. Primary distributions: [ml-dsa 0.1.3](https://static.crates.io/crates/ml-dsa/ml-dsa-0.1.3.crate), [0.1.2](https://static.crates.io/crates/ml-dsa/ml-dsa-0.1.2.crate), [module-lattice 0.2.7](https://static.crates.io/crates/module-lattice/module-lattice-0.2.7.crate), [0.2.4](https://static.crates.io/crates/module-lattice/module-lattice-0.2.4.crate). Candidate source revisions in the distributions are `358f4a76d033b9e440d1e2caf3f916af009b4ea1` and `9228103eee4d806bcf8b1acc209a1442b61006a6`. `ctutils` version/checksum was read from the root and wallet/fuzz locks; its archive was not re-fetched in this pass. This is not a full transitive dependency audit.

The complete `ml-dsa/src` comparison changes only `algebra.rs` and `ntt.rs`. Seed/context framing, encodings, rejection decisions and verification source are unchanged. Candidate arithmetic still needs native vectors; unchanged surrounding code is not proof of equivalence.

The published 0.1.3 changelog identifies operand-dependent long multiplies on Arm Cortex-M3 and replaces affected key-generation/signing arithmetic with Montgomery kernels. It requires module-lattice ≥0.2.6, whose plain-RV32I path uses fixed-iteration multiplication. Version 0.2.7 additionally introduces fixed-width encoding types unused here. This does not establish that the old Linux x86_64 binary had the Cortex-M3 timing behavior.

Reviewed invariants:

- Field `q = 8,380,417`, primitive root 1753, eight NTT layers and inverse scaling remain explicit. Public twiddles/constants are generated at compile time.
- Lazy NTT coefficient bounds are checked against the signed lane. ML-DSA reduction receives magnitude below `9q` and reduces below `q` before canonicalization. Dot products check lengths and accumulation term count.
- New rounding/decomposition uses a public reciprocal and at most one correction; for `x < 2^23` the underestimated quotient differs by less than one before integer rounding. Powers of two use shifts/masks.
- An independent integer model checked **all 8,380,417 canonical coefficients for each of four moduli** (8,192; 190,464; 523,776; 8,380,417): four passes, 13.053 seconds. This checks the helper mathematics, not compiled Rust/NTT or constant time.
- Multiplication target selection is compile-time. Compiler lowering, hardware latency and the entire signing operation were not proved constant-time in this pass.

## 3. Payment API, standards and secret lifecycle

The actual boundary is [PaymentKey](https://github.com/qaspa-org/qaspa/blob/2985c982ce27937e74a0f509d73a0b0e0cab8a5b/crypto/mldsa/src/payment.rs):

| Operation | Source finding |
|---|---|
| Generate | 32 OS-random seed bytes through a fallible adapter; Qaspa-owned seed buffers are zeroizing; failure yields no key |
| Restore | Exactly 32 seed bytes; wallet checks material kind/version/suite/chain and reconstructed public authorization; no expanded-key truncation |
| Sign | Pure-message randomized API with fresh randomness and `Qaspa/PQPayment/v1`; errors propagate; no deterministic/classical/empty-context fallback |
| Verify | Exact ML-DSA-44 length/encoding conversion and fixed-context verification; no RNG/network/clock dependency |
| Platform | Generate/sign require Linux x86_64; **from_seed still performs secret key expansion on other targets** |

Portable restoration/verification is not a portable qualified signer, and not every secret-bearing computation is platform-gated. The [canonical payment message](https://github.com/qaspa-org/qaspa/blob/2985c982ce27937e74a0f509d73a0b0e0cab8a5b/consensus/core/src/hashing/pq_payment.rs) covers Chain ID, suite/mode/version, selected input, every outpoint/sequence/sigop, authoritative input amount/authorization and outputs/locktime/subnetwork/gas/payload length. Witness/full-hash checks remain separate. DAA/coinbase metadata is not signed, but is authenticated in T32 and checked by maturity/acceptance rules.

[FIPS 204](https://nvlpubs.nist.gov/nistpubs/FIPS/NIST.FIPS.204.pdf) defines the signature interface and additional randomness/intermediate-value requirements. The [official landing page](https://csrc.nist.gov/pubs/fips/204/final) confirms the 31 July 2026 potential-updates notice. Standardization does not certify Qaspa or its surrounding system.

The [primary signing-failure discussion](https://groups.google.com/a/list.nist.gov/g/pqc-forum/c/BF7a9So7-1Y/m/uKFsXZx6BAAJ) distinguishes average repetition counts from the attempt-cap correction 814→821 under its statistical assumptions. Candidate `signing_nonces` permits **16,384 ML-DSA-44 attempts**, ending at nonce base 65,532 without overflowing a complete `u16` nonce batch. Both rejection checks remain. Its fallible randomized API returns an error on exhaustion, and Qaspa uses that path. Optional infallible dependency helpers are not the payment call.

The specific obsolete-814-cap concern therefore does not apply. This is not a measured worst-case-time bound. The complete official errata workbook remained unavailable through normal source tools; no exhaustive row-by-row closure is claimed and no inaccessible rows are invented.

Qaspa's owned PaymentKey is non-Clone/non-plaintext-Serde. Enabled dependency features wipe owned SigningKey, ExpandedSigningKey and SHAKE state on drop. **They do not establish complete erasure:** dependency key expansion/signing retains some derived arrays/vectors (`rhop`, `rhopp`, response temporaries) without automatic zeroize-on-drop; moves/compiler temporaries, stack residue, dumps and swap are outside that assertion. OS randomness is not approved-RBG certification. No secret-extraction/residue experiment was performed.

The candidate assumes a trusted signing host and makes no post-compromise-erasure or FIPS-module claim. Complete transient-memory/target-timing assurance remains existing R04 work; these limits do not by themselves require replacing the primitive or prevent supported-host functional qualification. [NIST ACVP §6.2.2](https://pages.nist.gov/ACVP/draft-celi-acvp-ml-dsa.html#name-requirements-not-covered) likewise separates algorithm vectors from zeroization, DRBG strength and incorrect-length checks.

## 4. T32 construction and canonical state

[state_commitment.rs](https://github.com/qaspa-org/qaspa/blob/2985c982ce27937e74a0f509d73a0b0e0cab8a5b/consensus/core/src/utxo/state_commitment.rs) uses a compressed binary Patricia tree over the **complete 36-byte outpoint**, transaction-ID bytes then LE32 output index, MSB-first within each byte. Splits strictly increase and remain below 288.

| Domain | Input |
|---|---|
| `QaspaUtxoEmptyT32V1` | Empty message |
| `QaspaUtxoLeafT32V1` | Existing full UTXO codec: outpoint, accepting DAA, amount, coinbase flag, script version/length/bytes |
| `QaspaUtxoBranchT32V1` | LE16 split bit, left32, right32 |
| `QaspaUtxoRootT32V1` | LE64 count, node32 |

Each domain is the **public key parameter** of BLAKE2b configured for 32 output bytes, not a secret MAC, prefixed input or truncated BLAKE2b-512. The existing [hashers](https://github.com/qaspa-org/qaspa/blob/2985c982ce27937e74a0f509d73a0b0e0cab8a5b/crypto/hashes/src/hashers.rs) and independent Python use the same explicit convention. [BLAKE2 specification](https://datatracker.ietf.org/doc/html/rfc7693).

The complete map determines the tree independently of insertion order. Full records bind acceptance metadata as well as money/authorization. Exact removals compare the old record; remove/add at the same key supports legitimate metadata replacement. Shape/path/count/duplicate checks and checked count arithmetic are explicit. Prepared overlays retain only nodes reachable from the final root.

The independent sorted-stream rebuild holds at most 288 frontier entries and does not reuse incremental nodes. Existing shortened DB keys preserve full-key lexicographic order because omitted trailing index bytes are zero; this is not numeric index order. Boundary tests cover indices through `u32::MAX`.

The independent Python reference was executed successfully in this review. Empty root: `e2f495078f34460597aaa318690429de9c2dd52bc7ed219b503529f991e44bc8`. Changed-DAA and record/leaf/branch/singleton vectors are retained by that fixture. At `057a1806`, all five native canonical-state tests passed, including independent vectors, permutations and transitions, in [Mining job 150899148051](https://github.com/qaspa-org/qaspa/actions/runs/49056923975/job/150899148051). This component receipt does not qualify the complete pruning/import/recovery path or pending source corrections.

## 5. Header, durable ownership and recovery composition

### Accepted state and publication

[UTXO validation](https://github.com/qaspa-org/qaspa/blob/2985c982ce27937e74a0f509d73a0b0e0cab8a5b/consensus/src/pipeline/virtual_processor/utxo_validation.rs) derives the existing accepted mergeset's net diff from the selected parent's retained state. T32 follows that **accepted full-record diff**. Expected root equality precedes StatusUTXOValid; accepted-ID, reward and transaction validation remain separate. A header root does not mean every transaction physically in its own block is already accepted. Templates use current virtual state, preserving DAG semantics. Commitment binding alone does not prove valid monetary transitions.

[utxo_tree.rs](https://github.com/qaspa-org/qaspa/blob/2985c982ce27937e74a0f509d73a0b0e0cab8a5b/consensus/src/model/stores/utxo_tree.rs) derives immutable nodes without replacing the monetary map. Durable owners are retained blocks, virtual, pruning state and partial import. Refcounts include owners plus each stored branch's child edges once; existing pruning/session locks protect active traversals. Ordinary Arc<Hash> values are not durable reader pins.

Nodes/owner replacement share the caller's actual RocksDB batch under the final tree lock. Discarded preparation publishes nothing. Counts/GC sequence are checked. GC drains in batches of at most 1,024 work items with durable backpressure: ordinary mutations drain before adding debt, while block pruning may persist one removal and then drains outside its exclusive outer guards with a shutdown check between batches. A postcommit GC failure is logged separately; ordinary callers observe committed success, and further ordinary mutation or startup must successfully drain pending work. Interrupted/failed block-pruning cleanup leaves the retention checkpoint unfinished. This is bounded work per batch, **not a guaranteed upper bound on lock or I/O latency**. Restart drains committed work. Archive mode deliberately retains more roots/storage.

[virtual_state.rs](https://github.com/qaspa-org/qaspa/blob/2985c982ce27937e74a0f509d73a0b0e0cab8a5b/consensus/src/model/stores/virtual_state.rs) keeps historical bincode fields and hydrates a serde-skipped T32 root. The side checkpoint hashes the **exact persisted bytes** under `QaspaVirtualStateT32V1`; reserialization of unordered containers is not equivalent. Related state/root commit before cache/LKG publication. Startup validates the pair before publication; missing/mismatched metadata fails closed without MuHash fallback. This checks checkpoint coherence, not integrity against an attacker who can rewrite the entire database and its public digests.

### Import and readiness

Existing wire chunks carry UTXO records. Closed local ImportedUtxoState chooses the scheme from the known profile, not a peer-supplied algorithm. T32 begin binds the locally accepted pruning point and clear/restart boundary. Duplicate validation precedes mutation; each chunk commits records and partial tree together. Completion matches both the accepted header root and an **independent rebuild of persisted records**.

Block, virtual and pruning owners are adopted while the durable stable flag stays false. Import ownership is released after replacement owners exist. Proof/catch-up placeholders lower readiness with their placeholder state. Interrupted copies remain unready and restart through existing clearing; no unsupported partial-import resume is claimed.

The final IBD flow runs synchronous index reset handlers before publishing ready. Process-local generations reject queued UTXO changes from a previous reset/retired consensus before index mutation; errors produce no newly forwarded UTXO change. This does not retract client events already forwarded before reset. Consumers retain normal override/resnapshot handling. Process-reopen evidence does not prove power-loss/controller-flush durability.

The [joined T32 recovery fixture](https://github.com/qaspa-org/qaspa/blob/2985c982ce27937e74a0f509d73a0b0e0cab8a5b/testing/integration/src/pq_recovery_tests.rs) now uses the same full-depth prefix and fresh P2P receiver for an ordinary wallet recovery. Before any reward is credited, the real CLI creates and verifies a covering encrypted backup and the original wallet home is removed. After the receiver imports and reopens without peers, bounded pages of its persisted pruning map are rebuilt and compared with its own accepted pruning-header commitment; point, sink, DAA, readiness and state generation must remain unchanged. The [CLI coordinator](https://github.com/qaspa-org/qaspa/blob/2985c982ce27937e74a0f509d73a0b0e0cab8a5b/testing/fixtures/pq_recovery_wallet.py) then restores into a fresh home, discovers the exact imported reward at its retained retired key, covers new change keys and submits through that receiver. The test checks the exact input, recipient/change/fee, peer-relayed full hash, accepted effects on both nodes, and the original journal/witness after another CLI process opens it. The same-source CLI and shared PTY driver are included in the [existing hashed Mining artifact](https://github.com/qaspa-org/qaspa/blob/2985c982ce27937e74a0f509d73a0b0e0cab8a5b/.github/workflows/mining-network.yml); its consumer checks the receipt's source/tree/profile, compiled wallet-format report and actual CLI/helper/driver hashes. Python optimization is unset so qualification assertions execute. This is implemented qualification awaiting native execution, not an existing PASS or a wallet-side state-proof protocol. The historical MuHash branch retains its direct-signer scope.

Before reconnecting that receiver or mining the live extension, the existing [logical file-length helper](https://github.com/qaspa-org/qaspa/blob/2985c982ce27937e74a0f509d73a0b0e0cab8a5b/testing/integration/src/pq_payment_tests.rs) also samples the still-owned source, archive and reopened receiver directories. All three must retain the seeded sink before and after the blocking-worker observation. The log and T32 joined receipt preserve per-node bytes and vanished-file counts. This closes the previous observation gap caused by sampling after temporary-directory cleanup. Background compaction can continue during the walk: these are non-atomic logical appdir lengths, not allocated blocks, peak storage or physical write measurements. The sample adds no workload or acceptance threshold and does not replace retained-tree/GC or sustained-resource qualification.

## 6. Review dispositions and remaining execution

| Pass | Finding / disposition |
|---|---|
| Property and encoding | Full-record canonical tree/domain/count and distinct binding games reviewed; retain T32 candidate without uniform whole-chain strength claim |
| Dependency/API | Exact archives, contained arithmetic delta, seed/context/length/RNG/error/platform boundaries reviewed; qualify 0.1.3 natively |
| Storage/composition | Accepted mergeset root, ownership/GC, original-byte checkpoint, import/rebuild/readiness and generation fence reviewed; no additional critical source finding |
| Native compile follow-through | [Mining job 150888974954](https://github.com/qaspa-org/qaspa/actions/runs/49053839760/job/150888974954) exposed two type/borrow errors at `3993b342`: RocksDB `PrefixRange` now receives the same prefix as a byte slice, and the owned prepared tree update is extracted before moving its context's borrowed `GhostdagData`. These corrections preserve tree bytes and durable-write ordering. They compiled at `057a1806`, where all three durable-tree ownership tests passed. |
| Native fixture/test follow-through | [Mining job 150899148051](https://github.com/qaspa-org/qaspa/actions/runs/49056923975/job/150899148051) failed the native DAG fixture because it validated a pruning proof against an empty staging consensus with no genesis header. The corrected fixture mirrors existing IBD: validate against initialized active consensus, then apply to empty staging; proof validation and all import/reopen assertions remain. Two other test-only corrections replace redundant error closures and annotate the index test's collected `Vec`. These do not change production state handling. Native requalification of these corrections is pending. |
| Joined recovery acceptance | The acceptance audit found that a direct-signer spend after fresh node import and a separate wallet restore after same-DB reopen did not establish the required joined path. The existing T32 full-depth case now restores and spends through the actual CLI/journal on its imported receiver, with local persisted-map/header readback and explicit source/binary/backup/transaction bindings. No second long prefix, new wallet API or production RPC is introduced. Source review found no remaining material gap in that fixture; its required native run remains pending. |
| Claims | Unsupported-platform seed expansion, incomplete transient erasure and unavailable full errata workbook recorded explicitly |
| Native qualification follow-through at 955a9199 | All seven non-lint Tests jobs, canonical-state/DAG components, public PoW/maturity/CLI recovery, the 36,000-payment hour, MuHash full-depth, independent bundle builds and clean install passed. T32 full-depth stopped after the valid 1,512,200-block prefix while awaiting first-checkpoint pruning; joined import/wallet recovery did not execute. Old-reader accounting and installed A→B also failed before their final acceptance. See the implementation plan's dated receipt. |
| Bounded follow-up corrections | Keep the pruning transition recomputation and equality with the accepted block root, but reuse the already-owned immutable nodes when moving the pruning owner. Map, position and ownership still share the existing batch; no new state flag or format is added. Progress diagnostics and a one-hour catch-up bound were introduced under the then-current four-hour overall fixture budget; the measured-budget follow-through below updates only execution limits. The exact gain and complete recovery still require a native run. Two equivalent checkpoint condition rewrites and a test-only error-constructor cleanup address Clippy. |
| PTY qualification follow-through | The shared CLI driver now drains and reaps its own child even while output is continuous, checks its exit status, and performs bounded owned-child cleanup on failure; forced cleanup is not a successful exit. Three real-PTY process fixtures cover clean/nonzero/stalled shutdown. Capacity failure diagnostics preserve the driver code and actual child RSS. The installed-pilot check waits for both complete payout lines rather than the earlier batch heading. These corrections need current-source native execution. |
| Shared qualification fixture follow-through at 28d90db6 | Full Clippy found the same profile-report fixture included by two integration modules. Declare it once in the existing Linux x86_64 test crate and import it in both modules; the report authority and bytes do not change. The public PoW progress predicate uses the equivalent integer `is_multiple_of(100)`. Current-source compilation and lint execution remain required. |
| Actual wallet lifecycle at 55a04865 | The strict driver exposed a real shutdown race: main and watcher consumed the same stop request, but only main acknowledged it. A stored Arc cycle also retained the Wallet. The correction gives the watcher a local stop/ack pair; main joins it and clears its stored reference before acknowledgement. A native two-cycle stop/ownership regression has been added; new execution is pending. |
| Historical reader boundary | The pinned predecessor `2f46444e` contains the same shutdown defect. Current CLI sessions still require successful commands and reaped clean exit. Only the separate finite old-reader helper may accept completed commands followed by bounded owned cleanup for that exact old source; actual signals and terminal status are recorded. Failed expectations and nonzero process failures are rejected. Both open/read outcomes, unchanged wallet bytes and exported-backup restore/original checks remain required. This is not historical graceful-shutdown or general downgrade qualification. Six real-PTY regressions cover the default strict behavior and the historical boundary; new execution is pending. |
| Current-wallet scan coverage | The plan audit found that encrypted snapshot and functional balance evidence did not measure retained-address scan resources. The existing capacity/public wallet fixtures now measure the strict current CLI at 2,048 retained keys and at least 1,000 payout rewards respectively, using unchanged stopped-chain comparisons. Separate whole-CLI, observer protobuf/query and owned-node lifetime/sample memory fields have explicit boundaries; thresholds are fixed before execution in the implementation plan. No RPC batching, wallet compaction, extra mining workload or new product SLA is introduced. Native execution remains pending. |
| Complete-key recovery coverage | Source and actual predecessor-path review found that counts, funded addresses and original-transaction digests did not compare every retained key after old-reader export or stale-backup restore. The public native fixture projection and complete real-CLI comparisons now bind identity/role/batch/digest and exact permitted state transitions; duplicate, missing or changed keys are rejected. These are test-only assertions. The existing late-funds fixture amounts also exceeded unchanged storage mass; corrected amounts retain exact-input recovery and ordinary validation. Final native continuation/key-scan execution remains required. |
| Measured full-depth budget follow-through at 1eeccf30 | MuHash job `151170754646` passed the real 1,512,200-block prefix, pruning and archive traversal, then failed its 60-minute fresh-peer IBD checkpoint while body processing still advanced at 47%; the indexed reward matched but the required sink was not reached. T32 job `151170754561` separately exhausted its three-hour seed bound at block 1,482,054 of 1,512,200, before pruning, IBD, reopen or joined-wallet execution. Both results remain FAIL. The reviewed test-only correction uses a 210-minute seed, 120-minute fresh-peer IBD, 330-minute shared scenario and 360-minute hosted job. The separate 60-minute pruning wait and every root/sink/DAA/address/outpoint/UTXO/cursor/reopen/real-wallet-spend assertion remain unchanged. Local maxima do not guarantee time inside the outer cap. These finite allowances define the next experiment, not production performance, a pass under the former four-hour limit or a guarantee of completion. Wallet/Services consumer deadlines remain unchanged; if their producers finish later, rerun only the affected consumer on the same source. The corrected source requires its own applicable native qualification. |
| T32 reclamation write amplification | The full-depth `954dcc51` run passed seed/pruning/archive but stopped at 23% retained bodies after 120 minutes. GC previously wrote a separate durable batch for each newly retired descendant level. Reuse the existing bounded queue and one atomic overlay to reclaim up to 1,024 work items per batch, persisting remaining zero-reference descendants atomically. Empty enqueue no longer rewrites the sequence. No format, root, reference-count or pruning assertion changes; add small/large-tree partial-commit/reopen regression. Native correctness and actual IBD speed remain unqualified on the new source. |
| Evidence | Historical d56 and 0.1.2 results remain source-specific; Python arithmetic/reference passes are not native execution |

Earlier corrections present in reviewed source include full-record DAA binding, GC producer backpressure, committed-success reporting with separately logged postcommit GC errors, original-byte checkpoints, unready proof placeholders, accepted pruning-point identity and queued-notification generations. They were checked in the final composition rather than accepted solely from earlier reports.

Existing acceptance still requires:

1. Candidate native compile/tests, independent T32 vectors, storage/reopen and index-generation regressions.
2. Frozen payment corpus and independent signatures rechecked under 0.1.3, preserving r1's **0.1.2 producer provenance**. [Historical assurance counts](../research/CRYPTO_ASSURANCE_CHECKS_2026-12-09.md) are not automatic passes for new arithmetic.
3. Actual selected-profile PoW/P2P pruning/archive/receiver import/restart and continued accepted payment, joined to covering encrypted wallet restore.
4. Approved sustained workload with actual placement/CPU/RSS/queue/storage/import costs; shared-process measurements must not be labeled per-node or WAN results.
5. Installed old/new wallet and Services compatibility, retained originals, late old-address funds and post-recovery payment.
6. Separate public `pq-testnet-1` decisions from controlled `pq-t32-devnet-1`; easy controlled difficulty is not a final public genesis choice.

These are existing implementation obligations, not new approval gates. This review can accompany the final exact-source receipt; it does not alone close D19/R21, public launch or the six-priority goal.

### Review follow-up — 2026-12-14

On `4c146674`, the native ownership suite executed all four regressions successfully; Mining nevertheless rejected its obsolete expected count of three. The follow-up retains the fourth regression and corrects the gate, closes the CLI-entrypoint trigger gap, guards T32 genesis initialization when preallocation was not requested, and adds bounded selected-chain pagination to the independent wallet observer. No commitment encoding, depth, or validation threshold is changed. The subsequent correction logs reclamation failures after commit, preserves committed success, and requires durable debt to be drained before another ordinary mutation or startup. Block pruning releases its outer guards before processing bounded GC batches and checks shutdown between batches. No second writer, new recovery state, or asynchronous reclamation worker is introduced. On exact source a6d27d86, all five native ownership regressions passed. Full-depth T32 and final combined-head qualification remain outstanding. The updated fingerprints below describe source review, not a new native PASS for the amended head.

## 7. Reviewed source fingerprints

SHA-256 values below identify source bytes at review time, not binaries. Runtime receipts must separately bind the eventual commit and executable hashes.

<!-- source-digests:start -->
| Source | SHA-256 |
|---|---|
| `wallet/e2e/tests/test_observe_selected.py` | `c9ee19b6f343e565a616ef42606baefba305b53b017be0ce7d6750ce7e8f79dd` |
| `consensus/src/consensus/factory.rs` | `7764d66171ca0d7a5545458e0162e1713cda6b88d6db119c692acd874301cd5b` |
| `Cargo.toml` | `81a31c61db287748d29fd9e8f50552eecda84ca30e348cf0d642f7dd897d8f3f` |
| `Cargo.lock` | `657af41b40b76afe92e2465593ba1fc9662981b971e0af6aa0022bb55e7761fb` |
| `crypto/mldsa/src/payment.rs` | `f398732e9dcffeabb20bc88f037e602e0c35a3ab6ece66d92cdf3b934ab2f533` |
| `consensus/core/src/hashing/pq_payment.rs` | `da93509a243e9e55cb8d05938f9ff18cc4e3a7078a74f7296268a12f662c2ed9` |
| `crypto/hashes/src/hashers.rs` | `5d450d1bc57fa0d56a66163e059573d3939cda39ac4368ab15d900aab10fc933` |
| `consensus/core/src/utxo/state_commitment.rs` | `49269638bde7203b7f4b22b2e6dcf652ae8e39e24bbe015d65b846692de58221` |
| `consensus/src/model/stores/utxo_tree.rs` | `c5e40315f3410a0481833345167ba6b55bb77d46fab0652e2c64e81b1a7e291b` |
| `consensus/src/model/stores/virtual_state.rs` | `718fe3c4136653ee4b64e86830e3b73d9f4465433dd6e685e8b894bfd35306af` |
| `consensus/src/model/stores/pruning_meta.rs` | `ca4d353691cb6eb7e798feec99ee94f15ee59ab9eedf06fd9c568aeffd65edc0` |
| `consensus/src/model/stores/utxo_set.rs` | `c31e7342722956bc4f082fa30450fc82a6711b7601d1367fb09966b279ba95b3` |
| `consensus/src/consensus/mod.rs` | `50e98a3c55f8f08c7401ef184d703f286d94e212118435ad5aa003e6caf7e64b` |
| `consensus/src/pipeline/virtual_processor/processor.rs` | `08c60c3e775333854eb91d705700a24d6640086adbcb8bd63ceacd50bc772a24` |
| `consensus/src/pipeline/virtual_processor/t32_tests.rs` | `f45908da5ad7bc5af18f51f81bf01c9898a57ba4d89f54f2d6c58ec7a3d77b55` |
| `consensus/src/pipeline/virtual_processor/utxo_validation.rs` | `deebebb7f134a73ac29b2433f49ba3c7dad4932c2ed609b5e59f73e9504cc13b` |
| `consensus/src/pipeline/pruning_processor/processor.rs` | `c16f50e36344fabfbda1b716f45369abb1488d1ca6e4095c003e9545911d7385` |
| `consensus/src/processes/pruning_proof/apply.rs` | `05f031657c596646571c53d2f0087f2d35254cfac329328ef023f42bce1d7af9` |
| `protocol/flows/src/ibd/flow.rs` | `98ffa8ba6e2f4787bad4db9428dd4aac9eb8fdb36a487a5c99462eabd84d03c5` |
| `indexes/utxoindex/src/index.rs` | `d8837c4c1995fc74ddba95cc0a4e7e5cc512b064b94b7ec2d05861cd2fdb571d` |
| `indexes/processor/src/processor.rs` | `6ea029279cd834390698ef280b5ac381f53853eb7be3a80d4147e754d9bbca41` |
| `testing/fixtures/t32_state_reference.py` | `11bc9261d9a49036b1fec3b8d0d2952d0dfc87556f896368c96f3809c950adc3` |
| `testing/integration/src/pq_recovery_tests.rs` | `e97235a87e0f34180ac813a3a489c98dfbe724b4804f41b63e3698579fb8cb4d` |
| `testing/integration/src/pq_payment_tests.rs` | `4bab8d72ebe37c1bb3da43a416db6ff751169abbb55ed9e800430cc934089700` |
| `testing/fixtures/pq_recovery_wallet.py` | `8801866d8fb40a84720abd1087dc0bcef208fb435da187012bd6e370f2fb0b91` |
| `wallet/core/src/wallet/mod.rs` | `06c0c7ed599163f8c2226716d85bb6dabc44b6a48acc320527f2cb68a4540931` |
| `wallet/e2e/cli_session.py` | `df1eb93d3e767f4a9f65181471a1a35a40a613b5cbc5dacd155073372ecf9ec1` |
| `.github/workflows/mining-network.yml` | `66015ed58a2c3c963c42de380f481b79cc0d2b25d79ae6151e43e8afe13b2415` |
| `wallet/e2e/reader_resources.py` | `8a68e338d51c5b61db38b6ef299146654156e1ca9bfc4ba45fecbf835daa70f8` |
| `wallet/e2e/capacity.sh` | `f8dcbf1ede62236e8ad568a4a38ca03ec69986d301ad024e90aa631804ab3984` |
| `wallet/e2e/run.sh` | `407df553667736f05d95854818ff773b30e9413b9767452d32d632e9ba3fd3a2` |
| `wallet/e2e/observe.py` | `b557466ec016e1126b1a9a8f9304579d0d9cf6305eb02f669166bc916ed0412f` |
| `wallet/e2e/scan_resources.py` | `531a150cf1be53c2f16ec35bc6782135a28cc7cf43416dc4a88f352d3d5f5fa3` |
| `wallet/e2e/tests/test_scan_resources.py` | `6c437264d923eed14c930ff14050250eeef85c2254bbe1c1a54056474d849b56` |
| `wallet/core/src/storage/local/interface.rs` | `6b2297cc0bf6c72f8d3f0ef6bcebbc2480196f20f83e6f3995b161d15ca18a63` |
| `wallet/e2e/key_projection.py` | `9a37e3edb3d4a47fba3e477eb688e12cfc9090ef0c00943ec01010dcb88be5df` |
| `wallet/e2e/tests/test_key_projection.py` | `3cfcb71a5adeda66865d7c77c9579465bafb4912bbe0669cf88563749925937a` |
<!-- source-digests:end -->

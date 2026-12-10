# RQ-01 decision evidence — current qualification and handoff

7 December 2026. RQ-01/R21/P0-15 and existing D19 future-upgrade boundary. **Research recommendation, not an approved new root, mainnet release, independent cryptographic audit, or new required gate.** Current Stage B transparent-PQ payment implementation and its owning PRs continue independently. This is the consolidated decision-facing entry point; earlier experiment reports preserve their exact historical observations.

## Recommendation

**Keep the existing MuHash in the current implementation PRs. Do not claim full post-quantum state-snapshot authentication from ML-DSA authorization.** Retaining it for a public release with a deliberately limited claim remains an explicit owner risk decision, not the default interpretation of "quantum resistant."

If the owner requires hash-based complete UTXO-state authentication before public Genesis, prioritize **Q (hash queue)** for the next reviewed implementation, with T (canonical compressed Patricia) retained as the fallback when canonical set-only recovery or compact membership proofs are required. Q has the lower measured resource costs of those two candidates, but it does not beat the current MuHash storage baseline. Do not select a new state commitment merely for CPU performance. No generic accumulator framework, second authoritative UTXO map, or speculative proof system is warranted.

| Evidence at 1 million synthetic live records, 32 pairs/block | MuHash | Queue | Patricia |
|---|---:|---:|---:|
| x64 in-memory total ms, 4,096 mutations | 12.556 | 11.636 | 34.450 |
| ARM64 in-memory total ms, same workload | 19.952 | 13.227 | 40.636 |
| x64 RocksDB total update ms, WAL on, per-write sync off | 20.482 | 35.301 | 107.432 |
| RocksDB directory MB after compaction/close | 141.94 | 205.33 | 463.16 |
| Peak test-process RSS MiB | 453.9 | 1007.6 | 1290.4 |
| Logical key/value write MB | 0.790 | 2.418 | 9.429 |
| Verified reopen ms | 3603.728 | 2830.366 | 9774.814 |

Different isolated memory and storage runners; not one cross-machine speed comparison. Each 1M row is one sample; full CPU and storage matrices are linked below. The test-process RSS includes the reference data and verifier, and the logical bytes are not physical device write amplification. Retained-history cost, two active views, pruning horizon, sustained realistic PQ signature/relay load and actual production minimum hardware are not captured. Queue is about 1.72x MuHash's update time and 1.45x its compacted disk in this pilot; Patricia is about 3.04x queue's update time and 2.26x queue's directory size. These are trade-offs, not protocol acceptance.

## Fresh opening on actual native accepted-diff data

New independent local standard-library Python [fixture](fixtures/rq01_native_opening_replay.py) and [raw results](fixtures/rq01_native_opening_replay_results.json), against the exact retained [native DAG artifact](fixtures/rq01-native-dag-trace.zip) from [run 47910000152](https://github.com/qaspa-org/qaspa/actions/runs/47910000152). Artifact SHA256 e3a75c05af68422de71b250f5e03eff79b6d72808b788eecc799f004274bc681; fixture SHA256 e0763b2654a5b16722e05cf10bde97c580e493c79d3b29efd5a0fd337006fc7e. Executed with assertions enabled.

Replay each actual native per-block accepted net diff from its exact selected parent and independently reconstruct the queue and canonical Patricia root. Fresh queue import validates externally supplied expected experimental root, endpoint tuple, newest-first bounded batches, exact count and head reachability, record uniqueness and complete last-sign/live-record equality. Chunk sizes 1/3/7. The fresh imported parent is then continued with each real block/virtual diff. All 15 observation root pairs match the independently retained previous replay. 93 full openings (31 state observations times three chunk sizes), 30 continuation checks, 217 rejected corrupted openings (31 each: wrong root, missing prefix, repeated batch, invalid event sign, duplicate record, modified DAA and missing record). Not a production wire parser: the experimental trusted root comes from independently replayed data, not an authenticated candidate header; the fixture materializes its small trace and is not a resource-bound network/DB implementation. The real P2P test qualifies the inherited MuHash transport only.

Reproduce:
```sh
python3 docs/product/research/fixtures/rq01_native_opening_replay.py docs/product/research/fixtures/rq01-native-dag-trace.zip
python3 docs/product/research/fixtures/rq01_storage_counter_oracle.py
```

The [independent storage operation oracle](fixtures/rq01_storage_counter_oracle.py) derives the event and branch counts from deterministic full outpoint keys, not reported totals. [Executed JSON](fixtures/rq01_storage_counter_oracle_results.json) matches all 15 RocksDB rows' put/delete counts and logical bytes, using an independent sorted-key Patricia branch-prefix characterization. It does not measure physical writes or elapsed time.

## Exact engineering evidence

| Evidence | Status and link |
|---|---|
| Existing MuHash unit and native baseline | 18/18 tests, 13 native rows, 16 process-exit controls, [run 47903480502](https://github.com/qaspa-org/qaspa/actions/runs/47903480502) |
| Native DAG/conflicts/reorg + independent roots | 15 block and 15 virtual roots; 30 independent MuHash arithmetic checks, 6 mutated trace negatives, [report](UTXO_COMMITMENT_NATIVE_E2E_RESULTS_2026-12-07.md) |
| Matched Rust x64 + independent C++ | 13/13 rows and 65 paired roots, [run 47915515173](https://github.com/qaspa-org/qaspa/actions/runs/47915515173) |
| Matched ARM64/x64 | 18/18 MuHash, 13/13 rows, 65 equal root pairs across architectures and independent C++, [run 47923130877](https://github.com/qaspa-org/qaspa/actions/runs/47923130877) |
| Native receiver controls | 4 duplicate/malformed imported multiset cases, wrong authentic root rejected and virtual unchanged, [run 47917885472](https://github.com/qaspa-org/qaspa/actions/runs/47917885472) |
| Actual candidate layout RocksDB | 15/15 matched rows, 12 process exits, rollback/replay and verified reopen, [run 47921788488](https://github.com/qaspa-org/qaspa/actions/runs/47921788488), [full measurements](UTXO_COMMITMENT_STORAGE_TRANSPORT_RESULTS_2026-12-07.md) |
| Real pruned node P2P and continuation | 3 nodes, 126 pruning records, 291 equal virtual records, 2 resets, continued live relay, [run 47923553945](https://github.com/qaspa-org/qaspa/actions/runs/47923553945) |
| Full identity/size invariants | Conditional analytic bound and exact-identity reuse witness; 150,000 fresh-DAA controls and 9,531,641 exhaustive transitions at cap 18, [report](UTXO_COMMITMENT_QUEUE_IDENTITY_AND_STORAGE_2026-12-07.md) |
| Extended native cross-branch DAA reacceptance | [run 47924897471](https://github.com/qaspa-org/qaspa/actions/runs/47924897471), exact head 5cd0c729203753664288f9476fa168d520622699; SUCCESS: native cross-branch reacceptance and independent root replay; see final exact-head evidence below |

## Security review package and release decision

The [original MuHASH paper](https://cseweb.ucsd.edu/~daniele/papers/IncHash.html) explicitly bases its security theorem on discrete-log hardness. This does not provide PQ assurance for the inherited composition and does not establish a practical alternate valid opening of an already accepted Qaspa root. The [NIST security evaluation criteria](https://csrc.nist.gov/Projects/Post-Quantum-Cryptography/Post-Quantum-Cryptography-Standardization/Evaluation-Criteria/Security-%28Evaluation-Criteria%29) distinguish reference collision-search and symmetric key-search costs. The [multi-target quantum-preimage literature](https://link.springer.com/article/10.1007/s11128-021-03118-9) distinguishes fixed-target, many-target and unrestricted collision games. These sources were rechecked; direct retrieval of the original queue gist was unavailable in this review session, so no new author claims are attributed beyond the previously pinned research and actual tested algorithm.

Conditional binding review: with separately tagged, unambiguous fixed-width root/record/link encodings, an externally authenticated root fixes the endpoint tuple unless outer-hash binding fails. Two distinct equal-length event sequences with the same head and tail require a link-hash collision (consider the first differing predecessor/input when traversing backwards from equal tails). If the sequence is equal, exact last-sign reconstruction and unique canonical records imply the same live map unless record-digest binding fails. This is a collision-based implication under explicit assumptions, not a proof of a 128-bit quantum fixed-target work factor, not a proof that every accepted tuple is a reachable history, and not an independent audit. Header authentication, consensus-valid history, bounded parsing, atomic publication and multi-target root exposure are separate. Do not assume that 384-bit internal links make a 256-bit outer root 384-bit collision-resistant. For the generic 128-bit quantum chosen-pair collision objective, a 48-byte outer root is the conservative option to evaluate; choosing it changes consensus/header/wire consumers. For an explicitly narrower fixed authenticated-root objective, 32 bytes may be evaluated with independently reviewed multi-target assumptions. Neither is adopted by this document.

Reviewer package: [source/threat review](UTXO_COMMITMENT_RECEIVER_INTEGRITY_2026-12-07.md), [identity proof and counterexample](UTXO_COMMITMENT_QUEUE_IDENTITY_AND_STORAGE_2026-12-07.md), [native and snapshot vectors](UTXO_COMMITMENT_NATIVE_E2E_RESULTS_2026-12-07.md), [measured storage/transport](UTXO_COMMITMENT_STORAGE_TRANSPORT_RESULTS_2026-12-07.md), [retention design](UTXO_COMMITMENT_RETENTION_CHECKPOINTS_2026-12-07.md). Independent qualified reviewer must approve exact candidate hash functions, encodings, security game/width, uniqueness, binding/completeness, authentic roots/activation and residual risks, or record counterexamples. Self-authored review is not an independent reviewer signature. No reviewer assigned or contacted without owner direction.

## Existing F1–F10 scope after evidence

| Gate | Evidence obtained | Remaining only for selected protocol/public assurance |
|---|---|---|
| F1 codec | Actual native bytes, independent arithmetic, x64/ARM64 candidate roots, DAA controls | Adopt exact normative codec/order/limits, native conformance and full metadata/DAA vectors on selected integration |
| F2 DAG | Native accepted diff and reorg oracle | Actual selected root in consensus across arrival schedules, transient outputs, valid rewards and deterministic replay |
| F3 rollback/retention | Synthetic depth 1,000; native disk rollback16 and alternate replay | Actual selected-root DAG retention 1/100/1000, both views, crash-safe bounded GC |
| F4 durability | Native WriteBatch process exit/reopen and receiver rejection | Real selected consensus publication/cache/WAL and power-loss contract |
| F5 IBD | Native inherited MuHash positive transport; 93 candidate openings on real trace and negative controls | Actual selected candidate wire, malformed/truncated/reordered/mixed/stale snapshots, retry/abort and no false-ready state |
| F6 crypto | Source-based conditional binding and explicit threat-model distinctions | Independent qualified cryptographic review and accepted target |
| F7 CPU | Native matched x64/ARM64 to 1M, repeats except 1M, p99 | Production workload and 1/4/8-worker profile |
| F8 disk/resources | Real matched native DB, counters, RSS, reopen/rollback | Both active views, production retained DAG, physical WAL/IO/GC and sustained load |
| F9 growth | Model retention/checkpoint alternatives; actual pruned/full-history control | Long-horizon growth, production network availability and target hardware |
| F10 decision | Evidence ready for explicit policy/algorithm choice | Owner selects claim/commitment before irreversible Genesis, then exact protocol bytes and qualification |

This separates engineering research from a new consensus implementation. No new mandatory gate is imposed on unrelated Core #33, Sync #29, Mining #34, Services #35 or Wallet #37. Do not substitute an unreviewed implementation for the owner decision. No production edits, branch protection changes or changes to active PRs are part of this research update.

## 8 December 2026 addendum — fixed-header quantum opening

The new [RQ-01 MuHash post-quantum opening report](UTXO_MUHASH_POSTQUANTUM_OPENING_RESEARCH_2026-12-08.md) refines, but does not replace, the recommendation above.

- Shor invalidates the discrete-log assumption in the original MuHash collision argument; it does not by itself produce an alternate valid UTXO snapshot. The original Bellare–Micciancio paper discusses the residual modular subset-sum/balance problem. The 2026 quantum modular equal-subset-sum result supplies an algorithm for the abstract post-Shor balance subproblem, but it does not directly solve the fixed-target equation or force one side of a collision to equal the actual selected-chain UTXO state.
- A separate generic quantum path exists through the current 256-bit BLAKE2b MuHash element hash. Since ChaCha20 expands that 32-byte digest deterministically, a second-preimage for one existing record digest creates the exact same 3,072-bit accumulator element. Under the current Mainnet 1→10-BPS historical emission schedule (about 28.3762B KAS, derived from the current subsidy table and conditional on D07 freeze) and a one-sompi minimum nonzero output, substitution of the nominal schedule for a live-supply bound gives an illustrative multi-target scale around 2^97.35 queries. The cumulative issuance/DAA proof needed for that substitution is not established here. MAX_SOMPI is only a per-transaction cap, not the global supply cap. This is a query model, not a practical exploit or a proven lower bound on system security.
- The IBD snapshot importer authenticates the aggregate root but does not replay/prove the historical provenance of each imported UTXO record. This makes the fixed-header opening game and its candidate-record constraints central to D19.
- A separate chosen-record collision game may have a lower generic 2^85.3 quantum collision-query scale for a 256-bit element hash (with an enormous classical BHT table requiring coherent QRAM lookup, not 2^85 qubits) if the attacker can choose both encodings; this is not a demonstrated Qaspa attack because one side must be a genuinely created/spendable output with valid transaction-ID, script, unique-outpoint and selected-chain constraints. The fixed-header multi-target second-preimage model remains about 2^97.35 idealized queries if every issued sompi could be an eligible target; fewer eligible records increase the estimate.
- The hash-queue proposal's 384-bit record/link hashes may avoid the same 256-bit per-record ceiling, but its 256-bit outer root has a fixed-target second-preimage scale near 2^128 and an arbitrary chosen-pair collision scale near 2^85.3 (with an enormous classical BHT table requiring coherent QRAM lookup, not 2^85 qubits) if the attacker's two candidate valid states can be chosen before the header commitment. Its history-determinism, 2N+2 bound, atomic journal, activation bridge and independent cryptographic proof remain open.

**Decision effect:** do not declare MuHash broken by Shor and do not automatically switch to hash queue. Keep the current MuHash implementation baseline while treating D19's security claim as unresolved. Before choosing/retaining a public claim, independently review both the fixed-header multi-target second-preimage game and the chosen-record collision game, verify the 256-bit-seed-to-U3072 concrete hash-to-group construction and group assumptions, finalize D07 supply/min-output bounds, and compare candidate roots under the same quantum/classical threat model. The measured engineering ranking above is unchanged; the security attack-game analysis has been sharpened, not closed.

## Final exact-head DAA reacceptance and local replay — SUCCESS

[Run 47924897471](https://github.com/qaspa-org/qaspa/actions/runs/47924897471), exact head [5cd0c72](https://github.com/qaspa-org/qaspa/commit/5cd0c729203753664288f9476fa168d520622699), job 146997467808: native selected test passed; independent accepted-effects/queue/Patricia verifier PASS. The same transaction's outpoint is present on two selected-parent histories with accepting DAA 1,312,863 and 1,312,867. Complete native records differ only in the DAA field. This is a cross-branch witness, not a same-edge remove/add count: 15 block rows, 15 virtual observations, one selected-parent switch, one conflict group, cross_branch_daa_reacceptances=1, same_outpoint_changes=0. Test-only seeded MAINNET_PARAMS and skipped PoW, not public consensus activation.

Original [CI artifact 16107007974](https://github.com/qaspa-org/qaspa/actions/runs/47924897471/artifacts/16107007974) preserved as [exact ZIP](fixtures/rq01-native-dag-daa-reacceptance.zip), SHA256 3a3a28381472a4644d3f7228b8aecf2fe10d2b9348714b420dab59c1c9f7cfd8 (trace SHA256 d4d677c5665e127059e0eaeda107d095961ca4dca335c7111182316644aede48). Downloaded and reran both independent Python verifiers against those bytes: 30 MuHash roots, 2 source vectors and 6 tampered-trace negatives PASS; 93 candidate openings, 30 continuations, 217 rejected corrupt openings and 15 matching candidate root pairs PASS. [Executed opening output](fixtures/rq01_daa_opening_results.json); [exact-head receipt and full witness](fixtures/rq01_daa_reacceptance_receipt.json).

```sh
python3 docs/product/research/fixtures/rq01_native_muhash_verify.py docs/product/research/fixtures/rq01-native-dag-daa-reacceptance.zip
python3 docs/product/research/fixtures/rq01_native_opening_replay.py docs/product/research/fixtures/rq01-native-dag-daa-reacceptance.zip
```

## 9 December 2026 source-audit addendum — import set integrity and LtHash feasibility

The historical source audit at `90cc0967` identified a missing unique-outpoint/store-integrity invariant in pruning-point import, tracked in [Qaspa #54](https://github.com/qaspa-org/qaspa/issues/54). No authenticated root bypass was demonstrated. **The mitigation is now merged via Mining #34 (`d0412f4e`, present in master `f294ded8`)**: preflight duplicate rejection occurs before writes/accumulation, and a MuHash recomputed from persisted records must match before trusted publication. The retained [H3 run 48224576042](https://github.com/qaspa-org/qaspa/actions/runs/48224576042) reports 6/6 import and 3/3 persisted-store integrity tests passing. See [D19 §2.2](UTXO_MUHASH_POSTQUANTUM_OPENING_RESEARCH_2026-12-08.md) and [Mining receipt §§43–44](../execution/MINING_NETWORK_RECEIPT.md). This addresses the original input/store finding; independent D19 cryptographic assurance and full G7 recovery remain separate.

The nominal Mainnet schedule was independently recomputed from the 426-entry subsidy table and exact 1-to-10-BPS rounding: **28,376,242,445.420252 KAS**. For states reachable through valid history, nonzero output amounts establish \(N\le S_{live}/1\text{ sompi}\). Substituting the nominal schedule as an upper bound on \(S_{live}\) would give fewer than \(2^{62.30}\) UTXOs across two such states, about 10.53 bits below the \(550^8\approx2^{72.83}\) support requirement of the evaluated LtHash16 attack. This remains conditional: the cumulative issuance/DAA bound and its application to all verifier-admissible snapshot openings have not been proved in this package. Identical monetary parameters and no-extra-issuance assumptions do not supply those proofs. See the [D19/ML-DSA assurance check](CRYPTO_ASSURANCE_CHECKS_2026-12-09.md); do not treat the arithmetic margin as a safety conclusion for the current importer or other lattice parameters.

The separate DagKnight dk-lthash-shadow experiment is an unaudited devnet-only shadow, not a production replacement. Its custom Blake2b-512 → two-ChaCha20 expansion has a different quantum security game from the existing 256-bit MuHash element seed: idealized BHT collision search is ~\(2^{170.7}\) queries, while fixed-target/multi-target Grover second-preimage is a different game (~\(2^{225.35}\) at the maximum current target count). These are generic models, not reviewed bounds for the construction. Its 2,048-byte state is 5.33× MuHash's 384-byte state (+1,664 bytes per retained chain block), and its own review leaves Wagner, expansion, SIS/BKZ, quantum k-tree and final-digest questions open. Keep it as a research candidate only.

The scoped native research runs above have completed successfully at their pinned heads; failed predecessor runs remain preserved. Engineering evidence is sufficient for a decision-facing comparison, **not** a claim that a new candidate is integrated or independently audited. No further production implementation is authorized by these tests. Remaining full-state launch qualification is the selected security/commitment policy, qualified independent crypto review, exact production implementation and its existing F1–F10 acceptance; unrelated Stage B implementation may continue. This research PR changes only documentation. The implementation remediation above arrived independently through merged Mining #34; the retained fixtures predate this closeout.

## 9 December 2026 offline evidence reproduction

The retained artifact `rq01-native-dag-daa-reacceptance.zip` was rechecked against SHA-256 `3a3a28381472a4644d3f7228b8aecf2fe10d2b9348714b420dab59c1c9f7cfd8`. The existing scripts reproduced 2 native vectors, 30 block/virtual roots, 93 fresh openings, 30 continuations and 15 candidate root pairs; all 6 malformed trace controls and 217 invalid-opening fixtures were rejected. The storage logical-write oracle output matched its retained JSON for 10,000 / 200,000 / 1,000,000 records. The 426-entry source schedule independently reproduced the exact sompi total above. Commands and scope are in [fixtures/README.md](fixtures/README.md).

This is repeatable arithmetic and fixture-consistency evidence. The trace is explicitly native TestConsensus with seeded Mainnet parameters and PoW skipped; it is not a production network run, independent cryptographic review or validation of an exploit.

# Qaspa: uncertainty-first security assurance and adversarial PoCs — 7 December 2026

**Purpose:** go beyond comparing crypto names. Find the **highest-impact assumptions with the lowest evidence**, distinguish code-level invariant failures from hypothetical quantum attacks, and give existing PR owners finite experiments that can confirm or refute the concerns. **Research only:** no new protocol byte, consensus accumulator, wallet hierarchy, release authorization, production test PASS or independent cryptographic audit is implied.

**Canonical direction stays:** transparent Stage B with ML-DSA-44 first; later Stage A private receive invoices using unchanged *released B* consensus/output/relay. **Owners:** C (Core/cryptographic contract), N (Mining, accepted DAG and UTXO snapshots), W (Wallet operations/backup/recovery), S (node-accepted indexing/API/Explorer). This is an **addendum**, not a replacement for the [existing source audit](PQ_CRITICAL_ASSURANCE_SOURCE_AUDIT_2026-12-07.md), [research library](README.md), [MuHash/queue study](UTXO_COMMITMENT_SECURITY_RESEARCH_2026-12-07.md), [wallet study](PQ_WALLET_RECOVERY_CRYPTO_SECURITY_2026-12-07.md), [research-decision matrix](MVP_DECISION_IMPACT_AND_HANDOFFS_2026-12-07.md) or C-owned [`PQ_PAYMENT_V1.md`](https://github.com/qaspa-org/qaspa/blob/mvp/core/docs/protocol/PQ_PAYMENT_V1.md).

**Source-inspection status on 7 December 2026:** Qaspa master `53600bc7d926a7c696b9f3867603d1edd15f4cf0`, Core PR #33 `c9c155521c61a8ee327cd72386feaf91de7f6ec6`, Wallet PR #37 `c3b1954fd7380b37d1a2d81fa8c49b83a5295690`, Sync #29 `60c008b285045a8406bc37bcbd2a4c240d30d767`, Mining #34 `5b116d27dc4dce05a8e6c6e5a7bc95ef45122a7e`, Services #35 `5eb8999d422c6b5a84da763d083c804cf539f527`. Recheck moving heads for implementation. Files actually read: Wallet `wallet/core/src/storage/payment_keys.rs` blob `d1824040999cfd5c26db5f73f71129c41349404b`, C `crypto/mldsa/src/payment.rs` blob `409e95263bda873becb043fbd1afd75ec19fa9d5`, C protocol blob `41feb59f09341ed30a79fdc1559fb7f7853d3cd8`, S `services/indexer/VirtualChainProcessor.py` blob `1586f8b68a2516af7323f3c3c5ae2810c01d72f6`, Qaspa MuHash arithmetic `crypto/muhash/src/u3072.rs` blob `3b8116beb440c9cb0013e207fb45c0704e940a38`.

## 1. Risk triage: severity and uncertainty are two independent labels

| Question / evidence status | Consequence if wrong | Evidence confidence now | Actual decision/test deadline | What should continue |
|---|---|---|---|---|
| **RQ-01 / R21 — quantum authenticity of UTXO snapshots** | **Critical** if promising an entirely PQ-safe L1/pruned bootstrapping | **High confidence** that current MuHash's finite-field DLP theorem is not a PQ proof; **low confidence** in a *practical valid-UTXO fixed-header forging attack* or a particular replacement's security/cost | **Before public B Genesis/full-state-PQ claim**; no new condition for current bounded C/N/W/S Draft PR E2E | Current C money authorization, N reorg/mining, W backup and S indexer |
| **Proposed hash queue fixed-root/BlockDAG proof** | **Critical** if incorporated into released consensus without reviewed history/journal rules | **Moderate** on toy bounded queue invariant; **low** on fixed-root adaptive cryptography, real pruned import, selected-parent order and RocksDB crash recovery | Before **selecting/implementing** this root in consensus, not at generic PR review | Compare to canonical Merkle in isolated research; keep existing root unchanged meanwhile |
| **RQ-02 public-key commitment / ML-DSA composition** | **Critical** for irreversible funded output bytes and claimed quantum security | **High** that FIPS 204 ML-DSA-44 is specified and current code uses Pure ML-DSA; **low** for a whole-protocol fixed-funded/multi-target/chosen-key security proof | Before public commitment/address freeze and exact security claim, not before W1 storage | Current C corpus and normal C/W/N/S consumer tests |
| **New RQ-16: Wallet exact-payment acceptance** | **High, potentially critical to user-facing payment truth**: a conflicting transaction can make Wallet show A Accepted though A was not accepted | **High source-level confidence** in the Boolean counterexample; **not verified in native Rust/node E2E or confirmed as reachable via the shipped client** | **Before claiming P1-05 and H4 send/status/reorg E2E complete**; no extra gate for W1/H2 | W atomic storage, key coverage, N funding, S accepted indexing |
| **New RQ-17: Wallet final transaction vs confirmed intent** | **High if a caller can persist/broadcast a transaction that differs from what the user approved** | **Medium source-level concern**: `attach_signed` checks only some metadata; actual future callers may already validate or fail closed | P1-05 client/signing finalization and H4, not before independent W2/H2 | Keep one Core signer/resource/preflight; avoid duplicate Wallet signing implementation |
| **RQ-06/RQ-13 wallet recovery / clones** | **Critical** for exposed funds; high long-term UX if choosing HD or non-HD badly | Good source evidence for independent covered batches; no universal proof of off-device custody or all future platform restore | Actual H2 key exposure and H4 funded restore; future derivation choice before *public* backup format | Continue W0 random keys; no new KDF/backup service |
| **RQ-07 resource policy / malformed inputs** | **High** for DoS and fee economics, potentially critical if node accepts underpriced expensive signature work | **Low**: source cost equations are not comparable benchmark data; no reproduced sustained 10-BPS result | Before public operating profile/fee promise or new transaction-shape expansion | Existing class-aware mass and bounded failure tests |
| **RQ-08/RQ-14 alternative script/ZK authority** | **Critical** if a weak inherited verifier/class is eligible to spend B funds | **High** primary-source evidence old Kaspa RISC Zero native-STARK verifier is unsafe; **not evidence of actual Qaspa B bypass** | Strict B creation/spend *negative* tests before claim; no need to enable any new VM | Core #33 and selected Sync #29 parity as already scoped |

**Severity ≠ probability ≠ blocking status.** A *Critical prior to public root freeze* is not an order to stop independent current Rust tests; an actual user-visible false payment state needs a focused regression **on that operation path**, not a chain-wide new R&D gate. A hypothesis becomes an implementation defect only after exact caller/reachable-state confirmation.

## 2. The new concrete finding: Wallet can infer the wrong payment was accepted

**Current code:** [`Wallet #37 payment_keys.rs`](https://github.com/qaspa-org/qaspa/blob/c3b1954fd7380b37d1a2d81fa8c49b83a5295690/wallet/core/src/storage/payment_keys.rs), `PaymentKeyInventory::reconcile`. Its acceptance predicate is:

```
accepted = !evidence.any_input_unspent
           && (!op.restored ||
               evidence.own_output_present ||
               evidence.spent_by_later_operation)
```

`NodeEvidence` is defined with `any_input_unspent`, `own_output_present`, `spent_by_later_operation`, `in_mempool`, all `bool`, plus `Default` (all false). For an **ordinary non-restored** operation, `!any_input_unspent` **alone** can set `OperationState::Accepted`, irrespective of whether its own txID was ever selected-chain accepted. The in-source Wallet test deliberately checks the `e(false,false,false)` transition to Accepted, so this is not an accidental paraphrase of the source.

**Counterexample with a valid one-input shape:**
1. Wallet A reserves UTXO `U`, constructs and durably stores full signed payment `TxA = U → recipient Alice`, and marks possible submission. The application has not proven `TxA` was accepted by the selected virtual chain.
2. An independently running wallet clone, external signer or a key holder with the same UTXO makes **conflicting** valid `TxB = U → recipient Bob`. The network accepts **TxB**, not TxA.
3. The node's **current UTXO** reports U no longer unspent. TxA's output is absent, but `NodeEvidence` is `{any_input_unspent:false, own_output_present:false, spent_by_later_operation:false, in_mempool:false}`.
4. Because `op.restored == false`, source `reconcile` marks **TxA `Accepted`**, whereas the selected-chain accepted transaction ID is TxB. Neither one-active-profile writer nor a valid ML-DSA signature proves that no external clone/alternate transaction exists. The node can accept only one conflicting spend; *input disappearance* does **not** identify which one.
5. A different false positive is possible if an erroneous RPC failure path supplies `NodeEvidence::default()`: all false is indistinguishable from “inputs absent and no output observed”. **This is a caller-path risk**, not proof that current code actually passes defaults on errors.

**Executed PoC:** [standalone Wallet acceptance counterexample](fixtures/wallet_acceptance_counterexample.py), Python 3 standard library; `python3 docs/product/research/fixtures/wallet_acceptance_counterexample.py` prints `PASS` because it demonstrates *the old predicate gives an incorrect answer*, not because the payment implementation passed. Tested locally in research runtime. **It models the exact source Boolean expression but does not compile/run Qaspa Rust, produce two real conflicting transactions, assert actual RPC coverage or prove client reachability.** This is a source-semantic, falsifiable finding, not a confirmed on-chain exploit.

**Necessary distinction:** an actually accepted TxA can have **no currently unspent TxA outputs** because they were later spent. Therefore requiring only `own_output_present=true` is not a sufficient general fix either; selected-chain acceptance of **the exact TxA ID** or an equally authoritative accepted history/descendant proof is needed for a truthful acceptance verdict. A chain reorg can later remove that acceptance; `Accepted` itself is not “final and irreversible”.

**Minimally scoped correction options to review (none selected by this document):**

| Design | Benefits | Difficult cases |
|---|---|---|
| **Exact selected-chain accepted txID + trusted completeness** | Clear semantic proof, avoids TxA/TxB confusion | Need source view/cursor and reorg update; pruned history can be unavailable |
| **Positive proof by own output or own confirmed descendant, with unknown fallback** | May reuse existing W `NodeEvidence` fields | Original output can be subsequently spent by unrelated party, producing false unknown; proves only what is visible |
| **Two-stage status: input conflict/unknown vs exact accepted**, then stronger proof to upgrade | Honest UI under partial source and failed RPC, uses existing operation state handling | Small explicit status/receipt change, must preserve same-byte pending retries |
| **Quorum/multiple independent RPCs** | Could reduce a dishonest endpoint threat | Not an intrinsic proof; availability/consistency and new infrastructure cost; **not required in B** |

**Smallest next Rust/real-node test in W's *existing* P1-05/H4 fixtures:** sign A through C signer, create distinct signed B spending the same funded outpoint, have node accept B, then supply actual accepted-transaction IDs and UTXO view to Wallet A. Assert **A is never `Accepted`**; it remains `Unknown/conflicted` until the exact original TxA acceptance is established or operation lifecycle is resolved safely. Also test: A accepted then all its outputs spent; A initially accepted then removed by reorg; selected parent switch; invalid or incomplete/pruned source (must not become verified zero/accepted); restored and non-restored operation; unknown send reply with exact-byte retry. Record node identity, TxA/TxB IDs, accepted/removed chain context, outpoints, exact source SHA and test counts.

**Source reuse:** Services #35 already consumes `getVirtualSelectedParentChainFromBlock` with `includeAcceptedTransactionIds=true` and applies accepted txID effects in `services/indexer/VirtualChainProcessor.py`. That shows the conceptual distinction is represented by an existing node/API capability; it **does not imply** that Services' SQL/indexer is a cryptographic authority for Wallet or that arbitrarily pruned sources can provide complete old proof. W should use an actual trusted node/source view and preserve unknown when coverage is inadequate. **No new payment gateway or distributed consensus oracle is justified by the finding alone.**

**Priority:** high for the **P1-05/H4 status evidence**; not a retrospective failure claim against already executed W1 storage/backup tests and not a reason to restart Core #33 signing.

## 3. Companion concern: signed operation must match exact user-approved bytes

The same Wallet source's `PaymentKeyInventory::attach_signed` receives `inputs`, `change`, `fee` and an opaque `transaction`. Its local checks reject already reserved inputs, a different change-key **metadata** commitment, sweep input-sum mismatch, wrong operation state, and `fee > op.max_fee`. It does **not itself** compare `transaction.outputs` to `op.destination`/`op.amount`, validate the actual tx prevouts versus `inputs`, or recompute actual transaction fee/mass. That does **not** prove a vulnerability: `attach_signed` may be an internal state transition invoked only *after* C `PqPaymentSigner` has produced/validated an immutable reviewed transaction. Current P1-05 is still an incremental draft; this may be a deliberate caller contract.

**RQ-17, conditional high-impact review question:** *Where exactly is the user-confirmed intent compared to the actual serialized, C-signed transaction before `attach_signed` and before durable broadcast?* If no caller does it, a valid signature on an **unapproved but syntactically valid** recipient/amount transaction could be stored as if it fulfilled the confirmed operation. Do not build a second signing or fee-verification engine in W; enforce one **final C signer/preflight → W revision/intent check** and document whether that check is before/inside the durable record transition.

**Concrete negative tests for the actual caller:** change recipient commitment, amount, output order, change amount/commitment, input outpoint and amount, fee, total/sweep flag or chain profile **after user confirmation but before signed result attaches**; expect refusal, re-confirmation or a new operation, *never* silent accepted storage/broadcast. Test malformed `ReservedInput` amount overflow and unsupported 7-input shape at the existing checked builder/fee boundary. Do **not** present this source-only audit as a reproduced security exploit or as failure of Core's actual signer.

## 4. MuHash: proof-assumption failure ≠ a forged accepted header opening

**Actual code, not media analogy:** Qaspa `crypto/muhash/src/u3072.rs` uses a 3072-bit integer multiplicative group with `PRIME_DIFF=1103717`, i.e. the modulus `2^3072 − 1103717`. This is **not elliptic-curve MuHash**. A node's imported pruning-point state is finalized and compared with `Header.utxo_commitment`; peer-provided records do not authenticate the accepted header by themselves.

The original Bellare–Micciancio [MuHash collision-resistance construction](https://cseweb.ucsd.edu/~mihir/papers/inchash.pdf) relies on **discrete-log hardness in a finite group plus randomization/hash-to-group assumptions**. Large-scale quantum Shor algorithms remove that basis for **post-quantum assurance**. However, neither the theorem's assumption failure nor an arbitrary group-DLP solution by itself supplies a valid alternative current UTXO set that opens a particular *already published* 256-bit header hash. A full attack must explain the fixed-target/header-trust game, canonical record construction, valid outpoints/values, enough controlled candidate records, and import validation. This gap remains **the lowest-confidence, highest-impact cryptographic unknown**; don't label it a demonstrated theft exploit, but don't claim the whole L1 PQ secure because signatures changed.

Different adversary games to explicitly review:
- Full validated history vs **pruned import** from a peer after anchoring an accepted header.
- Fixed honest header commitment vs an adversary free to choose two state sets before header publication.
- A specific root vs many candidate historical roots (multi-target quantum speedups).
- Algebraic product collision vs final BLAKE2b-256 digest second-preimage and membership validity.
- A consensus implementation that *correctly derives* a root under selected-parent net UTXO deltas vs one that can reorg/restore/IBD with a corrupted durable journal.

**Meaningful falsifier:** have an independent crypto reviewer either give a rigorous valid-UTXO fixed-root security reduction **under explicitly PQ assumptions**, or identify a concrete adversarial second opening for accepted Qaspa header semantics. Without either, record risk and choose a truthful narrower claim or a separately approved, reviewed state-root replacement *before public full-PQ-state claims*. Neither route changes present W2 or S logic.

## 5. Hash queue: what was actually tested, and what remains unverified

**Source:** [Ori Newman's 6 December proposal](https://gist.github.com/someone235/cdaec4cd48a3447621f0e70f77769bd0), not merged/independently audited. Rule: append `+x` on creation; append `−x` on spend and process at most the six oldest entries; drop spent/negative entries, rotate still-live positives. Root binds `(head chain hash, queue length, tail chain hash)`; proposed queue size `≤2N+2` for N live records. At BlockDAG selected parent, apply net removals then net additions in canonical outpoint order. Different histories with the same resulting set may **legitimately produce different roots**.

Reproduced prior Qaspa [100,000-operation toy model](fixtures/hash_queue_model.py) **by actually executing the stored Python source**, output: 55,126 creates, 44,874 spends, final N=10,252, queue=13,506, 101 full checkpoints, maximum observed bound ratio 0.697531, 1,223,959 SHA-384 link calls **including full verification rehashes**, not incremental production cost. Checks passed. No real node/RocksDB/PoW was exercised.

**New independent bounded adversarial fixture:** [`hash_queue_adversarial_checks.py`](fixtures/hash_queue_adversarial_checks.py) using symbolic queue events with independent last-sign live-set reconstruction, exhaustive finite-depth exploration and 4 named create/spend/drain schedules:
- **Depth 14:** 119,323 unique reachable states and 258,533 transitions (under a unique sequential outpoint/create and spend-any-live model), maximum observed queue/bound ratio 0.611111, no reconstructed-set or bound mismatch. An exhaustive **14-step model** is **NOT** a proof for unbounded histories, full Kaspa BlockDAG or real UTXO encoding.
- **5 cycles × 2,500 steps per spending policy, plus full drain:** newest spends max ratio **0.760870**, oldest **0.842995**, alternating **0.792793**, deterministic random **0.839286**; all ended zero live, zero queued, with no symbolic state/bound violation.
- **Newest-first snapshot toy:** 27 queued events in **7 bounded batches**, verify each linked suffix back toward head; changing the last event changed the expected authenticated tail and was rejected. This checks the in-memory link algorithm under an assumed trusted digest, **not** a malicious network proof or partial-ready implementation.
- **Still NOT executed:** real `selected-parent` / blue-red mergeset ordering, deep reorg with atomic virtual+pruning queue views, pruning-point history import, fault-injected RocksDB batch/journal, 1m-UTXO I/O, cryptographic fixed-root adversary, signature verification or credible 10 BPS benchmark.

**Why the proposition is not a free replacement:** one byte sign + 48-byte hash ≈49 bytes/event; max `2N+2` is ~98 MB bare events per million live coins per materialized queue, ~196 MB for **two** queues **before DB/index/rollback/UTXO bodies**. O(1) small number of per-spend *hash operations* does not imply O(1) DB I/O, arbitrary membership proof or full-snapshot import. Hash queue may win hot-path tests; a compressed canonical Merkle tree may win for same-set roots, proof API and simpler import/rollback; Utreexo adds witnesses and a prover network. **No algorithm is selected.**

**Comparison plan capable of changing the decision:** same 10k/100k/1m canonical accepted-set oracle and source SHAs; deterministic random and adversarial youngest/oldest spends, reward bursts and 1/2/6-input payments; two independently implemented roots; selected-parent switching and blue/red mergesets; crash cuts after event/queue/UTXO/head/tail/journal writes; corrupted/truncated snapshot, duplicate records, incorrect root; actual wall CPU, hash calls, DB reads/writes, write amplification, RAM/disk/p99 and network snapshot bytes; external crypto review of 256-bit outer+384-bit inner composition. **Only selected output/root metadata should enter C/N**, not Wallet/S root internals.

## 6. FIPS 204, commitment width and false equivalences

Direct [FIPS 204](https://csrc.nist.gov/pubs/fips/204/final) defines ML-DSA-44/65/87; Qaspa C #33 intentionally uses **Pure ML-DSA-44 with full message and fixed application context**, not an arbitrary externally prehashed sighash. This is appropriate for a small protocol surface but not a certified end-to-end product claim.

**NIST's two different randomness needs:**
- **Key generation:** FIPS 204 §3.6.1 uses a fresh 256-bit `ξ` seed from an approved RBG. For ML-DSA-44, should have ≥192-bit strength and shall have ≥128; if approved strength 128–191 the claimed category is reduced 2→1. A fallible Linux `getrandom`/OsRandom path is good software behavior but not an **independent certificate of an approved RBG, platform or module**. C/W must qualify the **public** entropy and assurance claims separately from disposable development keys.
- **Hedged signing `rnd`:** fresh randomness primarily improves resilience against fault/side-channel attacks; the standard distinguishes it from the keygen-seed strength requirement. Failing closed on OS randomness is a conservative Qaspa policy, but "signing randomized" alone does not prove keygen entropy or whole-wallet PQ security.

Qaspa **32-byte BLAKE2b public-key commitment** is separate from signature category. For one *already funded honest* 256-bit digest, an ideal fixed-target quantum search has scale ~2^128 oracle queries; attacker-chosen arbitrary two-key collisions have different asymptotic query bounds (~2^85); T target funds have multi-target effects. These *ideal hash query counts* are neither real attacks nor full cryptographic composition proofs. A 384-bit digest may increase arbitrary collision margins but changes output/fee/address and likely exceeds current 90-symbol Bech32m profile: with 10-character HRP `qaspa-dev1`, 49 data bytes (one version + 48-byte digest) require 79 five-bit symbols, plus separator/checksum = **96 characters**; current 33-byte data produce 70. Recalculate from actual codec before selecting a layout. No need to add a second suite or new address format to perform C's existing positive/negative tests.

**Known external verifier issue belongs to a *different* threat layer:** [RISC Zero GHSA-g6qg-9j8p-7j87](https://github.com/risc0/risc0/security/advisories/GHSA-g6qg-9j8p-7j87) showed underconstrained receipt/claim verification; Kaspa native STARK tag `0x21` remains old/unsound under its compatibility policy, unlike the updated Groth16 SDK. Generic BN254 Groth16 `0x20` is a separate classical, non-PQ proof. **No claim that Qaspa strict B money currently accepts those proofs** has been demonstrated; keep explicit rejected-money-class tests. A valid proof of a *different message* without signed input/output binding would not authorize a particular spend.

## 7. Minimum negative acceptance suite and explicit outcomes

| Case | Authoritative expectation | Existing owner / how to exercise |
|---|---|---|
| TxA prepared, conflicting TxB actually accepted with same UTXO | **TxA NOT Accepted**; its original signed bytes and consent retained, conflict/unknown correctly reported | **W P1-05/H4**, actual normal Core signer and selected-chain acceptance oracle; research PoC models this now |
| TxA accepted and all its outputs later spent | TxA remains historically accepted until a real reorg, not incorrectly Unknown because UTXOs vanished | W/N accepted-history test, S accepted index as independent comparison (not authority for signing) |
| TxA accepted then removed by selected-parent reorg | Distinguish accepted/unaccepted and keep exact signed input reservations/retry | W/N real 2-node DAG |
| RPC unavailable/stale/pruned or reports empty evidence | **Unknown/incomplete**, never accepted based on default `false` booleans | W/source adapter, S readiness/coverage |
| Signed transaction output/fee/prevout changed from confirmed `PaymentOperation` | Reject or reconfirm, never durable broadcast as same intent | W P1-05 + C preflight, user-consent review |
| Cryptographic keygen RNG reports failure | No new live key/claim/backup; avoid classical fallback | C PaymentKey and W W2 negative tests |
| PQ output script/version/class unsupported or legacy sig path | Reject in strict B consensus create/spend/reward, not merely mempool | C #33 + Sync #29 source intake |
| Pruning snapshot event chunk altered or truncated | Reject/incomplete; never publish verified state, recover from trusted source | N P2-08 after future state-root selection or current MuHash importer |
| Old backup restores keys issued after backup | Preserve watch/spend authority; retire uncertain fresh keys; never expose uncovered destination | W H2/H4, existing W0 |
| 1,024-key inventory filled | New allocation fails honestly while all potentially funded old keys remain | W RQ15/R22 public wallet lifetime study; no H2 stop |

**Resource sanity:** keep real wire bytes, CPU verify/invalid-signature cost, three mass dimensions, mempool policy and node fanout distinct. Source formula alone is not 10 BPS/TPS proof. Underpriced malformed ML-DSA signature verification must be measured before claiming a release operating envelope. Do not enable arbitrary KIP-25 script budgets as a surrogate for a measured B-specific verifier.

## 8. Exact handoff and what does *not* change

**Recommended immediate action for Wallet #37:** a *targeted* review comment plus a reproducible native Rust negative test request for the non-restored TxA/TxB conflict and a check of final signed transaction vs confirmed intent. This is already within **P1-05/H4**, not a new package. Do not declare W1/H2 storage/backup failing due to this separate source state-machine concern. The mitigation should reuse one C signer/preflight and an actual trusted selected-chain acceptance witness, with honest Unknown when no complete evidence is available.

**C #33 / Sync #29:** maintain one canonical strict money output, witness and Chain ID source, do not import Kaspa hash-queue/Schnorr/ZK/covenants automatically. RQ01 only changes public state-root security/Genesis when *actually selected*. Public cryptographic claims must distinguish ML-DSA algorithm, entropy profile, 32-byte commitment and snapshot assurance.

**N #34:** independent accepted-chain/reorg/IBD oracles are reusable; no speculative queue root in Stratum, no change to H3 covered-wallet payout requirement. Hash-queue adversarial models are research **input**, not mining/consensus E2E PASS.

**S #35:** maintain accepted transaction identity, outpoint, exact sompi, partial history status and reorg behavior; no new SQL root store. Its accepted-transaction index demonstrates a *possible evidence source*, not an alternative Wallet signer/authority.

**Wallet backup RQ13/15:** retain the current pre-verified independent-key inventory. A 1,024-key capacity or older backup limit is an honest **pre-public lifetime/availability** question, not an instruction to delete old keys or add an HD hierarchy now.

**How to reopen the verdict:** attach the exact SHA and native failing/passing fixture, selected-chain oracle source, real test counts, independent reviewer feedback and actual recovered state. **Until then**: source-level conditional risk and research PoCs, not a proven shipped exploit, crypto audit, selected consensus algorithm, PR-merge verdict or public release authorization.

## 9. Primary references and inspection discipline

- [Qaspa Wallet #37, `PaymentKeyInventory::reconcile` and `NodeEvidence`](https://github.com/qaspa-org/qaspa/blob/c3b1954fd7380b37d1a2d81fa8c49b83a5295690/wallet/core/src/storage/payment_keys.rs) — source-specific inference and exact test assertions.
- [Qaspa Services selected-chain accepted transaction IDs](https://github.com/qaspa-org/qaspa/blob/5eb8999d422c6b5a84da763d083c804cf539f527/services/indexer/VirtualChainProcessor.py) — `includeAcceptedTransactionIds=true`; distinct from current UTXO set.
- [Qaspa Core v1 PQ payment format](https://github.com/qaspa-org/qaspa/blob/c9c155521c61a8ee327cd72386feaf91de7f6ec6/docs/protocol/PQ_PAYMENT_V1.md) and [C `PaymentKey` implementation](https://github.com/qaspa-org/qaspa/blob/c9c155521c61a8ee327cd72386feaf91de7f6ec6/crypto/mldsa/src/payment.rs).
- [Ori Newman, 6 Dec hash-queue proposal](https://gist.github.com/someone235/cdaec4cd48a3447621f0e70f77769bd0), [Kaspa upstream `MuHash`](https://github.com/kaspanet/rusty-kaspa/blob/68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1/crypto/muhash/src/lib.rs), [Bellare–Micciancio original construction](https://cseweb.ucsd.edu/~mihir/papers/inchash.pdf).
- [NIST FIPS 204](https://csrc.nist.gov/pubs/fips/204/final), [NIST June 2026 seed FAQ](https://csrc.nist.gov/Projects/post-quantum-cryptography/faqs), [RISC Zero critical 11 Nov advisory](https://github.com/risc0/risc0/security/advisories/GHSA-g6qg-9j8p-7j87) and [Kaspa GHSA response #1176](https://github.com/kaspanet/rusty-kaspa/pull/1176).
- The executable PoC sources in this directory use **Python standard library only**, fixed small fixtures and no production keys. They must be labeled `RESEARCH/PASS` only for their own assertions. Never relabel as Rust native E2E, independent crypto proof, formal verification or product PASS.

**Research-only outcome:** one new, directly falsifiable Wallet acceptance-inference counterexample and one conditional signed-intent caller-check question; independently rerun queue bookkeeping and bounded adversarial schedules, with explicit non-applicability to real consensus/cryptographic security. All existing public-safety questions remain documented without adding artificial workstream/CI blocks.

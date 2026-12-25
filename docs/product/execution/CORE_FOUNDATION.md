# C — MVP Foundation and Common Payment Contract

**Owner:** product owner / C; also responsible for N and integration, with separate [N scope](MINING_NETWORK.md). **Branch:** mvp/core, initially based on sync/rusty-kaspa-integration. **Stage:** B, native Linux x86_64 controlled qualification. **Current state:** execution brief and source intake; production changes and exact H1 contract are not delivered by this document.

Read [execution start](README.md), [Phase 0](../phases/PHASE_0_PROTOCOL_FREEZE.md), [P1-01–P1-03](../phases/PHASE_1_PQ_WALLET.md), [protocol boundaries](../details/PROTOCOL_BOUNDARIES.md), [decisions](../DECISION_REGISTER.md) and the repository [agent instructions](../../../AGENTS.md). The byte-level authority is [PQ_PAYMENT_V1.md](../../protocol/PQ_PAYMENT_V1.md) with its [common corpus](../../../testing/fixtures/README.md). The implementation candidate and qualification limits are recorded there; this brief does not allocate competing constants.

**7 December 2026 architecture intake, non-blocking:** [RQ-01–14 severity, owner, component impact and actual decision times](../research/MVP_DECISION_IMPACT_AND_HANDOFFS_2026-12-07.md), with [Kaspa alternative designs](../research/KASPA_PQ_ARCHITECTURE_COMPARISON_2026-12-07.md) and [deeper security comparisons](../research/KASPA_PQ_DEEP_TRADEOFFS_2026-12-07.md). Core continues its narrow current `pq-devnet-1` payment/consensus/vector work; **do not** make an unselected UTXO accumulator, new signature suite or wallet key KDF a prerequisite to #33. The public full-PQ state claim/Genesis and public backup format have separate later owner/reviewer decisions. Keep the already implemented B contract the only source of bytes passed to W/N/S.

## Owner-approved payload increment — 13 December 2026

The owner selected signed native application payload before the public B
contract is frozen, together with archival retention in the
[MVP launch policy](../QASPA_MVP.md#project-operated-history-retention--owner-direction-13-december-2026).
This increment uses existing D04/D06/D13/D19, P0-08/10/12–14 and P1-01–03;
token engines, new script classes, storage protocols and public deployment are
outside it. Payload uses existing native SDK generator/signer and RPC surfaces;
the PQ CLI retains its empty-payload interface. New CLI input and persistent
payment-intent schema changes are outside this increment. The original
foundation assignment below is retained for provenance.

**Bounded plan:**

1. Remove only the ordinary-PQ empty-payload restrictions. Keep native/zero-gas,
   compact monetary outputs, witness, input/output and authoritative-prevout rules.
2. Retain the existing signing-v1 length-and-bytes encoding and empty corpus;
   check length conversion and charge actual bytes through existing transaction
   compute/transient/storage budgets and wallet fee selection. No independent
   unlimited-data route or arbitrary new byte cap is introduced.
3. Advertise admission contract revision 2 through existing P2P/RPC identity
   fields and the persistent node-directory marker. Reject old empty-only
   peers/endpoints and incompatible directories; retain Chain ID, genesis,
   signing domain/context, keys, addresses and old valid transaction bytes.
4. Qualify real signatures and payload mutation, size/fee boundaries and wallet
   generation, then real three-node RPC/P2P relay, PoW inclusion, accepted effects
   and persisted archive reopen. Re-run the unchanged empty-payload corpus.
5. Review the exact source, publish actual test results and keep old receipts
   attributed to their original source. A later operational pilot upgrade needs
   matching node/client binaries and a separately qualified retained-data
   upgrade/import; replacing binaries alone does not authorize marker rewriting.
   This increment does not deploy, reset or silently upgrade the running pilot.

Estimated changed implementation/tests: 300–550 LOC; documentation: 100–180 LOC.
Complexity 5/10, expected maintainability/reliability 8/10, implementation
confidence 8/10; these are planning judgments, not cryptographic assurance or
test evidence. Existing launch gates still require actual archive coverage,
independent copies and recovery; a short payload test does not close G7–G9.

## 1. Observable result and bounded first PR

Deliver one agreed compact PQ payment/change/reward contract and real implementations of its output/address conversion, verifier, signer and resource/relay primitives. Consumers receive settled definitions and small callable operations in existing modules. The first later A must work over the actual released B contract without changing node consensus or relay behavior.

Map this work to P0-01–P0-14 and P1-01–P1-03. Necessary identity/consensus/RPC adapters can be part of the same bounded patch when they are required to demonstrate those primitives. The owner still owns the remaining P2 work; ownership does not mean all of P2 must be finished inside this PR.

Core is independently mergeable only when its actual supported paths build and its own real acceptance passes. Use disposable test key material through the actual signer, verifier and node boundaries. Do not depend on an unfinished storage implementation to compile, introduce a fake signer, bypass normal validation, or enable an incomplete path merely to claim independent completion.

**Outside this first PR's completion claim:** full wallet storage/send/restore, H3 covered reward funding before W/H2 exists, H4/H5 product E2E, physical ASIC qualification, all network/reorg/pruning cases, public deployment and P0-15's final release freeze. Those requirements remain assigned, not waived.

### First assignment and its stopping point

Assign **P0-01/P0-02 intake first**, rather than an unbounded instruction to implement all of core. The implementer reads the selected source and returns one short source/rule/consumer map in the existing PR or planned normative document:

1. Record the actual parent/foundation refs, applicable instructions and relevant source changes since this card's snapshot. For each consumed #18/#20 change, identify its current implementation or the exact remaining difference; do not redo the synchronization inventory.
2. Name the initial profile, ordinary payment/change/reward paths, inherited monetary classes requiring disposition, and declared native client surface. Separate supported B behavior from inherited code that is only retained for other profiles/tests.
3. Map each new rule to the actual caller listed in section 5, its responsible C/N/W/S producer and its required assertion. An unchanged caller can be recorded as unchanged with the reason; the map is not a demand to edit every file.
4. List the specific still-open fields from section 3, the next closure action and the first consumer they block. Send W the independent storage assignment and S the independent service assignment immediately; neither waits for this list to become empty.

**Intake is done** when a reviewer can trace every declared monetary path to a rule owner and validation location, identify relevant inherited fixes, and name the next concrete decision without choosing protocol bytes implicitly. This is H0/P0-02 evidence, not H1 freeze or production completion. The next assignment closes the coupled identity/crypto/key/output fields and tests their actual APIs; it is a bounded follow-on within the same P0 packages.

## 2. Rechecked source seams on the selected #29 revision

The code snapshot is f9e14aa70fd548a9c395a0ebe8804e12ce4c8e4b. Recheck changed files when the parent advances.

| Source | Observed boundary | Required consequence |
|---|---|---|
| Cargo.toml and crypto/mldsa/Cargo.toml | Workspace ML-DSA requirement is 0.1.0-rc.2 | Qualify the planned dependency/API candidate and actual lockfile; an accepted candidate is not already integrated |
| crypto/mldsa/src/keypair.rs | Key generation exports expanded signing-key material; existing public/secret structures and copies remain | C/W must define the exact new persisted material and reconstruction path before W writes it; never recover a seed by truncating expanded material |
| crypto/mldsa/src/sign.rs | Public wrapper takes message and secret key; the required final chain/context/randomness contract is not exposed as the B API | Resolve the real signing mode and failure behavior once in C; W must not independently wrap a different mode |
| crypto/addresses/src/lib.rs | Existing PubKeyMLDSA version expects 1,312 public-key bytes | A compact key commitment is a new qualified contract, not a prefix rename |
| crypto/txscript/src/standard.rs | Existing ML-DSA output embeds the full public key | Add one shared compact builder/extractor/class and its validation policy for payment/change/reward |
| wallet/core/src/tx/generator/signer.rs | Ordinary signing calls sign_with_multiple_v2 and uses classical keys | Existing master/delegation support is not an ordinary B payment signer |
| wallet/core/src/tx/mass.rs | Signature estimate uses 1 + 64 + 1 | Replace relevant assumptions with class-aware actual supported PQ witness/shape accounting |
| Selected #29 RPC, wallet dependencies and resource/relay changes | Synchronization modifies the consumed foundation | Preserve its intended behavior and reconcile consumers against its actual APIs; do not redo the selected upstream implementation |

These source observations establish work to do, not a runtime failure reproduction or complete audit. Root manifests/lockfiles stay under the integration owner. Relevant #20 secret-handling/generator/service work is adopted or adapted once after checking what #29 already contains.

## 3. Inputs to settle and hand to consumers

| Contract slice | Producer / existing task | Exact information needed | Who waits for this slice |
|---|---|---|---|
| Qualification identity | C/N; P0-02/03, P2-01/02 | Chain identity construction, network/profile interpretation, genesis binding without circularity, signed replay domain and trusted configuration | Signer, wallet records, N setup and service identity checks |
| Cryptographic key material | C with W review; P0-05/11 | Suite/dependency/features, material kind/version/length, import/reconstruction API, public-key/commitment verification, supported legacy-material disposition, errors | W typed record/export/import; real key lookup integration |
| Destination and monetary eligibility | C; P0-04/06/07/09 | Exact commitment construction, output/address/version/opcode bytes, canonical parsing, all supported/unsupported monetary paths | W destinations, N rewards, S address/script adapters |
| Signing and transaction identity | C; P0-08/12 | Exact message/preimage/context/mode, witness layout, supported sighash, authoritative prevouts, txID versus full hash, finalization/mutation rules | W send/retry and all transaction consumers |
| Resource/preflight contract | C/N; P0-10, P1-03 | Supported transaction shapes, exact size model, class-aware work accounting, fee/dust/preflight behavior, failures; identify provisional measured values | W confirmation/building, N relay/mining and service representation |
| Public observation contract | C/N with S/W review; P0-12 | Required node/RPC identity and capability fields, integer units/ranges/serialization, IDs/outpoints, acceptance/maturity and view authority | S adapters; W scanning/status; N fixture ledger |
| Common vectors | C; P0-13/14 | Schema and revision, public examples and disposable test-key provenance, exact expected bytes/results for settled sections | All language consumers; no locally invented expected balances or encodings |

The initial platform is selected in the execution start; it need not block W's native persistence work. Exact key material and address bytes remain open until C completes the appropriate decision. P0-15's empirical release values and production genesis parameters are later evidence, not values to invent before writing the measuring code.

The accepted investigation direction remains the existing plan: compact commitment, conditional ML-DSA-44 and the stable API candidate described in P0, B first with later invoices. Close the coupled commitment/address/security argument explicitly; preserve the distinction between a fixed honest destination, chosen collisions, multiple targets, seed strength and signature claims. Do not silently change a security target, suite or released-format compatibility promise.

### How to close the open fields

Use one decision section in the planned normative document, with candidate, evidence, chosen value or exact unresolved point, and affected consumers. The following closes existing tasks; it does not introduce another approval workflow or specification.

| Existing decision | Next concrete action | Evidence before dependent implementation |
|---|---|---|
| P0-03 identity and profile | Trace genesis/network inputs and the signed replay domain; remove any circular construction dependency | Reproducible construction example, different-profile example and exact trusted input mapping for N/W/S |
| P0-05/P0-11 library and key material | Evaluate the already preferred API candidate; compile a small actual key-generation/import/reconstruction/sign/verify exercise on the declared host/features | Exact dependency/lock/features, material tuple and API/error/secret-ownership record; recovered public key and authorization must match the original |
| P0-06/P0-07/P0-09 commitment, output and address | Resolve these together against the selected opcode/version map and declared security claim | Exact construction and encoding, supported lengths, canonical valid/reject vectors, consumer agreement; no private wallet/service variant |
| P0-08 signing and modes | Reconcile the current sighash/hash fields and selected consumers; begin from the existing narrow ordinary-B ALL proposal | Exact verifier-accepted versus wallet-produced mode sets, field-binding/omission table, context/preimage/witness and mutation vectors; inherited modes are not accepted accidentally |
| P0-10 resource model | Derive size/accounting from the settled representation, then implement the means to measure actual verification/admission cost | Exact formula and candidate shape table; measured release constants remain visibly pending until P0-15 |
| P0-12 public/native API | Trace the existing native client and RPC consumers and classify any additional surface as included or deferred | Required identity/amount/ID/prevout/capability fields and errors; no new WASM/offline/hardware-wallet product promise merely because a crate exposes bindings |

A successful library round trip establishes that API exercise, not the whole security claim or monetary contract. If the preferred candidate cannot satisfy an accepted requirement, return the concrete incompatibility and smallest alternative with its effect on callers. Routine module placement, fixture organization and implementation choices remain with C; a materially changed security/product claim follows the existing owner decision boundary. Unaffected work continues.

**Ordinary key authority must be explicit.** Existing master/delegation accounts are not an alternate signer for ordinary B UTXOs. The C→W contract distinguishes payment-key material, account association and storage encryption/backup authority. Fresh independently generated payment keys are not implied recoverable from a master mnemonic; W's covered inventory supplies that guarantee. Do not add a new key hierarchy or derivation scheme here. C supplies canonical reconstruction and authorization checks; W owns persistence, coverage and the real key-lookup adapter.

For the callable boundary, record semantic inputs, result and failures before editing consumers. Use existing function shapes when possible: destination decode/build consumes bounded text plus expected profile; signing consumes the confirmed immutable transaction, selected input, required populated entries and an owned validated key; final assessment returns exact bytes/identities and applicable resource/fee results. Signing never broadcasts. Missing keys, unsupported modes, inconsistent prevouts, randomness failure or invalid final shape return an explicit failure before W can treat the transaction as successfully prepared or submit it. API names in this paragraph are not new required Rust abstractions.

## 4. Ordered implementation slices

### Baseline and contract preparation — P0-01–P0-12

1. Record actual sync/master/neighboring refs and their trees. Verify the accepted product-plan updates and AGENTS.md already carried by the initial mvp/core commit 58323105566f9f0d5ffd53353d35e126438e88a3; reconcile only subsequent relevant differences. Inspect the selected opcode/version map, transaction/resource model, wallet serialization, RPC/P2P shapes and reward consumers.
2. Map each relevant #18/#20 change as already integrated, adopted here, deferred or irrelevant. Keep the existing ledger; do not create a second upstream inventory. Selected synchronization bugs remain with #29's owner.
3. State B's exact supported monetary claim and initial qualification profile. Enumerate every creation, spend and reward path, including legacy/classical/delegation/unknown-version paths, before defining strict-PQ eligibility.
4. Resolve identity construction and the crypto API/key-material boundary together with their consumers. The ordinary pure ML-DSA/context/randomness choice must be checked against the actual library API and import representation. Distinguish implementation support from independent assurance.
5. Close the coupled commitment/output/address decision against the actual opcode map. Record supported types and failure behavior, and separate fixed deterministic fields from values requiring later measurement.
6. Define the smallest callable boundaries in existing code: destination construction/extraction, public-key reconstruction/verification, finalized transaction signing, resource/preflight calculation and authoritative public observation. Use existing methods where they fit; no generic provider/crypto framework is required.
7. Give W its settled key-record/reconstruction contract as soon as those prerequisites are met; give S the settled public fields and N the destination/profile contract. Other open sections do not require restarting this accepted slice. P0-14 later reconciles the complete H1 handoff.

### Canonical examples — P0-13/14

1. Create the planned normative document, fixture JSON, small schema and README at their existing planned paths. No frozen vector may contain placeholder bytes.
2. Include network/chain mismatches, canonical/unsupported address/output classes, key reconstruction/commitment checks, signing/preimage/witness cases and supported resource shapes. Keep generated byte blobs distinct from handwritten LOC estimates.
3. Mark test-only secret material conspicuously and keep all real seeds/funds out of fixtures, logs and reports. Signature tests execute the real implementation; randomized production signing is not replaced by an unreviewed deterministic mode for convenience.
4. Have W/N/S check the fields they actually consume. Record unresolved assurance or measured-value limits without marking them approved. Publish one revision and its digest in the existing PR/receipt.

### Shared output and validation — P1-01

1. Implement the compact class and canonical builder/extractor/codec in the existing address and script modules.
2. Apply the allowed-type/version policy at all relevant consensus creation, spending and reward boundaries. A relay-only restriction cannot establish strict-PQ consensus eligibility.
3. Bind commitment, reconstructed public key, suite, chain and witness validation to the same contract. Cover ordinary payment, change and reward outputs with the same implementation.
4. Verify positive and rejected corpus cases through actual VM/consensus callers. Preserve required legacy behavior outside the declared new profile; never leave an undeclared weaker monetary route inside it.
5. Deliver the output builder and public examples to N immediately. This does not wait for full wallet storage or UI.

### Ordinary signer and resources — P1-02/03

1. Resolve owned inputs against the agreed typed-key lookup. Recompute public authorization/commitment and use authoritative populated prevouts; a remote endpoint or displayed address does not establish ownership.
2. Build the agreed chain/context-bound preimage, sign through the selected fallible API and locally verify the finalized result. Randomness or import failure stops the operation before broadcast; no classical fallback.
3. Freeze the transaction fields used for signing and derive the declared IDs/hashes from the corresponding finalized data. A later payment/fee/input/output mutation invalidates confirmation/signing and relevant cached calculations.
4. Calculate actual supported PQ witness sizes, resource work, fee and dust rules across wallet/node/relay. Make generator edits once under the shared-file arrangement. Do not silently split a payment into unsupported extra transactions.
5. Exercise normal admission/relay with valid candidate shapes and meaningful size/resource boundaries. Measure on the declared baseline and keep provisional calibration separate from final production limits.
6. Hand W a real finalized signed fixture and explicit method/error/resource contract. Disposable keys allow core testing now; the product wallet integration later uses W's actual typed lookup and durable operation.

### Node consumers and handoff

1. Follow necessary identity/profile, RPC model and output-builder changes through their actual callers/transports and generated bindings. Keep semantic values under C/N and DB/UI projection under S.
2. Demonstrate the bounded core path using real code and disposable keys. Do not call it H3 when W/H2's covered payout is absent.
3. Record source/contract/corpus revisions, commands, actual outcomes and remaining joins. W can close H2; N can then produce H3; C/W/N close H4, followed by S's live H5 checks.
4. Apply the existing change-impact map when a settled field changes. List affected consumers and rerun only checks whose inputs or guarantees changed.

## 5. Source ownership and exclusions

C owns crypto/mldsa, crypto/addresses, crypto/txscript, signing hashes and relevant validation adapters, the signer/mass adapters and normative corpus. N owns identity/genesis/reward implementation under the separate brief. W owns wallet storage and operation persistence; S owns its DB and projections. The owner coordinates shared Cargo files, generated-source changes and CI.

### Concrete caller map to inspect and update where required

Paths and named entry points below were checked at the selected #29 source. Use them to place existing responsibilities; do not introduce a generic validation-policy layer.

| Existing surface | Rule/consumer responsibility | Assertion that prevents an incomplete integration |
|---|---|---|
| crypto/addresses/src/lib.rs; crypto/txscript/src/standard.rs, script_class.rs and opcodes | Canonical destination/output, class recognition and the actual verifier | Builder/extractor/parser agree on the same bytes; constructor checks remain effective in release builds |
| consensus/src/processes/transaction_validator/tx_validation_in_isolation.rs — validate_tx_in_isolation | Structure and applicable context-free monetary type/version/value rules | Valid B output succeeds; an excluded monetary class fails in consensus, not only relay; preserve the explicit no-output genesis distinction |
| tx_validation_in_header_context.rs in that directory — validate_tx_in_header_context | Finality and any selected context-dependent rule | Evaluate the actual header/virtual context; do not move contextual eligibility into an unconditional cache or add speculative activation machinery |
| tx_validation_in_utxo_context.rs — validate_populated_transaction_and_get_fee / check_scripts | Populated script/amount authority, maturity, sums, resource commitment and authorization | Missing/conflicting inputs or wrong authorization cannot be made valid by a displayed address or prior txID |
| consensus/core/src/hashing/{sighash,tx}.rs; consensus/core/src/tx.rs | Message construction, identity/full-hash and cached finalization | Changed covered fields invalidate the relevant result; unchanged normal txID does not certify unchanged witness or resource use |
| consensus/src/pipeline/virtual_processor/{processor,utxo_validation}.rs; mining/src/manager.rs | Real mempool, template and accepted-block callers, population and revalidation lifetimes | Follow actual full/populate-only/SkipMassCheck/SkipScriptChecks routes and prove their prerequisites remain valid for PQ; preserve justified optimizations |
| mining/src/mempool/check_transaction_standard.rs — isolation/context checks | Class-aware normal admission, dust/fee and witness/resource bounds | Consensus-valid and relay-standard outcomes are checked separately on the intended B profile |
| consensus/src/processes/coinbase.rs; relevant node/RPC consumers | N uses the common output contract for actual reward construction; public fields reflect qualified node meaning | No reward-only output interpretation, duplicated signer or unexplained current-miner ownership shortcut |

The detailed [validation and reuse contract](../details/PROTOCOL_BOUNDARIES.md#4-validation-context-and-cache-boundaries) remains authoritative. Inspect ordinary submission, known mempool parents, template selection and accepted-block paths. Repair only a demonstrated invalid prerequisite; do not remove optimizations or add a PQ signature cache without a measured reason.

For wallet/core/src/tx/generator/generator.rs, record the source/API revision and writer transfer from C to W when the initial resource slice is handed off. Include pending.rs in that transfer only if C changes it; otherwise its operation work belongs to W. The signer.rs and tx/mass.rs primitives stay C-owned. A consumer can propose a minimal shared change; it must not independently edit the same file or duplicate the signer/mass calculation.

Excluded: first-A invoice lifecycle, on-chain KEM or other new privacy construction, fee-bump/RBF/on-chain abandon UX, a new VM/consensus framework, generic multi-suite registry, new storage/service platforms, pool/faucet implementation and public deployment. Exclusion does not remove B's compatibility, recovery or strict-PQ requirements.

## 6. Acceptance and remaining gates

| Boundary | Evidence required for this scope | Remains open elsewhere |
|---|---|---|
| H1 definitions | Exact settled fields, reviewed consumer mapping and matching corpus; unresolved measured/review fields visible | P0-15 and final release manifest |
| Compact output/codec | Same builder/extractor/class used by monetary callers; valid/reject vector results and exact chain/version behavior | Wallet covered inventory and complete mining qualification |
| Signer/verifier | Actual finalized multi-input supported-shape tests, wrong ownership/context rejection, fallible failure behavior and normal validation | Production wallet journal/restore and independent cryptographic review |
| Resource/relay | Real supported candidate admission, exact size accounting and reproducible calibration input/results | Final public limits and all N network/hardware cases |
| Independent core merge | Self-contained real implementation, applicable regression/build checks, required repository review/checks and working declared target | H2–H6 full product and public-release readiness |

### Focused assertions and evidence limits

These are slices of existing B03–B06/B07/B09/B11, not new acceptance IDs. Name the actual test/scenario in the handoff; keep the owning full B case open until all its required layers run.

| Boundary under change | Minimum focused assertion | Claim retained for the later join |
|---|---|---|
| Key material/API | Real generate → export representation → import/reconstruct → sign/verify, with identical recovered public authorization; unsupported material and entropy errors are explicit | W's durable encrypted backup, coverage and funded recovery |
| Output/address | One canonical round trip and agreed reject cases across included consumers, including release-mode constructor behavior | Live ordinary receive/change/reward flows |
| Signed data | Chosen modes bind exactly the declared fields/context; actual signature verification succeeds/fails accordingly | No requirement for hedged signing to emit identical signature bytes |
| Population and reuse | Current owned prevouts are required; altered bytes/entries/context invalidate only dependent cached facts, with fresh/reused decisions agreeing | Full N reorg/network qualification |
| Finalization and retry handoff | Final bytes, txID/full hash, inputs/outputs and resource result correspond to one finalized transaction; signer performs no network submission | W persists those exact original bytes and qualifies timeout/cancellation/retry |
| Resources/admission | Supported input/output shapes agree between wallet estimate, actual signed transaction and node; distinguish size meters, dust and applicable mass components | N's sustained measurements, actual mining/network evidence and P0-15 release constants |
| Output to N | Shared builder and applicable node reward checks accept the settled shape | H3 awaits W/H2 covered payout; H4 awaits actual wallet spend/restore |

### Verified test entry points

The manifests and entry points below were inspected at the selected source; none was executed by this planning change. Run from the repository root with the recorded toolchain, lockfile and prerequisites from the current CI, including protoc where required. Preserve the declared feature set; native Linux execution does not mean silently removing manifest-default SDK features, or claiming a separate WASM runtime qualified.

| Changed area | Available focused starting command | Scope of evidence |
|---|---|---|
| Key wrapper | cargo test -p kaspa-mldsa --lib | Actual wrapper tests; add the chosen import/context/RNG cases in this package |
| Address/script | cargo test -p kaspa-addresses --lib; cargo test -p kaspa-txscript --lib | Existing codec/VM regression; final B vectors still require their executable consumers |
| Hashing/transaction identity | cargo test -p kaspa-consensus-core --lib | Existing hash/type tests plus the changed field/mode/finalization cases |
| Integration compilation | cargo check -p kaspa-wallet-core -p kaspa-consensus -p kaspa-mining --tests | Caller/type compatibility; this is not a runtime money-path result |
| Real daemon integration | Existing kaspa-testing-integration package, especially daemon_integration_tests and rpc_tests | Select and record a real included scenario after inspecting its setup; inspect -- --list before using a filter and verify nonzero executed assertions |

The inherited crypto/txscript/tests/mldsa_transactions_e2e.rs is **harness intake, not B evidence**: tests are ignored by default, absent kaspad can print a skip and return success, one mixed-transaction case is a TODO, and the harness uses legacy direct-ML-DSA/devnet assumptions. Reuse only applicable setup and correct the chosen B scenario within existing test ownership. Required binaries, methods, fixtures or assertions being absent must not produce a qualified B PASS. Do not start an ignored process-spawning scenario before its isolated directories, peers, ports and actual profile are controlled.

For each selected test/filter record the actual executed count, failures and skips. A zero-match, ignored or setup-skipped invocation does not establish the promised assertion. The current shared CI also includes cargo check --tests --workspace --benches, regular-feature tests and doc tests; run required shared checks after the affected focused boundary is verified. Full product H4 is still separate from these core checks.

Run the smallest real checks for the changed boundary first, then the required shared checks. A green parent or a passing fixture parser does not qualify a signer, payment path or release. Queued/running work is not PASS; continue independent tasks while it completes.

## 7. Estimate accounting and dispatch receipt

Existing estimates: P0 is 500–1,000 handwritten specification/fixture/helper lines, including 350–650 specification/decision lines; P1-01 is 550–1,050, P1-02 350–700 and P1-03 400–800 changed handwritten implementation/test lines. The P1 foundation subtotal is 1,300–2,550, already inside Phase 1. Necessary N work remains in Phase 2's envelope. This directory's documentation length is not implementation progress or an additional production estimate.

The existing plan rates P1-01 complexity 9/10 and P1-02/03 8/10, with scope/estimate confidence 6/10; P0 closure estimate confidence is 6/10. Re-estimate from the actual API/contract prototype, not from extra planning detail. Independent assurance and hardware/release effort cannot be inferred from LOC.

Before code dispatch, fill the existing receipt with the actual owner/reviewer, source commit, consumed contract/corpus revision, allowed paths, first handed-off operation and focused checks. If blocked, name the missing contract field, its decision owner and the independent step being continued. Keep the first PR bounded while the owner proceeds with the remaining N and final integration responsibilities.

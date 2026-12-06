# C — MVP Foundation and Common Payment Contract

**Owner:** product owner / C; also responsible for N and integration, with separate [N scope](MINING_NETWORK.md). **Branch:** mvp/core, initially based on sync/rusty-kaspa-integration. **Stage:** B, native Linux x86_64 controlled qualification. **Current state:** execution brief and source intake; production changes and exact H1 contract are not delivered by this document.

Read [execution start](README.md), [Phase 0](../phases/PHASE_0_PROTOCOL_FREEZE.md), [P1-01–P1-03](../phases/PHASE_1_PQ_WALLET.md), [protocol boundaries](../details/PROTOCOL_BOUNDARIES.md), [decisions](../DECISION_REGISTER.md) and the repository [agent instructions](../../../AGENTS.md). The one future byte-level authority is docs/protocol/PQ_PAYMENT_V1.md with its common corpus. This brief does not allocate competing constants.

## 1. Observable result and bounded first PR

Deliver one agreed compact PQ payment/change/reward contract and real implementations of its output/address conversion, verifier, signer and resource/relay primitives. Consumers receive settled definitions and small callable operations in existing modules. The first later A must work over the actual released B contract without changing node consensus or relay behavior.

Map this work to P0-01–P0-14 and P1-01–P1-03. Necessary identity/consensus/RPC adapters can be part of the same bounded patch when they are required to demonstrate those primitives. The owner still owns the remaining P2 work; ownership does not mean all of P2 must be finished inside this PR.

Core is independently mergeable only when its actual supported paths build and its own real acceptance passes. Use disposable test key material through the actual signer, verifier and node boundaries. Do not depend on an unfinished storage implementation to compile, introduce a fake signer, bypass normal validation, or enable an incomplete path merely to claim independent completion.

**Outside this first PR's completion claim:** full wallet storage/send/restore, H3 covered reward funding before W/H2 exists, H4/H5 product E2E, physical ASIC qualification, all network/reorg/pruning cases, public deployment and P0-15's final release freeze. Those requirements remain assigned, not waived.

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

## 4. Ordered implementation slices

### Baseline and contract preparation — P0-01–P0-12

1. Record actual sync/master/neighboring refs and their trees. Carry the accepted product-plan updates and AGENTS.md into mvp/core. Inspect the selected opcode/version map, transaction/resource model, wallet serialization, RPC/P2P shapes and reward consumers.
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

The selected source declares packages kaspa-wallet-core, kaspa-txscript, kaspa-consensus and kaspa-mining. Use their existing test targets and the changed contract's focused regression tests; record the exact invocation/features/result. The current shared CI includes cargo check --tests --workspace --benches, existing regular-feature tests and doc tests. A command listed here has not been run by this planning delivery.

Run the smallest real checks for the changed boundary first, then the required shared checks. A green parent or a passing fixture parser does not qualify a signer, payment path or release. Queued/running work is not PASS; continue independent tasks while it completes.

## 7. Estimate accounting and dispatch receipt

Existing estimates: P0 is 500–1,000 handwritten specification/fixture/helper lines, including 350–650 specification/decision lines; P1-01 is 550–1,050, P1-02 350–700 and P1-03 400–800 changed handwritten implementation/test lines. The P1 foundation subtotal is 1,300–2,550, already inside Phase 1. Necessary N work remains in Phase 2's envelope. This directory's documentation length is not implementation progress or an additional production estimate.

The existing plan rates P1-01 complexity 9/10 and P1-02/03 8/10, with scope/estimate confidence 6/10; P0 closure estimate confidence is 6/10. Re-estimate from the actual API/contract prototype, not from extra planning detail. Independent assurance and hardware/release effort cannot be inferred from LOC.

Before code dispatch, fill the existing receipt with the actual owner/reviewer, source commit, consumed contract/corpus revision, allowed paths, first handed-off operation and focused checks. If blocked, name the missing contract field, its decision owner and the independent step being continued. Keep the first PR bounded while the owner proceeds with the remaining N and final integration responsibilities.

# Qaspa — Protocol Boundaries and Implementation Inputs

**Status:** Source-backed implementation design proposal. This expands existing work packages; it does not freeze wire bytes, implement a verifier, report runtime results or add a new protocol framework.

**Authority:** [Phase 0](../phases/PHASE_0_PROTOCOL_FREEZE.md), [decision register](../DECISION_REGISTER.md), [B-to-A invariants](../UPGRADE_COMPATIBILITY.md) and [qualification](../QUALIFICATION_PLAN.md). The eventual single normative contract remains **planned** `docs/protocol/PQ_PAYMENT_V1.md`, with **planned** `testing/fixtures/pq_payment_v1.json` and a small adjacent schema/README. Resolve the choices below into those artifacts; this document is not a second competing wire specification.

## 1. Scope and findings that change implementation work

B establishes one compact PQ payment/change/reward contract. First A uses the exact released B verifier, transaction format, resource limits and ordinary relay policy. Invoice identity, expiry and issuance state remain local/off-chain. A requiring changed consensus or relay rules belongs to separate future scope.

Three joins need more than a successful signature test:

1. **Signing construction, public-key commitment and address encoding are separate decisions.** Each needs an exact definition and appropriate assurance. Commitment length also affects storage mass; an address prefix cannot authenticate the node supplying prevouts.
2. **Signature validity, input population and current spendability are different facts.** Existing validation shortcuts have specific caller assumptions that the new PQ rules must preserve or repair.
3. **The deterministic size used for mass differs from actual transport size.** The source has three mass dimensions and wallet generator helpers that do not all consume the current core storage calculation. Reconcile the paths actually used for selection, change, intermediate transactions and final submission.

This detail expands P0-03–P0-13, P1's shared implementation and P2's consensus/reward integration. The existing 49 work packages remain unchanged. The recipe labels below refine B01–B16; they are not extra packages, runtime services or a separate test platform. No new signature scheme, generic VM, contract registry, distributed wallet allocator or light-client proof system is proposed.

## 2. Source-to-rule-to-consumer map

Runtime source is pinned to `master` **`66aef64f3830a4b5bdc5431bdf27c54f59c43fca`**. PR #19 is **`3696ea1683149d370ec1a84a90e84235a77f0592`**. This planning pass began at PR #24 **`46c0c2b69d30b52dc9f604c33798a05a33b98aa8`**. Current PR #18 inspection reference is **`637ac1dc971b67a5d8cc6205c9a091fc3aa175f2`**; its update from previously inspected `5d69f4d…` changes inventory/workflow material, not runtime protocol source. P0-01 still selects the actual integration baseline and rechecks relevant differences there.

| Primary source / observed behavior | Required rule or closure | Producer → consumers / gate |
|---|---|---|
| [Transaction types][src-tx] separate transaction data, populated entries and cached ID | State immutable inputs and finalization/recalculation boundaries | P0-08 → P1 wallet/VM, P3 services; B03/B04 |
| [Transaction hashing][src-tx-hash] distinguishes normal ID, full hash and coinbase ID | Freeze each definition; ID alone never certifies another witness | P0-08 → wallet, mempool, outpoint/index/accounting; UC-13 |
| [Sighash][src-sighash] consumes selected populated input and reusable transaction subhashes | Define exact authorization inputs, immutable Chain ID binding and reuse lifetime | P0-08 → supported signers/VM; B03/B04 |
| [Sighash types][src-sighash-type] allow six inherited combinations | Freeze verifier-accepted and wallet-produced modes separately | P0-08/D05 → signer/parser/optional PSKT; B04 |
| [Hash writers][src-hashing] encode widths/lengths explicitly; [hash domains][src-hashers] define the existing 32-byte signing hash | Specify exact new bytes/domain; Rust types and JSON are not a wire contract | P0-08 → native/WASM/vector consumers; B01/B03 |
| [ML-DSA signing][src-sign] and [verification][src-verify] wrap generic traits without explicit application context/RNG arguments | Qualify actual context-aware hedged APIs and deterministic verification | P0-05 → P1 crypto adapter; B03/B04/B15 |
| [PR #19 key handling][src-pr19-key] and [manifest][src-pr19-cargo] contain lifecycle hardening; its signing wrapper remains unchanged | Adapt hardening once; do not count it as completed final signer/context integration | P0-01/P0-05 → integration/P1; D01/D05 |
| [Isolation][src-isolation], [header context][src-header] and [UTXO validation][src-utxo] have distinct responsibilities and skip flags | Fixed versus contextual rules remain correctly placed; zero-valued outputs stay rejected under the baseline | P0-04 → P1/P2; B04/B09/B11 |
| [Virtual UTXO processing][src-virtual-utxo] uses composed views and selected-parent script reuse; [processor][src-virtual] separates population from validation | Record provenance/prerequisites; populate-only success is not full validation | P0-04/P0-08 → consensus/mining; B04/B11 |
| [Pool population][src-populate] creates entries from known pool parents; [manager][src-manager] has optimized revalidation | Preserve legitimate parent-entry handling and clear stale dependencies through existing lifecycle | P1/P2 → admission/template/reorg; B05/B11 |
| [Core mass][src-mass] has estimated size, compute/transient/storage and script-size plurality | Specify each metric and consumer; scalar maximum is not a consensus definition | P0-10 → P1 wallet/relay, P2 template/block; B05/B06 |
| [Wallet mass][src-wallet-mass] retains classical estimates and incremental storage helpers; [generator][src-generator] calls them | Reconcile actual generator/change/intermediate paths with final PQ class and core formula | P1 → B05/B06/B07; count shared work once |
| [Standardness][src-standardness] separately checks witness, mass, dust and fee | Assert consensus and ordinary relay independently; no permissive flags qualify B/A | P0-10/P1/P2 → B05/B06/first A |
| [Address constructor][src-address] and [codec][src-codec] are inherited implementations | Fallible public boundaries and exact codec/network vectors are required | P0-06/P0-09 → wallet/services; B01/B03 |
| [PSKT inputs][src-pskt-input] have optional UTXO data, classical derivation types and merge behavior | Generic PSKT support is not PQ support; qualify only a declared release path | P0-12 → optional signer; D05/D10 |

These are source observations, not claims of a tested public network or proof that an inherited optimization is defective. Repair a demonstrated dependency mismatch in its existing owner module; do not add a universal validation engine.

## 3. Logical fields and authoritative inputs

The records below describe contracts for existing types/functions, not new mandatory serialized structs. Widths shown are observed baseline types. New Chain ID/suite/codec representations remain P0 closure items; a placeholder cannot silently become a public commitment.

| Logical record | Required fields / interpretation | Authority and validation | Invalid inference |
|---|---|---|---|
| Expected chain contract | Profile/instance, immutable Chain ID, expected genesis, contract revision and suite/template mapping | Trusted release/configuration selected before connection; D02 defines non-circular genesis relationship | Endpoint-advertised identity becomes trusted expected identity |
| Endpoint observation | Reported identity, capabilities, readiness, observation view | Compare with expected contract over the supported own-node/approved-RPC transport model | Matching identity proves UTXOs, acceptance or history truthful |
| PQ key record | Suite, canonical public/private bytes, stable local ID, derived commitment | Validate encoding and key-pair correspondence through selected implementation; recompute commitment before exposure | Length-valid public/private fields necessarily form one usable pair |
| Destination | Supported network mapping, address version, suite interpretation and public-key commitment | Fallible checksum/case/padding/length/version checks; canonical re-encoding and one output mapping | Destination contains full public key, owner identity or invoice authorization |
| Transaction draft | Version `u16`; ordered inputs/outputs; lock time/gas `u64`; subnetwork/payload; contract | Existing builder, explicit intent, supported profile and checked bounds | Floating-point monetary values or ignored authorization-bearing extensions |
| Populated input | Outpoint (transaction ID + `u32` index), amount `u64`, script version `u16`/bytes, coinbase flag and DAA data | Node's applicable consensus/known-pool-parent view; wallet/offline inputs have stated trust limits | Address label or old balance display establishes actual script/amount/unspent status |
| One-input signing request | Immutable draft, required prevouts, checked selector, allowed mode, chain/suite/domain/context, matching key | Locally reconstruct commitment/message; verify destination/amount/change/fee agreement | Caller-supplied digest is unquestioned authority; selector automatically implies an encoded index field |
| Resource assessment | Shape, deterministic meter size, all masses, relay/dust/minimum fee, selected fee, context | Shared calculation using actual amounts/scripts; provisional until final bytes/context exist | Scalar mass or old quote proves acceptance |
| Finalized signed transaction | Actual witness, final transaction/mass commitment, recalculated ID/full hash and durable pending record | Shared serializer/finalization and persistence before first broadcast | Re-signing preserves bytes, or same normal ID means same witness |
| Validation/observation result | Exact fact: parsed, populated, signature-verified, admitted, accepted at a view, mature/spendable, history-complete to a bound | Existing result plus its caller context/provenance | One undated `valid`/`synced` flag establishes every stage |

### 3.1 Different sources of authority

1. **Full-node validation** uses the applicable UTXO/acceptance view. Merge-set processing consumes its composed view; mempool work uses virtual state plus permitted known-parent entries. A client cannot choose consensus prevout amounts.
2. **Online signing** relies on the user's validated node or an explicitly approved RPC service/transport. The wallet independently knows expected identity, checks consistency and computes message/fees. Correct identity fields do not prove the endpoint is honest, current or complete.
3. **Offline signing**, if released, checks bundle consistency, configured chain, key ownership, canonical fields, destinations/change and amount/fee arithmetic. A bundle alone does not prove current existence, maturity, unspent status or acceptance. State the trusted coordinator/node assumption; do not introduce SPV machinery to conceal it.
4. **Indexer/API observations** have a source and declared coverage/lag. Identity agreement prevents accidental cross-network use; it does not turn reported ledger data into cryptographic proof.

Transport authentication and trusted expected identity are complementary. An authenticated endpoint can be stale/faulty; an unauthenticated one can repeat correct identity fields. On switch, recheck identity, capabilities, readiness and coverage, then reconcile the observation view. An unsupported or ambiguous mapping stops signing; a same-identity stale observation remains a data/readiness problem rather than a new chain.

### 3.2 Small field rules

- Use exact base-unit integers with checked conversions in native, JS and services; display formatting is separate from signed values.
- Check input selector against both ordered inputs and populated entries. The inherited sighash uses it as a selector, including for `SINGLE`, not as a separate encoded index field.
- Derive class from actual script/version; validate revealed public bytes and recompute the frozen commitment. Missing prevout data is incomplete context, not zero/default data.
- A conflicting offline/bundle field fails before signing. Combining records cannot silently change already-approved authorization data; optional display metadata has separately specified treatment.
- Unsupported APIs/platforms fail clearly before signing; no inherited classical, empty-context or weaker-randomness fallback.
- Local durability, backup coverage and invoice reservation are wallet release obligations; consensus cannot infer them from a signature and they are not new witness fields.

## 4. Validation, context and cache boundaries

### 4.1 Ordered responsibilities

| Stage | Inputs / facts established | Placement and handoff |
|---|---|---|
| Public parser | Bounded canonical bytes, format/version/enum validity | Reject unsupported representations before expensive work; distinguish optional display metadata |
| Isolation | Structure, fixed profile/value/output rules and applicable non-contextual checks | Current baseline rejects zero-value outputs. No-output genesis is a separate explicit construction; type policy must not exist only in relay |
| Header/acceptance context | Candidate/virtual DAA, median time, finality and contextual rules | Re-evaluate changed dependencies; avoid context-dependent facts in a context-free cache |
| Population | Required outpoints and authoritative/known-parent entries | Establish completeness/provenance, not signature validity |
| UTXO context | Scripts/amounts, maturity/sequence eligibility, sums, storage mass and authorization | Preserve required monetary/context checks even when a justified subcheck is reused |
| Script/crypto | Supported contract, actual witness, canonical key, recomputed commitment/message/context | Deterministic verdict; transaction ID alone is insufficient |
| Admission | Actual class/prevouts, witness bounds, mass dimensions, dust, fee and pool state | Normal policy and view are explicit; no global limit relaxation |
| Template/block | Current eligible inputs/context, independent block/reward/resource rules | Prior relay does not guarantee permanent mining eligibility |

This is a dependency order, not a requirement to serialize safe parallel work or verify crypto twice. Place cheap bounded checks early, preserve valid caller assumptions, and expose failure categories sufficient for the wallet/harness without leaking secret material.

### 4.2 Actual callers requiring an explicit contract

| Source path | Existing prerequisite | PQ integration obligation |
|---|---|---|
| `validate_mempool_transaction` → isolation/header/UTXO | Virtual-state read supplies view/DAA/time; known-parent entries may be prepopulated | Shared checks must run on the real submission path; keep entry provenance |
| `populate_mempool_transaction_in_utxo_context` | Prefers already populated entries; fills missing entries from its view | Trace producers; retain legitimate pool parents and clear stale dependencies through lifecycle |
| Mempool UTXO validation with `SkipMassCheck` | Caller has just computed/set contextual storage mass | Skip only that justified comparison; do not waive scripts/type policy/maturity/amounts |
| Selected-parent `SkipScriptChecks` | Source documents prior validation with the same UTXO context; other merge-set transactions use full checks | Ensure prior validation included final PQ rules; keep remaining contextual checks |
| High-priority manager revalidation | Clears entries, populates current pool-parent entries and uses optimized populate-only consensus calls | Do not label the call fresh full validation; trace unchanged prior facts and later template/block eligibility checks |
| Template validation | Isolation is assumed from previously validated mining-manager submission; header/full UTXO checks run | Changed bytes cannot retain an old isolation result; current context governs inclusion |

See [virtual UTXO processing][src-virtual-utxo], [processor][src-virtual], [population helper][src-populate], [insertion][src-mempool-insert] and [manager][src-manager]. If a new PQ change invalidates an assumption, repair that dependency and qualify it. This is not an instruction to remove every optimization.

### 4.3 Reuse lifetimes

| Reused fact | Required dependency/lifetime | Reconsider when |
|---|---|---|
| Sighash subhash | Exact immutable transaction fields covered by that subhash | Covered inputs/sequences/sigops/outputs/payload change; never share transaction-local state with a different draft |
| Cached ID | Fields covered by the selected identity definition | Covered transaction mutation requires finalization/recomputation |
| Complete crypto verdict, if later justified | Public key, signature, exact message, suite/context/rule interpretation | Actual witness or authorization inputs change; normal ID is not a complete key |
| Populated entries | Outpoint data plus consensus/pool-parent provenance/lifecycle | Relevant outputs/parents/view change |
| Spendability/maturity | Actual entry plus acceptance/DAA/time context | Relevant context changes even with unchanged valid signature |
| Fee/resource/admission | Final shape, amounts/scripts, policy/rules and required context | Draft/entry/policy changes; prior fee estimate is not permanent acceptance |

Baseline ML-DSA verifies directly; existing signature-cache machinery uses classical types. A PQ cache is optional only if measured benefit justifies a bounded implementation in the existing owner module. Prove fresh/reused equivalence. Do not add Chain ID to unrelated partial hashes as decoration; bind it in the final message and any complete-verdict reuse contract.

A reorg can preserve mathematical signature validity while removing an output or changing its maturity/acceptance. A different actual prevout script/amount changes authorization/resource inputs despite an unchanged outpoint label. The controlled harness tests these transitions; it does not publish bypass payloads or target deployed nodes.

## 5. Transaction identity, signed data and supported modes

### 5.1 Observed dependency matrix

This table describes the pinned baseline, not finalized new B bytes. P0-08 must preserve or explicitly reconcile the behavior at the selected integration base. The new chain/suite/domain construction must not be inserted independently by each consumer.

| Field or context | Normal transaction ID | Full transaction hash | Existing signing message | Other consequence |
|---|---|---|---|---|
| Version, ordered outpoints, sequences, outputs, lock time, subnetwork, gas, payload | Included by ID serialization | Included | Selected/encoded according to mode and helper rules | Structure, fee/outputs, finality, resources |
| Actual signature-script bytes | Excluded/replaced by empty bytes | Included | Not included in the signature's own message | Actual witness still needs verification; size changes resources |
| Input sigop counts | Excluded | Included | Current input plus aggregate as mode permits | Compute accounting and execution checks |
| Mass commitment | Excluded | Included when nonzero under baseline hashing rule | Not included by current helper | Contextual storage-mass agreement is checked separately |
| Populated current-input script/amount | Referenced through outpoint, not directly serialized into this ID | Not directly embedded | Explicitly included | Authorization, fee and storage calculations |
| Other populated entry amounts/scripts | Not directly embedded | Not directly embedded | Not collectively included by this helper | Needed for full fee/storage/context verification; do not promise every input signature independently commits every supplied prevout field |
| Coinbase flag / entry DAA data / current view | Not direct transaction fields | Not direct transaction fields | Not added by current helper | Maturity, sequence and acceptance eligibility |
| New immutable Chain ID / suite/domain/context | Final treatment is P0-defined | Do not alter ID incidentally | Required new binding according to frozen construction | Cross-network/contract agreement; expected identity remains a trusted-config input |
| Local invoice ID, expiry, labels, backup/journal state | Absent | Absent | Absent | Wallet/service behavior only |

[Hashing][src-tx-hash] treats coinbase ID separately through its full encoding path; do not copy the normal-ID shortcut to coinbase/reward accounting. [Transaction finalization][src-tx] caches the ID, so callers must respect mutation/finalization semantics. Fee is derived from populated input total minus outputs; it is not an independent literal field that a UI can simply append to the signature.

Two valid hedged signatures for an unchanged payment can retain its normal ID while changing witness/full-hash bytes. A pending-send retry therefore uses **the persisted original signed bytes and identity**, reconciles their actual state, and may rebroadcast those same bytes. It does not automatically rebuild/re-sign because the identifier is expected to stay stable. Services count accepted effects by the contract's transaction/outpoint rules while preserving actual witness/full-hash meaning where required.

### 5.2 Exact inherited sighash behavior to reconcile

[The baseline mode parser][src-sighash-type] recognizes `ALL`, `NONE`, `SINGLE` and each combined with `ANYONECANPAY`. The following mode-dependent subhash behavior is observed in [sighash][src-sighash]:

| Component | ALL | NONE / SINGLE | ANYONECANPAY modifier |
|---|---|---|---|
| Ordered previous-outpoints aggregate | Included | Included | Zero-hash branch |
| Ordered sequences aggregate | Included | Zero-hash branch | Zero-hash branch |
| Ordered sigop-count aggregate | Included | Included | Zero-hash branch |
| Outputs aggregate | All outputs | NONE: zero hash; SINGLE: corresponding output, or zero-hash branch if absent | Output rule remains governed by base mode |
| Current outpoint, current script/amount, current sequence/sigops | Included | Included | Still included |
| Version, lock time, subnetwork, gas, payload hash and mode byte | Included | Included | Still included |

The payload helper uses its zero branch only for native subnetwork **and empty payload**. Hash writers use explicit little-endian integer widths and `u64` length framing; do not substitute host `usize`, generic serde JSON, a displayed address or a service's reordered map. The new protocol artifact must specify intermediate hashes and complete final message bytes for each accepted mode, including domain/context/chain binding.

**Minimal closure proposal for P0-08:** official ordinary B signing produces `ALL`. Start with `ALL` as the proposed new PQ verifier set as well, unless a concrete declared B workflow requires an additional inherited mode. The protocol owner checks selected consumers and records the exact outcome before implementation-ready handoff; this document does not itself change consensus. If another mode is required, document the particular workflow, binding semantics, parser/API exposure and vectors. Do not inherit all six accidentally, add a speculative mode framework, or narrow a released B accepted set when A arrives.

### 5.3 Minimal supported API contract

The implementation may adapt existing functions; these are semantic obligations, not mandated Rust names:

1. **Decode/validate destination:** bounded text → supported chain/version/suite/commitment → exact output bytes. A separate configured network check establishes the intended expected identity.
2. **Build signing message:** immutable transaction + checked input selector + required populated entries + frozen contract + supported mode → canonical message/digest and test-visible intermediate values. Missing/conflicting context is an error.
3. **Sign:** validated key + that message + fixed application context + selected hedged RNG path → signature or explicit failure. It must not accept arbitrary caller context as a way to choose another monetary contract.
4. **Verify:** canonical public key/signature + recomputed message/context/suite → deterministic result. RNG/clock/network availability are irrelevant to the mathematical verdict.
5. **Finalize/assess:** serialize actual witness and final fields; compute identities and each applicable resource dimension; confirm fee/dust/limits before durable submission. Do not confuse a candidate estimate with this final assessment.

Only declared native/WASM/offline surfaces need qualification. Generic PSKT APIs already contain classical assumptions and combination rules; if selected for release, reconcile UTXO/sighash/sequence/change conflicts and PQ key/signature fields through the same signing contract. If excluded, state that exclusion. A universal hardware signer or new PSKT framework is not a prerequisite to a native CLI B release.

## 6. Crypto, dependency and platform assurance

### 6.1 Distinct constructions and claims

[FIPS 204][nist-fips] distinguishes pure ML-DSA from HashML-DSA framing. Passing an application-produced transaction digest to an ordinary ML-DSA API does not automatically implement HashML-DSA. Its hedged and deterministic variants share verification; the signature alone does not demonstrate the signer's entropy quality. Context is bounded by the standard, but the exact nonempty application context remains a Qaspa freeze decision.

P0-05/P0-08 must record **which standardized external interface is used**, the exact application-message construction, context bytes, suite and library entry points. Review the transaction-digest security separately from the public-key commitment. A library implementing an approved algorithm does not automatically establish the claimed security of this composed payment construction.

Qualify one ordinary pure ML-DSA external interface with the fixed context first; a second HashML-DSA mode is not required by B. If Qaspa signs an application-level digest, define every intermediate/final hash and its binding claim. FIPS 204 §5.4 places conditions on application prehashing as well as HashML-DSA; inheriting a BLAKE2b transaction helper does not by itself establish those conditions. Do not label arbitrary digest signing as HashML-DSA, call low-level `sign_internal`/precomputed-mu APIs without their required framing, or claim the whole payment construction inherits FIPS assurance from the primitive. The selected construction and any resulting claim difference must close before byte-dependent consumers implement it.

Production hedging/fail-closed RNG behavior belongs to the official signer and release qualification. Consensus deterministically verifies accepted signatures; it cannot reject a valid signature solely because a node believes the remote signer used an unapproved entropy source. Do not add entropy attestations or backup proofs to the chain. Fixed randomness is confined to clearly marked conformance/test fixtures; it is not a silent production fallback.

### 6.2 Concrete intake and platform table

[The workspace manifest][src-cargo] declares prerelease dependency ranges; Phase 0 already records the separate lockfile resolution. PR #19 enables the dependency's zeroization feature and changes seed/secret handling, while its inspected signing wrapper still uses the generic API. Neither a feature name nor a version bump closes context, hedging or platform assurance.

**Dated intake, 6 December 2026:** the stable documentation inspected is [`ml-dsa 0.1.2`][stable-crate]. Qualify [`sign_randomized(M, ctx, rng)`][stable-expanded] and [`verify_with_context`][stable-verify] first, including the signing API's `rand_core` feature, fallible RNG/signature traits and supported targets. Its supported per-key seed API is a candidate for new B key storage; close the [material/import contract](WALLET_RECOVERY.md#33-key-material-format-and-dependency-transition) with W before schema implementation. The crate states it has not been independently audited. This intake chooses what to evaluate first; it is neither a production dependency pin nor review approval. Recheck current advisories/errata and the exact selected release when implementing.

| Item | Small required artifact / action | Completion evidence | Scope boundary |
|---|---|---|---|
| Dependency selection | Exact selected commit/lock resolution, transitive trait/features, compiler and supported target set | Compiled API call sites and vectors for that resolution; relevant advisory/errata disposition | No custom lattice implementation to avoid API migration |
| Key generation | Actual source of entropy, selected construction and error propagation per target | Supported-platform generation plus controlled source-failure handling; no exposure of partial/failed key record | Seed length alone is not an assurance argument |
| Hedged signing | Context-aware fallible API and RNG integration | Valid variable-signature cases, fixed public verification cases and controlled RNG failure before new signed output | Do not require identical live signatures; verifier does not depend on RNG |
| Key import/restore | One explicit new-B material kind/version/suite/length, public-key reconstruction and a declared legacy-import boundary | Dependency/storage continuity fixtures preserve the same key/commitment and sign/verify after restore; unsupported/conflicting data fails before exposure | Do not infer a lost seed from expanded bytes or use an unchecked deprecated decoder; reuse reviewed derivation/pair-consistency facilities |
| Secret lifecycle | Ownership/copies, zeroization features, temporary buffers and error paths across wrapper/dependency | Focused code review and applicable tests at the selected build | Do not promise erasure of every compiler/OS copy from one `Drop` implementation |
| Native release target | Named OS/architecture/toolchain and actual RNG/backend path | Crypto, storage and first-money-path qualification on that supported target | A successful build on another platform does not inherit PASS |
| Browser/WASM, if included | Runtime RNG path, bindings/serialization and supported environment | Same contract vectors and explicit unavailable-source failure | Do not infer conformance from a `wasm` feature or JS randomness API name |
| Offline/hardware, if included | Actual suite/context/size capabilities and trusted input model | Real supported signer accepts/rejects corpus and explains current-UTXO trust limit | Otherwise explicitly unsupported; no new device program in B |

The backup-covered independent-key inventory remains P1 ownership. A per-key seed representation, if the chosen implementation supports it, is not an HD scheme deriving future independently generated keys. Do not change the backup promise or add a new derivation design as a side effect of dependency migration.

### 6.3 Standards and review closure

The [official FIPS 204 page][nist-page], inspected on 5 December 2026, has a **31 July 2026** planning note linking a potential-updates spreadsheet. This review verified that notice, not the contents/disposition of every spreadsheet row. P0-05 must obtain the applicable current errata, pin their version, and record which affect the chosen library/interface/vectors before freeze.

Keep evidence categories separate: algorithm/vector conformance, Qaspa construction review, supported-platform RNG/lifecycle assurance and any actual certificate claim. NIST's [algorithm validation program][nist-cavp] is distinct from [module validation][nist-cmvp]. This plan does not add a certification project or claim certification. Required independent review is not replaced by AI/source inspection, build success or passing self-generated expected values.

## 7. Candidate-to-frozen parameter ledger

Store the final ledger in the one planned normative artifact. The rows below identify closure inputs and dependencies; they deliberately contain no invented domain string, opcode, Chain ID or crypto digest constant.

| Family / decision | Current status | Exact closure output | Downstream invalidation if changed |
|---|---|---|---|
| Integration baseline / D01 | Inspected refs above; selected implementation base pending | Commit/tree and included/adapted/deferred relevant changes, including opcode map | Only consumers of changed source assumptions; do not wait for all unrelated upstream work |
| Chain/genesis/profile / D02, D07 | Accepted independent identity/no-premine direction | Non-circular construction, concrete qualification identities, final release manifest and expected-config mapping | Signed messages, client/peer checks, relevant fixtures and genesis/release evidence |
| Suite/library/context/RNG / D05 | Accepted conditional ML-DSA-44/hedged direction | Exact suite, interface, context, dependencies, target matrix and reviewer disposition | Signers/verifiers, key import, relevant byte/cost vectors and support claims |
| Commitment + codec / D03 | Compact 32-byte candidate and Bech32m direction, not security freeze | Reviewed canonical-key hashing/domain/digest length; exact address payload/version/network/checksum/length rules | Output/witness/address vectors, storage plurality, dust/fees, reward destination size, client parsing |
| Output/opcode/version / D04 | One shared ordinary contract; bytes unassigned | Selected-base opcode allocation, enum values, script grammar and allowed/rejected profile table | All create/spend/reward paths, serializers, size accounting and recovery interpretation |
| Message/modes/ID / D05 | Baseline behavior mapped; new binding unresolved | Exact field order/framing/domains, accepted/produced modes, ID/full-hash and finalization rules | Every signer/VM plus affected outpoint/accounting consumers; no accidental identity redesign |
| Resource derivations / D06 | Existing formulas observed; new shape provisional | Exact witness/output lengths and deterministic meter formula for final class | Wallet generator, relay, template/block bounds and fee/dust consumers |
| Resource calibration / D06 | Measurement candidates, not final constants | Target hardware/build, measured distributions, chosen safety budget and per-dimension bounds | Dependent resource/shape qualification; not unrelated cryptographic proof if construction unchanged |
| Monetary/maturity parameters / D07 | Product direction accepted; exact release values require closure | Units/ranges/emission/maturity/DAA and reward branch rules | Genesis/supply/reward/mining tests and service amount/eligibility views |
| Supported APIs/targets / D05, D10 | Minimal release profile selectable | Exact declared support and explicit unsupported behavior | Qualification only for released consumers; no implicit hardware/WASM promise |

Resolve bytes and concrete qualification-profile definitions early enough to implement and measure. Derived sizes can close before timing measurements. Values needing executable calibration remain marked provisional until P0-15; this is not a reason to block the code required to obtain that evidence. A benchmark result for one candidate cannot be relabeled for changed bytes, features or parameters.

## 8. Resource-budget and transaction-shape closure

### 8.1 Three different meanings of size

[Core mass][src-mass] explicitly describes its estimated serialized size as deterministic but not necessarily an accurate serialization. Preserve that distinction:

| Quantity | How to obtain it | Intended consumer |
|---|---|---|
| Canonical field/witness/hash-input bytes | Frozen serializer/contract and independently checked fixtures | Interoperability, signing, ID/full hash and parser limits |
| Deterministic meter size | Exact selected consensus formula over transaction fields | Consensus compute/transient accounting and corresponding wallet calculations |
| Actual transport/disk/memory size | Measure the named serializer/message/storage representation on real artifacts | Bandwidth, RPC/P2P framing, disk/memory and operational capacity |

Agreement means each consumer uses the **same intended quantity**, not that all three numbers are equal. Do not replace the consensus meter with a protobuf/JSON length as a cosmetic correctness fix. Document whether push framing, signature-type bytes, script versions and length fields belong in each calculation; an element limit and a whole witness limit are different bounds.

### 8.2 The baseline mass model is not one number

The core calculator has compute and transient masses from transaction data, then contextual storage mass from actual input/output amounts and script pluralities. Its scalar `max()` is explicitly a mempool/template simplification, not a new consensus definition. The inspected UTXO path checks/sets the storage-mass commitment separately. The relay path checks compute/transient/storage bounds and has its own minimum-fee rule; the wallet's chosen fee and miner selection score are separate policies that must be reconciled, not assumed identical.

The baseline storage plurality is `ceil((63 + script_byte_length) / 100)`. Therefore a 37-byte script occupies one unit and a 38-byte script two. This arithmetic describes the pinned formula; it does **not** freeze a 37-byte output. The storage formula includes plurality-dependent harmonic terms and integer branches, so a one-byte layout change can have a discrete effect. Do not claim that total fees simply grow linearly with commitment bytes or that the whole fee always quadruples when plurality doubles.

[Wallet mass code][src-wallet-mass] contains both a core storage-calculation adapter and incremental helpers based on output amounts/input counts. [The generator][src-generator] actually uses the helpers for final-output harmonic terms, input aggregation, change and intermediate decisions. It also inherits classical witness/dust assumptions. Merely pointing to the adapter does not prove the active generator is correct.

**Minimal repair:** the P1 owner traces each active generation branch, then reuses the core formula or a demonstrably equivalent bounded incremental calculation for actual entry/output pluralities and supported formula branches. Use the same final class/witness model for unsigned estimates, signed assessment, dust and change. Carry all relevant dimensions into the existing selection/admission boundary. Do not invent a second fee engine or repair this through a global cap increase. P2 consumes the agreed outputs for template/block integration rather than duplicating the calculator.

### 8.3 Ordered measurement recipe — P0-10/P1/P2, B05/B06

1. **Pin inputs:** selected source/lock/toolchain/features, protocol/corpus revision, network/profile parameters, actual target hardware and enabled overrides. Identify which values are candidate and which already follow from settled bytes.
2. **Create a small shape ledger:** ordinary one-input payment with change; send-all/no-change; supported multi-input/multi-output; reward-output spend; each supported amount/formula branch; largest supported normal shape and adjacent rejection boundary. Include generator intermediate transactions only if that flow belongs to the selected supported release profile; otherwise qualify explicit refusal before any transaction is broadcast. Include commitment/script-length alternatives only while they are real P0 candidates, not as new B types.
3. **Compute independent expected quantities:** logical amounts/fee, canonical output/witness lengths, deterministic meter size, compute/transient/storage masses, plurality, dust decision, minimum relay fee and final selected fee. Use independently reviewed small reference arithmetic and public fixture inputs; do not generate every expected value with the same unchecked production helper.
4. **Run the actual supported wallet path:** selection, change and final signed assessment, plus intermediate transactions only when explicitly included. Compare unsigned estimates to final sizes/costs under the specified estimation policy. Any overestimate is explicit and bounded by that policy; an underestimate that breaks ordinary relay is a failure. For an included multi-transaction flow, check each produced transaction and consume P1's per-step durable-byte/dependency/partial-completion contract; for an excluded flow, prove pre-broadcast refusal. This recipe does not require a new multi-step engine or authorize silent splitting/consolidation.
5. **Run the actual node path:** normal parser/consensus/mempool/template/block acceptance with no relaxed admission. Record the rejection layer for an out-of-profile or over-budget case. A lower-level test profile may explore a candidate, but cannot qualify the released profile.
6. **Measure cost:** separate key generation/signing, successful and rejected verification, parsing/commitment work, full validation and bounded concurrency. Record warm-up, sample count, release build/features, raw samples, latency distributions, memory and throughput where relevant. Distinguish per-input verification from whole-transaction/block processing; a sampled maximum is not a proof of an absolute worst case.
7. **Set defensible budgets:** before qualification, record the supported machine/profile envelope and acceptance thresholds. Use measurements to justify per-signature/resource charges, input/transaction/block bounds and operational margin. Do not select thresholds only after seeing a convenient result. If a cheap rejection path is expected, verify it with controlled invalid fixtures without publishing an exploit recipe.
8. **Close changes:** update the one normative resource table, dependent fixtures and actual wallet/relay/template consumers. Repeat only affected dimensions/shapes after a changed byte layout, parameter or build assumption. Keep prior candidate evidence labeled historical. P0-15 cannot freeze a numeric value whose required measurement remains absent.

No hard-coded input maximum is guessed here. Derive it from all applicable dimensions, actual supported shape and measured bounds. A wallet must explain an over-limit payment and price any explicitly chosen alternative; it cannot silently consolidate privacy-sensitive inputs or split one intent into several unreviewed payments.

## 9. Acceptance recipes within existing gates

Use the existing E0–E4 harness/environments. For each recipe record exact producer/consumer revisions, profile, fixture revision, public inputs/IDs, expected assertions and PASS/FAIL/NOT-RUN. No recipe below claims execution in this PR.

| Recipe / existing gates | Setup and action | Required assertions and retained evidence |
|---|---|---|
| PB-01 / B01–B04 | Pin a concrete qualification identity and complete candidate vectors; run declared native/WASM/service decoders, builders and signers | Exact decoded fields, commitment/output/preimage/ID/full hash agree; unsupported networks/versions/ambiguous encodings fail at named boundaries; fixed fixture bytes are independently checked |
| PB-02 / B03/B04 | Use one immutable ordinary draft with valid alternate hedged signatures and the released mode set; finalize actual witnesses | Verification deterministic; canonical message unchanged; identity/full-hash relationship matches frozen rules. Do not require identical randomized signatures or reuse ID-only verdicts |
| PB-03 / B04/B11 | Populate transactions from authoritative harness views, then change relevant prevout/acceptance/maturity conditions; compare required fresh/reused paths | Only justified crypto facts survive; current UTXO/amount/script/maturity/sequence checks remain correct. Trace population, selected-parent and template callers and the facts each reuses |
| PB-04 / B05/B06/B07 | Execute section 8's supported generator shapes through normal node relay/mining; exercise excluded paths before broadcast | Every included intermediate/final transaction meets applicable dimensions and fee/dust rules; excluded intermediate flows refuse before first broadcast. Meter/transport bytes and exact input/output/fee arithmetic are recorded; an included multi-transaction flow also qualifies P1's per-step original-byte/dependency and partial-completion behavior |
| PB-05 / B03/B04/B15 | Test selected library/API/features on each released target; use controlled RNG errors and inconsistent import records | No fresh key/signature is exposed after required RNG failure; no context/classical fallback; valid keys import and sign; unsupported platforms report support boundary. Verifier continues to operate deterministically |
| PB-06 / B02/B04/B11/B14 | Connect/reconnect to configured qualification endpoints with matching/mismatching identity and differing readiness/coverage | Wrong identity stops operation. Matching identity alone never upgrades an incomplete/stale observation to authoritative proof. Expected identity remains unchanged; report trusted RPC assumption explicitly |
| PB-07 / B03/B04, only if offline/PSKT released | Build a complete supported bundle, check it offline, then exercise missing/conflicting chain/prevout/mode/change data and supported combine operations | Offline recomputation matches normal signing; contradictions fail before authorization; current-unspent/maturity claims are not inferred from bundle alone. Optional display metadata cannot alter signed meaning |
| PB-08 / B15/A01–A04 | Preserve released B artifacts/rules and populated payment/change/reward outputs; generate first-A ordinary outputs/spends on them | Old B nodes and normal policy accept A; same genesis/identity/history obligations and valid B UTXOs persist; no new on-chain invoice marker, sweep, conversion or default reindex |

For PB-03, exact acceptance context is part of the fixture rather than a free-form timestamp. For PB-06, a deliberately inconsistent controlled source demonstrates client failure handling; it is not evidence that clients can cryptographically authenticate all same-identity RPC statements. Do not claim a malicious endpoint is solved by comparing metadata.

## 10. Composed failures and minimal recovery obligations

The full cross-component cases are in [composed failures](COMPOSED_FAILURES.md). This protocol view supplies the facts other owners must preserve:

| Composition | Why isolated success is insufficient | Required boundary / handoff |
|---|---|---|
| Stale prevout + reused verdict + reorg | Correct prior signature says nothing about current output presence/maturity; changed script/amount also changes verification inputs | N/C owner defines relevant view/dependency transitions; wallet/services show honest state and never turn old `valid` into current spendability |
| Correct expected identity + stale/faulty approved endpoint | Identity match does not prove data truth or completeness | Preserve actual node/transport trust assumption; source/readiness/coverage checks and reconciliation, without inventing a light-client proof layer |
| Commitment or script layout change + unchanged fee constants | Address change can alter plurality, witness/coinbase bounds and active generator behavior | P0 reopens affected D03/D04/D06 fields; P1/P2 remeasure affected shapes before freeze |
| New signer RNG failure + uncertain prior broadcast | Failure to produce a new signature does not prove an earlier persisted transaction was not sent | Preserve pending original bytes/state; reconcile/rebroadcast when permitted, never automatically rebuild to evade the failure |
| New dependency/features + old conformance/performance receipt | Same high-level suite name does not prove same API, context, target behavior or resource cost | Pin changed build, redo relevant vectors/lifecycle/RNG/cost checks; leave unrelated service evidence intact |
| Later A local metadata + released B identity/relay rules | Invoice functionality can accidentally demand a different script, sighash or cap | First A qualification rejects that design route; local-only corrections proceed, protocol changes become separate future work |

No cache invalidation service, generalized migration engine or new consensus status registry is required. Existing owners receive an explicit dependency, failure category, evidence requirement and stop boundary.

## 11. Public-funds changes and handoff completion

| Time / proposed change | Permitted path | Qualification consequence |
|---|---|---|
| Disposable qualification network, no public obligations | Revise candidate construction/parameters and instantiate a clearly distinct profile when identity changes | Recreate affected fixtures/state with explicit new identity; preserve old candidate evidence as historical |
| Implementation-ready candidate, pre-launch | Implement and calibrate settled definitions; revise a discovered inconsistency through the affected D/P owners | No fake release freeze; changed dependencies trigger the minimum relevant retests |
| Public B exists; intended compatible implementation repair | Preserve released bytes/rules, genesis/Chain ID, valid UTXOs and promised history/pruning coverage | Demonstrate behavioral compatibility on retained state/artifacts; audit any change to supported targets or trust assumptions |
| Public B exists; actual consensus/signing/identity/resource rule must change | Separate reviewed protocol/network upgrade with explicit old-node, activation and funds effects | Not first A and not permission to erase history or replace genesis under the old asset identity |
| First A invoice/parser/local state change | Remain within released B verifier/relay contract; minimal real schema transition only where needed | Re-run affected wallet/service/recovery checks plus preserved-B compatibility; no automatic coin conversion/reindex |
| A new canonical encoding or newly rejected previously valid authorization | Treat according to actual public contract impact, not a cosmetic version label | Cannot silently retrofit stricter rules after funds exist or reinterpret stored keys/output ownership |

The point of no return is public monetary state, not the presence of a release tag. Emergency repair does not authorize restoring an old database as canonical history, repurposing Chain ID or asserting a new genesis is the same asset. Operational rollback and contract rollback are different decisions.

### Handoff checklist for existing packages

1. **P0 producer:** exact selected baseline, concrete candidate contract, field provenance/caller map, accepted mode/API set, supported targets and corpus with independent expected values. Remaining measurements have named methods/owners and explicit release gates.
2. **P1 consumer:** acknowledges address/output/message/key/resource inputs; owns the shared implementation once, including real generator paths and pending-send/backup-covered-key integration. A consumes that foundation instead of duplicating it.
3. **P2 consumer:** acknowledges fixed/contextual monetary policy, all reward destinations, actual maturity predicates and template/block resource inputs. It does not infer consensus validity from wallet or relay-only success.
4. **P3 consumer:** receives identifier semantics, exact amounts, expected identity versus source trust, observation/coverage boundaries and released API fields. It does not create a second signer or protocol parser without need.
5. **P0 release closure:** required review disposition, final bytes/parameters/identity manifest, measured bounds, selected target evidence and changed-input impact map are complete. Recheck relevant source differences from the inspected baseline.
6. **A consumer:** records exact released B artifacts/configuration and preserves UC-01–UC-13. Its additions use the same ordinary output and normal policy; incompatible proposals are classified before implementation.

The delivery work remains in [team execution](../TEAM_EXECUTION.md) and [handoff detail](DELIVERY_HANDOFFS.md). This document adds no separate production LOC budget: shared runtime code is already counted in P1/P2, and Phase 0's small normative/fixture work remains its existing estimate.

## 12. Primary references

[src-tx]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/core/src/tx.rs
[src-tx-hash]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/core/src/hashing/tx.rs
[src-sighash]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/core/src/hashing/sighash.rs
[src-sighash-type]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/core/src/hashing/sighash_type.rs
[src-hashing]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/core/src/hashing/mod.rs
[src-hashers]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/crypto/hashes/src/hashers.rs
[src-sign]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/crypto/mldsa/src/sign.rs
[src-verify]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/crypto/mldsa/src/verify.rs
[src-pr19-key]: https://github.com/qaspa-org/qaspa/blob/3696ea1683149d370ec1a84a90e84235a77f0592/crypto/mldsa/src/keypair.rs
[src-pr19-cargo]: https://github.com/qaspa-org/qaspa/blob/3696ea1683149d370ec1a84a90e84235a77f0592/Cargo.toml
[src-cargo]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/Cargo.toml
[src-isolation]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/src/processes/transaction_validator/tx_validation_in_isolation.rs
[src-header]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/src/processes/transaction_validator/tx_validation_in_header_context.rs
[src-utxo]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/src/processes/transaction_validator/tx_validation_in_utxo_context.rs
[src-virtual-utxo]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/src/pipeline/virtual_processor/utxo_validation.rs
[src-virtual]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/src/pipeline/virtual_processor/processor.rs
[src-populate]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/mining/src/mempool/populate_entries_and_try_validate.rs
[src-mempool-insert]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/mining/src/mempool/validate_and_insert_transaction.rs
[src-manager]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/mining/src/manager.rs
[src-mass]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/core/src/mass/mod.rs
[src-wallet-mass]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/wallet/core/src/tx/mass.rs
[src-generator]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/wallet/core/src/tx/generator/generator.rs
[src-standardness]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/mining/src/mempool/check_transaction_standard.rs
[src-address]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/crypto/addresses/src/lib.rs
[src-codec]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/crypto/addresses/src/bech32.rs
[src-pskt-input]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/wallet/pskt/src/input.rs
[nist-fips]: https://nvlpubs.nist.gov/nistpubs/FIPS/NIST.FIPS.204.pdf
[nist-page]: https://csrc.nist.gov/pubs/fips/204/final
[nist-cavp]: https://csrc.nist.gov/Projects/Cryptographic-Algorithm-Validation-Program
[nist-cmvp]: https://csrc.nist.gov/Projects/cryptographic-module-validation-program/validated-modules
[stable-crate]: https://docs.rs/ml-dsa/0.1.2/ml_dsa/
[stable-expanded]: https://docs.rs/ml-dsa/0.1.2/ml_dsa/struct.ExpandedSigningKey.html
[stable-verify]: https://docs.rs/ml-dsa/0.1.2/ml_dsa/struct.VerifyingKey.html

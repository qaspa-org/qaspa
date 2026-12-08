# Phase 0 — Freeze the Shared PQ Payment Contract

**Status:** Detailed execution plan; no protocol freeze, cryptographic approval or runtime PASS is claimed.

**Parent:** [Qaspa MVP](../QASPA_MVP.md). **Accepted choices:** [Decision record](../OPEN_DECISIONS.md). **Compatibility target:** [B-to-A contract](../UPGRADE_COMPATIBILITY.md). **Gates:** [G0–G9 acceptance](../MVP_ACCEPTANCE.md).

The [protocol boundary detail](../details/PROTOCOL_BOUNDARIES.md) supplies source-to-consumer contracts, concrete validation callers, signer/RPC trust limits, identity/sighash dependencies and the resource-measurement recipe. It expands these existing tasks; the planned normative spec remains the single byte-level authority. The [criticality and C/W/N/S decision-timing matrix](../research/MVP_DECISION_IMPACT_AND_HANDOFFS_2026-12-07.md) distinguishes immediate C→consumer candidate bytes from RQ-01's *pre-public Genesis/full-PQ-state-claim* research. Share exact suite/chain/output/preimage/corpus revision with W/N/S now; **do not** add a hypothetical hash-queue, generic accumulator or alternate signing suite to Core #33 as a prerequisite for bounded Core acceptance.

**Research / freeze timing (7 Dec 2026):** [impact matrix](../research/MVP_DECISION_IMPACT_AND_HANDOFFS_2026-12-07.md) distinguishes C's *immediately usable candidate money contract/corpus* from RQ-01's later **public full-PQ-state/Genesis** question. Consult [alternative accumulator designs](../research/KASPA_PQ_DEEP_TRADEOFFS_2026-12-07.md), but do not add new experimental consensus roots, opcodes or a broad alternative crypto API to selected upstream Sync or the current Core bounded acceptance. Other producers and tests continue.

## 1. Outcome and scope

Produce one concrete contract that Phase 1 can implement for ordinary Stage B payment/change/reward outputs and that the first Stage A invoice release can reuse without changing released B consensus or relay policy. Freeze the deterministic encoding and security decisions early, then finalize measured resource values and release parameters with implementation evidence before B launch.

Phase 0 specifies and reviews; Phase 1 owns shared production address/script/signing/relay/wallet code. Later mining/services and release phases own their integrations and live evidence. Do not count that production work again here. Small reference calculations and vector construction belong to this phase; a full alternate crypto implementation does not.

The accepted decisions are B first, A later, strict PQ direction, fresh genesis/no premine, compact PQ rewards, the selected conditional ML-DSA/signing direction, simple invoice key-hash discovery and the existing plan structure. The agent should complete ordinary technical research and bring a concrete recommendation to closure. Do not ask the owner to repeat those approvals.

### Two distinct completion boundaries

1. **Implementation-ready contract:** exact encodings, verifier/signer semantics, allowed output policy, identity construction, supported targets and vector schema are settled. Remaining measurements have explicit methods, owners and acceptance bounds; provisional values are marked provisional. Phase 1 can start only the parts whose contract is settled.
2. **Release-frozen B contract:** the implementation, resource calibration, generated genesis/parameters and required independent review resolve every public consensus or serialization value. The release manifest identifies the exact approved revisions. No unresolved value is carried into B with a promise to fix it in A.

G0's final PASS requires the release-applicable contract to be frozen. An implementation-ready draft is a useful engineering checkpoint, not permission to launch.

## 2. Baseline, responsibilities and evidence

The source-inspection baseline is `master` at **`66aef64f3830a4b5bdc5431bdf27c54f59c43fca`**. The current contract-detail pass began at PR #24 `46c0c2b69d30b52dc9f604c33798a05a33b98aa8`; the earlier detailed pass used `9d9ba8a19fdf90a2ad78a56f7de864ae5dde0afa`. PR #19 reference: `3696ea1683149d370ec1a84a90e84235a77f0592`. Current PR #18 inspection reference: `637ac1dc971b67a5d8cc6205c9a091fc3aa175f2`; the earlier `5d69f4dda4e50a9b5aa02dc6814118d1461a4a5a` snapshot remains historical. P0-01 selects the actual integration baseline; inspected source is not an instruction to abandon a deliberate upstream integration. Re-read changed relevant source at that selected baseline; never substitute an unrelated PR base for `master`.

| Responsibility | Who resolves it | Boundary |
|---|---|---|
| Source inspection, dependency/API compatibility, field definitions, test vectors and minimal module placement | Protocol/implementation agents | Record exact revisions and reasoning; do not invent missing evidence |
| Cryptographic construction and claimed assurance | Qualified independent reviewer with protocol implementer | AI/source review and successful CI do not establish independent cryptographic approval |
| Material change to accepted product/security direction | Product owner, after a concrete researched comparison | Examples: lower security target, different suite, incompatible address UX, new trust model or a first A requiring consensus changes |
| Numeric resource calibration within agreed policy | Implementation lead using reproducible measurements | Public consensus values are frozen only after evidence and review |
| Upstream migration ledger and transfer decisions | PR #18 owner | Phase 0 consumes a selected coherent baseline; it does not take over all upstream work |
| Service security/readiness implementation | PR #20 owner | Integrate verified contracts without duplicating that branch's work |
| Merge and public launch | Existing repository/product process | A planning decision or feature flag is not implicit launch authorization |

## 3. Planned artifacts

The following are **new implementation deliverables**, not files created by this planning update:

| Artifact | Required contents | Ownership |
|---|---|---|
| `docs/protocol/PQ_PAYMENT_V1.md` | Normative field/byte definitions, exact chain and signing identity, suite/commitment/output/address/witness rules, transaction-ID/full-hash semantics, allowed monetary templates, validation-context/reuse table, resource policy, supported targets and resolved-decision ledger | Phase 0; amended with measured evidence before release freeze |
| `testing/fixtures/pq_payment_v1.json` | Versioned public/test-only canonical vectors for address, commitment, output, preimage, signature verification and policy cases | Phase 0 defines schema and expected values; Phase 1 supplies executable consumers |
| `testing/fixtures/pq_payment_v1.schema.json` and a short fixture README | Field types, provenance, deterministic test material, expected outcome/error class, generation/review method and secret-handling warning | Phase 0; keep small, no general-purpose fixture framework |
| Protocol decision/evidence sections within the normative document | Selected alternative, rejected options, exact sources, reviewer disposition and affected files | Phase 0; use one ledger rather than several competing specifications |
| Release parameter/identity manifest | Final Chain ID, genesis hash, consensus profile, protocol/corpus revision, exact build inputs and checksums | Release phase, consuming Phase 0 rules and later measured values |

The reference corpus contains public data and clearly marked disposable test secrets only where a signing test requires them. It must never contain real wallet seeds, production keys or user funds. Canonical bytes cannot remain placeholder strings when a vector is marked frozen.

## 4. Work order

| Task | Prerequisites | Output or decision | Downstream dependency |
|---|---|---|---|
| P0-01 Baseline and conflict map | Existing plan and pinned refs | Selected implementation baseline and relevant cross-branch changes | Every task |
| P0-02 Security/product claim boundary | P0-01 | Exact B claim, first A constraint, supported targets | P0-04–P0-12 |
| P0-03 Chain identity and genesis contract | P0-01, P0-02 | Identity construction and canonical network profile | Signing, address, RPC, mining |
| P0-04 Strict-PQ monetary policy | P0-01, P0-02 | Complete allowed-output/spend/reward table | Consensus implementation |
| P0-05 Suite, dependency, signing API and RNG | P0-02 | Qualified suite/API plan and assurance disposition | P0-06–P0-09 |
| P0-06 Commitment and address-length decision | P0-03, P0-05 | One internally consistent commitment/encoding design | Output/address/corpus |
| P0-07 Output/opcode/version allocation | P0-01, P0-04, P0-06 | Exact shared payment/change/reward format | VM, consensus, mining, services |
| P0-08 Signing preimage and witness | P0-03, P0-05, P0-07 | Canonical signer/verifier contract | Wallet, VM, offline signing |
| P0-09 Address/parser/cross-language contract | P0-03, P0-06, P0-07 | Exact destination representation and parser rules | Clients, services, invoice transport |
| P0-10 Resource and fee qualification design | P0-07, P0-08 | Measurement method, exact size model and provisional limits | Phase 1 calibration; release freeze |
| P0-11 Wallet/recovery and A-extension boundary | P0-07–P0-09 | Minimal versioned key/backup contract | B wallet and later A migration |
| P0-12 RPC/offline/service capability contract | P0-03, P0-08, P0-09 | Required identity/transaction fields and supported surfaces | Services and optional offline signing |
| P0-13 Reference corpus and review | Settled P0-03–P0-12 fields | Reviewed vectors and unresolved-evidence ledger | All executable qualification |
| P0-14 Reconcile specifications and hand off | P0-13 | One canonical implementation-ready contract | Phase 1 |
| P0-15 Close measured parameters before release | Phase 1 and mining/release evidence | Release-frozen contract and manifest | Public B launch gate |

P0-03, P0-04 and dependency/API research in P0-05 can proceed in parallel after the claim boundary. Commitment, address and output decisions are coupled and must converge before downstream byte-level implementations are approved. The selected upstream opcode map is a specific dependency, not a requirement to finish every upstream commit first.

### Parallel work and join conditions

| Lane | Useful work that can proceed | What blocks its dependent implementation | Concrete join result |
|---|---|---|---|
| Identity and release profile | P0-03 construction, trusted configuration and manifest schema | An undefined signing identity or circular genesis construction | One profile/identity mapping consumed by P0-08/P0-09/P0-12 |
| Eligibility and upstream allocation | P0-04 policy table and P0-07 opcode/version conflict research | An unresolved collision or ambiguous allowed monetary path | Exact policy/identifier table against the selected integration SHA |
| Cryptography and format | P0-05 API/RNG evidence; P0-06 commitment/encoding analysis | Unsupported required signer API, unresolved security claim, or incompatible digest/encoding | Joint suite/commitment/output/address/signing decision, with affected review scope |
| Recovery and client contracts | P0-11 backup/ownership invariants and P0-12 field/trust mapping | Final byte-dependent parsing/serialization waits for P0-07–P0-09 | Shared storage/client responsibilities, without a second signer or database |
| Corpus and evidence preparation | Schema, public test-key provenance, consumers and scenario inventory | Expected bytes cannot be marked frozen while their definitions are open | Revisioned deterministic vectors plus visibly provisional measurement cases |

Each lane uses the same normative draft and records its settled fields there. A receiving phase may start a settled slice after acknowledging its exact revision and prerequisites; P0-14 reconciles the complete implementation-ready handoff. Parallel work does not create separate competing contract versions. Final measured resource limits, final production genesis values and external review outcomes must not be invented to unblock a coding task.

For a blocked item, record the missing decision/evidence, its owner, the affected task IDs and independent work that can continue. The [team execution plan](../TEAM_EXECUTION.md) owns the broader staffing/join schedule. These substeps do not add work packages to the existing phase totals.

## 5. Detailed tasks

### P0-01 — Establish one source baseline and conflict map

1. Record the default-branch SHA and the exact selected implementation base, starting with the [D01 intake direction](../DECISION_REGISTER.md#d01--selected-source-baseline-and-integration-order). Inventory relevant changes in PR #18, PR #19 and PR #20 without assuming they are merged or compatible. This B dependency selection does not cancel or complete the separately assigned full selected synchronization scope.
2. Compare transaction/script versions, opcode map, covenant/payload behavior, hashing domains, serialization identifiers, mass calculations and wallet/dependency changes against that selected base.
3. Produce a small table of each relevant difference: source ref, adopted/rejected/deferred decision, dependent work and reason. Link the upstream owner's existing ledger rather than creating a second full migration ledger.
4. Reconcile the reported Toccata conflict before assigning a Qaspa opcode. [PR #19][src-spec] reports that its old `0xc4` candidate conflicts with `OpTxPayloadLen` in the upstream work and warns about the `0xc0` region. The [inspected master map][src-opcodes] alone cannot reserve a byte across branches.
5. Follow adopted differences into their consumers: transaction identity/serialization, validation caches, reward construction, mempool and native/WASM bindings. Record whether a source change alters the contract or only its implementation. Do not infer that the whole upstream branch must merge before this map can be closed.
6. Hand the selected SHA and unresolved collision rows to the protocol implementer and upstream owner. On a later base change, update only affected rows and use the change-impact rules in section 8 before transferring prior review or test evidence.

**Files to inspect:** `crypto/txscript/src/opcodes/mod.rs`, `crypto/txscript/src/lib.rs`, `crypto/txscript/src/script_class.rs`, selected upstream ledger/spec, workspace manifests and affected hashing/validation files.

**Exit evidence:** exact baseline table, acknowledged upstream disposition and a collision-free allocation decision or an explicitly unresolved blocker for P0-07. Do not make a permanent choice from an unmerged branch's assumptions. This task is complete as source mapping; an unresolved allocation still blocks the affected P0-07 implementation.

### P0-02 — State the exact claims and supported release profile

1. Define B as transparent PQ authorization with working payments/rewards/recovery. It does not claim receiver unlinkability.
2. Define first A as fresh private key-hash invoices over the exact released B format, verifier and relay policy. An incompatible construction is future scope.
3. State adversaries and limits: chain observers, malicious inputs/services, compromised endpoints/backups, replay across networks, resource exhaustion and secret-lifecycle risks. Distinguish cryptographic authorization from operational/economic network security.
4. Enumerate the initial supported signing/verification targets and minimum node hardware. CLI support does not imply Flutter, hardware-wallet, browser signing or every platform RNG is qualified.
5. State which assurance claim is intended and the evidence needed to make it. Retain the already accepted conditional recommendations; a platform API name or a parameter-set label is not proof of deployment assurance.
6. Distinguish a private qualification profile, an explicitly resettable testnet and the public monetary release. Specify which profile's data is disposable and what becomes immutable when public B funds exist; use the [compatibility rollback boundary](../UPGRADE_COMPATIBILITY.md#91-the-public-funds-boundary).

**Artifact:** claim/profile section of `PQ_PAYMENT_V1.md`, with each unsupported surface explicitly excluded or prevented from signing.

**Exit evidence:** implementers can identify the exact claim each required test supports. Reduced scope must not silently reduce an accepted security claim.

### P0-03 — Freeze Chain ID construction and genesis/network binding

1. Use the accepted explicit immutable Chain ID direction. Specify how its value is chosen, committed, serialized and associated with the independently reproducible genesis. Avoid a circular definition in which the identity requires a final genesis that itself contains the identity.
2. Define distinct production and qualification/development profiles, including Qaspa-specific seed/peer defaults, allowed address mappings and exact expected identity. The 8 Dec [RQ-19 source audit](../research/NETWORK_BOOTSTRAP_AND_ROUTING_RESILIENCE_2026-12-08.md#4-current-qaspa-source-audit--inherited-network-identitybootstrap-baseline) found inherited Kaspa Mainnet/Testnet DNS seed lists and identity defaults; do not treat those inherited entries as Qaspa release configuration. Changing a display HRP cannot create a new cryptographic replay domain.
3. Specify how P2P peer checks, RPC server information and wallet/miner/service configuration expose and verify the same Chain ID and genesis. The P2P identity check must run before address gossip, IBD or block relay; a matching network label, protocol version or HRP alone is not sufficient. Expected identity comes from trusted release/configuration, not automatic acceptance of an RPC's advertised identity. Identify which checks establish configured agreement and which depend on trusted-node assumptions; do not invent a new discovery service or PKI.
4. Define a stable public parameter manifest and deterministic genesis-generation inputs. Supply/emission/DAA and launch choices remain explicit product/consensus decisions, not values invented by a generic generator.
5. Define handling of unsupported custom networks and ambiguous HRP mappings: no inference of production identity, no silent default, no transaction signing until the expected identity is explicit.
6. Produce concrete qualification-profile constants and byte examples once the construction is selected. Final public-launch constants may be generated in P0-15 using that construction; their absence does not require a speculative production genesis or block unrelated implementation. Replacing a disposable test network must produce an explicit instance/profile change so retained clients cannot silently reuse incompatible assumptions.
7. Record the coupling: which genesis/parameter fields commit the Chain ID, which address fields identify its configured network, which signing bytes bind it, and which RPC/P2P consumers compare it. A changed suite or script definition does not silently inherit old vectors merely because its display HRP remains the same.

**Source surfaces:** [network identifiers][src-network], [genesis configuration][src-genesis], [network params][src-params], [RPC model][src-rpc] and [address prefixes][src-address].

**Exit evidence:** byte-level Chain ID/network-profile construction, concrete qualification identities, wrong-chain/configuration-conflict vectors and a reproducible manifest schema. Include negative Qaspa↔Kaspa Mainnet and Qaspa↔Kaspa Testnet peer tests proving rejection before address gossip/IBD/relay, independent of protocol-version mismatch. Cover the same expected identity through P2P, RPC, native, supported WASM/offline and online clients; missing or conflicting identity must prevent signing. Final public genesis artifacts are produced in the implementation/release phase; the construction cannot remain open when signing is implemented.

### P0-04 — Define strict-PQ eligibility for every monetary path

1. List ordinary outputs, change, miner payload destinations, accepted reward outputs, spent UTXOs, legacy direct-P2PK ML-DSA, classical signatures/stealth, generic ScriptHash, arbitrary scripts and unknown versions.
2. For each, state allowed/rejected status on B and the exact consensus boundary enforcing it. The shared compact approved template is the normal B path. Do not retain an old empty-context/unbound path under the same PQ claim.
3. Distinguish spendable monetary outputs and the exact no-premine genesis record. [The baseline genesis builder][src-genesis] creates a payload-bearing coinbase with no outputs; its metadata is not a spendable reward. [Current isolation validation][src-isolation] rejects zero-valued outputs; preserve that rule instead of inventing a zero-value exception. General data outputs are excluded unless a concrete B requirement and reviewed encoding/value/supply treatment are recorded. A invoices need no special data output.
4. Preserve development-network distinctions without allowing flags or inherited stealth defaults to weaken the production policy.
5. Place any activation-dependent rule in the proper contextual validation layer. [The isolation validator][src-isolation] explicitly warns about moving such checks to header context; [header-context validation][src-header] and [UTXO validation][src-utxo] must be considered alongside the VM.
6. Specify bounded rejection behavior for unsupported versions/templates. [The current VM][src-vm] has a forward-version success path; [mempool classification][src-class] is not consensus enforcement. Address this explicitly in the new Qaspa policy and its acceptance tests.
7. Map populated-input provenance and the actual `Full`, `SkipScriptChecks` and `SkipMassCheck` callers in [UTXO validation][src-utxo] at the selected base. State exactly which prior fact allows a check to be skipped and which current maturity/finality/sequence/UTXO checks must still run. Treat missing input data as missing context, not as authorization to infer a spend class from an address label.
8. Give Phase 1 the boundary table and defensive cases; give Phase 2 the miner-payload and accepted-reward rows. Require cached/fresh paths to agree and state how relevant reorg/acceptance changes trigger reconsideration. Keep existing validation layers instead of introducing a generic policy engine.

**Exit evidence:** complete allowed/rejected/explicit-nonspendable table, validation-placement and input-provenance map, and cases across transaction, block and coinbase boundaries. Include unsupported-version decisions, legitimate no-premine genesis construction, missing/stale prevout context and changed maturity/acceptance state. Review [coinbase construction/parsing][src-coinbase], not just the node's ordinary transaction-submission API. The case list is defensive qualification, not a bypass reproduction plan.

### P0-05 — Resolve the ML-DSA implementation and randomness contract

1. Pin the exact implementation and all transitive traits/features used by native verification, signing and supported WASM/offline targets. Record the migration from the inspected manifest/lockfile rather than assuming their version strings are identical.
2. At the baseline, [Cargo.toml][src-cargo] declares `ml-dsa 0.1.0-rc.2` and `signature 3.0.0-rc.5`, while [Cargo.lock][src-lock] resolves `ml-dsa 0.1.0-rc.7` and `signature 3.0.0-rc.10` for that dependency line. The [6 December stable-API intake](../details/PROTOCOL_BOUNDARIES.md#62-concrete-intake-and-platform-table) identifies `0.1.2` as the first candidate to qualify. Recheck its exact API/features, source and advisories at implementation time; this is not a blind upgrade or a claim about a future latest version.
3. Specify the context-aware hedged signing entry point, matching verification API and failure propagation. [Current signing][src-sign], [verification][src-verify] and [VM integration][src-vm] are the concrete surfaces to replace or adapt. No silent deterministic, empty-context or classical fallback is acceptable.
4. Identify the actual RNG construction, entropy source, platform behavior, required strength/assurance and available evidence for the intended claim. Separate key-generation entropy, signing randomness and deterministic test fixtures. Define fail-closed behavior and unsupported-platform reporting.
5. Review key serialization, secret copying, zeroization feature propagation and error-path ownership across wrapper and dependency. With W, freeze one new-B secret encoding and the [supported expanded-key import boundary](../details/WALLET_RECOVERY.md#33-key-material-format-and-dependency-transition); supply reconstruction and continuity fixtures to P0-11 before wallet schema implementation. Reconcile already proposed PR #19 hardening rather than duplicating or discarding it accidentally.
6. Record required upstream conformance/invalid-input vectors, relevant errata/advisories and independent review disposition. Do not implement custom lattice arithmetic to avoid a dependency/API decision.
7. Keep randomized key generation/signing separate from deterministic consensus verification. The verifier uses the frozen public inputs and must not consult an RNG, local clock, invoice service or wallet state. Qualification compares verification outcomes for valid and invalid inputs on each supported target; it does not require two production signatures to have identical bytes.
8. Return a concrete outcome for each target: supported API/features with evidence, explicitly unsupported target, or a named unresolved assurance blocker. An implementer may resolve API/build details within the accepted direction; a lower security claim or changed suite requires a researched material decision. Do not leave all dependency questions in an unassigned review box.

**Exit evidence:** pinned dependency/API/feature matrix, platform RNG evidence or explicit assurance gap, exact wrapper contract and review scope. If the accepted target cannot be achieved, bring the concrete alternatives and impact to the owner before changing the claim.

### P0-06 — Resolve commitment construction and destination encoding together

1. Define the canonical public-key bytes and validation procedure before hashing. State whether suite/chain/domain data belongs in the commitment input, how it is serialized, and why. Domain separation cannot be an unspecified string chosen independently by each client.
2. Close the [D03 security cases](../DECISION_REGISTER.md#d03--commitment-security-address-encoding-and-length): fixed honest destination versus chosen collisions, actual accepted key/signature space, multiple distinct targets, key exposure/reuse, seed/derivation entropy and signature alternatives. State the resource model and limitations of any estimate. Do not assign a NIST category to a digest solely from its length or equate collision and preimage properties.
3. Compare the current 32-byte candidate with a larger commitment only where the analysis warrants it. Evaluate output size, coinbase encoding, witness/fee implications, address length and every client parser together.
4. Account for the accepted standard Bech32m constraint: [BIP 173][src-bip173] specifies a 90-character maximum and [BIP 350][src-bip350] retains it. A 64-byte payload needs at least 103 base32 symbols before overhead. A full Chain ID plus 32-byte commitment also exceeds that budget. Neither a silent truncation nor an undocumented length extension closes the gap.
5. Prefer the accepted compact destination format if the reviewed commitment meets the security target. If a larger commitment is required, prepare the concrete encoding/security tradeoff and obtain the material product decision before genesis. Do not invent a second hash layer simply to hide an oversized payload.
6. Match the exact hash parameters/input to executable script/opcode semantics; the historical raw `OP_BLAKE2B` template does not implement an added domain prefix automatically. Recompute output/witness/resource assumptions if the reviewed construction changes. Put the selected property, formula, model, rationale, reviewer disposition and canonical vectors in the existing normative artifact/corpus. Record accept, revise with a specified reason, or reject with a concrete alternative; an unassigned request for review is not closure.

**Exit evidence:** one approved commitment formula and one address layout that can actually encode it, with exact lengths and test vectors. `32 or 64 bytes, decide later` is not implementation-ready.

### P0-07 — Allocate the shared output, opcode and version identifiers

1. Choose the reviewed encoding against the selected post-sync opcode map: the accepted distinct Qaspa verifier/template is preferred; a dedicated script-version contract is an alternative only when it resolves a concrete collision or validation issue.
2. Freeze exact output bytes, suite/version mapping, witness expectations, static and runtime sigop accounting and normal payment/change/reward use. There is no separate invoice-only output in first A.
3. Define the treatment of every inherited path under P0-04. Do not globally redefine an opcode used by another retained network or silently change historical serialized meaning.
4. Preserve serialized [ScriptClass identifiers][src-class] and [address-version identifiers][src-address]. New variants must not shift existing Borsh values; fixture tests must assert the exact mapping.
5. Recompute compact output length and confirm the candidate fits [coinbase payload/parameter constraints][src-coinbase]. Source inspection establishes a size constraint; real coinbase/maturity/spend proof belongs to the mining implementation phase.
6. State how the output's identifier selects exactly one suite/verifier and how the address maps to it. Review all consumers together before freezing: builder, classifier, verifier, reward parser/construction, relay, wallet and service decoder. A locally renamed enum or UI field is not a second protocol version.

**Exit evidence:** exact byte allocation and cross-branch collision disposition, ordinary/change/reward script fixtures and a list of required parser/build/validation sites. A candidate name or unused byte in an older tree is not a reservation.

### P0-08 — Freeze signing preimage, context and witness semantics

1. Define the canonical preimage field-by-field: chain identity, suite/domain/signing version, transaction version, prevouts, amounts/scripts, input position/context, sequences, sigop data, outputs, lock time, subnetwork/payload and sighash mode as applicable. Specify byte order, lengths and omitted/hashed-field behavior for every supported mode.
2. Reconcile these rules with [the current sighash implementation][src-sighash] and [hash-domain definitions][src-hashers]; do not copy a generic hash and assume its inherited function name establishes replay protection.
3. Define the fixed application context and distinct signing-hash domain. Keep Chain ID in the signed message; the context string alone does not identify the chain. Record the standardized external interface and exact application-prehash construction under [protocol assurance §6.1](../details/PROTOCOL_BOUNDARIES.md#61-distinct-constructions-and-claims); do not let consumers independently choose pure/HashML-DSA or low-level internal APIs.
4. State supported sighash modes at consensus and wallet boundaries. A narrow wallet default does not automatically prohibit other consensus modes. Retain only modes actually required by the selected B contract; do not add options for imagined future applications. Each permitted mode requires complete binding vectors, including its omitted-field behavior; unsupported combinations fail explicitly.
5. Specify witness item order, minimal/canonical encodings, signature-type byte, key/sig validation and exact lengths. Every verifier target must interpret the same bytes.
6. Distinguish deterministic known-answer fixtures from production hedged signing. Live signatures need not be identical; the canonical preimage and verifier behavior must agree.
7. Freeze transaction ID and full-hash coverage separately from signing-message coverage. [Baseline transaction hashing][src-tx-hash] excludes signature scripts, sigop counts and mass commitment from non-coinbase ID, while full hash and coinbase handling have their own rules. Preserve the selected upstream behavior unless a concrete reviewed B requirement justifies changing it; first A cannot change it. Supply fixtures for an unchanged unsigned payment with valid alternative hedged signatures and for the finalized identifier/full-hash relationship.
8. Write a small field-dependency table: which changes affect the signing preimage, transaction ID, full hash, resource calculation or only display metadata. [Transaction objects][src-tx] cache their ID; [sighash helpers][src-sighash] cache transaction-derived subhashes. Specify immutable lifetimes and required recalculation after draft mutation so signers do not carry stale hashes into final serialization.
9. Specify complete verification inputs and reuse conditions, including the actual prevout script/amount and the chain/suite/context-bound message. A transaction ID alone cannot certify a witness. Review any existing optimized verification path; add no PQ signature cache unless a measured need justifies it. Cached and fresh execution must give the same result under identical inputs/rules.

**Exit evidence:** full preimage examples with intermediate hashes, ID/full-hash field coverage, immutable-input/reuse rules, valid verification cases and wrong-chain/context/suite/version/serialization/mode cases. Include conflicting prevout data, transaction mutation and supported single-/multi-input shapes. The verifier's result is deterministic even when signing uses fresh randomness. No production code is enabled against an unfinished signing domain.

### P0-09 — Freeze address construction and parser behavior

1. Write the exact codec, separator, HRP rules, payload layout, suite/version mapping, checksum variant, length budget, case and canonical padding behavior. The [current eight-symbol-checksum codec][src-codec] must not be relabelled Bech32m.
2. Define a configured mapping from each supported destination network to expected Chain ID/genesis, with actual identity verification before signing. That mapping is not itself cryptographic authentication. Address-only fallback is allowed only when the intended network is unambiguous.
3. Make constructors and decoders validate lengths and supported combinations in release builds. Do not rely on [Address::new debug assertions][src-address] or accept a malformed internally constructed address because a UI validated another string earlier.
4. Freeze address-to-script and script-to-address behavior across Rust, WASM/JavaScript and participating Go/Python services. Avoid needless reimplementations where the component can consume validated opaque fields.
5. Keep optional invoice amount/expiry/labels outside this B destination. A later invoice wraps the already supported destination without changing its interpretation.

**Exit evidence:** shared valid/invalid corpus and parser responsibility table, including unknown versions, ambiguous networks, padding, mixed case, checksum variant and oversized inputs. Generic Bech32m encoding does not import Bitcoin SegWit semantics into Qaspa.

### P0-10 — Specify resource accounting and the calibration closure

1. Derive exact output/witness/input sizes from P0-07/P0-08, including push framing, signature type byte and transaction serialization. Keep element limits distinct from whole-script, transaction and block limits.
2. Define the contextual class check used by mempool policy. [Current standardness][src-mempool] rejects nonstandard outputs and caps the whole signature script at the element limit. A new class must be supported correctly, not admitted by a global policy relaxation.
3. Map node mass, wallet unsigned estimation, dust, change/send-all and fee selection to the same specified quantities. Distinguish canonical field/witness bytes, deterministic consensus-meter size and actual transport bytes; they need not be equal. Reconcile compute/transient/storage dimensions and the active generator's incremental helpers with actual script plurality and core formula branches. Specify missing-prevout handling before class-dependent admission. Use the [source-backed measurement recipe](../details/PROTOCOL_BOUNDARIES.md#8-resource-budget-and-transaction-shape-closure).
4. Define minimum-hardware verification/serialization benchmarks, realistic multi-input/change/reward shapes and per-transaction/block/mempool resource budgets. Include supported-target differences and the cost of rejected malformed data at a defensive acceptance level.
5. Record which values are fixed by serialization and which depend on measurements. The candidate 4,000-byte PQ / 2,500-byte legacy policy is conditional on the final witness and safe contextual classification; it is not frozen by this plan.
6. Assign Phase 1 to produce measurements and update the normative resource table before release. First A must remain inside the resulting released B contract, including standardness; it cannot depend on a new relay cap.
7. Mark each candidate with its derivation, measurement method, target hardware/build features, proposed acceptance bound and calibration owner. Size constants derived from settled bytes can close before performance measurements; a safety/performance bound needing executable evidence stays provisional. A fee or admission result calculated with missing/stale prevout context is not a final result.
8. When calibration changes a bound, enumerate affected wallet estimates, relay, block-template and consensus consumers. Update only dependent fixtures/gates and preserve the old candidate's results as historical evidence. Do not require a full live network before constructing the implementation needed to measure it.

**Exit evidence:** independently checked size worksheet, benchmark method, candidate parameter table and explicit closure owner. Phase 0 may complete the implementation design with provisional measured values; final G0 release PASS cannot.

### P0-11 — Define the minimal key/backup contract needed in B

1. Specify stable key-record identity, chain/suite/destination association, encrypted-secret reference and version/derivation metadata. Consume P0-05's explicit material kind/version/length, reconstruction API and supported import policy using [wallet recovery §3.3](../details/WALLET_RECOVERY.md#33-key-material-format-and-dependency-transition). B ordinary receive/change/reward keys use the same ownership mechanism that A will reuse; freeze that interpretation before dependent P1 key-storage/export implementation. Independent storage inspection and atomic-write work can proceed.
2. Define durable-save-before-exposure, encryption boundary, backup contents, corruption/wrong-password behavior and supported restore/downgrade semantics using the [existing storage abstraction][src-storage]. Phase 1 owns the required atomic-write implementation.
3. Use the accepted shared bounded inventory of independently generated, durably encrypted and recovery-covered keys for B receive/change/reward and later A. Verify the configured independent recovery copy before allocating a key; persist allocation before exposure/use. Local atomic durability and independent backup coverage are different guarantees. A seed or backup predating key generation cannot recover those later independent keys.
4. Reserve only the concrete local extension A needs: invoice metadata referencing an ordinary key/destination and canonical outpoints. Do not build a generic plugin schema, new database or on-chain invoice registry.
5. Define wallet open/version behavior and a minimal recoverable transition only if the persisted representation actually changes; otherwise record that no migration is required. Existing B keys and funds survive without a replacement wallet or compulsory UTXO sweep. A receives new invoice keys through the same storage/backup machinery.
6. Define restore behavior for stale or missing allocation metadata: keep and scan every covered key, including unpaid keys; retire uncertain inventory from new allocation rather than infer it is unused from chain silence. New operations use a fresh covered batch. Preserve supported operations using existing keys; exhaustion blocks new key exposure or sends needing uncovered change, not ownership of existing funds.
7. State the evidence boundary: verified batch backup, later receive/change/reward use, loss of the working copy, clean restore and a real spend. Existing covered unused inventory can serve A without a redundant backup merely for the feature update. Detailed atomic-write, writer coordination and backup implementation remain in Phase 1.

**Exit evidence:** small schema/backup contract and populated-wallet migration scenarios, linked to the [upgrade invariants](../UPGRADE_COMPATIBILITY.md#3-invariants-carried-across-the-release-boundary). Detailed wallet implementation and its LOC belong to Phase 1; invoice-specific additions belong to the A phase.

### P0-12 — Define client, service and optional offline capabilities

1. Specify required B RPC identity fields and their versioning; identify the corresponding [RPC model][src-rpc] and transport consumers. A version string or `isSynced` cannot substitute for expected chain identity.
2. Define the minimum public transaction/output fields needed by explorer/indexer/API: class/version, commitment, amount, outpoint and acceptance/spend/reorg state. Private invoice ownership and labels are not required public fields.
3. If [PSKT/offline signing][src-pskt] is in the selected release profile, require exact chain/suite/signing context, populated prevout data, amounts/fees and change verification. Specify trusted-input assumptions and unsupported-field rejection.
4. Declare optional hardware/airgap/platform support honestly. Unsupported signers must fail clearly instead of selecting a legacy or empty-context path; no extra device framework is required for B.
5. Define the address-only path for a B wallet paying an A recipient, including visible amount/network confirmation and the limits of invoice metadata enforcement.
6. Map transaction ID, full hash and canonical outpoints into the actual RPC/service fields. Require exact atomic-unit amounts, acceptance/reorg semantics and declared history coverage; do not have an indexer treat a new randomized witness or a repeated notification as a second credited payment. Keep invoice IDs/labels outside the required public chain data.

**Exit evidence:** concrete field/version/capability matrix and positive/negative contract vectors for every supported surface. A declaration of library support is not end-to-end signer support.

### P0-13 — Construct and review the canonical corpus

1. Use one schema with a corpus version, protocol revision, test network identity, suite/template IDs, canonical inputs, expected serialized fields/intermediate hashes and expected outcome/error class.
2. Include ordinary payment, change and reward-destination encodings; witness verification; address round trips; chain/context binding; supported sighash modes; exact enum identifiers; size boundaries and unsupported-format rejection. Include fresh distinct keys without any A-specific on-chain metadata.
3. Store deterministic public fixtures and disposable test seeds only where needed, with generation provenance and independent review. Do not freeze values obtained solely by calling the implementation being tested.
4. Distinguish parser/VM fixtures from full transaction/consensus/mempool/reward cases. A fixture existing in JSON does not mean its executable gate has passed.
5. Specify the consuming tests for Rust and each genuinely independent language implementation. Cross-language encoding checks cannot be replaced by each language round-tripping its own different bytes.
6. Arrange a focused independent review of the unresolved cryptographic and protocol decisions. Record findings, disposition and exact reviewed revision. Avoid presenting an unassigned “review later” box as completed assurance.
7. Add the missing cross-layer cases explicitly: no-output genesis versus monetary reward policy, exact transaction ID/full-hash coverage, deterministic verification with randomized signing, context/prevout changes, cached/fresh equivalence and release-mode constructor/parser agreement. Each case names the rule and consumer that must assert it. Do not add an unsupported sighash mode just to populate a test matrix.
8. Separate deterministic contract vectors from candidate resource measurements and deployment scenarios. Pin the exact inputs and rule revision; show a failed/blocked consumer as such. A JSON schema check proves structure, not cryptographic correctness, consensus acceptance or readiness to launch.

**Exit evidence:** machine-validated corpus/schema, reviewed expected values, a consumer map and a remaining-evidence ledger. Phase 1 owns executable harness integration and runtime results.

### P0-14 — Reconcile all specifications and hand off

1. Update the canonical normative spec from the resolved decisions and link the product plan to it. Retain old research as historical material, clearly subordinate where it conflicts.
2. Align PR #19's inherited Genesis-invoice wording with B foundation / A invoice scope. Distinguish its existing legacy VM PoC and hardening changes from the new production contract. Do not claim that a PoC covers final chain-bound verification or relay.
3. Reconcile the older ML-KEM design by explicitly deferring it; first A uses the accepted private key-hash invoice. Shared B commitment/signing choices still close now.
4. Give each downstream owner the exact spec/corpus revision, files to change, failure cases and release applicability. Preserve separate PR #18/#20 ownership and avoid duplicate implementations.
5. Record an implementation-ready checklist with no unresolved deterministic byte/semantic decision. Assign remaining measured evidence to the phase that produces it, with its release gate.
6. Use a small handoff receipt in the existing spec/PR: task IDs, selected source SHA, normative/corpus revision, settled fields, provisional measurement rows, required cases, receiving owner and acknowledgement. The receiver names its affected files and first integration slice. This prevents parallel teams from implementing different draft defaults without introducing a new workflow service.
7. Distinguish an unresolved release artifact from an unresolved format: final production genesis values may await the release phase under a fixed construction; a missing signing-domain serialization, suite mapping or allowed-output decision blocks its dependent implementation now. Required independent review may run alongside development, but outstanding material findings block public enablement.

**Exit evidence:** one coherent contract, traceable task/phase ownership and concrete unresolved-evidence entries. The owner does not need to reapprove unchanged accepted recommendations.

### P0-15 — Close the release freeze with measured evidence

1. Consume Phase 1's compiled implementation, cross-language vectors, true relay/payment/recovery evidence and resource calibration; consume mining-phase reward/maturity/ASIC evidence and release-phase genesis/parameter reproducibility.
2. Replace provisional measured values with reviewed final values, regenerate affected vectors, and rerun affected gates at the exact release candidate SHA. Do not broaden unrelated tests without a concrete dependency.
3. Verify the released contract already accepts ordinary fresh-key destinations and spends that first A will use. B does not need the full invoice UI before launch, but it does need the shared format, signer, relay and storage foundation.
4. Record required independent-review completion/disposition and pin the normative spec, corpus, genesis, Chain ID, parameters and build checksums in the release manifest.
5. Confirm the B-to-A boundary: first A uses unchanged B validation and normal relay; an incompatible future feature is separately scoped.
6. Compare the selected integration SHA with P0-01's reviewed baseline and reconcile every relevant intervening change. Bind review disposition and results to the final contract, not just an earlier branch name. Apply section 8 to any changed field or implementation assumption; do not rerun unrelated work without a dependency.
7. Preserve the qualified B binaries/configuration and a populated test-state manifest for later A upgrade evidence. Record the public-funds point of no return and the compatible repair/feature-disable procedure; a new genesis or forgotten new keys are not rollback options after monetary launch.

**Exit evidence:** release-frozen manifest and G0 evidence linked to downstream gates. Public launch still follows the established product/repository decision; this document does not perform that action.

## 6. Source files affected by the eventual implementation

These paths were inspected or verified at the stated baseline. They are implementation surfaces, not claims that every file needs a change. Keep edits minimal and extend existing boundaries before creating new abstractions.

| Area | Existing paths | Expected implementation responsibility |
|---|---|---|
| Network/genesis | `consensus/core/src/network.rs`, `consensus/core/src/config/genesis.rs`, `consensus/core/src/config/params.rs` | Exact identity, generated genesis/parameters and selected network policy |
| Destination and codec | `crypto/addresses/src/lib.rs`, `crypto/addresses/src/bech32.rs` | Validated constructor, supported address version, canonical encoding and network mapping |
| Script contract | `crypto/txscript/src/standard.rs`, `crypto/txscript/src/script_class.rs`, `crypto/txscript/src/opcodes/mod.rs`, `crypto/txscript/src/lib.rs` | Shared compact template/class/verifier and version-policy integration |
| Signing domains | `consensus/core/src/hashing/sighash.rs`, `crypto/hashes/src/hashers.rs` | Canonical chain/suite/context-bound transaction hash and fixtures |
| Transaction identity and reused data | `consensus/core/src/hashing/tx.rs`, `consensus/core/src/tx.rs`, existing sighash/validator call sites | ID/full-hash field coverage, finalization, authoritative populated inputs and safe lifetime/revalidation of reused results |
| ML-DSA wrapper/dependencies | `crypto/mldsa/src/sign.rs`, `crypto/mldsa/src/verify.rs`, `Cargo.toml`, `Cargo.lock` | Reviewed APIs/features, randomness, exact dependency compatibility |
| Consensus eligibility | `consensus/src/processes/transaction_validator/tx_validation_in_isolation.rs`, `tx_validation_in_header_context.rs`, `tx_validation_in_utxo_context.rs` in the same directory | Properly placed allowlist/version/activation checks across creation and spending |
| Rewards | `consensus/src/processes/coinbase.rs` | Miner payload and accepted reward-output eligibility under the same contract |
| Relay | `mining/src/mempool/check_transaction_standard.rs` | Context-aware class policy, size/dust rules and unchanged A relay support |
| Wallet and offline boundary | `wallet/core/src/storage/mod.rs`, `wallet/core/src/storage/local/mod.rs`, `wallet/pskt/src/lib.rs` | Existing storage and optional offline integration; detailed files selected in wallet phase |
| RPC/client contract | `rpc/core/src/model/message.rs` | Versioned exact identity and capability fields, followed through transport consumers |

New production modules are justified only when a concrete responsibility needs isolation; their names are selected during implementation. This plan does not require a new consensus framework, generic suite registry, alternate wallet database or invoice VM.

## 7. Estimates, scores and stop conditions

Scores are subjective planning judgments, not security proofs or release-readiness ratings. Higher complexity means harder work; reliability assumes correct implementation and required review; confidence measures current source/design evidence.

| Work package | Complexity | Reliability target | Confidence | Estimate and accounting |
|---|---:|---:|---:|---|
| Baseline/identity/policy/specification closure | 7 | 9 | 8 | Approximately 150–300 handwritten specification/decision lines; no production LOC |
| Cryptographic/encoding/signing compatibility decisions | 9 | 9 | 7 | Approximately 200–350 specification/decision lines; external review effort is not represented by LOC |
| Shared public fixture schema/corpus definitions | 7 | 9 | 7 | Approximately 150–350 handwritten fixture/schema/helper lines, excluding long generated byte blobs |
| Downstream executable consumers and production implementation | Owned by later phases | Defined by their gates | Re-estimate after first slice | Counted in Phase 1/mining/service/A estimates, never added again here |

The three Phase 0 work groups (covering tasks P0-01–P0-15, which count as 15 of the 49 work packages) partition the future artifacts: **350–650 specification/decision lines plus 150–350 fixture/schema/helper lines, or roughly 500–1,000 changed handwritten lines in total**, with estimate confidence **6/10**. No shared production code is counted here. These are planning estimates for future closure artifacts, not the line count of this expanded plan. Re-estimate after the commitment/address/opcode decisions. A calendar launch estimate cannot be inferred from LOC or from the duration of external review.

Stop only the affected dependent work when an exact encoding, qualified signing API, security claim or consensus allocation is unresolved. Continue independent source mapping, recovery planning and service contract work. A CI queue is not a technical design decision and is not a reason to repeat workflows without cause.

The following cannot be deferred from B to A: chain identity/signing domain, final commitment/output/address format, strict-PQ eligibility, usable signer/recovery, compact reward authorization, real relay/fee/resource support and the required assurance for B's claim. Invoice transport, per-invoice local state, reuse UX and its additional privacy review can be deferred.

## 8. Contract change and requalification rules

The implementation-ready and release-frozen checkpoints name exact revisions. A changed file does not automatically invalidate all evidence, but a green result against different semantics is not evidence for the new candidate. Maintain one short change-impact entry in the normative decision ledger; use ordinary repository diffs and the existing qualification records rather than building a contract registry.

### 8.1 Ordered response to a changed assumption

1. Identify the changed rule or implementation dependency, old/new revisions and reason. Classify it as normative bytes/semantics, resource policy, implementation-only behavior, recovery schema or a nonfunctional correction.
2. List actual consumers and affected task IDs. Explain whether the change touches the selected security claim, supported target, network identity or public-funds boundary. Link source evidence instead of inferring impact from a filename alone.
3. Mark only dependent review/vector/runtime evidence stale. Preserve the old result with its original revision, and assign the replacement evidence and owner. Do not silently change expected fixtures to make a mismatch disappear.
4. Resolve the change within accepted technical direction when possible. Escalate a concrete security/product tradeoff only when it changes that direction; give the owner a researched choice and consequences. Routine API fixes and test corrections do not need renewed approval of B-first/A-later.
5. Reissue the affected spec/corpus section and handoff receipt. Consumers acknowledge the revision before their integration result is accepted. Reopen the necessary gates, then close them with the resulting implementation/artifact SHAs.
6. If B has already launched, first test the proposal against its released contract. A consensus/relay incompatibility cannot be repaired by editing the old B manifest or weakening the first A gate. Keep the compatible invoice slice and move the incompatible idea to separate future scope.

### 8.2 Minimum impact map

| Changed item | Reopen at least these definitions | Evidence that must follow the actual change | Work that need not be repeated automatically |
|---|---|---|---|
| Chain identity/genesis construction or trusted network mapping | P0-03, relevant P0-08/P0-09/P0-12, release manifest | Wrong-chain/configuration checks, address/signing consumers, reproducible identity/genesis; peer/service checks if their fields change | Unrelated UI layout or storage implementation when its persisted fields/assumptions are unchanged |
| Suite, commitment, script/address version, opcode or witness grammar | P0-05–P0-09 and affected P0-04/P0-10/P0-11 | Required cryptographic review, canonical vectors, all monetary/reward paths, address/native/WASM/service agreement, changed size/fee/resource measurements and recovery metadata interpretation | Optional platforms excluded from the release profile; unrelated service features |
| Signing preimage, context, accepted sighash modes or transaction-ID/full-hash coverage | P0-08, relevant P0-05/P0-12/P0-13 | All supported signers/verifiers, mutation/reuse cases, RPC/outpoint/accounting consumers where identifiers change; byte/cost-dependent policy evidence | Address codec cases if the destination bytes/mapping and suite are unchanged |
| Resource bounds, mass/dust/fee model or admission policy | P0-10 and any consensus-field definition actually affected | Wallet/node calculator agreement, relevant normal/boundary transaction shapes, relay/block-template behavior and measured hardware budget | Cryptographic construction review if signing/authorization inputs and assurance assumptions are unchanged |
| Library/compiler/feature upgrade with intended unchanged contract | P0-05 and selected build/target matrix | Known-answer/invalid-input and cross-target agreement, API/RNG/secret-handling review, performance evidence if cost changes; broader scenarios only when affected | Entire service/UI suite absent a changed public contract or concrete integration risk |
| Wallet key/backup schema or A-only local metadata | P0-11 and the responsible wallet phase | Atomic/restart/restore/downgrade and covered-key loss/restore scenarios; prove unchanged generated transaction contract | Genesis/reindex/network activation; new consensus vectors when no consensus field changed |
| Pure prose, navigation or diagnostic wording | Affected explanation and traceability | Review that no rule, claim or required case changed | Runtime gates with unchanged behavior |

This is an impact floor, not permission to omit a demonstrated dependency. For example, a library upgrade that changes accepted key parsing is a contract change, even if advertised as maintenance; an address-only correction can still require wallet/service parser tests. Conversely, changing a comment does not justify replaying hardware qualification.

### 8.3 Completion and handoff acceptance

P0-14 is ready when deterministic definitions and concrete qualification-network vectors are internally consistent, downstream owners have acknowledged them, and every remaining measurement/review item has an explicit release gate. P0-15 is ready only when those release-applicable items are closed at the final candidate, the production identity/parameter manifest is reproducible, and required review findings have a recorded disposition.

For either checkpoint, the record must let a different implementer answer: which version is authoritative, which target/profile is supported, which facts are provisional, what can be implemented now, what test establishes completion, and who consumes the result. A table of intentions without expected observations is not a handoff. No new runtime switch, activation framework or user migration is created by this documentation process.

[src-spec]: https://github.com/qaspa-org/qaspa/blob/3696ea1683149d370ec1a84a90e84235a77f0592/docs/plans/PQ_STEALTH_RECEIVE_V1.md
[src-opcodes]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/crypto/txscript/src/opcodes/mod.rs
[src-network]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/core/src/network.rs
[src-genesis]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/core/src/config/genesis.rs
[src-params]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/core/src/config/params.rs
[src-rpc]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/rpc/core/src/model/message.rs
[src-tx-hash]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/core/src/hashing/tx.rs
[src-tx]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/core/src/tx.rs
[src-address]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/crypto/addresses/src/lib.rs
[src-codec]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/crypto/addresses/src/bech32.rs
[src-isolation]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/src/processes/transaction_validator/tx_validation_in_isolation.rs
[src-header]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/src/processes/transaction_validator/tx_validation_in_header_context.rs
[src-utxo]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/src/processes/transaction_validator/tx_validation_in_utxo_context.rs
[src-vm]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/crypto/txscript/src/lib.rs
[src-class]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/crypto/txscript/src/script_class.rs
[src-coinbase]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/src/processes/coinbase.rs
[src-cargo]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/Cargo.toml
[src-lock]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/Cargo.lock
[src-sign]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/crypto/mldsa/src/sign.rs
[src-verify]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/crypto/mldsa/src/verify.rs
[src-sighash]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/core/src/hashing/sighash.rs
[src-hashers]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/crypto/hashes/src/hashers.rs
[src-mempool]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/mining/src/mempool/check_transaction_standard.rs
[src-storage]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/wallet/core/src/storage/mod.rs
[src-pskt]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/wallet/pskt/src/lib.rs
[src-bip173]: https://bips.dev/173/
[src-bip350]: https://bips.dev/350/

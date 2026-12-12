# Tokens, Kaspa ecosystem compatibility and PQ prelaunch timing

**Date:** 12 December 2026. **Status:** owner-requested, non-normative research and recommendation.
**Inspected Qaspa baseline:** `64032f937d4bf467aea561afb1b565902d087b78` (`master`).
**Question:** what must be done before Testnet/Mainnet to keep future KRC20, KRC721 or KCC20 support practical, and can existing Kaspa communities migrate without weakening post-quantum ownership?

**Owner update, 13 December 2026:** the owner has now selected the bounded signed
native payload carrier before public B freeze and full genesis-history retention
on project launch/archive nodes. See the [MVP](../QASPA_MVP.md),
[implementation increment](../execution/CORE_FOUNDATION.md#owner-approved-payload-increment--13-december-2026)
and current [protocol contract](../../protocol/PQ_PAYMENT_V1.md). This supersedes
only this report's recommendation to defer the carrier; token engines, covenants
and bridges remain deferred. The inspected baseline and empty-payload source
findings below are historical, not the updated candidate's acceptance rules.
Admission revision 2 is distinct from unchanged signing format v1; old binaries
must not be mixed with the new candidate. This decision is not deployment or
release qualification.

This report records the token research and the owner's preference to postpone work that is not needed before launch. It recommends a bounded future path; it does not approve a new protocol, deployment, bridge, allocation, token standard, D-item, work package or release gate. The MVP, Decision Register and B-to-A compatibility contract remain normative. No runtime code, consensus rule or release requirement is changed by this document.

## 1. Recommendation

**Keep the current Stage B runtime scope. Token support is not a necessary pre-genesis feature. Record its current absence and future upgrade boundary now; implement it when there is a concrete product requirement.**

Qaspa's transaction model and canonical PQ signing message already contain payload fields. Their permitted current value is empty. No extra byte slot, dormant opcode, generic script exception or activation framework is required merely to preserve the possibility of future tokens. This source finding is stronger than a generic claim that a blockchain is extensible. [Q1] [Q2]

A future bounded PQ payload extension is a plausible smaller foundation for fungible tokens than importing the covenant stack. It would still change consensus acceptance: old B nodes reject the newly permitted transactions/blocks. It needs explicit activation, coordinated adoption and qualification. Calling it an indexer-only, wallet-only or automatically backward-compatible update would be incorrect.

Before Mainnet, the relevant choice is whether token issuance is important enough to justify that additional protocol scope now in order to avoid an early later protocol upgrade. With no concrete launch requirement, this report recommends deferral. The existing D19 future-change procedure is the place to retain the boundary; this report creates no token-specific launch blocker. [Q6]

**Do not promise that every token integration will be easy later.** Payload-based token tooling is a bounded candidate; native covenants and cross-chain bridges are substantially wider directions. Future designs can aim to preserve genesis, Chain ID, monetary history and valid old UTXOs, but that preservation must be proved by the selected upgrade, not inferred from this research.

## 2. What the three standards actually provide

| Family | Asset/application | Enforcement model | Current Qaspa strict-PQ support | Reusable starting point |
|---|---|---|---|---|
| KRC20 | Fungible tokens | Token engine/indexer interprets accepted L1 operations and maintains application state | Not implemented as an integrated token product; current ordinary PQ shape rejects its direct payload carrier and legacy P2SH carrier | `kasplex/go-krc20d`, selected Kiwi SDK components |
| KRC721 | Non-fungible collections and individual items | NFT indexer applies collection, mint and ownership rules to inscriptions | Existing carrier/sender parser is classical and incompatible with the compact PQ-only profile | `Nacho-the-Kat/krc721-protocol`, original `aspectron/krc721` |
| KCC20 | Fungible tokens with covenant composition | L1 covenant program enforces lineage, authority and token conservation; indexers expose discovery/history | Required covenant transaction/state/VM additions are not present in the inspected profile | Final KCC specifications and `argent-lang/kcc20-reference` |

KRC20 and KRC721 are not automatically delivered by copying a full-node repository. KCC20 is a native L1 covenant convention, not ERC20/EVM or an obligatory L2. In an overlay, acceptance of the carrier transaction is not proof that its token operation was valid. In a covenant system, the selected program and consensus rules validate its transition. [E1] [E3] [E5]

Modern KRC20 has an optional direct-payload route as well as the older P2SH commit/reveal route. Kiwi's 27 April 2026 changelog adds `deployByPayload`, `mintByPayload` and `transferByPayload`; existing methods retain their earlier transport. Do not base new Qaspa planning solely on old inscription tutorials. [E2]

## 3. Verified Qaspa constraints and useful existing surfaces

### 3.1 Current permitted transaction shape

At the pinned baseline, `pq_payment_signing_message` requires version 0, native subnetwork, zero gas, empty payload, compact PQ previous/current outputs and the supported input/output limits. The strict-profile isolation validator independently rejects nonempty ordinary payload and output classes other than `PubKeyMLDSAHash`. The candidate specification agrees. [Q1] [Q2] [Q3]

The signature message already appends payload length and payload bytes after the current empty-payload check and binds a nonzero Chain ID. This is an existing serialization surface, not active permission to carry application data. The PQ signer is distinct from inherited classical signing; classical sighash support is not evidence that a PQ feature is qualified. [Q1]

Current strict PQ spends also select the compact PQ execution route. Generic P2SH helpers remaining elsewhere in the repository do not make their outputs valid in this network. Re-enabling generic or classical paths just to run an upstream launcher unchanged would contradict the intended monetary authorization policy. [Q2] [Q3]

### 3.2 Covenant adoption was explicitly deferred

The inspected output and UTXO structures have no covenant binding or `covenant_id`. The selected-upstream ledger records KIP17, covenant-ID/SeqCommit, covenant introspection and their client/RPC companions as deferred bundles. Older introspection helpers do exist; they are not the complete newer covenant mechanism. [Q4] [Q5]

Consequently KCC20 requires coordinated consensus, serialization/storage, RPC/client, wallet and PQ-authority work. It is not enabled by importing a token contract or changing an endpoint. The historical ledger also records opcode/schema conflicts, so a monolithic upstream transplant is not a safe integration plan. [Q5]

### 3.3 Ingestion capability is not absent

Qaspa already has a V2 accepted-transaction RPC surface and optional input UTXO data; converters expose previous amount/script and, when requested, address information. The service has removed/added-chain handling. Do not infer an absent capability merely from the older empty input-verbose model. [Q8]

The future adapter must demonstrate that its exact endpoint, schema and verbosity return authoritative previous outputs and accepted ordering for the selected PQ profile. Source presence is not an E2E qualification, but it avoids inventing a new RPC subsystem as a launch prerequisite.

The existing service indexer stores native transactions, inputs, outputs and payload; that storage is not a token ledger. Token state, operation rules and recovery remain a separate future application responsibility. [Q9]

## 4. Timing: what must happen before each milestone

| Milestone | Appropriate work now | Work that can wait | Boundary |
|---|---|---|---|
| Disposable private rehearsal | State actual supported rules and candidate identity | All token features | Explicit reset/requalification; reset is not an in-place upgrade |
| Closed persistent shared pilot | Preserve its established lifecycle and participant state | All token features unless explicitly a pilot objective | Closed does not mean disposable; no silent reset |
| Public B-only Testnet | Qualify the near-final B candidate under separate Testnet identity and published test-fund/reset policy | Token carrier, token UI/indexer, NFT and covenant work | Do not claim token support; do not assume every public testnet may reset silently |
| Mainnet without launch-day tokens | Freeze actual B authorization/serialization and retain the existing future-upgrade procedure | Token runtime and product stack | Public funds/history are persistent; later changed validity requires an explicit protocol upgrade |
| Mainnet with a firm requirement for tokens without an early consensus upgrade | Select and qualify the minimum sufficient PQ carrier before launch, first on Testnet | Unrelated covenant/L2/bridge features | This is extra product scope, not a requirement inferred from possible future demand |
| Later token activation | Qualify the selected carrier, PQ authority, indexer/wallet and upgrade/recovery behavior | Other token families and unrelated programmability | Preserve valid existing funds/history; acknowledge old-node incompatibility with new transactions |

This follows the existing lifecycle split and D19 rather than adding another gate. Public Testnet qualification cannot stand in for a later, different Mainnet candidate: if the owner selects payload support before Mainnet, test that actual changed candidate first. [Q6] [Q7]

### 4.1 Choices worth preserving before public monetary history

- Keep immutable chain identity and network-bound authorization, explicit supported versions, and rejection of unknown/reserved semantics under the existing contracts.
- Preserve the existing future-change procedure: independent review, activation/compatibility rules, existing-funds behavior and wallet recovery.
- State honestly that no KRC/KCC compatibility, bridge, imported balances or token liquidity is delivered by the initial native-coin release.
- Keep Qaspa's own genesis/distribution independent. Later optional application tokens do not require copying Kaspa monetary balances into Qaspa genesis.
- Avoid promising that every future feature will work on unchanged B nodes.

These are existing-boundary/documentation implications. They do not require a new activation framework, token database, token registry, reserved token balances, arbitrary script allowance or preassigned token opcodes now. Token IDs, mint/transfer semantics and metadata rules can be fixed before first token issuance when that product is designed; they need not become native-genesis commitments.

### 4.2 Optional payload-before-Mainnet alternative

This alternative becomes reasonable if an identified first issuer or a concrete near-term token product makes avoiding an early protocol upgrade valuable enough. Its scope is bounded signed application data, resource/mass/fee policy, normal relay/mining acceptance and wallet construction. It does not imply a generic VM, EVM, all three token families or a bridge.

Costs include additional consensus surface, measurements and regression qualification before launch. Benefits include a usable carrier for later application software without changing that carrier's consensus semantics again. No exact LOC, deadline or total-cost guarantee is established by this read-only research.

### 4.3 First A must remain what was promised

First A is an invoice workflow over unchanged released B consensus/relay rules and binaries. A token consensus change cannot be hidden inside it. Activating tokens on the live chain before A could also invalidate the promise that those old B nodes remain usable, even if invoice transactions themselves retain their old format. [Q6]

The natural low-risk sequence is to qualify the promised B-to-A milestone before activating a separate token consensus change. If product priority changes that order, explicitly reconcile the deployed compatibility promise. Do not relabel rebuilt nodes or new activation flags as unchanged B. This is a consequence of the existing promise, not a new mandatory token roadmap gate.

## 5. Reuse-first implementation candidates, when selected

| Component | Useful existing work | Verified license declaration | Qaspa adaptation boundary |
|---|---|---|---|
| `kasplex/go-krc20d` | Token rules/engine, sequencing, storage, API and deployment | Root MIT license | Network/genesis/activation, address codec, exact RPC path, owner attribution and state recovery |
| `kasplex/sdk-kiwi` | Familiar operations and client integration | README declares MIT | Replace/qualify Kaspa-specific WASM, signer, addresses and endpoints; not a PQ signer drop-in |
| `Nacho-the-Kat/krc721-protocol` | NFT rules/state, servers, Rust/WASM clients | Workspace `Apache-2.0 OR MIT`; WASM component has ISC notice | Current classical P2SH envelope and owner extraction need a selected PQ carrier/authority profile |
| `kaspanet/kccs` | Final KCC1/KCC2/KCC20 specifications, ABI and vectors | Repository CC0-1.0 | Preserve honest conformance claims when changing authority or required behaviors |
| `argent-lang/kcc20-reference` | Token, public mint and receiving contracts, artifact examples, VM tests | Cargo declares ISC | Covenant substrate and complete PQ ownership/admin policy; network/wallet E2E remains separate |

These are source/manifest observations, not a license audit of all dependencies, assets or trademarks. Preserve notices and verify the exact selected components on adoption. [E1] [E2] [E3] [E4] [E5] [E6]

### 5.1 Recommended first candidate: KRC20-compatible application rules over PQ payload

Evaluate a small adapter around the existing token engine, not a new home-grown token platform. Keep useful JSON/API models and state machinery. Use a Qaspa-specific instance and history, and adapt its network assumptions. Retaining the engine's existing storage can be simpler than rewriting it just to match another service's database. This is a candidate for a bounded integration proof, not an already-qualified total-cost winner.

The current payload parser derives `from` from the first input's spent UTXO address. Wallet coin selection, fee funding and any input sorting must preserve that intended token owner; an arbitrary JSON `from` is not authority. Native coin change does not itself move an overlay token balance. Backup recovery must restore owned token destinations and reconcile their token history. [E1]

Kaspa-specific DAA activation values, classical address checks and state-download seeds must not leak into Qaspa defaults. Preserve accepted transaction order and deterministic token-rule execution; raw block arrival order is insufficient. Freeze only the actual selected token protocol version and economic rules when implementation is commissioned.

### 5.2 NFT and covenant work remain separate

KRC721's existing analyzer recognizes classical `OpCheckSig`/`OpCheckSigECDSA` sender forms. A working KRC20 payload adapter does not prove unchanged KRC721 support. Reuse NFT rules and APIs if needed, then qualify the chosen PQ carrier and announce compatibility at that actual layer. [E4]

KCC20 provides stronger native contract composition, but upstream authority includes Schnorr/ECDSA and mandatory borrowed-receive schemes with Schnorr dependencies. Even the hash-chain borrow mode includes a one-time Schnorr key/signature. A Qaspa PQ profile must be explicit; removing required modes or reinterpreting their IDs is not full upstream conformance. Do not claim that a PQ wallet makes an unchanged classical token contract PQ-safe. [E5]

The reference contracts' tests are offline VM/ABI tests, not live Qaspa deployment, wallet synchronization or an independent security audit. Treat them as reusable evidence and test material, not completed integration. [E6]

## 6. Compatibility and existing Kaspa assets

| Meaning of compatibility | Feasible direction | What it does not establish |
|---|---|---|
| Familiar operations/JSON/API | Reuse/adapt accepted specifications and models | Identical network or accepted authority |
| Reusable contracts/SDKs | Adapt execution/signing with explicit versioning | Unchanged bytecode or universal wallet compatibility |
| Wallet/explorer experience | Show native and supported application assets coherently | Native L1 enforcement of an overlay token |
| Same token brand/community | A project/community can recognize a destination deployment | Same balance, backing, liquidity or redemption rights automatically |
| Same existing source asset | Explicit transfer, migration or representation mechanism | Automatic portability from a code fork |

Asset identity must distinguish chain/genesis, selected standard/rules and concrete asset identifier. A ticker, name or copied metadata is not sufficient. This is a future wallet/SDK modeling rule, not a reason to add an asset registry before tokens exist.

### 6.1 Routes for a community to move

| Route | Destination result | Source result | Main implication |
|---|---|---|---|
| Redeploy a compatible application/token | New independent Qaspa token | Original remains | Lowers developer friction; no automatic transfer of holders or value |
| Snapshot allocation/airdrop | New allocation derived from recorded source state | Original balances remain | A copy/airdrop, not destruction or movement of the original asset |
| Voluntary project migration | Destination token recognized under explicit project/community rules | Burn, retirement, redemption or another disclosed transition policy | Needs proof/accounting and genuine recognition of continuity |
| Lock-mint or burn-mint bridge | Representation or transferred issuance under a bridge policy | Corresponding assets locked/burned according to the design | Ongoing source/bridge dependencies and supply/reorg responsibilities |
| Swap source KAS for native Qaspa coins | Native Qaspa coins obtained from a counterparty | Counterparty receives KAS | Exchange of two distinct assets, not inherited monetary supply |

These mechanism distinctions follow the public bridge literature; whether a particular source token supports the required locking, burning or verification is a separate engineering question. Do not assume all KRC20, KRC721 or KCC20 assets expose the same capabilities. [E7]

Project/issuer approval is needed to call a destination deployment an officially endorsed migration or carry the issuer's obligations. It is not a universal technical prerequisite for permissionless wrapping. For a decentralized asset, recognition may depend on its community/protocol rather than a single issuer.

**Recommended direction:** make compatible issuance and tooling practical first. Add voluntary migration for a specific project later if there is real demand and adequate source proofs. Do not make a general two-way bridge or historical snapshot part of Qaspa native genesis. A later application-level migration need not change native Qaspa issuance.

A migration snapshot can be selected later; it need not be fixed in the initial Qaspa genesis. A source balance snapshot does not by itself prove a destination PQ key or retire the source balance. Liquidity, listings and economic recognition do not move merely because technical balances have been reconstructed.

## 7. Post-quantum requirements for tokens and migration

### 7.1 Secure all authority paths

A token is not fully PQ-secured merely because its holder pays the network fee with an ML-DSA wallet. Evaluate spending, issuer/mint authority, administrative upgrades, freeze/recovery powers if present, allowances/delegation, listing/settlement, claim verification and any bridge custody or attestation. Choose the smallest relevant set; do not add such powers merely to have a checklist.

For an overlay, derive owner-authorized operations from accepted PQ transactions under the selected rules. If an operation introduces a separate signature or administrator, that authorization needs its own PQ treatment. For a covenant, evaluate the actual compiled authority paths and all custody/receive modes. [E1] [E4] [E5]

Qaspa's inherited state commitment and whole-chain assurance questions remain separate existing research. PQ token signatures do not close them. This report neither weakens the native PQ policy nor claims that the complete L1 has already received independent PQ assurance. [Q6] [Q10]

### 7.2 A PQ destination does not repair classical source collateral

A wrapped token may have PQ spending on Qaspa while its collateral, release authority or source-chain proofs remain dependent on classical cryptography and the source consensus. Destination PQ custody therefore does not establish PQ safety of the complete asset/backing model. This is an architectural inference from bridge dependencies and the observed authority schemes, not evidence of an actual compromise. [E5] [E7] [E9]

A fully completed one-way migration can reduce continuing source dependence for the migrated allocation, provided future unauthorized minting cannot still be triggered by weak legacy evidence. It still needs correct initial entitlement, issuance limits, recovery rules and recognized asset continuity.

### 7.3 Historical ownership cannot be manufactured by a new PQ signature

A future claim should bind the particular source chain/asset, accepted event or snapshot, migration campaign, destination chain and PQ key, with one-time entitlement accounting. These are future design properties, not a chosen byte format.

A classical signature proves old-key control while that source authorization remains trustworthy. A new PQ signature proves control of a new key. The latter alone does not prove historical ownership of a source balance. A prior, valid binding to a PQ destination can help; it does not retroactively solve every inactive holder's claim after the old signature scheme is compromised.

Do not promise both indefinite acceptance of purely classical ownership proofs after their security fails and uncompromised PQ ownership. Do not treat inactivity as permission to reassign rights. A chosen project's claim policy must be visible, voluntary and distinguish a promotional airdrop from migration of an existing right. No application migration deadline should silently forfeit native Qaspa funds. [Q10] [E9]

### 7.4 Accepted source state and cross-chain settlement

Source validation needs accepted transaction/state information, not merely a transaction appearing in a DAG block. For an overlay token it additionally needs the pinned token rules' valid state transition; an L1 inclusion proof alone does not prove a KRC balance. [E1] [E8]

Define source acceptance/finality assumptions, reorg handling, duplicate-event prevention and issuance accounting before releasing destination value. A local indexer's rollback cannot automatically undo destination tokens already transferred to other users. The source guide's example confirmation count is not a bridge security threshold. No numeric bridge threshold is selected here.

## 8. Future acceptance, not new B launch gates

When token work is explicitly selected, an integrated proof should cover:

1. Independent user deployment, issuance/minting and transfer between two real PQ wallets, with matching API/explorer results.
2. Token owner attribution from authoritative accepted inputs, including fee inputs and stable intended-owner selection.
3. Rejection of invalid token state transitions; carrier acceptance and token-operation validity remain distinguishable.
4. Exact resource/fee limits and payload/authority binding using the selected PQ contract, without classical fallbacks.
5. Restart, reorg, repeated ingestion and recovery with supply/ownership conservation; independently replayed instances agree under the same rules.
6. Restored key inventory discovers and spends its supported token holdings; pending operations reconcile without duplicate issuance.
7. Upgrade of an existing B chain preserving identity, history and valid old UTXOs, with honest old-node behavior and explicit activation, if consensus changes are required.
8. For any migration, source identity/entitlement, destination PQ binding, one-time issuance and source-reorg/backing assumptions.

Two agreeing instances improve reproducibility but do not prove absence of a shared implementation error. Retain independent review and relevant cross-implementation/vector checks according to actual risk.

### History and pruning

An ordinary native UTXO snapshot is not necessarily enough to recover an overlay token ledger. Future token services need history from the chosen token activation point or a qualified state-recovery mechanism. A signed snapshot authenticates its publisher; it does not by itself prove correct token balances.

If tokens are not active before that point, there is no token history to reconstruct from native-chain genesis. Token deferral therefore does not require a token archive fleet from day one. This does not remove any native-chain, wallet or declared service-history obligations. Later imported source tokens have their own source-history/proof requirements. [E1] [E3] [Q6]

## 9. Evidence, uncertainty and review

| Conclusion | Confidence (1-10) | Basis / limit |
|---|---:|---|
| Current strict PQ support is insufficient for the three token families as-is | 9 | Pinned validation/signing/state source and protocol candidate; no live token E2E |
| No speculative field/opcode/framework work is necessary merely to keep tokens possible | 9 | Payload fields already exist; explicit D19 future-upgrade boundary |
| Payload plus adapted existing KRC20 machinery is a sensible first candidate | 8 | Real public implementation and less substrate than covenants; final effort not measured |
| Later payload acceptance requires protocol coordination, not only an API deployment | 9 | Old validators reject the new shape |
| Native KCC20 and PQ migration/bridges should remain separate optional directions | 8 | Wider substrate/authority/state boundaries; actual product demand unmeasured |
| Existing Kaspa balances/value do not automatically transfer through code compatibility | 10 | Independent state/asset identity; a migration or representation relation must be established |

Confidence scores are engineering judgments, not probabilities or production assurances. No consensus/token software, bridge or migration was implemented or executed in this research. No live token E2E, independent cryptographic audit, runtime benchmark or LOC estimate is claimed. All runtime source conclusions are limited to the stated revisions.

Independent review covered three angles: current PQ/upgrade compatibility; KRC reuse and ingestion/recovery; existing-asset migration and source/bridge authority. It corrected an over-eager interpretation that payload must be added before launch, checked the existing V2 previous-UTXO RPC, and preserved the persistent-pilot and first-A boundaries.

## 10. Source ledger

All entries were inspected on 12 December 2026. Qaspa code and plan entries below use the pinned `64032f937d4bf467aea561afb1b565902d087b78` baseline; external revisions are explicit where available. Live documentation is a dated source observation. Source code presence is not a successful deployed test.

| ID | Primary evidence / revision | Supported claim and limit | Qaspa relevance / next check when selected |
|---|---|---|---|
| [Q1] | Qaspa `consensus/core/src/hashing/pq_payment.rs`, pinned source | Empty payload required; Chain ID and length/bytes already in PQ message | Select permitted shape and prove signature/resource behavior if extended |
| [Q2] | Qaspa isolation validator, pinned source | Strict profile rejects nonempty ordinary payload and noncompact output classes | Qualify every ingress/acceptance path for the future profile |
| [Q3] | `docs/protocol/PQ_PAYMENT_V1.md`, pinned candidate specification | Current compact authorization, shape and excluded paths; development candidate, not final public freeze | Preserve normative source/corpus and make future changes explicit |
| [Q4] | Qaspa `consensus/core/src/tx.rs`, pinned source | Current output/UTXO structures lack covenant fields | Inspect coherent wire/DB/client migration if covenants selected |
| [Q5] | Selected upstream commit-review ledger, pinned research record | Covenant/KIP17 bundles explicitly deferred; source-level conflict notes | Re-evaluate cumulative current bundle instead of blind historical patch import |
| [Q6] | Decision Register D19 and B-to-A compatibility contract, pinned plans | No generic activation framework in B; future protocol changes separate; first A uses unchanged B | Reconcile timing, old funds and deployed compatibility before an upgrade |
| [Q7] | Launch readiness checklist, pinned plan | Persistent pilot, public Testnet and irreversible Mainnet have different boundaries | Use actual release candidate and published reset policy |
| [Q8] | Optional RPC tx model, consensus converter and RPC service, pinned source | V2 input UTXO/accepted-transaction capability exists | Verify exact reused indexer endpoint/schema/verbosity and PQ decoding |
| [Q9] | Native service transaction model, pinned source | Payload/native inputs/outputs are stored; not a token state machine | Add only selected token application integration |
| [Q10] | Project README, pinned product direction | Independent PQ-first monetary history and ownership-first limits; no whole-L1 audit claim | Keep imported assets and their dependencies distinct |
| [E1] | `kasplex/go-krc20d` `6d21c8668bd77db6d89f28560cc37aaa205f8517`; README, LICENSE, `explorer/script.go`, `misc/address.go`; releases | MIT engine/API, direct payload, first-input owner, Kaspa defaults and accepted order | Pin reviewed version; adapt identity/authority/activation/recovery and run integration |
| [E2] | `kasplex/sdk-kiwi` `06dc75ea1066aba4d78eb32711690f6f123a9575`; README/CHANGELOG | MIT declaration and optional direct-payload methods; upstream WASM dependencies | Reuse client semantics, qualify PQ signer and exact SDK/runtime pairing |
| [E3] | KRC721 primary protocol/API documentation, live 12 Dec 2026 | NFT operations and same-network indexer behavior | Fix actual selected rule/API version before integration |
| [E4] | `Nacho-the-Kat/krc721-protocol` `ce76f2a49e29f973cf3c54da3ff93cc9212e6231`; Cargo, WASM license, analyzer | Declared component licenses and classical sender/envelope parsing | Select/qualify PQ carrier; no unchanged compatibility claim |
| [E5] | `kaspanet/kccs` `1ed87aef59faff8354061aee30f734a3b8b2c3d2`; KCC20/KCC2/LICENSE; current Kaspa Docs | Final covenant convention, authority/borrow schemes and requirements | Review PQ profile, honest conformance and complete substrate |
| [E6] | `argent-lang/kcc20-reference` `27f8403fee55863125b044c73b2c9449d997a6ca`; README/Cargo/contracts | Reference issue/transfer contracts and offline conformance; ISC manifest | Network, signer, wallet and recovery qualification still required |
| [E7] | Ethereum.org developer bridge documentation, live 12 Dec 2026 | Lock-mint, burn-mint, swaps and trust tradeoffs; general taxonomy, not a Kaspa bridge | Select actual source capability and backing model only with demand |
| [E8] | Kaspa accepted-transactions guide, live 12 Dec 2026 | Checkpointed ingestion and removed-chain rollback; sample count is not bridge finality | Define source accepted-state proof and explicit reorg policy |
| [E9] | NIST NCCoE migration-to-PQC primary project page, live 12 Dec 2026 | Classical public-key migration motivation; no date of practical compromise established | Separate PQ destination authorization from classical source trust |

### Pinned source links

[Q1]: https://github.com/qaspa-org/qaspa/blob/64032f937d4bf467aea561afb1b565902d087b78/consensus/core/src/hashing/pq_payment.rs
[Q2]: https://github.com/qaspa-org/qaspa/blob/64032f937d4bf467aea561afb1b565902d087b78/consensus/src/processes/transaction_validator/tx_validation_in_isolation.rs
[Q3]: https://github.com/qaspa-org/qaspa/blob/64032f937d4bf467aea561afb1b565902d087b78/docs/protocol/PQ_PAYMENT_V1.md
[Q4]: https://github.com/qaspa-org/qaspa/blob/64032f937d4bf467aea561afb1b565902d087b78/consensus/core/src/tx.rs
[Q5]: https://github.com/qaspa-org/qaspa/blob/64032f937d4bf467aea561afb1b565902d087b78/docs/plans/sync-inventory/commit-review-ledger.tsv
[Q6]: https://github.com/qaspa-org/qaspa/blob/64032f937d4bf467aea561afb1b565902d087b78/docs/product/DECISION_REGISTER.md#d19--pq-suite-versioning-and-future-migration-path
[Q7]: https://github.com/qaspa-org/qaspa/blob/64032f937d4bf467aea561afb1b565902d087b78/docs/product/LAUNCH_READINESS_CHECKLIST.md
[Q8]: https://github.com/qaspa-org/qaspa/blob/64032f937d4bf467aea561afb1b565902d087b78/rpc/core/src/model/optional/tx.rs
[Q9]: https://github.com/qaspa-org/qaspa/blob/64032f937d4bf467aea561afb1b565902d087b78/services/indexer/models/Transaction.py
[Q10]: https://github.com/qaspa-org/qaspa/blob/64032f937d4bf467aea561afb1b565902d087b78/README.md
[E1]: https://github.com/kasplex/go-krc20d/tree/6d21c8668bd77db6d89f28560cc37aaa205f8517
[E2]: https://github.com/kasplex/sdk-kiwi/tree/06dc75ea1066aba4d78eb32711690f6f123a9575
[E3]: https://krc721.kat.foundation/docs
[E4]: https://github.com/Nacho-the-Kat/krc721-protocol/tree/ce76f2a49e29f973cf3c54da3ff93cc9212e6231
[E5]: https://github.com/kaspanet/kccs/tree/1ed87aef59faff8354061aee30f734a3b8b2c3d2
[E6]: https://github.com/argent-lang/kcc20-reference/tree/27f8403fee55863125b044c73b2c9449d997a6ca
[E7]: https://ethereum.org/developers/docs/bridges/
[E8]: https://docs.kaspa.org/integrate/accepted-transactions
[E9]: https://www.nccoe.nist.gov/applied-cryptography/migration-to-pqc

Additional exact Qaspa surfaces: [B-to-A compatibility](../UPGRADE_COMPATIBILITY.md), [optional RPC conversion](https://github.com/qaspa-org/qaspa/blob/64032f937d4bf467aea561afb1b565902d087b78/rpc/service/src/converter/consensus.rs), [RPC service](https://github.com/qaspa-org/qaspa/blob/64032f937d4bf467aea561afb1b565902d087b78/rpc/service/src/service.rs), [gRPC optional input conversion](https://github.com/qaspa-org/qaspa/blob/64032f937d4bf467aea561afb1b565902d087b78/rpc/grpc/core/src/convert/optional/tx.rs).

Historical context: [Kasplex L2 compatibility sketch](../../KASPLEX_L2_COMPATIBILITY.md) and [integration sketch](../../KASPLEX_INTEGRATION_GUIDE.md) are retained for provenance. Their 2025 readiness claims and conflation of KRC20 with EVM/L2 are superseded for current token planning by this source-based report. They are not evidence of deployed Qaspa token or L2 support.

## 11. Revisit triggers

Reopen the comparison when there is an identified first issuer/application, an explicit decision to launch tokens before an early protocol upgrade, a demonstrated NFT requirement, a covenant/DEX requirement that changes the substrate choice, or a concrete project proposing voluntary migration with verifiable source state.

At that point, refresh upstream sources, write one bounded implementation scope with measured complexity/LOC confidence, and run the integration proof before promising compatibility. Until then, keep the monetary launch work focused and retain this report as the source and decision-timing map.

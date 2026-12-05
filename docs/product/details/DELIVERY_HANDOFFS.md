# Qaspa — Detailed Implementation Handoffs and Small Delivery Slices

**Status:** Proposed execution detail for the existing 49 packages. No implementation, finalized wire specification, runtime PASS or launch is established here.

**Parents:** [execution map](../README.md), [team ownership](../TEAM_EXECUTION.md), [decisions](../DECISION_REGISTER.md), [qualification](../QUALIFICATION_PLAN.md). **Detailed boundaries:** [protocol](PROTOCOL_BOUNDARIES.md), [wallet](WALLET_RECOVERY.md), [accounting](CHAIN_ACCOUNTING.md), [composed failures](COMPOSED_FAILURES.md).

## 1. Authority and size of a slice

The phase packages remain the scope/backlog. H0–H7 are their existing producer/consumer handoffs, expanded below. A handoff can expose an early usable result before its producer's complete qualification finishes. It does not require a separate PR, repository, team or deployment.

The planned `docs/protocol/PQ_PAYMENT_V1.md` and shared corpus are the eventual authority for exact B bytes/rules. The detail documents describe implementation responsibilities, logical records and invariants; they do not allocate competing constants or require new runtime types for every table row. Map each logical concept to existing structures first. A real necessary representation change gets one explicit scoped implementation and its affected tests.

Cut a change at an observable boundary: one contract plus its consumer, one durable operation plus interruption behavior, or one accounting update plus replay. Avoid a giant phase-sized patch and avoid tiny disconnected edits that cannot demonstrate any behavior. One integration owner assembles cross-lane results; code ownership and review stay with the appropriate C/W/N/S lane.

### Common receipt, in the existing PR/spec or workflow output

```text
Handoff: H0...H7; producing P-package(s); responsible owner
Contract: exact revision and corpus digest; settled fields and provisional values
Source/build: source SHA, dependency/features/platform and artifact digests as applicable
Inputs: received artifact revisions; trusted configuration and declared source capabilities
Produced behavior: positive path, failure path and exclusions
Evidence: exact invocation/results and sanitized artifacts, or explicitly NOT RUN
Consumer: next owned package, its first assertion and any missing prerequisite
Change impact: fields/files changed; dependent checks reopened; unaffected evidence retained
```

This is a small receipt, not a new schema service. A documentation-only receipt has no build/runtime result; a build receipt alone has no money-path qualification. Required cryptographic review remains independent of coding-agent consumer review.

## 2. H0 — Select a reproducible baseline without absorbing unrelated work

**Producer:** Integration/C; P0-01. **Consumers:** every lane. **Observable result:** everyone can identify the same actual source map and the disposition of relevant neighboring work.

1. Pin actual master, integration branch and imported component SHAs/trees. Distinguish an inspected old source from the branch selected for implementation.
2. Read relevant changes by dependency: opcode/version map, transaction/hash/resource model, storage serialization, RPC/P2P shape, mining and client construction. A friendly branch name is not a compatible baseline.
3. Record adopted/adapted/deferred/rejected portions and ownership. Consume existing PR #18 inventory, PR #19 proposal and applicable PR #20 fixes once; no second full upstream ledger is required.
4. Preserve source provenance for generated/protobuf/WASM bindings. Change source contracts and their generated consumers together; do not make independent manual fixes to generated output.
5. Identify shared-file ownership before parallel work: contract/corpus, script class/version map, wallet snapshot, index model/checkpoint and shared lockfiles.
6. Hand off collision/consumer findings with concrete affected paths and known untouched areas. A source inspection can close this handoff even while unrelated integration checks are queued.

**Block only dependent work:** no opcode allocation from an unresolved map, no public data-format compatibility claim from an unselected schema. Storage inspection, test design, resource measurement preparation and other settled interfaces proceed.

**Current planning observation:** on the latest refresh PR #18 moved from `5d69f4dd` to `637ac1dc971b67a5d8cc6205c9a091fc3aa175f2`. The inspected comparison changes inventory workflow/docs/scripts/tests, not runtime protocol files. Master remains `66aef64f3830a4b5bdc5431bdf27c54f59c43fca`; PR #19 and #20 remain separate snapshots. This observation does not select or merge an implementation baseline. [Pinned comparison](https://github.com/qaspa-org/qaspa/compare/5d69f4dda4e50a9b5aa02dc6814118d1461a4a5a...637ac1dc971b67a5d8cc6205c9a091fc3aa175f2)

## 3. H1 — Define the smallest implementable money contract

**Producer:** C with W/N/S consumer review; P0-02–P0-14. **Consumers:** shared primitive, storage, reward and service implementation. **Observable result:** consumers never invent missing bytes or default semantics.

Freeze one coherent candidate in this order:

1. Supported release/profile/target and actual security claim; unsupported clients/legacy paths explicitly classified.
2. Chain-identity construction, trusted configuration and concrete qualification network values; future production values remain separately identified until reproducible freeze.
3. Suite/key/commitment inputs and address length/network mapping, with qualified security analysis rather than a guessed digest truncation.
4. Supported monetary creation/spend/reward table, exact genesis treatment, opcode/version map and canonical output/witness framing.
5. Signing message/context/modes and transaction-ID/full-hash/finalization dependencies; correct populated-prevout and validation-stage inputs.
6. Amount/overflow rules, complete serialized shapes, resource formulas and candidate measurement envelope.
7. Minimum wallet key/coverage/version interpretation and RPC/public-state representation needed by the selected clients.
8. Shared public valid/reject vectors, independent expected values, consumer matrix and unresolved evidence ledger.

**Candidate-ready is narrower than release-ready.** Settled deterministic fields and concrete test-network values permit implementation. Measured limits, independent review findings and final production manifest must close before public B qualification. Do not wait for full network performance before writing the implementation needed to measure it.

### Required consumer receipts

| Consumer | Must be able to do from H1 | Evidence that does not suffice |
|---|---|---|
| C primitive owner | Construct/parse one canonical destination/output and sign/verify the exact intended message | Compiling the legacy signer or a standalone primitive test |
| W wallet owner | Interpret keys/chain/suite and price a supported transaction shape without inventing fields | A new wallet account label without ordinary spend behavior |
| N reward owner | Build the same compact output into each relevant reward branch and identify maturity/context inputs | Checking only the current miner's typed address |
| S representation owner | Round-trip addresses/atomic values and distinguish identity, raw bytes and accepted monetary state | Generic JSON parsing or a checksum without network/trust interpretation |

The protocol detail supplies source/rule/consumer mapping. Only included API modes and platforms need implementation; every included surface needs actual evidence. Unsupported optional features fail explicitly rather than silently falling back.

## 4. H2 — Make key ownership and recovery available early

**Producer:** W; P1-04, using P0-11. **Consumers:** ordinary receive/change, N's reward destination and later A. **Observable result:** a synthetic key can become available for outward use only through the actual durable/covered allocation boundary.

1. Map the logical key, inventory, coverage and reservation records from the wallet detail into existing encrypted storage; identify stable identity and schema/version checks.
2. Implement one native writer/commit boundary appropriate to the selected platform. Define safe open/recovery of interrupted replacement without silently selecting an older valid snapshot as complete current state.
3. Generate/commit a bounded synthetic batch, export through the existing path, independently import/verify the exact recovered contents and record coverage plus the separate custody policy.
4. Reserve one key for one operation; commit before exposing the destination. Race UI/background callers and the last-key boundary through the same implementation.
5. Reopen and demonstrate reservation/coverage identity. Reconcile lost acknowledgement and failed replenishment with no uncovered exposure.
6. Hand N an intentionally configured covered payout destination plus public fixture reference. Repeated rewards to that destination do not require another backup per block.

**Do not create a funding cycle:** export/import and allocator interruption evidence use synthetic keys before funds exist. Actual reward-funded restore/spend joins in H4. H2 cannot claim that later result yet, but it is sufficient to prepare a safe test payout destination.

**Small local operation contract:** key generation, durable commit, coverage verification, reservation and outward return are separate effects with explicit ordering. Their names may map to existing methods. No separate reservation service, second wallet database, backup cloud or deterministic PQ key derivation is needed.

**Consumer stop condition:** absent coverage, unknown local generation or unsupported schema blocks new exposure. It does not erase ownership or imply every existing operation needs a new backup. The wallet detail defines which read/monitoring actions remain available and how limits are communicated.

## 5. H3 — Produce real reward funding without waiting for a complete wallet

**Producer:** N with C/W inputs; early P2-01–P2-03. **Consumers:** P1-08 and initial service fixtures. **Observable result:** an actual approved-format reward outpoint exists on the declared controlled network and its spend eligibility is independently describable.

1. Instantiate the settled qualification identity/genesis/parameters and separate test data directories. Record dev-only difficulty/maturity settings without relaxing PQ authorization or normal candidate relay semantics.
2. Consume C's output builder and H2's covered payout destination. Mining does not need the entire receive/send/restore UI to create its first valid reward.
3. Mine through the actual node/template path and record the source block, reward outpoint, accepted context and expected amount. A share, synthetic DB insertion or classical faucet balance is insufficient.
4. Provide the actual contextual maturity predicate and its before/at/after values from this profile. The wallet consumes this receipt instead of guessing a wall-clock wait.
5. Give W/S one public fixture ledger revision; link isolated private test material only where necessary for the test runner, never in public artifacts.
6. Keep full DAG reward-branch, maturity/spend, resource and ASIC qualification open until those cases execute. Their missing evidence does not prevent W from using the valid early fixture.

**Failure behavior:** wrong payout/chain/configuration generation prevents producing a misleading handoff. Unavailable hardware is a hardware NOT RUN result; independent software funding, resource and fixture work can proceed. Refer to the accounting detail for distinguishing local stale jobs from consensus-valid old same-chain blocks.

## 6. H4 — Join the ordinary money path and durable recovery

**Producer:** Integration assembles C/W/N evidence; P1-01–P1-08 with early P2 inputs. **Consumer:** deeper node/service qualification and final measurement closure.

Build the smallest vertical slice in this order:

1. Finish the ordinary PQ signer and strict input-class routing using actual owned keys and authoritative selected prevout data. Check full signer/verifier/ID behavior against H1.
2. Implement class-aware size/mass/fee arithmetic, bounded send-all/change and supported shape errors. Record complete signed transport bytes separately from the deterministic consensus size meter, all selected mass components and script storage plurality. The actual generator, wallet preflight, node and miner consumer must agree on their applicable rules.
3. Assemble send state over H2: confirm → sign/check → durable original bytes/input/change record → possible-submission marker → RPC → reconcile. Cancellation and late worker results consult authoritative state before crossing the submission boundary.
   A shape requiring an unsupported intermediate transaction flow fails before any submission. If the selected profile includes the existing generator's multi-step flow, apply this durable lifecycle to each step, retain dependencies and confirmed total cost, and expose partial completion. Never restart the whole sequence automatically after a timeout or treat an accepted prefix as recalled. This does not require adding a multi-step feature to the first B profile.
4. Use H3 reward funding: reject premature spend, mature, pay wallet two, inspect sender change, receive and spend from wallet two.
5. Reopen and restore the covering backup on a clean installation; qualify actual control of covered receive/change/reward funds. Separate known key coverage from missing later operation/invoice metadata.
6. Exercise focused interruption/reconnect/context cases using the composed-failure plan, then record the integrated source/artifacts and exact public expected ledger.
7. Feed measured sizes/costs and any changed contract assumption back to C before final freeze. Reissue affected vectors once and rerun impacted consumers.

**Join completion:** the real ordinary client path and genuine node boundaries agree on the same transactions and recovery. A mocked RPC result or restored balance display cannot substitute for a second actual spend. A prototype result closes only its explicitly named candidate profile, not every public-mainnet or hardware requirement.

**Scope:** one selected native client first; no mobile, pool, faucet, offline-signer product or new transaction replacement mechanism is required merely to make H4 complete. Supported optional clients must be explicitly included and qualified before claiming them.

## 7. H5 — Establish public accounting and user-visible state

**Producer:** S with N's accepted-state/reward definitions and W's real transactions. **Consumer:** release evidence and later unchanged-B service compatibility.

1. Record the exact service surfaces included in the profile. A Python Socket.IO browser run does not qualify a different optional Go socket implementation merely because both use similar transport names.
2. Define minimum identity/address/value/acceptance fields and errors against H1. Candidate fixtures permit early parser/UI work; live money qualification requires H4.
3. Map logical canonical transaction/outpoint, appearance, acceptance, raw-byte provenance and progress into the existing database. Add only fields/constraints that the selected representation lacks.
4. Implement bounded raw prerequisite ingestion, smallest safe accepted-effect/checkpoint unit, restart/replay and explicit backfill/live reconciliation.
5. Complete required derived views and quiet-tail/missing-reference behavior. Report readiness per advertised view/range and freshness; do not make current funds and full history one undocumented capability.
6. Compare an independent expected ledger, node, SQL, API/socket and browser at the same observation checkpoint; test restart/reorg/failover and exact monetary representations.
7. Produce consistent backup/resume and actual migration/no-migration evidence. Reuse the existing DB tools, RPC and test harness; no universal indexing platform is necessary.

**Source trust:** configure the expected chain and transport/source policy explicitly. Matching metadata catches accidental cross-chain selection but does not establish a malicious server's truthfulness. The actual own-node/approved-source assumption is part of the release contract; this slice does not quietly implement a trustless light client.

**Independent starts:** API error/display and fixture code can proceed while N expands reward cases or hardware remains pending. A direct-node wallet does not depend on explorer startup. S can reuse the H4 ledger for demonstrations and H6 evidence rather than funding an unrelated second set of wallets.

## 8. H6 — Freeze, qualify, publish and preserve B

**Producer:** Integration assembles all applicable lanes/review evidence; P0-15, final P2, P3-06–P3-08. **Consumer:** the concrete release decision and later A comparison baseline.

One receipt has two distinct statuses: **qualified candidate** and, after authorized publication, **published release reference**. Qualification must not require prior publication. Public network launch is a separate concrete operational decision; publishing documents or code is not evidence that launch occurred.

1. Replace provisional release-critical values with reviewed measured values, regenerate dependent vectors and reproduce final identity/genesis/parameters.
2. Close applicable B gates with exact artifact/config/dependency/platform/corpus evidence. Required review findings have an explicit disposition; queued/skipped/missing results remain incomplete.
3. Run the public-profile hardware/reward path and operator recovery rehearsal. Use the selected actual ASIC/firmware and record the supported device scope. Local/demo artifacts keep their narrower claims.
4. Prepare one clean-install/operator path, trust/configuration inputs, supported wallet/DB versions, data availability and measured budgets. Reuse the controlled rehearsal; a separately hosted public demo is not an automatic new requirement.
5. Verify that intended published artifacts are exactly the qualified set. A rebuild with the same version label but different bytes/features/configuration requires a recorded impact disposition and affected checks.
6. Publish only through the established authorized release process; record final references and operator verification. Preserve the actual B node/wallet/core-service artifacts and representative populated data/backup fixtures for H7.
7. Record compatible rollback/recovery limits. Public history/genesis/old-output semantics are not disposable test state; retain current fund-control material and pending operations.

**Before a calendar/capacity commitment:** re-estimate the affected implementation packages using H2 storage costs, H4 signer/resource results and H5 indexing/schema findings. Existing LOC envelopes remain provisional and are not revalidated by the length of these details. No new production budget is hidden inside a documentation estimate.

## 9. H7 — Add first A without changing the released money contract

**Producer:** W with C/N/S consumer review and required privacy review; P4-01–P4-08 and P3-09. **Consumer:** optional A release qualification and its user/operator instructions.

1. Develop the minimal envelope/parser and request journal against the identified stable B candidate/interfaces. Final compatibility uses actual H6 released artifacts and settled review results.
2. Commit canonical request terms/bytes and covered destination atomically through the B writer. Intact-scope retry returns the same result; changed terms conflict; stale unavailable handles allocate nothing.
3. Pay with the common B builder/signing/fee path. Document the explicit canonical-address flow for a B sender that lacks envelope parsing; preserve required user confirmations and expose what that flow does not validate automatically.
4. Reconcile receipts, spendable outputs and administrative invoice status separately. Retain cancelled/expired/unpaid keys, current pending sends and late-payment discovery through restore/disablement.
5. Use existing verified B inventory when eligible. Introduce no backup export solely because A was enabled, and no schema migration where the representation already works.
6. Run populated old/new wallet and actual unchanged B node/core-service combinations, composed failure cases and supported downgrade/refusal behavior.
7. Check the privacy claim against actual output/coin-selection/query/delivery behavior. Random fresh destinations do not establish amount hiding, graph anonymity, trusted recipient identity or retroactive erasure.
8. Publish only the supported wallet/client behavior after G6 and affected shared evidence close. A consensus/relay incompatibility returns to same-contract design or a separate future protocol proposal.

**Scope cut:** envelope decoding remains local; no public invoice registry, authenticated merchant directory, KEM discovery, refund service or multi-device allocator is implied. QR support is tested only if the selected client includes it.

## 10. Complete package-to-delivery map

The join column identifies where the result is consumed/integrated, not permission to wait for that entire handoff before starting. Early definitions, builders and fixtures are delivered as soon as their own prerequisites hold; final qualification stays with the phase's acceptance criteria. Detailed touched paths remain in the owning phase, avoiding a second drifting file inventory.

| Package | Lead lane | Join | Concrete result to hand over |
|---|---|---|---|
| P0-01 | C / Integration | H0 | Selected baseline, relevant dispositions and collision/consumer map |
| P0-02 | C | H1 | Supported claim/profile/platform table and exclusions |
| P0-03 | C with N review | H1 | Identity construction, trusted inputs and concrete test-network vectors |
| P0-04 | C with N review | H1 | Creation/spend/reward eligibility and validation-stage table |
| P0-05 | C with W review | H1 | Pinned suite/API/RNG/dependency contract and assurance gaps |
| P0-06 | C | H1 | Joint reviewed commitment/security/address-length decision |
| P0-07 | C | H1 | Exact output/opcode/version allocation against selected source |
| P0-08 | C with W review | H1 | Preimage/context/witness and ID/full-hash dependency vectors |
| P0-09 | C with S/W review | H1 | Canonical address/parser corpus and consumer agreement |
| P0-10 | C with N/W review | H1, H6 | Resource formulas, candidate measurement method and final closure inputs |
| P0-11 | C with W review | H1, H2 | Minimal key/backup/open-version contract |
| P0-12 | C with S review | H1, H5 | Minimum identity/value/state/client-capability contract |
| P0-13 | C | H1 | Shared corpus with independent expectations and review disposition |
| P0-14 | Integration | H1 | Reconciled authoritative revision and consumer receipts |
| P0-15 | C / Integration | H6 | Reviewed measured release freeze and final manifest |
| P1-01 | C | H3, H4 | One compact output/address/verifier implementation and defensive evidence |
| P1-02 | C with W | H4 | Real ordinary PQ signer with finalized bytes and explicit failures |
| P1-03 | C with N/W | H4, H6 | Shared actual fee/mass/relay behavior and measured supported shapes |
| P1-04 | W | H2, H4 | Durable typed keys, verified coverage and serialized allocation |
| P1-05 | W | H4 | Original-byte outgoing operation with cancellation/ambiguity recovery |
| P1-06 | W | H4, H5 | Clean restore/spend and declared discovery/journal limits |
| P1-07 | W | H4 | One supported ordinary CLI/API create/pay/restore flow |
| P1-08 | Integration with W/N | H4 | Actual reward-funded two-wallet/restart/restore evidence |
| P2-01 | N | H3, H6 | Identity-consistent node/RPC/miner configuration |
| P2-02 | N with C | H3, H6 | Reproducible dev then final production genesis/monetary parameters |
| P2-03 | N | H3, H4, H6 | Early valid funding receipt, then full compact reward/spend proof |
| P2-04 | N with C | H4, H6 | Actual node/peer/miner resource and admission agreement |
| P2-05 | N | H6 | Stratum/job/payout/configuration identity path and retry behavior |
| P2-06 | N | H6 | Named physical ASIC accepted-block/reward/spend evidence |
| P2-07 | N | H5, H6 | Independently expected DAG reward ledger and edge-case qualification |
| P2-08 | N with W/S | H5, H6 | Multi-node/reorg/sync and explicit recovery-source capabilities |
| P2-09 | N / Integration | H6, H7 | Preserved qualified artifacts and later actual B release references |
| P3-01 | S | H1, H5 | Selected service surfaces and relevant code-intake dispositions |
| P3-02 | S | H5 | Durable ingestion/acceptance/derived coverage and replay |
| P3-03 | S | H5 | Exact API/socket/browser state with truthful readiness/lag |
| P3-04 | S | H5 | Necessary migration or explicit no-migration result and restore proof |
| P3-05 | S / Integration | H5, H6 | Real shared-fixture money/service E2E and diagnostics |
| P3-06 | S / Integration | H6 | Reproducible candidate bundle and one operator path |
| P3-07 | S with N/W | H6 | Declared demo/recovery rehearsal using appropriate existing environment |
| P3-08 | Integration / release owner | H6 | Complete applicable evidence and concrete publication/launch disposition |
| P3-09 | S with W | H7 | Compatible optional A presentation/operations and safe rollback |
| P4-01 | W with C review | H7 | Bounded canonical envelope/parser and first-client constraints |
| P4-02 | W | H7 | Atomic invoice reservation/bytes/retry journal over B inventory |
| P4-03 | W | H7 | Explicit A-aware and supported B-address payer flows |
| P4-04 | W with S/N | H7 | Distinct receipt/UTXO/business state and reorg/late-payment recovery |
| P4-05 | W | H7 | Populated open/minimal migration, artifact-specific restore and downgrade boundary |
| P4-06 | W with required reviewer | H7 | Scoped privacy behavior/assumptions and observable limits |
| P4-07 | Integration with W/N/S | H7 | Actual unchanged B artifact matrix and affected regression evidence |
| P4-08 | W / release owner | H7 | Supported optional update instructions and narrow release claim |

This map does not assign real teammates without agreement or add reviewers to GitHub automatically. The lane lead names the specific owner and consumer in the existing workstream when the task is taken.

## 11. Conflict resolution and work that can continue

| Missing/changing input | Dependent step that waits | Useful independent work |
|---|---|---|
| Opcode/address/security decision unresolved | Interoperable encoding/signing implementation using that field | Source audit, existing storage mapping, fault cases, consumer API shape |
| Covered-key primitive not integrated | Real outward destination/change/reward allocation | Candidate parser, signature vectors, reward-rule review, synthetic storage tests |
| Early mined funding unavailable | Actual two-wallet spend/restore assertion | CLI error flow, interruption tests, index contracts and harness preparation |
| Complete reward edge ledger not finished | Corresponding branch accounting qualification | Already valid H4 money path, ordinary service ingestion and independent branches |
| Named ASIC unavailable | Hardware qualification and dependent public release claim | Software bridge/network, service fixtures, packaging and operator drafts |
| PR #20 relevant code not selected | Integration of that exact borrowed component | Inspect current baseline, implement independent interfaces, record smallest required intake |
| Review finding changes a deterministic field | Consumers of changed semantics and their affected qualification | Unaffected storage/service/operator work; updated vectors/review can proceed together |
| Source lacks requested history | Full-history view/restore claim requiring that data | Qualified current-UTXO capability, retained-key monitoring and explicit recovery-source preparation |
| B not yet actually released | Final H7 old-release compatibility result | Candidate invoice/parser/journal work; no A prerequisite for B release |

Resolve a cross-lane contradiction in the producing contract with its owner, record the chosen revision and update dependent fixtures. Do not add a compatibility shim at every consumer to hide inconsistent semantics. The smallest concrete choice within the accepted scope can be made by its owner; a changed security/money/user commitment is brought back with evidence and alternatives.

## 12. Review depth and completion

Review each high-risk slice through six focused passes: source evidence; logical data ownership; atomic ordering; composed failures; independent consumer use; integrated scope/evidence impact. These are questions to answer, not six mandatory full-suite reruns or a new approval hierarchy.

Stop expanding a slice when its included behavior, failure outcome, trust inputs, data lifetime and consumer proof are clear and no material unresolved contradiction remains. Record unresolved review/measurement obligations instead of inventing answers. Implementation follows with actual code and qualification; a longer design document cannot close those results.

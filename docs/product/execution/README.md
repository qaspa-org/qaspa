# MVP B — Execution Start and Parallel Assignments

**Prepared:** 9 December 2026. **Current delivery:** the Draft foundation PR and executable task briefs remain the shared planning baseline; Mining PR #34 is the active N implementation/qualification branch. This directory refines existing packages and creates no extra product scope or mandatory PR per package.

**Accepted topology:** synchronization PR #29 → merged Core foundation → independent Wallet, Mining/Network and Services contributions. The project owner retains C, cross-lane integration, consensus/economics/release decisions; N implementation proceeds through the existing Mining PR #34, while W and S remain separately assignable. This directory refines the existing 49 packages; it creates no additional product scope or mandatory PR per package.

For a delegated end-to-end Wallet owner, start with [WALLET_GOAL.md](WALLET_GOAL.md), then the [Wallet implementation card](WALLET.md). The goal does not transfer Core's crypto/signer ownership or public release authorization.

For a delegated end-to-end Services owner, start with [SERVICES_GOAL.md](SERVICES_GOAL.md), then the [Services/release implementation card](SERVICES_RELEASE.md). The goal does not assign public release authorization or merge of its parents.

For the follow-on Wallet/Services contributor responsible for integrating the complete Stage B candidate and proving system integrity end-to-end (including G7 recovery, G8 services consistency and G9 release/operations rehearsal), start with [Stage B End-to-End Integration & System Integrity Goal](NETWORK_RECOVERY_RELEASE_GOAL.md). It extends existing P2-08/P3 packages and does not transfer C/N or public-release ownership.

For a delegated Mining/Network implementer, use the existing [Mining execution card](MINING_NETWORK.md) as the scope and acceptance source, then the append-only [Mining execution receipt](MINING_NETWORK_RECEIPT.md) for exact SHA/CI/artifact evidence. Work in [PR #34](https://github.com/qaspa-org/qaspa/pull/34) on `mvp/mining-network`; do not create a second PR or change Core, Wallet or Services ownership. The project owner retains consensus, D07 economics and public-release decisions.

For Mining, H0/H1 and H2 are consumed; H3/H4 have qualified on an earlier exact combined candidate, while the current PR head is requalifying its updated source and IBD recovery hardening. Consult the live checkpoint and append-only evidence in [MINING_NETWORK.md](MINING_NETWORK.md) and [MINING_NETWORK_RECEIPT.md](MINING_NETWORK_RECEIPT.md). Physical ASIC G5, full selected-profile pruning/history recovery, public D07 economics, Services H5 and public H6 remain separate gates; no older artifact is promoted to a newer SHA.

Read the repository [agent instructions](../../../AGENTS.md), [product scope](../QASPA_MVP.md), [team rules](../TEAM_EXECUTION.md) and the relevant phase before starting. Keep publication and discussion in qaspa-org/qaspa. Do not publish in upstream repositories or create upstream cross-references revealing this fork; record upstream provenance as plain SHAs and paths. Pass this boundary to every helper.

For the append-only upstream synchronization journal, current baseline, PR/merge commits and exact qualification receipts, see [UPSTREAM_SYNC_HISTORY.md](UPSTREAM_SYNC_HISTORY.md). The full target-side history for Sync #29 (223 PR commits plus its merge commit) is frozen in [UPSTREAM_SYNC_PR29_COMMITS.tsv](UPSTREAM_SYNC_PR29_COMMITS.tsv). The 55-row [source-to-target provenance crosswalk](UPSTREAM_SYNC_SOURCE_TARGET_CROSSWALK.tsv) now records 29 direct source-provenance mappings plus 3 patch-level source/target matches (32/34 implement rows). Two aggregate upstream merge rows still lack a one-to-one target SHA; their constituent-level mapping remains explicitly unresolved rather than guessed. Twenty retain rows correctly have no new implementation commit, and one retain row has explicit test/compatibility evidence. These references are provenance, not by themselves proof that every source hunk was fully ported. The detailed per-commit inventory remains pinned in PR #18 until that Draft is merged.

**Branch-local architecture coordination (7 December 2026):** [RQ-01–14 decision criticality and C/W/N/S handoffs](../research/MVP_DECISION_IMPACT_AND_HANDOFFS_2026-12-07.md), with original [Kaspa technical study](../research/KASPA_PQ_ARCHITECTURE_COMPARISON_2026-12-07.md) and [further comparisons](../research/KASPA_PQ_DEEP_TRADEOFFS_2026-12-07.md). These documents are research, not extra work packages or automatic CI/merge blockers. **C:** keep the single source of payment bytes and strict monetary classes. **W:** complete W1/H2 without adding speculative derived-key infrastructure. **N:** retain independent accepted-state/reorg fixtures, no hash-queue port yet. **S:** index canonical accepted money and history completeness, not an accumulator implementation. Refresh exact live parent SHA before combining stacked branches.

## 1. Selected source and what is still open

| Input | Exact snapshot | Use |
|---|---|---|
| Code foundation, PR #29 | f9e14aa70fd548a9c395a0ebe8804e12ce4c8e4b; tree b1b231c2889c500b0a9ec8f77776ea7d20731769 | Starting code for mvp/core; selected synchronization remains owned by its current workstream |
| Accepted product requirements and repository instructions | master a306bbc0cf11716c99c99d6bceb938d136a7d2e0; tree 68caea97dc4a3bf1a4e9d2bbf2cdefca49be6581 | The eight newer product documents and AGENTS.md are already carried by foundation commit 58323105566f9f0d5ffd53353d35e126438e88a3; compare later changes instead of importing them again |
| Synchronization ledger, PR #18 | 84297986a9921ccee03f4c43b63e17163b10506a | Consume the selected 55 PORT/ADAPT rows and their actual integration disposition once; this MVP does not reduce the full sync assignment |
| Separate source intake, PR #20 | 30b16d0f6f046d64e62fb3314b1798cad66faa85 | Inspect relevant security/service changes not already adopted by #29; no wholesale import or takeover |
| Later invoice proposal, PR #19 | 3696ea1683149d370ec1a84a90e84235a77f0592 | Reference only; B first and unchanged released-B compatibility take precedence over older Genesis-invoice wording |

These refs are the recorded intake, not a permanent instruction to stay on an old parent. Before the first code edit and each integration, compare the actual parent head with this snapshot and record relevant changes. Older SHAs in source-review paragraphs elsewhere are historical observations, not the selected execution baseline. Every consumer records the exact mvp/core commit and contract/corpus revision it actually uses.

The initial implementation/controlled qualification platform is **native Linux x86_64**, with separate local/development network data directories. This bounds the first storage and integration work; it does not declare public release parameters, hardware support or additional platforms qualified. No paid infrastructure or public network launch is part of this preparation.

The current baseline has existing ML-DSA primitives, a direct public-key output path and inherited wallet/services. It does **not** supply the final compact B output, ordinary PQ wallet or shared frozen corpus. The source recheck in [CORE_FOUNDATION](CORE_FOUNDATION.md) identifies concrete seams. H0's source selection is recorded; the detailed intake, H1 values, production primitives and H2–H6 evidence remain open.

## 2. Assignments and first useful results

| Assignment | Accountable owner | Existing packages | First result | Detailed brief |
|---|---|---|---|---|
| Common contract and foundation | Owner / C | P0-01–P0-14; P1-01–P1-03; necessary bounded node adapters | Settled contract sections and vectors; real shared output/verifier/signer/resource primitives | [Core](CORE_FOUNDATION.md) |
| Wallet and recovery | W, person to be assigned | P1-04–P1-07; wallet part of P1-08 | Early H2: durable covered inventory and configured payout destination | [Wallet](WALLET.md) |
| Mining and network | Owner / N | P2-01–P2-09; node/reward part of P1-08 | H3 real reward and maturity evidence after C and H2 inputs | [Mining/network](MINING_NETWORK.md) |
| Service pipeline | S, person to be assigned | P3-01–P3-05; service contribution to shared qualification | Consistent DB/API/browser component slice, then real H4/H5 evidence | [Services/release](SERVICES_RELEASE.md) |
| Common release assembly | Owner / integration; C remains accountable for P0-15 | P0-15, P3-06–P3-08; shared H4–H6 | Measured release freeze, reproducible candidate and completed B gates | Services/release brief plus existing qualification plan |
| Later invoices | Deferred until B is released | P3-09 and P4-01–P4-08 | H7 against actual released B artifacts | Existing Phase 4; no implementation assignment now |

The mapping covers the existing 40 B and 9 later-A packages. Shared results, tests and LOC are counted once. P1-08 is one C/W/N join with one integration owner, not three implementations. P0-15 is not complete because the earlier deterministic contract is ready. W/S ownership is not an automatic assignment or invitation to a named contributor.

## 3. Start now or wait for an input

| Work | Start now | Exact input needed before dependent code | Later qualification dependency |
|---|---|---|---|
| C foundation | Source/intake mapping, claims, coupled contract research, fixture schema | Settle identity, suite/key material, output/address/witness and supported types before byte-dependent implementations | Actual measurements, consumer joins and required review before release freeze |
| W storage | Existing storage/cache/export inspection; native writer/atomic replacement and interruption checks using existing test records | P0-05/P0-11 key kind/version/suite/length, reconstruction/import API and chain/account interpretation before persisting new B keys | H2 uses real disposable keys before funding; actual funded restore remains H4 |
| W payments | Existing operation/UTXO/RPC flow analysis and timeout/restart scenario design | Real C signer, key lookup, mass/preflight and transaction-ID/prevout contract before integrating payment execution | H3 funding and H4 real send/restore/spend |
| S pipeline | Existing DB/checkpoint inspection, exact-number handling, fixture structure and unavailable/stale UI behavior | Defined public identity/address/script/amount/state/capability fields before final parsers and node adapters | H4 real ledger plus H5 reconciliation; mocks do not close live E2E |
| N mining/network | Source/profile inventory, harness preparation and hardware availability planning | H1 output/identity/resource contract; H2 covered payout key for H3 | H4 spend/restore and separate DAG/network/physical ASIC qualification |
| Release assembly | Existing packaging/operator configuration inventory and required-evidence map | Actual component artifacts and qualification receipts for a candidate | P0-15 and all applicable B gates before public readiness |

**Wait for the specific consumed input, not the whole upstream PR or a completed MVP.** Do not invent protocol bytes, key serialization or money state to keep a dependent step moving. Continue a listed independent step, and name the missing field and its producer in the existing task/PR.

### First bounded assignment in each lane

Assign the first result below, then the next slice in its card. A lane is the full area of responsibility; it is not one indivisible task that must be finished before review or handoff.

| Lane | First assignment using existing packages | Checkable result before advancing | Does not close |
|---|---|---|---|
| C / owner | P0-01/02: inspect the selected tree, map monetary/validation callers and relevant reuse; prepare the ordered decision closure in the core card | Exact source/reuse/caller map, declared B/profile boundary and named owner/input/output for every unresolved contract slice; no guessed bytes | P0-03–P0-14, production primitives or cryptographic assurance |
| W / teammate | P1-04's existing-record native writer portion | A focused actual storage change with repeatable interruption/reopen/concurrency evidence on Linux; original records and recovery artifacts preserved | New PQ key schema, coverage/allocation H2 or funded restore |
| S / teammate | P3-01 intake plus one bounded P3-02 accepted-effect/checkpoint correction, using the existing DB/process | Explicit source-view assumption and real-DB replay/interruption comparison against clean expected state; any already-correct boundary has recorded evidence rather than a redundant rewrite | Final B wire adapters, full declared history or live P3-05 |
| N / owner | P2-01/02 preparation and P2-03/07 reward-source mapping | Explicit isolated development-profile proposal/manifest and independently specified reward/acceptance cases; inherited test limits recorded | Approved public D07 values, H3 funding, full P2 or ASIC qualification |

C, W and S can start those independent assignments together. N remains with the owner and advances as its specific inputs arrive. A frontend-only contributor receives the narrower P3-03 consumer slice, with a separate full S owner retained. The concrete steps, file boundaries and focused checks live in the linked cards; do not create a second task list from this table.

### Closing a missing input without guessing or repeated permission requests

1. The producing lane resolves ordinary implementation choices within the accepted scope: existing method placement, minimal record/API changes, the selected platform's persistence primitives and bounded test setup. It records the choice and evidence in the existing PR/spec. Routine choices do not need another product-owner approval.
2. A consumer names the exact missing field/operation and the assertion it prevents, then requests it from C/N or its designated producer. For example, W requests material kind/version/length plus reconstruction errors, not a vague declaration that all H1 is finished. Continue the independent work listed above.
3. The producer's usable handoff states the concrete representation/semantics, selected source and contract revision, callable boundary or field mapping, relevant failure behavior and a reproducible example/check. The consumer verifies the first assertion using that same revision. A bare API name, TODO value or self-declared READY flag is insufficient.
4. An unresolved decision that is itself assigned to C/N is work to investigate and close, not an instruction to wait indefinitely for the owner to supply an implementation. Escalate only a concrete material change to the accepted product/security claim, monetary rules, release scope or paid/public action, with the smallest researched alternatives.
5. If a settled value changes, the producer names affected consumers and checks before they adopt it. Update the existing normative definition and corpus once; retain unchanged evidence. Do not copy a private variant into each lane or add adapters for hypothetical future formats.

Fixed deterministic fields can become implementation-ready before the complete release freeze. Measured limits, physical hardware and independent review keep their own later gates. That separation does not permit a weaker signature mode, validation bypass or a different monetary meaning in the controlled B scenario.

## 4. Early results that prevent circular waiting

| Producer → consumer | Observable result | What it does not claim |
|---|---|---|
| C → W/N/S, H1 | Acknowledged settled sections of the one normative contract and matching test vectors | Final measured release values or independent cryptographic approval |
| W → N, H2 | Disposable keys generated by the real selected API, durably saved and independently imported/verified from backup; payout reservation committed before exposure | A reward-funded wallet restore already passed |
| N → W/S, H3 | Real reward outpoint, amount, accepted context and exact maturity predicate using C output and W payout | All P2 cases or physical ASIC qualification passed |
| C/W/N → S, H4 | Reward → mature → pay/change → receive/spend → restart → restore/spend on real node paths | Service projections automatically agree |
| N/S/W → integration, H5 | Declared views/coverage and consistent node/SQL/API/browser results at the specified checkpoints | Current UTXO, historical acceptance and wallet spendable balance are identical views |

The output builder goes to N before the full wallet UI. H2 does not wait for funded P1-06. Software funding does not wait for a physical ASIC. A direct-node wallet does not depend on explorer availability. Service component tests can precede H4; live payment qualification cannot. The complete contracts remain in [H0–H7](../details/DELIVERY_HANDOFFS.md).

## 5. Branches, review and merge boundaries

| PR / branch | Initial base | Scope and completion boundary |
|---|---|---|
| Existing #29 / sync/rusty-kaspa-integration | master | Selected synchronization and its own review/checks; MVP work adds no requirement to it |
| MVP foundation / mvp/core | sync/rusty-kaspa-integration | This prepared plan/intake, followed by the bounded core scope; no promise to finish the entire MVP in this PR |
| Wallet contribution / mvp/wallet-storage | mvp/core | First bounded storage/H2 slice; subsequent payment/recovery slices use the same W ownership |
| Services contribution / mvp/services | mvp/core | First bounded existing-pipeline slice; live P3-05 closes only with real shared evidence |
| Optional N contribution / mvp/mining-network | mvp/core | Remaining N implementation when a separate reviewable change exists; no empty branch/PR is required |

The foundation is [PR #33](https://github.com/qaspa-org/qaspa/pull/33). Child names describe the intended bases when an implementation assignment starts. Create no empty PRs, automated reviewer assignments or new issues just to mirror every package.

1. Read root and applicable nested agent instructions, then create each contribution from the recorded foundation revision in a separate worktree/checkout. A shared worktree requires explicit nonoverlapping ownership.
2. Keep wallet and services as sibling contributions. Neither imports the other's unreviewed implementation as a shortcut to a missing public interface.
3. The integration owner absorbs relevant #29 updates into mvp/core and checks their impact. Consumers update from that agreed foundation; they do not assemble independent mixtures of #29, #20 and upstream cherry-picks.
4. Do not merge MVP work back into #29. In this independently mergeable-core arrangement, do not merge full W/S child branches back into mvp/core either. A genuinely shared primitive belongs in a small reviewed core change with explicit consumers.
5. After #29 merges, retarget/rebuild mvp/core on current master and verify the diff contains only its own intended changes. Record the old parent and foundation tips before adapting a squash/rebase history; moving the PR base alone may leave previously integrated commits in the displayed diff.
6. Merge core only after its own bounded implementation, real checks, repository requirements and supported-target behavior are satisfied. Final wallet/service completion is not an artificial core gate; a real build/runtime dependency still must be resolved.
7. After core merges, retarget remaining child PRs to current master, inspect their own diffs and rerun impacted checks. The integration owner coordinates the new base; never overwrite another contributor's changed head or uncommitted work.
8. Assemble H4/H5 and final B evidence on the actual combined candidate. A separate integration PR is needed only for real code/test corrections. Independently green branches do not qualify their combination.

If #29 merges before a child starts, use the equivalent updated foundation over master; do not recreate an obsolete stack. Parent CI success is evidence for that parent SHA only. The foundation remains Draft during implementation; this planning commit is not a ready-to-merge production core.

## 6. Single owners of shared changes

| Surface | Writer / coordination rule |
|---|---|
| Normative PQ contract, shared public corpus, output/class/opcode and resource constants | C; W/N/S review their consumed sections |
| Wallet key schema, coverage, export/import, allocation and local writer | W; C defines and reviews the cryptographic material/reconstruction contract |
| Signer and mass adapters | C; W calls them instead of writing another signer or fee model |
| Wallet generator files shared by resource and operation changes | C owns the initial signer/mass slice; transfer a named file to W after that handoff. Record this in the existing PR before concurrent edits |
| Identity/genesis, reward construction and fixtures | N with C review; S consumes consensus-derived meanings |
| Index schema/checkpoint and API/socket state projection | S, using N/C meaning and W balance-view requirements |
| Root manifests, lockfiles, common CI and release manifest | Integration or one explicitly delegated writer; batch necessary changes |

Use existing modules and storage. No new event bus, wallet database, generic crypto/provider registry, distributed wallet coordinator, invoice registry or extra explorer. First B does not add wallet RBF/fee-bump/on-chain abandon; keep safe original-operation retry. A compatibility requirements remain in the shared B foundation, while invoice behavior stays deferred.

Preserve clear responsibilities and one owner per capability within those modules. Do not reorganize unrelated folders, introduce an interface without a present consumer, or copy a calculation solely to make a contribution appear independent. A shared primitive stays with its producer. Refactor only the concrete seam necessary for the assigned behavior, and include its affected consumers in that change.

## 7. Execution receipt and current limits

Use the existing [task brief](../TEAM_EXECUTION.md#6-copyable-task-brief) and handoff receipt. At dispatch, fill owner/reviewer, exact source and contract/corpus revision, allowed paths, first result, actual checks, missing inputs and next consumer. Logical operation names in the briefs are requirements, not an instruction to introduce new interfaces or a task-tracking service.

Record **Defined**, **Implemented** and **Qualified** separately. Accepting an early H2 or component slice does not mark its full parent package complete. Retain the later funded restoration, live service, network/ASIC and release assertions in the owning package until evidence exists. Use NOT RUN for an unexecuted check; pending/skipped CI is not PASS.

For a filtered test invocation, verify that the intended tests actually ran; zero matching tests, disabled assertions or successful cleanup do not establish acceptance. Existing regression tests retain their actual input profile and guarantee. In particular, simulation, classical payout or skipped proof-of-work cannot stand in for the normal B funding/relay result; see the core and mining cards for source-checked entry points and their limits.

The next core result is H0/H1 plus real primitives; the next W result is H2; the next S result is an authoritative component path ready to consume the shared ledger. All final protocol values, measured limits and full MVP runtime claims remain subject to the existing [qualification plan](../QUALIFICATION_PLAN.md).

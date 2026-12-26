# MVP B — Execution Start and Parallel Assignments

**26 December 2026 · First public Testnet.** Use the [complete assignment](testnet-87/GOAL.ru.md), [execution instructions](testnet-87/README.md) and [ML-DSA-87 and QuHash plan](TESTNET_87_QUHASH.md). The earlier ownership and source snapshots below retain their historical context. Verify current assignments and dependencies before editing.

**Updated:** 9 December 2026. Master source snapshot `f294ded87468b69edb025a2bca72f7e541f284b6` already includes Mining #34 (`d0412f4e`), Wallet #37 (`8956a469`) and Services #35 (`3504f693`). Sync #29 and Core #33 are merged. All follow-ups use master; never re-merge the original feature branches after squash.

[Wallet #58](https://github.com/qaspa-org/qaspa/pull/58) (`mvp/wallet-recovery`, observed head `09ef27e3`) is assigned to **Artem (`artemrootman`), W**, for residual W3–W5/G4 qualification and narrow Wallet fixes. [Services #55](https://github.com/qaspa-org/qaspa/pull/55) (`mvp/services-recovery`, observed head `e469c7a2`) is assigned to **Artem (`artemrootman`), S**, for the remaining original P3-01–P3-05 acceptance together with the already assigned service-side G7/G8/G9 recovery, integrated E2E, release bundle and runbook. Both are Draft and target master; at this snapshot both contain master `f294ded8` with zero commits behind. This is one Services continuation, not a reason to create a third Services PR. Wallet implementation stays in #58. Independent public identity, full-depth node pruning, physical ASIC, public economics and release authorization retain their C/N/owner boundaries.

**Immediate execution — closed shared pilot (9 December 2026):** the owner clarified that the first shared environment is one server for the owner and Artem, with real PQ devnet nodes/mining and persistent state. Follow the [pilot boundary](../QASPA_MVP.md#closed-shared-pilot--owner-clarification-9-december-2026): C/N supply the [persistent node/miner launcher](../../../testnet/pilot/README.md) (three nodes, two miners by default, optional third, adjustable shared pacing/thread budget) and producer evidence; Artem continues #58/#55 and the existing bundle/runbook. Reuse current profile/operations, keep stop and explicit reset distinct, and do not add a generic configuration framework. Public genesis/bootstrap and independent-network qualification follow this controlled milestone.

**Public Testnet (owner-approved, 9 December 2026):** [owner-approved Public Testnet execution split](../QASPA_MVP.md#public-testnet--owner-approved-execution-split-9-december-2026). Artem owns #55 implementation and #58 Wallet recovery, plus preparation of the existing service deployment and wallet compatibility for the approved Testnet profile. C/N deliver the single public genesis/identity/profile and seed/bootstrap contract. Integration consumes merged #60, retains the #65 merge-source combined receipt and coordinates final release-candidate same-checkout evidence and non-author operator rehearsal. Faucet is deferred; no deployment or expenditure is authorized here.

Start from [STATUS.md](../STATUS.md) and [Remaining Work & Acceptance Ledger](../REMAINING_WORK_LEDGER.md). Wallet: [WALLET_GOAL.md](WALLET_GOAL.md), [WALLET.md](WALLET.md). Services: [SERVICES_GOAL.md](SERVICES_GOAL.md), [SERVICES_RELEASE.md](SERVICES_RELEASE.md), and [NETWORK_RECOVERY_RELEASE_GOAL.md](NETWORK_RECOVERY_RELEASE_GOAL.md). Mining: [MINING_NETWORK.md](MINING_NETWORK.md) and append-only [MINING_NETWORK_RECEIPT.md](MINING_NETWORK_RECEIPT.md). The old intake and first-assignment topology below are historical planning/provenance; they do not authorize recreating the merged PRs. Public identity/bootstrap, owner-deferred physical ASIC and public-profile network qualification remain with N/C; controlled-profile full-depth software recovery is already qualified in [Mining receipt §46](MINING_NETWORK_RECEIPT.md#46-mining-software-continuation-qualified-through-full-depth-recovery--10-december-2026), while the shared pilot retains its [separate integration receipt](../STATUS.md#closed-shared-pilot--integration-receipt).

**Operator web/CLI handoff — 11 December 2026:** the owner-requested [OPERATOR_ONBOARDING_GOAL.md](OPERATOR_ONBOARDING_GOAL.md) assigns the receiving teammate the bounded node/ASIC onboarding implementation through installed E2E, recovery and independent-use evidence. It follows the [web-first plan](../research/QASPA_OPERATOR_WEB_FIRST_PLAN_2026-12-11.md), consumes existing C/N and Services ownership/artifacts, and includes Claude Code role/model/effort guidance. The critical review makes first access, role payload, explicit external Bridge mode/single config writer, cold-tip bootstrap and interruption/reboot assertions concrete; owner-deferred physical ASIC remains separate from software delivery. Wallet clients, protocol work, fleet management and public deployment remain outside this assignment. This is a separate operator delivery; it does not recreate or take over #55/#58/#73.

Read the repository [agent instructions](../../../AGENTS.md), [product scope](../QASPA_MVP.md), [team rules](../TEAM_EXECUTION.md) and the relevant phase before starting. Keep publication and discussion in qaspa-org/qaspa. Do not publish in upstream repositories or create upstream cross-references revealing this fork; record upstream provenance as plain SHAs and paths. Pass this boundary to every helper.

For the append-only upstream synchronization journal, current baseline, PR/merge commits and exact qualification receipts, see [UPSTREAM_SYNC_HISTORY.md](UPSTREAM_SYNC_HISTORY.md). The full target-side history for Sync #29 (223 PR commits plus its merge commit) is frozen in [UPSTREAM_SYNC_PR29_COMMITS.tsv](UPSTREAM_SYNC_PR29_COMMITS.tsv). The 55-row [source-to-target provenance crosswalk](UPSTREAM_SYNC_SOURCE_TARGET_CROSSWALK.tsv) now records 29 direct source-provenance mappings plus 3 patch-level source/target matches (32/34 implement rows). Two aggregate upstream merge rows still lack a one-to-one target SHA; their constituent-level mapping remains explicitly unresolved rather than guessed. Twenty retain rows correctly have no new implementation commit, and one retain row has explicit test/compatibility evidence. These references are provenance, not by themselves proof that every source hunk was fully ported. The detailed per-commit inventory remains pinned in PR #18 until that Draft is merged.

**Branch-local architecture coordination (7 December 2026):** [RQ-01–14 decision criticality and C/W/N/S handoffs](../research/MVP_DECISION_IMPACT_AND_HANDOFFS_2026-12-07.md), with original [Kaspa technical study](../research/KASPA_PQ_ARCHITECTURE_COMPARISON_2026-12-07.md) and [further comparisons](../research/KASPA_PQ_DEEP_TRADEOFFS_2026-12-07.md). These documents are research, not extra work packages or automatic CI/merge blockers. **C:** keep the single source of payment bytes and strict monetary classes. **W:** complete W1/H2 without adding speculative derived-key infrastructure. **N:** retain independent accepted-state/reorg fixtures, no hash-queue port yet. **S:** index canonical accepted money and history completeness, not an accumulator implementation. Refresh exact master and follow-up SHAs before the next integration; the original stacked branches are merged.

## 1. Historical source intake and current scope boundary

| Input | Exact snapshot | Use |
|---|---|---|
| Code foundation, PR #29 | f9e14aa70fd548a9c395a0ebe8804e12ce4c8e4b; tree b1b231c2889c500b0a9ec8f77776ea7d20731769 | Starting code for mvp/core; selected synchronization remains owned by its current workstream |
| Accepted product requirements and repository instructions | master a306bbc0cf11716c99c99d6bceb938d136a7d2e0; tree 68caea97dc4a3bf1a4e9d2bbf2cdefca49be6581 | The eight newer product documents and AGENTS.md are already carried by foundation commit 58323105566f9f0d5ffd53353d35e126438e88a3; compare later changes instead of importing them again |
| Synchronization ledger, PR #18 | 84297986a9921ccee03f4c43b63e17163b10506a | Consume the selected 55 PORT/ADAPT rows and their actual integration disposition once; this MVP does not reduce the full sync assignment |
| Separate source intake, PR #20 | 30b16d0f6f046d64e62fb3314b1798cad66faa85 | Inspect relevant security/service changes not already adopted by #29; no wholesale import or takeover |
| Later invoice proposal, PR #19 | 3696ea1683149d370ec1a84a90e84235a77f0592 | Reference only; B first and unchanged released-B compatibility take precedence over older Genesis-invoice wording |

These refs are the recorded intake, not a permanent instruction to stay on an old parent. Before the first code edit and each integration, compare the actual parent head with this snapshot and record relevant changes. Older SHAs in source-review paragraphs elsewhere are historical observations, not the selected execution baseline. Every consumer records the exact mvp/core commit and contract/corpus revision it actually uses.

The initial implementation/controlled qualification platform is **native Linux x86_64**, with separate local/development network data directories. This bounds the first storage and integration work; it does not declare public release parameters, hardware support or additional platforms qualified. No paid infrastructure or public network launch is part of this preparation.

The original intake lacked the final compact B output and wallet. Those candidate implementations and shared corpus are now in master; public protocol freeze and combined recovery/release qualification remain open. Use current status rather than the historical intake for execution.

## 2. Current assignments and next results

| Assignment | Accountable owner | Existing packages | Current next result / retained scope | Detailed brief |
|---|---|---|---|---|
| Common contract and foundation | Owner / C | P0-01–P0-14; P1-01–P1-03; necessary bounded node adapters | Settled contract sections and vectors; real shared output/verifier/signer/resource primitives | [Core](CORE_FOUNDATION.md) |
| Wallet and recovery | Artem (`artemrootman`), W / #58 | P1-04–P1-07; wallet part of P1-08 | Residual W3/W4 recovery matrix and exact-source W5/H4; preserve merged H2/storage | [Wallet](WALLET.md) |
| Mining and network | Owner / N | P2-01–P2-09; node/reward part of P1-08 | H3 real reward and maturity evidence after C and H2 inputs | [Mining/network](MINING_NETWORK.md) |
| Service pipeline | Artem (`artemrootman`), S / #55 | P3-01–P3-05; assigned P3-06/P3-07 contribution | Original Services residual acceptance plus G7/G8/G9; one service continuation | [Services/release](SERVICES_RELEASE.md) |
| Common release assembly | Owner / integration; C remains accountable for P0-15 | P0-15, P3-06–P3-08; shared H4–H6 | Measured release freeze, reproducible candidate and completed B gates | Services/release brief plus existing qualification plan |
| Later invoices | Deferred until B is released | P3-09 and P4-01–P4-08 | H7 against actual released B artifacts | Existing Phase 4; no implementation assignment now |

The mapping covers the existing 40 B and 9 later-A packages. Shared results, tests and LOC are counted once. P1-08 is one C/W/N join with one integration owner, not three implementations. P0-15 is not complete because the earlier deterministic contract is ready. The owner explicitly assigned the current W/S follow-ups to Artem on 9 December 2026; reviewer requests remain separate and are not assigned automatically.

## 3. Historical start order and retained prerequisite rules

The first-delivery rows below describe the original intake. Preserve their dependency boundaries, but use §2 and §5 for the current #58/#55 work; completed storage, H2 and original service implementation are not new assignments.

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

| Active PR / branch | Base | Owner and completion boundary |
|---|---|---|
| [Wallet #58](https://github.com/qaspa-org/qaspa/pull/58) / `mvp/wallet-recovery` | `master` | Artem, W: residual Wallet recovery and exact H4 evidence. |
| [Services #55](https://github.com/qaspa-org/qaspa/pull/55) / `mvp/services-recovery` | `master` | Artem, S: remaining original Services acceptance and assigned G7/G8/G9. |
| [Documentation #59](https://github.com/qaspa-org/qaspa/pull/59) / `docs/stage-b-post-merge-recovery` | `master` | Integration: current routing and evidence boundaries; preserve active combined-run head checks. |

The original #29 → #33 → #34/#37/#35 stack is merged. Its branches and receipts are provenance. Do not recreate them, re-merge squashed source branches, or create duplicate work merely because Git reports historical commits ahead of master.

1. Re-read actual master and active branch heads before each write. At the 9 December handoff all three active branches contain `f294ded8`; no master synchronization commit is needed merely for freshness.
2. Keep Wallet and Services follow-ups as siblings. Exchange canonical H3/H4/H5 artifacts and contracts; do not merge one unqualified sibling into the other or create circular base dependencies.
3. If master advances, inspect the delta and use an ordinary merge into a behind follow-up, preserving collaborator history. Never overwrite a concurrently changed head, rebase a shared branch, force push or import the old feature twice. Coordinate shared-file changes with integration.
4. Keep #55/#58 Draft until their owned acceptance and applicable required checks are satisfied. Review submission and implementation ownership are distinct; no automatic reviewer assignment or protection bypass.
5. During master H5, the workflow verifies the live master head before and after the join. Update #59 on its own branch, then merge only at a safe terminal boundary; afterward synchronize any actually behind follow-ups and qualify the affected combined candidate. A docs-only commit is not a reason to falsely transfer an earlier PASS to a new SHA.
6. Retain exact source/check/artifact provenance. Independently passing producers do not qualify their combination; final integration uses the existing combined gate.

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

The next W result is qualified residual recovery in #58; the next S result is completed original Services acceptance and G7/G8/G9 in #55. Integration owns the exact combined receipt; C/N retain public protocol, identity, hardware and full-depth network gates. All final protocol values, measured limits and full MVP runtime claims remain subject to the existing [qualification plan](../QUALIFICATION_PLAN.md).

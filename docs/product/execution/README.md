# MVP B — Execution Start and Parallel Assignments

**Prepared:** 6 December 2026. **Current delivery:** a Draft foundation PR and executable task briefs. No new production implementation, frozen wire contract, runtime qualification or network launch is established by these documents.

**Accepted topology:** synchronization PR #29 → MVP foundation PR → independent wallet, mining/network and service contributions. The owner keeps C, N and integration. W and S can be assigned separately. This directory refines the existing 49 packages; it creates no additional product scope or mandatory PR per package.

Read the repository [agent instructions](../../../AGENTS.md), [product scope](../QASPA_MVP.md), [team rules](../TEAM_EXECUTION.md) and the relevant phase before starting. Keep publication and discussion in qaspa-org/qaspa. Do not publish in upstream repositories or create upstream cross-references revealing this fork; record upstream provenance as plain SHAs and paths. Pass this boundary to every helper.

## 1. Selected source and what is still open

| Input | Exact snapshot | Use |
|---|---|---|
| Code foundation, PR #29 | f9e14aa70fd548a9c395a0ebe8804e12ce4c8e4b; tree b1b231c2889c500b0a9ec8f77776ea7d20731769 | Starting code for mvp/core; selected synchronization remains owned by its current workstream |
| Accepted product requirements and repository instructions | master a306bbc0cf11716c99c99d6bceb938d136a7d2e0; tree 68caea97dc4a3bf1a4e9d2bbf2cdefca49be6581 | Bring the eight newer product documents and AGENTS.md into the foundation branch; do not use older plan copies from the sync branch |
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
| W storage | Existing storage/cache/export inspection; native writer/atomic replacement and interruption checks using existing test records | P0-05/P0-11 key kind/version/suite/length, reconstruction/import API and chain/account interpretation before persisting new B keys | H2 uses synthetic keys; actual funded restore remains H4 |
| W payments | Existing operation/UTXO/RPC flow analysis and timeout/restart scenario design | Real C signer, key lookup, mass/preflight and transaction-ID/prevout contract before integrating payment execution | H3 funding and H4 real send/restore/spend |
| S pipeline | Existing DB/checkpoint inspection, exact-number handling, fixture structure and unavailable/stale UI behavior | Defined public identity/address/script/amount/state/capability fields before final parsers and node adapters | H4 real ledger plus H5 reconciliation; mocks do not close live E2E |
| N mining/network | Source/profile inventory, harness preparation and hardware availability planning | H1 output/identity/resource contract; H2 covered payout key for H3 | H4 spend/restore and separate DAG/network/physical ASIC qualification |
| Release assembly | Existing packaging/operator configuration inventory and required-evidence map | Actual component artifacts and qualification receipts for a candidate | P0-15 and all applicable B gates before public readiness |

**Wait for the specific consumed input, not the whole upstream PR or a completed MVP.** Do not invent protocol bytes, key serialization or money state to keep a dependent step moving. Continue a listed independent step, and name the missing field and its producer in the existing task/PR.

The first dispatch is three parallel starts: C selects and settles the common contracts; W prepares the existing storage boundary; S prepares the existing service boundary. A frontend-only contributor receives the narrower P3-03 consumer slice described in the S brief. N work remains with the owner and advances as its particular inputs arrive.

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

Only the foundation PR is created by this preparation. Child names describe the intended bases when an implementation assignment starts. Create no empty PRs, automated reviewer assignments or new issues just to mirror every package.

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

## 7. Execution receipt and current limits

Use the existing [task brief](../TEAM_EXECUTION.md#6-copyable-task-brief) and handoff receipt. At dispatch, fill owner/reviewer, exact source and contract/corpus revision, allowed paths, first result, actual checks, missing inputs and next consumer. Logical operation names in the briefs are requirements, not an instruction to introduce new interfaces or a task-tracking service.

Record **Defined**, **Implemented** and **Qualified** separately. Accepting an early H2 or component slice does not mark its full parent package complete. Retain the later funded restoration, live service, network/ASIC and release assertions in the owning package until evidence exists. Use NOT RUN for an unexecuted check; pending/skipped CI is not PASS.

The next core result is H0/H1 plus real primitives; the next W result is H2; the next S result is an authoritative component path ready to consume the shared ledger. All final protocol values, measured limits and full MVP runtime claims remain subject to the existing [qualification plan](../QUALIFICATION_PLAN.md).

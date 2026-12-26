# Plugins. Contracts and verifiable behaviour

20 December 2026 · Addendum to the [implementer assignments](QASPA_TS_WALLET_PLUGIN_IMPLEMENTATION_2026-12-20.md) · [PR order](QASPA_TS_WALLET_PLUGIN_DELIVERY_2026-12-20.md) · [Draft types](fixtures/ts_wallet_plugin_contracts.mts). This defines the boundaries of the first implementation. The names of new fields are a proposal to be checked in PLAN and CORE. The current formats of already signed packages and accepted ADRs remain unchanged. References to existing APIs are pinned to commits.

| Implementer | Sufficient section | What to show at handover |
| --- | --- | --- |
| CORE | 1 | Typed declaration → exact data → predictable Core decision |
| PLAN and JOIN | 1–2 | Selection and refusal on real bytes. A restart preserves the bindings |
| CHAIN and KIT | 1–2, 4 and 6 | Three independent authors, conflict resolution, permitted diagnostics |
| LMU and TEMPLATE | 3, 5 and 6 | Installation, new version, revocation, recovery and absence of leaks |
| PROBE, RUN and HOST | 3–6 | Real access limit, confirmed consequences and closing of resources |

## 1. What the author enters and what the host receives

**Verifiable example.** Review opens a check point. «Title rules» open their own point `titles/checks@1`. The built-in length rule and an external package with local ID `component` use the same `add` operation and schema `review/title-rule@1`. The identity of the rule itself is the confirmed installation plus the contribution ID. For settings, account separately for the point owner, the scope and the user. The contract revision number and the package version number are independent.

**Order of the experiment.** Starting from an empty installation, select only the external package. It has one mandatory dependency on «Title rules», and those on Review. A composition of three releases must result before our length check is added. Then connect our check from the host bundle as a separate consumer of the same point and repeat the test with two rules. Do not write it inside the point owner's manifest with a dependency on itself. That way the control example does not hide a transitive installation bug. Removing the external package leaves our check working.

In the [TypeScript file under check](fixtures/ts_wallet_plugin_contracts.mts) the roles are collected side by side to check consistency. In the product they belong to different owners. The file is not copied as a whole into a shared library.

| Proposed type | Owner | Meaning |
| --- | --- | --- |
| `Label`, `TitleRules`, `Evaluate` | Author of the function contract | Public shape for one profile. An external author sees only understandable fields and a return with two outcomes. The host reports an execution error |
| `AddInput` → `Envelope` | Owner's typed binding and the EF packager | Only `id`, `value`, and, where optionality is supported, also `required`. Default `true`. For cards with a placement schema — a separate form from the [migration plan](QASPA_TS_WALLET_PLUGIN_EF_MIGRATION_PLAN_2026-12-20.md#1-what-developers-see) |
| `Binding`, `Demand`, `ProposedRelease`, `ProposedInput`, `ProposedPlan`, `Selection` | PLAN and JOIN | Proposal to replace the flat list of points in planning. Input from the verified side. These types carry no right to run |
| `Basis`, `Preview`, `Apply`, `ApplyOutcome`, `Click`, `EvaluateResult` | Private host types | Material for the adapter and the checks. The client does not create bases or permissions. `accepted` means an accepted attempt and does not promise a successful enablement |
| `Observation`, `Inspection` | KIT read adapter | Bounded answer about an attempt. Publication and acceptance states are taken from the existing LMU types. Do not give out raw errors, permissions or working data |

The author input `titleRules.checks.add({ id: "component", value: { label: "Component", message: "Add a component name" } })` must, after packaging, produce exactly this record of the [current Core](https://github.com/agent-teams-ai/extension-foundation/blob/da5a3d667074336a64d62df70aa03d8f60c14400/packages/core/src/features/contributions/point-contracts.ts#L10-L19).

```json
{
  "schemaVersion": 2,
  "id": "component",
  "extensionPoint": { "id": "titles/checks", "revision": 1 },
  "contract": { "id": "review/title-rule", "revision": 1 },
  "operation": "add",
  "required": true,
  "payload": { "label": "Component", "message": "Add a component name" }
}
```

- The author input does not contain the publisher or provider name, the point and schema coordinates, the operation or the format version. The publisher is confirmed separately. If one operation has several schemas, the owner ships differently named constructors. Do not pick the first row of an array.
- The packager does not spread arbitrary fields of the input object into the record. Reject an attempt to substitute reserved fields even through a variable or a non-TS client. The input is copied, and the resulting snapshot is independent of changes to the source object. The declaration is not executed during discovery. The domain contract is published separately from the implementation. The example validator of the probe proves only the shape of the fields. For a real profile, restrict length, invalid characters and the rendering method before admission.
- The host uses a trusted profile validator. It checks the full set of one candidate, including duplicates and budgets. `contributionsForBinding` only selects from an already accepted result. Check the whole set; do not glue successful pieces together after an overall refusal. The old five-field format lacks exact coordinates. Automatic translation and fallback reading are forbidden.
- The previous modern record and the previous release manifest are different objects. We check the first on the same Core contract. The second may require repackaging and signing. Do not promise planner backward compatibility on the basis of the number 2 in the record.

## 2. Compatibility and owner selection

**Minimal change of PLAN data.** [Currently](https://github.com/agent-teams-ai/extension-foundation/blob/da5a3d667074336a64d62df70aa03d8f60c14400/packages/artifact-planner/src/features/artifact-planning/model.ts#L1-L44) `Release.extensions` has no proof of the owner. In the proposed format `offers` belong to the release that publishes them, `extensions` contain a need with a contribution ID and a reference to the owner, and `hostOffers` contain only host points. The version range of the mandatory provider is taken from `requires`. When there is no explicit range, the packager derives a verified constraint from the author contract. If there is no such constraint, end packaging with a diagnostic. Do not substitute `*`. For one link, a package keeps a single source of the range. An optional link does not produce `requires`. For `hostOffers` the already existing `PlannerInput.hostRevision` is used. The host confirms a consistent snapshot of the offers at this revision. It is also written into `Selection.provider.revision` for `kind: "host"`.

Example fragments of an owner's and a consumer's manifest. These are not two new `schemaVersion` records and not a ready input for the published `readReleaseManifest`.

```json
{
  "offers": [{
    "point": { "id": "titles/checks", "revision": 1 },
    "operation": "add",
    "contract": { "id": "review/title-rule", "revision": 1 }
  }]
}
```

```json
{
  "requires": [{ "id": "demo/titles", "range": ">=1.0.0 <3.0.0" }],
  "extensions": [{
    "contributionId": "component",
    "owner": { "kind": "plugin", "publisher": "demo", "pluginId": "demo/titles" },
    "point": { "id": "titles/checks", "revision": 1 },
    "operation": "add",
    "contract": { "id": "review/title-rule", "revision": 1 },
    "required": true
  }]
}
```

**Algorithm for one snapshot.**

1. The verifier confirms the publisher, ownership of the name, the target environment, immutable bytes and the conformance of the description. The planner strictly reads the confirmed manifests and checks budgets, uniqueness and completeness. Do not pass one plugin ID with different publishers into one candidate set. Owner aliases are not part of the first profile. On ambiguity return a refusal. A flat point name does not give the right to declare it.
2. For each consumer version, separately group the **mandatory** requirements by owner. Check host points against `hostOffers`. For each provider build the intersection of range, target, publisher and the full set of exact bindings. Pass the admissible ranks into [normalization](https://github.com/agent-teams-ai/extension-foundation/blob/da5a3d667074336a64d62df70aa03d8f60c14400/packages/artifact-planner/src/features/artifact-planning/planner.ts#L143-L181) through the already existing dependencies. Do not filter versions globally because of an unsuitable alternative of a consumer. Repeated requirements for one binding with different contribution IDs do not require a repeated installation.
3. Preserve the semantics of an explicit `peer`, the budget, cycles, the previous plan and permitted changes. If an incompatible owner is pinned, reject the current request. A final check only after selection does not replace solver constraints, otherwise an admissible alternative is lost. For the first profile the graph has one target. A mixed Node/Wasm set must be explicitly declared unsupported if there is no confirmed single delivery profile.
4. Check optional needs only on the selected set, without installing or changing a version for their sake. After the selection is fixed, each record has exactly one outcome — a permitted binding, an admissible omission with a reason, or refusal of the whole candidate. For the shape and semantics of the payload, Core and the profile owner have the final word. Optionality does not hide a forbidden operation or damaged data. If the selected provider forbids an optional operation, return a refusal. Do not change the release without a request so as to turn a prohibition into an absence.
5. Keep `selections` and `omissions` in the canonical decision together with the exact releases. A binding references only a selected release with the same digest or a verified host revision. Sort reproducibly by full identities and contribution ID, independent of traversal order. On reopening, check the decision against the confirmed bytes. A control substitution of the owner ID with the same versions must be rejected. Changed bytes are subject to replacement permission, an explicit change of route to a separate rebinding permission. Do not permit replacing the publisher under the old installation.
6. Do not pad the previous policy's input with invented data. Keep the historical lock with the old reader for rollback. For the transition build a new plan on confirmed releases and explicitly compare composition, bindings and rights. When there is no proof of the plugin point owner, request a reissue. Do not present an old lock as a new one. Support for old host points is possible only with unambiguous confirmation and a separate migration check. The new `prior` needs both the bindings and the omissions. On a transition from an omission to an active contribution, show the change, check `changes` and obtain a new confirmation. Do not silently activate an add-on when the owner is discovered.

**Completeness.** The packager builds requirements from the same declarations that are shipped in the artifact. JOIN matches the lists by ID within a release and checks equality of all coordinates and of mandatoriness, and the absence of extra, duplicate and lost records. The point owner is determined from the verified binding description. Pass Core the exact effective set of points for the specific candidate. Since [Core indexes by ID and revision](https://github.com/agent-teams-ai/extension-foundation/blob/da5a3d667074336a64d62df70aa03d8f60c14400/packages/core/src/features/contributions/match-point-contributions.ts#L128-L167), refuse on a conflict of owners of one coordinate in the requirements of one consumer, even if one of the two owners is absent. Otherwise an optional record can reach the wrong owner. Do not include other owners' offers in the set of available points. Two identical **local contribution IDs** in different packages are nevertheless allowed.

| Case | Mandatory contribution | Optional contribution |
| --- | --- | --- |
| No suitable owner, point or point revision | No plan with this consumer release | Omission without installation, `owner-absent` or `point-absent` |
| Operation supported, the required data contract ID or revision is absent | Look for a suitable pair, otherwise refusal | `binding-absent` with the owner's original diagnostic |
| The operation is absent from an existing point, or the contract is known only for another operation | Exclude the unsuitable release, refusal if there is no variant | Refusal. Do not present it as absence |
| Invalid content of a known schema, duplicate ID, false ownership or inconsistent bytes | Refusal of the whole candidate before execution | The same refusal |
| Command forbidden by the recipient after installation | Do not execute, explain the current prohibition | Do not execute. Hide the optional function per host policy; do not rewrite the plan as «provider absent» |

The new omission names describe the planning result. Core codes and LMU refusal reasons keep their own meaning. Authorization checks do not belong to the solver.

### Set for independent verification of PLAN

Let the owner releases T1 and T2 offer only bindings X and Y respectively. Both versions are within the range. C1 requires X, C2 requires Y. The top package U depends on C. Repeat in two discovery orders. Write the expectations down by hand.

| ID | Change | Mandatory result |
| --- | --- | --- |
| P1 | Only U is requested, it requires C1 | U, C1 and T1 are selected. T does not need to be specified as a root |
| P2 | As P1, additionally T2 is pinned. X is copied into the host list | Refusal, another owner's point does not satisfy the requirement |
| P3 | Both versions of C are in the catalogue, the user chose C2 | T2 is admissible, the presence of C1 does not hinder it |
| P4 | One release of C requires X and Y at the same time | Refusal until T3 with both bindings is added. After a compatible T3 is added, only it is selected |
| P5 | For C binding X is mandatory, Y optional. T1 lacks the revision of point Y | T1, a separate omission of Y. Repeat with the operation absent from an existing revision — refusal |
| P6 | An offer of another target, an unconfirmed publisher, an extra declaration or an incompatible previous policy | A separate refusal for each reason, zero executions |
| P7 | Reopening, reordering of records, then a change of the previous binding | With equivalent inputs, the same decision. A substituted binding is rejected. Separately change only `hostRevision` with the same coordinates. The old basis loses force, the new selection references the new revision |
| P8 | The only change is exceeding a limit by one element or byte | Bounded refusal before execution. An input exactly at the limit is accepted with the other conditions correct |



## 3. Transitions and concurrent operations

**Three independent questions.** What the human permitted and whether it is in force now, which generation the state owner chose, and what each executor actually accepted and whether it released the old resources. Showing one green status when the promise completes is wrong. The host joins the facts for the screen. The single owner of switching is the current [LMU publication mechanism](https://github.com/agent-teams-ai/live-module-updates/blob/5cab66e0859c92dc69ca7bb67685ae5e1f1ef555/docs/architecture/cooperative-operation-usage.md#L235-L264). Do not introduce a second pointer to the active generation.

**One change.** The internal `Basis` from the [types](fixtures/ts_wallet_plugin_contracts.mts) represents the facts the host verifies. It includes the scope with the workspace, the user, the installation and its revision, the current generation with its revision, the policy, the permission grant, the configuration, the candidate, the exact plan and the profile. For a new installation reserve the identity in advance; the owner attests that there is no predecessor. The plan description also ties together owners, omissions, targets and the displayed data processing conditions. The client needs a safe representation and an opaque reference. Facts from the client must not be accepted as the basis of comparison. The `basis` issued by the owner is passed to LMU under the current protocol.

| Step | What to check and record | Permitted result |
| --- | --- | --- |
| S1. Preview | Exact bytes, completeness, bindings, rights and the change of conditions relative to the current installation | Show the human examples, all dependencies and the scope. A block has a reason. Execution and writing of the installation are excluded |
| S2. Confirmation | The user confirms the whole set within their scope only after a successful probe of the same bytes and profile. On apply, verify identity and the right to see the attempt, then tie the `attemptId` to the full request, including the confirmation | An exact repeat reads the original attempt. Other bytes or bases under the same ID — refusal. One confirmation cannot be spent on two different attempts |
| S3. Preparation | Before side effects, store the link to the attempt and a place for its result. Check freshness and the ability to prepare B without access to user data | No admission to new calls. Until publication A is in force while it is permitted. On a preparation error release B |
| S4. Publication | At the conditional write itself, compare the expected head and all conditions of the basis. A local check before the network call is not enough | `committed` confirms the change at that moment. `rejected` contains a refusal receipt, `refused` means a definite refusal without a receipt, `not-requested` — publication was not requested. For `unknown` see R2 |
| S5. Acceptance | Check the current head, the permission, the readiness of the required handler, the compatibility of the client command and the result of a control call | `observed` applies to a specific generation. `pending`, `failed`, `superseded`, `not-started` and `not-requested` do not confirm useful work of B. Show the panel update by revision without a reload |
| S6. Completion of A | Close the entry, remove registrations and subscriptions, wait for holds to actually finish, check the owner's report | Observe completion of the update attempt and physical release of A separately. Keep the debt until there is proof of completion |
| S7. Disabling or revocation | The owner changes the access revision and closes admission, then rebuilds the available contributions and stops work. Deleting the installation and erasing data are separate actions | An old click does not work even before the screen is refreshed. Re-enabling requires a fresh decision, a reinstall gets a new ID |

If the stores are separate, prove before admission how the holder of the publication result checks the current basis and how the recipient of an action rejects a revoked right. Absence of such a mechanism blocks this update profile. Do not attribute a single transaction to the browser and the server. The UI receives a snapshot and the revision of the permitted scope. After missing revisions it re-reads the snapshot. A closed screen drops its subscription. When there is no compatible command, show the reason and do not send the call.

**Boundary of several domains.** If related components cannot be enabled separately, prepare one consistent group in one domain. For independent domains, check the compatibility of all intermediate compositions before the first change. In the test, switch the first domain, fail the second and stop further changes. Display the actual composition of each, keep the admissible service running and forbid incompatible commands. Recovery goes through a new verified plan. An overall success status before all required executors have accepted is not allowed.

**Checks with controlled pauses.** Stop a specific step with a barrier in the test adapter, wait for the observation, perform the concurrent action, release the barrier. Compare the log, call counters and active registrations. Success after an arbitrary delay elapses is not acceptable.

| ID | Order | Outcome under check |
| --- | --- | --- |
| C1 | Two tabs received A. The first publishes B, the second tries to set C on the basis of A | Exactly one transition from A. The second gets busy or a stale basis. After the first attempt completes, the old basis is still invalid |
| C2 | Two applications of one consent with the same request. Then a different candidate under the same ID and a new ID with the old consent | One preparation and one transition. Repeats do not open access to another's attempt, substitutions are rejected |
| C3 | Revoke access before the conditional write, then in a separate experiment right after the write and before the first click | In the first, there is no transition on an expired basis. In the second experiment the transition may be committed, but there are no new accesses to data |
| C4 | Hold a call of A, accept B, press the old button, call B, complete A | The old click is rejected, a new one goes to B. The accepted call completes in A with its dependencies. The old response does not replace the result of B. A is released exactly after the holds are removed |
| C5 | Two requests in one generation. Responses in reverse order. Repeat with a change of the document, the user, the rights and the tab separately | Only the response to the current request is shown, with matching scope, user, installation, generation, document and revision. After revocation, do not show even an already received response |
| C6 | Hide a card, then disable a provider that has a mandatory and an optional consumer. Try removal and reinstallation | Hiding changes only visibility. Disabling stops dependent functions. Removal of a mandatory provider is separately blocked with an explanation. A live independent neighbour and settings are preserved. Old permissions do not come back to life |

## 4. Permission and conflict matrix

The scope here is one personal title check on TEST. The data is invented. A decision is made **for each action**. First check the visibility of the requested object, then the prohibitions in force, the exact scope and identity, the confirmed chain, the right to the specific field, action, recipient, launch method and budget. All positive grounds are needed. A refusal by any applicable policy takes precedence. The unknown blocks the action. An outsider gets the same response when the object is absent and when they have no right to learn about it. An authorized owner sees the code and the way to fix it without the document content.

| ID and participant | Permitted in this profile | Mandatory negative test |
| --- | --- | --- |
| D1. AI author | The permitted catalogue, examples, the source of a draft opened by the user for the agent to work on, checking and a separate TEST with invented inputs | Request a title from a user scenario, another's draft, granting a right, activation or confirmation on behalf of the owner. Not one action succeeded |
| D2. Builder | The specified compiler and project inputs, writing a bounded-size result | A request for network, an arbitrary dependency, publisher keys or host data. Refusal before use, the next run is clean |
| D3. Owner of a personal installation | Preview, confirmation, hiding, changing their own settings, disabling, removal and return through a new attempt | Change the scope to a shared one, to another user, or forward the confirmation to another installation. Refusal without a state change |
| D4. Document owner and command recipient | On an explicit click, confirm the current user's access to the selected document and field, pass one bounded title | Substitute the ID or revision, revoke read during computation. Check that there is no new read after revocation and that the old result is not shown |
| D5. Executable rule | Receive a string. Return only `pass` or `finding` within limits | Additional text, markup, another value, a request for a file, a launch timer, network or a document write. Do not accept the result, do not connect the capability |
| D6. Point-owner plugin and its extension | The owner declares a point, the add-on declares a contribution. In the personal profile the host passes the outcome directly to the panel, without passing the title back to another plugin | A can read, B asks to send. The link A → B does not open a data route. No rights of a parent, child plugin or neighbouring user |
| D7. Panel and diagnostics | Render local verified text without links or markup. Show the available reasons and freshness. Read only | Invoke an operation by a name from the text, embed an external image, get a raw error or receipt, read another's log. Zero effects |
| D8. Policy administrator | Restrict active capabilities, suspend an installation, view the permitted audit record | Lifting a prohibition does not by itself activate a revoked permission. The administrator role does not replace user consent and does not open personal data |
| D9. Execution owner | Run a verified release in a permitted profile, restrict and stop it, confirm completion | Move execution into a privileged process when isolation is unavailable. Explicit unavailability, no launches |

**Test of changed conditions.** Change one at a time the bytes, publisher, dependency, audience, field, recipient, trigger, limit, profile and destination point under the same right name. The previous confirmation does not fit. An expansion beyond the profile is rejected even with consent. A supported update requires showing the examples and consent anew. On refusal, leave the still permitted previous version. Substituting the publisher is not an update of the same installation.

**Conflict resolution.** The specific title point has only `add`. Check the other rows on existing suitable EF and LMU examples. Do not extend the capabilities of the first profile to pass a test.

| Proposal | Deterministic owner decision | Check |
| --- | --- | --- |
| Several `add` | Preserve the explicit order and hidden items. Place newly admitted items into a permitted group according to the [placement policy](QASPA_TS_WALLET_PLUGIN_EF_MIGRATION_PLAN_2026-12-20.md). On batch installation use a stable full identity to break ties | Change the discovery order, restart and update a version. The explicitly configured order is as before, the neighbour is not recreated |
| `observe` | Only permitted observation, without changing the result | An observer error does not change the answer and does not hinder the others. Unsubscription before the generation completes |
| `decorate` | Explicitly permitted order. The continuation belongs to the call and its generation, and is allowed once | A double continuation or one deferred until after closing is rejected without repeating the command |
| `replace` | One explicitly chosen admissible provider. A new contender does not displace the chosen one | Two contenders without a choice do not activate a replacement. When the chosen one is revoked there is no automatic switch to another |
| Different operations on one command | Explicit support for the combination by the owner is required. Without it, reject the ambiguous combination | Installation in reverse order gives the same decision. A mandatory conflict is not hidden by an omission |

This is a verifiable projection of the [permissions research](QASPA_TS_WALLET_PLUGIN_PERMISSIONS_2026-12-20.md) and the [guide](QASPA_TS_WALLET_PLUGIN_AUTHOR_GUIDE_2026-12-20.md) onto the first example. A separate policy engine, expression language and general rights dispatcher are not in the scope of work.


## 5. Recovery after partial failures

Keep only the facts needed for recovery, with their owners. The host record links the attempt, scope, confirmation, plan and a reference to the LMU result. Availability state and resource debt are rechecked at the executor. The audit log does not replace a receipt. After a restart, do not consider the former in-memory object available. Show the user the last confirmed state with its freshness, separately the unfinished attempt and the available action.

| ID and break point | Who recovers and how | When to close the test |
| --- | --- | --- |
| R1. No space to record the attempt, or a failure after reservation before publication | The host blocks the change without a durable record. It checks a found reservation with the owner. If publication is no longer possible, it closes the reservation per the protocol and releases resources | Without confirmation there is no new installation. The previous permitted A is available. A repeat does not start a second preparation |
| R2. Response lost after sending | The coordinator checks the same request and receipt through `reconcile()`, then the current head. With an unknown outcome it does not publish again and does not release a possible execution owner | Check separately a loss before the write and after it. B may already be running. Routing only by the reliable current state and rights. If it is unknown, stop the affected command |
| R3. An old receipt disappeared after an admissible log truncation | The host distinguishes an unknown historical outcome from a confirmed current head. Block repeating the old operation on a stale basis, keep the explanation | No second installation and no guess about an old success. |
| R4. B is committed, the screen is stale or the handler of B failed | The adapter re-reads the current snapshot. On a fault it disables only the affected function. Restoring the previous bytes is a separate confirmed attempt with a new generation C | A command from the old screen does not go to B. No hidden return to A. On the next change to C a late event of B switches nothing |
| R5. A call is cancelled or a limit is exceeded | RUN stops accepting, requests a stop, measures actual completion. The host ignores the late response and keeps the hold until confirmation | The error differs from a check result. The work counter is not reset on an observer timeout. The next independent run succeeds |
| R6. A is retired, cleanup hung or returned a debt | The owner keeps the original and the latest reports. A separate `retryCleanup` is admissible after a finished incomplete cleanup when a retry is permitted. Until the outcome is confirmed, a second cleanup run is forbidden | Check a hang, explicit debt and a non-retryable error separately. Check that the debt is preserved across a restart and that an already released resource is not closed again |
| R7. Restart with changed rights, unconfirmed bytes or incompatible data | The loader re-verifies the release, bindings, policy, settings and readability of the stored data. Incompatible data needs a verified transition or a separate owner decision | Disabling and data are preserved. Damaged things are not executed, unavailable ones are not declared deleted. A return through C checks current conditions just as strictly |
| R8. Failure between closing access and physical deletion | The host restores the prohibition from the owner state. Using the stored identity, it completes only the permitted unfinished operations of the specific installation | A neighbouring or new installation and separately stored data are not affected. After start there is no window of access under the old permission |

**Reading and acting.** [LMU snapshot and results](https://github.com/agent-teams-ai/live-module-updates/blob/5cab66e0859c92dc69ca7bb67685ae5e1f1ef555/src/features/update-operation/application/models.ts#L46-L140) separate the initial `firstPublication` and `completion` from a subsequent `inspect()`. A KIT poll only reads. Reconciliation with the owner is initiated by the coordinator, without a new attempt. After history truncation the [log constraints](https://github.com/agent-teams-ai/live-module-updates/blob/5cab66e0859c92dc69ca7bb67685ae5e1f1ef555/docs/architecture/cooperative-operation-usage.md#L446-L466) apply. The issuance ledger must not depend on infinite retention of old receipts. An expired reference does not create a new attempt. When observation is incomplete or unavailable, KIT returns only a freshness flag. Do not substitute invented zero counters or `not-requested`.

**Release criterion.** `settled` alone is not enough. For a retired generation check the closed entry, zero `pendingWork`, absence of holds by this work and the actual [cleanup report](https://github.com/agent-teams-ai/live-module-updates/blob/5cab66e0859c92dc69ca7bb67685ae5e1f1ef555/src/features/update-operation/application/ports/lifetime.ts#L4-L30) with `complete`, `settled` and empty `debts`. When no resource was acquired, state that. When the adapter has no observation, the number of residual operations is unknown. Compare snapshots from before the break, after restart and after recovery. If the environment cannot prove a stop after loss of the process, note the specific unsupported guarantee and do not open the corresponding profile.

## 6. How to reproduce and what to hand over

**Checks for the implementation.** In PLAN compare the confirmed inputs and selected releases against P1–P8. In CORE check the table of section 2 on the exact library codes. In JOIN repeat on bytes from the archive. In HOST perform S1–S7, then C1–C6, D1–D9 and R1–R8. For each group provide a control of the success path in the same environment. Unavailable infrastructure does not explain a refusal by a business rule.

In a clean temporary directory under Node 26.12.1. The starting directory is next to this document, including inside an unpacked archive. These commands check only the shape of the proposals and the published Core. In the working repository, its own commands and versions are mandatory for the implementation.

```sh
set -e
work="$(mktemp -d)"
cp fixtures/ts_wallet_plugin_contracts.mts "$work/"
cd "$work"
npm install --ignore-scripts --no-audit --no-fund --save-exact \
  @extension-foundation/core@0.1.0 @extension-foundation/artifact-planner@0.1.0 \
  live-module-updates@0.5.0 typescript@7.0.2 @types/node@26.6.12
./node_modules/.bin/tsc --ignoreConfig --noEmit --strict --exactOptionalPropertyTypes \
  --noUncheckedIndexedAccess --skipLibCheck false --target es2024 --lib es2024,dom,esnext.disposable \
  --types node --module nodenext --verbatimModuleSyntax ts_wallet_plugin_contracts.mts
node ts_wallet_plugin_contracts.mts
```

Expected: a successful compilation with 14 negative `@ts-expect-error` examples and seven checks of the published Core — one accepted contribution, one omission and five exact refusals. For independent control, remove the directives in a temporary copy and check for errors on all 14 lines with no unrelated errors. The [earlier planner probe](QASPA_TS_WALLET_PLUGIN_COMPOSITION_2026-12-20.md) records the initial behaviour. The future S, C, D, P and R are checked in the target repositories after implementation. A separate browser probe does not prove a server update.

In the report, for each applicable case record the ID, initial and final revisions, exact inputs without private data, the expected reason, the actual reason, the number of forbidden effects, the observation after a restart where needed and a link to the test. A critical refusal is proven if the needed reason and zero forbidden actions are visible. Distinguish the states «not performed», «not supported» and «verified». When a contract boundary changes, update the example, the negative test and the author instructions together.

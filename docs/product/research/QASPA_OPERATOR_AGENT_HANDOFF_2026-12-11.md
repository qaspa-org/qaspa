# Qaspa operator implementation handoff

**Updated:** 11 December 2026. **Purpose:** bounded instructions for an assigned implementation of the [web-first operator plan](QASPA_OPERATOR_WEB_FIRST_PLAN_2026-12-11.md). This elaborates the same accepted operator scope and estimate; it adds no protocol decision, work-package ID, release gate or public deployment.

**Execution assignment:** the owner-requested [operator Goal](../execution/OPERATOR_ONBOARDING_GOAL.md) supplies the mission, detailed sequence, acceptance matrix, Claude Code role recommendations and final receipt for the receiving teammate. Use this handoff as its supporting technical contract; do not stop at another research report.

**Current implementation state:** PR #81's documentation is merged into `master` at `d7e2c6cc496a180d6a3d4a5af6ba4cc6ebabb396`; this is not an installed operator product. Start from current default HEAD or continue the already assigned implementation branch/PR. Do not continue/remerge the closed research branch or use historical evidence SHAs as rollback instructions. Cockpit integration and the shared helper still require implementation. The public wallet remains separate; its [client comparison](QASPA_WALLET_CLIENT_OPTIONS_2026-12-11.md) does not enlarge this task.

## 1. Fixed result and exclusions

Deliver three journeys: node-only; ASIC connected to an already qualified Bridge; and self-hosted node plus Bridge. Web is primary, with the same operations available locally for console automation/recovery.

The first target is one declared Linux x86_64/systemd host profile, one package-owned node with optional Bridge, one administering operator and one named ASIC/firmware tuple when hardware evidence is claimed. Use stock Cockpit, a small Qaspa extension and the existing Bridge view. Node-only requires no PostgreSQL, Services, Bridge or wallet. External ASIC users receive a setup card/observations; device controls remain in the vendor UI/authorized tool. No device-admin credentials, firmware API, automatic manual/pilot-install adoption or multi-instance management.

Do not add a second supervisor/control stack, auth store, metrics database, worker inventory, generic execution queue, plugin/fleet platform, public miner portal or another installer/trust system. Protocol/genesis/seeds, new wallet clients, signer portability, pool accounting, desktop operator packaging and additional host platforms are outside this assignment.

## 2. Intake before code

The assigned integration owner records one short intake in the implementation PR/runbook:

| Input | Required concrete value |
|---|---|
| Implementation baseline | Exact commit/tree containing the sources being changed, with existing owners and repository instructions rechecked |
| Release source | Exact supplied artifact/source and trust inputs; the Services candidate and research branch are not interchangeable |
| Profile | Existing controlled profile or owner-approved public profile, with its expected identity; no agent-invented network/HRP/genesis |
| Host/test environment | Executed preflight: permitted provider/guest access, real systemd, image/architecture/versions, intended account/elevation, browser URL/trust, resources/TTL and external reboot controller |
| Controlled scenario | Existing C/N chain/peer/bootstrap fixture and owner, empty data-root start, expected identity and public test payout; separate from user destinations |
| Resource ownership | One writer for every shared file/directory; owned test VM, units, data roots and port allocation |
| Existing evidence | Relevant exact-SHA receipts and their limits; do not combine unrelated passing builds into a release claim |

The targeted refresh inspected master `4c9a5ce6741c3060d83246c9e77dc538d8ddfe7f`, Services #55 at `21c62b54ca46c5a7c5031f6c94f83106a2796040` and Admin #73 at `942bcc1719a673ab041b2ca564d1a139885c9a5f`. Existing Services runtime receipts at `7161a5bf` are not silently transferred to the new candidate; consume the updated binary-layout/serialization handoff described in the Goal. Recheck them at implementation time. In particular, `services/release-bundle/` is supplied by the Services candidate and is absent from the PR #81 research tree at `9cdcd07`. Coordinate that handoff with its owner; do not independently recreate or merge the Services continuation.

The first 1–2-day installed fit is already included in the estimate. Its first complete slice is:

**Stock login → packaged Qaspa page → real structured node status → one owned service action → visible result/journal → console recovery.**

Include documented initial-access credentials/URL/trust and the outcome of closing the browser/channel during an operation. Do not build the full page or parallel controllers before that slice settles the host transport, executable entry, permission path and small shared contract. The [Goal](../execution/OPERATOR_ONBOARDING_GOAL.md) is the single detailed execution/failure matrix; use its current source-bound constraints instead of duplicating them into agent-specific plans.

## 3. Work order, owners and outputs

These rows divide the existing work. They are not new product packages.

| Order / work | Writer and source boundary | Output passed to the next work | How to verify completion |
|---|---|---|---|
| 1. Installed fit and intake | Integration owner; stock packages and one disposable target | Chosen host/session/API/helper approach, exact artifact inputs and writable paths | Record the complete first slice above, intended account/elevation, offline assets/CSP and remote-browser host access |
| 2. Shared operation contract | One backend owner; existing RPC types/client, profile contract, systemd and release verification | One structured observation/result contract and finite commands/settings table: source, role, values, bootstrap/read-only/editable and restart | Demonstrate one-shot status without wallet profile/prompt/signing; reject unknown fields; consumers agree on fixtures |
| 3. Role artifacts and units | Existing release owner; supplied `services/release-bundle/` and its workflow | Verified node-only and node-plus-Bridge packages, bootstrap, units and explicit data/config paths | Fresh installed artifact without an on-host checkout/compiler; node-only dependency exclusion; effective unit/path/permission checks |
| 4. Shared operations and recovery | Backend owner; one helper entry selected by the fit | Status/config/apply/update/result/recovery operations used by both web and CLI | Rejected changes preserve usable state; one logical operation survives reconnect; compatible A→B retains data; unsupported DB transitions follow existing refusal/restore rules |
| 5. Cockpit and Bridge presentation | Web owner consumes the contract; Bridge owner retains its DTO/assets | Three complete journeys with real states, settings, logs, update outcome and mining view | Browser actions change the intended installed service; host-local endpoints use the host channel; existing worker/share semantics and full payout are preserved |
| 6. Installed E2E and teammate path | Test/integration owner consumes exact assembled artifacts and contract | Proposed workflow, safe disposable-target access, sanitized report and bounded cleanup | Real login/permissions, lifecycle, invalid config/artifact, A→B, interruption, web-down CLI recovery, declared guest reboot, software Stratum and ownership cases |
| 7. Runbook and role observations | Documentation/integration owner; device/user execution remains attributable | Actual validated commands, vendor card and independent attempt receipts | Same qualified artifact; record active time, assistance and failures. Separate software, physical ASIC and human-usability evidence |

After the first slice and contract, role packaging and web/Bridge presentation may proceed in parallel within assigned files. Installed E2E joins their exact outputs. Native database/profile changes or a new control backend are not silently added to make integration pass.

## 4. One small contract

Document the exact payload alongside the chosen implementation. Reuse existing core types and errors; do not invent a second node protocol or wallet authority.

| Contract item | Required meaning |
|---|---|
| Target | Selected owned instance, canonical config/data roots, endpoint, expected profile/identity and configuration/artifact revision; late observations remain bound to their generation |
| Observation | Observation time, freshness and source; requested/effective settings where relevant |
| Service state | Actual unit outcome and separate active/boot-enabled states; ordinary apply/update preserves deliberately stopped services; launch is not chain readiness |
| Chain state | Identity match, synchronization progress, observed synced, unavailable or stale; no false zero/default success |
| Measurements | Defined units and explicit unavailable values; real filesystem capacity instead of the placeholder RPC disk zero |
| Configuration | Finite supported host fields, canonical sources, validation, saved/running distinction and restart implications; ASIC payout/worker are device-card inputs, not a global Bridge setting |
| Mutation | Bounded action/arguments and original revision, retained current/latest operation ID and pending/final/uncertain outcome; stale apply or changed-argument retry conflicts, unknown/expired retry never becomes a new mutation |
| Recovery | Inspect the original operation after disconnect; refuse conflicting repetition; CLI can use the same local operation when Cockpit is down |

Validate before publishing complete owned config. One lock covers conflicting Qaspa-managed web/CLI lifecycle/config/update actions; direct admin edits require re-observation/conflict/reconciliation, not an attempt to control root. Bridge uses explicit external mode and validated absolute config with its legacy writer disabled. CLI overrides win over YAML; avoid duplicate editable values in unit arguments. `/api/config` is not full effective state, and external-mode `--testnet` is not a remote-chain selector. Startup settings require controlled restart, not new hot reload; exact source limits and device/DTO semantics are in the Goal and [E17](QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md#e17-current-reuse-and-qualification).

Presentation holds drafts/view state; the common operation implementation owns validation/apply/results. Reuse one local lock and a bounded current/latest mutation record. Read-only status/logs need no durable operation; short lifecycle actions use actual systemd state, with stages only where persistent changes need them. Define retained-ID retry and explicit unknown/expired outcomes; new actions validate current revision. No indefinite history, automatic replay engine, daemon, database or queue.

The current `cli/src/main.rs` is terminal-oriented; `cli/src/modules/rpc.rs` accesses its context's RPC client and prints Debug output. Reuse the clients/types, but **do not assume this is already a headless operator API**. The fit chooses the smallest suitable entry. A thin new executable entry is acceptable if necessary; a new supervisor or RPC protocol is not.

## 5. Writable paths and shared files

Choose final paths once during intake, then record a single writer for each:

| Area | Placement / reuse rule |
|---|---|
| Release manifest, verifier and install workflow | Existing Services release owner; preserve its trust and artifact contract |
| Shared operations | One narrow location selected after checking existing executable/client bootstrap; other agents consume it |
| Cockpit files | One small extension directory; e.g. `services/release-bundle/operator/cockpit/` is a proposed placement, not an existing package or mandatory framework |
| Units/config templates | Alongside the selected role packaging; no second canonical set in UI assets |
| Bridge view | Existing `bridge/static/` and actual Bridge definitions remain canonical; coordinate adaptation with that owner |
| Browser/installed tests | Extend the existing Playwright and verified-release patterns with a narrow operator spec/runner |
| Documentation | Actual bootstrap/helper/E2E commands in the existing release runbook plus role-specific instructions |

Do not fork Bridge assets into a separately maintained dashboard, build a second installer, or create a general VM-provisioning library. Public payout/profile parsing consumes the existing contract; wallet keys and backups never become operator configuration.

## 6. Verification that matches the claim

Use the [environment and teammate matrix](QASPA_OPERATOR_WEB_FIRST_PLAN_2026-12-11.md#testing-without-a-linux-workstation) and its practical completion observations.

- Direct disposable Ubuntu VM jobs can qualify installed native login, systemd and browser behavior. Plain container/UI tests cannot claim the same host path.
- Actual reboot requires a separate guest and external controller/browser: same guest ID, changed boot ID, retained data/profile, units following declared boot policy and usable lifecycle within a deadline. Process kill/service restart is not reboot.
- Shared-server tests mutate only their guest. Resource limits, collision refusal and ownership-checked cleanup are required; an unrelated test sentinel and concurrent run resources remain intact.
- The installed node/Bridge have one systemd owner. Pilot fixtures may run separately; do not put the same daemon under two managers.
- A software Stratum wire client tests the installed Bridge job→submit→declared fixture result, starting from the documented fresh-chain/bootstrap boundary where needed. Physical firmware persistence/fallback and reward/maturity/spend need the named hardware; the existing owner-deferred hardware work stays nonblocking for software/closed-pilot milestones.
- Native Wallet CLI may provide a covered public payout/test fixture. This does not qualify a public Flutter/TS wallet.
- Automated UI success and independent human usability are separate observations.

**Existing commands versus proposed interfaces.** The Services candidate already supplies `release.py verify --bundle DIR --expect-commit SHA`, its authenticated install rehearsal and live-chain browser runner. Use their documented scope. Verify the independent trust input before executing artifact-carried code, following the existing bootstrap. None of these commands is a completed Cockpit workflow.

The implementation must publish its actual helper, install and operator-test invocations after they work. Logical action names and example locations in this handoff are proposed, not commands to paste today.

### Completion receipt for each work item

Return a short record in the existing PR/evidence location:

1. Changed paths, writer and exact interface/artifact delivered.
2. Source/artifact/profile/image identifiers and meaningful commands executed.
3. PASS / FAIL / NOT RUN and bounded evidence for the actual scenario.
4. Remaining input gaps, user-visible result and changed substantive implementation/config versus test LOC.
5. Next consumer and the exact handoff, so another agent does not repeat the implementation.

Keep one resumable progress receipt with source/artifact, CI/job IDs, owned target/run ID, pending operation IDs and next action. Reconnect to known work before rerunning it. Installed components and the test-controller revision must match the receipt; no unrecorded checkout overlays.

Map the Goal's software rows to a finite test set at fit. Common config/update/locking failures run on the common path; role journeys cover real installation/flow differences. Do not multiply every fault by every role/browser. A passing isolated spec does not close installed integration, and queued/running/skipped is not PASS. After applicable software checks and independent review, hand off separate software/usability/hardware statuses; deferred external observations retain owner/input/procedure without holding a VM indefinitely.

## 7. When a finding changes the work

| Finding | Continue within scope | Boundary |
|---|---|---|
| Public profile/bootstrap is not supplied | Qualify mechanics on the existing controlled profile | Do not invent a public chain or advertise public readiness |
| Services/artifact input is not integrated | Complete independent contract/UI/fixture preparation and coordinate the exact handoff | Do not create another Services continuation or assume the research tree contains that source |
| Physical ASIC or human participant unavailable | Complete software preparation and report the missing observation | No fabricated hardware/non-author PASS |
| Cockpit fit needs a fork or another control platform | Record the concrete incompatibility, compare the existing native-controller alternative and revise the affected estimate | Select one control path; never implement both in parallel |
| Wallet/platform or consensus changes appear necessary | Return the exact consumer requirement to its existing owner | Do not absorb wallet, signer, protocol or public-infrastructure work into this task |
| Shared-host capacity/access unavailable | Use an available disposable CI/VM target, or report that scenario NOT RUN | Do not stop foreign workloads, reboot the host or alter its global services |

The handoff does not increase the operator scope or repeat its LOC estimate. The [single estimate](QASPA_OPERATOR_WEB_FIRST_PLAN_2026-12-11.md#5-scope-and-estimate) remains authoritative, including its conditional VM-adapter allowance. Re-estimate a demonstrated mismatch rather than quietly broadening the implementation.

# Qaspa web-first operator delivery plan

**Owner clarification:** 11 December 2026. Web is the primary interface; console commands support automation, diagnostics and recovery. Desktop applications, additional host platforms and remote fleet management are later priorities.

**Status:** implementation proposal and estimate within PR #81. This document records the requested product direction; the chosen integration remains subject to a bounded compatibility check. It does not add a new protocol decision, CI gate, public profile or deployment authorization.

**Read with:** [decision study](QASPA_OPERATOR_ONBOARDING_STACK_2026-12-10.md), [source evidence](QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md), [Phase 3](../phases/PHASE_3_SERVICES_RELEASE.md) and [launch acceptance](../LAUNCH_READINESS_CHECKLIST.md).

## 1. Deliverable and first supported scope

Deliver one understandable web entry for three journeys:

| Journey | User result | Required host components |
|---|---|---|
| Run a node | Configure an approved profile, start the node, see identity/sync/peers/disk, manage it and recover from an update problem | Node artifact, systemd, web host management and the small Qaspa extension |
| Connect an ASIC to an existing qualified Bridge | Copy the complete payout/optional worker and endpoint settings, follow the vendor card, and observe device-side work; use an already authorized read-only Bridge view or operator receipt where available | No local node, Cockpit or controller required on the ASIC owner's computer |
| Run my node and Bridge | Add the existing Bridge, configure it once, manage both services and see the mining view | Node, existing Bridge, the same web entry and service manager |

The initial host scope is **one declared Linux x86_64/systemd target, one host, one operator who already owns/administers that host, and one provided ASIC model/firmware tuple**. A browser on Windows/macOS is a client of that Linux host; it does not require a Windows/macOS node distribution. Test the claimed browser matrix explicitly.

External ASIC users are not given a Cockpit host-administration session; a new public miner dashboard is not required by this path.

A fresh machine needs one verified bootstrap/install step before its web console exists. After that step, routine configuration and management are available in the browser. The package must not require an on-host source checkout or compiler. A new wallet owner uses the existing Wallet receive/backup procedure; the operator UI accepts only the public payout.

The estimate assumes that C/N provide the approved profile/identity/bootstrap contract and that the relevant release/Wallet/Bridge handoffs are available. Existing controlled profiles can qualify local mechanics while public inputs are being completed.

## 2. Preferred reuse path

**Planning default: standard Cockpit on the chosen Linux target, a small Qaspa extension page, the existing Qaspa Bridge mining view, and shared Qaspa operations callable from the console.**

This is a recommendation after comparing the actual missing work. Cockpit supplies the host-management surface; Qaspa supplies its own profile, readiness, payout, artifact and data-compatibility semantics. Use stock packages and documented extension APIs. Do not fork/rebrand the whole Cockpit application or copy its internal implementation.

The existing Qaspa Admin remains useful for the team/pilot. It has reusable screens and clients, but its current node actions and log streaming are Docker-bound and its pilot mode is watch-only. Its aggregator can omit the history writer, although startup still initializes PostgreSQL. A new native mode is feasible, but it also needs the missing host-access/privilege boundary. It is a fallback to assess if the standard host-console approach does not fit; **do not implement and ship both control paths**. See [E17](QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md#e17-current-reuse-and-qualification) and [E18](QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md#e18-ready-web-host-management).

Cockpit represents an authorized host-administration session. A Qaspa page within it is not a public watch-only dashboard, and hiding other menus does not restrict the account's underlying permissions. Keep public miner information separate from host management. Qualify the intended account, access URL and transport as part of the selected host profile.

### Bounded compatibility check

Spend the first 1–2 engineering days, **inside the estimate**, on an installed target:

1. Authenticate through the stock host console and open one packaged Qaspa page.
2. Observe one real Qaspa node through the existing RPC client.
3. Perform an authorized service action and read its bounded journal.
4. Run the shared operation command through the documented extension interface.
5. Check package/CSP/offline asset compatibility, browser reconnect, permissions and the existing Bridge view integration.

If this cannot meet the one-host operator experience without a Cockpit fork or a second control platform, compare the narrow native mode in the existing Qaspa controller and revise the estimate. This is an implementation choice within the task, not an additional release gate. There is no Qaspa/Cockpit runtime PASS from this research.

### One owner for each capability

| Capability | Owner reused | New adaptation |
|---|---|---|
| Node lifecycle, boot restart and process state | systemd | Package the node/Bridge units and use their actual state |
| Web host session, ordinary service/log views | Stock Cockpit | Qaspa navigation, permitted operations and qualification |
| Chain identity, sync, peers and node metrics | Existing Qaspa RPC types/client | Small structured observation adapter, explicit endpoint/profile and freshness |
| Stratum, jobs, workers and shares | Existing Qaspa Bridge | Profile-aware setup card and adaptation of its existing mining view |
| Artifact verification and update inputs | Existing release workflow and verifier | Role-specific package output and compatibility-aware handoff |
| Config validation, apply, update and recovery | One shared Qaspa operation implementation | Called by the web package and console support command |
| Wallet keys and backup coverage | Existing Wallet flow | Public payout input and a link to the existing procedure |
| Pilot/team observation | Existing Admin/controller | Retain its accepted role; no required PostgreSQL/Admin stack for external node-only use |

Cockpit extension APIs run within its session; they are not a general external REST API for the console to call. The support CLI invokes the same local operation implementation directly, so recovery remains possible when the web console is unavailable.

The helper is a narrow extension of existing tooling, not a new supervisor, network agent or fleet daemon. Reuse typed node clients and the release verifier; do not implement their protocols again in JavaScript.

For a remote browser, ordinary browser requests to 127.0.0.1 address the user's computer, not the managed server. Access the configured server-local RPC/Bridge endpoints through the documented host channel or shared helper. Do not expose private node RPC or Bridge configuration simply to make a page load.

## 3. Required web functionality

| Area | Complete behavior |
|---|---|
| Entry and setup | Choose the role, inspect prerequisites, show the exact approved profile, data location and intended changes |
| Status | Distinguish stopped, starting, synchronizing, observed synced, identity mismatch, stale/unavailable and actual faults |
| Resources | Show measured filesystem free/used capacity; never present the current placeholder RPC disk zero as a measurement |
| Lifecycle | Start, stop and restart the selected owned node/Bridge; show result and useful failure reason |
| Logs | Open the relevant bounded/live journal without requiring users to find process IDs or dump all environment data |
| Settings | Edit the supported fields, validate before applying, show whether restart is needed and preserve the previous valid configuration |
| Update | Inspect version/profile/DB compatibility, authenticate the selected artifact, show progress and the final result |
| Recovery | Refuse unsupported/destructive transitions; preserve diagnostics and offer the qualified restore or re-sync procedure appropriate to the role |
| Mining | Copy the complete payout and optional worker, produce the vendor setup card, inspect self-hosted Bridge workers/shares or the external device/authorized read-only view, and disclose unobserved reward state |
| Help | Explain the next action for unavailable node, wrong profile, low disk, failed verification, disconnected worker and failed update |

Identity is the approved chain/genesis/payment contract, not a display label or port. A matching remote self-report retains the existing endpoint-trust limitation. Working shares do not prove a spendable personal reward.

### Durable operations without a new execution platform

Configuration, apply and update share one validation and execution path across web and CLI. Bound the supported actions and arguments to the chosen instance. Avoid arbitrary command templates and unrestricted file editors in the Qaspa page.

A browser reload, lost connection or closed tab must not cause a second update or leave the only record in browser memory. Use the existing host service/operation mechanisms plus a small durable result/lock where needed. Reconnect reads actual outcome. This does not justify a new queue, database or distributed operation registry.

Ordinary initial sync remains progress; do not repeatedly restart it. A retained old binary does not imply that it can open migrated data. Keep the database compatibility rules from the main report.

### Mining integration is a distinct adapter

The current Admin software-miner `/stats` DTO is not the Bridge `/api/stats` DTO. Do not point one client at the other endpoint or reinterpret missing fields as zeros.

Reuse the Bridge's worker/share view and data definitions. Package its maintained assets once and adapt the presentation/transport where needed for the chosen web entry. Do not create a second worker inventory, payout store or mining dashboard with its own interpretation of rewards. Node-only users do not install or start Bridge merely to obtain a web interface.

## 4. Reuse and reference map for implementers

Check these sources before creating a replacement capability. A public repository is not automatically a permission grant or proof of Qaspa compatibility.

| Project / source | Use in this plan | Boundary |
|---|---|---|
| [Qaspa Bridge source and UI](https://github.com/qaspa-org/qaspa/tree/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/bridge) | Existing mining implementation and view | Qualify Qaspa profile, complete payout, firmware and reward path |
| [Qaspa CLI RPC module](https://github.com/qaspa-org/qaspa/blob/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/cli/src/modules/rpc.rs) | Existing node client/operations | Improve structured output and explicit endpoint selection; no second client |
| [Release bundle](https://github.com/qaspa-org/qaspa/tree/7161a5bf74d863b4aaea858edcbf3150c4cc5916/services/release-bundle) | Verification, assembly and install/recovery evidence | Separate role outputs; do not require all Services dependencies |
| [Qaspa Admin/controller](https://github.com/qaspa-org/qaspa/tree/942bcc1719a673ab041b2ca564d1a139885c9a5f/testnet) | Existing pilot, UX/client patterns; bounded fallback | Current Docker/pilot behavior is not native host management |
| [Cockpit package API](https://docs.cockpit-project.org/cockpit-guide/main/guide/packages.html) | Preferred standard web host console and extension mechanism | Stock runtime; documented API; file-specific licensing and notices |
| [systemd service contract](https://www.freedesktop.org/software/systemd/man/latest/systemd.service.html) | Direct process/lifecycle owner | Process start is not chain readiness |
| [kHOST](https://github.com/aspectron/khost/blob/265eab7bab585cc1efac3111e90f97da637046f3/README.md) | Linux deployment reference; consider narrow permitted source reuse | Inspect the selected files/dependencies; stock identity/config is not Qaspa's |
| [Kaspa NG](https://github.com/aspectron/kaspa-ng/blob/58d65f21af939402b36882bde7ab0d4c6ddee212/README.md) | Publicly described UX/architecture reference | Restricted implementation is not a freely portable base |
| [KDX](https://github.com/aspectron/kdx/blob/c9bf9166a912373c68123466402074dcf0bce739/README.md) | Historical user-flow reference | Deprecated; project-level reuse permission not established here |
| Existing vendor ASIC UI / qualified fleet manager | Actual device settings and actions | No firmware fork, wallet custody or new device manager |

### Kaspa NG reference rule

Study its publicly documented architecture and user-visible behavior, describe the desired Qaspa outcomes, and implement those outcomes independently with Qaspa components and code permitted for this use. Referencing a project does not authorize copying, translating or porting restricted source/assets. A code reuse permission must cover the intended use; changing names or rewriting syntax does not provide that permission.

For other projects, record the chosen source revision, files, license/attribution and reason for reuse. kHOST's manifest declares MIT OR Apache-2.0; this is not a blanket statement about every dependency. Cockpit and its scaffolds have their own file/package license conditions. See [E16](QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md#e16-external-project-reuse-and-reference-boundaries).

These are research-document references. Existing repository rules prohibit upstream mentions/contact and notifying cross-references in issue/PR conversations; this work does not contact anyone upstream.

## 5. Scope and estimate

The forecast covers the complete web-first path, including real browser management, installed browser tests and the console recovery path. It is not a new application written from scratch.

| Work slice | Implementation/config LOC | Focused tests/fixtures LOC | Engineering days |
|---|---:|---:|---:|
| Role artifacts, authenticated bootstrap and systemd units | 250–550 | 200–400 | 1.5–3 |
| Cockpit package, stock session/permissions and services/logs integration, including compatibility check | 250–500 | 200–400 | 2–4 |
| Shared executable operations: identity/status, config, update and recovery | 450–850 | 350–650 | 3–5 |
| Three web journeys and reuse of existing UI behavior | 600–1,000 | 300–650 | 2–4 |
| Existing Bridge view, ASIC card and private host-channel adaptation | 150–350 | 100–250 | 1–2 |
| Qaspa-facing assets, selected dependencies and release entry points | 100–250 | 100–200 | 1–2 |
| Installed browser E2E, interruption/reboot/recovery and resulting fixes | 150–300 | 300–500 | 3–5 |
| Operator documentation and support material | Excluded from code LOC | — | 1–2 |
| **Total** | **1,950–3,800** | **1,550–3,050** | **14.5–27** |

**Planning allowance: about 3,000 implementation/config lines plus 2,300 test lines, or about 5,300 in total.** The full range is **3,500–6,850**. This allowance is a planning choice within the range, not a measured result or statistically derived expectation. Confidence is **5/10** until the installed compatibility check.

Qaspa-specific adaptation is a cross-cutting subset: roughly **450–950 implementation/config plus 250–600 test lines**, around 3–6 days already in the table. Pure cosmetic branding is about 100–250 lines. Do not add these figures to the total or count the same profile/status/helper change in multiple rows.

The 14.5–27 engineering days equal approximately 87–162 productive hours. For one experienced implementer this is roughly 3–6 working weeks; two complementary workstreams can target approximately 2–4 calendar weeks when inputs are available. These are conditional forecasts, not a public-launch date.

The former 900–1,900 implementation/config and 670–1,400 test estimate covered a narrower packaging baseline. It is included in the present complete web-first scope, not an extra sum to add. Existing code is counted only where changed; vendor/generated files, binary assets and lockfile churn are excluded. Documentation/human rehearsal are counted in effort, not code LOC.

One engineering day means six productive hours of analysis, implementation, meaningful checks and review. Machine execution, chain sync, waiting for hardware or participants, and stochastic reward waiting are separate. Figures assume the approved inputs, host and device are available.

A one- or two-day compatibility check reduces the largest uncertainty. It does not turn this forecast into a measured delivery rate. Normal dependency updates affect only the selected operator/runtime path; a whole-workspace major upgrade is separate.

## 6. Integrated sequence and evidence

1. **Prove the reused host path.** Perform the bounded check above on one target; fix the exact package/permission/API choice before building more screens.
2. **Package roles and common operations.** Reuse release trust, node client, config and data recovery; qualify console recovery before exposing the same operations in the page.
3. **Connect the three web journeys.** Add the Qaspa page and reuse the Bridge mining view, with local assets and actual readiness/error semantics.
4. **Exercise the installed browser path.** Run the downloaded/verified artifact without source checkout; cover real start/stop/restart, config, logs, update, lost browser connection, reboot and restore.
5. **Qualify the chosen device and non-author runbook.** Use actual vendor persistence/fallback and reward evidence; record every participant attempt and resulting corrections.

These map to existing P3-06/07/08, D02/D13/D18 and G5/G9. Existing successful subsystem runs remain evidence for their exact source/profile; they do not replace the new installed web journey. Do not rerun unrelated deep consensus tests for this Markdown change.

### Practical completion observations

| Observation | Required meaning |
|---|---|
| Node-only install | Does not require PostgreSQL, Services, a wallet or Bridge |
| Browser lifecycle | Changes the intended real service and displays its actual state |
| Console fallback | Uses the same operations and can diagnose/recover with web unavailable |
| Invalid config/update | Previous usable state is preserved; reason is clear |
| Browser interruption | No duplicate mutation or invisible completed/failed update |
| Reboot | Intended services and profile return with preserved data |
| ASIC setup | Full payout/optional worker survives save/reboot/fallback/manager reapply |
| Physical device | Named tuple completes the applicable reward/maturity/spend path |
| Non-author use | Operator follows published steps; assistance and failure are recorded |

Proposed UX targets, to measure rather than advertise as achieved: node setup within 10–15 minutes of active work after package acquisition/verification; ASIC settings within 5–10 minutes with an existing covered payout. Measure download, sync and reward waits separately. Start with a small exploratory cohort; it does not establish population-wide success rates.

## 7. Explicit later scope

Later priorities are desktop packaging, additional host OS/architectures, public multi-tenant control, remote fleet management, arbitrary plugin/automation platforms and pool accounting. They are not silently included in the first web estimate. Windows/macOS browser access is distinct from running the node on those hosts.

Public identity/genesis/seeds, protocol/cryptography changes, independent cryptographic review, hardware acquisition and public deployment retain their existing owners. None of these Markdown changes authorizes a public release.

For ordinary compatible releases, reserve roughly 0.5–2 engineering days for the affected artifact/UI/install/update checks and documentation. Major RPC/profile/storage changes or a new device tuple require a separate affected-scope estimate.

## 8. Evidence and maintenance of this plan

Source inspection: master `7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7`, Services candidate `7161a5bf74d863b4aaea858edcbf3150c4cc5916`, Admin candidate `942bcc1719a673ab041b2ca564d1a139885c9a5f`. These are not one integrated release.

This revision records the owner's web priority and a source-backed reuse recommendation. No new Qaspa/Cockpit installation, physical-device test or independent human run was executed here. Later results update the relevant evidence and estimate directly; do not append another contradictory final round.

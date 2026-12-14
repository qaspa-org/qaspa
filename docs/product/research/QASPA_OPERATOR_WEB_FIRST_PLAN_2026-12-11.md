# Qaspa web-first operator delivery plan

**Owner clarification:** 11 December 2026. Web is the primary interface; console commands support automation, diagnostics and recovery. Desktop applications, additional host platforms and remote fleet management are later priorities.

**Status:** PR #81's documentation was merged into `master` at `d7e2c6cc496a180d6a3d4a5af6ba4cc6ebabb396`. The owner-requested [end-to-end operator Goal](../execution/OPERATOR_ONBOARDING_GOAL.md) is the executable assignment; this plan remains its architecture and estimate reference. Start from current default HEAD or continue the assigned implementation PR, not the closed research branch. The integration remains subject to the included bounded fit; no new protocol decision, CI gate, public profile or deployment authorization is added.

**Read with:** [bounded agent handoff](QASPA_OPERATOR_AGENT_HANDOFF_2026-12-11.md), [decision study](QASPA_OPERATOR_ONBOARDING_STACK_2026-12-10.md), [source evidence](QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md), [Phase 3](../phases/PHASE_3_SERVICES_RELEASE.md) and [launch acceptance](../LAUNCH_READINESS_CHECKLIST.md).

## 1. Deliverable and first supported scope

Deliver one understandable web entry for three journeys:

| Journey | User result | Required host components |
|---|---|---|
| Run a node | Configure an approved profile, start the node, see identity/sync/peers/disk, manage it and recover from an update problem | Node artifact, systemd, web host management and the small Qaspa extension |
| Connect an ASIC to an existing qualified Bridge | Copy the complete payout/optional worker and endpoint settings, follow the vendor card, and observe device-side work; use an already authorized read-only Bridge view or operator receipt where available | No local node, Cockpit or controller required on the ASIC owner's computer |
| Run my node and Bridge | Add the existing Bridge, configure it once, manage both services and see the mining view | Node, existing Bridge, the same web entry and service manager |

The initial host scope is **one declared Linux x86_64/systemd target, one host, one package-owned node with an optional Bridge, one administering operator, and one provided ASIC model/firmware tuple**. A Windows/macOS browser is a client of that host, not a node distribution. Test the claimed browser matrix explicitly. Adding Bridge reuses the supported node/appdir. Manual/pilot/unknown installations remain external even for the same owner: report conflicts without import/adoption; no multi-instance manager or layout migration.

External ASIC users receive a setup card and available observations, not a Cockpit host-administration session. Device save/reboot/fallback/reapply/stop remain in the existing vendor UI or authorized tool; no stored device-admin credentials, discovery or firmware/control API. Stopping Bridge stops that endpoint, not ASIC hardware; explain the selected tuple's fallback. No new public miner dashboard is required.

A fresh machine needs one verified bootstrap/install step before its web console exists. After that step, routine configuration and management are available in the browser. The package must not require an on-host source checkout or compiler. A new wallet owner uses the existing Wallet receive/backup procedure on its supported native target; the operator UI accepts only the public payout. Graphical/mobile/web wallet readiness is a separate Wallet scope described below.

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
6. Begin from the documented initial SSH/admin access rather than a prepared browser session; settle stock credentials/elevation, URL and certificate/host verification. Prove the selected long-operation behavior after the browser/channel closes and recovery through the same CLI path.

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
| Lifecycle | Start/stop/restart the owned units; separate active state from boot enablement, show affected dependencies and preserve deliberately stopped services during ordinary apply/update |
| Logs | Open the relevant bounded/live journal without requiring users to find process IDs or dump all environment data |
| Settings | One finite v1 field list fixed at fit: source, role, allowed values, bootstrap/read-only/editable status and restart effect. Reject unknown fields; validate before publishing and retain previous valid config |
| Update | Inspect version/profile/DB compatibility, authenticate the selected artifact, show progress and the final result |
| Recovery | Refuse unsupported/destructive transitions; preserve diagnostics and offer the qualified restore or re-sync procedure appropriate to the role |
| Mining | Copy the complete payout and optional worker, produce the vendor setup card, inspect self-hosted Bridge workers/shares or the external device/authorized read-only view, and disclose unobserved reward state |
| Help | Explain the next action for unavailable node, wrong profile, low disk, failed verification, disconnected worker and failed update |

Identity is the approved chain/genesis/payment contract, not a display label or port. A matching remote self-report retains the existing endpoint-trust limitation. Working shares do not prove a spendable personal reward.

### Durable operations without a new execution platform

Configuration, apply and update share one validation and execution path across web and CLI. Bound the supported actions and arguments to the chosen instance. Avoid arbitrary command templates and unrestricted file editors in the Qaspa page.

A browser reload, lost connection or closed tab must not cause a second update or leave the only record in browser memory. Prefer one local lock and a bounded current/latest mutating-operation record, reusing existing host mechanisms. Status/logs need no durable record; stages apply where install/config/update persist changes. Retried IDs refer to retained records; unknown/expired retries are not new mutations. Explicit new actions revalidate current state/revision. This requires safe diagnosis/reconciliation, not indefinite history, automatic replay, a queue or a database.

The lock covers Qaspa-managed web/CLI actions. Direct host-admin changes through stock Cockpit/systemctl/files can bypass it; observed changes require refreshed state/conflict/reconciliation, not another supervisor. Stop does not disable boot startup. Apply/update must not silently start a stopped service, and reboot follows the declared boot policy; a separate enable/disable UI or desired-state engine is unnecessary.

Ordinary initial sync remains progress; do not repeatedly restart it. A retained old binary does not imply that it can open migrated data. Keep the database compatibility rules from the main report.

### Mining integration is a distinct adapter

The current Admin software-miner `/stats` DTO is not the Bridge `/api/stats` DTO. Do not point one client at the other endpoint or reinterpret missing fields as zeros.

Reuse the Bridge's worker/share view, data definitions and single embedded assets source. Preserve actual units, activity windows and runtime-counter resets: worker activity is not physical-device count, hashrate is an estimate, and an indistinguishable fallback is not a verified network metric. Hide/mark unsupported values; use the common node RPC path for identity/sync. Do not create a metrics history, worker inventory or second dashboard. Node-only users do not require Bridge.

ASIC payout/worker form the vendor-card `mining.authorize` username and are applied on the device, then observed at client authorization. Editing a card does not reconfigure a running ASIC. The helper applies supported node/Bridge **host settings**, not a global payout override/store; internal CPU miner flags do not set external ASIC destinations.

### Concrete integration constraints

The critical review on 11 December makes the following existing commitments explicit. Detailed steps and failure assertions are maintained in the [operator Goal](../execution/OPERATOR_ONBOARDING_GOAL.md); this is not a second implementation budget or task registry. Source observations are recorded in [E17](QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md#e17-current-reuse-and-qualification).

| Seam | Required bounded contract |
|---|---|
| Initial host access | An executable preflight from the supplied SSH/admin access to stock Cockpit login/elevation, explicit URL/server trust, real systemd and owned test resources; preserve existing access |
| Role package closure | Existing release metadata identifies every installed node/Bridge/helper/UI/unit/config component and the test-controller revision; no checkout overlays, fixture payouts or keys in user packages |
| One node and one configuration writer | Explicit Bridge external mode, validated absolute config and expected identity; no defaults. Keep the legacy writer disabled. One canonical source per editable field; CLI overrides win over YAML, and `/api/config` is not the full effective config. External-mode `--testnet` does not select the remote chain |
| Fresh controlled chain | Existing C/N software bootstrap is an explicit bounded fixture if needed before Bridge can open Stratum; internal Bridge mining cannot bootstrap its earlier sync wait. Record its stop/boundary before device evidence; no new public-profile bypass |
| Device route and payout | Consume the qualified Bridge owner's endpoint/profile/observation handoff and test from the device's network; private RPC/admin remain private. Never default real mining to a published fixture payout or invent payout mapping |
| Operation/config concurrency | Instance/profile/config/artifact revision and normalized request bind the bounded retained outcome. One lock covers managed web/CLI actions; stale apply and changed-argument ID reuse conflict. Late responses cannot replace a different generation |
| Installation/config/update interruption | Validate before publishing complete owned config; distinguish saved/running. Bridge startup changes need controlled restart, not new hot reload. Interrupt install/update at real boundaries; disk/result-write failure preserves data and an honest recoverable outcome |
| Update ownership | Consume the current C/N–S versioned-binary fix and its exact evidence. Serialize conflicting lifecycle actions; a process scan alone is not exclusion. Independently qualify the operator's A→B, without assuming node DB downgrade |
| Installed evidence | Exact source→artifact→running component linkage; changed runtime content in B; externally observed same-guest reboot with changed boot ID and preserved checkpoints; software Stratum job→submit→fixture result |
| Continuing work | One progress receipt retains CI/job/guest/operation IDs; a replacement agent reconnects to known work before starting a duplicate operation or environment |

These checks refine the existing packaging, operation, Bridge and E2E rows. Re-estimate only a demonstrated missing fixture or integration capability after fit; do not add a platform to satisfy a checklist.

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

**Conditional test-infrastructure allowance:** the table already includes installed browser/reboot/recovery cases and a thin integration with an available disposable-VM runner/provider. If the authorized provider/host, credentials and capacity exist but no reusable target/provisioning integration does, preparing one bounded create/access/collect/destroy adapter adds approximately **100–250 orchestration/config lines + 150–300 test lines and 1–3 engineering days**. That conditional total is **3,750–7,400 lines and 15.5–30 days**. It is not a second E2E suite or a general VM platform; validate the actual target before including or removing this allowance. Machine rental/runtime costs and waiting time are separate.

A one- or two-day compatibility check reduces the largest uncertainty. It does not turn this forecast into a measured delivery rate. Normal dependency updates affect only the selected operator/runtime path; a whole-workspace major upgrade is separate.

## 6. Integrated sequence and evidence

Before distributing implementation work, use the [bounded agent handoff](QASPA_OPERATOR_AGENT_HANDOFF_2026-12-11.md): exact implementation base and inputs, one writer per shared path, the first vertical slice, one operation contract, concrete outputs and scenario-specific verification. It elaborates these same steps and estimate; it does not add product scope. The release candidate and research tree are not one source baseline, and the current terminal CLI is not assumed to be a ready headless operator API.

1. **Prove the reused host path.** Perform the bounded check above on one target; fix the exact package/permission/API choice before building more screens.
2. **Package roles and common operations.** Reuse release trust, node client, config and data recovery; qualify console recovery before exposing the same operations in the page.
3. **Connect the three web journeys.** Add the Qaspa page and reuse the Bridge mining view, with local assets and actual readiness/error semantics.
4. **Exercise the installed browser path.** Run the downloaded/verified artifact without source checkout; cover real start/stop/restart, config, logs, update, lost browser connection, reboot and restore.
5. **Qualify the non-author runbook and the device when assigned/available.** Record human attempts and corrections separately. Preserve the existing owner-deferred physical-ASIC boundary; actual vendor persistence/fallback and reward evidence is required for a hardware-qualified claim, not invented as a new blocker for software delivery.

These map to existing P3-06/07/08, D02/D13/D18 and G5/G9. Existing successful subsystem runs remain evidence for their exact source/profile; they do not replace the new installed web journey. Do not rerun unrelated deep consensus tests for this Markdown change.

### Testing without a Linux workstation

A teammate may use a Windows/macOS browser to start CI or open a prepared test host. The Linux deployment target is provided by CI or an isolated VM; it is not the teammate's personal computer. The following is the proposed test delivery, **not an existing Qaspa/Cockpit workflow or a runtime PASS**. Sources and reuse limits are in [E19](QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md#e19-ci-isolation-and-teammate-e2e).

| Environment | Intended coverage | Evidence limit |
|---|---|---|
| Standard GitHub-hosted `ubuntu-24.04` job, running directly in its VM | Installed package, real Cockpit/PAM session, systemd units, logs, config, ordinary update, browser interruption and console fallback | Do not reboot the runner containing its own test controller; not whole-machine reboot evidence |
| Disposable supported Linux VM, with test controller/browser outside the guest | The same installed journey plus actual guest reboot, startup after reboot and interrupted-update recovery | Requires an available, qualified VM target and controlled profile; record exact image/resources |
| Isolated guest on an already prepared Linux virtualization server | Automated full journey and a time-bounded manual browser rehearsal | Host processes/services are outside test ownership; reserve CPU/RAM/disk capacity before starting |
| Ordinary container job or frontend mocks | Component/UI checks that their actual environment supports | Does not qualify the native systemd/PAM install path; a Cockpit SSH-container login is a different auth path |

Use the ordinary VM runner, not `ubuntu-slim` or a `container:` job as the claimed native host. GitHub documents nested virtualization as technically possible but officially unsupported, so a nested guest on a standard hosted runner is not a promised foundation for the reboot suite. Prefer an existing disposable-VM provider/runner for that case.

A prepared server needs no intentional stop or reboot of unrelated host services. All install, PAM/systemd changes and reboot under test occur inside the guest. Enforce resource limits and check spare capacity; a VM still consumes resources and is not a promise of zero host impact. If virtualization/capacity/access is unavailable, use hosted CI or another disposable target and report the missing scenario explicitly. Do not install/reconfigure a hypervisor or stop other workloads as a test fallback.

### Teammate run and report

Extend the existing release verification and Playwright patterns rather than importing the whole Cockpit test platform or adding another installer harness. Proposed handoff:

1. Select the exact candidate commit, independently trusted bundle seal, compatible installed version A and target version B for update cases, approved/controlled profile and supported test image in the existing CI/runbook path. Keep test tools outside the installed product; the guest uses verified release artifacts without an on-host source checkout.
2. Allocate a disposable target, unique run ID, test accounts, data roots, owned units and port allocation. Record owned resource IDs in the run receipt; reject collisions or ownership mismatches instead of removing the existing owner. For reboot scenarios the controller and browser run outside the guest. A full local recovery fixture may use test funding; it does not mine a public network.
3. Exercise real stock login and the intended account's permission/elevation behavior. A runner account with unconditional sudo alone does not qualify operator permissions. Test rejection for an account without the relevant authority.
4. Use the actual browser page to start/stop/restart the owned node/Bridge, validate settings, inspect status/logs and update. Confirm results independently from actual service/node state; loading widgets and HTTP 200 are insufficient.
5. Cover wrong identity, stale/unavailable observations, rejected config/artifact, lost connection, repeated action, retained operation result, console recovery with Cockpit unavailable, and guest reboot where declared. Initial sync remains progress.
6. Reuse/adapt the existing Stratum wire-test client against the installed Bridge endpoint for software evidence. A direct node-API software miner is not the same journey; physical firmware persistence, fallback and reward/maturity/spend still require the named device.
7. Publish one sanitized HTML/JSON report with exact SHA/seal/profile/image, versions, explicit passed/failed/skipped/not-run cases, screenshots/trace where safe, bounded service/node/Bridge logs, operation results and cleanup outcome. Credentials, session material, private keys and wallet backups stay out of artifacts.
8. For a manual rehearsal, give the teammate a private access URL through the existing protected route and a short role checklist. Retaining a guest is explicit and time-bounded; CI/job cancellation and expiration must still clean up only that run's VM/resources. Record assistance rather than treating author rescue as independent success.

Use an existing ownership check/receipt pattern from `testnet/pilot` where applicable; systemd alone owns the product units. Do not run pilot and systemd supervisors on the same node. Existing broad `testnet/Makefile` process-kill commands and the closed rehearsal harness are not a safe shared-host launcher. Teardown identifies the owned VM/units/resources, never all processes with a matching binary name.

The UI test job, browser report and one-click/manual handoff still need implementation. Existing Services browser and installed-bundle receipts are reusable evidence for their own scopes, not this Cockpit journey.

### Practical completion observations

| Observation | Required meaning |
|---|---|
| Node-only install | Does not require PostgreSQL, Services, a wallet or Bridge |
| Browser lifecycle | Changes the intended real service; shows active/boot states separately; ordinary apply/update preserves a deliberately stopped service |
| Operator permission | Real login/elevation works for the intended account; unauthorized action is rejected |
| Update A to B | Two identified compatible releases preserve real data/profile; reinstalling the same file is insufficient |
| Console fallback | Uses the same operations and can diagnose/recover with web unavailable |
| Invalid config/update | Previous usable state is preserved; reason is clear |
| Browser interruption | No duplicate mutation or invisible completed/failed update |
| Reboot | External controller sees the same guest ID, changed boot ID, preserved checkpoints/profile, units following the declared boot policy and usable lifecycle within a deadline |
| ASIC setup | Full payout/optional worker survives save/reboot/fallback/manager reapply |
| Physical device | Named tuple completes the applicable reward/maturity/spend path |
| Non-author use | Operator follows published steps; assistance and failure are recorded |
| Isolation and cleanup | Owned resources only; an unrelated test sentinel survives; concurrent run resources remain intact |

Map the software matrix to a finite set at fit. Test common config/update/locking failures once on the shared path; installed role journeys cover real payload/flow differences. Do not multiply every fault by all roles/browsers or add tests without a remaining material risk.

Documentation merge accepts the plan; implementation merge follows existing repository rules and software acceptance. After applicable software PASS, required checks and independent review, deliver separate software, usability and physical-qualification statuses. The [owner-deferred ASIC work](../execution/MINING_NETWORK.md) remains NOT RUN/nonblocking for software and closed pilot; absent human/device evidence needs an owner/input/remaining procedure, not an indefinitely retained VM. A merge never converts absent evidence to PASS.

Proposed UX targets, to measure rather than advertise as achieved: node setup within 10–15 minutes of active work after package acquisition/verification; ASIC settings within 5–10 minutes with an existing covered payout. Measure download, sync and reward waits separately. Start with a small exploratory cohort; it does not establish population-wide success rates.

## 7. Explicit later scope

Later priorities are desktop packaging, additional host OS/architectures, public multi-tenant control, remote fleet management, arbitrary plugin/automation platforms and pool accounting. They are not silently included in the first web estimate. Windows/macOS browser access is distinct from running the node on those hosts.

Public identity/genesis/seeds, protocol/cryptography changes, independent cryptographic review, hardware acquisition and public deployment retain their existing owners. None of these Markdown changes authorizes a public release.

### Wallet boundary and shared foundation

**The public wallet is a separate Wallet delivery, not an extra wallet inside Cockpit.** The operator page manages node/Bridge services and accepts only a public payout. A node-only user needs no wallet. A miner obtains a backup-covered payout through the existing Wallet flow; key creation, backup, spending and authorization remain with Wallet.

There is a real separate `wallet/flutter/` workspace, not just the Flutter Admin. Its current state at master `7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7` is recorded in [E20](QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md#e20-wallet-foundation-and-platform-boundaries):

| Surface | What exists | What cannot yet be claimed |
|---|---|---|
| Rust wallet/payment core and native PQ CLI | Common inventory, covered receive/payout, payment/recovery and backup logic; exact native Linux x86_64 qualification in merged #58 | A public-network wallet or qualification of all platforms |
| Flutter wallet workspace | Shared domain/data/UI/features, bridge interfaces and a mobile launcher | A functioning connected PQ graphical wallet; native/web bridge methods still contain TODO/`UnimplementedError` |
| Desktop/web/extension app directories | Each currently contains only a `pubspec.yaml` declaration | Built and usable applications |
| Existing Rust WASM/SDK and native FFI surfaces | Reusable types/client/export infrastructure | Complete exported Stage B PQ operations for Flutter/web |
| Core compact-PQ key generation/signing | Explicitly supported on Linux x86_64 | ARM, Android/iOS, macOS/Windows or browser signing; unsupported targets are rejected |
| Platform persistence and backup | Qualified native local-filesystem path | Equivalent browser multi-tab locking, durable writes and PQ export/restore; WASM branches differ |

Future clients should call the **same Rust wallet operations and Core signer/codec/fee rules** through thin native or WASM bindings. Reuse the Flutter feature/UI packages where useful. Adapt storage, one-writer/locking, atomic updates, backup/import/export, secure credential handling and app lifecycle per platform. Do not reimplement signing, transaction construction, payment journals or backup coverage in Dart/JavaScript. Shared code does not itself provide safe concurrent wallet use across devices or browser tabs.

This requires more than wiring FFI or changing logos: the Flutter repository currently exposes mnemonic-oriented creation, while Stage B uses Core-defined independent covered PQ keys. Follow the existing key/profile/backup contract; do not introduce new derivation or classical fallback. The Linux signing restriction is an implementation/support boundary, not evidence that ML-DSA is inherently impossible on another platform. Removing the guard alone is not qualification.

Existing authority remains [Phase 1](../phases/PHASE_1_PQ_WALLET.md), [Wallet execution](../execution/WALLET.md), [Wallet goal](../execution/WALLET_GOAL.md), [recovery contract](../details/WALLET_RECOVERY.md) and [MVP scope](../QASPA_MVP.md). The roadmap separates one selected native Flutter target from later multi-platform/app-store delivery. Merged #58's recovery continuation does not become a new Flutter assignment. The public-wallet backlog and estimate must be reconciled there; do not create a second wallet plan here.

The separate [Flutter-versus-TypeScript client comparison](QASPA_WALLET_CLIENT_OPTIONS_2026-12-11.md) records current readiness, actual source gaps and matched estimates excluding quick scaffolding. It considers the owner's TS direction without authorizing a rewrite or duplicating the Wallet plan.

Wallet client delivery and additional-platform qualification are **excluded from the operator LOC/time totals**. Operator testing may reuse the existing native Wallet as a fixture and payout provider; it does not close public-wallet acceptance.

For ordinary compatible releases, reserve roughly 0.5–2 engineering days for the affected artifact/UI/install/update checks and documentation. Major RPC/profile/storage changes or a new device tuple require a separate affected-scope estimate.

## 8. Evidence and maintenance of this plan

Latest operator-semantic source inspection: master `d7e2c6cc496a180d6a3d4a5af6ba4cc6ebabb396`, after PR #81 merged. Earlier dated inspections remain master `4c9a5ce6741c3060d83246c9e77dc538d8ddfe7f`, Services `21c62b54ca46c5a7c5031f6c94f83106a2796040` and Admin `942bcc1719a673ab041b2ca564d1a139885c9a5f`; their receipts are not transferred to a newer candidate. Configuration precedence, startup effects, client payout and DTO limits are recorded in E17. Consume the current owner-qualified Services handoff; historical pins are provenance, not an instruction to roll back the implementation base.

This revision records the owner's web priority, isolated teammate E2E delivery and the boundary with the existing shared Wallet foundation. No new Qaspa/Cockpit installation, physical-device test or independent human run was executed here. Later results update the relevant evidence and estimate directly; do not append another contradictory final round.

# Goal: easy startup and web/CLI management of Qaspa nodes and miners

**Date:** 11 December 2026. **Recipient:** teammate — implementer and integrator of the operator product. **Source of the assignment:** the owner asked for this task to be handed over for end-to-end execution.

## 1. Goal and result

Implement and verify the full path: clean supported Linux machine → verified release artifact → initial installation → understandable startup from a browser → observation of real state → management, update and recovery. For automation and recovery provide a CLI that calls the same operations layer.

The owner handing over this Goal means assigning implementation within the stated scope. The documentation of PR #81 is already included in `master` by commit `d7e2c6cc496a180d6a3d4a5af6ba4cc6ebabb396`. Start from the current default-branch HEAD or continue the already assigned implementation branch/PR; do not continue the closed research branch and do not merge it again. The historical SHAs below are the provenance of the research, not a command to roll back the base. Continue through fixes, integration, installed E2E and applicable checks to a verifiable result.

**The wallet is an entirely separate task.** There is no new wallet UI here, no Flutter/TS application, SDK/FFI, key generator, signer, backup or wallet migration. For mining, a ready public payout from the existing Wallet process is accepted; existing test procedures may be used as external fixtures.

Main path: **standard Cockpit + a small Qaspa extension + the existing Bridge and its mining view + one shared local operations layer**. First check that this combination is suitable, then bring the chosen path to a working product.

### Three user scenarios

| Scenario | What the user gets | Dependency boundary |
|---|---|---|
| Run your own node | Installation, choice of a permitted profile, startup, identity/sync/peers/disk, logs, settings, update and recovery | Without PostgreSQL, Indexer, Explorer, Bridge or a wallet |
| Connect an ASIC to an existing qualified Bridge | Endpoint, full payout, optional worker, instructions for the chosen model, operation check | Without a local node/Cockpit and without giving the ASIC owner administrator access to the Linux host |
| Run your own node and Bridge | The same management operations plus Bridge setup and the existing mining view | One service manager and a shared operations layer |

First supported configuration: **one Linux x86_64/systemd target, one host, one node from the created role package with optional Bridge, one operator with rights to administer this host and one named ASIC model/firmware tuple for hardware qualification**. For CI start with a native x86_64 Ubuntu 24.04 VM and record the actually installed versions. A Windows/macOS browser is a client of the Linux host; distributing the node for those OSes is not included here.

For ASIC, management in v1 means preparing an endpoint/payout/worker card, observing the available results and diagnosing the connection. The operator performs Save/reboot/fallback/reapply and stopping the device in the existing vendor UI or an already used permitted tool. Qaspa does not store device-admin credentials and does not add discovery, a firmware/control API or a fleet adapter. Stop Bridge ends serving of its endpoint, **it does not switch off the ASIC**; the card explains the fallback of the chosen tuple.

Full scope and limitations: [web-first plan, §1–4](../research/QASPA_OPERATOR_WEB_FIRST_PLAN_2026-12-11.md). Do not add fleet management, pool accounting, a public multi-tenant portal, a second supervisor, an auth/metrics database, a worker inventory, an execution queue, a plugin platform or a separate installer/trust engine. Genesis, PoW/consensus, public bootstrap and network parameters remain with C/N.

## 2. What to read and what to follow

1. [AGENTS.md](../../../AGENTS.md), [STATUS.md](../STATUS.md), [MVP](../QASPA_MVP.md), [TEAM_EXECUTION.md](../TEAM_EXECUTION.md) — current rules, owners and permitted changes.
2. [Web-first delivery plan](../research/QASPA_OPERATOR_WEB_FIRST_PLAN_2026-12-11.md) — chosen architecture, reuse, functionality and the single source estimate.
3. [Bounded agent handoff](../research/QASPA_OPERATOR_AGENT_HANDOFF_2026-12-11.md) — operational contract, file boundaries, dependencies and the first verifiable slice.
4. [Decision study](../research/QASPA_OPERATOR_ONBOARDING_STACK_2026-12-10.md) and [evidence ledger](../research/QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md) — what was actually researched/verified, limitations of ready-made projects and licences.
5. [Phase 3](../phases/PHASE_3_SERVICES_RELEASE.md), [Services execution](SERVICES_RELEASE.md), [Mining execution](MINING_NETWORK.md), [launch checklist](../LAUNCH_READINESS_CHECKLIST.md) — existing contracts and boundaries of the common qualification. This Goal does not reassign the whole of Phase 3 or the whole network launch readiness.

This file sets the execution order of the operator task. Linked documents keep their own duties; do not create new P/G/RQ numbers, protocol decisions or a parallel requirements register. More recent owner directions and the actual sources matter more than a dated snapshot.

### A snapshot to start from, not a permanent pin

| Input | State when the Goal was prepared | Implementer's action |
|---|---|---|
| Master at the time of the original research | `4c9a5ce6741c3060d83246c9e77dc538d8ddfe7f` | Check the fresh head, instructions and relevant diff before writing code |
| [PR #81](https://github.com/qaspa-org/qaspa/pull/81) | MERGED into `master` via `d7e2c6cc496a180d6a3d4a5af6ba4cc6ebabb396` | Use the current documentation and the assigned implementation base; merging the research does not mean a finished product |
| [Services #55](https://github.com/qaspa-org/qaspa/pull/55) | `21c62b54ca46c5a7c5031f6c94f83106a2796040`, candidate after the layout F1 fix | Get the release-bundle/artifact/trust contract and the current receipt from S; native A→B and update coordination separately, see §4 |
| [Admin #73](https://github.com/qaspa-org/qaspa/pull/73) | `942bcc1719a673ab041b2ca564d1a139885c9a5f`, Draft | Private pilot UI and a source of reuse; not a mandatory dependency for node-only |

`services/release-bundle/` is supplied by the Services candidate and is absent from the source tree of research #81. Do not invent the content of the missing package and do not merge someone else's branch for convenience without the existing agreed order.

## 3. Order of execution

### Step 1. Intake, owners and the first vertical slice

Create or continue one agreed implementation Draft PR. Record the exact commit/tree of the base, the chosen artifacts and trust inputs, the profile and expected identity, Linux image/architecture, systemd/Cockpit/browser versions, the available test target, resource limits and file owners. Agree the seam with the current C/N and S; make ordinary decisions within scope yourself.

Before fit attach an **executable preflight**, not just the image name: available runner/provider or guest ID; permitted way to create/access/collect/destroy; external controller and browser route; working systemd; intended account/elevation; CPU/RAM/disk limits and lifetime. Credentials are passed the existing way, without writing them to logs/receipt. The §9 adapter is possible only on top of an already available permitted resource; it does not substitute for missing credentials, capacity or network access.

Record the existing C/N chain/peer fixture and its owner, the expected identity, an admissible public test payout and the way to start with an empty data root. An ordinary user payout and published fixture addresses are different inputs. Do not invent a network or key generation.

Describe the path **from initial access to a clean VM to the first login**: SSH/admin account → standard Cockpit credentials/elevation → exact URL/transport → server/certificate check. An SSH key-only image by itself does not yet provide a ready PAM/password login. Do not rely on a session/cookie created in advance by the author, an undescribed password/certificate bypass or a global change of SSH/firewall policy. Keep the original administrative access. Basis: [Cockpit authentication](https://docs.cockpit-project.org/cockpit-guide/latest/guide/authentication.html), [HTTPS](https://docs.cockpit-project.org/cockpit-guide/latest/guide/https.html).

Give each agent specific writable paths. Root manifests, lockfiles, shared CI, release manifest/verifier and the shared contract have one writer each. Other agents return proposals to the owner; they do not edit these files in parallel.

Within the **1–2 engineering days** included in the estimate, obtain an installed slice:

**Real Cockpit login → installed Qaspa page → structured status of a real node → an action on one unit owned by the task → visible result/journal → recovery via CLI.**

Check the intended account/elevation, rights, local assets/CSP and access from a remote browser to host-local data. Already in fit, check the life of a long operation when the browser/Cockpit channel is closed: the standard systemd/host execution path keeps execution and result or gives a definite safe interruption outcome readable through the CLI. A process tied only to the browser session does not by itself provide a durable operation. `127.0.0.1` in the user's browser does not mean the Linux host: use the documented Cockpit host channel and the shared helper, and do not open RPC to the outside for the sake of the UI.

**Exit:** a short fit receipt with actually working entrypoints, the chosen transport/permission path and a minimal contract. If Cockpit requires a fork or a second control stack, within this same fit compare a narrow native mode of the existing Admin, record the reason and a new estimate. Choose one path; do not implement both. Bring a material scope expansion to the owner after preparing specific alternatives.

### Step 2. One operational contract

Reuse the existing RPC types/client, profile, errors, release verification and systemd. Choose a minimal executable entry; the current terminal CLI is not yet a ready headless operator API: `cli/src/main.rs` starts a terminal flow, `cli/src/modules/rpc.rs` uses wallet context and Debug output.

The contract must contain target/expected identity, time and source of observation, freshness, service state separately from chain state, measurements with units and unavailable, requested/effective config, validated actions, logical operation ID and pending/final/uncertain outcome. Full description — [handoff, §4](../research/QASPA_OPERATOR_AGENT_HANDOFF_2026-12-11.md#4-one-small-contract).

In fit, record in the existing contract/runbook **one finite table of v1 commands and fields**: existing source, role, allowed values, bootstrap-only/read-only/editable, apply method and restart. It covers the profile/data-root at installation, the chosen host endpoints/ports and the ASIC setup card needed by the three scenarios; unrelated CLI flags/tuning are not carried over automatically. Profile/data-root do not become ordinary settings after installation. UI and CLI consume one list, the shared layer rejects an unknown field; a free-form YAML editor, schema framework and form generator are not required.

Bind operation/result to the permitted instance, expected profile, canonical config/data roots and the version of the source config. A shared lock covers conflicting start/stop/config/update from two tabs and the CLI, not only repetition of one request ID. A stale config apply or repeating the same ID with different parameters gives a conflict; a late status/result of another instance/config/artifact generation does not replace the current state of the UI. Before a change, under the shared lock, re-check rights, ownership, target and expected revision; a foreign instance is not touched. Check the allowlist of action/unit/path on the shared layer side; the UI does not pass an arbitrary shell script, executable or privileged file path.

The base scope is one local lock per instance and a bounded record of the current/last mutating operation. Status/logs do not create durable operations; a short lifecycle uses the lock and the actual systemd state, stages are needed where install/config/update change persisted state. Retry/recovery with an ID refers to the retained record; an unknown or evicted ID returns unknown/expired and **does not turn into a new change request**. An explicit new action checks the current state/revision. Diagnostics and safe reconciliation are needed, without indefinite history, a queue or automatic replay of any error; reuse the existing lock/result if it fits.

The lock serializes managed Qaspa web/CLI actions. A host admin can change unit/config through standard Cockpit/systemctl or by hand: a detected external change requires re-observation/conflict/reconciliation, not a promise to block root. A second supervisor or a permanent watcher is not needed.

**Acceptance:** one-shot status produces a machine-readable result without creating/opening a wallet profile, a prompt or signing initialization. Web and CLI use one validation, apply, lock and operation result; no new daemon, database or RPC protocol is required.

### Step 3. Artifacts, bootstrap and service ownership

In the existing release path prepare the node-only and node+Bridge roles, bootstrap, units, config/data paths and a way to open the web entry. A first trusted installation step is unavoidable before Cockpit appears; after it, routine operations are performed from the browser. No checkout or compiler is needed on the user's host.

Keep the existing trust check **before executing code from the artifact**; do not replace it with self-verification of an unconfirmed bundle. State the exact source of the trust input and the verified artifact/profile. For each role install only its dependencies.

Record the **role payload** in the existing release metadata: node-only contains the node, the chosen helper, the needed units/config and the Cockpit package; node+Bridge adds the existing `stratum-bridge` and its canonical view. The full Services bundle, the pilot `node-bin` and these role packages are not interchangeable. Link source revisions → sealed artifact → actually installed node/Bridge/helper/UI/units; record the commit of the test-controller/spec. During qualification no files slipped in from a checkout; a change of content creates a new identified candidate.

The Bridge unit requires an explicit `--node-mode external`, an absolute path to the prepared config, existence/validity of the file and agreed endpoint/`expected_pq_identity`. Without them the current program may choose Inprocess/defaults; the sample config is not an operator preset. A missing/invalid config must give a refusal, with no second node or inherited network. Check the effective argv, `User/Group`, owners of executable/config/data/result paths and the permitted writable roots; a daemon must not change its own binaries or privileged config. Confirm one expected node instance and no extra data root after install/reboot.

Each editable field has one canonical source. Bridge applies CLI overrides after YAML: do not duplicate an editable value with an old `ExecStart` override. `GET /api/config` reads the file and part of the first instance, not the full effective config. In external mode `--testnet` does not choose the network of the remote node; use an agreed endpoint and trusted expected identity. Do not change Bridge precedence and do not create a general introspection API. Basis: [main.rs](https://github.com/qaspa-org/qaspa/blob/d7e2c6cc496a180d6a3d4a5af6ba4cc6ebabb396/bridge/src/main.rs), [cli.rs](https://github.com/qaspa-org/qaspa/blob/d7e2c6cc496a180d6a3d4a5af6ba4cc6ebabb396/bridge/src/cli.rs), [E17](../research/QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md#e17-current-reuse-and-qualification).

Before changing the host check architecture/runtime, available space for A+B/staging and admissible data growth, directory rights/ownership, chosen ports and unit conflicts. A repeat installation/update recognizes the same package-owned instance; a manual, pilot or unknown installation remains external even with the same owner. On a conflict, show it and refuse without automatic import/adoption or disk cleanup. Adding Bridge to a supported node-only installation uses the same node/appdir. A multi-instance manager and migration of old layouts are not part of v1.

An interrupted bootstrap/repeat installation preserves data and offers a documented resume/cleanup. Check interruption after staging, after publication of units/config and after the first start before the final receipt: a retry does not require manual deletion of directories, does not create a second daemon and first verifies the actual stage. This is not a requirement to make the whole OS package manager transactional. An ordinary stop/removal of files owned by the package does not mean a reset of appdirs or removal of the shared Cockpit.

**Acceptance:** installation on a clean VM from a verified artifact, understandable effective unit/config/data paths and boot policy, a single lifecycle owner — systemd. Pilot may serve separate fixtures; do not run one daemon under pilot and systemd at the same time. A repeat installation preserves the package-owned instance and data; adding Bridge does not create a new node.

### Step 4. Settings, update and recovery

Implement a shared path for status/config/apply/start/stop/restart/update/result/recovery. Do not present HTTP 200, a process start or a stale response as a synchronized node. Do not substitute zero for missing values; for disk capacity use real filesystem measurements, not a placeholder from RPC.

Validate the candidate before replacing the working config; publish a whole generation with the specified owner/modes and keep the previous usable state. An invalid config keeps the previous working config. Requested, saved and actually running settings are distinguishable; if saving succeeded but the restart did not, the result shows exactly this failure and the recovery. Bridge startup settings take effect after a controlled restart; **do not add hot reload**. For node fields use only an existing confirmed way of applying. One supported config scenario saved/pending → restart → observed effect is enough, plus the negative cases of common validation.

Show the current service state and boot enablement separately. Stop by itself does not disable autostart; explain this in the interface. An ordinary apply/update keeps a deliberately stopped service stopped: do not start it without an explicit Start/agreed action. Before changing node+Bridge show the affected units and the dependency semantics; reboot follows the established boot policy. A separate enable/disable UI or desired-state manager is not required: the standard path and an understandable state are enough. In systemd, `restart` may start an inactive unit, so do not apply it without accounting for the initial state ([systemctl](https://www.freedesktop.org/software/systemd/man/latest/systemctl.html)).

Profile/data-location/destructive maintenance follow the existing separate policy, without a permanent `--yes`/`KASPAD_NONINTERACTIVE`. Reconnection, page reload and a repeated press find the retained original operation; a conflicting/expired repeat does not start a second update. When Cockpit is unavailable, the CLI can diagnose and complete/restore the same operational path.

The A → B transition checks trust/profile/compatibility before switching. Appdirs and the expected identity are preserved. Separately check a startup failure of B and an interrupted update; a remaining old executable does not prove that a changed database can be rolled back. Follow the existing refusal/restore policy, without automatic reset, data deletion or a permanent bypass of interactive protections.

For A/B keep the available source revisions and hashes of both artifacts; name in advance the observable change in the executable content of B and the compatibility. Renaming an archive or updating only the receipt does not prove an update. When returning control, check the actually installed version, not only the successful exit code of the script.

**Acceptance:** a compatible update to a genuinely different verified B; refusal of an invalid seal/wrong profile/unsupported DB transition; available CLI recovery; an understandable outcome; preserved data and process control. A special existing seam is described in §4.

### Step 5. Full web scenarios and Bridge

Bring the three scenarios of §1 to completion. Show the permitted profile, identity, sync and freshness, peers, real resources, bounded logs, failure reason, settings, lifecycle and update state. Core UI/assets must work without a CDN. Limit rebranding to Qaspa names, texts, configuration, chosen assets and entrypoints; do not fork stock Cockpit.

Use the existing Bridge view and its DTOs with the actual units, activity windows and reset semantics: worker activity is not the exact number of connected physical ASICs; hashrate is an estimate; runtime counters do not mean durable history or spendable reward. Do not show a field with an indistinguishable fallback as a confirmed network metric; an unsupported value may be hidden/marked unavailable. Identity/sync are taken from the common RPC observation path. Software-miner `/stats` and Bridge `/api/stats` are not interchangeable; a new metrics/history store is not needed. Exact fields and limitations: [E17](../research/QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md#e17-current-reuse-and-qualification).

Keep the full payout; if firmware limits the length, the optional worker may be dropped, but the address must not be truncated. For an external ASIC, payout/worker form the `mining.authorize` username in the vendor card and are applied **on the device**, and Bridge receives them when the client authorizes. Changing the card does not reconfigure a running ASIC; the actually authorized canonical destination is checked. There is no common Bridge payout override/store; `--internal-cpu-miner-address` applies only to the internal miner. The card contains model/firmware, endpoint, actions in the vendor UI and the observed result ([default_client.rs](https://github.com/qaspa-org/qaspa/blob/d7e2c6cc496a180d6a3d4a5af6ba4cc6ebabb396/bridge/src/default_client.rs)).

The existing Bridge already embeds `bridge/static` in the binary. Reuse and, if necessary, adapt this single copy. **The legacy Bridge config writer stays disabled**: do not enable `RKSTRATUM_ALLOW_CONFIG_WRITE` and do not make changes in parallel through `POST /api/config`. The shared helper applies the supported **host settings of the node/Bridge**; reuse of stats/assets does not permit a second apply path. Check the effective environment, the read-only legacy endpoint and the common web/CLI result. Source: [prom.rs](https://github.com/qaspa-org/qaspa/blob/d7e2c6cc496a180d6a3d4a5af6ba4cc6ebabb396/bridge/src/prom.rs).

For a fresh controlled profile start with an empty data root and consume the existing [C/N bootstrap procedure](../../../bridge/docs/README.md#4-bootstrap-a-fresh-tip-then-connect-the-device). Bridge waits for sync before opening Stratum; the optional internal miner starts after the wait. If a separate software bootstrap miner is needed, it is a bounded fixture step with a thread/pacing budget, a standard stop and a recorded boundary before ASIC evidence. Do not carry the unsynced-mining mode into the public profile. The UI distinguishes process running → waiting for node/sync → Stratum listening → device getting work; loss of RPC/node does not turn into «everything works» or a restart loop.

ASIC-only requires a card from the owner of the qualified Bridge: reachable endpoint, expected profile, artifact/config receipt, access conditions, available observation and trust boundaries. Browser→Cockpit and ASIC→Stratum are different routes. For self-hosted choose a specific permitted private Stratum listener; RPC/admin/config remain private. Check the connection from the stated network position of the device; `localhost` or reachability of the service from a browser does not prove this. If there is no read-only view, device-side observations and an operator receipt within their real limits are enough; do not add a public dashboard.

Do not prefill the real flow with a public fixture/example payout. Validate the payout with the existing codec/payment contract: checksum, admissible HRP/version/length and canonical encoding. The address does not contain Chain ID/genesis and does not prove key ownership or backup coverage; these inputs come separately from the trusted profile and the existing Wallet handoff. After save/reboot/fallback/reapply compare the full **canonical** payout parsed by Bridge with the handoff; admissible codec normalization must not be counted as truncation. Separately check the refusal to hand out work when the expected node identity does not match, even with a correct address. For an external Bridge, information about the chain remains within the limits of trust in its operator/receipt. If the full address does not fit in the firmware, refuse explicitly for this tuple; an alias/mapping workaround is not part of the task. Basis: [address codec](../../../crypto/addresses/src/payment.rs) and [payment contract](../../protocol/PQ_PAYMENT_V1.md).

The Cockpit session belongs to the host administrator. Hiding buttons does not limit rights; an origin check is not auth. The user of an external ASIC gets instructions/permitted mining observation, not a host-admin account. Accepted shares do not automatically denote a received or spendable reward.

**Acceptance:** actions from a real browser change the needed installed unit and reflect the result; the ASIC/Stratum chain uses the existing Bridge; the ready UI/assets and operations are not copied into separately maintained implementations.

### Step 6. Installed E2E and fixes

Implement a reproducible test entry and run the matrix of §5–6 on the exact assembled artifact. Extend the existing Playwright/release patterns. The logical operation names in this Goal are requirements, not already existing CLI commands; publish the actually verified invocations after implementation.

Fix found defects in your own code within scope; hand cross-component defects to their owner with a reproducible receipt and continue the independent parts. Do not replace the installed path with source tests or a mock page. For each fix run the affected checks; finally repeat the necessary integrated path on the current candidate.

### Step 7. Runbook, independent user and handover

Give a teammate with a macOS/Windows browser one published sequence: obtain a supported environment → install → log in → start → diagnose → change settings → update → recover → remove only your own test resources. The runbook must have real commands, prerequisites and expected results, with no hidden manual actions.

Ask a person independent of the author to go through it; record active time, waiting separately, number of attempts, errors and help. Do not present your own Playwright as human usability. For ASIC use the available permitted equipment and owner N; there is no obligation to buy/rent hardware.

Then perform an independent review, fix the comments, check the applicable required checks and assemble the receipt of §8. Merge only under the existing authority and repository rules, without removing protections; this Goal does not assign merging of others' #55/#73 and does not permit a public deployment or spending.

## 4. Known update seam: do not lose control of the nodes

On the source versions, `testnet/pilot/pilot.example.json` points `binary_dir` inside `/srv/qaspa-pilot/bundle/built-cli`. Pilot checks the recorded process identity, including `/proc/<pid>/exe`; Services update renames the bundle after stopping only Services. The running node stays alive, but the executable path changes and pilot justifiably marks the process `unowned`.

Sources: [config on master](https://github.com/qaspa-org/qaspa/blob/4c9a5ce6741c3060d83246c9e77dc538d8ddfe7f/testnet/pilot/pilot.example.json), [pilot.py](https://github.com/qaspa-org/qaspa/blob/4c9a5ce6741c3060d83246c9e77dc538d8ddfe7f/testnet/pilot/pilot.py), [PILOT.md on #55](https://github.com/qaspa-org/qaspa/blob/7161a5bf74d863b4aaea858edcbf3150c4cc5916/services/release-bundle/PILOT.md), [the author's installed receipt, F1](https://github.com/qaspa-org/qaspa/pull/55#issuecomment-7628769221), [integration follow-up](https://github.com/qaspa-org/qaspa/pull/55#issuecomment-7628896158). Re-check the current status of the fix at intake.

**Source update:** #55 already has candidate `21c62b54`: PILOT uses a verified versioned `node-bin/<commit>` outside the replaceable bundle and a guard against an occupied bundle. Do not assign its reimplementation. [Follow-up on this head](https://github.com/qaspa-org/qaspa/pull/55#issuecomment-7631982349) reports 75/75 release tests, including three new cases, but not a native real-Qaspa A→B; remaining questions of serialization of the check/rename and identity-safe test cleanup are noted. The previous F1 is the historical reason for the change, not a claim that there is no fix candidate.

Agree with C/N and S on effective binary paths and switching, consume the current owner-qualified receipt or make a narrow agreed change. A controlled stop/switch is performed by the current lifecycle owner. A versioned pilot node-bin does not currently mean automatically the same payload for Bridge/operator. During an update, a competing legacy launch from the replaceable directory must not be allowed: an agreed exclusion/serialization contract is needed; a repeated scan before rename does not by itself replace it. Do not weaken PID/boot/exe/argv checks, do not rewrite ownership records and do not make an arbitrary signal a standard recovery.

The new systemd/Cockpit path must separately prove A → B: the expected version is running; status/stop/start/restart keep working; there are no orphan/unowned processes; chain/profile/data are preserved. Services PostgreSQL `db_schema` does not prove compatibility of node RocksDB.

The existing installed Explorer/genuinely different bundle receipt is useful, but was performed on native arm64 with x86_64 binaries through Rosetta and a local unpublished B. This is not a qualification of native Linux x86_64, Cockpit, an independent operator or the F1 fix. Green Services CI does not close these claims.

### Minimum failure matrix of the common operation

These are checks of the already promised config/update/recovery, not a new workflow engine. Use the bounded record/lock of step 2: target, stage where needed, source/target versions and the observed result. Automatic replay and permanent operation history are not required.

| Interruption point/conflict | Required result after re-login or CLI recovery |
|---|---|
| Verification/staging before changing the active state | A/config/data remain in force; cleanup touches only its own staging |
| Config saved, restart not yet finished | Requested/effective revision and actual service state are visible; the previous config is available; there is no false «applied» |
| Services stopped, switching not yet finished | The outcome reflects stopped/interrupted; safe continuation or return by the original operation ID, without reset |
| B selected/started, readiness not reached | Sync and fault are distinguishable; bounded health deadline; rollback only with proven DB compatibility, otherwise preserved data/diagnostics and the existing restore path |
| Change performed, final result not yet recorded | Reconcile by the actual version/config/unit/profile completes the original operation; no repeated mutation is started |
| Two tabs/CLI, stale config, another target or the same ID with different arguments | One conflicting writer; explicit conflict; a foreign resource is not touched |
| Insufficient space/no rights to write the durable result/config | Check before publication and after an already performed service action: the uncertain/interrupted state is reconciled by the CLI against artifact/config/unit/data; no false success or full rollback is claimed; data is preserved, there is no automatic cleanup |
| Helper/session died, an operation record remains | Resumption checks the real owner/host state; it does not release an active lock on a timer alone and does not report an unknown result as success |

Test errors on an owned fixture within the bounds of the scenario. Green status must not be restored by disabling a check, ignoring a failed stop, substituting a profile or deleting a directory.

## 5. Where to run E2E without a personal Linux PC

| Environment | What to check | Conditions |
|---|---|---|
| A direct disposable native Ubuntu 24.04 x86_64 VM job | Installed Cockpit/PAM/systemd, intended permissions, browser and CLI, update/recovery | A real VM, not an ordinary container with mock systemd; pinned versions; an intended account separate from the runner with unconditional sudo |
| A separate disposable Linux guest VM + external controller/browser | A real reboot and return of control/data/services | The controller survives the guest reboot; service restart/SIGKILL does not replace reboot |
| An already available shared Linux server | Hosting an isolated test guest, access over a permitted private/SSH channel | System changes, fault injection and reboot only inside a guest owned by the task; CPU/RAM/disk limits; others' processes keep running |
| Windows/macOS teammate | Launching the ready CI flow, viewing receipts, manual work in the browser through permitted access | No local Linux/systemd, wallet installation or source build for the sake of using the UI |

Do not promise nested virtualization on any CI runner. First use a really available VM path; if there is none, prepare a minimal adapter in the conditional estimate of §9. Do not create a VM management platform and do not buy a server.

Test resources have unique run IDs, ports, units and data roots with verifiable ownership. Cleanup works from the manifest of the specific run, refuses an unknown resource and keeps useful failure artifacts. Check a foreign sentinel workload and a second concurrent run before/after your operations.

Do not apply global `pkill`, `killall`, indiscriminate prune/reset, stopping of unknown compose projects or a reboot of a shared host. Elevated rights are limited to the prepared disposable target and the documented required actions.

## 6. Evidence matrix and qualification boundaries

| Scenario | What must be visible in the receipt |
|---|---|
| Clean node-only | Verified role payload, empty data root; no checkout/compiler and no extra Services/Wallet dependencies; actual versions, identity and sync |
| Bootstrap/access | Initial SSH/admin access → verified browser URL/login; installer interruption/retry, port/path/space conflict; original access and a foreign installation preserved |
| Bridge ownership/config | Explicit external mode, one node instance; missing/invalid config rejected; legacy writer disabled; web/CLI use a shared config revision |
| Login/permissions | Real Cockpit/PAM login and intended elevation; an action without the corresponding rights rejected; hiding UI is not the only control |
| Lifecycle from the browser | Start/stop/restart of a specific unit, real service/RPC state and bounded journal; active and boot enablement separated; a stopped service is not started by an ordinary apply/update |
| States and diagnostics | Initial sync, synced, wrong identity/profile, stale/unavailable and fault are distinguishable; filesystem resources measured |
| Config | Fields match the finite list; unknown/invalid input rejected without losing the working config; one change saved/pending → restart → observed effect, without a hidden CLI override |
| Compatible A → B | Two identified different artifacts; correct version, same profile/data; lifecycle ownership preserved after update |
| Rejected update/recovery | Invalid seal, wrong profile, unsupported DB transition, B startup failure and interruption; no data reset or unconfirmed downgrade |
| Disconnect/retry | Reload/loss of connection/repeat do not produce a second mutation; the retained outcome is available; an unknown/expired ID is not executed as a new action |
| Web down | CLI uses the same operational path for diagnostics and recovery |
| Offline UI assets | The chosen core screens/actions work without loading CDN assets |
| Guest reboot | An external controller records the same guest ID and a changed Linux boot ID; checkpoints/identity preserved, units follow the established boot policy, lifecycle available within the deadline |
| Software mining | Fresh controlled bootstrap and boundary recorded; installed Bridge: job → submit → fixture result, correct units/activity/reset labels; a single connect/subscribe or direct-node miner API does not replace this path |
| ASIC route/payout | Endpoint reachable from the client network; no fixture payout by default; invalid checksum/encoding or unsupported HRP/version/length rejected; canonical complete destination preserved. Wrong node identity is checked separately from the address |
| Physical ASIC | Named model/firmware; full payout, save/reboot/fallback/reapply; separately reward → maturity → spend through the existing Wallet/Mining procedure |
| Cleanup and concurrency | Only resources owned by the run are removed; the sentinel and the second run are not disturbed |
| Non-author flow | A person goes through the published path; time, errors and hints are recorded; hardware/unexecuted parts are marked separately |

In fit, map the rows of the software matrix to a finite set of checks of the chosen configuration. Check common config/update/locking failures on the common operational path; do not multiply every failure by all roles and browsers. Separate installed journeys cover the real differences of payload/user path. A new test is added for a specific uncovered risk.

For each scenario, before running, state the fixture/input, action, independent observable assertion, deadline and state restoration. Choose the deadline per specific fixture, without an invented universal sync/reward time and without changing consensus/difficulty. On a timeout keep the actual FAIL/NOT RUN and the reason; a fixed sleep, HTTP 200 or an open TCP socket do not replace an assertion. Keep the boot ID (for example, `/proc/sys/kernel/random/boot_id`) and guest ID from both sides of a reboot: a new empty VM does not prove that the previous guest survived.

Software, hardware and human evidence are not interchangeable. The current [owner-deferred ASIC boundary](MINING_NETWORK.md) remains: hardware NOT RUN **does not block a qualified software delivery/closed pilot**, does not become a new required CI gate and does not permit buying equipment. At the same time, hardware-qualified readiness/closing G5 without named-device evidence is not claimed. An independent user run needs a real person; when there is no participant, the software result and the usability observation are recorded separately, with an executable remaining procedure and an owner.

A documentation merge means acceptance of this assignment. The implementation merge is performed under repository rules after presenting software acceptance and the remaining observations; the merge itself does not close checks that were not run. Close the current applicable milestone and explicitly keep the deferred hardware/human limitations, without a blanket «everything is verified». Already qualified receipts are consumed only within the exact source/artifact/profile and the proven scenario.

## 7. Claude Code: roles, models and effort

Use one main Claude Code session with ordinary subagents. A separate Agent Teams/orchestrator infrastructure is not needed for this Goal. This is a recommendation on division of labour and costs, not a guarantee of the chosen model's result.

| Role | Model alias | Effort | Responsibility |
|---|---|---|---|
| Lead / integrator | `opus` | `high` | Intake, first slice, shared contract, assignment of writable paths, owner seams, final verdict |
| Operations / release / systemd | `sonnet` | `high` | The single shared helper, config/update/recovery, role packaging/units in agreed files |
| Cockpit / Bridge UI | `sonnet` | `medium` | Web journeys, states, local assets, consumption of the shared contract; `high` only for a specific difficult seam |
| E2E / isolation / recovery | `opus` | `high` | Installed artifact, test environment, failure matrix, real guest reboot and exact receipts |
| Independent reviewer | `opus` | `high` | Read-only check of scope, duplication, lifecycle/recovery and reliability of evidence; no review of their own implementation slice |

Order: lead and fit → agreed contract → at most three parallel worker streams (operations, UI, E2E) → integration → independent reviewer. This is a task limit to control conflicts, not a technical limit of Claude Code. Do not launch five competing writers and do not give agents the whole task without boundaries.

Give each one this Goal, the exact baseline, allowed paths, the specific input/output, the prohibitions of §1, the needed rows of the §6 matrix and the receipt format of §8. With worktrees, set the agreed commit explicitly; do not rely on whatever HEAD happens to be current. Only the lead changes the shared contract/shared files or explicitly hands over sole ownership.

Example of starting the main session:

```sh
claude --model opus --effort high
```

Example of an optional custom subagent in `.claude/agents/qaspa-operator-web.md`:

```markdown
---
name: qaspa-operator-web
description: Implement the assigned Qaspa Cockpit interface within the operator Goal.
model: sonnet
effort: medium
---
Follow docs/product/execution/OPERATOR_ONBOARDING_GOAL.md.
Change only paths explicitly assigned by the lead.
Consume the agreed operation contract; return changes, exact checks and remaining gaps.
```

Committing a set of agent configs is not required for the sake of the product itself; use the existing working way of delegating. The actually supported fields are `model` and `effort`, not invented `reasoning_effort`/`thinking_budget`. `CLAUDE_CODE_EFFORT_LEVEL` may override per-agent effort; check the effective settings. Do not bypass organization/provider limits.

Aliases depend on the provider and change over time: record the Claude Code version and the actually selected model/effort in the receipt. Do not enable `max`/`xhigh` for everyone by default; use them only for a specific difficult check with a clear reason. The configuration was checked against the official [model configuration](https://code.claude.com/docs/en/model-config) and [subagent docs](https://code.claude.com/docs/en/sub-agents) on 11 December 2026.

## 8. Acceptance and final receipt

The software milestone is completed by a working implementation, PASS of the applicable software scenarios/required checks and an independent review. The outcome contains **three separate statuses: software delivery, independent usability, physical ASIC qualification**. With owner-deferred hardware or an unavailable person, state NOT RUN, the owner, the required input and an executable remaining procedure; do not hold the VM and do not keep waiting without an assigned external run. This does not permit declaring hardware/usability PASS. In the existing PR/evidence location publish:

1. The chosen source commit/tree, artifact A/B hashes/seals, profile/identity, Linux image/arch and versions of Cockpit/systemd/browser; the exact commit for each result.
2. Changed paths and the owner of the capability; which ready-made components were used and why there is no second installer/controller/config/update engine.
3. Real install/helper/E2E invocations, PASS / FAIL / NOT RUN results per §6, relevant CI run/job links; sanitized browser report/trace/screenshots and service/operation logs.
4. Separate update/recovery/reboot/cleanup receipts; confirmation that appdirs/identity/lifecycle ownership were preserved and that there was no impact on others' load.
5. Hardware tuple and limitations, independent human attempt and help; the absence of a hardware/human run must not be masked by a software PASS.
6. Measured substantive implementation/config LOC separately from test LOC, excluded generated/vendor/lockfile changes, deviation from the estimate and the reason.
7. Result of the independent review, applicable required checks, current PR/merge status and concrete remaining limitations. This does not declare public readiness of the network/wallet.

**Continuation after an agent interruption.** Maintain one short progress receipt in the existing PR/evidence location: exact source/artifact, completed steps and evidence links, current CI run/job IDs, owned target/run ID, unfinished operation IDs, next step. A new agent first checks the live head and the state of the recorded jobs/operations and attaches to them. Loss of context is not a reason to repeat install/update or create yet another guest. An expired target/changed artifact require a new run ID and an explicit limitation of old PASSes. No additional database/orchestrator is needed.

The CI queue, a runner, a running build or test are not completion and are not in themselves a blocker. Continue the independent parts, wait using the standard mechanism, study the result and fix the defect. Do not rerun frequently and do not count queued/running/skipped or zero matched tests as PASS.

Before concluding, re-check the live head. Do not carry PASS over to changed code without assessing the affected behaviour; do not rerun all unrelated infrastructure for the sake of a documentation diff. Do not lower branch protections, assertions or verification rights for the sake of a green status.

Publication and discussion stay in qaspa-org/qaspa. Follow AGENTS: do not notify/tag upstream and do not create cross-repo conversation references. For third-party code follow the [reuse/license map, §4](../research/QASPA_OPERATOR_WEB_FIRST_PLAN_2026-12-11.md#4-reuse-and-reference-map-for-implementers): Kaspa NG is a reference within agreed limits, not permission to copy restricted code/assets. Record source/license/attribution; do not rewrite ready permitted components without need.

## 9. Estimate of scope and time

The detailed breakdown stays in the [plan, §5](../research/QASPA_OPERATOR_WEB_FIRST_PLAN_2026-12-11.md#5-scope-and-estimate). The detail in this Goal does not add a second budget.

| Scope | Estimate |
|---|---:|
| Substantive implementation and necessary configuration | **1 950–3 800 LOC** |
| Targeted tests, installed E2E, recovery/isolation | **1 550–3 050 LOC** |
| Total | **3 500–6 850 LOC** |
| Working planning figure | **about 3 000 + 2 300 = 5 300 LOC** |
| Conditionally, if there is no reusable disposable-VM path | **another 100–250 orchestration/config + 150–300 tests = 250–550 LOC** |

Qaspa adaptation (450–950 implementation + 250–600 tests), rebranding (100–250 implementation), packaging and first fit are already inside the main lines. Do not add them again. Vendored/generated code, mechanical lockfile changes, documentation and template scaffold do not count as product implementation LOC. Substantive units/config/CI orchestration are counted separately from automatically created boilerplate.

Base labour: **14,5–27 engineering days of 6 productive hours = 87–162 hours**, usually 3–6 working weeks for one experienced implementer. Two coordinated streams can shorten the calendar to roughly 2–4 weeks with ready inputs; tokens/number of agents by themselves do not guarantee this duration. With the conditional VM adapter add 1–3 days; the overall range is then **3 750–7 400 LOC and 15,5–30 engineering days**.

The additional detail of this Goal expands lines already accounted for in packaging/config/update/Bridge/E2E: first-access preflight, external Bridge mode, one config writer, fresh-tip bootstrap, interruption/concurrency and reboot evidence. Do not add a separate budget for a repeated description. In fit explicitly check whether the integration work found fits into these lines; a proven gap in fixtures/contract requires a transparent re-estimate, not a hidden expansion.

The confidence of the estimate is **5/10 before first fit**. Measure the first slice and recalculate the remaining scope from the facts, keeping the scope and explaining the delta. Waiting for synchronization, CI and device access is accounted for separately from productive engineering hours. A new wallet and its platforms are absent from these figures.

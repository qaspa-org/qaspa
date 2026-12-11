# Qaspa operator onboarding: decision study and implementation handoff

**Updated:** 11 December 2026. **Status:** research proposal for PR #81; no runtime implementation or public deployment is delivered here.
**Scope:** web-first independent full-node operation and existing ASIC participation, reusing Qaspa and suitable ready-made components. Console commands support diagnostics and recovery; desktop/extra host platforms/fleet are later priorities.
**Authority:** the [Decision Register](../DECISION_REGISTER.md), [Phase 3 release plan](../phases/PHASE_3_SERVICES_RELEASE.md) and [launch checklist](../LAUNCH_READINESS_CHECKLIST.md) remain normative.

This version consolidates the earlier 1,493-line sequence of research rounds. The original text is retained in the [historical archive](QASPA_OPERATOR_ONBOARDING_HISTORY_2026-12-10.md), including its dated observations, corrections and placeholder systemd experiment. Use this report for the current recommendation and the [evidence and experiment companion](QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md) for exact sources, limits and proposed measurements. The older report's repeated “final” conclusions do not override this version.

## 1. Recommendation and what changed

**Owner clarification, 11 December: web is the primary interface, including actual configuration, start/stop/restart, logs, update and recovery.** Console commands use the same operations for support. The [web-first delivery plan](QASPA_OPERATOR_WEB_FIRST_PLAN_2026-12-11.md) records the complete scope, ready-project map and revised estimate.

The preferred first implementation to qualify is **stock Cockpit on one Linux target + a small Qaspa extension page + the existing Bridge mining view**. Systemd owns the node/Bridge processes. Reuse Services #55's release verification and rehearsal machinery for separate role outputs. This avoids building a second host authentication/control system; it is a source-backed recommendation pending a bounded 1–2 day installed check, not a claimed Qaspa/Cockpit runtime result. Existing Admin remains the team/pilot surface, with a narrow native mode as an alternative only if the preferred path fails the fit check.

For an ASIC owner who already has a backup-covered PQ payout address and uses an existing qualified bridge, the device-side work is a setup card in the vendor UI. A new wallet user still needs the existing wallet and backup flow on a trusted machine. A self-hosting miner additionally operates a node and Bridge as separate services.

The recommendation is conditional on Qaspa qualification. Native-first limits the initial support matrix; it does not establish that systemd is inherently more reliable than a properly operated container. A minimal persistent OCI/Compose path remains a credible alternative for an operator cohort already using containers.

### Findings that materially change the previous plan

| Finding | Consequence |
|---|---|
| Node startup performs persistent database migrations, and `--yes` / `KASPAD_NONINTERACTIVE` approves all interactive questions, including database deletion decisions. | A normal service must not carry blanket approval. Binary rollback and database rollback require separate evidence. |
| `getMetrics.storage_size_bytes` is currently hardcoded to zero. | Measure filesystem free space and actual database/WAL usage; do not display this RPC value as measured disk consumption. |
| `getSyncStatus` additionally checks transitional IBD; `getServerInfo.is_synced` does not. | Compose status from explicit identity, sync, peer and freshness observations. One generic “online” flag is insufficient. |
| Current Admin #73 defaults to watch-only, restricts CORS, and avoids Docker initialization in pilot mode. | Correct the old blanket description of a mutating, Docker-dependent Admin. It remains private and optional because of its scope and dependencies. |
| #55 contains a real controlled release bundle, but its manifest is a development profile and its `db_schema` describes Services PostgreSQL compatibility. | Reuse its machinery; do not interpret it as a public node package or a RocksDB downgrade guarantee. |
| The cited Hiveon Custom Miner page describes software-miner archives. | Use actual ASIC vendor/Hub documentation for the device workflow. It does not establish Qaspa support. |
| ASIC configuration carries the full payout, optionally followed by a worker suffix, and may include multiple fallback slots. | Qualify persistence and every active failover target, not only initial primary-endpoint connection. |
| Solo block discovery is stochastic. | Everyday onboarding can establish correct work/shares before a personal reward; release/device qualification still needs the full reward path. |

Source observations and exact revisions: [E1–E7](QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md#e1-source-snapshot-and-authority). External documentation and inference boundaries: [E8–E13](QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md#e8-native-and-container-operation).

## 2. Evidence baseline and scope

The source inspection used these immutable snapshots, not an assumption that all open branches were already merged:

| Surface | Revision | Interpretation |
|---|---|---|
| Qaspa master | `24ea601edfbb8ffe67015f600ad6d09850d8ca1e` | Node/RPC/runtime source and current normative documents inspected |
| Research #81 before this revision | `a6458a40ae984059d3d87cae536b9e9b80cf6e33` | Historical research being consolidated |
| Services #55 | `7161a5bf74d863b4aaea858edcbf3150c4cc5916` | Tracked controlled release-bundle candidate; still Draft at inspection |
| Admin #73 | `942bcc1719a673ab041b2ca564d1a139885c9a5f` | Watch-only candidate; still Draft at inspection |

At the original inspection, all 21 #55 inline threads were resolved and some workflows were still running. A later check of the same 7161a5bf source found integrated 85/85 tests, browser 10/10, clean-install and closed-pilot rehearsal PASS; [E17](QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md#e17-current-reuse-and-qualification) records exact receipts. Follow-up master 7afa8c5c adds the getBlockViewTags DAA correction without changing the operator integration findings. These candidate-specific results are not an installed web-first release or a physical ASIC receipt.

The existing plan permits P3-06 packaging and controlled-profile preparation to proceed independently. Public P0-03/G1 identity and bootstrap remain necessary for a public-node claim. #55 is the release reuse/handoff dependency; #73 is an independent optional Admin workstream, not a technical prerequisite for a standalone node. Respect existing owner sequencing without manufacturing an Admin dependency. [E1–E3]

**This research completes:** source-backed comparison, corrected reuse boundaries, a bounded effort estimate, decision-changing unknowns and falsifiable experiment definitions.

**This research does not establish:** a signed public artifact, public profile, measured minimum server, fresh-host Qaspa/systemd runtime, supported physical ASIC, public network readiness or owner release authorization. These are existing implementation and qualification work, not failures to collect another generic article.

## 3. Operator roles and the smallest useful experience

| Person / role | Required local software | Required input | Useful first success | Separate responsibility |
|---|---|---|---|---|
| Independent validating node operator | Qualified `kaspad` artifact and chosen service manager | Approved identity/profile; supported host; declared data directory | Correct identity, peers and observed sync progress | Public RPC, archival retention and wallet use |
| Inbound P2P provider | Same node role, with demonstrated reachable P2P | Approved profile and intentional network exposure | Authorized external peer connects for the tested address family | Being a seed or public RPC provider |
| ASIC owner using an existing Bridge | Stock vendor UI; an existing fleet manager only if qualified | Backup-covered payout, trusted Bridge, complete username and device settings | Authorization, fresh jobs, accepted shares | Bridge/node lifecycle and the release's full reward qualification |
| Self-hosted solo miner | Node + existing Rust Bridge, independently supervised | Same compatible release family, private node connection, payout | Above signals plus own node validation | No pool ledger or payout custodian |
| Node RPC provider | Node with explicitly selected RPC/index capabilities | Declared exposure, access and resource contract | Qualified RPC for the claimed operations | Services/PostgreSQL remain optional |
| Services provider | Existing Services stack and a qualified node source | Declared history/indexing/security/capacity contract | Ready service for its claimed view | Separate resources and lifecycle from node-only operation |
| Team pilot observer | Current Admin candidate and its actual dependencies | Private access and pilot endpoints | Read-only pilot visibility in the qualified mode | External node onboarding |

**Node-only installation asks for no wallet or payout.** It does not require PostgreSQL, Redis, Explorer, Admin or a software miner.

**Miner keys stay with the wallet owner.** A Bridge receives a public payout address; its configuration and support bundle must not require seeds, private keys, wallet backups or ASIC administrator credentials.

### Three entry choices

1. **Run a node.** Authenticate the initial host package, open the web entry, select the approved profile and manage the installed service there.
2. **Connect my ASIC.** Prepare a covered payout if needed; copy the web setup card for a qualified Bridge; verify device persistence/fallback and observed work. No Cockpit or node installation is required on the ASIC owner's computer for this role.
3. **Run my node and Bridge.** Add a compatible Bridge from the same web entry, keep node RPC private, and use the existing mining view.

One verified host bootstrap is necessary before the web console exists. Reuse a standard host web service rather than inventing another authentication or fleet platform. Systemd remains the single supervisor. The console fallback shares Qaspa operation implementations with the page.

### Validation versus public reachability

A node's ability to validate and its ability to accept unsolicited public P2P connections are separate properties. A home operator may have outbound connectivity behind NAT/CGNAT; the exact supported Qaspa configuration still requires testing against the approved profile. Do not declare the node broken solely because inbound service is unavailable, or count it as an inbound provider merely because it has a listener. Record IPv4 and IPv6 reachability separately. The installer should not silently change router configuration. [E13]

The existing controlled `--pq-devnet` explicitly restricts listeners/peers. It is suitable for local mechanics and existing rehearsal, not a public networking template. A local multi-process test cannot establish public reachability or independent failure domains. [E5]

## 4. Compare viable approaches

### Runtime alternatives

The table below compares runtime/packaging foundations. Its legacy packaging LOC excludes the complete web scope; use section 11 and the linked web plan for the current delivery total. Native runtime and primary web interface are compatible choices.

Scores below are **planning judgments for this Qaspa delivery scope**, not measured availability, security certifications or probabilities. Reliability means anticipated operational dependability after qualification (10 better); confidence means strength of Qaspa-specific evidence (10 stronger); complexity means implementation/support difficulty (10 harder). Equal reliability estimates deliberately avoid asserting that containers are intrinsically inferior. LOC excludes reused code, generated/vendor files and operator documentation.

| Approach | Reliability estimate | Confidence | Complexity | Indicative implementation/config LOC | Decision |
|---|---:|---:|---:|---:|---|
| Native artifact + direct systemd + thin status/check flow | 8/10 | 6/10 | 4/10 | 900–1,900 for complete node + Bridge packaging scope; tests separate | Leading first supported path |
| Minimal persistent node/Bridge OCI images + Compose | 8/10 | 4/10 | 5/10 | 1,000–2,200 as an alternative full path; 300–700 incremental if shared native release contracts already exist | Credible challenger when a named container-operator cohort exists |
| Generalize pilot into the public supervisor | 6/10 | 4/10 | 7/10 | 1,200–2,800 before equivalent regression work | No demonstrated advantage over the existing OS supervisor |
| Adopt/fork kHOST | Unrated | 3/10 | 7/10 | Not bounded until network/release/lifecycle source differences are mapped | UX reference only |
| New all-in-one Admin/installer/remote daemon | Unrated | 2/10 | 9/10 | No defensible small estimate | Outside this objective |

The first two ranges are alternatives, not additive. The OCI incremental estimate excludes the already shared artifact, identity, status and recovery work. The kHOST and all-in-one rows are intentionally not given invented reliability or LOC figures.

Docker documents production Compose deployment. The evidence against the current Qaspa dev Compose concerns its particular role mix, development configuration and controller privileges; it is not evidence against container operation in general. Any container candidate needs its own persistent volume, UID/GID, shutdown, image provenance and effective port-exposure qualification. [E8]

**What would change the recommendation:** run the same clean-host, reboot, update, recovery and support-friction observations for a minimal container alternative if real operators already have that environment. Prefer it for that cohort if it reduces setup/maintenance burden while preserving the same acceptance. Do not qualify two production paths merely to keep a comparison table symmetric.

### Shared tooling and ready web management

The existing CLI RPC module already invokes GetServerInfo, GetSyncStatus, GetMetrics and peer operations, but prints Debug-style output. Reuse the client/types in one structured operation adapter. Web and console must not acquire separate config/update/recovery implementations. [E17](QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md#e17-current-reuse-and-qualification)

Cockpit is the preferred host-console candidate because native service/session/log functions already exist. A small extension supplies Qaspa-specific behavior; the CLI calls the shared executable directly, not an assumed Cockpit REST API. Existing Admin is not already a native controller: its actions/logs target Docker, and its software-miner DTO differs from Bridge workers. [E18](QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md#e18-ready-web-host-management)

The [teammate E2E plan](QASPA_OPERATOR_WEB_FIRST_PLAN_2026-12-11.md#testing-without-a-linux-workstation) requires no personal Linux machine: use a disposable hosted Linux VM for installed browser/service checks and a separate guest with an external controller for real reboot. On a shared server, all tested system changes stay inside that guest; resource capacity and ownership-checked cleanup are explicit. This workflow is proposed, not already implemented. The [agent handoff](QASPA_OPERATOR_AGENT_HANDOFF_2026-12-11.md) now specifies exact inputs/base, shared-file ownership, one operation contract, work order and per-scenario completion evidence. [E19](QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md#e19-ci-isolation-and-teammate-e2e)

The public wallet remains a separate delivery using the existing Rust core and Flutter workspace. Flutter native/web bindings are incomplete; current compact-PQ generation/signing supports Linux x86_64 only, and browser storage/locking/backup need their own work. Cockpit consumes only a public payout; no second wallet or signer is introduced. See the [shared-foundation boundary](QASPA_OPERATOR_WEB_FIRST_PLAN_2026-12-11.md#wallet-boundary-and-shared-foundation) and [E20](QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md#e20-wallet-foundation-and-platform-boundaries). The separate [wallet client comparison](QASPA_WALLET_CLIENT_OPTIONS_2026-12-11.md) assesses Flutter readiness and a TS alternative with common Rust work counted once; it does not change the operator budget.

The [reuse map](QASPA_OPERATOR_WEB_FIRST_PLAN_2026-12-11.md#4-reuse-and-reference-map-for-implementers) includes kHOST, Kaspa NG and KDX with exact applicability/license limits. NG is a conceptual reference, not a source port; KDX is deprecated. Do not replace permitted ready components merely to build a Qaspa-branded framework.

## 5. Reuse ownership and dependency direction

| Capability | Existing owner / implementation | Proposed reuse | Boundary |
|---|---|---|---|
| Network identity, genesis, seeds and cross-network policy | C/N, P0-03/G1, D02/D03 | Consume the approved contract and instance | No separate operator network registry or guessed public values |
| Artifact assembly, integrity and runbook tests | Release/Services, P3-06, #55 | Add role outputs or a narrow target in the existing workflow | Node role does not inherit application runtime dependencies |
| Node persistence, RPC and sync | Node/consensus owners | Existing binary and RPC fields | No operator-side schema migration engine |
| Service lifecycle | systemd for proposed native path | Directly owns each daemon | Pilot remains the controlled rehearsal manager |
| Host web session and service/log interaction | Stock Cockpit, subject to target qualification | Small Qaspa extension and shared operation command | No second auth database, supervisor or mandatory pilot Admin |
| Stratum adaptation and node submission | Existing Rust Bridge | Compatible artifact/config and existing qualification harness | No new pool or wallet custody |
| Payout and backup coverage | Existing Wallet/W owner | Existing receive/backup/recovery flow | No keys in Bridge or installer |
| Pilot visibility | Admin #73 owner | Optional private observation | No public control plane or dependency on Admin completion |
| Public release decision | Existing integration/product owner, P3-08 | Present the receipts and remaining limits | Research is not deployment authorization |

The proposal binds role outputs to a compatibility record in the existing release family. It does not mandate a new manifest schema or a new repository. If current metadata can express the required fields, reuse it; extend it narrowly only where the owning implementation needs to do so.

Keep four kinds of compatibility distinct: consensus/profile, node RPC/Bridge, node RocksDB format, and Services PostgreSQL schema. One version string cannot certify all four.

## 6. Artifact trust and the installation boundary

A closed set of hashes answers whether bytes match a trusted expected set. It does not by itself establish who approved that set. Current #55 provides useful controlled-artifact machinery; public publication still needs an explicit trust policy. [E2]

Proposed minimum for a manually selected first release:

- Authenticate the archive or manifest using a verifier already trusted outside the archive; include installer/helper files in the authenticated set.
- Bind the permitted repository/release authority, exact source, artifact digest, target/features and profile. If using workflow attestations, constrain the actual signer/workflow rather than accepting any signed output.
- Pin the verifier version and explain how the initial trust root was obtained. The archive cannot establish trust in itself by supplying its own executable verifier.
- Preserve the original verification receipt, compatible release notes and data-format limits before any privileged installation or first open of persistent data.
- Keep updates operator-initiated for this minimal proposal. Do not silently follow `latest` or add a resident auto-updater.

GitHub attestations provide one existing provenance option; offline verification is possible when the required verifier, bundle and trusted roots have been obtained beforehand. Offline results cannot reveal later revocation and need a documented freshness boundary. These are options to evaluate under D13, not a claim that Qaspa already publishes such attestations. [E10]

For an offline bundle obtained alongside an artifact, also compare the certificate's repository ID against an independently trusted expected ID. Repository names can change or be reused; the initial trusted setup must supply the expected ID separately. [E10]

| Trust approach | Benefit | Remaining burden | Position |
|---|---|---|---|
| Detached signed manifest with pinned release key | Small manual-download surface; can be verified offline | Key distribution, custody, rotation, revocation and release authorization | Evaluate as a minimal option |
| Build attestation bound to repository, signer workflow and source | Uses existing CI provenance tooling | Builder/workflow trust, initial verifier roots, exact policy, release approval separate from build success | Evaluate alongside the signed-manifest option |
| TUF-based update metadata | Existing mechanisms for version/expiry and update metadata consistency | Roles/key operations, client integration and ongoing metadata publication | Consider if automated updates/mirrors create that need |

TUF does not bootstrap trust in an arbitrary first download or perform Qaspa's database migration. Do not build a partial custom TUF clone. Signed provenance, reproducible builds, independent review and absence of vulnerabilities are different claims; none implies the others. A PQ payment signature does not automatically qualify release signatures or transport as post-quantum. [E10–E11]

### Supported host envelope

The inspected release target is GNU/glibc Linux x86_64; its ELF checks do not establish minimum glibc symbols, shared-library availability or CPU instruction baseline. Qualify an exact initial OS image and expand only with evidence. Record OS/image revision, architecture, CPU baseline, libc/runtime libraries, systemd version, filesystem and required helper runtimes. “Linux x86_64” alone is insufficient. [E2]

Unprivileged preflight can inspect known paths, available disk, target support and configuration. Installation then performs the declared account, directory and service changes. Keep binaries/configuration protected from daemon writes; make only the declared state/log locations writable. Uninstall should leave persistent data available unless a separate explicit removal is requested.

## 7. Persistent operation, update and recovery

### Lifecycle contract

Use one lifecycle owner per daemon. For the proposed native path systemd launches `kaspad` directly; a separate unit launches Bridge. Existing pilot must not spawn, restart or signal those same processes. Service ordering is not chain readiness.

Prefer `Type=exec` when supported to catch executable/account launch failures. It still does not mean that the node has synced. `Type=notify` is appropriate only if the daemon actually implements the notification protocol; do not add it to make a status screen look ready. Bound restart behavior and measure graceful stop before selecting timeouts. [E8]

Qualify directory ownership, actual file-descriptor limits, RocksDB/WAL writes and logs under the selected hardening options. A syntax check or systemd exposure score is a diagnostic. The archive's `sleep infinity` check is historical syntax-only evidence, not a Qaspa runtime result. [E5, E8]

### Upgrade states and refusal behavior

The inspected node has real version transitions, including v5 to v6 storage changes. A newer database can lead to a deletion-approval path in an older binary; `--yes` applies globally. Existing PQ profile mismatch rejection is separate and is not bypassed by that flag. [E6]

| Situation | Proposed operator behavior | Evidence needed |
|---|---|---|
| Verified new binary, same supported DB/profile | Stop cleanly, preserve config, stage atomically, start and check identity/sync | Qualified forward update with data continuity |
| Declared one-way DB migration | Explicit maintenance procedure; stopped-state recovery copy where required; record before/after version | Existing migration tests plus installed-artifact rehearsal |
| Unknown or unsupported DB/profile combination | Refuse unsupported migration, reset or destructive write through node-owned compatibility checks; preserve existing data | Negative compatibility receipt; no destructive transition; metadata inspection is distinct from migration |
| Interrupted download or staging | Keep the previous selected release/data intact | No partial executable/config selected |
| Actual startup, identity or compatibility fault after launch | Stop where necessary, preserve diagnostics/data and evaluate the actual format transition; ordinary IBD remains a progress state | No blind automatic downgrade or restart loop |
| Old binary cannot read the new database | Restore a verified compatible pre-migration state, or explicitly re-sync if that role permits | Recovery procedure proves its stated history/state boundary |

Do not put `--yes`, `KASPAD_NONINTERACTIVE` or reset flags in the permanent service to suppress maintenance questions. If unattended startup cannot proceed safely, fail visibly and diagnose the exact maintenance need. Avoid a new migration framework: reuse node-owned migrations and existing `newer_db_version` tests.

A stopped database copy is the simplest candidate recovery method to qualify. RocksDB checkpoints are consistent at the database API level, but same-filesystem hard links are not independent disk-failure protection. Qaspa also needs all relevant metadata/WAL/data roots covered consistently; invoking a generic checkpoint concept does not establish an exposed, complete Qaspa backup operation. [E12]

### Recovery objectives by role

| State | Can network re-sync reconstruct it? | Proposed claim |
|---|---|---|
| Ordinary pruned node validation data | Potentially, under the qualified profile and available peers | Re-sync is an explicit recovery choice with measured time, not instant rollback |
| Archive/history promised to clients | Not necessarily after the wider network prunes it | Preserve and test the promised history independently |
| Wallet private keys and backup coverage | No | Existing wallet recovery contract; never part of node-only data reset |
| Wallet intent/journal and business metadata | Not fully from chain history | Preserve according to the existing wallet/services contract |
| Services database and cursors | Depends on retained source history and schema | Existing Services recovery, separate from node RocksDB |

Single-node maintenance involves interruption. Rolling work across independently operated nodes may preserve network availability, but cannot promise uninterrupted service for the node being stopped. Do not import a hot-swap runtime requirement into consensus/storage operations without a supported mechanism.

## 8. Status that tells the truth

Use existing observations, with their source and timestamp. Identity and state from a replaceable remote endpoint must remain tied to the same checked backend/session; several unrelated calls do not make an atomic identity proof. A matching self-report is still a trust assumption for a remote node, as D02 already states. [E1, E4]

| Operator question | Source to use | Interpretation |
|---|---|---|
| Is the process running? | systemd/process state | Not evidence of chain readiness |
| Is this the expected chain? | `getServerInfo` chain ID, genesis and payment version against approved config | Network display name/port is insufficient |
| Is sync currently complete? | Explicit `getSyncStatus` | Also excludes transitional IBD in inspected source |
| Are peers connected? | Existing peer/connection observations | Not independent-operator count or proof of inbound reachability |
| Is the observation fresh? | Local request/result time, progress history and errors | Missing/stale stays unknown; no universal block-age threshold invented here |
| How much disk remains? | Actual filesystem free space plus DB/WAL usage | `storage_size_bytes=0` is currently unimplemented |
| Is Bridge usable? | Identity-checked node connection, sync, listener and job/worker observations | Its HTTP health response is only liveness |
| Did mining pay? | Node/consensus reward eligibility, wallet maturity and spend evidence | Accepted shares are not spendable balance |

The primary web page should present the existing node observations and journal/Bridge diagnostics, with the same operations available for console support. Optional Prometheus/host telemetry can consume those observations; no mandatory Grafana stack is needed. A dashboard capability must be mapped to an actually available field—if job freshness is unavailable, mark it unmeasured rather than inventing a metric.

Keep default node RPC private; expose only the intended P2P/Stratum service according to the approved role. Bridge management binds need explicit loopback/private values: current port-only bind parsing may choose all interfaces. Admin #73's CORS/origin guard is useful browser policy, not internet authentication. [E3, E7]

## 9. ASIC compatibility and endpoint trust

### Correct evidence for the configuration path

Stock vendor UI is the primary device surface. Existing ASIC Hub/fleet tools may remain in use where the exact model, firmware and manager version are supported. Hiveon OS custom-miner archives describe another workflow; that source does not demonstrate custom software support on an ASIC. No Qaspa firmware package is proposed. [E9]

The test subject is the tuple **model + relevant hardware revision + firmware + optional manager version + node/Bridge digests + profile**. A vendor name or kHeavyHash label is not a complete qualification.

For the controlled profile the existing guide describes a 70-character payout. Where a worker suffix is used, the complete Stratum username `<payout>.<worker>` includes a separator and the full worker suffix. The existing guide permits omitting the optional suffix; qualify the exact chosen form and never shorten the payout itself. Public HRP/length remains governed by D02/D03; do not hardcode 70 as a universal public limit. Check the effective value received by Bridge, since a UI may merely abbreviate its display. [E7]

Vendor manuals establish multiple pool slots and persistence/reboot behavior. The resulting Qaspa test should cover primary loss, every configured fallback, reboot and fleet-manager reapplication. Unchanged factory/other-network settings must not remain active. When no qualified backup exists, document and test the device's behavior with unused slots instead of fabricating an endpoint. These are proposed tests, not reported hardware results. [E9]

### Bridge is a trust boundary, even in solo mode

The operator of a remote Bridge supplies work and observes payout/worker activity. It can share a template node with other endpoints. Several URLs do not necessarily provide independent template authority or failure domains. A password placeholder is not evidence of authenticated/encrypted transport.

Document who operates the Bridge, how its node identity/configuration was qualified, the intended payout semantics, the transport actually supported by the firmware and any routing/privacy assumptions. Prefer a local/private node connection. If the miner requires a gateway or VPN because its firmware cannot provide the chosen transport, qualify that existing networking component separately; do not claim that adding a Qaspa-branded agent fixes trust.

A dashboard controlled by the same Bridge is not independent proof of payout correctness. Full release qualification traces the node-accepted reward to the intended covered wallet and spend. No light-client proof system or pool accounting is added by this report.

### Everyday onboarding versus reward-path qualification

Keep three distinct outcomes:

1. **Connection working:** intended identity/configuration, complete payout, fresh jobs and accepted shares observed.
2. **Device/release qualified:** the named physical configuration completes node acceptance, reward eligibility, maturity and spending in the qualified environment.
3. **This miner's reward observed:** a personal stochastic outcome, not guaranteed by successful setup.

For explanation only, a stationary Poisson event-count model gives `P(no event) = exp(-lambda)`. With one expected event in the window, about 36.79% of windows still have none; at three expected events, about 4.98% have none. The modeled 95th-percentile wait is approximately 2.996 times the mean interval. These are mathematical calculations, not a Qaspa earnings or DAG reward model. [E14]

A short no-block interval therefore does not itself invalidate a setup with working shares. Equally, shares alone cannot replace the physical reward-path receipt. Reuse [RQ-18](MINING_DECENTRALIZATION_AND_POOLS_2026-12-08.md) for the chain-specific blue/red/mergeset/maturity and pool questions. Solo-first Stage B remains the accepted sequence; solo-only Mainnet is not inferred.

## 10. Capacity, support cost and participation

### Measure a supported profile

Measure node-only, node+Bridge and optional Services separately. Each report needs exact artifact/profile, chain workload and duration, OS/CPU/storage, peers, indexing/history settings and observation method. Sample cold sync, stabilized steady state, catch-up after downtime, restart and maintenance/compaction peaks.

Publish CPU/RSS, file descriptors, disk used/free, temporary disk/WAL requirements, I/O and network traffic. Initial-sync growth cannot be extrapolated linearly into pruned steady-state retention. Do not publish an attractive universal RAM/disk minimum without the workload behind it. [E2, E4, E15]

Proposed disk planning separates existing occupancy from additional operation demand: **measured additional peak + release staging + any same-volume recovery copy + an explicit margin**. Avoid double-counting a peak already included in another measurement. Neither an archive's download size nor the placeholder storage RPC is a capacity estimate.

For a small cohort report per-operator observations, failures and assistance counts. Do not imply a statistically stable p95 from two or three users. Separate active setup time from download/sync/reward waiting; keep unfinished attempts in the denominator.

### Participation and independence

Node operators provide validation, network service and self-verification; they do not automatically receive mining rewards. Testnet communication should explain technical participation and test assets, without promising yield, allocation or listings. [E1]

| Dimension | Record, where voluntarily known | Do not substitute |
|---|---|---|
| Operational ownership | Independently controlled operator | Process or IP count |
| Hosting/network | Provider, region, ASN and actual path coverage | Different hostname alone |
| Mining control | Bridge/template-node authority | ASIC worker labels |
| Hardware | Physical owner and model evidence | Dashboard-reported worker count |
| Bootstrap | Dependencies actually used | Several seeds sharing one backend |
| Release trust | Publication/signing dependencies | Several download mirrors |

These are observations for RQ-18/RQ-19 and existing release decisions, not a registry, identity check or telemetry requirement. Unknown coverage remains unknown.

## 11. Complete web-first estimate

The owner's web-first scope supersedes the earlier CLI-oriented packaging subtotal as the current delivery estimate. It includes real browser controls, config/update/recovery, existing Bridge view integration and installed-browser qualification.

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

The [delivery plan](QASPA_OPERATOR_WEB_FIRST_PLAN_2026-12-11.md) defines the single selected implementation, non-duplication rules and test observations. The older 900–1,900 implementation / 670–1,400 test baseline is already included; do not add it again.

Excluded: building the missing public identity/bootstrap contract, consensus/cryptography changes, graphical/multi-platform wallet delivery or a new pool, hardware acquisition, additional host OS/architectures, desktop operator and remote fleet products. Public inputs and physical/non-author evidence keep their existing owners. Preparation can proceed against controlled fixtures while those inputs progress.

The estimate includes the installed browser/reboot/recovery cases when an existing disposable-VM execution path is available. If one bounded provisioning/access/cleanup adapter still needs preparation, the conditional extra is 100–250 orchestration/config plus 150–300 test lines and 1–3 days; see the [explicit allowance](QASPA_OPERATOR_WEB_FIRST_PLAN_2026-12-11.md#5-scope-and-estimate). Do not double-count the existing E2E work or include a general VM platform.

## 12. Decisions still requiring evidence

| Question | Current recommendation / hypothesis | What resolves it | What would change the plan |
|---|---|---|---|
| Initial web/runtime path | Stock Cockpit + Qaspa page on one Linux/systemd target | Bounded installed fit, followed by real browser install/reboot/update/recovery | Native Admin extension or a container route proves better fit without duplicating control paths |
| Shared operations | Reuse existing RPC/client and release logic through one structured executable | Same behavior from web and console, including web-unavailable recovery | Existing command surface already provides some required operations |
| Public artifact authenticity | Select existing signed-manifest or policy-bound attestation tooling under D13 | Verified first-download and offline/failure behavior; named release owner | Existing release trust mechanism already meets the contract |
| Safe node downgrade | Unsupported unless exact DB compatibility or tested restore exists | Before/after DB versions and refusal/recovery receipts | Node owner supplies a qualified reversible format path |
| Hardware/firmware support | No new support claim from this report | Complete tuple-specific configuration and physical reward evidence | Measured incompatibility narrows the supported tuple |
| Node-only sizing | Unknown until workload measurements | Resource experiment and operator observations | Measured target fails chosen capacity/support budget |
| Public identity/bootstrap | Consume C/N result | Existing P0-03/G1 qualification | Owner changes the normative contract; research does not decide it |
| Pool support at Mainnet | Existing RQ-18 / D17 question | Native reward/economic evidence and owner decision | Not decided by operator installer convenience |

The source research now identifies concrete engineering uncertainties instead of treating another round of generic tool comparisons as completion. The next useful work is the bounded evidence above, with results tied to the exact candidate.

## References

The [evidence companion](QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md) provides immutable source links, evidence type, supported claim, limits and next measurement for each citation below.

[E1–E15]: QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md
[E1–E3]: QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md#e1-source-snapshot-and-authority
[E1]: QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md#e1-source-snapshot-and-authority
[E2]: QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md#e2-controlled-release-bundle
[E3]: QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md#e3-admin-candidate-correction
[E4]: QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md#e4-rpc-status-and-resource-semantics
[E5]: QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md#e5-node-profile-and-lifecycle
[E6]: QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md#e6-database-upgrade-and-rollback
[E7]: QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md#e7-bridge-and-payout-boundary
[E8]: QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md#e8-native-and-container-operation
[E9]: QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md#e9-device-and-fleet-manager-evidence
[E10]: QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md#e10-release-provenance-options
[E10–E11]: QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md#e10-release-provenance-options
[E11]: QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md#e11-update-metadata-and-initial-trust
[E12]: QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md#e12-storage-recovery
[E13]: QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md#e13-nat-and-independent-operation
[E14]: QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md#e14-solo-event-count-model
[E15]: QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md#e15-resource-and-history-evidence
[E1, E4]: QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md#e4-rpc-status-and-resource-semantics
[E3, E7]: QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md#e3-admin-candidate-correction
[E5, E8]: QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md#e5-node-profile-and-lifecycle
[E2, E4, E15]: QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md#e15-resource-and-history-evidence

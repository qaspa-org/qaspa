# Qaspa operator onboarding: evidence and experiment plan

**Updated:** 11 December 2026. **Companion to:** [current decision report](QASPA_OPERATOR_ONBOARDING_STACK_2026-12-10.md).
**Evidence boundary:** source inspection, primary documentation review, existing executed receipt verification and elementary model calculations. This research does not execute a new Qaspa/Cockpit installation, physical-device or public-network test. The owner's web-first direction is specified in the [delivery plan](QASPA_OPERATOR_WEB_FIRST_PLAN_2026-12-11.md).

E-labels below are local citation labels, not new research questions, D-items, work packages or release gates. Proposed experiments map to the existing plans. Normative product/protocol documents remain authoritative.

## E1 Source snapshot and authority

**Type:** immutable project source plus dated GitHub state observation.

| Source | Revision / source link | Narrow use |
|---|---|---|
| Initial consolidated master snapshot | [`24ea601e`](https://github.com/qaspa-org/qaspa/tree/24ea601edfbb8ffe67015f600ad6d09850d8ca1e) | Node/RPC/Bridge implementation and current normative context |
| Research before consolidation | [`a6458a40` report](https://github.com/qaspa-org/qaspa/blob/a6458a40ae984059d3d87cae536b9e9b80cf6e33/docs/product/research/QASPA_OPERATOR_ONBOARDING_STACK_2026-12-10.md) | Preserved historical observations; not present-tense authority |
| Services candidate | [`7161a5bf` release source](https://github.com/qaspa-org/qaspa/tree/7161a5bf74d863b4aaea858edcbf3150c4cc5916/services/release-bundle) | Controlled packaging/recovery machinery |
| Admin candidate | [`942bcc17` controller](https://github.com/qaspa-org/qaspa/tree/942bcc1719a673ab041b2ca564d1a139885c9a5f/testnet/controller) | Actual watch-only and pilot-mode behavior |

These are different revisions/workstreams. Their source capabilities are not an integrated runtime receipt.

The [Decision Register at inspected master](https://github.com/qaspa-org/qaspa/blob/24ea601edfbb8ffe67015f600ad6d09850d8ca1e/docs/product/DECISION_REGISTER.md) places network identity under D02, public address encoding under D03, release profile/hardware under D13, mining policy under D17 and measured capacity under D18. D02 explicitly distinguishes identity matching from trusting a remote endpoint's state. D08–D10 keep key/backup and wallet recovery ownership separate.

[Phase 3 at the same revision](https://github.com/qaspa-org/qaspa/blob/24ea601edfbb8ffe67015f600ad6d09850d8ca1e/docs/product/phases/PHASE_3_SERVICES_RELEASE.md) permits P3-06 preparation against the existing candidate before physical/public release qualification. P3-07 owns operational rehearsal; P3-08 owns public release. [Launch readiness](https://github.com/qaspa-org/qaspa/blob/24ea601edfbb8ffe67015f600ad6d09850d8ca1e/docs/product/LAUNCH_READINESS_CHECKLIST.md) retains public identity, independent operators, applicable physical ASIC evidence and a non-author runbook.

**Original observed PR state:** #55 and #73 were open/Draft; #55 had 21 resolved inline threads and some in-progress runs. Follow-up receipts on the same source are recorded in E17 and supersede that transient status for the listed checks. Both candidates remain distinct from a shipped operator release. Recheck moving state before acting.

**Next evidence:** consume the exact approved implementation handoff and its receipts; do not reopen stale findings from the archive or infer that a source file proves public qualification.

## E2 Controlled release bundle

**Type:** direct source inspection at Services #55 `7161a5bf74d863b4aaea858edcbf3150c4cc5916`.

Sources:

- [`release.py`](https://github.com/qaspa-org/qaspa/blob/7161a5bf74d863b4aaea858edcbf3150c4cc5916/services/release-bundle/release.py), especially constants/limitations at 28–85, schema derivation, and platform validation.
- [`README.md`](https://github.com/qaspa-org/qaspa/blob/7161a5bf74d863b4aaea858edcbf3150c4cc5916/services/release-bundle/README.md).
- [`RUNBOOK.md`](https://github.com/qaspa-org/qaspa/blob/7161a5bf74d863b4aaea858edcbf3150c4cc5916/services/release-bundle/RUNBOOK.md).
- [Bundle workflow](https://github.com/qaspa-org/qaspa/blob/7161a5bf74d863b4aaea858edcbf3150c4cc5916/.github/workflows/services-release-bundle.yml).

**Supported observations:** this is a real tracked build/describe/verify/compare path with a closed artifact set, source/toolchain/profile metadata and existing runbook tests. It produces a full controlled Services/demo bundle. `RELEASE_CLASS` is `development`; target is `x86_64-unknown-linux-gnu`; supported Cargo features are constrained. The build jobs use Ubuntu 24.04. The release limitations do not claim universal byte-for-byte rebuild equivalence. The runbook records non-author human execution as NOT RUN.

**Critical distinction:** `db_schema` comes from Services SQL migration and reader/writer constants. It is not the node's RocksDB compatibility contract. An ELF architecture/declared-platform check is not evidence for minimum glibc symbols, CPU features or every runtime library on a fresh distribution.

**Inference:** reuse integrity, provenance, comparison and literal-runbook patterns inside the existing workflow; do not reuse the whole application dependency set for a node role. Define the smallest role output only after inspecting actual dependencies and build targets. The existing seal is a controlled integrity anchor; public approval/signing-root distribution remains separate.

**Next evidence:** select an initial OS/ABI target, inspect the resulting binary dependencies and launch the role artifact on the clean declared target. Record verification before executing artifact-carried helpers. Extend existing runbook tests rather than adding a parallel installer test system.

## E3 Admin candidate correction

**Type:** direct source inspection at #73 `942bcc1719a673ab041b2ca564d1a139885c9a5f`.

| Source | Observation |
|---|---|
| [`config.rs`](https://github.com/qaspa-org/qaspa/blob/942bcc1719a673ab041b2ca564d1a139885c9a5f/testnet/controller/src/config.rs) | Local bind, `ALLOW_MUTATIONS=false`; mutations additionally require Docker source; empty default CORS list |
| [`main.rs`](https://github.com/qaspa-org/qaspa/blob/942bcc1719a673ab041b2ca564d1a139885c9a5f/testnet/controller/src/main.rs), 34–54, 71–73 | Pilot source uses detached Docker manager without container/network lifecycle; database is still initialized |
| [`api/routes.rs`](https://github.com/qaspa-org/qaspa/blob/942bcc1719a673ab041b2ca564d1a139885c9a5f/testnet/controller/src/api/routes.rs), 74–157 | Watch-only method guard, explicit browser-origin/CORS policy |

The old report's broad description belongs to an earlier baseline. The current candidate has meaningful improvements. An origin guard is still not public-user authentication, and the pilot UI retains a separate application/dependency scope.

**Inference:** keep Admin private/optional, accurately describe mode and source revision, and remove it from the minimal node package's technical dependencies. No changes to #73 are proposed here.

**Next evidence:** its owner qualifies its actual private pilot use and deployment mode. Node-only packaging can be studied independently.

## E4 RPC status and resource semantics

**Type:** direct source inspection at master `24ea601edfbb8ffe67015f600ad6d09850d8ca1e`.

Sources: [RPC service](https://github.com/qaspa-org/qaspa/blob/24ea601edfbb8ffe67015f600ad6d09850d8ca1e/rpc/service/src/service.rs), [gRPC contract](https://github.com/qaspa-org/qaspa/blob/24ea601edfbb8ffe67015f600ad6d09850d8ca1e/rpc/grpc/core/proto/rpc.proto), [CLI metrics module](https://github.com/qaspa-org/qaspa/blob/24ea601edfbb8ffe67015f600ad6d09850d8ca1e/cli/src/modules/metrics.rs).

| Exact observation | Implication |
|---|---|
| `service.rs` 1450 sets `storage_size_bytes: 0` | This field is not a disk-use measurement |
| `getServerInfo` at 1487–1552 exposes PQ chain ID, genesis, payment version and an `is_synced` computed from recent/connected sink | Reuse identity fields; do not treat this flag as the complete readiness contract |
| `getSyncStatus` at 1624–1634 additionally excludes transitional IBD | Use explicit sync-status observation when reporting the current sync state |
| `getMetrics` includes RSS, CPU, file descriptors, I/O, transport counters and active peers | Existing telemetry is useful without a new metrics platform |
| `cli/src/modules/metrics.rs` 82–105 has an empty `open` branch and hides help outside NW | This module alone is not proof of a working headless operator-status command |

**Inference:** a read-only adapter should bind observations to the checked backend, timestamp them, and distinguish unavailable from false/zero. Collect filesystem free/used capacity, covering external WAL paths, separately. The follow-up in E17 confirms existing RPC command coverage; the remaining question is a suitable noninteractive structured operation interface.

**Next evidence:** an actual noninteractive command/output walkthrough, plus the status truth table below. These source differences are not a new RPC protocol requirement.

## E5 Node profile and lifecycle

**Type:** direct node source plus existing controlled harness.

Sources: [`kaspad/src/args.rs`](https://github.com/qaspa-org/qaspa/blob/24ea601edfbb8ffe67015f600ad6d09850d8ca1e/kaspad/src/args.rs), [`daemon.rs`](https://github.com/qaspa-org/qaspa/blob/24ea601edfbb8ffe67015f600ad6d09850d8ca1e/kaspad/src/daemon.rs), [`main.rs`](https://github.com/qaspa-org/qaspa/blob/24ea601edfbb8ffe67015f600ad6d09850d8ca1e/kaspad/src/main.rs), [pilot README](https://github.com/qaspa-org/qaspa/blob/24ea601edfbb8ffe67015f600ad6d09850d8ca1e/testnet/pilot/README.md).

The node has explicit app/log locations and network-scoped persistence; optional UTXO indexing changes the storage role. Listener choices and file-descriptor constraints must be taken from the exact binary/profile, not copied from an interactive shell. The controlled `--pq-devnet` enforces local qualification restrictions. Pilot is a closed multi-node/software-miner lifecycle harness with its own process ownership.

**Inference:** use direct systemd ownership for the proposed public single-node path; reuse pilot checks as fixtures or pure observations only where appropriate. Do not allow both managers to supervise one daemon. Qualify actual limits and state/log/WAL paths on the selected target.

**Historical evidence limit:** earlier work reported a temporary systemd unit verified with `/usr/bin/sleep infinity` and an offline exposure score. This pass did not reproduce that work. It remains syntax/diagnostic history, not an installation or actual-node security/runtime result.

**Next evidence:** execute kaspad with real storage under the unit on an approved disposable target; observe stop, reboot, permissions, resource limits and recovery.

## E6 Database upgrade and rollback

**Type:** direct source and existing regression-test inspection, not test execution in this pass.

Sources:

- [`kaspad/src/daemon.rs`](https://github.com/qaspa-org/qaspa/blob/24ea601edfbb8ffe67015f600ad6d09850d8ca1e/kaspad/src/daemon.rs), startup approval and migration paths, including 494–553.
- [`kaspad/src/args.rs`](https://github.com/qaspa-org/qaspa/blob/24ea601edfbb8ffe67015f600ad6d09850d8ca1e/kaspad/src/args.rs), `--yes` / `KASPAD_NONINTERACTIVE` at 433.
- [Consensus factory](https://github.com/qaspa-org/qaspa/blob/24ea601edfbb8ffe67015f600ad6d09850d8ca1e/consensus/src/consensus/factory.rs), `LATEST_DB_VERSION`.
- [Actual-daemon DB regressions](https://github.com/qaspa-org/qaspa/blob/24ea601edfbb8ffe67015f600ad6d09850d8ca1e/kaspad/tests/newer_db_version.rs).

Current DB version is 6. Startup includes persistent v5-to-v6 relation-store migration; a newer unsupported database invokes deletion approval rather than backwards migration. Blanket yes also applies to other interactive maintenance decisions. PQ profile mismatch rejection remains a separate fail-closed check, including with reset/yes flags; do not imply that this report found an identity bypass.

Existing tests include refusal/data preservation and v5 migration/reopen. These are the natural regression foundation for later installed-bundle work.

**Inference:** do not leave blanket approval in a permanent service. Qualify the exact executable/profile/DB transition before allowing a persistent transition. Node-owned reads/metadata inspection are distinct from migration; safe refusal does not require a byte-identical, never-opened RocksDB directory. A prior binary can be retained while still being unusable on migrated data. Preserve a compatible recovery point or document explicit re-sync limits.

**Next evidence:** inspect and rehearse the allowed update matrix using disposable data; record format before/after and verified data continuity. No reverse-migration capability is assumed.

## E7 Bridge and payout boundary

**Type:** direct source at inspected master.

Sources: [Bridge guide](https://github.com/qaspa-org/qaspa/blob/24ea601edfbb8ffe67015f600ad6d09850d8ca1e/bridge/docs/README.md), [`kaspaapi.rs`](https://github.com/qaspa-org/qaspa/blob/24ea601edfbb8ffe67015f600ad6d09850d8ca1e/bridge/src/kaspaapi.rs), [`main.rs`](https://github.com/qaspa-org/qaspa/blob/24ea601edfbb8ffe67015f600ad6d09850d8ca1e/bridge/src/main.rs), [`health_check.rs`](https://github.com/qaspa-org/qaspa/blob/24ea601edfbb8ffe67015f600ad6d09850d8ca1e/bridge/src/health_check.rs), [`net_utils.rs`](https://github.com/qaspa-org/qaspa/blob/24ea601edfbb8ffe67015f600ad6d09850d8ca1e/bridge/src/net_utils.rs), [`default_client.rs`](https://github.com/qaspa-org/qaspa/blob/24ea601edfbb8ffe67015f600ad6d09850d8ca1e/bridge/src/default_client.rs), [profile-binding tests](https://github.com/qaspa-org/qaspa/blob/24ea601edfbb8ffe67015f600ad6d09850d8ca1e/bridge/tests/profile_binding.rs).

Supported observations:

- PQ node identity requires configured expected identity; Bridge verifies it and uses explicit sync status before normal work service.
- The optional HTTP health listener is started earlier and replies independently of application readiness.
- The bind helper turns a port-only management address into an all-interface IPv4 bind. Default operator templates need an explicit intended management address.
- Authorization splits the username at dots; the first segment is the complete payout, the second is worker. In the PQ path malformed/legacy payout is rejected before authorization/work changes.
- The controlled guide describes the complete 70-character payout and allows an optional worker suffix; if space is insufficient the suffix can be omitted, never the address shortened.
- Existing guide/test harness distinguishes software qualification from a named physical-device reward/maturity/spend receipt.

**Limits:** these observations do not qualify a public profile, a firmware UI, a remote Bridge's honesty or every diagnostic field claimed by a dashboard. A truncated payout is a demonstrated rejection/availability problem; silent payout redirection is not established by this audit.

**Next evidence:** map the actual fields needed by the status/card to the exact Bridge output, qualify the device tuple and preserve the selected profile's physical receipt.

## E8 Native and container operation

**Type:** primary vendor documentation, read 11 December 2026.

[systemd.service](https://www.freedesktop.org/software/systemd/man/latest/systemd.service.html) distinguishes successful executable launch from application readiness; `Type=exec` and `Type=notify` have different contracts. [systemd.exec](https://www.freedesktop.org/software/systemd/man/latest/systemd.exec.html) documents managed directories, permissions and sandbox controls whose availability depends on the deployed version.

[Docker production Compose guidance](https://docs.docker.com/compose/how-tos/production/) explicitly covers single-server production and production-specific configuration. [Docker firewall documentation](https://docs.docker.com/engine/network/packet-filtering-firewalls/) explains that published container traffic can bypass the host `ufw` path an operator expects.

**Inference:** choose one qualified first route for support economy; measure the alternative when demanded. Do not extrapolate from the current Qaspa development Compose or from generic runtime features to a reliability claim. A container candidate needs effective exposure, storage and stop/recovery checks under its actual network mode.

**Next evidence:** controlled comparison with the same artifact/profile, workload, persistence and support observations. No public scanning or exposure experiment is part of this research.

## E9 Device and fleet-manager evidence

**Type:** primary vendor descriptions, not Qaspa compatibility evidence; read 11 December 2026.

- [IceRiver KS5L operation manual](https://file1.iceriver.io/manuals/KS5L%20Operation%20Manual-EN.pdf#page=10), mining settings section: URL/Wallet-Worker, save/reboot, three pool slots with fallback behavior, and replacement of factory test settings.
- [Hiveon Custom Miner](https://hiveon.com/knowledge-base/ASIC-Hub/start_custom_miner/): OS software-miner package workflow, including `/hive/custom` and a Phoenix Miner example.
- [Hiveon ASIC Hub](https://hiveon.com/asichub/): a separate manager with model-specific support; not a Qaspa qualification.

**Inference:** use stock UI first, and test manager reapplication and all effective fallback settings. Vendor manuals do not specify a Qaspa maximum username length or demonstrate PQ payout acceptance. Record the exact manager/device versions rather than relying on a broad support page.

**Next evidence:** tuple-specific complete-field/persistence/failover observations and the existing physical reward path. No custom-miner archive or firmware integration follows from the cited software-miner article.

## E10 Release provenance options

**Type:** primary tooling documentation, read 11 December 2026.

[GitHub artifact attestations](https://docs.github.com/en/actions/concepts/security/artifact-attestations) describes provenance claims. The [verification CLI](https://cli.github.com/manual/gh_attestation_verify) supports policy constraints for repository, signer workflow and source digest; the actual signer may be a reusable workflow. [Offline verification](https://docs.github.com/en/actions/how-tos/secure-your-work/use-artifact-attestations/verify-attestations-offline) requires imported tooling, bundle and trust roots, and has freshness/revocation limitations.

With externally supplied bundles, `--repo` checks the names recorded at signing. It cannot establish whether those names later changed hands. GitHub therefore documents comparing the certificate's stable repository ID against an expected ID obtained independently.

**Inference:** evaluate existing tooling under D13; verify policy, not merely signature presence. Build provenance does not establish product approval, reproducibility or absence of defects. A verifier/expected root obtained solely from the unverified archive is circular trust.

**Next evidence:** one selected verification path from a clean operator environment, including offline behavior where promised, known wrong-source/digest refusal and the independently trusted bootstrap procedure. This report does not claim Qaspa already publishes attestations.

## E11 Update metadata and initial trust

**Type:** primary specification; [TUF 1.0.37](https://theupdateframework.github.io/specification/latest/), dated 8 October 2026, read 11 December.

TUF specifies versioned/expiring update metadata and checks against rollback, freeze and inconsistent metadata. Its stated non-goals include bootstrapping arbitrary first-download trust and performing the application's file update.

**Inference:** manual pinned releases can start with a smaller declared verification policy. If automated updates create a need for these mechanisms, evaluate an existing implementation rather than inventing a partial protocol. Qaspa's DB migration, release approval and key-operational policy remain separate.

**Next evidence:** decide whether updates are manual or automatic and what failure/rotation/freshness behavior the owner actually needs. This is not authorization to add TUF infrastructure.

## E12 Storage recovery

**Type:** RocksDB primary project documentation, read 11 December 2026.

[RocksDB Checkpoints](https://github.com/meta/rocksdb/wiki/Checkpoints) describes a consistent database checkpoint, with SST hard links on the same filesystem and copies otherwise. [BackupEngine documentation](https://github.com/facebook/rocksdb/wiki/How-to-backup-RocksDB/75cec9f123b3c4bf63a65dd76aa0556ae65cd71f) describes its backup/restore format and integrity checks.

**Inference:** neither document proves Qaspa exposes a complete online backup operation across every metadata/WAL/data root. Prefer a qualified stopped-state copy initially. A same-volume hard-linked checkpoint does not protect against loss of that volume. Wallet recovery and archival-history promises need their own evidence.

**Next evidence:** enumerate all persistent roots, define the consistent capture procedure, restore on a second disposable host, and verify identity plus the exact promised state/history. Do not equate successful copy with successful recovery.

## E13 NAT and independent operation

**Type:** primary network specification plus comparative ecosystem documentation.

[RFC 6598](https://datatracker.ietf.org/doc/html/rfc6598), April 2012, establishes shared carrier address space that is not globally routable. [Kaspa PNN documentation](https://kaspa.aspectron.org/rpc/pnn.html) describes contributor-operated RPC nodes and a shared resolver, primarily for development/testing; [kHOST documentation](https://kaspa.aspectron.org/rpc/khost.html) describes its deployment-automation role. Pages read 11 December 2026.

**Inference:** a listener, private/shared address or RPC resolver is not proof of public P2P reachability. Validation, inbound serving, RPC service and seed service are separate claims. kHOST supplies an operational UX comparison, not Qaspa identity/configuration support.

**Next evidence:** qualify the exact Qaspa outbound/inbound behavior on approved profiles and authorized test hosts, separately for each address family. Record independently controlled operators and known failure domains with voluntary coverage; no central registration or router modification is implied.

## E14 Solo event-count model

**Type:** mathematical illustration, not chain simulation or hardware measurement.

[NIST Poisson distribution](https://www.itl.nist.gov/div898/handbook/eda/section3/eda366j.htm), read 11 December 2026, gives the event-count model. For stationary independent events with expected count `lambda` in a fixed window:

- `P(N = 0) = exp(-lambda)`.
- `P(N >= 1) = 1 - exp(-lambda)`.
- For constant mean interval `tau`, `t95 = -ln(0.05) * tau`.

Calculated with JavaScript `Math.exp` / `Math.log` in this research pass:

| Expected events in window | At least one | None |
|---:|---:|---:|
| 0.1 | 9.5163% | 90.4837% |
| 1 | 63.2121% | 36.7879% |
| 3 | 95.0213% | 4.9787% |
| 4.605170186 | 99.0000% | 1.0000% |

`-ln(0.05) = 2.995732274`. These values can be reproduced directly from the formulas; no empirical Qaspa hashpower or block-rate input was used.

**Limit:** no justified mapping is supplied here from vendor hashrate, share counts, raw DAG block counts or DAA increments to reward-eligible events. The model omits changing difficulty, template delay, blue/red/mergeset rules, reorganization and maturity. It cannot forecast spendable rewards or resolve the Mainnet pool decision.

**Inference:** use a limited “working shares, personal reward not yet observed” onboarding state. Retain physical reward/maturity/spend evidence for the qualified release/device tuple. Chain-specific work belongs to the existing [RQ-18 dossier](MINING_DECENTRALIZATION_AND_POOLS_2026-12-08.md).

## E15 Resource and history evidence

**Type:** existing Qaspa qualification and normative capacity requirements.

[STATUS at inspected master](https://github.com/qaspa-org/qaspa/blob/24ea601edfbb8ffe67015f600ad6d09850d8ca1e/docs/product/STATUS.md) records controlled full-depth recovery and source-specific combined receipts. These are valuable implementation evidence, but do not measure a fresh public node distribution, support burden or universal hardware minimum. [D18 in the Decision Register](https://github.com/qaspa-org/qaspa/blob/24ea601edfbb8ffe67015f600ad6d09850d8ca1e/docs/product/DECISION_REGISTER.md) and [Phase 3](https://github.com/qaspa-org/qaspa/blob/24ea601edfbb8ffe67015f600ad6d09850d8ca1e/docs/product/phases/PHASE_3_SERVICES_RELEASE.md) require declared workload/capacity and history boundaries.

**Inference:** preserve existing receipts and add only the missing installed-artifact observations. Do not rerun deep consensus qualification merely because research prose changed. Do not infer archival recovery from pruned-node sync or use initial-sync disk growth as steady-state retention.

**Next evidence:** the bounded resource and non-author experiments below, on the actual chosen role/profile.

## E16 External project reuse and reference boundaries

**Type:** primary project source, inspected 11 December 2026. The owner requested reusable-project references for implementers; a link does not change licensing or prove Qaspa compatibility.

| Project | Inspected source | Supported observation |
|---|---|---|
| Kaspa NG | [LICENSE at 58d65f21](https://github.com/aspectron/kaspa-ng/blob/58d65f21af939402b36882bde7ab0d4c6ddee212/LICENSE) | Proprietary text explicitly restricts use/adaptation for cryptocurrency networks other than Kaspa |
| KDX | [README at c9bf9166](https://github.com/aspectron/kdx/blob/c9bf9166a912373c68123466402074dcf0bce739/README.md) | Declared deprecated and no longer compatible; a general project reuse grant is not established by this study |
| kHOST | [Cargo.toml at 265eab7b](https://github.com/aspectron/khost/blob/265eab7bab585cc1efac3111e90f97da637046f3/Cargo.toml), [README](https://github.com/aspectron/khost/blob/265eab7bab585cc1efac3111e90f97da637046f3/README.md) | Manifest declares MIT OR Apache-2.0; deployment has its own source/config/runtime assumptions |

**Use:** NG and KDX can inform independently designed operator outcomes through public documentation and observable behavior. Do not copy/translate/port restricted NG code or assets, or assume that a reference/rename authorizes it. Evaluate narrow kHOST reuse at the selected file/dependency level with attribution. Keep research links in documentation, without upstream contact or notifying issue/PR conversation references.

**Next evidence:** a reused-file/source/license inventory for the chosen implementation. The research is not a blanket legal audit of Qaspa's inherited dependency tree.

## E17 Current reuse and qualification

**Type:** follow-up source inspection and reading of existing execution logs, not new runtime execution by this research.

The earlier follow-up inspected master `7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7`; its delta from E1 corrected getBlockViewTags DAA plus a regression. The targeted execution-plan review later on 11 December inspected master `4c9a5ce6741c3060d83246c9e77dc538d8ddfe7f` and Services `21c62b54ca46c5a7c5031f6c94f83106a2796040`; Admin remains `942bcc17`. The post-merge operator-semantic review inspected master `d7e2c6cc496a180d6a3d4a5af6ba4cc6ebabb396`. Earlier rows below retain their exact evidence source; they are not new-head passes.

| Reuse surface | Exact source / receipt | Finding and limit |
|---|---|---|
| CLI node operations | [rpc.rs](https://github.com/qaspa-org/qaspa/blob/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/cli/src/modules/rpc.rs) | GetServerInfo/GetSyncStatus/GetMetrics/peer calls exist; pretty Debug output is not a machine-output contract |
| Bridge UI | [index.html](https://github.com/qaspa-org/qaspa/blob/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/bridge/static/index.html), [dashboard.js](https://github.com/qaspa-org/qaspa/blob/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/bridge/static/js/dashboard.js) | Reuse workers/shares/filter/copy/CSV; current branding, external assets and Online-after-HTTP-success need targeted adaptation |
| Admin lifecycle/logs | [nodes.rs](https://github.com/qaspa-org/qaspa/blob/942bcc1719a673ab041b2ca564d1a139885c9a5f/testnet/controller/src/api/handlers/nodes.rs), [logs.rs](https://github.com/qaspa-org/qaspa/blob/942bcc1719a673ab041b2ca564d1a139885c9a5f/testnet/controller/src/api/ws/logs.rs) | Native lifecycle is absent; handlers use Docker and pilot logs return a console notice |
| Admin persistence/monitoring | [main.rs](https://github.com/qaspa-org/qaspa/blob/942bcc1719a673ab041b2ca564d1a139885c9a5f/testnet/controller/src/main.rs), [aggregator.rs](https://github.com/qaspa-org/qaspa/blob/942bcc1719a673ab041b2ca564d1a139885c9a5f/testnet/controller/src/monitoring/aggregator.rs) | Writer is optional in aggregator, but startup initializes PostgreSQL. Software miner /stats and Bridge /api/stats are different DTOs |
| Integrated #55 | [job 150123638716](https://github.com/qaspa-org/qaspa/actions/runs/48824981853/job/150123638716) | Exact 7161a5bf: 47 steps; 85 tests passed, no skipped/failed; browser 10/10 |
| Bundle comparison | [job 150151717099](https://github.com/qaspa-org/qaspa/actions/runs/48824981730/job/150151717099) | 205/205 identical for the two qualified build environments |
| Installed bundle | [job 150151619609](https://github.com/qaspa-org/qaspa/actions/runs/48824981730/job/150151619609) | Verified 7161a5bf controlled profile; REHEARSAL PASS |
| Closed pilot | [job 150151623619](https://github.com/qaspa-org/qaspa/actions/runs/48824981730/job/150151623619) | Same source/profile; PILOT REHEARSAL PASS |
| Current Admin browser | [author receipt on 942bcc17](https://github.com/qaspa-org/qaspa/pull/73#issuecomment-7626468946) | Actual controller-loss/reconnect UI on arm64/OrbStack; Services source build, not sealed bundle or physical ASIC |

**Inference:** reuse the implementation and the exact qualified portions. Do not estimate the entire release/Bridge/client from zero. Also do not label these results the future installed native web product: fresh host/systemd, new package, operation interruption, chosen physical ASIC and non-author use still need their stated observations.

### Targeted execution constraints from the later source review

| Observed source | Concrete finding and bounded consequence |
|---|---|
| [Bridge main](https://github.com/qaspa-org/qaspa/blob/4c9a5ce6741c3060d83246c9e77dc538d8ddfe7f/bridge/src/main.rs) | Missing node-mode selects Inprocess; missing config can select defaults. Operator packaging must explicitly select external mode and reject missing/invalid role config before launch |
| [Bridge prom/assets/config](https://github.com/qaspa-org/qaspa/blob/4c9a5ce6741c3060d83246c9e77dc538d8ddfe7f/bridge/src/prom.rs) | Assets are embedded; a separate config POST can be enabled with RKSTRATUM_ALLOW_CONFIG_WRITE and has its own writer. Reuse one assets source; leave this writer disabled in the single-helper operator path |
| [Bridge initialization](https://github.com/qaspa-org/qaspa/blob/d7e2c6cc496a180d6a3d4a5af6ba4cc6ebabb396/bridge/src/main.rs), [CLI overrides](https://github.com/qaspa-org/qaspa/blob/d7e2c6cc496a180d6a3d4a5af6ba4cc6ebabb396/bridge/src/cli.rs), [config endpoint](https://github.com/qaspa-org/qaspa/blob/d7e2c6cc496a180d6a3d4a5af6ba4cc6ebabb396/bridge/src/prom.rs) | YAML is loaded before CLI overrides; startup values construct the running components. Config write itself reports restart required. GET /api/config rereads a subset of disk config/first instance, not full effective settings. External-mode --testnet does not choose the remote chain. Keep one source per editable field, validate endpoint/expected identity, and show saved versus running; no new hot reload or precedence engine |
| [Bridge client authorization](https://github.com/qaspa-org/qaspa/blob/d7e2c6cc496a180d6a3d4a5af6ba4cc6ebabb396/bridge/src/default_client.rs), [config types](https://github.com/qaspa-org/qaspa/blob/d7e2c6cc496a180d6a3d4a5af6ba4cc6ebabb396/bridge/src/app_config.rs) | External payout and optional worker are parsed from the client's mining.authorize username and retained per client; no global payout field exists. Internal CPU address flags do not override ASIC destinations. The setup card is applied in the vendor UI; observe canonical authorization instead of inventing host payout control |
| [Bridge statistics/status DTO](https://github.com/qaspa-org/qaspa/blob/d7e2c6cc496a180d6a3d4a5af6ba4cc6ebabb396/bridge/src/prom.rs) | activeWorkers reflects recent activity, optionally including internal CPU, not physical-device/connection count: online up to 60 seconds, idle up to 300, then omitted. Worker hashrate is a difficulty/time estimate in GH/s. networkHashrate is H/s and can fall back to summed worker estimates; do not label an indistinguishable fallback verified network data. Share/block totals are runtime counters, may include CPU and do not prove spendable rewards or restart-persistent history. HTTP /api/status supplies endpoint/version/instance-count/web-bind, not full node identity/sync; use the planned RPC observation path |
| [systemctl lifecycle](https://www.freedesktop.org/software/systemd/man/latest/systemctl.html) | Current active state and enablement differ; restart can start an inactive unit. Operator apply/update must preserve deliberately stopped state and show boot policy separately. This is a lifecycle semantic constraint, not a new desired-state manager; no new runtime test was executed by this review |
| [Controlled Bridge recipe](https://github.com/qaspa-org/qaspa/blob/4c9a5ce6741c3060d83246c9e77dc538d8ddfe7f/bridge/docs/README.md) | Stratum waits for sync before the internal miner can start. A fresh isolated tip needs the existing bounded bootstrap procedure; device reachability, full payout and software/device evidence boundary remain explicit |
| [Payment codec](https://github.com/qaspa-org/qaspa/blob/4c9a5ce6741c3060d83246c9e77dc538d8ddfe7f/crypto/addresses/src/payment.rs) and [PQ contract](../../protocol/PQ_PAYMENT_V1.md) | Compact address validates HRP/version/checksum/canonical payload, not Chain ID/genesis, key possession or backup coverage. Compare canonical destinations and independently verify expected node identity; external Bridge retains its operator-trust limit |
| [Services release.py](https://github.com/qaspa-org/qaspa/blob/21c62b54ca46c5a7c5031f6c94f83106a2796040/services/release-bundle/release.py) and [PILOT.md](https://github.com/qaspa-org/qaspa/blob/21c62b54ca46c5a7c5031f6c94f83106a2796040/services/release-bundle/PILOT.md) | Full bundle includes stratum-bridge; the new pilot node-bin step names kaspad/miner-agent/kaspa-cli. Neither is automatically the future node-only/operator role payload |
| [Installed 7161a5bf receipt](https://github.com/qaspa-org/qaspa/pull/55#issuecomment-7628769221) | Explorer and distinct-bundle update were exercised on native arm64 with x86_64 Rosetta binaries and an unpublished B; it found lost pilot ownership after bundle rename. Preserve this evidence and its platform/reproducibility limits |
| [21c62b54 follow-up](https://github.com/qaspa-org/qaspa/pull/55#issuecomment-7631982349) | Versioned node-bin is now the candidate fix. Follow-up reports 75/75 release tests with three new cases, while identifying update serialization and safe cleanup observations; it is explicitly not native real-Qaspa A→B qualification |
| [Mining execution](../execution/MINING_NETWORK.md) | Physical ASIC is owner-deferred/nonblocking for software and closed pilot; absent device evidence does not become a new operator CI gate or a hardware PASS |
| [Cockpit authentication](https://docs.cockpit-project.org/cockpit-guide/latest/guide/authentication.html) and [TLS](https://docs.cockpit-project.org/cockpit-guide/latest/guide/https.html) | Native stock login commonly uses PAM/local credentials and HTTPS server trust. The first-access recipe must close the gap from the actual initial host credentials; prepared browser sessions do not test onboarding |

**Design consequence, not an existing runtime claim:** the [operator Goal](../execution/OPERATOR_ONBOARDING_GOAL.md) now requires explicit role composition, operation/config generation and concurrency, install/update interruption and result-write recovery, real first access, same-guest reboot identity, installed-component provenance and resumable execution receipts. These refine the existing one-helper delivery and tests; no additional daemon, auth store, wallet or hardware gate is introduced.

## E18 Ready web host management

**Type:** official Cockpit documentation; inspected 11 December 2026. The current preference is a standard host console plus a Qaspa extension, not a fork.

Sources:

- [Packages](https://docs.cockpit-project.org/cockpit-guide/main/guide/packages.html): extension manifest and documented in-session APIs; no general external REST API.
- [Process API](https://docs.cockpit-project.org/cockpit-guide/main/guide/cockpit-spawn.html): executable/argument invocation, output and failure reporting under session permissions.
- [Systemd integration](https://docs.cockpit-project.org/cockpit-guide/main/guide/feature-systemd.html): existing service interaction.
- [Authentication](https://docs.cockpit-project.org/cockpit-guide/main/guide/authentication.html) and [privileges](https://docs.cockpit-project.org/cockpit-guide/main/guide/privileges.html): host session/PAM and system permission mechanisms.
- [Running/browser support](https://cockpit-project.org/running.html): available distribution packages and browser qualification boundaries.
- [Repository licensing overview](https://github.com/cockpit-project/cockpit/blob/8278fa5194fcc788cac65a63acb9b9c6d833b1eb/README.md): several applicable licenses; inspect actual files/scaffolds and retain their obligations.

**Inference:** the selected path can reuse host login, system service and journal capabilities. Build only the Qaspa-specific page/adapter. This avoids adding native-control and auth implementations to the current pilot Admin. It does not prove that Cockpit's packaged version, policy, browser/CSP or Qaspa integration already works on the selected target.

Keep remote browser and host-local addresses distinct. A stock host-admin session is not a restricted public miner account; hiding controls does not change OS authority. Share local operations with CLI without making CLI depend on a web API.

**Next evidence:** the included 1–2 day fit check in the [web-first plan](QASPA_OPERATOR_WEB_FIRST_PLAN_2026-12-11.md#bounded-compatibility-check), then the installed browser/config/update/recovery and device/user observations. If the fit is unsuitable, choose a single alternative and revise the estimate; do not implement both control stacks.

## E19 CI isolation and teammate E2E

**Type:** official platform/test documentation plus existing Qaspa source and receipts. Inspected 11 December 2026; no new Cockpit runtime was executed.

| Primary source | Observation | Consequence for this proposal |
|---|---|---|
| [GitHub-hosted runners](https://docs.github.com/en/actions/concepts/runners/github-hosted-runners) and [runner reference](https://docs.github.com/en/actions/reference/runners/github-hosted-runners) | Standard hosted jobs use a fresh VM; `ubuntu-slim` is a container. Nested virtualization is explicitly not officially supported | Direct `ubuntu-24.04` VM job is the proposed installed login/systemd/browser path. Actual guest reboot uses an independent disposable target with the controller outside |
| [Cockpit integration architecture](https://github.com/cockpit-project/cockpit/blob/8278fa5194fcc788cac65a63acb9b9c6d833b1eb/test/ARCHITECTURE.md) | Browser-driven scenarios run against VMs, including reboot/system changes; Python/WebDriver BiDi harness. Test images deliberately alter guest services | Use the isolation pattern; do not transplant guest-image preparation onto a shared production host or claim that Cockpit supplies a Qaspa Playwright suite |
| [Cockpit authentication](https://docs.cockpit-project.org/cockpit-guide/main/guide/authentication.html) | Native systemd/PAM session and SSH/container modes have distinct paths | Qualify the selected native login and actual account permissions, not only CI runner sudo or a different container login |
| [Playwright CI](https://playwright.dev/docs/ci), Qaspa [browser.sh](https://github.com/qaspa-org/qaspa/blob/7161a5bf74d863b4aaea858edcbf3150c4cc5916/services/e2e-tests/live-chain/browser.sh) | Existing browser automation, result collection and same-page outage assertions | Reuse tooling and patterns; add the real installed Cockpit journeys |
| [Release workflow](https://github.com/qaspa-org/qaspa/blob/7161a5bf74d863b4aaea858edcbf3150c4cc5916/.github/workflows/services-release-bundle.yml) and E17 receipts | Verified bundle, expected commit/seal, no-checkout install and saved evidence already exercised for Services | Extend the role-specific installed qualification; current receipts are not Cockpit/native operator evidence |
| [Pilot ownership](https://github.com/qaspa-org/qaspa/blob/b21807ff5c2974dc539907ae93c0f6a1ae912bf9/testnet/pilot/pilot.py) and [smoke](https://github.com/qaspa-org/qaspa/blob/b21807ff5c2974dc539907ae93c0f6a1ae912bf9/testnet/pilot/smoke.py) | Existing instance/process ownership and bounded evidence patterns | Reuse the narrow checks. Keep systemd as sole owner of product units; pilot fixed topology is not a ready installed-systemd launcher |
| [Pilot harness](https://github.com/qaspa-org/qaspa/blob/7161a5bf74d863b4aaea858edcbf3150c4cc5916/services/release-bundle/pilot_harness.sh), [testnet Makefile](https://github.com/qaspa-org/qaspa/blob/942bcc1719a673ab041b2ca564d1a139885c9a5f/testnet/Makefile) | Harness is explicitly test-only and signals recorded PID/process groups; Makefile has broad controller `pkill` and separate-pool E2E targets | Do not recommend these targets as a safe shared-server teammate launcher |
| [Bridge wire test](https://github.com/qaspa-org/qaspa/blob/b21807ff5c2974dc539907ae93c0f6a1ae912bf9/bridge/tests/profile_binding.rs) | Real TCP authorize/submit/reauthorize and node acceptance fixture, with its own listener | Adapt client/assertions to the installed Bridge. Neither that source test nor a direct node-API miner proves an installed browser or physical firmware journey |

**Inference and proposed delivery:** a teammate can dispatch CI from any supported browser without owning Linux. Use a prepared isolated guest on a shared server for full reboot/manual checks; reserve resources and never stop unrelated workloads to make room. Provide exact artifact inputs, a single sanitized report, optional time-bounded private access, and ownership-checked cleanup. Rebooting the test guest must not terminate the controller that observes recovery.

**Cost boundary:** ordinary installed browser/reboot/recovery work is already in the operator estimate. A missing disposable-VM provisioning path has the separately stated conditional allowance in the [plan](QASPA_OPERATOR_WEB_FIRST_PLAN_2026-12-11.md#5-scope-and-estimate); no general provisioning platform or new mandatory CI gate is introduced.

## E20 Wallet foundation and platform boundaries

**Type:** current-source audit at master `7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7`, current PR metadata and existing native execution logs. This is a boundary for operator reuse, not another wallet specification.

| Primary source | Observed state |
|---|---|
| [Flutter workspace](https://github.com/qaspa-org/qaspa/blob/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/wallet/flutter/pubspec.yaml), [app tree](https://github.com/qaspa-org/qaspa/tree/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/wallet/flutter/apps), [mobile module](https://github.com/qaspa-org/qaspa/blob/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/wallet/flutter/apps/mobile/lib/src/app_module.dart) | Separate wallet domain/data/UI/features and mobile launcher exist. Desktop/web/extension directories each only declare `pubspec.yaml`; mobile bridge initialization is deferred |
| [Bridge factory](https://github.com/qaspa-org/qaspa/blob/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/wallet/flutter/packages/core/wallet_rust_bridge/lib/src/wallet_bridge.dart), [native adapter](https://github.com/qaspa-org/qaspa/blob/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/wallet/flutter/packages/core/wallet_rust_bridge/lib/src/native/wallet_bridge_native.dart), [web adapter](https://github.com/qaspa-org/qaspa/blob/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/wallet/flutter/packages/core/wallet_rust_bridge/lib/src/web/wallet_bridge_web.dart) | Factory and operations throw `UnimplementedError`; FFI generation/init and WASM interop are TODO. Mock UI behavior is not real wallet integration |
| [Dart wallet repository](https://github.com/qaspa-org/qaspa/blob/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/wallet/flutter/packages/core/wallet_data/lib/src/repositories/wallet_repository_impl.dart), [PQ backend](https://github.com/qaspa-org/qaspa/blob/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/wallet/core/src/wallet/payments.rs) | Flutter create flow is mnemonic-oriented; current Stage B has independent covered PQ key inventory and durable operations. Adapt the UI to the accepted contract instead of inventing derivation or another send engine |
| [Core payment keys](https://github.com/qaspa-org/qaspa/blob/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/crypto/mldsa/src/payment.rs) | `generate` and `sign` call `require_signing_platform`, allowing only Linux x86_64. Other targets return `UnsupportedPaymentPlatform`; reconstruction/verification does not establish signing support |
| [WASM wallet handlers](https://github.com/qaspa-org/qaspa/blob/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/wallet/core/src/wasm/api/mod.rs), [SDK exports](https://github.com/qaspa-org/qaspa/blob/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/wasm/src/lib.rs), [native FFI](https://github.com/qaspa-org/qaspa/blob/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/wallet/native/src/runtime.rs) | SDK/type/client foundations exist; WASM handler list lacks the Stage B `pq_*` flow, and current C-friendly native surface is not the complete ordinary-payment binding |
| [Profile lock](https://github.com/qaspa-org/qaspa/blob/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/wallet/core/src/storage/local/interface.rs), [store](https://github.com/qaspa-org/qaspa/blob/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/wallet/core/src/storage/local/wallet.rs), [backup API](https://github.com/qaspa-org/qaspa/blob/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/wallet/core/src/wallet/payments.rs) | WASM profile lock is currently an empty success and storage uses a different write path; PQ export/verify-backup methods are non-WASM. Native single-writer/durability evidence cannot be transferred to browser tabs or other OSes |
| [Merged #58](https://github.com/qaspa-org/qaspa/pull/58), [Wallet job 149171932383](https://github.com/qaspa-org/qaspa/actions/runs/48552213551/job/149171932383) | Exact `b2619ed43185c1c380ba64b01357fe50af809461`: 252 library tests + 6 PQ payment integration tests passed (258 executed; 0 failed/ignored), real CLI rehearsal PASS, sibling H4 and H4 supplement PASS. Merge `fc4da52ad2c1c1f696de4edec970ddd76a36c84c`; this is controlled native Linux x86_64 evidence, not Flutter or all-platform acceptance |

The current merged status comes from PR metadata; older dated execution/status text describing #58 as Draft is historical. The job above is evidence for its exact source, not a claim that every later master run passed.

**Recommendation within existing ownership:** keep one Rust wallet/payment implementation, expose it through thin native/WASM APIs, and reuse Flutter presentation with platform-specific persistence, locking, backup, credential and lifecycle adapters. The operator page consumes public profile/payout data only. Cross-device live state synchronization is not supplied merely by sharing code.

**Existing scope:** [Phase 1](../phases/PHASE_1_PQ_WALLET.md), [WALLET.md](../execution/WALLET.md), [WALLET_GOAL.md](../execution/WALLET_GOAL.md), [WALLET_RECOVERY.md](../details/WALLET_RECOVERY.md), [QASPA_MVP.md](../QASPA_MVP.md). One native Flutter client and later multi-platform releases are already distinct roadmap scopes. Re-estimate their real gaps in that workstream; do not add public-wallet implementation to the operator total or treat this research as approval to remove platform restrictions.

### Follow-up client assessment

The [separate wallet client comparison](QASPA_WALLET_CLIENT_OPTIONS_2026-12-11.md) deepens E20 with a complete Flutter source inventory, current Dart/Core address mismatch, native-bound history layer, missing durable-operation presentation and the distinction between structural/mock tests and actual GUI qualification. Readiness percentages and remaining LOC there are explicit engineering estimates, not measured completion. It compares Flutter and TS at equal scope, excludes quick scaffolding and counts shared Rust/platform work once.

The [operator agent handoff](QASPA_OPERATOR_AGENT_HANDOFF_2026-12-11.md) operationalizes the existing proposal with intake, ownership, dependencies and exact evidence expectations. It creates no implementation, extra release gate or Wallet assignment.

## Proposed experiments

These are proposed observations for later authorized work, **not new CI or release gates**. The defaults below are candidate methods to refine with the existing owners. No runtime experiment in this section is reported as executed by this research.

| Experiment | Existing mapping | Question | Required receipt |
|---|---|---|---|
| Artifact and clean host | P3-06, D13/G9 | Can a non-developer verify and run only the chosen role? | Source/profile/digests, verification policy, actual dependencies, host envelope, install changes and time |
| Node lifecycle | P3-06/07 | Does the real node behave correctly under the proposed unit? | Actual unit/binary hash, one owner, paths/limits, stop/reboot/recovery |
| Compatibility and recovery | P3-06/07, D13 | What survives update, and what downgrade must refuse? | DB version/state before/after, allowed-pair outcome, preserved refusal state and restore result |
| Status semantics | D02/D11, P3-06 | Can the operator distinguish known, unknown and stale? | Truth-table observations with timestamps and checked backend |
| Role capacity | D18, P3-06 | What host envelope is supported under the declared workload? | Cold/steady/catch-up/maintenance measurements and limits |
| ASIC tuple | Existing P2/G5 | Does this physical device retain correct settings and produce a spendable reward? | Full field, restart/failover/manager evidence plus existing reward receipt |
| Independent runbook | P3-07/08 | Can someone other than the author complete it? | Per-attempt result, interventions, failures and support time |
| Primary web operations | P3-06/07, D13/G9 | Do real lifecycle/config/update/log actions work on the installed host? | Chosen console package, OS session, actual unit/operation result, browser disconnect/reconnect and CLI recovery |

### Artifact and clean-host method

Use a declared disposable OS image and exact candidate. Record archive acquisition and trust-root/verifier provenance separately. Verify the artifact before running any code from it. Observe installation accounts, directories, services, explicit network changes and persistent state; no source checkout or on-host toolchain should be needed by the claimed artifact path.

Retain the dependency inventory actually installed. If a helper requires Python or another runtime, list and test it; do not hide it behind a “binary-only” label. A node-only test with PostgreSQL/Services already present does not establish that those dependencies are unnecessary.

Observe supported target acceptance and refusal of a wrong target, wrong artifact identity or incomplete staging using harmless controlled fixtures. Refusal must leave existing operator state untouched. Capture offline verification behavior only when it is part of the selected product claim.

**Decision use:** choose the initial supported target and whether a tiny wrapper improves the documented command path. Public-profile completion is not inferred from a local artifact test.

### Native lifecycle method

Run the actual node with real RocksDB state and a single manager. Compare requested and effective app/log/WAL paths, ownership and file-descriptor limits. Verify that the daemon cannot rewrite its release directory or wallet backups. Exercise clean stop, reboot, ordinary crash recovery and startup failure on the disposable host.

Observe exit status and restart spacing. Do not label a rapid crash loop “recovery.” An incomplete sync should remain a progress state; the supervisor should not repeatedly restart healthy initial sync merely because chain readiness is not yet true. Record the tested systemd version and each enabled restriction.

**Decision use:** retain direct systemd ownership if it succeeds. A syntax check, placeholder executable or sandbox score alone cannot close this experiment.

### Upgrade and recovery matrix

Each case records the binary pair, profile identity, actual DB version and state before/after. Never run destructive cases against real operator data.

| Case | Expected observation | Interpretation if unmet |
|---|---|---|
| Same supported format forward update | Clean stop/start; expected identity; preserved state; resumes progress | Investigate installed-artifact/data contract |
| Declared one-way migration | Explicit maintenance; only expected format transition; recovery point retained as promised | No ordinary rollback claim |
| Unsupported newer DB with old binary | Refusal without deletion or reset | Packaging cannot publish safe downgrade |
| Wrong profile with existing data | Existing fail-closed behavior preserves data | Public identity/configuration path unqualified |
| Interrupted download/staging | Previous selected executable/config stays usable | Atomic staging/selection incomplete |
| Actual startup, identity or compatibility fault after launch | Visible failure state; diagnostics preserved; no blind old-binary restart; ordinary IBD stays in progress | Recovery needs explicit compatibility decision |
| Restore on clean host | Expected identity and stated state/history recovered; catches up where supported | Copy procedure is not a qualified recovery path |

Reuse `kaspad/tests/newer_db_version.rs` and the existing release harness for overlapping cases. Extra tests should address installed permissions/paths/artifacts and real process behavior rather than duplicate implementation internals.

### Status truth table

Use controlled transitions and existing diagnostics; no live third-party scans or exploitation.

| Observed state | Operator result |
|---|---|
| Service stopped | Stopped; RPC observations unavailable |
| Process alive, RPC not ready | Starting/unavailable, with last successful observation time if retained |
| RPC reachable, expected identity absent/mismatched | Identity unverified/mismatch; no ready claim |
| Identity matches, transitional IBD | Synchronizing according to explicit sync status |
| Identity matches, sync observed, peer data present | Synced observation with timestamp and peer count; inbound capability separate |
| Connection lost or old cached value | Unavailable/stale; do not retain an unlabeled green status |
| Disk RPC returns placeholder zero | Storage unknown from RPC; local filesystem measurement separately labeled |
| Bridge HTTP 200 without node readiness | Liveness only; no mining-ready conclusion |
| Worker shares accepted, no personal reward | Work observed; no balance/reward promise |

The future status-output format is a small existing-tool concern, not a new public telemetry protocol. Let current client capabilities determine whether structured output can be reused.

### Capacity method

Measure each role separately with its exact index/history flags. Collect cold sync, stabilized steady state, catch-up, restart and upgrade/compaction peaks. Report workload (block/payload rate and retained state), peers, duration, CPU/RSS, file descriptors, disk used/free, WAL/temp peaks, I/O and transport bytes.

Explain sampling and units. Counter resets on restart must not become negative traffic. Keep individual measurements for a small sample; aggregate percentiles require enough data and a stated method. Preserve a ceiling/failure observation as evidence, rather than discarding it from a “recommended minimum.”

**Decision use:** publish a tested envelope and headroom policy. If the chosen host fails, change the target or scope with the owner; do not fabricate a smaller minimum from an idle local chain.

### Physical-device method

Start from the existing Bridge guide and physical receipt format. Record model/hardware revision, firmware and manager versions, full node/Bridge artifact hashes and exact profile.

Confirm the full selected username reaches Bridge unchanged. Include suffix if used; address-only is acceptable where the existing guide and device qualification support it. Preserve the public payout; never shorten it or add an unreviewed mapping.

Exercise save/reboot, primary interruption, configured fallback choices and fleet-manager reapplication. A qualified fallback needs the same approved network and intended payout semantics; two hostnames on one template backend are not independent control. With no backup, qualify the device's unused-slot behavior.

Separate fields/protocol evidence from the existing physical block/reward/maturity/spend receipt. If hardware is unavailable, mark physical qualification NOT RUN; software shares do not substitute. For a participant's ordinary setup, a statistically plausible personal no-block interval is not by itself protocol failure.

### Non-author rehearsal and support method

Propose a small exploratory cohort of two or three operators, not a statistical certification or a new launch threshold. Count every attempt, including failures and abandoned sessions. Have participants follow the published artifact/runbook without hidden author SSH intervention; record any rescue.

For each attempt capture active setup time, download time, sync wait, manual edits, privileged steps, support requests, first known-good identity/peer observation, reboot/update/recovery result and role-specific outcome. A node-only operator should not need a wallet; an ASIC-only device path should not require a node.

Collect only necessary sanitized evidence. Keep private keys, wallet backups, administrator passwords, authentication tokens and complete environment dumps out of support material. Record ownership/network diversity only voluntarily and with an explicit unknown category. Publish aggregate coverage where appropriate.

## Receipt checklist for future work

This is an evidence checklist for existing runbooks, not a new persistent schema or service.

- Hypothesis and existing owner/package/acceptance mapping.
- Exact source/tree, profile and artifact/config digests.
- Trusted verifier/root/policy identity and verification result.
- Environment: OS/image, architecture/CPU, libraries, service-manager version, filesystem.
- Workload, duration, sampling method and relevant storage/index/history flags.
- Expected observation and actual observation, including failed/interrupted attempts.
- Result: not run / running / evidence available / qualified within stated scope / needs owner decision.
- Logs/artifacts, before/after state references and who executed the procedure.
- Limits, counterevidence, unmeasured fields and decision that would change.
- Explicit distinction between local controlled evidence, physical-device evidence and authorized public-network evidence.

## Closure of this research revision

The work in this revision consists of current-source inspection, primary-source correction, consistent decision framing, effort arithmetic, a limited stochastic illustration and the experiment design above. Independent agent review is editorial/technical checking, not independent human operator execution or cryptographic audit.

All earlier observations are preserved in [history](QASPA_OPERATOR_ONBOARDING_HISTORY_2026-12-10.md). Future updates should replace the relevant dated evidence entry and reconcile the decision report; avoid adding another contradictory “final round.”

No live installer, public profile, runtime config, chain code, CI requirement or public endpoint is introduced by these Markdown files.

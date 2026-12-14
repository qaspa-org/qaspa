# Historical operator-onboarding research rounds

**Archived on 11 December 2026.** The text below preserves the research exactly as it stood at PR #81 source `a6458a40ae984059d3d87cae536b9e9b80cf6e33`. It contains superseded observations, contradictory intermediate recommendations and older PR states. It is provenance, not current operating guidance.

Read the [current decision report](QASPA_OPERATOR_ONBOARDING_STACK_2026-12-10.md) and [evidence/experiment companion](QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md) first. In particular, later #55/#73 source inspection corrects the release-bundle/Admin descriptions. The earlier systemd placeholder syntax test and exposure score below were not reproduced in the consolidation session and do not qualify actual Qaspa runtime behavior.

---

# Qaspa operator onboarding: reuse-first stack and launch path

**Status:** research / architecture proposal only. No implementation authorization is implied.
**Baseline inspected:** master candidate `fc4da52ad2c1c1f696de4edec970ddd76a36c84c`; existing Qaspa pilot, Stratum bridge, Docker Compose, Admin, Services application stack, pilot-referenced external release-bundle handoff, and Public Testnet readiness plan.
**Decision sought:** approve a minimal operator experience for independent full nodes and ASIC miners without building a new platform.

## Executive recommendation

Build a **thin, native-Linux-first Qaspa Operator Kit around the existing Qaspa binaries and contracts**. Reuse:

- `kaspad` as the node and its existing CLI/RPC, with Qaspa's selected public profile supplied by C/N.
- `testnet/pilot` as a closed-pilot harness and source of safety/test patterns only; do not reuse its process manager for a public systemd-owned node.
- `stratum-bridge` already in this repository as the ASIC compatibility boundary; keep its node connection local/private and expose only the Stratum listener required by the miner.
- `miner-agent` for software mining/bootstrap/diagnostics, not as an ASIC miner replacement.
- `kaspa-cli` and the existing PQ wallet flow for payout-address creation and covered-key/backup custody.
- The existing `services/` development stack is not a public release pipeline. The tracked controlled Services bundle has now been located on active #55 (`services/release-bundle/`, `.github/workflows/services-release-bundle.yml`); see the final follow-up verification below. Reuse its build, integrity and preflight patterns after #55 qualifies. The public node-only artifact remains a separate proposed output/profile of the same release family, pending the approved public manifest and authenticated publication decision. Do not treat the controlled bundle or an external handoff archive as a qualified public installer.
- `testnet/admin_flutter` only as an optional private team/devnet controller. Its current API is mutating and Docker-backed, not read-only or suitable for public operator access; do not make it a prerequisite.
- Existing Docker Compose only as a **local/demo/quick evaluation profile**, not the recommended production full-node/ASIC host runtime.

Do not build a new web control plane, node supervisor, wallet manager, indexer, explorer, pool, remote fleet manager or Kubernetes layer. Do not make Docker, PostgreSQL, Services or Admin mandatory for a standalone node or ASIC miner.

The key deliverable is not a new daemon: it is a **small, versioned, verified node-only artifact plus a role-specific setup/check/run/upgrade/recovery workflow and tested docs**. Node and Bridge artifacts share one compatibility manifest/release family; Services remains a separate optional role. Keep persistent data outside the replaceable bundle. Keep node RPC and wallet endpoints private. Never execute an unverified `curl | sh` installer as root.

## Why two role-specific paths

### Full-node operator

The operator needs:
1. a signed/checksummed compatible Qaspa node release and manifest;
2. a dedicated unprivileged service account and persistent data directory;
3. the exact approved network profile, Genesis/Chain ID, P2P/bootstrap configuration and storage mode;
4. P2P reachability and identity/sync checks;
5. one clearly designated lifecycle owner, boot-time restart policy, bounded logs and resource guidance;
6. safe in-place compatible upgrade, explicit incompatible-upgrade warning, backup/restore and rollback guidance;
7. optional private metrics for operators who need them; the current Admin/controller is team-only and is not part of the external operator package.

They do **not** need Services/PostgreSQL/Explorer to validate or relay the network. A node operator should be able to run a useful node without running a public RPC service. Public RPC exposure, UTXO indexing and archival/history service are separate opt-in roles with separate resource and security requirements.

### ASIC miner operator

The miner needs:
1. a covered PQ payout address and the wallet/backup workflow;
2. an approved, reachable Stratum endpoint and device-compatible difficulty/port;
3. simple ASIC vendor-neutral fields: URL, username/address.worker, password placeholder if required;
4. a connection/job/share diagnostic and a way to distinguish accepted shares from node-accepted blocks and matured/spendable reward;
5. reconnect/failover instructions and support for device firmware quirks;
6. the Bridge's existing local dashboard/metrics, if enabled privately; no Qaspa miner app or public Admin is required.

The miner should **not** need to install a full node, PostgreSQL, indexer, Explorer or Qaspa Admin if connecting to a separately operated bridge endpoint. The initial qualified path is solo mining through the existing Bridge; a future pool is a separate, not-yet-qualified service. If the miner wants to self-host, the documented advanced path is node + bridge + ASIC.

## Proposed minimal architecture

```
FULL NODE HOST (native Linux, recommended)
  release manifest + pinned binaries
  systemd -> kaspad
  persistent /var/lib/qaspa/<network>/...
  private RPC (loopback or private network)
  public P2P listener (only approved ports)
  optional node exporter / existing metrics
  optional team-only Admin/controller (private; mutating)

ASIC HOST / MINER SITE
  ASIC firmware UI
    -> Stratum TCP (restricted firewall)
      -> existing Qaspa stratum-bridge
        -> private gRPC to local/remote Qaspa node
  bridge's existing Prometheus metrics/dashboard
  miner's own telemetry (where available)

OPTIONAL SERVICES HOST (separate role)
  existing Indexer -> PostgreSQL -> API/Socket.IO -> Explorer
  optional Services application stack (separate); external node release-bundle source not yet located
  Admin is excluded from external operator stack; team-only controller is separate
```

**Important trust boundary:** Stratum is not a public RPC endpoint. Never expose node gRPC/wallet Borsh or admin mutation APIs to the internet for miner connectivity. Only expose the chosen Stratum TCP listener, with firewall restriction and an explicit transport/authentication decision. The public network's seed/bootstrap and advertised node endpoints are C/N-owned and must come from the approved manifest—not copied from devnet defaults.

### Control-plane choice

- **Native binaries + one lifecycle owner:** preferred for persistent independent Linux node operators. The current pilot owns process identity, locking, start/stop/status/logs and persistent state for a closed multi-process rehearsal. For a public single-node operator, the selected prototype is a systemd unit directly executing `kaspad` (and a separate unit for Bridge), with pilot kept test-only. Do not extend pilot into another public supervisor unless a clean-host prototype proves a concrete systemd limitation. Never let systemd and pilot supervise the same daemon.
- **Docker Compose:** keep for local development, demo stacks and a one-command disposable evaluation. It is already present, but its current devnet compose is not a public operator deployment: it has fixed development profile, dev credentials, a privileged controller/Docker socket mount, local-only port mappings and multiple demo services. Do not publish it as a production template unchanged.
- **Kubernetes/Helm/Ansible/Terraform:** do not introduce for first Testnet. These add a platform and operational learning curve before there is a demonstrated multi-host fleet need. Ansible may be a later optional automation wrapper around the same pinned artifacts/systemd unit, not a new runtime architecture.
- **Desktop app/Kaspa NG:** do not fork or adopt as the Qaspa operator product. Kaspa NG is a Kaspa-specific wallet/node/visualizer app, not a headless Qaspa fleet deployer or ASIC onboarding system. Reuse concepts, not its application or network identity assumptions.

## Existing Qaspa component fit

| Existing component | Reuse decision | What it should own | Do not make it own |
|---|---|---|---|
| `testnet/pilot/pilot.py` | Reuse lifecycle and safety patterns; narrow/extend only after ownership coordination | Existing closed pilot's nodes/miners, process identity, status and logs | New public-network profile, long-term multi-role supervisor, remote fleet API |
| `services/` | Existing application services and development Compose, not a verified release bundle | Existing Indexer/API/Socket/Explorer/Pool source and local development Compose | Treating `services/` as a verified node release pipeline or installer; forcing DB/Indexer/API onto node-only operators |
| `kaspad` | Reuse | Consensus, P2P, RPC, persistence, sync | Qaspa-specific external deployment control plane |
| `bridge/stratum-bridge` | Reuse | ASIC Stratum protocol compatibility, jobs/shares, node submission, metrics/dashboard | Pool accounting, wallet custody, public RPC proxy |
| `miner-agent` | Reuse selectively | Software miner, controlled bootstrap, node/PoW diagnostics | ASIC firmware driver or pool |
| `kaspa-cli` / PQ Wallet | Reuse | PQ payout, key allocation, backup/restore, wallet status | Node process supervisor |
| `testnet/controller` + Admin | Keep optional and private for team/devnet only | Existing pilot control/visualization within trusted local environment | Public read-only monitoring claim, internet-facing control plane, mandatory node/miner dependency, wallet key handling |
| Existing Compose | Keep for local/demo | Repeatable dev/test multi-service topology | Default persistent public node/ASIC install |

### Existing gaps worth solving

1. The pilot is explicitly a closed three-node/two-software-miner single-server environment, not yet the public single-node operator installer. It expects Linux x86_64, Python 3.11, pidfd, a preverified binary directory and a JSON config; docs currently require a source checkout path for the shell wrapper.
2. The pilot and Services runbook have separate lifecycle ownership and explicitly warn not to run their node/mine/stop commands over each other's processes. Preserve this separation.
3. The bridge guide is currently a controlled PQ solo-mining recipe. It requires the full 70-character PQ payout address, private node gRPC, a Stratum LAN listener and a device-specific qualification receipt. It is not yet a public ASIC onboarding wizard.
4. The Admin controller currently reads pilot endpoints through `pilot status --json`; this is a good single-source-of-truth pattern. Keep Admin optional and private for the team; its current controller API is mutating and must not be presented as read-only for external node operators.
5. The current Compose devnet contains development-only configuration and should not be promoted as-is.
6. Public Testnet profile/genesis/seeds, network identity, actual advertised endpoints and physical ASIC qualification remain C/N/integration inputs. Operator packaging must consume them, not invent them.

## Reuse research: Kaspa ecosystem

Research was performed across upstream Rusty Kaspa release/docs, Kaspa's official build page, Kaspa NG/kHOST, community Stratum adapters, HiveOS miner instructions and Prometheus/Grafana examples. Findings below are references and design patterns, not claims that these projects are Qaspa-compatible.

### 1. kHOST — strongest existing node-deployment pattern

Repository: `aspectron/khost`
Docs: https://kaspa.aspectron.org/rpc/khost.html

kHOST is a Linux deployment automation tool for Rusty Kaspa nodes. It builds/deploys nodes, configures systemd and NGINX RPC reverse proxy, and is used by Kaspa Public Node Network contributors. It documents a simple CLI install path (`cargo install khost`) and warns that it replaces its own node configuration and may reuse existing data directories.

**What to borrow:** the operator experience (one CLI, dedicated service account, systemd, standard config, repeatable update) and explicit ownership of node service lifecycle.

**What not to adopt blindly:** kHOST targets Kaspa's current network and upstream origins/config. It is not Qaspa profile-aware; its default upstream origins are its own `aspectron/*` set. Do not point it at Qaspa, copy its network constants, or allow it to replace existing Qaspa config/data without a source audit and explicit compatibility design. Best choice: implement only the small required lifecycle wrapper using our already qualified Qaspa artifacts, rather than fork kHOST.

### 2. Rusty Kaspa official Stratum Bridge — reuse directly

Docs: `bridge/docs/README.md` in upstream Rusty Kaspa source
Upstream: upstream Rusty Kaspa repository

The upstream bridge supports external-node mode, configurable Stratum listeners, per-instance Prometheus ports, worker/share/block statistics, optional web dashboard and miner compatibility notes for IceRiver, Bitmain, BzMiner and Goldshell. The upstream documentation also calls the bridge beta and documents dashboard/API configuration and metrics.

Qaspa already has its own bridge/docs and bridge code. Reuse this implementation and qualify it against Qaspa's actual payout address, identity and physical ASIC/firmware. Do not introduce a separate Go/Python bridge or pool. Audit upstream release changes for security fixes and selectively sync via the repository's established upstream process; never replace Qaspa PQ identity/payout handling with Kaspa assumptions.

### 3. HiveOS and ASIC vendor setup — do not build ASIC firmware integrations

Kaspa's community mining wiki and lolMiner HiveOS guide show the operator's familiar flow: select algorithm/miner, set pool URL, wallet/worker and password, then save the flight sheet. ASIC vendor setup similarly uses Stratum URL, worker/address and a placeholder password.

**What this means for Qaspa:** we should publish a tested device profile/template and a 1-page setup guide for each verified model/firmware. The ASIC's own UI/HiveOS should remain the miner manager. We only provide a compatible Stratum endpoint and clear worker/payout format. Do not build a Qaspa ASIC control panel or agent that reaches into vendor firmware.

References:
- https://wiki.kaspa.org/mining
- lolMiner KStratum/HiveOS guide
- community Stratum adapter source

### 4. Kaspa NG and deprecated KDX — reference only, not operator stack

Kaspa NG is a cross-platform desktop app incorporating a Rusty Kaspa node, wallet, CLI and DAG visualizer; KDX is deprecated in favour of Kaspa NG. These are useful examples of an integrated desktop experience, but they solve a desktop-wallet/node UX, not headless server operations, remote node hosting, Qaspa identity or ASIC site setup.

References:
- `aspectron/kaspa-ng`
- https://kdx.app/

### 5. Monitoring: reuse Prometheus/Grafana patterns only if existing bridge/Admin metrics are insufficient

The upstream Stratum Bridge already has Prometheus metrics and a dashboard. Kaspa community examples use a Prometheus exporter and Grafana dashboard for node sync, block age, peers, RPC and resource health. Linux Node Exporter provides host CPU/memory/disk/network metrics.

**Recommendation:** first use the Bridge's existing local metrics/dashboard; keep the current Qaspa controller/Admin private to the team and do not treat it as an external operator monitoring surface. Add Node Exporter only if operators need host resource monitoring beyond that. Do not deploy Prometheus + Grafana + Alertmanager as a mandatory stack for every hobbyist node. For a small operator, a CLI `status` and logs plus optional Grafana dashboard is enough.

References:
- https://grafana.com/grafana/dashboards/23835-kaspa-node-monitoring-dashboard/
- https://github.com/vvvesss/kaspa-exporter
- https://grafana.com/oss/prometheus/exporters/node-exporter/

### 6. Docker quickstart — distinguish demo from persistent node

Kaspa's official build page provides a deliberately ephemeral Docker command that exposes gRPC for local development and explicitly says it has no persistent storage or inbound P2P. This is a useful low-friction developer quickstart, but it is not a persistent operator deployment.

**Recommendation:** if Qaspa retains a Docker option, publish two distinct profiles:
- `quickstart`: local demo, isolated data volume, safe localhost ports, no public RPC, clearly disposable.
- `operator`: only if later demanded; persistent volumes, pinned digest, dedicated user, explicit network ports, backup/upgrade contract, hardened permissions and no Docker socket mounted into the controller.

Do not conflate the two. A persistent independent node should use native systemd as the primary documented path.

Reference inspected: current official Kaspa build page.

## Recommended deliverables and order

No new PR should compete with current #55/#73 work. First close the current owners' work and use this research as the design input for a bounded next slice.

### Phase 0 — finish current critical work

- #55 Services: fix all material findings, reconcile latest master, exact-head integrated E2E/release checks.
- #73 Admin: complete Flutter/runtime qualification and independent review; keep watch-only and optional.
- Consume the already merged Wallet #58 and current combined controlled-profile evidence; do not duplicate wallet/mining work.

### Phase 1 — smallest useful operator install (Full Node)

**Proposed scope:** after #55 qualifies, verify the tracked controlled bundle at `services/release-bundle/` and its workflow `.github/workflows/services-release-bundle.yml` for reuse. Add the smallest node-only artifact output to that existing release path if suitable; otherwise use the existing Qaspa CI without creating a second release framework. Add a small native Linux install/preflight path or documented commands + systemd unit + approved profile manifest. Do not install the Services development stack.

Minimum behavior:
- `install/check/status/start/stop/logs/upgrade` for the node role;
- validate OS/architecture, binary manifest/checksums/signature, config schema, data directory ownership and profile identity before starting;
- create a dedicated unprivileged user and systemd unit;
- persist node data outside release directory;
- configure only the approved P2P listener publicly; bind RPC/wallet to loopback/private address;
- verify node RPC identity and sync progress; do not equate open TCP port with ready;
- upgrade only when the release manifest declares data compatibility; stop before binary replacement; never auto-delete/reinitialize data;
- backup/restore guidance with explicit scope and recovery verification.

Avoid a second generic supervisor if systemd can own process lifecycle and pilot/release scripts can provide preflight. Prefer one small shell/Python CLI for configuration and validation, not a new Rust daemon.

### Phase 2 — ASIC/miner onboarding

- use the existing Stratum bridge in external-node mode;
- ship a tested bridge config template for the approved Qaspa public profile;
- document the device setup as `stratum URL + PQ payout.worker + placeholder password`;
- expose the bridge's existing dashboard/Prometheus metrics on a private management interface;
- provide a compatibility matrix by ASIC vendor/model/firmware, tested vs not tested;
- verify full payout address is accepted (no truncation), correct identity, job freshness, share acceptance, node block submission and reward maturity;
- distinguish shares, node-accepted blocks and spendable rewards.

No Qaspa pool or new miner firmware integration is required for the first solo-mining path. A miner can connect to a bridge run by a separate operator; self-hosting the node is optional.

### Phase 3 — optional Compose quickstart

Use only for local/demo/evaluation:
- one command to start a disposable local Qaspa environment from pinned images;
- named volumes and explicit reset warning;
- no real operator secrets, no fixed dev private keys, no public bind of RPC/wallet/Admin;
- clear separation from production node and ASIC setup.

Do not turn current devnet Compose into a public deployment by editing a few port mappings.

### Phase 4 — independent operator rehearsal

At least one non-author should:
1. start from a clean supported Linux x86_64 host;
2. verify release manifest and binaries;
3. install a node without source checkout;
4. start it and verify expected public-testnet identity and P2P connectivity;
5. reboot host and confirm systemd recovery without data loss;
6. perform a compatible update and verify data continuity;
7. connect an independently controlled ASIC to the bridge and verify shares and a node-accepted block;
8. verify reward maturity and spend with a separately controlled wallet;
9. recover from a documented backup and verify state;
10. record exact SHA, artifact digest, OS, commands, resource usage and failures.

This is a scoped rehearsal, not proof of network decentralization. Public launch still requires the existing G0–G9 gates, independent operators, bootstrap/topology and applicable physical-ASIC evidence.

## Explicit non-goals

- No Explorer/Indexer rewrite: these already exist; operator onboarding is not a developer portal project.
- No new public faucet; existing accepted plan uses mined mature rewards and ordinary transfers.
- No pool accounting or hosted custodial payout system.
- No new monitoring platform unless a concrete metrics gap is demonstrated.
- No Kubernetes, Helm, Terraform, multi-region fleet manager or cloud control plane for the first Testnet.
- No adoption of Kaspa Genesis, addresses, network IDs, DNS seeds, RPC assumptions or binaries as Qaspa public identity.
- No public RPC, wallet Borsh or Admin mutation exposure by default.
- No claim that an installer, Compose demo or software miner qualifies physical ASICs or independent public network operators.

## Source list and evidence boundaries

1. Rusty Kaspa repository and releases: upstream Rusty Kaspa repository and upstream Rusty Kaspa release notes
2. Official Kaspa build/node quickstart: https://www.kaspa.org/build
3. kHOST deployment tool: `aspectron/khost` and https://kaspa.aspectron.org/rpc/khost.html
4. Kaspa NG: `aspectron/kaspa-ng`; KDX deprecation: https://kdx.app/
5. Upstream Stratum Bridge docs: `bridge/docs/README.md` in upstream Rusty Kaspa source
6. Kaspa mining wiki: https://wiki.kaspa.org/mining
7. HiveOS/KStratum setup: lolMiner KStratum/HiveOS guide
8. Community Stratum adapter: community Stratum adapter source
9. Grafana Kaspa dashboard: https://grafana.com/grafana/dashboards/23835-kaspa-node-monitoring-dashboard/
10. Prometheus Node Exporter: https://grafana.com/oss/prometheus/exporters/node-exporter/

Kaspa ecosystem tools are not assumed Qaspa-compatible. All binaries, configs, identity, payout handling and upgrade compatibility must be tested against Qaspa's exact candidate and public Testnet manifest.


## Additional source-level findings and architecture corrections

### kHOST is a pattern reference, not a drop-in dependency

The source-level review confirms kHOST is Linux-only, uses Rust/systemd/NGINX, prompts for sudo privileges, installs its own node configuration and uses its own maintained origins/branches. Its README warns that prior configurations should be disabled/removed and existing data directories may be reused. Its config source hardcodes Aspectron origins for supported Kaspa networks. Therefore:
- Do not install kHOST on a Qaspa operator host or fork it as a dependency.
- Borrow the interactive deployment checklist, systemd/NGINX operational patterns and service-status UX only.
- A Qaspa installer must preserve existing data/config by default and refuse unknown/incompatible profile rather than replacing it.
- Keep Qaspa release origin, artifact digest, profile, Chain ID and Genesis in our own reviewed release manifest.

### Stratum Bridge gives us more than a protocol adapter

The inspected bridge documentation describes external-node mode, per-instance Stratum ports, per-instance Prometheus endpoints, a web dashboard, worker/session metrics, shares, stale/invalid counts and found blocks. Its own documentation labels the bridge beta and gives example ASIC compatibility for IceRiver, Bitmain, BzMiner and Goldshell. These are upstream compatibility claims, not Qaspa qualification. Qaspa already has a local bridge and Qaspa-specific expected identity and 70-character PQ payout path. The practical gap is a tested device/firmware matrix and a correct operator guide, not another bridge or dashboard.

### Existing Qaspa boundaries that materially affect the design

- The pilot README explicitly says it owns node/miner processes only; Services, Wallet, release installation and backup/restore remain separate. It uses Linux x86_64, Python 3.11+, pidfd and a preverified binary directory, and stores state outside the checkout. Its current topology is three private nodes and two software miners, not a one-node public operator install.
- The pilot currently already owns PID identity, flock, start/stop/status/logs and process cleanup. Adding independent systemd restart management for those same PIDs would create two supervisors. A future node operator unit must either directly own the node process or own only the pilot manager.
- The Qaspa bridge guide is a controlled-devnet procedure, not a public profile. It currently binds Stratum to loopback and requires an explicit private LAN bind for a separate ASIC; node gRPC and Wallet Borsh stay private. The bridge guide explicitly requires the full payout address and warns against truncation. Public operator settings must come from the approved future manifest.
- Existing Compose includes a development-only profile, fixed test credentials, local port bindings, a controller with Docker socket access, and optional demo components. It is not safe to rename this file or expose its ports and call it a public operator deployment.
- The existing Admin is a Docker-backed controller with mutating endpoints, not a read-only remote monitoring panel. Keep it private for team/devnet. It is not a dependency for a remote node operator or ASIC. The bridge already has a suitable per-host mining dashboard/metrics surface. A second mandatory Prometheus/Grafana stack would increase install burden.

### Systemd versus pilot: explicit one-owner rule

Do not implement both process managers for one daemon. For a public single-node operator, a native systemd unit directly launching `kaspad` is likely the smallest production path: systemd already handles boot startup, restart policy, journal logs and service sandboxing. Reuse the pilot's preflight/identity checks as a one-shot `ExecStartPre`/installer check only if those checks can be safely separated; do not let pilot also spawn or signal the systemd-owned PID. Alternatively, if we deliberately generalize pilot, systemd should supervise only pilot. The choice needs a tiny proof-of-concept and restart/upgrade test before coding a custom CLI.

Use systemd hardening settings such as `ProtectSystem=strict`, `ProtectHome=`, `NoNewPrivileges=` and explicit writable state/log directories only after validating the node's actual file/socket needs. The systemd docs recommend a read-only filesystem posture for long-running services but note its limits. Do not cargo-cult a unit that prevents RocksDB, sockets, logs or upgrades from working.

### Docker: two sharply distinct uses

The official Kaspa quickstart's Docker command is intentionally ephemeral: it exposes gRPC but has no persistent volume and no inbound P2P. It is a developer smoke test, not an operator node. Docker's own production guidance requires a production override for ports, volumes, environment, restart policy and service topology. Qaspa's current Compose is a local development stack. Keep it for local/demo; if later a persistent container image is demanded, create a separate hardened profile with named persistent volumes, pinned image digests, correct UID/GID, read-only root filesystem where possible, explicit P2P port, private RPC, backup/restore and no Docker socket mount. This is a future alternative, not an MVP prerequisite.

### Operator onboarding is a two-sided infrastructure task, not an Explorer project

No new Developer Portal, Explorer or Indexer is proposed. Full-node onboarding must prove a clean host can install, join the approved network, stay synced, reboot, upgrade compatibly and recover its data. ASIC onboarding must prove a real device can connect to a reachable Stratum endpoint, receive jobs, submit valid shares, cause node-accepted blocks where expected, and trace the correct PQ payout through maturity. Report shares, accepted blocks and spendable rewards as different metrics.

### Revised minimal first implementation

1. Publish one immutable, signed or otherwise authenticated release manifest and matching node/bridge/miner artifact digests; installer verifies it before execution. A checksum downloaded from the same untrusted endpoint alone is not authenticity.
2. Node role: one Linux x86_64 install/check/status/start/stop/logs/upgrade/recovery path. Prefer systemd direct ownership for the public single-node role unless a small pilot-generalization spike proves simpler without dual supervision. Persistent data is separate from replaceable binaries.
3. Miner role: no mandatory Qaspa agent on ASIC. Supply a one-page device-neutral Stratum sheet plus per-model/firmware verified profiles; use bridge's own dashboard and metrics. Self-hosted solo path is node + bridge; connecting to a separately operated endpoint does not require local node, Services, DB, Explorer or Admin.
4. Optional monitoring: bridge dashboard/Prometheus metrics first. Add Node Exporter only when host CPU/RAM/disk telemetry is required; do not bundle Grafana/Prometheus as a required dependency. Existing Admin may monitor the shared pilot, not act as remote public fleet manager.
5. Optional Docker quickstart: disposable local smoke environment only. Persistent Docker operator deployment remains a separate option if actual operator demand supports it.
6. Non-author Linux rehearsal: install from release artifacts only, verify manifest, join approved identity, reboot, compatible upgrade, backup/recovery and a real PQ payout path. ASIC rehearsal separately tests a named model and firmware.

## Evidence limitations

- This is a source/documentation research pass, not a live install on a fresh public-Testnet host.
- No Qaspa public Genesis/Chain ID/seeds exist in this document; C/N must supply the approved manifest. Current `pq-devnet-1` values must not be copied into public instructions.
- No physical ASIC/firmware is claimed qualified by upstream Kaspa bridge or HiveOS instructions.
- No performance or hardware sizing numbers are inferred from the Kaspa community dashboard/wiki.
- The 2023 HiveOS guide is historical and needs revalidation against current firmware and the Qaspa payout length.
- No third-party software is proposed as a mandatory runtime dependency.


## Operator journey design: optimize for the first successful contribution

The user-facing objective is not "install all Qaspa". It is to make the first useful contribution obvious, verifiable and reversible.

### Journey A — run an independent full node

1. Operator selects the supported Linux release and role (full node; optional public RPC/indexer is a separate advanced role).
2. Downloads a release archive and its authenticated manifest from the official release channel.
3. Runs an unprivileged preflight command. It reports OS/architecture, free disk/RAM, required ports, existing Qaspa processes/data, identity compatibility and whether this host can accept inbound P2P.
4. Reviews a short plan: install path, service account, data path, P2P port, private RPC binding, firewall change (if any), service manager and rollback boundary.
5. Explicitly confirms privileged changes. Installer creates a dedicated service account, systemd unit and persistent state directory; it does not overwrite an existing database or config.
6. Starts node, validates the approved Chain ID/Genesis and peer connectivity, then reports sync progress and resource use.
7. Reboot test: service resumes, database remains intact, node reconnects and catches up.
8. Upgrade test: release manifest declares data compatibility; stop, backup required state, replace binaries atomically, start and verify. If compatibility is unknown or breaking, fail closed and require a documented migration plan.

The operator should not need to understand Cargo, Python virtualenvs, a source checkout, gRPC internals or the private pilot topology. Advanced flags remain available but are not the first-run path.

### Journey B — operate an ASIC

There are two legitimate cases; do not confuse them:

**B1. Connect to a separately operated bridge endpoint (lowest friction).**
1. Operator obtains the approved Stratum URL, port, worker/payout format, password placeholder and device-specific settings from a trusted bridge operator.
2. Enters them into the ASIC's existing web UI or mining OS flight sheet.
3. Verifies the full PQ payout address is preserved; never truncate it or substitute an unreviewed mapping.
4. Checks bridge dashboard/metrics for worker online, job age, accepted/rejected/stale shares.
5. The bridge operator separately observes node-accepted blocks and payout/reward maturity. The ASIC operator must not interpret share acceptance as a spendable reward.

This path does not require the ASIC owner to run a Qaspa node, bridge binary, Docker, Admin, database or Explorer.

**B2. Self-host solo mining (advanced).**
1. Install/operate a Qaspa full node.
2. Install the same-release Stratum Bridge on the node host or trusted private LAN.
3. Keep gRPC and Wallet Borsh private; expose only the Stratum listener to the authorized ASIC subnet.
4. Set the exact public network identity and full covered PQ payout.
5. Connect ASIC, verify jobs/shares, node-accepted blocks, maturity and actual wallet spend.

A Qaspa pool is not required for the initial solo-first Stage B. If a future pool is selected, it is a separate protocol/operations decision, not hidden inside the miner installer.

### Role selection and packaging

Ship one release set with explicit roles rather than three independent products:

- `node`: kaspad + approved node config + systemd unit + node check/status/logs.
- `bridge`: existing stratum-bridge + bridge config template + metrics/dashboard + firewall guidance.
- `miner-tools`: optional miner-agent for software mining/diagnostics only.
- `services`: optional existing Services bundle (indexer/API/socket/Explorer) for operators who intentionally provide these services.
- `admin`: optional monitoring UI/controller. Never required for the node to join or ASIC to mine.

Roles can share a versioned release manifest and compatibility matrix but must not share lifecycle/data ownership. A node upgrade must not silently upgrade PostgreSQL or alter wallet files; a bridge upgrade must not reset node data.

## Release and update contract

A minimal operator package still needs strong supply-chain behavior:
- Build binaries in existing CI from a reviewed exact commit; record source SHA, target triple, features, toolchain, artifact digests and data compatibility.
- Authenticate the manifest/signature using a trust root distributed independently of the downloaded archive. SHA-256 alone detects corruption only when the digest itself is trusted.
- Install into versioned immutable release directories; atomically switch a current symlink or systemd ExecStart path after preflight.
- Store config, keys/backups, node database and logs outside the release directory with strict ownership/permissions.
- Keep last-known-good binary available for rollback only when the data format remains backward compatible. Never automatically downgrade a database after a schema/storage migration.
- Support explicit `check`, `status`, `logs`, `upgrade`, `backup` and `doctor` operations. Do not add an always-on Qaspa management daemon for these.
- Installer must be idempotent, show the plan before privileged changes, and fail closed on unknown identity, untrusted manifest, existing unmanaged process, incompatible data or occupied port.
- No secret values in command-line arguments, telemetry, logs or support bundles.

## Minimum resource guidance

Do not invent universal CPU/RAM/disk minimums from Kaspa mainnet data or the current small devnet. Publish a measured table for the exact Qaspa release/profile:
- node-only, node + solo bridge, and node + optional services as separate profiles;
- idle, initial sync, steady-state, and catch-up CPU/RSS/disk/network observations;
- disk growth per day/week at declared block rate and history/index settings;
- ASIC host resource use separately from ASIC power/hashrate;
- measurement host model, OS, storage type, peers, chain height, test duration and source SHA.

The preflight should report current available resources against those measured profiles, not promise that a generic 2-core/4-GB server is sufficient.

## Operational security defaults

- P2P listener: public only where the approved node profile requires it.
- Node gRPC, wallet Borsh, Admin HTTP and metrics: loopback/private by default; never bind wildcard without an explicit, reviewed operator setting.
- Stratum: bind to the intended private/public interface only; firewall restrict where practical. Do not route ASICs to node RPC.
- Run node and bridge as separate unprivileged users or at minimum separate service units and filesystem permissions; a bridge compromise should not grant wallet backup or node database write access beyond its necessary RPC contract.
- Current Admin/controller remains team-only and private; it is not read-only. No public unauthenticated control endpoint.
- Backups are operator-controlled, encrypted where applicable, and never automatically uploaded to Qaspa.
- Support bundles redact addresses where privacy-sensitive, credentials, key material, backup paths/content and environment secrets. Operator explicitly reviews before sharing.
- Monitoring is local-first; no mandatory telemetry or central phone-home service.

## Open decisions that should not block research, but must be settled before public packaging

1. Exact public Testnet release manifest, Chain ID, Genesis, seeds and advertised P2P endpoints (C/N).
2. Supported OS/architecture for first operator package (recommend Linux x86_64 first because current pilot qualification targets it; ARM64 only after a real build/runtime qualification).
3. Lifecycle owner: direct systemd ownership of kaspad vs systemd supervising the existing pilot manager. Never both.
4. Whether the public node bundle uses existing release-bundle format or a narrowly separated node-only artifact generated by the same release pipeline. Do not force Services/DB onto node-only users.
5. Trusted manifest signing root and release publication location.
6. Exact supported node data upgrade compatibility and backup/rollback guarantees.
7. Which ASIC models/firmware have actually passed the full Qaspa address → share → accepted block → mature reward → spend path.
8. Whether the first external miner cohort self-hosts bridge or connects to a separately operated bridge. Keep the self-host path documented either way.

## Suggested next implementation slice after current #55/#73

Do not start a broad "Operator Platform" project. First perform a bounded spike (one PR, no new daemon):
- Produce a node-only release from the existing artifact pipeline.
- Generate a systemd unit/config from the approved manifest and existing config contract.
- Implement or document preflight/check/status/start/stop/logs using systemd's own service state; reuse pilot identity checks only as test fixtures or extracted pure checks, not a competing supervisor.
- Run it on a clean Linux x86_64 VM with no checkout and verify install, wrong-identity refusal, inbound P2P, private RPC, reboot, compatible upgrade, backup and restore.
- In parallel, turn the existing bridge recipe into a concise miner operator sheet and qualify one real ASIC model/firmware; do not create a miner web app.
- Keep optional Admin/Prometheus as separate install choices.

If this spike shows a genuine gap in systemd lifecycle or release tooling, then decide whether to extend the current pilot or add a very small wrapper. Do not pre-commit to a custom CLI framework before this proof.

## Confidence and scope

- Reuse of Qaspa node, bridge, Wallet CLI, pilot patterns, Services bundle and Admin: high confidence based on source inspection.
- Native Linux/systemd as the first persistent operator target: medium-high; still requires a clean-host proof and final decision on process ownership.
- kHOST as a direct dependency: low / not recommended due to hardcoded Kaspa network origins, config replacement behavior and root/sudo requirements.
- Docker as a persistent public node default: low / not recommended; useful for local quickstart and later optional container operators.
- HiveOS/vendor UI as ASIC configuration surface: high conceptual confidence; exact Qaspa compatibility is unqualified until physical model/firmware testing.
- No new Explorer/Indexer/Developer portal work is justified by this operator objective.


# Ten additional research rounds — operator experience and launch architecture

This section records ten separate review passes over the operator problem. The rounds are intentionally organized around distinct failure modes and participant perspectives. They are not ten new work packages.

## Round 1 — First-time operator journey and time-to-first-node

**Question:** what is the smallest successful path for a capable Linux user who has never built Qaspa?

**Finding:** the existing pilot README still asks for Python 3.11+, pidfd-capable Linux, a preverified binary directory, a virtualenv, pinned grpcio packages, a copied JSON file, and a shell function pointing back into a source checkout. This is good controlled-pilot engineering but poor external onboarding. A node operator should not need Cargo, Python, source checkout, or wallet setup just to contribute P2P.

**Recommendation:** publish a signed/pinned node artifact and a short preflight-first installer. The first screen should say what will change (user, paths, ports, firewall, systemd), detect existing state, and refuse unsafe conflicts. Do not optimize for the shortest one-liner at the cost of provenance or destructive surprises. Target "one command after downloading a verified release" rather than unauthenticated `curl | sudo sh`.

**Acceptance:** a non-author on a clean supported Linux host installs from release artifacts only, starts, confirms expected identity and peer connectivity, reboots, and finds the same database and service state.

## Round 2 — Node operator is not one role

**Question:** what does "run a node" mean to the network?

Split roles, but do not force a multi-product installer:
- **P2P full node:** validates and relays the chain; no public RPC, DB, Explorer or Admin required.
- **Public RPC provider:** deliberately exposes a restricted API endpoint; needs rate limits, TLS/auth/reverse proxy, capacity and abuse policy. Not a default role.
- **Archive/history provider:** promises a specific history boundary and retention capability; needs measured disk, backup and restore. Not implied by a normal full node.
- **Seed/bootstrap provider:** special discovery/availability role owned and approved by C/N; not something a casual operator should self-assign.

**Recommendation:** initial installer should only make the ordinary P2P full-node path easy. Advanced roles are documented profiles with separate resource and security requirements. Never tell every node operator to expose gRPC or run an indexer.

## Round 3 — ASIC operator journey and Stratum division of responsibility

**Question:** what should a miner actually install and configure?

There are two users:
- ASIC owner connecting to a bridge endpoint already run by a trusted operator: only ASIC firmware UI/HiveOS settings are needed.
- Self-hosting solo miner: Qaspa node + existing Stratum Bridge + a PQ wallet payout that is backup-covered.

The existing bridge docs already describe Stratum listener, username/worker, password placeholder, metrics/dashboard and device protocol detection. Qaspa's own bridge guide additionally requires exact expected identity and a full 70-character PQ address. The main friction is not a new miner application; it is a trustworthy endpoint, a tested per-device setup sheet and proof that the payout path works.

**Recommendation:** create a device-neutral quick card plus exact profiles for each actually tested ASIC model/firmware. Record full payout preservation, job freshness, share acceptance, node-accepted block, maturity and wallet spend as separate steps. Never advertise a model as supported from upstream Kaspa claims alone.

## Round 4 — Bridge endpoint topology, safety and decentralization

**Question:** where does Stratum live and who bears its availability/security?

Preferred first-Testnet model:
- Miner connects to a bridge operated by itself or a separately identified operator.
- Bridge connects to a node over loopback or a trusted private LAN.
- Node RPC and Wallet Borsh never become public ASIC endpoints.
- Expose only Stratum TCP to the miner's expected source networks.
- If bridge and node are on different hosts, use a private network/VPN or authenticated encrypted transport after the actual bridge's support is verified; do not assume plaintext gRPC is safe over the public internet.
- A single hosted bridge can simplify first participation but becomes a central point of failure and job/template authority. It is a convenience endpoint, not evidence of decentralized mining.

Do not create a pool, central payout custodian, bridge federation or remote miner-control plane for the first solo-first Stage B. Keep solo mining and the existing reward path.

## Round 5 — Process lifecycle and supervisor ownership

**Question:** systemd, pilot, Docker restart policy, or a custom daemon?

The critical invariant is **one process owner per daemon**:
- Native full node: simplest public path is a systemd unit directly executing the pinned `kaspad` binary.
- Bridge: a separate systemd unit with its own config/logs/user.
- Existing pilot: retain for the closed multi-node/multi-miner shared devnet; do not layer a systemd node unit around a node already spawned and signalled by pilot.
- Docker: if used, Docker Engine/Compose owns the container lifecycle; do not also start the same process from pilot/systemd.

The pilot can contribute identity/preflight logic only if those checks are extracted as pure/read-only validation or are run before systemd starts. Do not reuse its spawn/stop code as a second manager.

**Recommendation:** a bounded systemd prototype is the next technical spike; compare it with a pilot-generalization prototype only if that is still a plausible simpler path. Choose one, test reboot and stop semantics, then implement. No new long-running Qaspa supervisor daemon.

## Round 6 — Release, provenance, upgrades and rollback

**Question:** how do we avoid an operator installing the wrong network or bricking a node?

A release is not just a tarball. It must bind:
- source SHA and build/toolchain/features/target;
- binary digests and artifact provenance;
- protocol/profile revision, Chain ID and Genesis identity;
- configuration schema version;
- node database compatibility (minimum/maximum readable version and migration behavior);
- bridge compatibility with node RPC/Stratum contract;
- upgrade/rollback boundary and release notes.

Reuse a release pipeline only after its source, ownership, trust root and actual manifest format have been verified; the current `services/` directory is an application/dev stack, not proof of such a pipeline. The installer must authenticate the manifest via a trusted signing key or equivalent authenticated release channel. A checksum downloaded from the same untrusted host as the archive is not an authenticity guarantee. Stage into versioned immutable directories and switch atomically. Do not automatically downgrade a database after an irreversible schema migration. Keep node data outside release directories.

**Recommendation:** node-only and bridge-only artifacts can be separate role downloads, but share one signed compatibility manifest and release cadence. Do not require Services artifacts to install a node.

## Round 7 — Monitoring: show only signals an operator can act on

**Question:** what is the minimum useful observability without installing a monitoring platform?

For a hobbyist:
- `qaspa-node status`: network identity, sync state, peer count, best tip/DAA, last block age, disk use, version, service status.
- `qaspa-node logs`: bounded journal output.
- bridge dashboard: workers, hashrate, accepted/rejected/stale shares, job age, reconnects.
- clear warnings when metrics are unavailable or stale.

For a professional operator:
- optional Prometheus scrape endpoints;
- optional Node Exporter for host CPU/RAM/disk/network;
- existing Grafana dashboards adapted only after checking metric names/semantics;
- alerts for process down, stale tip, disk exhaustion, peer isolation and bridge job staleness.

Do not bundle Prometheus, Grafana, Alertmanager, Loki and exporters by default. The existing bridge already has Prometheus-compatible metrics and a web dashboard. The Kaspa Grafana dashboard depends on a Kaspa exporter and Prometheus; it is a starting point, not plug-and-play Qaspa monitoring. Metric names and RPC assumptions must be audited.

## Round 8 — Docker vs native deployment and cloud marketplace

**Question:** should we offer Compose, a VM image, marketplace template or Kubernetes?

- **Native systemd:** primary persistent P2P full-node path for first Testnet; direct ownership, lower indirection and simpler host firewall/storage model.
- **Docker Compose:** local demo and optional single-host advanced deployment only after a separate hardened file exists. The current Qaspa compose is development-oriented, with fixed dev credentials and a Docker socket mount for controller. Do not expose it as production.
- **Cloud image/marketplace:** defer until release artifacts and operator install/recovery are stable and actual operator demand is known. Otherwise every cloud image is another build, security and update surface.
- **Kubernetes/Helm:** reject for initial network operators. It adds complexity without an established multi-node operator/fleet requirement.
- **Ansible:** optional community automation wrapper later, consuming the exact same release manifest and systemd unit. Do not make Ansible a prerequisite for a single node.

Docker Compose production guidance supports a separate production override for volumes, port bindings, environment and restart policy; it does not mean the current dev Compose file is production-ready.

## Round 9 — Recovery, maintenance, failure domains and operator trust

**Question:** what makes an operator comfortable leaving a node running unattended?

Minimum:
- reboot recovery without data loss;
- safe handling of process crash and RPC unavailable states;
- disk-full and permission error diagnostics;
- compatible binary update with verified manifest;
- backup guidance based on actual node database semantics (do not blindly copy a live RocksDB directory);
- restore into a clean host and verify expected chain identity/tip;
- no automatic destructive reset, re-genesis or silent database downgrade;
- a clear support bundle with logs/config redaction and operator consent.

For decentralization, count **independent operators and failure domains**, not just process count. Three nodes on one host, one ASN or one cloud account do not establish three independent operators. Record host/provider/region/ASN ownership only with operator consent and publish aggregate coverage. Do not create a central telemetry/registration requirement just to run a node.

## Round 10 — Economics, incentives, recruitment and support burden

**Question:** why would an independent person run a Qaspa node or miner, and what can we promise?

For a testnet, the honest value proposition is early technical participation, helping validate network resilience and learning the PQ payment path—not financial return. Test coins have no production value. Do not promise profitability, rewards, token listing, future allocation or preferential status. Reward maturity and spending must be proven; node operators do not automatically receive mining rewards.

Recruit cohorts by role:
1. technically capable VPS/Linux node operators;
2. existing kHeavyHash ASIC owners willing to test a new Stratum endpoint;
3. infrastructure operators willing to host a seed or archive role only after C/N approves it.

Provide a short application/compatibility form only when recruiting begins; collect minimal public operational details and no private keys, wallet backups or device passwords. Publish supported OS, disk/resource measurements, network ports, uptime expectations, maintenance window and troubleshooting/support channel. Track time-to-first-node, time-to-first-valid-share, successful reboot, upgrade success, recovery success and number of genuinely independent operators. Those are useful onboarding outcomes; vanity downloads or dashboard visits are not.

## Cross-round synthesis — final recommended product boundary

The product is **Qaspa Operator Kit**, a release-and-documentation layer, not a new node platform.

- One trusted release manifest and release cadence.
- Separate downloadable node and bridge roles, plus optional software miner and optional Services bundle.
- Node: native Linux, systemd owns `kaspad`, persistent data outside release, private RPC, approved public P2P.
- ASIC: existing vendor UI/HiveOS connects to the existing Stratum Bridge; no Qaspa ASIC agent or new pool.
- Bridge: separate systemd unit, private RPC to node, only the Stratum port exposed; existing dashboard/metrics.
- Admin: optional for shared pilot or a deliberately hosted operator view; no public control plane.
- Docker Compose: local demo now; hardened optional deployment only if operator feedback demonstrates demand.
- Ansible: later optional role wrapper, not required.
- No Explorer/Indexer/Developer Portal work in this objective.

## Operator acceptance scenarios

**Node role**
1. Clean Debian/Ubuntu Linux x86_64 host; no source checkout and no Rust toolchain.
2. Download and verify release manifest and node artifact.
3. Run preflight; detect existing service/data and port conflicts.
4. Install as unprivileged dedicated user with systemd direct ownership.
5. Verify approved chain identity, P2P peer connection and sync.
6. Confirm RPC/Borsh remain private and only approved P2P port is exposed.
7. Reboot host; verify service restarts and resumes same database.
8. Upgrade to a compatible release; verify tip/data continuity.
9. Backup/restore on a second host using documented safe procedure.

**ASIC role**
1. Obtain bridge endpoint details from a trusted bridge operator.
2. Enter exact Stratum URL, full PQ payout.worker and password placeholder into a named, supported ASIC firmware.
3. Confirm full payout string was retained and parsed unchanged.
4. Observe live jobs, worker session, hashrate and share outcomes.
5. Trace a valid share to a node-accepted block when expected.
6. Verify reward maturity and spend from the intended backup-covered PQ wallet.
7. Reconnect after bridge/node restart; no duplicate block/payment or silent stale job acceptance.

**Self-hosted solo role**
1. Install node and bridge as separate services on one host or trusted private LAN.
2. Verify bridge expected Chain ID/Genesis before opening Stratum.
3. Keep node RPC and wallet Borsh loopback/private.
4. Bind Stratum only to the intended interface and firewall it.
5. Connect ASIC and run the full ASIC acceptance path above.

## Explicit stop conditions

- Public manifest/genesis/Chain ID/seeds are not yet supplied: do not ship a public profile or start public operators.
- A third-party installer assumes Kaspa identity, changes node origins or overwrites config/data: do not adopt it.
- No authenticated artifact provenance: do not run privileged install.
- Node/bridge RPC security is unclear: keep endpoints private and do not expose to public internet.
- A named ASIC model/firmware has not passed Qaspa PQ payout compatibility: mark unqualified.
- Resource sizing is not measured on the exact profile: publish observed measurements and limits, not generic guarantees.
- One daemon has two process supervisors: stop and resolve ownership before deployment.

## Research evidence and references added in this round

- Kaspa Public Node Network: operator-driven public nodes, Debian/Ubuntu hosts, kHOST and resolver/load-balancer model; useful organizational pattern, not a Qaspa service dependency.
- Official Rusty Kaspa Stratum Bridge docs: external/in-process node modes, ASIC settings, per-worker metrics, dashboard, Prometheus and config-write control. It is Beta; Qaspa's own build/payout/identity qualification remains required.
- Official Kaspa build quickstart: ephemeral Docker example explicitly lacks persistent storage and inbound P2P; useful smoke test only.
- Docker Compose production guidance: use separate production overrides for volumes, ports, environment and restart policies.
- systemd execution docs: filesystem and privilege sandboxing can reduce service exposure, but must be tested against node data, sockets and runtime needs.
- Grafana Kaspa dashboard: depends on Prometheus and a Kaspa exporter; metric/RPC assumptions require adaptation and verification.
- Kaspa PNN/kHOST docs: nodes are contributed by independent operators and standardized on Debian-compatible Linux; useful precedent for recruitment and support model.
- HiveOS/ASIC setup references: miners configure algorithm, URL, wallet/worker and password in their existing device/flight-sheet interface. Qaspa's long PQ payout needs explicit device input-length verification.

# Further critical review — integration choices, code feasibility and practical plan

## Review A — challenge the "one Qaspa Operator Kit" framing

"Operator Kit" is a release/documentation umbrella, not a new executable product or shared daemon. There are three independent operational roles: (1) node operator runs P2P validation and persistence; (2) bridge operator runs Stratum translation and connects miners to a node; (3) ASIC owner configures their device to reach a bridge endpoint. One person may own all three, but software roles remain independently installable and restartable. Services/Explorer is a fourth optional role, never a prerequisite.

An ASIC owner connecting to someone else's bridge needs no Qaspa install: only the ASIC's existing firmware UI/management plane and a trusted endpoint plus payout details. A self-hosting miner installs the bridge, and only installs a node if they also want to operate one. This reduces friction more than creating a Qaspa GUI.

## Review B — reject the tempting "single installer that does everything"

A wizard installing node + bridge + miner-agent + PostgreSQL + Services + Explorer + Admin creates mandatory dependencies, attack surface, coupled upgrades and failure domains, unnecessary resource use, and confusing process/port ownership. Do not ship it.

Provide one download page, one shared release manifest and separate role packages:
- Node-only operator installs node.
- ASIC owner selects "connect to existing bridge" and installs nothing from Qaspa.
- Self-hosted solo operator installs node + bridge.
- Services and Admin are opt-in roles.

## Review C — systemd direct ownership is leading, not yet proven

Existing pilot has valuable safety behavior (flock, PID identity, pidfd signaling, startup rollback, logs, status, identity checks) but is purpose-built for three nodes and two/three software miners on one Linux host.

For one public node, systemd already provides lifecycle, boot start, restart policy and journal logs. The missing layer is preflight and status semantics, not a custom process manager. Prototype:
- installer creates dedicated unprivileged account and state/config directories;
- systemd unit directly executes kaspad;
- bounded restart policy avoids tight crash loops;
- journal is canonical process log;
- qaspa-node check/status are read-only helpers around approved manifest and existing RPC;
- pilot never spawns/signals the systemd-owned PID.

If this fails due to node lifecycle requirements, revisit. Do not assume pilot can be trimmed without regression. Choose one process owner per daemon.

## Review D — Services application stack is not a node-only release package

Services runbook owns Indexer/PostgreSQL/API/Socket/Explorer and explicitly warns not to run node/mine/whole-stop commands over pilot-owned processes. Reuse artifact verification, release discipline and CI patterns, but do not force the Services package onto node-only operators.

Preferred packaging: reuse existing provenance/manifest/signing/checksum implementation and CI patterns; add a node-only artifact target to the same release process; add a bridge artifact target only if the current release does not already publish the standalone binary; leave Services optional. Do not create a new top-level operator repository unless existing release structure makes role artifacts unmanageable.

## Review E — do not blindly expose Bridge dashboard as remote control plane

Upstream Bridge documentation describes dashboard, worker/share/block metrics, Prometheus and a config API that can write configuration when an environment switch is enabled. Useful local operator surface, not safe public control plane by default. Bind dashboard and metrics to loopback/private management interfaces, disable config writes, and never publish them unrestricted alongside Stratum. Qualify the exact Qaspa fork's flags and behavior.

No new Grafana stack is required for first Testnet. Bridge dashboard is first-line mining view. Node health is CLI/systemd; optional Node Exporter + centrally hosted Prometheus/Grafana can serve a small professional cohort. Do not make each hobbyist host a monitoring server.

## Review F — public bootstrap and independent operators are hard dependencies

An installer is useless without public network identity/bootstrap. C/N must provide one immutable reviewed manifest containing profile/release channel, Chain ID and reproducible Genesis hash, P2P identity/cross-network refusal contract, Qaspa-specific bootstrap peers/seeds and advertised ports, node config defaults/history mode, and node/bridge/wallet compatibility.

Installer consumes the manifest; it never invents values from devnet. Public discovery must not depend on one Qaspa-operated seed. Count genuinely independent operators and failure domains, not process count. Do not set decentralization thresholds without owner decision.

## Review G — ASIC onboarding is compatibility and endpoint trust

Existing Qaspa bridge guide demonstrates the actual friction: long PQ payout address, explicit bridge bind address, private node RPC, bootstrap tip and firmware-specific Stratum behavior. Turn this into a tested matrix, not a generic "all ASICs supported" claim.

For each physical device record manufacturer/model/firmware, Stratum dialect, full payout preservation (no truncation), difficulty range, reconnect after bridge/node restart, share outcomes, exact node-accepted block, maturity and wallet spend. Do not build ASIC agent. A printable setup card plus endpoint settings is enough. If firmware cannot fit the full payout, mark it incompatible; never truncate or silently map.

## Review H — Docker is useful but not production by default

Keep Compose for local one-command demo/evaluation. Current Qaspa Compose is dev-oriented, with fixed dev credentials and a controller Docker socket mount; it is not ready for public operator deployment.

If persistent Compose is later demanded, require pinned image digest/provenance, dedicated UID/GID, persistent volumes and backup, explicit P2P port, private RPC/Borsh/Admin/metrics, no Docker socket, health checks based on RPC identity/sync, measured resource limits and graceful stop. Do not support native and container paths equally until demand and ownership exist.

## Review I — monitoring is a service promise, not a stack requirement

Minimum actionable signals:
- node: service active, identity match, sync state, peers, tip age, disk free, version;
- bridge: worker sessions, job age, shares by outcome, reconnects, block submissions;
- host: CPU/RAM/disk/network only if operator opts into Node Exporter;
- cohort: aggregate independent-node/failure-domain view only with consent and honest coverage.

CLI must work without Admin, Prometheus, Grafana or internet. Metrics need freshness/source; stale outage values must not look live. Admin pilot is not a public fleet control plane.

## Review J — measure simplicity

Recruit 2–3 non-author test operators. Measure download-to-node-ready time, manual edits/support interventions, preflight failures, reboot recovery, upgrade/data continuity, ASIC time-to-first-job/valid-share, first node-accepted block, mature reward and spend, and genuinely independent operators/ASNs/providers (voluntary, aggregate only). A safe five-step setup is better than an opaque root one-liner.

## Reconciled plan — minimum sequence

### Gate 0: finish launch-critical work
- Complete #55 Services and #73 Admin in current owner lanes.
- Do not add Explorer/Indexer work to operator onboarding.
- C/N deliver approved public identity/bootstrap manifest and node-side acceptance.
- Retain exact-source H3/H4/H5 and recovery evidence.

### Gate 1: one-node native Linux spike (one narrow PR)
1. Node-only artifact from existing build/release pipeline.
2. Dedicated user, persistent state/config paths, systemd unit directly owning node.
3. Read-only preflight/status against approved manifest.
4. Private RPC/Borsh and approved P2P binding.
5. Bounded restart/logging, no destructive reset.
6. Clean Debian/Ubuntu x86_64 VM install/reboot/upgrade/restore.

Do not build a generic CLI framework. A small shell wrapper is acceptable only if it materially reduces steps; if systemd + documented commands suffice, write no wrapper.

### Gate 2: ASIC bridge onboarding (docs/config/test, not app)
1. Publish existing bridge binary in same verified release family.
2. Add sample config generated from approved public manifest; RPC private, Stratum restricted.
3. One-page device-neutral setup guide.
4. Qualify one named ASIC/firmware first.
5. Verify full PQ payout, jobs/shares, node block, maturity and spend.
6. Bridge dashboard/Prometheus optional and management-only.

### Gate 3: self-hosted solo combination
Node and bridge are separate services. Verify bridge identity binding, node restart/reconnect, stale-job refusal, no duplicate block and correct payout. This is advanced path, not required for an ASIC owner using a remote bridge.

### Gate 4: optional local Docker demo
Only after native path. Separate Compose profile, pinned images, safe volumes, no secrets, no Docker socket, private management ports, clear disposable-vs-persistent semantics. No public deployment claim.

### Gate 5: non-author operator cohort
At least one independent node operator completes install/reboot/upgrade/restore and one named ASIC/firmware completes physical path. Record support burden and time-to-first-contribution. C/N verify topology and G0-G9. Owner authorizes recruitment/release separately.

## Planning estimates (not normative budget; confidence 4/10)

- Node-only artifact + systemd unit + preflight/upgrade/recovery: 150–350 LOC plus CI/artifact configuration and clean-host rehearsal.
- Bridge release/config sample + miner guide/device matrix: 50–150 LOC plus physical qualification.
- Optional Docker quickstart hardening: 80–200 LOC plus image/reproducibility work; defer.
- No new Admin/Explorer/Indexer/backend implementation.

Subtract existing pipeline coverage after inspecting actual release scripts. Never build a second artifact system.

## Final critical decision

Do not start a broad Operator Kit implementation now. Finish #55/#73 and approve public manifest. Then run one-node systemd spike. ASIC path is mostly existing bridge release + concise docs + physical compatibility test. Add code only when the spike demonstrates a real gap.

## Further external source review

The current public source review confirms:
- Upstream Stratum Bridge supports external-node mode, separate Stratum listeners, per-instance Prometheus metrics, dashboard/API, worker/share/block reporting, and an opt-in config-write API. It is explicitly Beta. Qaspa must audit its local fork and never expose the write API publicly.
- HiveOS' current custom miner guide asks for miner name, install URL, algorithm, wallet/worker template, pool URL, password and optional arguments. This confirms that Qaspa should provide a flight-sheet/setup recipe, not its own ASIC UI.
- Kaspa Public Node Network describes independent contributors, Debian/Ubuntu standardization, kHOST deployment and a resolver/load-balancer for community RPC. Useful recruitment/standardization precedent, not a dependency to copy.
- systemd recommends filesystem and privilege restrictions such as ProtectSystem and NoNewPrivileges, but those must be tested against RocksDB, sockets, logs and writable state.
- Docker production guidance recommends a separate production override for ports, volumes, environment and restart policy; the current dev stack is not made production-ready by changing one flag.
- Prometheus Node Exporter is a single binary exposing host/kernel metrics and can be optional. It is not a replacement for node-specific chain identity/sync checks.
- Ansible is idempotent desired-state automation useful for repeatable multi-host deployment. It is a later optional wrapper if operators request fleet provisioning, not a prerequisite for a single node.


## Final source verification and corrections (10 December 2026)

### Directly verified external documentation

This pass reopened the actual source pages, not only search snippets:

- **Rusty Kaspa Stratum Bridge README:** external-node and in-process modes; multiple Stratum instances; per-instance Prometheus endpoints; optional dashboard; worker/share/stale/invalid/block statistics; JSON API; optional config-write API guarded by an environment switch; bridge explicitly marked Beta. This supports reuse of the existing Qaspa bridge and keeping its dashboard/config API private. It does not prove Qaspa's local fork exposes identical options or that any named ASIC firmware works with the PQ payout.
- **Hiveon custom miner setup:** existing flight-sheet model has package URL, algorithm, wallet/worker template, pool URL, password and optional miner-specific arguments. This is why a Qaspa setup sheet should fit the miner's existing UI rather than introduce a Qaspa ASIC agent.
- **Kaspa PNN documentation:** contributor-operated public nodes, Debian/Ubuntu standardization, kHOST and a resolver/load-balancer. It is an organizational precedent for operator recruitment and endpoint availability, not a recommendation to copy the resolver or make Qaspa dependent on one central RPC balancer.
- **systemd.exec:** filesystem restrictions, StateDirectory/LogsDirectory and NoNewPrivileges are available. They are hardening primitives, not a ready-made Qaspa unit. Validate actual RocksDB, socket, config and upgrade needs before enabling strict sandboxing.
- **Docker Compose production guidance:** recommends a separate production override for ports, volumes, environment and restart policy. It does not make the existing Qaspa devnet Compose production-ready.
- **Prometheus Node Exporter:** a single binary can expose host/kernel metrics. It is optional host telemetry and cannot replace chain-specific identity, peer, sync or tip checks.
- **Ansible playbooks:** repeatable, reusable, idempotent desired-state orchestration across multiple hosts. This is valuable if Qaspa later has a fleet of operator machines; it is unnecessary as a prerequisite for one node.

### Corrected claims / remaining unknowns

- Upstream Bridge's documented Beta status and dashboard/config-write features are verified for the inspected upstream documentation. The exact Qaspa bridge fork must be audited at the candidate SHA before claiming parity.
- The Hiveon article describes generic custom miner configuration. It does not demonstrate Qaspa support, kHeavyHash device compatibility or the ability to preserve Qaspa's full PQ payout string.
- PNN's "fully decentralized" wording describes contributor-operated nodes, but a resolver/load-balancer still represents a shared service dependency for clients that choose to use it. Qaspa should distinguish P2P node decentralization from optional RPC endpoint availability.
- No public Qaspa operator release can be built from the current pq-devnet pilot identity. Public profile/genesis/seeds are a hard C/N input; no values are inferred here.
- The proposed LOC estimates are low-confidence planning ranges. Actual release CI, artifact signing, bundle scripts and systemd prototype must be inspected before authorizing a budget.

### Final recommendation after source re-check

The most practical composition remains:
1. Existing Qaspa node binary + a small systemd unit (one process owner).
2. Existing release pipeline/manifest extended to publish a node-only role artifact.
3. Existing Qaspa Stratum Bridge binary/config, separate service, existing dashboard/metrics private.
4. ASIC vendor UI/HiveOS as the miner configuration surface.
5. Existing PQ wallet CLI for payout creation and backup; do not place wallet secrets in node/bridge config.
6. Existing Services bundle only for operators who deliberately provide indexing/API/Explorer.
7. Existing Admin only as optional local/shared-pilot monitoring.
8. Existing Compose only for local/demo, unless operator feedback later justifies a separately hardened persistent container role.
9. Ansible only as a later optional deployment wrapper for multiple operator hosts.

This is deliberately less ambitious than a unified control plane. It minimizes software we must own and keeps failure domains and responsibilities understandable.


## Qaspa source-level deep dive — exact bridge and pilot contracts

This pass inspected the current Qaspa source files directly, not just upstream documentation.

### Bridge configuration and identity enforcement

Files inspected: `bridge/src/app_config.rs`, `bridge/src/main.rs`, `bridge/src/kaspaapi.rs`, `bridge/tests/profile_binding.rs`, `bridge/Cargo.toml`.

Verified facts:
- `GlobalConfig.expected_pq_identity` is optional in the YAML schema and defaults to `None`. The type itself has `deny_unknown_fields`.
- The API identity verifier is fail-closed for a PQ node when expected identity is absent: if the node reports PQ Chain ID or payment version without configured expected identity, bridge startup returns an error. A wrong Chain ID or Genesis is also rejected.
- Bridge main creates the API client with the operator-supplied expected identity before it waits for sync and starts Stratum listeners. This is a strong foundation for the operator package.
- The existing `profile_binding.rs` integration test covers clean node startup, wrong/missing expected identity, wrong Chain ID, wrong Genesis, same data directory reopen, trusted reconnect, payout fixture parsing, and a real accepted reward path. This is stronger than a mock-only config test.
- Stratum instances and Prometheus ports are separately configured. Empty dashboard/metrics ports disable those HTTP surfaces. The dashboard/config API must remain private; the optional config-write API is not part of the public operator path.
- The global health check is spawned before the API client identity validation and before the sync wait. Therefore a responding health port alone must not be interpreted as "bridge ready for mining". Operator status should distinguish process/health endpoint, node identity verified, node synced, and Stratum listener active. If current health endpoint cannot express these states, don't write a new health service immediately; use existing bridge logs/dashboard and test what existing status endpoints report first.

**Packaging consequence:** require explicit `expected_pq_identity` in every Qaspa public bridge config and generate it from the approved public manifest. Do not rely on the default config. Add a preflight that rejects a missing identity before bridge launch, even though the bridge's PQ verifier itself fails closed. Test the precise Qaspa fork behavior at the release SHA.

### Pilot source and operational boundaries

Files inspected: `testnet/pilot/pilot.py`, `testnet/pilot/README.md`, `testnet/pilot/pilot.example.json`, `testnet/pilot/test_pilot.py`, `testnet/pilot/test_smoke.py`.

Verified facts:
- The pilot uses only Python standard library in the launcher itself, but its RPC observer invokes the existing wallet observer in a child and the operator setup installs pinned `grpcio` and `grpcio-tools`.
- It uses `flock`, stable process fingerprints from `/proc`, boot ID and executable/argv, and Linux pidfd signaling. It does not simply kill a PID number.
- It has fixed three-node endpoint allocation and a bounded 2–3 software-miner topology. Config validates a small explicit set of keys and requires an absolute preverified binary directory.
- It derives and persists a private devnet instance marker and refuses to reuse that data directory if the checked-out profile identity differs.
- Its README explicitly says it is a closed single-server `pq-devnet-1` pilot, not a public network or public operator installer. Services and wallet lifecycle remain with their existing owners.
- The current setup requires a source checkout path in a shell function. It is therefore not a downloadable binary-only operator experience.

**Packaging consequence:** do not rename this pilot "public node installer". Reuse its identity validation and process-safety test patterns. For a single public node, prototype direct systemd ownership first; keep pilot unchanged for shared multi-node rehearsals. If a later implementation extracts pure preflight helpers, make sure they cannot spawn/stop the systemd-owned daemon.

### Bridge dependency and release shape

The local `bridge/Cargo.toml` declares the bridge as a workspace binary, using the same workspace Qaspa/Kaspa node and RPC dependencies. It already includes Prometheus and YAML config support. It is not a standalone external adapter that can be upgraded independently without checking compatibility with the node's RPC and shared consensus dependencies.

**Packaging consequence:** publish node and bridge artifacts from the same reviewed source release/compatibility family, even if the operator downloads role-specific archives. The compatibility manifest must state the node↔bridge compatibility pair. Do not independently update bridge from upstream while keeping an older Qaspa node without integration tests.

### Corrected status signal contract

A future `status` command or docs should never flatten these distinct states into "online":
1. process is running;
2. RPC transport is reachable;
3. expected Qaspa Chain ID and Genesis have been verified;
4. node is synced / has current progress;
5. P2P peers are connected;
6. bridge is connected to the same expected node;
7. Stratum listener is accepting jobs;
8. ASIC worker is connected and receiving fresh jobs;
9. shares are accepted;
10. node accepted a block;
11. reward is mature and spendable.

Only the signals relevant to the installed role are shown. Missing metrics are "unknown", never zero. A healthy HTTP port or accepted share is not evidence of a ready node or spendable reward.


## Final review pass — operational packaging and user friction (follow-up)

### What should be downloaded?

Avoid one giant archive and avoid making the user choose among ten packages. The download page should present only three human choices:

1. **Run a node** — node-only archive, one supported Linux target, exact manifest and a short install guide.
2. **Connect an ASIC** — no Qaspa download if using an existing bridge endpoint; show the ASIC setup fields and endpoint operator identity.
3. **Run a node + connect your own ASIC** — node + bridge role packages from the same compatible release family.

Advanced links expose optional Services, Admin, Compose demo, source builds and monitoring. This keeps the primary page understandable while preserving composability.

### Do not ship a "Qaspa agent" on every operator host

A permanent Qaspa management daemon would need its own update channel, privileges, API, authentication, crash behavior and security review. It would duplicate systemd and the node's own RPC. No evidence currently justifies it. Use systemd for process lifecycle, a small installer/preflight script for setup, node RPC for node state, and Bridge's own metrics/dashboard for mining.

### A node operator should not have to configure a wallet

The P2P node role does not require a payout wallet. Wallet setup belongs to a miner or user who will spend funds. The node install flow must never ask for a seed phrase, private key, encrypted backup or payout address. This is a major usability and security improvement.

### Separate public P2P from public RPC

The default operator role should advertise/accept P2P as defined by the approved profile while binding gRPC and Wallet Borsh to loopback or an explicitly private interface. A public RPC service is a separate opt-in role with authentication/TLS/rate limiting and measured capacity. Do not put an unauthenticated gRPC endpoint behind a random reverse proxy and call it secure. kHOST's NGINX pattern is informative but not a drop-in because the RPC methods and auth policy must be selected for Qaspa.

### Do not confuse a public bridge with a pool

A public Stratum endpoint operated by one person is a bridge endpoint, not necessarily a pool. In solo mode, the node template and payout path remain tied to the miner's own address, and the bridge translates Stratum. Pool accounting, share credit, payout aggregation and custody are separate scope. Keep the current accepted solo-first plan; do not silently turn the first miner onboarding project into a pool.

### Avoid false "online" and "hashrate" promises

Bridge metrics are not all equivalent to network outcomes. Report:
- worker connected;
- fresh job sent;
- share accepted by bridge;
- block submitted to node;
- block accepted by node;
- selected/confirmed reward;
- reward matured and spendable.

A stale dashboard value must show its last update time. A worker's hashrate estimate is not network hashrate, and a submitted block is not necessarily a matured reward.

### Support and recruitment should be light

For the first cohort, use one short operator guide and one support template. Ask for OS/release SHA, role, sanitized logs, node identity/sync status, peer count and error timestamp. For ASIC issues add model/firmware, Stratum endpoint (redact private host if needed), share outcome and bridge version. Never ask for keys, wallet backups, device admin passwords or full environment dumps.

### Implementation acceptance refined

**Node install acceptance**
- no source checkout, Cargo or Python required;
- no wallet or payout input required;
- authenticated release manifest and binary digest;
- preflight shows exact config/ports/data paths and existing state;
- non-root daemon and explicit systemd ownership;
- RPC/Borsh not publicly exposed;
- identity mismatch and occupied/foreign process fail closed;
- restart/reboot, compatible upgrade and documented restore preserve data;
- status differentiates process, RPC, identity, peers and sync.

**ASIC connection acceptance**
- no custom Qaspa ASIC application;
- existing device UI or HiveOS flight sheet only;
- full payout string survives save/reboot unchanged;
- endpoint and bridge identity are verified by the bridge operator;
- node RPC is not exposed to ASIC network;
- job freshness, reconnect, accepted shares and block submission are observable;
- actual reward maturity/spend is qualified independently.

### Review of earlier recommendations

- **Systemd:** retained as first prototype, not yet approved implementation. It directly owns the node process; do not also use pilot to spawn it.
- **kHOST:** use as UX reference only; do not depend on it or execute its install on Qaspa hosts because it installs its own Kaspa origins/config.
- **Bridge:** reuse the local Qaspa binary and test suite; external upstream Beta documentation is not a substitute for Qaspa candidate qualification.
- **HiveOS:** use its custom miner/flight sheet pattern; do not assume its wallet field accepts Qaspa's 70-character address until tested on actual firmware.
- **Docker:** optional demo only for first release; do not make it a second fully supported production route.
- **Ansible:** defer until multiple operators ask for fleet provisioning; the initial node guide should work without it.
- **Prometheus/Grafana:** optional advanced integration; no mandatory monitoring stack.
- **Admin:** optional private dashboard for our shared pilot, not a required remote control plane.
- **Explorer/Indexer:** explicitly out of scope for operator onboarding; already implemented elsewhere.

### Final vision

Qaspa's first operator experience should feel like installing a conventional Linux service, not joining a bespoke blockchain development environment. A node operator downloads a verified node release, runs a transparent installer, opens the approved P2P port, and can see that the node joined the correct network and is syncing. An ASIC owner either receives a trusted Stratum endpoint and pastes three fields into their existing miner UI, or chooses the advanced self-host path with a separately installed Bridge. A combined operator can run both services on one machine, but they remain independently supervised and independently upgradeable.

The product is the tested release, safe defaults, role-specific guides and a working first-contribution path—not a new control plane.


## Verified Qaspa implementation details — final source review

Inspected exact current source paths:
- `bridge/src/app_config.rs`
- `bridge/src/main.rs`
- `bridge/src/kaspaapi.rs`
- `bridge/tests/profile_binding.rs`
- `bridge/Cargo.toml`
- `testnet/pilot/pilot.py`
- `testnet/pilot/README.md`
- `testnet/pilot/pilot.example.json`
- `testnet/pilot/test_pilot.py`
- `testnet/compose/docker-compose.devnet.yml`
- `testnet/docker/Dockerfile.controller`

Confirmed facts and consequences:
1. Bridge YAML has optional `expected_pq_identity`, but the bridge's PQ identity verifier fails closed when a PQ node reports a PQ Chain ID/payment version and no expected identity is configured. Wrong Chain ID or Genesis is rejected. Public config generation must always set both values from the approved manifest; do not rely on defaults.
2. Bridge main creates its identity-aware API client before waiting for node sync and starting Stratum listeners. However, the health server is spawned before identity verification/sync. A responding health port is not proof that mining is ready. Expose separate states for process, identity, sync, Stratum listener and worker.
3. Existing `profile_binding.rs` already exercises missing/wrong identity, wrong Chain ID, wrong Genesis, persisted node reopen, reconnect, payout fixture validation and real reward acceptance. Reuse and extend this test; do not create another integration harness.
4. Local Bridge workspace dependencies tie it to the node/RPC source family. Publish/qualify node and bridge together and state their compatibility in one manifest.
5. Pilot uses standard library for lifecycle, but the operator flow currently requires Python 3.11+, Linux pidfd, pinned grpcio/grpcio-tools for RPC observation, a checkout path and preverified binaries. It owns a fixed three-node/two-to-three software-miner private topology. It is not a public node installer.
6. Pilot uses flock, process fingerprints from /proc (boot ID, executable, argv and process start identity) and pidfd signaling. These are strong patterns worth preserving in tests, but not reason to make pilot supervise a public systemd-owned node.
7. Existing Compose has a dev profile, fixed development credentials and controller Docker-socket access. It is a local dev environment, not a public operator bundle.
8. Existing controller Admin has lifecycle endpoints and CORS allow-all development config. It must not be exposed as a public remote fleet manager; the operator MVP should use the node's CLI/systemd and Bridge's local dashboard; keep Admin private to the team.

### Correct status semantics

Never compress these stages into one green "online" indicator:
- process running;
- RPC reachable;
- expected identity verified;
- sync current;
- P2P peers connected;
- bridge connected to the expected node;
- Stratum listener accepting jobs;
- worker connected and receiving fresh jobs;
- shares accepted;
- block submitted and accepted by node;
- reward selected/matured/spendable.

Unknown or stale measurements must be reported as unknown/stale, not zero/current. An HTTP health response or accepted share does not establish a spendable reward.

### Revised practical plan after source review

1. Finish existing launch-critical #55 and #73; do not create a parallel operator platform.
2. Wait for C/N's approved immutable public network manifest: Chain ID, Genesis, network identity, bootstrap peers, P2P ports, supported history/storage mode and compatibility contract. Never reuse current devnet identity.
3. Extend the existing release pipeline with a **node-only artifact**. Do not reuse the Services bundle as a mandatory node package. Reuse its proven manifest/provenance/install patterns where applicable.
4. Prototype one systemd unit that directly owns one `kaspad`; node data/config live outside versioned binaries. A read-only preflight checks OS, architecture, disk, ports, existing state, artifact authenticity and manifest identity. No custom daemon and no pilot process supervision.
5. Add a separate bridge artifact from the same source release family, with required expected identity, private node RPC, restricted Stratum bind, private dashboard/metrics and no config-write API exposure.
6. ASIC owners who use an existing bridge endpoint install nothing. They enter URL, full PQ payout.worker and password in existing ASIC firmware/HiveOS. Self-host solo operators install Node + Bridge as separate services.
7. Keep Services/PostgreSQL/Explorer and Admin optional. Do not add a new monitoring stack; use existing bridge metrics first.
8. Validate on a clean Linux x86_64 VM: install, wrong identity rejection, private RPC, P2P, reboot, compatible upgrade, backup/restore. Separately test a named physical ASIC/firmware end-to-end through payout maturity and spend.
9. Only after these proofs invite external operators; measure time-to-first-node/share, support interventions, uptime, recovery and failure-domain diversity.

No new code is authorized by this research pass. The smallest valuable next implementation is the node-only artifact/systemd spike, after the public manifest is supplied.


## Fresh external documentation review — exact operator UX implications

This additional review checked the current vendor documentation rather than relying only on general mining conventions.

### Hiveon custom miner and Flight Sheet

Hiveon documents a Custom Miner path where the operator supplies a package URL, algorithm, wallet/worker template, pool URL, password and optional miner-specific arguments. Its standard Flight Sheet model combines coin, wallet, pool and miner and can be applied to workers. This strongly supports the "do not build a Qaspa ASIC UI" decision.

Important caveat: Hiveon's docs describe generic custom miners and common wallet macros. They do not guarantee that a specific ASIC firmware accepts a 70-character Qaspa PQ address in the exact worker field, or that it preserves it after saving/reboot. That must be physically tested. Do not build or publish a custom miner package until we know the ASIC needs one; if the stock ASIC UI can enter URL + username + password, that is the best route.

### Official Stratum Bridge details

The inspected upstream bridge documentation confirms standalone binary distribution, external-node mode, configurable Stratum listeners, per-instance Prometheus ports, optional dashboard and worker/share/block statistics. It also documents a config read/write API gated by an environment variable and marks the bridge Beta. These details support reusing our local bridge and making dashboard/metrics private. They do not establish that our local fork exposes every upstream option identically. The Qaspa source-level audit above is the authority for current local behavior.

### systemd and Docker deployment guidance

systemd documents useful controls including `NoNewPrivileges`, `ProtectSystem`, `ProtectHome`, and managed StateDirectory/LogsDirectory. Apply them selectively after testing RocksDB, config, sockets and upgrade paths. A too-strict unit that prevents writes to node state is not a security success.

Docker's production Compose guidance explicitly suggests a separate production override for ports, volumes, environment and restart policy. That validates keeping the existing development Compose file untouched and not presenting it as a public deployment profile.

### Prometheus and Ansible

Prometheus Node Exporter is a single binary for host/kernel metrics; it is optional and does not replace Qaspa chain health. Ansible's idempotent desired-state modules are useful for repeated multi-host deployment, but add a prerequisite and maintenance surface for the first single-node operator. Keep Ansible as a future optional playbook consuming the same pinned release manifest/systemd unit if multiple operators request it.

### Source links (vendor documentation)

- Hiveon Custom Miner: https://hiveon.com/knowledge-base/ASIC-Hub/start_custom_miner/
- Hiveon Flight Sheets: https://hiveon.com/knowledge-base/getting_started/start_dashboard_setup/
- Hiveon wallet/worker macros: https://hiveon.com/knowledge-base/guides/how_to_start_mine_in_hiveon_os/
- systemd execution and sandboxing: https://www.freedesktop.org/software/systemd/man/latest/systemd.exec
- Docker Compose production: https://docs.docker.com/compose/how-tos/production/
- Prometheus Node Exporter: https://prometheus.io/docs/guides/node-exporter/
- Ansible playbooks/idempotency: https://docs.ansible.com/projects/ansible/latest/user_guide/playbooks_intro.html

### Final friction-reduction rule

For an ASIC owner with a trusted remote bridge, onboarding should be a one-page setup card and endpoint details. They do not download the Qaspa node, bridge, wallet CLI, Docker or Admin. For a node operator, onboarding should be a verified node artifact plus one transparent install/preflight flow. For a combined solo operator, install node and bridge as separate systemd services. This is the simplest composition that keeps independent operation possible.


## High-priority operational findings from one more source pass

### 1. Bridge health-check endpoint is currently only a TCP/HTTP liveness response

Inspected `bridge/src/health_check.rs`: when configured, it accepts a connection, reads up to 1,024 bytes and replies `HTTP/1.1 200 OK`. It does not check node RPC connectivity, expected PQ identity, sync, Stratum listener readiness or workers. The listener is spawned before the identity-aware API client is constructed and before the bridge waits for node sync.

**Implication:** never use this endpoint as a Docker/systemd readiness check or advertise it as "mining ready". It is at most a process listener/liveness signal. For the first operator kit, use systemd process state + existing bridge logs/dashboard/API status, and show explicit stages. If an actionable readiness endpoint is later required, extend the existing health endpoint with a small typed readiness state and tests; do not add a second monitoring daemon.

### 2. Bridge dashboard/Prometheus bind defaults can expose management surfaces

Inspected `bridge/src/net_utils.rs`: a port-only or `:PORT` bind is normalized to `0.0.0.0:PORT`. The bridge config defaults include blank dashboard and health ports, but the example bridge config sets dashboard/Prometheus ports. Per-instance Prometheus and dashboard servers use the same bind-address helper. Therefore a casual `:3030` or `:2114` config can listen on all interfaces, not just localhost.

**Implication:** public operator templates must use explicit loopback/private management addresses (or keep these ports disabled); never copy sample port-only values into a public host without firewall/bind review. Expose only the Stratum port to intended miners. Keep `RKSTRATUM_ALLOW_CONFIG_WRITE` disabled and do not expose `/api/config`; even when write is disabled, management endpoints are not automatically authenticated. Add a preflight lint that rejects wildcard dashboard/metrics binds for the default public template.

### 3. Controller/Admin is not a public operator panel

Inspected `testnet/controller/src/config.rs`, `src/main.rs`, `src/api/routes.rs`, and its Docker runtime image:
- HTTP bind defaults to `127.0.0.1:8080`, which is a good local default.
- CORS currently allows any Origin (the source comment says development).
- API includes mutating node/miner create/start/stop/delete endpoints.
- Controller connects to Docker and the runtime image includes docker-cli; deployment mounts the Docker socket.
- It also connects to PostgreSQL and stores metrics.

**Implication:** current Admin is a local development/shared-pilot controller, not an external public node-operator control plane. Do not deploy it on the public interface or mount the Docker socket into a publicly reachable service. For the first operator experience, no Admin is needed: use node status + bridge dashboard. If Admin is used by the team, bind loopback and reach it via SSH tunnel; keep it private and treat Docker socket access as host-root-equivalent. No need to add a new auth system just to expose this existing dev panel—keep it local.

### 4. Qaspa bridge setup examples need a PQ-specific warning

The generic bridge README contains a legacy example using a `kaspa:` payout string and a separate miner-compatibility table. The dedicated Qaspa controlled-PQ guide correctly supplies `expected_pq_identity`, full 70-character `qaspa-dev1...` payout and explicit private node RPC. The generic Kaspa address example must not be copied into Qaspa public operator instructions.

**Implication:** the public Qaspa ASIC card must be generated only from the Qaspa PQ profile and approved manifest. Include a firmware field-length test for the complete payout; do not assume upstream miner support equals Qaspa PQ compatibility.

### Revised security defaults (source-driven)

- Node gRPC and Wallet Borsh: loopback/private only.
- Bridge Stratum: bind only to the interface intended for miners; firewall source ranges where practical.
- Bridge dashboard and Prometheus: disabled by default or explicitly loopback/private; no port-only wildcard binding in the public template.
- Bridge config write: disabled; dashboard not exposed publicly.
- Bridge health-check: liveness only, not readiness.
- Admin/controller: local-only, private SSH tunnel, no public Docker socket control plane.
- Services/Explorer: separate optional host/role; no requirement for a simple node operator or remote ASIC owner.

These are configuration/documentation requirements grounded in the current code, not a proposal for a new security subsystem.


### ASIC authorization source audit

Inspected `bridge/src/default_client.rs` and `bridge/src/client_handler.rs`. The authorization parser splits the ASIC's first Stratum parameter on dots: first segment is the payout address, second is the worker name, and an optional third segment is a legacy secondary address. For a PQ-required node, the first segment is parsed as a complete address and must match the PQ devnet prefix and ML-DSA hash version; malformed, truncated or legacy payout strings are rejected before authorization state changes or work is published.

This is a strong implementation basis for a simple `FULL_PQ_PAYOUT.WORKER` setup card. It does **not** prove that every ASIC firmware preserves the entire long payout field, so model/firmware qualification remains mandatory. Do not place a dot inside the payout itself or invent address shortening. Worker suffix is deliberately separate from the full address.

The source also contains an immediate-job path after authorization, which is important for ASICs that expect a job promptly. Reuse this existing behavior; no custom Qaspa miner agent is needed for ASICs.


## External source re-check — official operator workflow references

Additional live documentation reviewed:
- Hiveon Custom Miner Integration and Flight Sheet workflow.
- Hiveon ASIC worker setup and wallet/worker conventions.
- Official Rusty Kaspa Stratum Bridge release-mode documentation.
- Kaspa Public Node Network contributor integration page.
- Official Kaspa build and SDK entry point.
- systemd execution/sandboxing documentation.
- Docker Compose production and profiles documentation.

### What the references actually support

**Hiveon:** the documented custom miner flow asks for package URL, algorithm, wallet/worker template, pool URL, password and optional miner-specific arguments. This supports using existing ASIC/HiveOS setup surfaces, not building Qaspa ASIC UI. It does not prove the PQ payout address length is accepted by any particular firmware. We must test the exact full 70-character payout string on each named device/firmware. Source: https://hiveon.com/knowledge-base/ASIC-Hub/start_custom_miner/

**Rusty Kaspa Bridge:** the upstream bridge is explicitly Beta and supports external or in-process node mode, standalone release binary, Stratum ports, dashboard and Prometheus. The local Qaspa fork has already been inspected and contains its own identity check and PQ authorize path. Use the local Qaspa binary and release SHA; do not assume upstream config flags or compatibility transfer automatically. Source: https://github.com/kaspanet/rusty-kaspa/blob/master/bridge/docs/README.md

**Kaspa PNN:** contributor nodes are standardized on Debian/Ubuntu and deployed with kHOST, while a resolver/load-balancer selects a node with fewer active client connections. Useful for recruiting and operational standardization. It is not evidence that Qaspa should rely on a single resolver; public P2P bootstrap and optional RPC availability are separate problems. Source: https://kaspa.aspectron.org/rpc/pnn.html

**systemd:** sandboxing controls are recommended only as far as the process can still operate. Test RocksDB, data, sockets and logs with each hardening option; do not cargo-cult `ProtectSystem=strict`. Source: https://www.freedesktop.org/software/systemd/man/latest/systemd.exec

**Docker Compose:** production deployments commonly use a separate override, adjusted port bindings, volumes, environment and restart policy. Compose profiles can enable only selected services. If we ever offer a container role, profiles can separate node/bridge/optional services, but current Qaspa Compose is still a devnet file with dev credentials and Docker socket access and must not be promoted unchanged. Sources: https://docs.docker.com/compose/how-tos/production/ and https://docs.docker.com/reference/compose-file/profiles/

### Updated adoption recommendation

- Keep the first supported public operator path native Linux/systemd.
- Use Compose profiles only for a later local/demo or optional container path; no duplicate production path in first release.
- Offer node-only and bridge-only artifacts from the same source/compatibility release, not one all-in-one bundle.
- ASIC owners can connect to a trusted bridge without downloading Qaspa software.
- Do not use a central resolver as a prerequisite for P2P participation; publish multiple approved bootstrap peers and document RPC endpoints separately.
- Avoid Ansible until operators actually need repeatable fleet deployment. A single host should not require a configuration-management platform.

## Practical release page and download experience

The public operator page should have three top-level choices only:

1. **Run a node** — verified Linux x86_64 node artifact, transparent preflight/install, status, reboot, upgrade and recovery.
2. **Connect an ASIC** — no Qaspa install when using an existing bridge; show endpoint operator, Stratum URL/port, full PQ payout.worker, password and device-specific verified steps.
3. **Run a node and your own bridge** — two separately supervised services from one compatible release family, with private RPC and restricted Stratum.

Advanced links provide optional Services/Explorer, private Admin, local Compose demo, Prometheus scrape and source build. A node-only user is never asked for wallet credentials; an ASIC owner is never asked to install PostgreSQL or Explorer.

## Final risk register additions

| Risk | Why it matters | Minimum mitigation |
|---|---|---|
| Public profile not finalized | Installers could join wrong network or seed set | C/N-approved immutable manifest; fail closed |
| Unauthenticated release archive | Privileged installer could run substituted binary | Signed manifest/trusted verification root |
| systemd/pilot double supervision | Stop/restart can signal wrong process or race | One owner per daemon; direct systemd node prototype |
| Bridge health 200 mistaken for readiness | Miners may be told node is ready when not | Treat as liveness only; identity/sync/listener states separate |
| Dashboard/metrics wildcard bind | Exposes worker/config/status surface | Disabled or explicit loopback/private bind |
| Admin Docker socket exposure | Controller can mutate host containers | Keep local-only/private; never public |
| PQ address truncation by ASIC | Shares/payout can be rejected or misdirected | Physical full-address save/reboot test |
| Node/bridge version mismatch | RPC/protocol incompatibility | Shared compatibility manifest and exact-pair test |
| Single seed/resolver dependence | Central availability and discovery failure | Multiple C/N-approved P2P bootstrap peers; optional RPC service separate |
| Unsupported resource claims | Operators may run out of disk/RAM | Measure exact release/profile and publish observed ranges |

## Research completeness boundary

This is a source- and architecture-level recommendation, not proof of a deployable public operator release. No Qaspa public manifest, signed release artifact, clean-host installer, or physical ASIC qualification is produced by this document. Those are implementation/owner qualification gates and must not be inferred from upstream Kaspa materials or the controlled pq-devnet.


## Compose and Admin source audit — additional concrete launch hazards

Inspected the full `testnet/compose/docker-compose.devnet.yml` and `testnet/controller/src/api/routes.rs`.

- The Compose stack hardcodes a development PostgreSQL password (`qaspa_dev`) and includes a transaction-generator private key in its command line. It also contains development pool credentials/defaults and placeholder legacy payout addresses. This is an explicit dev/test fixture, not a template to copy into public operator infrastructure.
- The devnet seed exposes gRPC and Wallet Borsh on all interfaces inside the Docker network; host port mappings are loopback-only today. A future public profile must preserve that boundary and must not map RPC/Borsh publicly.
- The controller container runs as root and mounts `/var/run/docker.sock`. The mount's `:ro` flag does not make Docker API operations read-only; Docker socket API methods can still mutate the host. The Compose comments correctly describe near-root impact. Do not reuse this controller stack for public operators.
- The controller routes include POST/DELETE node and miner lifecycle endpoints plus TxGen start/stop. CORS allows Any and there is no authentication middleware in the inspected router. Loopback binding limits network reachability but does not make it safe to publish behind a public reverse proxy.
- The controller also requires PostgreSQL and Docker manager at startup, so it is materially heavier than a node-only operator needs.
- Compose has useful named volumes, health checks and profiles for optional services, but the health checks for nodes are TCP port checks. A listening RPC port is not proof of expected network identity or sync.

**Decision:** retain the current Compose file as a local development harness only. If a Compose quickstart is later desired, create a separate minimal local-demo file from scratch using existing image artifacts, no privileged controller, no wallet/txgen secrets, explicit localhost binds, separate persistent volumes, and identity-aware readiness checks. Do not modify the current devnet file into a public operator template.

### Operator documentation must never copy development secrets

The public operator release/docs must not include or reuse:
- devnet private keys/passwords;
- published test wallet backups;
- development pool credentials;
- default placeholder addresses;
- fixed Docker database credentials;
- controller Docker socket mounts.

The node-only path should require no secrets at all. The ASIC path needs only the public payout address and Stratum endpoint settings. Wallet secret material remains in the wallet's own protected storage and backup flow.


## Kaspa Resolver: deeper assessment and whether to reuse

New official source reviewed: Kaspa Resolver documentation (https://kaspa.aspectron.org/rpc/kaspa-resolver.html) and PNN integration guide (https://kaspa.aspectron.org/rpc/pnn.html).

Resolver is an application-layer load balancer for a set of Rusty Kaspa P2P nodes. Clients query its REST API for a node with fewer active client connections; the Rust/WASM SDK RpcClient can accept a Resolver object and switch endpoints when a node becomes unavailable. PNN uses it as the public RPC access layer for contributor-operated nodes.

**Important distinction:** Resolver is not the P2P bootstrap mechanism that makes an independent Qaspa node join the network. It balances client RPC connections across a known set of nodes. Do not make it a prerequisite for node operators or miners, and do not conflate resolver availability with P2P network decentralization.

### Potential Qaspa use, later and optional

- Could be useful for a public read-only RPC endpoint used by wallets/explorer clients, if Qaspa eventually needs a community RPC service.
- Could reduce client dependence on a single RPC host and improve failover across independently operated RPC nodes.
- Would require a Qaspa-aware health/identity check (Chain ID + Genesis), endpoint allowlist/registration policy, TLS and abuse/rate controls, and testing against Qaspa's RPC protocol and PQ payment version.
- Upstream Resolver and SDK integration are Rusty Kaspa-specific; do not assume it can discover or validate Qaspa PQ nodes without code adaptation.
- It adds a public shared service and its own operations/availability/security responsibilities.

### Decision for first Qaspa Testnet

**Do not adopt or fork Resolver for the first operator onboarding release.** Use multiple C/N-approved P2P bootstrap peers in the immutable public node manifest for node-to-node discovery. If public RPC access becomes a product requirement, evaluate Resolver separately as an optional client endpoint/load-balancing service, after the node and RPC protocol are stable. A simple DNS/HTTP endpoint list may be sufficient for a small initial cohort; don't deploy a load balancer before there are multiple reliable RPC providers and actual client demand.

This refines the earlier PNN lesson: borrow the contributor onboarding/standardization model, not necessarily the Resolver infrastructure.


## Additional practical mining-operator research — avoid building miner management

### Existing miner fleet tools are outside Qaspa's required scope

Reviewed Hiveon ASIC setup/worker management and minerstat worker configuration. They already solve device onboarding, worker grouping, configuration templates and remote management for supported devices. They are not node software and do not replace Qaspa's Stratum Bridge. The correct division is:
- Qaspa supplies a compatible Stratum endpoint, exact PQ payout/worker format, tested firmware instructions and clear support status.
- The miner uses the ASIC's own UI or their existing fleet manager (Hiveon/minerstat/vendor UI).
- The bridge operator owns bridge availability, node connectivity, accepted shares and block/payout observation.
- The ASIC owner does not need a Qaspa daemon, wallet app, Admin, Docker or an account in a new Qaspa fleet platform merely to connect.

Do not integrate Hiveon/minerstat APIs in the first release. They are optional third-party management systems, may require accounts/subscriptions and do not provide Qaspa network trust or PQ payout correctness. A copy-paste Stratum setup card is the interoperable lowest-friction interface.

### Bridge release discipline matters more than another dashboard

The current upstream bridge documentation confirms a standalone binary and external-node mode. Recent upstream releases also document dashboard hardening and Prometheus-cardinality fixes. Because Qaspa has a local fork, the team should keep a small upstream-sync audit: compare security-relevant bridge changes (HTTP parsing/timeouts, static path traversal, metrics cardinality, share/job validation) and port only after checking Qaspa-specific identity/PQ changes and regression tests. Do not blindly replace local bridge files with upstream.

Useful source references:
- Hiveon ASIC setup: https://hiveon.com/knowledge-base/getting_started/start_worker_setup/
- minerstat worker config: https://minerstat.com/help/worker-config
- Upstream bridge releases/security notes: https://github.com/kaspanet/rusty-kaspa/releases
- Upstream bridge documentation: https://github.com/kaspanet/rusty-kaspa/blob/master/bridge/docs/README.md

### The simplest miner onboarding artifact

Create a versioned, printable and web-hosted setup card generated from the approved Qaspa network manifest:
- Network/profile name and release compatibility.
- Bridge operator name/contact and endpoint trust note.
- Stratum URL + port.
- Algorithm/device profile and exact firmware version tested.
- Username: full PQ payout address + `.worker-name` (the current Qaspa bridge parser splits on the first dot; do not insert dots in the payout).
- Password value if required by device.
- Screenshot/field mapping for the exact ASIC UI or Hiveon flight sheet.
- Troubleshooting: cannot connect, unauthorized payout, no jobs, stale shares, reconnect.
- A clear statement: a share is not a block and a block is not yet a mature/spendable reward.

No wallet seed, private key, backup, device password or API token is collected by Qaspa. The payout address is public and entered by the miner.

### Bridge operator vs ASIC owner — make the trust boundary explicit

The bridge operator can observe submitted payout address, worker label, share activity and block submissions. The setup card should identify who runs the bridge and who can access its dashboard/logs. Do not imply the miner's connection is trustless if it relies on a third-party bridge. Keep solo payout semantics clear: block rewards are governed by the Qaspa node/consensus, not a Qaspa-operated hosted pool ledger. Do not offer hosted pooled payouts in this first onboarding scope.

### Revised recruiting order

1. Recruit a small number of independent full-node operators to validate bootstrap, uptime and failure-domain diversity.
2. Recruit ASIC owners who can connect to an already-operated bridge endpoint; this tests the miner path without asking them to become node operators.
3. Recruit a few combined node+bridge+ASIC operators to validate the fully self-hosted solo path.
4. Expand device/firmware matrix only from actual physical test results.
5. Consider minerstat/Hiveon integration only if multiple operators request centralized fleet provisioning and the relevant API/licensing/security model is acceptable.

### Do not confuse PNN-style RPC hosting with network node operation

Kaspa PNN is a useful contributor model, but its Resolver provides RPC client selection for applications. A Qaspa full-node operator can contribute P2P without offering public RPC. A miner can use a bridge endpoint without running a node. Public RPC providers are an optional additional service class with their own security and resource requirements. Keep recruitment and status reporting separated by these roles.


## Critical correction — release bundle provenance and actual Services layout

A further repository-path audit found an important overstatement in earlier drafts:

- `testnet/pilot/README.md` says to verify a release bundle through its existing runbook and later refers to "Artem's compatible release bundle" and its `RUNBOOK.md`.
- Candidate paths `services/release-bundle/README.md`, `services/release-bundle/RUNBOOK.md`, `services/release-bundle/Makefile`, `services/RUNBOOK.md`, and `services/README.md` do not establish a canonical tracked release-bundle implementation at those paths. The first, second, third and fourth candidate paths return not found; `services/README.md` is the application services overview.
- The actual `services/` tree contains Explorer, Go API, Python Indexer, Socket.IO, pool, faucet, Docker Compose and development scripts. `services/Makefile` wraps local Compose operations; it is not an artifact release/install manager.
- `services/docker-compose.yml` is a development stack. It hardcodes PostgreSQL credentials, maps node gRPC/P2P/wallet Borsh to host ports, and runs Indexer/API/Socket/Explorer against a local dev node. It is not the public node operator deployment.

**Historical conclusion (master-only audit; superseded by the final follow-up verification):** do not claim that baseline master already has a reusable `services/release-bundle` implementation. The pilot README proves that a release bundle/runbook is part of the current operational handoff, but at this point the exact source path and owner had not been located. The tracked controlled bundle was subsequently located on #55. Keep `services/` as the optional app-services stack.

This records the earlier master-only search limitation; it is not a current assertion that the bundle is absent from the repository's active PRs.


## Mining-pool alternative — source-level assessment, not selected for first onboarding

Inspected `services/pool/README.md`, `services/pool/package.json`, `services/pool/src/index.ts`, `services/pool/src/stratum/server.ts`, and `services/README.md`.

The repository does contain a separate TypeScript pool implementation, not just the Rust Stratum Bridge. It advertises Stratum, variable difficulty, PostgreSQL/Redis, reward accounting, treasury/payout processing, Prometheus/Grafana and stealth-payout features. Its package scripts include unit tests, E2E, a real-miners distribution suite, lint, type-check and separate payment process. Runtime requires Node 22+, PostgreSQL 16+, Redis 7+ and a Qaspa node RPC endpoint. The entrypoint requires a DB connection and Redis, initializes a Qaspa network adapter and optional wallet from private-key configuration, and wires reward/block-confirmation/payout-retry services. The Stratum server binds a configured port and manages connections/rate limiting.

However, the pool README itself labels this a restored development snapshot and explicitly says production/mainnet readiness is not established and historical feature claims need fresh validation. The Services README repeats that pool target calculation, network identity and PQ payout path still require qualification; the pool frontend has an external local dependency and is not reproducible from the checkout alone. Therefore its feature list is not a launch-readiness claim.

**Critical decision: do not make this pool the first external miner onboarding path.** It introduces a database, Redis, payout/treasury process, wallet key custody and a much larger operational/security surface than solo Stratum via the existing Rust Bridge. It also changes the economic model: pool share accounting, reward attribution, fee policy, payout thresholds, orphan handling, treasury solvency and operational trust all become launch-critical.

Recommended sequence:
1. First qualify existing solo path: ASIC → Qaspa Rust Bridge → local/private Qaspa node → consensus block → mature PQ reward → spend. This has the smallest trust and deployment surface and aligns with the current solo-first controlled guide.
2. Let ASIC owners connect to a bridge operated by themselves or a clearly identified third-party bridge operator. Do not imply a shared endpoint is a Qaspa-operated pool.
3. Keep the TypeScript pool as a later optional product path. Before offering it publicly, run its existing real-miner E2E and payment E2E on exact candidate; audit payout accounting, wallet key handling, confirmation/reorg behavior, Redis/DB failure recovery, duplicate/retry semantics, fee disclosure, and actual PQ payout maturity/spend.
4. If a pool is eventually enabled, deploy it as a separate role/service with its own database, Redis, wallet custody/treasury policy, security boundary and operator agreement. It must not be bundled into node-only or bridge-only installation.

This is an important reuse finding: the pool code may save future implementation effort, but adopting it now would not be the simpler or safer launch path. Reuse the Rust Bridge today; qualify the pool separately when there is a concrete demand for pooled mining.


## Public Testnet prerequisite — verified against the canonical Qaspa launch documents

Reopened `docs/product/LAUNCH_READINESS_CHECKLIST.md`, `docs/product/STATUS.md`, and `docs/product/research/NETWORK_BOOTSTRAP_AND_ROUTING_RESILIENCE_2026-12-08.md`.

These canonical documents explicitly keep public identity/bootstrap separate from the controlled `pq-devnet-1` identity:
- The Public Testnet checklist requires a reproducible Qaspa-specific genesis/immutable Chain ID and seed configuration, cross-network rejection before gossip/IBD/relay, documented clean-node bootstrap, peer diversity after bootstrap, seed outage/stale-answer resilience and public seed-operator contacts.
- The ownership split assigns public identity/genesis/profile/bootstrap and node-side qualification to C/N. Artem's #55/#58 work owns Services and Wallet deployment preparation; it does not own the public P2P identity.
- The current STATUS and RQ-19 explicitly identify public P0-03/G1 as open. Current public Mainnet/Testnet profile source still inherits Kaspa genesis/seeds/network identity; the controlled PQ devnet has its own identity binding, but that does not close the public profile.
- RQ-19 says the exact identity bytes/field construction and seed trust model remain governed by the existing normative P0-03 contract and owner decisions; the research does not select a new wire format or seed operator.

**Practical consequence:** the node installer can be prototyped against a disposable local profile and tested for generic Linux/systemd mechanics, but it must not publish or default to a public Qaspa endpoint until the approved P0-03/G1 manifest exists. Never copy current Kaspa Mainnet/Testnet DNS seeds or genesis into the Qaspa public profile. This is a real launch dependency, not a packaging inconvenience.

The first public operator package must consume the canonical manifest (network profile, immutable identity, genesis, Qaspa seed inventory, ports, node/bridge/wallet compatibility and release version). It must reject missing/unknown identity and never infer it from an HRP, display name, port, protocol version or DNS domain.

**What can proceed independently:** source/release packaging research, systemd unit prototype on disposable non-public test profile, bridge release reproducibility, ASIC firmware field-length testing against the controlled bridge harness, support docs and clean-host generic installation. **What cannot be truthfully completed before P0-03/G1:** public endpoint/seed configuration, public node join E2E, public cross-network rejection receipt, external public operator recruitment and a public launch claim.


## Node CLI/source audit — deployment defaults and why the pilot cannot be repurposed

Inspected current `kaspad/src/args.rs`, `kaspad/src/daemon.rs`, `kaspad/src/main.rs`, and `testnet/pilot/pilot.py`.

### Verified CLI/runtime behavior

- `--appdir` controls the base data directory; the daemon appends a network-specific directory and `datadir`. Logs similarly use the configured logdir or the app directory's network-scoped log path.
- `--listen` is documented to default to all interfaces for P2P. `--rpclisten` defaults to loopback. wRPC Borsh/JSON listeners are separately configurable. A public unit must set P2P exposure intentionally and explicitly bind gRPC/wRPC to loopback/private addresses.
- The daemon creates the UTXO index under the node's network-scoped database path when `--utxoindex` is enabled. This can materially increase disk and file-descriptor needs; do not enable it by default for a P2P-only node unless the chosen operator role needs it.
- The node requests a soft file-descriptor limit of 8192 and warns/fails below a minimum of 4096. A systemd unit must set/verify `LimitNOFILE` accordingly rather than relying on an interactive shell's ulimit.
- The current `--pq-devnet` mode is intentionally isolated: it enforces loopback listeners and explicit peers and rejects non-loopback P2P/RPC/wRPC/external addresses. It is not a public operator profile and must not be used as the basis for public network deployment.
- The pilot passes `--pq-devnet`, `--utxoindex`, `--enable-unsynced-mining`, `--disable-upnp`, `--nodnsseed`, three node-specific appdirs, loopback P2P/RPC/wRPC endpoints and explicit peer links. It is a controlled local multi-node rehearsal, not a template for public node flags.
- Pilot has Python pidfd and process-fingerprint protections, but a normal public node under systemd should be directly owned by systemd; do not wrap it in the pilot's process manager.

### Consequences for the future systemd prototype

A future unit should be generated only from the approved public manifest and the exact candidate CLI. It should:
- run a dedicated unprivileged service user;
- use explicit `--appdir` and `--logdir` outside the immutable release directory;
- set `LimitNOFILE=8192` (then verify actual process limits);
- explicitly configure public P2P listen/advertised address and keep gRPC/wRPC private unless the operator opts into a separately secured RPC role;
- not pass `--pq-devnet`, `--testnet` or inherited Kaspa DNS seed flags for a Qaspa public profile unless the approved profile explicitly defines their correct behavior;
- enable `--utxoindex` only for an optional service/indexing role with measured storage requirements;
- not enable mining in the full-node service;
- use systemd's restart/journal semantics and one process owner;
- fail closed if the manifest identity is missing or does not match the binary's supported profile.

Do not publish a copy-paste unit yet: the public P0-03/G1 identity and seed contract remains open, and public CLI configuration must be reconciled with that owner-approved contract first.

### Updated operator role split

- **P2P Full Node:** kaspad, P2P port, private RPC, no wallet, no PostgreSQL, no UTXO index unless needed, no miner.
- **RPC/Indexer Provider (optional):** node plus explicitly selected UTXO index and Services bundle; separate disk profile and public RPC security policy.
- **Bridge Operator:** existing Rust Bridge, private node RPC, restricted Stratum listener, private/disabled dashboard and metrics.
- **ASIC Owner:** vendor UI/HiveOS settings only when using a trusted bridge; no node or bridge installation required.

This role split is more accurate than a single "Full Node Operator" package that silently enables the UTXO index and application services.


## Final consistency review — decisions after all source inspections

This final reconciliation supersedes earlier exploratory alternatives in this document where they conflict.

### One lifecycle owner: selected default

For a public single-node Linux operator, prototype **systemd directly executing kaspad** and a separate systemd unit for Bridge. Keep the existing pilot as a closed multi-node qualification harness and reuse its tests/patterns (PID identity, lock, safe stop, startup rollback), not its public runtime manager. Do not offer two equally supported supervisor models at launch. Only revisit if a clean-host prototype proves a concrete systemd limitation. This is the least surprising Linux operator model and avoids introducing a resident Qaspa management daemon.

### Role boundary: final

- **P2P Full Node:** kaspad, public P2P only, RPC/wRPC private, no wallet requirement, no indexer/DB, no miner.
- **Bridge Operator:** existing Qaspa Rust Stratum Bridge, separate lifecycle, private node RPC, only intended Stratum listener exposed; dashboard/metrics disabled or loopback/private.
- **ASIC Owner:** existing ASIC UI/Hiveon/vendor fleet tool. No Qaspa package when using an existing trusted bridge.
- **Optional RPC/Indexer Provider:** node plus explicitly enabled UTXO index and the separate Services stack; requires its own capacity, RPC security and storage policy.
- **Pool Operator:** later optional, separate role. Existing TypeScript pool is not yet qualified for public payout/treasury use.

### Release source boundary: final

A canonical tracked `services/release-bundle/` implementation exists on active PR #55 head; it is a controlled full Services/demo bundle, not a node-only public installer. The pilot README's reference to an external Artem bundle/RUNBOOK is not enough to assert provenance of an independently supplied archive. Verify the exact artifact against the tracked #55 source and trusted seal before relying on it. If unsuitable for the public node-only role, extend the existing Qaspa repository's trusted CI/release workflow with the smallest node-only artifact target. Do not create a second release framework and do not turn the Services development Compose stack into a public installer.

### Public network boundary: final

Generic installation mechanics can be rehearsed on a disposable local profile. Public installation, public P2P E2E, seed/bootstrap config and external operator recruitment require the C/N-owned P0-03/G1 public identity/Genesis/bootstrap manifest and the existing launch checklist evidence. The current controlled PQ devnet profile is intentionally loopback-only and is not a public profile. No inherited Kaspa genesis/seeds may be used as Qaspa public identity.

### Miner onboarding boundary: final

Use a short tested setup card, not a custom miner app or Hiveon API integration. Hiveon Custom Miner/Flight Sheet already accepts package URL, algorithm, wallet/worker template, pool URL, password and miner-specific arguments; its docs do not guarantee that a particular ASIC firmware preserves Qaspa's long PQ address. Test the exact model and firmware physically. The Qaspa bridge's username parser expects full PQ payout followed by .worker; never truncate or add dots inside the payout.

### Monitoring boundary: final

Do not add mandatory Prometheus/Grafana/Node Exporter. Use systemd/journal and existing node/Bridge interfaces first. Optional Node Exporter is a single binary if an operator needs host metrics; chain identity/sync status must still come from Qaspa node-specific checks. Current Admin/controller remains team-only and private.

### Final go/no-go criteria

Do not call this operator launch path complete until:
1. canonical public P0-03/G1 manifest and seed inventory are approved;
2. exact node and bridge release artifacts are reproducibly built and their provenance verified;
3. clean supported Linux host install/reboot/upgrade/restore passes;
4. public node identity, RPC privacy, P2P bootstrap and cross-network rejection pass;
5. at least one named ASIC/firmware accepts the complete PQ payout and completes jobs → accepted share → node-accepted block → matured reward → spend;
6. an independent non-author operator rehearses the docs and records exact SHA, artifact digest, resource use and support friction.

The current research PR does not itself satisfy these gates; it is an architecture/reuse decision input. No production readiness is implied.


## Local systemd prototype — syntax verified, runtime not qualified

A disposable systemd unit was authored and checked locally with `systemd-analyze verify` (exit 0). The test used `/usr/bin/sleep infinity` as an inert placeholder executable, not a Qaspa binary. The unit included:
- dedicated static `User=qaspa` / `Group=qaspa`;
- `StateDirectory=qaspa` and `LogsDirectory=qaspa`;
- `LimitNOFILE=8192`;
- `Restart=on-failure`, bounded restart delay and stop timeout;
- `UMask=0077`, `NoNewPrivileges=yes`, `PrivateTmp=yes`, `ProtectHome=yes`, `ProtectSystem=strict`, `RestrictSUIDSGID=yes`, `LockPersonality=yes`.

This proves only that systemd accepts the unit syntax on the available Debian 13/systemd toolchain. It does **not** prove the unit can start kaspad, write RocksDB, open P2P, bind RPC privately, shut down gracefully, reboot, upgrade or restore. The temp unit was removed after verification. No persistent service was installed and no system process was launched.

### Prototype caveats before turning this into a Qaspa unit

- `StateDirectory`/`LogsDirectory` create and own persistent directories for the dedicated service user. Verify the exact kaspad appdir/logdir nesting so systemd does not own a parent directory broader than intended.
- `ProtectSystem=strict` must be tested against RocksDB and any required sockets/temp files. Add `ReadWritePaths` only for a demonstrated write need; do not weaken the sandbox preemptively.
- `User=qaspa` must be created by a transparent installer or package script; no daemon should run as root.
- ExecStart must use the exact approved public profile arguments and an immutable versioned binary path or atomic current symlink. The public identity/bootstrap manifest remains a hard dependency.
- `Restart=on-failure` is process recovery, not chain readiness. Status must separately check identity, RPC, peers and sync.
- Validate graceful SIGTERM and RocksDB close on the actual candidate before choosing `TimeoutStopSec`.

This local syntax check is the only machine-side prototype completed in this environment. Cargo and Docker are not installed and no Qaspa checkout/binary is present, so no native build, daemon startup or container test was possible.


## Implementation backlog proposal — smallest independently shippable slices

Estimates below are planning ranges for a later implementation PR, not measured LOC or delivery commitments. They assume the existing node and Bridge contracts remain stable and that the public P0-03 manifest is supplied by its owner. Complexity, reliability risk and confidence are rated 1–10 (10 = highest complexity/risk/confidence respectively).

| Slice | Deliverable | Indicative scope | Complexity | Reliability risk | Confidence | Dependency / owner |
|---|---|---:|---:|---:|---:|---|
| A. Release provenance | Tracked controlled #55 bundle located; after #55 qualification verify exact artifact/source/digests and public trust root | 0 code; audit only | 2 | 5 | 8 | Artifact owner / release maintainer |
| B. Public profile contract | Immutable manifest schema and approved instance, generated from P0-03 decision | 100–250 LOC if schema is absent | 5 | 10 | 6 | C/N owns identity/genesis/seeds; no inference by installer |
| C. Node-only artifact | Existing CI produces pinned Linux x86_64 kaspad artifact + digest/provenance + compatibility metadata | 100–250 LOC workflow/scripts, only if not already supported | 4 | 7 | 7 | Release maintainer; after A |
| D. systemd package | One unit, service user/state/log directories, install/uninstall/check commands | 150–350 LOC | 5 | 8 | 7 | Node/runtime owner; after B/C |
| E. Preflight/status | Verify OS/arch/disk/ports/manifest/binary digest; report process/RPC/identity/peers/sync separately | 150–300 LOC | 6 | 8 | 6 | Node/runtime owner; exact RPC contract |
| F. Upgrade/recovery | Compatible upgrade guard, backup/restore runbook, reboot/recovery tests | 100–250 LOC + tests | 7 | 9 | 6 | Node/runtime + release maintainer |
| G. Bridge operator package | Same-family Bridge artifact/config, private RPC, Stratum-only exposure, private metrics | 100–250 LOC/config/tests | 6 | 9 | 6 | Bridge owner; after B/C |
| H. ASIC qualification | Setup card + named model/firmware test receipt and mature/spend receipt | Mostly docs/test operations | 4 | 9 | 5 | Miner/ASIC operator with physical device |
| I. Independent rehearsal | Non-author clean-host install, update, restore, ASIC path, support friction | 0–100 LOC harness | 5 | 9 | 5 | Independent operator |

**Recommended order:** A → B → C → D → E → F, then G → H → I. B may proceed as a schema/design draft but must not be populated with public values before owner approval. C/D/E can be rehearsed against a disposable local profile without advertising public network endpoints. G's configuration should use the same immutable compatibility manifest as C, never a separately hand-maintained network profile.

### Explicit stop conditions (avoid wasted implementation)

- If A locates an existing maintained release bundle with a suitable trust model, extend it; do not create a competing release process.
- If A finds only a manually assembled or unverifiable archive, do not elevate it to trusted production input; use the repo's existing CI to publish the smallest signed/checksummed artifact.
- If B is not approved, keep the public installer disabled/fail-closed. Do not hardcode a devnet identity as a temporary default.
- If systemd direct ownership passes clean-host tests, do not build a Qaspa supervisor.
- If an ASIC accepts the existing Stratum protocol and full PQ address, do not build a custom miner agent or Hiveon integration.
- If solo mining satisfies early miner recruitment, do not activate the TypeScript pool merely because its code exists.
- If existing Bridge metrics and journal logs answer operator questions, do not deploy mandatory Prometheus/Grafana.

### Minimum first cohort metrics

Track only metrics that change a launch decision:
- node install completion and time-to-first-valid-peer;
- time-to-identity-verified and time-to-sync;
- restart/reboot recovery success and data continuity;
- operator support interventions per install;
- ASIC model/firmware and full payout field acceptance;
- fresh-job latency, accepted/stale share ratio and block submission outcome;
- time from block acceptance to mature/spendable reward;
- count of independent operators and network failure domains.

Do not collect wallet secrets, private keys, seed phrases, device passwords or full environment dumps. Ask for sanitized logs and exact binary/profile digests only.


### Repeated local verification and security-score caveat

Repeated the disposable unit check in the current Debian 13 container with systemd 257.9: `systemd-analyze verify` returned exit 0. Then ran `systemd-analyze security --offline=yes` against the same non-production placeholder unit. It reported an overall exposure level of **8.1 EXPOSED** and highlighted missing syscall filters and IP address allow-listing among other controls. This is a useful warning against treating the initial unit as hardened. Do not blindly add `SystemCallFilter`/`IPAddressDeny` to a node unit: first observe kaspad's actual syscall/network needs, then add the narrowest compatible controls and repeat node E2E. The placeholder unit was temporary and removed; no service was installed or started.


## Follow-up verification: tracked release bundle located on active PR #55

The earlier path search used `master` and returned 404 for `services/release-bundle/*`. That was incomplete because the bundle is introduced on active PR #55, whose exact head is `a49c71100ba3a8f959cb23f3eb45222132496812`. Re-fetched the exact files from `refs/pull/55/head`: `README.md`, `RUNBOOK.md`, `release.py`, `ops.sh`, `test_pilot.py`, `test_runbook_steps.py`, and `PILOT.md`.

Confirmed details:
- `release.py` documents `build`, `generate`, `verify`, `compare`; standard-library verifier; manifest schema `qaspa.services.release-bundle.v1`; closed-set `artifact-inputs.sha256`; canonical profile source digests; service DB schema compatibility; source tree archives; and bundled `kaspad`, `kaspa-cli`, `miner-agent`, `stratum-bridge`, API, Explorer, migrations, Indexer and Socket.
- `RUNBOOK.md` explicitly says controlled `pq-devnet-1`, Linux x86_64, not public Testnet/Mainnet. It says human end-to-end run by a non-author is NOT RUN; only literal automated CI execution exists.
- `release.py` sets `RELEASE_CLASS = development`, `SUPPORTED_FEATURES = frozenset()` and comments that no public Qaspa profile exists yet (P0-03/G1).
- `ops.sh` defaults to `--pq-devnet`, `--utxoindex`, `--enable-unsynced-mining`, `--nodnsseed` and loopback endpoints. Those flags are intentionally controlled-demo behavior and must not be reused for public node service.
- `PILOT.md` says the C/N launcher owns three node processes; Services pilot does not start/stop/write nodes, and its CI harness stands in for the launcher.
- `test_runbook_steps.py` tests the exact runbook extraction and safety; recent PR #55 comments additionally document the trust-ordering issue around unlisted Python modules, requiring rejection before any verifier code runs and isolated Python invocation.

**Corrected reuse recommendation:** reuse this existing release bundle's artifact integrity, provenance, preflight and runbook test patterns after #55 qualifies. Keep the full Services bundle for the shared controlled pilot. Add node-only package as a distinct output/profile inside the same release workflow, only after the public manifest exists. The research must no longer say that the bundle path is absent; it is absent from baseline master but exists on active #55 head.

**11 Dec exact-head follow-up:** #55 `3adbc686f8bc3d76a17cda35f40c4457358cd043` still contains the tracked bundle README (`62a4eebb0e11e84228b997a3cc98c6a5c91754e3`), `release.py` (`63d453c63581141326c8f6162db81eff94c974f7`) and CI workflow (`de98fc46e4cb664ded3deeec0456d641d8bec1a4`). GitHub reports successful controlled bundle run [48743849673](https://github.com/qaspa-org/qaspa/actions/runs/48743849673). The source explicitly sets `RELEASE_CLASS = "development"`, uses locked builds, and binds a closed artifact SHA-256 set. The CI seal is a controlled-artifact integrity anchor, not evidence of an independently distributed public signing root. #55 remains Draft with an unresolved RPC identity race; the public P0-03/G1 manifest and authenticated publication remain open. No new operator implementation or public release authorization follows from this source audit.

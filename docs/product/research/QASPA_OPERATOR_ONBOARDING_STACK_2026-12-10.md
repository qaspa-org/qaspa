# Qaspa operator onboarding: reuse-first stack and launch path

**Status:** research / architecture proposal only. No implementation authorization is implied.
**Baseline inspected:** master candidate `fc4da52ad2c1c1f696de4edec970ddd76a36c84c`; existing Qaspa pilot, Stratum bridge, Docker Compose, Admin, Services release/runbook, and Public Testnet readiness plan.
**Decision sought:** approve a minimal operator experience for independent full nodes and ASIC miners without building a new platform.

## Executive recommendation

Build a **thin, native-Linux-first Qaspa Operator Kit around the existing Qaspa binaries and contracts**. Reuse:

- `kaspad` as the node and its existing CLI/RPC, with Qaspa's selected public profile supplied by C/N.
- `testnet/pilot` as the starting process lifecycle implementation and tested identity-aware node/miner orchestration, not as a second general daemon framework.
- `stratum-bridge` already in this repository as the ASIC compatibility boundary; keep its node connection local/private and expose only the Stratum listener required by the miner.
- `miner-agent` for software mining/bootstrap/diagnostics, not as an ASIC miner replacement.
- `kaspa-cli` and the existing PQ wallet flow for payout-address creation and covered-key/backup custody.
- `services/release-bundle` as the existing artifact, preflight, install, upgrade, backup and operator-runbook source.
- `testnet/admin_flutter` controller/Admin for optional read-only monitoring; do not make it a prerequisite for node or miner operation.
- Existing Docker Compose only as a **local/demo/quick evaluation profile**, not the recommended production full-node/ASIC host runtime.

Do not build a new web control plane, node supervisor, wallet manager, indexer, explorer, pool, remote fleet manager or Kubernetes layer. Do not make Docker, PostgreSQL, Services or Admin mandatory for a standalone node or ASIC miner.

The key deliverable is not a new daemon: it is a **small, versioned, verified release bundle plus one role-specific setup/check/run/upgrade/recovery workflow and tested docs**. Keep persistent data outside the replaceable bundle. Keep node RPC and wallet endpoints private. Never execute an unverified `curl | sh` installer as root.

## Why two role-specific paths

### Full-node operator

The operator needs:
1. a signed/checksummed compatible Qaspa node release and manifest;
2. a dedicated unprivileged service account and persistent data directory;
3. the exact approved network profile, Genesis/Chain ID, P2P/bootstrap configuration and storage mode;
4. P2P reachability and identity/sync checks;
5. systemd lifecycle/restart policy, bounded logs and resource guidance;
6. safe in-place compatible upgrade, explicit incompatible-upgrade warning, backup/restore and rollback guidance;
7. an optional local Admin/Grafana view, not an exposed unauthenticated RPC.

They do **not** need Services/PostgreSQL/Explorer to validate or relay the network. A node operator should be able to run a useful node without running a public RPC service. Public RPC exposure, UTXO indexing and archival/history service are separate opt-in roles with separate resource and security requirements.

### ASIC miner operator

The miner needs:
1. a covered PQ payout address and the wallet/backup workflow;
2. an approved, reachable Stratum endpoint and device-compatible difficulty/port;
3. simple ASIC vendor-neutral fields: URL, username/address.worker, password placeholder if required;
4. a connection/job/share diagnostic and a way to distinguish accepted shares from node-accepted blocks and matured/spendable reward;
5. reconnect/failover instructions and support for device firmware quirks;
6. a small operator page/dashboard or bridge's existing metrics—not the full Admin stack.

The miner should **not** need to install a full node, PostgreSQL, indexer, Explorer or Qaspa Admin if connecting to a separately operated bridge/pool. For solo mining, it can point to an operator-provided bridge. If the miner wants to self-host, the documented advanced path is node + bridge + ASIC.

## Proposed minimal architecture

```
FULL NODE HOST (native Linux, recommended)
  release manifest + pinned binaries
  systemd -> kaspad
  persistent /var/lib/qaspa/<network>/...
  private RPC (loopback or private network)
  public P2P listener (only approved ports)
  optional node exporter / existing metrics
  optional Admin/controller (read-only, private)

ASIC HOST / MINER SITE
  ASIC firmware UI
    -> Stratum TCP (restricted firewall)
      -> existing Qaspa stratum-bridge
        -> private gRPC to local/remote Qaspa node
  bridge's existing Prometheus metrics/dashboard
  miner's own telemetry (where available)

OPTIONAL SERVICES HOST (separate role)
  existing Indexer -> PostgreSQL -> API/Socket.IO -> Explorer
  existing release bundle + runbook
  Admin reads existing health/metrics; it does not own lifecycle
```

**Important trust boundary:** Stratum is not a public RPC endpoint. Never expose node gRPC/wallet Borsh or admin mutation APIs to the internet for miner connectivity. Only expose the chosen Stratum TCP listener, with firewall restriction and an explicit transport/authentication decision. The public network's seed/bootstrap and advertised node endpoints are C/N-owned and must come from the approved manifest—not copied from devnet defaults.

### Control-plane choice

- **systemd + native binaries:** recommended for persistent independent Linux node and bridge operators. Native processes avoid container/network/storage indirection and fit the existing Linux x86_64 qualification target. The current pilot already uses pidfd-safe process identity and persistent state, but systemd should own host boot/service supervision for the public operator installation; do not run two supervisors over the same processes.
- **Docker Compose:** keep for local development, demo stacks and a one-command disposable evaluation. It is already present, but its current devnet compose is not a public operator deployment: it has fixed development profile, dev credentials, a privileged controller/Docker socket mount, local-only port mappings and multiple demo services. Do not publish it as a production template unchanged.
- **Kubernetes/Helm/Ansible/Terraform:** do not introduce for first Testnet. These add a platform and operational learning curve before there is a demonstrated multi-host fleet need. Ansible may be a later optional automation wrapper around the same pinned artifacts/systemd unit, not a new runtime architecture.
- **Desktop app/Kaspa NG:** do not fork or adopt as the Qaspa operator product. Kaspa NG is a Kaspa-specific wallet/node/visualizer app, not a headless Qaspa fleet deployer or ASIC onboarding system. Reuse concepts, not its application or network identity assumptions.

## Existing Qaspa component fit

| Existing component | Reuse decision | What it should own | Do not make it own |
|---|---|---|---|
| `testnet/pilot/pilot.py` | Reuse lifecycle and safety patterns; narrow/extend only after ownership coordination | Existing closed pilot's nodes/miners, process identity, status and logs | New public-network profile, long-term multi-role supervisor, remote fleet API |
| `services/release-bundle` | Reuse as release/install/update source | Verified artifact, manifest, preflight, clean install, supported Services recovery/runbook | Node consensus config or second launcher |
| `kaspad` | Reuse | Consensus, P2P, RPC, persistence, sync | Qaspa-specific external deployment control plane |
| `bridge/stratum-bridge` | Reuse | ASIC Stratum protocol compatibility, jobs/shares, node submission, metrics/dashboard | Pool accounting, wallet custody, public RPC proxy |
| `miner-agent` | Reuse selectively | Software miner, controlled bootstrap, node/PoW diagnostics | ASIC firmware driver or pool |
| `kaspa-cli` / PQ Wallet | Reuse | PQ payout, key allocation, backup/restore, wallet status | Node process supervisor |
| `testnet/controller` + Admin | Reuse as optional private monitoring | Read-only node/miner/DAG/Services status | Mandatory dependency, internet-facing fleet control, wallet key handling |
| Existing Compose | Keep for local/demo | Repeatable dev/test multi-service topology | Default persistent public node/ASIC install |

### Existing gaps worth solving

1. The pilot is explicitly a closed three-node/two-software-miner single-server environment, not yet the public single-node operator installer. It expects Linux x86_64, Python 3.11, pidfd, a preverified binary directory and a JSON config; docs currently require a source checkout path for the shell wrapper.
2. The pilot and Services runbook have separate lifecycle ownership and explicitly warn not to run their node/mine/stop commands over each other's processes. Preserve this separation.
3. The bridge guide is currently a controlled PQ solo-mining recipe. It requires the full 70-character PQ payout address, private node gRPC, a Stratum LAN listener and a device-specific qualification receipt. It is not yet a public ASIC onboarding wizard.
4. The Admin controller currently reads pilot endpoints through `pilot status --json`; this is a good single-source-of-truth pattern. Keep Admin optional and read-only for external node operators.
5. The current Compose devnet contains development-only configuration and should not be promoted as-is.
6. Public Testnet profile/genesis/seeds, network identity, actual advertised endpoints and physical ASIC qualification remain C/N/integration inputs. Operator packaging must consume them, not invent them.

## Reuse research: Kaspa ecosystem

Research was performed across upstream Rusty Kaspa release/docs, Kaspa's official build page, Kaspa NG/kHOST, community Stratum adapters, HiveOS miner instructions and Prometheus/Grafana examples. Findings below are references and design patterns, not claims that these projects are Qaspa-compatible.

### 1. kHOST — strongest existing node-deployment pattern

Repository: https://github.com/aspectron/khost
Docs: https://kaspa.aspectron.org/rpc/khost.html

kHOST is a Linux deployment automation tool for Rusty Kaspa nodes. It builds/deploys nodes, configures systemd and NGINX RPC reverse proxy, and is used by Kaspa Public Node Network contributors. It documents a simple CLI install path (`cargo install khost`) and warns that it replaces its own node configuration and may reuse existing data directories.

**What to borrow:** the operator experience (one CLI, dedicated service account, systemd, standard config, repeatable update) and explicit ownership of node service lifecycle.

**What not to adopt blindly:** kHOST targets Kaspa's current network and upstream origins/config. It is not Qaspa profile-aware; its default upstream origins are its own `aspectron/*` set. Do not point it at Qaspa, copy its network constants, or allow it to replace existing Qaspa config/data without a source audit and explicit compatibility design. Best choice: implement only the small required lifecycle wrapper using our already qualified Qaspa artifacts, rather than fork kHOST.

### 2. Rusty Kaspa official Stratum Bridge — reuse directly

Docs: https://github.com/kaspanet/rusty-kaspa/blob/master/bridge/docs/README.md
Upstream: https://github.com/kaspanet/rusty-kaspa

The upstream bridge supports external-node mode, configurable Stratum listeners, per-instance Prometheus ports, worker/share/block statistics, optional web dashboard and miner compatibility notes for IceRiver, Bitmain, BzMiner and Goldshell. The upstream documentation also calls the bridge beta and documents dashboard/API configuration and metrics.

Qaspa already has its own bridge/docs and bridge code. Reuse this implementation and qualify it against Qaspa's actual payout address, identity and physical ASIC/firmware. Do not introduce a separate Go/Python bridge or pool. Audit upstream release changes for security fixes and selectively sync via the repository's established upstream process; never replace Qaspa PQ identity/payout handling with Kaspa assumptions.

### 3. HiveOS and ASIC vendor setup — do not build ASIC firmware integrations

Kaspa's community mining wiki and lolMiner HiveOS guide show the operator's familiar flow: select algorithm/miner, set pool URL, wallet/worker and password, then save the flight sheet. ASIC vendor setup similarly uses Stratum URL, worker/address and a placeholder password.

**What this means for Qaspa:** we should publish a tested device profile/template and a 1-page setup guide for each verified model/firmware. The ASIC's own UI/HiveOS should remain the miner manager. We only provide a compatible Stratum endpoint and clear worker/payout format. Do not build a Qaspa ASIC control panel or agent that reaches into vendor firmware.

References:
- https://wiki.kaspa.org/mining
- https://github.com/Lolliedieb/lolMiner-releases/wiki/Guide-KStratum-in-HiveOS-%28Kaspa-Mining-directly-to-a-Node%29
- https://github.com/k9crypto/kaspa-stratum-bridge

### 4. Kaspa NG and deprecated KDX — reference only, not operator stack

Kaspa NG is a cross-platform desktop app incorporating a Rusty Kaspa node, wallet, CLI and DAG visualizer; KDX is deprecated in favour of Kaspa NG. These are useful examples of an integrated desktop experience, but they solve a desktop-wallet/node UX, not headless server operations, remote node hosting, Qaspa identity or ASIC site setup.

References:
- https://github.com/aspectron/kaspa-ng
- https://kdx.app/

### 5. Monitoring: reuse Prometheus/Grafana patterns only if existing bridge/Admin metrics are insufficient

The upstream Stratum Bridge already has Prometheus metrics and a dashboard. Kaspa community examples use a Prometheus exporter and Grafana dashboard for node sync, block age, peers, RPC and resource health. Linux Node Exporter provides host CPU/memory/disk/network metrics.

**Recommendation:** first expose/use existing bridge metrics and Qaspa controller/Admin data. Add Node Exporter only if operators need host resource monitoring beyond that. Do not deploy Prometheus + Grafana + Alertmanager as a mandatory stack for every hobbyist node. For a small operator, a CLI `status` and logs plus optional Grafana dashboard is enough.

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

Reference: https://www.kaspa.org/build

## Recommended deliverables and order

No new PR should compete with current #55/#73 work. First close the current owners' work and use this research as the design input for a bounded next slice.

### Phase 0 — finish current critical work

- #55 Services: fix all material findings, reconcile latest master, exact-head integrated E2E/release checks.
- #73 Admin: complete Flutter/runtime qualification and independent review; keep watch-only and optional.
- Consume the already merged Wallet #58 and current combined controlled-profile evidence; do not duplicate wallet/mining work.

### Phase 1 — smallest useful operator install (Full Node)

**Proposed scope:** existing Qaspa release bundle + a small native Linux installer/CLI wrapper or documented commands + systemd unit + approved profile manifest.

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

1. Rusty Kaspa repository and releases: https://github.com/kaspanet/rusty-kaspa and https://github.com/kaspanet/rusty-kaspa/releases
2. Official Kaspa build/node quickstart: https://www.kaspa.org/build
3. kHOST deployment tool: https://github.com/aspectron/khost and https://kaspa.aspectron.org/rpc/khost.html
4. Kaspa NG: https://github.com/aspectron/kaspa-ng; KDX deprecation: https://kdx.app/
5. Upstream Stratum Bridge docs: https://github.com/kaspanet/rusty-kaspa/blob/master/bridge/docs/README.md
6. Kaspa mining wiki: https://wiki.kaspa.org/mining
7. HiveOS/KStratum setup: https://github.com/Lolliedieb/lolMiner-releases/wiki/Guide-KStratum-in-HiveOS-%28Kaspa-Mining-directly-to-a-Node%29
8. Community Stratum adapter: https://github.com/k9crypto/kaspa-stratum-bridge
9. Grafana Kaspa dashboard: https://grafana.com/grafana/dashboards/23835-kaspa-node-monitoring-dashboard/
10. Prometheus Node Exporter: https://grafana.com/oss/prometheus/exporters/node-exporter/

Kaspa ecosystem tools are not assumed Qaspa-compatible. All binaries, configs, identity, payout handling and upgrade compatibility must be tested against Qaspa's exact candidate and public Testnet manifest.

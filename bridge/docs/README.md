# Qaspa Stratum Bridge Beta

Keep Qaspa bridge reports and sanitized qualification evidence in this repository.

## Controlled PQ solo mining

This recipe uses the existing `pq-devnet-1` development profile, ordinary
kHeavyHash work and an external node. It does not define a public testnet or a
public mining endpoint. The commands and configuration are derived from the
current source; a physical device run is still required for P2-06/G5. Software
mining and automated bridge tests do not qualify a hardware model or firmware.

### 1. Pin the artifacts and covered payout

Use one reviewed checkout for the node, bridge and bootstrap miner. From its root,
build the existing binaries and independently check the development identity:

```bash
cargo build --release --locked -p kaspad -p kaspa-stratum-bridge -p miner-agent \
  --bin kaspad --bin stratum-bridge --bin miner-agent
python3 testing/fixtures/pq_genesis_reference.py
git rev-parse HEAD
sha256sum target/release/kaspad target/release/stratum-bridge target/release/miner-agent
export QASPA_SOLO_DIR="$(mktemp -d "${TMPDIR:-/tmp}/qaspa-solo.XXXXXX")"
printf 'Run directory: %s\n' "$QASPA_SOLO_DIR"
```

These commands use Cargo's default `target` directory; use the corresponding
binary paths if your build sets `CARGO_TARGET_DIR`. Record the source SHA, any
local patch, Rust/build options and binary hashes with the run. Preserve the run
directory. In each terminal below, work from the same checkout and export
`QASPA_SOLO_DIR` to the printed absolute path.

The checked values come from
[`pq_genesis_reference.py`](../../testing/fixtures/pq_genesis_reference.py) and
[`genesis.rs`](../../consensus/core/src/config/genesis.rs):

| Field | Development value |
| --- | --- |
| Profile | `pq-devnet-1` |
| Chain ID | `3962d65b2902aa871b0bafee60a579b2e9bc1b2c1736d93ecb46fd72cf494f9d` |
| Genesis hash | `1975a83480fb493e8dc0af0a3aea4d9855e59c3269910c9faef6db1d08986cf8` |
| Payment contract | Version 1, compact PQ payout |
| Address | 70-character Bech32m, HRP `qaspa-dev1`; complete text starts `qaspa-dev11` |

Obtain the payout from the Wallet owner's durably committed, independently
verified backup-covered payout reservation. Retain the public payout, batch
digest and backup digest as the handoff. The
[existing H2 fixture](../../testing/fixtures/pq_mining_h2_payout.json) demonstrates
the receipt format; its address is not a destination for a new operator's funds.
Keep private keys, backup contents/passwords and device management credentials
out of the bridge configuration and shared logs.

### 2. Start the isolated node

Terminal A:

```bash
./target/release/kaspad --pq-devnet --appdir "$QASPA_SOLO_DIR/node" \
  --utxoindex --enable-unsynced-mining \
  --rpclisten=127.0.0.1:16110 --rpclisten-borsh=127.0.0.1:17110 \
  --listen=127.0.0.1:16111 --disable-upnp --nodnsseed --outpeers=0 \
  2>&1 | tee "$QASPA_SOLO_DIR/node.log"
```

Wait for the RPC listener to start. The separate app directory retains this
profile's database and identity marker. Reuse it on restart. A profile/database
mismatch is a stop condition to investigate; do not remove the marker or reset
the database to make an incompatible identity start. The loopback Borsh endpoint
is available to the ordinary PQ wallet; the bridge uses gRPC. Node arguments are
defined in [`args.rs`](../../kaspad/src/args.rs).

### 3. Configure the external bridge

In Terminal B, save this exact flat YAML configuration:

```bash
cat > "$QASPA_SOLO_DIR/bridge.yaml" <<'YAML'
kaspad_address: "127.0.0.1:16110"
expected_pq_identity:
  chain_id: "3962d65b2902aa871b0bafee60a579b2e9bc1b2c1736d93ecb46fd72cf494f9d"
  genesis_hash: "1975a83480fb493e8dc0af0a3aea4d9855e59c3269910c9faef6db1d08986cf8"
block_wait_time: 1000
print_stats: true
log_to_file: false
health_check_port: ""
web_dashboard_port: ""
var_diff: false
var_diff_stats: false
pow2_clamp: false
extranonce_size: 2
coinbase_tag_suffix: "qaspa-solo"
instances:
  - stratum_port: "127.0.0.1:5555"
    min_share_diff: 2048
    prom_port: ""
YAML
./target/release/stratum-bridge --config "$QASPA_SOLO_DIR/bridge.yaml" \
  --node-mode external 2>&1 | tee "$QASPA_SOLO_DIR/bridge.log"
```

The schema is [`app_config.rs`](../src/app_config.rs): global fields are at the
top level, with no `global:` wrapper. `expected_pq_identity` contains exactly
`chain_id` and `genesis_hash`, supplied by the operator from the checked manifest.
Do not replace them with values learned from an unverified RPC endpoint. An
identity mismatch must stop job service. `--node-mode external` is a CLI option;
`--testnet` selects an inherited network and is not the PQ profile.

Port `5555` is the configured Stratum listener. Fixed share difficulty `2048`
matches that port's existing sample setting; record and tune it for the selected
device's rate. Share difficulty does not change the consensus block target.
Device protocol detection and nonce/extranonce handling still need qualification
on the exact firmware. The dashboard, health and metrics listeners are disabled
in this recipe.

### 4. Bootstrap a fresh tip, then connect the device

The bridge waits for the node's sync status before opening Stratum. A fresh
database begins at the fixed genesis timestamp. `--enable-unsynced-mining`
permits local RPC block submission but does not make that timestamp recent.
Use the repository's existing software miner to advance this isolated chain
with ordinary PoW; the bridge's internal miner starts after the sync wait and
cannot bootstrap it.

In Terminal C, enter the complete covered payout from step 1 and run:

```bash
read -r -p 'Complete covered PQ payout address: ' QASPA_PAYOUT
./target/release/miner-agent --mining-mode solo \
  --node-url grpc://127.0.0.1:16110 --payout-address "$QASPA_PAYOUT" \
  --threads 2 --target-bps 1 --stats-port 0 --extra-data qaspa-solo-bootstrap \
  2>&1 | tee "$QASPA_SOLO_DIR/bootstrap.log"
```

Wait for accepted bootstrap blocks and the bridge log
`Node is synced, starting stratum listeners`. Stop the bootstrap miner with
Ctrl+C before collecting physical ASIC evidence, and record the boundary
block/DAA score. Bootstrap blocks and their rewards are software evidence.
If the tip becomes stale after a long pause, repeat this bootstrap step and
record a new boundary. Keep its rewards distinguishable from device rewards.

A separate physical device cannot reach the default loopback Stratum listener.
For the authorized local device run, stop the bridge and relaunch it with
`--stratum-port "${QASPA_BRIDGE_LAN_IP}:5555"`, where
`QASPA_BRIDGE_LAN_IP` is the bridge host's actual private LAN address. Keep the
node endpoints on loopback and restrict access to that Stratum listener to the
test device. Record the override alongside the YAML. A bare `:5555` binds all
interfaces, so use the explicit address.

| Device field | Value for this run |
| --- | --- |
| Pool/server | `stratum+tcp://<bridge-private-LAN-IP>:5555`, or host and port separately if required by the firmware |
| Username | The complete 70-character covered payout, optionally followed by `.worker01` |
| Password, if the protocol UI requires one | A non-secret placeholder such as `x`; no wallet or management password |

There is no `kaspa:` prefix or colon in this PQ address. Verify the saved device
username and bridge-parsed destination match the full Wallet handoff. If the
firmware cannot retain the complete address plus worker suffix, remove the
optional suffix and retest. If the address itself does not fit, record the
firmware limitation and stop: the current configuration has no reviewed payout
mapping to substitute for it. Never truncate the address. See the exact
[payment/address contract](../../docs/protocol/PQ_PAYMENT_V1.md).

### 5. Produce the physical-device receipt

Follow [P2-05/P2-06](../../docs/product/phases/PHASE_2_MINING_NETWORK.md) and keep
one sanitized receipt for the exact artifact/device combination. A software
test result is recorded separately. These instructions do not evidence a device
run: start an unexecuted hardware receipt with **NOT RUN**, then record actual
pass/fail/pending observations as the work proceeds.

1. Record UTC run times, source SHA, node/bridge/wallet binary hashes and build
   features; device model, firmware version and firmware hash if available;
   selected protocol, rate/difficulty/nonce settings; effective bridge CLI/YAML;
   profile, Chain ID, genesis hash and full covered payout. Retain only public
   custody evidence, not keys, backups or credentials.
2. With the software bootstrap miner stopped, trace a device job and its
   submission to the exact node-accepted block hash. Record protocol-valid share,
   node submission outcome and accepted reward as distinct observations. Resolve
   any lost response against that same block identity; duplicate submission must
   not create a second receipt. A dashboard share count is insufficient.
3. Query authoritative accepted-state/UTXO data for the intended payout. Record
   reward transaction ID and output index, amount in atomic units, script/version,
   actual UTXO `block_daa_score`, `is_coinbase`, and the observation checkpoint.
   Identify the device's reward separately from bootstrap outputs and later
   aggregate coinbases. Use the source/reward acceptance contract in
   [CHAIN_ACCOUNTING](../../docs/product/details/CHAIN_ACCOUNTING.md).
4. Continue device mining until the relevant reward is mature, then spend that
   exact reward through the ordinary PQ wallet. For this development profile,
   [`coinbase_maturity`](../../consensus/core/src/config/params.rs) is 10 DAA-score
   units: validation requires `entry.block_daa_score + 10 <= pov_daa_score`.
   Record the actual entry and validation scores, spend transaction ID, accepted
   inclusion, input disappearance and destination/change outputs. A containing
   header score, elapsed time or mempool presence alone does not prove maturity
   or acceptance.
5. Start a second node with a separate directory on the same host, connect only
   to the first node, and verify the same accepted spend and UTXO checkpoint:

   ```bash
   ./target/release/kaspad --pq-devnet --appdir "$QASPA_SOLO_DIR/peer" \
     --utxoindex --rpclisten=127.0.0.1:16112 --listen=127.0.0.1:16113 \
     --connect=127.0.0.1:16111 --disable-upnp --nodnsseed --outpeers=0 \
     2>&1 | tee "$QASPA_SOLO_DIR/peer.log"
   ```

   Pass the public block/transaction/outpoint/checkpoint identifiers to the
   Phase 3 explorer owner and preserve its accepted-state comparison. An
   unavailable explorer check remains pending in the receipt.
6. Restart the device and bridge with the same covered payout. Also exercise a
   node stop/restart using the retained app directory. Record interruption,
   reconnect, identity verification and fresh work, and trace another accepted
   device block. Account for stale jobs and duplicate submissions by their
   original identities. Do not replace accounts or keys to make reconnection
   work. End with clean shutdown of the device's mining session, bridge and nodes.
7. Preserve sanitized logs, effective configuration, binary/config/log SHA-256
   hashes and every observation's pass/fail/pending status. The receipt qualifies
   only the named device/firmware and artifact set. G5 needs accepted hardware
   work, its mature PQ reward and a valid accepted spend; a connected device or
   accepted software share cannot close it.

### Closed three-node software pilot: C/N handoff to Services

The approved closed pilot keeps three persistent node directories on one host.
Unavailable ASIC hardware leaves P2-06/G5 **NOT RUN** without blocking this pilot.
Services #55 owns `services/release-bundle/ops.sh` and `RUNBOOK.md`; reuse its helpers
after verified-bundle setup with `QASPA_HOME` configured. This layout replaces the
standalone `16110` recipe: use `16610` consistently for miner, Services and bridge
`kaspad_address` (or `--kaspad-address`), keeping all consumers on the same node.

| Node | Persistent app directory | Loopback gRPC / P2P / Borsh |
| --- | --- | --- |
| Primary | `$QASPA_HOME/node` | `16610` / `16611` / `17610` |
| Peer 2 | `$QASPA_HOME/node-2` | `16620` / `16621` / disabled |
| Peer 3 | `$QASPA_HOME/node-3` | `16630` / `16631` / disabled |

```bash
. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"
start_service kaspad "$QASPA_HOME" "$B/built-cli/kaspad" "${NODE_ARGS[@]}"
for QASPA_NODE in 2 3; do
  start_service "kaspad-$QASPA_NODE" "$QASPA_HOME" "$B/built-cli/kaspad" \
    --pq-devnet --utxoindex --appdir="$QASPA_HOME/node-$QASPA_NODE" \
    --rpclisten="127.0.0.1:166${QASPA_NODE}0" --listen="127.0.0.1:166${QASPA_NODE}1" \
    --connect="$NODE_P2P" --disable-upnp --nodnsseed --outpeers=0
done
for QASPA_PILOT_RPC in 127.0.0.1:16610 127.0.0.1:16620 127.0.0.1:16630; do
  (cd "$B/services/indexer" && INDEXER_LIVE_RPC="$QASPA_PILOT_RPC" "$PY_INDEXER" -c \
    'from tests.live_check import rpc; print({q: rpc(q+"Request") for q in ("getServerInfo", "getConnectedPeerInfo", "getBlockDagInfo")})')
done
```

Before mining, retain a paused RPC checkpoint: all nodes must report the manifest
Chain ID/genesis, same sink/virtual DAA and loopback star peers (primary 2, others 1).
Repeat until these checks hold; fresh genesis may be unsynced. Run Services' live
preflight, then start the existing miner with the covered `QASPA_PAYOUT` from step 1:

```bash
start_service miner "$QASPA_HOME" "$B/built-cli/miner-agent" \
  --node-url "grpc://$NODE_RPC" --payout-address "$QASPA_PAYOUT" \
  --threads 2 --target-bps 1 --stats-port 0
```

Stop `miner` with `stop_service miner` before bridge/Services shutdown in runbook
order, then run `stop_service kaspad-3`, `stop_service kaspad-2`, `stop_service kaspad`.
Confirm each stop; preserve appdirs/logs. Normal restart reuses directories,
identity, payout and Services DB; repeat RPC/peer/preflight checks before mining.
A chain reset requires separate W/S coordination for wallet funds, index/cursor
and backups. C/N hands off accepted checkpoint/reward/spend IDs; S owns the runbook.
Remote-server deployment remains pending.

## Inherited bridge interface reference

The remaining examples document general bridge interfaces. Their inherited
network flags, default configuration and classical `kaspa:`/`kaspatest:` payouts
are not the controlled PQ recipe; use the pinned identity and full PQ payout
above when running `--pq-devnet`.

This repository contains a standalone Stratum bridge binary at:

`bridge`

The bridge can run against:

- **External** node (you run `kaspad` yourself)
- **In-process** node (the bridge starts `kaspad` in the same process)


### Running from a release

If you are running from GitHub Releases (without `cargo run`):

1. Download and extract the release archive for your OS.
2. Prepare a config file (for example `bridge/config.yaml` from this repository).
3. Run the bridge binary directly (in-process mode first):

```bash
# Linux/macOS
./stratum-bridge --config bridge/config.yaml --node-mode inprocess -- --utxoindex --rpclisten=127.0.0.1:16110

# Windows (PowerShell)
.\stratum-bridge.exe --config bridge/config.yaml --node-mode inprocess -- --utxoindex --rpclisten=127.0.0.1:16110
```

Then run in external mode:

```bash
./stratum-bridge --config bridge/config.yaml --node-mode external
```

### CLI Help

For detailed command-line options:

```bash
cargo run --release --bin stratum-bridge -- --help
```

This will show all available bridge options and guidance for kaspad arguments.

### Default config / ports

The sample configuration file is:

`bridge/config.yaml`

**Note:** If no config file is found, the bridge uses code defaults:
- Default `kaspad_address`: `localhost:16110` (code default) or `127.0.0.1:16110` (as in `config.yaml`)
- Default `node_mode`: `inprocess` (if `--node-mode` is not specified)
- Default `web_dashboard_port`: empty (dashboard disabled unless configured)

The sample `config.yaml` exposes these Stratum ports:

Each instance also sets a `prom_port`, which is a per-instance Prometheus HTTP endpoint.  
Scrape format: `http://<bridge_host>:<prom_port>/metrics`.

| Port | Purpose |
| --- | --- |
| `:5559` | Stratum listener for very low-difficulty workers (`min_share_diff: 4`), with metrics on Prometheus `:2118`. |
| `:5560` | Stratum listener for low-difficulty workers (`min_share_diff: 512`), with metrics on Prometheus `:2119`. |
| `:5561` | Stratum listener for medium-difficulty workers (`min_share_diff: 1024`), with metrics on Prometheus `:2120`. |
| `:5555` | Stratum listener for higher-difficulty workers (`min_share_diff: 2048`), with metrics on Prometheus `:2114`. |
| `:5556` | Stratum listener for higher-difficulty workers (`min_share_diff: 4096`), with metrics on Prometheus `:2115`. |
| `:5557` | Stratum listener for high-difficulty workers (`min_share_diff: 8192`), with metrics on Prometheus `:2116`. |
| `:5558` | Stratum listener for highest-difficulty workers (`min_share_diff: 16384`), with metrics on Prometheus `:2117`. |

### Run (in-process node, default)

If `--node-mode` is not specified, the bridge defaults to **in-process** mode.

Minimal run (sane defaults, no config file):

```bash
cargo run --bin stratum-bridge --release
```

Run in-process with explicit config and kaspad args:

```bash
cargo run -p kaspa-stratum-bridge --release --bin stratum-bridge -- --config bridge/config.yaml --node-mode inprocess -- --utxoindex --rpclisten=127.0.0.1:16110
```

**Important:** Use `--` separator before kaspad arguments. Arguments starting with hyphens must come after the `--` separator.

**Examples:**
```bash
# ✓ Correct - bridge args first, then --, then kaspad args
cargo run --release --bin stratum-bridge -- --config config.yaml --node-mode inprocess -- --utxoindex --rpclisten=127.0.0.1:16110

# ✗ Incorrect - will show error message
cargo run --release --bin stratum-bridge -- --rpclisten=127.0.0.1:16110 --config config.yaml --node-mode inprocess
# Error: tip: to pass '--rpclisten' as a value, use '-- --rpclisten'
```

**Note:** In-process mode uses a separate app directory by default to avoid RocksDB lock conflicts with an existing `kaspad`.

If you want to override it, pass `--appdir` to the bridge (before the `--` separator):

```bash
cargo run --release --bin stratum-bridge -- --config bridge/config.yaml --node-mode inprocess --appdir "C:\path\to\custom\datadir" -- --utxoindex --rpclisten=127.0.0.1:16110
```

### Run (external node)

Terminal A (node):

```bash
cargo run --release --bin kaspad -- --utxoindex --rpclisten=127.0.0.1:16110
```

Terminal B (bridge):

```bash
cargo run -p kaspa-stratum-bridge --release --bin stratum-bridge -- --config bridge/config.yaml --node-mode external
```

### Running two bridges at once (two dashboards)

If you run **two `stratum-bridge` processes** simultaneously (e.g. one in-process and one external),
they **cannot share the same**:
- `web_dashboard_port` (dashboard)
- any Stratum ports
- any per-instance Prometheus ports

Recommended setup:
- **In-process bridge**: run normally with `--config config.yaml` (uses `web_dashboard_port: ":3030"` and the configured instance ports)
- **External bridge**: do **not** reuse the same instance ports; instead, run a single custom Stratum instance on a different port and set a different web dashboard port.

Example (external bridge on `:3031` + Stratum `:16120`):

```bash
cargo run -p kaspa-stratum-bridge --release --features rkstratum_cpu_miner --bin stratum-bridge -- --config config.yaml --web-dashboard-port :3031 --node-mode external --kaspad-address 127.0.0.1:16210 --instance "port=:16120,diff=1" --internal-cpu-miner --internal-cpu-miner-address "kaspatest:address" --internal-cpu-miner-threads 1
```

Open:
- `http://127.0.0.1:3030/` for the in-process bridge
- `http://127.0.0.1:3031/` for the external bridge

### Miner / ASIC connection

- **Pool URL:** `<your_pc_IPv4>:<stratum_port>` (e.g. `192.168.1.10:5555`)
- **Username / wallet:** `kaspa:YOUR_WALLET_ADDRESS.WORKERNAME`

#### Miner protocol adapters

The bridge contains these miner protocol paths with automatic detection. Each
physical model/firmware still requires the receipt described above:

- **IceRiver** (KS2L, KS3M, KS5, etc.): Requires extranonce, single hex string job format
- **Bitmain** (Antminer, GodMiner): Array + timestamp job format
- **BzMiner**: Requires extranonce, single hex string job format
- **Goldshell**: Requires extranonce, single hex string job format

The bridge automatically detects miner type and adjusts protocol handling accordingly.

#### Connectivity

To verify connectivity on Windows:

```powershell
netstat -ano | findstr :5555
```

To see detailed miner connection / job logs:

```powershell
$env:RUST_LOG="info,kaspa_stratum_bridge=debug"
```

On Windows, Ctrl+C may show `STATUS_CONTROL_C_EXIT` which is expected.

### Web Dashboard

The bridge includes a built-in web dashboard accessible at the configured `web_dashboard_port`.

**Access:** Open `http://127.0.0.1:3030/` (or your configured port) in a web browser.

**Note:** The web dashboard is only started if `web_dashboard_port` is configured (non-empty). The sample `config.yaml` sets this to `:3030` by default. If no config file is used and no `--web-dashboard-port` is specified, the dashboard will not be available.

#### Dashboard Features

- **Real-time Statistics**: Total blocks, shares, active workers, network hashrate
- **Workers Table**: Detailed per-worker metrics including:
  - Instance, Worker name, Wallet address
  - Hashrate (GH/s)
  - **Current Difficulty**: Real-time mining difficulty assigned to each worker
  - Shares, Stale, Invalid counts
  - Blocks found
  - Status (online/idle/offline)
  - Last Seen timestamp
  - **Session Uptime**: Duration of current active connection session
- **Recent Blocks**: List of recently mined blocks with details
- **Metrics Export**: Prometheus-compatible metrics endpoint at `/metrics`
- **API Endpoints**:
  - `/api/stats`: JSON stats for all workers and blocks
  - `/api/status`: Bridge status information
  - `GET /api/config`: Reads settings on the per-instance Prometheus listener.
  - `POST /api/config`: Optional operator API on a per-instance Prometheus listener explicitly bound to loopback (for example, `127.0.0.1:2112`).

To enable writes, set both `RKSTRATUM_ALLOW_CONFIG_WRITE=1` and
`RKSTRATUM_CONFIG_WRITE_TOKEN` in the bridge service environment and restart the
bridge. Use a secret of 32 random bytes encoded as 64 hexadecimal characters
(for example, generated by `openssl rand -hex 32`). Keep the token out of YAML,
URLs, and logs. Send it as an `Authorization: Bearer <token>` header from an
operator client. Requests with an `Origin` header are rejected, and the bundled
dashboard does not write config. Keep the plain HTTP listener local; use an
encrypted tunnel if administering it remotely. Successful edits take effect
after the next bridge restart. Leave this feature disabled when using the Qaspa
operator helper to manage configuration.

#### Prometheus Metrics

The bridge exposes Prometheus metrics at `/metrics` for integration with monitoring systems:

- Worker share counters and difficulty tracking
- Block mining statistics
- Network hashrate and difficulty
- Worker connection status and uptime
- Internal CPU miner metrics (when feature enabled)

### Connection Limit

`max_stratum_connections` (default 128, from 1 to 1024) is the number of live
Stratum connections on all ports together. Above it, the bridge closes a new
connection at once and counts it in `ks_stratum_connections_rejected_total`.
Command-line option: `--max-stratum-connections`.

A client that has not sent a wallet address within 20 seconds is disconnected at
the next new block, which frees its slot.

### Variable Difficulty (VarDiff)

The bridge supports automatic difficulty adjustment based on worker performance:

- **Target Shares Per Minute**: Configurable via `shares_per_min` in config
- **Power-of-2 Clamping**: Optional `pow2_clamp` for smoother difficulty transitions
- **Per-Worker Tracking**: Each worker's difficulty is adjusted independently
- **Real-time Display**: Current difficulty shown in web dashboard

VarDiff helps optimize mining efficiency by automatically adjusting difficulty to match each worker's hashrate.

### Internal CPU miner (feature-gated)

The internal CPU miner is a **compile-time feature**.

Build:

```bash
cargo build -p kaspa-stratum-bridge --release --features rkstratum_cpu_miner
```

Run (external node mode + internal CPU miner enabled):

```bash
cargo run -p kaspa-stratum-bridge --release --features rkstratum_cpu_miner --bin stratum-bridge -- --config bridge/config.yaml --node-mode external --internal-cpu-miner --internal-cpu-miner-address kaspa:YOUR_WALLET_ADDRESS --internal-cpu-miner-threads 1
```

### Testing

Run all bridge tests (including CPU miner tests when feature is enabled):

```bash
cargo test -p kaspa-stratum-bridge --features rkstratum_cpu_miner --bin stratum-bridge
```

Run tests without the CPU miner feature:

```bash
cargo test -p kaspa-stratum-bridge --bin stratum-bridge
```

The test suite includes:
- Configuration parsing tests
- JSON-RPC event parsing tests
- Network utilities tests
- Hasher/difficulty calculation tests
- Mining state management tests
- Miner compatibility tests (IceRiver, Bitmain, BzMiner, Goldshell)
- Share validation and PoW checking tests
- VarDiff logic tests
- Wallet address cleaning tests
- CPU miner tests (when `rkstratum_cpu_miner` feature is enabled)

The test suite is comprehensive and educational, with 175+ unit tests designed to help developers understand the codebase.

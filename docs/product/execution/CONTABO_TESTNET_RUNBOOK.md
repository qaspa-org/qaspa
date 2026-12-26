# Artem's Contabo runbook for the closed Testnet rehearsal

26 December 2026 · [Инструкция для Артёма на русском](CONTABO_TESTNET_RU.md) · [Full checklist and IDs](PQ_TESTNET_2_CUTOVER.md) · [Disk and load worksheet](INDEXER_STORAGE_RESEARCH.md) · [Public readiness §2](../LAUNCH_READINESS_CHECKLIST.md#2-before-a-public-testnet)

**Today’s assignment** — establish a restricted network on the allocated hosts, prove that a new node can join, then measure the indexer and rehearse recovery. Leave public access closed. Keep the existing Devnet, Explorer routes and databases intact. Record the facts in a private [run sheet](#run-sheet). Mark checks complete only after observing them on the target hosts.

| Stop after | Deliver to the owner | Who decides what follows |
|---|---|---|
| [First session](#1-accept-the-hosts) | Actual capacity, network isolation, build identity, A ↔ B peering, early reward and first catch-up by C, or the exact blocking step | Artem and Core review the private rehearsal |
| [Services and payments](#5-bring-up-isolated-services) | A verified round trip, coverage from genesis, current and historical Explorer results | Integration and Artem agree on the workload |
| [Load and recovery](#7-run-the-load-ladder) | Measurements, restored copies, blockers, recommendation on keeping Services on A | Owner reviews the candidate and remaining work |
| [Public qualification](#9-prepare-a-separate-public-decision) | Fresh evidence on the actual public candidate and exact release manifest | Owner records GO or HOLD before any public exposure |

**Start here.** For the first session, do sections 0–4 only. Prepare the two archives first. If C or the Services build is unavailable, keep its evidence pending and continue independent work. For an existing deployment, go to [resume](#resume-an-existing-run) instead of initialization. For a public decision, start with section 9. Use the 130-item checklist as a reference, not a second copy of the work.

## 0. Freeze the rehearsal scope

- [ ] Use a private run ID, UTC start time, named operator, backup operator, stop authority and contacts. Agree on a disk reserve, acceptable API latency and error rate, maximum index delay and recovery budget. Record each limit, units and observation window. If no budgets are agreed, collect a baseline and defer saturation tests.
- [ ] Record the selected merged SHA, tag, image digests, program checksums, Services revision, configuration versions and expected chain identity. Get the owner to confirm the chosen closed build. Never run a docs branch or an unmerged PR as a release.
- [ ] **Keep the networks separate.** The [0.1.0 pre-release](https://github.com/qaspa-org/qaspa/releases/tag/pq-testnet-2-0.1.0) below can exercise infrastructure on the existing ML-DSA-44 / MuHash profile. It predates [master 4f119ef76](https://github.com/qaspa-org/qaspa/commit/4f119ef7656389c36c768b7f0d12c69f07b0d431) and later fixes. [PR 304](https://github.com/qaspa-org/qaspa/pull/304) was open. [Draft PR 305](https://github.com/qaspa-org/qaspa/pull/305) at `622d3c154` describes a future ML-DSA-87 / QuHash public Testnet with fresh genesis. The draft is planning only. Recheck both, current master and releases before each run. Escalate any conflict with the accepted release plan to the owner.
- [ ] Label all rehearsal data and coins disposable for public launch purposes. Preserve them for diagnosis. Never publish these addresses, promote this private chain by opening ports, or reuse it across changed genesis or admission rules. Use new directories, database and keys for a new identity. No real funds.

## 1. Accept the hosts

Use [A01–A06 and J01–J10](PQ_TESTNET_2_CUTOVER.md#j--host-acceptance-before-the-first-block). **Candidate placement** if these are the only two assigned servers follows. Confirm [Contabo restrictions, capacity and regions](INDEXER_STORAGE_RESEARCH.md#contabo-host-roles) against the actual order.

| Machine | First start | Later |
|---|---|---|
| A · Storage VPS 30 | Native archive from block one, mining disabled | Primary source for the Rust writer. Add PostgreSQL on this VM's SSD, API and Socket only after measuring the node alone. |
| B · VDS S | Second native archive from block one | Only solo miner, connected to its own node. Check mining permission before running even the benchmark. |
| C · separate authorized Linux x86_64 VM or host | Initially off, no cached peers or database | Ordinary late joiner with UTXO index. Use a separate clean volume for a second sync after pruning. |
| Operator workstation | Keep test signing keys, recovery material and the private record here | Use an approved private node connection. Run read load from a separate client if possible. |

If only A and B are available, proceed with the two-node checks and record C as pending. A second Compose project on A still collides with the fixed container and network names and ports. A guest sharing a physical host cannot demonstrate independent operation.

Run on A, B and C before installation. Keep outputs private. The examples assume Bash, Linux x86_64, Git, Python 3.11+, Docker Engine with the Compose plugin and a working administration account. The distributed wallet programs need glibc 2.39+ on Linux x86_64. Use Node.js 22.15+ with WebSocket support for the optional local probe.

```bash
date -u
uname -m
cat /etc/os-release
getconf GNU_LIBC_VERSION
timedatectl status
lscpu
free -h
lsblk -o NAME,TYPE,SIZE,FSTYPE,MOUNTPOINTS
df -hT
df -i
ss -lnt
git --version
python3 --version
docker version
docker compose version
docker ps -a
```

- [ ] Test a second administration session and recovery console. Confirm correct UTC and synchronized clocks. Inventory existing containers, occupied ports, data paths and routes. Take configuration backups. Resolve name conflicts before proceeding. Retain Devnet health readings.
- [ ] Record usable bytes and inodes on each real mount. Standard B has 180 GB before OS overhead. The [archive guide](../../../testnet/deploy/pq-testnet-2/README.md#what-runs-where) budgets 200 GB. For a short run agree on a measured reserve and stop time. Resolve sustained capacity before relying on B long term. On A reserve for both databases, WAL, compaction and backup or upgrade staging. Count a shared filesystem once.
- [ ] Record provider, account control, region, actual routes and storage failure domains. Same-region hosts can exercise a private rehearsal. They leave the guide's archive diversity requirement open. Confirm independent backup space. Keep archive backups off their source host.
- [ ] Confirm the miner role with the owner. No mining on Storage VPS. If B lacks permission, stop before benchmarking or mining and qualify a permitted replacement. Keep the archives idle until a permitted topology is ready.

## 2. Close the network before starting containers

The [Compose file](../../../testnet/deploy/pq-testnet-2/docker-compose.yml) publishes TCP 16411 on every IPv4 interface. The [Docker firewall notes](https://docs.docker.com/engine/network/packet-filtering-firewalls/) explain why a UFW rule alone can miss published traffic. Establish filtering that covers forwarded container traffic and persists across reboot. Use provider controls where available plus the host policy. Preserve administrative access.

| Traffic | Closed policy | Verification |
|---|---|---|
| Administration | Existing authorized management path only | Second session works before changing the first |
| TCP 16411 P2P | A and B to each other only. Add C's verified egress address for its test. Restrict outbound P2P to the same cohort. | Authorized peer connects. An authorized test client outside the cohort cannot connect. Review actual peers and egress. |
| TCP 16210 / 17210 / 18210 | Host loopback only for gRPC / Borsh / optional JSON. Only trusted containers share the network. | No public IPv4 or IPv6 path. Verify actual bindings after start. |
| Database, miner stats, telemetry and admin ports | PostgreSQL, 9090 and monitoring stay private | Verify from outside the permitted network and from intended clients |
| API, Socket.IO, Explorer, edge | Restricted staging route only. No public Testnet DNS, seed, edge profile or proxy change. | Public Devnet remains unchanged. Restricted browser can reach staging. |

- [ ] Check both permitted and denied paths using only the assigned endpoints. Record source, target, port, time and result. Repeat after containers start and after reboot. A refusal before a listener starts proves little.
- [ ] Keep `nodnsseed = true` and `disable-upnp = true`. Explicit peers alone do not isolate a network. Use a fresh peer database. If an unknown peer joins or a private port is reachable externally, stop mining and load, isolate the host, preserve logs and recheck before continuing.

## 3. Prepare the same build everywhere

### Pinned example for the closed run

Only use this block if the owner selects **0.1.0**. Run in a new directory on each node host. Use a regular authorized clone of Qaspa. Check for existing image tags and containers before loading. For any other build replace the entire release record and verify the candidate's own instructions. Never change just the tag. Keep wallet files and secrets on the operator machine. For a private repository, transfer the verified release assets through your authenticated channel first and skip only the corresponding curl lines.

```bash
set -euo pipefail
umask 077
RUN_ROOT="$HOME/qaspa-closed-001"
mkdir "$RUN_ROOT"
cd "$RUN_ROOT"
SHA=c9f0f63add818db71ecd50e753da66155cf7bc91
TAG=pq-testnet-2-0.1.0
IMAGE_FILE=qaspa-pq-testnet-2-images-amd64.tar.gz
URL="https://github.com/qaspa-org/qaspa/releases/download/$TAG"
git clone https://github.com/qaspa-org/qaspa.git source
git -C source checkout --detach "$SHA"
test "$(git -C source rev-parse HEAD)" = "$SHA"
test "$(git -C source rev-parse "$TAG^{commit}")" = "$SHA"
curl -fL -o SHA256SUMS "$URL/SHA256SUMS"
printf '%s  %s\n' 7980b19537bd25e03652abe3665a29579028624f69b29dd66b18c7d34c357944 SHA256SUMS | sha256sum -c -
curl -fL -o "$IMAGE_FILE" "$URL/$IMAGE_FILE"
grep -F "  $IMAGE_FILE" SHA256SUMS | sha256sum -c -
docker load -i "$IMAGE_FILE"
cd source/testnet/deploy/pq-testnet-2
cp .env.example .env
cp kaspad.toml.example kaspad.toml
```

Use an authenticated download or verified offline transfer if direct downloads are unavailable. Never embed credentials in URLs. If the checkout is interrupted, inspect the partial directory before resuming. Do not rerun the initialization block against an existing installation. For a new merged candidate with no published files, use the [build and release procedure](../../../testnet/deploy/pq-testnet-2/README.md#release-build) with that exact checkout. The program archive includes node, miner, CLI and bridge. Prepare Services separately. Record the checksums and confirm compatibility before mixing any revisions.

### Edit the two local files per host

Run the remaining Compose commands from `source/testnet/deploy/pq-testnet-2` of the selected checkout. Use the **same shell environment** for preflight and startup. Clear unrelated Compose overrides and exported variables. Keep the files private. The image runs as 65532:65532. After each TOML edit recheck group read access for the container. The permissions below assume ordinary rootful Docker without user namespace remapping.

| Setting | A | B | C |
|---|---|---|---|
| `.env` → `QASPA_SOURCE_SHA` | Full selected SHA | Same | Same |
| `QASPA_DATA_DIR` | `/srv/qaspa/closed-001/A` | `/srv/qaspa/closed-001/B` | `/srv/qaspa/closed-001/C` |
| `EXTERNAL_IP` | A's assigned public IPv4 with `:16411` | B's own endpoint | C's own endpoint |
| `PAYOUT_ADDRESS` / `MINER_THREADS` | Empty payout | Covered test payout and measured thread count | Empty payout |
| TOML `archival` / `utxoindex` | true / true | true / true | false / true |
| `addpeer` | Array with B's endpoint | Array with A's endpoint | Array with A and B |
| `enable-unsynced-mining` | Omit | true during sole-miner bootstrap | Omit |

- [ ] Replace all example IPs. Keep `pq-testnet = true`, `appdir = "/app/data"` and the example listeners. No `externalip` in TOML, `connect`, `yes`, `reset-db` or `unsaferpc`. For the local JSON observation below enable `rpclisten-json = "0.0.0.0:18210"` **inside the container** and verify publication only on host loopback. Never run the edge profile on A or B.
- [ ] On each host verify the intended mount before creating the parent. If using the example path on a verified /srv filesystem, prepare the parent with `sudo mkdir -p /srv/qaspa/closed-001`. Inspect the filesystem again before running the block. Change `ROLE` on B and C. Stop on any existing target. After reboot reuse the verified directory without recreating it.

```bash
set -euo pipefail
ROLE=A
DATA="/srv/qaspa/closed-001/$ROLE"
findmnt -T /srv/qaspa/closed-001
test ! -e "$DATA" && test ! -L "$DATA" || exit 1
sudo mkdir -- "$DATA"
sudo chown 65532:65532 "$DATA"
sudo chmod 700 "$DATA"
chmod 600 .env
sudo chgrp 65532 kaspad.toml
chmod 640 kaspad.toml
stat -c '%u:%g %a %n' "$DATA"
docker compose config --services
```

### Check the role before first start

Run in the same shell with `ROLE` set to A, B or C as above. This check is for the exact **closed-001** layout with one bootstrap miner. The [0.1.0 preflight](https://github.com/qaspa-org/qaspa/blob/c9f0f63add818db71ecd50e753da66155cf7bc91/testnet/deploy/pq-testnet-2/preflight.sh#L87-L105) lacks the later reset check and only checks unsafe RPC textually. Parse the TOML before running the release preflight. Compare the actual endpoint values privately. This check cannot validate host firewall rules, physical mounts or peer ownership.

```bash
set -euo pipefail
python3 -I - "$ROLE" <<'PY'
import json, subprocess, sys, tomllib
role = sys.argv[1]
def require(ok, what):
    if not ok:
        raise SystemExit("HOLD: " + what)
require(role in ("A", "B", "C"), "unknown role")
with open("kaspad.toml", "rb") as source:
    cfg = tomllib.load(source)
for key in ("yes", "reset-db", "unsaferpc", "connect", "externalip"):
    require(key not in cfg, "remove " + key)
for key in ("pq-testnet", "utxoindex", "nodnsseed", "disable-upnp"):
    require(cfg.get(key) is True, "check " + key)
require(cfg.get("archival") is (role != "C"), "archive role")
require(cfg.get("enable-unsynced-mining", False) is (role == "B"), "bootstrap role")
require(cfg.get("appdir") == "/app/data", "appdir")
require(cfg.get("listen") == "0.0.0.0:16411", "P2P listener")
project = json.loads(subprocess.check_output(["docker", "compose", "config", "--format", "json"]))
node = project["services"]["node"]
require(set(project["services"]) == {"node"}, "unexpected active Compose profiles")
require(node["command"] == ["/app/kaspad", "--configfile=/etc/qaspa/kaspad.toml"], "unexpected node command")
require(set(node["environment"]) == {"KASPAD_EXTERNALIP"}, "unexpected node environment")
peers = cfg.get("addpeer", [])
require(isinstance(peers, list) and len(peers) == len(set(peers)) == (2 if role == "C" else 1), "peer list")
require(node["environment"]["KASPAD_EXTERNALIP"] not in peers, "self peer")
mounts = {v["target"]: v for v in node["volumes"]}
require(mounts["/app/data"]["source"] == "/srv/qaspa/closed-001/" + role, "wrong role directory")
require(mounts["/etc/qaspa/kaspad.toml"].get("read_only"), "writable config")
actual = sorted((p.get("host_ip"), str(p["published"]), p["target"], p.get("protocol")) for p in node["ports"])
expected = sorted(("0.0.0.0" if p == 16411 else "127.0.0.1", str(p), p, "tcp") for p in (16411,16210,17210,18210))
require(actual == expected, "port bindings")
print("Role and mounts OK. Compare the peer endpoints with the private roster.")
PY
./preflight.sh
```

- [ ] On B only, if permitted and no miner is running, run `./bench-miner.sh` against its isolated temporary node. Save the CSV and choose a thread count leaving CPU for the archive. Check the temporary node has exited. Discuss any gap from the provisional 6 MH/s aggregate with Core. Never change genesis or difficulty locally.
- [ ] Check the resolved mounts, image revisions and port mappings privately. Compare the effective profile with the selected fixture and [expected values](PQ_TESTNET_2_CUTOVER.md#values-to-compare-before-starting). Explicitly inspect archive flags and peer lists. A passing preflight cannot prove actual history, network filtering or an archive from block one.

## 4. Start the closed chain

### 4.1 A and B, nodes only

On A first, then B, with preflight passed on both, run the following. Do not start mining yet.

```bash
set -euo pipefail
docker compose up -d --no-build --pull never node
docker compose ps
docker compose logs --tail 100 node
docker inspect --format '{{json .Mounts}}' qaspa-pq-testnet-node
docker inspect --format '{{json .NetworkSettings.Ports}}' qaspa-pq-testnet-node
```

- [ ] Inspect `External address` and `P2P Connected` messages on both. Check actual remote addresses, archive mode and that both database paths persist. Repeat the allowed/denied checks in section 2. Unexpected non-genesis history on a fresh run is a stop condition.
- [ ] Via local RPC obtain `getServerInfo` and `getBlockDagInfo` on each host. Compare network, genesis, Chain ID, admission version, selected sink and DAA with the manifest. A fresh genesis may still be unsynced. Missing identity evidence requires investigation.

With local JSON enabled, run this read-only probe on each host. It follows the [image test's RPC format](../../../testnet/deploy/pq-testnet-2/check-images.sh#L49-L61). Keep raw results private.

```bash
node <<'JS'
const socket = new WebSocket("ws://127.0.0.1:18210");
const pending = new Map([[1, "getServerInfo"], [2, "getBlockDagInfo"]]);
const fail = reason => { console.error(reason); process.exit(1); };
setTimeout(() => fail("RPC timeout"), 8000);
socket.onerror = () => fail("Local JSON RPC unavailable");
socket.onopen = () => {
  for (const [id, method] of pending) socket.send(JSON.stringify({id, method, params: {}}));
};
socket.onmessage = event => {
  const {id, params, error} = JSON.parse(event.data);
  const method = pending.get(Number(id));
  if (!method || error || !params || (method === "getBlockDagInfo" && !params.sink))
    fail("Missing or invalid RPC result");
  console.log(new Date().toISOString(), method, JSON.stringify(params));
  pending.delete(Number(id));
  if (!pending.size) process.exit(0);
};
JS
```

### 4.2 Payout and first blocks

- [ ] On a separate trusted Linux workstation verify the programs tarball against the pinned checksums. Use two separate, disposable CLI profiles with their own homes for Alice and Bob. Follow [wallet creation and custody](../../guides/create-a-wallet.md) for the selected version. Connect over a protected path ending at A's loopback Borsh endpoint. If using a local forward on 17210, verify no other service occupies it and select `network testnet-2` then `connect ws://127.0.0.1:17210`. Verify the chain before signing.
- [ ] Create covered receive, change and payout batches. Export, verify, compare the independent copy's checksum and confirm custody for every batch. Pass only Alice's public `pq payout` to B as `PAYOUT_ADDRESS`. No keys, passwords or wallet backups on B. Do not copy the benchmark payout.
- [ ] Recheck both nodes and the selected B address. On **B only**, after setting the payout in `.env` and selecting thread count, run the following. The explicit miner target leaves the running node in place.

```bash
set -euo pipefail
./preflight.sh --mining
docker compose --profile mining up -d --no-build --pull never --no-deps miner
docker compose --profile mining ps
docker compose --profile mining logs --tail 100 miner
docker compose logs --tail 100 node
```

- [ ] Record first accepted block, payout outpoint, arrival on A and B, initial DAA, hashrate, rejection reasons and clocks. Track through the initial adjustment around 6,000 blocks. Separate warm-up from steady state. A 10 BPS target does not imply every second contains ten blocks.
- [ ] Compare a common block and its acceptance on both archives. For an exact comparison, pause the sole miner on B with `docker compose --profile mining stop miner`, let both settle, record the matching sink and DAA, and resume with `docker compose --profile mining start miner` after review. Do not require two moving tips sampled at different times to be identical. With bootstrap mining enabled, stop B's miner on unexpected isolation.

### 4.3 Late joiner C

- [ ] Add C to the restricted network rules. With a clean database repeat sections 3 and 4.1 on C with `archival = false`. No miner or edge. Record sync start, progress, time to catch up, peer list and a common checkpoint.
- [ ] Restart C cleanly. Verify persistence, reconnection and a new accepted block. Repeat from another empty data path after the pruning point has actually advanced. Interrupt and resume synchronization on the disposable instance and verify proof, state import, restart and a spend. A short sync cannot establish this.
- [ ] Save the node-only baseline before adding database load. If a restricted C is unavailable, leave the late-join and pruning rows open.

### Resume an existing run

1. Record what is running before stopping anything. Check the same project, SHA, effective settings, persistent mounts, database identity and last known checkpoint. An unexpectedly empty directory, missing mount or changed identity requires investigation. Never run the new-directory steps on a recovery path.
2. If a reboot is planned, stop load and the miner explicitly first. The Compose restart policy can otherwise bring back the miner before the other archive is ready. After an unexpected restart check immediately for mining in isolation. Stop the miner if A and B have not reconnected.
3. For unchanged, stopped containers, start the node service on each host with `docker compose start node`. Verify isolation and common history on A and B. Confirm the payout and peer connection before starting the existing miner on B. Check continuity from the saved checkpoint. Bring back only the Services processes that need it. A plain restart is insufficient to apply changed environment or mounts. Re-run preflight and reconcile the reviewed configuration before recreating affected containers.

## 5. Bring up isolated Services

Use [D01–D11 and F01–F10](PQ_TESTNET_2_CUTOVER.md#d--artem--connect-services-to-testnet). Start a separate restricted Testnet configuration using the existing deployment method. Record each actual executable, digest, config source, working directory, start/stop command and recovery procedure. Keep the current public route on Devnet.

1. **Prepare the database.** Use a fresh database and dedicated role on the verified SSD of A. Verify both data directories and headroom with the [placement query and baseline](INDEXER_STORAGE_RESEARCH.md#local-storage-setup). Test the connection before migrations. Keep credentials in a protected environment file. Before any migration verify the resolved database name, server, port, user and schema through the actual application connection. The writer prefers SQL_URI to DATABASE_URL. Remove stale fallback hosts and confirm that neither URL targets the Devnet database.
2. **Check the actual endpoints.** The stock [Services Compose](../../../services/docker-compose.yml) launches a Devnet. The [pilot configuration](../../../services/release-bundle/services.env.example) targets another network. Do not start either unchanged. If packaging for the selected Testnet is missing, record the gap and continue the node, archive and CLI checks independently.
3. **Migrate then index.** Use the selected API binary's `migrate` command with its matching `MIGRATIONS_DIR` and Testnet `DATABASE_URL`. Verify the applied migration version against that binary. Start one `qaspa-indexer` writer. Check its expected genesis message and the advancing durable cursor. Ensure a second writer cannot take ownership on a fixture.
4. **API and Socket.** Start the matching API, then Socket. Set `API_URL` and `SOCKET_URL` to their private HTTP bases without trailing slashes. Run the two checks separately so that an error on one does not hide the other. Capture both readiness bodies even on an error. The [API](../../../services/api/cmd/api/ready.go) verifies coverage. [Socket](../../../services/socket/main.py#L35-L42) reports an active subscription. Verify that new events actually arrive.
5. **Explorer.** Verify the built browser endpoints, staging origin, TLS and proxied Socket.IO from a restricted browser. Check network and genesis in the response, including through any cache. The default Explorer endpoints can reach public services if build variables are missing. Check a direct link, search, refresh and a tab left open across a network change. A delayed Devnet response must never appear as a Testnet balance. Do not redirect public traffic.

| Consumer | Closed 0.1.0 settings to verify in the actual process |
|---|---|
| Indexer | `ADDRESS_PROFILE=pq-testnet-2`, `EXPECTED_GENESIS_HASH` from the selected fixture, `SQL_URI`, `KASPAD_HOST_1`, `ENABLE_UTXO_TABLE=true`, `ENABLE_ADDRESS_TX=true`, `ENABLE_STEALTH_INDEXING=false` |
| REST | Same profile and expected genesis, `DATABASE_URL` resolving to the same database, `KASPAD_ENABLED=true`, `KASPAD_RPC_ADDRESS` |
| Socket | `EXPECTED_NETWORK_NAME=kaspa-testnet-2`, same expected genesis, `KASPAD_HOST_1`. Check the [transport rules](../../../services/README.md#socketio-node-transport) before changing namespace. |
| Node link | `127.0.0.1:16210` for a client sharing host loopback. Separate containers have their own loopback. Check reachability and transport from each process. |
| Explorer build | `VITE_NETWORK_ID`, `VITE_API_BASE`, `VITE_SOCKET_URL`, `VITE_ADDRESS_PREFIX` and `VITE_ENABLE_STEALTH` against [the selected config](../../../services/explorer/app/config.ts). No browser requests to operator localhost. |

```bash
curl --max-time 10 --fail-with-body -sS "${API_URL:?set private API base}/ready"
curl --max-time 10 --fail-with-body -sS "${SOCKET_URL:?set private Socket base}/ready"
```

- [ ] After catch-up require API status `ready`, coverage from genesis, matching history start hash, a durable cursor and current events. At a quiescent checkpoint verify the cursor matches the node sink. Keep incomplete or stale views visibly unverified and outside public routing.

## 6. Prove a real payment round trip

Use [E01–E10](PQ_TESTNET_2_CUTOVER.md#e--integration--reward-payment-and-cli-recovery) with the matching CLI. Run once in rehearsal and again on the actual release candidate. UI wallet development is outside this exercise.

- [ ] Record Alice's reward transaction, outpoint and DAA. Check the immature balance and inability to spend early. Wait for the actual 1,000 DAA maturity on this profile. Verify the input of the spend references that reward.
- [ ] Obtain Bob's fresh `pq receive` address. Send a small covered amount with `pq send ADDRESS AMOUNT_SOMPI MAX_FEE_SOMPI`. Check `pq status OPERATION_ID`. After acceptance send part back to a new Alice receive address. Keep enough for fees and change.
- [ ] Reconcile both txids, order, input outpoints, amounts, fees, change, UTXOs and balances across A, B, PostgreSQL, REST and Explorer at one checkpoint. Record exact sompi. Check the live event and a cold page reload. No missing or duplicated payment.
- [ ] On an isolated client simulate a lost acknowledgement. Look up the original operation after reopen. Use `pq resume OPERATION_ID` only for that operation when appropriate. Never create a second payment to resolve uncertainty. Restore the covered backups on a clean client and verify a post-recovery spend.

## 7. Run the load ladder

Use only authorized private targets and disposable test funds. Confirm the generator's target, network identity, finite request budget and stop switch before each step. Keep mining rate, reader traffic and payment rate in separate columns. Ten blocks per second and ten payments per second measure different things.

### Suggested operator schedule

These are starting windows for the rehearsal. The existing [engineering experiment](../PRELAUNCH_IMPLEMENTATION_PLAN.md#72-owner-selected-operating-target-and-engineering-experiment-for-d18) defines the separate payment workload. Resolve any failure and repeat the affected step before increasing load.

| Step | Suggested workload | What to record and when to advance |
|---|---|---|
| 1 · Baseline | 15 min after rate stabilizes, A and B without Services or generators | Mining cadence, peer count, DAA, tip lag, node RSS, CPU steal, disk latency, bytes and I/O. Check stable progress on both. |
| 2 · Replay | Fresh Testnet database, real writer, then 15 min of steady ingestion | Start/end cursor, backlog, elapsed time to catch up and WAL flush latency. The backlog must shrink under continuing mining. |
| 3 · Reads | 5 min each at 1, 5 and 20 concurrent clients, one request per client per second at most | Rotate recent blocks, known early and recent txids, balance, UTXOs, paginated history and search. Record throughput, p50/p95/p99, invalid results, 429, 5xx and timeouts per route. Include a live Socket subscriber. |
| 4 · Payments | Small funded batch, then 1 and 5 payments/s for 5 min each if the correct harness is ready | Track every payment through submission, node acceptance, API visibility and Explorer refresh. Verify queue drain and reconcile the ledger after each step. |
| 5 · Sustained | Controlled 10 payments/s for 60 real minutes after funding and warm-up | Use the separate protocol below. If no applicable generator is available, leave this row pending. |
| 6 · Combined | Repeat the highest stable read and payment levels together for 15 min on a separate funded cohort. Pause the writer for 2 min, then resume. | Measure A under simultaneous node, PostgreSQL and API load. Verify visible lag, automatic catch-up, bounded connection use, no lost or duplicated rows. Keep this separate from step 5. |
| 7 · Soak | Suggested 12–24 h with monitoring, normal reads and periodic known transfers, if reserve permits | Compare overnight latency, memory, log rotation, database sizes and archive growth. Continue pruning checks when the pruning point actually advances. Elapsed time alone cannot qualify them. |

- [ ] Collect host and service samples on a common UTC clock, for example every 10 seconds. Use existing monitoring, `docker stats --no-stream`, `free -h`, `df -hT`, `df -i`, per-device latency and the [SQL inventory](INDEXER_STORAGE_RESEARCH.md#read-only-baseline) at phase boundaries. Track native archive growth and PostgreSQL separately. Capture client-side saturation too.
- [ ] Prepare a bounded reader workload using observed IDs from this run and a restricted staging URL. The [existing k6 example](../../../services/api/tests/load/api_load_test.js) contains example identifiers, accepts some 404s and includes stealth requests. Replace these assumptions in a private test copy, explicitly limit stages and check returned IDs and values. Log expected negative lookups separately. Never use the default script against the public Explorer.
- [ ] **Stop increasing load** on breached budgets, rising backlog that fails to drain, swap, OOM, write errors, insufficient disk reserve, inconsistent balances, divergent views or loss of isolation. Stop generators first. On identity, integrity or unexpected peer failures also stop the miner, preserve state and contact Core. Never suppress failures by resetting the database.

**Keep the result interpretable.** Use the same data and query mix when comparing A with and without Services. Separate expected 429 responses, generator limits and server errors. A successful HTTP status with the wrong network, transaction or amount fails the check. If the node alone lags, investigate its CPU, storage, peers and clocks before tuning the indexer. If only the combined run falls behind, remove read load, then pause the writer and compare the same counters. Do not change multiple variables between runs.

### One-hour payment evidence

1. Integration records the generator version, profile, signer path, mining assumptions, host placement and traffic shaping. The [existing sustained test](../../../testing/integration/src/pq_payment_tests.rs#L1274-L1307) starts a controlled **Devnet1** workload. Its [CI run](../../../.github/workflows/mining-network.yml#L740-L777) is separate evidence. It does not drive this Contabo deployment. For an actual host result require a reviewed runner targeting the selected profile and private endpoints. Never weaken admission or transplant Devnet state.
2. Prepare mature mined funding, separate fee reserve and 43,200 available inputs before timing starts. Send 28,800 one-input and 7,200 two-input payments, each with two outputs. Keep preparation and draining outside the full hour. Account for all 36,000 arrivals, retries, duplicates, accepted, rejected and unresolved operations. Record exact fees and resulting balances. Report any reuse of confirmed change. The direct-signer test measures node and relay capacity. Repeat the durable CLI spend separately.
3. Compare with the §7.2 **experimental** targets. No unexpected rejection, steady accepted-checkpoint latency p95 ≤ 5 s, queue peak ≤ 1,000 and full drain ≤ 120 s, node peak RSS ≤ 12 GiB, no swap or OOM. Record total footprint including other services. The reference host has four logical CPUs, 16 GiB RAM, SSD and 100 Mbit/s. State any deviations and the actual virtualization limits. Do not present an unrestricted VM run as the controlled experiment.
4. Reopen, make another ordinary payment, then reconcile chain, index and Explorer. Retain the raw measurements even on failure. Separate checkpoint acceptance from finality and API latency.

## 8. Break and recover one component at a time

Perform these drills only on isolated rehearsal data with a known recovery point. Stop load between drills. Record fault time, first alert, recovery action, return to readiness, last common checkpoint and actual data loss. Keep one healthy archive intact throughout. Stop on the first unexplained discrepancy.

| Drill | Action | Required observation |
|---|---|---|
| C restart and peer loss | Stop C, start it again, then isolate only C from A/B temporarily. Restore its previous policy. | Reconnect and catch up without reset. Compare accepted transactions at a common checkpoint. |
| Miner pause | On B stop only the miner. Verify the no-progress alert. Start it again after checking peers. | Work resumes, both archives advance. Test a longer idle period separately while the sole-miner setting is valid. |
| Indexer pause | Stop the writer via its recorded supervisor while blocks and a payment continue. Resume the same instance. | UI reports stale state, API readiness reflects freshness. Cursor recovers from durable storage with a single writer. |
| API and Socket | Restart one at a time. Delay an old history query in the test fixture. | The other component stays observable. Browser resubscribes, retries without a reload and never reports false zero or a missing payment. |
| Primary source loss | With B intact, stop A cleanly. Test the single-source behavior first. Reopen A on its existing mount. | No false verified balance during loss. Identity is checked again, subscription restored and gaps filled. A second archive alone does not implement automatic failover. |
| Optional standby | Only if configured, exercise a verified same-chain alternate in a separate run. Use isolated wrong-network and pruned fixtures for refusal. | Record the actual behavior of writer, API and Socket independently. No unverified switch or silent database reset. |
| Reorg and replay | Core runs a controlled fork on a disposable fixture. Follow removals, conflicting spend and reacceptance. | Funds, history, acceptance and live events converge on the selected chain. A single-miner pause cannot prove this. |
| Disk and backup alerts | Simulate low free space and interrupted backup transfer with fixture limits. | Timely alert and recovery, previous copy retained. Never fill or detach an active data disk. |

### Native archives and PostgreSQL

- [ ] Pause the sole miner for a common checkpoint. Record identity, DAA, sink, early and recent block hashes, payload, reward and payment IDs. On A use `docker compose stop node`. Verify clean exit and no active writer to its data directory. Allow the configured three-minute grace period.
- [ ] Copy the complete stopped native directory with ownership preserved to a **new, empty, independent destination**. Record source, destination, checksums, retained range and UTC. Never sync a running RocksDB directory, overwrite the sole good copy or remove older backups. Start A with `docker compose start node` on its original mount and revalidate before touching B.
- [ ] Restore the copy to a clean, isolated archive with network access disabled initially. Verify genesis, early bodies, payload, accepted order and transaction effects through the checkpoint before allowing sync. Reconnect privately, catch up and verify new blocks. Repeat separately for B with its miner stopped and A healthy. Resume mining only when both required archives are back.
- [ ] Use [database backup and restore](../../../services/release-bundle/RUNBOOK.md#L391-L435) adapted to the Testnet instance. Restore to a separate empty target. Check snapshot identity and cursor, resume one writer and reconcile. Separately rebuild an empty index from a full archive. Record restore time and lag. Keep configuration backups encrypted.
- [ ] Repeat full history and restore checks after actual pruning. Verify the oldest sampled bodies on **both** native archives and distinguish C's limited history. Record independent access, schedule and protected checkpoint for each copy.

**End of closed run.** Keep the network restricted. If stopping, stop generators, miner, frontend traffic, Socket/API and writer, then stop nodes cleanly, then the dedicated database. Preserve all data and logs. On restart verify paths and identity, bring back the archives and peers first, then the authorized miner and Services. Never run a volume deletion or reset as incident recovery.

## 9. Prepare a separate public decision

**Default is HOLD.** Send the private run sheet to the owner for review. Closed evidence remains useful for sizing and procedures. Public release requires the applicable [readiness checklist](../LAUNCH_READINESS_CHECKLIST.md#2-before-a-public-testnet) and [M, N and P items](PQ_TESTNET_2_CUTOVER.md#m--public-discovery-and-independent-operators) on the intended release.

1. **Freeze the public candidate.** Owner and Core reconcile the profile decision, merged implementation, signed release, manifest, genesis, Chain ID, admission, address prefix, network ID and maturity. Revalidate all commands, ports, wallets, database bindings and operator docs against that candidate. If the profile changes, start a separate closed qualification on fresh data. Never carry over balances, keys, caches or release claims.
2. **Repeat on the final artifacts.** Match exact SHA/profile and evidence across H3 Mining → H4 Wallet plus supplement → H5 Services. Verify clean install, binary provenance, archive recovery, CLI reward spend, read and payment workloads, operator handoff and residual risks. Core owns protocol and cross-network rejection checks. Have another operator follow the instructions without undocumented help.
3. **Invite independent participants in a controlled rehearsal.** Record at least three independently operated nodes, routes and recovery authority. Verify Qaspa-specific discovery from clean hosts, unavailable or stale seeds, gossip, delayed join, partition/reconnect, reorg, sync after pruning and propagation across actual routes. Two project VMs plus another VM under the same administrator do not meet this requirement.
4. **Prepare the launch package.** Replace [JOIN placeholders](../../../testnet/deploy/pq-testnet-2/JOIN.md) in the reviewed release instructions only with validated public endpoints. Check public DNS, TLS, browser URLs, monitoring contacts, rate limits, recovery instructions and zero-value/reset notice. If offering wRPC, qualify a separate ordinary edge with UTXO index, TLS and a real proxied request. Never expose raw archive RPC. Rehearse removing `enable-unsynced-mining` once independent miners are active and verify stale mining stops.
5. **Owner records GO or HOLD** against the exact manifest, date, permitted scope, open limitations, rollback procedure and named responder. Missing required evidence, unresolved identity or an unreviewed artifact change means HOLD. Only the owner can decide to start a fresh launch or authorize continuation of a compatible qualified chain.
6. **After GO only**, follow the signed launch sequence. Confirm both intended archives before the first block of a fresh chain. Recheck the region and capacity findings from section 1. Activate approved discovery and P2P, verify an external clean join, then switch verified Services and Explorer routes in stages. Keep all unrelated ports closed. Publish only approved endpoints and release instructions. Test an external transfer, search and live update. Confirm independent participation before removing bootstrap mining mode.
7. **Observe and respond.** Suggested checks at +5, +15, +30, +60 minutes and +24 hours. Compare peers, rate, DAA, lag, archive integrity, funds, API errors, events and disk headroom. On a bad Services switch withdraw the affected route, restore the previous correctly labelled route or show maintenance. On a chain discrepancy pause onboarding and affected mining, preserve evidence and escalate. No unilateral rollback of public chain history. Use [Q01–Q08](PQ_TESTNET_2_CUTOVER.md#q--after-startup-and-incident-response).

### First response and rollback

| Observation | First action | Condition to resume |
|---|---|---|
| Public exposure or unknown peer during rehearsal | Close the unintended route, stop load and mining, preserve configuration and timestamps. | Two-sided access checks pass and both archives agree. |
| Wrong identity, missing data directory or divergent accepted history | Stop writers to the affected target and halt the affected release. Preserve both copies. | Core verifies target identity, common checkpoint and recovery plan. |
| API stale, Socket disconnected or Explorer shows a wrong balance | Withdraw the affected view. Compare direct node, writer, API, subscription and cached response in that order. | Correct chain, fresh events and matching recent and early payments through the browser. |
| New app release fails | Stop routing to it. Use the saved application revision only if it can read the installed schema and chain. | A smoke payment and old-history query succeed. Otherwise keep maintenance and restore separately. |

## Run sheet

Copy this section into the private operations log per candidate. Redact addresses, private infrastructure details and credentials from any shared report. Never attach environment files, wallet material or unfiltered logs.

| Run ID / UTC / operator | SHA, tag, verified digests, profile, genesis and manifest | Actual roles, regions, free space and recovery locations | Agreed limits and stop contact |
|---|---|---|---|
| Pending | Pending | Pending | Pending |

| Step | Expected / actual | UTC interval, checkpoint, measurements and evidence | Reviewer / blocker / next action |
|---|---|---|---|
| Host and perimeter checks | Pending | | |
| First blocks on A and B, C catch-up | Pending | | |
| Reward, round trip and wallet recovery | Pending | | |
| API, Socket, Explorer and reconciliation | Pending | | |
| Load by stage and resource peaks | Pending | | |
| Fault drills, both native restores and database rebuild | Pending | | |
| Pruning, independent operators and final candidate | Pending | | |
| Owner decision and exact scope | HOLD | | |

For each load window record offered and achieved rates, accepted / rejected / unresolved counts, p50/p95/p99, backlog peak, drain time, node and database lag, peak RSS, disk change per mount and remaining reserve. Report the first failed step even if a later retry passes. End with what can safely proceed, what remains blocked and who owns it.

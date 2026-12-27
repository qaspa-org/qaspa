# pq-testnet-2 nodes in Docker

To join the network with your own node, read [JOIN.md](JOIN.md). This page is for the project's own hosts.

Run Qaspa `pq-testnet-2` nodes and a solo miner on our own servers. This is for the closed Testnet rehearsal and the first archive nodes. It is not the public release package and does not make a launch decision. Public seeds, the release bundle, Services and the checks in [the launch checklist](../../../docs/product/LAUNCH_READINESS_CHECKLIST.md#2-before-a-public-testnet) are still separate.

## What runs where

| Host role | Compose | Notes |
|---|---|---|
| Archive node | `node` | `archival = true` from the first block. Run at least two, with different providers or regions. |
| Mining host | `node` + `--profile mining` | Solo `miner-agent` over gRPC to its own node (the path CI qualifies on `pq-testnet-2`). |
| Edge host | `node` + `--profile edge` | Public wRPC for wallets through nginx. An ordinary node: `archival = false`, `utxoindex = true`. |

Every host runs a complete node. The miner talks only to the node on its host.

**Minimal launch (25 December 2026).** Two hosts, both `archival = true` from the first block. One of them also runs the miner. Check that the provider's terms allow mining on that plan before ordering: many forbid it on a VPS.

**Disk.** Measured on 25 December 2026 with 22,358 nearly empty blocks: about 3 KB per block after RocksDB compaction. At 10 blocks per second that is about 2.7 GB a day, or 80 GB a month. Each ordinary payment adds about 4 KB (calculated). Plan for 200 GB and watch the free space; an archive cannot be shrunk. RocksDB first writes a log and compacts it later, so the size moves up and down by tens of megabytes. `--rocksdb-preset=hdd` saved nothing on a chain this short. An existing database opened with it, so it can be enabled later.

| Port | Published on | Use |
|---|---|---|
| 16411 | all interfaces | P2P. Open it in the host firewall for the other hosts. During the closed rehearsal allow only our hosts. |
| 16210 | 127.0.0.1 | gRPC. Never public. |
| 17210 | 127.0.0.1 | wRPC Borsh for Services later. Never public. |
| 18210 | 127.0.0.1 | wRPC JSON, only if `rpclisten-json` is set. Never public directly. |
| 80 | all interfaces (`EDGE_HTTP_PORT`) | Edge hosts only: nginx, `ws://<host>/borsh` and `/json`. |

## Before the first start

Bring up a network only from a merged candidate commit. A change to the transaction-admission contract (#154) or to genesis makes a different network, so a network started from an older commit is reset, archives included.

1. **Checkout.** On each host, check out the same commit in a regular clone (`git clone`, shallow is fine; not a `git worktree`). The image is built from the repository database at exactly that commit, not from the working tree:

   ```sh
   git fetch && git checkout <candidate-sha>
   cd testnet/deploy/pq-testnet-2
   cp .env.example .env              # QASPA_SOURCE_SHA=<candidate-sha>, QASPA_DATA_DIR, EXTERNAL_IP
   cp kaspad.toml.example kaspad.toml  # addpeer; on archive hosts keep archival = true
   ```

2. **Build the images** (one Rust build for both; about 20–40 min on a small server, or build once per CPU architecture and `docker save | ssh host docker load`):

   ```sh
   docker compose build                       # node
   docker compose --profile mining build      # mining hosts: node + miner
   ```

3. **Prepare the data directory.** The node runs as the distroless `nonroot` user, uid/gid 65532:

   ```sh
   sudo mkdir -p /srv/qaspa/pq-testnet-2 && sudo chown 65532:65532 /srv/qaspa/pq-testnet-2
   ```

4. **Run the preflight.** It requires Python 3.11 or newer and starts nothing that mines or opens the database:

   ```sh
   ./preflight.sh            # node-only host
   ./preflight.sh --mining   # mining host, after step 5
   ```

   - what Compose itself resolves (`docker compose config`: image tags, build revision, data directory, `KASPAD_EXTERNALIP`, config mount) agrees with the checkout, which has no changes to tracked files. Compose prefers a variable exported in the shell over `.env`; preflight refuses one that differs from `.env`, so keep all values in `.env`;
   - the images were built from that commit: their `org.opencontainers.image.revision` label, and the commit hash compiled into `kaspad`;
   - the **effective** network: `docker compose run node` with the mounted `kaspad.toml` and the Compose environment prints `kaspad --print-pq-profile`, which must match the `pq-testnet-2` entry of `testing/fixtures/pq_address_profiles_v1.json` from the same checkout (profile, network, genesis, Chain ID, address prefix, no premine, proof of work, no test build features), ML-DSA-87 payments (admission contract version 3) and the QuHash state commitment. The report must also show that unsafe RPC is disabled;
   - `kaspad.toml`: RPC on `0.0.0.0` at the Compose ports, no `externalip`, `yes` or enabled `reset-db`; `EXTERNAL_IP` and `QASPA_DATA_DIR` (owned by 65532:65532) in `.env`;
   - with `--mining`: `docker compose run miner miner-agent --check-payout` decodes `PAYOUT_ADDRESS` with the standard address decoder and requires a `pq-testnet-2` PQ reward address.

   `./test-preflight.sh` checks the checks: on a host where `./preflight.sh --mining` passes, it breaks one thing at a time (`QASPA_SOURCE_SHA`, `QASPA_DATA_DIR`, `EXTERNAL_IP` or `PAYOUT_ADDRESS` overridden from the shell, another revision in `.env`, another network in `kaspad.toml`, no network, unknown key, `unsaferpc`, `yes`, `externalip`, loopback RPC, example `EXTERNAL_IP`, bad payout checksum, payout of another profile, wrong image label, a `kaspad` not built from the commit) and requires preflight to refuse each, restoring files and image tags afterwards.

5. **Get a payout address** (mining hosts). Create a PQ wallet with `kaspa-cli` on the `testnet-2` network, export and verify its backup, then take `pq payout` (`qaspa-test2...`) and put it in `.env` as `PAYOUT_ADDRESS`. Keep the wallet and backup off the server. A reward is evidence only when that wallet spends it after maturity (1,000 DAA).

   **After a reset, confirm that `PAYOUT_ADDRESS` is new.** The wallet must be created with the release of this genesis. An address does not show its signature scheme: an ML-DSA-44 address of the first chain passes `--check-payout` and the preflight, but its rewards can never be spent.

## Release build

The `pq-testnet-2 release` workflow ([testnet-release.yml](../../../.github/workflows/testnet-release.yml)) builds both images on Linux x86_64 from one commit on master, runs `preflight.sh --mining` and then `check-images.sh`: mining, a second node syncing, a restart without any peer. It is started by hand in Actions; publishing works only from master.

- **Commit only:** the checked images are kept as a workflow artifact. Nothing is published.
- **Commit and tag:** the same images are pushed to `ghcr.io/qaspa-org/kaspad` and `ghcr.io/qaspa-org/miner-agent`, and a pre-release gets them as one file, together with the programs from that commit's verified release bundle and `SHA256SUMS`. The bundle workflow must have succeeded for exactly that commit; it does not run for commits that change only `docs/`. Create the tag first: `git tag -s pq-testnet-2-<version> <commit>` and push it.

To use the file instead of building on a host: `sha256sum -c SHA256SUMS --ignore-missing && docker load -i qaspa-pq-testnet-2-images-amd64.tar.gz`. The image names are the ones Compose expects, so continue with step 3. The images are for x86_64; on ARM64 build them as in step 2.

## Start

Start the archive nodes first, so they hold the chain from block one, then the mining host.

```sh
docker compose up -d                       # archive / plain node
docker compose --profile mining up -d      # mining host
docker compose logs -f node
```

At the first start of a new network, only the mining host needs `enable-unsynced-mining = true` in `kaspad.toml`: its newest block is genesis, which is too old to count as synced.

**Keep it while this is the only miner.** Without it the node refuses new blocks in two cases, both reproduced in a local rehearsal on 25 December 2026:

- it has no connected peer, for example while the only other node restarts;
- the newest block is older than about 11 minutes. After a 13-minute stop the chain did not continue until the option was set.

Remove it once independent miners are active, and run `docker compose up -d` again. From then on a lagging or isolated node must not mine on a stale tip.

The first blocks are slow on a small miner. Difficulty starts to adjust after about 6,000 blocks. With four threads (about 1.9 MH/s) that took half an hour at 3 blocks per second. The rate then rose to 18 for a while, because the slow start is still in the averaging window.

## Check

- `docker compose logs node | grep 'External address'` shows `External address is publicly routable <your IP>`. Any other result means `EXTERNAL_IP` is not a public address and the node advertises nothing usable. (The external address has one source, `EXTERNAL_IP` in `.env`; preflight refuses `externalip` in `kaspad.toml`.)
- `docker compose logs node`: peers connected (`P2P Connected to ...`) and accepted blocks.
- Every node reports the same virtual DAA score and tip within seconds of each other.
- After a restart (`docker compose restart node`) the node resumes from its database and rejoins.

## Edge host (public wRPC)

Wallets need the node itself: UTXOs of their addresses, `submitTransaction` and change subscriptions. History, balances and search for the Explorer come from Services, not from here.

```sh
# kaspad.toml: archival = false, utxoindex = true; for /json also rpclisten-json = "0.0.0.0:18210"
docker compose --profile edge up -d
curl -s http://<host>/healthz            # nginx is up
```

- `ws://<host>/borsh` (SDK, `kaspa-cli`) and `ws://<host>/json`. Other paths return 404; a plain HTTP request to them returns 426.
- Limits in `nginx/edge.conf`: 8 open connections per client address, 2000 in total, 30 new handshakes a minute per address (burst 10). An idle connection is closed after 1 hour.
- nginx cannot see the RPC messages inside a WebSocket. It does not limit message size (the node accepts up to 128 MB) or the rate of `submitTransaction` within one connection, and the node has no wRPC client cap of its own. Watch these on the first public exposure; a message-level limit needs a node or protocol change, not a proxy setting.
- Plain HTTP only. If a TLS proxy is put in front later, allow port 80 only from it and only then enable the real-IP lines in `edge.conf`; trusting the header from everyone defeats the per-address limits.
- Never set `unsaferpc` on this node: it enables calls such as `AddPeer`, `Ban` and `Shutdown`. `preflight.sh` refuses it.

## Measure mining hashrate

Before the starting difficulty is fixed, measure `miner-agent` on every host that will mine. The current genesis starts at difficulty 32,500, which is 10 blocks per second at 0.65 MH/s in total over all mining hosts.

```sh
docker compose --profile mining build
docker compose stop miner        # if this host already mines
./bench-miner.sh                 # 1, 2, 4, 8 and N threads, N = physical cores
```

The miner mines against a throwaway node started by the script (no peers, database in tmpfs). Nothing reaches the network or an archive. Each thread count gets a 60 s warm-up and a 600 s window; the rate is the change of `hashes_computed` from the miner's `/stats`, so it does not depend on difficulty. Blocks per second come from the throwaway node, whose difficulty adjusts during the run: use them only as a sanity check. Set `WARMUP_SECONDS`, `WINDOW_SECONDS` and `SAMPLE_SECONDS` to change the timing; the default run of five thread counts takes about an hour.

The result is a Markdown table and `bench-miner-<sha>-<host>-<time>.csv` with the commit, image architecture, CPU model and core counts. Changing the starting difficulty changes genesis, so measure before genesis is frozen.

## Copy and restore an archive

Blocks below the pruning point cannot be downloaded again from ordinary nodes, so keep a copy of the archive on another host. The copy must be taken from a stopped node:

```sh
docker compose stop node
sudo rsync -a --delete /srv/qaspa/pq-testnet-2/ <backup-host>:/srv/qaspa/pq-testnet-2-copy/
docker compose start node
```

To check the copy, start a node on it on the backup host (owner 65532:65532, `archival = true`, another `EXTERNAL_IP`). It must reach the same tip as the others. A local rehearsal of this passed on a chain of about 17,000 blocks. Repeat it once on the live network after two days, when old blocks have started to fall below the pruning point.

## Stop and update

`docker compose down` stops cleanly; the grace period is 3 minutes so RocksDB can close. Never remove `QASPA_DATA_DIR` on an archive host.

To update to a compatible commit: check it out, set `QASPA_SOURCE_SHA`, `docker compose build`, `./preflight.sh`, `docker compose up -d`. A new node binary refuses a database from an incompatible admission contract and leaves it untouched; that is a reset, not an update.

## Reset (new genesis)

A reset is a new network, announced in advance. Stop everything, move the old data directory aside (keep it until the new network is checked), build the new commit and run the preflight against the new identity. Start archives first again.

Before starting any miner, confirm all three:

- [ ] a new wallet was created with the release of the new genesis, and its backup is verified;
- [ ] `PAYOUT_ADDRESS` in `.env` was replaced with `pq payout` of that wallet on every mining host;
- [ ] the old address is not used anywhere else, for example in a pool or in scripts.

## Known limits

- The images (`Dockerfile`) are distroless: no shell inside, so `docker compose exec node sh` does not work; read `docker compose logs`. Base images and Rust 1.93.0 are pinned by digest, apt build packages are not, so the build is narrowed but not reproducible. The release bundle is the reproducible path.
- `addpeer` lists only our hosts; there are no DNS seeds for `pq-testnet-2` yet. That is enough for our nodes, not for public bootstrap.

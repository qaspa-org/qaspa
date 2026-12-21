# pq-testnet-2 nodes in Docker

Run Qaspa `pq-testnet-2` nodes and a solo miner on our own servers. This is for the closed Testnet rehearsal and the first archive nodes. It is not the public release package and does not make a launch decision. Public seeds, the release bundle, Services and the checks in [the launch checklist](../../../docs/product/LAUNCH_READINESS_CHECKLIST.md#2-before-a-public-testnet) are still separate.

## What runs where

| Host role | Compose | Notes |
|---|---|---|
| Archive node | `node` | `archival = true` from the first block. Run at least two, with different providers or regions. |
| Mining host | `node` + `--profile mining` | Solo `miner-agent` over gRPC to its own node (the path CI qualifies on `pq-testnet-2`). |

Every host runs a complete node. The miner talks only to the node on its host.

| Port | Published on | Use |
|---|---|---|
| 16411 | all interfaces | P2P. Open it in the host firewall for the other hosts. During the closed rehearsal allow only our hosts. |
| 16210 | 127.0.0.1 | gRPC. Never public. |
| 17210 | 127.0.0.1 | wRPC Borsh for Services later. Never public. |

## Before the first start

Bring up a network only from a merged candidate commit. A change to the transaction-admission contract (#154) or to genesis makes a different network, so a network started from an older commit is reset, archives included.

1. **Checkout.** On each host, check out the same commit:

   ```sh
   git fetch && git checkout <candidate-sha>
   cd testnet/deploy/pq-testnet-2
   cp .env.example .env              # QASPA_SOURCE_SHA=<candidate-sha>, QASPA_DATA_DIR
   cp kaspad.toml.example kaspad.toml  # externalip, addpeer; on archive hosts keep archival = true
   ```

2. **Build the images** (about 20–40 min on a small server; or build once and `docker save | ssh host docker load`):

   ```sh
   docker compose build                       # node
   docker compose --profile mining build      # mining hosts: node + miner
   ```

3. **Prepare the data directory.** The container runs as an unprivileged user. Give it the directory:

   ```sh
   uid=$(docker run --rm --entrypoint id qaspa/kaspad:$(git rev-parse HEAD) -u)
   gid=$(docker run --rm --entrypoint id qaspa/kaspad:$(git rev-parse HEAD) -g)
   sudo mkdir -p /srv/qaspa/pq-testnet-2 && sudo chown "$uid:$gid" /srv/qaspa/pq-testnet-2
   ```

4. **Run the preflight.** It checks the commit, the image's compiled identity against `testing/fixtures/pq_address_profiles_v1.json` of the same checkout, and leftover example values:

   ```sh
   ./preflight.sh            # node-only host
   ./preflight.sh --mining   # mining host, after step 5
   ```

5. **Get a payout address** (mining hosts). Create a PQ wallet with `kaspa-cli` on the `testnet-2` network, export and verify its backup, then take `pq payout` (`qaspa-test2...`) and put it in `.env` as `PAYOUT_ADDRESS`. Keep the wallet and backup off the server. A reward is evidence only when that wallet spends it after maturity (1,000 DAA).

## Start

Start the archive nodes first, so they hold the chain from block one, then the mining host.

```sh
docker compose up -d                       # archive / plain node
docker compose --profile mining up -d      # mining host
docker compose logs -f node
```

At the first start of a new network, only the mining host needs `enable-unsynced-mining = true` in `kaspad.toml`: its newest block is genesis, which is too old to count as synced. Once blocks are flowing and the other nodes follow, remove it and run `docker compose up -d` again.

## Check

- `docker compose logs node | grep 'External address'` shows `External address is publicly routable <your IP>`. Any other result means `externalip` is not a public address and the node advertises nothing usable.
- `docker compose logs node`: peers connected (`P2P Connected to ...`) and accepted blocks.
- Every node reports the same virtual DAA score and tip within seconds of each other.
- After a restart (`docker compose restart node`) the node resumes from its database and rejoins.

## Stop and update

`docker compose down` stops cleanly; the grace period is 3 minutes so RocksDB can close. Never remove `QASPA_DATA_DIR` on an archive host.

To update to a compatible commit: check it out, set `QASPA_SOURCE_SHA`, `docker compose build`, `./preflight.sh`, `docker compose up -d`. A new node binary refuses a database from an incompatible admission contract and leaves it untouched; that is a reset, not an update.

## Reset (new genesis)

A reset is a new network, announced in advance. Stop everything, move the old data directory aside (keep it until the new network is checked), build the new commit, run the preflight against the new identity and start archives first again.

## Known limits

- `docker/Dockerfile.kaspad` and `testnet/docker/Dockerfile.miner_agent` use a floating `rust:alpine` base. The image tag names the source commit but the build is not reproducible. The release bundle is the reproducible path.
- `addpeer` lists only our hosts; there are no DNS seeds for `pq-testnet-2` yet. That is enough for our nodes, not for public bootstrap.

# Run a node

A node checks Qaspa blocks and transactions and shares them with other nodes. Running one lets you verify network activity on your own computer. **You do not need a wallet or a miner to run a node.**

This guide prepares a node for `pq-testnet-2` using Docker, without compiling software.

> **This is a test network.** Its coins have no value. The network can be reset at any time, and balances are then lost. Nothing carries over to Mainnet.

> **The testnet is in a closed rehearsal.** For public access, wait until [JOIN.md](https://github.com/qaspa-org/qaspa/blob/master/testnet/deploy/pq-testnet-2/JOIN.md) publishes real peer addresses before starting step 1. The placeholders below cannot connect you to the network.

> **Do not use release `pq-testnet-2-0.1.0`.** It is for the retired chain with another genesis. The commands below use release `0.1.3`. Check in JOIN.md that it is still the current one.

## What you need

- A computer or server with **Linux x86_64** that stays online. Ubuntu 24.04 is a good choice.
- [Docker Engine](https://docs.docker.com/engine/install/).
- An SSD with room to grow. Full history is estimated at about 80 GB a month at 10 blocks per second with nearly empty blocks. The default node removes old blocks and uses less space; watch free disk space.
- Outgoing connections to TCP `16411`. Accepting incoming connections is optional; see [Options](#options).

On ARM64, [build the images from source](../../testnet/deploy/pq-testnet-2/README.md#before-the-first-start); the published ones are x86_64 only.

If `docker` says "permission denied", put `sudo` in front of the commands below.

## 1. Start the node

On the Linux host, replace `NODE1_IP` and `NODE2_IP` with the published addresses from [JOIN.md](https://github.com/qaspa-org/qaspa/blob/master/testnet/deploy/pq-testnet-2/JOIN.md). Create the Docker network once:

```sh
docker network create qaspa
```

Then start the node:

```sh
docker run -d --name qaspa-node --network qaspa \
  --restart unless-stopped --stop-timeout 180 \
  -p 16411:16411 -p 127.0.0.1:17210:17210 \
  -v qaspa-data:/app/data \
  ghcr.io/qaspa-org/kaspad:pq-testnet-2-0.1.3 \
  /app/kaspad --pq-testnet --utxoindex --appdir=/app/data --nologfiles \
  --listen=0.0.0.0:16411 --rpclisten=0.0.0.0:16210 \
  --rpclisten-borsh=0.0.0.0:17210 \
  --nodnsseed --disable-upnp \
  --addpeer=NODE1_IP:16411 --addpeer=NODE2_IP:16411
```

The node runs in the background and restarts when Docker starts. Its data is stored in the Docker volume `qaspa-data`. This command starts only the node.

| Port | Who uses it | Open to the internet? |
|---|---|---|
| 16411 | Other nodes | Yes, if you want incoming connections |
| 17210 | An optional wallet on this computer | **No**, bound to `127.0.0.1` |
| 16210 | An optional miner inside Docker | **No**, the command does not publish it |

## 2. Check that it works

```sh
docker logs -f qaspa-node
```

Press Ctrl+C to stop reading the log; the node keeps running. Look for these checkpoints:

1. `P2P Connected to outgoing peer` means your node found another node.
2. `IBD started with peer`, then `completed successfully`, means it downloaded the chain. IBD is the first download. It is skipped when there is little to download.
3. `Accepted ... blocks ... via relay`, repeating, shows that your node is receiving new blocks.

To check which network your node is running:

```sh
docker logs qaspa-node 2>&1 | grep 'Data directory'
```

The path must contain `qaspa-pq-testnet-2`. A matching path alone does not prove the node has peers or has finished syncing.

**Optional image check.** Print the profile built into the image. This starts a separate short-lived container; it checks the image rather than your running node:

```sh
docker run --rm ghcr.io/qaspa-org/kaspad:pq-testnet-2-0.1.3 \
  /app/kaspad --pq-testnet --print-pq-profile
```

The genesis hash in the output must be `9e08ec30413cac116da00cce1d4eacc1c2fb27f8273efc64a1d0b887ee0646c0`.

## Options

To change an option, remove the container and run the command from step 1 again with the new option at the end. The blockchain stays in the volume.

```sh
docker stop qaspa-node && docker rm qaspa-node
```

- **Accept incoming connections.** Open TCP 16411 in your firewall and router, and add `--externalip=YOUR_PUBLIC_IP:16411`. Without this the node still works through its own outgoing connections.
- **Keep the full history.** Add `--archival` at the **first** start. Ordinary nodes remove old blocks; adding this option later does not recover missing history. Plan for about 80 GB a month or more at full block rate.

## Stop, update, remove

| Task | Command |
|---|---|
| Stop | `docker stop qaspa-node` |
| Start again | `docker start qaspa-node` |
| Update | Stop and remove the container as above, then run step 1 with the new release in the image name |
| Delete the blockchain too | `docker stop qaspa-node && docker rm qaspa-node && docker volume rm qaspa-data` |

Let the node stop by itself; it can take up to three minutes to close its database. Check [JOIN.md](https://github.com/qaspa-org/qaspa/blob/master/testnet/deploy/pq-testnet-2/JOIN.md) and the [release notes](https://github.com/qaspa-org/qaspa/releases) before updating: a network reset needs its own instructions. Deleting `qaspa-data` removes your local chain data and forces another sync.

## If something goes wrong

| What you see | What to do |
|---|---|
| No `P2P Connected` line | First check that JOIN.md announces an active network. Then check `--addpeer` addresses and outgoing TCP 16411 |
| `network ... already exists` | If it is the `qaspa` network you created earlier, continue with `docker run` |
| `port is already allocated` | Another program or an old container uses the port. `docker ps` shows the containers |
| The container keeps restarting | Read the end of `docker logs qaspa-node`. The usual causes are a mistyped option and a full disk |
| The disk is filling up | `docker system df -v` shows the size of `qaspa-data`. A node with `--archival` never shrinks |

**Your node setup is complete** once it connects, finishes any initial sync and receives new blocks. You can leave it running on its own.

Optional next steps: [create a wallet](create-a-wallet.md) to receive and send test coins, or follow [Mine](mine.md) to add a CPU miner and its payout wallet.

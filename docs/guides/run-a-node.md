# Run a node

A node downloads the Qaspa blockchain, checks every block itself and passes blocks on to other nodes. You need your own node to mine, and your wallet connects to it.

This guide starts a node on the public test network, `pq-testnet-2`, with Docker. No compiling.

> **This is a test network.** Its coins have no value. The network can be reset at any time, and balances are then lost. Nothing carries over to Mainnet.

> **The network has not started yet.** The addresses of the first nodes will be published in [JOIN.md](https://github.com/qaspa-org/qaspa/blob/master/testnet/deploy/pq-testnet-2/JOIN.md). Until then a node starts, but has nobody to connect to.

## What you need

- A computer or server with **Linux x86_64** that stays online. Ubuntu 24.04 is a good choice.
- [Docker Engine](https://docs.docker.com/engine/install/).
- An SSD. The full history grows by about 80 GB a month even when blocks are nearly empty. By default a node deletes old blocks and needs less.
- An open TCP port `16411`, if you want other nodes to be able to connect to you. This is optional.

On ARM64, [build the images from source](../../testnet/deploy/pq-testnet-2/README.md#before-the-first-start); the published ones are x86_64 only.

If `docker` says "permission denied", put `sudo` in front of the commands below.

## 1. Start the node

Replace `NODE1_IP` and `NODE2_IP` with the addresses from [JOIN.md](https://github.com/qaspa-org/qaspa/blob/master/testnet/deploy/pq-testnet-2/JOIN.md).

```sh
docker network create qaspa

docker run -d --name qaspa-node --network qaspa \
  --restart unless-stopped --stop-timeout 180 \
  -p 16411:16411 -p 127.0.0.1:17210:17210 \
  -v qaspa-data:/app/data \
  ghcr.io/qaspa-org/kaspad:pq-testnet-2-0.1.0 \
  /app/kaspad --pq-testnet --utxoindex --appdir=/app/data --nologfiles \
  --listen=0.0.0.0:16411 --rpclisten=0.0.0.0:16210 \
  --rpclisten-borsh=0.0.0.0:17210 \
  --nodnsseed --disable-upnp \
  --addpeer=NODE1_IP:16411 --addpeer=NODE2_IP:16411
```

The node now runs in the background and starts again after a reboot. The blockchain is stored in the Docker volume `qaspa-data`.

| Port | Who uses it | Open to the internet? |
|---|---|---|
| 16411 | Other nodes | Yes, if you want incoming connections |
| 17210 | Your wallet, on this computer | **No** |
| 16210 | Your miner, inside Docker | **No**, the command above does not publish it |

## 2. Check that it works

```sh
docker logs -f qaspa-node
```

Press Ctrl+C to stop reading the log; the node keeps running. Look for these lines, in this order:

1. `P2P Connected to outgoing peer` means your node found another node.
2. `IBD started with peer`, then `completed successfully`, means it downloaded the chain. IBD is the first download. It is skipped when there is little to download.
3. `Accepted ... blocks ... via relay`, repeating, means your node is up to date and receives new blocks.

To check which network your node is running:

```sh
docker logs qaspa-node 2>&1 | grep 'Data directory'
```

The path must contain `qaspa-pq-testnet-2`.

You can also print the network that is built into the image. This starts a separate short-lived container, so it checks the image and not your running node:

```sh
docker run --rm ghcr.io/qaspa-org/kaspad:pq-testnet-2-0.1.0 \
  /app/kaspad --pq-testnet --print-pq-profile
```

The genesis hash in the output must be `b6ef956032fadb5190a0a02d2f22efaf5e6310f9743313656a1b940d409b4db4`.

## Options

To change an option, remove the container and run the command from step 1 again with the new option at the end. The blockchain stays in the volume.

```sh
docker stop qaspa-node && docker rm qaspa-node
```

- **Accept incoming connections.** Open TCP 16411 in your firewall and router, and add `--externalip=YOUR_PUBLIC_IP:16411`. Without this the node still works through its own outgoing connections.
- **Keep the full history.** Add `--archival` at the **first** start. Other nodes delete old blocks, so you usually cannot download them later. Plan the disk for 80 GB a month or more.

## Stop, update, remove

| Task | Command |
|---|---|
| Stop | `docker stop qaspa-node` |
| Start again | `docker start qaspa-node` |
| Update | Stop and remove the container as above, then run step 1 with the new version instead of `pq-testnet-2-0.1.0` |
| Delete the blockchain too | `docker stop qaspa-node && docker rm qaspa-node && docker volume rm qaspa-data` |

Let the node stop by itself; it can take up to three minutes to close its database. New versions are listed on the [releases page](https://github.com/qaspa-org/qaspa/releases).

## If something goes wrong

| What you see | What to do |
|---|---|
| No `P2P Connected` line | Check the addresses in `--addpeer`, and that your firewall allows outgoing connections to TCP 16411 |
| `port is already allocated` | Another program or an old container uses the port. `docker ps` shows the containers |
| The container keeps restarting | Read the end of `docker logs qaspa-node`. The usual causes are a mistyped option and a full disk |
| The disk is filling up | `docker system df -v` shows the size of `qaspa-data`. A node with `--archival` never shrinks |

Next: [create a wallet](create-a-wallet.md), then [start mining](mine.md).

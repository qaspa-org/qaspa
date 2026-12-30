---
title: Check and maintain a Qaspa node
description: Diagnose peer connections, sync and storage on a pq-testnet-2 Docker node. Learn which ports to keep private and how to preserve chain data during an update.
next: false
---

# Operate a node

Use this checklist after [starting your Docker node](/pq-testnet-2/run-a-node). The current peers are in the [joining instructions](https://github.com/qaspa-org/qaspa/blob/master/testnet/deploy/pq-testnet-2/JOIN.md).

## Node connections

The only connection needed for a standalone node is to other nodes. Incoming peer connections are optional. The wallet and miner in this diagram are optional local clients.

```mermaid Peers exchange blocks with the node over TCP 16411. A local wallet uses port 17210 and a miner on the Docker network uses 16210.
flowchart TD
  A[Peers] <-->|TCP 16411| B[Your node]
  C[Wallet] -->|17210| B
  D[Miner] -->|16210| B
```

Keep the wallet interface on `127.0.0.1` and the miner interface inside the `qaspa` Docker network. Opening either RPC port to the internet will not help your node find peers.

## Check health

Run these commands in the Linux shell on the node host. Select the check you need.

::: code-group
```sh [Container]
docker ps -a --filter name=qaspa-node
```

```sh [Recent logs]
docker logs --tail 100 qaspa-node
```

```sh [Storage]
docker system df -v
df -h
```
:::

| What you see | What to check next |
| --- | --- |
| Container exited or keeps restarting | Read the last log lines. Check for an invalid option, a port in use or a full disk. |
| Running, no peers | Compare both `--addpeer` values with the published addresses and check outgoing TCP `16411`. |
| `IBD started` | Initial sync is underway. Leave the node running and wait for completion. |
| New blocks arrive via relay | Confirm [the network profile](/pq-testnet-2/run-a-node#_2-check-that-it-works). If sync has finished, the node can run unattended. |

## Plan an update

1. Compare the [release notes](https://github.com/qaspa-org/qaspa/releases) with the [joining instructions](https://github.com/qaspa-org/qaspa/blob/master/testnet/deploy/pq-testnet-2/JOIN.md). A network reset has its own procedure.
2. Record your image tag, volume name, peers and options. Allow the node to shut down cleanly.
3. Follow the [container update steps](/pq-testnet-2/run-a-node#stop-update-remove). For a compatible update, keep `qaspa-data` and the same storage settings.
4. Repeat the health checks before reconnecting a wallet or miner.

::: warning Protect your data
Removing the volume deletes your local history. An archival node cannot count on peers to supply missing old blocks. The node volume does not back up wallet keys.
:::

::: details What should I include in a problem report?
Open a [Qaspa issue](https://github.com/qaspa-org/qaspa/issues) with your OS, image tag, network, last successful checkpoint and the relevant log lines. Remove private addresses, credentials, wallet data and backup paths first.
:::

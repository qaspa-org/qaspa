---
title: Testnet status and network settings
description: Check pq-testnet-2 availability, find the release and peer list, and match your Qaspa node, wallet and mining address to the same network.
---

# Network and launch

::: warning Waiting for public peers
The [official joining instructions](https://github.com/qaspa-org/qaspa/blob/master/testnet/deploy/pq-testnet-2/JOIN.md) still list placeholders. Until real peers are published, a node can start but cannot sync from those addresses. Mining and transfers need a synced node.
:::

## Check your network

Use the joining instructions for the latest release, peer addresses and genesis hash. Release `pq-testnet-2-0.1.0` is for the retired chain: do not use its images, wallet or addresses. The new release will be linked there before the start.

| Check | Expected |
| --- | --- |
| Network | `pq-testnet-2` |
| Node flag | `--pq-testnet` |
| Wallet command | `network testnet-2` |
| Receive and payout addresses | Start with `qaspa-test2` |
| Peer connections | TCP `16411` |

If a value differs, stop and [verify your node and image](/pq-testnet-2/run-a-node#_2-check-that-it-works). Keep wallet and miner connections private. Use only peers published for this network.

## Which instructions apply?

- **Testnet** is for testing software with coins that have no monetary value. Start with the [Docker node](/pq-testnet-2/run-a-node). A reset can erase blocks and balances.
- **DevNet** is a controlled development environment. [Operator and service runbooks](/guide/development#controlled-environments) use separate configuration and data.
- **Mainnet** is the planned monetary network. It will start independently. Test keys and balances do not carry over. Follow the [roadmap](/guide/roadmap) for the remaining work.

## Why pq-testnet-2?

The number identifies a configuration. An earlier experiment, `pq-testnet-1`, used T32 to summarize network state. `pq-testnet-2` signs payments with ML-DSA-87, summarizes network state with QuHash and has a different first block (**genesis**) and Chain ID. Its number does not imply a previous public launch.

::: details What if the network resets?
Check the joining instructions again for the new release and genesis. Keep old data separate, confirm the new profile and follow the updated node instructions before reconnecting a wallet or miner. If the signature rules changed, create a new wallet and a new payout address: an old address can look valid, but its coins cannot be spent.
:::

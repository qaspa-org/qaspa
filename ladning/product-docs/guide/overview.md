---
title: What is Qaspa?
description: Learn why Qaspa starts with post-quantum signatures and a fresh ledger, how nodes and miners work together, and which testnet guide to follow.
---

# What is Qaspa?

Qaspa is building digital cash that you can hold in your own wallet and verify on your own computer. A **wallet** holds your keys, a **node** checks the rules and a **miner** proposes new blocks. You can run a node without doing either of the other jobs.

::: tip The testnet is open
You can run a node, use a wallet and mine on `pq-testnet-2`. [Network settings](/guide/network) lists what to check before connecting. The network can be reset at any time, and test coins have no monetary value.
:::

## Choose a starting point

| I want to... | Start with | How I know it worked |
| --- | --- | --- |
| Verify the network | [Run a node](/pq-testnet-2/run-a-node) | My node connects, syncs and receives new blocks. |
| Receive a test payment | [Create a wallet](/pq-testnet-2/create-a-wallet) | I have a verified backup and a receive address. |
| Mine test coins | [Solo CPU mining](/pq-testnet-2/mine) | My miner submits blocks and I can check the reward in my wallet. |
| Work on the software | [Developer guide](/guide/development) | I know which component and test to run. |

## Why start with a new ledger?

Imagine keeping savings offline for ten years. If a network retires its old signature rules while you are away, your balance could still appear on screen even if you can no longer spend it. **Inactivity does not mean giving up ownership.**

Qaspa aims to avoid an inherited migration deadline. It reuses open-source engineering from Kaspa and starts its own monetary history, with no copied balances, premine or privileged allocation. From the first block, spending a payment, change or a mining reward is designed to require a **post-quantum (PQ) signature**.

That protects a specific part of the design. Wallet recovery, network security and future upgrades each need their own testing. [See what is still being verified](/guide/roadmap).

## How a payment travels

1. Your wallet signs a payment with your keys. Any unspent remainder after the fee returns to you as **change**.
2. Your node checks the transaction and shares it with peers. Miners compete to include transactions in blocks using **proof of work**.
3. Other nodes verify the blocks independently. A **blockDAG** lets blocks refer to several earlier blocks, so the network can order work produced in parallel.

```mermaid Two blocks share an earlier parent. A later block references both parallel blocks.
flowchart TD
  A[Earlier block] --> B[Block from miner A]
  A --> C[Block from miner B]
  B --> D[Later block]
  C --> D
```

The arrows show time moving forward. Each new block records links back to its parents.

[Post-quantum payments](/guide/post-quantum-payments) · [Proof of work and blockDAG](/guide/proof-of-work-blockdag) · [Look up a term](/guide/glossary) · [Read the ownership vision](https://github.com/qaspa-org/qaspa#ownership-first-why-start-with-a-pq-genesis)

---
title: Proof of work and blockDAG in Qaspa
description: Understand how Qaspa nodes, miners and a blockDAG fit together, and what the live development network view does and does not show.
---

# Proof of work and blockDAG in Qaspa

Qaspa combines proof of work with a blockDAG to build an independently verifiable payment network. A node verifies blocks and transactions; a miner proposes blocks by doing computational work. Running a node does not require mining or handing your wallet keys to anyone.

## How do blocks form a DAG?

A block records references to earlier blocks. In a blockDAG, a block can refer to more than one parent, so blocks produced in parallel can be represented in the same history. Nodes apply the network's consensus rules to order that history and validate transactions. A diagram of a few links explains the shape; it does not by itself establish a block's finality or a network's security.

Qaspa's accepted proof-of-work and GHOSTDAG direction builds on inherited open-source engineering. Its intended monetary network has an independent genesis and distribution. [Read the project overview](/guide/overview) for why ownership and a fresh ledger matter.

## What does a miner do?

A solo miner connects to a node, receives work and tries to produce a valid block. Other nodes still check that block. Acceptance does not guarantee that its miner receives a reward; verify that a reward was assigned to your address, then wait for it to mature before spending it. The initial Stage B sequence is solo-first; pool accounting is later work, and the Mainnet mining model is not yet decided.

For the test profile, follow [solo CPU mining](/pq-testnet-2/mine) and [track mining rewards](/guide/mining-rewards). The [network status](/guide/network) explains whether public peers are available. Test rewards have no monetary value.

## What does the live graph show?

The [live BlockDAG view](https://qaspa.tech/dag/) is a bounded visualization of a controlled development network, when its data source is available. It is not a Mainnet explorer, proof of finality, or a complete history. A stale or unavailable source must not be interpreted as an authoritative live network state.

[Learn about nodes](/guide/node-operations) · [Review the roadmap](/guide/roadmap)

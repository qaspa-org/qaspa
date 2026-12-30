---
layout: home
title: Qaspa documentation
titleTemplate: false
description: Discover Qaspa's approach to post-quantum digital cash. Prepare a testnet node, create a wallet or set up solo CPU mining on pq-testnet-2.
hero:
  name: Qaspa Docs
  text: Digital cash you control
  tagline: Qaspa is building an independent payment network with post-quantum signatures from the first block. Learn how it works or prepare for the testnet.
  actions:
    - theme: brand
      text: Start here
      link: /guide/overview
    - theme: alt
      text: Check testnet status
      link: /guide/network
features:
  - title: Run a node
    icon:
      src: /node.svg
      wrap: true
      width: 24
      height: 24
      alt: ""
    details: Check blocks yourself. Set up Docker, connect to peers and verify sync. You can stop here without a wallet or miner.
    link: /pq-testnet-2/run-a-node
    linkText: Set up a node
  - title: Create a wallet
    icon:
      src: /wallet.svg
      wrap: true
      width: 24
      height: 24
      alt: ""
    details: Generate keys, verify a backup on a second device and get the right address for a payment or mining reward.
    link: /pq-testnet-2/create-a-wallet
    linkText: Back up your keys
  - title: Mine test coins
    icon:
      src: /mining.svg
      wrap: true
      width: 24
      height: 24
      alt: ""
    details: Connect a solo CPU miner to your synced node. Use your wallet's payout address and check when rewards become spendable.
    link: /pq-testnet-2/mine
    linkText: Set up solo mining
---

## Before you connect

Use the [published connection settings](https://github.com/qaspa-org/qaspa/blob/master/testnet/deploy/pq-testnet-2/JOIN.md) for `pq-testnet-2`, or browse the [Testnet Explorer](https://testnet-explorer.qaspa.tech/). Test coins have no value and will never carry over to Mainnet.

[Glossary](/guide/glossary) · [Node troubleshooting](/guide/node-operations) · [Mining rewards](/guide/mining-rewards) · [Developer reference](/guide/development) · [Roadmap](/guide/roadmap)

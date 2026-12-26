---
title: Qaspa roadmap and release milestones
description: Understand Qaspa's path from controlled testing to public testnet and Mainnet, the current scope of payments and mining, and the plans for optional privacy.
---

# Roadmap

Qaspa's goal is everyday digital cash that you can hold and verify yourself. The [network page](/guide/network) tells you whether you can connect today. The roadmap explains what each milestone must demonstrate.

## From testing to real payments

| Milestone | What it should demonstrate |
| --- | --- |
| Controlled DevNet | Nodes, wallet, mining and services work together in a known environment and can recover after interruption. |
| Public Testnet | Independent operators can identify the same network, connect, sync and test payments and rewards with valueless coins. |
| Mainnet | A fresh monetary genesis, fair launch rules, compatible releases and recovery procedures have passed the required review and tests. |

A software release can be available before a network opens. Check the [launch checklist](/reference/generated/docs/product/launch_readiness_checklist) for the evidence each stage requires.

## What comes first?

**Transparent payments and recovery (Stage B).** The initial scope covers post-quantum authorization for payments, change and mining rewards. Owners need to be able to restore keys and spend funds after recovery. A signature scheme alone cannot establish the security of the whole network.

**Solo mining first.** Test the path from a mined block to a reward the owner can spend. Pool accounting comes later. The Mainnet mining model and support for particular ASIC devices still require separate decisions and testing.

**Optional receiving privacy (Stage A).** Later work aims to make it harder to link payments to the same recipient while keeping the earlier payment rules compatible. Amounts and the transaction graph would remain public.

## Read the evidence

- [Product scope](/reference/generated/docs/product/qaspa_mvp) defines the planned work and the order of delivery.
- [Engineering status](/reference/generated/docs/product/status) records dated results. Check the network and revision attached to each result.
- [Research library](https://github.com/qaspa-org/qaspa/blob/master/docs/product/research/README.md) collects comparisons and experiments. Only accepted decisions define the product.

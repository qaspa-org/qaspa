---
title: Qaspa developer guide and architecture
description: Find the Rust node, wallet, solo miner and services in the Qaspa repository. Choose build instructions, a payment specification or the Explorer API contract.
---

# Source and development

Start in the [Qaspa repository](https://github.com/qaspa-org/qaspa) and follow [Build and test](/reference/generated/docs/development) for the development environment. If you just want to join the test network, use the [Docker node guide](/pq-testnet-2/run-a-node).

## Find the right component

| Task | Start here |
| --- | --- |
| Build the Rust node or run a package test | [Build instructions](/reference/generated/docs/development#building) and [tests](/reference/generated/docs/development#testing) |
| Understand what a wallet signs and a node verifies | [PQ payment v1](/reference/generated/docs/protocol/pq_payment_v1) |
| Look up a block, address or transaction from an application | [Explorer REST endpoints](/reference/generated/docs/explorer/05_go_rest_api_endpoints_contract#endpoints) |
| Check whether a feature is in scope | [Roadmap](/guide/roadmap) and [product scope](/reference/generated/docs/product/qaspa_mvp) |

## How the pieces fit

```mermaid The wallet sends signed transactions to a node. The miner submits blocks. An indexer reads node data for the Explorer API.
flowchart TD
  W[Wallet] -->|Signed payments| N[Node]
  M[Miner] -->|Proposed blocks| N
  N -->|Block data| I[Indexer]
  I --> A[Explorer API]
```

The node validates transactions and blocks. The indexer builds a searchable view. If the explorer falls behind, [check the index and API](/reference/generated/services/release-bundle/runbook#_11-diagnose-stale-api-socket-explorer-views) before assuming a payment failed.

## Controlled environments

These references describe development and recovery exercises. Keep their data, ports, profiles and configurations separate from [testnet settings](/guide/network).

- **Node administration** · [Cockpit walkthrough](/reference/generated/operator/runbook) for a first installation, then [node and bridge roles](/reference/generated/operator/readme) for settings and upgrades.
- **Mining integration** · [Stratum bridge](/reference/generated/bridge/docs/readme) for a controlled DevNet. The solo testnet miner connects directly to its node.
- **Application services** · [Service operations](/reference/generated/services/release-bundle/runbook) for installation, backups, recovery and troubleshooting.

The source link on each reference identifies the exact revision used to build the page. Check that revision against your software before copying commands.

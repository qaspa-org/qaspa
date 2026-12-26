---
title: Qaspa glossary
description: Decode the terms in Qaspa node logs and wallet balances, from peer sync and blockDAG to payout addresses, DAA score and mature mining rewards.
---

# Glossary

## Nodes and networks

| Term | What it means |
| --- | --- |
| Node | Software that checks blocks and transactions against the network rules. |
| Peer / P2P | Another node connected directly to yours. Peer-to-peer connections carry blocks and transactions. |
| IBD | Initial block download. Your node catches up with the network. A miner reporting `IsInIBD` needs to wait. |
| Genesis / Chain ID | The first block and the identifier that distinguish a network from other networks. |
| Pruned / archival | A pruned node discards older data. An archival node keeps history from the point it began collecting it. |
| RPC | An interface programs use to talk to your node. Keep it on your machine or private Docker network. |

[Check node health](/guide/node-operations)

## Wallets and payments

| Term | What it means |
| --- | --- |
| Post-quantum (PQ) | Designed to withstand attacks using a future quantum computer. Here it describes the signatures used to authorize spending. |
| Key batch | A set of wallet keys created together. Protect each new batch with a verified backup. |
| Address | A destination for coins. Use a receive address for a payment and a payout address for mining. |
| Change | What returns to your wallet when the inputs to a payment exceed the amount sent plus the fee. |
| Sompi | The amount unit used by the wallet. One coin equals 100,000,000 sompi. |

[Create and back up a wallet](/pq-testnet-2/create-a-wallet)

## Blocks and mining

| Term | What it means |
| --- | --- |
| Proof of work (PoW) | The computational work a miner must demonstrate when proposing a block. Nodes check the result. |
| BlockDAG | A directed acyclic graph of blocks. A block can reference several parents, allowing parallel blocks to share a history. |
| Hashrate | The number of mining attempts per second. Your share of total hashrate affects how often you might find a block. |
| DAA score | A measure of network progress used for difficulty adjustment and reward maturity. It advances with the network. |
| Immature reward | A mining reward that appears in the wallet but cannot be spent yet. |

[Follow a reward from block to balance](/guide/mining-rewards)

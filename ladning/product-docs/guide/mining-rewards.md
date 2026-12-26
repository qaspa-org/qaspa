---
title: When can I spend a Qaspa mining reward?
description: Follow a pq-testnet-2 solo mining submission to the wallet, distinguish immature from spendable rewards and diagnose a missing balance.
next: false
---

# Track mining rewards

The [solo miner](/pq-testnet-2/mine) reports blocks. The [wallet](/pq-testnet-2/create-a-wallet) tells you what you can spend. A rising block counter alone cannot tell you how much the wallet controls.

## Follow a reward

```mermaid Check a submitted block in the miner log. Look for the reward in your wallet, then wait for maturity before spending.
flowchart TD
  A[Block submitted to node] -->|Check wallet| B[Reward appears as immature]
  B -->|Network advances| C[Reward becomes spendable]
```

1. Check the miner log with `docker logs --tail 50 qaspa-miner`. A successful submission means your node accepted the block.
2. [Reconnect your wallet](/pq-testnet-2/create-a-wallet#next-time) and run `pq balance`. Check that a reward appears for the payout address you supplied.
3. Wait for **1,000 DAA score units** of network progress. At the target rate that takes about 100 seconds. A slower testnet takes longer.

## Read the balance

For example, suppose the wallet reports these amounts in [sompi](/guide/glossary#wallets-and-payments).

| Field | Example | Meaning |
| --- | ---: | --- |
| `total` | 150,000,000 | 1.5 test coins in the wallet |
| `immature` | 100,000,000 | 1 test coin still waiting for maturity |
| `spendable` | 50,000,000 | 0.5 test coins available, including what you need for fees |

This example illustrates a balance. Reward amounts and time between blocks vary.

## Diagnose a missing reward

::: details The miner has not found a block
Check [network availability](/guide/network), then [node sync](/guide/node-operations#check-health). If the miner reports `IsInIBD`, let the node catch up. On a synced network the wait depends on your share of mining power and chance.
:::

::: details A block was submitted but my balance is empty
Check the wallet network (`testnet-2`), node sync and the full `pq payout` address against the one used to start the miner. The `qaspa-test2` prefix alone does not identify your wallet. If the address is wrong, [stop and reconfigure the miner](/pq-testnet-2/mine#change-or-stop). This affects future work only.
:::

::: details I see a reward but cannot send it
Check `spendable` again after the network advances. Allow room for the fee. Before retrying an interrupted payment, [check the saved operation](/pq-testnet-2/create-a-wallet#send-a-payment).
:::

Only use spare CPU capacity you are allowed to use. Test coins have no monetary value. No pool account or specialized mining hardware is needed for this guide.

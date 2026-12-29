# Mine

Mining uses computing power to create new blocks and earn test-coin rewards. This guide adds a CPU miner to your own Qaspa node. Running a node alone does not mine or earn rewards.

This is **solo mining**: your miner works with your own node and uses your wallet's payout address. No pool or registration is needed for this path.

> **The testnet is in a closed rehearsal.** For public access, wait until [JOIN.md](https://github.com/qaspa-org/qaspa/blob/master/testnet/deploy/pq-testnet-2/JOIN.md) publishes real peer addresses.

> **Do not use a payout address from release `0.1.0`.** Addresses made with release `pq-testnet-2-0.1.0` belong to the retired chain. The miner cannot tell them apart and accepts them, but rewards paid to them can never be spent.

> **Test coins have no value.** The network may reset, and nothing carries over to Mainnet. Do not rent hardware to mine them.

## What you need

1. The Docker node from [Run a node](run-a-node.md), connected to peers and finished syncing. Its log should repeat `Accepted ... blocks ... via relay`.
2. A backed-up wallet created with release `0.1.2` or `0.1.3`, and its address from `pq payout`: [Create a wallet](create-a-wallet.md).
3. CPU cores to spare on that Linux x86_64 host. This miner uses the processor, not the graphics card.

Check your hosting provider's terms before mining; many forbid it. There is no faucet for this Testnet. You can also get test coins through an ordinary payment from someone with mature rewards.

## 1. Start the miner

Run this in the Linux shell on the node's host. It expects the node container to be called `qaspa-node` on the Docker network `qaspa`, as in the node guide.

Replace `YOUR_PAYOUT_ADDRESS` with the full address from `pq payout` of a wallet created with release `0.1.2` or `0.1.3`. The command uses release `0.1.3`; check in JOIN.md that it is still the current one. `THREADS=2` starts two mining threads; lower it if the host needs more CPU for the node or other work.

```sh
docker run -d --init --name qaspa-miner --network qaspa \
  --restart unless-stopped \
  -e MINING_MODE=solo \
  -e NODE_GRPC_URL=grpc://qaspa-node:16210 \
  -e PAYOUT_ADDRESS=YOUR_PAYOUT_ADDRESS \
  -e THREADS=2 \
  ghcr.io/qaspa-org/miner-agent:pq-testnet-2-0.1.3
```

## 2. Check that it works

```sh
docker logs -f qaspa-miner
```

`Block submitted successfully! Total blocks: 1` means the node accepted a submitted block. The counter rises with successful submissions; use the wallet balance below to check rewards. Press Ctrl+C to stop reading; the miner keeps running.

How often you find a block depends on your share of the total mining power, and on luck. Several minutes without a block can be normal.

## 3. See your coins

Open the [wallet command line](create-a-wallet.md#next-time) and run:

```text
connect ws://127.0.0.1:17210
pq open me
pq balance
```

Replace `me` if you chose another wallet name. The last line shows amounts in sompi: **1 coin = 100,000,000 sompi**. `total` includes immature rewards; `spendable` is what you can use now.

New rewards are marked `immature`. They mature after 1,000 DAA score units, about 100 seconds at the target 10 blocks per second. This follows chain progress, not a wall-clock timer; a slower network takes longer. Once `spendable` is positive, you can [send a payment](create-a-wallet.md#send-a-payment).

## Change or stop

| Task | Command |
|---|---|
| Stop | `docker stop qaspa-miner` |
| Start again | `docker start qaspa-miner` |
| Change threads or address, or update | `docker stop qaspa-miner && docker rm qaspa-miner`, then run step 1 with the new values or release tag |

Stopping the miner leaves the node running and does not remove wallet keys or existing rewards. Check the release notes before updating.

## If something goes wrong

| What you see | What to do |
|---|---|
| `IsInIBD` | The node is still downloading the chain or has no connection to other nodes. Check its log and wait |
| `Invalid gRPC URL host` | Use the name of the node's container, `qaspa-node`, not an IP address |
| The miner cannot connect to the node | Check with `docker ps` that `qaspa-node` runs, and that both containers use `--network qaspa` |
| The address is refused | It must be the address from `pq payout` and start with `qaspa-test2` |
| The computer is slow | Use a smaller `THREADS` |

Report other problems in [Qaspa issues](https://github.com/qaspa-org/qaspa/issues). Never post wallet files, passwords or recovery words.

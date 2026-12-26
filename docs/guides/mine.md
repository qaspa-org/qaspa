# Mine

Mining creates new blocks and pays you for them. There is no faucet on the test network, so mining is the usual way to get your first test coins.

This is **solo mining**: your miner works for your own node, and the whole reward of every block you find goes to your address. There is no pool and no registration.

> **Test coins have no value.** Do not rent hardware to mine them.

## What you need

1. A node that is up to date: [Run a node](run-a-node.md). Check that its log repeats `Accepted ... blocks ... via relay`.
2. Your payout address, from `pq payout`: [Create a wallet](create-a-wallet.md).
3. A processor with cores to spare. The miner uses the processor, not the graphics card.

Many hosting providers forbid mining or stop servers that do it. Read their terms first.

## 1. Start the miner

Run this on the computer with the node. Replace `YOUR_PAYOUT_ADDRESS`. `THREADS` is the number of processor cores to use; leave at least one for the node.

```sh
docker run -d --init --name qaspa-miner --network qaspa \
  --restart unless-stopped \
  -e MINING_MODE=solo \
  -e NODE_GRPC_URL=grpc://qaspa-node:16210 \
  -e PAYOUT_ADDRESS=YOUR_PAYOUT_ADDRESS \
  -e THREADS=2 \
  ghcr.io/qaspa-org/miner-agent:pq-testnet-2-0.1.0
```

## 2. Check that it works

```sh
docker logs -f qaspa-miner
```

`Block submitted successfully! Total blocks: 1` means you found a block and your node accepted it. Each new block raises the number. Press Ctrl+C to stop reading; the miner keeps running.

How often you find a block depends on your share of the total mining power, and on luck. Several minutes without a block can be normal.

## 3. See your coins

In the [wallet](create-a-wallet.md#next-time):

```text
connect ws://127.0.0.1:17210
pq open me
pq balance
```

The last line shows the sum in sompi (1 coin is 100,000,000 sompi): `total` is everything, `spendable` is what you can use now.

New rewards are marked `immature`. A reward can be spent only after 1,000 DAA, about 100 seconds when the network runs at its full 10 blocks per second. While the network is young and slower, it takes longer. Then you can [send a payment](create-a-wallet.md#send-a-payment).

## Change or stop

| Task | Command |
|---|---|
| Stop | `docker stop qaspa-miner` |
| Start again | `docker start qaspa-miner` |
| Change threads or address, or update | `docker rm -f qaspa-miner`, then run step 1 again with the new values |

Stopping the miner does not affect the node or your coins.

## If something goes wrong

| What you see | What to do |
|---|---|
| `IsInIBD` | The node is still downloading the chain or has no connection to other nodes. Check its log and wait |
| `Invalid gRPC URL host` | Use the name of the node's container, `qaspa-node`, not an IP address |
| The miner cannot connect to the node | Check with `docker ps` that `qaspa-node` runs, and that both containers use `--network qaspa` |
| The address is refused | It must be the address from `pq payout` and start with `qaspa-test2` |
| The computer is slow | Use a smaller `THREADS` |

Report other problems in [Qaspa issues](https://github.com/qaspa-org/qaspa/issues). Never post wallet files, passwords or recovery words.

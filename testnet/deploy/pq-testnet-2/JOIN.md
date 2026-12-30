# Join pq-testnet-2

**Test coins have no value. The network can be reset at any time, and balances are then lost. Nothing carries over to Mainnet.**

**The current release is 0.1.4.** It keeps the existing chain and genesis: node data, wallets and coins stay as they are.

**Update your wallet if you use 0.1.3 or older.** The new one connects again by itself after a lost connection: [how to update](../../../docs/guides/create-a-wallet.md#1-download).

1. [Run a node](../../../docs/guides/run-a-node.md)
2. [Create a wallet](../../../docs/guides/create-a-wallet.md)
3. [Mine](../../../docs/guides/mine.md)

**Do not use a wallet or payout address from release 0.1.0.** Its addresses look the same and a miner accepts them, but coins sent to them can never be spent. Create new ones for this genesis.

Existing wallets and payout addresses created with release 0.1.2 or 0.1.3 remain valid on 0.1.4. You do not need to recreate them.

You need Linux x86_64 and Docker. Nothing has to be compiled.

| | |
|---|---|
| Network | `pq-testnet-2`, `testnet-2` in the wallet |
| P2P peers | `testnet.qaspa.tech:16411`, `testnet-02.qaspa.tech:16411` |
| Wallet wRPC | `wss://testnet-rpc.qaspa.tech` |
| Explorer | [testnet-explorer.qaspa.tech](https://testnet-explorer.qaspa.tech/) |
| Release | [`pq-testnet-2-0.1.4`](https://github.com/qaspa-org/qaspa/releases/tag/pq-testnet-2-0.1.4), source commit `545eaa7bcb389e71c5516e917e7da00ac91bedc4` |
| Genesis | `9e08ec30413cac116da00cce1d4eacc1c2fb27f8273efc64a1d0b887ee0646c0` |
| Addresses | `qaspa-test2...` |
| Block rate | 10 per second |
| Reward maturity | 1,000 DAA, about 100 seconds at full rate |

kaspad accepts IPv4 literals in `--addpeer`. The node guide resolves both DNS names before passing their addresses to kaspad. The public wallet endpoint works without a local node.

## Good to know

If the network is reset, we announce a new release and genesis here. Old blocks and coins do not carry over.

To build the images yourself, for example on ARM64, see [the deployment notes](README.md#before-the-first-start). The wallet creates keys and signs payments only on Linux x86_64.

Report problems in [Qaspa issues](https://github.com/qaspa-org/qaspa/issues). Never post wallet files, passwords or recovery words.

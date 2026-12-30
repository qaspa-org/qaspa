# Join pq-testnet-2

**Test coins have no value. The network can be reset at any time, and balances are then lost. Nothing carries over to Mainnet.**

**Public connection endpoints for 0.1.3 are available below.** This release keeps the existing chain and genesis, including blocks and test rewards from the closed rehearsal.

1. [Run a node](../../../docs/guides/run-a-node.md)
2. [Create a wallet](../../../docs/guides/create-a-wallet.md)
3. [Mine](../../../docs/guides/mine.md)

**Do not use a wallet or payout address from release 0.1.0.** Its addresses look the same and a miner accepts them, but coins sent to them can never be spent. Create new ones for this genesis.

Existing wallets and payout addresses created with release 0.1.2 remain valid on 0.1.3. You do not need to recreate them.

You need Linux x86_64 and Docker. Nothing has to be compiled.

| | |
|---|---|
| Network | `pq-testnet-2`, `testnet-2` in the wallet |
| P2P peers | `testnet.qaspa.tech:16411`, `testnet-02.qaspa.tech:16411` |
| Wallet wRPC | `wss://testnet-rpc.qaspa.tech` |
| Explorer | [testnet-explorer.qaspa.tech](https://testnet-explorer.qaspa.tech/) |
| Release | [`pq-testnet-2-0.1.3`](https://github.com/qaspa-org/qaspa/releases/tag/pq-testnet-2-0.1.3), source commit `bee8bfc2b2c0b3e78496acad6e7db74ec333256f` |
| Genesis | `9e08ec30413cac116da00cce1d4eacc1c2fb27f8273efc64a1d0b887ee0646c0` |
| Addresses | `qaspa-test2...` |
| Block rate | 10 per second |
| Reward maturity | 1,000 DAA, about 100 seconds at full rate |

Version 0.1.3 accepts IPv4 literals in `--addpeer`. The node guide resolves both DNS names before passing their addresses to kaspad. The public wallet endpoint works without a local node.

## Team rehearsal

Use a clean node data directory and the release from the table above. Ask the team for the authorized peer addresses or private route. Verify the genesis and Chain ID before beginning initial sync. Confirm that the node reaches the live chain, then disconnect only its first peer route and verify that it continues to receive blocks through the other peer without restarting. Keep RPC and the administrative interfaces private.

Record the platform, release and observed result. Have a teammate who did not write the instructions follow them from scratch. This rehearsal covers the instructions and private connectivity. The public discovery route and independently operated nodes are tracked separately in the [launch checklist](../../../docs/product/LAUNCH_READINESS_CHECKLIST.md#2-before-a-public-testnet).

If the network is reset, we announce a new release and genesis here. Old blocks and coins do not carry over.

To build the images yourself, for example on ARM64, see [the deployment notes](README.md#before-the-first-start). The wallet creates keys and signs payments only on Linux x86_64.

Report problems in [Qaspa issues](https://github.com/qaspa-org/qaspa/issues). Never post wallet files, passwords or recovery words.

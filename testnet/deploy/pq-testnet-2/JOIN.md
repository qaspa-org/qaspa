# Join pq-testnet-2

**Test coins have no value. The network can be reset at any time, and balances are then lost. Nothing carries over to Mainnet.**

**The network has not started yet.** The addresses of the first nodes will replace the placeholders below.

1. [Run a node](../../../docs/guides/run-a-node.md)
2. [Create a wallet](../../../docs/guides/create-a-wallet.md)
3. [Mine](../../../docs/guides/mine.md)

You need Linux x86_64 and Docker. Nothing has to be compiled.

| | |
|---|---|
| Network | `pq-testnet-2`, `testnet-2` in the wallet |
| Our nodes | `<NODE1_IP>:16411`, `<NODE2_IP>:16411` |
| Release | [`pq-testnet-2-0.1.0`](https://github.com/qaspa-org/qaspa/releases/tag/pq-testnet-2-0.1.0), source commit `c9f0f63add818db71ecd50e753da66155cf7bc91` |
| Genesis | `b6ef956032fadb5190a0a02d2f22efaf5e6310f9743313656a1b940d409b4db4` |
| Addresses | `qaspa-test2...` |
| Block rate | 10 per second |
| Reward maturity | 1,000 DAA, about 100 seconds at full rate |

If the network is reset, we announce a new release and genesis here. Old blocks and coins do not carry over.

To build the images yourself, for example on ARM64, see [the deployment notes](README.md#before-the-first-start). The wallet creates keys and signs payments only on Linux x86_64.

Report problems in [Qaspa issues](https://github.com/qaspa-org/qaspa/issues). Never post wallet files, passwords or recovery words.

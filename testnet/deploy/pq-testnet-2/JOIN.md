# Join pq-testnet-2

**Test coins have no value. The network can be reset at any time, and balances are then lost. Nothing carries over to Mainnet.**

You need Docker and a regular `git clone`. A node runs on x86_64 and ARM64. The wallet creates keys and signs payments **only on Linux x86_64** (a server or a virtual machine; WSL is not tested). It does not work natively on macOS or Windows.

| | |
|---|---|
| Network | `pq-testnet-2`, `testnet-2` in the wallet |
| Genesis | `b6ef956032fadb5190a0a02d2f22efaf5e6310f9743313656a1b940d409b4db4` |
| Addresses | `qaspa-test2...` |
| Block rate | 10 per second |
| Reward maturity | 1,000 DAA, about 100 seconds at full rate |
| Our nodes | `<NODE1_IP>:16411`, `<NODE2_IP>:16411` |
| Source commit | `<SOURCE_SHA>` |

## 1. Run a node

```sh
git clone https://github.com/qaspa-org/qaspa.git && cd qaspa
git checkout <SOURCE_SHA>
SHA=$(git rev-parse HEAD)
for t in node miner; do
  docker build -f testnet/deploy/pq-testnet-2/Dockerfile --target $t --build-arg QASPA_SOURCE_SHA=$SHA -t qaspa-$t .
done

docker network create qaspa
docker run -d --name qaspa-node --network qaspa --restart unless-stopped --stop-timeout 180 \
  -p 16411:16411 -p 127.0.0.1:17210:17210 -v qaspa-data:/app/data qaspa-node \
  /app/kaspad --pq-testnet --utxoindex --appdir=/app/data --nologfiles \
  --listen=0.0.0.0:16411 --rpclisten=0.0.0.0:16210 --rpclisten-borsh=0.0.0.0:17210 \
  --nodnsseed --disable-upnp --addpeer=<NODE1_IP>:16411 --addpeer=<NODE2_IP>:16411
docker logs -f qaspa-node
```

- The log must show `P2P Connected to outgoing peer` and then accepted blocks.
- Never publish ports 16210 and 17210 on a public address.
- By default the node deletes old blocks, which is enough to mine and pay. To keep the whole history, add `--archival` after `--pq-testnet`; it grows by about 80 GB a month.
- To accept incoming connections, open TCP 16411 and add `--externalip=<YOUR_PUBLIC_IP>:16411`. Without that the node still works through outgoing connections.

## 2. Create a wallet (Linux x86_64)

Build with Rust 1.93.0. On Ubuntu or Debian first install `build-essential protobuf-compiler libprotobuf-dev clang libclang-dev pkg-config`.

```sh
cargo build --release --locked -p kaspa-cli --bin kaspa-cli
mkdir -p ~/qaspa-backups
./target/release/kaspa-cli
```

Inside the wallet:

```text
network testnet-2
connect ws://127.0.0.1:17210
pq create me
pq keys generate 2 2 1
pq backup export /home/<you>/qaspa-backups/me-0.wallet
pq backup verify 0 /home/<you>/qaspa-backups/me-0.wallet
pq backup custody 0 <sha256 printed by export> <where the copy is kept>
pq payout
```

Keep a copy of the backup on another device. Every later `pq keys generate` needs its own export, verify and custody.

## 3. Mine

There is no faucet: coins come from mining or from another participant.

```sh
docker run -d --init --name qaspa-miner --network qaspa --restart unless-stopped \
  -e MINING_MODE=solo -e NODE_GRPC_URL=grpc://qaspa-node:16210 \
  -e PAYOUT_ADDRESS=<your pq payout address> -e THREADS=2 qaspa-miner
docker logs -f qaspa-miner
```

`Block submitted successfully` means the node took the block. `IsInIBD` means the node is still syncing or has no peer. Many hosting providers forbid mining, so read their terms first.

## 4. Send a payment

Amounts are whole sompi; 1 coin is 100,000,000 sompi.

After every restart of the wallet, connect to your node again with its full address. The wallet remembers the network but not the node, and `connect` without an address looks for a public one.

```text
connect ws://127.0.0.1:17210
pq open me
pq balance
pq send <qaspa-test2 address> 100000000 1000000
pq status <operation>
```

The last number is the highest fee you accept. `pq send` prints the operation id. `pq status <operation>` asks the node: `accepted` means the payment is in the chain. Without the id, `pq status` lists saved payments and does not ask the node.

If a payment is interrupted, use `pq status` and `pq resume <operation>`; do not send it again.

## Stop, update, reset

- Stop: `docker stop qaspa-miner qaspa-node`. The data stays in the `qaspa-data` volume.
- Update: check out the announced commit, build again and recreate the containers with the same volume.
- Reset: we announce a new commit and genesis. Old blocks and coins do not carry over.

Report problems in [Qaspa issues](https://github.com/qaspa-org/qaspa/issues). Never post wallet files, passwords or recovery words.

# Qaspa application and operator services

This directory contains Qaspa's explorer, REST API, indexing, real-time delivery, mining-pool, faucet and service-test implementations. Together with the Rust node and local testnet tooling, they provide the application and operator foundation for a **fast, scalable blockDAG network with post-quantum security and optional privacy**.

The sources were consolidated into the canonical monorepo in [merged PR #17](https://github.com/qaspa-org/qaspa/pull/17). Active integration work in [PR #20](https://github.com/qaspa-org/qaspa/pull/20) extends this foundation with API hardening, dependency readiness and automated live-network/browser verification.

See the [project vision and implementation inventory](../README.md) for the cryptographic and consensus layers, and the [monorepo guide](../docs/monorepo.md) for component prerequisites and source provenance.

## Components already in the repository

| Directory | Implementation | Development entry point |
| --- | --- | --- |
| [`explorer/`](explorer/) | React Router interface for blocks, transactions, addresses and network data | `npm ci && npm run dev`; tests, typecheck and build scripts in `package.json` |
| [`api/`](api/) | Go REST API with application/use-case and PostgreSQL repository layers | `make build`; configuration in [`.env.example`](api/.env.example) |
| [`indexer/`](indexer/) | Block/transaction indexing: the Rust writer ([`indexer/rust/`](indexer/rust/)), the only writer of the live-chain harness, the release bundle and Compose (`db-filler`); Python read-only probes and live checks (`tests/`) | `cargo build --release --locked -p simply-kaspa-indexer` in `indexer/rust`; image `indexer/rust/docker/Dockerfile` |
| [`socket/`](socket/) | Python Socket.IO delivery for explorer updates | `Dockerfile`, `Pipfile`, `main.py` |
| [`pool/`](pool/README.md) | Mining-pool, share/accounting and payment-processor source | Build the local WASM SDK first; see the component README |
| [`faucet/`](faucet/README.md) | Rust faucet API and frontend for development networks | `config/` and the component README |
| [`e2e-tests/explorer/`](e2e-tests/explorer/README.md) | API and indexed-data integration suites; browser tests are in [`explorer/tests/e2e/`](explorer/tests/e2e/) | Dedicated testnet and Docker prerequisites |
| [`scripts/`](scripts/) | Development and operator helpers | Review the selected script and its environment |

The service stack complements the [Rust core](../kaspad/), [Stratum bridge](../bridge/docs/README.md), [wallet implementation](../wallet/) and [testnet controller](../testnet/controller/). Keeping these sources in one repository makes cross-component contracts and changes reviewable together.

## Integration progress

**Status snapshot: 5 December 2026.**

| Stage | Available work | Evidence and boundary |
| --- | --- | --- |
| Source consolidation | Service implementations, package manifests, Compose configuration, component workflows and preserved provenance | [PR #17](https://github.com/qaspa-org/qaspa/pull/17) is merged |
| Component verification | Explorer tests/typecheck/build, API short tests/build, Python checks and manual pool/faucet workflows | [Workflow definitions](../.github/workflows/); current run results must be checked separately |
| Live service qualification | API security/readiness improvements and a devnet → indexer → PostgreSQL → API → Socket.IO → browser workflow implemented in an open branch | [PR #20](https://github.com/qaspa-org/qaspa/pull/20), [current checks](https://github.com/qaspa-org/qaspa/pull/20/checks) |
| PQ payment integration | Network identity, PQ receiving/spending and wallet-recovery contracts being reconciled with node and service behavior | [Sync plan: PR #18](https://github.com/qaspa-org/qaspa/pull/18), [PQ invoice proposal: PR #19](https://github.com/qaspa-org/qaspa/pull/19) |

PR #20's live pipeline exercises the data path across actual services rather than relying only on individual component builds. Its successful execution is a separate verification result; the presence of the workflow is not a PASS. Wallet signing/recovery, PQ miner payouts and reorganization handling require their own acceptance scenarios.

## Development setup

The component command examples below start at the repository root and then enter the relevant service directory. There is no single package-manager installation for the entire monorepo.

Explorer (Node.js 22):

```sh
cd services/explorer
npm ci
npm test
npm run typecheck
npm run build
npm run dev
```

REST API (use the Go version declared in [`go.mod`](api/go.mod)):

```sh
cd services/api
make test-unit
make build
```

From the repository root, validate the shared development configuration before starting it. Compose runs a `pq-devnet-1` node (`--pq-devnet`, the live-chain harness flags) and the Rust indexer writer (`db-filler`, `ADDRESS_PROFILE=pq-devnet-1`, stealth indexing off). The indexer, the API and the socket server verify that profile's Genesis hash, so Compose requires it as an input. kaspad accepts only loopback listeners on `pq-devnet-1`, so the services that call the node (`db-filler`, `rest-api`, `socket-server`, `miner`) run in the node container's network namespace and reach it at `127.0.0.1:16110`; the node's RPC is not published to the host. A fresh chain has only Genesis: the indexer waits until a miner makes the node's newest block recent. The opt-in `miner` service (profile `mining`) mines to `PAYOUT_ADDRESS`, by default the public test corpus key 0 address:

```sh
# the pq-devnet-1 Genesis (consensus/core/src/config/genesis.rs, docs/protocol/PQ_PAYMENT_V1.md)
export EXPECTED_GENESIS_HASH=1975a83480fb493e8dc0af0a3aea4d9855e59c3269910c9faef6db1d08986cf8
docker compose -f services/docker-compose.yml config --quiet
docker compose -f services/docker-compose.yml up --build                    # no blocks until a miner runs
docker compose -f services/docker-compose.yml --profile mining up --build   # with the miner
```

Configure local credentials, ports, persistent volumes and the intended development network before starting services. Detailed Python, pool, faucet and E2E commands are in the [monorepo guide](../docs/monorepo.md). For the additional live pipeline in PR #20, follow that PR's branch-specific instructions.

<!-- coderabbit-ai-generated:v1 -->

<!-- coderabbit-ai-generated-section:v1:5124eb1dc5f2e62ab2ee866bbc81823718d186900cad613069bc5ba1d36ce4e1 -->

### Socket.IO node transport

Each `KASPAD_HOST_n` still takes `host:port`. The socket service uses plaintext gRPC for IPv4 loopback addresses and treats `localhost` as `127.0.0.1`. For any other host it requires TLS and verifies the server certificate against the configured hostname or IP address. It never falls back to plaintext. The expected genesis and network settings still select the chain.

Before upgrading a remote connection, either use a TLS endpoint with a matching certificate in gRPC's trust store (a private CA can be supplied via `GRPC_DEFAULT_SSL_ROOTS_FILE_PATH`), or use an authenticated tunnel to the node's loopback RPC listener and configure its local loopback address and port. The TLS endpoint must itself have a trusted path to the node.

The live-chain browser harness uses Docker host networking to reach the local node. With Docker Desktop 4.34 or later, enable host networking before running the harness.

<!-- /coderabbit-ai-generated:v1 -->

## Release qualification

These are implemented development components; production qualification is ongoing. Use controlled networks and test assets.

The pool's target calculation, network identity and post-quantum payout path still need qualification. The faucet's placeholder key derivation and classical signing path are not a production PQ payout implementation. The pool's Flutter dashboard also references an external local dependency, so that frontend is not yet reproducible from this checkout alone.

Optional privacy is the product direction. Existing stealth-related service code does not establish post-quantum privacy; the new one-time invoice design is tracked in [PR #19](https://github.com/qaspa-org/qaspa/pull/19). Its proposed receiver-unlinkability property retains transparent amounts and depends on private invoice delivery, avoiding reuse and careful wallet behavior; see the [security and privacy scope](../README.md#privacy-and-security-scope).

## Open-source collaboration

Useful contributions include reproducible full-stack fixtures, independent network-identity checks, wallet/service compatibility tests, observable recovery scenarios and measured resource requirements. These service-level deliverables support the [project's post-quantum research and collaboration priorities](../README.md#open-source-research-and-collaboration), including reusable migration tooling and controlled pilots.

Component licenses and notices remain in place. See [source provenance](../docs/monorepo.md#source-preservation-and-provenance) and each component's license before reuse.

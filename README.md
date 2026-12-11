# Qaspa

**Building digital cash for the post-quantum era.**

Kaspa's blockDAG foundation. ML-DSA signatures. Privacy by choice.

Qaspa is building a fast, scalable proof-of-work blockDAG on [Rusty Kaspa](https://github.com/kaspanet/rusty-kaspa), bringing together **post-quantum transaction security**, **optional privacy**, and the infrastructure for everyday payments. The goal is straightforward: make digital ownership ready for the post-quantum era, with the speed and usability people expect from digital cash.

The codebase already spans ML-DSA cryptography, transaction scripts and addresses, wallet authority and offline workflows, stealth receiving, mining, an explorer, and API/indexing services. The next step is to bring these components together into an independently configured Qaspa network with reproducible end-to-end verification.

**Stage:** active development and end-to-end qualification. [Explore the release milestones](#current-work-and-pull-requests).

[Get started](#quick-start) · [Explore the implementation](#implemented-components) · [MVP execution plan](docs/product/README.md) · [PQ architecture research](docs/product/research/KASPA_PQ_ARCHITECTURE_COMPARISON_2026-12-07.md) · [Deeper PQ trade-offs](docs/product/research/KASPA_PQ_DEEP_TRADEOFFS_2026-12-07.md) · [Decision criticality and handoffs](docs/product/research/MVP_DECISION_IMPACT_AND_HANDOFFS_2026-12-07.md) · [Ownership-first vision](#ownership-first-why-start-with-a-pq-genesis) · [PQ research library](docs/product/research/README.md) · [Follow the roadmap](#current-work-and-pull-requests) · [Build with us](#open-source-research-and-collaboration) · [Services](services/README.md)

## Why post-quantum, why now?

Post-quantum cryptography has reached a practical milestone: [NIST has standardized ML-DSA and recommends beginning the transition to quantum-resistant cryptography](https://csrc.nist.gov/Projects/Post-Quantum-Cryptography). For digital cash, that transition reaches into the systems that authorize spending and protect ownership.

Qaspa focuses on that full journey: from a post-quantum signature to addresses, transaction validation, usable wallets and recovery. We are bringing that work to Kaspa's parallel blockDAG architecture, with optional privacy as a core product goal.

## Vision

| What matters | The Qaspa vision | Engineering foundation |
| --- | --- | --- |
| **Built for speed** | Responsive payments powered by parallel block processing | Rusty Kaspa's blockDAG and GHOSTDAG ordering |
| **Designed to scale** | More throughput with measurable validation and node resource costs | The Rust node, networking, storage and indexing stack; Qaspa-specific benchmarks are part of release work |
| **Post-quantum ownership** | ML-DSA signatures at the heart of transaction authorization and wallet design | Implemented cryptography and address/script integration; complete spending and recovery flows are the next qualification milestone |
| **Financial sovereignty** | Self-custody without a migration deadline inherited from classical wallets; no discretionary authority over balances as a product principle | Fresh, strict-PQ payment/change/reward genesis, fair launch, locally verifiable ownership and recoverable wallet design; public qualification remains necessary |
| **Privacy by choice** | Optional privacy alongside straightforward transparent payments | Existing stealth receiving and scanning; a separate post-quantum one-time receive proposal in [PR #19](https://github.com/qaspa-org/qaspa/pull/19) |

Speed and scalability are architectural priorities, not a published Qaspa throughput result. Post-quantum signatures have different size and verification costs from classical signatures; Qaspa-specific benchmarks and resource limits are part of the release work.

### Ownership first: why start with a PQ genesis

**We believe that digital money must protect the owner's ability to spend, not merely the ledger's record of a balance.** Long-term saving, offline custody and choosing not to transact are legitimate uses of money. Inactivity must not be treated as abandonment or as a reason to take someone's coins.

Existing networks face a structural dilemma if classical signatures become practically forgeable: retaining them can permit unauthorized spending, while retiring them can deprive genuine owners of an existing spending path. A compulsory migration under threat of indefinite lockout is therefore a serious cost to financial sovereignty. Even a transparently adopted, universally enforced consensus change can weaken the predictability of ownership. Decentralized enforcement does not make every rule change compatible with permissionless self-custody; nor does a network-wide cryptographic sunset by itself prove centralized control.

This is a concrete concern, not merely an assumption about competitors. Bitcoin's [BIP-361](https://github.com/bitcoin/bips/blob/master/bip-0361.mediawiki) proposes retiring vulnerable signatures; Ethereum's [EIP-8425](https://eips.ethereum.org/EIPS/eip-8425) proposes a cutoff and seed-based recovery that excludes some historical key types. BNB's [Beacon Chain sunset FAQ](https://docs.bnbchain.org/bc-fusion/post-fusion/faq/) documents real, permanently unrecoverable asset classes in an earlier **non-PQ** migration. These are different evidence types: proposals, explicit recovery limitations and an implemented historical precedent.

**Our direction:** build independent, fair-launch proof-of-work digital cash with PQ authorization for every spendable monetary output from genesis. Avoid importing a class of classical claims that would later require a special freeze, redistribution or compulsory conversion. Prefer owner-controlled key evolution, broadly accessible recovery and objectively verifiable, publicly reviewable rules. No discretionary seizure, inactivity-based redistribution or dependence on a privileged recovery operator is part of our intended ownership model.

We believe this clean start is a structural advantage for the next generation of digital cash. It is not a guarantee that incumbent networks will fail or that Qaspa will never need a cryptographic upgrade. Future vulnerabilities may force difficult choices for any chain. Our standard is to preserve legitimate ownership as far as demonstrably possible, and to confront such trade-offs openly rather than conceal them behind a security or decentralization label.

[Read the five-network evidence dossier: ownership, governance and monetary continuity](docs/product/research/LEGACY_L1_PQ_TRANSITION_ECONOMICS_2026-12-11.md). Whole-chain PQ security, decentralization in practice, performance and public launch still require the existing engineering qualification; these are product commitments, not claims that every property is already proven.

## Implemented components

Explore the stack, from signatures to services. The following implementations are available on the default branch: Rusty Kaspa provides the node and blockDAG foundation, while Qaspa adds post-quantum, privacy and integration work on top.

| Area | Available implementation | Source |
| --- | --- | --- |
| Rust node and blockDAG | Proof-of-work node, GHOSTDAG ordering, P2P, persistence and RPC infrastructure | [Node](kaspad/), [GHOSTDAG](consensus/src/processes/ghostdag/), [RPC](rpc/) |
| ML-DSA cryptography | Key generation, signing and verification for ML-DSA-44, ML-DSA-65 and ML-DSA-87 using RustCrypto | [Cryptography](crypto/mldsa/src/), [parameter sets](crypto/mldsa/src/params.rs) |
| Transaction integration | ML-DSA-44 address support, direct-public-key output construction and script-VM signature verification | [Addresses](crypto/addresses/src/lib.rs), [scripts](crypto/txscript/src/standard.rs), [integration tests](crypto/txscript/tests/integration_mldsa.rs) |
| Wallet authority and offline workflows | ML-DSA master accounts, signed delegations, and offline signing/applying flows | [Master account](wallet/core/src/account/variants/mldsa_master.rs), [delegations](wallet/core/src/account/delegation.rs), [airgap tests](testing/integration/src/airgap_mldsa.rs) |
| Privacy tooling | Stealth destinations, separate scan/spend keys, view-tag filtering and recipient scanning; optional priority-fee randomization in the wallet API | [Stealth cryptography](crypto/stealth/src/), [wallet scanning](wallet/core/src/utxo/stealth_handler.rs), [fee controls](wallet/README.md#fee-randomization) |
| Integration surfaces | C-compatible ML-DSA bindings, native wallet code and WASM/JavaScript integration surfaces; Flutter wallet source | [C API](crypto/mldsa-ffi/src/lib.rs), [native wallet](wallet/native/), [WASM](wasm/), [Flutter](wallet/flutter/) |
| Applications and operators | Explorer, REST API, indexer, Socket.IO service, pool and faucet source, plus a local testnet controller and miner tooling | [Services](services/README.md), [testnet](testnet/), [Stratum bridge](bridge/docs/README.md) |
| Verification tooling | Unit, property, fuzz and integration suites, local network tooling, API/indexed-data suites and explorer browser tests | [ML-DSA tests](crypto/txscript/tests/), [stealth tests](crypto/stealth/tests/), [wallet fuzzing](wallet/core/fuzz/), [API/indexed-data suites](services/e2e-tests/explorer/), [browser tests](services/explorer/tests/e2e/) |

Library support for three ML-DSA parameter sets is distinct from the current direct-address transaction path, which uses ML-DSA-44. Wallet master/delegation support is also distinct from a fully qualified ordinary post-quantum payment and recovery flow.

**Architecture security research (7 December 2026):** inherited UTXO-state commitment still uses MuHash, which must be assessed separately from ML-DSA payment authorization before calling the *whole chain* quantum-resistant. [Read the initial Kaspa/Qaspa comparison and RQ-01–RQ-12](docs/product/research/KASPA_PQ_ARCHITECTURE_COMPARISON_2026-12-07.md) plus the [second-pass review, additional security evidence, full-cost comparisons and RQ-13/RQ-14](docs/product/research/KASPA_PQ_DEEP_TRADEOFFS_2026-12-07.md). These are research options, **not** approved replacements, audits or launch evidence.

## Current work and pull requests

**Status snapshot: 5 December 2026.** The implementation inventory above is based on default-branch commit [`d32b0316`](https://github.com/qaspa-org/qaspa/commit/d32b0316c63b20b87f9bd3341f498c777317cc72). Open PRs contain additional engineering work; their current heads, reviews and checks are the live status source.

| Workstream | Progress | Reference |
| --- | --- | --- |
| Monorepo and application stack | **Merged:** restored the explorer, API, indexer, socket, pool, faucet and shared tooling alongside the Rust core, with component workflows and source provenance | [PR #17](https://github.com/qaspa-org/qaspa/pull/17), [monorepo guide](docs/monorepo.md) |
| Upstream synchronization | **Plan #18 and implementation PR #29:** selected synchronization, preserving Qaspa-specific contract and review ownership | [Plan #18](https://github.com/qaspa-org/qaspa/pull/18), [integration #29](https://github.com/qaspa-org/qaspa/pull/29) |
| Post-quantum private receiving | **Draft #19:** early invoice/VM PoC and threat model; its original Genesis timing/37-byte v0 script candidate must be reconciled with B-first/A-later and Core #33's 32-byte v1 candidate | [PR #19](https://github.com/qaspa-org/qaspa/pull/19), [research](docs/product/research/KASPA_PQ_ARCHITECTURE_COMPARISON_2026-12-07.md) |
| Security and full-stack integration | **Draft PR:** API/readiness improvements, ML-DSA secret-handling hardening, and an automated live-devnet → indexer → database → API → Socket.IO → browser test pipeline | [PR #20](https://github.com/qaspa-org/qaspa/pull/20), [checks](https://github.com/qaspa-org/qaspa/pull/20/checks) |
| Compact PQ payments | **Draft Core #33:** ML-DSA-44 B candidate and 32-byte ScriptPublicKey-v1 commitment, not a frozen release format | [Core #33](https://github.com/qaspa-org/qaspa/pull/33) |
| Network, software PoW, miner bridge | **Draft Mining #34:** reorg/reward/profile work; hardware and fully backup-covered H2–H4 remain separate gates | [Mining #34](https://github.com/qaspa-org/qaspa/pull/34) |
| Accepted-state public services | **Draft Services #35:** indexer → DB → API/socket → explorer; full money path requires actual H3/H4 | [Services #35](https://github.com/qaspa-org/qaspa/pull/35) |

**Development phase: implementation and end-to-end qualification.** The next release milestones are independent network/genesis identity; post-quantum coinbase and normal wallet spending with recovery; compatible relay, fee and resource accounting; and independent review of the finalized security design.

**Accepted release sequence:** first **Stage B — transparent PQ payments**, then **Stage A — optional one-time PQ receiver invoices** on the same chain. The [execution plan](docs/product/README.md) breaks the work into five phases with source evidence, dependencies and end-to-end qualification. B includes the common compact payment/reward contract and safe key recovery; first A reuses the released B transaction and relay rules. This is a delivery plan, not a claim that either release is ready.

These milestones build on the code already present. An open PR or a test definition establishes engineering progress; successful release qualification requires completed results for the relevant commit. The current repository is intended for development and controlled test networks, not custody of real assets.

## Privacy and security scope

Optional privacy is part of Qaspa's product vision. The existing code already implements stealth receiving and wallet scanning. That implementation uses classical secp256k1 ECDH/Schnorr cryptography; an ML-DSA master key does not make that delegated spending path post-quantum.

[PR #19](https://github.com/qaspa-org/qaspa/pull/19) develops a separate post-quantum receiving design based on fresh, one-time payment invoices. Its privacy objective is to make a recipient's persistent identity harder to link to individual received outputs, with **transparent amounts**. This depends on private invoice delivery, no invoice reuse and careful wallet behavior; combining inputs can link separate received payments. Full transaction-graph anonymity, hidden amounts and network/IP privacy are separate properties. The invoice proposal and its VM proof of concept still require protocol integration and independent cryptographic review.

Genesis v1's Stage B scope is transparent PQ payments; the invoice privacy workflow follows in Stage A. The [compatibility contract](docs/product/UPGRADE_COMPATIBILITY.md) requires the first A release to work with unchanged released B nodes and relay rules. Existing funds and declared history/recovery capabilities remain usable, with no mandatory coin conversion or full reindex. Features requiring different consensus are separate future scope. Later privacy does not erase earlier public links or hide transfers from old addresses to new ones.

## Open-source research and collaboration

**Help build the next chapter of digital cash.** Qaspa welcomes protocol developers, wallet teams, node operators and independent cryptographers working on post-quantum payments and optional privacy.

Start with working source components, trace a signature through the stack, benchmark the tradeoffs, or help turn the next milestone into a reproducible result. There are concrete opportunities across the protocol, wallets and applications:

- **Build reusable PQ tooling:** ML-DSA bindings, test vectors and transaction-validation compatibility tests.
- **Make post-quantum wallets usable:** clear key-management and recovery contracts, network-bound signing, and reproducible payment/recovery scenarios.
- **Measure real performance:** signature, transaction-size and validation costs, documented resource limits and independently repeatable tests.
- **Bring the stack together:** controlled local-network pilots covering nodes, mining, indexing, APIs and wallets, with acceptance criteria and published results.

These proposed outputs overlap with the open-source research, migration-tooling and pilot areas described in [Binance's Post-Quantum Support Program announcement of 5 December 2026](https://www.binance.com/en/square/post/395537984563408). Qaspa is independently maintained; this reference describes thematic alignment, not confirmed eligibility or support. Any funding or partnership will be announced explicitly.

**Ready to contribute?** [Run the code](#quick-start), [explore an active workstream](#current-work-and-pull-requests), or [open a pull request](https://github.com/qaspa-org/qaspa/pulls). For research and funded collaboration proposals, identify the component, deliverable, acceptance criteria, schedule and budget.

## Repository map

| Path | Purpose |
| --- | --- |
| [`consensus/`](consensus/), [`kaspad/`](kaspad/), [`protocol/`](protocol/) | Node, consensus and P2P foundation |
| [`crypto/`](crypto/) | ML-DSA, transaction scripts, hashes and stealth primitives |
| [`wallet/`](wallet/), [`cli/`](cli/), [`wasm/`](wasm/) | Wallet, command-line and SDK integration |
| [`bridge/`](bridge/), [`mining/`](mining/) | Mining and Stratum integration |
| [`services/`](services/README.md) | Explorer and application/operator services |
| [`testnet/`](testnet/), [`testing/`](testing/) | Local network orchestration and integration tooling |
| [`docs/`](docs/) | Architecture, operator guides and engineering history |

## Quick start

The canonical repository is [qaspa-org/qaspa](https://github.com/qaspa-org/qaspa); its default branch is `master`. Install the platform prerequisites below first. The Rust workspace currently declares Rust **1.88.0 or newer**.

```sh
git clone https://github.com/qaspa-org/qaspa.git
cd qaspa
cargo build --release --locked --bin kaspad
cargo run --release --bin kaspad -- --help
```

For applications, start with the [services overview](services/README.md) and [monorepo guide](docs/monorepo.md). Explorer development uses Node.js 22:

```sh
cd services/explorer
npm ci
npm run dev
```

## Installation
  <details>
  <summary>Building on Linux</summary>

  1. Install general prerequisites

      ```bash
      sudo apt install curl git build-essential libssl-dev pkg-config
      ```

  2. Install Protobuf (required for gRPC)

      ```bash
      sudo apt install protobuf-compiler libprotobuf-dev #Required for gRPC
      ```
  3. Install the clang toolchain (required for RocksDB and WASM secp256k1 builds)

      ```bash
      sudo apt-get install clang-format clang-tidy \
      clang-tools clang clangd libc++-dev \
      libc++1 libc++abi-dev libc++abi1 \
      libclang-dev libclang1 liblldb-dev \
      libllvm-ocaml-dev libomp-dev libomp5 \
      lld lldb llvm-dev llvm-runtime \
      llvm python3-clang
      ```
  4. Install the [rust toolchain](https://rustup.rs/)

     If you already have rust installed, update it by running: `rustup update`
  5. Install wasm-pack
      ```bash
      cargo install wasm-pack
      ```
  6. Install wasm32 target
      ```bash
      rustup target add wasm32-unknown-unknown
      ```
  7. Clone the repo
      ```bash
      git clone https://github.com/qaspa-org/qaspa.git
      cd qaspa
      ```
  </details>



  <details>
  <summary>Building on Windows</summary>


  1. [Install Git for Windows](https://gitforwindows.org/) or an alternative Git distribution.

  2. Install [Protocol Buffers](https://github.com/protocolbuffers/protobuf/releases/download/v21.10/protoc-21.10-win64.zip) and add the `bin` directory to your `Path`


3. Install [LLVM-15.0.6-win64.exe](https://github.com/llvm/llvm-project/releases/download/llvmorg-15.0.6/LLVM-15.0.6-win64.exe)

    Add the `bin` directory of the LLVM installation (`C:\Program Files\LLVM\bin`) to PATH

    set `LIBCLANG_PATH` environment variable to point to the `bin` directory as well

    **IMPORTANT:** Due to C++ dependency configuration issues, LLVM `AR` installation on Windows may not function correctly when switching between WASM and native C++ code compilation (native `RocksDB+secp256k1` vs WASM32 builds of `secp256k1`). Unfortunately, manually setting `AR` environment variable also confuses C++ build toolchain (it should not be set for native but should be set for WASM32 targets). Currently, the best way to address this, is as follows: after installing LLVM on Windows, go to the target `bin` installation directory and copy or rename `LLVM_AR.exe` to `AR.exe`.

  4. Install the [rust toolchain](https://rustup.rs/)

     If you already have rust installed, update it by running: `rustup update`
  5. Install wasm-pack
      ```bash
      cargo install wasm-pack
      ```
  6. Install wasm32 target
      ```bash
      rustup target add wasm32-unknown-unknown
      ```
  7. Clone the repo
      ```bash
      git clone https://github.com/qaspa-org/qaspa.git
      cd qaspa
      ```
 </details>


  <details>
  <summary>Building on Mac OS</summary>


  1. Install Protobuf (required for gRPC)
      ```bash
      brew install protobuf
      ```
  2. Install llvm.

      The default XCode installation of `llvm` does not support WASM build targets.
To build WASM on MacOS you need to install `llvm` from homebrew (at the time of writing, the llvm version for MacOS is 16.0.1).
      ```bash
      brew install llvm
      ```

      **NOTE:** Homebrew can use different keg installation locations depending on your configuration. For example:
      - `/opt/homebrew/opt/llvm` -> `/opt/homebrew/Cellar/llvm/16.0.1`
      - `/usr/local/Cellar/llvm/16.0.1`

      To determine the installation location you can use `brew list llvm` command and then modify the paths below accordingly:
      ```bash
      % brew list llvm
      /usr/local/Cellar/llvm/16.0.1/bin/FileCheck
      /usr/local/Cellar/llvm/16.0.1/bin/UnicodeNameMappingGenerator
      ...
      ```
      If you have `/opt/homebrew/Cellar`, then you should be able to use `/opt/homebrew/opt/llvm`.

      Add the following to your `~/.zshrc` file:
      ```bash
      export PATH="/opt/homebrew/opt/llvm/bin:$PATH"
      export LDFLAGS="-L/opt/homebrew/opt/llvm/lib"
      export CPPFLAGS="-I/opt/homebrew/opt/llvm/include"
      export AR=/opt/homebrew/opt/llvm/bin/llvm-ar
      ```

      Reload the `~/.zshrc` file
      ```bash
      source ~/.zshrc
      ```
  3. Install the [rust toolchain](https://rustup.rs/)

     If you already have rust installed, update it by running: `rustup update`
  4. Install wasm-pack
      ```bash
      cargo install wasm-pack
      ```
  5. Install wasm32 target
      ```bash
      rustup target add wasm32-unknown-unknown
      ```
  6. Clone the repo
      ```bash
      git clone https://github.com/qaspa-org/qaspa.git
      cd qaspa
      ```

 </details>

 <details>
 <summary> Building with Docker </summary>

  You can build the project using Docker in two ways: a simple single-architecture build, or a multi-architecture build using the provided script.

  #### 1. Simple Docker Build

  To build for your current architecture (e.g., `linux/amd64`):

  ```sh
  docker build -f docker/Dockerfile.kaspad -t qaspa-kaspad:dev .
  ```

  Replace `Dockerfile.kaspad` with the appropriate Dockerfile for your target (`kaspad`, `kaspa-wallet`, `rothschild`, or `simpa`).

  #### 2. Multi-Architecture Build

  To build images for multiple architectures (e.g., `linux/amd64` and `linux/arm64`) and optionally push them to a registry, use the `build-docker-multi-arch.sh` script:

  ```sh
  ./build-docker-multi-arch.sh --tag <tag> --artifact <artifact> [--arches "<arches>"] [--push]
  ```

  - `--tag <tag>`: **(required)** The Docker image tag to use.
  - `--artifact <artifact>`: The build target/artifact (default: `kaspad`). Must match the Dockerfile name, e.g., `kaspad` for `Dockerfile.kaspad`.
  - `--arches "<arches>"`: Space-separated list of architectures (default: `"linux/amd64 linux/arm64"`).
  - `--push`: If specified, the built images will be pushed to your Docker registry.

  **Examples:**

  Build and push a multi-arch image for `kaspad`:

  ```sh
  ./build-docker-multi-arch.sh --tag myrepo/qaspa-kaspad:dev --artifact kaspad --push
  ```

  Build a multi-arch image for `kaspa-wallet` without pushing:

  ```sh
  ./build-docker-multi-arch.sh --tag kaspa-wallet:test --artifact kaspa-wallet
  ```

  **Note:**  
  In order to use `build-docker-multi-arch.sh`, you need Docker with Buildx enabled.
 </details>

## Local node and wallet development

Use an explicitly selected local development network and test data. The node binary and many crate names retain their upstream `kaspa`/`kaspad` names; inherited network names are not proof of an independently configured Qaspa mainnet.

```sh
cargo run --release --bin kaspad -- --devnet --enable-unsynced-mining --utxoindex --rpclisten=127.0.0.1 --rpclisten-borsh=127.0.0.1
```

See the [testnet Makefile](testnet/Makefile) for multi-node/controller/miner tooling, the [wallet guide](wallet/README.md) for native/WASM development, and the [offline master guide](docs/guides/master_cold_storage.md) for delegation workflows. Final network defaults and the complete PQ payment path are tracked in the workstreams above.

For WASM build targets, follow the [SDK guide](wasm/README.md). The pool's local Node.js SDK can be built from the repository root with `(cd wasm && bash build-node)`. For Stratum setup, use the [bridge guide](bridge/docs/README.md). Discuss Qaspa-specific implementation work in the [relevant pull request](https://github.com/qaspa-org/qaspa/pulls).

## Development and verification

Run Rust commands from the repository root:

```sh
cargo test --release -p kaspa-mldsa
cargo test --release -p kaspa-txscript
cargo test --release
# Optional nextest runner:
cargo nextest run --release
# Repository lint/check entry point:
./check
```

Network, fuzz, service and hardware scenarios have their own prerequisites. Consult the relevant suites and [monorepo guide](docs/monorepo.md) before running them. [GitHub Actions](https://github.com/qaspa-org/qaspa/actions) and each PR's checks provide the results for specific commits; a component test alone does not establish the full payment/recovery lifecycle.

The inherited [Simpa framework](simpa/) supports network simulation and validation benchmarking. Use `cargo run --release --bin simpa -- --help` to inspect its options. Simulation results and upstream Kaspa throughput should be attributed to the configuration and code actually tested.

## Project communication boundary

Do not tag, @mention, notify, or directly address the original Kaspa organization or its maintainers in Qaspa issues, pull requests, reviews, review threads, or comments. Do not add upstream issue/PR/discussion links or cross-references that notify upstream or expose Qaspa activity. In Qaspa conversations, keep inherited-source provenance to plain-text commit SHAs and repository-relative paths. Existing README/NOTICE source-attribution and licensing links may remain; they are not tags or notifications. Reading upstream source and history is allowed; contacting or tagging upstream is not. An exception requires an explicit owner instruction for the exact recipient and action.

## Upstream and licensing

Qaspa builds on the engineering of [Rusty Kaspa](https://github.com/kaspanet/rusty-kaspa). GHOSTDAG, the inherited Rust node and upstream release history remain attributable to Kaspa; Qaspa's network configuration, cryptographic extensions and release qualification are maintained here.

Qaspa is licensed under the [Apache License, Version 2.0](LICENSE). The original Kaspa copyright and ISC license notice are preserved in [NOTICE](NOTICE). Restored service components retain their own licenses and notices, including GPL-3.0 for the indexer and MIT for the socket service. See the [monorepo provenance guide](docs/monorepo.md#source-preservation-and-provenance) and component license files before reuse.

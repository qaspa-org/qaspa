# Upstream source provenance — Simply Kaspa Indexer

This subtree derives from an upstream Rust project embedded under a path. It is not a Rusty Kaspa shared-ancestor sync: do not run `scripts/upstream-sync` against it. The update procedure is in the Rust indexer implementation-and-sync plan, §7 (Draft #95).

## Source pin

| Field | Value |
|---|---|
| Project | Simply Kaspa Indexer |
| Repository read for intake | `https://github.com/qaspa-org/simply-kaspa-indexer` (organisation fork, read-only; main and tag identical at intake) |
| Release tag | `v2.3.1-beta1` (explicit **prerelease**; lightweight tag) |
| Commit | `5e7ffb7ee2f154ca9f18ff89e527440ca849bbf3` |
| Tree | `2ccdca151f54ce2654ecf4c02c4d68eec840ecaa` |
| Previous stable (historical comparison only) | `v2.3.0` = `7b01229d8960f8f53f909ee0e69fb628053ac8ae`; stable→beta delta is 5 commits, 15 paths, +114/−165 |
| Local prefix | `services/indexer/rust/` |
| Pristine import commit | `8a98dd1ed6a114a22629374fce0f89ddfbd01ebe` (`git rev-parse 8a98dd1e:services/indexer/rust` = `2ccdca15…`, i.e. byte-identical to the pin: 101 blobs, 100 × 100644 and 1 × 100755, 65 `.rs` files) |
| Intake verification | `git fetch --tags fork; git rev-parse fork/main 'v2.3.1-beta1^{commit}' '5e7ffb7e^{tree}'` → commit, commit, tree as above; import by `git archive 5e7ffb7e \| tar -x`; staged `git write-tree --prefix=services/indexer/rust/` = `2ccdca15…` before commit |

Later commits adapt this tree. They do not alter the pin. To review the local delta: `git diff 8a98dd1e -- services/indexer/rust`.

## Licences and notices

- `services/indexer/rust/LICENSE` is upstream's MIT licence (Copyright (c) 2026 suprtypo@pm.me), kept unchanged. It covers the imported upstream source and its MIT-licensed adaptations in this subtree.
- The Python indexer in `services/indexer/` (outside `rust/`) keeps its GPL-3.0 `services/indexer/LICENSE`. Nothing in it is relabelled, copied or translated into this subtree by the intake.
- The Qaspa root is Apache-2.0 (`LICENSE`, `NOTICE`). Local Qaspa crates referenced as path dependencies keep their own licences.
- Do not port GPL-derived Python code into this MIT subtree without a separate licence disposition (adaptation plan §2). Reuse observable behaviour and the existing tests in their own licence context.

## Inert upstream files

`.github/workflows/*.yml` under this prefix are not repository-root workflows, so GitHub never runs them. `docker/` (except `docker/Dockerfile`, the Compose writer image since I6.5) and `examples/` are reference only. `database/migrations/schema/*.sql` are never executed or shipped: the Go API's Goose migrations remain the single schema owner.

## Build

Details are in `docs/product/execution/RUST_INDEXER_I0_RECEIPT.md` §I0.3.

- Workspace: this nested workspace, own `Cargo.lock`, `rust-toolchain.toml` 1.96.0 (unchanged). The Qaspa root workspace, its MSRV 1.88 and its lockfile are untouched.
- Rusty Kaspa: upstream's git `v2.0.1` deps → Qaspa path crates `rpc/wrpc/client`, `rpc/core`, `crypto/hashes` (v1.1.0). 22 local `kaspa-*` crates, no git source, no duplicate.
- Local source patch so far: `mapping/src/transactions.rs` maps Toccata-only `compute_budget`/`covenant*` to `None`; `kaspad` dev-only probe example (`examples/i0_rpc_probe.rs`).
- Qaspa qualification scripts (I6, not built or shipped): `qualification/g3_parity.py` (two index DBs against each other and against the node through the #55 oracle) and `qualification/g3_rest.py` (the Go API's JSON from both DBs).
- Build: `cargo build --locked --release -p simply-kaspa-indexer` (Linux aarch64 and x86_64, toolchain 1.96.0). Since I5 it needs no Git metadata: `cli/build.rs` (vergen-git2) is removed and `--version` names only the upstream base (`cli_args::VERSION`); the build identity is the sealed release manifest (source commit/tree, binary sha256), decision D4.
- Supported writer schema range: the single declaration `database/src/client.rs::SCHEMA_VERSIONS` (the release manifest reads it from source).
- Selected for I1+: transport gRPC (`kaspa-grpc-client`), acceptance API V2 `Full` without tip distance, storage A (existing Goose schema).

## Removed upstream paths

Removed from the adapted tree (`git diff 8a98dd1e --name-status -- services/indexer/rust | grep ^D`); the pristine import keeps them.

| Path | Slice | Reason |
|---|---|---|
| `indexer/src/prune.rs`, `database/src/query/delete.rs` | I1–I3 | U10: no history pruning in the archival indexer |
| `database/src/query/misc.rs` | I1.1 | U09: startup DDL; Goose owns the schema |
| `database/src/query/upsert.rs`, `models/{address_transaction,script_transaction,transaction_acceptance}.rs`, `models/types/{blue_work,nonce,payload}.rs` | I2/I3 | upstream-shaped tables the Goose schema does not have (storage A) |
| `indexer/src/transactions/{mod,process_transactions}.rs` | I2.2 | one raw unit; no independently committing transaction worker |
| `indexer/src/web/**` (8 files), `database/src/query/select.rs`, `database/src/models/query/**` (3 files) | I5.1 | U12: the listener was unspawned since I1.1; no consumer |
| `indexer/src/checkpoint.rs` | I5.1 | U08: no separate checkpoint state; only the removed metrics used its types |
| `database/src/models/{var,subnetwork}.rs` | I5.1 | unused (`subnetwork.rs` was never compiled) |
| `cli/build.rs` | I5.1 | F53/D4: vergen-git2 build identity replaced by the release manifest |

## Path dispositions (all 101 upstream paths)

The dispositions are planned, from implementation-and-sync §8. A disposition is not a requirement to edit the file. F-IDs refer to the preservation matrix.

| Upstream path (under `services/indexer/rust/`) | Planned disposition | F-IDs |
|---|---|---|
| `.github/workflows/binaries.yml` | REFERENCE ONLY | F53–F55 |
| `.github/workflows/docker.yml` | REFERENCE ONLY | F53–F55 |
| `.gitignore` | KEEP / MINIMAL WIRING | F57,F60 |
| `.rustfmt.toml` | KEEP / MINIMAL WIRING | F57,F60 |
| `Cargo.lock` | ADAPT | F57 |
| `Cargo.toml` | ADAPT | F57 |
| `LICENSE` | KEEP EXACT | F57,F60 |
| `README.md` | REFERENCE + LOCAL ENTRY | F55,F60 |
| `cli/Cargo.toml` | ADAPT | F57 |
| `cli/build.rs` | ADAPT IF NEEDED | F53,F57 |
| `cli/src/cli_args.rs` | ADAPT | F01–F03,F45 |
| `cli/src/lib.rs` | KEEP / MINIMAL WIRING | F57,F60 |
| `clippy.toml` | KEEP / MINIMAL WIRING | F57,F60 |
| `database/Cargo.toml` | ADAPT | F57 |
| `database/migrations/schema/down.sql` | REFERENCE ONLY | F02,F58 |
| `database/migrations/schema/up.sql` | REFERENCE ONLY | F02,F58 |
| `database/migrations/schema/v10_to_v20.sql` | REFERENCE ONLY | F02,F58 |
| `database/migrations/schema/v1_to_v2.sql` | REFERENCE ONLY | F02,F58 |
| `database/migrations/schema/v20_to_v21.sql` | REFERENCE ONLY | F02,F58 |
| `database/migrations/schema/v21_to_v22.sql` | REFERENCE ONLY | F02,F58 |
| `database/migrations/schema/v22_to_v23.sql` | REFERENCE ONLY | F02,F58 |
| `database/migrations/schema/v2_to_v3.sql` | REFERENCE ONLY | F02,F58 |
| `database/migrations/schema/v3_to_v4.sql` | REFERENCE ONLY | F02,F58 |
| `database/migrations/schema/v4_to_v5.sql` | REFERENCE ONLY | F02,F58 |
| `database/migrations/schema/v5_to_v6.sql` | REFERENCE ONLY | F02,F58 |
| `database/migrations/schema/v6_to_v7.sql` | REFERENCE ONLY | F02,F58 |
| `database/migrations/schema/v7_to_v8.sql` | REFERENCE ONLY | F02,F58 |
| `database/migrations/schema/v8_to_v9.sql` | REFERENCE ONLY | F02,F58 |
| `database/migrations/schema/v9_to_v10.sql` | REFERENCE ONLY | F02,F58 |
| `database/src/client.rs` | ADAPT | F02,F04,F05,F17,F34 |
| `database/src/lib.rs` | KEEP / MINIMAL WIRING | F57,F60 |
| `database/src/models/address_transaction.rs` | ADAPT AT FIELD SEAM | F19–F30,F35–F45,F58 |
| `database/src/models/block.rs` | ADAPT AT FIELD SEAM | F19–F30,F35–F45,F58 |
| `database/src/models/block_parent.rs` | ADAPT AT FIELD SEAM | F19–F30,F35–F45,F58 |
| `database/src/models/mod.rs` | ADAPT AT FIELD SEAM | F19–F30,F35–F45,F58 |
| `database/src/models/query/database_details.rs` | KEEP IF USED | F47,F59 |
| `database/src/models/query/mod.rs` | KEEP IF USED | F47,F59 |
| `database/src/models/query/table_details.rs` | KEEP IF USED | F47,F59 |
| `database/src/models/script_transaction.rs` | ADAPT AT FIELD SEAM | F19–F30,F35–F45,F58 |
| `database/src/models/subnetwork.rs` | ADAPT AT FIELD SEAM | F19–F30,F35–F45,F58 |
| `database/src/models/transaction.rs` | ADAPT AT FIELD SEAM | F19–F30,F35–F45,F58 |
| `database/src/models/transaction_acceptance.rs` | ADAPT AT FIELD SEAM | F19–F30,F35–F45,F58 |
| `database/src/models/transaction_input.rs` | ADAPT AT FIELD SEAM | F19–F30,F35–F45,F58 |
| `database/src/models/transaction_output.rs` | ADAPT AT FIELD SEAM | F19–F30,F35–F45,F58 |
| `database/src/models/types/blue_work.rs` | ADAPT AT FIELD SEAM | F19–F30,F35–F45,F58 |
| `database/src/models/types/hash.rs` | ADAPT AT FIELD SEAM | F19–F30,F35–F45,F58 |
| `database/src/models/types/mod.rs` | ADAPT AT FIELD SEAM | F19–F30,F35–F45,F58 |
| `database/src/models/types/nonce.rs` | ADAPT AT FIELD SEAM | F19–F30,F35–F45,F58 |
| `database/src/models/types/payload.rs` | ADAPT AT FIELD SEAM | F19–F30,F35–F45,F58 |
| `database/src/models/var.rs` | ADAPT AT FIELD SEAM | F19–F30,F35–F45,F58 |
| `database/src/query/common.rs` | KEEP IF COMPATIBLE | F17,F59 |
| `database/src/query/delete.rs` | ADAPT / REMOVE PRUNING PATH | F36,F45 |
| `database/src/query/insert.rs` | ADAPT AT SQL SEAM | F17,F34–F45 |
| `database/src/query/misc.rs` | ADAPT AT SQL SEAM | F17,F34–F45 |
| `database/src/query/mod.rs` | ADAPT AT SQL SEAM | F17,F34–F45 |
| `database/src/query/select.rs` | ADAPT AT SQL SEAM | F17,F34–F45 |
| `database/src/query/upsert.rs` | ADAPT AT SQL SEAM | F17,F34–F45 |
| `docker/.gitignore` | REFERENCE ONLY | F53–F55 |
| `docker/Dockerfile` | ADAPT (I6.5: the Compose `db-filler` image; repository-root context, `--locked`, pinned 1.96.0, Debian runtime) | F53–F55 |
| `docker/build.sh` | REFERENCE ONLY | F53–F55 |
| `examples/light-integrator/docker-compose.yaml` | REFERENCE ONLY | F53–F55 |
| `examples/light-integrator/postgresql.conf` | REFERENCE ONLY | F53–F55 |
| `indexer/Cargo.toml` | ADAPT | F57 |
| `indexer/src/blocks/fetch_blocks.rs` | ADAPT | F15–F21 |
| `indexer/src/blocks/mod.rs` | ADAPT | F15–F21 |
| `indexer/src/blocks/process_blocks.rs` | ADAPT | F15–F21 |
| `indexer/src/checkpoint.rs` | ADAPT | F34,F44–F46 |
| `indexer/src/lib.rs` | KEEP / MINIMAL WIRING | F57,F60 |
| `indexer/src/macros.rs` | KEEP / MINIMAL WIRING | F57,F60 |
| `indexer/src/main.rs` | ADAPT | F01–F07,F12,F14,F51 |
| `indexer/src/prune.rs` | EXCLUDE RUNTIME | F45 |
| `indexer/src/settings.rs` | ADAPT | F01–F07,F12,F14,F51 |
| `indexer/src/transactions/mod.rs` | ADAPT | F17–F24,F41–F43 |
| `indexer/src/transactions/process_transactions.rs` | ADAPT | F17–F24,F41–F43 |
| `indexer/src/vars.rs` | ADAPT | F34,F44–F46 |
| `indexer/src/virtual_chain/accept_transactions.rs` | ADAPT | F31–F40,F46 |
| `indexer/src/virtual_chain/add_chain_blocks.rs` | ADAPT | F31–F40,F46 |
| `indexer/src/virtual_chain/fetch_virtual_chain.rs` | ADAPT | F31–F40,F46 |
| `indexer/src/virtual_chain/mod.rs` | ADAPT | F31–F40,F46 |
| `indexer/src/virtual_chain/process_virtual_chain.rs` | ADAPT | F31–F40,F46 |
| `indexer/src/virtual_chain/remove_chain_blocks.rs` | ADAPT | F31–F40,F46 |
| `indexer/src/web/endpoint/health.rs` | NO NEW LISTENER BY DEFAULT | F47,F59 |
| `indexer/src/web/endpoint/metrics.rs` | NO NEW LISTENER BY DEFAULT | F47,F59 |
| `indexer/src/web/endpoint/mod.rs` | NO NEW LISTENER BY DEFAULT | F47,F59 |
| `indexer/src/web/mod.rs` | NO NEW LISTENER BY DEFAULT | F47,F59 |
| `indexer/src/web/model/health.rs` | KEEP IF USED | F47,F59 |
| `indexer/src/web/model/metrics.rs` | KEEP IF USED | F47,F59 |
| `indexer/src/web/model/mod.rs` | KEEP IF USED | F47,F59 |
| `indexer/src/web/web_server.rs` | NO NEW LISTENER BY DEFAULT | F47,F59 |
| `kaspad/Cargo.toml` | ADAPT | F57 |
| `kaspad/src/lib.rs` | KEEP / MINIMAL WIRING | F57,F60 |
| `kaspad/src/manager.rs` | ADAPT | F08–F14 |
| `mapping/Cargo.toml` | ADAPT | F57 |
| `mapping/src/blocks.rs` | ADAPT AT FIELD SEAM | F19–F30 |
| `mapping/src/lib.rs` | ADAPT AT FIELD SEAM | F19–F30 |
| `mapping/src/mapper.rs` | ADAPT AT FIELD SEAM | F19–F30 |
| `mapping/src/transactions.rs` | ADAPT AT FIELD SEAM | F19–F30 |
| `rust-toolchain.toml` | ADAPT | F57 |
| `signal/Cargo.toml` | ADAPT | F57 |
| `signal/src/lib.rs` | KEEP / MINIMAL WIRING | F57,F60 |
| `signal/src/signal_handler.rs` | KEEP IF QUALIFIED | F51 |

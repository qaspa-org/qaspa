# Rust indexer — gate I0 receipt

**Status:** I0 intake and probes for the plan in Draft #95 (`plan/rust-indexer-upstream-adaptation`, head `deff6de2230bbb5facd86ea6733bd5d4c0e46357`): [adaptation plan](https://github.com/qaspa-org/qaspa/blob/deff6de2230bbb5facd86ea6733bd5d4c0e46357/docs/product/execution/RUST_INDEXER_ADAPTATION_PLAN.md), [implementation and sync](https://github.com/qaspa-org/qaspa/blob/deff6de2230bbb5facd86ea6733bd5d4c0e46357/docs/product/execution/RUST_INDEXER_IMPLEMENTATION_AND_SYNC.md) §6/§6.1, [preservation matrix](https://github.com/qaspa-org/qaspa/blob/deff6de2230bbb5facd86ea6733bd5d4c0e46357/docs/product/execution/RUST_INDEXER_PRESERVATION_MATRIX.md), [test ledger](https://github.com/qaspa-org/qaspa/blob/deff6de2230bbb5facd86ea6733bd5d4c0e46357/docs/product/execution/RUST_INDEXER_TEST_LEDGER.md). Branch `feat/rust-indexer` from master `ab0b29e8b34604903d37ed67c780f580dd5bfb31`.

This receipt records isolated intake and probes only. #55 and #84 are still open, so the Services source is still changing (§6.1 I0.1 scope stop). It makes no production edit to the Python indexer, the Go API, the Goose migrations or Socket.IO. It authorizes no implementation slice, schema change, cutover or merge.

## I0.1 Baseline freeze

Observed 13 December 2026. Commands from `/Users/username/work/qaspa` after `git fetch origin`:

    gh pr view 55 -R qaspa-org/qaspa --json headRefOid,state,isDraft,reviewDecision
    gh pr view 84 -R qaspa-org/qaspa --json headRefOid,state,isDraft,reviewDecision
    git merge-base ab0b29e8 2f46444e; git merge-base 2f46444e 4a40e1d9
    git diff --name-status ab0b29e8 4a40e1d9 -- services/
    git log 24ea601e..ab0b29e8 -- services/
    git rev-list --count 4a40e1d9 -- services/indexer

| Input | Plan snapshot | Live, 13 Dec | Result |
|---|---|---|---|
| master | `ab0b29e8b346…` | `ab0b29e8b34604903d37ed67c780f580dd5bfb31` | unchanged |
| #55 `mvp/services-recovery` | `2f46444e058528e0…`, open Draft | `2f46444e058528e0c2a5041ac01e2f8fc12334a7`, open Draft, CHANGES_REQUESTED, not merged | unchanged |
| #84 `fix/indexer-view-tags` | `4a40e1d960ff24ba…`, stacked on #55 | `4a40e1d960ff24ba6ec89d2a086ad6bba7cad76e`, open Draft, APPROVED, base `mvp/services-recovery`, 0 unresolved threads | unchanged |
| #55/#84 relation | #84 = #55 + 4 commits | merge-base(#55, #84) = #55 head; `#84..#55` = 0 commits | unchanged |
| master vs #55 merge base | — | merge base `24ea601e`; `24ea601e..ab0b29e8` has 8 commits, **none** under `services/` | no master-side Services drift |
| `services/indexer` tree | 59 files at #84, 53 on master | #84 tree `03120359…`, 59 files; #55 tree `30d4678f…`, 59 files; master `50e0f858…`, 53 files | unchanged |
| Path history `services/indexer` at #84 | 74 entries | 74 | unchanged |
| Goose migrations `services/api/db/migrations` | 001–004 | tree `45f21aa2f6e8…`, identical on master, #55 and #84 (001_init_schema, 002_stats_indexes, 003_indexer_compat, 004_stealth_accepted_state) | unchanged; **#55/#84 change no migration** |

**Delta classification.** The live heads are byte-identical to the plan's recorded SHAs. No path or commit exists that the preservation matrix (§4 59-file inventory, §5 74-entry history) and the test ledger (152 definitions in 16 files) have not already classified. Master → #84 changes 105 files under `services/` (+13,385/−1,973). By area:

| Area (master → #84) | Paths | Disposition |
|---|---|---|
| `services/indexer/**` | 25 (6 added: SourceFollower.py, tests/oracle.py, test_backup_restore_db.py, test_kaspad_channel.py, test_live_integrated.py, test_recovery_db.py; 19 modified) | Already in matrix §4/§5 and test ledger §2–3; F01–F60 mapping unchanged |
| #84-only (`2f46444e..4a40e1d9`): messages_pb2.py, protos/messages.proto, protos/rpc.proto, rpc_pb2.py, stealth_enricher.py, tests/test_kaspad_channel.py | 6 | Already F29 (view-tags wire 1116/1117, header DAA); commits 250ec737, 817187f5, 462a3a18, 4a40e1d9 already in matrix §5 |
| `services/api/**` (main.go, ready.go, ready_test.go, transactions dto + sompi test, platform/kaspad client.go + reconnect_test.go) | 7 | F47/F48 PRESERVE; Go readiness/REST are consumers, not writer scope |
| `services/api/db/migrations/**` | 0 | Single Goose owner unchanged; I0.5 inspects this tree |
| `services/socket/**` | 8 (3 added tests) | F49 PRESERVE pending the open P2 below |
| `services/release-bundle/**` | 19 (all new) | F52–F55 seams per plan §5.2; I5 scope, untouched in I0 |
| `services/explorer/**`, `services/e2e-tests/**` | 42 + 4 | F50/F56 PRESERVE; not writer scope |

**Open review state.** #55 has exactly two unresolved threads. Both are the findings the plan already names as open: **P1** `services/release-bundle/PILOT.md:144` (compatible-update schema admission vs the startup contract; F02/F53/F54) and **P2** `services/socket/sockets/blocks.py:119` (Socket.IO source identity on reconnect; F49). Both stay OPEN in the ledger and are not transferred. #84 has 0 unresolved threads.

**Other open PRs touching relevant paths (not in the baseline; WATCH, no import):**

| PR / head | Relevant paths | Disposition |
|---|---|---|
| #90 `docs/pq-priorities-20261212` @ `1eeccf30`, stacked on #55 head | `rpc/core/src/model/message.rs`, `rpc/grpc/core/src/convert/message.rs`, `rpc/service/src/service.rs` (GetServerInfo PQ identity fields); `services/api` info/search/stats/config/pqaddress; release-bundle pilot scripts. No `services/indexer`, no migrations. | WATCH. The info repository now reads `blocks.daa_score`/`difficulty`/`is_chain_block` of the latest chain block as indexed observations only, so the Rust writer must keep populating `difficulty` (F19). If #90 merges first, re-run the I0.4 identity probe against its GetServerInfo shape. |
| #93 `feat/pq-payload-archive-20261213` @ `9a7d11d0` | `rpc/core` GetServerInfo `pq_payment_version` takes the new `PQ_PAYMENT_CONTRACT_VERSION` constant | WATCH. It changes the identity value the indexer must compare (F07/F08). Re-run the identity probe if merged. |
| #91 `feat/operator-onboarding` | root `Cargo.toml` only | Off-limits; no interaction. |

**I0.1 result: PASS (baseline frozen at plan SHAs, no new unclassified path).** The **final merged baseline is still PENDING**: #55 is not merged and #84 is stacked on it. Every F/test row and every I0.4/I0.5 statement below is reconciled against #55 `2f46444e` / #84 `4a40e1d9` as they are now. Before I1 production edits, refresh this section against the squash-merged tree (plan §1.1 and Q21).

## I0.2 Pristine import

| Item | Evidence |
|---|---|
| Source | Org fork `qaspa-org/simply-kaspa-indexer` fetched read-only into a scratch clone. `fork/main` = `v2.3.1-beta1^{commit}` = `5e7ffb7ee2f154ca9f18ff89e527440ca849bbf3`; `^{tree}` = `2ccdca151f54ce2654ecf4c02c4d68eec840ecaa`; 101 blobs, 65 `.rs`; `v2.3.0..v2.3.1-beta1` = 5 commits, 15 files, +114/−165. These match the plan exactly. |
| Import | `git archive 5e7ffb7e \| tar -x -C services/indexer/rust`. Nothing in the 101 paths is ignored by Qaspa `.gitignore` (`git check-ignore --no-index` → none). |
| Import commit | `8a98dd1ed6a114a22629374fce0f89ddfbd01ebe`: 101 files, +14,154, only under `services/indexer/rust/`. `git rev-parse 8a98dd1e:services/indexer/rust` = `2ccdca151f54…`. The import commit is byte-identical to the pin. |
| Provenance | `services/indexer/rust/UPSTREAM.md` is a separate later commit. It records project, tag, commit, tree, prefix, import commit, licences and inert files, and all 101 paths with their plan §8 disposition (27 ADAPT, 20 ADAPT AT FIELD SEAM, 5 ADAPT AT SQL SEAM, 1 ADAPT/REMOVE PRUNING PATH, 1 ADAPT IF NEEDED, 22 REFERENCE ONLY, 1 REFERENCE + LOCAL ENTRY, 9 KEEP/MINIMAL WIRING, 6 KEEP IF USED, 1 KEEP EXACT, 1 KEEP IF COMPATIBLE, 1 KEEP IF QUALIFIED, 5 NO NEW LISTENER BY DEFAULT, 1 EXCLUDE RUNTIME). The plan's 101-path list equals the actual tree (`diff` empty). |
| Licences | Upstream MIT `LICENSE` kept unchanged. The Python GPL-3.0 `services/indexer/LICENSE` and all Python files are untouched (`git diff ab0b29e8 -- services/indexer ':!services/indexer/rust'` is empty). Nothing is relabelled. |
| Upstream interaction | None: no push to the fork, no upstream issue or PR reference. |

**I0.2 result: PASS.**

## I0.3 Build graph

**Chosen build path: the nested workspace `services/indexer/rust/`**, with its own `Cargo.lock` and upstream's `rust-toolchain.toml` (channel **1.96.0**, unchanged). Qaspa root `Cargo.toml`/`Cargo.lock`, root MSRV 1.88 and every shared crate are unchanged (`git diff ab0b29e8 -- Cargo.toml Cargo.lock` is empty). No root membership or exclude is needed: Cargo stops at the nested `[workspace]`, and the root `members` list is explicit.

**Dependency change (commit `b0f04e09`).** The three upstream git dependencies on Rusty Kaspa `v2.0.1` become the repository's own path crates:

| Upstream `[workspace.dependencies]` | Qaspa |
|---|---|
| `kaspa-wrpc-client` git tag v2.0.1 | `{ path = "../../../rpc/wrpc/client" }` (v1.1.0) |
| `kaspa-rpc-core` git tag v2.0.1 | `{ path = "../../../rpc/core" }` (v1.1.0) |
| `kaspa-hashes` git tag v2.0.1 | `{ path = "../../../crypto/hashes" }` (v1.1.0) |

These are the only Rusty Kaspa crates upstream names. Addresses, consensus-core, txscript, mldsa and the rest arrive transitively from the same local tree.

**Resolution.** `cargo metadata --format-version 1` from the upstream lock gives 579 packages. All 22 `kaspa-*` crates are **path** sources at v1.1.0: addresses, consensus-{client,core,notify,wasm}, core, hashes, index-core, math, merkle, mining-errors, mldsa, muhash, notify, rpc-core, rpc-macros, stealth, txscript, txscript-errors, utils, wasm-core, wrpc-client. There is **no git source and no duplicate kaspa-\* version** (`cargo tree -d` reports none), so there is no second consensus graph. Lock delta: +274/−918 lines. Nested `Cargo.lock` sha256 `057819e0b9ff2f7d9e85667ce1a021a8573f0c1ca09327dda033cdcc6d6d93bd` (blob `ab644556`). Observation: 266 name@version pairs equal the root lock, and 241 third-party crates shared with the root resolve at other versions (separate lockfile, as the plan allows). Aligning them is optional I1/I5 hygiene, not a correctness requirement.

**Diagnostics.**

| Run | Toolchain / host | Command | Result |
|---|---|---|---|
| Before patch | rustc 1.98.1 (Homebrew), macOS arm64 | `cargo check --locked --workspace` | **7 errors**, all E0609 in `mapping/src/transactions.rs` (lines 94×2, 115, 245, 246, 247, 268): no field `compute_budget` on `RpcTransactionInput`/`RpcOptionalTransactionInput`; `covenant` on `RpcTransactionOutput`/`RpcOptionalTransactionOutput`; `covenant_id` on `RpcOptionalUtxoEntry`. Other crates are blocked behind `mapping`. |
| After patch | same | `cargo check --locked --workspace --all-targets` | **0 errors, 0 warnings** |
| After patch | **rustc 1.96.0 (ac68faa20 2026-05-25), Linux aarch64**, `rust:1.96.0-bookworm` (`sha256:5e2214abe154…`) | `cargo metadata --locked`; `cargo build --locked --release -p simply-kaspa-indexer` | **PASS**, 0 errors, 0 warnings; exact commit `b0f04e09` from a clean self-contained clone (`dirty=0`); `cargo metadata --locked` OK; kaspa-\* in `cargo tree`: the 22 local v1.1.0 crates, no duplicates. `Finished release in 8m 54s`. Binary `simply-kaspa-indexer` 23,739,848 B, sha256 `06cd725ec1167f71d9551a01bd67f7a2331ef239bbe8eec4e1b6da2b22c4f5cd`, ELF aarch64 PIE, stripped; `--version` → `simply-kaspa-indexer b0f04e0`; links libssl.so.3/libcrypto.so.3 (native-tls), libgcc_s, libm, libc. |
| After patch | rustc 1.96.0, **Linux x86_64** (same image, `--platform linux/amd64`) | same | **PASS**, 0 errors, 0 warnings, same exact commit `b0f04e09` (clean clone, `dirty=0`), Rosetta-emulated `linux/amd64`; `cargo metadata --locked` OK; same 22 local kaspa-\* crates, no duplicates; `Finished release in 13m 03s`. Binary 24,990,816 B, sha256 `d3ec4bea8cf95e41414c74504858c3cdd9bc65fa05793e2c9020536e36ada11b`, ELF x86-64 PIE, stripped; `--version` → `simply-kaspa-indexer b0f04e0`; links libssl.so.3/libcrypto.so.3, libgcc_s, libm, libc. The build is not bit-reproducible yet (no reproducibility flags; that belongs to I5). |

**API mismatches between upstream's Rusty Kaspa v2.0.1 types and local v1.1.0.** Compile-time, fixed in I0.3: only the seven Toccata-only fields above. They map to `None`, the four flag parameters are renamed `_include_*`, and Core is not touched. Net mapping diff: +17/−21 lines. Source-level mismatches that compile but are wrong for Qaspa; they are I1/I2 work, observed in I0.4 where noted:
1. `mapping` stores `script_public_key.script()` without the script **version**, and the address via `payload_to_string()`, which strips the `qaspa-dev1:` prefix (I0.4).
2. `kaspad/src/manager.rs` admits a node by `NetworkId` equality plus `is_synced`, and falls back to the public `Resolver` when no URL is given. On Qaspa, `NetworkId` is just `devnet` (I0.4). The local `GetServerInfoResponse::verify_pq_identity(chain, genesis)` exists and passes.
3. `indexer/src/main.rs:59–63` runs `drop_schema` (with `--initialize-db`) and `create_schema` **unconditionally** at startup (auto-DDL, U09 REJECT). Lines 52/102 derive BPS/batching from `NetworkId`.
4. `fetch_virtual_chain.rs` calls V2 with `min_confirmation_count = tip_distance` (default 10; I0.4 shows it withholds 11 of 47 chain blocks).
5. `mapping` maps `mass`/`version`/`sig_op_count` zero to `NULL` and uses `i16` for input/output indexes. Qaspa columns are `NOT NULL` and `INT`/`BIGINT` (I0.5).

**Build/provenance finding (F53, I5).** `cli/build.rs` uses `vergen-git2` and `cli` reads `env!("VERGEN_GIT_SHA"/…)`. A build without readable Git metadata fails with 4 errors (`environment variable VERGEN_GIT_DESCRIBE not defined at compile time`), observed with a clone whose alternates were not mounted. Its version string is the *Qaspa repository* describe (`musl-toolchain-v1-928-g0e992f0[-dirty]`), not the upstream release. The sealed-release build seam must either supply Git metadata or replace these with the existing Qaspa source/build receipt (`cli/build.rs`: ADAPT IF NEEDED). Also note: `utoipa-swagger-ui` is in the build graph only because of the web listener (U12), which I1 disables.

**Fix budget used:** 2 files, 21 handwritten lines added / 24 removed (`Cargo.toml` +4/−3, `mapping/src/transactions.rs` +17/−21), plus the regenerated lockfile. This is well inside the I0 budget (250–500).

**I0.3 result: PASS (compiles with local crates, toolchain 1.96.0 in the nested workspace, no root upgrade, no second Kaspa graph).**

## I0.4 RPC probe

**Isolated controlled node.**
- Node: `kaspad` and `miner-agent` built from this branch's base `ab0b29e8` (`cargo build --locked --release -p kaspad -p miner-agent`, macOS arm64, rustc 1.98.1; sha256 `cb20490f…5081` / `5d3f9b4d…4b43`). Started with the exact pilot node arguments (`ops.sh NODE_ARGS`, #55): `kaspad --pq-devnet --utxoindex --enable-unsynced-mining --disable-upnp --nodnsseed --appdir=<scratch> --rpclisten=127.0.0.1:36610 --rpclisten-borsh=127.0.0.1:37610 --listen=127.0.0.1:36611`.
- Ports: loopback only, scratch ports. No new port type: the pilot already runs both listeners.
- Miner: `miner-agent --node-url grpc://127.0.0.1:36610 --payout-address <testing/fixtures/pq_payment_v1.json keys[0].address> --threads 2 --target-bps 1 --stats-port 0`, with real PoW.
- Spends: the existing test-only `pq_pay` example (Core `PqPaymentSigner`, public corpus seeds, `testing/integration/examples/pq_pay.rs`). The signer is compile-time limited to Linux x86_64 (`crypto/mldsa/src/payment.rs:89`), so it was built for `linux/amd64` from the same source (`b0f04e09` root = `ab0b29e8`; sha256 `62d06e57…3a85`) and run with host networking. Payment 1: key0→key1, 1,234,567,891 sompi + change 3,165,332,109, fee 100,000, txid `080b60ff…542c`, spending coinbase `002d525d…86e1:0`. Payment 2 (chained): key1→key2, 1,000,000,000 + change 234,467,891, txid `0de6c8e7…f3b2`, spending `080b60ff…:0`.
- Probe: `services/indexer/rust/kaspad/examples/i0_rpc_probe.rs` (commit `140ab6b2`, paged V1/V2 in `8c34b763`), run as `cargo run --locked --example i0_rpc_probe -p simply-kaspa-kaspad -- {full|quiet|ibd} …`. Expected identity comes from local trusted `pq_devnet_params()` and `EXPECTED_GENESIS_HASH` (`1975a834…6cf8`, `services.env.example`), never from the response.
- Nothing in node, consensus or protocol changed.
- **Evidence labels.** Results marked *author-reported, earlier exit-0 probe* come from that first fixture and probe (`140ab6b2`/`8c34b763`). That probe exited 0 regardless, printed some results as INFO only, and walked getBlocks by a max-blue-work rule. So those results rest on its logged lines and are bounded to what they show. Results marked **re-run** come from the probe of review 6323418959 (below), where each one is a CHECK and the exit code is asserted.

| Check (both gRPC and wRPC/Borsh unless noted) | Result |
|---|---|
| `getServerInfo`: network `devnet`, server 1.1.0, `pqChainId` `3962d65b…4f9d`, `genesisHash` `1975a834…6cf8`, `pqPaymentVersion` 1, no stealth/MLDSA-master capability; `verify_pq_identity(chain, genesis)` | **PASS** |
| `getBlockDagInfo.network` | `devnet` only, vs the profile name `qaspa-pq-v1-3962…-1975…`. **Not an identity proof**: upstream's `NetworkId` admission is insufficient (F08) |
| `getBlock(genesis)` is served parentless | **PASS** |
| Same `getServerInfo` identity on both transports; `getBlocks` from genesis returns **byte-identical JSON** on gRPC and wRPC | **PASS**, author-reported, earlier exit-0 probe (48 blocks / 48 txs at first run). That walk ignored `block_hashes` and picked the next low hash by max blue work. **Re-run** with hash/body correspondence and the producer continuation: see below. Either way, equality certifies only the probe's sampled walk on both transports, not complete raw appearances or the production continuation (F15/F17/F21/B02) |
| Block verbose `transaction_ids` = body tx count, for every block | **PASS** |
| Compact PQ output bytes: every output is class `PubKeyMLDSAHash`, script version **1**, **32-byte** script; node verbose address = local `kaspa_txscript::extract_script_pub_key_address(spk, Prefix::PqDevnet)` | **PASS**. Upstream's `payload_to_string()` gives `qvqcut…` **without** the `qaspa-dev1:` prefix, so it must use the full canonical address (F23/F25) |
| Coinbase tx shape | `version 0`, `lockTime 0`, `gas 0`, subnetwork `0100…00` (F26), tx `mass 0`, payload = coinbase data (miner tag `…/miner-agent`) |
| V1 `getVirtualChainFromBlock(genesis, include_accepted_transaction_ids)` vs V2 `getVirtualChainFromBlockV2(genesis, Full)`, same node, sink stable across both calls | **PASS**, author-reported, earlier exit-0 probe (sink stability was logged, not checked; the **re-run** checks it), paged like the indexer (next start = last added block): page 1 = **2,480** added (node batch cap `mergeset_size_limit*10`), page 2 = 640, reaching the sink; 3,120 chain blocks; identical added/removed lists and identical accepted-tx sets per chain block on every page, miner paused (sink stable). The batch cap means a response is a **prefix**, never "the tip" (F32/F33, Tβ03) |
| V2 `Full` field presence (hash, compute_mass, block_hash, block_time, lock_time, subnetwork_id, gas, payload, input sequence) | Author-reported, earlier exit-0 probe, which printed these as INFO and asserted nothing. The **re-run** asserts them as CHECKs (below). Then: no field absent at `Full`. Both real spends have resolved prevouts in V2 (`utxoEntry` amount, script, `blockDaaScore`, `isCoinbase`, verbose class/address). PQ spend shape: 1 input, signature script **3,739 B**, `sequence 0`, `sigOpCount 1`; 2 outputs, v1/32 B; **txID ≠ witness hash** (`080b60ff…` vs `ab12f1ff…`); verbose `computeMass` 4921 vs tx `mass` 898 (Python stores the verbose compute mass via gRPC tag 4) |
| V2 with `min_confirmation_count=10` (upstream default tip distance) | added 36 vs 47: withholds the last 11 chain blocks. Qaspa uses no artificial confirmation delay (F46, Tβ04) |
| V2 response byte-identical on gRPC and wRPC | **PASS** |
| Unknown hash → `getBlock`, V1, V2, `getBlocks` | all **errors**, never an empty success. gRPC `General("cannot find header …")`; wRPC `RpcSubsystem("cannot find header …")` (different error variants per transport) |
| Quiet tip (miner stopped): V1/V2 from the sink; sink unchanged after 3 s | **PASS**: empty success `0/0/0` on both versions and both transports |
| Unsynced node (isolated, genesis only) | Author-reported, earlier exit-0 probe. **Re-run** IBD poll 0 shows the same (`synced=false`, 0 blocks, V1/V2 `Ok(0)`): `is_synced=false`, blocks 0, and V1/V2 from genesis return **`Ok(0)`**: an empty success indistinguishable from a quiet tip (F08/F46: classify by cursor/sink/identity, never by an empty delta) |
| IBD (fresh node `--connect` to node1, 845 headers) | Author-reported, earlier exit-0 probe (its transition check then passed on any second poll; the **re-run** below qualifies only an observed unsynced→synced transition). Polls: `headers 355→845`, blocks `0→106→199→292`. V1 and V2 return the **growing partial prefix as `Ok`**. `is_synced` turned **true at 292/845 blocks**, so upstream's `is_synced` admission does not prove the source has the requested history. No `ConsensusInTransitionalIbdState` occurred: a header-first sync from genesis is not transitional. That error is shared by V1 and V2 (`rpc/service/src/service.rs` 98–100, 837–839, 1643), source-verified only |

**Re-run (review 6323418959; probe `a9fd2046`; 2026-12-14, macOS arm64).** Fresh fixture, same recipe. `kaspad` and `miner-agent` were built at branch head `4c9fdea8` (identical to `ab0b29e8` outside `services/` and `docs/`; sha256 `626b0f03…7a15` / `13d16dd8…8d44`), with the node args and loopback ports above. The same Linux x86_64 `pq_pay` binary (`62d06e57…3a85`, reused from its Docker volume, run as `linux/amd64` against `host.docker.internal:36610`) sent payment 1 key0→key1 1,234,567,891, txid `fc06ab34…37d6`, spending coinbase `23f0dc4c…0a7b:0`. Chained payment 2 key1→key2 1,000,000,000, txid `6097d1d6…533e`, spent `fc06ab34…:0`. Two `miner-agent` instances (`--target-bps 10`) then grew the DAG to 3,224 blocks with 2 tips. Both were paused (SIGSTOP) for `full` and `quiet`. The probe binary's logic equals `a9fd2046`; the committed source differs only in a rewrapped doc comment and a two-line usage message.

What the probe now asserts (each a CHECK; exit 0 only if all PASS; 1 on FAIL or none run; 2 bad invocation; 3 INCOMPARABLE; 4 NOT QUALIFIED):
- **getBlocks, per transport:** each page has `block_hashes.len() == blocks.len()`, `blocks[i].header.hash == block_hashes[i]` and `block_hashes[0] == low`. The walk follows the producer (`rpc/service/src/service.rs` `get_blocks_call`). A page is `low` plus the antipast range up to a selected-chain block, and the sink anticone is appended only on the page that reached the sink. So the next low is the last hash of a page without the captured sink, and the walk stops at the page holding it. The walk must reach the captured sink, repeat no block and contain every `tipHashes` entry. Then the two transports' walks must be identical JSON. This rule belongs to the probe only. It is not the production continuation, and it does not prove complete raw appearances under a moving DAG. Those stay I2 work (F15/F17/F21/B02) on the existing raw-path tests, and the earlier max-blue-work rule is not carried into production.
- **V2 `Full`:** the nine fields listed above are present on every accepted transaction. Fixture-only (`full` requires the fixture's spend txIDs, oldest first): the V2 ordinary-spend count is nonzero, resolved prevouts equal the input count, every expected ID is accepted in V2 and present in getBlocks, and each spends an output of the previous one. A resolved prevout is legitimately optional in general (for example one the node cannot resolve). Equality is required only of this controlled fixture, whose spends all spend live outputs.
- **Sink:** captured before the comparison and re-read on both transports after it. If it moved, `sink_stable_across_comparison` is INCOMPARABLE and the run exits 3, even if comparison checks then failed.
- **IBD:** `ibd.observed_unsynced_then_synced` PASSes only if a poll saw `is_synced=false` and a later one `true`. A node synced at the first poll is NOT QUALIFIED (exit 4), never PASS. `is_synced` still does not prove that the node holds the requested history.

| Re-run command (probe at `services/indexer/rust/target/release/examples/i0_rpc_probe`) | Exit | Key lines |
|---|---|---|
| `full 127.0.0.1:36610 127.0.0.1:37610 1975a834…6cf8 fc06ab34…37d6 6097d1d6…533e`, miners paused | **0** | `SUMMARY passed=37 failed=0 incomparable=0 not_qualified=0`. getBlocks: 13 pages / 3,224 blocks on each transport, hashes match bodies, sink reached, 0 repeats, both tips in the walk, identical JSON. 3,226 txs; every output `PubKeyMLDSAHash/v1/32B`; addresses equal local extraction. V1 = V2 on 2 pages (1,425 + 372 = 1,797 chain blocks), reaching the sink. `missing={}`, 2 ordinary spends, prevouts 2/2, both IDs in V2 and getBlocks, chained. V2 identical on both transports; sink stable. Unknown hash is an error on all four calls and both transports. Spend shape as above (1 input, 3,739 B signature script, 2 outputs v1/32 B) |
| same, expected genesis `00…00` (deliberate) | **1** | `profile_genesis_matches_expected FAIL` and `verify_pq_identity FAIL` on both transports; `SUMMARY passed=0 failed=4`. The mode stops before any later call |
| same, one unknown spend txid `cd…cd` (deliberate) | **1** | `fixture.expected_spend_ids_accepted_in_v2 FAIL`, `fixture.expected_spend_ids_in_getBlocks FAIL`; `SUMMARY passed=34 failed=2` |
| same, miners resumed during the run (deliberate) | **3** | `sink_stable_across_comparison INCOMPARABLE 6a5d5ccc… -> grpc bebc91b0… borsh bebc91b0…`; `SUMMARY passed=34 failed=2 incomparable=1`. The two FAILs (getBlocks transport equality, `paged_delta_reaches_sink`) are void under a moved sink |
| `full` without spend txIDs | **2** | usage |
| `quiet 127.0.0.1:36610 127.0.0.1:37610 1975a834…6cf8`, miners paused | **0** | `v1=0/0/0 v2=0/0/0` from the sink on both transports, sink unchanged after 3 s; `SUMMARY passed=7 failed=0` |
| `ibd 127.0.0.1:36620 1975a834…6cf8`: fresh node2 (`--connect=127.0.0.1:36611`, ports 36620/37620/36621) started just before, miners running | **0** | polls 0–2 `synced=false blocks=0 headers=1070→3167 v1=Ok(0) v2=Ok(0)`; poll 3 `synced=true blocks=1683 headers=3387 v1=Ok(890) v2=Ok(939)` (separate calls during sync); `ibd.observed_unsynced_then_synced PASS unsynced first at poll 0, synced at poll 3` |
| `ibd` against node1, and against node2 after it synced | **4** both | `ibd.observed_unsynced_then_synced NOT_QUALIFIED synced at the first poll …`; `SUMMARY passed=0 failed=0 incomparable=0 not_qualified=1` |

All processes were stopped after the runs. The re-run again showed `is_synced=true` with a partial body set (1,683 of 3,387), which confirms F08: admission must not rest on `is_synced`. The V1 page size differed from the first fixture (1,425 chain blocks on page 1 instead of 2,480): with accepted transactions the batch cap counts merged blocks (`service.rs` 840–845), and this DAG was wider. A response is still a prefix.

**Transport choice: gRPC (local typed `kaspa-grpc-client::GrpcClient`).** Evidence:
1. It is the only route common to every existing indexer consumer: `services.env.example` (`KASPAD_HOST_1=127.0.0.1:16610`), pilot `*_RPC`, live-chain `run.sh`/`integrated.sh` (no Borsh listener), and Compose (`--rpclisten=0.0.0.0:16110` and no `--rpclisten-borsh`, so Borsh is not actually served there).
2. Both transports returned identical data, so nothing is lost.
3. `GrpcClient` implements the same `RpcApi` trait upstream calls, so the swap is confined to `kaspad/src/manager.rs` (68 lines) and needs no new configuration key. wRPC would need a new Borsh endpoint setting for the indexer, the upstream `Resolver` fallback removed, and the Compose node changed.
4. wRPC is rejected as a production transport for this slice. There is no dual transport and no negotiation. The probe's wRPC client is a dev-only comparison.

**API version choice:** **V2 (`getVirtualChainFromBlockV2`, `RpcDataVerbosityLevel::Full`, `min_confirmation_count = None`)**. Qualified against the proven V1 on the same node and start, page by page (identical added/removed chains and accepted sets over 3,120 chain blocks, including two chained PQ spends). It is upstream's existing call, so `fetch_virtual_chain.rs` keeps its shape (smaller diff), and it carries the resolved prevout amount/address that accepted spends need (F38/F39). V1 is not kept as a fallback, so there is no dual processor. Conditions for I3: (a) acceptance still requires the stored raw block and txs (F33), with V2 data treated as a delta, not as the raw archive; (b) no tip-distance delay; (c) removed-chain/reorg equality is shared code (`async_get_virtual_chain_from_block`, `service.rs` 846 vs 1649) but was not exercised live here, so I3 must cover it with the existing reorg cases; (d) transitional-IBD errors (identical in V1/V2) are a source error, never an empty delta.

**I0.4 result:** **PASS**. Re-run with the checking probe: `full` 37 PASS / 0 FAIL, exit 0, on 3,224 blocks with two chained PQ spends; `quiet` exit 0; `ibd` transition PASS, exit 0. The deliberate wrong-genesis, wrong-spend, moving-sink and already-synced runs exit 1, 1, 3 and 4. The earlier author-reported run (23 CHECK lines PASS on 3,121 blocks, exit-0 probe) stays as history. The getBlocks claim is limited to transport equality and hash/body correspondence of the probe's sampled walk on a stable DAG. One transport (gRPC) and one API (V2) selected. **NOT RUN:** a live `ConsensusInTransitionalIbdState` (needs a pruning-proof IBD), a live reorg/removed-chain comparison (left to I3 tests), and Linux x86_64 execution of the probe itself (it ran on macOS arm64 against the macOS node; the PQ payments were Linux x86_64).

## I0.5 SQL shape

**Inputs.** Goose migrations `services/api/db/migrations/001..004` (tree `45f21aa2f6e8`, identical on master/#55/#84), `services/api/db/sqlc/{schema.sql,queries/*.sql}`, Go handwritten SQL under `services/api/**`, the Python writer at #84 (`BlocksProcessor.py`, `VirtualChainProcessor.py`, `TxAddrMappingUpdater.py`, `helper/KeyValueStore.py`, `models/*`), and upstream `database/migrations/schema/up.sql` (schema_version 23, unchanged v2.3.0→beta) plus `database/src/{models,query}`.

**Consumer count (source query analysis at #84).** For each writer-owned relation: `git grep -w -E "(FROM|JOIN|INTO|UPDATE) +<rel>"` over the sqlc queries, plus the handwritten Go files that name it.

| Relation | sqlc query refs | Go files (non-test) | Python writer refs |
|---|---:|---:|---:|
| blocks | 12 | 7 | 33 |
| block_parents | 1 | 2 | 3 |
| transactions | 13 | 4 | 34 |
| transaction_blocks | 4 | 3 | 2 |
| tx_inputs | 8 | 2 | 15 |
| tx_outputs | 6 | 3 | 19 |
| utxos | 8 | 3 | 2 |
| address_tx | 6 | 3 | 4 |
| stealth_outputs | 14 | 3 | 17 |
| tx_id_address_mapping / vars | 0 / 0 (vars read by `cmd/api/ready.go`) | 0 / 1 | 4 / 1 |

Every Go query keys on lowercase-hex `VARCHAR(64)` hashes and on the Qaspa column names.

**Relation and field coverage (A = keep the Goose schema, adapt the SQLx writer).**

| Qaspa relation (Goose) | What the Python writer stores | Upstream v2.3.x layout | A: writer adaptation required (I2/I3) |
|---|---|---|---|
| `blocks` | hex PK; version; daa/blue score; `blue_work` hex; merkle roots; `utxo_commitment`; `pruning_point`; `timestamp`; `bits`; `nonce NUMERIC(20,0)`; `difficulty` (verbose); `selected_parent_hash`; `is_chain_block` only from acceptance | BYTEA keys; `nonce`/`blue_work` BYTEA; no `difficulty`/`is_chain_block`; extra `transaction_ids`, `merge_set_*` arrays | Hex encoding, NUMERIC nonce, verbose `difficulty` (also read by #90's info endpoint), chain flag owned by acceptance (F19, F35) |
| `block_parents` | `(block_hash, parent_hash, parent_level)`, all levels, PK `(block_hash,parent_hash)`, FK→blocks | `block_parent`, level 0 only, no level column, no FK | Map every level with `parent_level`, keep the first level on PK conflict (F20) |
| `transactions` | hex txID PK; `hash` (witness/full); `subnetwork_id` full 40-hex; `mass` = verbose compute mass (gRPC tag 4) incl. 0, NOT NULL; `block_time`; `version`/`lock_time`/`gas` model defaults 0; payload not written; acceptance columns (`is_accepted`, `accepting_block_hash`, `accepting_block_blue_score`, `accepting_block_time`) | BYTEA; compressed subnetwork (NULL for native); `mass` 0→NULL INTEGER; `version` 0→NULL; one representative `block_hash`; composite `inputs[]`/`outputs[]` | Keep the current written values and defaults exactly (F21, F22, F27); acceptance columns only in the accepted unit (F34, F35) |
| `transaction_blocks` | every `(txID, block_hash)` appearance, incl. a tx repeated in later blocks; PK + both FKs | **none**; `blocks.transaction_ids` array + single `transactions.block_hash` | Keep `transaction_blocks` as the one all-appearances relation (F21). Its 4 sqlc queries (blocks.sql:95/101, transactions.sql:38/44) stay unchanged. |
| `tx_inputs` | `BIGSERIAL id` (the mapper's `last_id_counter_inputs` range), `input_index INT`, prevout hash/`INT` index, `signature_script`, `sig_op_count INT`, `sequence BIGINT` | Composite element: SMALLINT index/prevout index, no `sequence`, `compute_budget`/`covenant_id` | Separate rows, INT widths, `sequence`; the surrogate id ordering is a mapper contract (F24, F41) |
| `tx_outputs` | `BIGSERIAL id`, `output_index INT`, `amount BIGINT`, script bytes, **`script_version`**, **`script_type` enum** (incl. `pubkey_mldsa_hash`), canonical address **with prefix**, spend columns only from acceptance | Composite element: SMALLINT index, script bytes **without version**, address via `payload_to_string()` (prefix stripped), covenant fields | Script version + class + prefixed canonical address (I0.4: prefix stripped by `payload_to_string`), checked amount; spend columns from acceptance (F23, F25, F38) |
| `utxos`, `address_tx`, `stealth_outputs` (+004 `is_accepted`) | accepted-only projections, written in the acceptance transaction | **none** (`addresses_transactions` is a raw address→tx index without amounts or direction) | Ported accepted-effect SQL in the one acceptance transaction (F36–F40) |
| `tx_id_address_mapping` | raw address lookup with durable id counters/overflow | `addresses_transactions` (closest analogue, different keys) | Keep the Qaspa table and mapper semantics (F41–F43) |
| `vars` | Qaspa keys (identity, `raw_last_block_hash`, `vspc_last_start_hash`, coverage, capabilities, mapper counters) | `vars` with `schema_version`, `block_checkpoint`, `vcp_checkpoint` | Qaspa keys only; never write upstream `schema_version`/checkpoint keys (F06, F34, F44–F46; U08/U09) |
| `mldsa_anchors`, `mldsa_delegations`, `network_info` | not written | none | unchanged, outside the writer |

**B (upstream physical layout + minimal Qaspa fields), as estimated by source/query analysis:**
- A new Goose schema plus a full rebuild.
- Every hash column changes from hex `VARCHAR` to `BYTEA`, so all ~72 sqlc query references across 9 relations change, plus their Go DTO/handler encoding.
- New columns are still needed for script version/class, `sequence`, `lock_time`/`gas`, `parent_level`, `difficulty`, chain flag and acceptance metadata.
- The `utxos`/`address_tx`/`stealth_outputs`/`tx_id_address_mapping` projections are still needed: upstream has no analogue.
- A GIN index on `blocks.transaction_ids` would be needed, and the four `transaction_blocks` queries rewritten as array lookups.

B cannot reuse the upstream insert SQL unchanged, because the composite arrays lack Qaspa fields. It adds a Go/API change surface that the plan forbids except for "narrowly affected" queries, and it needs a fresh-DB cutover. It is neither smaller nor safer. Nothing indicates it is materially faster; that would need G6 measurement.

**Decision: A** (keep the Goose schema, adapt the SQLx models/queries), the plan's default. No physical schema change and no migration. B is rejected on source/query analysis. **Isolated SQL probe: NOT RUN (not needed).** The decision does not depend on query timing, and A changes no schema. Touched upstream files under A: `database/src/models/*` (field seam: hex hash type, Qaspa rows), `database/src/query/{insert,select,upsert,misc,delete}.rs` (Qaspa tables; caller transaction), `database/src/client.rs` (no auto-DDL, schema-range check, writer lock/fence). Upstream `common.rs` batch/bind helpers and the SQLx pool are reused. `migrations/schema/*.sql` stay reference-only.

**I0.5 result: PASS (decision A recorded; no schema change, single Goose owner).**

## I0.6 Re-estimate against the actual seams

**Measured base.** Upstream v2.3.1-beta1 has 4,452 nonblank Rust lines in 65 files. Of these, about 1,390 are excluded from the runtime and are not adaptation work: `web/*` ~900, `prune.rs` 234, plus pruning in `query/delete.rs`. The Python writer at #84 has 1,990 nonblank production lines: BlocksProcessor 352, VirtualChainProcessor 293, KaspadMultiClient 217, stealth_enricher 190, TxAddrMappingUpdater 187, KeyValueStore 164, KaspadThread 157, main 155, dbsession 118, SourceFollower 54, KaspadClient 53, Event 26, config 24. Tests: 152 definitions in 16 files. **125 of them (2,703 nonblank lines) are white-box**: they import Python modules (`test_accepted_state_db` 26, `test_recovery_db` 40, `test_chain_identity` 23, `test_kaspad_channel` 8, `test_models` 13, `test_stealth_enricher` 15). 27 are black-box (live_api 7, live_h4 1, live_integrated 6, live_money 5, live_node 1, live_reorg 2, backup_restore 5) and can run against the Rust process with the existing oracle.

### Seam map (F-IDs → actual upstream file → I0 evidence → slice)

| F-IDs | Actual seam in `services/indexer/rust/` | I0 evidence that changes the work | Slice |
|---|---|---|---|
| F01, F03 | `cli/src/cli_args.rs` (210), `indexer/src/main.rs` (239), `settings.rs` | Upstream flags for exclude/disable/prune/initialize/upgrade must be refused. Qaspa env (SQL_URI→DATABASE_URL, KASPAD_HOST_n, EXPECTED_GENESIS_HASH, ADDRESS_PROFILE, ENABLE_*) replaces `--network`/`--rpc-url` | I1 |
| F02, F58 | `database/src/client.rs` (304) | `create_schema` runs unconditionally at `main.rs:63`: remove it and add a read-only Goose version-range check. Storage A (I0.5) | I1 |
| F04, F05 | `database/src/client.rs` | No upstream equivalent. Port the dedicated lock session and fence (dbsession 118 lines Python) | I1 (+ used by I2–I4) |
| F06, F07, F09, F12 | `indexer/src/vars.rs` (15), `main.rs`, `kaspad/src/manager.rs` | `verify_pq_identity(chain, genesis)` exists locally and PASSes; genesis is served parentless; `getBlockDagInfo.network` = `devnet` only (no identity). Binding/bootstrap logic is still to be ported | I1 |
| F08, F10, F11, F13, F14 | `kaspad/src/manager.rs` (68) | **Transport = gRPC** (I0.4): `GrpcClient` implements the same `RpcApi`, so the upstream call sites stay. `is_synced` is true at 292/845 blocks during IBD (author-reported; re-run: 1,683/3,387), and an unsynced node returns `Ok(empty)` deltas: classification must use the cursor/sink, not `is_synced` | I1 |
| F15–F18, F21, B02, B03, B08 | `indexer/src/blocks/{fetch_blocks,process_blocks}.rs` (322), `transactions/process_transactions.rs` (233) | getBlocks over gRPC equals wRPC byte for byte, for the probe's sampled walk only, with hash/body correspondence checked (I0.4). The production continuation and complete raw appearances are I2 work, not proved by the probe. One raw unit; drop the VCP wait (B08); idle flush | I2 |
| F19, F20, F22–F27, B14, B15 | `mapping/src/{blocks,transactions,mapper}.rs` (630), `database/src/models/*` (~250) | Prefix lost by `payload_to_string`; script version dropped; 0→NULL for NOT NULL columns; `i16` indexes vs `INT`; parent levels; `difficulty`; hex keys. Compact PQ output = `PubKeyMLDSAHash`, script v1, 32 B, local `extract_script_pub_key_address` == node verbose address | I2 |
| F17, F21, F34–F45 SQL | `database/src/query/{insert,select,upsert,misc,delete}.rs` (452) | Storage A: SQL for Qaspa tables, caller transaction, `transaction_blocks` kept | I2/I3 |
| F31–F36, F46, B10, B11 | `indexer/src/virtual_chain/*` (350), `checkpoint.rs` (101) | V2 `Full` selected (equal to V1 on 3,120 chain blocks, 2 pages, author-reported; re-run: 1,797 chain blocks, 2 pages; the node batch cap of 2,480 merged blocks makes every response a prefix). V2 with `min_confirmation_count=10` (upstream default) withholds 11 of 47 chain blocks, so use none. Quiet tip and unknown start behave as I0.4 shows | I3 |
| F37–F40 | new accepted-effect SQL in `virtual_chain/accept_transactions.rs` | No upstream analogue (upstream v2 has no UTXO/address amounts): ported from VirtualChainProcessor 293 lines | I3 |
| F41–F43 | mapper pass in `database/query` + `vars.rs` | V2 resolves prevouts only for **accepted** txs; `tx_id_address_mapping` also covers observed/unaccepted txs and late prevouts, so the mapper stays (D2 asks whether V2 data may simplify it) | I4 |
| F44–F46, F51 | `vars.rs`, `checkpoint.rs`, `signal/src/signal_handler.rs` (75), `main.rs` | Coverage/capabilities and bounded shutdown; IBD/lag evidence above | I4 |
| F28–F30 (stealth compat) | mapping + insert | Shipped `ENABLE_STEALTH_INDEXING=false`; see owner decision D3 | I2/I3 (conditional) |
| F47–F50 | Go API, Socket.IO, Explorer (unchanged) | Storage A keeps every query; #90 adds a reader of `blocks.difficulty` | none (consumers) |
| F52–F56 | release-bundle, Dockerfiles, Compose, run.sh/integrated.sh, CI | vergen needs Git metadata or a Qaspa build receipt; Rust 1.96 toolchain in the CI/release image; Compose node has no Borsh listener (irrelevant with gRPC) | I5 |
| F57, F60 | `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `UPSTREAM.md` | Done in I0.2/I0.3 | I0 |
| F59 | upstream queues/batches | not measured (G6) | I6 |

**B01–B15:** classified in the preservation matrix and unchanged by I0. I0 adds evidence for B02/B10 (V1/V2 and the unknown-start error), B08 (the raw↔VCP wait is removed in I2), B14 (local `parents_by_level` compiles; levels are needed), B15 (compiled after the Toccata-field patch; I0.3) and B06/B12/B13 (excluded web/prune paths).

**Tests:** the 27 black-box definitions are reused against the Rust process. The 125 white-box definitions need Rust integration tests (`cargo test` against a disposable PostgreSQL with ported fixture builders) that assert the same meaning. Tβ01–Tβ09 from the test ledger are covered inside those ports; they are not additional tests.

### Updated budget (new/modified nonblank handwritten lines)

| Slice | Plan | I0 re-estimate | Concrete drivers |
|---|---:|---:|---|
| I0 | 250–500 | **+327/−24 actual** | Build fix +21/−24 (`Cargo.toml` +4/−3, mapping +17/−21); dev-only probe example (295) and its dev-dependency manifest lines; within 250–500 |
| I1 | 400–800 | 500–850 | gRPC swap is small (same `RpcApi`), but classification/epoch/failover (KaspadMultiClient 217 + KaspadThread 157 Python), lock/fence (118), binding (part of KeyValueStore 164), config refusal and removing auto-DDL are not in upstream |
| I2 | 800–1,600 | 900–1,400 | Storage A: models + hex hash type, 6 table inserts in one caller transaction, mapper field fixes listed in I0.3/I0.5, raw unit and idle flush |
| I3 | 800–1,500 | 800–1,500 | Accepted effects have no upstream analogue (UTXO/spend/address/chain flags/coverage/cursor in one transaction) |
| I4 | 550–1,000 | 550–1,000 | Mapper counters/overflow (TxAddrMappingUpdater 187), coverage/capabilities, source loss, shutdown |
| I5 | 450–850 | 500–900 | + build-metadata seam (vergen) and the 1.96 toolchain in the existing release/CI images |
| **I0–I5** | **3,250–6,250** | **3,550–5,950** | |
| I6 | 1,600–3,000 | 2,000–3,300 | 125 white-box Python definitions (2,703 lines) need Rust assertions; black-box reuse |
| **Total** | **4,850–9,250** | **5,550–9,250** (point ~7.4k) | |

Excluded upstream code removed from the runtime path (`web/*`, `prune.rs`, pruning SQL, auto-DDL, resolver), unchanged upstream lines, the lockfile and docs are reported separately and are not counted.

**Stop-condition check:**
- Projected total stays under ~9.3k.
- No physical schema change (storage A).
- No whole-workspace upgrade (nested 1.96 toolchain, local v1.1.0 crates, root untouched).
- No shared crate change.

**No STOP.** The I6 high end leaves little margin, so options D2 and D3 below are the levers that keep it inside the envelope.

**I0.6 result: PASS (single budget updated; within envelope).**

## I0.7 Post-I0 deltas (audit 7679790149, 13 December)

I0.1–I0.6 above are **historical evidence** against #55 `2f46444e`, #84 `4a40e1d9`, #93 `9a7d11d0` and plan #95 `deff6de2`. They stay as build/probe evidence and are not re-labelled as parity. The inputs have moved since:

| Input | I0 SHA | Live | Delta the Rust writer must reconcile |
|---|---|---|---|
| #55 `mvp/services-recovery` | `2f46444e` | `a4d6a64b` at review 6323375652, 19 commits after `2f46444e`. Indexer-affecting: `33f3f966`, `18cedd49` (owner), `c72fa569`, `72588af6` (a `getBlocks` error is a lost source, not idle), `97d36fb9` (logs the active endpoint), `dae3f4a3` (retry on an untried verified endpoint). **Refresh the F/test baseline and the review dispositions against the then-current #55 head before integrated implementation (I2+).** Earlier: `c72fa569` (`33f3f966`, `18cedd49` by the owner; `c72fa569` test-only fix of the coinbase id length in the new checkpoint) | **Raw payload persistence.** `transactions.payload` (existing BYTEA, no migration) now stores the gRPC hex payload as bytes: `""` = known empty → `b""`; absent field → **NULL** (unavailable, never normalised to empty). Re-observation may fill only a NULL payload; a different payload for the same txID is refused (`ValueError`), in queue and against the stored row. REST adds `payload_available`; the Explorer shows missing vs empty. The live checkpoint compares every stored payload to the node observation, plus one accepted coinbase and each plan transaction through REST. This supersedes row `transactions` in I0.5 ("payload not written"). |
| #84 `fix/indexer-view-tags` | `4a40e1d9` | `4a40e1d9`, now 4 ahead/2 behind #55 with a conflict | Reconcile after #55's payload fix and G9; F29 unchanged |
| #93 `feat/pq-payload-archive-20261213` | `9a7d11d0` | `842f78a4` (+1 commit, `testing/integration/src/pq_recovery_tests.rs` only) | A signed non-empty historical transaction survives real pruning and archive reopen. No `rpc/` change; `pq_payment_version` watch (F07/F08) unchanged |
| plan #95 | `deff6de2` | `deff6de2`, 13 commits on master `ab0b29e8` | #98 is 9 ahead/0 behind master and 9 ahead/13 behind #95: the plan is **not an ancestor**. The receipt links the plan only at that pinned SHA; plan text is not in this tree |

**New rows for the preservation matrix / test ledger (to apply when the plan is refreshed; not applied in #95 by this PR):**
- **F-payload (new, PRESERVE; corrected per review 6323375652).** Payload is a **raw observation** contract, not an accepted-only field. The authoritative writer of `transactions.payload` is the raw `getBlocks` path: every observed transaction, accepted or not, including appearances that are never accepted. It writes `""` (known empty) as `b""` and an absent field as NULL. On re-observation it may only fill a stored NULL; contradictory bytes are refused, both in the queue and against the stored row (#55 `BlocksProcessor._transaction_payload`/`_add_txs`). V2 `Full` may **corroborate** accepted transactions, but it is never the only writer of raw bytes and never overwrites an observation. A V2 contradiction is a refusal, not a rewrite. No extra schema and no payload service. This row refines F21/F22.
- **Rust tests:**
  - known empty vs absent;
  - coinbase payload;
  - ordinary non-empty payload;
  - a payload on an **unaccepted/rejected** observed transaction;
  - the **same tx repeated** across appearances in several blocks;
  - fill of a stored NULL;
  - conflict refusal, both queued and stored, including a V2 corroboration that disagrees.
- **Live parity:** the existing payload checkpoint in `test_live_integrated.py`, unchanged.
- **Ledger.** Add `test_accepted_state_db.py` payload cases from `33f3f966` and `check_payload_bytes_at_checkpoint` to the inventory (the 152-test count is historical).

**I1 admission binding (requirement).** RPC admission binds to the connection actually used: the identity proof (`verify_pq_identity` against local trusted profile chain and genesis), the configured profile, and the admission/contract revision (`pqPaymentVersion`) are checked on that connection and re-checked on every reconnect. They are never taken from another connection, a cached earlier answer or the response itself. A mismatch refuses writing.

**Still NOT RUN:** probe on native Linux x86_64; live reorg/removed-chain V1-vs-V2 parity; any Rust → PostgreSQL write. **Not claimed:** replacement of the Python writer, or any G0–G8 parity. The six owner decisions below stay open; the audit did not approve any of them.

## I0.8 Inherited-defect intake (CodeRabbit review 6322505914)

The review covers the pristine upstream import only. Each finding was checked against the code at `1ff5624f` and against the local `rpc/service`/`consensus` code it cites. **No finding changes I0.** Each one is either fixed in a slice or removed together with a path the plan already excludes.

| Finding | Verdict | Plan row | Disposition |
|---|---|---|---|
| A1 startup DDL (`main.rs:58-63`, `client.rs:208-211`, `down.sql`/`up.sql` names overlap Goose) | CONFIRMED | F01, F02, U09, I0.6 seam | **Removed in I1.1.** No `create_schema`/`drop_schema` on startup, a read-only Goose version-range check, `-c`/`-u` refused |
| A2 / 4906506340 bootstrap writes `schema_version` 23 before the tables, one commit per statement | CONFIRMED | U09 | **Removed in I1.1.** The DDL path is deleted, not made atomic |
| A3 VCP effects committed apart from the cursor; a save error is only logged | CONFIRMED | F34, B11, U07, §4.2 | **Fix in I3.2/I3.3.** One transaction for removals, additions, projections, coverage and cursor, behind the fence. Read back after an ambiguous commit |
| A4 / 4906506363 removal-only V2 delta dropped (`fetch_virtual_chain.rs:47`); forwarding it would panic at `process_virtual_chain.rs:44` | CONFIRMED (trigger: upstream `tip_distance` 10, already rejected in I0.4) | B10, §4.6, F33, F46, Tβ04 | **Fix in I3.1.** A removal-only response lists the cursor itself as removed, so the cursor is not a valid resume point and retrying from it repeats the same response. Do not apply the removals alone, and do not change any money state for them. Mark the state incomplete. Resume only from a proved common ancestor of the sink. If no such ancestor can be established, stay unready until a supported recovery source is available. Do not pass `min_confirmation_count`. A proved common ancestor is **not itself an applied cursor**: the durable cursor and the old accepted effects stay in place. A delta fetched from that ancestor may omit the removed old suffix, so the cursor is not advanced or replaced to it. **I3 invariant:** one verified transition reconciles the removed suffix against that exact stored state plus an applicable new prefix, and commits effects, coverage and cursor atomically. Without that proof, stay unready and use the existing supported recovery boundary. Regression: the existing removal-only/flip-back case is extended with the eventual recovered transition and compared to a clean replay. How the proof and the recovery source are done is left to I3.1 under B10/§4.6 (reviews 6322593903, 6323375652) |
| A5 / 4906506336 / X5 credentialed URL logged (regex masks only `postgres://postgres:`), and `trace!("{:?}", cli_args)` | CONFIRMED | **NEW**, added to F01 | **Fix in I1.1.** Log host and db only, a redacting `Debug` for settings, a log test with a password-bearing URL for a role other than `postgres` |
| A6 unauthenticated listener on by default (`main.rs:182-184`; example binds `0.0.0.0`) | CONFIRMED | U12, §4.7, UPSTREAM.md | **Removed in I1.1.** Re-enabling it needs an identified consumer plus a network and auth boundary (I5) |
| 4906506342 txs queued while tx processing is disabled | CONFIRMED | F03, U13 | **Removed in I1.1** (`--disable` refused) and I2.2 (one raw work item) |
| 4906506348 checkpoint read error treated as missing (`vars.rs:6-12`) | CONFIRMED | B05, B09, U08 | **Fix in I1.3.** Absent means the validated history anchor; a read error means refuse or retry |
| 4906506351 prune deletes parents after a child prune failed | CONFIRMED | U10, B06 | **Removed in I1.1** (runtime pruning excluded, flags refused) |
| 4906506353 tx flush waits on a disabled VCP | CONFIRMED | B08, U13, I2.2 | **Removed in I2.2** (the wait is deleted) and I1.1 (flag refused) |
| 4906506357 `unwrap` on an output with no address (`mapping/src/transactions.rs:344`, raw path ~296-303) | PARTLY. Unreachable on the PQ profile: every output must be `PubKeyMLDSAHash`. Reachable on non-PQ profiles | F23, F42 | **Fix in I2.1/I3.2.** Address or `None`, skip non-address outputs |
| 4906506370, 4906506375, 4906506379, 4906506382, 4906506384, X7: metrics lock held across awaits, cgroup underflow, `reltuples` −1, unbounded/UTF-8 trace body, health with VCP disabled | CONFIRMED; reachable only through the HTTP listener | U12, B13 | **Removed in I1.1** with the listener. If a listener is re-enabled (I5), all six are required fixes there |
| 4906506390 wRPC client left running after a post-connect rejection; `panic!` on mismatch | CONFIRMED | F08, F11, F13, I0.7 | **Fix in I1.2.** The gRPC manager with PQ-identity admission disconnects on every rejection, keeps the original error, and has no Resolver |
| X1, X2 checkpoint coordinator clears markers; the checkpoint queue is retried after shutdown | CONFIRMED | B04, F17, F34, F51 | **Removed in I2.2/I2.3.** One raw unit owns its cursor. Shutdown bound tested in I4.2 |
| X3 timed flush only on a successful pop | CONFIRMED | B08, F16, I2.4 | **Fix in I2.4** |
| X4 `prune_batch_size=0` | CONFIRMED | U10, B06 | **Removed in I1.1** |
| X6 shutdown broadcast lost for a late subscriber | CONFIRMED; the only subscriber is the listener | U12, F51 | **Removed in I1.1.** Guard: any adapted subscriber subscribes before checking `is_shutdown()` (F51/I4.2) |
| X8 probe check compares only transaction-ID counts (`i0_rpc_probe.rs:104`) | CONFIRMED. The receipt row already claims only a count | D6 | **Changed after I0 (review 6323375652 P2):** the probe compares ordered IDs, counts every CHECK, and exits 1 if any check failed or none ran, 2 on invalid invocation. **Review 6323418959 (P2 ×3, `a9fd2046`):** getBlocks hash/body correspondence and the producer continuation replace the max-blue-work walk, with the claim limited to transport equality of that sampled walk. V2 `Full` field presence and the fixture's spend IDs, nonzero spend count, prevouts = inputs and chaining are CHECKs. A moved sink makes the run INCOMPARABLE (exit 3). `ibd` passes only an observed unsynced→synced transition; an already-synced node is NOT QUALIFIED (exit 4). `SUMMARY` prints all four counters. Re-run on a fresh fixture: PASS exit 0, plus deliberate exits 1/1/3/4 (I0.4). Earlier results keep their *author-reported, earlier exit-0 probe* label |

**New plan items:**
- credential-safe logging (F01, I1.1);
- the shutdown-subscriber guard (F51);
- hardening preconditions for any re-enabled listener (U12/I5);
- optional, owner/S decision for I5: a writer PostgreSQL role without DDL or ownership on Goose objects, as defence in depth behind the DDL-free code.

## I0 summary and open owner decisions

| Gate item | Result | Chosen path / evidence |
|---|---|---|
| I0.1 baseline | PASS (final merged baseline PENDING) | #55 `2f46444e`, #84 `4a40e1d9` = plan SHAs; no new path; two #55 findings open; #90/#93 watch |
| I0.2 import | PASS | `8a98dd1e` subtree = tree `2ccdca15…` (commit `5e7ffb7e`, v2.3.1-beta1); `UPSTREAM.md` with 101 dispositions |
| I0.3 build | PASS | Nested workspace, Rust 1.96.0, local v1.1.0 crates, 7→0 errors, 0 warnings; Linux aarch64 and x86_64 locked release builds of `b0f04e09` |
| I0.4 RPC | PASS (re-run with checking probe, exit 0; 3 sub-items NOT RUN) | **gRPC** (`kaspa-grpc-client`) + **V2 Full, no tip distance** |
| I0.5 SQL | PASS | **Storage A** (Goose schema unchanged; `transaction_blocks` kept); SQL probe not needed |
| I0.6 estimate | PASS | 5,550–9,250 (point ~7.4k), no STOP condition |
| I0.8 review intake | RECORDED | CodeRabbit 6322505914: 0 I0 changes; all inherited, fixed in I1–I4 or removed with excluded paths; 3 new plan items + 1 optional owner item |
| I0.7 deltas | RECORDED | #55 payload persistence (new F-payload row, raw-observation contract), #93 test-only, plan not an ancestor; I0.1–I0.6 historical |

**Decisions for the owner / S before I1 (none blocks I0):**
- **D1 Baseline timing.** I1 production edits wait for the squash-merged #55/#84 (plan §1.1). Then refresh I0.1/I0.5 and the F/test ledger, and re-run the identity probe if #90/#93 merge.
- **D2 Mapper.** Keep the late-prevout/overflow mapper (default; covers unaccepted and late inputs). Using V2-resolved prevouts would only simplify the accepted-spend path. Replacing the mapper would need the proof that implementation-and-sync §4.7 requires.
- **D3 Stealth compatibility ingestion.** Either port the version-16 parse and late-row path (F28–F30; ~200–350 lines incl. tests) or have the Rust writer **refuse** `ENABLE_STEALTH_INDEXING=true` before writing. The shipped Stage B profile has it false, and acceptance-side flag updates stay. Refusing reduces I2/I6 and keeps the envelope margin. If refused, that must be an explicit owner disposition of F28–F30, failing closed before any write. A silent loss of stealth rows is not acceptable (review 6323375652).
- **D4 Build identity.** Upstream's vergen-git2 build fails without Git metadata, and its version string is the Qaspa describe. I5 must pick one: supply Git metadata in the sealed build, or replace it with the existing Qaspa source/build receipt (`cli/build.rs` ADAPT IF NEEDED).
- **D5 Toolchain/lock policy.** The nested workspace pins Rust 1.96.0 (root stays MSRV 1.88). Release/CI images need 1.96. 241 shared third-party crates resolve at versions other than the root lock. Accept as is, or align the nested lock to root versions in I1.
- **D6 Probe.** Keep `kaspad/examples/i0_rpc_probe.rs` (dev-only) as I1 transport evidence, or remove it once I1's real identity tests exist. Any replacement test must keep the same contract: a failed check, no check, or an invalid invocation gives a nonzero exit, and a moved sink or an unqualified fixture is never a PASS. **If the probe is retired after I1, its equivalent assertions must be reused in the existing focused tests** (review 6323418959): identity from the trusted profile, getBlocks hash/body correspondence, V2 `Full` required fields, the controlled fixture's spend IDs / nonzero spends / prevouts = inputs, sink stability across a comparison, and the IBD unsynced→synced qualification. Retiring it must not drop them.

**NOT RUN in I0, with reasons:**
- Live `ConsensusInTransitionalIbdState`: needs a pruning-point IBD; source-verified only.
- Live reorg/removed-chain V1-vs-V2 comparison: shared node code; covered by the I3 reorg tests.
- Isolated SQL probe: not needed for the A/B decision.
- Running the probe on Linux x86_64: the probe and node ran on macOS arm64, while the Linux builds and the PQ payment signer were x86_64/aarch64 Linux.
- Rust binary execution against a node or DB: no adaptation exists yet (I1+).
- Any F01–F60 behaviour or the 152 named tests on Rust: they start in I1–I6.
- G6 performance.
- Upstream three-way update exercise: I6.4.

## I1 implementation receipt (slices I1.1–I1.3)

**Owner decision, 14 December 2026 (overrides the D1 timing above).** I1 starts now, isolated in the nested workspace, without waiting for #55 to merge. The F/test baseline refresh against the final merged #55 (I0.1, §I0.7) still happens **before I2+**. The Python behaviour ported here is read from #55 `origin/mvp/services-recovery` at `04b6ae3327ba2b429ec16b49c6987804fa8b6bf4` (`main.py`, `config.py`, `dbsession.py`, `kaspad/KaspadMultiClient.py`, `kaspad/KaspadThread.py`, `helper/KeyValueStore.py`, `SourceFollower.py`); that branch is not edited. Plan: #95 `deff6de2`, implementation-and-sync §3.2, §4.3–§4.5, §6.1 rows I1.1–I1.3.

**What I1 does not do.** The binary still stops before the upstream pipeline. Raw ingestion, acceptance and the mapper write upstream-shaped SQL until I2/I3 adapt them, so the process exits with a refusal before any index write (`start_processing` is kept unchanged for I2, marked `#[allow(dead_code)]`). No Goose migration, schema or Go/Socket.IO change. No root `Cargo.toml`/`Cargo.lock` change.

**Test environment.** macOS arm64, host `rustc 1.98.1` (Homebrew; no rustup, so `rust-toolchain.toml` 1.96.0 is not applied on the host). PostgreSQL: disposable `postgres:15-alpine` container (the Compose image), loopback port only, removed afterwards. DB-backed tests are `#[ignore]` without `QASPA_TEST_DATABASE_URL` and are run with `-- --include-ignored`; an ignored run is never counted below.

### I1.1 Config, schema range, no DDL/listener/pruning, credential-safe logging

| Change | Where | F / review row |
|---|---|---|
| `--rpc-url`, `--network`, `--database-url` removed. `--listen`, `--base-path`, `--initialize-db/-c`, `--upgrade-db/-u`, `--ignore-checkpoint`, `--prune-db`/`--retention*`/`--prune-batch-size`, `--enable`, `--disable`, `--exclude-fields`, `--ignore-self-sends` are `#[clap(skip)]`: no longer options, so passing one is a usage error (exit 2) before anything runs | `cli/src/cli_args.rs` | F01, F03; U09, U10, U12, U13; review A1, A6, X4, 4906506342/48/51/53 |
| `QaspaConfig::from_env`: `SQL_URI`, then `DATABASE_URL` (Python precedence), no default; ordered contiguous `KASPAD_HOST_1..n` (`host:port`), at least one; `ADDRESS_PROFILE` must be `pq-devnet-1`; `EXPECTED_GENESIS_HASH` 64 hex (lowercased as in Python) and equal to the trusted profile genesis from local `pq_devnet_params()`; `ENABLE_UTXO_TABLE`/`ENABLE_ADDRESS_TX` false → refused (Python `require_projections`); `ENABLE_STEALTH_INDEXING` must be explicitly `false` (fail closed pending D3; absent means true in Python) | `indexer/src/settings.rs`, `kaspad/src/profile.rs` | F01, F03, F07; D3 |
| Startup DDL deleted: `create_schema`, `drop_schema` and the DDL executor `query/misc.rs` (100 lines) removed. Replaced by a read-only `require_schema(4..=4)`: `SELECT max(version_id) FROM goose_db_version WHERE is_applied`; undefined table → "run `api migrate` first"; any other read error (e.g. permission) → refused as unreadable, never as unmigrated; newer → refused. `migrations/schema/*.sql` stay reference-only | `database/src/client.rs` | F02, F58; U09; review A1, A2 |
| Web listener and runtime pruner are no longer spawned; the `ignore_checkpoint` branch and the info lines for removed modes are deleted | `indexer/src/main.rs` | U10, U12; review A6, X6, health/metrics findings |
| Credential-safe logging: `describe_url` (host:port/db only) for both connect lines; `QaspaConfig` has a redacting `Debug`; `CliArgs` (traced at startup) holds no URL; batch-scale/concurrency `panic!` → refusal | `database/src/client.rs`, `indexer/src/settings.rs`, `main.rs` | F01; review A5/X5 (new row) |
| `[profile.dev] panic = "abort"` removed (release keeps abort): with it, the binary startup tests made Cargo build every `cdylib` library twice and mix the copies (E0277 / panic-strategy errors) | nested `Cargo.toml` | build hygiene only |

Tests (each fails on the upstream behaviour named):

| Test | Fails on upstream because |
|---|---|
| `cli_args::tests::upstream_modes_outside_the_contract_are_refused_before_start` (17 flag sets → `UnknownArgument`) | all parsed upstream |
| `settings::tests::{the_installed_environment_selects_database_nodes_and_chain, the_config_debug_names_host_and_database_but_no_credentials, a_missing_or_unsupported_setting_is_refused_before_anything_starts}` | no env contract; mainnet/resolver defaults |
| `tests/startup.rs::a_refused_configuration_names_no_credential` (binary) | — (new contract) |
| PG `an_unmigrated_database_is_refused_without_creating_anything` (binary; table/row snapshot unchanged) | `create_schema` applied upstream `up.sql` |
| PG `test_schema_outside_the_known_range_is_refused` (Goose 3, and 4+5) | upstream read its own `vars.schema_version` and created/upgraded |
| PG `upstream_destructive_flags_never_reach_the_database` (`--initialize-db`, `--upgrade-db`, `--prune-db`, `--ignore-checkpoint p`, `--disable …` → exit 2, snapshot unchanged) | `-c` dropped and recreated the schema |
| PG `test_a_disabled_projection_is_refused_before_anything_is_written` (UTXO/address/stealth flags; no DB contact) | no such check |
| PG `the_log_names_host_and_database_but_never_the_password_of_any_role` (role `<db>_rw` with a password; also via `SQL_URI`; trace level; plus an unreadable `goose_db_version` refused as unreadable) | the regex masked only `postgres://postgres:` |

Results (host 1.98.1): `cargo build --workspace` 0 warnings in changed code; `cargo test --workspace -- --include-ignored` with the disposable DB: **10 passed, 0 failed** (cli 1, settings 3, startup 6). `cargo clippy --workspace --all-targets`: only pre-existing warnings in `kaspad/src/manager.rs` and `indexer/src/vars.rs`, both replaced in I1.2/I1.3. rustfmt applied to the changed files only (nested `.rustfmt.toml`).

LOC (nonblank, `git diff` vs `098f656c`, lockfile excluded): implementation **+173/−377** (cli_args 14/28, client 33/177, misc.rs 0/100, main 28/71, settings 71, profile 26, lib 1), tests **+288**, manifests +7/−4. Nested `Cargo.lock`: `regex` dropped from the database crate, `sqlx` added as an indexer dev-dependency (no new package).

### I1.2 Verified gRPC transport and admission

| Change | Where | F / review row |
|---|---|---|
| The wRPC/`Resolver` manager is replaced by the local typed `kaspa-grpc-client` (`GrpcClient::connect`: one MessageStream, served by the node from one connection, no internal reconnect). The deadpool `Manager` stays; its object is `Arc<VerifiedNode>` (derefs to `GrpcClient`, so the upstream `RpcApi` call sites in the fetchers are unchanged) with the endpoint and an epoch number. No `panic!`, no Resolver, no wRPC in the runtime (wRPC stays a dev-dependency of the I0 probe) | `kaspad/src/manager.rs`, `kaspad/Cargo.toml` | F08, F11, F13; U02; review 4906506390 |
| `classify` runs on the connection it admits, with only that connection's answers: `getServerInfo` → no PQ identity fields = `unknown_identity`; `verify_pq_identity(trusted chain, trusted genesis)` (also checks `pqPaymentVersion` = 1 and no legacy monetary capability) else `wrong_chain`; no UTXO index = `lagging`. Bound index: `getBlockDagInfo.network.to_prefixed()` = stored `network_name` else `wrong_chain`; expected genesis served with parents = `wrong_chain`; cursor block served = admitted; else sink DAA < cursor DAA = `lagging`; pruning point not served or no provable common history (genesis served parentless, or the pruning point is an indexed block) = `unknown_identity`; pruning point at/below the cursor = `lagging`, above = `history_unavailable`. Unbound index: admitted only if the node reports synced (it can defer, never prove; bootstrap proves). `is_synced` never admits a bound index. A transport error is `unavailable`, never an absent block. A DB read error is `index_unreadable`, never "unbound" | `kaspad/src/manager.rs` | F08, F09, F12; I0.4 (`is_synced` at a partial body set); I0.7 binding requirement |
| Admission per connection (`admit_first`): endpoints in `KASPAD_HOST_n` order from a start index; the first admitted wins; every rejected connection is **disconnected** before the next endpoint; the error keeps each endpoint's original reason under the most specific state (wrong_chain > unknown_identity > history_unavailable > lagging > unavailable). `create` re-runs the whole admission for every new connection (start, reconnect, failover); `recycle` drops a disconnected client and makes the next admission start at the following endpoint (Python `dae3f4a3`, untried endpoint first). Wrong-chain/unknown endpoints are logged once per state change | `kaspad/src/manager.rs` | F10, F11, F13, F14 |
| `bootstrap` (unbound index, F12) on one admitted connection: expected genesis served parentless, history start = pruning point (from-genesis only if it is the expected genesis), backfill target = the **sink's** DAA (`getBlockDagInfo.sink`), not virtual DAA. `main` runs it as one verified operation, retried whole on a new admitted connection after a transport failure (3 attempts, 0.3 s doubling; Python `_operation`); any other rejection refuses | `kaspad/src/manager.rs`, `indexer/src/main.rs` | F12 |
| Index anchor read (`vars::chain_identity`, `DbAnchors`): port of Python `_chain_identity`/`anchor`/`block_stored`; it landed here because admission needs it. `None` only for an empty unbound DB; observed data without metadata, incomplete/partial-without-expected-genesis/invalid metadata are refused; a read error is an error | `indexer/src/vars.rs` | F06, F07, F09; review 4906506348 (read side) |
| `main` waits for an admitted connection (stops on SIGTERM/SIGINT with "nothing was indexed"; a DB read error refuses), reads the bootstrap on an unbound index, then still stops before any write (I2) | `indexer/src/main.rs` | F14 (startup part) |

Tests:

| Test | Fails on upstream because |
|---|---|
| `manager::tests::test_correct_chain_complete_range_is_used` (also: an unsynced node serving the cursor is admitted) | upstream required `is_synced` and `NetworkId` equality only |
| `…::test_correct_chain_behind_cursor_is_lagging_not_a_new_start`, `…::test_correct_chain_insufficient_range_is_history_unavailable`, `…::test_same_chain_proof_through_an_indexed_pruning_point_and_fail_closed_without_it` | no cursor/history classification |
| `…::test_wrong_genesis_or_network_fails_closed` (chain id, genesis, contract version, stealth capability, missing identity, network name, genesis with parents, no UTXO index) | upstream `panic!`ed on a `NetworkId` mismatch and checked nothing else |
| `…::an_unbound_index_waits_for_a_synced_node_and_an_unreadable_index_is_not_unbound`, `…::a_transport_failure_is_unavailable_never_an_absent_block` | — |
| `…::every_rejected_connection_is_closed_and_keeps_its_original_error` (close counts, order from the start index, most specific state, both original errors) | upstream left the client connected after a post-connect rejection |
| `…::test_bootstrap_verifies_exact_genesis_and_uses_the_real_sink_daa_not_virtual_daa` (+ partial start, three wrong-genesis shapes, lost stream) | upstream started from the pruning point without any genesis proof |
| PG `tests/identity.rs`: `an_empty_index_is_unbound_and_a_bound_one_continues_from_its_cursor`, `test_unbound_observed_data_is_not_a_fresh_index`, `test_legacy_partial_index_without_expected_genesis_fails_closed` (4 shapes + incomplete), `a_metadata_read_error_is_an_error_never_an_unbound_index` (dropped `vars`), `the_anchor_carries_the_stored_daa_of_the_cursor` | upstream `load_*_checkpoint` mapped every error to "missing" and started from the pruning point |
| PG binary `without_a_verified_node_nothing_is_written_and_sigterm_stops_the_wait` (two unreachable endpoints, each original error in the log, SIGTERM → exit 0, snapshot unchanged) | upstream polled `get_block_dag_info` forever via the Resolver |

Results (host 1.98.1, disposable DB): `cargo test --workspace -- --include-ignored` **25 passed, 0 failed** (cli 1, settings 3, kaspad manager 9, identity 5, startup 7). `cargo clippy --workspace --all-targets`: the manager warning is gone; only the four upstream `vars.rs` checkpoint warnings remain (I1.3). **NOT RUN in I1.2 itself:** a live node. The live run is recorded under I1.3 below (it exercises the I1.2 admission). Still NOT RUN after I1.3: the `recycle` path after a connection lost *while pooled*, and more than one concurrent pooled connection.

LOC: implementation **+435/−57** (manager 286/53, vars 88, main 61/4), tests **+449/−6**, manifests +5/−3. No lockfile change.

### I1.3 Writer lock and fence, binding, startup cursor

| Change | Where | F / review row |
|---|---|---|
| `hold_writer_lock`: a **dedicated** `PgConnection` (never a pool connection) takes `pg_try_advisory_lock(WRITER_LOCK_ID)` and fails fast if any holder exists (Python or Rust: the ids are Python's `0x7161737061_00` / fence `0x7161737061_02`, so the pilot reset guard also still applies), records its `(pid, backend_start)`, then takes the write fence exclusively once (waits for a previous owner's in-flight fenced writes). `fence_write(tx)`: shared fence xact lock, then the owner check (`pg_locks` × `pg_stat_activity`, as Python `_OWNER_SQL`; backend start compared as integer microseconds) on the writing transaction; lost ownership or **no lock at all** refuses the commit (Python made it a no-op without a lock; this writer has no unfenced write) | `database/src/client.rs` | F04, F05; §4.3 |
| Startup order (Python `main`): config → schema range → writer lock → `chain_identity` (legacy/partial/unbound-observed refused) → `verify_expected_genesis` (stored binding vs `EXPECTED_GENESIS_HASH`; legacy full-history index may prove it from its genesis start) → only then node admission. A refused start writes nothing and contacts no node | `indexer/src/main.rs`, `indexer/src/vars.rs` | F06, F07 |
| Unbound: bootstrap on one verified connection, then `initialize_chain_identity` in **one fenced transaction**: `network_name`, `history_start_hash`, `history_from_genesis`, `expected_genesis_hash`, `backfill_target_daa` (sink DAA), `coverage_backfill=backfill_in_progress` with the aggregate `index_incomplete_reason` and `history_capabilities` (`set_coverage` under the aggregate row lock; capabilities JSON byte-identical to Python `json.dumps(…, sort_keys=True)`). Refuses if already bound. Afterwards the pool is closed and rebuilt, so every connection is admitted against the binding (Python: `initialize_all` after binding) | `indexer/src/vars.rs`, `main.rs` | F06, F12, F44, F45 |
| Bound index without a verified source: `coverage_acceptance = source_<state>` recorded through a fenced transaction while waiting (Python main/SourceFollower) | `main.rs` | F14, F44 |
| Upstream `load_block_checkpoint`/`load_vcp_checkpoint` deleted (any error became "missing" → pruning point). `start_processing` (still unreached) now takes the validated durable cursor for both raw and acceptance start; the pruning-point/virtual fallback is gone. Upstream `save_*_checkpoint` stay only because the unreached upstream processors reference them (I2/I3 replace them) | `vars.rs`, `main.rs` | B05, B09, U08; review 4906506348 |

Tests:

| Test | Fails on upstream because |
|---|---|
| `vars::tests::capabilities_are_written_byte_for_byte_like_the_python_writer` (3 literals produced by python3 from the #55 function) | no capabilities |
| PG `tests/writer.rs`: `test_a_second_indexer_process_is_refused` (also: a raw session holding the Python lock id excludes it; fence without lock refused), `test_a_stale_writer_never_commits_after_its_replacement_started` (old lock session terminated; old fenced write refused, nothing committed), `test_a_replacement_waits_for_a_write_already_past_its_ownership_check` (replacement still blocked after 500 ms, proceeds after the commit), `test_overlapping_writers_never_share_the_lock_connection` | upstream had no writer exclusion or fence |
| PG `test_new_identity_is_bound_once_and_retains_cursor` (exact 8 vars rows; second bind refused; later cursor kept; genesis-backed start ≠ expected refused, nothing written), `a_binding_commit_without_writer_ownership_writes_nothing`, `test_partial_index_persists_expected_genesis_and_rejects_a_changed_configuration`, `test_legacy_genesis_index_can_prove_expected_genesis_from_its_immutable_start`, `coverage_keeps_every_view_gap_in_the_aggregate` | upstream wrote `block_checkpoint`/`vcp_checkpoint` only |
| PG binary `test_a_refused_start_mutates_nothing_before_the_binding_is_checked` (3 metadata shapes; no node contact; snapshot unchanged), `a_second_writer_process_is_refused_while_the_lock_is_held`, `a_bound_index_without_a_verified_source_records_the_source_gap` | — |

**Live run (I1.2 + I1.3), macOS arm64, 14 December.** `kaspad` from `target/release` (built in I0.4 at `4c9fdea8`) with the pilot args (`--pq-devnet --utxoindex --enable-unsynced-mining`, loopback scratch ports 36710/36711) plus a plain `--devnet` node (36720) as endpoint 1; `miner-agent` with real PoW for ~25 s (25 blocks); disposable DB migrated to Goose 4. Indexer debug binary of the I1.3 tree, `KASPAD_HOST_1=127.0.0.1:36720`, `KASPAD_HOST_2=127.0.0.1:36710`:
- Run 1 (empty DB): `Refusing kaspad 127.0.0.1:36720: unknown_identity: the node reports no PQ chain identity` (connection closed), `Using kaspad 127.0.0.1:36710 (epoch 1): pq-devnet-1 identity verified on this connection`, `Bound the index to kaspa-devnet from 1975a834…6cf8 (from genesis: true, backfill target DAA 45)`, re-admission against the binding, then the I2 stop (exit 1). `vars` held exactly the 8 binding rows above, capabilities in Python's format.
- Run 2 (bound): admission against the stored cursor (genesis served) and the same stop; nothing further written.
- Run 3 (PQ node stopped, then restarted 7 s later): `coverage_acceptance=source_unknown_identity`, `index_incomplete_reason=source_unknown_identity,backfill_in_progress` written while waiting; after the restart a fresh connection was admitted. The acceptance gap stays until acceptance applies a prefix (I3), as in Python.
All node, miner and DB artefacts were removed afterwards.

Results (host 1.98.1, disposable DB): `cargo test --workspace -- --include-ignored` **38 passed, 0 failed** (cli 1, indexer lib 4, kaspad 9, identity 5, startup 10, writer 9). Plain `cargo test --workspace` (no DB) runs the 14 non-DB tests; the 24 DB tests show as ignored there and are not counted. Clippy: only the two upstream `save_*_checkpoint` `Result<_, ()>` warnings remain (unreached; I2/I3). rustfmt on changed files only. No lockfile change.

LOC: implementation **+252/−64** (client 69/3, vars 112/14, main 71/47), tests **+283/−2**.

### I1 totals and open items

| Increment | Commit | Implementation (nonblank +/−) | Tests (+/−) |
|---|---|---:|---:|
| I1.1 | `0945124d` | +173 / −377 | +288 / 0 |
| I1.2 | `42f8526e` | +435 / −57 | +449 / −6 |
| I1.3 | this commit | +252 / −64 | +283 / −2 |
| **I1** | | **+860 / −498** | **+1,020 / −8** |

The implementation adds are 860 lines against the 500–850 re-estimate (I0.6), 1 % over its top; deletions (DDL, wRPC manager, loaders) are separate. Tests are counted apart, as I0.6 does for I6.

**NOT RUN / not claimed:** Linux x86_64 or the pinned 1.96.0 toolchain (host 1.98.1 only); any raw, acceptance or mapper write (the binary stops before them until I2/I3); `recycle` after a loss while pooled and concurrent pooled connections; `ConsensusInTransitionalIbdState`; the Python and Rust writers running against one DB at the same time as processes (only the lock id is shared and tested with a raw session); old/new mixed-version reset via `pilot.sh`; the F/test baseline refresh against the merged #55 (owner: before I2).

**Open for the owner:** (1) `ADDRESS_PROFILE` is now required by the Rust writer, but `run.sh`/`integrated.sh` do not pass it to the indexer and `release.py` CONFIG_INPUTS lists it for `api` only (I5 change, or accept a default). (2) `ENABLE_STEALTH_INDEXING` must be explicitly `false`; absent means true in Python, so an env without it is refused (D3 still open). (3) A non-PQ node is classified `unknown_identity` (no PQ identity fields) rather than `wrong_chain`; both are refused. (4) Fencing without a lock refuses, where Python was a no-op.

## I2 implementation receipt (slices I2.1–I2.4)

**Owner decisions, 14 December 2026.**
- I2 starts now, without waiting for #55 to merge (same override as I1; D1 timing). The final refresh against the squash-merged #55 still happens later.
- The I1 open questions are resolved:
  1. `ADDRESS_PROFILE` stays required by the Rust writer, and a missing value is refused. Passing it from `run.sh`/`integrated.sh`/`release.py` is I5 work.
  2. `ENABLE_STEALTH_INDEXING` must be explicitly `false`, and a missing value is refused. D3 is still open.
  3. A non-PQ node labelled `unknown_identity` is accepted.
  4. A write without the writer lock is refused. This is stricter than Python, and the owner confirmed it.
  5. The I1 implementation size of 860 LOC (about 1 % over the envelope) is accepted.

**Baseline refresh for the parts I2 touches.** This was reconciled against the then-current #55 head `origin/mvp/services-recovery` = `140ec102a1bb0ccbc9e3abc608b2a277d0db8864`. I1 had read #55 at `04b6ae33`, which is an ancestor of `140ec102`. The comparison used `git diff 04b6ae33 140ec102 -- services/indexer services/api/db`: 11 files, +436/−18. No migration changed: `services/api/db` has no diff, so Goose stays at 001–004 and the writer range is `4..=4`.

| #55 change since `04b6ae33` | Python files | Disposition in I2 |
|---|---|---|
| `930ada68`/`4f9e9bc8`: a header-only getBlocks block is never archived as a full observation. It adds the vars key `raw_body_unavailable_block` and the coverage reason `raw_body_unavailable` | `BlocksProcessor.py` (`_body_unavailable`, `_body_stored`, `_partial_history_anchor`, `_report_raw_gap`, gap clear in `commit_all`), `helper/KeyValueStore.py` (`RAW_GAP_KEY`, `lock_coverage`), `VirtualChainProcessor.py` (reads the key under the coverage lock) | Raw side **ported**: the walk in I2.2, the report and clear in I2.3/I2.4. The acceptance-side read, which keeps `coverage_acceptance` at `raw_body_unavailable` while the key is set, is **I3** |
| `7960cb98`/`08990de5`: a getBlocks error response fails over to another verified endpoint; if every endpoint rejects it, the source is lost | `kaspad/KaspadMultiClient.py` (`FAILOVER_ON_ERROR`, `ErrorResponse`) | **Ported** in I2.2 (`with_failover`, `KaspadManager::retire`) |
| `00fba229`/`de488652`: SIGTERM stores the queued cluster, then makes at most one bounded acceptance attempt | `SourceFollower.py` (`shutdown`), `main.py` | Raw part **ported** in I2.4: the staged cluster is stored, also while a request is in flight. The bounded acceptance attempt is **I3/I4.2** |
| #99/#97 merges (`0dff0286`, `1503c9f3`, `614d348e`) | `tests/test_live_api.py` only (landing-DAG readiness, live activity) | Black-box live tests with no writer change. Reused in I6 |

New Python tests at `140ec102` that map to I2:
- `test_raw_source_error.py`: 4 header-only tests.
- `test_recovery_db.py`: 2 header-only tests.
- `test_chain_identity.py`: 3 getBlocks failover tests.
- `test_shutdown.py`: 3 tests. Their raw part is covered here; the rest is I3/I4.

The test ledger count (152 at I0) is historical. #55 is still open, so this refresh is not the final merged baseline.

**What I2 does not do.**
- No acceptance. No chain flags, spend, UTXO, address or stealth projection, and no `vspc_last_start_hash` write: that is I3.
- No mapper pass: that is I4.
- No Goose migration, schema, Go, Socket.IO or root `Cargo.toml`/`Cargo.lock` change. The nested `Cargo.lock` gains only `clap`/`hex` as dev-dependencies of `mapping`.
- The binary now runs raw ingestion from the durable cursor instead of stopping before it. With no acceptance, nothing it writes clears a coverage gap: `backfill_in_progress` and the source gaps stay, so readiness stays honest.

**Test environment.**
- Host: macOS arm64, `rustc 1.98.1` (Homebrew). The pinned 1.96.0 is not applied on the host.
- Database: a disposable `postgres:15-alpine` container on loopback `127.0.0.1:55432`, removed afterwards.
- DB-backed tests are `#[ignore]` without `QASPA_TEST_DATABASE_URL` and were run with `-- --include-ignored`.
- **Old-behaviour evidence.** The upstream raw code writes the upstream layout and cannot run against the Goose schema, so no new test was executed against the literal upstream code. Instead:
  - **Mutation runs** re-introduced the old or wrong behaviour into the new code. Each named test failed, and the files were restored byte for byte afterwards.
  - The other tests are marked **by construction**: they assert values that the upstream source provably produced differently. The upstream line is cited in each test comment.

### I2.1 Field mapping and SQL bindings (`adf88b05`)

| Change | Where | F / review row |
|---|---|---|
| Qaspa row models replace upstream's BYTEA/composite-array models: `Block`, `BlockParent` (+`parent_level`), `Transaction` with its `TransactionInput`/`TransactionOutput` rows, and `TransactionBlock` (appearance). The `types/{blue_work,nonce,payload}` wrappers are deleted | `database/src/models/*` | F19–F24, F27; storage A (I0.5) |
| `map_block`: lowercase-hex hashes, `blue_work` as the node's gRPC `{:x}`, the exact u64 nonce bound as `NUMERIC(20,0)`, verbose difficulty and selected parent, and checked conversions. Missing verbose data is an error, where upstream used `expect`. `map_block_parents`: every level with `parent_level`; a parent repeated on a higher level keeps its first level (upstream kept level 0 only) | `mapping/src/blocks.rs` | F19, F20, B14 |
| `map_transaction`: verbose `hash`, verbose `compute_mass` (zero is stored; upstream stored NULL), full 40-hex subnetwork (upstream compressed it, NULL for native), payload bytes (`b""` known empty), and `version`/`lock_time`/`gas` = 0 as Python writes them. Outputs: checked amount, script bytes, `script_version`, `script_type` (Python `normalize_script_type`, label for label), and the canonical address **with** prefix, or none when the node sends no output verbose data (no unwrap). Inputs: INT indexes, signature script, `sig_op_count`, `sequence` (BIGINT, checked) | `mapping/src/transactions.rs`, `lib.rs` (`MappingError`, `checked`) | F21–F27, B15; review 4906506357 |
| The raw mapper takes no field exclusions (`--exclude-fields`/`--disable` are refused since I1.1) | `mapping/src/mapper.rs` | F03 |
| SQL bindings on the caller's transaction, chunked below 65,535 binds:<br>• `insert_blocks`: `ON CONFLICT (hash) DO UPDATE` of the observed columns only. It never deletes, which would cascade to appearances and parents, and keeps `is_chain_block` and the miner columns.<br>• `insert_block_parents` (`DO NOTHING`).<br>• `select_transaction_payloads`.<br>• `fill_transaction_payload` (`WHERE payload IS NULL`).<br>• `insert_new_transactions` with outputs and inputs, in the given order (BIGSERIAL ids).<br>• `insert_transaction_blocks` (`DO NOTHING`) | `database/src/query/insert.rs`, `lib.rs`/`query/mod.rs` visibility | F17, F21, F24/F41, F-payload |
| Removed: upstream block worker, transaction worker (with its VCP wait), the composite `insert_txs`, and the pool-level block/parent/transaction inserts. V2 acceptance no longer writes transaction rows (F-payload: raw bytes only from getBlocks) | `process_blocks.rs`, `process_transactions.rs`, `accept_transactions.rs`, `client.rs`, `main.rs` (unreached `start_processing`) | B03, B08, U13; review 4906506342/53 |

| Test | Old behaviour |
|---|---|
| `mapping::tests::test_block_fields_match_the_python_row` | By construction: upstream stored the nonce as 8 BYTEA bytes and `blue_work` as BYTEA |
| `…::test_parents_of_every_level_keep_their_first_level` | By construction: upstream `parents_by_level[0]` only |
| `…::test_compact_pq_output_keeps_script_bytes_version_and_class` (Core corpus key 0 address and script) | By construction: `payload_to_string()` dropped `qaspa-dev1`, and no script version was stored |
| `…::test_coinbase_subnetwork_matches_node_encoding` | By construction: upstream `compress_subnetwork_id` → `01`, native → NULL |
| `…::test_transaction_fields_and_payload_observation` | By construction: upstream mapped mass 0 and empty payload to NULL |
| `…::an_output_without_an_address_is_non_standard_without_an_address` | By construction: upstream `unwrap()` on output verbose data panicked |
| `…::test_script_type_mapping` | Port of Python `normalize_script_type` |
| `…::test_exact_integers_are_checked_never_wrapped_and_missing_data_is_refused` | By construction: upstream `as i64`/`as i16` wrapped; `expect` panicked |
| PG `tests/raw.rs::numeric_and_optional_fields_roundtrip_exactly`: `nonce::text` = u64 max − 7, blue work, difficulty, parent levels, payload bytes / `b""` / NULL, `script_type::text`, address, id order = given order, a 3,739-byte signature script. A re-observed block keeps `is_chain_block` and `miner_address`. Appearances are not duplicated | Mutation M4 below (delete-then-insert) fails it |

LOC (nonblank, `git diff`, lockfile excluded): implementation **+373/−948**, tests **+406**, manifests +4.

### I2.2 Raw getBlocks walk and one staged work item (`22e8353e`)

| Change | Where | F / review row |
|---|---|---|
| `RawWalk`/`walk_page`, a port of Python `blockiter`:<br>• One page is one call on one verified connection.<br>• The page must name exactly the blocks it serves, each with verbose data. Otherwise it is a lost source ("invalid getBlocks response"), never stored.<br>• Blocks are handed out in stable blue-work order, ancestors first (`_topological`).<br>• The continuation is the last hash in the **node's** order.<br>• The previous page's last block is skipped.<br>• A block served without its body (`isHeaderOnly`, or no transactions) stops the page before it, with no `low_hash` advance. Exceptions: its body is already stored or staged (skip it), or it is the start of a partial history (stage its header).<br>• An empty or single-hash page is an idle poll.<br>• The tip check uses `tipHashes[0]` | `indexer/src/blocks/fetch_blocks.rs` | F15, F16, B02; #55 930ada68 |
| `with_failover`: 3 attempts with 0.3 s doubling, as Python `_operation`. A transport failure retries on a newly admitted connection. An error response (`is_connected()` after the error) retires that endpoint (`KaspadManager::retire`: the next admission starts at the following endpoint) and tries another. If every attempt was rejected, the lost source carries the last node error. With no admitted endpoint it fails at once with its state. `PoolSource` is the production `RawSource` on the I1.2 pool | `fetch_blocks.rs`, `kaspad/src/manager.rs` | F10, F11, F13; #55 7960cb98 |
| `RawCluster::add_block`: one work item, a block with its transactions (Python `__add_block_to_queue` + `__add_tx_to_queue`):<br>• A block staged again replaces its earlier staging.<br>• The first observation of a transaction is kept, and every appearance is kept.<br>• A payload that contradicts the staged one, or an unmappable block, is refused with the cluster unchanged | `indexer/src/blocks/process_blocks.rs` | F17, F21, F-payload |
| Removed: upstream block cache, the blocks/transactions `ArrayQueue`s, the sync-lag probe, the checkpoint thread (`process_checkpoints`) and the `block_checkpoint` writer | `fetch_blocks.rs`, `checkpoint.rs`, `vars.rs`, `main.rs` | B04, B08; review X1/X2, X3 |

The fetcher and the raw unit are now one task. Fetch and DB write do not overlap, which is also how Python works. The count bound is the cluster size (3,600 before sync, 5 after). Upstream's concurrent fetch/insert pipelining is dropped; its throughput effect is G6.

| Test (`tests/walk.rs`, no DB) | Old behaviour |
|---|---|
| `test_error_response_raises_a_source_error_instead_of_idling`, `test_successful_empty_response_is_still_an_idle_poll` (Python ports) | By construction: upstream logged the error, slept 5 s and retried the same `low_hash` forever |
| `test_header_only_block_stops_the_walk_until_its_body_is_served`, `test_empty_body_without_the_header_only_flag_is_not_a_full_observation`, `test_partial_anchor_and_already_stored_bodies_do_not_stop_the_walk`, `test_header_only_start_of_a_genesis_history_is_a_gap` (Python ports) | **Mutation M-I2.2a**: `body_unavailable` → `false`, as upstream had no check. The 4 tests fail |
| `test_anticone_order_and_rpc_continuation_are_kept_apart` | **Mutation M-I2.2b**: continuation = last sorted block. Fails |
| `an_inconsistent_page_is_a_lost_source_never_stored` (swapped hashes, missing verbose data, short hash list) | By construction: upstream did not check; it would `unwrap` verbose data later |
| `test_a_getblocks_error_response_moves_to_another_verified_endpoint`, `test_getblocks_rejected_by_every_endpoint_fails_closed_with_the_node_error` (Python ports) | By construction. `KaspadManager::retire` (1 line) is by construction too: no unit test, since a `VerifiedNode` needs a live gRPC connection |
| `test_duplicate_appearance_is_staged_once_per_block_and_keeps_every_block` | By construction: the upstream moka tx cache dropped the later block relation |
| `test_conflicting_payload_in_the_queue_is_refused_and_stages_nothing` | **Mutation M-I2.2c**: queued check removed. Fails |

LOC: implementation **+315/−301**, tests **+200**.

### I2.3 One fenced raw unit (`552c3795`)

`RawCluster::commit` is Python `commit_all`. In one transaction:
1. Blocks.
2. Parents.
3. Stored payloads of the cluster's transactions: a stored NULL is filled; contradicting bytes return `conflicting payload for stored transaction …` and roll back the whole cluster.
4. New transactions with all their outputs and inputs (a stored transaction keeps its rows and acceptance state).
5. Every appearance.
6. `raw_last_block_hash`, plus `raw_body_unavailable_block` cleared if that block is in the cluster.
7. Then `fence_write`, then commit.

`Ok` is returned only after the commit; the caller clears the cluster then. Nothing monetary is written (F18). `StoredBodies` (staged or stored appearance) implements the walk's `_body_stored`. The new vars helpers are `get`/`set` (pub) and `RAW_GAP_KEY`/`RAW_GAP_REASON`. F04, F05, F17, F18, F21, F-payload; B03, Tβ02.

| Test (`tests/raw.rs`, PG) | Old behaviour |
|---|---|
| `test_observed_transaction_has_no_monetary_effect` | By construction. The exact counts: 6 unaccepted transactions, 6 unspent outputs, 0 chain flags, 0 rows in `utxos`/`address_tx`/`stealth_outputs`/`tx_id_address_mapping`, no cursor |
| `test_duplicate_delta_and_duplicate_appearance` (pay in B2 and in B3 of a later cluster: one row, one output, one input, two appearances; the same response again leaves every row byte-identical) | **M4** (blocks deleted and re-inserted on re-observation) fails it |
| `test_crash_while_reobserving_accepted_blocks_keeps_their_rows` (acceptance state written as acceptance will write it; replay in other cluster boundaries leaves every row of every table identical; only raw progress moves) | **M4** fails it |
| `test_crash_before_raw_commit`: the writer session is terminated before the commit, so the fence refuses and nothing is visible. The replacement writer stores the same cluster once. A failure in the middle of the unit (a stored payload conflict) leaves nothing of the cluster, including a new block | **M1** (no fence) and **M3** (no stored-conflict refusal) fail it |
| `test_payload_bytes_preserve_history_and_fill_only_missing_rows_on_reobservation`: coinbase payload bytes, known empty `b""`, a stored NULL filled, a never-accepted observed transaction with bytes, and contradicting bytes refused against the stored row with every row unchanged | **M2** (no NULL fill) and **M3** fail it |
| `a_stored_gap_body_clears_the_raw_gap_and_raw_progress_never_moves_the_cursor` (also `StoredBodies`) | By construction |

LOC: implementation **+97/−4**, tests **+215/−2**.

### I2.4 Flush bounds, shutdown, source loss, raw gap, `main` wiring (`1d2d1b2b`)

| Change | Where | F / review row |
|---|---|---|
| `run_raw` (Python `loop`):<br>• Stage every walked block.<br>• Store a full cluster (3,600, or 5 once synced), a partial cluster at an idle or gap poll, or once the oldest staged block waited 10 s.<br>• Pauses: idle poll 2 s, synced wait 4 s.<br>• The flush bound is therefore 10 + 2 + 4 s plus RPC time, with no wait for acceptance or a later block.<br>• A gap is reported once per block (`report_raw_gap`: `raw_body_unavailable_block` + `coverage_acceptance = raw_body_unavailable` in one fenced transaction) | `fetch_blocks.rs` (`RawTiming`), `vars.rs` | F16, B08, Tβ01; #55 930ada68 |
| Stop: SIGTERM/SIGINT store the staged cluster and return, also while a page request is in flight (the request is dropped). `SignalHandler::pause` subscribes before checking the flag (X6 guard); `request_shutdown` is for tests | `fetch_blocks.rs`, `signal/src/signal_handler.rs` | F51; #55 00fba229 (raw part) |
| Source loss:<br>• `run_raw` drops the staged cluster.<br>• `follow_raw` (Python `SourceFollower.run`/`reconnect`) records `coverage_acceptance = source_<state>`, pauses 1 s, re-checks the expected genesis, waits for a newly admitted endpoint (I1 `verified_node`), and resumes from `raw_start`.<br>• `raw_start` is the durable acceptance cursor (or bound history start), never `raw_last_block_hash`, plus the partial-history anchor. A refused observation or a failed write is fatal and exits nonzero | `main.rs`, `vars.rs` | F14, F17, B02/B05, §4.5 |
| `main` runs `follow_raw` instead of the I1 stop. The unreached upstream `start_processing` remains only for the I3 acceptance adaptation | `main.rs` | — |

| Test (`tests/raw_loop.rs`, PG + scripted source) | Mutation |
|---|---|
| `test_idle_tail_is_stored_without_later_blocks`: 3 blocks, then a quiet tip; stored, with no acceptance involved | **M-I2.4b** (no idle flush) fails it, plus 2 others |
| `test_final_payment_is_applied_within_the_flush_bound` (raw part): endless traffic, never idle, never a full cluster; stored by age in < 2 s with a 300 ms bound | **M-I2.4a** (no age flush) fails it |
| `a_full_cluster_is_stored_without_an_idle_poll` (synced, clusters of 2, next request hangs) | By construction |
| `test_shutdown_stores_the_staged_cluster_while_a_request_is_in_flight` | **M-I2.4c** (no flush on stop) fails it |
| `test_source_loss_drops_staged_work_and_resumes_from_the_durable_cursor` (also: `raw_start` ignores raw progress, follows `vspc_last_start_hash`, names the partial anchor) | **M-I2.4d** (store staged work of a lost source) fails it |
| `test_header_only_body_is_not_archived_and_is_recovered_with_its_exact_appearances` (prefix stored; `low_hash` stays; key, coverage and aggregate set; body served later: block and both appearances stored, key cleared) | **M-I2.4e** (no gap report) fails it |

LOC: implementation **+176/−4**, tests **+248**.

**Live run (I2), macOS arm64, 14 December.**
- **Fixture.** `kaspad` from `target/release` (built in I0.4 at `4c9fdea8`; identical to the branch outside `services/` and `docs/`), started fresh with `--pq-devnet --utxoindex --enable-unsynced-mining --disable-upnp --nodnsseed`, loopback scratch ports 36810/36811. `miner-agent` with real PoW, `--target-bps 1`, paying the Core corpus key 0 address. A disposable DB migrated to Goose 4. The indexer was the debug binary of the I2.4 tree, `KASPAD_HOST_1=127.0.0.1:36810`.
- **Run 1 (empty DB).** The index was bound from genesis, the walk was synced at once, and clusters of 5 were stored.
- **Source loss.** After about 45 s the node was stopped:
  - `Lost the verified kaspad source (unavailable: … transport error); reconnecting from the durable cursor`.
  - `coverage_acceptance=source_unavailable`, `index_incomplete_reason=source_unavailable,backfill_in_progress`.
  - The node was restarted 8 s later. Epoch 2 was admitted, the walk replayed from the durable cursor (genesis; no acceptance yet) with `0 new transactions, 0 new appearances` for every re-fetched cluster, then continued.
- **Idle tail.** After the miner stopped, a partial cluster of 4 blocks was stored at the idle poll.
- **SIGTERM.** `Shutdown complete: the staged blocks are stored.`
- **Independent oracle.** A throwaway example (not committed; deleted afterwards) walked getBlocks from genesis with its own loop until the page holding the sink, and asserted that the sink stayed stable. It printed the expected rows with its own formatting, not the mapper's:
  - every header field, blue work `{:x}`, nonce decimal, difficulty, selected parent;
  - parents with their first level;
  - every appearance;
  - transactions: hash, subnetwork, payload hex, compute mass, block time;
  - outputs: amount, script hex, version, class, address;
  - inputs.

  The matching SQL dump had 442 sorted rows on each side: 89 blocks, 88 parent links, 89 appearances, 89 transactions, 87 outputs. `diff` was **identical**. Also: 0 NULL payloads, 89 non-empty coinbase payloads, and 0 accepted / spent / chain-flag / `utxos` / `address_tx` / mapping rows.
- **Run 2 (bound DB, node up, miner stopped).** Re-observed all 89 blocks (`re-fetched`, 0 new rows). The full row dump of blocks, transactions, outputs, inputs, appearances, parents and vars (excluding `raw_last_block_hash` and `created_at`) is **byte-identical** before and after. SIGTERM gave a clean stop.
- **Cleanup.** Node, miner, indexer, scratch appdir and DB were removed afterwards; no listener was left on 36810/36811.

**Results (host 1.98.1, disposable DB).**
- `cargo test --workspace -- --include-ignored`: **71 passed, 0 failed**. That is 38 from I1 plus 33 new: mapping 8, walk 12, raw 7, raw_loop 6.
- Plain `cargo test --workspace` (no DB): 35 passed, 36 ignored. The ignored ones are not counted.
- `cargo clippy --workspace --all-targets`: one remaining warning, the upstream `save_vcp_checkpoint` `Result<_, ()>`, which is unreached and is I3.
- rustfmt was applied to changed files only. Crate roots with unchanged children were not run.
- Root `Cargo.toml`/`Cargo.lock` are unchanged.

### I2 totals

| Increment | Commit | Implementation (nonblank +/−) | Tests (+/−) |
|---|---|---:|---:|
| I2.1 | `adf88b05` | +373 / −948 | +406 / 0 |
| I2.2 | `22e8353e` | +315 / −301 | +200 / 0 |
| I2.3 | `552c3795` | +97 / −4 | +215 / −2 |
| I2.4 | `1d2d1b2b` | +176 / −4 | +248 / 0 |
| **I2** (`git diff 3462aa89 1d2d1b2b`) | | **+937 / −1,233** | **+1,067 / 0** |

The implementation adds are inside the plan envelope (800–1,600) and the I0.6 re-estimate (900–1,400). Manifests: +4 (mapping dev-dependencies). Lockfile and docs are not counted.

**NOT RUN / not claimed:**
- A live ordinary PQ spend through the Rust raw path (3,739-byte signature script, chained spends). The live run had coinbase transactions only. The Linux x86_64 `pq_pay` signer was not rebuilt. Spends are covered only by the synthetic PG tests.
- A live header-only block. It needs a header-only or pruned body state; only the scripted walk and PG tests cover it.
- A live getBlocks error response with failover across two endpoints. Only the policy tests cover it; `retire` is by construction.
- Linux x86_64 and the pinned 1.96.0 toolchain.
- A V2 corroboration that disagrees with a stored payload: that is I3.
- The acceptance side of `raw_body_unavailable` and the bounded final acceptance on SIGTERM: that is I3/I4.2.
- Python and Rust writers on separate DBs over the same chain (G3/I6). The oracle above compares the Rust DB with the node only.
- PQ witness byte bounds and any throughput figure (G6).
- `ConsensusInTransitionalIbdState`.
- Stealth rows F28–F30: `ENABLE_STEALTH_INDEXING=true` is refused, so they are not ported (D3 open).
- The final F/test refresh against the squash-merged #55.

**Deviations from Python, recorded:**
1. A page whose hashes and bodies disagree, or a block without verbose data, is a lost source (retry on another endpoint). Python would raise a `KeyError` and crash.
2. Once the tip is seen on a page, the synced cluster size applies to that whole page. Python switches mid-page. Only commit boundaries differ.
3. Reconnect pauses 1 s and then polls admission every 5 s. Python doubles from 1 s to 30 s.
4. A mapping refusal, a payload contradiction or a failed write is fatal and exits nonzero, as Python crashed. The launcher restarts the process, and it replays from the durable cursor.

**Open for the owner:**
1. `transactions.version`/`lock_time`/`gas` are written as 0, Python's model default, not the transaction's real values, for G3 parity. Should both writers keep that, or should both store the real values later (outside I2)?
2. The typed gRPC client cannot represent an absent payload, since proto3 `""` decodes to an empty vector. The Rust raw path therefore always records a known payload, and NULL arises only from rows written earlier. Is that acceptable as the F-payload reading?
3. A persistent payload contradiction or an unmappable node observation crash-loops the writer, like Python, instead of being recorded as a coverage gap. Keep that?
4. The raw path is now one task, with fetch and insert sequential as in Python. Upstream's overlap is dropped until G6 measures whether it matters.
5. Until I3, every restart re-walks raw from the history start, because no acceptance cursor moves. This is expected, but on a long chain it is a full re-observation.

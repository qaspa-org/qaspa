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
| `block_parents` | `(block_hash, parent_hash, parent_level)`, all levels, PK `(block_hash,parent_hash)`, FK→blocks | `block_parent`, level 0 only, no level column, no FK | Map level 0 only, as upstream, with `parent_level` 0 (F20; until 27 December 2026 every level was mapped) |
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

## I3 implementation receipt (slices I3.1–I3.3)

**Owner decisions, 14 December 2026.**
- I3 starts now, without waiting for #55 to merge (same D1 override as I1/I2). The final refresh against the squash-merged #55 still happens later.
- The I2 open questions are resolved:
  1. `transactions.version`/`lock_time`/`gas` stay 0, as Python writes them, for G3 parity. If that ever changes, both writers change together.
  2. The Rust raw path records the payload as known (gRPC gives `""` for empty); NULL comes only from older rows. This matches Python `_transaction_payload`. Confirmed.
  3. A persistent payload contradiction or an unstorable observation stays a fail-loud crash-loop, not a coverage gap, as in Python.
  4. Fetch and insert stay sequential until G6 measurements say otherwise.
  5. Re-walking raw history on every restart until I3 was expected. Since I3, a restart resumes from the applied acceptance cursor (live run below).

**Baseline refresh for the parts I3 touches.** Reconciled against #55 `origin/mvp/services-recovery` = `befb5a13a5ef166a5ac57640d16061e25e8ee9df` (fetched 14 December). I2 had reconciled at `140ec102`. `140ec102..befb5a13` is one commit (`befb5a13`, docs: Genesis placeholder and reset wording, 4 files). `git diff 140ec102 befb5a13 -- services/indexer services/api/db` is empty, so Goose stays at 001–004 and the writer range stays `4..=4`. The I3 rows were ported from these files at `befb5a13`:

| #55 behaviour | Python source | Disposition in I3 |
|---|---|---|
| Acceptance apply: advisory lock `0x7161737061_01`, READ COMMITTED check, stale/future start rejected, error/incomplete answers, stored prefix, trailing lag vs interior gap, removal-only gap, undo, accept, UTXO, spend, address history, stealth flags, chain flags, cursor, backfill target | `VirtualChainProcessor.apply_virtual_chain_response`, `_unaccept`, `_create_utxos`, `_spend_inputs_of`, `_add_address_history` | **Ported** (I3.2) |
| `raw_body_unavailable` acceptance side: read `raw_body_unavailable_block` under `lock_coverage`, report `raw_body_unavailable` (`930ada68`) | `VirtualChainProcessor`, `helper/KeyValueStore.lock_coverage` | **Ported** (I3.2). `lock_coverage` is split out of `set_coverage` in `vars.rs` |
| `durable_cursor` re-read per pass; coalesced wake-up after every raw commit and idle poll | `VirtualChainProcessor.yield_to_database`/`on_blocks_committed`/`_drain`, `BlocksProcessor.loop`/`commit_all` | **Ported** (I3.3) |
| SIGTERM: store the queued cluster, cancel the running pass, one acceptance attempt within `SHUTDOWN_ACCEPTANCE_SECONDS = 60` (`00fba229`, `de488652`) | `SourceFollower.shutdown`, `main.py` | **Ported** (I3.3). The raw part was I2.4 |
| Acceptance request failure → `coverage_acceptance = source_<status>` | `VirtualChainProcessor.yield_to_database` | **Ported** (I3.3) |

**What I3 does not do.**
- No address mapper (`tx_id_address_mapping`, counters, overflow): that is I4.
- No `history_capabilities` changes beyond what `set_coverage` already writes. No stealth row ingestion (`ENABLE_STEALTH_INDEXING=true` is still refused, D3). Only the acceptance-side `stealth_outputs.is_accepted`/`is_spent` flag updates are ported.
- No Goose migration, schema, Go, Socket.IO, root `Cargo.toml`/`Cargo.lock` or nested `Cargo.lock` change.
- The upstream-shaped database methods that only the removed code called are still compiled, unreachable, and query tables the Goose schema does not have: `insert_transaction_acceptances`, `delete_transaction_acceptances`, `insert_address_transactions`, `insert_script_transactions`, `upsert_var` and the prune queries in `database/src/client.rs` and `query/*`. Left for I4/I5 cleanup.

**Test environment.**
- Host: macOS arm64, `rustc 1.98.1` (Homebrew). The pinned 1.96.0 is not applied on the host.
- Database: a disposable `postgres:15-alpine` container on loopback `127.0.0.1:55433`, removed afterwards.
- DB-backed tests are `#[ignore]` without `QASPA_TEST_DATABASE_URL` and were run with `-- --include-ignored`.
- **Old-behaviour evidence.** Upstream's VCP code writes upstream tables and cannot run against the Goose schema. As in I2, **mutation runs** re-introduced the old or wrong behaviour into the new code: each named test failed, and the file was restored afterwards. Tests without a mutation are marked **by construction**.
- During the I3.3 mutations, a restore with an older mtime once left a mutated build cached. The mutation helper now touches the restored file. Every source file was touched and the whole suite re-run before the commit (107/107).

### I3.1 Selected-chain request (`a2a74914`)

| Change | Where | F / review row |
|---|---|---|
| Upstream's poller is replaced. It advanced `start_hash` when it sent a response, skipped removal-only answers, used a dynamic tip distance and waited for the block processor. Now there is one `get_virtual_chain_from_block_v2(start, Full, None)` per request on one verified pool connection, through `with_failover`. A transport failure retries on a newly admitted connection. An **error answer** from a still-connected node is returned as `Err(answer)`: never an empty delta and no failover (Python: no `FAILOVER_ON_ERROR` for this request) | `virtual_chain/fetch_virtual_chain.rs` (`ChainSource`, `PoolSource`) | F31, F32, F46, B10; I0.4 (b), (d) |
| `ChainDelta::from_v2`: removed/added hashes, accepting blocks with their accepted transaction IDs and V2 payloads, in node order. A chain block without a header hash or a transaction without an ID sets `malformed`. Upstream `unwrap()`ed both | `fetch_virtual_chain.rs` | F32 |
| **A4 removal-only reconciliation** (`fetch_delta`). If the answer from the durable cursor C removes blocks and adds none, the reconciliation needs two things. First, the removed list must be exactly the stored, **applied** selected-parent chain from C down to a block A (`DbChain`: `selected_parent_hash` of a block with `is_chain_block`). Second, a second answer from A must remove nothing (A is on the node's selected chain) and add at least one block. Then the delta is the removed suffix plus that new prefix, applied **from C** as one transition. A is never written as a cursor. Without the proof, the removal-only answer is returned unchanged, and I3.2 keeps money and cursor and reports `acceptance_data_incomplete` | `fetch_virtual_chain.rs` | review A4 (I0.8), §I0.7 invariant, B10, Tβ04 |
| The unreached upstream `start_processing` (metrics, two tasks, channel) is removed from `main` | `indexer/src/main.rs` | B05, B10, B11 |

| Test (`tests/chain_request.rs`, no DB) | Old behaviour |
|---|---|
| `a_v2_answer_keeps_order_payloads_and_flags_a_missing_identity` | By construction: upstream `unwrap()` panicked on a missing header hash or transaction ID |
| `test_removal_only_answer_is_one_transition_through_a_proved_common_ancestor` | By construction: upstream dropped removal-only answers (`fetch_virtual_chain.rs:47`) |
| `test_an_unproved_removal_only_answer_is_returned_unchanged` (6 shapes: the ancestor answer removes, adds nothing or errors; the removed list skips a block, starts below the cursor, or names an unstored block; every other start would prove) | **M-I3.1a**: the ancestor answer's "removes nothing" check dropped. **M-I3.1b**: the removed list is not compared with the stored chain. Both fail it (M-I3.1b failed only after the scripted node answered a proof for every other start) |
| `ordinary_answers_need_no_second_request` | By construction |

LOC (nonblank): implementation **+124/−144**, tests **+143**.

### I3.2 One fenced acceptance transaction (`4d526cd2`)

`apply_answer(tx, start, answer, max_blocks)` runs in the caller's transaction. `apply_delta` runs it in its own transaction, then `fence_write`, then commit. The steps, in Python's order:
1. `pg_advisory_xact_lock(0x7161737061_01)`, then `current_setting('transaction_isolation')`. Anything but READ COMMITTED is refused.
2. The durable cursor is read under the lock: `chain_identity`, i.e. `vspc_last_start_hash`, else the bound history start. If the answer's start differs, the result is `Stale` and nothing is written.
3. An error answer sets `acceptance_rpc_unavailable`. A malformed answer, or accepting blocks that do not equal `added`, sets `acceptance_data_incomplete`. Either way no money moves.
4. The stored prefix is taken from the first 5,000 accepting blocks. Each block and every transaction it accepts must be stored. A trailing unstored run is lag and no gap. An unstored block followed by a stored one is `missing_accepting_block`. A missing accepted transaction is `missing_accepted_transactions`. Removals with no added block are `acceptance_data_incomplete`.
5. If there is no gap, the coverage row is locked and `raw_body_unavailable_block` read; if set, the gap is `raw_body_unavailable`. `set_coverage("acceptance", gap)` is written, and an empty prefix stops here.
6. **V2 payload corroboration.** A V2 payload that differs from a stored non-NULL payload refuses the whole unit. V2 never fills a NULL and never writes raw bytes.
7. Removed blocks are undone: their transactions are unaccepted (metadata cleared, stealth `is_accepted` false), their UTXOs and address rows deleted, the outputs they spent restored (spend columns cleared, stealth `is_spent` false, back into `utxos` if the creator is still accepted), and `is_chain_block` set false.
8. The prefix is accepted. Each transaction goes to the **first** prefix block that accepts it, `WHERE is_accepted IS NOT TRUE` (one `UPDATE … FROM unnest … RETURNING`). Then stealth `is_accepted`, UTXOs (addressable, non-stealth, unspent, coinbase flag from the 40-hex subnetwork, accepting-block DAA), address history (received and spent per address and transaction, previous outputs before the history contribute nothing) and chain flags are written. Spends come **after** every output of the prefix exists.
9. `vspc_last_start_hash` is set to the last prefix block. If its DAA reaches `backfill_target_daa`, `coverage_backfill` is cleared.

Removed: the upstream acceptance/address writers (`accept_transactions` with its moka cache and parallel pool commits, `add_chain_blocks`/`remove_chain_blocks` pool deletes and inserts, `process_virtual_chain` with tip distance and `save_vcp_checkpoint` whose failure was only logged), `transactions/process_transactions.rs`, and `vars::save_vcp_checkpoint` with `VAR_KEY_VCP_CHECKPOINT`. The upstream file names are kept for the new SQL. F33–F40, F-payload; B11; review A3.

| Test (`tests/accept.rs`, PG; blocks stored through the real raw unit) | Old behaviour |
|---|---|
| `test_accepted_effects_and_cursor` (also: observed alone has no money, chain flag or cursor) | By construction: upstream wrote no UTXO, spend, address amount or chain flag |
| `test_duplicate_response_is_idempotent`, `test_chained_spend_in_one_batch` | **M-I3.2c** (spends removed after creation) fails `test_chained_spend_in_one_batch` |
| `test_reorg_reverts_and_reaccepts` | **M-I3.2f** (spent outputs not restored on unaccept) fails it |
| `test_reorg_to_unstored_blocks_applies_nothing_and_flip_back_matches_clean_replay`, **extended for A4**: a removal-only answer from cursor B4 applied alone changes nothing and reports `acceptance_data_incomplete`. Then `fetch_delta` asks B4 and then the proved ancestor B2 (asserted). The recovered transition equals a clean replay of the new chain, and the gap clears | By construction (upstream dropped the answer) |
| `test_incomplete_prefix_stops_and_resumes`, `test_busy_chain_tip_lag_is_not_a_gap` | By construction |
| `test_tip_reorg_to_unfetched_blocks_is_lag_but_removal_without_added_blocks_is_a_gap` | **M-I3.2b** (no removal-only gap) fails it |
| `test_crash_before_commit_leaves_no_partial_effects_and_replay_matches_clean_run` (rollback after every write) | By construction |
| `test_crash_after_accepted_effects_before_cursor`: a PG trigger raises at the cursor write, after every effect statement, and then a deferred constraint trigger fails the COMMIT itself. Both times an independent connection sees nothing. Replay equals a clean run | By construction: upstream committed effects before a separate cursor save (A3). The SQL failure is real, not a mock |
| `test_a_stale_writer_never_commits_acceptance_after_its_replacement_started` | By construction (fence, I1.3) |
| `test_address_history_follows_acceptance_with_received_and_spent_rows`, `test_stealth_outputs_follow_selected_chain_acceptance_spends_and_reorgs` (flag updates on a directly inserted compatibility row) | By construction: upstream had no `address_tx` amounts and no stealth flags |
| `test_incomplete_rpc_never_moves_cursor_or_claims_complete_history` (error answer, mismatched lists, malformed) | By construction |
| `test_pruned_start_missing_accepted_transaction_keeps_history_unverified` | By construction |
| `test_delta_from_a_stale_or_future_start_is_rejected` (also covers `test_two_batches_completing_out_of_order` and a late duplicate) | **M-I3.2a** (no start check) fails it |
| `test_second_updater_waits_for_the_first` (`lock_timeout` on a second transaction; afterwards `Stale`) | By construction |
| `test_acceptance_refuses_a_snapshot_that_could_predate_the_lock` | **M-I3.2d** (no isolation check) fails it |
| `test_removed_then_reaccepted_and_accepted_spend_then_conflicting_reorg`: seven selected chains in sequence (pay → B3b → B3c → pay → spend → conflict → spend), each compared with a clean replay | By construction |
| `test_missing_previous_output`, `test_small_batches_match_one_batch` (prefix of 1 block per transaction) | By construction |
| `a_raw_body_gap_keeps_acceptance_incomplete_while_the_prefix_applies` (#55 930ada68) | **M-I3.2g** (gap key not read) fails it |
| `test_stationary_tip_backfill_uses_reachable_sink_daa_below_virtual_daa` (the target 4 is not cleared at DAA 3 but is at 4; an empty answer then changes nothing in state or vars) | By construction |
| `test_a_v2_payload_corroborates_and_never_rewrites_the_observation` (I0.7 F-payload: a contradiction is refused; a stored NULL stays NULL) | **M-I3.2e** (no comparison) fails it |

LOC: implementation **+336/−326**, tests **+882**. The test count includes the shared plan fixture `tests/common/plan.rs` (typed plan blocks, a node stand-in that derives V2 deltas from a selected chain, and a state snapshot).

### I3.3 Acceptance task, commit outcome, bounded final pass (`941e9285`)

| Change | Where | F / review row |
|---|---|---|
| `accept_once`: read the durable cursor, `fetch_delta`, `apply_delta`. **Nothing is kept in memory between passes**, so after a lost commit acknowledgement, a stale answer or another updater, the next request starts at the durable cursor. Progress is logged only after the commit. A failed unit (SQL error, lost fence, commit error, refusal) is fatal: the process exits nonzero and restarts from the durable state | `virtual_chain/process_virtual_chain.rs` | F31, F34, B13; §4.2 step 4 |
| `run_acceptance`: one pass per wake-up. A `tokio::sync::Notify` permit keeps a wake-up that arrives during a pass. An applied prefix wakes the next pass itself. A lost source writes `coverage_acceptance = source_<state>` and waits for the next wake-up | `process_virtual_chain.rs` | F31, F14 |
| `run_raw` notifies the wake-up after every commit and at every idle or gap poll (Python `on_commited`) | `blocks/fetch_blocks.rs` | F16, F31, B08 |
| `main` spawns the acceptance task beside `follow_raw` on the same verified pool. If either fails, the other stops and the process exits nonzero. On SIGTERM/SIGINT the raw loop stores its staged cluster, then `final_acceptance` aborts the running task (a pass in flight rolls back) and makes **at most one** attempt within `SHUTDOWN_ACCEPTANCE = 60 s`. A missing source or a timeout is logged | `main.rs`, `process_virtual_chain.rs` | F51; #55 00fba229 |

| Test (`tests/accept_loop.rs`, PG; scripted getBlocks over the plan + scripted chain source) | Mutation / old behaviour |
|---|---|
| `test_final_payment_is_applied_within_the_flush_bound` (quiet, and with one new block every 15 ms: the cursor reaches B4 in < 2 s with a 300 ms age bound) | By construction for the traffic case |
| `test_final_batch_below_threshold_reaches_accepted_state` | **M-I3.3a** (no wake-up at the idle poll) fails it |
| `test_in_memory_cursor_moves_only_after_commit` (also Python `test_crash_after_cursor_commit_attempt`: a commit failure, then a lost acknowledgement; every request starts at the durable cursor; the stale replay is `Stale`) | By construction |
| `a_wake_up_during_a_pass_is_kept_not_dropped` (3 wake-ups during a gated pass → exactly 2 passes) | **M-I3.3c** (a pending wake-up dropped after a pass) fails it |
| `a_lost_source_names_its_state_until_a_pass_applies` | **M-I3.3d** (no coverage write) fails it |
| `test_a_stalled_source_cannot_hold_shutdown_past_the_bound` (200 ms bound, < 1 s, exactly 2 calls) | **M-I3.3e** (bound ×15) fails it |
| `test_a_responsive_source_gets_exactly_one_final_attempt` (in-flight pass cancelled, final applies, no further pass 300 ms later) | **M-I3.3b** (running task not cancelled) fails it |
| `test_the_bound_is_below_the_operator_stop_wait` | By construction |

LOC: implementation **+100/−9**, tests **+323/−1** (`raw_loop.rs` passes a wake-up to `run_raw`).

### Results

- `cargo test --workspace -- --include-ignored` with the disposable DB: **107 passed, 0 failed**. That is 71 from I1/I2 plus 36 new: chain_request 4, accept 24, accept_loop 8.
- Plain `cargo test --workspace` (no DB): 40 passed, 67 ignored. The ignored ones are not counted.
- `cargo clippy --workspace --all-targets`: **0 warnings**. The last upstream `save_vcp_checkpoint` warning is gone with the function.
- rustfmt was applied to changed files only. Root and nested `Cargo.toml`/`Cargo.lock` are unchanged.

### Live run (I3), macOS arm64, 14 December

- **Fixture.** As in I1/I2: `kaspad` and `miner-agent` from `target/release` (built at `4c9fdea8`; sha256 `626b0f03…` / `13d16dd8…`). Node A was started with `--pq-devnet --utxoindex --enable-unsynced-mining --nologfiles --disable-upnp --nodnsseed` on loopback scratch ports 36910/36911. Node B was on 36920 with p2p 36921/36922. `miner-agent` used real PoW, `--target-bps 1`, paying Core corpus key 0. A disposable DB was migrated to Goose 4. The indexer was the debug binary of `941e9285`, `KASPAD_HOST_1=127.0.0.1:36910`.
- **Independent oracle.** A throwaway example (not committed; deleted afterwards) used its own gRPC client and the **V1** `getVirtualChainFromBlock(genesis, includeAcceptedTransactionIds)` with its own paging (the writer uses V2). It printed:
  - every selected-chain block;
  - every accepted transaction with its accepting block;
  - `getUtxosByAddresses` for corpus keys 0–3, minus the virtual tail (`blockDaaScore` = virtual DAA, as Python `closed_node_view`).
  
  The SQL side dumped `is_chain_block` blocks, `is_accepted` transactions with `accepting_block_hash`, and `utxos` rows of the same addresses. Both sides were compared with sorted `diff`, with miners stopped, after the durable cursor equalled the node's sink.
- **Ordinary PQ spends.** The Linux x86_64 `pq_pay` (sha256 `62d06e57…3a85`, run as `linux/amd64` against `host.docker.internal:36910`) sent:
  - pay1 key0→key1 1,234,567,891, txid `fc06ab34…37d6`, spending coinbase `23f0dc4c…0a7b:0`;
  - pay2 key1→key2 1,000,000,000, txid `6097d1d6…533e`, spending pay1:0;
  - pay3 key2→key3 400,000,000, txid `6f638a73…9165`, spending pay2:0.
  
  Each has a 3,739-byte signature script.

| Stage | Chain / accepted / UTXO rows (oracle = SQL) | `diff` |
|---|---|---|
| `spends` (pay1, pay2 accepted; sink = cursor) | 71 / 73 / 71 | **IDENTICAL** (215 lines) |
| `accepted` (B synced from A then stopped; pay3 mined on A; pay3 accepted at `f8d5bd01…`) | 83 / 86 / 84 | **IDENTICAL** (253 lines) |
| `removed` (B mined 40 s alone on another p2p port, then reconnected; A reorganized onto B's branch; A not mining) | 112 / 114 / oracle 111, SQL 112 | One line: the index keeps key2's pay2:0 (1,000,000,000, DAA 47, not coinbase). The node shows pay3's two outputs only in the **virtual tail** (400,000,000 and 599,900,000 at virtual DAA 123), so pay3 is accepted only by the virtual and not on the selected chain. This is exactly the exception Python `test_live_reorg.py` (`removed` stage) asserts. pay3 is stored unaccepted (`is_accepted = f`, no accepting block) |
| `reaccepted` (A mined 10 s more) | 122 / 125 / 134 | **IDENTICAL** (381 lines); pay3 reaccepted at the new block `cc0f8265…` |

The removal ran through the real path: `Applied 3 chain blocks (12 transactions unaccepted, 3 accepted)`, followed by `Applied 37 chain blocks`. Coverage stayed empty at every stage (`index_incomplete_reason` = ""). `address_tx` for the three spends equals the `pq_pay` JSON exactly:
- key0 spent 4,400,000,000 (inputs) and received 3,165,332,109 change; key1 received 1,234,567,891;
- key1 spent 1,234,567,891 and received 234,467,891; key2 received 1,000,000,000;
- key2 spent 1,000,000,000 and received 599,900,000; key3 received 400,000,000.

V2 payload corroboration ran on every accepted transaction: 125 accepted, including 3 PQ spends and coinbases. Nothing was refused.

- **SIGTERM** (node up): `The raw loop stopped: the staged blocks are stored.`, then the final pass, then `Shutdown complete.`, exiting in under 1 s.
- **Restart.** `Start hash` = the durable cursor `277146aa…f757`: raw resumes at the applied cursor and no longer re-walks from genesis (I2 open question 5 resolved).
- **Node A stopped, then SIGTERM.** The raw loop recorded `source_unavailable`. The final pass logged `No verified source for a final acceptance pass (unavailable: …)`, then `Shutdown complete.`, exiting in under 1 s. `coverage_acceptance = source_unavailable` stays, and the cursor is unchanged.
- **Observation (raw path, I2 code, not I3).**
  - After the reorg, until A mined again, every synced raw poll re-staged and re-stored the same ~50 blocks of B's merged branch: about 35 s at 4 s intervals.
  - After the restart at the quiet tip, it re-stored 1 block every ~6 s.
  - All these commits were idempotent (`0 new transactions, 0 new appearances`), and acceptance was unaffected.
  - Cause: the continuation is the last hash of the node's page, which is ported from Python `blockiter`. A page from a sink-anticone tip is never single-hash, so it is never idle. Python would behave the same on this DAG, but that was not run.
- **Cleanup.** Nodes, miners, indexer, the scratch appdirs and the DB were removed. No listener was left on 36910–36922. The oracle example was deleted; `git status` was clean.

### I3 totals

| Increment | Commit | Implementation (nonblank +/−) | Tests (+/−) |
|---|---|---:|---:|
| I3.1 | `a2a74914` | +124 / −144 | +143 / 0 |
| I3.2 | `4d526cd2` | +336 / −326 | +882 / 0 |
| I3.3 | `941e9285` | +100 / −9 | +323 / −1 |
| **I3** (`git diff 7a6f71f4 941e9285`) | | **+556 / −475** | **+1,348 / −1** |

The implementation adds are below the plan envelope (800–1,500) and the I0.6 re-estimate. The set-based SQL replaces Python's per-block/per-input loops, and the upstream processors are deleted, not wrapped. Tests are counted apart, as I0.6 does for I6. No manifest or lockfile change.

**Deviations from Python, recorded:**
1. V2 `Full` replaces V1 (I0.4). A chain block without a header hash or an accepted transaction without an ID is `acceptance_data_incomplete`. V1 had no such per-field case.
2. **Removal-only answers** are reconciled through a proved common ancestor (A4, I3.1). Python reported `acceptance_data_incomplete` and retried the same cursor, which repeats the same answer.
3. **V2 payload corroboration**: a contradiction with a stored payload refuses the unit, which is fatal (owner decision 3 applied to V2). Python's V1 had no payload. gRPC cannot tell an omitted payload from an empty one, so this holds only at `Full` verbosity, which is the only level requested.
4. A failed acceptance unit (SQL error, lost fence, commit error) **ends the process** with a nonzero exit, and the restart reads the durable state. Python logged it in `_drain` and retried at the next wake-up.
5. After an applied prefix the acceptance task wakes itself. Python waited for the next raw commit or idle poll. Only latency changes.
6. Set-based SQL instead of per-block/per-input statements, with the same results: the first accepting prefix block wins, spends come after creates, and existing UTXO/address rows are skipped (`ON CONFLICT DO NOTHING` vs an existence check). If two newly accepted transactions spent one outpoint, Python's last write would win and Rust's `UPDATE … FROM` picks one. Consensus excludes that case.
7. A pass is cancelled by aborting its task. A transaction in flight rolls back on drop, as Python's cancelled `yield_to_database` applied nothing before its response.

**NOT RUN / not claimed:**
- Linux x86_64 and the pinned 1.96.0 toolchain (host 1.98.1 only).
- A **live** removal-only answer and the A4 recovery: the live reorg produced removed-plus-added answers. A4 is covered only by the scripted and PG tests.
- A live V2 payload contradiction (synthetic only).
- A live peer change while an acceptance request is outstanding (Python `test_source_replaced_while_a_batch_is_in_flight`, `test_failover_never_mixes_chains_or_resets_the_cursor`). It holds by construction (one verified connection per call, no internal reconnect) and is not ported.
- Python tests not ported in I3:
  - `test_anticone_order_and_tip_lag_never_report_a_gap` and `test_restart_during_cutover_and_duplicate_overlap`, both `run_indexer` on a simulated clock;
  - the chain-switch part of `test_acceptance_change_during_backfill`;
  - `test_crash_after_raw_before_accepted_effects`, covered in spirit by the cursor-write failure;
  - `test_stealth_row_observed_after_acceptance_takes_selected_chain_state` (stealth ingestion, D3);
  - the capability tests (I4).
- Python and Rust writers on separate DBs over the same chain (G3/I6). The oracle compares the Rust DB with the node only.
- Address mapper and capabilities (I4); throughput (G6); `ConsensusInTransitionalIbdState`; the final refresh against the squash-merged #55.

**Open for the owner:**
1. Deviation 4: is a failed acceptance unit acceptable as a fatal exit with restart from the durable cursor, instead of Python's log-and-retry?
2. The A4 proof is the stored applied selected-parent chain plus an answer from the ancestor that removes nothing and adds at least one block. Is that sufficient as "a proved common ancestor"?
3. The raw re-fetch loop seen live after the reorg is idempotent but repeated, and was inherited from Python `blockiter`. Investigate in I4, comparing Python on the same DAG, or accept?
4. Remove the unreachable upstream database methods (acceptances, address/script transactions, `upsert_var`, prune queries) in I4/I5?
5. Deviation 5 (self-wake after an applied prefix): keep?

## I4 implementation receipt (I3 follow-up, I4.1–I4.3)

**Owner decisions, 14 December 2026.**
- I4 starts now, without waiting for #55 to merge (same D1 override as I1–I3). The final refresh against the squash-merged #55 still happens later.
- The I3 open questions are resolved:
  1. A failed acceptance write must **not** end the process: pilot.sh does not restart the indexer, so an exit is an outage. As in Python, transient DB/connection errors are logged and retried with bounded backoff from the durable cursor. The process exits nonzero only on an invariant violation (payload contradiction, fence/ownership loss, impossible state). Done as the first increment (I3 follow-up).
  2. The A4 proof (the removed list equals the stored applied chain; a second request from the ancestor removes nothing and adds at least one block) is accepted, pending Iliya's review.
  3. The I2 raw re-fetch loop is investigated against Python on the same DAG shape and fixed on the Rust side, with a regression test (writes on an unchanged page = 0).
  4. Unreachable upstream database methods are removed where they overlap I4 work; the rest is noted for I5.
  5. The immediate extra acceptance pass after an applied prefix is kept.

**Baseline refresh for the parts I4 touches.** Reconciled against #55 `origin/mvp/services-recovery` = `befb5a13a5ef166a5ac57640d16061e25e8ee9df` (fetched 14 December, unchanged since I3). `git diff 140ec102 befb5a13 -- services/indexer services/api/db` is empty: Goose stays at 001–004 and the writer range at `4..=4`.

| Area | #55 source at `befb5a13` | Disposition in I4 |
|---|---|---|
| Address mapper | `TxAddrMappingUpdater.py` (`step`, `update_outputs`, `update_inputs`, `update_inputs_of_outputs`, `_unresolved_gap`, `LIMIT` 1000, `UNRESOLVED_LIMIT` 10,000, `UNRESOLVED_RESCAN_KEY`), `models/TxAddrMapping.py`, migration 003 `tx_id_address_mapping` | **Ported** (I4.1), same SQL. No Go reader of `tx_id_address_mapping` exists (`git grep` over `services/api` at `befb5a13`); Go reads only `coverage_address_mapping` via `index_incomplete_reason` and `history_capabilities` |
| `ADDRESS_PROFILE` | Python indexer does not read it. Go API refuses an unsupported value (`cmd/api/main.go:109`); `release.py` CONFIG_INPUTS lists it for `api` only | Unchanged: the Rust writer requires `pq-devnet-1` (I1 owner decision); passing it to the indexer in `run.sh`/`integrated.sh`/`release.py` stays I5 |
| Capabilities | `KeyValueStore.capabilities`/`set_coverage`; Go `ready.go` `expectedCapabilities` recomputes them from the gaps and refuses a mismatch | Already byte-identical since I1.3; I4 adds the `address_mapping` view writes and the Python capability tests (below). The real #55 Go `/ready` read the Rust-written DB in the live run: `capabilities: ok` |
| Stealth (D3) | `stealth_enricher.py`, `ENABLE_STEALTH_INDEXING` default true | D3 still open: `ENABLE_STEALTH_INDEXING=true` stays refused before any write; no stealth row ingestion |
| Shutdown / subscriber guard (F51/I4.2) | `main.py` (mapper thread on a bound index before node verification, `shutdown_event`), `SourceFollower.shutdown` | The new mapper loop subscribes before checking `is_shutdown()` and pauses through `SignalHandler::pause` (same guard as I2.4). No other subscriber was added |

**Test environment.** macOS arm64, host `rustc 1.98.1` (Homebrew; the pinned 1.96.0 is not applied on the host). A disposable `postgres:15-alpine` container on loopback `127.0.0.1:55434`, removed afterwards. DB-backed tests are `#[ignore]` without `QASPA_TEST_DATABASE_URL` and were run with `-- --include-ignored`. Old behaviour: **mutation runs** re-introduced the old or wrong behaviour into the new code; each named test failed, and the file was restored from a backup and touched. Tests without a mutation are marked **by construction**.

### I3 follow-up: transient failures are retried, not fatal (`5b9cbe8f`)

| Change | Where | F / review row |
|---|---|---|
| `Failure { transient, message }`: a SQL error is transient if the connection or server went away or is restarting (I/O, pool timeout, worker crash, SQLSTATE class 08, 57P01–57P03), the server ended a session idle in a transaction (25P03; added in the G8 review of 17 December 2026), the server is out of a resource (class 53), or a concurrency abort (40001, 40P01, 55P03, 57014). Every other error (constraint, data, syntax, decode, closed pool) and every refusal of our own (payload contradiction, invalid metadata, READ COMMITTED check, lock held by another session) is an invariant violation. The write paths (`vars.rs`, raw unit, acceptance SQL, fence) now return it; `RawError` gains `Database` (transient) beside `Source` and `Fatal` | `database/src/failure.rs`, `vars.rs`, `process_blocks.rs`, `virtual_chain/*`, `fetch_blocks.rs` | F34, F51; owner decision 1 |
| Writer lock after a database restart: `fence_write` refuses as **transient** when this process's lock session ended and no other session of this database holds the lock, and as an **invariant** ("indexer writer lock lost: refusing to commit") when another session holds it. `restore_writer_lock` checks ownership and, if the session ended, takes the lock again on a new session with the same exclusive fence pass as at start; if another session holds it, ownership is lost (invariant). The held check is scoped to the current database (`pg_locks` lists advisory locks of every database on the server) and ignores this process's own ending backend | `database/src/client.rs` | F04, F05 |
| Retry: `Backoff` (1 s doubling to 30 s while the database stays unavailable, Python `SourceFollower`), then `restore_writer_lock`, then the unit is retried from the durable state. Used by the acceptance task (`run_acceptance`, also for the source-gap write), the raw follower (`follow_raw`: drops the staged cluster, resumes at the durable cursor; the source-loss `reconnect` writes are classed the same way) and the mapper (I4.1). `verified_node` waits through an index that is unreadable only because the database is down | `indexer/src/recovery.rs`, `process_virtual_chain.rs`, `main.rs` | F14, F34, F51 |
| Removed unreachable upstream code (owner question 4): client methods `insert_address_transactions`, `insert_script_transactions`, `insert_transaction_acceptances`, `upsert_var`, `delete_transaction_acceptances`, the eight `prune_*`, `select_var`, `retry_on_deadlock`; `query/delete.rs`, `query/upsert.rs`, the three upstream inserts; models `address_transaction`, `script_transaction`, `transaction_acceptance`; the upstream address/script mappers in `mapping`; `indexer/src/prune.rs` (runtime pruning, excluded since I1.1) | `database/src/*`, `mapping/src/*`, `indexer/src/prune.rs` | U10, B06; review 4906506351, X4 |

| Test (`tests/transient.rs`, PG; real errors raised by a trigger inside the unit or a terminated session) | Mutation |
|---|---|
| `a_lost_connection_or_serialization_failure_during_acceptance_is_retried_from_the_durable_cursor` (the server ends the unit's session at its cursor write, then the retry gets 40001; the task keeps running and the state equals a clean run) | **M-I3F.a** (a transient acceptance failure ends the task, as in I3) fails it |
| `an_invariant_violation_ends_acceptance_without_writing` (a stored payload the selected chain contradicts; a 23505 inside the unit; cursor unchanged) | **M-I3F.b** (every SQL failure transient) fails it; the payload case by construction |
| `an_ended_writer_session_is_taken_again_but_a_lock_held_by_another_session_is_ownership_loss` (terminated lock session → new session pid, cursor reaches B4; then terminated again while another writer holds the lock → "indexer writer lock lost", nothing written) | **M-I3F.c** (a free lock after the session ended refused like a taken one) fails it |
| `a_transient_raw_commit_failure_drops_the_staged_cluster_and_an_invariant_one_is_fatal` | **M-I3F.d** (every raw failure fatal, as in I2/I3) fails it |
| `failure::tests::a_lost_connection_is_transient_and_a_broken_invariant_is_not` (unit) | by construction |

Changed expectation: `raw.rs::test_crash_before_raw_commit` (lock session terminated, no replacement yet) now asserts a **transient** refusal ("indexer writer session ended …"); nothing is committed, as before. `writer.rs::test_a_stale_writer_never_commits_after_its_replacement_started` (replacement holds the lock) keeps the invariant message unchanged.

LOC (nonblank): implementation **+414 / −808** (of the deletions about 700 are the unreachable upstream code above; the additions include the 13-line unit test inside `failure.rs`), tests **+231 / −9**.

### I3 follow-up, review 4914538088 (P1): every write unit is bound to its writer epoch (`c40a7ad5`)

**Finding.** `restore_writer_lock` (`5b9cbe8f`) moved the owner to the new session after its exclusive fence pass, and `fence_write` checked the *current* owner only at the end of a unit. The exclusive pass drains units that already hold the shared fence, not units that began before the lock session ended and had not reached their fence yet. Interleaving: A opens a unit; A's lock session is terminated (its pool sessions stay); B takes the lock, writes, releases it; A's other task restores the lock; A's old unit reaches its fence and sees A's new session. The tests below show that this unit committed before the fix (M-EP.a).

**Invariant.** A unit commits only in the writer epoch it began under, and only after the binding of that epoch was verified. In detail:
- An epoch is a generation number on the writer lock. Even means live. Odd means the lock session ended, and either the lock is being taken again or it was taken again but the binding is not verified yet. Every write unit takes `KaspaDbClient::epoch()` before its first read and passes it to `fence_write(tx, epoch)`. After taking the shared fence, `fence_write` refuses as **transient** ("indexer writer epoch ended …") if the generation differs or is odd. The caller then rolls back and re-reads from the durable state under the existing retry policy (bounded backoff, then `restore_writer_lock`, then the retry). The policy itself is unchanged.
- `restore_writer_lock` ends the epoch (odd) as soon as it finds the lock session ended, *before* it takes the lock again. Then it takes the lock (exclusive fence pass as before) and moves the owner. Next it verifies the Goose version range again (a dropped schema is an invariant violation), and then the binding (`BindingCheck`, implemented by `vars::BoundIdentity` and registered by `main` once the index is bound: the index must still be bound, to the same network, with the configured expected genesis). Only then does the next epoch start (even). A changed binding is an invariant violation (exit); an unreadable one is transient, and the epoch stays closed until a later restore verifies it. A unit that holds the shared fence while A's new session already holds the lock is classed by the generation re-read after the held check: transient, not "another session holds the lock".
- Unit boundaries: the **raw walk** takes the epoch before it reads the durable cursor (`raw_pass`, now used by `follow_raw`). Its staged cluster, its memory of stored blocks (`2998c3f8`) and its gap marker are derived in that epoch, so every raw commit and raw-gap report of the walk is fenced against it. In a new epoch the walk's first write is refused, and a new walk from the durable cursor, remembering nothing, follows. **Acceptance** takes the epoch before it reads the cursor (`accept_once` → `apply_delta(database, epoch, …)`). The **mapper** pass, `record_coverage` and `initialize_chain_identity` take it at their start. Acceptance and the mapper keep no DB-derived state between passes (cursor and counters are read in each pass), so the owner decision to clear in-memory state is met by the epoch-bound walk alone.
- Not cleared: admitted kaspad connections (their network was verified against the configured profile, which the re-verified binding matches; their cursor classification is not a write precondition).

| Test (`tests/epoch.rs`, PG; A's lock session ended with `pg_terminate_backend` while A's unit is paused by a trigger inside its open transaction, after its reads/writes and before its fence; B takes the lock, writes in one fenced transaction, its lock session is terminated; A restores) | Mutation |
|---|---|
| `a_raw_unit_begun_before_the_lock_was_taken_again_commits_nothing` (cluster B1–B3; refused as transient; no blocks, transactions or `raw_last_block_hash`; the same cluster in the new epoch commits) | **M-EP.a** (fence ignores the epoch = pre-fix behaviour) fails it: `RawCommit { blocks: 3, … }` committed |
| `a_coverage_write_begun_before_the_lock_was_taken_again_commits_nothing` | **M-EP.a** fails it (committed) |
| `a_mapping_pass_begun_before_the_lock_was_taken_again_commits_nothing` (no mapping rows, no counter; the next pass maps) | **M-EP.a** fails it: `MappingPass { outputs: 5, … }` committed |
| `an_acceptance_unit_begun_before_the_lock_was_taken_again_commits_nothing` (B does not move the cursor, so the durable-cursor check alone does not catch it; state unchanged; the new-epoch unit applies prefix B3) | **M-EP.a** fails it: `Prefix { blocks: 2, … }` committed |
| `after_a_reset_in_between_the_raw_walk_stores_the_blocks_it_remembered_again` (the raw follower loop of `follow_raw` over `raw_pass` stores B1–B3, then idles; B empties every table except `goose_db_version` (TRUNCATE, standing in for `pilot.sh reset`'s DROP SCHEMA, so pooled prepared statements stay valid) and rebinds the same chain; A restores; B4 appears; B1–B4 are stored, in exactly 2 passes) | **M-EP.a** fails it: only B4 stored (the stale walk skipped the blocks it remembered) |
| `a_binding_changed_in_between_is_refused_before_any_write_of_the_new_epoch` (B rebinds network `other`; A's restore is an invariant violation naming it; A's fenced write and coverage write refused; vars unchanged) | **M-EP.b** (no binding verification after re-acquisition) fails it; M-EP.a also fails it |

Both mutations were applied to `database/src/client.rs` only, then the file was restored from a backup and touched. Changed signatures, with test call sites updated mechanically: `fence_write(tx, epoch)`, `RawCluster::commit(database, epoch)`, `run_raw(…, database, epoch, …)`, `report_raw_gap(database, block, epoch)`, `apply_delta(database, epoch, start, answer)`. No schema, migration, manifest or lockfile change.

**Results.** `cargo test --workspace -- --include-ignored` with a disposable `postgres:15-alpine` (loopback 55437, removed afterwards): **135 passed, 0 failed** (129 + 6 new). Plain `cargo test --workspace`: 42 passed, 93 ignored (not counted). `cargo clippy --workspace --all-targets`: 0 warnings. rustfmt was applied to changed files only. LOC (nonblank): implementation **+191 / −57**, tests **+347 / −35**.

**NOT RUN / not claimed:** a live run of this change (no node, no real `pilot.sh reset`: the reset is emulated by TRUNCATE plus rebind, because a real DROP SCHEMA while this process keeps pooled connections invalidates their prepared statements, and `pilot.sh reset` requires the indexer to be stopped anyway); Linux x86_64 and the pinned 1.96.0 toolchain (host 1.98.1); a restore whose binding check fails transiently and succeeds on a later attempt (by construction: the epoch stays odd and the next restore verifies again); the race where a unit already holds the shared fence while this process's new session takes the lock (by construction, generation re-read after the held check); concurrent restores from several tasks (serialized by the existing `restoring` mutex, by construction).

### I3 question 3: an unchanged getBlocks page stores nothing again (`2998c3f8`)

**Python comparison on the same DAG shape.** A scripted node (scratch script, not committed) served the live shape to the **unmodified** #55 `BlocksProcessor.loop`/`blockiter` (only `commit_all` and the row staging stubbed to count): cursor C on the selected chain, sink S, one tip X in the sink's anticone, `getBlocks(low) = low + past(S) \ past(low) + anticone(S)` as `rpc/service get_blocks_call` builds it. Result over 21 polls: lows `C X S X S …`, **9 commits**, every one after the first a pure re-store (`['A','B','S','X','A']`, `['B','S','X','A','B']`, …). So Python has the same loop; the I3 receipt's cause holds: the continuation (the node page's last hash) alternates between the sink and an anticone block, and both pages always re-serve stored blocks, so the poll is never idle.

| Change | Where |
|---|---|
| `RawWalk` remembers the blocks it stored itself (bounded FIFO, `RECENT_BLOCKS` = 50,000 hashes, memory only) and does not hand them out again. A block is immutable by hash and its whole observation was committed with it, so storing it again in the same walk writes nothing new. A new walk (restart or lost source) remembers nothing and re-observes everything once: NULL payload fill and idempotent replay are unchanged. Header-only/gap handling (`walk_page`) and the RPC continuation are untouched | `fetch_blocks.rs` |
| A page whose blocks are all staged or stored is handled as an idle poll: the staged cluster is stored, acceptance is woken, the idle pause runs (Python semantics of "nothing new"). Without this, a staged partial cluster on an alternating DAG would wait for the 10 s age bound | `fetch_blocks.rs`, `process_blocks.rs` (`has_block`) |

| Test | Mutation |
|---|---|
| PG `raw_loop::test_an_unchanged_page_writes_nothing`: the scripted live shape; 1 raw commit (counted by a trigger on `raw_last_block_hash`) over 40 polls, RPC continuation unchanged (`C X S X S`); with clusters never full and a 60 s age bound the first page is stored in < 2 s and still 1 commit over 20 polls | **M-I4R.a** (stored blocks handed out again, = Python and I2) fails the first part; **M-I4R.b** (a page with nothing new not idle) fails the second |
| `walk::a_block_this_walk_stored_is_not_handed_out_again` (no DB; a new block on the same page is handed out; a new walk re-observes all) | by construction |

LOC: implementation **+61 / −10**, tests **+105**.

### I4.1 Address mapper and I4.2 mapper lifecycle (`5df2829a`)

| Change | Where | F / review row |
|---|---|---|
| `map_once` (Python `step`) in **one fenced transaction**: `update_outputs` (own outputs with an address), `update_inputs` (inputs whose previous output is stored with an address), `update_inputs_of_outputs` (late previous output of an input passed earlier), `unresolved_gap` (genesis-backed index only; lowest `unresolved` ids kept as Python's `json.dumps` list; on overflow the highest kept id becomes the durable rescan boundary and the gap `address_mapping_unresolved_overflow`; cleared only by a pass whose complete set fits; `address_mapping_unresolved_inputs` only if an unresolved input belongs to an accepted transaction), else `address_mapping_behind` while a counter lags; `coverage_address_mapping` written through `set_coverage` only when it changes; both counters. SQL text as in Python. The counters are read from the database each pass, never kept in memory (Python kept them in memory after `precondition`) | `indexer/src/address_mapping.rs` | F41, F42, F43, F44 |
| `run_mapper` (Python `loop`): pass after pass, pausing `idle` (10 s) after a pass that was not a full batch. Stop: subscribe-before-check at every boundary, interruptible pause, a pass in flight cancelled on the stop (it rolls back). Transient failure: bounded backoff and retry (Python: 3 retries 10 s apart, then the thread crashed and was restarted by its hook); invariant violation: the task ends with its error | `address_mapping.rs` | F41, F51 |
| `main`: on a bound index the mapper starts before node admission and maps the stored backlog while no node is verified (Python `main`); on an unbound index right after the binding commit. The startup wait (`wait_node`) and the running loop watch it: a failed mapper ends the process nonzero, also during the wait; a mapper that stopped on SIGTERM leaves the wait to finish its source-gap write. On SIGTERM it is joined after the final acceptance pass, bounded by `MAPPER_STOP` = 10 s, else cancelled. Any task failure aborts the others | `main.rs` | F14, F51 |

| Test (`tests/address_mapping.rs`, PG, unless noted) | Python source / mutation |
|---|---|
| `test_missing_address_mapping_prerequisite` (counter passes the spender before its previous output; failed commit keeps nothing; late output maps it; accepted spend of a never-stored output is `address_mapping_unresolved_inputs`; clean replay equal) | Python port; **M-I4.1d** (no late-prevout pass) fails it |
| `test_unresolved_overflow_is_kept_until_the_omitted_inputs_are_reconciled` (limit 1) | Python regression port; **M-I4.1a** (rescan boundary ignored) fails it |
| `test_unresolved_overflow_clears_only_when_every_omitted_input_resolves` | Python port; by construction |
| `test_unaccepted_junk_spend_does_not_hold_readiness`, `test_partial_history_does_not_track_pre_history_predecessors`, `test_output_without_address_does_not_stall_the_mapping` | Python ports; by construction |
| `test_mapping_backlog_and_coverage_views_join_in_the_readiness_reason` (batch 1: `missing_accepting_block,address_mapping_behind`, then the views clear independently) | Python port; **M-I4.1b** (no `behind`) fails it |
| `test_overlapping_mapper_and_raw_writers_never_share_the_lock_connection` | Python port; the regression holds by construction (the lock session is never used after it is taken); the test checks concurrent mapping and raw commits lose nothing |
| `test_genesis_backed_history_claims_every_capability`, `test_pruned_start_declares_its_range_and_never_invents_balances`, `test_unusable_archive_keeps_the_verified_index_and_cursor` (5 source states: history_unavailable, unavailable, lagging, wrong_chain, unknown_identity; state and mapping kept, accepted incomplete, funds unavailable; a verified source then completes `full_history_to_checkpoint`) | Python capability ports (listed as not ported in I3); by construction. Endpoint classification itself is I1.2 |
| `the_mapper_stops_on_a_stop_request_sent_before_it_started_or_during_its_pause` (F51 guard) | **M-I4.2a** (uninterruptible pause) fails it |
| `a_transient_mapping_failure_is_retried_and_an_invariant_one_ends_the_mapper` | **M-I4.1c** (every mapper failure fatal) fails it |
| binary `startup::a_bound_index_maps_its_stored_backlog_while_no_node_is_verified` (SIGTERM → exit 0, mapping rows and counters written) | Python `main` order; by construction |
| binary `startup::a_failed_mapper_ends_the_process_nonzero_while_it_waits_for_a_node` (invalid stored counter → exit 1) | **M-I4.2b** (the wait does not watch the mapper) fails it (the process kept waiting until the harness's 60 s deadline; the harness now kills the child at its deadline instead of hanging) |

The shared plan fixture gains Python's B6 (an output without an address next to one to alice) and B7 (a junk spend of an output that never existed), and `PlanNode` a history start for partial histories. Every plan block also has a coinbase of its own, so some literal counts differ from Python (noted in the tests); expected mappings come from an independent oracle over the plan (Python `Oracle.address_mapping`).

LOC: implementation **+317 / −12** (I4.1 `address_mapping.rs` +224; I4.2 `main.rs` +92/−12; `lib.rs` +1), tests **+526 / −6**.

### Results

- `cargo test --workspace -- --include-ignored` with the disposable DB: **129 passed, 0 failed**. That is 107 from I1–I3 plus 22 new: failure 1, transient 4, raw_loop 1, walk 1, address_mapping 13, startup 2.
- Plain `cargo test --workspace` (no DB): 42 passed, 87 ignored. The ignored ones are not counted.
- `cargo clippy --workspace --all-targets`: **0 warnings**.
- rustfmt was applied to changed files only (not to crate roots whose children are unchanged). Root `Cargo.toml`/`Cargo.lock` and the nested `Cargo.lock` are unchanged.

### I4.3 Live run, macOS arm64, 14 December

- **Fixture.** `kaspad` and `miner-agent` from `target/release` (built at `4c9fdea8`, as in I1–I3). Node A `--pq-devnet --utxoindex --enable-unsynced-mining --nologfiles --disable-upnp --nodnsseed`, loopback scratch ports 37010/37011; node B 37020, p2p 37021/37022. `miner-agent` real PoW, `--target-bps 1`, paying Core corpus key 0. The disposable DB was migrated by the **real Go `api migrate`** of #55 `befb5a13` (built from that tree in scratch) to Goose 4. Indexer: debug binary of `5df2829a`, `KASPAD_HOST_1=127.0.0.1:37010`.
- **Independent oracle.** A throwaway example (not committed; deleted afterwards) with its own gRPC client: V1 `getVirtualChainFromBlock(genesis, includeAcceptedTransactionIds)` with its own paging (the writer uses V2), its own getBlocks walk to the page holding the sink, `getUtxosByAddresses` for corpus keys 0–5 minus the virtual tail. It derived the chain, the accepted set with accepting blocks, the UTXOs, the **address mapping** (Python `Oracle.address_mapping` rule) and the **address history** (received/spent per address and accepted transaction). SQL dumps of `is_chain_block`, accepted transactions, `utxos`, `tx_id_address_mapping` and `address_tx` were compared with sorted `diff`, miners paused, cursor = sink. **Capabilities as the API reads them:** the real #55 Go API (`KASPAD_ENABLED=true`, `ADDRESS_PROFILE=pq-devnet-1`, `EXPECTED_GENESIS_HASH`) served `/ready` and `/addresses/{a}/balance` from the Rust-written DB.
- **Ordinary PQ spends** (Linux x86_64 `pq_pay`, sha256 `62d06e57…3a85`, `linux/amd64` against `host.docker.internal:37010`), each with a 3,739-byte signature script: pay1 key0→key1 1,234,567,891, txid `64392290…1acf`; pay2 key1→key2 1,000,000,000, txid `13ac3a0d…9713` (spends pay1:0); pay3 key2→key3 400,000,000, txid `8ba15fa0…d5c9` (spends pay2:0).

| Stage | chain / accepted / UTXO / mapping / address_tx (oracle = SQL) | Result |
|---|---|---|
| `spends` (pay1, pay2) | 191 / 193 / 191 / 194 / 195 | **all IDENTICAL**; `index_incomplete_reason` ""; `/ready` **ready**, all 7 checks ok incl. `capabilities: ok`; capabilities complete/indexed/`full_history_to_checkpoint: true`; REST balance key2 1,000,000,000 |
| `outage` (after two DB outages, below) | 378 / 380 / 378 / 381 / 382 | **all IDENTICAL**; `/ready` ready again |
| `accepted` (B stopped; pay3 mined on A) | 394 / 397 / 395 / 399 / 401 | **all IDENTICAL**; pay3 accepted |
| `removed` (B mined 40 s alone on p2p 37022, then reconnected; A reorganized onto B's branch; 2 tips) | 418 / 420 / oracle 446, SQL 447 / 424 / 422 | One UTXO line, the same exception as I3 and Python `test_live_reorg.py` (`removed`): the index keeps key2's pay2:0 (1,000,000,000); the node shows it spent only by pay3 in the virtual tail. pay3 is stored unaccepted. Everything else IDENTICAL. The reorg ran through the real path: `Applied 5 chain blocks (17 transactions unaccepted, 5 accepted)` |
| `reaccepted` (A mined 12 s more) | 430 / 433 / 447 / 436 / 437 | **all IDENTICAL**; pay3 re-accepted at `5e2a7aad…`; `/ready` ready; REST balances key1 234,467,891, key2 599,900,000, key3 400,000,000 (the `pq_pay` change/amounts) |

- **Raw re-fetch loop gone.** At the idle tip (miner paused): 0 raw stores in 45 s (I3: one block every ~6 s). After the reorg, with A's old branch in the sink's anticone (2 tips confirmed by the oracle): 0 raw stores in 40 s (I3: the same ~50 blocks every poll for ~35 s). After a restart: one re-observation of the cursor block (`Stored 1 blocks (1 re-fetched)`), then nothing for 40 s.
- **Transient DB outage survived without process exit.** (1) `docker stop` of the postgres container for 25 s with the miner running: pool acquires waited (up to 28 s, below the 30 s acquire timeout); the mapper's next commit was refused as "writer session ended", and `The writer lock session 5422 ended; holding the indexer writer lock again (session 33)`. (2) 50 s outage: the mapper and the raw loop hit `pool timed out`, logged `Raw ingestion stopped on a transient database error …; staged blocks are fetched again from the durable cursor`, the lock was taken again (session 34), ingestion and acceptance resumed. The process stayed alive throughout (checked during and after each outage), and the `outage` stage compared identical. No acceptance-unit failure was logged in these two outages: its acquires were waiting when the database returned; its retry path is covered by the PG tests only.
- **SIGTERM** (node up): `The raw loop stopped: the staged blocks are stored.`, `Shutdown complete.` in 0.1 s; again after the restart. The restart began at `Start hash` = the durable cursor. The exit code itself was not captured (the process was started detached); the log shows the clean path.
- **Cleanup.** Nodes, miners, API, indexer, scratch appdirs and the DB container were removed; no listener left on 37010–37022 or 18080; the oracle example was deleted and `git status` was clean.

### I4 totals

| Increment | Commit | Implementation (nonblank +/−) | Tests (+/−) |
|---|---|---:|---:|
| I3 follow-up (transient vs invariant, upstream removal) | `5b9cbe8f` | +414 / −808 | +231 / −9 |
| I3 question 3 (raw re-fetch loop) | `2998c3f8` | +61 / −10 | +105 / 0 |
| I4.1 mapper + I4.2 lifecycle | `5df2829a` | +317 / −12 | +526 / −6 |
| **I4** (`git diff 80fb9294 5df2829a`) | | **+792 / −830** | **+862 / −15** |

The implementation adds are inside the plan envelope (550–1,000) including the two I3 follow-ups; I4 proper is +317. Tests are counted apart, as I0.6 does for I6. No manifest or lockfile change.

**Deviations from Python, recorded:**
1. A transient failure of the raw unit, a coverage write or the mapper is retried after a bounded backoff from the durable state; Python crashed the process on a raw/DB error (only acceptance logged and retried) and crashed the mapper thread after three retries. Invariant violations still end the process nonzero.
2. After the writer lock session ended with nobody else holding the lock (a database restart), the writer takes the lock again on a new session. Python's `check_writer_lock` refused every later write ("its database session ended") and the process stopped writing (raw crashed). A lock held by another session of the database stays ownership loss (exit).
3. The raw walk does not hand out blocks it stored itself in the same walk, and a page with nothing new is an idle poll. Python re-stages and re-stores them (9 commits in 21 polls on the live shape). Only commit counts and timing differ; stored rows are identical.
4. The mapper reads its counters from the database every pass (Python read them once and kept them in memory). An unparsable stored unresolved-id list is rebuilt from all passed inputs; Python's `json.loads` of a count-only value such as `"3"` returns an int and its next SQL would fail.
5. The mapper's insert counts are `rows_affected` (Python counted `RETURNING` rows); same numbers.

**NOT RUN / not claimed:**
- Linux x86_64 and the pinned 1.96.0 toolchain (host 1.98.1 only).
- A live acceptance-unit transient failure (the two outages hit the mapper and the raw loop; acceptance waited in its acquire). Covered by the PG tests only.
- A live removal-only answer / A4 recovery (the live reorg again produced removed-plus-added answers); a live payload contradiction; a live header-only block; a live getBlocks error response with failover.
- A live unresolved/overflow mapping state (the controlled chain had no spend of an unstored output); covered by the PG tests.
- Python and Rust writers on separate DBs over the same chain (G3/I6): the oracle compares the Rust DB with the node and with the Go API only.
- The mapper's 10 s stop bound under a long pass (passes were milliseconds); `ConsensusInTransitionalIbdState`; throughput (G6); the final refresh against the squash-merged #55.
- Python tests still not ported: `test_anticone_order_and_tip_lag_never_report_a_gap` and `test_restart_during_cutover_and_duplicate_overlap` (simulated-clock `run_indexer`), the chain-switch part of `test_acceptance_change_during_backfill`, `test_stealth_row_observed_after_acceptance_takes_selected_chain_state` (D3), `test_source_replaced_while_a_batch_is_in_flight` / `test_failover_never_mixes_chains_or_resets_the_cursor` (by construction, as in I3).

**Left for I5 (owner question 4, not overlapping I4):** `indexer/src/web/*` (unspawned since I1.1) and the two `select_*_details` client methods it uses; `cli` prune/`--ignore-self-sends` fields and `KaspaDbMapper::is_self_send_*`; `checkpoint.rs`; now-unused manifest dependencies (`rand` in the database crate, `tokio-cron-scheduler`, `moka`, `crossbeam-queue` and the web stack in the indexer crate). Removing them changes the nested lockfile, so they go with the I5 build work.

**Open for the owner:**
1. Deviation 2: re-taking the writer lock after its session ended (nobody else holding it) is what lets the process survive a postgres restart. Is that an acceptable reading of "fence/ownership loss is an invariant violation"? The alternative is to exit on any lock-session end, which makes every database restart an outage.
2. The retry has no attempt limit (backoff capped at 30 s), so a database that never returns leaves the process alive but not writing, with readiness served from the last committed state. Should there be a ceiling after which it exits, or is an alert on the log enough?
3. The walk's memory of stored blocks is bounded at 50,000 hashes (about 3 MB). Is that bound acceptable, or should it be tied to the mergeset/anticone size of the profile?
4. The transient SQLSTATE list (classes 08 and 53, 40001, 40P01, 55P03, 57014, 57P01–57P03, plus I/O and pool timeout) is a judgment. Is anything to be moved between the classes (for example, should 53xxx disk-full be fatal)?

## I5 implementation receipt (I5.1, I5.2, review fixes; I5 integration pending on #55)

**Owner decisions, 14 December 2026.**
- I5 starts now, without waiting for #55 to merge (same D1 override as I1–I4).
- I4 questions resolved: (1) re-taking the writer lock after its session ended with nobody else holding it is accepted (epoch fence, cache reset and binding re-check in `c40a7ad5`); (2) retries stay unbounded (30 s cap), because `pilot.sh` does not restart the indexer. Every retry is logged with its reason (raw: "Raw ingestion stopped on a transient database error (…)"; acceptance: "An acceptance pass failed on a transient database error (…)"; mapper: "An address mapping pass failed …"; lock recovery: "The database is still unavailable (…); next attempt in …"). The live run below shows readiness reflecting a source outage (`/ready` 503, reason `source_unavailable`, 30 of 30 samples). A database outage makes `/ready` itself fail, because it reads the same database. (3) The 50,000-block walk memory bound is accepted. (4) The transient SQLSTATE list is accepted, disk-full (53xxx) included.
- Earlier decisions still apply: `ADDRESS_PROFILE` is required by the Rust writer and is passed through `run.sh`/`integrated.sh`/`release.py` in the pending integration diff below; `ENABLE_STEALTH_INDEXING` must be explicitly false (D3 still open).

**Where I5 lands (plan §1.1).** The plan keeps one implementation PR on the reconciled master and allows "no competing edit on Artem's branch or product integration based on unfinished changes". Every launch, release and test consumer of the Python writer is on #55 only (`services/release-bundle/**`, `integrated.sh`), or is changed there substantially (`run.sh` +368 lines, Compose, `services-live-chain.yml`, `services-python.yml`). So I5 on `feat/rust-indexer` is limited to the nested workspace, plus one CI job in the existing Services Python workflow (prescribed by §5.2 and the test-ledger entrypoint row F55). The integration diff against #55 was written and run (tests and the live run below) in a scratch worktree, and is recorded as a pending step (§ Pending integration diff).

**Baseline refresh (#55).** Consumers inventoried at #55 `befb5a13`, then re-checked at `b73dbfea` and `7e3ff1a3` (head when this receipt was written):
- writer launches: `main.py` in `RUNBOOK.md` (start-indexer, resume-restored), `pilot.sh` (`cmd_start`), `run.sh` (7×), `integrated.sh` (3×), both Python Dockerfiles, `Procfile`, Compose `db-filler`;
- schema range: `release.py::schema_from_source` (Python `require_schema`);
- read-only probes kept in Python: `preflight.py` (`KaspadClient`), `tests.live_check`, `dbsession` SQL helpers in the scripts, `pilot_wallet.py`/`wallet_demo.py`;
- log markers read by scripts: `Indexer loop ready.`, `Node has the expected genesis`, `Refusing kaspad …: not on the indexed chain`, `No usable kaspad: {…}`, `No verified synced indexed node yet`, `Verified kaspad source available again; resuming from cursor`, `Shutdown complete`, `Start hash:`.
#55 also landed matching Python fixes during I5 (`8e1fadca` acceptance failover, `b73dbfea` owed raw body, `7e3ff1a3` behind source and `acceptance_reorg_pending`). The Rust fixes below were aligned with them.

### Commits (all signed, pushed to `feat/rust-indexer`)

| Commit | Slice / review | Implementation (nonblank +/−) | Tests (+/−) | Other |
|---|---|---:|---:|---|
| `3c663181` | I5.1 build identity (F53/D4), schema seam, removals | +21 / −1,291 | +41 / −10 | lock +27/−889; manifests +1/−44; UPSTREAM.md +14/−1 |
| `b7d50c15` | P1 4915054214 raw-body failover | +83 / −10 | +90 / 0 | |
| `1d07634b` | P1 4915145227 pending reorg not ready | +6 / −3 | +36 / −7 | |
| `276d73e6` | P2 4915100562 inclusive getBlocks page | +10 / 0 | +91 / −27 | |
| `f1d2bcde` | P1 4915559065 only the missing body discharges a gap | +22 / −12 | +41 / 0 | |
| `4eb77337` | P1 4915605077 behind source with the cursor header | +43 / −7 | +38 / 0 | |
| `30b3ffbd` | P2 4915100573 acceptance rotation on IBD refusal | +45 / −2 | +80 / −2 | |
| `b92c33b1` | I5.2 operator log markers | +18 / −4 | +23 / −4 | |
| `9f9dc2ae` | CI: nested workspace job | | | workflow +47 |
| `fa72beb0` | 4915145227 follow-up: `acceptance_reorg_pending` (#55 string) | +5 / −1 | +6 / −6 | |
| `3fd34241` | 4915559065 follow-up: owed body across restart (#55 parity) | +57 / −17 | +59 / 0 | |
| `95e5bf97` | test robustness (wake-up test) | | +6 / 0 | |
| `f3cf6bdf` | I5.2 resume cursor marker | +3 / −1 | | |
| **Total** `820bced5..f3cf6bdf` | | **+288 / −1,323** | **+504 / −49** | |

LOC is measured by `git diff -U0`, nonblank lines; `#[cfg(test)]` modules in `src/` are counted as tests. I5 proper (I5.1 + I5.2 + CI) is +42 implementation lines on this branch. The review fixes are +246. The pending integration diff adds 78/−35 lines in 10 #55 files. Together that is about 370 added lines, inside the plan envelope (450–850) with margin for I5.3 corrections.

### I5.1 Build/release seam (Rust side)

- **F53 / D4 build identity: decided as "replace with the Qaspa source/build receipt".** `cli/build.rs` (vergen-git2) is removed, and so are `VERGEN_GIT_*`. `--version` prints `simply-kaspa-indexer v2.3.1-beta1 (upstream 5e7ffb7e), Qaspa adaptation; build identity: release manifest`. The identity of an installed binary is the release manifest (source commit and tree) plus the binary's sha256 in `artifact-inputs.sha256`. The build needs no `.git`: the Linux build below ran from a `git archive` export (`NO_GIT_METADATA=1`).
- **Schema range seam:** `database/src/client.rs::SCHEMA_VERSIONS` stays the single literal declaration. The pending `release.py::schema_from_source` reads it instead of Python `require_schema`. The test `the_declared_schema_range_is_the_release_seam_and_covers_the_newest_goose_migration` pins its form and checks that it covers the newest Goose migration (mutations: range `3..=3`, or an added `005_*.sql`, fail it).
- **Removed** (receipt "Left for I5" list; dispositions in `UPSTREAM.md` § Removed upstream paths): `indexer/src/web/**` (U12, unspawned since I1.1), `select_*_details` and `models/query/**`, `checkpoint.rs`, `models/var.rs`, the orphan `models/subnetwork.rs`, the self-send filter (`is_self_send_*`), the cli prune/enable/disable/exclude types, and the upstream tuning flags nothing read (`--cache-ttl/-t`, `--block-interval`, `--vcp-interval`, `--vcp-window`; they are now refused, test extended).
- **Nested lockfile:** 84 packages removed and none added (rand, tokio-cron-scheduler, moka, crossbeam-queue, vergen-git2, the axum/tower-http/utoipa/swagger stack, sysinfo, …). The kaspa-\* path crates are unchanged. Root `Cargo.toml`/`Cargo.lock` are untouched.
- **D5 toolchain:** the nested `rust-toolchain.toml` stays at 1.96.0. The CI job and the pending release/live workflows install 1.96.0 next to the root's 1.93.0 pin. `release.py build` checks that the indexer's rustc equals its pin and records it in `toolchain.txt` (`indexer: rustc …`). The lock is not aligned with the root (D5 alignment stays optional).

### I5.2 Launch/diagnostic consumers (Rust side)

The Python writer's operator markers are kept, so the #55 assertions stay unchanged (plan §5.2: "preserve … log/readiness markers or update their consumers atomically"): `Indexer loop ready.`, `Node has the expected genesis <hash>.`, `Refusing kaspad <host>: not on the indexed chain (…)`, `No usable kaspad: {'host:port': 'state', …}`, `No verified synced indexed node yet (…). Waiting...`, and `… resuming from cursor <hash>`. Tests: `no_usable` format (unit, mutation-checked), and the binary startup test asserts the wait/summary lines and that no loop marker appears without a verified node. The loop-ready, genesis and resume markers are verified by the live run.

### Review fixes during I5 (Iliya, #98)

| Review | Commit(s) | Fix | Regression (real PostgreSQL unless noted) | Mutation / pre-fix |
|---|---|---|---|---|
| P1 4915054214 | `b7d50c15` | Before a gap stands, the page is asked of every other verified endpoint once (`RawSource::page_elsewhere`, `KaspadManager::admit_other` = the pool's admission, outside the pool) | A header-only + B full → blocks and exact appearances stored, no gap; all header-only → gap, low unchanged | without the call: A-incomplete/B-complete test fails |
| P1 4915559065 | `f1d2bcde`, `3fd34241` | Only the missing block's own full body discharges it. The body is substituted into A's page, or the page of an endpoint that lists it is used when A omits an owed block. Owed hashes persist in the walk and are reloaded from `raw_body_unavailable_block` after a restart (#55 b73dbfea/7e3ff1a3 parity) | B complete page omitting X → gap kept, X's appearances not lost; restart + A's own page omitting X → nothing stored, low stays; X's body → exact appearances, key cleared | fails on `1d07634b` (blocks 1 and 5 stored); without the restart reload it fails |
| P1 4915145227 | `1d07634b`, `fa72beb0` | A removed cursor with no applicable prefix is not ready: `acceptance_reorg_pending` (added blocks not stored) / `acceptance_data_incomplete` (nothing added), the #55 strings; cleared by the replacement prefix or a flip-back | conflicting-spend reorg to unfetched B4b: state unchanged, `index_incomplete_reason` set, reconciliation = clean replay; busy-tip lag unchanged | restoring `accepted.is_empty()` fails 3 tests |
| P1 4915605077 | `4eb77337` | Identity (served cursor header) and position are separate: processed sink DAA < cursor DAA → lagging even with the header served; `still_eligible` re-checks on every pool reuse (`recycle`) | (unit, kaspad) A with the cursor served (also header-only, reporting synced) and sink behind → lagging; B → admitted; a reorged sink at the cursor's DAA → admitted; a pooled connection that falls behind → refused | returning Ok on the served path fails |
| P2 4915100562 | `276d73e6` | getBlocks page must start with low and name each block once; otherwise a lost source (no idle, no continuation) | walk: 4 malformed shapes; PG: 3 shapes → no row, counts and vars unchanged | without the checks both fail |
| P2 4915100573 | `30b3ffbd` | V2 transitional-IBD refusal → retire and rotate (bounded `with_failover`); deterministic errors returned at once; all refused → node answer `acceptance_rpc_unavailable`, never an empty delta | unit (real `RpcError` wire conversion); PG: A refuses, B serves → applied once = clean replay; all refuse → 3 attempts, no change; deterministic error → 1 attempt | classification or final-refusal conversion removed → fails |

Reply drafts (not posted): `reply98-bodyfailover.md` and `reply98-p2.md` in the session scratchpad.

### Results

Exact-head runs, macOS arm64, rustc 1.98.1 (host), disposable `postgres:15-alpine` (loopback 55432, then a second one on 55433 with `fsync=off`, both removed afterwards), `cargo test --workspace --no-fail-fast -- --include-ignored`:

| Head | Passed | Failed | Note |
|---|---:|---:|---|
| `3c663181` | 137 | 0 | |
| `b7d50c15` | 139 | 0 | a first run failed once in the timing-based `accept_loop` wake-up test under load (passed 3/3 alone) |
| `1d07634b` | 140 | 0 | tree before a formatting-only rustfmt of accept.rs |
| `276d73e6` | 141 | 1 | the same wake-up timing test; `accept_loop` alone 5/5 |
| `f1d2bcde` | 143 | 0 | |
| `4eb77337` | 145 | 0 | |
| `30b3ffbd` | 147 | 0 | then a test-only clippy fix; `accept` alone 26 passed |
| `b92c33b1` | 148 | 0 | |
| `fa72beb0` | 147 | 1 | the wake-up timing test, fixed in `95e5bf97` |
| `3fd34241`+`95e5bf97` | 149 | 0 | |
| `f3cf6bdf` | 149 | 0 | final head |

Plain `cargo test --workspace` without a DB runs only the non-DB tests; ignored tests are never counted above. `cargo clippy --workspace --all-targets`: 0 warnings at every head. rustfmt was applied only to changed files.

**Linux x86_64 / rustc 1.96.0** (`rust:1.96.0-bookworm`, `--platform linux/amd64` under Rosetta, source = `git archive` export without `.git`):
- `9f9dc2ae`: `cargo metadata --locked` OK; locked release build PASS in 13m 12s, ELF x86-64 PIE stripped, 10,227,912 B, sha256 `f7621412610c4d0e208f4e2023018375b8c6605f12762afbda58b3a027e1df88`, `--version` as above. Tests (fail-fast) stopped in `accept_loop` on the timing flake (42 passed, 1 failed), which was fixed later. Clippy NOT RUN there (component missing in the image).
- `f3cf6bdf` (final head): rustc 1.96.0 (ac68faa20 2026-05-25), x86_64; `cargo metadata --locked` OK; locked release build **PASS** in 10m 08s, ELF x86-64 PIE stripped, 10,254,240 B, sha256 `e5505a0af4c43991f1592c3fd885a7113ac582390d0c079fabfa2af676d106da`, `--version` as above; `cargo clippy --locked --workspace --all-targets -- -D warnings` **PASS**; `cargo test --locked --workspace --no-fail-fast -- --include-ignored` against PostgreSQL 15 (host container) **149 passed, 0 failed, 0 ignored**. Not bit-reproducible: not compared with a second build.

**CI:** the new `indexer-rust` job is pushed. Its first result is whatever GitHub reports for the pushed heads; it is not claimed here.

### Live run (I5), macOS arm64, 14 December — the packaged invocation through #55's own harness

Setup: #55 `b73dbfea` in a scratch worktree, with `services/indexer/rust` from `9f9dc2ae` overlaid (a simulated merge) and the pending integration diff applied. The script was `services/e2e-tests/live-chain/run.sh`, unchanged except for the diff below. It used `kaspad --pq-devnet` and `miner-agent` with real PoW, a disposable PostgreSQL, `api migrate`, the Go API and #55's independent oracle (`tests/test_live_node.py` node vs SQL, `tests/test_live_api.py`). The writer was `INDEXER_BIN` = release build of the `f3cf6bdf` tree (macOS arm64, rustc 1.98.1, built from the working tree just before that commit, same content; sha256 `2c9ccc3fb433cbb1c7e55d549f41285d5308ba2595892a77a8ab6601f143c6ad`). The money phase (`PQ_PAY_BIN`) and the browser were not set.

Result of the fourth attempt: **`== PASS`, exit 0.**
- clean backfill + graceful stop: node/SQL oracle 1 passed; API (`/ready`, balance, UTXOs, transaction, wrong configured genesis, wrong live node) 12 passed; restart, SIGKILL, restart: node/SQL comparison equal (1 passed);
- wrong `EXPECTED_GENESIS_HASH` refused (exit 1), DB and cursor unchanged, no node contact;
- stored network renamed: `Refusing kaspad …: not on the indexed chain` once, `/ready` 503, SIGTERM exits, DB unchanged;
- busy chain, 2 miners at target-bps 10: 1,686 blocks in ~90 s (18.7 blocks/s); `/ready` ready in 176/176 samples;
- node stopped while mining: `/ready` not ready 30/30 (`source_unavailable`), indexer and API kept running; node restart: ready again 6 s later, 88/88 ready; resumed from the stored cursor `4d182ff0…`, re-fetched 2 stored blocks (2 at or after the cursor), cursor DAA 1658 → 2646, blocks 1661 → 2649; graceful shutdown; final node/SQL comparison 1 passed.
- Attempts 1–3 failed on harness expectations, not on the index. (1, 2) The Rust writer refuses a non-profile `EXPECTED_GENESIS_HASH` from its configuration before it reads the DB (Python failed later, on the stored binding), and the regex did not match the parentheses in that message; `run.sh` now asserts the Rust refusal literally. (3) The resume marker had no cursor; fixed in `f3cf6bdf`.
- Cleanup: node, miners, API and indexer processes stopped by `run.sh`'s trap; no listener on 36610–36632/38080–38084 afterwards; the scratch DB containers were removed at the end of the session.

### Pending integration diff (apply on #55's merged tree; not on this branch)

Files: `release.py` (component `qaspa-indexer` = `services/bin/qaspa-indexer` from the nested workspace's target dir, Cargo.lock in LOCKFILES, `ADDRESS_PROFILE` and `ENABLE_STEALTH_INDEXING` for the indexer, schema range from Rust `SCHEMA_VERSIONS`, indexer rustc pin check and `toolchain.txt` line, limitation text), `test_release.py`/`test_pilot.py` (fixture and lock-id check of the Rust writer), `README.md`, `RUNBOOK.md` and `pilot.sh` (writer = `services/bin/qaspa-indexer`), `run.sh`/`integrated.sh` (`INDEXER_BIN`, `ADDRESS_PROFILE`, `--log-no-color`, the Rust genesis refusal), `services-live-chain.yml`/`services-release-bundle.yml` (1.96.0 toolchain, build and `INDEXER_BIN`).

Checked on the patched #55 tree: release-bundle unit tests, 102 ran, **62 passed, 40 skipped** (Linux-only / `flock` / PG-tool cases; the skips are not passes); `bash -n` on both scripts; workflow YAML parse; the live run above. NOT RUN: `release.py build` (full sealed build), `integrated.sh`, the release workflow, `pilot.sh` start/restore with the bundled binary.

<details><summary>Exact diff against #55 b73dbfea + the Rust tree (78 insertions, 35 deletions)</summary>

```diff
diff --git a/.github/workflows/services-live-chain.yml b/.github/workflows/services-live-chain.yml
index e65c2f8b..3e034f4f 100644
--- a/.github/workflows/services-live-chain.yml
+++ b/.github/workflows/services-live-chain.yml
@@ -148,11 +148,15 @@ jobs:
           set -euo pipefail
           cargo build --release --locked -p kaspad -p miner-agent --bin kaspad --bin miner-agent
           cargo build --release --locked -p kaspa-testing-integration --example pq_pay
+          rustup toolchain install 1.96.0 --profile minimal   # services/indexer/rust/rust-toolchain.toml
+          (cd services/indexer/rust && cargo build --release --locked -p simply-kaspa-indexer)
+          indexer_bin="$(cd services/indexer/rust && cargo metadata --locked --no-deps --format-version 1 | python -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')/release/simply-kaspa-indexer"
           target_dir="$(cargo metadata --locked --no-deps --format-version 1 | python -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')"
           {
             echo "KASPAD_BIN=$target_dir/release/kaspad"
             echo "MINER_BIN=$target_dir/release/miner-agent"
             echo "PQ_PAY_BIN=$target_dir/release/examples/pq_pay"
+            echo "INDEXER_BIN=$indexer_bin"
             echo "PYTHON=$(command -v python)"
             echo "RUN_BROWSER=1"
           } >> "$GITHUB_ENV"
@@ -373,11 +377,15 @@ jobs:
           # one target directory: the sibling tree reuses the dependency builds
           (cd "$wallet_src" && CARGO_TARGET_DIR="$target_dir" cargo build --release --locked -p kaspa-cli --bin kaspa-cli)
           mkdir -p "$RUNNER_TEMP/bin"
-          cp "$target_dir/release/kaspad" "$target_dir/release/miner-agent" "$target_dir/release/kaspa-cli" "$RUNNER_TEMP/bin/"
+          rustup toolchain install 1.96.0 --profile minimal   # services/indexer/rust/rust-toolchain.toml
+          (cd services/indexer/rust && cargo build --release --locked -p simply-kaspa-indexer)
+          indexer_bin="$(cd services/indexer/rust && cargo metadata --locked --no-deps --format-version 1 | python -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')/release/simply-kaspa-indexer"
+          cp "$target_dir/release/kaspad" "$target_dir/release/miner-agent" "$target_dir/release/kaspa-cli" "$indexer_bin" "$RUNNER_TEMP/bin/"
           {
             echo "KASPAD_BIN=$RUNNER_TEMP/bin/kaspad"
             echo "MINER_BIN=$RUNNER_TEMP/bin/miner-agent"
             echo "CLI_LINUX_BIN=$RUNNER_TEMP/bin/kaspa-cli"
+            echo "INDEXER_BIN=$RUNNER_TEMP/bin/simply-kaspa-indexer"
             echo "WALLET_E2E=$GITHUB_WORKSPACE/$wallet_src/wallet/e2e"
             echo "PYTHON=$(command -v python)"
           } >> "$GITHUB_ENV"
diff --git a/.github/workflows/services-release-bundle.yml b/.github/workflows/services-release-bundle.yml
index eede1f21..a45a1470 100644
--- a/.github/workflows/services-release-bundle.yml
+++ b/.github/workflows/services-release-bundle.yml
@@ -48,6 +48,8 @@ jobs:
           version: '27.1'
           repo-token: ${{ secrets.GITHUB_TOKEN }}
       - uses: dtolnay/rust-toolchain@1.93.0
+      # the indexer's nested workspace pins its own toolchain (services/indexer/rust/rust-toolchain.toml)
+      - run: rustup toolchain install 1.96.0 --profile minimal
       - uses: actions/setup-go@v5
         with:
           go-version-file: services/api/go.mod
@@ -169,6 +171,8 @@ jobs:
           version: '27.1'
           repo-token: ${{ secrets.GITHUB_TOKEN }}
       - uses: dtolnay/rust-toolchain@1.93.0
+      # the indexer's nested workspace pins its own toolchain (services/indexer/rust/rust-toolchain.toml)
+      - run: rustup toolchain install 1.96.0 --profile minimal
       - uses: actions/setup-go@v5
         with:
           go-version-file: services/api/go.mod
diff --git a/services/e2e-tests/live-chain/integrated.sh b/services/e2e-tests/live-chain/integrated.sh
index 516c2f8a..4d40015f 100755
--- a/services/e2e-tests/live-chain/integrated.sh
+++ b/services/e2e-tests/live-chain/integrated.sh
@@ -26,6 +26,7 @@ live=$(cd "$(dirname "$0")" && pwd)
 services=$(cd "$live/../.." && pwd)
 repo=$(cd "$services/.." && pwd)
 : "${KASPAD_BIN:?}" "${MINER_BIN:?}" "${CLI_LINUX_BIN:?}" "${WALLET_E2E:?}" "${DATABASE_URL:?}" "${PYTHON:?}" "${EVIDENCE_DIR:?}"
+: "${INDEXER_BIN:?built Rust indexer (services/indexer/rust: cargo build --release --locked -p simply-kaspa-indexer)}"
 DATABASE_URL=${DATABASE_URL%%\?*}
 [[ "$DATABASE_URL" =~ ^postgres(ql)?://[^/]+/[A-Za-z0-9_]+_test$ ]] \
     || { echo "DATABASE_URL must be postgresql://host/<name>_test without a query string" >&2; exit 2; }
@@ -223,11 +224,11 @@ advanced() { [ "$(lc dag "$NODE_GRPC" | cut -d' ' -f1)" -ge "$1" ]; }
 use_db() { # url: the database the indexer, checks and browser phase use from now on
     db_url=$1
     indexer_env=(env KASPAD_HOST_1="127.0.0.1:$A_RPC" KASPAD_HOST_2="127.0.0.1:$B_RPC" KASPAD_HOST_3="127.0.0.1:$C_RPC"
-        ENABLE_STEALTH_INDEXING=false EXPECTED_GENESIS_HASH=$EXPECTED_GENESIS_HASH SQL_URI="$db_url")
+        ENABLE_STEALTH_INDEXING=false ADDRESS_PROFILE=pq-devnet-1 EXPECTED_GENESIS_HASH=$EXPECTED_GENESIS_HASH SQL_URI="$db_url")
 }
 use_db "$DATABASE_URL"
 start_indexer() {
-    (cd "$services/indexer" && exec "${indexer_env[@]}" "$PYTHON" main.py) >>"$work/indexer.log" 2>&1 &
+    (cd "$services/indexer" && exec "${indexer_env[@]}" "$INDEXER_BIN" --log-no-color) >>"$work/indexer.log" 2>&1 &
     indexer=$!
     pids+=($indexer)
 }
@@ -582,7 +583,7 @@ wrong_chain_refused() {
     local before after
     before=$(db_fingerprint "$RESTORED_URL")
     (cd "$services/indexer" && exec env KASPAD_HOST_1="127.0.0.1:$WRONG_RPC" ENABLE_STEALTH_INDEXING=false \
-        EXPECTED_GENESIS_HASH=$EXPECTED_GENESIS_HASH SQL_URI="$RESTORED_URL" "$PYTHON" main.py) >"$work/indexer-wrong.log" 2>&1 &
+        EXPECTED_GENESIS_HASH=$EXPECTED_GENESIS_HASH SQL_URI="$RESTORED_URL" ADDRESS_PROFILE=pq-devnet-1 "$INDEXER_BIN" --log-no-color) >"$work/indexer-wrong.log" 2>&1 &
     local p=$!
     pids+=($p)
     wait_for "$REFUSAL_DEADLINE" "indexer refuses the wrong-chain endpoint" \
@@ -619,7 +620,7 @@ start_indexer_on() { # log endpoint...: an indexer on the current database with
     local log=$1 i=1 e hosts=(); shift
     for e in "$@"; do hosts+=("KASPAD_HOST_$i=$e"); i=$((i + 1)); done
     (cd "$services/indexer" && exec env "${hosts[@]}" ENABLE_STEALTH_INDEXING=false \
-        EXPECTED_GENESIS_HASH=$EXPECTED_GENESIS_HASH SQL_URI="$db_url" "$PYTHON" main.py) >>"$work/$log" 2>&1 &
+        EXPECTED_GENESIS_HASH=$EXPECTED_GENESIS_HASH SQL_URI="$db_url" ADDRESS_PROFILE=pq-devnet-1 "$INDEXER_BIN" --log-no-color) >>"$work/$log" 2>&1 &
     indexer=$!
     pids+=($indexer)
 }
diff --git a/services/e2e-tests/live-chain/run.sh b/services/e2e-tests/live-chain/run.sh
index 660aebbe..0cc2a9f0 100755
--- a/services/e2e-tests/live-chain/run.sh
+++ b/services/e2e-tests/live-chain/run.sh
@@ -5,7 +5,9 @@
 # Required:
 #   KASPAD_BIN, MINER_BIN     built `kaspad` and `miner-agent` binaries
 #   DATABASE_URL              disposable PostgreSQL database; its name must end in _test (it is wiped)
-#   PYTHON                    python with services/indexer/requirements.txt and pytest installed
+#   PYTHON                    python with services/indexer/requirements.txt and pytest installed (probes and oracle)
+#   INDEXER_BIN               built Rust indexer (cargo build --release --locked -p simply-kaspa-indexer in
+#                             services/indexer/rust): the writer under test
 # Optional: MINE_SECONDS (default 40), RPC_PORT (default 26610), API_PORT (default 28080),
 #           PAYOUT_ADDRESS (default: corpus r1 key 0 address)
 #           PQ_PAY_BIN: built `pq_pay` example (cargo build --release -p kaspa-testing-integration --example pq_pay):
@@ -23,7 +25,7 @@ services=$(cd "$here/../.." && pwd)
 repo=$(cd "$services/.." && pwd)
 # LIVE_SCENARIO=integrated: the three-node wallet-CLI scenario with recovery (G7.5/G8); see integrated.sh for its inputs
 if [[ "${LIVE_SCENARIO:-}" == integrated ]]; then exec "$here/integrated.sh"; fi
-: "${KASPAD_BIN:?}" "${MINER_BIN:?}" "${DATABASE_URL:?}" "${PYTHON:?}"
+: "${KASPAD_BIN:?}" "${MINER_BIN:?}" "${DATABASE_URL:?}" "${PYTHON:?}" "${INDEXER_BIN:?}"
 MINE_SECONDS=${MINE_SECONDS:-40}
 RPC_PORT=${RPC_PORT:-26610}
 P2P_PORT=$((RPC_PORT + 1))
@@ -123,11 +125,11 @@ with engine.begin() as c: c.execute(text('DROP SCHEMA public CASCADE; CREATE SCH
     || { cat "$work/migrate.log"; exit 1; }
 
 indexer_env=(env KASPAD_HOST_1="127.0.0.1:$RPC_PORT" SQL_URI="$DATABASE_URL" ENABLE_STEALTH_INDEXING=false
-    EXPECTED_GENESIS_HASH=$EXPECTED_GENESIS_HASH)
+    ADDRESS_PROFILE=pq-devnet-1 EXPECTED_GENESIS_HASH=$EXPECTED_GENESIS_HASH)
 run_indexer_until_caught_up() { # stop signal: TERM (graceful, must exit in 30s) or KILL (crash)
     local stop=$1 log_start
     log_start=$(($(wc -c <"$work/indexer.log" 2>/dev/null || echo 0) + 1)) # this run's part of the appended log
-    (cd "$services/indexer" && exec "${indexer_env[@]}" "$PYTHON" main.py) >>"$work/indexer.log" 2>&1 &
+    (cd "$services/indexer" && exec "${indexer_env[@]}" "$INDEXER_BIN" --log-no-color) >>"$work/indexer.log" 2>&1 &
     local p=$!
     pids+=($p)
     (cd "$services/indexer" && "${indexer_env[@]}" INDEXER_LIVE_RPC="127.0.0.1:$RPC_PORT" \
@@ -246,14 +248,17 @@ echo "== indexer: refuses a configured genesis that differs from the index's sto
 wrong_genesis=$(printf '0%.0s' {1..64})
 before=$(db_state)
 status=0
-(cd "$services/indexer" && exec "${indexer_env[@]}" EXPECTED_GENESIS_HASH=$wrong_genesis "$PYTHON" main.py) \
+(cd "$services/indexer" && exec "${indexer_env[@]}" EXPECTED_GENESIS_HASH=$wrong_genesis "$INDEXER_BIN" --log-no-color) \
     >"$work/indexer-genesis.log" 2>&1 || status=$?
 [ "$status" != 0 ] || { echo "indexer accepted a configured genesis other than the stored one" >&2; exit 1; }
-genesis_refusal="RuntimeError: The index is bound to expected Genesis $EXPECTED_GENESIS_HASH, EXPECTED_GENESIS_HASH is $wrong_genesis"
-grep -qxF "$genesis_refusal" "$work/indexer-genesis.log" \
+# The Rust writer refuses this configuration before it reads the index: EXPECTED_GENESIS_HASH must be the genesis of the
+# trusted ADDRESS_PROFILE (settings.rs). Its stored-binding refusal (vars.rs verify_expected_genesis) is covered by the
+# writer's PostgreSQL tests (startup.rs test_a_refused_start_mutates_nothing_before_the_binding_is_checked).
+genesis_refusal="Refusing to start: EXPECTED_GENESIS_HASH $wrong_genesis is not the genesis of profile pq-devnet-1 ($EXPECTED_GENESIS_HASH)"
+# the whole message ends an ERROR line (literal match: it contains parentheses)
+awk -v m="ERROR] $genesis_refusal" 'substr($0, length($0) - length(m) + 1) == m { found = 1 } END { exit !found }' \
+    "$work/indexer-genesis.log" \
     || { echo "expected exactly: $genesis_refusal" >&2; tail -20 "$work/indexer-genesis.log"; exit 1; }
-grep -q 'in verify_expected_genesis' "$work/indexer-genesis.log" \
-    || { echo "refusal did not come from KeyValueStore.verify_expected_genesis" >&2; exit 1; }
 if grep -E 'Node has the expected genesis|Refusing kaspad|Indexer loop ready|Start hash:' "$work/indexer-genesis.log"; then
     echo "the refused configuration reached a node or the indexing loop" >&2; exit 1
 fi
@@ -274,7 +279,7 @@ set_network() {
 }
 network=$(set_network kaspa-othernet)
 before=$(db_fingerprint)
-(cd "$services/indexer" && exec "${indexer_env[@]}" "$PYTHON" main.py) >"$work/indexer-other.log" 2>&1 &
+(cd "$services/indexer" && exec "${indexer_env[@]}" "$INDEXER_BIN" --log-no-color) >"$work/indexer-other.log" 2>&1 &
 other=$!
 pids+=($other)
 wait_for 60 "refusal" grep -q "Refusing kaspad 127.0.0.1:$RPC_PORT: not on the indexed chain" "$work/indexer-other.log" \
@@ -300,7 +305,7 @@ if [[ -z "$h4_receipt" ]]; then
     BUSY_BPS=${BUSY_BPS:-10}
     echo "== busy chain: two miners at target-bps $BUSY_BPS; /ready while mining; node restart under indexer and API"
     busy_start=$(($(wc -c <"$work/indexer.log") + 1))
-    (cd "$services/indexer" && exec "${indexer_env[@]}" "$PYTHON" main.py) >>"$work/indexer.log" 2>&1 &
+    (cd "$services/indexer" && exec "${indexer_env[@]}" "$INDEXER_BIN" --log-no-color) >>"$work/indexer.log" 2>&1 &
     busy_indexer=$!
     pids+=($busy_indexer)
     wait_for 120 "/ready before busy mining" curl -fsS "http://127.0.0.1:$API_PORT/ready" \
@@ -446,7 +451,7 @@ if [[ -z "$h4_receipt" && -n "${PQ_PAY_BIN:-}" ]]; then
     echo "== money: PQ payment key0 -> key1 with change, key1 spends it -> key2; miner and indexer running"
     corpus() { python3 -c "import json,sys;print(json.load(open('$repo/testing/fixtures/pq_payment_v1.json'))['keys'][$1]['$2'])"; }
     [[ "$PAYOUT_ADDRESS" == "$(corpus 0 address)" ]] || { echo "money phase needs the corpus key-0 payout" >&2; exit 1; }
-    (cd "$services/indexer" && exec "${indexer_env[@]}" "$PYTHON" main.py) >>"$work/indexer.log" 2>&1 &
+    (cd "$services/indexer" && exec "${indexer_env[@]}" "$INDEXER_BIN" --log-no-color) >>"$work/indexer.log" 2>&1 &
     live_indexer=$!
     pids+=($live_indexer)
     "$MINER_BIN" --node-url "grpc://127.0.0.1:$RPC_PORT" --payout-address "$PAYOUT_ADDRESS" --threads 2 \
@@ -534,7 +539,7 @@ fi
 
 if [[ "${RUN_BROWSER:-}" == 1 ]]; then
     echo "== browser: socket server, two explorers, Chromium; mining resumes while the page is open"
-    (cd "$services/indexer" && exec "${indexer_env[@]}" "$PYTHON" main.py) >>"$work/indexer.log" 2>&1 &
+    (cd "$services/indexer" && exec "${indexer_env[@]}" "$INDEXER_BIN" --log-no-color) >>"$work/indexer.log" 2>&1 &
     pids+=($!)
     [ -n "$socket_container" ] || start_socket_server "$RPC_PORT"
     start_explorer 5174 "$API_PORT"
diff --git a/services/release-bundle/README.md b/services/release-bundle/README.md
index b0624733..288e9ace 100644
--- a/services/release-bundle/README.md
+++ b/services/release-bundle/README.md
@@ -27,8 +27,8 @@ not a version registry:
   the profile data directory comes from `Args::data_network_name` (`kaspad/src/args.rs`). The profile digest is SHA-256 over
   `genesis.json` and the digests of the genesis reference, `genesis.rs`, `params.rs`, `daemon.rs` and `args.rs`.
 - PostgreSQL schema: newest goose migration in `services/api/db/migrations` (bundled as
-  `services/migrations/`), with the supported ranges of the indexer writer (`dbsession.require_schema`
-  min/max) and the API reader (`ready.go` `requiredSchemaVersion`..`knownSchemaVersion`); `verify` rejects a bundle
+  `services/migrations/`), with the supported ranges of the indexer writer (Rust `SCHEMA_VERSIONS` in
+  `services/indexer/rust/database/src/client.rs`) and the API reader (`ready.go` `requiredSchemaVersion`..`knownSchemaVersion`); `verify` rejects a bundle
   whose schema lies outside either range. This is local storage compatibility, separate from
   consensus/relay compatibility.
 - Lockfiles, PQ spec/corpus: digests in `source-inputs.sha256`.
diff --git a/services/release-bundle/RUNBOOK.md b/services/release-bundle/RUNBOOK.md
index 43060a64..22be1d24 100644
--- a/services/release-bundle/RUNBOOK.md
+++ b/services/release-bundle/RUNBOOK.md
@@ -233,7 +233,7 @@ psql "$DATABASE_URL" -tAc 'SELECT max(version_id) FROM goose_db_version WHERE is
 ```bash
 . "$QASPA_HOME/bundle/services/release-bundle/ops.sh"
 load_services_env
-start_service indexer "$B/services/indexer" "$PY_INDEXER" main.py
+start_service indexer "$B/services/indexer" "$B/services/bin/qaspa-indexer"
 wait_until 60 "indexer genesis check" grep -q 'Node has the expected genesis' "$LOGS/indexer.log"
 ```
 
@@ -392,7 +392,7 @@ Supported paths only:
 ```bash
 . "$QASPA_HOME/bundle/services/release-bundle/ops.sh"
 set -a; . "$QASPA_HOME/services.restore.env"; set +a
-start_service indexer-restored "$B/services/indexer" "$PY_INDEXER" main.py
+start_service indexer-restored "$B/services/indexer" "$B/services/bin/qaspa-indexer"
 (cd "$B/services/indexer" && INDEXER_LIVE_RPC=$NODE_RPC "$PY_INDEXER" -c \
     'from tests import live_check; live_check.wait_caught_up(timeout=600)')
 stop_service indexer-restored
diff --git a/services/release-bundle/pilot.sh b/services/release-bundle/pilot.sh
index 639cd36f..f9f8127e 100755
--- a/services/release-bundle/pilot.sh
+++ b/services/release-bundle/pilot.sh
@@ -200,7 +200,7 @@ cmd_start() {
         echo "indexer already running (pid $(cat "$RUN/indexer.pid"))"
     else
         offset=$(stat -c %s "$LOGS/indexer.log" 2>/dev/null || echo 0)
-        start_service indexer "$B/services/indexer" "$PY_INDEXER" main.py
+        start_service indexer "$B/services/indexer" "$B/services/bin/qaspa-indexer"
         # The indexer uses only a synced node: its newest block (sink) must be recent (< ~10 min). On a pilot whose
         # miner has been stopped longer than that it waits ("lagging") until mining resumes.
         # "Indexer loop ready." follows the identity check: Genesis on a fresh index, the stored chain on resume.
diff --git a/services/release-bundle/release.py b/services/release-bundle/release.py
index 59458140..28c6706a 100644
--- a/services/release-bundle/release.py
+++ b/services/release-bundle/release.py
@@ -34,7 +34,7 @@ RELEASE_CLASS = "development"
 MIGRATIONS = "services/api/db/migrations"
 LOCKFILES = ("Cargo.lock", "services/api/go.sum", "services/explorer/package-lock.json",
              "services/explorer/shared/live-ui/kgi/package-lock.json",
-             "services/indexer/Pipfile.lock", "services/indexer/requirements.txt",
+             "services/indexer/Pipfile.lock", "services/indexer/requirements.txt", "services/indexer/rust/Cargo.lock",
              "services/socket/Pipfile.lock", "services/socket/requirements.txt")
 PROTOCOL = {"spec": "docs/protocol/PQ_PAYMENT_V1.md", "corpus": "testing/fixtures/pq_payment_v1.json",
             "corpus_schema": "testing/fixtures/pq_payment_v1.schema.json"}
@@ -45,12 +45,16 @@ METADATA = ("source.txt", "source-tree.txt", "toolchain.txt", "source-inputs.sha
 # name, bundle path, kind, existing locked build command (from the Mining/Wallet/Services workflows), output
 CARGO = "cargo build --release --locked -p kaspad -p kaspa-cli -p miner-agent -p kaspa-stratum-bridge " \
         "--bin kaspad --bin kaspa-cli --bin miner-agent --bin stratum-bridge"
+# the indexer writer: its own nested workspace, lockfile and pinned toolchain (services/indexer/rust/rust-toolchain.toml)
+INDEXER = "services/indexer/rust"
+INDEXER_CARGO = "cargo build --release --locked -p simply-kaspa-indexer (in services/indexer/rust)"
 COMPONENTS = (
     ("kaspad", "built-cli/kaspad", "elf", CARGO, "release/kaspad"),
     ("kaspa-cli", "built-cli/kaspa-cli", "elf", CARGO, "release/kaspa-cli"),
     ("miner-agent", "built-cli/miner-agent", "elf", CARGO, "release/miner-agent"),
     ("stratum-bridge", "built-cli/stratum-bridge", "elf", CARGO, "release/stratum-bridge"),
     ("api", "services/bin/api", "elf", "make -C services/api build", "services/api/bin/api"),
+    ("qaspa-indexer", "services/bin/qaspa-indexer", "elf", INDEXER_CARGO, INDEXER + "/target/release/simply-kaspa-indexer"),
     ("explorer", "services/explorer", "tree", "npm ci && npm run build (in services/explorer)",
      "services/explorer/build"),
     ("migrations", "services/migrations", "tree", "copied from " + MIGRATIONS, MIGRATIONS),
@@ -65,7 +69,8 @@ EXPLORER_BUILD = ("services/explorer/build/server/index.js", "services/explorer/
 # Endpoints baked into the release Explorer build: the documented single-host controlled topology (RUNBOOK.md).
 EXPLORER_ENV = {"VITE_API_BASE": "http://127.0.0.1:8080", "VITE_SOCKET_URL": "http://127.0.0.1:8081"}
 CONFIG_INPUTS = (  # names only; values, and secrets in particular, are never recorded
-    ("ADDRESS_PROFILE", "api", False), ("EXPECTED_GENESIS_HASH", "api,indexer", False),
+    ("ADDRESS_PROFILE", "api,indexer", False), ("EXPECTED_GENESIS_HASH", "api,indexer", False),
+    ("ENABLE_STEALTH_INDEXING", "indexer", False),
     ("DATABASE_URL", "api,indexer", True), ("SQL_URI", "indexer,socket", True),
     ("KASPAD_HOST_1", "indexer,socket", False), ("KASPAD_RPC_ADDRESS", "api", False),
     ("KASPAD_ENABLED", "api", False), ("HOST", "api", False), ("PORT", "api", False),
@@ -78,8 +83,11 @@ LIMITATIONS = (
     "Chain identity is the provisional pq-devnet-1 Genesis; independent P0-03/G1 launch identity is not qualified",
     "Native Linux x86_64 (glibc) with default Cargo features only",
     "Byte-for-byte rebuild reproducibility is not demonstrated; Go VCS stamps and npm build metadata may vary",
-    "Indexer and Socket.IO run from the bundled source trees (git tree ids recorded); their Python packages are"
-    " installed from PyPI: Socket.IO with --require-hashes, the indexer from version ranges (not hash-locked)",
+    "The indexer writer is the bundled Rust executable services/bin/qaspa-indexer (nested workspace"
+    " services/indexer/rust, its own Cargo.lock and pinned toolchain); the bundled services/indexer source tree only"
+    " serves read-only probes (preflight, live checks)",
+    "Socket.IO and the indexer probes run from the bundled source trees (git tree ids recorded); their Python packages"
+    " are installed from PyPI: Socket.IO with --require-hashes, the probes from version ranges (not hash-locked)",
     "Explorer bakes VITE_API_BASE=http://127.0.0.1:8080 and VITE_SOCKET_URL=http://127.0.0.1:8081 at build time;"
     " other endpoints need a rebuild from the recorded source",
     "Explorer server dependencies are installed with npm ci --omit=dev from the bundled package-lock.json",
@@ -165,15 +173,15 @@ def schema_from_source(root, migrations):
     """Expected goose version (newest migration) and the writer/reader minimums compiled into the services."""
     versions = [int(m[1]) for p in Path(migrations).glob("*.sql") if (m := re.match(r"(\d+)_", p.name))]
     require(versions, "no migrations")
-    dbsession = (root / "services/indexer/dbsession.py").read_text()
+    # the Rust writer's single declaration (services/indexer/rust/database/src/client.rs SCHEMA_VERSIONS)
+    writer = re.findall(r"^pub const SCHEMA_VERSIONS: std::ops::RangeInclusive<i64> = (\d+)\.\.=(\d+);$",
+                        (root / INDEXER / "database/src/client.rs").read_text(), re.M)
     ready = (root / "services/api/cmd/api/ready.go").read_text()
-    constants = {k: int(v) for k, v in re.findall(r"^([A-Z_]+) = (\d+)", dbsession, re.M)}
-    signature = re.search(r"def require_schema\(min_version=(\w+), max_version=(\w+)\)", dbsession)
     reader = [re.search(rf"\b{name} = (\d+)", ready) for name in ("requiredSchemaVersion", "knownSchemaVersion")]
-    require(signature and all(n in constants for n in signature.groups()) and all(reader),
-            "schema range (indexer require_schema, API required/knownSchemaVersion) not found in source")
+    require(len(writer) == 1 and all(reader),
+            "schema range (indexer SCHEMA_VERSIONS, API required/knownSchemaVersion) not found in source")
     return {"version": max(versions), "migrations": len(versions),
-            "indexer_writer_min": constants[signature[1]], "indexer_writer_max": constants[signature[2]],
+            "indexer_writer_min": int(writer[0][0]), "indexer_writer_max": int(writer[0][1]),
             "api_reader_min": int(reader[0][1]), "api_reader_max": int(reader[1][1]), "table": "goose_db_version"}
 
 
@@ -186,7 +194,8 @@ def parse_toolchain(text):
     tools = {}
     for key, pattern in (("rustc", r"^rustc (\S+)"), ("rust_host", r"^host: (\S+)"), ("cargo", r"^cargo (\S+)"),
                          ("go", r"^go version go(\S+)"), ("node", r"^v(\d+\.\d+\.\d+)$"),
-                         ("npm", r"^(\d+\.\d+\.\d+)$"), ("python", r"^Python (\S+)")):
+                         ("npm", r"^(\d+\.\d+\.\d+)$"), ("python", r"^Python (\S+)"),
+                         ("indexer_rustc", r"^indexer: rustc (\S+)")):
         match = re.search(pattern, text, re.M)
         require(match, f"toolchain.txt lacks {key}")
         tools[key] = match[1]
@@ -420,6 +429,12 @@ def build(repo, bundle):
     pin = re.search(r"dtolnay/rust-toolchain@(\S+)", (repo / ".github/workflows/services-live-chain.yml").read_text())
     rustc = subprocess.run(["rustc", "--version", "--verbose"], check=True, capture_output=True, text=True).stdout
     require(pin and f"release: {pin[1]}" in rustc, f"rustc is not the workflow pin {pin and pin[1]}")
+    # the indexer workspace builds with its own pinned toolchain (rustup applies its rust-toolchain.toml there)
+    channel = re.search(r'^channel = "(\S+)"', (repo / INDEXER / "rust-toolchain.toml").read_text(), re.M)
+    indexer_rustc = subprocess.run(["rustc", "--version"], cwd=repo / INDEXER, check=True, capture_output=True,
+                                   text=True).stdout
+    require(channel and indexer_rustc.startswith(f"rustc {channel[1]} "),
+            f"indexer rustc is not its pin {channel and channel[1]}: {indexer_rustc.strip()}")
     require(not bundle.exists() or not any(bundle.iterdir()), "bundle directory must be empty")
     bundle.mkdir(parents=True, exist_ok=True)
     versions = [rustc] + [subprocess.run(c, check=True, capture_output=True, text=True).stdout
@@ -431,18 +446,23 @@ def build(repo, bundle):
     run = lambda cmd, cwd=repo, extra=None: subprocess.run(  # noqa: E731
         cmd, cwd=cwd, check=True, shell=isinstance(cmd, str), env={**env, **(extra or {})})
     run(CARGO)
+    run(["cargo", "build", "--release", "--locked", "-p", "simply-kaspa-indexer"], repo / INDEXER)
     run(["make", "-C", "services/api", "build"])
     run("npm ci && npm run build", repo / "services/explorer", EXPLORER_ENV)
     target = Path(json.loads(subprocess.run(["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"],
                                             cwd=repo, check=True, capture_output=True).stdout)["target_directory"])
+    indexer_target = Path(json.loads(subprocess.run(["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"],
+                                                    cwd=repo / INDEXER, check=True, capture_output=True).stdout)["target_directory"])
     for name, path, kind, _, output in COMPONENTS:
         source = target / output if output.startswith("release/") else repo / output
+        if output.startswith(INDEXER + "/target/"):  # the nested workspace's own target directory
+            source = indexer_target / Path(output).relative_to(INDEXER + "/target")
         if kind == "elf":
             (bundle / path).parent.mkdir(parents=True, exist_ok=True)
             shutil.copy2(source, bundle / path)
         elif name == "explorer":
             shutil.copytree(source, bundle / path / "build")
-    (bundle / "toolchain.txt").write_text("".join(versions))
+    (bundle / "toolchain.txt").write_text("".join(versions) + f"indexer: {indexer_rustc}")
     return generate(repo, bundle)
 
 
diff --git a/services/release-bundle/test_pilot.py b/services/release-bundle/test_pilot.py
index 0b7ff31b..bedd8e0b 100644
--- a/services/release-bundle/test_pilot.py
+++ b/services/release-bundle/test_pilot.py
@@ -378,6 +378,9 @@ class ResetDatabaseOwnership(unittest.TestCase):
     def test_writer_lock_id_is_the_indexers(self):
         source = (HERE.parent / "indexer" / "dbsession.py").read_text()
         self.assertRegex(source, r"\nWRITER_LOCK_ID = 0x7161737061_00\n")
+        # the installed writer (services/bin/qaspa-indexer) is the Rust one: the same lock, so reset still excludes it
+        rust = (HERE.parent / "indexer" / "rust" / "database" / "src" / "client.rs").read_text()
+        self.assertRegex(rust, r"\npub const WRITER_LOCK_ID: i64 = 0x7161737061_00;\n")
         self.assertIn(f"WRITER_LOCK_ID={WRITER_LOCK_ID}\n", (HERE / "pilot.sh").read_text())
 
     def test_unused_database_is_named_in_the_confirmation_and_emptied(self):
diff --git a/services/release-bundle/test_release.py b/services/release-bundle/test_release.py
index e8cecdbf..70fe81a9 100644
--- a/services/release-bundle/test_release.py
+++ b/services/release-bundle/test_release.py
@@ -14,6 +14,7 @@ import release
 ROOT = Path(__file__).resolve().parents[2]
 SOURCES = sorted(set(release.LOCKFILES) | set(release.PROTOCOL.values()) | set(release.PROFILE_SOURCES)
                  | {"crypto/muhash/src/lib.rs", "services/indexer/dbsession.py", "services/api/cmd/api/ready.go",
+                    "services/indexer/rust/database/src/client.rs",
                     "services/indexer/main.py", "services/socket/main.py", "services/explorer/package.json"}
                  | {p.relative_to(ROOT).as_posix() for p in (ROOT / "services/release-bundle").iterdir()
                     if p.is_file() and p.suffix in (".py", ".md", ".example")}
@@ -27,6 +28,7 @@ go version go1.24.4 linux/amd64
 v22.12.0
 10.9.0
 Python 3.11.9
+indexer: rustc 1.96.0 (ac68faa20 2026-05-25)
 """
 
 
```

</details>

Not in the diff, by decision:
- **Compose** (`services/docker-compose.yml` `db-filler`, both Python Dockerfiles, `Procfile`, `e2e-tests/explorer/docker-compose.e2e.yml`) stays on the Python writer. Its `qaspad` runs `--testnet`, and the Rust writer accepts only the trusted profile `pq-devnet-1` (I1 owner decision), so it would refuse at startup. Switching Compose needs an owner decision (open question 1).
- `services/indexer` Python stays bundled as a source component for the read-only probes (preflight, `live_check`); no Python writer is started by any changed path.

### Deviations

1. The Rust writer refuses a configured `EXPECTED_GENESIS_HASH` that is not the profile genesis before reading the DB. Python refused only against the stored binding. Stricter; `run.sh`'s assertion was adapted, and the stored-binding refusal stays covered by the PG tests.
2. A getBlocks page that is empty, does not start with low, or repeats a hash is a lost source. Python I2/#55 `blockiter` took an empty page as idle.
3. A pooled kaspad connection is re-checked for position on every reuse (`recycle` → `still_eligible`): one DB read and two RPCs per pool checkout. Python re-checks at acceptance-request time on the same stream (7e3ff1a3).
4. The sink in the position check is the node's real `GetBlockDagInfoResponse.sink`. Python derives it as the max-blue-work DAG tip, because its `rpc_pb2` lacks the field.
5. Log markers are emitted in the Python writer's wording, including a Python-dict-shaped `No usable kaspad: {…}` line.

### NOT RUN / not claimed

- `release.py build` and the sealed bundle with the Rust binary; clean install, `pilot.sh` start/restore/reset with it; `integrated.sh`; distinct A→B update (G7, I5.3/I6.3).
- The money phase of `run.sh` (`PQ_PAY_BIN`), H5 (`LIVE_H4_ARTIFACT`), the browser (`RUN_BROWSER`).
- Live: a pruned-A/archival-B pair, a header-first-IBD node, a transitional-IBD acceptance refusal (all covered by fakes or construction only); `recycle` against a real connection.
- The new CI job's result; a Linux run of the release-bundle tests (40 skipped on macOS).
- Python and Rust writers on separate DBs over the same chain (G3/I6), performance (G6).

### Open questions for the owner

1. **Compose**: switch `db-filler` to the Rust writer? It would need the Compose node on `--pq-devnet` (a topology change) or a second trusted profile; until then Compose keeps the Python writer.
2. **Where the integration diff lands**: apply it on #98 after #55 merges (the plan's single PR), or as a stacked change on #55 now?
3. **Log-marker contract**: keep the Python wording permanently, or switch the consumers to Rust-native markers in I6.5 when the Python writer is retired?
4. **`recycle` cost**: the position re-check costs one DB read and two RPCs per checkout. Acceptable, or re-check only on acceptance requests (as Python does)?
5. **Python writer files** (`main.py` etc.) stay until I6.5. Is that confirmed?

## I6 qualification receipt (I6.1, I6.2 and live cases; #55 still unmerged)

**Owner decisions, 14 December 2026.**
- I6 starts now, with #55 still unmerged (D1 override, as before).
- I5 questions:
  1. Compose keeps the Python writer for now. Its node runs `--testnet`, and the Rust writer accepts only `pq-devnet-1`. A second trusted profile or a topology change is a C/N (Iliya) decision; it stays open, and no profile was added.
  2. The pending #55 integration diff lands on #98 as its own commit after #55 merges. It is not applied to this branch now.
  3. The Python-style operator log lines stay until the Python writer is retired (I6.5), then become Rust-native.
  4. The pool-checkout re-check cost (1 DB read + 2 RPCs) is accepted.
  5. The Python writer files stay until I6.5.

### Commits (all signed, pushed to `feat/rust-indexer`)

| Commit | What | Implementation (nonblank +/−) | Tests / tools (+/−) |
|---|---|---:|---:|
| `a7a5d513` | I6.1 G3 parity scripts `qualification/g3_parity.py`, `g3_rest.py` (+ UPSTREAM.md note) | | +339 / 0 |
| `6de03a50` | **Defect fix**, review 4917516174 (P1): every owed raw body stays durable until its own body commits | | |
| `8522978c` | `g3_rest`: a block's tx ids and flat `/blocks` ties compared in hash order | | |
| `74f7dceb` | Owed record = #55 53374b13 encoding exactly | | |
| `ecccae7f` | **Defect fix**, review 4917789254 (P1, liveness): owed block beyond a bounded getBlocks page read by hash | | |
| `7251520e` | Lookup aligned with #55 98318a0c: staged only after its parents, else the walk continues | | |
| `8e226b7d` | **Defect fix**, review 4918153567 (P1): the lookup rotates past an endpoint without the body | | |
| `9427f1ef` | **Defect fix**, reply 4918394555: a refused request asks each other verified endpoint once (lookup, getBlocks, acceptance) | | |
| **Total** `0a22e56a..9427f1ef` | | **+443 / −114** (`indexer/src`, `kaspad/src` incl. one in-file unit test) | **+562 / −18** (`indexer/tests`), **+353** (`qualification/`, UPSTREAM.md) |

Reply drafts (not posted): `reply98-owed.md` and `reply98-pagination.md` in the session scratchpad.

### Defects found and fixed during I6 (each with a real-PostgreSQL regression shown failing before the fix)

1. **Lost raw obligation (review 4917516174, `6de03a50` + `74f7dceb`).**
   - Cause: `walk` took a page's own gap before checking older owed blocks. `raw_body_unavailable_block` held one hash, so a page that omitted the owed X and had Y header-only replaced X by Y. After a restart, a page with Y and without X cleared the record.
   - Fix:
     - The record keeps every owed hash, in #55's encoding: sorted, `,`-joined, one hash = the old value.
     - It is published before the page's commits, and a hash leaves only in the raw commit of its own block.
     - A page omitting an owed block stages nothing.
   - Regressions:
     - `an_older_owed_body_is_kept_when_a_later_page_omits_it_and_owes_another`;
     - `a_gap_is_durable_before_the_commits_of_its_page_with_clusters_of_one`, with a trigger interrupting the third raw commit;
     - `a_multi_hash_record_written_by_the_python_writer_is_owed_whole`;
     - an encoding unit test.
   - The first two fail on `a7a5d513`.
   - #55 had the same single-hash limitation (`BlocksProcessor.py` at 7e3ff1a3: `_required_gap` L274–279, `_report_raw_gap` L320–326, `blockiter` L187–189, `commit_all` L172–173). #55 fixed it in 53374b13.
2. **Deadlock on a bounded page (review 4917789254, `ecccae7f` → `7251520e`, approach = per-block lookup, same rule as #55 98318a0c/bb67a28b).**
   - Cause: getBlocks pages are capped at `mergeset_size_limit + 1`, and a restart walks from the older acceptance cursor. A page that omitted an owed block lying on a later page stopped the walk forever.
   - Fix: an unlisted owed block is asked for by hash (`getBlock`, with transactions) on a verified endpoint.
     - If its level-0 parents are stored or queued, it is staged before the page's own blocks, repeated while that queues another owed block.
     - Otherwise the omission is not a gap of this page, and the walk continues.
     - If no endpoint serves it, the page still stages nothing.
   - Regressions:
     - `an_owed_block_beyond_the_first_bounded_page_is_recovered_from_a_healthy_archive` (requests reach L, exact appearances, clean replay);
     - `two_owed_bodies_on_separate_pages_with_stored_parents_are_staged_by_hash`;
     - `two_owed_bodies_on_separate_pages_with_parents_on_later_pages_are_recovered_by_the_walk`;
     - negative `an_owed_block_no_endpoint_serves_by_hash_still_stops_the_page`.
   - The three liveness tests fail on `74f7dceb` (requests stayed at low 1).
3. **Lookup without failover (review 4918153567, `8e226b7d`).**
   - Cause: a header-only answer or a connected endpoint's error ended the lookup at A.
   - Fix: `body_answer` (#55's `complete=` predicate) rejects inside the rotated operation, and `block_with_failover` reuses the bounded `with_failover`. If the attempts are refused, the result is `None`: the obligation is kept (fail closed).
   - Regression: `the_owed_block_lookup_rotates_past_an_endpoint_without_its_body`, through the production `block_with_failover`/`body_answer`. It fails when A's first answer ends the lookup (mutation).
   - Limit: `PoolSource`/`KaspadManager` themselves have no fake-node seam, because `VerifiedNode.client` is the concrete `GrpcClient`. The `retire` + `Object::take` lines are the getBlocks path's.
4. **Pooled connections to the refusing endpoint (reply 4918394555, `9427f1ef`).**
   - Cause: `retire()` only moves the start of the next *new* connection. The shared pool (max 10, raw + acceptance) could answer every bounded attempt with another idle connection to A, so B was never asked. The audit found the same gap in the getBlocks page failover and the V2 acceptance failover; all three are fixed.
   - Fix: `across_peers`. The pooled connection is asked first, with its transport failures retried. A refusal moves the request to each other endpoint at most once, through `admit_other(&asked)` (now `admit_excluding`, the `page_elsewhere` selection), excluding every endpoint already asked. Nothing is banned beyond the request, and no pool is added. If everyone refuses, the result fails closed.
   - Regressions, modelling a pool that always hands out A:
     - the lookup test above;
     - `a_temporary_acceptance_refusal_rotates_to_another_verified_endpoint`;
     - `a_refused_request_is_asked_of_each_other_endpoint_once_despite_pooled_connections_to_the_same_one`;
     - manager unit test `the_exclusion_selection_skips_every_endpoint_already_asked`, over fake nodes.
   - All three rotation tests fail with the different-peer retry removed (mutation).

**Results at `9427f1ef`** (macOS arm64, host rustc 1.98.1, PostgreSQL 15 container): `cargo test --workspace --no-fail-fast -- --include-ignored` gave **160 passed, 0 failed, 0 ignored**. At `8e226b7d` the result was 158/0/0. `cargo clippy --workspace --all-targets -- -D warnings` is clean. rustfmt was applied to changed files only.

### Live fixture (macOS arm64, 14 December)

- **Nodes and miners.** `kaspad`/`miner-agent` from `target/release`, built at `4c9fdea8`; the root sources are unchanged since, the only diff outside `services/` being `ladning/`. sha256 `626b0f03…7a15` / `13d16dd8…8d44`.
  - Node A: `--pq-devnet --utxoindex --enable-unsynced-mining --nologfiles --disable-upnp --nodnsseed`, gRPC 39010, Borsh 39012, p2p 39011.
  - Node B: 39020/39021; nodes C/D: 39030/39040, fresh IBD peers of A. Real PoW throughout.
- **PostgreSQL.** One `postgres:15-alpine` container (default configuration, fsync on), so both writers had the same version and configuration. Each database was migrated to Goose 4 by #55's real Go `api migrate` (7e3ff1a3).
- **Payments.** Linux x86_64 `pq_pay` (sha256 `62d06e57…3a85`, `linux/amd64` against `host.docker.internal`), public corpus keys 0–5, each spend with a 3,739-byte signature script.
- **Python writer.** #55 `7e3ff1a3` `services/indexer/main.py`, in a detached scratch worktree, with `ENABLE_STEALTH_INDEXING=false` and the same `EXPECTED_GENESIS_HASH`.
- **Rust writer.** Release builds:

| Build | Code | Used for |
|---|---|---|
| `2c9ccc3f…` | `0a22e56a` | G3 stages spends→sustained, G6 sustained |
| `74d1d137…` | `6de03a50` | node replacement, dump/restore, catch-up benchmark |
| `2bf162a0…` | `ecccae7f` | IBD source, failover |
| `3816b3d4…` | `8e226b7d` | restart + parity, no new blocks (see failover) |
| `6c8ab15f…` | `9427f1ef` | final live run: ~130 new blocks, parity |

  A working-tree build between `7251520e` and `8e226b7d` (`f3af1021…`) is not counted.
- **APIs.** Two #55 Go APIs (`8dbbf39c…`), one per database, with `KASPAD_ENABLED=true` on node A and `RATE_LIMIT_ENABLED=false`.

### I0 probe rerun on the committed build (Iliya: "exact committed probe rerun is still NOT RUN")

The probe binary was `i0_rpc_probe` built from `0a22e56a`, the same probe source as `098f656c` (unchanged since), sha256 `319a11c0…cd84a`.

| Run | Exit | Result |
|---|---:|---|
| `full 127.0.0.1:39010 127.0.0.1:39012 <genesis> pay1 pay2 pay3`, miners paused, 216 blocks after a live reorg (pay3 removed and reaccepted) | **0** | `SUMMARY passed=37 failed=0 incomparable=0 not_qualified=0`. getBlocks 1 page / 216 blocks on both transports, identical JSON, both tips. V1 = V2 over 201 chain blocks. 3 ordinary spends, chained |
| `quiet` (same) | **0** | `SUMMARY passed=7 failed=0` |
| `ibd 127.0.0.1:39040 <genesis>`, fresh node D started just before, IBD from A (7.5k blocks) | **0** | `ibd.observed_unsynced_then_synced PASS unsynced first at poll 0, synced at poll 12`; `SUMMARY passed=1` |
| `ibd` against node C, already synced at the first poll | 4 | `NOT_QUALIFIED` (correct; not a pass) |

An earlier `ibd` attempt against C while A's miner was paused never left `synced=false`, because the source's sink was stale. It was stopped by hand and is not counted.

Still NOT RUN: the probe on native Linux x86_64. It ran on macOS arm64 against the macOS node.

### G3 parity (I6.1): Python vs Rust on separate databases, the same chain, with the node as authority

The tool was `qualification/g3_parity.py`.
- (1) Database vs database: every Goose table except `goose_db_version`, every column except the surrogate `id` and wall-clock `timestamp`/`timestamptz` columns, compared as row multisets. `vars` is compared key by key.
- (2) Each database vs the node, through #55's own oracle (`tests/oracle.py`), fed by the node's getBlocks walk and its **V1** selected chain. The Rust writer uses V2. The oracle checks blocks, raw transactions, appearances, chain blocks, accepted transactions with their accepting block, unspent outputs, accepted spends, address history, the address mapping and the cursor.
- (3) The node must not move during a comparison (INCOMPARABLE otherwise).

REST was compared with `qualification/g3_rest.py`: every block (3 variants), every transaction (3 resolve modes plus `/search`), every address (balance, utxos, full-transactions, count, search), and the aggregates and `/ready`. Status and JSON had to be identical.

Every comparison ran with the miners paused and both cursors equal to the sink, after a 25 s wait, because both mappers run every 10 s.

| Stage | Node blocks | DB vs DB | Each DB vs node | REST |
|---|---:|---|---|---|
| `spends` (pay1, pay2) | 77 | EQUAL, all 14 tables | EQUAL (both) | 597 requests, EQUAL |
| `accepted` (pay3 accepted on A) | 112 | EQUAL | EQUAL | 846, EQUAL |
| `removed` (B's heavier branch; pay3 unaccepted on both, appearing only in A's non-chain block `742538bb`) | 201, 2 tips | EQUAL (`raw_last_block_hash`, see 3 below) | EQUAL | 1,417, EQUAL |
| `reaccepted` (pay3 accepted again at `f270c932`) | 216 | EQUAL | EQUAL | 1,522, EQUAL |
| `sustained` (after G6 load: 7,432 txs, 7,430 accepted, 3,963 inputs) | 7,156 | EQUAL | EQUAL | 51,246, EQUAL |
| `replaced` (after the node replacement below) | 7,253 | EQUAL | EQUAL | — |
| `restored` (Python live vs Rust DB from `pg_dump` → `pg_restore` → resumed) | 7,326 | EQUAL | EQUAL | — |
| `bench1` (fresh Python rebuild vs fresh Rust rebuild, benchmark rep 1) | 7,326 | EQUAL | EQUAL | — |
| `ibd` / `failover-c` / `failover-a` (both writers on [C, A]) | 7,774 → 8,196 | EQUAL except `backfill_target_daa` (5 below) | EQUAL | — |
| `final-9427` (`9427f1ef` binary, mining on A; C on its own fork is refused) | 8,326 | EQUAL except `backfill_target_daa` | EQUAL | — |

**Every difference, explained:**
1. `network_info.updated_at` is the migration's wall-clock time, so it is excluded with the other wall-clock columns.
2. The address mapping lagged the acceptance cursor by up to one 10 s mapper pass at the first comparison. That is timing, not state; both writers have the interval. The tool's caller waits 25 s.
3. `vars.raw_last_block_hash` (reported, not counted): after the reorg, with the chain paused, the **Python** writer re-stored the same clusters 516 times in about 2 minutes. This is the inherited `blockiter` re-fetch loop, seen live here for the first time on Python. Its raw progress key therefore cycles among stored blocks, while Rust (fixed in `2998c3f8`) committed nothing at the idle tip. The key is written only, never read, by any consumer.
4. **REST order (API, both writers).** The Go API reads a transaction's `block_hash` list and a block's `transactionIds` without `ORDER BY`. It orders `/blocks` and `/blocks-from-bluescore` by one score without a tie-breaker. These lists therefore follow physical row order, which differs between the two databases. As sets, and as score sequences, they were identical, and `g3_rest` counts every normalization: 40,573 in 20,279 requests at `sustained`. *Observation for the API owner (S): a block's transaction ids are not served in block order by either writer.*
5. `vars.backfill_target_daa` is the sink DAA at bind time. On a moving chain the two writers bound at different moments (7,489 vs 7,495).
6. **`transactions.block_time` depends on observation history, in both writers.** A fresh rebuild differed from both live databases in 13 rows. Two parallel blocks at the same blue score paying the same miner produce the **same coinbase txid**; this database has 3,711 transactions with more than one appearance. `block_time` is the time of the first observed containing block. The live databases saw A's branch first, the rebuilds saw the chain block first. Python and Rust agree whenever they observe in the same order (`bench1` EQUAL, every live stage EQUAL). This is inherited Python semantics, recorded for the owner, not a Rust deviation.

No difference was a disagreement with the node.

**G3: PASS** on this controlled chain (PQ spends, a real reorg with removal and reacceptance, 10 BPS load, a restore, an IBD source and failover), with the six explained differences above. Not covered: stealth rows (D3 refused), the merged-#55 baseline, and the money/H5 path (G5).

### G6 performance (I6.2), apples-to-apples, same host, same PostgreSQL

**Hardware.** Apple M2, 8 cores, 16 GiB. OrbStack Docker with 8 CPUs / 8 GiB for PostgreSQL. Node, miners, writers and APIs shared the host, and the cache was warm (same node and cluster throughout).

**Sustained, live, both writers following one node at the same time.**
- Duration: 637 s with 213 samples every ~3 s.
- Load: 2 miners at `--target-bps 5` each, giving 9.30 blocks/s achieved (1,069 → 6,995 blocks). 6 back-to-back `pq_pay` loops gave 2,368 ordinary PQ spends in 600 s (3.95 tx/s submitted); 7,430 of 7,432 transactions were accepted at the checkpoint.
- One repetition, not three: the plan's three-repetition and 30-minute intervals were not run in this first pass. They were run afterwards; see "G6 repetitions" below.

| | Python (#55) | Rust (`0a22e56a`) |
|---|---:|---:|
| Lag (virtual DAA − cursor DAA): p50 / p95 / p99 / max | 34 / 52 / 58 / 60 | 22 / 40 / 42 / 44 |
| CPU over 597 s (user+sys, `ps time`) | 61.8 s (10.4 % of one core) | 5.3 s (0.9 %) |
| RSS (min–max) | 70–83 MiB | 16–20 MiB |
| Database size growth | 16.5 → 85.7 MB | 16.2 → 85.2 MB |

- WAL could not be split between the two writers. The cluster total was 278.8 MB, for both writers plus the APIs.
- Neither writer reported a coverage gap during the run: 0 `Incomplete index coverage` lines in Rust.
- The lag figures include the sampler's own cost, and the miners ran on the same host.

**Catch-up from an empty database on a frozen node.**
- Input: 7,326 blocks, 7,602 transactions, 3,963 inputs, 12,079 outputs. Every run ended with identical row counts.
- Method: one writer at a time, alternating, 3 repetitions each, `/usr/bin/time -l`, WAL from `pg_current_wal_lsn` with only that writer active.
- `t_accept` is the time until the cursor equals the sink; `t_mapping` until the mapping row count equals the reference (9,977).

| Run | t_accept s | t_mapping s | user+sys CPU s | max RSS MiB | WAL MB | DB MB |
|---|---:|---:|---:|---:|---:|---:|
| Python 1 / 2 / 3 | 84.5 / 105.3 / 82.3 | 84.5 / 111.6 / 82.3 | 53.2 / 57.0 / 52.1 | 216 / 231 / 228 | 126.1 / 127.5 / 140.6 | 89.3 / 91.2 / 89.1 |
| Rust 1 / 2 / 3 (`6de03a50`) | 9.9 / 10.5 / 11.0 | 10.6 / 11.2 / 11.7 | 1.62 / 1.60 / 1.46 | 238 / 210 / 221 | 129.5 / 129.0 / 129.2 | 90.6 / 93.9 / 94.3 |

- **Speed:** the median catch-up (acceptance) is 84.5 s vs 10.5 s, about 8× faster.
- **CPU:** about 34× less writer CPU.
- **Memory:** peak RSS is similar during catch-up. Rust stages the initial 3,600-block cluster, which Python also does. Steady-state RSS under live load is 4–5× lower for Rust.
- **WAL and disk:** equal within noise. The database size varies by run (±3 MB), because of autovacuum timing.
- Shutdown (SIGTERM) took 0.03 s for both.
- The benchmark Rust code (`6de03a50`) differs from the final head only in the owed-block path, which no benchmark run used (nothing was owed).

**Bottleneck:** the chain was not saturated. At 9.3 blocks/s and 3.95 tx/s, both writers kept up with bounded lag. No saturated throughput or TPS is claimed. The observed per-block catch-up rates (Python ~87 blocks/s, Rust ~700 blocks/s) are an upper bound on this hardware, not a requirement. Whether these figures meet the adoption criterion (plan §7) is the owner's and S's call.

### G6 repetitions (owner decision 3, 14 December): three sustained 10-minute runs and one 30-minute run

**Owner decisions, 14 December 2026** (answers to the I6 open questions below):
1. `transactions.block_time` determinism is a separate task after cutover, covering both writers together.
2. An explicit `ORDER BY` in the Go API is a separate small PR after #55 merges.
3. G6 needs three sustained repetitions and one 30-minute run before adoption. That is this section.
4. No fake-node `PoolSource` refactor.
5. Pruned/transitional-IBD evidence comes from the PostgreSQL tests. A short-finality qualification profile stays an open C/N question for Iliya.
6. The Python writer's re-fetch loop (G3 difference 3) is not fixed in #55. Python is retired in I6.5.

**Code under test.**
- Python writer: #55 head `cc5a11df` (`origin/mvp/services-recovery`), in a detached scratch worktree, with the same venv and environment as the first run. Its `services/indexer` differs from the first run's `7e3ff1a3` only in `BlocksProcessor.py`/`KeyValueStore.py` (the owed-record and lookup fixes).
- Rust writer: release build of #98 code head `9427f1ef`, sha256 `6c8ab15f…c750`. A rebuild at `4adf8236` (docs-only on top) produced the same binary.
- Node/miner (`626b0f03…`/`13d16dd8…`), Go API (`8dbbf39c…`, migrations unchanged on `cc5a11df`) and `pq_pay` are the same as in the first run.

**Setup.** The host and PostgreSQL were as in the first run: Apple M2, one `postgres:15-alpine` container (`qaspa-g6-pg`, default configuration), databases migrated to Goose 4 by the Go `api migrate`.
- Fresh chain: node A only, `--pq-devnet`, with no node B relay this time.
- Keys 1–5 were funded with 80 KAS each from key 0's coinbase.
- Both APIs ran throughout, as before.
- Other host load: an idle browser and the agent CLI only. No other builds or containers ran.

**Each repetition:**
- Fresh writer processes ran on the kept databases, so later runs started on a larger database.
- Load: miners A1 and A2 at `--target-bps 5` each, plus the six-key `pq_pay` ring (key i → i+1), for 60 s of warm-up plus the interval.
- The I6 sampler ran unchanged (one sample every ~3 s), with host load and node CPU appended. `pg_stat_database` and WAL were snapshotted at the start and end of the interval.
- Then the miners stopped and both writers caught up to the frozen sink. Every submitted payment was checked as accepted in both databases.
- Then `g3_parity.py` ran (DB vs DB, and each DB vs the node), followed by SIGTERM timing.

Parity ignores `raw_last_block_hash` and `backfill_target_daa`; both are reported, not counted (G3 differences 3 and 5).

| Run | Interval s / samples | blocks/s | Payments submitted (tx/s over load incl. 60 s warm-up) | Lag DAA p50/p95/p99/max, Py \| Rs | Writer CPU % of one core, Py \| Rs | RSS MiB min–max, Py \| Rs | DB growth MB, Py \| Rs | Commits/s, Py \| Rs | Cluster WAL MB | Parity; payments accepted Py/Rs | SIGTERM s, Py \| Rs |
|---|---|---:|---|---|---|---|---|---|---:|---|---|
| rep1 | 602 / 196 | 9.33 | 2,521 (3.81) | 35/54/59/62 \| 22/40/42/44 | 10.7 \| 0.94 | 70–85 \| 18–20 | +67.1 \| +66.3 | 9.3 \| 8.9 | 296 | EQUAL; 2,521/2,521 | 0.13 \| 0.06 |
| rep2 | 602 / 196 | 9.28 | 2,485 (3.75) | 36/54/57/60 \| 23/38/42/44 | 10.6 \| 0.94 | 80–84 \| 19–21 | +64.7 \| +65.7 | 9.0 \| 8.9 | 364 | EQUAL; 2,485/2,485 | 0.13 \| 0.05 |
| rep3 | 604 / 195 | 9.22 | 2,362 (3.56) | 35/53/58/69 \| 22/38/40/42 | 10.6 \| 0.95 | 69–86 \| 18–20 | +64.9 \| +64.7 | 8.9 \| 8.9 | 409 | EQUAL; 2,362/2,362 | 0.12 \| 0.05 |
| **Median [min–max], rep1–3** | | 9.28 [9.22–9.33] | | p50 35 [35–36] \| 22 [22–23]; p95 54 [53–54] \| 38 [38–40]; p99 58 [57–59] \| 42 [40–42]; max 62 [60–69] \| 44 [42–44] | 10.6 [10.6–10.7] \| 0.94 [0.94–0.95] | max 85 [84–86] \| 20 [20–21] | +64.9 [64.7–67.1] \| +65.7 [64.7–66.3] | 9.0 [8.9–9.3] \| 8.9 [8.9–8.9] | 364 [296–409] | 3/3 EQUAL | 0.13 \| 0.05 |
| long30 | 1,802 / 572 | 9.14 | 5,213 (2.80) | 36/54/58/62 \| 22/39/42/44 | 10.2 \| 0.93 | 58–82 \| 13–21 | +178.6 \| +177.6 | 8.8 \| 9.0 | 1,492 | EQUAL; 5,213/5,213 | 0.22 \| 0.05 |
| first I6 run (reference: Py `7e3ff1a3`, Rs `0a22e56a`) | 637 / 213 | 9.30 | 2,368 (3.95, interval only) | 34/52/58/60 \| 22/40/42/44 | 10.4 \| 0.9 | 70–83 \| 16–20 | +69.2 \| +69.0 | not measured | 279 | EQUAL | not measured |

**Reading the table:**
- **Variance:** small. Across rep1–3 the lag percentiles move by at most 2 DAA at p50–p99, with one Python max outlier (69). CPU varies by ≤0.1 point, and DB growth by ≤2.4 MB. The 30-minute run matches the 10-minute medians, and the first I6 run is within the same ranges.
- **Lag:** no runaway. The least-squares lag slope over each interval was between −0.15 and +0.43 DAA/min for Python and between −0.14 and +0.18 for Rust. In the 30-minute run the first and last five minutes had p50 35 → 36 (Python) and 22 → 24 (Rust). In seconds, at ~9.3 blocks/s, the median is about 3.8 s for Python and 2.4 s for Rust, which includes the ~3 s sampling interval.
- **Memory:** bounded. The RSS slope was ≤ 0 for every run and writer. In the 30-minute run Rust averaged 19.6 → 19.6 MiB (first vs last sixth) and Python 79.9 → 72.6 MiB.
- **Correctness under load:** 0 coverage-gap lines, 0 Python errors/tracebacks and 0 Rust ERROR/WARN lines apart from the SIGTERM notice. Every submitted payment was accepted in both databases. Parity was EQUAL at all four checkpoints (8,048 / 14,216 / 20,360 / 37,415 node blocks).
- **Rust vs Python, medians of the three repetitions:**
  - p50 lag 37 % lower, p95 30 % lower, p99 28 % lower;
  - writer CPU 11× lower (0.94 % vs 10.6 % of one core);
  - peak RSS 4.2× lower (20 vs 85 MiB);
  - the same DB growth and commit rate.

  Rust wrote 2–3 % more tuples (`pg_stat_database` inserted + updated + deleted) for the same row deltas. The difference is small and was not investigated.

**Catch-up:** the plan requires at least three repetitions. The I6 benchmark above already has 3 + 3 alternating runs from an empty database, so it is reused, not rerun. Its code is the first run's: Python `7e3ff1a3` and Rust `6de03a50`. That Rust build differs from `9427f1ef` only in the owed-block path, which no benchmark run used. The Python change at `cc5a11df` is in the same path.

**Saturation and limits:**
- **Load generator:** neither writer was the bottleneck. The ring degraded over time: the funds sat unevenly across the keys, and the outputs fragmented. Client-side refusals by `pq_pay` (never submitted) were:
  - "not enough spendable funds": 0 in rep1, 13 in rep2, 121 in rep3, 1,355 in long30;
  - `GeneratorTransactionIsTooHeavy`: 0 / 0 / 5 / 60.

  So the submitted rate fell from 3.81 to 2.80 tx/s. The 30-minute run therefore carried about 26 % less payment load than rep1. Its blocks/s (9.14) was comparable.
- **Host:** the host was CPU-contended. The mean 1-minute load was 8.6 → 9.0 → 9.5 → 10.4 on 8 cores, from 4 PoW miner threads plus one Rosetta `linux/amd64` `pq_pay` container per payment. Node CPU rose from 13 % to 23 % of a core as the chain grew.
- **WAL:** cluster WAL per run rose faster than the database growth: 0.49 / 0.60 / 0.68 / 0.83 MB/s. This is consistent with full-page writes and autovacuum on growing tables and indexes in one cluster holding both databases. It cannot be attributed to one writer, because both databases grew identically.
- No saturated throughput is claimed; the chain itself was not saturated.

**Not measured, with the reason:**
- Indexer queue depth: there is no external counter.
- Bytes/s on the wire, and host IO utilization: macOS has no per-container IO-utilization figure, and the container's cumulative block IO is recorded in the snapshots only.
- An idle/low-traffic interval and a reorg under load: not part of this task. The reorg was covered by G3.
- Native Linux: not run.

**Evidence** (session scratchpad, `g6/`):
- `setup.sh`, `run.sh`, `sample.sh`, `snapshot.sh`, `payloop.sh`, `analyze_g6.py`;
- per run, `run-<rep1|rep2|rep3|long30>/`: `sustained.csv`, `snap-{start,end,frozen}.json`, `run.log`, the writer logs for the run, `load-*.jsonl/.err`, `txids`;
- `stage-<run>/parity.txt`;
- `results.json`.

A 30 s smoke run (`run-smoke`) validated the scripts and is not counted.

**G6 verdict against the plan.**
- The plan's §7 proposed criterion is evaluated as follows:
  - parity first: EQUAL at every checkpoint;
  - no unbounded lag at the supported load: flat at 9.1–9.3 blocks/s with 2.8–3.8 tx/s, over 10 and 30 minutes;
  - a meaningful measured reduction in indexer resource cost or lag: about 11× less CPU, about 4× less RSS and about 30–37 % lower lag, at equal DB/WAL growth.
- The recovery and readiness paths are G4, not G6.
- The measurement requirement is now met: three repetitions and a 30-minute run, on top of the reused catch-up benchmark.
- The plan defers any numerical threshold to S/integration, so adoption remains the owner's decision.

### G4 recovery, live cases (both writers side by side where possible)

- **Node replaced at the same address by a node without the indexed history.** Node A was stopped, and a fresh node (genesis only) was started on A's ports.
  - Both writers classified it `lagging` (Rust: `sink DAA 0 is behind the cursor DAA 7153`) and set `index_incomplete_reason = source_lagging`.
  - Both databases were unchanged (7,156 blocks, the same cursor).
  - `/ready` was 503 on both APIs in 12/12 samples, and both processes stayed alive.
  - With A restored, both resumed from the stored cursor and caught up in 7 s. The `replaced` stage compared EQUAL.
- **PostgreSQL dump → isolated restore → resume (Rust).** `pg_dump -Fc rs_test`, then `pg_restore` into a new database. The Rust writer on the restored database logged `Start hash` = the stored cursor and re-observed 1 block. After 15 s of mining, the `restored` stage was EQUAL against the live Python database and the node.
- **Failover across two endpoints, transport loss.** Both writers ran on [C, A], with Rust on C. `kill -9` of C: Rust logged `connection lost (epoch 1)` and was using A 7 ms later. The `failover-c` stage was EQUAL.
- **Failover with a lagging second endpoint.** Both writers were on A (miner moved to C), and A was killed with `kill -9`. Both refused C identically, because its sink DAA 7,852 was behind cursor DAA 8,170 (the restarted C had not resynced). Both wrote nothing.
  - A returned (`--connect` C), but A and C stayed partitioned on different forks, and C kept mining its own fork. Neither writer advanced past the cursor, because C does not serve it and A had no new block; `failover-a` was EQUAL at the unchanged checkpoint.
  - Consequently, the restart of the `8e226b7d` binary compared EQUAL with no new block.
  - The final `9427f1ef` run mined on A again: both indexed about 130 new blocks, with C still refused, and compared EQUAL.
  - A connection-loss failover to a healthy B is covered by the `failover-c` case.
- **Graceful stop:** SIGTERM completed in 0.14–0.15 s for both writers with `Shutdown complete`. Rust: `The raw loop stopped: the staged blocks are stored.`

**Live cases still NOT produced, with the reason:**
- **Pruned + archival pair (header-only body failover) and `ConsensusInTransitionalIbdState`.**
  - `pq-devnet-1` uses compiled 10-BPS parameters: finality depth 432,000 blocks, and the pruning depth is at least that.
  - `--override-params-file` is refused for `--pq-devnet` (`kaspad/src/args.rs:190–193`).
  - At the 9.3 blocks/s achieved here, a first pruning point needs more than 13 hours of mining.
  - Header-first IBD did not produce a header-only page either. Rust admitted the IBDing node C (bound index, cursor served) and walked getBlocks on it. C only served body-complete blocks, because getBlocks runs to the node's sink, the body-processed tip; 0 `without its body` lines in either writer. Covered by the PG tests only.
- **getBlocks error *response* with failover.** An admitted endpoint must serve the acceptance cursor. An error answer needs a raw low hash (ahead of the cursor) that this admitted endpoint does not know. That window exists only while raw is ahead of acceptance, so it is not deterministically producible. The transport-loss failover above was produced instead. The error path is covered by the policy and PG tests.
- **Removal-only (A4) answer.** This is unreachable on an admitted honest source. A removal-only answer from cursor X needs the source's sink to be an ancestor of X, yet with a DAA ≥ X's. DAA strictly increases along the chain, and admission refuses a sink DAA below the cursor's (`4eb77337`). Covered by the scripted and PG tests.
- **Payload contradiction.** A txid commits to the payload, so an honest node cannot serve another payload for a stored transaction. Producing one needs a tampered node or database; not run.

### Python tests listed as not ported

None were ported in I6, for these reasons:
- `test_anticone_order_and_tip_lag_never_report_a_gap` and `test_restart_during_cutover_and_duplicate_overlap` drive Python's `run_indexer` on a simulated clock. Rust has no such seam, and adding one would be a test-only subsystem. Their observable claims were exercised live instead:
  - 10 BPS with frequent 2-tip anticones and lag gave 0 coverage gaps;
  - restarts, a kill, a replacement and a restore each led to parity EQUAL with no duplicate rows.
- The chain-switch part of `test_acceptance_change_during_backfill`, and `test_source_replaced_while_a_batch_is_in_flight` / `test_failover_never_mixes_chains_or_resets_the_cursor`, hold by construction, as recorded in I3/I4. Their live analogue (node replaced at the same address; failover to a lagging endpoint) refused without writing.
- `test_stealth_row_observed_after_acceptance_takes_selected_chain_state` is D3: stealth indexing is refused.

### Linux x86_64 / rustc 1.96.0 and CI at the final code head

**Linux x86_64 / rustc 1.96.0.** Run in `rust:1.96.0-bookworm`, `--platform linux/amd64` under Rosetta, from a `git archive` export without `.git` (`NO_GIT_METADATA=1`), against PostgreSQL 15 in a container on the host.

| Head | rustc | `cargo metadata --locked` | Locked release build | `clippy --all-targets -D warnings` | `cargo test --locked --workspace --no-fail-fast -- --include-ignored` |
|---|---|---|---|---|---|
| `8e226b7d` | 1.96.0 (ac68faa20 2026-05-25) | OK | PASS, 3m 14s; ELF x86-64 PIE stripped, sha256 `1747a106…3d1b12` | PASS | **158 passed, 0 failed, 0 ignored** |
| `9427f1ef` (final code head) | 1.96.0 (ac68faa20 2026-05-25) | OK | PASS, 3m 16s; ELF x86-64 PIE stripped, sha256 `7d43a803…fdce7`; `--version` as in I5 | PASS | **160 passed, 0 failed, 0 ignored** |

A run at `7251520e` was aborted by hand after its release build, when `8e226b7d` superseded it. It is not counted. The binary is not bit-reproducible: it was not compared with a second build.

**CI (`services-python.yml`, job "Rust indexer (nested workspace, rustc 1.96.0, real PostgreSQL)"):**

| Head | Run | Result |
|---|---|---|
| `0a22e56a` | 49341150927 | **success**. Log inspected: rustc 1.96.0, locked release build, 149 passed, 0 failed, 0 ignored |
| `8e226b7d` | 49364059783 | **success**. Log inspected: rustc 1.96.0, 158 passed, 0 failed, 0 ignored. The other three jobs of that run also succeeded. Mining Network Baseline, Tests and live-chain were cancelled by the next push; that is not a pass |
| `9427f1ef` | 49367233888 | Still **queued** after about 25 minutes when this receipt was committed, so it is not claimed. This receipt's own push cancels it as stale; the receipt commit (documentation only on top of `9427f1ef`) gets its own run, reported outside this file |

### Gate status

| Gate | Status | Evidence / reason |
|---|---|---|
| G0 intake | **BLOCKED on #55** | Needs the final merged #55/#84 baseline. Interim: the #55 fixes landed during I6 were matched (53374b13 record, 98318a0c/bb67a28b lookup). |
| G1 compile/contract | **PASS** (Linux at `8e226b7d`; `9427f1ef` and CI: see the Linux/CI section) | Locked Linux x86_64 release build at rustc 1.96.0; gRPC + V2 only; no external resolver. Probe rerun on the committed build: full 37/0, quiet 7/0, ibd PASS. The Go API's own tests are unchanged on #55. |
| G2 DB | **PASS** | Goose 4 unchanged, no migration. 160 tests incl. PG (raw interruption, writer lock/epoch, reorg, duplicate, stale delta, late prevout, overflow, exact integers, owed-body durability). |
| G3 parity | **PASS** (controlled chain, 6 explained differences) | See the G3 parity section above. |
| G4 recovery | **PARTIAL PASS** | Live: replacement, transport failover, lagging refusal, dump/restore/resume, SIGTERM (plus I3–I5: SIGKILL, DB outages, node outage). NOT RUN: pruned/transitional/header-only/error-response/A4/payload contradiction live (reasons above). BLOCKED: installed `pilot.sh` backup/restore with the Rust binary. |
| G5 live money | **BLOCKED on #55** | Exact-source H3→H4→H5 needs the merged harness and the Wallet H4 artifact. Ordinary PQ spends, removal and reacceptance are covered by G3 only. |
| G6 performance | **MEASURED, requirement met** (adoption is the owner's decision) | See the G6 section and "G6 repetitions" above. 3 × 10-min sustained repetitions plus a 30-min run: parity EQUAL 4/4, flat lag and RSS, Rust ~11× less CPU, ~4× less RSS, 30–37 % lower lag. Catch-up 3+3 reused. Not saturated (load-generator- and host-limited). |
| G7 installed cutover | **BLOCKED on #55** | Needs the integration diff, a sealed bundle and the pilot. |
| G8 final | **NOT RUN** | Independent review, owner adoption and I6.5 are pending. I6.4 is done (owner decision of 17 December, see the I6.4 section). |

### BLOCKED on #55: exact steps after it merges

1. `git fetch`. Merge or rebase `feat/rust-indexer` onto the squash-merged master by the repo's merge topology rule, without a force-push of shared history (owner decides). Refresh I0.1/I0.5 and the F/test ledger against the merged tree (G0).
2. Apply the pending integration diff (I5 receipt) **as its own commit** on #98. Re-derive it against the merged `release.py`, `run.sh`, `integrated.sh`, `pilot.sh`, `RUNBOOK.md`, `README.md`, `test_release.py`/`test_pilot.py` and the live/release workflows. Rerun the release-bundle unit tests on Linux; macOS skips 40 of them.
3. Run `release.py build` (sealed bundle with `services/bin/qaspa-indexer`): verify the manifest schema range from `SCHEMA_VERSIONS`, the binary sha256, `toolchain.txt` (indexer rustc 1.96.0), and verify-before-execute.
4. Run `services/e2e-tests/live-chain/run.sh` with `INDEXER_BIN` and `PQ_PAY_BIN` (money phase, reorg), then with `RUN_BROWSER=1`, then H5 with `LIVE_H4_ARTIFACT` (G5). Then run `integrated.sh` (three-node wallet-CLI recovery).
5. Pilot: clean install; `pilot.sh start`/`status`/`backup`/`restore`/`reset` with the bundled Rust writer; a genuinely distinct Services A→B update with node/miner ownership unchanged, no duplicate writer, cursor preserved, and a post-update real payment/API/socket/browser check (G7). Then a separate non-author runbook pass.
6. Rerun `qualification/g3_parity.py`/`g3_rest.py` on the merged tree: Python writer from the merged tree vs the Rust writer, the same recipe as above, as the final baseline parity.
7. I6.4: one upstream three-way patch exercise; independent review; exact merge-candidate CI.
8. I6.5, after owner adoption: retire the Python writer from the launch and artifact paths, keeping the read-only probes. Switch the operator markers to Rust-native wording (owner decision 3), atomically with their consumers.

### Cleanup

- Stopped: every node (A, B, C, D, the replacement), miner, writer and API process. No listener remains on 39010–39041 or 18080–18081.
- Removed:
  - the node appdirs;
  - the scratch #55 worktree `wt55-i6`;
  - the PostgreSQL container `qaspa-i6-pg`, with every test, benchmark and qualification database in it.
- Docker volumes reused as caches, none created: `ri-pqpay-target`, `ri-cargo-home-amd64`, `ri-target3-amd64`.
- Evidence kept in the session scratchpad `i6/`: logs, parity outputs per stage, `sustained.csv`, `bench/results.csv`, probe outputs, and the Linux logs `linux-amd64-8e226b7d.log` / `linux-amd64-i6.log`.

### Open questions for the owner

Answered by the owner on 14 December 2026; see "Owner decisions" in the G6 repetitions section. Questions 1–4 are decided. Question 5's profile part stays open for C/N (Iliya).

1. **`transactions.block_time` depends on observation history** (G3 difference 6, both writers). Should it be defined deterministically, e.g. the accepting or the earliest containing block? That would be a change to both writers or to the API, outside I6.
2. **API ordering (S).** A block's `transactionIds` and a transaction's `block_hash` list have no `ORDER BY`. Should the API order them (block order needs a stored index), or is set semantics the contract?
3. **G6 adoption threshold.** Rust is about 8× faster at catch-up and uses about 10× less CPU and 4–5× less RSS live, at equal WAL/disk. Is that sufficient for the plan §7 criterion, or are the three-repetition sustained runs and a 30-minute run required before adoption?
4. **A fake-node `PoolSource` seam.** Make `VerifiedNode` generic over its client so the pool itself can be tested with fake nodes (reviews 4918153567/4918394555)? This is a broader refactor. Today the tests cover `across_peers` with a pool that always hands out A, the exclusion selection over fake nodes, and the classification functions.
5. **Pruned/transitional live evidence** needs a profile with a short pruning depth, which `pq-devnet-1` refuses by design. Accept PG-test-only evidence for G4 here, or provide a separate qualification profile (C/N)?

## After #55: G0 merged-baseline reconciliation and G5 (15 December 2026)

Review state: Iliya's latest #98 review (CHANGES_REQUESTED) accepts the implementation in principle and leaves G0 and G5 here; G7 (sealed bundle, pilot cutover, restore) and G8 (final parity, upstream exercise) follow separately. Constraints kept: G4 live pruned/archival and transitional IBD stay **PARTIAL**; no change to the `pq-devnet-1` parameters; no new schema; no added runtime subsystem; PostgreSQL tests kept.

### G0 merged-baseline reconciliation

**Merge.** #55 merged into master as `9e182631` (a merge commit; its tree equals #55's head `6f370cdb`). `origin/master` was merged into `feat/rust-indexer` with a signed `--no-ff` merge, `43c5ae50` (parents `46e41367`, `9e182631`); no history was rewritten.
- One conflict, in `.github/workflows/services-python.yml`: master's full socket test step (discover all socket tests, require the verified-stream suite, no skips) is kept unchanged, and the nested-workspace `indexer-rust` job follows it unchanged.
- After the merge, `git diff origin/master HEAD` touches only `services/indexer/rust/**`, this receipt and that workflow job. No #55 file and no Python writer file differs from master.

**#55 after the I6 baseline.** The I6 G6 repetitions used #55 `cc5a11df`. The only later #55 commit is `6f370cdb` (`fix(e2e)`): `services/e2e-tests/live-chain/procs.sh` and `services/release-bundle/test_live_chain_cleanup.py`, e2e cleanup only. `services/indexer`, `services/api` and `services/socket` are byte-identical between `cc5a11df` and `9e182631`, and no `services/indexer` commit follows `bb67a28b`.

**Invariants the Rust port mirrors, re-checked against master's final Python:**

| Invariant | master Python | Rust | Result |
|---|---|---|---|
| Owed-body record | `KeyValueStore.RAW_GAP_KEY = "raw_body_unavailable_block"`; `format_raw_gaps` = sorted, `,`-joined, `""` when none; `raw_gaps` splits on `,` (53374b13) | `vars.rs` `RAW_GAP_KEY`, same encoding; test `a_multi_hash_record_written_by_the_python_writer_is_owed_whole` | match |
| Coverage reasons and keys | `coverage_{acceptance,backfill,address_mapping}`, `index_incomplete_reason` = non-empty gaps `,`-joined in that order, aggregate row locked first | `vars.rs` `COVERAGE_VIEWS`, `set_coverage`, same lock order | match; the full set of quoted reason/key literals (`acceptance_*`, `address_mapping_*`, `backfill_*`, `raw_*`) is identical in both trees (15 literals each, compared by `grep`) |
| Failover / other endpoint | `KaspadMultiClient._operation`: a failed attempt or rejected answer prefers an untried verified endpoint | `admit_excluding` / `across_peers` (`9427f1ef`), each other verified endpoint at most once | match (Rust also excludes pooled connections to the refusing endpoint, I6 defect 4) |
| Writer lock and epoch fence | `dbsession.WRITER_LOCK_ID = 0x7161737061_00`, `WRITE_FENCE_ID = 0x7161737061_02`, acceptance `0x7161737061_01` | `database/src/client.rs` and `process_virtual_chain.rs`: the same three ids; the fence taken exclusively at start and shared per write unit | match: a Python and a Rust writer exclude each other on one database |
| Behind-source refusal | `KaspadMultiClient` classifies an endpoint whose processed sink is behind the cursor as `lagging` (7e3ff1a3) | `manager.rs` `sink DAA … is behind the cursor DAA …`, re-checked per pool checkout (`still_eligible`) | match |

**#84 (`fix/indexer-view-tags`, approved, not merged).** Head `164cfb41`, which already merges master `9e182631`. It changes only the Python stealth path (`stealth_enricher.py`, the Python `rpc.proto`/`messages.proto` and generated stubs, `test_kaspad_channel.py`). The Rust writer refuses stealth indexing (`ENABLE_STEALTH_INDEXING` must be false, D3), so #84 changes no Rust-mirrored behaviour. `git merge-tree` of `43c5ae50` with `164cfb41`: no conflict. **#84 stays PENDING**; G0 is re-checked when it merges.

**Tests on the merged tree `43c5ae50`** (macOS arm64, disposable `postgres:15-alpine` on loopback 55440, removed afterwards):

| Suite | Command | Result |
|---|---|---|
| Rust nested workspace (what the CI `indexer-rust` job runs, host rustc 1.98.1) | `QASPA_TEST_DATABASE_URL=… cargo test --locked --workspace --no-fail-fast -- --include-ignored` in `services/indexer/rust` | **160 passed, 0 failed, 0 ignored** |
| Python indexer (the CI `indexer` job) | `INDEXER_TEST_DATABASE_URL=… INDEXER_TEST_PG_TOOLS="docker exec -i …" python -m pytest -rs tests` in `services/indexer`, Python 3.11 | **187 passed, 6 skipped** (the six `test_live_*` modules, which need a live node; allowed by the CI rule) |
| Release bundle (includes #55's `test_live_chain_cleanup.py`) | `PREFLIGHT_TEST_DATABASE_URL=… python -B -m unittest discover -s services/release-bundle -p 'test_*.py'` | **118 ran, OK, 40 skipped** on macOS (Linux-only / `flock` / PG-tool cases; not passes; CI runs them on Linux) |

Evidence: session scratchpad `g0-rust-tests.log`, `g0-py-indexer-tests.log`, `g0-release-tests.log`.

**G0: PASS** for #55's merged baseline, with **#84 PENDING** (no Rust-relevant change, no conflict).

### G5: the pending integration patch on the committed tree

**Commits.**
- `506a969a` applies the pending I5 integration diff (I5 receipt § Pending integration diff) to the merged tree. `release.py`, `test_release.py`, `test_pilot.py`, `README.md`, `RUNBOOK.md`, `pilot.sh` and `services-release-bundle.yml` applied unchanged. `RUNBOOK.md`/`pilot.sh` add `--log-no-color` (the writer's default writes ANSI colour into the service log). `run.sh`/`integrated.sh` were re-derived, because #55 changed their launch lines to `spawn in_dir …` (`6f370cdb` process ownership):
  - the writer is selected once: `INDEXER_BIN` set → the Rust writer (`"$INDEXER_BIN" --log-no-color`), unset → the Python `main.py`, unchanged. Every launch uses that selection, so exactly one writer runs at a time either way; the Python path stays until I6.5;
  - `ADDRESS_PROFILE=pq-devnet-1` is passed to the writer (the Python writer ignores it);
  - the genesis refusal is asserted per writer: Rust's literal `Refusing to start: EXPECTED_GENESIS_HASH … is not the genesis of profile pq-devnet-1 (…)` (I5 deviation 1), Python's unchanged;
  - the reconnect marker after the node restart is awaited (up to 30 s) instead of checked once, see run 1 below;
  - `integrated.sh` records the writer (path and sha256, or `python services/indexer/main.py`) in `provenance.json`.
- CI (`services-live-chain.yml`): both jobs (`live`, `integrated`) build the Rust writer with its 1.96.0 toolchain and export `INDEXER_BIN`, so pull requests and pushes run the live-chain and integrated scenarios with the Rust writer as the single writer. A `workflow_dispatch` input `indexer_writer` (`rust` default, `python`) still selects the Python writer. The selected writer and its sha256 go to the step summary and `services-evidence/indexer-writer.txt`.
- `fb574d2f` (defect found by `integrated.sh`, below): a node without PQ identity that reports another genesis is `wrong_chain`, not `unknown_identity`.

**Local runs** (macOS arm64 unless noted; disposable `postgres:15-alpine`; evidence under the session scratchpad `g5/`):

| Step | Writer binary | Result | Evidence |
|---|---|---|---|
| Release-bundle unit tests on the patched tree | — | **118 ran, OK, 40 skipped** (macOS; the skips are Linux-only cases, not passes). CI Linux: see below | `g5-release-tests.log` |
| `run.sh` + money (`PQ_PAY_BIN` = `pq-pay-docker.sh`, Linux `pq_pay` `62d06e57…`) + browser (`RUN_BROWSER=1`), run 1 | `6c8ab15f…` (code `9427f1ef`, = nested tree at `506a969a`) | **FAIL** at "the indexer did not log its reconnect". `/ready` was ready again 5 s after the node restart; the raw loop re-verifies every 5 s, so its `Verified kaspad source available again` came after the single check. The log was lost with the work dir; the cause is inferred from run 2, whose log shows `Lost the verified kaspad source` → five 5-s waits → `Using kaspad … (epoch 2)` → the marker. Harness fixed (await, 30 s) | `run-money-browser/run.log` |
| run 2 | same | Not counted: the script was edited while it ran (bash reads scripts incrementally) and the run was stopped | `run-money-browser-2/` |
| run 3 | same | **FAIL (environment)** in the browser phase: Chromium headless shell not installed on the host. Every earlier step passed, money and reorg included | `run-money-browser-3/run.log` |
| run 4: `g5/run-live.sh` (`KASPAD_BIN`/`MINER_BIN` = `target/release` `626b0f03…`/`13d16dd8…`, `INDEXER_BIN`, `PQ_PAY_BIN`, `RUN_BROWSER=1`, `LIVE_SHOTS_DIR`, `LIVE_OUTAGE_SHOTS_DIR`) | same | **`== PASS`, exit 0.** Clean backfill, node/SQL oracle, API 12 passed, restart/SIGKILL/restart equal; wrong genesis refused (exit 1, DB unchanged); stored network renamed → refused once, `/ready` 503; busy chain 1,680 blocks in ~90 s (18.7 blocks/s), ready 176/176; node down 30/30 not ready (`source_unavailable`); ready again 2 s after restart, 88/88, resumed from the cursor, 1 stored block re-fetched; **money**: two chained PQ payments (`fce5d534…`, `b285e0d4…`), node = PostgreSQL = REST, indexer SIGKILL + restart equal; **reorg**: node B's heavier branch removes and re-accepts a spend (`b60610b1…`); **browser**: `Browser qualification: 10 passed, 0 skipped, 0 failed, 0 flaky`; `Browser outage: 1 passed` (node, API and socket restarts under one open page) | `run-money-browser-4/run.log`, `keep/` (work-dir logs), `shots/`, `outage/` |
| **H5** (`LIVE_H4_ARTIFACT`): the genuine `wallet-h4-9e18263106c6…` artifact of master's own Wallet Stage B run 49468640821 (receipt `label` H4, wallet and mining commit `9e182631`, mining run 49468640751; `h4-artifact.sha256` verified), run by `run.sh` in a `linux/amd64` `python:3.11-trixie` container (`--network host`, Rosetta; its `kaspad` needs glibc ≥ 2.38) with the artifact's `kaspad` `273a3cd7…`, Linux `miner-agent` `65adfc1c…` and Linux Rust writer `17738b1e…` (rustc 1.96.0, code = nested tree at `506a969a`), Go 1.24.4, PostgreSQL 15 on host networking. Script: `g5/h5-in-container.sh` | `17738b1e…` | **`== H5 money checkpoint and restart PASS`, `== PASS`, exit 0.** API (H5 subset) 4 passed; `test_live_h4` passed before and after restart/SIGKILL/restart (H3 reward `ab377766…:0`, H4 spend `23b9eeac…`, sink `b9ffba9e…`); wrong genesis and wrong network refused, DB unchanged. **Browser not run in H5** (`RUN_BROWSER` unset: no Chromium/Docker socket in that container) | `h5-run/run.log` |
| `integrated.sh` run 1: `g5/run-integrated.sh` (three macOS nodes, Linux `kaspa-cli` `ba5e79ad…` built from this tree's root (`= master`), `WALLET_E2E` = this tree's `wallet/e2e`, `PG_TOOLS="docker exec -i …"`) | `6c8ab15f…` | **FAIL** at step "recovery: wrong-chain RPC endpoint refused, restored copy intact" after 38 passed steps, 58/58 tests. The writer refused the simnet endpoint and wrote nothing, but classified it `unknown_identity` (no PQ identity) where the step expects `wrong_chain`. CI run 49484679874 failed the same way. Fixed in `fb574d2f` | `integrated-1/run.log`, `integrated-1/evidence/` |
| `integrated.sh` run 2 | `331933a5…` (`fb574d2f`) | **`== INTEGRATED PASS`, exit 0: 47 steps, 86 tests executed, 86 passed, 0 failed, 0 skipped.** Three pq-devnet-1 nodes, real PoW, wallet-CLI payments with change, maturity refusal, node B stop/restart on its data, lagging source never used and failover to A, active source C stopped under the running writer and the same process continued on A, partition with a heavier branch (payment removed, then accepted again and counted once), writer SIGKILL, API and socket restarts, `pg_dump` → `pg_restore` and resume on the restored copy, **wrong-chain endpoint refused as `source_wrong_chain`** with the restored copy unchanged and `/ready` 503, wallet backup → clean profile → recovered output pays. `provenance.json` names the writer (`rust`, sha256 `331933a5…`, source `fb574d2f`); `MANIFEST.sha256` verifies | `integrated-2/run.log`, `integrated-2/evidence/` |

**Defect fixed during G5 (`fb574d2f`).** `classify` returned `unknown_identity` for any node without the three PQ identity fields. A simnet node reports its own genesis in `GetServerInfo` (`rpc/service/src/service.rs:1549`) but no PQ chain id. Such a node is now `wrong_chain` when its genesis is not the profile's; without a reported genesis it stays `unknown_identity`, and a PQ node's mismatch keeps the `verify_pq_identity` error. Regression: `test_wrong_genesis_or_network_fails_closed` case 5, which fails with the branch disabled. `cargo test --workspace -- --include-ignored` with PostgreSQL: **160 passed, 0 failed, 0 ignored**; clippy `-D warnings` clean; rustfmt on `manager.rs` only.

**CI with the Rust writer at `506a969a`** (logs inspected; `fb574d2f` is the fix, results for the final head are reported outside this file):
- Services live-chain qualification run 49484679874: job `live` **success**: `indexer writer: rust b06239e7…`; the rehearsal (`run.sh` with money, reorg and browser) `== PASS`, `Browser qualification: 10 passed`; **H5 with the browser**: `H5_JOIN=PASS (sibling mode; H4 run 48307677962, Mining run 48224576042; exact node/SQL/REST/browser money checkpoint and restart)`, `Browser qualification: 10 passed`. Job `integrated` **failure** at the wrong-chain step, the same `unknown_identity` classification as local run 1 (fixed in `fb574d2f`).
- Services release bundle run 49484679748: **success** in all five jobs. `release.py build` with `services/bin/qaspa-indexer` (A and B), `REBUILD_COMPARE identical 320/320 files; 0 differ` (the Rust writer rebuilds bit-identically on two runners), clean install from the bundle (RUNBOOK.md), and the closed pilot rehearsal (`pilot.sh`, 3 nodes, restarts, reset; `Indexer loop ready.` from the bundled writer). This is G7 input only; G7 (a sealed bundle cutover, restore and a distinct A→B update) is not claimed.
- Services Python run 49484679670: **success** (release-bundle tests on Linux, no skips allowed; indexer-rust job).
- Tests run 49484679750: **failure** in the root `kaspad/tests/newer_db_version.rs` (`newer_db_requires_confirmation_and_preserves_refused_data`: exit status `None` instead of `Some(1)`). The root tree is identical to master `9e182631`, whose Tests run 49468640792 passed; nothing in this branch touches it. Not claimed as a pass; it runs again on the next head.

**Not run / not claimed:**
- Locally, H5 ran without the browser (no Chromium/Docker socket in the Linux container); H5 with the browser is the CI run above.
- `pilot.sh` start/restore/reset by hand, a distinct A→B update, the sealed cutover (G7).
- G4 live pruned/archival and transitional IBD: still **PARTIAL** (PostgreSQL-test evidence only).

### Compose (step 3): not changed

Aligning `services/docker-compose.yml` with `pq-devnet-1` and the single Rust writer is not a small, self-contained change:
- the `qaspad` service runs `--testnet`; the Rust writer accepts only the trusted profile `pq-devnet-1`, so the node would have to move to `--pq-devnet` (a topology change, I5/I6 owner decision 1: C/N) or a second profile would be needed (C/N);
- master's own `socket` CI job asserts `--testnet` in Compose ("Testnet Compose keeps the legacy notification path") and an empty socket `EXPECTED_GENESIS_HASH`;
- `db-filler` sets `ENABLE_STEALTH_INDEXING: "true"` (the Rust writer refuses it, D3), and the explorer is built for `qaspa-testnet`/`kaspatest`.

Compose therefore keeps the Python writer; nothing was changed. It needs the C/N decision first.

### Gate status after G0/G5

| Gate | Status |
|---|---|
| G0 | **PASS** on #55's merged baseline; #84 PENDING (no Rust-relevant change, no conflict) |
| G5 | **PASS locally and in CI with the Rust writer as the single writer**: `run.sh` money + reorg + browser (local run 4, CI), H5 (local Linux without the browser; CI with the browser, `H5_JOIN=PASS`), `integrated.sh` (local run 2 at `fb574d2f`; CI at the new head pending) |
| G4 | PARTIAL PASS (unchanged; live pruned/archival and transitional IBD not produced) |
| G7, G8 | NOT RUN (later tasks) |

## G7: installed cutover, rollback, restore and a distinct A→B update; final G3 (15 December 2026)

Everything ran on installed, sealed bundles in one native **arm64 Ubuntu 24.04** OrbStack container (`--init`, PostgreSQL 16.16 as a system service, Python 3.11/3.10, Node 22.21.1), as the unprivileged operator `qaspaop`, the same host method as the #55 installed-bundle acceptance (11 December). Native arm64 gives real `pidfd`, which `pilot.sh stop` and master's `pilot.py` need; under linux/amd64 emulation `pidfd_open` is ENOSYS. The bundles' x86_64 ELFs (nodes, miner, API, Rust writer) run through Rosetta with the amd64 glibc loader. Every RUNBOOK/PILOT block was extracted from the installed bundle's own document and run in a fresh `bash --norc -euo pipefail` (`steps/<label>.{sh,log}`, `steps.tsv` with the exit codes). The node/miner lifecycle is master's C/N launcher `testnet/pilot/pilot.py` (`git archive` of `9e182631`, unmodified): 3 `pq-devnet-1` nodes, 2 miners (corpus keys 0 and 1 as payouts, `target_bps` 4), `binary_dir` = the PILOT.md `node-bin` directory, never the bundle. Evidence is in the session scratchpad `g7/evidence/`.

### Identities

| | Commit | Source | Tar SHA-256 | Seal (`artifact-inputs.sha256`) | Writer |
|---|---|---|---|---|---|
| P (Python writer) | `9e182631` (master) | CI Services release bundle run 49468640787 | `210c2de3…` | `8415a261…fc4d735` | `services/indexer/main.py` |
| A (Rust writer) | `50837cbf` (#98) | CI run 49490812309 | `99f04c57…` | `6a07a138…2b77461` | `services/bin/qaspa-indexer` `f91c78f3…` |
| B (Rust writer) | `43cc71b4`, signed, **not pushed**: `50837cbf` + one `info!` line before `Indexer loop ready.` in `indexer/src/main.rs` | built locally (below) | `0f498977…` | `b4316e95…f2955` | `e44b9004…` |

- **Step 1, A verified: PASS.** The downloaded tar's SHA-256 and seal equal the CI log's `BUNDLE commit … seal … tar …` line; RUNBOOK `fetch` (`verify_bundle`) and `verify` of A: `RELEASE_BUNDLE=VERIFIED 50837cbf…`, rc 0 (`steps/a-verify-*`). The same for P (`steps/p-fetch`, `p-verify`). The CI-built A was used; it was not rebuilt as a whole.
- **B.** The writer was built in a linux/amd64 `ubuntu:24.04` container with the CI paths (`/home/runner/work/qaspa/qaspa`, `/home/runner/.cargo`), rustc 1.96.0 (`rust-toolchain.toml`), protoc 27.1, `SOURCE_DATE_EPOCH` = commit time, `cargo build --release --locked -p simply-kaspa-indexer`. B's root tree, `services/api` and `services/explorer` equal A's (checked with `git rev-parse`), so B was staged from A's verified build outputs plus B's writer and sealed by B's own `release.py generate`; `release.py verify --repo` (source recomputed): `RELEASE_BUNDLE=VERIFIED 43cc71b4…`. B differs from A in exactly 5 sealed files: `services/bin/qaspa-indexer`, `services/indexer/rust/indexer/src/main.rs`, `source.txt`, `source-tree.txt`, `release-manifest.json`. Deviation: `release.py build` (root workspace, Go, npm) was not rerun for B.
- **Rebuild check of A's writer.** The same container built `50837cbf`'s writer: `7ab64ea9…` vs CI's `f91c78f3…`. Same size (10,346,464 bytes); 21 bytes differ: the 20-byte GNU build id and one character of the `.comment` string `GCC: (Ubuntu 13.3.0-6ubuntu2~24.04.2)` vs the runner's `~24.04.1` (the container's newer gcc package). No code or data difference.

Host deviations (as on 11 December): RUNBOOK `prerequisites` fails only at its `Linux x86_64` line (aarch64), and `install`'s `ldd` check is vacuous on arm64 (the x86_64 loader was used: `/lib64/ld-linux-x86-64.so.2 --list` resolves the writer). The Rust writer needs `libssl.so.3`, so `libssl3t64:amd64` was added to the container. It ships with Ubuntu 24.04 x86_64. This exposed defect D1 below. The first `configure` was refused by preflight 9 (`example-db-password`) because the database password was the example's; a different password was set, and that is not a defect.

### Step 2: install P, history with payments, cutover P→A — PASS

1. RUNBOOK `fetch`, `verify`, `install`, `configure` of P; PILOT.md `node-bin` (places P's `kaspad`/`miner-agent`/`kaspa-cli` at `/srv/qaspa/node-bin/9e182631…`, read-only, `SHA256SUMS` checked); `pilot start --nodes-only`, `pilot start` (3 nodes `identity=True synced=True peers=2`, 2 miners); PILOT.md §2 `pilot.env` (the three appdirs of `pilot.py`), `pilot.sh configure`, `pilot.sh start`: `PREFLIGHT=PASS`, schema 4, **STATUS=OK** with the Python writer (`p-pilot-start.log`).
2. History: PQ payments with the public corpus keys through the Linux `pq_pay` (sha256 `62d06e57…`, the G5 binary), submitted to all three nodes, including chained spends (key0→key2, key1→key3, key2 spends the output it received →key3, key0→key1). 9 payments in all across the writers (`payments.jsonl`).
3. Each checkpoint below pauses the miners (`pilot miner stop`), waits until the cursor is the node's sink (`live_check.wait_caught_up`) and runs `g7/scripts/consistency.py`. It compares the node's UTXOs (`getUtxosByAddresses`, minus the virtual tail), the PostgreSQL `utxos` rows and REST `/addresses/<a>/balance` for corpus keys 0–3, and for every payment `transactions.is_accepted`, REST `/transactions/<txid>` (`is_accepted`, exact outputs) and the removal of the spent outpoints. It also checks `/ready` and `pilot.sh status`.
4. **Single writer.** While P's Python writer ran, A's binary was started on the same database: `Refusing to start: another indexer process is writing this database`, rc 1. After the cutover, P's `main.py` was started on it: `RuntimeError: another indexer process is writing this database`, rc 1. `pg_locks` shows the writer lock (`classid 29025`/`objid 1936744704` = `0x7161737061_00`) held by the Rust writer's session (`Holding the indexer writer lock (session 4069)`). After each swap `ps` shows only the new writer; the fence (`…_02`) is exclusive at start and shared per write unit (I1.3).
5. PILOT.md `update` P→A (block verbatim, `NEW_SEAL`/`NEW_COMMIT` = A), rc 0 in 26 s: `verify_bundle` VERIFIED, same Genesis/Chain ID and schema 4, `pilot.sh stop`, `backup`, swap, venvs/Explorer reinstalled, `pilot.sh start` → `Holding the indexer writer lock` → `Start hash: 45e136d2…` (the Python writer's stored cursor) → `Indexer loop ready.` → **STATUS=OK**.

| Checkpoint | Writer | Cursor | blocks / transactions / utxos | Payments node = DB = REST | `/ready` |
|---|---|---|---|---|---|
| 1 P history | Python | `c6b19d38…` | 343 / 347 / 342 | 4/4, addresses 4/4 | ready |
| 2 before P→A | Python | `45e136d2…` | 399 / 403 / 400 | 4/4 | ready |
| 3 after P→A | **Rust A** | `45e136d2…` (same) | 399 / 403 / 400 (all `vars` and row counts identical: no reindex) | 4/4 | ready |
| 4 payments under A | Rust A | `46e39d67…` | 540 / 546 / 543 | 6/6 | ready |

6. **Explorer, live** (headless Chromium 143 against the installed Explorer at 127.0.0.1:3000, `browser-a1/`). The script is the 11 December one; `locale: "en-US"` was added because the container has no `LANG` (Chromium's `en-US@posix` broke `toLocaleString`; an environment artefact, not a product defect). Result **PASS**: `Index current`; Socket.IO `new-block` frames on the page; the indexed supply moved without a reload and equals `/info/coinsupply`; the key-0 address balance equals the API and follows new rewards; then `pilot restart` (C/N) under the open page. The Rust writer logged `Lost the verified kaspad source` → `Using kaspad 127.0.0.1:16620 (epoch 2)` → `Verified kaspad source available again; resuming from cursor …`. `/ready` was ready again, the frames resumed, with 0 reloads and 0 new websocket connections; console errors: 0.

### Step 3: restore, rollback A→P, P→A again — PASS

- **RUNBOOK §7–§8 with A installed.** `restore` restores `backups/latest.dump`, the dump the P→A update wrote of the Python-written database, into an isolated database. The identity receipt matched and preflight passed. `resume-restored` then ran with A's Rust writer: `Start hash: 45e136d2…` (the dump's cursor), resumed to the node sink, stopped. Both rc 0.
- **PILOT.md `rollback` A→P** (block verbatim), rc 0 in 27 s: `pilot.sh status`, `stop`, every service verifiably stopped, live schema 4 = P's, A moved to `bundle.failed-…`, P renamed back, venvs/Explorer, `pilot.sh start` → **STATUS=OK**. The Python writer logged `Start hash: c55b1a34…`, which is the cursor the Rust writer stored.
- **Rust-written rows after the rollback.** They stay. The Python writer reads them as its own: no reindex, no rewrite, and the cursor and every row count are unchanged across the rollback. A new payment under P (`a5911498…`) is consistent together with the two payments made under A.
- **P→A again** (PILOT.md `update`), rc 0 in 27 s: same cursor, identical rows and `vars`.

| Checkpoint | Writer | Cursor | blocks / transactions / utxos | Payments |
|---|---|---|---|---|
| 5 before restore/rollback | Rust A | `c55b1a34…` | 2,022 / 2,028 / 2,023 | 6/6 |
| 6 after rollback A→P | **Python** | `c55b1a34…` (same) | 2,022 / 2,028 / 2,023 | 6/6 |
| 7 payment under P | Python | `cca89289…` | 2,163 / 2,170 / 2,167 | 7/7 |
| 8 after P→A again | **Rust A** | `cca89289…` (same) | 2,163 / 2,170 / 2,167 | 7/7 |

### Step 4: A→B between two Rust bundles — PASS

PILOT.md `update` A→B (block verbatim, `NEW_SEAL b4316e95…`, `NEW_COMMIT 43cc71b4…`), rc 0 in 28 s: `RELEASE_BUNDLE=VERIFIED 43cc71b4…`; explorer SIGKILL after 15 s as documented; socket, api and indexer stopped; then `pilot.sh start` → **STATUS=OK**. The new writer logged `Holding the indexer writer lock` → `Start hash: 47df79d2…` (A's cursor) → **`Scratch bundle B (local G7 acceptance build, not for release)`** → `Indexer loop ready.`. Its executable is `/srv/qaspa/bundle/services/bin/qaspa-indexer`, sha256 `e44b9004…`; the installed manifest names commit `43cc71b4` and seal `b4316e95…`.

| Checkpoint | Writer | Cursor | blocks / transactions / utxos | Payments |
|---|---|---|---|---|
| 9 before A→B | Rust A | `47df79d2…` | 5,268 / 5,276 / 5,273 | 8/8 |
| 10 after A→B | **Rust B** | `47df79d2…` (same; `vars` and rows identical, no reindex) | 5,268 / 5,276 / 5,273 | 8/8 |
| 11 payment under B | Rust B | `c4ca4995…` | 5,408 / 5,417 / 5,414 | 9/9 |

After A→B, a post-update payment (`2e83b533…`) was consistent across node, DB and REST, and the browser run repeated on B (`browser-b/`) **PASS**, including a second `pilot restart` with 0 reloads. The nodes and miners ran from `node-bin` throughout and were never stopped by any Services step (`require_bundle_unused` passed four times). The 11 December F1 (`binary_dir` inside the bundle) therefore does not apply.

### G3 on the final tree: fresh Python DB vs fresh Rust DB vs the mixed-writer pilot DB

While the pilot ran, two fresh databases of the same chain were written from Genesis. `g3_py` was written by P's Python writer (master `9e182631`, = this branch's Python writer). `g3_rs` was written by A's Rust writer `f91c78f3…` (= the writer at this branch's head; later commits do not touch `services/indexer`). Both ran from copies outside the bundle. The pilot database `qaspa` was written by P → A → P → A → B. At a paused checkpoint (miners stopped, all three cursors = the node sink, then 25 s for the mappers), `qualification/g3_parity.py` (P's `tests.oracle` and `tests.live_check`, node 1) and `g3_rest.py` (the bundle's API binary on three ports, `RATE_LIMIT_ENABLED=false`, the same node; normalizations unchanged, #105 not merged) compared each pair.

| Stage | Node blocks | DB vs DB (13 tables) | Each DB vs node oracle | REST |
|---|---:|---|---|---|
| stage1, python vs rust | 2,346, 2 tips | EQUAL; `vars` differ in `backfill_target_daa`, `raw_last_block_hash` | EQUAL (blocks 2,347, raw 2,354, accepted 1,571, unspent 2,350, history 2,364; cursor = checkpoint) | 16,495 requests, **EQUAL** (58 unordered lists sorted in 20 requests) |
| stage1, python/rust vs pilot | same | EQUAL; `vars` differ in `backfill_target_daa`, `coverage_address_mapping` (+ `raw_last_block_hash` for rust) | EQUAL | 16,495, 1 difference: `/ready` (7 below) |
| **stage2 (final)**, python vs rust | 5,493, 1 tip | **EQUAL** (`address_tx` 5,518, `block_parents` 24,009, `blocks` 5,494, `transactions` 5,503, `transaction_blocks` 5,504, `tx_outputs`/`tx_id_address_mapping` 7,149, `tx_inputs` 9, `utxos` 5,500; `mldsa_*`/`stealth_outputs` 0) | EQUAL (blocks 5,494, raw 5,503, accepted 4,666, unspent 5,500, history 5,518; both cursors = checkpoint `66c98141…`) | **38,532 requests, EQUAL** (45 unordered lists sorted in 23 requests) |
| stage2, python vs pilot, rust vs pilot | same | **EQUAL** | EQUAL | 38,532, 1 difference each: `/ready` (7 below) |

`g3_parity` exit 0 for all three stage2 pairs, with `--vars-ignore backfill_target_daa,raw_last_block_hash,coverage_address_mapping`; the ignored keys are still printed as `NOTE`. Every difference is explained:
- `backfill_target_daa`: the sink DAA when the writer bound the database (difference 5 of I6). The values are 2,219 (Python), 2,221 (Rust) and 41 (the pilot, bound by P's first start).
- `raw_last_block_hash` (stage1 only, 2 tips): the raw walk's last stored block, written and never read (difference 3 of I6). It is equal at stage2 (1 tip).
- **7 (new; observation history, both writers): `coverage_address_mapping` is absent in the pilot database and `""` in both fresh ones.** Both mappers write the key only when its value changes, and an absent key reads as `""` (`KeyValueStore.get_in(...) or ""`, the Rust port the same). A fresh backfill is "behind" once, which writes the key and later clears it to `""`. The pilot's first start (P, 66 blocks) was never behind, and neither A nor B ever was on that database, so the key was never written. The API lists `coverage.views` from the keys present, so `/ready` shows `address_mapping: complete` on the fresh databases and no `address_mapping` entry on the pilot. This is the only REST difference; `status`, `checks` and every other field are equal. *Observation for the API/indexer owner (S): a view without a stored key could be reported as `complete`, or both writers could write the key at bind time.* It is not a writer disagreement and not a node disagreement.
- `block_time` (difference 6 of I6) did not appear: every database observed the chain in the same order.

**G3: PASS** on the final tree: Python and Rust written from Genesis are equal in every table, in the node oracle and in 38,532 REST requests. The mixed-writer pilot database written by Python, Rust A and Rust B in turn is equal to both in every table and against the node. The only differences are explained bind-time and observation-history `vars` and their `/ready` view.

### Defects found and fixed

- **D1 (`c38b987a`, `0a2e6789`): RUNBOOK `install` did not check the Rust writer's libraries, and its check could not fail except for the last executable.** The loop covered only `built-cli/{kaspad,kaspa-cli,miner-agent,stratum-bridge}`, so `services/bin/qaspa-indexer` (`libssl.so.3`) and `services/bin/api` were left out. Its `! ldd … | grep 'not found'` lines are exempt from errexit, so a missing library of any of the first three printed `not found` and the step still succeeded. Now every ELF component of `release.COMPONENTS` must exist, and any `not found` stops the step and names the executable. Regression: `test_runbook_steps.InstallResolvesEveryBundledExecutable` runs the step's loop with a fake `ldd`; on the previous text it fails 7 times (kaspad with a missing library passed, api and the writer were never checked). Live, on `ubuntu:24.04` x86_64 with A's binaries (`evidence/ldd-loop-amd64.log`): libssl present → old and new rc 0; `libssl.so.3` removed → old rc 0, new rc 1 with `services/bin/qaspa-indexer: a shared library is missing on this host`. Release-bundle tests on macOS: 120 ran, OK, 44 skipped (Linux/PostgreSQL cases; CI runs them on Linux).
- No defect was found in the Rust writer.

### NOT RUN / not claimed

- `release.py build` of a whole bundle locally (B reuses A's verified non-writer outputs; see above); `release.py compare` of a local rebuild against CI's (only the writer was rebuilt: equal except the build id and the gcc package revision).
- A host that is literally Linux x86_64: this run is arm64 + Rosetta, as on 11 December. The `prerequisites` arch line and the `install` `ldd` check are therefore not exercised for real here; the clean-install CI job runs them on x86_64.
- The separate **non-author runbook pass** (G7 asks for one): every step here was run by the author.
- Wallet-CLI (`kaspa-cli pq`) payments: payments used the corpus keys through `pq_pay`, as G5 did. The custody-covered pilot wallets and two human participants are not covered.
- Node-binary update and C/N launcher changes; long-running operation.

### Cleanup

The containers `g7-pilot`, `g7-build` and `g7-lddcheck` (every node, miner and service in them), the image `g7-host:local` and the volume `g7-build` were removed, and so were the downloaded and built bundle tars. Kept in the session scratchpad `g7/`: the evidence, B's seal, manifest and file list, both writer binaries, and the scratch clone with B's commit (never pushed).

### Gate status after G7

| Gate | Status |
|---|---|
| G7 installed cutover | **PASS on the installed pilot** for the steps above (sealed A and B, verify before execution, P→A cutover with cursor continuity and a single writer, restore §7–§8, rollback A→P and P→A, a distinct Rust A→B update, post-update payment/API/Socket.IO/browser). **Open:** the separate non-author runbook pass. |
| G3 parity | **PASS on the final tree** (stage2 above), plus the mixed-writer pilot database |
| G8 | NOT RUN (independent review, upstream exercise, owner adoption) |

## Linux x86_64 with the pinned 1.96.0 toolchain: CI evidence on `912b5513` (16 December 2026)

Several receipts above list "Linux x86_64 and the pinned 1.96.0 toolchain" as NOT RUN, because the local runs were macOS arm64 (host 1.98.1) or arm64 + Rosetta. Since I5, the CI on GitHub-hosted `ubuntu-24.04` x86_64 runners builds the writer with `rustup toolchain install 1.96.0` (log: `1.96.0-x86_64-unknown-linux-gnu installed - rustc 1.96.0 (ac68faa20 2026-05-25)`) and runs it as the only writer (`INDEXER_WRITER: rust`, the default). This section records what those runs on the branch head `912b5513` exercise. Nothing here was rerun locally; it is read from the CI logs.

**Services live-chain (run 49517795386), job "Real PostgreSQL, PQ node, REST, Socket.IO and browser": success.** The writer prints `simply-kaspa-indexer v2.3.1-beta1 (upstream 5e7ffb7e), Qaspa adaptation` and `indexer writer: rust f91c78f3…ff15`. Stages, each with its checkpoint test passing:
- clean backfill and graceful stop; checkpoint node = PostgreSQL = REST (40 blocks, 38 UTXOs);
- restart over the same database, crash (SIGKILL), restart;
- refusal of a configured genesis that differs from the stored one, and of a node whose network differs from the stored identity;
- busy chain: two miners at target-bps 10, 1,753 blocks in about 90 s, `/ready` ready in 180/180 samples;
- node stop under the writer (`/ready` not ready in 30/30 samples), node restart, the writer resumes from its cursor (DAA 1784 → 2728, 1 stored block re-fetched), checkpoint at 2,729 blocks;
- ordinary PQ spends through the Rust raw path: pay1 key0→key1 1,234,567,891 (txid `8f478fb2…4f0f`), pay2 key1→key2 1,000,000,000 spending pay1:0 (`5f85e2de…b64f`); node = PostgreSQL = REST (7 passed), then the same after a writer SIGKILL and restart;
- a live reorg: node B forks before pay3 (`170e136a…1455`), mines a heavier branch while disconnected and reconnects; pay3 goes accepted → removed (`accepted=False`, no accepting block) → reaccepted by a new chain block; each stage 5 passed;
- the Playwright live-chain suite, 4 passed.

**Same run, job "Integrated Stage B E2E (3 nodes, wallet CLI, SQL/REST/socket/browser, recovery)": success**, `Integrated qualification: PASS; steps passed=47; tests executed=86 passed=86 failed=0 skipped=0`, with the writer `/home/runner/work/_temp/bin/simply-kaspa-indexer`. It covers wallet-CLI (`kaspa-cli`) payments p1–p3 with change, source failover between nodes A/B/C, a partition and a reorg of a wallet payment (removed with the raw row kept, then reaccepted and counted once), a writer SIGKILL while mining, API and socket restarts, `pg_dump` → `pg_restore` and resume on the restored database, refusal of a wrong-chain RPC endpoint, and a wallet restore from backup.

**Services release bundle (run 49517795492): all five jobs success.** Builds A and B both report `RELEASE_BUNDLE=VERIFIED 912b5513… digest 32c115d6…`. "Clean install from the bundle only" runs the bundle's RUNBOOK steps on x86_64: `prerequisites` ok (the `Linux x86_64` line is real here), `install` ok (its `ldd` loop now covers `services/bin/qaspa-indexer`, see D1 in G7), then `configure`, `start-node`, `preflight` and the rest to `== REHEARSAL PASS`. "Closed pilot rehearsal" runs `pilot.sh` with 3 nodes, a paced miner, restarts and a reset to `== PILOT REHEARSAL PASS`.

**What this closes.** For the live paths above, "Linux x86_64 and the pinned 1.96.0 toolchain" is no longer NOT RUN: live ordinary PQ spends through the Rust raw path (the I2 gap), a live reorg/removed-chain on the stored tables (the I3 gap, here end to end on the database, not as a V1-vs-V2 comparison), writer crash/restart and node restart, and the RUNBOOK `prerequisites`/`install` steps on a real x86_64 host.

**Still NOT RUN / not claimed:**
- The I0.4 RPC probe itself on Linux x86_64, and a live V1-vs-V2 reorg comparison.
- G7's installed cutover, rollback and A→B update on a literal x86_64 host (still arm64 + Rosetta). The CI jobs above install and run one bundle; they do not switch writers or bundles.
- `ConsensusInTransitionalIbdState`, `recycle` after a loss while pooled, and concurrent pooled connections.
- The non-author runbook pass and G8.

**Harness fix found while reading these logs.** `run.sh` printed `line 126: …/indexer.log: No such file or directory` before the writer's first run: in `wc -c <"$work/indexer.log" 2>/dev/null`, the failing input redirection is reported before `2>/dev/null` takes effect. The fallback (`echo 0`) already gave the right offset, so only the message was wrong. The redirection is now grouped (`{ wc -c <…; } 2>/dev/null`). Checked in bash: missing file → offset 1, a 4-byte file → offset 5.

## I6.5 (draft): the Python writer retired from the launch and artifact paths (16 December 2026)

Branch `feat/retire-python-writer`, stacked on #98 (`feat/rust-indexer` at `3ae9346d`). This is a draft prepared before the owner's adoption decision; it is not pushed. Owner decisions applied: (a) retire the Python writer from the launch and artifact paths, keep every read-only probe; (b) the operator markers become Rust-native, changed in the same commit as every consumer; (c) Compose keeps the Python writer (its node runs `--testnet`, the Rust writer accepts only `pq-devnet-1`; a C/N decision).

### Commits (signed, not pushed)

| Commit | Change |
|---|---|
| `24c9b19c` | `run.sh` and `integrated.sh` require `INDEXER_BIN` (an executable). Without it they exit 2 before anything is created. The `main.py` fallback and the Python genesis-refusal branch are removed. `services-live-chain.yml` drops the `indexer_writer` input and always builds the Rust writer. New `test_indexer_writer.py`. |
| `53ca1386` | Rust-native markers in `indexer/src/markers.rs`, together with every consumer (below). |
| `9508b357` | `release.py` LIMITATIONS, the release README and `services/README.md` describe the current state. |
| (this section) | Receipt. |

### Marker wording

| Constant (`indexer/src/markers.rs`) | Text | Was | Consumers changed in the same commit |
|---|---|---|---|
| `READY` | `Indexer writer ready: chain identity verified, indexing started.` | `Indexer loop ready.` | `run.sh`: the start wait, the restart count after the node restart, and the refused-genesis negative check. `integrated.sh`: the lagging-only negative check, the failover start, and the replacement start and restart count. `pilot.sh indexer_ready`; `PILOT.md`; the release README; `tests/startup.rs` (reads the constant). |
| `STOPPED` | `Indexer writer stopped cleanly.` | `Shutdown complete.` | `run.sh` (both graceful-stop checks); `PILOT.md`. |

Each consumer matches the whole text as a fixed string (`grep -F`). `main.rs` logs each marker once, from its constant. `test_indexer_writer.py` checks that:
- `markers.rs` defines exactly these two markers;
- no Rust source repeats their text;
- every consumer contains the wording it waits for;
- no consumer, launch path or writer source still uses the Python wording.

As a mutation check, putting the old `pilot.sh` grep back makes 3 cases fail.

Each bundle's `pilot.sh` matches its own writer: an update or a rollback runs the `pilot.sh` of the bundle it starts. An older bundle (P or A of G7) keeps the old wording, and so does its own `pilot.sh`.

The other Python-compatible lines are unchanged and out of this step's scope: `Node has the expected genesis`, `Refusing kaspad … not on the indexed chain`, `No usable kaspad: {…}`, `No verified synced indexed node yet`, `… resuming from cursor`, and `Start hash:`. RUNBOOK `start-indexer` and the scripts still read them.

### Inventory

| Item | Decision | Reason |
|---|---|---|
| `run.sh`, `integrated.sh` writer selection (`INDEXER_BIN` unset → `main.py`) | CHANGE | `INDEXER_BIN` is required; there is no Python fallback. |
| `integrated.sh` provenance `indexer_writer` | CHANGE | Always the Rust path and its sha256. |
| `services-live-chain.yml` `indexer_writer` input and python branches | CHANGE | Removed; both jobs always build and export the Rust writer. |
| `run.sh`/`integrated.sh`/`pilot.sh` markers, `PILOT.md`, release README | CHANGE | Rust-native wording, in the same commit. |
| `release.py` LIMITATIONS, `services/README.md`, release README contents | CHANGE | Text only. |
| `release.py` COMPONENTS / SOURCE_COMPONENTS / LOCKFILES | KEEP | The writer is already `services/bin/qaspa-indexer`. `services/indexer` is sealed whole as a `git archive`, and its identity is the git tree id that `verify` recomputes offline. Dropping the writer-only files would need a new identity scheme, which is not a narrow change. The bundled probes also import writer-shared helpers (`helper.KeyValueStore` → `dbsession`, `models`). No bundle step runs `main.py`, and LIMITATIONS now says so. |
| `services/indexer/requirements.txt`, `Pipfile.lock` in LOCKFILES | KEEP | The probe venv (`venv-indexer`) is installed from `requirements.txt`. |
| `test_release.py` (`services/indexer/main.py` as a sample source file) | KEEP | The file is still in the sealed tree. The tamper test stays valid. |
| `services-release-bundle.yml` negative case that patches `services/indexer/main.py` | KEEP | Same reason. |
| Read-only probes: `preflight.py` (`KaspadClient`), `ops.sh`/`pilot.sh`/RUNBOOK/`rehearse.sh`/`pilot_*.sh` (`tests.live_check`, `helper.KeyValueStore`), `wallet_demo.py`, `tests/oracle.py`, the `test_live_*` modules | KEEP | Owner decision (a). |
| `run.sh` schema wipe and `db_state` (`dbsession`), `integrated.sh` restored-copy probe (`dbsession`, `KeyValueStore`, `VirtualChainProcessor.durable_cursor`), `tests/test_live_integrated.py` (`durable_cursor`) | KEEP | These are read-only probes that import modules shared with the writer. Those modules cannot be deleted while the probes use them. |
| Python writer modules (`main.py`, `BlocksProcessor.py`, `VirtualChainProcessor.py`, `TxAddrMappingUpdater.py`, `SourceFollower.py`, `stealth_enricher.py`), their unit tests and the CI `indexer` job | KEEP | Compose uses them (decision c), and some probes import from them. |
| `services/docker-compose.yml` `db-filler`, `e2e-tests/explorer/docker-compose.e2e.yml` `db-filler`, `indexer/Dockerfile`, `Makefile` db-filler targets | OPEN (C/N) | This is the one remaining Python-writer launch path. It needs a decision on Compose's `--testnet` node versus the Rust writer's single trusted profile. |
| `indexer/docker/Dockerfile`, `indexer/Procfile` | KEEP / OPEN | Legacy upstream launch files that nothing in CI or the docs uses. They are left for the Compose cleanup. |
| Historical goal docs (`SERVICES_GOAL.md`, `SERVICES_RELEASE.md`, `NETWORK_RECOVERY_RELEASE_GOAL.md`), `api/…/dto.go` comment, Rust port comments naming Python sources | KEEP | Historical references or provenance, not launch paths. |

### Results (macOS arm64, local)

| Check | Result |
|---|---|
| Rust (`cargo test --locked --workspace -- --include-ignored`, `QASPA_TEST_DATABASE_URL` on the disposable PostgreSQL) | **160 passed, 0 failed**. |
| Rust `cargo clippy --locked --workspace --all-targets -- -D warnings` | Clean. |
| `rustfmt --edition 2024 --check` on the changed Rust files | Clean. |
| Root `Cargo.lock` and nested `Cargo.lock` | Unchanged. |
| Python indexer (`pytest -q tests`, `INDEXER_TEST_DATABASE_URL`) | **180 passed, 7 skipped**. The skipped cases are the six `test_live_*` modules, which need a node, and `test_backup_restore_db`, because no `INDEXER_TEST_PG_TOOLS` was set. |
| Release-bundle tests (`python -m unittest discover`, Python 3.11 venv with PyYAML) | **126 tests OK, 44 skipped**. The skips are Linux-only cases on macOS. |
| New `test_indexer_writer.py` | 6 of 6 pass. These 6 are counted in the 126 above. |
| `bash -n` on `run.sh`, `integrated.sh`, `pilot.sh` | OK. |

The base `run.sh` (`3ae9346d`) without `INDEXER_BIN` continued to node startup and exited 1. The new one exits 2 at once.

### NOT RUN

- The live harness (`run.sh` with money, reorg and browser; `integrated.sh`) with the new markers. It needs a node and is run by CI.
- `release.py build` and a sealed bundle with the new writer.
- `pilot.sh start`/`stop` and the RUNBOOK steps on Linux with the new markers.
- The 44 Linux-only release-bundle cases. CI runs them with no skips allowed.
- Compose: unchanged, so not exercised.

### Left for the owner

1. Compose's `db-filler` (both Compose files) is the one remaining Python-writer path. Switching it needs the C/N profile decision. **Decided (second round, below): Compose moves to pq-devnet-1 and the Rust writer.**
2. The bundle still carries the inert Python writer files inside the whole-tree `services/indexer` source component. Should they be dropped from the artifact? That would need a filtered-tree identity (or moving the probes to their own directory) and a change to the verifier. **Decided (second round, below): the Python writer is deleted, so the sealed tree no longer contains it; no identity change was needed.**
3. Should the remaining Python-compatible lines (genesis, refusal, `No usable kaspad: {…}`, resume) also become Rust-native? This step changed only the two lifecycle markers.

### Second round: Compose on pq-devnet-1, the Python writer deleted (owner decision, 16 December 2026)

The owner decided both open items: Compose moves to `pq-devnet-1` with the Rust writer, and the Python writer is deleted.

**Commits:** `dda2fb6d` (Compose on pq-devnet-1 and the Rust writer image), `a7cd03ba` (`durable_cursor` moves into `tests/live_check.py`, the restored-copy probe's only need from `VirtualChainProcessor`), `d6ee6d93` (the Python writer deleted), and the Compose topology commit below.

**Compose topology.** kaspad refuses a `pq-devnet-1` node whose RPC, wRPC or P2P listener is not loopback (`kaspad/src/args.rs`, C/N code, unchanged). A node on the Compose bridge network is therefore refused at startup. Instead:
- the node listens on `127.0.0.1`;
- every service that calls it (`db-filler`, `rest-api`, `socket-server`, and the opt-in `miner`) runs in the node container's network namespace (`network_mode: "service:qaspad"`) and reaches it at `127.0.0.1:16110`;
- the node container publishes the API (8080) and socket (8081) ports; the node's own RPC is not published to the host;
- the API now has the node check enabled (`KASPAD_ENABLED=true`, `KASPAD_RPC_ADDRESS=127.0.0.1:16110`), as in the live-chain harness. Before this change Compose ran the API without a node (`kaspad_enabled: false`), so its `/ready` could never report `node_chain: ok`.
- A fresh chain has only Genesis, so the indexer waits until a miner makes the newest block recent. A new opt-in `miner` service (profile `mining`, `services/docker/Dockerfile.miner`) runs the harness's `miner-agent` (`--threads 2 --target-bps 1`) to `PAYOUT_ADDRESS`, by default the public test corpus key 0 address.
- PostgreSQL runs with TCP keepalive (`tcp_keepalives_idle=10`, `interval=5`, `count=3`). Found in the run below: when the node container is recreated, the namespace its callers share disappears, no FIN/RST reaches PostgreSQL, and the old writer-lock session kept the lock. The restarted indexer was refused ("another indexer process is writing this database") and would have been for about 2 h, the kernel default. The stale session (pid 67, from the previous writer) was seen in `pg_locks` holding lock `0x7161737061_00`.
- The CI Compose check (`services-python.yml`) asserts this contract with the same strictness: loopback listeners, the namespace for all four callers, the API node check, the miner profile and the keepalive settings. Run locally, it fails on `dda2fb6d`'s bridge topology.

**Live Compose run (macOS arm64, Docker Desktop, images built from this tree):**
- `docker compose --profile mining up`: node, migrate (schema 4), Rust writer, API, socket, explorer and miner all start.
- The writer logs the READY marker and stores and accepts the mined blocks (227 blocks, 226 accepted transactions at the end).
- API `/ready`: `ready`, every check `ok` including `node_chain` and `freshness`. Socket `/ready`: `ready`, `node_subscription: ok`. Explorer: HTTP 200 on port 3000.
- Recovery: a Compose-ordered recreate of the node brought the writer back to READY in 13 s; `docker rm -f` of the node container under a running writer, then `up`, in 55 s (including an explorer build). Neither had a writer-lock refusal. With the default keepalive, the first recreate left the writer refused until PostgreSQL was restarted.
- Cleanup: every container, volume, network and image of the run was removed.

**Python writer deletion.** Removed: `main.py`, `BlocksProcessor.py`, `VirtualChainProcessor.py`, `TxAddrMappingUpdater.py`, `SourceFollower.py`, `stealth_enricher.py`, `config.py`, `utils/`, `kaspad/KaspadMultiClient.py`, both Python Dockerfiles, `Procfile`, `Pipfile`, `Pipfile.lock`, the upstream image workflows under `services/indexer/.github`, and 7 writer test modules (the Rust workspace holds their ported cases). Kept, because a harness, pilot, RUNBOOK or preflight step imports them: `tests/live_check.py`, `tests/oracle.py`, the `test_live_*` modules, `dbsession.py`, `helper/KeyValueStore.py`, `models/`, `kaspad/KaspadClient.py`, `KaspadThread.py` and the generated stubs. The sealed bundle tree no longer contains the writer; the tamper cases now edit `tests/live_check.py`. The Services Python `indexer` job is probe-only and is now named "Indexer probe tests (gRPC client, models; live-node modules skip)"; master has no branch protection or ruleset, so no required check changes.

**Tests:** release bundle 128 OK, 44 skipped (Linux-only on macOS), including `test_indexer_writer.py` 8/8; Python indexer probes 9 passed, 6 skipped (live-node modules); the CI Compose check passes on this tree and fails on the bridge topology.

**Still open / NOT RUN:**
- `services/e2e-tests/explorer/docker-compose.e2e.yml` builds on `testnet/compose`, whose nodes run `--devnet` on bridge addresses (C/N). Its `db-filler` is the Rust image now, but the stack cannot index until those nodes run `pq-devnet-1` on loopback. It is a manual stack, not run in CI. OPEN for the C/N owner.
- The live-chain harness, `integrated.sh` and a sealed `release.py build` on this tree (CI runs them); the 44 Linux-only bundle cases.
- #106 and #107 (stacked on #98) also edit Python writer files: after this deletion their `BlocksProcessor.py`, `TxAddrMappingUpdater.py`, `tests/test_accepted_state_db.py` and `tests/test_recovery_db.py` hunks are moot, and #106's `BLOCK_TIME_LOCK_ID` in `dbsession.py` would be unused.

## G8 independent review: first pass (16 December 2026)

A fresh reviewer read the writer cold at `3ae9346d`. It was given only the code and the review areas, not the author's conclusions. It found the money path (acceptance, reorg, spends, UTXO, address history, replay and crash idempotency) and single-writer safety (lock, write fence, epoch) sound, with no defects. SQL has no injection, and the 65535-parameter limit and amount/score conversions are respected.

**Fixed in this commit:**
- **H1 (high).** `tx_inputs.sequence` is BIGINT, and the consensus value is u64. The mapper refused values above `i64::MAX`. `u64::MAX` is consensus's final sequence (`MAX_TX_IN_SEQUENCE_NUM`), bit 63 is `SEQUENCE_LOCK_TIME_DISABLED`, and the mempool standardness check does not look at sequence. One standard transaction from any user would therefore have stopped every Rust writer for good: the refusal is fatal, and each restart meets the same block again. The Python writer had the same flaw (BigInteger overflow). Sequence is now stored as its bit pattern (`as i64`, read back with `as u64`). No API or socket query reads it.
- **M1 (medium).** The same applies to `script_version` (u16 → SMALLINT) and `previous_outpoint_index` (u32 → INTEGER), which a miner controls. Both are now stored as bit patterns. An outpoint index above `i32::MAX` cannot name a stored output, so its input simply stays unresolved; the API's `script_version <> 16` filter is unaffected.
- **Test.** `mapping/src/tests.rs` now asserts that `u64::MAX` and `1 << 63` sequences, a `u32::MAX` outpoint index and a `u16::MAX` script version map and round-trip, where it used to assert the refusal.
- **Remaining checked conversions,** consensus-bounded and not user-controlled: header blue score, DAA score, timestamp and version, parent level, output and input positions, amounts (below `MAX_SOMPI`), mass and block time.

**M2, fixed in the next commit.** The address mapper's unresolved-input list counted inputs of transactions that are not accepted. A miner merging more than 10,000 never-acceptable inputs (spending outputs that never existed) could therefore pin `address_mapping_unresolved_overflow` and keep address history reported incomplete for good. This was ported from Python. The reviewer's suggestion, keeping only accepted ids, would lose an input whose transaction is accepted later. Instead:
- the list keeps inputs of accepted transactions first, then the lowest others;
- when some do not fit, the lowest of them is the durable rescan bound, so every one that does not fit is rescanned, and the bound clears only when the complete set fits again;
- only accepted inputs that do not fit make the overflow gap.

The two existing overflow tests now expect no gap while nothing is accepted. They keep every later assertion: the rescan still finds the late input once it is accepted. The new test `unaccepted_unresolved_inputs_beyond_the_limit_never_pin_readiness` (limit 0) covers junk inputs that never pin readiness, and an input accepted later that becomes the overflow gap. The previous rule fails it and both updated tests.

**Open (not fixed here):**
- **L1–L4.** These are defensive or liveness items; L2 and L4 are fixed below:
  - an already-accepted transaction is silently skipped on re-acceptance instead of failing closed (no path found that produces it);
  - there is no timeout on the exclusive fence lock or on statements (L3, still open).

**L2 and L4, fixed in the commit after M2.**
- **L2:** an acceptance unit writes its coverage only when it changed. Idle polls every few seconds used to rewrite the coverage rows. The aggregate stays right, because every coverage change recomputes it under the same lock. The new test `an_unchanged_coverage_is_not_rewritten` checks that the rows keep their `xmin` across idle units; writing unconditionally fails it.
- **L4:** RUNBOOK's `QASPA_DATABASE_URL` row now says to connect directly or through a session-mode pooler, never a transaction-mode pooler, because the single-writer lock is a session advisory lock.

**Reviewed fully:** the money path and single-writer safety. **Read closely:** node identity and failover. **Skimmed:** the raw walk (`fetch_blocks.rs`) and `ready.go` agreement. **Not reviewed:** the `cli` and `signal` crates, and the tests. G8 still needs the owner's review and adoption.

## G8 independent review: second pass (16 December 2026)

A second fresh reviewer read what the first pass had only skimmed or left out:
- the raw walk (`fetch_blocks.rs`), including owed bodies, raw gaps, failover and page validation;
- the raw cluster commit and the inserts;
- `main.rs` startup and shutdown;
- the `cli` and `signal` crates.

It looked specifically for poison-input paths, where one bad input fails every restart.

There were no critical or high findings. The reviewer found the owed set, raw progress and the durable raw gap consistent under replay, crash and failover. It also found the inserts free of duplicate-row conflicts and the panic sites guarded. Page shape, ancestor order and partial-cluster prefixes were found sound. The remaining mapper refusals (amount, timestamp, header version, mass) are consensus-bounded.

**Fixed in this commit:**
- **M1.** A backfill cluster was bounded only by block count (3600). Full `pq-devnet-1` blocks carry up to 2,000,000 mass at one mass per byte, so a cluster could hold gigabytes in memory and in one SQL transaction. On a spammed testnet that ends in an out-of-memory failure, and every restart rebuilds the same cluster. A cluster is now also stored once its staged transactions reach `RawTiming::cluster_bytes`, by default 256 MiB, estimated from scripts and payloads plus a per-row allowance and counting each transaction once.
  - The test `a_cluster_is_stored_once_its_staged_bytes_reach_the_bound` fails without the bound.
  - The test `staged_bytes_count_each_transaction_once` checks the estimate.
- **L1.** A SIGTERM during the startup wait for a node stopped the mapper cleanly, but a node admitted right after was still used, and startup panicked on the missing mapper (exit 101). A node admitted after a stop request is now dropped, and the start ends cleanly. No test, because the race window cannot be forced from outside; the fix is by construction.

**Open:**
- **M1, page part.** A getBlocks page (mergeset limit plus the sink's anticone, hex-encoded) of full blocks could approach the gRPC client's 1 GB message limit. The node decides the page size, so the writer cannot bound it.
- **L2.** There is no `statement_timeout` or `lock_timeout`. A commit blocked on a lock delays shutdown until SIGKILL. This is the first pass's L3.
- **L3, latent.** `tx_outputs.script_public_key_address` is VARCHAR(128). A raw `PubKeyMLDSA` address on a non-PqDevnet prefix is about 2,100 characters and would be a fatal insert. Today it is unreachable, because only `pq-devnet-1` is trusted. It must be addressed before any other profile is added.
- **L4.** A deterministic node refusal (cursor pruned everywhere, or every page invalid) retries forever. It fails closed, with coverage recorded. While a body is owed, each poll opens and verifies a connection to every other endpoint.
- **L5.** The payload-conflict refusals would loop if ever hit. That is not reachable from node data, because the txid commits to the payload.

## G8 review: lock and idle-transaction timeouts (16 December 2026)

This fixes the first pass's L3 and the second pass's L2 (the same finding): no lock wait and no idle transaction of the writer was bounded, so a commit blocked behind another session's lock could delay a stop until SIGKILL.

- Every writer session now sets `lock_timeout = 30s` and `idle_in_transaction_session_timeout = 5min` (`SESSION_TIMEOUTS` in `database/src/client.rs`). This covers pooled connections and the dedicated writer-lock session, which share the connect options. The values are appended after any `options` in the database URL, so they win.
- A lock wait that runs out ends as SQLSTATE 55P03. `is_transient` already classes that as transient, so the unit is retried from the durable state. At startup, an exclusive fence pass that runs out fails the start, and the supervisor restarts the process.
- A transaction left idle for 5 minutes (a stalled or frozen process) is ended by the server, so its locks never hold the database. The writer-lock session is idle outside any transaction, so this setting does not end it. The server ends such a session with SQLSTATE 25P03. This change left 25P03 classed as an invariant, so the writer exited instead of retrying; see "G8 review: 25P03 is transient" below.
- There is deliberately no `statement_timeout`: a large cluster commit runs as long as it must.
- Inside one process no lock is expected to wait for long: only the acceptance task takes `ACCEPTANCE_LOCK_ID`, and the shared fence waits only during an ownership change.

The test `every_writer_session_bounds_lock_waits_and_idle_transactions` connects with a URL that sets `lock_timeout=0` and reads the session's values. Without the options it reads `0` and fails.

**NOT RUN:** a live lock wait of 30 s against a real reset or migration. The behaviour after the timeout is the existing transient path, which other tests cover.

**Still open from the second pass:** the page-size part of M1, L3 (`VARCHAR(128)`, latent), L4 and L5, as listed above.

## G8 review L3: address columns without a length limit, migration 005 (16 December 2026)

This fixes the second pass's L3. It stays latent for the planned profiles: `qaspa-dev1`, and the `qaspa-test1` (pq-testnet-1) and `qaspa-t32d1` prefixes of the owner's draft #90, are all compact PQ (`is_compact_pq`), so their addresses are 70–71 characters. It becomes reachable as soon as a profile with a regular prefix is trusted, and the writer would then stop for good. This change removes that trap before any such profile, at a cost of seconds now.

**The defect.** `extract_script_pub_key_address` (Core, unchanged) serves a raw ML-DSA-44 key (1312 bytes) as an output address under every regular prefix. Only `qaspa-dev1`, which admits only the 32-byte `PubKeyMLDSAHash`, and the stealth prefixes refuse it. Under `kaspatest` such an address is 2,119 characters. Four columns were `VARCHAR(128)`: `tx_outputs.script_public_key_address`, `utxos.address`, `address_tx.address` and `blocks.miner_address`.

The first output with such an address ended the raw commit with `value too long for type character varying(128)`. That error is classed as an invariant (`transient: false`), so the writer stopped, and every restart stopped on the same block. Running the new end-to-end test against the 004 schema reproduces exactly that.

**The fix.**
- `005_unbounded_addresses.sql` makes the four columns `VARCHAR`, as `tx_id_address_mapping.address` (003) already is.
- Lifting a length limit is a catalog change: no table is rewritten. PostgreSQL still rebuilds every index whose predicate names the altered column. Here that is `idx_tx_outputs_address` and `idx_tx_outputs_unspent` (`WHERE script_public_key_address IS NOT NULL`): a scan of `tx_outputs` under its exclusive lock, while the services are stopped for the upgrade (RUNBOOK section 4.2: back up, then `migrate`).
- The longest address fits a B-tree entry (at most 2,704 bytes), alone and in `address_tx`'s unique key with `(transaction_id, is_input)`.
- Down narrows the columns again and is refused while a longer address is stored, so it never truncates one.

**Version pins moved to 5:**
- Rust `SCHEMA_VERSIONS` `5..=5`;
- Python `REQUIRED_SCHEMA_VERSION`;
- API `knownSchemaVersion`. API `requiredSchemaVersion` stays 3, because the API reads the widened columns unchanged.

The sqlc schema and the Python models (`String(128)` → `String`) match the migration. The 59 test databases built at "version 4" now use `TestDb::current()`, the writer's own `SCHEMA_VERSIONS`, so the next migration changes one line. The Python contract test now compares against the newest migration file.

**Tests:**
- `the_longest_node_address_is_stored_whole_in_every_address_column` (`address_mapping.rs`) runs alice's address, replaced by the 2,119-character one, through the raw unit, acceptance and the mapper. It checks the output, the UTXO, both history rows (received, then spent) and both mapping rows. With an empty migration 005 it fails on the raw commit, as above.
- `the_address_migration_rewrites_nothing_and_its_down_never_truncates` (`startup.rs`) applies 005 to a populated 004 database. It checks that only those two partial indexes change their relfilenode and that the four columns have no length limit. It also checks that Down is refused while a 2,119-character address is stored. A rewriting `USING address || ''` fails it. A trivial `USING address::varchar` does not rewrite and is not a mutation.

**Run locally:**
- Rust: 167 passed (`--include-ignored`, disposable PostgreSQL), clippy `-D warnings` clean.
- Python indexer: 180 passed, 7 skipped.
- Go API: `go test ./...` passed, with the PostgreSQL tests in testcontainers; `TestKnownSchemaVersionIsTheNewestMigration` passed at 5.
- release-bundle: `test_release` and `test_runbook_steps` passed.

**Not caused here:**
- `sqlc diff` with sqlc 1.31.1 reports the same 329-line drift on the base branch byte for byte. The generated code predates that sqlc version, and the schema change alters no generated type.
- Four PostgreSQL cases of `test_preflight.py` fail locally on this branch and on its base alike (the local URL setup). CI runs them.

**Operator consequence.** PILOT.md §3 updates a pilot in place only within one `db_schema.version`. A schema change is a new instance (§4): a Services reset, then a backfill from Genesis; the node DAG is kept. That is what moving a running schema-4 pilot to a bundle with this change requires. The update block refuses it before stopping anything (`not compatible: db_schema 4 -> 5`). The RUNBOOK install path (back up, `migrate`) applies 005 to an installation that is not a pilot. Landing the change before the Public Testnet starts keeps that the only cost. After the launch, the same widening would need a qualified in-place migration path first.

**Measured: the upgrade time on a synthetic 004 database.**
- Data: 2.5 M transactions and 5 M outputs, 30 % spent. The 69-character compact addresses come from a pool of 200,000.
- Sizes: `tx_outputs` 977 MB; `idx_tx_outputs_address` 68 MB; `idx_tx_outputs_unspent` 52 MB.
- Server: PostgreSQL 16.16 in Docker on 8 arm64 cores, `maintenance_work_mem` 64 MB, `shared_buffers` 128 MB.
- Result: migration 005 took 13.6 s, almost all of it rebuilding the two `tx_outputs` indexes. The other three columns changed in milliseconds. The relfilenode of `tx_outputs` stayed the same, so the table was not rewritten; only the two indexes got new ones.
- The rebuild scans the whole heap, so expect it to grow with the size of `tx_outputs`: about 14 s per GB on this machine.
- A live index with more distinct addresses has larger indexes (less B-tree deduplication) and takes longer to sort.

**NOT RUN:**
- The upgrade on real pilot data.
- Python writer coverage of a long address (the Python writer is retired in #108).

## G8 review: 25P03 is transient (17 December 2026)

The owner's review of 17 December found this gap. When `idle_in_transaction_session_timeout` runs out, PostgreSQL ends the session with SQLSTATE 25P03, `terminating connection due to idle-in-transaction timeout`. `is_transient` did not list 25P03, so the failed unit was classed as an invariant violation and the indexer exited. pilot.sh does not restart the indexer, so a process that stalled for 5 minutes inside a transaction became an outage.

**Fix.** `is_transient` now lists 25P03. Nothing of the ended unit committed, so it is retried from the durable state like any other ended session (class 08, 57P01). The 5-minute bound itself is unchanged.

**Test.** `a_transaction_the_server_ended_for_idling_is_retried_from_the_durable_cursor` in `indexer/tests/transient.rs` makes the timeout really run out:

- The writer connects through a TCP relay in the test. While the relay's flag is set, it holds every client message for 50 ms, so the client stalls between the statements of a transaction, as a frozen or starved process does.
- A trigger on the acceptance cursor write lowers `idle_in_transaction_session_timeout` to 10 ms for that one transaction (`set_config(..., true)`, first firing only).
- Part 1 reads the error a plain connection gets through the stalling relay. It asserts SQLSTATE 25P03 and that `Failure::sql` classes it as transient.
- Part 2 runs the acceptance task under the same stall. The server ends the unit's session, and the task keeps running. The cursor reaches B4, and the stored state equals that of an undisturbed run (applied once, nothing of the ended unit kept).

Results:
- **Mutation M-G8.c** (25P03 not transient, the previous code): part 1 fails. With part 1's assertion removed, part 2 fails with `acceptance ended: index metadata cannot be read: error returned from database: terminating connection due to idle-in-transaction timeout`.
- **Stability:** 10 of 10 local runs passed (about 8 s each).
- **Local run:** PostgreSQL 16.16 in Docker. The whole `transient.rs` passes (5 tests), as does the full workspace with `--include-ignored`.

**Not changed:** 57P05 (`idle_session_timeout`, which ends a session idle outside a transaction). The indexer does not set it. The pool checks a connection before handing it out (sqlx's `test_before_acquire`), so a pooled connection ended that way is replaced rather than surfacing the error. No test covers 57P05.

## I6.4: upstream three-way update exercise, v2.3.1-beta1 → v2.4.0 (17 December 2026)

The owner's review of 17 December listed this as still open. The plan allows a synthetic example if there is no suitable new release; there is one, so this exercise uses a real release. It is a dry run in a disposable worktree. **The pin is not moved and no upstream change is adopted into this branch.** The two owner decisions this needs are listed at the end.

**Inputs.**

| | Commit | Tree |
|---|---|---|
| Old pin `v2.3.1-beta1` (`UPSTREAM.md`) | `5e7ffb7ee2f154ca9f18ff89e527440ca849bbf3` | `2ccdca151f54ce2654ecf4c02c4d68eec840ecaa` (matches the pin) |
| New `v2.4.0` (stable, tagged 2026-12-14) | `4650b542b874f0a3c8f69d85ad5a7e7bdcdf0675` | `577bddffaf76618bdbc4ee639002619702c6b010` |

- The organisation fork named in `UPSTREAM.md` has nothing past the pin: its `HEAD` is still `5e7ffb7e`. `v2.4.0` exists only in the original upstream repository, `github.com/supertypo/simply-kaspa-indexer`. That repository was read with a read-only bare clone into a scratch directory; nothing was pushed or posted anywhere.
- The delta is 19 commits and 24 paths. Without `Cargo.lock` it is 23 paths, +482/−131.
- The adapted tree is the head of this branch, `a691f008`.

**Mechanics (plan §7.2 step 3).**

    git diff --binary --full-index --no-renames v2.3.1-beta1 v2.4.0 > ski-2.4.0.patch
    git apply --3way --index --directory=services/indexer/rust ski-2.4.0.patch

1. The first attempt was refused as a whole, exit 1, with nothing staged. Five upstream paths no longer exist in the adaptation: `database/src/query/misc.rs`, `database/src/query/select.rs`, `indexer/src/checkpoint.rs`, `indexer/src/prune.rs` and `indexer/src/web/web_server.rs`.
2. The second attempt excluded those five paths explicitly (`--exclude=services/indexer/rust/<path>`; a pattern without the prefix matches nothing). It still exited 1. Result: 12 paths conflicted, 5 applied cleanly, 1 added and 1 deleted.
   - Conflicted: `Cargo.lock`, `Cargo.toml`, `kaspad/Cargo.toml`, `cli/src/cli_args.rs`, `database/src/client.rs`, `database/src/query/insert.rs`, `indexer/src/lib.rs`, `indexer/src/main.rs`, `indexer/src/vars.rs`, `indexer/src/virtual_chain/accept_transactions.rs`, `indexer/src/virtual_chain/process_virtual_chain.rs` and `kaspad/src/manager.rs`.
   - Applied cleanly: two inert workflows, `README.md`, `indexer/src/virtual_chain/mod.rs` and `signal/src/signal_handler.rs`.
   - Added: `remove_unfinished_batch.rs`. Deleted: `indexer/src/macros.rs`.
3. All changed paths stayed under `services/indexer/rust/`.

**A clean apply is not correctness.** Upstream `6cf5e14` applied without a conflict. It replaces `SignalHandler::subscribe()` with `wait_shutdown()`. With only that file taken from upstream, `cargo check --locked --workspace --all-targets` fails with `E0599: no method named subscribe` in the signal crate. Qaspa's own `pause()` and its callers in `address_mapping.rs` and `fetch_blocks.rs` need that method.

**Disposition per upstream commit.**

| Upstream change | Paths | Decision | Reason |
|---|---|---|---|
| `dbcfc6a` VCP tip distance counted its own decrease as a reorg | `process_virtual_chain.rs` | REJECT | The adaptation has no tip-distance heuristic. Acceptance is the fenced delta from the durable cursor (F31–F34). |
| `385eaa6` stop pruning at the first failed step; `macros.rs` removed | `prune.rs`, `macros.rs`, `lib.rs` | REJECT (prune); PORT (macro removal) | Pruning is excluded from the runtime. `return_on_shutdown!` is used nowhere locally either. |
| `d5f5de8` disconnect rejected kaspad clients; no panic on network mismatch | `kaspad/src/manager.rs`, `kaspad/Cargo.toml`, lock | KEEP_QASPA; one DEFER | Qaspa uses a gRPC client. `admit_first` already closes every rejected client, and `recycle` closes a lost one. A wrong network or Genesis is a classified rejection (`WrongChain`/`UnknownIdentity`), not a panic. The DEFER: upstream bounds `disconnect()` at 5 s because the wRPC close handshake can wait forever. A hang of the gRPC `disconnect()` in `close()` is not shown, so this stays a candidate for an ADAPT with its own test, not part of this exercise. |
| `6cf5e14` missed shutdown signal; Windows close/shutdown signals | `signal_handler.rs`, `web_server.rs` | KEEP_QASPA (race); DEFER (Windows) | The race is already fixed locally: subscribe before checking the flag (`pause()`, review X6, F51). Taking upstream's API breaks the build, as shown above. Windows is not a supported runtime. `web/` is excluded. |
| `8945184` VCP and checkpoint after a restart: pending checkpoint, `remove_unfinished_batch`, last-acceptance-wins upsert, a load error no longer read as no checkpoint | `main.rs`, `vars.rs`, `client.rs`, `insert.rs`, `select.rs`, `checkpoint.rs`, `accept_transactions.rs`, `process_virtual_chain.rs`, `virtual_chain/mod.rs`, `remove_unfinished_batch.rs` | REJECT | Upstream's batch is several separate commits, so a crash can leave part of one. Here the raw cluster and the acceptance delta each commit in one fenced transaction together with their cursor (F17, F31, F34). A partly saved batch cannot exist, so there is nothing to remove at startup. A failed metadata read is a classified failure, never read as absent (I3). |
| `0ce143c` DDL splitter: dollar quotes and nested comments | `database/src/query/misc.rs` | REJECT | Goose migrations own the schema. The upstream DDL runner is not in the adaptation (F02). |
| `e81877c` rusty-kaspa `v2.1.0` and other dependency upgrades | `Cargo.toml`, `Cargo.lock` | REJECT (rusty-kaspa); DEFER (others) | The Kaspa crates are Qaspa path crates, not upstream's git tags (D5). No opportunistic dependency upgrade without a need (§7.2 step 5). |
| `191b480` hide the database password in logs; `DATABASE_URL` from the environment | `cli_args.rs`, `client.rs`, `main.rs`, `Cargo.toml` (clap `env`) | KEEP_QASPA | The Qaspa configuration already takes the URL from the environment, and logs name only host, port and database (`describe_url`, F01, review X5/A5). |
| `2efc365` README; `4650b54` release workflows | `README.md`, `.github/workflows/*` | DEFER | Both are inert here (`UPSTREAM.md`). The README line describes upstream's CLI, not the Qaspa binary. |

**Resulting tree and tests.**
- The exercise tree is this branch's head plus one PORT: `indexer/src/macros.rs` deleted and `pub mod macros;` removed from `indexer/src/lib.rs` (2 files, −9 lines).
- `cargo test --locked --workspace -- --include-ignored` passed: 171 tests, 0 failed.
  - Run with a separate target directory, host `rustc` 1.98.1 on macOS arm64, and PostgreSQL 16.16 in Docker.
  - These are the same 171 tests as on `a691f008`. The removed macro was not used.
- The exercise worktree was then discarded. That dead-code removal is not committed here: it would change the adapted tree without a matching pin update.

**What this shows.** The §7.2 procedure works on the adapted tree with a real release:
- the patch is pinned by commit and tree;
- the paths removed in the adaptation have to be excluded explicitly;
- every conflict and every clean apply is reviewed by behaviour, not by Git's result.

For `v2.4.0` none of the behaviour fixes applies to the Qaspa writer: each one addresses a path the adaptation replaced or excluded. One candidate remains (bounded `disconnect()`, DEFER above).

**Owner decisions (17 December 2026).**
1. The pin stays `v2.3.1-beta1`. I6.4 counts as done with this exercise. Moving to `v2.4.0` is a separate change, so that #98's final qualification is not widened. The owner checked the new tag independently (commit `4650b542…`, tree `577bddff…`) and confirmed that the organisation fork does not have it yet.
2. The bounded `disconnect()` is not added to #98. Upstream's fix targets wRPC; Qaspa uses gRPC. If it is taken, it is a separate small change with a test of a hung close.

**NOT RUN:**
- Live-chain, release-bundle or installed runs on the exercise tree. Its only code change removes an unused macro, and the code otherwise equals `a691f008`, whose own CI is the reference.
- A Linux build of the exercise tree.
- A full read of the `Cargo.lock` delta (the rusty-kaspa and other dependency upgrades). It is rejected or deferred as a whole, not reviewed line by line.

## I6.4 follow-up: selective v2.4.0 adoption (18 December 2026)

The owner decided to take the two items of the exercise above that matter here. The pin stays at `v2.3.1-beta1`; nothing else from `v2.4.0` is adopted.

- **PORT** `macros.rs` removed (`return_on_shutdown!` was used nowhere), as in the exercise.
- **ADAPT** the gRPC `disconnect()` in `NodeRpc::close` is bounded at 5 s (`close_within`), as upstream bounds its own. A close that does not finish is logged and the connection is abandoned instead of holding shutdown or a recycle. Regression: `a_close_that_never_finishes_is_abandoned_after_its_limit`.

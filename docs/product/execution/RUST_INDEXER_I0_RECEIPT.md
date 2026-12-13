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

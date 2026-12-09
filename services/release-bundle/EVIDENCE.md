# G9 evidence and coverage map

Sources of evidence:

- **clean-install**: job of `.github/workflows/services-release-bundle.yml` that installs the downloaded bundle with
  no checkout by running `RUNBOOK.md` literally (`rehearse.sh`); the G9.6 demo there drives the bundled
  `kaspa-cli pq` (`wallet_demo.py`).
- **integrated**: "Integrated Stage B E2E" of `services-live-chain.yml` (`integrated.sh`; binaries built from the
  same commit, not the bundle), with the independent oracle `tests/oracle.py`.
- **live**: "Real PostgreSQL, PQ node, REST, Socket.IO and browser" (`run.sh`).

Columns: **Implemented** = the check exists in code; **Qualified** = an executed run in which it passed (run id);
**Partial / NOT RUN** = what that run does not prove, or why nothing ran. A run id counts only for its head SHA.
Run 48335210210 is the `workflow_dispatch` run at `e17cb46f`. Checks added after `e17cb46f` (demo on the bundle,
schema ranges) are qualified only by the dispatch run on the final head, which is listed in
the PR report, not here.

## G9.5 clean installation

| # | Item | Implemented | Qualified | Partial / NOT RUN |
|---|---|---|---|---|
| 1 | Clean environment | clean-install: empty workspace, no `.git`, fresh `QASPA_HOME`, disposable PostgreSQL | 48335210210 | GitHub-hosted runner image (Rust/Go preinstalled, never invoked) |
| 2 | Obtain bundle, verify checksums | out-of-band seal; verified extraction before any bundle code runs (`UNTRUSTED_HARNESS=REJECTED_BEFORE_EXECUTION`); steps `fetch`, `verify` | 48335210210 | — |
| 3 | Install node, wallet CLI, miner, services | step `install` | 48335210210 | indexer packages from version ranges (manifest limitation) |
| 4 | Profile/identity before writes | `configure` (static preflight), `preflight` (live, read-only) before `migrate` | 48335210210 | — |
| 5 | Node to the declared checkpoint | `start-node`, `mine` | 48335210210 | single node; peer sync only in integrated |
| 6 | PostgreSQL migration | `migrate` | 48335210210 | — |
| 7 | Indexer and declared coverage | `start-indexer`, `wait-indexed` (cursor = sink), `check` (`history_from_genesis`) | 48335210210 | — |
| 8 | API/socket readiness | `start-api`, `check`, `start-socket` | 48335210210 | — |
| 9 | Explorer shows the checkpoint | `start-explorer`: serves; its build targets the checked API | 48335210210 | **Partial**: no browser on the installed bundle (Playwright/Chromium are dev dependencies, not bundle contents); exact browser amounts only in live/integrated on source builds |
| 10 | Wallet directly against its source | `wallet-cli-direct`: bundled `kaspa-cli` over wRPC with indexer/API/Socket/Explorer stopped; block count, pruning point, Genesis = node; `pq` present when `wallet_pq` | 48335210210 (`WALLET_CLI=OK pq=True block_count 100`) | — |
| 11 | Every manual action recorded | only runbook blocks run; host prerequisites = RUNBOOK §0 | 48335210210 | — |
| — | Second operator repeats it | — | — | **NOT RUN**: no human execution |

## G9.6 Stage B demonstration on the installed bundle

`wallet_demo.py` (clean-install phase `stage-b-demo-on-bundle`): alice and bob created with the bundled
`kaspa-cli pq`, backups exported, verified and custody-recorded; real PoW to alice's covered payout (runbook
`mine`); wallet = node UTXOs; maturity of every output checked against the virtual DAA score and a spendable+1 send
refused; p1 alice -> bob with change; p2 bob spends the received output with change; alice restored from her backup
into a clean profile, wallet = node, p3 to bob spending only recovered outputs. Each payment: wallet `accepted` =
exactly once on the node's selected chain = SQL `transactions.is_accepted` and `tx_outputs` = REST
`/transactions/{txid}` outputs, inputs, change and fee.

| Items | Implemented | Qualified | Partial / NOT RUN |
|---|---|---|---|
| 1–7, 9–13 | as above | final-head dispatch run (PR report) | — |
| 8 Node / SQL / REST | as above | final-head dispatch run (PR report) | — |
| 8 Socket / Explorer | — | — | **NOT RUN on the bundle** (no browser or socket client in the clean-install job); qualified on source builds in integrated (socket recorder, Playwright) |

## G9.7 recovery rehearsal

| Scenario | Implemented | Qualified | Partial / NOT RUN |
|---|---|---|---|
| Normal node restart | integrated "node B restarts on its data" | live-chain workflow (integrated job) | — |
| Abrupt node termination | clean-install `node-sigkill-recovery`: SIGKILL, restart, new blocks indexed with every service still running, `/ready`, payout node (minus virtual tail) = REST | 48335210210 (`node 435600000000 - virtual tail 4400000000 == REST 431200000000`) | cursor/REST comparison, not the full oracle |
| Same-chain node replacement | RUNBOOK §9; simulated: `test_recovery_db.py::test_failover_never_mixes_chains_or_resets_the_cursor` | Services Python | **NOT RUN live** (live-chain/e2e owner) |
| Wrong-chain replacement refused | integrated, live | live-chain workflow | — |
| Indexer graceful restart | live | live-chain workflow | — |
| Indexer SIGKILL | integrated, live | live-chain workflow | — |
| PostgreSQL backup -> separate DB | integrated; clean-install `backup`, `restore` (identity equal, preflight on the copy) | 48335210210 | — |
| Resume from the restored cursor | integrated; clean-install `resume-restored` | 48335210210 | — |
| RPC outage and recovery | clean-install: the node SIGKILL is an RPC outage for indexer and API | 48335210210 | single node |
| Lagging source failover | simulated: `test_chain_identity.py::test_correct_chain_behind_cursor_is_lagging_not_a_new_start` | Services Python | **NOT RUN live** (live-chain/e2e owner) |
| Incomplete/pruned history | simulated: `test_pruned_node_without_genesis_is_identified_by_an_indexed_pruning_point`, `test_pruned_start_declares_its_range_and_never_invents_balances`, `test_preflight.py::test_index_identity_and_history` | Services Python | **NOT RUN live** (live-chain/e2e owner) |
| Socket outage/reconnect | integrated `restart_api_and_socket` | live-chain workflow | — |
| Browser reload after missed events | live: missed socket hints recover without a reload | live-chain workflow | explicit reload **NOT RUN** (live-chain/e2e owner) |
| Reorg after the checkpoint | integrated, live | live-chain workflow | — |
| Reacceptance after reconnect | integrated `reaccept_pr` | live-chain workflow | — |
| Post-recovery real PQ payment | integrated p3; clean-install demo p3 (restored wallet, installed bundle) | integrated; bundle: final-head dispatch run | — |

## G9.2 rebuild comparison

| Item | Implemented | Qualified | Partial / NOT RUN |
|---|---|---|---|
| Build from a clean checkout, verify with/without `--repo` | build A | 48335210210 | — |
| Negative cases on the real bundle | flipped byte, extra file, missing file, resealed source edit | 48335210210 (4/4 rejected) | other negatives are unit tests |
| Independent rebuild | build B (no cache, separate runner), `release.py compare` | 48342500848 at `83cb32b3`: `REBUILD_COMPARE identical 197/197 files; 0 differ (0 unexplained)` | byte-for-byte for these two GitHub-hosted runners with the same toolchain pins and paths; other hosts not tested |

Before `83cb32b3` the compare FAILED (48321508487, 48335210210): manifest identity equal, every file identical except
`built-cli/kaspad` and `built-cli/stratum-bridge` (equal sizes; `.text`, `.rodata`, `.rela.dyn`, build id;
6494/7751 and 6889/8098 differing bytes). Cause: mimalloc's `options.c` expands `__DATE__`/`__TIME__`
(libmimalloc-sys compiles it with `-Wno-error=date-time`), and `kaspa-alloc`, which links mimalloc, is a dependency
of only kaspad and stratum-bridge. `release.py build` now sets `SOURCE_DATE_EPOCH` to the commit time (recorded as
`build.source_date_epoch`); GCC uses it for both macros, and with it both binaries are identical (48342500848, also
`IDENTICAL` in the per-binary diagnosis). No difference is allowlisted; the `diagnose_symbols` dispatch input
remains for any future difference.

## G9.8 measurements (clean-install run 48335210210, commit `e17cb46f`)

Single GitHub-hosted runner, loopback only, one node, `--target-bps 1`, 100 blocks. Commands: `rehearse.sh`
(process-tree RSS every 2 s, `docker stats` for PostgreSQL; durations are timed runbook steps). Not a capacity,
latency or TPS statement.

| Measure | Value |
|---|---|
| Runner | 4 vCPU Intel Xeon 6975P-C, 15.3 GiB RAM, kernel 7.0.0-1018-aws |
| RSS peak / steady median (MiB) | kaspad 92.6 / 89.1; indexer 75.6 / 75.4; API 21.4 / 20.9; Socket.IO 84.0 / 83.1; Explorer 113.2 / 97.6; PostgreSQL container 65.8 / 45.3 |
| Disk | node appdir 747,806 B; PostgreSQL database 9,886,743 B |
| Backfill | 60 blocks, empty migrated DB to node sink, 1.3 s (46 blocks/s; too short to extrapolate) |
| Catch-up | max DAA lag 8 while mining with all services running (30 samples); cursor = sink 0.3 s after mining stopped |
| Readiness | `/ready` ready 1.2 s after API start |
| Abrupt node kill | SIGKILL -> restart -> new blocks indexed -> ready: 11.9 s (includes 10 s mining) |
| Backup / restore | dump 104,752 B in 0.2 s; restore to a separate DB 0.5 s (incl. preflight); resume to sink 1.3 s |
| NOT measured | network bandwidth (loopback); index growth over long history; recovery time of scenarios outside clean-install |

## G9.9

The runbook covers all 15 items (index at the top of `RUNBOOK.md`). Execution by a non-author human: **NOT RUN**.

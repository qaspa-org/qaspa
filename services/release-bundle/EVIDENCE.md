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
Release-bundle `workflow_dispatch` runs: 48335210210 at `e17cb46f` (first full PASS) and 48352628417 at `bbd672f5` (all four jobs
success: build A, build B, compare, clean install with the demo on the bundle). The coordinator's quiet dispatch on
the final head supersedes both for that head.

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
| — | Second operator repeats it | — | — | **Historical PASS with defects** (18 December 2026, bundle `9523acb2`, native x86_64, non-author operator session; wallet restore and payment PASS): result sheet in [`RUNBOOK_PASS.md`](RUNBOOK_PASS.md). A repeat by a human is still open |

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
| 1–7, 9–13 | as above | 48352628417 at `bbd672f5`: p1 `572df622…977c` 1234567891 (fee 15940, change 3165416169), p2 `4e3ce164…13cb` 1000000000, restore recovered 60 outputs = node, p3 `9c8b0e46…80bb` 300000000 from recovered inputs; refused spendable+1 | — |
| 8 Node / SQL / REST | as above | 48352628417 at `bbd672f5` (each payment once on the selected chain, SQL = REST exact) | — |
| 8 Socket / Explorer | — | — | **NOT RUN on the bundle** (no browser or socket client in the clean-install job); qualified on source builds in integrated (socket recorder, Playwright 8/8), live-chain dispatch 48351012282 at `14bb5335` |

## G9.7 recovery rehearsal

| Scenario | Implemented | Qualified | Partial / NOT RUN |
|---|---|---|---|
| Normal node restart | integrated "node B restarts on its data" | live-chain dispatch 48351012282 at `14bb5335` (integrated) | — |
| Abrupt node termination | clean-install `node-sigkill-recovery`: SIGKILL, restart, new blocks indexed with every service still running, `/ready`, payout node (minus virtual tail) = REST | 48335210210 (`node 435600000000 - virtual tail 4400000000 == REST 431200000000`) | cursor/REST comparison, not the full oracle |
| Same-chain node replacement | integrated "recovery: active source C stops under the indexer; same-chain replacement A" + "checkpoint replaced"; RUNBOOK §9; simulated: `test_recovery_db.py::test_failover_never_mixes_chains_or_resets_the_cursor` | integrated dispatch 48351012282 at `14bb5335` (job 148471269082; 47 steps, 84/84 tests, browser 8/8) | the indexer does not log which endpoint is active |
| Wrong-chain replacement refused | integrated, live | live-chain dispatch 48351012282 at `14bb5335` | — |
| Indexer graceful restart | live | live-chain dispatch 48351012282 at `14bb5335` | — |
| Indexer SIGKILL | integrated, live | live-chain dispatch 48351012282 at `14bb5335` | — |
| PostgreSQL backup -> separate DB | integrated; clean-install `backup`, `restore` (identity equal, preflight on the copy) | 48335210210 | — |
| Resume from the restored cursor | integrated; clean-install `resume-restored` | 48335210210 | — |
| RPC outage and recovery | clean-install: the node SIGKILL is an RPC outage for indexer and API | 48335210210 | single node |
| Lagging source failover | integrated "recovery: lagging source never used, incomplete visible; failover to A from the verified cursor"; simulated: `test_chain_identity.py::test_correct_chain_behind_cursor_is_lagging_not_a_new_start` | integrated dispatch 48351012282 at `14bb5335` (job 148471269082; 47 steps, 84/84 tests, browser 8/8) | — |
| Incomplete/pruned history | live incomplete boundary via the lagging case (`/ready` 503 `source_lagging`, capabilities incomplete, Explorer `incomplete_history`, "Not verified"); simulated pruned start: `test_pruned_node_without_genesis_is_identified_by_an_indexed_pruning_point`, `test_pruned_start_declares_its_range_and_never_invents_balances`, `test_preflight.py::test_index_identity_and_history` | incomplete boundary: integrated dispatch 48351012282 at `14bb5335` (job 148471269082; 47 steps, 84/84 tests, browser 8/8); simulated: Services Python | **Partial**: a live pruning point is **NOT RUN** (pq-devnet-1 compiles a pruning depth of about 1M DAA, and kaspad refuses `--override-params-file` with `--pq-devnet`) |
| Socket outage/reconnect | integrated `restart_api_and_socket` | live-chain dispatch 48351012282 at `14bb5335` | — |
| Browser reload after missed events | live and integrated browser suites (missed socket hints, reload) | integrated dispatch 48351012282 at `14bb5335` (job 148471269082; 47 steps, 84/84 tests, browser 8/8) | — |
| Reorg after the checkpoint | integrated, live | live-chain dispatch 48351012282 at `14bb5335` | — |
| Reacceptance after reconnect | integrated `reaccept_pr` | live-chain dispatch 48351012282 at `14bb5335` | — |
| Services upgrade across a schema change (`upgrade.py`, upgrade plan) | pilot-rehearsal on the installed bundle, real nodes, miners and Services: synthetic candidate C = B + migration 006; `prepare`, the PILOT.md marker refusing `pilot.sh start`, `apply` killed in S5, `recover` → RESTORED (B, schema 5, the same chain identity, `/ready`), `cleanup`; a second `apply` failing in S6 (B's binaries refuse schema 6) returns by itself; no URL or password in any sampled argv or in `upgrades/`. Simulated (real PostgreSQL, stand-in Services and node): `test_upgrade_run.py` kill matrix over every journal point, rollback after DONE inside and outside the window, cleanup and the DROP guard | not yet qualified (this table is updated after the first green run on master) | **NOT RUN**: a real 4→5 upgrade (PR-4: needs the schema-4 fixture, decision 12.2 (4)); DONE and `rollback` on real Services (no compatible schema-6 binaries; simulated only); pilot data (about 12 GB), cold cache, a hard VM reset for `fsync` (plan 8.4); the real pilot |
| Post-recovery real PQ payment | integrated p3; clean-install demo p3 (restored wallet, installed bundle) | live-chain dispatch 48351012282 at `14bb5335` (integrated); bundle: 48352628417 at `bbd672f5` (p3) | — |

## G9.2 rebuild comparison

| Item | Implemented | Qualified | Partial / NOT RUN |
|---|---|---|---|
| Build from a clean checkout, verify with/without `--repo` | build A | 48352628417 at `bbd672f5` (seal `6475e4f1…ea03`) | — |
| Negative cases on the real bundle | flipped byte, extra file, missing file, resealed source edit | 48352628417 at `bbd672f5` (4/4 rejected) | other negatives are unit tests |
| Independent rebuild | build B (no cache, separate runner), `release.py compare` | 48352628417 at `bbd672f5` and 48342500848 at `83cb32b3`: `REBUILD_COMPARE identical 197/197 files; 0 differ (0 unexplained)` | byte-for-byte for these two GitHub-hosted runners with the same toolchain pins and paths; other hosts not tested |

Before `83cb32b3` the compare FAILED (48321508487, 48335210210): manifest identity equal, every file identical except
`built-cli/kaspad` and `built-cli/stratum-bridge` (equal sizes; `.text`, `.rodata`, `.rela.dyn`, build id;
6494/7751 and 6889/8098 differing bytes). Cause: mimalloc's `options.c` expands `__DATE__`/`__TIME__`
(libmimalloc-sys compiles it with `-Wno-error=date-time`), and `kaspa-alloc`, which links mimalloc, is a dependency
of only kaspad and stratum-bridge. `release.py build` now sets `SOURCE_DATE_EPOCH` to the commit time (recorded as
`build.source_date_epoch`); GCC uses it for both macros, and with it both binaries are identical (48342500848, also
`IDENTICAL` in the per-binary diagnosis). No difference is allowlisted; the `diagnose_symbols` dispatch input
remains for any future difference.

## G9.8 measurements (clean-install run 48352628417 at `bbd672f5`)

Single GitHub-hosted runner, loopback only, one node, `--target-bps 1`; 170 blocks including the demo. Commands:
`rehearse.sh` (process-tree RSS every 2 s, `docker stats` for PostgreSQL; durations are timed runbook steps). Not a
capacity, latency or TPS statement. Run 48335210210 (`e17cb46f`, no demo) gave the same orders of magnitude.

| Measure | Value |
|---|---|
| Runner | 4 vCPU AMD EPYC 9V74, 15.6 GiB RAM, kernel 7.0.0-1020-azure (run 48335210210: Intel Xeon 6975P-C, 15.3 GiB) |
| RSS peak / steady median (MiB) | kaspad 107.0 / 90.0; indexer 75.9 / 75.7; API 22.3 / 21.1; Socket.IO 84.2 / 83.3; Explorer 105.4 / 90.3; PostgreSQL container 66.9 / 45.8 |
| Disk | node appdir 1,540,227 B; PostgreSQL database 10,542,103 B |
| Backfill | 60 blocks, empty migrated DB to node sink, 1.3 s (46 blocks/s; too short to extrapolate) |
| Catch-up | max DAA lag 8 while mining with all services running (30 samples); cursor = sink 0.4 s after mining stopped |
| Readiness | `/ready` ready 1.3 s after API start |
| Abrupt node kill | SIGKILL -> restart -> new blocks indexed -> ready: 12.0 s (includes 10 s mining) |
| Backup / restore | dump 163,769 B in 0.2 s; restore to a separate DB 0.8 s (incl. preflight); resume to sink 1.4 s |
| Demo on the bundle | 102.4 s (keys, 40 s + 3x10 s mining, three payments, restore) |
| NOT measured | network bandwidth (loopback); index growth over long history; recovery time of scenarios outside clean-install |

## G9.9

The runbook covers all 15 items (index at the top of `RUNBOOK.md`). The non-author operator session on
18 December 2026 recorded **PASS with defects**, including wallet restore and a real post-recovery payment,
for bundle `9523acb22b8021a7c5ad03736f8c2b2843100b06` ([`RUNBOOK_PASS.md`](RUNBOOK_PASS.md), #117).
That historical result does not qualify this candidate, its changed runbook or its installed A-to-B path.
A repeat by an independent human remains open.

## Installed different-release update — candidate implementation, execution pending

The `pilot-rehearsal` job now consumes the independently verified retained predecessor
`fc86494d8010ef9609e541f8e27a442bf041043a` / run `50419882586` / artifact `17282162825` and the current
candidate's separately sealed bundle. It uses the real `testnet/pilot/pilot.py` launcher with retained external
binaries, and the existing literal PILOT update while three nodes and two miners continue running. The old
same-release A→A′ replacement is no longer counted as this scenario. The earlier predecessor pin
`2f46444e058528e0c2a5041ac01e2f8fc12334a7` / run `48892887327` / artifact `16578504270` used schema 4
and is historical, not an input for this schema-5-compatible update.

| Acceptance | Implemented evidence | Qualification |
|---|---|---|
| Two distinct source revisions and seals | predecessor provenance, trusted tar SHA, both closed-set verifiers, `installed-update-receipt.json` | NOT RUN on the new candidate |
| Actual launcher and unchanged live node/miner processes during Services update | external `node-bin` seals, before/after process fingerprints, actual `pilot.py status` | NOT RUN |
| Pre-update backup and interruption before dependency/schema changes | literal installed RUNBOOK backup, readable archive and stopped-DB identity; controlled placement interruption; isolated restore with identical cursor/rows/atomic balances and preserved original wallet files | NOT RUN |
| Resume without reset/reindex while rewards advance | retained table/file identities and raw rows; non-genesis startup cursor in the retained prefix | NOT RUN |
| API/Socket/Explorer recovery | same browser document and final-update epoch; socket close/reconnect/new hints followed by a successful application response with increased indexed payout balance, rendered exactly and matched to the independent API observation | NOT RUN |
| New real post-update payment | current installed CLI; four-payment retained records; independent node/SQL/REST oracle; exact browser amount/fee | NOT RUN |
| Actual launcher control after Services update | controlled node restart, preserved p4 and status | NOT RUN |

The independent same-head build comparison, clean installation without a checkout, and earlier receipts above
remain separate evidence. The update job has a candidate checkout only for the real launcher and read-only
observers; it does not build or serve a replacement application from source. This remains an automated controlled
single-runner rehearsal, not a claim of independent human operation, public deployment or arbitrary node-DB rollback.
The interrupted-update receipt covers candidate placement before dependency installation, Explorer replacement or
schema changes. It does not qualify arbitrary interruption points or old binaries against newly incompatible data.
A coordinator who did not author this update implementation must inspect the exact receipt and complete the
requested runbook review; historical run IDs do not qualify this new candidate.

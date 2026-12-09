# G9 evidence and coverage map

What proves each G9.5–G9.7 item, and what does not exist yet. "clean-install" is the job of
`.github/workflows/services-release-bundle.yml` that installs the downloaded bundle without any checkout by running
`RUNBOOK.md` literally (`rehearse.sh`); "integrated" is the job "Integrated Stage B E2E" of
`services-live-chain.yml` (`services/e2e-tests/live-chain/integrated.sh`, binaries built from the same commit, not
from the bundle); "live" is the job "Real PostgreSQL, PQ node, REST, Socket.IO and browser" (`run.sh`).
State comparisons in "integrated" use the independent oracle (`tests/oracle.py`); "clean-install" compares the
index cursor with the node's sink, `/ready`, and the payout balance on the node with REST.

## G9.5 clean installation

| # | Item | Proof |
|---|---|---|
| 1 | Clean environment | clean-install: empty workspace, no `.git`, fresh `QASPA_HOME`, disposable PostgreSQL. Limitation: a GitHub-hosted runner image, which has Rust/Go preinstalled (never invoked) |
| 2 | Obtain bundle, verify every checksum | steps `fetch` (out-of-band seal, `sha256sum -c`) and `verify` (closed set, identity, git tree ids) |
| 3 | Install node, wallet CLI, miner, services | step `install` (venvs from the bundled requirements, `npm ci --omit=dev`) |
| 4 | Apply profile, validate identity before writes | `configure` (static preflight) and `preflight` (live, read-only) before `migrate` |
| 5 | Start node, sync to the declared checkpoint | `start-node`, `mine` (single node; peer sync is covered by integrated, 3 nodes) |
| 6 | PostgreSQL and supported migration | `migrate` (`api migrate` with the bundled migrations) |
| 7 | Indexer and declared coverage | `start-indexer`, `wait-indexed` (cursor = node sink), `check` (`history_from_genesis`) |
| 8 | API/socket readiness | `start-api`, `check` (`/ready` = ready, expected Genesis), `start-socket` |
| 9 | Explorer shows the current checkpoint | Partial. clean-install: Explorer serves and its build targets the checked API. Browser verification of exact amounts: live and integrated (Playwright, source build), not on the bundle |
| 10 | Wallet directly against its source | clean-install `wallet-cli-direct`: the bundled `kaspa-cli` connects over wRPC with indexer/API/Socket/Explorer stopped; block count, pruning point and Genesis equal the node. when the manifest says `wallet_pq` (a commit that contains the Wallet module, e.g. master after #37) the `pq` commands must also be present |
| 11 | Every manual action recorded | Only runbook blocks run; host prerequisites are RUNBOOK §0 (CI installs them with setup-python/node and apt) |

Acceptance "a second operator repeats it": **NOT RUN** (no human execution).

## G9.6 full controlled Stage B demonstration

Proved by integrated on binaries built from the same commit (wallet CLI from the Wallet PR head in sibling mode,
from this commit in combined mode), not by the installed bundle: real PoW reward (1–3), refused premature spend (4),
wallet payment with change (5–7), node/SQL/REST/socket/Explorer checkpoints (8), wallet backup, clean restore,
discovery and spend of a recovered output (9–12), "counted once" checkpoints (13). On the installed bundle: NOT RUN (the clean-install
job checks only that the bundled CLI reaches the node and, with `wallet_pq`, carries the `pq` commands).

## G9.7 recovery rehearsal

| Scenario | Proof |
|---|---|
| Normal node restart | integrated "node B restarts on its data and catches up" |
| Abrupt node termination | clean-install `node-sigkill-recovery`: SIGKILL, restart on the same appdir, cursor = sink, `/ready`, payout balance node = REST |
| Same-chain node replacement | **NOT RUN** live (RUNBOOK §9). DB-level with a simulated node: `test_recovery_db.py::test_failover_never_mixes_chains_or_resets_the_cursor`, `test_source_replaced_while_a_batch_is_in_flight` |
| Wrong-chain replacement refused | integrated "wrong-chain RPC endpoint refused"; live (wrong Genesis, simnet node) |
| Indexer graceful restart | live (`run_indexer_until_caught_up TERM`) |
| Indexer SIGKILL | integrated "indexer SIGKILL during mining"; live |
| PostgreSQL backup/restore to a separate DB | integrated `backup_restore`; clean-install `backup`, `restore` (identity equal, preflight on the copy) |
| Resume from the restored cursor | integrated `resume_on_restored`; clean-install `resume-restored` |
| RPC outage and recovery | clean-install: the node SIGKILL is an RPC outage for indexer and API; both recover without restart |
| Lagging source failover | **NOT RUN** live. Simulated: `test_chain_identity.py::test_correct_chain_behind_cursor_is_lagging_not_a_new_start` |
| Incomplete/pruned history source | **NOT RUN** live (a devnet node does not prune within a CI run). Simulated: `test_pruned_node_without_genesis_is_identified_by_an_indexed_pruning_point`, `test_pruned_start_declares_its_range_and_never_invents_balances`; `test_preflight.py::test_index_identity_and_history` (preflight check 10) |
| Socket outage/reconnect | integrated `restart_api_and_socket` |
| Browser reload after missed events | Partial: live "missed real socket hints recover from the authoritative API without reloading"; an explicit reload is **NOT RUN** |
| Reorg after the last checkpoint | integrated partition and heavier branch; live reorg |
| Reacceptance after reconnect | integrated `reaccept_pr` |
| Post-recovery real PQ payment | integrated p3 from the restored wallet |

## G9.9

The runbook covers all 15 items (index at the top of `RUNBOOK.md`). Execution by a non-author human: **NOT RUN**.

## Recorded CI evidence

Workflow `services-release-bundle.yml`, `workflow_dispatch` run 48335210210 at `e17cb46f` (the final head's run is
listed in the PR report):

- Build A: `release.py build` from a clean checkout, `verify` without (`source NOT recomputed`) and with `--repo`
  (`source recomputed`); negative cases on the real bundle: flipped byte in `built-cli/kaspad`, extra
  `built-cli/kaspa-cli-extra`, missing `services/bin/api`, resealed edit of `services/indexer/main.py` (git tree
  mismatch): 4/4 rejected.
- Clean install: `UNTRUSTED_HARNESS=REJECTED_BEFORE_EXECUTION`, then every RUNBOOK step and harness check `ok`,
  `WALLET_CLI=OK pq=True` with indexer/API/Socket/Explorer stopped, the bundle verified unchanged after the run,
  `== REHEARSAL PASS`.
- Independent rebuild (build B, separate runner, no cache): **reproducibility NOT demonstrated** for two files.
  Manifest identity fields are equal and every other file is byte-identical (kaspa-cli, miner-agent, api,
  Explorer build, migrations, sources). `built-cli/kaspad` and `built-cli/stratum-bridge` (which links the kaspad
  library) have equal sizes but differ in `.text`, `.rodata`, `.rela.dyn` and the build id (6494/7751 and
  6889/8098 bytes in two run pairs; no differing strings): a code/data layout difference somewhere in the kaspad
  dependency closure. The root cause is not identified, so the compare job stays failed rather than declaring it
  explained.

### Measurements (G9.8), clean-install run 48335210210

Single GitHub-hosted runner, loopback only, one node, `--target-bps 1` for 60 s + 30 s + 10 s of mining (100
blocks). Commands: `rehearse.sh` (process-tree RSS every 2 s, `docker stats` for PostgreSQL; durations are the
timed runbook steps). Not a capacity, latency or TPS statement.

| Measure | Value |
|---|---|
| Runner | 4 vCPU Intel Xeon 6975P-C, 15.3 GiB RAM, kernel 7.0.0-1018-aws |
| RSS peak / steady median (MiB) | kaspad 92.6 / 89.1; indexer 75.6 / 75.4; API 21.4 / 20.9; Socket.IO 84.0 / 83.1; Explorer 113.2 / 97.6; PostgreSQL container 65.8 / 45.3 |
| Disk | node appdir 747,806 B; PostgreSQL database 9,886,743 B (100 blocks) |
| Backfill | 60 blocks from an empty migrated DB to the node sink in 1.3 s (46 blocks/s; too short to extrapolate) |
| Catch-up | max DAA lag 8 while mining with everything running (30 samples); cursor = sink 0.3 s after mining stopped |
| Readiness | `/ready` = ready 1.2 s after API start |
| Abrupt node kill | SIGKILL -> restart -> new blocks indexed -> ready again: 11.9 s (includes 10 s of mining) |
| Backup / restore | dump 104,752 B in 0.2 s; restore to a separate DB 0.5 s (incl. preflight); resume to sink 1.3 s |
| Not measured | network bandwidth (loopback only); index growth over long history; recovery of other scenarios |

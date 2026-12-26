# Indexer storage growth on Testnet and Mainnet

**Research task for Artem · 26 December 2026** · [Local tasks](TESTNET_SERVICES_TASKS.md) · [Deployment checklist](PQ_TESTNET_2_CUTOVER.md)

**Before Testnet backfill**, recommend where the new database should live and demonstrate how to add space without a planned indexer stop. Preserve the deployed Devnet database. If historical reads slow down, keep unaffected pages usable and let the affected view recover on its own. This task covers design and isolated experiments only. It grants no live access, spending or migration approval and adds no release gate.

**Preferred experiment.** Mount a durable, independently expandable data volume for PostgreSQL from day one. Keep the same path and grow capacity in place while the indexer writes. Where every layer supports online growth, neither PostgreSQL nor the indexer needs a planned restart. Confirm this on the actual storage stack. If a provider requires detaching the disk, a reboot or a new mount, exclude that path from automatic operation. Moving an existing Devnet cluster onto another disk needs its own migration plan.

**Work order.** Allow 4–8 hours for inventory and placement, then 8–16 hours for a local comparison and recovery drill. First deliver the [expansion design](#automatic-expansion) and [Explorer scenarios](#explorer-during-a-delay). A mock controller and browser tests can run before hosts arrive. Record hardware-dependent results later. Give a separate Mainnet recommendation if ongoing cost justifies splitting history.

## What the current code implies

- The [schema](../../../services/api/db/migrations/001_init_schema.sql) and [indexer additions](../../../services/api/db/migrations/003_indexer_compat.sql) create ordinary tables. No age-based storage policy was found in migrations 001–005 or the Rust writer. The server version in [local Compose](../../../services/docker-compose.yml) is PostgreSQL 15. Record the actual deployment version separately.
- The [upgrade check](../../../services/release-bundle/upgrade.py#L167-L171) requires the **database default** to be `pg_default`. It reads `pg_database.dattablespace`. Moving an individual relation can leave that value unchanged. A green check alone cannot qualify such a layout. [Orphan detection and free-space monitoring](../../../services/release-bundle/upgrade_steps.py#L402-L429) assume particular paths. Verify every affected filesystem, including during clone, restore and rollback. Preserve existing refusals.
- The [Rust writer](../../../services/indexer/rust/database/src/client.rs#L89-L98) limits each lock wait to 30 seconds. A [lock timeout](../../../services/indexer/rust/database/src/failure.rs#L36-L44) is transient. The [raw ingestion loop](../../../services/indexer/rust/indexer/src/main.rs#L228-L270) can retry from its durable cursor. Repeated waits and catch-up can take much longer than 30 seconds. A competing writer or broken invariant requires investigation. Check the single-writer lock, binding verification and cursor after reconnect. Distinguish process uptime, successful commits, API availability and time to catch up.
- A PostgreSQL copy serves the Explorer. Full native archives and their [restoration obligations](../QASPA_MVP.md#project-operated-history-retention--owner-direction-13-december-2026) are separate. Never prune accepted history merely to fit a smaller disk.

## Read-only baseline

Run this on the disposable migrated database before and after a representative backfill and again during steady writes. Use the same role, database and workload. Record time, node DAA, durable cursor, accepted payments and block counts with each sample. Use database size for the overall trend and the table list for attribution. Do not add the two totals.

```sql
BEGIN READ ONLY;
SET LOCAL lock_timeout = '2s';
SET LOCAL statement_timeout = '15s';

SELECT now() AS sampled_at, current_setting('server_version') AS server_version,
       pg_database_size(current_database()) AS database_bytes;

SELECT n.nspname AS schema_name, c.relname AS table_name,
       t.spcname AS table_space,
       pg_table_size(c.oid) AS table_including_toast_bytes,
       pg_indexes_size(c.oid) AS indexes_bytes,
       pg_total_relation_size(c.oid) AS total_bytes
FROM pg_class AS c
JOIN pg_namespace AS n ON n.oid = c.relnamespace
JOIN pg_database AS d ON d.datname = current_database()
JOIN pg_tablespace AS t ON t.oid = COALESCE(NULLIF(c.reltablespace, 0), d.dattablespace)
WHERE c.relkind = 'r' AND n.nspname = 'public'
ORDER BY total_bytes DESC, table_name;

SELECT i.relname AS index_name, t.spcname AS index_space,
       pg_relation_size(i.oid) AS main_fork_bytes
FROM pg_class AS i
JOIN pg_namespace AS n ON n.oid = i.relnamespace
JOIN pg_database AS d ON d.datname = current_database()
JOIN pg_tablespace AS t ON t.oid = COALESCE(NULLIF(i.reltablespace, 0), d.dattablespace)
WHERE i.relkind = 'i' AND n.nspname = 'public'
ORDER BY main_fork_bytes DESC, index_name;
COMMIT;
```

The table column identifies heap placement. Indexes can live elsewhere. The last query breaks down index main forks already included in the totals. Adjust the schema filter for non-public fixtures. See [PostgreSQL size functions](https://www.postgresql.org/docs/15/functions-admin.html#FUNCTIONS-ADMIN-DBSIZE). Read actual filesystem usage separately.

- [ ] Rank growth in blocks, block_parents, transactions, transaction_blocks, tx_inputs, tx_outputs, utxos, address_tx, tx_id_address_mapping and their indexes. Check dead tuples, vacuum, index overhead and query plans before attributing growth to history alone.
- [ ] Measure retained WAL separately from WAL generated, temporary files, logs, dumps and simultaneous old/new copies. Map each to the actual mount. Verify that volumes survive container recreation. A second directory on one filesystem adds no capacity.
- [ ] Compare backfill, mostly empty blocks, payment traffic and recovery after a pause. Record observation windows and sample sizes.
- [ ] Identify the smallest safe reserve on each mount from observed bursts, WAL, temporary space, concurrent operations and the time needed to expand or intervene. Record free bytes and percentage. No calendar forecast is required. Native archive size is a separate measurement.

### Local placement check, 26 December 2026

PostgreSQL 15.13, disposable local cluster, migrations 001–005 applied in order, 1,000 synthetic rows in address_tx. The baseline query showed the table and idx_address_tx_lookup in pg_default. Moving the table to a second tablespace left that index in pg_default. Moving the index separately changed its reported placement. The database default remained pg_default and the row count remained 1,000. Both directories shared one filesystem. This check covers catalog placement only.

A second run held the transaction open after `ALTER TABLE address_tx SET TABLESPACE scratch`. While `AccessExclusiveLock` was present, a separate SELECT and INSERT on address_tx each hit the test session's 250 ms lock timeout (55P03). A count on utxos succeeded. After COMMIT, retrying the insert succeeded and the count reached 1,001 with the same PostgreSQL start time. The wait was deliberately induced. It says nothing about real transfer duration, Rust writer uptime, separate devices or end-to-end availability.

## Compare three options

| Option | How capacity is added | What to measure or disprove |
|---|---|---|
| Expand the persistent database volume | Provision the mount before initial load, then grow the backing device and filesystem where supported. Keep PostgreSQL paths stable. | Is online growth supported end to end? Does a missing mount prevent startup on an empty fallback directory? Record I/O and commit gaps. Moving an existing data directory is a separate migration. |
| Place selected tables or indexes on another persistent volume | [Tablespaces](https://www.postgresql.org/docs/15/manage-ag-tablespaces.html) address storage locations. New objects can use a chosen location. Existing [tables](https://www.postgresql.org/docs/15/sql-altertable.html) and [indexes](https://www.postgresql.org/docs/15/sql-alterindex.html) move separately. | No automatic spillover or scheduled transfer. A table move takes an [ACCESS EXCLUSIVE lock](https://www.postgresql.org/docs/15/explicit-locking.html#LOCKING-TABLES) that can block reads and writes. Measure copy duration, WAL, headroom and timeouts. The extra disk must remain attached and durable. Never use removable media. |
| Partition selected history and place older partitions separately | [Declarative partitioning](https://www.postgresql.org/docs/15/ddl-partitioning.html) allows separate placement per partition. Creating future partitions and moving older ones require an explicit maintenance policy. | Define the partition key, routing, late writes, reorgs, backfill and maintenance locks. Parent unique keys must include the partition key. Show how block hash and transaction ID uniqueness, foreign keys and writer conflict targets survive before proposing a migration. |

## Automatic expansion

Start with a dry run using a fake storage provider. Prefer an existing managed resize policy if it covers the full path and limits below. Keep privileged storage operations out of the indexer and public API. A host-side worker may need to complete a provider resize.

1. **Identify the disk.** Map PostgreSQL's actual data path inside the container to the host mount, filesystem UUID, backing device and provider volume ID. Allow only the configured Testnet volume. Reject missing mounts, fallback directories, identity changes, read-only filesystems and stale measurements. Monitor other mounts separately.
2. **Decide early.** Sample free bytes and percent. After repeated low readings on either threshold, request enough space for the configured reserve and recovery margin. Use separate trigger and recovery thresholds. Treat a breached emergency reserve as an immediate alert. Check for stalled WAL cleanup, temporary files, inode pressure or I/O errors so a fault cannot cause unlimited growth.
3. **Bound the change.** Compute an absolute target rounded to a supported size. Check allowed increment, total volume limit, cost ceiling, cooldown, provider quota and any ongoing restore or upgrade. If unknown or outside policy, notify the operator with the observed shortage and next action. In dry run, log the proposal and stop before any change.
4. **Apply once.** Serialize per volume. Persist operation ID, old size, target, stage and provider request ID outside the stressed volume. On a timeout, duplicate alert or worker restart, reconcile the actual size and pending request before retrying. If the state is ambiguous, alert and wait. Never issue another paid increase to fix a pending filesystem resize.
5. **Verify each layer.** Wait for provider completion and check the size exposed to the OS. Grow any required partition, volume manager and mounted filesystem only through a tested online procedure for that stack. Confirm new free space from the database container at the original path. If a step fails, report the exact stage and resume there after reconciliation. Never shrink, detach, delete data or restart services automatically.
6. **Close the operation.** Check PostgreSQL and writer start times, ongoing commits under load, cursor progress, single writer, API readiness and a recent and early transaction. Log the actual increase, cost, longest gap and time to recover. Confirm headroom has returned before rearming. If it has not, escalate and suppress repeated purchases.

**Fixture acceptance.** Simulate a short dip, sustained pressure, duplicate triggers, an accepted request with a lost response, a worker crash between stages, an unchanged filesystem after device growth, a full quota, a wrong mount and a second low reading during cooldown. Assert zero mutations for dry run or unsupported layouts and exactly one resize for a successful incident. Show alert delivery on the test sink. Keep a manual expansion procedure for hosts without safe automation.

## Explorer during a delay

Use the existing [API readiness and coverage](../../../services/api/cmd/api/ready.go), [index state](../../../services/explorer/app/utils/indexState.ts), [refresh hook](../../../services/explorer/app/hooks/useIndexState.ts) and [address view](../../../services/explorer/app/routes/addressdetails.tsx). Track the outcome of each query separately. A slow history request alone cannot identify a storage operation or prove that the whole index is stale.

| Observed condition | What a user should see | Recovery |
|---|---|---|
| A user opens an older page while live queries succeed | Keep search, navigation and independently valid data usable. Show “Loading older transactions…” in the requested panel. Keep its space reserved. | Replace just that panel when ready. Preserve the requested page, tab, filters and scroll position. |
| History times out or returns a temporary failure | “History is taking longer than usual. Retrying…” Keep the last successful result only for the same chain, address, filters and page, visibly dated. Otherwise show a placeholder. | Retry transient failures with bounded backoff and jitter. After the limit show “History temporarily unavailable” with a Retry button. Stop the spinner. |
| The writer falls behind or the API loses its source | Use the existing status for that cause. Show the last indexed checkpoint if known. Label stale values and withhold verified status. | Recheck identity, coverage and freshness, then refetch affected queries. Clear the warning only after the corresponding checks pass. |
| No trustworthy result or identity changed | Hide mismatched cached data. A timeout never means zero balance, empty history or transaction not found. | Cancel obsolete queries and ignore late responses. Accept an empty result only with a successful request and sufficient coverage. |

- [ ] Exercise page 1 → delayed page 2 → page 3 and an address or network change during retry. No stale page replacement, duplicate rows, lost selection or full reload. For an invalidated cursor after a reorg, explain the reset and offer a return to the latest valid page.
- [ ] Bound concurrent historical queries and cancel expired SQL work. Coalesce retries from refresh events. Verify that a burst of old-page requests leaves connections for current reads and readiness. Compare recent and historical latency, errors, pool waits and writer progress separately.
- [ ] Test a blocked history query with live commits, then a shared-table lock that also blocks the writer. Show the local waiting state in the first case and honest index lag once freshness fails in the second. Capture both and recovery in a browser test. If the whole database is unavailable, display the outage explicitly.

## When a second volume is needed

If in-place growth hits a limit or cheaper long-term storage matters, evaluate moving bounded history ranges. Never schedule repeated whole-table moves on the active writer. A tablespace is part of the live cluster. Its loss can affect the entire service. It cannot guarantee that only old pages will wait.

1. Map reads and writes first. [Current UTXO queries](../../../services/api/db/sqlc/queries/addresses.sql#L24-L40) join tx_outputs, including old unspent outputs. [Address history](../../../services/api/db/sqlc/queries/addresses.sql#L42-L68) can span the full range. Check query plans, pruning, cross-range pagination, old outputs spent today, late acceptance, reorgs and backfill.
2. Prototype one range on a disposable copy. Keep current writes and required lookups available. Checkpoint copy progress, reconcile concurrent changes, compare counts and sampled records at a common cursor, then test a bounded switch and reversal. Keep the old copy until independently verified. An interrupted job must resume safely.
3. If a shared lock or disk failure can block current traffic beyond tolerance, compare an independent history store with a separate read path and bounded connection pool. Include routing, consistency, restore and operating cost. Defer any schema or service split to a reviewed decision.

## Isolated rehearsal

Use a disposable PostgreSQL instance with the real migrations, a local node and the existing Rust writer. Use distinct test volumes for performance results. If only directories are available, label the result a functional check. Never detach active storage, relocate live files by hand, or change the running deployment.

1. Take baseline samples. Record PostgreSQL start time, backend sessions, writer process identity, lock owner, cursor, /ready, event age and API latency. Record a known early block, transaction, UTXO set and address balance.
2. Compare the baseline with expansion or placement under steady writes. Bound waits and stop the experiment on unexpected lock contention, insufficient space or loss of integrity. In a separate fixture test a busy table and a cancelled move. Distinguish mount preparation downtime from SQL lock duration.
3. Repeat a writer reconnect and verify there is only one writer, no skipped or duplicated acceptances and no cursor reset. Reconcile current and early records against the node at the same checkpoint after catch-up.
4. Exercise [backup and isolated restore](../../../services/release-bundle/RUNBOOK.md#L394-L435) with the proposed layout, then test the target without the extra tablespace. Document explicit remapping or [pg_restore --no-tablespaces](https://www.postgresql.org/docs/15/app-pgrestore.html) only if tested and space permits. Verify upgrade space accounting, rollback, mount checks on reboot and recovery from missing storage on an offline copy.
5. If uninterrupted writes cannot be demonstrated, give the measured maintenance window, preparation steps, safe stop point, reversal procedure and expected catch-up. Record what a fresh second database and a verified route switch would cost if a short pause is unacceptable.

## Required result

Return the experiment inputs, commands, redacted results and a decision table. Mark missing hardware or unsupported cases explicitly. A running process alone cannot demonstrate uninterrupted indexing.

| Layout and workload | DB restart / writer restart | Longest commit gap / lock wait | API p95 / errors | Peak lag / catch-up | Peak free space needed per mount | Restore and rollback |
|---|---|---|---|---|---|---|
| Current baseline | Pending | Pending | Pending | Pending | Pending | Pending |
| Expanded volume | Pending | Pending | Pending | Pending | Pending | Pending |
| Selected relation on second volume | Pending | Pending | Pending | Pending | Pending | Pending |

Recommend initial Testnet placement, thresholds, cost and size limits, a fallback and a Mainnet reassessment point. Attach the simulated incident log and Explorer screenshots during delay and recovery. Estimate required changes to operations, schema, indexer, API and upgrade tools separately. Submit findings for owner review before any live move or recurring automation.

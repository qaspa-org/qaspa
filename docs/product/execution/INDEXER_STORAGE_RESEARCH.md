# Testnet PostgreSQL on a dedicated second disk

**Research task for Artem · 26 December 2026** · [Local tasks](TESTNET_SERVICES_TASKS.md) · [Deployment checklist](PQ_TESTNET_2_CUTOVER.md)

**Deployment assumption.** The system disk is small. A second persistent disk with spare capacity will already be attached to the PostgreSQL host. Put the entire fresh Testnet PostgreSQL cluster on that disk before the first indexed block. The indexer continues writing through its usual database connection. Ordinary growth needs no restart, scheduled transfer, provider API or disk purchase.

**Scope for Artem.** Prepare the [mount and startup checks](#second-disk-setup) and [Explorer delay tests](#explorer-during-a-delay) now on fixtures. Allow 4–8 hours for inventory and layout, then 8–16 hours for local rehearsal and recovery. Record real disk performance and reboot evidence when hosts arrive. Preserve the running Devnet deployment. This brief adds no release gate or authorization for live changes.

## Second disk setup

| Location | What lives there | How to verify |
|---|---|---|
| System disk | OS, application binaries, configuration and bounded logs | Measure root usage before and after backfill. Check container logs, temporary downloads and dump paths for unexpected growth. |
| Pre-attached second disk | Dedicated Testnet cluster, including tables, indexes, WAL and database temporary files under the default layout | Verify the actual filesystem behind the cluster, sample table and index paths and WAL. Check usage during sustained writes. |
| Independent recovery storage | Recoverable backup and configuration per the existing runbook | Restore to an isolated instance. A copy on the data disk shares its failure risk. |

1. **Identify the target before writing.** On the database host record the expected disk ID, filesystem UUID, mount point, free bytes and inodes. Verify the backing device differs from the system disk. Configure a persistent mount by stable identity. Reject a missing, unexpected or read-only device. Never format a discovered disk automatically.
2. **Set the startup order.** Require the verified mount before creating any directory, starting PostgreSQL or allowing a container to initialize a database. For example, mount at `/srv/qaspa-data`, create a PostgreSQL-owned `postgres` subdirectory and put the cluster under `/srv/qaspa-data/postgres/pq-testnet-2`. Follow [PostgreSQL's secondary filesystem guidance](https://www.postgresql.org/docs/15/creating-cluster.html). Allow initialization only during explicit first provisioning. On normal startup require the expected existing cluster. An empty directory after reboot must stop startup and alert the operator.
3. **Match the actual installation.** The [release runbook](../../../services/release-bundle/RUNBOOK.md#L32-L40) takes a connection URL to an existing database. Create the fresh Testnet cluster on the second disk, then provision the service database and role there. Creating another database inside a cluster on the system disk alone leaves default placement unchanged. If PostgreSQL runs in a container, map the verified host directory to its actual data directory. [Local Compose](../../../services/docker-compose.yml#L7-L19) uses a named volume at `/var/lib/postgresql/data` for PostgreSQL 15. Its name alone proves nothing about the underlying device. Verify restart policies cannot bypass the mount check.
4. **Prove placement.** As the database operator, run the read-only query below after migrations. Resolve paths relative to the reported data directory, including symlinks and container-to-host mappings. Check the resulting mount identities for the table, index, `pg_wal` and temporary files. See [PostgreSQL file layout](https://www.postgresql.org/docs/15/storage-file-layout.html). Retain default placement unless a separate design is reviewed. Do not elevate the application role for this check.
5. **Protect both disks.** Alert on low space, inodes, write errors and high latency on each filesystem. Reserve room for WAL, temporary work and upgrade copies. For the [bundle upgrade checks](../../../services/release-bundle/upgrade.py#L353-L368), map `UPGRADE_PG_DATA_FS` and `UPGRADE_PG_WAL_FS` to accessible paths on their actual filesystems. Normally both identify the second disk here. Check the separate backup path as well. An alert triggers operator review only. Never divert writes to root or delete history.

```sql
SELECT current_database() AS database_name,
       current_setting('data_directory') AS cluster_directory,
       pg_relation_filepath('public.address_tx') AS table_path,
       pg_relation_filepath('public.idx_address_tx_lookup') AS index_path;
```

**If the database already contains data**, leave it in place during this task. Mounting a disk over an existing data directory hides the old files. For a future relocation, rehearse a consistent backup and isolated restore, account for writes since the snapshot and plan a controlled switch with one writer. Verify the chain and cursor before resuming. Measure the interruption and rollback path separately. The fresh Testnet deployment avoids that migration.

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
- [ ] Identify the smallest safe reserve on each mount from observed bursts, WAL, temporary space, concurrent operations and the time needed for operator intervention. Record free bytes and percentage. No calendar forecast is required. Native archive size is a separate measurement.

### Local placement check, 26 December 2026

PostgreSQL 15.13, disposable local cluster, migrations 001–005 applied in order, 1,000 synthetic rows in address_tx. The baseline query showed the table and idx_address_tx_lookup in pg_default. Moving the table to a second tablespace left that index in pg_default. Moving the index separately changed its reported placement. The database default remained pg_default and the row count remained 1,000. Both directories shared one filesystem. This check covers catalog placement only.

A second run held the transaction open after `ALTER TABLE address_tx SET TABLESPACE scratch`. While `AccessExclusiveLock` was present, a separate SELECT and INSERT on address_tx each hit the test session's 250 ms lock timeout (55P03). A count on utxos succeeded. After COMMIT, retrying the insert succeeded and the count reached 1,001 with the same PostgreSQL start time. The wait was deliberately induced. It says nothing about real transfer duration, Rust writer uptime, separate devices or end-to-end availability.

## Why periodic transfers are unnecessary

The [default tablespace](https://www.postgresql.org/docs/15/manage-ag-tablespaces.html) already uses the second disk when the whole cluster lives there. PostgreSQL does not automatically combine free space across the two disks. Keep the system disk out of the database capacity budget.

Only revisit separate tablespaces or [partitions](https://www.postgresql.org/docs/15/ddl-partitioning.html) if measurements justify splitting the workload later. Moving an existing [table](https://www.postgresql.org/docs/15/sql-altertable.html) can [block reads and writes](https://www.postgresql.org/docs/15/explicit-locking.html#LOCKING-TABLES) and its [indexes](https://www.postgresql.org/docs/15/sql-alterindex.html) need separate handling. Even current [UTXO queries](../../../services/api/db/sqlc/queries/addresses.sql#L24-L40) can read old outputs. A slow or lost data disk can therefore affect current traffic too.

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

## Isolated rehearsal

Use a disposable cluster with the real migrations, a local node and the Rust writer. Simulate mount metadata for unit tests. Two directories on one filesystem cannot prove physical isolation, sustained write speed or reboot behavior. Never detach active storage.

1. Before initialization, try a missing mount with an existing empty directory on root, a wrong UUID, the system device and a read-only disk. Each failure must prevent initialization and service startup. Check the fallback directory remains untouched.
2. Start with the correct mount. Run migrations and the placement query. Sample both filesystems before backfill, under steady writes and during catch-up. Confirm commits advance, including while Explorer queries early history. Compare WAL flush latency, commit gaps, API p95 and index lag with the baseline. Investigate whether the second disk sustains the workload.
3. Test low-space alerts on both mounts using synthetic readings. Record the affected path, reserve and response. A test alert alone must cause no service restart, file movement or capacity change.
4. On an isolated instance, record early and recent transactions and the durable cursor. Test a clean reboot or container recreation. Verify the same mount and cluster, one writer and recovery without gaps or duplicate acceptances. Test delayed mounting and an unexpectedly empty data directory on a separate fixture. Require explicit recovery before using a replacement disk.
5. Exercise [backup and isolated restore](../../../services/release-bundle/RUNBOOK.md#L391-L435) and verify upgrade space accounting. Reconcile balances, transactions and UTXOs with the node at a common checkpoint. Capture the Explorer delay and recovery cases above.

## Required result

Return the proposed mount and service configuration, startup guard, redacted query output, test commands, incident evidence and Explorer screenshots. Mark real-host checks pending until verified. Report both normal indexing and planned restart separately.

| Evidence | Before backfill | Under writes | After reboot |
|---|---|---|---|
| Disk identity, cluster path, table, index and WAL placement | Pending | Pending | Pending |
| Free bytes and inodes on root and data filesystems | Pending | Pending | Pending |
| Writer and PostgreSQL start times, longest commit gap, lag and catch-up | Pending | Pending | Pending |
| Recent and historical API latency, errors and Explorer behavior | Pending | Pending | Pending |

Document any installation-specific changes for Mainnet. Keep capacity procurement and data migration outside this task.

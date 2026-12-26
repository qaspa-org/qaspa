# Testnet indexer storage with Hetzner Storage Box

**Research task for Artem · 26 December 2026** · [Local tasks](TESTNET_SERVICES_TASKS.md) · [Deployment checklist](PQ_TESTNET_2_CUTOVER.md)

**Storage decision to verify before backfill.** The proposed extra storage is a Hetzner Storage Box. [Hetzner's storage comparison](https://docs.hetzner.com/storage/general/which-storage-is-right-for-me/) lists shared HDDs and file access over the network, including SMB, SFTP and rsync. It recommends local server storage for running databases because of latency and filesystem and caching guarantees. A successful mount or a fast file copy cannot establish suitability for PostgreSQL.

**Proposed layout.** Run the fresh Testnet PostgreSQL cluster on local SSD or NVMe. Storage Box is optional for completed backup files. Keep it outside startup, indexing, recovery from an ordinary service restart and all Explorer requests. Storage Box contributes **zero bytes** to live database capacity. No scheduled movement of database files, provider automation or new backup scheduler is proposed.

**Scope for Artem.** Prepare the [local storage checks](#local-storage-setup), [space study](#reducing-local-space-use) and [Explorer delay tests](#explorer-during-a-delay) on fixtures. Allow 4–8 hours for inventory and layout, then 8–16 hours for local rehearsal and recovery. Record hardware performance and reboot evidence when hosts arrive. Preserve Devnet. This brief grants no live access, external transfers, purchases or schema changes and adds no release gate.

## Local storage setup

| Location | What lives there | How to verify |
|---|---|---|
| Local SSD or NVMe on the database host | Testnet cluster including all active tables, old partitions, indexes, WAL and temporary work | Identify the backing device and check sustained writes and catch-up under Explorer load. |
| System filesystem | OS, applications, bounded logs and any local backup staging | If shared with PostgreSQL, count free space once and reserve for all simultaneous consumers. |
| Optional Storage Box | Completed, encrypted recovery artifacts | Retrieve an isolated test copy, verify integrity and restore locally. Simulate an unavailable destination without disturbing indexing. |

1. **Identify the target before writing.** Record the database host, approved local device, filesystem, mount, usable bytes and inodes. Resolve container mounts to their host source. Exclude Storage Box, network shares and paths of unknown origin from all live database paths, including tablespaces. Do not rely on the mount directory name or a speed test.
2. **Protect startup.** If a separate local drive is available, require its persistent mount by stable identity before creating directories or starting PostgreSQL. Use a PostgreSQL-owned subdirectory per [PostgreSQL's secondary filesystem guidance](https://www.postgresql.org/docs/15/creating-cluster.html). Reject missing, unexpected or read-only storage. Allow initialization only during explicit first provisioning. If the approved local SSD also hosts the OS, verify the intended path and shared reserve. An unexpectedly empty directory after reboot must stop startup and alert the operator.
3. **Match the actual installation.** The [release runbook](../../../services/release-bundle/RUNBOOK.md#L32-L40) takes a connection URL to an existing database. Provision the service database and role on the verified local storage of the database server. A disk attached to the indexer process on another host cannot change PostgreSQL placement. If PostgreSQL runs in a container, map the verified host directory to its actual data directory. [Local Compose](../../../services/docker-compose.yml#L7-L19) uses a named volume at `/var/lib/postgresql/data` for PostgreSQL 15. Its name alone proves nothing about the underlying device. Verify restart policies cannot bypass the mount check.
4. **Prove placement.** As the database operator, run the read-only query below after migrations. Resolve paths relative to the reported data directory, including symlinks and container-to-host mappings. Check the resulting mount identities for the table, index, `pg_wal` and temporary files. See [PostgreSQL file layout](https://www.postgresql.org/docs/15/storage-file-layout.html). Retain default placement unless a separate design is reviewed. Do not elevate the application role for this check.
5. **Protect local capacity.** Alert on low space, inodes, write errors and high latency on each filesystem. Reserve room for WAL, temporary work and upgrade copies. For the [bundle upgrade checks](../../../services/release-bundle/upgrade.py#L353-L368), map `UPGRADE_PG_DATA_FS` and `UPGRADE_PG_WAL_FS` to accessible paths on their actual filesystems. Check backup staging as well. Keep paths used by the upgrade checks available locally. An alert triggers operator review only. Never divert writes to root or delete history.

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

## Reducing local space use

1. Rank actual bytes by table, index and retained WAL with the [baseline queries](#read-only-baseline). Separate live growth from dump accumulation, dead tuples and temporary peaks. Moving completed dumps off-host only helps if those dumps were consuming local space. It cannot shrink live PostgreSQL data.
2. On a disposable clone, examine [input indexes](../../../services/api/db/migrations/001_init_schema.sql#L99-L117), [output indexes](../../../services/api/db/migrations/001_init_schema.sql#L133-L163) and [UTXO address indexes](../../../services/api/db/migrations/001_init_schema.sql#L212-L239). The single-column transaction ID indexes overlap the leading column of composite unique keys. Test their benefit with representative plans, write throughput, lookup latency and size. Preserve uniqueness and query behavior. Overlap alone does not justify dropping anything.
3. If measured local capacity or sustained I/O falls short, compare a larger local SSD configuration, an extra physical SSD where supported, and a separate PostgreSQL host with sufficient local NVMe. Verify actual server model and usable capacity before relying on upgrades. [Hetzner's hardware guide](https://docs.hetzner.com/robot/dedicated-server/dedicated-server-hardware/dedicated-server-hardware-overview/) lists model restrictions, including fixed Server Auction configurations. For a separate database host, qualify network latency, connection security and deployment support before selecting it.
4. Treat on-demand archival history as a separate future design. A [tablespace](https://www.postgresql.org/docs/15/manage-ag-tablespaces.html) or attached partition remains part of the live cluster. Never place one on Storage Box. Moving a [table](https://www.postgresql.org/docs/15/sql-altertable.html) can [block reads and writes](https://www.postgresql.org/docs/15/explicit-locking.html#LOCKING-TABLES). Even current [UTXO queries](../../../services/api/db/sqlc/queries/addresses.sql#L24-L40) read old outputs. Any future split must prove complete history, late spend handling, reorg correctness, local lookup coverage and recovery before considering removal of any local rows.

## Optional backup destination

Use the [existing backup and restore procedure](../../../services/release-bundle/RUNBOOK.md#L391-L435). Keep the working directory local and reserve room for a complete dump. The bundle copies a service environment file containing credentials. Never send that file or a database dump in plaintext. For an isolated rehearsal, use synthetic data and a local stand-in for the remote destination. Protect recovery keys independently. Verify the retrieved copy and checkpoint through an isolated restore. Never synchronize the live data directory.

A failed or partial transfer must leave the previous verified copy usable, report backup age and avoid unlimited local retries or staging growth. Preserve the required recovery copies. Simulate the destination being offline during boot and normal traffic. PostgreSQL, the writer and Explorer should continue without waiting for it.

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

Use a disposable cluster with the real migrations, a local node and the Rust writer. Simulate mount metadata for unit tests. Directories on a single development machine cannot establish target hardware performance or boot behavior. Never detach active storage.

1. Simulate a network share configured as the database path, an unknown device and read-only storage. For a dedicated local mount, also try a missing mount with an empty directory on root and a wrong UUID. Each invalid configuration must prevent initialization and leave the fallback directory untouched. Check the approved shared local SSD case independently.
2. Run the migrations and placement query. Sample local usage before backfill, under steady writes and during catch-up. Compare WAL flush latency, commit gaps, API p95 and index lag under concurrent recent and historical reads. Measure whether backlog drains under ongoing traffic. Report local bytes consumed and remaining reserve.
3. Test low-space alerts using synthetic readings. Interrupt a simulated backup transfer. Check that commits, cursor progress and current and historical reads continue. Distinguish backup failure from index readiness.
4. On an isolated instance, record early and recent transactions and the durable cursor. Test a clean reboot or container recreation. Verify the same mount and cluster, one writer and recovery without gaps or duplicate acceptances. Test delayed mounting and an unexpectedly empty data directory on a separate fixture. Require explicit recovery before using a replacement disk.
5. Exercise [backup and isolated restore](../../../services/release-bundle/RUNBOOK.md#L391-L435) and verify upgrade space accounting. Reconcile balances, transactions and UTXOs with the node at a common checkpoint. Capture the Explorer delay and recovery cases above.

## Required result

Return the proposed local layout, startup checks, redacted query output, space savings and query trade-offs, test commands, incident evidence and Explorer screenshots. State explicitly whether existing local storage suffices or a different host configuration is needed. Mark real-host checks pending until verified. Report both normal indexing and planned restart separately.

| Evidence | Before backfill | Under writes | After reboot |
|---|---|---|---|
| Disk identity, cluster path, table, index and WAL placement | Pending | Pending | Pending |
| Free bytes and inodes per distinct local filesystem | Pending | Pending | Pending |
| Writer and PostgreSQL start times, longest commit gap, lag and catch-up | Pending | Pending | Pending |
| Recent and historical API latency, errors and Explorer behavior | Pending | Pending | Pending |

Document any installation-specific changes for Mainnet. Keep capacity procurement and data migration outside this task.

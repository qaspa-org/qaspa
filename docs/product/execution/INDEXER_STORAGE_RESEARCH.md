# Testnet indexer storage on Contabo

**Research task for Artem · 26 December 2026** · [Local tasks](TESTNET_SERVICES_TASKS.md) · [Deployment checklist](PQ_TESTNET_2_CUTOVER.md)

**First experiment.** Run a fresh Testnet PostgreSQL instance and the Rust indexer together on Storage VPS 30, using the SSD presented to that VM. Test the API and Socket alongside them. Keep the current deployment serving Devnet while evaluating the Testnet path. Storage VPS is a full virtual machine. Do not mount its filesystem on VDS S for PostgreSQL, copy live data files across the network or add the two disk sizes together.

**Scope for Artem.** Prepare the [local storage checks](#local-storage-setup), [space study](#reducing-local-space-use) and [Explorer delay tests](#explorer-during-a-delay) on fixtures. Allow 4–8 hours for inventory and layout, then 8–16 hours for local rehearsal and recovery. Record hardware performance and reboot evidence when hosts arrive. Preserve Devnet. This brief grants no live access, external transfers, purchases or schema changes and adds no release gate.

## Contabo host roles

These are catalogue baselines for a candidate layout. Verify the order, optional storage, region and actual usable filesystem on each instance. Keep identifiers, IPs and account details in the private deployment record.

| Plan | Published resources | Candidate role if these are the two launch hosts |
|---|---|---|
| [Storage VPS 30](https://docs.contabo.com/docs/servers-hosting/vps/) | 6 shared vCPUs, 18 GB RAM, 1 TB SSD, 600 Mbit/s port | Archive A as the primary source, PostgreSQL, indexer and API/Socket under combined load. No mining. |
| [Virtual Dedicated Server S](https://docs.contabo.com/docs/servers-hosting/max-performance-vps/) | 6 dedicated vCores, 24 GB RAM, 180 GB NVMe, 250 Mbit/s port | Archive B with its local solo miner only after confirming storage headroom and permission for this plan. |

**Before assigning roles**

- [ ] The [deployment guide](../../../testnet/deploy/pq-testnet-2/README.md#what-runs-where) calls for two archives from block one in different regions or with different providers. Verify region separation if both use Contabo. Document shared provider and account risk. If the pair is for Services only, identify both archive hosts separately.
- [ ] The guide budgets 200 GB per archive. Standard VDS S is 20 GB short even before OS and logs. This is a planning allowance, not a startup requirement. Verify added capacity or obtain a larger configuration before relying on B for sustained archival operation. [VDS upgrades](https://help.contabo.com/en/support/solutions/articles/103000404620) require a support inquiry. Do not assume an online extension. On A, reserving 200 GB for the archive leaves at most 800 GB nominal before OS, logs, maintenance and database overhead. Measure actual free bytes.
- [ ] [Contabo's VPS policy](https://help.contabo.com/en/support/solutions/articles/103000271608-can-i-setup-mining-on-my-server-) excludes mining on Storage VPS. Its [VDS guidance](https://contabo.com/blog/can-i-use-contabo-servers-for-crypto/) distinguishes dedicated resources. Recheck current plan terms for B before even a mining benchmark. Hold mining if permission is unclear.
- [ ] Prefer a local node connection on A. Verify loopback or protected transport from each process, including separate containers. Only expose the intended application routes and peer connectivity. Keep PostgreSQL and raw RPC private. If another Services host is required, [Contabo private networking](https://docs.contabo.com/docs/network-services/private-networking/) is regional and VDS provisioning goes through support. Do not assume a cross-region private LAN. Qualify protected connections and recovery separately. The [single-host recovery guide](../../../services/release-bundle/RUNBOOK.md#L550-L555) excludes multi-host layouts.

## Combined load test

Contabo describes Storage VPS as optimized for capacity. SSD capacity and port speed do not establish sustained write latency. Use the same software revision, test chain, checkpoint interval and Explorer query mix for each run. Rehearse locally first. Repeat on isolated target instances before routing users.

1. Record archive-only performance on A while following B. Measure node tip lag, CPU steal, available RAM, swap, disk latency and free bytes. Keep mining off A.
2. Add PostgreSQL and the writer. Compare indexing from genesis with steady ingestion. Include a payment workload and compaction. Add concurrent current balances, old transactions and address pagination. Record WAL flush latency, longest commit gap, API p95 and errors, and both node and index progress.
3. Pause the fixture writer while blocks continue. Resume from the stored cursor. Record backlog at resume and time to drain under ongoing traffic. Validate balances and early and recent transactions at a common checkpoint. Repeat under different load windows to expose variability on shared CPUs.
4. Check peak combined usage during backup and upgrade rehearsal. Count the shared filesystem once. Verify that the archive, PostgreSQL, WAL, working copies, staged dump and OS reserve fit together. Retain a separate recovery copy.
5. Recommend co-location only if the node stays current, backlog drains, query latency meets the agreed target and free space remains above reserve. If contention persists, compare an isolated Services host and a larger local SSD/NVMe configuration. Keep both archives and avoid shifting database files to a remote mount. Report the limiting resource before recommending a purchase.

## Local storage setup

| Location | What lives there | How to verify |
|---|---|---|
| Local SSD or NVMe on the database host | Testnet cluster including all active tables, old partitions, indexes, WAL and temporary work | Identify the backing device and check sustained writes and catch-up under Explorer load. |
| System filesystem | OS, applications, bounded logs and any local backup staging | If shared with PostgreSQL, count free space once and reserve for all simultaneous consumers. |
| Independent backup destination | Completed, encrypted recovery artifacts | Retrieve an isolated test copy, verify integrity and restore locally. Simulate an unavailable destination without disturbing indexing. |

1. **Identify the target before writing.** Record the database host, approved local device, filesystem, mount, usable bytes and inodes. Resolve container mounts to their host source. Exclude network shares and paths of unknown origin from all live database paths, including tablespaces. Do not rely on the mount directory name or a speed test.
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
3. If capacity or sustained I/O falls short, use the [combined load test](#combined-load-test) to distinguish CPU contention, storage latency and space pressure. [Contabo's plan table](https://docs.contabo.com/docs/servers-hosting/vps/) lists no storage extension add-on for Storage VPS. Verify migration requirements before depending on a plan change.
4. Treat on-demand archival history as a separate future design. A [tablespace](https://www.postgresql.org/docs/15/manage-ag-tablespaces.html) or attached partition remains part of the live cluster. Keep those files on the database host. Moving a [table](https://www.postgresql.org/docs/15/sql-altertable.html) can [block reads and writes](https://www.postgresql.org/docs/15/explicit-locking.html#LOCKING-TABLES). Even current [UTXO queries](../../../services/api/db/sqlc/queries/addresses.sql#L24-L40) read old outputs. Any future split must prove complete history, late spend handling, reorg correctness, local lookup coverage and recovery before considering removal of any local rows.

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
| Archive lag, CPU steal, RAM, swap and disk latency | Pending | Pending | Pending |
| Disk identity, cluster path, table, index and WAL placement | Pending | Pending | Pending |
| Free bytes and inodes per distinct local filesystem | Pending | Pending | Pending |
| Writer and PostgreSQL start times, longest commit gap, lag and catch-up | Pending | Pending | Pending |
| Recent and historical API latency, errors and Explorer behavior | Pending | Pending | Pending |

Document any installation-specific changes for Mainnet. Keep capacity procurement and data migration outside this task.

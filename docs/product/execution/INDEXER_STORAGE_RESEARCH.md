# Indexer storage growth on Testnet and Mainnet

**Research task for Artem · 26 December 2026** · [Local tasks](TESTNET_SERVICES_TASKS.md) · [Deployment checklist](PQ_TESTNET_2_CUTOVER.md)

**Decision needed before Testnet backfill.** Where should PostgreSQL live on day one, and how can we add capacity later while the indexer is running? Deliver a short recommendation for Testnet and a separate long-term option for Mainnet. Start now on a disposable database. Estimate 4–8 hours for the inventory and placement recommendation, then 8–16 hours for a local comparison and recovery drill. Real hardware measurements follow when available.

**First option to evaluate:** put the new Testnet database cluster on a durable, expandable data volume before indexing. Preserve the existing Devnet database. If the host supports online expansion through every layer, this can avoid moving populated tables later. Verify provider, device, volume manager, filesystem and container support before promising continuity. If existing capacity suffices, name the measured trigger for expansion. This brief authorizes research only. It makes no production changes and adds no release gate.

## What the current code implies

- The [schema](../../../services/api/db/migrations/001_init_schema.sql) and [indexer additions](../../../services/api/db/migrations/003_indexer_compat.sql) create ordinary tables. No age-based storage policy was found in migrations 001–005 or the Rust writer. The server version in [local Compose](../../../services/docker-compose.yml) is PostgreSQL 15. Record the actual deployment version separately.
- The [upgrade check](../../../services/release-bundle/upgrade.py#L167-L171) requires the **database default** to be `pg_default`. It reads `pg_database.dattablespace`. Moving an individual relation can leave that value unchanged. A green check alone cannot qualify such a layout. [Orphan detection and free-space monitoring](../../../services/release-bundle/upgrade_steps.py#L402-L429) assume particular paths. Verify every affected filesystem, including during clone, restore and rollback. Preserve existing refusals.
- The [Rust writer](../../../services/indexer/rust/database/src/client.rs#L89-L98) sets a 30-second lock timeout and can retry transient errors from durable state. Check the single-writer lock, binding verification and cursor after reconnect. Distinguish process uptime, successful commits, API availability and time to catch up.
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
- [ ] Compare backfill, mostly empty blocks, payment traffic and recovery after a pause. Record observation windows and sample sizes. Keep the node archive growth estimate out of the PostgreSQL forecast.
- [ ] Give low, typical and high scenarios for 7, 30, 90 and 365 days. Use observed growth per period and workload assumptions. Report days left per volume as (free bytes minus reserved headroom) divided by positive daily growth. When growth is unknown, show unknown. Include time to order storage, move, validate and reverse the change. State cost and uncertainty.

### Local placement check, 26 December 2026

PostgreSQL 15.13, disposable local cluster, migrations 001–005 applied in order, 1,000 synthetic rows in address_tx. The baseline query showed the table and idx_address_tx_lookup in pg_default. Moving the table to a second tablespace left that index in pg_default. Moving the index separately changed its reported placement. The database default remained pg_default and the row count remained 1,000. Both directories shared one filesystem. This check covers catalog placement only. No live writer, separate device, upgrade, recovery or interruption timing was tested.

## Compare three options

| Option | How capacity is added | What to measure or disprove |
|---|---|---|
| Expand the persistent database volume | Provision the mount before initial load, then grow the backing device and filesystem where supported. Keep PostgreSQL paths stable. | Is online growth supported end to end? Does a missing mount prevent startup on an empty fallback directory? Record I/O and commit gaps. Moving an existing data directory is a separate migration. |
| Place selected tables or indexes on another persistent volume | [Tablespaces](https://www.postgresql.org/docs/15/manage-ag-tablespaces.html) address storage locations. New objects can use a chosen location. Existing [tables](https://www.postgresql.org/docs/15/sql-altertable.html) and [indexes](https://www.postgresql.org/docs/15/sql-alterindex.html) move separately. | No automatic spillover or scheduled transfer. A table move takes an [ACCESS EXCLUSIVE lock](https://www.postgresql.org/docs/15/explicit-locking.html#LOCKING-TABLES) that can block reads and writes. Measure copy duration, WAL, headroom and timeouts. The extra disk must remain attached and durable. Never use removable media. |
| Partition selected history and place older partitions separately | [Declarative partitioning](https://www.postgresql.org/docs/15/ddl-partitioning.html) allows separate placement per partition. Creating future partitions and moving older ones require an explicit maintenance policy. | Define the partition key, routing, late writes, reorgs, backfill and maintenance locks. Parent unique keys must include the partition key. Show how block hash and transaction ID uniqueness, foreign keys and writer conflict targets survive before proposing a migration. |

Moving old rows periodically requires a defined unit of movement. First test whether an expandable volume solves the problem with no schema changes. If proposing partitions, explain how to migrate existing data and what remains writable, such as spent status and acceptance. Retain old transaction lookup and do not weaken identity or uniqueness constraints.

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

Recommend initial Testnet placement, a trigger to expand, a fallback and a Mainnet reassessment point. Estimate required changes to operations, schema, indexer, API and upgrade tools separately. Submit findings for owner review before any live move or recurring automation.

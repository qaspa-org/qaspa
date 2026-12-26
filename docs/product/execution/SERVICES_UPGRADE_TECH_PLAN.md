# Technical plan: upgrading the services with a DB schema change

**Status:** technical plan for the assignment `SERVICES_UPGRADE_PATH_PLAN.md` (section 7), revision 4. There is no code. This revision
closes the review of the second revision (comment 7856816848 on #124) and the clarification to it (7856839332). The decisions that the
reviewer marked (C), the owner entrusted to them; they have been taken and recorded in section 12. Implementation starts after a repeat
review of this revision and after the owner grants the rights on the host (12.1, item 4). The `file:line` references were checked against
master `05f09c97` on 19.12. Abbreviation: RB = `services/release-bundle/`. The mark "according to the reviewer" means a note by
the operator about the host that cannot be verified from the repository.

## 0. Facts the plan rests on

1. **`pilot.sh start` cannot migrate across a schema change.** `preflight` runs before `api migrate`
   (`RB/pilot.sh:194-196`) and refuses on any live schema that differs from the bundle's schema (`RB/preflight.py:219-224`).
   The new command runs the candidate's `api migrate` explicitly.
2. **Rolling back the bundle alone after a migration is impossible.** The Rust indexer accepts exactly one schema (`SCHEMA_VERSIONS =
   5..=5`, `services/indexer/rust/database/src/client.rs:14`) and exits on any other. The API knows schemas 3-5
   (`services/api/cmd/api/ready.go:18, 22`); on a newer one `/ready` is permanently `not_ready: newer_than_supported`
   (`ready.go:154-161`). Rollback is possible only together with the DB.
3. **Down migrations are not a rollback.** 001 deletes everything, 003 deletes `vars` and the mapping table, 004 does not
   restore `is_spent`, 005 refuses on long addresses (3.3).
4. **A dump is restored only into a new database.** Never restore on top of a live database (`RB/RUNBOOK.md:363,
   407-408`; `RB/PILOT.md:286-288`).
5. **There is no operation log.** `kill -9` between two `mv` (`RB/PILOT.md:214-215`) leaves the system without
   `$QASPA_HOME/bundle`, and `update` and `rollback` load `ops.sh` from exactly there.
6. **The index is bound to the chain, not to the database.** The binding in `vars`: network, start of history, cursor
   (`services/indexer/rust/indexer/src/vars.rs:32-60`). Neither the indexer nor `preflight` looks at the database name or oid.
   The writer lock is an advisory lock inside one database (`client.rs:26, 37-41`). After the services are stopped, this installation
   does not write to the database: the API only reads, Socket.IO is started without `SQL_URI` and `DATABASE_URL` (`RB/pilot.sh:217`). There is
   no data in the database that does not come from the chain; everything is derived from the chain again.
7. **The pilot nodes are not archival, and the rollback window is limited by pruning.**
   - `pq_devnet_params()` is built on `DEVNET_PARAMS` (`consensus/core/src/config/params.rs:776-783`) with
     `BlockrateParams::new::<10>()` (`params.rs:767`). There is no `--archival` in `testnet/pilot` or `RB`.
   - The pruning depth is `max(lower bound, BPS × PRUNING_DURATION)` (`consensus/core/src/config/bps.rs:96-107`),
     `PRUNING_DURATION = 108_000` s (`constants.rs:73`). In total no less than 1 080 000 DAA; `RB/EVIDENCE.md:65`: «about
     1M DAA». At a nominal 10 BPS that is about 30 hours, but the real DAA rate on the pilot has not been measured. Therefore the window
     is counted in DAA, not in hours (4.3).
   - The previous indexer resumes from the cursor at the moment of the stop. If the node has already cut off history behind it, the indexer
     refuses: «the node is pruned past cursor» (`services/indexer/rust/kaspad/src/manager.rs:185`). Line `:171` is
     a different case: the cursor is neither in the node nor in the index.
   - `pilot.sh start` waits for catch-up no longer than `PILOT_CATCHUP_SECONDS` (1800 s, `RB/pilot.sh:210`), and the API is started
     only after it (`RB/pilot.sh:212`).
   - On failure `indexer_failed` leaves the indexer running (`RB/pilot.sh:169`).
8. **The pilot is already on schema 5.** The reviewer performed the 4→5 transition manually on 18 December, the report is in 0.1. So 4→5 here
   is only a test fixture, and the first real use will be a future schema 6.
9. **The pilot database has external readers** (according to the reviewer). The production API and admin read the same database, and the API
   binary in the external stack changed together with the 4→5 transition. There are no such readers in the repository: the testnet controller writes
   metrics into its own database (`testnet/controller/src/config.rs:135`, by default `qaspa_testnet`) and does not read the services
   tables. `CREATE DATABASE … TEMPLATE` and `ALTER DATABASE … RENAME` wait 5 s and refuse while the database has sessions
   (verified locally on PostgreSQL 15.13: «database "…" is being accessed by other users»).
10. **The seal of the installed bundle is not stored anywhere.** `verify_bundle` takes a tar and requires that the destination
    directory not exist (`RB/ops.sh:65-68`). The seal is the SHA-256 of the file `artifact-inputs.sha256`, and the checks after
    unpacking (`RB/ops.sh:110-120`) work on any directory (3.1).
11. **`api migrate` does not take a lock of its own.** It calls the package-level `goose.Up` (`services/api/cmd/api/migrate.go:23`,
    goose v3.26.0, `services/api/go.mod:10`); only the Provider API has goose session locks.
12. **The connection can be configured without parsing the URL ourselves.**
    - pgx v5.7.5 (`services/api/go.mod:9`) reads `PGOPTIONS` and `PGAPPNAME` (pgx module, `pgconn/config.go`).
    - libpq parses the URL itself (`PQconninfoParse`) and marks secret fields: `password` and `sslpassword` have
      `dispchar = "*"`. `sslpassword` has no environment variable.
    - A second `dbname` field after the URL in `PQconnectdbParams` replaces only the database, the rest is taken from the URL.
    - All of this was verified locally via `ctypes` on libpq 15.

### 0.1 Manual 4→5 transition on the pilot (according to the reviewer)

| What | How |
|---|---|
| Services | stopped at about 03:37:41 UTC 18.12: pilot services, production API, Socket.IO |
| Dump | `pg_dump` before the migration |
| Migration | `api migrate` directly on the live database, without a copy. 005 is a single Goose file without `NO TRANSACTION`: four `ALTER COLUMN … TYPE VARCHAR` in one transaction. Version 5 was written to `goose_db_version` at 03:38:53 |
| Intermediate database state | there was none (a single transaction) |
| Incompatibility window | database on schema 5, production API on the schema 4 binary. Closed by the order of actions, not by code: first the pilot services with the new bundle, then replacement of the production API binary, then its start |
| `ALTER` duration | **not measured and not recorded.** Take the figure for the plan only from a measurement on a copy of the pilot data (8.4) |
| Traces | only on the host: `bundle.prev-20261218T033741Z`, dump `qaspa-pre-9523acb2-…`, row 5 in `goose_db_version`. There is no record in the repository |

The reviewer will assemble a receipt from these records as a separate small PR. The plan does not depend on it.

## 1. Comparison of methods (assignment §7.2)

| Method | Rollback | Downtime | Space | Conclusion |
|---|---|---|---|---|
| A. In-place migration, rollback by restoring the dump | `pg_restore` of the full DB | on rollback also a full restore | dump; on rollback also a full DB | rollback is slow and is only tested on a failure |
| B. Copy, migration of the copy, renaming of databases (revision 2) | reverse rename | + `FILE_COPY` | second DB | the forward path requires renames, parsing libpq URLs and closing the writer lock before `RENAME`; the copy without database-level rights becomes the live one |
| **B′. Untouched copy `__prev_<op>`, in-place migration of the original database** | swap of names: live → `__failed_<op>`, `__prev_<op>` → live name | + `FILE_COPY` | second DB | **chosen** (4.1) |
| C. Down migrations | `goose down` | small | — | unsuitable: 001, 003 and 004 lose data |
| D. New database, reindexing (`docs/product/execution/RUST_INDEXER_I0_RECEIPT.md:2400`) | — | full reindexing | new DB from scratch | on non-archival nodes history starts from the current pruning point, not from Genesis; everything earlier is lost for this index. A manual path outside the command |

**Why B′.**
- `DATABASE_URL`, `services.env`, `pg_hba.conf` and external jobs do not change. The forward path does without
  renames and without parsing URLs.
- The live database keeps its oid, owner, `datacl`, `datconnlimit`, `pg_db_role_setting` and `COMMENT`.
- The writer lock is held on the same database that is migrated.
- Renames remain only on the rollback path, when the services are stopped anyway.

**The price of B′.** Properties that are stored in shared catalogs by oid are not copied by `TEMPLATE`. Verified locally
(PostgreSQL 15.13, a non-superuser role with `CREATEDB`):
- the owner of the copy is the creating role;
- `datacl` = NULL, i.e. default rights: `PUBLIC` gets `CONNECT` and `TEMP`, which is broader than on the live database;
- `datconnlimit` = −1;
- `pg_db_role_setting` and `COMMENT` are not copied.

This matters only on rollback: the restore reapplies the properties recorded in S2 (4.6). Until rollback the copy is closed
to connections (S3).

## 2. Space and downtime

**Copy.** `CREATE DATABASE <name>__prev_<op> TEMPLATE <name> STRATEGY = FILE_COPY`. The default strategy in
PostgreSQL 15+, `WAL_LOG`, writes the whole copy through WAL. `FILE_COPY` does with almost no WAL: two checkpoints.

**Where it is checked.** Notation:
- `T` — the PostgreSQL data filesystem;
- `W` — the `pg_wal` filesystem;
- `K` — the `backups` filesystem.

These are paths from the operation configuration (`UPGRADE_PG_DATA_FS`, `UPGRADE_PG_WAL_FS`), because the services role does not see
`data_directory`. PostgreSQL must be on the same host: the address from `DATABASE_URL` is `127.0.0.1`, `localhost` or
a unix socket. Otherwise S0 refuses: space cannot be checked.

**Path cross-check.** After S3 the free space on `T` must have decreased by roughly the size of the copy (±10 %). If not, the path
is specified wrongly: the operation goes to recovery before S4, the live database is not yet touched.

**Terms.**
- `C` = `pg_database_size(live)`: the copy on `T`.
- `R` = the sum of the current sizes of the relations that migrations `N+1..M` declared as recreated (3.4). On `T` the new
  files live alongside the old ones until commit.
- WAL on `W`: `R + max_wal_size + wal_keep_size`.
- `D` on `K`: the size of the last dump, otherwise `pg_database_size × 0,075` (0,9 / 12 from the assignment, not measured).
- If the filesystems coincide, the terms are added up.
- Refusal if `archive_mode = on` or there is an inactive replication slot: WAL will not be released.

**Condition (decision 12.1, item 3).** On each filesystem `free − needed ≥ max(5 GB, 15 % of the volume)`. So
the remainder after success, while `__prev_<op>` has not been deleted, is not below the threshold, and during the operation the space does not drop
below it.
- **S0, before the stop:** `C + R + (R + max_wal_size + wal_keep_size) + D` is needed.
- **Before S3:** the same without `D` (the dump is already written). The space could have been eaten by the nodes: `/` is shared with the nodes and `pg_wal`.
- **Before S4:** `R + (R + max_wal_size + wal_keep_size)`, the copy already exists.

If there is no space, refusal before stopping the services (decision 12.1, item 2).

**Space watchdog.** During S3 and S4 a separate thread reads `statvfs` of filesystems `T` and `W` once a second.
- If free space is below the lower bound (proposal — `max(2 GB, 5 % of the volume)`, 12.2), the watchdog does `pg_cancel_backend`
  for the operation backend (`application_name` of the form `qaspa-upgrade-<op>-…`; the same role, no separate rights needed).
- If after 10 s the backend is alive, the watchdog does `pg_terminate_backend`, and the operation goes to recovery.
- ENOSPC in `pg_wal` stops the whole cluster together with external readers. Therefore the bound is strict.

**WAL for rewrites.** A local measurement (conditions in 4.4): `ALTER COLUMN … TYPE VARCHAR` from 005 on a synthetic
table shaped like `tx_outputs` (5 million rows, heap 1260 MB) wrote 82 MB of WAL. Two partial indexes were rebuilt;
together with the PK the table's indexes weighed 197 MB. The order of magnitude matches the size of the rebuilt indexes, so WAL
is computed from `R`, not only from `max_wal_size`.

**`FILE_COPY` orphans.** Cancelling `CREATE DATABASE` removes what was copied by itself. A `base/<oid>` directory without a row in
`pg_database` remains after a server crash in the middle of a copy. At the pilot volume this is up to 12 GB of hidden leakage.
- After any failure in S3, recovery compares `pg_ls_dir('base')` with `pg_database.oid`.
- This requires `GRANT EXECUTE ON FUNCTION pg_ls_dir(text)` to the services role. The `pg_read_server_files` role is not enough:
  locally, without `EXECUTE`, the call refuses with «permission denied». Granting this right is question 12.2.
- Without the right the check is `unavailable`. Recovery compares `statvfs` on `T` before S3 and after recovery;
  a discrepancy of more than 1 GB is a warning in `RECOVERY.txt` with a command for the `postgres` user.
- Recovery itself does not delete orphans: only the owner touches cluster files.
- The orphan search is designed for the `pg_default` tablespace. If the live database is in another one, S0 refuses.

**The pilot in the assignment's figures (not measured, an example for 005).** `C` = 12, `R` = 1-2, `max_wal_size` = 1 (the value on the pilot
is not recorded), `D` = 0,9. What is needed is 12 + 0,9 + 2 × (1..2) + 1 ≈ 16-18 GB plus a threshold of at least 5 GB, i.e. at least
21-23 GB with about 20 GB free. By these figures `--check` on the pilot **will refuse**. For schema 6, migration 006 will give `R`.
A measurement (8.4) or freeing space is needed before the first real run.

**Downtime** = stop + fingerprint before + copy + migration + fingerprint after + file replacement + offline venv installation +
start and catch-up + `/ready`.
- Stop: in the worst case 15 + 3 × 120 s (`RB/pilot.sh:229-235`), usually seconds.
- Fingerprint: about 2,6 s per GB of heap with a warm cache (local measurement, 4.4). For 12 GB that is on the order of 30-40 s per pass,
  if scaled. A cold cache and the pilot's x86_64 were not measured.
- `FILE_COPY` copy: 25-60 s for 12 GB at 200-500 MB/s (estimate, not measured).
- Migration: the time depends heavily on the environment. For 005: 13,6 s on 977 MB of `tx_outputs` in PostgreSQL 16 (Docker, arm64,
  `RUST_INDEXER_I0_RECEIPT.md:2404-2409`). Locally on PostgreSQL 15 (macOS, `en_US.UTF-8`) — 67 s on 1260 MB of heap.
  Not measured on the pilot (0.1).
- Catch-up: from the S2 cursor to the tip, i.e. only over the downtime. Limit 1800 s (`RB/pilot.sh:210`).
- The dump is hot, taken in S0 and not part of the downtime (`RB/RUNBOOK.md:335-338`).

The maintenance window is 30-60 minutes with a banner in Explorer a day ahead; the pilot is not rebooted (decision 12.1, item 9). The
timestamps S1→S7 are written to the log. If a measurement on a copy of the pilot data (8.4) does not fit into the window, the real run is not
done until decision 12.2.

## 3. Migrations

### 3.1 Rule of the admissible transition (S0)

- **What is installed.**
  - On installation and on `update`, `$QASPA_HOME/bundle.installed` is written: seal, commit and time. The write is made by the installation
    step right after `verify_bundle`; it is part of PR-1 (10) and of PILOT.md.
  - For installations without this record (the pilot now) the operator passes `INSTALLED_SEAL` and `INSTALLED_COMMIT`. Without them
    `--check` refuses.
  - `verify_installed` checks an already unpacked bundle. The `verify_bundle` checks after unpacking
    (`RB/ops.sh:110-120`) are moved into a shared function `verify_tree <directory> <seal> <commit>`, and both call it: seal
    against the record, every file against the list, no extra files, then `release.py verify` in isolated mode.
    We do not write a second implementation of the check.
  - The PR-1 test checks that after a full `start`/`stop` cycle no extra files appeared in `bundle/` (for example,
    `__pycache__`). Otherwise `verify_installed` will refuse on every live installation.
- **Hybrid.** `db_schema.version` of the installed bundle equals the live version. The set of `goose_db_version` rows with
  `is_applied` equals the set of migrations of the installed bundle. Otherwise refusal with a reason.
- **Supported predecessor.** The candidate declares `db_schema.supported_from` in the manifest. By default it is
  M − 1: live schema N, candidate M = N + 1, a transition of one version only. A live N outside `[supported_from, M)` is a refusal.
  - This is exactly «only the explicitly supported predecessor schema» (`docs/product/execution/SERVICES_RELEASE.md:174`).
    There is no N→M chain without a declaration, and no general migration framework either (`SERVICES_RELEASE.md:48`).
  - `supported_from` < M − 1 may be declared only together with a CI fixture of that schema (8.1).
  - `release.py verify` checks the field: `1 ≤ supported_from < version`.
- **Comparison of migrations.** Every migration file with number ≤ N is present in the candidate and is byte-equal to the file of the installed
  bundle.
- **Compatibility.** Profile, Genesis and Chain ID match, as in `update` (`RB/PILOT.md:185-187`). The ranges
  `indexer_writer_*` and `api_reader_*` are checked by `release.py verify` (`RB/release.py:368-371`).

### 3.2 Execution (S4)

- **Migrations are applied by the candidate's binary against the unchanged `DATABASE_URL`:**
  `MIGRATIONS_DIR=…/services/migrations …/services/bin/api migrate`. The URL is not parsed and not changed.
- **Timeouts** are passed through the child's environment: `PGOPTIONS='-c lock_timeout=10s -c statement_timeout=…'` and
  `PGAPPNAME=qaspa-upgrade-<op>-migrate` (pgx reads both, fact 12).
  - If `DATABASE_URL` itself sets `options` or `application_name`, they would override the environment. S0 sees this through
    `PQconninfoParse` and refuses.
  - `statement_timeout` = max(10 min, 5 × the time from the migration measurement at pilot volume) (decision 12.1, item 6). The measurement is taken
    from the migration metadata (3.4).
  - Error 55P03 (`lock_timeout`) or 57014 (`statement_timeout`) leads to recovery (4.6).
  - PR-2 test: a foreign session holds a table lock, the migration must fail with 55P03 after about 10 s. This
    checks that `PGOPTIONS` really reached the session.
- **Writer lock.** At the start of S4 a separate session of the operation takes `pg_try_advisory_lock` with `WRITER_LOCK_ID`
  (`client.rs:26`) on the live database. If someone else holds the lock, it is a foreign indexer, and the operation goes to recovery.
  - The session holds the lock for the whole migration and S5 and closes immediately before S6, when the candidate's indexer
    takes the same lock itself.
  - The contradiction "hold the session and rename the database" (remark 6) no longer exists: there are no renames on the forward path. On the
    rollback path recovery first terminates all sessions of the operation (4.12), and the lock holder protects against old `pilot.sh`
    (4.8).
- **Same-database check.** The watchdog (2) sees the `qaspa-upgrade-<op>-migrate` session in `pg_stat_activity` and checks its
  `datid` against the oid of the live database from S0. A mismatch leads to cancellation and recovery.
- **After goose:** version = M, the set of applied migrations = the candidate's set, then the fingerprint (4.4).
- **A break** in the middle of the transition leaves the live database at N, M or an intermediate version. Recovery returns
  `__prev_<op>` (4.6) in any of these cases.

### 3.3 Existing migrations

| # | Reversibility | Locks and time | For this command |
|---|---|---|---|
| 001 | Down deletes everything | — | live installations are already at 4+ |
| 002 | Down is safe (index) | `CREATE INDEX` without `CONCURRENTLY` | — |
| 003 | Down loses `vars` and the mapping table; `NO TRANSACTION` | — | — |
| 004 | Down loses `is_accepted`; `is_spent` is not restored | `UPDATE` over `stealth_outputs` | — |
| 005 | Down refuses on addresses longer than 128 | one transaction, four `ALTER COLUMN … TYPE`; rebuild of two `tx_outputs` indexes; 13,6 s on synthetics | test fixture 4→5 |

### 3.4 Migration metadata

This is the only manual part for each migration, and it is included in the estimate (10). The migration header declares:
- `rebuilds` — the recreated tables and indexes. Needed to compute the space `R` (2).
- `changes` — tables and columns whose values the migration changes on purpose (4.4).
- `measured` — for a migration that touches large tables: time, space and WAL at pilot volume and the list of locks
  (decision 12.1, item 7).

`release.py` carries these fields into the manifest, and `verify` checks the names against the schema. If a migration that touches large
tables comes without `measured`, `verify` refuses. For 005: `rebuilds` = `idx_tx_outputs_address`,
`idx_tx_outputs_unspent`; `changes` is empty (4.4). An error in the declaration is safe in one direction only:
- under-declared `changes` give a false fingerprint mismatch and a rollback;
- over-declared `changes` weaken the check, so the review of the migration PR looks at them.

## 4. States, invariants and verification

### 4.1 State machine

`pilot.sh upgrade` is shipped **in the candidate** and is run from its verified unpacking `bundle.next`. The log records each step
as "intent", and after the step — `fsync` and "done".

| State | What was done | What is true afterwards |
|---|---|---|
| S0 PREPARE | Without a stop: candidate check (`verify_bundle` into `bundle.next`), `verify_installed`, rule 3.1, rights and service database (4.5), database properties that can be reapplied (4.6), connection (6), space (2), foreign sessions and external readers (4.5), name lengths (4.11), absence of `__prev_*` of a past operation, hot dump (5), offline dependencies (4.9), copy of the tool (4.10). | Services are running. Only `upgrades/<op>/`, `backups/`, `bundle.next`, `explorer.next` are changed. |
| S1 STOPPED | Lock holder (4.8). Stop of the services by its own copy of `stop_service` in the order and with the timeouts of `cmd_stop` (`RB/pilot.sh:229-235`), check by `service_state`. Check "the database has no client sessions" (4.5). | The live database is untouched, the services are stopped, the holder has the lock. |
| S2 FINGERPRINTED | Fingerprint of the live database (4.4); cursor and its DAA; list of tables and columns; database properties: owner, `datacl`, `datconnlimit`, `pg_db_role_setting`, `COMMENT`. | The same. |
| S3 SNAPSHOT | Repeat space check. `CREATE DATABASE <name>__prev_<op> TEMPLATE <name> STRATEGY = FILE_COPY` from the service database, then `ALTER DATABASE … ALLOW_CONNECTIONS false`, `REVOKE CONNECT, TEMP … FROM PUBLIC`, `COMMENT ON DATABASE` with `<op>` and the oid of the live database. The copy's oid goes to the log. Space path cross-check (2). | The untouched copy exists, is marked, and cannot be connected to. |
| S4 MIGRATED | Repeat space check. Writer lock, in-place migration of the live database (3.2), fingerprint after and comparison with S2 (4.4). | The live database is on schema M, the data matches S2 up to the declared `changes`. |
| S5 SWITCHED | File replacement (4.7): bundle, Explorer, venv. Writing the candidate's `bundle.installed`. | `bundle` = candidate; the databases and `services.env` were not renamed. |
| S6 STARTED | The writer lock session is closed. The candidate's `pilot.sh start` with `QASPA_UPGRADE_OP=<op>` (4.8). | The candidate's services are running. |
| S7 VERIFIED → DONE | `/ready` ready, identity = S2, `cursor_daa_score ≥` the DAA of the S2 cursor. The holder is removed, the marker closed. The end of the rollback window is printed (4.3). | `__prev_<op>` is kept until the end of the window (12.1, item 5). |

**Invariant: `__prev_<op>` is not changed after S3.** PostgreSQL itself ensures this. With `ALLOW_CONNECTIONS false` nobody
connects to the database, not even a superuser: locally — «database "…" is not currently accepting connections».
Connections are allowed again only in the same transaction that makes it the live one on rollback (4.6). There are no `pg_hba.conf`
lines with this name.

**Why there is no `--resume`.** The assignment allows "continues or rolls back" (`SERVICES_UPGRADE_PATH_PLAN.md` §5). Before DONE
rollback is cheap: a swap of names and return of the files. Continuing after a failure would require proving that the live database has not changed since
S4. That needs either a third full fingerprint pass or the `pg_stat_user_tables` counters, and PostgreSQL resets those
during crash recovery. So any failure before DONE leads to rollback, and a retry is a new run from S0.

### 4.2 Failures and recovery

Recovery decides **by the facts**, and the log only provides names and oids.
- Databases: which exist, their oid, `COMMENT`, `datallowconn`.
- Files: which directories exist and whose seal `bundle` has.
- Processes: `service_state` of the services, whether the holder is alive.

Entry point that works with any `bundle`: `python3.11 -I $QASPA_HOME/upgrades/<op>/tool/upgrade.py --recover
<op>`. The candidate's `pilot.sh upgrade --recover <op>` is a wrapper around it.

| Where it broke off | What recovery sees | Action | Outcome |
|---|---|---|---|
| S0 (before "S1 started") | services are running, there is no holder | delete `bundle.next`, `explorer.next`; the dump and the log remain | `ABORTED`, nothing stopped |
| S1, S2 | holder, services partly or fully stopped, no `__prev_<op>` | stop the rest and check; the database is untouched | return (below) |
| "S3 started" | `__prev_<op>` may be complete, unfinished or without `COMMENT`; `base/<oid>` orphans are possible | terminate the operation's sessions (4.12); delete `__prev_<op>` per 4.11 (before "S4 started" it is not yet a rollback point); search for orphans (2) | return |
| "S4 started" … "S4 done" | live database at N, M or an intermediate version; `__prev_<op>` untouched and closed | terminate the operation's sessions; database swap (4.6) | return |
| S5 partial | any of the `2^3` file states (4.7) | database swap; reverse file replacement per table 4.7 | return |
| S6, S7 before DONE | the candidate's services may be running | stop them with the copy of `stop_service`; database swap; files back | return |
| after DONE | — | nothing automatically; `--rollback <op>` within the window (4.3) | — |
| inside recovery | steps "intent / done" | repeat from the first step not done; every step is idempotent; the database swap is one transaction | as above |
| host reboot | there is no holder, `boot_id` is different | the very first command of the tool copy raises the holder again, before any actions | as above |

**Return** is the start of the previous bundle (4.6). Outcome: `RESTORED` (previous bundle ready), otherwise `RESTORED_STOPPED` or
`RESTORE_INCOMPLETE`.

### 4.3 Rollback window

Rollback (`--recover` before DONE and `--rollback` after) is possible only while **all** conditions are met. They are checked before
any renames.
1. **The nodes serve history from the S2 cursor.** For each node from the previous bundle's configuration: the DAA of its pruning point ≤
   DAA of the S2 cursor − `speed × catch-up time`. The margin is needed because the pruning point moves while catch-up runs.
   Otherwise the previous indexer gets the refusal `manager.rs:185`.
2. **The previous indexer manages to catch up.** (Tip DAA − S2 cursor DAA) / catch-up speed ≤ `PILOT_CATCHUP_SECONDS`
   (1800 s by default, `RB/pilot.sh:210`). Otherwise `pilot.sh start` of the previous bundle ends with `indexer_failed`.
   - The speed is taken from the candidate's catch-up in S6 (log) or from the indexer log.
   - If the estimate exceeds the limit, rollback prints this and requires an explicit `--catchup-seconds <s>`. The value is passed
     as `PILOT_CATCHUP_SECONDS`.
   - The rollback downtime grows with this time: the API starts only after catch-up (`RB/pilot.sh:212`).
3. **`__prev_<op>` exists**, its oid and `COMMENT` match the log, `datallowconn = false`.
4. **The previous files are in place:** `bundle.prev-<op>` (checked against the from-seal through `verify_tree`), `explorer.prev-<op>`,
   `venv-*.prev-<op>`.
5. **Deadline:** no more than about 24 hours after DONE (decision 12.1, item 5).

The end of the window is the earliest of the deadlines of conditions 1, 2 and 5. It is printed by the DONE output, `pilot.sh status` and RUNBOOK: "rollback
is possible until <DAA and time estimate>; after that only forward".

**What rollback loses.**
- Before DONE — nothing: the database in state S2 becomes the live one, and the previous bundle's services resume from the S2 cursor.
- After DONE, everything the candidate's indexer wrote since S6 is gone. This data stays in `__failed_<op>` for analysis
  until cleanup. The previous indexer derives it from the chain again (conditions 1-2). While catch-up runs, the API and Explorer show
  the S2 state.
- There is no data that does not come from the chain (fact 6), so nothing beyond this is lost.
- External readers must be stopped again and returned to the previous binaries by the operator (4.5). While the database has
  their sessions, rollback refuses.

**Past the window there is only the forward path.**
- The S0 dump is older than the S2 cursor by the duration of S0 (minutes). Within the window it serves as an independent copy (5), past the window it gives the same
  refusal `manager.rs:185`.
- Indexing from Genesis is impossible: the nodes are not archival (fact 7).
- What remains is to fix the candidate and go through `upgrade` again. The new candidate must support M (`supported_from ≤ M`).
- Or method D: a new database indexed from the current pruning point. The history before it is lost for this index
  forever, Explorer shows `incomplete_history`. This is not a rollback but a new index.

**`indexer_failed` and `RESTORED_STOPPED`.** `pilot.sh start` of the previous bundle exits on failure, while the indexer
keeps running (`RB/pilot.sh:169`). So recovery does not trust the `start` exit (4.6).

### 4.4 Fingerprint

- **One algorithm for all tables.** For every table of the `public` schema except `goose_db_version`, the list of
  S2 columns in `attnum` order is taken. `count(*)` and `sum(hashtextextended(ROW(<S2 columns>)::text, 0)::numeric)` are computed:
  one streaming pass per table, parallel aggregate allowed. There are no key ranges, `md5` or one giant string,
  as in `pilot_rehearse.sh:107-119`.
- **Session settings are fixed** so that the row text does not depend on the environment: `DateStyle=ISO`,
  `IntervalStyle=postgres`, `TimeZone=UTC`, `extra_float_digits=3`, `bytea_output=hex`.
- **The comparison after S4** goes over the same S2 column list (by name), before the services start.
  - A disappeared table or column is a mismatch if the migration did not declare them in `changes` (3.4).
  - Columns in `changes` are excluded from the hash, `count(*)` is compared.
  - New tables and columns are recorded but not compared.
  - `goose_db_version` is checked separately, by the set of applied migrations (3.2).
  - A type change without a change of text passes without a declaration. Locally the hash of 5 million rows matched before and after
    `ALTER COLUMN … TYPE VARCHAR` from 005, so `changes` of 005 is empty.
- **What it proves.** The migration did not touch anything extra, and nobody wrote to the database between S2 and S4. The fingerprint does not prove
  the correctness of the migration itself: its tests check that.
- **Measurement (local, synthetic, not the pilot).** PostgreSQL 15.13 (Homebrew), Apple M1 Max, `shared_buffers` 128 MB,
  2 parallel workers, warm cache. A table shaped like `tx_outputs`: 5 million rows, heap 1260 MB. Result: 3,0-3,3 s per
  pass (`count(*)` separately — 0,2 s), i.e. about 2,6 s per GB. For the pilot's 12 GB under the same conditions it would come to about
  30-40 s. Cold cache, x86_64 and real pilot data — NOT RUN (8.4).
- **There are two passes during downtime:** S2 and after S4. There is no third, because there is no `--resume` (4.1).
- If a measurement on a copy of the pilot data does not fit into the window, the way of narrowing is decided separately (12.2). Without such a decision
  the fingerprint is not narrowed.

### 4.5 Rights, sessions and external readers (S0, S1)

- **Rights (decision 12.1, item 4).** The services role has `rolcreatedb`, and it owns the live database. The owner grants the rights on
  the host before implementation starts. Until then `upgrade --check` refuses with a message about which command is missing.
- **Service database.** `CREATE DATABASE`, `ALTER DATABASE … RENAME` and `DROP DATABASE` are executed from the `postgres` database.
  - The connection is the same `DATABASE_URL` with only the database replaced (`PQconnectdbParams`, fact 12).
  - S0 checks that it is the same cluster: the oid of the live database in `pg_database` and `pg_postmaster_start_time()` match in
    both sessions.
  - For this the role needs access to `postgres` in `pg_hba.conf`. This is one more host setting along with `CREATEDB` (12.2).
- **Sessions, S0.** The command lists client sessions of the live database from `pg_stat_activity` the same way as `db_exclusive_sql`
  (`RB/pilot.sh:79-90`). Own sessions are the backends of the processes of this installation:
  - TCP: matched by `client_port` against the sockets of the recorded pids (`ss -tnp` sees the sockets of its own user);
  - unix socket: cannot be matched, such sessions are considered foreign.

  Any foreign session on a real run is a refusal in S0 before the stop, with a list: pid, role, address, `application_name`.
  `--check` prints the same list as a warning: the check is usually run in advance, while readers are still running.
- **Sessions, S1.** After the stop, a repeated check "no client sessions", with the same wait of up to 5 s as in
  `db_exclusive_sql`. If there is a session, the operation goes by return without a database swap (row "S1, S2" in 4.2): the database is
  untouched, the previous bundle is started again.
- **External readers.** The file `$QASPA_HOME/upgrade.readers` is maintained by the operator. For each reader: the name, how it is
  stopped (text for RUNBOOK) and the schema range of the binary that will be started after the upgrade, `[min, max]`
  or `unknown`.
  - S0 refuses if any reader's range does not include M or equals `unknown`.
  - For the pilot (according to the reviewer): production API — if it is the API binary from the bundle, the current one has range `[3, 5]`
    (`ready.go:18, 22`); admin — range unknown, the operator fills it in.
  - The command does not stop or start readers. The order in RUNBOOK: stop readers → `upgrade` → DONE →
    replace the reader binaries → start them. It repeats the manual 4→5 transition (0.1).

### 4.6 Rollback and recovery

**Steps (the same for `--recover` and `--rollback`).**
1. Window check (4.3). Outside the window rollback refuses before any changes and prints the forward path.
2. Stop of all services, including the indexer, with the copy of `stop_service`, checked by `service_state`.
3. Termination of the operation's sessions (4.12), then the check "no sessions" on the live database. `__prev_<op>` cannot be connected to.
4. **Database swap in one transaction from the service database:**
   - `ALTER DATABASE <name> RENAME TO <name>__failed_<op>`;
   - `ALTER DATABASE <name>__prev_<op> RENAME TO <name>`;
   - `ALTER DATABASE <name> ALLOW_CONNECTIONS true`;
   - applying the `datacl` recorded in S2 (`REVOKE ALL … FROM PUBLIC`, then `GRANT` per record; cross-check through
     `aclexplode` ignoring the grantor), `CONNECTION LIMIT`, `ALTER DATABASE … SET` for the database settings and the original
     `COMMENT`.

   Locally on PostgreSQL 15.13 two `RENAME` and `ALLOW_CONNECTIONS true` passed in one transaction. The first PR-3 test
   repeats this on PostgreSQL 16 with all steps. If some step is not allowed in a transaction, it is moved out as a separate
   idempotent step with "intent / done".
5. `ALTER DATABASE <name>__failed_<op> ALLOW_CONNECTIONS false`.
6. Reverse file replacement (4.7).
7. Writing `RETURNED` (database and files returned, start not yet checked), removing the holder, `pilot.sh start` of the previous
   bundle, then check of `/ready` and identity. Only after it is `RESTORED` written.
   - The holder is removed before the start, because the previous `pilot.sh` takes `pilot.lock` itself (`RB/pilot.sh:43-44`) and
     knows of no pass for the operation.
   - This is safe: the database and files are already in the previous consistent state.
   - A break after `RETURNED`: recovery does not raise the holder but checks the services and writes `RESTORED` or goes down
     the `RESTORED_STOPPED` path below.

Step 4 is executed only on fact: if the oid of the live database already equals the oid of `__prev_<op>` from the log, the swap is done, and the step
is skipped.

**Properties that cannot be reapplied.** The database owner can do everything in step 4 except two cases:
`ALTER ROLE … IN DATABASE` for another role and a parameter with `context = 'superuser'`. If the live database has such
settings, S0 refuses with a list.

**`--rollback <op>` after DONE** goes through the same steps from state DONE. There are no manual renames in RUNBOOK.
External readers must be stopped (otherwise step 3 will refuse).

**Terminal state on a failed start.** Recovery does not trust the exit of `pilot.sh start`: `indexer_failed`
leaves the indexer running (`RB/pilot.sh:169`).
1. `pilot.sh stop` of the previous bundle is called.
2. By `service_state` it is checked that all services are stopped.
3. Only after that is `RESTORED_STOPPED` written.

If stopping fails, `RESTORE_INCOMPLETE` is written with a list of the live processes; the marker remains. The state and
instructions are in `upgrades/<op>/RECOVERY.txt` and in `pilot.sh status` (of the candidate, if it is installed).

**`__failed_<op>`** remains for analysis and is deleted only by the cleanup command (4.11).

### 4.7 File replacement (S5)

A fixed order, one object at a time. Before a step the log writes "intent", after the step — `fsync` of the directory and
"done".
1. **Bundle.** `renameat2(RENAME_EXCHANGE)` swaps `bundle` and `bundle.next` (through `ctypes`; there is no `mv --exchange` in
   Ubuntu 24.04). Then `bundle.next` → `bundle.prev-<op>`. S0 checks that the `$QASPA_HOME` filesystem
   supports `RENAME_EXCHANGE`, on two trial directories.
2. **Explorer.** `explorer.next` from S0 is swapped with `explorer` by the same call.
3. **venv.** `venv-socket` and `venv-indexer` → `*.prev-<op>`. New ones are created at the final path and installed offline from
   the S0 wheels.
4. The candidate's `bundle.installed`: temporary file, `fsync`, `rename`.

For each of the `2^3` partial states of steps 1-3 there is a row in the recovery decision table and a test with `kill -9`.

### 4.8 Marker and lock holder

**Marker.** While `upgrades/*/state.json` has an operation not in a terminal state (terminal: `DONE`, `ABORTED`,
`RESTORED`, `RESTORED_STOPPED`):
- the candidate's `pilot.sh` (`start`, `stop`, `reset`, `configure`) and `preflight` refuse and print the command
  `--recover <op>`;
- the hint «older; back up, then run api migrate» (`RB/preflight.py:223`) and the RUNBOOK line (`RB/RUNBOOK.md:436`)
  change: with a marker — `--recover`, without it — `upgrade`.

**Lock holder.** Only the candidate's code understands the marker. After `kill -9` of the tool the flock on fd 9 is released
(`RB/pilot.sh:43-44`). Then an old `pilot.sh start` or `reset` could start the services on the migrated database or
execute `DROP SCHEMA` (`RB/pilot.sh:377`).
- **What it is.** A small process from the tool copy (`python3.11 -I tool/holder.py`), started in its own session
  (`setsid`) and with no inherited fds.
  - It takes `fcntl.flock(LOCK_EX | LOCK_NB)` on `$QASPA_HOME/pilot.lock`. This is the same `flock(2)` as `flock -n 9`
    in all versions of `pilot.sh`.
  - It reports success through a pipe and then waits in `pause()`.
  - Its pid and identity (`boot_id`, start time, as in `service_state`, `RB/ops.sh:176-191`) are written to the log.
- **Starting it is the first step of S1.** If the lock is taken, someone's `pilot.sh` is currently running, and the operation refuses before
  the stop.
- **The death of the tool does not affect the holder:** it is in its own session, outside the child process groups. Any old
  `pilot.sh configure/start/stop/reset` gets «another pilot.sh … is running; nothing changed».
- **Consequence.** While the holder is alive, an old `pilot.sh stop` also refuses. So in S1 and during recovery the services
  are stopped by the command itself with the copy of `stop_service` and `service_state` from the candidate's `ops.sh`.
- **The candidate's `pilot.sh`** with `QASPA_UPGRADE_OP=<op>` and a live holder of this operation (identity check) skips
  its own `flock` and the refusal by marker. Only `start` and `stop` work this way; `reset` and `configure` always refuse
  when there is a marker.
- **Release.** The holder is terminated by DONE, `ABORTED`, step 7 of the return (4.6) or an explicit `--release-lock <op>`. On
  `RESTORE_INCOMPLETE` the holder remains.
- **Residual risk — host reboot.** The holder dies with the host. There is no service autostart in the bundle
  (no unit files); what is configured on the host itself was not checked. RUNBOOK forbids old `pilot.sh` while there is a marker.
  The first command of the tool copy raises the holder again.
  - If before that the operator does run an old `pilot.sh`: before "S4 started" the live database is untouched, and this is an ordinary
    start or an ordinary `reset` with a dump and confirmation.
  - After "S4 started" the old indexer refuses on the schema (fact 2), and `reset` affects only the migrated live database.
    `__prev_<op>` is closed to connections and remains the rollback point.
  - The reboot test (8.2) checks this.

### 4.9 Network only before the stop

Everything that needs the network is done in S0:
- `pip download` of the wheels for both venvs (`--require-hashes` for `venv-socket`);
- `npm ci` in `explorer.next`.

After S0 the network is not needed. This is checked by a test with the network disabled. Recovery never needs the network.

### 4.10 Copy of the tool

`upgrades/<op>/tool/` is filled from the candidate: the tool itself, the holder, `pgconn.py` (6), functions of `ops.sh`
(`service_state`, `stop_service`, `verify_tree`). For each file — `fsync` and a SHA-256 check against
`artifact-inputs.sha256`. The log writes "tool ready" before S1. Recovery does not depend on `venv-indexer` or `bundle`:
only `python3.11 -I`, libpq (`libpq.so.5`, the same as for `psql`), `psql` and the tool files are needed.

### 4.11 Names and protection of `DROP DATABASE`

- **Operation name:** `<op>` = `YYYYmmddTHHMMSSZ-<8 hex random>`, 25 characters. PostgreSQL silently truncates
  identifiers longer than 63 bytes, so S0 refuses if `<name>__failed_<op>` is longer than 63 bytes.
- **Deleting a database** (recovery and `--cleanup <op>`) is allowed only if all of these hold at once:
  - the name is exactly `__prev_<op>` or `__failed_<op>` of this operation;
  - its oid ≠ the oid of the live database from S0 and ≠ the oid of the current live database;
  - `COMMENT ON DATABASE` names this `<op>`. The only exception is `__prev_<op>` before "S4 started": `COMMENT` cannot
    be set in the same command as `CREATE DATABASE`, and the uniqueness of the random `<op>` already excludes a foreign database;
  - for `__prev_<op>` — either the operation is still before "S4 started" (it is not a rollback point), or DONE and the window is closed (4.3), or
    DONE and the operator explicitly confirmed the cleanup before the end of the window (after that rollback is impossible, the command prints this).
- `WITH (FORCE)` is never used. A test substitutes names and oids in the log and expects a refusal.
- **Retention (decision 12.1, item 5).** `__prev_<op>` lives until the end of the window, about 24 hours, no longer. The dump — 30 days.
  `bundle.prev-<op>` and `venv-*.prev-<op>` — until the next upgrade. The operator deletes them with the `--cleanup` command.
  There is no schedule (assignment §4), so `pilot.sh status` and every command of the candidate warn about `__prev_*` older than
  the window, and the next `upgrade` refuses in S0 while the `__prev_*` of a past operation is not deleted.

### 4.12 Orphaned processes and sessions after `kill -9`

- Each child process (`pg_dump`, `psql`, `api migrate`) is started in its own group. Its pid and start time are written
  to the log. fd 9 is closed in the children (`RB/ops.sh:206-207`).
- Each PostgreSQL session of the operation gets `application_name=qaspa-upgrade-<op>-<step>`.
- Recovery:
  1. kills the recorded groups;
  2. waits up to 30 s until no `qaspa-upgrade-<op>-*` sessions remain. Then `pg_terminate_backend` for those left: it is
     the same role, no separate rights needed. A backend whose client was killed may finish an `ALTER`, but a transaction without
     `COMMIT` will roll back;
  3. only then looks into `pg_database` and `base/` (2).

## 5. Dump

- Taken hot in S0: `pg_dump --format=custom` after `pg_tools_match` (`RB/ops.sh:45-57`). The connection is through
  the environment, without a URL in argv (6).
- Name — `backups/qaspa-<instance>-pre-upgrade-<op>.dump`.
- Check: `pg_restore --list` and extraction of `vars` with an identity check. SHA-256 is written to the log (decision 12.1,
  item 8).
- Kept for 30 days (4.11).
- A full trial restore is not done at every upgrade. Once per release it is run per RUNBOOK §7.
- The role of the dump is an independent copy in case the whole cluster is lost together with `__prev_<op>`. Its cursor is older
  than the S2 cursor by the duration of S0. So it helps only within the window (4.3) and only if `backups` is on another volume. On the pilot this
  was not checked.

## 6. Connection, operation record and secrets

- **One connection module — `RB/pgconn.py`.** The tool, `preflight` and `pilot.sh` use it.
  - Parsing is only libpq's `PQconninfoParse` through `ctypes`. There is no URL parsing of our own.
  - The tool's own connection is `PQconnectdbParams` in-process: for the live database — the URL, for the service database — the URL and a second
    `dbname=postgres`.
  - Children (`psql`, `pg_dump`, `pg_restore`) get the connection through environment variables that libpq itself
    maps to the fields (`envvar` in `PQconninfoParse`). There is no connection string in argv.
  - A field without an environment variable — currently `sslpassword` — cannot be passed to a child, so S0 refuses.
  - S0 also refuses when `options` or `application_name` are set in the URL (3.2).
- **The password does not get into argv.** Currently `pilot.sh` passes the full URL in argv (`RB/pilot.sh:191`, and also `pg_dump` and
  `psql` in `reset`, `RB/pilot.sh:371, 378`), and the password is visible in `/proc/*/cmdline`.
  - In PR-1 these calls go through `pgconn.py exec`: it builds the environment and does `exec` of the needed client.
  - The examples in `RB/PILOT.md:192, 268` change the same way.
  - `/proc/<pid>/environ` is read only by the same user and root.
  - `api migrate` takes `DATABASE_URL` from the environment, as now.
- **Redaction is one function in `pgconn.py`.** `preflight.redact` (`RB/preflight.py:45-51`, currently masks userinfo and
  `password=`) is switched to it.
  - The value of every field that libpq marks secret (`dispchar = "*"`: `password`, `sslpassword`) is masked
    wherever it occurs in printed text.
  - The paths `passfile`, `sslkey`, `sslcert` are masked: this is not a secret, but it gives away the layout.
  - The variables `PGPASSWORD`, `PGPASSFILE` and `PGSSLPASSWORD` (pgx) are never printed; the environment is not written to
    the log.
- **`upgrades/<op>/`.**
  - `state.json`: temporary file, `fsync`, `rename`, `fsync` of the directory. Inside:
    - states with timestamps, from/to seal and commits, schemas N and M;
    - oid of the live database and `__prev_<op>`, the recorded database-level properties;
    - path and SHA-256 of the dump, names `*.prev-<op>`;
    - pid and identity of the holder and the children;
    - outcome.
  - `tool/`, `wheels/`, `migrate.log`, `ready.json`, S2 and S4 fingerprints, `RECOVERY.txt`.
  - `services.env` is not copied, the URL with the password is not stored.
- A failure after S1 copies the state into `incident-<stamp>/` (RUNBOOK §12), without the `environ` of processes.

## 7. Boundaries

- Nodes and miners are not touched (`RB/PILOT.md:13-15, 165`).
- The C/N launcher `testnet/pilot/pilot.py` does not change.
- Consensus, network identity and chain format are not affected.
- External readers (production API, admin) are not stopped or updated by the command. It refuses while the database has
  their sessions or their schema range is incompatible (4.5).
- Upgrading the real pilot and a run on a copy of its data — only with a separate permission from the owner.

## 8. Test plan

### 8.1 Environment

- A real PostgreSQL and a **non-superuser** role with `CREATEDB` that owns the database. Currently CI runs as
  the image superuser (`.github/workflows/services-release-bundle.yml:283-288`).
- **The matrix is narrowed.** The full set — PG16 (the pilot's version). On PG15 — the forward path and one `--recover`.
- **The schema 4 fixture is an archival release artifact** (tar, seal and commit), not a rebuild from the parent.
  - The CI artifact `qaspa-release-bundle-<commit>` (`services-release-bundle.yml:147-151`) is uploaded without
    `retention-days`, i.e. with the repository's default retention. This is not an archive.
  - So the tar of the schema 4 bundle that stood on the pilot before the transition is published once as a release asset.
  - The authenticity of any found tar is checked against the seal: the SHA-256 of the file `artifact-inputs.sha256` in
    `bundle.prev-20261218T033741Z` on the host.
  - CI downloads the tar and checks it with `verify_bundle` against the recorded seal and commit.
  - The schema 4 data is obtained by real indexing with this bundle in `pilot-rehearsal`.
  - The commit and the tar itself are to be specified by the owner (12.2).

### 8.2 Failures

- **Fault injection.** `QASPA_UPGRADE_KILL_AT=<log point>` sends `SIGKILL` to the tool or the recorded group at
  that point. It does not bypass the checks.
- **Points.** Every "intent / done" in S0-S7, every partial state of 4.7 and every step of 4.6. Expectation:
  `--recover` → previous bundle and previous database, fingerprint = S2, `/ready` ready or `RESTORED_STOPPED`.
- **Holder.** After `kill -9` of the tool in S4, old `pilot.sh start`, `stop` and `reset` refuse, the database is untouched.
- **`__prev_<op>` is closed.** Connecting to it refuses at any moment between S3 and rollback.
- **Reboot.** A container restart checks the behaviour after loss of processes and a change of `boot_id`, but not `fsync`.
  For `fsync` a VM with a hard reset is needed (8.4, NOT RUN in CI) or a test on `dm-flakey`, if the runner allows it (12.2).
- **`RESTORED_STOPPED`.** The previous indexer does not catch up (`PILOT_CATCHUP_SECONDS=5`) → all processes are stopped,
  state `RESTORED_STOPPED`, the indexer is not alive.
- **Window.** A fixture where the node has cut off history behind the S2 cursor → `--recover` and `--rollback` refuse before the renames.
- **Space.** A watchdog with a bound above the free space → `pg_cancel_backend`, recovery, orphan check. A wrong
  `UPGRADE_PG_DATA_FS` → refusal at the cross-check after S3, the live database is untouched.
- **Timeouts.** A foreign table lock → 55P03 after about 10 s (3.2).
- **Foreign sessions.** An outside `psql` to the database → refusal in S0. An outside `psql` opened after S0 → refusal in S1, the services
  are running again.
- **`DROP`.** Substitution of names and oids → refusal.
- **Secrets.** During all tests `/proc/*/cmdline` of the children is captured: it contains no connection string and no password. The
  logs contain no values of `password`, `sslpassword` and `PGPASSWORD`.
- **Network.** After S0 the network is disabled, the forward path passes.

### 8.3 Oracles

- **`__prev_<op>` = the live database before S4.** In the test, connections to the copy are temporarily allowed, and its fingerprint is compared
  with S2.
- **Success 4→5.** Fingerprint S2 = S4, the indexer resumes from the cursor, `/ready` ready, API and Explorer return the previous blocks
  and addresses.
- **Rollback.** After `--rollback` the live database has the previous `datacl` (ignoring the grantor), `datconnlimit`,
  `pg_db_role_setting` and `COMMENT`; fingerprint = S2; previous bundle ready.
- **S0 refusals without a stop:**
  - not enough space (a small loop partition or a `statvfs` stub in the harness);
  - identity, unsigned candidate, wrong `INSTALLED_SEAL`;
  - N outside `supported_from`, a changed migration ≤ N, a hybrid;
  - no `CREATEDB` or ownership, no access to `postgres`;
  - `archive_mode`, `options` or `sslpassword` in the URL, a too long name;
  - no `RENAME_EXCHANGE`, non-applicable database properties, an incompatible or `unknown` external reader.

### 8.4 Not in CI (NOT RUN until the owner's permission)

- Native x86_64 with a copy of the pilot data (about 12 GB): space, WAL, downtime, migration and fingerprint time with a cold
  cache.
- A hard VM reset to check `fsync`.
- Upgrade of the real pilot.

## 9. Documentation

| Place | Now | Will become |
|---|---|---|
| `RB/PILOT.md:151-155`, §4 | another schema = a new instance | `pilot.sh upgrade` under rule 3.1, otherwise a new instance; method D stated honestly: history from the pruning point |
| `RB/PILOT.md` installation and `update` | the seal is not recorded | recording of `bundle.installed` |
| `RB/PILOT.md` | — | role rights and access to `postgres`, `upgrade.readers`, the order of stopping and starting external readers |
| `RB/PILOT.md:192, 268` | `psql "$DATABASE_URL"` in argv | through `pgconn.py exec` |
| `RB/RUNBOOK.md:436` (§10) | «older: back up, then `migrate`» | with a marker — `--recover`, without it — `upgrade` |
| `RB/RUNBOOK.md` §15 | downgrade is not supported | rollback window (4.3), `--rollback`, past the window forward only; entry point of the tool copy |
| `RB/EVIDENCE.md` | — | the line «services upgrade across a schema change»: CI runs, NOT RUN on pilot data |

## 10. Stages, estimate and split

The estimate is **3000-4500 lines** (together with tests and documents). This is more than the assignment's preliminary estimate
(1200-2500) because of the refusal checks, the `KILL_AT` tests at every point and the archival fixture.

| PR | Content | Lines (estimate) |
|---|---|---|
| PR-1 | `pgconn.py` (libpq: parsing, connection, child environment, redaction); `pilot.sh` and `preflight` on it; `verify_tree`, `bundle.installed`, `verify_installed`; `supported_from` and migration metadata (3.4) in `release.py`. Tests. | 600-900 |
| PR-2 | `upgrade --check` and the whole of S0: rule 3.1, rights and service database, database properties, space, sessions and readers, names, dump, offline dependencies, copy of the tool, log, marker. S0 refusal tests. | 700-1000 |
| PR-3 | S1-S7, holder, watchdog and path cross-check, fingerprint, file replacement, `--recover` per table 4.2, database swap, `RESTORED_STOPPED`, `DROP` protection, orphans. `KILL_AT` tests. | 1000-1500 |
| PR-4 | Archival schema 4 fixture, CI 4→5 and `--recover` in `pilot-rehearsal` under a non-superuser role, reboot, section 9 documents for the forward path. | 400-600 |
| PR-5 | `--rollback <op>` after DONE, the 4.3 window, `--cleanup`, their CI and RUNBOOK §15. | 300-500 |

**Parts.** Part 1 — PR-1…PR-4 (2700-4000 lines): a safe forward path with rollback before DONE. It covers §3 and
§5 of the assignment. Until PR-5, rollback after DONE is not supported, and RUNBOOK says so plainly. Part 2 — PR-5.

**Preconditions before PR-2.** The rights on the host are granted (12.1, item 4). Before PR-3 — a measurement of migration and fingerprint on a copy of the pilot
data, if the owner permits it (8.4). Without the measurement a real run is impossible: `statement_timeout` is taken from it.

## 11. Risks

- **Data damage.** Protection: the untouched `__prev_<op>` closed to connections, database swap in one transaction, protection of
  `DROP`, the lock holder against old `pilot.sh`. Residual risk — host reboot (4.8).
- **One cluster.** `__prev_<op>` lives in the same cluster and on the same volume as the live database. Only the dump protects
  against loss of the cluster, and only within the window (5).
- **Disk.** Protection: `FILE_COPY`, a margin for `R` and WAL, three checks, a watchdog, orphan search. By the assignment's figures the pilot does not
  have enough space up to the threshold (2).
- **The rollback window is narrow.** It is checked before any changes; past the window forward only (4.3).
- **External readers.** Protection: refusal on foreign sessions and an incompatible range. Managing them remains with the operator,
  and information about them is known only according to the reviewer.
- **Scope.** 3000-4500 lines, the split is section 10.

## 12. Decisions and open questions

### 12.1 Decisions taken

Review 7856816848 and clarification 7856839332: the owner entrusted the decisions (C) to the reviewer.

| # | Question | Decision |
|---|---|---|
| 1 | Receipt of the manual 4→5 transition | The reviewer assembles it as a separate small PR from the records on the host. The plan does not depend on it. |
| 2 | Method | Inverted B (B′). If there is no space — refusal before stopping the services. Method D is described honestly: history will start from the pruning point. |
| 3 | Space | The remainder after success ≥ `max(5 GB, 15 % of the volume)`, repeat check before S3 and S4, WAL ≥ recreated indexes + `max_wal_size` (2). |
| 4 | Role rights | `CREATEDB` and ownership of the database; granted by the owner on the host before implementation starts. Until then `upgrade --check` refuses with a clear message. |
| 5 | Retention | `__prev_<op>` — until the end of the rollback window, about 24 h, no longer; dump — 30 days; `bundle.prev` and venv — until the next upgrade. The operator deletes them with a command. |
| 6 | Timeouts | `lock_timeout=10s`, `statement_timeout` = 5 × the measurement at pilot volume, no less than 10 min. |
| 7 | Measurement in the migration PR | Mandatory for every migration that touches large tables (3.4). |
| 8 | Dump check | `--list` and `vars`; a full restore once per release per RUNBOOK §7. |
| 9 | Maintenance window | 30-60 min, banner in Explorer a day ahead; the pilot is not rebooted. |

### 12.2 Open questions (decisions not taken by this revision)

1. **Access to the service database.** The services role needs login to `postgres` per `pg_hba.conf` (4.5). Proposal: the owner
   grants it together with `CREATEDB`.
2. **Orphan check.** Grant the role `EXECUTE` on `pg_ls_dir(text)` (2) or keep the check by `statvfs`.
3. **Lower bound of the space watchdog.** Proposal — `max(2 GB, 5 % of the volume)` (2).
4. **Schema 4 fixture.** Which commit stood on the pilot, whether its tar survived and who publishes the release asset (8.1).
5. **Refusal of `--resume`** (4.1). It needs to be confirmed that a retry after a failure is a rollback and a new run.
6. **Narrowing the fingerprint.** Only if a measurement on a copy of the pilot data does not fit into the window (4.4).
7. **`fsync` check.** A VM with a hard reset outside CI or `dm-flakey` in CI (8.2).
8. **Split.** Accept the parts and PRs of section 10.

## 13. Review history

**Revision 1 → 2.** An independent reviewer of an elevated level, verdict «needs rework», keep method B. 2 critical,
10 major, 11 minor.

| # | Remark | What was changed |
|---|---|---|
| 1 | critical: nothing proves that the "new" URL points at a new database (`?dbname=`) | in rev. 2 — parsing as in libpq and database renaming; from rev. 3 removed by the inversion of B, in rev. 4 libpq itself does the parsing (6) |
| 2 | critical: `DROP DATABASE` without protection | oid, `COMMENT`, name, without `FORCE`, substitution test (4.11) |
| 3 | major: "there is no point of no return" is wrong because of pruning | rollback window (4.3) |
| 4 | major: the space calculation lacks WAL and indexes | `FILE_COPY`, formula, refusal when archiving (2) |
| 5 | major: venv cannot be built alongside; network during downtime | download in S0, build at the final path (4.7, 4.9, 4.10) |
| 6 | major: the switchover is not crash-safe | `fsync`, `RENAME_EXCHANGE`, decision by the facts (4.2, 4.7) |
| 7 | major: orphans after `kill -9` | groups, `application_name`, waiting for and terminating sessions (4.12) |
| 8 | major: starting the previous bundle under the lock is impossible | the holder is removed before the start of the previous bundle (4.6, 4.8) |
| 9 | major: the result check is not computable | fingerprint before and after, before the start (4.4) |
| 10 | major: oracles and stubs; no reboot | real PostgreSQL, non-superuser, `KILL_AT` (8) |
| 11 | major: no downtime estimate; dump during downtime | formula, hot dump (2, 5) |
| 12 | major: no marker | marker and replacement of the hint (4.8) |
| 13-23 | minor | 4.5, 3.2, 3.1, 4.2, 4.10, 8.3, 2, fact 8, 1, 9 |

**Revision 2 → 4.** The owner's review (reviewer, comment 7856816848 on #124): «can be merged after fixes», 3 P1,
8 P2/P3, answers to the questions. Clarification 7856839332 fixed the decisions (12.1). Revision 3 was intermediate; revision 4
brings it to completion and fixes the errors found in it. References were checked against master `05f09c97`.

| # | Remark | Check against the code and tests | How it is closed in revision 4 |
|---|---|---|---|
| 1 | P1: the rollback window is described wrongly; `indexer_failed` leaves the indexer; the reference `manager.rs:171` is the wrong one | confirmed: `params.rs:767, 776-783`, `bps.rs:96-107`, `constants.rs:73`, `EVIDENCE.md:65`; no `--archival` in `testnet/pilot` and `RB`; `pilot.sh:169, 210, 212`; pruning — `manager.rs:185`, `:171` — a different case | fact 7; window in DAA with a margin for the movement of the pruning point, five conditions, what is lost, the forward path and method D past the window (4.3); `RESTORED_STOPPED` only after a verified stop (4.6) |
| 2 | P1: external consumers of the same DB | `db_exclusive_sql` — `pilot.sh:61-90`, sessions — `:79-90`; the 5 s wait and the refusal of `CREATE DATABASE`/`RENAME` verified locally; there are no readers in the repository (`testnet/controller/src/config.rs:135` — its own database) | fact 9 according to the reviewer; refusal in S0 and S1 on foreign sessions; `upgrade.readers` with ranges, `unknown` = refusal; order in RUNBOOK (4.5, 7) |
| 3 | P1: space is checked once | the WAL of the 005 rewrite measured locally (82 MB) | formula with `R` and WAL, threshold 12.1, checks in S0, before S3 and S4, watchdog with `pg_cancel_backend`/`pg_terminate_backend`, path cross-check, `base/<oid>` orphans (2). In rev. 3 it was wrong that `pg_read_server_files` would be enough: verified, `EXECUTE` on `pg_ls_dir` is needed |
| 4 | Rights are lost on `TEMPLATE`; invert B | verified locally: owner, `datacl`, `datconnlimit`, `pg_db_role_setting`, `COMMENT` are not copied | B′: in-place migration, `__prev_<op>` closed with `ALLOW_CONNECTIONS false`; database swap and application of properties in one transaction; S0 refusal for non-applicable properties (1, 4.1, 4.6) |
| 5 | `verify_bundle` does not check an installed bundle, the seal is not stored | confirmed: `ops.sh:65-68`; checks after unpacking — `ops.sh:110-120` | `bundle.installed`, `INSTALLED_SEAL`, a shared `verify_tree` instead of a second implementation, a test for extra files (3.1) |
| 6 | Contradiction: writer lock versus `RENAME` | — | there are no renames on the forward path; the writer lock session is held S4-S5 and closed before S6; on rollback the operation's sessions are terminated (3.2, 4.6) |
| 7 | Only the candidate understands the marker; flock is released after `kill -9` | confirmed: `pilot.sh:43-44`, `DROP SCHEMA` — `pilot.sh:377` | holder with confirmation of acquisition; the command itself stops the services; the holder is removed before the start of the previous bundle; entry point of the tool copy; residual reboot risk (4.8) |
| 8 | The scope is wider than the norm; rollback after DONE is manual | confirmed: `SERVICES_RELEASE.md:48, 174` | `supported_from` (by default M − 1, i.e. only N → N+1), check in `release.py`; `--rollback <op>` (3.1, 4.6) |
| 9 | Fingerprint: two algorithms, a third pass, manual normalization | measured locally: about 2,6 s per GB with a warm cache; the hash does not change from `ALTER … TYPE VARCHAR` | one algorithm, fixed session settings, comparison by S2 columns, `changes` only for intentional changes and in the estimate (3.4); `--resume` removed together with the third pass (4.1, 4.4) |
| 10 | Many tests, the estimate is too low, fixture by rebuild | `services-release-bundle.yml:147-151`: CI artifact without `retention-days` | 3000-4500 lines in five PRs (10); archival tar and seal, check by the seal from the host (8.1) |
| 11 | Secrets: `sslpassword`, `passfile`, `PGPASSWORD`; password in argv | confirmed: `preflight.py:45-51`, `pilot.sh:191, 371, 378`; libpq fields and `dispchar` verified locally | `pgconn.py` on libpq: environment instead of argv, refusal for `sslpassword`, one redaction function; the `pilot.sh` fix is part of PR-1 (6, 8.2) |
| — | Manual 4→5 transition | there is no record in the repository | 0.1 according to the reviewer; receipt as a separate PR (12.1, item 1) |
| — | Answers to the questions | — | 12.1 |

**Fixes to revision 3 found during the check.**
- The stop is 15 + 3 × 120 s, not 4 × 120 s.
- An old `pilot.sh stop` refuses under the holder, so the command itself stops the services.
- Timeouts are passed through `PGOPTIONS`, not through editing the URL.
- Lines `preflight.py:219-224` instead of `220-225`.

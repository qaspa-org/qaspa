# Receipt: manual upgrade of the pilot from DB schema 4 to schema 5 (18 December 2026)

A record of a manual operation actually performed on the pilot `workers-fsn1-01`. This is not a procedure and not a commitment: a safe upgrade with a schema change is planned separately (`SERVICES_UPGRADE_PATH_PLAN.md`, technical plan in PR #124). The facts below were taken from the host (file timestamps, `goose_db_version`, unit start time), not reconstructed from memory. What was not measured is marked explicitly.

## What changed

- Pilot Services: bundle `9523acb2` (commit #98: Rust indexer, schema 5, seal `48faea13a9c02708fbab4e969c4983549483ecf14777a42f77343a9a717a8789`). The previous bundle was kept as `bundle.prev-20261218T033741Z`.
- Migration `005_unbounded_addresses` (4 x `ALTER COLUMN ... TYPE VARCHAR`), a single Goose file without `NO TRANSACTION`, hence a single transaction.
- The API binary of the production stack was replaced with the binary from the bundle (`releases/bundle-9523acb2/api/api`), because the previous one knew only schema 4.

## Order and time (UTC, 18 December)

| Time | Event | Source |
|---|---|---|
| ~03:37:41 | operation started, services stopped | suffix `bundle.prev-20261218T033741Z` |
| 03:38:31 | `pg_dump` finished (893 590 089 bytes), schema 4 | dump file timestamp |
| 03:38:52 | new `env.sh` written (backup `env.sh.bak-...`) | file timestamp |
| 03:38:53 | migration 005 applied (`goose_db_version`, version 5) | database table |
| 03:39:53 | production API started with the binary from the bundle | `ActiveEnterTimestamp` of the unit |

The pilot services were started between 03:38:53 and 03:39:53 (the exact time was not saved: the unit was restarted later during the `kill -9` check, and the current `ActiveEnterTimestamp` 05:06:23 is not the time of the upgrade).

## Was there an intermediate state

- **The database itself:** no. The migration is a single transaction, schema 4 or 5, with no half-state.
- **Incompatibility window:** between applying the migration (03:38:53) and starting the production API with the new binary (03:39:53) the old API, which knows only schema 4, was not running: the production API, Socket.IO and the pilot services were stopped. The window was closed by the order of the operator's actions, not by protection in code: starting the old API earlier would have produced `not_ready` (unknown schema) rather than data corruption, but this too was not guaranteed by the safeguards of the procedure.
- **`ALTER` duration:** not measured. Inference from timestamps: `env.sh` was written at 03:38:52 and the migration was committed at 03:38:53, so the migration took on the order of seconds, not minutes, on the pilot data. This is an estimate from file timestamps, not a measurement. For the upgrade plan the time must be measured on a copy of the data, not taken from here. For comparison: 13,6 s on 5 million outputs on another test bench (indexer receipt).

## Rollback and what was kept

- Rollback point: dump `backups/qaspa-pre-9523acb2-20261218T033741Z.dump` (schema 4). Rolling schema 5 -> 4 back by migration was not intended (the down migration narrows the columns and refuses if an address longer than 128 characters is stored).
- Rollback from the dump is limited by the pruning depth of the nodes: the dump's cursor falls behind the nodes over time (see the comments on #124).
- Also kept: `bundle.prev-20261218T033741Z`, `env.sh.bak-20261218T033741Z`, backup of the production API unit `.bak-20261218`.

## Check after the operation

The pilot and production `/ready` became `ready`; a payment over the network was accepted and is visible in Explorer on the pilot port and on the public domain; `kill -9` of the indexer and `systemctl restart` with no writer lock-out. Details and txid are in the run summary, `services/release-bundle/RUNBOOK_PASS.md`.

## What remained unrecorded

- The exact duration of the Services downtime and of `ALTER`.
- The start time of the pilot services immediately after the migration.

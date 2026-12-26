# Plan (draft): safe upgrade of services with a DB schema change

**Status:** draft assignment, not an accepted implementation plan. Start implementation only after a technical plan (section 7) that has passed independent review. The operation touches data, so review is mandatory and at an elevated level.

## 1. Why

Today a "compatible update" (`PILOT.md`, the `update` step in `RUNBOOK.md`) refuses to run if the candidate has a different `db_schema.version`: a schema change counts as a new instance. This is safe, but in practice upgrading the pilot from schema 4 to 5 (migration `005_unbounded_addresses`) had to be done by hand: stop services, `pg_dump`, verify the bundle, replace the bundle, migrate, start, check `/ready`, replace the API binary, because the old one knew only schema 4. A manual operation on data, without one-command rollback, is the riskiest part of operations. A verifiable upgrade command with a clear rollback is needed.

## 2. What already exists (check against current master)

- Compatible update in `RUNBOOK.md`/`PILOT.md`: check of the profile, Genesis, Chain ID and schema match between the bundle, the candidate and the live DB; only services are stopped (nodes and miners are not touched); `require_bundle_unused`; refusal with the message "nothing stopped".
- `verify_bundle` and seal (`QASPA_EXPECT_SEAL`, `QASPA_EXPECT_COMMIT`) for checking the candidate.
- `pilot.sh reset` (explicit reset of the service DB with a dump), `pilot.sh status`, `ops.sh` (stop/start services, waits).
- Goose migrations in `services/api/db/migrations`; `api migrate`; known duration of migration 005 (13.6 s on 5 million outputs, per the indexer receipt).

## 3. Goal

A command that upgrades the installed bundle to a candidate **with a different DB schema** (within one profile, Genesis and Chain ID), which:

1. Checks the candidate (seal, commit, profile, identity) and the compatibility of the migration path before stopping anything; on refusal nothing is stopped.
2. Stops only the services, takes a DB dump with a check that it is readable, and only then migrates.
3. Applies the migrations, starts the services, waits for `/ready` and for the cursor to match the sink.
4. On any failure after the stop, returns the system to its previous state (previous bundle, previous DB from the dump) or halts with clear instructions, never leaving the system half-upgraded without an explicit marker.
5. Keeps a record of the operation (what, when, from where, to where, dump, result) for investigation.

## 4. Out of scope

- Upgrading node and miner binaries (stays with C/N).
- Zero-downtime migrations, hot upgrade, upgrading multiple instances.
- Changes to consensus, network identity or the chain data format.
- Automatic scheduled upgrades.
- Downgrade support, unless the technical plan proves it safe (refusal by default).

## 5. Acceptance (preliminary)

- Automated test on a real PostgreSQL: schema 4 with data → candidate with schema 5 → success, data preserved, the indexer continues from the cursor, `/ready` is ready, Explorer and API see the previous data.
- Failure tests at every step: dump unavailable, migration error, indexer did not come up, did not become ready: the expected result (rollback or halt with instructions) and DB integrity are verified.
- `kill -9` and reboot in the middle of the operation: a rerun continues or rolls back without manual actions in the DB (as for `kill -9` of the node in the past runbook pass).
- Not enough space for the dump: refusal before stopping services.
- Refusal on identity mismatch, unsigned candidate, tar substitution.
- A run on native x86_64 and on a copy of the real pilot data (on the order of 12 GB, dump about 0,9 GB), with measured downtime.
- Documentation and evidence updated; `RUNBOOK.md` describes the new path honestly, including limitations.

## 6. Risks (main)

- **Data loss or corruption** from an error in rollback or migration. Rollback must be verified by a test, not merely be "logical".
- Insufficient disk space (on the pilot `/` is almost full: on the order of 20 GB free).
- Goose migrations may be irreversible. Need to check whether down migrations exist and whether they are safe. Do not assume.
- The old API version does not know the new schema (the 4→5 case): the order of replacing binaries and starting matters.
- Downtime on large DBs and behaviour under load.
- Scope growth: a "universal migration manager" is not needed.
- Preliminary estimate: **~1200-2500 lines**, complexity 6/10; the technical plan gives the exact estimate.

## 7. Before implementation: mandatory technical plan

Before the first code commit, the implementer writes an **extended technical plan** (in this same PR) and gets an elevated-level independent review of it (data). The plan must answer at least the following:

1. **State and invariant model:** a diagram of the operation steps (check, stop, dump, migration, start, readiness), what counts as the point of no return, what must be true at each point. What happens on interruption at each point.
2. **Rollback:** the method (restore from dump, transactional migrations, a second DB instance) with an assessment of reliability, time and disk space. Which method is chosen and why; what remains if rollback is impossible.
3. **Migrations:** for each existing Goose migration — reversibility, locks, time on real volume; what to do with irreversible ones.
4. **Version compatibility:** which "old bundle → new bundle" pairs are supported; how the schema is checked; behaviour of the old API/indexer on the new schema (as in the 4→5 case).
5. **Dump:** format, readability check (for example `pg_restore --list` and a trial restore), storage location, rotation, free space check before starting.
6. **Idempotency and locking:** protection against two simultaneous upgrades, rerun after a failure, relation to `require_bundle_unused` and to the indexer writer lock.
7. **Operation record** and its relation to existing logs/incident preservation; what is stored, what is not stored (secrets).
8. **Test plan:** schema 4 and 5 fixtures, failure injection at each step, what goes into CI (`services-release-bundle`), what runs on native x86_64, how downtime is measured on a copy of the pilot data.
9. **Boundaries with C/N and the owner:** what requires agreeing a maintenance window and decisions on retention and rollback policy. Open questions as a list, without deciding them independently.
10. **Split into stages and PRs:** for example (a) check and dump without changes, (b) migration with rollback, (c) integration into the runbook and evidence. Line estimate per stage.
11. **Documentation impact:** `RUNBOOK.md`, `PILOT.md` (§4 "new instance"), `EVIDENCE.md`.

**Order:** technical plan → independent review of the plan (the `critic` agent at an elevated level, or a human) → fixes → only then code. Upgrading the real pilot and any shared data is done only with the owner's separate permission, not as part of this PR.

## 8. Related documents

`services/release-bundle/PILOT.md`, `services/release-bundle/RUNBOOK.md`, `services/release-bundle/EVIDENCE.md`, `services/api/db/migrations`, `docs/product/execution/SERVICES_RELEASE.md`, `STATUS.md`.

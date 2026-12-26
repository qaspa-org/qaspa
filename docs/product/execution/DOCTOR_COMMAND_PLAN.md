# Plan (draft): unified diagnostics for "what is wrong with my node and services"

**Status:** draft task description, not an accepted implementation plan. Start implementation only after the technical plan (section 7) has passed independent review.

## 1. Why

Today, to understand why the node or the services do not work, an operator assembles the picture from different places: `qaspa-operator status` (node and Bridge), `pilot.sh status` and `ops.sh` (services, `/ready`, indexer cursor against sink), unit logs, and manual checks of disk, time and ports. A new person does not know where to look, and support spends time on the same questions. One command is needed with a clear result: what is fine, what is not, and what to do next.

## 2. What already exists (check against current master, do not duplicate)

- `qaspa-operator` (`operator/helper`): one-shot status without opening the wallet and without a prompt, with a single JSON contract `qaspa.operator.result.v1`; observation of units, disk, chain and log (`observe.rs`). An unavailable value is reported as `unavailable` with a reason, not as zero.
- `pilot.sh status`: processes, nodes, `/ready`, coverage, cursor against sink, Socket.IO, Explorer; exit code 0 only if everything works.
- Cockpit page `operator/cockpit/qaspa` as a consumer of the same result.

The task is to connect this into one clear path, not to create a second observer, a second result format or a daemon.

## 3. Goal

One command (the technical plan decides its name and place) that:

1. Checks state by role (node, node + Bridge, services): sync and chain identity, ports, clock, free space, bundle version against the expected one, indexer lag, `/ready`, Bridge and miners (if present).
2. For each check gives one of the statuses `ok`, `warn`, `fail`, `unavailable` with a short reason and a **next action** in plain language.
3. Prints human-readable output and the same result as machine-readable JSON; Cockpit shows the same result.
4. Only reads: changes no unit, configuration or DB, does not open the wallet, does not ask for a password.

## 4. Out of scope

- Auto-repair ("fix with one button"), restarts, migrations.
- A permanent daemon, metrics database, alerts, external monitoring (a separate task, based on #73).
- Changes to consensus, network identity, bootstrap or network parameters.
- Support for Windows and macOS hosts.

## 5. Acceptance (preliminary, refined in the technical plan)

- Each check has a test: normal case, failure, `unavailable` (resource not accessible), and none of them turns the unknown into "ok".
- Fixtures for typical breakages: node not synced, foreign chain (wrong-chain), disk almost full, indexer lagging, `kill -9` of the node, stopped Bridge. For each, the expected status and next-action text.
- The exit code distinguishes "all good", "there are warnings", "there is a failure".
- The output contains no secrets, passwords or contents of `services.env`.
- Execution time is bounded by a deadline; a hung source does not hang the command.
- A run on a clean VM following the published instructions (by a person who did not write the code): the messages are understandable without reading the sources.

## 6. Risks

- Duplicating the three existing status sources and divergence of their answers: the contract needs one owner.
- False "ok" when data is unavailable (the most dangerous defect for diagnostics).
- Secrets leaking into output or logs.
- Scope growth: diagnostics easily turns into monitoring.
- The size estimates below are preliminary: **~1000-2000 lines**, complexity 5/10; the technical plan gives the precise estimate.

## 7. Before implementation: a mandatory technical plan

Before the first commit with code, the implementer writes an **extended technical plan** (in this same PR, as a separate document or as an extension of this one) and gets an independent review of it. The plan must answer at least the following:

1. **Inventory:** which checks already exist and where (`observe.rs`, `pilot.sh status`, `ops.sh`, Cockpit), what overlaps among them, what is missing. A table "check → source → role → what it does on `unavailable`".
2. **Contract owner:** do we extend `qaspa.operator.result.v1` or introduce a new schema, and why. How the service part (shell/Python/Go) is embedded into the Rust helper or the other way round, without a second observer.
3. **Check catalogue** with statuses, thresholds (disk, clock drift, indexer lag) and their justification. Do not invent thresholds: take them from existing constants and documents or put them to the owner for a decision.
4. **The "next action" text** for each failure and where it is stored (one place, no copies in Cockpit and CLI).
5. **Security model:** what permissions are needed, what must not be read, how the absence of secrets in the output is guaranteed, behaviour without root.
6. **Test plan:** fixtures, what runs in CI (`operator-fit`, `services-release-bundle`), what runs only on native x86_64, how it is verified that no check gives a false "ok".
7. **Split into stages and PRs:** by role (node, Bridge, services), each stage acceptable separately. Line estimates per stage.
8. **Compatibility:** what changes for Cockpit and `RUNBOOK.md`; whether documentation and evidence need updating.
9. **Open questions for the owner** as a separate list, with no unilateral decisions on network identity, thresholds or policy.

**Order:** technical plan → independent review of the plan (the `critic` agent or a person) → edits → only then code. If the review finds discrepancies with this document, the document is corrected, not the code "as we go".

## 8. Related documents

`OPERATOR_ONBOARDING_GOAL.md`, `operator/README.md`, `operator/RUNBOOK.md`, `services/release-bundle/RUNBOOK.md`, `services/release-bundle/PILOT.md`, `STATUS.md`.

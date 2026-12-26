# Technical plan: unified diagnostics for the node and services (`doctor`)

**Status:** technical plan for the task `DOCTOR_COMMAND_PLAN.md` (section 7), revision 4 after the owner review and
the clarification with decisions in #123 (section 11). There is no code. All questions in section 10 are closed: the decisions the review marked "C"
the owner asked the reviewer to make, and they were made in the clarification to the review. Implementation starts after this
revision has been looked over. The `file:line` references are given against master `05f09c97` (also the current `origin/master`) and were re-checked for this
revision; references that could not be confirmed have been removed.

## 0. Corrections to the task

The inventory found discrepancies with section 2 of the task. The plan follows the actual code.

| Task | Code |
|---|---|
| `status` returns `qaspa.operator.result.v1` | `status` returns a separate schema, `qaspa.operator.status.v1` (`operator/helper/src/main.rs:1199`). `result.v1` is the envelope of the other commands: `op`, `act`, `config set`, `install`, `update`, `bridge setup` (`main.rs:541-548`). Cockpit accepts only `status.v1` (`operator/cockpit/qaspa/qaspa.js:516-519`). |
| Three status sources | There are more. Besides those named: the C/N launcher `testnet/pilot/pilot.py status --json` (the only one that reads the `/stats` of the software miners, `pilot.py:489-498`), the API `/ready` (`services/api/cmd/api/ready.go:141-276`), Socket.IO `/ready` (`services/socket/main.py:35-50`) and `preflight.py` with checks 1-10 (`services/release-bundle/preflight.py:153-250`). |
| `pilot.sh status` covers the services | Only in the pilot layout: without `pilot.env` and three nodes the command refuses (`services/release-bundle/pilot.sh:21-25`). In the single-node layout `RUNBOOK.md` has only a `check` step. |
| The sources give a verdict | None of them has a verdict except `pilot.sh status` (0 = OK, 1 = DEGRADED). `qaspa-operator status` always exits with 0 if the config was read (`main.rs:1286`). There is no `warn` level and no "next action" field anywhere. |
| Read-only | On any subcommand, including `status`, `pilot.sh` runs `mkdir -p "$RUN" "$LOGS" "$BACKUPS"` in the common prologue (`pilot.sh:34`). This is fixed in `pilot.sh` itself (2.7). |

## 1. Inventory

Roles: N — node under systemd (operator layout, `operator/`), B — N + Bridge, S — services (services bundle: pilot or
single-node RUNBOOK). On the pilot host the nodes are started by the C/N launcher as ordinary processes, not systemd units
(`pilot.sh:2-5`). So the N/B and S roles live in different artifacts and, as a rule, in different layouts.

| Check | Source today | Role | If there is no data | What is missing |
|---|---|---|---|---|
| Node unit | `status.service`, `systemctl show` (`observe.rs:63-126`) | N | `{status:unavailable, reason}` | a verdict; `systemctl` without a timeout (`observe.rs:64-66`) |
| Chain identity | `status.chain.identity` (`observe.rs:196-238`); `/ready` `chain`, `node_chain` (`ready.go:174-196`); `preflight` 3 | N, S | `chain.state=unavailable` | a verdict |
| Sync | `chain.state` synced/syncing from the node's `is_synced` flag (`observe.rs:197-201`) | N | `unavailable` | a verdict (no time threshold for `syncing` is introduced, 10.4) |
| Peers | `chain.peers` (`observe.rs:214-221`) | N | `unavailable` | a minimum |
| Node ports | not in status; whether they are taken is checked by install (`install.rs:786`) and `bridge setup` (`bridge.rs:415`) | N | — | `listening_ports()` returns an empty list on a read error (`install.rs:760-773`, `unwrap_or_default` at `:763`); fixed in the function itself (2.4) |
| Stratum Bridge | `bridge.stratum.listening` (`bridge.rs:539-543`) on the same `listening_ports()` | B | `null` | the socket owner |
| Clock | nowhere; `chain.dag.past_median_time_ms` is returned but not compared with anything (`observe.rs:210`) | N, S | — | **no source** |
| Space (appdir) | `status.disk`, `statvfs` (`observe.rs:130-154`) | N | `unavailable` | a verdict; the threshold for node operation is set by decision 10.5 (the 2 GiB in install is an installation precondition, `install.rs:39, 790`) |
| Space (`QASPA_HOME`, `backups`, `logs`) | none | S | — | **no source** |
| Node/Bridge version against the recorded one | `install.running.matches_record` (`install.rs:750-758`), `bridge.binary.state` (`bridge.rs:326-364`) | N, B | `unavailable` without root (`install.rs:735`) | — |
| Services version against the installed one | none; there are `$B/release-manifest.json`, `source.txt` (compared during bundle verification, `services/release-bundle/release.py:347`) and `/proc/<pid>/exe` | S | — | **no check** |
| Version against the "expected" one | none; `/health` returns a hardcoded `1.0.0` (`services/api/cmd/api/main.go:210`) | all | — | **no source of "expected"**; not checked (10.8) |
| Indexer lag | `/ready.freshness` with `READY_MAX_DAA_LAG`=600 (`ready.go:198-209`, `services/api/internal/platform/config/config.go:96`); blocks cursor→sink in `pilot.sh status`, for information only (`pilot.sh:294-300`) | S | `freshness: unknown` | the number is not in `/ready` |
| Pilot nodes | `pilot.sh status`: an unreachable node gives DEGRADED (`pilot.sh:271-279`) | S (pilot) | DEGRADED | identity and sync |
| API `/ready` | `pilot.sh status` (`:280-293`) | S | no response = DEGRADED | — |
| Service processes | `service_state` (`ops.sh:176-191`) | S | `unverified` | — |
| Processes from the bundle | `bundle_processes` (`ops.sh:262-277`), only a warning in `status` (`pilot.sh:251-254`) | S | — | — |
| Socket.IO, Explorer | `pilot.sh status` (`:301-310`) | S | DEGRADED | — |
| Bridge | `status.bridge` (`bridge.rs:517-554`) | B | `stats` unavailable when the unit is stopped | a verdict |
| Miners through the Bridge | the `/api/stats` DTO as is (`bridge.rs:487-514`); `activeWorkers` includes the internal CPU miner (`bridge/src/prom.rs:1442`) | B | — | rules |
| Software miners | only `testnet/pilot/pilot.py status --json` (C/N, `pilot.py:489-498, 513`) | pilot | — | rules |
| Restarts | `service.restarts` = `NRestarts` (`observe.rs:122`) | N | — | a rule |

## 2. Architecture

### 2.1 Two implementations, one contract

- **N and B:** the `qaspa-operator doctor` subcommand in the Rust helper (node-bin).
- **S:** `doctor` in the services bundle: `services/release-bundle/doctor.py` and the `pilot.sh doctor` entry point. `RUNBOOK.md` gets
  a step of the same name for the single-node layout. It runs as the owner of `QASPA_HOME`, without `operator.json`.
- **Common contract** `qaspa.doctor.v1`: JSON Schema `docs/product/contracts/doctor.v1.schema.json` and common fixtures
  `docs/product/contracts/doctor.v1/`. Both implementations check their output against the schema in tests.
- **The contract owner is Artem (`artemrootman`), the only writer** of the schema and fixtures. They are also the executor of the operator
  task (`operator/helper`, the author of this plan) and the owner of S (`services/release-bundle`), that is, they write both implementations.
  The `docs/product/contracts/` directory is new; the path is fixed here and is not refined by the implementation. The other participants
  propose schema changes to the owner rather than editing the files in parallel (`OPERATOR_ONBOARDING_GOAL.md:62`). A new
  incompatible shape = `doctor.v2`, not an edit of v1.

**Why not a single command.** The services part cannot be run from the helper:
- services are not a helper role (`main.rs:172-177`), and their host has no `operator.json`;
- the pilot nodes do not run under systemd;
- Cockpit calls the helper with `superuser:"try"` (`qaspa.js:66, 523`), so root would then execute `pilot.sh`, `ops.sh`,
  `pilot.env` and `services.env` from another user's directory. That is local privilege escalation.

Two commands with one schema give each layout its own path to `ok` (2.6) and do not couple the node-bin and services bundle releases.

**Why not extend `status.v1`.** Cockpit polls it every 5 s (`qaspa.js:6`) and checks the shape strictly.
The verdict is needed on request, not on every poll. The shape of `status.v1` does not change; the only change is that its collector
is now time-bounded (2.4).

**Why not `result.v1`.** It is the envelope of an operation with its exit codes (`main.rs:531-539`). Diagnostics is not an operation.

### 2.2 Result shape

```json
{ "schema": "qaspa.doctor.v1", "tool": "qaspa-operator 0.x | services-bundle <commit>",
  "observed_at": "...", "deadline_ms": 15000, "elapsed_ms": 0,
  "verdict": "ok | warn | fail | incomplete",
  "checks": [ { "id": "node.identity",
                "status": "ok | info | warn | fail | unavailable | not_applicable",
                "cause": "null | permission | deadline | error",
                "reason": "briefly, what was seen", "next_action": "what to do, or null for ok/info/not_applicable",
                "doc": "operator/RUNBOOK.md §6" } ],
  "observation": { "...": "report of the common collector: for the helper, the same as for status (2.4); for the bundle, the services JSON report (2.7)" } }
```

- `observation` is exactly the report that `status` (helper) or `pilot.sh status` (bundle) prints, not a separate
  collection. It goes through redaction before output (section 5).
- `cause` is filled in only for `unavailable`. `not_applicable` has a mandatory `reason` instead of `cause`.
- `doc` points to a section of a document that is installed on the host together with the artifact
  (`/usr/local/share/qaspa/RUNBOOK.md`, `$B/services/release-bundle/RUNBOOK.md`), not to a path in the repository.

### 2.3 Verdict and exit codes

- `fail` if there is at least one `fail`;
- otherwise `incomplete` if there is an `unavailable` (any `cause`);
- otherwise `warn` if there is a `warn`;
- otherwise `ok`. `info` and `not_applicable` do not affect the verdict.

`unavailable` never turns into `ok` and is not mixed with `warn` (acceptance §5 item 3).

**When `not_applicable` is allowed.** Only on a positive fact that the check does not apply to this layout, and
never because of missing data:
- `bridge.*` — Bridge is not installed (`ownership` = `not_set_up`, `bridge.rs:519-523`);
- `host.clock` — the host is determined to be a container (the host owns the clock): `systemd-detect-virt --container` reports
  a container, and if the image has no `systemd-detect-virt`, there is a `/.dockerenv` or `/run/.containerenv` marker. The
  check behaves the same way in container CI jobs. No container indication and no `timedatectl` is `unavailable`;
- `services.db_disk` — always: by construction `doctor` does not see the DB space (10.15);
- `services.miners` — there is no `testnet/pilot/pilot.py` on the host (single-node layout);
- `node.sync` — on `identity_mismatch`.

0 external Bridge workers is `info`, not `not_applicable` (10.7): Bridge is installed, and the fact "there are no workers" is itself
shown to the operator.

Each `not_applicable` rule is listed in the catalog with the fact it rests on. A property test (section 6) checks that
loss of data never gives `not_applicable`.

| Code | Meaning |
|---|---|
| 0 | ok |
| 1 | internal error of `doctor` itself (panic, exception outside a check) |
| 2 | invalid config or arguments (as with the other helper commands and with clap) |
| 10 | warn |
| 11 | fail |
| 12 | incomplete |

Codes 3-6 in the helper are taken by operations (`main.rs:531-539`) and are not used for `doctor`.

**Permissions.** Without root, helper checks that need root get `unavailable` with `cause: permission`: `node.binary`,
`bridge.binary`, the socket owner in `node.other_ports` and `bridge.stratum`. The verdict is then `incomplete` (12). `sudo` is not
required: `sudo qaspa-operator doctor` is the documented path to a full answer (10.12).

### 2.4 Helper collector and deadline

**One collector for `status` and `doctor`.** Currently `status()` (`main.rs:1189-1220`) assembles the report through
`observe::service_view`, `install::status_view`, `install::running_view`, `observe::chain_view`, `observe::disk_view`,
`view_store` and `bridge::status_view`, and no call is time-bounded (`systemctl` — `observe.rs:64-66`).
Plan:
- `observe::collect(config, deadline) -> Observation`, where each source is a `Result<Value, SourceError>`, and
  `SourceError { cause: Deadline | Permission | Error, reason }`. Sources run in parallel (separate threads for
  child processes and file reads, `tokio::time::timeout` for RPC).
- `status()` calls `collect` with the default deadline and reduces `Err` to the existing `observe::unavailable` shape.
  The byte shape of `status.v1` does not change; there is one behavior change — a hung `systemctl` now gives `unavailable`
  instead of hanging the Cockpit poll. Test: `status.v1` snapshots on fixtures before and after match.
- `doctor` calls the same `collect` and judges by the `Result`, not by the reduced shape, so `cause` is not lost.
- Child processes (`systemctl`, `timedatectl`, `systemd-detect-virt`) are started in their own process group. On
  timeout the whole group is killed (`kill(-pgid)`).
- When the overall deadline expires, the result is printed and the process exits immediately (`std::process::exit`), without waiting
  for stuck threads (for example, in a D-state read).

**`unit_properties` with a timeout and `.ok()` at the callers.** `observe::unit_properties` gets a deadline and the common
`SourceError`. It is also called by `install::inspect_host` (`install.rs:183`), `bridge::ownership` (`bridge.rs:274`),
`install` (`install.rs:277`) and `worker_unit_alive` (`main.rs:474-477`). The first two call `.ok()` and thereby turn any
`systemctl` error into "unit not loaded". This is an existing defect: the check for a foreign unit fails open on an error, and with
a timeout — on a hang too. A separate issue fixes it (draft in appendix A) **before** D0: both places must
refuse rather than treat the unit as absent. The plan does not add a copy of the function for `doctor`.

**`listening_ports` itself is fixed.** It returns `Result<Vec<u16>, io::Error>` instead of an empty list
(`install.rs:760-773`). Callers: the install port check (`install.rs:786`) and `bridge setup` (`bridge.rs:415`)
refuse with the reason "the port table cannot be read"; `bridge.stratum` in status gives `null`, as it does now without
`listen` (`bridge.rs:540-543`). It goes into the same PR as the issue from appendix A. This is the only reader of ports:
`doctor` (`node.other_ports`, `bridge.stratum`) uses the same one; there will be no second reader.

### 2.5 Configuration

- `operator.json` **does not change**. `Config` is read with `deny_unknown_fields` (`main.rs:305`), and the node's `ExecCondition`
  runs the helper's `activation-check` from node-bin (`operator/systemd/qaspa-node.service:21`). A new field would make
  the config unreadable for the previous release's helper, and the node would not start on rollback.
- Compatibility test: the set of `Config` fields (a snapshot of the serde field list) and the sample `operator/config/operator.json` have not
  changed, and the sample is read by the current `Config`. There are no tags of past node-bin releases (artifacts are identified by commit),
  so building the "previous release helper" is not needed: an unchanged `Config` gives the same guarantee.
- The services `doctor` gets everything it needs from the common report (2.7): the topology from `ops.sh:8-15` and, for the pilot, `pilot.env`.

### 2.6 How each layout gets `ok`

| Layout | Command | Roles | Without root |
|---|---|---|---|
| Operator: node under systemd | `qaspa-operator doctor` | N | `incomplete` (12) while the binary and socket owners are unchecked; `sudo` gives a full answer |
| Operator: node + Bridge | `qaspa-operator doctor` | N, B | same |
| Services pilot | `pilot.sh doctor` | S + pilot nodes (RPC only: identity and sync) | full answer: root not needed |
| Single-node RUNBOOK | `doctor` step in `RUNBOOK.md` | S + node at `NODE_RPC` (RPC only) | full answer |

The systemd unit checks (`node.unit`, `node.restarts`) are done only by the helper and only in the operator layout. The services
`doctor` does not judge pilot nodes by unit. `services.db_disk` is `not_applicable` in both services layouts, so
`ok` is reachable.

### 2.7 Services report: one observer

The services `doctor` does not write a second observer. Currently the state of the services is collected by `cmd_status`: processes through
`service_state` (`ops.sh:176-191`), foreign processes through `bundle_processes` (`ops.sh:262-277`), the rest —
a Python heredoc (`pilot.sh:256-311`). Plan:
- **`services/release-bundle/services_report.py`** — the heredoc moves here and prints a JSON report: nodes
  (`dag_at`), `/ready` with `coverage`, cursor against sink, Socket.IO, Explorer. Response bodies do not go into the report, only
  codes and parsed fields.
- **`ops.sh services_report`** — a function that collects processes through the existing `service_state` and
  `bundle_processes` and passes them to `services_report.py` together with the node addresses. `ops.sh` writes nothing on `source`
  (only assignments and function definitions, `ops.sh:3-21`), so it can be sourced as the owner.
  Node list: pilot — from `pilot.env`, single-node layout — `NODE_RPC`.
- **`pilot.sh status`** prints the same text as now, from the JSON report, and keeps the last line
  `STATUS=OK|DEGRADED` and codes 0/1. Test: on the same fixtures the `status` text before and after the move matches.
- **`doctor.py`** gets the report through `ops.sh services_report` and produces the verdict. It has no queries of nodes, API or processes
  of its own; in addition it reads only `statvfs` of directories and `timedatectl`.
- **`mkdir` leaves the prologue.** `mkdir -p "$RUN" "$LOGS" "$BACKUPS"` (`pilot.sh:34`) moves into `cmd_configure`
  (writes a copy of `services.env` into `$BACKUPS`, `:117`), `cmd_start` (pid files and logs) and `cmd_reset` (dump into
  `$BACKUPS`, `:370`). `status`, `logs`, `stop` and `doctor` create nothing; `status` does not fail when `$RUN` is
  absent (currently `cd "$RUN"` at `:241`).
- The pilot's software miners are taken from `testnet/pilot/pilot.py status --json` (C/N), if it is present on the host; there is no second
  `/stats` query (10.7).

## 3. Check catalog

Thresholds are taken from existing constants or from accepted decisions (section 10, references of the form "10.N"). Each check declares the
observation fields it depends on — the test in section 6 needs this.

### 3.1 Node (helper)

| id | ok | info / warn | fail | unavailable | not_applicable | Threshold and source |
|---|---|---|---|---|---|---|
| `node.unit` | `running` | warn: `starting`, `stopping` | `stopped`, `fault`, `not_installed`, `unknown` | systemctl unavailable or did not fit the budget | — | `observe.rs:75-88` |
| `node.restarts` | `NRestarts = 0` | info: `NRestarts > 0` "since the unit started" | — | no value | — | `warn` is not introduced: the counter is not reset until a manual unit restart, a warn would hang as noise (10.3) |
| `node.identity` | `match` | warn: `unavailable` within the start window (unit `starting` or `active_since` younger than 120 s) | `identity_mismatch`; `unavailable` outside the start window | RPC did not respond, unit confirmed as `stopped` (`node.unit` gives the reason) | — | 120 s window (10.4); profile from the config, `observe.rs:48-56` |
| `node.sync` | `synced` | warn: `syncing` | — | `unavailable` | on `identity_mismatch` | no time threshold for `syncing` (10.4) |
| `node.peers` | `connected ≥ 1` | warn: `< 1` | — | `unavailable` | — | 1, to be refined after Testnet (10.14) |
| `node.rpc_port` | 16610 confirmed by a successful RPC with matching identity | — | — | RPC did not respond | — | `NODE_PORTS`, `install.rs:38` |
| `node.other_ports` | under root: 16611 and 17610 in LISTEN on sockets of the node process (inode → `/proc/<MainPID>/fd`) | — | port not listening while `running` | the table cannot be read; without root — `cause: permission` | — | `listening_ports()` after the fix (2.4) |
| `node.disk` | ≥ 4 GiB | warn: < 4 GiB | < 2 GiB | `statvfs` failed | — | fail 2 GiB, warn = 2 × fail = 4 GiB (10.5). The fail value coincides with `MIN_DATA_BYTES` (`install.rs:39`), but this is a decision about node operation, not a reference to the install precondition |
| `node.binary` | `matches_record` | — | the binary does not match the record | `cause: permission` without root | — | `install.rs:750-758` |
| `node.install` | `stage = final`, no update | warn: `install.update` in progress | `update.stage` = `restoring` or `failed`; `install.stage ≠ final` | the record cannot be read | — | `install.rs:144-155, 326`; `operator/README.md:227-236` |
| `node.operation` | last operation `final` | warn: `pending` | `uncertain` | the record cannot be read | — | `main.rs:351-379, 1192` |
| `host.clock` | `NTPSynchronized=yes` | warn: `no` | — | `timedatectl` unavailable outside a container | container (`systemd-detect-virt --container`) | only `NTPSynchronized`, there is no drift number; a drift threshold will appear only when C/N derives it from consensus parameters (10.6) |

### 3.2 Bridge (helper)

| id | ok | info / warn | fail | unavailable | not_applicable | Threshold and source |
|---|---|---|---|---|---|---|
| `bridge.ownership` | `owned` | — | `foreign` | unit read error | `not_set_up`: the whole B role (`bridge.rs:519-523`) | — |
| `bridge.unit` | `running` | warn: `starting` | `fault`, `stopped` | — | — | `bridge.rs:517-554` |
| `bridge.binary` | `current` | warn: `restart_required`, `next_start_unverified` | `unverified` | `cause: permission` without root | — | `bridge.rs:326-364` |
| `bridge.stratum` | under root: the Bridge process is listening | — | not listening while the node is synced | the table cannot be read; without root — `cause: permission` | — | before the node is synced this is not an error (`bridge.rs:550-551`) |
| `bridge.workers` | external workers ≥ 1 (`workers.len()`, without `internalCpu`, `bridge/src/prom.rs:1440-1442`) | info: 0 | — | `stats` unavailable | — | 10.7 |

### 3.3 Services (bundle)

All checks except `services.disk` and `host.clock` judge by the report from 2.7.

| id | ok | info / warn | fail | unavailable | not_applicable | Threshold and source |
|---|---|---|---|---|---|---|
| `services.processes` | all four `running` | — | `stopped`, `unverified` | pid files cannot be read | — | `service_state`, `ops.sh:176-191` |
| `services.bundle` | each service process is started from `$B`; the bundle's `source.txt` = the `release-manifest.json` commit (as in `release.py:347`) | — | a process from another directory or with another commit | `/proc` cannot be read | — | only "what is installed is running"; there is no "expected" version until the decision on a published manifest (10.8) |
| `services.bundle_resident` | no foreign processes from the bundle | warn: there are some | — | `$B` cannot be resolved | — | `bundle_processes`, `ops.sh:262-277` |
| `services.nodes` | each configured node answers over RPC, identity matches the bundle, `is_synced` | warn: `syncing` | unreachable; foreign identity | — | — | pilot: three nodes from `pilot.env`; RUNBOOK: `NODE_RPC` |
| `services.ready` | `/ready` ready | — | `not_ready`: the specific `checks.*` goes into the reason | no response | — | `ready.go:141-276` |
| `services.chain` | `chain`, `node_chain` ok | — | `wrong_chain`; `unconfigured` with the action "configure" | `unknown`, `unverified` | — | `ready.go:174-196` |
| `services.lag` | `freshness: ok` | — | `stale` (> `READY_MAX_DAA_LAG`); `node_behind_index` with the action "check the node" | `unknown` | — | 600 DAA by default |
| `services.schema` | `ok` | — | `outdated`, `newer_than_supported` | DB unavailable | — | `ready.go:154-161` |
| `services.socket` | handshake and `/ready` 200 | — | otherwise | no response | — | `pilot.sh:301-307` |
| `services.explorer` | `GET /` 200 | — | otherwise | no response | — | `pilot.sh:308-310` |
| `services.disk` | free ≥ 5 % of the volume and ≥ 1 GiB | warn: < 5 % of the volume or < 1 GiB | — (fail is not introduced until there is data) | `statvfs` failed | — | `QASPA_HOME`, `backups`, `logs`; 10.5 |
| `services.db_disk` | — | — | — | — | always: `doctor` does not see the DB space, does not read `services.env` | DB space — as a separate task in `/ready` (10.15) |
| `services.miners` | (pilot) each software miner `running` with `accepted_submissions` | info: miner not started | — | `pilot.py status --json` did not respond | there is no `pilot.py` on the host | `testnet/pilot/pilot.py:489-498`; no second `/stats` query (10.7) |
| `host.clock` | as in 3.1 | | | | | |

**Invariant with `pilot.sh status`.** The services verdict of `doctor` cannot be better than the `pilot.sh status` exit code: on
`STATUS=DEGRADED` the verdict is not `ok`. Both judge by one report (2.7); a test checks this on the same fixtures.

**Logs.** `doctor` does not print log lines (section 5). For logs, `next_action` refers to
`qaspa-operator journal` or `pilot.sh logs`.

## 4. "Next action" texts

- **One place per artifact.** For the helper — `operator/helper/src/doctor/catalog.rs`, for the bundle —
  `services/release-bundle/doctor_catalog.json`. For each `id` and status they store the `reason` template, the
  `next_action` text, the document section and, for `not_applicable`, the fact it rests on. The checks of the two artifacts do not overlap
  (except `host.clock`), so the same advice is not stored twice. The `host.clock` texts are taken from the common fixtures
  of the contract and compared by a test.
- **Cockpit** (D3) shows `next_action` from the JSON and adds no texts of its own for `doctor` checks.
- **Existing page texts** (`recoveryText`, `runningBinaryText`, `qaspa.js:366-467`) are not moved by this plan:
  moving them is a separate task after D3 (10.9). The `doctor` texts for the same situations (`node.install`, `bridge.binary`)
  refer to the same RUNBOOK section rather than retelling it.
- **Language** — English, as for the other messages of the helper and the page.
- **A test** checks that every `warn`, `fail` and `unavailable` of every `id` has a non-empty `next_action` and a section
  that exists in the installed document.

## 5. Security model

- **Permissions.** The helper does not need root; under root it only sees more (2.3). `doctor.py` runs as the owner of
  `QASPA_HOME` and refuses to run as root: `geteuid() == 0` → refusal with a reason (code 2). This way root never
  executes another user's files.
- **Read-only.** Neither implementation creates or changes anything. The helper opens `<state_dir>/lock` the same way
  as `status`, with a shared lock `flock(LOCK_SH)` and without creating the file (`main.rs:465-473`). The services path
  (`ops.sh services_report`, `pilot.sh status`, `pilot.sh doctor`) writes nothing after `mkdir` is moved (2.7). Test:
  a snapshot of the `QASPA_HOME` and `state_dir` trees (paths, sizes, mtime) before and after `doctor` and `pilot.sh status` matches,
  including for the helper under root.
- **What is never read:** the wallet, the contents of logs. `doctor.py` itself does not read `services.env`. The services report
  inherits `load_services_env` from `cmd_status` (`pilot.sh:255`, environment for `indexer_py`); values from it do not
  go into the report. Whether the report needs `load_services_env` at all is checked during the move; if not, the call is removed.
- **Redaction.** One function per artifact. In the bundle the existing `preflight.redact` (`preflight.py:45-51`) is extended:
  currently it replaces the password in userinfo and `?password=`/`&password=`; the whole `userinfo` (the user name
  too), `sslpassword=` and `passfile=` are added. `doctor.py`, `services_report.py` and `preflight.py` use it; there is no second
  function. In the helper — one function in `doctor`, with the same set of rules and common test vectors from the contract
  fixtures. Child process stderr is not forwarded to the output. HTTP response bodies, pieces of which `pilot.sh status` currently
  prints (`body[:120]`, `body[:160]`, `pilot.sh:287, 307`), are not included in the report: the code and parsed
  fields remain. Python tracebacks do not reach the output. Bridge payout addresses remain in `observation`, as in `status`
  (`operator/README.md:279`): they are public and already shown by the page.
- **Deadline in Python.** `concurrent.futures.ThreadPoolExecutor` waits for its threads on exit, so on the overall deadline
  `doctor.py` prints the result, flushes stdout and exits via `os._exit(code)`. Child processes
  (`ops.sh services_report`, `timedatectl`) are started with `start_new_session=True` and killed as a group.
- **Secrets test.** A wrong marker password and a marker user name are put into `DATABASE_URL`, and sources
  are forced to fail (unreachable DB, exception in RPC, API response with a marker in the body). No markers appear in the JSON,
  the text output, or the stderr of `doctor` and `pilot.sh status`.

## 6. Test plan

**Judge unit tests** (helper — `cargo nextest` in `ci.yaml` on every PR; bundle — `services-python.yml`):
- fixture table: for each `id`, cases for all its statuses from the catalog;
- **property "unknown is not `ok`":** for each `ok` fixture, each declared dependency field is in turn replaced
  with a missing one, `null` or `unavailable`. No check may remain `ok` and none may become
  `not_applicable` or `info`; the verdict may not become `ok`. For the bundle the enumeration includes the fields of the services report;
- `not_applicable` is issued only with the supporting fact from the catalog (a test for each rule from 2.3);
- a check whose dependency list is empty fails the catalog completeness test;
- verdict and exit codes for mixes of statuses, including code 1 on an exception outside a check;
- the output of both implementations is valid against `doctor.v1.schema.json`;
- completeness of the catalog and document sections (section 4).

**Collector and existing commands:**
- `status.v1` snapshots on fixtures before and after the switch to `observe::collect` match;
- the `pilot.sh status` text on fixtures before and after the heredoc move matches, including `STATUS=` and codes;
- `listening_ports` with an unreadable table: install and `bridge setup` refuse with a reason, `status` gives `null`;
- `Config`: a snapshot of the field list and reading of the sample `operator/config/operator.json` (2.5).

**Deadline:** stubs of `systemctl`, `timedatectl` and HTTP that sleep; a gRPC server that accepts TCP and stays silent;
a Bridge that returns a response byte by byte; a child process with a descendant. Total time ≤ deadline + 1 s, no descendants left,
`doctor.py` exits even if a thread is stuck.

**Failure scenarios from the task.** For each: a fixture, the expected `id`s, status and `next_action` key from the catalog. The text
is compared by key so that a wording edit does not require a test edit.

| Scenario | Expected (`id`: status → action key) | Where |
|---|---|---|
| Node not synced | `node.sync`: warn → `wait_for_sync`; `services.nodes`: warn → `wait_for_sync` | unit (fixture); fit |
| Foreign chain | `node.identity`: fail → `wrong_chain_check_profile`; `services.nodes`: fail → same | fit: `contract_checks.sh` already brings up a simnet node (`operator/fit/contract_checks.sh:186-208`); unit for the bundle |
| Disk almost full | `node.disk`: fail → `free_disk_appdir`; `services.disk`: warn → `free_disk_services` | unit; fit via a small loop partition under appdir |
| Indexer lags | `services.lag`: fail → `indexer_behind` | `services/release-bundle/pilot_rehearse.sh`: `READY_MAX_DAA_LAG` is lowered in the fixture (API environment variable), the indexer is stopped, more than the threshold is mined |
| `kill -9` of the node (systemd) | before restart: `node.unit` warn/fail → `wait_restart`; after restart: `node.restarts` info | fit with deterministic points: `kill -9`, check before `RestartSec=5` expires (`qaspa-node.service:27-28`), then after `active` |
| `kill -9` of a pilot node | `services.nodes`: fail → `pilot_node_down` | `services/release-bundle/pilot_rehearse.sh`: check between `kill-all` and restart; a stop point is added to the script for this (`pilot_rehearse.sh:208-215`) |
| Stopped Bridge | `bridge.unit`: fail → `start_bridge` | fit `bridge_checks.sh` |
| No root for the helper | `node.binary`: unavailable (permission), verdict `incomplete`, code 12 | unit; fit without sudo |
| Container without `timedatectl` | `host.clock`: not_applicable, verdict not `incomplete` | unit (both `systemd-detect-virt` and the file marker) |
| Host without `timedatectl` and without a container indication | `host.clock`: unavailable (error), verdict `incomplete` | unit |
| 0 external Bridge workers | `bridge.workers`: info, verdict unchanged | unit |
| Secrets | no markers | unit + `pilot_rehearse.sh` |

**CI:**
- `operator-fit.yml` currently runs only manually and on push to `feat/operator-onboarding` (`operator-fit.yml:8-24`)
  and does not protect PRs. Decided: also run it on PRs with the filter `paths: operator/**` (10.10); the workflow edit is part of D0.
- `services/release-bundle/pilot_rehearse.sh` does not check `STATUS=OK` (`pilot_rehearse.sh:62-69`). `pilot.sh doctor` calls are added at
  points with a known state: after start — `ok`; node killed — `fail`; after restart — `ok`.
- **Native x86_64 only:** fit (systemd, Cockpit, a real VM) and the services bundle. The judge unit tests do not depend
  on the platform. Arm64 runs do not count as qualification (`OPERATOR_ONBOARDING_GOAL.md:168`).

**Manual acceptance (task §5 item 6):**
- A person who did not write the code installs a node on a clean Ubuntu 24.04 x86_64 VM following `operator/RUNBOOK.md`.
- They run `qaspa-operator doctor` without sudo and with sudo, then reproduce the scenarios "stopped node", "disk almost
  full" and "stopped Bridge".
- Separately, on the services host they run `pilot.sh doctor` or the `doctor` step from the RUNBOOK.
- PASS: for each scenario the person names the cause and the action from the output alone, without opening the source code.
- Evidence is recorded in `operator/fit/DOCTOR_ACCEPTANCE.md`. Until an executor is assigned — NOT RUN.

## 7. Stages and PRs

| Stage | Contents | Lines (estimate) |
|---|---|---|
| D0a | Fix from appendix A: `.ok()` in `install.rs:183` and `bridge.rs:274` refuse on a `systemctl` error; `listening_ports` → `Result`, callers refuse. A separate PR under its own issue. | 100-180 |
| D0 | The `doctor.v1` contract (schema, fixtures, owner). Helper: `observe::collect` with a deadline for `status` and `doctor`, `status.v1` snapshots; `doctor` for role N: judge, catalog, exit codes, text on a TTY and JSON for non-TTY or with `--json`, killing process groups, `not_applicable` by facts; `Config` test; `operator-fit.yml` on PRs by `paths: operator/**`. | 750-1000 |
| D1 | Role B: `bridge.*`, scenarios in fit. | 200-300 |
| D2 | Bundle: `services_report.py` and `ops.sh services_report`, `pilot.sh status` on top of the report with a text invariance test, moving `mkdir`, extending `preflight.redact`, `doctor.py` and the catalog, `pilot.sh doctor`, RUNBOOK step, invariant, checks in `pilot_rehearse.sh`. | 650-800 |
| D3 | Cockpit: a "Diagnose" button, output of node checks and `next_action` from JSON. RUNBOOK, README, PILOT.md, STATUS.md. | 200-300 |

**Total for `doctor` (D0-D3): ~1800-2400 lines**, complexity 6/10. This matches the review's estimate for the plan with edits 1 and
3 and is above the preliminary estimate in the task (1000-2000). Why exactly this:
- edits 1 and 3 remove the second implementations: the helper has no separate "time-bounded" variants of sources (one
  `observe::collect`), the bundle has no Python copy of `service_state`, `bundle_processes` and the heredoc (one `services_report`).
  Without them the plan would have grown to 2500-3500 lines;
- in exchange, moving `status()` to the common collector with `status.v1` snapshots (D0) and moving the heredoc with a test that the
  `pilot.sh status` text is unchanged (D2) are added. The move mostly rearranges existing lines, so in D2 it
  costs less than a new observer;
- D0a (100-180 lines) is not included here: it is a fix of existing defects under its own issue (appendix A), which
  the review asked to file separately. It goes before D0 and is accepted on its own. With D0a the total is 1900-2580.

Each stage is accepted separately. D0a and D0 are useful even without the others.

## 8. Compatibility and documentation

- The `status.v1` shape, its fields and exit code 0 do not change; the collector gets a deadline (2.4), which is checked by snapshots.
- After D0a, `install` and `bridge setup` refuse where they previously wrongly treated a unit or ports as free. This is
  a fix, not a regression; it is noted in `operator/README.md`.
- `operator.json` does not change (2.5).
- `pilot.sh status`: the text, the last line `STATUS=OK|DEGRADED` and exit codes 0/1/2 are preserved (`PILOT.md:75-76`).
  The only change is that it no longer creates directories.
- Documents: `operator/README.md` (command table, `doctor` exit codes), `operator/RUNBOOK.md` §6 (the diagnostics table
  starts with `doctor`), `services/release-bundle/RUNBOOK.md` (`doctor` step), `PILOT.md` (`pilot.sh doctor`),
  `docs/product/STATUS.md` (currently mentions neither the helper nor diagnostics). Evidence: a fit report with verdicts per scenario
  and `DOCTOR_ACCEPTANCE.md`.

## 9. Risks

- **False `ok`.** Covered by pure judges, a property test (including "loss of data does not give `not_applicable`") and the
  invariant with `pilot.sh status` on one report.
- **Divergence of the two implementations.** A common schema with one owner, common fixtures and non-overlapping catalogs.
- **Divergence of `doctor` and `status`.** One collector in the helper and one report in the bundle.
- **Privilege escalation and writes.** The services `doctor` refuses to run as root; `mkdir` is removed from the prologue; a tree
  snapshot test.
- **Change in behavior of install and `bridge setup`** (D0a): refusal on a `systemctl` or port table error. A separate PR,
  a separate review.
- **Growth into monitoring.** No daemon, history, alerts or state writes.
- **Thresholds made up by the executor.** None are introduced: all thresholds are taken from constants or from accepted decisions (section 10);
  where there is no data (time in `syncing`, clock drift, fail for `services.disk`), there is no threshold.

## 10. Decisions

All 15 questions are closed. Source: the answers in the review of revision 2 and the clarification to them in #123. The questions the review marked
"C" the owner asked the reviewer to decide; those decisions have been made and are no longer considered open here. Separately, only
the thresholds for which there is no data remain (they are not introduced, see items 4 and 6).

1. Split into two implementations — confirmed, with a common services report (2.7).
2. Codes 0 / 10 / 11 / 12 and 2 — confirmed; 1 is an internal error of `doctor`.
3. `NRestarts > 0` — at most `info`, `warn` is not introduced: the counter is reset only by a unit restart. In the review answers
   this item is written as "after 4.5 `info` is better", in the clarification — "threshold 4.5 (old versions etc.): `info`". There is no section
   or check numbered 4.5 either in the task or in revisions 1-3 of the plan, so the plan applies the decision to question 3
   (the only one with a `warn`/`info` choice). There are no other "old version → warn" checks in the catalog: the version
   is compared only with the installed one (item 8), and a divergence from it is `fail` or, for Bridge before restart, `warn`
   `restart_required` with the action "restart".
4. Start window 120 s. No time threshold for `syncing` is introduced while there is no data.
5. appdir: fail 2 GiB, warn = 2 × fail = 4 GiB. `QASPA_HOME`, `backups`, `logs`: warn when < 5 % of the volume or
   < 1 GiB is left, no fail is introduced.
6. Clock: only `NTPSynchronized` is checked. There is no drift number; a threshold will appear only when C/N derives it from
   consensus parameters.
7. 0 external Bridge workers — `info`. Software miners — through the existing `pilot.py status --json`
   (`pilot.py:489-498`), no second `/stats` query.
8. Only "what is installed is running". An "expected" version is not added until the decision on a published manifest.
9. Moving the Cockpit texts — a separate task after D3.
10. `operator-fit.yml` also runs on PRs with the filter `paths: operator/**` (D0).
11. Single-node layout — closed, supported (2.6).
12. Without root — `incomplete`, `sudo` is not required.
13. Overall deadline 15 s, internal HTTP timeouts 10 s (as in `pilot.sh:264`).
14. Minimum peers 1, to be refined after Testnet.
15. `services.db_disk` — `not_applicable`, `services.env` is not read; DB space — as a separate task in `/ready`.

## 11. Review history

**Revision 1 → 2.** Independent reviewer, verdict "needs rework": 3 critical, 8 major, 9 minor.

| # | Finding | What was changed |
|---|---|---|
| 1 | critical: a `services` section in `operator.json` breaks node start by the old release's helper | `operator.json` does not change, a compatibility test was added (2.5) |
| 2 | critical: root executes files of the services user, `pilot.sh` writes on `status` | services `doctor` in the bundle, refuses under root; tree snapshot test (2.1, 5) |
| 3 | critical: roles do not match layouts | two implementations, a layout table (2.6), single-node RUNBOOK supported |
| 4 | major: verdict better than `pilot.sh status` | `services.nodes` and an invariant with a test (3.3) |
| 5 | major: contract between artifacts without a version | common `doctor.v1` schema and fixtures (2.1) |
| 6 | major: deadline not implementable | parallel sources, budgets, group killing, exit without waiting for threads (2.4) |
| 7 | major: a timeout in the common `unit_properties` changes `install` and `bridge` | in revision 2 — separate functions; replaced in revision 3 (see below, item 1) |
| 8 | major: without root always `warn` | verdict `incomplete` and code 12, `cause: permission` (2.3) |
| 9 | major: ports without an owner and an empty list on error | in revision 2 — a new reader; in revision 3 `listening_ports` is fixed (see below, item 5) |
| 10 | major: scenarios without `next_action`, wrong expectation for `kill -9` | action keys in the table; points before and after restart (6) |
| 11 | major: services version is not checked | `services.bundle` (3.3) |
| 12-20 | minor: uncovered states, asymmetry of `unavailable`, made-up thresholds, `activeWorkers` with the CPU miner, DB space, references, secrets test, output, expensive fixture, manual acceptance | catalog rows 3.1-3.3, identity rule, questions 10.12-10.15, `workers.len()`, `services.db_disk`, full paths and `flock(LOCK_SH)`, secrets test, TTY/`--json`, lowered `READY_MAX_DAA_LAG`, concrete manual acceptance |

**Revision 2 → 3.** Owner review (777genius, #123), verdict "can be merged after edits". Every reference of the review
was checked against master `05f09c97`.

| # | Finding | Check against code | What was changed |
|---|---|---|---|
| 1 | P1: one collector with a deadline instead of two; `.ok()` in install/bridge — a separate issue | confirmed: `status()` `main.rs:1189-1220`, `systemctl` without a timeout `observe.rs:64-66`, `.ok()` `install.rs:183`, `bridge.rs:274` | `observe::collect` with `Result` for `status` and `doctor` (2.4); issue draft — appendix A, fix — D0a before D0 |
| 2 | P1: the services doctor cannot give `ok` because of `services.db_disk`; the same for `host.clock` in a container | confirmed | status `not_applicable` only on a supporting fact (2.3); `services.db_disk` and `host.clock` in a container (3.1, 3.3) |
| 3 | P1: a second services observer; remove `mkdir` in `pilot.sh` itself; `ops.sh` writes nothing on source | confirmed: heredoc `pilot.sh:256-311`, `service_state` `ops.sh:176-191`, `bundle_processes` `ops.sh:262-277`, `ops.sh` at top level has only assignments (`:3-21`) | common `services_report` report (2.7); `mkdir` from the prologue into `configure`, `start` and `reset`. Clarification: the review names `configure`/`start`, but `reset` also writes into `$BACKUPS` (`pilot.sh:370`); in revision 2 the `mkdir` line was cited incorrectly (`:35` instead of `:34`) |
| 4 | without root — `unavailable(permission)`, not `warn` | confirmed (two catalog rows) | `node.other_ports`, `bridge.stratum` (3.1, 3.2) |
| 5 | fix `listening_ports` rather than adding a second one | confirmed: `unwrap_or_default` `install.rs:763`; callers `install.rs:786`, `bridge.rs:415, 541` | `Result`, callers refuse (2.4, D0a) |
| 6 | there are no tags of a past node-bin | confirmed: the repository has only inherited upstream tags | test "`Config` and the sample `operator.json` have not changed" (2.5) |
| 7 | disk and `NRestarts` thresholds are an owner decision | confirmed: 2 GiB is an install check (`install.rs:790`) | `node.disk` and `node.restarts` marked "C", restarts — `info` (3.1, 10.3, 10.5) |
| 8 | the schema has no owner | — | owner W+S, only writer, path fixed (2.1) |
| 9 | the estimate is too low | — | 1950-2730, without D0a 1850-2550 (7); replaced in revision 4 (see below, item 9) |
| 10 | extend `preflight.redact`; `os._exit` on deadline | confirmed: `preflight.py:45-51` already masks `?password=` | one function in the bundle (5); `os._exit` (5) |
| 10.x | answers to the 15 questions | — | section 10 |

No discrepancies between the review and the code were found, apart from the clarification about `reset` in item 3.

**Revision 3 → 4.** Clarification to the review in #123 with accepted decisions on the "C" items and a repeat check of the revision against
findings 1-10. References were checked against `origin/master` `05f09c97`.

| # | Finding | What was changed |
|---|---|---|
| 1 | one collector with `Result` and a deadline for `status` and `doctor`; `.ok()` — a separate issue | no change in substance (2.4); `.ok()` and `listening_ports` — D0a outside the `doctor` estimate (7, appendix A); the reference to the call from `main.rs` was made precise (`worker_unit_alive`, `:474-477`) |
| 2 | the services `doctor` must reach `ok`; `host.clock` in a container and CI | `services.db_disk` — `not_applicable`; container indication with a fallback file marker for CI images without `systemd-detect-virt`; `services.miners` without `pilot.py` added to the `not_applicable` list, it was only in the catalog (2.3, 6) |
| 3 | a common report module instead of a Python copy; `mkdir` out of the prologue | no change in substance (2.7); paths to `pilot_rehearse.sh` corrected to `services/release-bundle/` |
| 4 | without root — `unavailable(permission)` | no change (2.3, 3.1, 3.2) |
| 5 | one port reader | made explicit: `doctor` uses the fixed `listening_ports()` (2.4) |
| 6 | test "`Config` and sample have not changed" | no change (2.5) |
| 7 | disk and `NRestarts` thresholds | decisions accepted: 2/4 GiB, 5 % or 1 GiB, `NRestarts` without `warn` (3.1, 3.3, 10) |
| 8 | schema owner | Artem (`artemrootman`) — the only writer, rationale and path (2.1) |
| 9 | estimate | ~1800-2400 lines for D0-D3 with an explanation; D0a 100-180 separately (7) |
| 10 | `preflight.redact`, `os._exit` | no change (5) |
| 10.x | "C" decisions | section 10 rewritten as a list of decisions; "C" marks removed from the catalog; `bridge.workers` at 0 — `info`; clock drift without a number; version only against the installed one |

## Appendix A. Issue draft: `.ok()` hides a `systemctl` error

> **operator: `inspect_host` and `bridge::ownership` treat a failed `systemctl show` as "no unit"**
>
> `install::inspect_host` (`operator/helper/src/install.rs:183`) and `bridge::ownership`
> (`operator/helper/src/bridge.rs:274`) call `observe::unit_properties(...).ok()`. Any error — `systemctl` missing,
> a non-zero exit, a D-Bus failure — becomes `None`, which both read as "the unit is not loaded". The foreign-unit
> checks behind them (`FragmentPath` differs from ours) are then skipped, so install and `bridge setup` proceed over a
> unit they could not inspect. The same applies to `install::listening_ports` (`install.rs:760-773`): an unreadable
> `/proc/net/tcp*` yields an empty list, so the port check in install (`:786`) and `bridge setup` (`bridge.rs:415`)
> sees every port as free.
>
> **Expected.** An inspection error refuses the operation with its reason ("cannot inspect unit X: ...",
> "cannot read the port table: ..."); only a successful read that shows no loaded unit or no listener counts as free.
>
> **Why now.** The doctor plan (#123) gives `unit_properties` a deadline; with `.ok()` a hung `systemctl` would also
> pass as "no unit". This fix lands before that change.
>
> **Tests.** A `systemctl` stub that fails and one that hangs past the deadline: install and `bridge setup` refuse and
> name the unit. An unreadable port table: both refuse. A `systemctl` reporting `LoadState=not-found`: unchanged.

# Qaspa operator: node and node + Bridge roles (contract v1)

Execution order and scope: `docs/product/execution/OPERATOR_ONBOARDING_GOAL.md`. This file is the contract
and install reference for the node-only role and the node + Bridge role (section 6). The step-by-step runbook for a
first operator (environment, install, Cockpit, update, recovery, cleanup, and the form for a human run) is `RUNBOOK.md`.

## 1. Artifact and trust (decision)

The node role ships as `qaspa-node-role-<commit>.tar`, built and sealed by `operator/release/build-node-role.py`
in the same format as the Services release bundle (#55, `services/release-bundle`):

- a closed `sha256sum` set, `artifact-inputs.sha256`, over every other file;
- the trust anchor `QASPA_EXPECT_SEAL` = SHA-256 of that file, plus `QASPA_EXPECT_COMMIT`, both obtained out of band
  (the build job summary of the qualifying run);
- the same metadata files (`source.txt`, `source-tree.txt`, `toolchain.txt`, `genesis.json`, `source-inputs.sha256`,
  `artifact-scope.txt`, `release-manifest.json`) and the same profile digest algorithm and sources as `release.py`,
  so a Services bundle and a node-role artifact of one commit carry the same profile digest;
- the same extraction rules as `verify_bundle` (regular files and directories only, no links, no absolute or `..`
  paths, no duplicates, destination must not exist and is removed on rejection).

Payload: `built-cli/{kaspad,kaspa-cli,qaspa-operator,stratum-bridge}`, `operator/cockpit/qaspa/*`,
`operator/systemd/{qaspa-node,qaspa-bridge}.service`, `operator/config/{operator.json,node.env}`,
`operator/release/verify-node-role.sh`. `stratum-bridge` is the existing Bridge (`bridge/`, unchanged, default features)
as one more closed-set component; it stays inert (no unit, settings or port) unless the node + Bridge role is chosen. Manifest schema
`qaspa.operator.node-role.v1` (role `node`, profile, `node_db_version`, components, limitations).

Why a separate role artifact in the same format instead of a subset sealed by `release.py`:
`release.py verify` requires Services-only content (all Services lockfiles, PostgreSQL `db_schema` and migrations,
Explorer runtime inputs, the `services/*` source components), so a node-only subset cannot pass it without
branching most of `generate` and `verify`; `verify_bundle` ends by running the bundled `release.py` with
`python3.11`, which Ubuntu 24.04 does not ship; and #55 is an unmerged Draft. The full Services bundle, the pilot
`node-bin` and this role artifact are not interchangeable (Goal §3).

## 2. Install (first trusted step, then the helper)

Host preparation (once, before the first trusted step; the qualification VM does exactly this): stock Cockpit from
the distribution and one administrator account that may use sudo, which Cockpit's "Administrative access" relies on.
The helper does not install packages.

```sh
sudo apt-get update && sudo apt-get install -y --no-install-recommends cockpit-ws cockpit-system cockpit-bridge
sudo systemctl enable --now cockpit.socket          # https://<host>:9090
sudo adduser <admin> && sudo usermod -aG sudo <admin>   # skip if an admin account with sudo already exists
```

```sh
curl -fsSLO https://raw.githubusercontent.com/qaspa-org/qaspa/$QASPA_EXPECT_COMMIT/operator/release/verify-node-role.sh
sudo bash verify-node-role.sh qaspa-node-role-$QASPA_EXPECT_COMMIT.tar /var/tmp/qaspa-node-role-$QASPA_EXPECT_COMMIT \
     "$QASPA_EXPECT_SEAL" "$QASPA_EXPECT_COMMIT" pq-devnet && \
sudo /var/tmp/qaspa-node-role-$QASPA_EXPECT_COMMIT/built-cli/qaspa-operator install \
     --from /var/tmp/qaspa-node-role-$QASPA_EXPECT_COMMIT --expect-seal "$QASPA_EXPECT_SEAL" --expect-commit "$QASPA_EXPECT_COMMIT"
```

Nothing from the artifact runs before `verify-node-role.sh` has accepted it (last line `NODE_ROLE=VERIFIED …`): the
install runs only if the verifier succeeded (`&&`). The destination must not exist beforehand; the verifier refuses an
existing one (another account could have created it under `/var/tmp`), and the install is then not run.
The verifier reads only a plain (uncompressed) tar and, before writing any byte, refuses more than 4096 entries,
more than 512 MiB of declared file sizes, or less free space at DEST than those sizes plus a 512 MiB reserve.
`install` re-checks seal, every hash and the profile against the helper's trusted identity, refuses a foreign
installation, checks ports 16610/16611/17610 and free space, then places the payload in stages under the operation
lock. Re-running the same install resumes an interrupted one; it never resets data or settings. The first
record (`stage: reserved`) already binds the artifact's commit, seal, profile and node DB version; any other
artifact is refused at every stage, before and again under the lock (that is an update, after a completed install).
Test-only fault injection, inert unless set: `QASPA_OPERATOR_FAULT=reserved|placed|published|started` ends the
install like a crash after that stage, and `QASPA_OPERATOR_PAUSE_BEFORE_LOCK=<file>` pauses between the read-only
checks and the lock until the file is removed. Then open `https://<host>:9090`, log in, enable
Administrative access once, and open "Qaspa node".

| Path | Content | Reinstall |
|---|---|---|
| `/opt/qaspa/node-bin/<commit>/` (root, 0555) | kaspad, kaspa-cli, qaspa-operator, verify-node-role.sh, release-manifest.json, `SHA256SUMS` | verified, never rewritten |
| `/usr/local/bin/qaspa-operator` | symlink into the active node-bin | relinked |
| `/usr/local/share/cockpit/qaspa/` | Cockpit page | replaced from the same commit |
| `/etc/systemd/system/qaspa-node.service` | rendered unit with `# qaspa-operator: owned instance <id>`, enabled at boot | rewritten identically |
| `/etc/qaspa/operator.json` | helper config (bootstrap-only) | kept |
| `/etc/qaspa/node.env`, `node.env.prev` | editable settings and the previous working copy | kept |
| `/var/lib/qaspa/node/` (qaspa, 0750) | node data; marker `.qaspa-instance` | never touched |
| `/var/lib/qaspa-operator/` | `instance.json` (ownership, stage, artifact), `operations.json`, `lock` | kept |

An installation is ours only if `instance.json`, the data marker and the unit marker carry the same ID. Anything
else (manual, pilot or unknown install, even under the same paths or owner) is foreign: shown and refused, never
adopted or cleaned up. systemd is the only lifecycle owner; never run the same data directory under the pilot.

**A second installation on the same host: UNSUPPORTED** (by design, not an untested case). The layout is fixed:
`install` takes `operator.json` (instance, unit, appdir, state_dir) from the sealed artifact, so it cannot be chosen at
install time, and the helper compiles in `/opt/qaspa/node-bin`, `/usr/local/bin/qaspa-operator`,
`/usr/local/share/cockpit/qaspa`, `/etc/qaspa/operator.json`, `/etc/qaspa/node.env` and `qaspa-bridge.service`; the
unit template fixes the data directory and the loopback ports 16610/16611/17610. Re-running `install` on an installed
host is the same installation (resume or same-commit reinstall; another artifact is refused, that is `update`). An
artifact with another `state_dir` would find these shared paths without its own record and be refused as foreign
(`inspect_host`). One host carries one installation; for a second one, use another host or guest.

## 3. Commands (one layer for the Cockpit page and the console)

| Command | Privilege | Result |
|---|---|---|
| `qaspa-operator status` | none | `qaspa.operator.status.v1`: target, service, chain, disk, `config`, `install`, latest operation, `bridge` |
| `qaspa-operator doctor [--json]` | none; `sudo` shows more | `qaspa.doctor.v1` (`docs/product/contracts/doctor.v1.schema.json`): one verdict, each check with its reason and next action, read-only. Node checks always; `bridge.*` (ownership, unit, binary, Stratum listener, external workers) when the Bridge is set up, `not_applicable` when it is not. Text on a terminal, JSON otherwise or with `--json`; the page's Diagnose button shows the same JSON. Exit 0 ok, 10 warn, 11 fail, 12 incomplete (a value could not be observed, for example without `sudo`), 2 invalid configuration, 1 internal error. Ends within 15 s |
| `qaspa-operator config show [--service node\|bridge]` | none | `qaspa.operator.config-view.v1`: revision, saved and effective values, `restart_required` |
| `qaspa-operator journal [--lines N≤500] [--service node\|bridge]` | none (journal access) | bounded journal tail |
| `sudo qaspa-operator bridge setup [--op-id ID] [--detach]` | root | own the Bridge unit for the installed artifact (section 6); never starts it |
| `qaspa-operator op [--id ID]` | none | a retained operation; an unknown or expired ID executes nothing (exit 6) |
| `sudo qaspa-operator act start\|stop\|restart [--service node\|bridge] [--op-id ID] [--detach]` | root | lifecycle under the host lock; restart never starts a stopped unit (`systemctl try-restart`); start/restart succeed only if the new invocation is still active and settled after the readiness wait; an unverified node identity is reported separately (`rpc_ready_after_ms: null` and the message), not as a lifecycle failure |
| `sudo qaspa-operator config set K=V… --base-revision REV [--restart] [--service node\|bridge] [--op-id ID] [--detach]` | root | validate, save atomically, optionally restart a running unit |
| `sudo …/qaspa-operator install --from DIR --expect-seal S --expect-commit C [--op-id ID]` | root | install or resume from a verified extraction |
| `sudo qaspa-operator update --artifact TAR --expect-seal S --expect-commit C [--op-id ID] [--detach]` | root | update the owned instance to another sealed artifact (section 5) |

Exit codes: 0 ok or pending, 1 failed, 2 invalid, 3 refused, 4 conflict, 5 uncertain, 6 unknown operation ID (`doctor`
has its own, above). `status` and `doctor` share one collector with a 15 s budget: a source that does not answer in
time (a stuck `systemctl`, a silent RPC) is shown as `unavailable` instead of holding the command.

Ownership: node `act` and `config set` act only on this package's installation. Under the host lock, before the unit
or `node.env` is touched, the helper runs the same inspection as `install` and `update` (the installation record in
`state_dir`; no unit or data directory of another installation) and then requires positive evidence that their
recovery admission does not: the record naming this configuration's instance, unit, profile and data directory; the
unit file at `/etc/systemd/system/<unit>` present and carrying the record's `# qaspa-operator: owned instance <id>`
marker; systemd reporting that unit loaded from that path; and the data directory's `.qaspa-instance` marker present
and equal to the record's ID. A missing record, a unit or data directory of another installation, a record naming
another target, or a missing, unreadable, empty or unobservable unit or data directory is refused (`refused`, exit 3,
recorded under the operation ID); the message names the gap and the same-artifact `install` that resumes the
installation.
Nothing is adopted, rewritten or restarted. Bridge actions likewise require the Bridge this installation set up
(section 6).

The Cockpit page sends exactly these commands: node **Start**, **Stop** and **Restart**, the Bridge buttons, and
**Apply settings** are `act`/`config set`/`bridge setup` with `--op-id` and `--detach`, followed through `op --id`.
The page does not run updates. Its Installation section shows the recorded artifact, the node binary actually running
(`status.install.running`: `/proc/<pid>/exe` against its node-bin's `SHA256SUMS`, with `matches_record`), and any
retained update transition (`status.install.update`: stage, target, error), with the console command that continues it.
These come from the installation record, so a later unrelated operation does not hide them.

Operations: one host lock (`flock`) serializes every Qaspa mutation from any tab or console. The lock file is root-only
(`0600`, an older readable one is narrowed when the lock is next taken): `flock` grants an exclusive lock on a read-only
descriptor, so an account that could open it could refuse every root mutation. An unprivileged `status`/`op` cannot see
whether the lock is held, so it reports a submitted reservation as pending until a privileged view decides it. Each record is bound
to its parameters and target (instance, profile, unit, settings revision, artifact commit); the same ID with other
parameters is a conflict, the same ID again returns the original result. `--detach` reserves the ID durably before
the transient worker unit is dispatched, so a lookup never reports a submitted ID as unknown; a reservation whose
worker is gone becomes `uncertain`, never replayed. The last 16 records are kept; there is no queue or history store.

## 4. Settings table v1

| Key | Canonical source | Kind | Allowed | Apply |
|---|---|---|---|---|
| profile | `operator.json` `profile`; unit `--pq-devnet` | bootstrap-only | pq-devnet | install |
| appdir | `operator.json` `appdir`; unit `--appdir` | bootstrap-only | /var/lib/qaspa/node | install |
| rpc_listen | unit `--rpclisten` | read-only | 127.0.0.1:16610 | — |
| borsh_listen | unit `--rpclisten-borsh` | read-only | 127.0.0.1:17610 | — |
| p2p_listen | unit `--listen` | read-only | 127.0.0.1:16611 (public P2P is C/N's decision) | — |
| outpeers | `node.env` `QASPA_OUTPEERS` → `--outpeers` | editable | integer 0–32 | restart |
| maxinpeers | `node.env` `QASPA_MAXINPEERS` → `--maxinpeers` | editable | integer 0–128 | restart |
| ram_scale | `node.env` `QASPA_RAM_SCALE` → `--ram-scale` | editable | 0.1–4.0, ≤ 2 decimals | restart |
| log_level | `node.env` `QASPA_LOG_LEVEL` → `--loglevel` | editable | off, error, warn, info, debug, trace | restart |

Saved values come from `node.env`; effective values from the running process's `/proc/<pid>/cmdline`. A flag that
appears twice there, or a unit that does not take an editable flag from its variable, is reported as a conflict
(hidden override). Unknown keys, invalid values and bootstrap-only keys are rejected before anything is written.
A stale `--base-revision` is a recorded conflict that changes nothing. Without `--restart` the change is saved and
`restart_required` becomes true; with `--restart` a running unit is restarted and the result succeeds only when the
running values equal the saved ones; a stopped unit stays stopped. Values that are already saved are not written
again, but `--restart` still restarts a running unit whose running values differ from them; a unit whose state is
neither running nor stopped is not restarted and the result is `uncertain`. No hot reload.

## 5. Update A → B

```sh
sudo qaspa-operator update --artifact qaspa-node-role-$B.tar --expect-seal "$B_SEAL" --expect-commit "$B" --op-id "$(uuidgen)"
```

The installed A performs the update. A's own sealed `verify-node-role.sh` (in A's node-bin) verifies B into
`/var/lib/qaspa-operator/staging/<B>` before anything from B is used; A's helper then requires B's profile to equal
its trusted identity and refuses a lower `node_db_version` than the data has seen ("unsupported DB transition").
Seal and commit are checked as 64/40 lowercase hex before they are used as paths (`invalid`, exit 2). The operation
ID is resolved and the host lock taken before the installation record is read, so a repeated ID returns its
original result and every refusal is recorded under its ID. A unit that is not settled (an automatic restart or a
queued job) is refused. Any refusal leaves A, its unit, data and settings unchanged and removes only the staging
directory. Before the switch the record raises `max_node_db_version` to B's, so a later downgrade is refused even
if B fails or the update is interrupted. `unit.prev` is A's unit: it is written only while the current unit still
starts A's node-bin, and a rollback restores it only if it does. If B runs verified but moving the Cockpit page or
the helper link fails, the update is `failed`, the record keeps A with `update.stage=finalizing`, and the same
update with a new ID finishes it: it re-renders B's unit from the sealed B and reloads it (no restart of the verified
B) before the record says B. While `update.stage` is `switching`, `finalizing` or `restoring`, `install` refuses even
the same A ("unfinished"); finish the update first. `status` shows that transition as `install.update` (`to`, `stage`; null when
there is none), next to `install.artifact`, which still names A until the update completes. While an install is
unfinished (record stage not `final`) or an update is (`update.stage` other than the closed `failed`), an ordinary node
`act start`/`act restart` (CLI or Cockpit) and every node `config set`, with or without `--restart`, are refused under
the host lock (exit 3, recorded, nothing changed) with the command that resumes the same artifact: they would start or
restart the unit on an artifact that only the install or update verifies. `act stop`, `status`, `journal` and
`config show` stay available. A closed `failed` update is not evidence that the unit is back on the recorded artifact
(a failed B whose A unit cannot be restored, or a failed B across node DB versions, leaves B's unit installed): node
start, restart and `config set` also require that the unit's next start, both the rendered unit file's and systemd's
loaded `ExecStart`, is the recorded artifact's node-bin, and that the data is not bound to a newer node DB
(`max_node_db_version`) than that artifact supports; `act start` and `config set --restart` on a running unit also
require the running kaspad to be the recorded artifact's verified one (`act restart` replaces it). Otherwise they are
refused (exit 3, recorded, nothing changed) with the recovery: a same-artifact `install` that re-renders the recorded
unit without starting it, then `act restart`; or, on possibly migrated data, an explicit verified `update` to an
artifact that supports that node DB, or the backup restore of A's data. The node unit's `ExecCondition=`
(`qaspa-operator activation-check`, read-only, as the service user) applies the same rule to every start, also at boot
and on `Restart=`: only the recorded artifact's node-bin starts (not on newer-bound data), and the update's target only
at `finalizing` (it already ran verified) or during a `switching` recorded in this boot (`update.boot_id`: the update's
own restart, or `Restart=` while it waits for B); any other unit is skipped, e.g. a rejected B while
`update.stage=restoring` or after a `failed` update. A reboot during `switching` does not start B: B never verified, so
the boot skips it (a `switching` record without `update.boot_id`, from an older helper, counts as interrupted too), and
`act start`/`act restart`/`config set` name the recovery. On the same node DB, `update` to that B with a new operation ID
does not switch again: it recovers A through the durable recovery below (`update.stage=restoring` recorded before the
unit changes, A's kept unit restored and reloaded, the transition cleared only when A is verified; `final`/`failed`, B
not installed). It keeps the operator's intent: A is started and verified only if the node ran before the switch
(`update.was_running`) and the unit is enabled at boot; otherwise A's unit is restored and loaded and the node stays
stopped (`act start` then starts A). Any other update is refused until then. In the same boot, `update` to the same B
resumes the switch and keeps the interrupted attempt's `update.was_running`: if the node ran when the switch began but
is stopped now (it failed, or `act stop`, which is not gated), B is started and verified, never reported switched while
stopped. A `finalizing` B is started at boot as before. On data bound to a newer node DB than the recorded artifact supports, the recorded artifact is not started at
any update stage (also not during `switching`, when B may already have opened the data): after such a reboot neither B
nor A starts, the data is kept and nothing is downgraded; the explicit recovery is a verified `update` to an artifact
that supports that node DB (e.g. B again, which switches while the unit is stopped; `act start` then starts and
verifies it) or the backup restore of A's data. That cross-version branch is outside the qualified scope below and stays
closed. The check also fails closed
when its own inputs are missing, unreadable by the service user or invalid (`/etc/qaspa/operator.json`,
`instance.json`): the start is skipped (`Result=exec-condition`, no restart) with repair guidance in the journal, and
nothing is recreated or adopted. Restore the exact file (root-owned, mode 0644), then follow `status`. The install
saves the record before it publishes, enables and starts the unit, so the first start always has one.

B is placed in its own read-only `/opt/qaspa/node-bin/<B>`, the previous unit is kept in
`/var/lib/qaspa-operator/unit.prev`, the unit is re-rendered to B and a running unit is restarted; a stopped unit
stays stopped and runs B at its next start. Success requires an active unit with a new invocation, the expected
identity and B's commit in the node's reported version; then the helper link and the Cockpit page move to B and
`instance.json` records B with A as `previous_artifact`. A's node-bin is kept.

If B does not come up and both artifacts declare the same node DB version, the record first says
`update.stage=restoring`, durably (the record file and its directory synced); only then are A's unit restored, B
stopped and A started. If that record cannot be published, nothing is rolled back (installed unit, `unit.prev` and the
running process unchanged) and the result is `uncertain`: a write error after the record was replaced is resolved by
reading the record back under the lock and repeating the sync, and the recovery proceeds only if both succeed;
otherwise the receipt names the stage the record still shows, and `update` to the same B with a new operation ID
resumes from it. The transition is removed only when
the installed unit is A's kept unit, the unit's running executable is A's sealed `kaspad` (`/proc/<pid>/exe` against A's
node-bin `SHA256SUMS`) and the node verifies the expected identity; the outcome is then `failed` (exit 1: B was not
installed, A runs verified). If restoring the unit, stopping B, starting A or that verification does not complete, or
the record cannot be written, the result is `uncertain` (exit 5) and the record keeps `update.stage=restoring` with the
error, shown by `status` as `install.update`. While it does, `install` is refused ("unfinished") and an update to any
other artifact is refused ("recovery of A is unresolved"); `update` to the same B with a new operation ID uses nothing
from B and only retries restoring A, clearing the transition once A is verified. With different DB versions A is not restarted on possibly migrated data:
the data and the journal are kept for the existing restore path; nothing is reset or deleted. An interrupted
update leaves its operation `uncertain`; the same ID never runs again, and a new `update` with a new ID resumes
from the recorded stage and the actual unit (B's verified node-bin is reused, not rewritten).

**Support boundary of updates.** This PR qualifies updates between two artifacts of the same profile that declare the
same node DB version. That is the update job's A → B pair, and its B start failure with A recovered.
- A B start failure across a real node DB version change is not qualified. The DB-changing branch above (A not
  restarted, data kept for the restore path) is code, not an exercised fit case.
- No supported pair of versions with different node DB versions exists in this PR, and the fit does not change the DB
  version artificially to make one.
- The helper refuses a lower node DB version than the data has seen ("unsupported DB transition", exit 3, A unchanged).
- An update across node DB versions in either direction is outside the qualified scope.
- The same-profile, same-DB update receipt does not qualify a payment-admission contract 1 → 2 cutover (#93). The role
  manifest carries the chain, the genesis and `node_db_version`, but no admission revision. The DB-version guard does
  not establish compatibility across admission revisions, and #93 rejects a contract-1 data directory even with an
  unchanged chain, genesis and DB format. A future combined artifact needs one of two things before the existing node
  is stopped: an early compatibility admission, or an explicitly separate fresh installation. It must not rewrite
  the old marker or silently retry against a mixed-revision network. This PR adds no admission revision and no
  migration engine.

## 6. Node + Bridge role

The existing Stratum Bridge (`bridge/` crate, unchanged) runs as the second unit of the same installation,
`qaspa-bridge.service`, in external node mode against the owned node's loopback gRPC. Same contract as the node:

- **Setup.** `bridge setup` (or "Set up Bridge" on the page) requires a completed owned node installation (the final
  record plus the same unit, data-marker and systemd evidence node actions require; a stopped node qualifies) and
  `stratum-bridge` in its node-bin with a matching `SHA256SUMS` entry. It renders the unit from the template embedded
  in the helper (`operator/systemd/qaspa-bridge.service`, `DynamicUser`, `ProtectSystem=strict`), with this
  installation's marker, writes default settings if there are none, and enables it at boot. It never starts the Bridge.
- **Ownership.** The Bridge unit is ours only with this installation's marker; a `qaspa-bridge.service` without it,
  or loaded from another path, is foreign: setup, start, stop, restart and settings are refused, nothing is adopted. An
  existing `/etc/qaspa/bridge.yaml` that is not the canonical form is not overwritten. A Stratum or dashboard port held
  by another process refuses setup. Starting the Bridge never starts a stopped node (`After=` only).
- **Lifecycle.** `act start|stop|restart --service bridge`, under the same host lock and operation records. A start
  succeeds only when the new invocation stays active and the Bridge's own `/api/stats` answers: its web listener opens
  only after the Bridge connected to the node and verified the expected identity. The Stratum listener opens after
  the node reports synced; `status` shows whether it is listening.
- **Observation.** `status.bridge.stats` is the Bridge's `/api/stats` DTO from `127.0.0.1:3030`, unchanged, with source and
  time. It is not the software miner's `/stats`. The page shows payout addresses in full. Accepted shares are the
  Bridge's share accounting, never a received or spendable reward (that needs block acceptance, coinbase maturity
  and the Wallet).

Bridge settings table (`config show|set --service bridge`), saved in `/etc/qaspa/bridge.yaml` in the Bridge's own
`config.yaml` format, rendered by the helper in one canonical form. Any other content is `invalid` for the operator.
At start the unit copies the file to `/run/qaspa-bridge/bridge.yaml` and the Bridge reads that copy, so effective
values are what the running process read; `restart_required` compares them. The Bridge's own config-write endpoint
is not used (no per-instance metrics listener, `RKSTRATUM_ALLOW_CONFIG_WRITE` unset).

| Key | Kind | Allowed | Apply |
|---|---|---|---|
| profile | bootstrap-only | pq-devnet: `expected_pq_identity` from the helper's trusted chain and genesis (PQ payouts only) | install |
| node_rpc | read-only | the owned node's loopback gRPC (`kaspad_address`) | — |
| dashboard_listen | read-only | `127.0.0.1:3030` (the Bridge web listener has no authentication) | — |
| stratum_listen | editable | `127.0.0.1:PORT` (this host) or `0.0.0.0:PORT` (miners on the network), PORT 1024–65535, not 3030/9090/16610/16611/17610; default `127.0.0.1:5555` | restart |
| min_share_diff | editable | integer 1–1048576, default 4096 | restart |
| var_diff | editable | true, false; default true | restart |
| shares_per_min | editable | integer 1–120, default 20 | restart |

Refusals and conflicts follow section 4: unknown keys and invalid values (exit 2) and fixed keys (exit 3) before any
write; a stale `--base-revision` is a recorded conflict (exit 4); `bridge.yaml.prev` keeps the previous working file.

Update: `update` moves the node to B; the Bridge unit keeps the node-bin it was rendered for (node-bin A is kept)
and `status.bridge.binary.matches_installed` turns false. `bridge setup` re-renders it for the installed artifact; it
runs B's Bridge after its next restart, which stays manual: nothing restarts the Bridge on its own. `status.bridge.binary`
reports the two separately: `next_start` is the unit's `ExecStart` (`path` and `matches_installed` describe it, with
`verified` against its node-bin `SHA256SUMS`), `running` is the process actually running, observed like the node's
(`/proc/<pid>/exe` path and SHA-256, `verified` against the `SHA256SUMS` of the node-bin it runs from). `state` is
`current` (running the verified next-start binary), `restart_required` (running another verified binary, e.g. A after
setup re-rendered the unit for B; `restart_required: true`), `next_start_unverified` (running a verified binary while the
next-start binary fails verification, e.g. it is missing; `restart_required: false`, the reason is in
`next_start.reason`: a restart would not start a verified Bridge), `unverified`, `not_running`, or `unavailable` (reading the
process image needs administrative access). The page shows both lines, "Binary (next start)" and "Binary (running)". An installation updated from an artifact without the Bridge has no
`stratum-bridge` in node-bin; setup is refused until an artifact with the Bridge is installed or updated to.

# Qaspa operator: node role (contract v1)

Execution order and scope: `docs/product/execution/OPERATOR_ONBOARDING_GOAL.md`. This file is the contract
and install runbook for the node-only role. Bridge and the full runbook follow in later steps.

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

Payload: `built-cli/{kaspad,kaspa-cli,qaspa-operator}`, `operator/cockpit/qaspa/*`, `operator/systemd/qaspa-node.service`,
`operator/config/{operator.json,node.env}`, `operator/release/verify-node-role.sh`. Manifest schema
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
     "$QASPA_EXPECT_SEAL" "$QASPA_EXPECT_COMMIT" pq-devnet
sudo /var/tmp/qaspa-node-role-$QASPA_EXPECT_COMMIT/built-cli/qaspa-operator install \
     --from /var/tmp/qaspa-node-role-$QASPA_EXPECT_COMMIT --expect-seal "$QASPA_EXPECT_SEAL" --expect-commit "$QASPA_EXPECT_COMMIT"
```

Nothing from the artifact runs before `verify-node-role.sh` has accepted it (last line `NODE_ROLE=VERIFIED …`).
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

## 3. Commands (one layer for the Cockpit page and the console)

| Command | Privilege | Result |
|---|---|---|
| `qaspa-operator status` | none | `qaspa.operator.status.v1`: target, service, chain, disk, `config`, `install`, latest operation |
| `qaspa-operator config show` | none | `qaspa.operator.config-view.v1`: revision, saved and effective values, `restart_required` |
| `qaspa-operator journal [--lines N≤500]` | none (journal access) | bounded journal tail |
| `qaspa-operator op [--id ID]` | none | a retained operation; an unknown or expired ID executes nothing (exit 6) |
| `sudo qaspa-operator act start\|stop\|restart [--op-id ID] [--detach]` | root | lifecycle under the host lock; restart never starts a stopped unit; start/restart succeed only if the new invocation is still active after the readiness wait and the node verified its identity |
| `sudo qaspa-operator config set K=V… --base-revision REV [--restart] [--op-id ID] [--detach]` | root | validate, save atomically, optionally restart a running unit |
| `sudo …/qaspa-operator install --from DIR --expect-seal S --expect-commit C [--op-id ID]` | root | install or resume from a verified extraction |
| `sudo qaspa-operator update --artifact TAR --expect-seal S --expect-commit C [--op-id ID] [--detach]` | root | update the owned instance to another sealed artifact (section 5) |

Exit codes: 0 ok or pending, 1 failed, 2 invalid, 3 refused, 4 conflict, 5 uncertain, 6 unknown operation ID.

Operations: one host lock (`flock`) serializes every Qaspa mutation from any tab or console. Each record is bound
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
running values equal the saved ones; a stopped unit stays stopped. No hot reload.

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
update with a new ID finishes it.

B is placed in its own read-only `/opt/qaspa/node-bin/<B>`, the previous unit is kept in
`/var/lib/qaspa-operator/unit.prev`, the unit is re-rendered to B and a running unit is restarted; a stopped unit
stays stopped and runs B at its next start. Success requires an active unit with a new invocation, the expected
identity and B's commit in the node's reported version; then the helper link and the Cockpit page move to B and
`instance.json` records B with A as `previous_artifact`. A's node-bin is kept.

If B does not come up and both artifacts declare the same node DB version, A's unit is restored, B is stopped and
A started; the outcome is still `failed`. With different DB versions A is not restarted on possibly migrated data:
the data and the journal are kept for the existing restore path; nothing is reset or deleted. An interrupted
update leaves its operation `uncertain`; the same ID never runs again, and a new `update` with a new ID resumes
from the recorded stage and the actual unit (B's verified node-bin is reused, not rewritten).

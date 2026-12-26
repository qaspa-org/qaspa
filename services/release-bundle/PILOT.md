# Closed shared pilot: operator and participant guide

The persistent closed PQ development network for the owner and Artem on one server
([QASPA_MVP.md, "Closed shared pilot"](../../docs/product/QASPA_MVP.md)). It runs the existing `pq-devnet-1`
contract with real nodes, real PoW, matured rewards and ordinary PQ payments. It is not Public Testnet and has no
faucet: coins come from mining to your own covered address. They have no value.

This file covers the Services/Wallet side. The node and miner lifecycle (three `kaspad` processes, the software
miner, their data directories, H3 evidence) belongs to the existing `testnet/pilot/pilot.py` C/N launcher.
`pilot_harness.sh` is a CI adapter that delegates to that launcher, using the verified external node binaries. The
node lifecycle and arguments stay owned by [the existing pilot launcher](../../testnet/pilot/README.md).
The adapter itself is not an operator entry point.

Nodes and miners never run from the Services bundle. They run verified copies of the node binaries in their own
versioned directory, `$QASPA_HOME/node-bin/<commit>`, which the C/N launcher's `binary_dir` names (§3, node
binaries). A Services bundle update never stops, restarts or replaces a node or a miner. A node binary update is a
separate, controlled procedure of the C/N launcher.

| File | Role |
|---|---|
| `pilot.env.example` | The one pilot configuration: instance name, node endpoints, log directory, harness pacing |
| `pilot.sh` | Services launcher: `configure`, `start`, `stop`, `status`, `logs`, `reset` |
| `pilot_harness.sh` | CI adapter to the actual C/N launcher: 3 nodes, 2 paced miners, retained external binaries |
| `pilot_rehearse.sh`, `pilot_wallet.py` | CI rehearsal (job `pilot-rehearsal` in `services-release-bundle.yml`) |

## 1. What stays where

| State | Location | Owner | Kept by stop, crash, host restart, compatible bundle update | Touched by `pilot.sh reset` |
|---|---|---|---|---|
| Node databases | the C/N launcher's appdirs (`PILOT_NODE1_APPDIR`, ...) | owner (C/N) | yes | never |
| Node and miner binaries | `$QASPA_HOME/node-bin/<commit>` (read-only), never inside `$QASPA_HOME/bundle` | owner (C/N) | yes; a bundle update never touches them | never |
| Service database and index cursor | PostgreSQL (`services.env`) | services operator | yes | emptied, after a `pg_dump` |
| Service logs | `PILOT_LOGS` (default `$QASPA_HOME/logs`) | services operator | yes, append-only | copied first, then kept |
| PostgreSQL dumps, config copies | `$QASPA_HOME/backups` | services operator | yes | a new dump is added |
| Wallet keys | each participant's own `$HOME/.kaspa` | that participant | yes | never |
| Wallet backups | wherever each participant keeps them, never under `$QASPA_HOME` | that participant | yes | never |

`pilot.sh` never starts, stops or writes to a node, a miner or a wallet.

## 2. Operator: install and configure (once)

Install the verified bundle with [RUNBOOK.md](RUNBOOK.md) §0–§3: `prerequisites`, `fetch`, `verify`, `install`,
`configure`. Then add the pilot configuration:

```bash
. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"
cp "$B/services/release-bundle/pilot.env.example" "$QASPA_HOME/pilot.env"
$EDITOR "$QASPA_HOME/pilot.env"     # instance name; the node endpoints and node-1 appdir from the C/N launcher
bash "$B/services/release-bundle/pilot.sh" configure
```

`configure` writes the three node gRPC endpoints into `services.env` (`KASPAD_HOST_1..3`, and `KASPAD_RPC_ADDRESS`
= node 1). It keeps the previous copy in `backups/` and runs the static preflight.

Inputs from the C/N launcher:
- for each of the 3 nodes, the gRPC and wRPC Borsh endpoints (loopback);
- node 1's `--appdir`;
- the nodes run `--pq-devnet --utxoindex` on dedicated appdirs, with explicit local peers.

`pilot.sh start` refuses any node that does not serve the bundle Genesis or that reports another network.

Node gRPC/wRPC, PostgreSQL, the API, Socket.IO and the Explorer all stay on loopback. Participants reach them only
through SSH port forwards (§5). There is no public RPC, public seed or reverse proxy.

## 3. Operator: daily lifecycle

```bash
P="bash $QASPA_HOME/bundle/services/release-bundle/pilot.sh"
$P start      # PostgreSQL -> nodes identity-checked (preflight) -> migrate -> indexer -> caught up -> API ->
              # /ready -> Socket.IO -> Explorer; already running services are left alone
$P status     # processes, the 3 nodes, /ready checks + coverage, cursor vs node-1 sink, socket.io handshake, Explorer
$P logs       # the tail of every log; `$P logs indexer 500` for one
$P doctor     # one verdict with the next action of every check (read-only; --json for the qaspa.doctor.v1 document)
$P stop       # Explorer, Socket.IO, API, indexer; the nodes keep running
```

`status` exits 0 only with `STATUS=OK`: every service runs, `/ready` is `ready`, Socket.IO answers a handshake and
the Explorer serves. `status`, `logs` and `doctor` create nothing in `$QASPA_HOME`.

`doctor` judges the same report as `status` and is never better: `STATUS=DEGRADED` is never `ok`. Exit 0 ok, 10 warn,
11 fail, 12 incomplete (something could not be observed). It runs as the owner of `$QASPA_HOME` (it refuses root) and
reads no credentials, so the database's own volume is not checked (`services.db_disk` is `not_applicable`). The
pilot's miners are checked only when `PILOT_LAUNCHER` and `PILOT_LAUNCHER_HOME` in `pilot.env` name the C/N
launcher's `pilot.py` and its home on this host.

While the miner runs, the cursor trails node 1's sink by a few chain blocks. `/ready` stays `ready` within the lag
bound (`READY_MAX_DAA_LAG`, 600 DAA by default).

The indexer uses only a synced node. A node is synced while its newest block is less than about 10 minutes old.
Keep the paced miner running. After a longer pause, or on a fresh chain that has only Genesis, `$P start` waits
for the indexer ("No usable kaspad ... lagging" in `logs indexer`) until mining resumes, then fails with a hint.
`$P start` treats the indexer as started once `logs indexer` shows
`Indexer writer ready: chain identity verified, indexing started.` (after its Genesis or stored-chain check); a
graceful stop ends with `Indexer writer stopped cleanly.`. If the indexer process exits during start (database,
schema or node identity), `$P start` fails at once and prints the process state and the indexer log of that start.

- **Crash of a service:** run `$P start`. It starts only the services that are missing; the indexer resumes from
  its stored cursor.
- **Host restart:** the C/N launcher starts the nodes. Then run `$P start`. Stale pid files are ignored: a service
  counts as running only if its pid, the host's boot ID and the process start time all match what `start` recorded
  (`run/<name>.id`). `stop` never signals any other process; a live pid without a matching record is refused
  (`unverified` in `status`) and left for the operator to check. `stop` signals through a pidfd (a stable process
  handle) whose process it checks against that record after opening it, so a pid reused in between is never
  signalled. It reports a service stopped only once its exit is observed; otherwise it keeps the pid file and the record.
  PostgreSQL must come up on its own (system service).
- **Node restart** (e.g. `pilot restart` of node 1): nothing to do. While no verified node answers, `/ready` is
  `not_ready` (`incomplete_reason` `source_unavailable`, `node_chain` `unverified`); the indexer and the API retry
  with backoff (1 s doubling to at most 30 s), verify the node's network and Genesis again, and the indexer resumes
  from its stored cursor. `/ready` is `ready` again once it has caught up. A node of another chain is refused.
- **Node replacement:** the pilot's node endpoints come from `pilot.env`, not from `services.env` (`$P start` refuses
  a `services.env` that differs from it). Keep the old node's appdir and logs; the C/N launcher starts the replacement
  of the same profile. Then `$P stop` (running services keep the endpoints they started with); set `PILOT_NODEn_RPC`
  (for node 1 also `PILOT_NODE1_BORSH` and `PILOT_NODE1_APPDIR`) in `pilot.env`; `$P configure` (writes them into
  `services.env`, previous copy in `backups/`, static preflight); `$P start` (reruns the identity preflight: same
  Genesis and network, the node knows the stored cursor); `$P status`.
- **Backup of the service database:** RUNBOOK.md §6 `backup` (the indexer may keep running).

**Node binaries.** Place the node binaries of a verified bundle once per release, then set the C/N launcher's
`binary_dir` to the printed directory. The block checks the bundle against its seal, copies `kaspad`, `miner-agent`
and `kaspa-cli` into a new versioned directory outside the bundle, and checks each copy against the sealed checksum
(kept beside them as `SHA256SUMS`). `QASPA_EXPECT_SEAL` and `QASPA_EXPECT_COMMIT` are the release's out-of-band
values (RUNBOOK.md §0). `NODE_BUNDLE` defaults to the installed bundle. For a release that is not installed yet, set
it to a directory that `verify_bundle` (`ops.sh`) extracted. A placed directory is never rewritten.

<!-- step: node-bin -->
```bash
( set -euo pipefail
. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"
src=${NODE_BUNDLE:-$B} dst=$QASPA_HOME/node-bin/$QASPA_EXPECT_COMMIT
[ "$(sha256sum <"$src/artifact-inputs.sha256" | cut -d' ' -f1)" = "$QASPA_EXPECT_SEAL" ] || { echo "seal mismatch" >&2; exit 1; }
(cd "$src" && sha256sum --strict --quiet -c artifact-inputs.sha256)
[ "$(cat "$src/source.txt")" = "$QASPA_EXPECT_COMMIT" ] || { echo "not release $QASPA_EXPECT_COMMIT" >&2; exit 1; }
[ ! -e "$dst" ] || { echo "$dst already exists; placed binaries are never rewritten" >&2; exit 1; }
mkdir -p "$QASPA_HOME/node-bin"
tmp=$(mktemp -d "$dst.XXXXXX")
trap 'if [ -e "$tmp" ]; then chmod -R u+w "$tmp"; rm -rf "$tmp"; fi' EXIT   # a failed placement leaves nothing
grep -E '^[0-9a-f]{64}  built-cli/(kaspad|miner-agent|kaspa-cli)$' "$src/artifact-inputs.sha256" \
    | sed 's|  built-cli/|  |' >"$tmp/SHA256SUMS"
[ "$(wc -l <"$tmp/SHA256SUMS")" = 3 ] || { echo "the seal does not list the three node binaries" >&2; exit 1; }
cp "$src/built-cli/kaspad" "$src/built-cli/miner-agent" "$src/built-cli/kaspa-cli" "$tmp/"
(cd "$tmp" && sha256sum --strict --quiet -c SHA256SUMS)
chmod 0555 "$tmp" "$tmp/kaspad" "$tmp/miner-agent" "$tmp/kaspa-cli" && chmod 0444 "$tmp/SHA256SUMS"
mv -T "$tmp" "$dst"
echo "binary_dir: $dst"
)
```

Re-check a placed directory at any time with `(cd "$QASPA_HOME/node-bin/<commit>" && sha256sum -c SHA256SUMS)`.
Participants may run `kaspa-cli` from there too.

**Node binary update** (owner, C/N launcher). It is never part of a Services bundle update:
1. Place and verify the new release's node binaries with the `node-bin` block above.
2. Point `binary_dir` in the C/N launcher's configuration at the new directory.
3. Restart through the C/N launcher's own controlled restart (`pilot restart`). It stops the miners first and keeps
   the node data directories.
4. Check `pilot status` and `$P status`. Keep the previous `node-bin` directory until the new binaries have run well.
   To roll back, point `binary_dir` back and restart the same way.

**Compatible bundle update.** "Compatible" means the same profile, Genesis and Chain ID, and the same
`db_schema.version` in the installed bundle, the candidate and the live service database. A different schema, newer
or older, is not supported by this update until a qualified migration path exists: it is a new instance (§4), like
any other difference.

The block runs in its own `set -euo pipefail` subshell: a rejected bundle (`BUNDLE REJECTED`) or a failed initial
check ends it before anything is stopped or moved, whatever the options of your shell. `verify_bundle` is the verified
extraction of RUNBOOK.md §1, taken from the installed (verified, read-only) bundle. Before the Services stop, the
block also refuses a candidate whose `db_schema.version` differs from the installed bundle's (`not compatible:
db_schema`, a downgrade included), and a service database whose applied schema (`goose_db_version`) is not that
version (`nothing stopped`). A refused candidate stays in `bundle.next` for inspection; remove it (`chmod -R u+w`
first) before another attempt. After the stop, the block runs RUNBOOK.md §6 `backup` of the installed bundle
(`runbook_step backup`) and goes on only if it succeeds.

The update stops only the Services. Nodes and miners keep running. `require_bundle_unused` refuses the update, before
anything is stopped or moved, while any process other than the Services' own runs an executable from inside
`$QASPA_HOME/bundle`, for example a node whose `binary_dir` still points into the bundle, or a `kaspa-cli` session
started from `$B/built-cli`. The refusal names each pid and binary. Move `binary_dir` to a `node-bin` directory and
restart the nodes there first. `$P status` warns about such processes.

Coordinate one operator maintenance window with C/N: serialize this update with other Services lifecycle, bundle,
and node-binary operations; do not launch any executable from the legacy bundle during the window. The process
scan is a defensive check, not a kernel-level launch lock. After verification and the Services stop, the block
checks again immediately before the first rename. If this late check refuses, the installed bundle and node
processes are untouched, but Services stop has already run and `bundle.next` remains staged for inspection.
Inspect status, remove the staged candidate after inspection (not the installed bundle), and restart the old
Services through `$P start` if needed before retrying with the maintenance window in place.

**Which release is installed.** The install step (RUNBOOK.md §2) and this update write `$QASPA_HOME/bundle.installed`
(seal, commit, time) for the bundle they installed, and an update or rollback moves each record together with its
bundle directory (`bundle.prev-<time>.installed`, `bundle.failed-<time>.installed`). `verify_installed` (ops.sh)
checks the installed bundle in place against that record with the same checks as `verify_bundle`; for an installation
from before this record, give the release with `INSTALLED_SEAL=<seal> INSTALLED_COMMIT=<commit> verify_installed`.
The commands here pass the database URL to `psql` and `pg_dump` through `pg` (ops.sh, `pgconn.py`): the connection
goes into libpq's environment variables, never into argv, so the password does not show in `/proc/<pid>/cmdline`.

<!-- step: update -->
```bash
( set -euo pipefail
. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"
require_bundle_unused   # no node, miner or other process may run from the bundle that is about to be moved
verify_bundle "$NEW_BUNDLE_TAR" "$QASPA_HOME/bundle.next" "$NEW_SEAL" "$NEW_COMMIT"
python3.11 -c 'import json, sys; a, b = (json.load(open(f"{d}/release-manifest.json"))["profile"] for d in sys.argv[1:])
assert (a["genesis_hash"], a["chain_id"]) == (b["genesis_hash"], b["chain_id"]), "not compatible: new instance"' \
    "$QASPA_HOME/bundle" "$QASPA_HOME/bundle.next"
schema=$(python3.11 -c 'import json, sys; a, b = (json.load(open(f"{d}/release-manifest.json"))["db_schema"]["version"] for d in sys.argv[1:])
assert a == b, f"not compatible: db_schema {a} -> {b}; only the same schema is supported (new instance, PILOT.md §4)"
print(b)' "$QASPA_HOME/bundle" "$QASPA_HOME/bundle.next")
load_services_env
# the verified candidate's pgconn.py: the connection goes to psql in libpq's environment, not in argv
live=$(PGCONNECT_TIMEOUT=5 python3.11 -I -B "$QASPA_HOME/bundle.next/services/release-bundle/pgconn.py" exec -- \
    psql -X -tAc 'SELECT max(version_id) FROM goose_db_version WHERE is_applied') \
    || { echo "update refused: cannot read the schema of the service database; nothing stopped" >&2; exit 1; }
[ "$live" = "$schema" ] || {
    echo "update refused: the service database has schema ${live:-none}, the bundles have $schema; nothing stopped" >&2
    exit 1
}
bash "$B/services/release-bundle/pilot.sh" stop
chmod -R a-w "$QASPA_HOME/bundle.next"
for service in indexer api socket explorer; do
    [ "$(service_state "$service")" = stopped ] || {
        echo "update refused: $service not confirmed stopped; installed bundle unchanged, inspect status" >&2
        exit 1
    }
done
if ! runbook_step backup; then   # RUNBOOK.md §6 `backup` of the installed bundle, on the stopped service database
    echo "update refused: the backup failed; Services stopped, installed bundle unchanged; pilot.sh start restarts them" >&2
    exit 1
fi
pg_restore --list "$BACKUPS/latest.dump" >/dev/null
test "$(wc -l <"$BACKUPS/latest-identity.txt")" = 4
load_services_env
python3.11 -I -B "$QASPA_HOME/bundle.next/services/release-bundle/pgconn.py" exec -- \
    psql -X -v ON_ERROR_STOP=1 -tAc "SELECT key || '=' || value FROM vars WHERE key IN
    ('network_name', 'history_start_hash', 'history_from_genesis', 'vspc_last_start_hash') AND value IS NOT NULL" \
    | LC_ALL=C sort | diff - "$BACKUPS/latest-identity.txt"
if ! require_bundle_unused; then
    echo "late update refusal: Services stop already ran; installed bundle unchanged; inspect status and bundle.next" >&2
    exit 1
fi
prev=$QASPA_HOME/bundle.prev-$(date -u +%Y%m%dT%H%M%SZ)
mv "$QASPA_HOME/bundle" "$prev"
mv "$QASPA_HOME/bundle.next" "$QASPA_HOME/bundle"
# bundle.installed goes with its bundle; the new bundle's helpers record the new release
[ ! -e "$QASPA_HOME/bundle.installed" ] || mv "$QASPA_HOME/bundle.installed" "$prev.installed"
. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"
record_installed "$NEW_SEAL" "$NEW_COMMIT"
# Candidate placed; dependency changes and Services restart have not begun.
"$QASPA_HOME/venv-indexer/bin/pip" install --quiet --no-cache-dir -r "$B/services/indexer/requirements.txt"
"$QASPA_HOME/venv-socket/bin/pip" install --quiet --no-cache-dir --require-hashes -r "$B/services/socket/requirements.txt"
rm -rf "$QASPA_HOME/explorer" && cp -R "$B/services/explorer" "$QASPA_HOME/explorer" && chmod -R u+w "$QASPA_HOME/explorer"
(cd "$QASPA_HOME/explorer" && npm ci --omit=dev --no-audit --no-fund)
bash "$B/services/release-bundle/pilot.sh" start || {   # migrates, resumes from the stored cursor
    echo "update failed after the swap: services this start already launched may still run; run the rollback step" >&2
    exit 1
}
)
```

Nodes, miners and wallets are not affected. The new bundle's node binaries are rolled out only through the node
binary update above.

**Interruption at candidate placement.** If execution stopped immediately after the two renames, before any
dependency installation, Explorer replacement or migration, keep Services stopped and retain the interrupted
candidate separately. Move the retained `bundle.prev-...` back to `bundle`. RUNBOOK §7 restores the verified
pre-update dump into a **new** database; compare its identity with `backups/latest-identity.txt`. Retain the
original database and `services.env`, adopt `services.restore.env` as described in §8, and start the retained
Services through `$P start`. Confirm the retained cursor and balances before retrying the ordinary update.
This narrow recovery uses the unchanged A dependencies and Explorer. If dependency installation or a migration
has started, inspect that actual boundary and use a compatible retained runtime/data backup; blindly renaming
the bundle is not an arbitrary-version rollback procedure. Nodes, miners and wallet homes remain untouched.
**If the update fails after the swap** (a `pip`/`npm` install or `pilot.sh start` fails), the candidate bundle is
installed and the service database keeps the same schema, so the previous bundle can open it again. The Services are
not necessarily stopped: `pilot.sh start` launches the indexer, then the API, Socket.IO and the Explorer one by one
and does not stop what it already launched when a later check fails (indexer not caught up, `/ready` not reached, a
service that does not answer). Such a candidate service runs from `$QASPA_HOME/bundle` and the shared venvs. Do not
rename bundles or reinstall the venvs or the Explorer by hand. Run the `rollback` step below. It does the following:

- It prints `pilot.sh status` of the candidate, so you can see what the failed start left running.
- It runs `pilot.sh stop` and then checks that every service is verifiably `stopped`. If a service is `running` or
  `unverified` (a pid file it cannot match to the process it started), it refuses and leaves both bundles where they
  are; stop or identify that process first (`ps -fp <pid>`), then run the step again.
- It refuses, before it moves anything, when the live service database is not at the previous bundle's
  `db_schema.version` (same-schema boundary; never an older bundle against a newer schema), and while another process
  runs from inside the bundle (`require_bundle_unused`).
- Only then does it move the candidate aside to `bundle.failed-<time>` (kept read-only for inspection), rename the
  newest `bundle.prev-<time>` back to `bundle`, repeat the two `pip install` lines and the Explorer copy and `npm ci`
  with that bundle, and run `pilot.sh start`.

<!-- step: rollback -->
```bash
( set -euo pipefail
. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"
prev=$(find "$QASPA_HOME" -maxdepth 1 -name 'bundle.prev-*' -type d | sort | tail -n 1)
[ -n "$prev" ] || { echo "rollback refused: no bundle.prev-* to return to; nothing changed" >&2; exit 1; }
bash "$B/services/release-bundle/pilot.sh" status || true   # what the failed start left running
bash "$B/services/release-bundle/pilot.sh" stop || {
    echo "rollback refused: pilot.sh stop failed; installed bundle unchanged, inspect status" >&2
    exit 1
}
for service in indexer api socket explorer; do
    [ "$(service_state "$service")" = stopped ] || {
        echo "rollback refused: $service is $(service_state "$service"), not stopped; installed bundle unchanged" >&2
        exit 1
    }
done
schema=$(python3.11 -c 'import json, sys; print(json.load(open(sys.argv[1]))["db_schema"]["version"])' \
    "$prev/release-manifest.json")
load_services_env
live=$(PGCONNECT_TIMEOUT=5 pg psql -X -tAc 'SELECT max(version_id) FROM goose_db_version WHERE is_applied') \
    || { echo "rollback refused: cannot read the schema of the service database; installed bundle unchanged" >&2; exit 1; }
[ "$live" = "$schema" ] || {
    echo "rollback refused: the service database has schema ${live:-none}, $prev has $schema; installed bundle" \
        "unchanged (a schema downgrade is unsupported: restore the update's backup, RUNBOOK.md §7-§8)" >&2
    exit 1
}
require_bundle_unused
failed=$QASPA_HOME/bundle.failed-$(date -u +%Y%m%dT%H%M%SZ)
mv "$QASPA_HOME/bundle" "$failed"
mv "$prev" "$QASPA_HOME/bundle"
# bundle.installed goes with its bundle: the failed candidate's aside, the previous one's back (if it had one)
[ ! -e "$QASPA_HOME/bundle.installed" ] || mv "$QASPA_HOME/bundle.installed" "$failed.installed"
[ ! -e "$prev.installed" ] || mv "$prev.installed" "$QASPA_HOME/bundle.installed"
"$QASPA_HOME/venv-indexer/bin/pip" install --quiet --no-cache-dir -r "$B/services/indexer/requirements.txt"
"$QASPA_HOME/venv-socket/bin/pip" install --quiet --no-cache-dir --require-hashes -r "$B/services/socket/requirements.txt"
rm -rf "$QASPA_HOME/explorer" && cp -R "$B/services/explorer" "$QASPA_HOME/explorer" && chmod -R u+w "$QASPA_HOME/explorer"
(cd "$QASPA_HOME/explorer" && npm ci --omit=dev --no-audit --no-fund)
bash "$B/services/release-bundle/pilot.sh" start
)
```

If the service database itself is in doubt, restore the dump this update wrote (`backups/latest.dump`) into an
isolated database (RUNBOOK.md §7) and make it the live one (RUNBOOK.md §8). Never restore over the live database and
never run an older bundle against a newer schema: a schema downgrade is unsupported (RUNBOOK.md §15).

**Upgrade across a schema change: the check.** A candidate with a newer `db_schema.version` cannot use the update
above. It needs the upgrade (docs/product/execution/SERVICES_UPGRADE_TECH_PLAN.md) in three steps: `check`, `prepare`,
`apply`; then `rollback` or `cleanup` (below). The
first step, `upgrade.py check`, judges every condition the upgrade checks before it stops anything (plan §4.1 S0),
and it changes nothing. Run it ahead of a maintenance window, as the services user. It verifies the candidate with the
installed bundle's `verify_bundle` and runs the candidate's own `upgrade.py` from that verified extraction, then
removes the extraction. Each line is `OK`, `WARN` or `FAIL`, followed by `UPGRADE_CHECK=OK` or `UPGRADE_CHECK=FAIL`.

- `installed`: the installed bundle is exactly its release, by `bundle.installed`. For an installation from before
  that record, set `INSTALLED_SEAL` and `INSTALLED_COMMIT` of the installed release.
- `identity`, `schema`: the same chain, and plan rule 3.1. The installed bundle's schema is the live one, the applied
  migrations are the bundle's, the live schema is within the candidate's `supported_from`, and no applied migration
  differs.
- `connection`: `DATABASE_URL` names a server on this host and sets no `sslpassword`, `options` or `application_name`.
- `role`, `service_db`, `db_properties`: the services role has `CREATEDB` and owns the database, it can connect to the
  `postgres` database of the same cluster (`pg_hba.conf`), and the owner can restore every database setting. A
  failure names the command a superuser runs. The rights are granted on the host by its owner.
- `names`, `wal`, `space`: `<database>__failed_<op>` fits in 63 bytes and no `__prev_` copy of an earlier operation
  is left. WAL is neither archived nor held by an inactive slot. Every file system keeps `max(5 GB, 15 %)` free after
  the copy, the rebuilt relations, their WAL and the dump. The check needs `UPGRADE_PG_DATA_FS` and
  `UPGRADE_PG_WAL_FS` in `pilot.env`.
- `readers`: every external reader of the database is declared in `$QASPA_HOME/upgrade.readers` with the schema range
  of the binary that will run after the upgrade, for example
  `{"readers": [{"name": "production api", "stop": "systemctl stop api", "schema": [3, 6]}]}`. Use `{"readers": []}`
  if there is none. `"unknown"` fails.
- `sessions` (`WARN` only here): the foreign sessions now open on the database. The upgrade itself will refuse while
  any remains, so stop those readers first.
- `marker`, `pg_tools`, `rename_exchange`: no unfinished upgrade operation, `pg_dump`/`pg_restore` of the server's
  major version, and a `$QASPA_HOME` file system that exchanges two directories in one `renameat2` call.

<!-- step: upgrade-check -->
```bash
( set -euo pipefail
. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"
mkdir -p "$QASPA_HOME/upgrades"
work=$(mktemp -d "$QASPA_HOME/upgrades/check-XXXXXXXX")
check=$work/bundle
trap 'chmod -R u+w "$work" 2>/dev/null; rm -rf "$work"' EXIT
verify_bundle "$NEW_BUNDLE_TAR" "$check" "$NEW_SEAL" "$NEW_COMMIT"
python3.11 -I -B "$check/services/release-bundle/upgrade.py" check --home "$QASPA_HOME" --candidate "$check" )
```

**Upgrade: prepare (S0) and recover.** `upgrade.py prepare` runs the same checks, but a foreign session on the
database now refuses too. It then writes the operation; the Services keep running throughout. The operation id is
`YYYYmmddTHHMMSSZ-<8 hex>`. It writes:
- `upgrades/<op>/state.json`, the journal: each step as intent and done, the processes it started;
- `upgrades/<op>/tool/`, the files recovery needs, checked against the candidate's seal list;
- the hot dump `backups/qaspa-<instance>-pre-upgrade-<op>.dump`. Its chain and history identity rows are compared
  to the live database; the cursor is not, since the indexer moves it on after the snapshot. The journal records the
  snapshot's cursor and the dump's SHA-256;
- the wheels of both venvs, the only network step;
- `explorer.next`, prepared with `npm ci`.

It ends in `PREPARED`. Until the operation is finished or recovered, `pilot.sh configure/start/stop/reset` and
preflight refuse and print the command that closes it. `recover` of a `PREPARED` operation gives `ABORTED`: it removes
`bundle.next`, `explorer.next` and the wheels and keeps the dump and the journal. `prepare`, `apply`, `recover`,
`rollback` and `cleanup` take `upgrades/.lock` before reading the journal; while one runs, another refuses and changes
nothing. Exit codes of `prepare`:
- `1`: refused before anything was written; the step then removes `bundle.next`;
- `3`: failed with an open operation; run the printed `recover`.

<!-- step: upgrade-prepare -->
```bash
( set -euo pipefail
. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"
verify_bundle "$NEW_BUNDLE_TAR" "$QASPA_HOME/bundle.next" "$NEW_SEAL" "$NEW_COMMIT"
rc=0
python3.11 -I -B "$QASPA_HOME/bundle.next/services/release-bundle/upgrade.py" prepare --home "$QASPA_HOME" \
    --candidate "$QASPA_HOME/bundle.next" || rc=$?
if [ "$rc" = 1 ]; then chmod -R u+w "$QASPA_HOME/bundle.next"; rm -rf "$QASPA_HOME/bundle.next"; fi
exit "$rc" )
```

**Upgrade: apply.** Stop the external readers declared in `upgrade.readers` first. `upgrade.py apply <op>` then runs
S1 to S7 of plan §4.1, journaling each step. Nodes and miners keep running.
- S1: a lock holder takes `pilot.lock`, so no `pilot.sh` of any version can start, stop or reset the instance; the
  Services stop; no other session may remain on the database.
- S2: fingerprint, properties, identity and cursor of the database.
- S3: a closed, marked copy `<database>__prev_<op>`.
- S4: the candidate's `api migrate` on the live database, holding the writer lock, with `lock_timeout` 10 s and
  `statement_timeout` from the migration's measurement. Then the applied migrations and the fingerprint are checked.
- S5: bundle, Explorer and venvs exchanged (`*.prev-<op>` kept), and `bundle.installed`.
- S6, S7: the candidate's `pilot.sh start`, its status, the same identity and a cursor at or past S2's. Then `DONE`.

Any failure before `DONE` returns by itself to the previous release (`recover`), and so does running `recover` after a
crash or a reboot. `recover` restores the copy as the live database with its recorded properties, keeping the
migrated one as `__failed_<op>`, switches the files back and starts the previous release. The result is `RESTORED`,
`RESTORED_STOPPED` (database and files restored, start not ready; see `upgrades/<op>/RECOVERY.txt`) or
`RESTORE_INCOMPLETE` (something would not stop; the lock stays; run `recover` again). Once the migration has begun,
`recover` first checks that the nodes still hold the history after the copy's cursor. If they do not, it refuses
before renaming anything: only the forward path remains (plan §4.3). After `DONE`, start the external readers with
binaries that support the new schema.

<!-- step: upgrade-apply -->
```bash
python3.11 -I -B "$QASPA_HOME/upgrades/$UPGRADE_OP/tool/upgrade.py" apply --home "$QASPA_HOME" "$UPGRADE_OP"
```

<!-- step: upgrade-recover -->
```bash
python3.11 -I -B "$QASPA_HOME/upgrades/$UPGRADE_OP/tool/upgrade.py" recover --home "$QASPA_HOME" "$UPGRADE_OP"
```

**Upgrade: rollback after DONE and cleanup.** `DONE` prints until when the rollback is possible (plan §4.3): the
earliest of 24 hours, the nodes pruning the history after the copy's cursor, and the previous indexer's catch-up
passing `PILOT_CATCHUP_SECONDS`. Inside that window `upgrade.py rollback <op>` takes the operation back. Stop the
external readers first; they must return to binaries for the previous schema.
- Before changing anything, it checks the window: `__prev_<op>` closed and marked, `bundle.prev-<op>`,
  `explorer.prev-<op>` and `venv-*.prev-<op>` in place, the nodes' pruning point and the catch-up time.
- The catch-up time is estimated from the candidate's own catch-up in S6. If the estimate exceeds the limit (or was not
  measured), it refuses and asks for `--catchup-seconds <s>`, which the previous `pilot.sh start` then uses. The API
  starts only after the catch-up, so the downtime grows with it. With `PILOT_CATCHUP_SECONDS` set in `pilot.env`,
  change it there instead.
- Then the same steps as `recover`, with the same results (`RESTORED`, `RESTORED_STOPPED`, `RESTORE_INCOMPLETE`). The
  migrated database stays as `__failed_<op>`, with everything the candidate's indexer wrote since S6. The previous
  indexer derives those blocks again from the nodes; until it catches up, the API and the Explorer show the S2 state.
- If it is cut short, `recover <op>` finishes it, or leaves the operation `DONE` if the window closed before anything
  stopped.
- Outside the window it refuses: only the forward path remains (a fixed candidate through `upgrade` again).

`upgrade.py cleanup <op>` removes what a finished operation keeps.
- After `DONE`: `__prev_<op>` and the previous release's `*.prev-<op>` files. This happens only once the window has
  ended, or earlier with `--no-rollback`, which ends the rollback for good.
- After a return: `__failed_<op>` and the candidate's `*.failed-<op>` files.
- Always the wheels; the pre-upgrade dump only after 30 days.
- A database is dropped only under its exact name, with this operation's mark and the expected oid (plan §4.11), never
  with `FORCE`.
- The next `upgrade.py check` refuses while a `__prev_` copy is left.
- `pilot.sh status` names every operation that still keeps something: the end of a `DONE` operation's window (a
  warning once it has passed), the `__failed_` database of a returned one, an unfinished one.
- `rollback` and `cleanup` exclude each other through `pilot.lock`, as does any `pilot.sh`. Each takes it before
  reading the journal. `cleanup` refuses while it is held, including by the holder of a rollback cut short;
  `recover` first.

<!-- step: upgrade-rollback -->
```bash
python3.11 -I -B "$QASPA_HOME/upgrades/$UPGRADE_OP/tool/upgrade.py" rollback --home "$QASPA_HOME" "$UPGRADE_OP"
```

<!-- step: upgrade-cleanup -->
```bash
python3.11 -I -B "$QASPA_HOME/upgrades/$UPGRADE_OP/tool/upgrade.py" cleanup --home "$QASPA_HOME" "$UPGRADE_OP"
```

## 4. Reset

`configure`, `start`, `stop` and `reset` of one instance hold one lifecycle lock (`$QASPA_HOME/pilot.lock`, `flock`).
A second such command on the same instance is refused while one runs, and changes nothing.

**Services reset (this launcher):** run `$P reset <instance>`.
- It refuses unless the argument and a typed confirmation both equal `PILOT_INSTANCE`, and while any service runs.
- The per-home lock and pid checks cover only this installation, so it also checks the database itself. Before the
  prompt it shows the database it would empty (name, oid, server address and port) and refuses while an indexer of
  any installation holds that database's writer lock, a supported API migration holds its Goose lock, or any other
  session uses that database (for example another installation's API configured with the same database).
- It first copies logs, pid files, `services.env`/`pilot.env`, the node DAG states, `vars` and the schema version into
  `$QASPA_HOME/reset-<instance>-<time>/`.
- After checking again that every service is stopped, one database transaction verifies the confirmed target
  and exclusivity, holds both the indexer writer and Goose migration locks, writes a `pg_dump` into `backups/`
  and checks that the dump is readable. It rechecks exclusivity before dropping and recreating `public`.
  The locks remain held through commit or rollback. A confirmed SQL failure rolls back the transaction; any
  dump is retained. A connection/client failure can lose the COMMIT response after the reset completed: the
  launcher reports an unconfirmed outcome, preserves diagnostics in `RESET_UNCONFIRMED.txt`, and leaves Services
  stopped. Do not retry reset, restore, or start Services until you have verified the confirmed database target,
  schema and data; preserve the dump and diagnostics. A successful reset removes every index row and the cursor.
  The per-home lifecycle lock
  is held from before confirmation to the end. (PostgreSQL 15 or newer, database owned by the service role, RUNBOOK §0.)
- Before reset, the operator must stop other installations and exclude legacy migration binaries, direct SQL
  writers and third-party maintenance for the entire window; they need not honor these advisory locks.
- After `RESET=DONE`, run `$P start`. It migrates and re-indexes from Genesis. An unconfirmed outcome requires
  operator inspection first; a retained dump alone does not prove the reset rolled back.

Use it for a corrupt or abandoned index. It is not needed after an ordinary stop or crash.

**Chain reset:** a new Genesis, or wiping the node databases. This is the owner's coordinated step through the C/N
launcher and covers every pilot node. It is never done by `pilot.sh`. The order is:
1. Stop services (`$P stop`).
2. The owner resets the nodes.
3. `$P reset <instance>`.
4. `$P start`.
5. Each participant reconciles their wallet against the new chain before any payment. Check `pq status` for every
   operation. Old pending or accepted operations refer to the old chain and must not be resumed. Old balances are
   gone; mine again.

A new Genesis or other identity input is a new instance: new `PILOT_INSTANCE`, new service database, preserved old
diagnostics. Wallet keys and backups are never deleted by any of these steps.

## 5. Participants: access over SSH

The owner's wallet uses node 1 and Artem's uses node 2, each with their own Unix account on the server and their
own wallet store. Forward only what you use. With the example ports (pilot.env), Artem would run:

```bash
ssh -N -L 17620:127.0.0.1:17620 \
    -L 8080:127.0.0.1:8080 -L 8081:127.0.0.1:8081 -L 3000:127.0.0.1:3000 artem@<server>
```

The first forward is the wallet to node 2's wRPC Borsh. The others are the API, Socket.IO and the Explorer, for
http://127.0.0.1:3000/. The Explorer build calls `127.0.0.1:8080`/`8081`, so keep those local port numbers. The
owner forwards `17610` (node 1) instead.

The bundled `kaspa-cli` is a Linux x86_64 binary (`$B/built-cli/kaspa-cli`). Copy it to a Linux x86_64 machine and
run it there against the forward. On other systems, run it on the server under your own account, connected to the
same loopback port. Either way it talks directly to the node, and the indexer, API and Explorer may be down.

## 6. Participants: wallet

All amounts are integer sompi. The CLI asks for the wallet password. Never use a real wallet or seed. Start the CLI
with `$B/built-cli/kaspa-cli`, then:

```text
$ network devnet
$ connect ws://127.0.0.1:17620          # your forwarded node (owner: 17610)
$ pq create artem                       # once; password twice
$ pq keys generate 2 1 1                # batch 0: 2 receive, 1 change, 1 payout key
$ pq backup export /home/artem/qaspa-backups/artem-b0.wallet
$ pq backup verify 0 /home/artem/qaspa-backups/artem-b0.wallet
$ pq backup custody 0 <sha256 printed by export> offline copy kept on <where>
$ pq payout                             # your covered payout address (only after custody)
```

Keep the backup file outside `$QASPA_HOME`, and keep a copy off the server. Each new key batch (`pq keys generate`)
needs its own export, verify and custody before its keys are used.

**Get coins by mining to your own covered address.** Use the actual C/N launcher `testnet/pilot/pilot.py`:
put the two distinct, backed-up payout addresses in its existing `payout_addresses` configuration, run
`pilot.py --home <node-home> miner stop`, then `pilot.py --home <node-home> miner start --count 2`.
The launcher's `target_bps` is the aggregate pacing target and `mining_threads` is the total thread budget.
`pilot_harness.sh` is CI glue, not an operator command. For its disposable rehearsal it translates the explicitly
recorded `PILOT_MINER_THREADS` and `PILOT_MINER_TARGET_BPS` values into that same configuration.

Coinbase outputs mature after 10 DAA score on `pq-devnet-1`.

Nodes relay transactions to each other only while the newest block (the sink) is less than about 10 minutes old.
If no miner has run for longer than that, a payment submitted to node 2 or 3 reaches the miner's node only after
mining resumes.

Then:

```text
$ pq open artem
$ pq balance                             # total= and spendable=; immature rewards are flagged
$ pq watch 60                            # follow arrivals
```

A send above `spendable` is refused (`Insufficient funds`) and leaves no operation behind.

**Pay the other participant.** The recipient creates an address with `pq receive <label>` and sends it to you.

```text
$ pq send <their address> <amount-sompi> 1000000     # the last argument is the fee limit; prints the operation id
$ pq status <operation id>                           # submitted -> accepted, with txid, fee, change, inputs
```

Cross-check the txid in the Explorer, or with `curl http://127.0.0.1:8080/transactions/<txid>`. The only retry is
`pq resume <operation id>`, which resubmits the same signed bytes and never re-signs.

**Restore** into a clean profile, for example another `HOME` or another machine:

```text
$ network devnet
$ connect ws://127.0.0.1:17620
$ pq restore /home/artem/qaspa-backups/artem-b0.wallet
$ pq balance                             # every output of the backed-up keys, as the node sees them
$ pq keys generate 1 2 0                 # new change keys get their own batch, then export/verify/custody it
```

A restored wallet then pays normally. Spending recovered outputs is part of the rehearsal below.

## 7. Evidence and limitations

The `pilot-rehearsal` job in `services-release-bundle.yml` now exercises **two different installed releases**:
predecessor source `2f46444e058528e0c2a5041ac01e2f8fc12334a7` (workflow `48892887327`, artifact `16578504270`)
and the exact current candidate. Their source identities, separate seals, closed file sets and predecessor tar
hash are verified before any bundle code is used. A same-source independent rebuild remains a separate G9.2 job.
The predecessor input is a retained GitHub Actions artifact; if its retention expires, restore that exact trusted
input or qualify an explicitly pinned predecessor build. Do not silently use the current bundle twice.

Runtime Services and each wallet CLI come from the installed bundle. The job's exact candidate checkout supplies
only `testnet/pilot/pilot.py`, its existing RPC observers and locked Playwright dependencies. `pilot_harness.sh` is
a thin CI adapter to that actual launcher; it no longer starts substitute node/miner processes. Three nodes and
two paced software miners use the predecessor's verified read-only `node-bin` directory outside the Services bundle.
The two mining destinations belong to the owner's independently backed-up batch. They are disposable pilot keys.

The executable rehearsal covers:

1. Literal RUNBOOK installation and PILOT `node-bin` placement; real launcher start, peer identity and process ownership.
2. Reward maturity, a refused overspend, owner (node 1) → recipient (node 2), and a spend of the received payment.
3. Services stop/start and a simulated host crash with PostgreSQL restart; persisted cursor, rows and wallet totals.
4. Restore from the owner's offline backup and a real payment from recovered outputs.
5. The literal update executes RUNBOOK §6's pre-update backup and validates its archive/identity before rename.
   One controlled SIGKILL immediately after candidate placement stops the updater before dependency changes or
   Services restart. Retained A and RUNBOOK §7's isolated restoration recover the exact cursor, rows and atomic
   per-address balances; the original database/configuration and every wallet/key/backup file are preserved.
6. The ordinary literal A → B update then runs. **All three nodes and both miners remain the same live processes
   across the interruption, recovery and successful update**: PID, boot/start identity, executable path/hash and
   launcher instance match. The interruption receipt and final successful browser update use distinct epochs.
7. Indexer resume from the retained non-genesis prefix; unchanged table identities/files and preserved raw rows.
   Mining continues, so the cursor and accepted rewards may advance. The receipt does not require identical tips.
8. One installed Explorer document survives the final update, its real Socket.IO channel reconnects and receives
   another block hint after B completes, and a subsequent **successful application balance response** has a higher
   indexed payout balance than the baseline. The unchanged document renders that exact atomic amount; failed,
   pre-update and in-flight requests cannot satisfy recovery. Then the current installed CLI submits a new payment;
   node, SQL, REST and Explorer agree on the exact recipient amount and fee.
9. The existing independent selected-chain oracle compares all three nodes, SQL and REST at the closed final
   checkpoint (five checks, zero skipped). The real launcher's controlled restart then preserves the confirmed payment.
10. Services reset on an isolated copy: refusals, diagnostic snapshot and readable PostgreSQL dump first, wallet
   backups and live DB preserved, and reindex to the same checkpoint. This is distinct from the update, which never resets.

Receipts include `update-recovery-receipt.json`, `update-backup-identity.txt`, `balances-update-backup.txt`,
`installed-update-receipt.json`, `processes-before-update.json`, `processes-after-update.json`,
`checkpoint-before-update.json`, `checkpoint-after-update.json`, `update-oracle.xml`,
`browser-update-receipt.json`, screenshots, exact source hashes and redacted process/service logs.
`== PILOT_INSTALLED_UPDATE_PASS` is emitted only after the different-release update, browser recovery, post-update
payment, independent oracle and launcher restart succeed; `== PILOT REHEARSAL PASS` additionally requires the
remaining isolated reset and final bundle verification. Adding these checks is **not** an executed PASS: record
candidate SHA and successful run ID in the evidence ledger after execution.

This is still a single hosted Linux x86_64 runner with PostgreSQL 16 and loopback networking. It does not qualify
independent human operators/failure domains, the actual private server and SSH accounts, physical ASICs,
long-duration resource performance, deep-history pruning, public bootstrap or propagation, Public Testnet or
Mainnet. Nodes retain A's binary/data format during the Services update; this run does not claim arbitrary node-DB
upgrade/rollback compatibility or interruptions after dependency/schema changes. Private pilot keys and state
never become public launch state. Dumps and credential-bearing configuration stay in the disposable operator
home; evidence contains their identities/hashes, never their contents.

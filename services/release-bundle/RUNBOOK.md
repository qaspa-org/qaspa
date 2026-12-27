# Stage B operator runbook (G9.4 install order, G9.9 operations)

Controlled `pq-devnet-1` pilot or private `pq-testnet-3` qualification profile on one Linux x86_64 host. Not a public Testnet/Mainnet
procedure. Every block marked `<!-- step: NAME -->` is executable as written; the clean-install CI job
(`.github/workflows/services-release-bundle.yml`, `rehearse.sh`) runs those blocks literally, each in a fresh
`bash -euo pipefail`. A human runs them in order in one shell started the same way, `bash --norc -euo pipefail`:
the first failing command then ends that shell and with it the procedure. If you need a command that is not here,
that is a runbook defect: record it (section 15).

**Historical acceptance:** a non-author operator session at the owner's request recorded **PASS with defects**
on 18 December 2026 for bundle `9523acb22b8021a7c5ad03736f8c2b2843100b06`, on native Ubuntu 24.04 x86_64.
The result and deviations are in [`RUNBOOK_PASS.md`](RUNBOOK_PASS.md). This does not qualify the current candidate
or its revised runbook. A repeat by an independent human who has never seen the project is still open.

Responsibilities stay separate: the service operator backs up PostgreSQL and service configuration; each wallet
owner backs up their own wallet. Service recovery never collects wallet backups, seeds or private keys.

G9.9 items -> sections: 1 verify -> §1; 2 install -> §2; 3 configure -> §3; 4 start/stop order -> §4; 5 identity,
readiness, cursor, coverage -> §4.3 `check`; 6 backup -> §6; 7 isolated restore -> §7; 8 resume/rebuild -> §8;
9 node replacement -> §9; 10 wrong chain / incomplete history -> §10; 11 stale views -> §11; 12 incident
preservation -> §12; 13 wallet restore -> §13; 14 post-recovery transaction -> §14; 15 unsupported cases and
escalation -> §15.

## 0. Inputs and prerequisites

Obtained out of band (for example from the build job summary of the qualifying CI run):

| Variable | Meaning |
|---|---|
| `QASPA_BUNDLE_TAR` | path of the downloaded `qaspa-release-bundle.tar` |
| `QASPA_EXPECT_COMMIT` | the qualified source commit |
| `QASPA_EXPECT_SEAL` | SHA-256 of the bundle's `artifact-inputs.sha256` (the trust anchor of the closed file set) |
| `QASPA_HOME` | an empty operator state directory, e.g. `/srv/qaspa` |
| `QASPA_DATABASE_URL` | `postgresql://user:password@127.0.0.1:5432/qaspa`, an empty database owned by that role (secret); percent-encode `"`, `$`, `` ` `` and `\` (written literally into `services.env`). Connect to PostgreSQL directly or through a session-mode pooler, never a transaction-mode pooler (e.g. pgbouncer `pool_mode = transaction`): the indexer's single-writer lock is a session advisory lock. The indexer sets `lock_timeout=30s` and `idle_in_transaction_session_timeout=5min` on its own sessions, overriding any `options` in this URL; either timeout running out is logged and the unit retried, never an exit |
| `QASPA_RESTORE_DATABASE_URL` | same server, a database name that does not exist yet; the role needs `CREATEDB` (secret) |
| `MINER_PAYOUT_ADDRESS` | a covered payout address from a verified backup for the selected profile (only for the demo mining step) |

Host software (not in the bundle): Ubuntu 24.04 x86_64 (glibc), `curl`, `tar`, `sha256sum`, `setsid`, Python 3.11
(indexer, preflight) and 3.10 (Socket.IO, its `Pipfile` pin) with `venv`, `gcc` and `libpq-dev` (Socket.IO builds
`psycopg2`), Node.js 22 with npm, PostgreSQL 15 or newer and its client tools (`psql`, `pg_dump`, `pg_restore`) of the
same major version as the server (backup and restore refuse any other), network access to PyPI and the npm registry
for the locked installs.

<!-- step: prerequisites -->
```bash
python3.11 -c 'import sys, venv; assert sys.version_info[:2] == (3, 11)'
python3.10 -c 'import sys, venv; assert sys.version_info[:2] == (3, 10)'
node --version | grep -q '^v22\.'
npm --version
pg_config --version
gcc --version | head -1
for tool in curl tar sha256sum setsid psql pg_dump pg_restore; do command -v "$tool"; done
test "$(uname -s) $(uname -m)" = "Linux x86_64"
```

## 1. Verify bundle checksums and profile identity

The seal is compared with the out-of-band value first; then every file is checked against it, and the bundled
verifier checks the closed set, Genesis/Chain ID, profile digest, schema range, components and the git tree ids of
the source components. A bundle that fails here is not installed.

<!-- step: fetch -->
```bash
verify_tree() (
    set -euo pipefail
    tree=$1 seal=$2 commit=$3
    [ "$(sha256sum <"$tree/artifact-inputs.sha256" | cut -d' ' -f1)" = "$seal" ] \
        || { echo "bundle trust-anchor mismatch" >&2; exit 1; }
    (cd "$tree" && sha256sum --strict --quiet -c artifact-inputs.sha256) || exit 1
    # closed set before any bundle Python runs: only directories and regular files, each listed in the seal
    other=$(find "$tree" ! -type d ! -type f -print) || exit 1
    [ -z "$other" ] || { echo "not a regular file or directory: $other" >&2; exit 1; }
    unlisted=$(cd "$tree" && { find . -type f ! -path ./artifact-inputs.sha256 -printf '%P\0'
        sed -E 's/^[0-9a-f]{64}  //' artifact-inputs.sha256 artifact-inputs.sha256 | tr '\n' '\0'
    } | LC_ALL=C sort -z | LC_ALL=C uniq -zu | tr '\0' '\n') || exit 1
    [ -z "$unlisted" ] || { echo "unlisted bundle file(s): $unlisted" >&2; exit 1; }
    python3.11 -I -B "$tree/services/release-bundle/release.py" verify --bundle "$tree" --expect-commit "$commit"
)
verify_bundle() (
    set -euo pipefail
    archive=$1 destination=$2 seal=$3 commit=$4
    [ ! -e "$destination" ] || { echo "$destination already exists; nothing extracted" >&2; exit 1; }
    trap 'status=$?; if [ "$status" != 0 ]; then chmod -R u+w "$destination" 2>/dev/null; rm -rf "$destination"
        echo "BUNDLE REJECTED: $archive is not release $commit with seal $seal; nothing installed, stop here" >&2; fi' EXIT
    mkdir -p "$destination" || exit 1
    python3.11 -I - "$archive" "$destination" <<'PY' || exit 1
import os
from pathlib import Path, PurePosixPath
import shutil
import sys
import tarfile

archive, destination = sys.argv[1:]
root = Path(destination).resolve()
# The release workflow emits plain GNU tar. Bound headers (including GNU
# long-name records) before tarfile processes their payloads.
MAX_HEADERS, MAX_PATHS = 16384, 16384
MAX_BYTES, RESERVE = 2 << 30, 512 << 20

class ReleaseHeader(tarfile.TarInfo):
    count = 0

    def _proc_member(self, bundle):
        # tarfile calls this for each raw header, before resolving extensions.
        ReleaseHeader.count += 1
        if ReleaseHeader.count > MAX_HEADERS:
            raise SystemExit("bundle exceeds the tar header limit")
        if self.type == tarfile.GNUTYPE_LONGNAME and 0 < self.size <= 4096:
            pass
        elif self.type in (tarfile.REGTYPE, tarfile.AREGTYPE) and self.size >= 0:
            pass
        elif not (self.isdir() and self.size == 0):
            raise SystemExit(f"unsupported bundle entry: {self.name}")
        return super()._proc_member(bundle)

if not Path(archive).is_file():
    raise SystemExit("bundle archive must be a regular file")
fs = os.statvfs(root)
block = fs.f_frsize
seen, dirs = set(), set()
plan = []
declared = allocated = 0
with tarfile.open(archive, "r:", tarinfo=ReleaseHeader) as bundle:
    for member in bundle:
        name = PurePosixPath(member.name)
        if name.is_absolute() or ".." in name.parts:
            raise SystemExit(f"unsafe bundle path: {member.name}")
        parts = name.parts
        if not parts:
            if member.isdir():
                continue
            raise SystemExit(f"invalid bundle path: {member.name}")
        if parts in seen:
            raise SystemExit(f"duplicate bundle path: {member.name}")
        seen.add(parts)
        if len(parts) > 64:
            raise SystemExit(f"bundle path exceeds the nesting limit: {member.name}")
        depth = len(parts) - (not member.isdir())
        for i in range(1, depth + 1):
            dirs.add(parts[:i])
        if len(dirs) + len(plan) + 1 > MAX_PATHS:
            raise SystemExit("bundle exceeds the filesystem entry limit")
        declared += member.size
        if declared > MAX_BYTES:
            raise SystemExit("bundle exceeds the expanded byte limit")
        allocated += (member.size + block - 1) // block * block
        plan.append((member, root.joinpath(*parts)))

    entries = len(dirs) + len(plan)  # conservative: explicit directories count twice
    if allocated + entries * block + RESERVE > fs.f_bavail * block:
        raise SystemExit("not enough staging space for bundle and 512 MiB reserve")
    if fs.f_files and entries > fs.f_favail:
        raise SystemExit("not enough free inodes to stage bundle")

    for member, target in plan:
        if member.isdir():
            target.mkdir(parents=True, exist_ok=True)
            continue
        target.parent.mkdir(parents=True, exist_ok=True)
        source = bundle.extractfile(member)
        if source is None:
            raise SystemExit(f"missing bundle bytes: {member.name}")
        with source, target.open("xb") as output:
            shutil.copyfileobj(source, output)
        os.chmod(target, 0o755 if member.mode & 0o111 else 0o644)
PY
    verify_tree "$destination" "$seal" "$commit"
)
mkdir -p "$QASPA_HOME"
verify_bundle "$QASPA_BUNDLE_TAR" "$QASPA_HOME/bundle" "$QASPA_EXPECT_SEAL" "$QASPA_EXPECT_COMMIT"
```

`verify_bundle` is the same verified extraction the CI jobs use (and `ops.sh` for updates). It writes only regular
files and directories into the new `$QASPA_HOME/bundle` (no links, no absolute or `..` paths, no duplicates).
Use the uncompressed tar produced by CI. Before copying files, the verifier caps the archive at 16,384 headers,
16,384 filesystem entries (including parent directories), and 2 GiB of file contents. It checks staging space
with a 512 MiB reserve and checks available inodes where reported. It then checks the seal, every file against it,
and that the seal lists every extracted file (an unlisted file, even an
extra Python module beside the verifier, is rejected before any bundle Python runs); only then does it run the bundled
verifier, in isolated mode (`python3.11 -I`). If anything fails it prints `BUNDLE REJECTED`, returns non-zero and
removes `$QASPA_HOME/bundle` again: stop there. No later step can run bundle code without it.

<!-- step: verify -->
```bash
python3.11 -I -B "$QASPA_HOME/bundle/services/release-bundle/release.py" verify --bundle "$QASPA_HOME/bundle" \
    --expect-commit "$QASPA_EXPECT_COMMIT"
python3.11 -c 'import json, sys; m = json.load(open(sys.argv[1])); p = m["profile"]
print("profile", p["name"], "chain_id", p["chain_id"], "genesis", p["genesis_hash"], "schema", m["db_schema"]["version"])
for c in m["components"]: print(" ", c["name"], c["kind"], c.get("git_tree", ""))
for l in m["limitations"]: print("  limitation:", l)' "$QASPA_HOME/bundle/release-manifest.json"
chmod -R a-w "$QASPA_HOME/bundle"
```

The bundle stays read-only from here on; re-running `verify` at any time must still pass. The first line of
`install` below records which release this bundle is in `$QASPA_HOME/bundle.installed` (seal, commit, time), only
when the bundle's own seal and commit are the expected ones; `verify_installed` (ops.sh) later checks the installed
bundle in place against it, with the same checks as `verify_bundle`.

## 2. Install supported artifacts

Binaries run from the bundle (`built-cli/`, `services/bin/api`); the indexer and Socket.IO run from the bundled
source trees with their own virtual environments; the Explorer server runs from a copy with its locked production
dependencies.

<!-- step: install -->
```bash
. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"
record_installed "$QASPA_EXPECT_SEAL" "$QASPA_EXPECT_COMMIT"   # bundle.installed: which release this bundle is
mkdir -p "$RUN" "$LOGS" "$BACKUPS"
python3.11 -m venv "$QASPA_HOME/venv-indexer"
"$QASPA_HOME/venv-indexer/bin/pip" install --quiet --no-cache-dir -r "$B/services/indexer/requirements.txt"
python3.10 -m venv "$QASPA_HOME/venv-socket"
"$QASPA_HOME/venv-socket/bin/pip" install --quiet --no-cache-dir --require-hashes -r "$B/services/socket/requirements.txt"
cp -R "$B/services/explorer" "$QASPA_HOME/explorer"
chmod -R u+w "$QASPA_HOME/explorer"
(cd "$QASPA_HOME/explorer" && npm ci --omit=dev --no-audit --no-fund)
# every shared library of every bundled executable resolves on this host (the Rust indexer links libssl.so.3)
for bin in built-cli/kaspad built-cli/kaspa-cli built-cli/miner-agent built-cli/stratum-bridge services/bin/api \
    services/bin/qaspa-indexer; do
    [ -f "$B/$bin" ] || { echo "$bin: not in the bundle" >&2; exit 1; }
    libs=$(ldd "$B/$bin" 2>&1) || true   # ldd fails on a static executable ("not a dynamic executable")
    if grep 'not found' <<<"$libs"; then echo "$bin: a shared library is missing on this host" >&2; exit 1; fi
done
```

## 3. Configure node, RPC, PostgreSQL and services

Build or generate a private qualification bundle with `release.py build --profile pq-testnet-3 --repo ROOT --bundle DIR`
or the same selection on `generate`. Confirm with `release.py verify --profile pq-testnet-3 --repo ROOT --bundle DIR`.
Omitting the build selection retains the pilot. Always use a fresh home and empty dedicated database for qualification.
The sealed genesis selects `NODE_ARGS` and the pilot or qualification environment template. Testnet3 starts a second
loopback peer for synchronization. Both nodes remain private. Its gRPC, Borsh and P2P ports are 26213, 27213 and 26413.
The companion uses 26214 and 26414. Never use pilot data or root recovery on this profile.

Keep every qualification listener on loopback. The unsynced-mining override below is for private startup only.

<!-- step: configure -->
```bash
. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"
umask 077
env=$(with_database_url "$B/services/release-bundle/${ENV_TEMPLATE:?missing sealed genesis}" "$QASPA_DATABASE_URL") || exit 1
printf '%s\n' "$env" >"$QASPA_HOME/services.env"
chmod 600 "$QASPA_HOME/services.env"
cp "$QASPA_HOME/services.env" "$BACKUPS/services.env.initial"
"$PY_INDEXER" -B "$B/services/release-bundle/preflight.py" --bundle "$B" --env "$QASPA_HOME/services.env" \
    --allow-dev-override unsynced-mining --static-only -- "${NODE_ARGS[@]}"
```

`PREFLIGHT=STATIC_OK` only means the configuration is consistent; it is not readiness.

## 4. Start and stop components in order

Start order (G9.4): verified bundle and configuration -> node -> synced node with declared history -> PostgreSQL
schema and indexer -> readiness and cursor -> API and Socket.IO -> Explorer -> wallets, each against its own node.
A wallet that talks to the node directly needs neither the indexer nor the Explorer.

### 4.1 Node

<!-- step: start-node -->
```bash
. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"
"$PY_INDEXER" -B "$B/services/release-bundle/preflight.py" --bundle "$B" --env "$QASPA_HOME/services.env" \
    --allow-dev-override unsynced-mining --static-only -- "${NODE_ARGS[@]}"
start_service kaspad "$QASPA_HOME" "$B/built-cli/kaspad" "${NODE_ARGS[@]}"
if [[ "$BUNDLE_PROFILE" == pq-testnet-3 && $(service_state companion) != running ]]; then
    start_service companion "$QASPA_HOME" "$B/built-cli/kaspad" "$NODE_FLAG" --utxoindex --disable-upnp --nodnsseed \
        --appdir="$QASPA_HOME/companion" --rpclisten=127.0.0.1:26214 --listen=127.0.0.1:26414 --connect="$NODE_P2P"
fi
wait_until 120 "node gRPC on $NODE_RPC" node_dag
node_dag
```

Live preflight: node identity (the chain id, Genesis and payment contract the node reports in `getServerInfo`, which
still holds after the node prunes the Genesis block), PostgreSQL reachability and schema, stored index identity and
cursor, and, for an empty database, that the node still has history from Genesis. It is read-only and must pass
before the first migration.

<!-- step: preflight -->
```bash
. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"
"$PY_INDEXER" -B "$B/services/release-bundle/preflight.py" --bundle "$B" --env "$QASPA_HOME/services.env" \
    --allow-dev-override unsynced-mining -- "${NODE_ARGS[@]}"
```

Demo only: produce blocks with real PoW. On a multi-node network the node syncs from its peers instead.

<!-- step: mine -->
```bash
. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"
mine_args=()
if [[ -n "${MINE_STOP_DAA:-}" ]]; then mine_args+=(--stop-at-daa "$MINE_STOP_DAA"); fi
timeout "${MINE_SECONDS:-60}" "$B/built-cli/miner-agent" "${mine_args[@]}" --node-url "grpc://$NODE_RPC" \
    --payout-address "$MINER_PAYOUT_ADDRESS" --threads "${MINE_THREADS:-2}" --target-bps "$MINER_BPS" --stats-port 0 >>"$LOGS/miner.log" 2>&1 \
    || [ $? = 124 ]
dag=$(node_dag)
echo "$dag"
if [[ -n "${MINE_STOP_DAA:-}" ]]; then
    read -r _ _ current_daa _ <<< "$dag"
    if ((current_daa < MINE_STOP_DAA)); then
        echo "Mining ended at DAA $current_daa before target $MINE_STOP_DAA" >&2
        exit 1
    fi
fi
```

### 4.2 PostgreSQL schema and indexer

<!-- step: migrate -->
```bash
. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"
load_services_env
MIGRATIONS_DIR="$B/services/migrations" "$B/services/bin/api" migrate
pg psql -tAc 'SELECT max(version_id) FROM goose_db_version WHERE is_applied'
```

<!-- step: start-indexer -->
```bash
. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"
load_services_env
start_service indexer "$B/services/indexer" "$B/services/bin/qaspa-indexer" --log-no-color
wait_until 60 "indexer genesis check" grep -q 'Node has the expected genesis' "$LOGS/indexer.log"
```

<!-- step: wait-indexed -->
```bash
. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"
load_services_env
(cd "$B/services/indexer" && INDEXER_LIVE_RPC=$NODE_RPC "$PY_INDEXER" -c \
    'from tests import live_check; live_check.wait_caught_up(timeout=900)')
echo "indexer cursor is the node sink"
```

### 4.3 API, readiness, Socket.IO and Explorer

<!-- step: start-api -->
```bash
. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"
load_services_env
start_service api "$QASPA_HOME" "$B/services/bin/api"
wait_until 60 "API /ping" curl -fsS "$API_URL/ping"
```

#### Check identity, readiness, cursor and coverage

`/ready` is `ready` only for the expected chain, a Genesis-anchored history, a stored cursor and a node within the
lag bound. The cursor must be the node's own selected-chain sink while no new blocks arrive.

<!-- step: check -->
```bash
. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"
load_services_env
wait_until 120 "API /ready" curl -fsS "$API_URL/ready"
curl -fsS "$API_URL/ready" | tee "$LOGS/ready.json"; echo
cursor=$("$PY_INDEXER" -c 'import json, sys; r = json.load(open(sys.argv[1])); c = r["coverage"]
assert r["status"] == "ready" and c["history_from_genesis"] is True, r
assert c["history_start_hash"] == sys.argv[2], ("wrong chain", c)
print(c["cursor"])' "$LOGS/ready.json" "$EXPECTED_GENESIS_HASH")
(cd "$B/services/indexer" && INDEXER_LIVE_RPC=$NODE_RPC "$PY_INDEXER" -c \
    'import sys; from tests.live_check import cursor_is_sink; sys.exit(0 if cursor_is_sink(sys.argv[1]) else 1)' "$cursor")
echo "ready; cursor $cursor is the node sink; $(node_dag)"
```

<!-- step: start-socket -->
```bash
. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"
load_services_env
start_service socket "$B/services/socket" env -u SQL_URI -u DATABASE_URL KASPAD_HOST_1="$NODE_RPC" \
    ADDRESS_PROFILE="${ADDRESS_PROFILE:?}" EXPECTED_GENESIS_HASH="${EXPECTED_GENESIS_HASH:?}" EXPECTED_NETWORK_NAME="${EXPECTED_NETWORK_NAME:?}" \
    "$QASPA_HOME/venv-socket/bin/gunicorn" -b "$SOCKET_HOST:$SOCKET_PORT" -w 1 -k uvicorn.workers.UvicornWorker \
    main:app --timeout 120
wait_until 60 "Socket.IO server" curl -fsS "http://$SOCKET_HOST:$SOCKET_PORT/ready"
```

<!-- step: start-explorer -->
```bash
. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"
start_service explorer "$QASPA_HOME/explorer" env HOST="$EXPLORER_HOST" PORT="$EXPLORER_PORT" \
    "$QASPA_HOME/explorer/node_modules/.bin/react-router-serve" build/server/index.js
wait_until 60 "Explorer" curl -fsS "http://$EXPLORER_HOST:$EXPLORER_PORT/"
grep -rlq "$API_URL" "$QASPA_HOME/explorer/build/client" || { echo "Explorer build does not target $API_URL" >&2; exit 1; }
echo "Explorer on http://$EXPLORER_HOST:$EXPLORER_PORT/ (API $API_URL): open it and compare the latest block with the check step"
```

### 4.4 Wallet, directly against the node

The wallet CLI connects to the node's wRPC Borsh endpoint; the indexer, API and Explorer may be down. Run it
interactively with your own wallet home (outside `$QASPA_HOME`). For private qualification use
`network testnet-3` and `connect ws://127.0.0.1:27213`. The example below uses the pilot.

```text
$B/built-cli/kaspa-cli          # needs a terminal (TTY); with piped input it exits with "No such device or address"
$ network devnet
$ connect ws://127.0.0.1:17610
$ rpc get-block-dag-info          # block_count / sink / pruning_point_hash match node_dag
$ rpc get-block <EXPECTED_GENESIS_HASH> false
$ exit
```

The `pq` wallet commands exist only in a `kaspa-cli` built from a commit that contains the Wallet module (see the
manifest limitations).

### 4.5 Stop order

Reverse of the start order. Stopping the node first would make the services report `not_ready`, which is correct
but noisy. The Explorer server (`react-router-serve` 7.11) closes its listener on SIGTERM but its process can stay
alive (observed > 120 s in CI); it holds no state, so it alone is escalated to SIGKILL after 15 s.

<!-- step: stop -->
```bash
. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"
stop_service explorer 15 kill
for s in socket api indexer companion kaspad; do stop_service "$s" 120; done
```

## 6. Back up PostgreSQL and configuration

Custom-format dump of the service database plus the service configuration and the `/ready` coverage at that
moment. The indexer may keep running: `pg_dump` takes one consistent snapshot, and the cursor is stored in the same
transactions as the rows it covers. The identity receipt (network, history start, cursor) is read from the dump
itself, not from the live database, so it names the checkpoint of that snapshot even while acceptance advances.

<!-- step: backup -->
```bash
. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"
load_services_env
umask 077
stamp=$(date -u +%Y%m%dT%H%M%SZ)
pg_tools_match "$DATABASE_URL" || exit 1   # pg_dump/pg_restore of the server's major version; nothing written
pg pg_dump --format=custom --file="$BACKUPS/qaspa-$stamp.dump"
cp "$QASPA_HOME/services.env" "$BACKUPS/services-$stamp.env"
curl -sS "$API_URL/ready" >"$BACKUPS/ready-$stamp.json" || true
pg_restore --data-only --table=vars --file=- "$BACKUPS/qaspa-$stamp.dump" | awk -F'\t' '
    /^COPY [^ ]*vars \(key, value\) FROM stdin;$/ { inside = 1; next }
    inside && $0 == "\\." { inside = 0; next }
    inside && $2 != "\\N" && $1 ~ /^(network_name|history_start_hash|history_from_genesis|vspc_last_start_hash)$/ {
        print $1 "=" $2 }' | LC_ALL=C sort >"$BACKUPS/identity-$stamp.txt"
test -s "$BACKUPS/identity-$stamp.txt"
ln -sfn "qaspa-$stamp.dump" "$BACKUPS/latest.dump"
ln -sfn "identity-$stamp.txt" "$BACKUPS/latest-identity.txt"
ls -l "$BACKUPS"
```

## 7. Restore to an isolated database

Never restore over the live database, and only with `pg_restore` of the server's major version. The restored copy is
checked by the same preflight (schema, chain identity, the node knows its cursor) before anything writes to it.

<!-- step: restore -->
```bash
. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"
load_services_env
# the database name of the URL, as libpq reads it; the URL goes through the environment, not argv
restore_db=$(QASPA_PG_URL_ENV=QASPA_RESTORE_DATABASE_URL pg_dbname) || exit 1
[ -n "$restore_db" ] || { echo "QASPA_RESTORE_DATABASE_URL names no database; nothing created" >&2; exit 1; }
pg_tools_match "$DATABASE_URL" || exit 1   # the restore target's server; nothing created
pg psql -X -v ON_ERROR_STOP=1 -v restore_db="$restore_db" <<<'CREATE DATABASE :"restore_db"'
# pg_restore needs --dbname to restore rather than print SQL; a conninfo without dbname takes every connection field,
# the database included, from the environment pg built from QASPA_RESTORE_DATABASE_URL
QASPA_PG_URL_ENV=QASPA_RESTORE_DATABASE_URL pg pg_restore --exit-on-error --no-owner \
    --dbname=application_name=qaspa-restore "$BACKUPS/latest.dump"
QASPA_PG_URL_ENV=QASPA_RESTORE_DATABASE_URL pg psql -tAc "SELECT key || '=' || value FROM vars WHERE key IN
    ('network_name', 'history_start_hash', 'history_from_genesis', 'vspc_last_start_hash') AND value IS NOT NULL" \
    | LC_ALL=C sort | diff - "$BACKUPS/latest-identity.txt"
umask 077
env=$(with_database_url "$QASPA_HOME/services.env" "$QASPA_RESTORE_DATABASE_URL") || exit 1
printf '%s\n' "$env" >"$QASPA_HOME/services.restore.env"
"$PY_INDEXER" -B "$B/services/release-bundle/preflight.py" --bundle "$B" --env "$QASPA_HOME/services.restore.env" \
    --allow-dev-override unsynced-mining -- "${NODE_ARGS[@]}"
```

## 8. Resume or rebuild the index

Supported paths only:

- **Resume** the restored database: point the indexer at it and let it continue from its stored cursor. It refuses
  a node of another chain or one that no longer knows the cursor.
- **Rebuild**: an empty database, `migrate`, then a clean backfill from Genesis (section 4.2). Never edit `vars` or
  delete rows by hand to "fix" a cursor.

<!-- step: resume-restored -->
```bash
. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"
set -a; . "$QASPA_HOME/services.restore.env"; set +a
start_service indexer-restored "$B/services/indexer" "$B/services/bin/qaspa-indexer" --log-no-color
(cd "$B/services/indexer" && INDEXER_LIVE_RPC=$NODE_RPC "$PY_INDEXER" -c \
    'from tests import live_check; live_check.wait_caught_up(timeout=600)')
stop_service indexer-restored
echo "restored index resumed to the node sink"
```

To make the restored database the live one: stop `api` and `indexer`, replace `services.env` with
`services.restore.env`, then run `preflight`, `start-indexer`, `wait-indexed`, `start-api`, `check`.

## 9. Replace an unavailable node/RPC source

1. Keep the old node's appdir and logs (section 12).
2. Start a replacement node of the same profile: either a new `--appdir` that syncs from a healthy same-chain peer
   (`--connect=<peer p2p>`), or a copy of a stopped node's appdir. Same `NODE_ARGS`, new appdir.
3. Point `KASPAD_HOST_1` and `KASPAD_RPC_ADDRESS` at it (or add it as `KASPAD_HOST_2`), run `preflight`. The
   preflight refuses another Genesis, a network mismatch between configured nodes, and a node that does not know
   the stored cursor.
4. Restart `indexer`, then `api`, `socket`; run `check`.

`wait-indexed`, `check` and `resume-restored` do not read `services.env`: they use
`NODE_RPC` from `ops.sh` (`127.0.0.1:16610` on the pilot or `127.0.0.1:26213` on Testnet3). Keep the replacement on that same loopback RPC port (stop the old node
first), or, if it must listen elsewhere, add `NODE_RPC=<host:port>` right after the `. ops.sh` line of each of those
steps. Otherwise Socket.IO follows the old endpoint and `check` compares the cursor with a node that is gone.

A node that was killed abruptly restarts on its own appdir with `start-node`; the indexer and API reconnect by
themselves. Run `wait-indexed` and `check` afterwards.

## 10. Wrong-chain and incomplete-history errors

| Message | Meaning | Action |
|---|---|---|
| preflight `2:`/`3:` Genesis, indexer `not on the expected chain` | the node serves another chain | stop; fix `KASPAD_HOST_n`/node flags; never change `EXPECTED_GENESIS_HASH` to match a node |
| preflight `3: node reports no PQ chain identity`, `/ready` `node_chain: unverified` | the node binary predates the PQ identity in `getServerInfo` | run the node binary of this bundle |
| indexer `not on the indexed chain`, preflight `5: index belongs to network` | the database was built for another network | use the right database, or rebuild into an empty one |
| preflight `10: source history starts at ...` / `/ready` `incomplete_history` | the node is pruned past Genesis; a full-history view is impossible from it | use an archive node that retains Genesis, or accept that this view is not served |
| preflight `5: source does not know the index cursor` | the node lacks the block the index stopped at | let it sync further, or use another same-chain node, or rebuild |
| preflight `4: PostgreSQL schema N is not M` | the database is older/newer than this bundle | older: the upgrade (PILOT.md: check, prepare, apply; while an operation is open, its `recover`); newer: use the matching bundle |

## 11. Diagnose stale API/Socket/Explorer views

Start with `doctor`: one verdict, and for every check that is not ok what was seen, the next action and the section
of this runbook. It runs as the owner of `QASPA_HOME` (it refuses root), reads no credentials and changes nothing.
Exit 0 ok, 10 warn, 11 fail, 12 incomplete (something could not be observed).

<!-- step: doctor -->
```bash
. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"
python3.11 -I -B "$B/services/release-bundle/doctor.py" --home "$QASPA_HOME" --layout runbook -- "$NODE_RPC"
```

1. `check` step. `not_ready` with `freshness: stale` -> the indexer lags: inspect `$LOGS/indexer.log`, then
   `wait-indexed`. `node_chain: unverified` -> the API cannot verify its node. `index_progress` -> the indexer has
   not stored a cursor yet.
2. Socket.IO only sends hints; the Explorer refetches from the API. A browser that missed events shows the right
   state after a reload. If it does not, compare the API answer for the same address with `node_dag` first.
3. Restart order for a stuck view: `stop_service socket; start-socket`, then reload the Explorer.

## 12. Preserve logs and database state during an incident

Before restarting anything that misbehaves:

```bash
. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"
incident=$QASPA_HOME/incident-$(date -u +%Y%m%dT%H%M%SZ); mkdir -p "$incident"
cp -a "$LOGS" "$incident/logs"; cp -a "$RUN" "$incident/run"
curl -sS "$API_URL/ready" >"$incident/ready.json" || true
node_dag >"$incident/node-dag.txt" 2>&1 || true
# then the `backup` step; keep the node appdir untouched (copy it only while kaspad is stopped)
```

## 13. Restore a wallet from its independently managed backup

The wallet owner, not the service operator, restores into a clean wallet profile from their own backup using the
wallet's documented restore procedure (Wallet `pq` CLI), connected directly to a node of this profile
(section 4.4). The operator never receives the backup file, the password or the seed.

Before the post-recovery payment, the owner checks for an available covered Change key. If none remains,
use `pq keys generate` to create enough change keys, then `pq backup export`, `pq backup verify` and
`pq backup custody` for that batch before sending. Preserve the restored profile and its original keys/backups.
An observed balance alone does not establish that another payment can be created.

## 14. Verify a real post-recovery transaction before declaring service restored

After any recovery: the wallet owner sends a real PQ payment from a recovered output through the ordinary wallet
path; the operator confirms the same transaction id, outpoint and amount on the node, in `/ready`-checked REST
(`$API_URL/transactions/<txid>`, `$API_URL/addresses/<address>/balance`) and in the Explorer. Until then the
service is not declared restored. (Automated equivalent: the integrated scenario's final payment p3; see
`EVIDENCE.md`.)

## 15. Unsupported recovery cases and escalation

Unsupported here: automatic node failover, a pruned node as the source of a full-history index, restoring a dump into
the live database, editing `vars`, schema downgrades other than an upgrade's own rollback, multi-host layouts, public
RPC exposure, mixing bundles of different commits. A services upgrade across a schema change (PILOT.md, upgrade) is
taken back only by its own tool, `$QASPA_HOME/upgrades/<op>/tool/upgrade.py`, whatever bundle is installed:
`recover <op>` before `DONE`, `rollback <op>` after it while its window is open (the earliest of 24 hours, the nodes keeping the
history after the copy's cursor, and the previous indexer's catch-up). Outside the window there is only the forward
path: a fixed candidate, upgraded again. Restoring the pre-upgrade dump does not help there: the nodes no longer serve
the history after it. Never rename or drop the `__prev_`/`__failed_` databases by hand. Record every deviation and
missing step with the time, the exact command and output, and the bundle commit, and escalate to the Services owner (the
Network Recovery release-goal owner listed in `docs/product/execution/NETWORK_RECOVERY_RELEASE_GOAL.md` §4). A step that
had to be improvised is a runbook defect.

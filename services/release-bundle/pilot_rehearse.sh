#!/usr/bin/env bash
# Installed compatible A->B rehearsal. The current sealed harness runs the RUNBOOK/PILOT steps literally,
# installs a separately sealed predecessor A, uses the real testnet/pilot/pilot.py node/miner launcher against
# retained external A binaries, then updates Services to B while all three nodes and two miners keep running.
# Ordinary restart, host-crash simulation, wallet recovery and instance-scoped reset remain covered.
# Runtime Services and CLI are always installed bundle artifacts; the checkout supplies only the actual launcher,
# RPC observers and locked Playwright dependencies. No source application server is substituted for a bundle.
# Required env: QASPA_HOME, QASPA_BUNDLE_TAR/EXPECT_COMMIT/EXPECT_SEAL (A), NEW_BUNDLE_TAR/COMMIT/SEAL (B),
# QASPA_DATABASE_URL, EVIDENCE_DIR, PILOT_SOURCE_REPO, MINER_PAYOUT_ADDRESS, MINER_SECOND_PAYOUT_ADDRESS.
# Optional PG_CONTAINER identifies only this job's disposable PostgreSQL; PILOT_MINE_SECONDS defaults to 180.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
runbook=$here/RUNBOOK.md
unset PYTHONOPTIMIZE
: "${NEW_BUNDLE_TAR:?}" "${NEW_COMMIT:?}" "${NEW_SEAL:?}" "${PILOT_SOURCE_REPO:?}"
# PILOT_FRESH_ONLY=1: A is B itself, a fresh pilot of one consistent release; the A-to-B update is not run (its
# predecessor serves another admission contract, whose node directories this release refuses by design)
[ -n "${PILOT_FRESH_ONLY:-}" ] || [ "$NEW_COMMIT" != "${QASPA_EXPECT_COMMIT:?}" ] \
    || { echo "A and B must be different source revisions" >&2; exit 1; }
export PILOT_BINARY_DIR=$QASPA_HOME/node-bin/${QASPA_EXPECT_COMMIT:?}
NODE_BIN=$PILOT_BINARY_DIR   # where the PILOT.md node-bin step places this release
: "${QASPA_HOME:?}" "${EVIDENCE_DIR:?}" "${QASPA_DATABASE_URL:?}"
mkdir -p "$EVIDENCE_DIR"
ev=$(cd "$EVIDENCE_DIR" && pwd)
: >"$ev/steps.tsv"
: >"$ev/cadence.tsv"
COPY=$QASPA_HOME-copy
WS=$(mktemp -d)   # wallet homes and backups: participants' own state, never under QASPA_HOME
t_start=$(date +%s)


# Captured command output stays private until every requested file has been read and checked.
# A secret match and a scanner/I/O failure both refuse publication without echoing the input; only the file and the kind
# of failure are named.
check_captured_output() {
    local output=none
    if [[ $1 == --print ]]; then output=$2; shift 2; fi
    if W_URL=${MAIN_URL:-$QASPA_DATABASE_URL} W_ORIGINAL=$QASPA_DATABASE_URL python3.11 -I - "$output" "$@" <<'PY_CAPTURED'
import os, stat, sys, urllib.parse
from pathlib import Path
needles = set()
for url in (os.environ["W_URL"], os.environ["W_ORIGINAL"]):
    parsed = urllib.parse.urlsplit(url)
    needles.add(url.encode())
    passwords = [parsed.password or ""]
    for field in parsed.query.split("&"):
        key, _, value = field.partition("=")
        if urllib.parse.unquote(key).lower() == "password":
            passwords.append(value)
    for password in passwords:
        if password:
            needles.update((password.encode(), urllib.parse.unquote(password).encode()))
current = None
def refused(kind, error, trace):
    print(f"{current or 'database URL'}: {'holds the database URL or password' if kind is ValueError and current else kind.__name__}",
          file=sys.stderr)
sys.excepthook = refused   # never a traceback: it could quote the input
def check(path):
    global current
    current = path
    mode = path.stat().st_mode
    if stat.S_ISDIR(mode):
        for child in path.iterdir():
            check(child)
    elif stat.S_ISREG(mode):
        data = path.read_bytes()
        if any(needle in data for needle in needles):
            raise ValueError("secret in captured output")
        return data
    else:
        raise OSError("not a regular file")
output, *paths = sys.argv[1:]
if output == "none":
    for name in paths:
        check(Path(name))
else:
    # Publish the exact bytes checked, even if the file is replaced after the scan.
    lines = check(Path(paths[0])).splitlines(keepends=True)
    for line in (lines if output == "all" else lines[-int(output):]):
        sys.stdout.buffer.write((b"   " if output == "all" else b"     ") + line)
PY_CAPTURED
    then
        return 0
    fi
    echo "captured output secret check failed; output withheld" >&2
    return 1
}
print_captured_output() { # FILE [LINES]: a refused file also leaves the evidence directory, which CI publishes on failure
    check_captured_output --print "${2:-all}" "$1" || { rm -f -- "$1"; return 1; }
}

extract_step() { # name document output: shared literal extraction, including the one interrupted update attempt
    local name=$1 doc=$2 file=$3
    awk -v marker="<!-- step: $name -->" '
        $0 == marker { found++; armed = 1; next }
        armed && /^```bash$/ { inside = 1; armed = 0; next }
        inside && /^```$/ { inside = 0; next }
        inside { print }
        END { if (found != 1) exit 3 }' "$doc" >"$file" || { echo "$(basename "$doc") has no single step $name" >&2; exit 1; }
}
step() { # name [document]: the exact block of RUNBOOK.md (or PILOT.md), in a fresh bash -euo pipefail (as rehearse.sh)
    local name=$1 doc=${2:-$runbook} file="$ev/step-$1.sh"
    extract_step "$name" "$doc" "$file"
    echo "== $(basename "$doc" .md) step: $name"
    bash -euo pipefail "$file" 2>&1 | sed 's/^/   /'
}
phase() { printf '%s\t%s\n' "$1" "$(($(date +%s) - t_start))" | tee -a "$ev/steps.tsv"; }
env_of() { QASPA_HOME=$1; . "$1/bundle/services/release-bundle/ops.sh"; . "$1/pilot.env"; }  # call in a subshell
P() { QASPA_HOME=${HOME_OF:-$QASPA_HOME} bash "$QASPA_HOME/bundle/services/release-bundle/pilot.sh" "$@" 2>&1 | sed 's/^/   /'; }
H() { bash "$here/pilot_harness.sh" "$@"; }
D() { # EXPECTED LABEL: `pilot.sh doctor --json` at a known state must give that verdict (doctor plan §6)
    local out code verdict
    set +e; out=$(bash "$QASPA_HOME/bundle/services/release-bundle/pilot.sh" doctor --json); code=$?; set -e
    printf '%s\n' "$out" >"$ev/doctor-$2.json"
    verdict=$(python3 -c 'import json, sys; print(json.loads(sys.stdin.read())["verdict"])' <<<"$out")
    echo "   doctor $2: $verdict (exit $code)"
    [ "$verdict" = "$1" ] && return 0
    python3 -c 'import json, sys
for c in json.loads(sys.stdin.read())["checks"]:
    if c["status"] != "ok": print("   ", c["id"], c["status"], c["reason"])' <<<"$out" >&2
    echo "doctor $2: expected $1, got $verdict" >&2
    return 1
}
blocks() { (env_of "$QASPA_HOME"; NODE_RPC=$PILOT_NODE1_RPC; node_dag | awk '{print $2}'); }
wallet() {
    (env_of "$QASPA_HOME"; load_services_env
     KASPA_CLI="$B/built-cli/kaspa-cli" NODE_RPC=$PILOT_NODE1_RPC NODE_BORSH=$PILOT_NODE1_BORSH \
         OWNER_BORSH=$PILOT_NODE1_BORSH ARTEM_BORSH=$PILOT_NODE2_BORSH API_URL=$API_URL \
         PYTHONPATH="$B/services/indexer" "$PY_INDEXER" -B "$here/pilot_wallet.py" "$WS" "$@") \
        2>&1 | tee -a "$ev/wallet.txt" | sed 's/^/   /'
}
wait_sink() { # home: with the miner stopped, that instance's cursor is node 1's sink
    (env_of "$1"; load_services_env
     cd "$B/services/indexer" && INDEXER_LIVE_RPC=$PILOT_NODE1_RPC "$PY_INDEXER" -c \
         'from tests import live_check; live_check.wait_caught_up(timeout=900)')
}
status_clean() { # pilot.sh status of the live instance names no process that runs from inside the Services bundle
    local out
    out=$(bash "$QASPA_HOME/bundle/services/release-bundle/pilot.sh" status 2>&1) || true
    sed 's/^/   /' <<<"$out" | tee -a "$ev/status.txt"
    grep -q '^instance ' <<<"$out" || { echo "pilot.sh status printed no process table" >&2; return 1; }
    if grep -F 'from inside the Services bundle' <<<"$out" >&2; then
        echo "pilot.sh status reports a process running from inside the Services bundle" >&2; return 1
    fi
    echo "   STATUS: no process runs from inside the Services bundle"
}
settle() { H miner-stop; H wait-synced 300; wait_sink "${HOME_OF:-$QASPA_HOME}"; }
mine_for() { # seconds: one paced mining window to the owner's payout; records the cadence
    local b0 b1 t0 t1
    b0=$(blocks)
    t0=$(date +%s.%N)
    H miner-start "$payout" "$payout_second"
    sleep "$1"
    H miner-stop
    t1=$(date +%s.%N)
    H wait-synced 300
    b1=$(blocks)
    printf '%s\t%s\t%s\n' "$(awk -v a="$t0" -v b="$t1" 'BEGIN { printf "%.1f", b - a }')" "$b0" "$b1" >>"$ev/cadence.tsv"
    echo "   mined $((b1 - b0)) blocks in $(tail -1 "$ev/cadence.tsv" | cut -f1) s"
    [ "$services_up" = 0 ] || wait_sink "${HOME_OF:-$QASPA_HOME}"
}
confirm_mined() { # name: mine until wallet, node, SQL and REST agree that the payment is accepted
    local i
    for i in 1 2 3 4 5 6; do
        mine_for 30
        wallet confirm "$1" && return 0
        echo "   $1 not yet accepted everywhere (round $i)"
    done
    return 1
}
fingerprint() { # database URL: the index state that must survive restarts and be rebuilt identically by a reset
    psql "$1" -v ON_ERROR_STOP=1 -tA <<'SQL'
SELECT 'cursor ' || value FROM vars WHERE key = 'vspc_last_start_hash';
SELECT 'history ' || string_agg(key || '=' || value, ' ' ORDER BY key) FROM vars
    WHERE key IN ('network_name', 'history_start_hash', 'history_from_genesis');
SELECT 'blocks ' || count(*) || ' ' || md5(coalesce(string_agg(hash, ',' ORDER BY hash), '')) FROM blocks;
SELECT 'transactions ' || count(*) || ' accepted ' || count(*) FILTER (WHERE is_accepted) || ' ' ||
    md5(coalesce(string_agg(transaction_id || ':' || is_accepted || ':' || coalesce(encode(payload, 'hex'), '<null>'),
                             ',' ORDER BY transaction_id), '')) FROM transactions;  -- payload: NULL, empty, bytes distinct
SELECT 'outputs ' || count(*) || ' ' || coalesce(sum(amount), 0) FROM tx_outputs;
SELECT 'utxos ' || count(*) || ' ' || coalesce(sum(amount), 0) || ' ' ||
    md5(coalesce(string_agg(transaction_id || ':' || output_index, ',' ORDER BY transaction_id, output_index), '')) FROM utxos;
SQL
}
backup_hashes() { (cd "$WS" && find . -name '*.wallet' -type f | sort | xargs sha256sum); }
wallet_file_hashes() { # All original wallet/key/backup files, not only exported backups; no secret bytes in evidence.
    python3 - "$WS" <<'PY_WALLET_FILES'
import hashlib, sys
from pathlib import Path
root = Path(sys.argv[1])
files = [p for p in sorted(root.rglob("*")) if p.is_file() and
         p.relative_to(root).as_posix() not in ("demo.json", "transcripts.log")]
assert files
for path in files:
    print(hashlib.sha256(path.read_bytes()).hexdigest(), path.relative_to(root))
PY_WALLET_FILES
}
indexed_balances() { # Exact per-address indexed atomic sums, compared while both databases have no writer.
    psql "$1" -v ON_ERROR_STOP=1 -tA -c \
        "SELECT coalesce(address, '<no-address>'), sum(amount)::text FROM utxos GROUP BY address ORDER BY address"
}
pg_ready() { PGCONNECT_TIMEOUT=3 psql "$QASPA_DATABASE_URL" -tAc 'SELECT 1' >/dev/null 2>&1; }

cleanup() {
    local status=$? h f
    [ -z "${browser_pid:-}" ] || kill "$browser_pid" 2>/dev/null || true
    [ -z "${sampler:-}" ] || kill "$sampler" 2>/dev/null || true   # it holds the job's output pipe open
    [ ! -f "$QASPA_HOME/pilot.json" ] || H nodes-stop >>"$ev/node-cleanup.log" 2>&1 || true
    for h in "$COPY" "$QASPA_HOME"; do
        [ -f "$h/pilot.env" ] || continue
        QASPA_HOME=$h bash "$h/bundle/services/release-bundle/pilot.sh" stop >>"$ev/services-cleanup.log" 2>&1 || true
    done
    sleep 2
    for h in "$QASPA_HOME" "$COPY"; do
        mkdir -p "$ev/logs/$(basename "$h")"
        for f in "$h"/logs/*; do  # service logs only; never services.env; URLs redacted
            [ -f "$f" ] && sed -E 's#://[^/@ ]*@#://<credentials>@#g' "$f" >"$ev/logs/$(basename "$h")/$(basename "$f")"
        done
    done
    if [ -d "$QASPA_HOME/logs" ]; then
        H status >"$ev/pilot-status-final.json" 2>/dev/null || true
    fi
    [ -f "$WS/transcripts.log" ] && cp "$WS/transcripts.log" "$ev/wallet-transcripts.log"
    [ -f "$WS/demo.json" ] && cp "$WS/demo.json" "$ev/wallet-demo.json"
    rm -rf "$WS"
    [ $status = 0 ] || echo "== PILOT REHEARSAL FAILED (exit $status)"
}
trap cleanup EXIT

echo "== install from the verified bundle (RUNBOOK.md, literally)"
python3 -c 'import json, sys; sys.exit(0 if json.load(open(sys.argv[1])).get("wallet_pq") is True else
    "the kaspa-cli of this bundle has no pq wallet; the pilot rehearsal needs it")' "$here/../../release-manifest.json"
step prerequisites
step fetch
step verify
test "$(cat "$here/../../source.txt")" = "$NEW_COMMIT"  # harness B was independently verified by the workflow
[ "$(cat "$QASPA_HOME/bundle/source.txt")" = "$QASPA_EXPECT_COMMIT" ]
python3 - "$QASPA_HOME/bundle/release-manifest.json" "$here/../../release-manifest.json" <<'PY_IDENTITY'
import json, sys
old, new = (json.load(open(path)) for path in sys.argv[1:])
import os
assert old["source"]["commit"] != new["source"]["commit"] or os.environ.get("PILOT_FRESH_ONLY")   # fresh: A is B
assert (old["profile"]["genesis_hash"], old["profile"]["chain_id"]) == (new["profile"]["genesis_hash"], new["profile"]["chain_id"])
# same schema: every db_schema field A declares is B's too; B may add fields A predates (supported_from, migration
# metadata of upgrade plan 3.2) without changing the schema
assert {k: new["db_schema"].get(k) for k in old["db_schema"]} == old["db_schema"], \
    "this rehearsal deliberately exercises same-schema compatible update"
PY_IDENTITY
# A is installed by its own RUNBOOK: an older A predates the bundle.installed record of upgrade plan 3.1
step install "$QASPA_HOME/bundle/services/release-bundle/RUNBOOK.md"
step configure
sed -e 's/^PILOT_INSTANCE=.*/PILOT_INSTANCE=pilot-ci/' \
    -e 's|^PILOT_NODE1_APPDIR=.*|PILOT_NODE1_APPDIR=$QASPA_HOME/node|' \
    -e 's/^PILOT_MINER_THREADS=.*/PILOT_MINER_THREADS=2/' \
    -e 's/^PILOT_HARNESS_RAM_SCALE=.*/PILOT_HARNESS_RAM_SCALE=0.2/' "$QASPA_HOME/bundle/services/release-bundle/pilot.env.example" \
    >"$QASPA_HOME/pilot.env"
P configure
phase installed

echo "== node binaries outside the bundle (PILOT.md node-bin, literally); the harness runs them as binary_dir"
step node-bin "$here/PILOT.md"
(cd "$NODE_BIN" && sha256sum --strict -c SHA256SUMS) | sed 's/^/   /'
test ! -w "$NODE_BIN" && test ! -w "$NODE_BIN/kaspad"
phase node-bin-placed

echo "== real testnet/pilot/pilot.py: three nodes from retained sealed binary_dir"
H nodes-start
H wait-synced 120
H identities nodes >/dev/null
phase nodes-started

services_up=0
payout_second=${MINER_SECOND_PAYOUT_ADDRESS:?}
payout=${MINER_PAYOUT_ADDRESS:?}   # warm-up only: a fresh chain has only an old Genesis, so no node is synced yet
echo "== warm-up mining to the fixture address (nodes become synced)"
mine_for 20
echo "== wallets (node direct, no services needed): owner (node 1) and Artem (node 2), backups recorded"
wallet keys
payout=$(sed -n 's/^PAYOUT=//p' "$ev/wallet.txt")
payout_second=$(sed -n 's/^PAYOUT_SECOND=//p' "$ev/wallet.txt")
[ -n "$payout" ] && [ -n "$payout_second" ] && [ "$payout" != "$payout_second" ]
echo "== real PoW to the owner's covered payout ($(env_of "$QASPA_HOME"; echo "threads $PILOT_MINER_THREADS target-bps $PILOT_MINER_TARGET_BPS"))"
mine_for "${PILOT_MINE_SECONDS:-180}"   # also makes the nodes synced (recent sink): the indexer needs that
phase mined

echo "== pilot.sh start on an empty database"
P start
services_up=1
status_clean
phase services-started
MAIN_URL=$(env_of "$QASPA_HOME"; load_services_env; echo "$DATABASE_URL")
echo "== maturity, then owner -> Artem (p1) and Artem -> owner (p2) through different nodes"
wallet refuse-and-pay
confirm_mined p1
wallet pay-back
confirm_mined p2
phase paid

echo "== ordinary stop/start keeps cursor, rows and balances"
fingerprint "$MAIN_URL" | tee "$ev/fingerprint-before.txt" | sed 's/^/   /'
wallet snapshot "$ev/balances-before.json"
P stop
(env_of "$QASPA_HOME"; for s in indexer api socket explorer; do
     if [ -f "$RUN/$s.pid" ] && kill -0 "$(cat "$RUN/$s.pid")" 2>/dev/null; then echo "$s still runs" >&2; exit 1; fi
 done)
P start
fingerprint "$MAIN_URL" | diff "$ev/fingerprint-before.txt" -
wallet snapshot "$ev/balances-after-stop-start.json"
diff "$ev/balances-before.json" "$ev/balances-after-stop-start.json"
echo "   PRESERVED across stop/start: $(head -1 "$ev/fingerprint-before.txt")"
phase stop-start-preserved

echo "== simulated host restart: SIGKILL every node and service, restart PostgreSQL, start again"
H kill-all
if [ -n "${PG_CONTAINER:-}" ]; then
    docker restart "$PG_CONTAINER" >/dev/null
    echo "   PostgreSQL container restarted"
fi
(. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"; wait_until 120 PostgreSQL pg_ready)
H nodes-start
H wait-synced 300
H identities nodes >/dev/null
P start
status_clean
fingerprint "$MAIN_URL" | diff "$ev/fingerprint-before.txt" -
wallet snapshot "$ev/balances-after-host-restart.json"
diff "$ev/balances-before.json" "$ev/balances-after-host-restart.json"
echo "   PRESERVED across the simulated host restart"
phase host-restart-preserved

echo "== owner restores her wallet from the offline backup into a clean profile; another real payment (p3)"
mine_for 20   # a recent sink again: nodes relay transactions only while nearly synced (sink < ~10 min old)
wallet restore-and-pay
confirm_mined p3
phase restored-and-paid

if [ -z "${PILOT_FRESH_ONLY:-}" ]; then
echo "== interrupt once after candidate placement; recover retained A from its real pre-update backup"
settle
ORIGINAL_URL=$MAIN_URL
wallet_file_hashes >"$ev/wallet-files-before-update.sha256"
H miner-start "$payout" "$payout_second"
H identities >"$ev/processes-before-interruption.json"
extract_step update "$here/PILOT.md" "$ev/step-update-interrupted.sh"
python3 - "$ev/step-update-interrupted.sh" "$ev/interruption-point.txt" <<'PY_INTERRUPT'
import shlex, sys
from pathlib import Path
script, marker = map(Path, sys.argv[1:])
body = script.read_text()
point = '# Candidate placed; dependency changes and Services restart have not begun.\n'
assert body.count(point) == 1
# Kill only the update subshell, after placement and before the first dependency/runtime mutation.
script.write_text(body.replace(point, point + f'echo candidate-placed >{shlex.quote(str(marker))}\n'
                              + 'kill -KILL "$BASHPID"\n'))
PY_INTERRUPT
if bash -euo pipefail "$ev/step-update-interrupted.sh" >"$ev/update-interruption.log" 2>&1; then
    echo "the controlled update interruption did not occur" >&2; exit 1
else
    interruption_status=$?
fi
test "$interruption_status" = 137
grep -Fx candidate-placed "$ev/interruption-point.txt"
test "$(cat "$QASPA_HOME/bundle/source.txt")" = "$NEW_COMMIT"
test ! -e "$QASPA_HOME/bundle.next"
retained=("$QASPA_HOME"/bundle.prev-*/)
test "${#retained[@]}" = 1 && test -d "${retained[0]}"
# placement already recorded the candidate; A's record (if A wrote one) went with A's bundle
grep -qx "seal=$NEW_SEAL" "$QASPA_HOME/bundle.installed"
(env_of "$QASPA_HOME"; for service in indexer api socket explorer; do [ "$(service_state "$service")" = stopped ]; done)
H identities >"$ev/processes-after-interruption.json"
diff "$ev/processes-before-interruption.json" "$ev/processes-after-interruption.json"
pg_restore --list "$QASPA_HOME/backups/latest.dump" >"$ev/update-backup.list"
grep -q 'TABLE DATA public vars' "$ev/update-backup.list"
cp "$QASPA_HOME/backups/latest-identity.txt" "$ev/update-backup-identity.txt"
fingerprint "$ORIGINAL_URL" >"$ev/fingerprint-update-backup.txt"
indexed_balances "$ORIGINAL_URL" >"$ev/balances-update-backup.txt"
test -s "$ev/balances-update-backup.txt"
# Recovery boundary is precisely before dependencies/Explorer/migration; those are still A's retained runtime.
mv "$QASPA_HOME/bundle" "$QASPA_HOME/bundle.interrupted-$NEW_COMMIT"
mv "${retained[0]}" "$QASPA_HOME/bundle"
# each bundle.installed record moves with its bundle, as the rollback step does
mv "$QASPA_HOME/bundle.installed" "$QASPA_HOME/bundle.interrupted-$NEW_COMMIT.installed"
[ ! -e "${retained[0]%/}.installed" ] || mv "${retained[0]%/}.installed" "$QASPA_HOME/bundle.installed"
(env_of "$QASPA_HOME"; ! declare -F verify_installed >/dev/null || verify_installed) | sed 's/^/   /'
test "$(cat "$QASPA_HOME/bundle/source.txt")" = "$QASPA_EXPECT_COMMIT"
export QASPA_RESTORE_DATABASE_URL=${ORIGINAL_URL%/*}/qaspa_pilot_update_recovered
step restore "$QASPA_HOME/bundle/services/release-bundle/RUNBOOK.md"
fingerprint "$QASPA_RESTORE_DATABASE_URL" | diff "$ev/fingerprint-update-backup.txt" -
indexed_balances "$QASPA_RESTORE_DATABASE_URL" | diff "$ev/balances-update-backup.txt" -
wallet_file_hashes | diff "$ev/wallet-files-before-update.sha256" -
# RUNBOOK §8 adoption: retain the original DB and config; point Services at the verified isolated restoration.
(umask 077
 cp -p "$QASPA_HOME/services.env" "$QASPA_HOME/backups/services-before-update-recovery.env"
 cp -p "$QASPA_HOME/services.restore.env" "$QASPA_HOME/services.env")
MAIN_URL=$QASPA_RESTORE_DATABASE_URL
wallet checkpoint "$ev/checkpoint-before-recovery-resume.json"
recovery_log_offset=$(wc -c <"$QASPA_HOME/logs/indexer.log")
P start
H identities >"$ev/processes-after-recovery.json"
diff "$ev/processes-before-interruption.json" "$ev/processes-after-recovery.json"
tail -c +$((recovery_log_offset + 1)) "$QASPA_HOME/logs/indexer.log" >"$ev/indexer-recovery.log"
wallet verify-update "$ev/checkpoint-before-recovery-resume.json" "$ev/indexer-recovery.log" "$ev/checkpoint-after-recovery-resume.json"
wallet_file_hashes | diff "$ev/wallet-files-before-update.sha256" -
python3 - "$ev" "$QASPA_HOME/backups/latest.dump" <<'PY_RECOVERY'
import hashlib, json, sys, uuid
from pathlib import Path
ev, dump = map(Path, sys.argv[1:])
(ev / "update-recovery-receipt.json").write_text(json.dumps(dict(
    result="PASS", epoch=str(uuid.uuid4()), interruption="SIGKILL after candidate placement, before dependencies/restart",
    dump_sha256=hashlib.sha256(dump.read_bytes()).hexdigest(),
    restored_to="qaspa_pilot_update_recovered", exact_cursor_rows_and_balances_restored=True,
    original_database_retained=True, wallet_files_unchanged=True, five_processes_unchanged=True,
    evidence=["update-backup-identity.txt", "fingerprint-update-backup.txt", "balances-update-backup.txt",
              "checkpoint-before-recovery-resume.json", "checkpoint-after-recovery-resume.json",
              "processes-before-interruption.json", "processes-after-recovery.json"]), indent=2))
PY_RECOVERY
phase update-interruption-recovered

echo "== ordinary compatible update A -> B; the same real nodes and miners remain running"
wallet checkpoint "$ev/checkpoint-before-update.json"
indexer_log_offset=$(wc -c <"$QASPA_HOME/logs/indexer.log")
update_epoch=$(python3 -c 'import uuid; print(uuid.uuid4())')
for marker in browser-ready browser-update-complete browser-recovered browser-payment.json; do
    test ! -e "$ev/$marker" || { echo "stale browser evidence: $marker" >&2; exit 1; }
done
node "$here/pilot_browser.mjs" "$PILOT_SOURCE_REPO" "$ev" "$payout" "$update_epoch" "$NEW_COMMIT" >"$ev/browser-update.log" 2>&1 &
browser_pid=$!
(. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"; wait_until 120 "installed Explorer baseline" test -s "$ev/browser-ready")
H identities >"$ev/processes-before-update.json"
diff "$ev/processes-before-interruption.json" "$ev/processes-before-update.json"
H status >"$ev/pilot-status-before-update.json"
status_clean
step update "$here/PILOT.md"
test "$(ls -d "$QASPA_HOME"/bundle.prev-*/ | wc -l)" = 1 && test ! -e "$QASPA_HOME/bundle.next"
# bundle.installed names B; A's record went with its bundle
grep -qx "seal=$NEW_SEAL" "$QASPA_HOME/bundle.installed"
test "$(find "$QASPA_HOME" -maxdepth 1 -name 'bundle.prev-*.installed' | wc -l)" -le 1
(env_of "$QASPA_HOME"; verify_installed) | sed 's/^/   /'
H identities >"$ev/processes-after-update.json"
diff "$ev/processes-before-update.json" "$ev/processes-after-update.json"
H status >"$ev/pilot-status-after-update.json"
test "$(cat "$QASPA_HOME/bundle/source.txt")" = "$NEW_COMMIT"
python3 - "$ev/browser-update-complete" "$update_epoch" "$NEW_COMMIT" <<'PY_UPDATE_EPOCH'
import json, os, sys
from pathlib import Path
path, epoch, candidate = sys.argv[1:]
temporary = Path(path + ".tmp")
temporary.write_text(json.dumps(dict(epoch=epoch, candidate=candidate)))
os.replace(temporary, path)
PY_UPDATE_EPOCH
(. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"; wait_until 300 "same Explorer document and real socket recovered" test -s "$ev/browser-recovered")
H identities | diff "$ev/processes-before-update.json" -
wallet_file_hashes | diff "$ev/wallet-files-before-update.sha256" -
fingerprint "$ORIGINAL_URL" | diff "$ev/fingerprint-update-backup.txt" -
indexed_balances "$ORIGINAL_URL" | diff "$ev/balances-update-backup.txt" -
settle
# The indexer's one new startup must name the retained durable prefix; growing rewards/cursor are expected.
tail -c +$((indexer_log_offset + 1)) "$QASPA_HOME/logs/indexer.log" >"$ev/indexer-update.log"
wallet verify-update "$ev/checkpoint-before-update.json" "$ev/indexer-update.log" "$ev/checkpoint-after-update.json"
for payment in p1 p2 p3; do wallet confirm "$payment"; done
wallet post-update-pay
confirm_mined p4
wallet plan "$ev/payment-plan.jsonl"
python3 - "$WS/demo.json" "$ev/browser-payment.json" "$update_epoch" <<'PY_PAYMENT'
import json, os, sys
from pathlib import Path
payment = json.load(open(sys.argv[1]))["p4"]
payment["update_epoch"] = sys.argv[3]
temporary = Path(sys.argv[2] + ".tmp")
temporary.write_text(json.dumps(payment))
os.replace(temporary, sys.argv[2])
PY_PAYMENT
wait "$browser_pid"
browser_pid=
grep -Fx '== PILOT_BROWSER_UPDATE_PASS' "$ev/browser-update.log"
# Reuse the existing independent node->SQL/REST oracle at a closed checkpoint; no alternative ledger.
(env_of "$QASPA_HOME"; load_services_env
 "$PY_INDEXER" -m pip install --quiet 'pytest>=8,<9'
 cd "$B/services/indexer"
 LIVE_STAGE=installed-update LIVE_PLAN="$ev/payment-plan.jsonl" LIVE_EXPECT=p1=accepted,p2=accepted,p3=accepted,p4=accepted \
 LIVE_NODES=A=127.0.0.1:16610,B=127.0.0.1:16620,C=127.0.0.1:16630 LIVE_COMPARE=B,C \
 LIVE_ADDRESSES="$payout,$payout_second" LIVE_API_URL=$API_URL LIVE_EVIDENCE="$ev" \
 "$PY_INDEXER" -m pytest -q tests/test_live_integrated.py -k 'not socket_hints' --junitxml="$ev/update-oracle.xml") \
  2>&1 | tee "$ev/update-oracle.log"
python3 - "$ev/update-oracle.xml" <<'PY_TESTS'
import sys, xml.etree.ElementTree as ET
root = ET.parse(sys.argv[1]).getroot()
suites = [root] if root.tag == "testsuite" else list(root.iter("testsuite"))
assert sum(int(s.get("tests", 0)) for s in suites) == 5
assert all(int(s.get(key, 0)) == 0 for s in suites for key in ("errors", "failures", "skipped"))
PY_TESTS
status_clean
# doctor runs from B: A may predate `pilot.sh doctor` (doctor plan §6)
D ok after-update   # every check passes (services.db_disk and services.miners not_applicable)
# Exercise the actual launcher's control after update; retained external binaries and chain directories survive.
H nodes-restart
H wait-synced 300
wait_sink "$QASPA_HOME"
H status >"$ev/pilot-status-after-controlled-restart.json"
D ok after-controlled-restart
wallet confirm p4
python3 - "$ev" "$QASPA_EXPECT_COMMIT" "$QASPA_EXPECT_SEAL" "$NEW_COMMIT" "$NEW_SEAL" <<'PY_RECEIPT'
import json, sys
from pathlib import Path
ev, old, old_seal, new, new_seal = sys.argv[1:]
assert old != new and old_seal != new_seal
before = json.load(open(f"{ev}/processes-before-update.json"))
after = json.load(open(f"{ev}/processes-after-update.json"))
assert before == after and len(before) == 5
recovery = json.load(open(f"{ev}/update-recovery-receipt.json"))
browser = json.load(open(f"{ev}/browser-update-receipt.json"))
assert recovery["result"] == browser["result"] == "PASS"
assert recovery["epoch"] != browser["recovered"]["epoch"]
assert browser["recovered"]["candidate"] == new
Path(f"{ev}/installed-update-receipt.json").write_text(json.dumps(dict(
    result="PASS", previous=dict(commit=old, seal_sha256=old_seal), current=dict(commit=new, seal_sha256=new_seal),
    launcher="testnet/pilot/pilot.py", unchanged_processes=sorted(before),
    post_update_payment=json.load(open(f"{ev}/browser-payment.json")),
    evidence=["update-recovery-receipt.json", "checkpoint-before-update.json", "checkpoint-after-update.json", "update-oracle.xml",
              "browser-update-receipt.json", "pilot-status-after-controlled-restart.json"],
    limitations=["single hosted runner; controlled old pq-devnet-1; no public deployment or independent operator"]), indent=2))
PY_RECEIPT
# The installed release is B for all remaining literal verification steps.
export QASPA_EXPECT_COMMIT=$NEW_COMMIT QASPA_EXPECT_SEAL=$NEW_SEAL QASPA_BUNDLE_TAR=$NEW_BUNDLE_TAR
echo "== PILOT_INSTALLED_UPDATE_PASS"
phase update-real-launcher-kept
else
    echo "== PILOT_INSTALLED_UPDATE=NOT_RUN (fresh pilot of one release; no predecessor of the same admission contract)"
    echo "NOT_RUN: installed A-to-B update; the predecessor serves another admission contract" >"$ev/installed-update-not-run.txt"
    phase update-not-run
fi

echo "== upgrade check (PILOT.md upgrade-check, literally) with B as its own candidate: read-only, refuses the same schema"
extract_step upgrade-check "$here/PILOT.md" "$ev/step-upgrade-check.sh"
upgrade_rc=0
NEW_BUNDLE_TAR=$QASPA_BUNDLE_TAR NEW_SEAL=$QASPA_EXPECT_SEAL NEW_COMMIT=$QASPA_EXPECT_COMMIT \
    bash -euo pipefail "$ev/step-upgrade-check.sh" >"$ev/upgrade-check.txt" 2>&1 || upgrade_rc=$?
print_captured_output "$ev/upgrade-check.txt" || exit 1
test "$upgrade_rc" = 1
for line in '^OK +installed ' '^OK +identity ' '^FAIL +schema .*compatible update' '^OK +connection ' '^OK +role ' \
            '^OK +db_properties ' '^OK +names ' '^OK +wal ' '^FAIL +space .*set UPGRADE_PG_DATA_FS' \
            '^OK +service_db ' '^FAIL +readers .*upgrade.readers' '^OK +marker ' '^OK +pg_tools ' '^OK +rename_exchange ' \
            '^UPGRADE_CHECK=FAIL'; do
    grep -Eq "$line" "$ev/upgrade-check.txt" || { echo "upgrade check: no line matching $line" >&2; exit 1; }
done
test ! -e "$QASPA_HOME/bundle.next" && [ -z "$(find "$QASPA_HOME/upgrades" -mindepth 1 -maxdepth 1)" ]
phase upgrade-check-read-only

echo "== services upgrade across a schema change, real services (PILOT.md upgrade-prepare/apply/recover/cleanup, literally)"
base_schema=$(python3.11 -I -B - "$QASPA_HOME/bundle/release-manifest.json" <<'PY_SCHEMA'
import json, sys
schema = json.load(open(sys.argv[1]))["db_schema"]
version = schema["version"]
if any(schema[key] != version for key in ("indexer_writer_max", "api_reader_max")):
    raise SystemExit("rehearsal requires installed binaries whose maximum supported schema is the installed version")
print(version)
PY_SCHEMA
)
candidate_schema=$((base_schema + 1))
echo "   candidate C = B plus synthetic migration $candidate_schema; B's binaries refuse that schema, so C never reaches"
echo "   DONE: the rehearsal covers S0-S5, a kill and its recover, and S6 failing into the automatic return"
cdir=$(mktemp -d)
cp -a "$QASPA_HOME/bundle" "$cdir/tree"
chmod -R u+w "$cdir/tree"
python3.11 -I -B - "$cdir/tree" "$QASPA_EXPECT_COMMIT" "$candidate_schema" <<'PY'
import json, re, sys
from pathlib import Path
tree, commit, next_schema = Path(sys.argv[1]), sys.argv[2], int(sys.argv[3])
sys.path.insert(0, str(tree / "services/release-bundle"))
import release
name = f"{next_schema:03d}_upgrade_rehearsal.sql"
(tree / "services/migrations" / name).write_text(
    '-- qaspa-migration: {"rebuilds": [], "changes": [], "measured": null}\n'
    "-- +goose Up\nCREATE TABLE upgrade_rehearsal (id integer);\n-- +goose Down\nDROP TABLE upgrade_rehearsal;\n")
inputs = release.read_sums(tree / "source-inputs.sha256")
inputs[f"{release.MIGRATIONS}/{name}"] = release.sha256(tree / "services/migrations" / name)
(tree / "source-inputs.sha256").write_text("".join(f"{d}  {p}\n" for p, d in sorted(inputs.items())))
manifest = json.loads((tree / release.MANIFEST).read_text())
schema = manifest["db_schema"]
texts = {int(re.match(r"(\d+)_", p.name)[1]): p.read_text() for p in (tree / "services/migrations").glob("*.sql")}
# Synthetic metadata admits the candidate schema; the unchanged binaries still accept only the installed version.
schema.update(version=next_schema, migrations=len(texts), indexer_writer_max=next_schema, api_reader_max=next_schema,
              **release.migrations_metadata(texts))
for c in manifest["components"]:
    if c["path"] == "services/migrations":
        c["files"] = sorted(c["files"] + [f"services/migrations/{name}"])
(tree / release.MANIFEST).write_text(json.dumps(manifest, indent=2) + "\n")
release.write_sums(tree / release.SEAL, tree, [n for n in release.bundle_files(tree) if n != release.SEAL])
release.verify(tree, expect_commit=commit)
PY
tar -C "$cdir/tree" --sort=name --owner=0 --group=0 --numeric-owner -cf "$cdir/c.tar" .
c_seal=$(sha256sum <"$cdir/tree/artifact-inputs.sha256" | cut -d' ' -f1)
echo "   candidate C: seal $c_seal, schema $candidate_schema, the same commit and Genesis as B"
printf '{"readers": []}\n' >"$QASPA_HOME/upgrade.readers"
printf 'UPGRADE_PG_DATA_FS=/\nUPGRADE_PG_WAL_FS=/\n' >>"$QASPA_HOME/pilot.env"   # the postgres service's data is on /
live_db=${MAIN_URL##*/}
sql() { psql "$MAIN_URL" -v ON_ERROR_STOP=1 -tAc "$1"; }
identity_before=$(sql "SELECT string_agg(key || '=' || value, ' ' ORDER BY key) FROM vars
    WHERE key IN ('network_name', 'history_start_hash', 'history_from_genesis')")
blocks_before=$(sql 'SELECT count(*) FROM blocks')
upgrade_step() { # name [VAR=value...]: a literal PILOT.md upgrade step; prints its exit code
    local name=$1 rc=0
    shift
    local log
    log=$ev/upgrade-$name-$(date +%s%N).txt
    extract_step "upgrade-$name" "$here/PILOT.md" "$ev/step-upgrade-$name.sh"
    env QASPA_REHEARSAL_UPGRADE=1 NEW_BUNDLE_TAR="$cdir/c.tar" NEW_SEAL="$c_seal" NEW_COMMIT="$QASPA_EXPECT_COMMIT" "$@" \
        bash -euo pipefail "$ev/step-upgrade-$name.sh" >"$log" 2>&1 || rc=$?
    print_captured_output "$log" 8 >&2 || return 1
    echo "   upgrade-$name -> exit $rc" >&2
    echo "$rc"
}
op_state() { python3.11 -I -c 'import json, sys; print(json.load(open(sys.argv[1]))["state"])' "$QASPA_HOME/upgrades/$1/state.json"; }
the_op() { find "$QASPA_HOME/upgrades" -mindepth 1 -maxdepth 1 -name '2*' -newer "$1" -printf '%f\n'; }
db_exists() { [ "$(sql "SELECT count(*) FROM pg_database WHERE datname = '$1'")" = 1 ]; }
previous_release() { # op: B, its original schema and the indexed chain back; the migrated database kept as __failed_<op>
    test "$(op_state "$1")" = RESTORED
    grep -qx "seal=$QASPA_EXPECT_SEAL" "$QASPA_HOME/bundle.installed"
    test "$(sha256sum <"$QASPA_HOME/bundle/artifact-inputs.sha256" | cut -d' ' -f1)" = "$QASPA_EXPECT_SEAL"
    test ! -e "$QASPA_HOME/bundle.next"
    test ! -e "$QASPA_HOME/explorer.next"
    test "$(sql 'SELECT max(version_id) FROM goose_db_version WHERE is_applied')" = "$base_schema"
    test "$(sql "SELECT to_regclass('public.upgrade_rehearsal') IS NULL")" = t
    test "$(sql "SELECT string_agg(key || '=' || value, ' ' ORDER BY key) FROM vars
        WHERE key IN ('network_name', 'history_start_hash', 'history_from_genesis')")" = "$identity_before"
    test "$(sql 'SELECT count(*) FROM blocks')" -ge "$blocks_before"
    db_exists "${live_db}__failed_$1"
    if db_exists "${live_db}__prev_$1"; then echo "${live_db}__prev_$1 is left" >&2; return 1; fi
    status_clean
    (env_of "$QASPA_HOME"; curl -fsS "$API_URL/ready") >/dev/null
}
marker_refuses() { # op pattern: a pilot.sh start of the instance while the operation is open
    local out
    if out=$(bash "$QASPA_HOME/bundle/services/release-bundle/pilot.sh" start 2>&1); then
        echo "pilot.sh start ran during an open upgrade operation" >&2; return 1
    fi
    printf '%s\n' "$out" >"$ev/upgrade-marker.txt"
    grep -Eq "$2" "$ev/upgrade-marker.txt" || { print_captured_output "$ev/upgrade-marker.txt" >&2; return 1; }
    echo "   REFUSED: pilot.sh start while $1 is $(op_state "$1")"
}
# no connection string or password in the argv of any process an upgrade step started, the Services it started
# included (plan 8.2): they carry QASPA_REHEARSAL_UPGRADE=1 in their environment. The sampler gets the URL from its
# environment, never its own argv.
secrets=$ev/upgrade-argv-leaks.txt
W_URL=$MAIN_URL python3.11 -I - "$secrets" <<'PY' &
import os, sys, time, urllib.parse
out, me = sys.argv[1], str(os.getpid())
password = urllib.parse.unquote(urllib.parse.urlsplit(os.environ["W_URL"]).password or "") or None
needles = [n.encode() for n in ("postgresql://", "postgres://", password) if n]
seen, marked = set(), set()
with open(out, "w") as f:
    while not os.path.exists(out + ".stop"):
        for pid in os.listdir("/proc"):
            if not pid.isdigit() or pid == me:
                continue
            try:
                if b"QASPA_REHEARSAL_UPGRADE=1" not in open(f"/proc/{pid}/environ", "rb").read().split(b"\0"):
                    continue
                argv = open(f"/proc/{pid}/cmdline", "rb").read()
                comm = open(f"/proc/{pid}/comm").read().strip()
            except OSError:
                continue
            args = argv.split(b"\0")
            script = next((os.path.basename(a.decode(errors="replace")) for a in args[1:] if a.endswith(b".py")), "")
            marked.add((pid, f"{comm} {script}".strip()))
            hit = [i for i, n in enumerate(needles) if n in argv]
            if hit and (pid, comm) not in seen:
                seen.add((pid, comm))
                f.write(f"pid {pid} {comm}: argv holds needle(s) {hit}\n")   # never the argv itself
                f.flush()
        time.sleep(0.05)
open(out + ".seen", "w").write("".join(f"{c}\n" for _, c in sorted(marked)))
PY
sampler=$!
P stop   # prepare refuses foreign sessions; behind the service container's port proxy, the Services' cannot be matched
echo "-- operation 1: prepare, apply killed in S5, marker, recover, cleanup"
touch "$cdir/t1"
test "$(upgrade_step prepare)" = 0
op1=$(the_op "$cdir/t1")
test "$(op_state "$op1")" = PREPARED
marker_refuses "$op1" "upgrade operation $op1 is PREPARED, not finished"
test "$(upgrade_step apply UPGRADE_OP="$op1" QASPA_UPGRADE_KILL_AT=S5:explorer:intent)" = 137
test "$(op_state "$op1")" = S5
marker_refuses "$op1" "another pilot.sh .* is running"   # the operation's lock holder outlived the killed tool
test "$(upgrade_step recover UPGRADE_OP="$op1")" = 0
previous_release "$op1"
grep -F "upgrade $op1 RESTORED: __failed_" "$ev/status.txt" >/dev/null   # pilot.sh status notes what it keeps
echo "   RESTORED after kill -9 in S5: B, schema $base_schema, the same chain identity, ready"
test "$(upgrade_step cleanup UPGRADE_OP="$op1")" = 0
if db_exists "${live_db}__failed_$op1"; then echo "cleanup left ${live_db}__failed_$op1" >&2; exit 1; fi
test ! -e "$QASPA_HOME/bundle.failed-$op1"
test ! -e "$QASPA_HOME/upgrades/$op1/wheels"
status_clean >"$ev/status-after-cleanup.txt"
if grep -F "upgrade $op1" "$ev/status-after-cleanup.txt"; then echo "status still notes $op1" >&2; exit 1; fi
echo "-- operation 2: apply fails in S6 (B's indexer refuses schema $candidate_schema) and returns by itself"
P stop
touch "$cdir/t2"
test "$(upgrade_step prepare)" = 0
op2=$(the_op "$cdir/t2")
test "$(upgrade_step apply UPGRADE_OP="$op2")" = 10
grep -q 'pilot.sh start of the candidate failed' "$QASPA_HOME/upgrades/$op2/state.json"
previous_release "$op2"
echo "   RESTORED automatically after S6 failed"
test "$(upgrade_step cleanup UPGRADE_OP="$op2")" = 0
if db_exists "${live_db}__failed_$op2"; then echo "cleanup left ${live_db}__failed_$op2" >&2; exit 1; fi
touch "$secrets.stop"
wait "$sampler"
sampler=
if [ -s "$secrets" ]; then cat "$secrets" >&2; echo "a connection string or password appeared in a process's argv" >&2; exit 1; fi
# the sampler must have seen the operation's own programs, or it proves nothing
for program in holder.py upgrade.py pg_dump api qaspa-indexer; do
    grep -q "$program" "$secrets.seen" || { echo "the argv sampler never saw $program" >&2; sort "$secrets.seen" | uniq -c >&2; exit 1; }
done
echo "   argv sampled: $(wc -l <"$secrets.seen") processes ($(sort -u "$secrets.seen" | tr '\n' ' '))"
check_captured_output "$QASPA_HOME/upgrades" "$QASPA_HOME/logs" "$ev"/upgrade-*.txt || exit 1
echo "   SECRETS: no URL or password in any argv sampled during the operations, none in upgrades/, the Services logs or the steps' output"
rm -rf "$cdir"
phase upgrade-recover-real-services

echo "== reset, on a copy of the instance (same nodes; a restored copy of the service database)"
settle
fingerprint "$MAIN_URL" >"$ev/fingerprint-final.txt"
wallet snapshot "$ev/balances-final.json"
backup_hashes >"$ev/wallet-backups.sha256"
sed 's/^/   /' "$ev/wallet-backups.sha256"
P stop
D fail services-stopped   # the nodes run, Services are stopped: services.processes fails
copy_url=${MAIN_URL%/*}/qaspa_pilot_copy
(. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"; pg_tools_match "$MAIN_URL")
psql "$MAIN_URL" -v ON_ERROR_STOP=1 -qc 'CREATE DATABASE qaspa_pilot_copy'
pg_dump --format=custom "$MAIN_URL" | pg_restore --exit-on-error --no-owner --dbname="$copy_url"
mkdir -p "$COPY/run" "$COPY/logs" "$COPY/backups"
for d in bundle venv-indexer venv-socket explorer; do ln -s "$QASPA_HOME/$d" "$COPY/$d"; done
(umask 077; sed -e "s|^DATABASE_URL=.*|DATABASE_URL=$copy_url|" -e "s|^SQL_URI=.*|SQL_URI=$copy_url|" \
    "$QASPA_HOME/services.env" >"$COPY/services.env")
sed -e "s|\$QASPA_HOME|$QASPA_HOME|g" -e 's/^PILOT_INSTANCE=.*/PILOT_INSTANCE=pilot-ci-copy/' \
    -e "s|^PILOT_LOGS=.*|PILOT_LOGS=$COPY/logs|" "$QASPA_HOME/pilot.env" >"$COPY/pilot.env"
export HOME_OF=$COPY
P start
fingerprint "$copy_url" | diff "$ev/fingerprint-final.txt" -
echo "   the copy resumed from its restored cursor"
refused() { # expected-message, then pilot.sh reset arguments; typed confirmation on stdin
    local expect=$1 out; shift
    if out=$(QASPA_HOME=$COPY bash "$QASPA_HOME/bundle/services/release-bundle/pilot.sh" reset "$@" 2>&1); then
        echo "$out"; echo "reset was not refused: $*" >&2; return 1
    fi
    grep -qF "$expect" <<<"$out" || { echo "$out"; return 1; }
    echo "   REFUSED as expected: $expect"
}
refused 'reset refuses while services run' pilot-ci-copy <<<pilot-ci-copy
P stop
refused 'confirmation did not match' pilot-ci-copy <<<pilot-ci
refused 'usage: pilot.sh reset pilot-ci-copy' pilot-ci <<<pilot-ci
fingerprint "$copy_url" | diff "$ev/fingerprint-final.txt" -
echo "   refused resets changed nothing"
echo "== a reset waiting for its confirmation holds the lifecycle lock: a concurrent start of the copy is refused"
mkfifo "$WS/confirm"
QASPA_HOME=$COPY bash "$QASPA_HOME/bundle/services/release-bundle/pilot.sh" reset pilot-ci-copy \
    <"$WS/confirm" >"$ev/reset-held.txt" 2>&1 &
held=$!
exec 8>"$WS/confirm"
(. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"
 wait_until 60 "the reset prompt" grep -q 'Type the instance name' "$ev/reset-held.txt")
if out=$(QASPA_HOME=$COPY bash "$QASPA_HOME/bundle/services/release-bundle/pilot.sh" start 2>&1); then
    echo "$out"; echo "start ran during a reset" >&2; exit 1
fi
grep -qF 'another pilot.sh configure/start/stop/reset of pilot-ci-copy is running; nothing changed' <<<"$out" \
    || { echo "$out"; exit 1; }
echo pilot-ci >&8
exec 8>&-
if wait "$held"; then echo "the held reset was not refused" >&2; exit 1; fi
grep -qF 'confirmation did not match' "$ev/reset-held.txt"
(env_of "$COPY"; for s in indexer api socket explorer; do [ "$(service_state "$s")" = stopped ]; done)
fingerprint "$copy_url" | diff "$ev/fingerprint-final.txt" -
echo "   REFUSED: start during a reset; the reset then refused its wrong confirmation; nothing changed"
echo "== a failing reset DDL rolls back (CREATE SCHEMA refused by an event trigger on the disposable copy)"
psql "$copy_url" -v ON_ERROR_STOP=1 -q <<'SQL'
CREATE SCHEMA rehearsal_hooks;
CREATE FUNCTION rehearsal_hooks.refuse_create_schema() RETURNS event_trigger LANGUAGE plpgsql
    AS $$ BEGIN RAISE EXCEPTION 'rehearsal: CREATE SCHEMA refused'; END $$;
CREATE EVENT TRIGGER rehearsal_refuse_create_schema ON ddl_command_start WHEN TAG IN ('CREATE SCHEMA')
    EXECUTE FUNCTION rehearsal_hooks.refuse_create_schema();
SQL
# The real installed B migration command must refuse during the actual reset
# dump, before any SQL migration. Only the test's pg_dump is wrapped.
mkdir -p "$WS/reset-tools"
cat >"$WS/reset-tools/pg_dump" <<'SH'
#!/usr/bin/env bash
set -euo pipefail
if [ "${1:-}" = --version ]; then exec "$REAL_PG_DUMP" "$@"; fi
# pilot.sh runs this dump through pg (pgconn.py): the connection is in libpq's variables and the URL itself is not
# in the environment; "postgresql://" makes pgx take every field from those same variables
if DATABASE_URL=${DATABASE_URL:-postgresql://} "$RESET_MIGRATION_API" migrate >"$RESET_MIGRATION_LOG" 2>&1; then
    echo "migration unexpectedly ran during reset backup" >&2
    exit 1
fi
grep -qF 'migration lock is held for this database' "$RESET_MIGRATION_LOG"
exec "$REAL_PG_DUMP" "$@"
SH
chmod +x "$WS/reset-tools/pg_dump"
real_pg_dump=$(command -v pg_dump)
PATH="$WS/reset-tools:$PATH" REAL_PG_DUMP="$real_pg_dump" \
    RESET_MIGRATION_API="$QASPA_HOME/bundle/services/bin/api" \
    MIGRATIONS_DIR="$QASPA_HOME/bundle/services/migrations" \
    RESET_MIGRATION_LOG="$ev/reset-migration-refused.txt" \
    refused 'rehearsal: CREATE SCHEMA refused' pilot-ci-copy <<<pilot-ci-copy
grep -qF 'migration lock is held for this database' "$ev/reset-migration-refused.txt"
test "$(psql "$copy_url" -tAc "SELECT to_regclass('public.vars') IS NOT NULL")" = t
fingerprint "$copy_url" | diff "$ev/fingerprint-final.txt" -
psql "$copy_url" -v ON_ERROR_STOP=1 -q -c 'DROP EVENT TRIGGER rehearsal_refuse_create_schema' \
    -c 'DROP SCHEMA rehearsal_hooks CASCADE'
# the failed attempt's dump and diagnostics (with services.env: not evidence), kept apart from the real reset's
failed_dump=$(ls "$COPY"/backups/qaspa-pilot-ci-copy-pre-reset-*.dump)
pg_restore --list "$failed_dump" >"$ev/reset-rollback-dump.list"
grep -q 'TABLE DATA public vars' "$ev/reset-rollback-dump.list"
mkdir -p "$COPY/failed-reset"
mv "$failed_dump" "$COPY"/reset-pilot-ci-copy-* "$COPY/failed-reset/"
echo "   ROLLED BACK: the schema, cursor and rows of the copy are intact after the failed DROP+CREATE"
QASPA_HOME=$COPY bash "$QASPA_HOME/bundle/services/release-bundle/pilot.sh" reset pilot-ci-copy <<<pilot-ci-copy \
    2>&1 | tee "$ev/reset.txt" | sed 's/^/   /'
grep -q '^RESET=DONE pilot-ci-copy' "$ev/reset.txt"
dump=$(ls "$COPY"/backups/qaspa-pilot-ci-copy-pre-reset-*.dump)
pg_restore --list "$dump" >"$ev/reset-dump.list"
grep -q 'TABLE DATA public vars' "$ev/reset-dump.list"
keep=$(ls -d "$COPY"/reset-pilot-ci-copy-*)
test -s "$keep/logs/indexer.log" && test -s "$keep/vars.txt" && test -s "$keep/nodes.txt"
test "$(psql "$copy_url" -tAc "SELECT to_regclass('public.vars') IS NULL")" = t
fingerprint "$MAIN_URL" | diff "$ev/fingerprint-final.txt" -
backup_hashes | diff "$ev/wallet-backups.sha256" -
echo "   reset: pre-reset dump $(basename "$dump"), diagnostics $(basename "$keep"); copy database empty;" \
    "the live instance and every wallet backup unchanged"
t0=$(date +%s)
P start
reindex_seconds=$(($(date +%s) - t0))
wait_sink "$COPY"
fingerprint "$copy_url" | diff "$ev/fingerprint-final.txt" -
(env_of "$COPY"; python3 - "$ev/balances-final.json" "$API_URL" <<'PY2'
import json, sys, urllib.request
final, api = json.load(open(sys.argv[1])), sys.argv[2]
for wallet, snap in sorted(final.items()):
    for address, balance in sorted(snap["rest_balances"].items()):
        with urllib.request.urlopen(f"{api}/addresses/{address}/balance") as r:
            now = json.load(r)["balance"]
        assert now == balance, (wallet, address, balance, now)
    print(f"   {wallet}: REST balances of {len(snap['rest_balances'])} addresses from the re-indexed copy are unchanged")
PY2
)
backup_hashes | diff "$ev/wallet-backups.sha256" -
echo "   RE-INDEXED from Genesis in ${reindex_seconds}s to the same cursor, rows and balances"
P stop
unset HOME_OF
phase reset-on-copy

echo "== the live instance again"
P start
(env_of "$QASPA_HOME"; curl -fsS "$API_URL/ready") >"$ev/ready.json"
P logs indexer 5
step verify   # the bundle is unchanged after the whole run
phase done

python3 - "$ev" "$reindex_seconds" <<'PY' | tee "$ev/pilot-measurements.json"
import json, os, sys
ev, reindex = sys.argv[1], int(sys.argv[2])
rows = [l.split("\t") for l in open(f"{ev}/cadence.tsv") if l.strip()]
seconds = sum(float(r[0]) for r in rows)
blocks = sum(int(r[2]) - int(r[1]) for r in rows)
env = dict(l.strip().split("=", 1) for l in open(os.path.join(os.environ["QASPA_HOME"], "pilot.env"))
           if "=" in l and not l.startswith("#"))
ready = json.load(open(f"{ev}/ready.json"))
c = ready["coverage"]
print(json.dumps({
    "source_commit": os.environ.get("QASPA_EXPECT_COMMIT"), "seal_sha256": os.environ.get("QASPA_EXPECT_SEAL"),
    "miner": {"threads": env["PILOT_MINER_THREADS"], "target_bps": env["PILOT_MINER_TARGET_BPS"],
              "windows": len(rows), "seconds": round(seconds, 1), "blocks": blocks,
              "blocks_per_minute": round(blocks / seconds * 60, 1),
              "note": "node 1 block count delta over two paced solo miners; actual pilot launcher; loopback only"},
    "history_coverage": {k: c.get(k) for k in ("history_from_genesis", "history_start_hash", "network_name",
                                               "cursor", "cursor_daa_score", "node_virtual_daa_score", "views",
                                               "history_capabilities")},
    "ready": ready["status"], "reset_reindex_seconds": reindex,
    "runner_cpus": os.cpu_count(),
}, indent=2))
PY
echo "== PILOT REHEARSAL PASS"

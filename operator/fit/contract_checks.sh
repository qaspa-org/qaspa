#!/usr/bin/env bash
# Contract checks for the shared helper on the installed host (run as the test controller with sudo).
# Each check prints PASS/FAIL; the first failure stops the script.
set -euo pipefail
EVIDENCE=${1:?evidence dir}
H=/usr/local/bin/qaspa-operator
UNIT=qaspa-node.service
REPO=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
mkdir -p "$EVIDENCE"
# Run manifest (Goal §5): every resource this script creates is recorded while QASPA_FIT_RUN_DIR is set.
rec() { [ -z "${QASPA_FIT_RUN_DIR:-}" ] || python3 -I "$REPO/operator/fit/run_manifest.py" add "$QASPA_FIT_RUN_DIR" "$@"; }
unrec() { [ -z "${QASPA_FIT_RUN_DIR:-}" ] || python3 -I "$REPO/operator/fit/run_manifest.py" release "$QASPA_FIT_RUN_DIR" "$@"; }
log() { echo "$*" | tee -a "$EVIDENCE/contract-checks.log"; }
pass() { log "PASS $*"; }
fail() { log "FAIL $*"; exit 1; }
inv() { systemctl show "$UNIT" -p InvocationID --value; }
field() { python3 -c 'import json,sys; v=json.loads(sys.stdin.read().strip().splitlines()[-1])
for k in sys.argv[1].split("."): v = v.get(k) if isinstance(v, dict) else None
print("" if v is None else v)' "$1"; }
run() { set +e; out=$("$@" 2>>"$EVIDENCE/contract-checks.stderr"); code=$?; set -e; echo "$out" >> "$EVIDENCE/contract-checks.jsonl"; }
# An explicitly owned disposable fixture (review 4904932718): node lifecycle and settings act only on an installation
# the helper owns, so each fixture gets its own installation record naming exactly its config's target, its own data
# marker and a unit in /etc/systemd/system carrying that marker. It never borrows the product's record or data.
# Usage: fixture_owned FIXTURE_DIR ID (FIXTURE_DIR/config.json written, its appdir existing).
fixture_owned() {
    mkdir -p "$1/state"
    python3 -c 'import json,sys; c=json.load(open(sys.argv[1]+"/config.json"))
r={"schema":"qaspa.operator.instance.v1","id":sys.argv[2],"instance":c["instance"],"role":"node","profile":c["profile"],
   "unit":c["unit"],"appdir":c["appdir"],"stage":"final","artifact":None,"fixture":"contract_checks.sh disposable fixture"}
json.dump(r, open(sys.argv[1]+"/state/instance.json","w"))' "$1" "$2"
    printf '%s\n' "$2" | sudo -n tee "$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["appdir"])' "$1/config.json")/.qaspa-instance" >/dev/null
}

run "$H" status
[ "$code" = 0 ] && [ "$(field schema <<<"$out")" = qaspa.operator.status.v1 ] && [ "$(field chain.identity.match <<<"$out")" = True ] \
    && [ "$(field disk.unit <<<"$out")" = bytes ] || fail "unprivileged one-shot status: $out"
pass "unprivileged one-shot status with identity match and filesystem disk (no wallet, no prompt)"

run "$H" act restart
[ "$code" = 3 ] && [ "$(field result <<<"$out")" = refused ] || fail "non-root act: $code $out"
pass "non-root act is refused by the helper (exit 3)"

id=$(cat /proc/sys/kernel/random/uuid)
before=$(inv)
run sudo -n "$H" act restart --op-id "$id"
first=$(inv)
[ "$code" = 0 ] && [ "$(field operation.outcome <<<"$out")" = succeeded ] && [ "$first" != "$before" ] || fail "restart with id: $out"
pass "restart with operation ID is final/succeeded with a new invocation"
run sudo -n "$H" act restart --op-id "$id"
[ "$code" = 0 ] && [ "$(field result <<<"$out")" = existing ] && [ "$(inv)" = "$first" ] || fail "repeat id: $out"
pass "repeating the same operation ID returns the original result without a second restart"
run sudo -n "$H" act stop --op-id "$id"
[ "$code" = 4 ] && [ "$(field result <<<"$out")" = conflict ] && [ "$(systemctl is-active $UNIT)" = active ] || fail "changed-argument reuse: $out"
pass "reusing an operation ID with a different action conflicts and does nothing"

run sudo -n "$H" op --id "expired-0000-0000-0000"
[ "$code" = 6 ] && [ "$(field result <<<"$out")" = unknown ] && [ "$(inv)" = "$first" ] || fail "unknown id: $out"
pass "unknown/expired operation ID reports unknown and executes nothing"

sudo -n flock /var/lib/qaspa-operator/lock sleep 12 &
holder=$!
sleep 2
run sudo -n "$H" act restart
wait "$holder"
[ "$code" = 4 ] && [ "$(field result <<<"$out")" = conflict ] && [ "$(inv)" = "$first" ] || fail "lock conflict: $out"
pass "a held operation lock makes a concurrent action conflict without touching the unit"

# Detached submission reserves its record under the lock before dispatching the worker (contract §D):
# an immediate lookup is never `unknown`, and a second detached action while it is pending conflicts.
x_id=$(cat /proc/sys/kernel/random/uuid)
y_id=$(cat /proc/sys/kernel/random/uuid)
before=$(inv)
run sudo -n "$H" act restart --op-id "$x_id" --detach
[ "$code" = 0 ] || fail "detached restart submission: $code $out"
run sudo -n "$H" op --id "$x_id"
x_state=$(field operation.state <<<"$out")
[ "$code" != 6 ] && [ "$(field result <<<"$out")" != unknown ] && [ "$(field operation.id <<<"$out")" = "$x_id" ] \
    && { [ "$x_state" = pending ] || [ "$x_state" = final ]; } || fail "immediate lookup of a detached operation: $code $out"
pass "an immediate lookup of a detached operation finds its reserved record ($x_state), never unknown"
[ "$x_state" = pending ] || fail "detached restart was already final before the conflict probe; reservation conflict not exercised: $out"
run sudo -n "$H" act restart --op-id "$y_id" --detach
y_code=$code
y_out=$out
run sudo -n "$H" op --id "$y_id"
[ "$y_code" = 4 ] && [ "$(field result <<<"$y_out")" = conflict ] && [ "$code" = 6 ] && [ "$(field result <<<"$out")" = unknown ] \
    || fail "second detached action while one is pending: $y_code $y_out / lookup $code $out"
pass "a second detached action while another is pending conflicts and records nothing"
deadline=$((SECONDS + 300))
while :; do
    run sudo -n "$H" op --id "$x_id"
    [ "$(field operation.state <<<"$out")" = pending ] || break
    [ "$SECONDS" -lt "$deadline" ] || fail "detached restart still pending after 300s: $out"
    sleep 1
done
[ "$code" = 0 ] && [ "$(field operation.state <<<"$out")" = final ] && [ "$(field operation.outcome <<<"$out")" = succeeded ] \
    && [ "$(inv)" != "$before" ] && [ "$(systemctl is-active $UNIT)" = active ] || fail "detached restart outcome: $code $out"
pass "the reserved detached restart reaches final/succeeded exactly once with a new invocation"

# A disposable unit in this installed VM, not the Qaspa node. Its start job
# outlives the helper's 150s client deadline. Check the durable uncertain receipt
# and refusal to replace the manager job, then clean up only this fixture.
(
    fixture=$(mktemp -d /var/tmp/qaspa-fit-contract.XXXXXXXX)
    rec dir "$fixture"
    slow="qaspa-fit-pending-$(cat /proc/sys/kernel/random/uuid).service"
    unit_file="/etc/systemd/system/$slow"
    slow_owner=$(cat /proc/sys/kernel/random/uuid)
    cleanup() {
        sudo -n systemctl stop "$slow" >/dev/null 2>&1 || true
        sudo -n rm -f "$unit_file"
        sudo -n systemctl daemon-reload
        unrec unit "$slow"
        sudo -n rm -rf "$fixture" && unrec dir "$fixture"
    }
    trap cleanup EXIT
    printf '# qaspa-operator: owned instance %s\n[Service]\nType=simple\nExecStartPre=/bin/sleep 240\nExecStart=/bin/sleep infinity\nTimeoutStartSec=300s\n' \
        "$slow_owner" | sudo -n tee "$unit_file" >/dev/null
    sudo -n systemctl daemon-reload
    rec unit "$slow"
    mkdir "$fixture/node"
    python3 -c 'import json,sys; c=json.load(open("/etc/qaspa/operator.json")); c.update(unit=sys.argv[1], state_dir=sys.argv[2], appdir=sys.argv[4]); json.dump(c, open(sys.argv[3],"w"))' \
        "$slow" "$fixture/state" "$fixture/config.json" "$fixture/node"
    fixture_owned "$fixture" "$slow_owner"
    slow_id=$(cat /proc/sys/kernel/random/uuid)
    run sudo -n "$H" --config "$fixture/config.json" act start --op-id "$slow_id"
    [ "$code" = 5 ] && [ "$(field operation.state <<<"$out")" = uncertain ] \
        && [ -z "$(field operation.outcome <<<"$out")" ] || fail "slow action timeout: $code $out"
    job=$(systemctl show "$slow" -p Job --value)
    [ -n "$job" ] && [ "$job" != 0 ] || fail "manager job did not outlive the timed-out client"
    run sudo -n "$H" --config "$fixture/config.json" op --id "$slow_id"
    [ "$code" = 5 ] && [ "$(field operation.state <<<"$out")" = uncertain ] || fail "durable uncertain result: $out"
    pass "timed-out systemctl leaves a durable uncertain receipt, not a final failure"
    run sudo -n "$H" --config "$fixture/config.json" act stop
    [ "$code" = 3 ] && [ "$(field operation.outcome <<<"$out")" = refused ] \
        && [ "$(systemctl show "$slow" -p Job --value)" = "$job" ] || fail "pending manager job was not protected: $out"
    pass "a new conflicting action is refused while the actual systemd job is pending"
    run sudo -n "$H" --config "$fixture/config.json" act start --op-id "$slow_id"
    [ "$code" = 5 ] && [ "$(field result <<<"$out")" = existing ] \
        && [ "$(systemctl show "$slow" -p Job --value)" = "$job" ] || fail "uncertain operation replay: $out"
    pass "repeating the uncertain operation ID does not submit another job"
)


# Exercise the real gRPC identity check with a separate local simnet node.
# The configured expected profile stays pq-devnet; never touch the pilot data.
(
    fixture=$(mktemp -d /var/tmp/qaspa-fit-contract.XXXXXXXX)
    rec dir "$fixture"
    wrong="qaspa-fit-identity-$(cat /proc/sys/kernel/random/uuid).service"
    unit_file="/etc/systemd/system/$wrong"
    wrong_owner=$(cat /proc/sys/kernel/random/uuid)
    # The installed node-bin comes from the helper's install record, not from the test checkout.
    run "$H" status
    installed_bin=$(field install.artifact.node_bin <<<"$out")
    [ "$code" = 0 ] && [ "$(field install.status <<<"$out")" = ok ] && [[ "$installed_bin" == /opt/qaspa/node-bin/* ]] \
        || fail "installed node-bin not reported by status: $out"
    node_bin="$installed_bin/kaspad"
    pilot_inv=$(inv)
    cleanup() {
        sudo -n journalctl -u "$wrong" --no-pager > "$EVIDENCE/wrong-network-journal.txt" || true
        sudo -n systemctl stop "$wrong" >/dev/null 2>&1 || true
        sudo -n rm -f "$unit_file"
        sudo -n systemctl daemon-reload
        unrec unit "$wrong"
        sudo -n rm -rf "$fixture" && unrec dir "$fixture"
    }
    trap cleanup EXIT
    [ -x "$node_bin" ] || fail "wrong-network fixture node binary missing"
    chmod 0755 "$fixture"
    sudo -n install -d -o qaspa -g qaspa -m 0750 "$fixture/node"
    printf '# qaspa-operator: owned instance %s\n[Service]\nType=simple\nUser=qaspa\nGroup=qaspa\nExecStart=%s --simnet --nodnsseed --disable-upnp --appdir=%s/node --rpclisten=127.0.0.1:19610 --listen=127.0.0.1:19611 --connect=127.0.0.1:19612 --ram-scale=0.1 --async-threads=2\nTimeoutStopSec=120s\n' "$wrong_owner" "$node_bin" "$fixture" \
        | sudo -n tee "$unit_file" >/dev/null
    python3 -c 'import json,sys; c=json.load(open("/etc/qaspa/operator.json")); c.update(unit=sys.argv[1], appdir=sys.argv[2]+"/node", state_dir=sys.argv[2]+"/state", rpc_url="grpc://127.0.0.1:19610"); json.dump(c, open(sys.argv[2]+"/config.json","w"))' "$wrong" "$fixture"
    fixture_owned "$fixture" "$wrong_owner"
    sudo -n systemctl daemon-reload
    rec unit "$wrong"
    sudo -n systemctl start "$wrong"
    observe_wrong() {
        local attempt
        for attempt in $(seq 1 60); do
            run "$H" --config "$fixture/config.json" status
            if [ "$code" = 0 ] && [ "$(field chain.status <<<"$out")" = ok ] \
                && [ "$(field chain.state <<<"$out")" = identity_mismatch ] \
                && [ "$(field chain.identity.match <<<"$out")" = False ] \
                && [ "$(field target.profile <<<"$out")" = pq-devnet ]; then
                return 0
            fi
            sleep 1
        done
        fail "real wrong-network RPC did not report identity mismatch: $out"
    }
    observe_wrong
    pass "a responding real simnet node is rejected against the expected PQ devnet identity"
    wrong_before=$(systemctl show "$wrong" -p InvocationID --value)
    wrong_id=$(cat /proc/sys/kernel/random/uuid)
    run sudo -n "$H" --config "$fixture/config.json" act restart --op-id "$wrong_id"
    [ "$code" = 0 ] && [ "$(field operation.state <<<"$out")" = final ] \
        && [ "$(field operation.outcome <<<"$out")" = succeeded ] \
        && [ -z "$(field operation.rpc_ready_after_ms <<<"$out")" ] \
        && [ "$(field operation.after.invocation_id <<<"$out")" != "$wrong_before" ] \
        && [[ "$(field operation.message <<<"$out")" == *"expected node RPC identity was not verified"* ]] \
        || fail "wrong-network restart incorrectly qualified RPC readiness: $code $out"
    observe_wrong
    [ "$(inv)" = "$pilot_inv" ] || fail "wrong-network fixture changed the pilot invocation"
    pass "real wrong-network restart succeeds only at lifecycle level; RPC readiness remains unverified"
)


# Review 4904932718: node lifecycle and settings refuse a replaced or unrecognised installation of the product itself.
# Two replacements of the installed instance, each restored afterwards: the unit at the same name no longer carrying
# this installation's marker (loaded by systemd), and the data directory's marker naming another installation. Every
# mutation (act start/stop/restart, a detached act as the page sends it, config set --restart) is refused with exit 3;
# the unit file, the data marker and node.env stay byte-identical and the node keeps the same running invocation.
UNIT_FILE=/etc/systemd/system/$UNIT
MARKER=/var/lib/qaspa/node/.qaspa-instance
snapshot() { sudo -n sha256sum "$UNIT_FILE" "$MARKER" /etc/qaspa/node.env | awk '{print $1}' | tr '\n' ' '; }
foreign_refused() {
    local label=$1 snap inv0 rev a id
    snap=$(snapshot)
    inv0=$(inv)
    rev=$("$H" config show | python3 -c 'import json,sys; print(json.load(sys.stdin)["revision"])')
    for a in start stop restart; do
        run sudo -n "$H" act "$a" --op-id "$(cat /proc/sys/kernel/random/uuid)"
        [ "$code" = 3 ] && [ "$(field operation.outcome <<<"$out")" = refused ] \
            && [[ "$(field operation.message <<<"$out")" == *"foreign or unrecognised node installation"* ]] \
            || fail "$label: act $a was not refused: $code $out"
    done
    id=$(cat /proc/sys/kernel/random/uuid)
    run sudo -n "$H" act stop --op-id "$id" --detach
    [ "$code" = 0 ] || fail "$label: detached act stop submission: $code $out"
    for _ in $(seq 1 60); do
        run sudo -n "$H" op --id "$id"
        [ "$(field operation.state <<<"$out")" = pending ] || break
        sleep 1
    done
    [ "$code" = 3 ] && [ "$(field operation.outcome <<<"$out")" = refused ] || fail "$label: detached act stop was not refused: $code $out"
    run sudo -n "$H" config set outpeers=13 --base-revision "$rev" --restart --op-id "$(cat /proc/sys/kernel/random/uuid)"
    [ "$code" = 3 ] && [ "$(field operation.outcome <<<"$out")" = refused ] \
        && [[ "$(field operation.message <<<"$out")" == *"foreign or unrecognised node installation"* ]] \
        || fail "$label: config set was not refused: $code $out"
    [ "$(snapshot)" = "$snap" ] && [ "$(inv)" = "$inv0" ] && [ "$(systemctl is-active "$UNIT")" = active ] \
        || fail "$label: the refused mutations changed the host: $snap -> $(snapshot), invocation $inv0 -> $(inv)"
    pass "$label: act start/stop/restart, a detached act and config set --restart are refused (exit 3); unit file, data marker and node.env byte-identical, same running invocation $inv0"
}
(
    unit_orig=$(mktemp /var/tmp/qaspa-fit-unit.XXXXXXXX)
    marker_orig=$(mktemp /var/tmp/qaspa-fit-marker.XXXXXXXX)
    rec file "$unit_orig"
    rec file "$marker_orig"
    sudo -n cat "$UNIT_FILE" | tee "$unit_orig" >/dev/null
    sudo -n cat "$MARKER" | tee "$marker_orig" >/dev/null
    restore() {
        sudo -n tee "$UNIT_FILE" < "$unit_orig" >/dev/null
        sudo -n tee "$MARKER" < "$marker_orig" >/dev/null
        sudo -n systemctl daemon-reload
        rm -f "$unit_orig" "$marker_orig" && unrec file "$unit_orig" && unrec file "$marker_orig"
    }
    trap restore EXIT
    grep -q '^# qaspa-operator: owned instance ' "$unit_orig" || fail "the installed unit has no installation marker"
    sed "s/^# qaspa-operator: owned instance .*/# qaspa-operator: owned instance $(cat /proc/sys/kernel/random/uuid)/" "$unit_orig" \
        | sudo -n tee "$UNIT_FILE" >/dev/null
    sudo -n systemctl daemon-reload
    foreign_refused "a replaced unit at $UNIT (marker of another installation, loaded)"
    sudo -n tee "$UNIT_FILE" < "$unit_orig" >/dev/null
    sudo -n systemctl daemon-reload
    cat /proc/sys/kernel/random/uuid | sudo -n tee "$MARKER" >/dev/null
    foreign_refused "a data directory whose marker names another installation"
)
id=$(cat /proc/sys/kernel/random/uuid)
before=$(inv)
run sudo -n "$H" act restart --op-id "$id"
[ "$code" = 0 ] && [ "$(field operation.outcome <<<"$out")" = succeeded ] && [ "$(inv)" != "$before" ] \
    || fail "the restored installation is not owned again: $code $out"
pass "after restoring the unit and the data marker the installation is owned again: act restart succeeds with a new invocation"

bad=$(mktemp /var/tmp/qaspa-fit-config.XXXXXXXX)
rec file "$bad"
python3 -c 'import json,sys; c=json.load(open("/etc/qaspa/operator.json")); c["extra"]=1; json.dump(c, open(sys.argv[1],"w"))' "$bad"
run "$H" --config "$bad" status
[ "$code" = 2 ] && [ "$(field result <<<"$out")" = invalid_config ] || fail "unknown config field: $out"
python3 -c 'import json,sys; c=json.load(open("/etc/qaspa/operator.json")); c["unit"]="ssh.service"; json.dump(c, open(sys.argv[1],"w"))' "$bad"
run sudo -n "$H" --config "$bad" act stop
[ "$code" = 2 ] && [ "$(field result <<<"$out")" = invalid_config ] || fail "foreign unit config: $out"
rm -f "$bad" && unrec file "$bad"
pass "unknown config fields and non-Qaspa units are rejected before any action"

ip=$(hostname -I | awk '{print $1}')
ss -ltnH | tee "$EVIDENCE/listeners.txt" >/dev/null
grep -E '127\.0\.0\.1:16610\b' "$EVIDENCE/listeners.txt" >/dev/null && ! grep -E '(0\.0\.0\.0|\*|\[::\]):16610\b' "$EVIDENCE/listeners.txt" >/dev/null \
    || fail "node RPC listener scope"
if curl -sS --max-time 3 "http://$ip:16610/" >/dev/null 2>&1; then fail "node RPC reachable on $ip"; fi
pass "node RPC listens on loopback only; not reachable at $ip"

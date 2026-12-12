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
    unit_file="/run/systemd/system/$slow"
    cleanup() {
        sudo -n systemctl stop "$slow" >/dev/null 2>&1 || true
        sudo -n rm -f "$unit_file"
        sudo -n systemctl daemon-reload
        unrec unit "$slow"
        sudo -n rm -rf "$fixture" && unrec dir "$fixture"
    }
    trap cleanup EXIT
    printf '[Service]\nType=simple\nExecStartPre=/bin/sleep 240\nExecStart=/bin/sleep infinity\nTimeoutStartSec=300s\n' \
        | sudo -n tee "$unit_file" >/dev/null
    sudo -n systemctl daemon-reload
    rec unit "$slow"
    python3 -c 'import json,sys; c=json.load(open("/etc/qaspa/operator.json")); c.update(unit=sys.argv[1], state_dir=sys.argv[2]); json.dump(c, open(sys.argv[3],"w"))' \
        "$slow" "$fixture/state" "$fixture/config.json"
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
    unit_file="/run/systemd/system/$wrong"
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
    printf '[Service]\nType=simple\nUser=qaspa\nGroup=qaspa\nExecStart=%s --simnet --nodnsseed --disable-upnp --appdir=%s/node --rpclisten=127.0.0.1:19610 --listen=127.0.0.1:19611 --connect=127.0.0.1:19612 --ram-scale=0.1 --async-threads=2\nTimeoutStopSec=120s\n' "$node_bin" "$fixture" \
        | sudo -n tee "$unit_file" >/dev/null
    python3 -c 'import json,sys; c=json.load(open("/etc/qaspa/operator.json")); c.update(unit=sys.argv[1], appdir=sys.argv[2]+"/node", state_dir=sys.argv[2]+"/state", rpc_url="grpc://127.0.0.1:19610"); json.dump(c, open(sys.argv[2]+"/config.json","w"))' "$wrong" "$fixture"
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

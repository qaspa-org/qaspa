#!/usr/bin/env bash
# Contract checks for the shared helper on the installed host (run as the test controller with sudo).
# Each check prints PASS/FAIL; the first failure stops the script.
set -euo pipefail
EVIDENCE=${1:?evidence dir}
H=/usr/local/bin/qaspa-operator
UNIT=qaspa-node.service
mkdir -p "$EVIDENCE"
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

bad=$(mktemp)
python3 -c 'import json,sys; c=json.load(open("/etc/qaspa/operator.json")); c["extra"]=1; json.dump(c, open(sys.argv[1],"w"))' "$bad"
run "$H" --config "$bad" status
[ "$code" = 2 ] && [ "$(field result <<<"$out")" = invalid_config ] || fail "unknown config field: $out"
python3 -c 'import json,sys; c=json.load(open("/etc/qaspa/operator.json")); c["unit"]="ssh.service"; json.dump(c, open(sys.argv[1],"w"))' "$bad"
run sudo -n "$H" --config "$bad" act stop
[ "$code" = 2 ] && [ "$(field result <<<"$out")" = invalid_config ] || fail "foreign unit config: $out"
rm -f "$bad"
pass "unknown config fields and non-Qaspa units are rejected before any action"

ip=$(hostname -I | awk '{print $1}')
ss -ltnH | tee "$EVIDENCE/listeners.txt" >/dev/null
grep -E '127\.0\.0\.1:16610\b' "$EVIDENCE/listeners.txt" >/dev/null && ! grep -E '(0\.0\.0\.0|\*|\[::\]):16610\b' "$EVIDENCE/listeners.txt" >/dev/null \
    || fail "node RPC listener scope"
if curl -sS --max-time 3 "http://$ip:16610/" >/dev/null 2>&1; then fail "node RPC reachable on $ip"; fi
pass "node RPC listens on loopback only; not reachable at $ip"

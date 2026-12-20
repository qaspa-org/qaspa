#!/usr/bin/env bash
# doctor scenarios on the fit VM with the node + Bridge role (doctor plan §6, stage D1). Run as the test controller with
# sudo -n, after bridge_checks.sh post (node installed and synced, Bridge set up and running):
#   doctor_checks.sh EVIDENCE
# Scenarios, each from a known state: the running role with and without administrative access, a stopped Bridge, and
# the node killed with SIGKILL (before and after systemd restarted it). The Bridge and the node are running again at
# the end. Observations go to $EVIDENCE/doctor-checks.jsonl, PASS/FAIL lines to $EVIDENCE/doctor-checks.log; the first
# failure stops the script. Every doctor answer is kept in $EVIDENCE/doctor/.
set -euo pipefail
EVIDENCE=${1:?usage: doctor_checks.sh EVIDENCE}
H=/usr/local/bin/qaspa-operator
NODE=qaspa-node.service
BRIDGE=qaspa-bridge.service
mkdir -p "$EVIDENCE/doctor"
JSONL=$EVIDENCE/doctor-checks.jsonl
log() { echo "$*" | tee -a "$EVIDENCE/doctor-checks.log"; }
pass() { log "PASS [doctor] $*"; }
fail() { log "FAIL [doctor] $*"; exit 1; }
new_id() { cat /proc/sys/kernel/random/uuid; }
n=0
# doctor CASE [sudo]: runs doctor --json, keeps the answer, sets $out and $code.
doctor() {
    local case=$1; shift
    n=$((n + 1))
    set +e; out=$("$@" "$H" doctor --json 2>>"$EVIDENCE/doctor-checks.stderr"); code=$?; set -e
    printf '%s\n' "$out" > "$EVIDENCE/doctor/$(printf '%02d' "$n")-$case.json"
    python3 -I -c 'import json,sys; json.loads(sys.argv[1])' "$out" || fail "$case: doctor printed no JSON (exit $code)"
}
# status_of ID / action_of ID: one check's status and next action in $out ("missing" / "" when absent)
status_of() { python3 -I -c 'import json,sys
d=json.loads(sys.argv[1]); c=[c for c in d["checks"] if c["id"]==sys.argv[2]]
print(c[0]["status"] if c else "missing")' "$out" "$1"; }
action_of() { python3 -I -c 'import json,sys
d=json.loads(sys.argv[1]); c=[c for c in d["checks"] if c["id"]==sys.argv[2]]
print((c[0]["next_action"] or "") if c else "")' "$out" "$1"; }
verdict() { python3 -I -c 'import json,sys; print(json.loads(sys.argv[1])["verdict"])' "$out"; }
statuses() { python3 -I -c 'import json,sys
d=json.loads(sys.argv[1]); print(" ".join(c["id"]+"="+c["status"] for c in d["checks"]))' "$out"; }
obs() { python3 -I -c 'import json,sys; print(json.dumps({"case": sys.argv[1], "exit": int(sys.argv[2]), "verdict": sys.argv[3], "checks": sys.argv[4]}))' \
    "$1" "$code" "$(verdict)" "$(statuses)" >> "$JSONL"; }
# The catalog texts are the operator's instructions: compare by a stable fragment, not by the whole sentence.
says() { [[ "$(action_of "$1")" == *"$2"* ]]; }

[ "$(systemctl is-active "$NODE")" = active ] && [ "$(systemctl is-active "$BRIDGE")" = active ] \
    || fail "precondition: the node and the Bridge must be running"

# 1. the running role, with administrative access: no check fails, every Bridge check is judged
doctor running sudo -n
obs running
for id in bridge.ownership bridge.unit bridge.binary; do
    [ "$(status_of "$id")" = ok ] || fail "1) $id is $(status_of "$id"), expected ok: $(statuses)"
done
for id in bridge.stratum bridge.workers; do
    case "$(status_of "$id")" in ok | info) ;; *) fail "1) $id is $(status_of "$id"), expected ok or info: $(statuses)" ;; esac
done
[ "$code" != 11 ] && [ "$(verdict)" != fail ] && [[ " $(statuses) " != *"=unavailable "* ]] \
    || fail "1) the running role: verdict $(verdict), exit $code: $(statuses)"
pass "1) running node + Bridge under sudo: verdict $(verdict) (exit $code), bridge.* judged ($(status_of bridge.stratum) Stratum, $(status_of bridge.workers) workers)"

# 2. the same role without administrative access: incomplete (12) with the permission checks named, never ok
doctor unprivileged
obs unprivileged
[ "$code" = 12 ] && [ "$(verdict)" = incomplete ] || fail "2) unprivileged: verdict $(verdict), exit $code"
for id in node.binary node.other_ports bridge.binary bridge.stratum; do
    [ "$(status_of "$id")" = unavailable ] && says "$id" "sudo qaspa-operator doctor" \
        || fail "2) unprivileged $id: $(status_of "$id") / $(action_of "$id")"
done
pass "2) without sudo: incomplete (exit 12); node.binary, node.other_ports, bridge.binary, bridge.stratum unavailable with 'run with sudo'"

# 3. a stopped Bridge: bridge.unit fail with the start action, fail (11); then the Bridge is started again
set +e; stop=$(sudo -n "$H" act stop --service bridge --op-id "$(new_id)" 2>>"$EVIDENCE/doctor-checks.stderr"); sc=$?; set -e
[ "$sc" = 0 ] && [ "$(systemctl is-active "$BRIDGE" || true)" = inactive ] || fail "3) act stop --service bridge: $sc $stop"
doctor bridge-stopped sudo -n
obs bridge-stopped
[ "$(status_of bridge.unit)" = fail ] && says bridge.unit "act start --service bridge" && [ "$code" = 11 ] \
    || fail "3) stopped Bridge: bridge.unit $(status_of bridge.unit) / $(action_of bridge.unit), exit $code"
for id in bridge.binary bridge.stratum bridge.workers; do
    [ "$(status_of "$id")" = unavailable ] && says "$id" "follow the action of bridge.unit" \
        || fail "3) stopped Bridge $id: $(status_of "$id") / $(action_of "$id")"
done
set +e; start=$(sudo -n "$H" act start --service bridge --op-id "$(new_id)" 2>>"$EVIDENCE/doctor-checks.stderr"); sc=$?; set -e
[ "$sc" = 0 ] && [ "$(systemctl is-active "$BRIDGE")" = active ] || fail "3) restarting the Bridge after the scenario: $sc $start"
pass "3) stopped Bridge: bridge.unit fail -> 'act start --service bridge', its dependents point to bridge.unit, exit 11; Bridge started again"

# 4. the node killed with SIGKILL: before systemd restarts it (RestartSec=5) node.unit is a warning to wait; after the
#    restart node.restarts reports it as info
restarts0=$(systemctl show "$NODE" -p NRestarts --value)
pid0=$(systemctl show "$NODE" -p MainPID --value)
sudo -n systemctl kill --signal=SIGKILL "$NODE"
waiting=""
for _ in $(seq 1 40); do
    if [ "$(systemctl show "$NODE" -p SubState --value)" = auto-restart ]; then waiting=yes; break; fi
    sleep 0.1
done
[ -n "$waiting" ] || fail "4) the killed node never entered auto-restart (main pid was $pid0)"
doctor node-killed sudo -n
obs node-killed
[ "$(status_of node.unit)" = warn ] && says node.unit "run doctor again" \
    || fail "4) killed node: node.unit $(status_of node.unit) / $(action_of node.unit): $(statuses)"
[ "$(verdict)" != ok ] || fail "4) killed node: verdict ok"
deadline=$((SECONDS + 180))
until [ "$(systemctl is-active "$NODE")" = active ] && [ "$("$H" status | python3 -I -c 'import json,sys; print(json.load(sys.stdin)["chain"].get("identity", {}).get("match"))')" = True ]; do
    [ "$SECONDS" -lt "$deadline" ] || fail "4) the node did not come back with its identity within 180 s"
    sleep 2
done
doctor node-restarted sudo -n
obs node-restarted
[ "$(systemctl show "$NODE" -p NRestarts --value)" -gt "$restarts0" ] && [ "$(status_of node.restarts)" = info ] \
    && [ "$(status_of node.unit)" = ok ] || fail "4) restarted node: node.unit $(status_of node.unit), node.restarts $(status_of node.restarts)"
pass "4) node killed (SIGKILL): node.unit warn 'run doctor again' while systemd waits to restart it, verdict $(verdict); after the restart node.unit ok and node.restarts info"

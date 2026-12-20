#!/usr/bin/env bash
# Bridge ownership and settings checks on the fit VM (node + Bridge role). Run as the test controller with sudo -n:
#   bridge_checks.sh pre  EVIDENCE   node installed, Bridge not set up: foreign unit, foreign settings and a busy
#                                    Stratum port are refused; Bridge actions before setup are refused; doctor shows
#                                    bridge.* not_applicable before setup and bridge.ownership fail for a foreign unit
#   bridge_checks.sh post EVIDENCE   after the browser set up, started and reconfigured the Bridge: invalid, unknown,
#                                    fixed and stale settings changes write nothing; the running Bridge is the sealed one
# Observations go to $EVIDENCE/bridge-checks.jsonl, PASS/FAIL lines to $EVIDENCE/bridge-checks.log; the first failure
# stops the script. Only fixtures this script created are removed, and only while they are what it created.
set -euo pipefail
MODE=${1:?usage: bridge_checks.sh pre|post EVIDENCE}
EVIDENCE=${2:?evidence dir}
H=/usr/local/bin/qaspa-operator
UNIT=qaspa-bridge.service
UNIT_FILE=/etc/systemd/system/$UNIT
YAML=/etc/qaspa/bridge.yaml
INSTANCE=/var/lib/qaspa-operator/instance.json
REPO=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
mkdir -p "$EVIDENCE"
JSONL=$EVIDENCE/bridge-checks.jsonl
log() { echo "$*" | tee -a "$EVIDENCE/bridge-checks.log"; }
pass() { log "PASS [bridge $MODE] $*"; }
fail() { log "FAIL [bridge $MODE] $*"; exit 1; }
obs() { python3 -I -c 'import json,sys
a=sys.argv[1:]; rec={"mode":a[0],"case":a[1]}
for k,v in zip(a[2::2],a[3::2]):
    try: rec[k]=json.loads(v) if v[:1] in "{[" and v else v
    except ValueError: rec[k]=v
print(json.dumps(rec, sort_keys=True))' "$MODE" "$@" >> "$JSONL"; }
field() { python3 -I -c 'import json,sys
t=sys.stdin.read().strip()
try: v=json.loads(t) if t else {}
except ValueError: v=json.loads(t.splitlines()[-1])
for k in sys.argv[1].split("."): v = v.get(k) if isinstance(v, dict) else None
print("" if v is None else (json.dumps(v) if isinstance(v, (bool, list, dict)) else v))' "$1"; }
run() { set +e; out=$("$@" 2>>"$EVIDENCE/bridge-checks.stderr"); code=$?; set -e; }
# The bridge.* checks of a doctor --json answer in $out, sorted: "id=status ..."
bridge_statuses() { python3 -I -c 'import json,sys
d=json.loads(sys.argv[1]); print(" ".join(sorted(c["id"]+"="+c["status"] for c in d["checks"] if c["id"].startswith("bridge."))))' "$out"; }
new_id() { cat /proc/sys/kernel/random/uuid; }
present() { sudo -n test -e "$1" || sudo -n test -L "$1"; }
rsha() { sudo -n cat "$1" | sha256sum | cut -c1-64; }
# Run manifest (Goal §5): every resource this script creates is recorded while QASPA_FIT_RUN_DIR is set.
rec() { [ -z "${QASPA_FIT_RUN_DIR:-}" ] || python3 -I "$REPO/operator/fit/run_manifest.py" add "$QASPA_FIT_RUN_DIR" "$@"; }
unrec() { [ -z "${QASPA_FIT_RUN_DIR:-}" ] || python3 -I "$REPO/operator/fit/run_manifest.py" release "$QASPA_FIT_RUN_DIR" "$@"; }
refused() { # CASE SUBSTRING: exit 3, refused (immediate or recorded), message mentions SUBSTRING
    local msg
    msg="$(field message <<<"$out") $(field operation.message <<<"$out")"
    obs "$1" exit "$code" result "$(tail -n 1 <<<"$out")"
    [ "$code" = 3 ] && { [ "$(field result <<<"$out")" = refused ] || [ "$(field operation.outcome <<<"$out")" = refused ]; } \
        && [[ "$msg" == *"$2"* ]] || fail "$1: expected a refusal mentioning '$2': $code $out"
}
CLEANUPS=()
cleanup() {
    local i
    for ((i = ${#CLEANUPS[@]} - 1; i >= 0; i--)); do eval "${CLEANUPS[$i]}" || log "cleanup step failed: ${CLEANUPS[$i]}"; done
}
trap cleanup EXIT

if [ "$MODE" = pre ]; then
    [ "$(sudo -n cat "$INSTANCE" | field stage)" = final ] || fail "precondition: no completed owned node installation"
    ! present "$UNIT_FILE" && ! present "$YAML" || fail "precondition: a Bridge unit or settings file already exists"
    nothing() { # CASE: no Bridge unit, settings, or runtime directory was created
        ! present "$UNIT_FILE" && ! present "$YAML" && ! present /run/qaspa-bridge \
            && [ "$(systemctl is-enabled "$UNIT" 2>/dev/null || true)" != enabled ] || fail "$1: the refusal created Bridge state"
    }
    run sudo -n "$H" act start --service bridge --op-id "$(new_id)"
    refused start-before-setup "not set up"
    run sudo -n "$H" config set min_share_diff=2048 --base-revision "$(printf '0%.0s' {1..64})" --service bridge --op-id "$(new_id)"
    refused config-before-setup "not set up"
    nothing before-setup
    pass "before setup: act start and config set for the Bridge are refused (exit 3); nothing created"
    # doctor (plan 2.3): a Bridge that is not set up makes every bridge.* check not_applicable, never a failure
    run sudo -n "$H" doctor --json
    printf '%s\n' "$out" > "$EVIDENCE/doctor-bridge-not-set-up.json"
    obs doctor-not-set-up exit "$code" checks "$(bridge_statuses)"
    [ "$(bridge_statuses)" = "bridge.binary=not_applicable bridge.ownership=not_applicable bridge.stratum=not_applicable bridge.unit=not_applicable bridge.workers=not_applicable" ] \
        || fail "doctor before setup: $(bridge_statuses) (exit $code)"
    pass "doctor before setup: every bridge.* check is not_applicable (Bridge not set up); doctor exit $code"

    # a) a foreign qaspa-bridge.service without this installation's marker
    printf '# fit fixture: a foreign Bridge unit without the qaspa-operator marker\n[Service]\nType=oneshot\nExecStart=/bin/true\n' \
        | sudo -n tee "$UNIT_FILE" >/dev/null
    sudo -n systemctl daemon-reload
    rec file "$UNIT_FILE"
    fsha=$(rsha "$UNIT_FILE")
    remove_foreign_unit() {
        if [ "$(rsha "$UNIT_FILE" 2>/dev/null)" = "$fsha" ]; then sudo -n rm -f -- "$UNIT_FILE" && unrec file "$UNIT_FILE"; sudo -n systemctl daemon-reload
        else log "foreign Bridge unit fixture changed; left in place for inspection"; fi
    }
    CLEANUPS+=(remove_foreign_unit)
    run sudo -n "$H" bridge setup --op-id "$(new_id)"
    refused foreign-unit "foreign Bridge unit"
    [ "$(rsha "$UNIT_FILE")" = "$fsha" ] && ! present "$YAML" && [ "$(systemctl is-active "$UNIT" || true)" != active ] \
        || fail "a) the foreign unit was changed, started, or settings were written"
    run sudo -n "$H" act start --service bridge --op-id "$(new_id)"
    refused foreign-unit-start "foreign Bridge unit"
    run sudo -n "$H" doctor --json
    printf '%s\n' "$out" > "$EVIDENCE/doctor-bridge-foreign.json"
    obs doctor-foreign exit "$code" checks "$(bridge_statuses)"
    [ "$code" = 11 ] && [[ " $(bridge_statuses) " == *" bridge.ownership=fail "* ]] && [[ "$(bridge_statuses)" != *not_applicable* ]] \
        || fail "a) doctor with a foreign unit: $(bridge_statuses) (exit $code)"
    [ "$(systemctl is-active "$UNIT" || true)" = inactive ] && [ -z "$(systemctl show "$UNIT" -p InvocationID --value)" ] \
        || fail "a) the foreign unit was started"
    remove_foreign_unit
    unset 'CLEANUPS[${#CLEANUPS[@]}-1]'
    pass "a) a qaspa-bridge.service without the ownership marker is refused by setup and by start (exit 3); untouched, not started"

    # b) a settings file that is not the operator's canonical form: the Bridge's own example config.yaml
    sudo -n install -m 0644 "$REPO/bridge/config.yaml" "$YAML"
    rec file "$YAML"
    ysha=$(rsha "$YAML")
    remove_foreign_yaml() {
        if [ "$(rsha "$YAML" 2>/dev/null)" = "$ysha" ]; then sudo -n rm -f -- "$YAML" && unrec file "$YAML"
        else log "foreign settings fixture changed; left in place for inspection"; fi
    }
    CLEANUPS+=(remove_foreign_yaml)
    run sudo -n "$H" bridge setup --op-id "$(new_id)"
    refused foreign-settings "is not ours"
    [ "$(rsha "$YAML")" = "$ysha" ] && ! present "$UNIT_FILE" || fail "b) the foreign settings were overwritten or a unit was written"
    remove_foreign_yaml
    unset 'CLEANUPS[${#CLEANUPS[@]}-1]'
    pass "b) an existing bridge.yaml that is not the canonical form (the Bridge's example config) is refused, not overwritten"

    # c) the Stratum port is already in use by another process (our own listener fixture)
    python3 -I -c 'import socket,time; s=socket.socket(); s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1); s.bind(("127.0.0.1", 5555)); s.listen(); time.sleep(600)' &
    lpid=$!
    rec process "$lpid"
    stop_listener() { kill "$lpid" 2>/dev/null || true; wait "$lpid" 2>/dev/null || true; unrec process "$lpid"; }
    CLEANUPS+=(stop_listener)
    for _ in $(seq 1 50); do grep -q ':15B3 00000000:0000 0A' /proc/net/tcp && break; sleep 0.1; done
    run sudo -n "$H" bridge setup --op-id "$(new_id)"
    refused busy-port "5555"
    nothing busy-port
    stop_listener
    unset 'CLEANUPS[${#CLEANUPS[@]}-1]'
    pass "c) setup with 127.0.0.1:5555 held by another process is refused (exit 3); no unit or settings written; fixture listener stopped"
    exit 0
fi

# ------------------------------------------------------------------------------------------------
# post: the Bridge was set up, started and reconfigured from the browser.
id=$(sudo -n cat "$INSTANCE" | field id)
grep -qx "# qaspa-operator: owned instance $id" "$UNIT_FILE" || fail "ownership: the unit lacks this installation's marker"
node_bin=$(sudo -n cat "$INSTANCE" | field artifact.node_bin)
exec_line=$(grep '^ExecStart=' "$UNIT_FILE")
[ "$exec_line" = "ExecStart=$node_bin/stratum-bridge --node-mode external --config /run/qaspa-bridge/bridge.yaml" ] \
    || fail "ownership: unexpected ExecStart $exec_line"
pid=$(systemctl show "$UNIT" -p MainPID --value)
[ "$pid" != 0 ] || fail "the Bridge is not running"
running_sha=$(sudo -n sha256sum "/proc/$pid/exe" | cut -c1-64)
listed=$(sed -n 's/^\([0-9a-f]\{64\}\)  stratum-bridge$/\1/p' "$node_bin/SHA256SUMS")
obs sealed-binary pid "$pid" exe "$(sudo -n readlink "/proc/$pid/exe")" running_sha "$running_sha" listed "$listed" exec "$exec_line"
[ -n "$listed" ] && [ "$running_sha" = "$listed" ] || fail "the running Bridge is not the node-bin's sealed stratum-bridge"
pass "the running Bridge is node-bin's sealed stratum-bridge (sha $running_sha); unit marker = instance $id; one settings source"

view() { "$H" config show --service bridge; }
v=$(view)
rev=$(field revision <<<"$v")
[ "$rev" = "$(rsha "$YAML")" ] && [ "$(field status <<<"$v")" = ok ] && [ "$(field restart_required <<<"$v")" = false ] \
    || fail "config view: $v"
ysha=$(rsha "$YAML")
cases=(
    "invalid 2 min_share_diff=0"
    "invalid 2 stratum_listen=10.0.0.1:5555"
    "invalid 2 stratum_listen=0.0.0.0:3030"
    "invalid 2 payout_address=x"
    "refused 3 dashboard_listen=0.0.0.0:3030"
    "refused 3 node_rpc=127.0.0.1:1"
    "refused 3 profile=pq-testnet"
)
for c in "${cases[@]}"; do
    read -r kind want kv <<<"$c"
    run sudo -n "$H" config set "$kv" --base-revision "$rev" --service bridge --op-id "$(new_id)"
    obs settings-refusal change "$kv" exit "$code" result "$(tail -n 1 <<<"$out")"
    [ "$code" = "$want" ] && [ "$(field result <<<"$out")" = "$kind" ] && [ "$(rsha "$YAML")" = "$ysha" ] \
        || fail "settings: $kv expected $kind/$want: $code $out"
done
run sudo -n "$H" config set min_share_diff=1024 --base-revision "$(printf 'f%.0s' {1..64})" --service bridge --op-id "$(new_id)"
obs stale-revision exit "$code" result "$(tail -n 1 <<<"$out")"
[ "$code" = 4 ] && [ "$(field operation.outcome <<<"$out")" = conflict ] && [ "$(rsha "$YAML")" = "$ysha" ] || fail "stale revision: $code $out"
pass "settings: invalid values, an unknown key and fixed keys are refused before any write (exit 2/3); a stale revision is a recorded conflict (exit 4); bridge.yaml unchanged"

#!/usr/bin/env bash
# Installed node-settings contract (operator contract v1 §C/§D), run as the test controller with sudo -n
# after the bootstrap, with the node running:   config_checks.sh EVIDENCE
# Every check prints PASS/FAIL; the first failure stops the script. The effective value is observed
# independently from /proc/<MainPID>/cmdline of the unit; systemd InvocationID shows whether a restart happened.
# The script leaves every editable setting at its default (outpeers 8) and the unit running.
set -euo pipefail
EVIDENCE=${1:?evidence dir}
H=/usr/local/bin/qaspa-operator
UNIT=qaspa-node.service
ENV_FILE=/etc/qaspa/node.env
PREV_FILE=/etc/qaspa/node.env.prev
FIELD_ORDER="profile appdir rpc_listen borsh_listen p2p_listen outpeers maxinpeers ram_scale log_level"
mkdir -p "$EVIDENCE"
log() { echo "$*" | tee -a "$EVIDENCE/config-checks.log"; }
pass() { log "PASS $*"; }
fail() { log "FAIL $*"; exit 1; }
inv() { systemctl show "$UNIT" -p InvocationID --value; }
active() { systemctl show "$UNIT" -p ActiveState --value; }
field() { python3 -c 'import json,sys; v=json.loads(sys.stdin.read().strip().splitlines()[-1])
for k in sys.argv[1].split("."): v = v.get(k) if isinstance(v, dict) else None
print("" if v is None else (json.dumps(v) if isinstance(v, bool) else v))' "$1"; }
# One settings row of a config view: fget KEY ATTR (saved|effective|default|kind|...); null prints as empty.
fget() { python3 -c 'import json,sys; v=json.loads(sys.stdin.read().strip().splitlines()[-1])
row=[f for f in v.get("fields") or [] if f.get("key")==sys.argv[1]]
x=row[0].get(sys.argv[2]) if len(row)==1 else "<missing>"
print("" if x is None else x)' "$1" "$2"; }
run() { set +e; out=$("$@" 2>>"$EVIDENCE/config-checks.stderr"); code=$?; set -e; echo "$out" >> "$EVIDENCE/config-checks.jsonl"; }
fsha() { sha256sum < "$1" | cut -c1-64; }
show() { run "$H" config show; [ "$code" = 0 ] || fail "config show exited $code: $out"; view=$out; }
# Values of FLAG in the running unit's argv (independent of the helper); empty when not running.
cmdline() {
    local pid
    pid=$(systemctl show "$UNIT" -p MainPID --value)
    [ -n "$pid" ] && [ "$pid" != 0 ] || { echo "not-running"; return; }
    python3 -c 'import sys
argv=open(f"/proc/{sys.argv[1]}/cmdline","rb").read().split(b"\0")
vals=[a.decode()[len(sys.argv[2])+1:] for a in argv if a.decode().startswith(sys.argv[2]+"=")]
print(",".join(vals))' "$pid" "$1"
}
new_id() { cat /proc/sys/kernel/random/uuid; }

# --- read-only view -----------------------------------------------------------------------------
show
rev0=$(field revision <<<"$view")
file0=$(fsha "$ENV_FILE")
inv0=$(inv)
problems=$(python3 -c '
import json, re, sys
v = json.loads(sys.stdin.read().strip().splitlines()[-1])
order = sys.argv[1].split()
p = []
def bad(what, value): p.append("%s %r" % (what, value))
if v.get("schema") != "qaspa.operator.config-view.v1": bad("schema", v.get("schema"))
if v.get("status") != "ok": bad("status", [v.get("status"), v.get("reason")])
if not re.fullmatch(r"[0-9a-f]{64}", str(v.get("revision"))): bad("revision", v.get("revision"))
if v.get("file") != "/etc/qaspa/node.env": bad("file", v.get("file"))
keys = [f.get("key") for f in v.get("fields") or []]
if keys != order: bad("fields", keys)
eff = v.get("effective") or {}
if eff.get("status") != "ok": bad("effective", eff)
if v.get("restart_required") is not False: bad("restart_required", v.get("restart_required"))
kinds = {"profile": "bootstrap-only", "appdir": "bootstrap-only", "rpc_listen": "read-only", "borsh_listen": "read-only",
         "p2p_listen": "read-only", "outpeers": "editable", "maxinpeers": "editable", "ram_scale": "editable", "log_level": "editable"}
defaults = {"outpeers": "8", "maxinpeers": "16", "ram_scale": "0.3", "log_level": "info"}
for f in v.get("fields") or []:
    k = f.get("key")
    if f.get("kind") != kinds.get(k): bad(k + " kind", f.get("kind"))
    if f.get("saved") is None or str(f.get("saved")) != str(f.get("effective")): bad(k + " saved/effective", [f.get("saved"), f.get("effective")])
    if k in defaults and (str(f.get("saved")) != defaults[k] or str(f.get("default")) != defaults[k]):
        bad(k + " saved/default (expected " + defaults[k] + ")", [f.get("saved"), f.get("default")])
print("; ".join(p))' "$FIELD_ORDER" <<<"$view")
[ -z "$problems" ] || fail "config show contract: $problems :: $view"
[ "$rev0" = "$file0" ] || fail "revision $rev0 is not the sha256 of $ENV_FILE ($file0)"
[ "$(field effective.invocation_id <<<"$view")" = "$inv0" ] && [ "$(cmdline --outpeers)" = 8 ] \
    || fail "effective source is not the running unit: $(cmdline --outpeers) $view"
pass "unprivileged config show: schema, revision = sha256(node.env), 9 fields in table order, defaults, effective = saved = /proc cmdline, restart not required"

# --- nothing is written for invalid, refused or stale requests ----------------------------------
unchanged() {
    show
    [ "$(field revision <<<"$view")" = "$rev0" ] && [ "$(fsha "$ENV_FILE")" = "$file0" ] && [ "$(inv)" = "$inv0" ] \
        || fail "$1 changed settings or the unit: $(fsha "$ENV_FILE") $(inv) $view"
}
run "$H" config set outpeers=9 --base-revision "$rev0"
[ "$code" = 3 ] && [ "$(field result <<<"$out")" = refused ] || fail "non-root config set: $code $out"
unchanged "non-root config set"
pass "non-root config set is refused by the helper (exit 3); node.env bytes and revision unchanged"

for args in "bogus=1" "outpeers=9 bogus=1"; do
    # shellcheck disable=SC2086 # deliberate word splitting of the KEY=VALUE list
    run sudo -n "$H" config set $args --base-revision "$rev0"
    [ "$code" = 2 ] && [ "$(field result <<<"$out")" = invalid ] || fail "unknown key ($args): $code $out"
    unchanged "unknown key ($args)"
done
pass "an unknown key (alone or next to a valid one) is invalid (exit 2); nothing written"

for kv in outpeers=99 ram_scale=0.123 log_level=loud; do
    run sudo -n "$H" config set "$kv" --base-revision "$rev0"
    [ "$code" = 2 ] && [ "$(field result <<<"$out")" = invalid ] || fail "bad value $kv: $code $out"
    unchanged "bad value $kv"
done
pass "out-of-range or malformed values (outpeers=99, ram_scale=0.123, log_level=loud) are invalid (exit 2); nothing written"

for kv in profile=pq-testnet appdir=/tmp/x rpc_listen=0.0.0.0:16610; do
    run sudo -n "$H" config set "$kv" --base-revision "$rev0"
    [ "$code" = 3 ] && [ "$(field result <<<"$out")" = refused ] || fail "bootstrap-only/read-only $kv: $code $out"
    unchanged "bootstrap-only/read-only $kv"
done
pass "bootstrap-only (profile, appdir) and read-only (rpc_listen) keys are refused (exit 3); nothing written"

stale=$(printf 'stale-%s' "$rev0" | sha256sum | cut -c1-64)
run sudo -n "$H" config set outpeers=9 --base-revision "$stale"
# The conflict is either the immediate result or a recorded final/conflict operation that changed nothing.
[ "$code" = 4 ] && { [ "$(field result <<<"$out")" = conflict ] || [ "$(field operation.outcome <<<"$out")" = conflict ]; } \
    && [[ "$out" == *"stale config"* ]] || fail "stale base revision: $code $out"
unchanged "stale base revision"
pass "a stale --base-revision conflicts (exit 4); nothing written"

# --- saved, restart pending, then applied by a controlled restart --------------------------------
op_a=$(new_id)
run sudo -n "$H" config set outpeers=9 --base-revision "$rev0" --op-id "$op_a"
[ "$code" = 0 ] && [ "$(field result <<<"$out")" = recorded ] && [ "$(field operation.state <<<"$out")" = final ] \
    && [ "$(field operation.outcome <<<"$out")" = succeeded ] && [ "$(field operation.action <<<"$out")" = config ] \
    && [ "$(field operation.id <<<"$out")" = "$op_a" ] && [ "$(field operation.params.set.outpeers <<<"$out")" = 9 ] \
    && [ "$(field operation.params.base_revision <<<"$out")" = "$rev0" ] && [ "$(field operation.params.restart <<<"$out")" = false ] \
    && [[ "$(field operation.message <<<"$out")" == *"restart required"* ]] || fail "save without restart: $code $out"
show
rev1=$(field revision <<<"$view")
[ "$rev1" != "$rev0" ] && [ "$rev1" = "$(fsha "$ENV_FILE")" ] && [ "$(fget outpeers saved <<<"$view")" = 9 ] \
    && [ "$(fget outpeers effective <<<"$view")" = 8 ] && [ "$(field restart_required <<<"$view")" = true ] \
    && [ "$(field previous_revision <<<"$view")" = "$rev0" ] || fail "saved state after save: $view"
[ "$(inv)" = "$inv0" ] && [ "$(cmdline --outpeers)" = 8 ] || fail "save without --restart touched the unit: $(inv) $(cmdline --outpeers)"
[ "$(fsha "$PREV_FILE")" = "$file0" ] || fail "$PREV_FILE does not hold the previous bytes"
pass "save without --restart: final/succeeded 'restart required', new revision, saved 9 / effective 8, same invocation, node.env.prev = previous bytes"

run sudo -n "$H" act restart
[ "$code" = 0 ] && [ "$(field operation.outcome <<<"$out")" = succeeded ] || fail "restart to apply: $code $out"
inv1=$(inv)
show
[ "$inv1" != "$inv0" ] && [ "$(cmdline --outpeers)" = 9 ] && [ "$(fget outpeers effective <<<"$view")" = 9 ] \
    && [ "$(field restart_required <<<"$view")" = false ] && [ "$(field effective.invocation_id <<<"$view")" = "$inv1" ] \
    || fail "after restart: $(cmdline --outpeers) $view"
pass "act restart applies the saved value: /proc cmdline --outpeers=9, effective 9, restart not required"

run sudo -n "$H" config set outpeers=7 --base-revision "$rev1" --op-id "$op_a"
[ "$code" = 4 ] && [ "$(field result <<<"$out")" = conflict ] || fail "op-id reuse with other params: $code $out"
show
[ "$(field revision <<<"$view")" = "$rev1" ] && [ "$(inv)" = "$inv1" ] || fail "op-id reuse changed state: $view"
pass "reusing an operation ID with different parameters conflicts (exit 4); nothing written or restarted"

run sudo -n "$H" config set outpeers=9 --base-revision "$rev0" --op-id "$op_a"
[ "$code" = 0 ] && [ "$(field result <<<"$out")" = existing ] && [ "$(field operation.id <<<"$out")" = "$op_a" ] \
    && [ "$(field operation.outcome <<<"$out")" = succeeded ] || fail "op-id replay: $code $out"
show
[ "$(field revision <<<"$view")" = "$rev1" ] && [ "$(inv)" = "$inv1" ] || fail "op-id replay changed state: $view"
pass "replaying the same operation ID and parameters returns the recorded result; nothing executed again"

# --- save with --restart while running ---------------------------------------------------------
op_b=$(new_id)
run sudo -n "$H" config set outpeers=10 --base-revision "$rev1" --restart --op-id "$op_b"
[ "$code" = 0 ] && [ "$(field operation.state <<<"$out")" = final ] && [ "$(field operation.outcome <<<"$out")" = succeeded ] \
    && [ "$(field operation.params.restart <<<"$out")" = true ] || fail "save with --restart: $code $out"
inv2=$(inv)
show
rev2=$(field revision <<<"$view")
[ "$inv2" != "$inv1" ] && [ "$(active)" = active ] && [ "$(cmdline --outpeers)" = 10 ] && [ "$(fget outpeers saved <<<"$view")" = 10 ] \
    && [ "$(fget outpeers effective <<<"$view")" = 10 ] && [ "$(field restart_required <<<"$view")" = false ] \
    && [ "$rev2" = "$(fsha "$ENV_FILE")" ] || fail "after save with --restart: $(cmdline --outpeers) $view"
pass "config set --restart on a running unit: new invocation, /proc cmdline --outpeers=10, effective = saved"

run sudo -n "$H" config set outpeers=10 --base-revision "$rev1" --restart --op-id "$op_b"
[ "$code" = 0 ] && [ "$(field result <<<"$out")" = existing ] && [ "$(inv)" = "$inv2" ] || fail "replay of a restarting op: $code $out"
pass "replaying a config --restart operation ID does not restart a second time"

# --- a stopped unit stays stopped and keeps the new settings for its next start -------------------
run sudo -n "$H" act stop
[ "$code" = 0 ] && [ "$(field operation.outcome <<<"$out")" = succeeded ] && [ "$(active)" != active ] || fail "stop: $code $out"
stopped_inv=$(inv)
file2=$(fsha "$ENV_FILE")
run sudo -n "$H" config set outpeers=8 --base-revision "$rev2" --restart
[ "$code" = 0 ] && [ "$(field operation.state <<<"$out")" = final ] && [ "$(field operation.outcome <<<"$out")" = succeeded ] \
    && [[ "$(field operation.message <<<"$out")" == *stopped* ]] || fail "save --restart while stopped: $code $out"
show
rr=$(field restart_required <<<"$view")
[ "$(active)" != active ] && [ "$(inv)" = "$stopped_inv" ] && [ "$(cmdline --outpeers)" = not-running ] \
    && [ "$(fget outpeers saved <<<"$view")" = 8 ] && [ "$(field effective.status <<<"$view")" = unavailable ] \
    && { [ "$rr" = true ] || [ -z "$rr" ]; } && [ "$(fsha "$PREV_FILE")" = "$file2" ] \
    || fail "stopped unit after save --restart: active=$(active) $view"
pass "config set --restart on a stopped unit saves 8, does not start it, effective unavailable, restart_required ${rr:-null}"

run sudo -n "$H" act start
[ "$code" = 0 ] && [ "$(field operation.outcome <<<"$out")" = succeeded ] || fail "start: $code $out"
show
[ "$(active)" = active ] && [ "$(cmdline --outpeers)" = 8 ] && [ "$(fget outpeers effective <<<"$view")" = 8 ] \
    && [ "$(field restart_required <<<"$view")" = false ] || fail "after start: $(cmdline --outpeers) $view"
pass "the next start uses the saved settings: /proc cmdline --outpeers=8, effective 8"

# --- detached settings (as the page sends them): same-ID retry and a new stale request ------------------------
# Review 4907258751: a retry of a successful detached change with the same ID, parameters and original base revision
# returns the original receipt (no second write, no restart); a new ID with that now stale revision is a recorded
# conflict that changes nothing.
follow() { # follow ID: the operation's receipt once it is no longer pending
    local _
    for _ in $(seq 1 300); do
        run sudo -n "$H" op --id "$1"
        [ "$(field operation.state <<<"$out")" = pending ] || return 0
        sleep 1
    done
    fail "operation $1 still pending: $out"
}
show
rev_d0=$(field revision <<<"$view")
inv_d0=$(inv)
op_d=$(new_id)
run sudo -n "$H" config set outpeers=11 --base-revision "$rev_d0" --restart --op-id "$op_d" --detach
[ "$code" = 0 ] && [ "$(field result <<<"$out")" = submitted ] || fail "detached config submission: $code $out"
follow "$op_d"
[ "$code" = 0 ] && [ "$(field operation.state <<<"$out")" = final ] && [ "$(field operation.outcome <<<"$out")" = succeeded ] \
    || fail "detached config outcome: $code $out"
receipt=$(field operation.message <<<"$out")
updated=$(field operation.updated_at <<<"$out")
show
rev_d1=$(field revision <<<"$view")
file_d1=$(fsha "$ENV_FILE")
inv_d1=$(inv)
[ "$rev_d1" != "$rev_d0" ] && [ "$inv_d1" != "$inv_d0" ] && [ "$(cmdline --outpeers)" = 11 ] \
    || fail "after the detached change: $(cmdline --outpeers) $(inv) $view"
pass "detached config set --restart: final/succeeded, new revision, new invocation, /proc cmdline --outpeers=11"

run sudo -n "$H" config set outpeers=11 --base-revision "$rev_d0" --restart --op-id "$op_d" --detach
[ "$code" = 0 ] && [ "$(field result <<<"$out")" = existing ] && [ "$(field operation.id <<<"$out")" = "$op_d" ] \
    && [ "$(field operation.outcome <<<"$out")" = succeeded ] && [ "$(field operation.message <<<"$out")" = "$receipt" ] \
    && [ "$(field operation.updated_at <<<"$out")" = "$updated" ] || fail "detached same-ID retry: $code $out"
log "  same-ID retry receipt: $out"
show
[ "$(field revision <<<"$view")" = "$rev_d1" ] && [ "$(fsha "$ENV_FILE")" = "$file_d1" ] && [ "$(inv)" = "$inv_d1" ] \
    || fail "the detached same-ID retry changed settings or restarted: $(fsha "$ENV_FILE") $(inv) $view"
pass "detached retry with the same ID, parameters and original revision returns the original receipt (existing, succeeded); node.env bytes, revision and invocation unchanged"

op_s=$(new_id)
run sudo -n "$H" config set outpeers=11 --base-revision "$rev_d0" --restart --op-id "$op_s" --detach
[ "$code" = 0 ] || [ "$code" = 4 ] || fail "detached stale submission: $code $out"
follow "$op_s"
[ "$code" = 4 ] && [ "$(field operation.state <<<"$out")" = final ] && [ "$(field operation.outcome <<<"$out")" = conflict ] \
    && [[ "$(field operation.message <<<"$out")" == *"stale config"* ]] || fail "detached stale revision: $code $out"
log "  distinct-ID stale receipt: $out"
show
[ "$(field revision <<<"$view")" = "$rev_d1" ] && [ "$(fsha "$ENV_FILE")" = "$file_d1" ] && [ "$(inv)" = "$inv_d1" ] \
    || fail "the detached stale request changed settings or restarted: $(fsha "$ENV_FILE") $(inv) $view"
pass "a distinct ID with the stale revision is a recorded final/conflict (exit 4); node.env bytes, revision and invocation unchanged"

run sudo -n "$H" config set outpeers=8 --base-revision "$rev_d1" --restart
[ "$code" = 0 ] && [ "$(field operation.outcome <<<"$out")" = succeeded ] && [ "$(cmdline --outpeers)" = 8 ] \
    || fail "back to outpeers 8: $code $out"
show # the final-state check below reads this view
pass "outpeers back to 8 with a restart"

# --- final state: defaults, effective = saved ------------------------------------------------------
problems=$(python3 -c '
import json, sys
v = json.loads(sys.stdin.read().strip().splitlines()[-1])
d = {"outpeers": "8", "maxinpeers": "16", "ram_scale": "0.3", "log_level": "info"}
print("; ".join("%s %r/%r" % (f["key"], f.get("saved"), f.get("effective")) for f in v["fields"]
                if f["key"] in d and not (str(f.get("saved")) == str(f.get("effective")) == d[f["key"]])))' <<<"$view")
[ -z "$problems" ] && [ "$(field effective.status <<<"$view")" = ok ] || fail "settings not left at defaults: $problems $view"
pass "settings left at defaults with effective = saved and the unit running"

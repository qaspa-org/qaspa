#!/usr/bin/env bash
# Installed update A -> B of the owned node instance (operator contract v1 §B/§D/§E, Goal §4 failure matrix).
# Run as the test controller (runner user) with sudo -n, after the normal bootstrap of A with the node and the
# fixture miner running:
#   update_checks.sh EVIDENCE A_TAR A_SEAL A_COMMIT B_TAR B_SEAL B_COMMIT
# A and B are different real commits (A = B's parent). Negative cases use artifacts re-sealed from a B extraction
# with operator/release/build-node-role.py reseal (NEGATIVE TESTS ONLY); case 4 is a SYNTHETIC failing B whose
# kaspad is a copy of /usr/bin/false; case 5c adds the test-only QASPA_OPERATOR_FAULT=restore-a-start to it (A's start
# fails during the recovery) and, while that recovery is unresolved, checks that ordinary node requests are refused and
# that a SIMULATED B unit (labelled) is skipped by the unit's activation check, also (DISPOSABLE GUEST, labelled) with the
# installation record unavailable to the service user or truncated, before the exact record is restored; 5d/8 set up and start the Bridge on A,
# then observe it across the update; 9 interrupts an update B -> A with the test-only QASPA_OPERATOR_FAULT=switched and
# checks that ordinary requests (CLI, the Cockpit page's detached call, config set) are refused until the same update
# resumes, after an ungated act stop, starting and verifying the target the interrupted attempt required running; 10 uses the test-only QASPA_OPERATOR_FAULT=a-unit-not-restorable (a failed B whose A unit cannot be restored:
# record failed with B's unit installed), then the same-A reinstall and an explicit start; 11 uses a SYNTHETIC stalled B
# (kaspad is a minimal ELF that only waits: active, never verified) with the test-only QASPA_OPERATOR_FAULT
# restoring-unpublished / restoring-unsynced / restoring-unconfirmed (the restoring record not replaced, not durable,
# replaced but reported failed); in 11b the stalled B's automatic restart after a SIMULATED kill also meets a record
# unavailable to the service user (DISPOSABLE GUEST, labelled) and is skipped. Each case records JSON lines in $EVIDENCE/update-checks.jsonl and a PASS/FAIL
# line in $EVIDENCE/update-checks.log; the first failure stops the script. Only this run's scratch dirs are removed;
# nothing under /opt/qaspa is deleted. While QASPA_FIT_RUN_DIR is set, every scratch dir is recorded in the run
# manifest (Goal §5) right after creation and released when this script removes it, so a job that stops here is still
# cleaned by manifest.
set -euo pipefail
EVIDENCE=${1:?usage: update_checks.sh EVIDENCE A_TAR A_SEAL A_COMMIT B_TAR B_SEAL B_COMMIT}
A_TAR=${2:?A tar}
A_SEAL=${3:?A seal}
A_COMMIT=${4:?A commit}
B_TAR=${5:?B tar}
B_SEAL=${6:?B seal}
B_COMMIT=${7:?B commit}
REPO=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
BUILD=$REPO/operator/release/build-node-role.py
H=/usr/local/bin/qaspa-operator
UNIT=qaspa-node.service
UNIT_FILE=/etc/systemd/system/$UNIT
APPDIR=/var/lib/qaspa/node
STATE=/var/lib/qaspa-operator
INSTANCE=$STATE/instance.json
NODE_ENV=/etc/qaspa/node.env
NODE_BINS=/opt/qaspa/node-bin
A_SHORT=${A_COMMIT:0:7}
B_SHORT=${B_COMMIT:0:7}

mkdir -p "$EVIDENCE"
JSONL=$EVIDENCE/update-checks.jsonl
log() { echo "$*" | tee -a "$EVIDENCE/update-checks.log"; }
pass() { log "PASS $*"; }
fail() { log "FAIL $*"; exit 1; }
for s in "$A_SEAL" "$B_SEAL"; do [[ "$s" =~ ^[0-9a-f]{64}$ ]] || fail "seal must be 64 lowercase hex: $s"; done
for c in "$A_COMMIT" "$B_COMMIT"; do [[ "$c" =~ ^[0-9a-f]{40}$ ]] || fail "commit must be 40 lowercase hex: $c"; done
[ "$A_COMMIT" != "$B_COMMIT" ] && [ "$A_SHORT" != "$B_SHORT" ] || fail "A and B must be different commits with different short hashes"
[ -f "$A_TAR" ] && [ -f "$B_TAR" ] && [ -f "$BUILD" ] || fail "missing A tar, B tar or $BUILD"
B_TAR=$(cd "$(dirname "$B_TAR")" && pwd)/$(basename "$B_TAR")
# The node's RPC server_version carries no commit, so which artifact runs is observed as the SHA-256 of the running
# executable (/proc/<MainPID>/exe) against each artifact's sealed built-cli/kaspad line.
sealed_kaspad() { tar -xOf "$1" artifact-inputs.sha256 | awk '$2 == "built-cli/kaspad" {print $1}'; }
A_KASPAD=$(sealed_kaspad "$A_TAR")
B_KASPAD=$(sealed_kaspad "$B_TAR")
[[ "$A_KASPAD" =~ ^[0-9a-f]{64}$ && "$B_KASPAD" =~ ^[0-9a-f]{64}$ ]] || fail "no sealed built-cli/kaspad line in A or B"
[ "$A_KASPAD" != "$B_KASPAD" ] || fail "A and B carry the same kaspad bytes; not a genuine executable change"

# obs CASE KEY VALUE [KEY VALUE ...]: one JSON line; a VALUE that is a JSON object/array is embedded as JSON.
obs() {
    python3 -I -c 'import json,sys
a=sys.argv[1:]; rec={"case":a[0]}
for k,v in zip(a[1::2],a[2::2]):
    try: rec[k]=json.loads(v) if v[:1] in "{[" and v else v
    except ValueError: rec[k]=v
print(json.dumps(rec, sort_keys=True))' "$@" >> "$JSONL"
}
# field PATH: a dotted path in a JSON document on stdin (a whole file, or the last line of helper output).
field() { python3 -I -c 'import json,sys
t=sys.stdin.read().strip()
try: v=json.loads(t) if t else {}
except ValueError: v=json.loads(t.splitlines()[-1])
for k in sys.argv[1].split("."): v = v.get(k) if isinstance(v, dict) else None
print("" if v is None else (json.dumps(v) if isinstance(v, (bool, list, dict)) else v))' "$1"; }
inv() { systemctl show "$UNIT" -p InvocationID --value; }
active() { systemctl show "$UNIT" -p ActiveState --value; }
new_id() { cat /proc/sys/kernel/random/uuid; }
present() { sudo -n test -e "$1" || sudo -n test -L "$1"; }
rsha() { sudo -n cat "$1" | sha256sum | cut -c1-64; }
exec_path() { systemctl show "$UNIT" -p ExecStart --value | grep -o 'path=[^ ;]*' | head -n 1 | cut -d= -f2; }
# run CMD...: code/out, the result line recorded under the current case
run() { set +e; out=$("$@" 2>>"$EVIDENCE/update-checks.stderr"); code=$?; set -e; }
update() { run sudo -n "$H" update "$@"; }

rec() { [ -z "${QASPA_FIT_RUN_DIR:-}" ] || python3 -I "$REPO/operator/fit/run_manifest.py" add "$QASPA_FIT_RUN_DIR" "$@"; }
unrec() { [ -z "${QASPA_FIT_RUN_DIR:-}" ] || python3 -I "$REPO/operator/fit/run_manifest.py" release "$QASPA_FIT_RUN_DIR" "$@"; }
SCR=$(mktemp -d /var/tmp/qaspa-fit-update.XXXXXXXX)
rec dir "$SCR"
chmod 0755 "$SCR"
REINSTALL_DIRS=() # the reinstall fixtures' parents: removed on any exit, not only after their checks passed
cleanup() {
    local d
    for d in "${REINSTALL_DIRS[@]}"; do
        if [[ "$d" == /var/tmp/qaspa-fit-reinstall.* ]] && sudo -n test -d "$d"; then
            sudo -n chmod -R u+w "$d" && sudo -n rm -rf -- "$d" && unrec dir "$d"
        fi
    done
    if [[ "$SCR" == /var/tmp/qaspa-fit-update.* ]] && [ -d "$SCR" ]; then
        sudo -n chmod -R u+w "$SCR" && sudo -n rm -rf -- "$SCR" && unrec dir "$SCR"
    fi
}
trap cleanup EXIT
mkdir "$SCR/tool"
cat > "$SCR/tool/fixture.py" <<'PY'
"""Edits of an extracted B for negative update fixtures (stdlib only, never imports from the artifact)."""
import hashlib, json, os, shutil, struct, sys, tarfile


def norm(name):
    while name.startswith("./"):
        name = name[2:]
    return name


def extract(src, dest):
    os.makedirs(dest)
    with tarfile.open(src, "r:") as t:
        for m in t.getmembers():
            name = norm(m.name)
            if not name or name.startswith("/") or ".." in name.split("/") or not (m.isreg() or m.isdir()):
                raise SystemExit(f"unexpected member {m.name!r}")
            path = os.path.join(dest, name)
            if m.isdir():
                os.makedirs(path, exist_ok=True)
                continue
            os.makedirs(os.path.dirname(path), exist_ok=True)
            with open(path, "wb") as f:
                f.write(t.extractfile(m).read())
            os.chmod(path, 0o755 if m.mode & 0o111 else 0o644)


def seal(src):
    with tarfile.open(src, "r:") as t:
        for m in t.getmembers():
            if norm(m.name) == "artifact-inputs.sha256":
                return hashlib.sha256(t.extractfile(m).read()).hexdigest()
    raise SystemExit("no artifact-inputs.sha256")


def manifest(root, edit):
    path = os.path.join(root, "release-manifest.json")
    with open(path) as f:
        value = json.load(f)
    report = edit(value)
    with open(path, "w") as f:
        f.write(json.dumps(value, indent=2, sort_keys=True) + "\n")
    return report


def set_commit(root, commit):
    old = open(os.path.join(root, "source.txt")).read().strip()
    with open(os.path.join(root, "source.txt"), "w") as f:
        f.write(commit + "\n")
    def edit(m):
        m["source"]["commit"] = commit
    manifest(root, edit)
    return {"source_commit": [old, commit]}


if __name__ == "__main__":
    cmd, args = sys.argv[1], sys.argv[2:]
    if cmd == "extract":
        extract(*args)
        print(json.dumps({"extracted": args[0], "dest": args[1]}))
    elif cmd == "seal":
        print(seal(*args))
    elif cmd == "operator-profile":
        def edit(m):
            before = m["profile"]["operator_profile"]
            m["profile"]["operator_profile"] = args[1]
            return {"operator_profile": [before, args[1]]}
        print(json.dumps(manifest(args[0], edit)))
    elif cmd == "db-version":
        def edit(m):
            before = m["node_db_version"]
            m["node_db_version"] = int(args[1])
            return {"node_db_version": [before, int(args[1])]}
        print(json.dumps(manifest(args[0], edit)))
    elif cmd == "stalled-kaspad":
        root, commit = args
        # A minimal static x86_64 ELF (the verifier requires one) that ignores its arguments and only waits:
        # loop: mov eax, 34 (pause); syscall; jmp loop. A signal ends it, as for any process.
        code = bytes.fromhex("b8220000000f05ebf7")
        base, off = 0x400000, 64 + 56
        ident = b"\x7fELF" + bytes([2, 1, 1, 0]) + bytes(8)
        header = struct.pack("<16sHHIQQQIHHHHHH", ident, 2, 0x3E, 1, base + off, 64, 0, 0, 64, 56, 1, 64, 0, 0)
        segment = struct.pack("<IIQQQQQQ", 1, 5, 0, base, base, off + len(code), off + len(code), 0x1000)
        target = os.path.join(root, "built-cli", "kaspad")
        with open(target, "wb") as f:
            f.write(header + segment + code)
        os.chmod(target, 0o755)
        print(json.dumps({"synthetic": "built-cli/kaspad is a 129-byte static x86_64 ELF that only waits (pause)",
                          **set_commit(root, commit)}))
    elif cmd == "failing-kaspad":
        root, commit = args
        target = os.path.join(root, "built-cli", "kaspad")
        shutil.copyfile("/usr/bin/false", target)
        os.chmod(target, 0o755)
        print(json.dumps({"synthetic": "built-cli/kaspad is a copy of /usr/bin/false", **set_commit(root, commit)}))
    else:
        raise SystemExit(f"unknown command {cmd}")
PY
fx() { python3 -I "$SCR/tool/fixture.py" "$@"; }
# resealed NAME EDIT-ARGS...: extract B, apply one fixture edit, reseal; sets fix_tar/fix_seal
resealed() {
    local name=$1 report
    shift
    report=$(fx extract "$B_TAR" "$SCR/x-$name" && fx "$1" "$SCR/x-$name" "${@:2}") || fail "$name: fixture edit failed"
    mkdir "$SCR/out-$name"
    reseal_out=$(cd "$SCR" && python3 "$BUILD" reseal --dir "$SCR/x-$name" --out "$SCR/out-$name" 2>&1) || fail "$name: reseal failed: $reseal_out"
    fix_tar=$(find "$SCR/out-$name" -maxdepth 1 -name '*.tar' -print)
    [ "$(wc -l <<<"$fix_tar")" = 1 ] && [ -f "$fix_tar" ] || fail "$name: reseal did not produce exactly one tar"
    fix_seal=$(fx seal "$fix_tar") || fail "$name: no seal in the re-sealed tar"
    sudo -n rm -rf -- "$SCR/x-$name"
    obs "$name" step fixture edit "$report" reseal "$reseal_out" tar "$fix_tar" seal "$fix_seal"
}

wait_identity() { # CASE A|B: identity match and the running kaspad is that artifact's sealed kaspad, within 240s
    local s pid exe_sha want
    want=$A_KASPAD; [ "$2" = B ] && want=$B_KASPAD
    for _ in $(seq 1 240); do
        s=$("$H" status) || true
        pid=$(systemctl show "$UNIT" -p MainPID --value)
        exe_sha=""
        [ -n "$pid" ] && [ "$pid" != 0 ] && exe_sha=$(sudo -n sha256sum "/proc/$pid/exe" 2>/dev/null | cut -d' ' -f1)
        if [ "$(field chain.status <<<"$s")" = ok ] && [ "$(field chain.identity.match <<<"$s")" = true ] && [ "$exe_sha" = "$want" ]; then
            status=$s
            obs "$1" step running-executable artifact "$2" pid "$pid" exe_sha256 "$exe_sha" sealed_kaspad "$want"
            return 0
        fi
        sleep 1
    done
    fail "$1: no identity match with the running kaspad = sealed $2 kaspad ($want) within 240s; running sha ${exe_sha:-none}: $(field chain <<<"$s")"
}
settle() { # CASE: no systemd job pending and a settled ActiveState, within 300s
    local job state
    for _ in $(seq 1 300); do
        job=$(systemctl show "$UNIT" -p Job --value)
        state=$(active)
        if { [ -z "$job" ] || [ "$job" = 0 ]; } && [[ "$state" == active || "$state" == inactive || "$state" == failed ]]; then
            return 0
        fi
        sleep 1
    done
    fail "$1: unit not settled after 300s (job $job, state $state)"
}
# Review 4917516718: the activation check fails closed without its record. These DISPOSABLE-GUEST edits make the
# installation record unavailable to the service user (mode 0600, root-owned) or invalid (truncated), and put the exact
# bytes, owner and mode back; nothing else is touched. record_saved snapshots the record; record_restored puts it back.
record_meta() { sudo -n stat -c '%U:%G %a' "$INSTANCE"; }
record_saved() {
    REC_SHA=$(rsha "$INSTANCE") REC_META=$(record_meta)
    sudo -n cp -p "$INSTANCE" "$SCR/instance.saved"
    [ "$(rsha "$SCR/instance.saved")" = "$REC_SHA" ] || fail "could not save the record"
}
record_unreadable() { # CASE
    sudo -n chmod 0600 "$INSTANCE"
    ! sudo -n -u qaspa test -r "$INSTANCE" || fail "$1: the record is still readable by the service user"
}
record_invalid() { # CASE: the first half of the record's bytes, in place (owner and mode kept)
    local n
    n=$(sudo -n stat -c %s "$SCR/instance.saved")
    sudo -n head -c $((n / 2)) "$SCR/instance.saved" | sudo -n tee "$INSTANCE" >/dev/null
    ! sudo -n -u qaspa python3 -I -c 'import json,sys; json.load(open(sys.argv[1]))' "$INSTANCE" 2>/dev/null \
        || fail "$1: the truncated record still parses"
}
record_restored() { # CASE: exact bytes, owner and mode, readable by the service user again
    sudo -n cp "$SCR/instance.saved" "$INSTANCE"
    sudo -n chmod "${REC_META#* }" "$INSTANCE"
    [ "$(rsha "$INSTANCE")" = "$REC_SHA" ] && [ "$(record_meta)" = "$REC_META" ] \
        && [ "$(sudo -n -u qaspa cat "$INSTANCE" | sha256sum | cut -c1-64)" = "$REC_SHA" ] \
        || fail "$1: the record was not restored exactly: $(record_meta) $(rsha "$INSTANCE"), want $REC_META $REC_SHA"
    obs "$1" step record-restored sha "$REC_SHA" meta "$REC_META"
}
# Run 49353525404: systemd may reset ExecMainStartTimestampMonotonic to 0 for an activation skipped by ExecCondition,
# and it gives every start job (also a skipped one) a new InvocationID. So "no new main process" is not "both
# unchanged": main_before snapshots MainPID, ExecMainPID, ExecMainStartTimestampMonotonic and InvocationID;
# no_new_main CASE BEFORE JOURNAL records before and after in the evidence and requires MainPID 0, an ExecMainPID and
# ExecMainStartTimestampMonotonic that are each 0 or unchanged (never a new nonzero value), systemd's skip line in the
# attempt's journal and no "Started" line there. A changed InvocationID is recorded; it is accepted only together with
# all of that (the start job that was skipped), never as evidence on its own.
main_before() {
    systemctl show "$UNIT" -p MainPID -p ExecMainPID -p ExecMainStartTimestampMonotonic -p InvocationID | sort | tr '\n' ' '
}
no_new_main() { # CASE BEFORE JOURNAL
    local after pid epid ts epid0 ts0 skip started
    after=$(main_before)
    pid=$(systemctl show "$UNIT" -p MainPID --value)
    epid=$(systemctl show "$UNIT" -p ExecMainPID --value)
    ts=$(systemctl show "$UNIT" -p ExecMainStartTimestampMonotonic --value)
    epid0=$(grep -o 'ExecMainPID=[0-9]*' <<<"$2" | cut -d= -f2 || true)
    ts0=$(grep -o 'ExecMainStartTimestampMonotonic=[0-9]*' <<<"$2" | cut -d= -f2 || true)
    skip=no; [[ "$3" == *"Skipped due to"* ]] && skip=yes
    started=no; grep -q '^Started ' <<<"$3" && started=yes
    obs "$1" step no-new-main before "$2" after "$after" skip_line "$skip" started_line "$started"
    [ "$pid" = 0 ] && { [ "$epid" = 0 ] || [ "$epid" = "$epid0" ]; } && { [ "$ts" = 0 ] || [ "$ts" = "$ts0" ]; } \
        && [ "$skip" = yes ] && [ "$started" = no ] \
        || fail "$1: a new main process may have started: before [$2] after [$after], skip line $skip, Started line $started"
}
# start_skipped CASE WANT...: a plain `systemctl start` (no helper request) is skipped by the unit's ExecCondition:
# inactive and settled after longer than RestartSec, Result=exec-condition, no new main process, and each WANT in the
# journal of this attempt.
start_skipped() {
    local case=$1 main since start_code result journal w
    shift
    main=$(main_before)
    sleep 1 # a new second, so that --since sees only this attempt
    since=$(date '+%Y-%m-%d %H:%M:%S')
    set +e; sudo -n systemctl start "$UNIT"; start_code=$?; set -e
    sleep 7 # longer than RestartSec=5: an automatic restart would be queued or running by now
    settle "$case"
    result=$(systemctl show "$UNIT" -p Result --value)
    journal=$(sudo -n journalctl -u "$UNIT" --since "$since" -o cat --no-pager | tail -n 20)
    obs "$case" step plain-start start_exit "$start_code" active "$(active)" result "$result" journal "$journal"
    [ "$(active)" = inactive ] && [ "$result" = exec-condition ] \
        || fail "$case: a plain start was not skipped: $(active) result $result, journal: $journal"
    no_new_main "$case" "$main" "$journal"
    for w in "$@"; do
        [[ "$journal" == *"$w"* ]] || fail "$case: the journal of the skipped start lacks '$w': $journal"
    done
}
# Fingerprint of A's installation that a refused update must leave unchanged.
fingerprint() {
    echo "instance_sha=$(rsha "$INSTANCE")"
    echo "unit_sha=$(rsha "$UNIT_FILE")"
    echo "env_sha=$(rsha "$NODE_ENV")"
    echo "link=$(readlink /usr/local/bin/qaspa-operator)"
    echo "appdir_inode=$(sudo -n stat -c %i "$APPDIR")"
    echo "marker=$(sudo -n cat "$APPDIR/.qaspa-instance")"
    echo "invocation=$(inv)"
    echo "active=$(active)"
    echo "exec=$(exec_path)"
}
expect_refused_unchanged() { # CASE TARGET-COMMIT MESSAGE-SUBSTRING BEFORE-FINGERPRINT
    local after msg
    msg="$(field message <<<"$out") $(field operation.message <<<"$out")"
    after=$(fingerprint)
    obs "$1" step result exit "$code" result "$(tail -n 1 <<<"$out")" fingerprint_after "$after"
    [ "$code" = 3 ] && { [ "$(field result <<<"$out")" = refused ] || [ "$(field operation.outcome <<<"$out")" = refused ]; } \
        && [[ "$msg" == *"$3"* ]] || fail "$1: expected refusal mentioning '$3': $code $out"
    [ "$after" = "$4" ] || fail "$1: A changed: $(diff <(echo "$4") <(echo "$after") || true)"
    ! present "$NODE_BINS/$2" || fail "$1: $NODE_BINS/$2 was created"
    ! present "$STATE/staging/$2" || fail "$1: $STATE/staging/$2 was left behind"
}
# gate_refused CASE STAGE RESUME-COMMIT: during an unresolved transition (review 4915053575) the ordinary node requests
# are refused under the lock and recorded (exit 3) with the same-artifact guidance: CLI act start and act restart, the
# Cockpit page's call (act restart --op-id ID --detach, its receipt followed with op --id), config set without and with
# --restart (the saved revision unchanged); status (showing the transition), journal and config show still answer.
# The caller compares the fingerprint around it.
gate_refused() {
    local a id msg rev with
    for a in start restart; do
        run sudo -n "$H" act "$a" --op-id "$(new_id)"
        msg=$(field operation.message <<<"$out")
        obs "$1" step "act-$a" exit "$code" result "$(tail -n 1 <<<"$out")"
        [ "$code" = 3 ] && [ "$(field operation.outcome <<<"$out")" = refused ] && [[ "$msg" == *"update.stage=$2"* ]] \
            && [[ "$msg" == *"$a is refused"* ]] && [[ "$msg" == *"--expect-commit $3"* ]] \
            || fail "$1: CLI act $a during update.stage=$2 was not refused: $code $out"
    done
    id=$(new_id)
    run sudo -n "$H" act restart --op-id "$id" --detach
    obs "$1" step cockpit-restart-submit exit "$code" result "$(tail -n 1 <<<"$out")"
    [ "$code" = 0 ] || [ "$code" = 3 ] || fail "$1: the Cockpit page's detached restart submission: $code $out"
    for _ in $(seq 1 60); do
        run "$H" op --id "$id"
        [ "$(field operation.state <<<"$out")" = final ] && break
        sleep 1
    done
    msg=$(field operation.message <<<"$out")
    obs "$1" step cockpit-restart-receipt exit "$code" result "$(tail -n 1 <<<"$out")"
    [ "$code" = 3 ] && [ "$(field operation.outcome <<<"$out")" = refused ] && [[ "$msg" == *"update.stage=$2"* ]] \
        && [[ "$msg" == *"--expect-commit $3"* ]] || fail "$1: the Cockpit page's detached restart was not refused: $code $out"
    rev=$("$H" config show | field revision)
    for with in no yes; do
        local restart=()
        [ "$with" = yes ] && restart=(--restart)
        run sudo -n "$H" config set maxinpeers=18 --base-revision "$rev" "${restart[@]}" --op-id "$(new_id)"
        msg=$(field operation.message <<<"$out")
        obs "$1" step "config-set-restart-$with" exit "$code" result "$(tail -n 1 <<<"$out")"
        [ "$code" = 3 ] && [ "$(field operation.outcome <<<"$out")" = refused ] && [[ "$msg" == *"update.stage=$2"* ]] \
            && [[ "$msg" == *"a settings change"*"is refused"* ]] || fail "$1: config set (restart: $with) was not refused: $code $out"
    done
    [ "$("$H" config show | field revision)" = "$rev" ] || fail "$1: the settings revision moved"
    run "$H" status
    [ "$code" = 0 ] && [ "$(field install.update.stage <<<"$out")" = "$2" ] || fail "$1: status during update.stage=$2: $code"
    run "$H" journal --lines 5
    [ "$code" = 0 ] || fail "$1: journal during update.stage=$2: $code $out"
    run "$H" config show
    [ "$code" = 0 ] && [ -n "$(field revision <<<"$out")" ] || fail "$1: config show during update.stage=$2: $code $out"
}

# --- 0. baseline ----------------------------------------------------------------------------------
wait_identity baseline A
[ "$(sudo -n cat "$INSTANCE" | field artifact.commit)" = "$A_COMMIT" ] && [[ "$(exec_path)" == "$NODE_BINS/$A_COMMIT/"* ]] \
    && [ "$(active)" = active ] || fail "baseline: A is not the running owned instance: $(exec_path)"
rev=$("$H" config show | field revision)
run sudo -n "$H" config set maxinpeers=17 --base-revision "$rev" --restart --op-id "$(new_id)"
[ "$code" = 0 ] && [ "$(field operation.outcome <<<"$out")" = succeeded ] || fail "baseline: config set maxinpeers=17: $code $out"
wait_identity baseline A
base=$(fingerprint)
base_id=$(sudo -n cat "$INSTANCE" | field id)
base_marker=$(sed -n 's/^marker=//p' <<<"$base")
base_inode=$(sed -n 's/^appdir_inode=//p' <<<"$base")
base_env=$(sed -n 's/^env_sha=//p' <<<"$base")
base_daa=$(field chain.virtual_daa_score <<<"$status")
obs baseline fingerprint "$base" instance_id "$base_id" daa "$base_daa" \
    server_version "$(field chain.identity.server_version <<<"$status")" miner "$(systemctl is-active qaspa-fit-miner.service || true)"
[ "$base_marker" = "$base_id" ] || fail "baseline: appdir marker $base_marker is not instance $base_id"
pass "0) baseline: A $A_SHORT running from node-bin/A with identity match, maxinpeers=17 applied, DAA $base_daa"

# --- 1. invalid seal --------------------------------------------------------------------------------
bad_seal=${B_SEAL%?}$([ "${B_SEAL: -1}" = 0 ] && echo 1 || echo 0)
before=$(fingerprint)
update --artifact "$B_TAR" --expect-seal "$bad_seal" --expect-commit "$B_COMMIT" --op-id "$(new_id)"
expect_refused_unchanged invalid-seal "$B_COMMIT" "artifact rejected" "$before"
pass "1) update with an invalid seal is refused ('$(field operation.message <<<"$out")'); A unchanged, no node-bin/B or staging/B"

# --- 1b. path-like commit (review of ddad64ba, P1-1): invalid before it becomes a path --------------------
before=$(fingerprint)
listing=$(sudo -n ls -A "$STATE")
for bad in .. ../../../.. "$(tr a-f A-F <<<"$B_COMMIT")"; do
    update --artifact "$B_TAR" --expect-seal "$B_SEAL" --expect-commit "$bad" --op-id "$(new_id)"
    obs path-like-commit commit "$bad" exit "$code" result "$(tail -n 1 <<<"$out")"
    [ "$code" = 2 ] && [ "$(field result <<<"$out")" = invalid ] || fail "1b) --expect-commit '$bad': $code $out"
    update --artifact "$B_TAR" --expect-seal "$B_SEAL" --expect-commit "$bad" --op-id "$(new_id)" --detach
    [ "$code" = 2 ] && [ "$(field result <<<"$out")" = invalid ] || fail "1b) detached --expect-commit '$bad': $code $out"
done
[ "$(fingerprint)" = "$before" ] && [ "$(sudo -n ls -A "$STATE")" = "$listing" ] \
    || fail "1b) a path-like commit changed the host: $(sudo -n ls -A "$STATE")"
pass "1b) --expect-commit '..', '../../../..' and upper-case hex are invalid (exit 2), also detached; state dir and A unchanged"

# --- 2. wrong profile -------------------------------------------------------------------------------
resealed wrong-profile operator-profile pq-testnet
before=$(fingerprint)
update --artifact "$fix_tar" --expect-seal "$fix_seal" --expect-commit "$B_COMMIT" --op-id "$(new_id)"
expect_refused_unchanged wrong-profile "$B_COMMIT" "artifact rejected" "$before"
pass "2) a re-sealed B for operator_profile pq-testnet is refused ('$(field operation.message <<<"$out")'); A unchanged"

# --- 3. unsupported DB transition ---------------------------------------------------------------------
a_db=$(sudo -n cat "$INSTANCE" | field artifact.node_db_version)
[[ "$a_db" =~ ^[0-9]+$ ]] && [ "$a_db" -gt 1 ] || fail "3) A's node_db_version $a_db cannot be lowered"
resealed lower-db db-version "$((a_db - 1))"
before=$(fingerprint)
update --artifact "$fix_tar" --expect-seal "$fix_seal" --expect-commit "$B_COMMIT" --op-id "$(new_id)"
expect_refused_unchanged lower-db "$B_COMMIT" "unsupported DB transition" "$before"
pass "3) a B declaring node DB v$((a_db - 1)) over data v$a_db is refused as an unsupported DB transition; A unchanged"

# --- 3b. admission contract transition (PR 93) ------------------------------------------------------------
# B of another admission contract refuses A's node directory by design, so the helper must refuse the update before
# anything stops. The rest of this file is a same-contract update and is then NOT_RUN (no B can start on A's data).
a_contract=$(sudo -n cat "$INSTANCE" | field artifact.admission_contract)
a_contract=${a_contract:-1}   # records before the field: contract 1
b_contract=$(python3 -I -c 'import json, sys, tarfile
with tarfile.open(sys.argv[1]) as t:
    m = next(x for x in t.getmembers() if x.name.endswith("release-manifest.json"))
    print(json.load(t.extractfile(m)).get("admission_contract", 1))' "$B_TAR")
if [ "$a_contract" != "$b_contract" ]; then
    # The update runs A's installed helper. Only a helper that records admission contracts (A from this change on)
    # refuses the transition; an older A's helper would switch to a B that cannot open A's data. Never run that.
    if [ -n "$(sudo -n cat "$INSTANCE" | field artifact.admission_contract)" ]; then
        before=$(fingerprint)
        update --artifact "$B_TAR" --expect-seal "$B_SEAL" --expect-commit "$B_COMMIT" --op-id "$(new_id)"
        expect_refused_unchanged admission-transition "$B_COMMIT" "unsupported admission transition" "$before"
        pass "3b) B (admission contract $b_contract) over A and its data (contract $a_contract) is refused before anything stops; A unchanged"
    else
        log "NOT_RUN 3b: A's installed helper predates admission contracts, so it cannot refuse B (contract $b_contract) over data of contract $a_contract; not attempted"
    fi
    log "NOT_RUN 4-11: the same-contract update scenarios need a B of A's admission contract $a_contract"
    exit 0
fi

# --- 4. SYNTHETIC failing B (kaspad = /usr/bin/false), same node DB: A restored -------------------------
synthetic=$(printf 'qaspa-fit-failing-b' | sha1sum | cut -c1-40)
resealed synthetic-failing-b failing-kaspad "$synthetic"
inv4=$(inv)
update --artifact "$fix_tar" --expect-seal "$fix_seal" --expect-commit "$synthetic" --op-id "$(new_id)"
msg=$(field operation.message <<<"$out")
obs synthetic-failing-b step result synthetic true exit "$code" result "$(tail -n 1 <<<"$out")"
[ "$code" = 1 ] && [ "$(field operation.state <<<"$out")" = final ] && [ "$(field operation.outcome <<<"$out")" = failed ] \
    && [[ "$msg" == *"same node DB"* ]] && [[ "$msg" == *"A restored (succeeded"* ]] || fail "4) synthetic failing B: $code $out"
settle synthetic-failing-b
wait_identity synthetic-failing-b A
after=$(fingerprint)
daa4=$(field chain.virtual_daa_score <<<"$status")
obs synthetic-failing-b fingerprint_after "$after" daa "$daa4" node_bin "$(sudo -n ls -ld "$NODE_BINS/$synthetic" "$NODE_BINS/$synthetic"/* 2>&1)"
[[ "$(exec_path)" == "$NODE_BINS/$A_COMMIT/"* ]] && [ "$(active)" = active ] && [ "$(inv)" != "$inv4" ] \
    && [ "$(sed -n 's/^marker=//p' <<<"$after")" = "$base_marker" ] && [ "$(sed -n 's/^appdir_inode=//p' <<<"$after")" = "$base_inode" ] \
    && [ "$(sed -n 's/^env_sha=//p' <<<"$after")" = "$base_env" ] && [ "$(sudo -n cat "$INSTANCE" | field artifact.commit)" = "$A_COMMIT" ] \
    && [ "$daa4" -ge "$base_daa" ] || fail "4) A not restored intact: $(exec_path) $(active) $after"
sudo -n test -d "$NODE_BINS/$synthetic" && [ -z "$(sudo -n find "$NODE_BINS/$synthetic" -perm /0222 -print -quit)" ] \
    || fail "4) synthetic node-bin $NODE_BINS/$synthetic missing or writable"
syn_tar=$fix_tar syn_seal=$fix_seal
pass "4) SYNTHETIC failing B: final/failed, A restored from node-bin/A with a new invocation and identity $A_SHORT; data, marker, settings kept; synthetic node-bin kept read-only"

# --- 5. interrupted update to the real B ---------------------------------------------------------------
x_id=$(new_id)
update --artifact "$B_TAR" --expect-seal "$B_SEAL" --expect-commit "$B_COMMIT" --op-id "$x_id" --detach
[ "$code" = 0 ] || fail "5) detached update submission: $code $out"
switching=""
deadline=$((SECONDS + 300))
polls=0
while [ "$SECONDS" -lt "$deadline" ]; do
    if [ "$(sudo -n cat "$INSTANCE" | field update.stage)" = switching ]; then switching=yes; break; fi
    polls=$((polls + 1))
    if [ $((polls % 25)) = 0 ]; then
        run "$H" op --id "$x_id"
        [ "$(field operation.state <<<"$out")" != final ] || fail "5) interruption not exercised: X final before switching was observed: $out"
    fi
    sleep 0.2
done
[ -n "$switching" ] || fail "5) instance.json never showed update.stage=switching within 300s"
run "$H" op --id "$x_id"
pre_kill=$out
[ "$(field operation.state <<<"$pre_kill")" = pending ] || fail "5) interruption not exercised: X is $(field operation.state <<<"$pre_kill") before the kill"
sudo -n systemctl kill --signal=SIGKILL "qaspa-operator-op-$x_id.service" || fail "5) could not kill the worker unit (already gone?)"
obs interrupted step kill pre_kill "$(tail -n 1 <<<"$pre_kill")" instance "$(sudo -n cat "$INSTANCE")"
deadline=$((SECONDS + 60))
# Root sees the root-only host lock; the unprivileged view is asserted right after, from the same A helper.
while :; do
    run sudo -n "$H" op --id "$x_id"
    [ "$code" = 5 ] && [ "$(field operation.state <<<"$out")" = uncertain ] && break
    [ "$(field operation.state <<<"$out")" != final ] || fail "5) killed update recorded as final: $out"
    [ "$SECONDS" -lt "$deadline" ] || fail "5) killed update not uncertain within 60s: $code $out"
    sleep 1
done
pass "5) a worker killed at update.stage=switching leaves operation $x_id uncertain (exit 5)"
# An account that cannot read the root-only host lock judges the taken operation by its worker unit (#138):
# the killed worker's operation is uncertain for it too, never pending.
run "$H" op --id "$x_id"
[ "$code" = 5 ] && [ "$(field operation.state <<<"$out")" = uncertain ] \
    || fail "5) the unprivileged view of the killed update is not uncertain: $code $out"
pass "5) without root, the same operation $x_id is uncertain too (exit 5)"
settle interrupted
inv5=$(inv)
restarts5=$(systemctl show "$UNIT" -p NRestarts --value)
run sudo -n "$H" update --artifact "$B_TAR" --expect-seal "$B_SEAL" --expect-commit "$B_COMMIT" --op-id "$x_id"
[ "$(field result <<<"$out")" = existing ] && [ "$(inv)" = "$inv5" ] && [ "$(systemctl show "$UNIT" -p NRestarts --value)" = "$restarts5" ] \
    || fail "5) rerun of the interrupted operation ID: $code $out"
s5=$("$H" status || true)
obs interrupted step after exit "$code" result "$(tail -n 1 <<<"$out")" active "$(active)" exec "$(exec_path)" \
    server_version "$(field chain.identity.server_version <<<"$s5")" instance "$(sudo -n cat "$INSTANCE")"
pass "5) rerunning the same operation ID returns 'existing' and starts nothing; observed unit $(active) from $(exec_path), server_version $(field chain.identity.server_version <<<"$s5")"

# --- 5b. interrupted switch, then a retry that fails (review of ddad64ba, P1-3): actual A is restored ---------
if [ "$(active)" != active ]; then
    run sudo -n "$H" act start --op-id "$(new_id)"
    obs retry-fails step start-before-retry exit "$code" result "$(tail -n 1 <<<"$out")" instance "$(sudo -n cat "$INSTANCE")"
    if [ -n "$(sudo -n cat "$INSTANCE" | field update)" ]; then
        # Review 4915053575: the helper refuses an ordinary start across the unfinished switch (it would run B unverified).
        [ "$code" = 3 ] && [[ "$(field operation.message <<<"$out")" == *"start is refused"* ]] \
            || fail "5b) CLI start during the unfinished switch was not refused: $code $out"
        # SIMULATED (labelled): a start outside the helper, as a boot would do, so that the failing retry has a running unit.
        sudo -n systemctl start "$UNIT" || true
        settle retry-fails
    fi
    [ "$(active)" = active ] || fail "5b) start after the interruption: $code $out; unit $(active)"
fi
unit_points=$(grep -o "$NODE_BINS/[0-9a-f]*/kaspad" "$UNIT_FILE" | head -n 1)
prev_points=$(sudo -n grep -o "$NODE_BINS/[0-9a-f]*/kaspad" "$STATE/unit.prev" | head -n 1 || true)
max5=$(sudo -n cat "$INSTANCE" | field max_node_db_version)
update --artifact "$syn_tar" --expect-seal "$syn_seal" --expect-commit "$synthetic" --op-id "$(new_id)"
msg=$(field operation.message <<<"$out")
obs retry-fails step result exit "$code" result "$(tail -n 1 <<<"$out")" unit_before "$unit_points" unit_prev_before "$prev_points" \
    max_db_before "$max5"
[ "$code" = 1 ] && [ "$(field operation.outcome <<<"$out")" = failed ] && [[ "$msg" == *"A restored (succeeded"* ]] \
    || fail "5b) failing retry after the interruption: $code $out"
settle retry-fails
wait_identity retry-fails A
[[ "$(exec_path)" == "$NODE_BINS/$A_COMMIT/"* ]] && [ "$(active)" = active ] \
    && [ "$(sudo -n grep -o "$NODE_BINS/[0-9a-f]*/kaspad" "$STATE/unit.prev" | head -n 1)" = "$NODE_BINS/$A_COMMIT/kaspad" ] \
    && [ "$(sudo -n cat "$INSTANCE" | field artifact.commit)" = "$A_COMMIT" ] || fail "5b) actual A not restored: $(exec_path) $(active)"
pass "5b) after the interrupted switch (unit then pointed at $unit_points), a failing retry restores actual A from node-bin/A; unit.prev still A's"

# --- 5c. failed B whose recovery of A fails (review 4904905199): the transition stays until A is verified ---------
# The SYNTHETIC failing B again, with the test-only QASPA_OPERATOR_FAULT=restore-a-start: after B fails, A's unit is
# restored and the unit stopped, then starting A fails. The record must keep update.stage=restoring, the result must be
# uncertain, install and other updates must be refused, and only a retry that verifies A may clear the transition.
if [ "$(active)" != active ]; then
    run sudo -n "$H" act start --op-id "$(new_id)"
    [ "$code" = 0 ] && [ "$(active)" = active ] || fail "5c) CLI start before the case: $code $out"
fi
settle unresolved-recovery
wait_identity unresolved-recovery A
inst=$(sudo -n cat "$INSTANCE")
[ -z "$(field update <<<"$inst")" ] && [ "$(field artifact.commit <<<"$inst")" = "$A_COMMIT" ] || fail "5c) precondition: $inst"
run sudo -n env QASPA_OPERATOR_FAULT=restore-a-start "$H" update --artifact "$syn_tar" --expect-seal "$syn_seal" \
    --expect-commit "$synthetic" --op-id "$(new_id)"
inst=$(sudo -n cat "$INSTANCE")
msg=$(field operation.message <<<"$out")
obs unresolved-recovery step fault exit "$code" result "$(tail -n 1 <<<"$out")" instance "$inst" active "$(active)" exec "$(exec_path)"
[ "$code" = 5 ] && [ "$(field operation.state <<<"$out")" = uncertain ] && [[ "$msg" == *"A's recovery is unresolved"* ]] \
    && [[ "$msg" == *"injected fault at restore-a-start"* ]] && [[ "$msg" == *"keeps update.stage=restoring"* ]] \
    || fail "5c) failed recovery of A: $code $out"
[ "$(field update.stage <<<"$inst")" = restoring ] && [ "$(field update.to <<<"$inst")" = "$synthetic" ] \
    && [[ "$(field update.error <<<"$inst")" == *"restore-a-start"* ]] && [ "$(field artifact.commit <<<"$inst")" = "$A_COMMIT" ] \
    || fail "5c) the record does not keep the unresolved recovery: $inst"
[[ "$(exec_path)" == "$NODE_BINS/$A_COMMIT/"* ]] && [ "$(active)" != active ] || fail "5c) expected A's unit installed and stopped: $(exec_path) $(active)"
s5c=$("$H" status || true)
[ "$(field install.update.stage <<<"$s5c")" = restoring ] && [ "$(field install.update.to <<<"$s5c")" = "$synthetic" ] \
    || fail "5c) status does not show the unresolved recovery: $(field install <<<"$s5c")"
pass "5c) a failed B whose restart of A fails (test-only QASPA_OPERATOR_FAULT=restore-a-start) is uncertain (exit 5); the record keeps update.stage=restoring (to the synthetic B, with the error) and status shows it; A's unit installed, stopped"
# Admission while the recovery is unresolved: a same-A reinstall and an update to another artifact are refused unchanged.
a_parent=$(mktemp -d /var/tmp/qaspa-fit-reinstall.XXXXXXXX)
REINSTALL_DIRS+=("$a_parent")
rec dir "$a_parent"
sudo -n bash "$NODE_BINS/$A_COMMIT/verify-node-role.sh" "$A_TAR" "$a_parent/a" "$A_SEAL" "$A_COMMIT" pq-devnet >/dev/null \
    || fail "5c) A's verifier rejected A for the reinstall attempt"
before=$(fingerprint)
run sudo -n "$H" install --from "$a_parent/a" --expect-seal "$A_SEAL" --expect-commit "$A_COMMIT" --op-id "$(new_id)"
obs unresolved-recovery step reinstall exit "$code" result "$(tail -n 1 <<<"$out")"
msg="$(field message <<<"$out") $(field operation.message <<<"$out")"
[ "$code" = 3 ] && [[ "$msg" == *'unfinished (stage "restoring")'* ]] && [ "$(fingerprint)" = "$before" ] \
    || fail "5c) same-A reinstall during the unresolved recovery: $code $out"
sudo -n rm -rf -- "$a_parent" && unrec dir "$a_parent"
staging_before=$(sudo -n find "$STATE/staging" -mindepth 1 -printf '%p %T@\n' 2>/dev/null | sort)
update --artifact "$B_TAR" --expect-seal "$B_SEAL" --expect-commit "$B_COMMIT" --op-id "$(new_id)"
obs unresolved-recovery step other-update exit "$code" result "$(tail -n 1 <<<"$out")"
msg="$(field message <<<"$out") $(field operation.message <<<"$out")"
[ "$code" = 3 ] && [ "$(field operation.outcome <<<"$out")" = refused ] && [[ "$msg" == *"recovery of A is unresolved"* ]] \
    && [ "$(fingerprint)" = "$before" ] || fail "5c) update to the real B during the unresolved recovery: $code $out"
# Refused before B is staged: the staging area is exactly as before (an earlier interrupted step may have left B's).
[ "$(sudo -n find "$STATE/staging" -mindepth 1 -printf '%p %T@\n' 2>/dev/null | sort)" = "$staging_before" ] \
    || fail "5c) the refused update changed $STATE/staging"
pass "5c) while the recovery is unresolved, a same-A reinstall ('unfinished (stage restoring)') and an update to the real B ('recovery of A is unresolved') are refused (exit 3); record, unit and data unchanged"
# Review 4915053575: while the recovery is unresolved, ordinary node requests are refused with the same-B guidance; a stop
# of the stopped unit still answers (nothing to do).
before=$(fingerprint)
gate_refused unresolved-recovery restoring "$synthetic"
run sudo -n "$H" act stop --op-id "$(new_id)"
obs unresolved-recovery step act-stop exit "$code" result "$(tail -n 1 <<<"$out")"
[ "$code" = 0 ] && [ "$(field operation.outcome <<<"$out")" = succeeded ] || fail "5c) act stop during the unresolved recovery: $code $out"
[ "$(fingerprint)" = "$before" ] || fail "5c) a refused request changed A: $(diff <(echo "$before") <(fingerprint) || true)"
pass "5c) while the recovery is unresolved, CLI act start/restart, the Cockpit page's detached restart and config set (with and without --restart) are refused (exit 3, update.stage=restoring, --expect-commit of the synthetic B); act stop, status, journal and config show answer; record, unit, settings and invocation unchanged"
# Review 6329495519 (b), SIMULATED power-loss point (labelled): the record at restoring while the installed unit is still
# the failed B's, as after a power loss before A's unit was written back. A start without any helper request (what the
# boot does for the enabled unit) must be skipped by the unit's activation check: B does not run, and the skip is not a
# failure that Restart= would repeat.
sudo -n sed -i "s|$NODE_BINS/$A_COMMIT|$NODE_BINS/$synthetic|g" "$UNIT_FILE"
sudo -n systemctl daemon-reload
[[ "$(exec_path)" == "$NODE_BINS/$synthetic/"* ]] || fail "5c) the simulated B unit did not take effect: $(exec_path)"
grep -qx "ExecCondition=$NODE_BINS/$synthetic/qaspa-operator activation-check --node-bin $NODE_BINS/$synthetic" "$UNIT_FILE" \
    || fail "5c) the unit has no activation check: $(grep '^Exec' "$UNIT_FILE")"
# Review 4917516718, DISPOSABLE GUEST (labelled): the record unavailable to the service user, then invalid. Before, the
# activation check let any start proceed without a readable record, so this B unit would have run; now it fails closed.
record_saved
record_unreadable record-unreadable
start_skipped record-unreadable "installation record cannot be read or is invalid" "Permission denied" "fail closed" \
    "Nothing was started" "qaspa-operator status"
record_restored record-unreadable
record_invalid record-invalid
start_skipped record-invalid "installation record cannot be read or is invalid" "fail closed" "qaspa-operator status"
record_restored record-invalid
[[ "$(exec_path)" == "$NODE_BINS/$synthetic/"* ]] || fail "5c) the B unit changed: $(exec_path)"
pass "5c) DISPOSABLE-GUEST record unavailable to the service user (mode 0600) and then invalid (truncated): a plain systemctl start of the failed B's unit is skipped by its ExecCondition (fail closed: inactive after longer than RestartSec, Result=exec-condition, no main process, repair guidance in the journal); the exact record bytes, owner and mode restored"
main=$(main_before)
sleep 1 # a new second, so that --since sees only this attempt
since=$(date '+%Y-%m-%d %H:%M:%S')
set +e; sudo -n systemctl start "$UNIT"; start_code=$?; set -e
sleep 7 # longer than RestartSec=5: an automatic restart would be queued or running by now
settle activation-check
result=$(systemctl show "$UNIT" -p Result --value)
journal=$(sudo -n journalctl -u "$UNIT" --since "$since" -o cat --no-pager | tail -n 20)
obs activation-check simulated true start_exit "$start_code" active "$(active)" result "$result" \
    restarts "$(systemctl show "$UNIT" -p NRestarts --value)" main_start "$(systemctl show "$UNIT" -p ExecMainStartTimestampMonotonic --value)" journal "$journal"
[ "$(active)" = inactive ] && [ "$result" = exec-condition ] && [[ "$journal" == *"update.stage=restoring"* ]] \
    || fail "5c) a start of the B unit during the unresolved recovery was not skipped: $(active) result $result, journal: $journal"
no_new_main activation-check "$main" "$journal"
pass "5c) SIMULATED power-loss point (installed unit still the failed B's, record at restoring): a start without a helper request is skipped by the unit's ExecCondition (inactive and settled after longer than RestartSec, Result=exec-condition, no main process started, refusal in the journal)"
# The retry without the fault: update to the same synthetic B with a new ID only restores A, verifies it, then clears.
[ "$(sudo -n cat "$INSTANCE" | field update.stage)" = restoring ] || fail "5c) the transition was cleared before the retry"
run sudo -n "$H" update --artifact "$syn_tar" --expect-seal "$syn_seal" --expect-commit "$synthetic" --op-id "$(new_id)"
inst=$(sudo -n cat "$INSTANCE")
msg=$(field operation.message <<<"$out")
obs unresolved-recovery step retry exit "$code" result "$(tail -n 1 <<<"$out")" instance "$inst" active "$(active)" exec "$(exec_path)"
[ "$code" = 1 ] && [ "$(field operation.state <<<"$out")" = final ] && [ "$(field operation.outcome <<<"$out")" = failed ] \
    && [[ "$msg" == *"A restored (succeeded"* ]] && [[ "$msg" == *"update transition cleared"* ]] || fail "5c) retry: $code $out"
[ -z "$(field update <<<"$inst")" ] && [ "$(field artifact.commit <<<"$inst")" = "$A_COMMIT" ] || fail "5c) retry left $inst"
settle unresolved-recovery
wait_identity unresolved-recovery A
[[ "$(exec_path)" == "$NODE_BINS/$A_COMMIT/"* ]] && [ "$(active)" = active ] || fail "5c) A not running after the retry"
pass "5c) the retry without the fault starts A and clears the transition only after verifying A's unit, A's sealed kaspad (/proc/<pid>/exe) and the identity (final/failed, exit 1: B not installed)"

# --- 5d. the Bridge runs A's sealed stratum-bridge before the update to B (review 4904905203) -----------------------
BUNIT=qaspa-bridge.service
bridge_inv() { systemctl show "$BUNIT" -p InvocationID --value; }
bridge_exe_sha() { sudo -n sha256sum "/proc/$(systemctl show "$BUNIT" -p MainPID --value)/exe" | cut -c1-64; }
listed_bridge() { sed -n 's/^\([0-9a-f]\{64\}\)  stratum-bridge$/\1/p' "$NODE_BINS/$1/SHA256SUMS"; }
A_BRIDGE=$(listed_bridge "$A_COMMIT")
[[ "$A_BRIDGE" =~ ^[0-9a-f]{64}$ ]] || fail "5d) A's node-bin lists no stratum-bridge"
run sudo -n "$H" bridge setup --op-id "$(new_id)"
[ "$code" = 0 ] && [ "$(field operation.outcome <<<"$out")" = succeeded ] || fail "5d) bridge setup on A: $code $out"
run sudo -n "$H" act start --service bridge --op-id "$(new_id)"
[ "$code" = 0 ] && [ "$(field operation.outcome <<<"$out")" = succeeded ] || fail "5d) Bridge start on A: $code $out"
sb=$(sudo -n "$H" status | field bridge.binary)
obs bridge-on-a binary "$sb" exe_sha256 "$(bridge_exe_sha)"
[ "$(field state <<<"$sb")" = current ] && [ "$(field running.path <<<"$sb")" = "$NODE_BINS/$A_COMMIT/stratum-bridge" ] \
    && [ "$(field running.sha256 <<<"$sb")" = "$A_BRIDGE" ] && [ "$(bridge_exe_sha)" = "$A_BRIDGE" ] \
    || fail "5d) the Bridge does not run A's sealed stratum-bridge: $sb"
pass "5d) Bridge set up and started on A: running = next start = node-bin/A stratum-bridge (sealed sha $A_BRIDGE), state current"

# --- 6. recovery: compatible update to B with a new operation ID -----------------------------------------
if [ "$(active)" != active ]; then
    run sudo -n "$H" act start --op-id "$(new_id)"
    obs recovery step start-before-update exit "$code" result "$(tail -n 1 <<<"$out")"
    [ "$code" = 0 ] && [ "$(active)" = active ] || fail "6) CLI start after the interruption: $code $out"
fi
# Publication faults (review of ddad64ba, P2-5): B runs verified but the page or the helper link cannot move. Each is a
# failed update that keeps the record on A (stage finalizing); the next retry publishes without restarting B.
for fault in publish-cockpit link-helper; do
    run sudo -n env QASPA_OPERATOR_FAULT=$fault "$H" update --artifact "$B_TAR" --expect-seal "$B_SEAL" --expect-commit "$B_COMMIT" --op-id "$(new_id)"
    obs publication-fault fault "$fault" exit "$code" result "$(tail -n 1 <<<"$out")" instance "$(sudo -n cat "$INSTANCE")"
    [ "$code" = 1 ] && [ "$(field operation.outcome <<<"$out")" = failed ] && [[ "$(field operation.message <<<"$out")" == *"injected fault at $fault"* ]] \
        && [ "$(sudo -n cat "$INSTANCE" | field update.stage)" = finalizing ] && [ "$(sudo -n cat "$INSTANCE" | field artifact.commit)" = "$A_COMMIT" ] \
        && [[ "$(exec_path)" == "$NODE_BINS/$B_COMMIT/"* ]] || fail "6) publication fault $fault: $code $out"
done
[ "$(readlink -f /usr/local/bin/qaspa-operator)" = "$NODE_BINS/$A_COMMIT/qaspa-operator" ] || fail "6) helper link moved despite the fault"
pass "6) publication faults (Cockpit page, then helper link) each give final/failed with the record on A at stage finalizing; B keeps running"
# Review 4900754771: while the update is unfinished, a same-A reinstall is refused and changes nothing.
a_parent=$(mktemp -d /var/tmp/qaspa-fit-reinstall.XXXXXXXX)
REINSTALL_DIRS+=("$a_parent")
rec dir "$a_parent"
a_dest=$a_parent/a
sudo -n bash "$NODE_BINS/$A_COMMIT/verify-node-role.sh" "$A_TAR" "$a_dest" "$A_SEAL" "$A_COMMIT" pq-devnet >/dev/null \
    || fail "6) A's verifier rejected A for the reinstall attempt"
unit_before=$(sudo -n sha256sum "$UNIT_FILE" | cut -d' ' -f1)
inst_before=$(sudo -n sha256sum "$INSTANCE" | cut -d' ' -f1)
inv_re=$(inv)
run sudo -n "$H" install --from "$a_dest" --expect-seal "$A_SEAL" --expect-commit "$A_COMMIT" --op-id "$(new_id)"
obs reinstall-during-update exit "$code" result "$(tail -n 1 <<<"$out")"
msg="$(field message <<<"$out") $(field operation.message <<<"$out")"
[ "$code" = 3 ] && [[ "$msg" == *"unfinished"* ]] && [ "$(sudo -n sha256sum "$UNIT_FILE" | cut -d' ' -f1)" = "$unit_before" ] \
    && [ "$(sudo -n sha256sum "$INSTANCE" | cut -d' ' -f1)" = "$inst_before" ] && [ "$(inv)" = "$inv_re" ] \
    || fail "6) same-A reinstall during an unfinished update: $code $out"
sudo -n rm -rf -- "$a_parent" && unrec dir "$a_parent"
pass "6) a same-A reinstall while the update is at stage finalizing is refused ('unfinished'); unit, record and invocation unchanged"
# SIMULATED drift (labelled): the installed unit points back at A, as an older helper's same-A reinstall left it. The
# finalize-only retry must restore B's unit from the sealed B, so record, unit and executable agree after a restart.
sudo -n sed -i "s|$NODE_BINS/$B_COMMIT|$NODE_BINS/$A_COMMIT|g" "$UNIT_FILE"
sudo -n systemctl daemon-reload
[[ "$(exec_path)" == "$NODE_BINS/$A_COMMIT/"* ]] || fail "6) simulated drift did not take effect"
obs simulated-unit-drift unit_exec "$(exec_path)"
inv_fin=$(inv)
update --artifact "$B_TAR" --expect-seal "$B_SEAL" --expect-commit "$B_COMMIT" --op-id "$(new_id)"
obs recovery step update exit "$code" result "$(tail -n 1 <<<"$out")"
[ "$code" = 0 ] && [ "$(field operation.state <<<"$out")" = final ] && [ "$(field operation.outcome <<<"$out")" = succeeded ] \
    && [[ "$(field operation.message <<<"$out")" == *"without a restart"* ]] && [ "$(inv)" = "$inv_fin" ] \
    || fail "6) finishing the publication: $code $out"
[[ "$(exec_path)" == "$NODE_BINS/$B_COMMIT/"* ]] || fail "6) the finalize-only retry left the installed unit on $(exec_path)"
pass "6) the finalize-only retry restored B's installed unit from the sealed B (no restart); record, unit and running executable agree"
wait_identity recovery B
after=$(fingerprint)
daa6=$(field chain.virtual_daa_score <<<"$status")
pids=$(pgrep -u qaspa -x kaspad || true)
[ "$(wc -w <<<"$pids")" = 1 ] || fail "6) expected exactly one kaspad under qaspa, found: $pids"
exe=$(sudo -n readlink "/proc/$pids/exe")
obs recovery fingerprint_after "$after" daa "$daa6" kaspad_pid "$pids" kaspad_exe "$exe" instance "$(sudo -n cat "$INSTANCE")"
[ "$(sed -n 's/^marker=//p' <<<"$after")" = "$base_marker" ] && [ "$(sed -n 's/^appdir_inode=//p' <<<"$after")" = "$base_inode" ] \
    && [ "$(sudo -n cat "$INSTANCE" | field id)" = "$base_id" ] && [ "$(sed -n 's/^env_sha=//p' <<<"$after")" = "$base_env" ] \
    && [ "$daa6" -ge "$base_daa" ] || fail "6) data, identity or settings changed by the update: $after"
[ "$(readlink -f /usr/local/bin/qaspa-operator)" = "$NODE_BINS/$B_COMMIT/qaspa-operator" ] \
    && [ "$(sudo -n cat "$INSTANCE" | field artifact.commit)" = "$B_COMMIT" ] \
    && [ "$(sudo -n cat "$INSTANCE" | field previous_artifact.commit)" = "$A_COMMIT" ] \
    && [ -z "$(sudo -n cat "$INSTANCE" | field update)" ] || fail "6) helper link or install record not switched to B"
[ "$exe" = "$NODE_BINS/$B_COMMIT/kaspad" ] && [[ "$(exec_path)" == "$NODE_BINS/$B_COMMIT/"* ]] || fail "6) kaspad runs from $exe"
sudo -n test -x "$NODE_BINS/$A_COMMIT/kaspad" || fail "6) node-bin/A was removed"
pass "6) update A -> B succeeded after the interruption: running kaspad = sealed B kaspad, identity match, one kaspad from node-bin/B; same data/marker/id, maxinpeers=17 kept, DAA $base_daa -> $daa6; node-bin/A kept"
inv6=$(inv)
run sudo -n "$H" act restart --op-id "$(new_id)"
s6=$("$H" status || true)
[ "$code" = 0 ] && [ "$(field operation.outcome <<<"$out")" = succeeded ] && [ "$(inv)" != "$inv6" ] \
    && [ "$(field service.status <<<"$s6")" = ok ] || fail "6) lifecycle after the update: $code $out"
wait_identity recovery-restart B
[ "$(sudo -n readlink "/proc/$(systemctl show "$UNIT" -p MainPID --value)/exe")" = "$NODE_BINS/$B_COMMIT/kaspad" ] \
    || fail "6) after restart the unit does not run B's kaspad"
rev=$("$H" config show | field revision)
run sudo -n "$H" config set maxinpeers=16 --base-revision "$rev" --restart --op-id "$(new_id)"
[ "$code" = 0 ] && [ "$(field operation.outcome <<<"$out")" = succeeded ] || fail "6) reset maxinpeers=16: $code $out"
wait_identity recovery-reset B
pass "6) B's lifecycle works (act restart: new invocation, service ok); maxinpeers reset to 16"

# --- 7. same commit again ------------------------------------------------------------------------------
before=$(fingerprint)
update --artifact "$B_TAR" --expect-seal "$B_SEAL" --expect-commit "$B_COMMIT" --op-id "$(new_id)"
msg="$(field message <<<"$out") $(field operation.message <<<"$out")"
obs same-commit exit "$code" result "$(tail -n 1 <<<"$out")"
[ "$code" = 3 ] && [[ "$msg" == *"already installed"* ]] && [ "$(fingerprint)" = "$before" ] || fail "7) update to the installed B: $code $out"
pass "7) updating to the already installed B is refused ('already installed'); nothing changed"

# --- 8. the running Bridge versus its next start after the update (review 4904905203) ------------------------------
# The Bridge started on A (5d) keeps running A through the update. `bridge setup` re-renders the unit for B without a
# restart: status must report next start B, running A and restart_required. Only the operator's manual restart (through
# the helper) moves the process to B; nothing restarts it on its own.
B_BRIDGE=$(listed_bridge "$B_COMMIT")
[[ "$B_BRIDGE" =~ ^[0-9a-f]{64}$ ]] || fail "8) B's node-bin lists no stratum-bridge"
for _ in $(seq 1 120); do [ "$(systemctl is-active "$BUNIT" || true)" = active ] && break; sleep 1; done
binv=$(bridge_inv)
sb=$(sudo -n "$H" status | field bridge.binary)
obs bridge-after-update step before-setup binary "$sb" invocation "$binv" exe_sha256 "$(bridge_exe_sha)" a_sha "$A_BRIDGE" b_sha "$B_BRIDGE"
[ "$(field next_start.path <<<"$sb")" = "$NODE_BINS/$A_COMMIT/stratum-bridge" ] && [ "$(field matches_installed <<<"$sb")" = false ] \
    && [ "$(field running.path <<<"$sb")" = "$NODE_BINS/$A_COMMIT/stratum-bridge" ] && [ "$(field state <<<"$sb")" = current ] \
    || fail "8) after the update and before setup the Bridge unit and process should both be A's: $sb"
run sudo -n "$H" bridge setup --op-id "$(new_id)"
obs bridge-after-update step setup exit "$code" result "$(tail -n 1 <<<"$out")"
[ "$code" = 0 ] && [ "$(field operation.outcome <<<"$out")" = succeeded ] \
    && [[ "$(field operation.message <<<"$out")" == *"the running Bridge uses its binary until its next restart"* ]] \
    && [ "$(bridge_inv)" = "$binv" ] && [ "$(systemctl is-active "$BUNIT")" = active ] || fail "8) bridge setup re-render: $code $out"
sb=$(sudo -n "$H" status | field bridge.binary)
obs bridge-after-update step after-setup binary "$sb" invocation "$(bridge_inv)" exe_sha256 "$(bridge_exe_sha)"
[ "$(field next_start.path <<<"$sb")" = "$NODE_BINS/$B_COMMIT/stratum-bridge" ] && [ "$(field next_start.verified <<<"$sb")" = true ] \
    && [ "$(field path <<<"$sb")" = "$NODE_BINS/$B_COMMIT/stratum-bridge" ] && [ "$(field matches_installed <<<"$sb")" = true ] \
    && [ "$(field running.path <<<"$sb")" = "$NODE_BINS/$A_COMMIT/stratum-bridge" ] && [ "$(field running.verified <<<"$sb")" = true ] \
    && [ "$(field running.sha256 <<<"$sb")" = "$A_BRIDGE" ] && [ "$(bridge_exe_sha)" = "$A_BRIDGE" ] \
    && [ "$(field state <<<"$sb")" = restart_required ] && [ "$(field restart_required <<<"$sb")" = true ] \
    || fail "8) after the re-render without a restart: $sb"
limited=$("$H" status | field bridge.binary)
obs bridge-after-update step limited binary "$limited"
[ "$(field running.status <<<"$limited")" = unavailable ] && [ "$(field state <<<"$limited")" = unavailable ] \
    && [ -z "$(field restart_required <<<"$limited")" ] || fail "8) without administrative access the running executable must be unavailable: $limited"
same=""; [ "$A_BRIDGE" = "$B_BRIDGE" ] && same=" (A and B carry the same stratum-bridge bytes; the paths differ)"
pass "8) bridge setup re-rendered the unit for B without a restart (invocation $binv kept): next start node-bin/B (verified), running node-bin/A (/proc/<pid>/exe sha $A_BRIDGE), state restart_required$same; without administrative access the running executable is unavailable, not guessed"
run sudo -n "$H" act restart --service bridge --op-id "$(new_id)"
obs bridge-after-update step restart exit "$code" result "$(tail -n 1 <<<"$out")"
[ "$code" = 0 ] && [ "$(field operation.outcome <<<"$out")" = succeeded ] && [ "$(bridge_inv)" != "$binv" ] \
    || fail "8) manual Bridge restart through the helper: $code $out"
sb=$(sudo -n "$H" status | field bridge.binary)
obs bridge-after-update step after-restart binary "$sb" invocation "$(bridge_inv)" exe_sha256 "$(bridge_exe_sha)"
[ "$(field next_start.path <<<"$sb")" = "$NODE_BINS/$B_COMMIT/stratum-bridge" ] \
    && [ "$(field running.path <<<"$sb")" = "$NODE_BINS/$B_COMMIT/stratum-bridge" ] && [ "$(field running.verified <<<"$sb")" = true ] \
    && [ "$(field running.sha256 <<<"$sb")" = "$B_BRIDGE" ] && [ "$(bridge_exe_sha)" = "$B_BRIDGE" ] \
    && [ "$(field state <<<"$sb")" = current ] && [ "$(field restart_required <<<"$sb")" = false ] \
    || fail "8) after the manual restart: $sb"
pass "8) after the manual restart (act restart --service bridge, new invocation $(bridge_inv)) next start and running are both node-bin/B's sealed stratum-bridge (sha $B_BRIDGE), state current"

# --- 9. interrupted switch: ordinary requests do not bypass it (review 4915053575) ---------------------------------
# The test-only QASPA_OPERATOR_FAULT=switched ends an update right after `switched`: record at update.stage=switching, the
# target's node-bin placed and its unit rendered and loaded, the running process unchanged (the lock is released by the
# exit). Ordinary lifecycle and settings requests must not start the switched unit or return succeeded on RPC identity
# alone; the update to the same artifact then completes with its own checks. B is installed after 6-8, so the update
# goes B -> A (A's node-bin is already placed and is verified again).
A_ABS=$(cd "$(dirname "$A_TAR")" && pwd)/$(basename "$A_TAR")
settle switched
wait_identity switched-before B
run sudo -n env QASPA_OPERATOR_FAULT=switched "$H" update --artifact "$A_ABS" --expect-seal "$A_SEAL" --expect-commit "$A_COMMIT" --op-id "$(new_id)"
inst=$(sudo -n cat "$INSTANCE")
running=$(sudo -n readlink "/proc/$(systemctl show "$UNIT" -p MainPID --value)/exe")
obs switched step fault exit "$code" instance "$inst" exec "$(exec_path)" running "$running"
[ "$code" = 70 ] && [ "$(field artifact.commit <<<"$inst")/$(field update.stage <<<"$inst")/$(field update.to <<<"$inst")" = "$B_COMMIT/switching/$A_COMMIT" ] \
    && [[ "$(exec_path)" == "$NODE_BINS/$A_COMMIT/"* ]] && [ "$running" = "$NODE_BINS/$B_COMMIT/kaspad" ] \
    || fail "9) update B -> A interrupted at switched: exit $code, record $inst, unit $(exec_path), running $running"
pass "9) update B -> A interrupted at switched (test-only fault, exit 70): record B at update.stage=switching to A, installed unit starts node-bin/A, B still running"
before=$(fingerprint)
gate_refused switched switching "$A_COMMIT"
running=$(sudo -n readlink "/proc/$(systemctl show "$UNIT" -p MainPID --value)/exe")
[ "$(fingerprint)" = "$before" ] && [ "$running" = "$NODE_BINS/$B_COMMIT/kaspad" ] \
    && [ "$(sudo -n cat "$INSTANCE" | field update.stage)" = switching ] \
    || fail "9) a refused request changed the host: $(diff <(echo "$before") <(fingerprint) || true), running $running"
pass "9) during the interrupted switch CLI act start/restart, the Cockpit page's detached restart and config set (with and without --restart) are refused (exit 3, update.stage=switching, --expect-commit A); no new invocation, record still at switching, node.env and unit unchanged, B still running; status, journal and config show answer"
# Review of 17 December 2026: the node stops while the switch is unresolved (act stop is not gated, as a crash would). The
# update resumed in this boot must keep the recorded requirement that the node runs: A is started and verified, never
# reported "switched while stopped" with the node stopped and unverified.
run sudo -n "$H" act stop --op-id "$(new_id)"
settle switched-stopped
inst=$(sudo -n cat "$INSTANCE")
obs switched step stop exit "$code" result "$(tail -n 1 <<<"$out")" active "$(active)" instance "$inst"
[ "$code" = 0 ] && [ "$(field operation.outcome <<<"$out")" = succeeded ] && [ "$(active)" = inactive ] \
    && [ "$(field update.stage <<<"$inst")/$(field update.was_running <<<"$inst")" = switching/true ] \
    || fail "9) act stop during the interrupted switch: $code $out; $(active); record $inst"
pass "9) act stop during the interrupted switch (not gated): node stopped, the record keeps update.stage=switching with was_running true"
run sudo -n "$H" update --artifact "$A_ABS" --expect-seal "$A_SEAL" --expect-commit "$A_COMMIT" --op-id "$(new_id)"
obs switched step resume exit "$code" result "$(tail -n 1 <<<"$out")"
[ "$code" = 0 ] && [ "$(field operation.state <<<"$out")/$(field operation.outcome <<<"$out")" = final/succeeded ] \
    && [[ "$(field operation.message <<<"$out")" != *"switched while stopped"* ]] \
    || fail "9) the update to the same artifact after the interrupted switch and a stop: $code $out"
settle switched-resume
[ "$(active)" = active ] || fail "9) the resumed update left the node $(active): $out"
wait_identity switched-resume A
inst=$(sudo -n cat "$INSTANCE")
[ "$(field artifact.commit <<<"$inst")" = "$A_COMMIT" ] && [ "$(field previous_artifact.commit <<<"$inst")" = "$B_COMMIT" ] \
    && [ -z "$(field update <<<"$inst")" ] && [[ "$(exec_path)" == "$NODE_BINS/$A_COMMIT/"* ]] \
    && [ "$(readlink -f /usr/local/bin/qaspa-operator)" = "$NODE_BINS/$A_COMMIT/qaspa-operator" ] \
    || fail "9) after the resumed update: record $inst, unit $(exec_path), helper link $(readlink -f /usr/local/bin/qaspa-operator)"
pass "9) the update to the same artifact with a new ID, after the node had stopped, started and completed the switch with its own checks ('$(field operation.message <<<"$out" | cut -c1-120)'): sealed A running with identity match, record A with previous B and no transition, helper link A"

# --- 10. a failed B whose A unit cannot be restored: record failed, B's unit installed (review 4915559692) -----------
# The SYNTHETIC failing B (case 4) with the test-only QASPA_OPERATOR_FAULT=a-unit-not-restorable: B fails with the same
# node DB and A's kept unit counts as unusable, so the update closes as failed/a_unit_not_restorable while the installed
# unit is still B's and the record names A. Nothing ordinary may activate that unit; a plain start is skipped by the
# unit's ExecCondition. The same-A reinstall then re-renders A's unit, and an explicit start runs verified A.
settle unit-not-restorable
wait_identity unit-not-restorable-before A
inst=$(sudo -n cat "$INSTANCE")
[ "$(field artifact.commit <<<"$inst")" = "$A_COMMIT" ] && [ -z "$(field update <<<"$inst")" ] || fail "10) precondition: $inst"
run sudo -n env QASPA_OPERATOR_FAULT=a-unit-not-restorable "$H" update --artifact "$syn_tar" --expect-seal "$syn_seal" \
    --expect-commit "$synthetic" --op-id "$(new_id)"
inst=$(sudo -n cat "$INSTANCE")
msg=$(field operation.message <<<"$out")
obs unit-not-restorable step fault exit "$code" result "$(tail -n 1 <<<"$out")" instance "$inst" exec "$(exec_path)"
[ "$code" = 5 ] && [ "$(field operation.state <<<"$out")" = uncertain ] && [[ "$msg" == *"A cannot be restored"* ]] \
    && [[ "$msg" == *"injected fault at a-unit-not-restorable"* ]] || fail "10) the failed B without a restorable A: $code $out"
[ "$(field update.stage <<<"$inst")/$(field update.reason <<<"$inst")/$(field artifact.commit <<<"$inst")" \
    = "failed/a_unit_not_restorable/$A_COMMIT" ] || fail "10) record: $inst"
settle unit-not-restorable
[[ "$(exec_path)" == "$NODE_BINS/$synthetic/"* ]] && [ "$(active)" != active ] \
    && [ "$(systemctl show "$UNIT" -p Result --value)" = exec-condition ] \
    || fail "10) expected B's unit installed and its automatic restart skipped: $(exec_path) $(active) $(systemctl show "$UNIT" -p Result --value)"
pass "10) failed B without a restorable A (test-only fault): uncertain (exit 5); record failed/a_unit_not_restorable naming A while the installed unit starts node-bin/$synthetic; B's next automatic restart was skipped by the ExecCondition (Result=exec-condition)"
before=$(fingerprint)
gate_refused unit-not-restorable failed "$A_COMMIT"
[ "$(fingerprint)" = "$before" ] || fail "10) a refused request changed the host: $(diff <(echo "$before") <(fingerprint) || true)"
pass "10) CLI act start/restart, the Cockpit page's detached restart and config set (with and without --restart) are refused (exit 3: next start not the recorded artifact, update.stage=failed, same-A reinstall guidance); no new invocation, record, unit and node.env unchanged; status, journal and config show answer"
# SIMULATED (labelled): a start without a helper request, as a boot does for the enabled unit.
main=$(main_before)
sleep 1 # a new second, so that --since sees only this attempt
since=$(date '+%Y-%m-%d %H:%M:%S')
set +e; sudo -n systemctl start "$UNIT"; start_code=$?; set -e
sleep 7 # longer than RestartSec=5
settle unit-not-restorable
result=$(systemctl show "$UNIT" -p Result --value)
journal=$(sudo -n journalctl -u "$UNIT" --since "$since" -o cat --no-pager | tail -n 20)
obs unit-not-restorable step simulated-start simulated true start_exit "$start_code" active "$(active)" result "$result" journal "$journal"
# The skipped start job has its own InvocationID (see no_new_main): the rest of the fingerprint must be unchanged.
[ "$(active)" = inactive ] && [ "$result" = exec-condition ] && [[ "$journal" == *"update.stage=failed"* ]] \
    && [ "$(fingerprint | grep -v '^invocation=')" = "$(grep -v '^invocation=' <<<"$before")" ] \
    || fail "10) a plain start of B's unit after the failed update was not skipped: $(active) result $result, journal: $journal, $(diff <(echo "$before") <(fingerprint) || true)"
no_new_main unit-not-restorable "$main" "$journal"
run sudo -n "$H" act stop --op-id "$(new_id)"
[ "$code" = 0 ] && [ "$(field operation.outcome <<<"$out")" = succeeded ] || fail "10) act stop: $code $out"
pass "10) SIMULATED start without a helper request is skipped by the ExecCondition (inactive, Result=exec-condition, no main process, refusal in the journal); act stop answers"
# The documented safe repair: a same-A reinstall re-renders and reloads A's unit without starting it.
a_parent=$(mktemp -d /var/tmp/qaspa-fit-reinstall.XXXXXXXX)
REINSTALL_DIRS+=("$a_parent")
rec dir "$a_parent"
sudo -n bash "$NODE_BINS/$A_COMMIT/verify-node-role.sh" "$A_TAR" "$a_parent/a" "$A_SEAL" "$A_COMMIT" pq-devnet >/dev/null \
    || fail "10) A's verifier rejected A for the reinstall"
run sudo -n "$H" install --from "$a_parent/a" --expect-seal "$A_SEAL" --expect-commit "$A_COMMIT" --op-id "$(new_id)"
obs unit-not-restorable step reinstall exit "$code" result "$(tail -n 1 <<<"$out")" exec "$(exec_path)" active "$(active)"
[ "$code" = 0 ] && [ "$(field operation.outcome <<<"$out")" = succeeded ] && [[ "$(exec_path)" == "$NODE_BINS/$A_COMMIT/"* ]] \
    && grep -q "^ExecStart=$NODE_BINS/$A_COMMIT/kaspad " "$UNIT_FILE" && [ "$(active)" = inactive ] \
    || fail "10) same-A reinstall: $code $out; unit $(exec_path) $(active)"
sudo -n rm -rf -- "$a_parent" && unrec dir "$a_parent"
pass "10) the same-A reinstall re-rendered A's unit (unit file and loaded ExecStart node-bin/A) without starting it"
run sudo -n "$H" act start --op-id "$(new_id)"
obs unit-not-restorable step start exit "$code" result "$(tail -n 1 <<<"$out")"
[ "$code" = 0 ] && [ "$(field operation.outcome <<<"$out")" = succeeded ] || fail "10) explicit start after the repair: $code $out"
wait_identity unit-not-restorable-start A
id=$(new_id)
inv10=$(inv)
run sudo -n "$H" act restart --op-id "$id" --detach
for _ in $(seq 1 180); do
    run "$H" op --id "$id"
    [ "$(field operation.state <<<"$out")" = final ] && break
    sleep 1
done
obs unit-not-restorable step cockpit-restart exit "$code" result "$(tail -n 1 <<<"$out")"
[ "$(field operation.outcome <<<"$out")" = succeeded ] && [ "$(inv)" != "$inv10" ] || fail "10) the Cockpit page's restart after the repair: $code $out"
wait_identity unit-not-restorable-restart A
pass "10) after the repair the explicit start and the Cockpit page's detached restart succeed: sealed A running with identity match (the record keeps the closed failed update, consistent with the unit)"

# --- 11. the restoring decision is durable before any rollback (review 4907402004) -----------------------------------
# A SYNTHETIC stalled B (its kaspad is a minimal ELF that only waits): the unit runs it, settled, but it never verifies, so the update fails
# after the readiness wait with the same node DB and must record restoring before it touches the unit.
stalled=$(printf 'qaspa-fit-stalled-b' | sha1sum | cut -c1-40)
resealed synthetic-stalled-b stalled-kaspad "$stalled"
st_tar=$fix_tar st_seal=$fix_seal
# check_unrolled CASE STAGE: after a receipt without rollback, the record shows STAGE (to the stalled B, naming A), the
# installed unit still starts the stalled B, unit.prev is still A's unit and the running process is still the stalled B.
check_unrolled() {
    local inst exe
    inst=$(sudo -n cat "$INSTANCE")
    exe=$(sudo -n readlink "/proc/$(systemctl show "$UNIT" -p MainPID --value)/exe" || true)
    obs "$1" step unrolled instance "$inst" exec "$(exec_path)" running "$exe" unit_prev_sha "$(rsha "$STATE/unit.prev")"
    [ "$(field update.stage <<<"$inst")/$(field update.to <<<"$inst")/$(field artifact.commit <<<"$inst")" = "$2/$stalled/$A_COMMIT" ] \
        && [[ "$(exec_path)" == "$NODE_BINS/$stalled/"* ]] && [ "$(rsha "$STATE/unit.prev")" = "$a_unit_sha" ] \
        && [ "$(active)" = active ] && [ "$exe" = "$NODE_BINS/$stalled/kaspad" ] \
        || fail "$1: expected no rollback (record $2, unit and process the stalled B, unit.prev A's): $inst, unit $(exec_path), running $exe"
}
# check_check CASE CODE: the stalled B's own activation check, as the service user, against the durable record.
check_check() {
    local c
    set +e; c=$(sudo -n -u qaspa "$NODE_BINS/$stalled/qaspa-operator" activation-check --node-bin "$NODE_BINS/$stalled"); local rc=$?; set -e
    obs "$1" step activation-check exit "$rc" result "$c"
    [ "$rc" = "$2" ] || fail "$1: activation check for the stalled B exited $rc, expected $2: $c"
}
# retry_recovers CASE: update to the stalled B with a new ID (no fault) ends final/failed with A restored and verified.
retry_recovers() {
    run sudo -n "$H" update --artifact "$st_tar" --expect-seal "$st_seal" --expect-commit "$stalled" --op-id "$(new_id)"
    obs "$1" step retry exit "$code" result "$(tail -n 1 <<<"$out")" instance "$(sudo -n cat "$INSTANCE")"
    [ "$code" = 1 ] && [ "$(field operation.outcome <<<"$out")" = failed ] && [[ "$(field operation.message <<<"$out")" == *"A restored (succeeded"* ]] \
        && [ -z "$(sudo -n cat "$INSTANCE" | field update)" ] || fail "$1: retry: $code $out"
    settle "$1"
    wait_identity "$1-retry" A
    [[ "$(exec_path)" == "$NODE_BINS/$A_COMMIT/"* ]] || fail "$1: A's unit not restored: $(exec_path)"
}

# 11a. Failure before the restoring record is published: no rollback; the durable record (switching) still admits B.
settle restoring-unpublished
wait_identity restoring-unpublished-before A
a_unit_sha=$(rsha "$UNIT_FILE")
run sudo -n env QASPA_OPERATOR_FAULT=restoring-unpublished "$H" update --artifact "$st_tar" --expect-seal "$st_seal" \
    --expect-commit "$stalled" --op-id "$(new_id)"
msg=$(field operation.message <<<"$out")
obs restoring-unpublished step fault exit "$code" result "$(tail -n 1 <<<"$out")"
[ "$code" = 5 ] && [ "$(field operation.state <<<"$out")" = uncertain ] && [[ "$msg" == *"A's recovery was not started"* ]] \
    && [[ "$msg" == *"still reads update.stage=switching"* ]] && [[ "$msg" == *"nothing was rolled back"* ]] \
    || fail "11a) failure before the restoring record: $code $out"
check_unrolled restoring-unpublished switching
check_check restoring-unpublished 0
pass "11a) the restoring record could not be published (test-only fault): uncertain (exit 5); record still switching to the stalled B, B's unit and process kept, unit.prev A's: nothing rolled back; the activation check admits B (in-flight target of the durable switching record)"
# SIMULATED (labelled) interruption: the node process is killed; Restart= starts the unit again, as the durable record admits.
inv11=$(inv)
sudo -n systemctl kill --signal=SIGKILL --kill-whom=main "$UNIT"
for _ in $(seq 1 60); do [ "$(active)" = active ] && [ "$(inv)" != "$inv11" ] && break; sleep 1; done
settle restoring-unpublished
check_unrolled restoring-unpublished switching
pass "11a) SIMULATED kill of the node process: Restart= started the stalled B again (switching admits it); still no rollback"
retry_recovers restoring-unpublished
pass "11a) the retry (update to the same B, new ID) restarted B, saw it fail, recorded restoring durably, then restored and verified A; transition cleared"

# 11b. The restoring record replaced but its durability not established: no rollback; the record says restoring, so the
# activation check now skips B, and the same-B retry only recovers A.
a_unit_sha=$(rsha "$UNIT_FILE")
run sudo -n env QASPA_OPERATOR_FAULT=restoring-unsynced "$H" update --artifact "$st_tar" --expect-seal "$st_seal" \
    --expect-commit "$stalled" --op-id "$(new_id)"
msg=$(field operation.message <<<"$out")
obs restoring-unsynced step fault exit "$code" result "$(tail -n 1 <<<"$out")"
[ "$code" = 5 ] && [ "$(field operation.state <<<"$out")" = uncertain ] && [[ "$msg" == *"durability cannot be established"* ]] \
    && [[ "$msg" == *"nothing was rolled back"* ]] && [[ "$msg" == *"retry restoring A"* ]] || fail "11b) unsynced restoring record: $code $out"
check_unrolled restoring-unsynced restoring
check_check restoring-unsynced 3
# SIMULATED (labelled) interruption: the node process is killed; the restart is now skipped by the ExecCondition.
# Review 4917516718, DISPOSABLE GUEST (labelled): the record is first made unavailable to the service user, so the
# automatic restart meets no readable record; it is skipped (fail closed), where before it would have started B again.
record_saved
record_unreadable restoring-unsynced-unreadable
check_check restoring-unsynced-unreadable 3
sleep 1 # a new second, so that --since sees only this attempt
since=$(date '+%Y-%m-%d %H:%M:%S')
killed_pid=$(systemctl show "$UNIT" -p MainPID --value)
main=$(main_before)
restarts=$(systemctl show "$UNIT" -p NRestarts --value)
[ "$killed_pid" != 0 ] && [ "$(active)" = active ] || fail "11b) precondition: the stalled B is not running ($(active), MainPID $killed_pid)"
sudo -n systemctl kill --signal=SIGKILL --kill-whom=main "$UNIT"
sleep 7 # longer than RestartSec=5
settle restoring-unsynced
journal=$(sudo -n journalctl -u "$UNIT" --since "$since" -o cat --no-pager | tail -n 20)
obs restoring-unsynced step simulated-kill active "$(active)" result "$(systemctl show "$UNIT" -p Result --value)" \
    killed_pid "$killed_pid" restarts_before "$restarts" restarts "$(systemctl show "$UNIT" -p NRestarts --value)" journal "$journal"
[ "$(active)" != active ] && [ "$(systemctl show "$UNIT" -p Result --value)" = exec-condition ] \
    && [[ "$journal" == *"installation record cannot be read or is invalid"* ]] && [[ "$journal" == *"Permission denied"* ]] \
    && [[ "$journal" == *"fail closed"* ]] \
    || fail "11b) the stalled B restarted without a readable record: $(active), journal: $journal"
# The killed process's own ExecMain values may remain (or be reset to 0); a restart would replace them with a new
# nonzero PID and timestamp.
no_new_main restoring-unsynced-restart "$main" "$journal"
pass "11b) DISPOSABLE-GUEST record unavailable to the service user (mode 0600): a SIMULATED kill's automatic restart (Restart=) is skipped by the ExecCondition (fail closed: Result=exec-condition, no new main process, repair guidance in the journal)"
record_restored restoring-unsynced-unreadable
check_check restoring-unsynced 3
# The readable record's own decision: a plain start of the stalled B is skipped because the record says restoring.
start_skipped restoring-unsynced "update.stage=restoring"
pass "11b) restoring record not durable (test-only fault): uncertain (exit 5), no rollback (B's unit and process, unit.prev A's); the record says restoring, so the activation check refuses B: with the exact record restored a plain start is skipped (Result=exec-condition, update.stage=restoring in the journal)"
retry_recovers restoring-unsynced
pass "11b) the same-B retry only restored and verified A, then cleared the transition"

# 11c. An error reported after the record was replaced: read back, synced again, and the recovery proceeds.
run sudo -n env QASPA_OPERATOR_FAULT=restoring-unconfirmed "$H" update --artifact "$st_tar" --expect-seal "$st_seal" \
    --expect-commit "$stalled" --op-id "$(new_id)"
obs restoring-unconfirmed step fault exit "$code" result "$(tail -n 1 <<<"$out")" instance "$(sudo -n cat "$INSTANCE")"
[ "$code" = 1 ] && [ "$(field operation.outcome <<<"$out")" = failed ] && [[ "$(field operation.message <<<"$out")" == *"A restored (succeeded"* ]] \
    && [ -z "$(sudo -n cat "$INSTANCE" | field update)" ] || fail "11c) error reported after the replaced record: $code $out"
settle restoring-unconfirmed
wait_identity restoring-unconfirmed A
pass "11c) an error reported after the restoring record was replaced (test-only fault): the record read back and synced, then A restored and verified in the same operation (final/failed, exit 1)"

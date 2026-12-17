#!/usr/bin/env bash
# Guest side of the Operator fit reboot job: runs inside a disposable Ubuntu 24.04 guest VM as the guest's
# administrator (sudo -n). The controller (operator/fit/reboot_fit.sh, on the runner) copies the files in and runs
#   reboot_guest.sh install EVIDENCE TAR SEAL COMMIT   stock Cockpit and the documented first trusted step for A
#   install-cut|install-after EVIDENCE TAR SEAL COMMIT [A_KASPAD]
#        the install of A paused (test-only QASPA_OPERATOR_FAULT=pause:published) right after its node-bin was placed
#        and the unit published and enabled, record at `placed`; the controller cuts the power (QEMU SIGKILL) there.
#        After it: the canary lost its unsynced payload, the placed node-bin and the page are intact, the boot starts the
#        sealed kaspad if the (unsynced) enablement symlink was already committed, the cut operation is uncertain, and
#        rerunning the same install finishes it (enabled, sealed kaspad running); then a fixture miner run
#        leaves the chain past genesis (then stopped)
# then, around each reboot or power cut of the same guest, one pair of modes per round:
#   upd-cut|upd-cut-after EVIDENCE switching A_COMMIT A_SEAL A_KASPAD B_TAR B_SEAL B_COMMIT B_KASPAD
#        power cut during an update A -> B paused (pause:switched) right after B's node-bin was placed, the record
#        saved at `switching` and B's unit rendered and loaded, before the restart. After it: canary lost, B's node-bin
#        intact, the boot does not start the unverified B (the unit's activation check skips it; review of 980e75e2),
#        record and status at switching, the cut operation uncertain; the retry with a new ID recovers A on the same
#        node DB (the node ran before: A started and verified), which is the starting point of the next rounds.
#   upd-before|upd-after EVIDENCE STAGE A_COMMIT A_SEAL A_KASPAD B_TAR B_SEAL B_COMMIT B_KASPAD
#        STAGE `switching`: the node stopped by the operator, then an update A -> B submitted detached, its worker
#        parked at `switched` (test-only pause); after the reboot the boot skips the unverified B, the unfinished update
#        is reported, a reinstall is refused, the retry recovers A and keeps it stopped (the operator's intent), an
#        explicit start runs A, and a new update to B (its publication failed on purpose with the test-only
#        QASPA_OPERATOR_FAULT=publish-cockpit) leaves the record at finalizing.
#        STAGE `finalizing`: the reboot with the record at finalizing; after it the same checks, then the retry finishes
#        the update and the record, the unit and the running executable all name B.
#   before|after EVIDENCE COMMIT KASPAD_SHA STAGE   a finished operation, the recorded state, and one operation in flight
#        at the reboot: `submitted` (a durable reservation, its worker parked at worker-started before taking it) or
#        `running` (taken: the worker parked at op-running, holding the host lock, before its systemctl restart), both
#        parked by the test-only fault hook, which the detached submission passes on to its worker; `power`: `before`
#        stops after the finished operation and `inflight EVIDENCE` submits a detached restart parked at op-running and
#        prints QASPA-POWER-CUT <result>, on which the controller kills QEMU (power loss). After the reboot: units,
#        sealed binary, status, the operations store and a new operation that is not blocked.
#   cfg-cut|cfg-cut-after EVIDENCE COMMIT KASPAD_SHA   power cut during `config set outpeers=N --restart`, paused
#        (pause:settings-saved) right after node.env was written, before the restart and the final record. After it:
#        canary lost, node.env is the new revision with the previous one kept, the boot applied it (saved = effective =
#        /proc cmdline), the cut operation uncertain, and a new change on the current revision applies.
#   bridge-before|bridge-after EVIDENCE COMMIT KASPAD_SHA   the Bridge set up with `bridge setup` and started with
#        `act start --service bridge`, Stratum listening; after the reboot it is enabled and running again (README §6:
#        setup enables it at boot), with the same settings, status and listener.
# KASPAD_SHA / A_KASPAD / B_KASPAD are sha256 of built-cli/kaspad from each sealed artifact's artifact-inputs.sha256 (the
# controller checks those lists against the seals). EVIDENCE is on the guest's disk, so the state recorded before the
# reboot is read back after it (after the power loss of `before power` the controller restores it; the cut modes
# `sync` before the window under test, and the controller hands the cut point back as cut.env). Every wait is bounded; a failure stops
# the script with a FAIL line in $EVIDENCE/reboot-checks.log.
# shellcheck disable=SC2024  # redirects write the admin's own evidence files, not root's
set -euo pipefail
MODE=${1:?usage: reboot_guest.sh install|install-cut|install-after|upd-cut|upd-cut-after|upd-before|upd-after|before|inflight|after|cfg-cut|cfg-cut-after|bridge-before|bridge-after EVIDENCE ...}
EVIDENCE=${2:?evidence dir}
shift 2
mkdir -p "$EVIDENCE"
LOG=$EVIDENCE/reboot-checks.log
UNIT=qaspa-node.service
BUNIT=qaspa-bridge.service
H=/usr/local/bin/qaspa-operator
INSTANCE=/var/lib/qaspa-operator/instance.json
OPS=/var/lib/qaspa-operator/operations.json
MARKER=/var/lib/qaspa/node/.qaspa-instance
UNIT_FILE=/etc/systemd/system/$UNIT
BUNIT_FILE=/etc/systemd/system/$BUNIT
BYAML=/etc/qaspa/bridge.yaml
NODE_ENV=/etc/qaspa/node.env
NODE_BINS=/opt/qaspa/node-bin
STATE=$EVIDENCE/before.env

log() { echo "$*" | tee -a "$LOG"; }
pass() { log "PASS [$MODE] $*"; }
fail() { log "FAIL [$MODE] $*"; exit 1; }
# field PATH: one value from the JSON on stdin (a.b.0.c); objects as compact JSON, null as empty.
field() { python3 -I -c 'import json,sys
v=json.load(sys.stdin)
for k in sys.argv[1].split("."):
    v=v[int(k)] if isinstance(v,list) else (v.get(k) if isinstance(v,dict) else None)
print(json.dumps(v,sort_keys=True,separators=(",",":")) if isinstance(v,(dict,list)) else ("" if v is None else v))' "$1"; }
prop() { systemctl show "$UNIT" -p "$1" --value; }
bprop() { systemctl show "$BUNIT" -p "$1" --value; }
rsha() { sudo -n cat "$1" | sha256sum | cut -c1-64; }
rec() { sudo -n cat "$INSTANCE"; }
new_id() { cat /proc/sys/kernel/random/uuid; }
run() { set +e; out=$("$@" 2>>"$EVIDENCE/stderr.txt"); code=$?; set -e; }
guest_ids() {
    echo "boot_id=$(cat /proc/sys/kernel/random/boot_id)"
    echo "machine_id=$(cat /etc/machine-id)"
    echo "product_uuid=$(sudo -n cat /sys/class/dmi/id/product_uuid)"
    echo "root_fs_uuid=$(findmnt -n -o UUID /)"
}
b() { grep "^$1=" "$STATE" | head -n 1 | cut -d= -f2-; }
# Wait until the unit is active with no job and the helper reports the expected chain identity.
wait_ready() { # NAME DEADLINE_S
    local name=$1 deadline=$((SECONDS + $2)) out=""
    while [ $SECONDS -lt $deadline ]; do
        if [ "$(prop ActiveState)" = active ] && [ "$(prop Job)" = "" ] \
            && out=$("$H" status 2>/dev/null) && [ "$(field chain.status <<<"$out")" = ok ] \
            && [ "$(field chain.identity.match <<<"$out")" = True ]; then
            echo "$out" > "$EVIDENCE/status-$name.json"
            return 0
        fi
        sleep 1
    done
    echo "$out" > "$EVIDENCE/status-$name.json"
    fail "$name: $UNIT not active with a matching chain identity within $2 s (ActiveState=$(prop ActiveState), Job=$(prop Job), chain.status=$(field chain.status <<<"${out:-null}"))"
}
exe_sha() { local pid; pid=$(prop MainPID); [ "$pid" != 0 ] || fail "$UNIT has no main PID"; sudo -n sha256sum "/proc/$pid/exe" | cut -c1-64; }
exe_path() { sudo -n readlink "/proc/$(prop MainPID)/exe"; }
unit_kaspad() { grep -o "$NODE_BINS/[0-9a-f]*/kaspad" "$UNIT_FILE" | head -n 1; }
op_view() { # ID -> sets OP_OUT and OP_CODE
    set +e; OP_OUT=$("$H" op --id "$1"); OP_CODE=$?; set -e
}
# The common record of one guest before a reboot.
record_state() { # STATUS-JSON
    local st=$1
    guest_ids
    echo "invocation=$(prop InvocationID)"; echo "pid=$(prop MainPID)"; echo "exe_sha=$(exe_sha)"; echo "exe_path=$(exe_path)"
    echo "instance_id=$(field install.id <<<"$st")"; echo "instance_sha=$(rsha "$INSTANCE")"
    echo "marker=$(sudo -n cat "$MARKER")"; echo "unit_sha=$(rsha "$UNIT_FILE")"; echo "node_env_sha=$(rsha "$NODE_ENV")"
    echo "artifact=$(field install.artifact <<<"$st")"
    echo "sink=$(field chain.dag.sink <<<"$st")"; echo "daa=$(field chain.dag.virtual_daa_score <<<"$st")"
    echo "blocks=$(field chain.dag.block_count <<<"$st")"
}
# Same guest (machine-id, SMBIOS UUID, root fs) on a new boot.
same_guest() {
    [ -f "$STATE" ] || fail "no state recorded before the reboot ($STATE)"
    now_ids=$(guest_ids); echo "$now_ids" > "$EVIDENCE/guest-ids-after.txt"
    a() { grep "^$1=" <<<"$now_ids" | cut -d= -f2-; }
    [ "$(a boot_id)" != "$(b boot_id)" ] || fail "boot ID unchanged ($(a boot_id)): the guest did not reboot"
    for k in machine_id product_uuid root_fs_uuid; do
        [ "$(a $k)" = "$(b $k)" ] || fail "$k changed across the reboot: $(b $k) -> $(a $k) (not the same guest)"
    done
    pass "same guest (machine-id $(a machine_id), SMBIOS UUID $(a product_uuid), root fs $(a root_fs_uuid)), new boot ID $(b boot_id) -> $(a boot_id)"
}
# The durable operations store after the reboot: it parses, carries its schema and unique IDs, holds the required IDs,
# and every record it shares with the snapshot taken before the reboot is byte-for-byte the same (except EXCEPT).
store_check() { # SNAPSHOT AFTER EXCEPT REQUIRED-ID...
    local res
    res=$(python3 -I - "$@" 2>&1 <<'PY'
import json, sys
snap_path, after_path, except_id, *required = sys.argv[1:]
try:
    after = json.load(open(after_path))
except ValueError as e:
    sys.exit(f"{after_path} is not valid JSON: {e}")
snap = json.load(open(snap_path))
recent = after.get("recent")
if after.get("schema") != "qaspa.operator.operations.v1" or not isinstance(recent, list) or not 0 < len(recent) <= 16:
    sys.exit(f"store schema/recent malformed: schema={after.get('schema')!r}, {type(recent).__name__}")
ids = [r.get("id") for r in recent]
if len(set(ids)) != len(ids) or not all(isinstance(r.get("state"), str) and r.get("action") for r in recent):
    sys.exit(f"store records malformed or duplicated: {ids}")
missing = [i for i in required if i not in ids]
if missing:
    sys.exit(f"store lacks {missing}")
before = {r["id"]: r for r in snap.get("recent", [])}
changed = [r["id"] for r in recent if r["id"] in before and r["id"] != except_id and r != before[r["id"]]]
if changed:
    sys.exit(f"records changed across the reboot: {changed}")
kept = sum(1 for r in recent if r["id"] in before)
print(f"store ok: {len(recent)} records, unique IDs, {kept} shared with the snapshot byte-identical (except {except_id or 'none'})")
PY
    ) || fail "operations store after the reboot: $res"
    pass "operations store parses after the reboot ($res)"
}
# Bridge view helpers.
bridge_listed() { sed -n 's/^\([0-9a-f]\{64\}\)  stratum-bridge$/\1/p' "$1/SHA256SUMS"; }
bridge_exe_sha() { local pid; pid=$(bprop MainPID); [ "$pid" != 0 ] || fail "$BUNIT has no main PID"; sudo -n sha256sum "/proc/$pid/exe" | cut -c1-64; }
stratum_ss() { ss -Hltn 'sport = :5555' | awk '{print $4}' | sort | tr '\n' ' '; }
wait_bridge() { # NAME DEADLINE_S: running, its /api/stats answers and the Stratum listener is open
    local name=$1 deadline=$((SECONDS + $2)) out=""
    while [ $SECONDS -lt $deadline ]; do
        if [ "$(bprop ActiveState)/$(bprop SubState)" = active/running ] && out=$("$H" status 2>/dev/null) \
            && [ "$(field bridge.stats.status <<<"$out")" = ok ] && [ "$(field bridge.stratum.listening <<<"$out")" = True ]; then
            echo "$out" > "$EVIDENCE/status-$name.json"
            return 0
        fi
        sleep 1
    done
    echo "$out" > "$EVIDENCE/status-$name.json"
    fail "$name: $BUNIT not running with /api/stats and the Stratum listener within $2 s ($(bprop ActiveState)/$(bprop SubState), stats $(field bridge.stats.status <<<"${out:-null}"), listening $(field bridge.stratum.listening <<<"${out:-null}"), restarts $(bprop NRestarts))"
}
miner_daa() { # DEADLINE_S MIN_DAA: run the fixture miner until the DAA score reaches MIN_DAA, then stop it
    local deadline=$((SECONDS + $1)) daa=0
    sudo -n systemctl start qaspa-fit-miner.service
    while [ $SECONDS -lt $deadline ]; do
        daa=$("$H" status | field chain.dag.virtual_daa_score 2>/dev/null || echo 0)
        [ "${daa:-0}" -ge "$2" ] 2>/dev/null && break
        sleep 2
    done
    sudo -n systemctl stop qaspa-fit-miner.service
    [ "${daa:-0}" -ge "$2" ] 2>/dev/null || fail "fixture miner: DAA score $daa did not reach $2 within $1 s"
    echo "$daa"
}

# --- Power cuts during writes (install, update, settings) ------------------------------------------------------------
# The controller kills QEMU (SIGKILL) while the helper is paused at a chosen stage by the test-only
# QASPA_OPERATOR_FAULT=pause:<stage>. What the guest had not yet handed to its disk is then lost: its page cache.
# lazy_writeback keeps dirty pages in that cache (no periodic or background writeback) for the cut, so a write the
# helper did not fsync is lost at the cut however long the helper took; the canary shows that this holds.
CANARY_ROOT=/var/tmp/qaspa-fit-canary
lazy_writeback() {
    sudo -n sysctl -q -w vm.dirty_writeback_centisecs=0 vm.dirty_expire_centisecs=360000 vm.dirty_background_ratio=50 vm.dirty_ratio=80
    { echo "vm.dirty_writeback_centisecs=$(sysctl -n vm.dirty_writeback_centisecs) vm.dirty_expire_centisecs=$(sysctl -n vm.dirty_expire_centisecs) vm.dirty_background_ratio=$(sysctl -n vm.dirty_background_ratio) vm.dirty_ratio=$(sysctl -n vm.dirty_ratio)"
      echo "root: $(findmnt -n -o SOURCE,FSTYPE,OPTIONS /)"; } > "$EVIDENCE/writeback.txt"
}
# The canary repeats the node-bin placement as it was before a8748706, i.e. without its syncs: payload copied with no
# fsync, SHA256SUMS written and fsynced with its directory, the directory renamed into place and its parent fsynced
# (in the helper the record's fsync made that rename durable). It is written before the helper starts, so it had more
# time to reach the disk than the helper's own files when the power is cut.
canary_write() { # NAME SRC-FILE...
    local name=$1; shift
    sudo -n python3 -I - "$CANARY_ROOT/.$name.partial" "$CANARY_ROOT/$name" "$@" <<'PY' || fail "canary $name could not be written"
import hashlib, os, shutil, sys
def fsync_dir(path):
    fd = os.open(path, os.O_RDONLY)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)
part, dst, *srcs = sys.argv[1:]
os.makedirs(os.path.dirname(dst), exist_ok=True)
for d in (part, dst):
    shutil.rmtree(d, ignore_errors=True)
os.mkdir(part)
sums = []
for src in srcs:
    name = os.path.basename(src)
    shutil.copyfile(src, os.path.join(part, name))  # no fsync, as before a8748706
    sums.append(f"{hashlib.sha256(open(src, 'rb').read()).hexdigest()}  {name}\n")
with open(os.path.join(part, "SHA256SUMS.tmp"), "w") as f:
    f.write("".join(sums))
    f.flush()
    os.fsync(f.fileno())
os.rename(os.path.join(part, "SHA256SUMS.tmp"), os.path.join(part, "SHA256SUMS"))
fsync_dir(part)
os.rename(part, dst)
fsync_dir(os.path.dirname(dst))
PY
}
# After the cut: the canary's directory and its fsynced SHA256SUMS are there, and its unsynced payload is not.
canary_check() { # NAME
    local res
    res=$(sudo -n python3 -I - "$CANARY_ROOT/$1" 2>&1 <<'PY'
import hashlib, os, sys
dst = sys.argv[1]
if not os.path.isdir(dst):
    sys.exit(f"{dst} is missing after the cut: its rename was not durable, so this cut shows nothing about unsynced payload")
try:
    rows = [line.split("  ", 1) for line in open(os.path.join(dst, "SHA256SUMS")).read().splitlines()]
except OSError as e:
    sys.exit(f"the canary's fsynced SHA256SUMS is unreadable after the cut: {e}")
if not rows:
    sys.exit("the canary's fsynced SHA256SUMS is empty after the cut")
lost, seen = [], []
for want, name in rows:
    path = os.path.join(dst, name)
    size = os.path.getsize(path) if os.path.exists(path) else None
    ok = size is not None and hashlib.sha256(open(path, "rb").read()).hexdigest() == want
    seen.append(f"{name}:{'missing' if size is None else size}")
    if not ok:
        lost.append(name)
if len(lost) != len(rows):
    # Every payload file must be lost (review 4911462501): one that survived intact says nothing about a missing fsync.
    kept = [name for _, name in rows if name not in lost]
    sys.exit(f"unsynced canary payload survived the cut ({' '.join(kept)} intact; bytes after the cut: {' '.join(seen)}): "
             "this cut could not have shown a missing fsync for it")
print(f"{len(lost)}/{len(rows)} unsynced payload files lost, SHA256SUMS intact (bytes after the cut: {' '.join(seen)})")
PY
    ) || fail "canary $1: $res"
    echo "$res" > "$EVIDENCE/canary-$1.txt"
    pass "canary $1 (the node-bin placement without a8748706's syncs, written before the helper started): $res; a missing fsync in the helper would have lost its files the same way"
}
# Whether a worker unit's journal says the test-only fault hook paused it at STAGE.
worker_paused() { # UNIT STAGE
    local j
    j=$(sudo -n journalctl -u "$1" -o cat --no-pager 2>/dev/null || true)
    grep -q "injected pause after stage $2 " <<<"$j"
}
# Submit a detached restart whose worker the test-only fault hook parks at STAGE; wait (bounded) until the worker's
# journal says it is parked there. Sets PARKED to the worker's PID.
park_inflight() { # OP-ID STAGE
    local worker=qaspa-operator-op-$1.service deadline=$((SECONDS + 60))
    sudo -n env "QASPA_OPERATOR_FAULT=pause:$2" "$H" act restart --op-id "$1" --detach > "$EVIDENCE/op-inflight-submit.json" 2>&1 \
        || fail "detached submit of $1: $(cat "$EVIDENCE/op-inflight-submit.json")"
    until worker_paused "$worker" "$2"; do
        [ "$(systemctl show "$worker" -p ActiveState --value)" = active ] || fail "worker $worker is $(systemctl show "$worker" -p ActiveState --value) before pausing at $2"
        [ $SECONDS -lt $deadline ] || fail "worker $worker did not pause at $2 within 60 s"
        sleep 0.2
    done
    PARKED=$(systemctl show "$worker" -p MainPID --value)
}
alive() { local st; st=$(ps -o stat= -p "$1" 2>/dev/null || true); [ -n "$st" ] && [[ "$st" != *Z* ]]; }
# Start a helper command paused at STAGE (test-only fault hook) in the background and wait until it is paused there.
# The helper's output goes to /dev/shm (tmpfs), not to the disk under test.
start_paused() { # NAME STAGE DEADLINE_S COMMAND...
    local name=$1 stage=$2 deadline=$((SECONDS + $3)); shift 3
    PAUSE_ERR=/dev/shm/qaspa-cut-$name.err; PAUSE_OUT=/dev/shm/qaspa-cut-$name.out
    rm -f "$PAUSE_ERR" "$PAUSE_OUT"
    sudo -n env "QASPA_OPERATOR_FAULT=pause:$stage" "$@" > "$PAUSE_OUT" 2> "$PAUSE_ERR" &
    PAUSED=$!
    until grep -q "injected pause after stage $stage " "$PAUSE_ERR" 2>/dev/null; do
        alive "$PAUSED" || fail "$name: the helper ended before pausing at $stage: $(tail -n 3 "$PAUSE_ERR") $(cut -c1-400 "$PAUSE_OUT")"
        [ $SECONDS -lt $deadline ] || fail "$name: the helper did not pause at $stage within the deadline: $(tail -n 3 "$PAUSE_ERR")"
        sleep 0.1
    done
}
# Kernel evidence of the unclean stop on this boot: the root file system's journal was replayed.
fs_recovery() {
    sudo -n journalctl -k -b 0 --no-pager | grep -E 'EXT4-fs .*(recovery|orphan|clean)' > "$EVIDENCE/fs-recovery.txt" || true
    log "kernel on this boot: $(tr '\n' '|' < "$EVIDENCE/fs-recovery.txt" | cut -c1-300)"
}
# The cut point as the controller recorded it from the marker line (one KEY=VALUE per line).
cutv() { grep "^$1=" "$EVIDENCE/cut.env" | head -n 1 | cut -d= -f2-; }
# Every file of a placed node-bin equals its SHA256SUMS, and its kaspad is the sealed one.
node_bin_intact() { # NAME DIR SEALED-KASPAD
    local res
    res=$(cd "$2" && sudo -n sha256sum --strict -c SHA256SUMS 2>&1) \
        || fail "$1: $2 after the cut does not match its SHA256SUMS: $(tr '\n' ' ' <<<"$res" | cut -c1-400)"
    [ "$(rsha "$2/kaspad")" = "$3" ] || fail "$1: $2/kaspad sha256 $(rsha "$2/kaspad"), the sealed kaspad is $3"
    pass "$1: $2 intact after the cut: $(grep -c ': OK$' <<<"$res") files match its SHA256SUMS, kaspad = sealed ($3)"
}

case "$MODE" in
install)
    TAR=${1:?tar}; SEAL=${2:?seal}; COMMIT=${3:?commit}
    [[ "$SEAL" =~ ^[0-9a-f]{64}$ && "$COMMIT" =~ ^[0-9a-f]{40}$ ]] || fail "seal or commit malformed"
    # cloud-init exits 2 for a recoverable warning; any finished state is enough, the checks below are the gate.
    timeout 600 cloud-init status --wait > "$EVIDENCE/cloud-init-status.txt" 2>&1 || true
    grep -q 'status: done\|status: degraded' "$EVIDENCE/cloud-init-status.txt" || fail "cloud-init did not finish within 600 s: $(tail -n 3 "$EVIDENCE/cloud-init-status.txt")"
    { guest_ids; grep -E '^(PRETTY_NAME|VERSION_ID)=' /etc/os-release; uname -srm; systemctl --version | head -1
      echo "virt=$(systemd-detect-virt || true)"; echo "cpus=$(nproc) mem_mb=$(free -m | awk '/Mem:/{print $2}')"
      df -h / | tail -n 1; } > "$EVIDENCE/guest-environment.txt"
    sudo -n DEBIAN_FRONTEND=noninteractive apt-get -o DPkg::Lock::Timeout=600 update -q > "$EVIDENCE/apt.log" 2>&1 \
        || fail "apt-get update: $(tail -n 3 "$EVIDENCE/apt.log")"
    sudo -n DEBIAN_FRONTEND=noninteractive apt-get -o DPkg::Lock::Timeout=600 install -y -q --no-install-recommends \
        cockpit-ws cockpit-system cockpit-bridge >> "$EVIDENCE/apt.log" 2>&1 || fail "Cockpit install: $(tail -n 3 "$EVIDENCE/apt.log")"
    sudo -n systemctl enable --now cockpit.socket
    dpkg-query -W -f='${Package}=${Version}\n' cockpit-ws cockpit-system cockpit-bridge > "$EVIDENCE/cockpit-version.txt"
    pass "stock Cockpit from Ubuntu: $(tr '\n' ' ' < "$EVIDENCE/cockpit-version.txt"); cockpit.socket $(systemctl is-enabled cockpit.socket)"

    # The first trusted step with this commit's own verifier (the controller copied it as verify-node-role.sh).
    dest=/var/tmp/qaspa-node-role-$COMMIT
    sudo -n bash "$HOME/verify-node-role.sh" "$TAR" "$dest" "$SEAL" "$COMMIT" pq-devnet > "$EVIDENCE/bootstrap-verify.log" 2>&1 \
        || fail "verify-node-role.sh: $(tail -n 3 "$EVIDENCE/bootstrap-verify.log")"
    pass "first trusted step for ${COMMIT:0:12} ($(tail -n 1 "$EVIDENCE/bootstrap-verify.log" | cut -c1-60)…)"
    ;;

install-cut)
    # The install, paused right after node-bin placement and publication (record at `placed`, unit published and
    # enabled at boot, not yet started, record not final); the controller cuts the power there.
    TAR=${1:?tar}; SEAL=${2:?seal}; COMMIT=${3:?commit}
    dest=/var/tmp/qaspa-node-role-$COMMIT
    if sudo -n test -e "$INSTANCE" || sudo -n test -e "$NODE_BINS/$COMMIT"; then fail "precondition: an installation or $NODE_BINS/$COMMIT already exists"; fi
    lazy_writeback
    guest_ids > "$STATE"
    sync
    mapfile -t payload < <(sudo -n find "$dest/built-cli" -maxdepth 1 -type f | sort)
    canary_write install "${payload[@]}"
    x=$(new_id)
    start_paused install published 300 "$dest/built-cli/qaspa-operator" install --from "$dest" --expect-seal "$SEAL" --expect-commit "$COMMIT" --op-id "$x"
    r=$(rec)
    [ "$(field stage <<<"$r")" = placed ] && [ "$(field artifact.commit <<<"$r")" = "$COMMIT" ] || fail "install paused at published: record $r"
    sudo -n test -d "$NODE_BINS/$COMMIT" || fail "install paused at published: $NODE_BINS/$COMMIT is not placed"
    [ "$(unit_kaspad)" = "$NODE_BINS/$COMMIT/kaspad" ] && [ "$(systemctl is-enabled "$UNIT")" = enabled ] && [ "$(prop ActiveState)" = inactive ] \
        || fail "install paused at published: unit starts $(unit_kaspad), $(systemctl is-enabled "$UNIT" || true), $(prop ActiveState)"
    [ "$(readlink "$H")" = "$NODE_BINS/$COMMIT/qaspa-operator" ] || fail "install paused at published: helper link $(readlink "$H" || true)"
    echo "QASPA-POWER-CUT op=$x stage=published record_stage=placed record_id=$(field id <<<"$r") unit_exec=$(unit_kaspad) enabled=$(systemctl is-enabled "$UNIT") active=$(prop ActiveState)"
    sleep 120
    fail "the power was not cut within 120 s"
    ;;

install-after)
    TAR=${1:?tar}; SEAL=${2:?seal}; COMMIT=${3:?commit}; A_KASPAD=${4:?sealed kaspad}
    dest=/var/tmp/qaspa-node-role-$COMMIT
    same_guest
    fs_recovery
    canary_check install
    node_bin_intact "install cut" "$NODE_BINS/$COMMIT" "$A_KASPAD"
    # The Cockpit page published before the cut (checked before the resume, which would republish a damaged one).
    page=$(sudo -n diff -r "$dest/operator/cockpit/qaspa" /usr/local/share/cockpit/qaspa 2>&1) \
        || fail "install cut: the Cockpit page published before the cut differs from the sealed extraction: $(cut -c1-400 <<<"$page")"
    [ "$(readlink "$H")" = "$NODE_BINS/$COMMIT/qaspa-operator" ] || fail "install cut: helper link $(readlink "$H" || true) after the cut"
    pass "install cut: the published Cockpit page ($(sudo -n ls /usr/local/share/cockpit/qaspa | tr '\n' ' ')) equals the sealed extraction byte for byte, and the helper link names the placed node-bin"
    x=$(cutv op)
    r=$(rec); echo "$r" > "$EVIDENCE/instance-after-cut.json"
    [ "$(field stage <<<"$r")" = placed ] && [ "$(field id <<<"$r")" = "$(cutv record_id)" ] && [ "$(field artifact.commit <<<"$r")" = "$COMMIT" ] \
        && [ "$(field artifact.node_bin <<<"$r")" = "$NODE_BINS/$COMMIT" ] || fail "instance record after the cut: $r"
    [ "$(unit_kaspad)" = "$NODE_BINS/$COMMIT/kaspad" ] || fail "unit after the cut starts $(unit_kaspad)"
    # The unit file is fsynced (write_atomic); its enablement symlink is not, and becomes durable with the next ext4
    # journal commit (at the latest the final record's fsync). The cut may come before that: then the boot does not
    # start the node and the resumed install enables and starts it. Both are checked; which one happened is recorded.
    enabled=$(systemctl is-enabled "$UNIT" 2>/dev/null || true)
    echo "enablement_after_cut=$enabled" >> "$EVIDENCE/cut.env"
    if [ "$enabled" = enabled ]; then
        wait_ready after-boot 300
        [ "$(prop NRestarts)" = 0 ] && [ "$(exe_sha)" = "$A_KASPAD" ] && [ "$(exe_path)" = "$NODE_BINS/$COMMIT/kaspad" ] \
            || fail "$UNIT after the cut: exe $(exe_path) sha256 $(exe_sha) (sealed $A_KASPAD), restarts $(prop NRestarts)"
        booted="the boot started $UNIT from the placed node-bin: /proc/$(prop MainPID)/exe = $(exe_path), sha256 = sealed kaspad, 0 restarts"
    elif [ "$enabled" = disabled ]; then
        [ "$(prop ActiveState)" = inactive ] || fail "$UNIT is $(prop ActiveState) after the cut although it is not enabled"
        "$H" status > "$EVIDENCE/status-after-boot.json" || fail "status after the cut failed"
        booted="the enablement symlink was not yet durable at the cut (unit disabled, not started by the boot)"
    else
        fail "unit enablement after the cut: '$enabled'"
    fi
    st=$(cat "$EVIDENCE/status-after-boot.json")
    [ "$(field install.stage <<<"$st")" = placed ] || fail "status install after the cut: $(field install <<<"$st"), expected stage placed"
    pass "after the cut: record parses at stage placed (id $(field id <<<"$r")), the unit file starts the placed node-bin; $booted; status reports install stage placed"
    sudo -n cp "$OPS" "$EVIDENCE/operations-after-boot.json"
    echo '{"recent": []}' > "$EVIDENCE/operations-empty.json"
    store_check "$EVIDENCE/operations-empty.json" "$EVIDENCE/operations-after-boot.json" "" "$x"
    op_view "$x"; echo "$OP_OUT" > "$EVIDENCE/install-at-cut.json"
    running_msg="the operation worker ended before recording a final result; re-observe the unit state"
    [ "$OP_CODE" = 5 ] && [ "$(field operation.state <<<"$OP_OUT")" = uncertain ] && [ "$(field operation.message <<<"$OP_OUT")" = "$running_msg" ] \
        && [ "$(field operation.boot_id <<<"$OP_OUT")" = "$(b boot_id)" ] || fail "install $x after the cut: exit $OP_CODE $OP_OUT"
    pass "the install cut at stage published is uncertain (exit 5) bound to the previous boot: \"$running_msg\""
    # The documented path: rerun the same install (README §2: re-running it resumes). It verifies the placed node-bin, never rewrites it.
    y=$(new_id)
    run sudo -n "$dest/built-cli/qaspa-operator" install --from "$dest" --expect-seal "$SEAL" --expect-commit "$COMMIT" --op-id "$y"
    echo "$out" > "$EVIDENCE/install-result.json"
    [ "$code" = 0 ] && [ "$(field operation.action <<<"$out")/$(field operation.state <<<"$out")/$(field operation.outcome <<<"$out")" = install/final/succeeded ] \
        && [[ "$(field operation.message <<<"$out")" != *differs* ]] || fail "install resume $y after the cut: exit $code $out"
    [ "$(field stage <<<"$(rec)")" = final ] || fail "record after the resumed install: $(rec)"
    run sudo -n "$H" install --from "$dest" --expect-seal "$SEAL" --expect-commit "$COMMIT" --op-id "$x"
    [ "$code" = 5 ] && [ "$(field result <<<"$out")" = existing ] || fail "repeating $x after the resume: exit $code $out"
    pass "resumed the same install ($y): final/succeeded, '$(field operation.message <<<"$(cat "$EVIDENCE/install-result.json")" | cut -c1-160)'; record final; the cut operation's ID returns existing (exit 5)"
    wait_ready installed 180
    [ "$(exe_sha)" = "$A_KASPAD" ] && [ "$(exe_path)" = "$NODE_BINS/$COMMIT/kaspad" ] && [ "$(systemctl is-enabled "$UNIT")" = enabled ] \
        || fail "after the resumed install: $UNIT $(systemctl is-enabled "$UNIT" || true), kaspad $(exe_path) sha256 $(exe_sha), sealed $A_KASPAD"
    pass "after the resumed install $UNIT is enabled and runs the sealed kaspad from the placed node-bin ($(exe_path))"

    # Fixture miner (outside the node role): move the chain past genesis so the reboot can show the chain data kept.
    (cd "$HOME/fixture" && sha256sum --strict --quiet -c SHA256SUMS) || fail "fixture miner hash mismatch"
    sudo -n install -d -m 0755 /opt/qaspa-fit/bin
    sudo -n install -m 0555 "$HOME/fixture/miner-agent" /opt/qaspa-fit/bin/miner-agent
    payout=$(python3 -I -c 'import json,sys; print(json.load(open(sys.argv[1]))["payout_address"])' "$HOME/pq_mining_h2_payout.json")
    sed -e "s|@MINER_BIN@|/opt/qaspa-fit/bin|g" -e "s|@PAYOUT@|$payout|g" "$HOME/qaspa-fit-miner.service" \
        | sudo -n tee /etc/systemd/system/qaspa-fit-miner.service > /dev/null
    sudo -n systemctl daemon-reload
    daa=$(miner_daa 300 20)
    [ "$(systemctl is-enabled qaspa-fit-miner.service 2>/dev/null || true)" = disabled ] || fail "fixture miner must stay disabled at boot"
    pass "fixture miner moved the chain to DAA score $daa, then stopped; it is not enabled at boot"
    ;;

upd-before | upd-after | upd-cut | upd-cut-after)
    STAGE=${1:?stage}; A_COMMIT=${2:?}; A_SEAL=${3:?}; A_KASPAD=${4:?}; B_TAR=${5:?}; B_SEAL=${6:?}; B_COMMIT=${7:?}; B_KASPAD=${8:?}
    [[ "$STAGE" == switching || "$STAGE" == finalizing ]] || fail "stage must be switching or finalizing"
    UPD=$EVIDENCE/../update.env  # shared by the two update rounds
    A_BIN=$NODE_BINS/$A_COMMIT; B_BIN=$NODE_BINS/$B_COMMIT
    # The running node: one of the two sealed executables, the one the installed unit starts.
    which_runs() { # NAME -> A|B
        local sha path; sha=$(exe_sha); path=$(exe_path)
        [ "$path" = "$(unit_kaspad)" ] || fail "$1: kaspad runs from $path, the installed unit starts $(unit_kaspad)"
        if [ "$path" = "$A_BIN/kaspad" ] && [ "$sha" = "$A_KASPAD" ]; then echo A
        elif [ "$path" = "$B_BIN/kaspad" ] && [ "$sha" = "$B_KASPAD" ]; then echo B
        else fail "$1: kaspad $path sha256 $sha is neither sealed A ($A_KASPAD) nor sealed B ($B_KASPAD)"; fi
    }
    # The record names A with update.stage=STAGE to B, and status shows exactly that.
    unfinished() { # NAME STAGE
        local r st; r=$(rec); st=$("$H" status)
        echo "$st" > "$EVIDENCE/status-$1.json"
        [ "$(field artifact.commit <<<"$r")/$(field update.stage <<<"$r")/$(field update.to <<<"$r")" = "$A_COMMIT/$2/$B_COMMIT" ] \
            || fail "$1: instance record artifact $(field artifact.commit <<<"$r") update $(field update <<<"$r"), expected A at stage $2 to B"
        [ "$(field install.artifact.commit <<<"$st")/$(field install.update.stage <<<"$st")/$(field install.update.to <<<"$st")" = "$A_COMMIT/$2/$B_COMMIT" ] \
            || fail "$1: status install: artifact $(field install.artifact.commit <<<"$st") update $(field install.update <<<"$st"); it must report the unfinished update (A, stage $2, to B)"
    }
    # A same-A reinstall from the first trusted step's extraction is refused while the update is unfinished.
    reinstall_refused() { # NAME
        local unit_before inst_before inv_before msg
        unit_before=$(rsha "$UNIT_FILE"); inst_before=$(rsha "$INSTANCE"); inv_before=$(prop InvocationID)
        run sudo -n "$H" install --from "/var/tmp/qaspa-node-role-$A_COMMIT" --expect-seal "$A_SEAL" --expect-commit "$A_COMMIT" --op-id "$(new_id)"
        echo "$out" > "$EVIDENCE/reinstall-$1.json"
        msg="$(field message <<<"$out") $(field operation.message <<<"$out")"
        [ "$code" = 3 ] && [[ "$msg" == *unfinished* ]] && [ "$(rsha "$UNIT_FILE")" = "$unit_before" ] \
            && [ "$(rsha "$INSTANCE")" = "$inst_before" ] && [ "$(prop InvocationID)" = "$inv_before" ] \
            || fail "$1: same-A reinstall during the unfinished update: exit $code $out"
        pass "$1: same-A reinstall is refused (exit 3, '$(cut -c1-110 <<<"${msg# }")…'); unit, record and invocation unchanged"
    }
    # Review of 980e75e2 (C/N, option 2): the boot after a reboot that interrupted `switching` does not start the
    # unverified B. The enabled unit is B's; its activation check skips the start: inactive, Result=exec-condition, no
    # main process, no restart, no "Started" line, and the reason in this boot's journal.
    boot_skipped() { # NAME
        local deadline=$((SECONDS + 300)) journal started
        until [ "$(prop Result)" = exec-condition ] && [ "$(prop ActiveState)" = inactive ] && [ -z "$(prop Job)" ]; do
            [ $SECONDS -lt $deadline ] || break
            sleep 1
        done
        journal=$(sudo -n journalctl -b -u "$UNIT" -o cat --no-pager | tail -n 30)
        echo "$journal" > "$EVIDENCE/journal-$1.txt"
        [ "$(prop UnitFileState)" = enabled ] && [ "$(prop ActiveState)" = inactive ] && [ "$(prop Result)" = exec-condition ] \
            && [ "$(prop MainPID)" = 0 ] && [ "$(prop NRestarts)" = 0 ] && [ "$(unit_kaspad)" = "$B_BIN/kaspad" ] \
            || fail "$1: the boot did not skip the unverified B: $(prop UnitFileState) $(prop ActiveState), Result $(prop Result), MainPID $(prop MainPID), restarts $(prop NRestarts), unit starts $(unit_kaspad); journal: $journal"
        started=no; grep -q '^Started ' <<<"$journal" && started=yes
        [[ "$journal" == *"interrupted by a reboot"* ]] && [[ "$journal" == *"Skipped due to"* ]] && [ "$started" = no ] \
            || fail "$1: this boot's journal lacks the activation check's reason or the skip, or shows a start: $journal"
        ! pgrep -f "^$B_BIN/kaspad" >/dev/null || fail "$1: a kaspad from $B_BIN runs"
        pass "$1: the boot skipped the unverified B (enabled unit starts $B_BIN/kaspad; inactive, Result=exec-condition, MainPID 0, 0 restarts, no Started line; journal: switch interrupted by a reboot)"
    }
    # Power cut during an update at `switching` (STAGE switching): A's helper paused right after B's node-bin was
    # placed, the record saved at `switching` and B's unit rendered and loaded, before the restart onto B.
    if [ "$MODE" = upd-cut ]; then
        wait_ready before-cut 120
        st=$(cat "$EVIDENCE/status-before-cut.json")
        [ "$(field artifact.commit <<<"$(rec)")" = "$A_COMMIT" ] && [ -z "$(field update <<<"$(rec)")" ] \
            || fail "precondition: A installed with no update, got $(rec)"
        [ "$(which_runs before)" = A ] || fail "precondition: A's sealed kaspad is not running"
        ! sudo -n test -e "$B_BIN" || fail "precondition: $B_BIN exists, so the update would not place B's files"
        lazy_writeback
        record_state "$st" > "$STATE"
        echo "unit_exec=$(unit_kaspad)" >> "$STATE"
        sudo -n cp "$OPS" "$EVIDENCE/operations-before-cut.json"
        sync
        mapfile -t payload < <(sudo -n find "/var/tmp/qaspa-node-role-$A_COMMIT/built-cli" -maxdepth 1 -type f | sort)
        canary_write update "${payload[@]}"
        x=$(new_id)
        start_paused update switched 300 "$H" update --artifact "$B_TAR" --expect-seal "$B_SEAL" --expect-commit "$B_COMMIT" --op-id "$x"
        r=$(rec)
        [ "$(field artifact.commit <<<"$r")/$(field update.stage <<<"$r")/$(field update.to <<<"$r")" = "$A_COMMIT/switching/$B_COMMIT" ] \
            || fail "update paused at switched: record $r"
        sudo -n test -d "$B_BIN" && [ "$(unit_kaspad)" = "$B_BIN/kaspad" ] \
            || fail "update paused at switched: $B_BIN $(sudo -n test -d "$B_BIN" && echo placed || echo absent), the unit starts $(unit_kaspad)"
        [ "$(exe_path)" = "$A_BIN/kaspad" ] || fail "update paused at switched: the node already runs $(exe_path); the cut must come before the restart onto B"
        echo "QASPA-POWER-CUT op=$x stage=switched record_stage=switching unit_exec=$(unit_kaspad) running=$(exe_path)"
        sleep 120
        fail "the power was not cut within 120 s"
    fi
    if [ "$MODE" = upd-cut-after ]; then
        same_guest
        fs_recovery
        canary_check update
        node_bin_intact "update cut" "$B_BIN" "$B_KASPAD"
        boot_skipped after-boot-cut
        unfinished after-boot-cut switching
        [ "$(sudo -n cat "$MARKER")" = "$(b marker)" ] && [ "$(rsha "$NODE_ENV")" = "$(b node_env_sha)" ] \
            || fail "data marker or node.env changed across the cut"
        pass "after the cut: record and status A at update stage switching to B; data marker and node.env kept"
        sudo -n cp "$OPS" "$EVIDENCE/operations-after-boot.json"
        x=$(cutv op)
        store_check "$EVIDENCE/operations-before-cut.json" "$EVIDENCE/operations-after-boot.json" "$x" "$x"
        op_view "$x"; echo "$OP_OUT" > "$EVIDENCE/update-at-cut.json"
        want="the operation worker ended before recording a final result; re-observe the unit state"
        [ "$OP_CODE" = 5 ] && [ "$(field operation.state <<<"$OP_OUT")" = uncertain ] && [ "$(field operation.message <<<"$OP_OUT")" = "$want" ] \
            && [ "$(field operation.boot_id <<<"$OP_OUT")" = "$(b boot_id)" ] || fail "update $x after the cut: exit $OP_CODE $OP_OUT"
        pass "the update cut at switched is uncertain (exit 5) bound to the previous boot: \"$want\""
        # The documented path after a reboot (README §5): the update to B again with a new ID recovers A on the same node
        # DB; the node ran before the switch and the unit is enabled, so A is started and verified.
        y=$(new_id)
        run sudo -n "$H" update --artifact "$B_TAR" --expect-seal "$B_SEAL" --expect-commit "$B_COMMIT" --op-id "$y"
        echo "$out" > "$EVIDENCE/update-retry-after-cut.json"
        msg=$(field operation.message <<<"$out")
        [ "$code" = 1 ] && [ "$(field operation.state <<<"$out")/$(field operation.outcome <<<"$out")" = final/failed ] \
            && [[ "$msg" == *"B $B_COMMIT was not installed"*"interrupted by a reboot"*"so A is started"* ]] \
            && [[ "$msg" == *"A restored"*"sealed kaspad running, identity match; update transition cleared"* ]] \
            || fail "update retry $y after the cut: exit $code $out"
        wait_ready after-retry-cut 120
        r=$(rec); st=$(cat "$EVIDENCE/status-after-retry-cut.json")
        [ "$(field artifact.commit <<<"$r")" = "$A_COMMIT" ] && [ -z "$(field update <<<"$r")" ] && [ -z "$(field install.update <<<"$st")" ] \
            || fail "record after the retry: $r"
        [ "$(readlink -f "$H")" = "$A_BIN/qaspa-operator" ] && [ "$(which_runs after-retry-cut)" = A ] \
            || fail "after the retry: helper link $(readlink -f "$H"), running $(exe_path)"
        [ "$(field chain.dag.sink <<<"$st")" = "$(b sink)" ] && [ "$(field chain.dag.virtual_daa_score <<<"$st")" = "$(b daa)" ] \
            || fail "chain data: sink $(field chain.dag.sink <<<"$st") DAA $(field chain.dag.virtual_daa_score <<<"$st"), before the cut $(b sink) DAA $(b daa)"
        pass "retry $y recovered A after the cut (final/failed, exit 1: '$(cut -c1-150 <<<"$msg")…'): record A with no update, helper link A, sealed A running from the restored unit; chain sink $(b sink) at DAA $(b daa) kept"
        exit 0
    fi
    if [ "$MODE" = upd-before ]; then
        wait_ready "before-$STAGE" 120
        st=$(cat "$EVIDENCE/status-before-$STAGE.json")
        if [ "$STAGE" = switching ]; then
            [ "$(field artifact.commit <<<"$(rec)")" = "$A_COMMIT" ] && [ -z "$(field update <<<"$(rec)")" ] \
                && [ -z "$(field install.update <<<"$st")" ] || fail "precondition: A installed with no update, got $(rec)"
            [ "$(which_runs before)" = A ] || fail "precondition: A's sealed kaspad is not running"
        else
            unfinished before finalizing
            [ "$(which_runs before)" = B ] || fail "precondition: B's sealed kaspad is not running at stage finalizing"
        fi
        record_state "$st" > "$STATE"
        echo "unit_exec=$(unit_kaspad)" >> "$STATE"
        sudo -n cp "$INSTANCE" "$EVIDENCE/instance-before.json"
        if [ "$STAGE" = switching ]; then
            # The operator stops the node before the update (review of 980e75e2: the recovery after the reboot keeps it).
            run sudo -n "$H" act stop --op-id "$(new_id)"
            [ "$code" = 0 ] && [ "$(field operation.outcome <<<"$out")" = succeeded ] && [ "$(prop ActiveState)" = inactive ] \
                || fail "act stop before the update: exit $code $out"
            x=$(new_id); worker=qaspa-operator-op-$x.service
            # The worker is parked by the test-only fault hook at `switched` (record at switching, B's node-bin placed,
            # B's unit rendered and loaded, before the restart): deterministic, no race against the worker.
            run sudo -n env QASPA_OPERATOR_FAULT=pause:switched "$H" update --artifact "$B_TAR" --expect-seal "$B_SEAL" --expect-commit "$B_COMMIT" --op-id "$x" --detach
            echo "$out" > "$EVIDENCE/update-submit.json"
            [ "$code" = 0 ] || fail "detached update A -> B: exit $code $out"
            deadline=$((SECONDS + 300))
            until worker_paused "$worker" switched; do
                [ "$(systemctl show "$worker" -p ActiveState --value)" = active ] || fail "worker $worker ended before pausing at switched: $(sudo -n journalctl -u "$worker" -o cat --no-pager | tail -n 3 | tr '\n' ' ')"
                [ $SECONDS -lt $deadline ] || fail "worker $worker did not pause at switched within 300 s"
                sleep 0.2
            done
            frozen=$(systemctl show "$worker" -p MainPID --value)
            [ "$(rec | field update.stage)/$(rec | field update.was_running)" = switching/False ] \
                || fail "worker parked at switched but the record says $(rec | field update)"
            op_view "$x"; echo "$OP_OUT" > "$EVIDENCE/update-at-reboot.json"
            [ "$OP_CODE" = 0 ] && [ "$(field operation.state <<<"$OP_OUT")" = pending ] \
                || fail "update $x was not in flight when frozen at switching (the interruption was not exercised): exit $OP_CODE $OP_OUT"
            { echo "x=$x"; echo "x_worker=$worker"; echo "x_op=$(field operation <<<"$OP_OUT")"; echo "unit_exec_at_reboot=$(unit_kaspad)"; } >> "$STATE"
            sudo -n cp "$INSTANCE" "$EVIDENCE/instance-at-reboot.json"
            sudo -n cp "$OPS" "$EVIDENCE/operations-at-reboot.json"
            [ "$(prop ActiveState)" = inactive ] || fail "the stopped node was started by the update: $(prop ActiveState)"
            pass "update $x A ${A_COMMIT:0:7} -> B ${B_COMMIT:0:7} in flight with the node stopped by the operator: record at update.stage=switching (was_running false), worker $worker parked at switched (pid $frozen, test-only pause), operation pending; installed unit then starts $(unit_kaspad), nothing running"
        else
            sudo -n cp "$OPS" "$EVIDENCE/operations-at-reboot.json"
            pass "record at update.stage=finalizing (A recorded, B running verified): $(grep -E '^(boot_id|invocation|exe_path|daa|sink)=' "$STATE" | tr '\n' ' ')"
        fi
        exit 0
    fi

    # upd-after
    same_guest
    if [ "$STAGE" = switching ]; then
        boot_skipped "after-boot-$STAGE"
        unfinished "after-boot-$STAGE" "$STAGE"
        [ "$(sudo -n cat "$MARKER")" = "$(b marker)" ] && [ "$(rsha "$NODE_ENV")" = "$(b node_env_sha)" ] \
            || fail "data marker or node.env changed across the reboot"
    else
        wait_ready "after-boot-$STAGE" 300
        [ "$(prop UnitFileState)" = enabled ] && [ "$(prop ActiveState)/$(prop SubState)" = active/running ] \
            && [ "$(prop InvocationID)" != "$(b invocation)" ] && [ "$(prop NRestarts)" = 0 ] \
            || fail "$UNIT after the reboot: $(prop UnitFileState) $(prop ActiveState)/$(prop SubState), invocation $(prop InvocationID) (before $(b invocation)), restarts $(prop NRestarts)"
        runs=$(which_runs after-boot)
        unfinished "after-boot-$STAGE" "$STAGE"
        [ "$(sudo -n cat "$MARKER")" = "$(b marker)" ] && [ "$(rsha "$NODE_ENV")" = "$(b node_env_sha)" ] \
            || fail "data marker or node.env changed across the reboot"
        st=$(cat "$EVIDENCE/status-after-boot-$STAGE.json")
        [ "$(field chain.dag.sink <<<"$st")" = "$(b sink)" ] && [ "$(field chain.dag.virtual_daa_score <<<"$st")" = "$(b daa)" ] \
            || fail "chain data: sink $(field chain.dag.sink <<<"$st") DAA $(field chain.dag.virtual_daa_score <<<"$st"), before the reboot $(b sink) DAA $(b daa)"
        pass "$UNIT enabled, active from the boot (new invocation, 0 restarts), running sealed $runs ($(exe_path)), which the installed unit starts; chain sink $(b sink) at DAA $(b daa) kept"
    fi
    sudo -n cp "$OPS" "$EVIDENCE/operations-after-boot.json"
    st=$("$H" status)
    if [ "$STAGE" = switching ]; then
        x=$(b x)
        store_check "$EVIDENCE/operations-at-reboot.json" "$EVIDENCE/operations-after-boot.json" "$x" "$x"
        op_view "$x"; echo "$OP_OUT" > "$EVIDENCE/update-after-boot.json"
        o=$(field operation <<<"$OP_OUT")
        want="the operation worker ended before recording a final result; re-observe the unit state"
        [ "$OP_CODE" = 5 ] && [ "$(field state <<<"$o")" = uncertain ] && [ "$(field message <<<"$o")" = "$want" ] \
            && [ "$(field boot_id <<<"$o")" = "$(b boot_id)" ] \
            || fail "update $x after the reboot: exit $OP_CODE, expected uncertain (exit 5) '$want' bound to boot $(b boot_id): $OP_OUT"
        [ "$(field operation.id <<<"$st")/$(field operation.state <<<"$st")" = "$x/uncertain" ] \
            || fail "status operation: $(field operation.id <<<"$st")/$(field operation.state <<<"$st"), expected $x/uncertain"
        pass "status reports the unfinished update honestly: install.artifact A ${A_COMMIT:0:7}, install.update {stage: switching, to: B ${B_COMMIT:0:7}}, latest operation $x uncertain (exit 5) '$want'"
        inv=$(prop InvocationID)
        run sudo -n "$H" update --artifact "$B_TAR" --expect-seal "$B_SEAL" --expect-commit "$B_COMMIT" --op-id "$x" --detach
        [ "$code" = 5 ] && [ "$(field result <<<"$out")" = existing ] && [ "$(prop InvocationID)" = "$inv" ] \
            || fail "repeating update $x after the reboot: exit $code $out"
        [ "$(systemctl show "$(b x_worker)" -p ActiveState --value)" != active ] || fail "worker $(b x_worker) is active after the reboot"
        pass "repeating update $x returns existing (exit 5) and runs nothing; its worker unit is gone"
        reinstall_refused after-boot-switching
        # The retry with a new ID recovers A on the same node DB (README §5) and keeps the operator's stopped intent: A's
        # unit restored and loaded, nothing started, the transition cleared.
        y=$(new_id)
        run sudo -n "$H" update --artifact "$B_TAR" --expect-seal "$B_SEAL" --expect-commit "$B_COMMIT" --op-id "$y"
        echo "$out" > "$EVIDENCE/update-retry.json"
        msg=$(field operation.message <<<"$out")
        [ "$code" = 1 ] && [ "$(field operation.state <<<"$out")/$(field operation.outcome <<<"$out")" = final/failed ] \
            && [[ "$msg" == *"B $B_COMMIT was not installed"*"interrupted by a reboot"*"restored but not started"* ]] \
            && [[ "$msg" == *"A's unit installed and loaded, nothing running; update transition cleared"* ]] \
            || fail "retry $y from switching after the reboot: exit $code $out"
        r=$(rec)
        [ "$(field artifact.commit <<<"$r")" = "$A_COMMIT" ] && [ -z "$(field update <<<"$r")" ] && [ "$(unit_kaspad)" = "$A_BIN/kaspad" ] \
            && [[ "$(prop ExecStart)" == *"path=$A_BIN/kaspad "* ]] && [ "$(prop ActiveState)" = inactive ] && [ "$(prop MainPID)" = 0 ] \
            && [ "$(readlink -f "$H")" = "$A_BIN/qaspa-operator" ] \
            || fail "after the recovery: record $r, unit starts $(unit_kaspad), loaded $(prop ExecStart), $(prop ActiveState), MainPID $(prop MainPID)"
        pass "retry $y recovered A and kept the operator's stopped intent (final/failed, exit 1: '$(cut -c1-150 <<<"$msg")…'): record A with no update, A's unit installed and loaded, nothing running, helper link A"
        run sudo -n "$H" act start --op-id "$(new_id)"
        [ "$code" = 0 ] && [ "$(field operation.outcome <<<"$out")" = succeeded ] || fail "act start of the recovered A: exit $code $out"
        wait_ready after-start 120
        st=$(cat "$EVIDENCE/status-after-start.json")
        [ "$(which_runs after-start)" = A ] && [ "$(field chain.dag.sink <<<"$st")" = "$(b sink)" ] \
            && [ "$(field chain.dag.virtual_daa_score <<<"$st")" = "$(b daa)" ] \
            || fail "after act start: running $(exe_path), sink $(field chain.dag.sink <<<"$st") DAA $(field chain.dag.virtual_daa_score <<<"$st"), before the reboot $(b sink) DAA $(b daa)"
        pass "the operator's act start runs sealed A from the recorded node-bin; chain sink $(b sink) at DAA $(b daa) kept"
        # A new update to B, its publication failed on purpose (test-only fault): the record at finalizing for the next round.
        w=$(new_id)
        run sudo -n env QASPA_OPERATOR_FAULT=publish-cockpit "$H" update --artifact "$B_TAR" --expect-seal "$B_SEAL" --expect-commit "$B_COMMIT" --op-id "$w"
        echo "$out" > "$EVIDENCE/update-to-finalizing.json"
        [ "$code" = 1 ] && [ "$(field operation.state <<<"$out")/$(field operation.outcome <<<"$out")" = final/failed ] \
            && [[ "$(field operation.message <<<"$out")" == *"runs verified"*"injected fault at publish-cockpit"* ]] \
            || fail "update $w to B (publication fault injected): exit $code $out"
        wait_ready after-update 120
        [ "$(which_runs after-update)" = B ] || fail "after the update B's sealed kaspad does not run"
        unfinished after-update finalizing
        [ "$(readlink -f "$H")" = "$A_BIN/qaspa-operator" ] || fail "the helper link moved despite the publication fault: $(readlink -f "$H")"
        echo "y=$w" > "$UPD"
        pass "update $w: B verified and running ($(exe_path), sealed sha256), publication failed on purpose (QASPA_OPERATOR_FAULT=publish-cockpit, test-only): final/failed, record on A at stage finalizing, helper link still A"
        exit 0
    fi

    # finalizing
    y=$(grep '^y=' "$UPD" | cut -d= -f2)
    [ "$runs" = B ] || fail "after the reboot at finalizing the unit runs $runs, expected B"
    [ "$(rsha "$INSTANCE")" = "$(b instance_sha)" ] || fail "instance record changed across the reboot"
    store_check "$EVIDENCE/operations-at-reboot.json" "$EVIDENCE/operations-after-boot.json" "" "$y"
    [ "$(field operation.id <<<"$st")/$(field operation.state <<<"$st")/$(field operation.outcome <<<"$st")" = "$y/final/failed" ] \
        || fail "status operation: $(field operation <<<"$st"), expected the failed publication $y"
    pass "status reports the unfinished update honestly: install.artifact A, install.update {stage: finalizing, to: B}, latest operation $y final/failed; B runs ($(exe_path))"
    reinstall_refused after-boot-finalizing
    inv=$(prop InvocationID)
    z=$(new_id)
    run sudo -n "$H" update --artifact "$B_TAR" --expect-seal "$B_SEAL" --expect-commit "$B_COMMIT" --op-id "$z"
    echo "$out" > "$EVIDENCE/update-finish.json"
    [ "$code" = 0 ] && [ "$(field operation.state <<<"$out")/$(field operation.outcome <<<"$out")" = final/succeeded ] \
        && [[ "$(field operation.message <<<"$out")" == *"without a restart"* ]] && [ "$(prop InvocationID)" = "$inv" ] \
        || fail "finishing retry $z: exit $code $out (invocation $inv -> $(prop InvocationID))"
    r=$(rec); st=$("$H" status); echo "$st" > "$EVIDENCE/status-finished.json"
    [ "$(field artifact.commit <<<"$r")" = "$B_COMMIT" ] && [ "$(field previous_artifact.commit <<<"$r")" = "$A_COMMIT" ] \
        && [ -z "$(field update <<<"$r")" ] && [ -z "$(field install.update <<<"$st")" ] \
        && [ "$(field install.artifact.commit <<<"$st")" = "$B_COMMIT" ] || fail "record after the finishing retry: $r"
    [ "$(readlink -f "$H")" = "$B_BIN/qaspa-operator" ] || fail "helper link $(readlink -f "$H"), expected $B_BIN/qaspa-operator"
    [ "$(which_runs finished)" = B ] && [ "$(sudo -n sha256sum "$(field artifact.node_bin <<<"$r")/kaspad" | cut -c1-64)" = "$(exe_sha)" ] \
        || fail "the running kaspad is not the recorded artifact's"
    ! sudo -n test -e "/var/lib/qaspa-operator/staging/$B_COMMIT" || fail "staging for B left behind"
    pass "retry $z finished the update without a restart (invocation kept): record B with previous A and no update, status install B with update null, helper link B; /proc/$(prop MainPID)/exe sha256 = sealed B kaspad = the recorded node-bin's kaspad"
    inv=$(prop InvocationID)
    run sudo -n "$H" act restart --op-id "$(new_id)"
    [ "$code" = 0 ] && [ "$(field operation.outcome <<<"$out")" = succeeded ] && [ "$(prop InvocationID)" != "$inv" ] \
        || fail "act restart after the finished update: exit $code $out"
    wait_ready after-finish-restart 120
    [ "$(which_runs after-finish-restart)" = B ] || fail "after a restart the unit does not run B"
    pass "act restart after the finished update: new invocation, still sealed B from the recorded node-bin"
    ;;

before)
    COMMIT=${1:?commit}; KASPAD_SHA=${2:?kaspad sha256}; STAGE=${3:?stage}
    [[ "$STAGE" == submitted || "$STAGE" == running || "$STAGE" == power ]] || fail "stage must be submitted, running or power"
    # A finished operation: a synchronous restart through the helper.
    fin=$(new_id)
    set +e; sudo -n "$H" act restart --op-id "$fin" > "$EVIDENCE/op-finished-result.json"; code=$?; set -e
    [ "$code" = 0 ] || fail "restart before the reboot: exit $code $(cat "$EVIDENCE/op-finished-result.json")"
    wait_ready before 120
    op_view "$fin"; echo "$OP_OUT" > "$EVIDENCE/op-finished-before.json"
    fin_op=$(field operation <<<"$OP_OUT")
    [ "$OP_CODE" = 0 ] && [ "$(field state <<<"$fin_op")/$(field outcome <<<"$fin_op")" = final/succeeded ] \
        || fail "finished operation $fin: exit $OP_CODE $OP_OUT"
    st=$(cat "$EVIDENCE/status-before.json")
    [ "$(prop UnitFileState)" = enabled ] || fail "$UNIT is $(prop UnitFileState) at boot, not enabled"
    sha=$(exe_sha); path=$(exe_path)
    [ "$sha" = "$KASPAD_SHA" ] || fail "running kaspad $path has sha256 $sha, the sealed built-cli/kaspad is $KASPAD_SHA"
    [ "$path" = "$NODE_BINS/$COMMIT/kaspad" ] || fail "running kaspad is $path, not $NODE_BINS/$COMMIT/kaspad"
    sudo -n cp "$OPS" "$EVIDENCE/operations-before.json"
    sudo -n cp "$INSTANCE" "$EVIDENCE/instance-before.json"
    { record_state "$st"; echo "fin=$fin"; echo "fin_op=$fin_op"; } > "$STATE"
    grep -q '^sink=.' "$STATE" && [ "$(b daa)" -ge 20 ] || fail "chain position unavailable: $(grep -E '^(sink|daa)=' "$STATE")"
    pass "recorded: $(grep -E '^(boot_id|machine_id|product_uuid|invocation|exe_sha|instance_id|daa|sink)=' "$STATE" | tr '\n' ' ')"
    pass "finished operation $fin: final/succeeded (exit 0)"
    # power: the in-flight operation is submitted by `inflight`, right before the controller cuts the power.
    [ "$STAGE" != power ] || exit 0

    # An operation in flight at the reboot: a detached restart whose worker is parked by the test-only fault hook (the
    # submission passes QASPA_OPERATOR_FAULT to its worker), deterministically: `submitted` at worker-started (the
    # worker runs but has not taken the reservation), `running` at op-running (taken and recorded as running under the
    # host lock, before its systemctl restart). The reboot's SIGTERM ends the parked worker; the record stays pending.
    inf=$(new_id); worker=qaspa-operator-op-$inf.service
    pause="worker-started"; [ "$STAGE" = submitted ] || pause="op-running"
    park_inflight "$inf" "$pause"
    frozen=$PARKED
    op_view "$inf"; echo "$OP_OUT" > "$EVIDENCE/op-inflight-before.json"
    inf_op=$(field operation <<<"$OP_OUT")
    want_submitted=True; [ "$STAGE" = submitted ] || want_submitted=False
    [ "$OP_CODE" = 0 ] && [ "$(field state <<<"$inf_op")" = pending ] && [ "$(field submitted <<<"$inf_op")" = "$want_submitted" ] \
        || fail "operation $inf was not in flight at stage $STAGE (submitted=$want_submitted) with its worker parked at $pause: exit $OP_CODE $OP_OUT"
    # While it is in flight, a new mutation is refused as a conflict.
    set +e; sudo -n "$H" act restart --op-id "$(new_id)" > "$EVIDENCE/act-during-inflight.json"; code=$?; set -e
    [ "$code" = 4 ] || fail "a new act while $inf is in flight: exit $code, expected 4 (conflict): $(cat "$EVIDENCE/act-during-inflight.json")"
    { echo "inf=$inf"; echo "inf_worker=$worker"; echo "inf_op=$inf_op"; echo "inf_submitted=$(field submitted <<<"$inf_op")"; } >> "$STATE"
    sudo -n cp "$OPS" "$EVIDENCE/operations-at-reboot.json"
    pass "in-flight operation $inf: pending (submitted=$(field submitted <<<"$inf_op")), worker $worker parked at $pause (pid $frozen, test-only pause); a new act is refused with exit 4 meanwhile"
    ;;

inflight)
    # Power loss with an operation in flight: a detached restart whose worker is parked at op-running (taken, recorded
    # as running under the host lock, before its systemctl restart). The marker line goes out once it is parked there;
    # the controller kills QEMU on it. Nothing after it matters.
    inf=$(new_id)
    park_inflight "$inf" op-running
    echo "QASPA-POWER-CUT $(tr -d '\n' < "$EVIDENCE/op-inflight-submit.json")"
    sleep 60
    ;;

after)
    COMMIT=${1:?commit}; KASPAD_SHA=${2:?kaspad sha256}; STAGE=${3:?stage}
    same_guest
    if [ "$STAGE" = power ]; then
        # Evidence of the unclean stop: the root file system's journal was replayed on this boot.
        sudo -n journalctl -k -b 0 --no-pager | grep -E 'EXT4-fs .*(recovery|orphan|clean)' > "$EVIDENCE/fs-recovery.txt" || true
        log "kernel on this boot: $(tr '\n' '|' < "$EVIDENCE/fs-recovery.txt" | cut -c1-300)"
    fi

    wait_ready after-boot 300
    st=$(cat "$EVIDENCE/status-after-boot.json")
    [ "$(prop UnitFileState)" = enabled ] && [ "$(prop ActiveState)/$(prop SubState)" = active/running ] \
        || fail "$UNIT after the reboot: $(prop UnitFileState) $(prop ActiveState)/$(prop SubState)"
    [ "$(prop InvocationID)" != "$(b invocation)" ] || fail "$UNIT invocation $(prop InvocationID) is the one from before the reboot"
    [ "$(prop NRestarts)" = 0 ] || fail "$UNIT restarted $(prop NRestarts) times on this boot"
    sha=$(exe_sha); path=$(exe_path)
    [ "$sha" = "$KASPAD_SHA" ] && [ "$sha" = "$(b exe_sha)" ] || fail "running kaspad sha256 $sha, sealed $KASPAD_SHA, before the reboot $(b exe_sha)"
    [ "$path" = "$NODE_BINS/$COMMIT/kaspad" ] || fail "running kaspad is $path after the reboot"
    first=$(sudo -n journalctl -b -u "$UNIT" -o json --output-fields=_SYSTEMD_INVOCATION_ID -n 10000 2>/dev/null \
        | python3 -I -c 'import json,sys
ids=[]
for l in sys.stdin:
    i=json.loads(l).get("_SYSTEMD_INVOCATION_ID")
    if i and i not in ids: ids.append(i)
print(" ".join(ids))' || true)
    pass "$UNIT enabled and active/running on the new boot (invocation $(b invocation) -> $(prop InvocationID), started by the boot, 0 restarts); /proc/$(prop MainPID)/exe = $path, sha256 = sealed $sha; invocations in this boot's journal: ${first:-none}"

    # Helper status: same instance, artifact, settings and chain data.
    [ "$(field install.status <<<"$st")/$(field install.stage <<<"$st")" = ok/final ] && [ -z "$(field install.update <<<"$st")" ] \
        || fail "install after the reboot: $(field install <<<"$st")"
    [ "$(field install.id <<<"$st")" = "$(b instance_id)" ] || fail "instance id $(field install.id <<<"$st"), before $(b instance_id)"
    [ "$(field install.artifact <<<"$st")" = "$(b artifact)" ] || fail "installed artifact changed: $(field install.artifact <<<"$st")"
    [ "$(field install.artifact.commit <<<"$st")" = "$COMMIT" ] || fail "installed commit $(field install.artifact.commit <<<"$st"), expected $COMMIT"
    [ "$(field service.boot_enablement <<<"$st")" = enabled ] && [ "$(field service.state <<<"$st")" = running ] \
        || fail "status service: $(field service <<<"$st")"
    [ "$(field config.status <<<"$st")" = ok ] && [ "$(field config.restart_required <<<"$st")" = False ] \
        || fail "status config: $(field config <<<"$st")"
    [ "$(rsha "$INSTANCE")" = "$(b instance_sha)" ] || fail "$INSTANCE changed across the reboot"
    [ "$(sudo -n cat "$MARKER")" = "$(b marker)" ] || fail "data marker $MARKER changed across the reboot"
    [ "$(rsha "$UNIT_FILE")" = "$(b unit_sha)" ] && [ "$(rsha "$NODE_ENV")" = "$(b node_env_sha)" ] || fail "unit or settings file changed across the reboot"
    [ "$(field chain.dag.sink <<<"$st")" = "$(b sink)" ] && [ "$(field chain.dag.virtual_daa_score <<<"$st")" = "$(b daa)" ] \
        || fail "chain data: sink $(field chain.dag.sink <<<"$st") DAA $(field chain.dag.virtual_daa_score <<<"$st"), before the reboot sink $(b sink) DAA $(b daa)"
    [ "$(systemctl is-active qaspa-fit-miner.service || true)" != active ] || fail "fixture miner is running after the reboot"
    pass "helper status: instance $(b instance_id), artifact ${COMMIT:0:12}, install final with no update, settings ok (restart_required false), identity matches; instance record, data marker, unit and node.env byte-identical; chain sink $(b sink) at DAA $(b daa) kept (no miner on this boot)"

    # The durable operations store.
    sudo -n cp "$OPS" "$EVIDENCE/operations-after-boot.json"
    fin=$(b fin); inf=$(b inf)
    snap=$EVIDENCE/operations-at-reboot.json; [ "$STAGE" != power ] || snap=$EVIDENCE/operations-before.json
    store_check "$snap" "$EVIDENCE/operations-after-boot.json" "$inf" "$fin" "$inf"
    op_view "$fin"; echo "$OP_OUT" > "$EVIDENCE/op-finished-after.json"
    [ "$OP_CODE" = 0 ] && [ "$(field operation <<<"$OP_OUT")" = "$(b fin_op)" ] \
        || fail "finished operation $fin after the reboot: exit $OP_CODE $(field operation <<<"$OP_OUT"), before $(b fin_op)"
    pass "finished operation $fin: record identical to before the reboot (final/succeeded, exit 0)"
    op_view "$inf"; echo "$OP_OUT" > "$EVIDENCE/op-inflight-after.json"
    o=$(field operation <<<"$OP_OUT"); was=$(b inf_op); inf_code=$OP_CODE
    for k in id action params requested_at boot_id; do
        [ "$(field "$k" <<<"$o")" = "$(field "$k" <<<"$was")" ] || fail "in-flight operation $inf: $k changed: $(field "$k" <<<"$was") -> $(field "$k" <<<"$o")"
    done
    [ "$(field boot_id <<<"$o")" = "$(b boot_id)" ] || fail "in-flight operation $inf is not bound to the previous boot"
    submitted_msg="the submitted worker ended or never started before taking the operation; re-observe the unit state"
    running_msg="the operation worker ended before recording a final result; re-observe the unit state"
    case "$STAGE" in
    submitted) wants=("$submitted_msg") ;;
    running) wants=("$running_msg") ;;
    power) wants=("$running_msg") ;;
    esac
    msg=$(field message <<<"$o")
    if [ "$inf_code" = 5 ] && [ "$(field state <<<"$o")" = uncertain ] && [ -z "$(field outcome <<<"$o")" ] \
        && grep -qxF -- "$msg" < <(printf '%s\n' "${wants[@]}"); then
        pass "in-flight operation $inf ($STAGE): uncertain (exit 5) with the previous boot ID, message \"$msg\""
    else
        fail "in-flight operation $inf after the reboot: exit $inf_code, state $(field state <<<"$o"), message \"$msg\"; expected uncertain (exit 5) with one of: ${wants[*]}"
    fi
    echo "inflight_result=$(field state <<<"$o")" >> "$EVIDENCE/after.env"
    inv=$(prop InvocationID)
    set +e; out=$(sudo -n "$H" act restart --op-id "$inf" --detach); code=$?; set -e
    echo "$out" > "$EVIDENCE/op-inflight-repeat.json"
    [ "$code" = "$inf_code" ] && [ "$(field result <<<"$out")" = existing ] && [ "$(prop InvocationID)" = "$inv" ] \
        || fail "repeating $inf after the reboot: exit $code (expected $inf_code) $out (invocation $inv -> $(prop InvocationID))"
    [ "$(systemctl show "qaspa-operator-op-$inf.service" -p ActiveState --value)" != active ] || fail "worker of $inf is active after the reboot"
    pass "repeating $inf returns existing (exit $code) and runs nothing; its worker unit is gone"

    # No stale reservation or lock: a new synchronous and a new detached operation both run.
    new=$(new_id)
    set +e; sudo -n "$H" act restart --op-id "$new" > "$EVIDENCE/op-new-sync.json"; code=$?; set -e
    r=$(field operation <<<"$(cat "$EVIDENCE/op-new-sync.json")")
    [ "$code" = 0 ] && [ "$(field state <<<"$r")/$(field outcome <<<"$r")" = final/succeeded ] && [ "$(prop InvocationID)" != "$inv" ] \
        || fail "a new act restart after the reboot: exit $code $(cat "$EVIDENCE/op-new-sync.json")"
    inv2=$(prop InvocationID)
    det=$(new_id)
    set +e; sudo -n "$H" act restart --op-id "$det" --detach > "$EVIDENCE/op-new-detach-submit.json"; code=$?; set -e
    [ "$code" = 0 ] || fail "a new detached act after the reboot: exit $code $(cat "$EVIDENCE/op-new-detach-submit.json")"
    deadline=$((SECONDS + 240))
    while [ $SECONDS -lt $deadline ]; do
        op_view "$det"; [ "$(field operation.state <<<"$OP_OUT")" = pending ] || break; sleep 1
    done
    echo "$OP_OUT" > "$EVIDENCE/op-new-detach.json"
    [ "$OP_CODE" = 0 ] && [ "$(field operation.state <<<"$OP_OUT")/$(field operation.outcome <<<"$OP_OUT")" = final/succeeded ] \
        && [ "$(prop InvocationID)" != "$inv2" ] || fail "detached operation $det after the reboot did not succeed within 240 s: exit $OP_CODE $OP_OUT"
    wait_ready final 120
    sha=$(exe_sha); [ "$sha" = "$KASPAD_SHA" ] || fail "kaspad sha256 $sha after the new restarts, sealed $KASPAD_SHA"
    latest=$("$H" status | field operation.id)
    [ "$latest" = "$det" ] || fail "status reports latest operation $latest, expected $det"
    sudo -n cp "$OPS" "$EVIDENCE/operations-final.json"
    pass "no stale lock or reservation: new restart $new and detached restart $det both final/succeeded (new invocations, sealed kaspad); status shows $det as latest; $inf stays $(field state <<<"$o")"
    ;;

cfg-cut | cfg-cut-after)
    # Power cut during a settings write: `config set outpeers=N --restart` paused right after the new node.env was
    # written (stage settings-saved), before the restart and before the operation's final record.
    COMMIT=${1:?commit}; KASPAD_SHA=${2:?kaspad sha256}
    setting() { python3 -I -c 'import json,sys
v=json.load(sys.stdin); r=[f for f in v["fields"] if f["key"]==sys.argv[1]]
print("" if len(r)!=1 or r[0][sys.argv[2]] is None else r[0][sys.argv[2]])' "$1" "$2"; }
    cmdline_outpeers() { sudo -n cat "/proc/$(prop MainPID)/cmdline" | tr '\0' '\n' | sed -n 's/^--outpeers=//p' | tr '\n' ' ' | sed 's/ $//'; }
    if [ "$MODE" = cfg-cut ]; then
        wait_ready before-cut 120
        st=$(cat "$EVIDENCE/status-before-cut.json")
        [ "$(exe_sha)" = "$KASPAD_SHA" ] || fail "precondition: the node does not run the sealed kaspad"
        view=$("$H" config show); echo "$view" > "$EVIDENCE/config-before-cut.json"
        rev0=$(field revision <<<"$view"); v0=$(setting outpeers saved <<<"$view")
        [ "$(field status <<<"$view")" = ok ] && [ "$(field restart_required <<<"$view")" = False ] && [ "$rev0" = "$(rsha "$NODE_ENV")" ] \
            || fail "precondition: config view $view"
        v=9; [ "$v0" != 9 ] || v=10
        lazy_writeback
        { record_state "$st"; echo "rev0=$rev0"; echo "v0=$v0"; } > "$STATE"
        sudo -n cp "$OPS" "$EVIDENCE/operations-before-cut.json"
        sync
        canary_write settings "$NODE_ENV"
        x=$(new_id)
        start_paused settings settings-saved 120 "$H" config set "outpeers=$v" --base-revision "$rev0" --restart --op-id "$x"
        view=$("$H" config show)
        rev1=$(field revision <<<"$view")
        [ "$rev1" = "$(rsha "$NODE_ENV")" ] && [ "$rev1" != "$rev0" ] && [ "$(field previous_revision <<<"$view")" = "$rev0" ] \
            && [ "$(setting outpeers saved <<<"$view")" = "$v" ] && [ "$(field restart_required <<<"$view")" = True ] \
            || fail "config set paused at settings-saved: view $view"
        [ "$(cmdline_outpeers)" = "$v0" ] || fail "config set paused at settings-saved: the node already runs --outpeers=$(cmdline_outpeers)"
        echo "QASPA-POWER-CUT op=$x stage=settings-saved outpeers=$v outpeers_before=$v0 rev0=$rev0 rev1=$rev1 restart_required=True running_outpeers=$(cmdline_outpeers)"
        sleep 120
        fail "the power was not cut within 120 s"
    fi
    same_guest
    fs_recovery
    canary_check settings
    x=$(cutv op); v=$(cutv outpeers); rev0=$(cutv rev0); rev1=$(cutv rev1)
    wait_ready after-boot 300
    [ "$(prop UnitFileState)" = enabled ] && [ "$(prop ActiveState)/$(prop SubState)" = active/running ] \
        && [ "$(prop InvocationID)" != "$(b invocation)" ] && [ "$(prop NRestarts)" = 0 ] && [ "$(exe_sha)" = "$KASPAD_SHA" ] \
        && [ "$(exe_path)" = "$NODE_BINS/$COMMIT/kaspad" ] \
        || fail "$UNIT after the cut: $(prop ActiveState)/$(prop SubState), restarts $(prop NRestarts), exe $(exe_path) $(exe_sha)"
    # The settings write was complete (fsynced) when the power went: node.env is the new revision, node.env.prev the
    # old one, and the boot applied the saved value.
    view=$("$H" config show); echo "$view" > "$EVIDENCE/config-after-cut.json"
    [ "$(rsha "$NODE_ENV")" = "$rev1" ] && [ "$(field revision <<<"$view")" = "$rev1" ] && [ "$(field previous_revision <<<"$view")" = "$rev0" ] \
        && [ "$(field status <<<"$view")" = ok ] || fail "settings after the cut: node.env $(rsha "$NODE_ENV"), view $view; expected revision $rev1 (previous $rev0)"
    [ "$(setting outpeers saved <<<"$view")" = "$v" ] && [ "$(setting outpeers effective <<<"$view")" = "$v" ] \
        && [ "$(field restart_required <<<"$view")" = False ] && [ "$(cmdline_outpeers)" = "$v" ] \
        || fail "settings after the cut: saved $(setting outpeers saved <<<"$view"), effective $(setting outpeers effective <<<"$view"), restart_required $(field restart_required <<<"$view"), /proc cmdline --outpeers=$(cmdline_outpeers); expected $v everywhere"
    st=$(cat "$EVIDENCE/status-after-boot.json")
    [ "$(field config.status <<<"$st")" = ok ] && [ "$(field config.restart_required <<<"$st")" = False ] \
        && [ "$(field install.status <<<"$st")/$(field install.stage <<<"$st")" = ok/final ] && [ "$(rsha "$INSTANCE")" = "$(b instance_sha)" ] \
        && [ "$(rsha "$UNIT_FILE")" = "$(b unit_sha)" ] || fail "after the cut: status config $(field config <<<"$st"), install $(field install <<<"$st"), record or unit changed"
    pass "after the cut node.env is the saved revision ${rev1:0:12} (node.env.prev = the previous ${rev0:0:12}), config show ok; the boot applied it: saved = effective = /proc cmdline --outpeers=$v, restart_required false; record and unit byte-identical; sealed kaspad from the boot (0 restarts)"
    sudo -n cp "$OPS" "$EVIDENCE/operations-after-boot.json"
    store_check "$EVIDENCE/operations-before-cut.json" "$EVIDENCE/operations-after-boot.json" "$x" "$x"
    op_view "$x"; echo "$OP_OUT" > "$EVIDENCE/config-at-cut.json"
    want="the operation worker ended before recording a final result; re-observe the unit state"
    [ "$OP_CODE" = 5 ] && [ "$(field operation.state <<<"$OP_OUT")" = uncertain ] && [ "$(field operation.message <<<"$OP_OUT")" = "$want" ] \
        && [ "$(field operation.boot_id <<<"$OP_OUT")" = "$(b boot_id)" ] || fail "config set $x after the cut: exit $OP_CODE $OP_OUT"
    inv=$(prop InvocationID)
    run sudo -n "$H" config set "outpeers=$v" --base-revision "$rev0" --restart --op-id "$x"
    [ "$code" = 5 ] && [ "$(field result <<<"$out")" = existing ] && [ "$(prop InvocationID)" = "$inv" ] && [ "$(rsha "$NODE_ENV")" = "$rev1" ] \
        || fail "repeating config set $x after the cut: exit $code $out"
    pass "the config set cut at settings-saved is uncertain (exit 5) bound to the previous boot; repeating its ID returns existing and changes nothing"
    # Not blocked: a new change based on the current revision applies (back to the value before the cut).
    v0=$(b v0)
    run sudo -n "$H" config set "outpeers=$v0" --base-revision "$rev1" --restart --op-id "$(new_id)"
    echo "$out" > "$EVIDENCE/config-after-cut-restore.json"
    [ "$code" = 0 ] && [ "$(field operation.outcome <<<"$out")" = succeeded ] && [ "$(prop InvocationID)" != "$inv" ] \
        || fail "a new config set after the cut: exit $code $out"
    wait_ready after-restore 120
    view=$("$H" config show)
    [ "$(setting outpeers effective <<<"$view")" = "$v0" ] && [ "$(field restart_required <<<"$view")" = False ] && [ "$(cmdline_outpeers)" = "$v0" ] \
        || fail "after the new config set: view $view, /proc cmdline --outpeers=$(cmdline_outpeers)"
    pass "a new config set on revision ${rev1:0:12} is not blocked: outpeers back to $v0 with a restart (effective = /proc cmdline), restart_required false"
    ;;

bridge-before)
    COMMIT=${1:?commit}; KASPAD_SHA=${2:?kaspad sha256}
    wait_ready before 120
    if [ "$(field bridge.ownership <<<"$(cat "$EVIDENCE/status-before.json")")" != not_set_up ] || sudo -n test -e "$BUNIT_FILE"; then
        fail "precondition: the Bridge is already set up"
    fi
    [ "$(exe_sha)" = "$KASPAD_SHA" ] || fail "precondition: the node does not run the sealed kaspad"
    # The Bridge opens Stratum only while the node reports synced (sink time within ~10 min): refresh the sink with the
    # fixture miner, stopped again before the reboot.
    sudo -n systemctl start qaspa-fit-miner.service
    run sudo -n "$H" bridge setup --op-id "$(new_id)"
    echo "$out" > "$EVIDENCE/bridge-setup.json"
    [ "$code" = 0 ] && [ "$(field operation.state <<<"$out")/$(field operation.outcome <<<"$out")" = final/succeeded ] \
        || fail "bridge setup: exit $code $out"
    [ "$(systemctl is-enabled "$BUNIT")" = enabled ] && [ "$(bprop ActiveState)" != active ] \
        || fail "after bridge setup: $BUNIT $(systemctl is-enabled "$BUNIT" || true) $(bprop ActiveState) (setup enables it at boot and never starts it)"
    start=$(new_id)
    run sudo -n "$H" act start --service bridge --op-id "$start"
    echo "$out" > "$EVIDENCE/bridge-start.json"
    [ "$code" = 0 ] && [ "$(field operation.outcome <<<"$out")" = succeeded ] || fail "act start --service bridge: exit $code $out"
    wait_bridge bridge-started 180
    # Baseline once the Bridge is ready: progress made during setup does not count (review 4907728785).
    daa0=$("$H" status | field chain.dag.virtual_daa_score)
    # The sample that reached the target is kept from inside the window (review 4911462510): a later reading cannot
    # count as progress within 120 s, including one from a status call that started in time and returned late
    # (review 4912847911).
    deadline=$((SECONDS + 120)); daa1=""; cur=""
    while [ $SECONDS -lt $deadline ]; do
        cur=$("$H" status | field chain.dag.virtual_daa_score || true)
        [ $SECONDS -lt $deadline ] || break
        if [ "${cur:-0}" -ge $((daa0 + 3)) ] 2>/dev/null; then daa1=$cur; break; fi
        sleep 1
    done
    sudo -n systemctl stop qaspa-fit-miner.service
    # The round needs chain progress made while the Bridge ran (review 6323590102), as miner_daa requires.
    [ -n "$daa1" ] || fail "the DAA score did not reach $((daa0 + 3)) within 120 s with the Bridge running (last ${cur:-unavailable})"
    # Settle: the DAA score stays put for 3 s with the miner stopped; an unsettled chain is no baseline.
    deadline=$((SECONDS + 30)); last=""; same=0
    while [ $SECONDS -lt $deadline ] && [ $same -lt 3 ]; do
        cur=$("$H" status | field chain.dag.virtual_daa_score); [ "$cur" = "$last" ] && same=$((same + 1)) || same=0; last=$cur; sleep 1
    done
    [ $same -ge 3 ] || fail "the DAA score did not settle within 30 s after the miner stopped (last $last)"
    wait_ready before-reboot 60
    wait_bridge before-reboot 60
    st=$(cat "$EVIDENCE/status-before-reboot.json")
    node_bin=$(field install.artifact.node_bin <<<"$st")
    listed=$(bridge_listed "$node_bin")
    bsha=$(bridge_exe_sha)
    [ -n "$listed" ] && [ "$bsha" = "$listed" ] || fail "the running Bridge sha256 $bsha is not node-bin's sealed stratum-bridge $listed"
    [ "$(field bridge.ownership <<<"$st")" = owned ] && [ "$(field bridge.binary.matches_installed <<<"$st")" = True ] \
        && [ "$(field bridge.stratum.listen <<<"$st")" = 127.0.0.1:5555 ] || fail "status bridge: $(field bridge <<<"$st" | cut -c1-600)"
    listen=$(stratum_ss); [ "$listen" = "127.0.0.1:5555 " ] || fail "Stratum socket: '$listen'"
    view=$("$H" config show --service bridge)
    {
        record_state "$st"
        echo "b_invocation=$(bprop InvocationID)"; echo "b_exe_sha=$bsha"; echo "b_unit_sha=$(rsha "$BUNIT_FILE")"
        echo "b_yaml_sha=$(rsha "$BYAML")"; echo "b_revision=$(field revision <<<"$view")"; echo "b_start=$start"
    } > "$STATE"
    pass "Bridge set up (bridge setup: enabled at boot, not started) and started (act start --service bridge $start: succeeded); running node-bin's sealed stratum-bridge (sha256 $bsha), /api/stats ok, Stratum listening on $listen; status ownership owned, matches_installed true; fixture miner stopped at DAA $(b daa)"
    ;;

bridge-after)
    COMMIT=${1:?commit}; KASPAD_SHA=${2:?kaspad sha256}
    same_guest
    wait_ready after-boot 300
    [ "$(prop UnitFileState)" = enabled ] && [ "$(prop ActiveState)/$(prop SubState)" = active/running ] \
        && [ "$(prop InvocationID)" != "$(b invocation)" ] && [ "$(exe_sha)" = "$KASPAD_SHA" ] \
        || fail "$UNIT after the reboot: $(prop UnitFileState) $(prop ActiveState)/$(prop SubState), exe $(exe_sha)"
    [ "$(systemctl is-enabled "$BUNIT")" = enabled ] || fail "$BUNIT is $(systemctl is-enabled "$BUNIT" || true) after the reboot, setup enabled it at boot"
    wait_bridge after-boot 180
    st=$(cat "$EVIDENCE/status-after-boot.json")
    [ "$(bprop InvocationID)" != "$(b b_invocation)" ] || fail "$BUNIT invocation unchanged across the reboot"
    bsha=$(bridge_exe_sha)
    [ "$bsha" = "$(b b_exe_sha)" ] && [ "$bsha" = "$(bridge_listed "$(field install.artifact.node_bin <<<"$st")")" ] \
        || fail "running Bridge sha256 $bsha, before the reboot $(b b_exe_sha)"
    [ "$(rsha "$BUNIT_FILE")" = "$(b b_unit_sha)" ] && [ "$(rsha "$BYAML")" = "$(b b_yaml_sha)" ] \
        || fail "Bridge unit or bridge.yaml changed across the reboot"
    view=$("$H" config show --service bridge); echo "$view" > "$EVIDENCE/bridge-config-after.json"
    [ "$(field revision <<<"$view")" = "$(b b_revision)" ] && [ "$(field revision <<<"$view")" = "$(rsha "$BYAML")" ] \
        && [ "$(field status <<<"$view")" = ok ] && [ "$(field restart_required <<<"$view")" = False ] \
        || fail "Bridge config view after the reboot: $view"
    [ "$(field bridge.ownership <<<"$st")" = owned ] && [ "$(field bridge.binary.matches_installed <<<"$st")" = True ] \
        && [ "$(field bridge.stratum.listen <<<"$st")" = 127.0.0.1:5555 ] && [ "$(field bridge.service.boot_enablement <<<"$st")" = enabled ] \
        || fail "status bridge after the reboot: $(field bridge <<<"$st" | cut -c1-600)"
    listen=$(stratum_ss); [ "$listen" = "127.0.0.1:5555 " ] || fail "Stratum socket after the reboot: '$listen'"
    # Started by the boot, not by an operation: the latest operation is still the start from before the reboot.
    [ "$(field operation.id <<<"$st")" = "$(b b_start)" ] || fail "latest operation $(field operation.id <<<"$st"), expected $(b b_start): something other than the boot started the Bridge"
    [ "$(field chain.dag.sink <<<"$st")" = "$(b sink)" ] && [ "$(field chain.dag.virtual_daa_score <<<"$st")" = "$(b daa)" ] \
        || fail "chain data: sink $(field chain.dag.sink <<<"$st") DAA $(field chain.dag.virtual_daa_score <<<"$st"), before $(b sink) DAA $(b daa)"
    sudo -n journalctl -b 0 -u "$BUNIT" --no-pager -n 200 > "$EVIDENCE/journal-bridge-this-boot.txt" 2>&1 || true
    pass "after the reboot $BUNIT is enabled and active/running from the boot (invocation $(b b_invocation) -> $(bprop InvocationID), $(bprop NRestarts) automatic restarts while the node came up; latest operation still $(b b_start)); sealed stratum-bridge sha256 $bsha; unit and bridge.yaml byte-identical, config revision $(b b_revision) ok, restart_required false; status ownership owned, matches_installed true, /api/stats ok, Stratum listening on $listen; node sealed kaspad, chain sink and DAA $(b daa) kept"
    ;;
*) fail "mode must be install, install-cut, install-after, upd-cut, upd-cut-after, upd-before, upd-after, before, inflight, after, cfg-cut, cfg-cut-after, bridge-before or bridge-after" ;;
esac

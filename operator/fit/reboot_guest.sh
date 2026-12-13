#!/usr/bin/env bash
# Guest side of the Operator fit reboot job: runs inside a disposable Ubuntu 24.04 guest VM as the guest's
# administrator (sudo -n). The controller (operator/fit/reboot_fit.sh, on the runner) copies the files in and runs
#   reboot_guest.sh install EVIDENCE TAR SEAL COMMIT   stock Cockpit, the documented first trusted step, install of A, and
#                                                      a fixture miner run that leaves the chain past genesis (then stopped)
# then, around each reboot of the same guest, one pair of modes per round:
#   upd-before|upd-after EVIDENCE STAGE A_COMMIT A_SEAL A_KASPAD B_TAR B_SEAL B_COMMIT B_KASPAD
#        STAGE `switching`: an update A -> B submitted detached, its worker frozen once the record says switching; after
#        the reboot the unfinished update is reported, a reinstall is refused, and the retry resumes it (its publication
#        failed on purpose with the test-only QASPA_OPERATOR_FAULT=publish-cockpit, which leaves the record at finalizing).
#        STAGE `finalizing`: the reboot with the record at finalizing; after it the same checks, then the retry finishes
#        the update and the record, the unit and the running executable all name B.
#   before|after EVIDENCE COMMIT KASPAD_SHA STAGE   a finished operation, the recorded state, and one operation in flight
#        at the reboot: `submitted` (a durable reservation, not yet taken by its worker) or `running` (taken: the worker
#        holds the host lock mid-restart), both frozen; `power`: `before` stops after the finished operation and
#        `inflight EVIDENCE` submits a detached restart and prints QASPA-POWER-CUT <result> at once, on which the
#        controller kills QEMU (power loss). After the reboot: units, sealed binary, status, the operations store and a
#        new operation that is not blocked.
#   bridge-before|bridge-after EVIDENCE COMMIT KASPAD_SHA   the Bridge set up with `bridge setup` and started with
#        `act start --service bridge`, Stratum listening; after the reboot it is enabled and running again (README §6:
#        setup enables it at boot), with the same settings, status and listener.
# KASPAD_SHA / A_KASPAD / B_KASPAD are sha256 of built-cli/kaspad from each sealed artifact's artifact-inputs.sha256 (the
# controller checks those lists against the seals). EVIDENCE is on the guest's disk, so the state recorded before the
# reboot is read back after it (after a power loss the controller restores it). Every wait is bounded; a failure stops
# the script with a FAIL line in $EVIDENCE/reboot-checks.log.
# shellcheck disable=SC2024  # redirects write the admin's own evidence files, not root's
set -euo pipefail
MODE=${1:?usage: reboot_guest.sh install|upd-before|upd-after|before|inflight|after|bridge-before|bridge-after EVIDENCE ...}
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
    set +e
    sudo -n "$dest/built-cli/qaspa-operator" install --from "$dest" --expect-seal "$SEAL" --expect-commit "$COMMIT" \
        > "$EVIDENCE/install-result.json"
    code=$?
    set -e
    r=$(field operation <<<"$(cat "$EVIDENCE/install-result.json")")
    [ "$code" = 0 ] && [ "$(field action <<<"$r")/$(field state <<<"$r")/$(field outcome <<<"$r")" = install/final/succeeded ] \
        || fail "install: exit $code $(cat "$EVIDENCE/install-result.json")"
    pass "first trusted step for ${COMMIT:0:12} ($(tail -n 1 "$EVIDENCE/bootstrap-verify.log" | cut -c1-60)…), then install: final/succeeded"
    wait_ready installed 180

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

upd-before | upd-after)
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
        pass "$1: same-A reinstall is refused (exit 3, '$(field operation.message <<<"$out" | cut -c1-90)…'); unit, record and invocation unchanged"
    }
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
            x=$(new_id); worker=qaspa-operator-op-$x.service
            run sudo -n "$H" update --artifact "$B_TAR" --expect-seal "$B_SEAL" --expect-commit "$B_COMMIT" --op-id "$x" --detach
            echo "$out" > "$EVIDENCE/update-submit.json"
            [ "$code" = 0 ] || fail "detached update A -> B: exit $code $out"
            deadline=$((SECONDS + 300)); frozen=""; polls=0
            while [ $SECONDS -lt $deadline ]; do
                if [ "$(rec | field update.stage)" = switching ]; then
                    pid=$(systemctl show "$worker" -p MainPID --value)
                    sudo -n systemctl kill --signal=SIGSTOP "$worker" || fail "could not freeze $worker at stage switching"
                    frozen=$pid; break
                fi
                polls=$((polls + 1))
                if [ $((polls % 20)) = 0 ]; then
                    op_view "$x"; [ "$(field operation.state <<<"$OP_OUT")" != final ] || fail "update $x final before switching was observed: $OP_OUT"
                fi
                sleep 0.05
            done
            [ -n "$frozen" ] || fail "instance.json never showed update.stage=switching within 300 s"
            op_view "$x"; echo "$OP_OUT" > "$EVIDENCE/update-at-reboot.json"
            [ "$OP_CODE" = 0 ] && [ "$(field operation.state <<<"$OP_OUT")" = pending ] \
                || fail "update $x was not in flight when frozen at switching (the interruption was not exercised): exit $OP_CODE $OP_OUT"
            { echo "x=$x"; echo "x_worker=$worker"; echo "x_op=$(field operation <<<"$OP_OUT")"; echo "unit_exec_at_reboot=$(unit_kaspad)"; } >> "$STATE"
            sudo -n cp "$INSTANCE" "$EVIDENCE/instance-at-reboot.json"
            sudo -n cp "$OPS" "$EVIDENCE/operations-at-reboot.json"
            pass "update $x A ${A_COMMIT:0:7} -> B ${B_COMMIT:0:7} in flight: record at update.stage=switching, worker $worker frozen (pid $frozen), operation pending; installed unit then starts $(unit_kaspad), running $(exe_path)"
        else
            sudo -n cp "$OPS" "$EVIDENCE/operations-at-reboot.json"
            pass "record at update.stage=finalizing (A recorded, B running verified): $(grep -E '^(boot_id|invocation|exe_path|daa|sink)=' "$STATE" | tr '\n' ' ')"
        fi
        exit 0
    fi

    # upd-after
    same_guest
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
        # The retry with a new ID resumes from the recorded stage and the actual unit. Its publication fails on purpose
        # (test-only fault), which leaves the record at finalizing for the next round.
        y=$(new_id)
        run sudo -n env QASPA_OPERATOR_FAULT=publish-cockpit "$H" update --artifact "$B_TAR" --expect-seal "$B_SEAL" --expect-commit "$B_COMMIT" --op-id "$y"
        echo "$out" > "$EVIDENCE/update-retry.json"
        [ "$code" = 1 ] && [ "$(field operation.state <<<"$out")/$(field operation.outcome <<<"$out")" = final/failed ] \
            && [[ "$(field operation.message <<<"$out")" == *"runs verified"*"injected fault at publish-cockpit"* ]] \
            || fail "retry $y from switching (publication fault injected): exit $code $out"
        wait_ready after-retry 120
        [ "$(which_runs after-retry)" = B ] || fail "after the retry B's sealed kaspad does not run"
        unfinished after-retry finalizing
        [ "$(readlink -f "$H")" = "$A_BIN/qaspa-operator" ] || fail "the helper link moved despite the publication fault: $(readlink -f "$H")"
        echo "y=$y" > "$UPD"
        pass "retry $y resumed the update from switching: B verified and running ($(exe_path), sealed sha256), publication failed on purpose (QASPA_OPERATOR_FAULT=publish-cockpit, test-only): final/failed, record on A at stage finalizing, helper link still A"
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

    # An operation in flight at the reboot: submit a detached restart, then freeze its worker unit (SIGSTOP; the reboot's
    # SIGTERM+SIGCONT ends it) as soon as it has a process (`submitted`), or once it has taken the reservation and
    # recorded it as running under the host lock (`running`). The record is then pending, as at a reboot during an
    # operation.
    inf=$(new_id); worker=qaspa-operator-op-$inf.service
    sudo -n "$H" act restart --op-id "$inf" --detach > "$EVIDENCE/op-inflight-submit.json" 2>&1 &
    submitter=$!
    deadline=$((SECONDS + 30)); frozen=""
    while [ $SECONDS -lt $deadline ]; do
        pid=$(systemctl show "$worker" -p MainPID --value 2>/dev/null || echo 0)
        if [ "$STAGE" = running ] && [ -n "$pid" ] && [ "$pid" != 0 ]; then
            op_view "$inf"
            case "$(field operation.state <<<"$OP_OUT")/$(field operation.submitted <<<"$OP_OUT")" in
            pending/False) ;;
            pending/*|/*) sleep 0.01; continue ;;
            *) fail "operation $inf finished before its worker could be frozen while running: $OP_OUT" ;;
            esac
        fi
        if [ -n "$pid" ] && [ "$pid" != 0 ] && sudo -n systemctl kill --signal=SIGSTOP "$worker" 2>/dev/null; then
            frozen=$pid; break
        fi
        sleep 0.02
    done
    wait "$submitter" || fail "detached submit of $inf: $(cat "$EVIDENCE/op-inflight-submit.json")"
    [ -n "$frozen" ] || fail "worker $worker of the in-flight operation never had a process within 30 s"
    op_view "$inf"; echo "$OP_OUT" > "$EVIDENCE/op-inflight-before.json"
    inf_op=$(field operation <<<"$OP_OUT")
    want_submitted=True; [ "$STAGE" = submitted ] || want_submitted=False
    [ "$OP_CODE" = 0 ] && [ "$(field state <<<"$inf_op")" = pending ] && [ "$(field submitted <<<"$inf_op")" = "$want_submitted" ] \
        || fail "operation $inf was not in flight at stage $STAGE before the reboot (it finished before its worker was frozen): exit $OP_CODE $OP_OUT"
    # While it is in flight, a new mutation is refused as a conflict.
    set +e; sudo -n "$H" act restart --op-id "$(new_id)" > "$EVIDENCE/act-during-inflight.json"; code=$?; set -e
    [ "$code" = 4 ] || fail "a new act while $inf is in flight: exit $code, expected 4 (conflict): $(cat "$EVIDENCE/act-during-inflight.json")"
    { echo "inf=$inf"; echo "inf_worker=$worker"; echo "inf_op=$inf_op"; echo "inf_submitted=$(field submitted <<<"$inf_op")"; } >> "$STATE"
    sudo -n cp "$OPS" "$EVIDENCE/operations-at-reboot.json"
    pass "in-flight operation $inf: pending (submitted=$(field submitted <<<"$inf_op")), worker $worker frozen (pid $frozen); a new act is refused with exit 4 meanwhile"
    ;;

inflight)
    # Power loss with an operation in flight: a detached restart, not frozen. The marker line goes out the moment the
    # submission returns (the reservation is durable then); the controller kills QEMU on it. Nothing after it matters.
    inf=$(new_id)
    out=$(sudo -n "$H" act restart --op-id "$inf" --detach 2>&1) || fail "detached submit of $inf: $out"
    echo "QASPA-POWER-CUT $(tr -d '\n' <<<"$out")"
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
    power) wants=("$submitted_msg" "$running_msg") ;;
    esac
    msg=$(field message <<<"$o")
    if [ "$inf_code" = 5 ] && [ "$(field state <<<"$o")" = uncertain ] && [ -z "$(field outcome <<<"$o")" ] \
        && grep -qxF -- "$msg" < <(printf '%s\n' "${wants[@]}"); then
        pass "in-flight operation $inf ($STAGE): uncertain (exit 5) with the previous boot ID, message \"$msg\""
    elif [ "$STAGE" = power ] && [ "$inf_code" = 0 ] && [ "$(field state <<<"$o")/$(field outcome <<<"$o")" = final/succeeded ]; then
        pass "in-flight operation $inf (power): it had finished before the power cut, and its final/succeeded record survived (exit 0)"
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

bridge-before)
    COMMIT=${1:?commit}; KASPAD_SHA=${2:?kaspad sha256}
    wait_ready before 120
    if [ "$(field bridge.ownership <<<"$(cat "$EVIDENCE/status-before.json")")" != not_set_up ] || sudo -n test -e "$BUNIT_FILE"; then
        fail "precondition: the Bridge is already set up"
    fi
    [ "$(exe_sha)" = "$KASPAD_SHA" ] || fail "precondition: the node does not run the sealed kaspad"
    # The Bridge opens Stratum only while the node reports synced (sink time within ~10 min): refresh the sink with the
    # fixture miner, stopped again before the reboot.
    daa0=$("$H" status | field chain.dag.virtual_daa_score)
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
    deadline=$((SECONDS + 120))
    while [ "$("$H" status | field chain.dag.virtual_daa_score)" -lt $((daa0 + 3)) ] && [ $SECONDS -lt $deadline ]; do sleep 1; done
    sudo -n systemctl stop qaspa-fit-miner.service
    # Settle: the DAA score stays put for 3 s with the miner stopped.
    deadline=$((SECONDS + 30)); last=""; same=0
    while [ $SECONDS -lt $deadline ] && [ $same -lt 3 ]; do
        cur=$("$H" status | field chain.dag.virtual_daa_score); [ "$cur" = "$last" ] && same=$((same + 1)) || same=0; last=$cur; sleep 1
    done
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
*) fail "mode must be install, upd-before, upd-after, before, inflight, after, bridge-before or bridge-after" ;;
esac

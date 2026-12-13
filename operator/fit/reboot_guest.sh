#!/usr/bin/env bash
# Guest side of the Operator fit reboot job: runs inside a disposable Ubuntu 24.04 guest VM as the guest's
# administrator (sudo -n). The controller (operator/fit/reboot_fit.sh, on the runner) copies the files in, runs
#   reboot_guest.sh install EVIDENCE TAR SEAL COMMIT   stock Cockpit, the documented first trusted step, install, and a
#                                                      fixture miner run that leaves the chain past genesis (then stopped)
#   reboot_guest.sh before  EVIDENCE COMMIT KASPAD_SHA STAGE  a finished operation, the recorded state, and one
#                                                      operation left in flight for the reboot, its worker frozen at STAGE:
#                                                      `submitted` (a durable reservation, not yet taken by its worker) or
#                                                      `running` (taken: the worker holds the host lock mid-restart)
# then reboots the guest itself, and after the guest is back runs
#   reboot_guest.sh after   EVIDENCE COMMIT KASPAD_SHA STAGE  the same guest on a new boot: units, sealed binary, helper status,
#                                                      operations store, and a new operation that is not blocked
# KASPAD_SHA is the sha256 of built-cli/kaspad from the sealed artifact's artifact-inputs.sha256 (the controller checks
# that list against the seal). EVIDENCE is on the guest's disk, so the state recorded before the reboot is read back
# after it. Every wait is bounded; a failure stops the script with a FAIL line in $EVIDENCE/reboot-checks.log.
# shellcheck disable=SC2024  # redirects write the admin's own evidence files, not root's
set -euo pipefail
MODE=${1:?usage: reboot_guest.sh install|before|after EVIDENCE ...}
EVIDENCE=${2:?evidence dir}
shift 2
mkdir -p "$EVIDENCE"
LOG=$EVIDENCE/reboot-checks.log
UNIT=qaspa-node.service
H=/usr/local/bin/qaspa-operator
INSTANCE=/var/lib/qaspa-operator/instance.json
OPS=/var/lib/qaspa-operator/operations.json
MARKER=/var/lib/qaspa/node/.qaspa-instance
UNIT_FILE=/etc/systemd/system/$UNIT
NODE_ENV=/etc/qaspa/node.env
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
rsha() { sudo -n cat "$1" | sha256sum | cut -c1-64; }
new_id() { cat /proc/sys/kernel/random/uuid; }
guest_ids() {
    echo "boot_id=$(cat /proc/sys/kernel/random/boot_id)"
    echo "machine_id=$(cat /etc/machine-id)"
    echo "product_uuid=$(sudo -n cat /sys/class/dmi/id/product_uuid)"
    echo "root_fs_uuid=$(findmnt -n -o UUID /)"
}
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
op_view() { # ID -> sets OP_OUT and OP_CODE
    set +e; OP_OUT=$("$H" op --id "$1"); OP_CODE=$?; set -e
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
    pass "first trusted step ($(tail -n 1 "$EVIDENCE/bootstrap-verify.log" | cut -c1-60)…), then install: final/succeeded"
    wait_ready installed 180

    # Fixture miner (outside the node role): move the chain past genesis so the reboot can show the chain data kept.
    (cd "$HOME/fixture" && sha256sum --strict --quiet -c SHA256SUMS) || fail "fixture miner hash mismatch"
    sudo -n install -d -m 0755 /opt/qaspa-fit/bin
    sudo -n install -m 0555 "$HOME/fixture/miner-agent" /opt/qaspa-fit/bin/miner-agent
    payout=$(python3 -I -c 'import json,sys; print(json.load(open(sys.argv[1]))["payout_address"])' "$HOME/pq_mining_h2_payout.json")
    sed -e "s|@MINER_BIN@|/opt/qaspa-fit/bin|g" -e "s|@PAYOUT@|$payout|g" "$HOME/qaspa-fit-miner.service" \
        | sudo -n tee /etc/systemd/system/qaspa-fit-miner.service > /dev/null
    sudo -n systemctl daemon-reload
    sudo -n systemctl start qaspa-fit-miner.service
    deadline=$((SECONDS + 300)); daa=0
    while [ $SECONDS -lt $deadline ]; do
        daa=$("$H" status | field chain.dag.virtual_daa_score 2>/dev/null || echo 0)
        [ "${daa:-0}" -ge 20 ] 2>/dev/null && break
        sleep 2
    done
    sudo -n systemctl stop qaspa-fit-miner.service
    [ "${daa:-0}" -ge 20 ] 2>/dev/null || fail "fixture miner: DAA score $daa did not reach 20 within 300 s"
    [ "$(systemctl is-enabled qaspa-fit-miner.service 2>/dev/null || true)" = disabled ] || fail "fixture miner must stay disabled at boot"
    pass "fixture miner moved the chain to DAA score $daa, then stopped; it is not enabled at boot"
    ;;

before)
    COMMIT=${1:?commit}; KASPAD_SHA=${2:?kaspad sha256}; STAGE=${3:?stage}
    [[ "$STAGE" == submitted || "$STAGE" == running ]] || fail "stage must be submitted or running"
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
    [ "$path" = "/opt/qaspa/node-bin/$COMMIT/kaspad" ] || fail "running kaspad is $path, not /opt/qaspa/node-bin/$COMMIT/kaspad"
    sudo -n cp "$OPS" "$EVIDENCE/operations-before.json"
    sudo -n cp "$INSTANCE" "$EVIDENCE/instance-before.json"
    {
        guest_ids
        echo "invocation=$(prop InvocationID)"; echo "pid=$(prop MainPID)"; echo "exe_sha=$sha"; echo "exe_path=$path"
        echo "instance_id=$(field install.id <<<"$st")"; echo "instance_sha=$(rsha "$INSTANCE")"
        echo "marker=$(sudo -n cat "$MARKER")"; echo "unit_sha=$(rsha "$UNIT_FILE")"; echo "node_env_sha=$(rsha "$NODE_ENV")"
        echo "artifact=$(field install.artifact <<<"$st")"
        echo "sink=$(field chain.dag.sink <<<"$st")"; echo "daa=$(field chain.dag.virtual_daa_score <<<"$st")"
        echo "blocks=$(field chain.dag.block_count <<<"$st")"
        echo "fin=$fin"; echo "fin_op=$fin_op"
    } > "$STATE"
    grep -q '^sink=.' "$STATE" && [ "$(grep '^daa=' "$STATE" | cut -d= -f2)" -ge 20 ] || fail "chain position unavailable: $(grep -E '^(sink|daa)=' "$STATE")"
    pass "recorded: $(grep -E '^(boot_id|machine_id|product_uuid|invocation|exe_sha|instance_id|daa|sink)=' "$STATE" | tr '\n' ' ')"
    pass "finished operation $fin: final/succeeded (exit 0)"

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

after)
    COMMIT=${1:?commit}; KASPAD_SHA=${2:?kaspad sha256}; STAGE=${3:?stage}
    [ -f "$STATE" ] || fail "no state recorded before the reboot ($STATE)"
    b() { grep "^$1=" "$STATE" | head -n 1 | cut -d= -f2-; }
    now_ids=$(guest_ids); echo "$now_ids" > "$EVIDENCE/guest-ids-after.txt"
    a() { grep "^$1=" <<<"$now_ids" | cut -d= -f2-; }
    [ "$(a boot_id)" != "$(b boot_id)" ] || fail "boot ID unchanged ($(a boot_id)): the guest did not reboot"
    for k in machine_id product_uuid root_fs_uuid; do
        [ "$(a $k)" = "$(b $k)" ] || fail "$k changed across the reboot: $(b $k) -> $(a $k) (not the same guest)"
    done
    pass "same guest (machine-id $(a machine_id), SMBIOS UUID $(a product_uuid), root fs $(a root_fs_uuid)), new boot ID $(b boot_id) -> $(a boot_id)"

    wait_ready after-boot 300
    st=$(cat "$EVIDENCE/status-after-boot.json")
    [ "$(prop UnitFileState)" = enabled ] && [ "$(prop ActiveState)/$(prop SubState)" = active/running ] \
        || fail "$UNIT after the reboot: $(prop UnitFileState) $(prop ActiveState)/$(prop SubState)"
    [ "$(prop InvocationID)" != "$(b invocation)" ] || fail "$UNIT invocation $(prop InvocationID) is the one from before the reboot"
    [ "$(prop NRestarts)" = 0 ] || fail "$UNIT restarted $(prop NRestarts) times on this boot"
    sha=$(exe_sha); path=$(exe_path)
    [ "$sha" = "$KASPAD_SHA" ] && [ "$sha" = "$(b exe_sha)" ] || fail "running kaspad sha256 $sha, sealed $KASPAD_SHA, before the reboot $(b exe_sha)"
    [ "$path" = "/opt/qaspa/node-bin/$COMMIT/kaspad" ] || fail "running kaspad is $path after the reboot"
    first=$(sudo -n journalctl -b -u "$UNIT" -o json --output-fields=_SYSTEMD_INVOCATION_ID -n 10000 2>/dev/null \
        | python3 -I -c 'import json,sys
ids=[]
for l in sys.stdin:
    i=json.loads(l).get("_SYSTEMD_INVOCATION_ID")
    if i and i not in ids: ids.append(i)
print(" ".join(ids))' || true)
    pass "$UNIT enabled and active/running on the new boot (invocation $(b invocation) -> $(prop InvocationID), started by the boot, 0 restarts); /proc/$(prop MainPID)/exe = $path, sha256 = sealed $sha; invocations in this boot's journal: ${first:-none}"

    # Helper status: same instance, artifact, settings and chain data.
    [ "$(field install.status <<<"$st")/$(field install.stage <<<"$st")" = ok/final ] || fail "install after the reboot: $(field install <<<"$st")"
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
    pass "helper status: instance $(b instance_id), artifact $COMMIT, install final, settings ok (restart_required false), identity matches; instance record, data marker, unit and node.env byte-identical; chain sink $(b sink) at DAA $(b daa) kept (no miner on this boot)"

    # The durable operations store.
    sudo -n cp "$OPS" "$EVIDENCE/operations-after-boot.json"
    fin=$(b fin); op_view "$fin"; echo "$OP_OUT" > "$EVIDENCE/op-finished-after.json"
    [ "$OP_CODE" = 0 ] && [ "$(field operation <<<"$OP_OUT")" = "$(b fin_op)" ] \
        || fail "finished operation $fin after the reboot: exit $OP_CODE $(field operation <<<"$OP_OUT"), before $(b fin_op)"
    pass "finished operation $fin: record identical to before the reboot (final/succeeded, exit 0)"
    inf=$(b inf); op_view "$inf"; echo "$OP_OUT" > "$EVIDENCE/op-inflight-after.json"
    o=$(field operation <<<"$OP_OUT"); was=$(b inf_op)
    [ "$OP_CODE" = 5 ] && [ "$(field state <<<"$o")" = uncertain ] && [ -z "$(field outcome <<<"$o")" ] \
        || fail "in-flight operation $inf after the reboot: exit $OP_CODE, state $(field state <<<"$o"), expected uncertain (exit 5): $OP_OUT"
    for k in id action params requested_at boot_id; do
        [ "$(field "$k" <<<"$o")" = "$(field "$k" <<<"$was")" ] || fail "in-flight operation $inf: $k changed: $(field "$k" <<<"$was") -> $(field "$k" <<<"$o")"
    done
    [ "$(field boot_id <<<"$o")" = "$(b boot_id)" ] || fail "in-flight operation $inf is not bound to the previous boot"
    if [ "$STAGE" = submitted ]; then want="the submitted worker ended or never started before taking the operation; re-observe the unit state"
    else want="the operation worker ended before recording a final result; re-observe the unit state"; fi
    [ "$(field message <<<"$o")" = "$want" ] || fail "in-flight operation $inf ($STAGE): message \"$(field message <<<"$o")\", expected \"$want\""
    pass "in-flight operation $inf (frozen $STAGE): uncertain (exit 5) with the previous boot ID, message \"$(field message <<<"$o")\""
    inv=$(prop InvocationID)
    set +e; out=$(sudo -n "$H" act restart --op-id "$inf" --detach); code=$?; set -e
    echo "$out" > "$EVIDENCE/op-inflight-repeat.json"
    [ "$code" = 5 ] && [ "$(field result <<<"$out")" = existing ] && [ "$(prop InvocationID)" = "$inv" ] \
        || fail "repeating $inf after the reboot: exit $code $out (invocation $inv -> $(prop InvocationID))"
    [ "$(systemctl show "$(b inf_worker)" -p ActiveState --value)" != active ] || fail "worker $(b inf_worker) is active after the reboot"
    pass "repeating $inf returns existing (exit 5) and runs nothing; its worker unit is gone"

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
    pass "no stale lock or reservation: new restart $new and detached restart $det both final/succeeded (new invocations, sealed kaspad); status shows $det as latest; $inf stays uncertain"
    ;;
*) fail "mode must be install, before or after" ;;
esac

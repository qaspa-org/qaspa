#!/usr/bin/env bash
# Controller side of the Operator fit reboot job (Goal §6 "Guest reboot"). Runs on the GitHub-hosted runner, which is
# the external controller: it boots a disposable Ubuntu 24.04 cloud-image guest under QEMU/KVM, drives it over SSH,
# reboots it and stays alive across that reboot. Nothing is installed on the runner beyond QEMU and the KVM udev rule.
#   reboot_fit.sh up      STATE EVIDENCE        verify the cloud image, boot the guest, wait for SSH
#   reboot_fit.sh install STATE EVIDENCE A_TAR A_SEAL A_COMMIT A_VERIFIER B_TAR B_SEAL B_COMMIT FIXTURE
#                                               Cockpit, the first trusted step for A (A's own verifier) and install of A,
#                                               with a power cut during that install (after node-bin placement and
#                                               publication, before the start and the final record), then its resume
#   reboot_fit.sh reboot  STATE EVIDENCE        eight rounds on the same guest and disk, each checked after the guest is back:
#       update-cut  power cut during an update A -> B, right after B's node-bin is placed and the unit switched to it
#                   (record at switching, before the restart); the boot does not start the unverified B, and the
#                   retry recovers A (started: the node ran before), the starting point of the next round
#       switching   `systemctl reboot` with an update A -> B parked at update.stage=switching, the node stopped by the
#                   operator; the boot does not start B, the retry recovers A and keeps it stopped, then `act start`
#                   and a new update to B leave update.stage=finalizing
#       finalizing  `systemctl reboot` with the record at update.stage=finalizing; then the retry finishes it on B
#       submitted   `systemctl reboot` with a detached restart reserved, not yet taken by its worker (parked)
#       running     `systemctl reboot` with a detached restart taken by its worker, before its systemctl call (parked)
#       power       power loss: SIGKILL of the QEMU process right after a finished restart, with a detached restart in
#                   flight (its worker parked at op-running), then QEMU started again on the same overlay disk
#       (the in-flight workers are parked by the test-only QASPA_OPERATOR_FAULT=pause:<stage>, passed on to the worker by
#       the detached submission; nothing races SIGSTOP against a worker)
#       settings-cut power cut during `config set --restart`, right after node.env is written (before the restart)
#       bridge      `systemctl reboot` with the Bridge set up (`bridge setup`) and running
#   reboot_fit.sh browser STATE EVIDENCE        Playwright on the runner through the forwarded Cockpit port, on the boot
#                                               after the last reboot: login, administrative access, status and identity,
#                                               installation, one restart through the page
#   reboot_fit.sh down    STATE EVIDENCE        collect the guest's evidence and power it off
# A power cut during a write: the guest pauses the helper at the chosen stage (test-only QASPA_OPERATOR_FAULT=pause:..)
# and prints QASPA-POWER-CUT; the controller kills QEMU with SIGKILL on that line. The guest disk is the qcow2 overlay
# with cache=writeback: QEMU's SIGKILL loses nothing the host kernel already has, so what is lost is what the guest had
# not written out (its page cache) and qcow2 metadata QEMU had not flushed. With writeback (as with none/directsync)
# QEMU flushes that metadata on every guest flush, so fsynced data survives and unsynced data may not: a disk with a
# volatile write cache that honours flushes. cache=unsafe would drop flushes and lose fsynced data too (false failures);
# cache=none only bypasses the host page cache, which the SIGKILL does not touch. The guest also turns off its periodic
# and background writeback for the cut, and a canary written the way node-bin was placed before a8748706 (no fsync of
# the payload) must lose its payload at every cut, which shows that a missing fsync in the helper would have shown.
# STATE (on the runner, outside the checkout) holds the image, the guest disk, the SSH key and the generated admin
# password; it is never uploaded. The guest's checks are operator/fit/reboot_guest.sh. Every wait is bounded and a
# failure stops with a FAIL line in $EVIDENCE/reboot-controller.log.
set -euo pipefail
MODE=${1:?usage: reboot_fit.sh up|install|reboot|browser|down STATE EVIDENCE ...}
STATE=${2:?state dir}
EVIDENCE=${3:?evidence dir}
shift 3
REPO=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
ADMIN=qaspa-fit-admin
GHOME=/home/$ADMIN
SSH_PORT=2222
WEB_PORT=19090
IMAGE_BASE=https://cloud-images.ubuntu.com/releases/noble/release
IMAGE=ubuntu-24.04-server-cloudimg-amd64.img
KEYRING=/usr/share/keyrings/ubuntu-cloudimage-keyring.gpg
mkdir -p "$STATE" "$EVIDENCE"
LOG=$EVIDENCE/reboot-controller.log
log() { echo "$*" | tee -a "$LOG"; }
pass() { log "PASS [$MODE] $*"; }
fail() {
    log "FAIL [$MODE] $*"
    if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then echo "- guest reboot ($MODE): FAIL: $*" >> "$GITHUB_STEP_SUMMARY"; fi
    exit 1
}
OPTS=(-i "$STATE/id_ed25519" -o UserKnownHostsFile="$STATE/known_hosts" -o HashKnownHosts=no -o HostKeyAlias=qaspa-reboot-guest
      -o StrictHostKeyChecking=accept-new -o BatchMode=yes -o ConnectTimeout=5 -o ServerAliveInterval=5
      -o ServerAliveCountMax=3 -o LogLevel=ERROR)
g() { ssh "${OPTS[@]}" -p "$SSH_PORT" "$ADMIN@127.0.0.1" "$@"; }
# A probe while the guest may be down: QEMU's port forward accepts TCP even then, so bound the whole exchange.
gp() { timeout 20 ssh "${OPTS[@]}" -p "$SSH_PORT" "$ADMIN@127.0.0.1" "$@"; }
put() { scp "${OPTS[@]}" -P "$SSH_PORT" -r "$@"; }
# shellcheck source=/dev/null  # written by `up` and `install`
[ ! -f "$STATE/guest.env" ] || . "$STATE/guest.env"
qemu_alive() { [ -n "${QEMU_PID:-}" ] && kill -0 "$QEMU_PID" 2>/dev/null && [ "$(cat "$STATE/qemu.pid" 2>/dev/null)" = "$QEMU_PID" ]; }
wait_ssh() { # DEADLINE_S
    local deadline=$((SECONDS + $1))
    while [ $SECONDS -lt $deadline ]; do
        qemu_alive || fail "the QEMU process ${QEMU_PID:-?} ended while waiting for the guest's SSH"
        gp true 2>/dev/null && return 0
        sleep 2
    done
    fail "the guest's SSH did not answer within $1 s (last serial lines: $(tail -n 3 "$STATE/serial.log" 2>/dev/null | tr -d '\r' | tr '\n' '|'))"
}
# Start QEMU on the guest's overlay disk (the same file on every boot); the serial console is appended across boots.
boot_qemu() { # UUID
    rm -f "$STATE/qemu.pid"
    qemu-system-x86_64 -name qaspa-reboot-guest -machine q35,accel=kvm -cpu host -smp 3 -m 6144 -uuid "$1" \
        -drive "if=virtio,file=$STATE/guest.qcow2,format=qcow2,cache=writeback" -drive "if=virtio,file=$STATE/seed.img,format=raw,readonly=on" \
        -netdev "user,id=n0,hostfwd=tcp:127.0.0.1:$SSH_PORT-:22,hostfwd=tcp:127.0.0.1:$WEB_PORT-:9090" -device virtio-net-pci,netdev=n0 \
        -display none -chardev "file,id=serial0,path=$STATE/serial.log,append=on" -serial chardev:serial0 \
        -pidfile "$STATE/qemu.pid" -daemonize
    QEMU_PID=$(cat "$STATE/qemu.pid")
}
# Cockpit over HTTPS through the forwarded port: PAM login as the guest's admin, then the Qaspa page through that session.
cockpit_probe() { # NAME EXPECTED-PAGE-SHA256
    local name=$1 want=$2 deadline=$((SECONDS + 120)) code="" jar="$STATE/cockpit-$1.jar" body="$STATE/cockpit-$1.html" got
    while [ $SECONDS -lt $deadline ]; do
        code=$(curl -sk --max-time 20 -c "$jar" -o /dev/null -w '%{http_code}' -u "$ADMIN:$ADMIN_PW" \
            "https://127.0.0.1:$WEB_PORT/cockpit/login" || true)
        [ "$code" = 200 ] && break
        sleep 3
    done
    [ "$code" = 200 ] || fail "$name: Cockpit login as $ADMIN returned HTTP ${code:-none} within 120 s"
    curl -sk --max-time 30 -b "$jar" -o "$body" "https://127.0.0.1:$WEB_PORT/cockpit/@localhost/qaspa/index.html" \
        || fail "$name: fetching the Qaspa page through the Cockpit session failed"
    got=$(sha256sum < "$body" | cut -c1-64)
    [ "$got" = "$want" ] || fail "$name: the Qaspa page served after login has sha256 $got, the expected sealed operator/cockpit/qaspa/index.html is $want"
    echo "cockpit $name: login HTTP 200, page sha256 $got" >> "$EVIDENCE/cockpit-probe.txt"
    pass "$name: Cockpit PAM login as $ADMIN (HTTP 200) and the Qaspa page through that session equals the sealed index.html ($3)"
}
host_keys() { ssh-keygen -l -F qaspa-reboot-guest -f "$STATE/known_hosts" | awk '/^[^#]/ {print $3}' | sort | tr '\n' ' '; }
# Take the guest down (KIND clean: `systemctl reboot` inside it; power: SIGKILL of the QEMU process, then QEMU started
# again on the same disk) and wait for it with a new boot ID; the same guest (SMBIOS UUID, host keys). Sets BACK.
cycle() { # NAME KIND BOOT-ID-BEFORE
    local name=$1 kind=$2 boot_before=$3 t0=$SECONDS down="" deadline boot_after="" cur old_pid
    if [ "$kind" = clean ]; then
        gp sudo -n systemctl reboot || true
    else
        old_pid=$QEMU_PID
        # The power cut was already sent (kill -9) by the caller; wait until the process is gone.
        deadline=$((SECONDS + 20))
        while kill -0 "$old_pid" 2>/dev/null && [ $SECONDS -lt $deadline ]; do sleep 0.2; done
        ! kill -0 "$old_pid" 2>/dev/null || fail "$name: QEMU $old_pid survived SIGKILL for 20 s"
        set +e; qemu-img check "$STATE/guest.qcow2" > "$EVIDENCE/qemu-img-check-$name.txt" 2>&1; rc=$?; set -e
        [ "$rc" = 0 ] || [ "$rc" = 3 ] || fail "$name: qemu-img check of the overlay after the power cut: exit $rc $(tail -n 3 "$EVIDENCE/qemu-img-check-$name.txt")"
        boot_qemu "$GUEST_UUID"
        sed -i "s/^QEMU_PID=.*/QEMU_PID=$QEMU_PID/" "$STATE/guest.env"
        log "$name: QEMU $old_pid killed with SIGKILL (power cut); qemu-img check exit $rc (0 clean, 3 leaked clusters only); QEMU $QEMU_PID started on the same overlay $STATE/guest.qcow2"
        down=0
    fi
    deadline=$((SECONDS + 300))
    while [ $SECONDS -lt $deadline ]; do
        qemu_alive || fail "$name: the QEMU process $QEMU_PID ended during the reboot"
        if cur=$(gp cat /proc/sys/kernel/random/boot_id 2>/dev/null); then
            if [ -n "$cur" ] && [ "$cur" != "$boot_before" ]; then boot_after=$cur; break; fi
        else
            [ -n "$down" ] || down=$((SECONDS - t0))
        fi
        sleep 2
    done
    [ -n "$boot_after" ] || fail "$name: the guest did not come back with a new boot ID within 300 s (SSH unreachable from ${down:-never} s)"
    BACK=$((SECONDS - t0))
    [ "$(host_keys)" = "$HOSTKEY_FP" ] || fail "$name: the guest's SSH host keys changed: $HOSTKEY_FP -> $(host_keys)"
    [ "$(g sudo -n cat /sys/class/dmi/id/product_uuid)" = "$GUEST_UUID" ] || fail "$name: the guest's SMBIOS UUID is no longer $GUEST_UUID"
    { echo "[$name] kind=$kind"; echo "[$name] boot_id_before=$boot_before"; echo "[$name] boot_id_after=$boot_after"
      echo "[$name] qemu_pid=$QEMU_PID${old_pid:+ (after the power cut; before it $old_pid)}"
      echo "[$name] ssh_unreachable_from_s=${down:-not observed}"; echo "[$name] ssh_back_with_new_boot_id_s=$BACK"; } \
        | tee -a "$EVIDENCE/reboot-controller.txt"
    if [ "$kind" = clean ]; then
        pass "$name: the same guest (QEMU pid $QEMU_PID kept, SMBIOS UUID $GUEST_UUID, host keys unchanged) is back with boot ID $boot_after after $BACK s"
    else
        pass "$name: after the power cut the same guest (same overlay disk, SMBIOS UUID $GUEST_UUID, host keys unchanged; new QEMU pid $QEMU_PID) is back with boot ID $boot_after after $BACK s"
    fi
}
summary() { [ -z "${GITHUB_STEP_SUMMARY:-}" ] || echo "- guest reboot ($1): PASS ($2)" >> "$GITHUB_STEP_SUMMARY"; }
# Cut the power where the guest says (QASPA-POWER-CUT KEY=VALUE..., printed with the helper paused there): SIGKILL of
# QEMU at once, then `cycle` checks the overlay and boots the same disk again. The marker goes back to the guest as
# GUEST-EVIDENCE/cut.env.
power_cut() { # NAME GUEST-EVIDENCE DEADLINE_S GUEST-MODE ARGS...
    local name=$1 ev=$2 dl=$3 mode=$4 out=$STATE/cut-$1.out before sub deadline mark
    shift 4
    before=$(g cat /proc/sys/kernel/random/boot_id)
    g bash "$GHOME/reboot_guest.sh" "$mode" "$ev" "$@" > "$out" 2>&1 &
    sub=$!
    deadline=$((SECONDS + dl))
    until grep -q '^QASPA-POWER-CUT ' "$out"; do
        if ! kill -0 "$sub" 2>/dev/null; then
            cp "$out" "$EVIDENCE/cut-$name.out"
            fail "$name: the guest side ended before the cut point: $(grep -m 1 '^FAIL' "$out" || tail -n 3 "$out")"
        fi
        [ $SECONDS -lt $deadline ] || fail "$name: the cut point was not reached within $dl s: $(tail -n 3 "$out")"
        sleep 0.05
    done
    kill -9 "$QEMU_PID"
    mark=$(sed -n 's/^QASPA-POWER-CUT //p' "$out" | head -n 1)
    log "$name: SIGKILL sent to QEMU $QEMU_PID with the helper paused at the cut point (boot ID before $before): $mark"
    pkill -P "$sub" 2>/dev/null || true; kill "$sub" 2>/dev/null || true; wait "$sub" 2>/dev/null || true
    cp "$out" "$EVIDENCE/cut-$name.out"
    cycle "$name" power "$before"
    tr ' ' '\n' <<<"$mark" | g "cat > '$ev/cut.env'" || fail "$name: could not hand the cut point back to the guest"
}

# shellcheck disable=SC2153  # COMMIT, KASPAD_SHA, PAGE_SHA, B_SEAL and A_* come from guest.env (written by `install`)
case "$MODE" in
up)
    [ -e /dev/kvm ] || fail "/dev/kvm is absent on this runner: no hardware virtualization for the guest (TCG is not used)"
    [ -r /dev/kvm ] && [ -w /dev/kvm ] || fail "/dev/kvm is not accessible to $(id -un): $(ls -l /dev/kvm)"
    rm -f "$STATE/id_ed25519" "$STATE/id_ed25519.pub" "$STATE/known_hosts"
    ssh-keygen -q -t ed25519 -N '' -C qaspa-reboot-controller -f "$STATE/id_ed25519"
    curl -fsSL --retry 3 -o "$STATE/SHA256SUMS" "$IMAGE_BASE/SHA256SUMS"
    curl -fsSL --retry 3 -o "$STATE/SHA256SUMS.gpg" "$IMAGE_BASE/SHA256SUMS.gpg"
    gpgv --keyring "$KEYRING" "$STATE/SHA256SUMS.gpg" "$STATE/SHA256SUMS" > "$EVIDENCE/image-gpgv.txt" 2>&1 \
        || fail "the cloud image SHA256SUMS signature does not verify with $KEYRING: $(tail -n 2 "$EVIDENCE/image-gpgv.txt")"
    want=$(awk -v f="*$IMAGE" '$2==f {print $1}' "$STATE/SHA256SUMS")
    [[ "$want" =~ ^[0-9a-f]{64}$ ]] || fail "no checksum for $IMAGE in $IMAGE_BASE/SHA256SUMS"
    curl -fsSL --retry 3 -o "$STATE/$IMAGE" "$IMAGE_BASE/$IMAGE"
    got=$(sha256sum < "$STATE/$IMAGE" | cut -c1-64)
    [ "$got" = "$want" ] || fail "$IMAGE sha256 $got, the signed SHA256SUMS says $want"
    curl -fsSL --retry 3 "$IMAGE_BASE/" | grep -oE 'Ubuntu Server 24\.04[^<]*' | head -n 1 > "$EVIDENCE/image-release.txt" || true
    { echo "image=$IMAGE_BASE/$IMAGE"; echo "image_sha256=$got"; cat "$EVIDENCE/image-release.txt"; } > "$EVIDENCE/image.txt"
    pass "cloud image $IMAGE sha256 $got matches the GPG-verified SHA256SUMS"

    rm -f "$STATE/guest.qcow2"
    qemu-img create -q -f qcow2 -F qcow2 -b "$STATE/$IMAGE" "$STATE/guest.qcow2" 16G
    uuid=$(cat /proc/sys/kernel/random/uuid)
    pw=$(openssl rand -base64 18 | tr -d '/+=')
    [ -z "${GITHUB_ACTIONS:-}" ] || echo "::add-mask::$pw"
    cat > "$STATE/user-data" <<EOF
#cloud-config
hostname: qaspa-reboot-guest
users:
  - name: $ADMIN
    groups: [sudo]
    shell: /bin/bash
    sudo: "ALL=(ALL) NOPASSWD:ALL"
    lock_passwd: false
    ssh_authorized_keys:
      - $(cat "$STATE/id_ed25519.pub")
chpasswd:
  expire: false
  users:
    - {name: $ADMIN, password: "$pw", type: text}
ssh_pwauth: false
EOF
    printf 'instance-id: qaspa-reboot-%s\nlocal-hostname: qaspa-reboot-guest\n' "$uuid" > "$STATE/meta-data"
    cloud-localds "$STATE/seed.img" "$STATE/user-data" "$STATE/meta-data"
    rm -f "$STATE/serial.log"
    boot_qemu "$uuid"
    { echo "QEMU_PID=$QEMU_PID"; echo "GUEST_UUID=$uuid"; echo "ADMIN_PW=$pw"; } > "$STATE/guest.env"
    chmod 0600 "$STATE/guest.env"
    t0=$SECONDS
    wait_ssh 300
    fp=$(host_keys)
    echo "HOSTKEY_FP=\"$fp\"" >> "$STATE/guest.env"
    [ "$(g sudo -n cat /sys/class/dmi/id/product_uuid)" = "$uuid" ] || fail "the guest's SMBIOS UUID is not the $uuid given to QEMU"
    { echo "qemu=$(qemu-system-x86_64 --version | head -n 1)"; echo "qemu_pid=$QEMU_PID"; echo "guest_uuid=$uuid"
      echo "guest_host_keys=$fp"; echo "guest_resources=3 vCPU, 6144 MiB, 16 GiB qcow2 overlay (cache=writeback: guest flushes reach the host file, unflushed guest writes may be lost at a SIGKILL), KVM, user-mode network"
      echo "ssh_after_s=$((SECONDS - t0))"; } | tee "$EVIDENCE/guest-controller.txt"
    pass "guest booted under KVM (QEMU pid $QEMU_PID, SMBIOS UUID $uuid); SSH after $((SECONDS - t0)) s"
    ;;

install)
    A_TAR=${1:?A tar}; A_SEAL=${2:?A seal}; A_COMMIT=${3:?A commit}; A_VERIFIER=${4:?A verifier}
    B_TAR=${5:?B tar}; B_SEAL=${6:?B seal}; B_COMMIT=${7:?B commit}; FIXTURE=${8:?fixture dir}
    qemu_alive || fail "the guest is not running"
    [ "$A_COMMIT" != "$B_COMMIT" ] || fail "A and B are the same commit"
    sealed() { # TAR SEAL NAME PATH -> sha256 of PATH in TAR's artifact-inputs.sha256, checked against SEAL
        tar -xOf "$1" artifact-inputs.sha256 > "$STATE/inputs-$3.sha256"
        [ "$(sha256sum < "$STATE/inputs-$3.sha256" | cut -c1-64)" = "$2" ] || fail "artifact-inputs.sha256 in $1 does not match the seal $2"
        awk -v p="$4" '$2==p {print $1}' "$STATE/inputs-$3.sha256"
    }
    a_kaspad=$(sealed "$A_TAR" "$A_SEAL" a built-cli/kaspad); a_page=$(sealed "$A_TAR" "$A_SEAL" a operator/cockpit/qaspa/index.html)
    kaspad=$(sealed "$B_TAR" "$B_SEAL" b built-cli/kaspad); page=$(sealed "$B_TAR" "$B_SEAL" b operator/cockpit/qaspa/index.html)
    for h in "$a_kaspad" "$a_page" "$kaspad" "$page"; do [[ "$h" =~ ^[0-9a-f]{64}$ ]] || fail "sealed hashes for built-cli/kaspad or the Cockpit page are missing"; done
    [ "$a_kaspad" != "$kaspad" ] || fail "A and B carry the same kaspad bytes"
    { echo "KASPAD_SHA=$kaspad"; echo "PAGE_SHA=$page"; echo "COMMIT=$B_COMMIT"; echo "B_SEAL=$B_SEAL"
      echo "A_COMMIT=$A_COMMIT"; echo "A_SEAL=$A_SEAL"; echo "A_KASPAD=$a_kaspad"; echo "A_PAGE=$a_page"; } >> "$STATE/guest.env"
    cp "$A_VERIFIER" "$STATE/verify-node-role.sh"
    put "$A_TAR" "$B_TAR" "$STATE/verify-node-role.sh" "$REPO/operator/fit/reboot_guest.sh" \
        "$REPO/operator/fit/qaspa-fit-miner.service" "$REPO/testing/fixtures/pq_mining_h2_payout.json" "$ADMIN@127.0.0.1:"
    put "$FIXTURE" "$ADMIN@127.0.0.1:fixture"
    a_guest_tar=$GHOME/$(basename "$A_TAR")
    g bash "$GHOME/reboot_guest.sh" install "$GHOME/reboot-evidence" "$a_guest_tar" "$A_SEAL" "$A_COMMIT" \
        || fail "guest install checks failed (see guest/reboot-checks.log)"
    # Power cut during the install of A, right after its node-bin is placed and the unit published, then the resume.
    ev=$GHOME/reboot-evidence/install-cut; t1=$SECONDS
    power_cut install-cut "$ev" 300 install-cut "$a_guest_tar" "$A_SEAL" "$A_COMMIT"
    g bash "$GHOME/reboot_guest.sh" install-after "$ev" "$a_guest_tar" "$A_SEAL" "$A_COMMIT" "$a_kaspad" \
        || fail "install-cut: guest checks after the power cut failed (see guest/install-cut/reboot-checks.log)"
    echo "[install-cut] round_s=$((SECONDS - t1))" >> "$EVIDENCE/reboot-controller.txt"
    summary "power cut during the install of A (node-bin placed, unit published, record not final)" "back in ${BACK} s; node-bin intact, the resumed install finished"
    cockpit_probe before-reboot "$a_page" "A"
    pass "A ${A_COMMIT:0:12} installed (sealed kaspad $a_kaspad, page $a_page); B ${B_COMMIT:0:12} (sealed kaspad $kaspad, page $page) copied for the update"
    ;;

reboot)
    qemu_alive || fail "the guest is not running"
    boot_id() { g cat /proc/sys/kernel/random/boot_id; }
    B_GUEST_TAR=$GHOME/qaspa-node-role-$COMMIT.tar
    upd_args=("$A_COMMIT" "$A_SEAL" "$A_KASPAD" "$B_GUEST_TAR" "$B_SEAL" "$COMMIT" "$KASPAD_SHA")

    # 0. Power cut during an update A -> B: B's node-bin just placed, the record at switching, the unit switched to B.
    ev=$GHOME/reboot-evidence/update-cut; t1=$SECONDS
    power_cut update-cut "$ev" 300 upd-cut switching "${upd_args[@]}"
    g bash "$GHOME/reboot_guest.sh" upd-cut-after "$ev" switching "${upd_args[@]}" || fail "update-cut: guest checks after the power cut failed"
    cockpit_probe after-update-cut "$A_PAGE" "A: kept (B was not installed)"
    echo "[update-cut] round_s=$((SECONDS - t1))" >> "$EVIDENCE/reboot-controller.txt"
    summary "power cut during an update at switching (B's node-bin just placed)" "back in ${BACK} s; B intact, not started by the boot; the retry recovered A on the same node DB"

    # 1-2. An update A -> B unfinished at the reboot: switching (worker parked), then finalizing (record), each retried.
    for stage in switching finalizing; do
        ev=$GHOME/reboot-evidence/update-$stage
        g bash "$GHOME/reboot_guest.sh" upd-before "$ev" "$stage" "${upd_args[@]}" || fail "update-$stage: guest checks before the reboot failed"
        before=$(boot_id); t1=$SECONDS
        log "reboot (update-$stage): boot ID before $before; sending systemctl reboot"
        cycle "update-$stage" clean "$before"
        g bash "$GHOME/reboot_guest.sh" upd-after "$ev" "$stage" "${upd_args[@]}" || fail "update-$stage: guest checks after the reboot failed"
        if [ "$stage" = switching ]; then cockpit_probe after-reboot-update-switching "$A_PAGE" "A: not yet published"
        else cockpit_probe after-reboot-update-finalizing "$PAGE_SHA" "B: published by the finishing retry"; fi
        echo "[update-$stage] round_s=$((SECONDS - t1))" >> "$EVIDENCE/reboot-controller.txt"
        if [ "$stage" = switching ]; then summary "update interrupted at switching (node stopped by the operator)" "back in ${BACK} s; B not started by the boot; the retry recovered A and kept it stopped; act start ran A; a new update left finalizing"
        else summary "update interrupted at finalizing" "back in ${BACK} s; B started by the boot; the retry completed, node on sealed B"; fi
    done

    # 3-4. An operation parked in flight at a clean reboot.
    for stage in submitted running; do
        ev=$GHOME/reboot-evidence/$stage
        g bash "$GHOME/reboot_guest.sh" before "$ev" "$COMMIT" "$KASPAD_SHA" "$stage" || fail "$stage: guest checks before the reboot failed"
        before=$(boot_id); t1=$SECONDS
        log "reboot ($stage): boot ID before $before, QEMU pid $QEMU_PID; sending systemctl reboot"
        cycle "$stage" clean "$before"
        g bash "$GHOME/reboot_guest.sh" after "$ev" "$COMMIT" "$KASPAD_SHA" "$stage" || fail "$stage: guest checks after the reboot failed"
        [ "$(g systemctl is-enabled cockpit.socket)" = enabled ] || fail "$stage: cockpit.socket is not enabled after the reboot"
        cockpit_probe "after-reboot-$stage" "$PAGE_SHA" B
        echo "[$stage] round_s=$((SECONDS - t1))" >> "$EVIDENCE/reboot-controller.txt"
        summary "$stage operation in flight" "back in ${BACK} s"
    done

    # 5. Power loss right after a finished operation, with a detached one in flight.
    stage=power; ev=$GHOME/reboot-evidence/$stage
    g bash "$GHOME/reboot_guest.sh" before "$ev" "$COMMIT" "$KASPAD_SHA" power || fail "power: guest checks before the power cut failed"
    # The guest's page cache is lost with the power, so the controller keeps the state recorded before it.
    g "tar -C '$ev' -cf - ." > "$STATE/power-evidence.tar" || fail "power: could not copy the recorded state off the guest"
    before=$(boot_id); t1=$SECONDS
    cut=$STATE/power-inflight.out
    g bash "$GHOME/reboot_guest.sh" inflight "$ev" > "$cut" 2>&1 &
    submitter=$!
    deadline=$((SECONDS + 120))
    until grep -q '^QASPA-POWER-CUT ' "$cut"; do
        kill -0 "$submitter" 2>/dev/null || fail "power: the detached submission ended without its marker: $(tail -n 3 "$cut")"
        [ $SECONDS -lt $deadline ] || fail "power: no parked in-flight submission within 120 s"
        sleep 0.02
    done
    kill -9 "$QEMU_PID"
    log "power: SIGKILL sent to QEMU $QEMU_PID with the detached restart in flight, its worker parked at op-running (boot ID before $before)"
    pkill -P "$submitter" 2>/dev/null || true; kill "$submitter" 2>/dev/null || true; wait "$submitter" 2>/dev/null || true
    submit=$(sed -n 's/^QASPA-POWER-CUT //p' "$cut" | head -n 1)
    inf_op=$(python3 -I -c 'import json,sys; print(json.dumps(json.loads(sys.argv[1])["operation"],sort_keys=True,separators=(",",":")))' "$submit") \
        || fail "power: the submission result is not JSON: $submit"
    inf=$(python3 -I -c 'import json,sys; o=json.loads(sys.argv[1]); assert o["state"]=="pending", o; print(o["id"])' "$inf_op") \
        || fail "power: the submission did not return a pending reservation: $submit"
    cycle power power "$before"
    g "rm -rf '$ev' && mkdir -p '$ev' && tar -C '$ev' -xf -" < "$STATE/power-evidence.tar" || fail "power: could not restore the recorded state"
    printf '%s
' "$submit" | g "cat > '$ev/op-inflight-submit.json'"
    { echo "inf=$inf"; echo "inf_worker=qaspa-operator-op-$inf.service"; echo "inf_op=$inf_op"; echo "inf_submitted=False"; } \
        | g "cat >> '$ev/before.env'"
    g bash "$GHOME/reboot_guest.sh" after "$ev" "$COMMIT" "$KASPAD_SHA" power || fail "power: guest checks after the power cut failed"
    [ "$(g systemctl is-enabled cockpit.socket)" = enabled ] || fail "power: cockpit.socket is not enabled after the power cut"
    cockpit_probe after-power-cut "$PAGE_SHA" B
    echo "[power] round_s=$((SECONDS - t1))" >> "$EVIDENCE/reboot-controller.txt"
    summary "power loss (QEMU SIGKILL) after a finished operation, one in flight" "back in ${BACK} s; in-flight $(g "sed -n 's/^inflight_result=//p' '$ev/after.env'")"

    # 6. Power cut during a settings write: node.env written, before the restart and the final record.
    ev=$GHOME/reboot-evidence/settings-cut; t1=$SECONDS
    power_cut settings-cut "$ev" 180 cfg-cut "$COMMIT" "$KASPAD_SHA"
    g bash "$GHOME/reboot_guest.sh" cfg-cut-after "$ev" "$COMMIT" "$KASPAD_SHA" || fail "settings-cut: guest checks after the power cut failed"
    cockpit_probe after-settings-cut "$PAGE_SHA" B
    echo "[settings-cut] round_s=$((SECONDS - t1))" >> "$EVIDENCE/reboot-controller.txt"
    summary "power cut during config set (node.env written, before the restart)" "back in ${BACK} s; new revision kept and applied by the boot"

    # 7. The Bridge set up and running.
    ev=$GHOME/reboot-evidence/bridge
    g bash "$GHOME/reboot_guest.sh" bridge-before "$ev" "$COMMIT" "$KASPAD_SHA" || fail "bridge: guest checks before the reboot failed"
    before=$(boot_id); t1=$SECONDS
    log "reboot (bridge): boot ID before $before; sending systemctl reboot"
    cycle bridge clean "$before"
    g bash "$GHOME/reboot_guest.sh" bridge-after "$ev" "$COMMIT" "$KASPAD_SHA" || fail "bridge: guest checks after the reboot failed"
    cockpit_probe after-reboot-bridge "$PAGE_SHA" B
    echo "[bridge] round_s=$((SECONDS - t1))" >> "$EVIDENCE/reboot-controller.txt"
    summary "Bridge set up and running" "back in ${BACK} s; Bridge active from the boot, Stratum listening"
    ;;

browser)
    qemu_alive || fail "the guest is not running"
    boot=$(g cat /proc/sys/kernel/random/boot_id)
    last=$(sed -n 's/^\[bridge\] boot_id_after=//p' "$EVIDENCE/reboot-controller.txt" | tail -n 1)
    [ -n "$last" ] && [ "$boot" = "$last" ] || fail "the guest is on boot $boot, not on the boot after the last reboot (${last:-none recorded})"
    t1=$SECONDS
    ssh_cmd=$(printf '%q ' ssh "${OPTS[@]}" -p "$SSH_PORT" "$ADMIN@127.0.0.1")
    set +e
    FIT_ADMIN_PASSWORD=$ADMIN_PW python "$REPO/operator/fit/reboot_browser.py" --url "https://127.0.0.1:$WEB_PORT" --admin-user "$ADMIN" \
        --expect-commit "$COMMIT" --boot-id "$boot" --ssh "$ssh_cmd" --evidence "$EVIDENCE/browser" > "$EVIDENCE/browser-after-reboot.log" 2>&1
    rc=$?
    set -e
    cat "$EVIDENCE/browser-after-reboot.log"
    [ "$rc" = 0 ] || fail "browser journey after the reboot: exit $rc, $(grep -m 1 '^FAIL' "$EVIDENCE/browser-after-reboot.log" || tail -n 3 "$EVIDENCE/browser-after-reboot.log")"
    result=$(python3 -I -c 'import json,sys; r=json.load(open(sys.argv[1])); print(r["result"], r["browser"], r.get("admin_access_path"))' "$EVIDENCE/browser/fit-receipt.json") \
        || fail "browser journey after the reboot: no readable receipt"
    [[ "$result" == PASS* ]] || fail "browser journey after the reboot: receipt $result"
    echo "[browser] boot_id=$boot journey_s=$((SECONDS - t1))" >> "$EVIDENCE/reboot-controller.txt"
    summary "browser journey after the last reboot" "$result; $((SECONDS - t1)) s"
    pass "browser journey on boot $boot (after the last reboot) through https://127.0.0.1:$WEB_PORT: $result ($((SECONDS - t1)) s)"
    ;;

down)
    if qemu_alive && gp true 2>/dev/null; then
        # shellcheck disable=SC2016  # expanded by the shell in the guest
        g 'sudo -n journalctl --list-boots --no-pager > reboot-evidence/journal-boots.txt 2>&1
           for b in -9 -8 -7 -6 -5 -4 -3 -2 -1; do sudo -n journalctl -b $b -u qaspa-node.service -u qaspa-bridge.service -u "qaspa-operator-op-*" --no-pager -n 400 > reboot-evidence/journal-boot$b.txt 2>&1; done
           sudo -n journalctl -b 0 -u qaspa-node.service -u qaspa-bridge.service -u "qaspa-operator-op-*" -u cockpit.service --no-pager -n 600 > reboot-evidence/journal-this-boot.txt 2>&1
           sudo -n journalctl -b 0 --no-pager -o short-monotonic | grep -E "Reached target|Started qaspa-node|Startup finished" > reboot-evidence/boot-timeline.txt 2>&1
           systemctl cat qaspa-node.service qaspa-bridge.service > reboot-evidence/units.txt 2>&1
           sudo -n cat /var/lib/qaspa-operator/instance.json > reboot-evidence/instance-final.json 2>&1; true' || true
        put "$ADMIN@127.0.0.1:reboot-evidence" "$EVIDENCE/guest" || log "could not copy the guest's evidence"
        gp sudo -n systemctl poweroff || true
    fi
    if [ -f "$STATE/serial.log" ]; then
        if [ -n "${ADMIN_PW:-}" ]; then grep -vF -- "$ADMIN_PW" "$STATE/serial.log" | tr -d '\r' > "$EVIDENCE/guest-serial.log" || true
        else tr -d '\r' < "$STATE/serial.log" > "$EVIDENCE/guest-serial.log"; fi
    fi
    deadline=$((SECONDS + 120))
    while qemu_alive && [ $SECONDS -lt $deadline ]; do sleep 2; done
    if qemu_alive; then kill "$QEMU_PID"; log "the guest did not power off within 120 s; QEMU $QEMU_PID terminated"; fi
    pass "guest evidence collected; guest powered off"
    ;;
*) fail "mode must be up, install, reboot, browser or down" ;;
esac

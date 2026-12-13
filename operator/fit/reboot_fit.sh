#!/usr/bin/env bash
# Controller side of the Operator fit reboot job (Goal §6 "Guest reboot"). Runs on the GitHub-hosted runner, which is
# the external controller: it boots a disposable Ubuntu 24.04 cloud-image guest under QEMU/KVM, drives it over SSH,
# reboots it and stays alive across that reboot. Nothing is installed on the runner beyond QEMU and the KVM udev rule.
#   reboot_fit.sh up      STATE EVIDENCE                            verify the cloud image, boot the guest, wait for SSH
#   reboot_fit.sh install STATE EVIDENCE TAR SEAL COMMIT FIXTURE    Cockpit, first trusted step and install in the guest
#   reboot_fit.sh reboot  STATE EVIDENCE                            twice: record, `systemctl reboot` in the guest, check after
#   reboot_fit.sh down    STATE EVIDENCE                            collect the guest's evidence and power it off
# STATE (on the runner, outside the checkout) holds the image, the guest disk, the SSH key and the generated admin
# password; it is never uploaded. The guest's checks are operator/fit/reboot_guest.sh. Every wait is bounded and a
# failure stops with a FAIL line in $EVIDENCE/reboot-controller.log.
set -euo pipefail
MODE=${1:?usage: reboot_fit.sh up|install|reboot|down STATE EVIDENCE ...}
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
# Cockpit over HTTPS through the forwarded port: PAM login as the guest's admin, then the Qaspa page through that session.
cockpit_probe() { # NAME
    local name=$1 deadline=$((SECONDS + 120)) code="" jar="$STATE/cockpit-$1.jar" body="$STATE/cockpit-$1.html" got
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
    [ "$got" = "$PAGE_SHA" ] || fail "$name: the Qaspa page served after login has sha256 $got, the sealed operator/cockpit/qaspa/index.html is $PAGE_SHA"
    echo "cockpit $name: login HTTP 200, page sha256 $got" >> "$EVIDENCE/cockpit-probe.txt"
    pass "$name: Cockpit PAM login as $ADMIN (HTTP 200) and the Qaspa page through that session equals the sealed index.html"
}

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
    rm -f "$STATE/qemu.pid" "$STATE/serial.log"
    qemu-system-x86_64 -name qaspa-reboot-guest -machine q35,accel=kvm -cpu host -smp 3 -m 6144 -uuid "$uuid" \
        -drive "if=virtio,file=$STATE/guest.qcow2,format=qcow2" -drive "if=virtio,file=$STATE/seed.img,format=raw,readonly=on" \
        -netdev "user,id=n0,hostfwd=tcp:127.0.0.1:$SSH_PORT-:22,hostfwd=tcp:127.0.0.1:$WEB_PORT-:9090" -device virtio-net-pci,netdev=n0 \
        -display none -serial "file:$STATE/serial.log" -pidfile "$STATE/qemu.pid" -daemonize
    QEMU_PID=$(cat "$STATE/qemu.pid")
    { echo "QEMU_PID=$QEMU_PID"; echo "GUEST_UUID=$uuid"; echo "ADMIN_PW=$pw"; } > "$STATE/guest.env"
    chmod 0600 "$STATE/guest.env"
    t0=$SECONDS
    wait_ssh 300
    fp=$(ssh-keygen -l -F qaspa-reboot-guest -f "$STATE/known_hosts" | awk '/^[^#]/ {print $3}' | sort | tr '\n' ' ')
    echo "HOSTKEY_FP=\"$fp\"" >> "$STATE/guest.env"
    [ "$(g sudo -n cat /sys/class/dmi/id/product_uuid)" = "$uuid" ] || fail "the guest's SMBIOS UUID is not the $uuid given to QEMU"
    { echo "qemu=$(qemu-system-x86_64 --version | head -n 1)"; echo "qemu_pid=$QEMU_PID"; echo "guest_uuid=$uuid"
      echo "guest_host_keys=$fp"; echo "guest_resources=3 vCPU, 6144 MiB, 16 GiB qcow2 overlay, KVM, user-mode network"
      echo "ssh_after_s=$((SECONDS - t0))"; } | tee "$EVIDENCE/guest-controller.txt"
    pass "guest booted under KVM (QEMU pid $QEMU_PID, SMBIOS UUID $uuid); SSH after $((SECONDS - t0)) s"
    ;;

install)
    TAR=${1:?tar}; SEAL=${2:?seal}; COMMIT=${3:?commit}; FIXTURE=${4:?fixture dir}
    qemu_alive || fail "the guest is not running"
    tar -xOf "$TAR" artifact-inputs.sha256 > "$STATE/artifact-inputs.sha256"
    [ "$(sha256sum < "$STATE/artifact-inputs.sha256" | cut -c1-64)" = "$SEAL" ] || fail "artifact-inputs.sha256 in $TAR does not match the seal $SEAL"
    inputs=$(cat "$STATE/artifact-inputs.sha256")
    kaspad=$(awk '$2=="built-cli/kaspad" {print $1}' <<<"$inputs")
    page=$(awk '$2=="operator/cockpit/qaspa/index.html" {print $1}' <<<"$inputs")
    [[ "$kaspad" =~ ^[0-9a-f]{64}$ && "$page" =~ ^[0-9a-f]{64}$ ]] || fail "sealed hashes for built-cli/kaspad or the Cockpit page are missing"
    { echo "KASPAD_SHA=$kaspad"; echo "PAGE_SHA=$page"; echo "COMMIT=$COMMIT"; } >> "$STATE/guest.env"
    PAGE_SHA=$page
    put "$TAR" "$REPO/operator/release/verify-node-role.sh" "$REPO/operator/fit/reboot_guest.sh" \
        "$REPO/operator/fit/qaspa-fit-miner.service" "$REPO/testing/fixtures/pq_mining_h2_payout.json" "$ADMIN@127.0.0.1:"
    put "$FIXTURE" "$ADMIN@127.0.0.1:fixture"
    g bash "$GHOME/reboot_guest.sh" install "$GHOME/reboot-evidence" "$GHOME/$(basename "$TAR")" "$SEAL" "$COMMIT" \
        || fail "guest install checks failed (see guest/reboot-checks.log)"
    cockpit_probe before-reboot
    pass "sealed kaspad sha256 $kaspad, sealed page sha256 $page"
    ;;

reboot)
    qemu_alive || fail "the guest is not running"
    # Two reboots of the same guest: the in-flight operation frozen as a submitted reservation, then as a running worker.
    for stage in submitted running; do
        ev=$GHOME/reboot-evidence/$stage
        g bash "$GHOME/reboot_guest.sh" before "$ev" "$COMMIT" "$KASPAD_SHA" "$stage" || fail "$stage: guest checks before the reboot failed"
        boot_before=$(g cat /proc/sys/kernel/random/boot_id)
        [ -n "$boot_before" ] || fail "$stage: no boot ID before the reboot"
        log "reboot ($stage): boot ID before $boot_before, QEMU pid $QEMU_PID; sending systemctl reboot"
        t0=$SECONDS
        gp sudo -n systemctl reboot || true
        down=""; deadline=$((SECONDS + 300)); boot_after=""
        while [ $SECONDS -lt $deadline ]; do
            qemu_alive || fail "$stage: the QEMU process $QEMU_PID ended during the reboot: the guest was not rebooted in place"
            if cur=$(gp cat /proc/sys/kernel/random/boot_id 2>/dev/null); then
                if [ -n "$cur" ] && [ "$cur" != "$boot_before" ]; then boot_after=$cur; break; fi
            else
                [ -n "$down" ] || down=$((SECONDS - t0))
            fi
            sleep 2
        done
        [ -n "$boot_after" ] || fail "$stage: the guest did not come back with a new boot ID within 300 s (SSH unreachable from ${down:-never} s)"
        back=$((SECONDS - t0))
        fp=$(ssh-keygen -l -F qaspa-reboot-guest -f "$STATE/known_hosts" | awk '/^[^#]/ {print $3}' | sort | tr '\n' ' ')
        [ "$fp" = "$HOSTKEY_FP" ] || fail "$stage: the guest's SSH host keys changed: $HOSTKEY_FP -> $fp"
        [ "$(g sudo -n cat /sys/class/dmi/id/product_uuid)" = "$GUEST_UUID" ] || fail "$stage: the guest's SMBIOS UUID is no longer $GUEST_UUID"
        { echo "[$stage] boot_id_before=$boot_before"; echo "[$stage] boot_id_after=$boot_after"
          echo "[$stage] qemu_pid=$QEMU_PID (same process before and after)"
          echo "[$stage] ssh_unreachable_from_s=${down:-not observed}"; echo "[$stage] ssh_back_with_new_boot_id_s=$back"; } \
            | tee -a "$EVIDENCE/reboot-controller.txt"
        pass "$stage: the same guest (QEMU pid $QEMU_PID, SMBIOS UUID $GUEST_UUID, host keys unchanged) is back with boot ID $boot_after after $back s"
        t1=$SECONDS
        g bash "$GHOME/reboot_guest.sh" after "$ev" "$COMMIT" "$KASPAD_SHA" "$stage" || fail "$stage: guest checks after the reboot failed"
        [ "$(g systemctl is-enabled cockpit.socket)" = enabled ] || fail "$stage: cockpit.socket is not enabled after the reboot"
        cockpit_probe "after-reboot-$stage"
        echo "[$stage] after_checks_s=$((SECONDS - t1))" >> "$EVIDENCE/reboot-controller.txt"
        [ -z "${GITHUB_STEP_SUMMARY:-}" ] || echo "- guest reboot ($stage operation in flight): PASS (back in ${back} s; boot ID $boot_before -> $boot_after)" >> "$GITHUB_STEP_SUMMARY"
    done
    ;;

down)
    if qemu_alive && gp true 2>/dev/null; then
        # shellcheck disable=SC2016  # expanded by the shell in the guest
        g 'sudo -n journalctl --list-boots --no-pager > reboot-evidence/journal-boots.txt 2>&1
           for b in -2 -1; do sudo -n journalctl -b $b -u qaspa-node.service -u "qaspa-operator-op-*" --no-pager -n 400 > reboot-evidence/journal-boot$b.txt 2>&1; done
           sudo -n journalctl -b 0 -u qaspa-node.service -u "qaspa-operator-op-*" -u cockpit.service --no-pager -n 600 > reboot-evidence/journal-this-boot.txt 2>&1
           sudo -n journalctl -b 0 --no-pager -o short-monotonic | grep -E "Reached target|Started qaspa-node|Startup finished" > reboot-evidence/boot-timeline.txt 2>&1
           systemctl cat qaspa-node.service > reboot-evidence/unit-qaspa-node.txt 2>&1; true' || true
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
*) fail "mode must be up, install, reboot or down" ;;
esac

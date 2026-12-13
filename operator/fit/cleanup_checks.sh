#!/usr/bin/env bash
# Cleanup by run manifest (Goal §5, §6 "cleanup and concurrency") on a fit or update VM. Run as the test controller
# with sudo -n:
#   cleanup_checks.sh plant EVIDENCE                     before the run: foreign sentinels that no cleanup of this run
#                                                        may touch
#   cleanup_checks.sh run   EVIDENCE RUN_DIR JOB_STATUS  at the end of the job, whether it passed or failed: a second
#                                                        concurrent run, a tampered manifest that must be refused, then
#                                                        this run's cleanup and the after-state
# JOB_STATUS is the job's status before this step (`job.status`: success, failure or cancelled). With success the open
# manifest must be exactly QASPA_FIT_CLEANUP_WANT (space-separated KIND:VALUE). After a failure or cancellation the open
# entries are whatever the run had created when it stopped; each must still be removed (or already absent), nothing
# recorded may remain, and the foreign sentinels, the installed instance's files and the concurrent run must be
# unchanged. The unit runtime state (active, invocation) of the installed instance is compared only after a passing
# run: after a failure the node may still be restarting on its own. This script never changes the job's verdict: the
# workflow runs it as its own step, so a failed run stays failed and a failed cleanup fails a passing run.
# Sentinels: a file under /var/tmp whose name shares the fit prefix (so a glob would catch it, the manifest does not),
# a running non-Qaspa unit, and a directory under /opt/qaspa not created by this run. PASS/FAIL lines go to
# $EVIDENCE/cleanup-checks.log, the per-entry cleanup results to $EVIDENCE/cleanup-*.jsonl.
set -euo pipefail
MODE=${1:?usage: cleanup_checks.sh plant EVIDENCE | run EVIDENCE RUN_DIR JOB_STATUS}
EVIDENCE=${2:?evidence dir}
REPO=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
M() { python3 -I "$REPO/operator/fit/run_manifest.py" "$@"; }
STATE=$EVIDENCE/sentinels.env
mkdir -p "$EVIDENCE"
log() { echo "$*" | tee -a "$EVIDENCE/cleanup-checks.log"; }
pass() { log "PASS [cleanup $MODE] $*"; }
fail() {
    log "FAIL [cleanup $MODE] $*"
    if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then echo "- cleanup by run manifest (job status before it: ${JOB_STATUS:-n/a}): FAIL: $*" >> "$GITHUB_STEP_SUMMARY"; fi
    exit 1
}
rsha() { sudo -n cat "$1" | sha256sum | cut -c1-64; }
prop() { systemctl show "$1" -p "$2" --value; }
results() { python3 -I -c 'import json,sys
rs=[json.loads(l) for l in open(sys.argv[1]) if l.strip()]
print(" ".join(sorted(r["result"] for r in rs)))' "$1"; }

if [ "$MODE" = plant ]; then
    ! sudo -n test -e /opt/qaspa || fail "precondition: /opt/qaspa exists; the host is not fresh"
    s_tmp=$(mktemp -d /var/tmp/qaspa-fit-foreign.XXXXXXXX)
    head -c 64 /dev/urandom | base64 > "$s_tmp/payload"
    sudo -n install -d -m 0755 /opt/qaspa /opt/qaspa/foreign-sentinel
    head -c 64 /dev/urandom | base64 | sudo -n tee /opt/qaspa/foreign-sentinel/payload >/dev/null
    s_unit="sentinel-workload-$(head -c 4 /dev/urandom | od -An -tx1 | tr -d ' \n').service"
    printf '[Unit]\nDescription=Foreign sentinel workload (not Qaspa, in no run manifest)\n[Service]\nDynamicUser=yes\nExecStart=/bin/sleep infinity\n[Install]\nWantedBy=multi-user.target\n' \
        | sudo -n tee "/etc/systemd/system/$s_unit" >/dev/null
    sudo -n systemctl daemon-reload
    sudo -n systemctl enable --now "$s_unit"
    [ "$(prop "$s_unit" ActiveState)" = active ] || fail "sentinel unit did not start"
    {
        echo "S_TMP=$s_tmp"; echo "S_TMP_SHA=$(rsha "$s_tmp/payload")"
        echo "S_OPT_SHA=$(rsha /opt/qaspa/foreign-sentinel/payload)"
        echo "S_UNIT=$s_unit"; echo "S_UNIT_INV=$(prop "$s_unit" InvocationID)"; echo "S_UNIT_PID=$(prop "$s_unit" MainPID)"
    } > "$STATE"
    cat "$STATE" >> "$EVIDENCE/cleanup-checks.log"
    pass "foreign sentinels planted: $s_tmp/payload, /opt/qaspa/foreign-sentinel/payload, running $s_unit"
    exit 0
fi

[ "$MODE" = run ] || fail "mode must be plant or run"
RUN_DIR=${3:-}
JOB_STATUS=${4:?job status before the cleanup: success, failure or cancelled}
case "$JOB_STATUS" in
    success) AFTER_FAILURE=0 ;;
    failure | cancelled) AFTER_FAILURE=1 ;;
    *) fail "job status must be success, failure or cancelled, got '$JOB_STATUS'" ;;
esac
log "job status before the cleanup: $JOB_STATUS"
[[ "$RUN_DIR" == /var/tmp/qaspa-fit-run-* ]] && [ -f "$RUN_DIR/manifest.jsonl" ] \
    || fail "no run manifest at '$RUN_DIR': the run stopped before its manifest existed or the manifest was lost; nothing can be cleaned by manifest"
HAVE_SENTINELS=1
if [ -f "$STATE" ]; then
    # shellcheck source=/dev/null
    . "$STATE"
elif [ "$AFTER_FAILURE" = 1 ]; then
    HAVE_SENTINELS=0 S_TMP="" S_UNIT=""
    log "NOT RUN [cleanup run] foreign sentinels: the run stopped before they were planted"
else
    fail "no $STATE: the foreign sentinels were not planted"
fi
sentinels() { # LABEL: every foreign sentinel is exactly as planted
    [ "$HAVE_SENTINELS" = 1 ] || return 0
    [ "$(rsha "$S_TMP/payload")" = "$S_TMP_SHA" ] && [ "$(sudo -n ls -A "$S_TMP")" = payload ] \
        && [ "$(rsha /opt/qaspa/foreign-sentinel/payload)" = "$S_OPT_SHA" ] \
        && [ "$(prop "$S_UNIT" ActiveState)" = active ] && [ "$(prop "$S_UNIT" InvocationID)" = "$S_UNIT_INV" ] \
        && [ "$(prop "$S_UNIT" MainPID)" = "$S_UNIT_PID" ] || fail "$1: a foreign sentinel changed"
}
product() { # fingerprint of the installed instance: units, record, settings, data marker, node-bin, page, helper link
    local u f
    for u in qaspa-node.service qaspa-bridge.service; do
        echo "$u $(prop "$u" LoadState) $(prop "$u" ActiveState) $(prop "$u" InvocationID)"
    done
    for f in /var/lib/qaspa-operator/instance.json /var/lib/qaspa/node/.qaspa-instance \
        /etc/systemd/system/qaspa-node.service /etc/systemd/system/qaspa-bridge.service; do
        sudo -n sha256sum "$f" 2>/dev/null || echo "absent $f"
    done
    { sudo -n find /etc/qaspa /usr/local/share/cockpit/qaspa -type f -exec sha256sum {} + 2>/dev/null || true; } | sort -k2
    { sudo -n find /opt/qaspa/node-bin -maxdepth 2 -printf '%p %m %s\n' 2>/dev/null || true; } | sort
    readlink -f /usr/local/bin/qaspa-operator || echo "absent /usr/local/bin/qaspa-operator"
}
stable() { # the part of the product fingerprint that must not change: all of it after a pass, files only after a failure
    if [ "$AFTER_FAILURE" = 1 ]; then grep -v -E '^qaspa-(node|bridge)\.service ' || true; else cat; fi
}
same_product() { cmp -s <(product | stable) <(stable < "$EVIDENCE/cleanup-product-before.txt"); }
sentinels before
product > "$EVIDENCE/cleanup-product-before.txt"
cp "$RUN_DIR/manifest.jsonl" "$EVIDENCE/run-manifest.jsonl"
M list "$RUN_DIR" > "$EVIDENCE/run-manifest-open.jsonl"
open=$(python3 -I -c 'import json,sys; print(" ".join(sorted(json.loads(l)["kind"]+":"+json.loads(l)["value"] for l in open(sys.argv[1]))))' \
    "$EVIDENCE/run-manifest-open.jsonl")
n_open=$(grep -c . "$EVIDENCE/run-manifest-open.jsonl" || true)
recorded=$(grep -c '"op": "add"' "$RUN_DIR/manifest.jsonl" || true)
released=$(grep -c '"op": "release"' "$RUN_DIR/manifest.jsonl" || true)
if [ "$AFTER_FAILURE" = 0 ]; then
    want=$(tr ' ' '\n' <<<"${QASPA_FIT_CLEANUP_WANT:?QASPA_FIT_CLEANUP_WANT: the open entries a passing run must leave}" \
        | grep . | LC_ALL=C sort | xargs)
    [ "$open" = "$want" ] || fail "open manifest entries: got '$open', want '$want'"
    pass "this run's manifest: $recorded resources recorded, $released released by the scripts that created them; open: $open"
else
    pass "this run's manifest after a job with status $JOB_STATUS: $recorded resources recorded, $released released by the scripts that created them; open ($n_open): ${open:-none}"
fi

# A second run, concurrent with this one: its own manifest, scratch directory and running fixture unit.
run_id=${RUN_DIR#/var/tmp/qaspa-fit-run-}
b_dir=$(M init "$run_id-concurrent")
b_scr=$(mktemp -d /var/tmp/qaspa-fit-concurrent.XXXXXXXX)
head -c 64 /dev/urandom | base64 > "$b_scr/payload"
M add "$b_dir" dir "$b_scr"
b_unit="qaspa-fit-concurrent-$(head -c 4 /dev/urandom | od -An -tx1 | tr -d ' \n').service"
printf '[Service]\nDynamicUser=yes\nExecStart=/bin/sleep infinity\n' | sudo -n tee "/run/systemd/system/$b_unit" >/dev/null
sudo -n systemctl daemon-reload
sudo -n systemctl start "$b_unit"
M add "$b_dir" unit "$b_unit"
concurrent() { echo "$(rsha "$b_scr/payload") $(sha256sum < "$b_dir/manifest.jsonl") $(prop "$b_unit" ActiveState) $(prop "$b_unit" InvocationID)"; }
b_before=$(concurrent)

# A tampered manifest: entries this run never created must be refused, each with its reason, and nothing removed.
if [ "$HAVE_SENTINELS" = 1 ]; then
    c_dir=$(M init "$run_id-tampered")
    c_scr=$(mktemp -d /var/tmp/qaspa-fit-tampered.XXXXXXXX)
    M add "$c_dir" dir "$c_scr"
    mv "$c_scr" "$c_scr.old" && mkdir "$c_scr"  # same name, another directory (old inode still held): fingerprint differs
    python3 -I - "$c_dir/manifest.jsonl" "$S_TMP" "$S_UNIT" "$b_dir" <<'PY'
import json, sys
manifest, s_tmp, s_unit, b_dir = sys.argv[1:]
forged = [("dir", "/opt/qaspa/foreign-sentinel"), ("dir", "/opt/qaspa/node-bin"), ("file", "/etc/qaspa/node.env"),
          ("dir", "/var/lib/qaspa/node"), ("unit", "qaspa-node.service"), ("unit", s_unit), ("dir", s_tmp),
          ("dir", b_dir), ("dir", "/var/tmp/qaspa-fit-x/../../../etc"), ("user", "qaspa"), ("bogus", "x")]
with open(manifest, "a") as f:
    for kind, value in forged:
        f.write(json.dumps({"op": "add", "kind": kind, "value": value, "fp": "forged"}) + "\n")
PY
    set +e; M cleanup "$c_dir" > "$EVIDENCE/cleanup-tampered.jsonl"; code=$?; set -e
    got=$(results "$EVIDENCE/cleanup-tampered.jsonl")
    [ "$code" = 1 ] && [ "$got" = "$(printf 'refused %.0s' {1..12} | sed 's/ $//')" ] \
        || fail "tampered manifest: exit $code, results '$got' (want 12 x refused)"
    sudo -n test -d "$c_scr" && [ -d "$c_dir" ] || fail "tampered manifest: a refused entry or the run dir was removed"
    sentinels tampered
    same_product || fail "tampered manifest: the installed instance changed"
    [ "$(concurrent)" = "$b_before" ] || fail "tampered manifest: the concurrent run changed"
    rmdir "$c_scr" "$c_scr.old" && rm -rf -- "$c_dir"
    pass "a tampered manifest is refused entry by entry (exit 1, 12/12 refused: product paths, foreign sentinels, another run's dir, '..', a non-fit user, unknown kind, a changed fingerprint); nothing removed"
else
    log "NOT RUN [cleanup run] tampered manifest: it forges entries for the foreign sentinels, which were not planted"
fi

# This run's cleanup: every open entry removed (or, after a failure, already absent); nothing recorded remains.
set +e; M cleanup "$RUN_DIR" > "$EVIDENCE/cleanup-run.jsonl"; code=$?; set -e
got=$(results "$EVIDENCE/cleanup-run.jsonl")
bad=$(python3 -I -c 'import json,sys
rs=[json.loads(l) for l in open(sys.argv[1]) if l.strip()]
ok=("removed",) if sys.argv[3]=="0" else ("removed","absent")
print(len(rs)!=int(sys.argv[2]) or any(r["result"] not in ok for r in rs))' "$EVIDENCE/cleanup-run.jsonl" "$n_open" "$AFTER_FAILURE")
[ "$code" = 0 ] && [ "$bad" = False ] || fail "cleanup: exit $code, results '$got' for $n_open open entries (see cleanup-run.jsonl)"
set +e; M absent "$EVIDENCE/run-manifest-open.jsonl" > "$EVIDENCE/cleanup-residue.jsonl"; code=$?; set -e
[ "$code" = 0 ] && ! sudo -n test -e "$RUN_DIR" || fail "cleanup: a recorded resource remains: $(cat "$EVIDENCE/cleanup-residue.jsonl") $(sudo -n ls -d "$RUN_DIR" 2>/dev/null)"
[ -z "$(find /var/tmp -maxdepth 1 -name 'qaspa-fit-*' ! -path "${S_TMP:-/nonexistent}" ! -path "$b_scr" ! -path "$b_dir" -print -quit)" ] \
    || fail "cleanup: unrecorded qaspa-fit-* leftovers under /var/tmp: $(ls -d /var/tmp/qaspa-fit-*)"
sentinels after
product > "$EVIDENCE/cleanup-product-after.txt"
same_product || fail "cleanup changed the installed instance: $(diff <(stable < "$EVIDENCE/cleanup-product-before.txt") <(stable < "$EVIDENCE/cleanup-product-after.txt") || true)"
[ "$(concurrent)" = "$b_before" ] || fail "cleanup touched the concurrent run"
if [ "$AFTER_FAILURE" = 0 ]; then
    pass "this run's cleanup removed exactly its $n_open open entries ($open) and its run dir; nothing recorded remains; sentinels, the installed instance (units with the same invocations, record, settings, data marker, node-bin, page, link) and the concurrent run unchanged"
else
    pass "after a job with status $JOB_STATUS, this run's cleanup handled its $n_open open entries (results: ${got:-none}) and removed its run dir; nothing recorded remains; sentinels (planted: $HAVE_SENTINELS), the installed instance's files and the concurrent run unchanged"
fi

# The concurrent run's cleanup as a retry: an earlier, interrupted attempt already removed its scratch dir.
rm -rf -- "$b_scr"
set +e; M cleanup "$b_dir" > "$EVIDENCE/cleanup-concurrent.jsonl"; code=$?; set -e
[ "$code" = 0 ] && [ "$(results "$EVIDENCE/cleanup-concurrent.jsonl")" = "absent removed" ] && ! [ -e "$b_dir" ] \
    && [ "$(prop "$b_unit" LoadState)" = not-found ] || fail "concurrent run cleanup retry: exit $code"
sentinels concurrent-after
same_product || fail "concurrent run cleanup changed the installed instance"
pass "the concurrent run's cleanup, retried after its scratch dir was already gone, reports it absent, removes its unit and run dir (exit 0); sentinels and the installed instance unchanged"
if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then
    echo "- cleanup by run manifest (job status before it: $JOB_STATUS): PASS, $n_open open entries handled, nothing recorded remains; this step does not change the job's verdict" >> "$GITHUB_STEP_SUMMARY"
fi

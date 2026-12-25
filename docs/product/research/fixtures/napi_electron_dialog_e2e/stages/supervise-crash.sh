#!/bin/sh
set -eu
root=/tmp/qaspa-dialog
testdir="$root/stages"
case_id=$1
stage=$2
index=$3
amount=$4
log="$testdir/$case_id-crash.log"
trace="$testdir/$case_id-strace.log"
ADDON="$testdir/fault-addon.node" QASPA_SPIKE_STORE="$testdir/profile-a" QASPA_SPIKE_SECRET_FILE="$testdir/pw-a" QASPA_SPIKE_STOP_ORDER=stop_first NODE_URL=ws://127.0.0.1:27990 SPIKE_WALLET_FILE="$testdir/profile-a/wa.wallet" SPIKE_TARGET_STAGE="$stage" SPIKE_TARGET_INDEX="$index" SPIKE_AMOUNT="$amount" SPIKE_DEST=qaspa-dev11q0ucsu2mluaywfn7ctfrsq9mdy7jekzjkcqezypvfdmm7hkfkgq5s0km3ap TMPDIR="$root/tmp" strace -f -ttt -yy -e trace=rename,renameat,renameat2,fsync,fdatasync -o "$trace" node "$testdir/crash-send.cjs" > "$log" 2>&1 &
tracer_pid=$!
for attempt in $(seq 1 240); do
 if grep -q "SPIKE_STAGE $stage count=$index" "$log"; then
  target_pid=$(node -e 'const fs=require("fs");const l=fs.readFileSync(process.argv[1],"utf8").split("\n").find(x=>x.startsWith("ARMED "));if(!l)process.exit(1);process.stdout.write(String(JSON.parse(l.slice(6)).pid))' "$log")
  target_args=$(ps -p "$target_pid" -o args=)
  case "$target_args" in *"$testdir/crash-send.cjs"*) kill -KILL "$target_pid";; *) echo "unexpected target process"; kill -TERM "$tracer_pid" 2>/dev/null || :; exit 1;; esac
  set +e; wait "$tracer_pid"; trace_status=$?; set -e
  printf "CRASH_REACHED case=%s stage=%s index=%s trace_status=%s\n" "$case_id" "$stage" "$index" "$trace_status"
  grep -E "^(ARMED|SPIKE_STAGE)" "$log"
  exit 0
 fi
 if ! kill -0 "$tracer_pid" 2>/dev/null; then set +e; wait "$tracer_pid"; status=$?; set -e; cat "$log"; echo "tracer ended status=$status"; exit 1; fi
 sleep 0.25
done
kill -TERM "$tracer_pid" 2>/dev/null || :
echo "marker timeout"; exit 1

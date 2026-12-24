#!/bin/sh
set -eu
: "${SPIKE_DIR:?}" "${ADDON:?}" "${SPIKE_DEST:?}" "${QASPA_SPIKE_STORE:?}" "${QASPA_SPIKE_SECRET_FILE:?}" "${NODE_URL:?}"
case_id=$1; stage=$2; index=$3; amount=$4
log="$SPIKE_DIR/$case_id-crash.log"; trace="$SPIKE_DIR/$case_id-strace.log"
SPIKE_WALLET_FILE="$QASPA_SPIKE_STORE/fresh.wallet" SPIKE_TARGET_STAGE="$stage" SPIKE_TARGET_INDEX="$index" SPIKE_AMOUNT="$amount" strace -f -ttt -yy -e trace=rename,renameat,renameat2,fsync,fdatasync -o "$trace" node "$SPIKE_DIR/crash-send.cjs" > "$log" 2>&1 &
tracer_pid=$!
for attempt in $(seq 1 240); do
 if grep -q "SPIKE_STAGE $stage count=$index" "$log"; then
  target_pid=$(node -e 'const fs=require("fs");const l=fs.readFileSync(process.argv[1],"utf8").split("\n").find(x=>x.startsWith("ARMED "));if(!l)process.exit(1);process.stdout.write(String(JSON.parse(l.slice(6)).pid))' "$log")
  target_args=$(ps -p "$target_pid" -o args=)
  case "$target_args" in *"$SPIKE_DIR/crash-send.cjs"*) kill -KILL "$target_pid";; *) echo "unexpected target process"; kill -TERM "$tracer_pid" 2>/dev/null || :; exit 1;; esac
  set +e; wait "$tracer_pid"; trace_status=$?; set -e
  printf 'CRASH_REACHED case=%s stage=%s index=%s trace_status=%s\n' "$case_id" "$stage" "$index" "$trace_status"
  grep -E '^(ARMED|SPIKE_STAGE)' "$log"
  exit 0
 fi
 if ! kill -0 "$tracer_pid" 2>/dev/null; then set +e; wait "$tracer_pid"; status=$?; set -e; cat "$log"; echo "tracer ended status=$status"; exit 1; fi
 sleep 0.25
done
kill -TERM "$tracer_pid" 2>/dev/null || :
echo 'marker timeout'; exit 1

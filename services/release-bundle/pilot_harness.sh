#!/usr/bin/env bash
# CI adapter to the real testnet/pilot/pilot.py launcher, not a second node lifecycle.
# PILOT_SOURCE_REPO is the exact checked-out candidate; runtime binaries are the sealed external node-bin copy.
# The adapter only supplies disposable configuration, observes the node DAG and injects the named crash scenario.
set -euo pipefail
harness_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
. "$harness_dir/ops.sh"
. "$QASPA_HOME/pilot.env"
: "${PILOT_SOURCE_REPO:?exact candidate checkout required}"
BIN=${PILOT_BINARY_DIR:?sealed external node-bin directory required}
LAUNCHER=$PILOT_SOURCE_REPO/testnet/pilot/pilot.py
var() { eval "echo \"\$PILOT_NODE$1_$2\""; }
validate_bins() {
    local dir root
    dir=$(realpath -e "$BIN"); root=$(realpath -e "$B")
    case $dir/ in "$root"/*) echo "node binary_dir is inside the Services bundle; refused" >&2; return 1 ;; esac
    (cd "$dir" && sha256sum --strict --quiet -c SHA256SUMS)
}
launcher() { "$PY_INDEXER" -B "$LAUNCHER" --home "$QASPA_HOME" "$@"; }
configure() {
    validate_bins
    "$PY_INDEXER" - "$QASPA_HOME/pilot.json" "$BIN" "$PILOT_HARNESS_RAM_SCALE" \
        "$PILOT_MINER_THREADS" "$PILOT_MINER_TARGET_BPS" "$@" <<'PY'
import json, os, sys
from pathlib import Path
path, binary, ram, threads, bps, *payouts = sys.argv[1:]
previous = json.loads(Path(path).read_text()) if Path(path).exists() else {}
value = dict(binary_dir=str(Path(binary).resolve()), miner_count=2, mining_threads=int(threads),
             target_bps=float(bps), node_ram_scale=float(ram), node_async_threads=2,
             startup_timeout=180, stop_timeout=120,
             payout_addresses=payouts or previous.get("payout_addresses", []))
temp = Path(path + ".new")
temp.write_text(json.dumps(value, indent=2) + "\n")
os.replace(temp, path)
PY
}
synced() {
    local first="" s n
    for n in 1 2 3; do
        s=$(cd "$B/services/indexer" && "$PY_INDEXER" -m tests.live_check dag "$(var "$n" RPC)") || return 1
        [ -n "$s" ] || return 1
        [ -z "$first" ] && first=$s
        [ "$s" = "$first" ] || return 1
    done
}
case "${1:-}" in
    nodes-start) configure; launcher start --nodes-only ;;
    nodes-stop) launcher stop ;;
    nodes-restart) validate_bins; launcher restart --nodes-only ;;
    wait-synced) wait_until "${2:?seconds}" "the three nodes on one DAG" synced ;;
    miner-start) configure "${2:?first covered payout}" "${3:?second covered payout}"; launcher miner start --count 2 ;;
    miner-stop) launcher miner stop ;;
    status) launcher status --json ;;
    identities|kill-all)
        # The launcher's own ownership check is used before observing or deliberately killing its children.
        "$PY_INDEXER" - "$LAUNCHER" "$QASPA_HOME" "$1" "$BIN" "${2:-all}" <<'PY'
import importlib.util, json, os, select, signal, sys
from pathlib import Path
source, home, command, binary, selection = sys.argv[1:]
spec = importlib.util.spec_from_file_location("actual_pilot", source)
pilot = importlib.util.module_from_spec(spec)
spec.loader.exec_module(pilot)
p = pilot.Pilot(home, pilot.read_json(Path(home) / "pilot.json"))
result = {}
with p.locked():
    names = list(pilot.NODES) + ([] if selection == "nodes" else list(pilot.MINERS[:2]))
    for name in names:
        state = p._process(name)
        if command == "kill-all" and state["state"] in ("stopped", "exited"):
            continue
        if state["state"] != "running":
            raise SystemExit(f"{name} is {state['state']}")
        record = p._record(name)
        fd = os.pidfd_open(record["pid"])
        try:
            actual = pilot.fingerprint(record["pid"])
            if not actual or not p._owns(name, record, actual):
                raise SystemExit(f"{name} lost process ownership")
            if Path(actual["exe"]).parent != Path(binary).resolve():
                raise SystemExit(f"{name} is not running its retained external binary")
            result[name] = {key: record[key] for key in
                           ("pid", "boot_id", "birth", "exe", "argv", "binary_sha256", "instance")}
            if command == "kill-all":
                signal.pidfd_send_signal(fd, signal.SIGKILL)
                if not select.select([fd], [], [], 30)[0]:
                    raise SystemExit(f"{name} did not exit after the controlled crash")
        finally:
            os.close(fd)
print(json.dumps(result, sort_keys=True, indent=2))
PY
        if [ "$1" = kill-all ]; then
            # A host crash ends workers too, including the Gunicorn listener. Pin
            # only the private session of the identity-checked service leader.
            for service in explorer socket api indexer; do
                [ "$(service_state "$service")" = running ] || continue
                read -r recorded_name pid boot birth <"$RUN/$service.id"
                [ "$recorded_name" = "$service" ]
                "$PY_INDEXER" -B "$harness_dir/pilot_crash.py" "$pid" "$boot" "$birth" 15
            done
        fi ;;
    *) echo "usage: pilot_harness.sh nodes-start|nodes-stop|nodes-restart|wait-synced SEC|miner-start PAYOUT1 PAYOUT2|miner-stop|status|identities [nodes]|kill-all" >&2; exit 2 ;;
esac

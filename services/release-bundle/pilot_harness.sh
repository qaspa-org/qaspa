#!/usr/bin/env bash
# TEST HARNESS ONLY, to be replaced by the C/N node/miner launcher. Starts the three pilot nodes and one paced
# software miner with the bundle's documented node arguments (ops.sh NODE_ARGS, per node: its own appdir and ports
# from pilot.env), so pilot_rehearse.sh can run the services launcher against real nodes in CI. It is not the
# supported node lifecycle and pilot.sh never calls it.
# Like the C/N launcher's binary_dir, the binaries come from the directory that the PILOT.md `node-bin` step placed
# outside the Services bundle: PILOT_BINARY_DIR, by default $QASPA_HOME/node-bin/<the installed bundle's commit>.
# Every start re-checks that directory against its sealed SHA256SUMS and refuses a directory inside the bundle.
#
#   pilot_harness.sh nodes-start            node1, then node2 (--connect node1), node3 (--connect node1, node2)
#   pilot_harness.sh nodes-stop             miner, then nodes 3, 2, 1 (SIGTERM; data kept)
#   pilot_harness.sh wait-synced SECONDS    the three nodes report the same blocks, virtual DAA score and tips
#   pilot_harness.sh miner-start PAYOUT     real PoW to PAYOUT on node $PILOT_MINER_NODE, paced by pilot.env
#   pilot_harness.sh miner-stop
#   pilot_harness.sh kill-all               simulated host power loss: SIGKILL every process group in $RUN
set -euo pipefail
. "$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/ops.sh"
. "$QASPA_HOME/pilot.env"
LOGS=${PILOT_LOGS:-$LOGS}
mkdir -p "$RUN" "$LOGS"
var() { eval "echo \"\$PILOT_NODE$1_$2\""; }
BIN=${PILOT_BINARY_DIR:-$QASPA_HOME/node-bin/$(cat "$B/source.txt")}
binary() { # name: the verified node-bin copy of that binary, never one inside the Services bundle
    local dir root
    dir=$(realpath -e "$BIN") || { echo "no node-bin directory $BIN; run the PILOT.md node-bin step" >&2; return 1; }
    root=$(realpath -e "$B")
    case $dir/ in "$root"/*) echo "$BIN is inside the Services bundle $B; refused (PILOT.md §3)" >&2; return 1 ;; esac
    (cd "$dir" && sha256sum --strict --quiet -c SHA256SUMS) || { echo "$BIN does not match its SHA256SUMS" >&2; return 1; }
    echo "$dir/$1"
}

node_start() {
    local n=$1 extra=() kaspad
    case $n in
        2) extra=(--connect="$(var 1 P2P)") ;;
        3) extra=(--connect="$(var 1 P2P)" --connect="$(var 2 P2P)") ;;
    esac
    mkdir -p "$(var "$n" APPDIR)"
    kaspad=$(binary kaspad)
    start_service "node$n" "$QASPA_HOME" "$kaspad" --pq-devnet --utxoindex --enable-unsynced-mining \
        --disable-upnp --nodnsseed --appdir="$(var "$n" APPDIR)" --rpclisten="$(var "$n" RPC)" \
        --rpclisten-borsh="$(var "$n" BORSH)" --listen="$(var "$n" P2P)" --ram-scale="$PILOT_HARNESS_RAM_SCALE" \
        ${extra[@]+"${extra[@]}"}
    (NODE_RPC=$(var "$n" RPC); wait_until 120 "node $n gRPC on $NODE_RPC" node_dag)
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
    nodes-start) for n in 1 2 3; do node_start "$n"; done ;;
    nodes-stop)
        stop_service miner 30
        for n in 3 2 1; do stop_service "node$n" 120; done ;;
    wait-synced) wait_until "${2:?seconds}" "the three nodes on one DAG" synced ;;
    miner-start)
        miner=$(binary miner-agent)
        start_service miner "$QASPA_HOME" "$miner" \
            --node-url "grpc://$(var "$PILOT_MINER_NODE" RPC)" --payout-address "${2:?payout address}" \
            --threads "$PILOT_MINER_THREADS" --target-bps "$PILOT_MINER_TARGET_BPS" --stats-port 0 ;;
    miner-stop) stop_service miner 30 ;;
    kill-all)
        for f in "$RUN"/*.pid; do
            [ -f "$f" ] || continue
            kill -KILL -- "-$(cat "$f")" 2>/dev/null || kill -KILL "$(cat "$f")" 2>/dev/null || true
            echo "SIGKILL $(basename "$f" .pid) (pid file left in place, as after a power loss)"
        done ;;
    *) sed -n '2,15p' "$0" >&2; exit 2 ;;
esac

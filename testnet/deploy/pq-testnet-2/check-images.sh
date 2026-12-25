#!/usr/bin/env bash
# Runs the built node and miner images against each other for about a minute, then removes everything it created.
#
#   ./check-images.sh <full commit hash> <pq-testnet-2 payout address>
#
# It uses qaspa/kaspad:<hash> and qaspa/miner-agent:<hash>, its own Docker network and throwaway volumes. Nothing is
# connected to the real network. preflight.sh checks configuration and identity; this checks that the images work:
# 1. a node starts and the miner extends its chain with real proof of work;
# 2. a second node downloads the chain from the first and reports the same tip;
# 3. the first node stops cleanly and, restarted with no other node running, still has the same chain: it can only
#    come from its own database;
# 4. the second node returns, mining continues and both nodes agree again.
# Needs Docker and Node.js 22 or newer (its built-in WebSocket reads the nodes' JSON RPC).
set -euo pipefail
[ $# -eq 2 ] && [[ "$1" =~ ^[0-9a-f]{40}$ ]] || { echo "usage: $0 <full commit hash> <payout address>" >&2; exit 2; }
sha=$1 payout=$2
p=qaspa-image-check-$$
rpc1=${RPC_PORT_1:-38211} rpc2=${RPC_PORT_2:-38212}
subnet=${CHECK_SUBNET:-172.31.77}

say() { echo "[$(date +%T)] $*"; }
cleanup() {
    docker rm -f "$p-miner" "$p-node1" "$p-node2" >/dev/null 2>&1 || true
    docker volume rm "$p-data1" "$p-data2" >/dev/null 2>&1 || true
    docker network rm "$p" >/dev/null 2>&1 || true
}
trap cleanup EXIT
fail() {
    say "IMAGE_CHECK FAIL: $*" >&2
    for c in node1 node2 miner; do
        echo "--- $c" >&2
        docker logs --tail 15 "$p-$c" >&2 2>&1 || true
    done
    exit 1
}

# node_run <number> <rpc port on loopback> [kaspad options]
node_run() {
    local n=$1 port=$2
    shift 2
    docker run -d --name "$p-node$n" --network "$p" --ip "$subnet.1$n" --stop-timeout 180 \
        -p "127.0.0.1:$port:18210" -v "$p-data$n:/app/data" "qaspa/kaspad:$sha" \
        /app/kaspad --pq-testnet --archival --utxoindex --appdir=/app/data --nologfiles \
        --listen=0.0.0.0:16411 --rpclisten=0.0.0.0:16210 --rpclisten-json=0.0.0.0:18210 \
        --nodnsseed --disable-upnp "$@" >/dev/null
}
# "<blocks> <tip> <network>" of the node on this port; fails if it does not answer
dag() {
    node -e '
        const ws = new WebSocket("ws://127.0.0.1:" + process.argv[1]);
        setTimeout(() => process.exit(1), 4000);
        ws.onerror = () => process.exit(1);
        ws.onopen = () => ws.send(JSON.stringify({ id: 1, method: "getBlockDagInfo", params: {} }));
        ws.onmessage = (m) => {
            const d = JSON.parse(m.data).params;
            if (!d || !d.sink) process.exit(1);
            console.log(d.blockCount, d.sink, d.network);
            process.exit(0);
        };' "$1"
}
blocks() { local d; d=$(dag "$1") && echo "${d%% *}"; }
wait_rpc() {
    local _
    for _ in $(seq 60); do dag "$1" >/dev/null 2>&1 && return 0; sleep 1; done
    fail "no RPC answer on port $1"
}
# waits until the node on port $1 has more than $2 blocks
wait_more_than() {
    local _ n
    for _ in $(seq 90); do
        n=$(blocks "$1" 2>/dev/null) && [ "$n" -gt "$2" ] && return 0
        [ "$(docker inspect -f '{{.State.Running}}' "$p-miner")" = true ] || fail "the miner exited"
        sleep 1
    done
    fail "the chain on port $1 did not grow past $2 blocks"
}
# prints the common state once both nodes report the same one
same_state() {
    local _ a b
    for _ in $(seq 45); do
        a=$(dag "$rpc1" 2>/dev/null) && b=$(dag "$rpc2" 2>/dev/null) && [ "$a" = "$b" ] && { echo "$a"; return 0; }
        sleep 1
    done
    return 1
}

docker network create --subnet "$subnet.0/24" "$p" >/dev/null
node_run 1 "$rpc1" --enable-unsynced-mining
wait_rpc "$rpc1"
start=$(blocks "$rpc1")
# The miner takes the node's container name; it refuses an IP address.
docker run -d --init --name "$p-miner" --network "$p" -e MINING_MODE=solo -e NODE_GRPC_URL="grpc://$p-node1:16210" \
    -e PAYOUT_ADDRESS="$payout" -e THREADS="${MINER_THREADS:-2}" "qaspa/miner-agent:$sha" >/dev/null
wait_more_than "$rpc1" $((start + 10))
say "ok: mined from $start to $(blocks "$rpc1") blocks"

node_run 2 "$rpc2" --addpeer="$subnet.11:16411"
wait_rpc "$rpc2"
docker stop "$p-miner" >/dev/null
state=$(same_state) || fail "the nodes differ: '$(dag "$rpc1" || true)' and '$(dag "$rpc2" || true)'"
[ "${state%% *}" -gt $((start + 10)) ] || fail "the common chain is too short: $state"
say "ok: the second node has the same chain: $state"

# The second node stays down until the first has shown its chain, or it could hand a lost chain back.
docker stop "$p-node2" >/dev/null
docker stop "$p-node1" >/dev/null
for n in 1 2; do
    code=$(docker inspect -f '{{.State.ExitCode}}' "$p-node$n")
    [ "$code" = 0 ] || fail "node $n stopped with exit code $code"
done
docker start "$p-node1" >/dev/null
wait_rpc "$rpc1"
after=$(dag "$rpc1") || fail "the first node stopped answering after the restart"
[ "$after" = "$state" ] || fail "the first node lost its chain: '$state' became '$after'"
[ "$(docker inspect -f '{{.State.Running}}' "$p-node2")" = false ] || fail "the second node was running during the restart check"
say "ok: the first node kept its chain through a restart, with no peer"

docker start "$p-node2" >/dev/null
wait_rpc "$rpc2"
docker start "$p-miner" >/dev/null
wait_more_than "$rpc1" "${state%% *}"
docker stop "$p-miner" >/dev/null
final=$(same_state) || fail "the nodes differ after mining continued: '$(dag "$rpc1" || true)' and '$(dag "$rpc2" || true)'"
[ "${final%% *}" -gt "${state%% *}" ] || fail "the common chain did not grow: $final"
say "ok: mining continued and both nodes agree: $final"
echo "IMAGE_CHECK_PASS $sha"

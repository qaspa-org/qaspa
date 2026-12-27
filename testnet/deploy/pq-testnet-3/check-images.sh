#!/usr/bin/env bash
# Fresh non-routable namespace shared by two nodes, a probe and a solo miner.
set -euo pipefail
cd "$(dirname "$0")"
[[ $# -eq 1 && "$1" == "$(git rev-parse HEAD)" ]] || { echo "expected checkout SHA" >&2; exit 2; }
sha=$1
window=${BENCH_SECONDS:-2}
if [[ ! $window =~ ^[1-9][0-9]{0,3}$ ]] || (( window > 1800 )); then echo "bad benchmark window" >&2; exit 2; fi
read -r chain genesis < <(python3 -I -c 'import json
anchor = json.load(open("../../../testing/fixtures/pq_testnet3.json"))
print(anchor["chain_id"], anchor["genesis_hash"])')
./preflight.sh --mining
payout=$(sed -n 's/^PAYOUT_ADDRESS=//p' .env)
threads=$(sed -n 's/^MINER_THREADS=//p' .env)
prefix="qaspa-qual3-$(python3 -I -c 'import uuid; print(uuid.uuid4().hex)')"
node="qaspa/pq-testnet-3-kaspad:$sha"
miner="qaspa/pq-testnet-3-miner-agent:$sha"
cleanup() {
    docker rm -f "$prefix-miner" "$prefix-b" "$prefix-a" "$prefix-probe" >/dev/null 2>&1 || true
    docker volume rm "$prefix-data-a" "$prefix-data-b" >/dev/null 2>&1 || true
}
trap cleanup EXIT
fail() { echo "IMAGE_CHECK FAIL: $*" >&2; exit 1; }

# The test-only client cannot see the host's interfaces. Pull before launching any node.
docker pull node:22-alpine >/dev/null
client=$(docker image inspect -f '{{.Id}}' node:22-alpine)
echo "probe $client, miner threads $threads, host CPUs $(nproc)"
docker run -d --name "$prefix-probe" --network none --read-only \
    -v "$PWD/probe.mts:/probe.mts:ro" "$client" sleep 3600 >/dev/null
probe() {
    docker exec "$prefix-probe" node --disable-warning=ExperimentalWarning --experimental-strip-types /probe.mts "$1" "$2" "$payout" "$chain" "$genesis"
}
start_node() {
    local label=$1 port=$2
    shift 2
    docker run -d --name "$prefix-$label" --network "container:$prefix-probe" --stop-timeout 180 \
        --ulimit nofile=65536:65536 -v "$prefix-data-$label:/app/data" "$node" /app/kaspad \
        --pq-testnet-3 --archival --utxoindex --appdir=/app/data --nologfiles --nodnsseed --disable-upnp \
        --listen="127.0.0.1:2641$port" --rpclisten="127.0.0.1:2621$port" --rpclisten-json="127.0.0.1:2821$port" "$@" >/dev/null
}
wait_count() {
    local deadline=$((SECONDS + 180)) count
    while (( SECONDS < deadline )); do
        if count=$(probe "$1" count 2>/dev/null) && (( count >= $2 )); then echo "$count"; return; fi
        sleep 1
    done
    fail "timeout waiting for port $1 to reach $2 blocks"
}
common_state() {
    local deadline=$((SECONDS + 150)) a b
    while (( SECONDS < deadline )); do
        if a=$(probe 28213 state 2>/dev/null) && b=$(probe 28214 state 2>/dev/null) && [[ $a == "$b" ]]; then
            echo "$a"; return
        fi
        sleep 1
    done
    fail "sink, QuHash root or indexed payout differs"
}
stop_node() {
    docker stop "$prefix-$1" >/dev/null
    [[ $(docker inspect -f '{{.State.ExitCode}}' "$prefix-$1") == 0 ]] || fail "unclean stop of $1"
}

start_node a 3 --enable-unsynced-mining
start=$(wait_count 28213 0)
docker run -d --init --name "$prefix-miner" --network "container:$prefix-probe" \
    -e MINING_MODE=solo -e NODE_GRPC_URL=grpc://127.0.0.1:26213 -e "PAYOUT_ADDRESS=$payout" \
    -e "THREADS=$threads" -e STATS_HOST=127.0.0.1 -e STATS_PORT=9090 "$miner" >/dev/null
wait_count 28213 "$((start + 11))" >/dev/null
first=$(probe 9090 stats)
sleep "$window"
last=$(probe 9090 stats)
python3 -I - "$first" "$last" <<'PY'
import sys
h0, b0, t0 = map(int, sys.argv[1].split())
h1, b1, t1 = map(int, sys.argv[2].split())
if h1 <= h0 or b1 < b0 or t1 <= t0:
    sys.exit("invalid mining counters")
print(f"work hashes={h1-h0} elapsed_ms={t1-t0} blocks={b1-b0} hashes_per_second={(h1-h0)*1000/(t1-t0):.2f}")
PY
docker stop "$prefix-miner" >/dev/null
start_node b 4 --connect=127.0.0.1:26413
before=$(common_state)
echo "joined $before"
read -r blocks _ root _ _ <<<"$before"
(( blocks >= start + 11 )) || fail 'insufficient mined blocks'
stop_node b
stop_node a
docker start "$prefix-a" >/dev/null
wait_count 28213 "$blocks" >/dev/null
[[ $(docker inspect -f '{{.State.Running}}' "$prefix-b") == false ]] || fail 'peer running during restart'
[[ $(probe 28213 alone) == "$before" ]] || fail 'restart changed persisted state'
docker start "$prefix-b" >/dev/null
[[ $(common_state) == "$before" ]] || fail 'reconnect changed state'
docker start "$prefix-miner" >/dev/null
wait_count 28213 "$((blocks + 3))" >/dev/null
docker stop "$prefix-miner" >/dev/null
after=$(common_state)
read -r final _ next_root _ _ <<<"$after"
(( final >= blocks + 3 )) && [[ $next_root != "$root" ]] || fail 'no subsequent QuHash transition'
stop_node b
stop_node a
echo "IMAGE_CHECK_PASS pq-testnet-3 $sha $after"

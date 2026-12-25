#!/usr/bin/env bash
# Measures miner-agent hashrate on this host for 1, 2, 4, 8 and N threads (N = physical cores), or the thread
# counts given as arguments. Uses the images built for QASPA_SOURCE_SHA (.env).
#
# The miner mines against a throwaway pq-testnet-2 node started here: no peers, no DNS, database in tmpfs. Nothing
# reaches the real network, its difficulty or an archive. The rate is the difference of miner-agent's
# `hashes_computed` over a measuring window after a warm-up, so it does not depend on difficulty or on block luck.
# Blocks per second are reported only as a sanity check: the throwaway node's DAA moves the difficulty during the run.
#
#   ./bench-miner.sh                  # 1 2 4 8 N
#   ./bench-miner.sh 1 4 16           # chosen thread counts
#   WINDOW_SECONDS=600 SAMPLE_SECONDS=30 WARMUP_SECONDS=60 ./bench-miner.sh
#
# Stop this host's own miner first: two miners on one CPU measure neither. The host's node keeps running but takes
# some CPU; the result records whether it was running.
# Output: a CSV next to this script and a Markdown table on stdout.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
fail() { echo "BENCH FAIL: $*" >&2; exit 1; }

WINDOW_SECONDS=${WINDOW_SECONDS:-600}
SAMPLE_SECONDS=${SAMPLE_SECONDS:-30}
WARMUP_SECONDS=${WARMUP_SECONDS:-60}
for v in WINDOW_SECONDS SAMPLE_SECONDS WARMUP_SECONDS; do
    [[ "${!v}" =~ ^[1-9][0-9]*$ ]] || fail "$v must be a positive integer"
done
(( WINDOW_SECONDS >= SAMPLE_SECONDS )) || fail "WINDOW_SECONDS must be at least SAMPLE_SECONDS"
command -v curl >/dev/null || fail "curl is required"
command -v python3 >/dev/null || fail "python3 is required"

[ -f "$here/.env" ] || fail "no .env (copy .env.example)"
sha=$(sed -n 's/^QASPA_SOURCE_SHA=//p' "$here/.env")
[ -n "$sha" ] || fail "QASPA_SOURCE_SHA is empty in .env"
node_image="qaspa/kaspad:$sha"
miner_image="qaspa/miner-agent:$sha"
for image in "$node_image" "$miner_image"; do
    docker image inspect "$image" >/dev/null 2>&1 || fail "image $image not built (docker compose --profile mining build)"
done
if [ "$(docker inspect -f '{{.State.Running}}' qaspa-pq-testnet-miner 2>/dev/null || true)" = true ]; then
    fail "this host's miner is running (docker compose stop miner)"
fi
host_node=$(docker inspect -f '{{.State.Running}}' qaspa-pq-testnet-node 2>/dev/null) || host_node=false

arch=$(docker image inspect -f '{{.Os}}/{{.Architecture}}' "$miner_image")
if [ -r /proc/cpuinfo ]; then
    cpu=$(sed -n 's/^model name[[:space:]]*:[[:space:]]*//p' /proc/cpuinfo | head -1)
    [ -n "$cpu" ] || cpu=$(sed -n 's/^\(CPU part\|Hardware\)[[:space:]]*:[[:space:]]*//p' /proc/cpuinfo | head -1)
    logical=$(nproc)
    physical=$(lscpu -p=Core,Socket 2>/dev/null | grep -v '^#' | sort -u | wc -l | tr -d ' ')
else
    cpu=$(sysctl -n machdep.cpu.brand_string 2>/dev/null || echo unknown)
    logical=$(sysctl -n hw.logicalcpu 2>/dev/null || echo 0)
    physical=$(sysctl -n hw.physicalcpu 2>/dev/null || echo 0)
fi
[[ "$physical" =~ ^[1-9][0-9]*$ ]] || physical=$logical
[[ "$physical" =~ ^[1-9][0-9]*$ ]] || fail "cannot determine the core count"

if [ $# -gt 0 ]; then
    threads=("$@")
else
    threads=()
    for t in 1 2 4 8 "$physical"; do
        (( t <= physical )) && [[ " ${threads[*]-} " != *" $t "* ]] && threads+=("$t")
    done
fi
for t in "${threads[@]}"; do
    [[ "$t" =~ ^[1-9][0-9]*$ ]] && (( t <= 255 )) || fail "thread count '$t' must be 1..255"
done

run_id="qbench-$$"
net="$run_id-net"
node="$run_id-node"
cleanup() {
    docker ps -aq --filter "name=^$run_id-" | xargs -r docker rm -f >/dev/null 2>&1 || true
    docker network rm "$net" >/dev/null 2>&1 || true
}
trap cleanup EXIT

docker network create "$net" >/dev/null
# Throwaway node: P2P on the container's loopback with no peers, RPC on the bench network for the miner only.
docker run -d --name "$node" --network "$net" \
    --tmpfs /app/data:rw,size=4g,uid=65532,gid=65532 \
    "$node_image" /app/kaspad --pq-testnet --appdir=/app/data --nologfiles \
    --listen=127.0.0.1:16411 --rpclisten=0.0.0.0:16210 --nodnsseed --disable-upnp --outpeers=0 \
    --enable-unsynced-mining >/dev/null
sleep 5
[ "$(docker inspect -f '{{.State.Running}}' "$node")" = true ] || { docker logs "$node" >&2; fail "bench node did not start"; }

# A covered-format address from the shared fixture: the rewards of a throwaway chain are never spent.
payout=qaspa-test21qvqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqh7dmz3

stamp=$(date -u +%Y%m%dT%H%M%SZ)
csv="$here/bench-miner-${sha:0:12}-$(hostname -s)-$stamp.csv"
echo "sha,arch,cpu,physical_cores,logical_cpus,host_node_running,threads,window_s,hashes,hashes_per_s,min_sample_hps,max_sample_hps,blocks,blocks_per_s" >"$csv"

stats() { curl -fsS --max-time 5 "http://127.0.0.1:$1/stats"; }
now_s() { python3 -I -c 'import time; print(f"{time.time():.3f}")'; }
field() { python3 -I -c 'import json,sys; print(json.load(sys.stdin)[sys.argv[1]])' "$1"; }

echo "bench: $cpu, $physical physical / $logical logical, $arch, source $sha"
echo "bench: warm-up ${WARMUP_SECONDS}s, window ${WINDOW_SECONDS}s, sample ${SAMPLE_SECONDS}s; threads ${threads[*]}"
for t in "${threads[@]}"; do
    miner="$run_id-miner-$t"
    docker run -d --name "$miner" --network "$net" --init -p 127.0.0.1::9090 \
        -e MINING_MODE=solo -e NODE_GRPC_URL="grpc://$node:16210" -e PAYOUT_ADDRESS="$payout" \
        -e THREADS="$t" -e STATS_HOST=0.0.0.0 -e STATS_PORT=9090 -e RUST_LOG=warn \
        "$miner_image" >/dev/null
    port=$(docker port "$miner" 9090/tcp | head -1 | sed 's/.*://')
    sleep "$WARMUP_SECONDS"
    [ "$(docker inspect -f '{{.State.Running}}' "$miner")" = true ] || { docker logs "$miner" >&2; fail "miner ($t threads) exited"; }

    first=$(stats "$port"); t0=$(now_s)
    h_prev=$(field hashes_computed <<<"$first"); h0=$h_prev; b0=$(field blocks_found <<<"$first"); tp=$t0
    rates=()
    end=$(( $(date +%s) + WINDOW_SECONDS ))
    while (( $(date +%s) < end )); do
        sleep "$SAMPLE_SECONDS"
        s=$(stats "$port"); now=$(now_s)
        h=$(field hashes_computed <<<"$s")
        rates+=("$(python3 -I -c 'import sys; a,b,c,d=map(float,sys.argv[1:]); print((b-a)/(d-c))' "$h_prev" "$h" "$tp" "$now")")
        h_prev=$h; tp=$now; last=$s
    done
    h1=$(field hashes_computed <<<"$last"); b1=$(field blocks_found <<<"$last")
    docker rm -f "$miner" >/dev/null
    python3 -I - "$csv" "$sha" "$arch" "$cpu" "$physical" "$logical" "$host_node" "$t" "$t0" "$tp" "$h0" "$h1" "$b0" "$b1" "${rates[@]}" <<'PY'
import csv, sys
(path, sha, arch, cpu, physical, logical, host_node, threads, t0, t1, h0, h1, b0, b1), rates = sys.argv[1:15], [float(r) for r in sys.argv[15:]]
window = float(t1) - float(t0)
hashes = int(h1) - int(h0)
blocks = int(b1) - int(b0)
row = [sha, arch, cpu, physical, logical, host_node, threads, f"{window:.0f}", hashes, f"{hashes / window:.0f}",
       f"{min(rates):.0f}", f"{max(rates):.0f}", blocks, f"{blocks / window:.3f}"]
with open(path, "a", newline="") as f:
    csv.writer(f).writerow(row)
print(f"bench: {threads:>3} threads  {hashes / window / 1e6:8.3f} MH/s  (samples {min(rates) / 1e6:.3f}..{max(rates) / 1e6:.3f})  "
      f"{blocks / window:.2f} blocks/s")
PY
done

echo
python3 -I - "$csv" <<'PY'
import csv, sys
rows = list(csv.DictReader(open(sys.argv[1])))
r0 = rows[0]
print(f"Source `{r0['sha']}`, {r0['arch']}, {r0['cpu']}, {r0['physical_cores']} physical / {r0['logical_cpus']} logical cores, "
      f"host node running: {r0['host_node_running']}")
print()
print("| Threads | MH/s | Per thread, MH/s | Sample spread, MH/s | Blocks/s (throwaway node) |")
print("|---:|---:|---:|---|---:|")
for r in rows:
    hps = float(r["hashes_per_s"])
    print(f"| {r['threads']} | {hps / 1e6:.3f} | {hps / 1e6 / int(r['threads']):.3f} | "
          f"{float(r['min_sample_hps']) / 1e6:.3f}..{float(r['max_sample_hps']) / 1e6:.3f} | {r['blocks_per_s']} |")
PY
echo
echo "bench: CSV $csv"

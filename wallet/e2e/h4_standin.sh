#!/usr/bin/env bash
# REHEARSAL ONLY, NOT H4: exercises h4.sh end to end on this repository's own disposable pq-devnet-1 node, with a
# STAND-IN for Mining's H3 receipt (a reward mined here to the H2 payout address). H4 itself needs Mining's real H3.
#
# Starts a node, mines to the H2 payout address until one reward exists, writes an H3-shaped receipt from the node's
# own view, then keeps a miner running to a public corpus address (key 5 of testing/fixtures/pq_payment_v1.json, not
# the wallet's) so the chain progresses without paying the wallet, and runs h4.sh with H4_LABEL=STAND-IN.
#
# Needs: KASPAD_BIN, MINER_BIN, CLI_LINUX_BIN, OBSERVER_PYTHON, Docker with linux/amd64.
set -euo pipefail
: "${KASPAD_BIN:?}" "${MINER_BIN:?}" "${CLI_LINUX_BIN:?}" "${OBSERVER_PYTHON:?}"
here="$(cd "$(dirname "$0")" && pwd)"
RPC_PORT=${RPC_PORT:-26910}; BORSH_PORT=${BORSH_PORT:-27910}; P2P_PORT=${P2P_PORT:-26911}
work="$(mktemp -d)"
pids=()
trap 'for p in "${pids[@]}"; do kill "$p" 2>/dev/null || true; done' EXIT
observe() { "$OBSERVER_PYTHON" "$here/observe.py" "127.0.0.1:$RPC_PORT" "$@"; }
PAYOUT=$("$OBSERVER_PYTHON" -c 'import json; print(json.load(open("'"$here"'/h2/wallet_h2_payout.json"))["payout_address"])')
OTHER=$("$OBSERVER_PYTHON" -c 'import json; print(json.load(open("'"$here"'/../../testing/fixtures/pq_payment_v1.json"))["keys"][5]["address"])')

"$KASPAD_BIN" --pq-devnet --utxoindex --enable-unsynced-mining --nologfiles --disable-upnp --nodnsseed \
    --appdir="$work/node" --rpclisten=127.0.0.1:$RPC_PORT --rpclisten-borsh=127.0.0.1:$BORSH_PORT \
    --listen=127.0.0.1:$P2P_PORT >"$work/node.log" 2>&1 &
pids+=($!)
for _ in $(seq 60); do observe dag >/dev/null 2>&1 && break; sleep 1; done

echo "== STAND-IN H3: mining to the H2 payout $PAYOUT"
"$MINER_BIN" --node-url "grpc://127.0.0.1:$RPC_PORT" --payout-address "$PAYOUT" --threads 2 --target-bps 1 \
    --stats-port 0 >"$work/miner.log" 2>&1 &
m=$!
for _ in $(seq 120); do [ "$(observe utxos "$PAYOUT" | "$OBSERVER_PYTHON" -c 'import json,sys; print(len(json.load(sys.stdin)))')" -ge 3 ] && break; sleep 2; done
kill "$m"; wait "$m" 2>/dev/null || true
# the chain keeps moving, but rewards now go elsewhere
"$MINER_BIN" --node-url "grpc://127.0.0.1:$RPC_PORT" --payout-address "$OTHER" --threads 2 --target-bps 1 \
    --stats-port 0 >>"$work/miner.log" 2>&1 &
pids+=($!)

"$OBSERVER_PYTHON" - "$work/h3-standin.json" "$PAYOUT" "$RPC_PORT" "$BORSH_PORT" "$here/observe.py" <<'PY'
import json, subprocess, sys
out, payout, rpc, borsh, observe = sys.argv[1:]
utxos = json.loads(subprocess.check_output([sys.executable, observe, f"127.0.0.1:{rpc}", "utxos", payout]))
outpoint, (amount, daa, coinbase) = max(utxos.items(), key=lambda kv: kv[1][1])  # the newest reward
assert coinbase
json.dump({
    "STAND_IN": "rehearsal receipt built from this repository's own node; NOT Mining's H3",
    "node": {"grpc": f"127.0.0.1:{rpc}", "wrpc_borsh": f"ws://host.docker.internal:{borsh}"},
    "identity": {"chain_id": "3962d65b2902aa871b0bafee60a579b2e9bc1b2c1736d93ecb46fd72cf494f9d",
                 "genesis": "1975a83480fb493e8dc0af0a3aea4d9855e59c3269910c9faef6db1d08986cf8"},
    "payout_address": payout,
    "reward": {"outpoint": outpoint, "amount": amount, "block_daa_score": daa},
    "maturity": {"coinbase_maturity_daa": 10},
}, open(out, "w"), indent=2)
PY
cat "$work/h3-standin.json"
H4_LABEL=STAND-IN "$here/h4.sh" "$work/h3-standin.json"

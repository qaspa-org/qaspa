#!/usr/bin/env bash
# PQ root wallet E2E (docs/product/execution/PQ_ROOT_WALLET_PLAN.md A9) on a real pq-devnet-1 node through the
# supported CLI path: an empty wallet gets a 24-word root (no address before confirmation), mined rewards reach its
# derived payout, the words alone recover the root over its whole range into a new wallet whose balance equals the
# node's, and after the explicit reuse acknowledgement that wallet pays with change to its recovery change address.
# Every amount is checked against the node by observe.py. The root is a disposable test root (candidate derivation
# v1): its words stay in the work directory, never in a transcript or an artifact.
#
# Needs: KASPAD_BIN, MINER_BIN (host builds), CLI_LINUX_BIN (linux/amd64 kaspa-cli), OBSERVER_PYTHON, Docker.
set -euo pipefail
unset PYTHONOPTIMIZE
: "${KASPAD_BIN:?}" "${MINER_BIN:?}" "${CLI_LINUX_BIN:?}" "${OBSERVER_PYTHON:?}"
here="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=lib.sh
source "$here/lib.sh"
wallet_select_profile pq-devnet-1
RPC_PORT=${RPC_PORT:-26910}
BORSH_PORT=${BORSH_PORT:-27910}
P2P_PORT=${P2P_PORT:-26911}
PW=${WALLET_E2E_PASSWORD:-disposable-e2e-password}
work="$(mktemp -d)"
ctr="qaspa-wallet-root-$$"
pids=()
cleanup() {
    local status=$?
    if [ "$status" -ne 0 ] && [ -f "$work/node.log" ]; then
        echo "== node log tail (diagnostic)"
        tail -n 80 "$work/node.log" || true
    fi
    for p in "${pids[@]}"; do kill "$p" 2>/dev/null || true; done
    docker rm -f "$ctr" >/dev/null 2>&1 || true
    exit "$status"
}
trap cleanup EXIT
NODE_GRPC="127.0.0.1:$RPC_PORT"

echo "== work $work; profile $WALLET_PROFILE; candidate root derivation v1"
"$KASPAD_BIN" "$WALLET_NODE_FLAG" --utxoindex --enable-unsynced-mining --nologfiles --disable-upnp --nodnsseed \
    --appdir="$work/node" --rpclisten=127.0.0.1:$RPC_PORT --rpclisten-borsh=127.0.0.1:$BORSH_PORT \
    --listen=127.0.0.1:$P2P_PORT >>"$work/node.log" 2>&1 &
pids+=($!)
for _ in $(seq 60); do observe dag >/dev/null 2>&1 && break; sleep 1; done
observe dag >/dev/null || fail "node did not start"
start_cli_container
NODE_URL="ws://host.docker.internal:$BORSH_PORT"
mine() { # seconds to the given payout address
    "$MINER_BIN" --node-url "grpc://127.0.0.1:$RPC_PORT" --payout-address "$1" --threads 2 --target-bps 1 \
        --stats-port 0 >>"$work/miner.log" 2>&1 &
    local miner=$!
    sleep "$2"
    kill "$miner"; wait "$miner" 2>/dev/null || true
    sleep 2
}
export SESSION_WORDS_FILE=/work/root-words.txt   # the container path of "$work/root-words.txt"
ADDR="$WALLET_ADDRESS_PREFIX[0-9a-z]+"

echo "== alice: an empty wallet gets a root; no address exists before confirmation"
session r1 alice "$NODE_URL" \
    "pq create alice" "created wallet" \
    "pq root create" "no address exists yet" \
    "pq payout" "not confirmed"
[ -s "$work/root-words.txt" ] || fail "the 24 words were not shown"
"$OBSERVER_PYTHON" - "$work/root-words.txt" "$work/r1.out" <<'PY' || fail "a recovery word reached the transcript"
import sys
words = open(sys.argv[1]).read().split()
assert len(words) == 24
text = open(sys.argv[2]).read()
assert text.count("<redacted>") == 24
assert all(f". {w}\n" not in text and f". {w}\"" not in text for w in words)
PY

echo "== alice: confirm the words (hidden prompt); payout and receive are derived"
session r2 alice "$NODE_URL" \
    "pq open alice" "opened alice" \
    "pq root confirm test: disposable words file in CI" "root confirmed" \
    "pq payout" "^($ADDR)" \
    "pq receive later" "^($ADDR)"
PAYOUT=$(grab r2 "^($ADDR)")
DEST=$("$OBSERVER_PYTHON" -c 'import json,re,sys
found = [m for l in open(sys.argv[1]) for m in re.findall(r"^(" + sys.argv[2] + ")$", json.loads(l)["output"], re.M)]
print(found[1])' "$work/r2.out" "$ADDR")
[ "$PAYOUT" != "$DEST" ] || fail "payout and receive must be different slots"

echo "== mine to the root payout; rewards mature"
mine "$PAYOUT" 25
session r3 alice "$NODE_URL" "pq open alice" "opened alice" "pq keys list" "confirmed; ordinary slots issued 2" \
    "pq balance" "^balance total="
balance_matches_node r3

echo "== words only: a new empty wallet recovers the root over its whole range"
session r4 carol "$NODE_URL" \
    "pq create carol" "created wallet" \
    "pq root restore" "2048 slots retained" \
    "pq keys list" "recovery mode" \
    "pq balance" "^balance total="
balance_matches_node r4
"$OBSERVER_PYTHON" - "$work/r3.out" "$work/r4.out" <<'PY' || fail "the recovered balance differs from the original wallet's"
import json, re, sys
total = lambda path: re.search(r"^balance total=(\d+)", "\n".join(json.loads(l)["output"] for l in open(path)), re.M)[1]
assert total(sys.argv[1]) == total(sys.argv[2]) != "0", (total(sys.argv[1]), total(sys.argv[2]))
PY

echo "== recovery: no payment before the reuse acknowledgement, then a payment with change to recovery slot 1"
session r5 carol "$NODE_URL" \
    "pq open carol" "opened carol" \
    "pq send $DEST 123456789 1000000" "pq root confirm" \
    "pq root confirm test: recovery reuse acknowledged" "recovery confirmed" \
    "pq send $DEST 123456789 1000000" "^operation $ID [a-z]"
P1_ID=$(grab r5 "^operation ($ID) [a-z]")
mine "$PAYOUT" 8
session r6 carol "$NODE_URL" "pq open carol" "opened carol" "pq status $P1_ID" "^operation $P1_ID accepted" \
    "pq keys list" "recovery mode"
CHANGE=$(grab r6 "^\s*batch \d+ Change ($ADDR) ")
"$OBSERVER_PYTHON" - "$(observe utxos "$DEST")" "$(observe utxos "$CHANGE")" <<'PY' || fail "the node does not hold the payment and its change"
import json, sys
dest, change = (json.loads(v) for v in sys.argv[1:])
assert any(v[0] == 123456789 and not v[2] for v in dest.values()), dest
assert change and all(not v[2] for v in change.values()), change
PY
echo "== PQ_ROOT_WALLET_PASS: root created and confirmed, rewards to its payout, words-only recovery over 2048 slots with the node's balance, reuse acknowledged, payment $P1_ID with change to recovery slot 1 accepted"

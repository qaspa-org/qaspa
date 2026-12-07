#!/usr/bin/env bash
# Wallet Stage B funded scenario through the supported CLI path (`kaspa-cli pq ...`) on a real pq-devnet-1 node:
# keys + verified backup -> covered payout -> mined rewards mature -> pay with change -> lost submission and process
# kill between the durable marker and the RPC -> resume with the original bytes -> restore the earlier backup into a
# clean profile -> discover the recovered funds -> spend them. Every amount is checked against the node over gRPC by
# observe.py, which shares no code with the wallet.
#
# Funding: by default this script runs its own miner to the wallet's payout address (a REHEARSAL, not H4). H4 uses
# Mining's H3 receipt for the reward instead; see the Wallet PR.
#
# Needs: KASPAD_BIN, MINER_BIN (host builds), CLI_LINUX_BIN (linux/amd64 kaspa-cli: compact PQ signing is Linux x86_64
# only), OBSERVER_PYTHON (Python with grpcio/protobuf for services/indexer/kaspad), Docker with linux/amd64.
set -euo pipefail
: "${KASPAD_BIN:?}" "${MINER_BIN:?}" "${CLI_LINUX_BIN:?}" "${OBSERVER_PYTHON:?}"
here="$(cd "$(dirname "$0")" && pwd)"
RPC_PORT=${RPC_PORT:-26810}
BORSH_PORT=${BORSH_PORT:-27810}
P2P_PORT=${P2P_PORT:-26811}
PROXY_PORT=${PROXY_PORT:-27899}
PW=${WALLET_E2E_PASSWORD:-disposable-e2e-password}
work="$(mktemp -d)"
ctr="qaspa-wallet-e2e-$$"
pids=()
cleanup() {
    for p in "${pids[@]}"; do kill "$p" 2>/dev/null || true; done
    docker rm -f "$ctr" >/dev/null 2>&1 || true
}
trap cleanup EXIT
fail() { echo "FAIL: $*"; exit 1; }
observe() { "$OBSERVER_PYTHON" "$here/observe.py" "127.0.0.1:$RPC_PORT" "$@"; }

echo "== work $work"
"$KASPAD_BIN" --pq-devnet --utxoindex --enable-unsynced-mining --nologfiles --disable-upnp --nodnsseed \
    --appdir="$work/node" --rpclisten=127.0.0.1:$RPC_PORT --rpclisten-borsh=127.0.0.1:$BORSH_PORT \
    --listen=127.0.0.1:$P2P_PORT >"$work/node.log" 2>&1 &
pids+=($!)
for _ in $(seq 60); do observe dag >/dev/null 2>&1 && break; sleep 1; done
observe dag >/dev/null || fail "node did not start"

mkdir -p "$work/cli" "$work/offline"
cp "$CLI_LINUX_BIN" "$work/cli/kaspa-cli"
docker run -d --platform linux/amd64 --name "$ctr" -v "$work:/work" -v "$here:/drv:ro" rust:1-bookworm sleep infinity >/dev/null

NODE_URL="ws://host.docker.internal:$BORSH_PORT"
PROXY_URL="ws://host.docker.internal:$PROXY_PORT"

# session <name> <home> <url> <command> <expect> [<command> <expect>]...: one fresh kaspa-cli process
session() {
    local name=$1 home=$2 url=$3; shift 3
    "$OBSERVER_PYTHON" - "$work/$name.json" "$url" "$@" <<'PY'
import json, sys
out, url, rest = sys.argv[1], sys.argv[2], sys.argv[3:]
steps = [["network devnet", "Setting network id"], [f"connect {url}", r"Connected to"]]
steps += [[rest[i], rest[i + 1]] for i in range(0, len(rest), 2)]
json.dump(steps, open(out, "w"))
PY
    docker exec "$ctr" python3 /drv/cli_session.py /work/cli/kaspa-cli "/work/$home" "$PW" "/work/$name.json" \
        >"$work/$name.out" 2>&1 || { [ -n "${KILLED_SESSION:-}" ] && return 0; cat "$work/$name.out"; fail "session $name"; }
    echo "   session $name ok"
}
# grab <session> <regex with one group>: the first match in a session's output
grab() { "$OBSERVER_PYTHON" -c 'import json,re,sys
for l in open(sys.argv[1]):
    m = re.search(sys.argv[2], json.loads(l)["output"], re.M)
    if m: print(m.group(1)); break
else: sys.exit("no match")' "$work/$1.out" "$2"; }

mine() { # seconds
    "$MINER_BIN" --node-url "grpc://127.0.0.1:$RPC_PORT" --payout-address "$PAYOUT" --threads 2 --target-bps 1 \
        --stats-port 0 >>"$work/miner.log" 2>&1 &
    local m=$!
    sleep "$1"
    kill "$m"; wait "$m" 2>/dev/null || true
    sleep 2
}

op_state() { grab "$1" "operation $2 ([a-z]+)"; }
ID='[0-9a-f]{16}-[0-9]+'

# balance_matches_node <session>: the session ran `pq keys list` and `pq balance`; the wallet's UTXOs for every key it
# lists equal the node's (miner stopped)
balance_matches_node() {
    "$OBSERVER_PYTHON" - "$work/$1.out" "$here/observe.py" "127.0.0.1:$RPC_PORT" <<'PY' || fail "balance of $1 differs from the node"
import json, re, subprocess, sys
out = "\n".join(json.loads(l)["output"] for l in open(sys.argv[1]))
addresses = sorted(set(re.findall(r"(qaspa-dev1[0-9a-z]+) (?:fresh|retired|allocated to \S+)$", out, re.M)))
assert addresses, "no keys listed"
node = json.loads(subprocess.check_output([sys.executable, sys.argv[2], sys.argv[3], "utxos", *addresses]))
wallet = {f"{m[0]}:{m[1]}": int(m[2]) for m in re.findall(r"^utxo (\w+):(\d+) (\d+) ", out, re.M)}
assert wallet and wallet == {k: v[0] for k, v in node.items()}, (wallet, node)
print(f"   wallet = node: {len(wallet)} outputs, {sum(wallet.values())} sompi over {len(addresses)} keys")
PY
}

echo "== alice: wallet, batch 0 (2 receive, 2 change, 1 payout), backup exported"
session a1 alice "$NODE_URL" \
    "pq create alice" "created wallet" \
    "pq keys generate 2 2 1" "batch 0 generated" \
    "pq backup export /work/alice-b0.wallet" "sha256 [0-9a-f]{64}"
SHA_A=$(grab a1 'sha256 ([0-9a-f]{64})')
cp "$work/alice-b0.wallet" "$work/offline/alice-b0.wallet"   # the copy kept off the working profile

echo "== alice: verify the backup read back, custody, covered payout address"
session a2 alice "$NODE_URL" \
    "pq open alice" "opened alice" \
    "pq payout" "No covered Payout payment key" \
    "pq backup verify 0 /work/offline/alice-b0.wallet" "restores exactly" \
    "pq backup custody 0 $SHA_A test: disposable copy in a separate offline directory" "batch 0 covered" \
    "pq payout" "^(qaspa-dev1[0-9a-z]+)"
PAYOUT=$(grab a2 '^(qaspa-dev1[0-9a-z]+)')
echo "   covered payout $PAYOUT"

echo "== mine to the payout address; rewards mature (coinbase maturity 10 DAA)"
mine 25

echo "== bob: wallet, covered receive address"
session b1 bob "$NODE_URL" \
    "pq create bob" "created wallet" \
    "pq keys generate 2 1 0" "batch 0 generated" \
    "pq backup export /work/bob-b0.wallet" "sha256 [0-9a-f]{64}"
SHA_B=$(grab b1 'sha256 ([0-9a-f]{64})')
session b2 bob "$NODE_URL" \
    "pq open bob" "opened bob" \
    "pq backup verify 0 /work/bob-b0.wallet" "restores exactly" \
    "pq backup custody 0 $SHA_B test: disposable" "batch 0 covered" \
    "pq receive r1" "^(qaspa-dev1[0-9a-z]+)"
BOB=$(grab b2 '^(qaspa-dev1[0-9a-z]+)')

echo "== alice: balance equals the node's view"
session a3 alice "$NODE_URL" "pq open alice" "opened alice" "pq keys list" "batch 0" "pq balance" "^balance total="
balance_matches_node a3

echo "== maturity: coinbase outputs inside the maturity window (10 DAA) are not spendable"
"$OBSERVER_PYTHON" - "$work/a3.out" "$(observe dag)" <<'PY' >"$work/over" || fail "wallet maturity differs from the consensus rule"
import json, re, sys
out = "\n".join(json.loads(l)["output"] for l in open(sys.argv[1]))
virtual = json.loads(sys.argv[2])["virtual_daa"]
utxos = re.findall(r"^utxo \w+:\d+ (\d+) \S+ daa=(\d+) ?(\S*)", out, re.M)
immature = [u for u in utxos if "immature" in u[2]]
assert immature, "expected rewards still inside the maturity window"
for amount, daa, flags in utxos:  # every output here is a coinbase reward
    assert ("immature" in flags) == (int(daa) + 10 > virtual), (amount, daa, flags, virtual)
total, spendable = map(int, re.search(r"^balance total=(\d+) spendable=(\d+)", out, re.M).groups())
assert spendable == sum(int(a) for a, _, f in utxos if "immature" not in f) and spendable < total
print(spendable + 1)
PY
session a3c alice "$NODE_URL" "pq open alice" "opened alice" "pq send $BOB $(cat "$work/over") 1000000" "Insufficient funds"
session a3d alice "$NODE_URL" "pq open alice" "opened alice" "pq status" "opened|operation|\\$"
grep -q 'operation ' "$work/a3d.out" && fail "a refused send left an operation behind"
echo "   a send needing immature rewards was refused; spendable = mature rewards only"

echo "== alice: pay bob 1234567891 sompi with change"
session a4 alice "$NODE_URL" "pq open alice" "opened alice" "pq send $BOB 1234567891 1000000" "^operation $ID [a-z]"
P1_ID=$(grab a4 "^operation ($ID) submitted")
P1=$(grab a4 'submitted: txid=(\w+)')
mine 8
session a4b alice "$NODE_URL" "pq open alice" "opened alice" "pq status $P1_ID" "^operation $ID [a-z]"
[ "$(op_state a4b "$P1_ID")" = "accepted" ] || fail "p1 not accepted"
P1_FEE=$(grab a4b 'accepted .*: .* fee=(\d+)')
P1_CHANGE=$(grab a4b 'accepted .*: .* change=(\d+)')
observe utxos "$BOB" >"$work/bob-after-p1.json"
"$OBSERVER_PYTHON" - "$work/bob-after-p1.json" "$P1" <<'PY' || fail "bob's node view after p1"
import json, sys
u = json.load(open(sys.argv[1]))
assert u == {f"{sys.argv[2]}:0": [1234567891, u[f"{sys.argv[2]}:0"][1], False]}, u
PY
echo "   p1 $P1_ID ($P1) accepted: bob has exactly 1234567891, fee $P1_FEE, change $P1_CHANGE"

echo "== lost submission: the CLI commits the possibly-submitted marker, its submission frame is held by a proxy and"
echo "   never reaches the node, and the CLI process is killed"
rm -f "$work/held"
"$OBSERVER_PYTHON" "$here/hold_proxy.py" "$PROXY_PORT" "127.0.0.1:$BORSH_PORT" 3000 "$work/held" 2>/dev/null &
proxy=$!; pids+=($proxy)
sleep 1
( KILLED_SESSION=1 session a5 alice "$PROXY_URL" "pq open alice" "opened alice" "pq send $BOB 200000000 1000000" "never" ) &
held_session=$!
for _ in $(seq 120); do [ -f "$work/held" ] && break; sleep 1; done
[ -f "$work/held" ] || fail "the submission never reached the proxy"
docker exec "$ctr" pkill -9 -f /work/cli/kaspa-cli || true
wait "$held_session" 2>/dev/null || true
kill "$proxy" 2>/dev/null || true
wait "$proxy" 2>/dev/null || true

echo "== after restart: the operation is possibly submitted; a new send with the same intent is refused"
session a6 alice "$NODE_URL" "pq open alice" "opened alice" "pq status" "possibly submitted" \
    "pq send $BOB 200000000 1000000" "unresolved payment $ID"
P2_ID=$(grab a6 "^operation ($ID) possibly submitted")
P2=$(grab a6 'possibly submitted [^:]*: txid=(\w+)')
P2_HASH=$(grab a6 'possibly submitted .*full_hash=(\w+)')
P2_WITNESS=$(grab a6 'possibly submitted .*witness_sha256=(\w+)')
[ "$(observe mempool "$P2" | "$OBSERVER_PYTHON" -c 'import json,sys; print(json.load(sys.stdin)["found"])')" = "False" ] \
    || fail "p2 reached the node although its submission was held"
echo "   p2 $P2_ID ($P2) saved as possibly submitted, never reached the node; a second payment was refused"

echo "== resume p2: the original bytes, never re-signed; the node holds exactly the saved witnesses"
session a7 alice "$NODE_URL" "pq open alice" "opened alice" "pq resume $P2_ID" "^operation $ID [a-z]"
[ "$(grab a7 'txid=(\w+)')" = "$P2" ] || fail "resume changed the txid"
[ "$(grab a7 'full_hash=(\w+)')" = "$P2_HASH" ] || fail "resume changed the signed bytes"
observe mempool "$P2" | "$OBSERVER_PYTHON" -c '
import hashlib, json, sys
m = json.load(sys.stdin)
assert m["found"], "p2 is not in the node mempool"
h = hashlib.sha256(b"".join(bytes.fromhex(s) for s in m["signature_scripts"])).hexdigest()
assert h == sys.argv[1], (h, sys.argv[1])' "$P2_WITNESS" || fail "the node holds other witnesses than the saved bytes"
mine 8
session a8 alice "$NODE_URL" "pq open alice" "opened alice" "pq status $P2_ID" "^operation $ID [a-z]"
[ "$(op_state a8 "$P2_ID")" = "accepted" ] || fail "p2 not accepted"

echo "== restore: remove alice's profile, restore the batch-0 backup (made before any allocation) into a clean profile"
rm -rf "$work/alice"
session r1 alice2 "$NODE_URL" \
    "pq restore /work/offline/alice-b0.wallet" "restored alice" \
    "pq keys list" "batch 0" \
    "pq balance" "^balance total=" \
    "pq resume $P1_ID" "no payment operation" \
    "pq send $BOB 300000000 1000000" "No covered Change payment key"
grep -q 'allocated to' "$work/r1.out" && fail "the backup predates every allocation"
[ "$(grep -o 'qaspa-dev1[0-9a-z]* retired' "$work/r1.out" | sort -u | wc -l | tr -d ' ')" = 5 ] || fail "restore must retire all 5 keys"
balance_matches_node r1

echo "== spend recovered funds: a new covered batch for change, then pay bob"
session r2 alice2 "$NODE_URL" "pq open alice" "opened alice" "pq keys generate 1 2 0" "batch 1 generated" \
    "pq backup export /work/alice-b1.wallet" "sha256 [0-9a-f]{64}"
SHA_A1=$(grab r2 'sha256 ([0-9a-f]{64})')
cp "$work/alice-b1.wallet" "$work/offline/"
session r3 alice2 "$NODE_URL" "pq open alice" "opened alice" \
    "pq backup verify 1 /work/offline/alice-b1.wallet" "restores exactly" \
    "pq backup custody 1 $SHA_A1 test: disposable copy in a separate offline directory" "batch 1 covered" \
    "pq send $BOB 300000000 1000000" "^operation $ID [a-z]"
P3_ID=$(grab r3 "^operation ($ID) submitted")
P3=$(grab r3 'submitted: txid=(\w+)')
mine 8
session r4 alice2 "$NODE_URL" "pq open alice" "opened alice" "pq status $P3_ID" "^operation $ID [a-z]"
[ "$(op_state r4 "$P3_ID")" = "accepted" ] || fail "p3 not accepted"
observe utxos "$BOB" >"$work/bob-final.json"
"$OBSERVER_PYTHON" - "$work/bob-final.json" "$P1" "$P2" "$P3" <<'PY' || fail "bob's final node view"
import json, sys
u = json.load(open(sys.argv[1]))
want = {f"{sys.argv[2]}:0": 1234567891, f"{sys.argv[3]}:0": 200000000, f"{sys.argv[4]}:0": 300000000}
assert {k: v[0] for k, v in u.items()} == want, u
PY
echo "   p3 $P3 spent recovered funds; bob holds exactly p1+p2+p3 on the node"

echo "== send-all: alice's 40+ outputs exceed one compact transaction and are refused; bob sweeps his 3 outputs"
session s1 alice2 "$NODE_URL" "pq open alice" "opened alice" "pq receive from-bob" "^(qaspa-dev1[0-9a-z]+)" \
    "pq send-all $BOB 1000000" "at most 6 and automatic splitting is unsupported"
ALICE_R=$(grab s1 '^(qaspa-dev1[0-9a-z]+)')
session s2 bob "$NODE_URL" "pq open bob" "opened bob" "pq send-all $ALICE_R 1000000" "^operation $ID [a-z]"
SW_ID=$(grab s2 "^operation ($ID) submitted")
SW=$(grab s2 'submitted: txid=(\w+)')
SW_FEE=$(grab s2 'submitted: .* fee=(\d+)')
mine 8
session s3 bob "$NODE_URL" "pq open bob" "opened bob" "pq status $SW_ID" "^operation $ID [a-z]" "pq balance" "^balance total="
[ "$(op_state s3 "$SW_ID")" = "accepted" ] || fail "send-all not accepted"
grep -q 'balance total=0 ' "$work/s3.out" || fail "bob still holds funds after send-all"
observe utxos "$ALICE_R" >"$work/alice-r.json"
"$OBSERVER_PYTHON" - "$work/alice-r.json" "$SW" "$SW_FEE" "$P1" "$P2" "$P3" <<'PY' || fail "send-all output"
import json, sys
u = json.load(open(sys.argv[1]))
want = 1234567891 + 200000000 + 300000000 - int(sys.argv[3])
assert {k: v[0] for k, v in u.items()} == {f"{sys.argv[2]}:0": want}, (u, want)
PY
echo "   send-all $SW: 3 inputs, one output of $(( 1734567891 - SW_FEE )) (fee $SW_FEE) on the node"
echo "== reorg: node B forks from A before a wallet payment, mines a heavier branch alone, then reconnects"
B_RPC=$((RPC_PORT + 10)); B_P2P=$((P2P_PORT + 10)); B_P2P_ALONE=$((P2P_PORT + 12))
start_b() { # p2p port, extra kaspad args
    "$KASPAD_BIN" --pq-devnet --utxoindex --enable-unsynced-mining --nologfiles --disable-upnp --nodnsseed \
        --appdir="$work/nodeB" --rpclisten=127.0.0.1:$B_RPC --listen=127.0.0.1:$1 "${@:2}" >>"$work/nodeB.log" 2>&1 &
    b=$!; pids+=($b)
}
stop_b() { kill "$b"; wait "$b" 2>/dev/null || true; }
sink() { "$OBSERVER_PYTHON" "$here/observe.py" "127.0.0.1:$1" dag | "$OBSERVER_PYTHON" -c 'import json,sys; d=json.load(sys.stdin); print(d["blocks"], *d["tips"])'; }
same_dag() { local a b_; a=$(sink $RPC_PORT 2>/dev/null) b_=$(sink $B_RPC 2>/dev/null); [ -n "$a" ] && [ "$a" = "$b_" ]; }
start_b $B_P2P --connect=127.0.0.1:$P2P_PORT
for _ in $(seq 120); do same_dag && break; sleep 1; done
same_dag || fail "node B did not sync"
stop_b

session g1 alice2 "$NODE_URL" "pq open alice" "opened alice" "pq send $BOB 400000000 1000000" "^operation $ID [a-z]"
PR_ID=$(grab g1 "^operation ($ID) submitted")
PR=$(grab g1 'submitted: txid=(\w+)')
mine 8
session g2 alice2 "$NODE_URL" "pq open alice" "opened alice" "pq status $PR_ID" "^operation $ID [a-z]"
[ "$(op_state g2 "$PR_ID")" = "accepted" ] || fail "pR not accepted before the reorg"

start_b $B_P2P_ALONE   # A cannot dial this port: B mines alone
for _ in $(seq 60); do sink $B_RPC >/dev/null 2>&1 && break; sleep 1; done
"$MINER_BIN" --node-url "grpc://127.0.0.1:$B_RPC" --payout-address "$PAYOUT" --threads 2 --target-bps 1 \
    --stats-port 0 >>"$work/miner.log" 2>&1 &
mb=$!; sleep 40; kill "$mb"; wait "$mb" 2>/dev/null || true
stop_b
start_b $B_P2P_ALONE --connect=127.0.0.1:$P2P_PORT
for _ in $(seq 180); do same_dag && break; sleep 1; done
same_dag || fail "A and B did not converge after the reorg"
SINK_AFTER=$(sink $RPC_PORT)

# the wallet's state must agree with the node's view of the payment's inputs at this point, whatever it is
session g3 alice2 "$NODE_URL" "pq open alice" "opened alice" "pq status $PR_ID" "^operation $ID [a-z]" "pq keys list" "batch 1"
STATE=$(op_state g3 "$PR_ID")
INPUTS=$(grab g3 'inputs=([0-9a-f:,]+)')
"$OBSERVER_PYTHON" - "$work/g3.out" "$here/observe.py" "127.0.0.1:$RPC_PORT" "$INPUTS" "$STATE" <<'PY' || fail "wallet state after the reorg disagrees with the node"
import json, re, subprocess, sys
out = "\n".join(json.loads(l)["output"] for l in open(sys.argv[1]))
addresses = sorted(set(re.findall(r"(qaspa-dev1[0-9a-z]+) (?:fresh|retired|allocated to \S+)$", out, re.M)))
node = json.loads(subprocess.check_output([sys.executable, sys.argv[2], sys.argv[3], "utxos", *addresses]))
inputs, state = sys.argv[4].split(","), sys.argv[5]
accepted_on_node = not any(i in node for i in inputs)
assert (state == "accepted") == accepted_on_node, (state, inputs, accepted_on_node)
print(f"   node view: inputs {'spent' if accepted_on_node else 'unspent'}; wallet: {state}")
PY
echo "   after the reorg (A and B agree: $(echo "$SINK_AFTER" | cut -c1-40)...) the wallet reports pR $STATE"
mine 10
session g4 alice2 "$NODE_URL" "pq open alice" "opened alice" "pq status $PR_ID" "^operation $ID [a-z]"
[ "$(op_state g4 "$PR_ID")" = "accepted" ] || fail "pR not accepted after the reorg"
[ "$(grab g4 'txid=(\w+)')" = "$PR" ] || fail "the reorg changed pR's transaction"
observe utxos "$BOB" | "$OBSERVER_PYTHON" -c 'import json,sys; u=json.load(sys.stdin); assert u.get(sys.argv[1]+":0",[0])[0]==400000000, u' "$PR" \
    || fail "bob's pR output after the reorg"
echo "   pR $PR accepted again after the reorg; bob holds its 400000000 on the node; never re-signed"

cat "$work"/*.out >"$work/transcript.jsonl"
echo "== PASS (transcript $work/transcript.jsonl)"

#!/usr/bin/env bash
# Wallet Stage B funded scenario through the supported CLI path (`kaspa-cli pq ...`) on a real pq-devnet-1 node:
# keys + verified backup -> covered payout -> mined rewards mature -> pay with change -> lost submission and process
# kill between the durable marker and the RPC -> resume with the original bytes -> restore the earlier backup into a
# clean profile -> discover the recovered funds -> spend them -> lost acknowledgement (the node accepts the submission,
# its reply is dropped, the CLI is killed; restart, backup restore and reconcile keep the original operation). Every
# amount is checked against the node over gRPC by observe.py, which shares no code with the wallet.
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
    local status=$?
    if [ "$status" -ne 0 ] && [ -f "$work/node.log" ]; then
        echo "== node A log tail (diagnostic)"
        tail -n 120 "$work/node.log" || true
    fi
    for p in "${pids[@]}"; do kill "$p" 2>/dev/null || true; done
    docker rm -f "$ctr" >/dev/null 2>&1 || true
}
trap cleanup EXIT
NODE_GRPC="127.0.0.1:$RPC_PORT"
# shellcheck source=lib.sh
source "$here/lib.sh"

echo "== work $work"
start_a() {
    "$KASPAD_BIN" --pq-devnet --utxoindex --enable-unsynced-mining --nologfiles --disable-upnp --nodnsseed \
        --appdir="$work/node" --rpclisten=127.0.0.1:$RPC_PORT --rpclisten-borsh=127.0.0.1:$BORSH_PORT \
        --listen=127.0.0.1:$P2P_PORT >>"$work/node.log" 2>&1 &
    node_a=$!; pids+=($node_a)
}
start_a
for _ in $(seq 60); do observe dag >/dev/null 2>&1 && break; sleep 1; done
observe dag >/dev/null || fail "node did not start"

start_cli_container

NODE_URL="ws://host.docker.internal:$BORSH_PORT"
PROXY_URL="ws://host.docker.internal:$PROXY_PORT"

mine() { # seconds
    "$MINER_BIN" --node-url "grpc://127.0.0.1:$RPC_PORT" --payout-address "$PAYOUT" --threads 2 --target-bps 1 \
        --stats-port 0 >>"$work/miner.log" 2>&1 &
    local m=$!
    sleep "$1"
    kill "$m"; wait "$m" 2>/dev/null || true
    sleep 2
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
kill_cli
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

echo "== cancellation after the possibly-submitted marker must refuse without changing the durable operation"
session a6cancel alice "$NODE_URL" "pq open alice" "opened alice" "pq cancel $P2_ID" "may have reached a node and cannot be cancelled"
session a6check alice "$NODE_URL" "pq open alice" "opened alice" "pq status $P2_ID" "^operation $P2_ID possibly submitted"
[ "$(grab a6check 'possibly submitted [^:]*: txid=(\w+)')" = "$P2" ] || fail "cancellation changed the txid"
[ "$(grab a6check 'possibly submitted .*full_hash=(\w+)')" = "$P2_HASH" ] || fail "cancellation changed the full hash"
[ "$(grab a6check 'possibly submitted .*witness_sha256=(\w+)')" = "$P2_WITNESS" ] || fail "cancellation changed the witnesses"
[ "$(observe mempool "$P2" | "$OBSERVER_PYTHON" -c 'import json,sys; print(json.load(sys.stdin)["found"])')" = "False" ] \
    || fail "cancel or status submitted p2"
echo "   cancellation refused; original possibly-submitted bytes remain durable"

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
session r2 alice2 "$NODE_URL" "pq open alice" "opened alice" "pq keys generate 1 3 0" "batch 1 generated" \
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

echo "== lost acknowledgement: the submission reaches the node and is accepted there, the node's reply is dropped by a"
echo "   proxy and the CLI is killed; after restart the original operation is reconciled, never re-signed or paid again"
LA_TO=$("$OBSERVER_PYTHON" -c 'import json,sys; print(json.load(open(sys.argv[1]))["keys"][5]["address"])' "$here/../../testing/fixtures/pq_payment_v1.json")
LA_AMOUNT=250000000
[ "$(observe utxos "$LA_TO")" = "{}" ] || fail "the lost-acknowledgement recipient is not fresh"
observe mempool-all >"$work/la-mempool-before.json"
rm -f "$work/forwarded"
"$OBSERVER_PYTHON" "$here/hold_proxy.py" "$PROXY_PORT" "127.0.0.1:$BORSH_PORT" 3000 "$work/forwarded" drop-reply 2>/dev/null &
proxy=$!; pids+=($proxy)
sleep 1
( KILLED_SESSION=1 session la0 alice2 "$PROXY_URL" "pq open alice" "opened alice" "pq send $LA_TO $LA_AMOUNT 1000000" "never" ) &
lost_session=$!
for _ in $(seq 120); do [ -f "$work/forwarded" ] && break; sleep 1; done
[ -f "$work/forwarded" ] || fail "the submission never reached the proxy"
# independent node observation, before the wallet runs again: exactly one new mempool transaction, paying LA_AMOUNT
for _ in $(seq 30); do
    observe mempool-all >"$work/la-mempool.json"
    "$OBSERVER_PYTHON" - "$work/la-mempool-before.json" "$work/la-mempool.json" "$LA_AMOUNT" >"$work/la-node.json" 2>/dev/null <<'PY' && break
import json, sys
before = {t["txid"] for t in json.load(open(sys.argv[1]))}
new = [t for t in json.load(open(sys.argv[2])) if t["txid"] not in before]
assert len(new) == 1 and new[0]["outputs"][0] == int(sys.argv[3]) and new[0]["txid"] and new[0]["full_hash"], new
print(json.dumps(new[0]))
PY
    sleep 1
done
[ -s "$work/la-node.json" ] || fail "the node did not accept the forwarded submission into its mempool"
LA_TX=$("$OBSERVER_PYTHON" -c 'import json,sys; print(json.load(open(sys.argv[1]))["txid"])' "$work/la-node.json")
kill_cli
wait "$lost_session" 2>/dev/null || true
kill "$proxy" 2>/dev/null || true
wait "$proxy" 2>/dev/null || true
! grep -q 'submitted: txid=' "$work/la0.out" || fail "the CLI received the node's acknowledgement"
echo "   the node holds $LA_TX in its mempool; the CLI got no reply and was killed"

echo "== after restart: the saved operation is the node's transaction byte for byte; the same intent, also with another"
echo "   fee envelope, is refused; a backup taken now carries the possibly-submitted operation"
session la1 alice2 "$NODE_URL" "pq open alice" "opened alice" "pq status" "possibly submitted" \
    "pq send $LA_TO $LA_AMOUNT 1000000" "unresolved payment $ID" \
    "pq send $LA_TO $LA_AMOUNT 2000000" "unresolved payment $ID" \
    "pq backup export /work/alice-la.wallet" "sha256 [0-9a-f]{64}" \
    "pq status" "possibly submitted"
LA_ID=$(grab la1 "^operation ($ID) possibly submitted[^:]*: txid=$LA_TX ")
LA_LINE="^operation $LA_ID possibly submitted[^:]*: txid=$LA_TX to=$LA_TO amount=$LA_AMOUNT fee=(\\d+) change=(\\d+) inputs=(\\S+) attempts=1 full_hash=(\\w+) witness_sha256=(\\w+)"
"$OBSERVER_PYTHON" - "$work/la1.out" "$work/la-node.json" "$LA_LINE" <<'PY' || fail "the saved operation differs from the node's transaction"
import json, re, sys
outs = [json.loads(l)["output"] for l in open(sys.argv[1])]
node = json.load(open(sys.argv[2]))
fee, change, inputs, full_hash, witness = re.search(sys.argv[3], outs[3], re.M).groups()  # the first pq status
assert (full_hash, witness, int(fee)) == (node["full_hash"], node["witness_sha256"], node["fee"]), (full_hash, witness, fee, node)
assert sorted(inputs.split(",")) == sorted(node["inputs"]), (inputs, node["inputs"])
assert node["outputs"][1:] == ([int(change)] if int(change) else []), (change, node["outputs"])
assert re.search(sys.argv[3], outs[-1], re.M), "the refused sends changed the saved operation"
ops = lambda out: sorted(re.findall(r"^operation (\S+) ", out, re.M))
assert ops(outs[3]) == ops(outs[-1]), "a refused send created an operation"
print(f"   op {node['txid']}: inputs {node['inputs']}, outputs {node['outputs']}, fee {fee}: wallet = node")
PY
LA_HASH=$(grab la1 "^operation $LA_ID .*full_hash=(\\w+)"); LA_WIT=$(grab la1 "^operation $LA_ID .*witness_sha256=(\\w+)")

echo "== restore that backup into a clean profile: the possibly-submitted operation comes back with the same bytes"
session la2 alice3 "$NODE_URL" "pq restore /work/alice-la.wallet" "restored alice" "pq status" "possibly submitted"
grep -q "^operation $LA_ID possibly submitted[^:]*\\[restored\\]: txid=$LA_TX .*full_hash=$LA_HASH witness_sha256=$LA_WIT" \
    <("$OBSERVER_PYTHON" -c 'import json,sys; [print(json.loads(l)["output"]) for l in open(sys.argv[1])]' "$work/la2.out") \
    || fail "the restored operation lost its original bytes"

echo "== reconcile the original operation against the node, mine, then resume it from both profiles: nothing is resent"
session la3 alice2 "$NODE_URL" "pq open alice" "opened alice" "pq status $LA_ID" "^operation $ID [a-z]"
[ "$(op_state la3 "$LA_ID")" = "submitted" ] || fail "the node's mempool entry did not reconcile $LA_ID to submitted"
mine 8
session la4 alice2 "$NODE_URL" "pq open alice" "opened alice" "pq resume $LA_ID" "^operation $ID [a-z]"
session la5 alice3 "$NODE_URL" "pq open alice" "opened alice" "pq resume $LA_ID" "^operation $ID [a-z]"
for s in la4 la5; do
    [ "$(op_state $s "$LA_ID")" = "accepted" ] || fail "$s: $LA_ID not accepted"
    grab $s "^operation $LA_ID accepted[^:]*: txid=($LA_TX) .* attempts=1 full_hash=$LA_HASH witness_sha256=$LA_WIT" >/dev/null \
        || fail "$s: resume changed or resubmitted the original operation"
done
observe utxos "$LA_TO" >"$work/la-to.json"
"$OBSERVER_PYTHON" "$here/observe.py" "$NODE_GRPC" selected --current "$LA_TX" >"$work/la-selected.json"
observe mempool-all >"$work/la-mempool-after.json"
"$OBSERVER_PYTHON" - "$work/la-to.json" "$work/la-selected.json" "$work/la-mempool-after.json" "$work/la-node.json" "$LA_AMOUNT" <<'PY' \
    || fail "the node does not show exactly one payment"
import json, sys
u, selected, mempool, node = (json.load(open(p)) for p in sys.argv[1:5])
txid = node["txid"]
assert {k: v[0] for k, v in u.items()} == {f"{txid}:0": int(sys.argv[5])}, ("not exactly one output to the recipient", u)
assert txid in selected["accepted"], ("not accepted on the selected chain", selected)
spent = set(node["inputs"])
assert not [t for t in mempool if spent & set(t["inputs"])], ("another transaction spends the same inputs", mempool)
print(f"   {txid}:0 = {sys.argv[5]} is the recipient's only output, accepted on the selected chain; no other spend pending")
PY
echo "   lost acknowledgement: $LA_ID ($LA_TX) accepted once, with the original txid, full hash and witnesses"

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
echo "== notifications: pq watch while rewards arrive and node A restarts (the CLI reconnects and resubscribes)"
watch_end=$(( $(date +%s) + 75 ))
( session w1 alice2 "$NODE_URL" "pq open alice" "opened alice" "pq watch 75" "^watch done" ) &
watcher=$!
sleep 25
mine 10
# Close node A through its normal signal handler, then verify that both RPC listeners
# are actually available before asking the wallet to reconnect. A gRPC-only probe
# can otherwise mistake a half-started node for a recovered endpoint.
kill -INT "$node_a"
node_exit=0
wait "$node_a" || node_exit=$?
[ "$node_exit" -eq 0 ] || { tail -n 120 "$work/node.log"; fail "node A did not shut down cleanly (exit $node_exit)"; }
start_a
grpc_ready=0
wrpc_ready=0
for _ in $(seq 60); do
    if observe dag >/dev/null 2>&1; then grpc_ready=1; fi
    if "$OBSERVER_PYTHON" - "$BORSH_PORT" <<'PY'
import socket, sys
with socket.create_connection(("127.0.0.1", int(sys.argv[1])), timeout=1):
    pass
PY
    then
        wrpc_ready=1
    fi
    [ "$grpc_ready" -eq 1 ] && [ "$wrpc_ready" -eq 1 ] && break
    sleep 1
done
if [ "$grpc_ready" -ne 1 ] || [ "$wrpc_ready" -ne 1 ]; then
    tail -n 120 "$work/node.log"
    fail "node A did not restore both gRPC and wRPC listeners (gRPC=$grpc_ready, wRPC=$wrpc_ready)"
fi
# The wallet resubscribes after its own reconnect, which takes a variable time. Keep rewards arriving until shortly
# before the watch ends, so the new subscription has blocks to report, then leave it quiet for its final check.
mine $(( watch_end - $(date +%s) - 12 > 8 ? watch_end - $(date +%s) - 12 : 8 ))
wait "$watcher" || fail "pq watch session"
"$OBSERVER_PYTHON" - "$work/w1.out" <<'PY' || fail "pq watch did not converge through the reconnect"
import json, re, sys
out = "\n".join(json.loads(l)["output"] for l in open(sys.argv[1]))
r = dict(re.findall(r"(\w+)=(\w+)", re.search(r"^watch done: (.*)$", out, re.M).group(1)))
assert r["converged"] == "true", r
assert int(r["reconnects"]) >= 1 and int(r["subscriptions"]) == int(r["reconnects"]) + 1, r
assert int(r["added"]) >= 1 and int(r["notifications_last_subscription"]) >= 1, ("no notification after the reconnect", r)
print(f"   watch: {r}")
PY
session w2 alice2 "$NODE_URL" "pq open alice" "opened alice" "pq keys list" "batch 0" "pq balance" "^balance total="
balance_matches_node w2

echo "== reorg: node B forks from A before a wallet payment, mines a heavier branch alone, then reconnects"
B_RPC=$((RPC_PORT + 10)); B_BORSH=$((BORSH_PORT + 10)); B_P2P=$((P2P_PORT + 10)); B_P2P_ALONE=$((P2P_PORT + 12))
start_b() { # p2p port, extra kaspad args
    "$KASPAD_BIN" --pq-devnet --utxoindex --enable-unsynced-mining --nologfiles --disable-upnp --nodnsseed \
        --appdir="$work/nodeB" --rpclisten=127.0.0.1:$B_RPC --rpclisten-borsh=127.0.0.1:$B_BORSH \
        --listen=127.0.0.1:$1 "${@:2}" >>"$work/nodeB.log" 2>&1 &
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

# Check this exact payment's output, not merely whether its inputs are spent: another transaction
# can spend the same inputs while pR itself is absent from the selected chain.
session g3 alice2 "$NODE_URL" "pq open alice" "opened alice" "pq status $PR_ID" "^operation $ID [a-z]" "pq keys list" "batch 1"
STATE=$(op_state g3 "$PR_ID")
INPUTS=$(grab g3 'inputs=([0-9a-f:,]+)')
"$OBSERVER_PYTHON" - "$work/g3.out" "$here/observe.py" "127.0.0.1:$RPC_PORT" "$INPUTS" "$STATE" "$PR" "$BOB" <<'PY' || fail "wallet state after the reorg disagrees with the node"
import json, re, subprocess, sys
out = "\n".join(json.loads(l)["output"] for l in open(sys.argv[1]))
addresses = sorted(set(re.findall(r"(qaspa-dev1[0-9a-z]+) (?:fresh|retired|allocated to \S+)$", out, re.M)) | {sys.argv[7]})
node = json.loads(subprocess.check_output([sys.executable, sys.argv[2], sys.argv[3], "utxos", *addresses]))
selected = json.loads(subprocess.check_output([sys.executable, sys.argv[2], sys.argv[3], "selected", "--current", sys.argv[6]]))
inputs, state, txid = sys.argv[4].split(","), sys.argv[5], sys.argv[6]
payment_output = node.get(f"{txid}:0")
accepted_on_selected_chain = txid in selected.get("accepted", [])
assert (state == "accepted") == accepted_on_selected_chain, (
    state, txid, accepted_on_selected_chain, payment_output, inputs, [i for i in inputs if i in node], selected
)
print(
    f"   selected chain: pR {'accepted' if accepted_on_selected_chain else 'not accepted'}; "
    f"UTXO index output: {payment_output}; Alice inputs unspent: {any(i in node for i in inputs)}; wallet: {state}"
)
PY
echo "   after the reorg (A and B agree: $(echo "$SINK_AFTER" | cut -c1-40)...) the wallet reports pR $STATE"
mine 10
session g4 alice2 "$NODE_URL" "pq open alice" "opened alice" "pq status $PR_ID" "^operation $ID [a-z]"
[ "$(op_state g4 "$PR_ID")" = "accepted" ] || fail "pR not accepted after the reorg"
[ "$(grab g4 'txid=(\w+)')" = "$PR" ] || fail "the reorg changed pR's transaction"
"$OBSERVER_PYTHON" "$here/observe.py" "$NODE_GRPC" selected --current "$PR" >"$work/reaccepted-selected.json"
"$OBSERVER_PYTHON" - "$work/reaccepted-selected.json" "$PR" <<'PY' || fail "pR was not accepted by the selected chain after re-mining"
import json, sys
selected, txid = json.load(open(sys.argv[1])), sys.argv[2]
assert txid in selected["accepted"], selected
PY
observe utxos "$BOB" | "$OBSERVER_PYTHON" -c 'import json,sys; u=json.load(sys.stdin); assert u.get(sys.argv[1]+":0",[0])[0]==400000000, u' "$PR" \
    || fail "bob's pR output after the reorg"
echo "   pR $PR accepted again after the reorg; bob holds its 400000000 on the node; never re-signed"

echo "== conflicting reorg: pC is accepted and bob spends its output; a heavier branch spends pC's input in a"
echo "   conflicting payment signed by a copy of alice's wallet. pC's input stays spent and no output of it remains:"
echo "   only the selected chain shows that pC is no longer accepted"
B_URL="ws://host.docker.internal:$B_BORSH"
stop_b   # the previous section's B, still connected to A
start_b $B_P2P --connect=127.0.0.1:$P2P_PORT
for _ in $(seq 120); do same_dag && break; sleep 1; done
same_dag || fail "node B did not sync before the conflict"
stop_b
# change keys for pC and for the conflicting payment: a new covered batch, made before the copy so both hold it
session c0 alice2 "$NODE_URL" "pq open alice" "opened alice" "pq keys generate 0 2 0" "batch 2 generated" \
    "pq backup export /work/alice-b2.wallet" "sha256 [0-9a-f]{64}"
SHA_A2=$(grab c0 'sha256 ([0-9a-f]{64})')
cp "$work/alice-b2.wallet" "$work/offline/"
session c0v alice2 "$NODE_URL" "pq open alice" "opened alice" \
    "pq backup verify 2 /work/offline/alice-b2.wallet" "restores exactly" \
    "pq backup custody 2 $SHA_A2 test: disposable copy in a separate offline directory" "batch 2 covered"
rm -rf "$work/alice2c" && cp -a "$work/alice2" "$work/alice2c"   # the same keys, as on another device
session c1 alice2 "$NODE_URL" "pq open alice" "opened alice" "pq balance" "^balance total="
X=$("$OBSERVER_PYTHON" - "$work/c1.out" <<'PY'
import json, re, sys
out = "\n".join(json.loads(l)["output"] for l in open(sys.argv[1]))
mature = [(int(a), o) for o, a, flags in re.findall(r"^utxo (\w+:\d+) (\d+) (.*)$", out, re.M)
          if "immature" not in flags and "reserved" not in flags and int(a) > 600000000]
assert mature, out
print(sorted(mature)[0][1])
PY
) || fail "no spendable output for pC"
session c2 alice2 "$NODE_URL" "pq open alice" "opened alice" "pq send $BOB 500000000 1000000 separate from=$X" "^operation $ID [a-z]"
PC_ID=$(grab c2 "^operation ($ID) submitted")
PC=$(grab c2 'submitted: txid=(\w+)')
mine 8
session c3 bob "$NODE_URL" "pq open bob" "opened bob" "pq send-all $ALICE_R 1000000 separate" "^operation $ID [a-z]"
BS_ID=$(grab c3 "^operation ($ID) submitted")
BS=$(grab c3 'submitted: txid=(\w+)')
mine 8
session c4 alice2 "$NODE_URL" "pq open alice" "opened alice" "pq status $PC_ID" "^operation $ID [a-z]"
[ "$(op_state c4 "$PC_ID")" = "accepted" ] || fail "pC not accepted before the conflicting reorg"
observe utxos "$BOB" | "$OBSERVER_PYTHON" -c 'import json,sys; u=json.load(sys.stdin); assert not any(k.startswith(sys.argv[1]) for k in u), u' "$PC" \
    || fail "bob did not spend pC's output"
echo "   pC $PC accepted; bob spent its output in $BS"

start_b $B_P2P_ALONE   # isolated: A cannot dial this port
for _ in $(seq 60); do sink $B_RPC >/dev/null 2>&1 && break; sleep 1; done
session c5 alice2c "$B_URL" "pq open alice" "opened alice" "pq send $ALICE_R 100000000 1000000 separate from=$X" "^operation $ID [a-z]"
CF=$(grab c5 'submitted: txid=(\w+)')
"$MINER_BIN" --node-url "grpc://127.0.0.1:$B_RPC" --payout-address "$PAYOUT" --threads 2 --target-bps 1 \
    --stats-port 0 >>"$work/miner.log" 2>&1 &
mb=$!; sleep 45; kill "$mb"; wait "$mb" 2>/dev/null || true
stop_b
start_b $B_P2P_ALONE --connect=127.0.0.1:$P2P_PORT
for _ in $(seq 180); do same_dag && break; sleep 1; done
same_dag || fail "A and B did not converge after the conflicting reorg"
"$OBSERVER_PYTHON" "$here/observe.py" "$NODE_GRPC" utxos "$ALICE_R" "$BOB" >"$work/conflict-node.json"
"$OBSERVER_PYTHON" "$here/observe.py" "$NODE_GRPC" selected --current "$CF" "$PC" "$BS" >"$work/conflict-selected.json"
"$OBSERVER_PYTHON" - "$work/conflict-node.json" "$work/conflict-selected.json" "$PC" "$CF" "$BS" <<'PY' || fail "the conflicting branch did not win on the node"
import json, sys
u, selected, pc, cf, bs = json.load(open(sys.argv[1])), json.load(open(sys.argv[2])), *sys.argv[3:]
accepted = set(selected["accepted"])
assert cf in accepted, ("the conflicting payment is not on the selected chain", selected)
assert pc not in accepted and bs not in accepted, ("pC or bob's spend survived on the selected chain", selected)
print(f"   selected chain accepts conflicting {cf}; rejects pC {pc} and Bob spend {bs}")
print(f"   UTXO index retained {len(u)} entries (diagnostic only; not used as chain-acceptance proof)")
PY
session c6 alice2 "$NODE_URL" "pq open alice" "opened alice" "pq send $BOB 500000000 1000000" "unresolved payment $PC_ID"
session c6s alice2 "$NODE_URL" "pq open alice" "opened alice" "pq status $PC_ID" "^operation $ID [a-z]"
[ "$(op_state c6s "$PC_ID")" = "submitted" ] || fail "pq send did not revalidate pC after the conflicting reorg"
[ "$(grab c6s 'txid=(\w+)')" = "$PC" ] || fail "pC's transaction changed"
# The same pre-send reconciliation protects send-all; Bob's accepted send-all was removed with pC's output.
session c7 bob "$NODE_URL" "pq open bob" "opened bob" "pq send-all $ALICE_R 1000000" "unresolved send-all $BS_ID"
session c7s bob "$NODE_URL" "pq open bob" "opened bob" "pq status $BS_ID" "^operation $ID [a-z]"
[ "$(op_state c7s "$BS_ID")" = "submitted" ] || fail "pq send-all did not revalidate Bob's send-all after the conflicting reorg"
echo "   the conflicting $CF won; direct send and send-all were refused as unresolved, original transactions retained"

cat "$work"/*.out >"$work/transcript.jsonl"
echo "== PASS (transcript $work/transcript.jsonl)"

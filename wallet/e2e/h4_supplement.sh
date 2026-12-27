#!/usr/bin/env bash
# H4 supplement (WALLET_GOAL W5.6): lost submission acknowledgement and same-byte resume on the chain H4 left
# behind, with the wallet H4 restored. Not a substitute for H4 itself; it extends it on the same chain.
#
#   h4_supplement.sh <h4 output dir (H4_OUTPUT_DIR of h4_from_artifact.sh)> <h4.sh work dir>
#
# The retained node database and wallet profiles are copied first: the H5 handoff stays untouched. The node runs the
# same-source kaspad (KASPAD_BIN) on loopback; MINER_BIN advances the chain paying a public corpus address.
# A send from the restored wallet commits its possibly-submitted marker, its submission frame is held by a proxy (it
# never reaches the node) and the CLI is killed; after restart the operation is possibly submitted, a second payment
# with the same intent is refused, `pq resume` sends the original bytes (same txid, same full hash, the node's mempool
# witnesses equal the saved ones) and the payment is accepted with the exact amount on the node.
#
# Needs: KASPAD_BIN, MINER_BIN, CLI_LINUX_BIN, OBSERVER_PYTHON, Docker with linux/amd64.
set -euo pipefail
# every Python check below must run: assertions are never optimized away
unset PYTHONOPTIMIZE
: "${KASPAD_BIN:?}" "${MINER_BIN:?}" "${CLI_LINUX_BIN:?}" "${OBSERVER_PYTHON:?}"
out="$(cd "${1:?usage: h4_supplement.sh <h4 output dir> <h4 work dir>}" && pwd)"
h4work="$(cd "${2:?usage}" && pwd)"
here="$(cd "$(dirname "$0")" && pwd)"
RPC_PORT=${RPC_PORT:-26130}; BORSH_PORT=${BORSH_PORT:-27130}; P2P_PORT=${P2P_PORT:-26131}; PROXY_PORT=${PROXY_PORT:-27199}
source "$here/lib.sh"
wallet_select_handoff
PW=$("$OBSERVER_PYTHON" -c 'import json,sys; print(json.load(open(sys.argv[1]))["backup"]["password"])' "$H2_DIR/wallet_h2_payout.json")
work="$(mktemp -d)"
ctr="qaspa-wallet-h4s-$$"
pids=()
held=""
cleanup() {
    stop_cli_container
    for p in ${pids[@]+"${pids[@]}"}; do
        kill -TERM "$p" 2>/dev/null || true
        kill -CONT "$p" 2>/dev/null || true
    done
    for p in ${pids[@]+"${pids[@]}"}; do wait "$p" 2>/dev/null || true; done
    if [ -n "$held" ]; then wait "$held" 2>/dev/null || true; fi
}
trap cleanup EXIT
NODE_GRPC="127.0.0.1:$RPC_PORT"

cp -a "$out/appdir" "$work/appdir"
cp -a "$h4work/alice2" "$work/alice2"
BOB=$("$OBSERVER_PYTHON" -c 'import json; print(json.load(open("'"$h4work"'/h4-receipt.json"))["spend_recovered"]["to"])')
"$KASPAD_BIN" "$WALLET_NODE_FLAG" --appdir="$work/appdir" --utxoindex --enable-unsynced-mining --nologfiles --disable-upnp \
    --nodnsseed --rpclisten=127.0.0.1:$RPC_PORT --rpclisten-borsh=127.0.0.1:$BORSH_PORT --listen=127.0.0.1:$P2P_PORT \
    >"$work/node.log" 2>&1 &
pids+=($!)
wallet_start_companion
for _ in $(seq 60); do observe dag >/dev/null 2>&1 && break; sleep 1; done
observe dag >/dev/null || { tail -20 "$work/node.log"; fail "resumed H4 node not ready"; }
"$MINER_BIN" --node-url "grpc://$NODE_GRPC" --payout-address "$OTHER" --threads "$WALLET_POW_THREADS" --target-bps 1 --stats-port 0 >"$work/miner.log" 2>&1 &
miner=$!; pids+=($miner)
for _ in $(seq 120); do [ "$(observe synced)" = '{"synced": true}' ] && break; sleep 1; done
[ "$(observe synced)" = '{"synced": true}' ] || fail "resumed H4 node not synced"
kill -STOP "$miner"   # no blocks while the held submission is in flight
start_cli_container
NODE_URL="ws://host.docker.internal:$BORSH_PORT"; PROXY_URL="ws://host.docker.internal:$PROXY_PORT"
echo "== supplement on the H4 chain: work $work"

AMOUNT=100000000
rm -f "$work/held"
"$OBSERVER_PYTHON" "$here/hold_proxy.py" "$PROXY_PORT" "127.0.0.1:$BORSH_PORT" 3000 "$work/held" 2>/dev/null &
proxy=$!; pids+=($proxy)
sleep 1
( KILLED_SESSION=1 SESSION_PW=$PW session s1 alice2 "$PROXY_URL" "pq open h2-payout" "opened" "pq send $BOB $AMOUNT 1000000" "never" ) &
held=$!
for _ in $(seq 120); do [ -f "$work/held" ] && break; sleep 1; done
[ -f "$work/held" ] || fail "the submission never reached the proxy"
kill_cli
wait "$held" 2>/dev/null || true
held=""
kill "$proxy" 2>/dev/null || true

refused="unresolved payment $ID"
if [ "$WALLET_PROFILE" = pq-devnet-1 ]; then refused="$refused|Insufficient funds"; fi
SESSION_PW=$PW session s2 alice2 "$NODE_URL" "pq open h2-payout" "opened" "pq status" "possibly submitted" \
    "pq send $BOB $AMOUNT 1000000" "$refused" "pq status" "possibly submitted"
OP=$(grab s2 "^operation ($ID) possibly submitted"); TX=$(grab s2 'possibly submitted [^:]*: txid=(\w+)')
HASH=$(grab s2 'possibly submitted .*full_hash=(\w+)'); WIT=$(grab s2 'possibly submitted .*witness_sha256=(\w+)')
[ "$(observe mempool "$TX" | "$OBSERVER_PYTHON" -c 'import json,sys; print(json.load(sys.stdin)["found"])')" = False ] \
    || fail "the held submission reached the node"
# refused either because the intent matches the unresolved payment or because its inputs are reserved by it: no new
# operation exists after the attempt
[ "$("$OBSERVER_PYTHON" -c 'import json,re,sys
outs=[json.loads(l)["output"] for l in open(sys.argv[1])]
before = sorted(re.findall(r"^operation (\S+) ", outs[3], re.M))
after = sorted(re.findall(r"^operation (\S+) ", outs[-1], re.M))
print(bool(before) and before == after)' "$work/s2.out")" = True ] \
    || fail "a second operation was created"
echo "   $OP ($TX) possibly submitted after the kill, never reached the node; a second payment was refused"

echo "== H4 recovery: cancellation of the possibly-submitted operation must fail closed"
SESSION_PW=$PW session s2cancel alice2 "$NODE_URL" "pq open h2-payout" "opened" "pq cancel $OP" "may have reached a node and cannot be cancelled"
SESSION_PW=$PW session s2check alice2 "$NODE_URL" "pq open h2-payout" "opened" "pq status $OP" "^operation $OP possibly submitted"
[ "$(grab s2check 'possibly submitted [^:]*: txid=(\w+)')" = "$TX" ] || fail "cancellation changed the txid"
[ "$(grab s2check 'possibly submitted .*full_hash=(\w+)')" = "$HASH" ] || fail "cancellation changed the full hash"
[ "$(grab s2check 'possibly submitted .*witness_sha256=(\w+)')" = "$WIT" ] || fail "cancellation changed the witnesses"
[ "$(observe mempool "$TX" | "$OBSERVER_PYTHON" -c 'import json,sys; print(json.load(sys.stdin)["found"])')" = False ] \
    || fail "cancel or status submitted the held payment"
echo "   cancellation refused and the exact original operation is still pending"

SESSION_PW=$PW session s3 alice2 "$NODE_URL" "pq open h2-payout" "opened" "pq resume $OP" "^operation $ID [a-z]"
[ "$(grab s3 'txid=(\w+)')" = "$TX" ] && [ "$(grab s3 'full_hash=(\w+)')" = "$HASH" ] || fail "resume changed the signed bytes"
observe mempool "$TX" | "$OBSERVER_PYTHON" -c '
import hashlib, json, sys
m = json.load(sys.stdin)
assert m["found"], "not in the mempool"
assert hashlib.sha256(b"".join(bytes.fromhex(s) for s in m["signature_scripts"])).hexdigest() == sys.argv[1]' "$WIT" \
    || fail "the node holds other witnesses than the saved bytes"
observe mempool-all | "$OBSERVER_PYTHON" -c '
import json,sys
tx, = json.load(sys.stdin)
assert (tx["txid"], tx["full_hash"], tx["witness_sha256"]) == tuple(sys.argv[1:4])
assert tx["outputs"][0] == int(sys.argv[4]) and len(tx["outputs"]) == 2 and tx["fee"] > 0
' "$TX" "$HASH" "$WIT" "$AMOUNT" || fail "resumed mempool payment differs"
if [ "$WALLET_PROFILE" = pq-testnet-3 ]; then
    read -r change_tx change_amount < <("$OBSERVER_PYTHON" -c '
import json,sys
payment=json.load(open(sys.argv[1]))["spend_recovered"]
print(payment["txid"],payment["change"])' "$out/h4-receipt.json")
    "$OBSERVER_PYTHON" -B "$here/h4_payment.py" "$NODE_GRPC" "$TX" "$HASH" "$WIT" \
        "$change_tx:1" "$change_amount" "$BOB" "$AMOUNT" >"$work/resumed.json"
fi
kill -CONT "$miner"
for i in $(seq 40); do
    SESSION_PW=$PW session "s4-$i" alice2 "$NODE_URL" "pq open h2-payout" "opened" "pq status $OP" "^operation $ID [a-z]"
    [ "$(op_state "s4-$i" "$OP")" = accepted ] && break
    sleep 10
done
[ "$(op_state "s4-$i" "$OP")" = accepted ] || fail "$OP not accepted"
observe utxos "$BOB" | "$OBSERVER_PYTHON" -c 'import json,sys; u=json.load(sys.stdin)
assert u.get(sys.argv[1]+":0", [0])[0] == int(sys.argv[2]), u' "$TX" "$AMOUNT" || fail "bob's output on the node"
if [ "$WALLET_PROFILE" = pq-testnet-3 ]; then
    fee=$(grab "s4-$i" 'accepted .*: .* fee=([0-9]+)')
    change=$(grab "s4-$i" 'accepted .*: .* change=([0-9]+)')
    destination=$("$OBSERVER_PYTHON" -c '
import json,sys
payment=json.load(open(sys.argv[1]))
assert payment["fee"]==int(sys.argv[2]) and payment["outputs"][1]==int(sys.argv[3])
print(payment["destinations"][1])' "$work/resumed.json" "$fee" "$change")
    observe utxos "$destination" | "$OBSERVER_PYTHON" -c '
import json,sys
assert json.load(sys.stdin)[sys.argv[1]+":1"][0] == int(sys.argv[2])' "$TX" "$change"
fi
echo "   resumed with the same txid, full hash and witnesses; accepted; bob holds $AMOUNT on the node"
cat "$work"/*.out >"$work/transcript.jsonl"
# The public supplement receipt, bound to the exact H4 receipt and its H3 source. Like H4's own receipt it carries no
# wallet profile or transcript, only the transcript's digest.
"$OBSERVER_PYTHON" - "$out/h4-receipt.json" "$h4work/h4-receipt.json" "$work/transcript.jsonl" "$out/h4-supplement-receipt.json" \
    "$(git -C "$here" rev-parse HEAD)" "$OP" "$TX" "$HASH" "$WIT" "$BOB" "$AMOUNT" <<'PY' || fail "supplement receipt"
import hashlib, json, sys
from pathlib import Path
public, private, transcript, target = (Path(p) for p in sys.argv[1:5])
commit, op, tx, full_hash, witness, to, amount = sys.argv[5:12]
def check(ok, why):
    if not ok:
        sys.exit(f"binding check failed: {why}")
check(public.read_bytes() == private.read_bytes(), "the supplement ran on another H4 than the published receipt")
h4 = json.loads(public.read_text())
check(h4["label"] == "H4" and h4["spend_recovered"]["to"] == to, "H4 label and recipient")
target.write_text(json.dumps({
    "label": "H4-SUPPLEMENT",
    "h4_receipt_sha256": hashlib.sha256(public.read_bytes()).hexdigest(),
    "source": h4["h3_receipt"]["source"],
    "wallet_commit": commit,
    "lost_acknowledgement": {
        "operation": op, "txid": tx, "full_hash": full_hash, "witness_sha256": witness, "to": to, "amount": int(amount),
        **({"original": json.loads(transcript.with_name("resumed.json").read_text())} if "maturity_boundary" in h4 else {}),
        "submission_held_before_node": True, "second_payment_refused": True, "resumed_same_bytes": True,
        "node_mempool_witnesses_match": True, "accepted": True,
    },
    "transcript_sha256": hashlib.sha256(transcript.read_bytes()).hexdigest(),
}, indent=2) + "\n")
PY
echo "== H4 SUPPLEMENT PASS (op $OP, tx $TX, receipt $out/h4-supplement-receipt.json, transcript $work/transcript.jsonl)"

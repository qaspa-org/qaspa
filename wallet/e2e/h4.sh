#!/usr/bin/env bash
# H4: the funded Wallet join on Mining's chain, through the supported CLI path only.
#
#   h4.sh <h3-receipt.json>
#
# Consumes Mining's H3 receipt for a real reward paid to the H2 covered payout address (wallet/e2e/h2) and proves:
# mine (H3) -> mature -> pay with change -> receive -> restart -> restore an EARLIER verified backup into a clean
# profile -> the backup covers every later exposed key -> discover the recovered funds -> spend them. Every amount
# and outpoint is checked against the node over gRPC by observe.py (no wallet code). Writes h4-receipt.json.
#
# H3 receipt (JSON, produced by Mining; fields not listed are kept as provenance):
#   {"node": {"grpc": "host:port", "wrpc_borsh": "ws://host:port"},     grpc from this host, wRPC from the container
#    "identity": {"chain_id": hex, "genesis": hex},
#    "payout_address": "qaspa-dev1...",                                   must equal the H2 fixture
#    "reward": {"outpoint": "txid:index", "amount": sompi, "block_daa_score": n},
#    "maturity": {"coinbase_maturity_daa": n},
#    "source": {...}}
# The chain must keep producing blocks while this runs (Mining's miner, or H4_MINER_BIN/H4_MINER_PAYOUT to run one).
#
# Needs: CLI_LINUX_BIN (linux/amd64 kaspa-cli), OBSERVER_PYTHON, Docker with linux/amd64.
set -euo pipefail
# every Python check below must run: assertions are never optimized away
unset PYTHONOPTIMIZE
: "${CLI_LINUX_BIN:?}" "${OBSERVER_PYTHON:?}"
receipt=$(cd "$(dirname "${1:?usage: h4.sh <h3-receipt.json>}")" && pwd)/$(basename "$1")
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/lib.sh"
wallet_select_handoff
LABEL=${H4_LABEL:-H4-REPLAY}
work="$(mktemp -d)"
ctr="qaspa-wallet-h4-$$"
pids=()
cleanup() {
    for p in ${pids[@]+"${pids[@]}"}; do
        kill -TERM "$p" 2>/dev/null || true
        kill -CONT "$p" 2>/dev/null || true
        wait "$p" 2>/dev/null || true
    done
    stop_cli_container
}
trap cleanup EXIT
field() { "$OBSERVER_PYTHON" -c 'import json,sys; d=json.load(open(sys.argv[1]))
for k in sys.argv[2].split("."): d=d[k]
print(d)' "$receipt" "$1"; }

NODE_GRPC=$(field node.grpc)
NODE_URL=$(field node.wrpc_borsh)
PW=$("$OBSERVER_PYTHON" -c 'import json,sys; print(json.load(open(sys.argv[1]))["backup"]["password"])' "$H2_DIR/wallet_h2_payout.json")
H2_PAYOUT=$("$OBSERVER_PYTHON" -c 'import json,sys; print(json.load(open(sys.argv[1]))["payout_address"])' "$H2_DIR/wallet_h2_payout.json")
BOB_PW=disposable-h4-bob-password
dag() { observe dag | "$OBSERVER_PYTHON" -c 'import json,sys; print(json.load(sys.stdin)["virtual_daa"])'; }

# wait_accepted <home> <password> <wallet> <operation> <label>: polls `pq status` (each poll is a fresh CLI process)
wait_accepted() {
    local home=$1 pw=$2 wallet=$3 op=$4 label=$5 state=none
    for i in $(seq 40); do
        SESSION_PW=$pw session "$label-$i" "$home" "$NODE_URL" "pq open $wallet" "opened" "pq status $op" "^operation $ID [a-z]"
        state=$(op_state "$label-$i" "$op")
        [ "$state" = "accepted" ] && { cp "$work/$label-$i.out" "$work/$label.out"; return 0; }
        sleep 15
    done
    fail "$op not accepted (last state $state)"
}

# consistent_with_node <session>: the session ran `pq keys list` and `pq balance`. Every wallet output is on the node
# with the same amount, and every node output of those keys at a DAA score below the wallet's virtual score is in the
# wallet (newer rewards may arrive between the two queries on a live chain).
consistent_with_node() {
    "$OBSERVER_PYTHON" - "$work/$1.out" "$here/observe.py" "$NODE_GRPC" <<'PY' || fail "wallet view of $1 differs from the node"
import json, os, re, subprocess, sys
out = "\n".join(json.loads(l)["output"] for l in open(sys.argv[1]))
addresses = sorted(set(re.findall(r"(" + re.escape(os.environ["WALLET_ADDRESS_PREFIX"]) + r"[0-9a-z]+) (?:fresh|retired|allocated to \S+)$", out, re.M)))
node = json.loads(subprocess.check_output([sys.executable, sys.argv[2], sys.argv[3], "utxos", *addresses]))
wallet = {f"{m[0]}:{m[1]}": (int(m[2]), int(m[3])) for m in re.findall(r"^utxo (\w+):(\d+) (\d+) \S+ daa=(\d+)", out, re.M)}
virtual = int(re.search(r"virtual_daa=(\d+)", out).group(1))
for k, (amount, _) in wallet.items():
    assert k in node and node[k][0] == amount, ("wallet output missing on node", k, amount, node.get(k))
older = {k for k, v in node.items() if v[1] < virtual}
assert older <= set(wallet), ("node outputs missing in the wallet", sorted(older - set(wallet))[:5])
print(f"   wallet consistent with node: {len(wallet)} outputs, {sum(a for a, _ in wallet.values())} sompi over {len(addresses)} keys")
PY
}

echo "== $LABEL: work $work; node grpc $NODE_GRPC, wrpc $NODE_URL"
[ "$(field payout_address)" = "$H2_PAYOUT" ] || fail "the H3 reward is not paid to the H2 payout address"
if [ "$LABEL" = H4 ]; then
    "$OBSERVER_PYTHON" - "$receipt" "$H2_DIR/wallet_h2_payout.json" "$H2_DIR/wallet_h2_payout.backup" <<'PY' || fail "H3/H2 provenance"
import hashlib, json, re, sys
from pathlib import Path
h3, h2 = (json.loads(Path(p).read_text()) for p in sys.argv[1:3])
def check(ok, why):
    if not ok:
        sys.exit(f"binding check failed: {why}")
source = h3["source"]
check(type(source["mining_run_id"]) is int and source["mining_run_id"] > 0, "mining_run_id")
check(re.fullmatch(r"[0-9a-f]{40}", source["mining_commit"]), "mining_commit")
check(re.fullmatch(r"[0-9a-f]{64}", source["h3_receipt_sha256"]), "h3_receipt_sha256")
original = Path(sys.argv[1]).with_name("h3-receipt.original.json")
check(original.exists(), "h4_from_artifact.sh keeps Mining's original receipt next to the H4 input")
check(hashlib.sha256(original.read_bytes()).hexdigest() == source["h3_receipt_sha256"], "the H3 receipt changed")
check(source["h2"]["batch_digest"] == h2["batch"]["digest"], "H2 batch digest")
check(source["h2"]["backup_sha256"] == h2["backup"]["sha256"], "H2 backup digest in the receipt")
check(hashlib.sha256(Path(sys.argv[3]).read_bytes()).hexdigest() == h2["backup"]["sha256"], "H2 backup bytes")
PY
fi
[ "$(field identity.chain_id)" = "$CHAIN" ] && [ "$(field identity.genesis)" = "$GENESIS" ] || fail "H3 names another chain"
[ "$(observe genesis "$GENESIS")" = '{"found": true, "parentless": true}' ] || fail "the node does not hold the $WALLET_PROFILE genesis"
echo "   node genesis $GENESIS present and parentless (chain ID is committed in its payload); the CLI checks verify_pq_identity on every action"
REWARD=$(field reward.outpoint); REWARD_AMOUNT=$(field reward.amount); REWARD_DAA=$(field reward.block_daa_score)
MATURITY=$(field maturity.coinbase_maturity_daa)
[ "$MATURITY" = "$EXPECTED_MATURITY" ] || fail "the receipt's maturity $MATURITY is not Core's $WALLET_PROFILE maturity ($EXPECTED_MATURITY)"
observe utxos "$H2_PAYOUT" | "$OBSERVER_PYTHON" -c 'import json,sys; u=json.load(sys.stdin); r=sys.argv[1]
assert r in u and u[r][0]==int(sys.argv[2]) and u[r][1]==int(sys.argv[3]) and u[r][2], (r, u.get(r))' \
    "$REWARD" "$REWARD_AMOUNT" "$REWARD_DAA" || fail "the node does not hold the H3 reward (outpoint, amount, DAA score, coinbase)"
echo "   H3 reward $REWARD = $REWARD_AMOUNT sompi (coinbase, daa $REWARD_DAA, maturity $MATURITY) is on the node"

synced() { [ "$(observe synced)" = '{"synced": true}' ]; }
miner=""
mine_until_daa() {
    local target=$1
    timeout --kill-after=30 "$WALLET_POW_BUDGET" "${H4_MINER_BIN:?}" --node-url "grpc://$NODE_GRPC" --payout-address "$OTHER" \
        --stop-at-daa "$target" --threads "$WALLET_POW_THREADS" --target-bps 10 --stats-port 0 >>"$work/miner.log" 2>&1
    [ "$(dag)" -eq "$target" ] || fail "missed exact DAA checkpoint $target"
}
if [ "$WALLET_PROFILE" = pq-testnet-3 ]; then
    [ "${H4_MINER_PAYOUT:?}" = "$OTHER" ] && [ "$OTHER" != "$H2_PAYOUT" ] || fail "wrong housekeeping payout"
    mine_until_daa "$((REWARD_DAA + MATURITY - 1))"
elif [ -n "${H4_MINER_BIN:-}" ]; then
    "$H4_MINER_BIN" --node-url "grpc://$NODE_GRPC" --payout-address "${H4_MINER_PAYOUT:?}" --threads 2 --target-bps 0.25 \
        --stats-port 0 >"$work/miner.log" 2>&1 &
    miner=$!; pids+=($miner)
fi
for _ in $(seq 120); do synced && break; sleep 1; done
synced || fail "the node is not synced (it needs new blocks: run Mining's miner, or set H4_MINER_BIN)"
# the miner pauses while the reward is restored and a premature spend is attempted, so the reward cannot mature
# between the DAA check and the attempt. With an external miner (no H4_MINER_BIN) nothing is paused: the attempt is
# then made only if the reward is still immature, and a reward that matures in between makes the run fail, never pass
[ -n "$miner" ] && kill -STOP "$miner"
start_cli_container
cp "$H2_DIR/wallet_h2_payout.backup" "$work/offline/h2.backup"

echo "== restore the H2 backup into a clean profile; the reward is discovered"
SESSION_PW=$PW session w1 alice "$NODE_URL" \
    "pq restore /work/offline/h2.backup" "restored h2-payout" "pq keys list" "batch 0" "pq balance" "^balance total="
grep -q "^utxo $REWARD $REWARD_AMOUNT " <("$OBSERVER_PYTHON" -c 'import json,sys
for l in open(sys.argv[1]): print(json.loads(l)["output"])' "$work/w1.out") || fail "the wallet does not list the H3 reward"
consistent_with_node w1

echo "== maturity: the reward is spent only once the supplied predicate holds"
PREMATURE="not observed: the reward was already mature when H4 started"
if [ "$(dag)" -lt $((REWARD_DAA + MATURITY)) ]; then
    SESSION_PW=$PW session m1 alice "$NODE_URL" "pq open h2-payout" "opened" "pq balance" "^balance total=" \
        "pq send $OTHER $((REWARD_AMOUNT / 2)) 1000000 from=$REWARD" "Insufficient funds"
    grep -q "^utxo $REWARD .*immature" <("$OBSERVER_PYTHON" -c 'import json,sys
for l in open(sys.argv[1]): print(json.loads(l)["output"])' "$work/m1.out") || fail "the immature reward was not flagged"
    observe utxos "$H2_PAYOUT" | "$OBSERVER_PYTHON" -c 'import json,sys; assert sys.argv[1] in json.load(sys.stdin)' "$REWARD" \
        || fail "the reward left the node during the premature attempt"
    PREMATURE="refused while virtual daa < $((REWARD_DAA + MATURITY)); the reward stayed unspent on the node"
fi
if [ "$LABEL" = H4 ] && [[ "$PREMATURE" != refused* ]]; then
    fail "the genuine H3 reward became mature before the required premature-spend assertion"
fi
[ -n "$miner" ] && kill -CONT "$miner"
if [ "$WALLET_PROFILE" = pq-testnet-3 ]; then
    [ "$(dag)" -eq $((REWARD_DAA + MATURITY - 1)) ] || fail "premature attempt did not stay at M-1"
    mine_until_daa "$((REWARD_DAA + MATURITY))"
fi

echo "== bob: a separate wallet with a covered receive address"
SESSION_PW=$BOB_PW session b1 bob "$NODE_URL" "pq create bob" "created wallet" "pq keys generate 3 2 0" "batch 0 generated" \
    "pq backup export /work/offline/bob-b0.wallet" "sha256 [0-9a-f]{64}"
SESSION_PW=$BOB_PW session b2 bob "$NODE_URL" "pq open bob" "opened bob" \
    "pq backup verify 0 /work/offline/bob-b0.wallet" "restores exactly" \
    "pq backup custody 0 $(grab b1 'sha256 ([0-9a-f]{64})') h4: separate directory" "batch 0 covered" \
    "pq receive r1" "^(${WALLET_ADDRESS_PREFIX}[0-9a-z]+)" "pq receive r2" "^(${WALLET_ADDRESS_PREFIX}[0-9a-z]+)"
BOB=$(grab b2 "^(${WALLET_ADDRESS_PREFIX}[0-9a-z]+)")
BOB2=$("$OBSERVER_PYTHON" -c 'import json,os,re,sys
print([m for l in open(sys.argv[1]) for m in re.findall(r"^(" + re.escape(os.environ["WALLET_ADDRESS_PREFIX"]) + r"[0-9a-z]+)$", json.loads(l)["output"], re.M)][-1])' "$work/b2.out")

for _ in $(seq 120); do [ "$(dag)" -ge $((REWARD_DAA + MATURITY)) ] && break; sleep 5; done
[ "$(dag)" -ge $((REWARD_DAA + MATURITY)) ] || fail "the chain did not reach the reward's maturity"
echo "   premature spend: $PREMATURE"

echo "== backup B1 BEFORE any later allocation: a new batch for change and receive, verified, custody"
SESSION_PW=$PW session w2 alice "$NODE_URL" "pq open h2-payout" "opened" "pq keys generate 2 2 0" "batch 1 generated" \
    "pq backup export /work/offline/alice-b1.wallet" "sha256 [0-9a-f]{64}"
SESSION_PW=$PW session w3 alice "$NODE_URL" "pq open h2-payout" "opened" \
    "pq backup verify 1 /work/offline/alice-b1.wallet" "restores exactly" \
    "pq backup custody 1 $(grab w2 'sha256 ([0-9a-f]{64})') h4: copy in a separate directory" "batch 1 covered"

echo "== pay bob from the reward, with change"
PAY1=$(( REWARD_AMOUNT / 4 ))
SESSION_PW=$PW session w4 alice "$NODE_URL" "pq open h2-payout" "opened" "pq send $BOB $PAY1 1000000 from=$REWARD" "^operation $ID [a-z]"
P1_ID=$(grab w4 "^operation ($ID) submitted"); P1=$(grab w4 'submitted: txid=(\w+)')
[ "$(grab w4 'submitted: .* inputs=([0-9a-f:,]+)')" = "$REWARD" ] || fail "p1 does not spend exactly the H3 reward"
if [ "$WALLET_PROFILE" = pq-testnet-3 ]; then
    [ "$(dag)" -eq $((REWARD_DAA + MATURITY)) ] || fail "payment did not submit at M"
    "$OBSERVER_PYTHON" -B "$here/h4_payment.py" "$NODE_GRPC" "$P1" \
        "$(grab w4 'full_hash=([0-9a-f]+)')" "$(grab w4 'witness_sha256=([0-9a-f]+)')" \
        "$REWARD" "$REWARD_AMOUNT" "$BOB" "$PAY1" >"$work/p1-mempool.json" || fail "node differs from original reward payment"
    "$H4_MINER_BIN" --node-url "grpc://$NODE_GRPC" --payout-address "$OTHER" --threads "$WALLET_POW_THREADS" --target-bps 1 \
        --stats-port 0 >>"$work/miner.log" 2>&1 &
    miner=$!; pids+=($miner)
fi
wait_accepted alice "$PW" h2-payout "$P1_ID" w5
P1_FEE=$(grab w5 'accepted .*: .* fee=(\d+)'); P1_CHANGE=$(grab w5 'accepted .*: .* change=(\d+)')
[ $((PAY1 + P1_FEE + P1_CHANGE)) = "$REWARD_AMOUNT" ] || fail "p1 amounts do not add up to the reward"
observe utxos "$H2_PAYOUT" | "$OBSERVER_PYTHON" -c 'import json,sys; assert sys.argv[1] not in json.load(sys.stdin)' "$REWARD" \
    || fail "the H3 reward is still unspent on the node"
observe utxos "$BOB" | "$OBSERVER_PYTHON" -c 'import json,sys; u=json.load(sys.stdin)
assert u.get(sys.argv[1]+":0", [0])[0] == int(sys.argv[2]), u' "$P1" "$PAY1" || fail "bob does not hold p1 on the node"
echo "   H3 reward $REWARD spent by p1 $P1: bob $PAY1 + fee $P1_FEE + change $P1_CHANGE = $REWARD_AMOUNT, confirmed on the node"

echo "== receive: bob pays alice back to a receive address allocated after B1"
SESSION_PW=$PW session w6 alice "$NODE_URL" "pq open h2-payout" "opened" "pq receive h4" "^(${WALLET_ADDRESS_PREFIX}[0-9a-z]+)"
ALICE_R=$(grab w6 "^(${WALLET_ADDRESS_PREFIX}[0-9a-z]+)")
PAY2=$(( PAY1 / 2 ))
SESSION_PW=$BOB_PW session b3 bob "$NODE_URL" "pq open bob" "opened bob" "pq send $ALICE_R $PAY2 1000000" "^operation $ID [a-z]"
P2_ID=$(grab b3 "^operation ($ID) submitted"); P2=$(grab b3 'submitted: txid=(\w+)')
[ "$(grab b3 'submitted: .* inputs=([0-9a-f:,]+)')" = "$P1:0" ] || fail "p2 does not spend exactly the p1 receipt"
wait_accepted bob "$BOB_PW" bob "$P2_ID" b4
P2_FEE=$(grab b4 'accepted .*: .* fee=(\d+)'); P2_CHANGE=$(grab b4 'accepted .*: .* change=(\d+)')
[ $((PAY2 + P2_FEE + P2_CHANGE)) = "$PAY1" ] || fail "p2 amounts do not add up"
observe utxos "$ALICE_R" | "$OBSERVER_PYTHON" -c 'import json,sys; u=json.load(sys.stdin)
assert {k: v[0] for k, v in u.items()} == {sys.argv[1]+":0": int(sys.argv[2])}, u' "$P2" "$PAY2" || fail "alice's receive on the node"

echo "== device loss: remove alice's profile; restore B1 into a clean profile"
rm -rf "$work/alice"
SESSION_PW=$PW session w7 alice2 "$NODE_URL" \
    "pq restore /work/offline/alice-b1.wallet" "restored h2-payout" "pq keys list" "batch 1" "pq balance" "^balance total=" \
    "pq resume $P1_ID" "no payment operation"
"$OBSERVER_PYTHON" - "$work/w7.out" "$ALICE_R" "$P1" "$P1_CHANGE" "$P2" "$PAY2" <<'PY' || fail "B1 does not cover a later exposed key"
import json, os, re, sys
out = "\n".join(json.loads(l)["output"] for l in open(sys.argv[1]))
alice_r, p1, p1_change, p2, pay2 = sys.argv[2:]
keys = set(re.findall(r"(" + re.escape(os.environ["WALLET_ADDRESS_PREFIX"]) + r"[0-9a-z]+) (?:fresh|retired|allocated to \S+)$", out, re.M))
assert alice_r in keys, "the receive address handed out after B1 is not in B1"
utxos = {f"{m[0]}:{m[1]}": int(m[2]) for m in re.findall(r"^utxo (\w+):(\d+) (\d+) ", out, re.M)}
assert utxos.get(f"{p1}:1") == int(p1_change), ("p1's change (a key allocated after B1) was not recovered", utxos.get(f"{p1}:1"))
assert utxos.get(f"{p2}:0") == int(pay2), "the payment received after B1 was not recovered"
print(f"   B1 covers the later change {p1}:1 = {p1_change} and receive {p2}:0 = {pay2}")
PY
consistent_with_node w7

echo "== spend the recovered funds (a new covered batch for change)"
SESSION_PW=$PW session w8 alice2 "$NODE_URL" "pq open h2-payout" "opened" "pq keys generate 0 2 0" "batch 2 generated" \
    "pq backup export /work/offline/alice-b2.wallet" "sha256 [0-9a-f]{64}"
PAY3=$(( P1_CHANGE + PAY2 / 2 ))   # needs both recovered outputs
SESSION_PW=$PW session w9 alice2 "$NODE_URL" "pq open h2-payout" "opened" \
    "pq backup verify 2 /work/offline/alice-b2.wallet" "restores exactly" \
    "pq backup custody 2 $(grab w8 'sha256 ([0-9a-f]{64})') h4: copy in a separate directory" "batch 2 covered" \
    "pq send $BOB2 $PAY3 1000000 from=$P1:1,$P2:0" "^operation $ID [a-z]"
P3_ID=$(grab w9 "^operation ($ID) submitted"); P3=$(grab w9 'submitted: txid=(\w+)'); P3_INPUTS=$(grab w9 'submitted: .* inputs=([0-9a-f:,]+)')
[ "$(echo "$P3_INPUTS" | tr ',' '\n' | sort | tr '\n' ' ')" = "$(printf '%s\n' "$P1:1" "$P2:0" | sort | tr '\n' ' ')" ] \
    || fail "p3 does not spend exactly the recovered change and receipt ($P3_INPUTS)"
wait_accepted alice2 "$PW" h2-payout "$P3_ID" w10
P3_FEE=$(grab w10 'accepted .*: .* fee=(\d+)'); P3_CHANGE=$(grab w10 'accepted .*: .* change=(\d+)')
[ $((PAY3 + P3_FEE + P3_CHANGE)) = $((P1_CHANGE + PAY2)) ] || fail "p3 amounts do not add up"
observe utxos "$BOB2" | "$OBSERVER_PYTHON" -c 'import json,sys; u=json.load(sys.stdin)
assert {k: v[0] for k, v in u.items()} == {sys.argv[1]+":0": int(sys.argv[2])}, u' "$P3" "$PAY3" || fail "bob's recovered-funds payment on the node"

# A virtual-only acceptance is not the closed prefix that Services indexes.
selected_checkpoint() {
    local mode=selected
    if [ "$WALLET_PROFILE" = pq-testnet-3 ]; then mode=selected-context; fi
    observe "$mode" "$GENESIS" "${REWARD%:*}" "$P1" "$P2" "$P3" | "$OBSERVER_PYTHON" -c '
import json,sys
r=json.load(sys.stdin)
assert set(r["accepted"]) == set(sys.argv[1:]), r
print(json.dumps(r, sort_keys=True))' "${REWARD%:*}" "$P1" "$P2" "$P3"
}
for _ in $(seq 60); do
    selected_checkpoint >"$work/selected.json" 2>/dev/null && break
    sleep 2
done
selected_checkpoint >"$work/selected.json" || fail "H4 is not selected-chain accepted"
if [ -n "$miner" ]; then
    kill -TERM "$miner"
    wait "$miner" 2>/dev/null || true
    pids=()
    miner=""
fi
selected_checkpoint >"$work/selected.json" || fail "H4 lost selected-chain acceptance at the paused checkpoint"

# Qualified H4 must still refer to the exact Mining head whose H3 artifact was consumed: PR #34's live head in
# sibling mode, or the fixed same-checkout commit H4_MINING_COMMIT in combined mode (master), never PR #34 there.
if [ -n "${H4_EXPECTED_MINING_HEAD:-}" ]; then
    if [ -n "${H4_MINING_COMMIT:-}" ]; then
        current_mining_head="$H4_MINING_COMMIT"
    else
        command -v gh >/dev/null 2>&1 || fail "gh is required for the final H3 provenance check"
        current_mining_head="$(gh pr view 34 -R qaspa-org/qaspa --json headRefOid -q .headRefOid)"
    fi
    [ "$current_mining_head" = "$H4_EXPECTED_MINING_HEAD" ] || fail "Mining HEAD changed during H4: $H4_EXPECTED_MINING_HEAD -> $current_mining_head"
fi

"$OBSERVER_PYTHON" - "$work/h4-receipt.json" <<PY
import json
json.dump({
    "label": "$LABEL", "h3_receipt": json.load(open("$receipt")),
    "wallet_commit": "$(git -C "$here" rev-parse HEAD)",
    "selected_checkpoint": json.load(open("$work/selected.json")),
    "h2_fixture": "$H2_REFERENCE",
    **({"maturity_boundary": {"refused_at": $((REWARD_DAA + MATURITY - 1)), "submitted_at": $((REWARD_DAA + MATURITY)),
                              "original": json.load(open("$work/p1-mempool.json"))}} if "$WALLET_PROFILE" == "pq-testnet-3" else {}),
    "reward": {"outpoint": "$REWARD", "amount": $REWARD_AMOUNT, "premature_spend": "$PREMATURE"},
    "pay_with_change": {"operation": "$P1_ID", "txid": "$P1", "to": "$BOB", "amount": $PAY1, "fee": $P1_FEE, "change": $P1_CHANGE},
    "receive_after_backup": {"txid": "$P2", "to": "$ALICE_R", "amount": $PAY2, "fee": $P2_FEE, "change": $P2_CHANGE},
    "restore": {"backup": "B1 (batch 1, made before the change and receive allocations)", "recovered": ["$P1:1", "$P2:0"]},
    "spend_recovered": {"operation": "$P3_ID", "txid": "$P3", "to": "$BOB2", "amount": $PAY3, "fee": $P3_FEE, "change": $P3_CHANGE, "inputs": "$P3_INPUTS"},
}, open("$work/h4-receipt.json", "w"), indent=2)
PY
cat "$work"/*.out >"$work/transcript.jsonl"
if [ -n "${H4_RECEIPT_OUT:-}" ]; then
    # Only the public receipt, not wallet profiles, backup material or transcripts.
    cp "$work/h4-receipt.json" "$H4_RECEIPT_OUT"
fi
if [ -n "${H4_WORK_DIR_OUT:-}" ]; then
    # Private local path only; never upload wallet profiles, keys or this pointer.
    printf '%s\n' "$work" >"$H4_WORK_DIR_OUT"
fi
echo "== $LABEL PASS (receipt $work/h4-receipt.json, transcript $work/transcript.jsonl)"

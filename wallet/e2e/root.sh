#!/usr/bin/env bash
# PQ root wallet E2E (docs/product/execution/PQ_ROOT_WALLET_PLAN.md A9) on a real pq-devnet-1 node through the
# supported CLI path: an empty wallet gets a 24-word root (no address before confirmation), mined rewards reach its
# derived payout, the words alone recover the root over its whole range into a new wallet whose balance equals the
# node's, and after the explicit reuse acknowledgement that wallet pays with change to its recovery change address.
# A recovered wallet also shows a reward it cannot spend before maturity, and follows a reorg that removes rewards and
# a payment of its own. Every amount is checked against the node by observe.py. The root is a disposable test root
# (candidate derivation v1): its words stay in the work directory, never in a transcript or an artifact.
#
# Needs: KASPAD_BIN, MINER_BIN (host builds), CLI_LINUX_BIN (linux/amd64 kaspa-cli), OBSERVER_PYTHON, Docker.
# Optional: QASPA_OLD_CLI_BIN, QASPA_OLD_CLI_SOURCE, QASPA_OLD_CLI_SHA256 (an older linux/amd64 kaspa-cli whose newest
# readable payload is 3): it must refuse a wallet that holds a root and a backup of it without writing anything, and
# this CLI must open a wallet and a backup that the older one wrote, with every key and its funds (F5).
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
B_RPC=$((RPC_PORT + 10)); B_BORSH=$((BORSH_PORT + 10)); B_P2P=$((P2P_PORT + 10)); B_P2P_ALONE=$((P2P_PORT + 12))
MATURITY_DAA=10   # pq-devnet-1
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
mine() { # seconds to the given payout address [on the node with this RPC port]
    "$MINER_BIN" --node-url "grpc://127.0.0.1:${3:-$RPC_PORT}" --payout-address "$1" --threads 2 --target-bps 1 \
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
session r2b alice "$NODE_URL" "pq open alice" "opened alice" "pq backup export /work/alice-root.wallet" "sha256 [0-9a-f]{64}"
cp "$work/alice-root.wallet" "$work/offline/alice-root.wallet"   # an export made before any later address is funded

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

echo "== late funds after the recovery: slots 1024 and 2047, never handed out, across large unpaid gaps"
FAR=$(grab r4 "^\s*batch \d+ Recovered slot 1024 ($ADDR) ")
LAST=$(grab r4 "^\s*batch \d+ Recovered slot 2047 ($ADDR) ")
mine "$FAR" 6
mine "$LAST" 6
[ "$(observe utxos "$FAR")" != "{}" ] && [ "$(observe utxos "$LAST")" != "{}" ] || fail "no reward reached slots 1024/2047"
session r4b carol "$NODE_URL" "pq open carol" "opened carol" "pq keys list" "recovery mode" "pq balance" "^balance total="
balance_matches_node r4b
"$OBSERVER_PYTHON" - "$work/r4b.out" "$FAR" "$LAST" <<'PY' || fail "the recovered wallet does not show the late funds at slots 1024/2047"
import json, re, sys
out = "\n".join(json.loads(l)["output"] for l in open(sys.argv[1]))
owned = {m for m in re.findall(r"^utxo \w+:\d+ \d+ (\S+)", out, re.M)}
assert sys.argv[2] in owned and sys.argv[3] in owned, owned
PY

echo "== the newest late reward is still immature in the recovered wallet"
maturity_matches_rule r4b "$MATURITY_DAA" >/dev/null || fail "the recovered wallet's maturity differs from the consensus rule"
read -r YOUNG YOUNG_DAA <<<"$("$OBSERVER_PYTHON" - "$work/r4b.out" <<'PY'
import json, re, sys
out = "\n".join(json.loads(l)["output"] for l in open(sys.argv[1]))
daa, outpoint = max((int(d), o) for o, d in re.findall(r"^utxo (\w+:\d+) \d+ \S+ daa=(\d+) immature", out, re.M))
print(outpoint, daa)
PY
)"

echo "== the export made before those funds, restored as a file, watches them too"
session r4c dave "$NODE_URL" "pq restore /work/offline/alice-root.wallet" "restored" "pq keys list" "recovery mode" \
    "pq balance" "^balance total="
balance_matches_node r4c
"$OBSERVER_PYTHON" - "$work/r4b.out" "$work/r4c.out" <<'PY' || fail "the restored export misses funds the words found"
import json, re, sys
total = lambda path: re.search(r"^balance total=(\d+)", "\n".join(json.loads(l)["output"] for l in open(path)), re.M)[1]
assert total(sys.argv[1]) == total(sys.argv[2]), (total(sys.argv[1]), total(sys.argv[2]))
PY

echo "== recovery: no payment (send-all included) before the reuse acknowledgement, then payments with change to slot 1"
session r5 carol "$NODE_URL" \
    "pq open carol" "opened carol" \
    "pq send-all $DEST 1000000" "pq root confirm" \
    "pq send $DEST 123456789 1000000" "pq root confirm" \
    "pq root confirm test: recovery reuse acknowledged" "recovery confirmed" \
    "pq send $DEST 23456789 1000000 from=$YOUNG" "Insufficient funds" \
    "pq send $DEST 123456789 1000000" "^operation $ID [a-z]"
P1_ID=$(grab r5 "^operation ($ID) [a-z]")
mine "$PAYOUT" 8
session r6 carol "$NODE_URL" "pq open carol" "opened carol" "pq status $P1_ID" "^operation $P1_ID accepted" \
    "pq keys list" "recovery mode"
CHANGE=$(grab r6 "^\s*batch \d+ Change slot 1 ($ADDR) ")
"$OBSERVER_PYTHON" - "$(observe utxos "$DEST")" "$(observe utxos "$CHANGE")" <<'PY' || fail "the node does not hold the payment and its change"
import json, sys
dest, change = (json.loads(v) for v in sys.argv[1:])
assert any(v[0] == 123456789 and not v[2] for v in dest.values()), dest
assert change and all(not v[2] for v in change.values()), change
PY
echo "== a second payment spends the reward refused above, now mature, and reuses the same recovery change address"
virtual_daa() { observe dag | "$OBSERVER_PYTHON" -c 'import json,sys; print(json.load(sys.stdin)["virtual_daa"])'; }
for _ in $(seq 10); do [ "$(virtual_daa)" -ge $((YOUNG_DAA + MATURITY_DAA)) ] && break; mine "$PAYOUT" 5; done
session r7 carol "$NODE_URL" "pq open carol" "opened carol" "pq send $DEST 23456789 1000000 from=$YOUNG" "^operation $ID [a-z]"
P2_ID=$(grab r7 "^operation ($ID) [a-z]")
mine "$PAYOUT" 8
session r8 carol "$NODE_URL" "pq open carol" "opened carol" "pq status $P2_ID" "^operation $P2_ID accepted"
"$OBSERVER_PYTHON" - "$(observe utxos "$DEST")" "$(observe utxos "$CHANGE")" <<'PY' || fail "the second payment or its change is missing"
import json, sys
dest, change = (json.loads(v) for v in sys.argv[1:])
assert any(v[0] == 23456789 for v in dest.values()), dest
assert len(change) >= 2, change
PY

echo "== reorg after the recovery: node B forks, A gives the recovered wallet rewards and accepts its payment, B's heavier branch wins"
LOSING=$(grab r4 "^\s*batch \d+ Recovered slot 5 ($ADDR) ")
WINNING=$(grab r4 "^\s*batch \d+ Recovered slot 6 ($ADDR) ")
start_b $B_P2P --connect=127.0.0.1:$P2P_PORT
for _ in $(seq 120); do same_dag && break; sleep 1; done
same_dag || fail "node B did not sync"
stop_b
session g1 carol "$NODE_URL" "pq open carol" "opened carol" "pq send $DEST 345678901 1000000" "^operation $ID submitted"
P3_ID=$(grab g1 "^operation ($ID) submitted")
P3=$(grab g1 'submitted: txid=(\w+)')
mine "$LOSING" 8
session g2 carol "$NODE_URL" "pq open carol" "opened carol" "pq status $P3_ID" "^operation $P3_ID accepted" \
    "pq keys list" "recovery mode" "pq balance" "^balance total="
balance_matches_node g2
observe utxos "$LOSING" >"$work/losing-before.json"

start_b $B_P2P_ALONE   # A cannot dial this port: B mines alone
for _ in $(seq 60); do sink $B_RPC >/dev/null 2>&1 && break; sleep 1; done
mine "$WINNING" 40 $B_RPC
stop_b
start_b $B_P2P_ALONE --connect=127.0.0.1:$P2P_PORT
for _ in $(seq 180); do same_dag && break; sleep 1; done
same_dag || fail "A and B did not converge after the reorg"
session g3 carol "$NODE_URL" "pq open carol" "opened carol" "pq status $P3_ID" "^operation $P3_ID [a-z]" \
    "pq keys list" "recovery mode" "pq balance" "^balance total="
balance_matches_node g3
"$OBSERVER_PYTHON" - "$work/losing-before.json" "$(observe utxos "$LOSING")" "$(observe utxos "$WINNING")" \
    "$(observe selected --current "$P3")" "$P3" "$(op_state g3 "$P3_ID")" <<'PY' || fail "the reorg did not remove the rewards, or the payment state differs from the node"
import json, sys
before, after, winning, selected = json.load(open(sys.argv[1])), *map(json.loads, sys.argv[2:5])
txid, state = sys.argv[5:]
assert before and winning and not before.keys() & after.keys(), (before, after, winning)
assert (state == "accepted") == (txid in selected["accepted"]), (state, selected)
print(f"   {len(before)} rewards of the losing branch are gone, {len(winning)} of the winning one count; payment {state}")
PY

echo "== after the reorg: the words alone find the same balance, and the payment is accepted with its original transaction"
session g4 grace "$NODE_URL" "pq create grace" "created wallet" "pq root restore" "2048 slots retained" \
    "pq keys list" "recovery mode" "pq balance" "^balance total="
balance_matches_node g4
mine "$PAYOUT" 10
session g5 carol "$NODE_URL" "pq open carol" "opened carol" "pq status $P3_ID" "^operation $P3_ID accepted" \
    "pq keys list" "recovery mode" "pq balance" "^balance total="
balance_matches_node g5
[ "$(grab g5 'txid=(\w+)')" = "$P3" ] || fail "the reorg changed the payment's transaction"
"$OBSERVER_PYTHON" - "$work/g3.out" "$work/g4.out" "$(observe utxos "$DEST")" "$P3" <<'PY' || fail "balance or payment after the reorg"
import json, re, sys
total = lambda path: re.search(r"^balance total=(\d+)", "\n".join(json.loads(l)["output"] for l in open(path)), re.M)[1]
assert total(sys.argv[1]) == total(sys.argv[2]) != "0", (total(sys.argv[1]), total(sys.argv[2]))
dest = json.loads(sys.argv[3])
assert dest[f"{sys.argv[4]}:0"][0] == 345678901 and [v[0] for v in dest.values()].count(345678901) == 1, dest
PY
echo "== ROOT_RECOVERY_REORG_PASS: a reward refused before maturity was spent after it; rewards and payment $P3_ID followed the reorg, same balance from the words"
if [ -z "${QASPA_OLD_CLI_BIN:-}" ]; then
    echo "== OLD_READER_ROOT_NOT_RUN: no older CLI was given"
else
    echo "== actual older CLI: refuses a wallet with a root, and a backup of it, without writing"
    : "${QASPA_OLD_CLI_SOURCE:?}" "${QASPA_OLD_CLI_SHA256:?}"
    [ "$(sha256sum "$QASPA_OLD_CLI_BIN" | cut -d' ' -f1)" = "$QASPA_OLD_CLI_SHA256" ] || fail "the older CLI is not the declared binary"
    cp "$QASPA_OLD_CLI_BIN" "$work/cli/old-kaspa-cli"
    mkdir -p "$work/oldreader"
    file_sha() { sha256sum "$1" | cut -d' ' -f1; }
    live="$work/alice/.kaspa/alice.wallet"
    live_sha=$(file_sha "$live"); backup_sha=$(file_sha "$work/offline/alice-root.wallet")
    # old_session <name> <home> <scope> [<command> <expected regex>]...: one session of the older CLI
    old_session() {
        local name=$1 home=$2 scope=$3; shift 3
        "$OBSERVER_PYTHON" - "$work/r2b.json" "$work/$name.json" "$@" <<'PY'
import json, sys
steps = json.load(open(sys.argv[1]))[:2]   # the same network and node as every other session
rest = sys.argv[3:]
json.dump(steps + [[rest[i], rest[i + 1]] for i in range(0, len(rest), 2)], open(sys.argv[2], "w"))
PY
        docker exec "$ctr" python3 /drv/reader_resources.py /work/cli/old-kaspa-cli "/work/$home" "$PW" "/work/$name.json" \
            "/work/$name-resources.json" 2 "$scope" "$QASPA_OLD_CLI_SOURCE" 0 \
            >"$work/$name.out" 2>&1 || { cat "$work/$name.out"; fail "older CLI session $name"; }
        echo "   session $name ok"
    }
    refusal="expected\s+version\s+at\s+most\s+'3'\s+received\s+'4'"
    old_session old1 alice "refusal of a root wallet; no downgrade support" "pq open alice" "$refusal"
    old_session old2 oldreader "refusal of a root wallet; no downgrade support" \
        "pq restore /work/offline/alice-root.wallet" "$refusal"
    [ "$(file_sha "$live")" = "$live_sha" ] || fail "the older CLI changed the live root wallet"
    [ "$(file_sha "$work/offline/alice-root.wallet")" = "$backup_sha" ] || fail "the older CLI changed the backup"
    [ -z "$(find "$work/oldreader" -name '*.wallet' -print)" ] || fail "the refused restore left a wallet file"
    session r9 alice "$NODE_URL" "pq open alice" "opened alice" "pq keys list" "confirmed; ordinary slots issued 2" \
        "pq balance" "^balance total="
    balance_matches_node r9
    echo "== OLD_READER_ROOT_REFUSAL_PASS: source=$QASPA_OLD_CLI_SOURCE sha256=$QASPA_OLD_CLI_SHA256; live wallet and backup unchanged"

    echo "== this CLI: opens a wallet and a backup that the older CLI wrote, with every key, and receives on them"
    old_session old3 erin "writes a payload 3 wallet and its backup" \
        "pq create erin" "created wallet" \
        "pq keys generate 2 1 1" "batch 0 generated" \
        "pq backup export /work/offline/erin-old.wallet" "sha256 [0-9a-f]{64}" \
        "pq keys list" " Payout $ADDR "
    old_backup_sha=$(file_sha "$work/offline/erin-old.wallet")
    session r10 erin "$NODE_URL" "pq open erin" "opened erin" "pq keys list" "batch 0" \
        "pq backup verify 0 /work/offline/erin-old.wallet" "restores exactly" \
        "pq backup custody 0 $old_backup_sha test: disposable copy written by the older CLI" "batch 0 covered" \
        "pq payout" "^($ADDR)"
    OLD_PAYOUT=$(grab r10 "^($ADDR)")
    mine "$OLD_PAYOUT" 6
    [ "$(observe utxos "$OLD_PAYOUT")" != "{}" ] || fail "no reward reached the key made by the older CLI"
    session r11 erin "$NODE_URL" "pq open erin" "opened erin" "pq keys list" "batch 0" "pq balance" "^balance total="
    balance_matches_node r11
    session r12 frank "$NODE_URL" "pq restore /work/offline/erin-old.wallet" "restored" "pq keys list" "batch 0" \
        "pq balance" "^balance total="
    balance_matches_node r12
    "$OBSERVER_PYTHON" - "$ADDR" "$OLD_PAYOUT" "$work"/{old3,r10,r11,r12}.out <<'PY' || fail "keys or funds written by the older CLI differ"
import json, re, sys
pattern, payout, paths = sys.argv[1], sys.argv[2], sys.argv[3:]
outs = ["\n".join(json.loads(l)["output"] for l in open(p) if l.startswith("{")) for p in paths]
keys = [set(re.findall(r"^\s*batch (\d+) (\w+) (" + pattern + ") ", out, re.M)) for out in outs]
assert sorted(role for _, role, _ in keys[0]) == ["Change", "Payout", "Receive", "Receive"], keys[0]
assert all(k == keys[0] for k in keys), keys
assert ("0", "Payout", payout) in keys[0], payout
totals = [re.search(r"^balance total=(\d+)", out, re.M)[1] for out in outs[2:]]
assert totals[0] == totals[1] != "0", totals
PY
    [ "$(file_sha "$work/offline/erin-old.wallet")" = "$old_backup_sha" ] || fail "this CLI changed the older backup"
    echo "== OLD_WALLET_READ_PASS: source=$QASPA_OLD_CLI_SOURCE; same 4 keys, funded payout, backup restored with the same balance"
fi
echo "== PQ_ROOT_WALLET_PASS: root created and confirmed, rewards to its payout, words-only recovery over 2048 slots with the node's balance, late funds at slots 1024/2047, a pre-funding export restored with the same balance, send-all and send refused before the reuse acknowledgement, payments $P1_ID and $P2_ID with change to recovery slot 1 accepted"

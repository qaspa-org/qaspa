#!/usr/bin/env bash
# Wallet Stage B funded scenario through the supported CLI path (`kaspa-cli pq ...`) on a real node:
# keys + verified backup -> covered payout -> mined rewards mature -> pay with change -> lost submission and process
# kill between the durable marker and the RPC -> resume with the original bytes -> restore the earlier backup into a
# clean profile -> discover the recovered funds -> spend them -> lost acknowledgement (the node accepts the submission,
# its reply is dropped, the CLI is killed; restart, backup restore and reconcile keep the original operation). Every
# amount is checked against the node over gRPC by observe.py, which shares no code with the wallet.
#
# Funding: by default this script runs its own miner to the wallet's payout address (a REHEARSAL, not H4). H4 uses
# Mining's H3 receipt for the reward instead; see the Wallet PR.
# WALLET_E2E_PROFILE=pq-testnet-2 or pq-testnet-3 selects a Testnet profile and stops after the first three
# payments, clean node restart and stale wallet recovery. The public candidate uses its actual PoW and 1000-DAA
# maturity and a real loopback peer required by Testnet readiness, with no funding injection or clock adjustment.
# Both profiles create fresh encrypted/covered keys and use no H2/H3
# handoff. The default pilot retains the full existing rehearsal and its original fixture identities.
#
# Needs: KASPAD_BIN, MINER_BIN (host builds), CLI_LINUX_BIN (linux/amd64 kaspa-cli: compact PQ signing is Linux x86_64
# only), OBSERVER_PYTHON (Python with grpcio/protobuf for services/indexer/kaspad), Docker with linux/amd64.
set -euo pipefail
unset PYTHONOPTIMIZE
: "${KASPAD_BIN:?}" "${MINER_BIN:?}" "${CLI_LINUX_BIN:?}" "${OBSERVER_PYTHON:?}"
here="$(cd "$(dirname "$0")" && pwd)"
# Profile selection is closed and occurs before a work directory, node, miner or container is created.
# shellcheck source=lib.sh
source "$here/lib.sh"
wallet_select_profile "${WALLET_E2E_PROFILE:-pq-devnet-1}"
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
    if [ -n "${WALLET_E2E_OUTPUT_DIR:-}" ]; then
        if ! mkdir -p "$WALLET_E2E_OUTPUT_DIR"; then
            echo "wallet evidence export: could not create output directory" >&2
            status=1
        else
            # An explicit public-data list only: never copy encrypted wallet files, seeds, or working profiles.
            for name in compiled-profile.json funding-dag.json funding-utxos.json public-funding.json \
                a3-scan-receipt.json a3-resources.json a3.stderr \
                public-peer.log public-peer-funded.json public-peer-reopened.json \
                payment-selected.json payment-selected.err node.log miner.log restart-addresses.txt \
                public-before-restart.json public-after-restart.json restart-dag-before.json restart-dag-after.json; do
                if [ -f "$work/$name" ] && ! cp "$work/$name" "$WALLET_E2E_OUTPUT_DIR/"; then
                    echo "wallet evidence export failed: $name" >&2
                    status=1
                fi
            done
        fi
    fi
    for p in "${pids[@]}"; do kill "$p" 2>/dev/null || true; done
    stop_cli_container
    exit "$status"
}
trap cleanup EXIT
NODE_GRPC="127.0.0.1:$RPC_PORT"
MATURITY_DAA=10
MINER_TARGET_BPS=1
if [ "$WALLET_PROFILE" != pq-devnet-1 ]; then
    MATURITY_DAA=1000
    MINER_TARGET_BPS=10
fi

# Inspect the actual release executable before starting it. The approved numbers below are an independent test
# expectation, while the fixed identity comes from the shared public fixture.
"$KASPAD_BIN" "$WALLET_NODE_FLAG" --print-pq-profile >"$work/compiled-profile.json"
EXPECTED_GENESIS=$("$OBSERVER_PYTHON" - "$here/../../testing/fixtures/pq_address_profiles_v1.json" \
    "$work/compiled-profile.json" "$WALLET_PROFILE" "$WALLET_CLI_NETWORK" "$MATURITY_DAA" <<'PY'
import json, sys
from pathlib import Path
profiles = [p for p in json.load(open(sys.argv[1]))['profiles'] if p['profile'] == sys.argv[3]]
if sys.argv[3] == 'pq-testnet-3':
    profiles = [json.loads(Path(sys.argv[1]).with_name('pq_testnet3.json').read_bytes())]
assert len(profiles) == 1
fixture = profiles[0]
actual = json.load(open(sys.argv[2]))
identity, timing = actual['identity'], actual['timing_and_consensus']
expected_network = 'devnet' if sys.argv[3] == 'pq-devnet-1' else sys.argv[4]
assert fixture['network_id'] == expected_network == identity['network_id']
assert identity['profile_name'] == fixture['profile']
assert identity['genesis']['hash'] == fixture['genesis_hash']
assert identity['chain_id'] == fixture['chain_id']
assert identity['genesis']['spendable_outputs'] == 0
if sys.argv[3] == 'pq-testnet-3':
    assert identity['admission_contract_version'] == fixture['admission_version'] == 3
    assert actual['authorization']['suite'] == fixture['suite_byte'] == 2
    assert actual['authorization']['signature_script_bytes'] == 7226
    assert identity['address_hrp'] == fixture['hrp'] and actual['state_commitment']['scheme'] == 'quhash-v1'
assert timing['effective_bps_at_genesis'] == 10 and not timing['skip_proof_of_work']
assert timing['coinbase_maturity_daa_score'] == sys.argv[5]
assert not any(actual['build_features'].values())
print(fixture['genesis_hash'])
PY
)

echo "== work $work; profile $WALLET_PROFILE"
start_a() {
    "$KASPAD_BIN" "$WALLET_NODE_FLAG" --utxoindex --enable-unsynced-mining --nologfiles --disable-upnp --nodnsseed \
        --appdir="$work/node" --rpclisten=127.0.0.1:$RPC_PORT --rpclisten-borsh=127.0.0.1:$BORSH_PORT \
        --listen=127.0.0.1:$P2P_PORT >>"$work/node.log" 2>&1 &
    node_a=$!; pids+=($node_a)
}
start_a
for _ in $(seq 60); do observe dag >/dev/null 2>&1 && break; sleep 1; done
observe dag >/dev/null || fail "node did not start"
[ "$(observe genesis "$EXPECTED_GENESIS")" = '{"found": true, "parentless": true}' ] || fail "genesis differs from the fixed profile"

# Public Testnet readiness requires an actual P2P connection even when unsynced mining is explicitly enabled.
# Keep its companion local and on the same compiled profile; controlled Devnet scenarios remain unchanged.
PUBLIC_PEER_RPC=$((RPC_PORT + 2))
PUBLIC_PEER_P2P=$((P2P_PORT + 2))
start_public_peer() {
    "$KASPAD_BIN" "$WALLET_NODE_FLAG" --utxoindex --nologfiles --disable-upnp --nodnsseed \
        --appdir="$work/public-peer" --rpclisten=127.0.0.1:$PUBLIC_PEER_RPC \
        --listen=127.0.0.1:$PUBLIC_PEER_P2P --connect=127.0.0.1:$P2P_PORT >>"$work/public-peer.log" 2>&1 &
    public_peer_pid=$!; pids+=("$public_peer_pid")
}
stop_public_peer() {
    kill -INT "$public_peer_pid"
    local status=0
    wait "$public_peer_pid" || status=$?
    [ "$status" -eq 0 ] || fail "public-profile companion did not shut down cleanly (exit $status)"
    local active=()
    for pid in "${pids[@]}"; do [ "$pid" = "$public_peer_pid" ] || active+=("$pid"); done
    pids=("${active[@]}")
}
wait_public_pair() { # named public receipt, while mining is stopped
    local stage=$1
    local addresses=("$PAYOUT")
    if [ "$stage" = reopened ]; then addresses=("${checkpoint_addresses[@]}"); fi
    for _ in $(seq 60); do
        kill -0 "$public_peer_pid" || fail "public-profile companion exited"
        if "$OBSERVER_PYTHON" - "$here" "$NODE_GRPC" "127.0.0.1:$PUBLIC_PEER_RPC" \
            "$work/compiled-profile.json" "$stage" "${addresses[@]}" <<'PY' >"$work/public-peer-$stage.json"
import hashlib, json, sys
sys.path.insert(0, sys.argv[1])
from observe import rpc
identity = json.load(open(sys.argv[4]))['identity']
nodes, snapshots = [], []
for role, target in zip(('wallet_node', 'companion'), sys.argv[2:4]):
    info = rpc(target, 'getServerInfoRequest')['getServerInfoResponse']
    peers = rpc(target, 'getConnectedPeerInfoRequest')['getConnectedPeerInfoResponse']
    dag = rpc(target, 'getBlockDagInfoRequest')['getBlockDagInfoResponse']
    utxos = rpc(target, 'getUtxosByAddressesRequest', {'addresses': sys.argv[6:]})['getUtxosByAddressesResponse']
    assert not any(response.get('error') for response in (info, peers, dag, utxos))
    assert info['networkId'] == identity['network_id'] in ('testnet-2', 'testnet-3')
    assert info['pqChainId'] == identity['chain_id'] and info['genesisHash'] == identity['genesis']['hash']
    assert info.get('isSynced') and info.get('hasUtxoIndex') and len(peers.get('infos', [])) == 1
    nodes.append({'role': role, 'synced': True, 'connected_peers': 1, 'sink': dag['sink'],
                  'virtual_daa': int(dag.get('virtualDaaScore', 0)), 'blocks': int(dag.get('blockCount', 0))})
    snapshots.append(sorted(utxos.get('entries', []), key=lambda entry:
                            (entry['outpoint']['transactionId'], int(entry['outpoint'].get('index', 0)))))
assert all(nodes[0][key] == nodes[1][key] for key in ('sink', 'virtual_daa', 'blocks'))
assert snapshots[0] and snapshots[0] == snapshots[1], 'complete watched UTXO checkpoints disagree'
print(json.dumps({'stage': sys.argv[5], 'profile': identity['profile_name'], 'network_id': identity['network_id'],
                  'chain_id': identity['chain_id'], 'genesis': identity['genesis']['hash'], 'nodes': nodes,
                  'watched_addresses': sys.argv[6:], 'utxo_count': len(snapshots[0]),
                  'utxo_snapshot_sha256': hashlib.sha256(json.dumps(snapshots[0], sort_keys=True,
                      separators=(',', ':')).encode()).hexdigest()}))
PY
        then return; fi
        sleep 1
    done
    fail "public-profile pair did not become connected, synced and agree on the stopped chain ($stage)"
}
if [ "$WALLET_PROFILE" != pq-devnet-1 ]; then start_public_peer; fi

start_cli_container

NODE_URL="ws://host.docker.internal:$BORSH_PORT"
PROXY_URL="ws://host.docker.internal:$PROXY_PORT"

start_wallet_miner() {
    "$MINER_BIN" --node-url "grpc://127.0.0.1:$RPC_PORT" --payout-address "$PAYOUT" --threads "$WALLET_POW_THREADS" --target-bps "$MINER_TARGET_BPS" \
        --stats-port 0 >>"$work/miner.log" 2>&1 &
    wallet_miner_pid=$!
    pids+=("$wallet_miner_pid")
}
stop_wallet_miner() {
    if [ "$WALLET_PROFILE" != pq-devnet-1 ]; then
        # The miner's ordinary Ctrl+C path preserves its actual completed-PoW-check rate in miner.log.
        kill -INT "$wallet_miner_pid"
        local status=0
        wait "$wallet_miner_pid" || status=$?
        [ "$status" -eq 0 ] || fail "public-profile miner did not stop cleanly (exit $status)"
    else
        kill "$wallet_miner_pid"; wait "$wallet_miner_pid" 2>/dev/null || true
    fi
    local active=()
    for pid in "${pids[@]}"; do [ "$pid" = "$wallet_miner_pid" ] || active+=("$pid"); done
    pids=("${active[@]}")
    sleep 2
}
mine() { # seconds; retained controlled-profile rehearsal timing
    start_wallet_miner
    sleep "$1"
    stop_wallet_miner
}
mine_public_funds() {
    local deadline=$((SECONDS + WALLET_POW_BUDGET)) funded=0
    start_wallet_miner
    while [ "$SECONDS" -lt "$deadline" ]; do
        kill -0 "$wallet_miner_pid" || fail "public-profile miner exited before funding matured"
        observe dag >"$work/funding-dag.json"
        observe utxos "$PAYOUT" >"$work/funding-utxos.json"
        if "$OBSERVER_PYTHON" - "$work/funding-dag.json" "$work/funding-utxos.json" "$MATURITY_DAA" <<'PY' >"$work/public-funding.json"
import json, sys
daa = json.load(open(sys.argv[1]))['virtual_daa']
utxos = json.load(open(sys.argv[2]))
mature = [value for value in utxos.values() if value[2] and value[1] + int(sys.argv[3]) <= daa]
amount = sum(value[0] for value in mature)
if amount < 2_000_000_000:
    sys.exit(1)
print(json.dumps({'virtual_daa': daa, 'maturity_daa': int(sys.argv[3]), 'mature_coinbase_outputs': len(mature),
                  'mature_amount_sompi': str(amount), 'funding': 'ordinary real-clock CPU PoW'}))
PY
        then funded=1; break; fi
        sleep 5
    done
    stop_wallet_miner
    [ "$funded" -eq 1 ] || fail "actual public-profile rewards did not mature within the ${WALLET_POW_BUDGET}s qualification budget"
    wait_public_pair funded
}
mine_payment() { # accepted txid; no assumed wall-time confirmation promise for the public candidate
    if [ "$WALLET_PROFILE" = pq-devnet-1 ]; then mine 8; return; fi
    local deadline=$((SECONDS + 300)) accepted=0
    start_wallet_miner
    while [ "$SECONDS" -lt "$deadline" ]; do
        kill -0 "$wallet_miner_pid" || fail "public-profile miner exited before payment acceptance"
        if observe selected --current "$1" >"$work/payment-selected.json" 2>"$work/payment-selected.err" \
            && "$OBSERVER_PYTHON" - "$work/payment-selected.json" "$1" <<'PY'
import json, sys
result = json.load(open(sys.argv[1]))
sys.exit(0 if set(result['accepted']) == {sys.argv[2]} else 1)
PY
        then
            accepted=1; break
        fi
        sleep 2
    done
    stop_wallet_miner
    [ "$accepted" -eq 1 ] || fail "public-profile payment did not reach selected-chain acceptance within five minutes"
}

echo "== alice: wallet, batch 0 (2 receive, 2 change, 1 payout), backup exported"
if [ "$WALLET_PROFILE" = pq-testnet-3 ]; then
    refusal="payment root is unsupported on pq-testnet-3"
    session root_refused root-check "$NODE_URL" "pq create root-check" "created wallet" \
        "pq root create" "$refusal" "pq root show" "$refusal" "pq root restore" "$refusal" "pq root confirm test" "$refusal" \
        "pq keys list" "^payment profile: pq-testnet-3 suite=2 standard_inputs=3 root=unsupported"
    "$OBSERVER_PYTHON" - "$work/root_refused.out" <<'PY'
import json, sys
rows = [json.loads(line) for line in open(sys.argv[1])]
for row in rows[3:7]:
    assert 'wallet password:' not in row['output'] and 'recovery words:' not in row['output']
assert "capacity keys=0/" in rows[7]["output"]
PY
fi
locked=()
if [ "$WALLET_PROFILE" = pq-testnet-3 ]; then
    locked=("pq receive before-custody" "No covered Receive payment key" "pq payout" "No covered Payout payment key"
            "pq keys list" "hidden-[0-9a-f]{64} fresh")
fi
session a1 alice "$NODE_URL" \
    "pq create alice" "created wallet" \
    "pq keys generate 2 2 1" "batch 0 generated" ${locked[@]+"${locked[@]}"} \
    "pq backup export /work/alice-b0.wallet" "sha256 [0-9a-f]{64}"
SHA_A=$(grab a1 'sha256 ([0-9a-f]{64})')
cp "$work/alice-b0.wallet" "$work/offline/alice-b0.wallet"   # the copy kept off the working profile

echo "== alice: verify the backup read back, custody, covered payout address"
if [ "$WALLET_PROFILE" != pq-testnet-3 ]; then locked=("pq payout" "No covered Payout payment key"); fi
session a2 alice "$NODE_URL" \
    "pq open alice" "opened alice" \
    "${locked[@]}" "pq backup verify 0 /work/offline/alice-b0.wallet" "restores exactly" "${locked[@]}" \
    "pq backup custody 0 $SHA_A test: disposable copy in a separate offline directory" "batch 0 covered" \
    "pq payout" "^(${WALLET_ADDRESS_PREFIX}[0-9a-z]+)"
PAYOUT=$(grab a2 "^(${WALLET_ADDRESS_PREFIX}[0-9a-z]+)")
if [ "$WALLET_PROFILE" = pq-testnet-3 ]; then
    "$OBSERVER_PYTHON" - "$work/a1.out" "$work/a2.out" "$PAYOUT" <<'PY'
import json, re, sys
rows = [json.loads(line) for file in sys.argv[1:3] for line in open(file)]
assert all(sys.argv[3] not in row["output"] for row in rows[:-1])
listings = [row["output"] for row in rows if row["command"] == "pq keys list"]
assert len(listings) == 3 and all("qaspa-qual31" not in text for text in listings)
hidden = [sorted(re.findall(r"hidden-[0-9a-f]{64} fresh", text)) for text in listings]
assert hidden[0] == hidden[1] == hidden[2] and len(set(hidden[0])) == 5
PY
    session payout_reopened alice "$NODE_URL" "pq open alice" "opened alice" "pq payout" "^$PAYOUT$"
fi
echo "   covered payout $PAYOUT"

echo "== mine to the payout address; rewards mature (coinbase maturity $MATURITY_DAA DAA)"
if [ "$WALLET_PROFILE" != pq-devnet-1 ]; then mine_public_funds; else mine 25; fi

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
    "pq receive r1" "^(${WALLET_ADDRESS_PREFIX}[0-9a-z]+)"
BOB=$(grab b2 "^(${WALLET_ADDRESS_PREFIX}[0-9a-z]+)")
if [ "$WALLET_PROFILE" = pq-testnet-3 ]; then
    session receive_reopened bob "$NODE_URL" "pq open bob" "opened bob" "pq receive r1" "^$BOB$"
fi

echo "== alice: balance equals the node's view"
if [ "$WALLET_PROFILE" != pq-devnet-1 ]; then
    # Measure the existing funded balance session; no extra mining or duplicated scan.
    "$OBSERVER_PYTHON" "$here/scan_resources.py" rewards "$ctr" "$work" alice alice "$NODE_URL" "$NODE_GRPC" "$PW" "$PAYOUT" "$node_a" "$KASPAD_BIN"
else
    session a3 alice "$NODE_URL" "pq open alice" "opened alice" "pq keys list" "batch 0" "pq balance" "^balance total="
fi
balance_matches_node a3

echo "== maturity: coinbase outputs inside the maturity window ($MATURITY_DAA DAA) are not spendable"
maturity_matches_rule a3 "$MATURITY_DAA" >"$work/over" || fail "wallet maturity differs from the consensus rule"
session a3c alice "$NODE_URL" "pq open alice" "opened alice" "pq send $BOB $(cat "$work/over") 1000000" "Insufficient funds"
session a3d alice "$NODE_URL" "pq open alice" "opened alice" "pq status" "opened|operation|\\$"
grep -q 'operation ' "$work/a3d.out" && fail "a refused send left an operation behind"
echo "   a send needing immature rewards was refused; spendable = mature rewards only"

echo "== alice: pay bob 1234567891 sompi with change"
session a4 alice "$NODE_URL" "pq open alice" "opened alice" "pq send $BOB 1234567891 1000000" "^operation $ID [a-z]"
P1_ID=$(grab a4 "^operation ($ID) submitted")
P1=$(grab a4 'submitted: txid=(\w+)')
mine_payment "$P1"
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
mine_payment "$P2"
session a8 alice "$NODE_URL" "pq open alice" "opened alice" "pq status $P2_ID" "^operation $ID [a-z]"
[ "$(op_state a8 "$P2_ID")" = "accepted" ] || fail "p2 not accepted"

if [ "$WALLET_PROFILE" != pq-devnet-1 ]; then
    echo "== $WALLET_PROFILE: clean node restart retains accepted payments and the wallet can read that same chain"
    "$OBSERVER_PYTHON" - "$work/a3.out" "$WALLET_ADDRESS_PREFIX" "$BOB" <<'PY' >"$work/restart-addresses.txt"
import json, re, sys
output = '\n'.join(json.loads(line)['output'] for line in open(sys.argv[1]))
addresses = sorted(set(re.findall(r'(' + re.escape(sys.argv[2]) + r'[0-9a-z]+) (?:fresh|retired|allocated to \S+)$', output, re.M)))
assert len(addresses) == 5, addresses
assert sys.argv[3] not in addresses
print('\n'.join(addresses + [sys.argv[3]]))
PY
    checkpoint_addresses=()
    while IFS= read -r address; do checkpoint_addresses+=("$address"); done <"$work/restart-addresses.txt"
    # Reopen must prove this database's persistence before a companion could repair it through synchronization.
    if [ "$WALLET_PROFILE" != pq-devnet-1 ]; then stop_public_peer; fi
    observe utxos "${checkpoint_addresses[@]}" >"$work/public-before-restart.json"
    observe dag >"$work/restart-dag-before.json"
    kill -INT "$node_a"
    node_exit=0
    wait "$node_a" || node_exit=$?
    [ "$node_exit" -eq 0 ] || fail "Public node did not shut down cleanly (exit $node_exit)"
    pids=() # miner/proxy/companion are stopped; the stopped node must not remain a stale cleanup PID
    start_a
    ready=0
    for _ in $(seq 60); do
        if observe dag >/dev/null 2>&1 && "$OBSERVER_PYTHON" - "$BORSH_PORT" <<'PY'
import socket, sys
with socket.create_connection(('127.0.0.1', int(sys.argv[1])), timeout=1):
    pass
PY
        then ready=1; break; fi
        sleep 1
    done
    [ "$ready" -eq 1 ] || fail "Public node did not restore both RPC listeners"
    checkpoint_restored=0
    for _ in $(seq 60); do
        if observe utxos "${checkpoint_addresses[@]}" >"$work/public-after-restart.json" \
            && observe dag >"$work/restart-dag-after.json" \
            && "$OBSERVER_PYTHON" - "$work" "$WALLET_PROFILE" "$here" "$NODE_GRPC" <<'PY'
import json, sys
from pathlib import Path
root = Path(sys.argv[1])
before = json.loads((root / 'public-before-restart.json').read_text())
after = json.loads((root / 'public-after-restart.json').read_text())
old_dag = json.loads((root / 'restart-dag-before.json').read_text())
new_dag = json.loads((root / 'restart-dag-after.json').read_text())
old_dag['tips'] = sorted(old_dag['tips'])
new_dag['tips'] = sorted(new_dag['tips'])
if sys.argv[2] in ('pq-testnet-2', 'pq-testnet-3'):
    sys.path.insert(0, sys.argv[3])
    from observe import rpc
    peers = rpc(sys.argv[4], 'getConnectedPeerInfoRequest')['getConnectedPeerInfoResponse']
    assert not peers.get('error') and not peers.get('infos'), 'reopen checkpoint must precede peer reconnection'
sys.exit(0 if before == after and old_dag == new_dag else 1)
PY
        then checkpoint_restored=1; break; fi
        sleep 1
    done
    [ "$checkpoint_restored" -eq 1 ] || fail "restart did not restore the complete wallet/recipient UTXO and DAG checkpoint"
    if [ "$WALLET_PROFILE" != pq-devnet-1 ]; then start_public_peer; wait_public_pair reopened; fi
    session public_restarted alice "$NODE_URL" "pq open alice" "opened alice" \
        "pq status $P1_ID" "^operation $P1_ID accepted" "pq status $P2_ID" "^operation $P2_ID accepted" \
        "pq keys list" "batch 0" "pq balance" "^balance total="
    balance_matches_node public_restarted
fi

echo "== restore: remove alice's profile, restore the batch-0 backup (made before any allocation) into a clean profile"
rm -rf "$work/alice"
session r1 alice2 "$NODE_URL" \
    "pq restore /work/offline/alice-b0.wallet" "restored alice" \
    "pq keys list" "batch 0" \
    "pq balance" "^balance total=" \
    "pq resume $P1_ID" "no payment operation" \
    "pq send $BOB 300000000 1000000" "No covered Change payment key"
grep -q 'allocated to' "$work/r1.out" && fail "the backup predates every allocation"
[ "$(grep -o "${WALLET_ADDRESS_PREFIX}[0-9a-z]* retired" "$work/r1.out" | sort -u | wc -l | tr -d ' ')" = 5 ] || fail "restore must retire all 5 keys"
balance_matches_node r1

echo "== spend recovered funds: a new covered batch for change, then pay bob"
change_locked=()
if [ "$WALLET_PROFILE" = pq-testnet-3 ]; then
    change_locked=("pq send $BOB 300000000 1000000" "No covered Change payment key")
fi
session r2 alice2 "$NODE_URL" "pq open alice" "opened alice" "pq keys generate 1 3 0" "batch 1 generated" \
    ${change_locked[@]+"${change_locked[@]}"} "pq backup export /work/alice-b1.wallet" "sha256 [0-9a-f]{64}" ${change_locked[@]+"${change_locked[@]}"}
SHA_A1=$(grab r2 'sha256 ([0-9a-f]{64})')
cp "$work/alice-b1.wallet" "$work/offline/"
session r3 alice2 "$NODE_URL" "pq open alice" "opened alice" \
    "pq backup verify 1 /work/offline/alice-b1.wallet" "restores exactly" ${change_locked[@]+"${change_locked[@]}"} \
    "pq backup custody 1 $SHA_A1 test: disposable copy in a separate offline directory" "batch 1 covered" \
    "pq send $BOB 300000000 1000000" "^operation $ID [a-z]"
P3_ID=$(grab r3 "^operation ($ID) submitted")
P3=$(grab r3 'submitted: txid=(\w+)')
mine_payment "$P3"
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

if [ "$WALLET_PROFILE" != pq-devnet-1 ]; then
    observe selected --current "$P1" "$P2" "$P3" >"$work/public-selected.json"
    "$OBSERVER_PYTHON" - "$work/public-selected.json" "$work/public-wallet-receipt.json" "$EXPECTED_GENESIS" "$PAYOUT" "$BOB" \
        "$P1" "$P2" "$P3" "$SHA_A" "$SHA_A1" "$WALLET_PROFILE" "$WALLET_CLI_NETWORK" "$MATURITY_DAA" <<'PY' || fail "Public payments are not accepted on the selected chain"
import json, sys
selected = json.load(open(sys.argv[1]))
assert set(selected['accepted']) == set(sys.argv[6:9])
receipt = {'profile': sys.argv[11], 'network_id': sys.argv[12], 'genesis': sys.argv[3], 'coinbase_maturity_daa': int(sys.argv[13]),
           'payout': sys.argv[4], 'recipient': sys.argv[5], 'accepted_payments': sys.argv[6:9],
           'initial_backup_sha256': sys.argv[9], 'continued_backup_sha256': sys.argv[10],
           'node_restart': True, 'stale_backup_restore_then_spend': True,
           'scope': 'real-node CLI qualification of the selected compiled profile; not H4 or a public deployment'}
if sys.argv[11] in ('pq-testnet-2', 'pq-testnet-3'):
    from pathlib import Path
    root = Path(sys.argv[2]).parent
    receipt['reopen_verified_while_disconnected'] = True
    receipt['reward_heavy_scan'] = json.loads((root / 'a3-scan-receipt.json').read_text())
    receipt['public_peer_checkpoints'] = [json.loads((root / f'public-peer-{stage}.json').read_text())
                                          for stage in ('funded', 'reopened')]
json.dump(receipt, open(sys.argv[2], 'w'), indent=2, sort_keys=True)
PY
    cat "$work"/*.out >"$work/transcript.jsonl"
    if [ -n "${WALLET_E2E_OUTPUT_DIR:-}" ]; then
        mkdir -p "$WALLET_E2E_OUTPUT_DIR"
        cp "$work/public-wallet-receipt.json" "$work/public-selected.json" "$work/transcript.jsonl" "$WALLET_E2E_OUTPUT_DIR/"
        cp "$work/compiled-profile.json" "$WALLET_E2E_OUTPUT_DIR/"
        if [ "$WALLET_PROFILE" != pq-devnet-1 ]; then cp "$work/public-funding.json" "$WALLET_E2E_OUTPUT_DIR/"; fi
    fi
    marker=PQ_TESTNET_WALLET_PASS
    if [ "$WALLET_PROFILE" = pq-testnet-3 ]; then marker=PQ_TESTNET3_WALLET_PASS; fi
    echo "== $marker: mature reward, pay/change, original-byte resume, clean node restart, stale backup and continued spend (transcript $work/transcript.jsonl)"
    exit 0
fi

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

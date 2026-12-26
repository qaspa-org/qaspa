#!/usr/bin/env bash
# Finite wallet capacity through the real CLI and ordinary mined funding. The native measurement test supplies
# public disposable keys and synthetic Cancelled records. Only later mined payments are real.
# refusal: qualify the current stop/export behaviour only. continuation: requires a separately measured larger cap,
# proves new spending beyond 1024, then old-address late funds after loss of the working copy and a stale restore.
# No production keys, live user wallets, journal deletion, hidden rotation or admission bypasses are used.
set -euo pipefail
unset PYTHONOPTIMIZE
: "${KASPAD_BIN:?}" "${MINER_BIN:?}" "${CLI_LINUX_BIN:?}" "${OBSERVER_PYTHON:?}" "${QASPA_CAPACITY_FIXTURE_DIR:?}"
mode=${1:?usage: capacity.sh refusal|continuation}
case "$mode" in refusal|continuation) ;; *) echo "unknown capacity mode: $mode" >&2; exit 2 ;; esac
if [ "$mode" = continuation ]; then
    # The caller supplies either an older CLI rebuilt from the named pinned source (recording its locked toolchain
    # and build log), or a complete artifact checked by the existing release-bundle verifier. A rebuild is not
    # claimed identical to a historical sealed binary; full installed-release qualification remains separate.
    : "${QASPA_OLD_CLI_BIN:?}" "${QASPA_OLD_CLI_SOURCE:?}" "${QASPA_OLD_CLI_SHA256:?}" "${QASPA_OLD_CLI_KIND:?}"
    case "$QASPA_OLD_CLI_KIND" in pinned-source-build|verified-release-bundle) ;; *) echo "unsupported older CLI input kind" >&2; exit 2 ;; esac
    [[ "$QASPA_OLD_CLI_SOURCE" =~ ^[0-9a-f]{40}$ ]] || exit 2
    [[ "$QASPA_OLD_CLI_SHA256" =~ ^[0-9a-f]{64}$ ]] || exit 2
    [ "$(sha256sum "$QASPA_OLD_CLI_BIN" | cut -d' ' -f1)" = "$QASPA_OLD_CLI_SHA256" ] || exit 2
    [ "$(sha256sum "$CLI_LINUX_BIN" | cut -d' ' -f1)" != "$QASPA_OLD_CLI_SHA256" ] || exit 2
fi
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/lib.sh"
wallet_select_profile "${WALLET_E2E_PROFILE:-pq-devnet-1}"
[ "$WALLET_PROFILE" != pq-testnet-2 ] || fail "no Testnet2 capacity fixtures"
RPC_PORT=${RPC_PORT:-26830}
BORSH_PORT=${BORSH_PORT:-27830}
P2P_PORT=${P2P_PORT:-26831}
PW=a # public fixture password, never a user credential
work="$(mktemp -d)"
ctr="qaspa-wallet-capacity-$$"
pids=()
cleanup() {
    local status=$?
    if [ "$status" -ne 0 ] && [ -f "$work/node.log" ]; then tail -n 100 "$work/node.log" || true; fi
    if [ -n "${WALLET_E2E_OUTPUT_DIR:-}" ]; then
        if ! mkdir -p "$WALLET_E2E_OUTPUT_DIR"; then
            echo "wallet evidence export: could not create output directory" >&2
            status=1
        else
            for name in scan-keys-scan-receipt.json scan-keys-resources.json scan-keys.stderr key-preservation.json; do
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
mkdir -p "$work/input"
cp "$QASPA_CAPACITY_FIXTURE_DIR/capacity.wallet" "$QASPA_CAPACITY_FIXTURE_DIR/capacity.json" "$work/input/"
INITIAL_RECORDS=1024
MATURITY=10
if [ "$WALLET_PROFILE" = pq-testnet-3 ]; then
    MATURITY=1000
    "$CLI_LINUX_BIN" --print-pq-wallet-format >"$work/format.json"
    if [ "$mode" = refusal ]; then
        INITIAL_RECORDS=$("$OBSERVER_PYTHON" -c 'import json,sys; print(json.load(open(sys.argv[1]))["capacity"]["max_payment_records"])' "$work/format.json")
    fi
fi
"$OBSERVER_PYTHON" - "$work/input/capacity.json" "$mode" "$INITIAL_RECORDS" "$here" "$work" <<'PY'
import json, os, sys
from pathlib import Path
m = json.load(open(sys.argv[1]))
assert m['synthetic_cancelled_records'] == int(sys.argv[3])
if os.environ["WALLET_PROFILE"] == "pq-testnet-3":
    profile = json.loads((Path(sys.argv[4]).parents[1] / 'testing/fixtures/pq_testnet3.json').read_text())
    actual = json.loads((Path(sys.argv[5]) / 'format.json').read_text())
    assert actual['format'] == m['format'] and actual['format']['write_suite_by_profile']['pq-testnet-3'] == 2
    assert m['profile'] == profile['network_name']
assert m['key_count'] == (5 if sys.argv[2] == 'refusal' else 1024), 'continuation must cross both original caps'
assert m['password'] == 'a' and m['format']['payload_write'] == 4
assert m['payout'].startswith(os.environ['WALLET_ADDRESS_PREFIX']) and m['old_receive'].startswith(os.environ['WALLET_ADDRESS_PREFIX'])
PY
INITIAL_KEYS=$("$OBSERVER_PYTHON" -c 'import json,sys; print(json.load(open(sys.argv[1]))["key_count"])' "$work/input/capacity.json")
NEXT_BATCH=$("$OBSERVER_PYTHON" -c 'import json,sys; m=json.load(open(sys.argv[1])); print(m["next_batch"] if "next_batch" in m else 1)' "$work/input/capacity.json")
GROWN_KEYS=$((INITIAL_KEYS + 4))
RESTORE_BATCH=$((NEXT_BATCH + 1))
echo "== wallet capacity $mode: disposable work $work; synthetic cancelled history only"
"$KASPAD_BIN" "$WALLET_NODE_FLAG" --utxoindex --enable-unsynced-mining --nologfiles --disable-upnp --nodnsseed \
    --appdir="$work/node" --rpclisten="127.0.0.1:$RPC_PORT" --rpclisten-borsh="127.0.0.1:$BORSH_PORT" \
    --listen="127.0.0.1:$P2P_PORT" >"$work/node.log" 2>&1 &
pids+=($!)
wallet_start_companion
for _ in $(seq 60); do observe dag >/dev/null 2>&1 && break; sleep 1; done
observe dag >/dev/null || fail "node did not start"
start_cli_container
NODE_URL="ws://host.docker.internal:$BORSH_PORT"

session a0 alice "$NODE_URL" "pq restore /work/input/capacity.wallet" "restored a" \
    "pq keys list" "^capacity keys=$INITIAL_KEYS/" "pq payout" "^(${WALLET_ADDRESS_PREFIX}[0-9a-z]+)"
PAYOUT=$(grab a0 "^(${WALLET_ADDRESS_PREFIX}[0-9a-z]+)")
EXPECTED_PAYOUT=$("$OBSERVER_PYTHON" -c 'import json,sys; print(json.load(open(sys.argv[1]))["payout"])' "$work/input/capacity.json")
[ "$PAYOUT" = "$EXPECTED_PAYOUT" ] || fail "restored payout differs from the fixture"
OLD_RECEIVE=$("$OBSERVER_PYTHON" -c 'import json,sys; print(json.load(open(sys.argv[1]))["old_receive"])' "$work/input/capacity.json")
LIMIT=$(grab a0 "^capacity keys=$INITIAL_KEYS/[0-9]+ payments=$INITIAL_RECORDS/([0-9]+)")
KEY_LIMIT=$(grab a0 "^capacity keys=$INITIAL_KEYS/([0-9]+)")
if [ "$WALLET_PROFILE" = pq-testnet-3 ]; then
    "$OBSERVER_PYTHON" - "$work/format.json" "$KEY_LIMIT" "$LIMIT" <<'PY'
import json, sys
caps = json.load(open(sys.argv[1]))['capacity']
assert (int(sys.argv[2]), int(sys.argv[3])) == (caps['max_inventory_keys'], caps['max_payment_records'])
PY
elif [ "$mode" = refusal ]; then
    [ "$KEY_LIMIT" -eq 1024 ] && [ "$LIMIT" -eq 1024 ] || fail "refusal requires the original 1024/1024 caps"
else
    [ "$KEY_LIMIT" -eq 2048 ] && [ "$LIMIT" -eq 2048 ] || fail "continuation requires the finite 2048/2048 candidate"
fi

publish_capacity_evidence() {
    "$OBSERVER_PYTHON" - "$work" "$mode" "$KEY_LIMIT" "$LIMIT" "$(sha256sum "$CLI_LINUX_BIN" | cut -d' ' -f1)" \
        "${QASPA_OLD_CLI_KIND:-}" "${QASPA_OLD_CLI_SOURCE:-}" "${QASPA_OLD_CLI_SHA256:-}" "${OLD_OPENED:-}" \
        "${FIRST_TX:-}" "${FIRST_HASH:-}" "${LATE_TX:-}" "${LATE_REWARD:-}" <<'PY'
import hashlib, json, os, pathlib, sys
work = pathlib.Path(sys.argv[1])
fixture = json.loads((work / 'input/capacity.json').read_text())
receipt = {
    'mode': sys.argv[2], 'profile': os.environ['WALLET_PROFILE'],
    'key_limit': int(sys.argv[3]), 'payment_limit': int(sys.argv[4]), 'new_cli_sha256': sys.argv[5],
    'fixture_sha256': hashlib.sha256((work / 'input/capacity.wallet').read_bytes()).hexdigest(),
    'fixture_synthetic_cancelled_records': fixture['synthetic_cancelled_records'],
    'fixture_originals_sha256': fixture['originals_sha256'],
    'fixture_cli_originals_sha256': fixture['cli_originals_sha256'],
    'initial_cli_restore_originals_verified': True,
    'scope': 'public disposable keys and synthetic history; finite CLI qualification, not a release or unlimited lifetime',
}
if receipt['mode'] == 'continuation':
    opened = sys.argv[9] == '1'
    resources = 'old-reader-resources.json' if opened else 'old-open-resources.json'
    receipt.update({
        'old_cli': {'kind': sys.argv[6], 'source': sys.argv[7], 'sha256': sys.argv[8],
                    'result': 'finite-read-export-and-admission-refusal' if opened else (
                        'explicit-no-write-open-and-restore-refusal' if receipt['profile'] == 'pq-testnet-3'
                        else 'explicit-no-write-capacity-refusal'),
                    'resources': json.loads((work / resources).read_text()),
                    'open_resources': json.loads((work / 'old-open-resources.json').read_text())},
        'key_heavy_scan': json.loads((work / 'scan-keys-scan-receipt.json').read_text()),
        'all_key_preservation': json.loads((work / 'key-preservation.json').read_text()),
        'first_real_payment_after_old_caps': {'txid': sys.argv[10], 'full_hash': sys.argv[11]},
        'late_receive_funding_txid': sys.argv[12], 'late_payout_reward': sys.argv[13],
        'recovered_payments': [dict(zip(('operation', 'txid'), line.split()))
                               for line in (work / 'recovered-ids').read_text().splitlines()],
        'retained_originals_checked': 1024, 'stale_restore_then_late_funds_spent': True,
    })
else:
    receipt['continuation_qualified'] = False
    receipt['refused_send_preserved_working_file_and_node_utxos'] = True
(work / 'capacity-receipt.json').write_text(json.dumps(receipt, indent=2, sort_keys=True) + '\n')
PY
    cat "$work"/*.out >"$work/capacity-transcript.jsonl"
    if [ -n "${WALLET_E2E_OUTPUT_DIR:-}" ]; then
        mkdir -p "$WALLET_E2E_OUTPUT_DIR"
        cp "$work/capacity-receipt.json" "$work/capacity-transcript.jsonl" "$WALLET_E2E_OUTPUT_DIR/"
    fi
}

mine() {
    if [ "$WALLET_PROFILE" = pq-testnet-3 ]; then
        local score blocks=$1
        score=$(observe dag | "$OBSERVER_PYTHON" -c 'import json,sys; print(json.load(sys.stdin)["virtual_daa"])')
        if [ "$blocks" = 25 ]; then blocks=$((MATURITY + 10)); fi
        timeout --kill-after=30 "$WALLET_POW_BUDGET" "$MINER_BIN" --node-url "grpc://127.0.0.1:$RPC_PORT" --payout-address "$PAYOUT" \
            --threads "$WALLET_POW_THREADS" --target-bps 10 --stop-at-daa "$((score + blocks))" --stats-port 0 >>"$work/miner.log" 2>&1
        [ "$(observe synced)" = '{"synced": true}' ] || fail "capacity node has no live peer"
        return
    fi
    "$MINER_BIN" --node-url "grpc://127.0.0.1:$RPC_PORT" --payout-address "$PAYOUT" --threads 2 --target-bps 1 \
        --stats-port 0 >>"$work/miner.log" 2>&1 &
    local miner=$!
    pids+=($miner)
    sleep "$1"
    kill "$miner"; wait "$miner" 2>/dev/null || true
    local active=()
    for pid in "${pids[@]}"; do [ "$pid" = "$miner" ] || active+=("$pid"); done
    pids=("${active[@]}")
    sleep 2
}

# Restoring retires unused keys. Generate and cover new change keys rather than recycling any old destination.
session a1 alice "$NODE_URL" "pq open a" "opened a" "pq keys generate 0 4 0" "batch $NEXT_BATCH generated" \
    "pq backup export /work/alice-covered.wallet" "sha256 [0-9a-f]{64}" \
    "pq keys list" "^capacity keys=$GROWN_KEYS/"
SHA_A=$(grab a1 'sha256 ([0-9a-f]{64})')
cp "$work/alice-covered.wallet" "$work/offline/alice-covered.wallet"
session a2 alice "$NODE_URL" "pq open a" "opened a" \
    "pq backup verify $NEXT_BATCH /work/offline/alice-covered.wallet" "restores exactly" \
    "pq backup custody $NEXT_BATCH $SHA_A disposable test copy in separate directory" "batch $NEXT_BATCH covered" \
    "pq keys list" "^capacity keys=$GROWN_KEYS/"
session b1 bob "$NODE_URL" "pq create bob" "created wallet" "pq keys generate 1 2 0" "batch 0 generated" \
    "pq backup export /work/bob.wallet" "sha256 [0-9a-f]{64}"
SHA_B=$(grab b1 'sha256 ([0-9a-f]{64})')
cp "$work/bob.wallet" "$work/offline/bob.wallet"
session b2 bob "$NODE_URL" "pq open bob" "opened bob" \
    "pq backup verify 0 /work/offline/bob.wallet" "restores exactly" \
    "pq backup custody 0 $SHA_B disposable test copy in separate directory" "batch 0 covered" \
    "pq receive receiver" "^(${WALLET_ADDRESS_PREFIX}[0-9a-z]+)"
BOB=$(grab b2 "^(${WALLET_ADDRESS_PREFIX}[0-9a-z]+)")
mine 25
SYNTHETIC_LAST="^operation 0000000000000001-$INITIAL_RECORDS cancelled"
session before alice "$NODE_URL" "pq open a" "opened a" "pq keys list" "^capacity keys=" "pq balance" "^balance total=" \
    "pq status" "$SYNTHETIC_LAST"
balance_matches_node before
observe utxos "$PAYOUT" "$OLD_RECEIVE" "$BOB" >"$work/before-utxos.json"

# Compare existing CLI output directly with the pre-restore native fixture, including the first baseline.
# Restore may change the stale flag; IDs, transaction hashes and witness hashes must survive every write.
originals_match_fixture() {
    "$OBSERVER_PYTHON" - "$work/input/capacity.json" "$work/$1.out" <<'PY' || fail "retained originals differ in $1"
import hashlib, json, re, sys
def originals(path):
    out = '\n'.join(json.loads(line)['output'] for line in open(path))
    records = re.findall(r'^operation (0000000000000001-[0-9]+) cancelled(?: \[restored\])?: '
                         r'txid=([0-9a-f]{64}) .* full_hash=([0-9a-f]{64}) witness_sha256=([0-9a-f]{64})$', out, re.M)
    values = {record[0]: record[1:] for record in records}
    assert len(records) == len(values), 'duplicate synthetic original'
    assert set(values) == {f'0000000000000001-{i}' for i in range(1, fixture['synthetic_cancelled_records'] + 1)}, 'missing synthetic original'
    return values
fixture = json.load(open(sys.argv[1]))
expected = fixture['cli_originals_sha256']
assert re.fullmatch(r'[0-9a-f]{64}', expected), 'invalid CLI-original fixture digest'
values = originals(sys.argv[2])
# Same ASCII/LF encoding as cli_originals_digest in the native fixture generator.
rows = ''.join(' '.join((operation, *values[operation])) + '\n' for operation in sorted(values))
assert hashlib.sha256(rows.encode('ascii')).hexdigest() == expected, 'CLI originals differ from the pre-restore fixture'
PY
}
originals_match_fixture before

if [ "$mode" = refusal ]; then
    before_sha=$(sha256sum "$work/alice/.kaspa/a.wallet" | cut -d' ' -f1)
    session refused alice "$NODE_URL" "pq open a" "opened a" \
        "pq send $BOB 10000000 1000000" "retained payment records.*new payments" \
        "pq keys list" "^capacity keys=[0-9]+/[0-9]+ payments=$INITIAL_RECORDS/$LIMIT" \
        "pq backup export /work/refused-export.wallet" "sha256 [0-9a-f]{64}"
    after_sha=$(sha256sum "$work/alice/.kaspa/a.wallet" | cut -d' ' -f1)
    [ "$before_sha" = "$after_sha" ] || fail "refused send changed the wallet"
    observe utxos "$PAYOUT" "$OLD_RECEIVE" "$BOB" >"$work/after.json"
    "$OBSERVER_PYTHON" - "$work/before-utxos.json" "$work/after.json" <<'PY' || fail "refused payment changed node UTXOs"
import json, sys
assert json.load(open(sys.argv[1])) == json.load(open(sys.argv[2]))
PY
    publish_capacity_evidence
    echo "== CAPACITY_REFUSAL_PASS: current stop and backup export only; continuation NOT qualified (transcript $work)"
    exit 0
fi

# Ordinary payment and change amounts leave headroom under the unchanged 100,000 storage-mass limit.
echo "== first real new payment with $GROWN_KEYS retained keys beyond both former 1024 boundaries"
session first alice "$NODE_URL" "pq open a" "opened a" "pq send $BOB 100000000 1000000" "^operation $ID submitted" \
    "pq keys list" "^capacity keys=$GROWN_KEYS/[0-9]+ payments=1025/"
FIRST_ID=$(grab first "^operation ($ID) submitted")
FIRST_TX=$(grab first 'submitted: txid=([0-9a-f]+)')
FIRST_HASH=$(grab first 'full_hash=([0-9a-f]+)')
mine 8
session first_accepted alice "$NODE_URL" "pq open a" "opened a" "pq status $FIRST_ID" "^operation $FIRST_ID accepted" \
    "pq status" "$SYNTHETIC_LAST"
originals_match_fixture first_accepted
observe utxos "$BOB" >"$work/bob-first.json"
"$OBSERVER_PYTHON" - "$work/bob-first.json" "$FIRST_TX" <<'PY'
import json, sys
assert json.load(open(sys.argv[1]))[sys.argv[2] + ':0'][0] == 100000000
PY

echo "== actual older CLI: qualify finite read/export or explicit no-write capacity refusal"
cp "$work/cli/kaspa-cli" "$work/cli/current-kaspa-cli"
cp "$QASPA_OLD_CLI_BIN" "$work/cli/kaspa-cli"
before_sha=$(sha256sum "$work/alice/.kaspa/a.wallet" | cut -d' ' -f1)
backup_sha=$(sha256sum "$work/offline/alice-covered.wallet" | cut -d' ' -f1)
"$OBSERVER_PYTHON" - "$work/before.json" "$work/old-reader.json" "$BOB" "$work/old-open.json" <<'PY'
import json, os, sys
steps = json.load(open(sys.argv[1]))
# The pinned older CLI expects admission contract 1; this node serves contract 2, so the older CLI must refuse the
# node explicitly (PRELAUNCH plan, PR 93 step 3) while still reading and exporting the file finitely.
REFUSES_NODE = "the connected node is not on this wallet's PQ profile"
for step in steps:
    if step[0] == 'pq keys list': step[1] = 'batch 0'
    if step[0] == 'pq balance': step[1] = REFUSES_NODE
steps += [[f'pq send {sys.argv[3]} 11000000 1000000', 'payment records.*new payments|' + REFUSES_NODE],
          ['pq backup export /work/old-reader-export.wallet', 'sha256 [0-9a-f]{64}']]
json.dump(steps, open(sys.argv[2], 'w'))
opening = steps[:3]
assert opening[-1][0] == 'pq open a'
# an older reader may open the file, refuse its capacity, or (payload 4, root wallet A3) refuse its newer
# payload version before reading it; each refusal must leave the file unchanged
opening[-1][1] = 'opened a|the wallet holds at most 1024 payment keys|data has a newer version than the current version'
if os.environ["WALLET_PROFILE"] == "pq-testnet-3":
    # Old clients have no selector for Testnet3. Check file and backup refusal offline.
    refused = "unsupported payment chain|unsupported payment key material kind|another PQ chain|data has a newer version than the current version"
    opening = [["network devnet", "Setting network id"], ["pq open a", refused],
               ["pq restore /work/offline/alice-covered.wallet", refused]]
json.dump(opening, open(sys.argv[4], 'w'))
PY
# Measure the actual reaped historical CLI. The source-specific helper records owned timeout cleanup
# separately; unchanged-wallet and export/restore checks below still decide finite data compatibility.
wallet_cli_driver reader_resources.py /work/cli/kaspa-cli /work/alice "$PW" \
    /work/old-open.json /work/old-open-resources.json "$GROWN_KEYS" "open attempt; no full downgrade support" "$QASPA_OLD_CLI_SOURCE" >"$work/old_open.out" 2>"$work/old_open.stderr" \
    || { cat "$work/old_open.out"; cat "$work/old_open.stderr";
         if [ -f "$work/old-open-resources.json" ]; then cat "$work/old-open-resources.json"; fi
         fail "older CLI did not open or report an explicit capacity refusal"; }
OLD_OPENED=$("$OBSERVER_PYTHON" - "$work/old_open.out" <<'PY'
import json, re, sys
out = '\n'.join(json.loads(line)['output'] for line in open(sys.argv[1]))
print(1 if re.search(r'^opened a\b', out, re.M) else 0)
PY
)
if [ "$OLD_OPENED" -eq 1 ]; then
    wallet_cli_driver reader_resources.py /work/cli/kaspa-cli /work/alice "$PW" \
        /work/old-reader.json /work/old-reader-resources.json "$GROWN_KEYS" \
        "read/export and capacity refusal; no full downgrade support" "$QASPA_OLD_CLI_SOURCE" >"$work/old_reader.out" 2>"$work/old_reader.stderr" \
        || { cat "$work/old_reader.out"; cat "$work/old_reader.stderr";
             if [ -f "$work/old-reader-resources.json" ]; then cat "$work/old-reader-resources.json"; fi
             fail "older CLI read/export/capacity check"; }
fi
after_sha=$(sha256sum "$work/alice/.kaspa/a.wallet" | cut -d' ' -f1)
[ "$backup_sha" = "$(sha256sum "$work/offline/alice-covered.wallet" | cut -d' ' -f1)" ] || fail "older CLI mutated the backup"
[ "$before_sha" = "$after_sha" ] || fail "older CLI mutated the working wallet on read/refusal/export"
cp "$work/cli/current-kaspa-cli" "$work/cli/kaspa-cli"
if [ "$OLD_OPENED" -eq 1 ]; then
    # no balance comparison: the older CLI refused the admission-2 node instead of reading it
    grep -q "not on this wallet's PQ profile" "$work/old_reader.out" || fail "older CLI did not refuse the admission-2 node"
    originals_match_fixture old_reader
    session old_export_restored old-reader-restored "$NODE_URL" "pq restore /work/old-reader-export.wallet" "restored a" \
        "pq keys list" "^capacity keys=$GROWN_KEYS/[0-9]+ payments=1025/" \
        "pq status $FIRST_ID" "^operation $FIRST_ID accepted" "pq status" "$SYNTHETIC_LAST"
    originals_match_fixture old_export_restored
    [ "$(grab old_export_restored 'full_hash=([0-9a-f]+)')" = "$FIRST_HASH" ] || fail "old/new export changed the real original"
    echo "== OLD_READER_RECOVERY_PASS: kind=$QASPA_OLD_CLI_KIND source=$QASPA_OLD_CLI_SOURCE sha256=$QASPA_OLD_CLI_SHA256; finite read/export only; the admission-2 node refused"
    cat "$work/old-reader-resources.json"
else
    session new_reader_after_refusal alice "$NODE_URL" "pq open a" "opened a" \
        "pq status $FIRST_ID" "^operation $FIRST_ID accepted" \
        "pq backup export /work/qualified-reader-export.wallet" "sha256 [0-9a-f]{64}"
    [ "$(grab new_reader_after_refusal 'full_hash=([0-9a-f]+)')" = "$FIRST_HASH" ] || fail "old refusal changed the original"
    echo "== OLD_READER_REFUSAL_PASS: kind=$QASPA_OLD_CLI_KIND source=$QASPA_OLD_CLI_SOURCE sha256=$QASPA_OLD_CLI_SHA256; unchanged; qualified new reader required"
    cat "$work/old-open-resources.json"
fi
echo

echo "== lose only the disposable working copy; send late funds to its old receive and payout destinations"
rm -rf "$work/alice"
session late bob "$NODE_URL" "pq open bob" "opened bob" "pq send $OLD_RECEIVE 50000000 1000000" "^operation $ID submitted"
LATE_TX=$(grab late 'submitted: txid=([0-9a-f]+)')
observe utxos "$PAYOUT" >"$work/payout-before-late.json"
mine 25
observe utxos "$PAYOUT" >"$work/payout-after-late.json"
observe dag >"$work/late-dag.json"
LATE_REWARD=$("$OBSERVER_PYTHON" - "$work/payout-before-late.json" "$work/payout-after-late.json" "$work/late-dag.json" "$MATURITY" <<'PY'
import json, sys
before, after, dag = [json.load(open(p)) for p in sys.argv[1:4]]
eligible = [outpoint for outpoint, entry in after.items()
            if outpoint not in before and entry[2] and entry[1] + int(sys.argv[4]) <= dag['virtual_daa']]
assert eligible, 'no new mature payout reward'
print(sorted(eligible)[0])
PY
)
session restored restored "$NODE_URL" "pq restore /work/offline/alice-covered.wallet" "restored a" \
    "pq keys list" "^capacity keys=[0-9]+/[0-9]+ payments=1024/" \
    "pq balance" "^balance total=" "pq resume $FIRST_ID" "no payment operation" "pq status" "$SYNTHETIC_LAST"
balance_matches_node restored
originals_match_fixture restored
observe utxos "$OLD_RECEIVE" >"$work/late-receive.json"
"$OBSERVER_PYTHON" - "$work/late-receive.json" "$LATE_TX" <<'PY'
import json, sys
assert json.load(open(sys.argv[1]))[sys.argv[2] + ':0'][0] == 50000000
PY

session new_change restored "$NODE_URL" "pq open a" "opened a" "pq keys generate 0 3 0" "batch $RESTORE_BATCH generated" \
    "pq backup export /work/restored-covered.wallet" "sha256 [0-9a-f]{64}"
SHA_R=$(grab new_change 'sha256 ([0-9a-f]{64})')
cp "$work/restored-covered.wallet" "$work/offline/restored-covered.wallet"
session recovered_spends restored "$NODE_URL" "pq open a" "opened a" \
    "pq backup verify $RESTORE_BATCH /work/offline/restored-covered.wallet" "restores exactly" \
    "pq backup custody $RESTORE_BATCH $SHA_R disposable test copy in separate directory" "batch $RESTORE_BATCH covered" \
    "pq send $BOB 20000000 500000 from=$LATE_TX:0" "^operation $ID submitted" \
    "pq send $BOB 30000000 1000000 from=$LATE_REWARD" "^operation $ID submitted" \
    "pq keys list" "^capacity keys=[0-9]+/[0-9]+ payments=1026/"
"$OBSERVER_PYTHON" - "$work/recovered_spends.out" <<'PY' >"$work/recovered-ids"
import json, re, sys
found = []
for line in open(sys.argv[1]):
    record = json.loads(line)
    match = re.search(r'^operation ([0-9a-f]{16}-[0-9]+) submitted: txid=([0-9a-f]+)', record['output'], re.M)
    if match:
        found.append(match.groups())
assert len(found) == 2
for operation, transaction in found: print(operation, transaction)
PY
mine 8
while read -r operation transaction; do
    session "accepted-$operation" restored "$NODE_URL" "pq open a" "opened a" \
        "pq status $operation" "^operation $operation accepted"
done <"$work/recovered-ids"
observe utxos "$BOB" >"$work/bob-recovered.json"
"$OBSERVER_PYTHON" - "$work/bob-recovered.json" "$work/recovered-ids" <<'PY'
import json, sys
utxos = json.load(open(sys.argv[1]))
transactions = [line.split()[1] for line in open(sys.argv[2])]
assert [utxos[transaction + ':0'][0] for transaction in transactions] == [20000000, 30000000]
PY
session retained restored "$NODE_URL" "pq open a" "opened a" "pq status" "$SYNTHETIC_LAST"
originals_match_fixture retained
echo "== measure ordinary scan at the finite key ceiling on a disposable copy; existing funds and originals stay retained"
scan_started_seconds=$SECONDS
mkdir -p "$work/scan-capacity/.kaspa"
source_wallet_sha=$(sha256sum "$work/restored/.kaspa/a.wallet" | cut -d' ' -f1)
cp "$work/restored/.kaspa/a.wallet" "$work/scan-capacity/.kaspa/a.wallet"
scan_keys=$(grab retained '^capacity keys=([0-9]+)/')
scan_initial_keys=$scan_keys
[ "$scan_keys" -lt "$KEY_LIMIT" ] || fail "scan fixture must start below the selected key ceiling"
scan_steps=()
scan_batch=$((RESTORE_BATCH + 1))
while [ "$scan_keys" -lt "$KEY_LIMIT" ]; do
    batch_keys=$((KEY_LIMIT - scan_keys))
    [ "$batch_keys" -le 64 ] || batch_keys=64
    scan_steps+=("pq keys generate $batch_keys 0 0" "^batch [0-9]+ generated")
    scan_keys=$((scan_keys + batch_keys))
    scan_batch=$((scan_batch + 1))
done
# Preparation is outside the measured read-only session; no new destination is allocated for payment or funded.
if [ "$WALLET_PROFILE" = pq-testnet-3 ]; then
    # Fresh addresses remain hidden until the whole extension is covered. Use the public
    # issuance path for every batch, keeping preparation separate from the measured scan.
    session scan_extend scan-capacity "$NODE_URL" "pq open a" "opened a" "${scan_steps[@]}" \
        "pq backup export /work/offline/scan.wallet" "sha256 [0-9a-f]{64}"
    scan_sha=$(grab scan_extend 'sha256 ([0-9a-f]{64})')
    scan_steps=()
    for ((batch=RESTORE_BATCH+1; batch<scan_batch; batch++)); do
        scan_steps+=("pq backup verify $batch /work/offline/scan.wallet" "restores exactly"
                     "pq backup custody $batch $scan_sha separate test copy" "batch $batch covered")
    done
fi
session scan_prepare scan-capacity "$NODE_URL" "pq open a" "opened a" "${scan_steps[@]}" \
    "pq keys list" "^capacity keys=$KEY_LIMIT/" "pq status" "$SYNTHETIC_LAST"
originals_match_fixture scan_prepare
[ "$(sha256sum "$work/restored/.kaspa/a.wallet" | cut -d' ' -f1)" = "$source_wallet_sha" ] \
    || fail "scan preparation changed the original restored wallet"
"$OBSERVER_PYTHON" - "$((SECONDS - scan_started_seconds))" "$scan_initial_keys" "$KEY_LIMIT" <<'PY' >"$work/scan-keys-preparation.json"
import json, sys
print(json.dumps({'elapsed_seconds': int(sys.argv[1]), 'initial_keys': int(sys.argv[2]), 'final_keys': int(sys.argv[3]),
                  'scope': 'ordinary key generation on a disposable copy, excluded from read-only scan timing'}))
PY
"$OBSERVER_PYTHON" "$here/scan_resources.py" keys "$ctr" "$work" scan-capacity a "$NODE_URL" "$NODE_GRPC" "$PW" "$PAYOUT" "${pids[0]}" "$KASPAD_BIN"

# Compare every key, not only counts and the two funded destinations, across the real old/new and stale restores.
"$OBSERVER_PYTHON" "$here/key_projection.py" "$work" "$FIRST_ID" "$NEXT_BATCH" "$OLD_OPENED"

publish_capacity_evidence
echo "== CAPACITY_CONTINUATION_PASS: new spend after both 1024 caps, stale lost-copy restore, old receive/payout late funds spent (transcript $work)"

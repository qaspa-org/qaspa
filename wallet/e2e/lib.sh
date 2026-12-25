# Shared helpers for the wallet CLI scenarios (run.sh, h4.sh). Source after setting: work, ctr, here, PW,
# OBSERVER_PYTHON and NODE_GRPC (host:port of the node's gRPC, for observe.py).
# H2/H3/H4 and other existing callers always start on the original pilot. Only a caller that explicitly selects a
# supported profile below may change these bindings; an inherited environment variable cannot relabel old fixtures.
WALLET_CLI_NETWORK=devnet
WALLET_ADDRESS_PREFIX=qaspa-dev1
WALLET_NODE_FLAG=--pq-devnet
WALLET_PROFILE=pq-devnet-1
wallet_select_profile() {
    case "$1" in
        pq-devnet-1)
            WALLET_CLI_NETWORK=devnet; WALLET_ADDRESS_PREFIX=qaspa-dev1; WALLET_NODE_FLAG=--pq-devnet ;;
        pq-testnet-2)
            WALLET_CLI_NETWORK=testnet-2; WALLET_ADDRESS_PREFIX=qaspa-test2; WALLET_NODE_FLAG=--pq-testnet ;;
        *) echo "unsupported wallet E2E profile: $1" >&2; return 2 ;;
    esac
    WALLET_PROFILE=$1
}

fail() { echo "FAIL: $*"; exit 1; }
observe() { "$OBSERVER_PYTHON" "$here/observe.py" "$NODE_GRPC" "$@"; }

# start_cli_container: a linux/amd64 container holding the CLI binary; every session is a fresh kaspa-cli in it
start_cli_container() {
    mkdir -p "$work/cli" "$work/offline"
    cp "$CLI_LINUX_BIN" "$work/cli/kaspa-cli"
    # Linux Docker bridge cannot reach a host service bound to 127.0.0.1. Keep the devnet private.
    local network=(--add-host host.docker.internal:host-gateway)
    WALLET_CLI_HOST_NET=0
    if [[ "$(uname -s)" == Linux ]]; then
        network=(--network host --user "$(id -u):$(id -g)")
        WALLET_CLI_HOST_NET=1
    fi
    # Support binaries built against the newer native CI glibc; Python drives the existing PTY harness.
    docker run -d --platform linux/amd64 --name "$ctr" "${network[@]}" -v "$work:/work" -v "$here:/drv:ro" python:3.13-trixie sleep infinity >/dev/null
}

# Kill the exact CLI executable in this disposable container, never a host process.
kill_cli() {
    docker exec "$ctr" python3 -c '
import os, signal
killed = 0
for pid in os.listdir("/proc"):
    if not pid.isdecimal():
        continue
    try:
        if os.readlink(f"/proc/{pid}/exe") == "/work/cli/kaspa-cli":
            os.kill(int(pid), signal.SIGKILL)
            killed += 1
    except (FileNotFoundError, ProcessLookupError, PermissionError):
        pass
assert killed == 1, f"expected one held CLI process, killed {killed}"
'
}

# session <name> <home> <url> <command> <expect> [<command> <expect>]...: one fresh kaspa-cli process
session() {
    local name=$1 home=$2 url=$3; shift 3
    if [[ "${WALLET_CLI_HOST_NET:-0}" == 1 && "$url" == ws://host.docker.internal:* ]]; then
        url="ws://127.0.0.1:${url##*:}"
    fi
    "$OBSERVER_PYTHON" - "$work/$name.json" "$url" "$WALLET_CLI_NETWORK" "$@" <<'PY'
import json, sys
out, url, network, rest = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4:]
steps = [[f"network {network}", "Setting network id"], [f"connect {url}", r"Connected to"]]
steps += [[rest[i], rest[i + 1]] for i in range(0, len(rest), 2)]
json.dump(steps, open(out, "w"))
PY
    docker exec -e QASPA_E2E_WORDS_FILE="${SESSION_WORDS_FILE:-}" "$ctr" \
        python3 /drv/cli_session.py /work/cli/kaspa-cli "/work/$home" "${SESSION_PW:-$PW}" "/work/$name.json" \
        >"$work/$name.out" 2>&1 || { [ -n "${KILLED_SESSION:-}" ] && return 0; cat "$work/$name.out"; fail "session $name"; }
    echo "   session $name ok"
}
# grab <session> <regex with one group>: the first match in a session's output
grab() { "$OBSERVER_PYTHON" -c 'import json,re,sys
for l in open(sys.argv[1]):
    m = re.search(sys.argv[2], json.loads(l)["output"], re.M)
    if m: print(m.group(1)); break
else: sys.exit("no match")' "$work/$1.out" "$2"; }

op_state() { grab "$1" "operation $2 ([a-z]+)"; }
ID='[0-9a-f]{16}-[0-9]+'

# balance_matches_node <session>: the session ran `pq keys list` and `pq balance`; the wallet's UTXOs for every key it
# lists equal the node's (miner stopped)
balance_matches_node() {
    "$OBSERVER_PYTHON" - "$work/$1.out" "$here/observe.py" "$NODE_GRPC" "$WALLET_ADDRESS_PREFIX" <<'PY' || fail "balance of $1 differs from the node"
import json, re, subprocess, sys
out = "\n".join(json.loads(l)["output"] for l in open(sys.argv[1]))
addresses = sorted(set(re.findall(r"(" + re.escape(sys.argv[4]) + r"[0-9a-z]+) (?:fresh|retired|allocated to \S+)$", out, re.M)))
assert addresses, "no keys listed"
node = json.loads(subprocess.check_output([sys.executable, sys.argv[2], sys.argv[3], "utxos", *addresses]))
wallet = {f"{m[0]}:{m[1]}": int(m[2]) for m in re.findall(r"^utxo (\w+):(\d+) (\d+) ", out, re.M)}
assert wallet and wallet == {k: v[0] for k, v in node.items()}, (wallet, node)
print(f"   wallet = node: {len(wallet)} outputs, {sum(wallet.values())} sompi over {len(addresses)} keys")
PY
}

# maturity_matches_rule <session> <maturity daa>: the session ran `pq balance` over coinbase rewards only (miner
# stopped); exactly the rewards inside the maturity window are flagged and left out of spendable. Prints spendable + 1
maturity_matches_rule() {
    "$OBSERVER_PYTHON" - "$work/$1.out" "$(observe dag)" "$2" <<'PY'
import json, re, sys
out = "\n".join(json.loads(l)["output"] for l in open(sys.argv[1]))
virtual = json.loads(sys.argv[2])["virtual_daa"]
utxos = re.findall(r"^utxo \w+:\d+ (\d+) \S+ daa=(\d+) ?(\S*)", out, re.M)
immature = [u for u in utxos if "immature" in u[2]]
assert immature, "expected rewards still inside the maturity window"
for amount, daa, flags in utxos:  # every output here is a coinbase reward
    assert ("immature" in flags) == (int(daa) + int(sys.argv[3]) > virtual), (amount, daa, flags, virtual)
total, spendable = map(int, re.search(r"^balance total=(\d+) spendable=(\d+)", out, re.M).groups())
assert spendable == sum(int(a) for a, _, f in utxos if "immature" not in f) and spendable < total
print(spendable + 1)
PY
}

# A second node B for reorgs. The caller sets RPC_PORT, B_RPC, B_BORSH and the array pids.
start_b() { # p2p port, extra kaspad args
    "$KASPAD_BIN" "$WALLET_NODE_FLAG" --utxoindex --enable-unsynced-mining --nologfiles --disable-upnp --nodnsseed \
        --appdir="$work/nodeB" --rpclisten=127.0.0.1:$B_RPC --rpclisten-borsh=127.0.0.1:$B_BORSH \
        --listen=127.0.0.1:$1 "${@:2}" >>"$work/nodeB.log" 2>&1 &
    b=$!; pids+=($b)
}
stop_b() { kill "$b"; wait "$b" 2>/dev/null || true; }
sink() { "$OBSERVER_PYTHON" "$here/observe.py" "127.0.0.1:$1" dag | "$OBSERVER_PYTHON" -c 'import json,sys; d=json.load(sys.stdin); print(d["blocks"], *d["tips"])'; }
same_dag() { local a b_; a=$(sink $RPC_PORT 2>/dev/null) b_=$(sink $B_RPC 2>/dev/null); [ -n "$a" ] && [ "$a" = "$b_" ]; }

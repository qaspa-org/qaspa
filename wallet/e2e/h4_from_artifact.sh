#!/usr/bin/env bash
# H4 from Mining's retained H3 artifact, following testing/fixtures/README.md on mvp/mining-network
# ("Resume the retained H3 node for Wallet H4").
#
#   h4_from_artifact.sh --run <Mining Network Baseline run id>    download, then run
#   h4_from_artifact.sh --verified-run RUN DIR                    pinned Testnet3 transfer from h3_transfer.py
#   h4_from_artifact.sh <extracted artifact root>                 replay only, not qualified H4
# Optional H4_OUTPUT_DIR: new directory for public receipt and stopped node for H5.
# RUN_H4_SUPPLEMENT=1 also verifies lost-acknowledgement recovery on private copies of that checkpoint.
#
# With --run, the run must be a SUCCESSFUL "Mining Network Baseline" run whose head is the required Mining commit: the
# current head of PR #34 (sibling mode), or H4_MINING_COMMIT when set (combined mode on master: this same checkout); a
# failed or cancelled run's always() upload is diagnostic, not H3. The artifact's checksums and Mining's offline
# converter check run first; the original receipt and database are never modified (the node runs on a copy).
#
# The retained node is Mining's own Linux build (built-cli/kaspad) on the retained database, listening on its own
# loopback only (the PQ profile rejects public listeners). Inside the same container a plain TCP forwarder exposes
# those loopback ports to this host, so the guard is not weakened. The chain is advanced by MINER_BIN paying a public
# corpus address (testing/fixtures/pq_payment_v1.json key 5), never the wallet; then wallet/e2e/h4.sh runs.
#
# Needs CLI_LINUX_BIN, OBSERVER_PYTHON and Docker or WALLET_CLI_NATIVE=1 on Linux x86_64.
# --run uses gh here. --verified-run uses H4_MINING_COMMIT, H3_METADATA_SHA256 and H3_ARCHIVE_SHA256
# supplied directly from authenticated acquisition, independently of the transferred ZIP and metadata.
set -euo pipefail
# every Python check below must run: assertions are never optimized away
unset PYTHONOPTIMIZE
: "${CLI_LINUX_BIN:?}" "${OBSERVER_PYTHON:?}"
here="$(cd "$(dirname "$0")" && pwd)"
fail() { echo "FAIL: $*"; exit 1; }
source "$here/lib.sh"
wallet_select_handoff
label=H4-REPLAY
run=""
transfer=""
# The required Mining commit, re-read at every check: PR #34's live head, or the fixed same-checkout commit.
required_mining_head() {
    if [ -n "${H4_MINING_COMMIT:-}" ]; then echo "$H4_MINING_COMMIT"; else gh pr view 34 -R qaspa-org/qaspa --json headRefOid -q .headRefOid; fi
}
if [ "${1:-}" = "--verified-run" ]; then
    [[ "$WALLET_PROFILE" == pq-testnet-3 && $# == 3 ]] || fail "expected --verified-run RUN DIR for Testnet3"
    run=$2
    sha=${H4_MINING_COMMIT:?exact Mining commit}
    [[ "$sha" == "$(git -C "$here" rev-parse HEAD)" ]] || fail "wrong integrated checkout"
    art="$(mktemp -d)/mining"
    unset GH_TOKEN GITHUB_TOKEN
    transfer=$(python3 -I -B "$here/h3_transfer.py" verify "$run" "$sha" "$3" "$art")
    label=H4
    echo "== H3 artifact of authenticated Mining run $run at $sha in $art"
elif [ "${1:-}" = "--run" ]; then
    run=${2:?run id}
    meta=$(gh run view "$run" -R qaspa-org/qaspa --json name,status,conclusion,headSha -q '"\(.name)|\(.status)|\(.conclusion)|\(.headSha)"')
    IFS='|' read -r name status conclusion sha <<<"$meta"
    head=$(required_mining_head)
    [ "$name" = "Mining Network Baseline" ] && [ "$status" = completed ] && [ "$conclusion" = success ] \
        || fail "run $run is '$name' $status/$conclusion: only a successful Mining Network Baseline run qualifies H3"
    [ "$sha" = "$head" ] || fail "run $run is for $sha, but the required Mining commit is $head"
    art="$(mktemp -d)"
    gh run download "$run" -R qaspa-org/qaspa -n "$MINING_ARTIFACT-$sha" -D "$art"
    [ "$(cat "$art/source.txt")" = "$sha" ] || fail "artifact source differs from successful run"
    label=H4
    echo "== H3 artifact of successful run $run at $sha in $art"
else
    art="$(cd "${1:?usage: h4_from_artifact.sh --run <id> | <artifact root>}" && pwd)"
fi

cd "$art"
shasum -a 256 -c artifact-inputs.sha256 >/dev/null || fail "artifact-inputs.sha256"
(cd h3 && shasum -a 256 -c receipt.sha256 >/dev/null && shasum -a 256 -c node-data.sha256 >/dev/null) || fail "h3 checksums"
if [ "$WALLET_PROFILE" = pq-testnet-3 ]; then
    [ "$(git -C "$here" rev-parse HEAD)" = "$(cat source.txt)" ] || fail "H3 is from another checkout"
    [ "$(git -C "$here" rev-parse 'HEAD^{tree}')" = "$(cat source-tree.txt)" ] || fail "H3 source tree changed"
    (cd "$here/../.." && shasum -a 256 -c "$art/source-inputs.sha256" >/dev/null) || fail "H3 inputs changed"
    for file in pq_testnet3.json pq_mining_h3_handoff.py pq_payment_v1.py; do
        cmp "$here/../../testing/fixtures/$file" "h3/$file" || fail "mismatched H3 verifier inputs"
    done
    python3 -B "$here/h2_projection.py" "$H2_DIR" "$(cat source.txt)" "$CLI_LINUX_BIN" --verify corpus/pq_mining_h2_payout.json
fi
python3 -B h3/pq_mining_h3_handoff.py h3/h3-receipt.json --check || fail "Mining's offline H3 check"
echo "== artifact checksums and Mining's offline H3 check pass"

if [ "$WALLET_PROFILE" = pq-testnet-3 ]; then
    # The exact Mining producer supplies both executables. ZIP extraction loses executable bits.
    MINER_BIN="$(mktemp -d)/miner-agent"
    install -m 755 "$art/built-cli/miner-agent" "$MINER_BIN"
    export MINER_BIN
else
    : "${MINER_BIN:?}"
fi

if [ -n "${H4_OUTPUT_DIR:-}" ]; then
    mkdir -m 700 "$H4_OUTPUT_DIR"
    work="$(cd "$H4_OUTPUT_DIR" && pwd)"
else
    work="$(mktemp -d)"
fi
cp -a h3/node-data "$work/appdir"
node="qaspa-wallet-h3node-$$"
h4_work_pointer="$(mktemp)"
native_pids=()
cleanup() {
    rm -f "$h4_work_pointer"
    if [[ "${WALLET_CLI_NATIVE:-0}" == 1 ]]; then
        for pid in "${native_pids[@]}"; do kill -TERM "$pid" 2>/dev/null || true; done
        for pid in "${native_pids[@]}"; do wait "$pid" 2>/dev/null || true; done
    else
        docker rm -f "$node" >/dev/null 2>&1 || true
    fi
}
trap cleanup EXIT
GRPC_PORT=${H4_GRPC_PORT:-26110}; BORSH_PORT=${H4_BORSH_PORT:-27110}
if [[ "${WALLET_CLI_NATIVE:-0}" == 1 ]]; then
    [[ "$(uname -s)-$(uname -m)" = Linux-x86_64 ]] || fail "native H4 requires Linux x86_64"
    p2p=${H4_P2P_PORT:-26111}
    install -m 755 "$art/built-cli/kaspad" "$work/kaspad"
    "$work/kaspad" --version
    "$MINER_BIN" --version
    "$work/kaspad" "$WALLET_NODE_FLAG" --appdir="$work/appdir" --utxoindex --enable-unsynced-mining --nologfiles \
        --disable-upnp --nodnsseed --rpclisten="127.0.0.1:$GRPC_PORT" --rpclisten-borsh="127.0.0.1:$BORSH_PORT" \
        --listen="127.0.0.1:$p2p" >"$work/node.log" 2>&1 &
    native_pids+=($!)
    if [[ "$WALLET_PROFILE" = pq-testnet-3 ]]; then
        companion_dir=$(mktemp -d)
        "$work/kaspad" "$WALLET_NODE_FLAG" --appdir="$companion_dir" --nologfiles --disable-upnp --nodnsseed \
            --rpclisten="127.0.0.1:$((GRPC_PORT + 2))" --listen="127.0.0.1:$((p2p + 2))" \
            --connect="127.0.0.1:$p2p" >"$work/companion.log" 2>&1 &
        native_pids+=($!)
    fi
else
    # Mining's binary was built on its CI runner; a current Debian base provides a new enough glibc and Python
    user_args=()
    if [[ "$(uname -s)" == Linux ]]; then
        user_args=(--user "$(id -u):$(id -g)")
    fi
    docker run -d --platform linux/amd64 --name "$node" -e WALLET_NODE_FLAG="$WALLET_NODE_FLAG" ${user_args[@]+"${user_args[@]}"} -v "$art:/art:ro" -v "$work:/work" -v "$here:/drv:ro" \
        -p "127.0.0.1:$GRPC_PORT:26110" -p "127.0.0.1:$BORSH_PORT:27110" python:3.13-trixie bash -c '
        cp /art/built-cli/kaspad /work/kaspad && chmod +x /work/kaspad
        /work/kaspad "$WALLET_NODE_FLAG" --appdir /work/appdir --utxoindex --enable-unsynced-mining --nologfiles --disable-upnp --nodnsseed \
            --rpclisten=127.0.0.1:16110 --rpclisten-borsh=127.0.0.1:17110 --listen=127.0.0.1:16111 >/work/node.log 2>&1 &
        node_pid=$!
        echo "$node_pid" >/work/node.pid
        if [ "$WALLET_NODE_FLAG" = --pq-testnet-3 ]; then
            /work/kaspad "$WALLET_NODE_FLAG" --appdir /tmp/companion --nologfiles --disable-upnp --nodnsseed \
                --rpclisten=127.0.0.1:16112 --listen=127.0.0.1:16113 --connect=127.0.0.1:16111 >/work/companion.log 2>&1 &
            peer_pid=$!
        fi
        QASPA_PROXY_LISTEN_HOST=0.0.0.0 python3 /drv/hold_proxy.py 26110 127.0.0.1:16110 1000000000000 /work/never-held &
        QASPA_PROXY_LISTEN_HOST=0.0.0.0 python3 /drv/hold_proxy.py 27110 127.0.0.1:17110 1000000000000 /work/never-held &
        wait "$node_pid" || exit $?
        if [ -n "${peer_pid:-}" ]; then kill -INT "$peer_pid" && wait "$peer_pid"; fi' >/dev/null
fi
for _ in $(seq 120); do
    if [[ "${WALLET_CLI_NATIVE:-0}" == 1 ]]; then
        for pid in "${native_pids[@]}"; do
            kill -0 "$pid" 2>/dev/null || fail "native H4 node exited during startup, see $work/*.log"
        done
    fi
    "$OBSERVER_PYTHON" "$here/observe.py" "127.0.0.1:$GRPC_PORT" dag >/dev/null 2>&1 && break
    sleep 1
done
"$OBSERVER_PYTHON" "$here/observe.py" "127.0.0.1:$GRPC_PORT" dag >/dev/null || { tail -20 "$work/node.log"; fail "the retained node did not start"; }
echo "== retained H3 node resumed from a copy of its database (log $work/node.log)"

python3 -B h3/pq_mining_h3_handoff.py h3/h3-receipt.json --grpc "127.0.0.1:$GRPC_PORT" \
    --wrpc-borsh "ws://host.docker.internal:$BORSH_PORT" >"$work/h4-input.json" || fail "Mining's converter"
cp h3/h3-receipt.json "$work/h3-receipt.original.json"
if [ "$label" = H4 ]; then
    python3 - "$work/h4-input.json" "$run" "$sha" "$transfer" <<'PY'
import json,sys
from pathlib import Path
p = Path(sys.argv[1])
data = json.loads(p.read_text())
if data["source"]["mining_commit"] != sys.argv[3]:
    sys.exit("binding check failed: the converted H3 source is not the qualified Mining commit")
data["source"]["mining_run_id"] = int(sys.argv[2])
if sys.argv[4]:
    data["source"]["h3_transfer"] = json.loads(sys.argv[4])
p.write_text(json.dumps(data, indent=2) + "\n")
PY
fi

H4_LABEL="$label" H4_EXPECTED_MINING_HEAD="${sha:-}" H4_RECEIPT_OUT="$work/h4-receipt.json" H4_WORK_DIR_OUT="$h4_work_pointer" \
    H4_MINER_BIN="$MINER_BIN" H4_MINER_PAYOUT="$OTHER" bash "$here/h4.sh" "$work/h4-input.json"
if [ "$label" = H4 ]; then
    if [[ "$WALLET_PROFILE" == pq-testnet-3 ]]; then
        [[ "$(git -C "$here" rev-parse HEAD)" == "$sha" ]] || fail "checkout changed while H4 was running"
    fi
    current_head="$(required_mining_head)"
    [ "$current_head" = "$sha" ] || fail "Mining HEAD changed while H4 was running: $sha -> $current_head"
fi
# the same disposable chain stays available for Services (H5): the node's database after H4 is kept, never reset
# Stop the actual node via its handled SIGINT, not the shell hosting its background process.
if [[ "${WALLET_CLI_NATIVE:-0}" == 1 ]]; then
    for pid in "${native_pids[@]}"; do kill -TERM "$pid"; done
    for pid in "${native_pids[@]}"; do wait "$pid" || fail "native node did not exit cleanly"; done
    native_pids=()
else
    docker exec "$node" bash -c 'kill -INT "$(cat /work/node.pid)"'
    for _ in $(seq 120); do
        [ "$(docker inspect -f '{{.State.Running}}' "$node")" = false ] && break
        sleep 1
    done
    [ "$(docker inspect -f '{{.State.Running}}' "$node")" = false ] || fail "node did not close its database"
    [ "$(docker inspect -f '{{.State.ExitCode}}' "$node")" = 0 ] || fail "node did not exit cleanly"
fi
grep -Fq 'Kaspad has stopped' "$work/node.log" || fail "no graceful kaspad shutdown evidence"
# Bind the public receipt, original H3 metadata, binary and closed node snapshot.
python3 - "$work" <<'PY'
from pathlib import Path
import hashlib, sys
root = Path(sys.argv[1])
files = [root / name for name in ("h4-receipt.json", "h3-receipt.original.json", "kaspad")]
files += sorted(p for p in (root / "appdir").rglob("*") if p.is_file())
if len(files) <= 3:
    sys.exit("binding check failed: the closed appdir is empty")
with (root / "h4-artifact.sha256").open("w") as out:
    for path in files:
        if path.is_symlink():
            sys.exit(f"binding check failed: {path} is a symlink")
        with path.open("rb") as stream:
            digest = hashlib.file_digest(stream, "sha256").hexdigest()
        out.write(f"{digest}  {path.relative_to(root)}\n")
PY
(cd "$work" && shasum -a 256 -c h4-artifact.sha256 >/dev/null)
if [ "${RUN_H4_SUPPLEMENT:-0}" = 1 ]; then
    [ "$label" = H4 ] || fail "supplement requires qualified H3, not a replay"
    h4_private_work="$(cat "$h4_work_pointer")"
    [ -d "$h4_private_work/alice2" ] || fail "restored H4 profile missing"
    KASPAD_BIN="$work/kaspad" "$here/h4_supplement.sh" "$work" "$h4_private_work"
    (cd "$work" && shasum -a 256 -c h4-artifact.sha256 >/dev/null) || fail "supplement modified H5 handoff"
    # The supplement's public receipt joins the handoff manifest only once it is bound to this H4 receipt and source.
    python3 - "$work" <<'PY' || fail "supplement receipt is not bound to this H4"
import hashlib, json, sys
from pathlib import Path
root = Path(sys.argv[1])
supplement = json.loads((root / "h4-supplement-receipt.json").read_text())
h4 = json.loads((root / "h4-receipt.json").read_text())
def check(ok, why):
    if not ok:
        sys.exit(f"binding check failed: {why}")
check(supplement["label"] == "H4-SUPPLEMENT", "label")
check(supplement["h4_receipt_sha256"] == hashlib.sha256((root / "h4-receipt.json").read_bytes()).hexdigest(), "H4 receipt digest")
check(supplement["source"] == h4["h3_receipt"]["source"], "H3 source")
check(supplement["wallet_commit"] == h4["wallet_commit"], "wallet commit")
with (root / "h4-artifact.sha256").open("a") as out:
    digest = hashlib.sha256((root / "h4-supplement-receipt.json").read_bytes()).hexdigest()
    out.write(f"{digest}  h4-supplement-receipt.json\n")
PY
    (cd "$work" && shasum -a 256 -c h4-artifact.sha256 >/dev/null) || fail "handoff manifest with the supplement receipt"
fi
echo "== $label chain retained for Services: $work (public receipt, exact node binary, closed appdir, checksums)"

#!/usr/bin/env bash
# H4 from Mining's retained H3 artifact, following testing/fixtures/README.md on mvp/mining-network
# ("Resume the retained H3 node for Wallet H4").
#
#   h4_from_artifact.sh --run <Mining Network Baseline run id>    download, then run
#   h4_from_artifact.sh <extracted artifact root>                 run on an already extracted artifact
#
# With --run, the run must be a SUCCESSFUL "Mining Network Baseline" run whose head is the current head of PR #34; a
# failed or cancelled run's always() upload is diagnostic, not H3. The artifact's checksums and Mining's offline
# converter check run first; the original receipt and database are never modified (the node runs on a copy).
#
# The retained node is Mining's own Linux build (built-cli/kaspad) on the retained database, listening on its own
# loopback only (the PQ profile rejects public listeners). Inside the same container a plain TCP forwarder exposes
# those loopback ports to this host, so the guard is not weakened. The chain is advanced by MINER_BIN paying a public
# corpus address (testing/fixtures/pq_payment_v1.json key 5), never the wallet; then wallet/e2e/h4.sh runs.
#
# Needs: CLI_LINUX_BIN, OBSERVER_PYTHON, MINER_BIN, Docker with linux/amd64, gh (for --run).
set -euo pipefail
: "${CLI_LINUX_BIN:?}" "${OBSERVER_PYTHON:?}" "${MINER_BIN:?}"
here="$(cd "$(dirname "$0")" && pwd)"
fail() { echo "FAIL: $*"; exit 1; }
if [ "${1:-}" = "--run" ]; then
    run=${2:?run id}
    meta=$(gh run view "$run" -R qaspa-org/qaspa --json name,status,conclusion,headSha -q '"\(.name)|\(.status)|\(.conclusion)|\(.headSha)"')
    IFS='|' read -r name status conclusion sha <<<"$meta"
    head=$(gh pr view 34 -R qaspa-org/qaspa --json headRefOid -q .headRefOid)
    [ "$name" = "Mining Network Baseline" ] && [ "$status" = completed ] && [ "$conclusion" = success ] \
        || fail "run $run is '$name' $status/$conclusion: only a successful Mining Network Baseline run qualifies H3"
    [ "$sha" = "$head" ] || fail "run $run is for $sha, but PR #34's head is $head"
    art="$(mktemp -d)"
    gh run download "$run" -R qaspa-org/qaspa -n "mining-network-$sha" -D "$art"
    echo "== H3 artifact of successful run $run at $sha in $art"
else
    art="$(cd "${1:?usage: h4_from_artifact.sh --run <id> | <artifact root>}" && pwd)"
fi

cd "$art"
shasum -a 256 -c artifact-inputs.sha256 >/dev/null || fail "artifact-inputs.sha256"
(cd h3 && shasum -a 256 -c receipt.sha256 >/dev/null && shasum -a 256 -c node-data.sha256 >/dev/null) || fail "h3 checksums"
python3 h3/pq_mining_h3_handoff.py h3/h3-receipt.json --check || fail "Mining's offline H3 check"
echo "== artifact checksums and Mining's offline H3 check pass"

work="$(mktemp -d)"
cp -a h3/node-data "$work/appdir"
node="qaspa-wallet-h3node-$$"
miner=""
trap 'docker rm -f "$node" >/dev/null 2>&1 || true; [ -n "$miner" ] && kill "$miner" 2>/dev/null || true' EXIT
GRPC_PORT=${H4_GRPC_PORT:-26110}; BORSH_PORT=${H4_BORSH_PORT:-27110}
# Mining's binary was built on its CI runner; a current Debian base provides a new enough glibc and Python
docker run -d --platform linux/amd64 --name "$node" -v "$art:/art:ro" -v "$work:/work" -v "$here:/drv:ro" \
    -p "127.0.0.1:$GRPC_PORT:26110" -p "127.0.0.1:$BORSH_PORT:27110" python:3.13-slim-trixie bash -c '
    cp /art/built-cli/kaspad /work/kaspad && chmod +x /work/kaspad
    /work/kaspad --pq-devnet --appdir /work/appdir --utxoindex --enable-unsynced-mining --nologfiles \
        --rpclisten=127.0.0.1:16110 --rpclisten-borsh=127.0.0.1:17110 --listen=127.0.0.1:16111 >/work/node.log 2>&1 &
    python3 /drv/hold_proxy.py 26110 127.0.0.1:16110 1000000000000 /work/never-held &
    python3 /drv/hold_proxy.py 27110 127.0.0.1:17110 1000000000000 /work/never-held &
    wait' >/dev/null
for _ in $(seq 120); do "$OBSERVER_PYTHON" "$here/observe.py" "127.0.0.1:$GRPC_PORT" dag >/dev/null 2>&1 && break; sleep 1; done
"$OBSERVER_PYTHON" "$here/observe.py" "127.0.0.1:$GRPC_PORT" dag >/dev/null || { tail -20 "$work/node.log"; fail "the retained node did not start"; }
echo "== retained H3 node resumed from a copy of its database (log $work/node.log)"

python3 h3/pq_mining_h3_handoff.py h3/h3-receipt.json --grpc "127.0.0.1:$GRPC_PORT" \
    --wrpc-borsh "ws://host.docker.internal:$BORSH_PORT" >"$work/h4-input.json" || fail "Mining's converter"
cp h3/h3-receipt.json "$work/h3-receipt.original.json"

OTHER=$("$OBSERVER_PYTHON" -c 'import json; print(json.load(open("'"$here"'/../../testing/fixtures/pq_payment_v1.json"))["keys"][5]["address"])')
H4_LABEL=H4 H4_MINER_BIN="$MINER_BIN" H4_MINER_PAYOUT="$OTHER" "$here/h4.sh" "$work/h4-input.json"
# the same disposable chain stays available for Services (H5): the node's database after H4 is kept, never reset
docker stop "$node" >/dev/null 2>&1 || true
echo "== chain after H4 preserved for Services: $work/appdir (resume with Mining's built-cli/kaspad as in the README)"

#!/usr/bin/env bash
# H2 for Mining: a disposable pq-devnet-1 wallet created through the supported CLI path (`kaspa-cli pq`), with one
# generated batch (receive, change and one payout key), an exported backup read back from a separate directory,
# restored in isolation and verified, a custody acknowledgement, and the covered payout destination reserved.
#
# Writes <out>/wallet_h2_payout.json (public fixture: address, batch digest, artifact SHA-256, source) and
# <out>/wallet_h2_payout.backup (the encrypted backup artifact). The password is PUBLIC TEST DATA: anyone holding the
# fixture can spend rewards paid to this address on a disposable development chain. Never use it elsewhere.
#
# Needs: CLI_LINUX_BIN (linux/amd64 kaspa-cli), Docker with linux/amd64. No node is needed.
set -euo pipefail
: "${CLI_LINUX_BIN:?}"
out="$(cd "${1:?usage: h2_payout.sh <out-dir>}" && pwd)"
here="$(cd "$(dirname "$0")" && pwd)"
PW="qaspa-h2-public-test-password"
work="$(mktemp -d)"
ctr="qaspa-wallet-h2-$$"
trap 'docker rm -f "$ctr" >/dev/null 2>&1 || true' EXIT
mkdir -p "$work/cli" "$work/offline"
cp "$CLI_LINUX_BIN" "$work/cli/kaspa-cli"
user_args=()
if [[ "$(uname -s)" == Linux ]]; then
    user_args=(--user "$(id -u):$(id -g)")
fi
docker run -d --platform linux/amd64 --name "$ctr" ${user_args[@]+"${user_args[@]}"} -v "$work:/work" -v "$here:/drv:ro" python:3.13-trixie sleep infinity >/dev/null

session() { # name, then command/expect pairs
    local name=$1; shift
    python3 - "$work/$name.json" "$@" <<'PY'
import json, sys
rest = sys.argv[2:]
json.dump([["network devnet", "Setting network id"]] + [[rest[i], rest[i + 1]] for i in range(0, len(rest), 2)], open(sys.argv[1], "w"))
PY
    docker exec "$ctr" python3 /drv/cli_session.py /work/cli/kaspa-cli /work/home "$PW" "/work/$name.json" >"$work/$name.out" 2>&1 \
        || { cat "$work/$name.out"; echo "FAIL: session $name"; exit 1; }
}
grab() { python3 -c 'import json,re,sys
for l in open(sys.argv[1]):
    m = re.search(sys.argv[2], json.loads(l)["output"], re.M)
    if m: print(m.group(1)); break
else: sys.exit("no match")' "$work/$1.out" "$2"; }

session h1 "pq create h2-payout" "created wallet" "pq keys generate 4 4 1" "batch 0 generated" \
    "pq backup export /work/h2-payout.backup" "sha256 [0-9a-f]{64}"
SHA=$(grab h1 'sha256 ([0-9a-f]{64})')
cp "$work/h2-payout.backup" "$work/offline/h2-payout.backup"
session h2 "pq open h2-payout" "opened h2-payout" "pq backup verify 0 /work/offline/h2-payout.backup" "restores exactly" \
    "pq backup custody 0 $SHA public disposable test fixture kept in the repository, outside the working profile" "batch 0 covered" \
    "pq payout" "^(qaspa-dev1[0-9a-z]+)" "pq keys list" "allocated to payout"
ADDR=$(grab h2 '^(qaspa-dev1[0-9a-z]+)')
DIGEST=$(grab h2 'batch 0 ([0-9a-f]{64}): covered')
cp "$work/offline/h2-payout.backup" "$out/wallet_h2_payout.backup"
[ "$(shasum -a 256 "$out/wallet_h2_payout.backup" | cut -d' ' -f1)" = "$SHA" ] || { echo "FAIL: artifact digest"; exit 1; }
python3 - "$out/wallet_h2_payout.json" "$ADDR" "$DIGEST" "$SHA" "$PW" "$(git -C "$here" rev-parse HEAD)" <<'PY'
import json, sys
out, addr, digest, sha, pw, src = sys.argv[1:]
json.dump({
    "fixture": "wallet-h2-payout-v1",
    "network": "pq-devnet-1",
    "payout_address": addr,
    "batch": {"id": 0, "digest": digest, "keys": {"receive": 4, "change": 4, "payout": 1}},
    "backup": {"file": "wallet_h2_payout.backup", "sha256": sha, "password": pw, "password_is_public_test_data": True},
    "custody": "the batch was covered in the producing profile (artifact verified by isolated restore, custody acknowledged); the repository copy is the off-profile copy",
    "restored_state": "restoring this backup gives batch 0 uncovered (the artifact predates its own verification) with every key retired: owned and watched, so rewards to the payout address are discovered and spendable, but `pq payout` will not hand the address out again. Configure the address string itself.",
    "produced_by": {"tool": "wallet/e2e/h2_payout.sh via kaspa-cli pq (linux/amd64)", "source": src},
    "use": "Mining: configure as the miner payout address. Reusing it for many rewards needs no new key or backup and makes no unlinkability claim.",
}, open(out, "w"), indent=2)
open(out, "a").write("\n")
PY
cat "$work"/h1.out "$work"/h2.out >"$out/wallet_h2_payout.transcript.jsonl"
echo "== H2 payout $ADDR (batch digest $DIGEST, backup sha256 $SHA)"

#!/usr/bin/env bash
# Checks one host before `docker compose up`: the checkout is the commit named in .env, the built node image carries
# the pq-testnet-2 identity of that same checkout's shared fixture, and kaspad.toml has no example values left.
# With --mining it also checks the miner image and PAYOUT_ADDRESS. It starts no node and opens no database.
# Exit 0 only if every check passes.
set -euo pipefail
mining=false
case "${1:-}" in --mining) mining=true ;; "") ;; *) echo "usage: $0 [--mining]" >&2; exit 2 ;; esac
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../.." && pwd)
fail() { echo "PREFLIGHT FAIL: $*" >&2; exit 1; }

[ -f "$here/.env" ] || fail "no .env (copy .env.example)"
[ -f "$here/kaspad.toml" ] || fail "no kaspad.toml (copy kaspad.toml.example)"
sha=$(sed -n 's/^QASPA_SOURCE_SHA=//p' "$here/.env")
[ -n "$sha" ] || fail "QASPA_SOURCE_SHA is empty in .env"

head=$(git -C "$root" rev-parse HEAD)
[ "$sha" = "$head" ] || fail "QASPA_SOURCE_SHA=$sha but the checkout is $head"
[ -z "$(git -C "$root" status --porcelain --untracked-files=no)" ] || fail "tracked files differ from $head"

grep -q '203\.0\.113\.' "$here/kaspad.toml" && fail "kaspad.toml still has example addresses (203.0.113.x)"
grep -Eq '^[[:space:]]*externalip[[:space:]]*=' "$here/kaspad.toml" && fail "kaspad.toml sets externalip, which kaspad ignores in a config file: use EXTERNAL_IP in .env"
external=$(sed -n 's/^EXTERNAL_IP=//p' "$here/.env")
[[ "$external" =~ ^[0-9]{1,3}(\.[0-9]{1,3}){3}:16411$ ]] || fail "EXTERNAL_IP in .env is '${external:-unset}', expected <public IPv4>:16411"
[[ "$external" == 203.0.113.* ]] && fail "EXTERNAL_IP is still the example address"
grep -Eq '^[[:space:]]*yes[[:space:]]*=' "$here/kaspad.toml" && fail "kaspad.toml sets yes: it would approve deleting archived data"
grep -Eq '^[[:space:]]*unsaferpc[[:space:]]*=[[:space:]]*true' "$here/kaspad.toml" && fail "kaspad.toml sets unsaferpc: never on a node with public or shared RPC"

# RPC must listen on the container's interfaces at the ports docker-compose.yml expects: the miner and nginx reach
# the node over the compose network, which a container-loopback listener refuses (miner fails, edge returns 502).
# Exposure is decided by the compose port publishing (host loopback), not by this address.
rpc_value() { sed -nE "s/^[[:space:]]*$1[[:space:]]*=[[:space:]]*\"([^\"]*)\".*/\1/p" "$here/kaspad.toml"; }
for pair in rpclisten:16210 rpclisten-borsh:17210; do
    key=${pair%%:*} port=${pair#*:}
    value=$(rpc_value "$key")
    [ "$value" = "0.0.0.0:$port" ] || fail "kaspad.toml $key is '${value:-unset}', expected \"0.0.0.0:$port\""
done
json=$(rpc_value rpclisten-json)
[ -z "$json" ] || [ "$json" = "0.0.0.0:18210" ] || fail "kaspad.toml rpclisten-json is '$json', expected \"0.0.0.0:18210\" or unset"

image="qaspa/kaspad:$sha"
docker image inspect "$image" >/dev/null 2>&1 || fail "image $image not built (docker compose build)"
profile=$(docker run --rm "$image" /app/kaspad --pq-testnet --print-pq-profile) || fail "kaspad --print-pq-profile failed"

python3 -I - "$root/testing/fixtures/pq_address_profiles_v1.json" "$profile" <<'PY'
import json, sys
fixture = [p for p in json.load(open(sys.argv[1]))['profiles'] if p['profile'] == 'pq-testnet-2']
assert len(fixture) == 1, 'fixture has no single pq-testnet-2 entry'
fixture, actual = fixture[0], json.loads(sys.argv[2])
identity = actual['identity']
checks = {
    'profile': (identity['profile_name'], fixture['profile']),
    'network': (identity['network_id'], fixture['network_id']),
    'genesis': (identity['genesis']['hash'], fixture['genesis_hash']),
    'chain id': (identity['chain_id'], fixture['chain_id']),
    'premine outputs': (identity['genesis']['spendable_outputs'], 0),
    'proof of work': (actual['timing_and_consensus']['skip_proof_of_work'], False),
    'test build features': (any(actual['build_features'].values()), False),
}
bad = [f'{k}: image {a!r}, expected {e!r}' for k, (a, e) in checks.items() if a != e]
if bad:
    sys.exit('PREFLIGHT FAIL: ' + '; '.join(bad))
print(f"identity OK: genesis {fixture['genesis_hash']} chain {fixture['chain_id']}")
PY
if $mining; then
    payout=$(sed -n 's/^PAYOUT_ADDRESS=//p' "$here/.env")
    [[ "$payout" =~ ^qaspa-test2[0-9a-z]+$ ]] || fail "PAYOUT_ADDRESS is not a qaspa-test2 address"
    docker image inspect "qaspa/miner-agent:$sha" >/dev/null 2>&1 || fail "image qaspa/miner-agent:$sha not built"
fi
suffix=""; if $mining; then suffix=" + miner"; fi
echo "PREFLIGHT PASS: $image$suffix"

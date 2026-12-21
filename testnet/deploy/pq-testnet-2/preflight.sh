#!/usr/bin/env bash
# Checks one host before `docker compose up`. It starts no node, opens no database and mines nothing.
#
#   ./preflight.sh            node-only host (archive, edge)
#   ./preflight.sh --mining   mining host: also the miner image and PAYOUT_ADDRESS
#
# 1. The checkout is the commit named in .env, without changes to tracked files.
# 2. The images were built from that commit: their revision label, and the commit hash compiled into kaspad.
# 3. The node's effective profile: `docker compose run node` with the mounted kaspad.toml and the Compose environment,
#    i.e. exactly what `docker compose up` would start, printed by `kaspad --print-pq-profile` and compared with the
#    pq-testnet-2 entry of this checkout's shared fixture. If this source defines an admission contract version, the
#    image must report the same one.
# 4. kaspad.toml values that Compose depends on (RPC listeners, no externalip, no yes/unsaferpc); EXTERNAL_IP in .env.
# 5. With --mining: `docker compose run miner miner-agent --check-payout` decodes PAYOUT_ADDRESS with the standard
#    decoder and requires a pq-testnet-2 PQ reward address.
# Exit 0 only if every check passes.
set -euo pipefail
mining=false
case "${1:-}" in --mining) mining=true ;; "") ;; *) echo "usage: $0 [--mining]" >&2; exit 2 ;; esac
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../.." && pwd)
fail() { echo "PREFLIGHT FAIL: $*" >&2; exit 1; }
ok() { echo "ok: $*"; }
compose() { docker compose --project-directory "$here" -f "$here/docker-compose.yml" "$@"; }

# 1. Checkout
[ -f "$here/.env" ] || fail "no .env (copy .env.example)"
[ -f "$here/kaspad.toml" ] || fail "no kaspad.toml (copy kaspad.toml.example)"
env_value() { sed -n "s/^$1=//p" "$here/.env" | tail -1; }
sha=$(env_value QASPA_SOURCE_SHA)
[[ "$sha" =~ ^[0-9a-f]{40}$ ]] || fail "QASPA_SOURCE_SHA in .env is not a full commit hash"
head=$(git -C "$root" rev-parse HEAD)
[ "$sha" = "$head" ] || fail "QASPA_SOURCE_SHA=$sha but the checkout is $head"
[ -z "$(git -C "$root" status --porcelain --untracked-files=no)" ] || fail "tracked files differ from $head"
ok "checkout $sha"

# 4. Static configuration (before anything is run)
toml="$here/kaspad.toml"
has_key() { grep -Eq "^[[:space:]]*$1[[:space:]]*=" "$toml"; }
grep -q '203\.0\.113\.' "$toml" && fail "kaspad.toml still has example addresses (203.0.113.x)"
has_key externalip && fail "kaspad.toml sets externalip, which kaspad ignores in a config file: use EXTERNAL_IP in .env"
has_key yes && fail "kaspad.toml sets yes: it would approve deleting archived data"
grep -Eq '^[[:space:]]*unsaferpc[[:space:]]*=[[:space:]]*true' "$toml" && fail "kaspad.toml sets unsaferpc: never on a node with public or shared RPC"
# RPC must listen on the container's interfaces at the ports Compose expects: the miner and nginx reach the node over
# the Compose network, which a container-loopback listener refuses. Exposure is decided by Compose port publishing.
rpc_value() { sed -nE "s/^[[:space:]]*$1[[:space:]]*=[[:space:]]*\"([^\"]*)\".*/\1/p" "$toml"; }
for pair in rpclisten:16210 rpclisten-borsh:17210; do
    key=${pair%%:*} port=${pair#*:}
    value=$(rpc_value "$key")
    [ "$value" = "0.0.0.0:$port" ] || fail "kaspad.toml $key is '${value:-unset}', expected \"0.0.0.0:$port\""
done
json=$(rpc_value rpclisten-json)
[ -z "$json" ] || [ "$json" = "0.0.0.0:18210" ] || fail "kaspad.toml rpclisten-json is '$json', expected \"0.0.0.0:18210\" or unset"
external=$(env_value EXTERNAL_IP)
[[ "$external" =~ ^[0-9]{1,3}(\.[0-9]{1,3}){3}:16411$ ]] || fail "EXTERNAL_IP in .env is '${external:-unset}', expected <public IPv4>:16411"
[[ "$external" == 203.0.113.* ]] && fail "EXTERNAL_IP is still the example address"
data_dir=$(env_value QASPA_DATA_DIR)
[ -n "$data_dir" ] && [ -d "$data_dir" ] || fail "QASPA_DATA_DIR '${data_dir:-unset}' does not exist (create it and chown 65532:65532)"
if owner=$(stat -c %u:%g "$data_dir" 2>/dev/null); then
    [ "$owner" = 65532:65532 ] || fail "QASPA_DATA_DIR is owned by $owner, expected 65532:65532 (the node's user)"
else
    echo "note: cannot read numeric owner of $data_dir on this system; it must be 65532:65532 on the server"
fi
ok "configuration files"

# 2. Image provenance
images=("qaspa/kaspad:$sha")
$mining && images+=("qaspa/miner-agent:$sha")
for image in "${images[@]}"; do
    docker image inspect "$image" >/dev/null 2>&1 || fail "image $image not built (docker compose build)"
    label=$(docker image inspect -f '{{index .Config.Labels "org.opencontainers.image.revision"}}' "$image")
    [ "$label" = "$sha" ] || fail "image $image is labelled revision '${label:-none}', expected $sha"
done
scratch=$(mktemp -d)
cid=""
cleanup() { [ -n "$cid" ] && docker rm -f "$cid" >/dev/null 2>&1; rm -rf "$scratch"; }
trap cleanup EXIT
cid=$(docker create "qaspa/kaspad:$sha")
docker cp "$cid:/app/kaspad" "$scratch/kaspad" >/dev/null
docker rm -f "$cid" >/dev/null; cid=""
grep -qa "$sha" "$scratch/kaspad" || fail "kaspad in qaspa/kaspad:$sha does not embed commit $sha"
ok "images built from $sha"

# 3. Effective node profile, through Compose
compose run --rm --no-deps -T node /app/kaspad --configfile=/etc/qaspa/kaspad.toml --print-pq-profile \
    >"$scratch/profile.json" 2>"$scratch/profile.err" \
    || fail "kaspad refused the configuration: $(tail -3 "$scratch/profile.err" | tr '\n' ' ')"
admission=$(sed -nE 's/^pub const PQ_PAYMENT_CONTRACT_VERSION: u16 = ([0-9]+);.*/\1/p' "$root/consensus/core/src/constants.rs")
python3 -I - "$root/testing/fixtures/pq_address_profiles_v1.json" "$scratch/profile.json" "$admission" <<'PY'
import json, sys
fixture = [p for p in json.load(open(sys.argv[1]))['profiles'] if p['profile'] == 'pq-testnet-2']
assert len(fixture) == 1, 'fixture has no single pq-testnet-2 entry'
fixture = fixture[0]
try:
    actual = json.load(open(sys.argv[2]))
except ValueError:
    sys.exit('PREFLIGHT FAIL: kaspad --print-pq-profile did not print JSON')
identity = actual['identity']
checks = {
    'profile': (identity['profile_name'], fixture['profile']),
    'network': (identity['network_id'], fixture['network_id']),
    'genesis': (identity['genesis']['hash'], fixture['genesis_hash']),
    'chain id': (identity['chain_id'], fixture['chain_id']),
    'address prefix': (identity['address_hrp'], fixture['hrp']),
    'premine outputs': (identity['genesis']['spendable_outputs'], 0),
    'proof of work': (actual['timing_and_consensus']['skip_proof_of_work'], False),
    'test build features': (any(actual['build_features'].values()), False),
}
source_admission = sys.argv[3]
if source_admission:
    checks['admission contract'] = (str(identity.get('admission_contract_version')), source_admission)
bad = [f'{k}: effective {a!r}, expected {e!r}' for k, (a, e) in checks.items() if a != e]
if bad:
    sys.exit('PREFLIGHT FAIL: ' + '; '.join(bad))
admission = f"admission contract {source_admission}" if source_admission else "no admission contract version in this source"
print(f"ok: effective profile {fixture['profile']}, genesis {fixture['genesis_hash']}, chain {fixture['chain_id']}, {admission}")
PY

# 5. Payout address, through Compose
if $mining; then
    compose run --rm --no-deps -T -e RUST_LOG=warn miner /app/miner-agent --check-payout \
        >"$scratch/payout.json" 2>"$scratch/payout.err" \
        || fail "PAYOUT_ADDRESS rejected: $(tail -3 "$scratch/payout.err" | tr '\n' ' ')"
    python3 -I - "$scratch/payout.json" <<'PY'
import json, sys
lines = [l for l in open(sys.argv[1]).read().splitlines() if l.startswith('{')]
report = json.loads(lines[-1]) if lines else {}
if report.get('profile') != 'pq-testnet-2' or report.get('version') != 'PubKeyMLDSAHash':
    sys.exit(f"PREFLIGHT FAIL: PAYOUT_ADDRESS is {report.get('profile')!r}/{report.get('version')!r}, expected a pq-testnet-2 PubKeyMLDSAHash address")
print(f"ok: payout {report['address'][:16]}... pq-testnet-2 PubKeyMLDSAHash")
PY
fi

suffix=""; if $mining; then suffix=" + miner"; fi
echo "PREFLIGHT PASS: qaspa/kaspad:$sha$suffix"

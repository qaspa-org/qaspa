#!/usr/bin/env bash
# Checks one host before `docker compose up`. It starts no node, opens no database and mines nothing.
#
#   ./preflight.sh            node-only host (archive, edge)
#   ./preflight.sh --mining   mining host: also the miner image and PAYOUT_ADDRESS
#
# 1. The values Compose resolves (`docker compose config`: image tags, build revision, data directory, external
#    address, config mount) agree with each other and with the checkout, which has no changes to tracked files. A
#    variable exported in the shell that would override .env with another value is refused.
# 2. The images were built from that commit: their revision label, and the commit hash compiled into kaspad.
# 3. The node's effective profile: `docker compose run node` with the mounted kaspad.toml and the Compose environment,
#    i.e. exactly what `docker compose up` would start, printed by `kaspad --print-pq-profile` and compared with the
#    pq-testnet-2 entry of this checkout's shared fixture. Unsafe RPC must be disabled. The image must report
#    ML-DSA-87 payments (admission contract version 3) and the QuHash state commitment.
# 4. kaspad.toml values that Compose depends on (RPC listeners, no externalip, yes or enabled reset-db);
#    EXTERNAL_IP in .env.
# 5. With --mining: `docker compose run miner miner-agent --check-payout` decodes PAYOUT_ADDRESS with the standard
#    decoder and requires a pq-testnet-2 PQ reward address. It cannot tell an address of the first chain (ML-DSA-44)
#    from a new one, so it asks the operator to confirm.
# Exit 0 only if every check passes.
set -euo pipefail
mining=false
case "${1:-}" in --mining) mining=true ;; "") ;; *) echo "usage: $0 [--mining]" >&2; exit 2 ;; esac
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../.." && pwd)
fail() { echo "PREFLIGHT FAIL: $*" >&2; exit 1; }
ok() { echo "ok: $*"; }
compose() { docker compose --project-directory "$here" -f "$here/docker-compose.yml" "$@"; }

scratch=$(mktemp -d)
cid=""
cleanup() { [ -n "$cid" ] && docker rm -f "$cid" >/dev/null 2>&1; rm -rf "$scratch"; }
trap cleanup EXIT

# 1. Effective Compose values and checkout
[ -f "$here/.env" ] || fail "no .env (copy .env.example)"
[ -f "$here/kaspad.toml" ] || fail "no kaspad.toml (copy kaspad.toml.example)"
# A variable exported in the shell overrides .env for Compose. Refuse a different value: `docker compose up` from
# another shell would start something other than what was checked here.
for var in QASPA_SOURCE_SHA QASPA_DATA_DIR EXTERNAL_IP PAYOUT_ADDRESS MINER_THREADS MINER_EXTRA_DATA MINER_LOG \
           EDGE_HTTP_BIND EDGE_HTTP_PORT; do
    if shell_value=$(printenv "$var"); then
        file_value=$(sed -n "s/^$var=//p" "$here/.env" | tail -1)
        [ "$shell_value" = "$file_value" ] \
            || fail "$var is exported in the shell ('$shell_value') and overrides .env ('$file_value'): unset it or put it in .env"
    fi
done
# Every value below is what Compose itself resolves, not a re-reading of .env.
profiles=()
if $mining; then profiles=(--profile mining); fi
compose ${profiles[@]+"${profiles[@]}"} config --format json >"$scratch/compose.json" 2>"$scratch/compose.err" \
    || fail "docker compose config: $(tail -2 "$scratch/compose.err" | tr '\n' ' ')"
python3 -I - "$scratch/compose.json" "$mining" >"$scratch/effective" <<'PY2'
import json, sys
services = json.load(open(sys.argv[1]))["services"]
node = services["node"]
mounts = {v["target"]: v.get("source", "") for v in node.get("volumes", [])}
values = {
    "sha": node.get("build", {}).get("args", {}).get("QASPA_SOURCE_SHA", ""),
    "node_image": node.get("image", ""),
    "data_dir": mounts.get("/app/data", ""),
    "toml_source": mounts.get("/etc/qaspa/kaspad.toml", ""),
    "external": node.get("environment", {}).get("KASPAD_EXTERNALIP", ""),
}
if sys.argv[2] == "true":
    miner = services["miner"]
    values["miner_sha"] = miner.get("build", {}).get("args", {}).get("QASPA_SOURCE_SHA", "")
    values["miner_image"] = miner.get("image", "")
for key, value in values.items():
    assert "\n" not in str(value)
    print(f"{key}={value}")
PY2
effective() { sed -n "s/^$1=//p" "$scratch/effective"; }
sha=$(effective sha)
[[ "$sha" =~ ^[0-9a-f]{40}$ ]] || fail "QASPA_SOURCE_SHA resolved by Compose is not a full commit hash"
head=$(git -C "$root" rev-parse HEAD)
[ "$sha" = "$head" ] || fail "Compose builds QASPA_SOURCE_SHA=$sha but the checkout is $head"
[ "$(effective node_image)" = "qaspa/kaspad:$sha" ] || fail "Compose node image is '$(effective node_image)', expected qaspa/kaspad:$sha"
if $mining; then
    [ "$(effective miner_sha)" = "$sha" ] || fail "Compose builds the miner from '$(effective miner_sha)', expected $sha"
    [ "$(effective miner_image)" = "qaspa/miner-agent:$sha" ] || fail "Compose miner image is '$(effective miner_image)', expected qaspa/miner-agent:$sha"
fi
realpath_of() { python3 -I -c 'import os, sys; print(os.path.realpath(sys.argv[1]))' "$1"; }
[ "$(realpath_of "$(effective toml_source)")" = "$(realpath_of "$here/kaspad.toml")" ] \
    || fail "Compose mounts '$(effective toml_source)' as the node config, expected $here/kaspad.toml"
[ -z "$(git -C "$root" status --porcelain --untracked-files=no)" ] || fail "tracked files differ from $head"
ok "checkout and Compose configuration at $sha"

# 4. Static configuration (before anything is run)
toml="$here/kaspad.toml"
has_key() { grep -Eq "^[[:space:]]*$1[[:space:]]*=" "$toml"; }
grep -q '203\.0\.113\.' "$toml" && fail "kaspad.toml still has example addresses (203.0.113.x)"
has_key externalip && fail "kaspad.toml sets externalip: here it comes only from EXTERNAL_IP in .env (KASPAD_EXTERNALIP), so two sources cannot disagree"
python3 -I - "$toml" <<'PY'
import sys

try:
    import tomllib
except ImportError:
    sys.exit("PREFLIGHT FAIL: Python 3.11 or newer is required to parse kaspad.toml")

try:
    with open(sys.argv[1], "rb") as source:
        config = tomllib.load(source)
except (OSError, ValueError):
    sys.exit("PREFLIGHT FAIL: cannot read or parse kaspad.toml")
if "yes" in config:
    sys.exit("PREFLIGHT FAIL: kaspad.toml sets yes: automatic approval is not allowed on this deployment")
if config.get("reset-db") is True:
    sys.exit("PREFLIGHT FAIL: kaspad.toml enables reset-db: remove it before starting this deployment")
PY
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
external=$(effective external)
[[ "$external" =~ ^[0-9]{1,3}(\.[0-9]{1,3}){3}:16411$ ]] || fail "EXTERNAL_IP resolved by Compose is '${external:-unset}', expected <public IPv4>:16411"
[[ "$external" == 203.0.113.* ]] && fail "EXTERNAL_IP is still the example address"
data_dir=$(effective data_dir)
[ -n "$data_dir" ] && [ -d "$data_dir" ] || fail "data directory '${data_dir:-unset}' (QASPA_DATA_DIR) does not exist (create it and chown 65532:65532)"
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
cid=$(docker create "qaspa/kaspad:$sha")
docker cp "$cid:/app/kaspad" "$scratch/kaspad" >/dev/null
docker rm -f "$cid" >/dev/null; cid=""
grep -qa "$sha" "$scratch/kaspad" || fail "kaspad in qaspa/kaspad:$sha does not embed commit $sha"
ok "images built from $sha"

# 3. Effective node profile, through Compose
compose run --rm --no-deps -T node /app/kaspad --configfile=/etc/qaspa/kaspad.toml --print-pq-profile \
    >"$scratch/profile.json" 2>"$scratch/profile.err" \
    || fail "kaspad refused the configuration: $(tail -3 "$scratch/profile.err" | tr '\n' ' ')"
python3 -I - "$root/testing/fixtures/pq_address_profiles_v1.json" "$scratch/profile.json" <<'PY'
import json, sys
fixture = [p for p in json.load(open(sys.argv[1]))['profiles'] if p['profile'] == 'pq-testnet-2']
assert len(fixture) == 1, 'fixture has no single pq-testnet-2 entry'
fixture = fixture[0]
try:
    actual = json.load(open(sys.argv[2]))
except ValueError:
    sys.exit('PREFLIGHT FAIL: kaspad --print-pq-profile did not print JSON')
unsafe_rpc = actual.get('unsafe_rpc')
if unsafe_rpc is not False:
    sys.exit(f'PREFLIGHT FAIL: unsafe RPC (unsaferpc): effective {unsafe_rpc!r}, expected False')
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
    'admission contract': (identity.get('admission_contract_version'), 3),
    'payment suite': (actual['authorization']['suite'], 2),  # ML-DSA-87
    'state commitment': (actual['state_commitment']['scheme'], 'quhash-v1'),
}
bad = [f'{k}: effective {a!r}, expected {e!r}' for k, (a, e) in checks.items() if a != e]
if bad:
    sys.exit('PREFLIGHT FAIL: ' + '; '.join(bad))
print(f"ok: effective profile {fixture['profile']}, genesis {fixture['genesis_hash']}, chain {fixture['chain_id']}, "
      "admission contract 3, ML-DSA-87, QuHash")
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
print("CONFIRM: this address comes from a wallet created for this genesis. An address does not show its signature "
      "scheme: one from the first chain (release 0.1.0) passes this check, but its rewards can never be spent.")
PY
fi

suffix=""; if $mining; then suffix=" + miner"; fi
echo "PREFLIGHT PASS: qaspa/kaspad:$sha$suffix"

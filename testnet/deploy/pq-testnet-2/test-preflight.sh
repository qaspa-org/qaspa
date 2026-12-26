#!/usr/bin/env bash
# Negative tests for preflight.sh. Run on a host whose .env and kaspad.toml already pass `./preflight.sh --mining`
# with the images built. Each case changes one thing, runs preflight and requires its specific failure; .env,
# kaspad.toml and the image tags are restored afterwards, also on error.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
cd "$here"
fail() { echo "TEST FAIL: $*" >&2; exit 1; }
[ -f .env ] && [ -f kaspad.toml ] || fail "needs a working .env and kaspad.toml"
sha=$(sed -n 's/^QASPA_SOURCE_SHA=//p' .env | tail -1)
node_image="qaspa/kaspad:$sha"
miner_image="qaspa/miner-agent:$sha"

saved=$(mktemp -d)
cp .env kaspad.toml "$saved/"
# Keep the real node image under a second tag while the cases replace "$node_image": an untagged image may be
# removed at once (containerd image store), so restoring by image id is not enough.
keep="qaspa/kaspad:preflight-test-original"
docker tag "$node_image" "$keep"
restore_files() { cp "$saved/.env" "$saved/kaspad.toml" "$here/"; }
restore_all() {
    restore_files
    docker tag "$keep" "$node_image" && docker rmi "$keep" >/dev/null
    rm -rf "$saved"
}
trap restore_all EXIT

passed=0
expect_fail() { # name, expected message fragment, [VAR=value ... exported to preflight]
    local name=$1 expected=$2 out
    shift 2
    if out=$(env "$@" ./preflight.sh --mining 2>&1); then fail "$name: preflight passed"; fi
    grep -qF -- "$expected" <<<"$out" || fail "$name: expected '$expected', got: $(grep 'PREFLIGHT FAIL' <<<"$out" || tail -2 <<<"$out")"
    echo "ok: $name"
    passed=$((passed + 1))
    restore_files
}
set_toml() { python3 -I - "$here/kaspad.toml" "$@" <<'PY'
import re, sys
path, pattern, replacement = sys.argv[1:4]
text = open(path).read()
new, count = re.subn(pattern, replacement, text, flags=re.M)
assert count, f"no match for {pattern}"
open(path, "w").write(new)
PY
}
set_env() { python3 -I - "$here/.env" "$1" "$2" <<'PY'
import sys
path, key, value = sys.argv[1:]
lines = [l for l in open(path).read().splitlines() if not l.startswith(key + "=")]
open(path, "w").write("\n".join(lines + [f"{key}={value}"]) + "\n")
PY
}
fixture_address() { python3 -I - "$here/../../../testing/fixtures/pq_address_profiles_v1.json" "$1" <<'PY'
import json, sys
print([p for p in json.load(open(sys.argv[1]))['profiles'] if p['profile'] == sys.argv[2]][0]['addresses'][1]['address'])
PY
}

./preflight.sh --mining >/dev/null || fail "baseline: preflight does not pass with the current .env and kaspad.toml"
echo "ok: baseline passes"
QASPA_SOURCE_SHA="$sha" ./preflight.sh --mining >/dev/null || fail "baseline: an exported value equal to .env is refused"
echo "ok: an exported value equal to .env is accepted"

# Compose takes exported shell variables over .env: preflight must judge what Compose would use.
other_sha=$(printf '%040d' 0)
expect_fail "shell overrides QASPA_SOURCE_SHA" "QASPA_SOURCE_SHA is exported in the shell" QASPA_SOURCE_SHA="$other_sha"
expect_fail "shell overrides QASPA_DATA_DIR" "QASPA_DATA_DIR is exported in the shell" QASPA_DATA_DIR=/nonexistent/qaspa
expect_fail "shell overrides EXTERNAL_IP" "EXTERNAL_IP is exported in the shell" EXTERNAL_IP=198.51.100.99:16411
expect_fail "shell overrides PAYOUT_ADDRESS" "PAYOUT_ADDRESS is exported in the shell" PAYOUT_ADDRESS="$(fixture_address pq-devnet-1)"
# The same override written into .env reaches the Compose-resolved checks.
set_env QASPA_SOURCE_SHA "$other_sha";                         expect_fail "Compose builds another revision" "but the checkout is"

# The effective network comes from the mounted kaspad.toml, not from a flag preflight adds.
set_toml '^pq-testnet = true$' 'pq-devnet = true';            expect_fail "toml selects pq-devnet" "kaspad refused the configuration"
set_toml '^pq-testnet = true$' '';                             expect_fail "toml selects no network" "requires a known explicit PQ profile"
set_toml '^pq-testnet = true$' 'testnet = true\nnetsuffix = 10'; expect_fail "toml selects legacy testnet-10" "kaspad refused the configuration"
set_toml '^archival = true' 'archval = true';                  expect_fail "unknown key in toml" "unknown field"

# The preflight must reject the parsed setting regardless of TOML key spelling.
for key in 'unsaferpc' '"unsaferpc"' "'unsaferpc'" '"unsaferp\\u0063"'; do
    set_toml '^nodnsseed = true$' "nodnsseed = true\n$key = true"
    expect_fail "$key enabled" "unsafe RPC (unsaferpc): effective True, expected False"
done
set_toml '^nodnsseed = true$' 'nodnsseed = true\nyes = true';       expect_fail "yes" "sets yes"
printf '\n%s\n' '"ye\u0073" = true' >>kaspad.toml;                 expect_fail "escaped yes key" "sets yes"
printf "\n'yes' = false\n" >>kaspad.toml;                          expect_fail "quoted yes key is disallowed even when false" "sets yes"
printf "\n'reset-db' = true\n" >>kaspad.toml;                     expect_fail "enabled database reset" "enables reset-db"
set_toml '^nodnsseed = true$' 'nodnsseed = true\nexternalip = "198.51.100.9:16411"'; expect_fail "externalip in toml" "comes only from EXTERNAL_IP"
set_toml '^rpclisten-borsh = .*$' 'rpclisten-borsh = "127.0.0.1:17210"'; expect_fail "wRPC on container loopback" "rpclisten-borsh is '127.0.0.1:17210'"
set_env EXTERNAL_IP 203.0.113.10:16411;                        expect_fail "example EXTERNAL_IP" "still the example address"

bad_checksum=$(fixture_address pq-testnet-2); bad_checksum="${bad_checksum%?}$( [ "${bad_checksum: -1}" = q ] && echo p || echo q )"
set_env PAYOUT_ADDRESS "$bad_checksum";                        expect_fail "payout checksum" "PAYOUT_ADDRESS rejected"
set_env PAYOUT_ADDRESS qaspa-test2abc;                         expect_fail "payout prefix only" "PAYOUT_ADDRESS rejected"
set_env PAYOUT_ADDRESS "$(fixture_address pq-devnet-1)";       expect_fail "payout of another profile" "expected a pq-testnet-2"

# Provenance: a wrong label, and a correctly labelled image whose kaspad is not the binary built from the commit.
fakes=()
fake() { local id; id=$(docker build -q -t "$node_image" - <<<"$1"); fakes+=("$id"); }
fake "$(printf 'FROM %s\nLABEL org.opencontainers.image.revision=%s\n' "$node_image" 0000000000000000000000000000000000000000)"
expect_fail "image labelled with another revision" "is labelled revision"
docker tag "$keep" "$node_image"
fake "$(printf 'FROM %s AS other\nFROM %s\nCOPY --from=other /etc/os-release /app/kaspad\n' "$node_image" "$node_image")"
expect_fail "kaspad not built from the commit" "does not embed commit"
docker tag "$keep" "$node_image"
docker rmi "${fakes[@]}" >/dev/null 2>&1 || true

echo "TEST PASS: $passed negative cases"

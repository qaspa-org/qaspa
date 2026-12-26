#!/usr/bin/env bash
# Produce a separate retained Testnet3 node from a covered public H2 projection.
# Takes the exact release profile_binding test binary and release binary directory.
set -euo pipefail
unset PYTHONOPTIMIZE
: "${QASPA_H2_PUBLIC:?absolute path to sanitized H2 projection}"
binary=${1:?profile_binding test binary}
built=${2:?release directory}
out=${3:?new absolute evidence directory}
[[ "$binary" = /* && "$built" = /* && "$out" = /* && "$QASPA_H2_PUBLIC" = /* ]]
root=$(cd "$(dirname "$0")/../.." && pwd)
cd "$root"
QASPA_H2_SOURCE=$(git rev-parse HEAD)
export QASPA_H2_SOURCE
export QASPA_H3_ARTIFACT_DIR="$out/h3"
mkdir -m 700 "$out"
mkdir "$out"/{built-cli,executables,corpus,h3}
# Reject unexpected fields before copying or printing any input from the private producer.
PYTHONPATH=testing/fixtures python3 -B - "$QASPA_H2_PUBLIC" "$QASPA_H2_SOURCE" "$out" <<'PY'
import json, sys
from pathlib import Path
from pq_mining_h3_handoff import qualification_h2
data = json.loads(Path(sys.argv[1]).read_bytes())
qualification_h2(data, sys.argv[2])
(Path(sys.argv[3]) / "corpus/pq_mining_h2_payout.json").write_text(json.dumps(data, sort_keys=True) + "\n")
PY
export QASPA_H2_PUBLIC="$out/corpus/pq_mining_h2_payout.json"
printf '%s\n' "$QASPA_H2_SOURCE" > "$out/source.txt"
git rev-parse 'HEAD^{tree}' > "$out/source-tree.txt"
sha256sum Cargo.lock testing/fixtures/{pq_mining_h3_handoff.py,pq_payment_v1.py,pq_testnet3.json,pq_testnet3_reference.py,pq_mining_h3_testnet3.sh} \
    bridge/tests/profile_binding.rs wallet/e2e/{h2_payout.sh,h2_projection.py,cli_session.py,lib.sh,h3_transfer.py,h4_from_artifact.sh,h4.sh,h4_supplement.sh,h4_payment.py} > "$out/source-inputs.sha256"
cp testing/fixtures/{pq_mining_h3_handoff.py,pq_payment_v1.py,pq_testnet3.json} "$out/h3/"
cp testing/fixtures/pq_testnet3.json "$out/genesis.json"
install -m 755 "$binary" "$out/executables/profile_binding"
for name in kaspad miner-agent; do
    install -m 755 "$built/$name" "$out/built-cli/$name"
    "$out/built-cli/$name" --version > "$out/$name-version.txt"
done
"$out/built-cli/kaspad" --pq-testnet-3 --print-pq-profile > "$out/compiled-profile.json"
python3 -B testing/fixtures/pq_testnet3_reference.py --report "$out/compiled-profile.json"
payout=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["payout_address"])' "$QASPA_H2_PUBLIC")
"$out/built-cli/miner-agent" --check-payout --payout-address "$payout" > "$out/payout.json"
python3 - "$out" "$payout" <<'PY'
import json, sys
from pathlib import Path
root = Path(sys.argv[1])
genesis = json.loads((root / "genesis.json").read_bytes())
assert json.loads((root / "payout.json").read_bytes()) == {
    "address": sys.argv[2], "profile": genesis["profile"], "prefix": genesis["hrp"], "version": "PubKeyMLDSAHash"}
PY
cd bridge
"$out/executables/profile_binding" pq_testnet3_profile_bridge_reopen_and_replacement \
    --ignored --exact --nocapture --test-threads=1 2>&1 | tee "$out/profile-binding.log"
grep -F 'test result: ok. 1 passed; 0 failed; 0 ignored;' "$out/profile-binding.log"
grep -F 'H3_SNAPSHOT_REOPEN PASS:' "$out/profile-binding.log"
cd "$out/h3"
find node-data -type f -print0 | sort -z | xargs -0 -r sha256sum > node-data.sha256
sha256sum h3-receipt.json > receipt.sha256
cd "$out"
python3 -B h3/pq_mining_h3_handoff.py h3/h3-receipt.json --check
find built-cli corpus executables h3 -type f -print0 | sort -z | xargs -0 sha256sum > artifact-inputs.sha256
sha256sum *.txt *.json *.log source-inputs.sha256 >> artifact-inputs.sha256
sha256sum -c artifact-inputs.sha256 >/dev/null

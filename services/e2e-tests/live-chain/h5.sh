#!/usr/bin/env bash
# Testnet3 only, on the Linux operator host which ran h4_from_artifact.sh --run with RUN_H4_SUPPLEMENT=1.
# Set LIVE_H4_ARTIFACT to that H4_OUTPUT_DIR and EVIDENCE_DIR to a new absolute private directory.
# As for run.sh, set PYTHON, DATABASE_URL (disposable *_test) and INDEXER_BIN from this revision.
# Use gh read access to the successful Mining run, or H3_TRANSFER_DIR with the two independently supplied
# H3_METADATA_SHA256 and H3_ARCHIVE_SHA256 pins from wallet/e2e/h3_transfer.py acquire. Nothing is uploaded.
set -euo pipefail
umask 077
unset PYTHONOPTIMIZE LIVE_SCENARIO PQ_PAY_BIN RUN_LANDING_DAG LIVE_SHOTS_DIR LIVE_OUTAGE_SHOTS_DIR
: "${LIVE_H4_ARTIFACT:?}" "${EVIDENCE_DIR:?}" "${INDEXER_BIN:?}" "${PYTHON:?}" "${DATABASE_URL:?}"
[[ "$EVIDENCE_DIR" = /* && "${LIVE_PROFILE-pq-testnet-3}" = pq-testnet-3 ]]
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../../.." && pwd)
cd "$repo"
export LIVE_PROFILE=pq-testnet-3 RUN_BROWSER=1
SOURCE_SHA=$(git rev-parse HEAD)
export SOURCE_SHA
[[ -z "$(git status --porcelain)" ]] || { echo "H5 requires a clean checkout" >&2; exit 1; }
mkdir -m 700 "$EVIDENCE_DIR"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
run=$(python3 -I -B - "$LIVE_H4_ARTIFACT/h4-receipt.json" "$SOURCE_SHA" <<'PY'
import json, sys
receipt = json.load(open(sys.argv[1]))
source = receipt["h3_receipt"]["source"]
run = source["mining_run_id"]
if (receipt["label"] != "H4" or receipt["wallet_commit"] != sys.argv[2] or source["mining_commit"] != sys.argv[2]
        or type(run) is not int or run < 1):
    raise SystemExit("expected a genuine H4 of this checkout")
print(run)
PY
)
# Rebind the original H3 receipt and node to the producer, even if the local H4 snapshot was resealed.
if [[ -v H3_TRANSFER_DIR || -v H3_METADATA_SHA256 || -v H3_ARCHIVE_SHA256 ]]; then
    : "${H3_TRANSFER_DIR:?}" "${H3_METADATA_SHA256:?}" "${H3_ARCHIVE_SHA256:?}"
    unset GH_TOKEN GITHUB_TOKEN
    # Re-extract into a fresh directory. Check the original authenticated metadata, archive and H4 binding
    # again on the consuming host. Neither a bare local replay nor a checksum next to a zip proves its origin.
    python3 -I -B wallet/e2e/h3_transfer.py verify "$run" "$SOURCE_SHA" "$H3_TRANSFER_DIR" "$tmp/mining" \
        --h4-receipt "$LIVE_H4_ARTIFACT/h4-receipt.json" > "$EVIDENCE_DIR/h3-transfer.json"
else
    producer=qaspa-org/qaspa
    actual=$(gh run view "$run" -R "$producer" --json name,status,conclusion,headSha \
            -q '"\(.name)|\(.status)|\(.conclusion)|\(.headSha)"')
    [[ "$actual" = "Mining Network Baseline|completed|success|$SOURCE_SHA" ]]
    gh run download "$run" -R "$producer" -n "mining-network-testnet3-$SOURCE_SHA" -D "$tmp/mining"
fi
unset GH_TOKEN GITHUB_TOKEN
(
    cd "$tmp/mining"
    sha256sum --strict --quiet -c artifact-inputs.sha256
    (cd h3 && sha256sum --strict --quiet -c receipt.sha256 && sha256sum --strict --quiet -c node-data.sha256)
    [[ "$(cat source.txt)" = "$SOURCE_SHA" && "$(cat source-tree.txt)" = "$(git -C "$repo" rev-parse 'HEAD^{tree}')" ]]
)
sha256sum --strict --quiet -c "$tmp/mining/source-inputs.sha256"
python3 -B testing/fixtures/pq_mining_h3_handoff.py "$tmp/mining/h3/h3-receipt.json" --check
cmp "$LIVE_H4_ARTIFACT/h3-receipt.original.json" "$tmp/mining/h3/h3-receipt.json"
export KASPAD_BIN="$tmp/mining/built-cli/kaspad" MINER_BIN="$tmp/mining/built-cli/miner-agent"
chmod +x "$KASPAD_BIN" "$MINER_BIN"
verify() { python3 -B "$here/verify_qualification.py" h4 "$LIVE_H4_ARTIFACT"; }
verify > "$EVIDENCE_DIR/producer.json"
export LIVE_SHOTS_DIR="$EVIDENCE_DIR/browser" LIVE_H5_BROWSER_RESULTS="$EVIDENCE_DIR/browser"
mkdir -m 700 "$LIVE_SHOTS_DIR"
# Preserve the private diagnostics on this host. Never publish a node snapshot, wallet or raw transcript.
log="$EVIDENCE_DIR/h5.log"
"$here/run.sh" > "$log" 2>&1 || { echo "H5 failed, see private h5.log" >&2; exit 1; }
grep -Fx 'PQ_API_PROFILE_GENESIS_REFUSAL=PASS' "$log"
grep -Fx 'Browser qualification: 10 passed, 0 skipped, 0 failed, 0 flaky' "$log"
grep -Fx '== H5 money checkpoint and restart PASS (browser run only if RUN_BROWSER=1)' "$log"
grep -Fx '== PASS' "$log"
grep -Eo 'H5 money checkpoint: sink=[a-f0-9]{64}, H3 reward=[a-f0-9]{64}:0, H4 spend=[a-f0-9]{64}' "$log" \
    > "$EVIDENCE_DIR/checkpoints.txt"
[[ "$(wc -l < "$EVIDENCE_DIR/checkpoints.txt")" -eq 2 ]]
[[ "$(sort -u "$EVIDENCE_DIR/checkpoints.txt" | wc -l)" -eq 1 ]]
verify > "$tmp/final.json"
cmp "$EVIDENCE_DIR/producer.json" "$tmp/final.json"
printf 'H5_JOIN=PASS (private Testnet3 rehearsal, source %s, Mining run %s)\n' "$SOURCE_SHA" "$run" \
    | tee "$EVIDENCE_DIR/h5-status.txt"
(cd "$EVIDENCE_DIR" && {
    sha256sum producer.json checkpoints.txt h5-status.txt h5.log
    if [[ -f h3-transfer.json ]]; then sha256sum h3-transfer.json; fi
    find browser -type f -print0 | LC_ALL=C sort -z | xargs -0 -r sha256sum
} > MANIFEST.sha256)

#!/usr/bin/env bash
# Local-only build. Never send the operator's .git, environment or data to Docker.
set -euo pipefail
cd "$(dirname "$0")"
root=$(git rev-parse --show-toplevel)
sha=$(git rev-parse HEAD)
tree=$(git rev-parse 'HEAD^{tree}')
[[ $# == 1 && $1 == "$sha" ]] || { echo "usage: $0 <full checkout commit>" >&2; exit 2; }
git diff --quiet HEAD -- "$root" || { echo 'tracked files changed' >&2; exit 1; }
[[ ! -e build ]] || { echo 'preserve the existing build directory before rebuilding' >&2; exit 1; }
context=$(mktemp -d)
trap 'rm -rf "$context"' EXIT
git init --quiet "$context"
git -C "$context" fetch --quiet --no-tags --depth=1 "$root" "$sha"
# Remove the local source path from the disposable build context.
rm -f "$context/.git/FETCH_HEAD"
build_target() {
    docker build --progress=plain --platform linux/amd64 -f Dockerfile \
        --build-arg "QASPA_SOURCE_SHA=$sha" --build-arg "QASPA_SOURCE_TREE=$tree" "$@" "$context"
}
build_target --target node -t "qaspa/pq-testnet-3-kaspad:$sha"
build_target --target miner -t "qaspa/pq-testnet-3-miner-agent:$sha"
build_target --target programs --output type=local,dest=build
(cd build && sha256sum -c SHA256SUMS)

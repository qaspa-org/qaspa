#!/usr/bin/env bash
# The expected manifest digest must come from the trusted producing run.
set -euo pipefail
[[ $# == 2 && $2 =~ ^[a-f0-9]{64}$ ]] || { echo "usage: $0 <unpacked artifact directory> <trusted SHA256SUMS digest>" >&2; exit 2; }
package=$(realpath "$1")
cd "$(dirname "$0")"
[[ ! -e build && ! -L build ]] || { echo 'installation needs a fresh checkout' >&2; exit 1; }
git diff --quiet HEAD -- "$(git rev-parse --show-toplevel)" || { echo 'tracked source changed' >&2; exit 1; }
(
    cd "$package"
    printf '%s  SHA256SUMS\n' "$2" | sha256sum -c -
    sha256sum --strict -c SHA256SUMS
)
cmp JOIN.md "$package/JOIN.md"
expected="pq-testnet-3 $(git rev-parse HEAD) $(git rev-parse 'HEAD^{tree}')"
[[ $(head -1 "$package/source.txt") == "$expected" ]] || { echo 'package source mismatch' >&2; exit 1; }
scratch=$(mktemp -d .install.XXXXXXXX)
trap 'rm -rf "$scratch"' EXIT
tar --no-same-owner -xzf "$package/qaspa-pq-testnet-3-programs-linux-x86_64.tar.gz" -C "$scratch"
cmp "$scratch/source.txt" "$package/source.txt"
(cd "$scratch" && sha256sum --strict -c SHA256SUMS)
docker load -i "$package/qaspa-pq-testnet-3-images-amd64.tar.gz"
mv -T "$scratch" build
echo "Installed $expected. Configure the private directory and run preflight.sh before use."

#!/usr/bin/env bash
# Exit 0 only if the remote tag exists and points to this commit right now.
#
#   ./check-tag.sh <repository URL> <tag> <full commit hash>
set -euo pipefail
[ $# -eq 3 ] && [[ "$3" =~ ^[0-9a-f]{40}$ ]] || { echo "usage: $0 <repository URL> <tag> <full commit hash>" >&2; exit 2; }
[[ "$2" =~ ^pq-testnet-2-[0-9A-Za-z.-]+$ ]] || { echo "the tag must look like pq-testnet-2-<version>, got '$2'" >&2; exit 1; }
# A signed tag is an object of its own; the ^{} line is the commit it points to, and it sorts last.
tagged=$(git ls-remote "$1" "refs/tags/$2" "refs/tags/$2^{}" | tail -1 | cut -f1)
[ "$tagged" = "$3" ] || { echo "tag $2 points to '${tagged:-nothing}', expected $3" >&2; exit 1; }
echo "ok: tag $2 points to $3"

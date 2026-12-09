#!/usr/bin/env bash
# Runs a linux/amd64 `pq_pay` from a non-Linux host: the Core signer signs PQ payments only on its Linux x86_64
# qualification target (kaspa_mldsa::payment::require_signing_platform). Use as PQ_PAY_BIN for run.sh, with
# PQ_PAY_LINUX_BIN pointing at a pq_pay built for x86_64-unknown-linux-gnu (glibc, Debian bookworm). The node's
# loopback RPC is reached through host.docker.internal.
set -euo pipefail
: "${PQ_PAY_LINUX_BIN:?path to a linux/amd64 pq_pay}"
exec docker run --rm --platform linux/amd64 -v "$PQ_PAY_LINUX_BIN:/usr/local/bin/pq_pay:ro" debian:bookworm-slim \
    pq_pay "${@//127.0.0.1/host.docker.internal}"

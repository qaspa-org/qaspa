# Node and solo-miner images for pq-testnet-2 hosts (see README.md). Build from the repository root:
#   docker compose build            (targets `node` and `miner`, context ../../.., build arg QASPA_SOURCE_SHA)
#
# Provenance: the build context is only `.git` (Dockerfile.dockerignore). The builder clones it and checks out
# QASPA_SOURCE_SHA, so the compiled source is exactly that commit, not the working tree. kaspad embeds the full commit
# hash through build-info, and both images carry it as org.opencontainers.image.revision; preflight.sh checks both.
# Build from a regular clone: in a git worktree `.git` is only a pointer file and the build stops.
#
# Both binaries come from one builder stage on glibc with the Rust version the release bundle pins, so a host
# builds the workspace once. The runtime is distroless: no shell, no package manager, user nonroot (65532).
# kaspad handles SIGTERM itself (ctrlc `termination`); the miner gets an init process from Compose.
#
# Base images are pinned by digest. Bumping one is a deliberate change: update the digest, rebuild and rerun
# preflight.sh. This narrows, but does not remove, build variation: apt packages are not pinned. The release bundle
# remains the reproducible build.

# rust:1.93.0-bookworm (multi-arch index)
FROM rust@sha256:d0a4aa3ca2e1088ac0c81690914a0d810f2eee188197034edf366ed010a2b382 AS builder
RUN apt-get update \
 && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
      protobuf-compiler libprotobuf-dev clang libclang-dev pkg-config \
 && rm -rf /var/lib/apt/lists/*
ARG QASPA_SOURCE_SHA
COPY .git /context.git
RUN set -eu; \
    echo "$QASPA_SOURCE_SHA" | grep -Eqx '[0-9a-f]{40}' || { echo "QASPA_SOURCE_SHA must be a full commit hash" >&2; exit 1; }; \
    test -d /context.git || { echo "the build context has no .git directory (build from a regular clone, not a worktree)" >&2; exit 1; }; \
    git clone --quiet --no-checkout /context.git /src; \
    git -C /src checkout --quiet --detach "$QASPA_SOURCE_SHA"; \
    test "$(git -C /src rev-parse HEAD)" = "$QASPA_SOURCE_SHA"; \
    rm -rf /context.git
WORKDIR /src
RUN --mount=type=cache,id=qaspa-testnet-cargo-registry,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,id=qaspa-testnet-cargo-git,target=/usr/local/cargo/git,sharing=locked \
    --mount=type=cache,id=qaspa-testnet-target,target=/src/target,sharing=locked \
    set -eu; \
    cargo build --release --locked -p kaspad --bin kaspad -p miner-agent --bin miner-agent; \
    mkdir -p /out/data; \
    cp target/release/kaspad target/release/miner-agent /out/; \
    grep -qa "$QASPA_SOURCE_SHA" /out/kaspad || { echo "kaspad does not embed $QASPA_SOURCE_SHA" >&2; exit 1; }

# gcr.io/distroless/cc-debian12:nonroot (multi-arch index): glibc, libgcc, libstdc++, CA certificates.
FROM gcr.io/distroless/cc-debian12@sha256:9dac0a79194e45a7da0158a9c6da57b217585af0786db3845d1f0ec1a0dd182f AS runtime-base
ARG QASPA_SOURCE_SHA
LABEL org.opencontainers.image.revision="$QASPA_SOURCE_SHA" \
      org.opencontainers.image.title="qaspa pq-testnet-2"
WORKDIR /app
USER 65532:65532

FROM runtime-base AS node
COPY --from=builder /out/kaspad /app/kaspad
# The database directory; a bind mount over it must be owned by 65532:65532 on the host.
COPY --from=builder --chown=65532:65532 /out/data /app/data
CMD ["/app/kaspad"]

FROM runtime-base AS miner
COPY --from=builder /out/miner-agent /app/miner-agent
CMD ["/app/miner-agent"]

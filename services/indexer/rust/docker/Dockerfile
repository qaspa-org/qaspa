# Qaspa: the Compose indexer writer image (services/docker-compose.yml `db-filler`). Adapted from upstream's
# reference Dockerfile: the nested workspace depends on path crates of the enclosing repository (rpc, consensus/core,
# crypto), so the build context is the repository root (`context: ..` from services/), and the build is the same
# locked command as the release bundle and CI (`cargo build --release --locked -p simply-kaspa-indexer` in
# services/indexer/rust) with the pinned toolchain of services/indexer/rust/rust-toolchain.toml.
# Excluded from the context: Dockerfile.dockerignore next to this file.

##
# builder image
##
FROM rust:1.96.0-bookworm AS builder

RUN apt-get update -q && apt-get install -y -q --no-install-recommends protobuf-compiler libclang-dev \
  && rm -rf /var/lib/apt/lists/*

WORKDIR /work
COPY . .

WORKDIR /work/services/indexer/rust
RUN --mount=type=cache,id=qaspa-indexer-cargo-registry,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,id=qaspa-indexer-target,target=/work/services/indexer/rust/target,sharing=locked \
    cargo build --release --locked -p simply-kaspa-indexer \
    && cp target/release/simply-kaspa-indexer /usr/local/bin/simply-kaspa-indexer


##
# runtime image
##
FROM debian:bookworm-slim

RUN apt-get update -q && apt-get install -y -q --no-install-recommends ca-certificates \
  && rm -rf /var/lib/apt/lists/*

COPY --from=builder /usr/local/bin/simply-kaspa-indexer /usr/local/bin/

USER 13337:13337

# configured by environment only (SQL_URI or DATABASE_URL, KASPAD_HOST_n, ADDRESS_PROFILE, EXPECTED_GENESIS_HASH,
# ENABLE_STEALTH_INDEXING=false); --log-no-color as on every other launch path
ENTRYPOINT ["simply-kaspa-indexer"]
CMD ["--log-no-color"]

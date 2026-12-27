# Run build.sh to prepare a disposable, credential-free Git context.
FROM rust@sha256:d0a4aa3ca2e1088ac0c81690914a0d810f2eee188197034edf366ed010a2b382 AS builder
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    protobuf-compiler libprotobuf-dev clang libclang-dev pkg-config && rm -rf /var/lib/apt/lists/*
ARG QASPA_SOURCE_SHA
ARG QASPA_SOURCE_TREE
WORKDIR /src
COPY .git .git
RUN set -eu; git checkout --quiet --detach "$QASPA_SOURCE_SHA"; \
    test "$(git rev-parse HEAD)" = "$QASPA_SOURCE_SHA"; \
    test "$(git rev-parse 'HEAD^{tree}')" = "$QASPA_SOURCE_TREE"; \
    export SOURCE_DATE_EPOCH="$(git log -1 --format=%ct)"; \
    cargo build --release --locked -p kaspad -p kaspa-cli -p miner-agent -p kaspa-stratum-bridge \
      --bin kaspad --bin kaspa-cli --bin miner-agent --bin stratum-bridge; \
    mkdir -p /out /data; \
    cp target/release/kaspad target/release/miner-agent target/release/kaspa-cli target/release/stratum-bridge LICENSE /out/; \
    grep -qa "$QASPA_SOURCE_SHA" /out/kaspad; \
    { echo "pq-testnet-3 $QASPA_SOURCE_SHA $QASPA_SOURCE_TREE"; rustc -vV; cargo --version; \
      echo 'release --locked default-features'; sha256sum Cargo.lock testing/fixtures/pq_testnet3.json; } >/out/source.txt; \
    cd /out && sha256sum kaspad miner-agent kaspa-cli stratum-bridge LICENSE source.txt >SHA256SUMS

FROM scratch AS programs
COPY --from=builder /out/ /

FROM gcr.io/distroless/cc-debian12@sha256:9dac0a79194e45a7da0158a9c6da57b217585af0786db3845d1f0ec1a0dd182f AS runtime
ARG QASPA_SOURCE_SHA
ARG QASPA_SOURCE_TREE
LABEL org.opencontainers.image.revision="$QASPA_SOURCE_SHA" \
      org.qaspa.tree="$QASPA_SOURCE_TREE" org.qaspa.profile="pq-testnet-3"
WORKDIR /app
USER 65532:65532

FROM runtime AS node
COPY --from=builder /out/kaspad /app/kaspad
COPY --from=builder --chown=65532:65532 /data /app/data
CMD ["/app/kaspad"]

FROM runtime AS miner
COPY --from=builder /out/miner-agent /app/miner-agent
CMD ["/app/miner-agent"]

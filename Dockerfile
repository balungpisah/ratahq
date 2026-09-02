# syntax=docker/dockerfile:1.7
FROM rust:1.97.1-bookworm AS builder
WORKDIR /build

COPY engine/Cargo.toml engine/Cargo.lock engine/rust-toolchain.toml ./engine/
COPY engine/ratahq-api ./engine/ratahq-api
COPY engine/ratahq-authn ./engine/ratahq-authn
COPY engine/ratahq-authz ./engine/ratahq-authz
COPY engine/ratahq-cli ./engine/ratahq-cli
COPY engine/ratahq-consumer-client ./engine/ratahq-consumer-client
COPY engine/ratahq-engine ./engine/ratahq-engine
COPY engine/ratahq-identity ./engine/ratahq-identity
COPY engine/ratahq-service ./engine/ratahq-service
COPY engine/ratahq-store ./engine/ratahq-store
COPY engine/ratahq-store-postgres ./engine/ratahq-store-postgres
COPY engine/ratahq-tenancy ./engine/ratahq-tenancy

RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,target=/build/engine/target,sharing=locked \
    cargo build --manifest-path engine/Cargo.toml --locked --release --bin ratahq-api && \
    install -D -m 0555 engine/target/release/ratahq-api /out/ratahq-api

FROM debian:bookworm-slim AS runtime
RUN apt-get update && \
    apt-get install --no-install-recommends -y ca-certificates curl && \
    rm -rf /var/lib/apt/lists/* && \
    groupadd --system --gid 65532 ratahq && \
    useradd --system --uid 65532 --gid ratahq --no-create-home --home-dir /nonexistent ratahq
COPY --from=builder --chown=65532:65532 /out/ratahq-api /usr/local/bin/ratahq-api

USER 65532:65532
WORKDIR /nonexistent
EXPOSE 8791
STOPSIGNAL SIGTERM
HEALTHCHECK --interval=15s --timeout=3s --start-period=10s --retries=4 \
    CMD ["curl", "--fail", "--silent", "--show-error", "http://127.0.0.1:8791/healthz"]
ENTRYPOINT ["/usr/local/bin/ratahq-api"]

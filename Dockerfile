# syntax=docker/dockerfile:1.7@sha256:a57df69d0ea827fb7266491f2813635de6f17269be881f696fbfdf2d83dda33e
FROM rust:1.100.1-bookworm@sha256:ee8a3230f0354f37138a93947f3e75893448215e160623e125340aa2da114b1d AS builder
WORKDIR /build

# The filtered context contains the complete Cargo workspace, so adding a workspace member cannot
# silently leave container builds compiling a different graph from local locked builds.
COPY engine/ ./engine/

# Build every shipped binary in one locked release graph. Naming the packages keeps cargo from
# unifying in the features of test-only workspace members. The fixed work directory and disabled
# incremental state keep artifacts independent of the caller's checkout path and target cache.
# The target cache is shared by every checkout that builds on this daemon, and Cargo decides
# freshness of workspace crates by mtime: a checkout whose files are older than another tree's
# cached build would otherwise ship that other tree's code. Touch every workspace source first so
# workspace crates always rebuild from this context; registry crates stay cached (hash-keyed).
ENV CARGO_INCREMENTAL=0
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,target=/build/engine/target,sharing=locked \
    find engine -path engine/target -prune -o -type f -exec touch {} + && \
    cargo build --manifest-path engine/Cargo.toml --locked --release -p ratahq-api -p ratahq-shell -p ratahq-consumer-client --bin ratahq-api --bin ratahq-shell --bin ratahq-consumer && \
    install -D -m 0555 engine/target/release/ratahq-api /out/ratahq-api && \
    install -D -m 0555 engine/target/release/ratahq-shell /out/ratahq-shell && \
    install -D -m 0555 engine/target/release/ratahq-consumer /out/ratahq-consumer

FROM debian:bookworm-slim@sha256:8fc23199a66929a35c183c2592c022cd5a99f07fd512fc0e1b9cee4b7329fe2c AS runtime-base
# The pinned slim base can lag Debian security updates (the v0.1.0 build shipped libpcre2-8-0
# 10.42-1 with three unfixed HIGH CVEs). Upgrade all packages to their fixed versions at build
# time so the release scan does not carry known-vulnerable OS packages.
RUN apt-get update && \
    DEBIAN_FRONTEND=noninteractive apt-get upgrade -y --no-install-recommends && \
    apt-get install --no-install-recommends -y ca-certificates curl && \
    rm -rf /var/lib/apt/lists/* && \
    groupadd --system --gid 65532 ratahq && \
    useradd --system --uid 65532 --gid ratahq --no-create-home --home-dir /nonexistent ratahq

USER 65532:65532
WORKDIR /nonexistent
STOPSIGNAL SIGTERM

FROM runtime-base AS shell
COPY --from=builder --chown=65532:65532 /out/ratahq-shell /usr/local/bin/ratahq-shell

EXPOSE 8890
HEALTHCHECK --interval=15s --timeout=3s --start-period=10s --retries=4 \
    CMD ["curl", "--fail", "--silent", "--show-error", "http://127.0.0.1:8890/healthz"]
ENTRYPOINT ["/usr/local/bin/ratahq-shell"]

# Local wrappers can mount credentials and request files into /work. The image contains only the
# client executable and public CA roots; it never contains generated workload keys.
FROM runtime-base AS consumer
COPY --from=builder --chown=65532:65532 /out/ratahq-consumer /usr/local/bin/ratahq-consumer

WORKDIR /work
ENTRYPOINT ["/usr/local/bin/ratahq-consumer"]

# tinyproxy snapshot build. The operator console has no internet egress, so OIDC
# Discovery, token exchange, and JWKS fetch traverse this allowlist proxy as
# opaque CONNECT tunnels (the proxy never sees TLS content). Pinned release
# tarball, hash-verified; GPL-2.0-or-later, shipped as a separate process with
# its COPYING (mere aggregation over an HTTP interface, no derivative work).
FROM debian:bookworm-slim@sha256:8fc23199a66929a35c183c2592c022cd5a99f07fd512fc0e1b9cee4b7329fe2c AS tinyproxy-builder
WORKDIR /build
RUN apt-get update && \
    DEBIAN_FRONTEND=noninteractive apt-get install --no-install-recommends -y ca-certificates curl gcc libc6-dev make && \
    rm -rf /var/lib/apt/lists/*
ARG TINYPROXY_VERSION=1.11.3
ARG TINYPROXY_SHA256=9bcf46db1a2375ff3e3d27a41982f1efec4706cce8899ff9f33323a8218f7592
RUN curl -fsSL -o tinyproxy.tar.gz "https://github.com/tinyproxy/tinyproxy/releases/download/${TINYPROXY_VERSION}/tinyproxy-${TINYPROXY_VERSION}.tar.gz" && \
    echo "${TINYPROXY_SHA256}  tinyproxy.tar.gz" | sha256sum -c - && \
    tar -xzf tinyproxy.tar.gz && \
    cd "tinyproxy-${TINYPROXY_VERSION}" && \
    ./configure --prefix=/out --disable-dependency-tracking && \
    make -j"$(nproc)" && \
    make install && \
    install -D -m 0444 COPYING /out/share/licenses/tinyproxy/COPYING

FROM runtime-base AS oidc-egress
COPY --from=tinyproxy-builder --chown=65532:65532 /out/bin/tinyproxy /usr/local/bin/tinyproxy
COPY --from=tinyproxy-builder --chown=65532:65532 /out/share/licenses/tinyproxy/COPYING /usr/share/licenses/tinyproxy/COPYING
COPY --chown=65532:65532 deploy/development/oidc-egress-entrypoint.sh /usr/local/bin/oidc-egress-entrypoint.sh

EXPOSE 8888
ENTRYPOINT ["/usr/local/bin/oidc-egress-entrypoint.sh"]

# Keep the production API as the default/final target for existing release builds.
FROM runtime-base AS runtime
COPY --from=builder --chown=65532:65532 /out/ratahq-api /usr/local/bin/ratahq-api

EXPOSE 8791
HEALTHCHECK --interval=15s --timeout=3s --start-period=10s --retries=4 \
    CMD ["curl", "--fail", "--silent", "--show-error", "http://127.0.0.1:8791/healthz"]
ENTRYPOINT ["/usr/local/bin/ratahq-api"]

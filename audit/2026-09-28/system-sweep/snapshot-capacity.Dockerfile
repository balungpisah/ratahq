# syntax=docker/dockerfile:1.7
FROM rust:1.97.1-bookworm@sha256:0e2bcaef56d041a486784e54104a81aebe0da44bd03019bd70bc0401e42e4a97 AS builder
WORKDIR /build
COPY engine/ ./engine/
ENV CARGO_INCREMENTAL=0 RUSTFLAGS="--cfg ratahq_write_path_profile"
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,target=/build/engine/target,sharing=locked \
    find engine -path engine/target -prune -o -type f -exec touch {} + && \
    cargo test --manifest-path engine/Cargo.toml --locked --release -p ratahq-service --lib --no-run --message-format=json > /tmp/build.json && \
    mkdir /out && \
    install -m 0555 "$(sed -n 's/.*"executable":"\([^"]*\)".*/\1/p' /tmp/build.json | tail -1)" /out/profile
FROM debian:bookworm-slim@sha256:88200866dfff7ea7f5cbcb6ec7c8a701889efe6fe859fe64d6990e4b07ea4171
COPY --from=builder /out/profile /profile
USER 65532:65532
ENTRYPOINT ["/profile", "service::snapshot_capacity_tests::snapshot_capacity_profile", "--exact", "--nocapture"]

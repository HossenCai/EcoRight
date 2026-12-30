# syntax=docker/dockerfile:1
# Build a Linux executable on either Intel or Apple Silicon Macs. Both stages
# use Bookworm so the executable and runtime have the same glibc baseline.
FROM rust:1.99-bookworm AS builder
WORKDIR /build
ARG CARGO_BUILD_JOBS=2
COPY Cargo.toml Cargo.lock ./
COPY crates/ ./crates/
# Cache the compiler output inside the Linux VM, rather than sharing a macOS
# target/ directory. Copy the result out of the cache before the next stage.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/build/target \
    cargo build --locked --release -p ecoright-api -j "$CARGO_BUILD_JOBS" \
    && cp target/release/ecoright-api /usr/local/bin/ecoright-api

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl tzdata \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --create-home --uid 1000 --shell /usr/sbin/nologin ecoright \
    && mkdir -p /opt/ecoright/data \
    && chown ecoright:ecoright /opt/ecoright/data
WORKDIR /opt/ecoright
COPY LICENSE-MIT LICENSE-APACHE LICENSE-CONTENT TRADEMARKS.md THIRD_PARTY_NOTICES.md /usr/share/licenses/ecoright/
COPY --from=builder /usr/local/bin/ecoright-api /usr/local/bin/ecoright-api
COPY rules/ ./rules/
COPY web/admin/ ./web/admin/
COPY web/privacy.html ./web/privacy.html
ENV TZ=Asia/Singapore \
    ECORIGHT_DATA_DIR=/opt/ecoright/data \
    ECORIGHT_RULES_DIR=/opt/ecoright/rules \
    ECORIGHT_BIND=0.0.0.0 \
    ECORIGHT_PORT=3006
USER ecoright
EXPOSE 3006
HEALTHCHECK --interval=30s --timeout=5s --start-period=20s --retries=3 \
    CMD curl -fsS http://127.0.0.1:3006/health || exit 1
ENTRYPOINT ["/usr/local/bin/ecoright-api"]

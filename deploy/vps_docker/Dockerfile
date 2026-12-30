# syntax=docker/dockerfile:1
# Build natively on the target CPU architecture. No toolchain enters runtime.
FROM rust:1.88-bookworm AS builder
ARG CARGO_BUILD_JOBS=1
WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY crates/ecoright-api/Cargo.toml crates/ecoright-api/Cargo.toml
COPY crates/ecoright-eval/Cargo.toml crates/ecoright-eval/Cargo.toml
RUN mkdir -p crates/ecoright-api/src crates/ecoright-eval/src \
 && printf 'fn main() {}\n' > crates/ecoright-api/src/main.rs \
 && printf 'fn main() {}\n' > crates/ecoright-eval/src/main.rs \
 && cargo build --locked --release -p ecoright-api -j "$CARGO_BUILD_JOBS" \
 && rm -rf crates/ecoright-api/src crates/ecoright-eval/src
COPY crates/ crates/
RUN touch crates/ecoright-api/src/main.rs \
 && cargo build --locked --release -p ecoright-api -j "$CARGO_BUILD_JOBS" \
 && strip target/release/ecoright-api

# Static assets are also packaged: no source checkout is required at runtime.
FROM nginx:alpine AS web
COPY LICENSE-MIT LICENSE-APACHE LICENSE-CONTENT TRADEMARKS.md THIRD_PARTY_NOTICES.md /usr/share/licenses/ecoright/
COPY deploy/vps_docker/nginx.conf /etc/nginx/conf.d/default.conf
COPY web/index.html /usr/share/nginx/html/index.html
COPY web/assets/ /usr/share/nginx/html/assets/
COPY web/site/ /usr/share/nginx/html/site/
RUN mkdir -p /usr/share/nginx/html/downloads
USER 101:101
EXPOSE 8086
ENTRYPOINT ["nginx", "-g", "daemon off;"]

# Compatible glibc runtime, CA roots for HTTPS, curl for a real health check.
# Not scratch: the current binary is dynamically linked. No compiler/source is copied.
FROM debian:bookworm-slim AS runtime
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates curl \
 && rm -rf /var/lib/apt/lists/* \
 && groupadd --system --gid 10001 ecoright \
 && useradd --system --uid 10001 --gid ecoright --home-dir /nonexistent --shell /usr/sbin/nologin ecoright \
 && mkdir -p /app/web /app/rules /var/lib/ecoright \
 && chown ecoright:ecoright /var/lib/ecoright
COPY --from=builder --chown=root:root /build/target/release/ecoright-api /app/ecoright-api
COPY LICENSE-MIT LICENSE-APACHE LICENSE-CONTENT TRADEMARKS.md THIRD_PARTY_NOTICES.md /usr/share/licenses/ecoright/
COPY rules/ /app/rules/
COPY web/admin/ /app/web/admin/
COPY web/privacy.html /app/web/privacy.html
ENV ECORIGHT_BIND=0.0.0.0 ECORIGHT_PORT=3006 ECORIGHT_DATA_DIR=/var/lib/ecoright ECORIGHT_RULES_DIR=/app/rules ECORIGHT_INSECURE_LOCAL_ADMIN=false
WORKDIR /app
HEALTHCHECK --interval=30s --timeout=5s --start-period=40s --retries=3 \
  CMD curl -fsS http://127.0.0.1:3006/health || exit 1
USER 10001:10001
EXPOSE 3006
ENTRYPOINT ["/app/ecoright-api"]

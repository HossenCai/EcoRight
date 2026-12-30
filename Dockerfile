# 构建阶段 - 使用Rust官方镜像
FROM rust:1.99-bookworm AS builder

WORKDIR /app

# 复制工作区与成员清单，供依赖缓存层解析完整 workspace
COPY Cargo.toml Cargo.lock ./
COPY crates/ecoright-api/Cargo.toml ./crates/ecoright-api/Cargo.toml
COPY crates/ecoright-eval/Cargo.toml ./crates/ecoright-eval/Cargo.toml

# 创建虚拟项目以缓存依赖
RUN mkdir -p crates/ecoright-api/src && \
    echo "fn main() {}" > crates/ecoright-api/src/main.rs && \
    mkdir -p crates/ecoright-eval/src && \
    echo "fn main() {}" > crates/ecoright-eval/src/main.rs

# 先构建依赖（利用Docker缓存层）
RUN cargo build --locked --release -p ecoright-api && \
    rm -rf crates/ecoright-api/src/* crates/ecoright-eval/src/*

# 复制实际源代码
COPY crates/ ./crates/
COPY rules/ ./rules/
# 后端只包含管理 UI 与隐私政策页；消费者 index.html/assets 由独立 nginx 服务提供
COPY web/admin/ ./web/admin/
COPY web/privacy.html ./web/privacy.html

# 刷新入口时间戳，确保不会复用依赖缓存层中的虚拟程序
RUN touch crates/ecoright-api/src/main.rs && \
    cargo build --locked --release -p ecoright-api

# 运行阶段 - 使用轻量级基础镜像
FROM debian:bookworm-slim

# 安装必要的运行时依赖（curl 用于健康检查）
RUN apt-get update && \
    apt-get install -y --no-install-recommends \
        ca-certificates \
        curl \
        libssl3 && \
    rm -rf /var/lib/apt/lists/*

# 创建非root用户
RUN useradd -m -u 1000 ecoright && \
    mkdir -p /app/uploads /app/dataset /app/settings /app/rules && \
    chown -R ecoright:ecoright /app

USER ecoright

WORKDIR /app
COPY LICENSE-MIT LICENSE-APACHE LICENSE-CONTENT TRADEMARKS.md THIRD_PARTY_NOTICES.md /usr/share/licenses/ecoright/

# 从构建阶段复制二进制、规则与管理 UI；不打包消费者静态资源
COPY --from=builder /app/target/release/ecoright-api /app/ecoright-api
COPY --from=builder /app/rules /app/rules
COPY --from=builder /app/web/admin /app/web/admin
COPY --from=builder /app/web/privacy.html /app/web/privacy.html

# 运行时数据目录（uploads/ 与 dataset/ 建议挂载卷）
ENV ECORIGHT_DATA_DIR=/app
RUN mkdir -p /app/uploads /app/dataset

# 暴露端口
EXPOSE 3006

# 健康检查
HEALTHCHECK --interval=30s --timeout=3s --start-period=5s --retries=3 \
    CMD curl -f http://localhost:3006/health || exit 1

# 启动命令
ENTRYPOINT ["/app/ecoright-api"]

#!/bin/bash
# Build/update and start the macOS stack; use --no-build for config/web changes.
set -euo pipefail
source "$(dirname "$0")/common.sh"
build=1
for arg in "$@"; do
    case "$arg" in
        --build) build=1 ;;
        --no-build) build=0 ;;
        -h|--help)
            printf '%s\n' '用法：./deploy/macos/deploy.sh [--build|--no-build]' \
                '默认构建 Linux 后端镜像并启动；--no-build 仅重建容器，保留镜像与数据。'
            exit 0 ;;
        *) die "未知参数：$arg" ;;
    esac
done
require_macos
require_docker
require_config
cd "$DEPLOY_DIR"
umask 077
mkdir -p data/uploads data/dataset data/settings data/events
[ -w data ] || die "data/ 不可写，请检查其所有者和 ECORIGHT_UID/GID。"

if [ "$build" -eq 1 ]; then
    say "在 Linux 容器内构建后端（使用 Cargo.lock 和 Docker 编译缓存）"
    compose build api
fi
say "启动服务并等待健康检查"
compose up -d --no-build --force-recreate --wait --wait-timeout 120 \
    || { compose logs --tail 40 api web; die "服务启动失败，请检查端口、文件共享和日志。"; }
"$DEPLOY_DIR/check.sh"
say "部署完成；宿主机端口映射如下"
compose ps
printf '%s\n' \
    '默认用户端：http://localhost:8086/' \
    '默认管理端：http://localhost:3006/admin/' \
    '修改过端口时请使用上方 PORTS 列中的地址；网页默认通过 nginx 同源代理访问 API。' \
    '日志：cd deploy/macos && docker compose logs -f api' \
    '停止：cd deploy/macos && docker compose down（保留 data/）'

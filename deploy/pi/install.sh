#!/usr/bin/env bash
# One-time host preparation for the Raspberry Pi 400 deployment.
#
# Installs Docker when missing, creates the runtime directories, generates
# .env with a random ADMIN_TOKEN, and builds the runtime image once.
set -euo pipefail
cd "$(dirname "$0")"

say()  { printf '\n\033[1;32m==> %s\033[0m\n' "$*"; }
warn() { printf '\033[1;33m[!] %s\033[0m\n' "$*"; }
die()  { printf '\033[1;31m[x] %s\033[0m\n' "$*" >&2; exit 1; }

if [ "$(id -u)" -eq 0 ]; then
    warn "请用普通用户运行本脚本（不要 sudo），否则 data/ 会归 root 所有，容器无法写入。"
fi

ARCH="$(uname -m)"
case "$ARCH" in
    aarch64|arm64) ;;
    *) warn "当前架构是 $ARCH；本目录面向 Raspberry Pi 400（aarch64）。仅建议用于本地测试。" ;;
esac

# ---- Docker ---------------------------------------------------------------
if ! command -v docker >/dev/null 2>&1; then
    say "未检测到 Docker，使用官方脚本安装"
    curl -fsSL https://get.docker.com | sudo sh
    sudo usermod -aG docker "$USER"
    warn "已把 $USER 加入 docker 组。请注销并重新登录（或执行 newgrp docker），然后重新运行："
    echo "    ./deploy/pi/install.sh"
    exit 0
fi

if ! docker info >/dev/null 2>&1; then
    if sudo docker info >/dev/null 2>&1; then
        die "当前用户没有 Docker 权限。请执行 'sudo usermod -aG docker $USER'，注销并重新登录后再试。"
    fi
    die "无法连接 Docker 守护进程。请确认 Docker 已启动（sudo systemctl start docker）。"
fi

docker compose version >/dev/null 2>&1 \
    || die "缺少 Docker Compose v2（docker compose）。请升级 Docker 后重试。"

# ---- Directories ----------------------------------------------------------
say "创建运行目录"
mkdir -p app data/uploads data/dataset data/settings

# ---- .env -----------------------------------------------------------------
if [ ! -f .env ]; then
    TOKEN="$(openssl rand -hex 24 2>/dev/null || od -An -tx1 -N24 /dev/urandom | tr -d ' \n')"
    awk -v t="$TOKEN" '{ if ($0 ~ /^ADMIN_TOKEN=/) print "ADMIN_TOKEN=" t; else print }' \
        .env.example > .env
    chmod 600 .env
    say "已生成 .env，并写入随机 ADMIN_TOKEN"
else
    say ".env 已存在，保持不变"
fi

# ---- Runtime image (built once) ------------------------------------------
if docker image inspect ecoright-api-runtime:1 >/dev/null 2>&1; then
    say "运行时镜像已存在，跳过构建"
else
    say "构建运行时镜像（只包含系统依赖，约 1 分钟）"
    docker compose build api
fi

say "环境已就绪。接下来："
cat <<'EOF'
  1) 编辑 LLM 配置（必填）：
       nano deploy/pi/.env
  2) 编译并启动（首次约 10–20 分钟）：
       ./deploy/pi/deploy.sh
EOF

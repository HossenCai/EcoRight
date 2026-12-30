#!/bin/bash
# Shared helpers; compatible with the Bash 3.2 shipped by macOS Monterey.
set -euo pipefail
DEPLOY_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

say() { printf '\n==> %s\n' "$*"; }
die() { printf '错误：%s\n' "$*" >&2; exit 1; }

require_macos() {
    [ "$(uname -s)" = Darwin ] || die "本目录面向 macOS；Linux / 树莓派请使用 deploy/pi。"
    case "$(uname -m)" in
        x86_64|arm64) ;;
        *) die "不支持的 Mac 架构：$(uname -m)" ;;
    esac
}

require_docker() {
    command -v docker >/dev/null 2>&1 || die "未找到 Docker。请先阅读 deploy/macos/README.md 的 Monterey 安装说明。"
    docker info >/dev/null 2>&1 || die "无法连接 Docker。请启动 Docker Desktop（open -a Docker），等待引擎就绪；不要使用 sudo。"
    docker compose version >/dev/null 2>&1 || die "需要 Docker Compose v2.20+（docker compose），不是 docker-compose v1。"
    # --wait-timeout requires Compose >= 2.20. Check features rather than a
    # Desktop version, so compatible alternative Docker runtimes can work too.
    docker compose up --help | grep -q -- '--wait-timeout' \
        || die "Compose 版本过旧，需要支持 up --wait 和 --wait-timeout 的 v2.20+。"
}

compose() {
    docker compose --project-directory "$DEPLOY_DIR" \
        --env-file "$DEPLOY_DIR/.env" -f "$DEPLOY_DIR/compose.yml" "$@"
}

require_config() {
    [ -f "$DEPLOY_DIR/.env" ] || die "缺少 deploy/macos/.env，请先运行 ./deploy/macos/install.sh。"
    compose config --quiet
}

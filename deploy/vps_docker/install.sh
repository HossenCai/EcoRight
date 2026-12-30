#!/usr/bin/env bash
# Prepare a Docker-based VPS deployment without starting or exposing services.
set -euo pipefail
DIR="$(cd -- "$(dirname -- "$0")" && pwd)"
cd "$DIR"

usage() { printf '%s\n' '用法：sudo ./deploy/vps_docker/install.sh' '准备 Docker Compose 配置、私有 env 和持久化目录；不会启动服务。'; }
case "${1:-}" in -h|--help) usage; exit 0 ;; '') ;; *) printf '未知参数：%s\n' "$1" >&2; exit 2 ;; esac
[ "$(id -u)" -eq 0 ] || { printf '%s\n' '请以 root 运行 install.sh。' >&2; exit 1; }
command -v docker >/dev/null 2>&1 || { printf '%s\n' '未找到 Docker，请先安装 Docker Engine。' >&2; exit 1; }
docker compose version >/dev/null 2>&1 || { printf '%s\n' '未找到 Docker Compose plugin（docker compose）。' >&2; exit 1; }
command -v openssl >/dev/null 2>&1 || { printf '%s\n' '未找到 openssl，无法安全生成 ADMIN_TOKEN。' >&2; exit 1; }

install -d -m 0750 "$DIR/data" "$DIR/backups" "$DIR/.cache"
install -d -m 0755 "$DIR/downloads"
# The runtime image writes as UID/GID 10001. Existing ownership is preserved by chmod only.
chown 10001:10001 "$DIR/data"
chmod 0750 "$DIR/data"
chown root:root "$DIR/backups"
chmod 0700 "$DIR/backups"
# The web image runs nginx as UID/GID 101 and must traverse downloads/.
chown root:root "$DIR/downloads"
chmod 0755 "$DIR/downloads"
if [ ! -e .env ]; then
    install -m 0600 .env.example .env
else
    chmod 0600 .env
fi
if [ ! -e .api.env ]; then
    umask 077
    token="$(openssl rand -hex 32)"
    sed "s/^ADMIN_TOKEN=.*/ADMIN_TOKEN=$token/" .api.env.example > .api.env
    chmod 0600 .api.env
    printf '%s\n' '已创建 .api.env 并生成随机 ADMIN_TOKEN（不会显示令牌）。'
else
    chmod 0600 .api.env
    printf '%s\n' '已保留现有 .api.env；请确认 ADMIN_TOKEN 和模型密钥有效。'
fi

docker compose --env-file .env -f compose.yml config --quiet
printf '%s\n' '准备完成。尚未启动容器。下一步：sudo ./deploy.sh [--edge|--tunnel]'

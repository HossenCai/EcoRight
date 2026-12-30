#!/usr/bin/env bash
# Build before replacing containers; keep one prior image per service for rollback.
set -euo pipefail
DIR="$(cd -- "$(dirname -- "$0")" && pwd)"
cd "$DIR"
usage() { printf '%s\n' '用法：sudo ./deploy/vps_docker/deploy.sh [--edge|--tunnel]' '默认仅启动 API；--edge 加 nginx；--tunnel 加 nginx 和 Cloudflare Tunnel。'; }
PROFILE=()
BUILD_SERVICES=(api)
UP_SERVICES=(api)
case "${1:-}" in
  -h|--help) usage; exit 0 ;;
  '') ;;
  --edge) PROFILE=(--profile edge); BUILD_SERVICES+=(web); UP_SERVICES+=(web) ;;
  --tunnel) PROFILE=(--profile tunnel); BUILD_SERVICES+=(web); UP_SERVICES+=(web cloudflared) ;;
  *) printf '未知参数：%s\n' "$1" >&2; usage >&2; exit 2 ;;
esac
[ "$#" -le 1 ] || { printf '%s\n' '只接受一个 profile 参数。' >&2; exit 2; }
[ "$(id -u)" -eq 0 ] || { printf '%s\n' '请以 root 运行以保护配置和数据目录。' >&2; exit 1; }
[ -f .env ] && [ -f .api.env ] || { printf '%s\n' '缺少 .env 或 .api.env；先运行 install.sh。' >&2; exit 1; }
chmod 0600 .env .api.env
[ -d data ] && [ -d downloads ] || { printf '%s\n' '缺少部署数据目录；先运行 install.sh。' >&2; exit 1; }
# nginx in the web image runs as UID/GID 101; downloads/ must be traversable.
chmod 0755 downloads
DC=(docker compose --env-file .env -f compose.yml)
"${DC[@]}" config --quiet
if [[ " ${PROFILE[*]} " == *"--profile tunnel"* ]]; then
  grep -q '^TUNNEL_TOKEN=.' .env || { printf '%s\n' '启用 --tunnel 前请在 .env 设置 TUNNEL_TOKEN。' >&2; exit 1; }
fi
TAG="$(grep -E '^ECORIGHT_VERSION=' .env | tail -n 1 | cut -d= -f2- | tr -cd 'A-Za-z0-9_.-')"
[ -n "$TAG" ] || { printf '%s\n' 'ECORIGHT_VERSION 不能为空或包含非法字符。' >&2; exit 1; }
install -d -m 0700 .state
exec 9>.state/deploy.lock
flock -n 9 || { printf '%s\n' '已有部署操作正在运行。' >&2; exit 1; }

API_IMAGE="ecoright-vps-docker-api:$TAG"
WEB_IMAGE="ecoright-vps-docker-web:$TAG"
API_PREVIOUS="$(docker image inspect -f '{{.Id}}' "$API_IMAGE" 2>/dev/null || true)"
WEB_PREVIOUS="$(docker image inspect -f '{{.Id}}' "$WEB_IMAGE" 2>/dev/null || true)"
say() { printf '[vps_docker] %s\n' "$*"; }
say '先构建新镜像；构建失败不会停止当前容器'
"${DC[@]}" build --pull "${BUILD_SERVICES[@]}"
API_NEW="$(docker image inspect -f '{{.Id}}' "$API_IMAGE")"
[ -z "$API_PREVIOUS" ] || [ "$API_NEW" = "$API_PREVIOUS" ] || docker image tag "$API_PREVIOUS" ecoright-vps-docker-api:rollback
if [[ " ${BUILD_SERVICES[*]} " == *"web"* ]]; then
  WEB_NEW="$(docker image inspect -f '{{.Id}}' "$WEB_IMAGE")"
  [ -z "$WEB_PREVIOUS" ] || [ "$WEB_NEW" = "$WEB_PREVIOUS" ] || docker image tag "$WEB_PREVIOUS" ecoright-vps-docker-web:rollback
fi

if "${DC[@]}" "${PROFILE[@]}" up -d --wait --wait-timeout 120 "${UP_SERVICES[@]}"; then
  say '容器已通过健康检查'
  exit 0
fi
printf '%s\n' '新部署未通过健康检查，开始恢复先前镜像。' >&2
if [ -n "$API_PREVIOUS" ]; then
  docker image tag "$API_PREVIOUS" "$API_IMAGE"
  "${DC[@]}" "${PROFILE[@]}" up -d --no-deps --wait --wait-timeout 120 api || true
else
  "${DC[@]}" stop api >/dev/null 2>&1 || true
fi
if [[ " ${BUILD_SERVICES[*]} " == *"web"* ]]; then
  if [ -n "$WEB_PREVIOUS" ]; then
    docker image tag "$WEB_PREVIOUS" "$WEB_IMAGE"
    "${DC[@]}" "${PROFILE[@]}" up -d --no-deps --wait --wait-timeout 60 web || true
  else
    "${DC[@]}" stop web >/dev/null 2>&1 || true
  fi
fi
exit 1

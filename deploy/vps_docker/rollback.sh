#!/usr/bin/env bash
set -euo pipefail
DIR="$(cd -- "$(dirname -- "$0")" && pwd)"
cd "$DIR"
usage() { printf '%s\n' '用法：sudo ./deploy/vps_docker/rollback.sh [--edge|--tunnel]' '回退到 deploy.sh 保存的上一份 Docker 镜像；不会回退或删除数据。'; }
PROFILE=()
SERVICES=(api)
case "${1:-}" in
  -h|--help) usage; exit 0 ;;
  '') ;;
  --edge) PROFILE=(--profile edge); SERVICES+=(web) ;;
  --tunnel) PROFILE=(--profile tunnel); SERVICES+=(web) ;;
  *) usage >&2; exit 2 ;;
esac
[ "$#" -le 1 ] || { usage >&2; exit 2; }
[ "$(id -u)" -eq 0 ] || { printf '%s\n' '请以 root 运行回滚脚本。' >&2; exit 1; }
[ -f .env ] && [ -f .api.env ] || { printf '%s\n' '缺少 .env 或 .api.env。' >&2; exit 1; }
docker image inspect ecoright-vps-docker-api:rollback >/dev/null 2>&1 || { printf '%s\n' '找不到上一版 API 镜像；尚未有成功升级可回滚。' >&2; exit 1; }
if [[ " ${SERVICES[*]} " == *"web"* ]]; then
  docker image inspect ecoright-vps-docker-web:rollback >/dev/null 2>&1 || { printf '%s\n' '找不到上一版 web 镜像。' >&2; exit 1; }
fi
DC=(docker compose --env-file .env -f compose.yml)
ECORIGHT_VERSION=rollback "${DC[@]}" "${PROFILE[@]}" up -d --no-deps --wait --wait-timeout 120 "${SERVICES[@]}"
printf '%s\n' '回滚完成；持久化数据与配置未变更。'

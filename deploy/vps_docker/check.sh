#!/usr/bin/env bash
set -euo pipefail
DIR="$(cd -- "$(dirname -- "$0")" && pwd)"
cd "$DIR"
usage() { printf '%s\n' '用法：sudo ./deploy/vps_docker/check.sh [--edge|--tunnel]' '检查 API；profile 参数额外检查 nginx 路由隔离。'; }
case "${1:-}" in
  -h|--help) usage; exit 0 ;;
  '') EDGE=0; TUNNEL=0; PROFILE=() ;;
  --edge) EDGE=1; TUNNEL=0; PROFILE=(--profile edge) ;;
  --tunnel) EDGE=1; TUNNEL=1; PROFILE=(--profile tunnel) ;;
  *) usage >&2; exit 2 ;;
esac
[ "$#" -le 1 ] || { usage >&2; exit 2; }
[ "$(id -u)" -eq 0 ] || { printf '%s\n' '请以 root 运行检查。' >&2; exit 1; }
[ -f .env ] || { printf '%s\n' '缺少 .env；先运行 install.sh。' >&2; exit 1; }
DC=(docker compose --env-file .env -f compose.yml)
"${DC[@]}" "${PROFILE[@]}" ps
api_mapping="$("${DC[@]}" port api 3006)"
api_host="${api_mapping%%:*}"
api_port="${api_mapping##*:}"
case "$api_host" in 127.0.0.1|localhost) ;; *) printf 'API published beyond loopback: %s\n' "$api_mapping" >&2; exit 1 ;; esac
curl -fsS "http://127.0.0.1:${api_port}/health" >/dev/null
status="$(curl -s -o /dev/null -w '%{http_code}' "http://127.0.0.1:${api_port}/api/admin/rules")"
[ "$status" = 401 ] || { printf 'Anonymous admin API /api/admin/rules expected 401, got %s\n' "$status" >&2; exit 1; }
status="$(curl -s -o /dev/null -w '%{http_code}' "http://127.0.0.1:${api_port}/")"
[ "$status" = 404 ] || { printf 'API root expected 404, got %s\n' "$status" >&2; exit 1; }
if [ "$EDGE" -eq 1 ]; then
  web_mapping="$("${DC[@]}" port web 8086)"
  web_host="${web_mapping%%:*}"
  web_port="${web_mapping##*:}"
  case "$web_host" in 127.0.0.1|localhost) ;; *) printf 'Web published beyond loopback: %s\n' "$web_mapping" >&2; exit 1 ;; esac
  consumer_page="$(curl -fsS "http://127.0.0.1:${web_port}/")"
  [[ "$consumer_page" == *same-origin* ]] || { printf '%s\n' 'Consumer page missing same-origin API marker.' >&2; exit 1; }
  curl -fsS "http://127.0.0.1:${web_port}/nginx-health" >/dev/null
  curl -fsS "http://127.0.0.1:${web_port}/api/rules?item=can" >/dev/null
  for path in /admin/ /api/admin /api/evaluate /uploads/secret /does-not-exist; do
    status="$(curl -s -o /dev/null -w '%{http_code}' "http://127.0.0.1:${web_port}${path}")"
    [ "$status" = 404 ] || { printf 'Expected 404 for %s; got %s\n' "$path" "$status" >&2; exit 1; }
  done
  if [ "$TUNNEL" -eq 1 ]; then
    curl -fsS -H 'Host: admin.ecoright.net' "http://127.0.0.1:${web_port}/health" >/dev/null
    status="$(curl -s -o /dev/null -w '%{http_code}' -H 'Host: admin.ecoright.net' "http://127.0.0.1:${web_port}/admin/")"
    [ "$status" = 200 ] || { printf 'Admin hostname /admin/ expected 200; got %s\n' "$status" >&2; exit 1; }
    status="$(curl -s -o /dev/null -w '%{http_code}' -H 'Host: admin.ecoright.net' "http://127.0.0.1:${web_port}/api/admin/rules")"
    [ "$status" = 401 ] || { printf 'Admin hostname /api/admin/rules expected 401; got %s\n' "$status" >&2; exit 1; }
  fi
fi
printf '%s\n' 'PASS: Docker VPS deployment checks'

#!/usr/bin/env bash
# Encrypted, consistent app backup. The recipient's private key must stay off this VPS.
set -euo pipefail
DIR="$(cd -- "$(dirname -- "$0")" && pwd)"
cd "$DIR"
usage() { printf '%s\n' '用法：sudo ./deploy/vps_docker/backup.sh --age-recipient age1...' '短暂停止 API，将 .env、.api.env、data 和 downloads 加密归档到本地 backups/。'; }
case "${1:-}" in
  -h|--help) usage; exit 0 ;;
  --age-recipient) ;;
  *) usage >&2; exit 2 ;;
esac
[ "$#" -eq 2 ] || { usage >&2; exit 2; }
RECIPIENT="$2"
[ "$(id -u)" -eq 0 ] || { printf '%s\n' '请以 root 运行备份脚本。' >&2; exit 1; }
command -v age >/dev/null 2>&1 || { printf '%s\n' '缺少 age；请从可信来源安装后再备份。' >&2; exit 1; }
[ -f .env ] && [ -f .api.env ] && [ -d data ] && [ -d downloads ] || { printf '%s\n' '部署配置或持久化目录不完整。' >&2; exit 1; }
# Share deploy/cleanup's lock: the temporarily stopped API is not an obsolete container.
install -d -m 0700 .state
exec 9>.state/deploy.lock
flock -n 9 || { printf '%s\n' '已有部署、备份或清理操作正在运行。' >&2; exit 1; }
install -d -o root -g root -m 0700 backups
umask 077
DC=(docker compose --env-file .env -f compose.yml)
was_running=0
if "${DC[@]}" ps --status running --services api | grep -qx api; then was_running=1; fi
partial="backups/ecoright-$(date -u +%Y%m%dT%H%M%SZ)-$$.tar.gz.age.partial"
final="${partial%.partial}"
finish() {
  status=$?
  trap - EXIT INT TERM
  rm -f -- "$partial"
  if [ "$was_running" -eq 1 ]; then
    "${DC[@]}" start api >/dev/null || { printf '%s\n' '备份后 API 未能恢复；请立即检查容器状态。' >&2; status=1; }
  fi
  exit "$status"
}
trap finish EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
if [ "$was_running" -eq 1 ]; then
  printf '%s\n' '短暂停止 API 以避免写入期间归档。'
  "${DC[@]}" stop api
fi
# Stream directly into age to avoid leaving an unencrypted archive on disk.
tar -czf - -C "$DIR" .env .api.env compose.yml Dockerfile Dockerfile.dockerignore nginx.conf data downloads | age -r "$RECIPIENT" > "$partial"
test -s "$partial"
mv -- "$partial" "$final"
printf '加密备份完成：%s\n' "$DIR/$final"
printf '%s\n' '请尽快复制到异地；本地备份不防 VPS 故障或服务商读取。备份含 API 密钥、用户数据与令牌。'

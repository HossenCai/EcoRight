#!/usr/bin/env bash
# Consistent local backup: stop API briefly; archive data plus secret config.
set -euo pipefail
source "$(dirname "$0")/common.sh"
case "${1:-}" in
    -h|--help) printf '%s\n' '用法：sudo ./deploy/vps/backup.sh' '短暂停止 API，备份数据和密钥配置到 /var/backups/ecoright，然后恢复原运行状态。'; exit 0 ;;
    '') ;;
    *) die "未知参数：$1" ;;
esac
[ "$#" -le 1 ] || die "不接受额外参数。"
require_root
require_installed
lock_deployment
install -d -o root -g root -m 0700 /var/backups/ecoright
umask 077
archive="$(mktemp /var/backups/ecoright/ecoright-$(date -u +%Y%m%dT%H%M%SZ)-XXXXXX.tar.gz.partial)"
restart=0
finish_backup() {
    local status=$?
    trap - EXIT
    if [ "$restart" -eq 1 ]; then
        systemctl start "$UNIT" || { printf '备份后服务恢复失败，请立即检查。\n' >&2; status=1; }
    fi
    [ "$status" -eq 0 ] || printf '备份未完成；请检查 %s（可能是未完成归档）。\n' "$archive" >&2
    exit "$status"
}
trap finish_backup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
if systemctl is-active --quiet "$UNIT"; then
    restart=1
    say "短暂停止 API 以保证数据一致性"
    systemctl stop "$UNIT"
fi
tar -czf "$archive" -C / var/lib/ecoright etc/ecoright \
    etc/nginx/sites-available/ecoright etc/systemd/system/ecoright.service
tar -tzf "$archive" >/dev/null
final="${archive%.partial}"
mv -- "$archive" "$final"
archive="$final"
say "备份完成：$final"
printf '%s\n' '归档包含真实照片、会话和 API 密钥，仅 root 可读；请加密后复制到 VPS 之外。' \
    '备份不包含二进制版本、下载 APK、其他站点、TLS 私钥和 systemd drop-in；需要时分别备份。'

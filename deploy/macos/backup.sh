#!/bin/bash
# Quiesce the API while archiving the entire data tree, including events and
# admin settings. Resume it only if this script stopped a running API.
set -euo pipefail
source "$(dirname "$0")/common.sh"
require_docker
require_config
cd "$DEPLOY_DIR"
[ -d data ] || die "data/ 不存在，尚未部署过。"
umask 077
mkdir -p backups
archive="backups/ecoright-data-$(date +%Y%m%d-%H%M%S)-$$.tar.gz"
resume=0
cleanup() {
    if [ "$resume" -eq 1 ]; then
        compose start api
    fi
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
if compose ps --status running --services | grep -qx api; then
    say "短暂停止 API，保证备份期间没有新的写入"
    resume=1
    compose stop api
fi
tar -czf "$archive" data
say "已备份：$DEPLOY_DIR/$archive"
printf '%s\n' '请复制到另一块磁盘。该归档含用户图片与配置数据；.env 请另行安全保存。'

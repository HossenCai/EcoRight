#!/usr/bin/env bash
# Switch to the retained previous runtime; never rolls back user data/config.
set -euo pipefail
source "$(dirname "$0")/common.sh"
case "${1:-}" in
    -h|--help) printf '%s\n' '用法：sudo ./deploy/vps/rollback.sh' '恢复 previous 版本并验证；数据和配置不回滚，失败时尝试恢复当前版本。'; exit 0 ;;
    '') ;;
    *) die "未知参数：$1" ;;
esac
[ "$#" -le 1 ] || die "不接受额外参数。"
require_root
require_installed
lock_deployment
previous="$(release_target "$INSTALL_ROOT/previous")"
[ -n "$previous" ] || die "没有 previous 版本可回滚。"
activate_release "$previous"

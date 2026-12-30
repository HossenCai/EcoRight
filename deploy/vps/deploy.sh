#!/usr/bin/env bash
# Install a runtime bundle, atomically switch current, restart and verify.
set -euo pipefail
source "$(dirname "$0")/common.sh"
BUNDLE="$DEPLOY_DIR/app/current"
while [ "$#" -gt 0 ]; do
    case "$1" in
        --bundle) [ "$#" -ge 2 ] || die "--bundle 缺少路径。"; BUNDLE="$2"; shift 2 ;;
        -h|--help) printf '%s\n' '用法：sudo ./deploy/vps/deploy.sh [--bundle /path/to/bundle]' '先以普通用户运行 build-binary.sh；默认安装 app/current，不在 root 下编译。'; exit 0 ;;
        *) die "未知参数：$1" ;;
    esac
done
require_root
require_installed
lock_deployment
if [ -n "$(ss -H -ltn 'sport = :3006')" ] && ! systemctl is-active --quiet "$UNIT"; then
    die "3006 已有监听，但不属于正在运行的 ecoright.service；请人工检查，未停止任何进程。"
fi
BUNDLE="$(realpath -e "$BUNDLE")"
[ -d "$BUNDLE" ] || die "缺少运行包；请先运行 build-binary.sh。"
[ -z "$(find "$BUNDLE" -type l -print -quit)" ] || die "运行包不能包含符号链接。"
for path in ecoright-api rules web/admin web/assets web/site web/index.html web/privacy.html; do
    [ -e "$BUNDLE/$path" ] || die "运行包缺少 $path。"
done
[ -f "$BUNDLE/ecoright-api" ] && [ -x "$BUNDLE/ecoright-api" ] || die "后端不是可执行文件。"
for directory in rules web/admin web/assets web/site; do
    [ -d "$BUNDLE/$directory" ] || die "$directory 不是目录。"
done
# Match the host architecture without executing the new binary as root.
case "$(uname -m)" in
    x86_64) file "$BUNDLE/ecoright-api" | grep -q 'ELF 64-bit.*x86-64' || die "需要 x86_64 Linux ELF。" ;;
    aarch64) file "$BUNDLE/ecoright-api" | grep -q 'ELF 64-bit.*ARM aarch64' || die "需要 aarch64 Linux ELF。" ;;
esac
release_target "$INSTALL_ROOT/current" >/dev/null
release_target "$INSTALL_ROOT/previous" >/dev/null
# Copy before touching the live pointer. A build or copy failure leaves the
# current process untouched; retained previous releases make rollback possible.
release="$(mktemp -d "$RELEASES_DIR/$(date -u +%Y%m%dT%H%M%SZ)-XXXXXX")"
install -m 0755 "$BUNDLE/ecoright-api" "$release/ecoright-api"
cp -R "$BUNDLE/rules" "$BUNDLE/web" "$release/"
chown -R root:root "$release"
find "$release" -type d -exec chmod 0755 {} +
find "$release" -type f -exec chmod 0644 {} +
chmod 0755 "$release/ecoright-api"
install -d -o root -g root -m 0755 "$INSTALL_ROOT/downloads"
say "切换到新版本（持久化数据与配置保持不变）"
activate_release "$release"
printf '%s\n' '用户端：127.0.0.1:8086（SSH / HTTPS 隧道访问，默认不公开）' \
    '后台：http://127.0.0.1:3006/admin/（请使用 SSH 转发）' \
    '旧版本未自动删除；清理与回滚请见 README。'

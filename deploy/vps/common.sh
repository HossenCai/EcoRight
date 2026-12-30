#!/usr/bin/env bash
# Shared helpers for the native Ubuntu VPS deployment (not Docker).
set -euo pipefail
DEPLOY_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
INSTALL_ROOT=/opt/ecoright
RELEASES_DIR="$INSTALL_ROOT/releases"
CONFIG_FILE=/etc/ecoright/ecoright.env
DATA_DIR=/var/lib/ecoright
UNIT=ecoright.service

say() { printf '\n==> %s\n' "$*"; }
die() { printf '错误：%s\n' "$*" >&2; exit 1; }
require_linux() {
    [ "$(uname -s)" = Linux ] || die "本目录需要 Linux；macOS 请使用 deploy/macos。"
    case "$(uname -m)" in x86_64|aarch64) ;; *) die "只支持 x86_64 / aarch64 Linux。" ;; esac
}
require_root() {
    require_linux
    [ "$(id -u)" -eq 0 ] || die "请使用 sudo 运行此命令。"
}
require_ubuntu() {
    require_root
    # shellcheck disable=SC1091
    . /etc/os-release
    [ "${ID:-}" = ubuntu ] && [ "${VERSION_ID:-}" = 24.04 ] \
        || die "自动安装脚本仅支持 Ubuntu Server 24.04 LTS。"
    [ -d /run/systemd/system ] || die "需要以 systemd 启动的完整 VPS，不支持普通 Docker 容器。"
}
lock_deployment() {
    exec 9>/run/lock/ecoright-deploy.lock
    flock -n 9 || die "另一个部署、回滚或备份任务正在运行。"
}
require_installed() {
    [ -f "$CONFIG_FILE" ] && [ -f /etc/systemd/system/ecoright.service ] \
        || die "请先运行 deploy/vps/install.sh。"
    [ -d "$RELEASES_DIR" ] || die "缺少 $RELEASES_DIR。"
}
release_target() {
    local link="$1" target
    if [ ! -e "$link" ] && [ ! -L "$link" ]; then return 0; fi
    [ -L "$link" ] || die "$link 不是本方案管理的符号链接，拒绝覆盖。"
    target="$(readlink -f "$link")"
    validate_release "$target"
    printf '%s\n' "$target"
}
validate_release() {
    local target="$1"
    case "$target" in "$RELEASES_DIR"/*) ;; *) die "版本目录不在 $RELEASES_DIR 中。" ;; esac
    [ "$(dirname "$target")" = "$RELEASES_DIR" ] && [ -d "$target" ] && [ ! -L "$target" ] \
        && [ -x "$target/ecoright-api" ] || die "无效版本目录：$target"
}
set_release_link() {
    local name="$1" target="$2" temporary
    temporary="$INSTALL_ROOT/.${name}.$$"
    ln -s -- "$target" "$temporary"
    mv -Tf -- "$temporary" "$INSTALL_ROOT/$name"
}
activate_release() {
    local target="$1"
    # EXIT runs after this function's locals have unwound on errexit. Keep the
    # recovery state in namespaced globals so the handler can still use it.
    ACTIVATE_SWITCHED=0
    ACTIVATE_COMMITTED=0
    ACTIVATE_OLD="$(release_target "$INSTALL_ROOT/current")"
    validate_release "$target"
    # Validate both pointers before changing either of them.
    release_target "$INSTALL_ROOT/previous" >/dev/null
    nginx -t

    # Roll back even on an interrupted first deployment. Data and config are
    # never removed or rolled back; failed releases remain available for inspection.
    finish_activation() {
        local status=$?
        trap - EXIT
        if [ "$ACTIVATE_SWITCHED" -eq 1 ] && [ "$ACTIVATE_COMMITTED" -eq 0 ]; then
            printf '\n部署未完成，恢复原版本；请检查 journalctl -u ecoright.service。\n' >&2
            if [ -n "$ACTIVATE_OLD" ]; then
                set_release_link current "$ACTIVATE_OLD" && systemctl reset-failed "$UNIT" && systemctl restart "$UNIT" \
                    || printf '自动恢复失败，请手动检查 current 与服务状态。\n' >&2
            else
                systemctl stop "$UNIT" || true
                rm -f -- "$INSTALL_ROOT/current"
            fi
        fi
        exit "$status"
    }
    trap finish_activation EXIT
    trap 'exit 130' INT
    trap 'exit 143' TERM
    ACTIVATE_SWITCHED=1
    set_release_link current "$target"
    systemctl reset-failed "$UNIT"
    systemctl restart "$UNIT"
    local ready=0
    for _ in {1..60}; do
        if systemctl is-active --quiet "$UNIT" \
            && curl --noproxy '*' -fsS --max-time 2 http://127.0.0.1:3006/health >/dev/null; then
            ready=1
            break
        fi
        sleep 1
    done
    [ "$ready" -eq 1 ] || die "后端未通过健康检查。"
    systemctl enable --now nginx
    systemctl reload nginx
    "$DEPLOY_DIR/check.sh"
    if [ -n "$ACTIVATE_OLD" ] && [ "$ACTIVATE_OLD" != "$target" ]; then set_release_link previous "$ACTIVATE_OLD"; fi
    systemctl enable "$UNIT"
    ACTIVATE_COMMITTED=1
    trap - EXIT INT TERM
    say "版本已生效：$target"
}

#!/usr/bin/env bash
# Build on the VPS as an ordinary user; output is a self-contained runtime bundle.
set -euo pipefail
source "$(dirname "$0")/common.sh"
case "${1:-}" in
    -h|--help) printf '%s\n' '用法：./deploy/vps/build-binary.sh' '普通用户构建；CARGO_BUILD_JOBS 默认 1，生成 deploy/vps/app/current 运行包。'; exit 0 ;;
    '') ;;
    *) die "未知参数：$1" ;;
esac
[ "$#" -le 1 ] || die "不接受额外参数。"
require_linux
[ "$(id -u)" -ne 0 ] || die "不要 sudo 编译；请用普通用户安装并运行 Cargo。"
ROOT="$(cd "$DEPLOY_DIR/../.." && pwd)"
command -v python3 >/dev/null || die "请先安装 Python 3.9+ 以检查源码版本。"
python3 -B "$ROOT/scripts/project-version.py" check
command -v cargo >/dev/null || {
    [ ! -x "${CARGO_HOME:-$HOME/.cargo}/bin/cargo" ] || export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"
}
command -v cargo >/dev/null || die "请先按 README 安装 Rust 1.88+。"
JOBS="${CARGO_BUILD_JOBS:-1}"
[[ "$JOBS" =~ ^[1-9][0-9]*$ ]] || die "CARGO_BUILD_JOBS 必须为正整数。"
# Cargo target overrides would put the artifact somewhere else or build for
# another architecture. This script intentionally builds for the current host.
[ -z "${CARGO_BUILD_TARGET:-}" ] || die "请取消 CARGO_BUILD_TARGET；运行包必须匹配当前 VPS。"
mkdir -p "$DEPLOY_DIR/.cache/target" "$DEPLOY_DIR/app"
exec 8>"$DEPLOY_DIR/.cache/build.lock"
flock -n 8 || die "另一个 VPS 构建正在运行。"
export CARGO_TARGET_DIR="$DEPLOY_DIR/.cache/target"
say "本机构建 release（jobs=$JOBS）；1 GB 主机建议事先配置 swap"
free -h
# Do not stop the running service or delete its files if the build fails.
(cd "$ROOT" && cargo build --locked --release -p ecoright-api -j "$JOBS")
bundle="$(mktemp -d "$DEPLOY_DIR/app/$(date -u +%Y%m%dT%H%M%SZ)-XXXXXX")"
install -m 0755 "$CARGO_TARGET_DIR/release/ecoright-api" "$bundle/ecoright-api"
if command -v strip >/dev/null; then strip "$bundle/ecoright-api"; fi
cp -R "$ROOT/rules" "$bundle/rules"
mkdir "$bundle/web"
for asset in admin assets site; do cp -R "$ROOT/web/$asset" "$bundle/web/$asset"; done
cp "$ROOT/web/index.html" "$ROOT/web/privacy.html" "$bundle/web/"
# Root deploy verifies this whitelist again. No secrets, uploads, dataset or
# build tools are included in the runtime bundle.
if [ -n "$(find "$bundle" -type l -print -quit)" ]; then
    die "运行包中有符号链接，拒绝发布；请检查 $bundle。"
fi
(cd "$bundle" && sha256sum ecoright-api > SHA256SUMS)
if [ -e "$DEPLOY_DIR/app/current" ] && [ ! -L "$DEPLOY_DIR/app/current" ]; then
    die "app/current 不是符号链接，未覆盖。"
fi
ln -s "$(basename "$bundle")" "$DEPLOY_DIR/app/.current.$$"
mv -Tf "$DEPLOY_DIR/app/.current.$$" "$DEPLOY_DIR/app/current"
say "构建完成：$bundle"
printf '%s\n' '下一步：sudo ./deploy/vps/deploy.sh' \
    '服务验证成功后可用 cargo clean --manifest-path Cargo.toml --target-dir deploy/vps/.cache/target 清理构建缓存。'

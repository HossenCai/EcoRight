#!/usr/bin/env bash
# Build the aarch64 Linux binary inside a Rust container.
#
# The compiler runs natively on the Pi, so this is a plain `cargo build`; the
# Docker image used for deployment is not touched. The Cargo registry and
# target directory are cached under .cache/ so later builds only recompile
# what changed.
set -euo pipefail
cd "$(dirname "$0")"

ROOT="$(cd ../.. && pwd)"
RUST_IMAGE="${RUST_IMAGE:-rust:1.99-bookworm}"
JOBS="${CARGO_BUILD_JOBS:-3}"

say() { printf '\n\033[1;32m==> %s\033[0m\n' "$*"; }
die() { printf '\033[1;31m[x] %s\033[0m\n' "$*" >&2; exit 1; }

command -v docker >/dev/null 2>&1 || die "未安装 Docker，请先运行 ./deploy/pi/install.sh"
docker info >/dev/null 2>&1 || die "当前用户无法访问 Docker（见 install.sh 的提示）"

mkdir -p .cache/target .cache/cargo app

say "编译 ecoright-api（$RUST_IMAGE，jobs=$JOBS）"
echo "    首次构建需要下载依赖并编译全部 crate，约 10–20 分钟。"

start=$(date +%s)
docker run --rm \
    --user "$(id -u):$(id -g)" \
    -e HOME=/tmp \
    -e CARGO_HOME=/src/deploy/pi/.cache/cargo \
    -e CARGO_TARGET_DIR=/src/deploy/pi/.cache/target \
    -e CARGO_BUILD_JOBS="$JOBS" \
    -v "$ROOT":/src \
    -w /src \
    "$RUST_IMAGE" \
    cargo build --locked --release -p ecoright-api

cp -f .cache/target/release/ecoright-api app/ecoright-api
chmod 0755 app/ecoright-api

elapsed=$(( $(date +%s) - start ))
say "编译完成（${elapsed}s）：$(pwd)/app/ecoright-api"

if command -v file >/dev/null 2>&1; then
    file app/ecoright-api
fi

case "$(uname -m)" in
    aarch64|arm64)
        if command -v file >/dev/null 2>&1 && ! file app/ecoright-api | grep -q 'ARM aarch64'; then
            die "编译产物不是 ARM64，无法在 Pi 上运行。请确认系统是 64 位 Raspberry Pi OS。"
        fi
        ;;
    *)
        printf '\033[1;33m[!] 当前主机不是 aarch64，产物只能在同类主机上运行；Pi 部署请在 Pi 上执行本脚本。\033[0m\n'
        ;;
esac

#!/bin/bash
# Prepare an existing macOS Docker runtime. Never installs Linux packages,
# modifies Docker settings, upgrades Desktop or overwrites an existing .env.
set -euo pipefail
source "$(dirname "$0")/common.sh"
require_macos
require_docker
[ "$(id -u)" -ne 0 ] || die "请以普通用户运行，不要 sudo。"
cd "$DEPLOY_DIR"
umask 077
mkdir -p data/uploads data/dataset data/settings data/events

if [ ! -f .env ]; then
    token="$(openssl rand -hex 24)"
    awk -v token="$token" -v uid="$(id -u)" -v gid="$(id -g)" '
        /^ADMIN_TOKEN=/ { print "ADMIN_TOKEN=" token; next }
        /^ECORIGHT_UID=/ { print "ECORIGHT_UID=" uid; next }
        /^ECORIGHT_GID=/ { print "ECORIGHT_GID=" gid; next }
        { print }
    ' .env.example > .env
    say "已创建 deploy/macos/.env：随机管理令牌、本机 UID/GID、mock 离线模式。"
else
    say "deploy/macos/.env 已存在，保留原配置。"
fi
chmod 600 .env
require_config
say "环境检查通过：macOS $(sw_vers -productVersion) / $(uname -m)"
printf '%s\n' \
    '下一步：./deploy/macos/deploy.sh（首次会在 Linux 容器内编译 Rust）' \
    '真实图片分类：编辑 deploy/macos/.env 的 LLM 配置，再运行 deploy.sh。' \
    '数据目录：deploy/macos/data/；根目录 .env 和树莓派数据不受影响。'

#!/usr/bin/env bash
# Install native runtime prerequisites; does not install Rust or create swap.
set -euo pipefail
source "$(dirname "$0")/common.sh"
case "${1:-}" in
    -h|--help) printf '%s\n' '用法：sudo ./deploy/vps/install.sh' '安装 Ubuntu 24.04 依赖、服务用户、配置和 systemd/nginx 模板；不启动 EcoRight，不改防火墙/TLS/swap。'; exit 0 ;;
    '') ;;
    *) die "未知参数：$1" ;;
esac
[ "$#" -le 1 ] || die "不接受额外参数。"
require_ubuntu
lock_deployment

# Never replace an existing operator-maintained site or unit. On upgrades,
# compare the source templates with the installed files and apply deliberately.
if [ -e "$INSTALL_ROOT" ] && [ ! -d "$RELEASES_DIR" ]; then
    die "$INSTALL_ROOT 已存在但不是本方案的安装目录，请先人工检查。"
fi
for path in /etc/systemd/system/ecoright.service /etc/nginx/sites-available/ecoright "$CONFIG_FILE"; do
    [ ! -L "$path" ] || die "$path 是符号链接，请人工确认后再安装。"
done
say "安装 nginx、编译依赖与运行工具（不安装 Docker）"
apt-get update
DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    nginx build-essential pkg-config ca-certificates curl git rsync openssl \
    xz-utils file binutils util-linux iproute2 tar gzip
if ! getent passwd ecoright >/dev/null; then
    useradd --system --user-group --home-dir /var/lib/ecoright --no-create-home \
        --shell /usr/sbin/nologin ecoright
else
    [ "$(id -u ecoright)" -ne 0 ] && [ "$(getent passwd ecoright | cut -d: -f7)" = /usr/sbin/nologin ] \
        || die "已存在的 ecoright 用户不是预期的服务用户，请人工检查。"
fi
install -d -o root -g root -m 0755 "$INSTALL_ROOT" "$RELEASES_DIR"
install -d -o root -g root -m 0700 /etc/ecoright /var/backups/ecoright
install -d -o ecoright -g ecoright -m 0700 "$DATA_DIR"
for directory in uploads dataset settings events; do
    install -d -o ecoright -g ecoright -m 0700 "$DATA_DIR/$directory"
done
if [ ! -e "$CONFIG_FILE" ]; then
    token="$(openssl rand -hex 24)"
    umask 077
    # Do not source either the template or the secret configuration as shell code.
    while IFS= read -r line || [ -n "$line" ]; do
        if [[ "$line" == ADMIN_TOKEN=* ]]; then printf 'ADMIN_TOKEN=%s\n' "$token";
        else printf '%s\n' "$line"; fi
    done < "$DEPLOY_DIR/.env.example" > "$CONFIG_FILE"
    chmod 0600 "$CONFIG_FILE"
    say "已生成 $CONFIG_FILE 和随机管理令牌（未打印）"
else
    say "保留已有 $CONFIG_FILE"
fi
if [ ! -e /etc/systemd/system/ecoright.service ]; then
    install -m 0644 "$DEPLOY_DIR/ecoright.service" /etc/systemd/system/ecoright.service
else
    say "保留已有 systemd unit；更新模板时请人工对比"
fi
if [ ! -e /etc/nginx/sites-available/ecoright ]; then
    install -m 0644 "$DEPLOY_DIR/nginx.conf" /etc/nginx/sites-available/ecoright
else
    say "保留已有 nginx 站点（包括端口、域名和 TLS 修改）"
fi
if [ -e /etc/nginx/sites-enabled/ecoright ] || [ -L /etc/nginx/sites-enabled/ecoright ]; then
    [ "$(readlink -f /etc/nginx/sites-enabled/ecoright)" = /etc/nginx/sites-available/ecoright ] \
        || die "sites-enabled/ecoright 已指向其他配置，未覆盖。"
else
    ln -s /etc/nginx/sites-available/ecoright /etc/nginx/sites-enabled/ecoright
fi
# Do not delete Ubuntu's default site or touch any other project's site.
nginx -t
systemctl daemon-reload
say "基础环境已就绪；未启动 EcoRight，也未应用 nginx reload"
printf '%s\n' \
    '下一步：普通用户安装 Rust 1.88+，运行 ./deploy/vps/build-binary.sh。' \
    '编辑 /etc/ecoright/ecoright.env 配置远程模型，再运行 sudo ./deploy/vps/deploy.sh。' \
    'nginx 安装包可能启动其默认站点；脚本不修改 UFW/云防火墙，请按 README 检查公网入口。'

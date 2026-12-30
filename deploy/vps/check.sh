#!/usr/bin/env bash
# Read-only checks. Safe to rerun after an update or nginx/TLS configuration edit.
set -euo pipefail
source "$(dirname "$0")/common.sh"
case "${1:-}" in
    -h|--help) printf '%s\n' '用法：sudo ./deploy/vps/check.sh' '验证后端健康、匿名管理鉴权、前端代理与路由隔离；不调用模型、不写用户数据。'; exit 0 ;;
    '') ;;
    *) die "未知参数：$1" ;;
esac
[ "$#" -le 1 ] || die "不接受额外参数。"
require_root
require_installed
systemctl is-active --quiet "$UNIT" || die "后端未运行。"
nginx -t
expect_status() {
    local expected="$1" url="$2" actual
    actual="$(curl --noproxy '*' -sS --max-time 10 -o /dev/null -w '%{http_code}' "$url")"
    [ "$actual" = "$expected" ] || die "$url 返回 $actual，预期 $expected。"
    printf '  PASS %s -> %s\n' "$url" "$actual"
}
expect_status 200 http://127.0.0.1:3006/health
expect_status 200 http://127.0.0.1:3006/admin/
expect_status 401 http://127.0.0.1:3006/api/admin/system
expect_status 404 http://127.0.0.1:3006/
for path in / /health /privacy /nginx-health; do expect_status 200 "http://127.0.0.1:8086$path"; done
# Test a lightweight consumer endpoint; do not generate scans or LLM requests.
expect_status 200 'http://127.0.0.1:8086/api/rules?item=can'
for path in /admin /admin/ /api/admin /api/admin/system /api/evaluate/jobs /uploads/metadata.json /.env /site/index.html; do
    expect_status 404 "http://127.0.0.1:8086$path"
done
page="$(curl --noproxy '*' -fsS --max-time 10 http://127.0.0.1:8086/)"
[[ "$page" == *'<meta name="ecoright-api-mode" content="same-origin">'* ]] \
    || die "前端未启用同源 API 代理标记。"
# The site must actually serve the configured marketing root, not the App.
expected="$(sha256sum "$INSTALL_ROOT/current/web/site/index.html" | cut -d' ' -f1)"
actual="$(curl --noproxy '*' -fsS --max-time 10 -H "Host: ${CHECK_SITE_HOST:-ecoright.net}" http://127.0.0.1:8086/ | sha256sum | cut -d' ' -f1)"
[ "$actual" = "$expected" ] || die "官网 Host 分流异常；自定义域名时请设置 CHECK_SITE_HOST。"
# API must not accidentally become a public listener via an environment override.
listeners="$(ss -H -ltn 'sport = :3006')"
[ -n "$listeners" ] || die "未找到后端监听端口。"
while read -r _ _ _ local_address _; do
    [ "$local_address" = 127.0.0.1:3006 ] || die "后端端口出现非预期监听：$local_address"
done <<< "$listeners"
say "检查通过（不包含公网 DNS、TLS、真实模型与浏览器交互验证）"

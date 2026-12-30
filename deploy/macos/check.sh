#!/bin/bash
# Read-only checks of the container routing and public/admin separation.
set -euo pipefail
source "$(dirname "$0")/common.sh"
require_docker
require_config

expect_status() {
    local expected="$1" url="$2" actual
    actual="$(compose exec -T api curl -sS --max-time 10 -o /dev/null -w '%{http_code}' "$url")"
    [ "$actual" = "$expected" ] || die "$url 返回 $actual，预期 $expected。"
    printf '  PASS %s -> %s\n' "$url" "$actual"
}

say "验证健康、用户端路由与管理端隔离"
expect_status 200 http://127.0.0.1:3006/health
expect_status 200 http://127.0.0.1:3006/admin/
expect_status 401 http://127.0.0.1:3006/api/admin/system
expect_status 404 http://127.0.0.1:3006/
expect_status 200 http://web/
expect_status 200 http://web/health
expect_status 200 http://web/privacy
expect_status 200 'http://web/api/rules?item=aluminium%20can'
for path in /admin /admin/ /api/admin /api/admin/system /api/evaluate/jobs /uploads/metadata.json; do
    expect_status 404 "http://web$path"
done

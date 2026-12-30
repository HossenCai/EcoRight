#!/usr/bin/env bash
# Deploy or update EcoRight on the Raspberry Pi.
#
#   ./deploy.sh                 reuse the current binary; restage web/rules and restart
#   ./deploy.sh --build         recompile the backend first (only the binary changes,
#                               the Docker image is never rebuilt)
#   ./deploy.sh --reset-rules   back up data/settings/rules.json first, so the
#                               bundled rules/*.md are the seed again
set -euo pipefail
cd "$(dirname "$0")"

ROOT="$(cd ../.. && pwd)"
BUILD=0
RESET_RULES=0

for arg in "$@"; do
    case "$arg" in
        --build|-b)       BUILD=1 ;;
        --reset-rules|-r) RESET_RULES=1 ;;
        -h|--help)        sed -n '2,8p' "$0"; exit 0 ;;
        *)                echo "未知参数: $arg" >&2; exit 2 ;;
    esac
done

say()  { printf '\n\033[1;32m==> %s\033[0m\n' "$*"; }
die()  { printf '\033[1;31m[x] %s\033[0m\n' "$*" >&2; exit 1; }

env_value() {
    awk -F= -v k="$1" '$1 == k { sub(/^[^=]*=/, ""); print; exit }' .env 2>/dev/null
}

[ -f .env ] || die "缺少 .env。请先运行 ./install.sh，或复制 .env.example 为 .env 并填写配置。"
command -v docker >/dev/null 2>&1 || die "未安装 Docker，请先运行 ./install.sh"
docker info >/dev/null 2>&1 || die "当前用户无法访问 Docker（见 install.sh 的提示）"
docker compose version >/dev/null 2>&1 || die "缺少 Docker Compose v2"

mkdir -p data/uploads data/dataset data/settings
[ -w data ] || die "data/ 不可写（可能属于 root）。请执行：sudo chown -R $(id -u):$(id -g) data"

WEB_PORT="$(env_value WEB_PORT)"; WEB_PORT="${WEB_PORT:-8086}"
API_PORT="$(env_value API_PORT)"; API_PORT="${API_PORT:-3006}"

# ---- 1. Application binary ------------------------------------------------
if [ "$BUILD" -eq 1 ] || [ ! -x app/ecoright-api ]; then
    ./build-binary.sh
else
    say "复用已有二进制 app/ecoright-api（需要重新编译时加 --build）"
fi

# ---- 2. Rules and web assets (staged, not baked into the image) -----------
say "同步 rules/ 与 web/"
mkdir -p app data/uploads data/dataset data/settings
rm -rf app/rules app/web
cp -a "$ROOT/rules" app/rules
cp -a "$ROOT/web" app/web

# APK downloads for ecoright.net. The APK is not committed, so it survives
# redeploys: copy whatever is in ./downloads, keep anything already staged.
mkdir -p app/downloads
if [ -d "$ROOT/downloads" ] && [ -n "$(ls -A "$ROOT/downloads" 2>/dev/null)" ]; then
    cp -a "$ROOT/downloads/." app/downloads/
fi
printf '%s\n' '官网下载入口由 web/site/assets/releases.json 启用；上传经过核验的版本化 APK/IPA 后再更新配置。'

# ---- 2b. Optional: drop the admin rule store ------------------------------
# data/settings/rules.json shadows rules/*.md once it exists. Keep it unless the
# operator explicitly asks to go back to the bundled seed; move, never delete.
if [ "$RESET_RULES" -eq 1 ] && [ -f data/settings/rules.json ]; then
    backup="data/settings/rules.json.bak-$(date +%Y%m%d-%H%M%S)"
    mv data/settings/rules.json "$backup"
    say "已停用后台规则存储（备份在 $backup），将以 rules/*.md 作为规则来源"
elif [ "$RESET_RULES" -eq 1 ]; then
    say "--reset-rules：没有 data/settings/rules.json，本来就用 rules/*.md"
fi

# ---- 3. Runtime image (build once, never for code changes) ----------------
if ! docker image inspect ecoright-api-runtime:1 >/dev/null 2>&1; then
    say "运行时镜像不存在，构建一次"
    docker compose build api
fi

# ---- 4. Start / restart ---------------------------------------------------
say "启动服务"
# A changed binary or staged asset is a bind mount, not a compose config
# change, so the containers must be recreated to see the new files.
docker compose up -d --remove-orphans --force-recreate

# ---- 5. Health check ------------------------------------------------------
say "等待服务就绪"
ready=0
for _ in $(seq 1 60); do
    if docker compose exec -T api curl -fsS http://127.0.0.1:3006/health >/dev/null 2>&1; then
        ready=1
        break
    fi
    sleep 1
done

if [ "$ready" -ne 1 ]; then
    echo
    docker compose logs --tail 40 api
    die "服务未通过健康检查，请查看上面的日志"
fi

# ---- 5b. Which rule set is live -------------------------------------------
# The markdown in rules/ is the seed. The first admin save writes
# data/settings/rules.json, and from then on that file is authoritative —
# rules/*.md is no longer read. Say which one is in effect, so a store left
# over from an earlier rule set cannot silently shadow the bundled rules.
rule_line="$(docker compose logs api 2>/dev/null | grep 'Rule engine loaded' | tail -1 || true)"
if [ -n "$rule_line" ]; then
    rule_count="$(printf '%s\n' "$rule_line" | grep -o 'rules=[0-9]*' | head -1 | cut -d= -f2)"
    rule_source="$(printf '%s\n' "$rule_line" | grep -o 'source=[^ ]*' | head -1 | cut -d= -f2 | tr -d '"')"
    say "规则集：${rule_count:-?} 条，来源 ${rule_source:-未知}"
    if [ "$rule_source" = "store" ]; then
        printf '\033[1;33m[!] data/settings/rules.json 正在覆盖 rules/*.md（在后台保存过一次就会生成）\033[0m\n'
        printf '    要回到仓库里的规则文件：\n'
        printf '      mv data/settings/rules.json data/settings/rules.json.bak\n'
        printf '      docker compose restart api\n'
    fi
else
    printf '\033[1;33m[!] 日志里没有找到 "Rule engine loaded"，无法确认规则来源\033[0m\n'
fi

# `hostname -I` is Linux-only; keep the script usable on a laptop too.
IP="$(hostname -I 2>/dev/null | awk '{print $1}' || true)"
IP="${IP:-<树莓派IP>}"
say "部署完成"
cat <<EOF

  用户端 Web : http://${IP}:${WEB_PORT}/
  官网       : http://${IP}:${WEB_PORT}/  （Host: ecoright.net）
  管理后台   : http://${IP}:${API_PORT}/admin/
  健康检查   : http://${IP}:${API_PORT}/health

  查看日志   : docker compose logs -f api
  停止服务   : docker compose down
  备份数据   : ./backup.sh

EOF

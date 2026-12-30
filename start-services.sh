#!/bin/bash
# EcoRight - 启动前后端服务
# 支持自定义IP和端口
#
# 用法:
#   ./start-services.sh [start|stop|status|restart] [frontend_ip] [frontend_port] [backend_ip] [backend_port]
#
# 示例:
#   ./start-services.sh start                    # 默认启动 (localhost:8086, localhost:3006)
#   ./start-services.sh start 0.0.0.0 8086      # 前端绑定所有IP
#   ./start-services.sh start 192.168.1.100 8086  # 前端绑定特定IP
#   ./start-services.sh start "" "" 0.0.0.0 3006  # 后端绑定所有IP

set -e

PROJECT_ROOT="$(cd "$(dirname "$0")" && pwd)"
cd "$PROJECT_ROOT"

echo "=== EcoRight Service Launcher ==="
echo ""

# 颜色定义
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m' # No Color

# 配置参数（可通过命令行参数覆盖）
FRONTEND_IP="${2:-}"
FRONTEND_PORT="${3:-8086}"
BACKEND_IP="${4:-}"
BACKEND_PORT="${5:-3006}"

# 获取本机局域网 IP（兼容 Linux / macOS）
get_host_ip() {
    if command -v hostname >/dev/null 2>&1; then
        local ip
        ip="$(hostname -I 2>/dev/null | awk '{print $1}')"
        if [ -n "$ip" ]; then
            echo "$ip"
            return
        fi
    fi
    if command -v ipconfig >/dev/null 2>&1; then
        ipconfig getifaddr en0 2>/dev/null || ipconfig getifaddr en1 2>/dev/null
    fi
}

# 显示参数
echo -e "${BLUE}配置参数:${NC}"
echo "  前端地址: ${FRONTEND_IP:+http://$FRONTEND_IP:$FRONTEND_PORT}"
echo "  后端地址: ${BACKEND_IP:+http://$BACKEND_IP:$BACKEND_PORT}"
echo ""

# 检查后端是否已在运行
check_backend() {
    if curl -fsS --max-time 2 "http://${BACKEND_IP:-localhost}:$BACKEND_PORT/health" >/dev/null 2>&1; then
        return 0
    else
        return 1
    fi
}

# 检查前端是否已在运行
check_frontend() {
    local check_url
    if [ -n "$FRONTEND_IP" ]; then
        check_url="http://$FRONTEND_IP:$FRONTEND_PORT"
    else
        check_url="http://localhost:$FRONTEND_PORT"
    fi
    if curl -s "$check_url" | grep -q "EcoRight" 2>/dev/null; then
        return 0
    else
        return 1
    fi
}

# 只停止指定端口且工作目录、命令均属于本项目的服务。
stop_service() {
    local port="$1" kind="$2" pid process_dir process_cmd
    if ! command -v lsof >/dev/null 2>&1; then
        echo -e "${RED}错误: 需要 lsof 来确认服务进程${NC}"
        return 1
    fi
    for pid in $(lsof -nP -t -iTCP:"$port" -sTCP:LISTEN 2>/dev/null | sort -u); do
        process_dir="$(lsof -a -p "$pid" -d cwd -Fn 2>/dev/null | grep '^n' | cut -c2-)"
        process_cmd="$(ps -p "$pid" -o command=)"
        if [ "$process_dir" != "$PROJECT_ROOT" ]; then
            echo -e "${RED}错误: 端口 $port 的进程 $pid 不属于当前项目，未停止${NC}"
            return 1
        fi
        case "$kind:$process_cmd" in
            backend:./target/debug/ecoright-api|backend:./target/release/ecoright-api|frontend:*" scripts/serve-web.py $port web "*|frontend:*" -m http.server $port --directory web"*)
                kill "$pid"
                echo "  已停止 $kind (PID: $pid, port: $port)"
                ;;
            *)
                echo -e "${RED}错误: 端口 $port 的进程 $pid 不是预期服务，未停止${NC}"
                return 1
                ;;
        esac
    done
}

# 在停止现有服务前完成工具链检查与构建。
prepare_backend() {
    # 加载环境变量
    if [ -f .env ]; then
        echo "  加载环境变量..."
        set -a
        # shellcheck disable=SC1091
        . ./.env
        set +a
    fi
    
    # rustup 的标准安装不一定在启动此脚本的终端 PATH 中。
    local cargo_dir="${CARGO_HOME:-$HOME/.cargo}/bin"
    if ! command -v cargo >/dev/null 2>&1 && [ -x "$cargo_dir/cargo" ]; then
        export PATH="$cargo_dir:$PATH"
    fi
    if ! command -v cargo >/dev/null 2>&1; then
        echo -e "${RED}错误: 找不到 cargo，请安装 Rust 或将 Cargo 的 bin 目录加入 PATH${NC}" >&2
        return 1
    fi

    # 通过 Cargo 增量构建，避免 restart 继续运行旧的路由代码。
    BACKEND_BIN="./target/release/ecoright-api"
    if [ ! -f "$BACKEND_BIN" ] && [ -f "./target/debug/ecoright-api" ]; then
        BACKEND_BIN="./target/debug/ecoright-api"
        cargo build -p ecoright-api
    else
        cargo build --release -p ecoright-api
    fi
}

# 启动后端
start_backend() {
    local backend_addr="${BACKEND_IP:-${ECORIGHT_BIND:-127.0.0.1}}:$BACKEND_PORT"
    echo -e "${YELLOW}[1/2] 启动后端API服务...${NC}"
    if check_backend; then
        echo -e "${GREEN}✓ 后端API已在运行 (http://localhost:$BACKEND_PORT)${NC}"
        return 0
    fi

    # 设置后端端口与绑定地址
    export ECORIGHT_PORT=$BACKEND_PORT
    export ECORIGHT_BIND="${BACKEND_IP:-${ECORIGHT_BIND:-127.0.0.1}}"
    
    # 启动后端（后台）
    echo "  启动后端服务..."
    nohup "$BACKEND_BIN" > backend.log 2>&1 &
    BACKEND_PID=$!
    
    # 等待后端启动
    echo -n "  等待后端启动"
    for i in {1..30}; do
        sleep 1
        if check_backend; then
            echo -e "\n${GREEN}✓ 后端API已启动 (PID: $BACKEND_PID)${NC}"
            echo "    地址: http://$backend_addr"
            return 0
        fi
        echo -n "."
    done
    
    echo -e "\n${RED}错误: 后端启动超时${NC}"
    exit 1
}

# 启动前端
start_frontend() {
    local bind_address="${FRONTEND_IP:-}"
    if [ -n "$bind_address" ]; then
        bind_address="$bind_address:"
    else
        bind_address=""
    fi
    
    echo -e "${YELLOW}[2/2] 启动前端Web服务...${NC}"
    
    if check_frontend; then
        local display_url
        if [ -n "$FRONTEND_IP" ]; then
            display_url="http://$FRONTEND_IP:$FRONTEND_PORT"
        else
            display_url="http://localhost:$FRONTEND_PORT"
        fi
        echo -e "${GREEN}✓ 前端Web已在运行 ($display_url)${NC}"
        return 0
    fi
    
    # 检查web目录
    if [ ! -f "web/index.html" ]; then
        echo -e "${RED}错误: web/index.html 不存在${NC}"
        exit 1
    fi
    
    # 此服务只允许用户首页和 assets；不能回退到暴露整个 web/ 的 http.server。
    local serve_script="scripts/serve-web.py"
    if [ ! -f "$serve_script" ]; then
        echo -e "${RED}错误: $serve_script 不存在${NC}"
        exit 1
    fi

    # 启动Python HTTP服务器（后台）
    echo "  启动Web服务器..."
    nohup python3 "$serve_script" "$FRONTEND_PORT" web "${FRONTEND_IP:-127.0.0.1}" > frontend.log 2>&1 &
    FRONTEND_PID=$!
    
    # 等待前端启动
    echo -n "  等待前端启动"
    for i in {1..10}; do
        sleep 1
        if check_frontend; then
            local display_url
            if [ -n "$FRONTEND_IP" ]; then
                display_url="http://$FRONTEND_IP:$FRONTEND_PORT"
            else
                local host_ip
                host_ip="$(get_host_ip)"
                display_url="http://${host_ip:-localhost}:$FRONTEND_PORT"
            fi
            echo -e "\n${GREEN}✓ 前端Web已启动 (PID: $FRONTEND_PID)${NC}"
            echo "    地址: $display_url"
            return 0
        fi
        echo -n "."
    done
    
    echo -e "\n${RED}错误: 前端启动超时${NC}"
    exit 1
}

# 显示服务状态
show_status() {
    echo ""
    echo "=== 服务状态 ==="
    
    local backend_url="http://localhost:$BACKEND_PORT"
    local frontend_url
    if [ -n "$FRONTEND_IP" ]; then
        frontend_url="http://$FRONTEND_IP:$FRONTEND_PORT"
    else
        local host_ip
        host_ip="$(get_host_ip)"
        frontend_url="http://${host_ip:-localhost}:$FRONTEND_PORT (局域网可访问)"
    fi
    
    if check_backend; then
        echo -e "${GREEN}✓ 后端API: $backend_url${NC}"
    else
        echo -e "${RED}✗ 后端API: 未运行${NC}"
    fi
    
    if check_frontend; then
        echo -e "${GREEN}✓ 前端Web: $frontend_url${NC}"
    else
        echo -e "${RED}✗ 前端Web: 未运行${NC}"
    fi
    
    echo ""
    echo "访问方式:"
    echo "  用户端:   http://localhost:$FRONTEND_PORT/"
    echo "  管理后台: http://localhost:$BACKEND_PORT/admin/ (需要 ADMIN_TOKEN)"
    echo "  API:      http://localhost:$BACKEND_PORT"
    echo "  健康检查: http://localhost:$BACKEND_PORT/health"
    if [ -z "$FRONTEND_IP" ]; then
        local host_ip
        host_ip="$(get_host_ip)"
        if [ -n "$host_ip" ]; then
            echo "  局域网:   http://$host_ip:$FRONTEND_PORT"
        fi
    fi
    echo ""
    echo "查看日志:"
    echo "  后端: tail -f backend.log"
    echo "  前端: tail -f frontend.log"
}

# 主逻辑
case "${1:-start}" in
    start|restart)
        if [ "${1:-start}" = restart ] || ! check_backend; then
            prepare_backend
        fi
        if [ "${1:-start}" = restart ]; then
            stop_service "$BACKEND_PORT" backend
            stop_service "$FRONTEND_PORT" frontend
            sleep 2
        fi
        start_backend
        start_frontend
        show_status
        echo ""
        echo -e "${GREEN}=== 所有服务已启动 ===${NC}"
        if [ -n "$FRONTEND_IP" ]; then
            access_url="http://$FRONTEND_IP:$FRONTEND_PORT"
        else
            host_ip="$(get_host_ip)"
            access_url="http://${host_ip:-localhost}:$FRONTEND_PORT (局域网) 或 http://localhost:$FRONTEND_PORT (本地)"
        fi
        echo "用户端:   http://localhost:$FRONTEND_PORT/"
        echo "管理后台: http://localhost:$BACKEND_PORT/admin/"
        echo "API:      http://localhost:$BACKEND_PORT"
        echo "访问地址: $access_url"
        ;;
    stop)
        echo "停止服务..."
        stop_service "$BACKEND_PORT" backend
        stop_service "$FRONTEND_PORT" frontend
        echo -e "${GREEN}服务已停止${NC}"
        ;;
    status)
        show_status
        ;;
    help|--help|-h)
        echo "用法: $0 [命令] [参数]"
        echo ""
        echo "命令:"
        echo "  start              启动服务 (默认)"
        echo "  stop               停止服务"
        echo "  status             查看服务状态"
        echo "  restart            重启服务"
        echo "  help               显示帮助"
        echo ""
        echo "参数:"
        echo "  参数1: 命令 (start/stop/status/restart)"
        echo "  参数2: 前端IP (可选, 默认为空=所有IP)"
        echo "  参数3: 前端端口 (可选, 默认8086)"
        echo "  参数4: 后端IP (可选, 默认为空=localhost)"
        echo "  参数5: 后端端口 (可选, 默认3006)"
        echo ""
        echo "示例:"
        echo "  $0 start                              # 默认启动"
        echo "  $0 start 0.0.0.0 8086                 # 前端绑定所有IP"
        echo "  $0 start 192.168.1.100 8086           # 前端绑定特定IP"
        echo "  $0 start \"\" \"\" 0.0.0.0 3006          # 后端绑定所有IP"
        ;;
    *)
        echo "未知命令: $1"
        echo "运行 '$0 help' 查看帮助"
        exit 1
        ;;
esac

#!/bin/bash
# EcoRight - 停止所有服务
# 停止前端Web服务和后端API服务

set -e

echo "=== EcoRight Service Stopper ==="
echo ""

# 颜色定义
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m' # No Color

# 默认端口
FRONTEND_PORT="${1:-8086}"
BACKEND_PORT="${2:-3006}"

# 统计停止的服务数量
STOPPED_COUNT=0

# 停止后端服务
stop_backend() {
    echo -e "${YELLOW}[1/2] 停止后端API服务...${NC}"
    
    # 查找ecoright-api进程
    local pids=$(pgrep -f "ecoright-api" || true)
    
    if [ -n "$pids" ]; then
        echo "  找到后端进程:"
        for pid in $pids; do
            local proc_info=$(ps -p $pid -o pid,cmd 2>/dev/null | tail -1 || echo "  PID $pid")
            echo "    $proc_info"
        done
        
        echo "  正在停止..."
        # 先尝试优雅停止 (SIGTERM)
        echo "$pids" | xargs -I {} kill -TERM {} 2>/dev/null || true
        
        # 等待2秒
        sleep 2
        
        # 检查是否还在运行
        local remaining=$(pgrep -f "ecoright-api" || true)
        if [ -n "$remaining" ]; then
            echo "  强制停止..."
            echo "$remaining" | xargs -I {} kill -KILL {} 2>/dev/null || true
            sleep 1
        fi
        
        # 验证是否已停止
        if ! pgrep -f "ecoright-api" >/dev/null 2>&1; then
            echo -e "${GREEN}✓ 后端API已停止${NC}"
            ((STOPPED_COUNT++))
        else
            echo -e "${RED}✗ 后端API停止失败${NC}"
        fi
    else
        echo -e "${GREEN}✓ 后端API未运行${NC}"
    fi
}

# 停止前端服务
stop_frontend() {
    echo -e "${YELLOW}[2/2] 停止前端Web服务...${NC}"
    
    # 查找Python HTTP server进程
    local pids=$(pgrep -f "http.server.*$FRONTEND_PORT" || true)
    
    if [ -n "$pids" ]; then
        echo "  找到前端进程:"
        for pid in $pids; do
            local proc_info=$(ps -p $pid -o pid,cmd 2>/dev/null | tail -1 || echo "  PID $pid")
            echo "    $proc_info"
        done
        
        echo "  正在停止..."
        # 先尝试优雅停止 (SIGTERM)
        echo "$pids" | xargs -I {} kill -TERM {} 2>/dev/null || true
        
        # 等待1秒
        sleep 1
        
        # 检查是否还在运行
        local remaining=$(pgrep -f "http.server.*$FRONTEND_PORT" || true)
        if [ -n "$remaining" ]; then
            echo "  强制停止..."
            echo "$remaining" | xargs -I {} kill -KILL {} 2>/dev/null || true
            sleep 1
        fi
        
        # 验证是否已停止
        if ! pgrep -f "http.server.*$FRONTEND_PORT" >/dev/null 2>&1; then
            echo -e "${GREEN}✓ 前端Web已停止${NC}"
            ((STOPPED_COUNT++))
        else
            echo -e "${RED}✗ 前端Web停止失败${NC}"
        fi
    else
        echo -e "${GREEN}✓ 前端Web未运行${NC}"
    fi
    
    # 也尝试按目录查找
    local web_pids=$(pgrep -f "http.server.*--directory.*web" || true)
    if [ -n "$web_pids" ]; then
        echo "  发现并停止额外的Web服务进程..."
        echo "$web_pids" | xargs -I {} kill -TERM {} 2>/dev/null || true
    fi
}

# 清理日志文件
cleanup_logs() {
    echo ""
    echo -e "${BLUE}清理日志文件...${NC}"
    
    local removed=0
    
    if [ -f "backend.log" ]; then
        rm -f backend.log
        echo "  已删除: backend.log"
        ((removed++))
    fi
    
    if [ -f "frontend.log" ]; then
        rm -f frontend.log
        echo "  已删除: frontend.log"
        ((removed++))
    fi
    
    if [ $removed -eq 0 ]; then
        echo "  没有日志文件需要清理"
    else
        echo -e "${GREEN}✓ 已清理 $removed 个日志文件${NC}"
    fi
}

# 显示最终状态
show_final_status() {
    echo ""
    echo "=== 停止完成 ==="
    
    local backend_running=false
    local frontend_running=false
    
    if pgrep -f "ecoright-api" >/dev/null 2>&1; then
        backend_running=true
    fi
    
    if pgrep -f "http.server.*$FRONTEND_PORT" >/dev/null 2>&1; then
        frontend_running=true
    fi
    
    if [ "$backend_running" = false ] && [ "$frontend_running" = false ]; then
        echo -e "${GREEN}所有服务已成功停止${NC}"
    else
        echo -e "${YELLOW}警告: 部分服务可能仍在运行${NC}"
        if [ "$backend_running" = true ]; then
            echo -e "  ${RED}✗ 后端API仍在运行${NC}"
        fi
        if [ "$frontend_running" = true ]; then
            echo -e "  ${RED}✗ 前端Web仍在运行${NC}"
        fi
    fi
    
    echo ""
    echo -e "${BLUE}端口释放情况:${NC}"
    
    # 检查端口占用情况
    local backend_port_in_use=$(lsof -i :$BACKEND_PORT 2>/dev/null | grep LISTEN || true)
    local frontend_port_in_use=$(lsof -i :$FRONTEND_PORT 2>/dev/null | grep LISTEN || true)
    
    if [ -z "$backend_port_in_use" ]; then
        echo -e "  ${GREEN}✓ 端口 $BACKEND_PORT 已释放${NC}"
    else
        echo -e "  ${RED}✗ 端口 $BACKEND_PORT 仍被占用${NC}"
        echo "    $backend_port_in_use"
    fi
    
    if [ -z "$frontend_port_in_use" ]; then
        echo -e "  ${GREEN}✓ 端口 $FRONTEND_PORT 已释放${NC}"
    else
        echo -e "  ${RED}✗ 端口 $FRONTEND_PORT 仍被占用${NC}"
        echo "    $frontend_port_in_use"
    fi
}

# 显示帮助
show_help() {
    echo "用法: $0 [前端端口] [后端端口]"
    echo ""
    echo "停止 EcoRight 的所有服务"
    echo ""
    echo "参数:"
    echo "  前端端口   前端Web服务端口 (默认: 8086)"
    echo "  后端端口   后端API服务端口 (默认: 3006)"
    echo ""
    echo "示例:"
    echo "  $0                  # 使用默认端口"
    echo "  $0 8086             # 指定前端端口"
    echo "  $0 8086 3006        # 指定前后端端口"
    echo ""
    echo "注意:"
    echo "  如果服务没有正常停止，可以手动运行:"
    echo "    pkill -9 -f ecoright-api        # 强制停止后端"
    echo "    pkill -9 -f 'http.server.*8086' # 强制停止前端"
}

# 主逻辑
case "${1:-}" in
    help|--help|-h)
        show_help
        exit 0
        ;;
esac

echo -e "${BLUE}配置:${NC}"
echo "  前端端口: $FRONTEND_PORT"
echo "  后端端口: $BACKEND_PORT"
echo ""

stop_backend
stop_frontend
cleanup_logs
show_final_status

echo ""
echo -e "${GREEN}✓ 操作完成${NC}"

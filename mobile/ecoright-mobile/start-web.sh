#!/bin/bash
# EcoRight Mobile - Web启动脚本（支持局域网访问）
#
# 用法:
#   ./start-web.sh              # 默认启动，自动检测IP
#   ./start-web.sh 8081         # 指定端口
#
# 注意: Expo Web模式会自动使用局域网IP，
#       启动后会显示实际的访问地址

# 配置
DEFAULT_PORT="8081"

# 使用传入参数或默认值
PORT="${1:-$DEFAULT_PORT}"

echo "=========================================="
echo "EcoRight Mobile Web Server"
echo "=========================================="
echo ""

# 获取本机IP
HOST_IP=$(hostname -I | awk '{print $1}' 2>/dev/null || echo "127.0.0.1")
if [ -z "$HOST_IP" ] || [ "$HOST_IP" = "127.0.0.1" ]; then
    HOST_IP=$(ip addr show 2>/dev/null | grep "inet " | grep -v 127.0.0.1 | head -1 | awk '{print $2}' | cut -d'/' -f1)
fi
if [ -z "$HOST_IP" ]; then
    HOST_IP="192.168.1.100"
fi

echo "配置信息:"
echo "  检测到的IP: $HOST_IP"
echo "  服务器端口: $PORT"
echo "  后端API: http://192.168.1.100:3006"
echo ""
echo "访问地址:"
echo "  本机: http://localhost:$PORT"
echo "  局域网: http://$HOST_IP:$PORT"
echo ""
echo "注意: Expo会自动选择合适的IP，启动后会显示实际的访问URL"
echo "      请使用手机访问显示的地址"
echo ""
echo "=========================================="
echo ""

# 启动Expo
echo "正在启动 Expo 开发服务器..."
echo ""
echo "使用参数: --web --host lan --port $PORT"
echo ""

# 使用 --lan 让Expo自动选择最佳网络IP
npx expo start --web --lan --port $PORT

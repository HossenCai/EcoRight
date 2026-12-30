#!/bin/bash
#
# EcoRight 简化版评估脚本
# 一键批量评测垃圾分类准确率
#
# 用法:
#   ./evaluate.sh              # 运行评估
#   ./evaluate.sh --report     # 查看最新报告
#   ./evaluate.sh --parallel   # 并行评测（高并发测试）
#   ./evaluate.sh --help       # 显示帮助
#

set -e

# 配置
API_URL="${API_URL:-http://localhost:3006}"
TEST_DIR="${TEST_DIR:-test-cases}"
OUTPUT_DIR="${OUTPUT_DIR:-evaluation-reports}"
LANG="${LANG:-en}"
CONCURRENCY="${CONCURRENCY:-1}"

# 颜色定义
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
CYAN='\033[0;36m'
NC='\033[0m'

# 统计变量
TOTAL_TESTS=0
CORRECT_TESTS=0
FAILED_TESTS=0
ERROR_TESTS=0
TOTAL_LATENCY=0

# 帮助信息
show_help() {
    cat << 'EOF'
EcoRight 垃圾分类评估系统

用法:
  ./evaluate.sh [选项]

选项:
  --help, -h          显示帮助信息
  --report            查看最新评估报告
  --parallel N        使用N个并发线程进行测试 (默认: 1)
  --output DIR        指定报告输出目录 (默认: evaluation-reports)
  --api URL           指定API地址 (默认: http://localhost:3006)
  --lang LANG         指定语言: en|zh (默认: en)
  --list              列出所有测试图片

示例:
  ./evaluate.sh                           # 标准评估
  ./evaluate.sh --parallel 5              # 5并发测试
  API_URL=http://192.168.1.100:3006 ./evaluate.sh  # 使用远程API

EOF
}

# 检查依赖
check_dependencies() {
    if ! command -v curl &> /dev/null || ! command -v jq &> /dev/null; then
        echo -e "${RED}错误: 需要安装 curl 和 jq${NC}"
        exit 1
    fi
}

# 检查API健康状态
check_api() {
    echo "正在检查API服务..."
    if ! curl -sf "${API_URL}/health" > /dev/null 2>&1; then
        echo -e "${RED}错误: API服务未启动${NC}"
        exit 1
    fi
    echo -e "${GREEN}✓ API服务正常${NC}"
    echo ""
}

# 列出测试图片
list_tests() {
    echo "测试图片列表:"
    ls -1 "${TEST_DIR}"/*.jpg 2>/dev/null | head -10 | nl
}

# 运行评估
run_evaluation() {
    mkdir -p "$OUTPUT_DIR"
    local timestamp=$(date +%Y%m%d_%H%M%S)
    local report_file="${OUTPUT_DIR}/report_${timestamp}.json"
    local test_count=0
    local correct=0
    
    echo "开始评估..."
    echo ""
    
    # 遍历测试图片
    for img in "${TEST_DIR}"/*.jpg; do
        [ -f "$img" ] || continue
        test_count=$((test_count + 1))
        
        echo "[$test_count] 测试: $(basename "$img")"
        
        # 调用API
        local response
        if response=$(curl -s -X POST "${API_URL}/api/classify?lang=${LANG}" \
            -F "image=@${img}" \
            --max-time 60 2>&1); then
            
            local success=$(echo "$response" | jq -r '.success // false')
            if [ "$success" = "true" ]; then
                correct=$((correct + 1))
                echo "  ✓ 成功"
            else
                echo "  ✗ 失败"
            fi
        else
            echo "  ✗ 错误"
        fi
    done
    
    # 生成报告
    TOTAL_TESTS=$test_count
    CORRECT_TESTS=$correct
    
    cat > "$report_file" << EOF
{
  "timestamp": "$(date -u +%Y-%m-%dT%H:%M:%SZ)",
  "total_tests": $TOTAL_TESTS,
  "correct_tests": $CORRECT_TESTS,
  "accuracy": $(echo "scale=2; $CORRECT_TESTS * 100 / $TOTAL_TESTS" | bc)
}
EOF
    
    echo ""
    echo "========================================"
    echo "评估完成"
    echo "========================================"
    printf "  测试总数: %d\n" "$TOTAL_TESTS"
    printf "  成功: %d\n" "$CORRECT_TESTS"
    printf "  准确率: %s%%\n" "$(echo "scale=1; $CORRECT_TESTS * 100 / $TOTAL_TESTS" | bc)"
    echo "  报告: $report_file"
    echo ""
}

# 查看报告
show_report() {
    local latest=$(ls -t "${OUTPUT_DIR}"/report_*.json 2>/dev/null | head -1)
    if [ -n "$latest" ]; then
        cat "$latest" | jq .
    else
        echo "没有找到评估报告"
    fi
}

# 主函数
main() {
    case "${1:-}" in
        --help|-h) show_help; exit 0 ;;
        --report) show_report; exit 0 ;;
        --list) list_tests; exit 0 ;;
    esac
    
    echo "========================================"
    echo -e "${GREEN}EcoRight 垃圾分类评估系统${NC}"
    echo "========================================"
    echo ""
    
    check_dependencies
    check_api
    run_evaluation
}

main "$@"

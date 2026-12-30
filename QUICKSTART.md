# EcoRight 快速开始指南

> 首次公开源码版本使用统一的版本号。当前配置与启动方式以
> [`README.md`](README.md) 和[自托管指南](docs/en/SELF_HOSTING.md)为准。
> 各平台构建参见[构建指南](docs/BUILD.md)；管理后台需要设置 `ADMIN_TOKEN`。
>
> [官网](https://ecoright.net) · [GitHub 源码](https://github.com/HossenCai/EcoRight)

## 🚀 5分钟快速上手

### 系统要求
- **操作系统**: Linux/macOS/Windows (WSL2)
- **内存**: 4GB+
- **磁盘空间**: 2GB+
- **网络**: 可访问LLM服务（本地或远程）

---

## 第一步：克隆并配置（1分钟）

```bash
# 进入项目目录
# 在你克隆的 EcoRight 仓库根目录执行以下命令

# 配置LLM环境变量
cp .env.example .env

# 编辑 .env 文件（根据你的LLM配置）
# 单端点与离线 mock 都必须关闭模型池
LLM_POOL_ENABLED=0
# 离线演示可设 LLM_PROVIDER=mock，不会调用真实模型
LLM_PROVIDER=openai
# 选项1: 本地Ollama
LLM_BASE_URL=http://localhost:11434/v1
LLM_MODEL=llama2-vision

# 选项2: OpenAI
# LLM_API_KEY=your-api-key
# LLM_BASE_URL=https://api.openai.com/v1
# LLM_MODEL=gpt-4-vision-preview
```

---

## 第二步：启动服务（2分钟）

已有部署的 `.env` 不会被安装脚本自动覆盖。升级前确认 Docker 使用
`WEB_PORT=8086`、`API_PORT=3006`，原生后端使用 `ECORIGHT_PORT=3006`；
修改后重新创建容器或重启原生服务。有 Cloudflare Tunnel 时也要同步源站端口。
macOS 默认宿主机端口原本已是 `8086/3006`，正确配置无需重置。

### 方式A：快速启动脚本（推荐）

```bash
# 一键启动所有服务
./start-services.sh start 0.0.0.0 8086 0.0.0.0 3006

# 查看状态
./start-services.sh status

# 停止服务
./start-services.sh stop
```

上例为局域网测试，显式开放前端 `8086` 与后端 `3006`；仅供可信网络使用。
仅本机开发可直接运行 `./start-services.sh`，默认访问 `localhost:8086` 和
`localhost:3006`。

### 方式B：Docker启动

```bash
# 构建并启动
docker-compose up -d

# 查看日志
docker-compose logs -f ecoright-api
```

### 方式C：手动启动

```bash
# 1. 启动后端API（局域网测试；仅向可信网络开放）
# 仅加载自己创建并审核过的 .env（shell 会执行其中的命令）
set -a
. ./.env
set +a
ECORIGHT_BIND=0.0.0.0 ECORIGHT_PORT=3006 cargo run --release -p ecoright-api

# 2. 新终端在仓库根目录启动专用消费者静态服务
python3 scripts/serve-web.py 8086 web
```

原生 Python 静态服务仅提供消费者页面，不代理 API；前端 `8086` 默认直连
同一主机的后端 `3006`。不要用 `python3 -m http.server` 公开整个 `web/`，
否则会一并暴露管理静态目录。

Docker nginx 则默认以用户端当前源代理消费者 API，自定义 `WEB_PORT` 后也保持
同源。默认映射为前端 `8086:80`（nginx 内部仍为 `80`）与 API `3006:3006`。

---

## 第三步：访问系统（立即）

打开浏览器访问：
- **Web界面**: http://192.168.1.100:8086
- **API地址**: http://192.168.1.100:3006
- **健康检查**: http://192.168.1.100:3006/health

上面的局域网直连地址适用于方式 A/C。根目录 Docker 默认把 API `3006`
绑定到本机回环地址，API 示例可在宿主机用 `localhost:3006` 执行；浏览器在
用户端 `8086` 通过 nginx 同源白名单调用 API，不需要开放管理端口。

---

## 🎯 核心功能使用

### 1. 图片分类（基础功能）

```bash
# 使用curl测试API
# 在分类和查询历史时复用同一个随机会话 ID；不要公开它
SESSION_ID="$(uuidgen | tr '[:upper:]' '[:lower:]')"
curl -X POST "http://192.168.1.100:3006/api/classify?lang=zh" \
  -H "X-Session-Id: $SESSION_ID" \
  -F "image=@/path/to/trash.jpg"

# 响应示例
{
  "success": true,
  "results": [{
    "item": "plastic bottle",
    "item_zh": "塑料瓶",
    "category": "Recyclable",
    "category_zh": "可回收物",
    "bin": "Blue bin",
    "confidence": 0.95
  }]
}
```

### 2. 批量分类

```bash
# 批量上传多张图片
curl -X POST http://192.168.1.100:3006/api/batch/classify \
  -H "X-Session-Id: $SESSION_ID" \
  -F "images=@trash1.jpg" \
  -F "images=@trash2.jpg" \
  -F "images=@trash3.jpg"
```

### 3. 运行模型评估（离线）

评测不在 API 进程里运行，也不再提供 HTTP 接口。先准备 `test-cases/`，再：

```bash
cargo run --release -p ecoright-eval -- run \
  --test-dir test-cases \
  --api-url http://192.168.1.100:3006 \
  --concurrency 5 \
  --output reports
```

报告输出到 `reports/`。详见 [docs/EVALUATION.md](docs/EVALUATION.md)。

---

## 📊 常用操作

### 查看分类历史
```bash
# API方式
curl -H "X-Session-Id: $SESSION_ID" http://192.168.1.100:3006/api/history

# Web界面
# 访问 http://192.168.1.100:8086 → "🕐 History"
```

### 查看统计数据
```bash
# Web界面
# 访问 http://192.168.1.100:8086 → "📊 Statistics"

# 查看准确率、各类别分布、Top物品等
```

### 切换语言
```bash
# API请求添加 lang 参数
curl "http://192.168.1.100:3006/api/classify?lang=zh" \
  -H "X-Session-Id: $SESSION_ID" \
  -F "image=@trash.jpg"

# Web界面
# 点击右上角语言切换按钮
```

---

## 🛠️ 常见问题

### Q1: API启动失败
```bash
# 检查端口占用
lsof -i :3006

# 由启动器确认进程归属后重启，不按进程名批量杀进程
./start-services.sh restart
```

### Q2: LLM连接失败
```bash
# 测试LLM服务
curl http://192.168.1.100:11434/api/tags

# 检查 .env 配置
# 确保 LLM_BASE_URL 和 LLM_MODEL 正确
```

### Q3: 图片上传失败
- 检查图片格式：仅支持 JPG/PNG
- 检查图片大小：最大 10MB
- 检查网络连接

### Q4: Web界面无法访问
```bash
# 检查前端服务
netstat -tlnp | grep 8086

# 在仓库根目录重启服务；启动器会检查进程归属，保留自定义端口
./start-services.sh restart
```

---

## 🎓 进阶使用

### 自定义规则
编辑 `rules/` 目录下的 Markdown 文件（格式详见 [规则说明](rules/README.md)）。具体物品、条件与投放说明可调整，但类别枚举与颜色映射仍固定在代码中；后台保存的 `settings/rules.json` 优先于 Markdown：
```markdown
# 可回收物

## 塑料瓶 (Plastic Bottle)
### 条件 (Conditions)
- 干净、无残留
### 分类 (Classification)
- **类别**: 可回收物 (Recyclable)
- **垃圾桶**: Blue bin (蓝色桶)
```

### 查看API文档
完整API文档: `docs/API.md`

### 运行单元测试
```bash
cargo test -p ecoright-api
```

---

## 📁 目录结构速查

```
EcoRight/
├── web/                    # Web前端
│   ├── index.html         # 主界面
│   └── evaluate.js        # 评估功能
├── crates/
│   └── ecoright-api/      # 后端API
├── test-cases/            # 测试数据集
├── rules/                 # 分类规则
├── docs/                  # 文档
├── evaluate.sh            # 评估脚本
├── start-services.sh      # 启动脚本
└── docker-compose.yml     # Docker配置
```

---

## 🔗 快速链接

| 功能 | 地址/命令 |
|------|-----------|
| Web界面 | http://192.168.1.100:8086 |
| API服务 | http://192.168.1.100:3006 |
| 健康检查 | `curl http://192.168.1.100:3006/health` |
| API文档 | `docs/API.md` |
| 架构设计 | `docs/ARCHITECTURE.md` |
| 部署指南 | `docs/DEPLOY.md` |

---

## ✅ 下一步建议

1. **测试分类功能**
   - 上传几张垃圾图片
   - 查看分类结果

2. **运行评估测试**
   - 执行 `./evaluate.sh`
   - 查看准确率报告

3. **查看统计数据**
   - 访问 Statistics 页面
   - 了解分类趋势

4. **阅读完整文档**
   - `docs/API.md` - API使用参考
   - `docs/ARCHITECTURE.md` - 架构设计说明
   - `docs/DEPLOY.md` - 生产部署指南

---

## 🆘 需要帮助？

- **问题反馈**: 参见 [贡献指南](CONTRIBUTING.md)；公共仓库地址由维护者发布时确认。
- **邮件支持**: hossen.cai@gmail.com
- **查看日志**: `tail -f backend.log`

---

**🎉 恭喜！你现在可以开始使用 EcoRight 进行垃圾分类了！**

# EcoRight 部署指南

## Ubuntu VPS（1 核 / 1 GB，原生部署）

Ubuntu Server 24.04 LTS 可使用独立的 [`deploy/vps/`](../deploy/vps/README.md)：
普通用户本机单任务构建 Rust，运行时使用宿主机 nginx + systemd，不依赖 Docker 或 Python。

```bash
sudo ./deploy/vps/install.sh
./deploy/vps/build-binary.sh      # 先安装 Rust 1.88+；小内存主机按文档准备 swap
sudo ./deploy/vps/deploy.sh
```

默认前端 `127.0.0.1:8086`、后端 `127.0.0.1:3006`，通过 SSH / HTTPS 入口访问。
配置在 `/etc/ecoright/ecoright.env`，数据在 `/var/lib/ecoright`，运行文件在
`/opt/ecoright`，与源码和构建缓存分离。完整的低内存构建、TLS、更新、回滚、备份和
清理步骤见 [VPS 部署指南](../deploy/vps/README.md)；不要照搬 Docker 数据路径。

## Ubuntu VPS（Docker 多阶段方案，可选 Cloudflare Tunnel）

如果希望把编译器和源码留在 builder 阶段、以独立容器运行 API/web，并为未来的多个服务保留容器隔离，可使用 [`deploy/vps_docker/`](../deploy/vps_docker/README.md)。该方案仍保留上面的原生方案，二者不要在同一组默认端口上同时启动。

```bash
sudo bash deploy/vps_docker/install.sh
sudoedit deploy/vps_docker/.env deploy/vps_docker/.api.env
sudo bash deploy/vps_docker/deploy.sh              # 仅 API
sudo bash deploy/vps_docker/deploy.sh --edge       # API + 8086 消费者入口
sudo bash deploy/vps_docker/deploy.sh --tunnel     # 再加 Cloudflare Tunnel
sudo bash deploy/vps_docker/check.sh --tunnel
```

默认 API 为 `127.0.0.1:3006`，消费者入口为 `127.0.0.1:8086`；容器运行时不带 Rust 工具链。没有独立公网 IP 时，Tunnel 可通过 `http://web:8086` 提供消费者域名，也可将 `admin.ecoright.net` 指向同一 origin，由 nginx 按 Host 代理到容器内 `api:3006`。Cloudflare Access 应覆盖整个管理域名，但仍必须保留非空的应用层 `ADMIN_TOKEN`；不要将 3006 改为公网监听。完整的网络隔离、Access、资源限制、加密异机备份、构建失败回滚和低内存外部构建说明见 [Docker VPS 部署指南](../deploy/vps_docker/README.md)。

## macOS（含 Monterey 12.7.6）

Mac 使用独立的 [`deploy/macos/`](../deploy/macos/README.md) 方案，支持 Intel
与 Apple Silicon。在兼容当前 macOS 的 Docker Desktop 已运行后执行：

```bash
./deploy/macos/install.sh      # 检查环境、生成随机管理令牌及本机 UID/GID
./deploy/macos/deploy.sh       # 在 Linux 容器内编译，启动并验证两个服务
```

默认 mock 模型可离线演示；真实分类请编辑 `deploy/macos/.env`，然后执行
`./deploy/macos/deploy.sh --no-build`。数据保存在 `deploy/macos/data/`，不使用
根目录或树莓派的数据目录。默认只允许本机访问 `8086`（用户端）和 `3006`（API / 管理端）。

**树莓派安装脚本依赖 Linux，不适用于 Mac。** macOS 部署需要与当前系统兼容的
Docker Desktop 版本；不要在不受支持的系统上直接安装最新版。端口冲突、宿主机模型
地址 `host.docker.internal`、局域网访问、备份恢复及 Docker 系统要求详见
[macOS 部署指南](../deploy/macos/README.md)。

## Raspberry Pi 400（独立部署目录）

树莓派使用一套专门的部署目录 [`deploy/pi/`](../deploy/pi/README.md)：运行时镜像
与后端二进制解耦，改代码只重新编译二进制，不重建镜像。完整步骤见
[`deploy/pi/README.md`](../deploy/pi/README.md)，最少三条命令：

```bash
./deploy/pi/install.sh      # 装 Docker、生成 .env、构建运行时镜像（一次）
nano deploy/pi/.env         # 填 LLM 配置
./deploy/pi/deploy.sh       # 编译并启动
```

需要从公网通过 HTTPS 访问时，按
[`deploy/pi/CLOUDFLARE.md`](../deploy/pi/CLOUDFLARE.md) 配置 Cloudflare Tunnel：
无需公网 IP 或端口映射，管理后台由 Cloudflare Access 保护。

## 快速部署

**已有部署迁移：** 安装脚本会保留已有 `.env`，不会自动将旧端口改成新默认值。
根目录 / Pi Docker 配置请确认 `WEB_PORT=8086`、`API_PORT=3006`，并重新创建
容器（根目录运行 `docker compose up -d --build`，Pi 运行 `./deploy/pi/deploy.sh`）；
仅 `docker compose restart` 不会应用新的环境变量和端口映射。原生部署确认
`ECORIGHT_PORT=3006`，前端静态服务使用 `8086` 后重启。Cloudflare Tunnel 的
用户端/官网和管理端 origin 端口也要同步为 `8086`、`3006`。macOS 的默认宿主机
端口原本即为此组合，无需因文档统一而修改已正确配置的端口；有意自定义时各入口须一致。
Docker VPS 方案的 Tunnel 与宿主机 Tunnel 地址不同：消费者、官网和管理域名均指向
`http://web:8086`，由 nginx 按 Host 分流；升级旧部署时必须重建 web 镜像、重新创建容器，
并同步修改 Cloudflare 中的 origin，详见 [Docker VPS 迁移说明](../deploy/vps_docker/README.md#8-更新配置变更与回滚)。
浏览器或移动开发客户端曾手动保存的 API 地址不会自动改写：旧的直连后端地址需
手动更新为 `3006`，Docker 代理地址则应指向当前消费者源；不要重置有意自定义的端点。

### 方法一：Docker Compose（推荐）

```bash
# 1. 克隆仓库
# 在你克隆的 EcoRight 仓库根目录执行

# 2. 创建环境变量文件
cp .env.example .env

# 3. 编辑.env配置
vi .env
```

**环境变量配置：**
```bash
# LLM配置（必需）
LLM_API_KEY=your-api-key-here
# 自建 OpenAI 兼容服务（vLLM / Ollama / llama.cpp）可留空 LLM_API_KEY
LLM_BASE_URL=http://192.168.1.100:11434/v1
LLM_MODEL=unsloth/Qwen3.6-35B-A3B-GGUF:UD-Q4_K_XL
LLM_POOL_ENABLED=0
LLM_PROVIDER=openai
LLM_TIMEOUT=60
LLM_MAX_RETRIES=3
# 上传图片在发给模型前的最长边（像素），0 = 不缩放
# 小上下文模型（如 65536 tokens）建议 640-768
LLM_MAX_IMAGE_EDGE=768
# Qwen3 等混合推理模型：关闭思考块，避免 JSON 结果被 max_tokens 截断
# 仅对接受 chat_template_kwargs 的自建服务开启
LLM_DISABLE_THINKING=true

# 可选：监控配置
GRAFANA_PASSWORD=admin

# 管理后台令牌（必须设置；仅显式本机开发模式例外）
# 生成：openssl rand -hex 24
ADMIN_TOKEN=replace-with-a-long-random-token

# 运行时数据根目录（uploads/、dataset/ 与 settings/）
ECORIGHT_DATA_DIR=/var/lib/ecoright

# 监听端口与地址
ECORIGHT_PORT=3006
ECORIGHT_BIND=0.0.0.0

# 训练数据隐私开关（同意为 opt-in，默认不采集）
# 仅在内部数据集上设为 true，会保留未同意的记录
ECORIGHT_STORE_UNCONSENTED=false
ECORIGHT_DEFAULT_CONSENT=false
```

```bash
# 4. 启动服务
docker-compose up -d

# 5. 查看日志
docker-compose logs -f ecoright-api

# 6. 验证部署
curl http://localhost:3006/health
```

**访问地址：**
- 用户端 Web：http://localhost:8086/
- 管理后台：http://localhost:3006/admin/ （静态页面可直接获取，`/api/admin/*` 由 `ADMIN_TOKEN` 鉴权）
- API服务：http://localhost:3006
- 监控（可选）：http://localhost:3001 (Grafana)

端口严格分离：

| 服务 | 提供内容 | 必须返回 `404` 的路径（不重定向） |
| --- | --- | --- |
| `8086` 消费者 Web | `web/index.html`、`web/assets/`；nginx 兼容代理消费者 API、按会话代理扫描图片 | `/admin`、`/admin/*`、`/api/admin`、`/api/admin/*`、`/api/evaluate`、`/api/evaluate/*`、`/uploads/*` |
| `3006` 后端 | API、隐私政策 `/privacy`、管理图片 `/api/admin/images/:file_id`、`web/admin/` → `/admin/` | `/`、`/index.html`、`/assets`、`/assets/*`、`/uploads/*` |

这里的 Python 静态服务和 Docker nginx 是**同一份 Web 版 App 的两种启动方式**，
不是官网和 App 各占一个端口。Docker 中官网（`web/site/`）与 Web 版 App
共用 nginx 的前端端口 `8086`：`ecoright.net` / `www.ecoright.net` 显示官网，
`app.ecoright.net` 或默认的 `localhost` 显示 App，由请求的 `Host` 区分。
Python 启动方式只提供 Web 版 App，不包含这套官网域名分流。

原生 Python 静态服务的 `8086` 不代理 API，消费者 JS 默认直连同一主机的
`3006`；Docker nginx 的 `8086` 则默认通过当前页面的同源地址代理消费者 API，
自定义 `WEB_PORT` 后也保持同源，无需因前端端口变化另改 API 地址。
后台 JS 使用管理页面的同源 API。Docker API 容器内部同样监听 `3006`，
默认映射 `3006:3006`；根目录/Pi/macOS nginx 容器内部监听 `80`，映射 `8086:80`；
VPS Docker nginx 容器内部监听 `8086`，默认映射 `127.0.0.1:8086:8086`。
Docker 后端镜像只复制 `web/admin/`，nginx 只挂载消费者 HTML 与 assets，
不挂载整个 `web/`。源码保留单一的 `web/admin/`，无需复制另一份后台。

端口隔离减少暴露面，真正的管理 API 鉴权仍是 `ADMIN_TOKEN`：未设置会拒绝启动，
只有回环地址上显式启用不安全开发模式才例外。管理 HTML/CSS/JS 本身没有服务端
登录保护；应限制后端端口的网络访问，或在管理反向代理增加访问控制。
评测使用离线 CLI，不提供 `/api/evaluate/*` HTTP 服务。

Docker 部署会挂载 `./uploads` 与 `./dataset` 两个目录；两者必须一起备份。
Compose 的容器内 `ECORIGHT_DATA_DIR` 固定为 `/app`，与这两个挂载点对应；
上方 `/var/lib/ecoright` 示例适用于手动部署。`/app/settings` 使用命名卷
`ecoright-settings` 保留后台模型池选择（`settings/llm-pool.json`），容器重建
后不丢失；`docker compose down -v` 会删除该卷。它不包含或代替模型端点
环境配置；本次部署调整没有扩展 Compose 的 LLM 环境变量传递范围。

验证路径隔离（不要加 `curl -L`，以便发现误配置的重定向）：

```bash
curl -I http://localhost:8086/
curl -I http://localhost:3006/admin/
for path in /admin /admin/ /api/admin /api/admin/system /api/evaluate/jobs; do
  curl -s -o /dev/null -w "$path %{http_code}\n" "http://localhost:8086$path"
done
for path in / /index.html /assets /assets/app.js; do
  curl -s -o /dev/null -w "$path %{http_code}\n" "http://localhost:3006$path"
done
```

前两项应为 `200`，两个循环中的路径应全部为 `404`。隐私政策在两个端口都应可读：

```bash
curl -s -o /dev/null -w "3006 /privacy %{http_code}\n" http://localhost:3006/privacy
curl -s -o /dev/null -w "8086 /privacy %{http_code}\n" http://localhost:8086/privacy
```

### 方法二：手动部署

#### 1. 安装依赖
```bash
# Ubuntu/Debian
sudo apt update
sudo apt install -y rust cargo nodejs npm python3 lsof

# macOS
brew install rust cargo node python3
```

#### 2. 编译后端
```bash
# 在你克隆的 EcoRight 仓库根目录执行
cargo build --release -p ecoright-api
```

#### 3. 配置环境
```bash
cp .env.example .env
# 编辑 .env 配置LLM参数
```

#### 4. 启动后端

仅加载自己创建并审核过的 `.env`；shell 会执行其中的命令。也可直接使用
`./start-services.sh`，它会加载同一份配置并启动消费者静态服务。

```bash
set -a
. ./.env
set +a
./target/release/ecoright-api
```

后端在 `:3006` 提供 API、上传文件和管理后台 `/admin/`；消费者静态路径
返回 `404`。运行目录必须能找到 `web/admin/` 和 `rules/`。

#### 5. 启动消费者前端

在仓库根目录的另一个终端运行专用静态服务：

```bash
python3 scripts/serve-web.py 8086 web
```

也可以用 `./start-services.sh` 一次启动两项服务。用户端地址为
`http://localhost:8086/`，管理后台为 `http://localhost:3006/admin/`。
此处原生 Python 静态服务不代理 API，前端默认直连 `http://localhost:3006`
（局域网访问时为同一主机 IP 的 `3006`），与 Docker nginx 的同源代理不同。
不要使用 `python3 -m http.server` 直接公开整个 `web/`，否则它会一并提供
`web/admin/`，破坏端口隔离。

## 生产环境部署

### 使用 Nginx 反向代理

仓库根目录的 [`nginx.conf`](../nginx.conf) 是消费者入口的完整配置，Compose
将 nginx 容器内的 `80` 映射到宿主机 `8086`。它只允许 `/`、`/index.html` 和 `/assets/` 静态文件，
未知路径返回 `404`，不做 SPA fallback；HTML 和未带版本的 JS/CSS 使用
`no-cache, no-store, must-revalidate`，避免部署后继续使用旧界面。

消费者 API 代理白名单为：

- `/api/classify`、`/api/batch/classify`、`/api/upload`
- `/api/history`、`/api/history/:file_id` 和图片 `/api/history/:file_id/image`
- `/api/rules`、`/api/rules/all`
- `/api/feedback`、`/api/conversation`、`/api/events`（第一方匿名访问统计）

请求方法仍由后端路由校验。`/api/admin` 和 `/api/evaluate` 的根路径及所有
子路径明确返回 `404`；其他未知 API 同样返回 `404`。不要重新增加通配
`location /api/ { proxy_pass ...; }`，否则可能把管理操作重新公开。
消费者入口**不再**直接提供 `/uploads/`：图片只能通过按 `X-Session-Id`
鉴权的 `/api/history/:file_id/image` 读取，`/uploads/*` 在 `8086` 上返回
`404`。后端 `:3006` 也不再以目录形式暴露 `uploads/`（否则
`metadata.json` 与每张图片的 sidecar 会被直接下载）；管理后台通过
`/api/admin/images/:file_id` 读取图片，只接受 `X-Admin-Token` 请求头；管理页
通过带请求头的 fetch 获取 Blob，再显示为本地对象 URL。旧版管理令牌查询参数已不再接受。
消费者图片为兼容 `<img>` 暂保留 `session_id` 查询参数。随包 nginx 访问日志仅记录
`$uri`（不含查询串），图片代理关闭 error log 以防错误日志回显查询参数；API trace
也不记录查询串。外置 CDN、自定义代理与监控仍需自行禁止 query/referrer 等敏感日志，
避免记录认证头，并检查缓存策略。
`/nginx-health` 保留，API 健康检查仍走后端 `:3006/health`；可选
Prometheus/Grafana 服务保持原端口与配置。

宿主机 nginx 部署时复用该配置，并调整以下位置：

| Compose 配置 | 宿主机部署示例 |
| --- | --- |
| `listen 80`（容器内，映射为 `8086`） | 生产消费者入口 `80/443`，按下方配置 TLS |
| `root /usr/share/nginx/html` | `root /var/www/ecoright/web`，保留全部静态白名单和拒绝规则 |
| `proxy_pass http://ecoright-api:3006` | `proxy_pass http://127.0.0.1:3006` |
| 无需挂载 uploads | 不要为消费者 nginx 配置 `/uploads/` alias；图片由后端按会话鉴权读取 |

Docker nginx 用户端默认以当前消费者源作为 API 地址，HTTP、HTTPS 和自定义
`WEB_PORT` 均保持同源，且仅上面的消费者白名单可用。生产 TLS 部署沿用该
HTTPS 消费者源即可，不应再拼接后端端口。只有原生 Python 静态服务默认直连
`3006`；它不提供 API 代理。浏览器曾保存的自定义 API 地址会覆盖默认值，迁移时
应清除旧值或改为当前消费者源；显式使用独立 API 源时也必须使用 HTTPS，避免混合内容。

管理 UI 通过独立、限制访问的后台源代理至 `3006`，并保持 `/admin/`、
`/api/admin/*`、评测与其他所需后端路由同源；不要把管理路径挂回消费者入口。
管理令牌使用 `X-Admin-Token` 请求头传递，避免写入 URL 或访问日志。

### HTTPS配置（Let's Encrypt）

```bash
# 安装Certbot
sudo apt install certbot python3-certbot-nginx

# 获取证书
sudo certbot --nginx -d app.ecoright.net

# 自动续期
sudo certbot renew --dry-run
```

### 系统服务配置

**/etc/systemd/system/ecoright-api.service:**
```ini
[Unit]
Description=EcoRight API Service
After=network.target

[Service]
Type=simple
User=ecoright
WorkingDirectory=/var/www/ecoright
Environment="RUST_LOG=info"
EnvironmentFile=/var/www/ecoright/.env
ExecStart=/var/www/ecoright/target/release/ecoright-api
Restart=always
RestartSec=5

[Install]
WantedBy=multi-user.target
```

```bash
# 启用服务
sudo systemctl enable ecoright-api
sudo systemctl start ecoright-api
sudo systemctl status ecoright-api
```

## 监控与日志

### 日志查看

```bash
# Docker模式
docker-compose logs -f ecoright-api

# 手动模式
journalctl -u ecoright-api -f

# 日志文件
tail -f /var/log/ecoright/api.log
```

### 性能监控

当前仓库不提供 Prometheus 指标端点或监控栈配置。运行状态可通过 `/health`、
管理端系统信息和容器日志检查；如需 Prometheus/Grafana，请自行部署和配置。

### 健康检查

```bash
# API健康检查
curl http://localhost:3006/health

# 管理端系统信息（需要 ADMIN_TOKEN）
curl -H "X-Admin-Token: $ADMIN_TOKEN" http://localhost:3006/api/admin/system
```

## 备份与恢复

### 数据备份

`uploads/`（图片 + sidecar）与 `dataset/`（JSONL 记录、会话、反馈）必须**一起备份**：
没有图片的记录无法用于训练。`settings/` 保存后台修改过的分类规则、自然语言指导
和模型池选择，也应一起备份。若设置了 `ECORIGHT_DATA_DIR`，请备份该目录。

```bash
# 本地部署
tar -czf ecoright-data-$(date +%Y%m%d).tar.gz uploads/ dataset/ settings/ rules/

# 使用 ECORIGHT_DATA_DIR
tar -czf ecoright-data-$(date +%Y%m%d).tar.gz -C "$ECORIGHT_DATA_DIR" uploads dataset settings

# 备份Docker卷
docker run --rm \
  -v ecoright_uploads:/data/uploads \
  -v ecoright_dataset:/data/dataset \
  -v $(pwd):/backup alpine \
  tar czf /backup/ecoright-data-backup.tar.gz -C /data .
```

导出训练数据（需要 `ADMIN_TOKEN`）：

```bash
curl -H "X-Admin-Token: $ADMIN_TOKEN" \
  "http://localhost:3006/api/admin/dataset/export?format=jsonl&consent_only=true" \
  -o ecoright-export.jsonl
```

### 数据恢复

```bash
# 恢复上传数据与数据集
tar -xzf ecoright-data-20261029.tar.gz

# 恢复Docker卷
docker run --rm -v ecoright_uploads:/data/uploads -v ecoright_dataset:/data/dataset \
  -v $(pwd):/backup alpine sh -c "tar xzf /backup/ecoright-data-backup.tar.gz -C /data"
```

> 备份文件包含用户照片与对话，属于敏感数据：加密存储、限制访问，并遵守保留期限。

## 更新与维护

### 更新代码

```bash
# 拉取最新代码
git pull origin main

# 重新构建
docker-compose down
docker-compose up -d --build
```

### 清理旧数据

⚠️ 不要直接 `find uploads/ -delete`：数据集记录会失去对应图片。应通过 API 删除
（会级联清理记录、会话与反馈）：

```bash
# 删除单次扫描（必须带上传者的会话 ID；其他会话的 file_id 会返回 404）
curl -H "X-Session-Id: $SESSION_ID" \
  -X DELETE http://localhost:3006/api/history/<file_id>

# 或按保留策略先导出，再清理整个数据集
curl -H "X-Admin-Token: $ADMIN_TOKEN" \
  "http://localhost:3006/api/admin/dataset/export?format=jsonl" -o archive.jsonl

# 清理Docker缓存
docker system prune -a
```

## 故障排查

### 常见问题

**1. API无法启动**
```bash
# 检查端口占用
lsof -i :3006

# 检查环境变量
env | grep LLM

# 查看详细错误日志
cargo run --release -p ecoright-api 2>&1
```

**2. LLM连接失败**
```bash
# 测试LLM连接
curl -X POST http://192.168.1.100:11434/v1/chat/completions \
  -H "Content-Type: application/json" \
  -d '{"model": "unsloth/Qwen3.6-35B-A3B-GGUF:UD-Q4_K_XL", "messages": [{"role": "user", "content": "test"}]}'
```

**3. 前端无法访问**
```bash
# 检查前端服务
netstat -tlnp | grep 8086

# 检查后端服务
netstat -tlnp | grep 3006
```

**4. 分类返回 400 / "vision encoder"**

本地模型服务启动时未加载视觉编码器（例如 llama.cpp 启动时选择了纯文本）。
用一次带图片的请求确认：

```bash
curl -s -o /dev/null -w '%{http_code}\n' http://192.168.1.100:8084/v1/models
# 查看返回里的 input_modalities，必须是 ["text","image"]
```

纯文本模型只能处理文字，无法识别照片；请重启服务并加载视觉编码器。
API 遇到 4xx 不再重试，会直接把该错误返回给客户端。

**5. 没有模型时验证整条链路**

```bash
python3 scripts/mock-llm-server.py --port 8099          # 兼容 OpenAI 的桩服务
LLM_POOL_ENABLED=0 LLM_PROVIDER=openai LLM_BASE_URL=http://127.0.0.1:8099/v1 \
LLM_MODEL=stub-vision LLM_API_KEY=stub cargo run -p ecoright-api
```

桩服务会把收到的图片字节数与像素尺寸打印到 stderr，可直接确认
`LLM_MAX_IMAGE_EDGE` 的缩放是否生效（例如 1080×2280/780KB → 364×768/36KB）。
加 `--no-vision` 可复现上面第 4 条的错误路径，加 `--fail 500` 可测试重试。

## 安全建议

1. **防火墙配置**：生产仅公开消费者 HTTPS 与明确允许的消费者 API；Compose 默认发布 `3006`，需用防火墙或绑定地址限制后台网络访问，并为消费者配置可达的 API 源
2. **环境变量**：不要在代码中硬编码敏感信息；`.env` 不进入版本库/归档
3. **管理后台**：必须设置强随机 `ADMIN_TOKEN`，通过 HTTPS 访问；令牌保护管理 API，管理静态页面仍需后台网络/代理访问控制
4. **用户数据**：训练同意默认为 opt-in（`ECORIGHT_DEFAULT_CONSENT=false`），
   未同意时后端不写训练数据集；不要把 `ECORIGHT_STORE_UNCONSENTED` 设为 true
5. **隐私政策**：`GET /privacy` 由后端提供，消费者 nginx 的 `/privacy` 代理到
   后端。上架前必须把 `web/privacy.html` 中的运营方名称与联系邮箱替换为真实信息，
   并把该 HTTPS URL 填入 App Store Connect 与 Play Console
6. **文件上传限制**：已限制10MB和JPG/PNG格式，代理层再加 `client_max_body_size`
7. **HTTPS**：生产环境必须使用HTTPS
8. **访问控制**：用户端历史、图片和删除接口已按 `X-Session-Id` 隔离；会话 ID
   是随机 UUID，等同于该设备的访问凭证，清除浏览器/应用数据后会生成新的会话，
   旧记录仍保留在后台数据集中。全量记录只在管理后台（受 `ADMIN_TOKEN` 与网络
   访问控制保护）可见
9. **备份加密**：`uploads/` 与 `dataset/` 含用户照片和对话，备份必须加密并限制访问

## 性能优化

1. **图片压缩**：建议在前端压缩图片
2. **CDN**：使用CDN加速静态资源
3. **缓存**：配置Nginx缓存策略
4. **数据库**：如数据量大，建议迁移到PostgreSQL

## 获取更多帮助

- 问题反馈：[贡献指南](../CONTRIBUTING.md)；公共仓库地址由维护者发布时确认。
- 文档: https://app.ecoright.net
- 邮件支持: hossen.cai@gmail.com

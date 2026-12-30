# macOS 部署（含 Monterey 12.7.6）

本方案在 Mac 的 Docker Linux 虚拟机里编译并运行 EcoRight，支持 Intel
`x86_64` 与 Apple Silicon `arm64`。Mac 不需要安装 Rust、nginx 或 Python。
首次默认使用 **mock 离线模型**，能演示上传、历史、反馈和管理后台；真实垃圾分类
需要另行配置支持图片输入的 LLM。

## 树莓派的方法能直接使用吗？

容器化的思路可以复用，`deploy/pi/install.sh` 不能直接在 macOS 上执行。

| 项目 | Raspberry Pi 方案 | 本 macOS 方案 |
| --- | --- | --- |
| Docker 安装 | Linux 安装脚本、`usermod`、`systemctl` | 使用已安装、与系统兼容的 Docker Desktop |
| 后端编译 | Linux 容器内编译，二进制挂载到运行时镜像 | 多阶段 Dockerfile 在 Linux 容器内编译，二进制打入镜像 |
| CPU 架构 | 目标为 Linux ARM64 | Intel 构建 Linux AMD64，Apple Silicon 构建 Linux ARM64 |
| 文件权限 | 通常为 `1000:1000` | 初始化时写入本机 `id -u` / `id -g`，常见为 `501:20` |
| Mac 上的模型服务 | 不适用 | 容器使用 `host.docker.internal` 访问 Mac |
| 开机恢复 | Linux 系统服务启动 Docker | Docker Desktop 登录后启动，引擎就绪后恢复容器 |

不要把 Pi 的 ARM64 二进制复制到 Intel Mac 的容器，也不要把 macOS 原生编译的
Mach-O 程序放进 Linux 容器。此处不写死 `platform: linux/arm64`，正常情况下不需要
Rosetta、QEMU 或手动设置 Rust 交叉编译目标。

## Monterey 的 Docker 版本

macOS **12.7.6 可以使用本方案，但需要已经能在 Monterey 上运行的 Docker 引擎**。
本机的验证环境为 Intel Mac / macOS 12.7.6、Docker Desktop **4.24.2**、Docker Engine
**24.0.6**、Compose **v2.22.0**。这个版本组合是验证基线，并不是要求降级。

Docker 官方只支持当前及之前两个 macOS 主版本，最新版 Desktop 已不支持
Monterey。**不要为运行本项目直接安装最新版 Desktop。** 已有可用版本时保留它；
新机器优先升级 macOS 后安装受支持的 Desktop。必须保留 Monterey 时，从 Docker
官方发布说明核对所选历史版本的系统要求和下载来源。旧版 Desktop 不再获得当前
安全更新，公网长期服务建议迁移到受支持的系统或 Linux 主机。
项目脚本不会下载、升级 Desktop 或更改其设置。

官方参考：

- [Docker Desktop for Mac 安装与系统要求](https://docs.docker.com/desktop/setup/install/mac-install/)
- [Docker Desktop 历史发布说明](https://docs.docker.com/desktop/release-notes/)
- [容器访问 Mac 宿主机](https://docs.docker.com/desktop/features/networking/#i-want-to-connect-from-a-container-to-a-service-on-the-host)

其余前置条件：

- Docker Compose **v2.20+**，支持 `up --wait --wait-timeout`；用 `docker compose`。
- Docker Desktop 已启动，`docker info` 成功；Mac 上不要使用 `sudo docker`。
- 建议给 Docker 分配至少 4 GB 内存，预留约 8–12 GB 磁盘给镜像、Rust 缓存和数据。
- 首次构建需要联网访问 Docker Hub 和 crates.io，耗时取决于网络及 CPU。
- 默认 Mac 端口 `3006`、`8086` 未被占用；端口冲突时按下文调整。

```bash
sw_vers -productVersion
uname -m
open -a Docker
# 等待菜单栏 Docker 显示引擎已就绪后：
docker info
docker compose version
```

## 快速部署

从仓库根目录运行：

```bash
./deploy/macos/install.sh
./deploy/macos/deploy.sh
```

`install.sh` 检查环境、创建数据目录及 `deploy/macos/.env`：生成随机
`ADMIN_TOKEN`、记录本机 UID/GID，并把 `.env` 权限设为 `600`。已有配置会保留；
根目录 `.env` 和 `deploy/pi/` 中的文件不会被改写。该配置由 Docker Compose 读取，
无需执行 `source`。

`deploy.sh` 使用 `Cargo.lock` 构建 Linux 镜像，再启动 `api` 和 `web`，等待健康检查，
最后运行只读的 `check.sh`，检查用户端、隐私页、API 及管理端路由隔离。
Cargo 编译缓存在 Docker VM 的 BuildKit 缓存中，不会使用仓库内 macOS 的 `target/`。
后续构建会复用缓存。镜像不固定容器名，与树莓派及根目录方案使用不同项目名；
多套实例同时运行仍需分配不同宿主机端口。

默认访问地址：

| 功能 | URL |
| --- | --- |
| 用户端 | http://localhost:8086/ |
| 管理后台 | http://localhost:3006/admin/ |
| 健康检查 | http://localhost:3006/health |

管理后台需要的令牌在 `deploy/macos/.env` 的 `ADMIN_TOKEN` 中，使用编辑器查看。
空令牌会被 Compose 拒绝。默认两个端口都只绑定 `127.0.0.1`。

```bash
curl -fsS http://localhost:3006/health
./deploy/macos/check.sh
```

## 使用真实模型

编辑 **`deploy/macos/.env`**，不是根目录 `.env`：

```dotenv
LLM_POOL_ENABLED=0             # 单端点；mock 同样保持关闭
LLM_PROVIDER=openai
LLM_BASE_URL=https://your-llm-endpoint/v1
LLM_MODEL=your-vision-model
LLM_API_KEY=your-api-key
```

如果模型运行在同一台 Mac（Ollama、LM Studio、llama.cpp 等）：

```dotenv
LLM_POOL_ENABLED=0             # 单端点；mock 同样保持关闭
LLM_PROVIDER=openai
LLM_BASE_URL=http://host.docker.internal:11434/v1
LLM_MODEL=your-vision-model
LLM_API_KEY=
```

容器内的 `localhost` 指向 API 容器自身，不能用它访问 Mac 的模型端口。
确认模型服务确实监听该端口且允许来自 Docker VM 的连接；其他局域网机器上的模型
使用那台机器的 IP。需要视觉模型，纯文本模型无法完成图片分类。
Qwen3 等兼容推理模型可按实际接口要求设置 `LLM_DISABLE_THINKING=true`。

多端点模型池支持根目录 `.env.example` 中的 `LLM_POOL_ENABLED` 与
`LLM_EP_<n>_*` 等变量，把需要的配置添加到 `deploy/macos/.env` 即可。
所有配置变量均传入 API 容器；容器内的数据路径、规则路径、监听地址与端口由
Compose 固定，避免宿主机路径误入容器。

```bash
./deploy/macos/deploy.sh --no-build
```

修改 `.env` 要重建容器，单独 `docker compose restart` 不会读取新环境变量。

## 端口与局域网访问

默认用户端和管理端分别使用 `8086` 与 `3006`。如仍有端口冲突，编辑 `.env`：

```dotenv
WEB_PORT=8087
API_PORT=3007
```

然后执行 `./deploy/macos/deploy.sh --no-build`，访问
`http://localhost:8087/` 与 `http://localhost:3007/admin/`。
默认 `8086` 用户端通过 nginx 同源代理调用 API；自定义 `WEB_PORT` 后仍自动
使用当前页面的同源地址（本例为 `http://localhost:8087`），不需要另改 API 地址。
如果浏览器保存过手动设置的旧 API 地址，请清除该覆盖或改为当前用户端地址。
API 容器内部固定监听 `3006`，nginx 容器内部仍为 `80`；默认映射分别为
`3006:3006` 和 `8086:80`。上面的端口冲突示例只改变宿主机映射，变为
`3007:3006` 和 `8087:80`，不改变容器内部端口。

让手机通过同一 Wi-Fi 使用时，可把 `WEB_BIND=0.0.0.0`，保留
`API_BIND=127.0.0.1`。手机浏览器打开 `http://<Mac局域网IP>:<WEB_PORT>`，
用户端默认使用该同源地址（旧的手动 API 覆盖需清除），即可通过 nginx 的 API 白名单访问后端，
无需开放管理端口。手机 App 构建时也可以把该地址设为 `EXPO_PUBLIC_API_BASE`。
Mac 的 IP 可在系统偏好设置的网络页面查看，或运行 `ipconfig getifaddr en0`。
按需要允许 macOS 防火墙中的 Docker 入站连接。

确需从其他可信机器访问管理后台时再设置 `API_BIND=0.0.0.0`，使用 API_PORT；
管理 HTML 可直接读取，只有 `/api/admin/*` 受令牌验证。公网发布请另配 HTTPS 与
管理端身份验证，可参考 [Cloudflare Tunnel 指南](../pi/CLOUDFLARE.md)，将其中的
目录、容器命令及源站地址替换为本方案；不要直接开放管理端口。
手机浏览器通过 HTTP 局域网 IP 访问时，摄像头可能受安全上下文限制，使用照片上传
或配置 HTTPS。

## 更新与日常管理

```bash
# 在仓库根目录：
git pull
./deploy/macos/deploy.sh              # 后端改动：增量构建镜像并重建容器
./deploy/macos/deploy.sh --no-build   # 仅前端、规则或环境配置改动
./deploy/macos/check.sh              # 只读验证
./deploy/macos/backup.sh             # 暂停 API 备份后恢复

# 在 deploy/macos/ 下：
cd deploy/macos
docker compose ps
docker compose logs -f api
docker compose logs -f web
docker compose down                 # 停止，保留 data/
docker compose up -d                # 使用已有镜像重新启动
```

默认每次部署都会构建 API 镜像，源码未改时复用缓存。规则、管理 UI、隐私页、用户端、
营销页与 APK 下载目录直接从仓库只读挂载，更新它们不需要编译后端。
API 使用非 root 用户，日志轮转为每服务最多约 30 MB。
两服务共用树莓派的 `deploy/pi/nginx.conf`，保持用户端 API 白名单和官网 Host 路由一致。
例如本机检查官网：

```bash
curl -H 'Host: ecoright.net' http://localhost:8086/
```

分类规则首次来自仓库 `rules/`；后台保存后 `data/settings/rules.json` 优先。
部署更新会保留后台修改。要恢复到仓库规则，先停止 API，备份并移走该 JSON 文件，
然后重新启动 API。详见 [规则格式与优先级](../../rules/README.md)。

Docker Desktop 的登录启动选项配合 `restart: unless-stopped` 可在登录后恢复运行中的
服务。Mac 睡眠、注销或 Docker Desktop 退出会中断服务，不等同于 Linux 的无人值守
开机服务；长期托管时使用系统电源设置控制睡眠。无需添加 systemd 单元。

## 备份、恢复与迁移

运行数据都位于 `deploy/macos/data/`：`uploads/`、`dataset/`、`events/` 和 `settings/`。
`backup.sh` 会短暂停止正在运行的 API，打包整个目录，并在退出时重新启动原先运行
的 API；备份期间用户请求不可用。原来已停止的 API 不会被意外启动。
归档写到 `deploy/macos/backups/`，权限由 `umask 077` 限制。

```bash
./deploy/macos/backup.sh
```

将压缩包复制到另一块磁盘，`.env` 也要另行安全保存。还原时先保留旧数据：

```bash
cd deploy/macos
docker compose down
mv data "data.before-restore-$(date +%Y%m%d-%H%M%S)"
# 选择自己生成、可信的备份文件；归档内含 data/ 目录：
tar -xzf backups/ecoright-data-<时间>-<进程号>.tar.gz
docker compose up -d
./check.sh
```

从 Pi 迁移时，先在 Pi 停止 API 并备份完整 `data/`，再在 Mac 按上述步骤还原。
只迁移数据和所需 LLM 配置，不复制 Pi 的二进制、`.cache/`、UID/GID 或容器镜像。
Mac 上重新运行 `install.sh` 生成本机配置，再填入需要的模型设置。
若备份还原后所有者不匹配，修正 `data/` 的本机所有权，并确保 `.env` 的
`ECORIGHT_UID/GID` 与 `id -u` / `id -g` 一致。

## 故障排查

| 现象 | 处理 |
| --- | --- |
| Docker 应用提示系统版本过低 | 最新 Desktop 不支持 Monterey，按上文选择兼容环境，不执行 Linux 安装脚本 |
| `Cannot connect to Docker daemon` | `open -a Docker`，等待启动；检查 `docker context ls`，Desktop 通常使用 `desktop-linux` |
| `port is already allocated` | 用 `lsof -nP -iTCP:8086 -sTCP:LISTEN` 或 `-iTCP:3006` 检查；修改 WEB_PORT/API_PORT，勿停止其他项目服务 |
| `Mounts denied` | 在 Desktop 的文件共享设置允许仓库目录；不要把仓库放在拒绝 Docker 访问的位置 |
| `permission denied` 写数据 | 核对 data/ 所有者与 `.env` 中 UID/GID；不用 sudo 运行部署 |
| 编译被杀、退出码 137 | 给 Docker 增加内存或设置 `CARGO_BUILD_JOBS=1` 后重试 |
| `exec format error` | 移除不合适的 DOCKER_DEFAULT_PLATFORM 设置，在目标 Mac 重新构建；勿复制 Pi/Mach-O 程序 |
| `/health` 正常但分类失败 | mock 只用于演示；真实模型检查地址、视觉能力、密钥和容器到模型的连通性 |
| 修改端口后网页报网络错误 | 确认 `WEB_PORT` / `API_PORT` 已应用，浏览器清除旧的自定义 API 地址 |
| 改规则未生效 | 检查 data/settings/rules.json 是否覆盖仓库规则 |
| 空间不足 | 查看 `docker system df`；按需清理构建缓存，勿误删其他项目的数据卷 |

## 文件结构

```text
deploy/macos/
├── README.md                       本文
├── .env.example                    mock 默认配置与真实模型示例
├── compose.yml                     API + nginx，独立项目名与宿主机绑定
├── api.Dockerfile                  Linux 多阶段构建、非 root 运行
├── api.Dockerfile.dockerignore     构建上下文白名单，排除密钥和运行数据
├── common.sh                       Bash 3.2 兼容的共享检查与 Compose 调用
├── install.sh                      检查 Docker，生成配置与数据目录
├── deploy.sh                       构建、启动、等待就绪并验证
├── check.sh                        只读路由与权限验证
├── backup.sh                       暂停 API 后备份完整数据
├── .env                            本机配置（不提交）
├── data/                           运行数据（不提交）
└── backups/                        本机备份（不提交）
```

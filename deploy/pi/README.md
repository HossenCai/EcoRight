# Raspberry Pi 400 部署

> 本目录的安装脚本依赖 Linux（Docker 安装脚本、`usermod`、`systemctl`）。
> macOS 用户请使用 [macOS 部署方案](../macos/README.md)，包含 Monterey 12.7.6
> 的 Docker 兼容性、Intel / Apple Silicon 编译与本机模型连接说明。

在树莓派上以 Docker 运行 EcoRight。镜像只装运行环境，后端二进制、规则、前端都放在
宿主机目录里按需挂载——**改代码不需要重建镜像**。
自建 API 镜像在 `/usr/share/licenses/ecoright/` 随附五份许可/声明文件。
构建上下文为仓库根目录，但 `api.Dockerfile.dockerignore` 仅允许入口脚本、
Dockerfile 和这些声明，不发送 `.env`、运行数据或暂存产物。旧版运行时镜像需在
`deploy/pi/` 执行一次 `docker compose build api` 才能包含新增声明。

## 它是怎么工作的

```
Docker 镜像（构建一次）              宿主机文件（每次部署只替换这些）
┌────────────────────────┐          ┌─────────────────────────────┐
│ debian + CA 证书 + curl │          │ app/ecoright-api   后端二进制 │
│ 非 root 用户 + 入口脚本  │ ←─挂载── │ app/rules/         分类规则   │
└────────────────────────┘          │ app/web/           前端 + 后台 │
                                    │ data/              上传/数据集  │
                                    └─────────────────────────────┘
```

| 改动内容 | 需要做什么 | 需要重建镜像吗 |
| --- | --- | --- |
| 后端 Rust 代码 | `./deploy.sh --build` | 否，只重新编译二进制 |
| 前端 / 内置规则种子 | `./deploy.sh` | 否，重新拷贝文件 |
| `.env` 配置 | `./deploy.sh` | 否 |
| 回到仓库里的规则文件（丢弃后台规则修改） | `./deploy.sh --reset-rules` | 否，备份后停用 JSON 存储 |
| `api.Dockerfile`、入口脚本或随包许可/声明 | `docker compose build api` | 是 |

> 分类规则在管理后台的 **Rules** 页面直接修改，保存在 `data/settings/rules.json`，
> 下一次分类立即生效；`rules/*.md` 只是首次启动的种子，之后不再覆盖后台修改。

### 规则来源与「全新部署」

具体物品、条件和投放指导是可替换数据；类别枚举与类别对应的颜色映射仍固定在代码中：

| 情况 | 实际生效的规则 |
| --- | --- |
| `data/settings/` 下没有 `rules.json`（全新部署、或删掉它之后） | 仓库里的 `rules/` 目录：`singapore-*.md`（新加坡三桶制，25 条）+ `guidance.md`（说明文字） |
| 存在 `data/settings/rules.json`（在后台保存过一次就会生成） | 该 JSON 文件；`rules/*.md` 与 `guidance.md` 都不再读取 |

`deploy.sh` 每次都会用仓库里的 `rules/` 覆盖 `app/rules/`，所以规则改动跟着部署走；
但**它不会删除 `data/settings/rules.json`** —— 数据目录要保留历史记录，不能清。
因此「全新部署后默认是新加坡规则」成立的前提是这个文件不存在。部署结束时会打印
一行 `规则集：25 条，来源 bundled`，来源是 `store` 就说明被 JSON 覆盖了。

要回到仓库里的规则文件（会丢掉后台做过的规则修改）：

```bash
cd ~/codes/EcoRight/deploy/pi
./deploy.sh --reset-rules        # 备份 rules.json 后重启，规则改由 rules/*.md 提供
```

等价的手动做法：

```bash
mv data/settings/rules.json data/settings/rules.json.bak   # 先备份，别直接删
docker compose restart api
docker compose logs api | grep 'Rule engine loaded'        # 应为 source="bundled"
```

后台规则页顶部也会显示 `25 rules · bundled defaults`（用文件种子）或
`25 rules · saved <时间>`（用 JSON 存储），一眼可辨。

## 前置条件

- Raspberry Pi 400，**64 位** Raspberry Pi OS（Bookworm 或更新）
- 能访问 LLM 接口（本方案不在 Pi 上跑模型）
- 端口 `3006`（API/管理后台）和 `8086`（用户端）未被占用
- 首次编译需要联网下载 Rust 依赖，约 10–20 分钟；会拉取约 1.5 GB 的编译镜像，
  建议至少留 8 GB 可用磁盘

确认系统是 64 位：

```bash
uname -m     # 应输出 aarch64
```

## 快速部署

```bash
git clone <仓库地址> EcoRight
cd EcoRight

./deploy/pi/install.sh      # 装 Docker、建目录、生成 .env、构建运行时镜像
nano deploy/pi/.env         # 填 LLM 地址和密钥（必填）
./deploy/pi/deploy.sh       # 编译后端并启动（首次 10–20 分钟）
```

> `install.sh` 刚把当前用户加入 `docker` 组时会要求重新登录一次，然后重新运行它。

**已有部署升级：** `install.sh` 不会覆盖已有 `deploy/pi/.env`，新默认端口不会
自动替换旧配置。请确认 `WEB_PORT=8086`、`API_PORT=3006`，再执行
`./deploy/pi/deploy.sh` 重新创建容器；仅 `docker compose restart` 不会读取新配置。
如使用 Cloudflare Tunnel，还需同步用户端/官网源站为 `localhost:8086`、管理端
源站为 `localhost:3006`。有意自定义端口时保留自定义值，并同步客户端与隧道配置。

看到 `部署完成` 即可访问：

- 用户端：`http://<树莓派IP>:8086/`
- 管理后台（在 Pi 本机访问或经 SSH 转发）：`http://localhost:3006/admin/`
- API 健康检查（Pi 本机）：`http://localhost:3006/health`
- 局域网消费者健康检查：`http://<树莓派IP>:8086/health`

Docker 用户端默认通过当前页面的同源地址代理 API，自定义 `WEB_PORT` 后也保持
同源，无需另改 API 地址；浏览器曾保存的手动 API 覆盖需清除或改为当前用户端地址。
手机 App 的构建时 API 地址可填 `http://<树莓派IP>:8086`，经 nginx 消费者
白名单访问，不需要开放管理端口。若要让移动开发客户端按默认 `3006` 直连后端，
必须显式设置 `API_BIND=0.0.0.0`，且只向可信局域网开放。

API 容器内部同样监听 `3006`，默认宿主机映射为 `3006:3006`；nginx 容器内部
仍监听 `80`，默认映射为 `8086:80`。`API_PORT` / `WEB_PORT` 仅改变宿主机端口。

需要从公网通过 HTTPS 访问时，按 [Cloudflare Tunnel 指南](CLOUDFLARE.md) 操作：
不需要公网 IP 或路由器端口映射，用户端公开访问，管理后台由 Cloudflare Access
保护。

Docker 会随系统启动，两个容器都设置了 `restart: unless-stopped`，Pi 重启后服务会
自动恢复，不需要额外的 systemd 单元。

## 更新

```bash
cd EcoRight
git pull
./deploy/pi/deploy.sh --build   # 重新编译后端并重启；镜像不动
```

只改了前端或规则时省略 `--build`，几秒完成：

```bash
./deploy/pi/deploy.sh
```

## 常用命令

在 `deploy/pi/` 目录下执行：

```bash
docker compose logs -f api     # 后端日志
docker compose logs -f web     # nginx 日志
docker compose ps              # 运行状态
docker compose restart api     # 只重启后端
docker compose down            # 停止（数据保留）
./backup.sh                    # 备份 data/ 到 backups/
```

## 配置（`deploy/pi/.env`）

必填项：

```bash
LLM_POOL_ENABLED=0             # 单端点；mock 同样保持关闭
LLM_PROVIDER=openai
LLM_BASE_URL=https://your-llm-endpoint/v1
LLM_MODEL=your-model
LLM_API_KEY=your-key            # 本地 Ollama/vLLM 可留空
```

多端点负载均衡（可选）：设置 `LLM_POOL_ENABLED=1`，并按根目录 `.env.example`
的 `LLM_EP_<n>_*` 格式添加端点。`.env` 里的所有变量都会传入容器。

其他常用项：

| 变量 | 默认 | 说明 |
| --- | --- | --- |
| `WEB_PORT` | `8086` | 用户端端口 |
| `API_PORT` | `3006` | API 与管理后台端口 |
| `ADMIN_TOKEN` | 自动生成 | 管理 API 令牌，启动必需 |
| `API_BIND` | `127.0.0.1` | 管理端口默认仅本机可访问；远程管理可用 SSH 转发 |
| `ECORIGHT_UID/GID` | `1000` | 容器写 `data/` 的用户，与 Pi 登录用户一致即可 |
| `RUST_LOG` | `info` | 日志级别 |

改完 `.env` 后执行 `./deploy.sh` 生效。

## 目录结构

```
deploy/pi/
├── install.sh          一次性环境准备
├── deploy.sh           部署 / 更新
├── build-binary.sh     在 Rust 容器里编译后端
├── backup.sh           备份数据
├── compose.yml         两个服务：api、web
├── api.Dockerfile      运行时镜像（只含系统依赖）
├── nginx.conf          用户端入口与 API 白名单
├── CLOUDFLARE.md       公网发布指南（Cloudflare Tunnel）
├── cloudflare/
│   └── config.yml.example  命令行方式的隧道配置模板
├── .env.example        配置模板
├── app/                部署时生成：二进制、规则、前端（不提交）
├── data/               运行时数据：uploads/、dataset/、settings/（不提交）
└── .cache/             编译缓存（不提交）
```

## 备份与恢复

```bash
./backup.sh
# 把 backups/ 里的压缩包复制到 Pi 之外保存

# 恢复：
docker compose down
tar -xzf backups/ecoright-data-<时间>.tar.gz
docker compose up -d
```

`data/` 是唯一需要备份的目录（上传图片、训练数据、模型池选择、后台修改过的分类
规则与自然语言指导）。

## 故障排查

**`exec format error` 或容器反复重启**
编译出的二进制架构不对。确认 `uname -m` 是 `aarch64`，然后
`./deploy.sh --build` 重新编译。

**`permission denied ... docker.sock`**
当前用户不在 `docker` 组：`sudo usermod -aG docker $USER`，注销重新登录。

**健康检查一直失败**
`docker compose logs --tail 50 api`。常见原因：`.env` 里 LLM 配置错误不影响
`/health`，但端口被占用、二进制缺失或 `data/` 权限不对会导致启动失败。

**手机或电脑打不开页面**
确认 Pi 的消费者端口 `8086` 在同一局域网可达；
`curl http://<IP>:8086/health` 应返回 `OK`。后端 `3006` 默认只绑定
`127.0.0.1`，请在 Pi 本机用 `curl http://localhost:3006/health` 检查，
不要为解决普通用户端访问问题而直接开放管理端口。

**上传图片报网络错误**
后端已允许 25 MB 请求体；若使用自己的反向代理，注意把
`client_max_body_size` 调到 25 MB 以上。

**想强制重建运行时镜像**
只有改了 `api.Dockerfile` 才需要：

```bash
docker compose build --no-cache api && ./deploy.sh
```

**磁盘空间不足**
编译缓存位于 `deploy/pi/.cache/`（约 2 GB），可以安全删除；下次 `--build` 会变慢：

```bash
rm -rf deploy/pi/.cache
```

## 安全建议

- `.env` 含密钥，`install.sh` 会设为 `600`，不要提交到仓库。
- 管理后台在 `3006` 端口，尽量只在局域网开放；如需公网访问，必须按
  [CLOUDFLARE.md](CLOUDFLARE.md) 用 Cloudflare Access 保护管理主机名，不要
  直接把 `3006` 暴露到公网。
- 用户端 `8086` 的静态文件仅限首页与 `assets/`，并通过同源白名单代理消费者
  API、健康检查和隐私政策；`/admin`、`/api/admin`、`/api/evaluate` 一律返回
  404，这是有意设计，不要放宽 `nginx.conf` 的白名单。

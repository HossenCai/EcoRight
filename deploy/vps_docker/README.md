# Ubuntu VPS：Docker 构建与部署

面向 **Ubuntu Server 24.04 LTS、x86_64 / aarch64、Docker Engine + Compose v2 插件**，提供 API、可选 nginx 消费者入口、可选 Cloudflare Tunnel 的独立部署方案。适用于评估低流量的 1 核 / 1 GB VPS；**不是经过容量认证的“一键生产安装”**。

原有 [原生 VPS 方案](../vps/README.md) 保留不变，仍可选择 Rust 二进制 + 宿主机 nginx + systemd。本目录不接管原生服务、迁移数据或自动停用其他部署；两套方案默认使用相同宿主机端口，不能不作调整就同时运行。

> 本目录的脚本与镜像定义可能仍在修订。本文描述目标部署契约，不把中间草稿中的旧镜像名、源码静态文件挂载或不等待健康状态的启动方式当作最终接口。使用前应确认当前文件与本文一致，并完成末尾的静态回归及真实 Docker 验收；文中的命令不是已执行成功的记录。

## 1. 范围与安全边界

- 这是 EcoRight **消费者客户端/API 的部署**，不是通用爬虫框架，不提供抓取调度、代理池或任意网页采集能力。
- 视觉推理使用远程服务；不要在这台 1 GB VPS 上再运行视觉模型。默认 `mock` 仅用于检查路由和启动，不提供真实分类。
- 无需独立 PostgreSQL、MySQL、Redis 或其他数据库。图片、元数据、数据集、设置和事件存放在 `data/` 文件树中；备份需要保持这些文件的一致性。
- `install.sh` **只检查 Docker/Compose，不自动安装 Docker**；不自动开放防火墙、配置 DNS/TLS、创建 Tunnel、创建 swap、安排定时任务或转存异机备份。
- Docker daemon、root、具有 Docker socket 权限或 `docker` 组权限的用户，均属于受信任的宿主机管理员。Docker 组通常等同于 root 权限，不能把它当作普通低权限运行组。
- 非 root 容器、只读根文件系统和网络隔离用于降低应用受侵后的影响，**不能防御 VPS 提供商、宿主机 root 或被控制的 Docker daemon**。这些主体仍可读取磁盘、容器环境和内存中的密钥。若需要抵御服务商访问，应重新评估信任模型，而不是依赖容器或同机加密。
- 以 root 执行部署脚本和构建时，源码、Dockerfile、Compose、脚本及其父目录都必须可信，不能允许非受信任账户修改。不要对来历不明的仓库直接执行 `sudo` 部署。

## 2. 服务、端口与网络

```text
默认：
  VPS 环回 127.0.0.1:3006 ──→ api:3006

--edge：
  SSH 转发 / 宿主机 HTTPS 代理
          ↓
  VPS 环回 127.0.0.1:8086 ──→ web:8086 ──→ api:3006

--tunnel：
  消费者 HTTPS → Cloudflare → cloudflared ──→ http://web:8086
                                                  ↓
                                               api:3006
  管理 HTTPS（Access）→ Cloudflare → cloudflared ──→ http://web:8086
                                                       ↓ Host=admin.ecoright.net
                                                    api:3006

  ingress 网络：cloudflared、web
  backend 网络：web、api
  cloudflared 不直接加入 backend；nginx 按 Host 将管理域名路由到 API。
```

| 模式 | 启动服务 | 宿主机默认入口 |
| --- | --- | --- |
| 无参数 | `api` | `127.0.0.1:3006` |
| `--edge` | `api`、`web` | 上述 API + `127.0.0.1:8086` |
| `--tunnel` | `api`、`web`、`cloudflared` | 同上；另建立出站隧道，不额外发布公网端口 |

- API 在**容器内**监听 `0.0.0.0:3006`，以便 web 访问；宿主机映射仍为 `127.0.0.1:3006`。两者不是同一安全边界。
- web 在容器内监听非特权端口 `8086`，宿主机映射默认 `127.0.0.1:8086`。Tunnel 的消费者和管理 hostname origin 均填 **`http://web:8086`**，不能填容器内的 `localhost:8086` 或 `localhost:3006`；管理 hostname 使用 `admin.ecoright.net` 的 Host 路由到 API 的 `3006`。
- API 只加入 `backend`；cloudflared 只加入 `ingress`；web 加入两者。Tunnel 不直接加入 API 网络，而由 web/nginx 按 Host 把 `admin.ecoright.net` 请求代理到 `api:3006`。
- `admin.ecoright.net` 是独立管理入口，不是消费者 server 的放行路径。nginx 根据 Host 将该域名代理到 API；消费者 App/官网域名仍拒绝 `/admin`、`/api/admin`、`/api/evaluate` 和 `/uploads/`。
- `admin.ecoright.net` 下的管理页面与管理 API 都应由 Cloudflare Access 的 hostname 级策略保护；nginx 仅转发 `/admin/*`、`/api/admin/*`、`/health` 和 `/privacy`，其余路径返回 `404`。Access 负责入口访问控制，应用仍必须配置 `ADMIN_TOKEN`；管理 API 不可匿名访问。管理 HTML 本身不是鉴权层。
- 这里的 backend/ingress 是 Docker 网络分段，不代表 API 禁止出站联网：API 仍需访问远程模型服务。不要未经验证将 backend 改为禁止外联的网络。
- 默认 nginx 根据 `Host` 区分 App 与官网；未知 Host/localhost 进入 App，模板中的 `ecoright.net` / `www.ecoright.net` 进入官网。使用自己的官网域名时修改 `nginx.conf` 并**重建 web 镜像**，不要把改模板误当成已更新运行容器。

**没有公网 IP也可以用 Tunnel 提供消费者和管理 HTTPS 入口**，前提是 VPS 能访问所需的外网服务，并且你有可管理的 Tunnel、域名及 DNS。若既不开放公网入口、也不使用 Tunnel，则用 SSH 本地转发访问；若 VPS 也不能被 SSH 直连，需自行提供 VPN、跳板机等管理通道。脚本不替你建立这些网络。

## 3. 镜像与目录职责

### 镜像契约

API 使用多阶段构建：

1. `rust:1.88-bookworm` 构建 locked release，默认单任务，避免在小机器上并行编译多个 Rust 任务。
2. `debian:bookworm-slim` 运行，安装 CA 证书和 `curl`，复制 API 二进制、规则种子、管理页面及隐私页。
3. 以 **UID/GID `10001:10001`** 运行，不把编译工具链带入运行镜像。

API 与 web 两个最终镜像都在 `/usr/share/licenses/ecoright/` 随附
`LICENSE-MIT`、`LICENSE-APACHE`、`LICENSE-CONTENT`、`TRADEMARKS.md`
和 `THIRD_PARTY_NOTICES.md`。发布前分别构建并检查两个 target；不能只检查 builder。

API 镜像引用固定采用：

```text
ecoright-vps-docker-api:${ECORIGHT_VERSION:-local}
```

这是 Docker 镜像名称与标签，不表示有一个已由本项目配置好的远程 registry。脚本本地构建；推送私有镜像仓库需自行配置。

web 是同一 Dockerfile 中独立的 **`web` 构建 target**，由 Compose 构建为单独镜像。nginx 配置、App、官网及所需公开静态资源打包进镜像，**不从仓库的 `web/`、`downloads/` 或 `nginx.conf` 绑定挂载运行文件**。静态资源或 nginx 配置改变后要重新构建并替换 web 容器。发布包需要的下载文件也应在构建前核对，不要假定私有 APK 自动进入镜像。

构建完成后，API 和 web 的运行文件都由镜像提供，运行不依赖 Rust 源码或仓库静态目录。但仍需保留 Compose、环境文件、脚本、部署状态及 `data/`；**本方案把数据放在部署目录内，不能直接删除整个 checkout 来“清理源码”**。

| 本目录中的位置 | 职责 |
| --- | --- |
| `Dockerfile`、`Dockerfile.dockerignore` | 多阶段构建；过滤私密配置、数据和无关构建产物 |
| `compose.yml` | 服务、端口、网络、健康检查、日志及资源限制 |
| `nginx.conf` | web 构建输入；消费者路由与官网 Host 分流 |
| `.env` | Compose 插值和部署设置；含可选 `TUNNEL_TOKEN`，按密钥文件保护 |
| `.api.env` | 仅由 API 的 `env_file` 注入；管理员令牌、模型密钥及 API 运行设置 |
| `data/` | 挂载到 API 的 `/var/lib/ecoright`；持久化业务数据，UID/GID 10001 可写 |
| `backups/` | root 私有本地备份；不是异机副本 |
| `.state/`、`.cache/`（如脚本使用） | 部署状态或本地缓存；不是业务数据，勿未检查就删除 |

Docker 镜像、构建缓存、容器日志另占 Docker data-root 的空间，不等同于本目录的 `.cache/`。密钥文件必须排除在 Git 和 Docker 构建上下文外；不要用 `COPY . .`、构建参数或镜像层保存真实令牌。

## 4. 准备 VPS

以下示例假定完整可信源码位于 `/opt/ecoright-docker`。请先将你审核的源码放到该位置，并确认执行目录及配置不允许非受信任用户写入。此路径只是示例，不是脚本会自动创建的安装前缀。

先人工确认机器、磁盘、内存、现有端口和 Docker：

```bash
uname -m
free -h
swapon --show
df -h /
sudo ss -ltnp
sudo docker version
sudo docker compose version
sudo docker info
```

- Docker 应来自你信任的安装渠道，需有支持 `docker compose up --wait` 的 Compose v2 插件。`docker-compose` v1 不是替代接口。
- 若未安装 Docker，先按官方适合 Ubuntu 的说明独立安装并审核 daemon 配置，再运行本目录脚本。不要盲目执行远程脚本并管道到 root shell。
- 原生 VPS、Pi、macOS 方案或其他应用可能占用 `3006` / `8086`，先协调，不要自动停止不属于本部署的进程。
- 1 GB RAM 本机构建可能 OOM，需要预留数 GB 以上可用磁盘，并视机器条件人工配置 swap，或直接使用后文的外部同架构构建。单任务不保证链接阶段内存足够；swap 也不保证成功。
- 宿主机不需要安装 Rust 或 Node 才能运行镜像；本地构建工具链在 builder 镜像中。镜像构建仍需下载基础镜像、系统包和 Cargo 依赖。

初始化不会启动服务：

```bash
cd /opt/ecoright-docker
sudo bash deploy/vps_docker/install.sh
sudoedit deploy/vps_docker/.env deploy/vps_docker/.api.env
```

`install.sh` 检查 Docker/Compose，准备私有配置和持久化目录，首次为 `.api.env` 生成随机 `ADMIN_TOKEN`；已有配置应保留。两份环境文件均使用 `0600`，备份目录只允许 root 访问。已有数据迁入时，仍需人工核对**整个数据树**的数值属主，不能只检查顶层目录。

## 5. 分开配置 Compose 和 API

### `.env`：部署参数

保留默认环回地址，按实际需要调整标签和资源设置：

```dotenv
ECORIGHT_VERSION=local
API_BIND=127.0.0.1
API_PORT=3006
WEB_BIND=127.0.0.1
WEB_PORT=8086
API_MEMORY_LIMIT=512m
WEB_MEMORY_LIMIT=96m
TUNNEL_MEMORY_LIMIT=96m
TUNNEL_TOKEN=
```

标签可以改成自己记录的版本，例如 `20261210-1`。明确标签便于审计，但标签本身可被覆盖，不等同于不可变镜像摘要；应另外记录成功镜像 ID，并保留回滚所需镜像。Cloudflared 生产镜像也建议使用验证过的固定版本或摘要，而非长期依赖 `latest`。

`TUNNEL_TOKEN` 只放此文件，不放 `.api.env`。虽然它不是 API 密钥，仍可授权连接隧道，必须保密。

### `.api.env`：应用密钥

保留自动生成的非空管理员令牌。默认 `LLM_PROVIDER=mock` 可先验收部署；真实分类使用自己的远程视觉 API，例如：

```dotenv
ADMIN_TOKEN=替换为你自己的长随机令牌
LLM_PROVIDER=openai
LLM_POOL_ENABLED=0
LLM_BASE_URL=https://your-vision-api.example/v1
LLM_MODEL=your-vision-model
LLM_API_KEY=your-api-key
LLM_TIMEOUT=60
LLM_MAX_RETRIES=3
ECORIGHT_STORE_UNCONSENTED=false
ECORIGHT_DEFAULT_CONSENT=false
ECORIGHT_STORE_PROMPT=false
ECORIGHT_STORE_RAW_RESPONSE=false
```

不要原样复制示例令牌覆盖已生成的随机值。需要轮换时可在可信终端运行 `openssl rand -hex 32`，再通过编辑器写入。模型池的 `LLM_EP_<n>_*` 和密钥引用方式参见仓库根目录 `.env.example`，相关变量都应放入 **`.api.env`**，不要把根目录环境模板整份复制到部署 `.env`。

- `localhost` 在 API 容器中指 API 容器自己，不是 VPS 宿主机或你电脑上的模型服务；生产示例应使用可从容器访问的 HTTPS endpoint。
- 两份文件按 Compose 的 env 格式书写，使用 `NAME=value`，不要 `source`、不要写 shell 命令或 `export`。带 `$` 等特殊字符的值应按 Compose 规则正确引用，并在不泄露值的前提下验证。
- Compose 在 `environment` 中固定容器监听、数据路径和管理鉴权设置；不要靠 `.api.env` 关闭鉴权或将持久化路径改到未挂载位置。
- 配置不因修改文件而自动进入已有容器；`docker compose restart` 不会重新加载 `env_file`，应重建容器，见更新章节。
- 不要将完整 `docker compose config`、`docker inspect` 或环境变量输出贴进工单；它们可能包含 API 密钥和 Tunnel token。结构检查用 `config --quiet`。

```bash
cd /opt/ecoright-docker/deploy/vps_docker
sudo chmod 0600 .env .api.env
sudo docker compose --env-file .env -f compose.yml config --quiet
```

## 6. 首次部署和本机验收

从仓库根目录执行，三种启动方式选其一：

```bash
cd /opt/ecoright-docker

# 默认：只启动 API。
sudo bash deploy/vps_docker/deploy.sh
sudo bash deploy/vps_docker/check.sh

# 或：增加 nginx 消费者入口。
sudo bash deploy/vps_docker/deploy.sh --edge
sudo bash deploy/vps_docker/check.sh --edge

# 或：配置好 Tunnel 后启动 API、web、cloudflared，详见下一节。
# sudo bash deploy/vps_docker/deploy.sh --tunnel
# sudo bash deploy/vps_docker/check.sh --tunnel
```

`deploy.sh` 的契约是：**先构建所需镜像，构建成功后再通过 Compose `up --wait` 替换并等待服务就绪**。构建失败不应主动停止现有容器；新部署失败会尝试恢复前次镜像。恢复也可能失败，不能把自动回滚当作无条件可用性保证。首次部署没有旧版本可回，失败时应检查残留状态与日志，不要宣称“已恢复”。镜像替换仍有短暂中断，不是滚动发布或零停机方案。

检查重点：

- API `/health` 正常，宿主机 API 端口仍绑定环回。
- 直接访问 API 的有效管理路由 `/api/admin/rules`，匿名请求应返回 `401`；API 根路径 `/` 不作为消费者站点提供。
- `--edge` 检查 App 同源 API 标记、nginx 健康及管理/评测/原始上传路径阻断。

这些检查**不代表真实模型调用、外网 DNS/TLS、Tunnel 公网路由或生产负载已经通过**。`check.sh --edge` 检查消费者 nginx 路由；`check.sh --tunnel` 还会用 `Host: admin.ecoright.net` 检查管理域名到 API 的本机路由和匿名管理 API 拒绝访问，但不会验证 Cloudflare Access、外部 DNS/TLS 或远端 Tunnel。修改默认端口后，应核对检查脚本是否正确读取该端口，并人工验证实际映射，不要只看到一次 PASS 就忽略差异。

在自己的电脑建立 SSH 转发：

```bash
ssh -N -L 8086:127.0.0.1:8086 -L 3006:127.0.0.1:3006 <登录用户>@<VPS地址>
```

启用 web 后访问 `http://localhost:8086/`；管理后台访问 `http://localhost:3006/admin/`，健康检查访问 `http://localhost:3006/health`。仅部署 API 时没有消费者网页，这是预期行为。若电脑端口冲突，可只改 `-L` 左侧端口。消费者页面使用同源 API；浏览器中历史保存的手动 API 地址可能需要重置。

## 7. 可选公网入口

### A. Cloudflare Tunnel：无需入站公网 IP

1. 在 Cloudflare 配置 remotely managed tunnel，取得你自己的 token；脚本不创建 Tunnel。
2. 将 token 写入部署 `.env` 的 `TUNNEL_TOKEN`，保持文件 `0600`。
3. 为消费者域名配置 HTTPS public hostname，origin 为 **`http://web:8086`**。App 域名应落入 App server；官网域名需与打包的 nginx `server_name` 一致。
4. 为 `admin.ecoright.net` 单独配置 HTTPS public hostname，origin 同样为 **`http://web:8086`**，并确保 origin request 的 Host header 保持为 `admin.ecoright.net`（不要改成 `web` 或 `localhost`）。nginx 的 `admin.ecoright.net` server 会将请求代理到 `http://api:3006`；不需要也不应把 cloudflared 接入 backend 网络或把 API 端口公开到公网。
5. 在 Cloudflare Access 中为整个 `admin.ecoright.net` hostname 配置仅允许指定邮箱/身份的策略，让策略覆盖该 hostname 下所有路径；不要只保护管理页面而遗漏 API。即使 nginx 对未列入管理白名单的路径返回 `404`，Access 仍应先对整个域名生效。
6. 保持 `.api.env` 中非空的 `ADMIN_TOKEN`。Access 与应用令牌是两层控制，不能因为启用了 Access 而关闭应用鉴权；管理 API 请求仍需携带 `X-Admin-Token`。Access 配置、策略和身份验证不由部署脚本创建，需从 Cloudflare 外实际验证。

```bash
cd /opt/ecoright-docker
sudo bash deploy/vps_docker/deploy.sh --tunnel
sudo bash deploy/vps_docker/check.sh --tunnel
cd deploy/vps_docker
sudo docker compose --env-file .env -f compose.yml logs --tail=100 cloudflared
```

从 VPS 外实际访问消费者 HTTPS 域名，确认页面/API、证书及 DNS；确认消费者 hostname 的 `/admin/`、`/api/admin/rules`、`/api/evaluate`、`/uploads/secret` 均不可用。再用未授权会话访问 `admin.ecoright.net`，确认 Cloudflare Access 拒绝或要求登录；用获准账号登录后确认 `/admin/` 与静态资源可用，并验证管理 API 无 `X-Admin-Token` 时仍返回 `401`、带有效令牌才允许访问。容器运行或本地健康检查通过不代表隧道、Access 策略或外部 DNS/TLS 已成功。日志可能含敏感信息，分享前脱敏。

Tunnel 同时承载消费者入口与独立的管理 hostname。管理路由经过 nginx 到 API，cloudflared 本身仍无法直接访问 backend 网络；`3006` 只在 VPS 宿主机环回发布。Access 是额外的边界，不替代 `ADMIN_TOKEN`，也不能防御 VPS 提供商、宿主机 root 或 Docker daemon 管理员。保留 SSH/VPN 作为故障恢复通道。

### B. 不使用 Tunnel：已有宿主机 HTTPS 代理

使用 `--edge`，让你自己管理的 HTTPS 代理在公网 `443` 终止 TLS，再转发至 `http://127.0.0.1:8086`，保留正确 Host。DNS、证书续期、防火墙和代理配置由管理员负责。若代理也是容器，容器内的 `127.0.0.1` 不指向宿主机，需另行设计可信连接方式。

**不要直接公开 3006，也不要把 8086 当作公网明文入口。** 保持 `API_BIND` / `WEB_BIND` 为环回，人工检查 IPv4/IPv6 映射和 Docker 的防火墙规则；不要假定仅靠 UFW 默认策略就能阻断 Docker 发布端口。对可信代理的真实 IP 处理要限定来源，不能无条件相信客户端 `X-Forwarded-For`。隧道或共享 NAT 下多个用户可能共用限流身份。

## 8. 更新、配置变更与回滚

### 常规一键发布（推荐）

在构建机完成 APK 后，把 APK 传到 VPS，然后在 `deploy/vps_docker` 目录运行：

```bash
sudo ./release.sh --edge \
  --apk /tmp/ecoright-0.1.0-5-release-....apk \
  --age-recipient age1...
```

使用 Cloudflare Tunnel 时把 `--edge` 换成 `--tunnel`。脚本会依次检查版本与配置、加密备份、核验并归档 APK、更新 `releases.json`、重建 API+Web、执行健康与下载校验；验证失败时尝试回滚。只更新源码或配置时可省略 `--apk`。完整说明见 [自动化发布流程](../../docs/RELEASE_WORKFLOW.md)。

### 已有部署：统一 web 端口为 8086

本方案的 web 容器监听、健康检查、Compose 容器目标端口及 Tunnel origin 均统一为 `8086`；宿主机默认仍为 `127.0.0.1:8086`。

- 检查已有 `deploy/vps_docker/.env` 中的 `WEB_PORT=8086`；安装脚本保留已有配置，不会自动覆盖旧值。有意自定义宿主机端口时可保留，但容器内部端口仍固定为 `8086`。
- 更新源码后，按当前模式执行下方完整部署流程（`--edge` 或 `--tunnel`），**重建 web 镜像并重新创建容器**；仅修改 `.env` 或执行 `docker compose restart` 不会更新镜像内的 nginx 配置和端口映射。
- Tunnel 部署还需在 Cloudflare 中把 App、官网及管理域名的 origin 都同步为 **`http://web:8086`**，管理域名继续保留 `Host: admin.ecoright.net`。这是容器间地址，不能替换为 cloudflared 容器内的 `localhost:8086`；修改宿主机 `WEB_PORT` 也不改变此 origin。
- 将容器替换与远端 origin 修改安排在同一维护窗口，随后运行 `check.sh --tunnel`（无 Tunnel 则为 `--edge`），并从 VPS 外验证域名与 Access。仓库脚本不会自动修改 Cloudflare 中的配置。
- 若迁移失败需要回滚旧 web 镜像，必须同时恢复与旧镜像匹配的 Compose 容器端口、健康检查及 Tunnel origin；下述 `rollback.sh` 仅恢复镜像，不能独立撤销这次端口迁移。

### 常规更新

升级前备份并确认旧镜像仍可用；在可信源码更新完成后，用与当前一致的模式部署：

```bash
cd /opt/ecoright-docker
sudo bash deploy/vps_docker/backup.sh
# 在这里审核、更新源码；需要时编辑 .env 中的版本标签。
sudo bash deploy/vps_docker/deploy.sh --edge
sudo bash deploy/vps_docker/check.sh --edge
```

Tunnel 部署将上面的 `--edge` 换成 `--tunnel`，并用 `check.sh --tunnel` 检查管理员 Host 路由。仅 API 部署不带模式参数。模式切换不是“多运行一次脚本就保证另一模式已卸载”；切换后应检查并显式停止不再需要的 web/cloudflared，避免残留出站隧道。不要并行运行部署、回滚或备份，即使个别脚本有锁也不应据此假定所有操作互斥。

仅修改 `.api.env` 时，可不重建镜像而重建 API 容器：

```bash
cd /opt/ecoright-docker/deploy/vps_docker
sudo docker compose --env-file .env -f compose.yml up -d --no-build --force-recreate --wait api
sudo bash check.sh
# 若同时运行 web，再执行 sudo bash check.sh --edge 并验证代理链路；Tunnel 部署使用 --tunnel。
```

此手动命令不提供 `deploy.sh` 的自动回滚流程。修改 Compose、nginx、静态页面、规则种子或基础镜像时，应审核变更影响并按完整流程部署；nginx 和网页变更必须重建 web。API 重建后也应确认 web 的上游解析与代理正常。

回滚入口：

```bash
cd /opt/ecoright-docker
sudo bash deploy/vps_docker/rollback.sh --help
sudo bash deploy/vps_docker/rollback.sh
# 若此前启用 web；Tunnel 模式将 --edge 换为 --tunnel，以检查 admin Host 路由。
sudo bash deploy/vps_docker/check.sh --edge
```

以当前脚本帮助和保存的部署状态确认模式要求，不假定 `rollback.sh` 接受与 `deploy.sh` 相同的参数。

**`rollback.sh` 只回滚镜像，不还原 `.env`、`.api.env`、Compose 配置或 `data/`。** 后台保存的设置/规则仍在 data 中，可能优先于镜像内种子；旧镜像未必兼容新版本写入的数据。数据格式变化要单独制定恢复计划，不能用镜像回滚代替数据恢复。不要清掉最后一个可用旧镜像或脚本回滚状态。

## 9. 备份、加密和异机保存

```bash
cd /opt/ecoright-docker
sudo bash deploy/vps_docker/backup.sh

# 可选：安装好 age，并用自己的公钥替换下面的占位符。
sudo bash deploy/vps_docker/backup.sh --age-recipient 'age1替换为真实接收者公钥'
```

备份契约：记录 API 原运行状态，**停止 API 后归档配置和 data**，再恢复备份前的运行状态。若原来未运行，不应因备份而自动启动。web/Tunnel 可能仍运行，期间消费者请求会暂时失败。检查脚本退出状态和服务恢复情况；恢复失败必须立即处理，不能只因生成了文件就判定备份成功。

- tar 包应包含恢复所需的部署配置和完整数据树，包括 `.env`、`.api.env` 等敏感内容；具体相对路径以实际归档清单为准。无需数据库 dump，但不能只备份图片而漏掉 JSON 元数据和 settings/events。
- 默认本地备份在 `backups/`。它包含真实 API 密钥、管理员令牌、Tunnel token 和用户照片，必须保持 root 私有权限，不能放入公开下载目录或 Git。
- `--age-recipient` 接受 **age 公钥**；加密时仍会产生短暂的明文临时归档，再生成加密结果并清理临时文件。需要足够磁盘容纳中间产物；临时清理不等于 SSD 上可证明的安全擦除。
- 解密私钥应保存在 VPS 外安全位置。不要将私钥和密文唯一副本放在同一台 VPS；不要把私钥作为命令行参数或提交进仓库。
- **同机备份不够**：整机损坏、账号失陷或服务商删除磁盘会同时丢失数据与备份。必须自行把加密备份转存异机，并定期测试解密和恢复。
- 本目录**未实现定时调度、自动异机上传、保留策略或备份告警**。需要管理员另行配置 cron/systemd timer、传输和监测；本文不把这些说成已经具备的功能。
- 镜像本体、Docker daemon 配置、宿主机 TLS 私钥、外部 DNS/Tunnel/Access 设置等，不应假定包含在业务备份中。应另保留兼容镜像与必要的基础设施恢复资料。

## 10. 安全恢复流程

没有“直接解压覆盖服务器”的自动恢复承诺。先找到与备份数据兼容的镜像，保留现场，安排维护窗口，然后人工执行：

1. 检查备份来源、完整性及保存的校验信息；需要时先解密到新建的私有空目录。
2. **先查看归档清单**，拒绝绝对路径、`..` 路径穿越、逃逸软链接/硬链接、设备文件等异常条目。不要在未经审查的 tar 上以 root 解压到 `/` 或运行目录。
3. 将可信归档解到独立的空恢复目录，先不恢复原属主或危险权限，人工核对配置和目录层次。
4. 停止 API，保持旧 data/config 的可回退副本，再把核对过的数据和配置恢复到正确位置。数据替换应避免新旧文件混杂，不能只覆盖部分 JSON。
5. 修复数值属主及私密配置权限，使用匹配镜像重建服务，再做本地和外部验收。

以下仅示范查看、解密和安全暂存，**不是一键恢复命令**。替换所有路径占位符，并根据实际压缩格式调整：

```bash
umask 077
RESTORE_DIR="$(mktemp -d)"

# 加密备份：私钥示例指向自己电脑或安全恢复机上的文件，不是 VPS 内预置文件。
age --decrypt -i /安全位置/age-identity.txt \
  -o "$RESTORE_DIR/backup.tar.gz" /备份位置/backup.tar.gz.age

# 未加密时直接指定原 tar.gz；先看清单，再决定是否解包。
tar -tzf "$RESTORE_DIR/backup.tar.gz"
mkdir "$RESTORE_DIR/unpacked"
# 只对已审核、可信的归档执行；优先用普通用户在隔离的恢复位置解包。
tar --no-same-owner --no-same-permissions -xzf "$RESTORE_DIR/backup.tar.gz" \
  -C "$RESTORE_DIR/unpacked"
```

实际还原前从部署目录停止 API：

```bash
cd /opt/ecoright-docker/deploy/vps_docker
sudo docker compose --env-file .env -f compose.yml stop api
# 此处人工保存旧现场，并还原已检查的数据和配置；不要盲目复制未知目录。
```

**数值 UID/GID 是关键**：数据最终应属于 `10001:10001`，不是恢复机上恰好叫 `ecoright` 的用户。若经过可信且隔离的 root 暂存解包而选择保留所有者，GNU tar 可使用 `--numeric-owner`，但仍须在目标位置复核。默认容器用户命名空间重映射/rootless Docker 可能改变宿主机映射；这些自定义环境需另行验证，不能机械套用宿主机 10001。

在确认 `data` 是正确目录、不是逃逸链接，且没有异常链接/挂载后，才修复目标数据树：

```bash
cd /opt/ecoright-docker/deploy/vps_docker
sudo chown -R 10001:10001 ./data
sudo chmod 0750 ./data
sudo chown root:root .env .api.env
sudo chmod 0600 .env .api.env
sudo docker compose --env-file .env -f compose.yml config --quiet

# 例：此前为 edge；Tunnel 改为 --profile tunnel，仅 API 则去掉 profile。
sudo docker compose --env-file .env -f compose.yml --profile edge up -d --no-build --wait
sudo bash check.sh --edge
```

不要把 `chmod -R 777` 当作权限修复。还应检查数据子目录/文件权限、管理员令牌及模型配置；若备份曾泄露，轮换相关凭据。最后验证历史记录、图片、设置、真实分类及异机备份是否可继续使用，并保留恢复演练记录。

## 11. 资源、日志与清理

默认内存限制为 API **512m**、web **96m**、Tunnel **96m**。这是容器硬限制，不是对 1 GB 主机的容量保证：宿主机、Docker daemon、内核、构建进程和其他服务还需内存；镜像构建也不受 API 运行容器的 512m 上限保护。超过限制可能 OOM、重启或失败。CPU 限制、PID 限制同样不构成并发吞吐承诺。

服务采用只读根文件系统、受限的 tmpfs、`cap_drop: ALL`、`no-new-privileges`、PID 上限及有界 Docker 日志。业务写入仅应进入 API 数据挂载。基础镜像升级后，应确认 nginx 仍能以预期权限写自己的 tmpfs；不要为解决错误就添加 `privileged` 或 Docker socket 挂载。

```bash
cd /opt/ecoright-docker/deploy/vps_docker
sudo docker compose --env-file .env -f compose.yml ps
sudo docker compose --env-file .env -f compose.yml logs --tail=100 api
sudo docker compose --env-file .env -f compose.yml logs --tail=100 web
sudo docker stats --no-stream
sudo docker system df
sudo du -sh data backups
free -h
df -h /
sudo ss -ltnp
```

日志默认采用 `json-file` 轮转，API 和入口服务的模板默认每文件 `10m`、保留 `3` 份，可通过 `.env` 调整。它只约束这些容器的日志，不约束 data、备份、构建输出或宿主机其他日志。真实分类前后检查内存、OOM 和错误率；大图片解码、批量请求、慢模型和重试都可能放大占用。nginx 限流不是用户鉴权或模型费用配额，应单独考虑滥用保护。

### 部署成功后的保守清理

不要删除整个 checkout 根目录：活动 Compose 文件、密钥和持久化数据都在 `deploy/vps_docker/` 中。API/web 的程序、管理页、规则种子、App 和官网已经打包进镜像；源码目录不参与当前容器运行。若确认 VPS checkout 是可从本地/GitHub 恢复的源码副本，且其中其他目录没有被其他服务使用，可以删除 `deploy/vps_docker/` 以外的 checkout 内容。

| 内容 | 清理建议 |
| --- | --- |
| `deploy/vps_docker/.env`、`.api.env`、`compose.yml` | 必须保留：重建容器、重启部署及密钥配置所需 |
| `deploy/vps_docker/data/` | 必须保留：用户图片、历史、规则和后台配置等持久化数据 |
| `deploy/vps_docker/downloads/` | 保留：官网 APK 等下载内容的实际绑定挂载目录；不是仓库根目录 `downloads/`。目录需为 `0755`，Web 容器以 UID 101 读取，`install.sh`/`deploy.sh`/`stage-mobile-release.py` 会自动设置 |
| `deploy/vps_docker/backups/` | 不自动删除；先验证异机副本和恢复能力，再单独制定保留策略 |
| `deploy/vps_docker/.state/`、全部脚本、Dockerfile、nginx 配置和模板 | 保留以支持维护、检查、备份、回滚及后续构建 |
| 当前 api/web/cloudflared 容器、镜像，api/web `:rollback` 镜像 | 保留；不要只因某镜像暂未被运行容器使用就删除 |
| checkout 根目录下除 `deploy/` 以外的源码、文档、`.git/`、构建产物 | 在确认没有其他用途后可清理；会失去 VPS 本地源码和 Git 历史，但当前镜像运行不受影响 |
| `deploy/` 下除 `deploy/vps_docker/` 以外的目录 | 可由专用选项清理；先确认这些目录不包含其他部署的数据或正在使用的配置 |
| `deploy/vps_docker/` 整个目录 | 必须保留；其中包含 Compose、私密配置、数据、下载文件及维护/恢复脚本 |
| Docker builder 缓存/基础镜像/卷/网络 | 不在源码清理范围内，见下节；不要全局 prune |
| Docker builder 缓存/基础镜像/卷/网络 | 不在自动清理范围内，见下节 |

提供独立脚本 `cleanup.sh`，需要 Ubuntu 的 `python3` 和 Docker Compose v2；仅使用 `--remove-source` 的 Git 安全模式时才需要 Git 元数据。**默认仅预览**；Docker 操作只针对确认属于本部署的停止容器或本项目 api/web 旧镜像标签，不会停止运行中的服务，不使用强制删除或全局 prune。

从仓库根目录执行：

```bash
# 只检查、列出候选对象，不做任何删除。
sudo bash deploy/vps_docker/cleanup.sh --report

# 预览所选 Docker 清理项目。
sudo bash deploy/vps_docker/cleanup.sh \
  --remove-stopped-containers --remove-old-images

# 执行上述清理，需在终端输入 DELETE 确认。
sudo bash deploy/vps_docker/cleanup.sh --apply \
  --remove-stopped-containers --remove-old-images

# 清理已从可信本地/GitHub 保留的源码副本：预览 checkout 中将删除的全部路径。
sudo bash deploy/vps_docker/cleanup.sh --remove-checkout-extras

# 确认只保留 deploy/vps_docker/ 后执行，需在终端输入 DELETE SOURCE。
sudo bash deploy/vps_docker/cleanup.sh --apply --remove-checkout-extras

# 仅供完整 Git checkout 使用的窄范围模式；导出源码无 .git 时不要用此模式。
sudo bash deploy/vps_docker/cleanup.sh --remove-source

# 清理后验收；仅 API 或 edge 部署按实际模式去掉/更换 --tunnel。
sudo bash deploy/vps_docker/check.sh --tunnel
```

`--remove-checkout-extras` 适用于源码导出副本：只保留 `deploy/vps_docker/`，删除 checkout 根目录下所有其他文件/目录，以及 `deploy/` 下其他部署方案。预览会列出全部候选路径；应用前要求输入 `DELETE SOURCE`。如果候选符号链接、挂载点或与任一 Docker 容器的 bind mount 重叠，脚本会拒绝执行。确认前请自行检查清单，并确认其他部署目录和本地 Git 历史确实不需要；删除后，VPS 上只保留运行和维护本 Docker 部署所需的文件，源码更新/重建需重新同步源码。数据、密钥、下载和备份目录均位于保留的 `deploy/vps_docker/` 内，不会删除。

`--remove-source` 是更窄的 Git 安全模式：只逐个删除白名单内 **Git 已跟踪且无修改的普通文件**，保留 `.git/`、未跟踪文件和部署目录。它不适用于 ZIP/导出源码。

镜像清理保留 Compose 当前配置引用的镜像、所有容器引用的镜像（包括停止容器和其他项目）及 `:rollback` 对应的全部镜像 ID；仅删除其余 api/web 旧标签。删除标签可能不释放共享层空间。无标签镜像和构建缓存不自动清理。如先清理了停止容器，可再次预览旧镜像候选。

执行前应确认用户数据/密钥有可恢复副本，并避免同时运行部署、备份、回滚或其他 Docker 管理操作。脚本默认交互确认；无人值守可显式添加 `--yes`，但它不会替代 `--apply` 或清理选项。此脚本不自动备份，不保证磁盘释放量，也不自动验证公网 DNS/Tunnel/Access。

### 构建缓存：不要全局 prune

运行镜像不需要构建缓存，但缓存位于 Docker builder 中，可能与其他项目共享。

- **不要运行全局 `docker system prune -a`、不带范围的 builder prune、volume prune 或自动删除所有镜像**来给本项目腾空间；可能影响其他应用、回滚镜像和数据。
- 可以预先创建本项目独占的 Buildx builder，并明确让后续构建使用它；只有确认 builder 确为专用后，才清理该 builder 的缓存。
- 若当前构建使用共享/default builder，不要声称已隔离清理。先查看 Docker 占用，再按明确的镜像 ID、缓存记录和保留计划人工选择删除，不动运行镜像和回滚镜像。

专用 builder 的可选示例，要求已安装 Buildx 并确认 Compose 支持选择 builder：

```bash
sudo docker buildx create --name ecoright-vps-only --driver docker-container
sudo docker buildx inspect ecoright-vps-only --bootstrap
cd /opt/ecoright-docker/deploy/vps_docker
sudo docker compose --env-file .env -f compose.yml build --builder ecoright-vps-only api web

# 仅在确认上面的 builder 没有承载其他项目、部署通过且旧镜像已保留后执行。
sudo docker buildx du --builder ecoright-vps-only
sudo docker buildx prune --builder ecoright-vps-only
```

手动选择 builder 的构建不代表 `deploy.sh` 自动使用同一 builder；需核对当前脚本与 Compose 配置。删除缓存会使下次编译重新下载/构建，不会清理用户图片。`data/` 和 `backups/` 只能按业务保留策略管理，不是缓存。

## 12. 低内存替代：外部同架构构建，再 save/load

如果 VPS 无法编译，在另一台资源充足、**原生 CPU 架构与目标 VPS 一致**的 Linux Docker 主机构建。例如 x86_64 对 x86_64、aarch64 对 aarch64；这里不承诺交叉编译或在 1 GB VPS 上使用 QEMU。macOS 可使用匹配目标架构的 Linux VM/Docker builder，但 macOS 本机 Rust 二进制不能直接拿来运行。

构建机使用相同可信源码与部署模板，准备本机配置但不要复制生产密钥。指定目标版本并核对平台：

```bash
# 构建机：从可信仓库根目录进入。
cd /构建机源码/EcoRight/deploy/vps_docker
# 先按模板准备此构建机的 .env/.api.env，使用测试密钥，并设置相同 ECORIGHT_VERSION。
sudo docker compose --env-file .env -f compose.yml build --pull api web

# 从最终 Compose 配置提取实际镜像名，避免猜测 web 镜像标签。
# 只输出镜像字段，不把完整配置（含密钥）打印到终端。
WEB_IMAGE="$(sudo docker compose --env-file .env -f compose.yml config --format json \
  | python3 -c 'import json,sys; print(json.load(sys.stdin)["services"]["web"]["image"])')"
API_IMAGE="$(sudo docker compose --env-file .env -f compose.yml config --format json \
  | python3 -c 'import json,sys; print(json.load(sys.stdin)["services"]["api"]["image"])')"
sudo docker image inspect --format '{{.Os}}/{{.Architecture}} {{.Id}}' "$API_IMAGE" "$WEB_IMAGE"
sudo docker image save -o /安全输出目录/ecoright-images.tar "$API_IMAGE" "$WEB_IMAGE"
sha256sum /安全输出目录/ecoright-images.tar
```

用自己的安全通道传输镜像 tar 和所需部署文件，不传生产密钥进构建机。校验和可检测传输损坏，不能代替可信来源或签名。Tunnel 模式还需要可拉取的匹配架构 cloudflared 镜像；离线环境应单独保存/传输它及所需依赖。

目标 VPS 先运行 `install.sh`、配置自己的 `.env` / `.api.env`，确保镜像标签匹配，再加载并使用 **`--no-build`**：

```bash
sha256sum /安全接收目录/ecoright-images.tar
sudo docker image load -i /安全接收目录/ecoright-images.tar
cd /opt/ecoright-docker/deploy/vps_docker
sudo docker compose --env-file .env -f compose.yml config --quiet
# 示例：edge 模式；仅 API 去掉 profile，Tunnel 改为 tunnel。
sudo docker compose --env-file .env -f compose.yml --profile edge up -d --no-build --wait
sudo bash check.sh --edge
```

**不要随后直接运行会重新构建的 `deploy.sh` 来验证外部镜像。** 这条手动 save/load 路径不自动建立脚本的前次镜像记录或自动回滚保证；升级前应自行记录当前 API/web 镜像 ID、保留它们并设计恢复命令，再替换容器。不要假定手动启动一次后 `rollback.sh` 就一定能回到原版。

## 13. 常见问题

| 现象 | 检查方向 |
| --- | --- |
| `docker` 或 `docker compose` 不存在 | 先独立安装受信任的 Engine/Compose 插件；install 不自动安装 |
| 构建被 `Killed`、返回 137 | 内存、内核 OOM、swap、其他负载；改用外部同架构构建 |
| `up --wait` 参数不存在 | 升级到支持该参数的 Compose v2，不以后台启动成功替代健康等待 |
| API `Permission denied` | 核对挂载路径、数值 UID/GID 10001 和子目录权限；不要 chmod 777 |
| API 启动后不健康 | 看 API 日志、管理员令牌、数据权限和镜像架构；健康检查不调用真实模型 |
| `exec format error` | 镜像与 VPS CPU 架构不匹配；重新在匹配架构构建 |
| 网页或 nginx 修改不生效 | 运行的是打包 web 镜像；重建并替换 web，不依赖仓库静态文件挂载 |
| 网页正常但 API 502 | API 健康、backend 网络、nginx 上游解析及重建状态；不要公开管理端口绕过 |
| 检查通过但分类不真实/失败 | mock、模型视觉能力、远程密钥、额度、超时和 API 容器出站网络 |
| Tunnel 连接但公网不通 | public hostname、DNS、origin `http://web:8086`、管理域名的 Host header、nginx Host 分流和 Access 策略 |
| 管理域名显示消费者页面或 404 | 检查 Tunnel origin request 的 Host 是否为 `admin.ecoright.net`，并重建 web 镜像使当前 nginx 配置生效 |
| 多人使用被限流 | 隧道/NAT 可能共享来源 IP；先验证可信代理设计，再调整限流 |
| 从外网无法连 3006/8086 | 默认环回绑定的预期结果；用 SSH、Tunnel 或受控 HTTPS 入口 |
| 回滚后规则/密钥没恢复 | 回滚仅镜像；配置与 data 需从兼容备份另行恢复 |
| 镜像构建完磁盘仍紧张 | 分别检查 builder 缓存、旧镜像、日志、data、backups；禁止全局盲目 prune |

## 14. 开发者验证与验收清单

在仓库根目录运行约定的静态/模拟回归入口：

```bash
python3 scripts/test-vps-docker-deploy.py
```

若该测试入口仍在修订或尚未提供，应把它视为**待完成的验证项**，不能写成已通过；也不要用原生的 `test-vps-deploy.py` 冒充 Docker 回归。静态测试不会证明真实 VPS 上能完成镜像构建、低内存运行、网络隔离、Tunnel 或备份恢复。

正式发布前至少在目标环境验证：

- [ ] 默认模式只启动 API，3006 仅环回；`--edge` / `--tunnel` 启动正确服务，8086 也仅环回。
- [ ] API 最终镜像名为 `ecoright-vps-docker-api:${ECORIGHT_VERSION:-local}`；运行镜像含 CA/curl、UID/GID 10001，无 Rust 构建工具链依赖。
- [ ] web 为独立打包镜像，无仓库静态目录挂载；API/web 在无源码目录依赖时仍能提供完整运行文件。
- [ ] API 只在 backend、Tunnel 只在 ingress、web 在两者；管理 hostname 通过 nginx Host 路由到 API，未把 API 端口直接暴露给 Tunnel 或公网。
- [ ] 构建失败不替换旧容器；部署等待健康；失败恢复和手动镜像回滚经过演练，配置/data 不被误回滚。
- [ ] `.env` 与 `.api.env` 分离、私有、不进构建上下文；只读、cap drop、日志轮转和内存/PID 限制生效。
- [ ] 消费者同源 API 可用；匿名管理 API 拒绝访问；公网管理/评测/原始上传路径被阻断。
- [ ] 实际图片分类、并发和峰值内存经过验证，mock PASS 不作为生产容量依据。
- [ ] 备份期间 API 停止并恢复原状态；明文/age 备份可校验、可解密，并在隔离环境按数值 UID 10001 恢复。
- [ ] 已安排独立的异机保存、定时调度、监测和恢复演练；没有把同机文件误当灾难恢复保障。

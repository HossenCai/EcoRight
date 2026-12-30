# Ubuntu VPS：原生构建与部署

面向 **Ubuntu Server 24.04 LTS、x86_64 / aarch64**。适合 1 核 / 1 GB RAM /
30 GB SSD 的低流量 VPS：可以在 VPS 本机单任务编译，再清理构建缓存；运行时只需
**Rust release 二进制 + 宿主机 nginx + systemd**，不用 Docker、Python、Node 或数据库。

这里提供的是部署工具，不是已对所有 VPS 环境验证的托管安装服务。1 GB 内存的编译
可能需要 swap，且仍可能失败；生产容量须用实际照片和并发实测。模型推理应放在外部，
不要在这台 1 GB VPS 上运行视觉模型。默认 `mock` 仅用于验证部署，不提供真实分类。

## 运行结构与端口

```text
浏览器 HTTPS :443 → HTTPS 入口 / 隧道 → nginx 127.0.0.1:8086
                                         ├─ App 静态文件
                                         ├─ 官网（按 Host 区分）
                                         └─ 消费者 API → Rust 127.0.0.1:3006
管理员 → SSH 本地转发 → 127.0.0.1:3006/admin/
```

- 前端默认 `8086`、后端默认 `3006`，与 Pi / macOS 方案一致。
- **默认两者都只监听环回地址**。安装脚本不开放云防火墙、UFW，不申请证书、不建立
  隧道、不修改 SSH、不停用已有 nginx 站点。首次安装 nginx 的系统包可能启动 Ubuntu
  默认站点；请在云防火墙限制入口后再安装，并人工检查默认站点。
- nginx 在 `8086` 提供同源消费者 API 代理。官网 `ecoright.net` / `www.ecoright.net`
  和 App `app.ecoright.net` 共用同一端口，按请求 `Host` 选择；`localhost` 或未知 Host
  默认进入 App。没有额外的官网端口。实际使用自己的域名时修改已安装配置。
- 管理页、管理 API、评测和 `/uploads/` 不经消费者 nginx 公开。后端 `3006` 保持
  环回监听；**不要将其改为 `0.0.0.0`，也不要直接开放公网 3006**。

## 目录与文件职责

| 位置 | 内容 |
| --- | --- |
| 源码中的 `deploy/vps/` | 本文档、构建/部署/检查/备份/回滚脚本、配置模板 |
| `deploy/vps/.cache/target/` | 可清理的 Cargo 构建缓存，不是运行目录 |
| `deploy/vps/app/<时间>-<随机值>/` | 构建生成的运行包；`app/current` 指向最近成功构建 |
| `/opt/ecoright/releases/<版本>/` | root 所有、只读的已安装运行文件 |
| `/opt/ecoright/current`、`previous` | 当前版本、上一个通过检查的版本符号链接 |
| `/opt/ecoright/downloads/` | 可选官网 APK 下载；不会因版本切换被删除 |
| `/etc/ecoright/ecoright.env` | 管理令牌及模型密钥，默认 root:root、0600 |
| `/var/lib/ecoright/` | uploads、dataset、settings、events；独立于源码与版本 |
| `/var/backups/ecoright/` | root 私有备份，含敏感数据和配置 |
| `/etc/nginx/sites-available/ecoright` | 已安装 nginx 站点，由 sites-enabled 符号链接启用 |
| `/etc/systemd/system/ecoright.service` | 非 root 后端服务，日志进入 journal |

服务账户 `ecoright` 不允许登录；nginx 只能读取公开静态资源，不能读取数据或密钥。
systemd 限制后端对系统目录的写入，仅 `/var/lib/ecoright` 和私有临时目录可写。
后端的工作目录为 `/opt/ecoright/current`，因此能找到 `web/admin/`、`web/privacy.html`。
数据路径、规则路径、API 环回端口和强制管理鉴权由 unit 的 `ExecStart` 固定，不从
`.env` 读取覆盖。不要给 `ecoright` 服务账户安装编译工具链。

## 1. 检查 VPS 与准备源码

通过普通 sudo 用户登录。以下安装命令会修改这台 VPS，先确认它是目标服务器。

```bash
uname -m                 # x86_64 或 aarch64，不只是“64 位”
cat /etc/os-release      # Ubuntu 24.04
free -h
swapon --show
df -h /
```

将可信项目源码上传到普通用户的目录，或从自己的项目仓库克隆；例如放在
`~/src/EcoRight`。**不要**放入 `/opt/ecoright`、`/var/lib/ecoright` 或以 root 编译。

```bash
cd ~/src/EcoRight
sudo ./deploy/vps/install.sh
```

脚本安装 nginx、C 编译依赖、curl、rsync 等工具，创建服务用户和目录，生成随机
`ADMIN_TOKEN`。它不会安装 Rust、不会创建 swap，也不会启动 EcoRight。
已有配置和 systemd/nginx 文件会保留，避免覆盖域名、TLS 或密钥修改。
新版本模板有变化时需人工对比已安装文件，再运行 `systemctl daemon-reload` /
`nginx -t` 并应用；**重复运行 install.sh 不是强制覆盖配置的升级命令**。

## 2. 1 GB 内存：按需配置 swap

如果已有合适的 swap，不必再创建。编译建议额外预留至少数 GB 磁盘空间；实际构建
缓存可能更大，先观察 `df -h`。swap 可缓冲峰值，不能代替内存，也不能保证链接成功。
部分 VPS 不允许 swap；遇到 `Operation not permitted` 请联系服务商或改为外部构建。

以下是**人工选择执行**的 2 GB 示例，仅适用于常见 ext4 / XFS 文件系统，不适用于
Btrfs、ZFS、网络盘等；先用 `findmnt -no FSTYPE /` 检查。不会自动写入 `/etc/fstab`。

```bash
# 仅在没有 /swapfile-ecoright 文件且磁盘充足时执行。
# noclobber 防止误覆盖已有文件；失败后不要不检查就重跑。
sudo bash -c 'umask 077; set -o noclobber; dd if=/dev/zero bs=1M count=2048 status=progress > /swapfile-ecoright'
sudo mkswap /swapfile-ecoright
sudo swapon /swapfile-ecoright
swapon --show
```

如需重启后保留，经检查 `/etc/fstab` 没有同一路径条目后，备份该文件，再用
`sudoedit /etc/fstab` 添加一行：

```fstab
/swapfile-ecoright none swap sw 0 0
```

这会占用 2 GB SSD。不要在内存紧张时直接 `swapoff`；也不要把 swap 当作可随意删除
的普通构建缓存。本文不自动修改 `vm.swappiness` 等全局内核参数。

## 3. 安装 Rust 并以普通用户构建

需要 Rust **1.88+**，可用受信任来源的更新 stable。Ubuntu 24.04 默认 apt 包的
版本可能不满足要求，先检查 `cargo --version` / `rustc --version`。
未安装时可从官方 rustup 下载脚本，查看后再以普通用户执行，**不要 sudo**：

```bash
RUSTUP_SETUP_DIR="$(mktemp -d)"
curl --proto '=https' --tlsv1.2 -fsS https://sh.rustup.rs -o "$RUSTUP_SETUP_DIR/rustup-init.sh"
less "$RUSTUP_SETUP_DIR/rustup-init.sh"
sh "$RUSTUP_SETUP_DIR/rustup-init.sh" --profile minimal --default-toolchain stable
. "$HOME/.cargo/env"
```

本机构建：

```bash
cd ~/src/EcoRight
./deploy/vps/build-binary.sh
```

- 默认 `CARGO_BUILD_JOBS=1`，只构建 `ecoright-api` 的 locked release。
- Cargo registry 保存在当前用户的 Cargo home，target 保存在 `deploy/vps/.cache/target`。
- 生成的运行包包含二进制、`rules/`、管理页面、App、官网和隐私页；不打包配置、数据、
  构建工具或测试照片。`SHA256SUMS` 供人工核对二进制；它不是来源签名。
- 构建失败不会停止现有服务。1 核机器首次构建可能较慢，建议使用 `tmux` 等保持会话；
  不承诺固定构建时长。`-j 1` 仍无法避免单个编译/链接任务的内存峰值。
- 不支持通过该脚本交叉编译；需要匹配当前 VPS 的 CPU 架构与 Linux 运行库。

## 4. 配置远程模型并部署

```bash
sudoedit /etc/ecoright/ecoright.env
```

默认 mock 可先完成上线自检。真实分类改为视觉模型的远程 OpenAI 兼容接口，例如：

```dotenv
LLM_POOL_ENABLED=0
LLM_PROVIDER=openai
LLM_BASE_URL=https://your-vision-api.example/v1
LLM_MODEL=your-vision-model
LLM_API_KEY=your-api-key
```

模型池的 `LLM_EP_<n>_*` 等变量也支持，格式参见根目录 `.env.example`。所有运行时
密钥只放在 `/etc/ecoright/ecoright.env`，不要复制到运行包或提交到 Git。
这是 **systemd EnvironmentFile** 格式：用 `NAME=value`，不要写 `export`、`$(...)`
或 `$OTHER_VARIABLE`；变量不会按 shell 规则展开，脚本也不会 `source` 密钥文件。
保留生成的非空 `ADMIN_TOKEN`，它保护管理 API；管理 HTML 本身不是登录保护层。

```bash
sudo ./deploy/vps/deploy.sh
sudo ./deploy/vps/check.sh
sudo systemctl status ecoright.service --no-pager
```

部署会复制运行文件、原子切换 `current`、重启后端、reload nginx，并检查健康、匿名
管理鉴权、前端同源标记与路径隔离。失败时尝试恢复原版本；若旧版本也无法启动，
须立即检查日志，不应把自动恢复视为无条件保证。首次失败会停止新服务，不留错误的
`current` 指针。配置和持久化数据不参与代码回滚。

**不会执行真实图片分类或调用模型**，因此检查通过不等于密钥、模型视觉能力或容量
已经验证。初次部署后请用自己的测试图片手动验收。

## 5. 从自己电脑访问（尚不开放公网）

在自己的电脑执行：

```bash
ssh -N -L 8086:127.0.0.1:8086 -L 3006:127.0.0.1:3006 <登录用户>@<VPS地址>
```

- App：`http://localhost:8086/`
- 管理后台：`http://localhost:3006/admin/`
- API 健康：`http://localhost:3006/health`

如果电脑本机端口已被其他服务占用，可将 `-L` 左侧改成 `8087` / `3007`；右侧仍为
VPS 的 `8086` / `3006`。App 通过 nginx 同源请求 API，所以本地转发端口改变也能使用。
浏览器曾保存的手动 API 地址会覆盖默认值，必要时在设置里改回当前 App 地址。
管理令牌在 VPS 的 `/etc/ecoright/ecoright.env` 中，用编辑器查看，不要粘贴到公开日志。

## 6. 正式公网 HTTPS：两种选择

### A. HTTPS 隧道 / 已有反向代理（保持内部 8086）

保持模板的 `127.0.0.1:8086`。将 App 和官网域名的隧道 origin 指向
`http://localhost:8086`，并保留原始 `Host`。修改已安装 nginx 中的 `server_name` 为
自己的域名：App 与官网是不同域名、同一个前端端口。

可参考 [Pi 的 Cloudflare Tunnel 指南](../pi/CLOUDFLARE.md) 的域名和 Access 思路，
但本方案是 systemd / 宿主机 nginx，**不要照搬其中的 Docker 命令或 Pi 数据路径**。
公网 DNS、隧道、Access 策略需在相应平台配置，脚本不会代办。

管理后台优先继续使用 SSH。如果确需管理域名，origin 为 `http://localhost:3006`，
必须先配置强制访问控制（如 Cloudflare Access），再发布；不能只依赖静态管理页的
令牌输入框，也不能在消费者域名上代理 `/api/admin/`。

### B. VPS nginx 直接终止 TLS（公网标准 80/443）

适合已有域名且 DNS 指向 VPS 的情况。不要将 `8086` 改为公网明文入口。
在已安装配置的**两个 server 块**中保留 `listen 127.0.0.1:8086;`，另外添加
`listen 80;`，并将 `server_name` 改为自己的 App / 官网域名。仅当机器有 IPv6 且
需要提供 IPv6 服务时再添加相应监听。不要与已有站点的域名、default_server 冲突。

```bash
sudoedit /etc/nginx/sites-available/ecoright
sudo nginx -t
sudo systemctl reload nginx
sudo apt-get install certbot python3-certbot-nginx
# 将以下域名替换为自己的、DNS 已生效的域名；只申请实际使用的域名。
sudo certbot --nginx --redirect -d app.example.com -d example.com -d www.example.com
sudo certbot renew --dry-run
```

按服务商云防火墙和现有 UFW 策略允许 `80/443`；先确保 SSH 管理仍可连接，**不要
不加检查地启用/重置 UFW**。HTTP-01 验证需要 80 可达；证书续期同样需要有效配置。
Ubuntu 默认站点是否保留应由管理员检查后决定，安装脚本不删除其他站点。

Certbot 可能把同块的内部 8086 入口也改为 HTTPS 重定向，导致自检失败。推荐把
公网 80 的重定向拆成独立 server 块，保留原 8086 的 HTTP 页面/API 路由，443
server 保留相同的消费者白名单和官网隔离规则。不要把单一的 `location /api/`
通配转发用于简化 TLS 配置。修改后 `nginx -t` 并验证内外两种入口。

自定义官网域名后，自检需显式传入新的 Host（部署与回滚也会调用该检查）：

```bash
sudo env CHECK_SITE_HOST=example.com ./deploy/vps/check.sh
sudo env CHECK_SITE_HOST=example.com ./deploy/vps/deploy.sh
# 如需回滚：sudo env CHECK_SITE_HOST=example.com ./deploy/vps/rollback.sh
```

公网入口是 443，应用内部仍保留 8086 / 3006，不冲突。不要开放公网 3006。
若前面还有代理，日志/限流默认看到的可能是代理 IP；仅在明确可信代理网段时配置
nginx real_ip，不能无条件信任任意客户端提交的 X-Forwarded-For。

## 更新、回滚与配置变更

```bash
cd ~/src/EcoRight
git pull
./deploy/vps/build-binary.sh          # 普通用户；完成构建前不停止现有服务
sudo ./deploy/vps/deploy.sh           # 安装新版本、检查、保留上一版
sudo ./deploy/vps/rollback.sh         # 需要时恢复 previous，数据和配置不回滚
```

仅调整模型配置：编辑 env 后 `sudo systemctl restart ecoright.service`，再运行
`check.sh`。规则在后台保存后，`/var/lib/ecoright/settings/rules.json` 会优先于
版本中的 `rules/` 种子文件；回滚二进制不会撤销后台保存的规则。数据格式有变化的
版本升级应先备份，不能假设任意旧二进制都兼容新数据。

构建、部署与备份各有并发锁。部署/回滚失败保留失败版本用于诊断，不自动删除文件。
每次更新也不会自动套用新的 nginx / unit 模板：需人工比较并合并，然后检查、reload。
如需修改固定端口与目录，要同时调整 unit、nginx、检查脚本；此方案默认维护统一端口，
不提供额外的 `API_PORT` / `WEB_PORT` 配置层。

## 日志、资源与磁盘管理

```bash
sudo journalctl -u ecoright.service -n 100 --no-pager
sudo journalctl -u ecoright.service -f
systemctl show ecoright.service -p MemoryCurrent -p CPUUsageNSec
free -h
df -h /
sudo du -sh /var/lib/ecoright /opt/ecoright/releases /var/backups/ecoright
sudo ss -ltnp
```

- nginx 模板对消费者 API 默认限制为每 IP 每秒 2 个请求、burst 5，以及该 App 虚拟
  主机最多 2 个同时处理的代理连接，超限返回 429；这是小主机的保守资源保护，
  不是用户鉴权，也不是严格的推理队列。长时间模型请求、批量图片仍可能造成内存峰值。
  身处同一 NAT 或隧道后的用户可能共享限流，需结合实际架构和压测调整。
- 上传限制 25 MB；解码后的图像可能远大于文件体积，不能用这个限制推算内存上限。
- 没有设置一个未经实测的 `MemoryMax` 强行保证容量。需要硬限制时用 systemd
  drop-in，先压测，观察 OOM 和重启行为；swap 也不能替代请求侧容量控制。
- nginx 系统日志通常由 Ubuntu logrotate 管理，安装后确认；systemd journal 的
  磁盘配额由宿主机管理员设置，脚本不会为一个应用覆盖全局日志策略。
- 图片、数据集、事件、备份都会持续增长，需要定期检查并制定保留/导出策略。
  不要随意删除元数据文件或只删图片，否则可能破坏记录与文件的一致性。

### 编译成功后清理缓存

**先确认服务已通过检查、必要文件已复制到 `/opt/ecoright`，再清理。**

```bash
cd ~/src/EcoRight
cargo clean --manifest-path Cargo.toml --target-dir deploy/vps/.cache/target
```

这不会删除 `/opt/ecoright`、`/etc/ecoright` 或 `/var/lib/ecoright`。Cargo 下载缓存
和工具链在普通用户目录，按需保留；移除后下次构建要重新下载。脚本不会自动卸载
编译器或批量删除 `$HOME/.cargo`，避免影响其他项目。

源码与 `deploy/vps/app` 在部署后也不是运行依赖。若要删除整个源码目录，先检查并
把本目录的脚本/模板/README 单独保存到受信任的管理目录，例如 `/opt/ecoright-tools`。
`check.sh`、`backup.sh`、`rollback.sh` 和 `deploy.sh --bundle` 可从那里运行；
`build-binary.sh` 则仍需完整源码，不能从工具副本直接构建。

版本和旧运行包也会占磁盘。可用 `readlink -f /opt/ecoright/current`、
`readlink -f /opt/ecoright/previous` 及 `ls -ld /opt/ecoright/releases/*` 对比后
**人工删除确认不用的版本**；不要删除 current 或 previous 指向的目录。这里只提供
检查说明，不提供自动递归删除脚本。以后可重新获取可信源码更新部署。

## 备份与恢复

```bash
sudo ./deploy/vps/backup.sh
```

脚本短暂停止后端以获取一致数据，归档 `/var/lib/ecoright`、`/etc/ecoright`、已安装
站点和 unit，验证归档可读后恢复原运行状态。可能会有短暂访问失败；恢复服务失败
会返回错误，需立即处理。备份保存在 `/var/backups/ecoright`，root 私有权限，包含
照片和真实 API 密钥。**备份不是异机副本，请加密后转存到 VPS 外部**。
下载 APK、二进制版本、TLS 私钥、其他站点、systemd drop-in 需按自己的情况另行备份。

恢复时先部署兼容的运行版本；停止服务、检查归档清单，将归档解到单独的恢复目录，
人工核对后还原数据和配置、修复属主与权限，再 `daemon-reload`、`nginx -t`、重启和
运行 `check.sh`。不要对未经检查的归档直接以 root 解压覆盖 `/`。数据恢复不会由
`rollback.sh` 自动完成。

## 常见问题

| 情况 | 检查 / 处理 |
| --- | --- |
| 编译被 `Killed` | `free -h`、swap、`journalctl -k`；确认 jobs=1，减少其他负载，仍失败则外部构建 |
| 空间不足 | 分别检查 target、Cargo registry、旧版本、数据、备份；先检查再清理，不删运行数据冒充缓存 |
| Cargo 版本太旧 | 以普通用户升级 Rust；`cargo --version`、`rustc --version`，不要 sudo cargo |
| `GLIBC_* not found` / 架构错误 | 在同 VPS 构建，或提供架构与运行库兼容的 Linux 包；macOS 产物不能直接运行 |
| 后端起不来 | `journalctl -u ecoright.service`；检查 env 格式、非空令牌、数据目录权限和 3006 端口 |
| 8086 / 3006 已占用 | 先用 `ss -ltnp` 确认进程；不要停止不属于本项目的服务，协调部署位置或端口 |
| 公网无法访问 8086 | 默认就是环回监听；使用 SSH/HTTPS 隧道，或按正式 TLS 步骤配置 80/443 |
| 真实分类失败但检查通过 | 默认 mock；配置视觉模型并用测试图片验收，检查远程 API 密钥/额度/网络 |
| 官网检查失败 | 自定义域名时传 `CHECK_SITE_HOST`；确认 Host 分流及 8086 未被 TLS 配置重定向 |
| 静态页正常但 API 502 | 后端状态、3006、nginx 白名单和上游日志；不要通过公开管理端口来绕过问题 |

## 本地验证（开发者）

```bash
python3 scripts/test-vps-deploy.py
```

静态/模拟回归不代表已在真实 Ubuntu VPS 完成 apt、swap、systemd、TLS 或低内存编译。
部署前按自己的网络和备份要求审阅脚本。当前方案不自动做数据库迁移、DNS、证书、
防火墙或远程主机操作。

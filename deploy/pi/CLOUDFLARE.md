# 通过 Cloudflare Tunnel 发布到公网

树莓派部署在局域网（`192.168.1.100`），Cloudflare Tunnel 让它**不需要公网 IP、
不需要路由器端口映射**就能通过 HTTPS 域名访问：`cloudflared` 从 Pi 主动向外建立
加密隧道，Cloudflare 边缘把公网请求转发进来。

## 方案与安全边界

```
手机 / 浏览器
     │ HTTPS
     ▼
Cloudflare 边缘（TLS、WAF、Access）
     │ 加密隧道（Pi 主动出站，无需开放入站端口）
     ▼
Pi 上的 cloudflared
     ├── app.ecoright.net   → localhost:8086  nginx：用户端 + API 白名单 + /health
     │                                       （图片走按会话鉴权的 history image 端点）
     ├── ecoright.net       → localhost:8086  nginx：官网（静态页 + APK 下载 + /privacy）
     └── admin.ecoright.net → localhost:3006  API + 管理后台（图片走 /api/admin/images；必须由 Cloudflare Access 保护）
```

`ecoright.net` 和 `app.ecoright.net` 指向同一个 nginx 容器，靠 `Host` 头分流：
官网只提供静态页面、安装包下载和隐私政策，不转发任何 API。

两条硬规则：

1. **管理后台必须走 Access。** `admin.ecoright.net` 指向 `3006`，该端口同时提供
   管理页面和全部 API。没有 Access 就等于把后台公开在公网上，`ADMIN_TOKEN`
   只保护 `/api/admin/*`，不保护页面本身。
2. **不要给 `localhost:3006` 建不带 Access 的公共主机名。** 手机 App 和网页都
   走 `app.ecoright.net`（`8086`），由 nginx 的白名单转发它们需要的接口。

公网入口只有 `app.ecoright.net`、`ecoright.net`（公开）和 `admin.ecoright.net`
（Access 保护）。`3006` 默认只绑定本机回环地址，`8086` 可供局域网访问；
两者都无需在路由器上做任何端口转发。

**已有隧道迁移：** Pi 的 `install.sh` 不会覆盖已有 `.env`。先确认
`deploy/pi/.env` 中 `WEB_PORT=8086`、`API_PORT=3006` 并运行
`./deploy/pi/deploy.sh` 重新创建容器，再更新 Zero Trust 控制台或现有
`/etc/cloudflared/config.yml`：用户端/官网 origin 为 `http://localhost:8086`，
管理端 origin 为 `http://localhost:3006`。命令行配置修改后验证并重启
`cloudflared`；既有隧道不会因仓库模板更新而自动改端口。自定义端口须与实际映射一致。

## 前置条件

- 一个已接入 Cloudflare 的域名（NS 已指向 Cloudflare；免费套餐即可）。
- Pi 能访问外网 `443`（当前部署已满足）。
- 已经在 Pi 上部署成功：`curl http://localhost:3006/health` 返回 `OK`。

## 方法 A：Zero Trust 控制台（推荐，命令最少）

### 1. 创建隧道

1. 打开 Cloudflare Dashboard → **Zero Trust** → **Networks** → **Tunnels**。
2. **Create a tunnel** → 选择 **Cloudflared** → 名称填 `ecoright-pi` → Save。
3. 选择 **Debian** / **64-bit**，复制页面给出的安装命令，在 Pi 上执行：

   ```bash
   sudo cloudflared service install <TUNNEL_TOKEN>
   ```

   > 这串 token 是隧道凭据，等同密码：不要提交到仓库、不要发到聊天里。
   > 万一泄露，在控制台删除隧道并重建即可作废。

4. 回到控制台，连接状态应为 **Healthy**。Pi 上确认：

   ```bash
   sudo systemctl status cloudflared
   ```

### 2. 添加两个公共主机名

在隧道的 **Public Hostname** 页签依次添加：

| Subdomain | Domain | Path | Service | URL |
| --- | --- | --- | --- | --- |
| `app` | `ecoright.net` | 留空 | `HTTP` | `localhost:8086` |
| `admin` | `ecoright.net` | 留空 | `HTTP` | `localhost:3006` |
| 留空（根域） | `ecoright.net` | 留空 | `HTTP` | `localhost:8086` |
| `www` | `ecoright.net` | 留空 | `HTTP` | `localhost:8086` |

- 根域和 `www` 可选：只填 `ecoright.net` 也能用，但用户常直接输 `www.ecoright.net`，
  建议一起加上。`www` 目前不做 301 跳转，两个主机名返回同一个页面。
- 根域的 Public Hostname 填法：Subdomain 留空、Domain 选 `ecoright.net`。

- Service 选 **HTTP**（隧道内部走明文回环，公网这一段由 Cloudflare 负责 TLS）。
- 保存后 Cloudflare 会自动创建对应的 DNS 记录，不需要手动加 CNAME。

### 3. 用 Access 保护管理后台

1. **Zero Trust** → **Access** → **Applications** → **Add an application**
   → **Self-hosted**。
2. Application name：`EcoRight Admin`；Session duration：`24 hours`。
3. Public hostname 填 `admin.ecoright.net`，路径留空（保护整个主机名）。
4. **Add a policy**：Action `Allow`，Include → `Emails` → 填你自己的邮箱。
   登录方式保持默认的 **One-time PIN** 即可，也可以接 Google/GitHub。
5. Save。用无痕窗口访问 `https://admin.ecoright.net/admin/`，应先要求邮箱验证码，
   验证后才看到管理后台。

> Access 免费版最多 50 个用户，足够内部使用。需要多个管理员时在策略里追加邮箱。

## 方法 B：命令行管理（可选）

适合想把配置纳入版本管理的场景。配置模板见
[`cloudflare/config.yml.example`](cloudflare/config.yml.example)。

```bash
# 1. 安装 cloudflared（64 位 Raspberry Pi OS）
sudo mkdir -p --mode=0755 /usr/share/keyrings
curl -fsSL https://pkg.cloudflare.com/cloudflare-main.gpg \
  | sudo tee /usr/share/keyrings/cloudflare-main.gpg >/dev/null
echo "deb [signed-by=/usr/share/keyrings/cloudflare-main.gpg] \
https://pkg.cloudflare.com/cloudflared $(lsb_release -cs) main" \
  | sudo tee /etc/apt/sources.list.d/cloudflared.list
sudo apt update && sudo apt install -y cloudflared

# 2. 浏览器授权（会打印一个链接，可在任意设备打开并选择域名）
cloudflared tunnel login

# 3. 创建隧道，记下输出的 Tunnel ID
cloudflared tunnel create ecoright

# 4. 写入配置
sudo mkdir -p /etc/cloudflared
sudo cp deploy/pi/cloudflare/config.yml.example /etc/cloudflared/config.yml
sudo nano /etc/cloudflared/config.yml          # 改成你的域名和 Tunnel ID
sudo cp ~/.cloudflared/<TUNNEL_ID>.json /etc/cloudflared/
sudo cloudflared tunnel ingress validate

# 5. 绑定域名
cloudflared tunnel route dns ecoright app.ecoright.net
cloudflared tunnel route dns ecoright admin.ecoright.net
cloudflared tunnel route dns ecoright ecoright.net      # 官网根域
cloudflared tunnel route dns ecoright www.ecoright.net  # 官网 www（可选）

# 6. 安装为开机自启的系统服务
sudo cloudflared service install
sudo systemctl enable --now cloudflared
sudo systemctl status cloudflared
```

Access 策略仍在控制台按「方法 A 第 3 步」配置，命令行不管理 Access。

## 让客户端用上公网地址

先把本仓库的改动同步到 Pi 并重新部署（会更新前端和 nginx 配置）：

```bash
cd EcoRight && git pull
./deploy/pi/deploy.sh
```

### 网页

代码已更新：页面通过 **HTTPS** 打开时默认把 API 指向**同源**
（`https://app.ecoright.net`），由 nginx 转发白名单接口，不再拼接 `:3006`。
因此 `https://app.ecoright.net/` 开箱即用。Docker nginx 的本地 HTTP 入口
`http://<Pi局域网IP>:8086/` 也默认使用同源 API，自定义 `WEB_PORT` 后仍保持
同源；原生 Python 静态服务则不代理 API，默认直连后端 `3006`。

如果之前手动保存过服务器地址，`localStorage` 里的旧值会覆盖默认值：
打开 **Settings → Server**，填 `https://app.ecoright.net`（**不要带端口**）→ Save。
仍异常时可在浏览器控制台执行 `localStorage.removeItem('ecoright_settings_v2')`
后刷新。

### 手机 App

正式包的 API 地址在构建时写入 `EXPO_PUBLIC_API_BASE`，必须重新打包：

```bash
# iOS：先把 eas.json 里 preview 的 EXPO_PUBLIC_API_BASE 改成
#      https://app.ecoright.net，然后：
npx --yes eas-cli@latest build --platform ios --profile preview

# Android：
./scripts/android-build.sh --api-base https://app.ecoright.net
```

- 不要加 `--allow-cleartext`，公网必须 HTTPS。
- 手机 App 与网页使用同一个主机名，`/health` 已加入 nginx 白名单，
  App 设置页的「测试」会返回 `OK`。
- 装好后在 App 设置页确认服务器地址是 `https://app.ecoright.net`。

## 官网与 APK 下载

官网源码在 `web/site/`，`deploy.sh` 会把它同步到 `app/web/site`，由 nginx 的第二个
server block（`server_name ecoright.net www.ecoright.net`）提供。页面内置
English / 中文 / Bahasa Melayu / தமிழ் 四种语言，右上角切换，选择保存在
`localStorage`，也可以用 `?lang=zh` 直接指定。

新构建的 APK/IPA 不进 Git。先按[构建与产物交接指南](../../docs/BUILD.md#mobile-artifact-handoff)
核对包内版本、构建号、签名和 SHA-256，再以明确版本文件名手动放到 Pi：

```bash
# 示例为本次经过核验的 Android 新包，不使用通配符挑选旧包
scp /absolute/path/to/ecoright-0.1.0-5.apk \
  pi@192.168.1.100:~/EcoRight/downloads/ecoright-0.1.0-5.apk

# 更新源码里的 web/site/assets/releases.json 对应条目后再部署
# deploy.sh 将 downloads/ 同步到 app/downloads/，并同步官网配置
cd ~/EcoRight && ./deploy/pi/deploy.sh
```

页面只展示发布配置中与当前源码版本一致、且文件存在的版本化下载：
`https://ecoright.net/download/ecoright-0.1.0-5.apk`。配置最初为 `null`，
不提供旧测试包；新包核验和上传完毕后再启用。HEAD 成功不证明签名或版本正确，
应重新下载官网与 GitHub 两份文件比较 SHA-256。iOS IPA 还受签名、描述文件和
设备注册限制，不能因为放到官网就声称任意 iPhone 可安装。

页面底部会显示联系邮箱。如果浏览器里看到的是 `[email protected]`，说明 Cloudflare
的 Email Address Obfuscation 生效了：在 **Security → Settings** 里筛选
`Client-side abuse`，关闭 **Email Address Obfuscation**；或用 API
`PATCH /zones/{zone_id}/settings/email_obfuscation`，body 为 `{"value":"off"}`。
它只改写展示文本，不影响 `mailto:` 链接。

## 验证

在任意联网设备上执行（把域名换成你的）：

```bash
curl -sS -o /dev/null -w '%{http_code}\n' https://app.ecoright.net/            # 200
curl -sS https://app.ecoright.net/health                                       # OK
curl -sS -o /dev/null -w '%{http_code}\n' https://app.ecoright.net/admin       # 404
curl -sS -o /dev/null -w '%{http_code}\n' https://app.ecoright.net/api/admin/stats  # 404
curl -sS -o /dev/null -w '%{http_code}\n' https://admin.ecoright.net/admin/    # 302/403（Access 登录页）

# 官网
curl -sS -o /dev/null -w '%{http_code}\n' https://ecoright.net/                # 200
curl -sS -o /dev/null -w '%{http_code}\n' https://www.ecoright.net/            # 200
curl -sS -o /dev/null -w '%{http_code}\n' https://ecoright.net/privacy         # 200
curl -sS -o /dev/null -w '%{http_code}\n' https://ecoright.net/api/classify    # 404（官网不转发 API）
# 仅在新包已核验、上传并启用后：应为 200 + attachment
curl -sSI https://ecoright.net/download/ecoright-0.1.0-5.apk
```

再在浏览器里用 `https://app.ecoright.net/` 完整上传一张照片，确认分类流程走通。

## 常见问题

**`1033` / 隧道未连接**
连接器没起来：`sudo systemctl status cloudflared`、
`sudo journalctl -u cloudflared -n 50`。确认 Pi 能访问外网 443，系统时间正确。

**`502 Bad Gateway`**
隧道通了但源站不可达：在 Pi 上 `curl -sS http://localhost:8086/` 和
`curl -sS http://localhost:3006/health`，再用 `docker compose ps` 看容器状态。

**`524`（源站超时）**
Cloudflare 免费套餐的源站响应上限约 **100 秒**。分类请求超过该时间会被截断：
查看 `docker compose logs --tail 50 api`，确认是模型响应慢还是请求排队。
必要时降低模型延迟或缩短提示词。

**上传返回 `413`**
Cloudflare 免费/Pro 套餐请求体上限 100 MB，nginx 是 25 MB。两处都够用时仍报 413，
检查是否改过 `deploy/pi/nginx.conf` 的 `client_max_body_size`。

**Access 登录反复跳转**
允许浏览器使用 `*.cloudflareaccess.com` 的 Cookie，换无痕窗口重试；
系统时间偏差过大会导致验证失败。

**网页仍然请求 `:3006`**
旧版页面或保存过的服务器地址。强制刷新（Ctrl/Cmd+Shift+R），并在
Settings → Server 改为 `https://app.ecoright.net`。

**手机 App 报 Network error**
确认构建时写入的是 `https://app.ecoright.net`，且证书有效；
`curl https://app.ecoright.net/health` 应返回 `OK`。HTTP 地址在正式包里会被拒绝。

**通过 `app.ecoright.net` 打开 `/admin` 是 404**
这是有意设计：管理后台只走 `admin.ecoright.net`，用户端入口不转发管理路径。

## 维护

```bash
sudo systemctl status cloudflared     # 运行状态
sudo systemctl restart cloudflared    # 重启连接器
sudo journalctl -u cloudflared -f     # 实时日志
sudo apt update && sudo apt install --only-upgrade cloudflared
```

- 隧道与连接器会随 Pi 开机自启并自动重连，不需要额外守护进程。
- 后端/前端更新仍用 `./deploy/pi/deploy.sh`，与隧道互不影响。
- 想临时快速测试、且没有域名时，可运行
  `cloudflared tunnel --url http://localhost:8086`，会得到一个随机的
  `*.trycloudflare.com` 地址；它**没有 Access、地址不固定**，仅用于测试，
  不要用来暴露管理后台。

## 安全检查清单

- [x] `admin.ecoright.net` 已配置 Access 策略，未登录访问会被拦截。
- [x] `ecoright.net` / `www.ecoright.net` 指向 `8086`，只提供官网静态页、APK 下载和 `/privacy`。
- [ ] 没有为 `localhost:3006` 创建不带 Access 的公共主机名。
- [ ] `deploy/pi/.env` 中的 `ADMIN_TOKEN` 保持随机值，未提交到仓库。
- [ ] 隧道 token 未出现在文档、聊天或提交记录中；泄露后已重建。
- [ ] 建议在 Cloudflare **Security → WAF → Rate limiting** 给
      `/api/classify` 和 `/api/upload` 加限流（例如每 IP 每分钟 30 次），
      防止被刷模型额度或占满磁盘。
- [ ] 路由器没有为 `3006`/`8086` 做端口映射。

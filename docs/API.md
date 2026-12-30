# EcoRight API 文档

## 概述

EcoRight REST API 提供垃圾分类识别服务，支持图片上传、AI 分析、批量处理、历史记录与数据集管理。

**基础URL:** `http://localhost:3006`

**客户端接入:** iOS/Android 开发客户端默认直连 API 服务 `3006`，不加载消费者
Web 页面；也可将构建时 API 地址配置为 Docker nginx 消费者入口（默认 `8086`）
或部署的 HTTPS 消费者 API 源。原生 `scripts/serve-web.py` 在 `8086` 仅提供静态
页面，不代理 API，浏览器默认直连同一主机的 `3006`。Docker nginx 用户端则默认
使用当前页面的同源 API 地址，自定义 `WEB_PORT` 后也保持同源；nginx 只代理
消费者白名单端点。API 容器内部同为 `3006`（默认 `3006:3006`），根目录/Pi/macOS nginx 内部
为 `80`（默认 `8086:80`）；VPS Docker nginx 内部为 `8086`（默认 `8086:8086`）。图片经会话鉴权的 `/api/history/:file_id/image`
读取，不直接公开 `uploads/`。管理页与 `/api/admin/*` 不通过消费者入口暴露。

**所有请求都需要:**
- `Content-Type: application/json` (JSON端点)
- `Content-Type: multipart/form-data` (文件上传端点)

**请求体上限:** 所有端点共用 25MB 的请求体上限（`MAX_REQUEST_BODY_BYTES`）。
超过上限时服务端在读取 multipart 期间返回 `400`，此时客户端可能还没传完，
iOS 会把中断的上传报告为网络错误；客户端应先把照片压缩到远低于该值。

**管理端点鉴权:** `/api/admin/*` 需要请求头
`X-Admin-Token: <ADMIN_TOKEN>`。若服务端未设置 `ADMIN_TOKEN`，启动会失败。仅在回环地址上显式设置
`ECORIGHT_INSECURE_LOCAL_ADMIN=true` 才允许本地开发免认证。管理认证不再接受查询参数令牌；
旧客户端必须改用 `X-Admin-Token`。管理图片由带此请求头的 fetch 获取 Blob 显示。
消费者图片暂兼容 `session_id` 查询参数；随包 nginx 日志只记录 `$uri`，API trace
不记录查询串，图片代理关闭 error log 以防错误日志泄漏查询参数。自行配置的代理、
CDN 和监控还需禁止 query/referrer 等敏感日志及认证头记录。

**客户端上下文请求头:** `X-Session-Id`、`X-User-Id`、`X-Platform`、
`X-App-Version`、`X-Training-Consent`、`X-Client-Id`、`X-Device-Model`、
`X-OS-Version`。这些值会写入训练数据记录。`X-Session-Id` 同时是消费者历史
记录的隔离键：列表、详情、图片和删除都只作用于该会话自己的扫描。

---

## 核心API端点

### 1. 健康检查

#### GET /health
检查API服务状态

**请求:**
```bash
curl http://localhost:3006/health
```

**响应:**
```text
OK
```

---

### 2. 图片分类

#### POST /api/classify
上传图片进行垃圾分类识别

**请求:**
```bash
curl -X POST http://localhost:3006/api/classify \
  -F "image=@/path/to/image.jpg" \
  -F "text=optional description"
```

**参数:**
| 字段 | 类型 | 必需 | 描述 |
|------|------|------|------|
| image | file | 是 | JPG或PNG图片，最大10MB |
| text | string | 否 | 用户的问题或补充说明；会随规则一起进入提示词，模型需在 reason / instructions 中回答 |
| lang | query | 否 | 语言：en或zh（默认：en） |

**响应示例:**
```json
{
  "success": true,
  "file_id": "550e8400-e29b-41d4-a716-446655440000",
  "file_url": "/api/history/550e8400-e29b-41d4-a716-446655440000/image?session_id=9a7d...",
  "results": [
    {
      "item": "plastic bottle",
      "item_zh": "塑料瓶",
      "category": "Recyclable",
      "category_zh": "可回收物",
      "bin": "Blue bin",
      "bin_color": "blue",
      "reason": "Clean plastic bottles can be recycled",
      "reason_zh": "干净的塑料瓶可以回收",
      "instructions": "Remove cap and label, rinse clean",
      "instructions_zh": "移除瓶盖和标签，冲洗干净",
      "confidence": 0.95
    }
  ],
  "processing_time_ms": 2456,
  "record_id": "3f0c2b1a-...",
  "session_id": "9a7d...",
  "message": "Successfully classified 1 item(s)"
}
```

`record_id` 用于后续反馈和会话关联；`session_id` 由客户端提供或由服务端生成。
失败请求（LLM 错误、超时）也会写入数据集，`result.success = false`。

**可选表单字段:** `session_id`、`user_id`、`platform`、`app_version`、
`consent`、`voice_transcript`、`client_meta`（JSON 字符串）。请求头优先于表单字段。

---

### 3. 批量分类

#### POST /api/batch/classify
批量上传多张图片进行分类

**请求:**
```bash
curl -X POST http://localhost:3006/api/batch/classify \
  -F "images=@image1.jpg" \
  -F "images=@image2.jpg" \
  -F "images=@image3.jpg"
```

**响应:**
```json
{
  "success": true,
  "total": 3,
  "completed": 3,
  "failed": 0,
  "results": [
    { "file_id": "...", "results": [...] },
    { "file_id": "...", "results": [...] },
    { "file_id": "...", "results": [...] }
  ]
}
```

---

### 4. 查询分类历史

#### GET /api/history
获取**当前会话**的分类历史记录。必须携带 `X-Session-Id`；缺失时返回空列表，
不会回退到“全部记录”。其他会话的扫描不会出现在结果中。

**请求:**
```bash
curl -H "X-Session-Id: $SESSION_ID" http://localhost:3006/api/history
```

**查询参数:** `limit`（默认 50，最大 200）、`offset`、`category`。

**响应:**
```json
{
  "success": true,
  "total": 25,
  "items": [
    {
      "file_id": "550e8400-e29b-41d4-a716-446655440000",
      "file_url": "/api/history/550e8400-e29b-41d4-a716-446655440000/image?session_id=9a7d...",
      "uploaded_at": "2026-10-29T10:30:00Z",
      "original_filename": "bottle.jpg",
      "file_size": 184320,
      "record_id": "3f0c2b1a-...",
      "session_id": "9a7d...",
      "text_query": "Can I recycle this?",
      "category": "Recyclable",
      "results": [ { "item": "plastic bottle", "category": "Recyclable", "...": "..." } ]
    }
  ]
}
```

历史列表字段为 `items`，包含 `results` 与
`record_id`，历史详情可直接重放。`file_url` 是会话作用域的图片地址；`<img>`
标签无法设置请求头，因此该地址把随机的 `session_id` 作为查询参数携带。该地址
等同于对应会话的读取凭证，不要公开分享或写入日志。

#### GET /api/history/:file_id
获取当前会话中单个分类详情，返回
`{ "success": true, "item": { ... , "metadata": { ... } } }`。不属于当前会话的
`file_id` 返回 `{ "success": false, "item": null }`。

#### GET /api/history/:file_id/image
读取扫描图片。需要 `X-Session-Id` 请求头，或 `?session_id=` 查询参数；只有上传
该图片的会话可以读取，否则返回 `404`。响应体为图片字节。

#### DELETE /api/history/:file_id
删除当前会话的单次扫描：图片、sidecar、对应数据集记录、关联会话与反馈。
不属于当前会话的 `file_id` 返回 `404`，不会删除任何数据。

#### DELETE /api/history
清空**当前会话**的全部扫描与关联数据，返回
`{ "success": true, "deleted": <n> }`。其他会话的数据保持不变。

> 管理后台需要查看全量记录时，使用 `/api/admin/dataset` 与
> `/api/admin/dataset/export`（需要 `X-Admin-Token`），它们不属于消费者入口。

---

## 规则管理 API

规则有两层作用：

- **结构化规则**（物品 + 条件 → 类别 / 垃圾桶 / 原因 / 指导）用于 `/api/rules` 查询，
  并渲染进分类提示词的 “Classification rules” 段。
- **`guidance` 自由文本**会原样追加到提示词，适合用自然语言表达难以结构化的规则。
  它与结构化规则冲突时以 `guidance` 为准。

分类请求每次都从内存中的实时规则集构建提示词，因此后台保存后**下一次分类立即
生效**，无需重启。首次保存后 `ECORIGHT_DATA_DIR/settings/rules.json` 成为权威
来源；`rules/*.md` 只作为首次启动的种子（删除规则后不会因重启而复活）。若规则集
和 `guidance` 都为空，提示词会回退到内置的 Singapore 规则摘要。

### 9. 查询规则（公开）

#### GET /api/rules

按物品名和可选条件查询规则结果。

```bash
curl "http://localhost:3006/api/rules?item=塑料瓶&conditions=干净"
```

```json
{
  "success": true,
  "item": "塑料瓶",
  "outcomes": [
    {
      "category": "Recyclable",
      "category_zh": "可回收物",
      "bin": "蓝色桶",
      "bin_color": "blue",
      "reason_en": "Clean PET plastic can be recycled",
      "reason_zh": "干净的PET塑料可以回收",
      "instructions_en": "Empty, rinse and remove the label",
      "instructions_zh": "倒空、冲洗并撕掉标签"
    }
  ],
  "message": "Found 1 matching rules"
}
```

#### GET /api/rules/all

返回规则摘要列表（不含原因/指导全文）。

```json
{
  "success": true,
  "rules_count": 25,
  "rules": [
    {
      "item_name": "塑料瓶",
      "item_name_en": "Plastic Bottle",
      "conditions_count": 1,
      "category": "Recyclable",
      "bin": "蓝色桶"
    }
  ]
}
```

### 管理端点

以下端点需要 `X-Admin-Token`（默认要求配置 `ADMIN_TOKEN`）。

| 端点 | 说明 |
|------|------|
| `GET /api/admin/rules` | 完整规则文档：`rules`、`guidance`、`updated_at`、`store_path` |
| `POST /api/admin/rules` | 新增一条规则，返回带 `id` 的规则 |
| `PUT /api/admin/rules/:id` | 修改一条规则 |
| `DELETE /api/admin/rules/:id` | 删除一条规则 |
| `PUT /api/admin/rules` | 全量替换（批量编辑器）：`{"rules":[...], "guidance":"..."}` |
| `PUT /api/admin/rules/guidance` | 只更新自然语言指导：`{"guidance":"..."}` |
| `GET /api/admin/rules/export` | 下载完整 JSON 文档（`Content-Disposition`） |
| `POST /api/admin/rules/import?mode=replace\|merge` | 导入 JSON；`replace` 全量替换，`merge` 按 `id` 合并/追加 |
| `POST /api/admin/rules/reload` | 从磁盘重新加载（手工编辑 `rules.json` 后使用） |

新增规则示例：

```bash
curl -X POST -H "X-Admin-Token: $ADMIN_TOKEN" \
  -H "Content-Type: application/json" \
  http://localhost:3006/api/admin/rules \
  -d '{
    "item_name": "咖啡胶囊",
    "item_name_en": "Coffee Capsule",
    "conditions": [{"name": "任何状态", "description": "Any condition"}],
    "outcome": {
      "category": "NonRecyclable",
      "bin": "黑色/灰色桶",
      "reason_en": "Small capsules are not accepted in the blue bin",
      "reason_zh": "小型胶囊不能投入蓝色回收桶",
      "instructions_en": "Dispose in general waste",
      "instructions_zh": "投入普通垃圾"
    }
  }'
```

导入示例（全量替换）：

```bash
curl -X POST -H "X-Admin-Token: $ADMIN_TOKEN" \
  -H "Content-Type: application/json" \
  "http://localhost:3006/api/admin/rules/import?mode=replace" \
  --data-binary @ecoright-rules.json
```

`category` 接受 `Recyclable`、`NonRecyclable`、`GardenWaste`、`SpecialWaste`、
`Unknown`，也接受 `Non-recyclable`、`non_recyclable`、`可回收物` 等常见写法。
`item_name` 与 `outcome.bin` 必填；缺省或重复的 `id` 会自动生成。

---

## 数据采集 API

### 10. 提交反馈 / 纠正

#### POST /api/feedback

```bash
curl -X POST http://localhost:3006/api/feedback \
  -H "Content-Type: application/json" \
  -d '{
    "record_id": "3f0c2b1a-...",
    "file_id": "550e8400-...",
    "session_id": "9a7d...",
    "rating": "down",
    "corrected_item": "plastic bottle",
    "corrected_category": "Non-recyclable",
    "corrected_bin": "Green bin",
    "comment": "Bottle still had liquid inside."
  }'
```

`record_id` 必填；其余字段可选。反馈以独立事件追加到 `dataset/feedback.jsonl`，
不会覆盖原始模型输出。

**响应:** `{ "success": true, "feedback_id": "..." }`

### 11. 记录会话轮次

#### POST /api/conversation

```bash
curl -X POST http://localhost:3006/api/conversation \
  -H "Content-Type: application/json" \
  -d '{
    "session_id": "9a7d...",
    "record_id": "3f0c2b1a-...",
    "role": "user",
    "content": "What about the cap?",
    "language": "en",
    "platform": "ios"
  }'
```

`content` 必填。`role` 默认 `user`，`session_id` 缺失时由服务端生成。

**响应:** `{ "success": true, "turn_id": "...", "session_id": "..." }`

### 11b. 匿名访问统计

反馈与对话仅在对应训练记录存在、已同意训练且 `session_id` 属于该记录时写入。
响应的 `stored` 表示是否写入；拒绝训练、跨会话或删除后的请求返回 `stored: false`。
单条扫描删除和清空历史会清理图片、sidecar、聚合元数据及关联训练记录、对话和反馈；
文件写入失败会返回 `500`，可在修复存储问题后重试。

#### POST /api/events

公开端点，无需鉴权。网页、官网和 App 在打开页面或完成识别后发送，服务端只做追加写入，
失败也不会影响用户正在做的事。

```bash
curl -X POST http://localhost:3006/api/events \
  -H "Content-Type: application/json" \
  -d '{
    "kind": "pageview",
    "path": "/",
    "referrer": "https://www.google.com/",
    "lang": "en",
    "platform": "web",
    "app_version": "0.1.0",
    "session_id": "9a7d..."
  }'
```

- `kind`：`pageview`（默认）或 `event`；`event` 必须带 `name`。
- 不写 IP、不写 User-Agent 原文、不使用 Cookie。国家来自 Cloudflare 的
  `CF-IPCountry`，设备类型由 UA 归类为 `mobile`/`tablet`/`desktop`。
- 同一发送方每分钟最多 120 条，超出返回 `{ "success": false, "error": "rate limited" }`。
- 数据追加到 `events/YYYY-MM.jsonl`（位于数据根目录下）。

**响应:** `{ "success": true }`

#### GET /api/admin/traffic?days=30

管理端点，返回窗口内的聚合结果：`pageviews`、`visitors`（按 `session_id` 去重）、
`events`、`classifications`、`classify_rate`、逐日序列 `by_day`，以及按页面、来源、
国家、设备、平台、语言和事件名的分布。`days` 取值 1–90，默认 30。

---

## 管理 API

所有端点都需要 `X-Admin-Token`。默认要求配置 `ADMIN_TOKEN`。

| 端点 | 说明 |
|------|------|
| `GET /api/admin/traffic` | 访问统计（`?days=1..90`） |
| `GET /api/admin/overview` | 统计 + 系统信息 + 最近 10 条记录 |
| `GET /api/admin/system` | 版本、运行时长、LLM 配置、规则数、数据目录 |
| `GET /api/admin/dataset/stats` | 记录/同意/失败/会话/反馈/图片统计，按月份、类别、平台、语言分组 |
| `GET /api/admin/dataset/records` | 分页查询记录 |
| `GET /api/admin/dataset/records/:record_id` | 单条记录 |
| `DELETE /api/admin/dataset/records/:record_id` | 删除记录及关联会话/反馈 |
| `GET /api/admin/dataset/export` | 导出记录（JSONL 或 JSON） |
| `GET /api/admin/images/:file_id` | 读取一张扫描图片；仅接受 `X-Admin-Token` 请求头（管理页 fetch + Blob） |
| `GET /api/admin/conversations` | 最近的会话轮次 |
| `GET /api/admin/llm/pool` | 当前 LLM 池状态（各端点是否启用、健康、延迟、命中数） |
| `PUT /api/admin/llm/pool` | 立即改选模型服务：`{"enabled":["ep4"]}` 只走 ep4；`{"enabled":[]}` 恢复自动（走全部、由策略选择）。无需重启 |
| `GET /api/admin/rules` | 读取完整规则文档（规则 + 自然语言指导） |
| `POST /api/admin/rules` | 新增规则 |
| `PUT /api/admin/rules/:id` | 修改规则 |
| `DELETE /api/admin/rules/:id` | 删除规则 |
| `PUT /api/admin/rules` | 全量替换规则 |
| `PUT /api/admin/rules/guidance` | 更新自然语言指导 |
| `GET /api/admin/rules/export` | 导出全部规则 JSON |
| `POST /api/admin/rules/import` | 导入规则（`?mode=replace\|merge`） |
| `POST /api/admin/rules/reload` | 从磁盘重新加载规则 |

### 12. 查询记录

```bash
curl -H "X-Admin-Token: $ADMIN_TOKEN" \
  "http://localhost:3006/api/admin/dataset/records?limit=50&offset=0&platform=ios&consent_only=true&from=2026-10-01&to=2026-10-31"
```

| 参数 | 类型 | 说明 |
|------|------|------|
| limit | number | 1–500，默认 50 |
| offset | number | 默认 0 |
| from / to | string | `YYYY-MM-DD` 或 RFC3339 |
| platform | string | `web` / `ios` / `android` / `api` |
| consent_only | bool | 仅返回 `training_consent = true` |
| session_id | string | 按会话过滤 |

**响应:**
```json
{
  "success": true,
  "total": 128,
  "limit": 50,
  "offset": 0,
  "records": [ { "schema_version": "1.0", "record_id": "...", "...": "..." } ]
}
```

记录结构见 [DATA_PIPELINE.md](DATA_PIPELINE.md)。

新记录的 `llm.provider` 和 `llm.model` 来自本次调用的实际客户端；使用模型池时，
`llm.endpoint` 标识实际端点（如 `ep2`）。故障切换成功后记录接手的模型；
全部失败时记录最后尝试的模型和端点。禁用端点只影响后续请求的选择，
不会修改已有记录；模型归属以每次调用保存的端点与模型元数据为准。

### 13. 导出记录

```bash
# JSONL（每行一条记录，推荐用于训练；consent_only=true 只导出已同意训练的记录）
curl -H "X-Admin-Token: $ADMIN_TOKEN" \
  "http://localhost:3006/api/admin/dataset/export?format=jsonl&from=2026-10-01&to=2026-10-31&consent_only=true" \
  -o ecoright.jsonl

# JSON 数组
curl -H "X-Admin-Token: $ADMIN_TOKEN" \
  "http://localhost:3006/api/admin/dataset/export?format=json" \
  -o ecoright.json
```

响应头包含 `x-record-count` 与 `Content-Disposition`。`format` 默认 `jsonl`；
`consent_only` 默认 `false`（完整备份），**训练数据导出必须显式传 `true`**。

### 14. 删除记录

```bash
curl -X DELETE -H "X-Admin-Token: $ADMIN_TOKEN" \
  http://localhost:3006/api/admin/dataset/records/3f0c2b1a-...
```

返回 `{ "success": true }`。仅删除数据集记录及关联会话/反馈；如需同时删除图片，
请使用 `DELETE /api/history/:file_id`。

### 15. 系统信息

```bash
curl -H "X-Admin-Token: $ADMIN_TOKEN" http://localhost:3006/api/admin/system
```

```json
{
  "name": "EcoRight API",
  "version": "0.1.0",
  "uptime_seconds": 3600,
  "llm_provider": "openai",
  "llm_model": "gpt-4o",
  "rules_count": 24,
  "data_dir": ".",
  "admin_auth_enabled": true,
  "dataset_schema_version": "1.0"
}
```

---

## 错误处理

### 错误响应格式

所有错误响应都遵循以下格式：

```json
{
  "success": false,
  "error": "错误描述",
  "error_code": "ERROR_CODE"
}
```

### HTTP状态码

| 状态码 | 含义 |
|--------|------|
| 200 | 成功 |
| 400 | 请求参数错误 |
| 404 | 资源不存在 |
| 413 | 文件过大 |
| 415 | 不支持的文件类型 |
| 429 | 请求过于频繁 |
| 500 | 服务器内部错误 |
| 503 | LLM服务不可用 |

---

## 使用示例

### 完整的工作流程

```bash
# 1. 检查API健康状态
curl http://localhost:3006/health

# 2. 上传图片进行分类
curl -X POST http://localhost:3006/api/classify \
  -F "image=@waste.jpg" \
  -F "text=Plastic bottle with some water inside"

# 3. 查看本次扫描的历史记录（需带上传时的会话 ID）
curl -H "X-Session-Id: $SESSION_ID" \
  "http://localhost:3006/api/history?limit=20"

# 4. 删除这次扫描（图片、数据集记录、会话与反馈一并清理）
curl -H "X-Session-Id: $SESSION_ID" \
  -X DELETE "http://localhost:3006/api/history/<file_id>"
```

---

## 速率限制

应用本身**没有内置限流**。公开部署时应在 Cloudflare 或反向代理上配置：

- 按 IP 的请求速率限制（分类端点单独设更严格的配额）；
- 请求体上限（nginx 当前为 12 MB，应用为 25 MB）；
- 分类端点的上游超时（LLM 调用可能较慢）。

客户端应把分类请求视为可能耗时 10–60 秒的操作，并处理超时与重试。

---

## 语言支持

所有支持多语言的端点都接受 `lang` 查询参数：

- `en` - 英文（默认）
- `zh` - 简体中文
- `ms` - 马来语（Bahasa Melayu）
- `ta` - 泰米尔语（தமிழ்）

模型会按 `lang` 选择回答语言，并始终把四种语言的字段一起返回：
`item` / `category` / `reason` / `instructions` 为英文，另有
`_zh`、`_ms`、`_ta` 后缀的同名字段（马来语、泰米尔语字段可能为空，
客户端应回退到英文）。

**示例:**
```bash
curl http://localhost:3006/api/classify?lang=ta \
  -F "image=@trash.jpg"
```

**示例响应（节选）:**
```json
{
  "results": [
    {
      "item": "plastic bottle",
      "item_zh": "塑料瓶",
      "item_ms": "botol plastik",
      "item_ta": "பிளாஸ்டிக் பாட்டில்",
      "category": "Recyclable",
      "category_ms": "Boleh dikitar semula",
      "category_ta": "மறுசுழற்சி செய்யக்கூடியது",
      "reason_ta": "சுத்தமான பிளாஸ்டிக் பாட்டில்களை மறுசுழற்சி செய்யலாம்"
    }
  ]
}
```

---

## 前端集成示例

### JavaScript/Fetch

```javascript
// 图片分类
async function classifyImage(file) {
  const formData = new FormData();
  formData.append('image', file);
  
  const response = await fetch('http://localhost:3006/api/classify', {
    method: 'POST',
    body: formData
  });
  
  return await response.json();
}
```

---

### 图片输入限制

`/api/upload`、`/api/classify` 与 `/api/batch/classify` 共用校验：
每张图片最多 10 MiB，仅支持可完整解码的 JPEG/PNG，文件扩展名必须与内容一致；
宽高各不超过 8192 像素，总像素不超过 4000 万，解码分配预算为 256 MiB。
文本描述最多 1000 个 Unicode 字符；批量最多 10 张，所有输入验证通过后才保存。
无效文件返回 `400`，不会写入图片或调用模型。请求体总上限仍为 25 MiB。

# EcoRight — Store Listing Copy

Draft template for v0.1.0 — not an App Store or Google Play listing

上架前文案与表单草稿。尚未正式上架；填写者必须按实际产物、后端、服务商和当前商店政策复核，不可直接作为合规结论。
每段末尾标注了字符数（App Store 名称 ≤30、副标题 ≤30、促销文本 ≤170、关键词 ≤100、
描述 ≤4000；Play 名称 ≤30、简短说明 ≤80、完整说明 ≤4000）。

## 0. 元数据总览

| 字段 | 值 |
| --- | --- |
| Bundle ID / Package | `com.ecoright.mobile` |
| 版本 | `0.1.0`（Android 本地 code 5 起；iOS EAS remote autoIncrement） |
| 主语言 | English (US) |
| 附加语言 | Chinese (Simplified) |
| 分类 | 主：Utilities；次：Education（Play 为 Tools / Education） |
| 价格 | 免费，无内购 |
| 年龄分级 | 4+ / Everyone |
| 隐私政策 | `https://app.ecoright.net/privacy` |
| 支持 URL | `https://ecoright.net/` |
| 营销 URL | 可留空 |

应用图标：`docs/store/assets/play-icon-512.png`（Play 512×512）；
iOS 图标由 `brand/icon.svg` 经 Expo 生成，需在 Xcode/ASC 上传 1024×1024。
Feature graphic：`docs/store/assets/feature-graphic.png`（1024×500）。

---

## 1. App Store — English

### Name (8/30)

```
EcoRight
```

### Subtitle (29/30)

```
Waste Scanner & Recycle Guide
```

### Promotional text (142/170)

```
Snap a photo, get the right bin, and learn why. EcoRight identifies your waste and explains how to dispose of it properly — no account needed.
```

### Keywords (88/100)

```
waste,recycling,bin,trash,garbage,compost,scanner,recycle,singapore,disposal,sorting,eco
```

### Description (≤4000)

```
EcoRight suggests a disposal category from a photo and explains the result.

Snap a photo of what you are about to throw away, or pick one from your library. EcoRight identifies the item, shows you the right bin, and explains the reasoning in plain language, including what to do before you bin it: rinse it, flatten it, remove the lid.

WHY ECORIGHT

• Photo-based suggestions — response time depends on the model service
• Explains the why — not just a bin colour, but the reason behind it
• Handles mixed items — a pizza box with crusts is not the same as a clean one
• Ask a follow-up — "What if it is covered in food?" and get a re-check
• Correct the answer — tell us when we are wrong, and your correction is recorded
• Your history — every scan saved with its photo, searchable and filterable
• Insights — see what you throw away and how much of it is recyclable
• Built around Singapore's blue recycling, black/grey general waste and special bins

PRIVACY FIRST

• No account, no sign-up, no ads
• Photos are sent to our server and to an AI provider only to identify the item
• Using your scans to improve EcoRight is opt-in and off by default — you choose in Settings
• Delete any scan, or all of them, at any time
• Photos are re-encoded before upload, so location and other photo metadata are removed

EcoRight is a guide, not a rulebook. Local rules change; when in doubt, check with your local council or waste management authority.
```

### What's New (0.1.0, draft)

```
• Initial release (draft; publish only after artifact verification).
• Photo classification with an explanation for every result.
• Follow-up questions — now answered against the photo you just scanned.
• Clearer errors: the app tells you whether the service is busy or the photo needs retaking.
• Scan history and personal insights.
• Optional, opt-in data sharing to help improve the app.
```

### 新增内容（简体中文）

```
• 首次版本（草稿，产物核验后再发布）。
• 拍照识别垃圾，并解释每一条结果的原因。
• 追问功能：现在会针对你刚扫描的那张照片作答。
• 错误提示更清楚：会说明是服务繁忙，还是照片需要重拍。
• 扫描历史与个人洞察。
• 是否分享数据帮助改进应用由你决定，默认关闭。
```

---

## 2. App Store — 简体中文

### 名称 (13/30)

```
EcoRight 垃圾分类
```

### 副标题 (11/30)

```
拍照识别垃圾该扔哪个桶
```

### 促销文本 (55/170)

```
拍一张照片，立刻知道该扔哪个桶，并了解原因。EcoRight 识别垃圾种类并说明正确的处理方式，无需注册账号。
```

### 关键词 (41/100)

```
垃圾分类,垃圾识别,回收,垃圾桶,环保,新加坡,厨余,可回收物,拍照识别,废物处理
```

### 描述

```
EcoRight 拍一张照片，就告诉你这件东西该扔进哪个桶。

对着准备丢弃的物品拍张照，或从相册里选择一张。EcoRight 会识别物品、给出正确的垃圾桶，并用通俗的语言解释原因，还会提示丢弃前的处理步骤——冲洗、压扁、去掉瓶盖。

为什么选择 EcoRight

• 快速出结果：大多数物品几秒内完成识别
• 讲清原因：不只告诉你桶的颜色，还解释为什么
• 能处理混合物品：带残渣的披萨盒和干净的披萨盒不是一回事
• 可以追问：“上面沾了食物怎么办？”再确认一次
• 可以纠错：告诉我们答案错了，你的更正会被记录
• 扫描历史：每次扫描连同照片一起保存，可搜索、可筛选
• 数据洞察：看看你扔了什么，有多少可以回收
• 围绕新加坡的蓝色回收桶、黑/灰普通垃圾桶和特殊垃圾桶设计

隐私优先

• 无需账号、无需注册、没有广告
• 照片只用于识别物品，会发送到我们的服务器和 AI 服务商
• 是否允许用你的扫描改进 EcoRight 完全由你决定，默认关闭
• 可以随时删除单条扫描，或清空全部
• 上传前会重新编码照片，去除位置等元数据

EcoRight 是参考工具，不是法规。各地规则会变化，如有疑问请以当地市政或废弃物管理机构为准。
```

---

## 3. Google Play — English

### App name (23/30)

```
EcoRight: Waste Scanner
```

### Short description (50/80)

```
Snap a photo to find the right bin, and learn why.
```

### Full description (≤4000)

```
EcoRight suggests a disposal category from a photo and explains the result.

Snap a photo of what you are about to throw away, or pick one from your library. EcoRight identifies the item, shows you the right bin, and explains the reasoning in plain language, including what to do before you bin it: rinse it, flatten it, remove the lid.

WHY ECORIGHT

• Photo-based suggestions — response time depends on the model service
• Explains the why — not just a bin colour, but the reason behind it
• Handles mixed items — a pizza box with crusts is not the same as a clean one
• Ask a follow-up — "What if it is covered in food?" and get a re-check
• Correct the answer — tell us when we are wrong, and your correction is recorded
• Your history — every scan saved with its photo, searchable and filterable
• Insights — see what you throw away and how much of it is recyclable
• Built around Singapore's blue recycling, black/grey general waste and special bins

PRIVACY FIRST

• No account, no sign-up, no ads
• Photos are sent to our server and to an AI provider only to identify the item
• Using your scans to improve EcoRight is opt-in and off by default — you choose in Settings
• Delete any scan, or all of them, at any time
• Photos are re-encoded before upload, so location and other photo metadata are removed

EcoRight is a guide, not a rulebook. Local rules change; when in doubt, check with your local council or waste management authority.
```

### 简体中文完整说明

```
EcoRight 拍一张照片，就告诉你这件东西该扔进哪个桶。

对着准备丢弃的物品拍张照，或从相册里选择一张。EcoRight 会识别物品、给出正确的垃圾桶，并用通俗的语言解释原因，还会提示丢弃前的处理步骤——冲洗、压扁、去掉瓶盖。

为什么选择 EcoRight

• 快速出结果：大多数物品几秒内完成识别
• 讲清原因：不只告诉你桶的颜色，还解释为什么
• 能处理混合物品：带残渣的披萨盒和干净的披萨盒不是一回事
• 可以追问：“上面沾了食物怎么办？”再确认一次
• 可以纠错：告诉我们答案错了，你的更正会被记录
• 扫描历史：每次扫描连同照片一起保存，可搜索、可筛选
• 数据洞察：看看你扔了什么，有多少可以回收
• 围绕新加坡的蓝色回收桶、黑/灰普通垃圾桶和特殊垃圾桶设计

隐私优先

• 无需账号、无需注册、没有广告
• 照片只用于识别物品，会发送到我们的服务器和 AI 服务商
• 是否允许用你的扫描改进 EcoRight 完全由你决定，默认关闭
• 可以随时删除单条扫描，或清空全部
• 上传前会重新编码照片，去除位置等元数据

EcoRight 是参考工具，不是法规。各地规则会变化，如有疑问请以当地市政或废弃物管理机构为准。
```

---

## 4. 截图清单

iOS 6.9" 必需（App Store Connect 现要求），Play 至少 2 张。建议同一套画面，
iOS 用 1320×2868（6.9"），Android 用 1080×2400。共 6 张，前 3 张最重要。

| # | 画面 | 截图标题（EN） | 截图标题（ZH） | 备注 |
| --- | --- | --- | --- | --- |
| 1 | 首页，已选一张塑料瓶照片，按钮「Analyze waste」 | Snap. Get the right bin. | 拍一张，就知道扔哪 | 首图决定点击率，用干净背景 + 真实照片 |
| 2 | 结果页，显示物品、桶颜色标签、原因 | Know the bin — and the why | 不只给答案，还讲原因 | 展示蓝/黑桶标签与解释文字 |
| 3 | 结果页下半部，「Ask a follow-up」展开并返回新结果 | Ask again when it's tricky | 拿不准就再问一次 | 体现对话式复核 |
| 4 | 历史页，多条带缩略图的记录 + 搜索框 | Every scan, remembered | 每次扫描都留档 | 用演示数据，避免真实用户照片 |
| 5 | 洞察页，总扫描数、可回收比例、类别构成 | See what you throw away | 看清你扔了什么 | 数字要自洽 |
| 6 | 设置页，隐私卡片 + 训练数据开关（关闭状态） | Private by default | 默认不采集，你说了算 | 直接回应审核对隐私的关注 |

注意事项：

- 用英文设备语言截主套图，中文套图另出一套（同一版本可上传多语言截图）。
- 不要出现真实姓名、手机号、位置、第三方 logo。
- 状态栏统一时间（如 9:41），电量满格。
- 文字覆盖层不要遮挡应用自身 UI 的关键信息。

---

## 5. App Privacy（App Store Connect）

| 数据类型 | 是否收集 | 是否关联身份 | 是否用于追踪 | 用途 |
| --- | --- | --- | --- | --- |
| Photos or Videos | 是 | 否 | 否 | App Functionality, Analytics |
| User ID（随机生成的会话标识，非账号） | 是 | 否 | 否 | App Functionality |
| Other Usage Data（识别结果、问题、平台、版本、时间） | 是 | 否 | 否 | App Functionality, Analytics |
| Diagnostics | 否（当前未接入崩溃/分析 SDK） | — | — | — |

- 传输加密：是（生产仅 HTTPS）。
- 用户可请求删除：是（应用内删除单条 / 清空全部；隐私政策邮箱）。
- 第三方共享：照片与问题文本会发送给 AI 服务商用于分类，**必须在表单中声明**。
- 追踪（ATT）：不启用，`NSPrivacyTracking = false`。

## 6. Data Safety（Play Console）

| 问题 | 答案 |
| --- | --- |
| 是否收集或共享用户数据？ | 是 |
| 数据类型：Photos and videos → Photos | 收集，用户主动提供 |
| 数据类型：App activity → Other user-generated content | 收集（问题文本与识别结果） |
| 数据类型：App info and performance → Other app performance data | 收集（平台、版本、耗时） |
| 数据类型：App info and performance → Crash logs | 不收集 |
| 收集目的 | App functionality；Analytics |
| 是否共享 | 是 —— Photos 与用户输入文本共享给 AI 服务商，用于 App functionality |
| 传输中加密 | 是 |
| 用户可否请求删除 | 是（应用内删除 + 邮箱） |
| 是否收集广告 ID | 否 |
| 是否用于追踪 / 个性化广告 | 否 |
| 数据是否可选 | 照片与问题为使用功能所必需；训练用途可选且默认关闭 |

内容分级问卷要点：无用户生成内容公开分享、无社交功能、无暴力/性/赌博/毒品内容、
无位置共享、不面向 13 岁以下 → 预期 Everyone / 3+。

目标受众：13 岁以上（与隐私政策一致）。

---

## 7. 审核备注（两店通用，粘贴到 Review Notes）

```
No account or login is required. All features are available immediately.

How to test:
1. Tap "Take photo" or "From library" and choose any photo of a household item.
2. Optionally type a question, then tap "Analyze waste".
3. A result appears in about 5–10 seconds, showing the item, the correct bin and the reason.
4. "History" lists previous scans; "Insights" summarises them; "Settings" holds privacy controls.

Data flow: the photo is uploaded over HTTPS to our own server, which sends it to a
third-party AI provider solely to identify the item. Nothing is used for advertising or
tracking. Using scans to improve the app is opt-in and off by default; the first launch
shows a consent sheet that can be declined without losing any functionality. Users can
delete individual scans or all server-side data from Settings.

The backend is hosted on a home server behind Cloudflare Tunnel. If the review build
cannot reach it, the API base may be blocked by your network; please retry on another
connection and contact hossen.cai@gmail.com if it persists.
```

> 审核备注中的邮箱与隐私政策一致（hossen.cai@gmail.com），并确认审核期间后端在线。

## 8. 待办

- [ ] 截图（§4）在真机/模拟器上产出并上传。
- [ ] 把 §1–§3 文案粘贴到 App Store Connect 与 Play Console。
- [ ] §5、§6 表单按实际数据流填写，不要照抄后与实际行为不符。
- [ ] §7 审核备注替换邮箱。
- [x] 隐私政策中的运营方（EcoRight, individual developer）、邮箱、AI 服务商（NVIDIA NIM）已填写。
- [ ] 运行 `scripts/store-preflight.sh <生产域名>` 全部通过。

# EcoRight 原创品牌图形

## 来源与构造

本目录当前的 **sorting-cell（分类单元）** 标志是在此次开源整改中，按项目维护者授权独立编写的 SVG 几何设计，用于替换原先从 Ionicons `leaf` 字形导出的叶片路径。

构造从 1024 × 1024 坐标画布开始：

1. 以六边形作为“分类单元”的轮廓，用直线和二次贝塞尔曲线形成圆角；主体横向范围为 208–816，纵向范围约为 199–825。
2. 手工确定六个顶点 `(304,500)`、`(384,420)`、`(472,508)`、`(660,320)`、`(740,400)`、`(472,668)`，构成对勾形的封闭子路径。通过 `fill-rule="evenodd"` 从主体中扣除，让背景穿过，表示“分到正确位置”。
3. 延续青绿色 `#0F766E` 与白色；管理端使用 `#0A1013` 底色和 `#2DD4BF` 标志。实心轮廓与宽负空间用于保持小尺寸辨识。

本次标志没有导入、描摹或变形第三方标志、图标库、字体字形或外部素材；路径由本次编辑直接编写，未联网检索或发送项目素材。宣传图仅替换原叶片标志，保留已有背景、垃圾桶插画和文字。商店宣传图中的既有文字仍为 SVG `<text>`，不转为字体轮廓；字体依赖及其授权不属于此次图形整改范围。

这是制作来源与过程记录，不是商标检索结论、注册证明或不侵权法律保证。未开展相似商标检索；如需注册或正式品牌清查，应另外审核。

## 源文件与变体

| 源文件 | 用途 |
| --- | --- |
| `brand/icon.svg` | 1024 方形青绿底，iOS、商店和 Apple touch 图标 |
| `brand/icon-adaptive.svg` | 透明前景，绕中心缩放至 0.82；轮廓保留在 Android 中央安全区内 |
| `brand/icon-rounded.svg` | 圆角底，标志放大至 1.12，供小尺寸 favicon 使用 |
| `brand/icon-dark.svg` | 管理端深色配色 |
| `web/site/assets/hero.svg` | 原创标志与现有三类垃圾桶插画，1200 × 800 |
| `docs/store/assets/feature-graphic.svg` | 商店宣传图，1024 × 500 |

四个图标源文件和两张宣传图使用相同的主体 `d` 路径与 `evenodd` 负空间规则。需要改形时同步修改这六处，不要只改 PNG。网站 HTML 中以 `data-brand-mark` 标记的内联标志由 `scripts/sync-web-branding.py` 从 `brand/icon.svg` 同步；移动应用的 `BrandMark` 组件直接引用生成后的 `assets/icon.png`，不要再用图标库的叶片字形充当品牌标记。

## 本地生成与检查

安装本地 `rsvg-convert`（librsvg）与 Python 3 后，在仓库根目录执行：

```sh
bash scripts/generate-icons.sh
```

脚本不下载素材，先在临时目录渲染并验证全部 PNG 尺寸及颜色类型，再替换 12 个派生资源：

- `mobile/ecoright-mobile/assets/`：`icon.png`、`adaptive-icon.png`、`splash.png`（均为 1024 × 1024），`favicon.png`（64 × 64）。
- `web/assets/`：`favicon.svg`、`favicon-32.png`（32 × 32）、`apple-touch-icon.png`（180 × 180）。
- `web/admin/favicon.svg`、`web/site/assets/favicon.svg`。
- `web/site/assets/hero.png`（1200 × 800，与对应 SVG 一致）。
- `docs/store/assets/play-icon-512.png`（512 × 512）、`feature-graphic.png`（1024 × 500）。

生成后还会同步网站内联标志、favicon 内容哈希版本，以及已经存在的 Android 原生图标资源（移动端同步需要先安装项目依赖，详见移动端 README）。不会创建 iOS/Android 原生工程，也不会构建安装包。

只检查或更新 Web 标志及引用，不重新渲染图片：

```sh
python3 -I scripts/sync-web-branding.py --check
python3 -I scripts/sync-web-branding.py
```

favicon 的 `?v=` 由文件内容生成，不是手工日期；更换图片后重新同步即可让浏览器使用新 URL。隐私页同时由 API 独立提供，不能假定同域存在 `/assets/`，因此使用自动生成的内嵌 SVG／PNG favicon。部署时需连同更新后的 HTML 一起发布；本地同步不会清理 Cloudflare 缓存或更新线上文件。

iOS/商店方形图标必须是无 alpha 通道的 RGB；Android 前景、启动图及圆角 favicon 保留 RGBA。尺寸与透明度自动检查不能替代视觉检查；更改后应查看完整标志、深色/透明变体、16/32/64 像素缩略图及两张宣传图，并在真实设备上检查启动器裁切。

## 许可与品牌使用

原创图形作为内容适用仓库根目录 `LICENSE-CONTENT` 的 CC BY 4.0；软件生成脚本适用仓库的软件许可。品牌标识的使用还需阅读 `TRADEMARKS.md`，内容版权许可并不表示维护者对分支、服务或商店发布的背书。

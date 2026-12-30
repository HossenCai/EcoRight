# EcoRight 模型评测

评测用于对比自研/微调模型与当前线上模型的分类准确率。它是**离线工具**，不在
API 进程里运行，也不通过 HTTP 暴露。

## 为什么移除了 HTTP 评测接口

旧版本在 `/api/evaluate/*` 提供异步评测任务和后台「Evaluation」页面。它存在三个
问题：

1. 这些路由没有鉴权，任何能访问后端端口的人都能启动任务、消耗 LLM 配额并读取报告；
2. 它依赖 `test-cases/` 目录，而该目录不在仓库、也不在 Docker/树莓派部署中，
   所以在真实部署里从未可用；
3. 评测只对模型迭代有用，与消费者功能和上架无关。

因此 HTTP 路由、后台页面和内存中的任务管理都已删除。`ecoright-eval` 命令行保留。

## 使用方式

```bash
# 1. 准备测试集（目录结构见下）
# 2. 启动 API（评测通过 /api/classify 调用真实模型）
cargo run --release -p ecoright-api

# 3. 运行评测
cargo run --release -p ecoright-eval -- run \
  --test-dir test-cases \
  --api-url http://localhost:3006 \
  --concurrency 5 \
  --output reports

# 校验 / 列出测试集
cargo run --release -p ecoright-eval -- validate --test-dir test-cases
cargo run --release -p ecoright-eval -- list --test-dir test-cases
```

报告输出到 `reports/`（JSON / Markdown / HTML，取决于 `--format`）。
并发数使用 `-c` / `--concurrency`，分类筛选使用 `-C` / `--category`（短参数区分大小写），
例如 `run -c 5 -C Recyclable`。完整参数可通过 `cargo run -p ecoright-eval -- run --help` 查看。

## 测试集格式

每个用例是一张图片加一个同名 JSON：

```
test-cases/
  plastic-bottle.jpg
  plastic-bottle.json   # { "expected_category": "Recyclable", ... }
```

`test-cases/` 不在版本库中：它包含真实照片，且规模较大。需要评测时在本地或
评测机上准备，不要提交。Docker 镜像也不包含它。

## 与训练数据的关系

评测集应独立于 `dataset/records/` 中的训练数据，避免用训练过的图片评估模型。
如果需要从生产数据构建评测集，先用管理 API 导出，再人工挑选，并确保只使用
用户已同意训练的记录（`?consent_only=true`）。

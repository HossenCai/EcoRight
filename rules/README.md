# Rule data

Everything in this directory is **data, not code**. A deployment can replace it
with its own rule set — for example one supplied by a national environment
agency — without recompiling anything.

## Files

| File | Role |
| --- | --- |
| `*.md` (except `guidance.md`) | Classification rules, parsed into the rule engine. |
| `guidance.md` | Free-form operator guidance. Appended to the model prompt and authoritative when it conflicts with a rule. |

Files are read at startup and watched for changes; editing them applies to the
next classification without a restart.

## Rule file format

```markdown
# Optional file title

## 塑料瓶 (Plastic Bottle)

### 条件 (Conditions)
- **干净且标签已移除** (Clean with label removed)

### 分类 (Classification)
- **类别**: 可回收物 (Recyclable)
- **垃圾桶**: Blue bin (蓝色桶)
- **原因 (EN)**: Clean PET plastic can be recycled into new plastic products
- **原因 (ZH)**: 干净的PET塑料可以回收再利用
- **指导 (EN)**: Empty the bottle, rinse it clean, and remove the label
- **指导 (ZH)**: 倒空瓶内液体，冲洗干净，撕掉标签

---

### 条件 (Conditions)
- **沾有油污** (Contaminated)

### 分类 (Classification)
- **类别**: 不可回收物 (Non-recyclable)
- **垃圾桶**: Black/grey bin (黑色/灰色桶)
- **原因 (EN)**: Contamination affects recycling quality
- **原因 (ZH)**: 污染影响回收质量

## 玻璃瓶 (Glass Bottle)
...
```

- `##` starts an item; the English name in parentheses is optional but shown to
  the model.
- Each `### 分类 (Classification)` block after `---` is one outcome for that
  item, selected by its conditions.
- Field names are accepted in Chinese or English: `类别` / `Category`,
  `垃圾桶` / `Bin`, `原因 (EN)` / `Reason (EN)`, `指导 (EN)` / `Instructions (EN)`.
- An outcome without `垃圾桶` is ignored.
- The text **before** the parenthesis is what users see, in every language — the
  bin label is not translated per language. Write it in the language your users
  read (the Singapore seed uses English, e.g. `Blue bin`), and keep the local
  term in parentheses for operators.

## Which source wins

1. `settings/rules.json` — written by the admin console. **If it exists, the
   markdown files are not read.** Delete it to go back to the files. On the
   Raspberry Pi deployment, `./deploy/pi/deploy.sh --reset-rules` backs the
   store up and restarts the API in one step.
2. `rules/*.md` — this directory.

## Known limits

- The category vocabulary is fixed in code: `Recyclable`, `Non-recyclable`,
  `Garden waste`, `Special waste`, `Unknown`. Use these supported labels rather
  than inventing new categories. The category-to-colour mapping is also fixed:
  `blue`, `black/grey`, `green`, `special`, `unknown`, respectively. Replacing
  rule files changes item-specific conditions and guidance, not this taxonomy
  or its colours.
- Localised output (Chinese, Malay, Tamil) is produced by the model from the
  English rule text and the language instruction; only the Chinese reason and
  instructions are stored per rule.

## Replacing this rule set

Drop the new files in, delete `settings/rules.json` if it exists, and restart
(or let the watcher pick the files up). Nothing in the code refers to a
particular rule, bin name or agency.

## Licence

The rule set shipped here is CC BY 4.0 — see `../LICENSE-CONTENT`. Rules
supplied by another organisation remain subject to that organisation's terms.

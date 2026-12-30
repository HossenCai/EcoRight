use super::engine::{Rule, RuleCondition, RuleOutcome, WasteCategory};
use anyhow::Result;

/// Parse rules from Markdown content
///
/// Expected format:
/// ```markdown
/// ## 塑料瓶 (Plastic Bottle)
///
/// ### 条件 (Conditions)
/// - **干净且标签已移除** (Clean with label removed)
///
/// ### 分类 (Classification)
/// - **类别**: 可回收物 (Recyclable)
/// - **垃圾桶**: 蓝色桶 (Blue bin)
/// - **原因 (EN)**: Clean PET plastic can be recycled
/// - **原因 (ZH)**: 干净的PET塑料可以回收
/// - **指导 (EN)**: Empty the bottle, remove the label
/// - **指导 (ZH)**: 倒空瓶内液体，撕掉标签
///
/// ---
///
/// ### 条件 (Conditions)
/// - **沾有油污或标签未移除** (Contaminated or label not removed)
///
/// ### 分类 (Classification)
/// - **类别**: 不可回收物 (Non-recyclable)
/// - **垃圾桶**: 黑色/灰色桶 (Black/grey bin)
/// - **原因 (EN)**: Contamination affects recycling quality
/// - **原因 (ZH)**: 污染影响回收质量
/// ```
pub fn parse_markdown_rules(content: &str) -> Result<Vec<Rule>> {
    let mut rules = Vec::new();
    let mut current_item: Option<(String, Option<String>)> = None;
    let mut current_conditions: Vec<RuleCondition> = Vec::new();
    let mut current_outcome: Option<RuleOutcome> = None;

    let lines: Vec<&str> = content.lines().collect();
    let mut i = 0;

    while i < lines.len() {
        let line = lines[i].trim();

        // Parse item name (level 2 header)
        if line.starts_with("## ") {
            // Save previous rule if exists
            if let Some((item_name, item_name_en)) = &current_item {
                if let Some(outcome) = current_outcome.take() {
                    rules.push(Rule {
                        id: String::new(),
                        item_name: item_name.clone(),
                        item_name_en: item_name_en.clone(),
                        conditions: current_conditions.clone(),
                        outcome,
                    });
                }
            }

            // Extract item name and the optional English name in parentheses:
            // "塑料瓶 (Plastic Bottle)" -> ("塑料瓶", Some("Plastic Bottle")).
            let heading = line[3..].trim();
            let (item_name, item_name_en) = split_heading(heading);
            current_item = Some((item_name, item_name_en));
            current_conditions.clear();
            current_outcome = None;
        }
        // Parse conditions section (level 3 header)
        else if line.starts_with("### 条件") || line.starts_with("### Conditions") {
            current_conditions.clear();
            i += 1;

            // Parse condition list items
            while i < lines.len() {
                let cond_line = lines[i].trim();

                if cond_line.is_empty() {
                    i += 1;
                    continue;
                }

                // Stop at next header or separator
                if cond_line.starts_with("#") || cond_line == "---" {
                    break;
                }

                // Parse condition item
                if cond_line.starts_with("-") && cond_line.contains("**") {
                    if let Some(condition) = parse_condition(cond_line) {
                        current_conditions.push(condition);
                    }
                }

                i += 1;
            }
            continue;
        }
        // Parse classification section (level 3 header)
        else if line.starts_with("### 分类") || line.starts_with("### Classification") {
            current_outcome = parse_outcome(&lines, &mut i)?;
            continue;
        }
        // Separator - save current rule
        else if line == "---" {
            if let Some((item_name, item_name_en)) = &current_item {
                if let Some(outcome) = current_outcome.take() {
                    rules.push(Rule {
                        id: String::new(),
                        item_name: item_name.clone(),
                        item_name_en: item_name_en.clone(),
                        conditions: current_conditions.clone(),
                        outcome,
                    });
                    current_conditions.clear();
                }
            }
        }

        i += 1;
    }

    // Save last rule
    if let Some((item_name, item_name_en)) = current_item {
        if let Some(outcome) = current_outcome {
            rules.push(Rule {
                id: String::new(),
                item_name,
                item_name_en,
                conditions: current_conditions,
                outcome,
            });
        }
    }

    Ok(rules)
}

/// Split `塑料瓶 (Plastic Bottle)` into its Chinese and English names.
fn split_heading(heading: &str) -> (String, Option<String>) {
    let Some(open) = heading.find('(') else {
        return (heading.trim().to_string(), None);
    };
    if !heading.ends_with(')') {
        return (heading.trim().to_string(), None);
    }

    let name = heading[..open].trim().to_string();
    let english = heading[open + 1..heading.len() - 1].trim().to_string();
    if name.is_empty() {
        return (heading.trim().to_string(), None);
    }
    (name, Some(english).filter(|value| !value.is_empty()))
}

fn parse_condition(line: &str) -> Option<RuleCondition> {
    // Format: "- **条件名称** (条件描述)"
    // or: "- **condition name** (condition description)"

    let line = line.trim_start_matches("- ").trim();

    // Extract bold text
    if let Some(start) = line.find("**") {
        if let Some(end) = line[start + 2..].find("**") {
            let name = &line[start + 2..start + 2 + end];

            // Look for description in parentheses
            let rest = &line[start + 2 + end + 2..];
            let description = if let Some(paren_start) = rest.find('(') {
                if let Some(paren_end) = rest[paren_start..].find(')') {
                    rest[paren_start + 1..paren_start + paren_end].trim()
                } else {
                    name
                }
            } else {
                name
            };

            return Some(RuleCondition {
                name: name.to_string(),
                description: description.to_string(),
            });
        }
    }

    None
}

fn parse_outcome(lines: &[&str], i: &mut usize) -> Result<Option<RuleOutcome>> {
    let mut category = WasteCategory::Unknown;
    let mut bin = String::new();
    let mut reason_en = String::new();
    let mut reason_zh = String::new();
    let mut instructions_en = None;
    let mut instructions_zh = None;

    *i += 1;

    while *i < lines.len() {
        let line = lines[*i].trim();

        if line.is_empty() {
            *i += 1;
            continue;
        }

        // Stop at next header or separator
        if line.starts_with("#") || line == "---" {
            break;
        }

        // Parse classification fields
        if line.starts_with("-") {
            if let Some(colon_pos) = line.find(':') {
                let key = strip_bold(line[1..colon_pos].trim());
                let value = line[colon_pos + 1..].trim();

                match key {
                    "类别" | "Category" | "分类" => {
                        category = parse_category(value)?;
                    }
                    "垃圾桶" | "Bin" | "bin" => {
                        bin = value.split('(').next().unwrap_or(value).trim().to_string();
                    }
                    "原因 (EN)" | "Reason (EN)" | "原因" => {
                        reason_en = strip_bold(value).to_string();
                    }
                    "原因 (ZH)" | "Reason (ZH)" => {
                        reason_zh = strip_bold(value).to_string();
                    }
                    "指导 (EN)" | "Instructions (EN)" | "说明 (EN)" => {
                        instructions_en = Some(strip_bold(value).to_string());
                    }
                    "指导 (ZH)" | "Instructions (ZH)" | "说明 (ZH)" => {
                        instructions_zh = Some(strip_bold(value).to_string());
                    }
                    _ => {}
                }
            }
        }

        *i += 1;
    }

    // Only return outcome if we have required fields
    if !bin.is_empty() {
        Ok(Some(RuleOutcome {
            category,
            bin,
            reason_en,
            reason_zh,
            instructions_en,
            instructions_zh,
        }))
    } else {
        Ok(None)
    }
}

fn parse_category(value: &str) -> Result<WasteCategory> {
    // Bundled files are seed data, so an unrecognised label should not stop
    // the rest of the file from loading.
    Ok(WasteCategory::from_label(value).unwrap_or(WasteCategory::Unknown))
}

fn strip_bold(s: &str) -> &str {
    s.trim()
        .trim_start_matches("**")
        .trim_end_matches("**")
        .trim()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_simple_rule() {
        let markdown = r#"## 塑料瓶

### 条件
- **干净且标签已移除** (Clean with label removed)

### 分类
- **类别**: 可回收物 (Recyclable)
- **垃圾桶**: 蓝色桶 (Blue bin)
- **原因 (EN)**: Clean PET plastic can be recycled
- **原因 (ZH)**: 干净的PET塑料可以回收
"#;

        let rules = parse_markdown_rules(markdown).unwrap();
        assert_eq!(rules.len(), 1);

        let rule = &rules[0];
        assert_eq!(rule.item_name, "塑料瓶");
        assert_eq!(rule.conditions.len(), 1);
        assert_eq!(rule.conditions[0].name, "干净且标签已移除");
        assert_eq!(rule.outcome.category, WasteCategory::Recyclable);
        assert_eq!(rule.outcome.bin, "蓝色桶");
    }

    #[test]
    fn test_parse_multiple_conditions() {
        let markdown = r#"## 塑料瓶

### 条件
- **干净且标签已移除** (Clean with label removed)

### 分类
- **类别**: 可回收物 (Recyclable)
- **垃圾桶**: 蓝色桶 (Blue bin)
- **原因 (EN)**: Clean PET plastic can be recycled
- **原因 (ZH)**: 干净的PET塑料可以回收

---

### 条件
- **沾有油污** (Contaminated with oil)

### 分类
- **类别**: 不可回收物 (Non-recyclable)
- **垃圾桶**: 黑色/灰色桶 (Black/grey bin)
- **原因 (EN)**: Contamination affects recycling
- **原因 (ZH)**: 污染影响回收质量
"#;

        let rules = parse_markdown_rules(markdown).unwrap();
        assert_eq!(rules.len(), 2);

        assert_eq!(rules[0].outcome.category, WasteCategory::Recyclable);
        assert_eq!(rules[1].outcome.category, WasteCategory::NonRecyclable);
    }
}

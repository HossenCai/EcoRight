use anyhow::{anyhow, Context, Result};
use chrono::Utc;
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

/// Operator guidance lives beside the rule files but is prose for the prompt,
/// not a list of rules. Keeping it in the data directory means an adopting
/// organisation can rewrite the bin descriptions without touching code.
const GUIDANCE_FILE: &str = "guidance.md";

/// Classification category for waste items
#[derive(Debug, Clone, Serialize, PartialEq, Eq, Hash, Default)]
pub enum WasteCategory {
    Recyclable,
    NonRecyclable,
    GardenWaste,
    SpecialWaste,
    #[default]
    Unknown,
}

impl WasteCategory {
    pub fn bin_color(&self) -> &'static str {
        match self {
            WasteCategory::Recyclable => "blue",
            WasteCategory::NonRecyclable => "black/grey",
            WasteCategory::GardenWaste => "green",
            WasteCategory::SpecialWaste => "special",
            WasteCategory::Unknown => "unknown",
        }
    }

    pub fn display_name_en(&self) -> &'static str {
        match self {
            WasteCategory::Recyclable => "Recyclable",
            WasteCategory::NonRecyclable => "Non-recyclable",
            WasteCategory::GardenWaste => "Garden waste",
            WasteCategory::SpecialWaste => "Special waste",
            WasteCategory::Unknown => "Unknown",
        }
    }

    pub fn display_name_zh(&self) -> &'static str {
        match self {
            WasteCategory::Recyclable => "可回收物",
            WasteCategory::NonRecyclable => "不可回收物",
            WasteCategory::GardenWaste => "花园垃圾",
            WasteCategory::SpecialWaste => "特殊垃圾",
            WasteCategory::Unknown => "未知",
        }
    }

    /// Accept the labels operators are likely to type in an imported file.
    ///
    /// The enum's own variant names serialize as `Recyclable` and
    /// `NonRecyclable`; the aliases also cover display names, snake_case,
    /// kebab-case and the Chinese labels used in the bundled rule files.
    pub fn from_label(value: &str) -> Result<Self, String> {
        // Accept values copied from the markdown files, e.g.
        // "可回收物 (Recyclable)" or "Blue bin (recyclable)".
        let base = value.split('(').next().unwrap_or(value);
        let normalized = base
            .trim()
            .to_lowercase()
            .replace('_', " ")
            .replace('-', " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");

        match normalized.as_str() {
            "recyclable" | "recyclables" | "recycle" | "可回收" | "可回收物" => {
                Ok(WasteCategory::Recyclable)
            }
            "non recyclable" | "nonrecyclable" | "general waste" | "不可回收" | "不可回收物" => {
                Ok(WasteCategory::NonRecyclable)
            }
            "garden" | "garden waste" | "gardenwaste" | "花园" | "花园垃圾" => {
                Ok(WasteCategory::GardenWaste)
            }
            "special" | "special waste" | "specialwaste" | "特殊" | "特殊垃圾" => {
                Ok(WasteCategory::SpecialWaste)
            }
            "unknown" | "未知" => Ok(WasteCategory::Unknown),
            other => Err(format!(
                "unknown category '{other}'; use Recyclable, Non-recyclable, Garden waste, Special waste or Unknown"
            )),
        }
    }
}

impl<'de> Deserialize<'de> for WasteCategory {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        WasteCategory::from_label(&raw).map_err(serde::de::Error::custom)
    }
}

/// Condition for a rule
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuleCondition {
    pub name: String,
    #[serde(default)]
    pub description: String,
}

/// Outcome of a rule
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuleOutcome {
    #[serde(default)]
    pub category: WasteCategory,
    #[serde(default)]
    pub bin: String,
    #[serde(default)]
    pub reason_en: String,
    #[serde(default)]
    pub reason_zh: String,
    #[serde(default)]
    pub instructions_en: Option<String>,
    #[serde(default)]
    pub instructions_zh: Option<String>,
}

/// A single classification rule
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rule {
    /// Stable identifier used by the admin API. Assigned when a rule is
    /// created or first imported; empty only for freshly parsed markdown.
    #[serde(default)]
    pub id: String,
    pub item_name: String,
    #[serde(default)]
    pub item_name_en: Option<String>,
    #[serde(default)]
    pub conditions: Vec<RuleCondition>,
    pub outcome: RuleOutcome,
}

/// Complete set of rules for a waste classification system
#[derive(Debug, Clone, Default)]
pub struct RuleSet {
    rules: HashMap<String, Vec<Rule>>,
}

/// The document the admin UI reads, edits, imports and exports.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RulesDocument {
    #[serde(default = "default_document_version")]
    pub version: u32,
    #[serde(default)]
    pub updated_at: Option<String>,
    /// Free-form operator guidance, appended verbatim to the model prompt.
    #[serde(default)]
    pub guidance: String,
    #[serde(default)]
    pub rules: Vec<Rule>,
}

fn default_document_version() -> u32 {
    1
}

impl Default for RulesDocument {
    fn default() -> Self {
        Self {
            version: default_document_version(),
            updated_at: None,
            guidance: String::new(),
            rules: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportMode {
    Replace,
    Merge,
}

impl ImportMode {
    pub fn parse(value: &str) -> Result<Self> {
        match value.trim().to_lowercase().as_str() {
            "" | "replace" | "full" => Ok(ImportMode::Replace),
            "merge" => Ok(ImportMode::Merge),
            other => Err(anyhow!(
                "unknown import mode '{other}'; use 'replace' or 'merge'"
            )),
        }
    }
}

#[derive(Debug, Clone)]
struct EngineState {
    set: RuleSet,
    guidance: String,
    updated_at: Option<String>,
}

impl Default for EngineState {
    fn default() -> Self {
        Self {
            set: RuleSet::default(),
            guidance: String::new(),
            updated_at: None,
        }
    }
}

/// Engine for managing and querying classification rules.
///
/// Rules are loaded from the bundled markdown directory on first start. Once
/// the admin saves anything, the writable JSON store becomes authoritative so
/// deletions and edits survive restarts. Every mutation writes the store
/// before swapping memory, which keeps disk and memory in sync.
pub struct RuleEngine {
    state: Arc<RwLock<EngineState>>,
    rules_dir: PathBuf,
    store_path: PathBuf,
}

impl RuleEngine {
    pub fn new(rules_dir: impl AsRef<Path>, store_path: impl AsRef<Path>) -> Result<Self> {
        let engine = Self {
            state: Arc::new(RwLock::new(EngineState::default())),
            rules_dir: rules_dir.as_ref().to_path_buf(),
            store_path: store_path.as_ref().to_path_buf(),
        };
        engine.load_rules()?;
        Ok(engine)
    }

    /// Load the store when it exists, otherwise seed from the bundled
    /// markdown files. A corrupt store is reported but does not prevent the
    /// server from starting.
    pub fn load_rules(&self) -> Result<()> {
        let (next, source) = if self.store_path.exists() {
            match self.read_store() {
                Ok(document) => {
                    let rules = normalize_rules(document.rules);
                    (
                        EngineState {
                            set: RuleSet::from_rules(rules),
                            guidance: document.guidance,
                            updated_at: document.updated_at,
                        },
                        "store",
                    )
                }
                Err(error) => {
                    tracing::error!(
                        path = %self.store_path.display(),
                        %error,
                        "Failed to read rules store; falling back to bundled rules"
                    );
                    (self.load_bundled_rules()?, "bundled (store unreadable)")
                }
            }
        } else {
            (self.load_bundled_rules()?, "bundled")
        };

        let rule_count = next.set.get_all_rules().len();
        let mut state = self
            .state
            .write()
            .map_err(|_| anyhow!("Failed to acquire write lock on rules"))?;
        *state = next;

        tracing::info!(
            rules = rule_count,
            source,
            rules_dir = %self.rules_dir.display(),
            store = %self.store_path.display(),
            "Rule engine loaded"
        );
        Ok(())
    }

    fn load_bundled_rules(&self) -> Result<EngineState> {
        let mut set = RuleSet::default();
        let mut guidance = String::new();

        if self.rules_dir.exists() {
            let mut paths = std::fs::read_dir(&self.rules_dir)
                .with_context(|| format!("Failed to read rules directory {:?}", self.rules_dir))?
                .filter_map(|entry| entry.ok().map(|entry| entry.path()))
                .filter(|path| path.extension().and_then(|e| e.to_str()) == Some("md"))
                .collect::<Vec<_>>();
            paths.sort();

            for path in paths {
                let name = path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or_default();

                // `guidance.md` is prose appended to the prompt, not a rule list.
                if name == GUIDANCE_FILE {
                    match std::fs::read_to_string(&path) {
                        Ok(content) => guidance = content.trim().to_string(),
                        Err(error) => tracing::warn!(
                            path = %path.display(),
                            %error,
                            "Skipping unreadable guidance file"
                        ),
                    }
                    continue;
                }

                // Documentation sits beside the rules and contains examples;
                // never parse it as a rule set.
                if name.eq_ignore_ascii_case("readme.md") {
                    continue;
                }

                let content = std::fs::read_to_string(&path)
                    .with_context(|| format!("Failed to read rule file {:?}", path))?;
                match super::parser::parse_markdown_rules(&content) {
                    Ok(file_rules) => {
                        for rule in file_rules {
                            set.add_rule(rule);
                        }
                    }
                    Err(error) => {
                        tracing::warn!(path = %path.display(), %error, "Skipping rule file");
                    }
                }
            }
        }

        Ok(EngineState {
            set: RuleSet::from_rules(normalize_rules(set.get_all_rules())),
            guidance,
            updated_at: None,
        })
    }

    fn read_store(&self) -> Result<RulesDocument> {
        let content = std::fs::read_to_string(&self.store_path)
            .with_context(|| format!("Failed to read {:?}", self.store_path))?;
        serde_json::from_str(&content)
            .with_context(|| format!("Failed to parse {:?}", self.store_path))
    }

    fn persist(&self, state: &EngineState) -> Result<()> {
        let document = RulesDocument {
            version: default_document_version(),
            updated_at: state.updated_at.clone(),
            guidance: state.guidance.clone(),
            rules: state.set.get_all_rules(),
        };
        let payload = serde_json::to_vec_pretty(&document)
            .context("Failed to serialize the rules document")?;

        if let Some(parent) = self.store_path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create {:?}", parent))?;
        }

        let tmp = self.store_path.with_extension("json.tmp");
        std::fs::write(&tmp, payload).with_context(|| format!("Failed to write {:?}", tmp))?;
        std::fs::rename(&tmp, &self.store_path)
            .with_context(|| format!("Failed to replace {:?}", self.store_path))?;
        Ok(())
    }

    /// Apply a mutation to a copy, persist it, then swap it into memory.
    fn mutate<T>(&self, change: impl FnOnce(&mut EngineState) -> Result<T>) -> Result<T> {
        let mut state = self
            .state
            .write()
            .map_err(|_| anyhow!("Failed to acquire write lock on rules"))?;

        let mut next = state.clone();
        let result = change(&mut next)?;
        next.updated_at = Some(Utc::now().to_rfc3339());
        self.persist(&next)?;
        *state = next;
        Ok(result)
    }

    pub fn document(&self) -> RulesDocument {
        match self.state.read() {
            Ok(state) => RulesDocument {
                version: default_document_version(),
                updated_at: state.updated_at.clone(),
                guidance: state.guidance.clone(),
                rules: state.set.get_all_rules(),
            },
            Err(_) => RulesDocument::default(),
        }
    }

    pub fn create_rule(&self, rule: Rule) -> Result<Rule> {
        self.mutate(|state| {
            let mut rule = rule;
            if rule.id.trim().is_empty() || state.set.contains_id(&rule.id) {
                rule.id = uuid::Uuid::new_v4().to_string();
            }
            validate_rule(&rule)?;
            state.set.add_rule(rule.clone());
            Ok(rule)
        })
    }

    pub fn update_rule(&self, id: &str, mut rule: Rule) -> Result<Rule> {
        self.mutate(|state| {
            rule.id = id.to_string();
            validate_rule(&rule)?;
            state
                .set
                .replace_by_id(id, rule.clone())
                .ok_or_else(|| anyhow!("Rule '{id}' was not found"))?;
            Ok(rule)
        })
    }

    pub fn delete_rule(&self, id: &str) -> Result<()> {
        self.mutate(|state| {
            state
                .set
                .remove_by_id(id)
                .map(|_| ())
                .ok_or_else(|| anyhow!("Rule '{id}' was not found"))
        })
    }

    pub fn replace_all(&self, document: RulesDocument) -> Result<usize> {
        self.mutate(|state| {
            let rules = normalize_rules(document.rules);
            for rule in &rules {
                validate_rule(rule)?;
            }
            state.set = RuleSet::from_rules(rules);
            state.guidance = document.guidance;
            Ok(state.set.get_all_rules().len())
        })
    }

    pub fn import(&self, document: RulesDocument, mode: ImportMode) -> Result<usize> {
        self.mutate(|state| {
            let incoming = normalize_rules(document.rules);
            for rule in &incoming {
                validate_rule(rule)?;
            }

            match mode {
                ImportMode::Replace => {
                    state.set = RuleSet::from_rules(incoming);
                }
                ImportMode::Merge => {
                    for rule in incoming {
                        if !rule.id.is_empty() && state.set.contains_id(&rule.id) {
                            let id = rule.id.clone();
                            state.set.replace_by_id(&id, rule);
                        } else {
                            state.set.add_rule(rule);
                        }
                    }
                }
            }

            if !document.guidance.trim().is_empty() {
                state.guidance = document.guidance;
            }
            Ok(state.set.get_all_rules().len())
        })
    }

    pub fn set_guidance(&self, guidance: String) -> Result<()> {
        self.mutate(|state| {
            state.guidance = guidance;
            Ok(())
        })
    }

    /// Render the live rule set as the prompt's "Classification rules" block.
    ///
    /// This is called for every classification, so an admin edit applies to
    /// the next request without a restart.
    pub fn prompt_text(&self) -> String {
        let state = match self.state.read() {
            Ok(state) => state,
            Err(_) => return crate::llm::prompt::no_rules_notice().to_string(),
        };

        let rules = state.set.get_all_rules();
        if rules.is_empty() && state.guidance.trim().is_empty() {
            return crate::llm::prompt::no_rules_notice().to_string();
        }

        render_prompt(&rules, &state.guidance)
    }

    /// Query rules for a specific item with optional conditions
    pub fn query(&self, item_name: &str, conditions: Option<Vec<String>>) -> Vec<RuleOutcome> {
        let rules = match self.state.read() {
            Ok(state) => state,
            Err(_) => {
                tracing::error!("Failed to acquire read lock on rules");
                return vec![];
            }
        };

        let normalized_name = item_name.to_lowercase().trim().to_string();

        if let Some(rules_for_item) = rules.set.rules.get(&normalized_name) {
            if let Some(conditions) = conditions {
                let matching_rules: Vec<_> = rules_for_item
                    .iter()
                    .filter(|rule| {
                        rule.conditions.iter().all(|c| {
                            conditions
                                .iter()
                                .any(|cond| cond.to_lowercase().contains(&c.name.to_lowercase()))
                        })
                    })
                    .cloned()
                    .collect();

                if !matching_rules.is_empty() {
                    return matching_rules.into_iter().map(|r| r.outcome).collect();
                }
            }

            rules_for_item.iter().map(|r| r.outcome.clone()).collect()
        } else {
            vec![]
        }
    }

    /// Get all loaded rules
    pub fn get_all_rules(&self) -> Vec<Rule> {
        match self.state.read() {
            Ok(state) => state.set.get_all_rules(),
            Err(_) => vec![],
        }
    }

    /// Get the rules directory path
    pub fn rules_dir(&self) -> &Path {
        &self.rules_dir
    }

    /// Get the writable JSON store path
    pub fn store_path(&self) -> &Path {
        &self.store_path
    }
}

impl RuleSet {
    pub fn add_rule(&mut self, rule: Rule) {
        let normalized_name = rule.item_name.to_lowercase().trim().to_string();
        self.rules
            .entry(normalized_name)
            .or_insert_with(Vec::new)
            .push(rule);
    }

    pub fn from_rules(rules: Vec<Rule>) -> Self {
        let mut set = Self::default();
        for rule in rules {
            set.add_rule(rule);
        }
        set
    }

    pub fn contains_id(&self, id: &str) -> bool {
        self.rules.values().flatten().any(|rule| rule.id == id)
    }

    pub fn remove_by_id(&mut self, id: &str) -> Option<Rule> {
        let mut removed = None;
        self.rules.retain(|_, rules| {
            if let Some(position) = rules.iter().position(|rule| rule.id == id) {
                removed = Some(rules.remove(position));
            }
            !rules.is_empty()
        });
        removed
    }

    pub fn replace_by_id(&mut self, id: &str, rule: Rule) -> Option<Rule> {
        let old = self.remove_by_id(id)?;
        self.add_rule(rule);
        Some(old)
    }

    pub fn get_all_rules(&self) -> Vec<Rule> {
        let mut rules: Vec<Rule> = self.rules.values().flatten().cloned().collect();
        rules.sort_by(|a, b| {
            a.item_name
                .cmp(&b.item_name)
                .then_with(|| a.outcome.bin.cmp(&b.outcome.bin))
                .then_with(|| {
                    let a_condition = a.conditions.first().map(|c| c.name.as_str()).unwrap_or("");
                    let b_condition = b.conditions.first().map(|c| c.name.as_str()).unwrap_or("");
                    a_condition.cmp(b_condition)
                })
        });
        rules
    }
}

/// Give every rule a stable, unique ID. Duplicate or empty IDs are replaced.
fn normalize_rules(rules: Vec<Rule>) -> Vec<Rule> {
    let mut seen = HashSet::new();
    rules
        .into_iter()
        .map(|mut rule| {
            if rule.id.trim().is_empty() || seen.contains(&rule.id) {
                rule.id = uuid::Uuid::new_v4().to_string();
            }
            seen.insert(rule.id.clone());
            rule
        })
        .collect()
}

fn validate_rule(rule: &Rule) -> Result<()> {
    if rule.item_name.trim().is_empty() {
        return Err(anyhow!("item_name is required"));
    }
    if rule.outcome.bin.trim().is_empty() {
        return Err(anyhow!(
            "bin is required for rule '{}'",
            rule.item_name.trim()
        ));
    }
    Ok(())
}

fn render_prompt(rules: &[Rule], guidance: &str) -> String {
    let mut grouped: BTreeMap<&str, Vec<&Rule>> = BTreeMap::new();
    for rule in rules {
        grouped
            .entry(rule.item_name.as_str())
            .or_default()
            .push(rule);
    }

    let mut output = String::from(
        "Classification rules for this deployment.\n\
         Apply the most specific rule that matches the item and its condition. \
         Each rule states the item, condition, category, bin, reason and disposal instructions.\n\n",
    );

    for (item_name, item_rules) in grouped {
        let english_name = item_rules
            .iter()
            .find_map(|rule| rule.item_name_en.as_deref())
            .filter(|name| !name.trim().is_empty());

        match english_name {
            Some(name) => output.push_str(&format!("### {item_name} ({name})\n")),
            None => output.push_str(&format!("### {item_name}\n")),
        }

        for rule in item_rules {
            let condition = if rule.conditions.is_empty() {
                "Any condition".to_string()
            } else {
                rule.conditions
                    .iter()
                    .map(|condition| {
                        if condition.description.trim().is_empty() {
                            condition.name.clone()
                        } else {
                            format!("{} ({})", condition.name, condition.description)
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("; ")
            };

            output.push_str(&format!(
                "- Condition: {condition}\n  Category: {} | Bin: {}\n",
                rule.outcome.category.display_name_en(),
                rule.outcome.bin
            ));

            if !rule.outcome.reason_en.trim().is_empty() {
                output.push_str(&format!(
                    "  Reason (EN): {}\n",
                    rule.outcome.reason_en.trim()
                ));
            }
            if !rule.outcome.reason_zh.trim().is_empty() {
                output.push_str(&format!(
                    "  Reason (ZH): {}\n",
                    rule.outcome.reason_zh.trim()
                ));
            }
            if let Some(instructions) = rule.outcome.instructions_en.as_deref() {
                if !instructions.trim().is_empty() {
                    output.push_str(&format!("  Instructions (EN): {}\n", instructions.trim()));
                }
            }
            if let Some(instructions) = rule.outcome.instructions_zh.as_deref() {
                if !instructions.trim().is_empty() {
                    output.push_str(&format!("  Instructions (ZH): {}\n", instructions.trim()));
                }
            }
        }

        output.push('\n');
    }

    if !guidance.trim().is_empty() {
        output.push_str(
            "## Additional operator guidance\n\
             This guidance is authoritative. If it conflicts with a rule above, follow this guidance.\n\n",
        );
        output.push_str(guidance.trim());
        output.push('\n');
    }

    output
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_store() -> PathBuf {
        std::env::temp_dir()
            .join(format!("ecoright-rules-test-{}", uuid::Uuid::new_v4()))
            .join("rules.json")
    }

    fn sample_rule(item: &str) -> Rule {
        Rule {
            id: String::new(),
            item_name: item.to_string(),
            item_name_en: Some("Sample".to_string()),
            conditions: vec![RuleCondition {
                name: "clean".to_string(),
                description: "Clean and dry".to_string(),
            }],
            outcome: RuleOutcome {
                category: WasteCategory::Recyclable,
                bin: "蓝色桶".to_string(),
                reason_en: "Recyclable".to_string(),
                reason_zh: "可回收".to_string(),
                instructions_en: Some("Rinse".to_string()),
                instructions_zh: Some("冲洗".to_string()),
            },
        }
    }

    #[test]
    fn category_aliases_are_accepted() {
        assert_eq!(
            WasteCategory::from_label("non-recyclable").unwrap(),
            WasteCategory::NonRecyclable
        );
        assert_eq!(
            WasteCategory::from_label("不可回收物").unwrap(),
            WasteCategory::NonRecyclable
        );
        assert_eq!(
            WasteCategory::from_label("Garden Waste").unwrap(),
            WasteCategory::GardenWaste
        );
        assert!(WasteCategory::from_label("compost").is_err());
    }

    #[test]
    fn create_update_delete_round_trip() {
        let store = temp_store();
        let engine = RuleEngine::new("/nonexistent-rules-dir", &store).unwrap();

        let created = engine.create_rule(sample_rule("测试物品")).unwrap();
        assert!(!created.id.is_empty());
        assert_eq!(engine.get_all_rules().len(), 1);
        assert!(store.exists());

        let mut updated = created.clone();
        updated.outcome.bin = "黑色/灰色桶".to_string();
        engine.update_rule(&created.id, updated).unwrap();
        assert_eq!(engine.get_all_rules()[0].outcome.bin, "黑色/灰色桶");

        let reloaded = RuleEngine::new("/nonexistent-rules-dir", &store).unwrap();
        assert_eq!(reloaded.get_all_rules().len(), 1);
        assert_eq!(reloaded.get_all_rules()[0].outcome.bin, "黑色/灰色桶");

        engine.delete_rule(&created.id).unwrap();
        assert!(engine.get_all_rules().is_empty());

        std::fs::remove_dir_all(store.parent().unwrap()).ok();
    }

    #[test]
    fn prompt_contains_rules_and_guidance() {
        let store = temp_store();
        let engine = RuleEngine::new("/nonexistent-rules-dir", &store).unwrap();
        engine.create_rule(sample_rule("测试物品")).unwrap();
        engine
            .set_guidance("咖啡胶囊即使干净也投入普通垃圾。".to_string())
            .unwrap();

        let prompt = engine.prompt_text();
        assert!(prompt.contains("测试物品"));
        assert!(prompt.contains("蓝色桶"));
        assert!(prompt.contains("咖啡胶囊"));
        assert!(prompt.contains("authoritative"));

        std::fs::remove_dir_all(store.parent().unwrap()).ok();
    }

    #[test]
    fn bundled_markdown_renders_into_the_prompt() {
        // Cargo runs package tests from the crate directory.
        let engine = RuleEngine::new("../../rules", temp_store()).unwrap();
        let rules = engine.get_all_rules();
        assert_eq!(rules.len(), 25, "bundled rule blocks");
        assert!(rules
            .iter()
            .any(|rule| rule.item_name_en.as_deref() == Some("Plastic Bottle")));

        let prompt = engine.prompt_text();
        assert!(prompt.contains("### 塑料瓶 (Plastic Bottle)"));
        // Bin labels are what the user sees; the Singapore seed writes them in
        // English, with the Chinese term kept in parentheses for operators.
        assert!(prompt.contains("Blue bin"));
        assert!(prompt.contains("Non-recyclable"));
        // rules/guidance.md is prose: it must reach the prompt as operator
        // guidance, not be parsed into extra rule blocks.
        assert!(prompt.contains("Additional operator guidance"));
        assert!(prompt.contains("Pizza boxes"));
    }

    #[test]
    fn import_replace_and_merge() {
        let store = temp_store();
        let engine = RuleEngine::new("/nonexistent-rules-dir", &store).unwrap();

        let first = engine.create_rule(sample_rule("物品A")).unwrap();
        engine
            .import(
                RulesDocument {
                    rules: vec![sample_rule("物品B")],
                    ..RulesDocument::default()
                },
                ImportMode::Merge,
            )
            .unwrap();
        assert_eq!(engine.get_all_rules().len(), 2);

        engine
            .import(
                RulesDocument {
                    rules: vec![sample_rule("物品C")],
                    guidance: "only C".to_string(),
                    ..RulesDocument::default()
                },
                ImportMode::Replace,
            )
            .unwrap();
        let document = engine.document();
        assert_eq!(document.rules.len(), 1);
        assert_eq!(document.rules[0].item_name, "物品C");
        assert_eq!(document.guidance, "only C");
        assert!(!engine.get_all_rules().iter().any(|r| r.id == first.id));

        std::fs::remove_dir_all(store.parent().unwrap()).ok();
    }
}

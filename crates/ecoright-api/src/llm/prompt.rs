use serde::{Deserialize, Serialize};

/// Result of waste classification
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClassificationResult {
    pub item: String,
    #[serde(default)]
    pub item_zh: String,
    #[serde(default)]
    pub item_ms: Option<String>,
    #[serde(default)]
    pub item_ta: Option<String>,
    pub category: String,
    #[serde(default)]
    pub category_zh: String,
    #[serde(default)]
    pub category_ms: Option<String>,
    #[serde(default)]
    pub category_ta: Option<String>,
    pub bin: String,
    #[serde(default)]
    pub bin_color: String,
    pub reason: String,
    #[serde(default)]
    pub reason_zh: String,
    #[serde(default)]
    pub reason_ms: Option<String>,
    #[serde(default)]
    pub reason_ta: Option<String>,
    pub instructions: Option<String>,
    pub instructions_zh: Option<String>,
    #[serde(default)]
    pub instructions_ms: Option<String>,
    #[serde(default)]
    pub instructions_ta: Option<String>,
    pub confidence: f32,
}

/// Response from LLM for step 2 (classification) or single step
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClassificationResponse {
    pub results: Vec<ClassificationResult>,
    pub raw_text: String,
}

/// Instruction telling the model which language the user reads.
///
/// Singapore's four official languages are supported: English, Chinese,
/// Malay and Tamil. Unknown codes fall back to English rather than failing,
/// so a stale client never breaks classification.
pub fn language_instruction(lang: &str) -> &'static str {
    match lang {
        "zh" => "Please respond in Simplified Chinese.",
        "ms" => "Please respond in Malay (Bahasa Melayu).",
        "ta" => "Please respond in Tamil (தமிழ்).",
        _ => "Please respond in English.",
    }
}

/// Builder for creating prompts with rule injection
pub struct PromptBuilder {
    rules_text: String,
    language: String,
    question: Option<String>,
}

impl PromptBuilder {
    pub fn new() -> Self {
        Self {
            rules_text: String::new(),
            language: "en".to_string(),
            question: None,
        }
    }

    pub fn with_rules(mut self, rules: &str) -> Self {
        self.rules_text = rules.to_string();
        self
    }

    pub fn with_language(mut self, lang: &str) -> Self {
        self.language = lang.to_string();
        self
    }

    /// The user's own question about the photo ("Can I recycle the lid too?").
    ///
    /// It used to be stored but never sent to the model, so a follow-up scan
    /// returned the same answer as the first one. It now travels with the
    /// prompt and must be answered inside the same JSON shape.
    pub fn with_question(mut self, question: Option<&str>) -> Self {
        self.question = question
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string);
        self
    }

    /// Build single-step prompt
    pub fn build_single_step(&self) -> String {
        let lang_instruction = language_instruction(&self.language);
        let question_block = match &self.question {
            Some(question) => format!(
                "\nThe user asks: \"{question}\"\n\
                 Answer that question directly. Keep the JSON shape below: put the answer in \
                 \"reason\" and \"instructions\", and still list every waste item you can see.\n"
            ),
            None => String::new(),
        };

        format!(
            r#"You are a waste classification expert. The rules below define the bins and categories used by this deployment.

{lang_instruction}
{question_block}
Analyze the uploaded image and identify all waste items. For each item, provide:
1. Item name (in English, Chinese, Malay and Tamil)
2. Current condition (e.g., clean, contaminated, broken, etc.)
3. Classification based on the rules below
4. Which bin to dispose it in
5. Reason for the classification
6. Disposal instructions

Use the category and bin wording exactly as it appears in the matching rule.
Do not invent bins or categories.

Classification rules:
{rules_text}

Respond in this JSON format:
{{
  "results": [
    {{
      "item": "item name in English",
      "item_zh": "物品中文名称",
      "item_ms": "nama item dalam Bahasa Melayu",
      "item_ta": "தமிழில் பொருளின் பெயர்",
      "category": "the category named by the matching rule",
      "category_zh": "分类中文",
      "category_ms": "kategori dalam Bahasa Melayu",
      "category_ta": "தமிழில் வகை",
      "bin": "the bin named by the matching rule",
      "bin_color": "the colour of that bin",
      "reason": "explanation in English",
      "reason_zh": "中文解释",
      "reason_ms": "penjelasan dalam Bahasa Melayu",
      "reason_ta": "தமிழில் விளக்கம்",
      "instructions": "disposal instructions in English",
      "instructions_zh": "中文处理指导",
      "instructions_ms": "arahan pelupusan dalam Bahasa Melayu",
      "instructions_ta": "தமிழில் அகற்றும் வழிமுறைகள்",
      "confidence": 0.95
    }}
  ]
}}

IMPORTANT: All fields must be present. Use empty string "" if a field has no value. Every localized field (zh, ms, ta) must be written in its own language and script."#,
            lang_instruction = lang_instruction,
            question_block = question_block,
            rules_text = self.rules_text
        )
    }

    /// Build the classification prompt.
    pub fn build(&self) -> String {
        self.build_single_step()
    }
}

/// Used when a deployment has loaded no rule set at all.
///
/// The rules are data (`rules/*.md`, or `settings/rules.json`). This crate
/// deliberately ships no built-in waste policy, so an adopting organisation can
/// supply its own without editing code — and so a deployment can never silently
/// fall back to rules nobody maintains.
pub fn no_rules_notice() -> &'static str {
    "No classification rule set is loaded for this deployment. \
     Classify only what is unambiguous, keep the answer conservative, and tell \
     the user to check the local authority's guidance."
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_prompt_builder_single_step() {
        let builder = PromptBuilder::new()
            .with_rules("## 塑料瓶 (Plastic Bottle)\n- **垃圾桶**: 蓝色桶 (Blue bin)")
            .with_language("en");

        let prompt = builder.build();
        assert!(prompt.contains("waste classification expert"));
        assert!(prompt.contains("Plastic Bottle"));
        assert!(prompt.contains("JSON format"));
        // The schema must not hardcode a bin vocabulary; the rules provide it.
        assert!(!prompt.contains("Blue bin/Black bin"));
    }

    #[test]
    fn no_rules_notice_mentions_no_rule_set() {
        assert!(no_rules_notice().contains("No classification rule set"));
    }

    #[test]
    fn question_is_carried_into_the_prompt() {
        let prompt = PromptBuilder::new()
            .with_rules("## Bottle\n- **Bin**: Blue bin")
            .with_question(Some("Can I recycle the cap too?"))
            .build();
        assert!(prompt.contains("The user asks: \"Can I recycle the cap too?\""));
        assert!(prompt.contains("Answer that question directly"));
    }

    #[test]
    fn blank_question_adds_nothing() {
        let prompt = PromptBuilder::new().with_question(Some("   ")).build();
        assert!(!prompt.contains("The user asks"));
    }
}

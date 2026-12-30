use serde::{Deserialize, Serialize};

/// Request for waste classification
#[derive(Debug, Clone, Deserialize)]
pub struct ClassificationRequest {
    pub lang: Option<String>,
}

/// Response from waste classification
#[derive(Debug, Clone, Serialize)]
pub struct ClassificationResponse {
    pub success: bool,
    pub file_id: String,
    pub file_url: String,
    pub results: Vec<ClassificationResult>,
    pub processing_time_ms: u64,
    pub message: String,
    /// Dataset record id, used by clients to attach feedback or corrections.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub record_id: Option<String>,
    /// Conversation/session id, echoed back so clients can keep turns together.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
}

/// Single classification result for an item.
///
/// English is the canonical field set; `_zh`, `_ms` and `_ta` carry the other
/// official languages of Singapore. The non-English fields are optional so a
/// model that ignores them still produces a usable result.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClassificationResult {
    pub item: String,
    pub item_zh: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_ms: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_ta: Option<String>,
    pub category: String,
    pub category_zh: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category_ms: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category_ta: Option<String>,
    pub bin: String,
    pub bin_color: String,
    pub reason: String,
    pub reason_zh: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason_ms: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason_ta: Option<String>,
    pub instructions: Option<String>,
    pub instructions_zh: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instructions_ms: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instructions_ta: Option<String>,
    pub confidence: f32,
}

/// Classification error response
#[derive(Debug, Clone, Serialize)]
pub struct ClassificationError {
    pub success: bool,
    pub error: String,
    pub error_code: String,
}

impl ClassificationResponse {
    pub fn success(
        file_id: String,
        file_url: String,
        results: Vec<ClassificationResult>,
        processing_time_ms: u64,
    ) -> Self {
        let message = if results.is_empty() {
            "No waste items identified".to_string()
        } else {
            format!("Successfully classified {} item(s)", results.len())
        };

        Self {
            success: true,
            file_id,
            file_url,
            results,
            processing_time_ms,
            message,
            record_id: None,
            session_id: None,
        }
    }
}

impl ClassificationResult {
    pub fn from_llm_result(result: crate::llm::prompt::ClassificationResult) -> Self {
        Self {
            item: result.item,
            item_zh: result.item_zh,
            item_ms: result.item_ms.filter(|s| !s.trim().is_empty()),
            item_ta: result.item_ta.filter(|s| !s.trim().is_empty()),
            category: result.category,
            category_zh: result.category_zh,
            category_ms: result.category_ms.filter(|s| !s.trim().is_empty()),
            category_ta: result.category_ta.filter(|s| !s.trim().is_empty()),
            bin: result.bin,
            bin_color: result.bin_color,
            reason: result.reason,
            reason_zh: result.reason_zh,
            reason_ms: result.reason_ms.filter(|s| !s.trim().is_empty()),
            reason_ta: result.reason_ta.filter(|s| !s.trim().is_empty()),
            instructions: result.instructions,
            instructions_zh: result.instructions_zh,
            instructions_ms: result.instructions_ms.filter(|s| !s.trim().is_empty()),
            instructions_ta: result.instructions_ta.filter(|s| !s.trim().is_empty()),
            confidence: result.confidence,
        }
    }
}

impl ClassificationError {
    pub fn new(error: String, error_code: String) -> Self {
        Self {
            success: false,
            error,
            error_code,
        }
    }

    pub fn missing_image() -> Self {
        Self::new(
            "No image file provided".to_string(),
            "MISSING_IMAGE".to_string(),
        )
    }

    pub fn llm_error(error: String) -> Self {
        Self::new(error, "LLM_ERROR".to_string())
    }

    pub fn internal_error(error: String) -> Self {
        Self::new(error, "INTERNAL_ERROR".to_string())
    }
}

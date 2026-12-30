use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

use super::classification::ClassificationResult;

/// Version of the dataset record schema. Bump when fields change incompatibly.
pub const DATASET_SCHEMA_VERSION: &str = "1.0";

/// Reference to the image stored on disk.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageRef {
    pub file_id: String,
    pub stored_path: String,
    pub mime_type: String,
    pub file_size: u64,
    pub original_filename: String,
}

/// What the user asked, in addition to the image.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UserInput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_query: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub voice_transcript: Option<String>,
}

/// Everything needed to reproduce the model call.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LlmTrace {
    pub provider: String,
    pub model: String,
    /// Pool endpoint used for this call, or the last attempted one on failure.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,
    pub prompt_strategy: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw_response: Option<String>,
    pub latency_ms: u64,
}

/// Outcome of one classification request.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordResult {
    pub success: bool,
    pub items: Vec<ClassificationResult>,
    pub item_count: usize,
    pub avg_confidence: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl RecordResult {
    pub fn from_items(items: Vec<ClassificationResult>) -> Self {
        let item_count = items.len();
        let avg_confidence = if item_count == 0 {
            0.0
        } else {
            items.iter().map(|i| i.confidence).sum::<f32>() / item_count as f32
        };
        Self {
            success: true,
            items,
            item_count,
            avg_confidence,
            error: None,
        }
    }

    pub fn failure(error: impl Into<String>) -> Self {
        Self {
            success: false,
            items: Vec::new(),
            item_count: 0,
            avg_confidence: 0.0,
            error: Some(error.into()),
        }
    }
}

/// One immutable training-data record: image + question + model answer.
///
/// Records are append-only JSONL. Corrections are stored separately as
/// [`Feedback`] events so the original model output is never overwritten.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClassificationRecord {
    pub schema_version: String,
    pub record_id: String,
    pub file_id: String,
    pub session_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
    pub platform: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub app_version: Option<String>,
    pub language: String,
    pub created_at: DateTime<Utc>,
    pub image: ImageRef,
    pub user_input: UserInput,
    pub llm: LlmTrace,
    pub result: RecordResult,
    /// Whether the user explicitly allowed this record to be used for model training.
    pub training_consent: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_meta: Option<Value>,
}

/// A user correction / rating attached to an existing record.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Feedback {
    pub schema_version: String,
    pub feedback_id: String,
    pub record_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
    /// "up", "down" or absent when the user only corrected the label.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rating: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub corrected_item: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub corrected_category: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub corrected_bin: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
    pub created_at: DateTime<Utc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meta: Option<Value>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FeedbackRequest {
    pub record_id: String,
    pub file_id: Option<String>,
    pub session_id: Option<String>,
    pub user_id: Option<String>,
    pub rating: Option<String>,
    pub corrected_item: Option<String>,
    pub corrected_category: Option<String>,
    pub corrected_bin: Option<String>,
    pub comment: Option<String>,
    pub meta: Option<Value>,
}

/// One turn of a user/model conversation. Stored separately from the
/// classification record so multi-turn follow-ups stay linked but independent.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConversationTurn {
    pub schema_version: String,
    pub turn_id: String,
    pub session_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub record_id: Option<String>,
    pub role: String,
    pub content: String,
    pub language: String,
    pub platform: String,
    pub created_at: DateTime<Utc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meta: Option<Value>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ConversationRequest {
    pub session_id: Option<String>,
    pub record_id: Option<String>,
    pub role: Option<String>,
    pub content: String,
    pub language: Option<String>,
    pub platform: Option<String>,
    pub meta: Option<Value>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct DatasetQuery {
    pub limit: Option<usize>,
    pub offset: Option<usize>,
    /// ISO-8601 lower bound (inclusive).
    pub from: Option<String>,
    /// ISO-8601 upper bound (inclusive).
    pub to: Option<String>,
    pub platform: Option<String>,
    pub consent_only: Option<bool>,
    pub session_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DatasetStats {
    pub total_records: u64,
    pub consented_records: u64,
    pub failed_records: u64,
    pub total_conversations: u64,
    pub total_feedback: u64,
    pub total_images: u64,
    pub images_bytes: u64,
    pub avg_confidence: f32,
    pub by_month: BTreeMap<String, u64>,
    pub by_category: BTreeMap<String, u64>,
    pub by_platform: BTreeMap<String, u64>,
    pub by_language: BTreeMap<String, u64>,
    pub last_record_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RecordPage {
    pub success: bool,
    pub total: usize,
    pub limit: usize,
    pub offset: usize,
    pub records: Vec<ClassificationRecord>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ConversationPage {
    pub success: bool,
    pub total: usize,
    pub turns: Vec<ConversationTurn>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SystemInfo {
    pub name: String,
    pub version: String,
    pub uptime_seconds: u64,
    pub llm_provider: String,
    pub llm_model: String,
    pub rules_count: usize,
    pub data_dir: String,
    pub admin_auth_enabled: bool,
    pub dataset_schema_version: String,
    /// Per-endpoint health when the LLM pool is enabled; `None` otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub llm_pool: Option<crate::llm::pool::PoolStats>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AdminOverview {
    pub stats: DatasetStats,
    pub system: SystemInfo,
    pub recent_records: Vec<ClassificationRecord>,
}

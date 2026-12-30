use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UploadMetadata {
    pub file_id: String,
    pub original_filename: String,
    pub stored_path: String,
    pub uploaded_at: DateTime<Utc>,
    pub file_size: u64,
    pub mime_type: String,
    pub text_description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UploadResponse {
    pub success: bool,
    pub file_id: String,
    pub file_url: String,
    pub message: String,
}

impl UploadMetadata {
    pub fn new(
        original_filename: String,
        file_size: u64,
        mime_type: String,
        text_description: Option<String>,
    ) -> Self {
        let file_id = Uuid::new_v4().to_string();
        let now = Utc::now();
        let year_month = now.format("%Y-%m").to_string();
        let stored_path = format!("{}/{}.jpg", year_month, file_id);

        Self {
            file_id,
            original_filename,
            stored_path,
            uploaded_at: now,
            file_size,
            mime_type,
            text_description,
        }
    }
}

impl UploadResponse {
    pub fn success(file_id: String, file_url: String) -> Self {
        Self {
            success: true,
            file_id,
            file_url,
            message: "Upload successful".to_string(),
        }
    }
}

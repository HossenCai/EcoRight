use axum::{
    extract::{Multipart, State},
    http::{HeaderMap, StatusCode},
    response::Json,
    routing::post,
    Router,
};
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::Semaphore;
use uuid::Uuid;

use crate::{
    llm::{prompt::PromptBuilder, LlmClient},
    models::{ClassificationError, ClassificationResponse, ClassificationResult},
    rules::RuleEngine,
    services::StorageService,
};

pub fn routes(
    storage: Arc<StorageService>,
    llm_client: Arc<dyn LlmClient>,
    rule_engine: Arc<RuleEngine>,
) -> Router {
    Router::new()
        .route("/api/batch/classify", post(handle_batch_classify))
        .with_state(BatchState {
            storage,
            llm_client,
            rule_engine,
        })
}

#[derive(Clone)]
struct BatchState {
    storage: Arc<StorageService>,
    llm_client: Arc<dyn LlmClient>,
    rule_engine: Arc<RuleEngine>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct BatchResponse {
    pub success: bool,
    pub total: usize,
    pub completed: usize,
    pub failed: usize,
    pub results: Vec<ClassificationResponse>,
    pub processing_time_ms: u64,
}

fn invalid_input(message: String) -> (StatusCode, Json<ClassificationError>) {
    (
        StatusCode::BAD_REQUEST,
        Json(ClassificationError::new(message, "INVALID_REQUEST".into())),
    )
}

async fn handle_batch_classify(
    State(state): State<BatchState>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Result<Json<BatchResponse>, (StatusCode, Json<ClassificationError>)> {
    let start_time = Instant::now();

    // Batch uploads belong to the caller's session, like single scans.
    let session_id = headers
        .get("x-session-id")
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| Uuid::new_v4().to_string());

    // Collect all images from multipart
    let mut images: Vec<(String, Vec<u8>, Option<String>)> = Vec::new();

    while let Some(field) = multipart.next_field().await.map_err(|e| {
        (
            StatusCode::BAD_REQUEST,
            Json(ClassificationError::new(
                format!("Failed to process multipart: {}", e),
                "MULTIPART_ERROR".to_string(),
            )),
        )
    })? {
        let name = field.name().unwrap_or("").to_string();

        if name.starts_with("image") {
            if images.len() >= super::image_input::MAX_BATCH_IMAGES {
                return Err(invalid_input(
                    "A batch may contain at most 10 images".into(),
                ));
            }
            super::image_input::validate_content_type(field.content_type())
                .map_err(invalid_input)?;
            let filename = field.file_name().unwrap_or("unknown.jpg").to_string();

            let data = field.bytes().await.map_err(|e| {
                (
                    StatusCode::BAD_REQUEST,
                    Json(ClassificationError::new(
                        format!("Failed to read file: {}", e),
                        "FILE_READ_ERROR".to_string(),
                    )),
                )
            })?;

            super::image_input::validate_image(&filename, &data).map_err(invalid_input)?;
            images.push((filename, data.to_vec(), None));
        } else if name.starts_with("text") {
            // Associate text with the last image
            if let Some(text) = field.text().await.ok() {
                super::image_input::validate_text(&text).map_err(invalid_input)?;
                if let Some(last) = images.last_mut() {
                    last.2 = Some(text);
                }
            }
        }
    }

    if images.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(ClassificationError::new(
                "No images provided".to_string(),
                "MISSING_IMAGES".to_string(),
            )),
        ));
    }

    // Process images concurrently with semaphore
    let semaphore = Arc::new(Semaphore::new(3)); // Max 3 concurrent
    let mut handles = Vec::new();

    for (filename, image_data, text) in images {
        let permit = semaphore.clone();
        let state = state.clone();
        let session_id = session_id.clone();

        let handle = tokio::spawn(async move {
            let _permit = permit.acquire().await.unwrap();
            process_single_image(state, filename, image_data, text, session_id).await
        });

        handles.push(handle);
    }

    // Collect results
    let mut results = Vec::new();
    let mut failed = 0;

    for handle in handles {
        match handle.await {
            Ok(Ok(response)) => results.push(response),
            Ok(Err(_)) | Err(_) => failed += 1,
        }
    }

    let processing_time_ms = start_time.elapsed().as_millis() as u64;

    let response = BatchResponse {
        success: failed == 0,
        total: results.len() + failed,
        completed: results.len(),
        failed,
        results,
        processing_time_ms,
    };

    Ok(Json(response))
}

async fn process_single_image(
    state: BatchState,
    filename: String,
    image_data: Vec<u8>,
    text: Option<String>,
    session_id: String,
) -> Result<ClassificationResponse, String> {
    // Save image
    let metadata = state
        .storage
        .save_image(&filename, &image_data, text.clone(), Some(&session_id))
        .await
        .map_err(|e| e.to_string())?;

    // Build prompt from the live rule set.
    let prompt_builder = PromptBuilder::new()
        .with_rules(&state.rule_engine.prompt_text())
        .with_language("en");

    let prompt = prompt_builder.build();

    // Classify
    let llm_result = state
        .llm_client
        .classify_waste(&image_data, &prompt)
        .await
        .map_err(|e| e.to_string())?;

    // Convert results
    let results: Vec<ClassificationResult> = llm_result
        .results
        .into_iter()
        .map(ClassificationResult::from_llm_result)
        .collect();

    let file_url = crate::handlers::history::scoped_image_url(&metadata.file_id, &session_id);

    Ok(ClassificationResponse::success(
        metadata.file_id,
        file_url,
        results,
        0, // Processing time not tracked for individual items in batch
    ))
}

use axum::{
    extract::{Multipart, Query, State},
    http::{HeaderMap, StatusCode},
    response::Json,
    routing::post,
    Router,
};
use chrono::Utc;
use std::sync::Arc;
use std::time::Instant;
use uuid::Uuid;

use crate::{
    llm::{prompt::PromptBuilder, LlmClient},
    models::{
        dataset::{
            ClassificationRecord, ImageRef, LlmTrace, RecordResult, UserInput,
            DATASET_SCHEMA_VERSION,
        },
        ClassificationError, ClassificationRequest, ClassificationResponse, ClassificationResult,
    },
    rules::RuleEngine,
    services::{DatasetService, StorageService},
};

pub fn routes(
    storage: Arc<StorageService>,
    dataset: Arc<DatasetService>,
    llm_client: Arc<dyn LlmClient>,
    rule_engine: Arc<RuleEngine>,
) -> Router {
    Router::new()
        .route("/api/classify", post(handle_classify))
        .with_state(ClassificationState {
            storage,
            dataset,
            llm_client,
            rule_engine,
        })
}

#[derive(Clone)]
struct ClassificationState {
    storage: Arc<StorageService>,
    dataset: Arc<DatasetService>,
    llm_client: Arc<dyn LlmClient>,
    rule_engine: Arc<RuleEngine>,
}

/// Client-supplied context that travels with every request.
#[derive(Debug, Default)]
struct ClientContext {
    session_id: String,
    user_id: Option<String>,
    platform: String,
    app_version: Option<String>,
    consent: bool,
    voice_transcript: Option<String>,
    client_meta: Option<serde_json::Value>,
}

fn invalid_input(message: String) -> (StatusCode, Json<ClassificationError>) {
    (
        StatusCode::BAD_REQUEST,
        Json(ClassificationError::new(message, "INVALID_REQUEST".into())),
    )
}

async fn handle_classify(
    State(state): State<ClassificationState>,
    headers: HeaderMap,
    Query(params): Query<ClassificationRequest>,
    mut multipart: Multipart,
) -> Result<Json<ClassificationResponse>, (StatusCode, Json<ClassificationError>)> {
    let start_time = Instant::now();
    let mut context = ClientContext::from_headers(&headers);

    // Process multipart form data
    let mut image_data: Option<Vec<u8>> = None;
    let mut filename: String = String::new();
    let mut text_description: Option<String> = None;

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

        match name.as_str() {
            "image" => {
                filename = field.file_name().unwrap_or("unknown.jpg").to_string();

                super::image_input::validate_content_type(field.content_type())
                    .map_err(invalid_input)?;
                let data = field.bytes().await.map_err(|e| {
                    (
                        StatusCode::BAD_REQUEST,
                        Json(ClassificationError::new(
                            format!("Failed to read image: {}", e),
                            "IMAGE_READ_ERROR".to_string(),
                        )),
                    )
                })?;

                image_data = Some(data.to_vec());
            }
            "text" | "question" => {
                let text = field.text().await.map_err(|e| {
                    (
                        StatusCode::BAD_REQUEST,
                        Json(ClassificationError::new(
                            format!("Failed to read text: {}", e),
                            "TEXT_READ_ERROR".to_string(),
                        )),
                    )
                })?;

                super::image_input::validate_text(&text).map_err(invalid_input)?;
                if !text.trim().is_empty() {
                    text_description = Some(text);
                }
            }
            // Optional client context fields. Headers take precedence, so only
            // fill in values that were not provided as headers.
            "session_id" => {
                let value = field.text().await.unwrap_or_default();
                if !headers.contains_key("x-session-id") {
                    context.session_id = value;
                }
            }
            "user_id" => {
                let v = field.text().await.unwrap_or_default();
                if !v.is_empty() {
                    context.user_id = Some(v);
                }
            }
            "platform" => {
                let v = field.text().await.unwrap_or_default();
                if !v.is_empty() {
                    context.platform = v;
                }
            }
            "app_version" => {
                let v = field.text().await.unwrap_or_default();
                if !v.is_empty() {
                    context.app_version = Some(v);
                }
            }
            "consent" | "training_consent" => {
                let v = field.text().await.unwrap_or_default();
                if !headers.contains_key("x-training-consent") {
                    context.consent = parse_bool(&v).unwrap_or(context.consent);
                }
            }
            "voice_transcript" => {
                let v = field.text().await.unwrap_or_default();
                if !v.is_empty() {
                    context.voice_transcript = Some(v);
                }
            }
            "client_meta" => {
                if let Ok(v) = field.text().await {
                    context.client_meta = serde_json::from_str(&v).ok();
                }
            }
            _ => {}
        }
    }

    // A blank form field must not disable session scoping; without an owner
    // the upload would be invisible in the consumer history.
    if context.session_id.trim().is_empty() {
        context.session_id = Uuid::new_v4().to_string();
    }

    // Validate we have image data
    let image_data = image_data.ok_or_else(|| {
        (
            StatusCode::BAD_REQUEST,
            Json(ClassificationError::missing_image()),
        )
    })?;

    super::image_input::validate_image(&filename, &image_data).map_err(invalid_input)?;

    // Save the image
    let metadata = state
        .storage
        .save_image(
            &filename,
            &image_data,
            text_description.clone(),
            Some(&context.session_id),
        )
        .await
        .map_err(|e| {
            tracing::error!("Failed to save image: {}", e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ClassificationError::internal_error(format!(
                    "Failed to save image: {}",
                    e
                ))),
            )
        })?;

    let year_month = metadata
        .stored_path
        .split('/')
        .next()
        .unwrap_or("unknown")
        .to_string();

    // Get language preference
    let lang = params.lang.as_deref().unwrap_or("en").to_string();

    // Build the prompt from the live rule set, so an admin edit applies to
    // the next request without restarting the server. The user's question (a
    // follow-up about the same photo, or a note typed before the first scan)
    // is part of the prompt — otherwise the model answers the generic question
    // and the follow-up looks broken.
    let prompt_builder = PromptBuilder::new()
        .with_rules(&state.rule_engine.prompt_text())
        .with_language(&lang)
        .with_question(text_description.as_deref());

    let prompt = prompt_builder.build();

    // Call LLM to classify
    let llm_call = state
        .llm_client
        .classify_waste_traced(&image_data, &prompt)
        .await;
    let llm_trace = LlmTrace {
        provider: llm_call.provider,
        model: llm_call.model,
        endpoint: llm_call.endpoint,
        prompt_strategy: "single_step".to_string(),
        prompt: state.dataset.store_prompt().then(|| prompt.clone()),
        raw_response: None,
        latency_ms: start_time.elapsed().as_millis() as u64,
    };

    let record_id = Uuid::new_v4().to_string();
    let created_at = Utc::now();

    let (results, raw_text, record_result) = match llm_call.result {
        Ok(output) => {
            let results: Vec<ClassificationResult> = output
                .results
                .into_iter()
                .map(ClassificationResult::from_llm_result)
                .collect();
            let record_result = RecordResult::from_items(results.clone());
            (results, Some(output.raw_text), record_result)
        }
        Err(e) => {
            tracing::error!("LLM classification failed: {}", e);
            let record_result = RecordResult::failure(e.to_string());

            // Keep the failed attempt too: image + prompt + error is valuable
            // for diagnosing model failures.
            persist_record(
                &state,
                &metadata,
                &year_month,
                &record_id,
                &context,
                &lang,
                llm_trace,
                None,
                record_result,
                created_at,
            )
            .await;

            return Err((
                StatusCode::SERVICE_UNAVAILABLE,
                Json(ClassificationError::llm_error(format!(
                    "Classification failed: {}",
                    e
                ))),
            ));
        }
    };

    let processing_time_ms = start_time.elapsed().as_millis() as u64;

    persist_record(
        &state,
        &metadata,
        &year_month,
        &record_id,
        &context,
        &lang,
        llm_trace,
        raw_text,
        record_result,
        created_at,
    )
    .await;

    let file_url =
        crate::handlers::history::scoped_image_url(&metadata.file_id, &context.session_id);
    let mut response = ClassificationResponse::success(
        metadata.file_id.clone(),
        file_url,
        results,
        processing_time_ms,
    );
    response.record_id = Some(record_id);
    response.session_id = Some(context.session_id.clone());

    tracing::info!(
        record_id = %response.record_id.as_deref().unwrap_or("-"),
        "Classified image {}: {} items in {}ms",
        metadata.file_id,
        response.results.len(),
        processing_time_ms
    );

    Ok(Json(response))
}

/// Persist the full record: dataset JSONL + a sidecar next to the image.
#[allow(clippy::too_many_arguments)]
async fn persist_record(
    state: &ClassificationState,
    metadata: &crate::models::UploadMetadata,
    year_month: &str,
    record_id: &str,
    context: &ClientContext,
    lang: &str,
    mut llm: LlmTrace,
    raw_text: Option<String>,
    record_result: RecordResult,
    created_at: chrono::DateTime<Utc>,
) {
    let _guard = state.storage.mutation_lock.lock().await;
    // A user may delete an in-flight scan while inference is still running.
    // Never resurrect its sidecar or add a training record after deletion.
    if state.storage.find_image_path(&metadata.file_id).is_none() {
        return;
    }
    llm.raw_response = if state.dataset.store_raw_response() {
        raw_text
    } else {
        None
    };

    let record = ClassificationRecord {
        schema_version: DATASET_SCHEMA_VERSION.to_string(),
        record_id: record_id.to_string(),
        file_id: metadata.file_id.clone(),
        session_id: context.session_id.clone(),
        user_id: context.user_id.clone(),
        platform: context.platform.clone(),
        app_version: context.app_version.clone(),
        language: lang.to_string(),
        created_at,
        image: ImageRef {
            file_id: metadata.file_id.clone(),
            stored_path: metadata.stored_path.clone(),
            mime_type: metadata.mime_type.clone(),
            file_size: metadata.file_size,
            original_filename: metadata.original_filename.clone(),
        },
        user_input: UserInput {
            text_query: metadata.text_description.clone(),
            voice_transcript: context.voice_transcript.clone(),
        },
        llm,
        result: record_result,
        training_consent: context.consent,
        client_meta: context.client_meta.clone(),
    };

    if let Err(e) = state.dataset.append_record(&record).await {
        tracing::error!("Failed to append dataset record {}: {}", record_id, e);
    }

    // Sidecar used by history; includes the upload metadata and full results.
    let sidecar = serde_json::json!({
        "kind": "classification",
        "schema_version": DATASET_SCHEMA_VERSION,
        "record": record,
    });
    if let Err(e) = state
        .storage
        .save_classification_record(&metadata.file_id, year_month, &sidecar)
        .await
    {
        tracing::error!(
            "Failed to save result sidecar for {}: {}",
            metadata.file_id,
            e
        );
    }
}

impl ClientContext {
    fn from_headers(headers: &HeaderMap) -> Self {
        let get = |name: &str| {
            headers
                .get(name)
                .and_then(|v| v.to_str().ok())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        };

        let session_id = get("x-session-id").unwrap_or_else(|| Uuid::new_v4().to_string());
        let consent = get("x-training-consent")
            .and_then(|v| parse_bool(&v))
            .unwrap_or_else(default_consent);

        let mut meta = serde_json::Map::new();
        for (header, key) in [
            ("user-agent", "user_agent"),
            ("x-client-id", "client_id"),
            ("x-device-model", "device_model"),
            ("x-os-version", "os_version"),
        ] {
            if let Some(value) = get(header) {
                meta.insert(key.to_string(), serde_json::Value::String(value));
            }
        }

        Self {
            session_id,
            user_id: get("x-user-id"),
            platform: get("x-platform").unwrap_or_else(|| "api".to_string()),
            app_version: get("x-app-version"),
            consent,
            voice_transcript: None,
            client_meta: if meta.is_empty() {
                None
            } else {
                Some(serde_json::Value::Object(meta))
            },
        }
    }
}

/// Training consent is opt-in. A client that does not send an explicit
/// `X-Training-Consent` header is treated as having declined, so an omitted
/// header can never cause a photo to be added to the training dataset.
fn default_consent() -> bool {
    std::env::var("ECORIGHT_DEFAULT_CONSENT")
        .ok()
        .and_then(|v| parse_bool(&v))
        .unwrap_or(false)
}

fn parse_bool(value: &str) -> Option<bool> {
    match value.trim().to_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

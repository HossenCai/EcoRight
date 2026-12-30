use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{Json, Response},
    routing::{get, post},
    Router,
};
use chrono::Utc;
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;
use uuid::Uuid;

use super::auth::AdminAuth;
use crate::models::dataset::{
    AdminOverview, ConversationPage, ConversationRequest, ConversationTurn, DatasetQuery,
    DatasetStats, Feedback, FeedbackRequest, RecordPage, SystemInfo, DATASET_SCHEMA_VERSION,
};
use crate::rules::RuleEngine;
use crate::services::analytics::AnalyticsService;
use crate::services::DatasetService;

pub(crate) type ApiError = (StatusCode, Json<serde_json::Value>);

#[derive(Clone)]
pub struct DatasetState {
    dataset: Arc<DatasetService>,
    analytics: Arc<AnalyticsService>,
    rule_engine: Arc<RuleEngine>,
    started_at: Instant,
    auth: AdminAuth,
    /// Present only when `LLM_POOL_ENABLED=1`; surfaced on the system page.
    llm_pool: Option<Arc<crate::llm::pool::PooledLlmClient>>,
}

impl DatasetState {
    pub fn new(
        dataset: Arc<DatasetService>,
        rule_engine: Arc<RuleEngine>,
        llm_pool: Option<Arc<crate::llm::pool::PooledLlmClient>>,
        auth: AdminAuth,
    ) -> Self {
        Self {
            analytics: Arc::new(AnalyticsService::new(dataset.data_root())),
            dataset,
            rule_engine,
            started_at: Instant::now(),
            auth,
            llm_pool,
        }
    }

    pub(crate) fn analytics(&self) -> &Arc<AnalyticsService> {
        &self.analytics
    }

    pub(crate) fn dataset(&self) -> &Arc<DatasetService> {
        &self.dataset
    }

    /// Apply the shared startup-validated admin policy.
    pub(crate) fn ensure_admin(
        &self,
        headers: &HeaderMap,
        query: &HashMap<String, String>,
    ) -> Result<(), ApiError> {
        self.auth.check(headers, query)
    }

    fn admin_auth_enabled(&self) -> bool {
        self.auth.enabled()
    }

    fn system_info(&self) -> SystemInfo {
        SystemInfo {
            name: "EcoRight API".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            uptime_seconds: self.started_at.elapsed().as_secs(),
            llm_provider: self.dataset.llm_provider().to_string(),
            llm_model: self.dataset.llm_model().to_string(),
            rules_count: self.rule_engine.get_all_rules().len(),
            data_dir: self.dataset.data_root().display().to_string(),
            admin_auth_enabled: self.admin_auth_enabled(),
            dataset_schema_version: DATASET_SCHEMA_VERSION.to_string(),
            llm_pool: self.llm_pool.as_ref().map(|pool| pool.stats()),
        }
    }
}

pub fn routes(state: DatasetState) -> Router {
    Router::new()
        // Client-facing data collection endpoints
        .route("/api/feedback", post(submit_feedback))
        .route("/api/conversation", post(append_conversation))
        .route("/api/events", post(super::analytics::submit_event))
        // Admin API
        .route("/api/admin/overview", get(overview))
        .route("/api/admin/traffic", get(super::analytics::traffic))
        .route("/api/admin/system", get(system))
        .route("/api/admin/dataset/stats", get(stats))
        .route("/api/admin/dataset/records", get(list_records))
        .route(
            "/api/admin/dataset/records/:record_id",
            get(get_record).delete(delete_record),
        )
        .route("/api/admin/dataset/export", get(export_records))
        .route("/api/admin/conversations", get(list_conversations))
        .route("/api/admin/llm/pool", get(llm_pool).put(update_llm_pool))
        .with_state(state)
}

async fn submit_feedback(
    State(state): State<DatasetState>,
    Json(req): Json<FeedbackRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    if req.record_id.trim().is_empty() {
        return Err(bad_request("record_id is required"));
    }

    let feedback = Feedback {
        schema_version: DATASET_SCHEMA_VERSION.to_string(),
        feedback_id: Uuid::new_v4().to_string(),
        record_id: req.record_id,
        file_id: req.file_id,
        session_id: req.session_id,
        user_id: req.user_id,
        rating: req.rating,
        corrected_item: req.corrected_item,
        corrected_category: req.corrected_category,
        corrected_bin: req.corrected_bin,
        comment: req.comment,
        created_at: Utc::now(),
        meta: req.meta,
    };

    let stored = state
        .dataset
        .append_feedback(&feedback)
        .await
        .map_err(|e| internal_error(format!("Failed to store feedback: {}", e)))?;

    Ok(Json(json!({
        "success": true,
        "feedback_id": feedback.feedback_id,
        "stored": stored,
    })))
}

async fn append_conversation(
    State(state): State<DatasetState>,
    Json(req): Json<ConversationRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    if req.content.trim().is_empty() {
        return Err(bad_request("content is required"));
    }

    let turn = ConversationTurn {
        schema_version: DATASET_SCHEMA_VERSION.to_string(),
        turn_id: Uuid::new_v4().to_string(),
        session_id: req
            .session_id
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| Uuid::new_v4().to_string()),
        record_id: req.record_id,
        role: req.role.unwrap_or_else(|| "user".to_string()),
        content: req.content,
        language: req.language.unwrap_or_else(|| "en".to_string()),
        platform: req.platform.unwrap_or_else(|| "api".to_string()),
        created_at: Utc::now(),
        meta: req.meta,
    };

    let stored = state
        .dataset
        .append_conversation(&turn)
        .await
        .map_err(|e| internal_error(format!("Failed to store conversation: {}", e)))?;

    Ok(Json(json!({
        "success": true,
        "turn_id": turn.turn_id,
        "stored": stored,
        "session_id": turn.session_id,
    })))
}

async fn overview(
    State(state): State<DatasetState>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Json<AdminOverview>, ApiError> {
    ensure_admin(&state, &headers, &query)?;

    let stats = state
        .dataset
        .stats()
        .await
        .map_err(|e| internal_error(format!("Failed to compute stats: {}", e)))?;
    let recent_records = state
        .dataset
        .list_records(&DatasetQuery {
            limit: Some(10),
            ..DatasetQuery::default()
        })
        .await
        .map_err(|e| internal_error(format!("Failed to list records: {}", e)))?
        .1;

    Ok(Json(AdminOverview {
        stats,
        system: state.system_info(),
        recent_records,
    }))
}

async fn system(
    State(state): State<DatasetState>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Json<SystemInfo>, ApiError> {
    ensure_admin(&state, &headers, &query)?;
    Ok(Json(state.system_info()))
}

/// Body of `PUT /api/admin/llm/pool`.
#[derive(Deserialize)]
pub struct LlmPoolUpdate {
    /// Endpoint names to keep in rotation. Empty or missing restores the
    /// default: every endpoint, chosen by the pool's strategy.
    #[serde(default)]
    pub enabled: Vec<String>,
}

fn require_pool(state: &DatasetState) -> Result<&Arc<crate::llm::pool::PooledLlmClient>, ApiError> {
    state.llm_pool.as_ref().ok_or_else(|| {
        bad_request("the LLM pool is off; set LLM_POOL_ENABLED=1 and restart the API")
    })
}

async fn llm_pool(
    State(state): State<DatasetState>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Json<serde_json::Value>, ApiError> {
    ensure_admin(&state, &headers, &query)?;
    let pool = require_pool(&state)?;
    Ok(Json(json!({ "pool": pool.stats() })))
}

async fn update_llm_pool(
    State(state): State<DatasetState>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
    Json(req): Json<LlmPoolUpdate>,
) -> Result<Json<serde_json::Value>, ApiError> {
    ensure_admin(&state, &headers, &query)?;
    let pool = require_pool(&state)?;
    pool.set_selection(&req.enabled)
        .map_err(|message| bad_request(&message))?;
    let enabled = pool.enabled_names();
    tracing::info!(?enabled, "LLM endpoint selection updated");
    Ok(Json(json!({ "pool": pool.stats() })))
}

async fn stats(
    State(state): State<DatasetState>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Json<DatasetStats>, ApiError> {
    ensure_admin(&state, &headers, &query)?;
    state
        .dataset
        .stats()
        .await
        .map(Json)
        .map_err(|e| internal_error(format!("Failed to compute stats: {}", e)))
}

async fn list_records(
    State(state): State<DatasetState>,
    headers: HeaderMap,
    Query(mut query): Query<DatasetQuery>,
) -> Result<Json<RecordPage>, ApiError> {
    ensure_admin(&state, &headers, &HashMap::new())?;

    query.limit = Some(query.limit.unwrap_or(50).clamp(1, 500));
    let (total, records) = state
        .dataset
        .list_records(&query)
        .await
        .map_err(|e| internal_error(format!("Failed to list records: {}", e)))?;

    Ok(Json(RecordPage {
        success: true,
        total,
        limit: query.limit.unwrap_or(50),
        offset: query.offset.unwrap_or(0),
        records,
    }))
}

async fn get_record(
    State(state): State<DatasetState>,
    headers: HeaderMap,
    Path(record_id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    ensure_admin(&state, &headers, &HashMap::new())?;
    let record = state
        .dataset
        .get_record(&record_id)
        .await
        .map_err(|e| internal_error(format!("Failed to read record: {}", e)))?;

    match record {
        Some(record) => Ok(Json(json!({ "success": true, "record": record }))),
        None => Err((
            StatusCode::NOT_FOUND,
            Json(json!({ "success": false, "error": "Record not found" })),
        )),
    }
}

async fn delete_record(
    State(state): State<DatasetState>,
    headers: HeaderMap,
    Path(record_id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    ensure_admin(&state, &headers, &HashMap::new())?;
    let deleted = state
        .dataset
        .delete_record(&record_id)
        .await
        .map_err(|e| internal_error(format!("Failed to delete record: {}", e)))?;

    Ok(Json(json!({ "success": deleted })))
}

#[derive(Debug, Deserialize)]
struct ExportQuery {
    from: Option<String>,
    to: Option<String>,
    format: Option<String>,
    /// `?consent_only=true` restricts the export to records whose uploader
    /// granted training consent. This is what the documented training-data
    /// export promises, so it must actually be honoured.
    consent_only: Option<bool>,
}

async fn export_records(
    State(state): State<DatasetState>,
    headers: HeaderMap,
    Query(query): Query<ExportQuery>,
) -> Result<Response, ApiError> {
    ensure_admin(&state, &headers, &HashMap::new())?;

    let records = state
        .dataset
        .export_records(
            query.from.as_deref(),
            query.to.as_deref(),
            query.consent_only.unwrap_or(false),
        )
        .await
        .map_err(|e| internal_error(format!("Failed to export records: {}", e)))?;

    let format = query.format.as_deref().unwrap_or("jsonl");
    let (content_type, body, extension) = if format == "json" {
        (
            "application/json",
            serde_json::to_string_pretty(&records).unwrap_or_else(|_| "[]".to_string()),
            "json",
        )
    } else {
        let mut body = String::new();
        for record in &records {
            if let Ok(line) = serde_json::to_string(record) {
                body.push_str(&line);
                body.push('\n');
            }
        }
        ("application/x-ndjson", body, "jsonl")
    };

    let filename = format!(
        "ecoright-dataset-{}.{}",
        Utc::now().format("%Y%m%d-%H%M%S"),
        extension
    );

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, content_type)
        .header(
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{}\"", filename),
        )
        .header("x-record-count", records.len().to_string())
        .body(Body::from(body))
        .map_err(|e| internal_error(format!("Failed to build export: {}", e)))
}

async fn list_conversations(
    State(state): State<DatasetState>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Json<ConversationPage>, ApiError> {
    ensure_admin(&state, &headers, &query)?;
    let limit = query
        .get("limit")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(100)
        .clamp(1, 1000);

    let turns = state
        .dataset
        .list_conversations(limit)
        .await
        .map_err(|e| internal_error(format!("Failed to list conversations: {}", e)))?;

    Ok(Json(ConversationPage {
        success: true,
        total: turns.len(),
        turns,
    }))
}

fn ensure_admin(
    state: &DatasetState,
    headers: &HeaderMap,
    query: &HashMap<String, String>,
) -> Result<(), ApiError> {
    state.ensure_admin(headers, query)
}

fn bad_request(message: &str) -> ApiError {
    (
        StatusCode::BAD_REQUEST,
        Json(json!({ "success": false, "error": message })),
    )
}

fn internal_error(message: String) -> ApiError {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({ "success": false, "error": message })),
    )
}

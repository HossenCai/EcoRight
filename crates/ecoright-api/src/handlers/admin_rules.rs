use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap},
    response::Json,
    routing::{get, post, put},
    Router,
};
use chrono::Utc;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Arc;

use crate::handlers::auth::{AdminAuth, ApiError};
use crate::rules::{ImportMode, Rule, RuleEngine, RulesDocument};

#[derive(Clone)]
struct AdminRulesState {
    engine: Arc<RuleEngine>,
    auth: AdminAuth,
}

#[derive(Debug, Deserialize)]
struct GuidanceInput {
    #[serde(default)]
    guidance: String,
}

pub fn routes(engine: Arc<RuleEngine>, auth: AdminAuth) -> Router {
    Router::new()
        .route(
            "/api/admin/rules",
            get(get_rules).post(create_rule).put(replace_rules),
        )
        .route("/api/admin/rules/export", get(export_rules))
        .route("/api/admin/rules/import", post(import_rules))
        .route("/api/admin/rules/reload", post(reload_rules))
        .route("/api/admin/rules/guidance", put(update_guidance))
        .route("/api/admin/rules/:id", put(update_rule).delete(delete_rule))
        .with_state(AdminRulesState { engine, auth })
}

async fn get_rules(
    State(state): State<AdminRulesState>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Json<Value>, ApiError> {
    state.auth.check(&headers, &query)?;
    let document = state.engine.document();
    Ok(Json(json!({
        "success": true,
        "rules_count": document.rules.len(),
        "rules": document.rules,
        "guidance": document.guidance,
        "updated_at": document.updated_at,
        "store_path": state.engine.store_path().display().to_string(),
        "admin_auth_enabled": state.auth.enabled(),
    })))
}

async fn create_rule(
    State(state): State<AdminRulesState>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
    Json(rule): Json<Rule>,
) -> Result<Json<Value>, ApiError> {
    state.auth.check(&headers, &query)?;
    let created = state.engine.create_rule(rule).map_err(bad_request)?;
    Ok(Json(json!({
        "success": true,
        "rule": created,
        "rules_count": state.engine.get_all_rules().len(),
    })))
}

async fn update_rule(
    State(state): State<AdminRulesState>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
    Path(id): Path<String>,
    Json(rule): Json<Rule>,
) -> Result<Json<Value>, ApiError> {
    state.auth.check(&headers, &query)?;
    let updated = state.engine.update_rule(&id, rule).map_err(bad_request)?;
    Ok(Json(json!({
        "success": true,
        "rule": updated,
        "rules_count": state.engine.get_all_rules().len(),
    })))
}

async fn delete_rule(
    State(state): State<AdminRulesState>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    state.auth.check(&headers, &query)?;
    state.engine.delete_rule(&id).map_err(bad_request)?;
    Ok(Json(json!({
        "success": true,
        "rules_count": state.engine.get_all_rules().len(),
    })))
}

/// Full replacement: the admin bulk editor and "replace" imports both use it.
async fn replace_rules(
    State(state): State<AdminRulesState>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
    Json(document): Json<RulesDocument>,
) -> Result<Json<Value>, ApiError> {
    state.auth.check(&headers, &query)?;
    let count = state.engine.replace_all(document).map_err(bad_request)?;
    Ok(Json(json!({
        "success": true,
        "rules_count": count,
    })))
}

async fn import_rules(
    State(state): State<AdminRulesState>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
    Json(document): Json<RulesDocument>,
) -> Result<Json<Value>, ApiError> {
    state.auth.check(&headers, &query)?;
    let mode = ImportMode::parse(query.get("mode").map(String::as_str).unwrap_or(""))
        .map_err(bad_request)?;
    let count = state.engine.import(document, mode).map_err(bad_request)?;
    Ok(Json(json!({
        "success": true,
        "mode": match mode { ImportMode::Replace => "replace", ImportMode::Merge => "merge" },
        "rules_count": count,
    })))
}

async fn update_guidance(
    State(state): State<AdminRulesState>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
    Json(input): Json<GuidanceInput>,
) -> Result<Json<Value>, ApiError> {
    state.auth.check(&headers, &query)?;
    state
        .engine
        .set_guidance(input.guidance.clone())
        .map_err(bad_request)?;
    Ok(Json(json!({
        "success": true,
        "guidance": input.guidance,
    })))
}

async fn reload_rules(
    State(state): State<AdminRulesState>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Json<Value>, ApiError> {
    state.auth.check(&headers, &query)?;
    state.engine.load_rules().map_err(internal_error)?;
    Ok(Json(json!({
        "success": true,
        "rules_count": state.engine.get_all_rules().len(),
    })))
}

async fn export_rules(
    State(state): State<AdminRulesState>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Result<(HeaderMap, String), ApiError> {
    state.auth.check(&headers, &query)?;
    let document = state.engine.document();
    let body = serde_json::to_string_pretty(&document).map_err(internal_error)?;

    let mut response_headers = HeaderMap::new();
    response_headers.insert(
        header::CONTENT_TYPE,
        "application/json; charset=utf-8".parse().unwrap(),
    );
    response_headers.insert(
        header::CONTENT_DISPOSITION,
        format!(
            "attachment; filename=\"ecoright-rules-{}.json\"",
            Utc::now().format("%Y-%m-%d")
        )
        .parse()
        .unwrap(),
    );
    Ok((response_headers, body))
}

fn bad_request(error: anyhow::Error) -> ApiError {
    (
        axum::http::StatusCode::BAD_REQUEST,
        Json(json!({ "success": false, "error": error.to_string() })),
    )
}

fn internal_error(error: impl std::fmt::Display) -> ApiError {
    (
        axum::http::StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({ "success": false, "error": error.to_string() })),
    )
}

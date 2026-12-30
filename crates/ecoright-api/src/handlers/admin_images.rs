use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::Json,
    routing::get,
    Router,
};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Arc;

use crate::handlers::auth::{AdminAuth, ApiError};
use crate::services::StorageService;

#[derive(Clone)]
struct AdminImagesState {
    storage: Arc<StorageService>,
    auth: AdminAuth,
}

/// Admin-only image access. The consumer entry point never serves `uploads/`;
/// operators fetch images with the X-Admin-Token header. Browser clients use
/// Blob URLs for <img> tags so no credential travels in the request URL.
pub fn routes(storage: Arc<StorageService>, auth: AdminAuth) -> Router {
    Router::new()
        .route("/api/admin/images/:file_id", get(get_image))
        .with_state(AdminImagesState { storage, auth })
}

async fn get_image(
    State(state): State<AdminImagesState>,
    headers: HeaderMap,
    Path(file_id): Path<String>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<(HeaderMap, Vec<u8>), ApiError> {
    state.auth.check(&headers, &query)?;

    if !crate::handlers::history::is_safe_file_id(&file_id) {
        return Err(not_found());
    }

    let path = state
        .storage
        .find_image_path(&file_id)
        .ok_or_else(not_found)?;
    let bytes = tokio::fs::read(&path).await.map_err(|_| not_found())?;

    let mut response_headers = HeaderMap::new();
    response_headers.insert(header::CONTENT_TYPE, content_type(&path));
    response_headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=300"),
    );
    Ok((response_headers, bytes))
}

fn content_type(image_path: &std::path::Path) -> HeaderValue {
    let declared = std::fs::read_to_string(image_path.with_extension("json"))
        .ok()
        .and_then(|content| serde_json::from_str::<Value>(&content).ok())
        .and_then(|sidecar| {
            sidecar
                .get("record")
                .and_then(|record| record.get("image"))
                .and_then(|image| image.get("mime_type"))
                .or_else(|| sidecar.get("mime_type"))
                .and_then(|value| value.as_str())
                .map(str::to_string)
        });

    match declared.as_deref() {
        Some("image/png") => HeaderValue::from_static("image/png"),
        Some("image/jpeg") | Some("image/jpg") => HeaderValue::from_static("image/jpeg"),
        _ => match image_path
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("")
            .to_lowercase()
            .as_str()
        {
            "png" => HeaderValue::from_static("image/png"),
            _ => HeaderValue::from_static("image/jpeg"),
        },
    }
}

fn not_found() -> ApiError {
    (
        StatusCode::NOT_FOUND,
        Json(json!({ "success": false, "error": "not found" })),
    )
}

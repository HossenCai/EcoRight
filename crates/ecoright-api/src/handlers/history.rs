use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::Json,
    routing::get,
    Router,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::{Path as FsPath, PathBuf};
use std::sync::Arc;

use crate::models::ClassificationResult;
use crate::services::{DatasetService, StorageService};

/// Every history route is scoped to the caller's session. The web and mobile
/// clients send `X-Session-Id`; image requests made by an `<img>` tag cannot
/// set headers, so the image endpoint also accepts `?session_id=`.
const SESSION_HEADER: &str = "x-session-id";

#[derive(Clone)]
pub struct HistoryState {
    storage: Arc<StorageService>,
    dataset: Arc<DatasetService>,
}

pub fn routes(storage: Arc<StorageService>, dataset: Arc<DatasetService>) -> Router {
    Router::new()
        .route("/api/history", get(list_history).delete(clear_history))
        .route(
            "/api/history/:file_id",
            get(get_history_item).delete(delete_history_item),
        )
        .route("/api/history/:file_id/image", get(get_history_image))
        .with_state(HistoryState { storage, dataset })
}

#[derive(Debug, Deserialize)]
pub struct HistoryQuery {
    pub limit: Option<usize>,
    pub offset: Option<usize>,
    pub category: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct HistoryImageQuery {
    pub session_id: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct HistoryResponse {
    pub success: bool,
    pub total: usize,
    pub items: Vec<HistoryItem>,
}

#[derive(Debug, Serialize)]
pub struct HistoryItem {
    pub file_id: String,
    pub file_url: String,
    pub uploaded_at: DateTime<Utc>,
    pub original_filename: String,
    pub file_size: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub record_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_query: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    pub results: Vec<ClassificationResult>,
}

#[derive(Debug, Serialize)]
pub struct HistoryDetailResponse {
    pub success: bool,
    pub item: Option<HistoryDetail>,
}

#[derive(Debug, Serialize)]
pub struct HistoryDetail {
    pub file_id: String,
    pub file_url: String,
    pub uploaded_at: DateTime<Utc>,
    pub original_filename: String,
    pub file_size: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub record_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_query: Option<String>,
    pub results: Vec<ClassificationResult>,
    pub metadata: Option<serde_json::Value>,
}

/// Build the URL a consumer client should use to display an uploaded image.
///
/// The URL carries the session ID as a capability so it works from an `<img>`
/// tag (which cannot send `X-Session-Id`). Session IDs are random UUIDs and
/// are only returned to the session that owns the image.
pub(crate) fn scoped_image_url(file_id: &str, session_id: &str) -> String {
    format!(
        "/api/history/{}/image?session_id={}",
        file_id,
        percent_encode(session_id)
    )
}

/// Extract the caller's session ID from the header, falling back to a query
/// parameter for image requests.
fn request_session(headers: &HeaderMap, query_session: Option<&str>) -> Option<String> {
    headers
        .get(SESSION_HEADER)
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .or_else(|| {
            query_session
                .map(str::trim)
                .filter(|value| !value.is_empty())
        })
        .map(str::to_string)
}

/// Read the owning session from an image's sidecar. Classification records
/// nest it under `record`; plain uploads store it at the top level.
fn sidecar_owner(image_path: &FsPath) -> Option<String> {
    let sidecar = load_sidecar(image_path)?;
    sidecar
        .get("record")
        .and_then(|record| record.get("session_id"))
        .or_else(|| sidecar.get("session_id"))
        .and_then(|value| value.as_str())
        .map(str::to_string)
}

/// Reject ids that could escape the uploads directory when joined into a path.
pub(crate) fn is_safe_file_id(file_id: &str) -> bool {
    !file_id.is_empty()
        && !file_id.contains('/')
        && !file_id.contains('\\')
        && !file_id.contains("..")
}

/// Locate an image and return it only when the sidecar names this session as
/// its owner. Items without a session (legacy `/api/upload` scans) belong to
/// no consumer and stay visible only in the admin console.
fn owned_image(storage: &StorageService, file_id: &str, session_id: &str) -> Option<PathBuf> {
    if !is_safe_file_id(file_id) {
        return None;
    }
    let image_path = storage.find_image_path(file_id)?;
    if sidecar_owner(&image_path).as_deref() == Some(session_id) {
        Some(image_path)
    } else {
        None
    }
}

fn not_found() -> (StatusCode, Json<serde_json::Value>) {
    (
        StatusCode::NOT_FOUND,
        Json(json!({ "success": false, "error": "not found" })),
    )
}

pub async fn list_history(
    State(state): State<HistoryState>,
    headers: HeaderMap,
    Query(params): Query<HistoryQuery>,
) -> Json<HistoryResponse> {
    // A request without a session cannot own anything. Return an empty list
    // rather than an error so older clients degrade gracefully.
    let Some(session_id) = request_session(&headers, None) else {
        return Json(HistoryResponse {
            success: true,
            total: 0,
            items: Vec::new(),
        });
    };

    let uploads_dir = state.storage.get_uploads_base_path();
    let mut items = Vec::new();

    for image_path in scan_images(uploads_dir) {
        // Cheap ownership check before parsing the full sidecar.
        if sidecar_owner(&image_path).as_deref() != Some(session_id.as_str()) {
            continue;
        }
        let Some(item) = build_item(uploads_dir, &image_path) else {
            continue;
        };
        if let Some(category) = &params.category {
            if !category.is_empty() && !item.results.iter().any(|r| &r.category == category) {
                continue;
            }
        }
        items.push(item);
    }

    items.sort_by(|a, b| b.uploaded_at.cmp(&a.uploaded_at));

    let total = items.len();
    let offset = params.offset.unwrap_or(0);
    let limit = params.limit.unwrap_or(50).clamp(1, 200);

    let items: Vec<_> = items.into_iter().skip(offset).take(limit).collect();

    Json(HistoryResponse {
        success: true,
        total,
        items,
    })
}

pub async fn get_history_item(
    State(state): State<HistoryState>,
    headers: HeaderMap,
    Path(file_id): Path<String>,
) -> Json<HistoryDetailResponse> {
    let found = request_session(&headers, None)
        .and_then(|session_id| owned_image(&state.storage, &file_id, &session_id))
        .and_then(|path| {
            let uploads_dir = state.storage.get_uploads_base_path();
            let item = build_item(uploads_dir, &path)?;
            let metadata = load_sidecar(&path);
            Some(HistoryDetail {
                file_id: item.file_id,
                file_url: item.file_url,
                uploaded_at: item.uploaded_at,
                original_filename: item.original_filename,
                file_size: item.file_size,
                record_id: item.record_id,
                session_id: item.session_id,
                text_query: item.text_query,
                results: item.results,
                metadata,
            })
        });

    Json(HistoryDetailResponse {
        success: found.is_some(),
        item: found,
    })
}

/// Stream the image for one scan, but only to the session that uploaded it.
pub async fn get_history_image(
    State(state): State<HistoryState>,
    headers: HeaderMap,
    Path(file_id): Path<String>,
    Query(query): Query<HistoryImageQuery>,
) -> Result<(HeaderMap, Vec<u8>), (StatusCode, Json<serde_json::Value>)> {
    let session_id =
        request_session(&headers, query.session_id.as_deref()).ok_or_else(not_found)?;
    let path = owned_image(&state.storage, &file_id, &session_id).ok_or_else(not_found)?;

    let bytes = tokio::fs::read(&path).await.map_err(|_| not_found())?;
    // Images are stored with a .jpg name regardless of their real format, so
    // trust the sidecar's declared MIME type before falling back to the path.
    let declared = load_sidecar(&path).and_then(|sidecar| {
        sidecar
            .get("record")
            .and_then(|record| record.get("image"))
            .and_then(|image| image.get("mime_type"))
            .or_else(|| sidecar.get("mime_type"))
            .and_then(|value| value.as_str())
            .map(str::to_string)
    });
    let content_type = match declared.as_deref() {
        Some("image/png") => HeaderValue::from_static("image/png"),
        Some("image/jpeg") | Some("image/jpg") => HeaderValue::from_static("image/jpeg"),
        _ => match path
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("")
            .to_lowercase()
            .as_str()
        {
            "png" => HeaderValue::from_static("image/png"),
            _ => HeaderValue::from_static("image/jpeg"),
        },
    };

    let mut response_headers = HeaderMap::new();
    response_headers.insert(header::CONTENT_TYPE, content_type);
    // Defence in depth if the app-wide no-store layer is ever removed: the
    // browser may cache the image, shared proxies must not.
    response_headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=86400"),
    );

    Ok((response_headers, bytes))
}

fn scan_images(uploads_dir: &FsPath) -> Vec<PathBuf> {
    let mut images = Vec::new();
    let Ok(months) = std::fs::read_dir(uploads_dir) else {
        return images;
    };

    for month in months.flatten() {
        if !month.path().is_dir() {
            continue;
        }
        if let Ok(files) = std::fs::read_dir(month.path()) {
            for file in files.flatten() {
                let path = file.path();
                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_lowercase();
                if matches!(ext.as_str(), "jpg" | "jpeg" | "png") {
                    images.push(path);
                }
            }
        }
    }

    images
}

fn build_item(uploads_dir: &FsPath, image_path: &FsPath) -> Option<HistoryItem> {
    let metadata = std::fs::metadata(image_path).ok()?;
    let file_id = image_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("unknown")
        .to_string();

    let relative_path = image_path
        .strip_prefix(uploads_dir)
        .unwrap_or(image_path)
        .to_string_lossy()
        .to_string();

    let sidecar = load_sidecar(image_path);
    let record = sidecar.as_ref().and_then(|v| v.get("record"));

    let results: Vec<ClassificationResult> = record
        .and_then(|r| r.get("result"))
        .and_then(|r| r.get("items"))
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .or_else(|| {
            sidecar
                .as_ref()
                .and_then(|v| v.get("results"))
                .and_then(|v| serde_json::from_value(v.clone()).ok())
        })
        .unwrap_or_default();

    let uploaded_at = record
        .and_then(|r| r.get("created_at"))
        .and_then(|v| serde_json::from_value::<DateTime<Utc>>(v.clone()).ok())
        .or_else(|| metadata.modified().ok().map(|m| DateTime::<Utc>::from(m)))
        .unwrap_or_else(Utc::now);

    let original_filename = record
        .and_then(|r| r.get("image"))
        .and_then(|i| i.get("original_filename"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("{}.jpg", file_id));

    let category = results.first().map(|r| r.category.clone());

    let session_id = record
        .and_then(|r| r.get("session_id"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    // Prefer the scoped endpoint; fall back to the API-port path for legacy
    // uploads that predate session ownership (visible to admins only).
    let file_url = session_id
        .as_deref()
        .map(|session| scoped_image_url(&file_id, session))
        .unwrap_or_else(|| format!("/uploads/{}", relative_path));

    Some(HistoryItem {
        file_id,
        file_url,
        uploaded_at,
        original_filename,
        file_size: metadata.len(),
        record_id: record
            .and_then(|r| r.get("record_id"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        session_id,
        text_query: record
            .and_then(|r| r.get("user_input"))
            .and_then(|u| u.get("text_query"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        category,
        results,
    })
}

fn load_sidecar(image_path: &FsPath) -> Option<serde_json::Value> {
    let sidecar = image_path.with_extension("json");
    let content = std::fs::read_to_string(sidecar).ok()?;
    serde_json::from_str(&content).ok()
}

/// Delete one scan: image, sidecar and its dataset records. Only the session
/// that owns the scan may delete it.
pub async fn delete_history_item(
    State(state): State<HistoryState>,
    headers: HeaderMap,
    Path(file_id): Path<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let session_id = request_session(&headers, None).ok_or_else(not_found)?;
    let _guard = state.storage.mutation_lock.lock().await;
    let path = owned_image(&state.storage, &file_id, &session_id).ok_or_else(not_found)?;
    let (image_deleted, records_deleted) = delete_scan(&state, &path, &file_id).await?;

    Ok(Json(json!({
        "success": image_deleted || records_deleted > 0,
        "image_deleted": image_deleted,
        "records_deleted": records_deleted,
    })))
}

fn deletion_error(error: anyhow::Error) -> (StatusCode, Json<serde_json::Value>) {
    tracing::error!("Scan deletion failed: {error:#}");
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({
            "success": false, "error": "Scan deletion could not be completed. Please retry."
        })),
    )
}

async fn delete_scan(
    state: &HistoryState,
    path: &FsPath,
    file_id: &str,
) -> Result<(bool, usize), (StatusCode, Json<serde_json::Value>)> {
    let sidecar = load_sidecar(path).ok_or_else(not_found)?;
    let record_id = sidecar
        .get("record")
        .and_then(|r| r.get("record_id"))
        .and_then(|v| v.as_str());
    // Keep the ownership sidecar until related data has been removed, so a
    // failure can be retried even if the training record is already gone.
    let records_deleted = state
        .dataset
        .delete_records_by_file_id(file_id, record_id)
        .await
        .map_err(deletion_error)?;
    let image_deleted = state
        .storage
        .delete_image(file_id)
        .await
        .map_err(deletion_error)?;
    Ok((image_deleted, records_deleted))
}

/// Delete every scan owned by the caller, reporting partial failures as errors.
pub async fn clear_history(
    State(state): State<HistoryState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let Some(session_id) = request_session(&headers, None) else {
        return Ok(Json(json!({ "success": true, "deleted": 0 })));
    };
    let _guard = state.storage.mutation_lock.lock().await;
    let uploads_dir = state.storage.get_uploads_base_path();
    let mut deleted = 0;
    // Include orphan sidecars left by interrupted image deletion for retries.
    let mut paths = scan_images(uploads_dir);
    for month in std::fs::read_dir(uploads_dir).map_err(|e| deletion_error(e.into()))? {
        let month = month.map_err(|e| deletion_error(e.into()))?;
        if !month.path().is_dir() {
            continue;
        }
        for entry in std::fs::read_dir(month.path()).map_err(|e| deletion_error(e.into()))? {
            let path = entry.map_err(|e| deletion_error(e.into()))?.path();
            if path.extension().and_then(|s| s.to_str()) == Some("json") {
                let image = path.with_extension("jpg");
                if !paths.iter().any(|p| p.with_extension("json") == path) {
                    paths.push(image);
                }
            }
        }
    }
    for path in paths {
        let Some(file_id) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if sidecar_owner(&path).as_deref() != Some(session_id.as_str()) {
            continue;
        }
        if delete_scan(&state, &path, file_id).await?.0 {
            deleted += 1;
        }
    }
    Ok(Json(json!({ "success": true, "deleted": deleted })))
}

/// Percent-encode a query-string value. Session IDs are UUIDs today, but this
/// keeps the URL correct if a client ever sends another identifier.
fn percent_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_ids_are_percent_encoded_in_image_urls() {
        assert_eq!(
            scoped_image_url("file-1", "a b/c"),
            "/api/history/file-1/image?session_id=a%20b%2Fc"
        );
    }

    #[test]
    fn unsafe_file_ids_are_rejected() {
        assert!(is_safe_file_id("550e8400-e29b-41d4-a716-446655440000"));
        for bad in ["", "../x", "a/b", "a\\b", ".."] {
            assert!(!is_safe_file_id(bad), "{bad:?}");
        }
    }

    #[test]
    fn header_session_wins_over_query_and_blank_values_are_ignored() {
        let mut headers = HeaderMap::new();
        headers.insert("x-session-id", HeaderValue::from_static("header"));
        assert_eq!(
            request_session(&headers, Some("query")).as_deref(),
            Some("header")
        );
        assert_eq!(
            request_session(&HeaderMap::new(), Some("query")).as_deref(),
            Some("query")
        );
        assert_eq!(request_session(&HeaderMap::new(), Some("  ")), None);
        assert_eq!(request_session(&HeaderMap::new(), None), None);
    }
}

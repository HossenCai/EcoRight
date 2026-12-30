use axum::{
    extract::{Multipart, State},
    http::{HeaderMap, StatusCode},
    response::Json,
    routing::post,
    Router,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::{models::UploadResponse, services::StorageService};

use super::image_input::{
    validate_content_type, validate_file_size, validate_filename, validate_image, validate_text,
};

pub fn routes(storage: Arc<StorageService>) -> Router {
    Router::new()
        .route("/api/upload", post(handle_upload))
        .with_state(storage)
}

pub async fn handle_upload(
    State(storage): State<Arc<StorageService>>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Result<Json<UploadResponse>, (StatusCode, String)> {
    let session_id = headers
        .get("x-session-id")
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| Uuid::new_v4().to_string());

    let mut image_data: Option<Vec<u8>> = None;
    let mut filename: String = String::new();
    let mut text_description: Option<String> = None;

    // Process multipart form data
    while let Some(field) = multipart.next_field().await.map_err(|e| {
        (
            StatusCode::BAD_REQUEST,
            format!("Failed to process multipart: {}", e),
        )
    })? {
        let name = field.name().unwrap_or("").to_string();

        match name.as_str() {
            "image" => {
                filename = field.file_name().unwrap_or("unknown.jpg").to_string();

                // Validate filename
                if let Err(e) = validate_filename(&filename) {
                    return Err((StatusCode::BAD_REQUEST, e));
                }

                validate_content_type(field.content_type())
                    .map_err(|e| (StatusCode::BAD_REQUEST, e))?;

                let data = field.bytes().await.map_err(|e| {
                    (
                        StatusCode::BAD_REQUEST,
                        format!("Failed to read file data: {}", e),
                    )
                })?;

                // Validate file size
                validate_file_size(data.len()).map_err(|e| (StatusCode::BAD_REQUEST, e))?;

                image_data = Some(data.to_vec());
            }
            "text" => {
                let text = field.text().await.map_err(|e| {
                    (
                        StatusCode::BAD_REQUEST,
                        format!("Failed to read text: {}", e),
                    )
                })?;

                validate_text(&text).map_err(|e| (StatusCode::BAD_REQUEST, e))?;

                if !text.trim().is_empty() {
                    text_description = Some(text);
                }
            }
            _ => {}
        }
    }

    // Validate we have image data
    let image_data = image_data.ok_or_else(|| {
        (
            StatusCode::BAD_REQUEST,
            "No image file provided".to_string(),
        )
    })?;

    validate_image(&filename, &image_data).map_err(|e| (StatusCode::BAD_REQUEST, e))?;

    // Save the image
    let metadata = storage
        .save_image(&filename, &image_data, text_description, Some(&session_id))
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Failed to save image: {}", e),
            )
        })?;

    // Construct response
    let file_url = crate::handlers::history::scoped_image_url(&metadata.file_id, &session_id);
    let response = UploadResponse::success(metadata.file_id, file_url);

    Ok(Json(response))
}

#[cfg(test)]
include!("upload_test.rs");

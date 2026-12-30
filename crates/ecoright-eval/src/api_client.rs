use crate::runner::ClassificationClient;
use anyhow::{Context, Result};
use async_trait::async_trait;
use reqwest::multipart::{Form, Part};
use serde::Deserialize;
use std::path::Path;
use tokio::fs;

/// API response structure
#[derive(Debug, Deserialize)]
struct ClassifyResponse {
    success: bool,
    results: Vec<ClassificationResult>,
    message: String,
}

#[derive(Debug, Deserialize)]
struct ClassificationResult {
    category: String,
    bin: String,
    confidence: f32,
}

/// HTTP client for EcoRight API
pub struct EcoRightApiClient {
    client: reqwest::Client,
    base_url: String,
}

impl EcoRightApiClient {
    pub fn new(base_url: impl Into<String>) -> Self {
        Self {
            client: reqwest::Client::new(),
            base_url: base_url.into(),
        }
    }

    async fn classify_image(&self, image_path: &Path) -> Result<(String, String, f32)> {
        // Read image file
        let image_data = fs::read(image_path)
            .await
            .with_context(|| format!("Failed to read image: {:?}", image_path))?;

        // Build multipart form
        let file_name = image_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("image.jpg");

        let part = Part::bytes(image_data)
            .file_name(file_name.to_string())
            .mime_str("image/jpeg")?;

        let form = Form::new().part("image", part);

        // Send request
        let url = format!("{}/api/classify", self.base_url);
        let response = self
            .client
            .post(&url)
            .multipart(form)
            .send()
            .await
            .with_context(|| "Failed to send classification request")?;

        if !response.status().is_success() {
            let status = response.status();
            let text = response.text().await.unwrap_or_default();
            return Err(anyhow::anyhow!(
                "Classification failed: HTTP {} - {}",
                status,
                text
            ));
        }

        let classify_response: ClassifyResponse = response
            .json()
            .await
            .with_context(|| "Failed to parse classification response")?;

        if !classify_response.success {
            return Err(anyhow::anyhow!(
                "Classification failed: {}",
                classify_response.message
            ));
        }

        // Get first result
        let result = classify_response
            .results
            .into_iter()
            .next()
            .ok_or_else(|| anyhow::anyhow!("No classification results"))?;

        Ok((result.category, result.bin, result.confidence))
    }
}

#[async_trait]
impl ClassificationClient for EcoRightApiClient {
    async fn classify(&self, image_path: &Path) -> Result<(String, String, f32), String> {
        self.classify_image(image_path)
            .await
            .map_err(|e| e.to_string())
    }
}

/// Check if API is available
pub async fn check_api_available(base_url: &str) -> Result<bool> {
    let client = reqwest::Client::new();
    let url = format!("{}/health", base_url);

    match client
        .get(&url)
        .timeout(std::time::Duration::from_secs(5))
        .send()
        .await
    {
        Ok(response) => Ok(response.status().is_success()),
        Err(_) => Ok(false),
    }
}

use super::{config::*, error::*, ClassificationResponse, ClassificationResult};
use reqwest::Client;
use serde_json::Value;
use std::sync::Arc;
use std::time::Duration;
use tokio::time::sleep;

/// Request-local provenance, returned for successful and failed calls alike.
/// For a pool failure this identifies the last endpoint actually attempted.
#[derive(Debug)]
pub struct LlmCall {
    pub result: Result<ClassificationResponse, LlmError>,
    pub provider: String,
    pub model: String,
    pub endpoint: Option<String>,
}

/// Trait for LLM client implementations
#[async_trait::async_trait]
pub trait LlmClient: Send + Sync {
    /// Classify waste in an image
    async fn classify_waste(
        &self,
        image_data: &[u8],
        prompt: &str,
    ) -> Result<ClassificationResponse, LlmError> {
        self.classify_waste_traced(image_data, prompt).await.result
    }

    /// Return provenance with the result, without shared mutable "last model"
    /// state that could mix up concurrent requests.
    async fn classify_waste_traced(&self, image_data: &[u8], prompt: &str) -> LlmCall;
}

/// HTTP-based LLM client
pub struct HttpLlmClient {
    config: LlmConfig,
    http_client: Client,
}

/// Mock LLM client for testing
pub struct MockLlmClient;

impl HttpLlmClient {
    pub fn new(config: LlmConfig) -> Result<Self, LlmError> {
        config.validate()?;

        // Logged once at startup so `docker compose logs api` shows which
        // endpoint and model a deployment actually uses. The key is never logged.
        tracing::info!(
            endpoint = %config.chat_endpoint(),
            model = %config.model,
            "LLM endpoint configured"
        );

        let http_client = Client::builder()
            .timeout(Duration::from_secs(config.timeout_seconds))
            .build()
            .map_err(|e| LlmError::NetworkError(e.to_string()))?;

        Ok(Self {
            config,
            http_client,
        })
    }

    /// Call LLM API with retry logic
    async fn call_with_retry<F, Fut, T>(&self, operation: F) -> Result<T, LlmError>
    where
        F: Fn() -> Fut,
        Fut: std::future::Future<Output = Result<T, LlmError>>,
    {
        let mut last_error = None;

        // `max_retries` counts *re* tries, so there is always one attempt: with
        // `max_retries = 0` the request must still be sent once. The pool sets
        // 0 here because it does its own failover across endpoints.
        for attempt in 0..=self.config.max_retries {
            match operation().await {
                Ok(result) => return Ok(result),
                Err(e) => {
                    last_error = Some(e);

                    if let Some(err) = last_error.as_ref() {
                        if !err.is_retryable() {
                            tracing::error!("LLM request rejected, not retrying: {}", err);
                            break;
                        }
                    }

                    if attempt < self.config.max_retries {
                        let delay = Duration::from_millis(1000 * 2_u64.pow(attempt));
                        tracing::warn!(
                            "LLM API call failed (attempt {}/{}), retrying in {:?}: {:?}",
                            attempt + 1,
                            self.config.max_retries,
                            delay,
                            last_error.as_ref().unwrap()
                        );
                        sleep(delay).await;
                    }
                }
            }
        }

        Err(last_error.unwrap_or(LlmError::MaxRetriesExceeded))
    }

    /// Downscale an upload so it fits a small context window.
    ///
    /// Local models often cap at 32k-64k tokens, and a raw phone photo costs
    /// far more than that. The stored original is untouched; only the copy sent
    /// to the model is resized (longest edge `max_image_edge`) and re-encoded
    /// as JPEG. Undecodable input is passed through unchanged so the provider
    /// can report the real problem.
    fn prepare_image(&self, image_data: &[u8]) -> Vec<u8> {
        let max_edge = self.config.max_image_edge;
        if max_edge == 0 {
            return image_data.to_vec();
        }

        let decoded = match image::load_from_memory(image_data) {
            Ok(img) => img,
            Err(e) => {
                tracing::warn!("Could not decode upload for downscaling: {}", e);
                return image_data.to_vec();
            }
        };

        let (width, height) = (decoded.width(), decoded.height());
        if width.max(height) <= max_edge {
            return image_data.to_vec();
        }

        let resized = decoded.resize(max_edge, max_edge, image::imageops::FilterType::Triangle);
        let mut buffer = std::io::Cursor::new(Vec::new());
        let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buffer, 75);

        match resized.to_rgb8().write_with_encoder(encoder) {
            Ok(()) => {
                let bytes = buffer.into_inner();
                tracing::debug!(
                    "Downscaled upload {}x{} -> {}x{} ({} -> {} bytes)",
                    width,
                    height,
                    resized.width(),
                    resized.height(),
                    image_data.len(),
                    bytes.len()
                );
                bytes
            }
            Err(e) => {
                tracing::warn!("Could not re-encode downscaled image: {}", e);
                image_data.to_vec()
            }
        }
    }

    /// Make OpenAI API request
    async fn openai_request(&self, image_data: &[u8], prompt: &str) -> Result<Value, LlmError> {
        let prepared = self.prepare_image(image_data);
        let base64_image = base64::encode(&prepared);

        let mut request_body = serde_json::json!({
            "model": self.config.model,
            "messages": [
                {
                    "role": "user",
                    "content": [
                        {
                            "type": "text",
                            "text": prompt
                        },
                        {
                            "type": "image_url",
                            "image_url": {
                                "url": format!("data:image/jpeg;base64,{}", base64_image)
                            }
                        }
                    ]
                }
            ],
            "max_tokens": self.config.max_tokens,
            "temperature": self.config.temperature
        });

        if self.config.disable_thinking {
            request_body["chat_template_kwargs"] = serde_json::json!({ "enable_thinking": false });
        }

        let endpoint = self.config.chat_endpoint();

        // A bad base URL or a malformed key both surface from reqwest as the
        // opaque "builder error". Check them here so the user gets a message
        // that names the setting to fix.
        if let Err(e) = reqwest::Url::parse(&endpoint) {
            return Err(LlmError::ApiError(format!(
                "invalid LLM endpoint URL {:?} (check LLM_BASE_URL / LLM_EP_n_BASE_URL): {}",
                endpoint, e
            )));
        }
        if let Some(key) = self.config.api_key() {
            if key.chars().any(|c| c.is_control() || !c.is_ascii()) {
                return Err(LlmError::ApiError(
                    "LLM_API_KEY contains non-ASCII or control characters (a stray line break?)"
                        .to_string(),
                ));
            }
        }

        let response = self
            .http_client
            .post(&endpoint)
            .header(
                "Authorization",
                format!("Bearer {}", self.config.api_key().unwrap_or_default()),
            )
            .header("Content-Type", "application/json")
            .json(&request_body)
            .send()
            .await
            .map_err(|e| {
                // `From<reqwest::Error>` cannot know the configured timeout, so
                // it reports a hardcoded 30 s. Report the real value here.
                if e.is_timeout() {
                    LlmError::Timeout(self.config.timeout_seconds)
                } else {
                    LlmError::from(e)
                }
            })?;

        if response.status().is_success() {
            let json: Value = response.json().await?;
            Ok(json)
        } else {
            let status = response.status();
            let text = response.text().await.unwrap_or_default();

            if status.as_u16() == 429 {
                Err(LlmError::RateLimitExceeded)
            } else if status.as_u16() == 401 {
                Err(LlmError::InvalidApiKey)
            } else if status.is_client_error() {
                Err(LlmError::BadRequest(format!("HTTP {}: {}", status, text)))
            } else {
                Err(LlmError::ApiError(format!("HTTP {}: {}", status, text)))
            }
        }
    }

    /// Parse OpenAI response
    fn parse_openai_response(&self, response: Value) -> Result<ClassificationResponse, LlmError> {
        tracing::debug!(
            "LLM raw response: {}",
            serde_json::to_string_pretty(&response).unwrap_or_default()
        );

        let choices = response
            .get("choices")
            .and_then(|c| c.as_array())
            .ok_or_else(|| {
                LlmError::InvalidResponse("Missing or invalid choices in response".to_string())
            })?;

        if choices.is_empty() {
            return Err(LlmError::InvalidResponse(
                "Empty choices array in response".to_string(),
            ));
        }

        let message = choices[0]
            .get("message")
            .ok_or_else(|| LlmError::InvalidResponse("Missing message in response".to_string()))?;

        // Try content first, then reasoning_content (for some models)
        let content = message
            .get("content")
            .and_then(|c| c.as_str())
            .filter(|s| !s.is_empty())
            .or_else(|| message.get("reasoning_content").and_then(|c| c.as_str()))
            .ok_or_else(|| {
                tracing::error!("LLM response message structure: {:?}", message);
                LlmError::InvalidResponse(format!(
                    "Missing or empty content in response. Available fields: {:?}",
                    message.as_object().map(|o| o.keys().collect::<Vec<_>>())
                ))
            })?;

        // Try to parse JSON from the response
        let content = Self::extract_json(content);

        tracing::debug!(
            "Extracted JSON content: {}",
            content.chars().take(200).collect::<String>()
        );

        // Parse the JSON - it should be {"results": [...]} format
        let parsed: Value = serde_json::from_str(&content).map_err(|e| {
            tracing::error!(
                "Failed to parse extracted JSON: {}, content: {}",
                e,
                content.chars().take(500).collect::<String>()
            );
            LlmError::InvalidResponse(format!("JSON parse error: {}", e))
        })?;

        let results = parsed.get("results").cloned().ok_or_else(|| {
            tracing::error!("Missing 'results' field in parsed JSON: {:?}", parsed);
            LlmError::InvalidResponse("Missing 'results' field in JSON response".to_string())
        })?;

        let results: Vec<ClassificationResult> = serde_json::from_value(results).map_err(|e| {
            tracing::error!("Failed to parse results array: {}", e);
            LlmError::InvalidResponse(format!("Failed to parse results array: {}", e))
        })?;

        Ok(ClassificationResponse {
            results,
            raw_text: content.clone(),
        })
    }

    /// Extract JSON from text that might contain markdown code blocks
    fn extract_json(text: &str) -> String {
        // Try to find JSON in markdown code blocks
        if let Some(start) = text.find("```json") {
            // Find the closing ``` after the opening tag
            let content_start = start + 7;
            if let Some(close_idx) = text[content_start..].find("```") {
                let end = content_start + close_idx;
                if content_start <= end {
                    return text[content_start..end].trim().to_string();
                }
            }
        }

        // Try to find JSON without code block markers
        if let Some(start) = text.find('{') {
            if let Some(end) = text.rfind('}') {
                return text[start..=end].to_string();
            }
        }

        text.to_string()
    }
}

#[async_trait::async_trait]
impl LlmClient for HttpLlmClient {
    async fn classify_waste_traced(&self, image_data: &[u8], prompt: &str) -> LlmCall {
        let result = self
            .call_with_retry(|| async {
                let response = match self.config.provider {
                    LlmProvider::OpenAi => self.openai_request(image_data, prompt).await?,
                    LlmProvider::Anthropic => {
                        // TODO: Implement Anthropic API
                        return Err(LlmError::ProviderNotSupported("anthropic".to_string()));
                    }
                    LlmProvider::Google => {
                        // TODO: Implement Google API
                        return Err(LlmError::ProviderNotSupported("google".to_string()));
                    }
                    LlmProvider::Mock => {
                        panic!("Mock provider should use MockLlmClient");
                    }
                };

                self.parse_openai_response(response)
            })
            .await;
        LlmCall {
            result,
            provider: match self.config.provider {
                LlmProvider::OpenAi => "openai",
                LlmProvider::Anthropic => "anthropic",
                LlmProvider::Google => "google",
                LlmProvider::Mock => "mock",
            }
            .to_string(),
            model: self.config.model.clone(),
            endpoint: None,
        }
    }
}

impl MockLlmClient {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl LlmClient for MockLlmClient {
    async fn classify_waste_traced(&self, _image_data: &[u8], _prompt: &str) -> LlmCall {
        // Return mock classification
        LlmCall {
            provider: "mock".into(),
            model: "mock".into(),
            endpoint: None,
            result: Ok(ClassificationResponse {
                results: vec![ClassificationResult {
                    item: "plastic bottle".to_string(),
                    item_zh: "塑料瓶".to_string(),
                    item_ms: Some("botol plastik".to_string()),
                    item_ta: Some("பிளாஸ்டிக் பாட்டில்".to_string()),
                    category: "Recyclable".to_string(),
                    category_zh: "可回收物".to_string(),
                    category_ms: Some("Boleh dikitar semula".to_string()),
                    category_ta: Some("மறுசுழற்சி செய்யக்கூடியது".to_string()),
                    bin: "Blue bin".to_string(),
                    bin_color: "blue".to_string(),
                    reason: "Clean plastic bottles can be recycled".to_string(),
                    reason_zh: "干净的塑料瓶可以回收".to_string(),
                    reason_ms: Some("Botol plastik yang bersih boleh dikitar semula".to_string()),
                    reason_ta: Some("சுத்தமான பிளாஸ்டிக் பாட்டில்களை மறுசுழற்சி செய்யலாம்".to_string()),
                    instructions: Some("Empty, rinse, and remove labels".to_string()),
                    instructions_zh: Some("倒空、冲洗并移除标签".to_string()),
                    instructions_ms: Some("Kosongkan, bilas dan tanggalkan label".to_string()),
                    instructions_ta: Some("காலி செய்து, கழுவி, லேபிள்களை அகற்றவும்".to_string()),
                    confidence: 0.95,
                }],
                raw_text: "Mock classification".to_string(),
            }),
        }
    }
}

/// Factory for creating LLM clients
pub struct LlmClientFactory;

impl LlmClientFactory {
    /// Create an LLM client from configuration
    pub fn create(config: LlmConfig) -> Result<Arc<dyn LlmClient>, LlmError> {
        match config.provider {
            LlmProvider::Mock => Ok(Arc::new(MockLlmClient::new())),
            LlmProvider::OpenAi => Ok(Arc::new(HttpLlmClient::new(config)?)),
            LlmProvider::Anthropic => Err(LlmError::ProviderNotSupported(
                "anthropic; use an OpenAI-compatible gateway".into(),
            )),
            LlmProvider::Google => Err(LlmError::ProviderNotSupported(
                "google; use an OpenAI-compatible gateway".into(),
            )),
        }
    }

    /// Create from environment variables, and hand back the pool when
    /// `LLM_POOL_ENABLED` is set so the admin console can report endpoint health.
    pub fn from_env_with_pool() -> Result<
        (
            Arc<dyn LlmClient>,
            Option<Arc<super::pool::PooledLlmClient>>,
        ),
        LlmError,
    > {
        let config = LlmConfig::from_env().map_err(|e| LlmError::Unknown(e.to_string()))?;
        if let Some(pool) = super::pool::PooledLlmClient::from_env(&config)? {
            let client: Arc<dyn LlmClient> = pool.clone();
            return Ok((client, Some(pool)));
        }
        Ok((Self::create(config)?, None))
    }
}

// Simple base64 encoding for image data
mod base64 {
    pub fn encode(data: &[u8]) -> String {
        // Write trait not needed

        const TABLE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

        let mut result = String::with_capacity((data.len() + 2) / 3 * 4);

        for chunk in data.chunks(3) {
            let buf = match chunk.len() {
                1 => [chunk[0], 0, 0],
                2 => [chunk[0], chunk[1], 0],
                _ => [chunk[0], chunk[1], chunk[2]],
            };

            let b = ((buf[0] as u32) << 16) | ((buf[1] as u32) << 8) | (buf[2] as u32);

            result.push(TABLE[(b >> 18) as usize & 0x3F] as char);
            result.push(TABLE[(b >> 12) as usize & 0x3F] as char);
            result.push(TABLE[(b >> 6) as usize & 0x3F] as char);
            result.push(TABLE[b as usize & 0x3F] as char);
        }

        // Add padding
        let padding = (3 - data.len() % 3) % 3;
        if padding > 0 {
            result.truncate(result.len() - padding);
            for _ in 0..padding {
                result.push('=');
            }
        }

        result
    }
}

#[cfg(test)]
mod factory_tests {
    use super::*;

    #[test]
    fn unsupported_native_protocols_fail_during_configuration() {
        for provider in [LlmProvider::Anthropic, LlmProvider::Google] {
            let config = LlmConfig {
                provider,
                ..LlmConfig::default()
            };
            assert!(matches!(
                LlmClientFactory::create(config),
                Err(LlmError::ProviderNotSupported(_))
            ));
        }
    }
}

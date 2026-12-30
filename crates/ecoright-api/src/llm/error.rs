use thiserror::Error;

#[derive(Error, Debug)]
pub enum LlmError {
    #[error("Invalid API key")]
    InvalidApiKey,

    #[error("Rate limit exceeded")]
    RateLimitExceeded,

    #[error("Request timeout after {0} seconds")]
    Timeout(u64),

    #[error("LLM API error: {0}")]
    ApiError(String),

    /// The provider rejected the request itself (bad image, unsupported model,
    /// missing vision encoder). Retrying cannot help.
    #[error("LLM rejected the request: {0}")]
    BadRequest(String),

    #[error("Network error: {0}")]
    NetworkError(String),

    #[error("Invalid response format: {0}")]
    InvalidResponse(String),

    #[error("Max retries exceeded")]
    MaxRetriesExceeded,

    #[error("Provider not supported: {0}")]
    ProviderNotSupported(String),

    #[error("Unknown error: {0}")]
    Unknown(String),
}

impl LlmError {
    /// Whether repeating the same request could plausibly succeed.
    ///
    /// A rejected request (400/403/404/422, invalid key) will fail identically
    /// every time, so retrying only delays the real error message.
    pub fn is_retryable(&self) -> bool {
        matches!(
            self,
            LlmError::NetworkError(_)
                | LlmError::Timeout(_)
                | LlmError::RateLimitExceeded
                | LlmError::ApiError(_)
        )
    }
}

impl From<reqwest::Error> for LlmError {
    fn from(error: reqwest::Error) -> Self {
        // `reqwest`'s Display only prints the error kind — a bad endpoint URL or
        // a malformed header both become the unhelpful "builder error". Walk
        // the source chain so the operator sees what actually failed.
        let detail = describe(&error);
        if error.is_timeout() {
            LlmError::Timeout(30)
        } else if error.is_connect() || error.is_request() {
            LlmError::NetworkError(detail)
        } else {
            LlmError::ApiError(detail)
        }
    }
}

/// Flatten a `reqwest::Error` and its causes into one line.
fn describe(error: &reqwest::Error) -> String {
    use std::error::Error;

    let mut text = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        let message = cause.to_string();
        if !message.is_empty() && !text.contains(&message) {
            text.push_str(": ");
            text.push_str(&message);
        }
        source = cause.source();
    }
    text
}

impl From<serde_json::Error> for LlmError {
    fn from(error: serde_json::Error) -> Self {
        LlmError::InvalidResponse(error.to_string())
    }
}

impl From<anyhow::Error> for LlmError {
    fn from(error: anyhow::Error) -> Self {
        LlmError::Unknown(error.to_string())
    }
}

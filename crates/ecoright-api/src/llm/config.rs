use serde::{Deserialize, Serialize};
use std::env;

/// Supported LLM providers
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum LlmProvider {
    OpenAi,
    Anthropic,
    Google,
    Mock, // For testing
}

impl Default for LlmProvider {
    fn default() -> Self {
        LlmProvider::Mock
    }
}

impl std::str::FromStr for LlmProvider {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "openai" => Ok(LlmProvider::OpenAi),
            "anthropic" => Ok(LlmProvider::Anthropic),
            "google" => Ok(LlmProvider::Google),
            "mock" => Ok(LlmProvider::Mock),
            _ => Err(format!("Unknown provider: {}", s)),
        }
    }
}

/// Configuration for LLM integration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmConfig {
    pub provider: LlmProvider,
    pub api_key: Option<String>,
    pub model: String,
    pub max_tokens: u32,
    pub temperature: f32,
    pub timeout_seconds: u64,
    pub max_retries: u32,
    pub base_url: Option<String>,
    /// Longest edge, in pixels, of the image sent to the model. Large photos
    /// blow the context window of small local models (a 1080x2280 photo is
    /// hundreds of thousands of tokens), so the upload is downscaled first.
    pub max_image_edge: u32,
    /// Ask hybrid-reasoning models (Qwen3 and friends) to skip their thinking
    /// block via `chat_template_kwargs`. Their reasoning tokens are billed
    /// against `max_tokens` and can truncate the JSON answer — which matters a
    /// lot on an 8k context window.
    pub disable_thinking: bool,
}

impl Default for LlmConfig {
    fn default() -> Self {
        Self {
            provider: LlmProvider::default(),
            api_key: None,
            model: "gpt-4o".to_string(),
            max_tokens: 2048,
            temperature: 0.0,
            timeout_seconds: 30,
            max_retries: 3,
            base_url: None,
            max_image_edge: 768,
            disable_thinking: false,
        }
    }
}

impl LlmConfig {
    /// Load configuration from environment variables
    pub fn from_env() -> anyhow::Result<Self> {
        let mut config = Self::default();

        // Provider
        if let Some(provider) = env_opt("LLM_PROVIDER") {
            config.provider = provider
                .parse()
                .map_err(|e: String| anyhow::anyhow!("Invalid provider: {}", e))?;
        }

        // API Key
        config.api_key = env_opt("LLM_API_KEY");

        // Model
        if let Some(model) = env_opt("LLM_MODEL") {
            config.model = model;
        }

        // Max tokens
        if let Some(max_tokens) = env_opt("LLM_MAX_TOKENS") {
            config.max_tokens = max_tokens.parse()?;
        }

        // Temperature
        if let Some(temperature) = env_opt("LLM_TEMPERATURE") {
            config.temperature = temperature.parse()?;
        }

        // Timeout
        if let Some(timeout) = env_opt("LLM_TIMEOUT") {
            config.timeout_seconds = timeout.parse()?;
        }

        // Max retries
        if let Some(retries) = env_opt("LLM_MAX_RETRIES") {
            config.max_retries = retries.parse()?;
        }

        // Base URL (for custom endpoints)
        config.base_url = env_opt("LLM_BASE_URL");

        // Longest edge of the image sent to the model
        if let Some(edge) = env_opt("LLM_MAX_IMAGE_EDGE") {
            config.max_image_edge = edge.parse()?;
        }

        // Skip the thinking block of hybrid-reasoning models
        if let Some(flag) = env_opt("LLM_DISABLE_THINKING") {
            config.disable_thinking = matches!(
                flag.to_ascii_lowercase().as_str(),
                "1" | "true" | "yes" | "on"
            );
        }

        Ok(config)
    }

    /// Validate configuration
    pub fn validate(&self) -> anyhow::Result<()> {
        match self.provider {
            LlmProvider::Mock => Ok(()),
            _ => {
                // A self-hosted OpenAI-compatible server (llama.cpp, vLLM,
                // Ollama) usually accepts any key, or none at all.
                if self.api_key.is_none() && self.base_url.is_none() {
                    return Err(anyhow::anyhow!(
                        "API key is required for provider {:?}. Set LLM_API_KEY, or LLM_BASE_URL for a local server.",
                        self.provider
                    ));
                }
                Ok(())
            }
        }
    }

    /// Get API key
    pub fn api_key(&self) -> Option<&str> {
        self.api_key.as_deref()
    }

    /// Get base URL for the provider
    pub fn base_url(&self) -> String {
        self.base_url
            .clone()
            .unwrap_or_else(|| match self.provider {
                LlmProvider::OpenAi => "https://api.openai.com".to_string(),
                LlmProvider::Anthropic => "https://api.anthropic.com".to_string(),
                LlmProvider::Google => "https://generativelanguage.googleapis.com".to_string(),
                LlmProvider::Mock => String::new(),
            })
    }

    /// Get API endpoint for chat completions
    pub fn chat_endpoint(&self) -> String {
        // Check if base_url already contains /v1
        let base = self.base_url();
        let base = base.trim_end_matches('/');
        let has_v1 = base.ends_with("/v1");

        match self.provider {
            LlmProvider::OpenAi => {
                if has_v1 {
                    format!("{}/chat/completions", base)
                } else {
                    format!("{}/v1/chat/completions", base)
                }
            }
            LlmProvider::Anthropic => {
                if has_v1 {
                    format!("{}/messages", base)
                } else {
                    format!("{}/v1/messages", base)
                }
            }
            LlmProvider::Google => {
                if has_v1 {
                    format!("{}/models/{}:generateContent", base, self.model)
                } else {
                    format!("{}/v1/models/{}:generateContent", base, self.model)
                }
            }
            LlmProvider::Mock => String::new(),
        }
    }
}

/// Read an environment variable, trimming it and treating a blank value as
/// unset.
///
/// `LLM_BASE_URL=` (as shipped in `.env.example`) used to become
/// `Some("")`, which turned the endpoint into a relative URL and surfaced as a
/// bare `builder error` on the first classification request.
fn env_opt(key: &str) -> Option<String> {
    env::var(key)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn openai(base: Option<&str>) -> LlmConfig {
        LlmConfig {
            provider: LlmProvider::OpenAi,
            base_url: base.map(str::to_string),
            ..LlmConfig::default()
        }
    }

    #[test]
    fn chat_endpoint_appends_v1_once() {
        assert_eq!(
            openai(Some("https://integrate.api.nvidia.com/v1")).chat_endpoint(),
            "https://integrate.api.nvidia.com/v1/chat/completions"
        );
        assert_eq!(
            openai(Some("https://integrate.api.nvidia.com")).chat_endpoint(),
            "https://integrate.api.nvidia.com/v1/chat/completions"
        );
    }

    #[test]
    fn chat_endpoint_ignores_trailing_slash() {
        assert_eq!(
            openai(Some("https://integrate.api.nvidia.com/v1/")).chat_endpoint(),
            "https://integrate.api.nvidia.com/v1/chat/completions"
        );
    }

    #[test]
    fn chat_endpoint_falls_back_to_provider_default() {
        assert_eq!(
            openai(None).chat_endpoint(),
            "https://api.openai.com/v1/chat/completions"
        );
    }
}

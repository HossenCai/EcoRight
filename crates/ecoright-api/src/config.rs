use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub server: ServerConfig,
    pub storage: StorageConfig,
    pub llm: LlmConfig,
    pub rules: RulesConfig,
    pub logging: LoggingConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    pub request_timeout: u64,
    pub max_body_size: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageConfig {
    pub upload_dir: String,
    pub rules_dir: String,
    pub max_file_size: u64,
    pub allowed_types: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmConfig {
    pub provider: String,
    pub api_key: Option<String>,
    pub model: String,
    pub max_tokens: u32,
    pub temperature: f32,
    pub timeout: u64,
    pub max_retries: u32,
    pub prompt_strategy: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RulesConfig {
    pub hot_reload: bool,
    pub reload_interval: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoggingConfig {
    pub level: String,
    pub format: String,
}

impl Config {
    /// Load configuration from file
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();

        if !path.exists() {
            tracing::warn!("Config file not found: {:?}, using defaults", path);
            return Ok(Self::default());
        }

        let content = fs::read_to_string(path)
            .with_context(|| format!("Failed to read config file: {:?}", path))?;

        let config: Config = serde_yaml::from_str(&content)
            .with_context(|| format!("Failed to parse config file: {:?}", path))?;

        tracing::info!("Loaded configuration from {:?}", path);
        Ok(config)
    }

    /// Load from environment variables
    pub fn from_env() -> Result<Self> {
        let mut config = Self::default();

        // Override with environment variables
        if let Ok(host) = std::env::var("ECORIGHT_HOST") {
            config.server.host = host;
        }

        if let Ok(port) = std::env::var("ECORIGHT_PORT") {
            config.server.port = port.parse()?;
        }

        if let Ok(upload_dir) = std::env::var("ECORIGHT_UPLOAD_DIR") {
            config.storage.upload_dir = upload_dir;
        }

        if let Ok(rules_dir) = std::env::var("ECORIGHT_RULES_DIR") {
            config.storage.rules_dir = rules_dir;
        }

        if let Ok(llm_provider) = std::env::var("LLM_PROVIDER") {
            config.llm.provider = llm_provider;
        }

        if let Ok(llm_api_key) = std::env::var("LLM_API_KEY") {
            config.llm.api_key = Some(llm_api_key);
        }

        if let Ok(llm_model) = std::env::var("LLM_MODEL") {
            config.llm.model = llm_model;
        }

        if let Ok(log_level) = std::env::var("RUST_LOG") {
            config.logging.level = log_level;
        }

        Ok(config)
    }

    /// Merge file and environment config
    pub fn load() -> Result<Self> {
        let mut config = Self::from_file("config.yaml")?;
        let env_config = Self::from_env()?;

        // Merge (env takes precedence)
        if std::env::var("ECORIGHT_HOST").is_ok() {
            config.server.host = env_config.server.host;
        }
        if std::env::var("ECORIGHT_PORT").is_ok() {
            config.server.port = env_config.server.port;
        }
        if std::env::var("LLM_PROVIDER").is_ok() {
            config.llm.provider = env_config.llm.provider;
        }
        if env_config.llm.api_key.is_some() {
            config.llm.api_key = env_config.llm.api_key;
        }

        Ok(config)
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            server: ServerConfig {
                host: "0.0.0.0".to_string(),
                port: 3006,
                request_timeout: 60,
                max_body_size: 10 * 1024 * 1024, // 10MB
            },
            storage: StorageConfig {
                upload_dir: "./uploads".to_string(),
                rules_dir: "./rules".to_string(),
                max_file_size: 10 * 1024 * 1024, // 10MB
                allowed_types: vec!["image/jpeg".to_string(), "image/png".to_string()],
            },
            llm: LlmConfig {
                provider: "mock".to_string(),
                api_key: None,
                model: "gpt-4o".to_string(),
                max_tokens: 2048,
                temperature: 0.0,
                timeout: 30,
                max_retries: 3,
                prompt_strategy: "single_step".to_string(),
            },
            rules: RulesConfig {
                hot_reload: true,
                reload_interval: 5,
            },
            logging: LoggingConfig {
                level: "info".to_string(),
                format: "pretty".to_string(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = Config::default();
        assert_eq!(config.server.port, 3006);
        assert_eq!(config.llm.provider, "mock");
    }
}

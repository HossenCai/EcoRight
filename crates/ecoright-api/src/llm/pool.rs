//! A client that spreads requests over several OpenAI-compatible endpoints.
//!
//! Motivation: a single self-hosted model is a single point of failure, and a
//! single hosted endpoint is rate limited. The pool keeps the `LlmClient`
//! contract, so handlers, prompts and the dataset record are unchanged.
//!
//! Configuration (all optional; the pool is off unless `LLM_POOL_ENABLED=1`):
//!
//! ```text
//! LLM_POOL_ENABLED=1
//! LLM_STRATEGY=weighted          # round_robin | weighted | least_latency
//!
//! LLM_EP_1_BASE_URL=https://integrate.api.nvidia.com/v1
//! LLM_EP_1_MODEL=nvidia/...
//! LLM_EP_1_KEY_ENV=NIM_KEY_1     # environment-variable name only
//! LLM_EP_1_WEIGHT=3              # default 1
//! LLM_EP_1_TIMEOUT=45            # optional, seconds
//!
//! LLM_POOL_FAILURE_THRESHOLD=3   # consecutive failures before cooling down
//! LLM_POOL_COOLDOWN=60           # seconds an endpoint stays out
//! LLM_POOL_BUDGET=75             # seconds one request may spend failing over
//! ```
//!
//! Everything else (max tokens, temperature, thinking, image edge) is inherited
//! from the single-endpoint configuration, so `.env` stays small.

use super::client::{HttpLlmClient, LlmCall, LlmClient};
use super::config::{LlmConfig, LlmProvider};
use super::error::LlmError;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const DEFAULT_FAILURE_THRESHOLD: u32 = 3;
const DEFAULT_COOLDOWN_SECS: u64 = 60;
/// How long a single user request may spend failing over between endpoints.
const DEFAULT_BUDGET_SECS: u64 = 75;
/// Where an operator's endpoint selection is remembered between restarts,
/// relative to `ECORIGHT_DATA_DIR`.
const SELECTION_FILE: &str = "settings/llm-pool.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PoolStrategy {
    /// One endpoint after another, in declaration order. Weights are ignored.
    RoundRobin,
    /// Smooth weighted round-robin (nginx's algorithm).
    Weighted,
    /// Always the endpoint that answered fastest last time.
    LeastLatency,
}

impl PoolStrategy {
    fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "round_robin" | "roundrobin" | "round-robin" => Some(Self::RoundRobin),
            "weighted" => Some(Self::Weighted),
            "least_latency" | "least-latency" => Some(Self::LeastLatency),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::RoundRobin => "round_robin",
            Self::Weighted => "weighted",
            Self::LeastLatency => "least_latency",
        }
    }
}

fn env_nonempty(key: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

/// KEY_ENV is a variable name, never a credential. Fail closed before any
/// endpoint receives an image if an operator references an unset/empty key.
fn resolve_key(spec: &str) -> Result<Option<String>, LlmError> {
    resolve_key_with(spec, env_nonempty)
}

fn resolve_key_with(
    spec: &str,
    lookup: impl FnOnce(&str) -> Option<String>,
) -> Result<Option<String>, LlmError> {
    let spec = spec.trim();
    if spec.is_empty() {
        return Ok(None); // Explicitly keyless endpoint, e.g. a local model.
    }
    let valid_name = spec
        .bytes()
        .enumerate()
        .all(|(i, c)| c == b'_' || c.is_ascii_alphabetic() || (i > 0 && c.is_ascii_digit()));
    if !valid_name {
        return Err(LlmError::ApiError(
            "LLM_EP_n_KEY_ENV must name an environment variable, not contain a key".into(),
        ));
    }
    lookup(spec)
        .filter(|value| !value.trim().is_empty())
        .map(Some)
        .ok_or_else(|| LlmError::ApiError(
            "LLM pool credential variable is missing or empty; configure it or remove that endpoint".into(),
        ))
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// The operator's endpoint selection, persisted so a restart does not silently
/// re-enable a model that was switched off from the console.
#[derive(Debug, Serialize, Deserialize)]
struct SelectionFile {
    /// Endpoint names to use. Empty means "every endpoint", the default.
    #[serde(default)]
    selection: Vec<String>,
    #[serde(default)]
    updated_at: String,
}

fn selection_path() -> PathBuf {
    let dir = std::env::var("ECORIGHT_DATA_DIR").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(dir).join(SELECTION_FILE)
}

fn load_selection(path: &Path) -> Option<Vec<String>> {
    let raw = std::fs::read_to_string(path).ok()?;
    serde_json::from_str::<SelectionFile>(&raw)
        .ok()
        .map(|file| file.selection)
}

fn persist_selection(path: &Path, names: &[String]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let body = serde_json::to_string_pretty(&SelectionFile {
        selection: names.to_vec(),
        updated_at: chrono::Utc::now().to_rfc3339(),
    })
    .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
    std::fs::write(path, body)
}

struct Endpoint {
    name: String,
    model: String,
    client: Arc<dyn LlmClient>,
    weight: u32,
    /// False when an operator has taken this endpoint out of rotation by hand.
    enabled: AtomicBool,
    /// Consecutive failures; reset by any success.
    consecutive_failures: AtomicU32,
    /// Unix millis until which the endpoint is skipped (0 = available).
    open_until_ms: AtomicU64,
    requests: AtomicU64,
    errors: AtomicU64,
    latency_sum_ms: AtomicU64,
    last_latency_ms: AtomicU64,
}

impl Endpoint {
    fn is_available(&self, now: u64) -> bool {
        now >= self.open_until_ms.load(Ordering::Relaxed)
    }

    fn record_success(&self, latency_ms: u64) {
        self.requests.fetch_add(1, Ordering::Relaxed);
        self.consecutive_failures.store(0, Ordering::Relaxed);
        self.open_until_ms.store(0, Ordering::Relaxed);
        self.latency_sum_ms.fetch_add(latency_ms, Ordering::Relaxed);
        self.last_latency_ms.store(latency_ms, Ordering::Relaxed);
    }

    fn record_failure(&self, latency_ms: u64, threshold: u32, cooldown: Duration, now: u64) {
        self.requests.fetch_add(1, Ordering::Relaxed);
        self.errors.fetch_add(1, Ordering::Relaxed);
        // Record the time a failure took as well: under `least_latency` a
        // failing endpoint that kept its old 0 ms would look like the fastest
        // one and be picked first forever.
        self.last_latency_ms
            .store(latency_ms.max(1), Ordering::Relaxed);
        let failures = self.consecutive_failures.fetch_add(1, Ordering::Relaxed) + 1;
        if failures >= threshold {
            self.open_until_ms
                .store(now + cooldown.as_millis() as u64, Ordering::Relaxed);
            self.consecutive_failures.store(0, Ordering::Relaxed);
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct EndpointStats {
    pub name: String,
    pub model: String,
    pub weight: u32,
    /// Whether the operator left this endpoint in rotation.
    pub enabled: bool,
    pub requests: u64,
    pub errors: u64,
    pub consecutive_failures: u32,
    pub available: bool,
    pub avg_latency_ms: u64,
    pub last_latency_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PoolStats {
    pub strategy: String,
    /// True when an operator pinned a subset instead of using every endpoint.
    pub manual: bool,
    pub endpoints: Vec<EndpointStats>,
}

pub struct PooledLlmClient {
    endpoints: Vec<Arc<Endpoint>>,
    strategy: PoolStrategy,
    cursor: AtomicUsize,
    weighted_state: Mutex<Vec<i64>>,
    failure_threshold: u32,
    cooldown: Duration,
    /// Total time one request may spend trying endpoints.
    budget: Duration,
    /// Set when the operator pinned a subset in the console.
    manual_selection: AtomicBool,
    /// Where the selection is persisted; `None` disables persistence (tests).
    settings_path: Option<PathBuf>,
}

impl PooledLlmClient {
    /// Build a pool from `LLM_EP_<n>_*` variables.
    ///
    /// `base` supplies the settings shared by every endpoint (max tokens,
    /// temperature, thinking, image edge, provider).
    pub fn from_env(base: &LlmConfig) -> Result<Option<Arc<Self>>, LlmError> {
        let enabled = env_nonempty("LLM_POOL_ENABLED")
            .map(|v| matches!(v.to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on"))
            .unwrap_or(false);
        if !enabled {
            return Ok(None);
        }

        let strategy = env_nonempty("LLM_STRATEGY")
            .and_then(|v| PoolStrategy::parse(&v))
            .unwrap_or(PoolStrategy::Weighted);

        let mut endpoints = Vec::new();
        for index in 1..=32u32 {
            let base_url = match env_nonempty(&format!("LLM_EP_{}_BASE_URL", index)) {
                Some(v) => v,
                None => break,
            };
            let model = match env_nonempty(&format!("LLM_EP_{}_MODEL", index)) {
                Some(v) => v,
                None => {
                    tracing::warn!(endpoint = index, "skipping LLM endpoint without a model");
                    continue;
                }
            };

            let mut config = base.clone();
            config.provider = LlmProvider::OpenAi;
            config.base_url = Some(base_url);
            config.model = model.clone();
            config.api_key = resolve_key(
                &env_nonempty(&format!("LLM_EP_{}_KEY_ENV", index)).unwrap_or_default(),
            )?;
            // The pool is the retry mechanism: retrying a dead endpoint in place
            // only delays reaching a healthy one.
            config.max_retries = 0;
            if let Some(seconds) = env_nonempty(&format!("LLM_EP_{}_TIMEOUT", index))
                .and_then(|v| v.parse::<u64>().ok())
            {
                config.timeout_seconds = seconds;
            }

            let weight = env_nonempty(&format!("LLM_EP_{}_WEIGHT", index))
                .and_then(|v| v.parse::<u32>().ok())
                .filter(|w| *w > 0)
                .unwrap_or(1);

            let client = HttpLlmClient::new(config)?;
            endpoints.push(Arc::new(Endpoint {
                name: format!("ep{}", index),
                model,
                client: Arc::new(client),
                weight,
                enabled: AtomicBool::new(true),
                consecutive_failures: AtomicU32::new(0),
                open_until_ms: AtomicU64::new(0),
                requests: AtomicU64::new(0),
                errors: AtomicU64::new(0),
                latency_sum_ms: AtomicU64::new(0),
                last_latency_ms: AtomicU64::new(0),
            }));
        }

        if endpoints.is_empty() {
            tracing::warn!("LLM_POOL_ENABLED is set but no LLM_EP_n_BASE_URL was found; using the single endpoint");
            return Ok(None);
        }

        let failure_threshold = env_nonempty("LLM_POOL_FAILURE_THRESHOLD")
            .and_then(|v| v.parse::<u32>().ok())
            .filter(|v| *v > 0)
            .unwrap_or(DEFAULT_FAILURE_THRESHOLD);
        let cooldown = Duration::from_secs(
            env_nonempty("LLM_POOL_COOLDOWN")
                .and_then(|v| v.parse::<u64>().ok())
                .filter(|v| *v > 0)
                .unwrap_or(DEFAULT_COOLDOWN_SECS),
        );
        let budget = Duration::from_secs(
            env_nonempty("LLM_POOL_BUDGET")
                .and_then(|v| v.parse::<u64>().ok())
                .filter(|v| *v > 0)
                .unwrap_or(DEFAULT_BUDGET_SECS),
        );

        let count = endpoints.len();
        for endpoint in &endpoints {
            tracing::info!(
                endpoint = %endpoint.name,
                model = %endpoint.model,
                weight = endpoint.weight,
                "LLM pool endpoint registered"
            );
        }
        tracing::info!(
            endpoints = count,
            strategy = strategy.as_str(),
            "LLM pool enabled"
        );

        let pool = Self {
            endpoints,
            strategy,
            cursor: AtomicUsize::new(0),
            weighted_state: Mutex::new(vec![0; count]),
            failure_threshold,
            cooldown,
            budget,
            manual_selection: AtomicBool::new(false),
            settings_path: Some(selection_path()),
        };

        // Restore an operator's selection from a previous run. Names that no
        // longer exist are dropped, so removing an `LLM_EP_n` block from `.env`
        // cannot leave the pool with nothing to call.
        if let Some(path) = pool.settings_path.clone() {
            if let Some(saved) = load_selection(&path) {
                let known: Vec<String> = saved
                    .into_iter()
                    .filter(|name| pool.endpoints.iter().any(|e| &e.name == name))
                    .collect();
                if !known.is_empty() {
                    tracing::info!(?known, "restoring the saved LLM endpoint selection");
                    if let Err(error) = pool.set_selection(&known) {
                        tracing::warn!(%error, "ignoring the saved LLM endpoint selection");
                    }
                }
            }
        }

        Ok(Some(Arc::new(pool)))
    }

    /// Restrict the pool to `names`.
    ///
    /// An empty list restores the default: every endpoint is eligible and the
    /// strategy decides which one answers. Otherwise the named endpoints are
    /// the only candidates, even if the others are healthy. The change is a
    /// pair of atomic stores per endpoint, so the next request already sees it
    /// — no restart, no rebuild.
    pub fn set_selection(&self, names: &[String]) -> Result<Vec<String>, String> {
        let wanted: Vec<String> = names
            .iter()
            .map(|name| name.trim().to_string())
            .filter(|name| !name.is_empty())
            .collect();

        if wanted.is_empty() {
            for endpoint in &self.endpoints {
                endpoint.enabled.store(true, Ordering::Relaxed);
            }
            self.manual_selection.store(false, Ordering::Relaxed);
            self.save_selection(&[]);
            return Ok(self.enabled_names());
        }

        let mut selected: Vec<String> = Vec::new();
        for name in wanted {
            if !self.endpoints.iter().any(|e| e.name == name) {
                return Err(format!("unknown LLM endpoint: {name}"));
            }
            if !selected.contains(&name) {
                selected.push(name);
            }
        }

        for endpoint in &self.endpoints {
            endpoint
                .enabled
                .store(selected.contains(&endpoint.name), Ordering::Relaxed);
        }
        self.manual_selection.store(true, Ordering::Relaxed);
        self.save_selection(&selected);
        Ok(selected)
    }

    pub fn enabled_names(&self) -> Vec<String> {
        self.endpoints
            .iter()
            .filter(|e| e.enabled.load(Ordering::Relaxed))
            .map(|e| e.name.clone())
            .collect()
    }

    fn save_selection(&self, names: &[String]) {
        let Some(path) = self.settings_path.as_ref() else {
            return;
        };
        if let Err(error) = persist_selection(path, names) {
            // Losing the file only costs the selection on the next restart.
            tracing::warn!(%error, "could not persist the LLM endpoint selection");
        }
    }

    pub fn stats(&self) -> PoolStats {
        let now = now_ms();
        PoolStats {
            strategy: self.strategy.as_str().to_string(),
            manual: self.manual_selection.load(Ordering::Relaxed),
            endpoints: self
                .endpoints
                .iter()
                .map(|e| {
                    let requests = e.requests.load(Ordering::Relaxed);
                    let latency_sum = e.latency_sum_ms.load(Ordering::Relaxed);
                    EndpointStats {
                        name: e.name.clone(),
                        model: e.model.clone(),
                        weight: e.weight,
                        enabled: e.enabled.load(Ordering::Relaxed),
                        requests,
                        errors: e.errors.load(Ordering::Relaxed),
                        consecutive_failures: e.consecutive_failures.load(Ordering::Relaxed),
                        available: e.is_available(now),
                        avg_latency_ms: if requests == 0 {
                            0
                        } else {
                            latency_sum / requests
                        },
                        last_latency_ms: e.last_latency_ms.load(Ordering::Relaxed),
                    }
                })
                .collect(),
        }
    }

    /// Healthy endpoints first, in strategy order; cooling endpoints last, the
    /// one that recovers soonest first. When everything is cooling we still try
    /// them rather than fail a user request outright.
    fn candidates(&self) -> Vec<usize> {
        let now = now_ms();
        let mut healthy: Vec<usize> = Vec::new();
        let mut cooling: Vec<usize> = Vec::new();
        for (index, endpoint) in self.endpoints.iter().enumerate() {
            if !endpoint.enabled.load(Ordering::Relaxed) {
                continue;
            }
            if endpoint.is_available(now) {
                healthy.push(index);
            } else {
                cooling.push(index);
            }
        }

        self.order_healthy(&mut healthy);

        cooling.sort_by_key(|i| self.endpoints[*i].open_until_ms.load(Ordering::Relaxed));
        healthy.extend(cooling);
        healthy
    }

    fn order_healthy(&self, healthy: &mut Vec<usize>) {
        if healthy.len() < 2 {
            return;
        }
        match self.strategy {
            PoolStrategy::RoundRobin => {
                let start = self.cursor.fetch_add(1, Ordering::Relaxed) % healthy.len();
                healthy.rotate_left(start);
            }
            PoolStrategy::Weighted => {
                if let Some(first) = self.weighted_pick(healthy) {
                    if let Some(pos) = healthy.iter().position(|i| *i == first) {
                        healthy.rotate_left(pos);
                    }
                }
            }
            PoolStrategy::LeastLatency => {
                // An endpoint that has never answered reports 0 ms, which puts it
                // first once, so it gets a fair chance before its real latency is known.
                healthy.sort_by_key(|i| self.endpoints[*i].last_latency_ms.load(Ordering::Relaxed));
            }
        }
    }

    fn weighted_pick(&self, healthy: &[usize]) -> Option<usize> {
        let mut state = self.weighted_state.lock().ok()?;
        if state.len() != self.endpoints.len() {
            *state = vec![0; self.endpoints.len()];
        }
        let total: i64 = healthy
            .iter()
            .map(|i| self.endpoints[*i].weight as i64)
            .sum();
        if total == 0 {
            return healthy.first().copied();
        }
        for &index in healthy {
            state[index] += self.endpoints[index].weight as i64;
        }
        let best = *healthy
            .iter()
            .max_by_key(|i| state[**i])
            .unwrap_or(&healthy[0]);
        state[best] -= total;
        Some(best)
    }

    async fn dispatch(&self, image_data: &[u8], prompt: &str) -> LlmCall {
        let mut last_error: Option<LlmError> = None;
        let mut model = "unknown".to_string();
        let mut endpoint_name = None;
        let mut attempted = 0usize;
        let started = Instant::now();

        for index in self.candidates() {
            // Failing over is only worth it while the caller is still waiting
            // for an answer: three timeouts in a row would mean a two-minute
            // request. Stop at the budget and report what went wrong.
            if attempted > 0 && started.elapsed() >= self.budget {
                tracing::warn!(
                    budget_seconds = self.budget.as_secs(),
                    "LLM pool time budget exhausted; not trying further endpoints"
                );
                break;
            }

            let endpoint = &self.endpoints[index];
            let attempt_started = Instant::now();
            attempted += 1;
            model = endpoint.model.clone();
            endpoint_name = Some(endpoint.name.clone());
            match endpoint.client.classify_waste(image_data, prompt).await {
                Ok(value) => {
                    endpoint.record_success(attempt_started.elapsed().as_millis() as u64);
                    return LlmCall {
                        result: Ok(value),
                        provider: "openai".to_string(),
                        model,
                        endpoint: endpoint_name,
                    };
                }
                Err(error) => {
                    let latency = attempt_started.elapsed().as_millis() as u64;
                    endpoint.record_failure(
                        latency,
                        self.failure_threshold,
                        self.cooldown,
                        now_ms(),
                    );
                    tracing::warn!(
                        endpoint = %endpoint.name,
                        model = %endpoint.model,
                        error = %error,
                        "LLM endpoint failed; falling through to the next one"
                    );
                    last_error = Some(error);
                }
            }
        }

        let last = last_error
            .map(|e| e.to_string())
            .unwrap_or_else(|| "no endpoint was tried".to_string());
        LlmCall {
            provider: "openai".to_string(),
            model,
            endpoint: endpoint_name,
            result: Err(LlmError::ApiError(format!(
                "all {} LLM endpoint(s) failed after {}s; last error: {}",
                attempted,
                started.elapsed().as_secs(),
                last
            ))),
        }
    }
}

#[async_trait::async_trait]
impl LlmClient for PooledLlmClient {
    async fn classify_waste_traced(&self, image_data: &[u8], prompt: &str) -> LlmCall {
        self.dispatch(image_data, prompt).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::llm::ClassificationResponse;

    struct AlwaysFails;

    #[async_trait::async_trait]
    impl LlmClient for AlwaysFails {
        async fn classify_waste_traced(&self, _image: &[u8], _prompt: &str) -> LlmCall {
            LlmCall {
                result: Err(LlmError::NetworkError("boom".to_string())),
                provider: "test".into(),
                model: "test".into(),
                endpoint: None,
            }
        }
    }

    struct AlwaysSucceeds;

    #[async_trait::async_trait]
    impl LlmClient for AlwaysSucceeds {
        async fn classify_waste_traced(&self, _image: &[u8], _prompt: &str) -> LlmCall {
            LlmCall {
                result: Ok(ClassificationResponse {
                    results: Vec::new(),
                    raw_text: String::new(),
                }),
                provider: "test".into(),
                model: "test".into(),
                endpoint: None,
            }
        }
    }

    fn endpoint(name: &str, weight: u32, client: Arc<dyn LlmClient>) -> Arc<Endpoint> {
        Arc::new(Endpoint {
            name: name.to_string(),
            model: format!("{}-model", name),
            client,
            weight,
            enabled: AtomicBool::new(true),
            consecutive_failures: AtomicU32::new(0),
            open_until_ms: AtomicU64::new(0),
            requests: AtomicU64::new(0),
            errors: AtomicU64::new(0),
            latency_sum_ms: AtomicU64::new(0),
            last_latency_ms: AtomicU64::new(0),
        })
    }

    fn pool(endpoints: Vec<Arc<Endpoint>>, strategy: PoolStrategy) -> PooledLlmClient {
        let len = endpoints.len();
        PooledLlmClient {
            endpoints,
            strategy,
            cursor: AtomicUsize::new(0),
            weighted_state: Mutex::new(vec![0; len]),
            failure_threshold: DEFAULT_FAILURE_THRESHOLD,
            cooldown: Duration::from_secs(DEFAULT_COOLDOWN_SECS),
            budget: Duration::from_secs(DEFAULT_BUDGET_SECS),
            manual_selection: AtomicBool::new(false),
            settings_path: None,
        }
    }

    #[test]
    fn credential_references_fail_closed_without_disclosing_values() {
        assert!(
            resolve_key_with("", |_| panic!("keyless must not look up a key"))
                .unwrap()
                .is_none()
        );
        for missing in [None, Some(String::new()), Some("  ".to_string())] {
            let error = resolve_key_with("CLOUD_KEY", |_| missing).unwrap_err();
            assert!(!error.to_string().contains("CLOUD_KEY"));
        }
        assert_eq!(
            resolve_key_with("CLOUD_KEY", |_| Some("fixture-value".into())).unwrap(),
            Some("fixture-value".into())
        );
        for invalid in ["raw-key-value", "9INVALID", "Bearer token", "a\nb"] {
            assert!(
                resolve_key_with(invalid, |_| panic!("invalid name must not be looked up"))
                    .is_err()
            );
        }
    }

    #[tokio::test]
    async fn weighted_pick_follows_weights() {
        let client: Arc<dyn LlmClient> = Arc::new(AlwaysSucceeds);
        let p = pool(
            vec![endpoint("a", 3, client.clone()), endpoint("b", 1, client)],
            PoolStrategy::Weighted,
        );

        let mut counts = std::collections::HashMap::new();
        for _ in 0..40 {
            let first = p.candidates()[0];
            *counts.entry(p.endpoints[first].name.clone()).or_insert(0) += 1;
        }

        let a = *counts.get("a").unwrap_or(&0);
        let b = *counts.get("b").unwrap_or(&0);
        assert_eq!(a + b, 40);
        assert!(
            (a as f64 / b as f64 - 3.0).abs() < 0.4,
            "expected a 3:1 split, got {a}:{b}"
        );
    }

    #[tokio::test]
    async fn round_robin_rotates() {
        let client: Arc<dyn LlmClient> = Arc::new(AlwaysSucceeds);
        let p = pool(
            vec![
                endpoint("a", 1, client.clone()),
                endpoint("b", 1, client.clone()),
                endpoint("c", 1, client),
            ],
            PoolStrategy::RoundRobin,
        );

        let firsts: Vec<String> = (0..6)
            .map(|_| {
                let first = p.candidates()[0];
                p.endpoints[first].name.clone()
            })
            .collect();

        assert_eq!(firsts, vec!["a", "b", "c", "a", "b", "c"]);
    }

    #[tokio::test]
    async fn failure_opens_the_circuit_and_deprioritises() {
        let healthy: Arc<dyn LlmClient> = Arc::new(AlwaysSucceeds);
        let broken: Arc<dyn LlmClient> = Arc::new(AlwaysFails);
        let p = pool(
            vec![
                endpoint("broken", 1, broken.clone()),
                endpoint("healthy", 1, healthy),
            ],
            PoolStrategy::RoundRobin,
        );

        // Every call must succeed: the failing endpoint is skipped and the
        // healthy one answers.
        for _ in 0..5 {
            let result = p.classify_waste(&[], "prompt").await;
            assert!(
                result.is_ok(),
                "pool should fall through to a healthy endpoint"
            );
        }

        let stats = p.stats();
        let broken_stats = stats.endpoints.iter().find(|e| e.name == "broken").unwrap();
        assert!(broken_stats.errors >= DEFAULT_FAILURE_THRESHOLD as u64);
        assert!(
            !broken_stats.available,
            "circuit should be open after repeated failures"
        );

        // A cooling endpoint is tried last.
        let order = p.candidates();
        assert_eq!(p.endpoints[order[0]].name, "healthy");
    }

    #[tokio::test]
    async fn least_latency_avoids_an_endpoint_that_failed() {
        let healthy: Arc<dyn LlmClient> = Arc::new(AlwaysSucceeds);
        let broken: Arc<dyn LlmClient> = Arc::new(AlwaysFails);
        let p = pool(
            vec![
                endpoint("broken", 1, broken),
                endpoint("healthy", 1, healthy),
            ],
            PoolStrategy::LeastLatency,
        );

        // Both start at 0 ms, so the first pick is whichever comes first.
        assert_eq!(p.endpoints[p.candidates()[0]].name, "broken");

        // The failed attempt must leave a real latency behind, otherwise the
        // broken endpoint would keep its 0 ms and stay "fastest" forever.
        let _ = p.classify_waste(&[], "prompt").await;
        let broken_state = p.endpoints.iter().find(|e| e.name == "broken").unwrap();
        assert!(broken_state.last_latency_ms.load(Ordering::Relaxed) > 0);
        assert_eq!(p.endpoints[p.candidates()[0]].name, "healthy");
    }

    #[tokio::test]
    async fn all_endpoints_failing_returns_the_last_error() {
        let broken: Arc<dyn LlmClient> = Arc::new(AlwaysFails);
        let p = pool(
            vec![endpoint("a", 1, broken.clone()), endpoint("b", 1, broken)],
            PoolStrategy::RoundRobin,
        );

        let error = p.classify_waste(&[], "prompt").await.unwrap_err();
        // The caller sees one message that names every endpoint and keeps the
        // underlying reason, instead of a bare "timeout".
        assert!(matches!(error, LlmError::ApiError(_)));
        let message = error.to_string();
        assert!(
            message.contains("all 2 LLM endpoint(s) failed"),
            "{message}"
        );
        assert!(message.contains("boom"), "{message}");
        assert_eq!(p.stats().endpoints.iter().map(|e| e.errors).sum::<u64>(), 2);
    }

    #[tokio::test]
    async fn selection_restricts_candidates_immediately() {
        let client: Arc<dyn LlmClient> = Arc::new(AlwaysSucceeds);
        let p = pool(
            vec![
                endpoint("a", 1, client.clone()),
                endpoint("b", 1, client.clone()),
                endpoint("c", 1, client),
            ],
            PoolStrategy::RoundRobin,
        );

        p.set_selection(&["c".to_string()]).unwrap();

        // Every pick, for every strategy, must now be the pinned endpoint.
        for _ in 0..5 {
            let candidates = p.candidates();
            assert_eq!(candidates.len(), 1);
            assert_eq!(p.endpoints[candidates[0]].name, "c");
        }
        assert_eq!(p.enabled_names(), vec!["c"]);
        assert!(p.stats().manual);
        assert!(p.classify_waste(&[], "prompt").await.is_ok());
    }

    #[tokio::test]
    async fn empty_selection_restores_every_endpoint() {
        let client: Arc<dyn LlmClient> = Arc::new(AlwaysSucceeds);
        let p = pool(
            vec![endpoint("a", 1, client.clone()), endpoint("b", 1, client)],
            PoolStrategy::RoundRobin,
        );

        p.set_selection(&["a".to_string()]).unwrap();
        assert_eq!(p.candidates().len(), 1);

        p.set_selection(&[]).unwrap();
        assert_eq!(p.candidates().len(), 2);
        assert!(!p.stats().manual);
    }

    #[tokio::test]
    async fn selection_rejects_unknown_names_without_changing_anything() {
        let client: Arc<dyn LlmClient> = Arc::new(AlwaysSucceeds);
        let p = pool(
            vec![endpoint("a", 1, client.clone()), endpoint("b", 1, client)],
            PoolStrategy::RoundRobin,
        );

        assert!(p.set_selection(&["ep9".to_string()]).is_err());
        assert_eq!(p.enabled_names(), vec!["a", "b"]);
        assert!(!p.stats().manual);
    }

    #[tokio::test]
    async fn selection_is_persisted_and_reloaded() {
        let client: Arc<dyn LlmClient> = Arc::new(AlwaysSucceeds);
        let path = std::env::temp_dir().join(format!(
            "ecoright-pool-selection-{}.json",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);

        let mut p = pool(
            vec![endpoint("a", 1, client.clone()), endpoint("b", 1, client)],
            PoolStrategy::RoundRobin,
        );
        p.settings_path = Some(path.clone());

        p.set_selection(&["b".to_string()]).unwrap();
        assert_eq!(load_selection(&path), Some(vec!["b".to_string()]));

        // Resetting writes an empty list, which means "every endpoint".
        p.set_selection(&[]).unwrap();
        assert_eq!(load_selection(&path), Some(Vec::new()));

        let _ = std::fs::remove_file(&path);
    }
}

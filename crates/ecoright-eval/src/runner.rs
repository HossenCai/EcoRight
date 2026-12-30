use crate::models::*;
use anyhow::Result;
use futures::future::join_all;
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::Semaphore;
use tokio::time::{sleep, Duration};

/// Evaluation runner configuration
#[derive(Debug, Clone)]
pub struct RunnerConfig {
    pub concurrency: usize,
    pub timeout_ms: u64,
    pub max_retries: u32,
    pub delay_ms: u64,
}

impl Default for RunnerConfig {
    fn default() -> Self {
        Self {
            concurrency: 5,
            timeout_ms: 60000,
            max_retries: 3,
            delay_ms: 500,
        }
    }
}

/// Trait for classification client
#[async_trait::async_trait]
pub trait ClassificationClient: Send + Sync {
    async fn classify(&self, image_path: &std::path::Path)
        -> Result<(String, String, f32), String>;
}

/// Evaluation runner
pub struct EvaluationRunner {
    config: RunnerConfig,
    client: Arc<dyn ClassificationClient>,
}

impl EvaluationRunner {
    pub fn new(client: Arc<dyn ClassificationClient>) -> Self {
        Self {
            config: RunnerConfig::default(),
            client,
        }
    }

    pub fn with_config(mut self, config: RunnerConfig) -> Self {
        self.config = config;
        self
    }

    /// Run evaluation on all test cases
    pub async fn run(&self, test_cases: Vec<TestCase>) -> Vec<TestResult> {
        let semaphore = Arc::new(Semaphore::new(self.config.concurrency));
        let mut handles = Vec::new();

        for test_case in test_cases {
            let semaphore = semaphore.clone();
            let client = self.client.clone();
            let config = self.config.clone();

            let handle = tokio::spawn(async move {
                let _permit = semaphore.acquire().await.unwrap();

                // Add delay between requests to avoid rate limiting
                sleep(Duration::from_millis(config.delay_ms)).await;

                Self::evaluate_single(client, test_case, config).await
            });

            handles.push(handle);
        }

        let results = join_all(handles).await;
        results.into_iter().filter_map(|r| r.ok()).collect()
    }

    /// Evaluate a single test case
    async fn evaluate_single(
        client: Arc<dyn ClassificationClient>,
        test_case: TestCase,
        config: RunnerConfig,
    ) -> TestResult {
        let mut result = TestResult::new(&test_case);
        let start_time = Instant::now();

        // Try with retries
        let mut last_error = None;

        for attempt in 0..config.max_retries {
            match tokio::time::timeout(
                Duration::from_millis(config.timeout_ms),
                client.classify(&test_case.image_path),
            )
            .await
            {
                Ok(Ok((category, bin, confidence))) => {
                    result.predicted_category = category;
                    result.predicted_bin = bin;
                    result.confidence = confidence;
                    result.processing_time_ms = start_time.elapsed().as_millis() as u64;
                    result.calculate_correctness();
                    return result;
                }
                Ok(Err(e)) => {
                    last_error = Some(e);
                    if attempt < config.max_retries - 1 {
                        tracing::warn!(
                            "Classification failed for {} (attempt {}/{}), retrying...",
                            test_case.id,
                            attempt + 1,
                            config.max_retries
                        );
                        sleep(Duration::from_millis(1000 * (attempt + 1) as u64)).await;
                    }
                }
                Err(_) => {
                    last_error = Some("Request timeout".to_string());
                    break;
                }
            }
        }

        // All retries failed
        result.error = Some(last_error.unwrap_or_else(|| "Unknown error".to_string()));
        result.processing_time_ms = start_time.elapsed().as_millis() as u64;
        result
    }

    /// Run a subset of test cases
    pub async fn run_subset(&self, test_cases: Vec<TestCase>, limit: usize) -> Vec<TestResult> {
        let limited: Vec<_> = test_cases.into_iter().take(limit).collect();
        self.run(limited).await
    }

    /// Run test cases filtered by category
    pub async fn run_by_category(
        &self,
        test_cases: Vec<TestCase>,
        category: &str,
    ) -> Vec<TestResult> {
        let filtered: Vec<_> = test_cases
            .into_iter()
            .filter(|tc| tc.expected_category.to_lowercase() == category.to_lowercase())
            .collect();
        self.run(filtered).await
    }
}

/// Progress tracker for long-running evaluations
pub struct ProgressTracker {
    total: usize,
    completed: std::sync::atomic::AtomicUsize,
}

impl ProgressTracker {
    pub fn new(total: usize) -> Self {
        Self {
            total,
            completed: std::sync::atomic::AtomicUsize::new(0),
        }
    }

    pub fn increment(&self) {
        self.completed
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }

    pub fn progress(&self) -> (usize, usize, f64) {
        let completed = self.completed.load(std::sync::atomic::Ordering::SeqCst);
        let percentage = if self.total > 0 {
            (completed as f64 / self.total as f64) * 100.0
        } else {
            0.0
        };
        (completed, self.total, percentage)
    }

    pub fn is_complete(&self) -> bool {
        self.completed.load(std::sync::atomic::Ordering::SeqCst) >= self.total
    }
}

/// Calculate accuracy metrics by category
pub fn accuracy_by_category(results: &[TestResult]) -> Vec<(String, f64, usize)> {
    use std::collections::HashMap;

    let mut by_category: HashMap<String, (usize, usize)> = HashMap::new();

    for result in results {
        if result.error.is_none() {
            let entry = by_category
                .entry(result.expected_category.clone())
                .or_insert((0, 0));
            entry.0 += 1;
            if result.is_correct {
                entry.1 += 1;
            }
        }
    }

    let mut metrics: Vec<_> = by_category
        .into_iter()
        .map(|(category, (total, correct))| {
            let accuracy = if total > 0 {
                (correct as f64 / total as f64) * 100.0
            } else {
                0.0
            };
            (category, accuracy, total)
        })
        .collect();

    metrics.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    metrics
}

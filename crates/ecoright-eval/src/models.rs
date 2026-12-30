use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Test case for evaluation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestCase {
    pub id: String,
    pub image_path: PathBuf,
    pub item_name: String,
    pub item_name_zh: String,
    pub expected_category: String,
    pub expected_bin: String,
    pub condition: Option<String>,
    pub description: Option<String>,
}

/// Evaluation result for a single test case
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestResult {
    pub test_case_id: String,
    pub item_name: String,
    pub predicted_category: String,
    pub predicted_bin: String,
    pub expected_category: String,
    pub expected_bin: String,
    pub confidence: f32,
    pub is_correct: bool,
    pub processing_time_ms: u64,
    pub error: Option<String>,
}

/// Summary of evaluation results
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluationSummary {
    pub total_tests: usize,
    pub correct_predictions: usize,
    pub accuracy: f64,
    pub avg_processing_time_ms: f64,
    pub min_processing_time_ms: u64,
    pub max_processing_time_ms: u64,
    pub p95_latency_ms: f64,
    pub p99_latency_ms: f64,
    pub error_count: usize,
    pub timeout_count: usize,
}

/// Complete evaluation report
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluationReport {
    pub timestamp: String,
    pub summary: EvaluationSummary,
    pub results: Vec<TestResult>,
    pub error_details: Vec<TestResult>,
}

impl TestCase {
    pub fn new(
        id: impl Into<String>,
        image_path: impl Into<PathBuf>,
        item_name: impl Into<String>,
        expected_category: impl Into<String>,
        expected_bin: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            image_path: image_path.into(),
            item_name: item_name.into(),
            item_name_zh: String::new(),
            expected_category: expected_category.into(),
            expected_bin: expected_bin.into(),
            condition: None,
            description: None,
        }
    }
}

impl TestResult {
    pub fn new(test_case: &TestCase) -> Self {
        Self {
            test_case_id: test_case.id.clone(),
            item_name: test_case.item_name.clone(),
            predicted_category: String::new(),
            predicted_bin: String::new(),
            expected_category: test_case.expected_category.clone(),
            expected_bin: test_case.expected_bin.clone(),
            confidence: 0.0,
            is_correct: false,
            processing_time_ms: 0,
            error: None,
        }
    }

    pub fn calculate_correctness(&mut self) {
        self.is_correct =
            self.predicted_category.to_lowercase() == self.expected_category.to_lowercase();
    }
}

impl EvaluationSummary {
    pub fn from_results(results: &[TestResult]) -> Self {
        if results.is_empty() {
            return Self {
                total_tests: 0,
                correct_predictions: 0,
                accuracy: 0.0,
                avg_processing_time_ms: 0.0,
                min_processing_time_ms: 0,
                max_processing_time_ms: 0,
                p95_latency_ms: 0.0,
                p99_latency_ms: 0.0,
                error_count: 0,
                timeout_count: 0,
            };
        }

        let total_tests = results.len();
        let correct_predictions = results.iter().filter(|r| r.is_correct).count();
        let accuracy = correct_predictions as f64 / total_tests as f64 * 100.0;

        let processing_times: Vec<u64> = results
            .iter()
            .filter(|r| r.error.is_none())
            .map(|r| r.processing_time_ms)
            .collect();

        let avg_time = if !processing_times.is_empty() {
            processing_times.iter().sum::<u64>() as f64 / processing_times.len() as f64
        } else {
            0.0
        };

        let min_time = processing_times.iter().min().copied().unwrap_or(0);
        let max_time = processing_times.iter().max().copied().unwrap_or(0);

        let mut sorted_times = processing_times.clone();
        sorted_times.sort();

        let p95_idx = (sorted_times.len() as f64 * 0.95) as usize;
        let p99_idx = (sorted_times.len() as f64 * 0.99) as usize;

        let p95 = sorted_times
            .get(p95_idx.min(sorted_times.len() - 1))
            .copied()
            .unwrap_or(0) as f64;
        let p99 = sorted_times
            .get(p99_idx.min(sorted_times.len() - 1))
            .copied()
            .unwrap_or(0) as f64;

        let error_count = results.iter().filter(|r| r.error.is_some()).count();
        let timeout_count = results
            .iter()
            .filter(|r| r.error.as_ref().map_or(false, |e| e.contains("timeout")))
            .count();

        Self {
            total_tests,
            correct_predictions,
            accuracy,
            avg_processing_time_ms: avg_time,
            min_processing_time_ms: min_time,
            max_processing_time_ms: max_time,
            p95_latency_ms: p95,
            p99_latency_ms: p99,
            error_count,
            timeout_count,
        }
    }
}

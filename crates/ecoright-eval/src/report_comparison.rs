use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Comparison between two evaluation reports
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReportComparison {
    pub baseline_report: String,
    pub current_report: String,
    pub comparison: ComparisonMetrics,
    pub improvements: Vec<String>,
    pub regressions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComparisonMetrics {
    pub accuracy_delta: f32,   // Change in accuracy
    pub latency_delta: f32,    // Change in latency (negative is better)
    pub error_rate_delta: f32, // Change in error rate (negative is better)
    pub confidence_delta: f32, // Change in confidence
    pub items_improved: u32,
    pub items_regressed: u32,
    pub items_unchanged: u32,
}

impl ReportComparison {
    pub fn compare(baseline: &EvaluationReport, current: &EvaluationReport) -> Self {
        let accuracy_delta = current.metrics.accuracy - baseline.metrics.accuracy;
        let latency_delta = current.metrics.avg_latency_ms - baseline.metrics.avg_latency_ms;
        let error_rate_delta = current.metrics.error_rate - baseline.metrics.error_rate;
        let confidence_delta = current.metrics.avg_confidence - baseline.metrics.avg_confidence;

        // Compare individual results
        let mut items_improved = 0;
        let mut items_regressed = 0;
        let mut items_unchanged = 0;
        let mut improvements = Vec::new();
        let mut regressions = Vec::new();

        let baseline_results: HashMap<String, &EvaluationResult> = baseline
            .results
            .iter()
            .map(|r| (r.image_path.clone(), r))
            .collect();

        for current_result in &current.results {
            if let Some(baseline_result) = baseline_results.get(&current_result.image_path) {
                // Check if accuracy improved
                if current_result.correct && !baseline_result.correct {
                    items_improved += 1;
                    improvements.push(format!(
                        "✓ {}: Now correctly classified as {}",
                        current_result.image_path, current_result.predicted_category
                    ));
                } else if !current_result.correct && baseline_result.correct {
                    items_regressed += 1;
                    regressions.push(format!(
                        "✗ {}: Was {} ({:.0}%), now {} ({:.0}%)",
                        current_result.image_path,
                        baseline_result.predicted_category,
                        baseline_result.confidence * 100.0,
                        current_result.predicted_category,
                        current_result.confidence * 100.0
                    ));
                } else {
                    items_unchanged += 1;
                }
            }
        }

        Self {
            baseline_report: baseline.run_id.clone(),
            current_report: current.run_id.clone(),
            comparison: ComparisonMetrics {
                accuracy_delta,
                latency_delta,
                error_rate_delta,
                confidence_delta,
                items_improved,
                items_regressed,
                items_unchanged,
            },
            improvements,
            regressions,
        }
    }

    pub fn summary(&self) -> String {
        let mut summary = String::new();
        summary.push_str(&format!(
            "Report Comparison: {} vs {}\n",
            self.baseline_report, self.current_report
        ));
        summary.push_str(&format!("\n📊 Metrics Changes:\n"));
        summary.push_str(&format!(
            "  Accuracy: {:+.2}% {}\n",
            self.comparison.accuracy_delta * 100.0,
            if self.comparison.accuracy_delta > 0.0 {
                "📈"
            } else if self.comparison.accuracy_delta < 0.0 {
                "📉"
            } else {
                "➡️"
            }
        ));
        summary.push_str(&format!(
            "  Latency: {:+.0}ms {}\n",
            self.comparison.latency_delta,
            if self.comparison.latency_delta < 0.0 {
                "🚀"
            } else if self.comparison.latency_delta > 0.0 {
                "🐌"
            } else {
                "➡️"
            }
        ));
        summary.push_str(&format!(
            "  Error Rate: {:+.2}% {}\n",
            self.comparison.error_rate_delta * 100.0,
            if self.comparison.error_rate_delta < 0.0 {
                "✅"
            } else if self.comparison.error_rate_delta > 0.0 {
                "⚠️"
            } else {
                "➡️"
            }
        ));
        summary.push_str(&format!("\n📈 Improvements: {}\n", self.improvements.len()));
        summary.push_str(&format!("📉 Regressions: {}\n", self.regressions.len()));
        summary.push_str(&format!(
            "➡️ Unchanged: {}\n",
            self.comparison.items_unchanged
        ));

        summary
    }
}

use crate::models::EvaluationReport;
use crate::models::EvaluationResult;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_comparison_summary() {
        // Create test reports
        let baseline = EvaluationReport {
            run_id: "run-001".to_string(),
            timestamp: "2026-01-01T00:00:00Z".to_string(),
            model: "test-model".to_string(),
            total_samples: 10,
            metrics: crate::models::Metrics {
                accuracy: 0.8,
                error_rate: 0.1,
                timeout_rate: 0.05,
                avg_latency_ms: 1000.0,
                p95_latency_ms: 2000.0,
                p99_latency_ms: 3000.0,
                avg_confidence: 0.9,
            },
            results: vec![],
        };

        let current = EvaluationReport {
            run_id: "run-002".to_string(),
            timestamp: "2026-01-02T00:00:00Z".to_string(),
            model: "test-model".to_string(),
            total_samples: 10,
            metrics: crate::models::Metrics {
                accuracy: 0.85,
                error_rate: 0.08,
                timeout_rate: 0.05,
                avg_latency_ms: 900.0,
                p95_latency_ms: 1800.0,
                p99_latency_ms: 2700.0,
                avg_confidence: 0.92,
            },
            results: vec![],
        };

        let comparison = ReportComparison::compare(&baseline, &current);

        assert_eq!(comparison.comparison.accuracy_delta, 0.05);
        assert_eq!(comparison.comparison.latency_delta, -100.0);
        assert_eq!(comparison.comparison.error_rate_delta, -0.02);
    }
}

use crate::models::*;
use anyhow::Result;
use chrono::Local;
use std::fs;
use std::path::Path;

/// Report generator
pub struct ReportGenerator;

impl ReportGenerator {
    /// Generate JSON report
    pub fn generate_json(results: &[TestResult], output_path: &Path) -> Result<String> {
        let summary = EvaluationSummary::from_results(results);

        let report = EvaluationReport {
            timestamp: Local::now().to_rfc3339(),
            summary,
            results: results.to_vec(),
            error_details: results
                .iter()
                .filter(|r| r.error.is_some())
                .cloned()
                .collect(),
        };

        let json = serde_json::to_string_pretty(&report)?;
        fs::write(output_path, &json)?;

        Ok(json)
    }

    /// Generate HTML report with charts
    pub fn generate_html(results: &[TestResult], output_path: &Path) -> Result<String> {
        let summary = EvaluationSummary::from_results(results);
        let by_category = crate::runner::accuracy_by_category(results);

        let html = format!(
            r#"<!DOCTYPE html>
<html>
<head>
    <meta charset="UTF-8">
    <title>EcoRight Evaluation Report</title>
    <style>
        body {{
            font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif;
            margin: 0;
            padding: 20px;
            background: #f5f5f5;
        }}
        .container {{
            max-width: 1200px;
            margin: 0 auto;
            background: white;
            padding: 30px;
            border-radius: 10px;
            box-shadow: 0 2px 10px rgba(0,0,0,0.1);
        }}
        h1 {{
            color: #333;
            border-bottom: 3px solid #667eea;
            padding-bottom: 10px;
        }}
        .summary {{
            display: grid;
            grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
            gap: 20px;
            margin: 30px 0;
        }}
        .metric-card {{
            background: #f8f9fa;
            padding: 20px;
            border-radius: 8px;
            text-align: center;
        }}
        .metric-value {{
            font-size: 2rem;
            font-weight: bold;
            color: #667eea;
        }}
        .metric-label {{
            color: #666;
            margin-top: 5px;
        }}
        .chart-container {{
            margin: 30px 0;
            padding: 20px;
            background: #f8f9fa;
            border-radius: 8px;
        }}
        .accuracy-bar {{
            display: flex;
            align-items: center;
            margin: 10px 0;
        }}
        .accuracy-label {{
            width: 150px;
            font-weight: 500;
        }}
        .accuracy-progress {{
            flex: 1;
            height: 25px;
            background: #e0e0e0;
            border-radius: 12px;
            overflow: hidden;
            margin: 0 15px;
        }}
        .accuracy-fill {{
            height: 100%;
            background: linear-gradient(90deg, #667eea, #764ba2);
            border-radius: 12px;
            transition: width 0.5s ease;
        }}
        .accuracy-value {{
            width: 60px;
            text-align: right;
            font-weight: bold;
        }}
        table {{
            width: 100%;
            border-collapse: collapse;
            margin: 20px 0;
        }}
        th, td {{
            padding: 12px;
            text-align: left;
            border-bottom: 1px solid #e0e0e0;
        }}
        th {{
            background: #667eea;
            color: white;
        }}
        .correct {{
            color: #4CAF50;
            font-weight: bold;
        }}
        .incorrect {{
            color: #f44336;
            font-weight: bold;
        }}
        .error {{
            color: #ff9800;
        }}
        .timestamp {{
            color: #999;
            font-size: 0.9rem;
            margin-top: 20px;
        }}
    </style>
</head>
<body>
    <div class="container">
        <h1>EcoRight Evaluation Report</h1>
        <div class="timestamp">Generated: {}</div>

        <div class="summary">
            <div class="metric-card">
                <div class="metric-value">{:.1}%</div>
                <div class="metric-label">Overall Accuracy</div>
            </div>
            <div class="metric-card">
                <div class="metric-value">{}</div>
                <div class="metric-label">Total Tests</div>
            </div>
            <div class="metric-card">
                <div class="metric-value">{}</div>
                <div class="metric-label">Correct</div>
            </div>
            <div class="metric-card">
                <div class="metric-value">{:.0}ms</div>
                <div class="metric-label">Avg Latency</div>
            </div>
            <div class="metric-card">
                <div class="metric-value">{}</div>
                <div class="metric-label">Errors</div>
            </div>
        </div>

        <div class="chart-container">
            <h2>Accuracy by Category</h2>
            {}
        </div>

        <h2>Latency Distribution</h2>
        <div class="summary">
            <div class="metric-card">
                <div class="metric-value">{}ms</div>
                <div class="metric-label">Min</div>
            </div>
            <div class="metric-card">
                <div class="metric-value">{}ms</div>
                <div class="metric-label">Max</div>
            </div>
            <div class="metric-card">
                <div class="metric-value">{:.0}ms</div>
                <div class="metric-label">P95</div>
            </div>
            <div class="metric-card">
                <div class="metric-value">{:.0}ms</div>
                <div class="metric-label">P99</div>
            </div>
        </div>

        <h2>Detailed Results</h2>
        <table>
            <thead>
                <tr>
                    <th>Item</th>
                    <th>Expected</th>
                    <th>Predicted</th>
                    <th>Confidence</th>
                    <th>Status</th>
                    <th>Time (ms)</th>
                </tr>
            </thead>
            <tbody>
                {}
            </tbody>
        </table>
    </div>
</body>
</html>"#,
            Local::now().format("%Y-%m-%d %H:%M:%S"),
            summary.accuracy,
            summary.total_tests,
            summary.correct_predictions,
            summary.avg_processing_time_ms,
            summary.error_count,
            Self::generate_category_bars(&by_category),
            summary.min_processing_time_ms,
            summary.max_processing_time_ms,
            summary.p95_latency_ms,
            summary.p99_latency_ms,
            Self::generate_results_table(results)
        );

        fs::write(output_path, &html)?;
        Ok(html)
    }

    /// Generate Markdown report
    pub fn generate_markdown(results: &[TestResult], output_path: &Path) -> Result<String> {
        let summary = EvaluationSummary::from_results(results);
        let by_category = crate::runner::accuracy_by_category(results);

        let mut markdown = String::new();

        // Header
        markdown.push_str("# EcoRight Evaluation Report\n\n");
        markdown.push_str(&format!(
            "**Generated:** {}\n\n",
            Local::now().format("%Y-%m-%d %H:%M:%S")
        ));

        // Summary
        markdown.push_str("## Summary\n\n");
        markdown.push_str(&format!("- **Total Tests:** {}\n", summary.total_tests));
        markdown.push_str(&format!("- **Accuracy:** {:.1}%\n", summary.accuracy));
        markdown.push_str(&format!("- **Correct:** {}\n", summary.correct_predictions));
        markdown.push_str(&format!("- **Errors:** {}\n", summary.error_count));
        markdown.push_str(&format!(
            "- **Avg Latency:** {:.0}ms\n\n",
            summary.avg_processing_time_ms
        ));

        // Accuracy by category
        markdown.push_str("## Accuracy by Category\n\n");
        markdown.push_str("| Category | Accuracy | Tests |\n");
        markdown.push_str("|----------|----------|-------|\n");
        for (category, accuracy, count) in by_category {
            markdown.push_str(&format!(
                "| {} | {:.1}% | {} |\n",
                category, accuracy, count
            ));
        }
        markdown.push('\n');

        // Detailed results
        markdown.push_str("## Detailed Results\n\n");
        markdown.push_str("| Item | Expected | Predicted | Confidence | Correct |\n");
        markdown.push_str("|------|----------|-----------|------------|----------|\n");
        for result in results {
            let status = if result.error.is_some() {
                "ERROR"
            } else if result.is_correct {
                "✓"
            } else {
                "✗"
            };
            markdown.push_str(&format!(
                "| {} | {} | {} | {:.0}% | {} |\n",
                result.item_name,
                result.expected_category,
                if result.error.is_some() {
                    "N/A"
                } else {
                    &result.predicted_category
                },
                result.confidence * 100.0,
                status
            ));
        }

        fs::write(output_path, &markdown)?;
        Ok(markdown)
    }

    fn generate_category_bars(by_category: &[(String, f64, usize)]) -> String {
        by_category
            .iter()
            .map(|(category, accuracy, count)| {
                format!(
                    r#"<div class="accuracy-bar">
    <div class="accuracy-label">{} ({})</div>
    <div class="accuracy-progress">
        <div class="accuracy-fill" style="width: {}%"></div>
    </div>
    <div class="accuracy-value">{:.1}%</div>
</div>"#,
                    category, count, accuracy, accuracy
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn generate_results_table(results: &[TestResult]) -> String {
        results.iter()
            .map(|result| {
                let (status_class, status_text) = if result.error.is_some() {
                    ("error", "ERROR")
                } else if result.is_correct {
                    ("correct", "✓")
                } else {
                    ("incorrect", "✗")
                };

                format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td>{:.0}%</td><td class='{}'>{}</td><td>{}</td></tr>",
                    result.item_name,
                    result.expected_category,
                    if result.error.is_some() {
                        format!("Error: {}", result.error.as_ref().unwrap())
                    } else {
                        result.predicted_category.clone()
                    },
                    result.confidence * 100.0,
                    status_class,
                    status_text,
                    result.processing_time_ms
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

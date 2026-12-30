use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::sync::Arc;

use ecoright_eval::{
    api_client::{check_api_available, EcoRightApiClient},
    loader::{load_test_cases, validate_test_cases},
    reporter::ReportGenerator,
    runner::{EvaluationRunner, RunnerConfig},
};

/// EcoRight Evaluation System CLI
#[derive(Parser)]
#[command(name = "ecoright-eval")]
#[command(about = "AI waste classification evaluation system")]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Run evaluation on test cases
    Run {
        /// Path to test cases directory
        #[arg(short, long, default_value = "test-cases")]
        test_dir: PathBuf,

        /// Output directory for reports
        #[arg(short, long, default_value = "reports")]
        output: PathBuf,

        /// API endpoint URL
        #[arg(short, long, default_value = "http://localhost:3006")]
        api_url: String,

        /// Number of concurrent requests
        #[arg(short, long, default_value = "5")]
        concurrency: usize,

        /// Maximum tests to run
        #[arg(short, long)]
        limit: Option<usize>,

        /// Filter by category
        #[arg(short = 'C', long)]
        category: Option<String>,

        /// Output format (json, html, markdown, all)
        #[arg(short, long, default_value = "all")]
        format: String,

        /// Request timeout in seconds
        #[arg(long, default_value = "60")]
        timeout: u64,

        /// Delay between requests in milliseconds
        #[arg(long, default_value = "100")]
        delay: u64,
    },

    /// Validate test cases
    Validate {
        /// Path to test cases directory
        #[arg(short, long, default_value = "test-cases")]
        test_dir: PathBuf,
    },

    /// List available test cases
    List {
        /// Path to test cases directory
        #[arg(short, long, default_value = "test-cases")]
        test_dir: PathBuf,
    },

    /// Check API availability
    Check {
        /// API endpoint URL
        #[arg(short, long, default_value = "http://localhost:3006")]
        api_url: String,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize tracing
    tracing_subscriber::fmt::init();

    let cli = Cli::parse();

    match cli.command {
        Commands::Run {
            test_dir,
            output,
            api_url,
            concurrency,
            limit,
            category,
            format,
            timeout,
            delay,
        } => {
            run_evaluation(
                test_dir,
                output,
                api_url,
                concurrency,
                limit,
                category,
                format,
                timeout,
                delay,
            )
            .await?;
        }

        Commands::Validate { test_dir } => {
            validate_command(test_dir).await?;
        }

        Commands::List { test_dir } => {
            list_command(test_dir).await?;
        }

        Commands::Check { api_url } => {
            check_command(&api_url).await?;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::{error::ErrorKind, CommandFactory};

    #[test]
    fn cli_definition_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn help_is_available_for_every_command() {
        for subcommand in [
            None,
            Some("run"),
            Some("validate"),
            Some("list"),
            Some("check"),
        ] {
            let mut args = vec!["ecoright-eval"];
            args.extend(subcommand);
            args.push("--help");
            let error = Cli::try_parse_from(args)
                .err()
                .expect("help should stop parsing");
            assert_eq!(error.kind(), ErrorKind::DisplayHelp, "{subcommand:?}");
        }
    }

    #[test]
    fn concurrency_and_category_parse_independently() {
        for options in [
            ["-c", "3", "-C", "Recyclable"],
            ["--concurrency", "3", "--category", "Recyclable"],
        ] {
            let cli = Cli::try_parse_from(["ecoright-eval", "run"].into_iter().chain(options))
                .expect("concurrency and category should be accepted together");
            match cli.command {
                Commands::Run {
                    concurrency,
                    category,
                    ..
                } => {
                    assert_eq!(concurrency, 3);
                    assert_eq!(category.as_deref(), Some("Recyclable"));
                }
                _ => panic!("expected run command"),
            }
        }
    }
}

async fn run_evaluation(
    test_dir: PathBuf,
    output: PathBuf,
    api_url: String,
    concurrency: usize,
    limit: Option<usize>,
    category: Option<String>,
    format: String,
    timeout: u64,
    delay: u64,
) -> Result<()> {
    println!("🧪 EcoRight Evaluation System");
    println!("==============================\n");

    // Check API availability
    print!("Checking API availability at {}... ", api_url);
    match check_api_available(&api_url).await {
        Ok(true) => println!("✓ Available"),
        Ok(false) => {
            println!("✗ Not responding");
            return Err(anyhow::anyhow!(
                "API server not available at {}. Please start the server first.",
                api_url
            ));
        }
        Err(e) => {
            println!("✗ Error: {}", e);
            return Err(anyhow::anyhow!("Failed to check API: {}", e));
        }
    }

    // Load test cases
    println!("\n📂 Loading test cases from {:?}...", test_dir);
    let mut test_cases = load_test_cases(&test_dir)
        .with_context(|| format!("Failed to load test cases from {:?}", test_dir))?;

    if test_cases.is_empty() {
        println!("⚠ No test cases found in {:?}", test_dir);
        return Ok(());
    }

    // Validate test cases
    let (valid_cases, errors) = validate_test_cases(&test_cases)?;
    if !errors.is_empty() {
        println!("⚠ Found {} invalid test cases:", errors.len());
        for error in &errors {
            println!("  - {}", error);
        }
    }
    test_cases = valid_cases;

    // Filter by category if specified
    if let Some(cat) = category {
        let filtered: Vec<_> = test_cases
            .into_iter()
            .filter(|tc| tc.expected_category.to_lowercase() == cat.to_lowercase())
            .collect();
        println!("📊 Filtered to {} '{}' test cases", filtered.len(), cat);
        test_cases = filtered;
    }

    // Apply limit if specified
    if let Some(lim) = limit {
        test_cases = test_cases.into_iter().take(lim).collect();
        println!("📊 Limited to {} test cases", test_cases.len());
    }

    println!("✓ Ready to evaluate {} test cases\n", test_cases.len());

    // Create API client
    let client = Arc::new(EcoRightApiClient::new(&api_url));

    // Configure runner
    let config = RunnerConfig {
        concurrency,
        timeout_ms: timeout * 1000,
        max_retries: 3,
        delay_ms: delay,
    };

    // Run evaluation
    println!(
        "🚀 Starting evaluation (concurrency={}, timeout={}s)...",
        concurrency, timeout
    );
    let start_time = std::time::Instant::now();

    let runner = EvaluationRunner::new(client).with_config(config);
    let results = runner.run(test_cases.clone()).await;

    let elapsed = start_time.elapsed();
    println!("✓ Evaluation completed in {:.2}s\n", elapsed.as_secs_f64());

    // Generate reports
    std::fs::create_dir_all(&output)
        .with_context(|| format!("Failed to create output directory: {:?}", output))?;

    let timestamp = chrono::Local::now().format("%Y%m%d_%H%M%S");
    let mut report_paths = vec![];

    match format.as_str() {
        "json" | "all" => {
            let json_path = output.join(format!("evaluation_{}.json", timestamp));
            ReportGenerator::generate_json(&results, &json_path)?;
            report_paths.push(("JSON", json_path));
        }
        _ => {}
    }

    match format.as_str() {
        "html" | "all" => {
            let html_path = output.join(format!("evaluation_{}.html", timestamp));
            ReportGenerator::generate_html(&results, &html_path)?;
            report_paths.push(("HTML", html_path));
        }
        _ => {}
    }

    match format.as_str() {
        "markdown" | "all" => {
            let md_path = output.join(format!("evaluation_{}.md", timestamp));
            ReportGenerator::generate_markdown(&results, &md_path)?;
            report_paths.push(("Markdown", md_path));
        }
        _ => {}
    }

    // Print summary
    let summary = ecoright_eval::models::EvaluationSummary::from_results(&results);

    println!("📊 Results Summary");
    println!("==================");
    println!("Total Tests:       {}", summary.total_tests);
    println!(
        "Correct:           {} ({:.1}%)",
        summary.correct_predictions, summary.accuracy
    );
    println!("Errors:            {}", summary.error_count);
    println!("Timeouts:          {}", summary.timeout_count);
    println!("Avg Latency:       {:.0}ms", summary.avg_processing_time_ms);
    println!(
        "Min/Max Latency:   {}ms / {}ms",
        summary.min_processing_time_ms, summary.max_processing_time_ms
    );
    println!(
        "P95/P99 Latency:   {:.0}ms / {:.0}ms\n",
        summary.p95_latency_ms, summary.p99_latency_ms
    );

    // Show reports
    println!("📄 Generated Reports:");
    for (format, path) in report_paths {
        println!("  ✓ {}: {:?}", format, path);
    }

    // Show category breakdown
    let by_category = ecoright_eval::runner::accuracy_by_category(&results);
    if !by_category.is_empty() {
        println!("\n📈 Accuracy by Category:");
        for (category, accuracy, count) in by_category {
            println!("  {}: {:.1}% ({} tests)", category, accuracy, count);
        }
    }

    // Show errors if any
    let errors: Vec<_> = results.iter().filter(|r| r.error.is_some()).collect();
    if !errors.is_empty() {
        println!("\n⚠ Errors ({}):", errors.len());
        for err in errors.iter().take(5) {
            println!("  - {}: {}", err.test_case_id, err.error.as_ref().unwrap());
        }
        if errors.len() > 5 {
            println!("  ... and {} more", errors.len() - 5);
        }
    }

    println!("\n✅ Evaluation complete!");

    Ok(())
}

async fn validate_command(test_dir: PathBuf) -> Result<()> {
    println!("🔍 Validating test cases in {:?}...\n", test_dir);

    let test_cases = load_test_cases(&test_dir)?;
    let (valid, errors) = validate_test_cases(&test_cases)?;

    println!("✓ Valid test cases: {}", valid.len());

    if !errors.is_empty() {
        println!("✗ Invalid test cases: {}", errors.len());
        println!("\nErrors:");
        for error in errors {
            println!("  - {}", error);
        }
    } else {
        println!("✓ All test cases are valid!");
    }

    Ok(())
}

async fn list_command(test_dir: PathBuf) -> Result<()> {
    println!("📋 Test cases in {:?}:\n", test_dir);

    let test_cases = load_test_cases(&test_dir)?;

    if test_cases.is_empty() {
        println!("  No test cases found.");
    } else {
        println!(
            "{:<20} {:<20} {:<15} {:<20}",
            "ID", "Item", "Category", "Expected Bin"
        );
        println!("{}", "-".repeat(80));

        for tc in &test_cases {
            println!(
                "{:<20} {:<20} {:<15} {:<20}",
                tc.id,
                tc.item_name.chars().take(18).collect::<String>(),
                tc.expected_category,
                tc.expected_bin
            );
        }

        println!("\nTotal: {} test cases", test_cases.len());
    }

    Ok(())
}

async fn check_command(api_url: &str) -> Result<()> {
    println!("🔍 Checking API at {}...", api_url);

    match check_api_available(api_url).await {
        Ok(true) => {
            println!("✓ API is available and responding");

            // Try to get rules
            let client = reqwest::Client::new();
            let url = format!("{}/api/rules/all", api_url);

            match client
                .get(&url)
                .timeout(std::time::Duration::from_secs(5))
                .send()
                .await
            {
                Ok(response) => {
                    if response.status().is_success() {
                        if let Ok(data) = response.json::<serde_json::Value>().await {
                            if let Some(count) = data.get("rules_count").and_then(|v| v.as_u64()) {
                                println!("✓ Loaded {} rules", count);
                            }
                        }
                    }
                }
                Err(_) => {}
            }
        }
        Ok(false) => {
            println!("✗ API is not responding");
            std::process::exit(1);
        }
        Err(e) => {
            println!("✗ Error checking API: {}", e);
            std::process::exit(1);
        }
    }

    Ok(())
}

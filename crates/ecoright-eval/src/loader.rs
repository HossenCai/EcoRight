use crate::models::TestCase;
use anyhow::Result;
use serde_json::Value;
use std::fs;
use std::path::Path;
use walkdir::WalkDir;

/// Load test cases from a directory
pub fn load_test_cases(test_dir: impl AsRef<Path>) -> Result<Vec<TestCase>> {
    let test_dir = test_dir.as_ref();
    let mut test_cases = Vec::new();

    if !test_dir.exists() {
        fs::create_dir_all(test_dir)?;
        return Ok(test_cases);
    }

    // Look for JSON manifest files
    for entry in WalkDir::new(test_dir)
        .min_depth(1)
        .max_depth(2)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        let path = entry.path();

        if path.extension().and_then(|e| e.to_str()) == Some("json") {
            if let Ok(tests) = load_test_manifest(path) {
                test_cases.extend(tests);
            }
        }
    }

    // Also scan for images without manifests
    for entry in WalkDir::new(test_dir)
        .min_depth(1)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        let path = entry.path();

        if is_image_file(path) {
            // Try to infer test case from filename
            if let Some(test_case) = infer_test_case_from_filename(path) {
                // Only add if not already covered by a manifest
                let id = path
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                if !test_cases.iter().any(|tc| tc.id == id) {
                    test_cases.push(test_case);
                }
            }
        }
    }

    Ok(test_cases)
}

/// Load test cases from a JSON manifest file
fn load_test_manifest(path: &Path) -> Result<Vec<TestCase>> {
    let content = fs::read_to_string(path)?;
    let json: Value = serde_json::from_str(&content)?;

    let mut test_cases = Vec::new();
    let base_dir = path.parent().unwrap_or(Path::new("."));

    if let Some(tests) = json.get("test_cases").and_then(|t| t.as_array()) {
        for (idx, test) in tests.iter().enumerate() {
            if let Some(test_case) = parse_test_case(test, base_dir, idx) {
                test_cases.push(test_case);
            }
        }
    }

    Ok(test_cases)
}

/// Parse a single test case from JSON
fn parse_test_case(json: &Value, base_dir: &Path, idx: usize) -> Option<TestCase> {
    let id = json
        .get("id")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("test_{}", idx));

    let image_path = json
        .get("image")
        .and_then(|v| v.as_str())
        .map(|s| base_dir.join(s))?;

    let item_name = json
        .get("item_name")
        .or_else(|| json.get("expected").and_then(|e| e.get("item")))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())?;

    let expected_category = json
        .get("expected_category")
        .or_else(|| json.get("expected").and_then(|e| e.get("category")))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())?;

    let expected_bin = json
        .get("expected_bin")
        .or_else(|| json.get("expected").and_then(|e| e.get("bin")))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| infer_bin_from_category(&expected_category));

    let mut test_case = TestCase::new(id, image_path, item_name, expected_category, expected_bin);

    if let Some(name_zh) = json.get("item_name_zh").and_then(|v| v.as_str()) {
        test_case.item_name_zh = name_zh.to_string();
    }

    if let Some(condition) = json.get("condition").and_then(|v| v.as_str()) {
        test_case.condition = Some(condition.to_string());
    }

    if let Some(desc) = json.get("description").and_then(|v| v.as_str()) {
        test_case.description = Some(desc.to_string());
    }

    Some(test_case)
}

/// Try to infer test case from image filename
fn infer_test_case_from_filename(path: &Path) -> Option<TestCase> {
    let stem = path.file_stem()?.to_str()?;
    let parts: Vec<&str> = stem.split('_').collect();

    if parts.len() < 2 {
        return None;
    }

    let item_name = parts[0].replace("-", " ");
    let condition = if parts.len() > 2 {
        parts[1..parts.len() - 1].join(" ")
    } else {
        String::new()
    };

    // Infer category from last part or default
    let category = "Unknown".to_string();
    let bin = "Unknown".to_string();

    Some(TestCase {
        id: stem.to_string(),
        image_path: path.to_path_buf(),
        item_name,
        item_name_zh: String::new(),
        expected_category: category,
        expected_bin: bin,
        condition: if condition.is_empty() {
            None
        } else {
            Some(condition)
        },
        description: None,
    })
}

/// Check if a file is an image
fn is_image_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| matches!(e.to_lowercase().as_str(), "jpg" | "jpeg" | "png"))
        .unwrap_or(false)
}

/// Infer bin from category
fn infer_bin_from_category(category: &str) -> String {
    match category.to_lowercase().as_str() {
        "recyclable" | "可回收" => "蓝色桶".to_string(),
        "non-recyclable" | "不可回收" => "黑色/灰色桶".to_string(),
        "garden" | "花园" => "绿色桶".to_string(),
        "special" | "特殊" => "特殊回收点".to_string(),
        _ => "未知".to_string(),
    }
}

/// Validate that all test images exist
pub fn validate_test_cases(test_cases: &[TestCase]) -> Result<(Vec<TestCase>, Vec<String>)> {
    let mut valid = Vec::new();
    let mut errors = Vec::new();

    for test_case in test_cases {
        if !test_case.image_path.exists() {
            errors.push(format!(
                "Test case {}: Image not found at {:?}",
                test_case.id, test_case.image_path
            ));
        } else if !is_image_file(&test_case.image_path) {
            errors.push(format!(
                "Test case {}: File is not an image: {:?}",
                test_case.id, test_case.image_path
            ));
        } else {
            valid.push(test_case.clone());
        }
    }

    Ok((valid, errors))
}

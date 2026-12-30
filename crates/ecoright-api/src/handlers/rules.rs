use axum::{
    extract::{Query, State},
    response::Json,
    routing::get,
    Router,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::rules::RuleEngine;

#[derive(Debug, Deserialize)]
pub struct QueryRulesRequest {
    pub item: String,
    pub conditions: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct QueryRulesResponse {
    pub success: bool,
    pub item: String,
    pub outcomes: Vec<RuleOutcomeResponse>,
    pub message: String,
}

#[derive(Debug, Serialize)]
pub struct RuleOutcomeResponse {
    pub category: String,
    pub category_zh: String,
    pub bin: String,
    pub bin_color: String,
    pub reason_en: String,
    pub reason_zh: String,
    pub instructions_en: Option<String>,
    pub instructions_zh: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct GetAllRulesResponse {
    pub success: bool,
    pub rules_count: usize,
    pub rules: Vec<RuleSummary>,
}

#[derive(Debug, Serialize)]
pub struct RuleSummary {
    pub item_name: String,
    pub item_name_en: Option<String>,
    pub conditions_count: usize,
    pub category: String,
    pub bin: String,
}

pub fn routes(rule_engine: Arc<RuleEngine>) -> Router {
    Router::new()
        .route("/api/rules", get(query_rules))
        .route("/api/rules/all", get(get_all_rules))
        .with_state(rule_engine)
}

pub async fn query_rules(
    State(rule_engine): State<Arc<RuleEngine>>,
    Query(params): Query<QueryRulesRequest>,
) -> Json<QueryRulesResponse> {
    // Parse conditions if provided
    let conditions: Option<Vec<String>> = params
        .conditions
        .as_ref()
        .map(|c| c.split(',').map(|s| s.trim().to_string()).collect());

    // Query the rule engine
    let outcomes = rule_engine.query(&params.item, conditions);

    // Convert to response format
    let outcomes_response: Vec<RuleOutcomeResponse> = outcomes
        .into_iter()
        .map(|outcome| RuleOutcomeResponse {
            category: outcome.category.display_name_en().to_string(),
            category_zh: outcome.category.display_name_zh().to_string(),
            bin: outcome.bin.clone(),
            bin_color: outcome.category.bin_color().to_string(),
            reason_en: outcome.reason_en,
            reason_zh: outcome.reason_zh,
            instructions_en: outcome.instructions_en,
            instructions_zh: outcome.instructions_zh,
        })
        .collect();

    let message = if outcomes_response.is_empty() {
        format!("No rules found for item: {}", params.item)
    } else {
        format!("Found {} matching rules", outcomes_response.len())
    };

    Json(QueryRulesResponse {
        success: true,
        item: params.item,
        outcomes: outcomes_response,
        message,
    })
}

pub async fn get_all_rules(
    State(rule_engine): State<Arc<RuleEngine>>,
) -> Json<GetAllRulesResponse> {
    let rules = rule_engine.get_all_rules();
    let rules_count = rules.len();

    let rules_summary: Vec<RuleSummary> = rules
        .into_iter()
        .map(|rule| RuleSummary {
            item_name: rule.item_name,
            item_name_en: rule.item_name_en,
            conditions_count: rule.conditions.len(),
            category: rule.outcome.category.display_name_en().to_string(),
            bin: rule.outcome.bin,
        })
        .collect();

    Json(GetAllRulesResponse {
        success: true,
        rules_count,
        rules: rules_summary,
    })
}

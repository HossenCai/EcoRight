use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Schema version for the append-only analytics event log.
pub const ANALYTICS_SCHEMA_VERSION: &str = "1.0";

/// One page view or interaction, as stored in `events/YYYY-MM.jsonl`.
///
/// Deliberately narrow: no IP address, no cookies, no user agent string. The
/// client's existing anonymous `session_id` is the only identifier, so the
/// visitor count is really "distinct app sessions that opened a page".
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyticsEvent {
    pub schema_version: String,
    pub event_id: String,
    pub ts: DateTime<Utc>,
    /// `pageview` or `event`.
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub referrer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub platform: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    /// ISO 3166-1 alpha-2, from Cloudflare's `CF-IPCountry` when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country: Option<String>,
    /// `mobile`, `tablet` or `desktop`, derived from the user agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
}

/// Body of `POST /api/events`.
#[derive(Debug, Deserialize)]
pub struct AnalyticsEventRequest {
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub referrer: Option<String>,
    #[serde(default)]
    pub lang: Option<String>,
    #[serde(default)]
    pub platform: Option<String>,
    #[serde(default)]
    pub app_version: Option<String>,
    #[serde(default)]
    pub session_id: Option<String>,
}

/// Aggregated traffic for the admin Traffic view.
#[derive(Debug, Clone, Default, Serialize)]
pub struct TrafficSummary {
    pub days: u32,
    pub generated_at: Option<DateTime<Utc>>,
    pub pageviews: u64,
    /// Distinct `session_id` values that produced a page view.
    pub visitors: u64,
    pub events: u64,
    /// Classifications recorded in the same window, for the conversion rate.
    pub classifications: u64,
    /// `classifications / pageviews`, 0–1.
    pub classify_rate: f32,
    /// One entry per day in the window, oldest first, including empty days.
    pub by_day: Vec<DayTraffic>,
    pub by_path: BTreeMap<String, u64>,
    pub by_referrer: BTreeMap<String, u64>,
    pub by_country: BTreeMap<String, u64>,
    pub by_device: BTreeMap<String, u64>,
    pub by_platform: BTreeMap<String, u64>,
    pub by_language: BTreeMap<String, u64>,
    pub by_event: BTreeMap<String, u64>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct DayTraffic {
    pub date: String,
    pub pageviews: u64,
    pub visitors: u64,
}

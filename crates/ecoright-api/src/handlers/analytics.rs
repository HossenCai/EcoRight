use axum::{
    extract::{Query, State},
    http::HeaderMap,
    Json,
};
use chrono::{Duration, TimeZone, Utc};
use serde_json::{json, Value};
use std::collections::HashMap;
use uuid::Uuid;

use super::dataset::{ApiError, DatasetState};
use crate::models::analytics::{
    AnalyticsEvent, AnalyticsEventRequest, TrafficSummary, ANALYTICS_SCHEMA_VERSION,
};

/// `POST /api/events` — public, unauthenticated, fire-and-forget.
///
/// Clients send a page view or a named interaction. The endpoint never fails a
/// user-facing action: a malformed or unstorable event is logged and answered
/// with `success: false`, and the caller ignores the body.
pub async fn submit_event(
    State(state): State<DatasetState>,
    headers: HeaderMap,
    Json(req): Json<AnalyticsEventRequest>,
) -> Json<Value> {
    let kind = match req.kind.as_deref() {
        Some("event") => "event",
        _ => "pageview",
    };

    let name = clean(req.name, 64);
    if kind == "event" && name.is_none() {
        return Json(json!({ "success": false, "error": "event name is required" }));
    }

    // The IP is only used to bound how fast one sender can append; it is never
    // written to the event log.
    let sender = client_key(&headers, req.session_id.as_deref());
    if !state.analytics().allow(&sender).await {
        return Json(json!({ "success": false, "error": "rate limited" }));
    }

    let event = AnalyticsEvent {
        schema_version: ANALYTICS_SCHEMA_VERSION.to_string(),
        event_id: Uuid::new_v4().to_string(),
        ts: Utc::now(),
        kind: kind.to_string(),
        name,
        path: clean(req.path, 256).map(|path| {
            // Drop query strings and fragments: only the route matters.
            path.split(['?', '#']).next().unwrap_or("").to_string()
        }),
        referrer: clean(req.referrer, 512),
        lang: clean(req.lang, 8),
        platform: clean(req.platform, 16),
        app_version: clean(req.app_version, 32),
        session_id: clean(req.session_id, 128),
        country: country(&headers),
        device: device(&headers),
    };

    if let Err(error) = state.analytics().record(&event).await {
        tracing::warn!(%error, "Failed to store analytics event");
        return Json(json!({ "success": false, "error": "could not store event" }));
    }

    Json(json!({ "success": true }))
}

/// `GET /api/admin/traffic?days=30` — aggregated traffic for the admin console.
pub async fn traffic(
    State(state): State<DatasetState>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Json<TrafficSummary>, ApiError> {
    state.ensure_admin(&headers, &query)?;

    let days = query
        .get("days")
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(30)
        .clamp(1, 90);

    let mut summary = state
        .analytics()
        .summary(days)
        .await
        .map_err(|error| internal_error(format!("Failed to read traffic: {}", error)))?;

    let cutoff = Utc::now() - Duration::days(days as i64 - 1);
    let cutoff = Utc.from_utc_datetime(&cutoff.date_naive().and_hms_opt(0, 0, 0).unwrap());
    summary.classifications = state
        .dataset()
        .count_records_since(cutoff)
        .await
        .unwrap_or(0);
    summary.classify_rate = if summary.pageviews == 0 {
        0.0
    } else {
        summary.classifications as f32 / summary.pageviews as f32
    };

    Ok(Json(summary))
}

fn clean(value: Option<String>, max_chars: usize) -> Option<String> {
    value
        .map(|value| value.trim().chars().take(max_chars).collect::<String>())
        .filter(|value| !value.is_empty())
}

fn header_str<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name).and_then(|value| value.to_str().ok())
}

fn client_key(headers: &HeaderMap, session_id: Option<&str>) -> String {
    header_str(headers, "x-real-ip")
        .or_else(|| {
            header_str(headers, "x-forwarded-for")
                .and_then(|value| value.split(',').next())
                .map(str::trim)
        })
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .or_else(|| session_id.map(str::to_string))
        .unwrap_or_else(|| "unknown".to_string())
}

fn country(headers: &HeaderMap) -> Option<String> {
    let value = header_str(headers, "cf-ipcountry").or_else(|| header_str(headers, "x-country"))?;
    let value = value.trim().to_uppercase();
    // Cloudflare sends `XX` for unknown and `T1` for Tor.
    if value.len() == 2 && value.chars().all(|c| c.is_ascii_alphabetic()) && value != "XX" {
        Some(value)
    } else {
        None
    }
}

fn device(headers: &HeaderMap) -> Option<String> {
    let agent = header_str(headers, "user-agent")?.to_lowercase();
    if agent.contains("ipad") || agent.contains("tablet") {
        Some("tablet".to_string())
    } else if agent.contains("iphone")
        || agent.contains("android")
        || agent.contains("mobile")
    {
        Some("mobile".to_string())
    } else if agent.is_empty() {
        None
    } else {
        Some("desktop".to_string())
    }
}

fn internal_error(message: String) -> ApiError {
    (
        axum::http::StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({ "error": message })),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    fn headers(pairs: &[(&'static str, &'static str)]) -> HeaderMap {
        let mut map = HeaderMap::new();
        for (name, value) in pairs {
            map.insert(*name, HeaderValue::from_static(value));
        }
        map
    }

    #[test]
    fn country_accepts_two_letters_and_rejects_unknown() {
        assert_eq!(
            country(&headers(&[("cf-ipcountry", "sg")])),
            Some("SG".to_string())
        );
        assert_eq!(country(&headers(&[("cf-ipcountry", "XX")])), None);
        assert_eq!(country(&headers(&[])), None);
    }

    #[test]
    fn device_is_derived_from_the_user_agent() {
        assert_eq!(
            device(&headers(&[("user-agent", "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0)")])),
            Some("mobile".to_string())
        );
        assert_eq!(
            device(&headers(&[("user-agent", "Mozilla/5.0 (iPad; CPU OS 17_0)")])),
            Some("tablet".to_string())
        );
        assert_eq!(
            device(&headers(&[("user-agent", "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)")])),
            Some("desktop".to_string())
        );
    }

    #[test]
    fn client_key_prefers_the_proxy_header() {
        let map = headers(&[("x-forwarded-for", "203.0.113.9, 10.0.0.1")]);
        assert_eq!(client_key(&map, Some("s1")), "203.0.113.9");
        assert_eq!(client_key(&HeaderMap::new(), Some("s1")), "s1");
        assert_eq!(client_key(&HeaderMap::new(), None), "unknown");
    }

    #[test]
    fn clean_trims_and_caps() {
        assert_eq!(clean(Some("  ab  ".to_string()), 4), Some("ab".to_string()));
        assert_eq!(clean(Some("   ".to_string()), 4), None);
        assert_eq!(clean(Some("abcdef".to_string()), 3), Some("abc".to_string()));
    }
}

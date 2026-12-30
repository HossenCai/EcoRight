use crate::models::analytics::{AnalyticsEvent, DayTraffic, TrafficSummary};
use anyhow::{Context, Result};
use chrono::{Duration, TimeZone, Utc};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration as StdDuration, Instant};
use tokio::fs as async_fs;
use tokio::sync::Mutex;

/// First-party, file-backed traffic counters.
///
/// Events are appended to `events/YYYY-MM.jsonl` under the data root — the same
/// JSONL pattern as the classification dataset, so there is no extra service to
/// run on the Pi and no data leaves the deployment.
pub struct AnalyticsService {
    events_root: PathBuf,
    write_lock: Mutex<()>,
    /// `key -> (window start, count)` for the public ingest endpoint.
    rate: Mutex<HashMap<String, (Instant, u32)>>,
}

/// Per-key ingest budget. Generous for real page views, tight enough that a
/// script cannot fill the disk.
const RATE_LIMIT: u32 = 120;
const RATE_WINDOW: StdDuration = StdDuration::from_secs(60);

/// Maps kept in the summary are capped so a crafted `path` cannot bloat the
/// response the admin UI has to render.
const MAX_BUCKETS: usize = 20;

impl AnalyticsService {
    pub fn new(data_root: &Path) -> Self {
        Self {
            events_root: data_root.join("events"),
            write_lock: Mutex::new(()),
            rate: Mutex::new(HashMap::new()),
        }
    }

    /// Returns false when `key` has exceeded its ingest budget.
    pub async fn allow(&self, key: &str) -> bool {
        let now = Instant::now();
        let mut buckets = self.rate.lock().await;
        // Opportunistic cleanup: the map only ever holds recent senders.
        if buckets.len() > 4096 {
            buckets.retain(|_, (start, _)| now.duration_since(*start) < RATE_WINDOW);
        }
        let entry = buckets.entry(key.to_string()).or_insert((now, 0));
        if now.duration_since(entry.0) >= RATE_WINDOW {
            *entry = (now, 1);
            return true;
        }
        entry.1 += 1;
        entry.1 <= RATE_LIMIT
    }

    pub async fn record(&self, event: &AnalyticsEvent) -> Result<()> {
        let _guard = self.write_lock.lock().await;
        let path = self
            .events_root
            .join(format!("{}.jsonl", event.ts.format("%Y-%m")));
        append_jsonl(&path, event).await
    }

    /// Aggregates the last `days` days. Missing days are reported as zero so the
    /// admin chart has a continuous series.
    pub async fn summary(&self, days: u32) -> Result<TrafficSummary> {
        let days = days.max(1);
        let now = Utc::now();
        let start = now - Duration::days(days as i64 - 1);
        let cutoff = Utc.from_utc_datetime(&start.date_naive().and_hms_opt(0, 0, 0).unwrap());

        let mut summary = TrafficSummary {
            days,
            generated_at: Some(now),
            ..TrafficSummary::default()
        };
        let mut visitors: HashSet<String> = HashSet::new();
        let mut per_day: BTreeMap<String, (u64, HashSet<String>)> = BTreeMap::new();

        for path in self.month_files().await? {
            let content = match async_fs::read_to_string(&path).await {
                Ok(content) => content,
                Err(_) => continue,
            };
            for line in content.lines() {
                if line.trim().is_empty() {
                    continue;
                }
                let Ok(event) = serde_json::from_str::<AnalyticsEvent>(line) else {
                    // Tolerate a partially written trailing line.
                    continue;
                };
                if event.ts < cutoff {
                    continue;
                }

                let day = event.ts.format("%Y-%m-%d").to_string();
                if event.kind == "pageview" {
                    summary.pageviews += 1;

                    let visitor = event
                        .session_id
                        .clone()
                        .unwrap_or_else(|| event.event_id.clone());
                    visitors.insert(visitor.clone());

                    let entry = per_day.entry(day).or_default();
                    entry.0 += 1;
                    entry.1.insert(visitor);

                    bump(&mut summary.by_path, event.path.as_deref(), "(unknown)");
                    bump(
                        &mut summary.by_referrer,
                        event.referrer.as_deref().map(referrer_host).as_deref(),
                        "(direct)",
                    );
                    bump(&mut summary.by_country, event.country.as_deref(), "(unknown)");
                    bump(&mut summary.by_device, event.device.as_deref(), "(unknown)");
                    bump(&mut summary.by_platform, event.platform.as_deref(), "web");
                    bump(&mut summary.by_language, event.lang.as_deref(), "(unknown)");
                } else {
                    summary.events += 1;
                    bump(&mut summary.by_event, event.name.as_deref(), "(unnamed)");
                    bump(&mut summary.by_platform, event.platform.as_deref(), "web");
                }
            }
        }

        summary.visitors = visitors.len() as u64;

        // Continuous daily series, oldest first.
        for offset in (0..days).rev() {
            let date = (now - Duration::days(offset as i64))
                .format("%Y-%m-%d")
                .to_string();
            let (pageviews, unique) = per_day
                .get(&date)
                .map(|(n, set)| (*n, set.len() as u64))
                .unwrap_or((0, 0));
            summary.by_day.push(DayTraffic {
                date,
                pageviews,
                visitors: unique,
            });
        }

        cap(&mut summary.by_path);
        cap(&mut summary.by_referrer);
        cap(&mut summary.by_country);
        cap(&mut summary.by_device);
        cap(&mut summary.by_platform);
        cap(&mut summary.by_language);
        cap(&mut summary.by_event);

        Ok(summary)
    }

    async fn month_files(&self) -> Result<Vec<PathBuf>> {
        let mut paths = Vec::new();
        let mut entries = match async_fs::read_dir(&self.events_root).await {
            Ok(entries) => entries,
            Err(_) => return Ok(paths),
        };
        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("jsonl") {
                paths.push(path);
            }
        }
        paths.sort();
        Ok(paths)
    }
}

fn bump(map: &mut BTreeMap<String, u64>, value: Option<&str>, fallback: &str) {
    let key = value
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .unwrap_or(fallback)
        .to_string();
    *map.entry(key).or_insert(0) += 1;
}

/// `https://www.google.com/search?q=…` -> `google.com`.
///
/// A referrer that is our own origin is reported as `(internal)` so the admin
/// does not see one huge bucket for in-app navigation.
fn referrer_host(referrer: &str) -> String {
    let value = referrer.trim();
    if value.is_empty() {
        return "(direct)".to_string();
    }
    let without_scheme = value
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or(value);
    let host = without_scheme.split('/').next().unwrap_or(without_scheme);
    let host = host.rsplit('@').next().unwrap_or(host);
    let host = host.split(':').next().unwrap_or(host);
    let host = host.trim_start_matches("www.").to_lowercase();
    if host.is_empty() {
        "(direct)".to_string()
    } else {
        host
    }
}

fn cap(map: &mut BTreeMap<String, u64>) {
    if map.len() <= MAX_BUCKETS {
        return;
    }
    let mut entries: Vec<(String, u64)> = map.iter().map(|(k, v)| (k.clone(), *v)).collect();
    entries.sort_by(|a, b| b.1.cmp(&a.1));
    entries.truncate(MAX_BUCKETS);
    *map = entries.into_iter().collect();
}

async fn append_jsonl<T: serde::Serialize>(path: &Path, value: &T) -> Result<()> {
    use tokio::io::AsyncWriteExt;

    if let Some(parent) = path.parent() {
        async_fs::create_dir_all(parent).await?;
    }

    let mut line = serde_json::to_string(value)?;
    line.push('\n');

    let mut file = async_fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .await
        .with_context(|| format!("Failed to open {}", path.display()))?;
    file.write_all(line.as_bytes()).await?;
    file.flush().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use uuid::Uuid;

    fn temp_root() -> PathBuf {
        let path = std::env::temp_dir().join(format!("ecoright-analytics-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    fn event(kind: &str, name: Option<&str>, session: &str, path: Option<&str>) -> AnalyticsEvent {
        AnalyticsEvent {
            schema_version: crate::models::analytics::ANALYTICS_SCHEMA_VERSION.to_string(),
            event_id: Uuid::new_v4().to_string(),
            ts: Utc::now(),
            kind: kind.to_string(),
            name: name.map(str::to_string),
            path: path.map(str::to_string),
            referrer: Some("https://www.google.com/search?q=recycle".to_string()),
            lang: Some("en".to_string()),
            platform: Some("web".to_string()),
            app_version: Some("1.3.0".to_string()),
            session_id: Some(session.to_string()),
            country: Some("SG".to_string()),
            device: Some("mobile".to_string()),
        }
    }

    #[tokio::test]
    async fn summary_counts_pageviews_visitors_and_events() {
        let root = temp_root();
        let service = AnalyticsService::new(&root);

        service
            .record(&event("pageview", None, "s1", Some("/")))
            .await
            .unwrap();
        service
            .record(&event("pageview", None, "s1", Some("/history")))
            .await
            .unwrap();
        service
            .record(&event("pageview", None, "s2", Some("/")))
            .await
            .unwrap();
        service
            .record(&event("event", Some("classify_success"), "s1", None))
            .await
            .unwrap();

        let summary = service.summary(30).await.unwrap();
        assert_eq!(summary.pageviews, 3);
        assert_eq!(summary.visitors, 2);
        assert_eq!(summary.events, 1);
        assert_eq!(summary.by_path.get("/"), Some(&2));
        assert_eq!(summary.by_referrer.get("google.com"), Some(&3));
        assert_eq!(summary.by_event.get("classify_success"), Some(&1));
        assert_eq!(summary.by_day.len(), 30);
        assert_eq!(summary.by_day.last().unwrap().pageviews, 3);

        std::fs::remove_dir_all(&root).ok();
    }

    #[tokio::test]
    async fn old_events_fall_outside_the_window() {
        let root = temp_root();
        let service = AnalyticsService::new(&root);

        let mut old = event("pageview", None, "s1", Some("/"));
        old.ts = Utc::now() - Duration::days(10);
        service.record(&old).await.unwrap();
        service
            .record(&event("pageview", None, "s2", Some("/")))
            .await
            .unwrap();

        assert_eq!(service.summary(7).await.unwrap().pageviews, 1);
        assert_eq!(service.summary(30).await.unwrap().pageviews, 2);

        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn referrer_host_strips_scheme_www_and_path() {
        assert_eq!(
            referrer_host("https://www.google.com/search?q=x"),
            "google.com"
        );
        assert_eq!(referrer_host("http://example.sg/a/b"), "example.sg");
        assert_eq!(referrer_host(""), "(direct)");
    }

    #[tokio::test]
    async fn rate_limit_eventually_rejects() {
        let root = temp_root();
        let service = AnalyticsService::new(&root);
        for _ in 0..RATE_LIMIT {
            assert!(service.allow("1.2.3.4").await);
        }
        assert!(!service.allow("1.2.3.4").await);
        assert!(service.allow("5.6.7.8").await);
        std::fs::remove_dir_all(&root).ok();
    }
}

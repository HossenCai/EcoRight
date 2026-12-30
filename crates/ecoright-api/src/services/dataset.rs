use crate::models::dataset::{
    ClassificationRecord, ConversationTurn, DatasetQuery, DatasetStats, Feedback,
};
use anyhow::{Context, Result};
use chrono::{DateTime, NaiveDate, TimeZone, Utc};
use std::path::{Path, PathBuf};
use tokio::fs as async_fs;
use tokio::sync::Mutex;

/// File-backed, append-only dataset store.
///
/// Layout under the data root:
/// ```text
/// dataset/
///   records/2026-10.jsonl          one line per classification
///   conversations/2026-10.jsonl    one line per chat turn
///   feedback.jsonl                 ratings and label corrections
/// ```
/// JSONL was chosen over a database so records are easy to inspect, stream and
/// ship to a training pipeline without an export step. Writes are serialized
/// through a mutex; reads tolerate partially written trailing lines.
pub struct DatasetService {
    data_root: PathBuf,
    dataset_root: PathBuf,
    write_lock: Mutex<()>,
    store_prompt: bool,
    store_raw_response: bool,
    store_unconsented: bool,
    llm_provider: String,
    llm_model: String,
}

/// Runtime switches for dataset collection.
#[derive(Debug, Clone)]
pub struct DatasetOptions {
    pub store_prompt: bool,
    pub store_raw_response: bool,
    /// Keep records even when the client did not grant training consent.
    ///
    /// Off by default. The consumer UI promises that turning consent off keeps
    /// a scan out of the training dataset, so the backend must honour that.
    /// Only enable this for an internal dataset that never ships to users.
    pub store_unconsented: bool,
    pub llm_provider: String,
    pub llm_model: String,
}

impl Default for DatasetOptions {
    fn default() -> Self {
        Self {
            store_prompt: env_bool("ECORIGHT_STORE_PROMPT", true),
            store_raw_response: env_bool("ECORIGHT_STORE_RAW_RESPONSE", true),
            store_unconsented: env_bool("ECORIGHT_STORE_UNCONSENTED", false),
            llm_provider: std::env::var("LLM_PROVIDER").unwrap_or_else(|_| "unknown".into()),
            llm_model: std::env::var("LLM_MODEL").unwrap_or_else(|_| "unknown".into()),
        }
    }
}

impl DatasetService {
    pub fn new(data_root: impl Into<PathBuf>) -> Result<Self> {
        Self::with_options(data_root, DatasetOptions::default())
    }

    pub fn with_options(data_root: impl Into<PathBuf>, options: DatasetOptions) -> Result<Self> {
        let data_root: PathBuf = data_root.into();
        let dataset_root = data_root.join("dataset");
        std::fs::create_dir_all(dataset_root.join("records"))
            .with_context(|| "Failed to create dataset/records directory")?;
        std::fs::create_dir_all(dataset_root.join("conversations"))
            .with_context(|| "Failed to create dataset/conversations directory")?;

        Ok(Self {
            data_root,
            dataset_root,
            write_lock: Mutex::new(()),
            store_prompt: options.store_prompt,
            store_raw_response: options.store_raw_response,
            store_unconsented: options.store_unconsented,
            llm_provider: options.llm_provider,
            llm_model: options.llm_model,
        })
    }

    pub fn data_root(&self) -> &Path {
        &self.data_root
    }

    pub fn llm_provider(&self) -> &str {
        &self.llm_provider
    }

    pub fn llm_model(&self) -> &str {
        &self.llm_model
    }

    pub fn store_prompt(&self) -> bool {
        self.store_prompt
    }

    pub fn store_raw_response(&self) -> bool {
        self.store_raw_response
    }

    pub fn store_unconsented(&self) -> bool {
        self.store_unconsented
    }

    /// Append a record. Returns `false` when the record was intentionally not
    /// stored because the client did not grant training consent.
    pub async fn append_record(&self, record: &ClassificationRecord) -> Result<bool> {
        if !record.training_consent && !self.store_unconsented {
            tracing::debug!(
                record_id = %record.record_id,
                "Skipping dataset write: training consent not granted"
            );
            return Ok(false);
        }

        let _guard = self.write_lock.lock().await;
        let path = self.records_path(record.created_at);
        append_jsonl(&path, record).await?;
        Ok(true)
    }

    pub async fn append_feedback(&self, feedback: &Feedback) -> Result<bool> {
        let _guard = self.write_lock.lock().await;
        let Some(record) = self.get_record(&feedback.record_id).await? else {
            return Ok(false);
        };
        if !record.training_consent
            || feedback.session_id.as_deref() != Some(record.session_id.as_str())
            || feedback
                .file_id
                .as_deref()
                .is_some_and(|id| id != record.file_id)
        {
            return Ok(false);
        }
        append_jsonl(&self.dataset_root.join("feedback.jsonl"), feedback).await?;
        Ok(true)
    }

    pub async fn append_conversation(&self, turn: &ConversationTurn) -> Result<bool> {
        let _guard = self.write_lock.lock().await;
        let Some(record_id) = turn.record_id.as_deref() else {
            return Ok(false);
        };
        let Some(record) = self.get_record(record_id).await? else {
            return Ok(false);
        };
        if !record.training_consent || turn.session_id != record.session_id {
            return Ok(false);
        }
        let path = self.conversations_path(turn.created_at);
        append_jsonl(&path, turn).await?;
        Ok(true)
    }

    pub async fn get_record(&self, record_id: &str) -> Result<Option<ClassificationRecord>> {
        for record in self.read_all_records().await? {
            if record.record_id == record_id {
                return Ok(Some(record));
            }
        }
        Ok(None)
    }

    pub async fn list_records(
        &self,
        query: &DatasetQuery,
    ) -> Result<(usize, Vec<ClassificationRecord>)> {
        let from = query.from.as_deref().and_then(|s| parse_bound(s, false));
        let to = query.to.as_deref().and_then(|s| parse_bound(s, true));

        let mut records: Vec<ClassificationRecord> = self
            .read_all_records()
            .await?
            .into_iter()
            .filter(|r| from.map_or(true, |f| r.created_at >= f))
            .filter(|r| to.map_or(true, |t| r.created_at <= t))
            .filter(|r| query.platform.as_ref().map_or(true, |p| &r.platform == p))
            .filter(|r| !query.consent_only.unwrap_or(false) || r.training_consent)
            .filter(|r| {
                query
                    .session_id
                    .as_ref()
                    .map_or(true, |s| &r.session_id == s)
            })
            .collect();

        records.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        let total = records.len();
        let offset = query.offset.unwrap_or(0);
        let limit = query.limit.unwrap_or(50).clamp(1, 500);

        Ok((
            total,
            records.into_iter().skip(offset).take(limit).collect(),
        ))
    }

    pub async fn list_conversations(&self, limit: usize) -> Result<Vec<ConversationTurn>> {
        let mut turns = Vec::new();
        let dir = self.dataset_root.join("conversations");
        if let Ok(mut entries) = async_fs::read_dir(&dir).await {
            while let Ok(Some(entry)) = entries.next_entry().await {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("jsonl") {
                    continue;
                }
                let content = async_fs::read_to_string(&path).await.unwrap_or_default();
                for line in content.lines().filter(|l| !l.trim().is_empty()) {
                    if let Ok(turn) = serde_json::from_str::<ConversationTurn>(line) {
                        turns.push(turn);
                    }
                }
            }
        }
        turns.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        turns.truncate(limit);
        Ok(turns)
    }

    /// Delete a training record and its related conversation/feedback rows.
    /// Consumer history deletion additionally removes the image and sidecar.
    pub async fn delete_record(&self, record_id: &str) -> Result<bool> {
        let _guard = self.write_lock.lock().await;
        let dir = self.dataset_root.join("records");
        let mut entries = match async_fs::read_dir(&dir).await {
            Ok(e) => e,
            Err(_) => return Ok(false),
        };

        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("jsonl") {
                continue;
            }
            let content = async_fs::read_to_string(&path).await?;
            let mut found = false;
            let kept: Vec<&str> = content
                .lines()
                .filter(|line| {
                    if line.trim().is_empty() {
                        return false;
                    }
                    match serde_json::from_str::<ClassificationRecord>(line) {
                        Ok(record) if record.record_id == record_id => {
                            found = true;
                            false
                        }
                        _ => true,
                    }
                })
                .collect();

            if found {
                let mut new_content = kept.join("\n");
                if !new_content.is_empty() {
                    new_content.push('\n');
                }
                self.remove_related(std::iter::once(record_id.to_string()).collect())
                    .await?;
                super::files::replace(&path, new_content).await?;
                return Ok(true);
            }
        }

        Ok(false)
    }

    /// Remove conversation turns and feedback rows that point at the given
    /// records. Must be called while holding `write_lock`.
    async fn remove_related(&self, record_ids: std::collections::HashSet<String>) -> Result<()> {
        if record_ids.is_empty() {
            return Ok(());
        }

        let conv_dir = self.dataset_root.join("conversations");
        {
            let mut entries = async_fs::read_dir(&conv_dir).await?;
            while let Some(entry) = entries.next_entry().await? {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("jsonl") {
                    continue;
                }
                let content = async_fs::read_to_string(&path).await?;
                let kept: Vec<&str> = content
                    .lines()
                    .filter(|line| {
                        if line.trim().is_empty() {
                            return false;
                        }
                        match serde_json::from_str::<ConversationTurn>(line) {
                            Ok(turn) => turn
                                .record_id
                                .as_ref()
                                .map(|id| !record_ids.contains(id))
                                .unwrap_or(true),
                            _ => true,
                        }
                    })
                    .collect();
                let mut new_content = kept.join("\n");
                if !new_content.is_empty() {
                    new_content.push('\n');
                }
                super::files::replace(&path, new_content).await?;
            }
        }

        let feedback_path = self.dataset_root.join("feedback.jsonl");
        if feedback_path.exists() {
            let content = async_fs::read_to_string(&feedback_path).await?;
            let kept: Vec<&str> = content
                .lines()
                .filter(|line| {
                    if line.trim().is_empty() {
                        return false;
                    }
                    match serde_json::from_str::<Feedback>(line) {
                        Ok(feedback) => !record_ids.contains(&feedback.record_id),
                        _ => true,
                    }
                })
                .collect();
            let mut new_content = kept.join("\n");
            if !new_content.is_empty() {
                new_content.push('\n');
            }
            super::files::replace(&feedback_path, new_content).await?;
        }

        Ok(())
    }

    /// Remove every record belonging to an image. Returns how many were removed.
    pub async fn delete_records_by_file_id(
        &self,
        file_id: &str,
        sidecar_record_id: Option<&str>,
    ) -> Result<usize> {
        let _guard = self.write_lock.lock().await;
        let dir = self.dataset_root.join("records");
        let mut entries = match async_fs::read_dir(&dir).await {
            Ok(e) => e,
            Err(error) => return Err(error.into()),
        };
        let mut removed = 0;
        // Unconsented scans and retries may have no training record. Their
        // sidecar still identifies historical conversation/feedback rows.
        let mut removed_ids: std::collections::HashSet<String> =
            sidecar_record_id.map(str::to_owned).into_iter().collect();

        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("jsonl") {
                continue;
            }
            let content = async_fs::read_to_string(&path).await?;
            let mut kept = Vec::new();
            let mut removed_here = 0;
            for line in content.lines().filter(|l| !l.trim().is_empty()) {
                match serde_json::from_str::<ClassificationRecord>(line) {
                    Ok(record) if record.file_id == file_id => {
                        removed_here += 1;
                        removed_ids.insert(record.record_id);
                    }
                    _ => kept.push(line),
                }
            }

            if removed_here > 0 {
                removed += removed_here;
                let mut new_content = kept.join("\n");
                if !new_content.is_empty() {
                    new_content.push('\n');
                }
                super::files::replace(&path, new_content).await?;
            }
        }

        self.remove_related(removed_ids).await?;
        Ok(removed)
    }

    pub async fn stats(&self) -> Result<DatasetStats> {
        let mut stats = DatasetStats::default();
        let mut confidence_sum = 0.0f64;

        for record in self.read_all_records().await? {
            stats.total_records += 1;
            if record.training_consent {
                stats.consented_records += 1;
            }
            if !record.result.success {
                stats.failed_records += 1;
            }
            confidence_sum += record.result.avg_confidence as f64;

            let month = record.created_at.format("%Y-%m").to_string();
            *stats.by_month.entry(month).or_insert(0) += 1;
            *stats
                .by_platform
                .entry(record.platform.clone())
                .or_insert(0) += 1;
            *stats
                .by_language
                .entry(record.language.clone())
                .or_insert(0) += 1;
            for item in &record.result.items {
                *stats.by_category.entry(item.category.clone()).or_insert(0) += 1;
            }
            stats.last_record_at = Some(match stats.last_record_at {
                Some(prev) if prev > record.created_at => prev,
                _ => record.created_at,
            });
        }

        if stats.total_records > 0 {
            stats.avg_confidence = (confidence_sum / stats.total_records as f64) as f32;
        }

        stats.total_conversations = self
            .count_lines(&self.dataset_root.join("conversations"))
            .await?;
        stats.total_feedback = self
            .count_file_lines(&self.dataset_root.join("feedback.jsonl"))
            .await?;

        let (images, bytes) = self.image_stats().await?;
        stats.total_images = images;
        stats.images_bytes = bytes;

        Ok(stats)
    }

    /// All records matching an export window. The caller decides the encoding.
    pub async fn export_records(
        &self,
        from: Option<&str>,
        to: Option<&str>,
        consent_only: bool,
    ) -> Result<Vec<ClassificationRecord>> {
        let from = from.and_then(|s| parse_bound(s, false));
        let to = to.and_then(|s| parse_bound(s, true));
        let mut records: Vec<ClassificationRecord> = self
            .read_all_records()
            .await?
            .into_iter()
            .filter(|r| from.map_or(true, |f| r.created_at >= f))
            .filter(|r| to.map_or(true, |t| r.created_at <= t))
            .filter(|r| !consent_only || r.training_consent)
            .collect();
        records.sort_by(|a, b| a.created_at.cmp(&b.created_at));
        Ok(records)
    }

    /// Classifications recorded at or after `cutoff`, for the traffic funnel.
    ///
    /// Records are split per month, so files older than the cutoff month are
    /// skipped without parsing; only the boundary month is filtered per line.
    pub async fn count_records_since(&self, cutoff: DateTime<Utc>) -> Result<u64> {
        let dir = self.dataset_root.join("records");
        let cutoff_month = cutoff.format("%Y-%m").to_string();
        let mut entries = match async_fs::read_dir(&dir).await {
            Ok(entries) => entries,
            Err(_) => return Ok(0),
        };

        let mut total = 0u64;
        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default();
            let Some(month) = name.strip_suffix(".jsonl") else {
                continue;
            };
            // `YYYY-MM` sorts lexicographically, so this is a month comparison.
            if month < cutoff_month.as_str() {
                continue;
            }
            let content = match async_fs::read_to_string(&path).await {
                Ok(content) => content,
                Err(_) => continue,
            };
            for line in content.lines() {
                if line.trim().is_empty() {
                    continue;
                }
                if let Ok(record) = serde_json::from_str::<ClassificationRecord>(line) {
                    if record.created_at >= cutoff {
                        total += 1;
                    }
                }
            }
        }
        Ok(total)
    }

    async fn read_all_records(&self) -> Result<Vec<ClassificationRecord>> {
        let dir = self.dataset_root.join("records");
        let mut records = Vec::new();
        let mut entries = match async_fs::read_dir(&dir).await {
            Ok(e) => e,
            Err(_) => return Ok(records),
        };

        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("jsonl") {
                continue;
            }
            let content = async_fs::read_to_string(&path).await.unwrap_or_default();
            for line in content.lines().filter(|l| !l.trim().is_empty()) {
                match serde_json::from_str::<ClassificationRecord>(line) {
                    Ok(record) => records.push(record),
                    Err(err) => tracing::warn!(
                        path = %path.display(),
                        "Skipping malformed dataset line: {}",
                        err
                    ),
                }
            }
        }

        Ok(records)
    }

    async fn count_lines(&self, dir: &Path) -> Result<u64> {
        let mut total = 0;
        let mut entries = match async_fs::read_dir(dir).await {
            Ok(e) => e,
            Err(_) => return Ok(0),
        };
        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("jsonl") {
                total += self.count_file_lines(&path).await?;
            }
        }
        Ok(total)
    }

    async fn count_file_lines(&self, path: &Path) -> Result<u64> {
        match async_fs::read_to_string(path).await {
            Ok(content) => Ok(content.lines().filter(|l| !l.trim().is_empty()).count() as u64),
            Err(_) => Ok(0),
        }
    }

    async fn image_stats(&self) -> Result<(u64, u64)> {
        let uploads = self.data_root.join("uploads");
        let mut count = 0u64;
        let mut bytes = 0u64;

        let mut months = match async_fs::read_dir(&uploads).await {
            Ok(e) => e,
            Err(_) => return Ok((0, 0)),
        };
        while let Some(month) = months.next_entry().await? {
            if !month.file_type().await.map(|t| t.is_dir()).unwrap_or(false) {
                continue;
            }
            let mut files = match async_fs::read_dir(month.path()).await {
                Ok(e) => e,
                Err(_) => continue,
            };
            while let Some(file) = files.next_entry().await? {
                let ext = file
                    .path()
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_lowercase();
                if matches!(ext.as_str(), "jpg" | "jpeg" | "png") {
                    count += 1;
                    bytes += file.metadata().await.map(|m| m.len()).unwrap_or(0);
                }
            }
        }

        Ok((count, bytes))
    }

    fn records_path(&self, at: DateTime<Utc>) -> PathBuf {
        self.dataset_root
            .join("records")
            .join(format!("{}.jsonl", at.format("%Y-%m")))
    }

    fn conversations_path(&self, at: DateTime<Utc>) -> PathBuf {
        self.dataset_root
            .join("conversations")
            .join(format!("{}.jsonl", at.format("%Y-%m")))
    }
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

fn env_bool(key: &str, default: bool) -> bool {
    std::env::var(key)
        .ok()
        .map(|v| matches!(v.to_lowercase().as_str(), "1" | "true" | "yes" | "on"))
        .unwrap_or(default)
}

/// Accepts RFC-3339 timestamps as well as plain `YYYY-MM-DD` dates.
fn parse_bound(value: &str, end_of_day: bool) -> Option<DateTime<Utc>> {
    if let Ok(dt) = DateTime::parse_from_rfc3339(value) {
        return Some(dt.with_timezone(&Utc));
    }
    if let Ok(date) = NaiveDate::parse_from_str(value, "%Y-%m-%d") {
        let time = if end_of_day {
            date.and_hms_opt(23, 59, 59)?
        } else {
            date.and_hms_opt(0, 0, 0)?
        };
        return Some(Utc.from_utc_datetime(&time));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::classification::ClassificationResult;
    use crate::models::dataset::{
        ImageRef, LlmTrace, RecordResult, UserInput, DATASET_SCHEMA_VERSION,
    };
    use uuid::Uuid;

    fn record(consent: bool) -> ClassificationRecord {
        let item = ClassificationResult {
            item: "Plastic bottle".into(),
            item_zh: "塑料瓶".into(),
            item_ms: None,
            item_ta: None,
            category: "Recyclable".into(),
            category_zh: "可回收物".into(),
            category_ms: None,
            category_ta: None,
            bin: "Blue".into(),
            bin_color: "blue".into(),
            reason: "Clean plastic is recyclable".into(),
            reason_zh: "清洁塑料可回收".into(),
            reason_ms: None,
            reason_ta: None,
            instructions: None,
            instructions_zh: None,
            instructions_ms: None,
            instructions_ta: None,
            confidence: 0.9,
        };
        ClassificationRecord {
            schema_version: DATASET_SCHEMA_VERSION.into(),
            record_id: Uuid::new_v4().to_string(),
            file_id: Uuid::new_v4().to_string(),
            session_id: "test-session".into(),
            user_id: None,
            platform: "web".into(),
            app_version: None,
            language: "en".into(),
            created_at: Utc::now(),
            image: ImageRef {
                file_id: "img".into(),
                stored_path: "2026-10/img.jpg".into(),
                mime_type: "image/jpeg".into(),
                file_size: 42,
                original_filename: "img.jpg".into(),
            },
            user_input: UserInput {
                text_query: Some("Is this recyclable?".into()),
                voice_transcript: None,
            },
            llm: LlmTrace {
                provider: "mock".into(),
                model: "mock".into(),
                endpoint: None,
                prompt_strategy: "single_step".into(),
                prompt: Some("prompt".into()),
                raw_response: Some("{}".into()),
                latency_ms: 12,
            },
            result: RecordResult::from_items(vec![item]),
            training_consent: consent,
            client_meta: None,
        }
    }

    #[tokio::test]
    async fn append_list_stats_and_delete() {
        let dir = std::env::temp_dir().join(format!("ecoright-dataset-{}", Uuid::new_v4()));
        let service = DatasetService::with_options(
            &dir,
            DatasetOptions {
                store_unconsented: true,
                ..DatasetOptions::default()
            },
        )
        .unwrap();

        let a = record(true);
        let b = record(false);
        assert!(service.append_record(&a).await.unwrap());
        assert!(service.append_record(&b).await.unwrap());

        let (total, records) = service
            .list_records(&DatasetQuery::default())
            .await
            .unwrap();
        assert_eq!(total, 2);
        assert_eq!(records.len(), 2);

        let stats = service.stats().await.unwrap();
        assert_eq!(stats.total_records, 2);
        assert_eq!(stats.consented_records, 1);
        assert_eq!(stats.total_feedback, 0);
        assert_eq!(stats.by_category.get("Recyclable"), Some(&2));

        assert!(service.delete_record(&a.record_id).await.unwrap());
        let (total, _) = service
            .list_records(&DatasetQuery::default())
            .await
            .unwrap();
        assert_eq!(total, 1);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn unconsented_records_are_not_stored() {
        let dir = std::env::temp_dir().join(format!("ecoright-dataset-{}", Uuid::new_v4()));
        let service = DatasetService::new(&dir).unwrap();

        assert!(!service.append_record(&record(false)).await.unwrap());
        assert!(service.append_record(&record(true)).await.unwrap());

        let (total, records) = service
            .list_records(&DatasetQuery::default())
            .await
            .unwrap();
        assert_eq!(total, 1);
        assert!(records[0].training_consent);

        let _ = std::fs::remove_dir_all(&dir);
    }
}

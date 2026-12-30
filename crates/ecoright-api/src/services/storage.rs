use crate::models::UploadMetadata;
use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};
use tokio::fs as async_fs;
use tokio::sync::Mutex;

pub struct StorageService {
    base_upload_path: PathBuf,
    metadata_path: PathBuf,
    metadata_lock: Mutex<()>,
    /// Serializes classification completion with history deletion.
    pub(crate) mutation_lock: Mutex<()>,
}

impl StorageService {
    pub fn new(base_path: impl Into<PathBuf>) -> Result<Self> {
        let base_path: PathBuf = base_path.into();
        let uploads_path = base_path.join("uploads");
        let metadata_path = base_path.join("uploads").join("metadata.json");

        // Create directories
        fs::create_dir_all(&uploads_path)?;

        Ok(Self {
            base_upload_path: uploads_path,
            metadata_path,
            metadata_lock: Mutex::new(()),
            mutation_lock: Mutex::new(()),
        })
    }

    pub async fn save_image(
        &self,
        filename: &str,
        data: &[u8],
        text_description: Option<String>,
        session_id: Option<&str>,
    ) -> Result<UploadMetadata> {
        let _guard = self.mutation_lock.lock().await;
        // Validate file size (max 10MB)
        const MAX_SIZE: u64 = 10 * 1024 * 1024;
        if data.len() as u64 > MAX_SIZE {
            return Err(anyhow::anyhow!("File size exceeds 10MB limit"));
        }

        // Create metadata
        let mime_type = Self::detect_mime_type(filename)?;
        let metadata = UploadMetadata::new(
            filename.to_string(),
            data.len() as u64,
            mime_type,
            text_description,
        );

        // Create year-month directory
        let year_month = metadata.uploaded_at.format("%Y-%m").to_string();
        let target_dir = self.base_upload_path.join(&year_month);
        async_fs::create_dir_all(&target_dir)
            .await
            .with_context(|| format!("Failed to create directory: {:?}", target_dir))?;

        // Save file
        let target_path = target_dir.join(format!("{}.jpg", metadata.file_id));
        async_fs::write(&target_path, data)
            .await
            .with_context(|| format!("Failed to write file: {:?}", target_path))?;

        // Save per-image metadata next to the image. This is the source of truth
        // for history; the aggregate metadata.json is kept for backwards compat.
        let sidecar_path = target_dir.join(format!("{}.json", metadata.file_id));
        let sidecar = serde_json::json!({
            "kind": "upload",
            "file_id": metadata.file_id,
            "original_filename": metadata.original_filename,
            "stored_path": metadata.stored_path,
            "uploaded_at": metadata.uploaded_at,
            "file_size": metadata.file_size,
            "mime_type": metadata.mime_type,
            "text_description": metadata.text_description,
            // Consumer history is scoped by this value. A classification
            // record later replaces this sidecar with its own `record`.
            "session_id": session_id,
        });
        async_fs::write(&sidecar_path, serde_json::to_string_pretty(&sidecar)?)
            .await
            .with_context(|| format!("Failed to write sidecar: {:?}", sidecar_path))?;

        // Save metadata
        self.append_metadata(&metadata).await?;

        Ok(metadata)
    }

    /// Persist the classification result next to the image so history can
    /// replay it without re-calling the model.
    pub async fn save_classification_record(
        &self,
        file_id: &str,
        year_month: &str,
        record: &serde_json::Value,
    ) -> Result<()> {
        let dir = self.base_upload_path.join(year_month);
        async_fs::create_dir_all(&dir).await?;
        let path = dir.join(format!("{}.json", file_id));
        super::files::replace(&path, serde_json::to_vec_pretty(record)?)
            .await
            .with_context(|| format!("Failed to write result sidecar: {:?}", path))?;
        Ok(())
    }

    /// Locate an image by file id across month directories.
    pub fn find_image_path(&self, file_id: &str) -> Option<PathBuf> {
        let months = fs::read_dir(&self.base_upload_path).ok()?;
        for month in months.flatten() {
            if !month.path().is_dir() {
                continue;
            }
            for ext in ["jpg", "jpeg", "png"] {
                let candidate = month.path().join(format!("{}.{}", file_id, ext));
                if candidate.exists() || candidate.with_extension("json").exists() {
                    return Some(candidate);
                }
            }
        }
        None
    }

    /// Remove an image and its sidecar. Used when a user deletes a scan.
    pub async fn delete_image(&self, file_id: &str) -> Result<bool> {
        let Some(image) = self.find_image_path(file_id) else {
            return Ok(false);
        };

        let _guard = self.metadata_lock.lock().await;
        let mut metadata = self.load_all_metadata().await?;
        metadata.retain(|entry| entry.file_id != file_id);
        super::files::replace(&self.metadata_path, serde_json::to_vec_pretty(&metadata)?).await?;
        for path in [&image, &image.with_extension("json")] {
            match async_fs::remove_file(path).await {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            }
        }
        Ok(true)
    }

    pub fn get_uploads_base_path(&self) -> &Path {
        &self.base_upload_path
    }

    fn detect_mime_type(filename: &str) -> Result<String> {
        let ext = Path::new(filename)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();

        match ext.as_str() {
            "jpg" | "jpeg" => Ok("image/jpeg".to_string()),
            "png" => Ok("image/png".to_string()),
            _ => Err(anyhow::anyhow!(
                "Unsupported file format. Only JPG and PNG are allowed."
            )),
        }
    }

    async fn append_metadata(&self, metadata: &UploadMetadata) -> Result<()> {
        let _guard = self.metadata_lock.lock().await;
        let mut metadata_list = self.load_all_metadata().await?;
        metadata_list.push(metadata.clone());

        let json = serde_json::to_string_pretty(&metadata_list)?;
        super::files::replace(&self.metadata_path, json)
            .await
            .with_context(|| "Failed to write metadata file")?;

        Ok(())
    }

    async fn load_all_metadata(&self) -> Result<Vec<UploadMetadata>> {
        if !self.metadata_path.exists() {
            return Ok(vec![]);
        }

        let content = async_fs::read_to_string(&self.metadata_path).await?;
        let metadata: Vec<UploadMetadata> = serde_json::from_str(&content)?;
        Ok(metadata)
    }
}

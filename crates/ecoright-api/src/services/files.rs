use anyhow::Result;
use std::path::Path;
use tokio::fs;

/// Replace a file without exposing a partially rewritten JSON/JSONL document.
/// Callers serialize mutations of the same document before calling this helper.
pub async fn replace(path: &Path, contents: impl AsRef<[u8]>) -> Result<()> {
    let temporary = path.with_extension(format!("{}.tmp", uuid::Uuid::new_v4()));
    let result = async {
        fs::write(&temporary, contents).await?;
        fs::rename(&temporary, path).await?;
        Ok(())
    }
    .await;
    if result.is_err() {
        let _ = fs::remove_file(&temporary).await;
    }
    result
}

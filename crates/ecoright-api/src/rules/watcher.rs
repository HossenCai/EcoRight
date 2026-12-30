use crate::rules::RuleEngine;
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::path::Path;
use std::sync::Arc;
use tokio::sync::mpsc;
use tracing;

/// File watcher for hot-reloading rules
pub struct RuleWatcher {
    _watcher: RecommendedWatcher,
    rx: mpsc::Receiver<notify::Result<Event>>,
}

impl RuleWatcher {
    pub fn new(rules_dir: &Path) -> anyhow::Result<Self> {
        let (tx, rx) = mpsc::channel(100);

        let watcher = notify::recommended_watcher(move |res: notify::Result<Event>| {
            let _ = tx.try_send(res);
        })?;

        let mut watcher = watcher;
        watcher.watch(rules_dir, RecursiveMode::NonRecursive)?;

        tracing::info!("Started watching rules directory: {:?}", rules_dir);

        Ok(Self {
            _watcher: watcher,
            rx,
        })
    }

    pub async fn run(&mut self, engine: Arc<RuleEngine>) {
        while let Some(event) = self.rx.recv().await {
            match event {
                Ok(event) => {
                    // Only react to modify/create events on .md files
                    let should_reload = event.paths.iter().any(|p| {
                        p.extension()
                            .and_then(|e| e.to_str())
                            .map(|e| e == "md")
                            .unwrap_or(false)
                    });

                    if should_reload {
                        tracing::info!("Rules file changed, reloading...");
                        if let Err(e) = engine.load_rules() {
                            tracing::error!("Failed to reload rules: {}", e);
                        } else {
                            tracing::info!("Rules reloaded successfully");
                        }
                    }
                }
                Err(e) => {
                    tracing::error!("File watcher error: {}", e);
                }
            }
        }
    }
}

/// Spawn the rule watcher as a background task
pub fn spawn_watcher(engine: Arc<RuleEngine>) -> anyhow::Result<tokio::task::JoinHandle<()>> {
    let rules_dir = engine.rules_dir().to_path_buf();
    let mut watcher = RuleWatcher::new(&rules_dir)?;

    Ok(tokio::spawn(async move {
        watcher.run(engine).await;
    }))
}

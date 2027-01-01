use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use repodock_core::error::{AppError, AppResult};
use repodock_core::traits::{BatchEventSink, GitEngine};
use repodock_db::Database;
use tokio::sync::Notify;

struct ActiveWatchHandle {
    local_repo_id: String,
    _watcher: RecommendedWatcher,
    stop: Arc<Notify>,
}

/// Tiered file watching service:
/// - **L1 (Active Studio repo)**: OS-native watcher on the single open repository with 350ms debounce.
/// - **L2 (Background repos)**: Lightweight `.git/HEAD` & `.git/index` mtime sweep with zero extra OS watchers.
#[derive(Clone)]
pub struct RepoWatchService {
    db: Database,
    git: Arc<dyn GitEngine>,
    events: Arc<dyn BatchEventSink>,
    active: Arc<Mutex<Option<ActiveWatchHandle>>>,
}

fn should_ignore_path(path: &Path) -> bool {
    let s = path.to_string_lossy();
    s.contains("/.git/objects")
        || s.contains("/.git/logs")
        || s.ends_with(".lock")
        || s.contains("/node_modules/")
        || s.contains("/target/")
        || s.contains("/dist/")
        || s.ends_with(".DS_Store")
}

impl RepoWatchService {
    pub fn new(db: Database, git: Arc<dyn GitEngine>, events: Arc<dyn BatchEventSink>) -> Self {
        Self {
            db,
            git,
            events,
            active: Arc::new(Mutex::new(None)),
        }
    }

    pub fn set_active_studio_repo(&self, local_repo_id: Option<String>) -> AppResult<()> {
        // Short lock: check if already watching the requested repo, otherwise stop & drop old handle.
        {
            let mut guard = self
                .active
                .lock()
                .map_err(|_| AppError::Filesystem("Watch mutex poisoned".into()))?;

            if let Some(ref current) = *guard {
                if local_repo_id.as_deref() == Some(current.local_repo_id.as_str()) {
                    return Ok(());
                }
                current.stop.notify_waiters();
            }
            *guard = None;
        }

        let Some(repo_id) = local_repo_id else {
            return Ok(());
        };
        let Some(repo) = self.db.get_local_repo(&repo_id)? else {
            return Ok(());
        };
        let watch_path = PathBuf::from(&repo.canonical_path);
        if !watch_path.is_dir() {
            return Ok(());
        }

        // Guard against calling outside a Tokio runtime context (prevents process-wide panic).
        let rt_handle = tokio::runtime::Handle::try_current()
            .map_err(|e| AppError::Filesystem(format!("异步运行时未就绪: {e}")))?;

        let trigger = Arc::new(Notify::new());
        let trigger_cb = trigger.clone();
        let mut watcher = notify::recommended_watcher(move |res: Result<Event, notify::Error>| {
            if let Ok(event) = res {
                if event.paths.iter().any(|p| !should_ignore_path(p)) {
                    trigger_cb.notify_one();
                }
            }
        })
        .map_err(|e| AppError::Filesystem(format!("启动文件监听器失败: {e}")))?;

        watcher
            .watch(&watch_path, RecursiveMode::Recursive)
            .map_err(|e| AppError::Filesystem(format!("监听目录失败: {e}")))?;

        let stop = Arc::new(Notify::new());
        let stop_task = stop.clone();
        let db = self.db.clone();
        let git = self.git.clone();
        let events = self.events.clone();
        let rid = repo_id.clone();
        let path_for_task = watch_path;

        rt_handle.spawn(async move {
            loop {
                tokio::select! {
                    _ = stop_task.notified() => break,
                    _ = trigger.notified() => {
                        tokio::time::sleep(Duration::from_millis(350)).await;
                        if let Ok(mut summary) = git.inspect_summary(&path_for_task).await {
                            summary.local_repo_id = Some(rid.clone());
                            let _ = db.upsert_status_cache(&rid, &summary);
                            events.emit_studio_repo_changed(&rid);
                            events.emit_repos_updated();
                        }
                    }
                }
            }
        });

        let mut guard = self
            .active
            .lock()
            .map_err(|_| AppError::Filesystem("Watch mutex poisoned".into()))?;
        *guard = Some(ActiveWatchHandle {
            local_repo_id: repo_id,
            _watcher: watcher,
            stop,
        });
        Ok(())
    }

    /// L2 lightweight background sweep comparing `.git/HEAD` and `.git/index` mtimes
    /// against cached `checked_at` timestamps without consuming OS watcher handles.
    pub async fn sweep_background_repos(&self) -> AppResult<usize> {
        let locals = self.db.list_all_local_repos()?;
        let mut refreshed = 0usize;
        for repo in locals {
            let repo_dir = PathBuf::from(&repo.canonical_path);
            let git_dir = repo_dir.join(".git");
            if !git_dir.is_dir() {
                continue;
            }
            let cached_at = self
                .db
                .get_status_cache(&repo.id)?
                .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s.checked_at).ok())
                .map(|dt| dt.timestamp());

            let head_mtime = std::fs::metadata(git_dir.join("HEAD"))
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64);
            let index_mtime = std::fs::metadata(git_dir.join("index"))
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64);
            let latest_mtime = head_mtime.into_iter().chain(index_mtime).max();

            let stale = match (cached_at, latest_mtime) {
                (None, _) => true,
                (Some(c), Some(m)) => m > c,
                _ => false,
            };

            if stale {
                if let Ok(mut summary) = self.git.inspect_summary(&repo_dir).await {
                    summary.local_repo_id = Some(repo.id.clone());
                    let _ = self.db.upsert_status_cache(&repo.id, &summary);
                    refreshed += 1;
                }
            }
        }
        if refreshed > 0 {
            self.events.emit_repos_updated();
        }
        Ok(refreshed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use repodock_core::batch::BatchProgressEvent;
    use repodock_core::models::{LocalHealthState, LocalRepository};
    use repodock_git::HybridGitEngine;
    use tempfile::TempDir;

    struct NoopSink;
    impl BatchEventSink for NoopSink {
        fn emit_batch_progress(&self, _event: BatchProgressEvent) {}
        fn emit_repos_updated(&self) {}
        fn emit_studio_repo_changed(&self, _local_repo_id: &str) {}
    }

    fn make_repo(id: &str, path: &Path, name: &str) -> LocalRepository {
        let now = chrono::Utc::now().to_rfc3339();
        LocalRepository {
            id: id.to_string(),
            canonical_path: path.to_string_lossy().to_string(),
            display_name: name.to_string(),
            repo_fingerprint: None,
            health_state: LocalHealthState::Healthy,
            is_favorite: false,
            group_name: None,
            notes: None,
            last_opened_at: None,
            created_at: now.clone(),
            updated_at: now,
        }
    }

    #[tokio::test]
    async fn starts_and_stops_studio_watch_inside_tokio_runtime() {
        let tmp = TempDir::new().unwrap();
        let db = Database::open_in_memory().unwrap();
        let git: Arc<dyn GitEngine> = Arc::new(HybridGitEngine::new());
        let events: Arc<dyn BatchEventSink> = Arc::new(NoopSink);
        let svc = RepoWatchService::new(db.clone(), git, events);

        let repo = db
            .upsert_local_repo(&make_repo("r-watch-1", tmp.path(), "demo"))
            .unwrap();

        svc.set_active_studio_repo(Some(repo.id.clone())).unwrap();
        // Idempotent re-select
        svc.set_active_studio_repo(Some(repo.id)).unwrap();
        // Clean teardown
        svc.set_active_studio_repo(None).unwrap();
    }

    #[test]
    fn returns_error_instead_of_panicking_outside_tokio_runtime() {
        let tmp = TempDir::new().unwrap();
        let db = Database::open_in_memory().unwrap();
        let git: Arc<dyn GitEngine> = Arc::new(HybridGitEngine::new());
        let events: Arc<dyn BatchEventSink> = Arc::new(NoopSink);
        let svc = RepoWatchService::new(db.clone(), git, events);

        let repo = db
            .upsert_local_repo(&make_repo("r-watch-2", tmp.path(), "demo-no-rt"))
            .unwrap();

        let res = std::thread::spawn(move || svc.set_active_studio_repo(Some(repo.id)))
            .join()
            .expect("must not panic outside tokio runtime");
        assert!(res.is_err());
    }
}

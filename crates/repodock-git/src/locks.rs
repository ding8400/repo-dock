use std::path::{Path, PathBuf};
use std::sync::Arc;

use dashmap::DashMap;
use tokio::sync::{Mutex, OwnedMutexGuard};

/// Serializes mutating Git operations per canonical repository path while allowing
/// independent repositories to run fully in parallel.
#[derive(Clone, Default)]
pub struct PerRepoLockRegistry {
    locks: Arc<DashMap<PathBuf, Arc<Mutex<()>>>>,
}

impl PerRepoLockRegistry {
    pub fn new() -> Self {
        Self {
            locks: Arc::new(DashMap::new()),
        }
    }

    pub async fn acquire_write_lock(&self, repo_path: &Path) -> OwnedMutexGuard<()> {
        let canonical = std::fs::canonicalize(repo_path).unwrap_or_else(|_| repo_path.to_path_buf());
        let lock = self
            .locks
            .entry(canonical)
            .or_insert_with(|| Arc::new(Mutex::new(())))
            .clone();
        lock.lock_owned().await
    }
}

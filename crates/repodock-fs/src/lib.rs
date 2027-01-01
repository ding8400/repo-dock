use std::collections::HashSet;
use std::path::{Path, PathBuf};

use ignore::WalkBuilder;
use repodock_core::error::{AppError, AppResult};
use tokio_util::sync::CancellationToken;

const SKIP_DIRS: &[&str] = &[
    "node_modules",
    "target",
    "dist",
    "build",
    ".next",
    ".venv",
    "venv",
    "__pycache__",
    ".cargo",
    ".rustup",
    ".Trash",
    "Library",
];

#[derive(Debug, Clone)]
pub struct FoundGitDir {
    pub canonical_path: PathBuf,
    pub is_worktree: bool,
}

/// Scans root directories in parallel using `ignore::WalkBuilder`, skipping heavy caches
/// and descending cleanly without entering `.git` internals.
pub fn discover_git_repositories(
    roots: &[PathBuf],
    max_depth: usize,
    cancel: CancellationToken,
) -> AppResult<Vec<FoundGitDir>> {
    let mut seen = HashSet::new();
    let mut found = Vec::new();

    for root in roots {
        if cancel.is_cancelled() {
            return Err(AppError::Cancelled);
        }
        if !root.exists() {
            continue;
        }

        let mut builder = WalkBuilder::new(root);
        builder
            .hidden(false)
            .git_ignore(false)
            .git_global(false)
            .git_exclude(false)
            .follow_links(false)
            .max_depth(Some(max_depth));

        builder.filter_entry(|entry| {
            let name = entry.file_name().to_string_lossy();
            if entry.file_type().map(|ft| ft.is_dir()).unwrap_or(false) {
                if name == ".git" {
                    return false;
                }
                if SKIP_DIRS.iter().any(|s| *s == name) {
                    return false;
                }
            }
            true
        });

        for result in builder.build() {
            if cancel.is_cancelled() {
                return Err(AppError::Cancelled);
            }
            let Ok(entry) = result else { continue };
            if !entry.file_type().map(|ft| ft.is_dir()).unwrap_or(false) {
                continue;
            }
            let dir_path = entry.path();
            let git_marker = dir_path.join(".git");
            if git_marker.exists() {
                let is_worktree = git_marker.is_file();
                if let Ok(canon) = std::fs::canonicalize(dir_path) {
                    if seen.insert(canon.clone()) {
                        found.push(FoundGitDir {
                            canonical_path: canon,
                            is_worktree,
                        });
                    }
                }
            }
        }
    }

    found.sort_by(|a, b| a.canonical_path.cmp(&b.canonical_path));
    Ok(found)
}

pub fn rename_repo_dir(old_path: &Path, new_folder_name: &str) -> AppResult<PathBuf> {
    let trimmed = new_folder_name.trim();
    if trimmed.is_empty()
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed == "."
        || trimmed == ".."
    {
        return Err(AppError::Validation(format!("非法目录名称: {trimmed}")));
    }
    if !old_path.is_dir() {
        return Err(AppError::NotFound(format!("原路径不存在: {}", old_path.display())));
    }
    let parent = old_path
        .parent()
        .ok_or_else(|| AppError::Validation("无法重命名根目录".into()))?;
    let target = parent.join(trimmed);
    if target.exists() {
        return Err(AppError::Conflict(format!("目标路径已存在: {}", target.display())));
    }
    std::fs::rename(old_path, &target)?;
    std::fs::canonicalize(&target).map_err(AppError::from)
}

pub fn move_repo_dir(old_path: &Path, target_parent_dir: &Path) -> AppResult<PathBuf> {
    if !old_path.is_dir() {
        return Err(AppError::NotFound(format!("原路径不存在: {}", old_path.display())));
    }
    let folder_name = old_path
        .file_name()
        .ok_or_else(|| AppError::Validation("无法读取仓库目录名".into()))?;
    std::fs::create_dir_all(target_parent_dir)?;
    let target_parent_canon = std::fs::canonicalize(target_parent_dir)?;
    let target = target_parent_canon.join(folder_name);
    if target.exists() {
        return Err(AppError::Conflict(format!("目标路径已存在: {}", target.display())));
    }
    if let Err(err) = std::fs::rename(old_path, &target) {
        return Err(AppError::Filesystem(format!(
            "移动目录失败（若跨磁盘分区请手动迁移后重定位）: {err}"
        )));
    }
    std::fs::canonicalize(&target).map_err(AppError::from)
}

/// Safely deletes a registered Git repository directory.
/// Guardrails refuse filesystem roots, home directory, or directories without `.git`.
pub fn delete_repo_dir(path: &Path, move_to_trash: bool) -> AppResult<()> {
    if !path.exists() {
        return Err(AppError::NotFound(format!("目录不存在: {}", path.display())));
    }
    let canon = std::fs::canonicalize(path)?;
    if canon.parent().is_none() {
        return Err(AppError::SafetyBlocked("严禁删除文件系统根目录".into()));
    }
    if let Some(home) = dirs::home_dir() {
        if let Ok(home_canon) = std::fs::canonicalize(home) {
            if canon == home_canon {
                return Err(AppError::SafetyBlocked("严禁删除用户主目录".into()));
            }
        }
    }
    if !canon.join(".git").exists() {
        return Err(AppError::SafetyBlocked(
            "目标目录不包含 .git 标识，已阻止删除以防误删普通目录".into(),
        ));
    }

    if move_to_trash {
        trash::delete(&canon)
            .map_err(|e| AppError::Filesystem(format!("移入系统废纸篓失败: {e}")))?;
    } else {
        std::fs::remove_dir_all(&canon)?;
    }
    Ok(())
}

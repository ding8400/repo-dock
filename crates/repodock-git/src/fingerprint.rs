use std::path::Path;

use git2::{Repository, Sort};
use repodock_core::error::GitError;
use uuid::Uuid;

const MARKER_FILE: &str = "repodock-id";

/// Computes a stable repository fingerprint used to auto-relocate repositories
/// moved or renamed outside RepoDock.
///
/// Strategy:
/// 1. If commits exist, compute a deterministic signature from sorted root commit OID(s).
/// 2. If unborn/empty repo, read (or optionally create) `.git/repodock-id` containing a UUID.
pub fn compute_repo_fingerprint(
    repo_path: &Path,
    create_marker_if_unborn: bool,
) -> Result<Option<String>, GitError> {
    let repo = Repository::open(repo_path)
        .map_err(|e| GitError::NotAGitRepository(format!("{}: {e}", repo_path.display())))?;

    if let Ok(head) = repo.head() {
        if let Some(head_oid) = head.target() {
            let mut revwalk = repo
                .revwalk()
                .map_err(|e| GitError::Library(e.to_string()))?;
            revwalk
                .set_sorting(Sort::TOPOLOGICAL | Sort::TIME | Sort::REVERSE)
                .map_err(|e| GitError::Library(e.to_string()))?;
            if revwalk.push(head_oid).is_ok() {
                let mut roots = Vec::new();
                for oid_res in revwalk.take(64) {
                    if let Ok(oid) = oid_res {
                        if let Ok(commit) = repo.find_commit(oid) {
                            if commit.parent_count() == 0 {
                                roots.push(oid.to_string());
                            }
                        }
                    }
                }
                if !roots.is_empty() {
                    roots.sort();
                    return Ok(Some(format!("root:{}", roots.join(","))));
                }
            }
        }
    }

    // Fallback: check local refs even if HEAD is unborn
    if let Ok(refs) = repo.references() {
        let mut fallback_roots = Vec::new();
        for r in refs.flatten() {
            if let Some(oid) = r.target() {
                if let Ok(commit) = repo.find_commit(oid) {
                    if commit.parent_count() == 0 {
                        fallback_roots.push(oid.to_string());
                    }
                }
            }
        }
        if !fallback_roots.is_empty() {
            fallback_roots.sort();
            fallback_roots.dedup();
            return Ok(Some(format!("root:{}", fallback_roots.join(","))));
        }
    }

    // Unborn empty repository: use `.git/repodock-id` marker
    let marker_path = repo.path().join(MARKER_FILE);
    if marker_path.is_file() {
        if let Ok(content) = std::fs::read_to_string(&marker_path) {
            let trimmed = content.trim();
            if !trimmed.is_empty() {
                return Ok(Some(format!("marker:{trimmed}")));
            }
        }
    }

    if create_marker_if_unborn {
        let new_id = Uuid::new_v4().to_string();
        std::fs::write(&marker_path, &new_id)
            .map_err(|e| GitError::Io(format!("写入 .git/{MARKER_FILE} 失败: {e}")))?;
        return Ok(Some(format!("marker:{new_id}")));
    }

    Ok(None)
}

use std::path::{Component, Path};

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use git2::{BranchType, Repository, Sort};
use repodock_core::error::GitError;
use repodock_core::models::{
    BranchAction, BranchCompareResult, BranchInfo, CommitDetail, CommitFileChange, CommitInput,
    CommitSummary, ConflictResolutionStrategy, ConflictedFileDetail, FileChangeKind,
    GitAuthContext, GitConfigEntry, GlobalGitIdentity, HistoryOpOutcome, HistoryRewriteAction,
    LfsStatusInfo, LinePatchRequest, LocalStatusSummary, ParsedDiff, PatchDirection, PullStrategy,
    RepoLockInfo, RepoOperationState, StashAction, StashEntry, SubmoduleInfo, UndoCommitOutcome,
    WorkingFileChange,
};
use repodock_core::traits::{GitEngine, RemoteDescriptor};
use tokio_util::sync::CancellationToken;

use crate::cli::{build_git_auth_env, classify_git_error, validate_non_flag_arg, GitCliRunner};
use crate::conflict_parser::{apply_hunk_decisions, parse_conflict_markers};
use crate::diff_parser::parse_unified_diff;
use crate::fingerprint::compute_repo_fingerprint;
use crate::locks::PerRepoLockRegistry;
use crate::patch_builder::build_partial_unified_patch;
use crate::status_parser::parse_porcelain_v2_z;

fn validate_stash_ref(stash_ref: &str) -> Result<(), GitError> {
    let trimmed = stash_ref.trim();
    if let Some(rest) = trimmed.strip_prefix("stash@{").and_then(|s| s.strip_suffix('}')) {
        if !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()) {
            return Ok(());
        }
    }
    Err(GitError::UnsafeArgument(format!("非法 stash 引用: {stash_ref}")))
}

fn validate_safe_rel_path(rel: &str) -> Result<(), GitError> {
    if rel.is_empty() || rel.contains('\0') {
        return Err(GitError::UnsafeArgument("路径非法".into()));
    }
    let p = Path::new(rel);
    if p.is_absolute() {
        return Err(GitError::UnsafeArgument(format!("禁止绝对路径: {rel}")));
    }
    for comp in p.components() {
        if matches!(comp, Component::ParentDir | Component::RootDir | Component::Prefix(_)) {
            return Err(GitError::UnsafeArgument(format!("禁止路径穿越: {rel}")));
        }
    }
    Ok(())
}

fn parse_name_status_z(raw: &[u8]) -> Vec<CommitFileChange> {
    let mut out = Vec::new();
    let mut parts = raw.split(|b| *b == 0);
    while let Some(code_bytes) = parts.next() {
        if code_bytes.is_empty() {
            continue;
        }
        let code = String::from_utf8_lossy(code_bytes);
        let first = code.chars().next().unwrap_or('M');
        if first == 'R' || first == 'C' {
            let orig = parts.next().map(|b| String::from_utf8_lossy(b).to_string());
            let path = parts
                .next()
                .map(|b| String::from_utf8_lossy(b).to_string())
                .unwrap_or_default();
            if !path.is_empty() {
                out.push(CommitFileChange {
                    path,
                    orig_path: orig,
                    kind: if first == 'R' {
                        FileChangeKind::Renamed
                    } else {
                        FileChangeKind::Copied
                    },
                });
            }
        } else {
            let path = parts
                .next()
                .map(|b| String::from_utf8_lossy(b).to_string())
                .unwrap_or_default();
            if !path.is_empty() {
                let kind = match first {
                    'A' => FileChangeKind::Added,
                    'D' => FileChangeKind::Deleted,
                    'T' => FileChangeKind::TypeChange,
                    _ => FileChangeKind::Modified,
                };
                out.push(CommitFileChange {
                    path,
                    orig_path: None,
                    kind,
                });
            }
        }
    }
    out
}

fn parse_commit_format_record(raw: &str) -> Option<(CommitSummary, Option<String>)> {
    let fields: Vec<&str> = raw.split('\0').collect();
    if fields.len() < 8 {
        return None;
    }
    let oid = fields[0].trim().to_string();
    let short_oid = fields[1].trim().to_string();
    let summary = fields[2].to_string();
    let body_raw = fields[3].trim();
    let body = if body_raw.is_empty() {
        None
    } else {
        Some(body_raw.to_string())
    };
    let author_name = fields[4].to_string();
    let author_email = fields[5].to_string();
    let committed_at = fields[6].trim().to_string();
    let parent_oids = fields[7]
        .split_whitespace()
        .map(|s| s.to_string())
        .collect();
    Some((
        CommitSummary {
            oid,
            short_oid,
            summary,
            author_name,
            author_email,
            committed_at,
            parent_oids,
        },
        body,
    ))
}

#[derive(Clone, Default)]
pub struct HybridGitEngine {
    cli: GitCliRunner,
    locks: PerRepoLockRegistry,
    global_config_override: Option<std::path::PathBuf>,
}

impl HybridGitEngine {
    pub fn new() -> Self {
        Self {
            cli: GitCliRunner::new(),
            locks: PerRepoLockRegistry::new(),
            global_config_override: None,
        }
    }

    pub fn with_global_config(global_config_path: std::path::PathBuf) -> Self {
        Self {
            cli: GitCliRunner::new(),
            locks: PerRepoLockRegistry::new(),
            global_config_override: Some(global_config_path),
        }
    }

    fn global_env(&self) -> Vec<(String, String)> {
        match &self.global_config_override {
            Some(path) => vec![
                (
                    "GIT_CONFIG_GLOBAL".into(),
                    path.to_string_lossy().to_string(),
                ),
                ("GIT_CONFIG_NOSYSTEM".into(), "1".into()),
            ],
            None => Vec::new(),
        }
    }

    pub fn locks(&self) -> &PerRepoLockRegistry {
        &self.locks
    }
}

fn detect_operation_state(git_dir: &Path) -> RepoOperationState {
    if git_dir.join("rebase-merge").exists() || git_dir.join("rebase-apply").exists() {
        RepoOperationState::Rebasing
    } else if git_dir.join("MERGE_HEAD").exists() {
        RepoOperationState::Merging
    } else if git_dir.join("CHERRY_PICK_HEAD").exists() {
        RepoOperationState::CherryPicking
    } else if git_dir.join("REVERT_HEAD").exists() {
        RepoOperationState::Reverting
    } else if git_dir.join("BISECT_LOG").exists() {
        RepoOperationState::Bisecting
    } else {
        RepoOperationState::Normal
    }
}

fn detect_lfs(repo_path: &Path) -> bool {
    let gitattributes = repo_path.join(".gitattributes");
    if let Ok(content) = std::fs::read_to_string(gitattributes) {
        return content.contains("filter=lfs");
    }
    false
}

fn format_git_time(seconds: i64) -> String {
    DateTime::<Utc>::from_timestamp(seconds, 0)
        .map(|dt| dt.to_rfc3339())
        .unwrap_or_else(|| Utc::now().to_rfc3339())
}

#[async_trait]
impl GitEngine for HybridGitEngine {
    async fn inspect_summary(&self, repo_path: &Path) -> Result<LocalStatusSummary, GitError> {
        let path_owned = repo_path.to_path_buf();
        let meta = tokio::task::spawn_blocking(move || -> Result<_, GitError> {
            let repo = Repository::open(&path_owned)
                .map_err(|e| GitError::NotAGitRepository(format!("{}: {e}", path_owned.display())))?;
            let git_dir = repo.path().to_path_buf();
            let op_state = detect_operation_state(&git_dir);
            let has_submodules = path_owned.join(".gitmodules").is_file();
            let has_lfs = detect_lfs(&path_owned);
            let mut stash_count = 0i64;
            let mut repo_mut = repo;
            let _ = repo_mut.stash_foreach(|_, _, _| {
                stash_count += 1;
                true
            });

            let (last_commit_summary, last_commit_at) = repo_mut
                .head()
                .ok()
                .and_then(|h| h.peel_to_commit().ok())
                .map(|c| {
                    let msg = c.summary().map(|s| s.to_string());
                    let ts = format_git_time(c.time().seconds());
                    (msg, Some(ts))
                })
                .unwrap_or((None, None));

            Ok((op_state, has_submodules, has_lfs, stash_count, last_commit_summary, last_commit_at))
        })
        .await
        .map_err(|e| GitError::Library(e.to_string()))??;

        let out = self
            .cli
            .run_checked(
                Some(repo_path),
                &[
                    "--no-optional-locks",
                    "status",
                    "--porcelain=2",
                    "-z",
                    "--branch",
                    "--untracked-files=normal",
                ],
                true,
                None,
            )
            .await?;

        let parsed = parse_porcelain_v2_z(&out.stdout);
        let (operation_state, has_submodules, has_lfs, stash_count, last_commit_summary, last_commit_at) = meta;

        Ok(LocalStatusSummary {
            local_repo_id: None,
            head_branch: parsed.head_branch,
            head_oid: parsed.head_oid,
            is_detached: parsed.is_detached,
            upstream_ref: parsed.upstream_ref,
            ahead_count: parsed.ahead_count,
            behind_count: parsed.behind_count,
            staged_count: parsed.staged_count,
            unstaged_count: parsed.unstaged_count,
            untracked_count: parsed.untracked_count,
            conflicted_count: parsed.conflicted_count,
            stash_count,
            operation_state,
            has_lfs,
            has_submodules,
            last_commit_summary,
            last_commit_at,
            checked_at: Utc::now().to_rfc3339(),
        })
    }

    async fn compute_fingerprint(
        &self,
        repo_path: &Path,
        create_marker_if_unborn: bool,
    ) -> Result<Option<String>, GitError> {
        let p = repo_path.to_path_buf();
        tokio::task::spawn_blocking(move || compute_repo_fingerprint(&p, create_marker_if_unborn))
            .await
            .map_err(|e| GitError::Library(e.to_string()))?
    }

    async fn get_working_changes(&self, repo_path: &Path) -> Result<Vec<WorkingFileChange>, GitError> {
        let out = self
            .cli
            .run_checked(
                Some(repo_path),
                &[
                    "--no-optional-locks",
                    "status",
                    "--porcelain=2",
                    "-z",
                    "--untracked-files=all",
                ],
                true,
                None,
            )
            .await?;
        Ok(parse_porcelain_v2_z(&out.stdout).changes)
    }

    async fn get_file_diff(
        &self,
        repo_path: &Path,
        file_path: &str,
        staged: bool,
    ) -> Result<ParsedDiff, GitError> {
        if file_path.contains('\0') {
            return Err(GitError::UnsafeArgument("文件路径包含非法空字节".into()));
        }

        // First try standard git diff with `--` separator to prevent flag injection
        let args: Vec<&str> = if staged {
            vec!["--no-optional-locks", "diff", "--cached", "--no-color", "--", file_path]
        } else {
            vec!["--no-optional-locks", "diff", "--no-color", "--", file_path]
        };
        let out = self.cli.run_checked(Some(repo_path), &args, true, None).await?;
        if !out.stdout.is_empty() || staged {
            return Ok(parse_unified_diff(file_path, staged, &out.stdout));
        }

        // For untracked files, synthesize a diff via `git diff --no-index -- /dev/null <file>`
        let full_path = repo_path.join(file_path);
        if full_path.is_file() {
            let no_index = self
                .cli
                .run(
                    Some(repo_path),
                    &[
                        "--no-optional-locks",
                        "diff",
                        "--no-index",
                        "--no-color",
                        "--",
                        "/dev/null",
                        file_path,
                    ],
                    true,
                    None,
                )
                .await?;
            // git diff --no-index exits 1 when files differ
            if no_index.status_code == 0 || no_index.status_code == 1 {
                return Ok(parse_unified_diff(file_path, false, &no_index.stdout));
            }
        }

        Ok(parse_unified_diff(file_path, staged, &[]))
    }

    async fn list_commits(&self, repo_path: &Path, limit: usize) -> Result<Vec<CommitSummary>, GitError> {
        let p = repo_path.to_path_buf();
        tokio::task::spawn_blocking(move || -> Result<Vec<CommitSummary>, GitError> {
            let repo = Repository::open(&p)
                .map_err(|e| GitError::NotAGitRepository(format!("{}: {e}", p.display())))?;
            let Ok(head) = repo.head() else {
                return Ok(Vec::new());
            };
            let Some(oid) = head.target() else {
                return Ok(Vec::new());
            };
            let mut revwalk = repo.revwalk().map_err(|e| GitError::Library(e.to_string()))?;
            revwalk
                .set_sorting(Sort::TOPOLOGICAL | Sort::TIME)
                .map_err(|e| GitError::Library(e.to_string()))?;
            revwalk.push(oid).map_err(|e| GitError::Library(e.to_string()))?;

            let mut out = Vec::new();
            for oid_res in revwalk.take(limit) {
                let c_oid = oid_res.map_err(|e| GitError::Library(e.to_string()))?;
                let commit = repo.find_commit(c_oid).map_err(|e| GitError::Library(e.to_string()))?;
                let full_oid = c_oid.to_string();
                let short_oid = full_oid.chars().take(7).collect();
                let parent_oids = commit.parent_ids().map(|id| id.to_string()).collect();
                out.push(CommitSummary {
                    oid: full_oid,
                    short_oid,
                    summary: commit.summary().unwrap_or("(无提交信息)").to_string(),
                    author_name: commit.author().name().unwrap_or("Unknown").to_string(),
                    author_email: commit.author().email().unwrap_or("").to_string(),
                    committed_at: format_git_time(commit.time().seconds()),
                    parent_oids,
                });
            }
            Ok(out)
        })
        .await
        .map_err(|e| GitError::Library(e.to_string()))?
    }

    async fn list_branches(&self, repo_path: &Path) -> Result<Vec<BranchInfo>, GitError> {
        let p = repo_path.to_path_buf();
        tokio::task::spawn_blocking(move || -> Result<Vec<BranchInfo>, GitError> {
            let repo = Repository::open(&p)
                .map_err(|e| GitError::NotAGitRepository(format!("{}: {e}", p.display())))?;
            let mut out = Vec::new();
            let branches = repo
                .branches(None)
                .map_err(|e| GitError::Library(e.to_string()))?;
            for item in branches {
                let Ok((branch, btype)) = item else { continue };
                let name = branch.name().ok().flatten().unwrap_or("").to_string();
                if name.is_empty() || name.ends_with("/HEAD") {
                    continue;
                }
                let is_head = branch.is_head();
                let is_remote = btype == BranchType::Remote;
                let target_oid = branch
                    .get()
                    .target()
                    .map(|o| o.to_string())
                    .unwrap_or_default();
                let upstream = branch
                    .upstream()
                    .ok()
                    .and_then(|u| u.name().ok().flatten().map(|s| s.to_string()));
                out.push(BranchInfo {
                    name,
                    is_head,
                    is_remote,
                    target_oid,
                    upstream,
                });
            }
            out.sort_by(|a, b| {
                a.is_remote
                    .cmp(&b.is_remote)
                    .then_with(|| (!a.is_head).cmp(&(!b.is_head)))
                    .then_with(|| a.name.cmp(&b.name))
            });
            Ok(out)
        })
        .await
        .map_err(|e| GitError::Library(e.to_string()))?
    }

    async fn list_remotes(&self, repo_path: &Path) -> Result<Vec<RemoteDescriptor>, GitError> {
        let p = repo_path.to_path_buf();
        tokio::task::spawn_blocking(move || -> Result<Vec<RemoteDescriptor>, GitError> {
            let repo = Repository::open(&p)
                .map_err(|e| GitError::NotAGitRepository(format!("{}: {e}", p.display())))?;
            let names = repo.remotes().map_err(|e| GitError::Library(e.to_string()))?;
            let mut out = Vec::new();
            for name_opt in names.iter() {
                let Some(name) = name_opt else { continue };
                if let Ok(remote) = repo.find_remote(name) {
                    let fetch_url = remote.url().unwrap_or("").to_string();
                    let push_url = remote.pushurl().unwrap_or(&fetch_url).to_string();
                    out.push(RemoteDescriptor {
                        name: name.to_string(),
                        fetch_url,
                        push_url,
                    });
                }
            }
            Ok(out)
        })
        .await
        .map_err(|e| GitError::Library(e.to_string()))?
    }

    async fn list_local_config(&self, repo_path: &Path) -> Result<Vec<GitConfigEntry>, GitError> {
        let out = self
            .cli
            .run_checked(
                Some(repo_path),
                &["--no-optional-locks", "config", "--local", "--list", "-z"],
                true,
                None,
            )
            .await?;
        let mut entries = Vec::new();
        for rec in out.stdout.split(|b| *b == 0) {
            if rec.is_empty() {
                continue;
            }
            let s = String::from_utf8_lossy(rec);
            if let Some((k, v)) = s.split_once('\n') {
                entries.push(GitConfigEntry {
                    key: k.to_string(),
                    value: v.to_string(),
                });
            }
        }
        Ok(entries)
    }

    async fn init_repo(&self, path: &Path, default_branch: &str) -> Result<(), GitError> {
        validate_non_flag_arg(default_branch, "默认分支名")?;
        tokio::fs::create_dir_all(path).await?;
        let _guard = self.locks.acquire_write_lock(path).await;
        self.cli
            .run_checked(Some(path), &["init", "-b", default_branch], false, None)
            .await?;
        Ok(())
    }

    async fn add_remote(&self, repo_path: &Path, name: &str, url: &str) -> Result<(), GitError> {
        validate_non_flag_arg(name, "Remote 名称")?;
        validate_non_flag_arg(url, "Remote URL")?;
        let _guard = self.locks.acquire_write_lock(repo_path).await;
        self.cli
            .run_checked(Some(repo_path), &["remote", "add", "--", name, url], false, None)
            .await?;
        Ok(())
    }

    async fn set_remote_url(
        &self,
        repo_path: &Path,
        name: &str,
        url: &str,
        push_only: bool,
    ) -> Result<(), GitError> {
        validate_non_flag_arg(name, "Remote 名称")?;
        validate_non_flag_arg(url, "Remote URL")?;
        let _guard = self.locks.acquire_write_lock(repo_path).await;
        let args: Vec<&str> = if push_only {
            vec!["remote", "set-url", "--push", "--", name, url]
        } else {
            vec!["remote", "set-url", "--", name, url]
        };
        self.cli
            .run_checked(Some(repo_path), &args, false, None)
            .await?;
        Ok(())
    }

    async fn rename_remote(
        &self,
        repo_path: &Path,
        old_name: &str,
        new_name: &str,
    ) -> Result<(), GitError> {
        validate_non_flag_arg(old_name, "原 Remote 名称")?;
        validate_non_flag_arg(new_name, "新 Remote 名称")?;
        let _guard = self.locks.acquire_write_lock(repo_path).await;
        self.cli
            .run_checked(
                Some(repo_path),
                &["remote", "rename", "--", old_name, new_name],
                false,
                None,
            )
            .await?;
        Ok(())
    }

    async fn remove_remote(&self, repo_path: &Path, name: &str) -> Result<(), GitError> {
        validate_non_flag_arg(name, "Remote 名称")?;
        let _guard = self.locks.acquire_write_lock(repo_path).await;
        self.cli
            .run_checked(Some(repo_path), &["remote", "remove", "--", name], false, None)
            .await?;
        Ok(())
    }

    async fn set_local_config(&self, repo_path: &Path, key: &str, value: &str) -> Result<(), GitError> {
        validate_non_flag_arg(key, "Git 配置键")?;
        let _guard = self.locks.acquire_write_lock(repo_path).await;
        self.cli
            .run_checked(Some(repo_path), &["config", "--local", "--", key, value], false, None)
            .await?;
        Ok(())
    }

    async fn fetch_remote_with_auth(
        &self,
        repo_path: &Path,
        remote_name: Option<&str>,
        auth: Option<&GitAuthContext>,
        cancel: CancellationToken,
    ) -> Result<String, GitError> {
        if let Some(rn) = remote_name {
            validate_non_flag_arg(rn, "Remote 名称")?;
        }
        let env = build_git_auth_env(auth);
        let _guard = self.locks.acquire_write_lock(repo_path).await;
        let out = match remote_name {
            Some(rn) => {
                self.cli
                    .run_checked_with_env(
                        Some(repo_path),
                        &["fetch", "--prune", "--", rn],
                        false,
                        &env,
                        Some(cancel),
                    )
                    .await?
            }
            None => {
                self.cli
                    .run_checked_with_env(
                        Some(repo_path),
                        &["fetch", "--all", "--prune"],
                        false,
                        &env,
                        Some(cancel),
                    )
                    .await?
            }
        };
        Ok(if !out.stderr.is_empty() {
            out.stderr
        } else {
            "Fetch 完成".to_string()
        })
    }

    async fn clone_repo(
        &self,
        url: &str,
        target_dir: &Path,
        auth: Option<&GitAuthContext>,
        cancel: CancellationToken,
    ) -> Result<(), GitError> {
        validate_non_flag_arg(url, "克隆 URL")?;
        if let Some(parent) = target_dir.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let target_str = target_dir.to_string_lossy().to_string();
        let env = build_git_auth_env(auth);
        let _guard = self.locks.acquire_write_lock(target_dir).await;
        self.cli
            .run_checked_with_env(
                None,
                &["clone", "--", url, &target_str],
                false,
                &env,
                Some(cancel),
            )
            .await?;
        Ok(())
    }

    async fn push_remote(
        &self,
        repo_path: &Path,
        remote_name: &str,
        branch: &str,
        set_upstream: bool,
        auth: Option<&GitAuthContext>,
        cancel: CancellationToken,
    ) -> Result<String, GitError> {
        self.push_remote_ex(repo_path, remote_name, branch, set_upstream, false, auth, cancel)
            .await
    }

    async fn push_remote_ex(
        &self,
        repo_path: &Path,
        remote_name: &str,
        branch: &str,
        set_upstream: bool,
        force_with_lease: bool,
        auth: Option<&GitAuthContext>,
        cancel: CancellationToken,
    ) -> Result<String, GitError> {
        validate_non_flag_arg(remote_name, "Remote 名称")?;
        validate_non_flag_arg(branch, "分支名")?;
        let env = build_git_auth_env(auth);
        let _guard = self.locks.acquire_write_lock(repo_path).await;
        let mut args = vec!["push"];
        if set_upstream {
            args.push("-u");
        }
        if force_with_lease {
            args.push("--force-with-lease");
        }
        args.push("--");
        args.push(remote_name);
        args.push(branch);
        let out = self
            .cli
            .run_checked_with_env(Some(repo_path), &args, false, &env, Some(cancel))
            .await?;
        Ok(if !out.stderr.is_empty() {
            out.stderr
        } else {
            "Push 完成".to_string()
        })
    }

    async fn pull_remote(
        &self,
        repo_path: &Path,
        remote_name: Option<&str>,
        strategy: &PullStrategy,
        auth: Option<&GitAuthContext>,
        cancel: CancellationToken,
    ) -> Result<String, GitError> {
        if let Some(rn) = remote_name {
            validate_non_flag_arg(rn, "Remote 名称")?;
        }
        let env = build_git_auth_env(auth);
        let _guard = self.locks.acquire_write_lock(repo_path).await;
        let mut args = vec!["pull"];
        match strategy {
            PullStrategy::Rebase => args.push("--rebase"),
            PullStrategy::FastForwardOnly => args.push("--ff-only"),
            PullStrategy::Merge => args.push("--no-rebase"),
        }
        if let Some(rn) = remote_name {
            args.push("--");
            args.push(rn);
        }
        let out = self
            .cli
            .run_checked_with_env(Some(repo_path), &args, false, &env, Some(cancel))
            .await?;
        Ok(if !out.stdout.is_empty() {
            out.stdout_lossy().trim().to_string()
        } else if !out.stderr.is_empty() {
            out.stderr
        } else {
            "Pull 完成".to_string()
        })
    }

    async fn stage_files(&self, repo_path: &Path, paths: &[String]) -> Result<(), GitError> {
        if paths.is_empty() {
            return Ok(());
        }
        for p in paths {
            validate_safe_rel_path(p)?;
        }
        let _guard = self.locks.acquire_write_lock(repo_path).await;
        let mut args: Vec<&str> = vec!["add", "--"];
        for p in paths {
            args.push(p.as_str());
        }
        self.cli
            .run_checked(Some(repo_path), &args, false, None)
            .await?;
        Ok(())
    }

    async fn stage_all(&self, repo_path: &Path) -> Result<(), GitError> {
        let _guard = self.locks.acquire_write_lock(repo_path).await;
        self.cli
            .run_checked(Some(repo_path), &["add", "-A"], false, None)
            .await?;
        Ok(())
    }

    async fn unstage_files(&self, repo_path: &Path, paths: &[String]) -> Result<(), GitError> {
        if paths.is_empty() {
            return Ok(());
        }
        for p in paths {
            validate_safe_rel_path(p)?;
        }
        let _guard = self.locks.acquire_write_lock(repo_path).await;
        let head_check = self
            .cli
            .run(Some(repo_path), &["rev-parse", "--verify", "HEAD"], true, None)
            .await?;
        let mut args: Vec<&str> = if head_check.status_code == 0 {
            vec!["reset", "HEAD", "--"]
        } else {
            vec!["rm", "--cached", "-r", "--ignore-unmatch", "--"]
        };
        for p in paths {
            args.push(p.as_str());
        }
        self.cli
            .run_checked(Some(repo_path), &args, false, None)
            .await?;
        Ok(())
    }

    async fn unstage_all(&self, repo_path: &Path) -> Result<(), GitError> {
        let _guard = self.locks.acquire_write_lock(repo_path).await;
        let head_check = self
            .cli
            .run(Some(repo_path), &["rev-parse", "--verify", "HEAD"], true, None)
            .await?;
        if head_check.status_code == 0 {
            self.cli
                .run_checked(Some(repo_path), &["reset", "HEAD"], false, None)
                .await?;
        } else {
            self.cli
                .run_checked(Some(repo_path), &["rm", "--cached", "-r", "--ignore-unmatch", "."], false, None)
                .await?;
        }
        Ok(())
    }

    async fn discard_files(
        &self,
        repo_path: &Path,
        tracked_paths: &[String],
        untracked_paths: &[String],
    ) -> Result<(), GitError> {
        for p in tracked_paths {
            validate_safe_rel_path(p)?;
        }
        for p in untracked_paths {
            validate_safe_rel_path(p)?;
        }
        let _guard = self.locks.acquire_write_lock(repo_path).await;
        if !tracked_paths.is_empty() {
            let mut args: Vec<&str> = vec!["checkout", "--"];
            for p in tracked_paths {
                args.push(p.as_str());
            }
            self.cli
                .run_checked(Some(repo_path), &args, false, None)
                .await?;
        }
        let repo_canon =
            std::fs::canonicalize(repo_path).unwrap_or_else(|_| repo_path.to_path_buf());
        for rel in untracked_paths {
            let full = repo_canon.join(rel);
            if !full.exists() {
                continue;
            }
            let target_canon = std::fs::canonicalize(&full).unwrap_or_else(|_| full.clone());
            if !target_canon.starts_with(&repo_canon) {
                return Err(GitError::UnsafeArgument(format!("禁止删除仓库外路径: {rel}")));
            }
            if trash::delete(&full).is_err() {
                if full.is_dir() {
                    std::fs::remove_dir_all(&full)?;
                } else {
                    std::fs::remove_file(&full)?;
                }
            }
        }
        Ok(())
    }

    async fn apply_partial_patch(
        &self,
        repo_path: &Path,
        req: &LinePatchRequest,
    ) -> Result<(), GitError> {
        validate_safe_rel_path(&req.file_path)?;
        let diff = self
            .get_file_diff(repo_path, &req.file_path, req.staged_source)
            .await?;
        let patch = build_partial_unified_patch(
            &diff,
            req.is_untracked,
            &req.direction,
            &req.selections,
        )?;
        let _guard = self.locks.acquire_write_lock(repo_path).await;
        let args: Vec<&str> = match req.direction {
            PatchDirection::Stage => {
                vec!["apply", "--cached", "--unidiff-zero", "--whitespace=nowarn", "-"]
            }
            PatchDirection::Unstage => vec![
                "apply",
                "--cached",
                "--reverse",
                "--unidiff-zero",
                "--whitespace=nowarn",
                "-",
            ],
            PatchDirection::Discard => {
                vec!["apply", "--reverse", "--unidiff-zero", "--whitespace=nowarn", "-"]
            }
        };
        self.cli
            .run_checked_with_stdin(Some(repo_path), &args, patch.as_bytes(), false)
            .await?;
        Ok(())
    }

    async fn commit(&self, repo_path: &Path, input: &CommitInput) -> Result<CommitSummary, GitError> {
        let summary = input.summary.trim();
        if summary.is_empty() {
            return Err(GitError::CommandFailed("提交摘要不能为空".into()));
        }
        let mut msg = summary.to_string();
        if let Some(desc) = input.description.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            msg.push_str("\n\n");
            msg.push_str(desc);
        }
        let trailers: Vec<String> = input
            .co_authors
            .iter()
            .map(|c| c.trim())
            .filter(|c| !c.is_empty())
            .map(|c| format!("Co-authored-by: {c}"))
            .collect();
        if !trailers.is_empty() {
            msg.push_str("\n\n");
            msg.push_str(&trailers.join("\n"));
        }
        msg.push('\n');

        let _guard = self.locks.acquire_write_lock(repo_path).await;
        let mut args = vec!["commit", "-F", "-"];
        if input.amend {
            args.push("--amend");
        }
        self.cli
            .run_checked_with_stdin(Some(repo_path), &args, msg.as_bytes(), false)
            .await?;

        let detail_out = self
            .cli
            .run_checked(
                Some(repo_path),
                &[
                    "--no-optional-locks",
                    "log",
                    "-1",
                    "--format=%H%x00%h%x00%s%x00%b%x00%an%x00%ae%x00%cI%x00%P",
                ],
                true,
                None,
            )
            .await?;
        parse_commit_format_record(&detail_out.stdout_lossy())
            .map(|(c, _)| c)
            .ok_or_else(|| GitError::CommandFailed("提交成功但读取 HEAD 元数据失败".into()))
    }

    async fn undo_last_commit(&self, repo_path: &Path) -> Result<UndoCommitOutcome, GitError> {
        let _guard = self.locks.acquire_write_lock(repo_path).await;
        let out = self
            .cli
            .run_checked(
                Some(repo_path),
                &[
                    "--no-optional-locks",
                    "log",
                    "-1",
                    "--format=%H%x00%h%x00%s%x00%b%x00%an%x00%ae%x00%cI%x00%P",
                ],
                true,
                None,
            )
            .await?;
        let (commit, body) = parse_commit_format_record(&out.stdout_lossy())
            .ok_or_else(|| GitError::CommandFailed("当前没有可撤销的提交".into()))?;

        if commit.parent_oids.is_empty() {
            // Root commit: detach HEAD back to unborn while keeping index & working tree staged
            self.cli
                .run_checked(Some(repo_path), &["update-ref", "-d", "HEAD"], false, None)
                .await?;
        } else {
            self.cli
                .run_checked(Some(repo_path), &["reset", "--soft", "HEAD~1"], false, None)
                .await?;
        }

        Ok(UndoCommitOutcome {
            undone_oid: commit.oid,
            summary: commit.summary,
            description: body,
        })
    }

    async fn revert_commit(
        &self,
        repo_path: &Path,
        commit_oid: &str,
    ) -> Result<CommitSummary, GitError> {
        validate_non_flag_arg(commit_oid, "Commit OID")?;
        let _guard = self.locks.acquire_write_lock(repo_path).await;
        self.cli
            .run_checked(
                Some(repo_path),
                &["revert", "--no-edit", commit_oid],
                false,
                None,
            )
            .await?;
        let out = self
            .cli
            .run_checked(
                Some(repo_path),
                &[
                    "--no-optional-locks",
                    "log",
                    "-1",
                    "--format=%H%x00%h%x00%s%x00%b%x00%an%x00%ae%x00%cI%x00%P",
                ],
                true,
                None,
            )
            .await?;
        parse_commit_format_record(&out.stdout_lossy())
            .map(|(c, _)| c)
            .ok_or_else(|| GitError::CommandFailed("Revert 后读取 HEAD 失败".into()))
    }

    async fn get_commit_detail(
        &self,
        repo_path: &Path,
        commit_oid: &str,
    ) -> Result<CommitDetail, GitError> {
        validate_non_flag_arg(commit_oid, "Commit OID")?;
        let meta = self
            .cli
            .run_checked(
                Some(repo_path),
                &[
                    "--no-optional-locks",
                    "show",
                    "--no-patch",
                    "--format=%H%x00%h%x00%s%x00%b%x00%an%x00%ae%x00%cI%x00%P",
                    commit_oid,
                ],
                true,
                None,
            )
            .await?;
        let (commit, body) = parse_commit_format_record(&meta.stdout_lossy())
            .ok_or_else(|| GitError::CommandFailed(format!("无法解析提交: {commit_oid}")))?;

        let tree_out = self
            .cli
            .run_checked(
                Some(repo_path),
                &[
                    "--no-optional-locks",
                    "diff-tree",
                    "--no-commit-id",
                    "--name-status",
                    "-r",
                    "-z",
                    "--root",
                    commit_oid,
                ],
                true,
                None,
            )
            .await?;
        let files = parse_name_status_z(&tree_out.stdout);
        Ok(CommitDetail {
            commit,
            body,
            files,
        })
    }

    async fn get_commit_file_diff(
        &self,
        repo_path: &Path,
        commit_oid: &str,
        file_path: &str,
    ) -> Result<ParsedDiff, GitError> {
        validate_non_flag_arg(commit_oid, "Commit OID")?;
        validate_safe_rel_path(file_path)?;
        let out = self
            .cli
            .run_checked(
                Some(repo_path),
                &[
                    "--no-optional-locks",
                    "show",
                    "--format=",
                    "--no-color",
                    commit_oid,
                    "--",
                    file_path,
                ],
                true,
                None,
            )
            .await?;
        Ok(parse_unified_diff(file_path, false, &out.stdout))
    }

    async fn manage_branch(&self, repo_path: &Path, action: &BranchAction) -> Result<(), GitError> {
        let _guard = self.locks.acquire_write_lock(repo_path).await;
        match action {
            BranchAction::Create {
                name,
                start_point,
                checkout,
            } => {
                validate_non_flag_arg(name, "分支名")?;
                if let Some(sp) = start_point.as_deref() {
                    validate_non_flag_arg(sp, "起点引用")?;
                }
                let mut args: Vec<&str> = if *checkout {
                    vec!["checkout", "-b", name]
                } else {
                    vec!["branch", name]
                };
                if let Some(sp) = start_point.as_deref() {
                    args.push(sp);
                }
                self.cli
                    .run_checked(Some(repo_path), &args, false, None)
                    .await?;
            }
            BranchAction::Switch { name } => {
                validate_non_flag_arg(name, "分支名")?;
                self.cli
                    .run_checked(Some(repo_path), &["checkout", name], false, None)
                    .await?;
            }
            BranchAction::Rename { old_name, new_name } => {
                validate_non_flag_arg(old_name, "原分支名")?;
                validate_non_flag_arg(new_name, "新分支名")?;
                self.cli
                    .run_checked(
                        Some(repo_path),
                        &["branch", "-m", old_name, new_name],
                        false,
                        None,
                    )
                    .await?;
            }
            BranchAction::Delete { name, force } => {
                validate_non_flag_arg(name, "分支名")?;
                let flag = if *force { "-D" } else { "-d" };
                self.cli
                    .run_checked(Some(repo_path), &["branch", flag, name], false, None)
                    .await?;
            }
        }
        Ok(())
    }

    async fn compare_branches(
        &self,
        repo_path: &Path,
        base_ref: &str,
        head_ref: &str,
    ) -> Result<BranchCompareResult, GitError> {
        validate_non_flag_arg(base_ref, "基准分支")?;
        validate_non_flag_arg(head_ref, "目标分支")?;

        let mb_out = self
            .cli
            .run(Some(repo_path), &["merge-base", base_ref, head_ref], true, None)
            .await?;
        let merge_base_oid = if mb_out.status_code == 0 {
            let s = mb_out.stdout_lossy().trim().to_string();
            if s.is_empty() { None } else { Some(s) }
        } else {
            None
        };

        let range = format!("{base_ref}...{head_ref}");
        let counts_out = self
            .cli
            .run_checked(
                Some(repo_path),
                &["--no-optional-locks", "rev-list", "--left-right", "--count", &range],
                true,
                None,
            )
            .await?;
        let count_str = counts_out.stdout_lossy();
        let mut count_parts = count_str.split_whitespace();
        let behind_count = count_parts
            .next()
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(0);
        let ahead_count = count_parts
            .next()
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(0);

        let log_range = format!("{base_ref}..{head_ref}");
        let log_out = self
            .cli
            .run_checked(
                Some(repo_path),
                &[
                    "--no-optional-locks",
                    "log",
                    "--max-count=100",
                    "--format=%H%x00%h%x00%s%x00%b%x00%an%x00%ae%x00%cI%x00%P%x1e",
                    &log_range,
                ],
                true,
                None,
            )
            .await?;
        let mut commits = Vec::new();
        for rec in log_out.stdout_lossy().split('\x1e') {
            if let Some((c, _)) = parse_commit_format_record(rec.trim_start_matches('\n')) {
                if !c.oid.is_empty() {
                    commits.push(c);
                }
            }
        }

        let diff_out = self
            .cli
            .run_checked(
                Some(repo_path),
                &["--no-optional-locks", "diff", "--name-status", "-z", &range],
                true,
                None,
            )
            .await?;
        let files = parse_name_status_z(&diff_out.stdout);

        Ok(BranchCompareResult {
            base_ref: base_ref.to_string(),
            head_ref: head_ref.to_string(),
            merge_base_oid,
            ahead_count,
            behind_count,
            commits,
            files,
        })
    }

    async fn history_rewrite(
        &self,
        repo_path: &Path,
        action: &HistoryRewriteAction,
    ) -> Result<HistoryOpOutcome, GitError> {
        let editor_env: Vec<(String, String)> = vec![
            ("GIT_EDITOR".into(), "true".into()),
            ("EDITOR".into(), "true".into()),
        ];

        let (args, default_ok_msg): (Vec<String>, &str) = match action {
            HistoryRewriteAction::Merge { target_ref, no_ff } => {
                validate_non_flag_arg(target_ref, "合并目标分支")?;
                let mut a = vec!["merge".into(), "--no-edit".into()];
                if *no_ff {
                    a.push("--no-ff".into());
                }
                a.push(target_ref.clone());
                (a, "合并完成")
            }
            HistoryRewriteAction::MergeContinue => {
                (vec!["merge".into(), "--continue".into()], "已继续完成合并")
            }
            HistoryRewriteAction::MergeAbort => {
                (vec!["merge".into(), "--abort".into()], "已中止合并")
            }
            HistoryRewriteAction::Rebase { upstream_ref } => {
                validate_non_flag_arg(upstream_ref, "变基目标分支")?;
                (vec!["rebase".into(), upstream_ref.clone()], "变基完成")
            }
            HistoryRewriteAction::RebaseContinue => {
                (vec!["rebase".into(), "--continue".into()], "已继续完成变基")
            }
            HistoryRewriteAction::RebaseSkip => {
                (vec!["rebase".into(), "--skip".into()], "已跳过当前变基提交")
            }
            HistoryRewriteAction::RebaseAbort => {
                (vec!["rebase".into(), "--abort".into()], "已中止变基")
            }
            HistoryRewriteAction::CherryPick { commit_oid } => {
                validate_non_flag_arg(commit_oid, "Commit OID")?;
                (vec!["cherry-pick".into(), commit_oid.clone()], "Cherry-pick 完成")
            }
            HistoryRewriteAction::CherryPickContinue => {
                (vec!["cherry-pick".into(), "--continue".into()], "已继续完成 Cherry-pick")
            }
            HistoryRewriteAction::CherryPickAbort => {
                (vec!["cherry-pick".into(), "--abort".into()], "已中止 Cherry-pick")
            }
        };

        let arg_refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
        let out = {
            let _guard = self.locks.acquire_write_lock(repo_path).await;
            self.cli
                .run_with_env(Some(repo_path), &arg_refs, false, &editor_env, None)
                .await?
        };

        let summary = self.inspect_summary(repo_path).await.unwrap_or_default();
        if out.status_code == 0 {
            let msg = out.stdout_lossy().trim().to_string();
            let final_msg = if !msg.is_empty() {
                msg
            } else if !out.stderr.is_empty() {
                out.stderr
            } else {
                default_ok_msg.to_string()
            };
            return Ok(HistoryOpOutcome {
                completed: true,
                has_conflicts: summary.conflicted_count > 0,
                operation_state: summary.operation_state,
                message: final_msg,
            });
        }

        if summary.conflicted_count > 0 || summary.operation_state != RepoOperationState::Normal {
            let conflict_msg = if !out.stderr.is_empty() {
                out.stderr
            } else {
                format!(
                    "检测到 {} 个冲突文件，请解决冲突后继续操作",
                    summary.conflicted_count
                )
            };
            return Ok(HistoryOpOutcome {
                completed: false,
                has_conflicts: true,
                operation_state: summary.operation_state,
                message: conflict_msg,
            });
        }

        let fallback_stdout = out.stdout_lossy();
        Err(classify_git_error(if !out.stderr.is_empty() {
            &out.stderr
        } else {
            &fallback_stdout
        }))
    }

    async fn inspect_conflicted_file(
        &self,
        repo_path: &Path,
        file_path: &str,
    ) -> Result<ConflictedFileDetail, GitError> {
        validate_safe_rel_path(file_path)?;
        let full = repo_path.join(file_path);
        if !full.exists() {
            return Ok(ConflictedFileDetail {
                file_path: file_path.to_string(),
                is_binary: false,
                is_deleted_side: true,
                raw_notice: Some(
                    "工作区中该文件不存在（可能一侧删除、另一侧修改），请选择「接受己方」或「接受对方」或直接标记为已解决。".into(),
                ),
                hunks: Vec::new(),
            });
        }
        let bytes = tokio::fs::read(&full).await?;
        Ok(parse_conflict_markers(file_path, &bytes))
    }

    async fn resolve_conflict(
        &self,
        repo_path: &Path,
        file_path: &str,
        strategy: &ConflictResolutionStrategy,
    ) -> Result<(), GitError> {
        validate_safe_rel_path(file_path)?;
        let _guard = self.locks.acquire_write_lock(repo_path).await;
        match strategy {
            ConflictResolutionStrategy::AcceptOurs => {
                let res = self
                    .cli
                    .run(Some(repo_path), &["checkout", "--ours", "--", file_path], false, None)
                    .await?;
                if res.status_code != 0 {
                    // May be deleted on ours side
                    let rm_res = self
                        .cli
                        .run(Some(repo_path), &["rm", "-f", "--", file_path], false, None)
                        .await?;
                    if rm_res.status_code != 0 {
                        return Err(classify_git_error(&res.stderr));
                    }
                    return Ok(());
                }
                self.cli
                    .run_checked(Some(repo_path), &["add", "--", file_path], false, None)
                    .await?;
            }
            ConflictResolutionStrategy::AcceptTheirs => {
                let res = self
                    .cli
                    .run(Some(repo_path), &["checkout", "--theirs", "--", file_path], false, None)
                    .await?;
                if res.status_code != 0 {
                    let rm_res = self
                        .cli
                        .run(Some(repo_path), &["rm", "-f", "--", file_path], false, None)
                        .await?;
                    if rm_res.status_code != 0 {
                        return Err(classify_git_error(&res.stderr));
                    }
                    return Ok(());
                }
                self.cli
                    .run_checked(Some(repo_path), &["add", "--", file_path], false, None)
                    .await?;
            }
            ConflictResolutionStrategy::ResolveHunks { decisions } => {
                let full = repo_path.join(file_path);
                let raw = tokio::fs::read(&full).await?;
                let resolved = apply_hunk_decisions(&raw, decisions)?;
                tokio::fs::write(&full, resolved).await?;
                self.cli
                    .run_checked(Some(repo_path), &["add", "--", file_path], false, None)
                    .await?;
            }
            ConflictResolutionStrategy::MarkResolved => {
                self.cli
                    .run_checked(Some(repo_path), &["add", "--", file_path], false, None)
                    .await?;
            }
        }
        Ok(())
    }

    async fn list_stashes(&self, repo_path: &Path) -> Result<Vec<StashEntry>, GitError> {
        let out = self
            .cli
            .run_checked(
                Some(repo_path),
                &[
                    "--no-optional-locks",
                    "stash",
                    "list",
                    "--format=%gd%x00%H%x00%gs%x00%cI",
                ],
                true,
                None,
            )
            .await?;
        let text = out.stdout_lossy();
        let mut entries = Vec::new();
        for (idx, line) in text.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let parts: Vec<&str> = line.split('\0').collect();
            if parts.len() < 3 {
                continue;
            }
            let stash_ref = parts[0].trim().to_string();
            let oid = parts[1].trim().to_string();
            let message = parts[2].trim().to_string();
            let committed_at = parts.get(3).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
            let branch = message
                .strip_prefix("WIP on ")
                .or_else(|| message.strip_prefix("On "))
                .and_then(|rest| rest.split_once(':'))
                .map(|(b, _)| b.trim().to_string());
            entries.push(StashEntry {
                index: idx,
                stash_ref,
                message,
                oid,
                branch,
                committed_at,
            });
        }
        Ok(entries)
    }

    async fn get_stash_diff(
        &self,
        repo_path: &Path,
        stash_ref: &str,
    ) -> Result<ParsedDiff, GitError> {
        validate_stash_ref(stash_ref)?;
        let out = self
            .cli
            .run_checked(
                Some(repo_path),
                &[
                    "--no-optional-locks",
                    "stash",
                    "show",
                    "-p",
                    "--include-untracked",
                    "--no-color",
                    stash_ref,
                ],
                true,
                None,
            )
            .await?;
        Ok(parse_unified_diff(stash_ref, false, &out.stdout))
    }

    async fn manage_stash(
        &self,
        repo_path: &Path,
        action: &StashAction,
    ) -> Result<String, GitError> {
        let _guard = self.locks.acquire_write_lock(repo_path).await;
        match action {
            StashAction::Push {
                message,
                include_untracked,
            } => {
                let mut args = vec!["stash", "push"];
                if *include_untracked {
                    args.push("-u");
                }
                let msg_trimmed = message.as_deref().map(str::trim).filter(|s| !s.is_empty());
                if let Some(m) = msg_trimmed {
                    args.push("-m");
                    args.push(m);
                }
                let out = self
                    .cli
                    .run_checked(Some(repo_path), &args, false, None)
                    .await?;
                Ok(out.stdout_lossy().trim().to_string())
            }
            StashAction::Apply { stash_ref } => {
                validate_stash_ref(stash_ref)?;
                let out = self
                    .cli
                    .run_checked(Some(repo_path), &["stash", "apply", stash_ref], false, None)
                    .await?;
                Ok(if out.stdout.is_empty() {
                    format!("已应用 {stash_ref}")
                } else {
                    out.stdout_lossy().trim().to_string()
                })
            }
            StashAction::Pop { stash_ref } => {
                validate_stash_ref(stash_ref)?;
                let out = self
                    .cli
                    .run_checked(Some(repo_path), &["stash", "pop", stash_ref], false, None)
                    .await?;
                Ok(if out.stdout.is_empty() {
                    format!("已弹出 {stash_ref}")
                } else {
                    out.stdout_lossy().trim().to_string()
                })
            }
            StashAction::Drop { stash_ref } => {
                validate_stash_ref(stash_ref)?;
                let out = self
                    .cli
                    .run_checked(Some(repo_path), &["stash", "drop", stash_ref], false, None)
                    .await?;
                Ok(if out.stdout.is_empty() {
                    format!("已删除 {stash_ref}")
                } else {
                    out.stdout_lossy().trim().to_string()
                })
            }
        }
    }

    async fn list_submodules(&self, repo_path: &Path) -> Result<Vec<SubmoduleInfo>, GitError> {
        let gm = repo_path.join(".gitmodules");
        if !gm.is_file() {
            return Ok(Vec::new());
        }
        let status_out = self
            .cli
            .run(Some(repo_path), &["--no-optional-locks", "submodule", "status"], true, None)
            .await?;
        let mut status_map: std::collections::HashMap<String, (String, String)> =
            std::collections::HashMap::new();
        for line in status_out.stdout_lossy().lines() {
            let Some(prefix) = line.chars().next() else {
                continue;
            };
            let rest = line[prefix.len_utf8()..].trim();
            let mut parts = rest.split_whitespace();
            let oid = parts.next().unwrap_or("").to_string();
            let path = parts.next().unwrap_or("").to_string();
            let state = match prefix {
                '-' => "uninitialized",
                '+' => "modified",
                'U' => "conflict",
                _ => "clean",
            };
            if !path.is_empty() {
                status_map.insert(path, (oid, state.to_string()));
            }
        }

        let p = repo_path.to_path_buf();
        tokio::task::spawn_blocking(move || -> Result<Vec<SubmoduleInfo>, GitError> {
            let repo = Repository::open(&p)
                .map_err(|e| GitError::NotAGitRepository(format!("{}: {e}", p.display())))?;
            let mut out = Vec::new();
            if let Ok(subs) = repo.submodules() {
                for sm in subs {
                    let name = sm.name().unwrap_or("").to_string();
                    let path = sm.path().to_string_lossy().to_string();
                    let url = sm.url().map(|s| s.to_string());
                    let (head_oid, status) = status_map
                        .remove(&path)
                        .map(|(o, s)| (if o.is_empty() { None } else { Some(o) }, s))
                        .unwrap_or_else(|| (sm.head_id().map(|o| o.to_string()), "unknown".into()));
                    out.push(SubmoduleInfo {
                        name,
                        path,
                        url,
                        head_oid,
                        status,
                    });
                }
            }
            Ok(out)
        })
        .await
        .map_err(|e| GitError::Library(e.to_string()))?
    }

    async fn update_submodules(
        &self,
        repo_path: &Path,
        auth: Option<&GitAuthContext>,
        cancel: CancellationToken,
    ) -> Result<String, GitError> {
        let env = build_git_auth_env(auth);
        let _guard = self.locks.acquire_write_lock(repo_path).await;
        let out = self
            .cli
            .run_checked_with_env(
                Some(repo_path),
                &["submodule", "update", "--init", "--recursive"],
                false,
                &env,
                Some(cancel),
            )
            .await?;
        Ok(if !out.stdout.is_empty() {
            out.stdout_lossy().trim().to_string()
        } else if !out.stderr.is_empty() {
            out.stderr
        } else {
            "Submodule 更新完成".into()
        })
    }

    async fn inspect_lfs(&self, repo_path: &Path) -> Result<LfsStatusInfo, GitError> {
        let ver_out = self.cli.run(Some(repo_path), &["lfs", "version"], true, None).await;
        let (installed, version) = match ver_out {
            Ok(o) if o.status_code == 0 => {
                let v = o.stdout_lossy().trim().to_string();
                (true, if v.is_empty() { None } else { Some(v) })
            }
            _ => (false, None),
        };

        let mut tracked_patterns = Vec::new();
        let gitattributes = repo_path.join(".gitattributes");
        if let Ok(content) = tokio::fs::read_to_string(gitattributes).await {
            for line in content.lines() {
                if line.contains("filter=lfs") {
                    if let Some(pat) = line.split_whitespace().next() {
                        tracked_patterns.push(pat.to_string());
                    }
                }
            }
        }
        let configured = !tracked_patterns.is_empty();

        let pointer_file_count = if installed && configured {
            self.cli
                .run(Some(repo_path), &["lfs", "ls-files"], true, None)
                .await
                .ok()
                .filter(|o| o.status_code == 0)
                .map(|o| {
                    o.stdout_lossy()
                        .lines()
                        .filter(|l| !l.trim().is_empty())
                        .count()
                })
                .unwrap_or(0)
        } else {
            0
        };

        Ok(LfsStatusInfo {
            installed,
            version,
            configured,
            tracked_patterns,
            pointer_file_count,
        })
    }

    async fn lfs_pull(
        &self,
        repo_path: &Path,
        auth: Option<&GitAuthContext>,
        cancel: CancellationToken,
    ) -> Result<String, GitError> {
        let env = build_git_auth_env(auth);
        let _guard = self.locks.acquire_write_lock(repo_path).await;
        let out = self
            .cli
            .run_checked_with_env(
                Some(repo_path),
                &["lfs", "pull"],
                false,
                &env,
                Some(cancel),
            )
            .await?;
        Ok(if !out.stdout.is_empty() {
            out.stdout_lossy().trim().to_string()
        } else if !out.stderr.is_empty() {
            out.stderr
        } else {
            "Git LFS Pull 完成".into()
        })
    }

    async fn fetch_pr_branch(
        &self,
        repo_path: &Path,
        remote_name: &str,
        pr_number: u64,
        local_branch: &str,
        auth: Option<&GitAuthContext>,
        cancel: CancellationToken,
    ) -> Result<String, GitError> {
        validate_non_flag_arg(remote_name, "Remote 名称")?;
        validate_non_flag_arg(local_branch, "本地分支名")?;
        let env = build_git_auth_env(auth);
        let refspec = format!("pull/{pr_number}/head:{local_branch}");
        let _guard = self.locks.acquire_write_lock(repo_path).await;
        self.cli
            .run_checked_with_env(
                Some(repo_path),
                &["fetch", "--", remote_name, &refspec],
                false,
                &env,
                Some(cancel),
            )
            .await?;
        self.cli
            .run_checked(Some(repo_path), &["checkout", local_branch], false, None)
            .await?;
        Ok(format!("已检出 PR #{pr_number} 到分支 {local_branch}"))
    }

    async fn diagnose_locks(&self, repo_path: &Path) -> Result<Vec<RepoLockInfo>, GitError> {
        let p = repo_path.to_path_buf();
        tokio::task::spawn_blocking(move || -> Result<Vec<RepoLockInfo>, GitError> {
            let repo = Repository::open(&p)
                .map_err(|e| GitError::NotAGitRepository(format!("{}: {e}", p.display())))?;
            let git_dir = repo.path();
            let candidates = ["index.lock", "HEAD.lock", "packed-refs.lock", "config.lock"];
            let now = std::time::SystemTime::now();
            let mut found = Vec::new();
            for name in candidates {
                let full = git_dir.join(name);
                if let Ok(meta) = std::fs::metadata(&full) {
                    let age_secs = meta
                        .modified()
                        .ok()
                        .and_then(|m| now.duration_since(m).ok())
                        .map(|d| d.as_secs())
                        .unwrap_or(0);
                    found.push(RepoLockInfo {
                        file_name: name.to_string(),
                        full_path: full.to_string_lossy().to_string(),
                        age_secs,
                        size_bytes: meta.len(),
                    });
                }
            }
            Ok(found)
        })
        .await
        .map_err(|e| GitError::Library(e.to_string()))?
    }

    async fn clear_stale_locks(&self, repo_path: &Path) -> Result<Vec<String>, GitError> {
        let _guard = self.locks.acquire_write_lock(repo_path).await;
        let p = repo_path.to_path_buf();
        tokio::task::spawn_blocking(move || -> Result<Vec<String>, GitError> {
            let repo = Repository::open(&p)
                .map_err(|e| GitError::NotAGitRepository(format!("{}: {e}", p.display())))?;
            let git_dir = repo.path();
            let candidates = ["index.lock", "HEAD.lock", "packed-refs.lock", "config.lock"];
            let mut removed = Vec::new();
            for name in candidates {
                let full = git_dir.join(name);
                if full.is_file() {
                    std::fs::remove_file(&full)?;
                    removed.push(name.to_string());
                }
            }
            Ok(removed)
        })
        .await
        .map_err(|e| GitError::Library(e.to_string()))?
    }

    async fn get_global_identity(&self) -> Result<GlobalGitIdentity, GitError> {
        let env = self.global_env();
        let name_out = self
            .cli
            .run_with_env(
                None,
                &["config", "--global", "--get", "user.name"],
                true,
                &env,
                None,
            )
            .await?;
        let email_out = self
            .cli
            .run_with_env(
                None,
                &["config", "--global", "--get", "user.email"],
                true,
                &env,
                None,
            )
            .await?;
        let user_name = if name_out.status_code == 0 {
            let s = name_out.stdout_lossy().trim().to_string();
            if s.is_empty() { None } else { Some(s) }
        } else {
            None
        };
        let user_email = if email_out.status_code == 0 {
            let s = email_out.stdout_lossy().trim().to_string();
            if s.is_empty() { None } else { Some(s) }
        } else {
            None
        };
        Ok(GlobalGitIdentity {
            user_name,
            user_email,
        })
    }

    async fn set_global_identity(&self, user_name: &str, user_email: &str) -> Result<(), GitError> {
        let name = user_name.trim();
        let email = user_email.trim();
        if name.is_empty() || name.contains('\0') {
            return Err(GitError::UnsafeArgument("全局 user.name 不能为空或包含空字节".into()));
        }
        if email.is_empty() || email.contains('\0') {
            return Err(GitError::UnsafeArgument("全局 user.email 不能为空或包含空字节".into()));
        }
        let env = self.global_env();
        self.cli
            .run_checked_with_env(
                None,
                &["config", "--global", "--", "user.name", name],
                false,
                &env,
                None,
            )
            .await?;
        self.cli
            .run_checked_with_env(
                None,
                &["config", "--global", "--", "user.email", email],
                false,
                &env,
                None,
            )
            .await?;
        Ok(())
    }

    async fn git_version(&self) -> Result<String, GitError> {
        let out = self.cli.run_checked(None, &["--version"], true, None).await?;
        Ok(out.stdout_lossy().trim().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command as StdCommand;
    use tempfile::TempDir;

    fn run_git(dir: &Path, args: &[&str]) {
        let status = StdCommand::new("git")
            .current_dir(dir)
            .args(args)
            .env("GIT_AUTHOR_NAME", "Tester")
            .env("GIT_AUTHOR_EMAIL", "test@repodock.dev")
            .env("GIT_COMMITTER_NAME", "Tester")
            .env("GIT_COMMITTER_EMAIL", "test@repodock.dev")
            .status()
            .unwrap();
        assert!(status.success(), "git {:?} failed", args);
    }

    #[tokio::test]
    async fn inspects_real_repo_status_diff_commits_and_fingerprint() {
        let tmp = TempDir::new().unwrap();
        let repo_dir = tmp.path().join("sample-repo");
        let engine = HybridGitEngine::new();
        engine.init_repo(&repo_dir, "main").await.unwrap();

        // Empty repo gets marker fingerprint
        let empty_fp = engine.compute_fingerprint(&repo_dir, true).await.unwrap();
        assert!(empty_fp.unwrap().starts_with("marker:"));

        // Create initial commit with Unicode filename & content
        let file = repo_dir.join("说明文档.md");
        std::fs::write(&file, "line1\nline2\n").unwrap();
        run_git(&repo_dir, &["add", "."]);
        run_git(&repo_dir, &["commit", "-m", "initial commit"]);

        let root_fp = engine.compute_fingerprint(&repo_dir, true).await.unwrap();
        assert!(root_fp.unwrap().starts_with("root:"));

        // Modify tracked file + add untracked file
        std::fs::write(&file, "line1\nline2 modified\nline3\n").unwrap();
        std::fs::write(repo_dir.join("hello world.txt"), "new untracked").unwrap();

        let summary = engine.inspect_summary(&repo_dir).await.unwrap();
        assert_eq!(summary.head_branch.as_deref(), Some("main"));
        assert_eq!(summary.unstaged_count, 1);
        assert_eq!(summary.untracked_count, 1);
        assert_eq!(summary.last_commit_summary.as_deref(), Some("initial commit"));

        let changes = engine.get_working_changes(&repo_dir).await.unwrap();
        assert_eq!(changes.len(), 2);

        let diff = engine.get_file_diff(&repo_dir, "说明文档.md", false).await.unwrap();
        assert_eq!(diff.additions, 2);
        assert_eq!(diff.deletions, 1);
        assert!(!diff.is_binary);

        let commits = engine.list_commits(&repo_dir, 10).await.unwrap();
        assert_eq!(commits.len(), 1);
        assert_eq!(commits[0].summary, "initial commit");
    }

    #[tokio::test]
    async fn blocks_flag_injection_and_manages_remotes_and_config() {
        let tmp = TempDir::new().unwrap();
        let repo_dir = tmp.path().join("sec-repo");
        let engine = HybridGitEngine::new();
        engine.init_repo(&repo_dir, "main").await.unwrap();

        // Flag injection must be rejected
        assert!(engine
            .add_remote(&repo_dir, "--upload-pack=evil", "https://github.com/a/b.git")
            .await
            .is_err());
        assert!(engine
            .set_local_config(&repo_dir, "--global", "oops")
            .await
            .is_err());

        engine
            .add_remote(&repo_dir, "origin", "https://github.com/acme/sec.git")
            .await
            .unwrap();
        engine
            .set_remote_url(&repo_dir, "origin", "git@github.com:acme/sec.git", false)
            .await
            .unwrap();
        let remotes = engine.list_remotes(&repo_dir).await.unwrap();
        assert_eq!(remotes.len(), 1);
        assert_eq!(remotes[0].fetch_url, "git@github.com:acme/sec.git");

        engine
            .set_local_config(&repo_dir, "user.name", "RepoDock Bot")
            .await
            .unwrap();
        let cfg = engine.list_local_config(&repo_dir).await.unwrap();
        assert!(cfg.iter().any(|e| e.key == "user.name" && e.value == "RepoDock Bot"));

        engine.remove_remote(&repo_dir, "origin").await.unwrap();
        assert!(engine.list_remotes(&repo_dir).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn builds_host_scoped_auth_env_and_pushes_clones_bare_repo() {
        let env = build_git_auth_env(Some(&GitAuthContext {
            host: "GitHub.com".into(),
            username: "x-access-token".into(),
            secret: "ghp_secret123".into(),
        }));
        assert_eq!(env.len(), 3);
        assert_eq!(env[1].1, "http.https://github.com/.extraheader");
        assert!(env[2].1.starts_with("AUTHORIZATION: basic "));

        let tmp = TempDir::new().unwrap();
        let bare = tmp.path().join("origin.git");
        let work_a = tmp.path().join("work-a");
        let work_b = tmp.path().join("work-b");

        let status = StdCommand::new("git")
            .args(["init", "--bare", bare.to_str().unwrap()])
            .status()
            .unwrap();
        assert!(status.success());

        let engine = HybridGitEngine::new();
        engine.init_repo(&work_a, "main").await.unwrap();
        std::fs::write(work_a.join("hello.txt"), "phase2").unwrap();
        run_git(&work_a, &["add", "."]);
        run_git(&work_a, &["commit", "-m", "init"]);
        engine
            .add_remote(&work_a, "origin", bare.to_str().unwrap())
            .await
            .unwrap();
        engine
            .push_remote(&work_a, "origin", "main", true, None, CancellationToken::new())
            .await
            .unwrap();

        engine
            .clone_repo(bare.to_str().unwrap(), &work_b, None, CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(std::fs::read_to_string(work_b.join("hello.txt")).unwrap(), "phase2");
    }

    #[tokio::test]
    async fn partial_line_stage_unstage_commit_amend_undo_revert_and_unborn() {
        let tmp = TempDir::new().unwrap();
        let repo = tmp.path().join("vc-repo");
        let engine = HybridGitEngine::new();
        engine.init_repo(&repo, "main").await.unwrap();
        engine.set_local_config(&repo, "user.name", "Tester").await.unwrap();
        engine.set_local_config(&repo, "user.email", "test@repodock.dev").await.unwrap();

        // Unborn branch stage + unstage (uses git rm --cached instead of failing git reset HEAD)
        std::fs::write(repo.join("notes.txt"), "line1\nline2\nline3\n").unwrap();
        engine.stage_files(&repo, &["notes.txt".into()]).await.unwrap();
        assert_eq!(engine.inspect_summary(&repo).await.unwrap().staged_count, 1);
        engine.unstage_files(&repo, &["notes.txt".into()]).await.unwrap();
        assert_eq!(engine.inspect_summary(&repo).await.unwrap().staged_count, 0);

        // Partial line staging of a brand-new untracked file (only first 2 lines!)
        let untracked_diff = engine.get_file_diff(&repo, "notes.txt", false).await.unwrap();
        assert_eq!(untracked_diff.hunks.len(), 1);
        engine
            .apply_partial_patch(
                &repo,
                &LinePatchRequest {
                    file_path: "notes.txt".into(),
                    staged_source: false,
                    is_untracked: true,
                    direction: PatchDirection::Stage,
                    selections: vec![repodock_core::models::HunkLineSelection {
                        hunk_index: 0,
                        line_indices: vec![0, 1],
                    }],
                },
            )
            .await
            .unwrap();
        let staged_diff = engine.get_file_diff(&repo, "notes.txt", true).await.unwrap();
        assert_eq!(staged_diff.additions, 2);

        // Commit initial, amend, then undo root commit cleanly
        let c1 = engine
            .commit(
                &repo,
                &CommitInput {
                    summary: "feat: first".into(),
                    description: Some("body line".into()),
                    amend: false,
                    co_authors: vec!["Pair <pair@repodock.dev>".into()],
                },
            )
            .await
            .unwrap();
        assert_eq!(c1.summary, "feat: first");

        let c1_amend = engine
            .commit(
                &repo,
                &CommitInput {
                    summary: "feat: first amended".into(),
                    description: None,
                    amend: true,
                    co_authors: vec![],
                },
            )
            .await
            .unwrap();
        assert_eq!(c1_amend.summary, "feat: first amended");

        let undone = engine.undo_last_commit(&repo).await.unwrap();
        assert_eq!(undone.summary, "feat: first amended");
        assert_eq!(engine.list_commits(&repo, 10).await.unwrap().len(), 0);

        // Stage all & commit 2 commits, then test partial line discard, commit detail, and revert
        engine.stage_all(&repo).await.unwrap();
        engine
            .commit(
                &repo,
                &CommitInput {
                    summary: "init all".into(),
                    description: None,
                    amend: false,
                    co_authors: vec![],
                },
            )
            .await
            .unwrap();

        std::fs::write(repo.join("notes.txt"), "line1\nline2\nline3\nline4\n").unwrap();
        engine.stage_all(&repo).await.unwrap();
        let c2 = engine
            .commit(
                &repo,
                &CommitInput {
                    summary: "add line4".into(),
                    description: Some("detail body".into()),
                    amend: false,
                    co_authors: vec![],
                },
            )
            .await
            .unwrap();

        let detail = engine.get_commit_detail(&repo, &c2.oid).await.unwrap();
        assert_eq!(detail.files.len(), 1);
        assert_eq!(detail.files[0].path, "notes.txt");
        let hdiff = engine.get_commit_file_diff(&repo, &c2.oid, "notes.txt").await.unwrap();
        assert_eq!(hdiff.additions, 1);

        let rev = engine.revert_commit(&repo, &c2.oid).await.unwrap();
        assert!(rev.summary.starts_with("Revert"));

        // Branch CRUD + Compare
        engine
            .manage_branch(
                &repo,
                &BranchAction::Create {
                    name: "feature/x".into(),
                    start_point: None,
                    checkout: true,
                },
            )
            .await
            .unwrap();
        std::fs::write(repo.join("feat.txt"), "hello").unwrap();
        engine.stage_all(&repo).await.unwrap();
        engine
            .commit(
                &repo,
                &CommitInput {
                    summary: "feat x".into(),
                    description: None,
                    amend: false,
                    co_authors: vec![],
                },
            )
            .await
            .unwrap();

        let cmp = engine.compare_branches(&repo, "main", "feature/x").await.unwrap();
        assert_eq!(cmp.ahead_count, 1);
        assert_eq!(cmp.behind_count, 0);
        assert_eq!(cmp.files.len(), 1);

        // Partial line discard test on tracked modification
        std::fs::write(repo.join("notes.txt"), "line1\nline2\nline3\ndiscard-me\n").unwrap();
        let mod_diff = engine.get_file_diff(&repo, "notes.txt", false).await.unwrap();
        let added_idx = mod_diff.hunks[0]
            .lines
            .iter()
            .position(|l| l.kind == repodock_core::models::DiffLineKind::Added)
            .unwrap();
        engine
            .apply_partial_patch(
                &repo,
                &LinePatchRequest {
                    file_path: "notes.txt".into(),
                    staged_source: false,
                    is_untracked: false,
                    direction: PatchDirection::Discard,
                    selections: vec![repodock_core::models::HunkLineSelection {
                        hunk_index: 0,
                        line_indices: vec![added_idx],
                    }],
                },
            )
            .await
            .unwrap();
        assert_eq!(
            std::fs::read_to_string(repo.join("notes.txt")).unwrap(),
            "line1\nline2\nline3\n"
        );
    }

    #[tokio::test]
    async fn merge_conflict_resolution_and_continue() {
        let tmp = TempDir::new().unwrap();
        let repo = tmp.path().join("conflict-repo");
        let engine = HybridGitEngine::new();
        engine.init_repo(&repo, "main").await.unwrap();
        engine.set_local_config(&repo, "user.name", "Tester").await.unwrap();
        engine.set_local_config(&repo, "user.email", "test@repodock.dev").await.unwrap();

        std::fs::write(repo.join("app.txt"), "line1\nbase\nline3\n").unwrap();
        engine.stage_all(&repo).await.unwrap();
        engine
            .commit(
                &repo,
                &CommitInput {
                    summary: "base".into(),
                    description: None,
                    amend: false,
                    co_authors: vec![],
                },
            )
            .await
            .unwrap();

        engine
            .manage_branch(
                &repo,
                &BranchAction::Create {
                    name: "topic".into(),
                    start_point: None,
                    checkout: true,
                },
            )
            .await
            .unwrap();
        std::fs::write(repo.join("app.txt"), "line1\ntopic-change\nline3\n").unwrap();
        engine.stage_all(&repo).await.unwrap();
        engine
            .commit(
                &repo,
                &CommitInput {
                    summary: "topic".into(),
                    description: None,
                    amend: false,
                    co_authors: vec![],
                },
            )
            .await
            .unwrap();

        engine
            .manage_branch(&repo, &BranchAction::Switch { name: "main".into() })
            .await
            .unwrap();
        std::fs::write(repo.join("app.txt"), "line1\nmain-change\nline3\n").unwrap();
        engine.stage_all(&repo).await.unwrap();
        engine
            .commit(
                &repo,
                &CommitInput {
                    summary: "main".into(),
                    description: None,
                    amend: false,
                    co_authors: vec![],
                },
            )
            .await
            .unwrap();

        let outcome = engine
            .history_rewrite(
                &repo,
                &HistoryRewriteAction::Merge {
                    target_ref: "topic".into(),
                    no_ff: true,
                },
            )
            .await
            .unwrap();
        assert!(!outcome.completed);
        assert!(outcome.has_conflicts);
        assert_eq!(outcome.operation_state, RepoOperationState::Merging);

        let detail = engine.inspect_conflicted_file(&repo, "app.txt").await.unwrap();
        assert_eq!(detail.hunks.len(), 1);
        assert_eq!(detail.hunks[0].ours_lines, vec!["main-change"]);
        assert_eq!(detail.hunks[0].theirs_lines, vec!["topic-change"]);

        engine
            .resolve_conflict(
                &repo,
                "app.txt",
                &ConflictResolutionStrategy::ResolveHunks {
                    decisions: vec![repodock_core::models::ConflictHunkDecision {
                        hunk_index: 0,
                        choice: repodock_core::models::ConflictChoice::BothOursFirst,
                    }],
                },
            )
            .await
            .unwrap();

        let cont = engine
            .history_rewrite(&repo, &HistoryRewriteAction::MergeContinue)
            .await
            .unwrap();
        assert!(cont.completed);
        assert!(!cont.has_conflicts);
        assert_eq!(cont.operation_state, RepoOperationState::Normal);
        assert_eq!(
            std::fs::read_to_string(repo.join("app.txt")).unwrap(),
            "line1\nmain-change\ntopic-change\nline3\n"
        );
    }

    #[tokio::test]
    async fn stash_lifecycle_security_and_lock_recovery() {
        let tmp = TempDir::new().unwrap();
        let repo = tmp.path().join("ops-repo");
        let engine = HybridGitEngine::new();
        engine.init_repo(&repo, "main").await.unwrap();
        engine.set_local_config(&repo, "user.name", "Tester").await.unwrap();
        engine.set_local_config(&repo, "user.email", "test@repodock.dev").await.unwrap();

        std::fs::write(repo.join("a.txt"), "v1\n").unwrap();
        engine.stage_all(&repo).await.unwrap();
        engine
            .commit(
                &repo,
                &CommitInput {
                    summary: "init".into(),
                    description: None,
                    amend: false,
                    co_authors: vec![],
                },
            )
            .await
            .unwrap();

        // Security checks: malicious stash_ref & path traversal discard
        assert!(engine
            .manage_stash(
                &repo,
                &StashAction::Drop {
                    stash_ref: "--all".into(),
                },
            )
            .await
            .is_err());
        assert!(engine
            .discard_files(&repo, &[], &["../evil.txt".into()])
            .await
            .is_err());

        // Stash push with untracked -> list -> diff -> pop
        std::fs::write(repo.join("a.txt"), "v2\n").unwrap();
        std::fs::write(repo.join("temp.txt"), "untracked\n").unwrap();
        engine
            .manage_stash(
                &repo,
                &StashAction::Push {
                    message: Some("save wip".into()),
                    include_untracked: true,
                },
            )
            .await
            .unwrap();
        assert!(!repo.join("temp.txt").exists());

        let stashes = engine.list_stashes(&repo).await.unwrap();
        assert_eq!(stashes.len(), 1);
        assert!(stashes[0].message.contains("save wip"));

        let sdiff = engine.get_stash_diff(&repo, "stash@{0}").await.unwrap();
        assert!(sdiff.additions > 0);

        engine
            .manage_stash(
                &repo,
                &StashAction::Pop {
                    stash_ref: "stash@{0}".into(),
                },
            )
            .await
            .unwrap();
        assert!(repo.join("temp.txt").exists());
        assert_eq!(std::fs::read_to_string(repo.join("a.txt")).unwrap(), "v2\n");

        // Stale lock diagnose & cleanup
        std::fs::write(repo.join(".git/index.lock"), "stale").unwrap();
        let locks = engine.diagnose_locks(&repo).await.unwrap();
        assert_eq!(locks.len(), 1);
        assert_eq!(locks[0].file_name, "index.lock");

        let cleared = engine.clear_stale_locks(&repo).await.unwrap();
        assert_eq!(cleared, vec!["index.lock"]);
        assert!(engine.diagnose_locks(&repo).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn reads_and_writes_isolated_global_git_identity_and_version() {
        let tmp = TempDir::new().unwrap();
        let cfg_path = tmp.path().join("test.gitconfig");
        let engine = HybridGitEngine::with_global_config(cfg_path);

        let initial = engine.get_global_identity().await.unwrap();
        assert!(initial.user_name.is_none());
        assert!(initial.user_email.is_none());

        engine
            .set_global_identity("RepoDock User", "user@repodock.dev")
            .await
            .unwrap();
        let updated = engine.get_global_identity().await.unwrap();
        assert_eq!(updated.user_name.as_deref(), Some("RepoDock User"));
        assert_eq!(updated.user_email.as_deref(), Some("user@repodock.dev"));

        let ver = engine.git_version().await.unwrap();
        assert!(ver.to_ascii_lowercase().contains("git version"));
    }
}

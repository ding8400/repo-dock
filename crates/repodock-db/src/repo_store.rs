use repodock_core::error::AppResult;
use repodock_core::models::{
    AccountSyncReport, HostingProvider, LocalHealthState, LocalRemoteBinding, LocalRepository,
    LocalStatusSummary, RemoteRepository, RemoteSyncState, RemoteVisibility, RepoOperationState,
};
use repodock_core::url_norm::normalize_git_url;
use rusqlite::{params, OptionalExtension, Row};
use uuid::Uuid;

use crate::{map_sql_err, Database};

fn map_local_repo(row: &Row<'_>) -> rusqlite::Result<LocalRepository> {
    Ok(LocalRepository {
        id: row.get("id")?,
        canonical_path: row.get("canonical_path")?,
        display_name: row.get("display_name")?,
        repo_fingerprint: row.get("repo_fingerprint")?,
        health_state: LocalHealthState::from_str_lossy(&row.get::<_, String>("health_state")?),
        is_favorite: row.get::<_, i64>("is_favorite")? != 0,
        group_name: row.get("group_name")?,
        notes: row.get("notes")?,
        last_opened_at: row.get("last_opened_at")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

fn map_remote_repo(row: &Row<'_>) -> rusqlite::Result<RemoteRepository> {
    let topics_raw: String = row.get("topics_json")?;
    let topics: Vec<String> = serde_json::from_str(&topics_raw).unwrap_or_default();
    Ok(RemoteRepository {
        id: row.get("id")?,
        account_id: row.get("account_id")?,
        provider: HostingProvider::from_str_lossy(&row.get::<_, String>("provider")?),
        host: row.get("host")?,
        provider_repo_id: row.get("provider_repo_id")?,
        owner_login: row.get("owner_login")?,
        name: row.get("name")?,
        full_name: row.get("full_name")?,
        description: row.get("description")?,
        clone_url_https: row.get("clone_url_https")?,
        clone_url_ssh: row.get("clone_url_ssh")?,
        visibility: RemoteVisibility::from_str_lossy(&row.get::<_, String>("visibility")?),
        default_branch: row.get("default_branch")?,
        is_archived: row.get::<_, i64>("is_archived")? != 0,
        is_fork: row.get::<_, i64>("is_fork")? != 0,
        viewer_permission: row.get("viewer_permission")?,
        topics,
        primary_language: row.get("primary_language")?,
        stargazers_count: row.get("stargazers_count")?,
        forks_count: row.get("forks_count")?,
        open_issues_count: row.get("open_issues_count")?,
        sync_state: RemoteSyncState::from_str_lossy(&row.get::<_, String>("sync_state")?),
        pushed_at: row.get("pushed_at")?,
        synced_at: row.get("synced_at")?,
    })
}

pub(crate) fn map_local_remote(row: &Row<'_>) -> rusqlite::Result<LocalRemoteBinding> {
    Ok(LocalRemoteBinding {
        id: row.get("id")?,
        local_repo_id: row.get("local_repo_id")?,
        remote_name: row.get("remote_name")?,
        fetch_url: row.get("fetch_url")?,
        push_url: row.get("push_url")?,
        normalized_key: row.get("normalized_key")?,
        remote_repo_id: row.get("remote_repo_id")?,
        provider_hint: HostingProvider::from_str_lossy(&row.get::<_, String>("provider_hint")?),
    })
}

pub(crate) fn map_status(row: &Row<'_>) -> rusqlite::Result<LocalStatusSummary> {
    Ok(LocalStatusSummary {
        local_repo_id: Some(row.get("local_repo_id")?),
        head_branch: row.get("head_branch")?,
        head_oid: row.get("head_oid")?,
        is_detached: row.get::<_, i64>("is_detached")? != 0,
        upstream_ref: row.get("upstream_ref")?,
        ahead_count: row.get("ahead_count")?,
        behind_count: row.get("behind_count")?,
        staged_count: row.get("staged_count")?,
        unstaged_count: row.get("unstaged_count")?,
        untracked_count: row.get("untracked_count")?,
        conflicted_count: row.get("conflicted_count")?,
        stash_count: row.get("stash_count")?,
        operation_state: RepoOperationState::from_str_lossy(
            &row.get::<_, String>("operation_state")?,
        ),
        has_lfs: row.get::<_, i64>("has_lfs")? != 0,
        has_submodules: row.get::<_, i64>("has_submodules")? != 0,
        last_commit_summary: row.get("last_commit_summary")?,
        last_commit_at: row.get("last_commit_at")?,
        checked_at: row.get("checked_at")?,
    })
}

impl Database {
    pub fn upsert_local_repo(&self, repo: &LocalRepository) -> AppResult<LocalRepository> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO local_repositories (
                    id, canonical_path, display_name, repo_fingerprint, health_state,
                    is_favorite, group_name, notes, last_opened_at, created_at, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                ON CONFLICT(canonical_path) DO UPDATE SET
                    display_name = excluded.display_name,
                    repo_fingerprint = COALESCE(excluded.repo_fingerprint, local_repositories.repo_fingerprint),
                    health_state = excluded.health_state,
                    updated_at = excluded.updated_at",
                params![
                    repo.id,
                    repo.canonical_path,
                    repo.display_name,
                    repo.repo_fingerprint,
                    repo.health_state.as_str(),
                    if repo.is_favorite { 1 } else { 0 },
                    repo.group_name,
                    repo.notes,
                    repo.last_opened_at,
                    repo.created_at,
                    repo.updated_at,
                ],
            )
            .map_err(map_sql_err)?;

            let saved = conn
                .query_row(
                    "SELECT * FROM local_repositories WHERE canonical_path = ?1",
                    params![repo.canonical_path],
                    map_local_repo,
                )
                .map_err(map_sql_err)?;
            self.refresh_fts_for_local_conn(conn, &saved.id)?;
            Ok(saved)
        })
    }

    pub fn get_local_repo(&self, id: &str) -> AppResult<Option<LocalRepository>> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT * FROM local_repositories WHERE id = ?1",
                params![id],
                map_local_repo,
            )
            .optional()
            .map_err(map_sql_err)
        })
    }

    pub fn get_local_repo_by_path(&self, canonical_path: &str) -> AppResult<Option<LocalRepository>> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT * FROM local_repositories WHERE canonical_path = ?1",
                params![canonical_path],
                map_local_repo,
            )
            .optional()
            .map_err(map_sql_err)
        })
    }

    pub fn list_all_local_repos(&self) -> AppResult<Vec<LocalRepository>> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare("SELECT * FROM local_repositories ORDER BY display_name ASC")
                .map_err(map_sql_err)?;
            let rows = stmt
                .query_map([], map_local_repo)
                .map_err(map_sql_err)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(map_sql_err)?;
            Ok(rows)
        })
    }

    pub fn list_missing_local_repos(&self) -> AppResult<Vec<LocalRepository>> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare("SELECT * FROM local_repositories WHERE health_state = 'path_missing'")
                .map_err(map_sql_err)?;
            let rows = stmt
                .query_map([], map_local_repo)
                .map_err(map_sql_err)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(map_sql_err)?;
            Ok(rows)
        })
    }

    pub fn update_local_path_and_name(
        &self,
        id: &str,
        new_canonical_path: &str,
        new_display_name: &str,
        health_state: LocalHealthState,
    ) -> AppResult<LocalRepository> {
        let now = chrono::Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE local_repositories
                 SET canonical_path = ?2, display_name = ?3, health_state = ?4, updated_at = ?5
                 WHERE id = ?1",
                params![id, new_canonical_path, new_display_name, health_state.as_str(), now],
            )
            .map_err(map_sql_err)?;
            self.refresh_fts_for_local_conn(conn, id)?;
            conn.query_row(
                "SELECT * FROM local_repositories WHERE id = ?1",
                params![id],
                map_local_repo,
            )
            .map_err(map_sql_err)
        })
    }

    pub fn set_local_health(&self, id: &str, health_state: LocalHealthState) -> AppResult<()> {
        let now = chrono::Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE local_repositories SET health_state = ?2, updated_at = ?3 WHERE id = ?1",
                params![id, health_state.as_str(), now],
            )
            .map_err(map_sql_err)?;
            Ok(())
        })
    }

    pub fn set_local_favorite(&self, id: &str, is_favorite: bool) -> AppResult<()> {
        let now = chrono::Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE local_repositories SET is_favorite = ?2, updated_at = ?3 WHERE id = ?1",
                params![id, if is_favorite { 1 } else { 0 }, now],
            )
            .map_err(map_sql_err)?;
            Ok(())
        })
    }

    pub fn set_local_group(&self, id: &str, group_name: Option<&str>) -> AppResult<()> {
        let now = chrono::Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE local_repositories SET group_name = ?2, updated_at = ?3 WHERE id = ?1",
                params![id, group_name, now],
            )
            .map_err(map_sql_err)?;
            Ok(())
        })
    }

    pub fn touch_local_opened(&self, id: &str) -> AppResult<()> {
        let now = chrono::Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE local_repositories SET last_opened_at = ?2, updated_at = ?2 WHERE id = ?1",
                params![id, now],
            )
            .map_err(map_sql_err)?;
            Ok(())
        })
    }

    /// Removes ONLY the application database record. Never touches disk files.
    pub fn delete_local_repo_record(&self, id: &str) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "DELETE FROM collection_items WHERE target_type = 'local' AND target_id = ?1",
                params![id],
            )
            .map_err(map_sql_err)?;
            conn.execute(
                "DELETE FROM entity_tags WHERE target_type = 'local' AND target_id = ?1",
                params![id],
            )
            .map_err(map_sql_err)?;
            conn.execute(
                "DELETE FROM repo_search_fts WHERE entity_key = ?1",
                params![format!("local:{id}")],
            )
            .map_err(map_sql_err)?;
            conn.execute("DELETE FROM local_repositories WHERE id = ?1", params![id])
                .map_err(map_sql_err)?;
            Ok(())
        })
    }

    pub fn upsert_remote_repo(&self, repo: &RemoteRepository) -> AppResult<RemoteRepository> {
        let normalized_key = normalize_git_url(&repo.clone_url_https)
            .map(|n| n.canonical_key)
            .unwrap_or_else(|| format!("{}/{}", repo.host, repo.full_name).to_ascii_lowercase());
        let topics_json = serde_json::to_string(&repo.topics).unwrap_or_else(|_| "[]".into());
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO remote_repositories (
                    id, account_id, provider, host, provider_repo_id, owner_login, name, full_name,
                    description, clone_url_https, clone_url_ssh, normalized_key, visibility,
                    default_branch, is_archived, is_fork, viewer_permission, topics_json,
                    primary_language, stargazers_count, forks_count, open_issues_count,
                    sync_state, pushed_at, synced_at
                ) VALUES (
                    ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8,
                    ?9, ?10, ?11, ?12, ?13,
                    ?14, ?15, ?16, ?17, ?18,
                    ?19, ?20, ?21, ?22,
                    ?23, ?24, ?25
                )
                ON CONFLICT(host, provider_repo_id) DO UPDATE SET
                    account_id = excluded.account_id,
                    owner_login = excluded.owner_login,
                    name = excluded.name,
                    full_name = excluded.full_name,
                    description = excluded.description,
                    clone_url_https = excluded.clone_url_https,
                    clone_url_ssh = excluded.clone_url_ssh,
                    normalized_key = excluded.normalized_key,
                    visibility = excluded.visibility,
                    default_branch = excluded.default_branch,
                    is_archived = excluded.is_archived,
                    is_fork = excluded.is_fork,
                    viewer_permission = excluded.viewer_permission,
                    topics_json = excluded.topics_json,
                    primary_language = excluded.primary_language,
                    stargazers_count = excluded.stargazers_count,
                    forks_count = excluded.forks_count,
                    open_issues_count = excluded.open_issues_count,
                    sync_state = excluded.sync_state,
                    pushed_at = excluded.pushed_at,
                    synced_at = excluded.synced_at",
                params![
                    repo.id,
                    repo.account_id,
                    repo.provider.as_str(),
                    repo.host,
                    repo.provider_repo_id,
                    repo.owner_login,
                    repo.name,
                    repo.full_name,
                    repo.description,
                    repo.clone_url_https,
                    repo.clone_url_ssh,
                    normalized_key,
                    repo.visibility.as_str(),
                    repo.default_branch,
                    if repo.is_archived { 1 } else { 0 },
                    if repo.is_fork { 1 } else { 0 },
                    repo.viewer_permission,
                    topics_json,
                    repo.primary_language,
                    repo.stargazers_count,
                    repo.forks_count,
                    repo.open_issues_count,
                    repo.sync_state.as_str(),
                    repo.pushed_at,
                    repo.synced_at,
                ],
            )
            .map_err(map_sql_err)?;

            let saved = conn
                .query_row(
                    "SELECT * FROM remote_repositories WHERE host = ?1 AND provider_repo_id = ?2",
                    params![repo.host, repo.provider_repo_id],
                    map_remote_repo,
                )
                .map_err(map_sql_err)?;

            // Auto-link any existing local_remotes sharing the same canonical URL key
            conn.execute(
                "UPDATE local_remotes SET remote_repo_id = ?1 WHERE normalized_key = ?2",
                params![saved.id, normalized_key],
            )
            .map_err(map_sql_err)?;
            self.refresh_fts_for_remote_conn(conn, &saved.id)?;
            Ok(saved)
        })
    }

    pub fn replace_local_remotes(
        &self,
        local_repo_id: &str,
        remotes: &[(String, String, String)], // (name, fetch_url, push_url)
    ) -> AppResult<Vec<LocalRemoteBinding>> {
        self.with_conn(|conn| {
            conn.execute(
                "DELETE FROM local_remotes WHERE local_repo_id = ?1",
                params![local_repo_id],
            )
            .map_err(map_sql_err)?;

            let mut out = Vec::new();
            for (name, fetch_url, push_url) in remotes {
                let parsed = normalize_git_url(fetch_url);
                let normalized_key = parsed.as_ref().map(|p| p.canonical_key.clone());
                let provider_hint = parsed
                    .map(|p| p.provider_hint)
                    .unwrap_or(HostingProvider::GenericGit);

                let linked_remote_id: Option<String> = if let Some(ref key) = normalized_key {
                    conn.query_row(
                        "SELECT id FROM remote_repositories WHERE normalized_key = ?1 LIMIT 1",
                        params![key],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(map_sql_err)?
                } else {
                    None
                };

                let id = Uuid::new_v4().to_string();
                conn.execute(
                    "INSERT INTO local_remotes (
                        id, local_repo_id, remote_name, fetch_url, push_url,
                        normalized_key, remote_repo_id, provider_hint
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![
                        id,
                        local_repo_id,
                        name,
                        fetch_url,
                        push_url,
                        normalized_key,
                        linked_remote_id,
                        provider_hint.as_str(),
                    ],
                )
                .map_err(map_sql_err)?;

                out.push(LocalRemoteBinding {
                    id,
                    local_repo_id: local_repo_id.to_string(),
                    remote_name: name.clone(),
                    fetch_url: fetch_url.clone(),
                    push_url: push_url.clone(),
                    normalized_key,
                    remote_repo_id: linked_remote_id,
                    provider_hint,
                });
            }
            self.refresh_fts_for_local_conn(conn, local_repo_id)?;
            Ok(out)
        })
    }

    pub fn list_local_remotes(&self, local_repo_id: &str) -> AppResult<Vec<LocalRemoteBinding>> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare("SELECT * FROM local_remotes WHERE local_repo_id = ?1 ORDER BY CASE WHEN remote_name = 'origin' THEN 0 ELSE 1 END, remote_name ASC")
                .map_err(map_sql_err)?;
            let rows = stmt
                .query_map(params![local_repo_id], map_local_remote)
                .map_err(map_sql_err)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(map_sql_err)?;
            Ok(rows)
        })
    }

    pub fn upsert_status_cache(
        &self,
        local_repo_id: &str,
        status: &LocalStatusSummary,
    ) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO local_status_cache (
                    local_repo_id, head_branch, head_oid, is_detached, upstream_ref,
                    ahead_count, behind_count, staged_count, unstaged_count, untracked_count,
                    conflicted_count, stash_count, operation_state, has_lfs, has_submodules,
                    last_commit_summary, last_commit_at, checked_at
                ) VALUES (
                    ?1, ?2, ?3, ?4, ?5,
                    ?6, ?7, ?8, ?9, ?10,
                    ?11, ?12, ?13, ?14, ?15,
                    ?16, ?17, ?18
                )
                ON CONFLICT(local_repo_id) DO UPDATE SET
                    head_branch = excluded.head_branch,
                    head_oid = excluded.head_oid,
                    is_detached = excluded.is_detached,
                    upstream_ref = excluded.upstream_ref,
                    ahead_count = excluded.ahead_count,
                    behind_count = excluded.behind_count,
                    staged_count = excluded.staged_count,
                    unstaged_count = excluded.unstaged_count,
                    untracked_count = excluded.untracked_count,
                    conflicted_count = excluded.conflicted_count,
                    stash_count = excluded.stash_count,
                    operation_state = excluded.operation_state,
                    has_lfs = excluded.has_lfs,
                    has_submodules = excluded.has_submodules,
                    last_commit_summary = excluded.last_commit_summary,
                    last_commit_at = excluded.last_commit_at,
                    checked_at = excluded.checked_at",
                params![
                    local_repo_id,
                    status.head_branch,
                    status.head_oid,
                    if status.is_detached { 1 } else { 0 },
                    status.upstream_ref,
                    status.ahead_count,
                    status.behind_count,
                    status.staged_count,
                    status.unstaged_count,
                    status.untracked_count,
                    status.conflicted_count,
                    status.stash_count,
                    status.operation_state.as_str(),
                    if status.has_lfs { 1 } else { 0 },
                    if status.has_submodules { 1 } else { 0 },
                    status.last_commit_summary,
                    status.last_commit_at,
                    status.checked_at,
                ],
            )
            .map_err(map_sql_err)?;
            Ok(())
        })
    }

    pub fn get_status_cache(&self, local_repo_id: &str) -> AppResult<Option<LocalStatusSummary>> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT * FROM local_status_cache WHERE local_repo_id = ?1",
                params![local_repo_id],
                map_status,
            )
            .optional()
            .map_err(map_sql_err)
        })
    }

    pub(crate) fn get_linked_remote_for_local_conn(
        conn: &rusqlite::Connection,
        local_repo_id: &str,
    ) -> AppResult<Option<RemoteRepository>> {
        conn.query_row(
            "SELECT r.* FROM local_remotes lr
             JOIN remote_repositories r ON r.id = lr.remote_repo_id
             WHERE lr.local_repo_id = ?1
             ORDER BY CASE WHEN lr.remote_name = 'origin' THEN 0 ELSE 1 END, lr.remote_name ASC
             LIMIT 1",
            params![local_repo_id],
            map_remote_repo,
        )
        .optional()
        .map_err(map_sql_err)
    }

    pub fn get_linked_remote_for_local(
        &self,
        local_repo_id: &str,
    ) -> AppResult<Option<RemoteRepository>> {
        self.with_conn(|conn| Self::get_linked_remote_for_local_conn(conn, local_repo_id))
    }

    pub fn list_all_remote_repos(&self) -> AppResult<Vec<RemoteRepository>> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare("SELECT * FROM remote_repositories ORDER BY full_name ASC")
                .map_err(map_sql_err)?;
            let rows = stmt
                .query_map([], map_remote_repo)
                .map_err(map_sql_err)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(map_sql_err)?;
            Ok(rows)
        })
    }

    pub fn get_remote_repo(&self, id: &str) -> AppResult<Option<RemoteRepository>> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT * FROM remote_repositories WHERE id = ?1",
                params![id],
                map_remote_repo,
            )
            .optional()
            .map_err(map_sql_err)
        })
    }

    pub fn list_local_clones_for_remote(
        &self,
        remote_repo_id: &str,
    ) -> AppResult<Vec<LocalRepository>> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT DISTINCT l.* FROM local_repositories l
                     JOIN local_remotes lr ON lr.local_repo_id = l.id
                     WHERE lr.remote_repo_id = ?1
                     ORDER BY l.display_name ASC",
                )
                .map_err(map_sql_err)?;
            let rows = stmt
                .query_map(params![remote_repo_id], map_local_repo)
                .map_err(map_sql_err)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(map_sql_err)?;
            Ok(rows)
        })
    }

    /// Deletes ONLY the remote repository database record and unlinks any local clones.
    /// Local repository records and disk files are completely untouched.
    pub fn delete_remote_repo_record(&self, id: &str) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE local_remotes SET remote_repo_id = NULL WHERE remote_repo_id = ?1",
                params![id],
            )
            .map_err(map_sql_err)?;
            conn.execute(
                "DELETE FROM collection_items WHERE target_type = 'remote' AND target_id = ?1",
                params![id],
            )
            .map_err(map_sql_err)?;
            conn.execute(
                "DELETE FROM entity_tags WHERE target_type = 'remote' AND target_id = ?1",
                params![id],
            )
            .map_err(map_sql_err)?;
            conn.execute(
                "DELETE FROM repo_search_fts WHERE entity_key = ?1",
                params![format!("remote:{id}")],
            )
            .map_err(map_sql_err)?;
            conn.execute("DELETE FROM remote_repositories WHERE id = ?1", params![id])
                .map_err(map_sql_err)?;
            Ok(())
        })
    }

    /// Reconciles synced remote repositories for an account using immutable `(host, provider_repo_id)`.
    /// Detects renames, ownership transfers, and remote deletions while preserving internal IDs,
    /// tags, collections, and local clone links.
    pub fn reconcile_account_remote_repos(
        &self,
        account_id: &str,
        host: &str,
        incoming: &[RemoteRepository],
        mark_absent_deleted: bool,
        used_fallback_rest: bool,
    ) -> AppResult<AccountSyncReport> {
        let host_norm = host.to_ascii_lowercase();
        let existing_for_host: std::collections::HashMap<String, RemoteRepository> = self
            .list_all_remote_repos()?
            .into_iter()
            .filter(|r| r.host.eq_ignore_ascii_case(&host_norm))
            .map(|r| (r.provider_repo_id.clone(), r))
            .collect();

        let mut seen_provider_ids = std::collections::HashSet::new();
        let mut renamed_count = 0usize;
        let mut transferred_count = 0usize;
        let mut added_or_updated = 0usize;

        for raw in incoming {
            seen_provider_ids.insert(raw.provider_repo_id.clone());
            let mut repo = raw.clone();
            repo.account_id = Some(account_id.to_string());
            repo.host = host_norm.clone();

            if let Some(prev) = existing_for_host.get(&repo.provider_repo_id) {
                repo.id = prev.id.clone();
                if !prev.owner_login.eq_ignore_ascii_case(&repo.owner_login) {
                    repo.sync_state = RemoteSyncState::Transferred;
                    transferred_count += 1;
                } else if !prev.name.eq_ignore_ascii_case(&repo.name) {
                    repo.sync_state = RemoteSyncState::Renamed;
                    renamed_count += 1;
                } else {
                    repo.sync_state = RemoteSyncState::Active;
                }
            } else {
                repo.sync_state = RemoteSyncState::Active;
            }

            let saved = self.upsert_remote_repo(&repo)?;
            // Preserve local clone links by existing remote_repo_id even when URL changed after rename/transfer
            if let Some(prev) = existing_for_host.get(&repo.provider_repo_id) {
                if !prev.full_name.eq_ignore_ascii_case(&saved.full_name) {
                    self.with_conn(|conn| {
                        conn.execute(
                            "UPDATE local_remotes SET remote_repo_id = ?1 WHERE remote_repo_id = ?2",
                            params![saved.id, prev.id],
                        )
                        .map_err(map_sql_err)?;
                        Ok(())
                    })?;
                }
            }
            added_or_updated += 1;
        }

        let mut marked_deleted_count = 0usize;
        if mark_absent_deleted {
            for prev in existing_for_host.values() {
                if prev.account_id.as_deref() == Some(account_id)
                    && prev.sync_state != RemoteSyncState::DeletedOnRemote
                    && !seen_provider_ids.contains(&prev.provider_repo_id)
                {
                    self.with_conn(|conn| {
                        conn.execute(
                            "UPDATE remote_repositories SET sync_state = 'deleted_on_remote' WHERE id = ?1",
                            params![prev.id],
                        )
                        .map_err(map_sql_err)?;
                        Ok(())
                    })?;
                    marked_deleted_count += 1;
                }
            }
        }

        Ok(AccountSyncReport {
            account_id: account_id.to_string(),
            host: host_norm,
            total_fetched: incoming.len(),
            added_or_updated,
            renamed_count,
            transferred_count,
            marked_deleted_count,
            used_fallback_rest,
        })
    }

    pub(crate) fn refresh_fts_for_local_conn(
        &self,
        conn: &rusqlite::Connection,
        local_repo_id: &str,
    ) -> AppResult<()> {
        let entity_key = format!("local:{local_repo_id}");
        conn.execute(
            "DELETE FROM repo_search_fts WHERE entity_key = ?1",
            params![entity_key],
        )
        .map_err(map_sql_err)?;

        let local_opt = conn
            .query_row(
                "SELECT * FROM local_repositories WHERE id = ?1",
                params![local_repo_id],
                map_local_repo,
            )
            .optional()
            .map_err(map_sql_err)?;

        if let Some(local) = local_opt {
            let linked = Self::get_linked_remote_for_local_conn(conn, local_repo_id)?;
            let mut tag_stmt = conn
                .prepare(
                    "SELECT t.name FROM entity_tags et
                     JOIN tags t ON t.id = et.tag_id
                     WHERE et.target_type = 'local' AND et.target_id = ?1",
                )
                .map_err(map_sql_err)?;
            let tags = tag_stmt
                .query_map(params![local_repo_id], |r| r.get::<_, String>(0))
                .map_err(map_sql_err)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(map_sql_err)?
                .join(" ");

            let description = linked
                .as_ref()
                .and_then(|r| r.description.clone())
                .unwrap_or_default();
            let topics = linked
                .as_ref()
                .map(|r| r.topics.join(" "))
                .unwrap_or_default();
            let name = match &linked {
                Some(r) => format!("{} {}", local.display_name, r.full_name),
                None => local.display_name.clone(),
            };

            conn.execute(
                "INSERT INTO repo_search_fts (entity_key, name, path_or_url, description, topics, tags)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    entity_key,
                    name,
                    local.canonical_path,
                    description,
                    topics,
                    tags
                ],
            )
            .map_err(map_sql_err)?;
        }
        Ok(())
    }

    pub(crate) fn refresh_fts_for_remote_conn(
        &self,
        conn: &rusqlite::Connection,
        remote_repo_id: &str,
    ) -> AppResult<()> {
        let entity_key = format!("remote:{remote_repo_id}");
        conn.execute(
            "DELETE FROM repo_search_fts WHERE entity_key = ?1",
            params![entity_key],
        )
        .map_err(map_sql_err)?;

        let remote_opt = conn
            .query_row(
                "SELECT * FROM remote_repositories WHERE id = ?1",
                params![remote_repo_id],
                map_remote_repo,
            )
            .optional()
            .map_err(map_sql_err)?;

        if let Some(remote) = remote_opt {
            conn.execute(
                "INSERT INTO repo_search_fts (entity_key, name, path_or_url, description, topics, tags)
                 VALUES (?1, ?2, ?3, ?4, ?5, '')",
                params![
                    entity_key,
                    remote.full_name,
                    remote.clone_url_https,
                    remote.description.unwrap_or_default(),
                    remote.topics.join(" "),
                ],
            )
            .map_err(map_sql_err)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use repodock_core::models::Account;

    fn sample_remote(id: &str, provider_repo_id: &str, owner: &str, name: &str) -> RemoteRepository {
        let now = chrono::Utc::now().to_rfc3339();
        let full_name = format!("{owner}/{name}");
        RemoteRepository {
            id: id.into(),
            account_id: Some("acc-1".into()),
            provider: HostingProvider::GitHub,
            host: "github.com".into(),
            provider_repo_id: provider_repo_id.into(),
            owner_login: owner.into(),
            name: name.into(),
            full_name: full_name.clone(),
            description: None,
            clone_url_https: format!("https://github.com/{full_name}.git"),
            clone_url_ssh: format!("git@github.com:{full_name}.git"),
            visibility: RemoteVisibility::Private,
            default_branch: "main".into(),
            is_archived: false,
            is_fork: false,
            viewer_permission: "ADMIN".into(),
            topics: vec![],
            primary_language: Some("Rust".into()),
            stargazers_count: 0,
            forks_count: 0,
            open_issues_count: 0,
            sync_state: RemoteSyncState::Active,
            pushed_at: Some(now.clone()),
            synced_at: now,
        }
    }

    #[test]
    fn reconciles_remote_rename_transfer_and_deletion_preserving_local_links() {
        let db = Database::open_in_memory().unwrap();
        let now = chrono::Utc::now().to_rfc3339();
        db.upsert_account(&Account {
            id: "acc-1".into(),
            provider: HostingProvider::GitHub,
            host: "github.com".into(),
            user_id: "100".into(),
            login: "acme".into(),
            display_name: None,
            avatar_url: None,
            keyring_ref: "acc:github.com:100".into(),
            scopes: vec!["repo".into()],
            created_at: now.clone(),
            updated_at: now.clone(),
        })
        .unwrap();

        let r_old = db
            .upsert_remote_repo(&sample_remote("r-1", "9001", "acme", "old-name"))
            .unwrap();
        let _r_gone = db
            .upsert_remote_repo(&sample_remote("r-2", "9002", "acme", "deleted-soon"))
            .unwrap();

        let local = db
            .upsert_local_repo(&LocalRepository {
                id: "l-1".into(),
                canonical_path: "/work/old-name".into(),
                display_name: "old-name".into(),
                repo_fingerprint: Some("fp-1".into()),
                health_state: LocalHealthState::Healthy,
                is_favorite: false,
                group_name: None,
                notes: None,
                last_opened_at: None,
                created_at: now.clone(),
                updated_at: now,
            })
            .unwrap();

        db.replace_local_remotes(
            &local.id,
            &[(
                "origin".into(),
                "https://github.com/acme/old-name.git".into(),
                "https://github.com/acme/old-name.git".into(),
            )],
        )
        .unwrap();

        // Sync sees r-1 renamed to new-name, and r-2 absent (deleted on remote)
        let report = db
            .reconcile_account_remote_repos(
                "acc-1",
                "github.com",
                &[sample_remote("temp-id", "9001", "acme", "new-name")],
                true,
                false,
            )
            .unwrap();
        assert_eq!(report.renamed_count, 1);
        assert_eq!(report.marked_deleted_count, 1);

        let updated_r1 = db.get_remote_repo(&r_old.id).unwrap().unwrap();
        assert_eq!(updated_r1.full_name, "acme/new-name");
        assert_eq!(updated_r1.sync_state, RemoteSyncState::Renamed);

        let clones = db.list_local_clones_for_remote(&r_old.id).unwrap();
        assert_eq!(clones.len(), 1);
        assert_eq!(clones[0].id, local.id);

        let deleted_r2 = db.get_remote_repo("r-2").unwrap().unwrap();
        assert_eq!(deleted_r2.sync_state, RemoteSyncState::DeletedOnRemote);
    }
}

use repodock_core::error::AppResult;
use rusqlite::Connection;

use crate::map_sql_err;

const SCHEMA_V1: &str = r#"
CREATE TABLE IF NOT EXISTS schema_migrations (
    version INTEGER PRIMARY KEY,
    applied_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS accounts (
    id TEXT PRIMARY KEY,
    provider TEXT NOT NULL,
    host TEXT NOT NULL,
    user_id TEXT NOT NULL,
    login TEXT NOT NULL,
    display_name TEXT,
    avatar_url TEXT,
    keyring_ref TEXT NOT NULL,
    scopes_json TEXT NOT NULL DEFAULT '[]',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(host, user_id)
);

CREATE TABLE IF NOT EXISTS remote_repositories (
    id TEXT PRIMARY KEY,
    account_id TEXT REFERENCES accounts(id) ON DELETE SET NULL,
    provider TEXT NOT NULL,
    host TEXT NOT NULL,
    provider_repo_id TEXT NOT NULL,
    owner_login TEXT NOT NULL,
    name TEXT NOT NULL,
    full_name TEXT NOT NULL,
    description TEXT,
    clone_url_https TEXT NOT NULL,
    clone_url_ssh TEXT NOT NULL,
    normalized_key TEXT NOT NULL,
    visibility TEXT NOT NULL DEFAULT 'private',
    default_branch TEXT NOT NULL DEFAULT 'main',
    is_archived INTEGER NOT NULL DEFAULT 0,
    is_fork INTEGER NOT NULL DEFAULT 0,
    viewer_permission TEXT NOT NULL DEFAULT 'READ',
    topics_json TEXT NOT NULL DEFAULT '[]',
    primary_language TEXT,
    stargazers_count INTEGER NOT NULL DEFAULT 0,
    forks_count INTEGER NOT NULL DEFAULT 0,
    open_issues_count INTEGER NOT NULL DEFAULT 0,
    sync_state TEXT NOT NULL DEFAULT 'active',
    pushed_at TEXT,
    synced_at TEXT NOT NULL,
    UNIQUE(host, provider_repo_id)
);

CREATE INDEX IF NOT EXISTS idx_remote_normalized_key ON remote_repositories(normalized_key);
CREATE INDEX IF NOT EXISTS idx_remote_full_name ON remote_repositories(full_name);

CREATE TABLE IF NOT EXISTS local_repositories (
    id TEXT PRIMARY KEY,
    canonical_path TEXT NOT NULL UNIQUE,
    display_name TEXT NOT NULL,
    repo_fingerprint TEXT,
    health_state TEXT NOT NULL DEFAULT 'healthy',
    is_favorite INTEGER NOT NULL DEFAULT 0,
    group_name TEXT,
    notes TEXT,
    last_opened_at TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_local_fingerprint ON local_repositories(repo_fingerprint);
CREATE INDEX IF NOT EXISTS idx_local_health ON local_repositories(health_state);

CREATE TABLE IF NOT EXISTS local_remotes (
    id TEXT PRIMARY KEY,
    local_repo_id TEXT NOT NULL REFERENCES local_repositories(id) ON DELETE CASCADE,
    remote_name TEXT NOT NULL,
    fetch_url TEXT NOT NULL,
    push_url TEXT NOT NULL,
    normalized_key TEXT,
    remote_repo_id TEXT REFERENCES remote_repositories(id) ON DELETE SET NULL,
    provider_hint TEXT NOT NULL DEFAULT 'generic_git',
    UNIQUE(local_repo_id, remote_name)
);

CREATE INDEX IF NOT EXISTS idx_local_remotes_key ON local_remotes(normalized_key);
CREATE INDEX IF NOT EXISTS idx_local_remotes_remote_id ON local_remotes(remote_repo_id);

CREATE TABLE IF NOT EXISTS local_status_cache (
    local_repo_id TEXT PRIMARY KEY REFERENCES local_repositories(id) ON DELETE CASCADE,
    head_branch TEXT,
    head_oid TEXT,
    is_detached INTEGER NOT NULL DEFAULT 0,
    upstream_ref TEXT,
    ahead_count INTEGER NOT NULL DEFAULT 0,
    behind_count INTEGER NOT NULL DEFAULT 0,
    staged_count INTEGER NOT NULL DEFAULT 0,
    unstaged_count INTEGER NOT NULL DEFAULT 0,
    untracked_count INTEGER NOT NULL DEFAULT 0,
    conflicted_count INTEGER NOT NULL DEFAULT 0,
    stash_count INTEGER NOT NULL DEFAULT 0,
    operation_state TEXT NOT NULL DEFAULT 'normal',
    has_lfs INTEGER NOT NULL DEFAULT 0,
    has_submodules INTEGER NOT NULL DEFAULT 0,
    last_commit_summary TEXT,
    last_commit_at TEXT,
    checked_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS collections (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    icon TEXT NOT NULL DEFAULT 'folder',
    sort_order INTEGER NOT NULL DEFAULT 0,
    smart_rule_json TEXT,
    external_sync_target TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS collection_items (
    collection_id TEXT NOT NULL REFERENCES collections(id) ON DELETE CASCADE,
    target_type TEXT NOT NULL,
    target_id TEXT NOT NULL,
    sort_order INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY(collection_id, target_type, target_id)
);

CREATE INDEX IF NOT EXISTS idx_collection_items_target ON collection_items(target_type, target_id);

CREATE TABLE IF NOT EXISTS tags (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    color TEXT NOT NULL DEFAULT '#64748b'
);

CREATE TABLE IF NOT EXISTS entity_tags (
    tag_id TEXT NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    target_type TEXT NOT NULL,
    target_id TEXT NOT NULL,
    PRIMARY KEY(tag_id, target_type, target_id)
);

CREATE INDEX IF NOT EXISTS idx_entity_tags_target ON entity_tags(target_type, target_id);

CREATE TABLE IF NOT EXISTS batch_jobs (
    id TEXT PRIMARY KEY,
    label TEXT NOT NULL,
    operation_json TEXT NOT NULL,
    status TEXT NOT NULL,
    total_items INTEGER NOT NULL DEFAULT 0,
    succeeded_items INTEGER NOT NULL DEFAULT 0,
    failed_items INTEGER NOT NULL DEFAULT 0,
    skipped_items INTEGER NOT NULL DEFAULT 0,
    cancelled_items INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    finished_at TEXT
);

CREATE TABLE IF NOT EXISTS batch_job_items (
    id TEXT PRIMARY KEY,
    job_id TEXT NOT NULL REFERENCES batch_jobs(id) ON DELETE CASCADE,
    target_id TEXT NOT NULL,
    target_label TEXT NOT NULL,
    status TEXT NOT NULL,
    error_message TEXT,
    detail TEXT,
    started_at TEXT,
    finished_at TEXT
);

CREATE INDEX IF NOT EXISTS idx_batch_items_job ON batch_job_items(job_id);

CREATE VIRTUAL TABLE IF NOT EXISTS repo_search_fts USING fts5(
    entity_key UNINDEXED,
    name,
    path_or_url,
    description,
    topics,
    tags,
    tokenize = 'unicode61'
);
"#;

const SCHEMA_V2: &str = r#"
CREATE TABLE IF NOT EXISTS app_settings (
    key TEXT PRIMARY KEY,
    value_json TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS git_author_profiles (
    id TEXT PRIMARY KEY,
    label TEXT NOT NULL,
    author_name TEXT NOT NULL,
    author_email TEXT NOT NULL,
    signing_key TEXT,
    bound_host TEXT,
    is_default INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
"#;

pub fn run_migrations(conn: &Connection) -> AppResult<()> {
    conn.execute_batch(SCHEMA_V1).map_err(map_sql_err)?;
    let now = chrono::Utc::now().to_rfc3339();
    conn.execute(
        "INSERT OR IGNORE INTO schema_migrations (version, applied_at) VALUES (1, ?1)",
        rusqlite::params![now],
    )
    .map_err(map_sql_err)?;
    conn.execute_batch(SCHEMA_V2).map_err(map_sql_err)?;
    conn.execute(
        "INSERT OR IGNORE INTO schema_migrations (version, applied_at) VALUES (2, ?1)",
        rusqlite::params![now],
    )
    .map_err(map_sql_err)?;
    Ok(())
}

/// Marks any in-flight jobs left running after an abrupt exit as `interrupted`
/// so the user can cleanly review and retry them.
pub fn recover_interrupted_jobs(conn: &Connection) -> AppResult<()> {
    let now = chrono::Utc::now().to_rfc3339();
    conn.execute(
        "UPDATE batch_jobs SET status = 'interrupted', finished_at = COALESCE(finished_at, ?1)
         WHERE status IN ('queued', 'running')",
        rusqlite::params![now],
    )
    .map_err(map_sql_err)?;
    conn.execute(
        "UPDATE batch_job_items SET status = 'failed', error_message = COALESCE(error_message, '应用异常中断，可重试'), finished_at = COALESCE(finished_at, ?1)
         WHERE status IN ('pending', 'running') AND job_id IN (SELECT id FROM batch_jobs WHERE status = 'interrupted')",
        rusqlite::params![now],
    )
    .map_err(map_sql_err)?;
    Ok(())
}

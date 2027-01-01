use std::collections::HashMap;

use repodock_core::error::AppResult;
use repodock_core::filters::{
    BuiltInSmartView, FilterLogic, FilterPredicate, RepoScope, RepoSortField, RepositoryQuery,
    SmartFilterRule, SortDirection,
};
use repodock_core::models::{
    CollectionKind, LocalHealthState, LocalRemoteBinding, LocalStatusSummary, RepoEntityKind,
    SidebarCounts, Tag, UnifiedRepositoryEntry,
};
use rusqlite::params;

use crate::repo_store::{map_local_remote, map_status};
use crate::{map_sql_err, Database};

fn eval_predicate(entry: &UnifiedRepositoryEntry, pred: &FilterPredicate) -> bool {
    match pred {
        FilterPredicate::Scope(scope) => match scope {
            RepoScope::Any => true,
            RepoScope::LocalOnly => entry.kind == RepoEntityKind::LocalOnly,
            RepoScope::RemoteOnly => entry.kind == RepoEntityKind::RemoteOnly,
            RepoScope::Linked => entry.kind == RepoEntityKind::Linked,
            RepoScope::HasLocal => entry.local.is_some(),
            RepoScope::HasRemote => entry.remote.is_some() || !entry.remotes.is_empty(),
        },
        FilterPredicate::IsDirty(want) => {
            entry
                .status
                .as_ref()
                .map(|s| s.is_dirty())
                .unwrap_or(false)
                == *want
        }
        FilterPredicate::HasUnpushed(want) => {
            entry
                .status
                .as_ref()
                .map(|s| s.ahead_count > 0)
                .unwrap_or(false)
                == *want
        }
        FilterPredicate::NeedsPull(want) => {
            entry
                .status
                .as_ref()
                .map(|s| s.behind_count > 0)
                .unwrap_or(false)
                == *want
        }
        FilterPredicate::IsUnpublished(want) => {
            let unpub = entry.local.is_some() && entry.remotes.is_empty() && entry.remote.is_none();
            unpub == *want
        }
        FilterPredicate::HealthState(state) => entry
            .local
            .as_ref()
            .map(|l| l.health_state == *state)
            .unwrap_or(false),
        FilterPredicate::Visibility(vis) => entry
            .remote
            .as_ref()
            .map(|r| r.visibility == *vis)
            .unwrap_or(false),
        FilterPredicate::IsArchived(want) => {
            entry.remote.as_ref().map(|r| r.is_archived).unwrap_or(false) == *want
        }
        FilterPredicate::IsFavorite(want) => {
            entry.local.as_ref().map(|l| l.is_favorite).unwrap_or(false) == *want
        }
        FilterPredicate::LanguageIn(langs) => {
            if langs.is_empty() {
                return true;
            }
            let Some(lang) = entry
                .remote
                .as_ref()
                .and_then(|r| r.primary_language.as_deref())
            else {
                return false;
            };
            langs.iter().any(|l| l.eq_ignore_ascii_case(lang))
        }
        FilterPredicate::TagIn(tags) => {
            if tags.is_empty() {
                return true;
            }
            entry.tags.iter().any(|t| {
                tags.iter()
                    .any(|want| want == &t.id || want.eq_ignore_ascii_case(&t.name))
            })
        }
        FilterPredicate::GroupEquals(group) => entry
            .local
            .as_ref()
            .and_then(|l| l.group_name.as_deref())
            .map(|g| g.eq_ignore_ascii_case(group))
            .unwrap_or(false),
        FilterPredicate::BranchEquals(branch) => entry
            .status
            .as_ref()
            .and_then(|s| s.head_branch.as_deref())
            .map(|b| b.eq_ignore_ascii_case(branch))
            .unwrap_or(false),
        FilterPredicate::InactiveDaysGreaterThan(days) => {
            let ts = entry
                .status
                .as_ref()
                .and_then(|s| s.last_commit_at.as_deref())
                .or_else(|| entry.remote.as_ref().and_then(|r| r.pushed_at.as_deref()))
                .or_else(|| entry.local.as_ref().map(|l| l.updated_at.as_str()));
            let Some(ts) = ts else {
                return false;
            };
            if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(ts) {
                let elapsed = chrono::Utc::now().signed_duration_since(dt);
                elapsed.num_days() > *days
            } else {
                false
            }
        }
        FilterPredicate::SearchQuery(q) => {
            let needle = q.trim().to_ascii_lowercase();
            if needle.is_empty() {
                return true;
            }
            let hay_name = entry.display_name.to_ascii_lowercase();
            let hay_path = entry.primary_path_or_url.to_ascii_lowercase();
            let hay_desc = entry
                .remote
                .as_ref()
                .and_then(|r| r.description.as_deref())
                .unwrap_or("")
                .to_ascii_lowercase();
            let hay_group = entry
                .local
                .as_ref()
                .and_then(|l| l.group_name.as_deref())
                .unwrap_or("")
                .to_ascii_lowercase();
            let hay_tags = entry
                .tags
                .iter()
                .map(|t| t.name.to_ascii_lowercase())
                .collect::<Vec<_>>()
                .join(" ");
            hay_name.contains(&needle)
                || hay_path.contains(&needle)
                || hay_desc.contains(&needle)
                || hay_group.contains(&needle)
                || hay_tags.contains(&needle)
        }
    }
}

pub fn eval_smart_rule(entry: &UnifiedRepositoryEntry, rule: &SmartFilterRule) -> bool {
    if rule.predicates.is_empty() {
        return true;
    }
    match rule.logic {
        FilterLogic::And => rule.predicates.iter().all(|p| eval_predicate(entry, p)),
        FilterLogic::Or => rule.predicates.iter().any(|p| eval_predicate(entry, p)),
    }
}

fn matches_builtin_view(entry: &UnifiedRepositoryEntry, view: &BuiltInSmartView) -> bool {
    match view {
        BuiltInSmartView::All => true,
        BuiltInSmartView::LocalAll => entry.local.is_some(),
        BuiltInSmartView::RemoteUncloned => entry.kind == RepoEntityKind::RemoteOnly,
        BuiltInSmartView::LocalUnpublished => {
            entry.local.is_some() && entry.remotes.is_empty() && entry.remote.is_none()
        }
        BuiltInSmartView::DirtyWorktree => entry
            .status
            .as_ref()
            .map(|s| s.is_dirty())
            .unwrap_or(false),
        BuiltInSmartView::NeedsSync => entry
            .status
            .as_ref()
            .map(|s| s.ahead_count > 0 || s.behind_count > 0)
            .unwrap_or(false),
        BuiltInSmartView::MissingPath => entry
            .local
            .as_ref()
            .map(|l| l.health_state == LocalHealthState::PathMissing)
            .unwrap_or(false),
        BuiltInSmartView::Archived => entry
            .remote
            .as_ref()
            .map(|r| r.is_archived)
            .unwrap_or(false),
        BuiltInSmartView::Favorites => entry
            .local
            .as_ref()
            .map(|l| l.is_favorite)
            .unwrap_or(false),
    }
}

impl Database {
    /// Loads the complete unified view combining local repositories, linked remote metadata,
    /// uncloned remote repositories, 1:N sibling clone counts, tags, and collection memberships.
    pub fn load_all_unified_entries(&self) -> AppResult<Vec<UnifiedRepositoryEntry>> {
        let locals = self.list_all_local_repos()?;
        let remotes = self.list_all_remote_repos()?;

        self.with_conn(|conn| {
            let mut remote_by_id: HashMap<String, _> = HashMap::with_capacity(remotes.len());
            for r in &remotes {
                remote_by_id.insert(r.id.clone(), r.clone());
            }

            // Bulk load 1: local_remotes + 1:N sibling clone counts
            let mut remotes_by_local: HashMap<String, Vec<LocalRemoteBinding>> = HashMap::new();
            let mut clone_sets: HashMap<String, std::collections::HashSet<String>> = HashMap::new();
            {
                let mut stmt = conn
                    .prepare(
                        "SELECT * FROM local_remotes
                         ORDER BY CASE WHEN remote_name = 'origin' THEN 0 ELSE 1 END, remote_name ASC",
                    )
                    .map_err(map_sql_err)?;
                let rows = stmt
                    .query_map([], map_local_remote)
                    .map_err(map_sql_err)?;
                for row in rows {
                    let binding = row.map_err(map_sql_err)?;
                    if let Some(ref rid) = binding.remote_repo_id {
                        clone_sets
                            .entry(rid.clone())
                            .or_default()
                            .insert(binding.local_repo_id.clone());
                    }
                    remotes_by_local
                        .entry(binding.local_repo_id.clone())
                        .or_default()
                        .push(binding);
                }
            }

            // Bulk load 2: local_status_cache
            let mut status_by_local: HashMap<String, LocalStatusSummary> = HashMap::new();
            {
                let mut stmt = conn
                    .prepare("SELECT * FROM local_status_cache")
                    .map_err(map_sql_err)?;
                let rows = stmt.query_map([], map_status).map_err(map_sql_err)?;
                for row in rows {
                    let status = row.map_err(map_sql_err)?;
                    if let Some(ref lid) = status.local_repo_id {
                        status_by_local.insert(lid.clone(), status);
                    }
                }
            }

            // Bulk load 3: entity_tags JOIN tags
            let mut tags_by_entity: HashMap<(String, String), Vec<Tag>> = HashMap::new();
            {
                let mut stmt = conn
                    .prepare(
                        "SELECT et.target_type, et.target_id, t.id, t.name, t.color
                         FROM entity_tags et
                         JOIN tags t ON t.id = et.tag_id
                         ORDER BY t.name ASC",
                    )
                    .map_err(map_sql_err)?;
                let rows = stmt
                    .query_map([], |r| {
                        Ok((
                            r.get::<_, String>(0)?,
                            r.get::<_, String>(1)?,
                            Tag {
                                id: r.get(2)?,
                                name: r.get(3)?,
                                color: r.get(4)?,
                                repo_count: 0,
                            },
                        ))
                    })
                    .map_err(map_sql_err)?;
                for row in rows {
                    let (ttype, tid, tag) = row.map_err(map_sql_err)?;
                    tags_by_entity.entry((ttype, tid)).or_default().push(tag);
                }
            }

            // Bulk load 4: collection_items
            let mut cols_by_entity: HashMap<(String, String), Vec<String>> = HashMap::new();
            {
                let mut stmt = conn
                    .prepare("SELECT target_type, target_id, collection_id FROM collection_items")
                    .map_err(map_sql_err)?;
                let rows = stmt
                    .query_map([], |r| {
                        Ok((
                            r.get::<_, String>(0)?,
                            r.get::<_, String>(1)?,
                            r.get::<_, String>(2)?,
                        ))
                    })
                    .map_err(map_sql_err)?;
                for row in rows {
                    let (ttype, tid, cid) = row.map_err(map_sql_err)?;
                    cols_by_entity.entry((ttype, tid)).or_default().push(cid);
                }
            }

            let mut entries = Vec::with_capacity(locals.len() + remotes.len());
            let mut linked_remote_ids = std::collections::HashSet::new();

            for local in locals {
                let local_remotes = remotes_by_local.remove(&local.id).unwrap_or_default();
                let primary_remote_id = local_remotes
                    .iter()
                    .find_map(|lr| lr.remote_repo_id.clone());
                let linked_remote = primary_remote_id
                    .as_ref()
                    .and_then(|rid| remote_by_id.get(rid).cloned());

                for lr in &local_remotes {
                    if let Some(ref rid) = lr.remote_repo_id {
                        linked_remote_ids.insert(rid.clone());
                    }
                }

                let sibling_clone_count = primary_remote_id
                    .as_ref()
                    .and_then(|rid| clone_sets.get(rid).map(|s| s.len() as i64))
                    .unwrap_or(1);

                let status = status_by_local.remove(&local.id);
                let tags = tags_by_entity
                    .remove(&("local".to_string(), local.id.clone()))
                    .unwrap_or_default();
                let collection_ids = cols_by_entity
                    .remove(&("local".to_string(), local.id.clone()))
                    .unwrap_or_default();
                let kind = if linked_remote.is_some() || !local_remotes.is_empty() {
                    RepoEntityKind::Linked
                } else {
                    RepoEntityKind::LocalOnly
                };
                let display_name = local.display_name.clone();
                let primary_path_or_url = local.canonical_path.clone();

                entries.push(UnifiedRepositoryEntry {
                    entry_key: format!("local:{}", local.id),
                    kind,
                    local: Some(local),
                    remote: linked_remote,
                    remotes: local_remotes,
                    sibling_clone_count,
                    status,
                    tags,
                    collection_ids,
                    display_name,
                    primary_path_or_url,
                });
            }

            // Include remote-only (not yet cloned) repositories
            for remote in remotes {
                if linked_remote_ids.contains(&remote.id) {
                    continue;
                }
                let tags = tags_by_entity
                    .remove(&("remote".to_string(), remote.id.clone()))
                    .unwrap_or_default();
                let collection_ids = cols_by_entity
                    .remove(&("remote".to_string(), remote.id.clone()))
                    .unwrap_or_default();
                let display_name = remote.full_name.clone();
                let primary_path_or_url = remote.clone_url_https.clone();

                entries.push(UnifiedRepositoryEntry {
                    entry_key: format!("remote:{}", remote.id),
                    kind: RepoEntityKind::RemoteOnly,
                    local: None,
                    remote: Some(remote),
                    remotes: Vec::new(),
                    sibling_clone_count: 0,
                    status: None,
                    tags,
                    collection_ids,
                    display_name,
                    primary_path_or_url,
                });
            }

            Ok(entries)
        })
    }

    pub fn query_repositories(&self, query: &RepositoryQuery) -> AppResult<Vec<UnifiedRepositoryEntry>> {
        let mut entries = self.load_all_unified_entries()?;

        // 1. Optional FTS5 pre-match when search query contains word tokens
        let fts_matches = if let Some(search) = query.search.as_deref() {
            let trimmed = search.trim();
            if !trimmed.is_empty() {
                self.search_fts_keys(trimmed).ok()
            } else {
                None
            }
        } else {
            None
        };

        // 2. Collection filter (static or smart rule)
        let collection_opt = if let Some(ref cid) = query.collection_id {
            self.get_collection(cid)?
        } else {
            None
        };

        entries.retain(|entry| {
            if let Some(ref view) = query.view {
                if !matches_builtin_view(entry, view) {
                    return false;
                }
            }

            if let Some(ref col) = collection_opt {
                match col.kind {
                    CollectionKind::Static => {
                        if !entry.collection_ids.iter().any(|c| c == &col.id) {
                            return false;
                        }
                    }
                    CollectionKind::Smart => {
                        if let Some(ref rule_json) = col.smart_rule_json {
                            if let Ok(rule) = serde_json::from_str::<SmartFilterRule>(rule_json) {
                                if !eval_smart_rule(entry, &rule) {
                                    return false;
                                }
                            }
                        }
                    }
                }
            }

            if let Some(ref tag_id) = query.tag_id {
                if !entry.tags.iter().any(|t| &t.id == tag_id) {
                    return false;
                }
            }

            if let Some(ref group) = query.group_name {
                let matched = entry
                    .local
                    .as_ref()
                    .and_then(|l| l.group_name.as_deref())
                    .map(|g| g.eq_ignore_ascii_case(group))
                    .unwrap_or(false);
                if !matched {
                    return false;
                }
            }

            if let Some(ref search) = query.search {
                let trimmed = search.trim();
                if !trimmed.is_empty() {
                    let fts_hit = fts_matches
                        .as_ref()
                        .map(|keys| keys.contains(&entry.entry_key))
                        .unwrap_or(false);
                    let fallback_hit =
                        eval_predicate(entry, &FilterPredicate::SearchQuery(trimmed.to_string()));
                    if !fts_hit && !fallback_hit {
                        return false;
                    }
                }
            }

            if let Some(ref extra) = query.extra_rule {
                if !eval_smart_rule(entry, extra) {
                    return false;
                }
            }

            true
        });

        // 3. Sorting
        let sort_by = query.sort_by.as_ref().unwrap_or(&RepoSortField::LastActivity);
        let sort_dir = query.sort_dir.as_ref().unwrap_or(&SortDirection::Desc);
        entries.sort_by(|a, b| {
            let ord = match sort_by {
                RepoSortField::Name => a
                    .display_name
                    .to_ascii_lowercase()
                    .cmp(&b.display_name.to_ascii_lowercase()),
                RepoSortField::Path => a
                    .primary_path_or_url
                    .to_ascii_lowercase()
                    .cmp(&b.primary_path_or_url.to_ascii_lowercase()),
                RepoSortField::DirtyCount => {
                    let da = a.status.as_ref().map(|s| s.total_dirty_count()).unwrap_or(0);
                    let db = b.status.as_ref().map(|s| s.total_dirty_count()).unwrap_or(0);
                    da.cmp(&db)
                }
                RepoSortField::AheadCount => {
                    let aa = a.status.as_ref().map(|s| s.ahead_count).unwrap_or(0);
                    let ab = b.status.as_ref().map(|s| s.ahead_count).unwrap_or(0);
                    aa.cmp(&ab)
                }
                RepoSortField::BehindCount => {
                    let ba = a.status.as_ref().map(|s| s.behind_count).unwrap_or(0);
                    let bb = b.status.as_ref().map(|s| s.behind_count).unwrap_or(0);
                    ba.cmp(&bb)
                }
                RepoSortField::LastOpened => {
                    let oa = a.local.as_ref().and_then(|l| l.last_opened_at.as_deref()).unwrap_or("");
                    let ob = b.local.as_ref().and_then(|l| l.last_opened_at.as_deref()).unwrap_or("");
                    oa.cmp(ob)
                }
                RepoSortField::LastActivity => {
                    let ta = a
                        .status
                        .as_ref()
                        .and_then(|s| s.last_commit_at.as_deref())
                        .or_else(|| a.remote.as_ref().and_then(|r| r.pushed_at.as_deref()))
                        .or_else(|| a.local.as_ref().map(|l| l.updated_at.as_str()))
                        .unwrap_or("");
                    let tb = b
                        .status
                        .as_ref()
                        .and_then(|s| s.last_commit_at.as_deref())
                        .or_else(|| b.remote.as_ref().and_then(|r| r.pushed_at.as_deref()))
                        .or_else(|| b.local.as_ref().map(|l| l.updated_at.as_str()))
                        .unwrap_or("");
                    ta.cmp(tb)
                }
            };
            match sort_dir {
                SortDirection::Asc => ord,
                SortDirection::Desc => ord.reverse(),
            }
        });

        let offset = query.offset.unwrap_or(0).max(0) as usize;
        if offset > 0 {
            if offset >= entries.len() {
                return Ok(Vec::new());
            }
            entries = entries.split_off(offset);
        }
        if let Some(limit) = query.limit {
            if limit >= 0 {
                entries.truncate(limit as usize);
            }
        }

        Ok(entries)
    }

    pub fn get_sidebar_counts(&self) -> AppResult<SidebarCounts> {
        let entries = self.load_all_unified_entries()?;
        Ok(SidebarCounts {
            all: entries.len() as i64,
            local_all: entries
                .iter()
                .filter(|e| matches_builtin_view(e, &BuiltInSmartView::LocalAll))
                .count() as i64,
            remote_uncloned: entries
                .iter()
                .filter(|e| matches_builtin_view(e, &BuiltInSmartView::RemoteUncloned))
                .count() as i64,
            local_unpublished: entries
                .iter()
                .filter(|e| matches_builtin_view(e, &BuiltInSmartView::LocalUnpublished))
                .count() as i64,
            dirty_worktree: entries
                .iter()
                .filter(|e| matches_builtin_view(e, &BuiltInSmartView::DirtyWorktree))
                .count() as i64,
            needs_sync: entries
                .iter()
                .filter(|e| matches_builtin_view(e, &BuiltInSmartView::NeedsSync))
                .count() as i64,
            missing_path: entries
                .iter()
                .filter(|e| matches_builtin_view(e, &BuiltInSmartView::MissingPath))
                .count() as i64,
            archived: entries
                .iter()
                .filter(|e| matches_builtin_view(e, &BuiltInSmartView::Archived))
                .count() as i64,
            favorites: entries
                .iter()
                .filter(|e| matches_builtin_view(e, &BuiltInSmartView::Favorites))
                .count() as i64,
        })
    }

    fn search_fts_keys(&self, raw: &str) -> AppResult<std::collections::HashSet<String>> {
        // Safely wrap tokens in quotes and append prefix match *
        let fts_query = raw
            .split_whitespace()
            .filter(|t| !t.is_empty())
            .map(|t| {
                let cleaned = t.replace('"', "");
                format!("\"{cleaned}\"*")
            })
            .collect::<Vec<_>>()
            .join(" ");
        if fts_query.is_empty() {
            return Ok(Default::default());
        }
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare("SELECT entity_key FROM repo_search_fts WHERE repo_search_fts MATCH ?1")
                .map_err(map_sql_err)?;
            let keys = stmt
                .query_map(params![fts_query], |r| r.get::<_, String>(0))
                .map_err(map_sql_err)?
                .collect::<Result<std::collections::HashSet<_>, _>>()
                .map_err(map_sql_err)?;
            Ok(keys)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use repodock_core::models::{
        HostingProvider, LocalRepository, LocalStatusSummary, RemoteRepository, RemoteSyncState,
        RemoteVisibility,
    };

    fn make_local(id: &str, path: &str, name: &str) -> LocalRepository {
        let now = chrono::Utc::now().to_rfc3339();
        LocalRepository {
            id: id.into(),
            canonical_path: path.into(),
            display_name: name.into(),
            repo_fingerprint: Some(format!("fp-{id}")),
            health_state: LocalHealthState::Healthy,
            is_favorite: false,
            group_name: Some("core".into()),
            notes: None,
            last_opened_at: None,
            created_at: now.clone(),
            updated_at: now,
        }
    }

    fn make_remote(id: &str, full_name: &str, lang: &str) -> RemoteRepository {
        let (owner, name) = full_name.split_once('/').unwrap();
        let now = chrono::Utc::now().to_rfc3339();
        RemoteRepository {
            id: id.into(),
            account_id: None,
            provider: HostingProvider::GitHub,
            host: "github.com".into(),
            provider_repo_id: format!("gh-{id}"),
            owner_login: owner.into(),
            name: name.into(),
            full_name: full_name.into(),
            description: Some("Unified repo manager".into()),
            clone_url_https: format!("https://github.com/{full_name}.git"),
            clone_url_ssh: format!("git@github.com:{full_name}.git"),
            visibility: RemoteVisibility::Public,
            default_branch: "main".into(),
            is_archived: false,
            is_fork: false,
            viewer_permission: "ADMIN".into(),
            topics: vec!["rust".into(), "git".into()],
            primary_language: Some(lang.into()),
            stargazers_count: 10,
            forks_count: 2,
            open_issues_count: 0,
            sync_state: RemoteSyncState::Active,
            pushed_at: Some(now.clone()),
            synced_at: now,
        }
    }

    #[test]
    fn supports_one_remote_to_multiple_local_clones_and_multi_remote_local() {
        let db = Database::open_in_memory().unwrap();
        let remote_main = db
            .upsert_remote_repo(&make_remote("r1", "acme/repodock", "Rust"))
            .unwrap();
        let _remote_uncloned = db
            .upsert_remote_repo(&make_remote("r2", "acme/docs", "Markdown"))
            .unwrap();

        let clone_a = db
            .upsert_local_repo(&make_local("l1", "/work/repodock-a", "repodock-a"))
            .unwrap();
        let clone_b = db
            .upsert_local_repo(&make_local("l2", "/work/repodock-b", "repodock-b"))
            .unwrap();
        let local_only = db
            .upsert_local_repo(&make_local("l3", "/work/scratch", "scratch"))
            .unwrap();

        db.replace_local_remotes(
            &clone_a.id,
            &[
                (
                    "origin".into(),
                    "git@github.com:acme/repodock.git".into(),
                    "git@github.com:acme/repodock.git".into(),
                ),
                (
                    "upstream".into(),
                    "https://github.com/desktop/desktop.git".into(),
                    "https://github.com/desktop/desktop.git".into(),
                ),
                (
                    "gitlab".into(),
                    "git@gitlab.example.com:team/repodock.git".into(),
                    "git@gitlab.example.com:team/repodock.git".into(),
                ),
            ],
        )
        .unwrap();

        db.replace_local_remotes(
            &clone_b.id,
            &[(
                "origin".into(),
                "https://github.com/ACME/REPOdock".into(),
                "https://github.com/ACME/REPOdock".into(),
            )],
        )
        .unwrap();

        db.upsert_status_cache(
            &local_only.id,
            &LocalStatusSummary {
                head_branch: Some("main".into()),
                unstaged_count: 2,
                ..Default::default()
            },
        )
        .unwrap();

        let counts = db.get_sidebar_counts().unwrap();
        assert_eq!(counts.all, 4);
        assert_eq!(counts.local_all, 3);
        assert_eq!(counts.remote_uncloned, 1);
        assert_eq!(counts.local_unpublished, 1);
        assert_eq!(counts.dirty_worktree, 1);

        let all = db.query_repositories(&RepositoryQuery::default()).unwrap();
        let entry_a = all.iter().find(|e| e.entry_key == "local:l1").unwrap();
        assert_eq!(entry_a.kind, RepoEntityKind::Linked);
        assert_eq!(entry_a.remotes.len(), 3);
        assert_eq!(entry_a.sibling_clone_count, 2);
        assert_eq!(entry_a.remote.as_ref().unwrap().id, remote_main.id);

        // Uncloned remote check
        let uncloned = db
            .query_repositories(&RepositoryQuery {
                view: Some(BuiltInSmartView::RemoteUncloned),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(uncloned.len(), 1);
        assert_eq!(uncloned[0].display_name, "acme/docs");
    }

    #[test]
    fn supports_multi_collections_tags_fts_and_smart_rules() {
        let db = Database::open_in_memory().unwrap();
        let l1 = db
            .upsert_local_repo(&make_local("l1", "/work/alpha-engine", "alpha-engine"))
            .unwrap();
        let l2 = db
            .upsert_local_repo(&make_local("l2", "/work/beta-ui", "beta-ui"))
            .unwrap();

        db.upsert_status_cache(
            &l1.id,
            &LocalStatusSummary {
                head_branch: Some("main".into()),
                unstaged_count: 1,
                ahead_count: 3,
                ..Default::default()
            },
        )
        .unwrap();

        let col_a = db
            .save_collection(None, "Daily", CollectionKind::Static, "star", 0, None)
            .unwrap();
        let col_b = db
            .save_collection(None, "Backend", CollectionKind::Static, "server", 1, None)
            .unwrap();
        db.add_to_collection(&col_a.id, "local", &[l1.id.clone(), l2.id.clone()])
            .unwrap();
        db.add_to_collection(&col_b.id, "local", &[l1.id.clone()])
            .unwrap();

        let tag = db.create_tag("priority", "#ef4444").unwrap();
        db.assign_tags_to_target("local", &l1.id, &[tag.id.clone()], true)
            .unwrap();

        let rule = SmartFilterRule {
            logic: FilterLogic::And,
            predicates: vec![
                FilterPredicate::IsDirty(true),
                FilterPredicate::HasUnpushed(true),
                FilterPredicate::TagIn(vec!["priority".into()]),
            ],
        };
        let smart_col = db
            .save_collection(
                None,
                "Dirty Unpushed Priority",
                CollectionKind::Smart,
                "zap",
                2,
                Some(&serde_json::to_string(&rule).unwrap()),
            )
            .unwrap();

        let smart_results = db
            .query_repositories(&RepositoryQuery {
                view: None,
                collection_id: Some(smart_col.id),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(smart_results.len(), 1);
        assert_eq!(smart_results[0].display_name, "alpha-engine");
        assert_eq!(smart_results[0].collection_ids.len(), 2);

        // Search via FTS / fallback
        let search_results = db
            .query_repositories(&RepositoryQuery {
                search: Some("alpha".into()),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(search_results.len(), 1);
        assert_eq!(search_results[0].display_name, "alpha-engine");
    }

    #[test]
    fn scale_1000_repositories_query_fts_and_smart_filters() {
        let db = Database::open_in_memory().unwrap();
        let now = chrono::Utc::now().to_rfc3339();
        let tag_hot = db.create_tag("hot", "#ef4444").unwrap();
        let col_team = db
            .save_collection(None, "Team Core", CollectionKind::Static, "folder", 0, None)
            .unwrap();

        // Seed 700 local + 400 remote repos (200 linked pairs, 150 dirty, 100 ahead) in a single transaction
        db.with_conn(|conn| {
            let tx = conn.unchecked_transaction().unwrap();
            for i in 0..400usize {
                let rid = format!("r-{i}");
                let full_name = format!("acme/service-{i:04}");
                let url_https = format!("https://github.com/{full_name}.git");
                let url_ssh = format!("git@github.com:{full_name}.git");
                let norm = format!("github.com/{full_name}");
                let lang = if i % 2 == 0 { "Rust" } else { "TypeScript" };
                tx.execute(
                    "INSERT INTO remote_repositories (
                        id, account_id, provider, host, provider_repo_id, owner_login, name, full_name,
                        description, clone_url_https, clone_url_ssh, normalized_key, visibility,
                        default_branch, is_archived, is_fork, viewer_permission, topics_json,
                        primary_language, stargazers_count, forks_count, open_issues_count,
                        sync_state, pushed_at, synced_at
                    ) VALUES (
                        ?1, NULL, 'github', 'github.com', ?2, 'acme', ?3, ?4,
                        'Benchmark repository', ?5, ?6, ?7, 'private',
                        'main', 0, 0, 'ADMIN', '[\"scale\"]',
                        ?8, 10, 1, 0,
                        'active', ?9, ?9
                    )",
                    params![
                        rid,
                        format!("gh-{i}"),
                        format!("service-{i:04}"),
                        full_name,
                        url_https,
                        url_ssh,
                        norm,
                        lang,
                        now
                    ],
                )
                .unwrap();
                tx.execute(
                    "INSERT INTO repo_search_fts (entity_key, name, path_or_url, description, topics, tags)
                     VALUES (?1, ?2, ?3, 'Benchmark repository', 'scale', '')",
                    params![format!("remote:{rid}"), full_name, url_https],
                )
                .unwrap();
            }

            for i in 0..700usize {
                let lid = format!("l-{i}");
                let name = format!("service-{i:04}");
                let path = format!("/work/{name}");
                tx.execute(
                    "INSERT INTO local_repositories (
                        id, canonical_path, display_name, repo_fingerprint, health_state,
                        is_favorite, group_name, notes, last_opened_at, created_at, updated_at
                    ) VALUES (?1, ?2, ?3, ?4, 'healthy', 0, 'bench', NULL, NULL, ?5, ?5)",
                    params![lid, path, name, format!("fp-{i}"), now],
                )
                .unwrap();

                let unstaged = if i < 150 { 2i64 } else { 0i64 };
                let ahead = if i < 100 { 3i64 } else { 0i64 };
                tx.execute(
                    "INSERT INTO local_status_cache (
                        local_repo_id, head_branch, head_oid, is_detached, upstream_ref,
                        ahead_count, behind_count, staged_count, unstaged_count, untracked_count,
                        conflicted_count, stash_count, operation_state, has_lfs, has_submodules,
                        last_commit_summary, last_commit_at, checked_at
                    ) VALUES (
                        ?1, 'main', 'abc1234', 0, 'origin/main',
                        ?2, 0, 0, ?3, 0,
                        0, 0, 'normal', 0, 0,
                        'bench commit', ?4, ?4
                    )",
                    params![lid, ahead, unstaged, now],
                )
                .unwrap();

                if i < 200 {
                    let rid = format!("r-{i}");
                    let url_https = format!("https://github.com/acme/service-{i:04}.git");
                    let norm = format!("github.com/acme/service-{i:04}");
                    tx.execute(
                        "INSERT INTO local_remotes (
                            id, local_repo_id, remote_name, fetch_url, push_url,
                            normalized_key, remote_repo_id, provider_hint
                        ) VALUES (?1, ?2, 'origin', ?3, ?3, ?4, ?5, 'github')",
                        params![format!("lr-{i}"), lid, url_https, norm, rid],
                    )
                    .unwrap();
                }

                if i < 50 {
                    tx.execute(
                        "INSERT INTO entity_tags (target_type, target_id, tag_id) VALUES ('local', ?1, ?2)",
                        params![lid, tag_hot.id],
                    )
                    .unwrap();
                    tx.execute(
                        "INSERT INTO collection_items (collection_id, target_type, target_id) VALUES (?1, 'local', ?2)",
                        params![col_team.id, lid],
                    )
                    .unwrap();
                }

                tx.execute(
                    "INSERT INTO repo_search_fts (entity_key, name, path_or_url, description, topics, tags)
                     VALUES (?1, ?2, ?3, 'Benchmark repository', 'scale', ?4)",
                    params![
                        format!("local:{lid}"),
                        name,
                        path,
                        if i < 50 { "hot" } else { "" }
                    ],
                )
                .unwrap();
            }
            tx.commit().unwrap();
            Ok(())
        })
        .unwrap();

        let start = std::time::Instant::now();
        let counts = db.get_sidebar_counts().unwrap();
        let all = db.query_repositories(&RepositoryQuery::default()).unwrap();
        let fts = db
            .query_repositories(&RepositoryQuery {
                search: Some("service-0123".into()),
                ..Default::default()
            })
            .unwrap();
        let smart = db
            .query_repositories(&RepositoryQuery {
                extra_rule: Some(SmartFilterRule {
                    logic: FilterLogic::And,
                    predicates: vec![
                        FilterPredicate::IsDirty(true),
                        FilterPredicate::HasUnpushed(true),
                        FilterPredicate::TagIn(vec!["hot".into()]),
                    ],
                }),
                ..Default::default()
            })
            .unwrap();
        let elapsed = start.elapsed();

        assert_eq!(counts.all, 900); // 700 local + 200 uncloned remote
        assert_eq!(counts.local_all, 700);
        assert_eq!(counts.remote_uncloned, 200);
        assert_eq!(counts.dirty_worktree, 150);
        assert_eq!(all.len(), 900);
        assert_eq!(fts.len(), 1);
        assert_eq!(smart.len(), 50);
        assert!(
            elapsed.as_millis() < 250,
            "Expected 1000-repo query suite < 250ms, took {}ms",
            elapsed.as_millis()
        );
    }
}

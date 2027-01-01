use repodock_core::error::{AppError, AppResult};
use repodock_core::models::{Collection, CollectionKind, Tag};
use rusqlite::{params, OptionalExtension};
use uuid::Uuid;

use crate::{map_sql_err, Database};

impl Database {
    pub fn list_collections(&self) -> AppResult<Vec<Collection>> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT c.*,
                        (SELECT COUNT(*) FROM collection_items ci WHERE ci.collection_id = c.id) AS item_count
                     FROM collections c
                     ORDER BY c.sort_order ASC, c.name ASC",
                )
                .map_err(map_sql_err)?;
            let rows = stmt
                .query_map([], |row| {
                    let kind_str: String = row.get("kind")?;
                    let kind = if kind_str == "smart" {
                        CollectionKind::Smart
                    } else {
                        CollectionKind::Static
                    };
                    Ok(Collection {
                        id: row.get("id")?,
                        name: row.get("name")?,
                        kind,
                        icon: row.get("icon")?,
                        sort_order: row.get("sort_order")?,
                        smart_rule_json: row.get("smart_rule_json")?,
                        external_sync_target: row.get("external_sync_target")?,
                        item_count: row.get("item_count")?,
                        created_at: row.get("created_at")?,
                        updated_at: row.get("updated_at")?,
                    })
                })
                .map_err(map_sql_err)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(map_sql_err)?;
            Ok(rows)
        })
    }

    pub fn get_collection(&self, id: &str) -> AppResult<Option<Collection>> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT c.*,
                    (SELECT COUNT(*) FROM collection_items ci WHERE ci.collection_id = c.id) AS item_count
                 FROM collections c WHERE c.id = ?1",
                params![id],
                |row| {
                    let kind_str: String = row.get("kind")?;
                    let kind = if kind_str == "smart" {
                        CollectionKind::Smart
                    } else {
                        CollectionKind::Static
                    };
                    Ok(Collection {
                        id: row.get("id")?,
                        name: row.get("name")?,
                        kind,
                        icon: row.get("icon")?,
                        sort_order: row.get("sort_order")?,
                        smart_rule_json: row.get("smart_rule_json")?,
                        external_sync_target: row.get("external_sync_target")?,
                        item_count: row.get("item_count")?,
                        created_at: row.get("created_at")?,
                        updated_at: row.get("updated_at")?,
                    })
                },
            )
            .optional()
            .map_err(map_sql_err)
        })
    }

    pub fn save_collection(
        &self,
        id: Option<&str>,
        name: &str,
        kind: CollectionKind,
        icon: &str,
        sort_order: i64,
        smart_rule_json: Option<&str>,
    ) -> AppResult<Collection> {
        let now = chrono::Utc::now().to_rfc3339();
        let kind_str = match kind {
            CollectionKind::Static => "static",
            CollectionKind::Smart => "smart",
        };
        let col_id = id
            .map(|s| s.to_string())
            .unwrap_or_else(|| Uuid::new_v4().to_string());

        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO collections (
                    id, name, kind, icon, sort_order, smart_rule_json, created_at, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)
                ON CONFLICT(id) DO UPDATE SET
                    name = excluded.name,
                    kind = excluded.kind,
                    icon = excluded.icon,
                    sort_order = excluded.sort_order,
                    smart_rule_json = excluded.smart_rule_json,
                    updated_at = excluded.updated_at",
                params![col_id, name.trim(), kind_str, icon, sort_order, smart_rule_json, now],
            )
            .map_err(map_sql_err)?;
            Ok(())
        })?;
        self.get_collection(&col_id)?
            .ok_or_else(|| AppError::NotFound("Collection disappeared after save".into()))
    }

    pub fn delete_collection(&self, id: &str) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute("DELETE FROM collections WHERE id = ?1", params![id])
                .map_err(map_sql_err)?;
            Ok(())
        })
    }

    pub fn add_to_collection(
        &self,
        collection_id: &str,
        target_type: &str,
        target_ids: &[String],
    ) -> AppResult<()> {
        self.with_conn(|conn| {
            for (idx, tid) in target_ids.iter().enumerate() {
                conn.execute(
                    "INSERT OR IGNORE INTO collection_items (collection_id, target_type, target_id, sort_order)
                     VALUES (?1, ?2, ?3, ?4)",
                    params![collection_id, target_type, tid, idx as i64],
                )
                .map_err(map_sql_err)?;
            }
            Ok(())
        })
    }

    pub fn remove_from_collection(
        &self,
        collection_id: &str,
        target_type: &str,
        target_ids: &[String],
    ) -> AppResult<()> {
        self.with_conn(|conn| {
            for tid in target_ids {
                conn.execute(
                    "DELETE FROM collection_items
                     WHERE collection_id = ?1 AND target_type = ?2 AND target_id = ?3",
                    params![collection_id, target_type, tid],
                )
                .map_err(map_sql_err)?;
            }
            Ok(())
        })
    }

    pub fn list_tags(&self) -> AppResult<Vec<Tag>> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT t.id, t.name, t.color,
                        (SELECT COUNT(*) FROM entity_tags et WHERE et.tag_id = t.id) AS repo_count
                     FROM tags t
                     ORDER BY t.name ASC",
                )
                .map_err(map_sql_err)?;
            let rows = stmt
                .query_map([], |r| {
                    Ok(Tag {
                        id: r.get("id")?,
                        name: r.get("name")?,
                        color: r.get("color")?,
                        repo_count: r.get("repo_count")?,
                    })
                })
                .map_err(map_sql_err)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(map_sql_err)?;
            Ok(rows)
        })
    }

    pub fn create_tag(&self, name: &str, color: &str) -> AppResult<Tag> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(AppError::Validation("标签名称不能为空".into()));
        }
        let id = Uuid::new_v4().to_string();
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO tags (id, name, color) VALUES (?1, ?2, ?3)
                 ON CONFLICT(name) DO UPDATE SET color = excluded.color",
                params![id, trimmed, color],
            )
            .map_err(map_sql_err)?;
            conn.query_row(
                "SELECT t.id, t.name, t.color,
                    (SELECT COUNT(*) FROM entity_tags et WHERE et.tag_id = t.id) AS repo_count
                 FROM tags t WHERE t.name = ?1",
                params![trimmed],
                |r| {
                    Ok(Tag {
                        id: r.get("id")?,
                        name: r.get("name")?,
                        color: r.get("color")?,
                        repo_count: r.get("repo_count")?,
                    })
                },
            )
            .map_err(map_sql_err)
        })
    }

    pub fn delete_tag(&self, id: &str) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute("DELETE FROM tags WHERE id = ?1", params![id])
                .map_err(map_sql_err)?;
            Ok(())
        })
    }

    pub fn assign_tags_to_target(
        &self,
        target_type: &str,
        target_id: &str,
        tag_ids: &[String],
        replace: bool,
    ) -> AppResult<()> {
        self.with_conn(|conn| {
            if replace {
                conn.execute(
                    "DELETE FROM entity_tags WHERE target_type = ?1 AND target_id = ?2",
                    params![target_type, target_id],
                )
                .map_err(map_sql_err)?;
            }
            for tag_id in tag_ids {
                conn.execute(
                    "INSERT OR IGNORE INTO entity_tags (tag_id, target_type, target_id)
                     VALUES (?1, ?2, ?3)",
                    params![tag_id, target_type, target_id],
                )
                .map_err(map_sql_err)?;
            }
            if target_type == "local" {
                self.refresh_fts_for_local_conn(conn, target_id)?;
            }
            Ok(())
        })
    }
}

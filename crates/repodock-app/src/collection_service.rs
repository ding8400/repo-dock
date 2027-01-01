use std::sync::Arc;

use repodock_core::error::{AppError, AppResult};
use repodock_core::filters::{FilterLogic, FilterPredicate, SmartFilterRule};
use repodock_core::models::{Collection, CollectionKind, Tag};
use repodock_core::traits::BatchEventSink;
use repodock_db::Database;

#[derive(Clone)]
pub struct CollectionService {
    db: Database,
    events: Arc<dyn BatchEventSink>,
}

impl CollectionService {
    pub fn new(db: Database, events: Arc<dyn BatchEventSink>) -> Self {
        Self { db, events }
    }

    pub fn ensure_default_collections(&self) -> AppResult<()> {
        let existing = self.db.list_collections()?;
        if !existing.is_empty() {
            return Ok(());
        }
        self.db.save_collection(
            None,
            "常用主力仓库",
            CollectionKind::Static,
            "bookmark",
            0,
            None,
        )?;
        let stale_rule = SmartFilterRule {
            logic: FilterLogic::And,
            predicates: vec![FilterPredicate::InactiveDaysGreaterThan(90)],
        };
        self.db.save_collection(
            None,
            "超过 90 天未活跃",
            CollectionKind::Smart,
            "clock",
            1,
            Some(&serde_json::to_string(&stale_rule).unwrap_or_default()),
        )?;
        Ok(())
    }

    pub fn list_collections(&self) -> AppResult<Vec<Collection>> {
        self.db.list_collections()
    }

    pub fn save_collection(
        &self,
        id: Option<&str>,
        name: &str,
        kind: CollectionKind,
        icon: Option<&str>,
        sort_order: Option<i64>,
        smart_rule_json: Option<&str>,
    ) -> AppResult<Collection> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(AppError::Validation("列表名称不能为空".into()));
        }
        if kind == CollectionKind::Smart {
            if let Some(raw) = smart_rule_json {
                serde_json::from_str::<SmartFilterRule>(raw)
                    .map_err(|e| AppError::Validation(format!("智能筛选规则 JSON 无效: {e}")))?;
            }
        }
        let col = self.db.save_collection(
            id,
            trimmed,
            kind,
            icon.unwrap_or("folder"),
            sort_order.unwrap_or(10),
            smart_rule_json,
        )?;
        self.events.emit_repos_updated();
        Ok(col)
    }

    pub fn delete_collection(&self, id: &str) -> AppResult<()> {
        self.db.delete_collection(id)?;
        self.events.emit_repos_updated();
        Ok(())
    }

    pub fn assign_items(
        &self,
        collection_id: &str,
        target_type: &str,
        target_ids: &[String],
    ) -> AppResult<()> {
        self.db
            .add_to_collection(collection_id, target_type, target_ids)?;
        self.events.emit_repos_updated();
        Ok(())
    }

    pub fn remove_items(
        &self,
        collection_id: &str,
        target_type: &str,
        target_ids: &[String],
    ) -> AppResult<()> {
        self.db
            .remove_from_collection(collection_id, target_type, target_ids)?;
        self.events.emit_repos_updated();
        Ok(())
    }

    pub fn list_tags(&self) -> AppResult<Vec<Tag>> {
        self.db.list_tags()
    }

    pub fn create_tag(&self, name: &str, color: Option<&str>) -> AppResult<Tag> {
        let tag = self.db.create_tag(name, color.unwrap_or("#0ea5e9"))?;
        self.events.emit_repos_updated();
        Ok(tag)
    }

    pub fn delete_tag(&self, id: &str) -> AppResult<()> {
        self.db.delete_tag(id)?;
        self.events.emit_repos_updated();
        Ok(())
    }

    pub fn set_entity_tags(
        &self,
        target_type: &str,
        target_id: &str,
        tag_ids: &[String],
        replace: bool,
    ) -> AppResult<()> {
        self.db
            .assign_tags_to_target(target_type, target_id, tag_ids, replace)?;
        self.events.emit_repos_updated();
        Ok(())
    }
}

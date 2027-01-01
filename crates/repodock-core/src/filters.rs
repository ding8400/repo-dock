use serde::{Deserialize, Serialize};

use crate::models::{LocalHealthState, RemoteVisibility};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BuiltInSmartView {
    All,
    LocalAll,
    RemoteUncloned,
    LocalUnpublished,
    DirtyWorktree,
    NeedsSync,
    MissingPath,
    Archived,
    Favorites,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FilterLogic {
    And,
    Or,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RepoScope {
    Any,
    LocalOnly,
    RemoteOnly,
    Linked,
    HasLocal,
    HasRemote,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "field", content = "value", rename_all = "snake_case")]
pub enum FilterPredicate {
    Scope(RepoScope),
    IsDirty(bool),
    HasUnpushed(bool),
    NeedsPull(bool),
    IsUnpublished(bool),
    HealthState(LocalHealthState),
    Visibility(RemoteVisibility),
    IsArchived(bool),
    IsFavorite(bool),
    LanguageIn(Vec<String>),
    TagIn(Vec<String>),
    GroupEquals(String),
    BranchEquals(String),
    InactiveDaysGreaterThan(i64),
    SearchQuery(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmartFilterRule {
    pub logic: FilterLogic,
    pub predicates: Vec<FilterPredicate>,
}

impl Default for SmartFilterRule {
    fn default() -> Self {
        Self {
            logic: FilterLogic::And,
            predicates: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RepoSortField {
    Name,
    LastActivity,
    LastOpened,
    DirtyCount,
    AheadCount,
    BehindCount,
    Path,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SortDirection {
    Asc,
    Desc,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepositoryQuery {
    pub view: Option<BuiltInSmartView>,
    pub collection_id: Option<String>,
    pub tag_id: Option<String>,
    pub group_name: Option<String>,
    pub search: Option<String>,
    pub extra_rule: Option<SmartFilterRule>,
    pub sort_by: Option<RepoSortField>,
    pub sort_dir: Option<SortDirection>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

impl Default for RepositoryQuery {
    fn default() -> Self {
        Self {
            view: Some(BuiltInSmartView::All),
            collection_id: None,
            tag_id: None,
            group_name: None,
            search: None,
            extra_rule: None,
            sort_by: Some(RepoSortField::LastActivity),
            sort_dir: Some(SortDirection::Desc),
            limit: None,
            offset: None,
        }
    }
}

use repodock_core::models::{
    HostingProvider, RemoteRepository, RemoteSyncState, RemoteVisibility,
};
use serde_json::Value;

pub const LIST_REPOS_QUERY: &str = r#"
query ListRepos($cursor: String) {
  viewer {
    repositories(
      first: 100
      after: $cursor
      affiliations: [OWNER, COLLABORATOR, ORGANIZATION_MEMBER]
      ownerAffiliations: [OWNER, COLLABORATOR, ORGANIZATION_MEMBER]
      orderBy: { field: PUSHED_AT, direction: DESC }
    ) {
      pageInfo {
        hasNextPage
        endCursor
      }
      nodes {
        databaseId
        name
        nameWithOwner
        owner { login }
        description
        url
        sshUrl
        visibility
        defaultBranchRef { name }
        isArchived
        isFork
        viewerPermission
        primaryLanguage { name }
        stargazerCount
        forkCount
        issues(states: OPEN) { totalCount }
        pushedAt
        repositoryTopics(first: 20) {
          nodes { topic { name } }
        }
      }
    }
  }
}
"#;

pub fn parse_graphql_repo_page(
    account_id: &str,
    host: &str,
    body: &Value,
) -> Option<(Vec<RemoteRepository>, bool, Option<String>)> {
    if body.get("errors").is_some() {
        return None;
    }
    let repos_obj = body.get("data")?.get("viewer")?.get("repositories")?;
    let page_info = repos_obj.get("pageInfo")?;
    let has_next = page_info
        .get("hasNextPage")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let end_cursor = page_info
        .get("endCursor")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    let nodes = repos_obj.get("nodes")?.as_array()?;
    let now = chrono::Utc::now().to_rfc3339();
    let provider = if host == "github.com" {
        HostingProvider::GitHub
    } else {
        HostingProvider::GitHubEnterprise
    };

    let mut out = Vec::with_capacity(nodes.len());
    for node in nodes {
        if node.is_null() {
            continue;
        }
        let db_id = node
            .get("databaseId")
            .and_then(|v| v.as_i64())
            .map(|n| n.to_string())
            .unwrap_or_default();
        if db_id.is_empty() {
            continue;
        }
        let name = node["name"].as_str().unwrap_or("").to_string();
        let full_name = node["nameWithOwner"].as_str().unwrap_or("").to_string();
        let owner_login = node["owner"]["login"].as_str().unwrap_or("").to_string();
        let raw_url = node["url"].as_str().unwrap_or("").to_string();
        let clone_url_https = if raw_url.ends_with(".git") {
            raw_url
        } else {
            format!("{raw_url}.git")
        };
        let clone_url_ssh = node["sshUrl"].as_str().unwrap_or("").to_string();
        let visibility = match node["visibility"].as_str().unwrap_or("PRIVATE") {
            "PUBLIC" => RemoteVisibility::Public,
            "INTERNAL" => RemoteVisibility::Internal,
            _ => RemoteVisibility::Private,
        };
        let default_branch = node["defaultBranchRef"]["name"]
            .as_str()
            .unwrap_or("main")
            .to_string();
        let topics = node["repositoryTopics"]["nodes"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|t| t["topic"]["name"].as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();

        out.push(RemoteRepository {
            id: uuid::Uuid::new_v4().to_string(),
            account_id: Some(account_id.to_string()),
            provider: provider.clone(),
            host: host.to_string(),
            provider_repo_id: db_id,
            owner_login,
            name,
            full_name,
            description: node["description"].as_str().map(|s| s.to_string()),
            clone_url_https,
            clone_url_ssh,
            visibility,
            default_branch,
            is_archived: node["isArchived"].as_bool().unwrap_or(false),
            is_fork: node["isFork"].as_bool().unwrap_or(false),
            viewer_permission: node["viewerPermission"]
                .as_str()
                .unwrap_or("READ")
                .to_string(),
            topics,
            primary_language: node["primaryLanguage"]["name"]
                .as_str()
                .map(|s| s.to_string()),
            stargazers_count: node["stargazerCount"].as_i64().unwrap_or(0),
            forks_count: node["forkCount"].as_i64().unwrap_or(0),
            open_issues_count: node["issues"]["totalCount"].as_i64().unwrap_or(0),
            sync_state: RemoteSyncState::Active,
            pushed_at: node["pushedAt"].as_str().map(|s| s.to_string()),
            synced_at: now.clone(),
        });
    }

    Some((out, has_next, end_cursor))
}

pub fn parse_rest_repo_object(account_id: &str, host: &str, obj: &Value) -> RemoteRepository {
    let now = chrono::Utc::now().to_rfc3339();
    let provider = if host == "github.com" {
        HostingProvider::GitHub
    } else {
        HostingProvider::GitHubEnterprise
    };
    let visibility = if let Some(v) = obj.get("visibility").and_then(|v| v.as_str()) {
        RemoteVisibility::from_str_lossy(v)
    } else if obj.get("private").and_then(|v| v.as_bool()).unwrap_or(true) {
        RemoteVisibility::Private
    } else {
        RemoteVisibility::Public
    };

    let perms = obj.get("permissions");
    let viewer_permission = if perms.and_then(|p| p["admin"].as_bool()).unwrap_or(false) {
        "ADMIN"
    } else if perms.and_then(|p| p["maintain"].as_bool()).unwrap_or(false) {
        "MAINTAIN"
    } else if perms.and_then(|p| p["push"].as_bool()).unwrap_or(false) {
        "WRITE"
    } else if perms.and_then(|p| p["triage"].as_bool()).unwrap_or(false) {
        "TRIAGE"
    } else {
        "READ"
    };

    let topics = obj
        .get("topics")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|t| t.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();

    RemoteRepository {
        id: uuid::Uuid::new_v4().to_string(),
        account_id: Some(account_id.to_string()),
        provider,
        host: host.to_string(),
        provider_repo_id: obj["id"].as_i64().unwrap_or(0).to_string(),
        owner_login: obj["owner"]["login"].as_str().unwrap_or("").to_string(),
        name: obj["name"].as_str().unwrap_or("").to_string(),
        full_name: obj["full_name"].as_str().unwrap_or("").to_string(),
        description: obj["description"].as_str().map(|s| s.to_string()),
        clone_url_https: obj["clone_url"].as_str().unwrap_or("").to_string(),
        clone_url_ssh: obj["ssh_url"].as_str().unwrap_or("").to_string(),
        visibility,
        default_branch: obj["default_branch"]
            .as_str()
            .unwrap_or("main")
            .to_string(),
        is_archived: obj["archived"].as_bool().unwrap_or(false),
        is_fork: obj["fork"].as_bool().unwrap_or(false),
        viewer_permission: viewer_permission.to_string(),
        topics,
        primary_language: obj["language"].as_str().map(|s| s.to_string()),
        stargazers_count: obj["stargazers_count"].as_i64().unwrap_or(0),
        forks_count: obj["forks_count"].as_i64().unwrap_or(0),
        open_issues_count: obj["open_issues_count"].as_i64().unwrap_or(0),
        sync_state: RemoteSyncState::Active,
        pushed_at: obj["pushed_at"].as_str().map(|s| s.to_string()),
        synced_at: now,
    }
}

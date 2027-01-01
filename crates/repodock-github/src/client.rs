use std::sync::Arc;

use repodock_core::error::{AppError, AppResult};
use repodock_core::models::{
    Collaborator, CreatePullRequestInput, CreateRemoteRepoInput, GitHubOrg, PullRequestSummary,
    RemoteRepository, RemoteVisibility, UpdateRemoteRepoInput,
};
use serde_json::{json, Value};

use crate::auth::{api_base_for_host, graphql_url_for_host, normalize_github_host};
use crate::graphql::{parse_graphql_repo_page, parse_rest_repo_object, LIST_REPOS_QUERY};
use crate::http::{send_with_rate_limit_retry, HttpMethod, HttpRequest, HttpTransport};

#[derive(Clone)]
pub struct GitHubClient {
    transport: Arc<dyn HttpTransport>,
}

impl GitHubClient {
    pub fn new(transport: Arc<dyn HttpTransport>) -> Self {
        Self { transport }
    }

    pub fn transport(&self) -> &Arc<dyn HttpTransport> {
        &self.transport
    }

    fn auth_headers(token: &str) -> Vec<(String, String)> {
        vec![
            ("Accept".into(), "application/vnd.github+json".into()),
            ("Authorization".into(), format!("Bearer {}", token.trim())),
            ("X-GitHub-Api-Version".into(), "2022-11-28".into()),
        ]
    }

    /// Fetches all accessible repositories using paginated GraphQL v4 first,
    /// falling back transparently to paginated REST v3 when needed (e.g. Fine-grained PAT / GHES).
    pub async fn sync_accessible_repos(
        &self,
        account_id: &str,
        host: &str,
        token: &str,
    ) -> AppResult<(Vec<RemoteRepository>, bool)> {
        let host_norm = normalize_github_host(host);
        if let Ok(repos) = self.sync_via_graphql(account_id, &host_norm, token).await {
            return Ok((repos, false));
        }
        let repos = self.sync_via_rest(account_id, &host_norm, token).await?;
        Ok((repos, true))
    }

    async fn sync_via_graphql(
        &self,
        account_id: &str,
        host: &str,
        token: &str,
    ) -> AppResult<Vec<RemoteRepository>> {
        let url = graphql_url_for_host(host);
        let mut cursor: Option<String> = None;
        let mut all = Vec::new();

        for _ in 0..30 {
            let req = HttpRequest {
                method: HttpMethod::Post,
                url: url.clone(),
                headers: Self::auth_headers(token),
                json_body: Some(json!({
                    "query": LIST_REPOS_QUERY,
                    "variables": { "cursor": cursor }
                })),
            };
            let resp = send_with_rate_limit_retry(&self.transport, req).await?;
            if !resp.is_success() {
                return Err(resp.parse_api_error());
            }
            let val: Value = resp.json()?;
            let Some((page, has_next, end_cursor)) =
                parse_graphql_repo_page(account_id, host, &val)
            else {
                return Err(AppError::Validation("GraphQL 返回错误，回退 REST".into()));
            };
            all.extend(page);
            if !has_next || end_cursor.is_none() {
                break;
            }
            cursor = end_cursor;
        }
        Ok(all)
    }

    async fn sync_via_rest(
        &self,
        account_id: &str,
        host: &str,
        token: &str,
    ) -> AppResult<Vec<RemoteRepository>> {
        let base = api_base_for_host(host);
        let mut all = Vec::new();
        for page in 1..=30u32 {
            let url = format!(
                "{base}/user/repos?per_page=100&page={page}&affiliation=owner,collaborator,organization_member&sort=pushed"
            );
            let req = HttpRequest {
                method: HttpMethod::Get,
                url,
                headers: Self::auth_headers(token),
                json_body: None,
            };
            let resp = send_with_rate_limit_retry(&self.transport, req).await?;
            if !resp.is_success() {
                return Err(resp.parse_api_error());
            }
            let arr: Vec<Value> = resp.json()?;
            let count = arr.len();
            for obj in arr {
                all.push(parse_rest_repo_object(account_id, host, &obj));
            }
            if count < 100 {
                break;
            }
        }
        Ok(all)
    }

    pub async fn list_orgs(&self, host: &str, token: &str) -> AppResult<Vec<GitHubOrg>> {
        let url = format!("{}/user/orgs?per_page=100", api_base_for_host(host));
        let req = HttpRequest {
            method: HttpMethod::Get,
            url,
            headers: Self::auth_headers(token),
            json_body: None,
        };
        let resp = send_with_rate_limit_retry(&self.transport, req).await?;
        if !resp.is_success() {
            return Err(resp.parse_api_error());
        }
        let arr: Vec<Value> = resp.json()?;
        Ok(arr
            .into_iter()
            .map(|o| GitHubOrg {
                login: o["login"].as_str().unwrap_or("").to_string(),
                description: o["description"].as_str().map(|s| s.to_string()),
                avatar_url: o["avatar_url"].as_str().map(|s| s.to_string()),
            })
            .filter(|o| !o.login.is_empty())
            .collect())
    }

    pub async fn create_repo(
        &self,
        account_id: &str,
        host: &str,
        token: &str,
        input: &CreateRemoteRepoInput,
    ) -> AppResult<RemoteRepository> {
        let base = api_base_for_host(host);
        let url = if let Some(org) = input.owner_org.as_deref().filter(|s| !s.trim().is_empty()) {
            format!("{base}/orgs/{org}/repos")
        } else {
            format!("{base}/user/repos")
        };
        let is_private = !matches!(input.visibility, RemoteVisibility::Public);
        let req = HttpRequest {
            method: HttpMethod::Post,
            url,
            headers: Self::auth_headers(token),
            json_body: Some(json!({
                "name": input.name.trim(),
                "description": input.description,
                "private": is_private,
                "visibility": input.visibility.as_str(),
                "auto_init": input.auto_init,
            })),
        };
        let resp = send_with_rate_limit_retry(&self.transport, req).await?;
        if !resp.is_success() {
            return Err(resp.parse_api_error());
        }
        let val: Value = resp.json()?;
        Ok(parse_rest_repo_object(account_id, &normalize_github_host(host), &val))
    }

    pub async fn update_repo(
        &self,
        account_id: &str,
        host: &str,
        token: &str,
        full_name: &str,
        patch: &UpdateRemoteRepoInput,
    ) -> AppResult<RemoteRepository> {
        let url = format!("{}/repos/{full_name}", api_base_for_host(host));
        let mut body = serde_json::Map::new();
        if let Some(ref name) = patch.name {
            body.insert("name".into(), json!(name.trim()));
        }
        if let Some(ref desc) = patch.description {
            body.insert("description".into(), json!(desc));
        }
        if let Some(ref vis) = patch.visibility {
            body.insert("visibility".into(), json!(vis.as_str()));
            body.insert(
                "private".into(),
                json!(!matches!(vis, RemoteVisibility::Public)),
            );
        }
        if let Some(ref branch) = patch.default_branch {
            body.insert("default_branch".into(), json!(branch.trim()));
        }
        if let Some(arch) = patch.is_archived {
            body.insert("archived".into(), json!(arch));
        }
        let req = HttpRequest {
            method: HttpMethod::Patch,
            url,
            headers: Self::auth_headers(token),
            json_body: Some(Value::Object(body)),
        };
        let resp = send_with_rate_limit_retry(&self.transport, req).await?;
        if !resp.is_success() {
            return Err(resp.parse_api_error());
        }
        let val: Value = resp.json()?;
        Ok(parse_rest_repo_object(account_id, &normalize_github_host(host), &val))
    }

    pub async fn replace_topics(
        &self,
        host: &str,
        token: &str,
        full_name: &str,
        topics: &[String],
    ) -> AppResult<Vec<String>> {
        let cleaned: Vec<String> = topics
            .iter()
            .map(|t| t.trim().to_ascii_lowercase())
            .filter(|t| !t.is_empty())
            .collect();
        let url = format!("{}/repos/{full_name}/topics", api_base_for_host(host));
        let req = HttpRequest {
            method: HttpMethod::Put,
            url,
            headers: Self::auth_headers(token),
            json_body: Some(json!({ "names": cleaned })),
        };
        let resp = send_with_rate_limit_retry(&self.transport, req).await?;
        if !resp.is_success() {
            return Err(resp.parse_api_error());
        }
        let val: Value = resp.json()?;
        let out = val["names"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or(cleaned);
        Ok(out)
    }

    pub async fn fork_repo(
        &self,
        account_id: &str,
        host: &str,
        token: &str,
        full_name: &str,
        target_org: Option<&str>,
    ) -> AppResult<RemoteRepository> {
        let url = format!("{}/repos/{full_name}/forks", api_base_for_host(host));
        let mut body = serde_json::Map::new();
        if let Some(org) = target_org.filter(|s| !s.trim().is_empty()) {
            body.insert("organization".into(), json!(org.trim()));
        }
        let req = HttpRequest {
            method: HttpMethod::Post,
            url,
            headers: Self::auth_headers(token),
            json_body: Some(Value::Object(body)),
        };
        let resp = send_with_rate_limit_retry(&self.transport, req).await?;
        if !resp.is_success() {
            return Err(resp.parse_api_error());
        }
        let val: Value = resp.json()?;
        Ok(parse_rest_repo_object(account_id, &normalize_github_host(host), &val))
    }

    pub async fn transfer_repo(
        &self,
        account_id: &str,
        host: &str,
        token: &str,
        full_name: &str,
        new_owner: &str,
    ) -> AppResult<RemoteRepository> {
        let url = format!("{}/repos/{full_name}/transfer", api_base_for_host(host));
        let req = HttpRequest {
            method: HttpMethod::Post,
            url,
            headers: Self::auth_headers(token),
            json_body: Some(json!({ "new_owner": new_owner.trim() })),
        };
        let resp = send_with_rate_limit_retry(&self.transport, req).await?;
        if !resp.is_success() {
            return Err(resp.parse_api_error());
        }
        let val: Value = resp.json()?;
        Ok(parse_rest_repo_object(account_id, &normalize_github_host(host), &val))
    }

    pub async fn delete_repo(&self, host: &str, token: &str, full_name: &str) -> AppResult<()> {
        let url = format!("{}/repos/{full_name}", api_base_for_host(host));
        let req = HttpRequest {
            method: HttpMethod::Delete,
            url,
            headers: Self::auth_headers(token),
            json_body: None,
        };
        let resp = send_with_rate_limit_retry(&self.transport, req).await?;
        if !resp.is_success() {
            return Err(resp.parse_api_error());
        }
        Ok(())
    }

    pub async fn list_collaborators(
        &self,
        host: &str,
        token: &str,
        full_name: &str,
    ) -> AppResult<Vec<Collaborator>> {
        let url = format!(
            "{}/repos/{full_name}/collaborators?per_page=100",
            api_base_for_host(host)
        );
        let req = HttpRequest {
            method: HttpMethod::Get,
            url,
            headers: Self::auth_headers(token),
            json_body: None,
        };
        let resp = send_with_rate_limit_retry(&self.transport, req).await?;
        if !resp.is_success() {
            return Err(resp.parse_api_error());
        }
        let arr: Vec<Value> = resp.json()?;
        Ok(arr
            .into_iter()
            .map(|c| {
                let perms = c.get("permissions");
                let permission = if perms.and_then(|p| p["admin"].as_bool()).unwrap_or(false) {
                    "admin"
                } else if perms.and_then(|p| p["maintain"].as_bool()).unwrap_or(false) {
                    "maintain"
                } else if perms.and_then(|p| p["push"].as_bool()).unwrap_or(false) {
                    "push"
                } else if perms.and_then(|p| p["triage"].as_bool()).unwrap_or(false) {
                    "triage"
                } else {
                    "pull"
                };
                Collaborator {
                    login: c["login"].as_str().unwrap_or("").to_string(),
                    avatar_url: c["avatar_url"].as_str().map(|s| s.to_string()),
                    permission: permission.to_string(),
                }
            })
            .collect())
    }

    pub async fn upsert_collaborator(
        &self,
        host: &str,
        token: &str,
        full_name: &str,
        username: &str,
        permission: &str,
    ) -> AppResult<()> {
        let url = format!(
            "{}/repos/{full_name}/collaborators/{}",
            api_base_for_host(host),
            username.trim()
        );
        let req = HttpRequest {
            method: HttpMethod::Put,
            url,
            headers: Self::auth_headers(token),
            json_body: Some(json!({ "permission": permission.trim() })),
        };
        let resp = send_with_rate_limit_retry(&self.transport, req).await?;
        if !resp.is_success() {
            return Err(resp.parse_api_error());
        }
        Ok(())
    }

    pub async fn remove_collaborator(
        &self,
        host: &str,
        token: &str,
        full_name: &str,
        username: &str,
    ) -> AppResult<()> {
        let url = format!(
            "{}/repos/{full_name}/collaborators/{}",
            api_base_for_host(host),
            username.trim()
        );
        let req = HttpRequest {
            method: HttpMethod::Delete,
            url,
            headers: Self::auth_headers(token),
            json_body: None,
        };
        let resp = send_with_rate_limit_retry(&self.transport, req).await?;
        if !resp.is_success() {
            return Err(resp.parse_api_error());
        }
        Ok(())
    }

    pub async fn list_pull_requests(
        &self,
        host: &str,
        token: &str,
        full_name: &str,
        state: &str,
    ) -> AppResult<Vec<PullRequestSummary>> {
        let safe_state = match state {
            "closed" | "all" => state,
            _ => "open",
        };
        let url = format!(
            "{}/repos/{full_name}/pulls?state={safe_state}&sort=updated&direction=desc&per_page=30",
            api_base_for_host(host)
        );
        let req = HttpRequest {
            method: HttpMethod::Get,
            url,
            headers: Self::auth_headers(token),
            json_body: None,
        };
        let resp = send_with_rate_limit_retry(&self.transport, req).await?;
        if !resp.is_success() {
            return Err(resp.parse_api_error());
        }
        let arr: Vec<Value> = resp.json()?;
        let mut out = Vec::with_capacity(arr.len());
        for pr in arr {
            let head_sha = pr["head"]["sha"].as_str().unwrap_or("").to_string();
            let check_state = if !head_sha.is_empty() && out.len() < 10 {
                self.get_commit_check_state(host, token, full_name, &head_sha)
                    .await
                    .ok()
                    .flatten()
            } else {
                None
            };
            out.push(PullRequestSummary {
                number: pr["number"].as_u64().unwrap_or(0),
                title: pr["title"].as_str().unwrap_or("").to_string(),
                state: pr["state"].as_str().unwrap_or("open").to_string(),
                draft: pr["draft"].as_bool().unwrap_or(false),
                author_login: pr["user"]["login"].as_str().unwrap_or("unknown").to_string(),
                head_ref: pr["head"]["ref"].as_str().unwrap_or("").to_string(),
                head_sha,
                base_ref: pr["base"]["ref"].as_str().unwrap_or("").to_string(),
                html_url: pr["html_url"].as_str().unwrap_or("").to_string(),
                updated_at: pr["updated_at"].as_str().unwrap_or("").to_string(),
                check_state,
                comments: pr["comments"].as_u64(),
            });
        }
        Ok(out)
    }

    pub async fn get_commit_check_state(
        &self,
        host: &str,
        token: &str,
        full_name: &str,
        sha: &str,
    ) -> AppResult<Option<String>> {
        let url = format!(
            "{}/repos/{full_name}/commits/{sha}/status",
            api_base_for_host(host)
        );
        let req = HttpRequest {
            method: HttpMethod::Get,
            url,
            headers: Self::auth_headers(token),
            json_body: None,
        };
        let resp = send_with_rate_limit_retry(&self.transport, req).await?;
        if !resp.is_success() {
            return Ok(None);
        }
        let val: Value = resp.json()?;
        let state = val["state"].as_str().map(|s| s.to_string());
        let total = val["total_count"].as_u64().unwrap_or(0);
        if total == 0 {
            Ok(None)
        } else {
            Ok(state)
        }
    }

    pub async fn create_pull_request(
        &self,
        host: &str,
        token: &str,
        full_name: &str,
        input: &CreatePullRequestInput,
    ) -> AppResult<PullRequestSummary> {
        let url = format!("{}/repos/{full_name}/pulls", api_base_for_host(host));
        let req = HttpRequest {
            method: HttpMethod::Post,
            url,
            headers: Self::auth_headers(token),
            json_body: Some(json!({
                "title": input.title.trim(),
                "body": input.body,
                "head": input.head.trim(),
                "base": input.base.trim(),
                "draft": input.draft,
            })),
        };
        let resp = send_with_rate_limit_retry(&self.transport, req).await?;
        if !resp.is_success() {
            return Err(resp.parse_api_error());
        }
        let pr: Value = resp.json()?;
        Ok(PullRequestSummary {
            number: pr["number"].as_u64().unwrap_or(0),
            title: pr["title"].as_str().unwrap_or("").to_string(),
            state: pr["state"].as_str().unwrap_or("open").to_string(),
            draft: pr["draft"].as_bool().unwrap_or(false),
            author_login: pr["user"]["login"].as_str().unwrap_or("unknown").to_string(),
            head_ref: pr["head"]["ref"].as_str().unwrap_or("").to_string(),
            head_sha: pr["head"]["sha"].as_str().unwrap_or("").to_string(),
            base_ref: pr["base"]["ref"].as_str().unwrap_or("").to_string(),
            html_url: pr["html_url"].as_str().unwrap_or("").to_string(),
            updated_at: pr["updated_at"].as_str().unwrap_or("").to_string(),
            check_state: None,
            comments: pr["comments"].as_u64(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::{parse_gh_auth_status, poll_device_flow_once, start_device_flow, verify_token, RawDevicePollOutcome};
    use crate::http::MockHttpTransport;

    #[tokio::test]
    async fn verifies_pat_and_parses_device_flow_and_gh_cli_output() {
        let mock = Arc::new(MockHttpTransport::new());
        mock.push_json_with_headers(
            200,
            vec![("x-oauth-scopes", "repo, read:org, delete_repo")],
            json!({ "id": 42, "login": "octocat", "name": "Octo Cat" }),
        );
        let transport: Arc<dyn HttpTransport> = mock.clone();
        let (viewer, scopes) = verify_token(&transport, "github.com", "ghp_test").await.unwrap();
        assert_eq!(viewer.login, "octocat");
        assert_eq!(scopes, vec!["repo", "read:org", "delete_repo"]);

        mock.push_json(
            200,
            json!({
                "device_code": "dc-1",
                "user_code": "ABCD-1234",
                "verification_uri": "https://github.com/login/device",
                "expires_in": 900,
                "interval": 5
            }),
        );
        let init = start_device_flow(&transport, "github.com", "client-1").await.unwrap();
        assert_eq!(init.user_code, "ABCD-1234");

        mock.push_json(200, json!({ "error": "authorization_pending" }));
        assert!(matches!(
            poll_device_flow_once(&transport, "github.com", "client-1", "dc-1").await.unwrap(),
            RawDevicePollOutcome::Pending { .. }
        ));

        let gh_out = "github.com\n  ✓ Logged in to github.com account octocat (keyring)\n  - Token scopes: 'gist', 'read:org', 'repo'\n";
        let detected = parse_gh_auth_status(gh_out);
        assert_eq!(detected.len(), 1);
        assert_eq!(detected[0].login, "octocat");
        assert_eq!(detected[0].scopes, vec!["gist", "read:org", "repo"]);
    }

    #[tokio::test]
    async fn syncs_graphql_pages_and_falls_back_to_rest_on_error() {
        let mock = Arc::new(MockHttpTransport::new());
        // Page 1 GraphQL
        mock.push_json(
            200,
            json!({
                "data": {
                    "viewer": {
                        "repositories": {
                            "pageInfo": { "hasNextPage": true, "endCursor": "c1" },
                            "nodes": [{
                                "databaseId": 1001,
                                "name": "alpha",
                                "nameWithOwner": "acme/alpha",
                                "owner": { "login": "acme" },
                                "description": "first repo",
                                "url": "https://github.com/acme/alpha",
                                "sshUrl": "git@github.com:acme/alpha.git",
                                "visibility": "PRIVATE",
                                "defaultBranchRef": { "name": "main" },
                                "isArchived": false,
                                "isFork": false,
                                "viewerPermission": "ADMIN",
                                "primaryLanguage": { "name": "Rust" },
                                "stargazerCount": 5,
                                "forkCount": 1,
                                "issues": { "totalCount": 0 },
                                "pushedAt": "2027-01-01T00:00:00Z",
                                "repositoryTopics": { "nodes": [{ "topic": { "name": "rust" } }] }
                            }]
                        }
                    }
                }
            }),
        );
        // Page 2 GraphQL
        mock.push_json(
            200,
            json!({
                "data": {
                    "viewer": {
                        "repositories": {
                            "pageInfo": { "hasNextPage": false, "endCursor": null },
                            "nodes": [{
                                "databaseId": 1002,
                                "name": "beta",
                                "nameWithOwner": "acme/beta",
                                "owner": { "login": "acme" },
                                "url": "https://github.com/acme/beta",
                                "sshUrl": "git@github.com:acme/beta.git",
                                "visibility": "PUBLIC",
                                "defaultBranchRef": { "name": "main" },
                                "isArchived": true,
                                "isFork": false,
                                "viewerPermission": "READ",
                                "stargazerCount": 1,
                                "forkCount": 0,
                                "issues": { "totalCount": 0 },
                                "repositoryTopics": { "nodes": [] }
                            }]
                        }
                    }
                }
            }),
        );

        let client = GitHubClient::new(mock.clone());
        let (repos, fallback) = client.sync_accessible_repos("acc-1", "github.com", "tok").await.unwrap();
        assert!(!fallback);
        assert_eq!(repos.len(), 2);
        assert_eq!(repos[0].full_name, "acme/alpha");
        assert!(repos[0].can_admin());
        assert!(!repos[1].can_write());

        // Now force GraphQL error -> automatic REST fallback
        mock.push_json(200, json!({ "errors": [{ "message": "Resource not accessible" }] }));
        mock.push_json(
            200,
            json!([{
                "id": 2001,
                "name": "gamma",
                "full_name": "acme/gamma",
                "owner": { "login": "acme" },
                "clone_url": "https://github.com/acme/gamma.git",
                "ssh_url": "git@github.com:acme/gamma.git",
                "private": true,
                "default_branch": "main",
                "archived": false,
                "fork": false,
                "permissions": { "admin": false, "push": true },
                "topics": ["cli"]
            }]),
        );
        let (rest_repos, used_fallback) = client.sync_accessible_repos("acc-1", "github.com", "tok").await.unwrap();
        assert!(used_fallback);
        assert_eq!(rest_repos.len(), 1);
        assert_eq!(rest_repos[0].full_name, "acme/gamma");
        assert!(rest_repos[0].can_write());
        assert!(!rest_repos[0].can_admin());
    }

    #[tokio::test]
    async fn retries_once_on_429_with_short_retry_after() {
        let mock = Arc::new(MockHttpTransport::new());
        mock.push_json_with_headers(429, vec![("retry-after", "0")], json!({ "message": "slow down" }));
        mock.push_json(200, json!({ "names": ["git", "desktop"] }));
        let client = GitHubClient::new(mock.clone());
        let topics = client
            .replace_topics("github.com", "tok", "acme/alpha", &["Git".into(), "Desktop".into()])
            .await
            .unwrap();
        assert_eq!(topics, vec!["git", "desktop"]);
        assert_eq!(mock.take_recorded().len(), 2);
    }

    #[tokio::test]
    async fn lists_checks_and_creates_pull_requests() {
        let mock = Arc::new(MockHttpTransport::new());
        mock.push_json(
            200,
            json!([{
                "number": 42,
                "title": "feat: conflict resolver",
                "state": "open",
                "draft": false,
                "user": { "login": "octocat" },
                "head": { "ref": "feat/conflicts", "sha": "deadbeef" },
                "base": { "ref": "main" },
                "html_url": "https://github.com/acme/alpha/pull/42",
                "updated_at": "2027-01-01T00:00:00Z",
                "comments": 3
            }]),
        );
        mock.push_json(200, json!({ "state": "success", "total_count": 2 }));

        let client = GitHubClient::new(mock.clone());
        let prs = client
            .list_pull_requests("github.com", "tok", "acme/alpha", "open")
            .await
            .unwrap();
        assert_eq!(prs.len(), 1);
        assert_eq!(prs[0].number, 42);
        assert_eq!(prs[0].check_state.as_deref(), Some("success"));

        mock.push_json(
            201,
            json!({
                "number": 43,
                "title": "chore: docs",
                "state": "open",
                "draft": true,
                "user": { "login": "octocat" },
                "head": { "ref": "docs/update", "sha": "cafebabe" },
                "base": { "ref": "main" },
                "html_url": "https://github.com/acme/alpha/pull/43",
                "updated_at": "2027-01-01T01:00:00Z",
                "comments": 0
            }),
        );
        let created = client
            .create_pull_request(
                "github.com",
                "tok",
                "acme/alpha",
                &CreatePullRequestInput {
                    title: "chore: docs".into(),
                    body: Some("Update readme".into()),
                    head: "docs/update".into(),
                    base: "main".into(),
                    draft: true,
                },
            )
            .await
            .unwrap();
        assert_eq!(created.number, 43);
        assert!(created.draft);
    }
}

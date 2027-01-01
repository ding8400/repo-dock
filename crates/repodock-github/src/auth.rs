use std::process::Stdio;
use std::sync::Arc;

use repodock_core::error::{AppError, AppResult};
use repodock_core::models::{DeviceFlowInitResponse, GhCliDetectedAccount};
use serde::Deserialize;
use serde_json::json;
use tokio::process::Command;

use crate::http::{send_with_rate_limit_retry, HttpMethod, HttpRequest, HttpTransport};

pub fn normalize_github_host(raw: &str) -> String {
    let trimmed = raw
        .trim()
        .trim_end_matches('/')
        .strip_prefix("https://")
        .or_else(|| raw.trim().trim_end_matches('/').strip_prefix("http://"))
        .unwrap_or_else(|| raw.trim().trim_end_matches('/'));
    if trimmed.is_empty() {
        "github.com".to_string()
    } else {
        trimmed.to_ascii_lowercase()
    }
}

pub fn api_base_for_host(host: &str) -> String {
    let h = normalize_github_host(host);
    if h == "github.com" {
        "https://api.github.com".to_string()
    } else {
        format!("https://{h}/api/v3")
    }
}

pub fn graphql_url_for_host(host: &str) -> String {
    let h = normalize_github_host(host);
    if h == "github.com" {
        "https://api.github.com/graphql".to_string()
    } else {
        format!("https://{h}/api/graphql")
    }
}

pub fn oauth_base_for_host(host: &str) -> String {
    let h = normalize_github_host(host);
    format!("https://{h}")
}

#[derive(Debug, Clone, Deserialize)]
pub struct GitHubViewer {
    pub id: i64,
    pub login: String,
    pub name: Option<String>,
    pub avatar_url: Option<String>,
}

pub async fn verify_token(
    transport: &Arc<dyn HttpTransport>,
    host: &str,
    token: &str,
) -> AppResult<(GitHubViewer, Vec<String>)> {
    let clean_token = token.trim();
    if clean_token.is_empty() {
        return Err(AppError::Validation("访问令牌不能为空".into()));
    }
    let url = format!("{}/user", api_base_for_host(host));
    let req = HttpRequest {
        method: HttpMethod::Get,
        url,
        headers: vec![
            ("Accept".into(), "application/vnd.github+json".into()),
            ("Authorization".into(), format!("Bearer {clean_token}")),
            ("X-GitHub-Api-Version".into(), "2022-11-28".into()),
        ],
        json_body: None,
    };
    let resp = send_with_rate_limit_retry(transport, req).await?;
    if !resp.is_success() {
        return Err(resp.parse_api_error());
    }
    let viewer: GitHubViewer = resp.json()?;
    let scopes: Vec<String> = resp
        .header("x-oauth-scopes")
        .map(|s| {
            s.split(',')
                .map(|part| part.trim().to_string())
                .filter(|part| !part.is_empty())
                .collect()
        })
        .unwrap_or_default();
    Ok((viewer, scopes))
}

pub async fn start_device_flow(
    transport: &Arc<dyn HttpTransport>,
    host: &str,
    client_id: &str,
) -> AppResult<DeviceFlowInitResponse> {
    let cid = client_id.trim();
    if cid.is_empty() {
        return Err(AppError::Validation("OAuth Client ID 不能为空".into()));
    }
    let url = format!("{}/login/device/code", oauth_base_for_host(host));
    let req = HttpRequest {
        method: HttpMethod::Post,
        url,
        headers: vec![("Accept".into(), "application/json".into())],
        json_body: Some(json!({
            "client_id": cid,
            "scope": "repo read:org delete_repo"
        })),
    };
    let resp = send_with_rate_limit_retry(transport, req).await?;
    if !resp.is_success() {
        return Err(resp.parse_api_error());
    }
    let val: serde_json::Value = resp.json()?;
    Ok(DeviceFlowInitResponse {
        device_code: val["device_code"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
        user_code: val["user_code"].as_str().unwrap_or_default().to_string(),
        verification_uri: val["verification_uri"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
        expires_in: val["expires_in"].as_u64().unwrap_or(900),
        interval: val["interval"].as_u64().unwrap_or(5),
    })
}

pub enum RawDevicePollOutcome {
    Complete { access_token: String },
    Pending { interval: Option<u64> },
    SlowDown { interval: u64 },
    Expired,
    AccessDenied,
    Error(String),
}

pub async fn poll_device_flow_once(
    transport: &Arc<dyn HttpTransport>,
    host: &str,
    client_id: &str,
    device_code: &str,
) -> AppResult<RawDevicePollOutcome> {
    let url = format!("{}/login/oauth/access_token", oauth_base_for_host(host));
    let req = HttpRequest {
        method: HttpMethod::Post,
        url,
        headers: vec![("Accept".into(), "application/json".into())],
        json_body: Some(json!({
            "client_id": client_id.trim(),
            "device_code": device_code.trim(),
            "grant_type": "urn:ietf:params:oauth:grant-type:device_code"
        })),
    };
    let resp = send_with_rate_limit_retry(transport, req).await?;
    if !resp.is_success() {
        return Err(resp.parse_api_error());
    }
    let val: serde_json::Value = resp.json()?;
    if let Some(tok) = val.get("access_token").and_then(|v| v.as_str()) {
        return Ok(RawDevicePollOutcome::Complete {
            access_token: tok.to_string(),
        });
    }
    let err = val.get("error").and_then(|v| v.as_str()).unwrap_or("");
    let interval = val.get("interval").and_then(|v| v.as_u64());
    Ok(match err {
        "authorization_pending" => RawDevicePollOutcome::Pending { interval },
        "slow_down" => RawDevicePollOutcome::SlowDown {
            interval: interval.unwrap_or(10),
        },
        "expired_token" => RawDevicePollOutcome::Expired,
        "access_denied" => RawDevicePollOutcome::AccessDenied,
        other => {
            let desc = val
                .get("error_description")
                .and_then(|v| v.as_str())
                .unwrap_or(other);
            RawDevicePollOutcome::Error(desc.to_string())
        }
    })
}

/// Detects accounts already authenticated in local GitHub CLI (`gh`).
/// Uses argv execution only (never shell).
pub async fn detect_gh_cli_accounts() -> Vec<GhCliDetectedAccount> {
    let Ok(out) = Command::new("gh")
        .args(["auth", "status"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .await
    else {
        return Vec::new();
    };
    let combined = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    parse_gh_auth_status(&combined)
}

pub fn parse_gh_auth_status(output: &str) -> Vec<GhCliDetectedAccount> {
    let mut accounts = Vec::new();
    let mut current_host = String::new();
    let mut pending_login: Option<String> = None;

    for raw_line in output.lines() {
        let line = raw_line.trim();
        if let Some((_, rest)) = line.split_once("Logged in to ") {
            if let Some((host, tail)) = rest.split_once(" account ") {
                current_host = normalize_github_host(host);
                let login = tail
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .trim_matches(|c| c == '(' || c == ')' || c == ',')
                    .to_string();
                if !login.is_empty() {
                    pending_login = Some(login.clone());
                    accounts.push(GhCliDetectedAccount {
                        host: current_host.clone(),
                        login,
                        scopes: Vec::new(),
                    });
                }
            }
        } else if line.contains("Token scopes:") {
            if let Some((_, rest)) = line.split_once("Token scopes:") {
                let scopes: Vec<String> = rest
                    .split(',')
                    .map(|s| s.trim().trim_matches('\'').trim_matches('"').to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
                if let Some(last) = accounts.last_mut() {
                    if Some(&last.login) == pending_login.as_ref() {
                        last.scopes = scopes;
                    }
                }
            }
        } else if !line.contains(' ') && line.contains('.') && current_host.is_empty() {
            current_host = normalize_github_host(line);
        }
    }
    accounts
}

pub async fn extract_gh_cli_token(host: &str) -> AppResult<String> {
    let norm = normalize_github_host(host);
    let out = Command::new("gh")
        .args(["auth", "token", "--hostname", &norm])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .await
        .map_err(|e| AppError::Filesystem(format!("无法执行 gh CLI: {e}")))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(AppError::PermissionDenied(format!(
            "无法从 gh 读取 {norm} 的凭证: {stderr}"
        )));
    }
    let token = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if token.is_empty() {
        return Err(AppError::PermissionDenied("gh 返回了空令牌".into()));
    }
    Ok(token)
}

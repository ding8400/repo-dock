use std::sync::Arc;

use chrono::Utc;
use repodock_core::error::{AppError, AppResult};
use repodock_core::models::{UpdateAssetInfo, UpdateCheckResult, UpdateStatus};
use repodock_db::Database;
use repodock_github::http::send_with_rate_limit_retry;
use repodock_github::{HttpMethod, HttpRequest, HttpTransport};
use serde::Deserialize;

use crate::account_service::AccountService;

pub const DEFAULT_UPDATE_REPO: &str = "ding8400/repo-dock";

#[derive(Debug, Deserialize)]
struct GitHubReleaseAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

#[derive(Debug, Deserialize)]
struct GitHubReleaseResponse {
    tag_name: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    html_url: Option<String>,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    assets: Vec<GitHubReleaseAsset>,
}

/// Validates a strict `owner/repo` identifier to prevent URL path injection / SSRF.
pub fn validate_repo_slug(raw: &str) -> Option<(String, String)> {
    let trimmed = raw.trim().trim_matches('/');
    let mut parts = trimmed.split('/');
    let owner = parts.next()?;
    let repo = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    let valid_seg = |s: &str| {
        !s.is_empty()
            && s.len() <= 100
            && s != "."
            && s != ".."
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
    };
    if valid_seg(owner) && valid_seg(repo) {
        Some((owner.to_string(), repo.to_string()))
    } else {
        None
    }
}

/// Parses a semantic version string such as `v1.2.3` or `0.10.0-beta.1`.
pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64, Option<String>)> {
    let cleaned = raw.trim().trim_start_matches(['v', 'V']);
    let (core, pre) = match cleaned.split_once('-') {
        Some((c, p)) => (c, Some(p.to_string())),
        None => (cleaned, None),
    };
    let core = core.split_once('+').map(|(c, _)| c).unwrap_or(core);
    let mut nums = core.split('.');
    let major = nums.next()?.parse::<u64>().ok()?;
    let minor = nums.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = nums.next().unwrap_or("0").parse::<u64>().ok()?;
    if nums.next().is_some() {
        return None;
    }
    Some((major, minor, patch, pre))
}

/// Returns true when `latest` is strictly newer than `current`.
pub fn is_newer_version(current: &str, latest: &str) -> bool {
    let (Some(cur), Some(lat)) = (parse_semver(current), parse_semver(latest)) else {
        return false;
    };
    match (lat.0, lat.1, lat.2).cmp(&(cur.0, cur.1, cur.2)) {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Less => false,
        std::cmp::Ordering::Equal => match (&cur.3, &lat.3) {
            (Some(_), None) => true, // stable beats prerelease of same core version
            (None, Some(_)) => false,
            (Some(c), Some(l)) => l > c,
            (None, None) => false,
        },
    }
}

/// Selects the best installer asset for the given OS and architecture.
pub fn pick_platform_asset(
    assets: &[UpdateAssetInfo],
    os: &str,
    arch: &str,
) -> Option<UpdateAssetInfo> {
    let preferred_exts: &[&str] = match os {
        "macos" => &[".dmg", ".app.tar.gz", ".zip"],
        "windows" => &[".msi", ".exe", ".zip"],
        "linux" => &[".AppImage", ".deb", ".rpm", ".tar.gz"],
        _ => &[],
    };
    let arch_hints: &[&str] = match arch {
        "aarch64" | "arm64" => &["aarch64", "arm64", "universal"],
        "x86_64" | "amd64" => &["x64", "x86_64", "amd64", "universal"],
        _ => &[],
    };

    for ext in preferred_exts {
        let ext_lower = ext.to_ascii_lowercase();
        let candidates: Vec<&UpdateAssetInfo> = assets
            .iter()
            .filter(|a| a.name.to_ascii_lowercase().ends_with(&ext_lower))
            .collect();
        if candidates.is_empty() {
            continue;
        }
        if let Some(matched) = candidates.iter().find(|a| {
            let name = a.name.to_ascii_lowercase();
            arch_hints.iter().any(|h| name.contains(h))
        }) {
            return Some((*matched).clone());
        }
        return Some(candidates[0].clone());
    }
    None
}

#[derive(Clone)]
pub struct UpdateService {
    db: Database,
    transport: Arc<dyn HttpTransport>,
    accounts: AccountService,
}

impl UpdateService {
    pub fn new(
        db: Database,
        transport: Arc<dyn HttpTransport>,
        accounts: AccountService,
    ) -> Self {
        Self {
            db,
            transport,
            accounts,
        }
    }

    pub async fn check_for_updates(
        &self,
        repo_override: Option<&str>,
    ) -> AppResult<UpdateCheckResult> {
        let current_version = env!("CARGO_PKG_VERSION").to_string();
        let settings = self.db.get_app_settings()?;
        let configured_repo = repo_override
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                if settings.update_repo.trim().is_empty() {
                    DEFAULT_UPDATE_REPO
                } else {
                    settings.update_repo.trim()
                }
            });

        let Some((owner, repo)) = validate_repo_slug(configured_repo) else {
            return Err(AppError::Validation(format!(
                "无效的更新仓库地址: {configured_repo}（应为 owner/repo 格式）"
            )));
        };

        let url = format!("https://api.github.com/repos/{owner}/{repo}/releases/latest");
        let mut headers = vec![
            ("Accept".to_string(), "application/vnd.github+json".to_string()),
            (
                "User-Agent".to_string(),
                format!("RepoDock/{current_version}"),
            ),
        ];

        // Reuse connected github.com token when available to avoid anonymous rate limits.
        if let Ok(list) = self.accounts.list_accounts() {
            if let Some(acc) = list.into_iter().find(|a| a.host == "github.com") {
                if let Ok((_, token)) = self.accounts.get_token(&acc.id) {
                    headers.push(("Authorization".to_string(), format!("Bearer {token}")));
                }
            }
        }

        let req = HttpRequest {
            method: HttpMethod::Get,
            url,
            headers,
            json_body: None,
        };

        let resp = send_with_rate_limit_retry(&self.transport, req).await?;
        let checked_at = Utc::now().to_rfc3339();

        if resp.status == 404 {
            return Ok(UpdateCheckResult {
                status: UpdateStatus::NoReleaseYet,
                current_version: current_version.clone(),
                latest_version: None,
                release_name: None,
                release_notes: None,
                release_url: Some(format!("https://github.com/{owner}/{repo}/releases")),
                published_at: None,
                matched_asset: None,
                checked_at,
                message: format!("当前已是最新版本 v{current_version}（仓库尚未发布正式 Release）"),
            });
        }

        if !resp.is_success() {
            return Err(resp.parse_api_error());
        }

        let rel: GitHubReleaseResponse = resp.json()?;
        let latest_clean = rel.tag_name.trim().trim_start_matches(['v', 'V']).to_string();
        let assets: Vec<UpdateAssetInfo> = rel
            .assets
            .into_iter()
            .map(|a| UpdateAssetInfo {
                name: a.name,
                download_url: a.browser_download_url,
                size_bytes: a.size,
            })
            .collect();
        let matched_asset =
            pick_platform_asset(&assets, std::env::consts::OS, std::env::consts::ARCH);

        if is_newer_version(&current_version, &rel.tag_name) {
            Ok(UpdateCheckResult {
                status: UpdateStatus::UpdateAvailable,
                current_version,
                latest_version: Some(latest_clean.clone()),
                release_name: rel.name,
                release_notes: rel.body,
                release_url: rel.html_url,
                published_at: rel.published_at,
                matched_asset,
                checked_at,
                message: format!("发现新版本 v{latest_clean}"),
            })
        } else {
            Ok(UpdateCheckResult {
                status: UpdateStatus::UpToDate,
                current_version: current_version.clone(),
                latest_version: Some(latest_clean),
                release_name: rel.name,
                release_notes: rel.body,
                release_url: rel.html_url,
                published_at: rel.published_at,
                matched_asset,
                checked_at,
                message: format!("当前已是最新版本 v{current_version}"),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use repodock_core::traits::InMemorySecretVault;
    use repodock_github::MockHttpTransport;
    use serde_json::json;

    #[test]
    fn compares_semver_and_prereleases_accurately() {
        assert!(is_newer_version("0.1.0", "v0.2.0"));
        assert!(is_newer_version("0.2.0", "0.10.0"));
        assert!(is_newer_version("1.0.0-beta.1", "1.0.0"));
        assert!(!is_newer_version("0.1.0", "v0.1.0"));
        assert!(!is_newer_version("0.3.0", "v0.2.9"));
        assert!(!is_newer_version("1.0.0", "1.0.0-rc.1"));
        assert!(validate_repo_slug("ding8400/repo-dock").is_some());
        assert!(validate_repo_slug("../evil/repo").is_none());
        assert!(validate_repo_slug("owner/repo/extra").is_none());
    }

    #[test]
    fn picks_best_asset_for_platform_and_arch() {
        let assets = vec![
            UpdateAssetInfo {
                name: "RepoDock_0.2.0_aarch64.dmg".into(),
                download_url: "https://example.com/arm.dmg".into(),
                size_bytes: 100,
            },
            UpdateAssetInfo {
                name: "RepoDock_0.2.0_x64.dmg".into(),
                download_url: "https://example.com/x64.dmg".into(),
                size_bytes: 100,
            },
            UpdateAssetInfo {
                name: "RepoDock_0.2.0_x64_en-US.msi".into(),
                download_url: "https://example.com/win.msi".into(),
                size_bytes: 100,
            },
            UpdateAssetInfo {
                name: "RepoDock_0.2.0_amd64.AppImage".into(),
                download_url: "https://example.com/linux.AppImage".into(),
                size_bytes: 100,
            },
        ];

        assert_eq!(
            pick_platform_asset(&assets, "macos", "aarch64").unwrap().name,
            "RepoDock_0.2.0_aarch64.dmg"
        );
        assert_eq!(
            pick_platform_asset(&assets, "windows", "x86_64").unwrap().name,
            "RepoDock_0.2.0_x64_en-US.msi"
        );
        assert_eq!(
            pick_platform_asset(&assets, "linux", "x86_64").unwrap().name,
            "RepoDock_0.2.0_amd64.AppImage"
        );
    }

    #[tokio::test]
    async fn handles_update_available_up_to_date_and_404_no_release() {
        let db = Database::open_in_memory().unwrap();
        let mock = Arc::new(MockHttpTransport::new());
        let vault = Arc::new(InMemorySecretVault::new());
        let sink = Arc::new(repodock_core::traits::NoopBatchEventSink);
        let accounts = AccountService::new(db.clone(), vault, mock.clone(), sink);
        let svc = UpdateService::new(db, mock.clone(), accounts);

        // 1. Newer release available
        mock.push_json(
            200,
            json!({
                "tag_name": "v9.9.9",
                "name": "RepoDock 9.9.9",
                "body": "Major upgrade",
                "html_url": "https://github.com/ding8400/repo-dock/releases/tag/v9.9.9",
                "published_at": "2027-01-01T00:00:00Z",
                "assets": [
                    {
                        "name": "RepoDock_9.9.9_aarch64.dmg",
                        "browser_download_url": "https://github.com/ding8400/repo-dock/releases/download/v9.9.9/RepoDock.dmg",
                        "size": 123456
                    }
                ]
            }),
        );
        let res = svc.check_for_updates(None).await.unwrap();
        assert_eq!(res.status, UpdateStatus::UpdateAvailable);
        assert_eq!(res.latest_version.as_deref(), Some("9.9.9"));
        assert!(res.matched_asset.is_some());

        // 2. Up to date
        mock.push_json(
            200,
            json!({
                "tag_name": format!("v{}", env!("CARGO_PKG_VERSION")),
                "assets": []
            }),
        );
        let res = svc.check_for_updates(Some("ding8400/repo-dock")).await.unwrap();
        assert_eq!(res.status, UpdateStatus::UpToDate);

        // 3. No release published yet (404)
        mock.push_json(404, json!({ "message": "Not Found" }));
        let res = svc.check_for_updates(None).await.unwrap();
        assert_eq!(res.status, UpdateStatus::NoReleaseYet);

        // 4. Rejects invalid slug
        assert!(svc.check_for_updates(Some("https://evil.example/x")).await.is_err());
    }
}

use serde::{Deserialize, Serialize};

use crate::models::HostingProvider;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NormalizedRemoteUrl {
    pub host: String,
    pub owner: String,
    pub repo: String,
    pub canonical_key: String,
    pub provider_hint: HostingProvider,
}

fn detect_provider(host: &str) -> HostingProvider {
    let h = host.to_ascii_lowercase();
    if h == "github.com" || h.ends_with(".github.com") {
        HostingProvider::GitHub
    } else if h.contains("github") {
        HostingProvider::GitHubEnterprise
    } else if h == "gitlab.com" || h.contains("gitlab") {
        HostingProvider::GitLab
    } else if h == "bitbucket.org" || h.contains("bitbucket") {
        HostingProvider::Bitbucket
    } else if h.contains("gitea") || h.contains("forgejo") {
        HostingProvider::Gitea
    } else {
        HostingProvider::GenericGit
    }
}

/// Normalizes common Git URL shapes (HTTPS, SSH, SCP-like) into a canonical lowercase key:
/// `host/owner/repo` (with trailing `.git` and slashes stripped).
pub fn normalize_git_url(raw: &str) -> Option<NormalizedRemoteUrl> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return None;
    }

    // Handle local filesystem paths or file:// URLs — not hosted remotes
    if trimmed.starts_with('/') || trimmed.starts_with("./") || trimmed.starts_with("file://") {
        return None;
    }

    let (host, path) = if let Some(rest) = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .or_else(|| trimmed.strip_prefix("ssh://"))
        .or_else(|| trimmed.strip_prefix("git://"))
    {
        let (authority, path_part) = rest.split_once('/')?;
        let host_with_port = authority
            .rsplit_once('@')
            .map(|(_, h)| h)
            .unwrap_or(authority);
        let host = host_with_port
            .split_once(':')
            .map(|(h, _)| h)
            .unwrap_or(host_with_port);
        (host, path_part)
    } else if let Some((left, right)) = trimmed.split_once(':') {
        // SCP-like syntax: git@github.com:owner/repo.git
        let host = left.rsplit_once('@').map(|(_, h)| h).unwrap_or(left);
        if host.contains('/') || host.contains('\\') {
            return None;
        }
        (host, right)
    } else {
        return None;
    };

    let host_norm = host.trim().to_ascii_lowercase();
    let clean_path = path
        .trim_start_matches('/')
        .trim_end_matches('/')
        .strip_suffix(".git")
        .unwrap_or(path.trim_start_matches('/').trim_end_matches('/'));

    let (owner, repo) = clean_path.rsplit_once('/')?;
    let owner_norm = owner.trim().to_ascii_lowercase();
    let repo_norm = repo.trim().to_ascii_lowercase();
    if host_norm.is_empty() || owner_norm.is_empty() || repo_norm.is_empty() {
        return None;
    }

    let canonical_key = format!("{host_norm}/{owner_norm}/{repo_norm}");
    let provider_hint = detect_provider(&host_norm);
    Some(NormalizedRemoteUrl {
        host: host_norm,
        owner: owner_norm,
        repo: repo_norm,
        canonical_key,
        provider_hint,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_github_https_and_ssh_equally() {
        let https = normalize_git_url("https://github.com/Acme/Repo-Dock.git").unwrap();
        let ssh = normalize_git_url("git@github.com:acme/repo-dock.git").unwrap();
        let ssh_scheme = normalize_git_url("ssh://git@github.com:22/ACME/REPO-DOCK/").unwrap();
        assert_eq!(https.canonical_key, "github.com/acme/repo-dock");
        assert_eq!(ssh.canonical_key, "github.com/acme/repo-dock");
        assert_eq!(ssh_scheme.canonical_key, "github.com/acme/repo-dock");
        assert_eq!(https.provider_hint, HostingProvider::GitHub);
    }

    #[test]
    fn handles_gitlab_nested_groups_and_non_github() {
        let parsed = normalize_git_url("git@gitlab.internal.org:team/platform/api.git").unwrap();
        assert_eq!(parsed.host, "gitlab.internal.org");
        assert_eq!(parsed.owner, "team/platform");
        assert_eq!(parsed.repo, "api");
        assert_eq!(parsed.canonical_key, "gitlab.internal.org/team/platform/api");
        assert_eq!(parsed.provider_hint, HostingProvider::GitLab);
    }

    #[test]
    fn rejects_local_file_paths() {
        assert!(normalize_git_url("/Users/ding/Code/foo").is_none());
        assert!(normalize_git_url("file:///tmp/bare.git").is_none());
        assert!(normalize_git_url("").is_none());
    }
}

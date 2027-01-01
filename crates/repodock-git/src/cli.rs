use std::path::Path;
use std::process::Stdio;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use repodock_core::error::GitError;
use repodock_core::models::GitAuthContext;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;
use tokio_util::sync::CancellationToken;

/// Encodes HTTPS credentials into host-scoped transient Git config environment variables
/// so tokens never touch `.git/config`, disk files, or argv.
pub fn build_git_auth_env(auth: Option<&GitAuthContext>) -> Vec<(String, String)> {
    let Some(ctx) = auth else {
        return Vec::new();
    };
    let host = ctx.host.trim().to_ascii_lowercase();
    if host.is_empty() || ctx.secret.is_empty() {
        return Vec::new();
    }
    let user = if ctx.username.trim().is_empty() {
        "x-access-token"
    } else {
        ctx.username.trim()
    };
    let encoded = STANDARD.encode(format!("{user}:{}", ctx.secret));
    vec![
        ("GIT_CONFIG_COUNT".into(), "1".into()),
        (
            "GIT_CONFIG_KEY_0".into(),
            format!("http.https://{host}/.extraheader"),
        ),
        (
            "GIT_CONFIG_VALUE_0".into(),
            format!("AUTHORIZATION: basic {encoded}"),
        ),
    ]
}

#[derive(Debug, Clone)]
pub struct CliOutput {
    pub status_code: i32,
    pub stdout: Vec<u8>,
    pub stderr: String,
}

impl CliOutput {
    pub fn stdout_lossy(&self) -> String {
        String::from_utf8_lossy(&self.stdout).to_string()
    }
}

/// Rejects arguments that start with `-` when a branch/remote/ref name is expected,
/// preventing option/flag injection (e.g. `--upload-pack=...`).
pub fn validate_non_flag_arg(value: &str, label: &str) -> Result<(), GitError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(GitError::UnsafeArgument(format!("{label} 不能为空")));
    }
    if trimmed.starts_with('-') {
        return Err(GitError::UnsafeArgument(format!(
            "{label} 不能以 '-' 开头: {trimmed}"
        )));
    }
    if trimmed.contains('\0') {
        return Err(GitError::UnsafeArgument(format!(
            "{label} 包含非法空字节"
        )));
    }
    Ok(())
}

/// Safe wrapper around the system `git` binary.
/// Never invokes a shell; arguments are passed directly via argv array.
#[derive(Clone, Default)]
pub struct GitCliRunner;

impl GitCliRunner {
    pub fn new() -> Self {
        Self
    }

    pub async fn run(
        &self,
        repo_path: Option<&Path>,
        args: &[&str],
        read_only: bool,
        cancel: Option<CancellationToken>,
    ) -> Result<CliOutput, GitError> {
        self.run_with_env(repo_path, args, read_only, &[], cancel)
            .await
    }

    pub async fn run_with_env(
        &self,
        repo_path: Option<&Path>,
        args: &[&str],
        read_only: bool,
        extra_env: &[(String, String)],
        cancel: Option<CancellationToken>,
    ) -> Result<CliOutput, GitError> {
        self.run_with_stdin_and_env(repo_path, args, read_only, None, extra_env, cancel)
            .await
    }

    pub async fn run_with_stdin_and_env(
        &self,
        repo_path: Option<&Path>,
        args: &[&str],
        read_only: bool,
        stdin_data: Option<&[u8]>,
        extra_env: &[(String, String)],
        cancel: Option<CancellationToken>,
    ) -> Result<CliOutput, GitError> {
        let mut cmd = Command::new("git");
        if let Some(dir) = repo_path {
            cmd.current_dir(dir);
        }
        cmd.args(args)
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("LC_ALL", "C")
            .env("LANG", "C")
            .stdin(if stdin_data.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        if read_only {
            cmd.env("GIT_OPTIONAL_LOCKS", "0");
        }
        for (k, v) in extra_env {
            cmd.env(k, v);
        }

        let mut child = cmd
            .spawn()
            .map_err(|e| GitError::CommandFailed(format!("无法启动 git 进程: {e}")))?;

        if let Some(bytes) = stdin_data {
            if let Some(mut stdin) = child.stdin.take() {
                stdin
                    .write_all(bytes)
                    .await
                    .map_err(|e| GitError::Io(format!("写入 git stdin 失败: {e}")))?;
                stdin
                    .shutdown()
                    .await
                    .map_err(|e| GitError::Io(format!("关闭 git stdin 失败: {e}")))?;
            }
        }

        let output = if let Some(token) = cancel {
            tokio::select! {
                _ = token.cancelled() => {
                    return Err(GitError::Cancelled);
                }
                res = child.wait_with_output() => {
                    res.map_err(|e| GitError::CommandFailed(format!("git 进程执行失败: {e}")))?
                }
            }
        } else {
            child
                .wait_with_output()
                .await
                .map_err(|e| GitError::CommandFailed(format!("git 进程执行失败: {e}")))?
        };

        let status_code = output.status.code().unwrap_or(-1);
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();

        Ok(CliOutput {
            status_code,
            stdout: output.stdout,
            stderr,
        })
    }

    pub async fn run_checked_with_stdin(
        &self,
        repo_path: Option<&Path>,
        args: &[&str],
        stdin_data: &[u8],
        read_only: bool,
    ) -> Result<CliOutput, GitError> {
        let out = self
            .run_with_stdin_and_env(repo_path, args, read_only, Some(stdin_data), &[], None)
            .await?;
        if out.status_code != 0 {
            return Err(classify_git_error(&out.stderr));
        }
        Ok(out)
    }

    pub async fn run_checked(
        &self,
        repo_path: Option<&Path>,
        args: &[&str],
        read_only: bool,
        cancel: Option<CancellationToken>,
    ) -> Result<CliOutput, GitError> {
        self.run_checked_with_env(repo_path, args, read_only, &[], cancel)
            .await
    }

    pub async fn run_checked_with_env(
        &self,
        repo_path: Option<&Path>,
        args: &[&str],
        read_only: bool,
        extra_env: &[(String, String)],
        cancel: Option<CancellationToken>,
    ) -> Result<CliOutput, GitError> {
        let out = self
            .run_with_env(repo_path, args, read_only, extra_env, cancel)
            .await?;
        if out.status_code != 0 {
            return Err(classify_git_error(&out.stderr));
        }
        Ok(out)
    }
}

pub fn classify_git_error(stderr: &str) -> GitError {
    let lower = stderr.to_ascii_lowercase();
    if lower.contains("not a git repository") {
        GitError::NotAGitRepository(stderr.to_string())
    } else if lower.contains("index.lock") || lower.contains("unable to lock") {
        GitError::LockFileExists(stderr.to_string())
    } else if lower.contains("authentication failed")
        || lower.contains("could not read username")
        || lower.contains("permission denied (publickey)")
        || lower.contains("terminal prompts disabled")
    {
        GitError::AuthRequired(stderr.to_string())
    } else if lower.contains("conflict") {
        GitError::MergeConflict(stderr.to_string())
    } else if lower.contains("non-fast-forward") || lower.contains("fetch first") {
        GitError::NonFastForward(stderr.to_string())
    } else if lower.contains("no such remote") || lower.contains("does not appear to be a git repository") {
        GitError::RemoteNotFound(stderr.to_string())
    } else if lower.contains("remote ") && lower.contains("already exists") {
        GitError::RemoteAlreadyExists(stderr.to_string())
    } else {
        GitError::CommandFailed(if stderr.is_empty() {
            "git 返回非零退出码".to_string()
        } else {
            stderr.to_string()
        })
    }
}

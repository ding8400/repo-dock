use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", content = "message", rename_all = "snake_case")]
pub enum GitError {
    #[error("Not a Git repository: {0}")]
    NotAGitRepository(String),
    #[error("Repository lock file exists (e.g. .git/index.lock): {0}")]
    LockFileExists(String),
    #[error("Authentication required or failed: {0}")]
    AuthRequired(String),
    #[error("Merge conflict detected: {0}")]
    MergeConflict(String),
    #[error("Remote rejected non-fast-forward update: {0}")]
    NonFastForward(String),
    #[error("Remote not found: {0}")]
    RemoteNotFound(String),
    #[error("Remote already exists: {0}")]
    RemoteAlreadyExists(String),
    #[error("Unsafe Git argument rejected: {0}")]
    UnsafeArgument(String),
    #[error("Operation cancelled")]
    Cancelled,
    #[error("Git executable error: {0}")]
    CommandFailed(String),
    #[error("IO error: {0}")]
    Io(String),
    #[error("Internal git library error: {0}")]
    Library(String),
}

#[derive(Debug, Error, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", content = "message", rename_all = "snake_case")]
pub enum AppError {
    #[error("Database error: {0}")]
    Database(String),
    #[error("Git error: {0}")]
    Git(String),
    #[error("Filesystem error: {0}")]
    Filesystem(String),
    #[error("Not found: {0}")]
    NotFound(String),
    #[error("Conflict: {0}")]
    Conflict(String),
    #[error("Validation error: {0}")]
    Validation(String),
    #[error("Permission denied: {0}")]
    PermissionDenied(String),
    #[error("Safety check blocked: {0}")]
    SafetyBlocked(String),
    #[error("Operation cancelled")]
    Cancelled,
}

impl From<GitError> for AppError {
    fn from(value: GitError) -> Self {
        match value {
            GitError::Cancelled => AppError::Cancelled,
            other => AppError::Git(other.to_string()),
        }
    }
}

impl From<std::io::Error> for AppError {
    fn from(value: std::io::Error) -> Self {
        AppError::Filesystem(value.to_string())
    }
}

impl From<std::io::Error> for GitError {
    fn from(value: std::io::Error) -> Self {
        GitError::Io(value.to_string())
    }
}

pub type AppResult<T> = Result<T, AppError>;

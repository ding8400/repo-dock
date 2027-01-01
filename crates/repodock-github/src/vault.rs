use keyring::Entry;
use repodock_core::error::{AppError, AppResult};
use repodock_core::traits::SecretVault;

const SERVICE_NAME: &str = "com.repodock.desktop";

/// Stores GitHub tokens exclusively inside the native OS credential store
/// (macOS Keychain / Windows Credential Manager). Raw tokens never touch SQLite.
#[derive(Clone, Default)]
pub struct OsKeyringVault;

impl OsKeyringVault {
    pub fn new() -> Self {
        Self
    }
}

impl SecretVault for OsKeyringVault {
    fn set_secret(&self, key: &str, secret: &str) -> AppResult<()> {
        let entry = Entry::new(SERVICE_NAME, key)
            .map_err(|e| AppError::PermissionDenied(format!("无法访问系统钥匙串: {e}")))?;
        entry
            .set_password(secret)
            .map_err(|e| AppError::PermissionDenied(format!("保存凭证到系统钥匙串失败: {e}")))
    }

    fn get_secret(&self, key: &str) -> AppResult<Option<String>> {
        let entry = Entry::new(SERVICE_NAME, key)
            .map_err(|e| AppError::PermissionDenied(format!("无法访问系统钥匙串: {e}")))?;
        match entry.get_password() {
            Ok(pw) => Ok(Some(pw)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(AppError::PermissionDenied(format!("读取系统钥匙串凭证失败: {e}"))),
        }
    }

    fn delete_secret(&self, key: &str) -> AppResult<()> {
        let entry = Entry::new(SERVICE_NAME, key)
            .map_err(|e| AppError::PermissionDenied(format!("无法访问系统钥匙串: {e}")))?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(AppError::PermissionDenied(format!("删除系统钥匙串凭证失败: {e}"))),
        }
    }
}

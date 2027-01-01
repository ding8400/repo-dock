use repodock_core::error::{AppError, AppResult};
use repodock_core::models::{AppSettings, GitAuthorProfile, SaveGitAuthorProfileInput};
use rusqlite::{params, OptionalExtension, Row};
use uuid::Uuid;

use crate::{map_sql_err, Database};

const SETTINGS_KEY_CORE: &str = "core";

fn map_profile(row: &Row<'_>) -> rusqlite::Result<GitAuthorProfile> {
    Ok(GitAuthorProfile {
        id: row.get("id")?,
        label: row.get("label")?,
        author_name: row.get("author_name")?,
        author_email: row.get("author_email")?,
        signing_key: row.get("signing_key")?,
        bound_host: row.get("bound_host")?,
        is_default: row.get::<_, i64>("is_default")? != 0,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

impl Database {
    pub fn get_app_settings(&self) -> AppResult<AppSettings> {
        self.with_conn(|conn| {
            let raw: Option<String> = conn
                .query_row(
                    "SELECT value_json FROM app_settings WHERE key = ?1",
                    params![SETTINGS_KEY_CORE],
                    |r| r.get(0),
                )
                .optional()
                .map_err(map_sql_err)?;
            match raw {
                Some(json) => Ok(serde_json::from_str::<AppSettings>(&json).unwrap_or_default()),
                None => Ok(AppSettings::default()),
            }
        })
    }

    pub fn save_app_settings(&self, settings: &AppSettings) -> AppResult<AppSettings> {
        let json = serde_json::to_string(settings)
            .map_err(|e| AppError::Validation(format!("序列化设置失败: {e}")))?;
        let now = chrono::Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO app_settings (key, value_json, updated_at)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(key) DO UPDATE SET
                    value_json = excluded.value_json,
                    updated_at = excluded.updated_at",
                params![SETTINGS_KEY_CORE, json, now],
            )
            .map_err(map_sql_err)?;
            Ok(settings.clone())
        })
    }

    pub fn reset_app_settings(&self) -> AppResult<AppSettings> {
        let defaults = AppSettings::default();
        self.save_app_settings(&defaults)
    }

    pub fn list_git_profiles(&self) -> AppResult<Vec<GitAuthorProfile>> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT * FROM git_author_profiles ORDER BY is_default DESC, label ASC",
                )
                .map_err(map_sql_err)?;
            let rows = stmt
                .query_map([], map_profile)
                .map_err(map_sql_err)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(map_sql_err)?;
            Ok(rows)
        })
    }

    pub fn get_git_profile(&self, id: &str) -> AppResult<Option<GitAuthorProfile>> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT * FROM git_author_profiles WHERE id = ?1",
                params![id],
                map_profile,
            )
            .optional()
            .map_err(map_sql_err)
        })
    }

    pub fn save_git_profile(
        &self,
        input: &SaveGitAuthorProfileInput,
    ) -> AppResult<GitAuthorProfile> {
        let now = chrono::Utc::now().to_rfc3339();
        let id = input
            .id
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(|s| s.to_string())
            .unwrap_or_else(|| Uuid::new_v4().to_string());
        let signing_key = input
            .signing_key
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());
        let bound_host = input
            .bound_host
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_ascii_lowercase());

        self.with_conn(|conn| {
            let tx = conn.unchecked_transaction().map_err(map_sql_err)?;
            if input.is_default {
                tx.execute("UPDATE git_author_profiles SET is_default = 0", [])
                    .map_err(map_sql_err)?;
            }
            tx.execute(
                "INSERT INTO git_author_profiles (
                    id, label, author_name, author_email, signing_key,
                    bound_host, is_default, created_at, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                ON CONFLICT(id) DO UPDATE SET
                    label = excluded.label,
                    author_name = excluded.author_name,
                    author_email = excluded.author_email,
                    signing_key = excluded.signing_key,
                    bound_host = excluded.bound_host,
                    is_default = excluded.is_default,
                    updated_at = excluded.updated_at",
                params![
                    id,
                    input.label.trim(),
                    input.author_name.trim(),
                    input.author_email.trim(),
                    signing_key,
                    bound_host,
                    if input.is_default { 1 } else { 0 },
                    now,
                    now,
                ],
            )
            .map_err(map_sql_err)?;
            let saved = tx
                .query_row(
                    "SELECT * FROM git_author_profiles WHERE id = ?1",
                    params![id],
                    map_profile,
                )
                .map_err(map_sql_err)?;
            tx.commit().map_err(map_sql_err)?;
            Ok(saved)
        })
    }

    pub fn delete_git_profile(&self, id: &str) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute("DELETE FROM git_author_profiles WHERE id = ?1", params![id])
                .map_err(map_sql_err)?;
            Ok(())
        })
    }

    pub fn get_storage_counts(&self) -> AppResult<(i64, i64, i64, i64, i64)> {
        self.with_conn(|conn| {
            let local_cnt: i64 = conn
                .query_row("SELECT COUNT(*) FROM local_repositories", [], |r| r.get(0))
                .map_err(map_sql_err)?;
            let remote_cnt: i64 = conn
                .query_row("SELECT COUNT(*) FROM remote_repositories", [], |r| r.get(0))
                .map_err(map_sql_err)?;
            let acc_cnt: i64 = conn
                .query_row("SELECT COUNT(*) FROM accounts", [], |r| r.get(0))
                .map_err(map_sql_err)?;
            let col_cnt: i64 = conn
                .query_row("SELECT COUNT(*) FROM collections", [], |r| r.get(0))
                .map_err(map_sql_err)?;
            let job_cnt: i64 = conn
                .query_row("SELECT COUNT(*) FROM batch_jobs", [], |r| r.get(0))
                .map_err(map_sql_err)?;
            Ok((local_cnt, remote_cnt, acc_cnt, col_cnt, job_cnt))
        })
    }

    pub fn clear_finished_batch_jobs(&self) -> AppResult<usize> {
        self.with_conn(|conn| {
            let deleted = conn
                .execute(
                    "DELETE FROM batch_jobs WHERE status IN ('completed', 'cancelled')",
                    [],
                )
                .map_err(map_sql_err)?;
            Ok(deleted)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use repodock_core::batch::{BatchJob, BatchJobStatus};
    use repodock_core::models::{ThemeMode, UiDensity};

    #[test]
    fn persists_settings_git_profiles_and_clears_finished_jobs() {
        let db = Database::open_in_memory().unwrap();
        let mut settings = db.get_app_settings().unwrap();
        assert_eq!(settings.theme_mode, ThemeMode::Light);
        settings.theme_mode = ThemeMode::Dark;
        settings.ui_density = UiDensity::Compact;
        settings.batch_max_concurrency = 10;
        db.save_app_settings(&settings).unwrap();

        let reloaded = db.get_app_settings().unwrap();
        assert_eq!(reloaded.theme_mode, ThemeMode::Dark);
        assert_eq!(reloaded.ui_density, UiDensity::Compact);
        assert_eq!(reloaded.batch_max_concurrency, 10);

        let p1 = db
            .save_git_profile(&SaveGitAuthorProfileInput {
                id: None,
                label: "Personal".into(),
                author_name: "Alice".into(),
                author_email: "alice@example.com".into(),
                signing_key: None,
                bound_host: Some("github.com".into()),
                is_default: true,
            })
            .unwrap();
        let p2 = db
            .save_git_profile(&SaveGitAuthorProfileInput {
                id: None,
                label: "Work".into(),
                author_name: "Alice Corp".into(),
                author_email: "alice@corp.io".into(),
                signing_key: Some("KEY123".into()),
                bound_host: Some("ghe.corp.io".into()),
                is_default: true,
            })
            .unwrap();

        let profiles = db.list_git_profiles().unwrap();
        assert_eq!(profiles.len(), 2);
        assert!(profiles.iter().find(|p| p.id == p2.id).unwrap().is_default);
        assert!(!profiles.iter().find(|p| p.id == p1.id).unwrap().is_default);

        // Seed 2 batch jobs: 1 completed (should be cleared), 1 failed (kept)
        let now = chrono::Utc::now().to_rfc3339();
        db.create_batch_job(
            &BatchJob {
                id: "j-done".into(),
                label: "Done".into(),
                operation_json: "{}".into(),
                status: BatchJobStatus::Completed,
                total_items: 1,
                succeeded_items: 1,
                failed_items: 0,
                skipped_items: 0,
                cancelled_items: 0,
                created_at: now.clone(),
                finished_at: Some(now.clone()),
            },
            &[],
        )
        .unwrap();
        db.create_batch_job(
            &BatchJob {
                id: "j-fail".into(),
                label: "Fail".into(),
                operation_json: "{}".into(),
                status: BatchJobStatus::Failed,
                total_items: 1,
                succeeded_items: 0,
                failed_items: 1,
                skipped_items: 0,
                cancelled_items: 0,
                created_at: now.clone(),
                finished_at: Some(now),
            },
            &[],
        )
        .unwrap();

        let cleared = db.clear_finished_batch_jobs().unwrap();
        assert_eq!(cleared, 1);
        let counts = db.get_storage_counts().unwrap();
        assert_eq!(counts.4, 1);

        let reset = db.reset_app_settings().unwrap();
        assert_eq!(reset.theme_mode, ThemeMode::Light);
    }
}

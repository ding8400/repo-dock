use repodock_core::error::AppResult;
use repodock_core::models::{Account, HostingProvider};
use rusqlite::{params, OptionalExtension, Row};

use crate::{map_sql_err, Database};

fn map_account(row: &Row<'_>) -> rusqlite::Result<Account> {
    let scopes_raw: String = row.get("scopes_json")?;
    let scopes: Vec<String> = serde_json::from_str(&scopes_raw).unwrap_or_default();
    Ok(Account {
        id: row.get("id")?,
        provider: HostingProvider::from_str_lossy(&row.get::<_, String>("provider")?),
        host: row.get("host")?,
        user_id: row.get("user_id")?,
        login: row.get("login")?,
        display_name: row.get("display_name")?,
        avatar_url: row.get("avatar_url")?,
        keyring_ref: row.get("keyring_ref")?,
        scopes,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

impl Database {
    pub fn upsert_account(&self, account: &Account) -> AppResult<Account> {
        let scopes_json = serde_json::to_string(&account.scopes).unwrap_or_else(|_| "[]".into());
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO accounts (
                    id, provider, host, user_id, login, display_name,
                    avatar_url, keyring_ref, scopes_json, created_at, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                ON CONFLICT(host, user_id) DO UPDATE SET
                    provider = excluded.provider,
                    login = excluded.login,
                    display_name = excluded.display_name,
                    avatar_url = excluded.avatar_url,
                    keyring_ref = excluded.keyring_ref,
                    scopes_json = excluded.scopes_json,
                    updated_at = excluded.updated_at",
                params![
                    account.id,
                    account.provider.as_str(),
                    account.host.to_ascii_lowercase(),
                    account.user_id,
                    account.login,
                    account.display_name,
                    account.avatar_url,
                    account.keyring_ref,
                    scopes_json,
                    account.created_at,
                    account.updated_at,
                ],
            )
            .map_err(map_sql_err)?;

            conn.query_row(
                "SELECT * FROM accounts WHERE host = ?1 AND user_id = ?2",
                params![account.host.to_ascii_lowercase(), account.user_id],
                map_account,
            )
            .map_err(map_sql_err)
        })
    }

    pub fn list_accounts(&self) -> AppResult<Vec<Account>> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare("SELECT * FROM accounts ORDER BY host ASC, login ASC")
                .map_err(map_sql_err)?;
            let rows = stmt
                .query_map([], map_account)
                .map_err(map_sql_err)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(map_sql_err)?;
            Ok(rows)
        })
    }

    pub fn get_account(&self, id: &str) -> AppResult<Option<Account>> {
        self.with_conn(|conn| {
            conn.query_row("SELECT * FROM accounts WHERE id = ?1", params![id], map_account)
                .optional()
                .map_err(map_sql_err)
        })
    }

    pub fn find_account_for_host_and_owner(
        &self,
        host: &str,
        owner: Option<&str>,
    ) -> AppResult<Option<Account>> {
        let host_norm = host.to_ascii_lowercase();
        let all = self.list_accounts()?;
        let matching_host: Vec<_> = all
            .into_iter()
            .filter(|a| a.host.eq_ignore_ascii_case(&host_norm))
            .collect();
        if matching_host.is_empty() {
            return Ok(None);
        }
        if let Some(o) = owner {
            if let Some(exact) = matching_host
                .iter()
                .find(|a| a.login.eq_ignore_ascii_case(o))
            {
                return Ok(Some(exact.clone()));
            }
        }
        Ok(matching_host.into_iter().next())
    }

    pub fn delete_account(&self, id: &str) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute("DELETE FROM accounts WHERE id = ?1", params![id])
                .map_err(map_sql_err)?;
            Ok(())
        })
    }
}

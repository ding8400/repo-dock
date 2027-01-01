pub mod account_store;
pub mod batch_store;
pub mod collection_store;
pub mod query_compiler;
pub mod repo_store;
pub mod schema;
pub mod settings_store;

use std::path::Path;
use std::sync::{Arc, Mutex};

use repodock_core::error::{AppError, AppResult};
use rusqlite::Connection;

#[derive(Clone)]
pub struct Database {
    conn: Arc<Mutex<Connection>>,
}

impl Database {
    pub fn open_file(path: &Path) -> AppResult<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| AppError::Database(format!("Failed to create DB dir: {e}")))?;
        }
        let conn = Connection::open(path)
            .map_err(|e| AppError::Database(format!("Failed to open SQLite DB: {e}")))?;
        Self::init(conn)
    }

    pub fn open_in_memory() -> AppResult<Self> {
        let conn = Connection::open_in_memory()
            .map_err(|e| AppError::Database(format!("Failed to open in-memory DB: {e}")))?;
        Self::init(conn)
    }

    fn init(conn: Connection) -> AppResult<Self> {
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;
             PRAGMA synchronous = NORMAL;
             PRAGMA busy_timeout = 5000;",
        )
        .map_err(|e| AppError::Database(format!("Failed to configure pragmas: {e}")))?;

        schema::run_migrations(&conn)?;
        schema::recover_interrupted_jobs(&conn)?;

        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    pub fn with_conn<F, T>(&self, f: F) -> AppResult<T>
    where
        F: FnOnce(&Connection) -> AppResult<T>,
    {
        let guard = self
            .conn
            .lock()
            .map_err(|_| AppError::Database("Database mutex poisoned".into()))?;
        f(&guard)
    }

    pub fn with_conn_mut<F, T>(&self, f: F) -> AppResult<T>
    where
        F: FnOnce(&mut Connection) -> AppResult<T>,
    {
        let mut guard = self
            .conn
            .lock()
            .map_err(|_| AppError::Database("Database mutex poisoned".into()))?;
        f(&mut guard)
    }
}

pub(crate) fn map_sql_err(err: rusqlite::Error) -> AppError {
    AppError::Database(err.to_string())
}

use repodock_core::batch::{BatchItemStatus, BatchJob, BatchJobDetail, BatchJobItem, BatchJobStatus};
use repodock_core::error::AppResult;
use rusqlite::{params, OptionalExtension, Row};

use crate::{map_sql_err, Database};

fn map_job(row: &Row<'_>) -> rusqlite::Result<BatchJob> {
    Ok(BatchJob {
        id: row.get("id")?,
        label: row.get("label")?,
        operation_json: row.get("operation_json")?,
        status: BatchJobStatus::from_str_lossy(&row.get::<_, String>("status")?),
        total_items: row.get("total_items")?,
        succeeded_items: row.get("succeeded_items")?,
        failed_items: row.get("failed_items")?,
        skipped_items: row.get("skipped_items")?,
        cancelled_items: row.get("cancelled_items")?,
        created_at: row.get("created_at")?,
        finished_at: row.get("finished_at")?,
    })
}

fn map_item(row: &Row<'_>) -> rusqlite::Result<BatchJobItem> {
    Ok(BatchJobItem {
        id: row.get("id")?,
        job_id: row.get("job_id")?,
        target_id: row.get("target_id")?,
        target_label: row.get("target_label")?,
        status: BatchItemStatus::from_str_lossy(&row.get::<_, String>("status")?),
        error_message: row.get("error_message")?,
        detail: row.get("detail")?,
        started_at: row.get("started_at")?,
        finished_at: row.get("finished_at")?,
    })
}

impl Database {
    pub fn create_batch_job(&self, job: &BatchJob, items: &[BatchJobItem]) -> AppResult<()> {
        self.with_conn_mut(|conn| {
            let tx = conn.transaction().map_err(map_sql_err)?;
            tx.execute(
                "INSERT INTO batch_jobs (
                    id, label, operation_json, status, total_items,
                    succeeded_items, failed_items, skipped_items, cancelled_items,
                    created_at, finished_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    job.id,
                    job.label,
                    job.operation_json,
                    job.status.as_str(),
                    job.total_items,
                    job.succeeded_items,
                    job.failed_items,
                    job.skipped_items,
                    job.cancelled_items,
                    job.created_at,
                    job.finished_at,
                ],
            )
            .map_err(map_sql_err)?;

            for item in items {
                tx.execute(
                    "INSERT INTO batch_job_items (
                        id, job_id, target_id, target_label, status,
                        error_message, detail, started_at, finished_at
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                    params![
                        item.id,
                        item.job_id,
                        item.target_id,
                        item.target_label,
                        item.status.as_str(),
                        item.error_message,
                        item.detail,
                        item.started_at,
                        item.finished_at,
                    ],
                )
                .map_err(map_sql_err)?;
            }
            tx.commit().map_err(map_sql_err)?;
            Ok(())
        })
    }

    pub fn update_batch_job_item(
        &self,
        item_id: &str,
        status: BatchItemStatus,
        error_message: Option<&str>,
        detail: Option<&str>,
        started_at: Option<&str>,
        finished_at: Option<&str>,
    ) -> AppResult<BatchJobItem> {
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE batch_job_items SET
                    status = ?2,
                    error_message = ?3,
                    detail = ?4,
                    started_at = COALESCE(?5, started_at),
                    finished_at = COALESCE(?6, finished_at)
                 WHERE id = ?1",
                params![item_id, status.as_str(), error_message, detail, started_at, finished_at],
            )
            .map_err(map_sql_err)?;

            conn.query_row(
                "SELECT * FROM batch_job_items WHERE id = ?1",
                params![item_id],
                map_item,
            )
            .map_err(map_sql_err)
        })
    }

    pub fn recompute_batch_job_counters(
        &self,
        job_id: &str,
        status_override: Option<BatchJobStatus>,
        finished_at: Option<&str>,
    ) -> AppResult<BatchJob> {
        self.with_conn(|conn| {
            let (total, succeeded, failed, skipped, cancelled): (i64, i64, i64, i64, i64) = conn
                .query_row(
                    "SELECT
                        COUNT(*),
                        SUM(CASE WHEN status = 'succeeded' THEN 1 ELSE 0 END),
                        SUM(CASE WHEN status = 'failed' THEN 1 ELSE 0 END),
                        SUM(CASE WHEN status = 'skipped' THEN 1 ELSE 0 END),
                        SUM(CASE WHEN status = 'cancelled' THEN 1 ELSE 0 END)
                     FROM batch_job_items WHERE job_id = ?1",
                    params![job_id],
                    |r| {
                        Ok((
                            r.get::<_, i64>(0)?,
                            r.get::<_, Option<i64>>(1)?.unwrap_or(0),
                            r.get::<_, Option<i64>>(2)?.unwrap_or(0),
                            r.get::<_, Option<i64>>(3)?.unwrap_or(0),
                            r.get::<_, Option<i64>>(4)?.unwrap_or(0),
                        ))
                    },
                )
                .map_err(map_sql_err)?;

            let status = status_override.unwrap_or_else(|| {
                if succeeded + failed + skipped + cancelled < total {
                    BatchJobStatus::Running
                } else if cancelled > 0 && succeeded == 0 && failed == 0 {
                    BatchJobStatus::Cancelled
                } else if failed == 0 && cancelled == 0 {
                    BatchJobStatus::Completed
                } else if succeeded > 0 || skipped > 0 {
                    BatchJobStatus::PartialSuccess
                } else {
                    BatchJobStatus::Failed
                }
            });

            conn.execute(
                "UPDATE batch_jobs SET
                    status = ?2,
                    total_items = ?3,
                    succeeded_items = ?4,
                    failed_items = ?5,
                    skipped_items = ?6,
                    cancelled_items = ?7,
                    finished_at = COALESCE(?8, finished_at)
                 WHERE id = ?1",
                params![
                    job_id,
                    status.as_str(),
                    total,
                    succeeded,
                    failed,
                    skipped,
                    cancelled,
                    finished_at,
                ],
            )
            .map_err(map_sql_err)?;

            conn.query_row("SELECT * FROM batch_jobs WHERE id = ?1", params![job_id], map_job)
                .map_err(map_sql_err)
        })
    }

    pub fn list_batch_jobs(&self, limit: i64) -> AppResult<Vec<BatchJob>> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare("SELECT * FROM batch_jobs ORDER BY created_at DESC LIMIT ?1")
                .map_err(map_sql_err)?;
            let rows = stmt
                .query_map(params![limit], map_job)
                .map_err(map_sql_err)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(map_sql_err)?;
            Ok(rows)
        })
    }

    pub fn get_batch_job_detail(&self, job_id: &str) -> AppResult<Option<BatchJobDetail>> {
        self.with_conn(|conn| {
            let Some(job) = conn
                .query_row("SELECT * FROM batch_jobs WHERE id = ?1", params![job_id], map_job)
                .optional()
                .map_err(map_sql_err)?
            else {
                return Ok(None);
            };
            let mut stmt = conn
                .prepare("SELECT * FROM batch_job_items WHERE job_id = ?1 ORDER BY rowid ASC")
                .map_err(map_sql_err)?;
            let items = stmt
                .query_map(params![job_id], map_item)
                .map_err(map_sql_err)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(map_sql_err)?;
            Ok(Some(BatchJobDetail { job, items }))
        })
    }
}

//! The journal of Claude Code's changes (`mcp_batches`, `mcp_actions`):
//! written in the batch's transaction, read and marked by `undo_action`.
//! The flags' writes (`mcp::flags`) are journalled here too, one change
//! per batch.

use serde_json::Value;
use sqlx::PgConnection;

use super::outcome::Outcome;

/// A change as the journal keeps it.
#[derive(Debug)]
pub struct Action {
    /// The change's id.
    pub id: i64,
    /// The change's kind.
    pub kind: String,
    /// The change as given.
    pub input: Value,
    /// The values before it.
    pub before: Value,
    /// The values after it.
    pub after: Value,
    /// It was undone already.
    pub undone: bool,
}

/// A new batch of `model_id`; its id.
///
/// # Errors
///
/// Fails when the database fails.
pub async fn new_batch(connection: &mut PgConnection, model_id: &str) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar!(
        "INSERT INTO mcp_batches (model_id) VALUES ($1) RETURNING id",
        model_id
    )
    .fetch_one(connection)
    .await
}

/// One change of a batch, made as `outcome` says.
#[derive(Debug, Clone, Copy)]
pub struct Entry<'a> {
    /// The batch.
    pub batch: i64,
    /// Its place in the batch, from 0.
    pub position: usize,
    /// The change's kind, such as `set_mark` or `flag_student`.
    pub kind: &'a str,
    /// The change as given.
    pub input: &'a Value,
    /// Why.
    pub reason: &'a str,
    /// What it did.
    pub outcome: &'a Outcome,
}

/// Journals `entry`; the change's id.
///
/// # Errors
///
/// Fails when the database fails or the position does not fit.
pub async fn record(
    connection: &mut PgConnection,
    entry: Entry<'_>,
) -> Result<i64, crate::db::Error> {
    let id = sqlx::query_scalar!(
        "INSERT INTO mcp_actions (batch_id, position, kind, input, reason, before, after)
         VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING id",
        entry.batch,
        i16::try_from(entry.position)?,
        entry.kind,
        entry.input,
        entry.reason.trim(),
        entry.outcome.before,
        entry.outcome.after
    )
    .fetch_one(connection)
    .await?;
    Ok(id)
}

/// The change `change` or every change of batch `batch`, the last first
/// (the order an undo goes in), with their rows held.
///
/// # Errors
///
/// Fails when the database fails.
pub async fn actions(
    connection: &mut PgConnection,
    change: Option<i64>,
    batch: Option<i64>,
) -> Result<Vec<Action>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT id, kind, input, before, after, undone_at IS NOT NULL AS "undone!"
           FROM mcp_actions
           WHERE ($1::bigint IS NULL OR id = $1) AND ($2::bigint IS NULL OR batch_id = $2)
           ORDER BY batch_id DESC, position DESC
           FOR UPDATE"#,
        change,
        batch
    )
    .fetch_all(connection)
    .await?;
    Ok((rows.into_iter())
        .map(|row| Action {
            id: row.id,
            kind: row.kind,
            input: row.input,
            before: row.before,
            after: row.after,
            undone: row.undone,
        })
        .collect())
}

/// Marks change `id` undone, by `model_id` for `reason`.
///
/// # Errors
///
/// Fails when the database fails.
pub async fn mark_undone(
    connection: &mut PgConnection,
    id: i64,
    reason: &str,
    model_id: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE mcp_actions SET undone_at = now(), undo_reason = $2, undo_model_id = $3
         WHERE id = $1",
        id,
        reason.trim(),
        model_id
    )
    .execute(connection)
    .await?;
    Ok(())
}

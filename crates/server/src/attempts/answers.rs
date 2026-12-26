//! Storing a student's answer with its revision log (step 3.5a): the
//! current answer in `attempt_answers`, and the change from the answer
//! before it as one splice in `answer_revisions`, in the same transaction.
//! A late save with a lower revision changes nothing and adds no row.

use sqlx::PgConnection;

use super::splice::{Splice, diff};
use crate::db;

/// Most revision rows of one attempt; past it answers still save, unlogged.
const MAX_ROWS: i64 = 20_000;

/// Most bytes of inserted text in the revisions of one attempt.
const MAX_BYTES: i64 = 4 * 1024 * 1024;

/// An answer as stored, locked for this transaction.
struct Stored {
    /// Its text.
    answer: String,
    /// The client's counter it was saved with.
    revision: i32,
}

/// Stores `answer` with its revision unless a newer one is stored, and
/// logs the change from the answer before it.
pub(super) async fn store_answer(
    connection: &mut PgConnection,
    attempt: i64,
    item: i64,
    answer: &str,
    revision: i32,
) -> Result<(), db::Error> {
    let Some(stored) = lock_or_insert(connection, attempt, item, answer, revision).await? else {
        return log_change(connection, attempt, item, revision, "", answer).await;
    };
    if stored.revision >= revision {
        return Ok(());
    }
    replace(connection, attempt, item, answer, revision).await?;
    log_change(connection, attempt, item, revision, &stored.answer, answer).await
}

/// The stored answer of `item`, locked until the transaction ends;
/// `None` when there was none and `answer` is now stored as the first.
async fn lock_or_insert(
    connection: &mut PgConnection,
    attempt: i64,
    item: i64,
    answer: &str,
    revision: i32,
) -> Result<Option<Stored>, db::Error> {
    if let Some(stored) = locked(connection, attempt, item).await? {
        return Ok(Some(stored));
    }
    if insert_first(connection, attempt, item, answer, revision).await? {
        return Ok(None);
    }
    // Another save of the item inserted it first: it is committed now.
    let stored = locked(connection, attempt, item).await?;
    Ok(Some(stored.ok_or("the answer row vanished")?))
}

/// Logs the change from `before` to `answer` as the item's revision; an
/// unchanged text adds no row.
async fn log_change(
    connection: &mut PgConnection,
    attempt: i64,
    item: i64,
    revision: i32,
    before: &str,
    answer: &str,
) -> Result<(), db::Error> {
    match diff(before, answer) {
        Some(splice) => log_revision(connection, attempt, item, revision, &splice).await,
        None => Ok(()),
    }
}

/// The stored answer of `item`, locked until the transaction ends.
async fn locked(
    connection: &mut PgConnection,
    attempt: i64,
    item: i64,
) -> Result<Option<Stored>, sqlx::Error> {
    sqlx::query_as!(
        Stored,
        "SELECT answer, revision FROM attempt_answers
         WHERE attempt_id = $1 AND item_id = $2 FOR UPDATE",
        attempt,
        item
    )
    .fetch_optional(connection)
    .await
}

/// Inserts the item's first answer; `false` when another save did first.
async fn insert_first(
    connection: &mut PgConnection,
    attempt: i64,
    item: i64,
    answer: &str,
    revision: i32,
) -> Result<bool, sqlx::Error> {
    let done = sqlx::query!(
        "INSERT INTO attempt_answers
             (attempt_id, item_id, answer, revision, first_answered_at, answered_at)
         VALUES ($1, $2, $3, $4, clock_timestamp(), clock_timestamp())
         ON CONFLICT (attempt_id, item_id) DO NOTHING",
        attempt,
        item,
        answer,
        revision
    )
    .execute(connection)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Replaces the locked answer of `item` with a newer revision.
async fn replace(
    connection: &mut PgConnection,
    attempt: i64,
    item: i64,
    answer: &str,
    revision: i32,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE attempt_answers SET answer = $3, revision = $4, answered_at = clock_timestamp()
         WHERE attempt_id = $1 AND item_id = $2",
        attempt,
        item,
        answer,
        revision
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// Adds `splice` as the item's revision, at the answer's save time,
/// unless the attempt's log is full: then a warning, and the answer stays
/// saved. Saves of other items run at the same time, so the caps hold
/// within one answer. Once full, a log stays full, so what it holds still
/// replays.
async fn log_revision(
    connection: &mut PgConnection,
    attempt: i64,
    item: i64,
    revision: i32,
    splice: &Splice,
) -> Result<(), db::Error> {
    let used = sqlx::query!(
        r#"SELECT count(*) AS "rows!", coalesce(sum(octet_length(ins)), 0)::bigint AS "bytes!"
         FROM answer_revisions WHERE attempt_id = $1"#,
        attempt
    )
    .fetch_one(&mut *connection)
    .await?;
    if used.rows >= MAX_ROWS || used.bytes >= MAX_BYTES {
        tracing::warn!(
            attempt,
            item,
            revision,
            rows = used.rows,
            bytes = used.bytes,
            "answer revision log full: the answer is saved, its change is not logged"
        );
        return Ok(());
    }
    sqlx::query!(
        "INSERT INTO answer_revisions (attempt_id, item_id, revision, at, pos, del, ins)
         SELECT $1, $2, $3, answered_at, $4, $5, $6 FROM attempt_answers
         WHERE attempt_id = $1 AND item_id = $2",
        attempt,
        item,
        revision,
        i32::try_from(splice.pos)?,
        i32::try_from(splice.del)?,
        splice.ins
    )
    .execute(connection)
    .await?;
    Ok(())
}

//! The teacher's changes to a marked work: a mark set by hand, the key's
//! mark back, the task of a "choose one" group that counts, and for
//! writing marked by subscales a subscale's mark, the AI's back, and the
//! AI asked again once every provider failed. Each holds
//! the attempt's row, so it waits for a grading and a grant, and is
//! refused while the student answers again. The attempt is marked again at
//! once: the totals, the roles and the answer events follow.

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::Deserialize;
use sqlx::PgConnection;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{
    TAG, internal_error, job,
    work::{Work, attempt_of, marked_stop, read_work},
    writing::{self, SubscaleMark},
};
use crate::{
    AppState,
    attempts::ledger::locked_time,
    auth::{AuthSession, Role},
    db, login,
};

/// The teacher's changes with their OpenAPI operations.
pub(super) fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(set_mark, clear_mark))
        .routes(routes!(pick_task))
        .routes(routes!(set_subscale, clear_subscale))
        .routes(routes!(ask_ai))
}

/// A subscale's mark the teacher gives.
#[derive(Deserialize, ToSchema)]
struct SubscaleInput {
    /// From 0 to the subscale's top mark.
    mark: u8,
}

/// Marks the teacher gives.
#[derive(Deserialize, ToSchema)]
struct MarkInput {
    /// From 0 to the item's maximum.
    awarded: f64,
}

/// What a change found wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// No such started student or item of the papers sat.
    NotFound,
    /// The student answers again, or the marks are coming.
    NotMarked,
    /// Marks out of range, or a change that does not apply to the item.
    Invalid,
}

impl From<Refusal> for StatusCode {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::NotFound => Self::NOT_FOUND,
            Refusal::NotMarked => Self::CONFLICT,
            Refusal::Invalid => Self::UNPROCESSABLE_ENTITY,
        }
    }
}

/// A change to item `item` of a locked, marked attempt.
#[derive(Debug, Clone)]
pub enum Change {
    /// The teacher's marks.
    Set(f64),
    /// The key's marks again.
    Clear,
    /// This task of its "choose one" group counts.
    Pick,
    /// The teacher's mark of a subscale of writing, or the AI's again.
    Subscale {
        /// The subscale's name.
        criterion: String,
        /// The mark; `None` for the AI's.
        mark: Option<u8>,
    },
    /// The AI marks the text again after every provider failed.
    AskAi,
    /// No hand mark, whatever marks the item: undoes the first hand mark
    /// of an item the key does not mark (`undo_action` of the MCP server).
    Unset,
}

/// Sets the marks of an item of a student's work, over the key's.
#[utoipa::path(
    put,
    path = "/api/assignments/{id}/students/{student_id}/marks/{item_id}",
    tag = TAG,
    params(
        ("id" = i64, Path, description = "Test id"),
        ("student_id" = i64, Path, description = "The student's id"),
        ("item_id" = i64, Path, description = "Item id"),
    ),
    request_body = MarkInput,
    responses(
        (status = OK, description = "Set: the work marked again", body = Work),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "Not started, or not an item of the papers sat"),
        (status = CONFLICT, description = "Not marked: the student answers"),
        (status = UNPROCESSABLE_ENTITY, description = "Marks out of 0 to the item's maximum, or a writing task marked by subscales"),
    ),
)]
async fn set_mark(
    auth: AuthSession,
    State(state): State<AppState>,
    Path((id, student_id, item_id)): Path<(i64, i64, i64)>,
    Json(input): Json<MarkInput>,
) -> Result<Json<Work>, StatusCode> {
    let teacher = login::require(&auth, Role::Teacher).await?;
    let target = Target {
        id,
        student_id,
        item_id,
        teacher: teacher.id,
    };
    apply(&state, target, Change::Set(input.awarded)).await
}

/// Gives an item of a student's work the key's marks again.
#[utoipa::path(
    delete,
    path = "/api/assignments/{id}/students/{student_id}/marks/{item_id}",
    tag = TAG,
    params(
        ("id" = i64, Path, description = "Test id"),
        ("student_id" = i64, Path, description = "The student's id"),
        ("item_id" = i64, Path, description = "Item id"),
    ),
    responses(
        (status = OK, description = "The key's marks: the work marked again", body = Work),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "Not started, or not an item of the papers sat"),
        (status = CONFLICT, description = "Not marked: the student answers"),
        (status = UNPROCESSABLE_ENTITY, description = "The key does not mark this item"),
    ),
)]
async fn clear_mark(
    auth: AuthSession,
    State(state): State<AppState>,
    Path((id, student_id, item_id)): Path<(i64, i64, i64)>,
) -> Result<Json<Work>, StatusCode> {
    let teacher = login::require(&auth, Role::Teacher).await?;
    let target = Target {
        id,
        student_id,
        item_id,
        teacher: teacher.id,
    };
    apply(&state, target, Change::Clear).await
}

/// Makes a written task of a "choose one" group the one that counts.
#[utoipa::path(
    put,
    path = "/api/assignments/{id}/students/{student_id}/choices/{item_id}",
    tag = TAG,
    params(
        ("id" = i64, Path, description = "Test id"),
        ("student_id" = i64, Path, description = "The student's id"),
        ("item_id" = i64, Path, description = "The task that counts"),
    ),
    responses(
        (status = OK, description = "Chosen: the work marked again", body = Work),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "Not started, or not an item of the papers sat"),
        (status = CONFLICT, description = "Not marked: the student answers"),
        (status = UNPROCESSABLE_ENTITY, description = "Not a written task of a group"),
    ),
)]
async fn pick_task(
    auth: AuthSession,
    State(state): State<AppState>,
    Path((id, student_id, item_id)): Path<(i64, i64, i64)>,
) -> Result<Json<Work>, StatusCode> {
    let teacher = login::require(&auth, Role::Teacher).await?;
    let target = Target {
        id,
        student_id,
        item_id,
        teacher: teacher.id,
    };
    apply(&state, target, Change::Pick).await
}

/// Sets the teacher's mark of a subscale of a writing task, over the AI's.
#[utoipa::path(
    put,
    path = "/api/assignments/{id}/students/{student_id}/marks/{item_id}/subscales/{name}",
    tag = TAG,
    params(
        ("id" = i64, Path, description = "Test id"),
        ("student_id" = i64, Path, description = "The student's id"),
        ("item_id" = i64, Path, description = "The writing task"),
        ("name" = String, Path, description = "The subscale, such as `content`"),
    ),
    request_body = SubscaleInput,
    responses(
        (status = OK, description = "Set: the work marked again", body = Work),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "Not started, or not an item of the papers sat"),
        (status = CONFLICT, description = "Not marked: the student answers"),
        (status = UNPROCESSABLE_ENTITY, description = "Not a written task marked by subscales, no such subscale, or a mark over its top"),
    ),
)]
async fn set_subscale(
    auth: AuthSession,
    State(state): State<AppState>,
    Path((id, student_id, item_id, name)): Path<(i64, i64, i64, String)>,
    Json(input): Json<SubscaleInput>,
) -> Result<Json<Work>, StatusCode> {
    let teacher = login::require(&auth, Role::Teacher).await?;
    let target = Target {
        id,
        student_id,
        item_id,
        teacher: teacher.id,
    };
    let change = Change::Subscale {
        criterion: name,
        mark: Some(input.mark),
    };
    apply(&state, target, change).await
}

/// Gives a subscale of a writing task the AI's mark again.
#[utoipa::path(
    delete,
    path = "/api/assignments/{id}/students/{student_id}/marks/{item_id}/subscales/{name}",
    tag = TAG,
    params(
        ("id" = i64, Path, description = "Test id"),
        ("student_id" = i64, Path, description = "The student's id"),
        ("item_id" = i64, Path, description = "The writing task"),
        ("name" = String, Path, description = "The subscale, such as `content`"),
    ),
    responses(
        (status = OK, description = "The AI's mark: the work marked again", body = Work),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "Not started, or not an item of the papers sat"),
        (status = CONFLICT, description = "Not marked: the student answers"),
        (status = UNPROCESSABLE_ENTITY, description = "Not a written task marked by subscales, or no such subscale"),
    ),
)]
async fn clear_subscale(
    auth: AuthSession,
    State(state): State<AppState>,
    Path((id, student_id, item_id, name)): Path<(i64, i64, i64, String)>,
) -> Result<Json<Work>, StatusCode> {
    let teacher = login::require(&auth, Role::Teacher).await?;
    let target = Target {
        id,
        student_id,
        item_id,
        teacher: teacher.id,
    };
    let change = Change::Subscale {
        criterion: name,
        mark: None,
    };
    apply(&state, target, change).await
}

/// Asks the AI again to mark a written text whose last job failed on every
/// provider.
#[utoipa::path(
    post,
    path = "/api/assignments/{id}/students/{student_id}/marks/{item_id}/ai",
    tag = TAG,
    params(
        ("id" = i64, Path, description = "Test id"),
        ("student_id" = i64, Path, description = "The student's id"),
        ("item_id" = i64, Path, description = "The writing task"),
    ),
    responses(
        (status = OK, description = "Queued: the work", body = Work),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "Not started, or not an item of the papers sat"),
        (status = CONFLICT, description = "Not marked: the student answers"),
        (status = UNPROCESSABLE_ENTITY, description = "Not a written task the AI marks, or its last job did not fail"),
    ),
)]
async fn ask_ai(
    auth: AuthSession,
    State(state): State<AppState>,
    Path((id, student_id, item_id)): Path<(i64, i64, i64)>,
) -> Result<Json<Work>, StatusCode> {
    let teacher = login::require(&auth, Role::Teacher).await?;
    let target = Target {
        id,
        student_id,
        item_id,
        teacher: teacher.id,
    };
    apply(&state, target, Change::AskAi).await
}

/// The item a change is for, and who makes it.
#[derive(Debug, Clone, Copy)]
pub struct Target {
    /// Test id.
    pub id: i64,
    /// The student.
    pub student_id: i64,
    /// The item.
    pub item_id: i64,
    /// The teacher.
    pub teacher: i64,
}

/// Makes `change` for `target` and answers with the work.
async fn apply(state: &AppState, target: Target, change: Change) -> Result<Json<Work>, StatusCode> {
    let applied = change_work(state, target, &change)
        .await
        .map_err(|error| internal_error("change a mark", &*error))?;
    let attempt = applied.map_err(StatusCode::from)?;
    tracing::info!(
        assignment = target.id,
        student = target.student_id,
        item = target.item_id,
        teacher = target.teacher,
        ?change,
        "work marked by the teacher"
    );
    let mut connection =
        (state.pool.acquire().await).map_err(|error| internal_error("read a work", &error))?;
    read_work(&mut connection, attempt)
        .await
        .map_err(|error| internal_error("read a work", &*error))?
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}

/// Stores `change` in one transaction with the attempt's row held, then
/// marks the attempt again; the attempt, or why it was refused.
async fn change_work(
    state: &AppState,
    target: Target,
    change: &Change,
) -> Result<Result<i64, Refusal>, db::Error> {
    let mut transaction = state.pool.begin().await?;
    let changed = change_in(&mut transaction, target, change).await?;
    if changed.is_ok() {
        transaction.commit().await?;
    }
    Ok(changed)
}

/// Stores `change` in the caller's transaction with the attempt's row held, then
/// marks the attempt again; the attempt, or why it was refused. The caller
/// commits, or rolls back on a refusal: a refused change may have written.
///
/// # Errors
///
/// Fails when the database fails or a stored exam does not read.
pub async fn change_in(
    connection: &mut PgConnection,
    target: Target,
    change: &Change,
) -> Result<Result<i64, Refusal>, db::Error> {
    let Some(attempt) = attempt_of(connection, target.id, target.student_id).await? else {
        return Ok(Err(Refusal::NotFound));
    };
    let Some((time, _)) = locked_time(connection, attempt, true).await? else {
        return Ok(Err(Refusal::NotFound));
    };
    let Some((stopped_ms, graded_ms)) = marked_stop(connection, attempt, time).await? else {
        return Ok(Err(Refusal::NotMarked));
    };
    let stored = store(connection, attempt, target, change).await?;
    if let Err(refusal) = stored {
        return Ok(Err(refusal));
    }
    job::mark(connection, attempt, stopped_ms, Some(graded_ms)).await?;
    Ok(Ok(attempt))
}

/// Stores `change` for `target` on `attempt`, after checking it applies.
async fn store(
    connection: &mut PgConnection,
    attempt: i64,
    target: Target,
    change: &Change,
) -> Result<Result<(), Refusal>, db::Error> {
    let Some(mark) = stored_mark(connection, attempt, target.item_id).await? else {
        return Ok(Err(Refusal::NotFound));
    };
    let applies = check_or_store(connection, attempt, target, &mark, change).await?;
    if !applies {
        return Ok(Err(Refusal::Invalid));
    }
    let query = match *change {
        Change::Subscale { .. } | Change::AskAi => return Ok(Ok(())),
        Change::Set(awarded) => {
            let mark = HandMark {
                attempt,
                item: target.item_id,
                awarded,
                teacher: target.teacher,
            };
            set_override(connection, mark).await?;
            return Ok(Ok(()));
        }
        Change::Clear | Change::Unset => sqlx::query!(
            "DELETE FROM mark_overrides WHERE attempt_id = $1 AND item_id = $2",
            attempt,
            target.item_id
        ),
        Change::Pick => sqlx::query!(
            "INSERT INTO choice_picks (attempt_id, section_id, item_id, teacher_id, set_at)
             SELECT $1, section_id, id, $3, now() FROM exam_items WHERE id = $2
             ON CONFLICT (attempt_id, section_id) DO UPDATE
                 SET item_id = EXCLUDED.item_id, teacher_id = EXCLUDED.teacher_id,
                     set_at = EXCLUDED.set_at",
            attempt,
            target.item_id,
            target.teacher
        ),
    };
    query.execute(&mut *connection).await?;
    Ok(Ok(()))
}

/// Whether `change` of `target` applies to its item, marked as `mark`; a
/// change of writing by subscales is stored here as it is checked.
async fn check_or_store(
    connection: &mut PgConnection,
    attempt: i64,
    target: Target,
    mark: &StoredMark,
    change: &Change,
) -> Result<bool, db::Error> {
    Ok(match change {
        Change::Set(awarded) => {
            awarded.is_finite()
                && (0.0..=mark.max).contains(awarded)
                && !writing::is_scaled(connection, attempt, target.item_id).await?
        }
        Change::Clear => mark.by_key,
        Change::Unset => true,
        Change::Pick => mark.written_in_group,
        Change::Subscale { criterion, mark } => {
            let change = SubscaleMark {
                attempt,
                item: target.item_id,
                criterion,
                mark: *mark,
                teacher: target.teacher,
            };
            writing::set_subscale(connection, change).await?
        }
        Change::AskAi => {
            writing::ask_again(connection, attempt, target.item_id, target.teacher).await?
        }
    })
}

/// A mark the teacher sets for an item of an attempt.
#[derive(Debug, Clone, Copy)]
pub(super) struct HandMark {
    /// The attempt.
    pub attempt: i64,
    /// The item.
    pub item: i64,
    /// The marks.
    pub awarded: f64,
    /// The teacher.
    pub teacher: i64,
}

/// Stores `mark` over the key's, for the answer the attempt has now; the
/// caller holds the attempt's row and marks it again.
pub(super) async fn set_override(
    connection: &mut PgConnection,
    mark: HandMark,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO mark_overrides (attempt_id, item_id, awarded, answer_revision,
                                     teacher_id, set_at)
         VALUES ($1, $2, $3,
                 (SELECT revision FROM attempt_answers WHERE attempt_id = $1 AND item_id = $2),
                 $4, now())
         ON CONFLICT (attempt_id, item_id) DO UPDATE
             SET awarded = EXCLUDED.awarded, answer_revision = EXCLUDED.answer_revision,
                 teacher_id = EXCLUDED.teacher_id, set_at = EXCLUDED.set_at",
        mark.attempt,
        mark.item,
        mark.awarded,
        mark.teacher
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// What the stored marks say about an item of the attempt.
struct StoredMark {
    /// Marks of a fully right answer.
    max: f64,
    /// The key marks it.
    by_key: bool,
    /// A written task of a "choose one" group.
    written_in_group: bool,
}

/// The stored marks of `item` of `attempt`; `None` when it is not an item
/// of the papers sat.
async fn stored_mark(
    connection: &mut PgConnection,
    attempt: i64,
    item: i64,
) -> Result<Option<StoredMark>, sqlx::Error> {
    let row = sqlx::query!(
        r#"SELECT m.max_marks, m.by_key IS NOT NULL AS "by_key!",
                  COALESCE(m.choice IN ('counts', 'extra')
                           AND btrim(a.answer, E' \t\r\n') <> '', false)
                      AS "written_in_group!"
           FROM attempt_marks m
           LEFT JOIN attempt_answers a ON a.attempt_id = m.attempt_id AND a.item_id = m.item_id
           WHERE m.attempt_id = $1 AND m.item_id = $2"#,
        attempt,
        item
    )
    .fetch_optional(connection)
    .await?;
    Ok(row.map(|row| StoredMark {
        max: row.max_marks,
        by_key: row.by_key,
        written_in_group: row.written_in_group,
    }))
}

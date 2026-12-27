//! Resetting a student's attempt (step 7 of `docs/MCP.md`): the student
//! starts the test again with a new empty attempt. Nothing is deleted: the
//! old attempt, its answers, events, marks and flags stay, marked replaced,
//! for the integrity review. The new attempt is made when the student opens
//! the test again from their list (the usual join), so a reset is refused
//! when the student could not join now.

use axum::{
    extract::{Path, State},
    http::StatusCode,
};
use sqlx::PgConnection;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{TAG, internal_error};
use crate::{
    AppState,
    auth::{AuthSession, Role},
    db, login,
};

/// The reset route with its OpenAPI operation.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(reset_attempt))
}

/// What a reset did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reset {
    /// The student has not started the test: nothing to reset.
    NotStarted,
    /// The student could not start again now: the test's window is not
    /// open, the test on site is stopped or the student's time from its
    /// start is over, or its exam is not published. Nothing changed.
    Closed,
    /// The attempt is replaced.
    Replaced(Replaced),
}

/// The attempt a reset replaced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Replaced {
    /// Its id.
    pub attempt: i64,
    /// When it started, in milliseconds since the epoch.
    pub started_ms: i64,
    /// How many questions it has a non-empty answer to.
    pub answers: i64,
}

/// Resets the attempt of a student of a test: the next time the student
/// opens the test, a new empty attempt starts. The old attempt is kept,
/// marked replaced.
#[utoipa::path(
    post,
    path = "/api/assignments/{id}/students/{student_id}/reset",
    tag = TAG,
    params(
        ("id" = i64, Path, description = "Test id"),
        ("student_id" = i64, Path, description = "The student's id"),
    ),
    responses(
        (status = NO_CONTENT, description = "Reset: the student starts again from their list of tests"),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "The student has not started the test"),
        (status = CONFLICT, description = "The student could not start again now (the test is closed or stopped, their time from its start is over, or its exam is not published), or the test's mock exam is being checked together"),
    ),
)]
async fn reset_attempt(
    auth: AuthSession,
    State(state): State<AppState>,
    Path((id, student_id)): Path<(i64, i64)>,
) -> Result<StatusCode, StatusCode> {
    let teacher = login::require(&auth, Role::Teacher).await?;
    // A new attempt would be answered with the right answers on the screen.
    if (state.lessons.of_test(id)).is_some_and(|room| room.has_checked()) {
        return Err(StatusCode::CONFLICT);
    }
    let reset = async {
        let mut transaction = state.pool.begin().await?;
        let reset = reset_in(&mut transaction, id, student_id, teacher.id).await?;
        transaction.commit().await?;
        Ok(reset)
    };
    match reset
        .await
        .map_err(|error: db::Error| internal_error("reset an attempt", &*error))?
    {
        Reset::NotStarted => Err(StatusCode::NOT_FOUND),
        Reset::Closed => Err(StatusCode::CONFLICT),
        Reset::Replaced(replaced) => {
            state.lessons.test_changed(id);
            tracing::info!(
                assignment = id,
                student = student_id,
                attempt = replaced.attempt,
                teacher = teacher.id,
                "attempt reset"
            );
            Ok(StatusCode::NO_CONTENT)
        }
    }
}

/// Marks the current attempt of `student` at test `id` replaced by `by`,
/// in the caller's transaction, which commits it. The caller tells the
/// test's lesson room once committed, and refuses a reset while a mock
/// exam's answers are shown.
///
/// # Errors
///
/// Fails when the database fails.
pub async fn reset_in(
    connection: &mut PgConnection,
    id: i64,
    student: i64,
    by: i64,
) -> Result<Reset, db::Error> {
    // Open as the join sees it: on site, the time runs from the test's
    // start, which the old attempt's start is.
    let Some(row) = sqlx::query!(
        r#"SELECT t.id, (extract(epoch FROM t.started_at) * 1000)::bigint AS "started_ms!",
                  (SELECT count(*) FROM attempt_answers x
                   WHERE x.attempt_id = t.id AND x.answer <> '') AS "answers!",
                  CASE WHEN a.kind = 'window'
                       THEN coalesce(a.opens_at <= now() AND now() < a.closes_at, false)
                       ELSE coalesce(a.starts_at <= now(), false) AND a.stopped_at IS NULL
                            AND t.started_at
                                + make_interval(mins => t.minutes::int + s.extra_minutes::int)
                                > now()
                  END AS "open!",
                  EXISTS (SELECT 1 FROM exam_versions v
                          WHERE v.exam_id = a.exam_id AND v.state = 'published') AS "published!"
           FROM exam_attempts t
           JOIN assignments a ON a.id = t.assignment_id
           JOIN assignment_students s
               ON s.assignment_id = t.assignment_id AND s.student_id = t.student_id
           WHERE t.assignment_id = $1 AND t.student_id = $2 AND t.replaced_at IS NULL
           FOR UPDATE OF t"#,
        id,
        student
    )
    .fetch_optional(&mut *connection)
    .await?
    else {
        return Ok(Reset::NotStarted);
    };
    if !row.open || !row.published {
        return Ok(Reset::Closed);
    }
    sqlx::query!(
        "UPDATE exam_attempts SET replaced_at = now(), replaced_by = $2 WHERE id = $1",
        row.id,
        by
    )
    .execute(&mut *connection)
    .await?;
    Ok(Reset::Replaced(Replaced {
        attempt: row.id,
        started_ms: row.started_ms,
        answers: row.answers,
    }))
}

/// What putting a replaced attempt back did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Restore {
    /// The attempt is current again.
    Restored,
    /// The student started a new attempt since, this one: nothing changed.
    StartedAgain(i64),
    /// No replaced attempt has this id: nothing changed.
    NotReplaced,
}

/// Makes the replaced attempt `attempt` current again, while its student
/// has not started a new attempt at its test; in the caller's transaction.
///
/// # Errors
///
/// Fails when the database fails.
pub async fn restore_in(connection: &mut PgConnection, attempt: i64) -> Result<Restore, db::Error> {
    let Some(row) = sqlx::query!(
        r#"SELECT (SELECT n.id FROM exam_attempts n
                   WHERE n.assignment_id = t.assignment_id AND n.student_id = t.student_id
                     AND n.replaced_at IS NULL) AS "newer?"
           FROM exam_attempts t
           WHERE t.id = $1 AND t.replaced_at IS NOT NULL
           FOR UPDATE OF t"#,
        attempt
    )
    .fetch_optional(&mut *connection)
    .await?
    else {
        return Ok(Restore::NotReplaced);
    };
    if let Some(newer) = row.newer {
        return Ok(Restore::StartedAgain(newer));
    }
    sqlx::query!(
        "UPDATE exam_attempts SET replaced_at = NULL, replaced_by = NULL WHERE id = $1",
        attempt
    )
    .execute(&mut *connection)
    .await?;
    Ok(Restore::Restored)
}

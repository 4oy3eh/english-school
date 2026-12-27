//! The teacher's "Give time": minutes for one student's attempt. While the
//! attempt runs, its end moves; once its time stopped (run out or
//! submitted), the minutes wait until the student presses "Start".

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
    TAG, internal_error,
    ledger::{Change, locked_time, record},
    time::AttemptTime,
};
use crate::{
    AppState,
    auth::{AuthSession, Role},
    db,
    exams::papers::MAX_MINUTES,
    login,
};

/// The teacher routes of attempts with their OpenAPI operations.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(give_time))
}

/// Minutes given to a student.
#[derive(Deserialize, ToSchema)]
struct TimeInput {
    /// 1 to 600.
    minutes: u16,
}

/// Gives minutes to the attempt of a student of a test.
#[utoipa::path(
    post,
    path = "/api/assignments/{id}/students/{student_id}/time",
    tag = TAG,
    params(
        ("id" = i64, Path, description = "Test id"),
        ("student_id" = i64, Path, description = "The student's id"),
    ),
    request_body = TimeInput,
    responses(
        (status = OK, description = "Given: the attempt's time", body = AttemptTime),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "The student has not started the test"),
        (status = CONFLICT, description = "The test's mock exam is being checked together: its answers are shown"),
        (status = UNPROCESSABLE_ENTITY, description = "Minutes out of 1–600"),
    ),
)]
async fn give_time(
    auth: AuthSession,
    State(state): State<AppState>,
    Path((id, student_id)): Path<(i64, i64)>,
    Json(input): Json<TimeInput>,
) -> Result<Json<AttemptTime>, StatusCode> {
    let teacher = login::require(&auth, Role::Teacher).await?;
    if input.minutes == 0 || input.minutes > MAX_MINUTES {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    // More minutes would reopen the attempt while the right answers are
    // on the class's screens.
    if (state.lessons.of_test(id)).is_some_and(|room| room.has_checked()) {
        return Err(StatusCode::CONFLICT);
    }
    let change = Change::Grant {
        by: teacher.id,
        minutes: input.minutes,
    };
    let time = grant(&state, id, student_id, change)
        .await
        .map_err(|error| internal_error("give time", &*error))?
        .ok_or(StatusCode::NOT_FOUND)?;
    state.lessons.test_changed(id);
    tracing::info!(
        assignment = id,
        student = student_id,
        teacher = teacher.id,
        minutes = input.minutes,
        "time given"
    );
    Ok(Json(time))
}

/// Records `change` on the student's attempt at test `id`; the time
/// after it, or `None` when the student has not started.
async fn grant(
    state: &AppState,
    id: i64,
    student: i64,
    change: Change,
) -> Result<Option<AttemptTime>, db::Error> {
    let mut transaction = state.pool.begin().await?;
    let after = grant_in(&mut transaction, id, student, change).await?;
    if after.is_some() {
        transaction.commit().await?;
    }
    Ok(after)
}

/// Records `change` on the student's attempt at test `id` in the caller's
/// transaction, which commits it; the time after it, or `None` when the
/// student has not started. The caller tells the test's lesson room once
/// committed, and refuses minutes while a mock exam's answers are shown.
///
/// # Errors
///
/// Fails when the database fails.
pub async fn grant_in(
    connection: &mut PgConnection,
    id: i64,
    student: i64,
    change: Change,
) -> Result<Option<AttemptTime>, db::Error> {
    let attempt = sqlx::query_scalar!(
        "SELECT id FROM exam_attempts
         WHERE assignment_id = $1 AND student_id = $2 AND replaced_at IS NULL",
        id,
        student
    )
    .fetch_optional(&mut *connection)
    .await?;
    let Some(attempt) = attempt else {
        return Ok(None);
    };
    if locked_time(connection, attempt, true).await?.is_none() {
        return Ok(None);
    }
    record(connection, attempt, change).await?;
    let after = locked_time(connection, attempt, true).await?;
    Ok(after.map(|(time, now_ms)| AttemptTime::new(time, now_ms)))
}

//! "Stop the exam" of an on-site test (step 5.1b): every attempt whose
//! time still runs is handed in and graded, as by its student, and the
//! test closes: nobody joins after it.

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::Serialize;
use sqlx::{PgConnection, PgPool};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{
    TAG, internal_error,
    ledger::{Change, locked_time, record},
    time::Time,
};
use crate::{
    AppState,
    auth::{AuthSession, Role},
    db, login, results,
};

/// The stop route with its OpenAPI operation.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(stop_test))
}

/// What stopping a test did.
#[derive(Serialize, ToSchema)]
struct Stopped {
    /// Attempts handed in now; those already finished are left as they
    /// were.
    handed_in: u32,
}

/// Stops an on-site test that started: hands in every attempt whose time
/// runs and closes the test, so nobody joins after it (owner, 2026-12-24).
#[utoipa::path(
    post,
    path = "/api/assignments/{id}/stop",
    tag = TAG,
    params(("id" = i64, Path, description = "Test id")),
    responses(
        (status = OK, description = "Stopped: how many attempts were handed in", body = Stopped),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such test"),
        (status = CONFLICT, description = "A test in a window, or one not started"),
    ),
)]
async fn stop_test(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Stopped>, StatusCode> {
    let teacher = login::require(&auth, Role::Teacher).await?;
    let failed = |error: db::Error| internal_error("stop a test", &*error);
    if !close(&state.pool, id).await.map_err(failed)?? {
        return Err(StatusCode::CONFLICT);
    }
    // Closed first: a join still running holds the test's row, so it ends
    // before the close, and its attempt is among those read here.
    let attempts = sqlx::query_scalar!(
        "SELECT id FROM exam_attempts WHERE assignment_id = $1 AND replaced_at IS NULL ORDER BY id",
        id
    )
    .fetch_all(&state.pool)
    .await
    .map_err(|error| failed(error.into()))?;
    let mut handed_in = 0;
    for attempt in attempts {
        if hand_in(&state.pool, attempt).await.map_err(failed)? {
            handed_in += 1;
        }
    }
    state.lessons.test_stopped(id);
    tracing::info!(
        assignment = id,
        teacher = teacher.id,
        handed_in,
        "test stopped"
    );
    Ok(Json(Stopped { handed_in }))
}

/// Marks test `id` stopped, keeping the first stop's moment: `Ok(true)`
/// for an on-site test that started, `Ok(false)` for another test, `404`
/// for no test.
async fn close(pool: &PgPool, id: i64) -> Result<Result<bool, StatusCode>, db::Error> {
    if closed(&mut *pool.acquire().await?, id).await? {
        return Ok(Ok(true));
    }
    let exists = sqlx::query_scalar!(r#"SELECT 1 AS "one!" FROM assignments WHERE id = $1"#, id)
        .fetch_optional(pool)
        .await?;
    Ok(if exists.is_some() {
        Ok(false)
    } else {
        Err(StatusCode::NOT_FOUND)
    })
}

/// Marks test `id` stopped on `connection`, keeping the first stop's
/// moment: whether it is an on-site test that started.
async fn closed(connection: &mut PgConnection, id: i64) -> Result<bool, sqlx::Error> {
    let closed = sqlx::query_scalar!(
        r#"UPDATE assignments SET stopped_at = coalesce(stopped_at, now())
           WHERE id = $1 AND kind = 'on_site' AND starts_at <= now()
           RETURNING 1 AS "one!""#,
        id
    )
    .fetch_optional(connection)
    .await?;
    Ok(closed.is_some())
}

/// Stops on-site test `id` in the caller's transaction, as "Stop the
/// exam": closes it and hands in every attempt whose time runs. How many
/// were handed in; `None`, and nothing changed, when it is not an on-site
/// test that started. The caller tells the lesson room once committed
/// (`Rooms::test_stopped`).
///
/// # Errors
///
/// Fails when the database fails.
pub async fn stop_in(connection: &mut PgConnection, id: i64) -> Result<Option<u32>, db::Error> {
    if !closed(connection, id).await? {
        return Ok(None);
    }
    let attempts = sqlx::query_scalar!(
        "SELECT id FROM exam_attempts WHERE assignment_id = $1 AND replaced_at IS NULL ORDER BY id",
        id
    )
    .fetch_all(&mut *connection)
    .await?;
    let mut handed_in = 0;
    for attempt in attempts {
        if hand_in_on(connection, attempt).await? {
            handed_in += 1;
        }
    }
    Ok(Some(handed_in))
}

/// Hands attempt `id` in and grades it when its time runs; whether it did.
async fn hand_in(pool: &PgPool, id: i64) -> Result<bool, db::Error> {
    let mut transaction = pool.begin().await?;
    let handed_in = hand_in_on(&mut transaction, id).await?;
    transaction.commit().await?;
    Ok(handed_in)
}

/// [`hand_in`] in the caller's transaction.
async fn hand_in_on(connection: &mut PgConnection, id: i64) -> Result<bool, db::Error> {
    let Some((time, _)) = locked_time(connection, id, true).await? else {
        return Ok(false);
    };
    if !matches!(time, Time::Running { .. }) {
        return Ok(false);
    }
    record(connection, id, Change::Submit).await?;
    let Some((after, now_ms)) = locked_time(connection, id, true).await? else {
        return Ok(false);
    };
    results::grade_if_due(connection, id, after, now_ms).await?;
    Ok(true)
}

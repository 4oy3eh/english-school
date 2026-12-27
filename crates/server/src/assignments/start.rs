//! The teacher's "Start now" of an on-site test: everyone's time runs from
//! this moment, also when a start was planned later.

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
    login,
};

/// The start route with its OpenAPI operation.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(start_assignment))
}

/// Starts an on-site test now: its start moves to this moment when it had
/// none or a later one. No student can have joined before, since joining
/// waits for the start.
#[utoipa::path(
    post,
    path = "/api/assignments/{id}/start",
    tag = TAG,
    params(("id" = i64, Path, description = "Test id")),
    responses(
        (status = NO_CONTENT, description = "The test started now"),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such test"),
        (status = CONFLICT, description = "A test in a window, or one that started already"),
    ),
)]
async fn start_assignment(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, StatusCode> {
    let teacher = login::require(&auth, Role::Teacher).await?;
    let failed = |error: sqlx::Error| internal_error("start a test", &error);
    let mut connection = state.pool.acquire().await.map_err(failed)?;
    if start_in(&mut connection, id).await.map_err(failed)? {
        state.lessons.test_changed(id);
        tracing::info!(assignment = id, teacher = teacher.id, "test started");
        return Ok(StatusCode::NO_CONTENT);
    }
    let exists = sqlx::query_scalar!(r#"SELECT 1 AS "one!" FROM assignments WHERE id = $1"#, id)
        .fetch_optional(&mut *connection)
        .await
        .map_err(failed)?;
    Err(if exists.is_some() {
        StatusCode::CONFLICT
    } else {
        StatusCode::NOT_FOUND
    })
}

/// Starts on-site test `id` now, on `connection`: whether it did. Not for
/// a test in a window or one that started already.
///
/// # Errors
///
/// Fails when the database fails.
pub async fn start_in(connection: &mut PgConnection, id: i64) -> Result<bool, sqlx::Error> {
    let started = sqlx::query!(
        // To the second, as the API gives it back and the form sends it.
        "UPDATE assignments SET starts_at = date_trunc('second', now())
         WHERE id = $1 AND kind = 'on_site' AND (starts_at IS NULL OR starts_at > now())",
        id
    )
    .execute(connection)
    .await?;
    Ok(started.rows_affected() == 1)
}

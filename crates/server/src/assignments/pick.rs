//! Picking one's name from a test's list (step 5.1i, owner 2026-12-24): the
//! teacher sends the test's link, a student picks their name and sets a
//! password, which takes the name; later they log in with it. The list is
//! open only while the test's window is: a test in a window, between its
//! open and close times. A teacher frees a name taken by mistake in
//! Students (`crate::students`).

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{TAG, internal_error};
use crate::{
    AppState,
    auth::{self, AuthSession, CreateUserError},
};

/// The routes of the list of names; they need no login.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(names))
        .routes(routes!(claim))
}

/// A student on a test's list.
#[derive(Serialize, ToSchema)]
struct ListedStudent {
    /// The student's user id.
    id: i64,
    /// Their username, as the teacher typed it.
    name: String,
    /// Whether the name has a password: it was picked, so it logs in with
    /// the password instead.
    taken: bool,
}

/// A test's list of names.
#[derive(Serialize, ToSchema)]
struct Names {
    /// The test's title.
    title: String,
    /// Its students, by name.
    students: Vec<ListedStudent>,
}

/// The test's title while its list is open: a test in a window, now inside
/// it. `None` otherwise.
async fn open_title(pool: &PgPool, test_id: i64) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar!(
        "SELECT title FROM assignments
         WHERE id = $1 AND kind = 'window' AND opens_at <= now() AND now() < closes_at",
        test_id
    )
    .fetch_optional(pool)
    .await
}

/// The names on a test while its window is open: `404` before and after,
/// and for an on-site test.
#[utoipa::path(
    get,
    path = "/api/pick/{id}",
    tag = TAG,
    params(("id" = i64, Path, description = "The test's id")),
    responses(
        (status = OK, description = "The test's students", body = Names),
        (status = NOT_FOUND, description = "No test with this id is open now"),
    ),
)]
async fn names(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Names>, StatusCode> {
    let title = open_title(&state.pool, id)
        .await
        .map_err(|error| internal_error("list the names", &error))?
        .ok_or(StatusCode::NOT_FOUND)?;
    let students = sqlx::query_as!(
        ListedStudent,
        r#"SELECT u.id, u.username AS name, u.password_hash IS NOT NULL AS "taken!"
           FROM assignment_students s JOIN users u ON u.id = s.student_id
           WHERE s.assignment_id = $1
           ORDER BY lower(u.username), u.id"#,
        id
    )
    .fetch_all(&state.pool)
    .await
    .map_err(|error| internal_error("list the names", &error))?;
    Ok(Json(Names { title, students }))
}

/// A name picked and the password that takes it.
#[derive(Deserialize, ToSchema)]
struct Claim {
    /// The student's user id, from the list.
    student_id: i64,
    /// At least 8 characters; the student logs in with it afterwards.
    password: String,
}

/// Takes a free name on an open test with a new password and logs the
/// student in: `204`, `409` when the name is taken already.
#[utoipa::path(
    post,
    path = "/api/pick/{id}/claim",
    tag = TAG,
    params(("id" = i64, Path, description = "The test's id")),
    request_body = Claim,
    responses(
        (status = NO_CONTENT, description = "The name is taken; the response sets the session cookie"),
        (status = NOT_FOUND, description = "No test with this id is open now, or the student is not on it"),
        (status = CONFLICT, description = "The name is taken already: log in with its password"),
        (status = UNPROCESSABLE_ENTITY, description = "A password under 8 characters"),
    ),
)]
async fn claim(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(claim): Json<Claim>,
) -> Result<StatusCode, StatusCode> {
    let on_open_test = sqlx::query_scalar!(
        r#"SELECT EXISTS (
               SELECT 1 FROM assignments a JOIN assignment_students s ON s.assignment_id = a.id
               WHERE a.id = $1 AND s.student_id = $2 AND a.kind = 'window'
                 AND a.opens_at <= now() AND now() < a.closes_at
           ) AS "open!""#,
        id,
        claim.student_id
    )
    .fetch_one(&state.pool)
    .await
    .map_err(|error| internal_error("check a picked name", &error))?;
    if !on_open_test {
        return Err(StatusCode::NOT_FOUND);
    }
    let user = match auth::claim_student(&state.pool, claim.student_id, claim.password).await {
        Ok(Some(user)) => user,
        Ok(None) => return Err(StatusCode::CONFLICT),
        Err(CreateUserError::PasswordTooShort) => return Err(StatusCode::UNPROCESSABLE_ENTITY),
        Err(error) => return Err(internal_error("take a name", &error)),
    };
    auth.login(&user)
        .await
        .map_err(|error| internal_error("log in after taking a name", &error))?;
    Ok(StatusCode::NO_CONTENT)
}

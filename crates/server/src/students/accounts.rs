//! Student accounts: the list, a new account, a new password, freeing a
//! name and lifting the wait after failed logins. There is no sign-up: a
//! teacher creates the account and gives the student the password, or
//! leaves it out and the student sets it when picking their name from a
//! test's list (step 5.1i).

use std::time::Instant;

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{Created, TAG, internal_error};
use crate::{
    AppState,
    auth::{self, AuthSession, CreateUserError, Role},
    login,
};

/// The account routes with their OpenAPI operations.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_students, create_student))
        .routes(routes!(set_password, free_name))
        .routes(routes!(lift_wait))
}

/// A student account.
#[derive(Serialize, ToSchema)]
struct Student {
    /// User id.
    id: i64,
    /// Login name.
    username: String,
    /// The groups the student is in.
    group_ids: Vec<i64>,
    /// Logins of this username wait after too many failures in a row; a
    /// teacher lifts the wait.
    locked: bool,
    /// Whether the account has a password: given by the teacher, or set by
    /// the student who picked the name from a test's list.
    has_password: bool,
}

/// Every student, by username.
#[utoipa::path(
    get,
    path = "/api/students",
    tag = TAG,
    responses(
        (status = OK, description = "All students", body = Vec<Student>),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
    ),
)]
async fn list_students(
    auth: AuthSession,
    State(state): State<AppState>,
) -> Result<Json<Vec<Student>>, StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    let rows = sqlx::query!(
        r#"SELECT u.id, u.username, u.password_hash IS NOT NULL AS "has_password!",
               coalesce(array_agg(m.group_id ORDER BY m.group_id)
                   FILTER (WHERE m.group_id IS NOT NULL), '{}') AS "group_ids!"
           FROM users u
           LEFT JOIN group_members m ON m.student_id = u.id
           WHERE u.role = 'student'
           GROUP BY u.id
           ORDER BY lower(u.username)"#
    )
    .fetch_all(&state.pool)
    .await
    .map_err(|error| internal_error("list students", &error))?;
    let now = Instant::now();
    let students = rows
        .into_iter()
        .map(|row| Student {
            locked: state.login_throttle.wait_left(&row.username, now).is_some(),
            id: row.id,
            username: row.username,
            group_ids: row.group_ids,
            has_password: row.has_password,
        })
        .collect();
    Ok(Json(students))
}

/// A new student account.
#[derive(Deserialize, ToSchema)]
struct NewStudent {
    /// Login name; unique regardless of case.
    username: String,
    /// At least 8 characters; the teacher gives it to the student. Left
    /// out, the student sets it when picking their name from a test's list.
    password: Option<String>,
}

/// Creates a student account.
#[utoipa::path(
    post,
    path = "/api/students",
    tag = TAG,
    request_body = NewStudent,
    responses(
        (status = CREATED, description = "The account is created", body = Created),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = CONFLICT, description = "Another account has this username"),
        (status = UNPROCESSABLE_ENTITY, description = "Empty username, or a password under 8 characters"),
    ),
)]
async fn create_student(
    auth: AuthSession,
    State(state): State<AppState>,
    Json(student): Json<NewStudent>,
) -> Result<(StatusCode, Json<Created>), StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    let created = match student.password {
        Some(password) => {
            auth::create_user(&state.pool, &student.username, password, Role::Student).await
        }
        None => auth::create_unclaimed_student(&state.pool, &student.username).await,
    };
    match created {
        Ok(id) => Ok((StatusCode::CREATED, Json(Created { id }))),
        Err(CreateUserError::UsernameTaken) => Err(StatusCode::CONFLICT),
        Err(CreateUserError::EmptyUsername | CreateUserError::PasswordTooShort) => {
            Err(StatusCode::UNPROCESSABLE_ENTITY)
        }
        Err(CreateUserError::Backend(error)) => Err(internal_error("create a student", &error)),
    }
}

/// A new password of a student.
#[derive(Deserialize, ToSchema)]
struct NewPassword {
    /// At least 8 characters.
    password: String,
}

/// Gives a student a new password: their open sessions end and the wait
/// after failed logins is lifted.
#[utoipa::path(
    put,
    path = "/api/students/{id}/password",
    tag = TAG,
    params(("id" = i64, Path, description = "The student's user id")),
    request_body = NewPassword,
    responses(
        (status = NO_CONTENT, description = "The password is changed"),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No student has this id"),
        (status = UNPROCESSABLE_ENTITY, description = "A password under 8 characters"),
    ),
)]
async fn set_password(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(new): Json<NewPassword>,
) -> Result<StatusCode, StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    match auth::set_student_password(&state.pool, id, new.password).await {
        Ok(Some(username)) => {
            state.login_throttle.clear(&username);
            Ok(StatusCode::NO_CONTENT)
        }
        Ok(None) => Err(StatusCode::NOT_FOUND),
        Err(CreateUserError::PasswordTooShort) => Err(StatusCode::UNPROCESSABLE_ENTITY),
        Err(error) => Err(internal_error("set a password", &error)),
    }
}

/// Frees a student's name: the password goes, their sessions end, and the
/// name may be picked again from a test's list. For a name taken by mistake;
/// the answers given under it stay.
#[utoipa::path(
    delete,
    path = "/api/students/{id}/password",
    tag = TAG,
    params(("id" = i64, Path, description = "The student's user id")),
    responses(
        (status = NO_CONTENT, description = "The name is free"),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No student has this id"),
    ),
)]
async fn free_name(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    let username = auth::free_student_name(&state.pool, id)
        .await
        .map_err(|error| internal_error("free a name", &error))?
        .ok_or(StatusCode::NOT_FOUND)?;
    state.login_throttle.clear(&username);
    Ok(StatusCode::NO_CONTENT)
}

/// Lifts the wait of a student's logins after failures in a row.
#[utoipa::path(
    delete,
    path = "/api/students/{id}/lock",
    tag = TAG,
    params(("id" = i64, Path, description = "The student's user id")),
    responses(
        (status = NO_CONTENT, description = "The student may log in now"),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No student has this id"),
    ),
)]
async fn lift_wait(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    let username = sqlx::query_scalar!(
        "SELECT username FROM users WHERE id = $1 AND role = 'student'",
        id
    )
    .fetch_optional(&state.pool)
    .await
    .map_err(|error| internal_error("lift a wait", &error))?
    .ok_or(StatusCode::NOT_FOUND)?;
    state.login_throttle.clear(&username);
    Ok(StatusCode::NO_CONTENT)
}

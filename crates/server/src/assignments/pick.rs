//! Picking one's name from a test's list (step 5.1i, owner 2026-12-24): the
//! teacher sends the test's link, a student picks their name and sets a
//! password, which takes the name; later they log in with it. The list is
//! open only while the test's window is: a test in a window, between its
//! open and close times. A teacher frees a name taken by mistake in
//! Students (`crate::students`).
//!
//! The list is found by the test's link (`super::link`, owner 2026-12-25),
//! never by its id. A link that does not exist counts against the client's
//! address ([`crate::link_throttle`]); past the limit every link answers
//! `429`. An unknown link and a closed one answer the same `404`.

use std::time::Instant;

use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{TAG, internal_error};
use crate::{
    AppState,
    auth::{self, AuthSession, CreateUserError},
    client::{ClientAddr, user_agent},
};

/// Longest link written to the log, in characters.
const MAX_LOGGED_LINK: usize = 100;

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

/// A test found by its link.
struct Linked {
    /// The test's id.
    id: i64,
    /// Its title.
    title: String,
    /// Whether its window is open now.
    open: bool,
}

/// The test with `link`, open or not; `None` when no test has it.
async fn linked(pool: &PgPool, link: &str) -> Result<Option<Linked>, sqlx::Error> {
    sqlx::query_as!(
        Linked,
        r#"SELECT id, title, (opens_at <= now() AND now() < closes_at) AS "open!"
           FROM assignments WHERE link = $1 AND kind = 'window'"#,
        link
    )
    .fetch_optional(pool)
    .await
}

/// The open test of the link `season/name` for `client`: `429` while the
/// client waits after too many unknown links, `404` for an unknown link
/// (counted and logged) and for a test that is not open now.
async fn open_test(
    state: &AppState,
    client: ClientAddr,
    season: &str,
    name: &str,
) -> Result<Linked, Response> {
    let link: String = format!("{season}/{name}")
        .chars()
        .take(MAX_LOGGED_LINK)
        .collect();
    let throttle = &state.link_throttle;
    if let Some(left) = throttle.wait_left(client, Instant::now()) {
        tracing::warn!(%client, link, "test link: refused, too many unknown links");
        let seconds = left.as_secs().saturating_add(1).to_string();
        return Err((
            StatusCode::TOO_MANY_REQUESTS,
            [(header::RETRY_AFTER, seconds)],
        )
            .into_response());
    }
    let found = linked(&state.pool, &format!("{season}/{name}"))
        .await
        .map_err(|error| internal_error("find a test by its link", &error).into_response())?;
    match found {
        Some(test) if test.open => Ok(test),
        Some(_) => Err(StatusCode::NOT_FOUND.into_response()),
        None => {
            throttle.missed(client, Instant::now());
            tracing::warn!(%client, link, "test link: unknown");
            Err(StatusCode::NOT_FOUND.into_response())
        }
    }
}

/// The names on the test of a link while its window is open: `404` before
/// and after, and for a link no test has.
#[utoipa::path(
    get,
    path = "/api/links/{season}/{name}",
    tag = TAG,
    params(
        ("season" = String, Path, description = "The link's season, such as `winter-2026`"),
        ("name" = String, Path, description = "The rest of the link, such as `a2-0900-green-apple`"),
    ),
    responses(
        (status = OK, description = "The test's students", body = Names),
        (status = NOT_FOUND, description = "No test with this link is open now"),
        (status = TOO_MANY_REQUESTS, description = "Too many unknown links from this address: try again after `Retry-After` seconds"),
    ),
)]
async fn names(
    State(state): State<AppState>,
    client: ClientAddr,
    Path((season, name)): Path<(String, String)>,
) -> Result<Json<Names>, Response> {
    let test = open_test(&state, client, &season, &name).await?;
    let students = sqlx::query_as!(
        ListedStudent,
        r#"SELECT u.id, u.username AS name, u.password_hash IS NOT NULL AS "taken!"
           FROM assignment_students s JOIN users u ON u.id = s.student_id
           WHERE s.assignment_id = $1
           ORDER BY lower(u.username), u.id"#,
        test.id
    )
    .fetch_all(&state.pool)
    .await
    .map_err(|error| internal_error("list the names", &error).into_response())?;
    Ok(Json(Names {
        title: test.title,
        students,
    }))
}

/// A name picked and the password that takes it.
#[derive(Deserialize, ToSchema)]
struct Claim {
    /// The student's user id, from the list.
    student_id: i64,
    /// At least 8 characters; the student logs in with it afterwards.
    password: String,
}

/// Takes a free name on the open test of a link with a new password and
/// logs the student in: `204`, `409` when the name is taken already.
#[utoipa::path(
    post,
    path = "/api/links/{season}/{name}/claim",
    tag = TAG,
    params(
        ("season" = String, Path, description = "The link's season, such as `winter-2026`"),
        ("name" = String, Path, description = "The rest of the link, such as `a2-0900-green-apple`"),
    ),
    request_body = Claim,
    responses(
        (status = NO_CONTENT, description = "The name is taken; the response sets the session cookie"),
        (status = NOT_FOUND, description = "No test with this link is open now, or the student is not on it"),
        (status = CONFLICT, description = "The name is taken already: log in with its password"),
        (status = UNPROCESSABLE_ENTITY, description = "A password under 8 characters"),
        (status = TOO_MANY_REQUESTS, description = "Too many unknown links from this address: try again after `Retry-After` seconds"),
    ),
)]
async fn claim(
    auth: AuthSession,
    State(state): State<AppState>,
    client: ClientAddr,
    headers: HeaderMap,
    Path((season, name)): Path<(String, String)>,
    Json(claim): Json<Claim>,
) -> Result<StatusCode, Response> {
    let test = open_test(&state, client, &season, &name).await?;
    let user = take_name(&state.pool, test.id, claim)
        .await
        .map_err(IntoResponse::into_response)?;
    auth.login(&user)
        .await
        .map_err(|error| internal_error("log in after taking a name", &error).into_response())?;
    tracing::info!(
        assignment = test.id,
        student = user.id,
        %client,
        user_agent = user_agent(&headers),
        "test link: name taken"
    );
    Ok(StatusCode::NO_CONTENT)
}

/// Gives the picked student of test `id` the claim's password: `404` when
/// they are not on the test, `409` when the name is taken, `422` for a
/// short password.
async fn take_name(pool: &PgPool, id: i64, claim: Claim) -> Result<auth::User, StatusCode> {
    let on_test = sqlx::query_scalar!(
        r#"SELECT EXISTS (
               SELECT 1 FROM assignment_students WHERE assignment_id = $1 AND student_id = $2
           ) AS "on_test!""#,
        id,
        claim.student_id
    )
    .fetch_one(pool)
    .await
    .map_err(|error| internal_error("check a picked name", &error))?;
    if !on_test {
        return Err(StatusCode::NOT_FOUND);
    }
    match auth::claim_student(pool, claim.student_id, claim.password).await {
        Ok(Some(user)) => Ok(user),
        Ok(None) => Err(StatusCode::CONFLICT),
        Err(CreateUserError::PasswordTooShort) => Err(StatusCode::UNPROCESSABLE_ENTITY),
        Err(error) => Err(internal_error("take a name", &error)),
    }
}

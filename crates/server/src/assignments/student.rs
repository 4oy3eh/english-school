//! Student routes: the student's tests and joining one. Joining makes the
//! attempt on the exam's version published at that moment; the runner and
//! its timer are step 3.2.

use std::collections::BTreeMap;

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::Serialize;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{TAG, internal_error, papers_minutes, read_papers};
use crate::{
    AppState,
    auth::{AuthSession, Role},
    db,
    exams::{
        content::{Level, from_text},
        exam::stored_minutes,
        papers::Paper,
    },
    login,
};

/// The student routes with their OpenAPI operations.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(my_assignments))
        .routes(routes!(join_assignment))
}

/// Where a test stands for the student.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
enum Standing {
    /// It opens later.
    Upcoming,
    /// It is open and the student may join.
    Open,
    /// The student joined.
    Joined,
}

/// A test of the logged-in student.
#[derive(Serialize, ToSchema)]
struct MyAssignment {
    /// Test id, to join it.
    id: i64,
    /// Its title.
    title: String,
    /// The exam's level.
    level: Level,
    /// The papers sat, in Cambridge order.
    papers: Vec<Paper>,
    /// The student's minutes: the test's and the student's extra ones.
    minutes: u16,
    /// It opens at this time, RFC 3339 in UTC.
    #[schema(format = DateTime)]
    opens_at: String,
    /// It closes at this time.
    #[schema(format = DateTime)]
    closes_at: String,
    /// Where it stands.
    standing: Standing,
}

/// The logged-in student's tests that have not closed, the first to open
/// first. A test whose exam is not published shows only once joined.
#[utoipa::path(
    get,
    path = "/api/my/assignments",
    tag = TAG,
    responses(
        (status = OK, description = "The student's tests", body = Vec<MyAssignment>),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a student"),
    ),
)]
async fn my_assignments(
    auth: AuthSession,
    State(state): State<AppState>,
) -> Result<Json<Vec<MyAssignment>>, StatusCode> {
    let student = login::require(&auth, Role::Student).await?;
    student_assignments(&state, student.id)
        .await
        .map(Json)
        .map_err(|error| internal_error("list a student's tests", &*error))
}

/// The tests of `student` that have not closed.
async fn student_assignments(
    state: &AppState,
    student: i64,
) -> Result<Vec<MyAssignment>, db::Error> {
    let mut connection = state.pool.acquire().await?;
    // The level of the version joined, else of the published one.
    let rows = sqlx::query!(
        r#"SELECT a.id, a.title, a.exam_id, a.papers, a.minutes, s.extra_minutes,
                  to_char(a.opens_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "opens_at!",
                  to_char(a.closes_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "closes_at!",
                  a.opens_at <= now() AS "open!", (t.id IS NOT NULL) AS "joined!",
                  coalesce(j.level, p.level) AS "level!"
           FROM assignment_students s
           JOIN assignments a ON a.id = s.assignment_id
           LEFT JOIN exam_attempts t ON t.assignment_id = a.id AND t.student_id = s.student_id
           LEFT JOIN exam_versions j ON j.id = t.version_id
           LEFT JOIN exam_versions p ON p.exam_id = a.exam_id AND p.state = 'published'
           WHERE s.student_id = $1 AND a.closes_at > now() AND coalesce(j.id, p.id) IS NOT NULL
           ORDER BY a.opens_at, a.id"#,
        student
    )
    .fetch_all(&mut *connection)
    .await?;
    let stored = stored_minutes(&mut connection, None).await?;
    let no_minutes = BTreeMap::new();
    let mut assignments = Vec::with_capacity(rows.len());
    for row in rows {
        let level = from_text(&row.level)?;
        let papers = read_papers(&row.papers)?;
        let exam_stored = stored.get(&row.exam_id).unwrap_or(&no_minutes);
        let test_minutes = (row.minutes.and_then(|minutes| u16::try_from(minutes).ok()))
            .unwrap_or_else(|| papers_minutes(level, &papers, exam_stored));
        let extra = u16::try_from(row.extra_minutes).unwrap_or_default();
        assignments.push(MyAssignment {
            id: row.id,
            title: row.title,
            level,
            papers,
            minutes: test_minutes.saturating_add(extra),
            opens_at: row.opens_at,
            closes_at: row.closes_at,
            standing: match (row.joined, row.open) {
                (true, _) => Standing::Joined,
                (false, true) => Standing::Open,
                (false, false) => Standing::Upcoming,
            },
        });
    }
    Ok(assignments)
}

/// The student's attempt at a test.
#[derive(Serialize, ToSchema)]
struct Attempt {
    /// Attempt id.
    attempt_id: i64,
}

/// Joins a test: makes the student's attempt on the exam's published
/// version, or returns the one made before.
#[utoipa::path(
    post,
    path = "/api/my/assignments/{id}/join",
    tag = TAG,
    params(("id" = i64, Path, description = "Test id")),
    responses(
        (status = CREATED, description = "Joined: the new attempt", body = Attempt),
        (status = OK, description = "Joined before: the same attempt", body = Attempt),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a student"),
        (status = NOT_FOUND, description = "No such test, or the student is not in it"),
        (status = CONFLICT, description = "The test is not open now, or its exam is not published"),
    ),
)]
async fn join_assignment(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<(StatusCode, Json<Attempt>), StatusCode> {
    let student = login::require(&auth, Role::Student).await?;
    let failed = |error: sqlx::Error| internal_error("join a test", &error);
    if let Some(attempt_id) = attempt_of(&state, id, student.id).await.map_err(failed)? {
        return Ok((StatusCode::OK, Json(Attempt { attempt_id })));
    }
    if let Some(attempt_id) = start_attempt(&state, id, student.id)
        .await
        .map_err(failed)?
    {
        tracing::info!(
            assignment = id,
            student = student.id,
            attempt = attempt_id,
            "test joined"
        );
        return Ok((StatusCode::CREATED, Json(Attempt { attempt_id })));
    }
    // Another request of the student may have joined meanwhile.
    if let Some(attempt_id) = attempt_of(&state, id, student.id).await.map_err(failed)? {
        return Ok((StatusCode::OK, Json(Attempt { attempt_id })));
    }
    let assigned = sqlx::query_scalar!(
        r#"SELECT 1 AS "one!" FROM assignment_students
           WHERE assignment_id = $1 AND student_id = $2"#,
        id,
        student.id
    )
    .fetch_optional(&state.pool)
    .await
    .map_err(failed)?;
    Err(if assigned.is_some() {
        StatusCode::CONFLICT
    } else {
        StatusCode::NOT_FOUND
    })
}

/// The student's attempt at test `id`, when there is one.
async fn attempt_of(state: &AppState, id: i64, student: i64) -> Result<Option<i64>, sqlx::Error> {
    sqlx::query_scalar!(
        "SELECT id FROM exam_attempts WHERE assignment_id = $1 AND student_id = $2",
        id,
        student
    )
    .fetch_optional(&state.pool)
    .await
}

/// Makes the student's attempt at test `id` when the student is in it, it
/// is open and its exam is published; `None` otherwise or when an attempt
/// exists. The test's row is locked, so a teacher's change of its exam
/// waits for the join, or the join sees the change.
async fn start_attempt(
    state: &AppState,
    id: i64,
    student: i64,
) -> Result<Option<i64>, sqlx::Error> {
    sqlx::query_scalar!(
        "WITH target AS (
             SELECT a.id, v.id AS version_id
             FROM assignments a
             JOIN assignment_students s ON s.assignment_id = a.id AND s.student_id = $2
             JOIN exam_versions v ON v.exam_id = a.exam_id AND v.state = 'published'
             WHERE a.id = $1 AND a.opens_at <= now() AND now() < a.closes_at
             FOR SHARE OF a)
         INSERT INTO exam_attempts (assignment_id, student_id, version_id)
         SELECT id, $2, version_id FROM target
         ON CONFLICT (assignment_id, student_id) DO NOTHING
         RETURNING id",
        id,
        student
    )
    .fetch_optional(&state.pool)
    .await
}

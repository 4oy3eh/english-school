//! Student routes: the student's tests and joining one. Joining makes the
//! attempt on the exam's version published at that moment and starts its
//! time; the attempt itself is in `crate::attempts`.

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
    attempts::{
        ledger::{Attempts, times},
        time::Time,
    },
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
    /// It is open and the student may start it.
    Open,
    /// The student started it and the time runs.
    Running,
    /// The time stopped and the teacher gave minutes: they run once the
    /// student presses "Start".
    Waiting,
    /// The student started it and the time stopped for good.
    Finished,
}

impl Standing {
    /// Where a test stands: by the attempt's `time` once started, else by
    /// whether it is `open`.
    const fn of(time: Option<Time>, open: bool) -> Self {
        match time {
            Some(Time::Running { .. }) => Self::Running,
            Some(time) if time.may_resume() => Self::Waiting,
            Some(_) => Self::Finished,
            None if open => Self::Open,
            None => Self::Upcoming,
        }
    }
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
    /// The student's minutes: the test's (as they were at the start, once
    /// started) and the student's extra ones.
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

/// The logged-in student's tests that have not closed, and those closed
/// whose attempt still runs or waits for "Start", the first to open
/// first. A test whose exam is not published shows only once started.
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

/// The tests of `student` that have not closed, or whose attempt runs or
/// waits.
async fn student_assignments(
    state: &AppState,
    student: i64,
) -> Result<Vec<MyAssignment>, db::Error> {
    let mut connection = state.pool.acquire().await?;
    // The level of the version started, else of the published one.
    let rows = sqlx::query!(
        r#"SELECT a.id, a.title, a.exam_id, a.papers, a.minutes, s.extra_minutes,
                  t.id AS "attempt_id?", t.minutes AS "attempt_minutes?",
                  to_char(a.opens_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "opens_at!",
                  to_char(a.closes_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "closes_at!",
                  a.opens_at <= now() AS "open!", a.closes_at <= now() AS "closed!",
                  coalesce(j.level, p.level) AS "level!"
           FROM assignment_students s
           JOIN assignments a ON a.id = s.assignment_id
           LEFT JOIN exam_attempts t ON t.assignment_id = a.id AND t.student_id = s.student_id
           LEFT JOIN exam_versions j ON j.id = t.version_id
           LEFT JOIN exam_versions p ON p.exam_id = a.exam_id AND p.state = 'published'
           WHERE s.student_id = $1 AND (a.closes_at > now() OR t.id IS NOT NULL)
               AND coalesce(j.id, p.id) IS NOT NULL
           ORDER BY a.opens_at, a.id"#,
        student
    )
    .fetch_all(&mut *connection)
    .await?;
    let stored = stored_minutes(&mut connection, None).await?;
    let (times, _) = times(&mut connection, Attempts::OfStudent(student)).await?;
    let no_minutes = BTreeMap::new();
    let mut assignments = Vec::with_capacity(rows.len());
    for row in rows {
        let time = row.attempt_id.and_then(|attempt| times.get(&attempt));
        let standing = Standing::of(time.copied(), row.open);
        if row.closed && matches!(standing, Standing::Finished) {
            continue;
        }
        let level = from_text(&row.level)?;
        let papers = read_papers(&row.papers)?;
        let exam_stored = stored.get(&row.exam_id).unwrap_or(&no_minutes);
        let fixed = row.attempt_minutes.or(row.minutes);
        let extra = u16::try_from(row.extra_minutes).unwrap_or_default();
        assignments.push(MyAssignment {
            id: row.id,
            title: row.title,
            minutes: test_minutes(fixed, level, &papers, exam_stored).saturating_add(extra),
            level,
            papers,
            opens_at: row.opens_at,
            closes_at: row.closes_at,
            standing,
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
    let failed = |error: db::Error| internal_error("join a test", &*error);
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
    .map_err(|error| failed(error.into()))?;
    Err(if assigned.is_some() {
        StatusCode::CONFLICT
    } else {
        StatusCode::NOT_FOUND
    })
}

/// The student's attempt at test `id`, when there is one.
async fn attempt_of(state: &AppState, id: i64, student: i64) -> Result<Option<i64>, db::Error> {
    Ok(sqlx::query_scalar!(
        "SELECT id FROM exam_attempts WHERE assignment_id = $1 AND student_id = $2",
        id,
        student
    )
    .fetch_optional(&state.pool)
    .await?)
}

/// Makes the student's attempt at test `id` when the student is in it, it
/// is open and its exam is published; `None` otherwise or when an attempt
/// exists. The attempt keeps the test's minutes of now. The test's row is
/// locked, so a teacher's change of its exam or minutes waits for the
/// join, or the join sees the change.
async fn start_attempt(state: &AppState, id: i64, student: i64) -> Result<Option<i64>, db::Error> {
    let mut transaction = state.pool.begin().await?;
    let target = sqlx::query!(
        "SELECT a.minutes, a.papers, a.exam_id, v.id AS version_id, v.level
         FROM assignments a
         JOIN assignment_students s ON s.assignment_id = a.id AND s.student_id = $2
         JOIN exam_versions v ON v.exam_id = a.exam_id AND v.state = 'published'
         WHERE a.id = $1 AND a.opens_at <= now() AND now() < a.closes_at
         FOR SHARE OF a",
        id,
        student
    )
    .fetch_optional(&mut *transaction)
    .await?;
    let Some(target) = target else {
        return Ok(None);
    };
    let level = from_text(&target.level)?;
    let papers = read_papers(&target.papers)?;
    let stored = stored_minutes(&mut transaction, Some(target.exam_id)).await?;
    let exam_stored = stored.get(&target.exam_id).cloned().unwrap_or_default();
    let minutes = test_minutes(target.minutes, level, &papers, &exam_stored);
    let minutes = i16::try_from(minutes).unwrap_or(i16::MAX);
    let attempt = sqlx::query_scalar!(
        "INSERT INTO exam_attempts (assignment_id, student_id, version_id, minutes)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (assignment_id, student_id) DO NOTHING
         RETURNING id",
        id,
        student,
        target.version_id,
        minutes
    )
    .fetch_optional(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(attempt)
}

/// A test's minutes: `fixed` when set (the test's, or the attempt's from
/// its start), else the exam's minutes of `papers`.
fn test_minutes(
    fixed: Option<i16>,
    level: Level,
    papers: &[Paper],
    stored: &BTreeMap<Paper, u16>,
) -> u16 {
    fixed
        .and_then(|minutes| u16::try_from(minutes).ok())
        .unwrap_or_else(|| papers_minutes(level, papers, stored))
}

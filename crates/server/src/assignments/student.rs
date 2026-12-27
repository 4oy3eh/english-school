//! Student routes: the student's tests and joining one. Joining makes the
//! attempt on the exam's version published at that moment and starts its
//! time; on site its time runs from the test's start instead. The attempt
//! itself is in `crate::attempts`.

use std::collections::BTreeMap;

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::Serialize;
use sqlx::{PgConnection, Postgres, Transaction};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{TAG, TestKind, internal_error, on_site_over, papers_minutes, read_papers};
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
    /// It opens later; on site, it has not started.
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
    /// In a window or on site.
    kind: TestKind,
    /// In a window: it opens at this time, RFC 3339 in UTC; `null` on site.
    #[schema(format = DateTime)]
    opens_at: Option<String>,
    /// In a window: it closes at this time; `null` on site.
    #[schema(format = DateTime)]
    closes_at: Option<String>,
    /// On site: everyone's time starts at this time; `null` until the
    /// teacher starts it, and in a window.
    #[schema(format = DateTime)]
    starts_at: Option<String>,
    /// Where it stands.
    standing: Standing,
}

/// The logged-in student's tests that have not closed, and those closed
/// whose attempt still runs or waits for "Start", the first to open
/// first. An on-site test closes when the student's time from its start
/// is over. A test whose exam is not published shows only once started.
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

/// A test of a student as it is read, before its minutes and standing.
struct StudentRow {
    id: i64,
    title: String,
    exam_id: i64,
    papers: Vec<String>,
    kind: String,
    extra_minutes: i16,
    attempt_id: Option<i64>,
    /// The attempt's minutes once started; on site before that, those of
    /// the test's first attempt, so a late student ends with the others;
    /// else the test's own, when set.
    fixed_minutes: Option<i16>,
    opens_at: Option<String>,
    closes_at: Option<String>,
    starts_at: Option<String>,
    starts_ms: Option<i64>,
    window_open: bool,
    window_closed: bool,
    level: String,
}

/// The tests of `student` that may show: not closed, on site and not
/// stopped, or with an attempt; with a published version, or the one started.
async fn student_rows(
    connection: &mut PgConnection,
    student: i64,
) -> Result<Vec<StudentRow>, sqlx::Error> {
    // The level of the version started, else of the published one.
    sqlx::query_as!(
        StudentRow,
        r#"SELECT a.id, a.title, a.exam_id, a.papers, a.kind, s.extra_minutes,
                  t.id AS "attempt_id?",
                  coalesce(t.minutes,
                           CASE WHEN a.kind = 'on_site' THEN
                               (SELECT o.minutes FROM exam_attempts o
                                WHERE o.assignment_id = a.id ORDER BY o.id LIMIT 1)
                           END,
                           a.minutes) AS fixed_minutes,
                  to_char(a.opens_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS opens_at,
                  to_char(a.closes_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS closes_at,
                  to_char(a.starts_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS starts_at,
                  (extract(epoch FROM a.starts_at) * 1000)::bigint AS starts_ms,
                  coalesce(a.opens_at <= now(), false) AS "window_open!",
                  coalesce(a.closes_at <= now(), false) AS "window_closed!",
                  coalesce(j.level, p.level) AS "level!"
           FROM assignment_students s
           JOIN assignments a ON a.id = s.assignment_id
           LEFT JOIN exam_attempts t ON t.assignment_id = a.id AND t.student_id = s.student_id
                                     AND t.replaced_at IS NULL
           LEFT JOIN exam_versions j ON j.id = t.version_id
           LEFT JOIN exam_versions p ON p.exam_id = a.exam_id AND p.state = 'published'
           WHERE s.student_id = $1
               AND (a.closes_at > now() OR a.kind = 'on_site' OR t.id IS NOT NULL)
               AND (a.stopped_at IS NULL OR t.id IS NOT NULL)
               AND coalesce(j.id, p.id) IS NOT NULL
           ORDER BY coalesce(a.opens_at, a.starts_at) NULLS LAST, a.id"#,
        student
    )
    .fetch_all(connection)
    .await
}

/// Whether a test is open and whether it closed at `now_ms`: by its window,
/// or on site by its start and the student's `minutes`. An on-site test
/// with no start is neither.
const fn open_and_closed(
    row: &StudentRow,
    kind: TestKind,
    minutes: u16,
    now_ms: i64,
) -> (bool, bool) {
    match (kind, row.starts_ms) {
        (TestKind::Window, _) => (row.window_open, row.window_closed),
        (TestKind::OnSite, Some(starts_ms)) => (
            starts_ms <= now_ms,
            on_site_over(starts_ms, minutes, now_ms),
        ),
        (TestKind::OnSite, None) => (false, false),
    }
}

/// The tests of `student` that have not closed, or whose attempt runs or
/// waits.
async fn student_assignments(
    state: &AppState,
    student: i64,
) -> Result<Vec<MyAssignment>, db::Error> {
    let mut connection = state.pool.acquire().await?;
    let rows = student_rows(&mut connection, student).await?;
    let stored = stored_minutes(&mut connection, None).await?;
    let (times, now_ms) = times(&mut connection, Attempts::OfStudent(student)).await?;
    let no_minutes = BTreeMap::new();
    let mut assignments = Vec::with_capacity(rows.len());
    for row in rows {
        let time = row
            .attempt_id
            .and_then(|attempt| times.get(&attempt))
            .copied();
        let level = from_text(&row.level)?;
        let papers = read_papers(&row.papers)?;
        let kind = from_text(&row.kind)?;
        let exam_stored = stored.get(&row.exam_id).unwrap_or(&no_minutes);
        let extra = u16::try_from(row.extra_minutes).unwrap_or_default();
        let minutes =
            test_minutes(row.fixed_minutes, level, &papers, exam_stored).saturating_add(extra);
        let (open, closed) = open_and_closed(&row, kind, minutes, now_ms);
        let standing = Standing::of(time, open);
        if closed && matches!(standing, Standing::Open | Standing::Finished) {
            continue;
        }
        assignments.push(MyAssignment {
            id: row.id,
            title: row.title,
            level,
            papers,
            minutes,
            kind,
            opens_at: row.opens_at,
            closes_at: row.closes_at,
            starts_at: row.starts_at,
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
        (status = CONFLICT, description = "The test is not open now (on site: not started, stopped, or the student's time from its start is over; or its mock exam is being checked together), or its exam is not published"),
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
    // A mock exam checked together showed its keys: no new attempt after.
    if (state.lessons.of_test(id)).is_some_and(|room| room.has_checked()) {
        return Err(StatusCode::CONFLICT);
    }
    if let Some(attempt_id) = start_attempt(&state, id, student.id)
        .await
        .map_err(failed)?
    {
        state.lessons.test_changed(id);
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
        "SELECT id FROM exam_attempts
         WHERE assignment_id = $1 AND student_id = $2 AND replaced_at IS NULL",
        id,
        student
    )
    .fetch_optional(&state.pool)
    .await?)
}

/// What joining needs of a test the student may join now.
struct JoinTarget {
    /// The test's minutes when set; on site, those of its first attempt.
    minutes: Option<i16>,
    /// The papers sat.
    papers: Vec<String>,
    /// The exam.
    exam_id: i64,
    /// Its published version, which the attempt is sat on.
    version_id: i64,
    /// Its level.
    level: String,
    /// The student's extra minutes.
    extra_minutes: i16,
    /// On site: the start, in milliseconds since the epoch.
    starts_ms: Option<i64>,
    /// The transaction's moment, in milliseconds since the epoch.
    now_ms: i64,
}

/// Test `id` when `student` is in it, it is open (its window, or on site
/// its start passed and the teacher has not stopped it) and its exam is published; its row stays locked for
/// a share until the transaction ends.
async fn join_target(
    transaction: &mut Transaction<'_, Postgres>,
    id: i64,
    student: i64,
) -> Result<Option<JoinTarget>, sqlx::Error> {
    sqlx::query_as!(
        JoinTarget,
        r#"SELECT coalesce(CASE WHEN a.kind = 'on_site' THEN
                               (SELECT o.minutes FROM exam_attempts o
                                WHERE o.assignment_id = a.id ORDER BY o.id LIMIT 1)
                           END,
                           a.minutes) AS minutes,
                  a.papers, a.exam_id, v.id AS version_id, v.level, s.extra_minutes,
                  (extract(epoch FROM a.starts_at) * 1000)::bigint AS starts_ms,
                  (extract(epoch FROM now()) * 1000)::bigint AS "now_ms!"
           FROM assignments a
           JOIN assignment_students s ON s.assignment_id = a.id AND s.student_id = $2
           JOIN exam_versions v ON v.exam_id = a.exam_id AND v.state = 'published'
           WHERE a.id = $1
               AND ((a.kind = 'window' AND a.opens_at <= now() AND now() < a.closes_at)
                    OR (a.kind = 'on_site' AND a.starts_at <= now() AND a.stopped_at IS NULL))
           FOR SHARE OF a"#,
        id,
        student
    )
    .fetch_optional(&mut **transaction)
    .await
}

/// Makes the student's attempt at test `id` when the student is in it, it
/// is open and its exam is published; `None` otherwise, when an on-site
/// test is over for the student, or when an attempt exists. The attempt
/// keeps the test's minutes of now, and on site its time runs from the
/// test's start. The test's row is locked, so a teacher's change of its
/// exam or minutes waits for the join, or the join sees the change.
async fn start_attempt(state: &AppState, id: i64, student: i64) -> Result<Option<i64>, db::Error> {
    let mut transaction = state.pool.begin().await?;
    let Some(target) = join_target(&mut transaction, id, student).await? else {
        return Ok(None);
    };
    let level = from_text(&target.level)?;
    let papers = read_papers(&target.papers)?;
    let stored = stored_minutes(&mut transaction, Some(target.exam_id)).await?;
    let exam_stored = stored.get(&target.exam_id).cloned().unwrap_or_default();
    let minutes = test_minutes(target.minutes, level, &papers, &exam_stored);
    let extra = u16::try_from(target.extra_minutes).unwrap_or_default();
    let over = (target.starts_ms).is_some_and(|starts_ms| {
        on_site_over(starts_ms, minutes.saturating_add(extra), target.now_ms)
    });
    if over {
        return Ok(None);
    }
    let minutes = i16::try_from(minutes).unwrap_or(i16::MAX);
    let attempt = sqlx::query_scalar!(
        "INSERT INTO exam_attempts (assignment_id, student_id, version_id, minutes, started_at)
         SELECT $1, $2, $3, $4, coalesce(a.starts_at, now()) FROM assignments a WHERE a.id = $1
         ON CONFLICT (assignment_id, student_id) WHERE replaced_at IS NULL DO NOTHING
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

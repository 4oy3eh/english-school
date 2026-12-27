//! Teacher routes that read: every test with its students, and the exams a
//! test may use.

use std::collections::{BTreeMap, HashMap};

use axum::{Json, extract::State, http::StatusCode};
use serde::Serialize;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use sqlx::PgConnection;

use super::{TAG, TestKind, internal_error, papers_minutes, published_exams, read_papers};
use crate::{
    AppState,
    attempts::{
        ledger::{Attempts, times},
        time::{AttemptTime, Time},
    },
    auth::{AuthSession, Role},
    db,
    exams::{
        content::{Level, from_text},
        exam::stored_minutes,
        papers::{Paper, PaperMinutes, with_minutes},
    },
    login,
};

/// The teacher's reading routes with their OpenAPI operations.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_assignments))
        .routes(routes!(list_exam_options))
}

/// A test: an exam given to students in a window of time or on site.
#[derive(Serialize, ToSchema)]
struct Assignment {
    /// Test id.
    id: i64,
    /// Its title, such as "A2 Key for group 1".
    title: String,
    /// The exam it uses.
    exam_id: i64,
    /// The exam's title: of its published version, else of its newest one.
    exam_title: String,
    /// The exam's level, from the same version.
    level: Level,
    /// Whether the exam is published; students join only then.
    exam_published: bool,
    /// The papers sat, in Cambridge order.
    papers: Vec<Paper>,
    /// The whole test's minutes when the teacher set them; `null`: the
    /// exam's minutes of the papers (`exam_minutes`).
    minutes: Option<u16>,
    /// The exam's minutes of the papers together.
    exam_minutes: u16,
    /// In a window or on site.
    kind: TestKind,
    /// In a window: students join from this time, RFC 3339 in UTC; `null`
    /// on site.
    #[schema(format = DateTime)]
    opens_at: Option<String>,
    /// In a window: until before this time, RFC 3339 in UTC; `null` on
    /// site.
    #[schema(format = DateTime)]
    closes_at: Option<String>,
    /// On site: when everyone's time starts, RFC 3339 in UTC; `null` until
    /// the teacher's "Start now", and in a window.
    #[schema(format = DateTime)]
    starts_at: Option<String>,
    /// In a window: the students' link, its path without the leading
    /// slash (`winter-2026/a2-0900-green-apple`); `null` on site.
    link: Option<String>,
    /// In a window: the link's readable name (`a2-0900`); `null` on site.
    link_name: Option<String>,
    /// Its students, by username.
    students: Vec<AssignedStudent>,
}

/// A student of a test.
#[derive(Serialize, ToSchema)]
struct AssignedStudent {
    /// The student's id.
    student_id: i64,
    /// Minutes the student gets on top of the test's.
    extra_minutes: u16,
    /// The student's attempt's time once started (such a student stays in
    /// the test); `null` before.
    attempt: Option<AttemptTime>,
    /// The work is marked at its time's last stop and writing, colouring
    /// or drawing that counts waits for the teacher's marks.
    waits_for_marks: bool,
}

/// Every test, the latest to open or start first; on-site tests waiting
/// for "Start now" before them.
#[utoipa::path(
    get,
    path = "/api/assignments",
    tag = TAG,
    responses(
        (status = OK, description = "All tests", body = Vec<Assignment>),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
    ),
)]
async fn list_assignments(
    auth: AuthSession,
    State(state): State<AppState>,
) -> Result<Json<Vec<Assignment>>, StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    all_assignments(&state)
        .await
        .map(Json)
        .map_err(|error| internal_error("list tests", &*error))
}

/// Every test with its students and minutes.
async fn all_assignments(state: &AppState) -> Result<Vec<Assignment>, db::Error> {
    let mut connection = state.pool.acquire().await?;
    let rows = sqlx::query!(
        r#"SELECT a.id, a.title, a.exam_id, a.papers, a.minutes, a.kind, a.link, a.link_name,
                  to_char(a.opens_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS opens_at,
                  to_char(a.closes_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS closes_at,
                  to_char(a.starts_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS starts_at,
                  v.title AS "exam_title!", v.level AS "level!",
                  EXISTS (SELECT 1 FROM exam_versions p
                          WHERE p.exam_id = a.exam_id AND p.state = 'published') AS "exam_published!"
           FROM assignments a
           CROSS JOIN LATERAL (
               SELECT title, level FROM exam_versions WHERE exam_id = a.exam_id
               ORDER BY state = 'published' DESC, number DESC LIMIT 1) v
           ORDER BY coalesce(a.opens_at, a.starts_at) DESC NULLS FIRST, a.id DESC"#
    )
    .fetch_all(&mut *connection)
    .await?;
    let mut students = assigned_students(&mut connection).await?;
    let stored = stored_minutes(&mut connection, None).await?;
    let no_minutes = BTreeMap::new();
    let mut assignments = Vec::with_capacity(rows.len());
    for row in rows {
        let level = from_text(&row.level)?;
        let papers = read_papers(&row.papers)?;
        let exam_stored = stored.get(&row.exam_id).unwrap_or(&no_minutes);
        assignments.push(Assignment {
            id: row.id,
            title: row.title,
            exam_id: row.exam_id,
            exam_title: row.exam_title,
            level,
            exam_published: row.exam_published,
            exam_minutes: papers_minutes(level, &papers, exam_stored),
            papers,
            minutes: row.minutes.and_then(|minutes| u16::try_from(minutes).ok()),
            kind: from_text(&row.kind)?,
            opens_at: row.opens_at,
            closes_at: row.closes_at,
            starts_at: row.starts_at,
            link: row.link,
            link_name: row.link_name,
            students: students.remove(&row.id).unwrap_or_default(),
        });
    }
    Ok(assignments)
}

/// The students of every test, by test, each list by username, with the
/// time of their attempts.
async fn assigned_students(
    connection: &mut PgConnection,
) -> Result<HashMap<i64, Vec<AssignedStudent>>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT s.assignment_id, s.student_id, s.extra_minutes, t.id AS "attempt_id?",
                  g.stopped_ms AS "graded_ms?",
                  EXISTS (SELECT 1 FROM attempt_marks m
                          WHERE m.attempt_id = t.id AND m.awarded IS NULL
                            AND (m.choice IS NULL OR m.choice = 'counts')) AS "unmarked!"
           FROM assignment_students s
           JOIN users u ON u.id = s.student_id
           LEFT JOIN exam_attempts t
               ON t.assignment_id = s.assignment_id AND t.student_id = s.student_id
                   AND t.replaced_at IS NULL
           LEFT JOIN attempt_gradings g ON g.attempt_id = t.id
           ORDER BY lower(u.username)"#
    )
    .fetch_all(&mut *connection)
    .await?;
    let (times, now_ms) = times(connection, Attempts::All).await?;
    let mut by_assignment: HashMap<i64, Vec<AssignedStudent>> = HashMap::new();
    for row in rows {
        let time = row.attempt_id.and_then(|attempt| times.get(&attempt));
        let marked =
            matches!(time, Some(Time::Stopped { at_ms, .. }) if Some(*at_ms) == row.graded_ms);
        by_assignment
            .entry(row.assignment_id)
            .or_default()
            .push(AssignedStudent {
                student_id: row.student_id,
                extra_minutes: u16::try_from(row.extra_minutes).unwrap_or_default(),
                attempt: time.map(|time| AttemptTime::new(*time, now_ms)),
                waits_for_marks: marked && row.unmarked,
            });
    }
    Ok(by_assignment)
}

/// An exam a test may use: a published one, as published.
#[derive(Serialize, ToSchema)]
struct ExamOption {
    /// Exam id.
    id: i64,
    /// Title of the published version.
    title: String,
    /// Its level.
    level: Level,
    /// The year of the paper, when known.
    year: Option<i16>,
    /// Its papers with the exam's minutes, in Cambridge order.
    papers: Vec<PaperMinutes>,
}

/// The published exams, by title: the exams a test may use.
#[utoipa::path(
    get,
    path = "/api/assignments/exams",
    tag = TAG,
    responses(
        (status = OK, description = "The published exams", body = Vec<ExamOption>),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
    ),
)]
async fn list_exam_options(
    auth: AuthSession,
    State(state): State<AppState>,
) -> Result<Json<Vec<ExamOption>>, StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    exam_options(&state)
        .await
        .map(Json)
        .map_err(|error| internal_error("list the exams for tests", &*error))
}

/// The published exams with the minutes of their papers.
async fn exam_options(state: &AppState) -> Result<Vec<ExamOption>, db::Error> {
    let mut connection = state.pool.acquire().await?;
    let exams = published_exams(&mut connection, None).await?;
    let stored = stored_minutes(&mut connection, None).await?;
    let no_minutes = BTreeMap::new();
    Ok(exams
        .into_iter()
        .map(|exam| ExamOption {
            id: exam.exam_id,
            papers: with_minutes(
                exam.level,
                &exam.papers,
                stored.get(&exam.exam_id).unwrap_or(&no_minutes),
            ),
            title: exam.title,
            level: exam.level,
            year: exam.year,
        })
        .collect())
}

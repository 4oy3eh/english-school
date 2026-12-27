//! The results of a test for the teacher: a row per student with where the
//! work stands and its marks, by skill. The CSV (`csv.rs`) has the same
//! rows.

use std::collections::HashMap;

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::Serialize;
use sqlx::PgConnection;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{TAG, internal_error, job};
use crate::{
    AppState,
    attempts::{
        ledger::{Attempts, times},
        time::{AttemptTime, Time, rfc3339},
    },
    auth::{AuthSession, Role},
    db,
    exams::content::{ReportedSkill, from_text},
    integrity::{
        read::strongest_flags,
        reviews::{Confidence, strongest_of_test},
        rules::Severity,
    },
    login,
};

/// Where a student's work at a test stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum WorkState {
    /// The student has not started.
    NotStarted,
    /// The time runs, or it stopped a moment ago and the marks are coming.
    Answering,
    /// Marked by the key; writing, colouring or drawing wait for the
    /// teacher's marks.
    Waiting,
    /// Every item that counts has its marks.
    Marked,
}

/// The route of a test's results with its OpenAPI operation.
pub(super) fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(list_results))
}

/// The marks of one skill.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct SkillMarks {
    /// The skill the marks are reported under.
    pub skill: ReportedSkill,
    /// Marks given; the items waiting for the teacher add nothing yet.
    pub awarded: f64,
    /// Marks of the items that count.
    pub max: f64,
    /// How many of its items wait for the teacher's marks.
    pub waiting: u32,
}

/// A student of a test and their work.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct StudentResult {
    /// The student's id.
    pub student_id: i64,
    /// Their username.
    pub username: String,
    /// Where the work stands.
    pub state: WorkState,
    /// The attempt's time once started.
    pub attempt: Option<AttemptTime>,
    /// When the time stopped (handed in or run out), RFC 3339 in UTC.
    #[schema(format = DateTime)]
    pub stopped_at: Option<String>,
    /// Marks by skill, in exam order; empty until marked.
    pub skills: Vec<SkillMarks>,
    /// Items that count and wait for the teacher's marks.
    pub waiting: u32,
    /// The strongest flag of the student's behaviour, if any; it never
    /// changes the marks.
    pub flag: Option<Severity>,
    /// The strongest flag of Claude Code's integrity review, if any; it
    /// never changes the marks either.
    pub claude_flag: Option<Confidence>,
}

impl StudentResult {
    /// Marks given and the maximum, over every skill; `None` until marked.
    #[must_use]
    pub fn total(&self) -> Option<(f64, f64)> {
        (!self.skills.is_empty()).then(|| {
            (self.skills.iter()).fold((0.0, 0.0), |(awarded, max), skill| {
                (awarded + skill.awarded, max + skill.max)
            })
        })
    }
}

/// The results of test `id`: every student, by username.
#[utoipa::path(
    get,
    path = "/api/assignments/{id}/results",
    tag = TAG,
    params(("id" = i64, Path, description = "Test id")),
    responses(
        (status = OK, description = "Every student of the test", body = Vec<StudentResult>),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such test"),
    ),
)]
async fn list_results(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Vec<StudentResult>>, StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    test_results(&state, id)
        .await
        .map_err(|error| internal_error("list results", &*error))?
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}

/// The results of test `id` once every attempt that is due was graded;
/// `None` when there is no such test.
///
/// # Errors
///
/// Fails when the database fails or a stored exam does not read.
pub async fn test_results(
    state: &AppState,
    id: i64,
) -> Result<Option<Vec<StudentResult>>, db::Error> {
    // The sweep runs every minute; a teacher looking right after a time-up
    // gets the marks now.
    job::sweep(&state.pool).await?;
    let mut connection = state.pool.acquire().await?;
    let exists = sqlx::query_scalar!("SELECT 1 AS one FROM assignments WHERE id = $1", id)
        .fetch_optional(&mut *connection)
        .await?;
    if exists.is_none() {
        return Ok(None);
    }
    let students = sqlx::query!(
        r#"SELECT s.student_id, u.username, t.id AS "attempt_id?", g.stopped_ms AS "graded_ms?"
           FROM assignment_students s
           JOIN users u ON u.id = s.student_id
           LEFT JOIN exam_attempts t ON t.assignment_id = s.assignment_id
               AND t.student_id = s.student_id AND t.replaced_at IS NULL
           LEFT JOIN attempt_gradings g ON g.attempt_id = t.id
           WHERE s.assignment_id = $1
           ORDER BY lower(u.username)"#,
        id
    )
    .fetch_all(&mut *connection)
    .await?;
    let mut marks = skill_marks(&mut connection, id).await?;
    let (times, now_ms) = times(&mut connection, Attempts::All).await?;
    let flags = strongest_flags(&mut connection, id).await?;
    let claude = strongest_of_test(&mut connection, id).await?;
    let results = (students.into_iter())
        .map(|row| {
            let time = row
                .attempt_id
                .and_then(|attempt| times.get(&attempt).copied());
            let marks = (row.attempt_id)
                .and_then(|attempt| marks.remove(&attempt))
                .unwrap_or_default();
            let student = (row.student_id, row.username);
            let attempt = row.attempt_id;
            StudentResult {
                flag: attempt.and_then(|attempt| flags.get(&attempt).copied()),
                claude_flag: attempt.and_then(|attempt| claude.get(&attempt).copied()),
                ..result_of(
                    student,
                    time.map(|time| (time, now_ms)),
                    row.graded_ms,
                    marks,
                )
            }
        })
        .collect();
    Ok(Some(results))
}

/// The result of `student` (id and username) whose attempt's time is
/// `time` (and the clock it was read at), graded at the stop `graded_ms`,
/// with `marks` by skill and how many wait.
fn result_of(
    student: (i64, String),
    time: Option<(Time, i64)>,
    graded_ms: Option<i64>,
    (skills, waiting): (Vec<SkillMarks>, u32),
) -> StudentResult {
    let stopped_ms = match time {
        Some((Time::Stopped { at_ms, .. }, _)) => Some(at_ms),
        Some((Time::Running { .. }, _)) | None => None,
    };
    let marked = stopped_ms.is_some() && stopped_ms == graded_ms;
    let state = match (time, marked) {
        (None, _) => WorkState::NotStarted,
        (Some(_), false) => WorkState::Answering,
        (Some(_), true) if waiting > 0 => WorkState::Waiting,
        (Some(_), true) => WorkState::Marked,
    };
    StudentResult {
        student_id: student.0,
        username: student.1,
        state,
        attempt: time.map(|(time, now_ms)| AttemptTime::new(time, now_ms)),
        stopped_at: stopped_ms.map(rfc3339),
        skills: if marked { skills } else { Vec::new() },
        waiting: if marked { waiting } else { 0 },
        flag: None,
        claude_flag: None,
    }
}

/// The marks that count of every attempt of test `id`, by attempt: by
/// skill in exam order, and how many items wait for the teacher.
async fn skill_marks(
    connection: &mut PgConnection,
    id: i64,
) -> Result<HashMap<i64, (Vec<SkillMarks>, u32)>, db::Error> {
    let rows = sqlx::query!(
        r#"SELECT m.attempt_id, COALESCE(s.reported_skill, s.skill) AS "skill!",
                  COALESCE(sum(m.awarded), 0) AS "awarded!", sum(m.max_marks) AS "max!",
                  count(*) FILTER (WHERE m.awarded IS NULL) AS "waiting!"
           FROM attempt_marks m
           JOIN exam_attempts t ON t.id = m.attempt_id
           JOIN exam_items i ON i.id = m.item_id
           JOIN exam_sections s ON s.id = i.section_id
           WHERE t.assignment_id = $1 AND t.replaced_at IS NULL
             AND (m.choice IS NULL OR m.choice = 'counts')
           GROUP BY m.attempt_id, COALESCE(s.reported_skill, s.skill)
           ORDER BY m.attempt_id, min(s.position)"#,
        id
    )
    .fetch_all(connection)
    .await?;
    let mut by_attempt: HashMap<i64, (Vec<SkillMarks>, u32)> = HashMap::new();
    for row in rows {
        let entry = by_attempt.entry(row.attempt_id).or_default();
        let waiting = u32::try_from(row.waiting).unwrap_or(u32::MAX);
        entry.0.push(SkillMarks {
            skill: from_text(&row.skill)?,
            awarded: row.awarded,
            max: row.max,
            waiting,
        });
        entry.1 += waiting;
    }
    Ok(by_attempt)
}

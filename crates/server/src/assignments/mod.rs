//! Tests (step 3.1b): an exam from the bank given to chosen students in a
//! window of time, and the students joining it. The exam is the template
//! ("A2 Key 2016"); a test is one sitting of it ("A2 Key for group 1"), so
//! one exam may have many tests. The interface says "test"; the code says
//! "assignment", apart from the tests of the code.
//!
//! - `teacher`: the tests as the teacher lists them, and the exams a test
//!   may use (the published ones);
//! - `save`: creating, changing and deleting a test;
//! - `student`: the student's tests and joining one, which makes an attempt
//!   on the exam's published version. The timer is step 3.2.

mod save;
mod student;
mod teacher;

use std::collections::BTreeMap;

use axum::http::StatusCode;
use sqlx::PgConnection;
use utoipa_axum::router::OpenApiRouter;

use crate::{
    AppState, db,
    exams::{
        content::{Level, Skill, from_text},
        papers::{Paper, papers_of, with_minutes},
    },
};

/// Tag of the test operations in the OpenAPI document.
const TAG: &str = "assignments";

/// The routes of tests with their OpenAPI operations; they need the login
/// layer around the router.
#[must_use]
pub fn routes() -> OpenApiRouter<AppState> {
    teacher::routes()
        .merge(save::routes())
        .merge(student::routes())
}

/// The published version of an exam: what a test of it is sat on.
struct PublishedExam {
    /// The exam's id.
    exam_id: i64,
    /// Title of the published version.
    title: String,
    /// Its level.
    level: Level,
    /// The year of the paper, when known.
    year: Option<i16>,
    /// Its papers, in the order they first appear.
    papers: Vec<Paper>,
}

/// The published version of every exam, by title, or only of exam `id`.
async fn published_exams(
    connection: &mut PgConnection,
    id: Option<i64>,
) -> Result<Vec<PublishedExam>, db::Error> {
    let rows = sqlx::query!(
        r#"SELECT v.exam_id, v.title, v.level, v.year,
                  (SELECT array_agg(skill ORDER BY position) FROM exam_sections
                   WHERE version_id = v.id) AS skills
           FROM exam_versions v
           WHERE v.state = 'published' AND ($1::bigint IS NULL OR v.exam_id = $1)
           ORDER BY lower(v.title), v.exam_id"#,
        id
    )
    .fetch_all(connection)
    .await?;
    let mut exams = Vec::with_capacity(rows.len());
    for row in rows {
        let level = from_text(&row.level)?;
        let skills = (row.skills.unwrap_or_default().iter())
            .map(|skill| from_text::<Skill>(skill))
            .collect::<Result<Vec<_>, _>>()?;
        exams.push(PublishedExam {
            exam_id: row.exam_id,
            title: row.title,
            level,
            year: row.year,
            papers: papers_of(level, skills),
        });
    }
    Ok(exams)
}

/// Papers stored as their serde names, read back.
fn read_papers(papers: &[String]) -> Result<Vec<Paper>, serde_json::Error> {
    papers.iter().map(|paper| from_text(paper)).collect()
}

/// The minutes of `papers` of an exam at `level` together: the exam's
/// `stored` minutes of each, else the official ones.
fn papers_minutes(level: Level, papers: &[Paper], stored: &BTreeMap<Paper, u16>) -> u16 {
    with_minutes(level, papers, stored)
        .iter()
        .map(|paper| paper.minutes)
        .fold(0, u16::saturating_add)
}

/// Logs a failed call of `operation` and answers `500`.
fn internal_error(operation: &str, error: &dyn std::fmt::Display) -> StatusCode {
    tracing::error!(%error, operation, "assignments: request failed");
    StatusCode::INTERNAL_SERVER_ERROR
}

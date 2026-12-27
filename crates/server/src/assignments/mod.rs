//! Tests (step 3.1b): an exam from the bank given to chosen students, in a
//! window of time or on site (step 5.1a), and the students joining it. The
//! exam is the template ("A2 Key 2016"); a test is one sitting of it ("A2
//! Key for group 1"), so one exam may have many tests. The interface says "test"; the code says
//! "assignment", apart from the tests of the code.
//!
//! - `teacher`: the tests as the teacher lists them, and the exams a test
//!   may use (the published ones);
//! - `save`: creating, changing and deleting a test;
//! - `start`: the teacher's "Start now" of an on-site test;
//! - `link`: a test's link (`winter-2026/a2-0900-green-apple`), readable
//!   but not guessable, and the teacher's "New link";
//! - `pick`: a test's list of names, found by its link, where a student
//!   takes their name with a new password (step 5.1i);
//! - `student`: the student's tests and joining one, which makes an attempt
//!   on the exam's published version. The timer is step 3.2.

mod link;
mod pick;
mod save;
mod start;
mod student;
mod teacher;

use std::collections::BTreeMap;

use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;

pub use link::{give_missing_links, readable_name, season};
pub use save::{NewTest, Saved, Window, create_in, create_on_site, set_window_in};
pub use start::start_in;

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
        .merge(start::routes())
        .merge(student::routes())
        .merge(pick::routes())
        .merge(link::routes())
}

/// How a test is sat (owner, 2026-12-24).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
enum TestKind {
    /// Open for a span of time, such as a whole day: each student starts
    /// when they like and gets the full minutes.
    #[default]
    Window,
    /// Everyone at once: every attempt's time runs from the test's start,
    /// so a student who comes late has less time.
    OnSite,
}

/// A minute in milliseconds.
const MINUTE_MS: i64 = 60_000;

/// Whether an on-site test that started at `starts_ms` is over at `now_ms`
/// for a student with `minutes` in all: no time is left to join it.
const fn on_site_over(starts_ms: i64, minutes: u16, now_ms: i64) -> bool {
    starts_ms.saturating_add((minutes as i64).saturating_mul(MINUTE_MS)) <= now_ms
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

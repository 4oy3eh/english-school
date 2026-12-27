//! `inbox`: what waits across the recent tests, the first call of a
//! session. A test is recent when one of its students started or was
//! graded within `since_hours`; each of its students whose work asks
//! something now (see [`PipelineRow::in_inbox`]) is listed, and the parts
//! students finished that Claude has not reviewed for cheating
//! (`integrity::timeline::finished`), and your key proposals waiting for
//! the teacher. Then the explanation drafts and the open lessons.

use rmcp::Json;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;

use super::{
    pipeline::{PipelineRow, test_rows},
    shared::{ToolResult, app_address, failed, fence_id, fenced, local_time, test_link, work_link},
};
use crate::{
    AppState, db,
    integrity::timeline::load::{Unreviewed, unreviewed_parts},
    lessons::messages::AnswerMode,
    results::proposals::proposals_of,
};

/// How far back `inbox` looks when not told: a week.
const DEFAULT_HOURS: u32 = 7 * 24;

/// The longest look back: 90 days.
const MAX_HOURS: u32 = 90 * 24;

/// The input of `inbox`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct Params {
    /// Look at the tests with a start or a grading within this many hours
    /// (default a week, at most 90 days).
    pub since_hours: Option<u32>,
}

/// The answer of `inbox`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Answer {
    /// The recent tests with works handed in and not checked to the end,
    /// flagged, or with parts to review.
    pub tests: Vec<TestInbox>,
    /// Explanation drafts of the AI.
    pub explanations: Explanations,
    /// The live lessons open now; `lesson_status` tells more.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lessons: Vec<LessonBrief>,
}

/// A recent test and its students whose work waits for something.
#[derive(Debug, Serialize, JsonSchema)]
pub struct TestInbox {
    /// The test's id.
    pub test_id: i64,
    /// Its title.
    pub title: String,
    /// The teacher's page of its results.
    pub link: String,
    /// The students, as `pipeline_status` gives them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub students: Vec<PipelineRow>,
    /// The parts students finished (moved on after answering, or handed
    /// in) that you have not reviewed: no review of the part, and no
    /// review of the whole attempt since. `behaviour_timeline` with the
    /// part gives its numbers; `flag_student` records the review.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub parts_to_review: Vec<PartToReview>,
    /// Your key proposals waiting for the teacher on the test's results.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub key_proposals: Vec<WaitingProposal>,
    /// The id in the `<student-text-ID>` tags around the proposed answers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fence: Option<String>,
}

/// A key proposal waiting for the teacher.
#[derive(Debug, Serialize, JsonSchema)]
pub struct WaitingProposal {
    /// The proposal's id.
    pub proposal_id: i64,
    /// The gap.
    pub item_id: i64,
    /// The answer proposed, fenced.
    pub answer: String,
}

/// A part finished and not reviewed.
#[derive(Debug, Serialize, JsonSchema)]
pub struct PartToReview {
    /// The student's id.
    pub student_id: i64,
    /// The username.
    pub username: String,
    /// The part's id (`part` of `behaviour_timeline` and `flag_student`).
    pub part_id: i64,
    /// Its title.
    pub part: String,
    /// When it was finished, local.
    pub finished_at: String,
    /// The teacher's page of the work.
    pub link: String,
}

/// Explanation drafts (the teacher's Explanations page).
#[derive(Debug, Serialize, JsonSchema)]
pub struct Explanations {
    /// Drafts written and not yet marked by the teacher.
    pub to_review: i64,
    /// Drafts every AI provider failed, not drafted again since.
    pub failed: i64,
}

/// An open lesson.
#[derive(Debug, Serialize, JsonSchema)]
pub struct LessonBrief {
    /// The lesson's id.
    pub lesson_id: i64,
    /// The exam it runs.
    pub exam: String,
    /// `together` or `mock_exam`.
    pub mode: &'static str,
}

/// What waits now.
pub async fn run(state: &AppState, params: Params) -> ToolResult<Answer> {
    let hours = params.since_hours.unwrap_or(DEFAULT_HOURS);
    if hours == 0 || hours > MAX_HOURS {
        return Err(format!(
            "since_hours is 1 to {MAX_HOURS}, or left out for a week"
        ));
    }
    let fence = fence_id()?;
    let tests =
        (tests(state, hours, &fence).await).map_err(|error| failed("read the inbox", &*error))?;
    let mut connection = (state.pool.acquire().await).map_err(|e| failed("read the inbox", &e))?;
    let explanations = (explanations(&mut connection).await)
        .map_err(|error| failed("count the explanation drafts", &error))?;
    let lessons = (state.lessons.all().iter())
        .map(|room| LessonBrief {
            lesson_id: room.id,
            exam: room.exam.title.clone(),
            mode: mode_name(room.answer_mode),
        })
        .collect();
    Ok(Json(Answer {
        tests,
        explanations,
        lessons,
    }))
}

/// The name of a room's `mode` in the answers.
#[must_use]
pub fn mode_name(mode: AnswerMode) -> &'static str {
    match mode {
        AnswerMode::Shared => "together",
        AnswerMode::Individual => "mock_exam",
    }
}

/// The tests with a start or a grading within `hours`, newest first, each
/// with its students who need something; tests where nobody does are left
/// out.
async fn tests(state: &AppState, hours: u32, fence: &str) -> Result<Vec<TestInbox>, db::Error> {
    let mut connection = state.pool.acquire().await?;
    let recent = sqlx::query!(
        r#"SELECT a.id, a.title FROM assignments a
           WHERE EXISTS (
               SELECT 1 FROM exam_attempts t
               LEFT JOIN attempt_gradings g ON g.attempt_id = t.id
               WHERE t.assignment_id = a.id AND t.replaced_at IS NULL
                 AND (t.started_at >= now() - make_interval(hours => $1)
                      OR g.graded_at >= now() - make_interval(hours => $1)))
           ORDER BY a.id DESC"#,
        i32::try_from(hours).unwrap_or(i32::MAX)
    )
    .fetch_all(&mut *connection)
    .await?;
    drop(connection);
    let app = app_address(state);
    let mut tests = Vec::new();
    for test in recent {
        let students: Vec<PipelineRow> = (test_rows(state, test.id).await?.into_iter())
            .filter(|(row, flags)| row.in_inbox(flags))
            .map(|(row, _)| row)
            .collect();
        let mut connection = state.pool.acquire().await?;
        let parts = unreviewed_parts(&mut connection, test.id).await?;
        let parts_to_review = (parts.into_iter())
            .map(|part| to_review(&app, test.id, part))
            .collect::<Vec<_>>();
        let key_proposals = waiting_proposals(&mut connection, test.id, fence).await?;
        if !students.is_empty() || !parts_to_review.is_empty() || !key_proposals.is_empty() {
            tests.push(TestInbox {
                link: test_link(&app, test.id),
                test_id: test.id,
                title: test.title,
                students,
                parts_to_review,
                fence: (!key_proposals.is_empty()).then(|| fence.to_owned()),
                key_proposals,
            });
        }
    }
    Ok(tests)
}

/// The key proposals of test `test` waiting for the teacher, their answers
/// fenced with `fence`.
async fn waiting_proposals(
    connection: &mut PgConnection,
    test: i64,
    fence: &str,
) -> Result<Vec<WaitingProposal>, sqlx::Error> {
    Ok((proposals_of(connection, test).await?.into_iter())
        .filter(|proposal| proposal.status == "waiting")
        .map(|proposal| WaitingProposal {
            proposal_id: proposal.id,
            item_id: proposal.item_id,
            answer: fenced(fence, &proposal.answer),
        })
        .collect())
}

/// A part of test `test` to review, as the answer shows it.
fn to_review(app: &str, test: i64, part: Unreviewed) -> PartToReview {
    PartToReview {
        link: work_link(app, test, part.student_id),
        student_id: part.student_id,
        username: part.username,
        part_id: part.section_id,
        part: part.title,
        finished_at: local_time(part.finished_at),
    }
}

/// The explanation drafts to review and those that failed.
async fn explanations(connection: &mut PgConnection) -> Result<Explanations, sqlx::Error> {
    let row = sqlx::query!(
        r#"SELECT count(*) FILTER (WHERE j.status = 'done' AND r.job_id IS NULL) AS "to_review!",
                  count(*) FILTER (WHERE j.status = 'failed' AND NOT EXISTS (
                      SELECT 1 FROM explanation_jobs later
                      WHERE later.exam_id = e.exam_id AND later.line = e.line
                        AND later.job_id > e.job_id)) AS "failed!"
           FROM explanation_jobs e
           JOIN ai_jobs j ON j.id = e.job_id
           LEFT JOIN explanation_reviews r ON r.job_id = e.job_id
           WHERE e.withdrawn_at IS NULL"#
    )
    .fetch_one(connection)
    .await?;
    Ok(Explanations {
        to_review: row.to_review,
        failed: row.failed,
    })
}

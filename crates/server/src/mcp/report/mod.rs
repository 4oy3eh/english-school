//! `student_report_data`: what the `student-report` skill writes one
//! student's report from (`docs/MCP.md`, group D): the next step of the
//! checking (a report waits for `done`), the marks per part and per paper,
//! the time allotted and used, the mistakes, the Writing marks and the
//! AI's notes, the feedback, and the integrity flags with Claude Code's
//! evidence. It replaces the skill's `export.sh` and `gather.py`.
//!
//! One student a call: an answer is some thousands of characters, and a
//! whole group's would pass Claude Code's limit on an answer.

mod facts;

use rmcp::Json;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;

use super::{
    key::state::KeyState,
    pipeline::{Review, row},
    shared::{
        ToolResult, app_address, failed, fence_id, student_name, test_title, wire_name, work_link,
    },
    student_work::{FeedbackRow, feedback_row, read},
    views::{FlagView, SkillView, Total},
};
use crate::{
    AppState, db,
    integrity::{read::flags_of_test, reviews::current_flags, reviews::reviewed_of_test},
    results::work::{Work, attempt_of},
};

pub use facts::{ClaudeNote, Mistake, PaperRow, ReportTime, WritingNote};

/// The input of `student_report_data`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct Params {
    /// The test's id, from `list_tests`.
    pub test_id: i64,
    /// The student's id, from `test_results` or `pipeline_status`.
    pub student_id: i64,
}

/// The answer of `student_report_data`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Answer {
    /// The test's title: the group the report is listed under.
    pub title: String,
    /// The username.
    pub username: String,
    /// The exam's level, such as `B1_PRELIMINARY`.
    pub level: String,
    /// The next step of the checking, as `pipeline_status` gives it: write
    /// the report only at `done`, otherwise do that step first.
    pub next: &'static str,
    /// The id in the `<student-text-ID>` tags around the student's answers.
    pub fence: String,
    /// The marks that count, per reported skill, in exam order.
    pub skills: Vec<SkillView>,
    /// Over every skill.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<Total>,
    /// The time: allotted, used and how it ended.
    pub time: ReportTime,
    /// Per paper: minutes, answered, blank, marks.
    pub papers: Vec<PaperRow>,
    /// The answers that got less than full marks, blanks left out.
    pub mistakes: Vec<Mistake>,
    /// The Writing tasks: marks per subscale and the AI examiner's notes.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub writing: Vec<WritingNote>,
    /// The feedback on the work.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub feedback: Option<FeedbackRow>,
    /// The integrity rules' flags, strongest first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub flags: Vec<FlagView>,
    /// Your own integrity review's current flags, with the evidence.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub claude_flags: Vec<ClaudeNote>,
    /// The teacher's page of the work.
    pub link: String,
}

/// The report's data on student `params.student_id` at test
/// `params.test_id`.
///
/// # Errors
///
/// The message for the model: no such test or student, the test not
/// started, or the server's failure.
pub async fn run(state: &AppState, params: Params) -> ToolResult<Answer> {
    let mut connection = (state.pool.acquire().await).map_err(|e| failed("read a work", &e))?;
    let title = test_title(&mut connection, params.test_id).await?;
    let username = student_name(&mut connection, params.student_id).await?;
    let attempt = (attempt_of(&mut connection, params.test_id, params.student_id).await)
        .map_err(|error| failed("read a work", &error))?
        .ok_or_else(|| format!("{username} has not started test {}", params.test_id))?;
    drop(connection);
    let work = (read(state, attempt).await)
        .map_err(|error| failed("read a work", &*error))?
        .ok_or_else(|| format!("{username}'s attempt is gone"))?;
    let link = work_link(&app_address(state), params.test_id, params.student_id);
    let mut connection = (state.pool.acquire().await).map_err(|e| failed("read a work", &e))?;
    let facts = (gather(&mut connection, (params.test_id, attempt), &work).await)
        .map_err(|error| failed("read a work", &*error))?;
    let next = row(
        (params.student_id, username.clone()),
        Some(&work),
        (&facts.flags, &facts.review),
        link.clone(),
    )
    .next;
    answer(Context {
        title,
        username,
        next,
        link,
        work: &work,
        facts,
    })
}

/// What `run` read besides the work.
struct Facts {
    /// The rules' flags.
    flags: Vec<crate::integrity::rules::Flag>,
    /// Claude Code's review.
    review: Review,
    /// The time.
    time: ReportTime,
    /// When each item was first and last answered, in ms.
    answered: facts::Answered,
}

/// Everything the answer is made of.
struct Context<'a> {
    title: String,
    username: String,
    next: &'static str,
    link: String,
    work: &'a Work,
    facts: Facts,
}

/// Reads the flags, the review and key check, the time and the answers'
/// times of `attempt` at `test`.
async fn gather(
    connection: &mut PgConnection,
    (test, attempt): (i64, i64),
    work: &Work,
) -> Result<Facts, db::Error> {
    let flags = (flags_of_test(connection, test).await?)
        .remove(&attempt)
        .unwrap_or_default();
    let claude = (current_flags(connection, Some(attempt), None).await?)
        .remove(&attempt)
        .unwrap_or_default();
    let done = reviewed_of_test(connection, test).await?.contains(&attempt);
    let (key_checked, key_waiting) =
        (KeyState::of_test(connection, test).await?).of_work(attempt, work);
    Ok(Facts {
        flags,
        review: Review {
            done,
            flags: claude,
            key_checked,
            key_waiting,
        },
        time: facts::time(connection, attempt, work).await?,
        answered: facts::answered(connection, attempt).await?,
    })
}

/// The answer of `context`.
fn answer(context: Context<'_>) -> ToolResult<Answer> {
    let work = context.work;
    let fence = fence_id()?;
    let texts = facts::texts(work);
    Ok(Json(Answer {
        title: context.title,
        username: context.username,
        level: wire_name(&work.level),
        next: context.next,
        skills: SkillView::all(&work.skills),
        total: Total::of(&work.skills),
        time: context.facts.time,
        papers: facts::papers(work, &context.facts.answered, &texts),
        mistakes: facts::mistakes(work, &texts, &fence),
        writing: facts::writing(work),
        feedback: work.feedback.as_ref().map(feedback_row),
        flags: FlagView::all(&context.facts.flags),
        claude_flags: ClaudeNote::all(&context.facts.review.flags),
        fence,
        link: context.link,
    }))
}

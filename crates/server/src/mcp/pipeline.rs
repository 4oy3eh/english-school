//! `pipeline_status`: where the checking of one test stands, per student,
//! and the next step. Built on the work page's own reading
//! ([`read_work`]), so it says what the teacher's page says.
//!
//! The steps the app stores today: the marks by the key, Writing marked by
//! the AI or by hand, Claude Code's integrity review of the whole attempt
//! (`flag_student`), Claude Code's check of the key gaps
//! (`propose_key_answer`) and the proposals waiting for the teacher, the
//! feedback written and approved.

use std::collections::HashMap;

use rmcp::Json;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;

use super::{
    key::state::KeyState,
    shared::{ToolResult, app_address, failed, test_title, wire_name, work_link},
    views::{ClaudeFlagView, FlagView, is_zero, worth_a_look},
};
use crate::{
    AppState, db,
    integrity::{
        read::flags_of_test,
        reviews::{ClaudeFlag, Confidence, current_flags, reviewed_of_test},
        rules::Flag,
    },
    results::{
        feedback::FeedbackWork,
        job,
        work::{Work, read_work},
        writing::AiState,
    },
};

/// The input of `pipeline_status`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct Params {
    /// The test's id, from `list_tests`.
    pub test_id: i64,
}

/// The answer of `pipeline_status`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Answer {
    /// The test's id.
    pub test_id: i64,
    /// Its title.
    pub title: String,
    /// Its students, by username.
    pub students: Vec<PipelineRow>,
}

/// Where one student's work stands.
#[derive(Debug, Serialize, JsonSchema)]
pub struct PipelineRow {
    /// The student's id.
    pub student_id: i64,
    /// The username.
    pub username: String,
    /// `not_started`, `answering` (the time runs, waits for the student's
    /// "Start", or stopped a moment ago), `waiting_for_marks` or `marked`.
    pub stage: &'static str,
    /// Questions that wait for a person's marks.
    #[serde(skip_serializing_if = "is_zero")]
    pub items_waiting: u32,
    /// The Writing tasks marked by the AI: item id and where the AI stands
    /// (`queued`, `working`, `done`, `failed`, `off`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub writing: Vec<WritingStage>,
    /// The feedback: `not_yet` (not marked), `waits_for_marks`,
    /// `ai_writing`, `ai_failed`, `stale` (the work changed since the AI
    /// wrote it), `to_approve`, `not_asked` or `approved`.
    pub feedback: &'static str,
    /// The integrity rules' flags, strongest first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub flags: Vec<FlagView>,
    /// The flags of your own integrity review, strongest first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub claude_flags: Vec<ClaudeFlagView>,
    /// You reviewed the whole attempt for cheating after its time stopped
    /// (`flag_student` without a part).
    pub integrity_reviewed: bool,
    /// You checked the gap answers the key marked wrong after the work was
    /// marked (`propose_key_answer`), or it has none.
    pub key_checked: bool,
    /// Your proposals on this work's answers that wait for the teacher.
    #[serde(skip_serializing_if = "is_zero")]
    pub key_proposals_waiting: u32,
    /// The next step: `wait_student`, `wait_ai`, `writing_ai_failed` (the
    /// teacher marks it or asks the AI again), `mark_by_hand`,
    /// `review_integrity`, `check_key` (`key_mismatches`, then
    /// `propose_key_answer`), `wait_teacher_key` (the teacher decides your
    /// proposals on the test's results), `feedback_ai_failed`,
    /// `feedback_stale` (ask the AI again), `approve_feedback`,
    /// `ask_feedback` or `done`.
    pub next: &'static str,
    /// The teacher's page of the work.
    pub link: String,
}

impl PipelineRow {
    /// Whether the work belongs in the inbox: handed in and not checked to
    /// the end (an AI's job waiting included: Claude Code may be the one to
    /// do it), or flagged worth a look by the rules or by Claude Code.
    #[must_use]
    pub fn in_inbox(&self, flags: &[Flag]) -> bool {
        !matches!(self.next, "wait_student" | "done")
            || worth_a_look(flags)
            || (self.claude_flags.iter()).any(|flag| flag.confidence >= Confidence::Medium)
    }
}

/// A Writing task and where the AI's marking stands.
#[derive(Debug, Serialize, JsonSchema)]
pub struct WritingStage {
    /// The item's id.
    pub item_id: i64,
    /// `off`, `queued`, `working`, `done` or `failed`.
    pub ai: String,
}

/// A student of a test: id, username and attempt.
pub type Student = (i64, String, Option<i64>);

/// The pipeline of test `params.test_id`.
pub async fn run(state: &AppState, params: Params) -> ToolResult<Answer> {
    let mut connection = (state.pool.acquire().await).map_err(|e| failed("read a test", &e))?;
    let title = test_title(&mut connection, params.test_id).await?;
    drop(connection);
    let rows = (test_rows(state, params.test_id).await)
        .map_err(|error| failed("read a test's checking", &*error))?;
    let students = rows.into_iter().map(|(row, _)| row).collect();
    let test_id = params.test_id;
    Ok(Json(Answer {
        test_id,
        title,
        students,
    }))
}

/// Every student's row of test `test` with the flags it rests on, once the
/// attempts that are due were graded.
///
/// # Errors
///
/// Fails when the database fails or a stored exam does not read.
pub async fn test_rows(
    state: &AppState,
    test: i64,
) -> Result<Vec<(PipelineRow, Vec<Flag>)>, db::Error> {
    job::sweep(&state.pool).await?;
    let mut connection = state.pool.acquire().await?;
    let students = students_of(&mut connection, test).await?;
    let mut flags = flags_of_test(&mut connection, test).await?;
    let mut claude = current_flags(&mut connection, None, Some(test)).await?;
    let reviewed = reviewed_of_test(&mut connection, test).await?;
    let key = KeyState::of_test(&mut connection, test).await?;
    let app = app_address(state);
    let mut rows = Vec::with_capacity(students.len());
    for (student_id, username, attempt) in students {
        let work = match attempt {
            Some(attempt) => read_work(&mut connection, attempt).await?,
            None => None,
        };
        let flags = attempt
            .and_then(|attempt| flags.remove(&attempt))
            .unwrap_or_default();
        let (key_checked, key_waiting) = match (attempt, work.as_ref()) {
            (Some(attempt), Some(work)) => key.of_work(attempt, work),
            _ => (false, 0),
        };
        let review = Review {
            done: attempt.is_some_and(|attempt| reviewed.contains(&attempt)),
            flags: (attempt.and_then(|attempt| claude.remove(&attempt))).unwrap_or_default(),
            key_checked,
            key_waiting,
        };
        let link = work_link(&app, test, student_id);
        rows.push((
            row(
                (student_id, username),
                work.as_ref(),
                (&flags, &review),
                link,
            ),
            flags,
        ));
    }
    Ok(rows)
}

/// The students of test `test` with their attempts, by username.
///
/// # Errors
///
/// Fails when the database fails.
pub async fn students_of(
    connection: &mut PgConnection,
    test: i64,
) -> Result<Vec<Student>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT s.student_id, u.username, t.id AS "attempt_id?"
           FROM assignment_students s
           JOIN users u ON u.id = s.student_id
           LEFT JOIN exam_attempts t
               ON t.assignment_id = s.assignment_id AND t.student_id = s.student_id
                   AND t.replaced_at IS NULL
           WHERE s.assignment_id = $1
           ORDER BY lower(u.username)"#,
        test
    )
    .fetch_all(connection)
    .await?;
    Ok((rows.into_iter())
        .map(|row| (row.student_id, row.username, row.attempt_id))
        .collect())
}

/// Claude Code's integrity review and key check of one attempt.
pub struct Review {
    /// The whole attempt was reviewed after its time stopped.
    pub done: bool,
    /// Its current flags.
    pub flags: Vec<ClaudeFlag>,
    /// Its key gaps were checked after it was marked, or it has none.
    pub key_checked: bool,
    /// Proposals on its answers waiting for the teacher.
    pub key_waiting: u32,
}

/// The row of `student` (id, username) whose `work` is read, with the
/// rules' `flags` and Claude Code's `review`.
pub fn row(
    student: (i64, String),
    work: Option<&Work>,
    (flags, review): (&[Flag], &Review),
    link: String,
) -> PipelineRow {
    let items_waiting = work.map_or(0, |work| work.skills.iter().map(|s| s.waiting).sum());
    let stage = match work {
        None => "not_started",
        Some(work) if !work.marked => "answering",
        Some(_) if items_waiting > 0 => "waiting_for_marks",
        Some(_) => "marked",
    };
    let writing: Vec<WritingStage> = (work.into_iter())
        .flat_map(|work| &work.writing)
        .map(|task| WritingStage {
            item_id: task.item_id,
            ai: wire_name(&task.ai),
        })
        .collect();
    let feedback = feedback_state(work.and_then(|work| work.feedback.as_ref()));
    let ai_states: HashMap<&str, usize> = writing.iter().fold(HashMap::new(), |mut count, task| {
        *count.entry(task.ai.as_str()).or_default() += 1;
        count
    });
    let next = next_step(stage, &ai_states, items_waiting, (review, feedback));
    PipelineRow {
        student_id: student.0,
        username: student.1,
        stage,
        items_waiting,
        writing,
        feedback,
        flags: FlagView::all(flags),
        claude_flags: ClaudeFlagView::all(&review.flags),
        integrity_reviewed: review.done,
        key_checked: review.key_checked,
        key_proposals_waiting: review.key_waiting,
        next,
        link,
    }
}

/// Where `feedback` stands; `not_yet` while the work is not marked.
#[must_use]
pub fn feedback_state(feedback: Option<&FeedbackWork>) -> &'static str {
    let Some(feedback) = feedback else {
        return "not_yet";
    };
    if feedback.approved.is_some() {
        return "approved";
    }
    match feedback.ai {
        _ if !feedback.complete => "waits_for_marks",
        AiState::Queued | AiState::Working => "ai_writing",
        AiState::Failed => "ai_failed",
        _ if feedback.draft.is_some() && feedback.stale => "stale",
        _ if feedback.draft.is_some() => "to_approve",
        AiState::Off | AiState::Done => "not_asked",
    }
}

/// The next step of a work at `stage` whose Writing tasks are in the AI
/// states `writing` (counted), with `items_waiting`, Claude Code's
/// `review` and its `feedback`. The owner's order of the checking: the
/// integrity review, then the key gaps and the teacher's decision on the
/// proposals, then the feedback; none of them once the feedback is
/// approved.
fn next_step(
    stage: &str,
    writing: &HashMap<&str, usize>,
    items_waiting: u32,
    (review, feedback): (&Review, &str),
) -> &'static str {
    let has = |state: &str| writing.get(state).is_some_and(|count| *count > 0);
    match stage {
        "not_started" | "answering" => "wait_student",
        _ if has("queued") || has("working") => "wait_ai",
        _ if has("failed") => "writing_ai_failed",
        _ if items_waiting > 0 => "mark_by_hand",
        _ => match feedback {
            "approved" => "done",
            _ if !review.done => "review_integrity",
            _ if !review.key_checked => "check_key",
            _ if review.key_waiting > 0 => "wait_teacher_key",
            "ai_writing" => "wait_ai",
            "ai_failed" => "feedback_ai_failed",
            "stale" => "feedback_stale",
            "to_approve" => "approve_feedback",
            _ => "ask_feedback",
        },
    }
}

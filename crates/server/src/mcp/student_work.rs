//! `student_work`: one student's work at one test, compact: each question
//! with the answer, the key and the marks, the Writing texts with their
//! subscales, the feedback. The words of questions, answers and keys are
//! the feedback prompt's own (`results::feedback_prompt`), so a choice is
//! named by its words, never by a letter the student did not see. An
//! attempt a reset replaced is listed, and read with `attempt`.

use std::collections::HashMap;

use rmcp::Json;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::PgConnection;

use super::{
    pipeline::feedback_state,
    shared::{
        ToolResult, app_address, failed, fence_id, fenced, local_time, student_name, test_title,
        wire_name, work_link,
    },
    views::{SkillView, TimeView, Total},
};
use crate::{
    AppState, db,
    exams::item::Item,
    results::{
        feedback::FeedbackWork,
        feedback_prompt::{answer_words, key_words, question},
        job,
        work::{Choice, Work, attempt_of, read_work},
        writing::WritingWork,
    },
};

/// The input of `student_work`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct Params {
    /// The test's id, from `list_tests`.
    pub test_id: i64,
    /// The student's id, from `list_students` or `test_status`.
    pub student_id: i64,
    /// An attempt a reset replaced, from `replaced_attempts`; none for the
    /// current attempt.
    pub attempt: Option<i64>,
}

/// The answer of `student_work`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Answer {
    /// The test's title.
    pub title: String,
    /// The username.
    pub username: String,
    /// The attempt shown.
    pub attempt: i64,
    /// It is an attempt a reset replaced, kept for the integrity review: its
    /// marks are not the student's result.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub replaced: bool,
    /// The attempts at this test that resets replaced, oldest first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub replaced_attempts: Vec<ReplacedAttempt>,
    /// The id in the `<student-text-ID>` tags around the student's texts.
    pub fence: String,
    /// Where the student's time stands.
    pub time: TimeView,
    /// Marked at the time's last stop: the marks below hold.
    pub marked: bool,
    /// The marks that count, per part; none until marked.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub skills: Vec<SkillView>,
    /// Over every part.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<Total>,
    /// Every question of the papers sat, in exam order.
    pub questions: Vec<QuestionRow>,
    /// The Writing tasks marked by subscales.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub writing: Vec<WritingRow>,
    /// The feedback on the work, once marked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub feedback: Option<FeedbackRow>,
    /// The teacher's page of the work.
    pub link: String,
}

/// An attempt a reset replaced.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ReplacedAttempt {
    /// Its id, for `attempt`.
    pub attempt: i64,
    /// When it started, local time.
    pub started: String,
    /// When the reset replaced it, local time.
    pub replaced: String,
    /// Who reset it.
    pub by: String,
}

/// One question with the student's answer and its marks.
#[derive(Debug, Serialize, JsonSchema)]
pub struct QuestionRow {
    /// The item's id.
    pub item_id: i64,
    /// The part it is in: its section id, which `flag_student` takes.
    pub part_id: i64,
    /// Where it is, such as "Reading Part 3, question 2".
    pub place: String,
    /// The question, shortened.
    pub question: String,
    /// The student's answer as words, fenced; `(blank)` when none.
    pub answer: String,
    /// The key as words; empty for what a person marks.
    pub key: String,
    /// Marks that count; `null` while a person has to mark it or the work
    /// is not marked.
    pub awarded: Option<f64>,
    /// Marks of a fully right answer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    /// The teacher set the mark by hand.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub by_teacher: bool,
    /// Why the key gave less, such as `{"code": "too_many_words"}`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<Value>,
    /// In a "choose one" group: `extra` (written, not counted) or
    /// `unchosen` (left blank while another counts).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub not_counted: Option<String>,
}

/// A Writing task marked by subscales.
#[derive(Debug, Serialize, JsonSchema)]
pub struct WritingRow {
    /// The item's id.
    pub item_id: i64,
    /// The student's whole text, fenced.
    pub text: String,
    /// Where the AI's marking stands: `off`, `queued`, `working`, `done`
    /// or `failed`.
    pub ai: String,
    /// The model that marked it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model_id: Option<String>,
    /// Why the last provider failed, when every one did.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// The AI examiner's feedback for the teacher.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ai_feedback: Option<String>,
    /// The subscales in Cambridge's order: the AI's mark and reason, and
    /// the teacher's mark, which counts over the AI's.
    pub subscales: Vec<Value>,
}

/// The feedback on the work.
#[derive(Debug, Serialize, JsonSchema)]
pub struct FeedbackRow {
    /// As `pipeline_status` gives it: `waits_for_marks`, `ai_writing`,
    /// `ai_failed`, `stale`, `to_approve`, `not_asked` or `approved`.
    pub state: &'static str,
    /// The AI's last text, per skill.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub draft: Option<Value>,
    /// The text the teacher approved, while it holds for the work.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub approved: Option<Value>,
}

/// The work of student `params.student_id` at test `params.test_id`.
pub async fn run(state: &AppState, params: Params) -> ToolResult<Answer> {
    let mut connection = (state.pool.acquire().await).map_err(|e| failed("read a work", &e))?;
    let title = test_title(&mut connection, params.test_id).await?;
    let username = student_name(&mut connection, params.student_id).await?;
    let replaced_attempts = replaced(&mut connection, params.test_id, params.student_id).await?;
    let attempt = chosen(&mut connection, &params, &username, &replaced_attempts).await?;
    drop(connection);
    let work = read(state, attempt)
        .await
        .map_err(|error| failed("read a work", &*error))?
        .ok_or_else(|| format!("{username}'s attempt is gone"))?;
    let fence = fence_id()?;
    let texts: HashMap<i64, &str> = (work.answers.iter())
        .map(|answer| (answer.item_id, answer.answer.as_str()))
        .collect();
    let link = work_link(&app_address(state), params.test_id, params.student_id);
    Ok(Json(Answer {
        questions: questions(&work, &texts, &fence),
        writing: (work.writing.iter())
            .map(|task| writing_row(task, texts.get(&task.item_id).copied(), &fence))
            .collect(),
        feedback: work.feedback.as_ref().map(feedback_row),
        time: TimeView::of(Some(&work.time)),
        marked: work.marked,
        total: Total::of(&work.skills),
        skills: SkillView::all(&work.skills),
        title,
        username,
        attempt,
        replaced: params.attempt.is_some(),
        replaced_attempts,
        fence,
        link,
    }))
}

/// The attempt `params` asks for: the replaced one named, else the
/// current one.
async fn chosen(
    connection: &mut PgConnection,
    params: &Params,
    username: &str,
    replaced: &[ReplacedAttempt],
) -> Result<i64, String> {
    if let Some(asked) = params.attempt {
        return (replaced.iter().any(|each| each.attempt == asked))
            .then_some(asked)
            .ok_or_else(|| {
                format!("attempt {asked} is not one of {username}'s replaced attempts at this test")
            });
    }
    (attempt_of(connection, params.test_id, params.student_id).await)
        .map_err(|error| failed("read a work", &error))?
        .ok_or_else(|| not_started(username, params.test_id, replaced))
}

/// The message for a student with no current attempt at test `test`.
fn not_started(username: &str, test: i64, replaced: &[ReplacedAttempt]) -> String {
    if replaced.is_empty() {
        return format!("{username} has not started test {test}");
    }
    let ids: Vec<String> = replaced
        .iter()
        .map(|each| each.attempt.to_string())
        .collect();
    format!(
        "{username}'s attempt at test {test} was reset and no new one started yet; the replaced          attempts {} are read with `attempt`",
        ids.join(", ")
    )
}

/// The attempts of `student` at test `test` that resets replaced, oldest
/// first.
async fn replaced(
    connection: &mut PgConnection,
    test: i64,
    student: i64,
) -> Result<Vec<ReplacedAttempt>, String> {
    let rows = sqlx::query!(
        r#"SELECT t.id, u.username,
                  (extract(epoch FROM t.started_at) * 1000)::bigint AS "started_ms!",
                  (extract(epoch FROM t.replaced_at) * 1000)::bigint AS "replaced_ms!"
           FROM exam_attempts t JOIN users u ON u.id = t.replaced_by
           WHERE t.assignment_id = $1 AND t.student_id = $2 AND t.replaced_at IS NOT NULL
           ORDER BY t.id"#,
        test,
        student
    )
    .fetch_all(connection)
    .await
    .map_err(|error| failed("read the replaced attempts", &error))?;
    Ok((rows.into_iter())
        .map(|row| ReplacedAttempt {
            attempt: row.id,
            started: local_time(row.started_ms),
            replaced: local_time(row.replaced_ms),
            by: row.username,
        })
        .collect())
}

/// The work of `attempt`, graded first if its time just ran out.
pub async fn read(state: &AppState, attempt: i64) -> Result<Option<Work>, db::Error> {
    job::sweep(&state.pool).await?;
    let mut connection = state.pool.acquire().await?;
    read_work(&mut connection, attempt).await
}

/// Every question of `work` with its answer from `texts`, fenced with
/// `fence`, and its marks.
fn questions(work: &Work, texts: &HashMap<i64, &str>, fence: &str) -> Vec<QuestionRow> {
    let mut rows = Vec::new();
    for section in &work.sections {
        for (number, exam_item) in (1_usize..).zip(&section.items) {
            let mark = work.marks.iter().find(|mark| mark.item_id == exam_item.id);
            let answer = answer_words(&exam_item.item, texts.get(&exam_item.id).unwrap_or(&""));
            rows.push(QuestionRow {
                item_id: exam_item.id,
                part_id: section.id,
                place: format!("{}, question {number}", section.title),
                question: question(&exam_item.item),
                answer: shown_answer(&exam_item.item, &answer, fence),
                key: key_words(&exam_item.item),
                awarded: mark.and_then(|mark| mark.awarded),
                max: mark.map(|mark| mark.max),
                by_teacher: mark.is_some_and(|mark| mark.by_teacher),
                note: (mark.and_then(|mark| mark.note.as_ref()))
                    .and_then(|note| serde_json::to_value(note).ok()),
                not_counted: (mark.and_then(|mark| mark.choice))
                    .filter(|choice| *choice != Choice::Counts)
                    .map(|choice| wire_name(&choice)),
            });
        }
    }
    rows
}

/// `answer` (as words) to `item` as the answer shows it: the student's own
/// text fenced, a choice's option words and the placeholders as they are.
fn shown_answer(item: &Item, answer: &str, fence: &str) -> String {
    match item {
        Item::GapFill { .. } | Item::Matching { .. } | Item::KeyWordTransformation { .. }
            if answer != "(blank)" =>
        {
            fenced(fence, answer)
        }
        _ => answer.to_owned(),
    }
}

/// The row of Writing `task` whose text is `text`.
fn writing_row(task: &WritingWork, text: Option<&str>, fence: &str) -> WritingRow {
    WritingRow {
        item_id: task.item_id,
        text: fenced(fence, text.unwrap_or_default()),
        ai: wire_name(&task.ai),
        model_id: task.model_id.clone(),
        error: task.error.clone(),
        ai_feedback: task.feedback.clone(),
        subscales: (task.subscales.iter())
            .map(|subscale| {
                serde_json::json!({
                    "name": subscale.name,
                    "max": subscale.max,
                    "by_ai": subscale.by_ai,
                    "reason": subscale.reason,
                    "by_teacher": subscale.by_teacher,
                })
            })
            .collect(),
    }
}

/// The row of `feedback`.
pub fn feedback_row(feedback: &FeedbackWork) -> FeedbackRow {
    FeedbackRow {
        state: feedback_state(Some(feedback)),
        draft: (feedback.draft.as_ref()).and_then(|draft| serde_json::to_value(draft).ok()),
        approved: (feedback.approved.as_ref()).and_then(|text| serde_json::to_value(text).ok()),
    }
}

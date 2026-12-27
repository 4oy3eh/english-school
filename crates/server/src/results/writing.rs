//! Writing marked by AI (step 4.2a). A written text of a task that
//! Cambridge marks on a scale gets a `writing.grade` job when the attempt
//! is marked; the job's checked result gives a mark per subscale, the
//! teacher's mark of a subscale goes over it, and the task's marks are
//! their sum once every subscale has one. A result comes back to the
//! attempt by [`check_result`] and [`on_done`], which the AI layer calls.

use std::{
    collections::{HashMap, HashSet},
    fmt::Write as _,
};

use serde::Serialize;
use serde_json::{Value, json};
use sqlx::PgConnection;
use utoipa::ToSchema;

use super::{
    job::{self, SatAttempt},
    marks::Answer,
    work::marked_stop,
};
use crate::{
    ai::jobs::enqueue,
    attempts::ledger::locked_time,
    db,
    exams::{
        Section,
        content::Level,
        files::RECORDINGS,
        item::{GradeMode, Item},
    },
    grading::{
        writing::{Assessment, WritingTask, check, prompt},
        writing_scale::{WritingScale, scale_of},
    },
};

/// The kind of the jobs that mark a text.
pub const KIND: &str = "writing.grade";

/// A writing task of the papers sat that Cambridge marks on a scale.
pub(super) struct ScaledTask<'a> {
    /// Item id.
    pub item_id: i64,
    /// Its section, for its pictures.
    pub section: &'a Section,
    /// The task.
    pub task: WritingTask<'a>,
    /// Its scale.
    pub scale: &'static WritingScale,
    /// The AI marks it (`grade_mode: llm`); else only the teacher.
    pub by_ai: bool,
}

/// The writing tasks of `sections` at `level` that have a scale, in order.
pub(super) fn scaled_tasks(sections: &[Section], level: Level) -> Vec<ScaledTask<'_>> {
    let mut tasks = Vec::new();
    for section in sections {
        for item in &section.items {
            let Item::OpenWriting {
                prompt,
                word_min,
                bullet_points,
                rubric,
                grade_mode,
                points,
                ..
            } = &item.item
            else {
                continue;
            };
            let Some(scale) = scale_of(level, *points) else {
                continue;
            };
            tasks.push(ScaledTask {
                item_id: item.id,
                section,
                task: WritingTask {
                    prompt,
                    bullet_points,
                    word_min: *word_min,
                    rubric,
                },
                scale,
                by_ai: matches!(grade_mode, GradeMode::Llm),
            });
        }
    }
    tasks
}

/// The marks of every subscale of a text: the AI's with its reason, and
/// the teacher's.
#[derive(Debug, Clone, Default)]
pub struct TextMarks {
    /// The last checked result of the AI for this text.
    pub ai: Option<Assessment>,
    /// The teacher's marks by subscale.
    pub teacher: HashMap<String, u8>,
}

impl TextMarks {
    /// The mark of `criterion` that counts: the teacher's, else the AI's.
    #[must_use]
    pub fn counted(&self, criterion: &str) -> Option<u8> {
        (self.teacher.get(criterion).copied()).or_else(|| {
            (self.ai.as_ref())
                .and_then(|ai| ai.criteria.iter().find(|each| each.name == criterion))
                .map(|each| each.mark)
        })
    }

    /// The task's marks on `scale`: the sum once every subscale has one.
    #[must_use]
    pub fn total(&self, scale: &WritingScale) -> Option<f64> {
        (scale.criteria.iter())
            .map(|criterion| self.counted(criterion.name).map(u32::from))
            .sum::<Option<u32>>()
            .map(f64::from)
    }
}

/// The marks of the current text of each scaled task of attempt `id`, by
/// item: the AI's last result and the teacher's marks for that text.
pub(super) async fn text_marks(
    connection: &mut PgConnection,
    id: i64,
) -> Result<HashMap<i64, TextMarks>, db::Error> {
    let mut marks: HashMap<i64, TextMarks> = HashMap::new();
    let results = sqlx::query!(
        r#"SELECT DISTINCT ON (w.item_id) w.item_id, j.result AS "result!"
           FROM writing_jobs w
           JOIN ai_jobs j ON j.id = w.job_id
           JOIN attempt_answers a ON a.attempt_id = w.attempt_id AND a.item_id = w.item_id
                                 AND a.revision = w.answer_revision
           WHERE w.attempt_id = $1 AND j.status = 'done'
           ORDER BY w.item_id, w.job_id DESC"#,
        id
    )
    .fetch_all(&mut *connection)
    .await?;
    for row in results {
        marks.entry(row.item_id).or_default().ai = Some(serde_json::from_value(row.result)?);
    }
    let teacher = sqlx::query!(
        "SELECT o.item_id, o.criterion, o.mark
         FROM criterion_overrides o
         JOIN attempt_answers a ON a.attempt_id = o.attempt_id AND a.item_id = o.item_id
                               AND a.revision = o.answer_revision
         WHERE o.attempt_id = $1",
        id
    )
    .fetch_all(connection)
    .await?;
    for row in teacher {
        let mark = u8::try_from(row.mark)?;
        (marks.entry(row.item_id).or_default().teacher).insert(row.criterion, mark);
    }
    Ok(marks)
}

/// The marks of the scaled writing tasks of attempt `id` that have a mark
/// for every subscale, by item; first queues a job for each written text
/// the AI marks that has none yet, unless a reset replaced the attempt.
pub(super) async fn totals(
    connection: &mut PgConnection,
    id: i64,
    sat: &SatAttempt,
    answers: &HashMap<i64, Answer>,
) -> Result<HashMap<i64, f64>, db::Error> {
    let tasks = scaled_tasks(&sat.sections, sat.level);
    if !sat.replaced {
        queue(connection, id, sat, answers, &tasks).await?;
    }
    let marks = text_marks(connection, id).await?;
    Ok((tasks.iter())
        .filter_map(|task| {
            let total = marks.get(&task.item_id)?.total(task.scale)?;
            Some((task.item_id, total))
        })
        .collect())
}

/// Queues a job for each text of `tasks` the AI marks that is written and
/// has no job for its revision yet.
async fn queue(
    connection: &mut PgConnection,
    id: i64,
    sat: &SatAttempt,
    answers: &HashMap<i64, Answer>,
    tasks: &[ScaledTask<'_>],
) -> Result<(), db::Error> {
    let revisions: HashMap<i64, i32> = sqlx::query!(
        "SELECT item_id, revision FROM attempt_answers WHERE attempt_id = $1",
        id
    )
    .fetch_all(&mut *connection)
    .await?
    .into_iter()
    .map(|row| (row.item_id, row.revision))
    .collect();
    let queued: HashSet<(i64, i32)> = sqlx::query!(
        "SELECT item_id, answer_revision FROM writing_jobs WHERE attempt_id = $1",
        id
    )
    .fetch_all(&mut *connection)
    .await?
    .into_iter()
    .map(|row| (row.item_id, row.answer_revision))
    .collect();
    for task in tasks.iter().filter(|task| task.by_ai) {
        let Some(text) = answers
            .get(&task.item_id)
            .map(|answer| answer.text.as_str())
        else {
            continue;
        };
        let Some(&revision) = revisions.get(&task.item_id) else {
            continue;
        };
        if text.trim().is_empty() || queued.contains(&(task.item_id, revision)) {
            continue;
        }
        let text = Written { id, revision, text };
        ask(connection, sat, task, text, None).await?;
    }
    Ok(())
}

/// The text a job marks.
#[derive(Debug, Clone, Copy)]
pub(super) struct Written<'a> {
    /// The attempt.
    pub id: i64,
    /// `attempt_answers.revision` of the text.
    pub revision: i32,
    /// The text.
    pub text: &'a str,
}

/// Queues a job that marks `text` of `task` of `sat`, asked for by
/// `teacher` or, with `None`, by the grading.
pub(super) async fn ask(
    connection: &mut PgConnection,
    sat: &SatAttempt,
    task: &ScaledTask<'_>,
    text: Written<'_>,
    teacher: Option<i64>,
) -> Result<(), db::Error> {
    let pictures = pictures(connection, sat.exam_id, task.section).await?;
    let nonce = nonce()?;
    let input = json!({
        "prompt": prompt(task.scale, task.task, text.text, &nonce, !pictures.is_empty()),
        "pictures": pictures,
        "criteria": (task.scale.criteria.iter())
            .map(|criterion| json!({ "name": criterion.name, "max": criterion.max }))
            .collect::<Vec<Value>>(),
    });
    let job = enqueue(&mut *connection, KIND, &input).await?;
    sqlx::query!(
        "INSERT INTO writing_jobs (job_id, attempt_id, item_id, answer_revision, asked_by)
         VALUES ($1, $2, $3, $4, $5)",
        job,
        text.id,
        task.item_id,
        text.revision,
        teacher
    )
    .execute(connection)
    .await?;
    tracing::info!(
        job,
        attempt = text.id,
        item = task.item_id,
        "writing queued for AI marks"
    );
    Ok(())
}

/// The file names, in the assets directory, of the pictures of `section`
/// of exam `exam`, in the stimulus's order.
async fn pictures(
    connection: &mut PgConnection,
    exam: i64,
    section: &Section,
) -> Result<Vec<String>, sqlx::Error> {
    let names: Vec<String> = section
        .stimulus
        .assets()
        .into_iter()
        .map(str::to_owned)
        .collect();
    let rows = sqlx::query!(
        "SELECT name, id, extension FROM exam_assets WHERE exam_id = $1 AND name = ANY($2)",
        exam,
        &names
    )
    .fetch_all(connection)
    .await?;
    Ok((names.iter())
        .filter_map(|name| rows.iter().find(|row| &row.name == name))
        .filter(|row| !RECORDINGS.contains(&row.extension.as_str()))
        .map(|row| format!("{}.{}", row.id, row.extension))
        .collect())
}

/// A fresh random id for a job's fences: 16 hex digits.
pub(crate) fn nonce() -> Result<String, db::Error> {
    let mut bytes = [0_u8; 8];
    getrandom::fill(&mut bytes).map_err(|error| format!("no random numbers: {error}"))?;
    Ok(bytes.iter().fold(String::new(), |mut hex, byte| {
        let _ = write!(hex, "{byte:02x}");
        hex
    }))
}

/// The task and scale of the text job `job` marks, with its attempt; `None`
/// when no text is marked by it.
async fn job_task(
    connection: &mut PgConnection,
    job: i64,
) -> Result<Option<(i64, &'static WritingScale)>, db::Error> {
    let Some(row) = sqlx::query!(
        "SELECT attempt_id, item_id FROM writing_jobs WHERE job_id = $1",
        job
    )
    .fetch_optional(&mut *connection)
    .await?
    else {
        return Ok(None);
    };
    let sat = job::sat_attempt(connection, row.attempt_id).await?;
    let scale = (scaled_tasks(&sat.sections, sat.level).into_iter())
        .find(|task| task.item_id == row.item_id)
        .map(|task| task.scale);
    Ok(scale.map(|scale| (row.attempt_id, scale)))
}

/// `result` of job `job` as it is stored: in the shape of the scale of the
/// text it marks; else why not, for the provider.
///
/// # Errors
///
/// Fails when the database fails or a stored exam does not read.
pub async fn check_result(
    connection: &mut PgConnection,
    job: i64,
    result: &Value,
) -> Result<Result<Value, String>, db::Error> {
    let Some((_, scale)) = job_task(connection, job).await? else {
        return Ok(Err(
            "the job marks no text of a task with a scale".to_owned()
        ));
    };
    Ok(match check(scale, result) {
        Ok(assessment) => Ok(serde_json::to_value(assessment)?),
        Err(reason) => Err(reason),
    })
}

/// Marks the attempt of job `job` again once its result is stored, when the
/// attempt is marked at its time's last stop; while the student answers
/// again, its next grading reads the result.
///
/// # Errors
///
/// Fails when the database fails or a stored exam does not read.
pub async fn on_done(connection: &mut PgConnection, job: i64) -> Result<(), db::Error> {
    let Some((attempt, _)) = job_task(connection, job).await? else {
        return Ok(());
    };
    let Some((time, _)) = locked_time(connection, attempt, true).await? else {
        return Ok(());
    };
    if let Some((stopped_ms, graded_ms)) = marked_stop(connection, attempt, time).await? {
        job::mark(connection, attempt, stopped_ms, Some(graded_ms)).await?;
        tracing::info!(job, attempt, "writing marked by AI");
    }
    Ok(())
}

/// Where the AI's marking of a text stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AiState {
    /// The task is marked by the teacher only (`grade_mode: manual`), or
    /// the text is blank.
    Off,
    /// Waiting for a provider.
    Queued,
    /// A provider is marking it.
    Working,
    /// Marked.
    Done,
    /// Every provider failed; the teacher marks it, or asks again.
    Failed,
}

/// The current text of item `item` of attempt `id`: its revision and the
/// text; `None` without an answer.
async fn current_text(
    connection: &mut PgConnection,
    id: i64,
    item: i64,
) -> Result<Option<(i32, String)>, sqlx::Error> {
    let row = sqlx::query!(
        "SELECT revision, answer FROM attempt_answers WHERE attempt_id = $1 AND item_id = $2",
        id,
        item
    )
    .fetch_optional(connection)
    .await?;
    Ok(row.map(|row| (row.revision, row.answer)))
}

/// Whether item `item` of attempt `id` is a writing task marked by
/// subscales: the teacher marks its subscales, not its sum.
///
/// # Errors
///
/// Fails when the database fails or a stored exam does not read.
pub(super) async fn is_scaled(
    connection: &mut PgConnection,
    id: i64,
    item: i64,
) -> Result<bool, db::Error> {
    let sat = job::sat_attempt(connection, id).await?;
    Ok((scaled_tasks(&sat.sections, sat.level).iter()).any(|task| task.item_id == item))
}

/// A teacher's mark of a subscale of a written text.
#[derive(Debug, Clone, Copy)]
pub(super) struct SubscaleMark<'a> {
    /// The attempt.
    pub attempt: i64,
    /// The writing task.
    pub item: i64,
    /// The subscale's name.
    pub criterion: &'a str,
    /// The mark, or `None` for the AI's again.
    pub mark: Option<u8>,
    /// The teacher.
    pub teacher: i64,
}

/// Stores `change` for the text the attempt has now, when the task is
/// marked by subscales, has this one, the mark is in its range and the
/// text is written; whether it applied. The caller holds the attempt's row
/// and marks it again.
///
/// # Errors
///
/// Fails when the database fails or a stored exam does not read.
pub(super) async fn set_subscale(
    connection: &mut PgConnection,
    change: SubscaleMark<'_>,
) -> Result<bool, db::Error> {
    let sat = job::sat_attempt(connection, change.attempt).await?;
    let tasks = scaled_tasks(&sat.sections, sat.level);
    let criterion = (tasks.iter().find(|task| task.item_id == change.item)).and_then(|task| {
        task.scale
            .criteria
            .iter()
            .find(|each| each.name == change.criterion)
    });
    let Some(criterion) = criterion else {
        return Ok(false);
    };
    let Some((revision, text)) = current_text(connection, change.attempt, change.item).await?
    else {
        return Ok(false);
    };
    if text.trim().is_empty() || change.mark.is_some_and(|mark| mark > criterion.max) {
        return Ok(false);
    }
    let Some(mark) = change.mark else {
        sqlx::query!(
            "DELETE FROM criterion_overrides
             WHERE attempt_id = $1 AND item_id = $2 AND criterion = $3",
            change.attempt,
            change.item,
            change.criterion
        )
        .execute(connection)
        .await?;
        return Ok(true);
    };
    sqlx::query!(
        "INSERT INTO criterion_overrides (attempt_id, item_id, criterion, mark, answer_revision,
                                          teacher_id, set_at)
         VALUES ($1, $2, $3, $4, $5, $6, now())
         ON CONFLICT (attempt_id, item_id, criterion) DO UPDATE
             SET mark = EXCLUDED.mark, answer_revision = EXCLUDED.answer_revision,
                 teacher_id = EXCLUDED.teacher_id, set_at = EXCLUDED.set_at",
        change.attempt,
        change.item,
        change.criterion,
        i16::from(mark),
        revision,
        change.teacher
    )
    .execute(connection)
    .await?;
    Ok(true)
}

/// Queues a new job for the written text of `item` of attempt `id`, asked
/// for by `teacher`, when the AI marks the task and every provider failed
/// on its last job; whether it did.
///
/// # Errors
///
/// Fails when the database fails or a stored exam does not read.
pub(super) async fn ask_again(
    connection: &mut PgConnection,
    id: i64,
    item: i64,
    teacher: i64,
) -> Result<bool, db::Error> {
    let sat = job::sat_attempt(connection, id).await?;
    let tasks = scaled_tasks(&sat.sections, sat.level);
    let Some(task) = tasks.iter().find(|task| task.item_id == item && task.by_ai) else {
        return Ok(false);
    };
    let Some((revision, text)) = current_text(connection, id, item).await? else {
        return Ok(false);
    };
    let last = sqlx::query_scalar!(
        "SELECT j.status FROM writing_jobs w JOIN ai_jobs j ON j.id = w.job_id
         WHERE w.attempt_id = $1 AND w.item_id = $2 AND w.answer_revision = $3
         ORDER BY w.job_id DESC LIMIT 1",
        id,
        item,
        revision
    )
    .fetch_optional(&mut *connection)
    .await?;
    if text.trim().is_empty() || last.as_deref() != Some("failed") {
        return Ok(false);
    }
    let text = Written {
        id,
        revision,
        text: &text,
    };
    ask(connection, &sat, task, text, Some(teacher)).await?;
    Ok(true)
}

/// A subscale of a writing task in a student's work.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct SubscaleWork {
    /// Its name, such as `content`; the page words it.
    pub name: String,
    /// Its top mark.
    pub max: u8,
    /// The AI's mark; `null` until the AI marked the text.
    pub by_ai: Option<u8>,
    /// Why the AI gave it.
    pub reason: Option<String>,
    /// The teacher's mark, which counts over the AI's.
    pub by_teacher: Option<u8>,
}

/// A writing task of a student's work marked by subscales.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct WritingWork {
    /// Item id.
    pub item_id: i64,
    /// Where the AI's marking stands.
    pub ai: AiState,
    /// The model that marked it.
    pub model_id: Option<String>,
    /// The AI's feedback for the teacher.
    pub feedback: Option<String>,
    /// Why the last provider failed, when every one did.
    pub error: Option<String>,
    /// The subscales, in Cambridge's order.
    pub subscales: Vec<SubscaleWork>,
}

/// The last job of each current text of attempt `id`, by item: its status,
/// error and the model that did it.
async fn last_jobs(
    connection: &mut PgConnection,
    id: i64,
) -> Result<HashMap<i64, (AiState, Option<String>, Option<String>)>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT DISTINCT ON (w.item_id) w.item_id, j.status, j.error,
                  (SELECT c.model_id FROM ai_calls c
                   WHERE c.job_id = j.id AND c.outcome = 'done' LIMIT 1) AS model_id
           FROM writing_jobs w
           JOIN ai_jobs j ON j.id = w.job_id
           JOIN attempt_answers a ON a.attempt_id = w.attempt_id AND a.item_id = w.item_id
                                 AND a.revision = w.answer_revision
           WHERE w.attempt_id = $1
           ORDER BY w.item_id, w.job_id DESC"#,
        id
    )
    .fetch_all(connection)
    .await?;
    Ok((rows.into_iter())
        .map(|row| {
            let state = match row.status.as_str() {
                "pending" => AiState::Queued,
                "running" => AiState::Working,
                "done" => AiState::Done,
                _ => AiState::Failed,
            };
            (row.item_id, (state, row.error, row.model_id))
        })
        .collect())
}

/// The writing tasks of attempt `id` (sat as `sat`) marked by subscales
/// whose text is written, in order.
///
/// # Errors
///
/// Fails when the database fails or a stored result does not read.
pub(super) async fn writing_work(
    connection: &mut PgConnection,
    id: i64,
    sat: &SatAttempt,
    answers: &HashMap<i64, String>,
) -> Result<Vec<WritingWork>, db::Error> {
    let marks = text_marks(connection, id).await?;
    let jobs = last_jobs(connection, id).await?;
    let written = |item: i64| {
        answers
            .get(&item)
            .is_some_and(|text| !text.trim().is_empty())
    };
    let tasks = scaled_tasks(&sat.sections, sat.level);
    Ok((tasks.iter().filter(|task| written(task.item_id)))
        .map(|task| {
            let text = marks.get(&task.item_id).cloned().unwrap_or_default();
            let (state, error, model_id) = jobs.get(&task.item_id).cloned().unwrap_or((
                if task.by_ai {
                    AiState::Queued
                } else {
                    AiState::Off
                },
                None,
                None,
            ));
            WritingWork {
                item_id: task.item_id,
                ai: if task.by_ai { state } else { AiState::Off },
                model_id,
                feedback: text.ai.as_ref().map(|ai| ai.feedback.clone()),
                error: (state == AiState::Failed).then_some(error).flatten(),
                subscales: subscales(task.scale, &text),
            }
        })
        .collect())
}

/// The subscales of `scale` with the marks of `text`.
fn subscales(scale: &WritingScale, text: &TextMarks) -> Vec<SubscaleWork> {
    (scale.criteria.iter())
        .map(|criterion| {
            let by_ai = (text.ai.as_ref())
                .and_then(|ai| ai.criteria.iter().find(|each| each.name == criterion.name));
            SubscaleWork {
                name: criterion.name.to_owned(),
                max: criterion.max,
                by_ai: by_ai.map(|each| each.mark),
                reason: by_ai.map(|each| each.reason.clone()),
                by_teacher: text.teacher.get(criterion.name).copied(),
            }
        })
        .collect()
}
